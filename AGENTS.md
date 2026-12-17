# Agent guide — Kotobako

A native SwiftUI Japanese verb-conjugation app for iOS 26 and macOS 26. This file is for coding
agents: it records the architecture, the shared code that already exists, and the duplication that
must **not** be "cleaned up" casually.

## Repository map

| Path | Contents |
|---|---|
| `App/` | App target: SwiftUI views, view models, App Intents, Spotlight, speech, reminders |
| `Widgets/` | Widget extension: WidgetKit views and intents |
| `Packages/VerbKit/` | Shared Swift package: models, data sync, SwiftData persistence, quiz logic, search, routing. Tests run with `swift test` |
| `data/` | Published JSON data and the signed `manifest.json` |
| `schema/` | A JSON Schema per `data/` file, checked by `update_data.py`; the contract other clients read |
| `review/` | The teacher/native-speaker review site: `api` (Rust Cloudflare Worker), `web` (Svelte). See `review/README.md` |
| `scripts/` | Python data generation/signing/audio tools and shell helpers |
| `docs/` | Specs, plans, signing docs |

`JPVerbConjugation.xcodeproj` is generated from `project.yml` with XcodeGen and is **not
committed**. Never edit it; edit `project.yml` and run `make project`.

## Architecture rules

1. **Dependency direction:** `App` and `Widgets` import `VerbKit`; `VerbKit` never imports either.
2. **VerbKit is UI-free.** It currently has no SwiftUI/UIKit/AppKit/WidgetKit dependency. Keep it
   that way: models, sync, persistence, search, routes and other testable logic go there. SwiftUI
   views, colors, fonts and platform APIs stay in `App/` or `Widgets/`.
3. **Platform code:** one shared source tree for iOS and macOS. Use `#if os(iOS)` / `#if os(macOS)`
   only where APIs genuinely differ; do not fork whole screens.
4. **Widget sources are explicit.** The widget target compiles `Widgets/**` plus only
   `App/VerbColors.swift`, `App/Theme/ThemePalette.swift` and `App/Theme/ThemePalettes.swift`
   (listed in `project.yml`). If a widget needs another App file, add it to
   the widget target's `sources` and run `make check-project`.
5. **Stores are injected, not global.** `JPVerbConjugationApp` creates the `@MainActor @Observable`
   stores and injects them with `.environment(...)`. Views read them with
   `@Environment(StoreType.self)`. Previews/tests construct their own.
6. **Persist before confirming.** Every sync service returns a result but records nothing.
   The store must durably save the payload *first*, then call `confirmSynced(_:)`, so a failed save
   is retried on the next launch. Do not simplify this ordering.
7. **Wording is a UI concern.** User-facing strings belong in `App/` (see `GrammarDisplay.swift`).
   `DataSyncStatus` in VerbKit is a known existing exception, not a pattern to copy.
8. **Data is signed once per batch.** Changes under `data/` must be regenerated with `make data`
   and committed with everything it writes, but feature PRs are **not** signed and never touch
   `data/manifest.sig`. If a data PR conflicts with main, run `make data-merge`, which resolves the
   generated files and stops only on real conflicts in hand-authored files. The owner publishes merged
   changes with `make data-release`; never run it, `make sign-commit` or `make review-pull` yourself. CI rejects stale
   or invalid data on PRs, and checks the signature on `main` (red there means "not released yet").

## Future Android client

Android is planned once the iOS app is ready. It is not in this repository yet, and no
cross-platform framework has been chosen. Until that changes:

- Treat the published `data/` files, the signed `manifest.json` scheme, stable verb/counter ids,
  `verbtable://` routes, and the versioned `.wordbank` JSON archive as **cross-platform contracts**.
  Keep them documented and free of Apple-only assumptions (App Group paths, SwiftData models,
  `UserDefaults`, Swift `Codable` quirks).
- Keep reusable rules — conjugation, quiz generation, search/normalization, import/export — in
  plain Swift types and functions, not in views. The `*Persisting` protocols are the storage seam;
  an Android client would provide equivalent SQLite/Room implementations.
- Do not add a cross-platform framework now, and do not distort the native SwiftUI app for a
  hypothetical port. Sharing may later mean a Kotlin implementation of the same contracts, a KMP
  extraction of the pure logic, or data-format reuse only — that is a project-level decision.
- When changing a published data schema, archive format, or route scheme, update the relevant
  `docs/` spec so an Android implementation can follow it.
