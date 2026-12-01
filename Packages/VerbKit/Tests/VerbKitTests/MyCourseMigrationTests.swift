import XCTest
@testable import VerbKit

/// Today's (first-format) My course loads unchanged after the update (Review Focus 5).
final class MyCourseMigrationTests: XCTestCase {
    private let textbooks = [Textbook(id: "genki-1", title: "Genki I", lessons: 12)]

    private func point(_ id: String, _ lessons: [Int]) -> GrammarPoint {
        GrammarPoint(id: id, title: id, summary: "", usages: [], attachment: [], conjugations: [], pitfalls: [], related: [],
                     taughtIn: lessons.map { LessonRef(book: "genki-1", lesson: $0, reviewed: false) })
    }

    /// L3: masu. L7: teiru. L12: node, hou. kara unmapped.
    private var points: [GrammarPoint] {
        [point("masu", [3]), point("teiru", [7]), point("node", [12]), point("hou", [12]), point("kara", [])]
    }

    private var ctx: CourseContext { CourseContext(points: points, textbooks: textbooks, known: KnownItems(grammar: points)) }

    /// Two Genki lessons (L7 renamed; L12 with added, removed and order), a custom lesson, and L3 deleted.
    private let v1 = #"""
    {"baseBookIDs":["genki-1"],
     "lessons":[
      {"id":"11111111-1111-4111-8111-111111111111","name":"Te-iru","base":{"book":"genki-1","lesson":7},"added":[],"removed":[],"order":[]},
      {"id":"22222222-2222-4222-8222-222222222222","name":"Genki I · Lesson 12","base":{"book":"genki-1","lesson":12},
       "added":["kara"],"removed":["node"],"order":["kara","hou"]},
      {"id":"33333333-3333-4333-8333-333333333333","name":"Mine","added":["teiru","masu"],"removed":[],"order":["masu"]}],
     "removedBaseLessons":[{"book":"genki-1","lesson":3}]}
    """#

    private func decoded() throws -> MyCourse {
        try JSONDecoder().decode(MyCourse.self, from: Data(v1.utf8))
    }

    func testDecodesV1Fixture() throws {
        let course = try decoded()
        XCTAssertEqual(course.format, 2)
        XCTAssertEqual(course.baseBookIDs, ["genki-1"])
        XCTAssertEqual(course.courseIDs, [])
        XCTAssertEqual(course.done, [])
        XCTAssertEqual(course.lessons.map(\.name), ["Te-iru", "Genki I · Lesson 12", "Mine"])
        XCTAssertEqual(course.lessons.map(\.source), [
            .textbook(LessonKey(book: "genki-1", lesson: 7)), .textbook(LessonKey(book: "genki-1", lesson: 12)), nil,
        ])
        XCTAssertEqual(course.lessons[1].added, [.grammar("kara")])
        XCTAssertEqual(course.lessons[1].removed, [.grammar("node")])
        XCTAssertEqual(course.lessons[1].order, [.grammar("kara"), .grammar("hou")])
        XCTAssertEqual(course.lessons[2].added, [.grammar("teiru"), .grammar("masu")])
        XCTAssertEqual(course.removedSources, [.textbook(LessonKey(book: "genki-1", lesson: 3))])
    }

    /// The grammar per lesson the first-format code resolved for this course and data.
    func testV1ResolvesIdentically() throws {
        let resolved = try decoded().resolved(in: ctx)
        XCTAssertEqual(resolved.map(\.name), ["Te-iru", "Genki I · Lesson 12", "Mine"])
        XCTAssertEqual(resolved.map(\.grammarIDs), [["teiru"], ["kara", "hou"], ["masu", "teiru"]])
        XCTAssertEqual(resolved.map(\.unreviewed), [true, true, false])
    }

    func testWritesV2AndRereads() throws {
        let course = try decoded()
        let data = try JSONEncoder().encode(course)
        XCTAssertEqual(try JSONDecoder().decode(MyCourse.self, from: data), course)
        let object = try XCTUnwrap(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        XCTAssertEqual(object["format"] as? Int, 2)
        XCTAssertNil(object["removedBaseLessons"])
        XCTAssertFalse(String(decoding: data, as: UTF8.self).contains("\"base\""))
    }

    func testUnreadableStaysNil() {
        XCTAssertNil(try? JSONDecoder().decode(MyCourse.self, from: Data("garbage".utf8)))
    }
}
