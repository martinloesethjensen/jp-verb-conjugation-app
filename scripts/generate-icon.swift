#!/usr/bin/env swift
// Renders the Kotobako cover as the app's icons and launch screen into App/Assets.xcassets, and
// writes the slip's kana outlines as App/Launch/CoverKana.swift so the app's first frame draws the
// same cover.
//
//     make icons FONT=<ShipporiMinchoB1-Bold.ttf>
//
// `make icons` compiles this file together with VerbKit's BookCover.swift and ThemeID.swift, so the
// layout and the colours come from the same place as App's CoverView.
//
// The cover is the "Book of words" from the Kotobako brand canvas: a stitch-bound book (four-hole
// binding on the spine) with a vertical title slip whose four genkō squares hold こ と ば こ in
// Mincho ink, and a small mark after the last kana. Each of the ten themes has its own cover,
// light and dark. This writes:
// - the primary iOS icon (Light · Dark, plus the tinted face) and the nine AppIcon-<theme> sets;
// - a 44 pt preview of every set for Settings › Theme (the app can't read its own icons back);
// - the Mac icon sizes, the light cover on Apple's macOS icon grid with its drop shadow;
// - the launch image: the light cover at 122 pt with iOS's corner rounding, light and dark;
// - App/Launch/CoverKana.swift.
//
// The font is used only here; it is never committed or bundled (SIL Open Font License 1.1).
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

// MARK: The kana, in the cover's 100-unit box, y down, rounded to 0.01.

enum Step {
    case move(CGPoint), line(CGPoint), quad(CGPoint, CGPoint), cubic(CGPoint, CGPoint, CGPoint), close
}

func round2(_ p: CGPoint) -> CGPoint {
    CGPoint(x: (p.x * 100).rounded() / 100, y: (p.y * 100).rounded() / 100)
}

/// こ と ば こ outlined at the slip's em, each with its em box centred in its genkō square.
func kanaSteps() -> [Step] {
    guard let descriptors = CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath: fontPath) as CFURL) as? [CTFontDescriptor],
          let descriptor = descriptors.first else {
        FileHandle.standardError.write("can't read a font from \(fontPath)\n".data(using: .utf8)!)
        exit(1)
    }
    let font = CTFontCreateWithFontDescriptor(descriptor, CGFloat(BookCover.em), nil)
    let chars = Array(BookCover.kana.utf16)
    var glyphs = [CGGlyph](repeating: 0, count: chars.count)
    guard CTFontGetGlyphsForCharacters(font, chars, &glyphs, chars.count) else {
        FileHandle.standardError.write("the font has no \(BookCover.kana)\n".data(using: .utf8)!)
        exit(1)
    }
    var advances = [CGSize](repeating: .zero, count: glyphs.count)
    CTFontGetAdvancesForGlyphs(font, .horizontal, glyphs, &advances, glyphs.count)
    var steps: [Step] = []
    for i in glyphs.indices {
        let centre = BookCover.cellCentre(i)
        // Flip to y-down: the advance's middle on the square's centre, the em box's centre too.
        var place = CGAffineTransform(
            a: 1, b: 0, c: 0, d: -1,
            tx: CGFloat(centre.x) - advances[i].width / 2,
            ty: CGFloat(centre.y + BookCover.emCentre * BookCover.em)
        )
        guard let path = CTFontCreatePathForGlyph(font, glyphs[i], &place) else { continue }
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
    }
    return steps
}

let kana = kanaSteps()

let kanaPath: CGPath = {
    let p = CGMutablePath()
    for step in kana {
        switch step {
        case let .move(to): p.move(to: to)
        case let .line(to): p.addLine(to: to)
        case let .quad(to, c): p.addQuadCurve(to: to, control: c)
        case let .cubic(to, c1, c2): p.addCurve(to: to, control1: c1, control2: c2)
        case .close: p.closeSubpath()
        }
    }
    return p
}()

// MARK: The cover. App/Launch/CoverView.swift draws the same steps; keep the two in step.

