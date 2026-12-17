import Foundation

/// What a piece of feedback is about. The raw values are a contract with the feedback
/// endpoint (and the GitHub labels it files under), so keep them stable.
public enum FeedbackKind: String, CaseIterable, Codable, Sendable, Identifiable {
    /// A wrong conjugation, reading, translation, example or lesson text.
    case wrongData = "wrong-data"
    /// Something in the app that does not work: a crash, a layout problem.
    case bug
    /// A feature idea or a wish.
    case idea
    case other

    public var id: String { rawValue }
}

/// One report from the in-app feedback sheet: what the person wrote, plus the context the
/// app fills in so the maintainer knows what they were looking at.
///
/// `email` is optional and private: it is for a reply only and must never be written into a
/// public issue. `IssueReportURL.report(_:)` leaves it out.
public struct FeedbackReport: Codable, Equatable, Sendable {
    /// Longer messages are cut to this many characters before sending.
    public static let maxMessageLength = 4000

    public var kind: FeedbackKind
    public var message: String
    public var email: String?
    /// What is being reported ("Verb: たべる (食べる)"); empty for general feedback.
    public var item: String
    /// The versions line from `IssueReportURL.versions(...)`.
    public var versions: String
    /// "iOS 26.1 · iPhone17,1", so a layout bug can be matched to a device.
    public var device: String

    public init(kind: FeedbackKind, message: String, email: String? = nil, item: String, versions: String, device: String) {
        self.kind = kind
        self.message = message
        self.email = email
        self.item = item
        self.versions = versions
        self.device = device
    }

    /// True when there is something to send: a non-blank message, and an email that looks
    /// like one if any was typed.
    public var isSendable: Bool {
        let normalized = normalized()
        let typedEmail = !(email ?? "").trimmed.isEmpty
        return !normalized.message.isEmpty && (!typedEmail || normalized.email != nil)
    }

    /// The report as it is sent: text trimmed, the message cut to `maxMessageLength`, and a
    /// blank or implausible email dropped.
    public func normalized() -> FeedbackReport {
        var copy = self
        copy.message = String(message.trimmed.prefix(Self.maxMessageLength))
        copy.item = item.trimmed
        let email = (email ?? "").trimmed
        copy.email = FeedbackEmail.isPlausible(email) ? email : nil
        return copy
    }
}

/// A loose check that a typed reply address could be one. It only catches typos such as a
/// missing "@" or domain; the endpoint is what really accepts or rejects it.
public enum FeedbackEmail {
    public static func isPlausible(_ text: String) -> Bool {
        let text = text.trimmed
        guard text.count <= 254, !text.contains(where: \.isWhitespace) else { return false }
        let parts = text.split(separator: "@", omittingEmptySubsequences: false)
        guard parts.count == 2, !parts[0].isEmpty else { return false }
        let labels = parts[1].split(separator: ".", omittingEmptySubsequences: false)
        return labels.count >= 2 && labels.allSatisfy { !$0.isEmpty }
    }
}

extension IssueReportURL {
    /// The GitHub report form prefilled from an in-app report: the item, the versions and
    /// device, and the message as the description. The email is never included, because the
    /// issue is public.
    public static func report(_ report: FeedbackReport) -> URL {
        let report = report.normalized()
        let versions = report.device.isEmpty ? report.versions : "\(report.versions) · \(report.device)"
        let base = Self.report(item: report.item, versions: versions)
        guard !report.message.isEmpty,
              var components = URLComponents(url: base, resolvingAgainstBaseURL: false) else { return base }
        // GitHub reads the query back as form fields; `what` is the description textarea.
        let what = report.message.addingPercentEncoding(withAllowedCharacters: queryValueAllowed) ?? ""
        components.percentEncodedQuery = (components.percentEncodedQuery ?? "") + "&what=" + what
        return components.url ?? base
    }

    private static let queryValueAllowed = CharacterSet(
        charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~"
    )
}

private extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}
