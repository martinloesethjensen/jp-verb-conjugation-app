// A stand-in for review/api during `vite dev` and `vite preview` (the built site, with its CSP), so the site
// can be worked on without Cloudflare. It runs in the local dev server only; nothing here is in the build.
// `MOCK_ROLE=reviewer npm run dev` signs you in as a reviewer instead of the owner; `MOCK_ROLE=teacher` as a
// teacher; `MOCK_ROLE=native` as a native speaker who accepts Japanese fixes.
import { readFileSync } from 'node:fs';
import type { IncomingMessage, ServerResponse } from 'node:http';
import type { Plugin } from 'vite';
import { courseMock } from './mock-courses.ts';
import { ADD_FIELDS, ADD_PARENTS, FIELDS, reviewMock } from './mock-review.ts';

type User = {
	email: string;
	display_name: string;
	role: 'admin' | 'teacher' | 'native' | 'reviewer';
	active: boolean;
	public_role: 'owner' | 'teacher' | 'native';
	public_name: string | null;
};

export function mockApi(): Plugin {
	return {
		name: 'review-mock-api',
		configureServer(server) {
			server.middlewares.use('/api', handler());
			server.middlewares.use('/cdn-cgi/access/logout', signedOut);
		},
		configurePreviewServer(server) {
			server.middlewares.use('/api', handler());
			server.middlewares.use('/cdn-cgi/access/logout', signedOut);
		}
	};
}

// Stands in for Access's logout page, which only exists behind Cloudflare.
function signedOut(_req: IncomingMessage, res: ServerResponse) {
	res.setHeader('content-type', 'text/plain; charset=utf-8');
	res.end('Signed out (mock). In production Cloudflare Access ends the session here.');
}

// --- Published data, read from the repo's data/ at dev-server start ------------------------------

const DATA = new URL('../../../../data/', import.meta.url);
const FILES = ['furigana', 'forms', 'words', 'counters', 'grammar', 'verbs'] as const;
// The mock reads loosely typed JSON.
type Json = { [key: string]: any };

function readData(name: string): Json {
	return JSON.parse(readFileSync(new URL(`${name}.json`, DATA), 'utf8'));
}

const STABLE_ID = /^[a-km-np-z2-9]{6}$/;

/** Objects inside an entry with a stable id: its examples, usages, pitfalls, things. */
function parts(value: unknown, top = true): number {
	if (Array.isArray(value)) return value.reduce((n: number, v) => n + parts(v, false), 0);
	if (value && typeof value === 'object') {
		const own = !top && typeof (value as Json).id === 'string' && STABLE_ID.test((value as Json).id) ? 1 : 0;
		return own + Object.values(value).reduce((n: number, v) => n + parts(v, false), 0);
	}
	return 0;
}

/** The same ids and titles as review/api/src/items.rs, enough for the pages. */
function entries(dataset: string, doc: Json) {
	const dictTitle = (e: Json) => (e.kanji ? `${e.dict} (${e.kanji})` : e.dict);
	return (doc[dataset] as Json[]).map((e) => {
		const [id, title, subtitle] =
			dataset === 'verbs' ? [e.id ?? e.dict, dictTitle(e), e.meaning]
			: dataset === 'words' ? [`${e.class}:${e.dict}`, dictTitle(e), e.meaning]
			: dataset === 'counters' ? [e.id, `${e.counter} (${e.reading})`, e.meaning]
			: [e.id, e.title, e.summary];
		return { item_id: id, title, subtitle, jlpt: e.jlpt ?? null, parts: parts(e), json: e };
	});
}

