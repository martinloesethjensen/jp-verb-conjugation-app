import Foundation

/// Who a course credits. A role this build doesn't know reads as `.other` ("A reviewer"), so a
/// newer file still loads.
public struct CourseCredit: Codable, Hashable, Sendable {
    public var name: String?
    public var role: CreditRole

    public init(name: String?, role: CreditRole) {
        self.name = name
        self.role = role
    }
}

public enum CreditRole: String, Codable, Hashable, Sendable {
    case teacher, native, owner, other

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        self = CreditRole(rawValue: raw) ?? .other
    }
}

/// The course a copy was made from.
public struct CopiedFrom: Codable, Hashable, Sendable {
    public var title: String
    public var author: CourseCredit

    public init(title: String, author: CourseCredit) {
        self.title = title
        self.author = author
    }
}

public struct CatalogueLesson: Codable, Hashable, Sendable, Identifiable {
    public var id: String
    public var title: String
    public var goal: String
    public var note: String?
    public var textbookLesson: Int?
    public var items: [ItemRef]

    public init(id: String, title: String, goal: String, note: String? = nil, textbookLesson: Int? = nil, items: [ItemRef]) {
        self.id = id
        self.title = title
        self.goal = goal
        self.note = note
        self.textbookLesson = textbookLesson
        self.items = items
    }

    private enum CodingKeys: String, CodingKey {
        case id, title, goal, note, items
        case textbookLesson = "textbook_lesson"
    }

    /// Items of a kind this build doesn't know are skipped; the lesson keeps the rest (and is kept
    /// even when none are left: it shows "No items").
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        title = try c.decode(String.self, forKey: .title)
        goal = try c.decode(String.self, forKey: .goal)
        note = try c.decodeIfPresent(String.self, forKey: .note)
        textbookLesson = try c.decodeIfPresent(Int.self, forKey: .textbookLesson)
        items = try c.decode([LossyItem].self, forKey: .items).compactMap(\.item)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(title, forKey: .title)
        try c.encode(goal, forKey: .goal)
        try c.encode(note, forKey: .note)
        try c.encode(textbookLesson, forKey: .textbookLesson)
        try c.encode(items, forKey: .items)
    }

    private struct LossyItem: Decodable {
        let item: ItemRef?
        init(from decoder: Decoder) throws { item = try? ItemRef(from: decoder) }
    }
}

public struct CatalogueCourse: Codable, Hashable, Sendable, Identifiable {
    public var id: String
    public var revision: Int
    /// The date this revision was approved, `yyyy-MM-dd`.
    public var since: String
    public var title: String
    public var summary: String
    public var levels: [JLPTLevel]
    public var author: CourseCredit
    public var copiedFrom: CopiedFrom?
    /// The textbook id this course follows (`{"book": "genki-1"}` in the file).
    public var follows: String?
    public var lessons: [CatalogueLesson]

    public init(
        id: String, revision: Int, since: String, title: String, summary: String, levels: [JLPTLevel],
        author: CourseCredit, copiedFrom: CopiedFrom? = nil, follows: String? = nil, lessons: [CatalogueLesson]
    ) {
        self.id = id
        self.revision = revision
        self.since = since
        self.title = title
        self.summary = summary
        self.levels = levels
        self.author = author
        self.copiedFrom = copiedFrom
        self.follows = follows
        self.lessons = lessons
    }

    /// How many items of `kind` the course's lessons hold.
    public func count(of kind: ItemKind) -> Int {
        lessons.reduce(0) { $0 + $1.items.filter { $0.kind == kind }.count }
    }

    private enum CodingKeys: String, CodingKey {
        case id, revision, since, title, summary, levels, author, follows, lessons
        case copiedFrom = "copied_from"
    }

    private struct Follows: Codable, Hashable {
        let book: String
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        revision = try c.decode(Int.self, forKey: .revision)
        since = try c.decode(String.self, forKey: .since)
        title = try c.decode(String.self, forKey: .title)
        summary = try c.decode(String.self, forKey: .summary)
        levels = try c.decode([JLPTLevel].self, forKey: .levels)
        author = try c.decode(CourseCredit.self, forKey: .author)
        copiedFrom = try c.decodeIfPresent(CopiedFrom.self, forKey: .copiedFrom)
        follows = try c.decodeIfPresent(Follows.self, forKey: .follows)?.book
        lessons = try c.decode([CatalogueLesson].self, forKey: .lessons)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(revision, forKey: .revision)
        try c.encode(since, forKey: .since)
        try c.encode(title, forKey: .title)
        try c.encode(summary, forKey: .summary)
        try c.encode(levels, forKey: .levels)
        try c.encode(author, forKey: .author)
        try c.encode(copiedFrom, forKey: .copiedFrom)
        try c.encode(follows.map(Follows.init(book:)), forKey: .follows)
        try c.encode(lessons, forKey: .lessons)
    }
}

/// `data/courses.json`: the approved courses and the ids of withdrawn ones.
public struct CoursesDataFile: Codable, Equatable, Sendable {
    public var version: String
    public var courses: [CatalogueCourse]
    public var withdrawn: [String]

    public init(version: String, courses: [CatalogueCourse], withdrawn: [String]) {
        self.version = version
        self.courses = courses
        self.withdrawn = withdrawn
    }
}
