import Foundation

// Mirrors crates/claudia-protocol. Decoded with .convertFromSnakeCase.

enum Mood: String, Decodable {
    case sleeping, idle, done, thinking, compacting, working, error
    case needsInput = "needs_input"
}

struct Activity: Decodable, Equatable {
    let kind: String
    let text: String
}

struct SessionView: Decodable, Identifiable, Equatable {
    let id: String
    let project: String
    let cwd: String
    let title: String?
    let mood: Mood
    let activity: Activity?
    let lastMessage: String?
    let awaitingApp: Bool
    let updatedAtMs: UInt64
}

struct QuestionOption: Decodable, Equatable, Hashable {
    let label: String
    let description: String
}

struct Question: Decodable, Equatable {
    let question: String
    let header: String
    let options: [QuestionOption]
    let multiSelect: Bool
}

struct PermissionPrompt: Decodable, Equatable {
    let toolName: String
    let title: String
    let subtitle: String?
    let body: String?
    let bodyFormat: String
    let allowLabel: String
    let alwaysLabel: String?
    let denyLabel: String
}

enum PromptKind: Equatable {
    case permission(PermissionPrompt)
    case question([Question])
    case plan(String)
}

struct PromptView: Decodable, Identifiable, Equatable {
    let id: UInt64
    let sessionId: String
    let project: String
    let sessionTitle: String?
    let createdAtMs: UInt64
    let kind: PromptKind

    private enum Keys: String, CodingKey { case id, sessionId, project, sessionTitle, createdAtMs, kind, questions, plan }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        id = try c.decode(UInt64.self, forKey: .id)
        sessionId = try c.decode(String.self, forKey: .sessionId)
        project = try c.decode(String.self, forKey: .project)
        sessionTitle = try c.decodeIfPresent(String.self, forKey: .sessionTitle)
        createdAtMs = try c.decode(UInt64.self, forKey: .createdAtMs)
        switch try c.decode(String.self, forKey: .kind) {
        case "question": kind = .question(try c.decode([Question].self, forKey: .questions))
        case "plan": kind = .plan(try c.decode(String.self, forKey: .plan))
        default: kind = .permission(try PermissionPrompt(from: decoder))
        }
    }
}

struct StateSnapshot: Decodable, Equatable {
    let `protocol`: Int
    let mood: Mood
    let headline: String
    let focusSession: String?
    let sessions: [SessionView]
    let prompts: [PromptView]
    let dnd: Bool
    /// Absent from protocol-1 daemons.
    let usage: Usage?

    static let empty = StateSnapshot(protocol: 2, mood: .sleeping, headline: "Zzz…", focusSession: nil,
                                     sessions: [], prompts: [], dnd: false, usage: nil)

    var focus: SessionView? { sessions.first { $0.id == focusSession } }
}

/// Claude plan usage (statusline percentages, hook-reported limit).
struct Usage: Decodable, Equatable {
    let fiveHour: UsageWindow?
    let sevenDay: UsageWindow?
    let spend: SpendWindow?
    let exhausted: Exhaustion?
    let updatedAtMs: UInt64
    /// "statusline" or "claude_code"; nil from older daemons.
    var source: String? = nil

    var updatedAt: Date? { updatedAtMs > 0 ? Date(timeIntervalSince1970: TimeInterval(updatedAtMs) / 1000) : nil }

    /// "Claude Code's usage cache, 3 min ago".
    var sourceDescription: String? {
        guard hasPercentages else { return nil }
        let from: String
        switch source {
        case "claude_code": from = "From Claude Code"
        case "statusline": from = "From the statusline"
        default: from = "Updated"
        }
        guard let at = updatedAt else { return from }
        let rel = RelativeDateTimeFormatter()
        rel.unitsStyle = .full
        return "\(from), \(rel.localizedString(for: at, relativeTo: Date()))"
    }

    /// Percentages have arrived at least once.
    var hasPercentages: Bool { fiveHour != nil || sevenDay != nil || spend != nil }

    /// (id, label, percent, reset) for every reported window.
    var windows: [(id: String, label: String, percent: Double, resetsAt: Date?)] {
        var out: [(String, String, Double, Date?)] = []
        if let w = fiveHour { out.append(("five_hour", "5-hour", w.usedPercent, w.resetDate)) }
        if let w = sevenDay { out.append(("seven_day", "7-day", w.usedPercent, w.resetDate)) }
        if let w = spend { out.append(("spend", "Spend", w.usedPercent, w.resetsAt.map { Date(timeIntervalSince1970: TimeInterval($0)) })) }
        return out
    }
}

struct UsageWindow: Decodable, Equatable {
    let usedPercent: Double
    let resetsAt: UInt64?
    var resetDate: Date? { resetsAt.map { Date(timeIntervalSince1970: TimeInterval($0)) } }
}

struct SpendWindow: Decodable, Equatable {
    let usedPercent: Double
    let resetsAt: UInt64?
    let usedUsd: Double?
    let limitUsd: Double?
    let period: String?
}

struct Exhaustion: Decodable, Equatable {
    let limit: String
    let sinceMs: UInt64
    let resetsAt: UInt64?
    let autoResume: Bool
    var resetDate: Date? { resetsAt.map { Date(timeIntervalSince1970: TimeInterval($0)) } }
}

enum UsageFormat {
    /// "3:40 PM" today, "Tue 3:40 PM" within a week, else a short date.
    static func reset(_ d: Date, now: Date = Date()) -> String {
        let f = DateFormatter()
        let cal = Calendar.current
        if cal.isDate(d, inSameDayAs: now) {
            f.timeStyle = .short
            f.dateStyle = .none
        } else if d.timeIntervalSince(now) < 6 * 86_400 {
            f.setLocalizedDateFormatFromTemplate("EEE j:mm")
        } else {
            f.setLocalizedDateFormatFromTemplate("MMM d j:mm")
        }
        return f.string(from: d)
    }

    /// "5-hour 42% · 7-day 13%".
    static func summary(_ u: Usage) -> String {
        u.windows.map { "\($0.label) \(Int($0.percent.rounded()))%" }.joined(separator: " · ")
    }
}

/// Messages the daemon pushes.
struct ServerEnvelope: Decodable {
    let type: String
}

struct ResolvedMsg: Decodable {
    let id: UInt64
    let by: String
}

struct ErrorMsg: Decodable {
    let message: String
}

enum Wire {
    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()
}
