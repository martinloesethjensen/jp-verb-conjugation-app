public extension Verb {
    /// One of the verb's kana forms as a form table writes it: spelled with the verb's kanji, the
    /// part that differs from `other` (the dictionary form unless given) emphasised, and allowed to
    /// wrap only before a polite or past ending (食べられ / ませんでした), never inside one.
    func writtenForm(_ kana: String, comparedWith other: String? = nil) -> [TextUnit] {
        let units = units(for: kana)
        let written = units.reduce(0) { $0 + $1.text.count }
        // Kana and kanji differ in length only inside the stem's reading.
        let shift = kana.count - written
        let split = FormSplit.split(kana, from: other ?? dict)
        let stem = split.stem.count < (units.first?.reading?.count ?? 0) ? 0 : split.stem.count - shift
        let emphasized = split.hasEnding ? TextUnit.emphasizing(units, characters: stem..<written) : units
        let tail = Self.breakableEndings.first { kana.hasSuffix($0) && kana.count > $0.count }
        return TextUnit.breakingOnly(before: tail.map { written - $0.count }, in: emphasized)
    }

    /// The endings a long form may wrap before, longest first where one ends with another.
    private static var breakableEndings: [String] {
        ["ませんでした", "ましょう", "ません", "ました", "ます", "なかった", "んです", "んだ"]
    }
}

extension TextUnit {
    /// `units` glued into one piece that may wrap only before the character at `offset`; a plain
    /// unit across it is cut there. Nil glues everything.
    static func breakingOnly(before offset: Int?, in units: [TextUnit]) -> [TextUnit] {
        var result: [TextUnit] = []
        var position = 0
        for unit in units {
            let start = position
            position += unit.text.count
            if let offset, unit.reading == nil, start < offset, offset < position {
                let characters = Array(unit.text)
                result.append(TextUnit(text: String(characters[..<(offset - start)]), glueToPrevious: start > 0,
                                       isEmphasized: unit.isEmphasized))
                result.append(TextUnit(text: String(characters[(offset - start)...]), isEmphasized: unit.isEmphasized))
            } else {
                var copy = unit
                copy.glueToPrevious = start > 0 && start != offset
                result.append(copy)
            }
        }
        return result
    }
}
