import SwiftUI

/// One kanji-with-reading unit: the reading sits above the base, centred.
///
/// SwiftUI can't tell us a font's point size, so the reading is rendered in
/// the inherited font and scaled to half. The scale is a render transform,
/// which doesn't change layout, so this layout reserves half the reading's
/// height above the base and centres the (unscaled) reading subview on the
/// spot where the scaled one should appear. The unit is as wide as the wider
/// of its base and its scaled reading, so neighbours never collide.
struct RubyPairLayout: Layout {
    static let scale: CGFloat = 0.5

    /// Asking a pair for its size with this proposal returns just its base's width, so
    /// `RubyFlowLayout` can tell how far a wide reading overhangs its kanji.
    static let baseWidthProposal = ProposedViewSize(width: 0, height: nil)

    /// Placing a pair with this proposal lines its reading and base up on the left edge instead of
    /// centring them: the first unit of a line, so a wide reading leaves no gap before its kanji.
    static let flushProposal = ProposedViewSize(width: nil, height: 0)

    /// Subviews: [reading, base].
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let reading = subviews[0].sizeThatFits(.unspecified)
        let base = subviews[1].sizeThatFits(.unspecified)
        return CGSize(
            width: proposal.width == 0 ? base.width : max(base.width, reading.width * Self.scale),
            height: base.height + reading.height * Self.scale
        )
    }

    /// The pair sits on its base text's baseline, so rows that align on text
    /// baselines (kana beside kanji) line up the same as they do with `Text`.
    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize,
                           subviews: Subviews, cache: inout ()) -> CGFloat? {
        guard guide == .firstTextBaseline || guide == .lastTextBaseline else { return nil }
        let base = subviews[1]
        return bounds.maxY - base.sizeThatFits(.unspecified).height + base.dimensions(in: .unspecified)[guide]
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let reading = subviews[0].sizeThatFits(.unspecified)
        let base = subviews[1].sizeThatFits(.unspecified)
        let flush = proposal.height == 0
        subviews[1].place(
            at: CGPoint(x: flush ? bounds.minX : bounds.midX - base.width / 2, y: bounds.maxY - base.height),
            anchor: .topLeading,
            proposal: ProposedViewSize(base)
        )
        subviews[0].place(
            at: CGPoint(x: flush ? bounds.minX + reading.width * Self.scale / 2 : bounds.midX, y: bounds.minY + reading.height * Self.scale / 2),
            anchor: .center,
            proposal: ProposedViewSize(reading)
        )
    }
}

/// Flows units left to right and wraps them into lines.
///
/// - Units flagged as glued to the previous one (closing punctuation) are
///   never separated from it, so a line never starts with 。 or 、. Only a glued
///   run wider than the whole line wraps inside.
/// - Every line is as tall as the tallest unit in the whole string, and units
///   sit on the line's bottom edge, so lines don't jitter and every base
///   shares a baseline.
/// - `maxLines` clips the text after that many lines (no ellipsis).
/// - A reading wider than its kanji (勉強 べんきょう) may overhang the kana beside it, as in
///   Japanese typesetting, instead of pushing them away; `overhangs` says, per unit, whether its
///   left and right neighbours on the same line are kana it may reach over. At the start of a line
///   the kanji sits flush with the edge and its reading reaches right only.
struct RubyFlowLayout: Layout {
    var glue: [Bool]
    var alignment: TextAlignment
    var maxLines: Int?
    var overhangs: [(left: Bool, right: Bool)] = []

    /// The gap kept after a flush reading, as a share of its kanji's width.
    private static let readingGap: CGFloat = 0.1

    private struct Arrangement {
        var lines: [[Int]]      // subview indices per line
        var lineWidths: [CGFloat]
        var lineHeight: CGFloat
        var sizes: [CGSize]
        var leftTrims: [CGFloat] // how far each unit is drawn over its left neighbour
        var advances: [CGFloat]  // each unit's width in the line, after its overhangs
        var flush: Set<Int>      // units placed with their kanji on the line's left edge
    }

