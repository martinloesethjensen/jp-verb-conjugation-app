import XCTest
@testable import VerbKit

final class CounterListUnitsTests: XCTestCase {
    private static let counters = BundledData<CountersDataFile>.load(named: "counters")!.value.counters
    private func counter(_ written: String) -> Counter { Self.counters.first { $0.counter == written }! }

    func testCountersJoinWithTheirReadingsAndBreakOnlyBetweenThem() {
        let units = Counter.listUnits([counter("個"), counter("か月"), counter("人")], separator: " ")
        XCTAssertEqual(units.map(\.text), ["個", " ", "か", "月", " ", "人"])
        XCTAssertEqual(units.map(\.reading), ["こ", nil, nil, "げつ", nil, "にん"])
        // か and 月 never wrap apart; a line may start only after a separator.
        XCTAssertEqual(units.map(\.glueToPrevious), [false, true, false, true, true, false])
    }

    func testOneWrittenFormIsListedOnce() {
        let days = Self.counters.filter { $0.counter == "日" }
        XCTAssertGreaterThan(days.count, 0)
        let units = Counter.listUnits(days + days, separator: ", ")
        XCTAssertEqual(units.map(\.text).joined(), "日")
    }

    func testAnEmptyListHasNoUnits() {
        XCTAssertEqual(Counter.listUnits([], separator: " "), [])
    }
}

final class CounterShortMeaningTests: XCTestCase {
    private static let counters = BundledData<CountersDataFile>.load(named: "counters")!.value.counters

    func testTheLeadBeforeTheColonIsTheShortMeaning() {
        let satsu = Self.counters.first { $0.id == "satsu" }!
        XCTAssertEqual(satsu.shortMeaning, "bound things")
    }

    func testAMeaningWithoutAColonStaysWhole() {
        let hon = Self.counters.first { $0.counter == "人" }!
        XCTAssertFalse(hon.meaning.contains(":"))
        XCTAssertEqual(hon.shortMeaning, hon.meaning)
    }
}
