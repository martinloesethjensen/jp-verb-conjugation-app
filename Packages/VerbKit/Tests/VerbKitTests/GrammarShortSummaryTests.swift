import XCTest
@testable import VerbKit

final class GrammarShortSummaryTests: XCTestCase {
    func testKeepsTheFirstSentenceWithoutItsFullStop() {
        XCTAssertEqual(GrammarPoint.shortSummary(of: "Many verbs come in pairs. The transitive verb takes を."),
                       "Many verbs come in pairs")
    }

    func testCutsBeforeTheColonThatIntroducesExamples() {
        XCTAssertEqual(GrammarPoint.shortSummary(of: "〜たい says that you want to do something: 食べたい, 行きたい. It conjugates."),
                       "〜たい says that you want to do something")
        XCTAssertEqual(GrammarPoint.shortSummary(of: #"Gives a reason: "(reason), so (result)". Softer than から."#),
                       "Gives a reason")
    }

    func testKeepsAColonAfterASingleWordLead() {
        XCTAssertEqual(GrammarPoint.shortSummary(of: #"Advice: "you had better…" or "you had better not…". More."#),
                       #"Advice: "you had better…" or "you had better not…""#)
    }

    func testSentenceEndsInsideQuotesAndAtQuestionMarks() {
        XCTAssertEqual(GrammarPoint.shortSummary(of: #"てみる means "try doing it and see". It is casual."#),
                       #"てみる means "try doing it and see""#)
        XCTAssertEqual(GrammarPoint.shortSummary(of: #"〜ましょうか means "shall I…?" Then more."#),
                       #"〜ましょうか means "shall I…?""#)
    }

    func testAOneSentenceSummaryWithNoStopIsKept() {
        XCTAssertEqual(GrammarPoint.shortSummary(of: "と joins nouns"), "と joins nouns")
        XCTAssertEqual(GrammarPoint.shortSummary(of: ""), "")
    }
}