/// Draws the cover into `rect` of `ctx` (in the context's y-up pixels), optionally clipped to
/// iOS's corner rounding.
func drawCover(_ face: BookCoverColors, in ctx: CGContext, rect: CGRect, rounded: Bool) {
    typealias B = BookCover
    ctx.saveGState()
    ctx.translateBy(x: rect.minX, y: rect.maxY)
    ctx.scaleBy(x: rect.width / 100, y: -rect.height / 100)
    if rounded {
        let r = CGFloat(B.cornerRadius * 100)
        ctx.addPath(CGPath(roundedRect: CGRect(x: 0, y: 0, width: 100, height: 100), cornerWidth: r, cornerHeight: r, transform: nil))
        ctx.clip()
    }

    ctx.setFillColor(color(face.cover))
    ctx.fill(CGRect(x: 0, y: 0, width: 100, height: 100))
    ctx.setStrokeColor(color(face.crease))
    ctx.setLineWidth(B.creaseWidth)
    ctx.strokeLineSegments(between: [CGPoint(x: B.creaseX, y: 0), CGPoint(x: B.creaseX, y: 100)])

    // The holes first, so the thread passes into them and leaves a dark rim.
    ctx.setFillColor(color(face.hole))
    for y in B.holes {
        ctx.fillEllipse(in: CGRect(x: B.holeX - B.holeRadius, y: y - B.holeRadius, width: 2 * B.holeRadius, height: 2 * B.holeRadius))
    }
    let thread = CGMutablePath()
    for y in B.holes {
        thread.move(to: CGPoint(x: -2, y: y))
        thread.addLine(to: CGPoint(x: B.holeX, y: y))
    }
    thread.move(to: CGPoint(x: B.holeX, y: B.holes.first!))
    thread.addLine(to: CGPoint(x: B.holeX, y: B.holes.last!))
    ctx.addPath(thread)
    ctx.setStrokeColor(color(face.thread))
    ctx.setLineWidth(B.threadWidth)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    ctx.strokePath()

    ctx.setFillColor(color(face.slip))
    ctx.fill(CGRect(x: B.slip.x, y: B.slip.y, width: B.slip.width, height: B.slip.height))
    let o = B.gridOrigin
    let grid = CGMutablePath()
    grid.addRect(CGRect(x: o.x, y: o.y, width: B.cell, height: 4 * B.cell))
    for i in 1..<4 {
        grid.move(to: CGPoint(x: o.x, y: o.y + Double(i) * B.cell))
        grid.addLine(to: CGPoint(x: o.x + B.cell, y: o.y + Double(i) * B.cell))
    }
    ctx.addPath(grid)
    ctx.setStrokeColor(color(face.grid))
    ctx.setLineWidth(B.gridWidth)
    ctx.setLineCap(.butt)
    ctx.setLineJoin(.miter)
    ctx.strokePath()

    ctx.addPath(kanaPath)
    ctx.setFillColor(color(face.ink))
    ctx.fillPath()

    let m = B.markCentre
    ctx.setFillColor(color(face.mark))
    ctx.fillEllipse(in: CGRect(x: m.x - B.markRadius, y: m.y - B.markRadius, width: 2 * B.markRadius, height: 2 * B.markRadius))
    ctx.restoreGState()
}

/// A full-bleed square of the cover (iOS rounds the corners of icons itself).
func iconImage(_ face: BookCoverColors, px: Int) -> CGContext {
    let ctx = makeContext(px, px)
    drawCover(face, in: ctx, rect: CGRect(x: 0, y: 0, width: px, height: px), rounded: false)
    return ctx
}

/// The Mac icon: Apple's macOS grid (an 824 rounded square, radius 185.4, in a 1024 canvas,
/// 12 px above centre to leave room for the shadow), with a soft drop shadow.
func macImage(_ face: BookCoverColors, px: Int) -> CGContext {
    let ctx = makeContext(px, px)
    let s = CGFloat(px) / 1024
    let body = CGRect(x: 100 * s, y: 112 * s, width: 824 * s, height: 824 * s)
    let shape = CGPath(roundedRect: body, cornerWidth: 185.4 * s, cornerHeight: 185.4 * s, transform: nil)
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -10 * s), blur: 20 * s, color: color(0x000000, 0.3))
    ctx.addPath(shape)
    ctx.setFillColor(color(face.cover))
    ctx.fillPath()
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(shape)
    ctx.clip()
    drawCover(face, in: ctx, rect: body, rounded: false)
    ctx.restoreGState()
    return ctx
}

/// The launch image: the cover with iOS's rounding on a transparent square.
func launchImage(_ face: BookCoverColors, px: Int) -> CGContext {
    let ctx = makeContext(px, px)
    drawCover(face, in: ctx, rect: CGRect(x: 0, y: 0, width: px, height: px), rounded: true)
    return ctx
}

// MARK: Generated Swift.

