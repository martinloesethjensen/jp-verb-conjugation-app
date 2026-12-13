import SwiftUI
import VerbKit

/// Why counters change sound, read by the counter's first sound: numbers 1, 3, 6, 8 and 10 down the
/// side, か行, さ行, は行 and "other" across, each cell a real reading from one counter. Tapping a number
/// says what happens to it and which counters it affects; tapping a column header lists that column's
/// counters. Tapping a cell speaks it. Irregular counters and one-off exceptions sit below.
struct SoundPatternsView: View {
    @Environment(\.palette) private var palette
    @Environment(CountersStore.self) private var store
    @AppStorage(LevelSettings.defaultsKey, store: .appGroup) private var hiddenLevelsRaw = ""
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var numberWidth: CGFloat = 32
    @ScaledMetric(relativeTo: .body) private var columnWidth: CGFloat = 92
    @State private var selected: CounterNumber = .n(6)
    @State private var selectedColumn: SoundColumnID?

    private var table: SoundPatternTable {
        soundPatternTable(from: store.counters.visible(in: LevelSettings(rawValue: hiddenLevelsRaw)))
    }

    private func label(_ number: CounterNumber) -> String { number == .what ? "何" : number.key }

    var body: some View {
        let table = table
        Group {
            if table.columns.isEmpty && table.irregular.isEmpty {
                PaperEmptyState("No Counters", message: "Counters hidden by your level settings have no patterns to show.")
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        Text("Find the counter's first sound, then read across. Tap a number or a column.")
                            .font(.subheadline)
                            .foregroundStyle(palette.muted)
                        tableView(table)
                        explanation(table)
                        exceptions(table)
                    }
                    .padding(16)
                }
            }
        }
        .paperBackground()
        .navigationTitle("Why counters change sound")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
    }

    // MARK: table

    @ViewBuilder private func tableView(_ table: SoundPatternTable) -> some View {
        let grid = grid(table)
        if typeSize.isAccessibilitySize {
            ScrollView(.horizontal, showsIndicators: false) { grid }
        } else {
            grid
        }
    }

    private func grid(_ table: SoundPatternTable) -> some View {
        Grid(horizontalSpacing: 4, verticalSpacing: 4) {
            GridRow(alignment: .top) {
                Color.clear.frame(width: numberWidth, height: 1)
                ForEach(table.columns) { column in header(column) }
            }
            ForEach(table.numbers) { number in
                GridRow {
                    numberButton(number)
                    ForEach(table.columns) { column in cell(table, number, column.id) }
                }
            }
        }
    }

    private func header(_ column: SoundPatternColumn) -> some View {
        let on = selectedColumn == column.id
        return Button {
            selectedColumn = on ? nil : column.id
        } label: {
            VStack(spacing: 2) {
                JapaneseText(units: rowUnits(column.id.title))
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(palette.ink)
                // Each counter with its reading, wrapping only between counters.
                JapaneseText(units: Counter.listUnits(column.counters, separator: " "))
                    .font(.caption)
                    .foregroundStyle(palette.muted)
                    .multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity, minHeight: 44)
            .frame(minWidth: typeSize.isAccessibilitySize ? columnWidth : 0)
            .overlay {
                if on { RoundedRectangle(cornerRadius: 8).strokeBorder(palette.button, lineWidth: 2) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(column.id.title), \(column.counters.map(\.counter).uniqued().joined(separator: ", "))")
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func numberButton(_ number: CounterNumber) -> some View {
        Button {
            selected = number
            selectedColumn = nil
        } label: {
            Text(label(number))
                .font(.headline)
                .foregroundStyle(selected == number && selectedColumn == nil ? palette.button : palette.muted)
                .frame(width: numberWidth, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Number \(label(number))")
        .accessibilityAddTraits(selected == number ? .isSelected : [])
    }

    @ViewBuilder private func cell(_ table: SoundPatternTable, _ number: CounterNumber, _ column: SoundColumnID) -> some View {
        if let cell = table.cell(number, column) {
            Text(cell.reading)
                .font(.callout)
                .foregroundStyle(palette.ink)
                .soundChangeMark(cell.changed)
                .multilineTextAlignment(.center)
                .minimumScaleFactor(0.7)
                .frame(maxWidth: .infinity, minHeight: 44)
                .frame(minWidth: typeSize.isAccessibilitySize ? columnWidth : 0)
                .overlay {
                    if selected == number && selectedColumn == nil {
                        RoundedRectangle(cornerRadius: 8).strokeBorder(palette.button.opacity(0.5), lineWidth: 1)
                    }
                }
                .contentShape(RoundedRectangle(cornerRadius: 8))
                .speakOnTap(cell.reading)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("\(column.title), \(label(number)), \(cell.reading)\(cell.changed ? ", sound changes" : "")")
                .accessibilityHint("Speaks the reading")
                .accessibilityAddTraits(.isButton)
        } else {
            Color.clear.frame(minHeight: 44)
        }
    }

    // MARK: explanation

    private func explanation(_ table: SoundPatternTable) -> some View {
        let columns = selectedColumn.flatMap { id in table.columns.first { $0.id == id } }
        let affected = table.affected(for: selected)
        let shown = columns?.counters ?? affected
        return VStack(alignment: .leading, spacing: 8) {
            JapaneseText(units: rowUnits(columns.map { "\($0.id.title) counters" } ?? table.sentence(for: selected)))
                .font(.headline)
                .foregroundStyle(palette.ink)
            if !shown.isEmpty {
                WrappingFlowLayout {
                    ForEach(shown.uniqued(by: \.id)) { counter in
                        NavigationLink(value: CounterDestination.counter(counter, focus: columns == nil ? selected : nil)) {
                            JapaneseText(units: counter.headwordUnits).font(.headword(.title3))
                        }
                        .buttonStyle(.paperSecondaryInline)
                        .accessibilityLabel("\(counter.counter), \(counter.reading)")
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(palette.card, in: RoundedRectangle(cornerRadius: 16)).overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(palette.rule, lineWidth: 1))
        .accessibilityElement(children: .contain)
    }

    private func exceptions(_ table: SoundPatternTable) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if !table.exceptions.isEmpty {
                JapaneseText(units: exceptionUnits(table.exceptions))
            }
            if !table.irregular.isEmpty {
                JapaneseText(units: Counter.listUnits(table.irregular, separator: ", ")
                    + [TextUnit(text: ": learn each reading", glueToPrevious: true)])
            }
        }
        .font(.footnote)
        .foregroundStyle(palette.muted)
    }

    /// A title or sentence naming kana rows, with 行 read ぎょう ("6 → ろっ in か行 and は行").
    /// Words stay separate units so the line can wrap between them; か行 itself never splits.
    private func rowUnits(_ text: String) -> [TextUnit] {
        var units: [TextUnit] = []
        for (index, word) in text.split(separator: " ", omittingEmptySubsequences: false).enumerated() {
            if index > 0 { units.append(TextUnit(text: " ", glueToPrevious: true)) }
            let parts = word.split(separator: "行", maxSplits: 1, omittingEmptySubsequences: false)
            units.append(TextUnit(text: String(parts[0])))
            guard parts.count == 2 else { continue }
            units.append(TextUnit(text: "行", reading: "ぎょう", glueToPrevious: true))
            if !parts[1].isEmpty { units.append(TextUnit(text: String(parts[1]), glueToPrevious: true)) }
        }
        return units
    }

    /// "Exceptions: 階 at 3, 何 · 足 at 3, 何", every kanji with its reading (何 is なん here).
    private func exceptionUnits(_ exceptions: [SoundPatternException]) -> [TextUnit] {
        var units = [TextUnit(text: "Exceptions: ")]
        for (index, exception) in exceptions.enumerated() {
            if index > 0 { units.append(TextUnit(text: " · ", glueToPrevious: true)) }
            units += Counter.listUnits([exception.counter], separator: "")
            let numbers = exception.numbers.map(label)
            let plain = numbers.filter { $0 != "何" }.joined(separator: ", ")
            units.append(TextUnit(text: " at " + plain, glueToPrevious: true))
            if numbers.contains("何") {
                units.append(TextUnit(text: plain.isEmpty ? "" : ", ", glueToPrevious: true))
                units.append(TextUnit(text: "何", reading: "なん", glueToPrevious: true))
            }
        }
        return units.filter { !$0.text.isEmpty }
    }
}

private extension Sequence where Element: Hashable {
    /// Elements in order, each once (日 is two counters but one kanji).
    func uniqued() -> [Element] {
        var seen = Set<Element>()
        return filter { seen.insert($0).inserted }
    }
}

private extension Sequence {
    func uniqued<Key: Hashable>(by key: (Element) -> Key) -> [Element] {
        var seen = Set<Key>()
        return filter { seen.insert(key($0)).inserted }
    }
}
