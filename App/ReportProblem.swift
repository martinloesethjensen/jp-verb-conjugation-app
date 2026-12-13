import SwiftUI
import VerbKit

/// The context sent with a report: the app build and the data version each file last
/// synced, and the OS and device model, so a maintainer knows what the reporter was looking at.
enum ReportContext {
    static func versions() -> String {
        let state = UserDefaultsSyncStateStore()
        return IssueReportURL.versions(
            app: UserDefaultsSyncStateStore.currentBuild,
            verbs: state.lastSyncedManifest()?.version,
            grammar: state.lastSyncedGrammarManifest()?.version,
            furigana: state.lastSyncedFuriganaManifest()?.version
        )
    }

    /// "iOS 26.1 · iPhone17,1" or "macOS 26.0 · Mac15,3".
    static func device() -> String {
        let version = ProcessInfo.processInfo.operatingSystemVersion
        #if os(iOS)
        let system = "iOS", modelKey = "hw.machine"
        #else
        let system = "macOS", modelKey = "hw.model"
        #endif
        let osVersion = version.patchVersion == 0
            ? "\(version.majorVersion).\(version.minorVersion)"
            : "\(version.majorVersion).\(version.minorVersion).\(version.patchVersion)"
        var size = 0
        sysctlbyname(modelKey, nil, &size, nil, 0)
        var buffer = [UInt8](repeating: 0, count: max(size, 1))
        sysctlbyname(modelKey, &buffer, &size, nil, 0)
        let model = String(decoding: buffer.prefix { $0 != 0 }, as: UTF8.self)
        return model.isEmpty ? "\(system) \(osVersion)" : "\(system) \(osVersion) · \(model)"
    }
}

/// What the feedback sheet is opened for: `item` names what is being reported
/// ("Verb: たべる (食べる)"), empty for general feedback.
struct FeedbackRequest: Identifiable, Equatable {
    let id = UUID()
    var item: String
    var kind: FeedbackKind
}

/// Opens the feedback sheet from any view, including a menu or toolbar item that is gone
/// once tapped. `feedbackHost()` provides the real handler; the default does nothing.
struct ReportProblemAction {
    var handler: (FeedbackRequest) -> Void = { _ in }

    func callAsFunction(item: String, kind: FeedbackKind = .wrongData) {
        handler(FeedbackRequest(item: item, kind: kind))
    }
}

private struct ReportProblemKey: EnvironmentKey {
    static let defaultValue = ReportProblemAction()
}

extension EnvironmentValues {
    var reportProblem: ReportProblemAction {
        get { self[ReportProblemKey.self] }
        set { self[ReportProblemKey.self] = newValue }
    }
}

extension View {
    /// Presents the feedback sheet for `reportProblem` calls made below this view. Put it on the
    /// root and on the content of any sheet that shows a report button, because a sheet can't
    /// present over another sheet from the root.
    func feedbackHost() -> some View {
        modifier(FeedbackHost())
    }
}

private struct FeedbackHost: ViewModifier {
    @State private var request: FeedbackRequest?

    func body(content: Content) -> some View {
        content
            .environment(\.reportProblem, ReportProblemAction { request = $0 })
            .sheet(item: $request) { FeedbackSheet(request: $0) }
    }
}

/// "Report a problem" in a page's menu: opens the feedback sheet about `item`.
/// Leave `item` empty for a general report.
struct ReportProblemButton: View {
    let item: String
    @Environment(\.reportProblem) private var reportProblem

    var body: some View {
        Button("Report a problem", systemImage: "exclamationmark.bubble") {
            reportProblem(item: item, kind: item.isEmpty ? .bug : .wrongData)
        }
    }
}

/// The in-app feedback form: what kind of feedback, what happened, and the context the app
/// fills in. Until the feedback service exists it continues on the prefilled GitHub form.
struct FeedbackSheet: View {
    let request: FeedbackRequest

    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @Environment(\.palette) private var palette
    @State private var kind: FeedbackKind
    @State private var message = ""

    private let versions = ReportContext.versions()
    private let device = ReportContext.device()

    init(request: FeedbackRequest) {
        self.request = request
        _kind = State(initialValue: request.kind)
    }

    private var report: FeedbackReport {
        FeedbackReport(kind: kind, message: message, item: request.item, versions: versions, device: device)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    kindChips
                    PaperFieldSection(request.item.isEmpty ? nil : request.item) {
                        PaperField(FeedbackWording.messageLabel(kind), placeholder: FeedbackWording.placeholder(kind),
                                   text: $message, axis: .vertical)
                            .lineLimit(5...12)
                    }
                    contextNote
                }
                .padding(16)
                .frame(maxWidth: 640)
                .frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.interactively)
            .paperBackground()
            .navigationTitle("Send feedback")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Continue", action: send).disabled(!report.isSendable)
                }
            }
        }
    }

    private var kindChips: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("WHAT IS IT ABOUT?")
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.muted)
                .padding(.horizontal, 4)
                .accessibilityAddTraits(.isHeader)
            WrappingFlowLayout(spacing: 8) {
                ForEach(FeedbackKind.allCases) { option in
                    Button { kind = option } label: {
                        FilterChip(FeedbackWording.title(option), isOn: kind == option)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private var contextNote: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Sent with: \(versions) · \(device)")
            Text("Continue opens a GitHub form with this filled in. Check it there and submit.")
        }
        .font(.footnote)
        .foregroundStyle(palette.muted)
        .padding(.horizontal, 4)
    }

    private func send() {
        openURL(IssueReportURL.report(report))
        dismiss()
    }
}

/// The feedback sheet's words for each kind.
enum FeedbackWording {
    static func title(_ kind: FeedbackKind) -> String {
        switch kind {
        case .wrongData: "Wrong content"
        case .bug: "Something broke"
        case .idea: "An idea"
        case .other: "Something else"
        }
    }

    static func messageLabel(_ kind: FeedbackKind) -> String {
        switch kind {
        case .wrongData: "What is wrong, and what should it be?"
        case .bug: "What happened, and what did you expect?"
        case .idea: "What would you like the app to do?"
        case .other: "Your feedback"
        }
    }

    static func placeholder(_ kind: FeedbackKind) -> String {
        switch kind {
        case .wrongData: "e.g. The polite past of 行く shows いきした. It should be いきました."
        case .bug: "e.g. The quiz closed when I turned my phone."
        case .idea: "e.g. A quiz on just the te-form."
        case .other: "Anything you'd like to tell us"
        }
    }
}

/// Settings' Feedback section: a general report or idea, not tied to one page.
struct FeedbackSection: View {
    @Environment(\.reportProblem) private var reportProblem

    var body: some View {
        Section {
            Button("Send feedback", systemImage: "envelope") {
                reportProblem(item: "", kind: .idea)
            }
        } header: {
            Text("Feedback")
        } footer: {
            Text("Spotted a wrong conjugation, a bug or have an idea? Tell us. Each page's menu also has Report a problem, which says which verb or lesson you were on.")
        }
        .paperRow()
    }
}
