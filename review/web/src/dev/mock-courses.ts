// The mock's course routes (review/api's course_routes.rs): courses kept in memory for one dev-server run,
// with the same JSON shapes and the main rules (only the author edits, only drafts are edited, only loaded data
// goes in). The Worker's tests are the real contract.
import type { Reply } from './mock-review.ts';

// The mock reads loosely typed JSON.
type Json = { [key: string]: any };
type Entry = { item_id: string; title: string; subtitle?: string; jlpt: string | null; json: Json };
type User = { email: string; display_name: string; role: string; public_role: string; public_name: string | null };
type Ref = { dataset: string; kind: string; item_id: string };
type Lesson = { id: string; title: string; goal: string; note: string; textbook_lesson: number | null; items: Ref[] };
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

export type CourseContext = {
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
	const base = { copied_from: null, approved: null, approved_by: null, approved_at: null, submitted_at: null, exported_at: null, withdrawn_at: null, own_words_at: null, follows_book: null, created_at: seedAt, updated_at: seedAt };
	courses.push({
		...base,
		id: 'mine01',
		title: 'Eating out',
		summary: 'Ordering food and drink.',
		author: ctx.me.email,
		status: 'draft',
		lessons: [lesson('At the table', 'Say what you eat and drink', [verb('たべる'), verb('のむ')])]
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
		approved: { id: 'appr01', title: 'Daily life', summary: 'Everyday verbs.', levels: ['N5'], copied_from: null, follows: null, lessons: approvedLessons },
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

	const isOwner = () => ctx.me.role === 'admin';
	const nameOf = (email: string | null) => (email ? (ctx.users.find((u) => u.email === email)?.display_name ?? '') : null);
	const visible = (c: Course) => c.status !== 'draft' || c.author === ctx.me.email || isOwner();
	const find = (id: string | null) => courses.find((c) => c.id === id);

	const entryOf = (r: Ref) => (ctx.isLoaded(r.dataset) ? lookup(r) : undefined);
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
	const itemJson = (r: Ref) => {
		const found = entryOf(r);
		return {
			dataset: r.dataset,
			kind: r.kind,
			item_id: r.item_id,
			course_kind: courseKind(r.dataset, r.kind) ?? 'verb',
			title: found?.title ?? r.item_id,
			subtitle: found?.subtitle ?? '',
			jlpt: found?.jlpt ?? null,
			loaded: Boolean(found),
			proposal: null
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
		lessons: c.lessons.map((l) => ({ ...l, items: l.items.map(itemJson) }))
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
			const lessons = (source.lessons as Lesson[]).map((l) => {
				const items = l.items.filter((r) => {
					const kept = Boolean(entryOf(r));
					if (!kept) dropped++;
					return kept;
				});
				return { ...l, id: fresh([]), items: items.map(({ dataset, kind, item_id }) => ({ dataset, kind, item_id })) };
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
		if (!Array.isArray(body.lessons) || body.lessons.length > MAX_LESSONS) return bad(`a course has at most ${MAX_LESSONS} lessons`);
		const ids: string[] = [];
		const lessons: Lesson[] = [];
		for (const l of body.lessons as Json[]) {
			const t = text(l.title);
			const goal = text(l.goal);
			const note = text(l.note);
			if (t === undefined || goal === undefined || note === undefined) return bad(`text is at most ${MAX_TEXT} characters`);
			if (!Array.isArray(l.items) || l.items.length > MAX_ITEMS) return bad(`a lesson has at most ${MAX_ITEMS} items`);
			const items: Ref[] = [];
			for (const r of l.items as Json[]) {
				const ref = { dataset: String(r.dataset), kind: String(r.kind), item_id: String(r.item_id) };
				if (!courseKind(ref.dataset, ref.kind)) return bad('that kind of item can’t go in a course');
				if (items.some((i) => i.dataset === ref.dataset && i.kind === ref.kind && i.item_id === ref.item_id)) {
					return bad('an item is in a lesson only once');
				}
				if (!entryOf(ref)) return bad(`${ref.item_id} is not in the loaded data`);
				items.push(ref);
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

	function handle(path: string, method: string, params: URLSearchParams, body: Json): Reply | undefined {
		if (method === 'GET' && path === '/courses') return [200, { courses: courses.filter(visible).map(summaryJson) }];
		if (method === 'GET' && path === '/course') {
			const id = params.get('id');
			if (!id) return bad('which course? (id is missing)');
			const c = find(id);
			return c && visible(c) ? [200, courseJson(c)] : [404, { error: 'no such course' }];
		}
		if (method === 'GET' && path === '/course/search') return search(params);
		if (method === 'GET' && path === '/books') {
			const books = ctx.books();
			if (!books) return [409, { error: "grammar isn't loaded yet" }];
			return [200, { books: books.map((b) => ({ id: b.id, title: b.title, edition: b.edition, first_lesson: b.first_lesson ?? 1, lessons: b.lessons })) }];
		}
		if (method !== 'POST') return undefined;
		if (path === '/course/create') return create(body);
		if (path === '/course/save') return save(body);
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

	return { handle };
}
