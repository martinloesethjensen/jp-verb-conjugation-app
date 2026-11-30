import XCTest
@testable import VerbKit

final class MyCourseTests: XCTestCase {
    private let textbooks = [
        Textbook(id: "genki-1", title: "Genki I", lessons: 12),
        Textbook(id: "genki-2", title: "Genki II", firstLesson: 13, lessons: 23),
    ]

    private func point(_ id: String, _ refs: [(String, Int)] = [], reviewed: Bool = false) -> GrammarPoint {
        GrammarPoint(id: id, title: id, summary: "", usages: [], attachment: [],
                     conjugations: [], pitfalls: [], related: [],
                     taughtIn: refs.map { LessonRef(book: $0.0, lesson: $0.1, reviewed: reviewed) })
    }

    /// L7: teiru. L12: node, hou. sugiru unmapped.
    private var points: [GrammarPoint] {
        [point("teiru", [("genki-1", 7)]),
         point("node", [("genki-1", 12)]),
         point("hou", [("genki-1", 12)]),
         point("sugiru")]
    }

    /// Only L12 is mapped.
    private var l12Only: [GrammarPoint] {
        [point("teiru"), point("node", [("genki-1", 12)]), point("hou", [("genki-1", 12)]), point("sugiru")]
    }

    private func ctx(_ pts: [GrammarPoint], catalogue: [CatalogueCourse] = [], known extra: [GrammarPoint] = []) -> CourseContext {
        CourseContext(points: pts, textbooks: textbooks, catalogue: catalogue, known: KnownItems(grammar: pts + extra))
    }

    private func names(_ course: MyCourse, _ pts: [GrammarPoint]) -> [String] {
        course.resolved(in: ctx(pts)).map(\.name)
    }

    private func lesson(_ course: MyCourse, _ name: String, _ pts: [GrammarPoint]) -> CourseLesson? {
        course.resolved(in: ctx(pts)).first { $0.name == name }
    }

    func testStartingFromABookMakesOneLessonPerMappedLessonInOrder() {
        let course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let resolved = course.resolved(in: ctx(points))
        XCTAssertEqual(resolved.map(\.name), ["Genki I · Lesson 7", "Genki I · Lesson 12"])
        XCTAssertTrue(resolved.allSatisfy(\.unreviewed))
        XCTAssertEqual(resolved.map(\.grammarIDs), [["teiru"], ["node", "hou"]])
        XCTAssertEqual(course.lessons.map(\.source), [.textbook(LessonKey(book: "genki-1", lesson: 7)), .textbook(LessonKey(book: "genki-1", lesson: 12))])
    }

    func testReviewedRefsAreNotUnreviewed() {
        let pts = [point("node", [("genki-1", 12)], reviewed: true)]
        let course = MyCourse.starting(from: ["genki-1"], in: ctx(pts))
        XCTAssertEqual(course.resolved(in: ctx(pts)).map(\.unreviewed), [false])
    }

    func testStartingEmptyHasNoLessons() {
        let course = MyCourse.starting(from: [], in: ctx(points))
        XCTAssertEqual(course.lessons, [])
        XCTAssertEqual(course.resolved(in: ctx(points)), [])
    }

    func testAddRenameDeleteCustomLesson() {
        var course = MyCourse.starting(from: [], in: ctx(points))
        let id = course.addLesson(named: "Week 1")
        course.add(.grammar("sugiru"), to: id, in: ctx(points))
        course.add(.grammar("node"), to: id, in: ctx(points))
        var resolved = course.resolved(in: ctx(points))
        XCTAssertEqual(resolved.map(\.name), ["Week 1"])
        XCTAssertEqual(resolved.first?.grammarIDs, ["sugiru", "node"])
        XCTAssertEqual(resolved.first?.unreviewed, false)
        XCTAssertNil(resolved.first?.source)

        course.rename(id, to: "Week one", in: ctx(points))
        course.remove(.grammar("sugiru"), from: id, in: ctx(points))
        resolved = course.resolved(in: ctx(points))
        XCTAssertEqual(resolved.map(\.name), ["Week one"])
        XCTAssertEqual(resolved.first?.grammarIDs, ["node"])

        course.deleteLesson(id, in: ctx(points))
        XCTAssertEqual(course.resolved(in: ctx(points)), [])
        XCTAssertEqual(course.removedSources, [])
    }

