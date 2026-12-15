#!/usr/bin/env swift
// Renders the Kotobako app icons and the launch screen into App/Assets.xcassets, and writes the
// 活 outline as App/Launch/SealGlyph.swift so the app's first frame draws the same glyph.
//
//     make icons FONT=<ShipporiMinchoB1-Bold.ttf>
//
// `make icons` compiles this file together with VerbKit's StampShape.swift and SVGPathData.swift,
// so every stamp is drawn from the same path data as the app.
//
// The app icon is the "Book of words" cover from the Kotobako brand canvas: a stitch-bound book
// (yotsume-toji thread on the left) with a vertical title slip (daisen) whose four genkō squares
// hold こ と ば こ in Mincho ink, and a small mark after the last kana. Each of the ten themes has
// its own cover, light and dark: the primary icon is Light · Dark, the nine alternate sets are
// AppIcon-<theme>, and a 44 pt preview of each set goes to Settings › Theme. Everything is drawn
// in one 100-unit box, y down; see `Cover` and `drawCover`.
//
// The launch image is still the paper-and-ink seal: 活 (from 活用, "conjugation") inside the
// teacher's red circle in Light and a sumi brush circle in Dark, drawn in a 120-unit box (活 at an
// em of 60 with its bounding box centred, the stamp scaled 0.84 about the centre, strokes at the
// board's width × 1.8). It must match App/Launch/SealView.swift, which redraws it in the app.
//
// The font is used only here; it is never committed or bundled (SIL Open Font License 1.1).
// Mac icons are parked and left as they are.
import CoreGraphics
import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers

let fontURL = "https://github.com/google/fonts/raw/main/ofl/shipporiminchob1/ShipporiMinchoB1-Bold.ttf"
var args = Array(CommandLine.arguments.dropFirst())
guard let flag = args.firstIndex(of: "--font"), flag + 1 < args.count else {
    FileHandle.standardError.write("""
    usage: make icons FONT=<ShipporiMinchoB1-Bold.ttf>
    Download the font (SIL Open Font License 1.1) from:
      \(fontURL)

    """.data(using: .utf8)!)
    exit(1)
}
let fontPath = args[flag + 1]
args.removeSubrange(flag...(flag + 1))
let root = URL(fileURLWithPath: args.first ?? FileManager.default.currentDirectoryPath)
let assets = root.appendingPathComponent("App/Assets.xcassets")
let space = CGColorSpace(name: CGColorSpace.sRGB)!

func color(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(colorSpace: space, components: [
        CGFloat((hex >> 16) & 255) / 255, CGFloat((hex >> 8) & 255) / 255, CGFloat(hex & 255) / 255, alpha,
    ])!
}

func makeContext(_ width: Int, _ height: Int) -> CGContext {
    let ctx = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
        space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    )!
    ctx.interpolationQuality = .high
    ctx.setShouldAntialias(true)
    return ctx
}

func write(_ ctx: CGContext, to url: URL) throws {
    let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
    guard CGImageDestinationFinalize(dest) else { throw NSError(domain: "icon", code: 1) }
}

// MARK: The glyph, in the 120-unit box, y down, rounded to 0.01.

enum Step {
    case move(CGPoint), line(CGPoint), quad(CGPoint, CGPoint), cubic(CGPoint, CGPoint, CGPoint), close
}

func round2(_ p: CGPoint) -> CGPoint {
    CGPoint(x: (p.x * 100).rounded() / 100, y: (p.y * 100).rounded() / 100)
}

func loadFont(size: CGFloat) -> CTFont {
    guard let descriptors = CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath: fontPath) as CFURL) as? [CTFontDescriptor],
          let descriptor = descriptors.first else {
        FileHandle.standardError.write("can't read a font from \(fontPath)\n".data(using: .utf8)!)
        exit(1)
    }
    return CTFontCreateWithFontDescriptor(descriptor, size, nil)
}

