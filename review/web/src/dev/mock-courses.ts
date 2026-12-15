// The mock's course routes (review/api's course_routes.rs): courses kept in memory for one dev-server run,
// with the same JSON shapes and the main rules (only the author edits, only drafts are edited, only loaded data
// goes in). The Worker's tests are the real contract.
import type { Reply } from './mock-review.ts';

// The mock reads loosely typed JSON.
type Json = { [key: string]: any };
type Entry = { item_id: string; title: string; subtitle?: string; jlpt: string | null; json: Json };
type User = { email: string; display_name: string; role: string; public_role: string; public_name: string | null };
type Ref = { dataset: string; kind: string; item_id: string };
/** A lesson item: where it lives, and the suggestion id when it is a grammar point proposed from the course. */
type Item = Ref & { proposal?: number };
type Lesson = { id: string; title: string; goal: string; note: string; textbook_lesson: number | null; items: Item[] };
type Comment = { id: number; course_id: string; lesson_id: string | null; kind: 'comment' | 'changes'; author: string; body: string; created_at: string };
type Course = {
	id: string;
	title: string;
	summary: string;
	author: string;
	status: 'draft' | 'in_review' | 'approved' | 'withdrawn';
	follows_book: string | null;
	copied_from: { title: string; author: { name: string | null; role: string } } | null;
	own_words_at: string | null;
	approved: Json | null;
	approved_by: string | null;
	approved_at: string | null;
	submitted_at: string | null;
	exported_at: string | null;
	withdrawn_at: string | null;
	created_at: string;
	updated_at: string;
	lessons: Lesson[];
};

/** What the course mock needs of the review mock's suggestions (`/api/add`, `/api/suggest/withdraw`). */
export type ProposalStore = {
	/** `POST /api/add` as the signed-in user: 201 new, 200 their own identical open one, or the Worker's error. */
	add: (body: Json) => [number, unknown];
	withdraw: (id: number) => [number, unknown];
	/** A suggestion's status, and (for an accepted one) the title and level the data will get. */
	info: (id: number) => { status: string; title: string; jlpt: string | null } | undefined;
	/** A made-up suggestion, for the seeds. */
	seed: (fields: Record<string, string>, author: string, status: string) => number;
};

export type CourseContext = {
	proposals: ProposalStore;
	entries: (dataset: string) => Entry[];
	isLoaded: (dataset: string) => boolean;
	/** The `books` of the loaded grammar.json, or undefined while grammar isn't loaded. */
	books: () => Json[] | undefined;
	users: User[];
	me: User;
};

const KINDS = ['verb', 'word', 'grammar', 'counter', 'example'];
const MAX_LESSONS = 60;
const MAX_ITEMS = 80;
const MAX_TEXT = 2000;
const SEARCH_LIMIT = 40;
const ALPHABET = 'abcdefghjkmnpqrstuvwxyz23456789';

/** The course kind of a (dataset, kind), as course_store.rs's `course_kind`. */
function courseKind(dataset: string, kind: string): string | undefined {
	if (kind === 'entry') return { verbs: 'verb', words: 'word', grammar: 'grammar', counters: 'counter' }[dataset];
	if (kind === 'example' && ['verbs', 'grammar', 'counters'].includes(dataset)) return 'example';
	return undefined;
}

const sameRef = (a: Ref, b: Ref) => a.dataset === b.dataset && a.kind === b.kind && a.item_id === b.item_id;

const randomId = () => Array.from({ length: 6 }, () => ALPHABET[Math.floor(Math.random() * ALPHABET.length)]).join('');

