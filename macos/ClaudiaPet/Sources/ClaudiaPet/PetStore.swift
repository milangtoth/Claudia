import Foundation
import SwiftUI

enum KeyCommand: Equatable {
    case number(Int)   // 1-based
    case confirm       // Return
    case cancel        // Escape
}

/// Observable app state shared by all views.
@MainActor
final class PetStore: ObservableObject {
    @Published var state: StateSnapshot = .empty
    @Published var connected = false
    /// Short-lived reaction after the pet answered something.
    @Published var celebrateUntil: Date = .distantPast
    @Published var expanded = false
    /// Crab sits on the left half of the screen → lay content out leading.
    @Published var anchorLeading = false
    /// Incremented for every key press routed to the top card.
    @Published var keyTick = 0
    private(set) var lastKey: KeyCommand?
    /// Frames of clickable elements, keyed by name (not @Published: read
    /// on mouse moves, never drives rendering).
    var hitRegions: [String: CGRect] = [:]

    let client: DaemonClient

    init(client: DaemonClient) {
        self.client = client
    }

    var topPrompt: PromptView? { state.prompts.first }

    func session(for prompt: PromptView) -> SessionView? {
        state.sessions.first { $0.id == prompt.sessionId }
    }

    func press(_ key: KeyCommand) {
        lastKey = key
        keyTick += 1
    }

    func noteResolved(by: String) {
        if by == "pet" { celebrateUntil = Date().addingTimeInterval(1.6) }
    }

    /// Claude is stopped by a usage limit and nothing needs the user:
    /// show the exhausted crab (needs-input still wins).
    var showsExhausted: Bool {
        connected && state.usage?.exhausted != nil && state.mood != .needsInput
    }

    /// Mood with local reactions layered on top.
    var displayMood: Mood {
        if !connected { return .sleeping }
        if state.mood != .needsInput && Date() < celebrateUntil { return .done }
        return state.mood
    }
}