func glyphSteps() -> [Step] {
    let font = loadFont(size: 60)
    var chars: [UniChar] = Array("活".utf16)
    var glyphs = [CGGlyph](repeating: 0, count: chars.count)
    guard CTFontGetGlyphsForCharacters(font, &chars, &glyphs, chars.count),
          let raw = CTFontCreatePathForGlyph(font, glyphs[0], nil) else {
        FileHandle.standardError.write("the font has no 活\n".data(using: .utf8)!)
        exit(1)
    }
    // Flip to y-down and centre the bounding box on (60, 60).
    let box = raw.boundingBoxOfPath
    var flip = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 60 - box.midX, ty: 60 + box.midY)
    let path = raw.copy(using: &flip)!
    var steps: [Step] = []
    path.applyWithBlock { element in
        let e = element.pointee
        switch e.type {
        case .moveToPoint: steps.append(.move(round2(e.points[0])))
        case .addLineToPoint: steps.append(.line(round2(e.points[0])))
        case .addQuadCurveToPoint: steps.append(.quad(round2(e.points[1]), round2(e.points[0])))
        case .addCurveToPoint: steps.append(.cubic(round2(e.points[2]), round2(e.points[0]), round2(e.points[1])))
        case .closeSubpath: steps.append(.close)
        @unknown default: break
        }
    }
    return steps
}

let glyph = glyphSteps()

func glyphPath() -> CGPath {
    let p = CGMutablePath()
    for step in glyph {
        switch step {
        case let .move(to): p.move(to: to)
        case let .line(to): p.addLine(to: to)
        case let .quad(to, c): p.addQuadCurve(to: to, control: c)
        case let .cubic(to, c1, c2): p.addCurve(to: to, control1: c1, control2: c2)
        case .close: p.closeSubpath()
        }
    }
    return p
}

// MARK: Stamps, from VerbKit's StampShape (compiled in by `make icons`).

func cgPath(_ d: String) -> CGPath {
    func cg(_ p: SVGPoint) -> CGPoint { CGPoint(x: p.x, y: p.y) }
    let p = CGMutablePath()
    for element in SVGPathData.parse(d) {
        switch element {
        case let .move(to): p.move(to: cg(to))
        case let .line(to): p.addLine(to: cg(to))
        case let .quad(to, c): p.addQuadCurve(to: cg(to), control: cg(c))
        case let .cubic(to, c1, c2): p.addCurve(to: cg(to), control1: cg(c1), control2: cg(c2))
        case .close: p.closeSubpath()
        }
    }
    return p
}

/// The launch seal's face: paper (nil for a transparent launch image), the stamp in its two
/// colours, and 活 in ink.
struct Look {
    let paper: CGColor?
    let shape: StampShape
    let first: CGColor
    let second: CGColor
    let ink: CGColor

    init(paper: CGColor?, shape: StampShape, first: CGColor, second: CGColor? = nil, ink: CGColor) {
        self.paper = paper
        self.shape = shape
        self.first = first
        self.second = second ?? first
        self.ink = ink
    }
}

let light = Look(paper: color(0xF6F7F4), shape: .teacher, first: color(0xC2372B), ink: color(0x1E2633))
let dark = Look(paper: color(0x14171C), shape: .sumi, first: color(0xE9EBE6), ink: color(0xE9EBE6))

