import SwiftUI
import CoreSpotlight
import VerbKit

struct RootView: View {
    @Environment(VerbStore.self) private var verbStore
    @Environment(FuriganaStore.self) private var furiganaStore
    @Environment(QuizHistoryStore.self) private var quizHistory
    @Environment(WordsStore.self) private var wordsStore
    @Environment(CountersStore.self) private var countersStore
    @Environment(DataSyncStatus.self) private var dataSyncStatus
    @Environment(FormCatalogueStore.self) private var formCatalogueStore
    @AppStorage("quizQuestionCount", store: .appGroup) private var quizQuestionCount = 10
    @AppStorage(FuriganaSetting.defaultsKey, store: .appGroup) private var showFurigana = true
    @AppStorage(ReminderScheduler.enabledKey, store: .appGroup) private var reminderEnabled = false
    @AppStorage(ReminderScheduler.minutesKey, store: .appGroup) private var reminderMinutes = ReminderScheduler.defaultMinutes
    @AppStorage(ReminderScheduler.reviewEnabledKey, store: .appGroup) private var reviewReminder = false
    @AppStorage(ReminderScheduler.reviewMinutesKey, store: .appGroup) private var reviewMinutes = StudyReminderSettings.reviewDefaultMinutes
    @AppStorage(ReminderScheduler.streakEnabledKey, store: .appGroup) private var streakReminder = false
    @AppStorage(ReminderScheduler.streakMinutesKey, store: .appGroup) private var streakMinutes = StudyReminderSettings.streakDefaultMinutes
    @AppStorage(LevelSettings.defaultsKey, store: .appGroup) private var hiddenLevelsRaw = ""
    @Environment(\.scenePhase) private var scenePhase
    @State private var reminderRouter = ReminderRouter.shared
    /// The first-frame hand-off from the launch screen, once per cold launch (iOS).
    @State private var showsLaunchHandoff = true
    /// The first-run flow, on a new install only (`OnboardingProgress.begin` at launch).
    @State private var onboarding: Bool

    init(showsOnboarding: Bool = false) {
        _onboarding = State(initialValue: showsOnboarding)
    }
    /// "What form is this?" (#110): its index is built here once the verbs are in, not per lookup.
    @State private var formLookup = FormLookupStore()
    @State private var selection: Verb?
    /// The verb the Examples sheet shows. Its own state, not `selection`, so a link that selects
    /// another verb can't swap the sheet's content while it closes (#12).
    @State private var examplesVerb: Verb?
    @State private var showingSettings = false
    @State private var showingGuide = false
    @State private var showingProgress = false
    @State private var quiz: QuizLaunch?
    @State private var topicSheetVerbs: [Verb]?
    @State private var pendingQuiz: QuizLaunch?
    @State private var connectionQuestions: [ConnectionQuestion]?
    @State private var pendingConnections: [ConnectionQuestion]?
    @State private var spotQuestions: [SpotMistakeQuestion]?
    @State private var pendingSpot: [SpotMistakeQuestion]?
    @State private var particleQuestions: [ParticleQuestion]?
    @State private var pendingParticles: [ParticleQuestion]?
    @State private var verbPairQuestions: [VerbPairQuestion]?
    @State private var pendingVerbPairs: [VerbPairQuestion]?
    @State private var incomingRoute: Route?
    /// A link that arrived during a quiz, waiting for "Leave the quiz?" to be answered.
    @State private var linkLeavingQuiz: URL?
    /// Counts the links that opened something; sheets elsewhere close on it (`dismissOnLink`).
    @State private var linkArrivals = 0
    @Environment(WordBankTransferHub.self) private var wordBankTransfer
    @Environment(QuizSessionStore.self) private var quizSessions

