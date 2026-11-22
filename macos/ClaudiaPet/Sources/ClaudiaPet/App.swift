import AppKit
import Carbon.HIToolbox
import ServiceManagement
import SwiftUI
import UserNotifications

@main
struct ClaudiaPetMain {
    static func main() {
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--render-sheet"), i + 1 < args.count {
            let ok = MainActor.assumeIsolated { ContactSheet.render(to: args[i + 1], only: Array(args[(i + 2)...]), scale: CGFloat(Double(ProcessInfo.processInfo.environment["CLAUDIA_SHEET_SCALE"] ?? "4") ?? 4)) }
            print(ok ? "wrote \(args[i + 1])" : "render failed")
            exit(ok ? 0 : 1)
        }
        let app = NSApplication.shared
        let delegate = AppDelegate()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)  // no Dock icon
        app.run()
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate, UNUserNotificationCenterDelegate {
    let client = DaemonClient()
    lazy var store = PetStore(client: client)
    let panel = PetPanel()
    var statusItem: NSStatusItem!
    var hotKey: HotKey?
    var keyMonitor: Any?
    var mouseMonitors: [Any] = []
    var knownPrompts: Set<UInt64> = []
    var hidden = false

    var notificationsAvailable: Bool { Bundle.main.bundleIdentifier != nil }

    func applicationDidFinishLaunching(_ note: Notification) {
        panel.store = store
        panel.install(root: PetView(
            onCrabClick: { [weak self] in self?.crabClicked() }
        ).environmentObject(store))
        panel.orderFrontRegardless()

        client.onState = { [weak self] s in self?.apply(s) }
        client.onResolved = { [weak self] _, by in self?.store.noteResolved(by: by) }
        client.onConnection = { [weak self] up in
            guard let self, self.store.connected != up else { return }
            self.store.connected = up
        }
        client.start()

        setUpStatusItem()
        hotKey = HotKey.focusCombo { [weak self] in self?.focusCard() }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
            self?.routeKey(e) ?? e
        }
        // Click-through: the panel only accepts the mouse over its visible
        // elements. Mouse-moved monitors need no Accessibility permission.
        panel.acceptsMouseMovedEvents = true
        if let g = NSEvent.addGlobalMonitorForEvents(matching: [.mouseMoved], handler: { [weak self] _ in
            self?.updateClickThrough()
        }) { mouseMonitors.append(g) }
        if let l = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved], handler: { [weak self] e in
            self?.updateClickThrough()
            return e
        }) { mouseMonitors.append(l) }
        // Permission is requested later, only when notifications become
        // useful (the first time the crab is hidden) — never at launch.
        if notificationsAvailable {
            UNUserNotificationCenter.current().delegate = self
        }
    }

    func applicationWillTerminate(_ note: Notification) {
        client.stop()
    }

    // MARK: state

    private func apply(_ s: StateSnapshot) {
        let ids = Set(s.prompts.map(\.id))
        let fresh = s.prompts.filter { !knownPrompts.contains($0.id) }
        knownPrompts = ids
        store.state = s
        if s.prompts.isEmpty || s.mood != .needsInput { store.expanded = false }
        if s.prompts.isEmpty { panel.giveBackFocus() }
        if let p = fresh.first {
            NSSound(named: "Tink")?.play()
            if hidden { notify(p) }
        }
        // Content may have appeared/disappeared under a resting cursor.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in self?.updateClickThrough() }
        debugSnapshot()
    }

    private func updateClickThrough() {
        guard let content = panel.contentView else { return }
        let p = panel.convertPoint(fromScreen: NSEvent.mouseLocation)
        let flipped = CGPoint(x: p.x, y: content.bounds.height - p.y)
        let inside = store.hitRegions.values.contains { $0.insetBy(dx: -2, dy: -2).contains(flipped) }
        if panel.ignoresMouseEvents == inside { panel.ignoresMouseEvents = !inside }
    }

    private var snapCount = 0

    /// Debug aid: with CLAUDIA_SNAPSHOT_DIR set, render the panel to PNG
    /// after every state change (no Screen Recording permission needed).
    private func debugSnapshot() {
        guard let dir = ProcessInfo.processInfo.environment["CLAUDIA_SNAPSHOT_DIR"] else { return }
        snapCount += 1
        let n = snapCount
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { [weak self] in
            guard let self, let view = self.panel.contentView,
                  let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
            view.cacheDisplay(in: view.bounds, to: rep)
            let name = String(format: "%02d-%@.png", n, self.store.state.mood.rawValue)
            try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent(name))
        }
    }

    private func crabClicked() {
        if store.topPrompt != nil {
            focusCard()
        } else {
            store.expanded.toggle()
        }
    }

    private func focusCard() {
        if hidden { toggleHidden() }
        panel.orderFrontRegardless()
        panel.makeKey()
    }

    /// Number keys / Return / Escape drive the top card while the panel is
    /// key — unless the user is typing in a text field.
    private func routeKey(_ e: NSEvent) -> NSEvent? {
        guard e.window === panel, store.topPrompt != nil else { return e }
        if panel.firstResponder is NSTextView {
            if e.keyCode == UInt16(kVK_Escape) { panel.makeFirstResponder(nil); return nil }
            return e
        }
        let mods = e.modifierFlags.intersection(.deviceIndependentFlagsMask)
        guard mods.subtracting([.numericPad, .function]).isEmpty else { return e }
        switch Int(e.keyCode) {
        case kVK_Return, kVK_ANSI_KeypadEnter: store.press(.confirm); return nil
        case kVK_Escape: store.press(.cancel); return nil
        default:
            if let c = e.charactersIgnoringModifiers, let n = Int(c), (1...9).contains(n) {
                store.press(.number(n))
                return nil
            }
        }
        return e
    }

    // MARK: notifications

    /// Notifications only fire while the crab is hidden, so that is when we
    /// ask. macOS shows the prompt once; later calls just return the answer.
    private func requestNotificationPermission() {
        guard notificationsAvailable else { return }
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    private func notify(_ p: PromptView) {
        guard notificationsAvailable else { return }
        let c = UNMutableNotificationContent()
        c.title = "Claude needs you · \(p.project)"
        switch p.kind {
        case let .permission(pp): c.body = "\(pp.title)\(pp.subtitle.map { ": \($0)" } ?? "")"
        case let .question(qs): c.body = qs.first?.question ?? "Claude has a question"
        case .plan: c.body = "A plan is ready for review"
        }
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "prompt-\(p.id)", content: c, trigger: nil))
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler done: @escaping () -> Void) {
        Task { @MainActor in self.focusCard() }
        done()
    }

    // MARK: menu bar

    private func setUpStatusItem() {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        statusItem.button?.image = SpriteSheet.shared.menuBarImage()
        statusItem.button?.toolTip = "Claudia"
        let menu = NSMenu()
        menu.delegate = self
        statusItem.menu = menu
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        let status = NSMenuItem(title: store.connected ? store.state.headline : "Daemon not connected", action: nil, keyEquivalent: "")
        status.isEnabled = false
        menu.addItem(status)
        menu.addItem(.separator())
        add(menu, hidden ? "Show Crab" : "Hide Crab", #selector(toggleHidden))
        add(menu, "Do Not Disturb", #selector(toggleDnd)).state = store.state.dnd ? .on : .off
        add(menu, "Reset Position", #selector(resetPosition))
        menu.addItem(.separator())
        add(menu, "Install Claude Code Hooks…", #selector(installHooks))
        add(menu, "Uninstall Claude Code Hooks…", #selector(uninstallHooks))
        add(menu, "Launch at Login", #selector(toggleLogin)).state = SMAppService.mainApp.status == .enabled ? .on : .off
        menu.addItem(.separator())
        add(menu, "Quit Claudia", #selector(quit), key: "q")
    }

    @discardableResult
    private func add(_ menu: NSMenu, _ title: String, _ sel: Selector, key: String = "") -> NSMenuItem {
        let item = NSMenuItem(title: title, action: sel, keyEquivalent: key)
        item.target = self
        menu.addItem(item)
        return item
    }

    @objc func toggleHidden() {
        hidden.toggle()
        if hidden {
            requestNotificationPermission()
            panel.orderOut(nil)
        } else {
            panel.orderFrontRegardless()
        }
    }

    @objc func toggleDnd() { client.setDnd(!store.state.dnd) }
    @objc func resetPosition() { panel.resetPosition() }
    @objc func quit() { NSApp.terminate(nil) }

    @objc func toggleLogin() {
        do {
            if SMAppService.mainApp.status == .enabled { try SMAppService.mainApp.unregister() }
            else { try SMAppService.mainApp.register() }
        } catch {
            alert("Launch at Login failed", "\(error.localizedDescription)\n\nThis only works when Claudia runs as an app bundle (Claudia.app).")
        }
    }

    @objc func installHooks() {
        let ok = confirm("Install Claude Code hooks?",
                         "Claudia will add hooks to ~/.claude/settings.json so it can see what Claude is doing and answer prompts. Your existing settings and hooks are kept, and a backup is saved next to the file.")
        if ok { runDaemonCommand(["install-hooks"] + hookBinArgs()) }
    }

    @objc func uninstallHooks() {
        if confirm("Remove Claudia's hooks?", "Only Claudia's entries are removed from ~/.claude/settings.json.") {
            runDaemonCommand(["uninstall-hooks"])
        }
    }

    private func hookBinArgs() -> [String] {
        guard let shim = DaemonClient.binary("claudia-hook") else { return [] }
        return ["--hook-bin", shim.path]
    }

    private func runDaemonCommand(_ args: [String]) {
        guard let bin = DaemonClient.binary("claudiad") else {
            alert("claudiad not found", "Build it with cargo, or run the bundled Claudia.app.")
            return
        }
        let p = Process()
        let pipe = Pipe()
        p.executableURL = bin
        p.arguments = args
        p.standardOutput = pipe
        p.standardError = pipe
        do {
            try p.run()
            p.waitUntilExit()
            let out = String(data: pipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            alert(p.terminationStatus == 0 ? "Done" : "Failed", out.isEmpty ? "(no output)" : out)
        } catch {
            alert("Failed", error.localizedDescription)
        }
    }

    private func confirm(_ title: String, _ text: String) -> Bool {
        NSApp.activate(ignoringOtherApps: true)
        let a = NSAlert()
        a.messageText = title
        a.informativeText = text
        a.addButton(withTitle: "Continue")
        a.addButton(withTitle: "Cancel")
        return a.runModal() == .alertFirstButtonReturn
    }

    private func alert(_ title: String, _ text: String) {
        NSApp.activate(ignoringOtherApps: true)
        let a = NSAlert()
        a.messageText = title
        a.informativeText = text
        a.runModal()
    }
}
