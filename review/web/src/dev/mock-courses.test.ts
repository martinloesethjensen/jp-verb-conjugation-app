import { expect, test } from 'vitest';
import { courseMock, type CourseContext } from './mock-courses.ts';

const users: CourseContext['users'] = [
	{ email: 'aiko@example.com', display_name: 'Aiko', role: 'reviewer', public_role: 'native', public_name: null },
	{ email: 'hana@example.com', display_name: 'Hana', role: 'native', public_role: 'native', public_name: null },
	{ email: 'keiko@example.com', display_name: 'Keiko', role: 'teacher', public_role: 'teacher', public_name: 'Keiko S.' },
	{ email: 'owner@example.com', display_name: 'Martin', role: 'admin', public_role: 'owner', public_name: null }
];
const verbs = ['たべる', 'のむ', 'おきる', 'いく'].map((id) => ({
	item_id: id,
	title: id,
	subtitle: `to ${id}`,
	jlpt: 'N5',
	json: { examples: [{ id: `ex-${id}`, jp: `${id}。`, en: 'An example.' }] }
}));

/** A stand-in for the review mock's suggestions: what the course mock needs of them. */
function fakeSuggestions() {
	const rows = new Map<number, { status: string; title: string; jlpt: string | null; author: string; id: string }>();
	let next = 1;
	let me = '';
	const out = (id: number) => ({ id, status: rows.get(id)!.status, item_title: rows.get(id)!.title });
	return {
		rows,
		setMe: (email: string) => (me = email),
		store: {
			add(body: Record<string, any>): [number, unknown] {
				const fields = body.fields ?? {};
				if (fields.id === 'たべる') return [409, { error: `${fields.id} is already in the data` }];
				const same = [...rows.entries()].find(([, r]) => r.id === fields.id && r.status === 'open');
				if (same) return same[1].author === me ? [200, out(same[0])] : [409, { error: `someone already suggested adding ${fields.id}; reply on their suggestion instead` }];
				const id = next++;
				rows.set(id, { status: 'open', title: fields.title, jlpt: fields.jlpt ?? null, author: me, id: fields.id });
				return [201, out(id)];
			},
			withdraw(id: number): [number, unknown] {
				const row = rows.get(id);
				if (!row || row.status !== 'open') return [409, { error: 'this suggestion has already been decided' }];
				row.status = 'withdrawn';
				return [200, out(id)];
			},
			info: (id: number) => rows.get(id),
			seed(fields: Record<string, string>, author: string, status: string) {
				const id = next++;
				rows.set(id, { status, title: fields.title, jlpt: fields.jlpt ?? null, author, id: fields.id });
				return id;
			}
		}
	};
}

function mock(loaded = true) {
	let me = users[0];
	const suggestions = fakeSuggestions();
	const m = courseMock({
		proposals: suggestions.store,
		entries: (d) => (d === 'verbs' ? verbs : []),
		isLoaded: (d) => loaded && d === 'verbs',
		books: () => (loaded ? [{ id: 'genki-2', title: 'Genki II', edition: '3rd', first_lesson: 13, lessons: 15 }] : undefined),
		users,
		get me() {
			return me;
		}
	});
	const as = (email: string, path: string, method = 'GET', body: Record<string, unknown> = {}, query = '') => {
		me = users.find((u) => u.email === email)!;
		suggestions.setMe(email);
		const reply = m.handle(path, method, new URLSearchParams(query), body);
		if (!reply) throw new Error(`no route ${method} ${path}`);
		return reply as [number, any];
	};
	const proposalCourse = (id: number, email: string) => {
		me = users.find((u) => u.email === email)!;
		return m.proposalCourse(id);
	};
	return { as, suggestions, proposalCourse };
}
const AIKO = 'aiko@example.com';
const KEIKO = 'keiko@example.com';
type Mock = ReturnType<typeof mock>;
/** The version a page would have on screen now, which a decision names. */
const version = (m: Mock, id: string): string => m.as('owner@example.com', '/course', 'GET', {}, `id=${id}`)[1].updated_at;
/** A complete draft of `who`'s: every check but the own-words tick passes. */
function ready(m: Mock, who: string): string {
	const id = m.as(who, '/course/create', 'POST', { start: 'scratch', title: 'T' })[1].id;
	const item = { dataset: 'verbs', kind: 'entry', item_id: 'たべる' };
	m.as(who, '/course/save', 'POST', { id, title: 'T', summary: '', lessons: [{ title: 'L', goal: 'Eat', note: '', items: [item] }] });
	return id;
}

