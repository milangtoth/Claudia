import AppKit
import SwiftUI

/// Settings → General / Claude Code / Usage / About.
struct SettingsView: View {
    @ObservedObject var model: SettingsModel
    @ObservedObject var store: PetStore

    var body: some View {
        TabView {
            GeneralTab(model: model, store: store).tabItem { Label("General", systemImage: "gearshape") }
            ClaudeCodeTab(model: model, store: store).tabItem { Label("Claude Code", systemImage: "terminal") }
            UsageTab(model: model, store: store).tabItem { Label("Usage", systemImage: "gauge.with.dots.needle.50percent") }
            AboutTab(model: model).tabItem { Label("About", systemImage: "info.circle") }
        }
        .frame(width: 520)
        .safeAreaInset(edge: .bottom) { StatusFooter(model: model) }
        .task { await model.refresh() }
    }
}

/// Spinner while an action runs, then its result.
struct StatusFooter: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        if let busy = model.busy {
            HStack(spacing: 6) {
                ProgressView().controlSize(.small)
                Text("\(busy)…").font(.callout).foregroundStyle(.secondary)
                Spacer()
            }
            .padding(.horizontal, 20).padding(.bottom, 12)
        } else if let m = model.message {
            HStack(alignment: .top, spacing: 6) {
                Image(systemName: model.messageIsError ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                    .foregroundStyle(model.messageIsError ? .orange : .green)
                Text(m).font(.callout).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                Spacer()
            }
            .padding(.horizontal, 20).padding(.bottom, 12)
        }
    }
}

/// A green/grey/orange dot with a label.
struct StatusDot: View {
    enum Kind { case ok, off, warn }
    let kind: Kind
    let text: String

    var body: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(kind == .ok ? Color.green : kind == .warn ? Color.orange : Color.secondary.opacity(0.5))
                .frame(width: 8, height: 8)
                .accessibilityHidden(true)
            Text(text)
        }
    }
}

// MARK: - General

private struct GeneralTab: View {
    @ObservedObject var model: SettingsModel
    @ObservedObject var store: PetStore
    @State private var hidden = false

    var body: some View {
        Form {
            Section {
                Toggle("Show the crab", isOn: Binding(get: { !hidden }, set: { hidden = !$0; model.setHidden(!$0) }))
                Toggle("Do Not Disturb", isOn: Binding(get: { store.state.dnd }, set: { store.client.setDnd($0) }))
                Text("Do Not Disturb sends prompts to the Claude app and silences notifications. The crab keeps reacting.")
                    .font(.caption).foregroundStyle(.secondary)
                Button("Reset Crab Position") { model.resetPosition() }
            }
            Section("Alerts") {
                Toggle("Play a sound when Claude needs you",
                       isOn: Binding(get: { model.promptSound }, set: { model.setPromptSound($0) }))
                notificationsRow
            }
            Section {
                Toggle("Launch Claudia at login",
                       isOn: Binding(get: { model.launchAtLogin }, set: { model.setLaunchAtLogin($0) }))
            }
        }
        .formStyle(.grouped)
        .onAppear { hidden = model.isHidden() }
    }

    @ViewBuilder private var notificationsRow: some View {
        if !model.notificationsAvailable {
            StatusDot(kind: .off, text: "Notifications need Claudia.app (not available in a dev build)")
        } else {
            LabeledContent {
                switch model.notificationStatus {
                case .authorized, .provisional, .ephemeral:
                    Button("Notification Settings…") { model.openNotificationSettings() }
                case .denied:
                    Button("Open System Settings…") { model.openNotificationSettings() }
                default:
                    Button("Allow Notifications") { Task { await model.requestNotifications() } }
                }
            } label: {
                switch model.notificationStatus {
                case .authorized, .provisional, .ephemeral: StatusDot(kind: .ok, text: "Notifications on")
                case .denied: StatusDot(kind: .warn, text: "Notifications are off in System Settings")
                default: StatusDot(kind: .off, text: "Notifications not set up")
                }
            }
            Text("Used for prompts while the crab is hidden, and for usage alerts.")
                .font(.caption).foregroundStyle(.secondary)
        }
    }
}

// MARK: - Claude Code

private struct ClaudeCodeTab: View {
    @ObservedObject var model: SettingsModel
    @ObservedObject var store: PetStore

