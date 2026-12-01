import CryptoKit
import Foundation

/// A textbook lesson, such as Genki I lesson 12.
public struct LessonKey: Codable, Hashable, Sendable {
    public var book: String
    public var lesson: Int

    public init(book: String, lesson: Int) {
        self.book = book
        self.lesson = lesson
    }
}

/// A lesson of a course written by a reviewer (`courses.json`).
public struct CourseLessonKey: Codable, Hashable, Sendable {
    public var course: String
    public var lesson: String

    public init(course: String, lesson: String) {
        self.course = course
        self.lesson = lesson
    }
}

/// What a lesson of My course follows: a textbook lesson or a course lesson. Encoded as
/// `{"textbook": {...}}` or `{"course": {...}}`.
public enum LessonSource: Codable, Hashable, Sendable {
    case textbook(LessonKey)
    case course(CourseLessonKey)

    private enum CodingKeys: String, CodingKey { case textbook, course }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let key = try c.decodeIfPresent(LessonKey.self, forKey: .textbook) {
            self = .textbook(key)
        } else {
            self = .course(try c.decode(CourseLessonKey.self, forKey: .course))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .textbook(key): try c.encode(key, forKey: .textbook)
        case let .course(key): try c.encode(key, forKey: .course)
        }
    }
}

/// What a done mark is keyed by: the lesson's source (so it survives an update of that lesson), or
/// a custom lesson's own id.
public enum DoneKey: Codable, Hashable, Sendable {
    case source(LessonSource)
    case own(UUID)

    private enum CodingKeys: String, CodingKey { case source, own }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let source = try c.decodeIfPresent(LessonSource.self, forKey: .source) {
            self = .source(source)
        } else {
            self = .own(try c.decode(UUID.self, forKey: .own))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .source(source): try c.encode(source, forKey: .source)
        case let .own(id): try c.encode(id, forKey: .own)
        }
    }
}

/// One stored lesson of My course: a custom lesson (`source == nil`) or the learner's edits over a
/// textbook or course lesson. Linked lessons store only edits, so changes in the data still apply.
public struct CourseLessonEdit: Codable, Hashable, Sendable, Identifiable {
    public var id: UUID
    /// The learner's name for the lesson; nil follows the source's title. Custom lessons always set it.
    public var name: String?
    public var source: LessonSource?
    /// Items added on top of the source lesson (or, for a custom lesson, all of its items).
    public var added: [ItemRef]
    /// Source items the learner took out.
    public var removed: [ItemRef]
    /// Items that come first, in this order; the rest keep their order.
    public var order: [ItemRef]

    public init(id: UUID = UUID(), name: String? = nil, source: LessonSource? = nil,
                added: [ItemRef] = [], removed: [ItemRef] = [], order: [ItemRef] = []) {
        self.id = id
        self.name = name
        self.source = source
        self.added = added
        self.removed = removed
        self.order = order
    }

    /// The done-mark key for this lesson.
    var doneKey: DoneKey { source.map(DoneKey.source) ?? .own(id) }
}

/// A lesson of My course resolved against the current data.
public struct CourseLesson: Equatable, Sendable, Identifiable {
    public var id: UUID
    public var name: String
    public var source: LessonSource?
    /// What the lesson holds, in order, present in the data.
    public var items: [ItemRef]
    /// True when any included grammar point is there because of an unreviewed textbook mapping.
    public var unreviewed: Bool
    /// The course author's goal and note (course lessons whose course is offered).
    public var goal: String?
    public var note: String?
    public var isDone: Bool

    public init(id: UUID, name: String, source: LessonSource?, items: [ItemRef], unreviewed: Bool,
                goal: String? = nil, note: String? = nil, isDone: Bool = false) {
        self.id = id
        self.name = name
        self.source = source
        self.items = items
        self.unreviewed = unreviewed
        self.goal = goal
        self.note = note
        self.isDone = isDone
    }

    /// The lesson's grammar points, in order (what the Grammar tab's My course mode shows).
    public var grammarIDs: [String] { items.filter { $0.kind == .grammar }.map(\.id) }

    /// The textbook lesson this lesson follows, if any.
    public var textbookLesson: LessonKey? {
        if case let .textbook(key) = source { key } else { nil }
    }
}

/// The learner's on-device course: edits over the lessons of the chosen textbooks and started courses,
/// plus custom lessons. Source lessons with no edit (for example ones that arrived with a data update)
/// appear after the stored lessons, unless the learner deleted them.
///
/// Stored as JSON (`format` 2). A value without `format` is the first format (grammar ids as strings,
/// `base`, `removedBaseLessons`) and is read as-is; only format 2 is written.
public struct MyCourse: Codable, Equatable, Sendable {
    public static let currentFormat = 2

