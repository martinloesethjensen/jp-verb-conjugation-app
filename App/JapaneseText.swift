import SwiftUI
import VerbKit

/// A drop-in replacement for `Text` for strings that may contain kanji: with
/// furigana on, readings are drawn above the kanji the dictionary knows.
///
/// It is plain `Text` whenever there is nothing to annotate (furigana is off,
/// the dictionary hasn't loaded, or no kanji in the string has a reading), so
/// kana-only strings keep SwiftUI's normal wrapping. Callers style it like a
/// `Text`: `.font`, `.foregroundStyle`, `.bold()`, `.multilineTextAlignment`
/// and `.lineLimit` all come through the environment.
struct JapaneseText: View {
    private let text: String
    /// Readings given by the caller instead of looked up (a verb's own dictionary form).
    private let fixedUnits: [TextUnit]?
    /// Characters drawn bold and underlined (the verb form in an example sentence).
    private let emphasis: Range<Int>?
    /// How `emphasis` is drawn: underlined in ink, or struck through in `mark` (a wrong part).
    private var marksWrong = false
    /// When set, the text wraps only after this character (a lesson title's ・).
    private var breakSeparator: Character?
    @Environment(\.furiganaEnabled) private var enabled
    @Environment(\.furiganaDictionary) private var dictionary
    @Environment(\.multilineTextAlignment) private var alignment
    @Environment(\.lineLimit) private var lineLimit
    @Environment(\.palette) private var palette

    init(_ text: String) {
        self.init(text, emphasizing: nil)
    }

    /// `text` with the characters in `emphasizing` bold and underlined in ink, with furigana on
    /// or off. `nil` draws it like `init(_:)`.
    init(_ text: String, emphasizing: Range<Int>?) {
        self.text = text
        self.fixedUnits = nil
        self.emphasis = emphasizing
    }

    /// `text` with the characters in `marking` struck through in the theme's `mark` (the wrong part
    /// of a wrong form). The readings are looked up for the whole text, so a word split by the mark
    /// keeps its reading.
    init(_ text: String, marking: Range<Int>?) {
        self.init(text, emphasizing: marking)
        marksWrong = true
    }

    /// `units` already carry their readings; they still follow the furigana setting.
    init(units: [TextUnit]) {
        self.text = units.map(\.text).joined()
        self.fixedUnits = units
        self.emphasis = nil
    }

    /// This text wrapping only after `separator`, so a title such as 〜でしょう・〜と思う breaks
    /// between its patterns. A part too wide for a line still wraps inside.
    func breaksOnlyAfter(_ separator: Character) -> JapaneseText {
        var copy = self
        copy.breakSeparator = separator
        return copy
    }

    var body: some View {
        let looked = enabled ? (fixedUnits ?? dictionary?.units(for: text) ?? []) : []
        let emphasized = emphasis.map { TextUnit.emphasizing(looked, characters: $0) } ?? looked
        let units = breakSeparator.map { TextUnit.breakingOnlyAfter(emphasized, separator: $0) } ?? emphasized
        if units.contains(where: { $0.reading != nil }) {
            let flow = RubyFlowLayout(glue: units.map(\.glueToPrevious), alignment: alignment, maxLines: lineLimit,
                                      overhangs: Self.overhangs(units)) {
                ForEach(units.indices, id: \.self) { index in
                    UnitView(unit: units[index], marksWrong: marksWrong)
                }
            }
            if lineLimit != nil {
                flow.clipped()
            } else {
                flow
            }
        } else if let emphasis, let parts = Self.split(text, at: emphasis) {
            if marksWrong {
                Text("\(Text(parts.before))\(Text(parts.middle).foregroundStyle(palette.mark).strikethrough(color: palette.mark))\(Text(parts.after))")
            } else {
                Text("\(Text(parts.before))\(Text(parts.middle).bold().underline(color: palette.ink))\(Text(parts.after))")
            }
        } else if let breakSeparator {
            Text(TextUnit.plainBreakingOnlyAfter(text, separator: breakSeparator))
                .accessibilityLabel(text)
        } else {
            Text(text)
        }
    }

    /// Per unit with a reading, whether the plain unit on each side ends (or starts) with kana its
    /// reading may reach over. Never over kanji or another reading.
    private static func overhangs(_ units: [TextUnit]) -> [(left: Bool, right: Bool)] {
        func isKana(_ c: Character?) -> Bool {
            guard let c else { return false }
            return c.unicodeScalars.allSatisfy { (0x3041...0x30FF).contains($0.value) }
        }
        return units.indices.map { index in
            guard units[index].reading != nil else { return (false, false) }
            let before = index > 0 && units[index - 1].reading == nil ? units[index - 1].text.last : nil
            let after = index + 1 < units.count && units[index + 1].reading == nil ? units[index + 1].text.first : nil
            return (isKana(before), isKana(after))
        }
    }

    /// `text` cut around `range` (clamped), or nil when the clamped range is empty.
    private static func split(_ text: String, at range: Range<Int>) -> (before: String, middle: String, after: String)? {
        let chars = Array(text)
        let lower = min(max(range.lowerBound, 0), chars.count)
        let upper = min(max(range.upperBound, lower), chars.count)
        guard lower < upper else { return nil }
        return (String(chars[..<lower]), String(chars[lower..<upper]), String(chars[upper...]))
    }

    private struct UnitView: View {
        let unit: TextUnit
        var marksWrong = false
        @Environment(\.palette) private var palette

        var body: some View {
            if let reading = unit.reading {
                RubyPairLayout {
                    Text(reading).lineLimit(1).fixedSize().scaleEffect(RubyPairLayout.scale)
                    base
                }
            } else {
                base
            }
        }

        /// The emphasised base is bold and underlined (or, for a wrong part, struck through in
        /// `mark`); its reading above stays plain.
        @ViewBuilder
        private var base: some View {
            if marksWrong && unit.isEmphasized {
                Text(unit.text)
                    .foregroundStyle(palette.mark)
                    .strikethrough(color: palette.mark)
                    .lineLimit(1)
                    .fixedSize()
            } else {
                Text(unit.text)
                    .bold(unit.isEmphasized)
                    .underline(unit.isEmphasized, color: palette.ink)
                    .lineLimit(1)
                    .fixedSize()
            }
        }
    }
}
