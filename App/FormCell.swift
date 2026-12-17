import SwiftUI
import VerbKit

/// One conjugated form in a table. The part shared with the dictionary form is
/// muted and the part that changed is bold ink, with no colour so nothing reads
/// as a link. A form identical to the dictionary form is drawn normally. It is spelled with the
/// verb's kanji, and a long one wraps only before its polite or past ending.
struct FormCell: View {
    let form: String
    let verb: Verb
    /// The form it is compared with; nil for the dictionary form.
    var comparedWith: String?
    @Environment(\.palette) private var palette

    var body: some View {
        let units = verb.writtenForm(form, comparedWith: comparedWith)
        JapaneseText(form: units)
            .foregroundStyle(units.contains(where: \.isEmphasized) ? palette.muted : palette.ink)
        // Wrap rather than shrink or truncate: long forms stay whole at the reader's text size.
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
        .speakOnTap(form)
        .textActions(units.map(\.text).joined())
    }
}
