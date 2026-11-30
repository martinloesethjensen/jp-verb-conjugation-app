import XCTest
@testable import VerbKit

/// Course lessons in My course, starting from a course, and done marks.
final class MyCourseCoursesTests: XCTestCase {
    private let textbooks = [Textbook(id: "genki-1", title: "Genki I", lessons: 12)]

    private func point(_ id: String, _ lessons: [Int] = []) -> GrammarPoint {
        GrammarPoint(id: id, title: id, summary: "", usages: [], attachment: [], conjugations: [], pitfalls: [], related: [],
                     taughtIn: lessons.map { LessonRef(book: "genki-1", lesson: $0, reviewed: true) })
    }

    private var points: [GrammarPoint] { [point("masu", [3]), point("teiru", [7]), point("node"), point("hou"), point("kara")] }

    private func verb(_ dict: String) -> Verb {
        Verb(type: .ru, label: "", dict: dict, kanji: nil, meaning: "m", description: "",
             forms: VerbForms(masuPos: "", masuNeg: "", masuPast: "", masuPastNeg: "", te: "", shortPos: "",
                              shortNeg: "", shortPast: "", shortPastNeg: ""), examples: [])
    }

    private func course(revision: Int = 1, lessons: [CatalogueLesson]) -> CatalogueCourse {
        CatalogueCourse(id: "c7k2mq", revision: revision, since: "2026-11-10", title: "Everyday", summary: "S", levels: [.n5],
                        author: CourseCredit(name: "Kenji", role: .teacher), lessons: lessons)
    }

    private var lessonA: CatalogueLesson {
        CatalogueLesson(id: "aaaaaa", title: "Morning", goal: "Say what you do.", note: "Masu first.",
                        items: [.grammar("node"), ItemRef(kind: .verb, id: "おきる")])
    }

    private var lessonB: CatalogueLesson {
        CatalogueLesson(id: "bbbbbb", title: "Evening", goal: "Tell your evening.", items: [.grammar("hou")])
    }

    private func ctx(_ catalogue: [CatalogueCourse]) -> CourseContext {
        CourseContext(points: points, textbooks: textbooks, catalogue: catalogue,
                      known: KnownItems(verbs: [verb("おきる"), verb("ねる")], grammar: points))
    }

    // MARK: Course lessons

    func testStartingCourseMaterialisesLessons() {
        let catalogue = course(lessons: [lessonA, lessonB])
        let mine = MyCourse.starting(course: catalogue)
        XCTAssertEqual(mine.courseIDs, ["c7k2mq"])
        XCTAssertEqual(mine.seen["c7k2mq"], catalogue)
        XCTAssertEqual(mine.lessons.map(\.source), [
            .course(CourseLessonKey(course: "c7k2mq", lesson: "aaaaaa")), .course(CourseLessonKey(course: "c7k2mq", lesson: "bbbbbb")),
        ])
        let resolved = mine.resolved(in: ctx([catalogue]))
        XCTAssertEqual(resolved.map(\.name), ["Morning", "Evening"])
        XCTAssertEqual(resolved[0].items, [.grammar("node"), ItemRef(kind: .verb, id: "おきる")])
        XCTAssertEqual(resolved[0].goal, "Say what you do.")
        XCTAssertEqual(resolved[0].note, "Masu first.")
        XCTAssertEqual(resolved[0].grammarIDs, ["node"])
    }

    func testCourseLessonFollowsCourse() {
        let mine = MyCourse.starting(course: course(lessons: [lessonA]))
        var updated = lessonA
        updated.items.append(ItemRef(kind: .verb, id: "ねる"))
        let lesson = mine.resolved(in: ctx([course(revision: 2, lessons: [updated])]))[0]
        XCTAssertEqual(lesson.items.last, ItemRef(kind: .verb, id: "ねる"))
    }

    func testLearnerEditsSurviveUpdate() throws {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let context = ctx([course(lessons: [lessonA])])
        let id = mine.resolved(in: context)[0].id
        mine.remove(.grammar("node"), from: id, in: context)
        mine.add(.grammar("kara"), to: id, in: context)
        mine.setOrder([.grammar("kara")], in: id, in: context)
        var updated = lessonA
        updated.items.insert(.grammar("hou"), at: 0)
        let lesson = mine.resolved(in: ctx([course(revision: 2, lessons: [updated])]))[0]
        XCTAssertEqual(lesson.items, [.grammar("kara"), .grammar("hou"), ItemRef(kind: .verb, id: "おきる")])
    }

