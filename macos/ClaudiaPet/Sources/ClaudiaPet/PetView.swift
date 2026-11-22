import SwiftUI

/// Root view: card / bubble stacked above the crab. The panel resizes to
/// exactly fit this view (see FittingHostingView).
struct PetView: View {
    @EnvironmentObject var store: PetStore
    let onCrabClick: () -> Void
    /// Hovering the crab (shows the status bubble). Turns off only after a
    /// short grace period: a hover that flickered off for a moment while the
    /// panel resized would otherwise hide the bubble and start a loop.
    @State private var hover = false
    @State private var hoverOffTask: Task<Void, Never>?
    static let shadowMargin: CGFloat = 22
    static let hoverGrace: Duration = .milliseconds(350)

    var body: some View {
        let s = store.state
        VStack(alignment: store.anchorLeading ? .leading : .trailing, spacing: bubbleSpacing) {
            if let top = store.topPrompt {
                PromptCard(prompt: top, queueCount: s.prompts.count)
                    .background(HitRegion(id: "card"))
                    .id(top.id)
                    .transition(.scale(scale: 0.9, anchor: store.anchorLeading ? .bottomLeading : .bottomTrailing).combined(with: .opacity))
            } else if store.expanded {
                SessionList()
                    .background(HitRegion(id: "sessions"))
            } else {
                // Always laid out, only faded: showing it on hover must not
                // change the content size, or the panel resizes under the
                // pointer and the crab jumps. Hidden, it is invisible and
                // click-through (no hit region).
                StatusBubble(hover: hover)
                    .opacity(showBubble ? 1 : 0)
                    .allowsHitTesting(showBubble)
                    .background { if showBubble { HitRegion(id: "bubble") } }
                    // Above the crab's transparent headroom it overlaps.
                    .zIndex(1)
            }
            DragHandle(onClick: onCrabClick) {
                CrabView(mood: store.displayMood, activityKind: s.focus?.activity?.kind,
                         exhausted: store.showsExhausted)
                    .opacity(s.dnd ? 0.55 : 1)
            }
            .background(HitRegion(id: "crab"))
            .onHover { setHover($0) }
            .help(s.headline)
        }
        // Room for card/bubble shadows (radius 10, y 4) to fade out fully.
        // Transparent margins pass clicks through (see AppDelegate).
        .padding(PetView.shadowMargin)
        .fixedSize()
        // Pin the content to the crab's corner of the window. The panel
        // resizes one runloop after the content changes size; until then a
        // centred layout would shift the crab by half the change (the
        // "jump"). Pinned, the crab stays put on screen throughout.
        .frame(maxWidth: .infinity, maxHeight: .infinity,
               alignment: store.anchorLeading ? .bottomLeading : .bottomTrailing)
        .animation(.spring(duration: 0.3), value: store.topPrompt?.id)
        .animation(.easeInOut(duration: 0.2), value: showBubble)
    }

    private func setHover(_ on: Bool) {
        hoverOffTask?.cancel()
        if on {
            hover = true
        } else {
            hoverOffTask = Task { @MainActor in
                try? await Task.sleep(for: PetView.hoverGrace)
                if !Task.isCancelled { hover = false }
            }
        }
    }

    /// Sit the bubble just above the highest pixel the current animation
    /// draws, not above the sprite's empty headroom. Cards keep the full
    /// gap. Depends on the mood only, never on hover.
    private var bubbleSpacing: CGFloat {
        guard store.topPrompt == nil, !store.expanded else { return 6 }
        let sheet = SpriteSheet.shared
        let name = sheet.animationName(mood: store.displayMood, activity: store.state.focus?.activity?.kind,
                                       exhausted: store.showsExhausted)
        return 6 - CGFloat(sheet.emptyRowsAbove(name)) * 4
    }

    private var showBubble: Bool {
        if hover || store.showsExhausted { return true }
        switch store.displayMood {
        case .sleeping, .idle: return false
        default: return true
        }
    }
}

/// As wide as its content, up to `maxWidth`, and as tall as the content is
/// when wrapped at that width. (A plain `.frame(maxWidth:)` inside the
/// panel's `.fixedSize()` reports the one-line height: the panel was then
/// sized for one line, the text wrapped to two, and the extra line pushed
/// the crab down out of the window.)
struct CappedWidth: Layout {
    let maxWidth: CGFloat

    private func width(_ proposal: ProposedViewSize, _ subviews: Subviews) -> CGFloat {
        let ideal = subviews.map { $0.sizeThatFits(.unspecified).width }.max() ?? 0
        return min(ideal, maxWidth, proposal.width ?? .infinity)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(proposal, subviews)
        let h = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }.max() ?? 0
        return CGSize(width: w, height: h)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for v in subviews {
            v.place(at: bounds.origin, anchor: .topLeading,
                    proposal: ProposedViewSize(width: bounds.width, height: bounds.height))
        }
    }
}

struct StatusBubble: View {
    @EnvironmentObject var store: PetStore
    let hover: Bool
    static let maxWidth: CGFloat = 300

