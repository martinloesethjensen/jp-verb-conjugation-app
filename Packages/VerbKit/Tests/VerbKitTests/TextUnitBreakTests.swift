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

    func testTextWithoutReadingsIsCutIntoUnitsThatBreakAfterTheSeparator() {
        let units = TextUnit.breakingOnlyAfter(TextUnit.plain("〜てあげる・〜てくれる"), separator: "・")
        XCTAssertEqual(units.map(\.text).joined(), "〜てあげる・〜てくれる")
        let breaks = units.indices.dropFirst().filter { !units[$0].glueToPrevious }
        XCTAssertEqual(breaks.map { units[$0...].map(\.text).joined() }, ["〜てくれる"])
        XCTAssertTrue(TextUnit.plain("食べる").allSatisfy { $0.reading == nil })
    }
}