    func testAuthorRemovedItemStaysIfLearnerAdded() {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let context = ctx([course(lessons: [lessonA])])
        let id = mine.resolved(in: context)[0].id
        mine.add(.grammar("kara"), to: id, in: context)
        var updated = lessonA
        updated.items = [ItemRef(kind: .verb, id: "おきる")]
        let lesson = mine.resolved(in: ctx([course(revision: 2, lessons: [updated])]))[0]
        XCTAssertEqual(lesson.items, [ItemRef(kind: .verb, id: "おきる"), .grammar("kara")])
    }

    func testDeletedCourseLessonStaysDeleted() {
        let catalogue = course(lessons: [lessonA, lessonB])
        var mine = MyCourse.starting(course: catalogue)
        let context = ctx([catalogue])
        mine.deleteLesson(mine.resolved(in: context)[0].id, in: context)
        XCTAssertEqual(mine.resolved(in: context).map(\.name), ["Evening"])
        XCTAssertEqual(mine.removedSources, [.course(CourseLessonKey(course: "c7k2mq", lesson: "aaaaaa"))])
        XCTAssertEqual(mine.resolved(in: ctx([course(revision: 2, lessons: [lessonA, lessonB])])).map(\.name), ["Evening"])
    }

    func testMissingItemsAreSkipped() {
        var lesson = lessonA
        lesson.items.append(ItemRef(kind: .verb, id: "gone"))
        lesson.items.append(ItemRef(kind: .example, id: "nope00", source: .verbs))
        let catalogue = course(lessons: [lesson])
        let mine = MyCourse.starting(course: catalogue)
        XCTAssertEqual(mine.resolved(in: ctx([catalogue]))[0].items.count, 2)
    }

    func testRenameOverridesThenFollowsNil() {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let context = ctx([course(lessons: [lessonA])])
        let id = mine.resolved(in: context)[0].id
        mine.rename(id, to: "Mornings", in: context)
        XCTAssertEqual(mine.resolved(in: context)[0].name, "Mornings")
        mine.rename(id, to: nil, in: context)
        var retitled = lessonA
        retitled.title = "Waking up"
        XCTAssertEqual(mine.resolved(in: ctx([course(revision: 2, lessons: [retitled])]))[0].name, "Waking up")
    }

    func testPendingCourseLessonsAfterStored() {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let custom = mine.addLesson(named: "Mine")
        let grown = course(revision: 2, lessons: [lessonA, lessonB])
        let resolved = mine.resolved(in: ctx([grown]))
        XCTAssertEqual(resolved.map(\.name), ["Morning", "Mine", "Evening"])
        XCTAssertEqual(resolved[1].id, custom)
    }

    func testAWithdrawnCourseKeepsItsLessonsFromTheSeenCopyWithoutGoals() {
        let catalogue = course(lessons: [lessonA])
        let mine = MyCourse.starting(course: catalogue)
        let lesson = mine.resolved(in: ctx([]))[0]
        XCTAssertEqual(lesson.name, "Morning")
        XCTAssertEqual(lesson.items.count, 2)
        XCTAssertNil(lesson.goal)
        XCTAssertNil(lesson.note)
    }

    // MARK: Adding and done marks

    func testAddCourseKeepsExisting() {
        var mine = MyCourse.starting(from: ["genki-1"], in: ctx([]))
        let genki = mine.resolved(in: ctx([])).map(\.name)
        XCTAssertEqual(genki, ["Genki I · Lesson 3", "Genki I · Lesson 7"])
        let catalogue = course(lessons: [lessonA, lessonB])
        mine.addCourse(catalogue, in: ctx([catalogue]))
        XCTAssertEqual(mine.resolved(in: ctx([catalogue])).map(\.name), genki + ["Morning", "Evening"])
    }

    func testAddingABookPutsItsLessonsAfter() {
        let catalogue = course(lessons: [lessonA])
        var mine = MyCourse.starting(course: catalogue)
        mine.addBook("genki-1", in: ctx([catalogue]))
        XCTAssertEqual(mine.resolved(in: ctx([catalogue])).map(\.name), ["Morning", "Genki I · Lesson 3", "Genki I · Lesson 7"])
    }

    /// A Genki lesson that arrived with a data update (pending) stays ahead of a course added after.
    func testAddCourseKeepsAPendingTextbookLessonAhead() {
        var mine = MyCourse.starting(from: ["genki-1"], in: ctx([]))
        var grown = points
        grown.append(point("ageru", [5]))
        let catalogue = course(lessons: [lessonA])
        let context = CourseContext(points: grown, textbooks: textbooks, catalogue: [catalogue],
                                    known: KnownItems(verbs: [verb("おきる")], grammar: grown))
        mine.addCourse(catalogue, in: context)
        XCTAssertEqual(mine.resolved(in: context).map(\.name),
                       ["Genki I · Lesson 3", "Genki I · Lesson 7", "Genki I · Lesson 5", "Morning"])
    }

