import XCTest
@testable import VerbKit

final class FeedbackReportTests: XCTestCase {
    private func report(message: String = "The polite past is wrong", email: String? = nil, item: String = "Verb: いく (行く)") -> FeedbackReport {
        FeedbackReport(kind: .wrongData, message: message, email: email, item: item, versions: "app 1.0 (1)", device: "iOS 26.1 · iPhone17,1")
    }

    private func items(_ url: URL) throws -> [String: String] {
        let components = try XCTUnwrap(URLComponents(url: url, resolvingAgainstBaseURL: false))
        return Dictionary(uniqueKeysWithValues: (components.queryItems ?? []).map { ($0.name, $0.value ?? "") })
    }

    func testKindRawValuesAreStable() {
        XCTAssertEqual(FeedbackKind.allCases.map(\.rawValue), ["wrong-data", "bug", "idea", "other"])
    }

    func testBlankMessageIsNotSendable() {
        XCTAssertFalse(report(message: "").isSendable)
        XCTAssertFalse(report(message: "  \n ").isSendable)
        XCTAssertTrue(report().isSendable)
    }

    func testATypedEmailMustLookLikeOne() {
        XCTAssertTrue(report(email: nil).isSendable)
        XCTAssertTrue(report(email: "   ").isSendable)
        XCTAssertTrue(report(email: " learner@example.com ").isSendable)
        XCTAssertFalse(report(email: "learner").isSendable)
        XCTAssertFalse(report(email: "learner@example").isSendable)
    }

    func testNormalizedTrimsCutsAndDropsBadEmail() {
        let long = String(repeating: "あ", count: FeedbackReport.maxMessageLength + 10)
        let normalized = report(message: "  \(long)  ", email: " a@b.co ", item: "  Lesson: て形 ").normalized()
        XCTAssertEqual(normalized.message.count, FeedbackReport.maxMessageLength)
        XCTAssertEqual(normalized.email, "a@b.co")
        XCTAssertEqual(normalized.item, "Lesson: て形")
        XCTAssertNil(report(email: "nope").normalized().email)
        XCTAssertNil(report(email: "").normalized().email)
    }

    func testEmailPlausibility() {
        for good in ["a@b.co", "first.last+tag@mail.example.jp"] {
            XCTAssertTrue(FeedbackEmail.isPlausible(good), good)
        }
        for bad in ["", "a", "@b.co", "a@", "a@b", "a@b.", "a@.co", "a b@c.co", "a@b@c.co"] {
            XCTAssertFalse(FeedbackEmail.isPlausible(bad), bad)
        }
    }

    func testGitHubFallbackPrefillsTheFormButNeverTheEmail() throws {
        let url = IssueReportURL.report(report(message: "いきした → いきました & more", email: "private@example.com"))
        let q = try items(url)
        XCTAssertEqual(q["template"], "report-issue.yml")
        XCTAssertEqual(q["item"], "Verb: いく (行く)")
        XCTAssertEqual(q["what"], "いきした → いきました & more")
        XCTAssertEqual(q["versions"], "app 1.0 (1) · iOS 26.1 · iPhone17,1")
        XCTAssertFalse(url.absoluteString.contains("private"))
        XCTAssertFalse(url.absoluteString.contains("example.com"))
    }

    func testGitHubFallbackWithoutDeviceOrItem() throws {
        let plain = FeedbackReport(kind: .idea, message: "More quizzes", item: "", versions: "v", device: "")
        let q = try items(IssueReportURL.report(plain))
        XCTAssertEqual(q["versions"], "v")
        XCTAssertNil(q["item"])
        XCTAssertEqual(q["title"], "[REPORT]")
        XCTAssertEqual(q["what"], "More quizzes")
    }
}