    var body: some View {
        Form {
            Section("Connection") {
                LabeledContent {
                    HStack {
                        if model.status?.hooks.installed == true {
                            Button("Uninstall") { Task { await model.uninstallHooks() } }
                        }
                        Button(model.status?.hooks.installed == true ? "Reinstall" : "Install Hooks") {
                            Task { await model.installHooks() }
                        }
                    }
                    .disabled(model.busy != nil)
                } label: {
                    hooksStatus
                }
                LabeledContent {
                    Button("Restart") { Task { await model.restartDaemon() } }.disabled(model.busy != nil)
                } label: {
                    if store.connected {
                        StatusDot(kind: .ok, text: "Daemon running\(model.status?.daemon.version.map { " (\($0))" } ?? "")")
                    } else {
                        StatusDot(kind: .warn, text: "Daemon not connected")
                    }
                }
                if model.status?.needsRepair == true || (!store.connected && model.status?.hooks.installed == true) {
                    Button("Repair Connection") { Task { await model.repairConnection() } }
                        .disabled(model.busy != nil)
                }
            }
            Section("Behaviour") {
                Toggle("Answer questions and plans from the crab in the desktop app",
                       isOn: flag(\.interceptPretoolusePrompts, "intercept_pretooluse_prompts"))
                Text("Holds AskUserQuestion and ExitPlanMode until you answer on the crab. Turn on if those prompts never reach the crab; the Claude app waits for the crab while one is open.")
                    .font(.caption).foregroundStyle(.secondary)
                Toggle("Log hook events (debugging)", isOn: flag(\.logEvents, "log_events"))
                Text("Writes every hook payload, including commands and file contents, to ~/.claudia/events.jsonl.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Section("Ports") {
                TextField("Pet connection (WebSocket)", text: $model.wsPortText)
                TextField("Claude Code hooks", text: $model.hookPortText)
                HStack {
                    Button("Apply") { Task { await model.applyPorts() } }
                    Button("Use Defaults") { Task { await model.resetPorts() } }
                    Spacer()
                }
                .disabled(model.busy != nil)
                Text("Only change these if another app uses ports 47823/47824. Both stay on this Mac (127.0.0.1).")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Section("Troubleshooting") {
                HStack {
                    Button("Copy Diagnostics") { Task { await model.copyDiagnostics() } }
                    Button("Show Claude Settings File") {
                        if let p = model.status?.hooks.settings {
                            NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: p)])
                        }
                    }
                }
                if let e = model.status?.config.error {
                    StatusDot(kind: .warn, text: e)
                }
            }
        }
        .formStyle(.grouped)
    }

    @ViewBuilder private var hooksStatus: some View {
        switch model.status {
        case nil: StatusDot(kind: .off, text: "Checking…")
        case let s? where s.needsRepair: StatusDot(kind: .warn, text: "Hooks installed, but the hook program is missing")
        case let s? where s.hooks.installed: StatusDot(kind: .ok, text: "Hooks installed")
        default: StatusDot(kind: .off, text: "Hooks not installed")
        }
    }

    private func flag(_ key: KeyPath<ClaudiadCLI.Status.Config, Bool>, _ name: String) -> Binding<Bool> {
        Binding(
            get: { model.status?.config[keyPath: key] ?? false },
            set: { on in Task { await model.setFlag(name, on) } }
        )
    }
}

// MARK: - Usage

private struct UsageTab: View {
    @ObservedObject var model: SettingsModel
    @ObservedObject var store: PetStore