    func testRemovingABaseIdAndAddingAnother() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", points))
        XCTAssertEqual(l12.grammarIDs, ["node", "hou"])
        course.remove(.grammar("node"), from: l12.id, in: ctx(points))
        course.add(.grammar("teiru"), to: l12.id, in: ctx(points))
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", points)?.grammarIDs, ["hou", "teiru"])
        XCTAssertEqual(course.lessons.last?.removed, [.grammar("node")])
        XCTAssertEqual(course.lessons.last?.added, [.grammar("teiru")])

        // Removing an added id takes it out of `added`; re-adding a removed base id restores it.
        course.remove(.grammar("teiru"), from: l12.id, in: ctx(points))
        course.add(.grammar("node"), to: l12.id, in: ctx(points))
        XCTAssertEqual(course.lessons.last?.added, [])
        XCTAssertEqual(course.lessons.last?.removed, [])
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", points)?.grammarIDs, ["node", "hou"])
    }

    func testReAddingARemovedIdThatLeftTheBaseAddsItOnce() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", points))
        course.remove(.grammar("node"), from: l12.id, in: ctx(points))
        // A data update moves node out of L12.
        let moved = [point("teiru", [("genki-1", 7)]), point("node", [("genki-1", 7)]),
                     point("hou", [("genki-1", 12)]), point("sugiru")]
        course.add(.grammar("node"), to: l12.id, in: ctx(moved))
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", moved)?.grammarIDs, ["hou", "node"])
        XCTAssertEqual(course.lessons.last?.removed, [])
        XCTAssertEqual(course.lessons.last?.added, [.grammar("node")])
    }

    func testSetOrderReorders() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", points))
        course.add(.grammar("sugiru"), to: l12.id, in: ctx(points))
        course.setOrder([.grammar("sugiru"), .grammar("hou")], in: l12.id, in: ctx(points))
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", points)?.grammarIDs, ["sugiru", "hou", "node"])

        let custom = course.addLesson(named: "Mine")
        course.add(.grammar("node"), to: custom, in: ctx(points))
        course.add(.grammar("hou"), to: custom, in: ctx(points))
        course.setOrder([.grammar("hou"), .grammar("node")], in: custom, in: ctx(points))
        XCTAssertEqual(lesson(course, "Mine", points)?.grammarIDs, ["hou", "node"])
    }

    func testIdsMissingFromTheDataAreDropped() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", points))
        course.add(.grammar("hou"), to: course.addLesson(named: "Mine"), in: ctx(points))
        course.setOrder([.grammar("hou"), .grammar("node")], in: l12.id, in: ctx(points))
        let withoutHou = points.filter { $0.id != "hou" }
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", withoutHou)?.grammarIDs, ["node"])
        XCTAssertEqual(lesson(course, "Mine", withoutHou)?.grammarIDs, [])
    }

    func testNewBaseLessonsAppearButDeletedOnesStayDeleted() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(l12Only))
        XCTAssertEqual(names(course, l12Only), ["Genki I · Lesson 12"])
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", l12Only))
        course.deleteLesson(l12.id, in: ctx(l12Only))
        XCTAssertEqual(course.removedSources, [.textbook(LessonKey(book: "genki-1", lesson: 12))])
        XCTAssertEqual(names(course, points), ["Genki I · Lesson 7"])
    }

    func testDeletingANewlyArrivedBaseLessonOnlyRecordsItsKey() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(l12Only))
        let l7 = try XCTUnwrap(lesson(course, "Genki I · Lesson 7", points))
        course.deleteLesson(l7.id, in: ctx(points))
        XCTAssertEqual(course.lessons.count, 1)
        XCTAssertEqual(course.removedSources, [.textbook(LessonKey(book: "genki-1", lesson: 7))])
        XCTAssertEqual(names(course, points), ["Genki I · Lesson 12"])
    }

    func testEditingANewlyArrivedBaseLessonMaterialisesItInPlace() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(l12Only))
        let resolved = course.resolved(in: ctx(points))
        XCTAssertEqual(resolved.map(\.name), ["Genki I · Lesson 12", "Genki I · Lesson 7"])
        let l7 = resolved[1]
        // The derived id is stable across resolves.
        XCTAssertEqual(course.resolved(in: ctx(points))[1].id, l7.id)

        course.rename(l7.id, to: "Te-iru", in: ctx(points))
        XCTAssertEqual(course.lessons.count, 2)
        let after = course.resolved(in: ctx(points))
        XCTAssertEqual(after.map(\.name), ["Genki I · Lesson 12", "Te-iru"])
        XCTAssertEqual(after[1].id, l7.id)
        XCTAssertEqual(after[1].textbookLesson, LessonKey(book: "genki-1", lesson: 7))
        XCTAssertEqual(after[1].grammarIDs, ["teiru"])
    }

    func testMaterialisingKeepsEarlierNewLessonsAheadOfIt() throws {
        let threeNew = [point("teiru", [("genki-1", 7)]), point("hou", [("genki-1", 9)]),
                        point("node", [("genki-1", 12)])]
        var course = MyCourse.starting(from: ["genki-1"], in: ctx([]))
        let l9 = try XCTUnwrap(lesson(course, "Genki I · Lesson 9", threeNew))
        course.add(.grammar("sugiru"), to: l9.id, in: ctx(threeNew))
        XCTAssertEqual(names(course, threeNew), ["Genki I · Lesson 7", "Genki I · Lesson 9", "Genki I · Lesson 12"])
        XCTAssertEqual(lesson(course, "Genki I · Lesson 9", threeNew + [point("sugiru")])?.grammarIDs, ["hou", "sugiru"])
    }

    func testEditsSurviveABaseMappingChange() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let l12 = try XCTUnwrap(lesson(course, "Genki I · Lesson 12", points))
        course.remove(.grammar("node"), from: l12.id, in: ctx(points))
        let updated = [point("teiru", [("genki-1", 7)]), point("node", [("genki-1", 12)]),
                       point("hou", [("genki-1", 12)]), point("sugiru", [("genki-1", 12)])]
        XCTAssertEqual(lesson(course, "Genki I · Lesson 12", updated)?.grammarIDs, ["hou", "sugiru"])
    }

    func testBaseLessonsComeInBookThenLessonOrder() {
        let pts = [point("a", [("genki-2", 13)]), point("b", [("genki-1", 12)]), point("c", [("genki-1", 3)])]
        let course = MyCourse.starting(from: ["genki-2", "genki-1"], in: ctx(pts))
        XCTAssertEqual(names(course, pts), ["Genki I · Lesson 3", "Genki I · Lesson 12", "Genki II · Lesson 13"])
    }

    func testLessonTagIsTheFirstLessonContainingThePoint() {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let custom = course.addLesson(named: "Mine")
        course.add(.grammar("hou"), to: custom, in: ctx(points))
        XCTAssertEqual(course.lessonTag(for: "hou", in: ctx(points))?.name, "Genki I · Lesson 12")
        XCTAssertEqual(course.lessonTag(for: "teiru", in: ctx(points))?.name, "Genki I · Lesson 7")
        XCTAssertNil(course.lessonTag(for: "sugiru", in: ctx(points)))
    }

    func testUnknownLessonIdsAreANoOp() {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let before = course
        let unknown = UUID()
        course.rename(unknown, to: "x", in: ctx(points))
        course.add(.grammar("sugiru"), to: unknown, in: ctx(points))
        course.remove(.grammar("node"), from: unknown, in: ctx(points))
        course.setOrder([.grammar("hou")], in: unknown, in: ctx(points))
        course.deleteLesson(unknown, in: ctx(points))
        XCTAssertEqual(course, before)
    }

    func testCourseRoundTripsThroughJSON() throws {
        var course = MyCourse.starting(from: ["genki-1"], in: ctx(points))
        let custom = course.addLesson(named: "Mine")
        course.add(.grammar("sugiru"), to: custom, in: ctx(points))
        course.deleteLesson(course.lessons[0].id, in: ctx(points))
        let data = try JSONEncoder().encode(course)
        XCTAssertEqual(try JSONDecoder().decode(MyCourse.self, from: data), course)
    }
}
