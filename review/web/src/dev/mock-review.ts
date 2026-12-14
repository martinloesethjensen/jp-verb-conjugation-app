// The mock's review routes: approvals, suggestions, comments, queues and the inbox, kept in memory for one
// dev-server run. Enough of review/api's rules to click through the pages; the Worker's tests are the
// real contract. Content hashes come from the loaded JSON, so reloading an edited data file makes earlier
// approvals and suggestions stale, as in production.
import { createHash } from 'node:crypto';
import { canStamp } from '../lib/export.ts';
import { partOf, partsOf } from '../lib/targets.ts';
import type { Dataset } from '../lib/api.ts';
import { JAPANESE_FIELDS } from '../lib/labels.ts';

// The mock reads loosely typed JSON.
type Json = { [key: string]: any };
type Entry = { item_id: string; title: string; jlpt: string | null; json: Json };
type User = {
	email: string;
	display_name: string;
	role: 'admin' | 'teacher' | 'native' | 'reviewer';
	public_role: 'owner' | 'teacher' | 'native';
	public_name: string | null;
};
export type Reply = [number, unknown];

export type ReviewContext = {
	entries: (dataset: string) => Entry[];
	isLoaded: (dataset: string) => boolean;
	readings: () => Record<string, string>;
	formIds: () => string[];
	/** Changes whenever a file is (re)loaded. */
	generation: () => number;
	users: User[];
	me: User;
};

const DATASETS = ['verbs', 'words', 'counters', 'grammar'];
const STALE = 'this changed since you opened it; reload to see the new version';
const NOT_LOADED = "that isn't in the loaded data";
const DECIDED = 'this suggestion has already been decided';

// A copy of review/api/src/proposal.rs's table, for the forms. The Worker's copy is the one enforced.
const JLPT = ['N5', 'N4', 'N3', 'N2', 'N1'];
const f = (name: string, input = 'text', optional = false, choices: string[] = input === 'jlpt' ? JLPT : []) => ({
	name,
	input,
	optional,
	choices
});
const JP_EN = [f('jp'), f('en')];
const PITFALL = [f('heading'), f('explanation', 'long'), f('wrong', 'text', true)];
export const FIELDS: Record<string, ReturnType<typeof f>[]> = {
	'verbs/entry': [
		f('type', 'choice', false, ['ru', 'u', 'irr.']),
		f('label', 'choice', false, ['Ru-verb', 'U-verb', 'Irregular']),
		f('meaning'),
		f('description', 'long'),
		f('notes', 'long'),
		f('jlpt', 'jlpt'),
		f('teGroup', 'choice', true, ['ide', 'ite', 'nde', 'shite', 'tte'])
	],
	'verbs/example': [f('form', 'form'), f('jp'), f('en')],
	'verbs/collocation': JP_EN,
	'words/entry': [f('meaning'), f('jlpt', 'jlpt'), f('kanji', 'text', true)],
	'counters/entry': [f('counter'), f('reading'), f('meaning'), f('jlpt', 'jlpt')],
	'counters/thing': [f('word'), f('kana'), f('meaning'), f('fit', 'choice', false, ['primary', 'casual', 'acceptable'])],
	'counters/example': JP_EN,
	'counters/pitfall': PITFALL,
	'grammar/entry': [f('title'), f('summary', 'long'), f('jlpt', 'jlpt')],
	'grammar/usage': [f('heading'), f('explanation', 'long'), f('jlpt', 'jlpt', true)],
	'grammar/example': JP_EN,
	'grammar/pitfall': PITFALL
};

// Add fields: entries have their own tables; parts reuse the change fields (a usage adds its first
// example). A copy of review/api/src/addition.rs's tables, for the forms.
const kana = (name: string, optional = false) => f(name, 'kana', optional);
const BASIC_FORMS = ['masu_pos', 'masu_neg', 'masu_past', 'masu_past_neg', 'te', 'short_pos', 'short_neg', 'short_past', 'short_past_neg'];
export const ADD_PARENTS: Record<string, string[]> = {
	'verbs/example': ['entry'],
	'verbs/collocation': ['entry'],
	'counters/thing': ['entry'],
	'counters/example': ['entry', 'pitfall'],
	'counters/pitfall': ['entry'],
	'grammar/usage': ['entry'],
	'grammar/example': ['usage', 'pitfall'],
	'grammar/pitfall': ['entry']
};
export const ADD_FIELDS: Record<string, (ReturnType<typeof f> & { default?: string })[]> = {
	...Object.fromEntries(Object.keys(ADD_PARENTS).map((key) => [key, FIELDS[key]])),
	'grammar/usage': [...FIELDS['grammar/usage'], f('example_jp'), f('example_en')],
	'verbs/entry': [
		kana('dict'), f('kanji', 'text', true), f('type', 'choice', false, ['ru', 'u', 'irr.']), f('meaning'),
		f('description', 'long'), f('notes', 'long'), f('jlpt', 'jlpt'),
		f('teGroup', 'choice', true, ['ide', 'ite', 'nde', 'shite', 'tte']),
		...BASIC_FORMS.map((name) => kana(name)), f('example_form', 'form'), f('example_jp'), f('example_en')
	],
	'words/entry': [f('class', 'choice', false, ['i-adjective', 'na-adjective', 'noun']), kana('dict'), f('kanji', 'text', true), f('meaning'), f('jlpt', 'jlpt')],
	'counters/entry': [f('id', 'slug'), f('counter'), kana('reading'), f('meaning'), f('jlpt', 'jlpt'),
		f('sound', 'choice', false, ['h-b', 'h-p', 'irregular', 'k', 'plain', 's']), { ...f('symbol'), default: 'number' }],
	'grammar/entry': [f('id', 'slug'), f('title'), f('summary', 'long'), f('jlpt', 'jlpt'), f('usage_heading'),
		f('usage_explanation', 'long'), f('example_jp'), f('example_en')]
};

const STABLE = 'abcdefghijkmnpqrstuvwxyz23456789';
const newStableId = () => Array.from({ length: 6 }, () => STABLE[Math.floor(Math.random() * STABLE.length)]).join('');