/// Draws the seal filling a `px` square: optional paper, the stamp, then 活.
func seal(_ look: Look, px: Int, transparent: Bool) -> CGContext {
    let ctx = makeContext(px, px)
    if !transparent, let paper = look.paper {
        ctx.setFillColor(paper)
        ctx.fill(CGRect(x: 0, y: 0, width: px, height: px))
    }
    // Box units, y down.
    ctx.translateBy(x: 0, y: CGFloat(px))
    ctx.scaleBy(x: CGFloat(px) / 120, y: -CGFloat(px) / 120)

    ctx.saveGState()
    ctx.translateBy(x: 60, y: 60)
    ctx.scaleBy(x: 0.84, y: 0.84)
    ctx.translateBy(x: -60, y: -60)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    for stroke in look.shape.strokes {
        ctx.addPath(cgPath(stroke.d))
        ctx.setStrokeColor(stroke.usesSecondColor ? look.second : look.first)
        ctx.setLineWidth(stroke.baseWidth * 1.8)
        ctx.strokePath()
    }
    ctx.restoreGState()

    ctx.addPath(glyphPath())
    ctx.setFillColor(look.ink)
    ctx.fillPath()
    return ctx
}

// MARK: The Kotobako cover (app icons).

/// Mixes two 0xRRGGBB colours: `t` = 0 is `a`, 1 is `b`.
func mix(_ a: UInt32, _ b: UInt32, _ t: Double) -> UInt32 {
    func channel(_ shift: UInt32) -> UInt32 {
        let x = Double((a >> shift) & 255), y = Double((b >> shift) & 255)
        return UInt32((x * (1 - t) + y * t).rounded()) << shift
    }
    return channel(16) | channel(8) | channel(0)
}

/// One face of the cover. Five colours are chosen per theme; the spine crease, the thread holes
/// and the genkō grid are derived from them so every theme is built the same way.
struct Cover {
    let cover: CGColor, crease: CGColor, hole: CGColor
    let thread: CGColor
    let slip: CGColor, grid: CGColor, ink: CGColor
    let mark: CGColor

    /// A day face: the cloth `cover`, the binding `thread`, the slip's `paper` (the theme's paper),
    /// the kana in the theme's `ink`, and the theme's `mark` colour after the last kana.
    static func day(cover: UInt32, thread: UInt32, paper: UInt32, ink: UInt32, mark: UInt32) -> Cover {
        Cover(
            cover: color(cover), crease: color(mix(cover, 0x000000, 0.18)), hole: color(mix(cover, 0x000000, 0.35)),
            thread: color(thread),
            slip: color(paper), grid: color(mix(mark, paper, 0.55)), ink: color(ink),
            mark: color(mark)
        )
    }

    /// The same book at night: the day cloth sunk into the theme's dark paper, a dimmer thread,
    /// the slip in the dark half's ink with the kana in its paper, and the dark half's mark.
    static func night(day: UInt32, paper: UInt32, thread: UInt32, slip: UInt32, mark: UInt32) -> Cover {
        let cloth = mix(day, paper, 0.72)
        return Cover(
            cover: color(cloth), crease: color(mix(cloth, 0x000000, 0.3)), hole: color(mix(cloth, 0x000000, 0.4)),
            thread: color(thread),
            slip: color(slip), grid: color(mix(mark, slip, 0.5)), ink: color(paper),
            mark: color(mark)
        )
    }

    /// The tinted face iOS recolours from luminance: a black cover, a grey thread, a light slip
    /// with black kana and mid-grey grid and mark. The same for every theme.
    static let tinted = Cover(
        cover: color(0x000000), crease: color(0x141414), hole: color(0x000000),
        thread: color(0x5A5A5A),
        slip: color(0xE6E6E6), grid: color(0x8C8C8C), ink: color(0x000000),
        mark: color(0x7A7A7A)
    )
}

