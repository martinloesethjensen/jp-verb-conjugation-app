import XCTest
@testable import VerbKit

final class TextUnitBreakTests: XCTestCase {
    func testUnitsBreakOnlyAfterTheSeparator() {
        let units = [
            TextUnit(text: "〜でし"), TextUnit(text: "ょう・", glueToPrevious: false),
            TextUnit(text: "〜と"), TextUnit(text: "思", reading: "おも"), TextUnit(text: "う", glueToPrevious: true),
        ]
        let result = TextUnit.breakingOnlyAfter(units, separator: "・")
        XCTAssertEqual(result.map(\.text), ["〜でし", "ょう・", "〜と", "思", "う"])
        XCTAssertEqual(result.map(\.glueToPrevious), [false, true, false, true, true])
        XCTAssertEqual(result[3].reading, "おも")
    }

    func testAPlainUnitSplitsAfterASeparatorInsideIt() {
        let units = [TextUnit(text: "は・が"), TextUnit(text: "・を")]
        let result = TextUnit.breakingOnlyAfter(units, separator: "・")
        XCTAssertEqual(result.map(\.text), ["は・", "が", "・", "を"])
        XCTAssertEqual(result.map(\.glueToPrevious), [false, false, true, false])
    }

    func testNoSeparatorGluesEverything() {
        let units = [TextUnit(text: "〜な"), TextUnit(text: "ければ"), TextUnit(text: "なら")]
        XCTAssertEqual(TextUnit.breakingOnlyAfter(units, separator: "・").map(\.glueToPrevious), [false, true, true])
    }

    func testPlainTextJoinsCharactersExceptAfterTheSeparator() {
        let joiner = "\u{2060}"
        XCTAssertEqual(TextUnit.plainBreakingOnlyAfter("は・が", separator: "・"), "は\(joiner)・が")
        XCTAssertEqual(TextUnit.plainBreakingOnlyAfter("と思う", separator: "・"), "と\(joiner)思\(joiner)う")
        XCTAssertEqual(TextUnit.plainBreakingOnlyAfter("", separator: "・"), "")
    }
}
