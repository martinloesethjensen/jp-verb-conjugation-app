# Genki II Lesson 13 grammar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every Genki II Lesson 13 grammar point has accurate content in the Grammar tab, and Lesson 13 lessons show only Lesson 13 material.

**Architecture:** Hand-edit `data/grammar.json` (and `data/furigana.json` for new readings), regenerate with `make data`, and keep the VerbKit tests that read the real data, the Common mistakes theme table, the review site's slot count and one App lesson link in step. Three PRs, each one branch.

**Tech Stack:** JSON data + Python generator (`scripts/update_data.py`, `scripts/assign_ids.py`), Swift/XCTest (VerbKit), Rust (review site test).

**Spec:** `docs/superpowers/specs/2026-12-01-genki-2-lesson-13-grammar-design.md` — the content of every lesson (usages, pitfalls, attachment, teaching points) is specified there. This plan says where it goes and how it is checked; read both.

## Global Constraints

- Edit `data/grammar.json` by hand, keeping its formatting (one-line `{ "id": …, "jp": …, "en": … }` examples, as in the surrounding lessons). New items get ids from `python3 scripts/assign_ids.py`; never invent ids.
- Run `make data` after every data edit and commit everything it writes (bundled copies under `Packages/VerbKit/Sources/VerbKit/Resources/`, `data/manifest.json`). Never touch `data/manifest.sig`; never run `make data-release`, `make sign-commit` or `make review-pull`.
- A moved usage, pitfall or example keeps its id. A duplicated one gets new ids.
- New content: `reviewed: false` in `taught_in`. Original example sentences only; do not copy the textbook's.
- Every `related` link exists in both directions.
- Every grammar pitfall has a key `"<lesson id>#<pitfall index>"` in `CommonMistakes.grammarThemes` (`Packages/VerbKit/Sources/VerbKit/Models/CommonMistakes.swift`), with no stale keys.
- A new kanji word in any example needs a reading in `data/furigana.json`; `make data` fails otherwise.
- `review/api/tests/items.rs` pins the grammar slot count (`(DataFile::Grammar, 775)` today); update it to the new count in every PR.
- Commit messages and PR bodies end with the attribution lines from the session; PR bodies say "Unsigned: the owner signs with make data-release."

**Checks every task ends with** (referred to below as *the data checks*):

```bash
make data && make data-check && make test-py && make test-swift && make review-test
```

Expected: all pass. Slot count for `items.rs`:

```bash
python3 -c "import json,sys; sys.path.insert(0,'scripts'); from stable_ids import id_slots; print(len(id_slots('grammar', json.load(open('data/grammar.json')))))"
```

## Review Focus

1. **A moved item silently gets a new id** (review-site suggestions orphaned). Expected: every id in `main`'s `grammar.json` is still present. Pinned by the id-survival check in Tasks 1 and 2.
2. **Unnatural or wrong Japanese in a new example.** Expected: a teacher would accept every sentence. Pinned by the read-aloud review step in each content task (3, 5, 6, 8, 9).
3. **`appearance` still teaches "looks like" そう after the split** (summary, conjugation notes). Expected: only hearsay そう remains there, with a pointer to `sou-looks`. Pinned by the grep step in Task 1.
4. **A Lesson 13 lesson shows later material, or a Lesson 13 point is untagged.** Expected: lessons tagged genki-2 lesson 13 are exactly `potential`, `sou-looks`, `temiru`, `shi`, `nara`, `adverb-ku-ni`, `particle-ni-de`. Pinned by the tag check in Task 10.
5. **A textbook sentence copied into the data.** Expected: none of the textbook's example sentences appear. Pinned by the grep step in Task 10.

---

## PR 1: そう and ながら splits, and fixes

Branch: this worktree's branch (it carries the spec and this plan). Before starting, save the current ids for the survival check:

```bash
python3 -c "import json,sys; sys.path.insert(0,'scripts'); from stable_ids import id_slots; print('\n'.join(sorted(o['id'] for _,o in id_slots('grammar', json.load(open('data/grammar.json'))))))" > "$TMPDIR/ids-before.txt"
```

### Task 1: Split "looks like" そう into `sou-looks`

