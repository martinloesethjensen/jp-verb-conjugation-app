/// The optional `courses` block of `manifest.json`: version and hash of courses.json.
/// Separate from the other manifests so syncing courses never disturbs another file.
public struct CoursesManifest: Codable, Equatable, Sendable {
    public var version: String
    public var sha256: String

    public init(version: String, sha256: String) {
        self.version = version
        self.sha256 = sha256
    }
}
