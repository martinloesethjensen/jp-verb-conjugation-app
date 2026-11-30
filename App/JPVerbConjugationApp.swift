import SwiftUI
import SwiftData
import WidgetKit
import UserNotifications
import os
import VerbKit

@main
struct JPVerbConjugationApp: App {
    @State private var networkMonitor: NetworkMonitor
    @State private var verbStore: VerbStore
    @State private var furiganaStore: FuriganaStore
    @State private var wordsStore: WordsStore
    @State private var countersStore: CountersStore
    @State private var formCatalogueStore: FormCatalogueStore
    @State private var kanjiStore: KanjiStore
    @State private var courseCatalogue: CourseCatalogueStore
    @State private var dataSyncStatus: DataSyncStatus
    @State private var quizHistory: QuizHistoryStore
    @State private var quizSessions = QuizSessionStore()
    @State private var wordBank: WordBankStore
    @State private var wordBankTransfer: WordBankTransferHub
    @State private var courseStore = CourseStore(defaults: .appGroup)
    @AppStorage(LevelSettings.defaultsKey, store: .appGroup) private var hiddenLevelsRaw = ""

    /// Whether this launch shows the first-run flow (a new install that has not finished it).
    private let firstRun: Bool

    init() {
        // First, before any store installs bundled data (which would look like an existing install).
        firstRun = OnboardingProgress.begin(appGroup: .appGroup, standard: .standard)
        // Before any scene: migrates the old Appearance setting into the theme keys that
        // `themedRoot()` reads, so a dark-mode user never sees a light first frame.
        _ = ThemeChoice.load(from: .appGroup)
        UNUserNotificationCenter.current().delegate = ReminderRouter.shared
        let container = Self.makeModelContainer()
        let context = ModelContext(container)
        let fetcher = GitHubVerbFetcher.githubMain()
        let syncState = UserDefaultsSyncStateStore()
        let monitor = NetworkMonitor()
        let status = DataSyncStatus()
        _networkMonitor = State(initialValue: monitor)
        // Each data file also ships in the app; a store installs its copy when it is newer than anything
        // this device has, so a first launch with no network still has everything.
        let verbs = VerbStore(
            syncService: VerbSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataVerbPersisting(modelContext: context),
            networkMonitor: monitor,
            grammarSyncService: GrammarSyncService(fetcher: fetcher, syncState: syncState),
            grammarPersisting: SwiftDataGrammarPersisting(modelContext: context),
            syncStatus: status,
            bundledVerbs: BundledData<VerbDataFile>.load(named: "verbs"),
            bundledGrammar: BundledData<GrammarDataFile>.load(named: "grammar")
        )
        let furigana = FuriganaStore(
            syncService: FuriganaSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataFuriganaPersisting(modelContext: context),
            syncStatus: status,
            bundled: BundledData<FuriganaDataFile>.load(named: "furigana")
        )
        let words = WordsStore(
            syncService: WordsSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataWordsPersisting(modelContext: context),
            syncStatus: status,
            bundled: BundledData<WordsDataFile>.load(named: "words")
        )
        let counters = CountersStore(
            syncService: CountersSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataCountersPersisting(modelContext: context),
            syncStatus: status,
            bundled: BundledData<CountersDataFile>.load(named: "counters")
        )
        // The form catalogue the quiz reads: bundled, or the cached synced one when newer.
        // Loaded here, before any screen can read it; synced at launch with the enhancements.
        let forms = FormCatalogueStore(
            syncService: FormsSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataFormCataloguePersisting(modelContext: context),
            syncStatus: status
        )
        forms.loadCached()
        // Stroke order, readings and meanings for the kanji sheet: bundled, or the cached synced
        // copy when newer. Decoded off the main actor when it starts, after the other data.
        let kanji = KanjiStore(
            syncService: KanjiSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataKanjiPersisting(modelContext: context),
            syncStatus: status
        )
        // Courses written by reviewers, for My course's picker (step 8 of the review site).
        let catalogue = CourseCatalogueStore(
            syncService: CoursesSyncService(fetcher: fetcher, syncState: syncState),
            persisting: SwiftDataCoursesPersisting(modelContext: context),
            syncStatus: status,
            bundled: BundledData<CoursesDataFile>.load(named: "courses"),
            isOnline: { monitor.isConnected }
        )
        // Install every bundled copy now, before any network await, so a slow or captive connection cannot
        // hold the shipped data back behind a sync that may take a minute to time out.
        verbs.installBundled()
        furigana.installBundled()
        words.installBundled()
        counters.installBundled()
        catalogue.installBundled()
        // Courses show in the picker at once; their sync waits its turn in the enhancement chain.
        catalogue.loadCached()
        // Settings' Refresh data: same order as launch, verbs (and grammar) first.
        status.refreshHandler = {
            await verbs.refresh()
            await forms.refresh()
            await furigana.refresh()
            await words.refresh()
            await counters.refresh()
            await kanji.refresh()
            await catalogue.refresh()
        }
        _verbStore = State(initialValue: verbs)
        _furiganaStore = State(initialValue: furigana)
        _wordsStore = State(initialValue: words)
        _countersStore = State(initialValue: counters)
        _formCatalogueStore = State(initialValue: forms)
        _kanjiStore = State(initialValue: kanji)
        _courseCatalogue = State(initialValue: catalogue)
        _dataSyncStatus = State(initialValue: status)
        _quizHistory = State(initialValue: QuizHistoryStore(
            persisting: SwiftDataQuizHistoryPersisting(modelContext: context)
        ))
        let wordBankStore = WordBankStore(persisting: SwiftDataWordBankPersisting(modelContext: context))
        _wordBank = State(initialValue: wordBankStore)
        _wordBankTransfer = State(initialValue: WordBankTransferHub(store: wordBankStore))
    }