    public var format: Int
    public var baseBookIDs: [String]
    /// Started courses, in start order.
    public var courseIDs: [String]
    public var lessons: [CourseLessonEdit]
    public var removedSources: [LessonSource]
    public var done: Set<DoneKey>
    /// The last-seen copy of each started course, kept for updates and withdrawals.
    public var seen: [String: CatalogueCourse]

    public init(baseBookIDs: [String] = [], courseIDs: [String] = [], lessons: [CourseLessonEdit] = [],
                removedSources: [LessonSource] = [], done: Set<DoneKey> = [], seen: [String: CatalogueCourse] = [:]) {
        self.format = Self.currentFormat
        self.baseBookIDs = baseBookIDs
        self.courseIDs = courseIDs
        self.lessons = lessons
        self.removedSources = removedSources
        self.done = done
        self.seen = seen
    }

    /// One edit per mapped lesson of `bookIDs`, by book then lesson number. Empty `bookIDs` gives an empty course.
    public static func starting(from bookIDs: [String], in context: CourseContext) -> MyCourse {
        var course = MyCourse(baseBookIDs: bookIDs)
        course.lessons = course.pendingLessons(in: context)
        return course
    }

    /// One edit per lesson of `course`, following it.
    public static func starting(course: CatalogueCourse) -> MyCourse {
        var mine = MyCourse()
        mine.appendCourse(course)
        return mine
    }

    public func resolved(in context: CourseContext) -> [CourseLesson] {
        (lessons + pendingLessons(in: context)).map { resolve($0, in: context) }
    }

    /// The first resolved lesson containing `grammarID`.
    public func lessonTag(for grammarID: String, in context: CourseContext) -> CourseLesson? {
        resolved(in: context).first { $0.grammarIDs.contains(grammarID) }
    }

    // MARK: - Adding sources

    /// "Add after your lessons": the course's lessons come after every current lesson.
    public mutating func addCourse(_ course: CatalogueCourse, in context: CourseContext) {
        guard !courseIDs.contains(course.id) else { return }
        lessons.append(contentsOf: pendingLessons(in: context))
        appendCourse(course)
    }

    /// A textbook's mapped lessons appear after the current lessons.
    public mutating func addBook(_ id: String, in context: CourseContext) {
        guard !baseBookIDs.contains(id) else { return }
        lessons.append(contentsOf: pendingLessons(in: context))
        baseBookIDs.append(id)
    }

    private mutating func appendCourse(_ course: CatalogueCourse) {
        courseIDs.append(course.id)
        seen[course.id] = course
        let existing = Set(lessons.compactMap(\.source))
        for lesson in course.lessons {
            let source = LessonSource.course(CourseLessonKey(course: course.id, lesson: lesson.id))
            if existing.contains(source) { continue }
            lessons.append(CourseLessonEdit(id: Self.lessonID(for: source), source: source))
        }
    }

    // MARK: - Done marks and progress

    public mutating func setDone(_ isDone: Bool, lesson id: UUID, in context: CourseContext) {
        guard let edit = (lessons + pendingLessons(in: context)).first(where: { $0.id == id }) else { return }
        if isDone { done.insert(edit.doneKey) } else { done.remove(edit.doneKey) }
    }

    /// Done and total lessons among those `matching`.
    public func progress(in context: CourseContext, matching include: (CourseLesson) -> Bool = { _ in true })
        -> (done: Int, total: Int) {
        let shown = resolved(in: context).filter(include)
        return (shown.filter(\.isDone).count, shown.count)
    }

    /// The first lesson not marked done.
    public func nextLesson(in context: CourseContext) -> CourseLesson? {
        resolved(in: context).first { !$0.isDone }
    }

    // MARK: - Editing

    public mutating func addLesson(named name: String) -> UUID {
        let edit = CourseLessonEdit(name: name)
        lessons.append(edit)
        return edit.id
    }

    public mutating func rename(_ id: UUID, to name: String?, in context: CourseContext) {
        guard let i = materialise(id, in: context) else { return }
        // A custom lesson always has a name.
        if name == nil && lessons[i].source == nil { return }
        lessons[i].name = name
    }

    /// Deleting a linked lesson records its source so it does not come back. A source lesson that has
    /// no edit yet only has its source recorded.
    public mutating func deleteLesson(_ id: UUID, in context: CourseContext) {
        if let i = lessons.firstIndex(where: { $0.id == id }) {
            let edit = lessons.remove(at: i)
            done.remove(edit.doneKey)
            if let source = edit.source { recordRemoved(source) }
        } else if let pending = pendingLessons(in: context).first(where: { $0.id == id }), let source = pending.source {
            done.remove(pending.doneKey)
            recordRemoved(source)
        }
    }

