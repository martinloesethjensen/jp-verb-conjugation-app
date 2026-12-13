# Genki II Lesson 13 grammar

## Why

The owner is studying Genki II Lesson 13 in class and uses the Grammar tab beside the textbook. A
check of `data/grammar.json` against the lesson's grammar pages (会話・文法編 pp. 26–32) found three
points covered with small gaps, four points missing, and one lesson that shows a Lesson 13 student
material from later chapters. This spec brings the Grammar tab in line with what Lesson 13 teaches,
written from a Japanese teacher's point of view.

Lesson 13 teaches: 1 potential verbs, 2 〜し, 3 〜そうです (looks like), 4 〜てみる, 5 なら,
6 一週間に三回, and two expression notes (instrument verbs; 楽しく / 上手に).

## Goals

- Every Lesson 13 grammar point has a lesson, or a usage in a lesson, tagged `genki-2` lesson 13.
- A student who opens a Lesson 13 lesson meets Lesson 13 material, not later chapters' (hence the
  そう split, and ながら split out of the てみる lesson).
- Existing Lesson 13 content covers what the textbook stresses, including its footnotes.

## Non-goals

- No から-as-reason lesson (Genki I Lesson 9), even though し is contrasted with it.
- たたく is not added to the verb data; instrument verbs stay as they are (弾く and 吹く already have
  instrument collocations).
- No schema change. Lesson-level `taught_in` stays the only textbook tag. The only App change is
  one lesson link (see `nagara`).
- No re-check of the textbook tags of ようだ / らしい / hearsay そう beyond removing Lesson 13 from
  that lesson; mappings are corrected from user reports.

## Anti-goals

- Copying the textbook's example sentences. Write original examples that teach the same points.
- Sentences a teacher would mark wrong or unnatural. When unsure, prefer a plainer sentence.
- Breaking review-site references: an item that moves keeps its stable id.

## Constraints

- Data rules from `AGENTS.md`: edit `data/grammar.json`, run `make data`, commit everything it writes,
  never touch `data/manifest.sig`. `scripts/assign_ids.py` mints ids for new items.
- Stable ids are unique within the file, so moving a usage, pitfall or example to another lesson
  keeps its id and the review site's suggestions still find it. A duplicated item needs new ids.
