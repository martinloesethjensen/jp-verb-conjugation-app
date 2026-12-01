import Foundation

/// The ids present in the loaded data, per kind (and per file for examples), so a lesson shows only
/// items that exist: an item that left the data disappears quietly.
public struct KnownItems: Sendable {
    private let verbs: Set<String>
    private let words: Set<String>
    private let grammar: Set<String>
    private let counters: Set<String>
    private let examples: [ExampleSource: Set<String>]

    public init(verbs: [Verb] = [], words: [Word] = [], grammar: [GrammarPoint] = [], counters: [Counter] = []) {
        self.verbs = Set(verbs.map(\.id))
        self.words = Set(words.map(\.id))
        self.grammar = Set(grammar.map(\.id))
        self.counters = Set(counters.map(\.id))
        let grammarExamples = grammar.flatMap { point in
            point.usages.flatMap(\.examples) + point.pitfalls.flatMap(\.examples) + point.contrasts.flatMap(\.examples)
        }
        let counterExamples = counters.flatMap { $0.examples + $0.pitfalls.flatMap(\.examples) }
        self.examples = [
            .verbs: Set(verbs.flatMap(\.examples).compactMap(\.id)),
            .grammar: Set(grammarExamples.compactMap(\.id)),
            .counters: Set(counterExamples.compactMap(\.id)),
        ]
    }

    public func contains(_ ref: ItemRef) -> Bool {
        switch ref.kind {
        case .verb: verbs.contains(ref.id)
        case .word: words.contains(ref.id)
        case .grammar: grammar.contains(ref.id)
        case .counter: counters.contains(ref.id)
        case .example: ref.source.map { examples[$0]?.contains(ref.id) ?? false } ?? false
        }
    }
}