/// The ten sets: (theme raw value, light face, dark face). Slip paper, ink and mark are each
/// half's palette tokens from App/Theme/ThemePalettes.swift; cover cloth and thread are chosen
/// per theme (canvas "Kotobako brand directions", Round 3, I · Book of words).
let sets: [(String, Cover, Cover)] = [
    ("light",
     .day(cover: 0x2B3A5C, thread: 0xC9B98F, paper: 0xF2EDE2, ink: 0x1E2633, mark: 0xC2372B),
     .night(day: 0x2B3A5C, paper: 0x14171C, thread: 0x8C8266, slip: 0xE9E3D3, mark: 0xEF6B5E)),
    ("pastel",
     .day(cover: 0x8C78C9, thread: 0xF6C9DA, paper: 0xFBF5FA, ink: 0x3A2E4A, mark: 0xC43A5C),
     .night(day: 0x8C78C9, paper: 0x1C1724, thread: 0x8E7BB8, slip: 0xF0E8F6, mark: 0xF27A98)),
    ("sand",
     .day(cover: 0x9A7448, thread: 0xEFE4CF, paper: 0xF2EBDF, ink: 0x3B2F22, mark: 0xB5432A),
     .night(day: 0x9A7448, paper: 0x1E1A15, thread: 0x9A8566, slip: 0xF1E8DA, mark: 0xE8775A)),
    ("matcha",
     .day(cover: 0x4A6B35, thread: 0xDCCF98, paper: 0xEEF1E6, ink: 0x24361F, mark: 0xB23A2E),
     .night(day: 0x4A6B35, paper: 0x141A12, thread: 0x8A9A66, slip: 0xE6EDDC, mark: 0xEC7A66)),
    ("latte",
     .day(cover: 0x8A5A3C, thread: 0xEBD9C3, paper: 0xF5EEE6, ink: 0x4A3426, mark: 0xB5442F),
     .night(day: 0x8A5A3C, paper: 0x1F1712, thread: 0xA0805F, slip: 0xF0E6DC, mark: 0xF07A62)),
    ("iceCream",
     .day(cover: 0xE07AA0, thread: 0xFFF0F4, paper: 0xFFF6F8, ink: 0x3D2B3A, mark: 0xC7365E),
     .night(day: 0xE07AA0, paper: 0x1F1720, thread: 0xB07A92, slip: 0xF6E6EE, mark: 0xFF7A9A)),
    ("northernLights",
     .day(cover: 0x12283A, thread: 0x5FE3B0, paper: 0xEEF5F6, ink: 0x12283A, mark: 0xC2364A),
     .night(day: 0x12283A, paper: 0x0D1622, thread: 0x3FA684, slip: 0xE6F1F2, mark: 0xFF7A8A)),
    ("nocturnal",
     .day(cover: 0x3D3680, thread: 0xB9B3FF, paper: 0xF3F2FA, ink: 0x24223F, mark: 0xBF3F30),
     .night(day: 0x3D3680, paper: 0x0B0B14, thread: 0x6F68C0, slip: 0xD9D7F0, mark: 0xE8836F)),
    ("halloween",
     .day(cover: 0xD9661A, thread: 0x2E2135, paper: 0xF6EFE4, ink: 0x2E2135, mark: 0x4D7A2A),
     .night(day: 0xD9661A, paper: 0x17121C, thread: 0x6E8F44, slip: 0xF5EBDD, mark: 0xFF8A2A)),
    ("christmas",
     .day(cover: 0x1F6B45, thread: 0xD9B45A, paper: 0xF4F0E8, ink: 0x163A2A, mark: 0xB3202C),
     .night(day: 0x1F6B45, paper: 0x0F1D16, thread: 0xB39752, slip: 0xF1ECE0, mark: 0xEF6B5E)),
]

/// The cover's layout in the 100-unit box, y down.
enum CoverLayout {
    /// The spine crease, a hairline where the cover folds.
    static let creaseX: CGFloat = 27, creaseWidth: CGFloat = 0.7
    /// Four-hole binding: the thread runs down through the holes and out over the spine.
    static let holeX: CGFloat = 12, holes: [CGFloat] = [20, 40, 60, 80]
    static let threadWidth: CGFloat = 1.5, holeRadius: CGFloat = 1.5
    /// The title slip, and its four genkō squares centred in it.
    static let slip = CGRect(x: 49, y: 9, width: 27, height: 82)
    static let cell: CGFloat = 19, gridWidth: CGFloat = 0.8
    static let kana = "ことばこ", em: CGFloat = 14.5
    /// Shippori Mincho's ideographic em box runs from −0.12 to 0.88 em, so its centre is 0.38 em
    /// above the baseline: each kana's em box is centred in its square, as on manuscript paper.
    static let emCentre: CGFloat = 0.38
    /// The mark: a dot tucked into the last square's lower right corner.
    static let markInset: CGFloat = 2.7, markRadius: CGFloat = 1.6
}

