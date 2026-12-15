# Kotoba Table review

A small site where a Japanese teacher and native-speaker friends review the app's data. Design:
`docs/superpowers/specs/2026-10-27-data-review-site-design.md`.

| Path | What |
|---|---|
| `api/` | The API: a Rust Cloudflare Worker on `review.martinloeseth.dev/api/*`, with a D1 database |
| `web/` | The pages: SvelteKit, prerendered to static files for Cloudflare Pages on `review.martinloeseth.dev` |

Everyone signs in through Cloudflare Access before reaching either. The Worker checks the Access token on every
request and looks the person up in D1. Nothing here can change `data/`: accepted work reaches the app only
through your normal signed data PRs.

## Working on it

```bash
make review-test     # Worker tests (native), page type checks and tests, build, CSP check
make review-build    # Worker bundle (review/api/build) and pages (review/web/build)
```

For the pages, `npm run dev` in `review/web` serves them with a mock API that reads the repo's own `data/`
(you're signed in as the owner; `MOCK_ROLE=reviewer npm run dev` signs you in as a reviewer, `MOCK_ROLE=teacher`
as a teacher and `MOCK_ROLE=native` as a native speaker, and
`MOCK_LOADED=1` starts with the data already loaded). `npm run build && npm run preview` serves the built site,
with its content security policy, against the same mock.

## Deploying

Both halves deploy themselves when main changes; CI never holds Cloudflare credentials.

- **Pages** (`review/web`) is connected to the repo: Cloudflare builds and deploys pushes that touch
  `review/web/`.
- **Worker** (`review/api`) uses Workers Builds: Cloudflare builds and deploys pushes that touch `review/api/`.
  `review/api/build.sh` installs Rust there first, because their build image has none. Until December 2026 it
  didn't, so every one of these builds failed and only deploys by hand reached the site.
- **Check that a merge went live:** the merge commit's "Workers Builds: kotobatable-review-api" check is green on
  GitHub, and `npx wrangler deployments list` in `review/api` shows a new deployment.
- **Database migrations** are manual, and merging deploys the Worker within minutes. When a PR adds a file under
  `review/api/migrations/`, check its note below for the order. If the migration only adds tables or columns, run
  `npm run migrate` in `review/api` from the PR's branch before merging.
- **Hash changes reset approvals.** Plan 7 (2026-11-08) made a verb's entry hash include its common phrases,
  so the first data load after that deploy gives every verb entry a new hash. Approvals of verb entries made
  before it stop counting (approve them again), and open or accepted-but-unexported changes to verb entries
  show as stale (export skips them; apply by hand or suggest again). Examples, phrases, counters and grammar
  are unaffected. Before deploying such a change, check D1 for approvals and suggestions on verb entries.
- **Second opinions (2026-11-19)** need migration `0011_opinions.sql` (`npm run migrate`), which adds the
  `opinion_requests` table. Run it **before merging**: it only adds a table and indexes, the Worker running now
  ignores them, and the site deploys itself when the PR merges. Until it runs, the new Worker fails every route
  that reads or writes the table with "the database is unavailable": `/api/review`, so item pages and the cards
  in a queue don't load and nobody can review there; `/api/inbox` (every status: the Open and Waiting filter
  reads it); `/api/decide` and withdrawing a suggestion (both close requests); `/api/replies`, so Home's
  replies section and the bell fail; and the four `/api/opinion/*` routes. Nothing else in the migration
  changes existing rows.