function publishedData() {
	const manifest = readData('manifest');
	const docs = Object.fromEntries(FILES.map((f) => [f, readData(f)]));
	const version = (f: string) => (f === 'verbs' ? manifest.version : manifest[f].version) as string;
	let generation = 0;
	const loaded = new Map<string, { name: string; version: string; sha256: string; git_ref: null; item_count: number; imported_at: string; imported_by: string }>();
	return {
		load(file: string) {
			if (!(FILES as readonly string[]).includes(file)) return undefined;
			// Re-read, so editing a data file and reloading it makes earlier reviews stale.
			docs[file] = readData(file);
			generation++;
			const snapshot = {
				name: file,
				version: version(file),
				sha256: 'mock',
				git_ref: null,
				item_count: ['furigana', 'forms'].includes(file) ? 0 : entries(file, docs[file]).length,
				imported_at: new Date().toISOString(),
				imported_by: 'owner@example.com'
			};
			loaded.set(file, snapshot);
			return snapshot;
		},
		files: () => FILES.filter((f) => loaded.has(f)).map((f) => loaded.get(f)),
		isLoaded: (f: string) => loaded.has(f),
		version,
		entries: (f: string) => entries(f, docs[f]),
		generation: () => generation,
		reference: () => ({
			readings: loaded.has('furigana') ? docs.furigana.readings : {},
			forms: loaded.has('forms')
				? Object.fromEntries((docs.forms.forms as Json[]).map((f) => [f.id, f.label]))
				: {},
			fields: FIELDS,
			add_fields: ADD_FIELDS,
			add_parents: ADD_PARENTS
		}),
		books: () => (loaded.has('grammar') ? (docs.grammar.books as Json[] | undefined) ?? [] : undefined),
		formIds: () => (loaded.has('forms') ? (docs.forms.forms as Json[]).map((f) => f.id as string) : [])
	};
}

