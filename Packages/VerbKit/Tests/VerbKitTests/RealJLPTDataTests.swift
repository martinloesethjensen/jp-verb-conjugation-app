import XCTest
@testable import VerbKit

/// The shipped data carries the curated JLPT levels.
final class RealJLPTDataTests: XCTestCase {
    private func loadGrammar() throws -> [GrammarPoint] {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent() // VerbKitTests
            .deletingLastPathComponent() // Tests
            .deletingLastPathComponent() // VerbKit
            .deletingLastPathComponent() // Packages
            .deletingLastPathComponent() // repo root
            .appendingPathComponent("data")
            .appendingPathComponent("grammar.json")
        return try JSONDecoder().decode(GrammarDataFile.self, from: Data(contentsOf: url)).grammar
    }

    func testGrammarLevelsAreTheCuratedOnes() throws {
        let expected: [String: JLPTLevel] = [
            "n-desu": .n4, "potential": .n4, "certainty": .n4, "obligation": .n3,
            "appearance": .n4, "sou-looks": .n4, "ppoi": .n2, "teiru": .n5, "teshimau": .n4,
            "temiru": .n4, "nagara": .n4, "sugiru": .n4, "node": .n4, "shi": .n4, "nara": .n4, "hou-ga-ii": .n4,
            "tai": .n5, "volitional": .n5, "nai-te": .n5,
            "te-mo-ii": .n4, "nakereba": .n4, "imperative": .n4, "verb-pairs": .n4, "te-kudasai": .n5, "te-kara": .n5, "ta-koto": .n5,
            "mae-ni": .n5, "toki": .n5, "comparison": .n5, "tsumori": .n5, "masen-ka": .n5,
            "ni-iku": .n5, "naru": .n5, "adverb-ku-ni": .n5, "to-omou": .n5, "relative-clauses": .n4,
            "giving-receiving": .n5, "te-giving-receiving": .n4,
            "particle-wa-ga": .n5, "particle-wo": .n5, "particle-ni-de": .n5,
            "particle-he": .n5, "particle-to-mo": .n5, "particle-kara-made": .n5,
            "particle-no": .n5, "particle-ka-ne-yo": .n5,
        ]
        let points = try loadGrammar()
        XCTAssertEqual(Set(points.map(\.id)), Set(expected.keys))
        for point in points {
            XCTAssertNotNil(point.jlpt, point.id)
            XCTAssertEqual(point.jlpt, expected[point.id], point.id)
        }
    }

    func testVerbLevelsAreTheCuratedOnes() throws {
        let n4: Set<String> = [
            "いそぐ", "かえす", "はじめる", "かんがえる", "すてる",
            // #4, first core batch (Tanos N4).
            "おもう", "くれる", "おくれる", "みえる", "きこえる", "てつだう",
        ]
        for verb in try RealVerbs.load() {
            XCTAssertNotNil(verb.jlpt, verb.dict)
            XCTAssertEqual(verb.jlpt, n4.contains(verb.dict) ? .n4 : .n5, verb.dict)
        }
    }
}