- Python tooling under `scripts/` is already platform-neutral and should remain the only writer of
  published data and signatures.

## Commands

Run `make` for the full list. Common ones:

| Command | Purpose |
|---|---|
| `make test-swift` | Run VerbKit tests (macOS/Xcode required) |
| `make test-py` | Run script tests |
| `make check` | CI checks except Swift tests |
| `make check-project` | Validate `project.yml` paths and version consistency |
| `make project` | Regenerate the Xcode project |
| `make data` / `make data-check` | Regenerate / verify published data |
| `make data-merge` | Merge `origin/main` into a data branch, regenerating the generated files |
| `make data-release` | Owner only: sign everything merged since the last release on a `data-release/<date>` PR |
| `make sign-commit` | Sign the manifest and commit only `manifest.sig` (used by `make data-release`) |
| `make review-pull` | Owner only: pull accepted review-site work into a `review-pull/<date>` data branch (needs the export token in the Keychain) |
| `make review-test` / `make review-build` | Test / build the review site |

## Use these first — do not reinvent

### VerbKit utilities

| Symbol | Use |
|---|---|
| `Romaji.toHiragana(_:)` | Convert romaji queries to hiragana (Hepburn/Nihon-shiki) |
| `JapaneseNormalizer.key/looseKey/tagKey/kanaForm` | Canonical Japanese comparison (NFKC, katakana→hiragana, long vowels, tags) |
| `KanjiExtraction.kanji(in:)`, `KanjiExtraction.chips(text:spelling:standard:)` | Distinct kanji for lookup chips; an entry's chips and the one field they come from |
| `SVGPathData.parse(_:)`, `SVGPoint` | SVG `d` strings to path elements (arcs as cubics), Foundation-only |
| `StampShape`, `StampStroke` | The twelve results stamps as path data in a 120-unit box |
| `BookCover`, `BookCoverColors` | The Kotobako cover's layout (100-unit box) and each theme half's colours; used by `make icons` and `CoverView` |
| `TitleMotif`, `MotifStroke`, `MotifColor` | The twelve still title motifs as path data in a 64×40 box; colours per theme half live in App |
| `CounterHome.startHere`, `CounterHighlight.range(in:counter:)` | The Counters home's "Start here" tiles; where a counted number (三本, 3本, さんぼん) sits in an example |
| `Counter.listUnits(_:separator:)`, `Counter.shortMeaning` | Several counters as one line of ruby units; a meaning's lead before its colon, for tiles |
| `WordBankTagCounts.top(_:limit:)` | The Word Bank list's tag chips: the most used tags with counts |
| `AppIconMatching`, `IconChange` | "App icon matches theme": alternate icon names (`AppIcon-<theme>`) and when a tap changes the icon (never the seasonal override) |
| `FormHighlight.range(of:for:in:)` | Where a kana form sits in an example sentence, spelled with the verb's kanji or in kana |
| `TextUnit.emphasizing(_:characters:)` | Marks a character range of furigana units emphasised, splitting plain units and keeping ruby whole |
| `TextUnit.breakingOnlyAfter(_:separator:)`, `TextUnit.plain(_:)` | Units that wrap only after a separator, and text without readings cut into units; `JapaneseText.breaksOnlyAfter("・")` uses both for lesson titles (put it on every lesson title) |
| `Verb.units(for:)` / `Verb.dictionaryUnits` | A kana form (or the dictionary form) as ruby units spelled with the verb's kanji stem |
| `Verb.writtenForm(_:comparedWith:)` | A kana form as form tables write it: kanji stem, changed ending emphasised, wrapping only before a polite or past ending; draw it with `JapaneseText(form:)` (`FormCell` does) |
| `AttachmentRule.writtenExamples` | A rule's written examples, with the pointless "花 →" before a whole sentence dropped |
| `PotentialPattern(verb:)` | How the potential form is built (ru, u, する, くる); nil without one |
| `Verb.displayTitle` / `Word.displayTitle` | `"dict (kanji)"` title for widgets, Spotlight, intents and pickers |
| `LevelSettings` + `Leveled` | Hidden-JLPT-level filtering, summaries and visibility checks; `LevelSettings.studying(_:amongEach:)` for "levels I study" without emptying a dataset |
| `OnboardingProgress` | Show-once gate for the first-run flow, with an existing-install skip (`begin` before the stores install data, `finish`) |
| `OnboardingChoices` | The first-run flow's picks (levels, furigana, theme) and how they are written |
| `FuriganaSetting.defaultsKey` | The "Show furigana" App Group key |
| `SpeechText.spoken/clipName` | Clean text for TTS and the recorded-clip filename contract |
| `DataVersion.isOlder(_:than:)` | Reject replayed/older manifests |
| `Route`, `Route+URL`, `QuizLink` | Navigation and deep links (`verbtable://`); `QuizLink.weakSpots` is `verbtable://quiz/weak` |
| `StudyReminderPlan`, `StudyReminderSettings`, `StudyReminderKind` | Which Review and Streak keeper notifications to schedule (wording in App's `StudyReminderText`; spec: `docs/superpowers/specs/2026-11-25-study-reminders-design.md`) |
| `FavouriteVerbs` | Persisted favourite ids |
| `FolderTree` | Word Bank folder queries (descendants, paths, moves) |
| `WordBankArchive`, `WordBankImportPlanner`, `WordBankTransfer`, `WordBankEntryCombiner`, `WordBankSmartFolder`, `WordBankBackupStore` | Import/export/merge/backup logic |
| `TagSuggester`, `RecentSearches`, `DialectCatalogue` | Word Bank tag and search supporting logic; `TagSuggester.quickPicks` for the editor's tag chips |
| `WordBankDates.day/timestamp` (public) | Fixed, locale-independent date stamps in Word Bank file names and notes |
| `matchesSearch`, `matchesGrammarSearch`, `searchCounters`, `WordBankSearchIndex` | Search implementations |
| `GlobalSearch.results`, `SearchScope`, `GlobalSearchResults` | The Search tab's one search over all four, with the level setting, hidden-match count and the romaji reading line |
| `GrammarPoint.shortSummary` | A lesson's summary cut to one phrase for list rows (first sentence, examples after a colon dropped) |
| `GrammarPoint.formulaRepeatsAttachment` | True when the formula card says all "How it attaches" would, so the section is left out and the card offers "Try another word" itself |
| `GrammarHighlight`, `MistakeMark`, `GrammarPoint.formula`, `AttachmentRule.example`, `ConjugationTable` | Grammar page helpers: where a lesson's pattern sits in an example, which part of a wrong form is wrong, the formula header, a rule's live example, polite/casual rows |
| `ParticleBlank`, `ParticleQuiz`, `buildParticleQuestions` | Marked `particle_blanks` on examples and the particle quiz built from them; a question links to the particle lesson that teaches its particle (`linkingTo:`) (spec: `docs/superpowers/specs/2026-10-29-particle-blanks-design.md`) |
| `GrammarTopic`, `GrammarPoint.particles` / `particles(forUsage:)`, `particleLessons(in:)`, `GrammarHighlight.range(of:patterns:particles:)` | Particle lessons (`"topic": "particles"`): the Particles chip's list, a lesson's particles from its title, and underlining a lesson's own marked particle (spec: `docs/superpowers/specs/2026-11-29-particle-lessons-design.md`) |
| `GivingScene` | The giving and receiving lessons' diagram: for a verb (あげる/くれる/もらう) and a person, the direction, subject, particles, sentence, and when くれる can't be used; `Kind(lessonID:)` picks the lessons that show it |
| `QuizScript`, `QuizQuestion.verb(of:)` | How the verb quiz writes verb forms (kana, kanji with furigana, kanji only; `quizScript` App Group key) and which verb a choice is a form of |
| `FeedbackReport`, `FeedbackKind`, `FeedbackEmail`, `IssueReportURL.report(_:)` | An in-app feedback report (kind raw values are a contract with the feedback endpoint), its sendability and normalising, and the prefilled GitHub fallback (never includes the email) |
| `DataSyncStatus` | Per-file sync status shown in Settings |
| `DataFileSync` (internal) | Shared persist → confirm → record-status flow for `WordsStore`, `FuriganaStore`, `CountersStore` and `CourseCatalogueStore` |
| `CourseCatalogueStore`, `CatalogueCourse`, `CatalogueLesson`, `ItemRef`, `CoursesDataFile` | Courses by reviewers (`data/courses.json`): the catalogue, its lessons' typed item ids, and the picker's `availability` (spec: `docs/superpowers/specs/2026-11-17-courses-data-design.md`) |
| `SyncVerification` (internal) | The eight sync services' rollback rejection, hash verification and JSON decoding |
| `KanjiStore`, `KanjiEntry`, `KanjiDataFile` | The stroke-order data (`data/kanji.json`, built by `scripts/build_kanji.py`): `entry(for:)`, and `kanji(in:)` for the kanji in some text that have data (spec: `docs/superpowers/specs/2026-11-07-kanji-stroke-order-design.md`) |
| `KanjiStroke`, `StrokeMatcher`, `KanjiTraceSession`, `KanjiReading` | A stroke's start, end, direction and number position; judging a traced stroke; tracing progress; kun notation `た.べる` → `た(べる)` |
| `UserDefaults.verbKitAppGroup` | The App Group defaults (falls back to `.standard`); App code aliases it as `.appGroup` |
| `ThemeID`, `ThemeGroup`, `ThemeChoice`, `AppearanceSetting` | The ten themes (each with a light and dark half), picker groups, seasonal override, the Appearance setting and the one-time migrations from `appearanceMode` and plan 1's keys (spec: `docs/superpowers/specs/2026-11-06-paper-ink-redesign-design.md`) |

### App UI components and modifiers

| Symbol | Use |
|---|---|
| `JapaneseText` | Any Japanese text that may need furigana. Use instead of `Text`; it styles like `Text` |
| `JapaneseText(_:emphasizing:)` | The same with a character range underlined (and bold where the font has a bold face), furigana on or off |
| `VerbExampleRow`, `VerbExampleCard` | A verb's example sentence with its form tag and the form underlined; the card puts rows on ruled paper |
| `ThemeStamp` | A theme half's results stamp (quiz score card) |
| `CoverView`, `BookCover` (VerbKit) | The 122 pt Kotobako cover for a theme half, drawn like the launch image and icons; `BookCover` holds its layout and per-theme colours |
| `\.themeHalf` / `ThemeHalf` | The theme half showing (seasonal override included), set by `themedRoot()` |
| `ThemeMotif`, `TitleMotifView`, `motifTitle(_:showsMotif:)` | The half's title motif beside a tab root's large title (iOS); use instead of `.navigationTitle` on a large-title tab root |
| `AppIconSwitcher` | Applies an `IconChange` (iOS); `QuizScoreCard` draws the half's stamp around the score |
| `LaunchHandoff` | iOS first frame: copies the launch screen, fades in the theme's paper and cover, then fades to content (skipped with Reduce Motion) |
| `VerbSubPageHeader`, `verbSubPage(title:)` | A verb sub-page's header (verb, title, optional headline form) and its paper/title chrome |
| `WrappingFlowLayout` | Wrapping row layout for chips, tags and pills |
| `FilterChip` / `chipBackground(isOn:)` | Filter-row capsule: outlined in ink while off, filled with `button` while on; an accent adds a dot; `matchesFuriganaHeight` keeps kana and kanji chips in one row equally tall |
| `LevelBadge(level:emphasis:)` | Outlined JLPT pill beside a row title or in a detail header; nil draws nothing |
| `\.palette` / `ThemePalette` | The current theme's colours (paper, card, ink, muted, rule, mark, good, button, accent). Read these, not `.secondary`/`.white`, in restyled views |
| `paperCard(cornerRadius:fillsWidth:ruled:)` | Card for detail sections: `card` fill, `rule` outline. Glass stays on bars and toolbars. `ruled: true` adds the genkō grid, for example sentences and results |
| `PaperButtonStyle` (`.paper` / `.paperSecondary` / `.paperSecondaryInline` / `.paperInline`) | Ink-filled or outlined full-width capsule for content buttons, instead of glass (`.glassProminent` draws a white label on the root tint, unreadable in dark halves); the inline one hugs its label |
| `paperSwitch()` | Put on every switch `Toggle`: colours its "on" track with `accent` (the root tint is `button`) |
| `paperBackground()`, `paperRow()` | Paper behind a screen's List/ScrollView/Form; card-coloured list rows |
| `TypeLabel(_:teGroup:emphasis:title:)` | A verb type as a dot + ink label (shapes with Differentiate Without Color; filled pill in Pastel/Ice cream) |
| `Font.headword(_:scale:)` / `Font.sentence(_:)` | Hiragino Mincho W6 for Japanese headwords, W3 for example sentences and phrases; both scale with Dynamic Type |
| `themedRoot()`, `ThemePickerView` | Root palette/appearance wiring (once, in `RootView`) and Settings › Theme |
| `kanjiSheet(_:)`, `KanjiSheetRequest` | The kanji stroke-order sheet (Watch/Trace); the text menus, the verb page's Kanji section and Word Bank kanji chips open it |
| `KanjiStrokeCanvas`, `KanjiStrokeShape` | A kanji's strokes up to a step in the 109-unit box (ink, red current stroke, faint rest, numbers, start dot), scaled to any square |
| `Path(svg:)` | A SwiftUI `Path` from `SVGPathData.parse` elements (the seal and the kanji strokes) |
| `SearchTab` | The Search tab (`Tab(role: .search)` in `MainTabView`): `GlobalSearch` over all four parts, scope chips, recents (`search.recentQueries`), the hidden-levels row |
| `LessonHeader`, `FormulaCard`, `LessonUsages`, `ExampleList`, `FormsTable`, `WrongForm(text:candidates:)`, `RightForm` | Grammar lesson pieces: header with formula and Practise; numbered usages; examples on a ruled card with the pattern underlined; Polite/Casual table; a wrong form marking only its wrong part |
| `GivingDiagram` | "Who gives to whom" card: verb and person chips over the picture and its sentence, drawn from `GivingScene`; the subject is the filled name; its verb is the formula card's ending (one `ending` in `GrammarDetailView`) |
| `ThemeSwatch` | A theme's swatch (its half that is showing, ink ring when selected), for Settings › Theme and onboarding |
| `OnboardingOption` | A selectable onboarding card: 2 pt ink border and `.isSelected` when chosen |
| `RowChevron` | Disclosure chevron at the end of an opening row |
| `SectionHeader(_:systemImage:trailing:)` | Detail-page section heading, with an optional trailing hint or button |
| `TagPill` | Paper tag capsule: ink text on `card`, map-pin glyph and ink outline for a dialect tag, number sign, `rule` outline and a colour dot for a custom one |
| `PaperField`, `PaperFieldSection`, `PaperDivider` | Labelled fields in a paper card, for editors |
| `RecentTags` | The Word Bank's recently used tag ids (this device, `wordBank.recentTags`), shared by the tag picker and the editor |
| `EntrySuggestionCard` | The Word Bank editor's on-device suggestion: one dashed card with Use all and Dismiss (`EntrySuggestionModel.dismiss()`) |
| `QuizChoiceButton` | Shared answer button (colors, shapes, correct/wrong states) |
| `QuizHeader`, `QuizChoiceGrid` | Quiz progress/score header and two-column answer grid |
| `QuizPromptCard`, `QuizFeedbackCard`, `QuizMissedCard` | Question, feedback and missed-question card surfaces |
| `quizAdvanceBar`, `quizQuitDialog` | Pinned Next/See Results button and the quit confirmation |
| `QuizVerbText` | A verb form in the verb quiz, written in the picked `QuizScript` |
| `QuizScoreCard`, `quizResultsActions(practise:onPractise:onDone:)` | The results score in the theme half's stamp on ruled paper, and the pinned Practise/Done buttons |
| `soundChangeMark(_:)` | A counter reading whose sound changes: bold with a 2 pt ink underline (never orange) |
| `PaperEmptyState(_:message:glyph:actions:)` | An empty screen on a ruled card with a faint 空 (or 無 for no results); use instead of `ContentUnavailableView` |
| `emptyDetailPage()` | An empty state filling a split view's detail column, on paper |
| `Binding.keptWhileHidden(from:)` | A list selection that a filter can't clear, so a link to a hidden item still opens |
| `QuizResultsSummary` | Counter and connection quiz results, built on `QuizScoreCard`; the verb quiz keeps its own `QuizResultsView` |
| `LevelScopeBar`, `HiddenMatchesRow`, `NoMatchInLevelsView` | "My levels / All levels" search behavior |
| `accentPill(_:)` | Pastel Liquid Glass capsule; used by `TypeLabel` for filled pills — prefer `TypeLabel` |
| `formCard()` | Quiet grouped-card surface for form tables |
| `textActions(_:translate:)` | Lookup, copy, translate menu for text |
| `formLookupSheet(_:)` | "What form is this?" presentation |
| `folderDeleteDialog(_:store:)` | Word Bank folder-deletion confirmation |
| `inlineSearch(...)` | Platform-correct search field placement |
| `speakOnTap(_:)`, `SpeakButton` | Pronunciation UI |
| `openRoute` environment action | Navigate to a `Route` from any view |
| `reportProblem` environment action, `feedbackHost()`, `ReportProblemButton` | Open the feedback sheet from any view, menu or toolbar; put `feedbackHost()` on the content of any sheet that shows a report button |
| `dismissOnLink(_:)` | Close a read-only sheet or popover when a `verbtable://` link opens a page (not for editors or quizzes) |

## Duplication: intentional vs. backlog

### Intentional — leave alone without a deliberate design decision

- **Per-file manifest types** (`VerbManifest`, `GrammarManifest`, `FuriganaManifest`,
  `WordsManifest`, `CountersManifest`) are separate on purpose: each file's sync state compares
  independently, so editing grammar does not re-download verbs. Do not merge them.
- **Eight concrete sync services** (`Verb`, `Grammar`, `Furigana`, `Words`, `Counters`, `Forms`, `Kanji`, `Courses`) each
  follow the same contract and stay concrete by decision (U12). Each file keeps its own manifest,
  result type and sync-state entry, so syncing one never disturbs another. The rules that must not
  drift — rollback rejection, hash verification, decoding — live once in `SyncVerification`. Do
  not replace the seven with a generic `ManifestSyncService`; revisit only if a file stops fitting
  this shape.
- **`RubyFlowLayout`** is intentionally specialized (glued punctuation, max lines, baseline
  alignment). Do not fold it into a generic flow layout.

### Extraction backlog (done)

U1–U14 are complete. Use the shared symbols above instead of reintroducing a local flow
layout, filter chip, level pill, paper card, chevron, section header, quiz chrome, title
formatter, App Group defaults helper, date formatter or widget theme.

- U11: the quiz chrome lives in `App/UI/QuizChrome.swift`; the verb, counter and connection
  quizzes share it. `QuizResultsView` stays the verb quiz's richer results screen.
- U12: decided to keep the six concrete sync services; only `SyncVerification` is shared.
- U13: `DataFileSync` owns the persist → confirm → record-status order for `WordsStore`,
  `FuriganaStore`, `CountersStore` and `CourseCatalogueStore`. `VerbStore` and `FormCatalogueStore` keep their own
  flows because their state and first-launch handling differ.
- U14: the flow layout lives in `App/UI/WrappingFlowLayout.swift` (moved with U1).

## Traps

- The launch screen, the iOS and Mac app icons, the nine `AppIcon-<theme>` alternate icons, the `IconPreview-<theme>`
  images and `App/Launch/CoverKana.swift` are generated by `make icons FONT=<ShipporiMinchoB1-Bold.ttf>`
  (it compiles `scripts/generate-icon.swift` with VerbKit's `BookCover`/`ThemeID`). Don't hand-edit them; the font
  (SIL OFL) is a generation-time input and is never committed. iOS caches launch screens: uninstall the app to see a new one.
  All of them are the Kotobako "Book of words" cover: change its layout or a theme's colours in `BookCover`, keep
  `drawCover` in the script and `CoverView` drawing the same steps, then rerun `make icons`.

- Use `PaperEmptyState`, not `ContentUnavailableView`; secondary text is `palette.muted`, not `.secondary`;
  content buttons are `PaperButtonStyle`, not `.glass` (glass stays on bars, toolbars and quiz chrome).
- The Word Bank editor is a `ScrollView` of `PaperFieldSection`s, not a `Form`; add fields as `PaperField`.
- Adding a Swift file under `App/` is automatically part of the app target, but **not** the widget
  target. Widgets only see files named in `project.yml`.
- `project.yml` repeats `MARKETING_VERSION` / `CURRENT_PROJECT_VERSION` per target; change both
  together and run `make check-project`.
- Do not commit `.xcodeproj`, `DerivedData`, `.build`, signing keys or `__pycache__`.
- Data edits that were not regenerated with `make data` fail CI even when the JSON is valid. A merged
  data change leaves the `data` check on `main` red until the owner runs `make data-release`.
- `UserDefaults.appGroup` is an App-only alias of VerbKit's `UserDefaults.verbKitAppGroup`; use
  `userDefaults.verbKitAppGroup` (not a new `UserDefaults(suiteName:)`) inside VerbKit.
- VerbKit deliberately has no SwiftUI dependency. Shared SwiftUI components live in `App/UI/` and
  are visible to the app only; the widget target still gets just `Widgets/**` plus
  `App/VerbColors.swift` and the two palette files.
- A colour a widget needs must live in `App/Theme/ThemePalette*.swift` (or `VerbColors.swift`);
  widgets get the palette through `widgetThemed(date:)`, not `themedRoot()`.
- The app and widgets rely on the App Group container at runtime; a signing/team misconfiguration
  makes the app fall back to an in-memory store. VerbKit tests use `VerbModelContainer.makeInMemory()`.