function handler() {
	const users: User[] = [
		{ email: 'aiko@example.com', display_name: 'Aiko', role: 'reviewer', active: true, public_role: 'native', public_name: null },
		{ email: 'hana@example.com', display_name: 'Hana', role: 'native', active: true, public_role: 'native', public_name: null },
		{ email: 'keiko@example.com', display_name: 'Keiko', role: 'teacher', active: true, public_role: 'teacher', public_name: null },
		{ email: 'owner@example.com', display_name: 'Martin', role: 'admin', active: true, public_role: 'owner', public_name: null }
	];
	let me = users.find((u) => u.role === (process.env.MOCK_ROLE ?? 'admin')) ?? users[3];
	// Each mock user's settings, as review/api's user_settings (defaults until changed).
	const allSettings = new Map<string, { welcome_seen_at: string | null; tour_seen_at: string | null; tips_on: boolean; tips_dismissed: string[]; shortcuts_on: boolean }>();
	const settingsFor = (email: string) => {
		if (!allSettings.has(email)) {
			allSettings.set(email, { welcome_seen_at: null, tour_seen_at: null, tips_on: true, tips_dismissed: [], shortcuts_on: true });
		}
		return allSettings.get(email)!;
	};
	const data = publishedData();
	if (process.env.MOCK_LOADED) for (const f of FILES) data.load(f);
	const review = reviewMock({
		entries: data.entries,
		isLoaded: data.isLoaded,
		readings: () => data.reference().readings,
		formIds: data.formIds,
		generation: data.generation,
		users,
		get me() {
			return me;
		}
	});

	const courses = courseMock({
		proposals: review.proposals,
		entries: data.entries,
		isLoaded: data.isLoaded,
		books: data.books,
		users,
		get me() {
			return me;
		}
	});

	return async (req: IncomingMessage, res: ServerResponse) => {
		const send = (status: number, body: unknown) => {
			res.statusCode = status;
			res.setHeader('content-type', 'application/json');
			res.end(JSON.stringify(body));
		};
		const [path, query = ''] = (req.url ?? '').split('?');
		const params = new URLSearchParams(query);
		// Read once: a request body can only be consumed one time.
		const body = req.method === 'POST' ? await readJson(req) : {};
		const browsable = ['verbs', 'words', 'counters', 'grammar'];
		if (path === '/snapshot' && req.method === 'GET') return send(200, { files: data.files() });
		if (path === '/reference' && req.method === 'GET') return send(200, data.reference());
		if ((path === '/items' || path === '/item') && req.method === 'GET') {
			const dataset = params.get('dataset') ?? '';
			if (!browsable.includes(dataset)) return send(400, { error: 'unknown dataset' });
			if (!data.isLoaded(dataset)) return send(404, { error: "Martin hasn't loaded this data yet." });
			const all = data.entries(dataset);
			if (path === '/items') {
				const items = all.map((e) => {
					const { approved, open } = review.counts(dataset, e.item_id);
					return { item_id: e.item_id, title: e.title, subtitle: e.subtitle, jlpt: e.jlpt, parts: e.parts, approved, open, targets: e.parts + 1 };
				});
				return send(200, { dataset, version: data.version(dataset), items });
			}
			const id = params.get('id');
			if (!id) return send(400, { error: 'which item? (id is missing)' });
			const found = all.find((e) => e.item_id === id);
			if (!found) return send(404, { error: 'no such item' });
			const contentHash = review.counts(dataset, id).hash;
			return send(200, { dataset, version: data.version(dataset), id, content_hash: contentHash, item: found.json });
		}
		const coursed = courses.handle(path ?? '', req.method ?? 'GET', params, body);
		if (coursed) return send(coursed[0], coursed[1]);
		const reviewed = review.handle(path ?? '', req.method ?? 'GET', params, body);
		if (reviewed) {
			// The inbox also lists the courses waiting for a teacher (the Worker's `courses_waiting`).
			if (path === '/inbox' && reviewed[0] === 200) {
				// A grammar proposal made from a course lesson carries the course (the Worker's `course`).
				const { suggestions, ...rest } = reviewed[1] as { suggestions: { id: number }[] };
				return send(200, {
					...rest,
					suggestions: suggestions.map((s) => ({ ...s, course: courses.proposalCourse(s.id) })),
					courses_waiting: courses.waiting()
				});
			}
			return send(reviewed[0], reviewed[1]);
		}
		if (path?.startsWith('/admin/snapshot/') && req.method === 'POST') {
			if (me.role !== 'admin') return send(403, { error: "this account can't do that" });
			if (path === '/admin/snapshot/begin') {
				const file = String(body.file ?? '');
				if (!(FILES as readonly string[]).includes(file)) return send(400, { error: 'unknown data file' });
				const slices = ['furigana', 'forms'].includes(file) ? 0 : Math.ceil(data.entries(file).length / 10);
				return send(200, { load_id: `${file}-mock`, file, version: data.version(file), slices });
			}
			const file = String(body.load_id ?? '').replace(/-mock$/, '');
			if (!(FILES as readonly string[]).includes(file)) {
				return send(409, { error: 'this load is no longer running; start again' });
			}
			if (path === '/admin/snapshot/slice') return send(200, { load_id: body.load_id, slice: body.slice, rows: 10 });
			if (path === '/admin/snapshot/finish') return send(200, data.load(file));
		}
		const meBody = () => {
			const { email, display_name, role, public_role, public_name } = me;
			return { email, display_name, role, public_role, public_name };
		};
		if (path === '/me' && req.method === 'GET') return send(200, meBody());
		if (path === '/settings') {
			const mine = settingsFor(me.email);
			if (req.method === 'GET') return send(200, mine);
			const keys = Object.keys(body);
			const known = ['tips_on', 'shortcuts_on', 'tour', 'dismiss_tip'];
			if (!keys.length || keys.some((k) => !known.includes(k))) return send(400, { error: 'the request body is not valid' });
			if (body.dismiss_tip !== undefined && !['inbox', 'thread', 'courses'].includes(String(body.dismiss_tip))) {
				return send(400, { error: 'no tip has that id' });
			}
			const at = new Date().toISOString();
			if (typeof body.tips_on === 'boolean') mine.tips_on = body.tips_on;
			if (typeof body.shortcuts_on === 'boolean') mine.shortcuts_on = body.shortcuts_on;
			if (body.tour === 'welcomed') mine.welcome_seen_at = at;
			if (body.tour === 'done') Object.assign(mine, { welcome_seen_at: mine.welcome_seen_at ?? at, tour_seen_at: at });
			if (body.tour === 'reset') Object.assign(mine, { welcome_seen_at: null, tour_seen_at: null });
			if (body.dismiss_tip && !mine.tips_dismissed.includes(String(body.dismiss_tip))) mine.tips_dismissed.push(String(body.dismiss_tip));
			return send(200, mine);
		}
		// Dev only: sign in as someone else without restarting, to try replies between people.
		if (path === '/dev/as' && req.method === 'POST') {
			const user = users.find((u) => u.email === body.email);
			if (!user) return send(404, { error: 'no such mock user' });
			me = user;
			return send(200, meBody());
		}
		if (path === '/me/public-name' && req.method === 'POST') {
			const name = typeof body.public_name === 'string' ? body.public_name.trim() : '';
			if (name.length > 40) return send(400, { error: 'the public name must be 1 to 40 characters' });
			me.public_name = name || null;
			return send(200, meBody());
		}
		if (path === '/me/name' && req.method === 'POST') {
			const name = String(body.display_name ?? '').trim();
			if (!name || name.length > 40) {
				return send(400, { error: 'the display name must be 1 to 40 characters' });
			}
			me.display_name = name;
			return send(200, meBody());
		}
		if (path?.startsWith('/admin/')) {
			if (me.role !== 'admin') return send(403, { error: "this account can't do that" });
			if (path === '/admin/users' && req.method === 'GET') return send(200, { users });
			if (path === '/admin/users' && req.method === 'POST') {
				const email = String(body.email ?? '').trim().toLowerCase();
				if (users.some((u) => u.email === email)) {
					return send(409, { error: 'that email is already a reviewer' });
				}
				const user: User = {
					email,
					display_name: String(body.display_name ?? '').trim(),
					role: 'reviewer',
					active: true,
					public_role: 'native',
					public_name: null
				};
				users.push(user);
				users.sort((a, b) => a.display_name.localeCompare(b.display_name));
				return send(201, user);
			}
			if (path === '/admin/users/role' && req.method === 'POST') {
				const user = users.find((u) => u.email === body.email);
				if (!user) return send(404, { error: 'no reviewer has that email' });
				const role = body.public_role;
				if (role === 'owner' && user.role !== 'admin') {
					return send(400, { error: 'only the owner is credited as the owner' });
				}
				if (role !== 'owner' && role !== 'teacher' && role !== 'native') {
					return send(400, { error: 'the request body is not valid' });
				}
				user.public_role = role;
				return send(200, user);
			}
			if (path === '/admin/users/access' && req.method === 'POST') {
				const user = users.find((u) => u.email === body.email);
				if (!user) return send(404, { error: 'no reviewer has that email' });
				if (body.role === 'admin') return send(400, { error: 'there is only one owner' });
				if (user.role === 'admin') return send(400, { error: "the owner's role can't change here" });
				if (body.role !== 'teacher' && body.role !== 'native' && body.role !== 'reviewer') {
					return send(400, { error: 'the request body is not valid' });
				}
				user.role = body.role;
				return send(200, user);
			}
			if (path === '/admin/users/active' && req.method === 'POST') {
				const user = users.find((u) => u.email === body.email);
				if (!user) return send(404, { error: 'no reviewer has that email' });
				user.active = Boolean(body.active);
				return send(200, user);
			}
		}
		send(404, { error: 'no such endpoint' });
	};
}

async function readJson(req: IncomingMessage): Promise<Record<string, unknown>> {
	let text = '';
	for await (const chunk of req) text += chunk;
	try {
		return JSON.parse(text || '{}');
	} catch {
		return {};
	}
}