/** A rough new item for the mock: the fields with an id; entries get their id and placeholders. */
function mockItem(dataset: string, kind: string, fields: Json): { item: Json; id: string; title: string } {
	if (kind !== 'entry') {
		const id = newStableId();
		const item: Json = { id, ...fields };
		if (dataset === 'grammar' && kind === 'usage') {
			item.examples = [{ id: newStableId(), jp: fields.example_jp, en: fields.example_en }];
			delete item.example_jp;
			delete item.example_en;
		}
		return { item, id, title: String(fields.jp ?? fields.heading ?? fields.word ?? id) };
	}
	if (dataset === 'verbs') {
		const forms = Object.fromEntries(BASIC_FORMS.map((name) => [name, fields[name]]));
		const label = fields.type === 'ru' ? 'Ru-verb' : fields.type === 'u' ? 'U-verb' : 'Irregular';
		const item: Json = { type: fields.type, label, dict: fields.dict, meaning: fields.meaning, description: fields.description,
			notes: fields.notes, jlpt: fields.jlpt, forms,
			examples: [{ id: newStableId(), form: fields.example_form, jp: fields.example_jp, en: fields.example_en }] };
		if (fields.kanji) item.kanji = fields.kanji;
		return { item, id: fields.dict, title: fields.kanji ? `${fields.dict} (${fields.kanji})` : fields.dict };
	}
	if (dataset === 'words') {
		const item: Json = { class: fields.class, dict: fields.dict, meaning: fields.meaning, jlpt: fields.jlpt, forms: {} };
		if (fields.kanji) item.kanji = fields.kanji;
		return { item, id: `${fields.class}:${fields.dict}`, title: fields.kanji ? `${fields.dict} (${fields.kanji})` : fields.dict };
	}
	if (dataset === 'counters') {
		return { item: { ...fields, symbol: fields.symbol || 'number' }, id: fields.id, title: `${fields.counter} (${fields.reading})` };
	}
	const item = { id: fields.id, title: fields.title, summary: fields.summary, jlpt: fields.jlpt,
		usages: [{ id: newStableId(), heading: fields.usage_heading, explanation: fields.usage_explanation,
			examples: [{ id: newStableId(), jp: fields.example_jp, en: fields.example_en }] }] };
	return { item, id: fields.id, title: fields.title };
}

export const hashOf = (value: unknown) => createHash('sha256').update(JSON.stringify(value)).digest('hex');

type Approval = { dataset: string; kind: string; item_id: string; entry_id: string; reviewer: string; hash: string; created_at: string };
type Suggestion = {
	id: number; action: string; dataset: string; kind: string; item_id: string; entry_id: string; item_title: string;
	author: string; status: string; base_hash: string; proposed: Json | null; furigana: Json | null; dropped_blanks: number;
	comment: string; admin_edit: Json | null; created_at: string; decided_at: string | null;
	parent_kind?: string | null; parent_id?: string | null; exported_at?: string | null;
	decided_by?: string;
	/** The target's JSON when decided (review/api `before_json`). */
	before?: Json | null;
	/** The release that carried it (review/api `released_in`). */
	released_in?: number | null;
};
type ReleaseRow = { id: number; label: string; loaded_at: string };
type StampRow = {
	id: number; dataset: string; kind: string; item_id: string; entry_id: string; item_title: string;
	content_hash: string; by: string; reviewer: string; created_at: string; exported_at: string | null;
};
const RANK: Record<string, number> = { owner: 0, teacher: 1, native: 2 };
type OpinionRow = {
	id: number; dataset: string; kind: string; item_id: string; entry_id: string; item_title: string; anchor_id: number;
	asked_by: string; asked_of: string; question: string; created_at: string; answered_at: string | null;
	pick: number | null; answer: string; cancelled_at: string | null; closed_at: string | null;
};
type QueueRow = { id: number; title: string; description: string; archived: boolean };
type QueueItem = { queue_id: number; dataset: string; kind: string; item_id: string; entry_id: string; title: string; note: string; position: number };

