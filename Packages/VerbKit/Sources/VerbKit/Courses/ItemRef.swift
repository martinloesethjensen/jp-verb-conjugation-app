import Foundation

/// What a course lesson item points at (spec `docs/superpowers/specs/2026-11-17-courses-data-design.md`).
public enum ItemKind: String, Codable, Sendable, CaseIterable {
    case verb, word, grammar, counter, example
}

/// The data file an example lives in.
public enum ExampleSource: String, Codable, Sendable {
    case verbs, grammar, counters
}

/// One item of a lesson: an id in another data file, never its text. JSON keys `kind`, `id` and,
/// for an example only, `in`.
public struct ItemRef: Codable, Hashable, Sendable {
    public var kind: ItemKind
    public var id: String
    /// The file an example comes from; nil for every other kind.
    public var source: ExampleSource?

    public init(kind: ItemKind, id: String, source: ExampleSource? = nil) {
        self.kind = kind
        self.id = id
        self.source = source
    }

    /// A grammar point, the kind textbook lessons hold.
    public static func grammar(_ id: String) -> ItemRef { ItemRef(kind: .grammar, id: id) }

    private enum CodingKeys: String, CodingKey {
        case kind, id
        case source = "in"
    }
}
