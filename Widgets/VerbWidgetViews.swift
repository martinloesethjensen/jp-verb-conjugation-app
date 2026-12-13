import SwiftUI
import VerbKit
import WidgetKit

struct VerbWidgetView: View {
    @Environment(\.palette) private var palette
    let entry: VerbEntry
    @Environment(\.widgetFamily) private var family

    var body: some View {
        if let verb = entry.verb {
            content(for: verb)
                .widgetURL(Route.verb(verb.id).url)
                .containerBackground(for: .widget) { background }
        } else {
            empty
                .containerBackground(for: .widget) { background }
        }
    }

    @ViewBuilder private var background: some View {
        WidgetTheme.background(isHome: isHome, palette: palette)
    }

    @ViewBuilder private var empty: some View {
        WidgetEmptyState(message: "Open Verb Table to load verbs", isHome: isHome, isInline: isInline)
    }

    private var isHome: Bool { family == .systemSmall || family == .systemMedium }

    #if os(iOS)
    private var isInline: Bool { family == .accessoryInline }
    private var isRectangular: Bool { family == .accessoryRectangular }
    #else
    private var isInline: Bool { false }
    private var isRectangular: Bool { false }
    #endif

    @ViewBuilder private func content(for verb: Verb) -> some View {
        if family == .systemMedium {
            HStack(alignment: .top, spacing: 14) {
                // A fixed headword column leaves the forms room to breathe.
                small(verb).frame(width: 116)
                formsGrid(verb)
            }
        } else if isRectangular {
            VStack(alignment: .leading, spacing: 1) {
                Text(verb.kanji ?? verb.dict).font(.headline).bold()
                Text(verb.meaning).font(.caption).lineLimit(1)
                Text(verb.forms.masuPos).font(.caption)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else if isInline {
            Text("\(verb.dict) · \(verb.meaning)")
        } else {
            small(verb)
        }
    }

    /// The board's small widget: caption, the headword in Mincho with its reading above, the
    /// meaning, then the type dot with its name and level.
    private func small(_ verb: Verb) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            WidgetCaption(text: "Verb of the day", color: palette.muted)
            Spacer(minLength: 0)
            WidgetRuby(text: verb.kanji ?? verb.dict, reading: verb.kanji == nil ? nil : verb.dict, size: 34,
                       color: palette.ink, readingColor: palette.muted)
            Spacer(minLength: 0)
            Text(verb.meaning).font(.subheadline.weight(.semibold)).foregroundStyle(palette.ink).lineLimit(1)
            HStack(spacing: 5) {
                Circle().fill(verb.type.accentColor).frame(width: 7, height: 7).accessibilityHidden(true)
                Text(typeLine(verb)).font(.caption).foregroundStyle(palette.muted).lineLimit(1)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func typeLine(_ verb: Verb) -> String {
        let name = switch verb.type {
        case .ru: "Ru-verb"
        case .u: "U-verb"
        case .irregular: "Irregular"
        }
        return [name, verb.jlpt?.rawValue].compactMap { $0 }.joined(separator: " · ")
    }

    private func formsGrid(_ verb: Verb) -> some View {
        let cells: [(String, String)] = [
            ("て-form", verb.forms.te),
            ("Past", verb.forms.shortPast),
            ("Negative", verb.forms.shortNeg),
            ("Potential", verb.forms.potential ?? ""),
        ].filter { !$0.1.isEmpty }
        return LazyVGrid(columns: [GridItem(.flexible(), spacing: 12, alignment: .topLeading), GridItem(.flexible(), alignment: .topLeading)], alignment: .leading, spacing: 10) {
            ForEach(cells, id: \.0) { cell in
                VStack(alignment: .leading, spacing: 0) {
                    Text(cell.0).font(.caption2).foregroundStyle(palette.muted)
                    Text(cell.1).font(.callout).foregroundStyle(palette.ink).minimumScaleFactor(0.6).lineLimit(1)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

extension Verb {
    /// Shown in the widget gallery and as the placeholder before real data loads.
    static let sample = Verb(
        type: .ru, label: "Ichidan", dict: "たべる", kanji: "食べる", meaning: "to eat", description: "",
        forms: VerbForms(
            masuPos: "たべます", masuNeg: "たべません", masuPast: "たべました", masuPastNeg: "たべませんでした",
            te: "たべて", shortPos: "たべる", shortNeg: "たべない", shortPast: "たべた", shortPastNeg: "たべなかった",
            potential: "たべられる"),
        examples: [])
}

#if DEBUG
private let sampleProvider = VerbEntry(date: .now, verb: .sample)

#Preview("Small", as: .systemSmall) {
    VerbTableWidget()
} timeline: {
    sampleProvider
}

#Preview("Medium", as: .systemMedium) {
    VerbTableWidget()
} timeline: {
    sampleProvider
}

#if os(iOS)
#Preview("Lock Screen", as: .accessoryRectangular) {
    VerbTableWidget()
} timeline: {
    sampleProvider
}
#endif
#endif
