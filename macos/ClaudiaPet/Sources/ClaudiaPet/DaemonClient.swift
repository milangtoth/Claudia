import Foundation

/// Locates/launches `claudiad` and keeps a WebSocket to it.
@MainActor
final class DaemonClient: NSObject, URLSessionWebSocketDelegate {
    var onState: ((StateSnapshot) -> Void)?
    var onResolved: ((UInt64, String) -> Void)?
    var onConnection: ((Bool) -> Void)?

    private var task: URLSessionWebSocketTask?
    private var session: URLSession!
    private var child: Process?
    private var stopped = false
    private var retryDelay: TimeInterval = 0.5

    /// The bundle's version, or "dev" when run unbundled (`swift run`).
    static var appVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"
    }

    static var claudiaDir: URL {
        if let d = ProcessInfo.processInfo.environment["CLAUDIA_HOME"] { return URL(fileURLWithPath: d) }
        return FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".claudia")
    }

    static var wsPort: Int {
        let cfg = claudiaDir.appendingPathComponent("config.json")
        if let data = try? Data(contentsOf: cfg),
           let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let port = obj["ws_port"] as? Int { return port }
        return 47823
    }

    /// Bundled binaries live in Contents/Resources/bin; during development
    /// set CLAUDIA_BIN_DIR (e.g. to target/release).
    static func binary(_ name: String) -> URL? {
        var candidates: [URL] = []
        if let dir = ProcessInfo.processInfo.environment["CLAUDIA_BIN_DIR"] {
            candidates.append(URL(fileURLWithPath: dir).appendingPathComponent(name))
        }
        if let res = Bundle.main.resourceURL {
            candidates.append(res.appendingPathComponent("bin").appendingPathComponent(name))
        }
        let exe = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
        candidates.append(exe.appendingPathComponent(name))
        return candidates.first { FileManager.default.isExecutableFile(atPath: $0.path) }
    }

    override init() {
        super.init()
        session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)
    }

    func start() {
        stopped = false
        Task { await connectLoop() }
    }

    func stop() {
        stopped = true
        task?.cancel(with: .goingAway, reason: nil)
        if let child, child.isRunning { child.terminate() }
    }

    // MARK: - daemon

    private func healthy() async -> Bool {
        var req = URLRequest(url: URL(string: "http://127.0.0.1:\(Self.wsPort)/health")!)
        req.timeoutInterval = 0.7
        guard let (data, resp) = try? await URLSession.shared.data(for: req),
              (resp as? HTTPURLResponse)?.statusCode == 200,
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return false }
        return obj["app"] as? String == "claudiad"
    }

    private func ensureDaemon() async -> Bool {
        if await healthy() { return true }
        if child?.isRunning != true, let bin = Self.binary("claudiad") {
            let p = Process()
            p.executableURL = bin
            p.arguments = ["run"]
            p.standardOutput = FileHandle.nullDevice
            p.standardError = FileHandle.nullDevice
            do { try p.run(); child = p } catch { NSLog("Claudia: cannot start claudiad: \(error)") }
        }
        for _ in 0..<20 {
            try? await Task.sleep(nanoseconds: 150_000_000)
            if await healthy() { return true }
        }
        return false
    }

    private func connectLoop() async {
        while !stopped {
            if await ensureDaemon(),
               let token = try? String(contentsOf: Self.claudiaDir.appendingPathComponent("token"), encoding: .utf8) {
                var req = URLRequest(url: URL(string: "ws://127.0.0.1:\(Self.wsPort)/ws")!)
                req.setValue("Bearer \(token.trimmingCharacters(in: .whitespacesAndNewlines))", forHTTPHeaderField: "Authorization")
                let t = session.webSocketTask(with: req)
                task = t
                t.resume()
                send(["type": "hello", "client": "ClaudiaPet-macOS", "version": Self.appVersion])
                await receiveLoop(t)
                onConnection?(false)
            }
            if stopped { return }
            try? await Task.sleep(nanoseconds: UInt64(retryDelay * 1_000_000_000))
            retryDelay = min(retryDelay * 2, 5)
        }
    }

    private func receiveLoop(_ t: URLSessionWebSocketTask) async {
        while true {
            guard let msg = try? await t.receive() else { return }
            retryDelay = 0.5
            onConnection?(true)
            guard case let .string(text) = msg, let data = text.data(using: .utf8) else { continue }
            guard let env = try? Wire.decoder.decode(ServerEnvelope.self, from: data) else { continue }
            switch env.type {
            case "state":
                do { onState?(try Wire.decoder.decode(StateSnapshot.self, from: data)) }
                catch { NSLog("Claudia: bad state: \(error)") }
            case "resolved":
                if let r = try? Wire.decoder.decode(ResolvedMsg.self, from: data) { onResolved?(r.id, r.by) }
            case "error":
                if let e = try? Wire.decoder.decode(ErrorMsg.self, from: data) { NSLog("Claudia daemon: \(e.message)") }
            default: break
            }
        }
    }

    // MARK: - outgoing

    func send(_ obj: [String: Any]) {
        guard let task, let data = try? JSONSerialization.data(withJSONObject: obj),
              let text = String(data: data, encoding: .utf8) else { return }
        task.send(.string(text)) { err in if let err { NSLog("Claudia: send failed: \(err)") } }
    }

    func answerPermission(_ id: UInt64, choice: String, message: String? = nil) {
        var a: [String: Any] = ["kind": "permission", "choice": choice]
        if let message, !message.isEmpty { a["message"] = message }
        send(["type": "answer", "id": id, "answer": a])
    }

    func answerQuestion(_ id: UInt64, answers: [String: [String]]) {
        send(["type": "answer", "id": id, "answer": ["kind": "question", "answers": answers]])
    }

    func answerPlan(_ id: UInt64, approve: Bool, feedback: String? = nil) {
        var a: [String: Any] = ["kind": "plan", "approve": approve]
        if let feedback, !feedback.isEmpty { a["feedback"] = feedback }
        send(["type": "answer", "id": id, "answer": a])
    }

    func release(_ id: UInt64) { send(["type": "release", "id": id]) }
    func dismiss(_ sessionId: String) { send(["type": "dismiss", "session_id": sessionId]) }
    func setDnd(_ on: Bool) { send(["type": "set_dnd", "on": on]) }

    /// Stop the daemon; the connect loop starts a fresh one. Also used to
    /// repair a stuck connection, so it works without a live socket too.
    func restartDaemon() {
        send(["type": "shutdown"])
        if let child, child.isRunning { child.terminate() }
        task?.cancel(with: .goingAway, reason: nil)
        retryDelay = 0.5
    }
}
