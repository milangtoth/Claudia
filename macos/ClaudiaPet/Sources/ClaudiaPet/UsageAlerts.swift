import Foundation
import UserNotifications

/// Usage alert thresholds (Settings → Usage).
struct UsageAlertSettings: Equatable {
    var enabled = true
    var warnPercent: Double = 80
    var criticalPercent: Double = 95

    static let enabledKey = "usageAlerts"
    static let warnKey = "usageWarnPercent"
    static let criticalKey = "usageCriticalPercent"

    static func load(_ d: UserDefaults = .standard) -> UsageAlertSettings {
        var s = UsageAlertSettings()
        if d.object(forKey: enabledKey) != nil { s.enabled = d.bool(forKey: enabledKey) }
        if d.object(forKey: warnKey) != nil { s.warnPercent = d.double(forKey: warnKey) }
        if d.object(forKey: criticalKey) != nil { s.criticalPercent = d.double(forKey: criticalKey) }
        return s
    }
}

struct UsageAlert: Equatable {
    enum Level: Int, Codable, Comparable {
        case warn = 1, critical, exhausted
        static func < (a: Level, b: Level) -> Bool { a.rawValue < b.rawValue }
    }

    let window: String   // "five_hour", "seven_day", "spend", or "exhausted"
    let label: String
    let level: Level
    let percent: Double
    let resetsAt: Date?

    var title: String {
        switch level {
        case .exhausted: return "Claude usage limit reached"
        case .critical: return "Claude \(label) usage at \(Int(percent.rounded()))%"
        case .warn: return "Claude \(label) usage at \(Int(percent.rounded()))%"
        }
    }

    var body: String {
        guard let r = resetsAt else {
            return level == .exhausted ? "Claude stops until the limit resets." : "Almost at the limit."
        }
        return "Resets \(UsageFormat.reset(r))."
    }
}

/// Decides which usage alerts to send: once per window, level and reset
/// period. Pure apart from the state it is given, so it can be tested.
struct UsageAlertState: Codable, Equatable {
    struct Sent: Codable, Equatable {
        var level: UsageAlert.Level
        /// Unix seconds of the window's reset (or the exhaustion's start).
        var period: UInt64?
    }

    var sent: [String: Sent] = [:]

    mutating func evaluate(_ usage: Usage?, settings: UsageAlertSettings) -> [UsageAlert] {
        guard settings.enabled, let usage else { return [] }
        var out: [UsageAlert] = []

        for w in usage.windows {
            let level: UsageAlert.Level? =
                w.percent >= settings.criticalPercent ? .critical : w.percent >= settings.warnPercent ? .warn : nil
            let period = w.resetsAt.map { UInt64($0.timeIntervalSince1970) }
            guard let level else {
                sent[w.id] = nil  // below the thresholds: alert again next time
                continue
            }
            if let prior = sent[w.id], prior.period == period, prior.level >= level {
                // Already told; if usage fell back a level, remember the
                // lower one so a later rise alerts again.
                if prior.level > level { sent[w.id] = Sent(level: level, period: period) }
                continue
            }
            sent[w.id] = Sent(level: level, period: period)
            out.append(UsageAlert(window: w.id, label: w.label, level: level, percent: w.percent, resetsAt: w.resetsAt))
        }

        if let e = usage.exhausted {
            let period = e.sinceMs / 1000
            if sent["exhausted"]?.period != period {
                sent["exhausted"] = Sent(level: .exhausted, period: period)
                out.append(UsageAlert(window: "exhausted", label: "usage", level: .exhausted, percent: 100,
                                      resetsAt: e.resetDate))
            }
        } else {
            sent["exhausted"] = nil
        }
        return out
    }
}

/// Sends usage notifications (not during Do Not Disturb) and remembers
/// what was sent across restarts.
@MainActor
final class UsageAlerts {
    private let defaults: UserDefaults
    private var state: UsageAlertState
    private static let stateKey = "usageAlertState"
    var canNotify: () -> Bool = { true }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let data = defaults.data(forKey: Self.stateKey),
           let s = try? JSONDecoder().decode(UsageAlertState.self, from: data) {
            state = s
        } else {
            state = UsageAlertState()
        }
    }

    func process(_ usage: Usage?, dnd: Bool) {
        let before = state
        let alerts = state.evaluate(usage, settings: .load(defaults))
        if state != before, let data = try? JSONEncoder().encode(state) {
            defaults.set(data, forKey: Self.stateKey)
        }
        // During Do Not Disturb the alert counts as sent: the crab still
        // shows the exhausted look, and there is no backlog afterwards.
        guard !dnd, !alerts.isEmpty, canNotify() else { return }
        // Asks only the first time a usage notification is actually due.
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { granted, _ in
            guard granted else { return }
            let center = UNUserNotificationCenter.current()
            for a in alerts {
                let c = UNMutableNotificationContent()
                c.title = a.title
                c.body = a.body
                if a.level != .warn { c.sound = .default }
                center.add(UNNotificationRequest(identifier: "usage-\(a.window)", content: c, trigger: nil))
            }
        }
    }
}
