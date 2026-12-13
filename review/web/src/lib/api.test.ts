import { afterEach, describe, expect, test, vi } from 'vitest';
import {
	addUser,
	ApiError,
	DATASETS,
	FILES,
	getItem,
	getMe,
	getReference,
	getSnapshot,
	listItems,
	listUsers,
	beginLoad,
	finishLoad,
	loadSlice,
	setActive,
	setMyName,
	approve,
	getReview,
	suggest,
	previewQueue,
	addItem,
	getAdditions,
	decline,
	getCourses,
	getCourse,
	createCourse,
	saveCourse,
	deleteCourse,
	searchCourseItems,
	getBooks,
	approveCourse,
	askForChanges
} from './api.ts';

function respond(status: number, body?: unknown) {
	const fetch = vi.fn(async () =>
		body === undefined
			? new Response(null, { status })
			: new Response(JSON.stringify(body), {
					status,
					headers: { 'content-type': 'application/json' }
				})
	);
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

afterEach(() => vi.unstubAllGlobals());

/** The arguments `fetch` was called with (the stub declares none). */
const calls = (fetch: ReturnType<typeof respond>) => fetch.mock.calls as unknown as unknown[][];

describe('api', () => {
	test('getMe returns the user', async () => {
		const fetch = respond(200, { email: 'a@x.com', display_name: 'A', role: 'reviewer' });
		expect(await getMe()).toEqual({ email: 'a@x.com', display_name: 'A', role: 'reviewer' });
		expect(fetch).toHaveBeenCalledWith('/api/me', expect.objectContaining({ credentials: 'same-origin', redirect: 'manual' }));
	});

	test('a 401 becomes the sign-in message', async () => {
		respond(401, { error: 'sign in first' });
		await expect(getMe()).rejects.toMatchObject({
			status: 401,
			message: 'Your sign-in has expired. Reload the page to sign in again.'
		});
	});

	test('a 403 becomes the no-access message', async () => {
		respond(403, { error: "this account can't do that" });
		const error = await getMe().catch((e) => e);
		expect(error).toBeInstanceOf(ApiError);
		expect(error).toMatchObject({
			status: 403,
			message: "This account can't do that. Ask Martin if you think it should."
		});
	});

	test('other errors use the server text', async () => {
		respond(409, { error: 'that email is already a reviewer' });
		await expect(addUser('ken@example.com', 'Ken')).rejects.toMatchObject({
			status: 409,
			message: 'that email is already a reviewer'
		});
	});

	test('an error without a body uses the fallback', async () => {
		respond(502);
		await expect(listUsers()).rejects.toMatchObject({
			status: 502,
			message: 'Something went wrong. Try again in a minute.'
		});
	});

	test('a network failure uses the fallback', async () => {
		vi.stubGlobal('fetch', vi.fn(async () => Promise.reject(new TypeError('offline'))));
		await expect(getMe()).rejects.toMatchObject({
			status: 0,
			message: 'Something went wrong. Try again in a minute.'
		});
	});

	test('a redirect to the Access sign-in page becomes the sign-in message', async () => {
		const redirected = { ok: false, status: 0, type: 'opaqueredirect', json: async () => undefined };
		vi.stubGlobal('fetch', vi.fn(async () => redirected));
		await expect(getMe()).rejects.toMatchObject({
			status: 401,
			message: 'Your sign-in has expired. Reload the page to sign in again.'
		});
	});

	test('listUsers unwraps the list', async () => {
		const user = { email: 'a@x.com', display_name: 'A', role: 'reviewer', active: true };
		respond(200, { users: [user] });
		expect(await listUsers()).toEqual([user]);
	});

	test('addUser posts JSON to /api/admin/users', async () => {
		const fetch = respond(201, { email: 'ken@example.com', display_name: 'Ken', role: 'reviewer', active: true });
		await addUser('ken@example.com', 'Ken');
		expect(fetch).toHaveBeenCalledWith('/api/admin/users', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: '{"email":"ken@example.com","display_name":"Ken"}',
			credentials: 'same-origin',
			redirect: 'manual'
		});
	});

	test('setMyName posts to /api/me/name and returns the updated user', async () => {
		const fetch = respond(200, { email: 'a@x.com', display_name: 'Aiko S.', role: 'reviewer' });
		expect((await setMyName('Aiko S.')).display_name).toBe('Aiko S.');
		expect(fetch).toHaveBeenCalledWith('/api/me/name', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: '{"display_name":"Aiko S."}',
			credentials: 'same-origin',
			redirect: 'manual'
		});
	});

	test('setActive posts to /api/admin/users/active', async () => {
		const fetch = respond(200, { email: 'ken@example.com', display_name: 'Ken', role: 'reviewer', active: false });
		expect((await setActive('ken@example.com', false)).active).toBe(false);
		expect(fetch).toHaveBeenCalledWith('/api/admin/users/active', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: '{"email":"ken@example.com","active":false}',
			credentials: 'same-origin',
			redirect: 'manual'
		});
	});

	test('getItem encodes the dataset and id', async () => {
		const fetch = respond(200, { dataset: 'verbs', version: '1.0.0', id: 'きる:切る', content_hash: 'x', item: {} });
		await getItem('verbs', 'きる:切る');
		expect(calls(fetch)[0][0]).toBe('/api/item?dataset=verbs&id=%E3%81%8D%E3%82%8B%3A%E5%88%87%E3%82%8B');
	});

	test('listItems, getSnapshot and getReference read their routes', async () => {
		const fetch = respond(200, { dataset: 'words', version: '1.0.0', items: [], files: [], readings: {}, forms: {} });
		await listItems('words');
		await getSnapshot();
		await getReference();
		expect(calls(fetch).map((c) => c[0])).toEqual(['/api/items?dataset=words', '/api/snapshot', '/api/reference']);
	});

	test('a load is begin, each slice, then finish', async () => {
		const fetch = respond(200, { load_id: 'verbs-1', file: 'verbs', version: '1.18.0', slices: 2 });
		await beginLoad('verbs');
		await loadSlice('verbs-1', 1);
		await finishLoad('verbs-1');
		const posts = calls(fetch).map((c) => [c[0], (c[1] as RequestInit).body]);
		expect(posts).toEqual([
			['/api/admin/snapshot/begin', '{"file":"verbs"}'],
			['/api/admin/snapshot/slice', '{"load_id":"verbs-1","slice":1}'],
			['/api/admin/snapshot/finish', '{"load_id":"verbs-1"}']
		]);
	});

	test('datasets and files', () => {
		expect(DATASETS).toEqual(['verbs', 'words', 'counters', 'grammar']);
		expect(FILES).toEqual(['furigana', 'forms', 'words', 'counters', 'grammar', 'verbs']);
	});
});

