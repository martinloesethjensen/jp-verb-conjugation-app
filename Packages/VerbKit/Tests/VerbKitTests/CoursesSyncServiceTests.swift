import XCTest
import SwiftData
@testable import VerbKit

enum CoursesJSON {
    static func file(version: String = "1.0.0", courseID: String = "c7k2mq") -> Data {
        Data("""
        {"version":"\(version)","description":"d","withdrawn":["p0lite"],"courses":[{"id":"\(courseID)","revision":1,"since":"2026-11-10",
         "title":"T","summary":"S","levels":["N5"],"author":{"name":"Kenji","role":"teacher"},"copied_from":null,"follows":null,
         "lessons":[{"id":"l4x9ta","title":"L","goal":"G","note":null,"textbook_lesson":null,"items":[{"kind":"verb","id":"おきる"}]}]}]}
        """.utf8)
    }
}

final class CoursesSyncServiceTests: XCTestCase {
    private let data = CoursesJSON.file()

    private func service(_ fetcher: MockVerbDataFetcher, _ state: InMemorySyncStateStore) -> CoursesSyncService {
        CoursesSyncService(fetcher: fetcher, syncState: state)
    }

    func testReturnsNotPublishedWithoutEntry() async throws {
        let result = try await service(MockVerbDataFetcher(), InMemorySyncStateStore()).sync()
        XCTAssertEqual(result, .notPublished)
    }

    func testRejectsRollback() async {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .success(CoursesManifest(version: "1.0.0", sha256: sha256Hex(of: data)))
        fetcher.coursesDataResult = .success(data)
        let state = InMemorySyncStateStore()
        state.saveHighestAcceptedVersion("1.2.0", for: "courses")
        do {
            _ = try await service(fetcher, state).sync()
            XCTFail("expected untrusted")
        } catch {
            XCTAssertEqual(error as? VerbSyncError, .untrusted)
        }
    }

    func testUpToDateWhenSameManifest() async throws {
        let fetcher = MockVerbDataFetcher()
        let manifest = CoursesManifest(version: "1.0.0", sha256: sha256Hex(of: data))
        fetcher.coursesManifestResult = .success(manifest)
        fetcher.coursesDataResult = .success(data)
        let state = InMemorySyncStateStore()
        state.saveLastSyncedCoursesManifest(manifest)
        let result = try await service(fetcher, state).sync()
        XCTAssertEqual(result, .upToDate)
    }

    func testRejectsHashMismatch() async {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .success(CoursesManifest(version: "1.0.0", sha256: "00"))
        fetcher.coursesDataResult = .success(data)
        do {
            _ = try await service(fetcher, InMemorySyncStateStore()).sync()
            XCTFail("expected malformed")
        } catch {
            XCTAssertEqual(error as? VerbSyncError, .malformedData)
        }
    }

    func testDecodesAndRecordsNothing() async throws {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .success(CoursesManifest(version: "1.0.0", sha256: sha256Hex(of: data)))
        fetcher.coursesDataResult = .success(data)
        let state = InMemorySyncStateStore()
        guard case let .updated(_, file) = try await service(fetcher, state).sync() else { return XCTFail("expected updated") }
        XCTAssertEqual(file.courses.map(\.id), ["c7k2mq"])
        XCTAssertEqual(file.withdrawn, ["p0lite"])
        XCTAssertNil(state.lastSyncedCoursesManifest())
        XCTAssertNil(state.highestAcceptedVersion(for: "courses"))
    }

    func testConfirmRecordsManifestAndVersion() async throws {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .success(CoursesManifest(version: "1.1.0", sha256: sha256Hex(of: data)))
        fetcher.coursesDataResult = .success(data)
        let state = InMemorySyncStateStore()
        let service = service(fetcher, state)
        guard case let .updated(manifest, _) = try await service.sync() else { return XCTFail("expected updated") }
        service.confirmSynced(manifest)
        XCTAssertEqual(state.lastSyncedCoursesManifest(), manifest)
        XCTAssertEqual(service.acceptedVersion(), "1.1.0")
        let again = try await service.sync()
        XCTAssertEqual(again, .upToDate)
    }
}

@MainActor
final class SwiftDataCoursesPersistingTests: XCTestCase {
    func testRoundTripReplaces() throws {
        let container = try VerbModelContainer.makeInMemory()
        let persisting = SwiftDataCoursesPersisting(modelContext: ModelContext(container))
        XCTAssertNil(try persisting.loadCourses())
        let first = try JSONDecoder().decode(CoursesDataFile.self, from: CoursesJSON.file())
        try persisting.replaceCourses(with: first)
        XCTAssertEqual(try persisting.loadCourses(), first)
        let second = try JSONDecoder().decode(CoursesDataFile.self, from: CoursesJSON.file(version: "1.1.0", courseID: "zzzzzz"))
        try persisting.replaceCourses(with: second)
        XCTAssertEqual(try persisting.loadCourses(), second)
    }
}
