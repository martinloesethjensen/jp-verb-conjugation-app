import { expect, test } from 'vitest';
import { courseMock, type CourseContext } from './mock-courses.ts';

const users: CourseContext['users'] = [
	{ email: 'aiko@example.com', display_name: 'Aiko', role: 'reviewer', public_role: 'native', public_name: null },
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

function mock(loaded = true) {
	let me = users[0];
	const m = courseMock({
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
		const reply = m.handle(path, method, new URLSearchParams(query), body);
		if (!reply) throw new Error(`no route ${method} ${path}`);
		return reply as [number, any];
	};
	return { as };
}
const AIKO = 'aiko@example.com';
const KEIKO = 'keiko@example.com';

test('the list seeds a draft of mine and others in other states, never an email', () => {
	const m = mock();
	const [, body] = m.as(AIKO, '/courses');
	const states = body.courses.map((c: any) => c.status).sort();
	expect(states).toEqual(['approved', 'draft', 'in_review']);
	expect(body.courses.find((c: any) => c.status === 'draft').mine).toBe(true);
	expect(JSON.stringify(body)).not.toContain('@');
	// Another reviewer doesn't see Aiko's draft; the owner does.
	expect(m.as(KEIKO, '/courses')[1].courses).toHaveLength(2);
	expect(m.as('owner@example.com', '/courses')[1].courses).toHaveLength(3);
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