test('the list seeds a draft of mine and others in other states, never an email', () => {
	const m = mock();
	const [, body] = m.as(AIKO, '/courses');
	const states = body.courses.map((c: any) => c.status).sort();
	expect(states).toEqual(['approved', 'approved', 'draft', 'in_review', 'in_review']);
	expect(body.courses.find((c: any) => c.status === 'draft').mine).toBe(true);
	expect(JSON.stringify(body)).not.toContain('@');
	// Another reviewer doesn't see Aiko's draft; the owner does.
	expect(m.as(KEIKO, '/courses')[1].courses).toHaveLength(4);
	expect(m.as('owner@example.com', '/courses')[1].courses).toHaveLength(5);
});

test('create, save and read back a course; others cannot save it', () => {
	const m = mock();
	const [status, made] = m.as(AIKO, '/course/create', 'POST', { start: 'scratch', title: 'Mine' });
	expect(status).toBe(201);
	const item = { dataset: 'verbs', kind: 'entry', item_id: 'たべる' };
	const save = { id: made.id, title: 'Renamed', summary: 'About', lessons: [{ title: 'One', goal: 'Eat', note: '', items: [item] }] };
	const [ok, saved] = m.as(AIKO, '/course/save', 'POST', save);
	expect(ok).toBe(200);
	expect(saved.lessons[0].id).toMatch(/^[a-z0-9]{6}$/);
	expect(saved.lessons[0].items[0]).toMatchObject({ title: 'たべる', loaded: true, course_kind: 'verb' });
	expect(m.as(KEIKO, '/course/save', 'POST', save)[0]).toBe(404);
	expect(m.as(AIKO, '/course', 'GET', {}, `id=${made.id}`)[1].title).toBe('Renamed');
	expect(m.as(AIKO, '/course', 'GET', {}, `id=${made.id}`)[1].author_role).toMatch(/^(owner|teacher|native)$/);
});

test('save refuses a duplicate, an unloaded item and the 81st item', () => {
	const m = mock();
	const id = m.as(AIKO, '/course/create', 'POST', { start: 'scratch', title: 'T' })[1].id;
	const item = { dataset: 'verbs', kind: 'entry', item_id: 'のむ' };
	const lesson = (items: unknown[]) => ({ id, title: 'T', summary: '', lessons: [{ title: 'L', goal: '', note: '', items }] });
	expect(m.as(AIKO, '/course/save', 'POST', lesson([item, item]))[0]).toBe(400);
	expect(m.as(AIKO, '/course/save', 'POST', lesson([{ ...item, item_id: 'nope' }]))[0]).toBe(400);
	const many = Array.from({ length: 81 }, (_, i) => ({ dataset: 'verbs', kind: 'example', item_id: `x${i}` }));
	expect(m.as(AIKO, '/course/save', 'POST', lesson(many))[0]).toBe(400);
});

test('a textbook start makes one lesson per book lesson; books need grammar loaded', () => {
	const m = mock();
	const [, c] = m.as(AIKO, '/course/create', 'POST', { start: 'textbook', book: 'genki-2' });
	expect(c.title).toBe('Genki II');
	expect(c.lessons.map((l: any) => l.textbook_lesson)).toEqual(Array.from({ length: 3 }, (_, i) => 13 + i));
	expect(c.lessons[0].title).toBe('Lesson 13');
	expect(m.as(AIKO, '/books')[1].books[0]).toMatchObject({ id: 'genki-2', first_lesson: 13, lessons: 15 });
	expect(mock(false).as(AIKO, '/books')[0]).toBe(409);
});

test('only an approved course is copied, and the copy credits its author', () => {
	const m = mock();
	expect(m.as(AIKO, '/course/create', 'POST', { start: 'copy', from: 'revw01' })[0]).toBe(400);
	const [status, copy] = m.as(AIKO, '/course/create', 'POST', { start: 'copy', from: 'appr01' });
	expect(status).toBe(201);
	expect(copy).toMatchObject({ status: 'draft', mine: true, dropped: 0, copied_from: { title: 'Daily life', author: { name: 'Keiko S.', role: 'teacher' } } });
});

