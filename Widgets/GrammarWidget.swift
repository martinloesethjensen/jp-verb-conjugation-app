import SwiftData
import SwiftUI
import VerbKit
import WidgetKit

/// Reads the shared store; the widget never writes it.
@MainActor
enum GrammarLoader {
    static func points() -> [GrammarPoint] {
        guard let container = try? VerbModelContainer.make() else { return [] }
        let persisting = SwiftDataGrammarPersisting(modelContext: ModelContext(container))
        return (try? persisting.loadAllGrammarPoints()) ?? []
    }

    /// The first example as ruby units with the lesson's pattern emphasised: readings from the
    /// shared furigana dictionary when "Show furigana" is on, plain text otherwise.
    static func exampleUnits(for point: GrammarPoint?) -> [TextUnit] {
        guard let point, let text = point.usages.first?.examples.first?.jp else { return [] }
        let showsFurigana = UserDefaults.verbKitAppGroup.object(forKey: FuriganaSetting.defaultsKey) as? Bool ?? true
        var units = [TextUnit(text: text)]
        if showsFurigana, let container = try? VerbModelContainer.make(),
           let dictionary = try? SwiftDataFuriganaPersisting(modelContext: ModelContext(container)).loadFuriganaDictionary() {
            units = dictionary.units(for: text)
        }
        guard let range = GrammarHighlight.range(in: text, patterns: GrammarHighlight.patterns(of: point)) else { return units }
        return TextUnit.emphasizing(units, characters: range)
    }
}

struct GrammarEntry: TimelineEntry {
    let date: Date
    /// nil while the app has not downloaded any data yet.
    let point: GrammarPoint?
    /// The point's first example, ready for `WidgetRubyLine`.
    var exampleUnits: [TextUnit] = []

    @MainActor
    static func make(date: Date, point: GrammarPoint?) -> GrammarEntry {
        GrammarEntry(date: date, point: point, exampleUnits: GrammarLoader.exampleUnits(for: point))
    }
}

struct GrammarProvider: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> GrammarEntry {
        GrammarEntry(date: .now, point: .sample)
    }

    func snapshot(for configuration: GrammarWidgetIntent, in context: Context) async -> GrammarEntry {
        await GrammarEntry.make(date: .now, point: choose(for: configuration, at: .now))
    }

    func timeline(for configuration: GrammarWidgetIntent, in context: Context) async -> Timeline<GrammarEntry> {
        let now = Date()
        let entry = await GrammarEntry.make(date: now, point: choose(for: configuration, at: now))
        let calendar = Calendar.current
        switch configuration.mode {
        case .lessonOfTheDay:
            let midnight = calendar.nextDate(after: now, matching: DateComponents(hour: 0, minute: 0), matchingPolicy: .nextTime) ?? now.addingTimeInterval(3600)
            let nextMidnight = calendar.nextDate(after: midnight, matching: DateComponents(hour: 0, minute: 0), matchingPolicy: .nextTime) ?? midnight.addingTimeInterval(24 * 3600)
            // The second entry lands exactly at midnight with the next day's lesson.
            let tomorrow = await GrammarEntry.make(date: midnight, point: choose(for: configuration, at: midnight))
            return Timeline(entries: [entry, tomorrow], policy: .after(nextMidnight))
        case .random:
            return Timeline(entries: [entry], policy: .after(now.addingTimeInterval(3 * 3600)))
        case .pick:
            return Timeline(entries: [entry], policy: .never)
        }
    }

    @MainActor
    private func choose(for configuration: GrammarWidgetIntent, at date: Date) -> GrammarPoint? {
        let allPoints = GrammarLoader.points()
        // Day and random picks use the visible levels; never fall back to the empty state because of levels.
        let visible = allPoints.visible(in: LevelSettings.load())
        let points = visible.isEmpty ? allPoints : visible
        switch configuration.mode {
        case .lessonOfTheDay:
            return DailyPick.element(of: points, on: date)
        case .random:
            var generator = SystemRandomNumberGenerator()
            return DailyPick.random(of: points, using: &generator)
        case .pick:
            if let id = configuration.lesson?.id, let point = allPoints.first(where: { $0.id == id }) {
                return point
            }
            return DailyPick.element(of: points, on: date)
        }
    }
}

struct GrammarRuleWidget: Widget {
    let kind = "GrammarRuleWidget"

    // The Lock Screen (accessory) families do not exist on macOS.
    #if os(iOS)
    private static let families: [WidgetFamily] = [.systemSmall, .systemMedium, .accessoryRectangular, .accessoryInline]
    #else
    private static let families: [WidgetFamily] = [.systemSmall, .systemMedium]
    #endif

    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: kind, intent: GrammarWidgetIntent.self, provider: GrammarProvider()) { entry in
            GrammarWidgetView(entry: entry)
                .widgetThemed(date: entry.date)
        }
        .configurationDisplayName("Grammar Rule")
        .description("A grammar lesson from Verb Table, on your Home or Lock Screen.")
        .supportedFamilies(Self.families)
    }
}
