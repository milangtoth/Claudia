// Renders the 1200×630 social preview (Open Graph image) from the shared
// sprite sheet: the name, one line, and a row of crabs.
//
//   swift tools/make_social_preview.swift assets/crab/crab.json site/og.png
//
// Re-run after changing tools/make_crab_sprites.py.

import AppKit

let args = CommandLine.arguments
guard args.count == 3, let data = FileManager.default.contents(atPath: args[1]),
      let sheet = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
      let palette = sheet["palette"] as? [String: String],
      let parts = sheet["parts"] as? [String: [String: Any]],
      let anims = sheet["animations"] as? [String: [String: Any]] else {
    FileHandle.standardError.write("usage: make_social_preview.swift crab.json out.png\n".data(using: .utf8)!)
    exit(1)
}

func color(_ hex: String) -> NSColor {
    var v: UInt64 = 0
    Scanner(string: String(hex.dropFirst())).scanHexInt64(&v)
    let a = hex.count > 7 ? CGFloat(v & 0xff) / 255 : 1
    let rgb = hex.count > 7 ? v >> 8 : v
    return NSColor(srgbRed: CGFloat((rgb >> 16) & 0xff) / 255, green: CGFloat((rgb >> 8) & 0xff) / 255,
                   blue: CGFloat(rgb & 0xff) / 255, alpha: a)
}

/// Draw frame `index` of `anim` with its top-left at `origin` (y down).
func drawCrab(_ anim: String, frame index: Int, at origin: CGPoint, scale: CGFloat, height H: CGFloat) {
    guard let frames = anims[anim]?["frames"] as? [[String: Any]], !frames.isEmpty,
          let layers = frames[index % frames.count]["layers"] as? [[Any]] else { return }
    for l in layers {
        guard let name = l[0] as? String, let dx = l[1] as? Int, let dy = l[2] as? Int,
              let p = parts[name], let rows = p["rows"] as? [String],
              let px = p["x"] as? Int, let py = p["y"] as? Int else { continue }
        for (y, row) in rows.enumerated() {
            for (x, ch) in row.enumerated() where ch != "." {
                guard let hex = palette[String(ch)] else { continue }
                color(hex).setFill()
                let gx = CGFloat(px + x + dx), gy = CGFloat(py + y + dy)
                NSRect(x: origin.x + gx * scale, y: H - (origin.y + (gy + 1) * scale),
                       width: scale, height: scale).fill()
            }
        }
    }
}

let W: CGFloat = 1200, H: CGFloat = 630
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(W), pixelsHigh: Int(H), bitsPerSample: 8,
                           samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                           bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSGraphicsContext.current?.imageInterpolation = .none

color("#1A1917").setFill()
NSRect(x: 0, y: 0, width: W, height: H).fill()

func text(_ s: String, size: CGFloat, weight: NSFont.Weight, color c: NSColor, y: CGFloat) {
    let attrs: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: c]
    let str = NSAttributedString(string: s, attributes: attrs)
    let w = str.size().width
    str.draw(at: NSPoint(x: (W - w) / 2, y: H - y - str.size().height))
}

text("Claudia", size: 92, weight: .bold, color: color("#F5F1E8"), y: 70)
text("A pixel crab that shows what Claude Code is doing", size: 34, weight: .regular, color: color("#B8B2A7"), y: 190)

// (animation, frame) picked for a clear pose.
let row: [(String, Int)] = [("sleeping", 0), ("work.edit", 0), ("work.run", 0), ("thinking", 2), ("done", 0), ("usage_exhausted", 0)]
let scale: CGFloat = 6
let cellW = 26 * scale, gap: CGFloat = 24
let total = CGFloat(row.count) * cellW + CGFloat(row.count - 1) * gap
for (i, (anim, f)) in row.enumerated() {
    drawCrab(anim, frame: f, at: CGPoint(x: (W - total) / 2 + CGFloat(i) * (cellW + gap), y: 330), scale: scale, height: H)
}

NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))
print("wrote \(args[2])")