func swiftSource() -> String {
    func f(_ v: CGFloat) -> String { String(format: "%.2f", v) }
    func pt(_ p: CGPoint) -> String { "CGPoint(x: \(f(p.x)), y: \(f(p.y)))" }
    var lines: [String] = []
    for step in kana {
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

    /// こ と ば こ, outlined from Shippori Mincho B1 and placed in the cover's genkō squares, in its
    /// 100-unit box (y down): the same outline the icons and the launch image are drawn with.
    enum CoverKana {
        static func path(in rect: CGRect) -> Path {
            unit.applying(
                CGAffineTransform(scaleX: rect.width / 100, y: rect.height / 100)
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

func writeJSON(_ object: [String: Any], to url: URL) throws {
    let data = try JSONSerialization.data(withJSONObject: object, options: [.prettyPrinted, .sortedKeys])
    try (String(data: data, encoding: .utf8)! + "\n").write(to: url, atomically: true, encoding: .utf8)
}

let info: [String: Any] = ["author": "xcode", "version": 1]
let lightDay = BookCover.colors(for: .light, isDark: false)
let lightNight = BookCover.colors(for: .light, isDark: true)

/// The launch image's side in points; App's CoverView.side must match.
let launchSide = 122
let launchSet = assets.appendingPathComponent("LaunchImage.imageset")
for old in (try? FileManager.default.contentsOfDirectory(atPath: launchSet.path)) ?? [] where old.hasSuffix(".png") {
    try FileManager.default.removeItem(at: launchSet.appendingPathComponent(old))
}
var launchImages: [[String: Any]] = []
for (name, face, isDark) in [("launch-light", lightDay, false), ("launch-dark", lightNight, true)] {
    for scale in 1...3 {
        let file = "\(name)@\(scale)x.png"
        try write(launchImage(face, px: launchSide * scale), to: launchSet.appendingPathComponent(file))
        var entry: [String: Any] = ["filename": file, "idiom": "universal", "scale": "\(scale)x"]
        if isDark { entry["appearances"] = [["appearance": "luminosity", "value": "dark"]] }
        launchImages.append(entry)
    }
}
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
// The Light · Dark theme's paper, behind the launch cover.
try writeJSON(
    ["colors": [colorEntry(0xF6F7F4, dark: false), colorEntry(0x14171C, dark: true)], "info": info],
    to: assets.appendingPathComponent("LaunchBackground.colorset/Contents.json")
)

// The primary icon. Its Contents.json (iOS faces and the Mac sizes) is written by hand.
let iconSet = assets.appendingPathComponent("AppIcon.appiconset")
try write(iconImage(lightDay, px: 1024), to: iconSet.appendingPathComponent("icon-1024.png"))
try write(iconImage(lightNight, px: 1024), to: iconSet.appendingPathComponent("icon-1024-dark.png"))
try write(iconImage(BookCover.tinted, px: 1024), to: iconSet.appendingPathComponent("icon-1024-tinted.png"))
for size in [16, 32, 128, 256, 512] {
    try write(macImage(lightDay, px: size), to: iconSet.appendingPathComponent("mac-\(size).png"))
    try write(macImage(lightDay, px: size * 2), to: iconSet.appendingPathComponent("mac-\(size)@2x.png"))
}

func iconEntry(_ file: String, _ appearance: String?) -> [String: Any] {
    var entry: [String: Any] = ["filename": file, "idiom": "universal", "platform": "ios", "size": "1024x1024"]
    if let appearance { entry["appearances"] = [["appearance": "luminosity", "value": appearance]] }
    return entry
}

// The nine alternate icon sets, named AppIcon-<theme> as VerbKit's AppIconMatching expects.
for theme in ThemeID.allCases where theme != .light {
    let set = assets.appendingPathComponent("AppIcon-\(theme.rawValue).appiconset")
    try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
    try write(iconImage(BookCover.colors(for: theme, isDark: false), px: 1024), to: set.appendingPathComponent("icon-1024.png"))
    try write(iconImage(BookCover.colors(for: theme, isDark: true), px: 1024), to: set.appendingPathComponent("icon-1024-dark.png"))
    try write(iconImage(BookCover.tinted, px: 1024), to: set.appendingPathComponent("icon-1024-tinted.png"))
    try writeJSON(["images": [
        iconEntry("icon-1024.png", nil), iconEntry("icon-1024-dark.png", "dark"), iconEntry("icon-1024-tinted.png", "tinted"),
    ], "info": info], to: set.appendingPathComponent("Contents.json"))
}

// A 44 pt preview of every set, light and dark, for Settings › Theme.
for theme in ThemeID.allCases {
    let set = assets.appendingPathComponent("IconPreview-\(theme.rawValue).imageset")
    try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
    var images: [[String: Any]] = []
    for (name, isDark) in [("preview", false), ("preview-dark", true)] {
        for scale in 2...3 {
            let file = "\(name)@\(scale)x.png"
            try write(iconImage(BookCover.colors(for: theme, isDark: isDark), px: 44 * scale), to: set.appendingPathComponent(file))
            var entry: [String: Any] = ["filename": file, "idiom": "universal", "scale": "\(scale)x"]
            if isDark { entry["appearances"] = [["appearance": "luminosity", "value": "dark"]] }
            images.append(entry)
        }
    }
    try writeJSON(["images": images, "info": info], to: set.appendingPathComponent("Contents.json"))
}

let swiftDir = root.appendingPathComponent("App/Launch")
try FileManager.default.createDirectory(at: swiftDir, withIntermediateDirectories: true)
try swiftSource().write(to: swiftDir.appendingPathComponent("CoverKana.swift"), atomically: true, encoding: .utf8)

print("wrote the launch image, the iOS and Mac icons, \(ThemeID.allCases.count - 1) alternate icon sets, their previews and App/Launch/CoverKana.swift (\(kana.count) path steps)")