    /// What a link opens: a verb or lesson page, or a quiz (from Siri and Shortcuts).
    /// During a quiz it asks first, unless `confirmed`; a verb quiz left this way can be resumed.
    private func open(_ url: URL, confirmed: Bool = false) {
        // A .wordbank file from Files, AirDrop or Mail: show what importing it would do.
        if url.isFileURL, url.pathExtension.lowercased() == "wordbank" {
            showingSettings = false
            wordBankTransfer.pendingImport = WordBankImportRequest(url: url)
            return
        }
        let quizLink = QuizLink(url: url)
        // A link from outside the app must not dismiss anything for a page that doesn't exist.
        let route = Route(url: url).flatMap { route in
            route.resolve(
                verbs: verbStore.verbs, grammarPoints: verbStore.grammarPoints,
                counters: countersStore.counters, groups: countersStore.groups
            ) == nil ? nil : route
        }
        guard quizLink != nil || route != nil else { return }
        if !confirmed && (quiz != nil || connectionQuestions != nil || spotQuestions != nil || particleQuestions != nil
            || verbPairQuestions != nil) {
            linkLeavingQuiz = url
            return
        }
        // A quiz cover closing in this same update would swallow a sheet opened now.
        let quizWasShowing = quiz != nil || connectionQuestions != nil || spotQuestions != nil
            || particleQuestions != nil || verbPairQuestions != nil
        // Anything presented over the list would hide the page the link opens.
        examplesVerb = nil
        showingSettings = false
        showingGuide = false
        showingProgress = false
        topicSheetVerbs = nil
        pendingQuiz = nil
        quiz = nil
        connectionQuestions = nil
        pendingConnections = nil
        spotQuestions = nil
        pendingSpot = nil
        particleQuestions = nil
        pendingParticles = nil
        verbPairQuestions = nil
        pendingVerbPairs = nil
        linkArrivals += 1
        if let quizLink, quizLink.weakSpots {
            // The Review reminder: a Weak spots quiz, or the topic sheet when none are left.
            let verbs = verbStore.verbs.visible(in: LevelSettings.load())
            let questions = questions(for: .weakSpots, verbs: verbs)
            if questions.isEmpty {
                if quizWasShowing {
                    // Open the topic sheet once the quiz cover has finished closing.
                    Task { @MainActor in
                        try? await Task.sleep(for: .milliseconds(600))
                        topicSheetVerbs = verbs
                    }
                } else {
                    topicSheetVerbs = verbs
                }
            } else {
                quiz = QuizLaunch(questions: questions, topic: .weakSpots)
            }
        } else if let quizLink {
            let verbs = verbStore.verbs.visible(in: LevelSettings.load())
            let topics = quizLink.topic.map { Set([$0]) } ?? Set(QuizTopic.allCases)
            let questions = buildQuestions(verbs: verbs, topics: topics, count: quizQuestionCount, kinds: QuizQuestionKind.verbKinds)
            if !questions.isEmpty { quiz = QuizLaunch(questions: questions, topic: QuizSessionTopic(topics: topics)) }
        } else {
            incomingRoute = route
        }
    }