- **Your contributions (2026-11-28)** need migration `0012_releases.sql` (`npm run migrate`), which adds the
  `data_releases` table, `suggestions.released_in` and `suggestions.before_json`, and files every non-note
  suggestion exported before its dataset's last load under one "Earlier releases" row (shown as live in the
  app). Run it **before merging**: it is additive, the Worker running now ignores the new table and columns,
  and the site deploys itself when the PR merges. Until it runs, the new Worker fails: deciding a suggestion
  (accept or decline, a native's too: `/api/decide` writes `before_json`, also on the ones an accept declines),
  so nothing in the inbox can be decided; a load that finishes with a newer version of a file (it writes
  `data_releases`; a same-version reload still works); and `/api/contributions`, so the Your contributions
  page shows an error. Nothing else reads or writes the new columns.
- **Courses (2026-11-17)** need migration `0013_courses.sql` (`npm run migrate`). Run it just before or right
  after merging: until it runs, the course routes (`/api/courses`, `/api/course*`) fail with "the database is
  unavailable" and every other page works. `GET /api/books` reads the textbooks from the grammar's stored
  `books`, which a load now keeps: until grammar is loaded again, it answers 409 "grammar isn't loaded".
- **Course review (2026-12-09)** needs migration `0014_course_reads.sql` (`npm run migrate`), which adds the
  `course_reads` table, the column `course_comments.kind` (`comment`, or `changes` for the message that sent a
  course back) and an index on `course_comments.author`. Run it **before merging**: it is additive, the Worker
  running now ignores all three, and the site deploys itself when the PR merges. Until it runs, the new Worker
  answers "the database is unavailable" on every route that opens a single course (`/api/course`, its checks,
  and creating, saving, deleting, sending, taking back, editing, approving, asking for changes and commenting,
  so the builder and the review page don't load), and on `/api/replies`, so the bell, the Replies page and Home's
  replies fail too. The list on Courses and the inbox still work. Nothing in it changes existing rows.
- **Natives (2026-11-11)** need migration `0010_native_role.sql` (`npm run migrate`), which rebuilds `users`
  with every row kept so the role can be `native`. Either order is safe; until it runs, making someone a
  native fails with "the database is unavailable". (`0009` belongs to the settings step; wrangler applies
  whichever is missing.)
- **Settings and onboarding (2026-11-11)** need migration `0009_user_settings.sql` (`npm run migrate`). Run it
  just before or right after merging: until it runs, `/api/settings` fails, so shortcuts stay on and no tour or
  tips appear; every other page works. The Account page moved to `/settings` (`/account` redirects).
- **Reply alerts (2026-11-10)** need migration `0008_thread_reads.sql` (`npm run migrate`), which adds the
  `thread_reads` table and marks every thread people are already in as read. Run it just before or right after
  merging: until it runs, `/api/replies` fails and the bell stays empty, and every other page works.
- **Roles (2026-11-09)** need migration `0007_teacher_role.sql` (`npm run migrate`), which rebuilds `users`
  with every row kept. Run it just before or right after merging: either order is safe, but until it runs,
  making someone a teacher fails with "the database is unavailable". The
  inbox moved from `/admin/inbox` to `/inbox` and its API from `/api/admin/inbox` and `/api/admin/decide` to
  `/api/inbox` and `/api/decide`, so teachers reach it through the email-PIN sign-in. You decide through that
  sign-in too now. Open suggestions you wrote yourself wait for a teacher.

## Loading data

The site shows the published data, not the repo's working copy. After a data PR merges (and is signed), open
**Reviewers → Published data → Load published data**. The Worker fetches each file from GitHub's main branch,
checks your signature and each file's hash, and refuses a file that is older than the one already loaded. A
refused file keeps its previous version, and the page shows why.

Workers Free allows about 10 ms of CPU per request, so a big file loads in several requests: one to begin,
one per slice of about 24 KB (verbs.json takes about 18), and one to finish, which swaps the new data in at
once. Reviewers never see a half-loaded file. Closing the page mid-load leaves the previous version; press
the button again.

Never do these:

- Add a sign-in bypass to the Worker, even for local development. Use the mock.
- Trust an identity header such as `Cf-Access-Authenticated-User-Email`. Only the verified token counts.
- Put a Cloudflare API token, the team domain, the AUD tags or anyone's email in the repo.

## Setting it up (owner, once)

Each step says what to do and what you should see.

1. **D1 database** (done: `kotobatable-review`, its id is in `api/wrangler.toml`). Create the tables:
   `cd review/api && npm install && npm run migrate`. You should see `0001_users_and_audit.sql ✅`.
2. **Sign-in methods.** Zero Trust → Settings → Authentication → Login methods:
   - **One-time PIN**: add it if it isn't there. Reviewers use it.
   - **GitHub**: add it. On GitHub, github.com/settings/developers → **OAuth Apps** → New OAuth App (not a
     GitHub App): homepage `https://review.martinloeseth.dev`, authorization callback URL the one Cloudflare
     shows (`https://<team>.cloudflareaccess.com/cdn-cgi/access/callback`). Generate a client secret and put
     the client ID and secret into Cloudflare only. **Test** should show your GitHub profile.
   - Make sure your GitHub account signs in with a passkey: that's what protects the admin pages.
3. **Access application "Kotoba Table review"**: Zero Trust → Access → Applications → Add → Self-hosted.
   Domain `review.martinloeseth.dev`, no path. Session 24 hours. Login methods: One-time PIN and GitHub.
   Policy "Reviewers": Allow, Include → Emails → your email and each reviewer's. Copy the application's
   **AUD tag** into your password manager as `ACCESS_AUD`.
4. **Access application "Kotoba Table review admin"**: another self-hosted application on the same domain
   with the paths `admin` and `api/admin`. Session 24 hours. Login method: **GitHub only**. Policy "Owner":
   Allow, Include → Emails → the email on your GitHub account, and Require → Login Methods → GitHub. Copy its
   AUD tag as `ACCESS_ADMIN_AUD`. Access uses the most specific path, so `/admin` and `/api/admin/*` get this
   application and everything else gets step 3's. GitHub reports your **primary** email: use that one address
   in both policies and in step 7, or the admin pages say "That account does not have access".
5. **Worker secrets and first deploy**, in `review/api` (later deploys are automatic, see Deploying):
   ```bash
   npx wrangler secret put ACCESS_TEAM_DOMAIN   # yourteam.cloudflareaccess.com
   npx wrangler secret put ACCESS_AUD
   npx wrangler secret put ACCESS_ADMIN_AUD
   npm run deploy
   ```
   In the dashboard, Workers → `kotobatable-review-api` → Settings → Domains & Routes: the route
   `review.martinloeseth.dev/api/*` is there, and `workers.dev` and preview URLs are off.
6. **Pages** (first deploy; later ones are automatic once the project is connected to the repo), in `review/web`: `npm run build`, then
   `npx wrangler pages project create kotobatable-review --production-branch main` (once) and
   `npx wrangler pages deploy build --project-name kotobatable-review`. In the dashboard, add the custom
   domain `review.martinloeseth.dev` to the project, and turn preview deployments off (or put
   `*.kotobatable-review.pages.dev` behind an Access application that allows only you).
7. **Make yourself the admin** (your email is typed here, never committed):
   ```bash
   npx wrangler d1 execute kotobatable-review --remote --command \
     "INSERT INTO users (email, display_name, role, active, created_at) VALUES ('<your email, lowercase>', 'Martin', 'admin', 1, datetime('now'))"
   ```
8. **Smoke test**, in a private window:
   - `https://review.martinloeseth.dev`: sign in with the email PIN, see "Nothing is waiting for you yet."
   - Click **Reviewers**: GitHub sign-in (passkey), then the reviewers list with you in it.
   - `curl -i https://review.martinloeseth.dev/api/me` without a session: a redirect to Access, or 401/403,
     never 200.

## Adding and removing reviewers

- **Add:** put their email in the "Reviewers" policy (step 3), then add them on the Reviewers page. Both are
  needed: Access lets them reach the site, the Reviewers page lets them use it.
- **Remove:** Deactivate them on the Reviewers page, remove them from the policy, and revoke their session
  under Zero Trust → Users. Deactivating takes effect immediately, even before the session ends.
- **Teachers:** on the Reviewers page, set **Can** to "also accept suggestions". A teacher accepts and
  declines other people's suggestions in the inbox, exactly as you do; one teacher's acceptance is enough.
  Teachers sign in like every reviewer (email PIN, the "Reviewers" policy): the admin application (step 4)
  stays yours alone, so reviewers, queues, stamps and export are still owner-only. "Credited as" (how the app
  and the public repo name them) is separate; set it to "a teacher" too if that's how they should be credited.
- **Natives:** set **Can** to "also accept Japanese fixes". A native accepts, edits then accepts, or declines
  other people's changes to existing items when every field the change edits is Japanese text (a sentence,
  reading, kana, spelling or counter) plus any furigana it adds. Anything that also touches English, a
  choice or an id, and every addition, removal and note, still waits for a teacher or you; the inbox says so
  on those, and the Worker refuses them. Their Edit then accept offers only the Japanese fields. The Worker
  judges a change against the data as loaded now, so a change whose item later changed in another field
  goes to a teacher.
- **Nobody decides their own suggestion**, you included: a teacher decides yours, and you or another teacher
  decide a teacher's. Each can still withdraw their own.

## Reviewing

Reviewers work on any item they open, and on the queues you build for them. On every entry and every part of
one (each example, common phrase, usage, pitfall and thing counted) they can:

- **Looks right**: stamps their red 確認 seal. An approval counts only while the item is unchanged; after you
  load new data that changes it, it shows as "<name> approved an earlier version". Approving a usage or pitfall
  covers the examples inside it, so editing one of those examples also makes it an earlier version.
- **Suggest a change**: a form with only the fields that can change. Ids, and the spellings ids are built from
  (a verb's dictionary form and kanji, a word's class and dictionary form), never change here. Kanji with no
  furigana ask for a reading. Editing a sentence keeps the particle blanks that still line up and drops the
  others; the suggestion says how many to mark again at export.
- **Suggest removing it** (with an optional reason) or **Leave a note** (for anything the form can't
  change).
- **Not sure, skip** (in a queue only).

Everyone sees everyone's seals and suggestions, by display name. A suggestion made against data that has since
changed shows "Changed since"; one whose item left the data shows "No longer in the data".

**Replies.** You're told when someone else comments in a thread you started or commented in, and when a teacher
or Martin accepts or declines your suggestion. Second opinions add four more: the person asked is told, the
authors of the suggestions open at that time are told, the asker and those authors are told the answer, and
the person asked is told if it is cancelled. They point at the item's oldest open suggestion when it was
asked, and opening that thread marks them read. Your own comments and decisions never count. A red count on the
bell in the header shows how many are new. On a computer the bell opens the newest; on a phone it goes to the
Replies page (New and Earlier). Home lists new replies too. Opening a thread marks it read and shows a red "New
since your last visit" line above what's new. Nothing is pushed: the site checks when a page opens.

**Settings** (the name in the header) holds your name, your public credit, your role and Help: Show the tour
again, Tips on pages and Keyboard shortcuts. Switches save as you change them.

**Keyboard shortcuts** work on the queue page on a computer: A Looks right, S Suggest a change, X skip, N note,
U undo, J/→ and K/← move, O open the entry, R reply, Esc cancel, ⌘Enter (Ctrl+Enter) send, ? help. Letters do
nothing while you type in a field; removal has no shortcut. Settings can switch them off.

**First run.** On a computer, Home welcomes a new reviewer; the five-step tour (the item list, the item, Looks
right, Suggest a change, the bell) runs the first time they open a queue, skipping any step whose button isn't on
the page. On a phone, four cards replace both. Skip ends either. One-time tips appear on the inbox and on threads.
Show the tour again (Settings › Help) brings the welcome back next time Home opens.

**The inbox** (Inbox in the header, for teachers and you) shows each change as a red-pen correction, grouped by item so
counter-suggestions sit side by side. For each one: **Accept**, **Edit then accept** (fix it before accepting;
this is the only way to accept a change made against older data), **Reply**, or **Decline**. Accepting the
removal of a whole verb or word asks you to confirm, because saved favourites, quiz history and widgets that
point at it are dropped when it is exported. Your own suggestions show without these buttons: someone else decides them.

The inbox has four lists: Open, **Waiting for an opinion**, Accepted and Declined. Open leaves out items
someone has been asked about; Waiting shows only those. When an item has two or more open changes or removals,
the group says "… disagree. Accepting one declines the other(s)." Accepting one does that: the others are
declined with the comment "Declined: <name>'s suggestion was accepted instead." You decline only what you may
decide, so your own suggestions stay open, and a native's accept leaves alone any that aren't Japanese-only.

**Second opinions.** Teachers and you can ask one person what they think of an item's open suggestions. On
the inbox, each group with open suggestions has an "Ask for a second opinion" button; it opens a panel listing
anyone active except yourself and the authors of that item's open suggestions (natives and reviewers can be asked
too). You add an optional question. An item has one open request at a time, and notes don't count: an item with
only a note open can't be asked about. The person asked gets it under Replies and answers on the item page by
picking a suggestion (not their own, and not a note) or **Neither** (a reason is required for Neither; otherwise
it is optional). You can cancel while it waits. The opinion is advice: a teacher or you still decide. When the
item's last open suggestion is decided or withdrawn, its unanswered request closes (`closed_at`, in the same
write); nobody is told, the person asked sees "Already decided", and a later suggestion on the item starts
afresh in Open and can be asked about again.