test('search matches title or subtitle, filters by kind and is empty for a blank q', () => {
	const m = mock();
	expect(m.as(AIKO, '/course/search', 'GET', {}, 'q=のむ&kind=verb')[1].items).toHaveLength(1);
	expect(m.as(AIKO, '/course/search', 'GET', {}, 'q=TO+NOMU')[1].items).toEqual([]);
	expect(m.as(AIKO, '/course/search', 'GET', {}, 'q=example&kind=example')[1].items).toHaveLength(4);
	expect(m.as(AIKO, '/course/search', 'GET', {}, 'q=+')[1].items).toEqual([]);
	expect(m.as(AIKO, '/course/search', 'GET', {}, 'q=x&kind=bad')[0]).toBe(400);
});

test('delete: author or owner, drafts only', () => {
	const m = mock();
	expect(m.as(KEIKO, '/course/delete', 'POST', { id: 'mine01' })[0]).toBe(404);
	expect(m.as(KEIKO, '/course/delete', 'POST', { id: 'appr01' })[0]).toBe(409);
	expect(m.as(AIKO, '/course/delete', 'POST', { id: 'mine01' })).toEqual([200, { deleted: 'mine01' }]);
});

test('review: submit, comment, and only a non-author decider approves into the real snapshot shape', () => {
	const m = mock();
	const id = ready(m, AIKO);
	const [refused, why] = m.as(AIKO, '/course/submit', 'POST', { id });
	expect(refused).toBe(409);
	expect(why.checks.filter((c: any) => !c.ok).map((c: any) => c.id)).toEqual(['own_words']);
	expect(m.as(AIKO, '/course/submit', 'POST', { id, own_words: true })[1].status).toBe('in_review');
	expect(m.as(KEIKO, '/course/checks', 'GET', {}, `id=${id}`)[1]).toMatchObject({ ok: true, info: [] });
	expect(m.as(KEIKO, '/course/comment', 'POST', { id, body: 'Nice' })[0]).toBe(201);
	expect(m.as(AIKO, '/course/approve', 'POST', { id, version: version(m, id) })[0]).toBe(403);
	expect(m.as(KEIKO, '/course/approve', 'POST', { id, version: version(m, id) })[0]).toBe(200);
	const approved = m.as(KEIKO, '/course', 'GET', {}, `id=${id}`)[1];
	expect(approved.approved.lessons[0].items).toEqual([{ kind: 'verb', id: 'たべる' }]);
	expect(approved.approved.levels).toEqual(['N5']);
	// The guard: a second decision on a course no longer in review is a 409.
	expect(m.as(KEIKO, '/course/approve', 'POST', { id, version: version(m, id) })[0]).toBe(409);
	expect(m.as(KEIKO, '/course/changes', 'POST', { id, version: version(m, id), comment: 'x' })[0]).toBe(409);
});

test('review: changes need a comment and return the draft; a failing check blocks sending', () => {
	const m = mock();
	const changes = (id: string, comment: string) => m.as(KEIKO, '/course/changes', 'POST', { id, version: version(m, id), comment });
	expect(changes('revw01', ' ')[0]).toBe(400);
	expect(m.as(KEIKO, '/course/approve', 'POST', { id: 'revw01', version: version(m, 'revw01') })[0]).toBe(200);
	const [, empty] = m.as('owner@example.com', '/course/create', 'POST', { start: 'scratch', title: 'Empty' });
	const [status, refused] = m.as('owner@example.com', '/course/submit', 'POST', { id: empty.id, own_words: true });
	expect(status).toBe(409);
	expect(refused.checks[0]).toMatchObject({ id: 'has_lessons', ok: false });
	const id = ready(m, 'owner@example.com');
	m.as('owner@example.com', '/course/submit', 'POST', { id, own_words: true });
	expect(changes(id, 'Add a lesson')[1]).toEqual({ id, status: 'draft' });
	const back = m.as('owner@example.com', '/course', 'GET', {}, `id=${id}`)[1];
	expect(back.comments[0]).toMatchObject({ kind: 'changes', body: 'Add a lesson', author_name: 'Keiko' });
});

test('review: a decision on another version than the one there is refused', () => {
	const m = mock();
	for (const path of ['/course/approve', '/course/changes']) {
		expect(m.as(KEIKO, path, 'POST', { id: 'revw01', comment: 'x' })[0]).toBe(400);
		expect(m.as(KEIKO, path, 'POST', { id: 'revw01', version: '2020-01-01T00:00:00.000Z', comment: 'x' })[0]).toBe(409);
	}
	expect(m.as(KEIKO, '/course', 'GET', {}, 'id=revw01')[1]).toMatchObject({ status: 'in_review' });
});

