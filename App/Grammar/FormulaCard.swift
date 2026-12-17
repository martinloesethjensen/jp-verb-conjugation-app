import SwiftUI
import VerbKit

/// The pattern at a glance, on genkō paper: the building block, +, the ending (chips switch between
/// a lesson's endings), and an example with the ending underlined. "Building blocks ›" explains
/// the blocks.
struct FormulaCard: View {
    let point: GrammarPoint
    let formula: GrammarFormula
    @Binding var selected: String?

    @Environment(\.palette) private var palette
    @Environment(VerbStore.self) private var verbStore
    @Environment(WordsStore.self) private var wordsStore
    /// Steps the live example through the app's words.
    @State private var offset = 0
    @State private var showingBlocks = false
    @Environment(\.dynamicTypeSize) private var typeSize

    private var ending: String { selected.flatMap { formula.endings.contains($0) ? $0 : nil } ?? formula.endings[0] }

    private var baseTitle: String {
        switch formula.base {
        case let .slot(slot): formula.isPlainForm ? "plain form" : slot.title
        case let .text(text): text
        }
    }

    /// A live example for a slotted formula, otherwise the written one.
    private var example: String? {
        if case .slot = formula.base,
           let rule = point.attachment.first(where: { $0.then == ending && !$0.slots.isEmpty }) {
            let pool: [SlotSource] = rule.wordClass == .verb ? verbStore.verbs : wordsStore.words(of: rule.wordClass)
            let eligible: [GrammarSlot: Set<String>] = rule.wordClass == .verb
                ? Dictionary(rule.slots.map { ($0, Set(rule.eligibleVerbs($0, among: verbStore.verbs).map(\.stableKey))) },
                             uniquingKeysWith: { first, _ in first })
                : [:]
            return rule.example(from: pool, eligible: eligible, offset: offset)?.built
        }
        return formula.examples[ending]
    }

    /// The base, +, and the ending: in a row, stacked at accessibility sizes so nothing overflows.
    @ViewBuilder
    private var formulaRow: some View {
        let base = Text(baseTitle)
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(palette.ink)
            .padding(.horizontal, 12).padding(.vertical, 6)
            .overlay(Capsule().stroke(palette.muted, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
        let plus = Text("+").font(.title3).foregroundStyle(palette.muted)
        let end = JapaneseText(ending).font(.headword(.title)).foregroundStyle(palette.ink)
        if typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 6) { base; plus; end }
        } else {
            WrappingFlowLayout(spacing: 10) { base; plus; end }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if formula.endings.count > 1 {
                WrappingFlowLayout(spacing: 8) {
                    ForEach(formula.endings, id: \.self) { option in
                        Button {
                            selected = option
                        } label: {
                            FilterChip(option, isOn: option == ending)
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(option == ending ? .isSelected : [])
                    }
                }
            }
            formulaRow
                .accessibilityElement(children: .combine)
            if let example {
                JapaneseText(example, emphasizing: GrammarHighlight.range(in: example, patterns: [ending]))
                    .font(.sentence(.title3))
                    .foregroundStyle(palette.ink)
            }
            HStack {
                Button("Building blocks ›") { showingBlocks = true }
                // Without "How it attaches" below, the card steps through the words itself.
                if case .slot = formula.base, point.formulaRepeatsAttachment {
                    Spacer()
                    Button("Try another word", systemImage: "arrow.triangle.2.circlepath") { offset += 1 }
                }
            }
            .buttonStyle(.plain)
            .font(.footnote.weight(.semibold))
            .foregroundStyle(palette.button)
        }
        .paperCard(cornerRadius: 14, ruled: true)
        .sheet(isPresented: $showingBlocks) { BuildingBlocksSheet() }
        .dismissOnLink { showingBlocks = false }
    }
}