- No App, VerbKit or review-site code refers to the `appearance` lesson or its item ids (checked), so
  splitting it needs no app code. But CI's Swift job runs on `data/**`, and VerbKit tests read the real
  `grammar.json`: `RealJLPTDataTests` pins the set of lesson ids, `RealNuanceDataTests` pins the
  ordered verb-attaching lessons (`sou-looks` and `shi` join it, and so show on the verb page), and
  `testSiblingLessonsLinkBothWays` needs every `related` link both ways. Update these tests in the same
  PR, as the particle PRs (#250, #252, #254) did, and run `make test-swift`.
- Every grammar pitfall needs a theme in `CommonMistakes.grammarThemes`
  (`Packages/VerbKit/Sources/VerbKit/Models/CommonMistakes.swift`), keyed `"<lesson id>#<pitfall
  index>"`, and a test fails on a missing or stale key. Moving, adding or reordering pitfalls means
  updating those keys in the same PR: new lessons get entries, and `appearance` and `temiru` lose or
  shift theirs.
- `related` links go both ways: every link this spec adds is also added on the other lesson
  (`sugiru`, `node`, `particle-wa-ga`, `naru` and so on).
- `data/furigana.json` is hand-written: a new kanji word in an example needs its reading added there,
  or `make data` fails.
- New content ships with `reviewed: false`, like everything else.

## Approaches

- **A. Three small PRs, as with the particle lessons (picked).** Fixes and the two splits first,
  then two PRs of new lessons. Each is small enough to check against the book in one sitting, and the fixes reach
  the owner's class first.
- B. One PR for all of Lesson 13: one review of about six lessons' worth of Japanese, against the
  three-lessons-per-PR habit.
- C. Fixes now, new lessons later: smallest, but leaves four points missing while the chapter is
  being studied.

For そう, splitting "looks like" into its own lesson (picked) beat tagging each usage with its own
textbook lesson, which would need a schema change and app work.

## PR 1: そう and ながら splits, and fixes

### New lesson `sou-looks` — 〜そうです (looks like)

`jlpt` N4, `taught_in` genki-2 lesson 13, `related`: `appearance`, `sugiru`.

Move from `appearance`, keeping ids:
- usage `jxrsd5` (そう: it looks like),
- the three "Looks like" attachment rows (verb ます stem; い-adjective drop い; な-adjective stem;
  attachment rows have no ids),
- pitfall `vg9dbr` (いい and ない before そう).

Usages, in order:
1. **Adjectives: your impression.** い-adjective drop い, な-adjective drop な, + そうです. The
   point to teach: it is a guess before you have proof (food looks tasty before you taste it), not
   "only what you see".
2. **Verbs: about to happen, or seems able to.** ます stem + そう (雨が降りそう); a potential verb's
   stem works too (this sweater looks washable: 洗えそう). Lesson 13 teaches this in footnote 4
   (p. 29), so it belongs here; example `6jsh99` moves with usage `jxrsd5`.
3. **Negative.** ない → なさそう: 〜くなさそう, 〜じゃなさそう. The alternative is negating そう
   itself: 〜そうじゃないです. Both are correct.
4. **Before a noun and as an adverb.** そう is a な-adjective: 〜そうな + noun (おいしそうなパン),
   and 〜そうに + verb (うれしそうに笑う).

Pitfalls:
- いい → よさそう, ない → なさそう (moved, `vg9dbr`).
- **Not for what you can plainly see.** ×きれいそう for something you are looking at; you already
  know it is pretty. Also: かわいそう is a different word, "pitiful", not "looks cute".
- **Not after nouns.** ×学生そう. (Use みたい or らしい, taught later; say so without teaching them.)
- **Two meanings of そう.** A new pitfall with new ids, contrasting おいしそう (looks) with
  おいしいそう (I hear), pointing to the よう・みたい・そう・らしい lesson. `appearance` keeps its own
  `cgs795`.

Conjugations: 〜そうです / 〜そうでした (polite), 〜そうだ / 〜そうだった (casual),
〜なさそうです, 〜そうじゃないです, 〜そうな + noun, 〜そうに + verb.

### `appearance` after the split

- Remove the genki-2 lesson 13 tag; keep lesson 17.
- Rewrite the summary and the そう attachment/conjugation notes so そう there means hearsay only, with
  one line pointing to `sou-looks` for "looks like". Title stays よう・みたい・そう・らしい.
- Add `sou-looks` to `related`.

### `potential` fix

- Add an example to the できる and ことができる usage: an を-verb with ことができる that keeps を
  (e.g. playing an instrument), with a note comparing it to the potential, which may take が.

### `temiru` and new lesson `nagara`

`temiru` mixes てみる (Lesson 13) with ながら (Lesson 18), which breaks the Lesson 13 goal, so ながら
moves to its own lesson. The owner chose this knowing it touches App code.

`temiru` after the split:
- Title てみる, `taught_in` genki-2 lesson 13 only. Summary and keywords drop ながら ("while", "at the
  same time", "two things at once").
- Keeps usages `wvvdrg`, `bzqa98`, the てみる attachment row and conjugations, and pitfall `mvihbb`
  (written in hiragana). The てみる content already matches the textbook. My call: add one example of
  asking to try something in a shop (〜てみてもいいですか with an object other than clothes), the
  lesson's main practice pattern.

New lesson `nagara` — 〜ながら:
- `jlpt` N4, `taught_in` genki-2 lesson 18, `related`: `temiru`.
- Move, keeping ids: usages `4itzqe` and `ytcwww`, the ながら attachment row, both ながら
  conjugation rows, pitfalls `gbm32g` and `qpwkja`. No new content is required.

Code and tests that name `temiru`:
- `App/AuxiliariesPage.swift`: add `nagara` to `LessonLinks` after `temiru`, since the auxiliaries
  page shows a ながら row.
- `CommonMistakes.grammarThemes`: `temiru#0` becomes the hiragana pitfall (`meaningAndRegister`), and
  `nagara#0` (`meaningAndRegister`) and `nagara#1` (`joining`) keep the themes they had.
- `RealGrammarDataTests.testEnglishIntentFindsTheRightLessonFirst`: "while" → `nagara`.
- `RealAuxiliaryLessonsTests`, `RealJLPTDataTests` and `RealNuanceDataTests`: add `nagara`, and add it
  to the sibling-link chain.

## PR 2: し and なら

### New lesson `shi` — 〜し

`jlpt` N4, `taught_in` genki-2 lesson 13, `related`: `node`.

Usages:
1. **Two or more reasons.** reason し、reason し、result. Short forms before し.
2. **One し hints at more.** A single し clause implies it is not the only reason. も often joins in
   (お金もないし).
3. **After the fact.** The し clauses can follow in a separate sentence, giving reasons for what was
   just said.
4. **Very polite speech.** ですし / ますし.

Attachment: verbs and い-adjectives, short form + し; な-adjectives and nouns, + だし in the present
(好きだし, 学生だし), だったし in the past, じゃないし in the negative.

Pitfalls: ×おもしろいだし (no だ after い-adjectives); ×好きし / ×学生し (だ is needed).

### New lesson `nara` — 〜なら (as for X / if it's X)

`jlpt` N4, `taught_in` genki-2 lesson 13, `related`: `particle-wa-ga`.

Usages:
1. **Contrast.** X なら Y: Y is true of X, as against what was asked about (the question was about
   one place; you have been to another).
2. **Limitation.** A smaller part that is true (you can't read Japanese, but hiragana you can).
3. **Recommending.** X なら Y がいい: "if it's X you're after, Y". My call: this is the commonest
   everyday use of noun + なら and fits the same pattern.

Teach that the なら sentence says something positive about X.

Attachment: noun + なら. に, で and から may stay before it (〜になら, 〜でなら); は, が and を never do.

Pitfall: ×〜はなら / ×〜をなら. Optionally note that なら after verbs ("if") exists and comes later,
without teaching it.

## PR 3: adverbs and frequency

### New lesson `adverb-ku-ni` — 〜く / 〜に (adjectives as adverbs)

`jlpt` N5, `taught_in` genki-2 lesson 13, `related`: `naru`.

Usages: い-adjective drop い + く (楽しく勉強する, 早く起きる); な-adjective + に (上手に話す,
静かに歩く). Link the shape to くなる / になる.

Pitfalls: いい → よく (×いく); きれい is a な-adjective: きれいに (×きれく).

### `particle-ni-de`: new usage "に: how often per period"

`jlpt` N5. (period) に (number + counter): 一週間に三回, 一日に二時間. Cover 何回 in the question,
ぐらい for "about", and 〜か〜 for "or" (三日か四日). Mark the に with `particle_blanks`.

Add genki-2 lesson 13 to the lesson's `taught_in`. My call: unlike the そう case, the rest of this
lesson is earlier review material (Genki I Lessons 3–4), not later chapters.

## Left to the builder

- All example sentences and English, within the points above. Aim for two or three examples per
  usage, as in existing lessons.
- Exact English titles, summaries and keywords. Titles follow the file's style: Japanese pattern,
  with an English gloss where needed.
- Where new lessons sit in the file (next to related lessons is fine).
- Whether new examples carry `particle_blanks` beyond the frequency に.
- The file's `version` bump, if `make data` doesn't handle it.