    var body: some View {
        let s = store.state
        CappedWidth(maxWidth: Self.maxWidth - 24) { content(s) }
            .padding(.horizontal, 12).padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(.regularMaterial)
                .shadow(color: .black.opacity(0.2), radius: 6, y: 2))
    }

    private func content(_ s: StateSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 6) {
                Text(store.connected ? s.headline : "Looking for Claudia daemon…")
                    .font(.callout.weight(.medium))
                    .lineLimit(2)
                if s.mood == .done, let f = s.focus {
                    Button { store.client.dismiss(f.id) } label: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                    .help("Dismiss")
                }
            }
            if s.mood == .done, let msg = s.focus?.lastMessage {
                Text(msg).font(.caption).foregroundStyle(.secondary).lineLimit(4)
            }
            if store.showsExhausted, let e = s.usage?.exhausted {
                Text(e.resetDate.map { "Resets \(UsageFormat.reset($0))" }
                     ?? (e.autoResume ? "Claude resumes when the limit resets" : "Waiting for the limit to reset"))
                    .font(.caption).foregroundStyle(.secondary)
            } else if let u = s.usage, u.hasPercentages {
                Text(UsageFormat.summary(u)).font(.caption).foregroundStyle(.secondary)
            }
            if s.dnd {
                Text("Do Not Disturb — prompts go to the Claude app").font(.caption2).foregroundStyle(.secondary)
            }
        }
    }
}

struct SessionList: View {
    @EnvironmentObject var store: PetStore

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Claude sessions").font(.headline)
            if store.state.sessions.isEmpty {
                Text("No active sessions").font(.callout).foregroundStyle(.secondary)
            }
            ForEach(store.state.sessions) { s in
                HStack(alignment: .top, spacing: 8) {
                    Circle().fill(color(s.mood)).frame(width: 8, height: 8).padding(.top, 5)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.title ?? s.project).font(.callout.weight(.medium)).lineLimit(1)
                        Text(line(s)).font(.caption).foregroundStyle(.secondary).lineLimit(2)
                    }
                    Spacer(minLength: 0)
                    if s.mood == .done {
                        Button("Clear") { store.client.dismiss(s.id) }.buttonStyle(.link).font(.caption)
                    }
                }
            }
        }
        .padding(14)
        .frame(width: 320, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(.regularMaterial)
            .shadow(color: .black.opacity(0.25), radius: 10, y: 4))
    }

    private func line(_ s: SessionView) -> String {
        let what: String
        switch s.mood {
        case .working: what = s.activity?.text ?? "Working"
        case .thinking: what = "Thinking…"
        case .needsInput: what = s.awaitingApp ? "Waiting for you in Claude" : "Needs your answer"
        case .done: what = s.lastMessage ?? "Done"
        case .error: what = "Hit an error"
        case .compacting: what = "Compacting"
        case .idle: what = "Idle"
        case .sleeping: what = "Asleep"
        }
        return "\(s.project) · \(what)"
    }

    private func color(_ m: Mood) -> Color {
        switch m {
        case .needsInput: return .orange
        case .working, .thinking, .compacting: return claudeOrange
        case .done: return .green
        case .error: return .red
        case .idle, .sleeping: return .gray
        }
    }
}

/// Lets the user drag the whole panel by the crab, and click it.
struct DragHandle<Content: View>: NSViewRepresentable {
    let onClick: () -> Void
    @ViewBuilder let content: Content

    func makeNSView(context: Context) -> DragHostView<Content> {
        let v = DragHostView(rootView: content)
        v.onClick = onClick
        return v
    }

    func updateNSView(_ v: DragHostView<Content>, context: Context) {
        v.rootView = content
        v.onClick = onClick
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: DragHostView<Content>, context: Context) -> CGSize? {
        nsView.fittingSize
    }
}

final class DragHostView<Content: View>: NSHostingView<Content> {
    var onClick: (() -> Void)?
    private var start: NSPoint?
    private var origin: NSPoint?
    private var moved = false

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) {
        start = NSEvent.mouseLocation
        origin = window?.frame.origin
        moved = false
    }

    override func mouseDragged(with event: NSEvent) {
        guard let start, let origin, let window else { return }
        let p = NSEvent.mouseLocation
        let dx = p.x - start.x, dy = p.y - start.y
        if abs(dx) + abs(dy) > 3 { moved = true }
        if moved { window.setFrameOrigin(NSPoint(x: origin.x + dx, y: origin.y + dy)) }
    }

    override func mouseUp(with event: NSEvent) {
        if moved {
            (window as? PetPanel)?.didFinishDrag()
        } else {
            onClick?()
        }
        start = nil
    }
}

/// Records an interactive element's frame (window coordinates, top-left
/// origin) so the panel can let clicks fall through everywhere else.
///
/// Each view instance registers under its own key: when one card replaces
/// another, SwiftUI may run the new card's onAppear before the old card's
/// onDisappear, and a shared key would let the old card delete the new
/// card's region (leaving the new card click-through).
struct HitRegion: View {
    let id: String
    @EnvironmentObject var store: PetStore
    @State private var key = UUID().uuidString

    var body: some View {
        GeometryReader { g in
            let f = g.frame(in: .global)
            let k = "\(id)#\(key)"
            Color.clear
                .onAppear { store.hitRegions[k] = f }
                .onChange(of: f) { _, new in store.hitRegions[k] = new }
                .onDisappear { store.hitRegions[k] = nil }
        }
    }
}