describe('review api', () => {
	test('approve posts the target and hash', async () => {
		const fetch = respond(200, { approvals: [] });
		await approve({ dataset: 'verbs', kind: 'example', id: 'abcdef' }, 'h');
		expect(calls(fetch)[0][0]).toBe('/api/approve');
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({
			dataset: 'verbs',
			kind: 'example',
			id: 'abcdef',
			content_hash: 'h'
		});
	});
	test('getReview encodes the id', async () => {
		const fetch = respond(200, { parts: [], approvals: [], suggestions: [] });
		await getReview('verbs', 'きる:切る');
		expect(calls(fetch)[0][0]).toBe(`/api/review?dataset=verbs&id=${encodeURIComponent('きる:切る')}`);
	});
	test('suggest sends only what is given', async () => {
		const fetch = respond(201, { id: 1 });
		await suggest({ dataset: 'verbs', kind: 'entry', id: 'たべる' }, 'h', 'note', { comment: 'Hmm' });
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({
			dataset: 'verbs',
			kind: 'entry',
			id: 'たべる',
			base_hash: 'h',
			action: 'note',
			comment: 'Hmm'
		});
	});
	test('previewQueue nests the filter', async () => {
		const fetch = respond(200, { count: 0, items: [], unmatched: [] });
		const filter = { dataset: 'verbs', kinds: [], jlpt: ['N5'], never_approved: false, ids: [] };
		await previewQueue(filter, 'たべる');
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({ filter, ids_text: 'たべる' });
	});
});