    var body: some View {
        Form {
            Section("Where usage comes from") {
                Toggle(isOn: Binding(
                    get: { model.status?.config.usageFromClaudeCode ?? true },
                    set: { on in Task { await model.setFlag("usage_from_claude_code", on) } }
                )) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Read Claude Code’s usage")
                        Text("Claude Code keeps your latest usage in ~/.claude.json, including in the desktop app. Claudia only reads it. It isn’t a documented format, so a Claude Code update could stop it working.")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                }
                .disabled(model.busy != nil || model.status == nil)
                LabeledContent {
                    HStack {
                        if model.status?.statusline.installed == true {
                            Button("Turn Off") { Task { await model.uninstallStatusline() } }
                        } else {
                            Button("Turn On") { Task { await model.installStatusline() } }
                        }
                    }
                    .disabled(model.busy != nil || model.status == nil)
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Live updates from the terminal")
                        Text(model.status?.statusline.installed == true
                             ? "On: Claudia reads the statusline of terminal sessions, then shows your own statusline as before."
                             : "Optional. In terminal sessions, the statusline gets usage after every reply. Claudia can sit in front of it; your own statusline keeps working and comes back exactly when you turn this off. The desktop app doesn’t run statuslines.")
                            .font(.caption).foregroundStyle(.secondary)
                    }
                }
                if model.messageIsError, model.message?.contains("--force") == true {
                    Button("Restore My Original Statusline Anyway") {
                        Task { await model.uninstallStatusline(force: true) }
                    }
                }
            }
            Section("Current usage") {
                currentUsage
            }
            Section("Alerts") {
                Toggle("Notify me about usage", isOn: $model.alertSettings.enabled)
                Stepper(value: $model.alertSettings.warnPercent, in: 50...99, step: 5) {
                    LabeledContent("Warning at", value: "\(Int(model.alertSettings.warnPercent))%")
                }
                .disabled(!model.alertSettings.enabled)
                Stepper(value: $model.alertSettings.criticalPercent, in: 55...100, step: 1) {
                    LabeledContent("Critical at", value: "\(Int(model.alertSettings.criticalPercent))%")
                }
                .disabled(!model.alertSettings.enabled)
                Text("One notification per level for each usage window, none during Do Not Disturb.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .onChange(of: model.alertSettings) { _, new in
            // Keep critical above warning.
            if new.criticalPercent <= new.warnPercent {
                model.alertSettings.criticalPercent = min(100, new.warnPercent + 1)
            }
            model.saveAlertSettings()
        }
    }

    @ViewBuilder private var currentUsage: some View {
        let u = store.state.usage
        if let e = u?.exhausted {
            StatusDot(kind: .warn, text: e.resetDate.map { "Limit reached · resets \(UsageFormat.reset($0))" } ?? "Limit reached")
        }
        if let u, u.hasPercentages {
            ForEach(u.windows, id: \.id) { w in
                VStack(alignment: .leading, spacing: 4) {
                    LabeledContent(w.label, value: "\(Int(w.percent.rounded()))%")
                    ProgressView(value: min(w.percent, 100), total: 100)
                        .tint(w.percent >= model.alertSettings.criticalPercent ? .red
                              : w.percent >= model.alertSettings.warnPercent ? .orange : .accentColor)
                    if let r = w.resetsAt {
                        Text("Resets \(UsageFormat.reset(r))").font(.caption).foregroundStyle(.secondary)
                    }
                }
                .accessibilityElement(children: .combine)
            }
            if let src = u.sourceDescription {
                Text(src).font(.caption).foregroundStyle(.secondary)
            }
        } else {
            Text(noPercentagesReason).font(.callout).foregroundStyle(.secondary)
        }
    }

    private var noPercentagesReason: String {
        let cacheOn = model.status?.config.usageFromClaudeCode ?? true
        if !cacheOn && model.status?.statusline.installed != true {
            return "Both sources are off. Turn one on to see percentages."
        }
        return "No usage yet. Claude Code reports it for Claude subscriptions (such as Pro or Max), after a session’s first reply."
    }
}

// MARK: - About

private struct AboutTab: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        VStack(spacing: 12) {
            Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 96, height: 96)
                .accessibilityHidden(true)
            Text("Claudia").font(.title.bold())
            Text("Version \(DaemonClient.appVersion)\(model.status.map { " · protocol \($0.protocol)" } ?? "")")
                .foregroundStyle(.secondary)
            Text("A desktop crab for Claude Code. Not affiliated with Anthropic.")
                .font(.callout).foregroundStyle(.secondary)
            HStack {
                Link("Website", destination: URL(string: "https://claudia.milantoth.dev")!)
                Link("Source on GitHub", destination: URL(string: "https://github.com/milangtoth/Claudia")!)
            }
            Button("Run Setup Assistant…") { model.openSetupAssistant() }
                .padding(.top, 8)
        }
        .frame(maxWidth: .infinity)
        .padding(30)
    }
}