    /// Re-adding a removed source item restores it; any other item is appended to `added`.
    public mutating func add(_ item: ItemRef, to lesson: UUID, in context: CourseContext) {
        guard let i = materialise(lesson, in: context) else { return }
        let inSource = lessons[i].source.map { sourceItems(for: $0, in: context).items.contains(item) } ?? false
        lessons[i].removed.removeAll { $0 == item }
        if inSource { return }
        if !lessons[i].added.contains(item) { lessons[i].added.append(item) }
    }

    /// An added item is deleted from `added`; a source item is recorded in `removed`.
    public mutating func remove(_ item: ItemRef, from lesson: UUID, in context: CourseContext) {
        guard let i = materialise(lesson, in: context) else { return }
        lessons[i].added.removeAll { $0 == item }
        lessons[i].order.removeAll { $0 == item }
        if let source = lessons[i].source, sourceItems(for: source, in: context).items.contains(item),
           !lessons[i].removed.contains(item) {
            lessons[i].removed.append(item)
        }
    }

    public mutating func setOrder(_ items: [ItemRef], in lesson: UUID, in context: CourseContext) {
        guard let i = materialise(lesson, in: context) else { return }
        lessons[i].order = items
    }

    // MARK: - Resolution

    /// Source lessons with no edit and not deleted: textbook lessons of `baseBookIDs` with mapped points
    /// (by book in textbook order, then lesson number), then lessons of the started courses (in start
    /// order, then course order), each with an id derived from its source.
    func pendingLessons(in context: CourseContext) -> [CourseLessonEdit] {
        let edited = Set(lessons.compactMap(\.source))
        let deleted = Set(removedSources)
        let books = Set(baseBookIDs)
        var keys: Set<LessonKey> = []
        for point in context.points {
            for ref in point.taughtIn where books.contains(ref.book) {
                keys.insert(LessonKey(book: ref.book, lesson: ref.lesson))
            }
        }
        let bookRank = { (book: String) -> Int in
            if let i = context.textbooks.firstIndex(where: { $0.id == book }) { return i }
            return context.textbooks.count + (baseBookIDs.firstIndex(of: book) ?? 0)
        }
        let textbook = keys
            .sorted { (bookRank($0.book), $0.lesson) < (bookRank($1.book), $1.lesson) }
            .map(LessonSource.textbook)
        let course = courseIDs.flatMap { id in
            (offered(id, in: context) ?? seen[id])?.lessons
                .map { LessonSource.course(CourseLessonKey(course: id, lesson: $0.id)) } ?? []
        }
        return (textbook + course)
            .filter { !edited.contains($0) && !deleted.contains($0) }
            .map { CourseLessonEdit(id: Self.lessonID(for: $0), source: $0) }
    }

    private func offered(_ courseID: String, in context: CourseContext) -> CatalogueCourse? {
        context.catalogue.first { $0.id == courseID }
    }

    /// The source lesson's items (grammar ids marked unreviewed where a textbook mapping is), its title,
    /// and the author's goal and note when the course is offered.
    private func sourceItems(for source: LessonSource, in context: CourseContext)
        -> (items: [ItemRef], unreviewed: Set<String>, title: String, goal: String?, note: String?) {
        switch source {
        case let .textbook(key):
            var items: [ItemRef] = []
            var unreviewed: Set<String> = []
            for point in context.points {
                let refs = point.taughtIn.filter { $0.book == key.book && $0.lesson == key.lesson }
                guard !refs.isEmpty else { continue }
                items.append(.grammar(point.id))
                if refs.contains(where: { !$0.reviewed }) { unreviewed.insert(point.id) }
            }
            let book = context.textbooks.first { $0.id == key.book }?.title ?? key.book
            return (items, unreviewed, "\(book) · Lesson \(key.lesson)", nil, nil)
        case let .course(key):
            let live = offered(key.course, in: context)
            let lesson = (live ?? seen[key.course])?.lessons.first { $0.id == key.lesson }
            return (lesson?.items ?? [], [], lesson?.title ?? "",
                    live == nil ? nil : lesson?.goal, live == nil ? nil : lesson?.note)
        }
    }