/// こ と ば こ, each outlined at the slip's em and placed in its square (y down).
let kanaPaths: [CGPath] = {
    let font = loadFont(size: CoverLayout.em)
    let chars = Array(CoverLayout.kana.utf16)
    var glyphs = [CGGlyph](repeating: 0, count: chars.count)
    guard CTFontGetGlyphsForCharacters(font, chars, &glyphs, chars.count) else {
        FileHandle.standardError.write("the font has no \(CoverLayout.kana)\n".data(using: .utf8)!)
        exit(1)
    }
    var advances = [CGSize](repeating: .zero, count: glyphs.count)
    CTFontGetAdvancesForGlyphs(font, .horizontal, glyphs, &advances, glyphs.count)
    let s = CoverLayout.slip, c = CoverLayout.cell
    let left = s.minX + (s.width - c) / 2, top = s.minY + (s.height - 4 * c) / 2
    return glyphs.indices.map { i in
        let centre = CGPoint(x: left + c / 2, y: top + CGFloat(i) * c + c / 2)
        var place = CGAffineTransform(
            a: 1, b: 0, c: 0, d: -1,
            tx: centre.x - advances[i].width / 2, ty: centre.y + CoverLayout.emCentre * CoverLayout.em
        )
        return CTFontCreatePathForGlyph(font, glyphs[i], &place)!
    }
}()

/// Draws the cover filling a `px` square (iOS rounds the corners).
func drawCover(_ face: Cover, px: Int) -> CGContext {
    typealias L = CoverLayout
    let ctx = makeContext(px, px)
    ctx.translateBy(x: 0, y: CGFloat(px))
    ctx.scaleBy(x: CGFloat(px) / 100, y: -CGFloat(px) / 100)

    ctx.setFillColor(face.cover)
    ctx.fill(CGRect(x: 0, y: 0, width: 100, height: 100))
    ctx.setStrokeColor(face.crease)
    ctx.setLineWidth(L.creaseWidth)
    ctx.strokeLineSegments(between: [CGPoint(x: L.creaseX, y: 0), CGPoint(x: L.creaseX, y: 100)])

    // The holes first, so the thread passes into them and leaves a dark rim.
    ctx.setFillColor(face.hole)
    for y in L.holes {
        ctx.fillEllipse(in: CGRect(x: L.holeX - L.holeRadius, y: y - L.holeRadius, width: 2 * L.holeRadius, height: 2 * L.holeRadius))
    }
    let thread = CGMutablePath()
    for y in L.holes {
        thread.move(to: CGPoint(x: -2, y: y))
        thread.addLine(to: CGPoint(x: L.holeX, y: y))
    }
    thread.move(to: CGPoint(x: L.holeX, y: L.holes.first!))
    thread.addLine(to: CGPoint(x: L.holeX, y: L.holes.last!))
    ctx.addPath(thread)
    ctx.setStrokeColor(face.thread)
    ctx.setLineWidth(L.threadWidth)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    ctx.strokePath()

    ctx.setFillColor(face.slip)
    ctx.fill(L.slip)
    let left = L.slip.minX + (L.slip.width - L.cell) / 2, top = L.slip.minY + (L.slip.height - 4 * L.cell) / 2
    let grid = CGMutablePath()
    grid.addRect(CGRect(x: left, y: top, width: L.cell, height: 4 * L.cell))
    for i in 1..<4 {
        grid.move(to: CGPoint(x: left, y: top + CGFloat(i) * L.cell))
        grid.addLine(to: CGPoint(x: left + L.cell, y: top + CGFloat(i) * L.cell))
    }
    ctx.addPath(grid)
    ctx.setStrokeColor(face.grid)
    ctx.setLineWidth(L.gridWidth)
    ctx.setLineCap(.butt)
    ctx.setLineJoin(.miter)
    ctx.strokePath()

    ctx.setFillColor(face.ink)
    for kana in kanaPaths {
        ctx.addPath(kana)
        ctx.fillPath()
    }
    let mark = CGPoint(x: left + L.cell - L.markInset, y: top + 4 * L.cell - L.markInset)
    ctx.setFillColor(face.mark)
    ctx.fillEllipse(in: CGRect(x: mark.x - L.markRadius, y: mark.y - L.markRadius, width: 2 * L.markRadius, height: 2 * L.markRadius))
    return ctx
}

