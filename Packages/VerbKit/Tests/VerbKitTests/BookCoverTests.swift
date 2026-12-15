import XCTest
@testable import VerbKit

final class BookCoverTests: XCTestCase {
    func testEveryThemeHalfHasItsOwnCloth() {
        for isDark in [false, true] {
            let cloths = ThemeID.allCases.map { BookCover.colors(for: $0, isDark: isDark).cover }
            XCTAssertEqual(Set(cloths).count, ThemeID.allCases.count, isDark ? "dark" : "light")
        }
    }

    func testTheSquaresAndMarkSitInsideTheSlip() {
        let s = BookCover.slip, o = BookCover.gridOrigin, m = BookCover.markCentre
        XCTAssertGreaterThan(o.x, s.x)
        XCTAssertGreaterThan(o.y, s.y)
        XCTAssertLessThan(o.x + BookCover.cell, s.x + s.width)
        XCTAssertLessThan(o.y + 4 * BookCover.cell, s.y + s.height)
        XCTAssertLessThan(m.x + BookCover.markRadius, o.x + BookCover.cell)
        XCTAssertLessThan(m.y + BookCover.markRadius, o.y + 4 * BookCover.cell)
        XCTAssertEqual(BookCover.cellCentre(3).y, o.y + 3.5 * BookCover.cell, accuracy: 0.0001)
    }

    func testNightSlipKeepsItsKanaInTheDarkPaper() {
        let night = BookCover.colors(for: .matcha, isDark: true)
        XCTAssertEqual(night.ink, 0x141A12)
        XCTAssertEqual(night.slip, 0xE6EDDC)
    }

    func testMix() {
        XCTAssertEqual(BookCover.mix(0x000000, 0xFFFFFF, 0), 0x000000)
        XCTAssertEqual(BookCover.mix(0x000000, 0xFFFFFF, 1), 0xFFFFFF)
        XCTAssertEqual(BookCover.mix(0x204060, 0x406080, 0.5), 0x305070)
    }
}
