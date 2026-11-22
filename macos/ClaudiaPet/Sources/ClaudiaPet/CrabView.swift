import SwiftUI

/// The animated crab, played from the shared sprite sheet.
struct CrabView: View {
    let mood: Mood
    let activityKind: String?
    /// Claude is out of usage (the caller already gave needs-input priority).
    var exhausted = false
    var scale: CGFloat = 4

    @State private var queue: [String] = []
    @State private var started = Date()

    private var sheet: SpriteSheet { .shared }
    private var target: String { sheet.animationName(mood: mood, activity: activityKind, exhausted: exhausted) }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30)) { tl in
            let elapsed = Int(tl.date.timeIntervalSince(started) * 1000)
            let frame = sheet.frame(queue: queue.isEmpty ? [target] : queue, elapsedMs: elapsed)
            Canvas { ctx, _ in
                guard let frame else { return }
                var c = ctx
                sheet.draw(frame, in: &c, scale: scale)
            }
        }
        .frame(width: CGFloat(sheet.width) * scale, height: CGFloat(sheet.height) * scale)
        .onChange(of: StateKey(mood: mood, activity: activityKind, exhausted: exhausted)) { old, new in
            let next = sheet.animationName(mood: new.mood, activity: new.activity, exhausted: new.exhausted)
            if !new.exhausted,
               let oneShot = sheet.transition(from: (old.mood, old.activity), to: (new.mood, new.activity)) {
                queue = [oneShot, next]
            } else {
                queue = [next]
            }
            started = Date()
        }
        .accessibilityLabel("Claudia crab, \(mood.rawValue)")
    }

    private struct StateKey: Equatable {
        let mood: Mood
        let activity: String?
        let exhausted: Bool
    }
}

/// Debug: render every frame of every animation into one PNG
/// (`ClaudiaPet --render-sheet out.png`).
@MainActor
enum ContactSheet {
    static func render(to path: String, only: [String] = [], scale: CGFloat = 4) -> Bool {
        let sheet = SpriteSheet.shared
        let names = sheet.animations.keys.sorted().filter { n in only.isEmpty || only.contains { n.hasPrefix($0) } }
        let cellW = CGFloat(sheet.width) * scale, cellH = CGFloat(sheet.height) * scale
        let maxFrames = names.map { sheet.animations[$0]?.frames.count ?? 0 }.max() ?? 0
        let labelW: CGFloat = 150
        let view = VStack(alignment: .leading, spacing: 6) {
            ForEach(names, id: \.self) { name in
                let a = sheet.animations[name]!
                HStack(spacing: 6) {
                    Text(name).font(.system(size: 13, weight: .semibold, design: .monospaced))
                        .frame(width: labelW, alignment: .leading)
                    ForEach(Array(a.frames.enumerated()), id: \.offset) { i, f in
                        VStack(spacing: 1) {
                            Canvas { ctx, _ in
                                var c = ctx
                                sheet.draw(f, in: &c, scale: scale)
                            }
                            .frame(width: cellW, height: cellH)
                            .background(i % 2 == 0 ? Color(white: 0.93) : Color(white: 0.88))
                            Text("\(f.ms)ms").font(.system(size: 9, design: .monospaced)).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
        .padding(10)
        .frame(width: labelW + CGFloat(maxFrames) * (cellW + 6) + 30, alignment: .leading)
        .background(Color.white)
        let r = ImageRenderer(content: view)
        r.scale = 1
        guard let img = r.nsImage, let tiff = img.tiffRepresentation,
              let rep = NSBitmapImageRep(data: tiff),
              let png = rep.representation(using: .png, properties: [:]) else { return false }
        return (try? png.write(to: URL(fileURLWithPath: path))) != nil
    }
}