test('the viewer has an approved course to edit and a draft someone asked to change', () => {
	const m = mock();
	const mine = m.as(AIKO, '/course', 'GET', {}, 'id=mine02')[1];
	expect(mine).toMatchObject({ mine: true, status: 'approved', exported_at: null, approved_by_name: 'Keiko' });
	expect(mine.approved.lessons).toHaveLength(1);
	expect(m.as(AIKO, '/course/edit', 'POST', { id: 'mine02' })[1].status).toBe('draft');
	const draft = m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1];
	expect(draft.comments.map((c: any) => c.kind).sort()).toEqual(['changes', 'comment']);
});

test('review: take back and edit an approved course keep the approved snapshot', () => {
	const m = mock();
	expect(m.as(AIKO, '/course/unsubmit', 'POST', { id: 'revw01' })[0]).toBe(403);
	expect(m.as('keiko@example.com', '/course/edit', 'POST', { id: 'appr01' })[1].status).toBe('draft');
	expect(m.as('keiko@example.com', '/course', 'GET', {}, 'id=appr01')[1].approved).not.toBeNull();
});

test('review: the author takes an in-review course back and it is an editable draft again', () => {
	const m = mock();
	const id = ready(m, AIKO);
	m.as(AIKO, '/course/submit', 'POST', { id, own_words: true });
	expect(m.as(AIKO, '/course/save', 'POST', { id, title: 'U', summary: '', lessons: [] })[0]).not.toBe(200);
	expect(m.as(AIKO, '/course/unsubmit', 'POST', { id })[1].status).toBe('draft');
	expect(m.as(AIKO, '/course/save', 'POST', { id, title: 'U', summary: '', lessons: [] })[0]).toBe(200);
});

// --- Proposals (PR 7D): the Worker's /api/course/propose and the states a proposal puts an item in ----------

const FIELDS = {
	id: 'temiru-2',
	title: 'てみる',
	summary: 'Try doing something.',
	jlpt: 'N4',
	usage_heading: 'Trying',
	usage_explanation: 'Attach to the te form.',
	example_jp: '食べてみる。',
	example_en: 'I will try eating it.'
};
const propose = (m: Mock, who: string, over: Record<string, unknown> = {}, fields: Record<string, string> = FIELDS) =>
	m.as(who, '/course/propose', 'POST', { course: 'mine01', lesson: lessonOf(m), fields, ...over });
const lessonOf = (m: Mock, at = 0) => m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1].lessons[at].id as string;
const itemOf = (m: Mock, id: string) => m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1].lessons.flatMap((l: any) => l.items).find((i: any) => i.item_id === id);

test('seeds: my draft has an open and a declined proposal; another course has one waiting', () => {
	const m = mock();
	const mine = m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1];
	const proposals = mine.lessons.flatMap((l: any) => l.items).filter((i: any) => i.proposal);
	expect(proposals.map((i: any) => [i.loaded, i.proposal.status]).sort()).toEqual([[false, 'declined'], [false, 'open']]);
	expect(proposals[0]).toMatchObject({ dataset: 'grammar', kind: 'entry', course_kind: 'grammar' });
	const waiting = m.as(KEIKO, '/course', 'GET', {}, 'id=revw02')[1];
	expect(waiting.lessons[0].items.at(-1).proposal.status).toBe('open');
});

test('propose: writes the suggestion and links the item last in the lesson', () => {
	const m = mock();
	const [status, course] = propose(m, AIKO);
	expect(status).toBe(201);
	const last = course.lessons[0].items.at(-1);
	expect(last).toMatchObject({ dataset: 'grammar', kind: 'entry', item_id: 'temiru-2', title: 'てみる', loaded: false, proposal: { status: 'open' } });
	expect(m.suggestions.rows.get(last.proposal.id)?.status).toBe('open');
	expect(JSON.stringify(course)).not.toContain('@');
});

test('propose: the same point again is linked once, not twice', () => {
	const m = mock();
	propose(m, AIKO);
	const [status, again] = propose(m, AIKO);
	expect(status).toBe(200);
	expect(again.lessons[0].items.filter((i: any) => i.item_id === 'temiru-2')).toHaveLength(1);
	expect([...m.suggestions.rows.values()].filter((r) => r.id === 'temiru-2')).toHaveLength(1);
});

