import XCTest
@testable import VerbKit

/// Known example items survive in every file they can live in (Review Focus 3, positive side).
final class KnownItemsTests: XCTestCase {
    private func json<T: Decodable>(_ type: T.Type, _ text: String) throws -> T {
        try JSONDecoder().decode(type, from: Data(text.utf8))
    }

    func testCounterExampleDecodesItsID() throws {
        let example = try json(CounterExample.self, #"{"id":"ypnj5w","jp":"りんごを三つください。","en":"Three apples, please."}"#)
        XCTAssertEqual(example.id, "ypnj5w")
        let data = try JSONEncoder().encode(example)
        XCTAssertEqual(try JSONDecoder().decode(CounterExample.self, from: data).id, "ypnj5w")
    }

    func testExamplesInEveryFileAreKnownUnderTheirOwnSource() throws {
        let verb = Verb(type: .ru, label: "", dict: "たべる", kanji: "食べる", meaning: "eat", description: "",
                        forms: VerbForms(masuPos: "", masuNeg: "", masuPast: "", masuPastNeg: "", te: "", shortPos: "",
                                         shortNeg: "", shortPast: "", shortPastNeg: ""),
                        examples: [VerbExample(id: "verbx1", form: .masuPos, jp: "食べます。", en: "I eat.")])
        let point = GrammarPoint(
            id: "masu", title: "masu", summary: "",
            usages: [GrammarUsage(heading: "h", explanation: "e", examples: [GrammarExample(id: "usage1", jp: "a", en: "a")])],
            attachment: [], conjugations: [],
            pitfalls: [GrammarPitfall(heading: "h", explanation: "e", examples: [GrammarExample(id: "pitfa1", jp: "b", en: "b")])],
            related: [],
            contrasts: [GrammarContrast(pattern: "p", explanation: "e", examples: [GrammarExample(id: "contr1", jp: "c", en: "c")])]
        )
        var counter = try json(Counter.self, #"""
        {"id":"tsu","counter":"つ","reading":"つ","meaning":"m","jlpt":"N5","sound":"irregular","symbol":"s",
         "readings":{"1":["ひとつ"]},"changed":[],
         "examples":[{"id":"count1","jp":"一つ","en":"one"}],
         "pitfalls":[{"heading":"h","explanation":"e","examples":[{"id":"cpitf1","jp":"二つ","en":"two"}]}]}
        """#)
        counter.related = []
        let known = KnownItems(verbs: [verb], grammar: [point], counters: [counter])
        XCTAssertTrue(known.contains(ItemRef(kind: .example, id: "verbx1", source: .verbs)))
        for id in ["usage1", "pitfa1", "contr1"] {
            XCTAssertTrue(known.contains(ItemRef(kind: .example, id: id, source: .grammar)), id)
        }
        XCTAssertTrue(known.contains(ItemRef(kind: .example, id: "count1", source: .counters)))
        XCTAssertTrue(known.contains(ItemRef(kind: .example, id: "cpitf1", source: .counters)))
        XCTAssertFalse(known.contains(ItemRef(kind: .example, id: "verbx1", source: .grammar)), "wrong file")
        XCTAssertFalse(known.contains(ItemRef(kind: .example, id: "usage1")), "no file")
        XCTAssertTrue(known.contains(ItemRef(kind: .verb, id: "たべる:食べる")) || known.contains(ItemRef(kind: .verb, id: "たべる")))
        XCTAssertTrue(known.contains(.grammar("masu")))
        XCTAssertTrue(known.contains(ItemRef(kind: .counter, id: "tsu")))
    }
}
