import Foundation
import SwiftData

/// The cached courses: a single row holding the whole `CoursesDataFile` as JSON, like
/// `CountersEntity`, so adding a field never needs a store migration.
@Model
public final class CoursesEntity {
    @Attribute(.unique) public var key: String
    private var payload: Data

    public static let rowKey = "courses"

    public init(_ file: CoursesDataFile) {
        self.key = Self.rowKey
        self.payload = (try? JSONEncoder().encode(file)) ?? Data()
    }

    /// `nil` if the stored payload can't be decoded by this build.
    public func toFile() -> CoursesDataFile? {
        try? JSONDecoder().decode(CoursesDataFile.self, from: payload)
    }
}