export function reviewMock(ctx: ReviewContext) {
	const approvals: Approval[] = [];
	const suggestions: Suggestion[] = [];
	const comments: { suggestion_id: number; author: string; body: string; created_at: string }[] = [];
	/** When each person last saw each thread: `email/id` → ISO time (review/api `thread_reads`). */
	const reads = new Map<string, string>();
	const markRead = (email: string, id: number, at = now()) => {
		const key = `${email}/${id}`;
		if ((reads.get(key) ?? '') < at) reads.set(key, at);
	};
	const opinions: OpinionRow[] = [];
	const queues: QueueRow[] = [];
	const queueItems: QueueItem[] = [];
	const skips: { queue_id: number; dataset: string; kind: string; item_id: string; reviewer: string }[] = [];
	const stamps: StampRow[] = [];
	let nextId = 1;
	const now = () => new Date().toISOString();
	const releases: ReleaseRow[] = [{ id: 1, label: '2026.11.07', loaded_at: '2026-11-07T08:00:00Z' }];
	// Everyone starts with one change in that release, so Your contributions shows a release and the green
	// Live tag without clicking through suggest, accept, export and a newer load. The data says what each
	// change made it say; `before` is the made-up wording it replaced.
	const SEEDED = [
		{ id: 'iyk45k', form: 'masu_pos', jp: '朝ご飯を食べます。', en: 'I eat breakfast.', was: 'I eat a breakfast.' },
		{ id: 'fukewu', form: 'masu_pos', jp: 'レストランで晩ご飯を食べます。', en: 'I eat dinner at a restaurant.', was: 'I eat dinner in restaurant.' },
		{ id: '5c7yfu', form: 'masu_neg', jp: '甘いものは食べません。', en: "I don't eat sweets.", was: "I don't eat sweet." },
		{ id: '2zr322', form: 'masu_past', jp: 'おすしを食べました。', en: 'I ate sushi.', was: 'I eated sushi.' }
	];
	for (const [i, user] of ctx.users.entries()) {
		const { was, ...value } = SEEDED[i % SEEDED.length];
		const before = { ...value, en: was };
		const decider = user.role === 'admin' ? ctx.users.find((u) => u.role === 'teacher') : ctx.users.find((u) => u.role === 'admin');
		suggestions.push({
			id: nextId++, action: 'change', dataset: 'verbs', kind: 'example', item_id: value.id, entry_id: 'たべる',
			item_title: value.jp, author: user.email, status: 'accepted', base_hash: hashOf(before), proposed: value,
			furigana: null, dropped_blanks: 0, comment: '', admin_edit: null, created_at: '2026-11-01T09:00:00Z',
			decided_at: '2026-11-02T09:00:00Z', decided_by: decider?.email, exported_at: '2026-11-03T09:00:00Z',
			before, released_in: 1
		});
		// Seen long ago: the bell doesn't start with it.
		markRead(user.email, nextId - 1, '2026-11-03T09:00:00Z');
	}
	const nameOf = (email: string) => ctx.users.find((u) => u.email === email)?.display_name ?? '';
	const same = (a: { dataset: string; kind: string; item_id: string }, b: { dataset: string; kind: string; item_id: string }) =>
		a.dataset === b.dataset && a.kind === b.kind && a.item_id === b.item_id;

	// Hashing every part is slow; keep the list until the dataset's entries change (a reload).
	const cache = new Map<string, { source: unknown; list: ReturnType<typeof build> }>();
	function targets(dataset: string) {
		if (!ctx.isLoaded(dataset)) return [];
		const key = ctx.generation();
		const hit = cache.get(dataset);
		if (hit && hit.source === key) return hit.list;
		const list = build(dataset, ctx.entries(dataset));
		cache.set(dataset, { source: key, list });
		return list;
	}

	/** Every loaded target, with its entry, title, position and hash. */
	function build(dataset: string, entries: Entry[]) {
		return entries.flatMap((entry, index) =>
			partsOf(dataset as Dataset, entry.json).map((part, n) => ({
				dataset,
				kind: part.kind as string,
				item_id: part.id,
				entry_id: entry.item_id,
				title: part.kind === 'entry' ? entry.title : String(part.value.jp ?? part.value.heading ?? part.value.word ?? part.id),
				jlpt: (part.value.jlpt as string | undefined) ?? entry.jlpt,
				position: index * 10000 + n,
				hash: hashOf(part.value),
				value: part.value
			}))
		);
	}
	const find = (t: { dataset: string; kind: string; item_id: string }) => targets(t.dataset).find((x) => same(x, t));

	const userOf = (email: string) => ctx.users.find((u) => u.email === email);
	const pendingStamp = (dataset: string, id: string, kind = 'entry') =>
		stamps.find((t) => t.dataset === dataset && t.kind === kind && t.item_id === id && !t.exported_at);
	/** What a stamp covers (the Worker's `covered!`): an entry's whole entry except a verb's examples, or one example. */
	const covers = (dataset: string, kind: string, id: string) => (p: { dataset: string; kind: string; item_id: string; entry_id: string }) =>
		p.dataset === dataset &&
		(kind === 'entry' ? p.entry_id === id && !(dataset === 'verbs' && p.kind === 'example') : p.kind === kind && p.item_id === id);
	const stampOut = (t: StampRow) => ({
		...t, reviewer: undefined, exported_at: undefined, name: userOf(t.reviewer)?.public_name ?? null,
		reviewer_name: nameOf(t.reviewer)
	});
	/** Who a stamp of the target would name, or why it can't be stamped (the Worker's rules). */
	function stampReadiness(dataset: string, id: string, kind = 'entry'): { reviewer: string; role: string } | string {
		const parts = targets(dataset).filter(covers(dataset, kind, id));
		const current = (p: (typeof parts)[number]) =>
			approvals.filter((a) => same(a, p) && a.hash === p.hash);
		if (parts.length === 0 || !parts.every((p) => current(p).length > 0)) return 'every part needs an approval first';
		if (suggestions.some((s) => covers(dataset, kind, id)(s) && s.status === 'open')) {
			return 'settle its open suggestions first';
		}
		const best = parts
			.flatMap(current)
			.map((a) => ({ a, role: userOf(a.reviewer)?.public_role ?? 'native' }))
			.sort((x, y) => RANK[x.role] - RANK[y.role] || x.a.created_at.localeCompare(y.a.created_at))[0];
		return { reviewer: best.a.reviewer, role: best.role };
	}
	const stampsHere = (dataset: string) => canStamp(dataset, 'entry');

	const approvalOut = (a: Approval) => ({
		kind: a.kind, item_id: a.item_id, reviewer_name: nameOf(a.reviewer), mine: a.reviewer === ctx.me.email,
		current: find(a)?.hash === a.hash, created_at: a.created_at
	});
	const suggestionOut = (s: Suggestion) => {
		const current = find(s);
		const adding = s.action === 'add';
		const parentGone = !!s.parent_kind && !find({ dataset: s.dataset, kind: s.parent_kind, item_id: s.parent_id ?? '' });
		return {
			...s, author: undefined, author_name: nameOf(s.author), mine: s.author === ctx.me.email,
			parent_kind: s.parent_kind ?? null, parent_id: s.parent_id ?? null,
			stale: !adding && !!current && current.hash !== s.base_hash,
			gone: adding ? parentGone : !current,
			landed: adding && !!current,
			last_read: reads.get(`${ctx.me.email}/${s.id}`) ?? null,
			comments: comments.filter((c) => c.suggestion_id === s.id).map((c) => ({ author_name: nameOf(c.author), mine: c.author === ctx.me.email, body: c.body, created_at: c.created_at }))
		};
	};

	const openOn = (t: { dataset: string; kind: string; item_id: string }) => suggestions.filter((s) => same(s, t) && s.status === 'open');
	/** What a request is about: the item's open suggestions other than notes. */
	const openChangesOn = (t: { dataset: string; kind: string; item_id: string }) => openOn(t).filter((s) => s.action !== 'note');
	/** Not answered, cancelled or closed. */
	const isOpen = (o: OpinionRow) => !o.answered_at && !o.cancelled_at && !o.closed_at;
	/** Open, and the item still has an open change. */
	const isWaiting = (o: OpinionRow) => isOpen(o) && openChangesOn(o).length > 0;
	const waitingFor = (t: { dataset: string; kind: string; item_id: string }) => opinions.find((o) => same(o, t) && isWaiting(o));
	/** As the Worker: deciding or withdrawing the item's last open change closes its open request. */
	const closeOpinions = (t: { dataset: string; kind: string; item_id: string }) => {
		if (openChangesOn(t).length) return;
		for (const o of opinions) if (same(o, t) && isOpen(o)) o.closed_at = now();
	};
	/** The mock users have no numbers of their own; a person's number is their place in the list. */
	const numberOf = (email: string) => ctx.users.findIndex((u) => u.email === email) + 1;
	const opinionOut = (o: OpinionRow) => ({
		id: o.id, dataset: o.dataset, kind: o.kind, item_id: o.item_id, entry_id: o.entry_id, item_title: o.item_title,
		anchor_id: o.anchor_id, asked_by_name: nameOf(o.asked_by), asked_of_name: nameOf(o.asked_of),
		mine_asked: o.asked_by === ctx.me.email, mine_to_answer: o.asked_of === ctx.me.email, question: o.question,
		created_at: o.created_at, answered_at: o.answered_at, pick: o.pick, answer: o.answer, cancelled_at: o.cancelled_at,
		closed_at: o.closed_at, waiting: isWaiting(o)
	});

	/** The same rule as review/api's reply events: others' comments in threads you're in, and decisions on
	 * your suggestions by someone else. Newest first. */
	function repliesFor(email: string) {
		const about = (s: Suggestion) => ({
			suggestion_id: s.id, item_title: s.item_title, dataset: s.dataset, kind: s.kind, item_id: s.item_id,
			entry_id: s.entry_id, action: s.action, parent_kind: s.parent_kind ?? null, parent_id: s.parent_id ?? null, course_id: null
		});
		const since = (s: Suggestion) => reads.get(`${email}/${s.id}`) ?? '';
		const out = [];
		for (const s of suggestions) {
			const inThread = s.author === email || comments.some((c) => c.suggestion_id === s.id && c.author === email);
			if (inThread) {
				for (const c of comments.filter((c) => c.suggestion_id === s.id && c.author !== email)) {
					out.push({ ...about(s), asked_of_name: '', to_you: true, what: 'comment', by_name: nameOf(c.author), at: c.created_at, body: c.body.length > 140 ? `${c.body.slice(0, 140)}…` : c.body, unread: c.created_at > since(s) });
				}
			}
			const decider = s.decided_by;
			if (s.author === email && (s.status === 'accepted' || s.status === 'declined') && decider && decider !== email && s.decided_at) {
				out.push({ ...about(s), asked_of_name: '', to_you: true, what: s.status, by_name: nameOf(decider), at: s.decided_at, body: '', unread: s.decided_at > since(s) });
			}
		}
		// Second opinions: the asked person hears of a request or its cancelling, the asker of the answer, and the
		// authors of the item's suggestions (open when it was asked) of all three.
		for (const o of opinions) {
			const anchor = suggestions.find((s) => s.id === o.anchor_id);
			if (!anchor) continue;
			const author = suggestions.some(
				(m) => m.author === email && same(m, o) && m.status !== 'withdrawn' && m.created_at <= o.created_at &&
					(!m.decided_at || m.decided_at > o.created_at)
			);
			const event = (what: string, at: string, actor: string, text: string, direct: boolean) =>
				out.push({ ...about(anchor), what, by_name: nameOf(actor), at, body: text.length > 140 ? `${text.slice(0, 140)}…` : text, unread: at > since(anchor), asked_of_name: nameOf(o.asked_of), to_you: direct });
			if (o.asked_of === email || (author && email !== o.asked_by)) event('opinion_asked', o.created_at, o.asked_by, o.question, o.asked_of === email);
			if (o.answered_at && (o.asked_by === email || (author && email !== o.asked_of))) event('opinion_answered', o.answered_at, o.asked_of, o.answer, o.asked_by === email);
			if (o.cancelled_at && o.asked_of === email) event('opinion_cancelled', o.cancelled_at, o.asked_by, o.question, true);
		}
		return out.sort((a, b) => b.at.localeCompare(a.at));
	}

	function queueOut(q: QueueRow) {
		const items = queueItems.filter((i) => i.queue_id === q.id).sort((a, b) => a.position - b.position).map((i) => {
			const current = find(i);
			const approved = !!current && approvals.some((a) => same(a, i) && a.reviewer === ctx.me.email && a.hash === current.hash);
			const suggested = suggestions.some((s) => same(s, i) && s.author === ctx.me.email && ['open', 'accepted'].includes(s.status));
			const skipped = skips.some((k) => k.queue_id === q.id && same(k, i) && k.reviewer === ctx.me.email);
			const mine = approved ? 'approved' : suggested ? 'suggested' : skipped ? 'skipped' : null;
			return { ...i, queue_id: undefined, gone: !current, mine };
		});
		const summary = {
			...q,
			total: items.length,
			done: items.filter((i) => i.gone || i.mine).length,
			with_suggestion: items.filter((i) => suggestions.some((s) => same(s, i) && s.status === 'open')).length
		};
		return { queue: summary, items };
	}

	function picked(body: Json) {
		const filter = body.filter ?? {};
		const lines = String(body.ids_text ?? '').split('\n').map((l) => l.trim()).filter(Boolean);
		const ids: string[] = [...(filter.ids ?? []), ...lines];
		const kinds: string[] = filter.kinds ?? [];
		const levels: string[] = filter.jlpt ?? [];
		const items = targets(String(filter.dataset ?? '')).filter(
			(t) =>
				(!kinds.length || kinds.includes(t.kind)) &&
				(!levels.length || levels.includes(t.jlpt ?? '')) &&
				(!filter.never_approved || !approvals.some((a) => same(a, t))) &&
				(!ids.length || ids.includes(t.item_id))
		);
		const unmatched = lines.filter((l) => !items.some((i) => i.item_id === l));
		return { items, unmatched, lines };
	}

	/** The proposed item: `edits` trimmed over the current one; an empty optional field is removed. */
	function proposedFrom(t: { dataset: string; kind: string }, current: Json, edits: Json): Json | string {
		const fields = FIELDS[`${t.dataset}/${t.kind}`] ?? [];
		const proposed: Json = { ...current };
		for (const [key, raw] of Object.entries(edits)) {
			const field = fields.find((x) => x.name === key);
			if (!field) return `${key} can't be changed here; leave a note instead`;
			const value = String(raw ?? '').trim();
			if (value.length > 2000) return `${key} is too long`;
			if (!value) {
				if (!field.optional) return `${key} can't be empty`;
				delete proposed[key];
			} else if (field.choices.length && !field.choices.includes(value)) {
				return `${key} must be one of: ${field.choices.join(', ')}`;
			} else proposed[key] = value;
		}
		if (JSON.stringify(proposed) === JSON.stringify(current)) return 'nothing changed';
		if (t.dataset === 'verbs' && t.kind === 'example' && proposed.form !== current.form && !ctx.formIds().includes(proposed.form)) {
			return `there is no form called ${proposed.form}`;
		}
		return proposed;
	}

	function checkFurigana(add: Json | undefined): string | undefined {
		for (const [key, value] of Object.entries(add ?? {})) {
			if (!/^[一-鿿々]+$/.test(key)) return `readings are for kanji: ${key}`;
			if (Object.hasOwn(ctx.readings(), key)) return `${key} already has a reading`;
			if (!/^[ぁ-ゟー]+$/.test(String(value))) return `a reading is written in hiragana: ${value}`;
		}
	}

	const targetOf = (body: Json) => ({ dataset: String(body.dataset ?? ''), kind: String(body.kind ?? ''), item_id: String(body.id ?? '') });

	function handle(path: string, method: string, params: URLSearchParams, body: Json): Reply | undefined {
		const admin = path.startsWith('/admin/');
		if ((path === '/inbox' || path === '/decide') && ctx.me.role === 'reviewer') {
			return [403, { error: "this account can't do that" }];
		}
		const adminPaths = ['/admin/stamp', '/admin/stamp/withdraw', '/admin/stampable', '/admin/export', '/admin/exported'];
		if (admin && (adminPaths.includes(path) || path.startsWith('/admin/queues'))) {
			if (ctx.me.role !== 'admin') return [403, { error: "this account can't do that" }];
		}
		const by = ctx.me.email;
		if (path === '/review' && method === 'GET') {
			const dataset = params.get('dataset') ?? '';
			const id = params.get('id') ?? '';
			if (!DATASETS.includes(dataset)) return [400, { error: 'unknown dataset' }];
			return [200, {
				parts: targets(dataset).filter((t) => t.entry_id === id).map((t) => ({ kind: t.kind, item_id: t.item_id, content_hash: t.hash })),
				approvals: approvals.filter((a) => a.dataset === dataset && a.entry_id === id).map(approvalOut),
				suggestions: suggestions.filter((s) => s.dataset === dataset && s.entry_id === id).reverse().map(suggestionOut),
				stamp: stampsHere(dataset) && pendingStamp(dataset, id) ? stampOut(pendingStamp(dataset, id)!) : null,
				stampable: stampsHere(dataset) && !pendingStamp(dataset, id) && typeof stampReadiness(dataset, id) !== 'string',
				opinions: opinions.filter((o) => o.dataset === dataset && o.entry_id === id).map(opinionOut)
			}];
		}
		if (path === '/admin/stampable' && method === 'GET') {
			const entries = ['counters', 'grammar', 'verbs', 'words'].flatMap((d) => {
				const all = targets(d);
				const titleOf = (id: string) => all.find((t) => t.kind === 'entry' && t.item_id === id)?.title ?? id;
				return all
					.filter((t) => canStamp(d, t.kind) && !t.value.review && !pendingStamp(d, t.item_id, t.kind))
					.filter((t) => typeof stampReadiness(d, t.item_id, t.kind) !== 'string')
					.map((t) => ({ dataset: d, kind: t.kind, item_id: t.item_id, entry_id: t.entry_id, entry_title: titleOf(t.entry_id), title: t.title }));
			});
			return [200, { entries }];
		}
		if (path === '/admin/stamp' || path === '/admin/stamp/withdraw') {
			const dataset = String(body.dataset ?? '');
			const id = String(body.id ?? '');
			const kind = String(body.kind ?? 'entry');
			if (!canStamp(dataset, kind)) return [400, { error: "this can't take a stamp" }];
			const pending = pendingStamp(dataset, id, kind);
			if (path === '/admin/stamp/withdraw') {
				if (!pending) return [404, { error: 'there is no stamp waiting for export on that' }];
				stamps.splice(stamps.indexOf(pending), 1);
				return [200, { withdrawn: true }];
			}
			if (pending) return [200, stampOut(pending)];
			const item = find({ dataset, kind, item_id: id });
			if (!item) return [404, { error: NOT_LOADED }];
			const ready = stampReadiness(dataset, id, kind);
			if (typeof ready === 'string') return [409, { error: ready }];
			const row: StampRow = { id: nextId++, dataset, kind, item_id: id, entry_id: item.entry_id, item_title: item.title,
				content_hash: item.hash, by: ready.role, reviewer: ready.reviewer, created_at: now(), exported_at: null };
			stamps.push(row);
			return [201, stampOut(row)];
		}
		if (path === '/admin/export' && method === 'GET') {
			const waiting = suggestions.filter((s) => s.status === 'accepted' && !s.exported_at);
			return [200, {
				files: {},
				suggestions: waiting.map((s) => ({
					id: s.id, action: s.action, dataset: s.dataset, kind: s.kind, item_id: s.item_id, entry_id: s.entry_id,
					parent_kind: s.parent_kind ?? null, parent_id: s.parent_id ?? null, item_title: s.item_title,
					item: ['change', 'add'].includes(s.action) ? (s.admin_edit ?? s.proposed) : null,
					editable: null, furigana: s.furigana, comment: s.comment,
					credit: { role: userOf(s.author)?.public_role ?? 'native', name: userOf(s.author)?.public_name ?? null },
					decided_at: s.decided_at
				})),
				stamps: stamps.filter((t) => !t.exported_at).map(stampOut)
			}];
		}
		if (path === '/admin/exported' && method === 'POST') {
			const ids = (v: unknown) => (Array.isArray(v) ? v.map(Number) : []);
			const marked = suggestions.filter((s) => ids(body.suggestions).includes(s.id) && s.status === 'accepted' && !s.exported_at);
			const markedStamps = stamps.filter((t) => ids(body.stamps).includes(t.id) && !t.exported_at);
			for (const row of [...marked, ...markedStamps]) row.exported_at = now();
			// As if the owner signed it at once and the site loaded the newer file today: the Worker files an
			// exported change under the first newer load's release. Notes never ship.
			const shipped = marked.filter((s) => s.action !== 'note');
			if (shipped.length) {
				const at = now();
				const label = at.slice(0, 10).replaceAll('-', '.');
				const release = releases.find((r) => r.label === label) ?? { id: releases.length + 1, label, loaded_at: at };
				if (!releases.includes(release)) releases.push(release);
				for (const s of shipped) s.released_in = release.id;
			}
			return [200, { suggestions: marked.length, stamps: markedStamps.length }];
		}
		if (path === '/approve' || path === '/approve/withdraw') {
			const t = targetOf(body);
			const current = find(t);
			const index = approvals.findIndex((a) => same(a, t) && a.reviewer === by);
			if (index >= 0) approvals.splice(index, 1);
			if (path === '/approve') {
				if (!current) return [404, { error: NOT_LOADED }];
				if (current.hash !== body.content_hash) return [409, { error: STALE }];
				approvals.push({ ...t, entry_id: current.entry_id, reviewer: by, hash: current.hash, created_at: now() });
			}
			const entry = current?.entry_id;
			return [200, { approvals: approvals.filter((a) => a.dataset === t.dataset && a.entry_id === entry).map(approvalOut) }];
		}
		if (path === '/add' && method === 'POST') {
			const dataset = String(body.dataset ?? '');
			const kind = String(body.kind ?? '');
			const fields: Json = Object.fromEntries(Object.entries(body.fields ?? {}).map(([k, v]) => [k, String(v ?? '').trim()]));
			const table = ADD_FIELDS[`${dataset}/${kind}`] ?? [];
			const missing = table.find((x) => !x.optional && !('default' in x) && !fields[x.name]);
			if (missing) return [400, { error: `${missing.name} can't be empty` }];
			let parentEntry: string | undefined;
			if (body.parent) {
				const parent = find({ dataset, kind: body.parent.kind, item_id: body.parent.id });
				if (!parent) return [404, { error: NOT_LOADED }];
				if (!(ADD_PARENTS[`${dataset}/${kind}`] ?? []).includes(body.parent.kind)) {
					return [400, { error: `${kind} can't be added there` }];
				}
				parentEntry = parent.entry_id;
			}
			const built = mockItem(dataset, kind, fields);
			const { item, title } = built;
			let { id } = built;
			// The verb-id rule: a kana already used by a loaded verb needs the kanji, as `kana:kanji`.
			if (dataset === 'verbs' && kind === 'entry' && targets(dataset).some((t) => t.kind === 'entry' && t.item_id === id)) {
				if (!fields.kanji) return [400, { error: `${id} is already a verb; add its kanji so the new one gets its own id` }];
				id = `${fields.dict}:${fields.kanji}`;
				item.id = id;
			}
			if (kind === 'entry' && targets(dataset).some((t) => t.kind === 'entry' && t.item_id === id)) {
				return [409, { error: `${id} is already in the data` }];
			}
			const pending = suggestions.find((x) => x.action === 'add' && x.dataset === dataset && x.item_id === id && x.status === 'open');
			if (kind === 'entry' && pending) {
				if (pending.author === by) return [200, suggestionOut(pending)];
				return [409, { error: `someone already suggested adding ${id}; reply on their suggestion instead` }];
			}
			const s: Suggestion = {
				id: nextId++, action: 'add', dataset, kind, item_id: id, entry_id: parentEntry ?? id, item_title: title,
				author: by, status: 'open', base_hash: '', proposed: item,
				furigana: body.furigana && Object.keys(body.furigana).length ? body.furigana : null, dropped_blanks: 0,
				comment: String(body.comment ?? '').trim(), admin_edit: null, created_at: now(), decided_at: null,
				parent_kind: body.parent?.kind ?? null, parent_id: body.parent?.id ?? null
			};
			suggestions.push(s);
			markRead(by, s.id);
			return [201, suggestionOut(s)];
		}
		if (path === '/additions' && method === 'GET') {
			const dataset = params.get('dataset') ?? '';
			const listed = suggestions.filter((x) => x.action === 'add' && x.kind === 'entry' && x.dataset === dataset && x.status !== 'withdrawn');
			return [200, { suggestions: listed.reverse().map(suggestionOut) }];
		}
		if (path === '/suggest') {
			const t = targetOf(body);
			const current = find(t);
			if (!current) return [404, { error: NOT_LOADED }];
			if (current.hash !== body.base_hash) return [409, { error: STALE }];
			const comment = String(body.comment ?? '').trim();
			let proposed: Json | null = null;
			if (body.action === 'change') {
				const result = proposedFrom(t, current.value, body.edits ?? {});
				if (typeof result === 'string') return [400, { error: result }];
				const problem = checkFurigana(body.furigana);
				if (problem) return [400, { error: problem }];
				proposed = result;
			} else if (body.action === 'note' && !comment) return [400, { error: 'a note needs a comment' }];
			const furigana = body.furigana && Object.keys(body.furigana).length ? body.furigana : null;
			const existing = suggestions.find(
				(s) => same(s, t) && s.author === by && s.status === 'open' && s.action === body.action &&
					JSON.stringify(s.proposed) === JSON.stringify(proposed) && s.comment === comment
			);
			if (existing) return [200, suggestionOut(existing)];
			const s: Suggestion = {
				id: nextId++, action: body.action, ...t, entry_id: current.entry_id, item_title: current.title, author: by,
				status: 'open', base_hash: current.hash, proposed, furigana, dropped_blanks: 0, comment, admin_edit: null,
				created_at: now(), decided_at: null
			};
			suggestions.push(s);
			markRead(by, s.id);
			return [201, suggestionOut(s)];
		}
		const suggestion = suggestions.find((s) => s.id === Number(body.id ?? body.suggestion_id));
		if (path === '/suggest/withdraw') {
			if (!suggestion || suggestion.status !== 'open') return [409, { error: DECIDED }];
			if (suggestion.author !== by) return [403, { error: 'only the person who suggested it can withdraw it' }];
			Object.assign(suggestion, { status: 'withdrawn', decided_at: now() });
			closeOpinions(suggestion);
			return [200, suggestionOut(suggestion)];
		}
		if (path === '/contributions' && method === 'GET') {
			// Mine, newest first, with the Worker's rules: released changes by release (newest first), `before` as
			// recorded when decided (the item as it is now while open), others' comments as replies, and a
			// declined change's reason the decider's newest comment at or after the decision.
			const mine = suggestions.filter((s) => s.author === by && s.status !== 'withdrawn').reverse();
			const change = (s: Suggestion) => {
				const reason =
					s.status === 'declined'
						? comments.filter((c) => c.suggestion_id === s.id && c.author === s.decided_by && s.decided_at && c.created_at >= s.decided_at).at(-1)
						: undefined;
				const live = () => find(s)?.value ?? null;
				return {
					id: s.id, action: s.action, dataset: s.dataset, kind: s.kind, item_id: s.item_id, entry_id: s.entry_id,
					parent_kind: s.parent_kind ?? null, parent_id: s.parent_id ?? null, item_title: s.item_title,
					proposed: s.proposed, admin_edit: s.admin_edit, furigana: s.furigana, comment: s.comment,
					created_at: s.created_at, decided_at: s.decided_at,
					before: s.before ?? (s.status === 'open' || s.status === 'declined' ? live() : null),
					replies: comments.filter((c) => c.suggestion_id === s.id && c.author !== by).length,
					reason: reason ? { by_name: nameOf(reason.author), body: reason.body } : null
				};
			};
			const live = mine.filter((s) => s.released_in);
			const shipped = releases
				.map((r) => ({ label: r.label, loaded_at: r.loaded_at, changes: live.filter((s) => s.released_in === r.id).map(change) }))
				.filter((r) => r.changes.length)
				.reverse();
			const sets = new Map<string, { dataset: string; approved: number; suggested: number }>();
			const set = (dataset: string) => sets.get(dataset) ?? sets.set(dataset, { dataset, approved: 0, suggested: 0 }).get(dataset)!;
			for (const a of approvals.filter((a) => a.reviewer === by)) set(a.dataset).approved++;
			for (const s of mine) set(s.dataset).suggested++;
			const me = userOf(by);
			return [200, {
				counts: {
					approved: approvals.filter((a) => a.reviewer === by).length, suggested: mine.length,
					accepted: mine.filter((s) => s.status === 'accepted').length, live: live.length
				},
				credit: { name: me?.public_name ?? null, role: me?.public_role ?? 'native' },
				releases: shipped,
				accepted: mine.filter((s) => s.status === 'accepted' && !s.released_in).map(change),
				waiting: mine.filter((s) => s.status === 'open').map(change),
				declined: mine.filter((s) => s.status === 'declined').map(change),
				datasets: [...sets.values()]
			}];
		}
		if (path === '/replies' && method === 'GET') {
			const list = repliesFor(by);
			return [200, { unread: list.filter((r) => r.unread).length, replies: list.slice(0, 50) }];
		}
		if (path === '/replies/read' && method === 'POST') {
			const ids: number[] = body.all === true ? repliesFor(by).filter((r) => r.unread).map((r) => r.suggestion_id) : Array.isArray(body.ids) ? body.ids : [];
			const courses = Array.isArray(body.courses) ? body.courses : [];
			// Course events aren't in this mock's replies, so reading a course changes nothing here.
			if (!ids.length && !courses.length && body.all !== true) return [400, { error: 'send ids (1 to 200 suggestions) or all' }];
			for (const id of ids) markRead(by, id);
			return [200, { unread: repliesFor(by).filter((r) => r.unread).length }];
		}
		if (path === '/comment') {
			if (!suggestion) return [404, { error: 'no such suggestion' }];
			const text = String(body.body ?? '').trim();
			if (!text) return [400, { error: "a comment can't be empty" }];
			comments.push({ suggestion_id: suggestion.id, author: by, body: text, created_at: now() });
			markRead(by, suggestion.id);
			return [201, suggestionOut(suggestion)];
		}
		if (path === '/queues' || path === '/admin/queues') {
			if (method === 'GET') {
				const listed = queues.filter((q) => path === '/admin/queues' || !q.archived).reverse();
				return [200, { queues: listed.map((q) => queueOut(q).queue) }];
			}
			const title = String(body.title ?? '').trim();
			if (!title) return [400, { error: 'a queue needs a title' }];
			const { items } = picked(body);
			if (!items.length) return [400, { error: 'nothing matches' }];
			if (items.length > 500) return [400, { error: 'a queue holds at most 500 items; narrow the filter' }];
			const q = { id: nextId++, title, description: String(body.description ?? '').trim(), archived: false };
			queues.push(q);
			for (const i of items) {
				queueItems.push({ queue_id: q.id, dataset: i.dataset, kind: i.kind, item_id: i.item_id, entry_id: i.entry_id, title: i.title, note: '', position: i.position });
			}
			return [201, queueOut(q)];
		}
		if (path === '/admin/queues/preview') {
			const { items, unmatched, lines } = picked(body);
			if (lines.length > 500) return [400, { error: 'paste at most 500 ids' }];
			return [200, { count: items.length, items: items.slice(0, 50).map((i) => ({ ...i, note: '', gone: false, mine: null, value: undefined })), unmatched }];
		}
		const queue = queues.find((q) => q.id === Number(params.get('id') ?? body.queue_id ?? body.id));
		if (path === '/queue' || path.startsWith('/queue/') || path.startsWith('/admin/queues/')) {
			if (!queue || (queue.archived && ctx.me.role !== 'admin')) return [404, { error: 'no such queue' }];
			if (path === '/admin/queues/update') Object.assign(queue, { title: String(body.title).trim(), description: String(body.description ?? ''), archived: !!body.archived });
			const t = targetOf(body);
			const item = queueItems.find((i) => i.queue_id === queue.id && same(i, t));
			if (['/queue/skip', '/admin/queues/note', '/admin/queues/remove'].includes(path) && !item) {
				return [404, { error: "that isn't in this queue" }];
			}
			if (path === '/queue/skip') skips.push({ queue_id: queue.id, ...t, reviewer: by });
			if (path === '/admin/queues/note' && item) item.note = String(body.note ?? '').trim();
			if (path === '/admin/queues/remove' && item) queueItems.splice(queueItems.indexOf(item), 1);
			return [200, queueOut(queue)];
		}
		/** The target's JSON now, or null when it left the data. */
		const currentOf = (s: Suggestion) => {
			const current = find(s);
			return current ? (s.kind === 'entry' ? current.value : partOf(current.value, s.kind, s.item_id) ?? null) : null;
		};
		/** As the Worker's `japanese_only`: a change whose every edited field (blanks aside) is Japanese. */
		const japaneseOnly = (s: Suggestion) => {
			const current = currentOf(s);
			if (s.action !== 'change' || !current || !s.proposed) return false;
			const keys = new Set([...Object.keys(current), ...Object.keys(s.proposed)]);
			const edited = [...keys].filter(
				(k) => k !== 'particle_blanks' && JSON.stringify(current[k]) !== JSON.stringify(s.proposed?.[k])
			);
			return edited.length > 0 && edited.every((k) => JAPANESE_FIELDS.has(k));
		};
		if (path === '/inbox') {
			const status = params.get('status') ?? 'open';
			// An item waiting for a second opinion leaves Open and shows under Waiting.
			const shown = (s: Suggestion) =>
				status === 'open' ? s.status === 'open' && !waitingFor(s)
				: status === 'waiting' ? s.status === 'open' && !!waitingFor(s)
				: s.status === status;
			return [200, {
				suggestions: suggestions.filter(shown).map((s) => {
					const asked = opinions.filter((o) => same(o, s) && !o.cancelled_at && !o.closed_at).at(-1);
					return { ...suggestionOut(s), current: currentOf(s), japanese_only: japaneseOnly(s), opinion: asked ? opinionOut(asked) : null };
				})
			}];
		}
		const canAsk = ctx.me.role === 'admin' || ctx.me.role === 'teacher';
		if (path === '/opinion/candidates' && method === 'GET') {
			if (!canAsk) return [403, { error: "this account can't do that" }];
			const t = { dataset: params.get('dataset') ?? '', kind: params.get('kind') ?? '', item_id: params.get('id') ?? '' };
			const open = openOn(t);
			const seenOf = (u: User) =>
				approvals.some((a) => same(a, t) && a.reviewer === u.email) ? 'approved'
				: suggestions.some((s) => same(s, t) && s.author === u.email) ? 'suggested'
				: comments.some((c) => open.some((s) => s.id === c.suggestion_id) && c.author === u.email) ? 'commented'
				: null;
			const candidates = ctx.users
				.filter((u) => u.email !== by && !open.some((s) => s.author === u.email))
				.map((u) => ({ user: numberOf(u.email), name: u.display_name, role: u.role, seen: seenOf(u) }));
			return [200, { candidates }];
		}
		if (path === '/opinion/ask' && method === 'POST') {
			if (!canAsk) return [403, { error: "this account can't do that" }];
			const t = targetOf(body);
			const question = String(body.question ?? '').trim();
			if (question.length > 2000) return [400, { error: 'the question is too long' }];
			const current = find(t);
			if (!current) return [404, { error: NOT_LOADED }];
			const open = openOn(t);
			const changes = openChangesOn(t);
			if (!changes.length) return [409, { error: 'nothing open to give an opinion on' }];
			const asked = ctx.users[Number(body.user) - 1];
			if (!asked) return [400, { error: 'no such reviewer' }];
			if (asked.email === by) return [400, { error: "you can't ask yourself" }];
			if (open.some((s) => s.author === asked.email)) return [400, { error: 'they wrote one of these suggestions' }];
			if (opinions.some((o) => same(o, t) && isOpen(o))) return [409, { error: 'someone was already asked about this item' }];
			const o: OpinionRow = {
				id: nextId++, ...t, entry_id: current.entry_id, item_title: current.title, anchor_id: changes[0].id,
				asked_by: by, asked_of: asked.email, question, created_at: now(), answered_at: null, pick: null, answer: '', cancelled_at: null,
				closed_at: null
			};
			opinions.push(o);
			markRead(by, o.anchor_id);
			return [201, { id: o.id }];
		}
		if (path === '/opinion/cancel' || path === '/opinion/answer') {
			const o = opinions.find((x) => x.id === Number(body.id));
			if (!o) return [404, { error: 'no such request' }];
			const answering = path === '/opinion/answer';
			if (answering ? o.asked_of !== by : o.asked_by !== by) {
				return [403, { error: answering ? 'only the person asked can answer' : 'only the person who asked can cancel' }];
			}
			if (o.answered_at || o.cancelled_at) return [409, { error: 'that request was already answered or cancelled' }];
			if (o.closed_at) return [409, { error: 'already decided' }];
			if (!isWaiting(o)) return [409, { error: 'already decided' }];
			if (!answering) {
				o.cancelled_at = now();
				return [200, {}];
			}
			const text = String(body.body ?? '').trim();
			const pick = body.pick === null || body.pick === undefined ? null : Number(body.pick);
			if (pick === null && !text) return [400, { error: 'say why neither works' }];
			const picked = pick === null ? null : openChangesOn(o).find((s) => s.id === pick);
			if (pick !== null && !picked) return [400, { error: 'pick one of the open suggestions' }];
			if (picked && picked.author === by) return [400, { error: "you can't pick your own suggestion" }];
			Object.assign(o, { answered_at: now(), pick, answer: text });
			markRead(by, o.anchor_id);
			return [200, {}];
		}
		if (path === '/decide') {
			if (!suggestion) return [404, { error: 'no such suggestion' }];
			if (suggestion.author === by) {
				return [403, { error: 'someone else decides your own suggestion; withdraw it instead' }];
			}
			if (suggestion.status !== 'open') return [409, { error: DECIDED }];
			if (ctx.me.role === 'native') {
				const edits = Object.keys(body.edits ?? {});
				if (!japaneseOnly(suggestion) || !edits.every((k) => JAPANESE_FIELDS.has(k))) {
					return [403, { error: 'a teacher or Martin decides this one: it changes more than Japanese text' }];
				}
			}
			const out = suggestionOut(suggestion);
			let warning: string | undefined;
			if (body.decision === 'accept') {
				const edits = body.edits && Object.keys(body.edits).length ? body.edits : null;
				const current = find(suggestion);
				if (suggestion.action === 'add') {
					if (out.gone) return [404, { error: "the place this was added to isn't in the loaded data" }];
					if (edits) suggestion.admin_edit = { ...suggestion.proposed, ...edits };
				} else if (edits) {
					if (!current) return [404, { error: NOT_LOADED }];
					const result = proposedFrom(suggestion, current.value, edits);
					if (typeof result === 'string') return [400, { error: result }];
					suggestion.admin_edit = result;
					if (body.furigana && Object.keys(body.furigana).length) suggestion.furigana = body.furigana;
				} else if (suggestion.action === 'change' && out.stale) {
					return [409, { error: 'the data changed since this was suggested; use Edit then accept' }];
				}
				if (suggestion.action === 'delete' && suggestion.kind === 'entry' && ['verbs', 'words'].includes(suggestion.dataset)) {
					warning = `Saved favourites, quiz history and widgets that point at ${suggestion.item_title} will be dropped when this is exported.`;
					if (!body.confirm) return [400, { error: warning }];
				}
			}
			const declined: number[] = [];
			if (body.decision === 'accept') {
				// Accepting one change declines the other open changes and removals on the same item (not notes, not the
				// decider's own), each with a comment saying why.
				const others = openOn(suggestion).filter(
					(x) => x.id !== suggestion.id && x.author !== by && (x.action === 'change' || x.action === 'delete') &&
						(ctx.me.role !== 'native' || japaneseOnly(x))
				);
				for (const other of others) {
					Object.assign(other, { status: 'declined', decided_at: now(), decided_by: by, before: find(other)?.value ?? null });
					comments.push({ suggestion_id: other.id, author: by, body: `Declined: ${nameOf(suggestion.author)}'s suggestion was accepted instead.`, created_at: now() });
					declined.push(other.id);
				}
			}
			Object.assign(suggestion, {
				status: body.decision === 'accept' ? 'accepted' : 'declined', decided_at: now(), decided_by: by,
				// What it replaced, or what it was declined against, kept for Your contributions.
				before: find(suggestion)?.value ?? null
			});
			closeOpinions(suggestion);
			markRead(by, suggestion.id);
			const reply = String(body.reply ?? '').trim();
			if (reply) comments.push({ suggestion_id: suggestion.id, author: by, body: reply, created_at: now() });
			return [200, { ...suggestionOut(suggestion), warning, ...(body.decision === 'accept' ? { declined } : {}) }];
		}
		return undefined;
	}

	/** `(approved targets, open suggestions)` for a browse row. */
	function counts(dataset: string, entryId: string) {
		const own = targets(dataset).filter((t) => t.entry_id === entryId);
		return {
			approved: own.filter((t) => approvals.some((a) => same(a, t) && a.hash === t.hash)).length,
			open: suggestions.filter((s) => s.dataset === dataset && s.entry_id === entryId && s.status === 'open').length,
			hash: own[0]?.hash ?? 'mock'
		};
	}

	/** What the course mock uses to propose, withdraw and read a grammar proposal (course_routes.rs' `propose`). */
	const proposals = {
		add: (body: Json) => (handle('/add', 'POST', new URLSearchParams(), body) ?? [500, { error: 'no add' }]) as Reply,
		withdraw: (id: number) => (handle('/suggest/withdraw', 'POST', new URLSearchParams(), { id }) ?? [500, { error: 'no withdraw' }]) as Reply,
		info(id: number) {
			const s = suggestions.find((x) => x.id === id);
			if (!s) return undefined;
			// An accepted point takes the wording the decider edited it to.
			const accepted = s.status === 'accepted' ? (s.admin_edit ?? s.proposed) : null;
			return { status: s.status, title: String(accepted?.title ?? s.item_title), jlpt: String((accepted ?? s.proposed)?.jlpt ?? '') || null };
		},
		seed(fields: Record<string, string>, author: string, status: string) {
			const { item, id, title } = mockItem('grammar', 'entry', fields);
			const decided = status === 'open' ? {} : { decided_at: '2026-11-21T09:00:00Z', decided_by: ctx.users.find((u) => u.role === 'admin')?.email };
			suggestions.push({
				id: nextId++, action: 'add', dataset: 'grammar', kind: 'entry', item_id: id, entry_id: id, item_title: title, author,
				status, base_hash: '', proposed: item, furigana: null, dropped_blanks: 0, comment: '', admin_edit: null,
				created_at: '2026-11-20T09:00:00Z', decided_at: null, parent_kind: null, parent_id: null, ...decided
			});
			markRead(author, nextId - 1, '2026-11-22T09:00:00Z');
			return nextId - 1;
		}
	};

	return { handle, counts, proposals };
}
