import SwiftUI
import VerbKit
import WidgetKit
import UserNotifications

struct SettingsView: View {
    @Environment(VerbStore.self) private var verbStore
    @Environment(QuizHistoryStore.self) private var quizHistory
    @State private var confirmingReset = false
    @AppStorage(ThemeChoice.themeKey, store: .appGroup) private var themeRaw = ThemeID.light.rawValue
    @AppStorage(ThemeChoice.appearanceKey, store: .appGroup) private var themeAppearanceRaw = AppearanceSetting.automatic.rawValue
    @AppStorage(ThemeChoice.seasonalKey, store: .appGroup) private var seasonalThemes = false
    @Environment(\.colorScheme) private var colorScheme
    @AppStorage("quizQuestionCount", store: .appGroup) private var quizQuestionCount = 10
    @AppStorage(FuriganaSetting.defaultsKey, store: .appGroup) private var showFurigana = true
    @AppStorage("speechSpeed", store: .appGroup) private var speechSpeedRaw = SpeechSpeed.normal.rawValue
    @AppStorage(Speaker.voiceDefaultsKey, store: .appGroup) private var speechVoiceID = ""
    @AppStorage(QuizSound.defaultsKey, store: .appGroup) private var speakQuizAnswers = true
    @AppStorage(WordBankSuggestions.enabledKey, store: .appGroup) private var wordBankSuggestions = true
    @AppStorage(LevelSettings.defaultsKey, store: .appGroup) private var hiddenLevelsRaw = ""
    @AppStorage(ReminderScheduler.enabledKey, store: .appGroup) private var reminderEnabled = false
    @AppStorage(ReminderScheduler.minutesKey, store: .appGroup) private var reminderMinutes = ReminderScheduler.defaultMinutes
    @AppStorage(ReminderScheduler.reviewEnabledKey, store: .appGroup) private var reviewReminder = false
    @AppStorage(ReminderScheduler.reviewMinutesKey, store: .appGroup) private var reviewMinutes = StudyReminderSettings.reviewDefaultMinutes
    @AppStorage(ReminderScheduler.streakEnabledKey, store: .appGroup) private var streakReminder = false
    @AppStorage(ReminderScheduler.streakMinutesKey, store: .appGroup) private var streakMinutes = StudyReminderSettings.streakDefaultMinutes
    @State private var reminderDenied = false
    @State private var showingBackups = false

    /// A reminder switch: turning it on asks for notification permission first and stays off
    /// when it is denied (the footer then says how to allow it).
    private func reminderToggle(_ value: Binding<Bool>) -> Binding<Bool> {
        Binding(
            get: { value.wrappedValue },
            set: { on in
                guard on else { value.wrappedValue = false; return }
                Task {
                    let allowed = await ReminderScheduler.requestAuthorization()
                    reminderDenied = !allowed
                    value.wrappedValue = allowed
                }
            }
        )
    }

    /// A reminder time stored as minutes after midnight.
    private func reminderTime(_ minutes: Binding<Int>) -> Binding<Date> {
        Binding(
            get: {
                let clamped = DailyReminder.clampedMinutes(minutes.wrappedValue)
                return Calendar.current.date(bySettingHour: clamped / 60, minute: clamped % 60, second: 0, of: .now) ?? .now
            },
            set: { date in
                let parts = Calendar.current.dateComponents([.hour, .minute], from: date)
                minutes.wrappedValue = (parts.hour ?? 9) * 60 + (parts.minute ?? 0)
            }
        )
    }

    /// The levels present in the verb and grammar data, N5 first.
    private var availableLevels: [JLPTLevel] {
        Set(verbStore.verbs.levels()).union(verbStore.grammarPoints.levels()).sorted()
    }

    private func visibleBinding(for level: JLPTLevel) -> Binding<Bool> {
        Binding(
            get: { LevelSettings(rawValue: hiddenLevelsRaw).isVisible(level) },
            set: { visible in
                var settings = LevelSettings(rawValue: hiddenLevelsRaw)
                if visible { settings.hidden.remove(level) } else { settings.hidden.insert(level) }
                hiddenLevelsRaw = settings.rawValue
            }
        )
    }

    #if os(macOS)
    private let settingsApp = "System Settings"
    #else
    private let settingsApp = "iOS Settings"
    #endif

    private var audioFooter: String {
        let download = "Download voices in \(settingsApp) > Accessibility > Spoken Content"
        if Speaker.hasRecordedAudio {
            return "Automatic plays recorded audio where there is some and the best installed voice for anything else. Pick a voice to use it for everything. \(download)."
        }
        if Speaker.shared.hasJapaneseVoice {
            return "Enhanced and Premium voices sound much more natural. \(download), then pick one here."
        }
        return "No Japanese voice is installed, so audio is unavailable. \(download)."
    }

    private var themeChoice: ThemeChoice {
        ThemeChoice(
            theme: ThemeID(rawValue: themeRaw) ?? .light,
            appearance: AppearanceSetting(rawValue: themeAppearanceRaw) ?? .automatic,
            seasonal: seasonalThemes
        )
    }

    private let questionCountOptions = [5, 10, 15, 20, 30]

