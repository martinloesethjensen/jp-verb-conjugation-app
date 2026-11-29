import XCTest
@testable import VerbKit

final class CourseCatalogueTests: XCTestCase {
    private func decode(_ json: String) throws -> CoursesDataFile {
        try JSONDecoder().decode(CoursesDataFile.self, from: Data(json.utf8))
    }

    private let draft = """
    {
      "version": "1.0.0",
      "description": "Courses written by teachers and native speakers, approved on the review site.",
      "courses": [
        {
          "id": "c7k2mq", "revision": 3, "since": "2026-11-10",
          "title": "Everyday verbs in 10 lessons",
          "summary": "The N5 verbs you need for a normal day, one routine at a time.",
          "levels": ["N5"],
          "author": { "name": "Kenji", "role": "teacher" },
          "copied_from": { "title": "Old course", "author": { "role": "native" } },
          "follows": { "book": "genki-1" },
          "lessons": [
            {
              "id": "l4x9ta", "title": "Morning routine", "goal": "Say what you do each morning.",
              "note": "Learn the ます forms first; the plain forms come in lesson 6.",
              "textbook_lesson": 3,
              "items": [
                { "kind": "verb", "id": "おきる" },
                { "kind": "word", "id": "adverb:まいあさ" },
                { "kind": "grammar", "id": "masu" },
                { "kind": "counter", "id": "ji" },
                { "kind": "example", "in": "verbs", "id": "8iij9b" }
              ]
            }
          ]
        }
      ],
      "withdrawn": ["p0lite"]
    }
    """

    func testDecodesDraftExample() throws {
        let file = try decode(draft)
        XCTAssertEqual(file.version, "1.0.0")
        XCTAssertEqual(file.withdrawn, ["p0lite"])
        let course = try XCTUnwrap(file.courses.first)
        XCTAssertEqual(course.id, "c7k2mq")
        XCTAssertEqual(course.revision, 3)
        XCTAssertEqual(course.levels, [.n5])
        XCTAssertEqual(course.author, CourseCredit(name: "Kenji", role: .teacher))
        XCTAssertEqual(course.copiedFrom, CopiedFrom(title: "Old course", author: CourseCredit(name: nil, role: .native)))
        XCTAssertEqual(course.follows, "genki-1")
        let lesson = try XCTUnwrap(course.lessons.first)
        XCTAssertEqual(lesson.textbookLesson, 3)
        XCTAssertEqual(lesson.items.count, 5)
        XCTAssertEqual(lesson.items.last, ItemRef(kind: .example, id: "8iij9b", source: .verbs))
        XCTAssertNil(lesson.items.first?.source)
    }

    func testEmptyFileDecodes() throws {
        let file = try decode(#"{"version":"1.0.0","description":"x","courses":[],"withdrawn":[]}"#)
        XCTAssertTrue(file.courses.isEmpty)
        XCTAssertTrue(file.withdrawn.isEmpty)
    }

    func testNullFollowsAndCopiedFrom() throws {
        let json = draft
            .replacingOccurrences(of: #""copied_from": { "title": "Old course", "author": { "role": "native" } }"#, with: #""copied_from": null"#)
            .replacingOccurrences(of: #""follows": { "book": "genki-1" }"#, with: #""follows": null"#)
        let course = try XCTUnwrap(try decode(json).courses.first)
        XCTAssertNil(course.copiedFrom)
        XCTAssertNil(course.follows)
    }

    func testUnknownKindAndRoleDecode() throws {
        let json = draft
            .replacingOccurrences(of: #"{ "kind": "grammar", "id": "masu" }"#, with: #"{ "kind": "phrase", "id": "x" }"#)
            .replacingOccurrences(of: #""role": "teacher""#, with: #""role": "editor""#)
        let course = try XCTUnwrap(try decode(json).courses.first)
        XCTAssertEqual(course.author.role, .other)
        XCTAssertEqual(course.lessons.first?.items.map(\.kind), [.verb, .word, .counter, .example])
    }

    func testALessonWithOnlyUnknownItemsIsKept() throws {
        let json = #"""
        {"version":"1.0.0","description":"x","withdrawn":[],"courses":[{"id":"aaaaaa","revision":1,"since":"2026-11-10","title":"T","summary":"S","levels":[],
         "author":{"role":"owner"},"copied_from":null,"follows":null,
         "lessons":[{"id":"bbbbbb","title":"L","goal":"G","note":null,"textbook_lesson":null,"items":[{"kind":"phrase","id":"x"}]}]}]}
        """#
        let course = try XCTUnwrap(try decode(json).courses.first)
        XCTAssertEqual(course.lessons.count, 1)
        XCTAssertTrue(course.lessons[0].items.isEmpty)
        XCTAssertNil(course.lessons[0].note)
    }

    func testCountsItemsByKind() throws {
        let course = try XCTUnwrap(try decode(draft).courses.first)
        XCTAssertEqual(course.count(of: .verb), 1)
        XCTAssertEqual(course.count(of: .example), 1)
        XCTAssertEqual(ItemKind.allCases.map { course.count(of: $0) }.reduce(0, +), 5)
    }

    func testEncodesRoundTrip() throws {
        let file = try decode(draft)
        let data = try JSONEncoder().encode(file)
        XCTAssertEqual(try JSONDecoder().decode(CoursesDataFile.self, from: data), file)
        let text = String(decoding: data, as: UTF8.self)
        XCTAssertEqual(text.components(separatedBy: "\"in\"").count - 1, 1, "only the example writes `in`")
        XCTAssertTrue(text.contains("\"copied_from\""))
        XCTAssertTrue(text.contains("\"book\""))
    }
}