    private func arrange(_ subviews: Subviews, maxWidth: CGFloat) -> Arrangement {
        let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
        let lineHeight = sizes.map(\.height).max() ?? 0
        var leftTrims = Array(repeating: CGFloat(0), count: subviews.count)
        var rightTrims = leftTrims
        for index in subviews.indices where index < overhangs.count && (overhangs[index].left || overhangs[index].right) {
            let overhang = max(0, (sizes[index].width - subviews[index].sizeThatFits(RubyPairLayout.baseWidthProposal).width) / 2)
            if overhangs[index].left { leftTrims[index] = overhang }
            if overhangs[index].right { rightTrims[index] = overhang }
        }
        let baseTrims = (left: leftTrims, right: rightTrims)

        /// How `line` starts. A reading never overhangs past the start of its line; in leading text
        /// the first kanji sits flush with the edge and its reading reaches right over the kana
        /// after it. A lone unit (a chip, a headword) stays centred under its reading.
        func start(of line: [Int]) -> (rightTrim: CGFloat, flush: Bool) {
            guard let first = line.first, let last = line.last, line.count > 1 else { return (0, false) }
            let right = baseTrims.right[first]
            let base = subviews[first].sizeThatFits(RubyPairLayout.baseWidthProposal).width
            let excess = sizes[first].width - base
            guard alignment == .leading, excess > 0 else { return (right, false) }
            guard right > 0 else { return (0, true) }
            // Over one kana at most, stopping short of a reading that reaches back over it.
            let reachingBack = first + 2 <= last ? baseTrims.left[first + 2] : 0
            let room = min(base, sizes[first + 1].width) - reachingBack - base * Self.readingGap
            return (max(right, min(excess, room)), true)
        }
        /// A line's width with its edges settled. Wrapping and the reported size both use it, so
        /// laying the text out again at its own width gives the same lines.
        func width(of line: [Int]) -> CGFloat {
            guard let first = line.first, let last = line.last else { return 0 }
            var total = line.reduce(0) { $0 + sizes[$1].width - baseTrims.left[$1] - baseTrims.right[$1] }
            total += baseTrims.left[first] + baseTrims.right[first] - start(of: line).rightTrim
            if last != first { total += baseTrims.right[last] }
            return total
        }

        // Group each unit with the glued units after it; a group splits only when wider than a line.
        var groups: [[Int]] = []
        for index in subviews.indices {
            if index > 0, index < glue.count, glue[index], !groups.isEmpty {
                groups[groups.count - 1].append(index)
            } else {
                groups.append([index])
            }
        }

        var lines: [[Int]] = []
        var current: [Int] = []
        // Half a point of slack absorbs rounding when the text is placed at exactly its own width.
        let limit = maxWidth + 0.5
        // A glued group wider than a line (a long title part) falls back to wrapping per unit.
        let fitted = groups.flatMap { group -> [[Int]] in
            group.count > 1 && width(of: group) > limit ? group.map { [$0] } : [group]
        }
        for group in fitted {
            if !current.isEmpty, width(of: current + group) > limit {
                lines.append(current)
                current = []
            }
            current.append(contentsOf: group)
        }
        if !current.isEmpty { lines.append(current) }

        var flush: Set<Int> = []
        for line in lines {
            guard let first = line.first, let last = line.last else { continue }
            let start = start(of: line)
            rightTrims[last] = 0
            leftTrims[first] = 0
            rightTrims[first] = start.rightTrim
            if start.flush { flush.insert(first) }
        }
        return Arrangement(lines: lines, lineWidths: lines.map(width), lineHeight: lineHeight, sizes: sizes,
                           leftTrims: leftTrims,
                           advances: subviews.indices.map { sizes[$0].width - leftTrims[$0] - rightTrims[$0] },
                           flush: flush)
    }

    private func visibleLineCount(_ arrangement: Arrangement) -> Int {
        min(arrangement.lines.count, maxLines ?? .max)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let arrangement = arrange(subviews, maxWidth: proposal.width ?? .infinity)
        let visible = visibleLineCount(arrangement)
        let width = arrangement.lineWidths.prefix(visible).max() ?? 0
        return CGSize(width: width, height: CGFloat(visible) * arrangement.lineHeight)
    }

    /// The first (or last) visible line's text baseline, taken from the first
    /// unit on that line, so this lines up with neighbouring `Text` in a row.
    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize,
                           subviews: Subviews, cache: inout ()) -> CGFloat? {
        guard guide == .firstTextBaseline || guide == .lastTextBaseline, !subviews.isEmpty else { return nil }
        let arrangement = arrange(subviews, maxWidth: bounds.width)
        let visible = visibleLineCount(arrangement)
        guard visible > 0 else { return nil }
        let lineIndex = guide == .firstTextBaseline ? 0 : visible - 1
        guard let index = arrangement.lines[lineIndex].first else { return nil }
        let lineBottom = bounds.minY + CGFloat(lineIndex + 1) * arrangement.lineHeight
        return lineBottom - arrangement.sizes[index].height + subviews[index].dimensions(in: .unspecified)[guide]
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let arrangement = arrange(subviews, maxWidth: bounds.width)
        let visible = visibleLineCount(arrangement)

        for (lineIndex, line) in arrangement.lines.enumerated() {
            if lineIndex >= visible {
                // Past the line limit: park off-screen (the caller clips).
                for index in line {
                    subviews[index].place(at: CGPoint(x: bounds.minX, y: bounds.minY - 10_000), proposal: .zero)
                }
                continue
            }
            let lineWidth = arrangement.lineWidths[lineIndex]
            var x: CGFloat
            switch alignment {
            case .leading: x = bounds.minX
            case .center: x = bounds.minX + (bounds.width - lineWidth) / 2
            case .trailing: x = bounds.maxX - lineWidth
            }
            let lineBottom = bounds.minY + CGFloat(lineIndex + 1) * arrangement.lineHeight
            for index in line {
                let size = arrangement.sizes[index]
                subviews[index].place(
                    at: CGPoint(x: x - arrangement.leftTrims[index], y: lineBottom - size.height),
                    anchor: .topLeading,
                    proposal: arrangement.flush.contains(index) ? RubyPairLayout.flushProposal : ProposedViewSize(size)
                )
                x += arrangement.advances[index]
            }
        }
    }
}
