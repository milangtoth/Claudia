// Renders Claudia's app icon ("Night": the orange crab on a charcoal tile)
// from the shared sprite sheet, so the icon always matches the pet.
//
//   swift tools/make_app_icon.swift assets/crab/crab.json out/AppIcon.iconset
//   iconutil -c icns out/AppIcon.iconset -o out/AppIcon.icns
//
// macos/build-app.sh runs both steps.
import AppKit

let args = CommandLine.arguments
guard args.count == 3 else {
    FileHandle.standardError.write("usage: make_app_icon.swift <crab.json> <out.iconset>\n".data(using: .utf8)!)
    exit(2)
}

struct Cell { let x: Int; let y: Int; let hex: String }

func color(_ hex: String) -> CGColor {
    var s = hex
    if s.hasPrefix("#") { s.removeFirst() }
    let v = UInt64(s, radix: 16) ?? 0
    let has = s.count == 8
    func c(_ shift: UInt64) -> CGFloat { CGFloat((v >> shift) & 0xff) / 255 }
    return CGColor(srgbRed: c(has ? 24 : 16), green: c(has ? 16 : 8), blue: c(has ? 8 : 0), alpha: has ? c(0) : 1)
}

// ── load the idle crab (no effects) ──
let data = try Data(contentsOf: URL(fileURLWithPath: args[1]))
let sheet = try JSONSerialization.jsonObject(with: data) as! [String: Any]
let palette = sheet["palette"] as! [String: String]
let parts = sheet["parts"] as! [String: [String: Any]]
let idle = (sheet["animations"] as! [String: [String: Any]])["idle"]!
let frame = (idle["frames"] as! [[String: Any]])[0]
var cells: [Cell] = []
for layer in frame["layers"] as! [[Any]] {
    let name = layer[0] as! String, dx = layer[1] as! Int, dy = layer[2] as! Int
    if name.hasPrefix("fx.") { continue }
    let p = parts[name]!
    let ox = p["x"] as! Int, oy = p["y"] as! Int
    for (y, row) in (p["rows"] as! [String]).enumerated() {
        for (x, ch) in row.enumerated() where ch != "." {
            cells.append(Cell(x: ox + x + dx, y: oy + y + dy, hex: palette[String(ch)]!))
        }
    }
}
let minX = cells.map(\.x).min()!, maxX = cells.map(\.x).max()!
let minY = cells.map(\.y).min()!, maxY = cells.map(\.y).max()!
let crabW = maxX - minX + 1, crabH = maxY - minY + 1

// One pixel per sprite cell. Rows are written top-down into a bottom-up
// context, which cancels out the flipped context the icon is drawn in.
let crabImage: CGImage = {
    let c = CGContext(data: nil, width: crabW, height: crabH, bitsPerComponent: 8, bytesPerRow: 0,
                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.setShouldAntialias(false)
    for cell in cells {
        c.setFillColor(color(cell.hex))
        c.fill(CGRect(x: cell.x - minX, y: cell.y - minY, width: 1, height: 1))
    }
    return c.makeImage()!
}()

// ── draw one size ──
func render(_ size: Int) -> Data {
    let S = CGFloat(size)
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    // Work in a 1024 design space, top-left origin.
    ctx.scaleBy(x: S / 1024, y: S / 1024)
    ctx.translateBy(x: 0, y: 1024)
    ctx.scaleBy(x: 1, y: -1)

    // Tile: macOS icon grid (824pt squircle-ish tile, 100pt margin) with a soft drop shadow.
    let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
    let path = CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil)
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: 10), blur: 28, color: CGColor(gray: 0, alpha: 0.35))
    ctx.addPath(path)
    ctx.setFillColor(color("#1F1D1C"))
    ctx.fillPath()
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(path)
    ctx.clip()
    let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
                              colors: [color("#34312E"), color("#1F1D1C")] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(gradient, start: CGPoint(x: 0, y: 100), end: CGPoint(x: 0, y: 924), options: [])
    // faint inner highlight along the top edge
    ctx.setStrokeColor(CGColor(gray: 1, alpha: 0.06))
    ctx.setLineWidth(4)
    ctx.addPath(CGPath(roundedRect: tile.insetBy(dx: 2, dy: 2), cornerWidth: 183, cornerHeight: 183, transform: nil))
    ctx.strokePath()

    // Crab: whole-number cell size so the pixels stay crisp at 1024.
    let cell = floor(824 * 0.74 / CGFloat(crabW))
    let cw = CGFloat(crabW) * cell, ch = CGFloat(crabH) * cell
    let ox = tile.midX - cw / 2, oy = tile.midY - ch / 2 + cell * 0.5
    // ground line under the feet
    ctx.setFillColor(color("#3A3734"))
    ctx.fill(CGRect(x: ox + 3 * cell, y: oy + ch + cell * 0.6, width: cw - 6 * cell, height: cell * 0.8))
    // Draw the crab as one tiny bitmap scaled with nearest-neighbour, so
    // there are no seams between pixels at fractional sizes.
    ctx.interpolationQuality = .none
    ctx.draw(crabImage, in: CGRect(x: ox, y: oy, width: cw, height: ch))
    ctx.restoreGState()

    let rep = NSBitmapImageRep(cgImage: ctx.makeImage()!)
    return rep.representation(using: .png, properties: [:])!
}

let out = URL(fileURLWithPath: args[2])
try? FileManager.default.removeItem(at: out)
try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try render(base).write(to: out.appendingPathComponent("icon_\(base)x\(base).png"))
    try render(base * 2).write(to: out.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
print("wrote \(out.path)")
