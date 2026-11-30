import VerbKit

extension CourseContext {
    /// What My course resolves against right now: the grammar points and textbooks, the courses on
    /// offer, and every id in the loaded data.
    @MainActor
    static func current(
        verbStore: VerbStore, wordsStore: WordsStore, countersStore: CountersStore, catalogue: CourseCatalogueStore
    ) -> CourseContext {
        CourseContext(
            points: verbStore.grammarPoints, textbooks: verbStore.textbooks, catalogue: catalogue.courses,
            known: KnownItems(verbs: verbStore.verbs, words: wordsStore.words, grammar: verbStore.grammarPoints,
                              counters: countersStore.counters)
        )
    }
}