**Files:**
- Modify: `data/grammar.json` (`appearance` lesson; new `sou-looks` lesson placed directly after it)
- Modify: `Packages/VerbKit/Sources/VerbKit/Models/CommonMistakes.swift` (grammarThemes)
- Test: `Packages/VerbKit/Tests/VerbKitTests/RealJLPTDataTests.swift`, `RealNuanceDataTests.swift`
- Modify: `review/api/tests/items.rs`

**Interfaces:**
- Produces: lesson id `sou-looks`, title `〜そうです (looks like)`, `jlpt` N4, `taught_in` genki-2 lesson 13, `related` `["appearance", "sugiru"]`. Task 3 adds content to it.

- [ ] **Step 1: Update the tests first**
  - `RealJLPTDataTests.testGrammarLevelsAreTheCuratedOnes`: add `"sou-looks": .n4`.
  - `RealNuanceDataTests.testEveryLessonAttachingToVerbsShowsInTheVerbPageList`: insert `"sou-looks"` after `"appearance"`.

- [ ] **Step 2: Run `make test-swift`.** Expected: FAIL on those two tests (no `sou-looks` yet).

- [ ] **Step 3: Move the content.** In `appearance`, move to the new `sou-looks` lesson, keeping ids: usage `jxrsd5` (with example `rxy6ep` and `6jsh99`), the three "Looks like" attachment rows (verb, i-adjective, na-adjective; give the verb row `"slots": ["stem"]` and `"then": "そうです"` like `tai`), and pitfall `vg9dbr`. Then in `appearance`:
  - remove the genki-2 lesson 13 `taught_in` entry (keep 17);
  - rewrite `summary`, the `〜そうです` / `〜そうだ` conjugation notes and the verb "Seems, hearsay" attachment note so そう there means hearsay only, with one sentence pointing to the "looks like" lesson;
  - add `"sou-looks"` to `related`; add `"sou-looks"` to `sugiru`'s `related`.
  Give `sou-looks` a summary, keywords (≥2: "looks like", "seems", "about to"), and conjugations `〜そうです`, `〜そうでした` (polite) and `〜そうだ`, `〜そうだった` (casual).

- [ ] **Step 4: Update `grammarThemes`:** `"appearance#0": .lookAlike, "appearance#1": .lookAlike` (drop `appearance#2`); add `"sou-looks#0": .joining`.

- [ ] **Step 5: Run the data checks** with the new slot count in `items.rs` (the count is unchanged by a pure move; update it if `make review-test` says otherwise). Expected: PASS.

- [ ] **Step 6: Check ids survived and the old wording is gone**

```bash
python3 -c "import json,sys; sys.path.insert(0,'scripts'); from stable_ids import id_slots; print('\n'.join(sorted(o['id'] for _,o in id_slots('grammar', json.load(open('data/grammar.json'))))))" > "$TMPDIR/ids-now.txt"
comm -23 "$TMPDIR/ids-before.txt" "$TMPDIR/ids-now.txt"
python3 -c "import json; p=[x for x in json.load(open('data/grammar.json'))['grammar'] if x['id']=='appearance'][0]; print([t['lesson'] for t in p['taught_in']]); print(p['summary']); print([c.get('note') for c in p['conjugations']])"
```

Expected: `comm` prints nothing; `taught_in` is `[17]`; the summary and notes describe そう as hearsay only, apart from one pointer to the "looks like" lesson.

- [ ] **Step 7: Commit** — `Split "looks like" そう out of よう・みたい・そう・らしい`.

### Task 2: Split ながら into `nagara`

**Files:**
- Modify: `data/grammar.json` (`temiru`; new `nagara` lesson placed directly after it)
- Modify: `App/AuxiliariesPage.swift:51`
- Modify: `Packages/VerbKit/Sources/VerbKit/Models/CommonMistakes.swift`
- Test: `RealJLPTDataTests.swift`, `RealNuanceDataTests.swift`, `RealAuxiliaryLessonsTests.swift`, `RealGrammarDataTests.swift`

**Interfaces:**
- Produces: lesson id `nagara`, title `〜ながら`, `jlpt` N4, `taught_in` genki-2 lesson 18, `related` `["temiru"]`.