    private func resolve(_ edit: CourseLessonEdit, in context: CourseContext) -> CourseLesson {
        var items: [ItemRef] = []
        var unreviewed: Set<String> = []
        var title = ""
        var goal: String?
        var note: String?
        if let source = edit.source {
            let base = sourceItems(for: source, in: context)
            let removed = Set(edit.removed)
            items = base.items.filter { !removed.contains($0) }
            unreviewed = base.unreviewed
            title = base.title
            goal = base.goal
            note = base.note
        }
        for item in edit.added where !items.contains(item) { items.append(item) }

        let ordered = edit.order.filter(items.contains).reduce(into: [ItemRef]()) { if !$0.contains($1) { $0.append($1) } }
        items = ordered + items.filter { !ordered.contains($0) }
        items = items.filter(context.known.contains)

        return CourseLesson(
            id: edit.id, name: edit.name ?? title, source: edit.source, items: items,
            unreviewed: items.contains { $0.kind == .grammar && unreviewed.contains($0.id) },
            goal: goal, note: note, isDone: done.contains(edit.doneKey)
        )
    }

    /// The index of the edit for `id`. A source lesson with no edit yet is materialised in place: it,
    /// and any pending lessons resolved ahead of it, are appended to `lessons` so the order holds.
    private mutating func materialise(_ id: UUID, in context: CourseContext) -> Int? {
        if let i = lessons.firstIndex(where: { $0.id == id }) { return i }
        let pending = pendingLessons(in: context)
        guard let p = pending.firstIndex(where: { $0.id == id }) else { return nil }
        lessons.append(contentsOf: pending[...p])
        return lessons.count - 1
    }

    private mutating func recordRemoved(_ source: LessonSource) {
        if !removedSources.contains(source) { removedSources.append(source) }
    }

    /// A stable id for a source lesson: the first 16 bytes of SHA-256 of "book:lesson" (textbook, as in
    /// the first format) or "course:<course>:<lesson>", marked as a v5-style UUID.
    static func lessonID(for source: LessonSource) -> UUID {
        switch source {
        case let .textbook(key): return lessonID(seed: "\(key.book):\(key.lesson)")
        case let .course(key): return lessonID(seed: "course:\(key.course):\(key.lesson)")
        }
    }

    private static func lessonID(seed: String) -> UUID {
        var bytes = Array(SHA256.hash(data: Data(seed.utf8)).prefix(16))
        bytes[6] = (bytes[6] & 0x0F) | 0x50
        bytes[8] = (bytes[8] & 0x3F) | 0x80
        return UUID(uuid: (bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                           bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]))
    }

    // MARK: - Coding

    private enum CodingKeys: String, CodingKey {
        case format, baseBookIDs, courseIDs, lessons, removedSources, done, seen
        case removedBaseLessons
    }

    /// The first format's lesson: grammar ids as strings and a textbook `base`.
    private struct V1Lesson: Decodable {
        var id: UUID
        var name: String
        var base: LessonKey?
        var added: [String]
        var removed: [String]
        var order: [String]
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        format = Self.currentFormat
        baseBookIDs = try c.decode([String].self, forKey: .baseBookIDs)
        if try c.decodeIfPresent(Int.self, forKey: .format) == nil {
            courseIDs = []
            lessons = try c.decode([V1Lesson].self, forKey: .lessons).map { v1 in
                CourseLessonEdit(
                    id: v1.id, name: v1.name, source: v1.base.map(LessonSource.textbook),
                    added: v1.added.map(ItemRef.grammar), removed: v1.removed.map(ItemRef.grammar),
                    order: v1.order.map(ItemRef.grammar)
                )
            }
            removedSources = (try c.decodeIfPresent([LessonKey].self, forKey: .removedBaseLessons) ?? [])
                .map(LessonSource.textbook)
            done = []
            seen = [:]
        } else {
            courseIDs = try c.decodeIfPresent([String].self, forKey: .courseIDs) ?? []
            lessons = try c.decode([CourseLessonEdit].self, forKey: .lessons)
            removedSources = try c.decodeIfPresent([LessonSource].self, forKey: .removedSources) ?? []
            done = try c.decodeIfPresent(Set<DoneKey>.self, forKey: .done) ?? []
            seen = try c.decodeIfPresent([String: CatalogueCourse].self, forKey: .seen) ?? [:]
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(Self.currentFormat, forKey: .format)
        try c.encode(baseBookIDs, forKey: .baseBookIDs)
        try c.encode(courseIDs, forKey: .courseIDs)
        try c.encode(lessons, forKey: .lessons)
        try c.encode(removedSources, forKey: .removedSources)
        try c.encode(done.sorted { "\($0)" < "\($1)" }, forKey: .done)
        try c.encode(seen, forKey: .seen)
    }
}