describe('add api', () => {
	test('addItem posts the target, its parent and the fields', async () => {
		const fetch = respond(201, { id: 1 });
		await addItem('counters', 'example', { kind: 'pitfall', id: 'pe3v3c' }, { jp: 'a', en: 'b' });
		expect(calls(fetch)[0][0]).toBe('/api/add');
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({
			dataset: 'counters',
			kind: 'example',
			parent: { kind: 'pitfall', id: 'pe3v3c' },
			fields: { jp: 'a', en: 'b' }
		});
	});
	test('a new entry has no parent', async () => {
		const fetch = respond(201, { id: 2 });
		await addItem('words', 'entry', null, { dict: 'ねこ' }, { comment: 'Common.' });
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({
			dataset: 'words',
			kind: 'entry',
			fields: { dict: 'ねこ' },
			comment: 'Common.'
		});
	});
	test('getAdditions encodes the dataset', async () => {
		const fetch = respond(200, { suggestions: [] });
		expect(await getAdditions('verbs')).toEqual([]);
		expect(calls(fetch)[0][0]).toBe('/api/additions?dataset=verbs');
	});
});

describe('decline', () => {
	test("sends the card's reply draft as the reply, trimmed, so it becomes the reason", async () => {
		const fetch = respond(200, { id: 3 });
		await decline(3, '  Too literal.\n');
		expect(calls(fetch)[0][0]).toBe('/api/decide');
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({
			id: 3,
			decision: 'decline',
			reply: 'Too literal.'
		});
	});

	test('an empty draft sends no reply', async () => {
		const fetch = respond(200, { id: 3 });
		await decline(3, '  ');
		expect(JSON.parse((calls(fetch)[0][1] as RequestInit).body as string)).toEqual({ id: 3, decision: 'decline' });
	});
});

const fetchCalls = (f: unknown) => (f as { mock: { calls: unknown[][] } }).mock.calls as [string, RequestInit][];

describe('courses', () => {
	test('getCourses unwraps the list', async () => {
		const fetch = respond(200, { courses: [{ id: 'abc234' }] });
		expect(await getCourses()).toEqual([{ id: 'abc234' }]);
		expect(fetch).toHaveBeenCalledWith('/api/courses', expect.objectContaining({ credentials: 'same-origin' }));
	});
	test('getCourse and search put their query in the URL', async () => {
		const fetch = respond(200, { id: 'abc234', items: [] });
		await getCourse('abc234');
		expect(fetchCalls(fetch)[0][0]).toBe('/api/course?id=abc234');
		expect(await searchCourseItems('taberu', 'verb')).toEqual([]);
		expect(fetchCalls(fetch)[1][0]).toBe('/api/course/search?q=taberu&kind=verb');
		await searchCourseItems('食べ');
		expect(fetchCalls(fetch)[2][0]).toBe('/api/course/search?q=%E9%A3%9F%E3%81%B9');
	});
	test('create, save and delete post JSON', async () => {
		const fetch = respond(201, { id: 'abc234' });
		await createCourse({ start: 'textbook', book: 'genki-1' });
		await saveCourse({ id: 'abc234', title: 'T', summary: '', lessons: [] });
		await deleteCourse('abc234');
		expect(fetchCalls(fetch).map((c) => c[0])).toEqual(['/api/course/create', '/api/course/save', '/api/course/delete']);
		const sent = fetchCalls(fetch).map((c) => JSON.parse((c[1] as RequestInit).body as string));
		expect(sent[0]).toEqual({ start: 'textbook', book: 'genki-1' });
		expect(sent[2]).toEqual({ id: 'abc234' });
	});
	test('getBooks unwraps the books and an error carries the Worker text', async () => {
		respond(200, { books: [{ id: 'genki-1' }] });
		expect(await getBooks()).toEqual([{ id: 'genki-1' }]);
		respond(409, { error: "grammar isn't loaded" });
		await expect(getBooks()).rejects.toMatchObject({ status: 409, message: "grammar isn't loaded" });
	});
});

test('a course decision names the version that was on screen', async () => {
	const fetch = respond(200, {});
	await approveCourse('abc123', '2026-12-01T09:00:00.000Z');
	await askForChanges('abc123', '2026-12-01T09:00:00.000Z', 'Add a goal');
	const sent = (fetch.mock.calls as unknown as [string, RequestInit][]).map(([path, init]) => [path, JSON.parse(String(init.body))]);
	expect(sent).toEqual([
		['/api/course/approve', { id: 'abc123', version: '2026-12-01T09:00:00.000Z' }],
		['/api/course/changes', { id: 'abc123', version: '2026-12-01T09:00:00.000Z', comment: 'Add a goal' }]
	]);
});
