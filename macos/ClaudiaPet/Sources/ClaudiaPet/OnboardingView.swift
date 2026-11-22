import SwiftUI

/// First-run setup: Welcome → Claude Code → Notifications → Usage →
/// Launch at Login → Done. Rerunnable from Settings → About.
struct OnboardingView: View {
    @ObservedObject var model: SettingsModel
    @ObservedObject var store: PetStore
    let onFinish: () -> Void
    @State private var step = 0
    private let steps = 6

    var body: some View {
        VStack(spacing: 0) {
            ZStack {
                switch step {
                case 0: welcome
                case 1: connect
                case 2: notifications
                case 3: usage
                case 4: login
                default: done
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .padding(.horizontal, 36).padding(.top, 28)

            StatusFooter(model: model)
            Divider()
            HStack {
                Text("Step \(step + 1) of \(steps)").font(.caption).foregroundStyle(.secondary)
                Spacer()
                if step > 0 && step < steps - 1 {
                    Button("Back") { step -= 1; model.message = nil }
                }
                Button(step == steps - 1 ? "Done" : "Continue") {
                    model.message = nil
                    if step == steps - 1 { onFinish() } else { step += 1 }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(model.busy != nil)
            }
            .padding(16)
        }
        .frame(width: 520, height: 440)
        .task { await model.refresh() }
    }

    private func header(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.title2.bold())
            Text(text).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var welcome: some View {
        VStack(spacing: 16) {
            CrabView(mood: .done, activityKind: nil)
                .accessibilityLabel("Claudia, waving")
            Text("Hi, I'm Claudia").font(.largeTitle.bold())
            Text("I sit on top of your windows and show what Claude Code is doing. When Claude needs you, I bring the question to you, so you can answer without switching apps.")
                .multilineTextAlignment(.center).foregroundStyle(.secondary)
        }
    }

    private var connect: some View {
        VStack(alignment: .leading, spacing: 16) {
            header("Connect Claude Code",
                   "Claudia adds hooks to ~/.claude/settings.json so it can see what Claude is doing and answer its prompts. Your other settings and hooks are kept, and a backup is saved next to the file.")
            HStack {
                if model.status?.hooks.installed == true && model.status?.needsRepair == false {
                    StatusDot(kind: .ok, text: "Connected to Claude Code")
                } else {
                    Button("Connect Claude Code") { Task { await model.installHooks() } }
                        .controlSize(.large)
                        .disabled(model.busy != nil)
                }
                Spacer()
            }
            Text("Claude sessions pick up the hooks automatically. You can remove them any time in Settings → Claude Code.")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private var notifications: some View {
        VStack(alignment: .leading, spacing: 16) {
            header("Notifications",
                   "When the crab is hidden, Claudia can tell you that Claude needs you. Usage alerts use notifications too.")
            HStack {
                switch model.notificationStatus {
                case .authorized, .provisional, .ephemeral:
                    StatusDot(kind: .ok, text: "Notifications allowed")
                case .denied:
                    StatusDot(kind: .warn, text: "Notifications are off")
                    Button("Open System Settings…") { model.openNotificationSettings() }
                default:
                    if model.notificationsAvailable {
                        Button("Allow Notifications") { Task { await model.requestNotifications() } }
                            .controlSize(.large)
                    } else {
                        StatusDot(kind: .off, text: "Not available in a development build")
                    }
                }
                Spacer()
            }
            Text("Optional: Claudia works without them.").font(.caption).foregroundStyle(.secondary)
        }
    }

    private var usage: some View {
        VStack(alignment: .leading, spacing: 16) {
            header("Usage",
                   "Claudia shows how much of your Claude plan you’ve used, warns you at 80% and 95%, and shows a tired crab when you hit the limit. It reads the numbers Claude Code already keeps, so there’s nothing to set up.")
            HStack {
                if model.status?.statusline.installed == true {
                    StatusDot(kind: .ok, text: "Live terminal updates on")
                } else {
                    Button("Also Get Live Updates in the Terminal") { Task { await model.installStatusline() } }
                        .disabled(model.busy != nil || model.status == nil)
                }
                Spacer()
            }
            Text("Optional, for people who use Claude Code in a terminal. Claudia sits in front of the statusline there; your own statusline keeps working and comes back exactly if you turn this off.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    private var login: some View {
        VStack(alignment: .leading, spacing: 16) {
            header("Start with your Mac", "Open Claudia automatically when you log in.")
            Toggle("Launch Claudia at login",
                   isOn: Binding(get: { model.launchAtLogin }, set: { model.setLaunchAtLogin($0) }))
                .toggleStyle(.switch)
        }
    }

    private var done: some View {
        VStack(alignment: .leading, spacing: 14) {
            header("You're all set", "A few things worth knowing:")
            tip("cursorarrow.click", "Click the crab to see your Claude sessions.")
            tip("hand.draw", "Drag the crab anywhere on screen.")
            tip("keyboard", "Press ⌥⌘C to jump to a waiting prompt, then 1–9, Return or Esc.")
            tip("menubar.rectangle", "Settings and Do Not Disturb live in the crab icon in the menu bar.")
        }
    }

    private func tip(_ icon: String, _ text: String) -> some View {
        HStack(spacing: 10) {
            Image(systemName: icon).frame(width: 22).foregroundStyle(claudeOrange).accessibilityHidden(true)
            Text(text)
        }
    }
}
