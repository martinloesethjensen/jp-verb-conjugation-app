import SwiftData

@MainActor
public final class SwiftDataCoursesPersisting: CoursesPersisting {
    private let modelContext: ModelContext

    public init(modelContext: ModelContext) {
        self.modelContext = modelContext
    }

    public func loadCourses() throws -> CoursesDataFile? {
        try modelContext.fetch(FetchDescriptor<CoursesEntity>()).first?.toFile()
    }

    public func replaceCourses(with file: CoursesDataFile) throws {
        // A failed save must not leave its pending delete and insert in the shared context, where the
        // next save of any store would commit them.
        do {
            try modelContext.delete(model: CoursesEntity.self)
            modelContext.insert(CoursesEntity(file))
            try modelContext.save()
        } catch {
            modelContext.rollback()
            throw error
        }
    }
}
