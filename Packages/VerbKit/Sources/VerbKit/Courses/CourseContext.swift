import Foundation

/// What My course resolves against: the grammar points (textbook mappings), the textbooks, the
/// courses on offer and the ids in the data.
public struct CourseContext: Sendable {
    public var points: [GrammarPoint]
    public var textbooks: [Textbook]
    public var catalogue: [CatalogueCourse]
    public var known: KnownItems

    public init(points: [GrammarPoint], textbooks: [Textbook], catalogue: [CatalogueCourse] = [], known: KnownItems) {
        self.points = points
        self.textbooks = textbooks
        self.catalogue = catalogue
        self.known = known
    }
}