    var body: some Scene {
        WindowGroup {
            RootView(showsOnboarding: firstRun)
                .environment(verbStore)
                .environment(furiganaStore)
                .environment(wordsStore)
                .environment(countersStore)
                .environment(formCatalogueStore)
                .environment(kanjiStore)
                .environment(courseCatalogue)
                .environment(dataSyncStatus)
                .environment(quizHistory)
                .environment(quizSessions)
                .environment(wordBank)
                .environment(wordBankTransfer)
                .environment(courseStore)
                .task {
                    networkMonitor.start()
                    await verbStore.start()
                }
                // Any change to the verb data (first sync, Try Again, network-return retry,
                // a later update) refreshes the widgets.
                .onChange(of: verbStore.verbs) {
                    WidgetCenter.shared.reloadAllTimelines()
                }
                .onChange(of: verbStore.grammarPoints) {
                    WidgetCenter.shared.reloadAllTimelines()
                }
                .onChange(of: countersStore.counters) {
                    WidgetCenter.shared.reloadAllTimelines()
                }
                .onChange(of: hiddenLevelsRaw) {
                    WidgetCenter.shared.reloadAllTimelines()
                }
                .task {
                    // The form catalogue that describes the verbs; the bundled copy until then.
                    await formCatalogueStore.start()
                    // Independent of the verb sync: furigana is an enhancement.
                    await furiganaStore.start()
                    // Also an enhancement: the grammar building blocks' adjectives and nouns.
                    await wordsStore.start()
                    // Also an enhancement: the Counters tab.
                    await countersStore.start()
                    // Also an enhancement: the kanji stroke-order sheet.
                    await kanjiStore.start()
                    // Also an enhancement: courses by reviewers for My course.
                    await courseCatalogue.start()
                }
        }
        #if os(macOS)
        Settings {
            NavigationStack {
                SettingsView()
            }
            // The Settings window is its own scene, so it needs the theme's palette too.
            .themedRoot()
            .environment(verbStore)
            .environment(dataSyncStatus)
            .environment(quizHistory)
            .environment(wordBank)
            .environment(wordBankTransfer)
            .environment(courseStore)
            .environment(wordsStore)
            .environment(countersStore)
            .environment(courseCatalogue)
        }
        #endif
    }

    /// Falls back to an in-memory (non-persistent) store rather than
    /// crashing if the App Group container is unavailable — this can
    /// only happen from a signing/entitlement misconfiguration, which is
    /// a dev-time bug per the spec, not a scenario to build recovery UI
    /// for. One log line is enough. If even the in-memory store can't be
    /// created there is nothing left to run on, so that still stops the app.
    private static func makeModelContainer() -> ModelContainer {
        do {
            return try VerbModelContainer.make()
        } catch {
            Logger(subsystem: "dev.martinloeseth.jpverbconjugation", category: "persistence")
                .error("VerbModelContainer.make() failed (\(error, privacy: .private)); falling back to an in-memory store. Check the App Group entitlement and DEVELOPMENT_TEAM in project.yml.")
            do {
                return try VerbModelContainer.makeInMemory()
            } catch {
                fatalError("Could not create even an in-memory model container: \(error)")
            }
        }
    }
}
