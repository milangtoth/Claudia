// Renders the README images from the shared sprite sheet: one animated GIF
// per crab animation, a combined "moods" strip, and the app icon as PNG.
//
//   swift tools/make_readme_assets.swift assets/crab/crab.json docs/images
//
// Re-run after changing tools/make_crab_sprites.py.
import AppKit
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
guard args.count == 3 else {
    FileHandle.standardError.write("usage: make_readme_assets.swift <crab.json> <out-dir>\n".data(using: .utf8)!)
    exit(2)
}
let outDir = URL(fileURLWithPath: args[2])
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

// ── sheet ──
let sheet = try JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: args[1]))) as! [String: Any]
let W = sheet["width"] as! Int, H = sheet["height"] as! Int
let palette = sheet["palette"] as! [String: String]
let parts = sheet["parts"] as! [String: [String: Any]]
let animations = sheet["animations"] as! [String: [String: Any]]

func rgba(_ hex: String) -> (UInt8, UInt8, UInt8, UInt8) {
    var s = hex
    if s.hasPrefix("#") { s.removeFirst() }
    let v = UInt64(s, radix: 16) ?? 0
    if s.count == 8 { return (UInt8(v >> 24 & 0xff), UInt8(v >> 16 & 0xff), UInt8(v >> 8 & 0xff), UInt8(v & 0xff)) }
    return (UInt8(v >> 16 & 0xff), UInt8(v >> 8 & 0xff), UInt8(v & 0xff), 255)
}

struct Frame { let ms: Int; let layers: [(String, Int, Int)] }
func frames(_ name: String) -> [Frame] {
    (animations[name]!["frames"] as! [[String: Any]]).map { f in
        Frame(ms: f["ms"] as! Int, layers: (f["layers"] as! [[Any]]).map { ($0[0] as! String, $0[1] as! Int, $0[2] as! Int) })
    }
}

/// Cream tile behind every image, so dark details (eyes, "!", outlines)
/// stay visible on GitHub's dark theme too.
let tile: (UInt8, UInt8, UInt8, UInt8) = (0xF6, 0xF1, 0xEA, 0xFF)
func blank(_ width: Int) -> [UInt8] {
    var b = [UInt8](repeating: 0, count: width * H * 4)
    for i in stride(from: 0, to: b.count, by: 4) { b[i] = tile.0; b[i + 1] = tile.1; b[i + 2] = tile.2; b[i + 3] = tile.3 }
    return b
}

/// Draws a frame into an RGBA pixel buffer (1 px per sprite cell).
func pixels(_ frame: Frame, into buf: inout [UInt8], width: Int, ox: Int = 0) {
    for (name, dx, dy) in frame.layers {
        guard let p = parts[name] else { continue }
        let px = p["x"] as! Int, py = p["y"] as! Int
        for (y, row) in (p["rows"] as! [String]).enumerated() {
            for (x, ch) in row.enumerated() where ch != "." {
                let X = ox + px + x + dx, Y = py + y + dy
                guard X >= 0, X < width, Y >= 0, Y < H else { continue }
                let c = rgba(palette[String(ch)]!)
                let i = (Y * width + X) * 4
                // blend over the tile (only the palette's translucent colours need it)
                let a = Int(c.3), na = 255 - a
                buf[i] = UInt8((Int(c.0) * a + Int(buf[i]) * na) / 255)
                buf[i + 1] = UInt8((Int(c.1) * a + Int(buf[i + 1]) * na) / 255)
                buf[i + 2] = UInt8((Int(c.2) * a + Int(buf[i + 2]) * na) / 255)
                buf[i + 3] = 255
            }
        }
    }
}

/// Nearest-neighbour upscale into a CGImage.
func image(_ buf: [UInt8], width: Int, height: Int, scale: Int) -> CGImage {
    let sw = width * scale, sh = height * scale
    var big = [UInt8](repeating: 0, count: sw * sh * 4)
    for y in 0..<sh {
        for x in 0..<sw {
            let s = ((y / scale) * width + (x / scale)) * 4, d = (y * sw + x) * 4
            big[d] = buf[s]; big[d + 1] = buf[s + 1]; big[d + 2] = buf[s + 2]; big[d + 3] = buf[s + 3]
        }
    }
    let provider = CGDataProvider(data: Data(big) as CFData)!
    return CGImage(width: sw, height: sh, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: sw * 4,
                   space: CGColorSpace(name: CGColorSpace.sRGB)!,
                   bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                   provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)!
}

func writeGIF(_ name: String, _ images: [(CGImage, Int)]) {
    let url = outDir.appendingPathComponent(name)
    let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.gif.identifier as CFString, images.count, nil)!
    CGImageDestinationSetProperties(dest, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
    for (img, ms) in images {
        let delay = max(Double(ms) / 1000, 0.02)
        CGImageDestinationAddImage(dest, img, [kCGImagePropertyGIFDictionary: [
            kCGImagePropertyGIFDelayTime: delay, kCGImagePropertyGIFUnclampedDelayTime: delay]] as CFDictionary)
    }
    CGImageDestinationFinalize(dest)
    print("wrote \(url.lastPathComponent)")
}

// ── one GIF per animation used in the README ──
let scale = 6
let gifs: [(file: String, anims: [String])] = [
    ("crab-idle.gif", ["idle"]),
    ("crab-sleeping.gif", ["sleeping"]),
    ("crab-thinking.gif", ["thinking"]),
    ("crab-working.gif", ["work.edit"]),
    ("crab-command.gif", ["work.run"]),
    ("crab-subagent.gif", ["work.agent"]),
    ("crab-needs-input.gif", ["surprise", "needs_input", "needs_input"]),
    ("crab-done.gif", ["done", "done"]),
    ("crab-error.gif", ["error", "error"]),
    ("crab-out-of-usage.gif", ["usage_exhausted", "usage_exhausted"]),
]
for (file, anims) in gifs {
    var out: [(CGImage, Int)] = []
    for a in anims {
        for f in frames(a) {
            var buf = blank(W)
            pixels(f, into: &buf, width: W)
            out.append((image(buf, width: W, height: H, scale: scale), f.ms))
        }
    }
    writeGIF(file, out)
}

// ── hero strip: several moods side by side, stepped on a shared clock ──
let strip = ["idle", "thinking", "work.edit", "needs_input", "done", "sleeping"]
let gap = 2, stripW = strip.count * W + (strip.count - 1) * gap
func frameAt(_ name: String, _ t: Int) -> Frame {
    let fs = frames(name)
    let total = fs.reduce(0) { $0 + $1.ms }
    var l = t % total
    for f in fs { if l < f.ms { return f }; l -= f.ms }
    return fs.last!
}
var hero: [(CGImage, Int)] = []
let step = 100
for t in stride(from: 0, to: 6300, by: step) {
    var buf = blank(stripW)
    for (i, name) in strip.enumerated() { pixels(frameAt(name, t), into: &buf, width: stripW, ox: i * (W + gap)) }
    hero.append((image(buf, width: stripW, height: H, scale: 4), step))
}
writeGIF("crab-moods.gif", hero)

// ── app icon PNG (from the bundled .icns if present) ──
if let icns = NSImage(contentsOfFile: "dist/Claudia.app/Contents/Resources/AppIcon.icns") {
    var rect = NSRect(x: 0, y: 0, width: 256, height: 256)
    if let cg = icns.cgImage(forProposedRect: &rect, context: nil, hints: nil) {
        let rep = NSBitmapImageRep(cgImage: cg)
        try rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("app-icon.png"))
        print("wrote app-icon.png")
    }
}
