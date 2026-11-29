import Foundation

public enum CoursesSyncResult: Equatable, Sendable {
    case upToDate
    /// The manifest has no `courses` entry yet.
    case notPublished
    case updated(manifest: CoursesManifest, file: CoursesDataFile)
}

/// Mirrors `CountersSyncService` for `courses.json`, including its contract: `sync()` does not
/// record anything as synced. The caller persists the courses and only then calls
/// `confirmSynced(_:)`.
public struct CoursesSyncService: Sendable {
    private let fetcher: VerbDataFetching
    private let syncState: SyncStateStoring

    public init(fetcher: VerbDataFetching, syncState: SyncStateStoring) {
        self.fetcher = fetcher
        self.syncState = syncState
    }

    /// The highest version this device has accepted, which a bundled copy must beat to be installed.
    public func acceptedVersion() -> String? {
        syncState.highestAcceptedVersion(for: DataFile.courses.rawValue)
    }

    /// Fetches the manifest's `courses` entry. No entry returns `.notPublished`; an entry unchanged
    /// since the last confirmed sync returns `.upToDate`. Otherwise fetches courses.json, verifies
    /// its hash, decodes it and returns the file. Does NOT record the manifest as synced.
    /// - Parameter ignoringLastSynced: fetch even when the manifest matches the last confirmed one
    ///   (the cached file was lost while the sync state survived).
    public func sync(ignoringLastSynced: Bool = false) async throws -> CoursesSyncResult {
        guard let manifest = try await fetcher.fetchCoursesManifest() else {
            return .notPublished
        }
        try SyncVerification.rejectRollback(of: manifest.version, for: .courses, syncState: syncState)
        if !ignoringLastSynced, let last = syncState.lastSyncedCoursesManifest(), last == manifest {
            return .upToDate
        }
        let data = try await fetcher.fetchCoursesData()
        let decoded = try SyncVerification.decode(CoursesDataFile.self, from: data, sha256: manifest.sha256)
        return .updated(manifest: manifest, file: decoded)
    }

    /// Records `manifest` as synced. Call only after its courses have been persisted.
    public func confirmSynced(_ manifest: CoursesManifest) {
        syncState.saveLastSyncedCoursesManifest(manifest)
        syncState.saveHighestAcceptedVersion(manifest.version, for: DataFile.courses.rawValue)
    }
}
