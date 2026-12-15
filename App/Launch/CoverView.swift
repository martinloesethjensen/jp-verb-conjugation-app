import SwiftUI
import VerbKit

/// The Kotobako cover: a theme half's stitch-bound book with こ と ば こ on its title slip, drawn
/// exactly like the launch image and the app icons (VerbKit's `BookCover` layout and colours,
/// the kana from `CoverKana`), with iOS's corner rounding. Keep the steps in step with
/// `drawCover` in scripts/generate-icon.swift. Fixed at 122 pt, the launch image's size; it never
/// scales with text size.
struct CoverView: View {
    let colors: BookCoverColors

    init(theme: ThemeID, isDark: Bool) {
        colors = BookCover.colors(for: theme, isDark: isDark)
    }

    static let side: CGFloat = 122

    var body: some View {
        Canvas { context, size in
            typealias B = BookCover
            let u = size.width / 100
            func point(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * u, y: y * u) }
            func rect(_ x: Double, _ y: Double, _ w: Double, _ h: Double) -> CGRect {
                CGRect(x: x * u, y: y * u, width: w * u, height: h * u)
            }
            func dot(_ x: Double, _ y: Double, _ r: Double) -> Path {
                Path(ellipseIn: rect(x - r, y - r, 2 * r, 2 * r))
            }

            context.clip(to: Path(roundedRect: CGRect(origin: .zero, size: size), cornerRadius: B.cornerRadius * size.width, style: .circular))
            context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(hex: colors.cover)))
            var crease = Path()
            crease.move(to: point(B.creaseX, 0))
            crease.addLine(to: point(B.creaseX, 100))
            context.stroke(crease, with: .color(Color(hex: colors.crease)), lineWidth: B.creaseWidth * u)

            // The holes first, so the thread passes into them and leaves a dark rim.
            for y in B.holes {
                context.fill(dot(B.holeX, y, B.holeRadius), with: .color(Color(hex: colors.hole)))
            }
            var thread = Path()
            for y in B.holes {
                thread.move(to: point(-2, y))
                thread.addLine(to: point(B.holeX, y))
            }
            thread.move(to: point(B.holeX, B.holes.first!))
            thread.addLine(to: point(B.holeX, B.holes.last!))
            context.stroke(
                thread, with: .color(Color(hex: colors.thread)),
                style: StrokeStyle(lineWidth: B.threadWidth * u, lineCap: .round, lineJoin: .round)
            )

            context.fill(Path(rect(B.slip.x, B.slip.y, B.slip.width, B.slip.height)), with: .color(Color(hex: colors.slip)))
            let o = B.gridOrigin
            var grid = Path(rect(o.x, o.y, B.cell, 4 * B.cell))
            for i in 1..<4 {
                grid.move(to: point(o.x, o.y + Double(i) * B.cell))
                grid.addLine(to: point(o.x + B.cell, o.y + Double(i) * B.cell))
            }
            context.stroke(grid, with: .color(Color(hex: colors.grid)), lineWidth: B.gridWidth * u)

            context.fill(CoverKana.path(in: CGRect(origin: .zero, size: size)), with: .color(Color(hex: colors.ink)))
            let m = B.markCentre
            context.fill(dot(m.x, m.y, B.markRadius), with: .color(Color(hex: colors.mark)))
        }
        .frame(width: Self.side, height: Self.side)
        .accessibilityHidden(true)
    }
}
