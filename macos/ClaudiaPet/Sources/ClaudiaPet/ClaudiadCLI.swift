import Foundation

/// Runs `claudiad` subcommands; the process runs and is waited for off the
/// main thread.
@MainActor
enum ClaudiadCLI {
    struct Result: Sendable {
        let ok: Bool
        let output: String
    }

    /// `claudiad status --json`, decoded.
    struct Status: Decodable, Equatable, Sendable {
        struct Daemon: Decodable, Equatable, Sendable {
            let running: Bool
            let version: String?
        }
        struct Ports: Decodable, Equatable, Sendable {
            let ws: Int
            let hook: Int
        }
        struct Config: Decodable, Equatable, Sendable {
            let path: String
            let error: String?
            let logEvents: Bool
            let interceptPretoolusePrompts: Bool
            /// Absent from 0.2.0-dev daemons: treat as on (the default).
            let usageFromClaudeCode: Bool?
        }
        struct Hooks: Decodable, Equatable, Sendable {
            let installed: Bool
            let settings: String
            let shimPresent: Bool
        }
        struct Statusline: Decodable, Equatable, Sendable {
            let installed: Bool
        }
        let version: String
        let `protocol`: Int
        let daemon: Daemon
        let ports: Ports
        let config: Config
        let hooks: Hooks
        let statusline: Statusline

        /// Hooks are set up but something is off.
        var needsRepair: Bool { hooks.installed && !hooks.shimPresent }
    }

    static func run(_ args: [String]) async -> Result {
        guard let bin = DaemonClient.binary("claudiad") else {
            return Result(ok: false, output: "claudiad not found. Run the bundled Claudia.app, or build it with cargo.")
        }
        return await withCheckedContinuation { cont in
            DispatchQueue.global(qos: .userInitiated).async {
                let p = Process()
                let pipe = Pipe()
                p.executableURL = bin
                p.arguments = args
                p.standardOutput = pipe
                p.standardError = pipe
                do {
                    try p.run()
                    let data = pipe.fileHandleForReading.readDataToEndOfFile()
                    p.waitUntilExit()
                    let out = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                    cont.resume(returning: Result(ok: p.terminationStatus == 0, output: out))
                } catch {
                    cont.resume(returning: Result(ok: false, output: error.localizedDescription))
                }
            }
        }
    }

    static func status() async -> Status? {
        let r = await run(["status", "--json"])
        guard r.ok, let data = r.output.data(using: .utf8) else { return nil }
        return try? Wire.decoder.decode(Status.self, from: data)
    }

    /// `--hook-bin` pointing at the shim bundled with this app.
    static var hookBinArgs: [String] {
        guard let shim = DaemonClient.binary("claudia-hook") else { return [] }
        return ["--hook-bin", shim.path]
    }

    static func installHooks() async -> Result { await run(["install-hooks"] + hookBinArgs) }
    static func uninstallHooks() async -> Result { await run(["uninstall-hooks"]) }
    static func installStatusline() async -> Result { await run(["install-statusline"] + hookBinArgs) }
    static func uninstallStatusline(force: Bool = false) async -> Result {
        await run(["uninstall-statusline"] + (force ? ["--force"] : []))
    }
    static func setConfig(_ key: String, _ value: String) async -> Result { await run(["config", key, value]) }
}
