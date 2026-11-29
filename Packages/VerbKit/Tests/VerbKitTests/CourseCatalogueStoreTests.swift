import XCTest
import SwiftData
@testable import VerbKit

@MainActor
final class CourseCatalogueStoreTests: XCTestCase {
    private func file(version: String = "1.0.0", ids: [String], since: [String]? = nil) -> CoursesDataFile {
        let dates = since ?? ids.map { _ in "2026-11-10" }
        return CoursesDataFile(version: version, courses: zip(ids, dates).map { id, date in
            CatalogueCourse(id: id, revision: 1, since: date, title: id, summary: "s", levels: [.n5],
                            author: CourseCredit(name: nil, role: .owner), lessons: [])
        }, withdrawn: ["gone00"])
    }

    private func bundled(version: String = "1.0.0", ids: [String] = ["bund00"]) -> BundledData<CoursesDataFile> {
        BundledData(value: file(version: version, ids: ids), version: version, sha256: "bundled", data: Data())
    }

    private final class RecordingPersisting: CoursesPersisting {
        let base: CoursesPersisting
        var fail = false
        init(_ base: CoursesPersisting) { self.base = base }
        func loadCourses() throws -> CoursesDataFile? { try base.loadCourses() }
        func replaceCourses(with file: CoursesDataFile) throws {
            if fail { throw VerbSyncError.malformedData }
            try base.replaceCourses(with: file)
        }
    }

    private func persisting() throws -> SwiftDataCoursesPersisting {
        SwiftDataCoursesPersisting(modelContext: ModelContext(try VerbModelContainer.makeInMemory()))
    }

    private func published(_ data: Data, version: String = "1.1.0") -> MockVerbDataFetcher {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .success(CoursesManifest(version: version, sha256: sha256Hex(of: data)))
        fetcher.coursesDataResult = .success(data)
        return fetcher
    }

    private func offline() -> MockVerbDataFetcher {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .failure(VerbSyncError.offline)
        return fetcher
    }

    private func store(
        _ fetcher: MockVerbDataFetcher, state: InMemorySyncStateStore = InMemorySyncStateStore(),
        persisting: CoursesPersisting, status: DataSyncStatus? = nil, bundled: BundledData<CoursesDataFile>? = nil,
        online: Bool = true
    ) -> CourseCatalogueStore {
        CourseCatalogueStore(
            syncService: CoursesSyncService(fetcher: fetcher, syncState: state), persisting: persisting,
            syncStatus: status, bundled: bundled, isOnline: { online }
        )
    }

    func testInstallsBundledWhenNewer() async throws {
        let store = store(offline(), persisting: try persisting(), bundled: bundled())
        XCTAssertEqual(store.availability, .loading)
        await store.start()
        XCTAssertEqual(store.courses.map(\.id), ["bund00"])
        XCTAssertTrue(store.isWithdrawn("gone00"))
        XCTAssertEqual(store.availability, .ready)
    }

    func testBundledNotReinstalledWhenOlder() async throws {
        let persisting = try persisting()
        let state = InMemorySyncStateStore()
        try persisting.replaceCourses(with: file(version: "2.0.0", ids: ["sync00"]))
        state.saveHighestAcceptedVersion("2.0.0", for: "courses")
        let store = store(offline(), state: state, persisting: persisting, bundled: bundled(version: "1.0.0"))
        await store.start()
        XCTAssertEqual(store.courses.map(\.id), ["sync00"])
    }

    func testSyncPersistsBeforeConfirm() async throws {
        let recording = RecordingPersisting(try persisting())
        recording.fail = true
        let state = InMemorySyncStateStore()
        let status = DataSyncStatus(defaults: UserDefaults(suiteName: "courses-\(UUID())")!)
        let store = store(published(CoursesJSON.file(version: "1.1.0")), state: state, persisting: recording, status: status)
        await store.start()
        XCTAssertNil(state.lastSyncedCoursesManifest())
        XCTAssertTrue(store.courses.isEmpty)
        XCTAssertEqual(status.status(for: .courses).problem, .couldNotSave)
    }

    func testAvailabilityStates() async throws {
        let persisting = try persisting()
        let state = InMemorySyncStateStore()
        let offlineStore = store(offline(), state: state, persisting: persisting, online: false)
        await offlineStore.start()
        XCTAssertEqual(offlineStore.availability, .offlineWithoutFile)
        let fetcher = published(CoursesJSON.file(version: "1.1.0"))
        let onlineStore = store(fetcher, state: state, persisting: persisting)
        await onlineStore.start()
        XCTAssertEqual(onlineStore.availability, .ready)
        XCTAssertEqual(onlineStore.courses.map(\.id), ["c7k2mq"])
        XCTAssertNotNil(onlineStore.course(id: "c7k2mq"))
    }

    func testAFailedSyncOnlineWithoutAFileIsOffline() async throws {
        let fetcher = MockVerbDataFetcher()
        fetcher.coursesManifestResult = .failure(VerbSyncError.malformedData)
        let store = store(fetcher, persisting: try persisting())
        await store.start()
        XCTAssertEqual(store.availability, .offlineWithoutFile)
    }

    func testNotPublishedIsReadyAndEmpty() async throws {
        let store = store(MockVerbDataFetcher(), persisting: try persisting())
        await store.start()
        XCTAssertEqual(store.availability, .ready)
        XCTAssertTrue(store.courses.isEmpty)
    }

    /// The picker must not wait behind the other files' syncs when a file is already on the device.
    func testLoadCachedIsReadyBeforeAnySync() throws {
        let store = store(offline(), persisting: try persisting(), bundled: bundled())
        store.installBundled()
        store.loadCached()
        XCTAssertEqual(store.availability, .ready)
        XCTAssertEqual(store.courses.map(\.id), ["bund00"])
    }

    /// A lost cache with the sync state still saying "synced" downloads the file again.
    func testAMissingCacheRefetchesEvenWhenUpToDate() async throws {
        let data = CoursesJSON.file(version: "1.1.0")
        let fetcher = published(data)
        let state = InMemorySyncStateStore()
        state.saveLastSyncedCoursesManifest(CoursesManifest(version: "1.1.0", sha256: sha256Hex(of: data)))
        state.saveHighestAcceptedVersion("1.1.0", for: "courses")
        let store = store(fetcher, state: state, persisting: try persisting())
        await store.start()
        XCTAssertEqual(store.courses.map(\.id), ["c7k2mq"])
    }

    func testLatestReleaseIsNewestSince() async throws {
        let persisting = try persisting()
        try persisting.replaceCourses(with: file(ids: ["aaaaaa", "bbbbbb", "cccccc"], since: ["2026-11-01", "2026-11-12", "2026-10-30"]))
        let store = store(offline(), persisting: persisting)
        XCTAssertNil(store.latestRelease)
        await store.start()
        XCTAssertEqual(store.latestRelease, "2026-11-12")
    }
}
