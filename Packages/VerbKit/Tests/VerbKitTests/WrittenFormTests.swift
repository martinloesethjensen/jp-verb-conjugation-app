import XCTest
@testable import VerbKit

final class WrittenFormTests: XCTestCase {
    private static let verbs = BundledData<VerbDataFile>.load(named: "verbs")!.value.verbs
    private func verb(_ dict: String, kanji: String? = nil) -> Verb {
        Self.verbs.first { $0.dict == dict && (kanji == nil || $0.kanji == kanji) }!
    }

    private func ending(_ units: [TextUnit]) -> String { units.filter(\.isEmphasized).map(\.text).joined() }
    /// The written form with | where a line may break.
    private func lines(_ units: [TextUnit]) -> String {
        units.enumerated().map { ($0 > 0 && !$1.glueToPrevious ? "|" : "") + $1.text }.joined()
    }

    func testAFormIsWrittenWithTheKanjiAndItsEndingEmphasised() {
        let units = verb("たべる").writtenForm("たべられる")
        XCTAssertEqual(units.map(\.text).joined(), "食べられる")
        XCTAssertEqual(units.first?.reading, "た")
        XCTAssertEqual(ending(units), "られる")
    }

    func testTheDictionaryFormHasNoEnding() {
        XCTAssertEqual(ending(verb("たべる").writtenForm("たべる")), "")
    }

    func testAChangedReadingEmphasisesTheKanjiToo() {
        let units = verb("くる").writtenForm("こられる")
        XCTAssertEqual(units.first?.reading, "こ")
        XCTAssertEqual(ending(units), units.map(\.text).joined())
    }

    func testAVerbWithoutKanjiStaysInKana() {
        let units = verb("する").writtenForm("しました")
        XCTAssertTrue(units.allSatisfy { $0.reading == nil })
        XCTAssertEqual(units.map(\.text).joined(), "しました")
    }

    func testItCanBeSplitAgainstAnotherForm() {
        XCTAssertEqual(ending(verb("のむ").writtenForm("のむ", comparedWith: "のめる")), "む")
    }

    func testALongFormBreaksOnlyBeforeItsPoliteOrPastEnding() {
        let taberu = verb("たべる")
        XCTAssertEqual(lines(taberu.writtenForm("たべられませんでした")), "食べられ|ませんでした")
        XCTAssertEqual(lines(taberu.writtenForm("たべなかったんです")), "食べなかった|んです")
        XCTAssertEqual(lines(taberu.writtenForm("たべられなかった")), "食べられ|なかった")
        XCTAssertEqual(lines(taberu.writtenForm("たべて")), "食べて")
    }

    func testEveryFormKeepsItsCharactersAndHasAtMostOneBreak() {
        for verb in Self.verbs {
            for form in [verb.forms.shortPos, verb.forms.masuPastNeg, verb.forms.potMasuPastNeg, verb.forms.ndPastNeg, verb.forms.te].compactMap({ $0 }) {
                let units = verb.writtenForm(form)
                XCTAssertEqual(units.map { $0.reading ?? $0.text }.joined(), form)
                XCTAssertLessThanOrEqual(units.dropFirst().filter { !$0.glueToPrevious }.count, 1, form)
                XCTAssertEqual(units.first?.glueToPrevious, false)
            }
        }
    }
}