    var body: some View {
        Group {
            if onboarding {
                OnboardingView(
                    firstVerb: verbStore.verbs.first { $0.id == "たべる" },
                    datasets: [verbStore.verbs.levels(), verbStore.grammarPoints.levels()]
                ) { route in
                    withAnimation(.smooth) { onboarding = false }
                    incomingRoute = route
                }
            } else if verbStore.hasLocalData {
                MainTabView(verbSelection: $selection, incomingRoute: $incomingRoute, onSettings: { showingSettings = true }) {
                    verbsTab
                }
            } else {
                DataLoadingView(state: verbStore.firstLaunchState) {
                    Task { await verbStore.retryFirstLaunch() }
                }
            }
        }
        .onOpenURL { open($0) }
        // `initial`: a tap that launched the app can arrive before this view exists.
        .onChange(of: reminderRouter.pendingURL, initial: true) { _, url in
            guard let url else { return }
            reminderRouter.pendingURL = nil
            open(url)
        }
        // Keep the next days of reminders current: the picks depend on the verbs, the levels and
        // the quiz history (weak spots, streak, whether today is practised).
        .task(id: ReminderRefresh(
            verbs: verbStore.verbs, enabled: reminderEnabled, minutes: reminderMinutes, hiddenLevels: hiddenLevelsRaw,
            study: StudyReminderSettings(
                reviewEnabled: reviewReminder, reviewMinutes: reviewMinutes,
                streakEnabled: streakReminder, streakMinutes: streakMinutes
            ),
            answers: quizHistory.attempts.count, phase: scenePhase == .active
        )) {
            guard scenePhase == .active else { return }
            await ReminderScheduler.refresh(verbs: verbStore.verbs, attempts: quizHistory.attempts)
        }
        .onContinueUserActivity(CSSearchableItemActionType) { activity in
            if let url = SpotlightIndexer.url(from: activity) { open(url) }
        }
        // Keep Spotlight in step with the data (replaces the whole index, so only when ids change).
        .task(id: verbStore.verbs.map(\.id) + verbStore.grammarPoints.map(\.id)
            + countersStore.counters.map(\.id) + countersStore.groups.map(\.id)) {
            await SpotlightIndexer.index(
                verbs: verbStore.verbs, grammarPoints: verbStore.grammarPoints,
                counters: countersStore.counters, groups: countersStore.groups
            )
        }
        .sheet(isPresented: $showingSettings) {
            NavigationStack {
                SettingsView()
                    .toolbar {
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Done") { showingSettings = false }
                        }
                    }
            }
        }
        // Rebuilds only when the verb data's or the form catalogue's version changes (FormIndexCache).
        .onChange(of: verbStore.verbs, initial: true) { updateFormLookup() }
        .onChange(of: formCatalogueStore.catalogue.version) { updateFormLookup() }
        .environment(formLookup)
        .environment(\.linkArrivals, linkArrivals)
        .environment(\.furiganaEnabled, showFurigana)
        .environment(\.furiganaDictionary, furiganaStore.dictionary)
        #if os(iOS)
        .overlay {
            if showsLaunchHandoff {
                LaunchHandoff { showsLaunchHandoff = false }
            }
        }
        #endif
        // Report a problem from any page; Settings and the review-status sheet host their own.
        .feedbackHost()
        // Outermost, so the Settings sheet and every other presentation get the palette too.
        .themedRoot()
    }

    /// The Verbs experience, including the sheets and quiz presentation chained
    /// onto it, so `MainTabView` can host it as one tab. The Settings sheet lives
    /// on the root instead, so the Grammar tab can open it too.
    @ViewBuilder
    private var verbsTab: some View {
        NavigationSplitView {
            VerbListView(
                selection: $selection,
                showGuide: $showingGuide,
                onProgress: { showingProgress = true },
                onRandomQuiz: { topicSheetVerbs = verbStore.verbs.visible(in: LevelSettings.load()) },
                onSettings: { showingSettings = true }
            )
        } detail: {
            if let selection {
                VerbDetailView(
                    verb: selection,
                    onExamples: { examplesVerb = selection },
                    onQuiz: { topicSheetVerbs = [selection] }
                )
            } else {
                PaperEmptyState("Select a Verb").emptyDetailPage()
            }
        }
        .sheet(item: $examplesVerb) { verb in
            ExamplesView(verb: verb)
        }
        .sheet(isPresented: $showingProgress) { QuizProgressView() }
        .sheet(isPresented: topicSheetBinding, onDismiss: {
            if let pendingQuiz {
                quiz = pendingQuiz
                self.pendingQuiz = nil
            }
            if let pendingConnections {
                connectionQuestions = pendingConnections
                self.pendingConnections = nil
            }
            if let pendingSpot {
                spotQuestions = pendingSpot
                self.pendingSpot = nil
            }
            if let pendingParticles {
                particleQuestions = pendingParticles
                self.pendingParticles = nil
            }
            if let pendingVerbPairs {
                verbPairQuestions = pendingVerbPairs
                self.pendingVerbPairs = nil
            }
        }) {
            if let topicSheetVerbs {
                QuizTopicSheet(
                    verbs: topicSheetVerbs,
                    connectionPatterns: verbStore.grammarPoints.visible(in: LevelSettings.load()).filter(\.hasConnections).count,
                    spotMistakeQuestions: spotMistakeQuestions(count: .max).count,
                    particleQuestions: particleQuiz(count: .max).count,
                    verbPairQuestions: verbPairQuiz(count: .max).count,
                    weakSpotCount: { weakPairs(in: $0).count },
                    resumable: quizSessions.resumable(verbs: verbStore.verbs) == nil ? nil : quizSessions.session,
                    onResume: resumeQuiz,
                    onStart: { verbs, selection in
                        if case .verbPairs = selection {
                            let built = verbPairQuiz(count: quizQuestionCount)
                            pendingVerbPairs = built.isEmpty ? nil : built
                        } else if case .particles = selection {
                            let built = particleQuiz(count: quizQuestionCount)
                            pendingParticles = built.isEmpty ? nil : built
                        } else if case .spotMistake = selection {
                            let built = spotMistakeQuestions(count: quizQuestionCount)
                            pendingSpot = built.isEmpty ? nil : built
                        } else if case .connections = selection {
                            let levels = LevelSettings.load()
                            let built = buildConnectionQuestions(
                                points: verbStore.grammarPoints.visible(in: levels), verbs: verbs,
                                words: wordsStore.words.visible(in: levels), count: quizQuestionCount
                            )
                            pendingConnections = built.isEmpty ? nil : built
                        } else {
                            let questions = questions(for: selection, verbs: verbs)
                            pendingQuiz = questions.isEmpty ? nil : QuizLaunch(questions: questions, topic: QuizSessionTopic(selection))
                        }
                        self.topicSheetVerbs = nil
                    },
                    onCancel: { self.topicSheetVerbs = nil }
                )
            }
        }
        #if os(iOS)
        .fullScreenCover(isPresented: quizPresentationBinding) {
            if let quiz { quizScreen(quiz) }
        }
        .fullScreenCover(isPresented: connectionPresentationBinding) {
            if let connectionQuestions { connectionScreen(connectionQuestions) }
        }
        .fullScreenCover(isPresented: spotPresentationBinding) {
            if let spotQuestions { spotScreen(spotQuestions) }
        }
        .fullScreenCover(isPresented: particlePresentationBinding) {
            if let particleQuestions { particleScreen(particleQuestions) }
        }
        .fullScreenCover(isPresented: verbPairPresentationBinding) {
            if let verbPairQuestions { verbPairScreen(verbPairQuestions) }
        }
        #else
        .sheet(isPresented: quizPresentationBinding) {
            if let quiz {
                quizScreen(quiz)
                    .frame(minWidth: 560, minHeight: 640)
            }
        }
        .sheet(isPresented: connectionPresentationBinding) {
            if let connectionQuestions {
                connectionScreen(connectionQuestions)
                    .frame(minWidth: 560, minHeight: 640)
            }
        }
        .sheet(isPresented: spotPresentationBinding) {
            if let spotQuestions {
                spotScreen(spotQuestions)
                    .frame(minWidth: 560, minHeight: 640)
            }
        }
        .sheet(isPresented: particlePresentationBinding) {
            if let particleQuestions {
                particleScreen(particleQuestions)
                    .frame(minWidth: 560, minHeight: 640)
            }
        }
        .sheet(isPresented: verbPairPresentationBinding) {
            if let verbPairQuestions {
                verbPairScreen(verbPairQuestions)
                    .frame(minWidth: 560, minHeight: 640)
            }
        }
        #endif
        // A saved quiz whose verbs or forms have since changed can't be resumed.
        .onChange(of: verbStore.verbs, initial: true) {
            quizSessions.discardIfStale(verbs: verbStore.verbs)
        }
    }

    private func quizScreen(_ launch: QuizLaunch) -> some View {
        QuizView(
            questions: launch.questions, progress: launch.progress, topic: launch.topic,
            recorder: { quizHistory.record($0) }, onDone: { quiz = nil }
        )
        // A quiz link during a quiz replaces it: a new identity gives the new quiz fresh state.
        .id(launch.id)
        // On the quiz itself: a cover can't show an alert presented from beneath it.
        .alert("Leave the quiz?", isPresented: leavingQuizBinding) {
            leaveQuizButtons
        } message: {
            Text("Your place is saved. Pick it up again with Resume from the quiz button.")
        }
    }

    private func connectionScreen(_ questions: [ConnectionQuestion]) -> some View {
        ConnectionQuizView(questions: questions, recorder: { quizHistory.record($0) },
                           onDone: { connectionQuestions = nil })
            .alert("Leave the quiz?", isPresented: leavingQuizBinding) {
                leaveQuizButtons
            } message: {
                Text("This quiz ends here. The answers you have given are kept in your progress.")
            }
    }

    private func spotScreen(_ questions: [SpotMistakeQuestion]) -> some View {
        SpotMistakeQuizView(questions: questions, recorder: { quizHistory.record($0) },
                            onDone: { spotQuestions = nil })
            .alert("Leave the quiz?", isPresented: leavingQuizBinding) {
                leaveQuizButtons
            } message: {
                Text("This quiz ends here. The answers you have given are kept in your progress.")
            }
    }

    private func particleScreen(_ questions: [ParticleQuestion]) -> some View {
        ParticleQuizView(questions: questions, recorder: { quizHistory.record($0) },
                         onDone: { particleQuestions = nil })
            .alert("Leave the quiz?", isPresented: leavingQuizBinding) {
                leaveQuizButtons
            } message: {
                Text("This quiz ends here. The answers you have given are kept in your progress.")
            }
    }

    private func verbPairScreen(_ questions: [VerbPairQuestion]) -> some View {
        VerbPairQuizView(questions: questions, recorder: { quizHistory.record($0) },
                         onDone: { verbPairQuestions = nil })
            .alert("Leave the quiz?", isPresented: leavingQuizBinding) {
                leaveQuizButtons
            } message: {
                Text("This quiz ends here. The answers you have given are kept in your progress.")
            }
    }

    /// Verb pair questions from the transitive/intransitive pairs the level settings show.
    private func verbPairQuiz(count: Int) -> [VerbPairQuestion] {
        buildVerbPairQuestions(verbs: verbStore.verbs, levels: LevelSettings.load(), count: count)
    }

    /// Particle questions from the marked blanks of the lessons and verbs the level settings show.
    private func particleQuiz(count: Int) -> [ParticleQuestion] {
        buildParticleQuestions(
            grammar: verbStore.grammarPoints, verbs: verbStore.verbs, levels: LevelSettings.load(), count: count
        )
    }

    /// Spot the mistake questions for the levels the user has switched on, as Common mistakes shows them.
    private func spotMistakeQuestions(count: Int) -> [SpotMistakeQuestion] {
        buildSpotMistakeQuestions(
            mistakes: CommonMistakes.build(grammar: verbStore.grammarPoints, counters: countersStore.counters),
            counters: countersStore.counters, levels: LevelSettings.load(), count: count
        )
    }

    @ViewBuilder
    private var leaveQuizButtons: some View {
        Button("Leave") {
            guard let url = linkLeavingQuiz else { return }
            linkLeavingQuiz = nil
            open(url, confirmed: true)
        }
        Button("Keep Practising", role: .cancel) {}
    }

    /// Picks up the saved quiz, if it still fits the data.
    private func resumeQuiz() {
        if let saved = quizSessions.session, let resumable = quizSessions.resumable(verbs: verbStore.verbs) {
            pendingQuiz = QuizLaunch(questions: resumable.questions, progress: resumable.progress, topic: saved.topic)
        }
        topicSheetVerbs = nil
    }

    /// The ranked weak (verb, form) pairs among `verbs`, skipping any whose verb or form no longer exists.
    private func weakPairs(in verbs: [Verb]) -> [(verb: Verb, form: QuizForm)] {
        let verbsByID = Dictionary(verbs.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let formsByID = Dictionary(QuizForm.all.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        return QuizProgress(attempts: quizHistory.attempts)
            .weakPairs(among: Set(verbs.map(\.id)))
            .compactMap { weak in
                guard let verb = verbsByID[weak.verb], let form = formsByID[weak.formID] else { return nil }
                return (verb, form)
            }
    }

    private func questions(for selection: QuizSelection, verbs: [Verb]) -> [QuizQuestion] {
        switch selection {
        case .topics(let topics):
            return buildQuestions(verbs: verbs, topics: topics, count: quizQuestionCount, kinds: QuizQuestionKind.verbKinds)
        case .weakSpots:
            // Takes the first N buildable pairs in rank order, then shuffles the quiz.
            return buildQuestions(pairs: weakPairs(in: verbs), among: verbs, count: quizQuestionCount, kinds: QuizQuestionKind.verbKinds).shuffled()
        case .connections, .spotMistake, .particles, .verbPairs:
            return []  // started from onStart instead
        }
    }

    private func updateFormLookup() {
        let catalogue = formCatalogueStore.catalogue
        formLookup.update(
            verbs: verbStore.verbs, verbsVersion: dataSyncStatus.status(for: .verbs).version,
            catalogue: catalogue, catalogueVersion: catalogue.version
        )
    }

    private var topicSheetBinding: Binding<Bool> {
        Binding(
            get: { topicSheetVerbs != nil },
            set: { isPresented in if !isPresented { topicSheetVerbs = nil } }
        )
    }

    private var connectionPresentationBinding: Binding<Bool> {
        Binding(
            get: { connectionQuestions != nil },
            set: { isPresented in if !isPresented { connectionQuestions = nil } }
        )
    }

    private var verbPairPresentationBinding: Binding<Bool> {
        Binding(
            get: { verbPairQuestions != nil },
            set: { isPresented in if !isPresented { verbPairQuestions = nil } }
        )
    }

    private var particlePresentationBinding: Binding<Bool> {
        Binding(
            get: { particleQuestions != nil },
            set: { isPresented in if !isPresented { particleQuestions = nil } }
        )
    }

    private var spotPresentationBinding: Binding<Bool> {
        Binding(
            get: { spotQuestions != nil },
            set: { isPresented in if !isPresented { spotQuestions = nil } }
        )
    }

    private var quizPresentationBinding: Binding<Bool> {
        Binding(
            get: { quiz != nil },
            set: { isPresented in if !isPresented { quiz = nil } }
        )
    }

    private var leavingQuizBinding: Binding<Bool> {
        Binding(
            get: { linkLeavingQuiz != nil },
            set: { isPresented in if !isPresented { linkLeavingQuiz = nil } }
        )
    }
}

/// A verb quiz to present: new, or resumed from a saved `QuizSession` with its progress.
private struct QuizLaunch {
    let id = UUID()
    var questions: [QuizQuestion]
    var progress: QuizProgressState?
    var topic: QuizSessionTopic
}

/// Everything that changes which reminders should exist; `.task(id:)` reruns when it changes.
private struct ReminderRefresh: Equatable {
    var verbs: [Verb]
    var enabled: Bool
    var minutes: Int
    var hiddenLevels: String
    var study: StudyReminderSettings
    var answers: Int
    var phase: Bool
}
