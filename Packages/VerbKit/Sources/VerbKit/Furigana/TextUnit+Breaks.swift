public extension TextUnit {
    /// `units` that may wrap only after `separator`: a lesson title such as 〜でしょう・〜と思う breaks
    /// between its patterns, never inside one. A plain unit with the separator inside it splits
    /// just after it; readings stay with their kanji. Every unit glues to the one before it unless
    /// that one ends with the separator.
    static func breakingOnlyAfter(_ units: [TextUnit], separator: Character) -> [TextUnit] {
        var pieces: [TextUnit] = []
        for unit in units {
            guard unit.reading == nil, unit.text.dropLast().contains(separator) else {
                pieces.append(unit)
                continue
            }
            var current = ""
            for character in unit.text {
                current.append(character)
                if character == separator {
                    pieces.append(TextUnit(text: current, isEmphasized: unit.isEmphasized))
                    current = ""
                }
            }
            if !current.isEmpty {
                pieces.append(TextUnit(text: current, isEmphasized: unit.isEmphasized))
            }
        }
        return pieces.enumerated().map { index, unit in
            var glued = unit
            glued.glueToPrevious = index > 0 && pieces[index - 1].text.last != separator
            return glued
        }
    }

    /// `text` for a plain `Text` that may wrap only after `separator`: a word joiner (U+2060) sits
    /// between every other pair of characters. Text with no other break still wraps where it must.
    static func plainBreakingOnlyAfter(_ text: String, separator: Character) -> String {
        var result = ""
        for (index, character) in text.enumerated() {
            if index > 0, result.last != separator {
                result.append("\u{2060}")
            }
            result.append(character)
        }
        return result
    }
}
