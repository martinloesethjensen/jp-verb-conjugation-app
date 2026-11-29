import Observation

/// Owns the courses written by reviewers (`data/courses.json`): installs the bundled copy when it is
/// newer than anything this device has, loads the cached copy, then syncs a newer one, persisting
/// before it confirms (through `DataFileSync`, like `CountersStore`). Failures are silent here;
/// they show only in Settings › Data.
@MainActor
@Observable
public final class CourseCatalogueStore {
    /// What the course picker can show.
    public enum Availability: Equatable, Sendable {
        /// No file yet and a sync is running (or about to).
        case loading
        /// No file yet, and offline or the last sync failed.
        case offlineWithoutFile
        /// A file is applied (bundled, cached or synced), or none is published yet.
        case ready
    }

    /// In the file's order.
    public private(set) var courses: [CatalogueCourse] = []
    public private(set) var withdrawn: Set<String> = []
    public private(set) var availability: Availability = .loading

    /// The newest `since` among the courses, for the picker's footnote; nil without courses.
    public var latestRelease: String? { courses.map(\.since).max() }

    private let syncService: CoursesSyncService
    private let persisting: CoursesPersisting
    private let syncStatus: DataSyncStatus?
    private let bundled: BundledData<CoursesDataFile>?
    private let isOnline: @MainActor () -> Bool
    private var hasFile = false

    /// - Parameter bundled: the copy shipped in the app, installed as if synced when it is newer than
    ///   anything this device has accepted, so a first launch works offline.
    public init(
        syncService: CoursesSyncService, persisting: CoursesPersisting, syncStatus: DataSyncStatus? = nil,
        bundled: BundledData<CoursesDataFile>? = nil, isOnline: @escaping @MainActor () -> Bool = { true }
    ) {
        self.syncService = syncService
        self.persisting = persisting
        self.syncStatus = syncStatus
        self.bundled = bundled
        self.isOnline = isOnline
    }

    public func start() async {
        installBundled()
        loadCached()
        await sync()
    }

    /// Applies the saved file at once, so the picker never waits behind the other files' syncs.
    /// The app calls it right after `installBundled()`, before any network await.
    public func loadCached() {
        guard !hasFile, let cached = try? persisting.loadCourses() else { return }
        apply(cached)
    }

    /// Persist first and record only after the save succeeded; a failure leaves the cache as it was.
    public func installBundled() {
        guard let bundled, DataVersion.isNewer(bundled.version, than: syncService.acceptedVersion()) else { return }
        do {
            try persisting.replaceCourses(with: bundled.value)
        } catch {
            return
        }
        syncService.confirmSynced(CoursesManifest(version: bundled.version, sha256: bundled.sha256))
        syncStatus?.recordBundled(.courses, version: bundled.version)
    }

    /// Settings' Refresh data.
    public func refresh() async {
        await sync()
    }

    public func course(id: String) -> CatalogueCourse? {
        courses.first { $0.id == id }
    }

    public func isWithdrawn(_ id: String) -> Bool {
        withdrawn.contains(id)
    }

    private func apply(_ file: CoursesDataFile) {
        courses = file.courses
        withdrawn = Set(file.withdrawn)
        hasFile = true
        availability = .ready
    }

    /// Persist first, then confirm, so a failed save is retried next time.
    private func sync() async {
        if !hasFile { availability = isOnline() ? .loading : .offlineWithoutFile }
        var answered = false
        var saveFailed = false
        let fresh = await DataFileSync.run(
            for: .courses,
            status: syncStatus,
            fetch: { () async throws -> PendingDataFile<CoursesDataFile>? in
                // No saved file: download even when the sync state says this manifest is current.
                let result = try await syncService.sync(ignoringLastSynced: !self.hasFile)
                answered = true
                switch result {
                case .upToDate, .notPublished:
                    return nil
                case let .updated(manifest, file):
                    return PendingDataFile(version: manifest.version, payload: file) {
                        self.syncService.confirmSynced(manifest)
                    }
                }
            },
            persist: { (file: CoursesDataFile) in
                do { try persisting.replaceCourses(with: file) } catch { saveFailed = true; throw error }
            }
        )
        if let fresh {
            apply(fresh)
        } else if !hasFile {
            // Nothing published (or already current) is an answer: the picker can say so. A failed
            // fetch or save without any file leaves the offline state.
            availability = answered && !saveFailed ? .ready : .offlineWithoutFile
        }
    }
}