export function courseMock(ctx: CourseContext) {
	const now = () => new Date().toISOString();
	const courses: Course[] = [];
	const fresh = (ids: string[]) => {
		let id = randomId();
		while (ids.includes(id)) id = randomId();
		return id;
	};
	const lesson = (title: string, goal: string, items: Ref[], textbook: number | null = null): Lesson => ({
		id: fresh([]),
		title,
		goal,
		note: '',
		textbook_lesson: textbook,
		items
	});
	const verb = (item_id: string): Ref => ({ dataset: 'verbs', kind: 'entry', item_id });
	const seedAt = '2026-11-20T09:00:00.000Z';
	/** A grammar point proposed from a lesson, in the given state (the seeds below). */
	const proposed = (id: string, title: string, author: string, status: string): Item => ({
		dataset: 'grammar',
		kind: 'entry',
		item_id: id,
		proposal: ctx.proposals.seed(
			{ id, title, summary: 'Seeded for the dev site.', jlpt: 'N4', usage_heading: 'Use', usage_explanation: 'Explained in my own words.', example_jp: `${title}。`, example_en: 'An example.' },
			author,
			status
		)
	});
	const base = { copied_from: null, approved: null, approved_by: null, approved_at: null, submitted_at: null, exported_at: null, withdrawn_at: null, own_words_at: null, follows_book: null, created_at: seedAt, updated_at: seedAt };
	courses.push({
		...base,
		id: 'mine01',
		title: 'Eating out',
		summary: 'Ordering food and drink.',
		author: ctx.me.email,
		status: 'draft',
		lessons: [
			lesson('At the table', 'Say what you eat and drink', [verb('たべる'), verb('のむ')]),
			// One proposal waiting and one declined, so the builder shows both pills.
			lesson('Trying things', 'Say what you tried', [proposed('temiru-demo', 'てみる', ctx.me.email, 'open'), proposed('bakari-demo', 'ばかり', ctx.me.email, 'declined')])
		]
	});
	// Approved but never exported, so its Edit confirm says the approved version still goes out.
	courses.push({
		...base,
		id: 'mine02',
		title: 'Getting around',
		summary: 'Going places.',
		author: ctx.me.email,
		status: 'approved',
		own_words_at: seedAt,
		approved_by: ctx.me.email === 'keiko@example.com' ? 'owner@example.com' : 'keiko@example.com',
		approved_at: seedAt,
		submitted_at: seedAt,
		lessons: [lesson('On the way', 'Say where you go', [verb('いく')])]
	});
	const approvedLessons = [lesson('Daily routine', 'Talk about the day', [verb('おきる')])];
	courses.push({
		...base,
		id: 'appr01',
		title: 'Daily life',
		summary: 'Everyday verbs.',
		author: 'keiko@example.com',
		status: 'approved',
		own_words_at: seedAt,
		approved_by: 'owner@example.com',
		approved_at: seedAt,
		submitted_at: seedAt,
		lessons: approvedLessons
	});
	courses.push({
		...base,
		id: 'revw01',
		title: 'Travel phrases',
		summary: '',
		author: 'hana@example.com',
		status: 'in_review',
		own_words_at: seedAt,
		submitted_at: seedAt,
		lessons: [lesson('At the station', 'Get a ticket', [verb('いく')])]
	});
	// In review with a proposal still waiting: it can be sent, not approved.
	courses.push({
		...base,
		id: 'revw02',
		title: 'Particles in practice',
		summary: '',
		author: 'hana@example.com',
		status: 'in_review',
		own_words_at: seedAt,
		submitted_at: seedAt,
		lessons: [lesson('Showing contrast', 'Say what you do and what you don\'t', [verb('いく'), proposed('nagara-demo', 'ながら', 'hana@example.com', 'open')])]
	});

	// What was asked for on the viewer's draft, so the builder has something to show.
	const reviewer = ctx.me.email === 'keiko@example.com' ? 'owner@example.com' : 'keiko@example.com';
	const comments: Comment[] = [
		{ id: 2, course_id: 'mine01', lesson_id: courses.find((c) => c.id === 'mine01')!.lessons[0].id, kind: 'comment', author: reviewer, body: 'Good order.', created_at: seedAt },
		{ id: 3, course_id: 'mine01', lesson_id: null, kind: 'changes', author: reviewer, body: 'Please add 飲む to the first lesson.', created_at: seedAt },
		{ id: 1, course_id: 'revw01', lesson_id: courses.find((c) => c.id === 'revw01')!.lessons[0].id, kind: 'comment', author: 'keiko@example.com', body: 'Maybe add 皿 for the ticket machine.', created_at: seedAt }
	];
	let nextComment = 4;
	const isOwner = () => ctx.me.role === 'admin';
	const nameOf = (email: string | null) => (email ? (ctx.users.find((u) => u.email === email)?.display_name ?? '') : null);
	const visible = (c: Course) => c.status !== 'draft' || c.author === ctx.me.email || isOwner();
	const find = (id: string | null) => courses.find((c) => c.id === id);

	const entryOf = (r: Ref) => (ctx.isLoaded(r.dataset) ? lookup(r) : undefined);
	/** A proposal item that isn't in the loaded data yet: what its suggestion says. A loaded item ignores it. */
	const proposalOf = (r: Item) => (r.proposal !== undefined && !entryOf(r) ? ctx.proposals.info(r.proposal) : undefined);
	function lookup(r: Ref): { title: string; subtitle: string; jlpt: string | null } | undefined {
		const entries = ctx.entries(r.dataset);
		if (r.kind === 'entry') {
			const e = entries.find((x) => x.item_id === r.item_id);
			return e && { title: e.title, subtitle: e.subtitle ?? '', jlpt: e.jlpt };
		}
		for (const e of entries) {
			const ex = (e.json.examples as Json[] | undefined)?.find((x) => x.id === r.item_id);
			if (ex) return { title: ex.jp ?? '', subtitle: ex.en ?? '', jlpt: e.jlpt };
		}
		return undefined;
	}
	/** The inverse of `courseKind`: a snapshot item `{kind, id, in?}` back to where it lives. */
	const refOf = (i: { kind: string; id: string; in?: string }): Ref =>
		i.kind === 'example'
			? { dataset: i.in ?? '', kind: 'example', item_id: i.id }
			: { dataset: { verb: 'verbs', word: 'words', grammar: 'grammar', counter: 'counters' }[i.kind] ?? '', kind: 'entry', item_id: i.id };
	/** The approved snapshot as the Worker builds it (`approved_snapshot`): items are `{kind, id, in?}`, levels
	 * the items' JLPT levels, N5 first. */
	function snapshot(c: Course): Json {
		const levels = [...new Set(c.lessons.flatMap((l) => l.items.map((r) => entryOf(r)?.jlpt ?? proposalOf(r)?.jlpt)).filter((x): x is string => Boolean(x)))].sort().reverse();
		return {
			id: c.id,
			title: c.title,
			summary: c.summary,
			levels,
			copied_from: c.copied_from,
			follows: c.follows_book ? { book: c.follows_book } : null,
			lessons: c.lessons.map((l) => ({
				id: l.id,
				title: l.title,
				goal: l.goal,
				note: l.note || null,
				textbook_lesson: l.textbook_lesson,
				items: l.items.map((r) => {
					const kind = courseKind(r.dataset, r.kind) ?? 'verb';
					return kind === 'example' ? { kind, id: r.item_id, in: r.dataset } : { kind, id: r.item_id };
				})
			}))
		};
	}
	for (const c of courses) if (c.status === 'approved') c.approved = snapshot(c);

	const itemJson = (r: Item) => {
		const found = entryOf(r);
		const proposal = proposalOf(r);
		return {
			dataset: r.dataset,
			kind: r.kind,
			item_id: r.item_id,
			course_kind: courseKind(r.dataset, r.kind) ?? 'verb',
			// An accepted point takes its title and level from what was accepted; otherwise the title is the proposal's.
			title: found?.title ?? proposal?.title ?? r.item_id,
			subtitle: found?.subtitle ?? '',
			jlpt: found?.jlpt ?? (proposal?.status === 'accepted' ? proposal.jlpt : null),
			loaded: Boolean(found),
			proposal: proposal && r.proposal !== undefined ? { id: r.proposal, status: proposal.status } : null
		};
	};
	const courseJson = (c: Course) => ({
		id: c.id,
		title: c.title,
		summary: c.summary,
		author_name: nameOf(c.author) ?? '',
		author_role: ctx.users.find((u) => u.email === c.author)?.public_role ?? 'native',
		mine: c.author === ctx.me.email,
		status: c.status,
		follows_book: c.follows_book,
		copied_from: c.copied_from,
		own_words_at: c.own_words_at,
		approved: c.approved,
		approved_by_name: nameOf(c.approved_by),
		approved_at: c.approved_at,
		submitted_at: c.submitted_at,
		exported_at: c.exported_at,
		withdrawn_at: c.withdrawn_at,
		created_at: c.created_at,
		updated_at: c.updated_at,
		lessons: c.lessons.map((l) => ({ ...l, items: l.items.map(itemJson) })),
		comments: comments
			.filter((m) => m.course_id === c.id)
			.map((m) => ({ id: m.id, lesson_id: m.lesson_id, kind: m.kind, author_name: nameOf(m.author) ?? '', mine: m.author === ctx.me.email, body: m.body, created_at: m.created_at }))
	});
	const summaryJson = (c: Course) => ({
		id: c.id,
		title: c.title,
		summary: c.summary,
		author_name: nameOf(c.author) ?? '',
		mine: c.author === ctx.me.email,
		status: c.status,
		follows_book: c.follows_book,
		lessons: c.lessons.length,
		items: c.lessons.reduce((n, l) => n + l.items.length, 0),
		filled_lessons: c.lessons.filter((l) => l.items.length > 0).length,
		author_role: ctx.users.find((u) => u.email === c.author)?.public_role ?? 'native',
		credit_name: ctx.users.find((u) => u.email === c.author)?.public_name ?? null,
		levels: ((c.approved as { levels?: string[] } | null)?.levels ?? []) as string[],
		approved: c.approved !== null,
		updated_at: c.updated_at
	});

	const bad = (error: string): Reply => [400, { error }];
	const text = (v: unknown, max = MAX_TEXT) => (typeof v === 'string' && v.length <= max ? v : undefined);

	function create(body: Json): Reply {
		const start = body.start;
		const at = now();
		const ids = courses.map((c) => c.id);
		const title = typeof body.title === 'string' ? body.title.trim() : '';
		const draft = (over: Partial<Course>): Course => ({
			id: fresh(ids), title, summary: '', author: ctx.me.email, status: 'draft', follows_book: null, copied_from: null,
			own_words_at: null, approved: null, approved_by: null, approved_at: null, submitted_at: null, exported_at: null,
			withdrawn_at: null, created_at: at, updated_at: at, lessons: [], ...over
		});
		if (start === 'scratch') {
			if (!title) return bad('give the course a title');
			const c = draft({});
			courses.push(c);
			return [201, courseJson(c)];
		}
		if (start === 'textbook') {
			const books = ctx.books();
			if (!books) return [409, { error: "grammar isn't loaded yet" }];
			const book = books.find((b) => b.id === body.book);
			if (!book) return bad('no such book');
			const first = book.first_lesson ?? 1;
			const lessons = Array.from({ length: book.lessons - first + 1 }, (_, i) => lesson(`Lesson ${first + i}`, '', [], first + i));
			const c = draft({ title: title || book.title, follows_book: book.id, lessons });
			courses.push(c);
			return [201, courseJson(c)];
		}
		if (start === 'copy') {
			const from = find(typeof body.from === 'string' ? body.from : null);
			if (!from) return [404, { error: 'no such course' }];
			if (!from.approved) return bad('only an approved course can be copied');
			const source = from.approved as Json;
			let dropped = 0;
			const lessons = (source.lessons as Json[]).map((l) => {
				const items = (l.items as Json[]).map((i) => refOf(i as { kind: string; id: string; in?: string })).filter((r) => {
					const kept = Boolean(entryOf(r));
					if (!kept) dropped++;
					return kept;
				});
				return { id: fresh([]), title: l.title, goal: l.goal ?? '', note: l.note ?? '', textbook_lesson: l.textbook_lesson ?? null, items } as Lesson;
			});
			const author = ctx.users.find((u) => u.email === from.author);
			const c = draft({
				title: title || from.title,
				summary: from.summary,
				follows_book: source.follows?.book ?? null,
				copied_from: { title: from.title, author: { name: author?.public_name ?? null, role: author?.public_role ?? 'native' } },
				lessons
			});
			courses.push(c);
			return [201, { ...courseJson(c), dropped }];
		}
		return bad('start must be scratch, textbook or copy');
	}

	function save(body: Json): Reply {
		const c = find(typeof body.id === 'string' ? body.id : null);
		if (!c || !visible(c)) return [404, { error: 'no such course' }];
		if (c.author !== ctx.me.email) return [403, { error: "this account can't do that" }];
		if (c.status !== 'draft') return [409, { error: 'only a draft can be edited' }];
		const title = text(body.title)?.trim();
		const summary = text(body.summary);
		if (!title) return bad('a course needs a title');
		if (summary === undefined) return bad(`the summary is at most ${MAX_TEXT} characters`);
		if (!Array.isArray(body.lessons) || body.lessons.length > MAX_LESSONS) return bad(`a course holds at most ${MAX_LESSONS} lessons`);
		const ids: string[] = [];
		const lessons: Lesson[] = [];
		for (const l of body.lessons as Json[]) {
			const t = text(l.title);
			const goal = text(l.goal);
			const note = text(l.note);
			if (t === undefined || goal === undefined || note === undefined) return bad(`text is at most ${MAX_TEXT} characters`);
			if (!Array.isArray(l.items) || l.items.length > MAX_ITEMS) return bad(`a lesson holds at most ${MAX_ITEMS} items`);
			const items: Item[] = [];
			// A proposal is kept only for an item that stays in the lesson it was proposed in.
			const before = typeof l.id === 'string' ? c.lessons.find((x) => x.id === l.id) : undefined;
			for (const r of l.items as Json[]) {
				const ref = { dataset: String(r.dataset), kind: String(r.kind), item_id: String(r.item_id) };
				if (!courseKind(ref.dataset, ref.kind)) return bad('that kind of item can’t go in a course');
				if (items.some((i) => i.dataset === ref.dataset && i.kind === ref.kind && i.item_id === ref.item_id)) {
					return bad('an item is in a lesson only once');
				}
				const held = before?.items.find((i) => sameRef(i, ref) && i.proposal !== undefined);
				if (!entryOf(ref) && !held) return bad(`${ref.item_id} is not in the loaded data`);
				items.push(held ? { ...ref, proposal: held.proposal } : ref);
			}
			const kept = typeof l.id === 'string' && c.lessons.some((x) => x.id === l.id) && !ids.includes(l.id) ? l.id : fresh([...ids, ...c.lessons.map((x) => x.id)]);
			ids.push(kept);
			const tb = Number.isInteger(l.textbook_lesson) ? l.textbook_lesson : null;
			lessons.push({ id: kept, title: t, goal, note, textbook_lesson: tb, items });
		}
		Object.assign(c, { title, summary, lessons, updated_at: now() });
		return [200, courseJson(c)];
	}

	function search(params: URLSearchParams): Reply {
		const q = params.get('q');
		const kind = params.get('kind');
		if (q === null) return bad('what are you looking for? (q is missing)');
		if (kind && !KINDS.includes(kind)) return bad('unknown kind');
		const needle = q.trim().toLowerCase();
		if (!needle) return [200, { items: [] }];
		const hits: unknown[] = [];
		const consider = (r: Ref, title: string, subtitle: string) => {
			const k = courseKind(r.dataset, r.kind);
			if (!k || (kind && k !== kind)) return;
			if (title.toLowerCase().includes(needle) || subtitle.toLowerCase().includes(needle)) hits.push(itemJson(r));
		};
		for (const dataset of ['verbs', 'words', 'counters', 'grammar']) {
			if (!ctx.isLoaded(dataset)) continue;
			for (const e of ctx.entries(dataset)) {
				consider({ dataset, kind: 'entry', item_id: e.item_id }, e.title, e.subtitle ?? '');
				for (const ex of (e.json.examples as Json[] | undefined) ?? []) {
					if (typeof ex.id === 'string' && courseKind(dataset, 'example')) consider({ dataset, kind: 'example', item_id: ex.id }, ex.jp ?? '', ex.en ?? '');
				}
				if (hits.length >= SEARCH_LIMIT) return [200, { items: hits.slice(0, SEARCH_LIMIT) }];
			}
		}
		return [200, { items: hits.slice(0, SEARCH_LIMIT) }];
	}

	const COUNTER_INFO = 'Counter readings above 10 are unreviewed; the app labels them.';
	const TEXTBOOK_RANGE = 'Textbook lesson numbers are within the book the course follows';
	function checksOf(c: Course) {
		const failing = (keep: (l: Lesson) => boolean) => c.lessons.filter(keep).map((l) => l.id);
		const make = (id: string, text: string, lessons: string[], blocks_send = true) => ({ id, ok: lessons.length === 0, text, lessons, blocks_send });
		const status = (r: Item) => proposalOf(r)?.status;
		const books = ctx.books();
		const book = c.follows_book ? books?.find((b) => b.id === c.follows_book) : undefined;
		const first = book?.first_lesson ?? 1;
		const checks = [
			{ id: 'has_lessons', ok: c.lessons.length > 0, text: 'The course has at least one lesson', lessons: [] as string[], blocks_send: true },
			make('lesson_titles', 'Every lesson has a title', failing((l) => !l.title.trim())),
			make('lesson_goals', 'Every lesson says what learners can do after it', failing((l) => !l.goal.trim())),
			make('lesson_items', 'Every lesson has at least one item', failing((l) => l.items.length === 0)),
			make('no_repeats', 'No item is in a lesson twice', failing((l) => new Set(l.items.map((r) => `${r.dataset}/${r.kind}/${r.item_id}`)).size < l.items.length)),
			make('items_loaded', 'Every item is in the data, or is a grammar point proposed from this course', failing((l) => l.items.some((r) => !entryOf(r) && !proposalOf(r)))),
			make('proposals_kept', 'No grammar proposal was declined or withdrawn', failing((l) => l.items.some((r) => ['declined', 'withdrawn'].includes(status(r) ?? '')))),
			// An open proposal waits for a teacher: the course can be sent, not approved.
			make('proposals_accepted', 'No grammar proposal is still waiting for a teacher or Martin', failing((l) => l.items.some((r) => status(r) === 'open')), false),
			c.follows_book && !book
				? { id: 'textbook_range', ok: false, text: TEXTBOOK_RANGE, lessons: [] as string[], blocks_send: true }
				: make('textbook_range', TEXTBOOK_RANGE, failing((l) => l.textbook_lesson !== null && (!book || l.textbook_lesson < first || l.textbook_lesson > book.lessons))),
			{ id: 'own_words', ok: c.own_words_at !== null, text: 'The author ticked that nothing is copied from a textbook', lessons: [] as string[], blocks_send: true }
		];
		const info = c.lessons.some((l) => l.items.some((r) => courseKind(r.dataset, r.kind) === 'counter')) ? [COUNTER_INFO] : [];
		return { ok: checks.every((k) => k.ok), checks, info };
	}

	const CHECKS_FAIL = "this course doesn't pass its checks yet";
	const decides = () => ctx.me.role === 'admin' || ctx.me.role === 'teacher';
	const forbidden: Reply = [403, { error: "this account can't do that" }];
	const addComment = (c: Course, lesson: string | null, kind: 'comment' | 'changes', body: string) =>
		comments.push({ id: nextComment++, course_id: c.id, lesson_id: lesson, kind, author: ctx.me.email, body, created_at: now() });

	/** The review routes (review/api's course_routes.rs): the same permissions and states, in memory, the
	 * version a decision names included. */
	function review(path: string, body: Json): Reply | undefined {
		const c = find(typeof body.id === 'string' ? body.id : null);
		if (!c || !visible(c)) return [404, { error: 'no such course' }];
		const author = c.author === ctx.me.email;
		if (path === '/course/submit') {
			if (!author) return forbidden;
			if (c.status !== 'draft') return [409, { error: 'only a draft can be sent for review' }];
			const checks = checksOf({ ...c, own_words_at: body.own_words === true ? now() : null });
			// Only a failing check that blocks sending stops it: an open proposal can wait for its ruling.
			if (checks.checks.some((k) => !k.ok && k.blocks_send)) return [409, { error: CHECKS_FAIL, ...checks }];
			Object.assign(c, { status: 'in_review', own_words_at: now(), submitted_at: now(), updated_at: now() });
			return [200, courseJson(c)];
		}
		if (path === '/course/unsubmit') {
			if (!author) return forbidden;
			if (c.status !== 'in_review') return [409, { error: 'only a course in review can be taken back' }];
			Object.assign(c, { status: 'draft', updated_at: now() });
			return [200, courseJson(c)];
		}
		if (path === '/course/edit') {
			if (!author) return forbidden;
			if (c.status !== 'approved') return [409, { error: 'only an approved course can be edited again' }];
			Object.assign(c, { status: 'draft', updated_at: now() });
			return [200, courseJson(c)];
		}
		if (path === '/course/approve' || path === '/course/changes') {
			if (typeof body.version !== 'string') return bad('the request body is not valid');
			if (!decides() || author) return forbidden;
			if (c.status !== 'in_review') return [409, { error: 'this course is not in review' }];
			if (c.updated_at !== body.version) return [409, { error: 'this course changed since you opened it; reload to see the latest' }];
			if (path === '/course/changes') {
				const text = text_(body.comment);
				if (!text) return bad('say what should change');
				addComment(c, null, 'changes', text);
				Object.assign(c, { status: 'draft', updated_at: now() });
				return [200, { id: c.id, status: 'draft' }];
			}
			const checks = checksOf(c);
			if (!checks.ok) return [409, { error: CHECKS_FAIL, ...checks }];
			Object.assign(c, { status: 'approved', approved: snapshot(c), approved_by: ctx.me.email, approved_at: now(), updated_at: now() });
			return [200, courseJson(c)];
		}
		if (path === '/course/comment') {
			if (c.status !== 'in_review' && c.status !== 'approved') return [409, { error: 'only a course in review or approved can be commented on' }];
			const text = text_(body.body);
			if (!text) return bad("a comment can't be empty");
			const lesson = typeof body.lesson === 'string' ? body.lesson : null;
			if (lesson && !c.lessons.some((l) => l.id === lesson)) return bad('no such lesson');
			addComment(c, lesson, 'comment', text);
			return [201, courseJson(c)];
		}
		return undefined;
	}
	const text_ = (v: unknown) => (typeof v === 'string' && v.trim() && v.length <= MAX_TEXT ? v.trim() : undefined);

	const PROPOSE_KEYS = ['course', 'lesson', 'fields', 'furigana', 'comment'];
	/** `POST /api/course/propose` (course_routes.rs): the checks first, then the same code as /api/add for a grammar
	 * entry, then the item at the end of the lesson. */
	function propose(body: Json): Reply {
		if (Object.keys(body).some((k) => !PROPOSE_KEYS.includes(k)) || typeof body.course !== 'string' || typeof body.lesson !== 'string' || typeof body.fields !== 'object' || body.fields === null) {
			return bad('the request body is not valid');
		}
		const c = find(body.course);
		if (!c || !visible(c)) return [404, { error: 'no such course' }];
		if (c.author !== ctx.me.email) return [403, { error: 'only the author can change a course' }];
		if (c.status !== 'draft') return [409, { error: 'only a draft can be changed' }];
		const target = c.lessons.find((l) => l.id === body.lesson);
		if (!target) return bad('that course has no such lesson');
		const id = String(body.fields.id ?? '').trim();
		const there = target.items.some((i) => i.dataset === 'grammar' && i.kind === 'entry' && i.item_id === id);
		if (!there && target.items.length >= MAX_ITEMS) return bad(`a lesson holds at most ${MAX_ITEMS} items`);
		const held = target.items.find((i) => i.dataset === 'grammar' && i.kind === 'entry' && i.item_id === id);
		const [status, answer] = ctx.proposals.add({ dataset: 'grammar', kind: 'entry', fields: body.fields, furigana: body.furigana, comment: body.comment });
		if (status >= 400) return [status, answer];
		const proposal = (answer as { id: number }).id;
		if (held) {
			// Proposing it again replaces a dead (declined or withdrawn) proposal in place, and ties an item that left
			// the data to the new suggestion; otherwise nothing is written (and a suggestion just made is withdrawn).
			const old = held.proposal !== undefined ? ctx.proposals.info(held.proposal)?.status : undefined;
			const leftData = held.proposal === undefined && !entryOf(held);
			if (!leftData && (held.proposal === proposal || !['declined', 'withdrawn'].includes(old ?? ''))) {
				return [200, { ...courseJson(c), proposed: held.proposal ?? proposal }];
			}
			held.proposal = proposal;
		} else target.items.push({ dataset: 'grammar', kind: 'entry', item_id: id, proposal });
		c.updated_at = now();
		return [status === 201 ? 201 : 200, { ...courseJson(c), proposed: proposal }];
	}

	/** The course a proposal was made from, as the inbox shows it: deciders always (a draft's title included),
	 * anyone else only when they may open the course; `visible` false means no link. */
	function proposalCourse(proposal: number): Json | null {
		const homes = courses.flatMap((c) => c.lessons.flatMap((l, i) => (l.items.some((x) => x.proposal === proposal) ? [{ c, lesson: i + 1 }] : [])));
		const home = homes.find((h) => visible(h.c)) ?? (decides() ? homes[0] : undefined);
		if (!home) return null;
		const shown = { id: home.c.id, title: home.c.title, lesson: home.lesson };
		return visible(home.c) ? { ...shown, visible: true, mine: home.c.author === ctx.me.email, status: home.c.status } : { ...shown, visible: false };
	}

	/** The courses in review that someone else wrote: the inbox's "Courses waiting for a teacher". */
	const waiting = () => (decides() ? courses.filter((c) => c.status === 'in_review' && c.author !== ctx.me.email).map(summaryJson) : []);

	function handle(path: string, method: string, params: URLSearchParams, body: Json): Reply | undefined {
		if (method === 'GET' && path === '/courses') return [200, { courses: courses.filter(visible).map(summaryJson) }];
		if (method === 'GET' && path === '/course') {
			const id = params.get('id');
			if (!id) return bad('which course? (id is missing)');
			const c = find(id);
			return c && visible(c) ? [200, courseJson(c)] : [404, { error: 'no such course' }];
		}
		if (method === 'GET' && path === '/course/search') return search(params);
		if (method === 'GET' && path === '/course/checks') {
			const c = find(params.get('id'));
			return c && visible(c) ? [200, checksOf(c)] : [404, { error: 'no such course' }];
		}
		if (method === 'GET' && path === '/books') {
			const books = ctx.books();
			if (!books) return [409, { error: "grammar isn't loaded yet" }];
			return [200, { books: books.map((b) => ({ id: b.id, title: b.title, edition: b.edition, first_lesson: b.first_lesson ?? 1, lessons: b.lessons })) }];
		}
		if (method !== 'POST') return undefined;
		if (path === '/course/create') return create(body);
		if (path === '/course/save') return save(body);
		if (path === '/course/propose') return propose(body);
		if (['/course/submit', '/course/unsubmit', '/course/edit', '/course/approve', '/course/changes', '/course/comment'].includes(path)) {
			return review(path, body);
		}
		if (path === '/course/delete') {
			const c = find(typeof body.id === 'string' ? body.id : null);
			if (!c || !visible(c)) return [404, { error: 'no such course' }];
			if (c.author !== ctx.me.email && !isOwner()) return [403, { error: "this account can't do that" }];
			if (c.status !== 'draft' || c.exported_at) return [409, { error: 'only a draft that was never exported can be deleted' }];
			courses.splice(courses.indexOf(c), 1);
			return [200, { deleted: c.id }];
		}
		return undefined;
	}

	return { handle, waiting, proposalCourse };
}