// MARK: Generated Swift.

func swiftSource() -> String {
    func f(_ v: CGFloat) -> String { String(format: "%.2f", v) }
    func pt(_ p: CGPoint) -> String { "CGPoint(x: \(f(p.x)), y: \(f(p.y)))" }
    var lines: [String] = []
    for step in glyph {
        switch step {
        case let .move(to): lines.append("        p.move(to: \(pt(to)))")
        case let .line(to): lines.append("        p.addLine(to: \(pt(to)))")
        case let .quad(to, c): lines.append("        p.addQuadCurve(to: \(pt(to)), control: \(pt(c)))")
        case let .cubic(to, c1, c2): lines.append("        p.addCurve(to: \(pt(to)), control1: \(pt(c1)), control2: \(pt(c2)))")
        case .close: lines.append("        p.closeSubpath()")
        }
    }
    return """
    // Generated by scripts/generate-icon.swift from Shippori Mincho B1 Bold (SIL Open Font License 1.1).
    // Do not edit: rerun the script instead.
    import SwiftUI

    /// 活, outlined from Shippori Mincho B1 in the seal's 120-unit box (em 60, centred, y down):
    /// the same outline the launch image and the app icon are drawn with.
    enum SealGlyph {
        static func path(in rect: CGRect) -> Path {
            unit.applying(
                CGAffineTransform(scaleX: rect.width / 120, y: rect.height / 120)
                    .concatenating(CGAffineTransform(translationX: rect.minX, y: rect.minY))
            )
        }

        private static let unit: Path = {
            var p = Path()
    \(lines.joined(separator: "\n"))
            return p
        }()
    }

    """
}

// MARK: Write everything.

let launchSet = assets.appendingPathComponent("LaunchImage.imageset")
for old in (try? FileManager.default.contentsOfDirectory(atPath: launchSet.path)) ?? [] where old.hasSuffix(".png") {
    try FileManager.default.removeItem(at: launchSet.appendingPathComponent(old))
}
var launchImages: [[String: Any]] = []
for (name, look, isDark) in [("launch-light", light, false), ("launch-dark", dark, true)] {
    for scale in 1...3 {
        let file = "\(name)@\(scale)x.png"
        try write(seal(look, px: 122 * scale, transparent: true), to: launchSet.appendingPathComponent(file))
        var entry: [String: Any] = ["filename": file, "idiom": "universal", "scale": "\(scale)x"]
        if isDark { entry["appearances"] = [["appearance": "luminosity", "value": "dark"]] }
        launchImages.append(entry)
    }
}

func writeJSON(_ object: [String: Any], to url: URL) throws {
    let data = try JSONSerialization.data(withJSONObject: object, options: [.prettyPrinted, .sortedKeys])
    try (String(data: data, encoding: .utf8)! + "\n").write(to: url, atomically: true, encoding: .utf8)
}