- [ ] **Step 1: Update the tests first**
  - `RealJLPTDataTests`: add `"nagara": .n4`.
  - `RealNuanceDataTests` verb-page list: insert `"nagara"` after `"temiru"`.
  - `RealAuxiliaryLessonsTests`: add `("nagara", .n4)` to `testTheFourLessonsExistWithTheAgreedLevels` (rename it `testTheAuxiliaryLessonsExistWithTheAgreedLevels`); add `XCTAssertEqual(try classes("nagara"), [.verb])`; add `("temiru", "nagara")` to the cross-link pairs.
  - `RealGrammarDataTests.testEnglishIntentFindsTheRightLessonFirst`: `"while": "nagara"`.

- [ ] **Step 2: Run `make test-swift`.** Expected: FAIL on those tests.

- [ ] **Step 3: Move the content.** From `temiru` to `nagara`, keeping ids: usages `4itzqe`, `ytcwww`; the ながら attachment row (`slots: ["stem"]`); both ながら conjugation rows; pitfalls `gbm32g`, `qpwkja`. Then `temiru`: title `てみる`, summary about てみる only, keywords without "while", "at the same time", "two things at once"; `taught_in` genki-2 lesson 13 only; add `"nagara"` to `related`. `nagara` gets a summary and keywords ("while", "at the same time", "two things at once").

- [ ] **Step 4: Update `grammarThemes`:** `"temiru#0": .meaningAndRegister` (drop `temiru#1`, `temiru#2`); add `"nagara#0": .meaningAndRegister, "nagara#1": .joining`.

- [ ] **Step 5: App link.** `App/AuxiliariesPage.swift:51`: `LessonLinks(ids: ["teiru", "teshimau", "temiru", "nagara", "sugiru"])`. Build check: `make project && xcodebuild -scheme JPVerbConjugation -destination 'generic/platform=iOS Simulator' build -quiet` (use the scheme name `make project` reports if it differs). Expected: BUILD SUCCEEDED.

- [ ] **Step 6: Run the data checks, then the id-survival `comm` from Task 1 Step 6.** Expected: PASS; `comm` prints nothing.

- [ ] **Step 7: Commit** — `Split ながら out of てみる into its own lesson`.

### Task 3: Fill in `sou-looks`, and fix `potential` and `temiru`

**Files:**
- Modify: `data/grammar.json`, `data/furigana.json` (if new kanji words)
- Modify: `CommonMistakes.swift`, `review/api/tests/items.rs`

**Interfaces:**
- Consumes: `sou-looks` from Task 1 (usage `jxrsd5` is its first usage, pitfall `vg9dbr` its first pitfall).

