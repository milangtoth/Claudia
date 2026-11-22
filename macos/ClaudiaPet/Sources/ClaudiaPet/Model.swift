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

    static let empty = StateSnapshot(protocol: 1, mood: .sleeping, headline: "Zzz…", focusSession: nil,
                                     sessions: [], prompts: [], dnd: false)

    var focus: SessionView? { sessions.first { $0.id == focusSession } }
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