test("propose: the Worker's refusals, in its order", () => {
	const m = mock();
	expect(propose(m, KEIKO)[0]).toBe(404);
	expect(propose(m, AIKO, { course: 'nope' })[0]).toBe(404);
	expect(propose(m, AIKO, { course: 'revw01', lesson: 'x' })[0]).toBe(403);
	expect(propose(m, AIKO, { course: 'mine02', lesson: 'x' })[0]).toBe(409);
	expect(propose(m, AIKO, { lesson: 'nope' })).toEqual([400, { error: 'that course has no such lesson' }]);
	const taken = propose(m, AIKO, {}, { ...FIELDS, id: 'たべる' });
	expect(taken).toEqual([409, { error: 'たべる is already in the data' }]);
	expect(itemOf(m, 'たべる')).toBeDefined();
	// Nothing was linked for the refused one.
	expect(m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1].lessons[0].items.some((i: any) => i.proposal && i.item_id === 'たべる')).toBe(false);
	// Unknown keys and another dataset's fields are not accepted.
	expect(propose(m, AIKO, { dataset: 'verbs' })[0]).toBe(400);
});

test('proposing the same id again replaces a declined or withdrawn proposal in place', () => {
	const m = mock();
	const first = propose(m, AIKO)[1];
	const placed = first.lessons[0].items.at(-1);
	const at = first.lessons[0].items.length - 1;
	// An open or accepted one is left alone: 200, nothing new.
	expect(propose(m, AIKO)[0]).toBe(200);
	for (const status of ['declined', 'withdrawn']) {
		m.suggestions.rows.get(placed.proposal.id)!.status = status;
		const [code, again] = propose(m, AIKO);
		expect(code).toBe(201);
		const items = again.lessons[0].items;
		expect(items.filter((i: any) => i.item_id === 'temiru-2')).toHaveLength(1);
		expect(items[at].item_id).toBe('temiru-2');
		expect(items[at].proposal.status).toBe('open');
		expect(items[at].proposal.id).not.toBe(placed.proposal.id);
		placed.proposal.id = items[at].proposal.id;
	}
});

test('an accepted, declined or withdrawn proposal changes the item; a loaded one ignores it', () => {
	const m = mock();
	const course = propose(m, AIKO)[1];
	const placed = course.lessons[0].items.at(-1);
	const row = m.suggestions.rows.get(placed.proposal.id)!;
	row.status = 'accepted';
	row.jlpt = 'N3';
	expect(itemOf(m, 'temiru-2')).toMatchObject({ loaded: false, jlpt: 'N3', title: 'てみる', proposal: { status: 'accepted' } });
	row.status = 'declined';
	expect(itemOf(m, 'temiru-2').proposal.status).toBe('declined');
	row.status = 'withdrawn';
	expect(itemOf(m, 'temiru-2').proposal.status).toBe('withdrawn');
});

test('saving keeps a proposal item in its lesson, and dropping it leaves the suggestion open', () => {
	const m = mock();
	const placed = propose(m, AIKO)[1].lessons[0].items.at(-1);
	const back = (items: unknown[]) => {
		const c = m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1];
		return m.as(AIKO, '/course/save', 'POST', { id: 'mine01', title: c.title, summary: '', lessons: c.lessons.map((l: any, i: number) => ({ ...l, items: i === 0 ? items : l.items })) });
	};
	const refs = m.as(AIKO, '/course', 'GET', {}, 'id=mine01')[1].lessons[0].items.map((i: any) => ({ dataset: i.dataset, kind: i.kind, item_id: i.item_id }));
	const [ok, kept] = back(refs);
	expect(ok).toBe(200);
	expect(kept.lessons[0].items.find((i: any) => i.item_id === 'temiru-2').proposal).toEqual(placed.proposal);
	back(refs.filter((r: any) => r.item_id !== 'temiru-2'));
	expect(itemOf(m, 'temiru-2')).toBeUndefined();
	expect(m.suggestions.rows.get(placed.proposal.id)?.status).toBe('open');
	// An unloaded item with no proposal still can't be saved.
	expect(back([...refs, { dataset: 'grammar', kind: 'entry', item_id: 'nope' }])[0]).toBe(400);
});