**Your contributions** (in the header, for everyone) shows what you suggested: counts, then your changes
grouped by release ("Live in the app", newest first), then "Accepted, in the next release", "Waiting for a
decision", "Declined" with the reason, and "Notes accepted", the credit the app shows, and counts by data set.
Accepted notes stay "Accepted" in their own section: they never ship, so they aren't waiting for a release.
Deciding stores the item's text at that moment, so a release shows what changed and a declined change shows
what it was declined against. The reason is the decider's reply sent with the decline: on the inbox, text in a
card's reply box goes with **Decline** (the button reads "Decline with reply"). "{n} replies" counts other
people's comments only.

Accepting only marks a suggestion accepted: nothing reaches
`data/` until the export step (plan 6), and then only through your normal signed data PRs.

## Courses

Courses in the header lists yours (a draft of your own is the only thing you can edit), the courses waiting
for a teacher, and the ones in the app. Everyone signed in can read them and write their own. There
are three ways to start one:

- **From scratch**: a title, then lessons you add.
- **Follow a textbook**: lessons numbered like the book your students use. A course stores the book's id and
  lesson numbers only, never the book's text or examples.
- **Copy a course** in the app: it becomes your own draft and credits the original author as text ("Copied from
  ... by ..."); later changes to either don't reach the other. Items no longer in the data are left out, and
  the page says how many.

**The builder** (opening a course) saves as you go: about a second after your last change the header says
"Saved", and leaving the page saves first (if saving fails it says so, keeps your work on screen and offers
Try again). A course has lessons; each has a title, what learners can do after it, a note for learners
(optional) and its items in teaching order, which you reorder with the arrows or by dragging. Lessons move earlier
or later with their Earlier and Later buttons. Every kanji gets furigana. A lesson can't be saved without a title, and holds at most 80 items. Once a
course is sent for review, approved or withdrawn it is read-only.

**Adding from the data.** A course holds only what is loaded in the app: verbs, words, grammar points,
counters and example sentences. On a computer, the "Add from the data" panel beside the lesson searches by
English, kana, kanji or romaji, narrowed by the kind chips (All, Verbs, Words, Grammar, Counters, Examples).
**+ Add** puts the item at the end of the lesson and the button then reads Added. On a phone, a lesson's Add
opens a page of its own where the button toggles (press Added to take it out again), with the number of items
in the lesson and Done at the bottom. Something missing? "Suggest adding it" opens the suggest page for the
kind you picked (words when none).

**Proposing a new grammar point.** A point that isn't in the app can still go in a lesson. In "Add from the data",
with Grammar chosen or when a search finds nothing, **Propose a new grammar point** opens a form (the same as
suggesting one: id, title, summary, level, a usage and an example, with a preview and a question for any kanji
that has no reading yet). The search text becomes the title. Write your own explanation and example, never a
textbook's. **Propose and add to lesson** sends it to the inbox like any suggestion and puts it in the lesson as
"Proposed"; the page then offers **Back to the lesson** and **Withdraw the proposal**. Errors, for example an id
that is taken, show the Worker's own message and keep what you typed. The builder saves what is waiting before it
leaves for the form, and stays if that save failed, saying "Not saved yet, so this page stayed open." next to the
link. The lesson list beside the form shows the new point once it is sent, and follows a withdraw.

The pill on the item says where it is: **Proposed · waiting for a teacher** (dashed), **Accepted · in the data with
a later release**, **Declined · remove it or propose again**, **Withdrawn · remove it or propose again** (proposing
the same id again from the lesson puts the new suggestion in the same place). Once a release has put the point in
the app it is a normal item and has no pill. **Withdraw the proposal** (while it is open) withdraws the suggestion
and takes the item out; pressing × only removes the item and leaves the suggestion open in the inbox. The propose
answer names the suggestion it linked (`"proposed": <id>`), and the page finds its item by that id. A teacher or
Martin who looks at the course from the review page gets a link to the inbox from an open one, and the inbox card
links to the course (its review page when it is someone else's, in review or approved). Teachers and Martin see the
course's title and lesson number on the proposal in the inbox, even while the course is a private draft; that is
the only place a draft's title is shown to them.

**Sending for review.** **Send for review** in the builder's header saves what is on screen, then shows the
approval checks and a required tick: "Nothing here is copied from a textbook: titles, goals and notes are my own
words." A failing check blocks sending (in the Worker too), except one marked "Still needed before approval": a
course may be sent while a proposal is still waiting for a teacher, but it can't be approved until that is
accepted (or you remove it), and a declined or withdrawn proposal blocks both. The info lines never block. Send
puts the course in review, where it is read-only and a teacher or Martin approves it, or asks you for changes with
a comment. If saving fails, nothing is sent. **Take back to edit** returns an in-review course to a draft.

**What reviewers said** shows in the builder, above the lessons: what you were asked to change first, until you
send the course again, then the comments on the course and on each lesson. A comment on a lesson you have since
removed stays, under the course's own, marked "On a lesson that was removed".

**Deciding.** Approve and Ask for changes apply to the version on the reviewer's screen: if the author took the
course back and sent it again meanwhile, nothing is decided and the page asks for a reload.

**Editing an approved course.** **Edit** on an approved course of yours asks first: your changes wait until a
teacher or Martin approves them again, and the approved version stays in the app meanwhile (or, if it hasn't been
exported yet, still goes out with the next data release). The course becomes a draft that says so; send it for
review again when it is ready.

The checks, approving, asking for changes and commenting are in the Worker (`/api/course/submit`, `/unsubmit`, `/edit`, `/checks`, `/approve`, `/changes`, `/comment`); the review page for them is `/courses/review`.

## Queues

Reviewers → Queues builds a queue from a dataset, the kinds of item, JLPT levels, "Never approved", or pasted
ids (one per line; the preview lists the lines that matched nothing). A queue holds at most 500 items. Each item
can carry your question for reviewers ("Is this natural?"), and you can remove items, rename a queue, or archive
it (it leaves reviewers' home page). Reviewers see every open queue on their home page with their own progress:
an item is done for them once they approved it, suggested something, or skipped it, and an item that left the
data counts as done for everyone.

After the PR that adds the review tables merges, run `npm run migrate` in `review/api` once (migration
`0004_review.sql`), then wait for Workers Builds and Pages to deploy.

## Adding

Reviewers can suggest new items, and you rule on them in the same inbox:

- **New parts:** every list on an item page that can take more ends with a button: "Add an example", "Add a
  common phrase", "Add a thing counted", "Add a usage", "Add a pitfall". The examples under a usage or pitfall
  have their own button. New parts go at the end of their list. "Compared with" examples can't be added.
- **New entries:** each browse page has "Suggest a new verb" (or word, counter, grammar point). Its form asks only
  for what the app can't work out:
  - For a verb, that's its dictionary form, meaning, notes, the nine basic forms (ます, て, plain, and their
    negatives and pasts), and one first example.
  - A word needs its class, dictionary form, meaning and level.
  - A grammar point comes with one usage and one example, because the app needs them.
  - A counter's symbol starts as `number` for you to change.

  The other conjugations, a counter's readings and distractors, and word forms are filled in by `update_data.py`
  when you export.
- **Ids are given when the suggestion is made and kept through export:**
  - A part gets a 6-character stable id.
  - A verb gets its kana, or `kana:kanji` when that kana is already a verb with other kanji. A verb already
    loaded with the same kana and kanji, or a kana-only duplicate, is refused.
  - A word gets `class:dictionary form`.
  - A counter or grammar point gets the id the reviewer types.

  Suggesting an entry someone else already suggested is refused, with a pointer to the earlier suggestion. Sending
  your own pending entry again returns it unchanged; a changed version is refused until you withdraw the first.
- **Links from the inbox:** a new part opens the item page at the part it goes under, and a new entry opens its
  list of suggested additions.
- **In the inbox:** an addition shows the new item itself, marked "New". Edit then accept fills its add form
  from the proposal and keeps its ids. If the place it was added to leaves the data, it shows "No longer in the
  data" and plain Accept is refused. After you export and reload, it shows "Now in the data".

After the PR that adds suggested additions merges, run `npm run migrate` in `review/api` once (migration
`0005_additions.sql`). It rebuilds the suggestions table and keeps everything already stored.

## Exporting

Accepted work reaches the app through an ordinary data PR that you make with `make review-pull`. The site never
writes to the repository: the command reads from the site with a read-only token and does everything else on
your Mac.

**Credits.** Each reviewer is credited by role: "a teacher" or "a native speaker", which you set on the admin
page. A reviewer can choose a public name on their account page; it then appears in stamps and PR summaries
instead of the role. Emails never leave the site.

**Stamps.** On the Export page, "Ready to stamp" lists what can take a stamp now: counters, grammar points,
verbs and words whose every part has a current approval, with nothing open, and verb example sentences with
a current approval of their own. A verb's stamp covers its meaning, notes and common phrases; each example
sentence is stamped on its own, so the list groups a verb's ready examples under it, with "Stamp all". A
stamp names the most senior reviewer who approved (owner, then teacher, then native speaker) and becomes a
`review` stamp in the data at the next pull.

**Setting it up (once):**

1. In Zero Trust, create a service token (Access → Service credentials). Keep its client id and secret.
2. Add a third Access application for the path `review.martinloeseth.dev/api/export` with one policy: action
   Service Auth, include that service token. Copy its AUD tag.
3. Give the Worker two secrets, `ACCESS_EXPORT_AUD` (that AUD tag) and `ACCESS_EXPORT_CLIENT_ID` (the token's
   client id), with `npx wrangler secret put` in `review/api`. Without them, `/api/export` answers 403. After
   deploying, try `make review-pull` once: if it reports a 403, the token's `common_name` isn't the client id
   the Worker expects.
4. Store the token in your Keychain:

   ```bash
   security add-generic-password -s kotobatable-review-export -a client-id -w
   security add-generic-password -s kotobatable-review-export -a client-secret -w
   ```

5. Run `npm run migrate` in `review/api` for migration `0006_export.sql` (credits, stamps, exported marks).

**Each time:**

1. Load the published data on the admin page, so the site's copy matches `main`. If `main` has unreleased data
   changes, run `make data-release` first.
2. In a clean checkout, run `make review-pull`. It starts `review-pull/<date>` from `origin/main`, writes the
   accepted changes, additions, removals, readings and stamps, runs `update_data.py`, commits, and prints a PR
   summary. Anything it couldn't apply is listed under "Skipped". If the site's copy of a file is older than
   `main`, it stops without writing anything.
3. Push the branch and open the PR with the summary. It isn't signed; `make data-release` signs merged batches.
4. After it merges, open Export on the admin page, paste the summary's last line ("Site suggestion ids: …
   Stamp ids: …") and press "Tick these", then "Mark ticked as exported". Only what the pull wrote is marked;
   anything it skipped, or anything accepted since, stays waiting for the next pull.
5. After `make data-release` merges, open Reviewers › Published data › Load published data. A load that finishes
   with a newer signed version of a file records the release (labelled with the UTC day it was first loaded,
   `YYYY.MM.DD`, then `-2`, `-3`) and moves that data set's exported changes to "Live in the app". Mark a batch
   exported **before** the next `make data-release`: otherwise its changes are credited to the release after.
   A same-version reload records nothing.

A change the pull skips as "the data changed since it was accepted" was built against older data: apply it by
hand or have it suggested again. Accepting a change or removal declines the item's other open ones, so two
accepted changes to one item only both land when they were accepted before the other was open, or when the
decider couldn't decline the other (a native and a change outside the Japanese fields); then changes to
different fields both land, and if they set the same field differently, the later one is skipped.

A change to an entry that already had a stamp removes that stamp ("needs a new review"); stamp it again once it
is approved.
