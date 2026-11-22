import AppKit
import ServiceManagement
import UserNotifications

/// State and actions behind the Settings window and the setup assistant.
/// Every change applies at once: no restart of the app is needed.
@MainActor
final class SettingsModel: ObservableObject {
    let store: PetStore
    /// The crab is hidden (owned by AppDelegate).
    var isHidden: () -> Bool = { false }
    var setHidden: (Bool) -> Void = { _ in }
    var resetPosition: () -> Void = {}
    var openSetupAssistant: () -> Void = {}

    @Published var status: ClaudiadCLI.Status?
    @Published var busy: String?          // what is running, for a spinner
    @Published var message: String?       // result of the last action
    @Published var messageIsError = false
    @Published var notificationStatus: UNAuthorizationStatus = .notDetermined
    @Published var launchAtLogin = SMAppService.mainApp.status == .enabled
    @Published var alertSettings = UsageAlertSettings.load()
    @Published var promptSound: Bool = UserDefaults.standard.object(forKey: SettingsModel.promptSoundKey) as? Bool ?? true
    @Published var wsPortText = ""
    @Published var hookPortText = ""

    static let promptSoundKey = "promptSound"
    static var promptSoundOn: Bool { UserDefaults.standard.object(forKey: promptSoundKey) as? Bool ?? true }

    init(store: PetStore) {
        self.store = store
    }

    var notificationsAvailable: Bool { Bundle.main.bundleIdentifier != nil }

    // MARK: refresh

    func refresh() async {
        let s = await ClaudiadCLI.status()
        status = s
        if let s {
            wsPortText = String(s.ports.ws)
            hookPortText = String(s.ports.hook)
        }
        launchAtLogin = SMAppService.mainApp.status == .enabled
        if notificationsAvailable {
            notificationStatus = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        }
    }

    /// Run an action with a spinner, show its result, then refresh.
    func perform(_ what: String, _ action: () async -> ClaudiadCLI.Result) async {
        busy = what
        message = nil
        let r = await action()
        busy = nil
        messageIsError = !r.ok
        message = r.ok ? Self.lastLine(r.output) : (r.output.isEmpty ? "\(what) failed" : r.output)
        await refresh()
    }

    private static func lastLine(_ s: String) -> String {
        s.split(separator: "\n").last.map(String.init) ?? "Done"
    }

    // MARK: Claude Code

    func installHooks() async { await perform("Installing hooks") { await ClaudiadCLI.installHooks() } }
    func uninstallHooks() async { await perform("Removing hooks") { await ClaudiadCLI.uninstallHooks() } }

    /// Refresh the installed shim and hooks, then restart the daemon.
    func repairConnection() async {
        await perform("Repairing") {
            let r = await ClaudiadCLI.installHooks()
            guard r.ok else { return r }
            store.client.restartDaemon()
            try? await Task.sleep(for: .seconds(1.5))
            return ClaudiadCLI.Result(ok: true, output: "Hooks refreshed and daemon restarted")
        }
    }

    func restartDaemon() async {
        await perform("Restarting daemon") {
            store.client.restartDaemon()
            try? await Task.sleep(for: .seconds(1.5))
            return ClaudiadCLI.Result(ok: true, output: "Daemon restarted")
        }
    }

    func setFlag(_ key: String, _ on: Bool) async {
        await perform("Saving") { await ClaudiadCLI.setConfig(key, on ? "true" : "false") }
    }

    /// Both ports at once; the daemon restarts itself on the new ports and
    /// the app reconnects (the hook reads the port from config).
    func applyPorts() async {
        guard let ws = Int(wsPortText), let hook = Int(hookPortText),
              (1...65535).contains(ws), (1...65535).contains(hook), ws != hook else {
            messageIsError = true
            message = "Ports must be two different numbers between 1 and 65535"
            return
        }
        await perform("Changing ports") {
            // Move the hook port first if the new ws port is the old hook
            // port, so the config is never invalid in between.
            let order = ws == status?.ports.hook ? [("hook_port", hook), ("ws_port", ws)] : [("ws_port", ws), ("hook_port", hook)]
            for (k, v) in order {
                let r = await ClaudiadCLI.setConfig(k, String(v))
                if !r.ok { return r }
            }
            try? await Task.sleep(for: .seconds(2))
            return ClaudiadCLI.Result(ok: true, output: "Ports changed; Claudia reconnected")
        }
    }

    func resetPorts() async {
        wsPortText = "47823"
        hookPortText = "47824"
        await applyPorts()
    }

    func copyDiagnostics() async {
        let r = await ClaudiadCLI.run(["status", "--json"])
        let text = """
        Claudia \(DaemonClient.appVersion) (macOS \(ProcessInfo.processInfo.operatingSystemVersionString))
        connected: \(store.connected)
        \(r.output)
        """
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        messageIsError = false
        message = "Diagnostics copied to the clipboard"
    }

    // MARK: usage

    func installStatusline() async { await perform("Installing statusline") { await ClaudiadCLI.installStatusline() } }

    func uninstallStatusline(force: Bool = false) async {
        await perform("Restoring statusline") { await ClaudiadCLI.uninstallStatusline(force: force) }
    }

    func saveAlertSettings() {
        let d = UserDefaults.standard
        d.set(alertSettings.enabled, forKey: UsageAlertSettings.enabledKey)
        d.set(alertSettings.warnPercent, forKey: UsageAlertSettings.warnKey)
        d.set(alertSettings.criticalPercent, forKey: UsageAlertSettings.criticalKey)
    }

    // MARK: general

    func setLaunchAtLogin(_ on: Bool) {
        do {
            if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            message = nil
        } catch {
            messageIsError = true
            message = "Launch at Login only works when Claudia runs as Claudia.app (\(error.localizedDescription))"
        }
        launchAtLogin = SMAppService.mainApp.status == .enabled
    }

    func setPromptSound(_ on: Bool) {
        promptSound = on
        UserDefaults.standard.set(on, forKey: Self.promptSoundKey)
    }

    func requestNotifications() async {
        guard notificationsAvailable else { return }
        let center = UNUserNotificationCenter.current()
        if notificationStatus == .denied {
            openNotificationSettings()
            return
        }
        _ = try? await center.requestAuthorization(options: [.alert, .sound])
        notificationStatus = await center.notificationSettings().authorizationStatus
    }

    func openNotificationSettings() {
        let id = Bundle.main.bundleIdentifier ?? ""
        let url = URL(string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=\(id)")
            ?? URL(string: "x-apple.systempreferences:com.apple.preference.notifications")!
        NSWorkspace.shared.open(url)
    }
}