- [ ] **Step 1: Add the content the spec lists under "New lesson `sou-looks`".** Usages, in this order: adjectives (reword `jxrsd5`'s heading and explanation to "your impression, before you have proof"; keep its examples and add an な-adjective one), verbs (new usage holding `6jsh99` moved from `jxrsd5` plus a potential-stem example), negative (なさそう and そうじゃない), before a noun and as an adverb (そうな, そうに). Pitfalls after `vg9dbr`, in order: not for what you can plainly see (×きれいそう; かわいそう means "pitiful"; set `"wrong": "きれいそう"`), not after nouns (`"wrong": "学生そう"`), two meanings of そう (new ids, contrasts おいしそう / おいしいそう, points to the よう・みたい・そう・らしい lesson). Conjugations add `〜なさそうです`, `〜そうじゃないです`, `〜そうな`, `〜そうに`. Two or three examples per usage.
- [ ] **Step 2: `potential`:** add to usage `eza4rr` one example: an を-verb + ことができる keeping を (e.g. playing an instrument), with the English noting it keeps を, unlike the potential, which may take が.
- [ ] **Step 3: `temiru`:** add to usage `wvvdrg` one shop example: 〜てみてもいいですか with an object other than clothes.
- [ ] **Step 4: Run `python3 scripts/assign_ids.py`.** Expected: ids on every new item.
- [ ] **Step 5: `grammarThemes`:** add `"sou-looks#1": .meaningAndRegister, "sou-looks#2": .joining, "sou-looks#3": .lookAlike`.
- [ ] **Step 6: Run the data checks** (add furigana readings and update the `items.rs` count until they pass). Expected: PASS.
- [ ] **Step 7: Read every new sentence aloud as a teacher would.** Each is natural, uses Lesson 13-level vocabulary, its English matches, and no sentence is a textbook one. Fix and rerun Step 6 if not.
- [ ] **Step 8: Commit** — `そう (looks like): negatives, そうな/そうに and traps; ことができる keeps を; てみる shop example`.

### Task 4: Open PR 1

- [ ] **Step 1:** `git push -u origin HEAD` and `gh pr create` titled `Genki II L13, part 1: そう and ながら splits, and fixes`. Body: what moved (ids kept), what was added, the App link change, "Unsigned: the owner signs with make data-release.", attribution line.
- [ ] **Step 2:** Bind it with the ccd_pr tools and stop. PR 2 starts after PR 1 merges.

---

## PR 2: し and なら

Branch from `main` after PR 1 merges: `git switch -c genki-l13-shi-nara origin/main` (use a new worktree if this one is in use). If `grammar.json` conflicts later, run `make data-merge`.

### Task 5: New lesson `shi`

**Files:** `data/grammar.json` (placed directly after `node`), `data/furigana.json`, `CommonMistakes.swift`, `RealJLPTDataTests.swift`, `RealNuanceDataTests.swift`, `review/api/tests/items.rs`

**Interfaces:**
- Produces: `shi`, title `〜し`, `jlpt` N4, `taught_in` genki-2 lesson 13, `related` `["node"]` (add `"shi"` to `node`'s `related`).

- [ ] **Step 1: Tests first:** `RealJLPTDataTests` add `"shi": .n4`; `RealNuanceDataTests` verb-page list insert `"shi"` after `"node"`.
- [ ] **Step 2: Run `make test-swift`.** Expected: FAIL on those tests.
- [ ] **Step 3: Write the lesson** from the spec's "New lesson `shi`": four usages; attachment rows for verb and i-adjective (short form + し; verb row `slots: ["plain", "plainNeg", "plainPast", "plainPastNeg"]`, `then: "し"`, like `node`), na-adjective and noun (だし / だったし / じゃないし); pitfalls ×おもしろいだし (`wrong`), ×好きし / ×学生し (`wrong: "好きし"`); conjugations: `〜し` casual, `〜ですし / 〜ますし` polite; keywords ≥2 ("and what's more", "reasons", "because", "for one thing"). Then `python3 scripts/assign_ids.py`.
- [ ] **Step 4: `grammarThemes`:** `"shi#0": .joining, "shi#1": .joining`.
- [ ] **Step 5: Run the data checks.** Check `RealGrammarDataTests.testEnglishIntentFindsTheRightLessonFirst` still finds `node` for "because"; if `shi` wins, drop "because" from `shi`'s keywords. Expected: PASS.
- [ ] **Step 6: Teacher read** (as Task 3 Step 7).
- [ ] **Step 7: Commit** — `Grammar: 〜し (Genki II L13)`.

### Task 6: New lesson `nara`

**Files:** `data/grammar.json` (placed directly after `shi`), `data/furigana.json`, `CommonMistakes.swift`, `RealJLPTDataTests.swift`, `review/api/tests/items.rs`

**Interfaces:**
- Produces: `nara`, title `〜なら`, `jlpt` N4, `taught_in` genki-2 lesson 13, `related` `["particle-wa-ga"]` (add `"nara"` to `particle-wa-ga`'s `related`). Noun rule only, so it is not in the verb-page list.

- [ ] **Step 1: Test first:** `RealJLPTDataTests` add `"nara": .n4`.
- [ ] **Step 2: Run `make test-swift`.** Expected: FAIL.
- [ ] **Step 3: Write the lesson** from the spec's "New lesson `nara`": three usages (contrast, limitation, recommending), the point that the なら sentence is positive about X; attachment `word_class: "noun"`, pattern noun + なら, note on に/で/から allowed and は/が/を not; pitfall ×〜はなら / ×〜をなら (`"wrong": "〜をなら"`), noting verb + なら comes later; conjugations `〜なら` (casual and polite rows: it doesn't change); keywords ("if it's", "as for", "contrast", "only"). Then `python3 scripts/assign_ids.py`.
- [ ] **Step 4: `grammarThemes`:** `"nara#0": .joining`.
- [ ] **Step 5: Run the data checks.** Expected: PASS.
- [ ] **Step 6: Teacher read.**
- [ ] **Step 7: Commit** — `Grammar: 〜なら (Genki II L13)`.

### Task 7: Open PR 2

- [ ] Push, `gh pr create` titled `Genki II L13, part 2: し and なら`, bind with ccd_pr, stop until it merges.

---

## PR 3: adverbs and frequency

Branch from `main` after PR 2 merges: `genki-l13-adverbs-frequency`.

### Task 8: New lesson `adverb-ku-ni`

**Files:** `data/grammar.json` (placed directly after `naru`), `data/furigana.json`, `CommonMistakes.swift`, `RealJLPTDataTests.swift`, `review/api/tests/items.rs`

**Interfaces:**
- Produces: `adverb-ku-ni`, title `〜く・〜に (adjectives as adverbs)`, `jlpt` N5, `taught_in` genki-2 lesson 13, `related` `["naru"]` (add `"adverb-ku-ni"` to `naru`'s `related`). Adjective rules only.

- [ ] **Step 1: Test first:** `RealJLPTDataTests` add `"adverb-ku-ni": .n5`.
- [ ] **Step 2: Run `make test-swift`.** Expected: FAIL.
- [ ] **Step 3: Write the lesson** from the spec: usages for い-adjective + く and な-adjective + に, linking the shape to くなる / になる; attachment rows `i-adjective` (drop い + く, note いい → よく) and `na-adjective` (+ に); pitfalls いい → よく (`wrong: "いく"`), きれいに (`wrong: "きれく"`); conjugation rows `〜く` and `〜に`; keywords ("adverb", "-ly", "how", "in a way"). Then `python3 scripts/assign_ids.py`.
- [ ] **Step 4: `grammarThemes`:** `"adverb-ku-ni#0": .joining, "adverb-ku-ni#1": .joining`.
- [ ] **Step 5: Run the data checks.** Expected: PASS.
- [ ] **Step 6: Teacher read.**
- [ ] **Step 7: Commit** — `Grammar: adjectives as adverbs, 〜く・〜に (Genki II L13)`.

### Task 9: "に: how often per period" in `particle-ni-de`

**Files:** `data/grammar.json`, `data/furigana.json`, `review/api/tests/items.rs`

- [ ] **Step 1: Add a usage** at the end of `particle-ni-de`'s `usages`: heading `に: how often per period`, `jlpt` N5, explanation per the spec ((period) に (number + counter); 何回 in questions; ぐらい "about"; 〜か〜 "or"), three examples (one question with 何回, one with ぐらい, one with 〜か〜), each with `particle_blanks` marking the に after the period (`{ "particle": "に", "at": <index> }`, index of に in the sentence). Add `{ "book": "genki-2", "lesson": 13, "reviewed": false }` to `taught_in`. Then `python3 scripts/assign_ids.py`.
- [ ] **Step 2: Run the data checks.** `ParticleQuestionTests` reads the real file; it must still pass with the new blanks. Expected: PASS.
- [ ] **Step 3: Teacher read.**
- [ ] **Step 4: Commit** — `に: how often per period (一週間に三回, Genki II L13)`.

### Task 10: Final checks and PR 3

- [ ] **Step 1: Lesson 13 tags**

```bash
python3 -c "import json; print(sorted(p['id'] for p in json.load(open('data/grammar.json'))['grammar'] if any(t['book']=='genki-2' and t['lesson']==13 for t in p.get('taught_in',[]))))"
```

Expected: `['adverb-ku-ni', 'nara', 'particle-ni-de', 'potential', 'shi', 'sou-looks', 'temiru']`.

- [ ] **Step 2: No textbook sentences**

```bash
grep -c -e 'ひらがななら読めます' -e 'チリなら' -e '一週間に三回髪を洗' -e 'おもしろいし、先生はいい' -e '物価が安いし' -e '暖かそうなセーター' -e 'この本は難しくなさそう' -e '楽しく勉強しています' -e '上手に料理ができます' -e '友だちに聞いてみました' data/grammar.json
```

Expected: `0`.

- [ ] **Step 3: Open PR 3** titled `Genki II L13, part 3: adverbs and frequency`, bind with ccd_pr.