    /// A course lesson that arrived after start (pending) stays ahead of a book added after.
    func testAddBookKeepsAPendingCourseLessonAhead() {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let grown = course(revision: 2, lessons: [lessonA, lessonB])
        mine.addBook("genki-1", in: ctx([grown]))
        XCTAssertEqual(mine.resolved(in: ctx([grown])).map(\.name),
                       ["Morning", "Evening", "Genki I · Lesson 3", "Genki I · Lesson 7"])
    }

    func testDoneOnAPendingLesson() throws {
        let mine0 = MyCourse.starting(course: course(lessons: [lessonA]))
        var mine = mine0
        let grown = course(revision: 2, lessons: [lessonA, lessonB])
        let evening = try XCTUnwrap(mine.resolved(in: ctx([grown])).last)
        mine.setDone(true, lesson: evening.id, in: ctx([grown]))
        XCTAssertEqual(mine.done, [.source(.course(CourseLessonKey(course: "c7k2mq", lesson: "bbbbbb")))])
        XCTAssertTrue(mine.resolved(in: ctx([grown])).last?.isDone ?? false)
    }

    func testDeletingALessonClearsItsDoneMark() {
        var mine = MyCourse.starting(course: course(lessons: [lessonA]))
        let custom = mine.addLesson(named: "Mine")
        let context = ctx([course(lessons: [lessonA])])
        mine.setDone(true, lesson: custom, in: context)
        mine.setDone(true, lesson: mine.lessons[0].id, in: context)
        mine.deleteLesson(custom, in: context)
        mine.deleteLesson(mine.lessons[0].id, in: context)
        XCTAssertEqual(mine.done, [])
    }

    func testDoneKeyedBySource() throws {
        var mine = MyCourse.starting(from: ["genki-1"], in: ctx([]))
        let custom = mine.addLesson(named: "Mine")
        let l3 = try XCTUnwrap(mine.resolved(in: ctx([])).first)
        mine.setDone(true, lesson: l3.id, in: ctx([]))
        mine.setDone(true, lesson: custom, in: ctx([]))
        XCTAssertEqual(mine.done, [.source(.textbook(LessonKey(book: "genki-1", lesson: 3))), .own(custom)])
        mine.setDone(false, lesson: custom, in: ctx([]))
        XCTAssertEqual(mine.done, [.source(.textbook(LessonKey(book: "genki-1", lesson: 3)))])
    }

    func testDoneSurvivesCourseUpdate() {
        let catalogue = course(lessons: [lessonA])
        var mine = MyCourse.starting(course: catalogue)
        mine.setDone(true, lesson: mine.resolved(in: ctx([catalogue]))[0].id, in: ctx([catalogue]))
        var updated = lessonA
        updated.items.append(.grammar("kara"))
        XCTAssertTrue(mine.resolved(in: ctx([course(revision: 2, lessons: [updated])]))[0].isDone)
    }

    func testProgressCountsAndNextLesson() {
        let catalogue = course(lessons: [lessonA, lessonB])
        var mine = MyCourse.starting(course: catalogue)
        _ = mine.addLesson(named: "Mine")
        let context = ctx([catalogue])
        XCTAssertEqual(mine.nextLesson(in: context)?.name, "Morning")
        mine.setDone(true, lesson: mine.resolved(in: context)[0].id, in: context)
        let all = mine.progress(in: context)
        XCTAssertEqual(all.done, 1)
        XCTAssertEqual(all.total, 3)
        let courseOnly = mine.progress(in: context) { if case .course = $0.source { true } else { false } }
        XCTAssertEqual(courseOnly.done, 1)
        XCTAssertEqual(courseOnly.total, 2)
        XCTAssertEqual(mine.nextLesson(in: context)?.name, "Evening")
    }

    func testRoundTripWithCoursesAndDone() throws {
        let catalogue = course(lessons: [lessonA])
        var mine = MyCourse.starting(course: catalogue)
        mine.setDone(true, lesson: mine.lessons[0].id, in: ctx([catalogue]))
        let data = try JSONEncoder().encode(mine)
        XCTAssertEqual(try JSONDecoder().decode(MyCourse.self, from: data), mine)
    }
}
