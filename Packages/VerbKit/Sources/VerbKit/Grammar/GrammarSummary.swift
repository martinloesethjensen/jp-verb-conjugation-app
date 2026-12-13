import Foundation

public extension GrammarPoint {
    /// The summary cut to one phrase for a list row (`shortSummary(of:)`).
    var shortSummary: String { Self.shortSummary(of: summary) }

    /// `summary`'s first sentence without its full stop, and without the examples after a colon
    /// when the words before it stand alone ("〜たい says that you want to do something: 食べたい"
    /// → "〜たい says that you want to do something"). A one-word lead ("Advice: …") keeps its
    /// colon. A sentence ends at . ! ? (or one followed by a closing quote) before a space, or at 。.
    static func shortSummary(of summary: String) -> String {
        var sentence = summary
        if let end = summary.range(of: #"[.!?]["”]?(?=\s)|。"#, options: .regularExpression) {
            sentence = String(summary[..<end.upperBound])
        }
        if let colon = sentence.range(of: #":\s"#, options: .regularExpression) {
            let lead = sentence[..<colon.lowerBound]
            if lead.split(separator: " ").count >= 3 {
                sentence = String(lead)
            }
        }
        sentence = sentence.trimmingCharacters(in: .whitespaces)
        if sentence.hasSuffix(".") || sentence.hasSuffix("。") {
            sentence.removeLast()
        } else if sentence.hasSuffix(".\"") || sentence.hasSuffix(".”") {
            sentence.remove(at: sentence.index(sentence.endIndex, offsetBy: -2))
        }
        return sentence
    }
}
