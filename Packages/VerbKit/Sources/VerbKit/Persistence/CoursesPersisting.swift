@MainActor
public protocol CoursesPersisting {
    /// The cached courses, or `nil` if none have been stored yet.
    func loadCourses() throws -> CoursesDataFile?
    func replaceCourses(with file: CoursesDataFile) throws
}