test('the checks: blocks_send on each; an open proposal blocks approval only', () => {
	const m = mock();
	const checks = (who: string, id: string) => m.as(who, '/course/checks', 'GET', {}, `id=${id}`)[1];
	const waiting = checks(KEIKO, 'revw02');
	expect(waiting.checks.every((c: any) => typeof c.blocks_send === 'boolean')).toBe(true);
	const failing = waiting.checks.filter((c: any) => !c.ok).map((c: any) => [c.id, c.blocks_send]);
	expect(failing).toEqual([['proposals_accepted', false]]);
	expect(waiting.checks.find((c: any) => c.id === 'proposals_accepted').text).toBe('No grammar proposal is still waiting for a teacher or Martin');
	expect(waiting.ok).toBe(false);
	// Approve is refused with the checks; Ask for changes still works.
	const v = version(m, 'revw02');
	expect(m.as(KEIKO, '/course/approve', 'POST', { id: 'revw02', version: v })[0]).toBe(409);
	// Declined and withdrawn block both.
	const mineChecks = checks(AIKO, 'mine01');
	expect(mineChecks.checks.find((c: any) => c.id === 'proposals_kept')).toMatchObject({ ok: false, blocks_send: true });
	expect(mineChecks.checks.find((c: any) => c.id === 'items_loaded').ok).toBe(true);
});

test('submit goes with an open proposal, not with a declined one', () => {
	const m = mock();
	const id = m.as(AIKO, '/course/create', 'POST', { start: 'scratch', title: 'T' })[1].id;
	m.as(AIKO, '/course/save', 'POST', { id, title: 'T', summary: '', lessons: [{ title: 'L', goal: 'Eat', note: '', items: [{ dataset: 'verbs', kind: 'entry', item_id: 'たべる' }] }] });
	const lesson = m.as(AIKO, '/course', 'GET', {}, `id=${id}`)[1].lessons[0].id;
	const placed = propose(m, AIKO, { course: id, lesson })[1].lessons[0].items.at(-1);
	expect(m.as(AIKO, '/course/submit', 'POST', { id, own_words: true })[1].status).toBe('in_review');
	m.as(AIKO, '/course/unsubmit', 'POST', { id });
	m.suggestions.rows.get(placed.proposal.id)!.status = 'declined';
	const refused = m.as(AIKO, '/course/submit', 'POST', { id, own_words: true });
	expect(refused[0]).toBe(409);
	expect(refused[1].checks.find((c: any) => c.id === 'proposals_kept').ok).toBe(false);
});

test('the inbox line: deciders always, a native only when the course is visible', () => {
	const m = mock();
	const placed = propose(m, AIKO)[1].lessons[0].items.at(-1);
	const course = (as: string, id: number) => m.proposalCourse(id, as);
	expect(course('owner@example.com', placed.proposal.id)).toEqual({ id: 'mine01', title: 'Eating out', lesson: 1, visible: true, mine: false, status: 'draft' });
	expect(course(KEIKO, placed.proposal.id)).toEqual({ id: 'mine01', title: 'Eating out', lesson: 1, visible: false });
	expect(course('hana@example.com', placed.proposal.id)).toBeNull();
	expect(course(AIKO, placed.proposal.id)).toMatchObject({ visible: true, mine: true, status: 'draft' });
	expect(course(KEIKO, 9999)).toBeNull();
});

test('propose: the answer names the suggestion the lesson holds, as the Worker does', () => {
	const m = mock();
	const first = propose(m, AIKO);
	const a = first[1].lessons[0].items.at(-1).proposal.id;
	expect(first[1].proposed).toBe(a);
	// Another point after it, then the first again: still the first's.
	const second = propose(m, AIKO, {}, { ...FIELDS, id: 'nagara-2', title: 'ながら' });
	expect(second[1].proposed).toBe(second[1].lessons[0].items.at(-1).proposal.id);
	const repeat = propose(m, AIKO);
	expect([repeat[0], repeat[1].proposed]).toEqual([200, a]);
	// Declined and proposed again: the new suggestion, in the first's place.
	m.suggestions.rows.get(a)!.status = 'declined';
	const moved = propose(m, AIKO);
	const item = moved[1].lessons[0].items.find((i: any) => i.item_id === 'temiru-2');
	expect(moved[1].proposed).toBe(item.proposal.id);
	expect(moved[1].proposed).not.toBe(a);
});