    var body: some View {
        Form {
            Section("Appearance") {
                NavigationLink {
                    ThemePickerView()
                } label: {
                    LabeledContent("Theme", value: themeChoice.effectiveTheme(on: .now)
                        .displayName(isDark: themeChoice.isDark(systemIsDark: colorScheme == .dark)))
                }
            }
            .paperRow()
            Section("Reading") {
                Toggle("Show furigana", isOn: $showFurigana)
                    .paperSwitch()
            }
            .paperRow()
            if !availableLevels.isEmpty {
                let settings = LevelSettings(rawValue: hiddenLevelsRaw)
                let datasets = [verbStore.verbs.levels(), verbStore.grammarPoints.levels()]
                Section {
                    ForEach(availableLevels, id: \.self) { level in
                        Toggle(level.displayName, isOn: visibleBinding(for: level))
                            .disabled(settings.isVisible(level) && !settings.canHide(level, amongEach: datasets))
                            .paperSwitch()
                    }
                } header: {
                    Text("Levels")
                } footer: {
                    Text("Hidden levels are left out of lists, the quiz and the widgets. Search can still look at all levels. At least one level of verbs and of lessons stays visible.")
                }
                .paperRow()
            }
            Section("Grammar") {
                NavigationLink("My course") { MyCourseView() }
            }
            .paperRow()
            Section("Quiz") {
                Picker("Number of questions", selection: $quizQuestionCount) {
                    ForEach(questionCountOptions, id: \.self) { count in
                        Text("\(count)").tag(count)
                    }
                }
                Button("Reset quiz history", role: .destructive) { confirmingReset = true }
                    .confirmationDialog(
                        "Delete all saved quiz results? This clears your streak and weak spots.",
                        isPresented: $confirmingReset,
                        titleVisibility: .visible
                    ) {
                        Button("Reset", role: .destructive) {
                            quizHistory.reset()
                            WidgetCenter.shared.reloadAllTimelines()
                        }
                        Button("Cancel", role: .cancel) {}
                    }
            }
            .paperRow()
            Section {
                Toggle("Verb of the day", isOn: reminderToggle($reminderEnabled))
                    .paperSwitch()
                if reminderEnabled {
                    DatePicker("Verb of the day time", selection: reminderTime($reminderMinutes), displayedComponents: .hourAndMinute)
                }
                Toggle("Review", isOn: reminderToggle($reviewReminder))
                    .paperSwitch()
                if reviewReminder {
                    DatePicker("Review time", selection: reminderTime($reviewMinutes), displayedComponents: .hourAndMinute)
                }
                Toggle("Streak keeper", isOn: reminderToggle($streakReminder))
                    .paperSwitch()
                if streakReminder {
                    DatePicker("Streak keeper time", selection: reminderTime($streakMinutes), displayedComponents: .hourAndMinute)
                }
            } header: {
                Text("Reminders")
            } footer: {
                Text(reminderDenied
                     ? "Notifications are turned off for this app. Allow them in \(settingsApp) > Notifications."
                     : "Verb of the day: the verb the widget shows. Review: only when you have weak spots. Streak keeper: only on days you haven't practised yet.")
            }
            .paperRow()
            // Notifications turned off in iOS Settings after a switch was turned on.
            .task {
                let status = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
                reminderDenied = status == .denied && (reminderEnabled || reviewReminder || streakReminder)
            }
            Section {
                Toggle("Suggest while typing", isOn: $wordBankSuggestions)
                    .paperSwitch()
                Button("Restore Backup…") { showingBackups = true }
            } header: {
                Text("Word Bank")
            } footer: {
                Text(OnDeviceEntrySuggester.unavailableReason
                     ?? "Suggests a reading, standard Japanese and meanings for new entries, using the model on this device. Nothing is sent anywhere.")
            }
            .paperRow()
            Section {
                Toggle("Speak after quiz answers", isOn: $speakQuizAnswers)
                    .paperSwitch()
                Picker("Speed", selection: $speechSpeedRaw) {
                    ForEach(SpeechSpeed.allCases) { speed in
                        Text(speed.label).tag(speed.rawValue)
                    }
                }
                let voices = Speaker.japaneseVoices()
                if !voices.isEmpty {
                    Picker("Voice", selection: $speechVoiceID) {
                        Text(Speaker.hasRecordedAudio ? "Automatic (recorded audio)" : "Automatic (best installed)").tag("")
                        ForEach(voices, id: \.identifier) { voice in
                            Text("\(voice.name) (\(Speaker.qualityLabel(voice)))").tag(voice.identifier)
                        }
                    }
                    Button("Play sample") {
                        // A real verb, so Automatic plays its recorded clip when there is one.
                        Speaker.shared.speak(verbStore.verbs.first?.jishoQuery ?? "こんにちは", restart: true)
                    }
                }
            } header: {
                Text("Audio")
            } footer: {
                Text(audioFooter)
            }
            .paperRow()
            DataSyncSection()
            ContentReviewSection()
            FeedbackSection()
        }
        .paperBackground()
        // The Settings sheet (and the macOS Settings window) presents its own feedback sheet.
        .feedbackHost()
        .navigationTitle("Settings")
        .frame(minWidth: 320, minHeight: 240)
        .sheet(isPresented: $showingBackups) {
            NavigationStack {
                WordBankBackupsView()
                    .toolbar {
                        ToolbarItem(placement: .confirmationAction) { Button("Done") { showingBackups = false } }
                    }
            }
        }
    }
}