let info: [String: Any] = ["author": "xcode", "version": 1]
try writeJSON(["images": launchImages, "info": info], to: launchSet.appendingPathComponent("Contents.json"))

func colorEntry(_ hex: UInt32, dark: Bool) -> [String: Any] {
    func c(_ shift: UInt32) -> String { String(format: "%.3f", Double((hex >> shift) & 255) / 255) }
    var entry: [String: Any] = [
        "color": ["color-space": "srgb", "components": ["alpha": "1.000", "red": c(16), "green": c(8), "blue": c(0)]],
        "idiom": "universal",
    ]
    if dark { entry["appearances"] = [["appearance": "luminosity", "value": "dark"]] }
    return entry
}
try writeJSON(
    ["colors": [colorEntry(0xF6F7F4, dark: false), colorEntry(0x14171C, dark: true)], "info": info],
    to: assets.appendingPathComponent("LaunchBackground.colorset/Contents.json")
)

let iconSet = assets.appendingPathComponent("AppIcon.appiconset")
let (_, lightDay, lightNight) = sets[0]
try write(drawCover(lightDay, px: 1024), to: iconSet.appendingPathComponent("icon-1024.png"))
try write(drawCover(lightNight, px: 1024), to: iconSet.appendingPathComponent("icon-1024-dark.png"))
try write(drawCover(.tinted, px: 1024), to: iconSet.appendingPathComponent("icon-1024-tinted.png"))

func iconEntry(_ file: String, _ appearance: String?) -> [String: Any] {
    var entry: [String: Any] = ["filename": file, "idiom": "universal", "platform": "ios", "size": "1024x1024"]
    if let appearance { entry["appearances"] = [["appearance": "luminosity", "value": appearance]] }
    return entry
}

// The nine alternate icon sets, named AppIcon-<theme> as VerbKit's AppIconMatching expects.
for (theme, day, night) in sets where theme != "light" {
    let set = assets.appendingPathComponent("AppIcon-\(theme).appiconset")
    try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
    try write(drawCover(day, px: 1024), to: set.appendingPathComponent("icon-1024.png"))
    try write(drawCover(night, px: 1024), to: set.appendingPathComponent("icon-1024-dark.png"))
    try write(drawCover(.tinted, px: 1024), to: set.appendingPathComponent("icon-1024-tinted.png"))
    try writeJSON(["images": [
        iconEntry("icon-1024.png", nil), iconEntry("icon-1024-dark.png", "dark"), iconEntry("icon-1024-tinted.png", "tinted"),
    ], "info": info], to: set.appendingPathComponent("Contents.json"))
}

// A 44 pt preview of every set, light and dark, for Settings › Theme (the app can't read its own
// alternate icons back as images).
for (theme, day, night) in sets {
    let set = assets.appendingPathComponent("IconPreview-\(theme).imageset")
    try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
    var images: [[String: Any]] = []
    for (name, look, isDark) in [("preview", day, false), ("preview-dark", night, true)] {
        for scale in 2...3 {
            let file = "\(name)@\(scale)x.png"
            try write(drawCover(look, px: 44 * scale), to: set.appendingPathComponent(file))
            var entry: [String: Any] = ["filename": file, "idiom": "universal", "scale": "\(scale)x"]
            if isDark { entry["appearances"] = [["appearance": "luminosity", "value": "dark"]] }
            images.append(entry)
        }
    }
    try writeJSON(["images": images, "info": info], to: set.appendingPathComponent("Contents.json"))
}

let swiftDir = root.appendingPathComponent("App/Launch")
try FileManager.default.createDirectory(at: swiftDir, withIntermediateDirectories: true)
try swiftSource().write(to: swiftDir.appendingPathComponent("SealGlyph.swift"), atomically: true, encoding: .utf8)

print("wrote the launch image, the Kotobako iOS icons, \(sets.count - 1) alternate icon sets, their previews and App/Launch/SealGlyph.swift (\(glyph.count) path steps)")
