// Pure helpers for the course builder: no Svelte, no fetch, so they are unit-tested on their own.
import type { CourseChecks as CourseChecksResult, Course, CourseCheck, CourseComment, CourseItem, CourseItemRef, CourseKind, CourseLesson, CourseSave, CourseStatus } from './api.ts';

/** The same item: dataset, kind and id. */
export const sameItem = (a: CourseItemRef, b: CourseItemRef) =>
	a.dataset === b.dataset && a.kind === b.kind && a.item_id === b.item_id;

/** Moves the entry at `index` one place up (-1) or down (1). At either end it changes nothing. */
export function moveItem<T>(items: T[], index: number, direction: -1 | 1): T[] {
	const to = index + direction;
	if (index < 0 || index >= items.length || to < 0 || to >= items.length) return items;
	const next = items.slice();
	[next[index], next[to]] = [next[to], next[index]];
	return next;
}

/** Appends an item to a lesson unless it is already there (the same item may sit in another lesson). */
export function addToLesson<T extends CourseItemRef>(items: T[], item: T): T[] {
	return items.some((i) => sameItem(i, item)) ? items : [...items, item];
}

/** Takes out the entry at `index`, keeping the order of the rest. */
export const removeItem = <T>(items: T[], index: number): T[] =>
	index < 0 || index >= items.length ? items : items.filter((_, i) => i !== index);

/** A lesson is ready for review with a title, a goal and at least one item. */
export const lessonFilled = (lesson: Pick<CourseLesson, 'title' | 'goal' | 'items'>) =>
	lesson.title.trim() !== '' && lesson.goal.trim() !== '' && lesson.items.length > 0;

/** The course's status in words; an approved course being edited again says so. */
export function courseStatusLabel(course: { status: CourseStatus; approved: unknown }): string {
	switch (course.status) {
		case 'draft':
			return course.approved ? 'Changes since approval' : 'Draft';
		case 'in_review':
			return 'In review';
		case 'approved':
			return 'Approved';
		case 'withdrawn':
			return 'Withdrawn';
	}
}

/** The card's lessons bar in words. `filled` is unknown (undefined) until the course itself is read. */
export const lessonsBarLabel = (filled: number | undefined, lessons: number) =>
	filled === undefined
		? `${lessons} ${lessons === 1 ? 'lesson' : 'lessons'}`
		: `${filled} of ${lessons} lessons have items`;

/** The longest text the Worker takes for a title, goal, note or summary. */
export const MAX_TEXT = 2000;

const CREDIT_ROLES: Record<string, string> = { owner: 'the owner', teacher: 'a teacher', native: 'a native speaker' };

/** The credit a copy carries, as plain text (no link): the author's public name, else their role in words. */
export const copyCreditLine = (credit: { title: string; author: { name?: string | null; role: string } }) =>
	`Copied from “${credit.title}” by ${credit.author.name || (CREDIT_ROLES[credit.author.role] ?? credit.author.role)}`;

/** The calm line after a copy left items out. */
export const droppedNotice = (n: number): string | null =>
	!Number.isFinite(n) || n < 1
		? null
		: n === 1
			? "1 item was left out because it's no longer in the data."
			: `${n} items were left out because they're no longer in the data.`;

/** "Genki II · lesson 13": the book's title (its id while the books are not loaded) and the lesson number. */
export function textbookLabel(books: { id: string; title: string }[], book: string | null, lesson: number | null): string | null {
	if (!book) return null;
	const name = books.find((b) => b.id === book)?.title ?? book;
	return lesson === null ? name : `${name} · lesson ${lesson}`;
}

const ROLE_NAMES: Record<string, string> = { owner: 'Owner', teacher: 'Teacher', native: 'Native speaker' };

/** The line under a card's title: who wrote it and in what role, lessons, items and levels. */
export const courseMetaLine = (c: {
	author_name: string;
	author_role: string;
	lessons: number;
	items: number;
	levels: string[];
}) =>
	[
		c.author_name ? `By ${c.author_name} · ${ROLE_NAMES[c.author_role] ?? c.author_role}` : null,
		`${c.lessons} ${c.lessons === 1 ? 'lesson' : 'lessons'}`,
		`${c.items} ${c.items === 1 ? 'item' : 'items'}`,
		c.levels.length ? c.levels.join(', ') : null
	]
		.filter(Boolean)
		.join(' · ');

/** The deciders-only "Waiting for a teacher" list: others' courses in review, for those who may approve. */
export const waitingForTeacher = <T extends { status: CourseStatus; mine: boolean }>(
	courses: T[],
	decides: boolean
): T[] => (decides ? courses.filter((c) => c.status === 'in_review' && !c.mine) : []);

/** What the Copy option says in place of its picker: nothing while the list loads, the list's error if it
 * failed, and "nothing to copy" only once the list is known to hold no approved course. */
export function copyEmptyNote(loaded: boolean, failed: boolean, approvedCount: number): string | null {
	if (approvedCount > 0) return null;
	if (failed) return "The list of courses didn't load, so there is nothing to copy yet. Reload the page to try again.";
	return loaded ? 'No course is in the app yet, so there is nothing to copy.' : 'Loading…';
}

// --- The builder ------------------------------------------------------------------------------

/** Moves the entry at `from` to place `to`, shifting those between. Out of range or the same place changes nothing. */
export function moveTo<T>(items: T[], from: number, to: number): T[] {
	if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) return items;
	const next = items.slice();
	const [moved] = next.splice(from, 1);
	next.splice(to, 0, moved);
	return next;
}

/** A lesson as the builder holds it: `key` identifies it locally; `id` arrives from the server on the first save. */
export type LocalLesson = { key: string; id?: string };

/** After a save: gives each lesson the server's id, matching by the keys that were sent (edits made meanwhile —
 * a lesson moved, added or removed — are untouched). */
export function adoptIds<L extends LocalLesson>(local: L[], sentKeys: string[], returned: { id: string }[]): L[] {
	const ids = new Map(sentKeys.map((key, i) => [key, returned[i]?.id] as const));
	return local.map((lesson) => (lesson.id || !ids.get(lesson.key) ? lesson : { ...lesson, id: ids.get(lesson.key) }));
}

/** What a save would say, without lesson ids: equal signatures mean nothing needs saving. */
export const contentSignature = (
	title: string,
	summary: string,
	lessons: { title: string; goal: string; note: string; items: CourseItemRef[] }[]
) =>
	JSON.stringify([
		title,
		summary,
		lessons.map((l) => [l.title, l.goal, l.note, l.items.map((i) => [i.dataset, i.kind, i.item_id])])
	]);

export type SaveState =
	| { kind: 'idle' }
	| { kind: 'saving' }
	| { kind: 'saved' }
	| { kind: 'error'; message: string; /** false when no request failed: there is nothing to try again */ retryable?: boolean };

/**
 * Debounced saving: `change(value)` saves the latest value 800 ms after the last change, never two saves at once.
 * A failed save reports its message and keeps the value, so the next change (or `flush`) tries again.
 */
export function autosave<V, R = unknown>(options: {
	save: (value: V) => Promise<R>;
	onSaved?: (answer: R, saved: V) => void;
	onState?: (state: SaveState) => void;
	delay?: number;
}) {
	const { save, onSaved, onState, delay = 800 } = options;
	let timer: ReturnType<typeof setTimeout> | undefined;
	let latest: { value: V; version: number } | undefined;
	let version = 0;
	let flight: Promise<void> | undefined;
	let failed = false;

	const stop = () => {
		if (timer !== undefined) clearTimeout(timer);
		timer = undefined;
	};

	function run(): Promise<void> {
		if (flight) return flight;
		const sent = latest;
		if (!sent) return Promise.resolve();
		onState?.({ kind: 'saving' });
		failed = false;
		flight = (async () => {
			try {
				const answer = await save(sent.value);
				if (latest?.version === sent.version) latest = undefined;
				onSaved?.(answer, sent.value);
				onState?.({ kind: latest ? 'saving' : 'saved' });
			} catch (error) {
				failed = true;
				onState?.({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
			} finally {
				flight = undefined;
			}
			// A change made while this save ran waits its own debounce; after a failure it waits for the next change.
			if (latest && !timer && !failed) timer = setTimeout(fire, delay);
		})();
		return flight;
	}
	function fire() {
		timer = undefined;
		void run();
	}

	return {
		change(value: V) {
			latest = { value, version: ++version };
			stop();
			timer = setTimeout(fire, delay);
		},
		/** Saves a waiting change now and resolves when nothing is in flight. */
		async flush() {
			stop();
			await flight;
			if (latest) await run();
		},
		/** Drops a change that has not been sent. */
		cancel(force = false) {
			stop();
			if (force || !flight) latest = undefined;
		}
	};
}

/** What an item is, in words (the pill on a lesson item). */
export const KIND_LABELS: Record<CourseKind, string> = {
	verb: 'Verb',
	word: 'Word',
	grammar: 'Grammar',
	counter: 'Counter',
	example: 'Example'
};

/** A lesson as the builder edits it: the server's lesson plus a local `key`, and no `id` until first saved. */
export type EditorLesson = {
	key: string;
	id?: string;
	title: string;
	goal: string;
	note: string;
	textbook_lesson?: number | null;
	items: CourseItem[];
};

let keys = 0;
/** A key for a lesson that exists only in the browser so far. */
export const newKey = () => `local-${++keys}`;

export const toEditorLessons = (course: Pick<Course, 'lessons'>): EditorLesson[] =>
	course.lessons.map((l) => ({ ...l, key: l.id }));

/** The body of a save: the whole outline, items as references only. */
export const toSave = (id: string, title: string, summary: string, lessons: EditorLesson[]): CourseSave => ({
	id,
	title,
	summary,
	lessons: lessons.map((l) => ({
		...(l.id ? { id: l.id } : {}),
		title: l.title,
		goal: l.goal,
		note: l.note,
		textbook_lesson: l.textbook_lesson ?? null,
		items: l.items.map(({ dataset, kind, item_id }) => ({ dataset, kind, item_id }))
	}))
});

/** The own-words check is the panel's checkbox, so the list leaves it out. */
export const reviewChecks = (result: CourseChecksResult): CourseChecksResult => ({
	...result,
	checks: result.checks.filter((c) => c.id !== 'own_words')
});

/** A failing check that doesn't stop sending, only approval (an open proposal waits for a teacher's ruling). */
export const stillNeeded = (check: Pick<CourseCheck, 'ok' | 'blocks_send'>) => !check.ok && check.blocks_send === false;

/** Send for review is allowed when no failing check blocks sending and the own-words box is ticked. */
export const canSend = (result: CourseChecksResult, ownWords: boolean): boolean =>
	ownWords && reviewChecks(result).checks.every((c) => c.ok || stillNeeded(c));

export const OWN_WORDS_LABEL =
	'Nothing here is copied from a textbook: titles, goals and notes are my own words.';

const STILL_GOES_OUT = 'The approved version still goes out with the next data release.';

/** What editing an approved course means. Until it was exported (`exportedAt`) the approved version isn't in the
 * app yet, so nothing says it is. */
export const editApprovedConfirm = (exportedAt: string | null) =>
	exportedAt
		? "Your changes won't reach the app until a teacher or Martin approves them again. The approved version stays in the app meanwhile."
		: `Your changes won't go out until a teacher or Martin approves them again. ${STILL_GOES_OUT}`;

/** The line on a draft that has an approved version. */
export const sinceApprovalNote = (exportedAt: string | null) =>
	exportedAt ? "Changes since approval aren't in the app yet." : `Changes since approval aren't approved yet. ${STILL_GOES_OUT}`;

/** The outline row's second line. */
export const itemCountLabel = (n: number) => (n === 0 ? 'Empty' : `${n} ${n === 1 ? 'item' : 'items'}`);

/** The header's credit: "by Keiko, Teacher". */
export const byLine = (name: string, role: string) =>
	name ? `by ${name}, ${ROLE_NAMES[role] ?? role}` : '';

/** Runs `go` once what is on screen is saved, and says whether it did. It doesn't go when the save failed or the
 * lesson has no id yet: the Worker replaces the whole outline on a save, so a late save would drop whatever the
 * next page added. `flush` resolves true when the server holds everything on screen. */
export async function goAfterSave(options: {
	flush: () => Promise<boolean>;
	lessonId: () => string | undefined;
	go: (lessonId: string) => Promise<void> | void;
}): Promise<boolean> {
	const saved = await options.flush();
	const id = options.lessonId();
	if (!saved || !id) return false;
	await options.go(id);
	return true;
}

/** Why "Add from the data" can't go to the add page yet (a new lesson must be saved first, and a save needs titles). */
export function addBlocker(courseTitle: string, lesson: { title: string; id?: string }): string | null {
	if (lesson.id) return null;
	if (!lesson.title.trim()) return 'Give the lesson a title first.';
	if (!courseTitle.trim()) return 'Give the course a title first.';
	return null;
}

/** Which of an item's two move buttons should hold focus after a move: the one just pressed, unless the item has
 * reached that end of the list (the button is now disabled), then the other. */
export function afterMoveFocus(newIndex: number, length: number, direction: -1 | 1): 'up' | 'down' {
	if (direction === -1) return newIndex === 0 ? 'down' : 'up';
	return newIndex === length - 1 ? 'up' : 'down';
}

/** The index to focus once the entry at `removedIndex` is gone from a list that now has `newLength` entries. */
export const afterRemoveFocus = (removedIndex: number, newLength: number): number | null =>
	newLength === 0 ? null : Math.min(removedIndex, newLength - 1);

/**
 * The page's saving glue: what was last saved, the debounced queue, adopting the ids of new lessons, and what to do on
 * leaving. `read` returns what is on screen now; `apply` replaces the lessons (with their ids filled in).
 */
export function createBuilder(options: {
	save: (body: CourseSave) => Promise<{ lessons: { id: string }[] }>;
	read: () => { id: string; title: string; summary: string; lessons: EditorLesson[] };
	apply: (lessons: EditorLesson[]) => void;
	onState: (state: SaveState) => void;
}) {
	let confirmed = '';
	/** What the server will hold once everything queued has been saved. */
	let queued = '';
	const signature = () => {
		const { title, summary, lessons } = options.read();
		return contentSignature(title, summary, lessons);
	};
	const sendable = () => {
		const { title, lessons } = options.read();
		return title.trim() !== '' && lessons.every((l) => l.title.trim() !== '');
	};
	let blank = false;
	const BLANK = 'Give the course and every lesson a title and it will save.';

	// The body is built here, when it is sent, from what is on screen then: a new lesson's id adopted by an earlier
	// save is in it, and a title blanked since the edit was queued is noticed.
	const saver = autosave<undefined, void>({
		save: async () => {
			if (!sendable()) throw new Error(BLANK);
			const { id, title, summary, lessons } = options.read();
			const sent = signature();
			const answer = await options.save(toSave(id, title, summary, lessons));
			confirmed = sent;
			options.apply(adoptIds(options.read().lessons, lessons.map((l) => l.key), answer.lessons));
		},
		onState: (state) => {
			// A request that was in flight when a title was blanked must not report "Saved" over the blank-title error.
			if (state.kind === 'saved' && !sendable()) {
				blank = true;
				options.onState({ kind: 'error', message: BLANK, retryable: false });
			} else options.onState(state.kind === 'error' ? { ...state, retryable: state.message !== BLANK } : state);
		}
	});

	return {
		/** Drops everything waiting or queued (the page is going read-only or being replaced from the server). */
		cancel() {
			saver.cancel(true);
			queued = confirmed;
			blank = false;
		},
		/** The screen now matches the server (call after loading). */
		reset() {
			confirmed = queued = signature();
		},
		/** Called after every edit. */
		changed() {
			const now = signature();
			if (!sendable()) {
				blank = true;
				options.onState({ kind: 'error', message: BLANK, retryable: false });
				return;
			}
			if (blank) {
				blank = false;
				options.onState({ kind: now === confirmed ? 'saved' : 'idle' });
			}
			if (now === queued && now === confirmed) return;
			queued = now;
			saver.change(undefined);
		},
		/** Anything on screen the server doesn't have yet (waiting, saving, failed or not sendable). */
		unsaved: () => signature() !== confirmed,
		/** Saves what is waiting; true when the server now has everything on screen. */
		async flush() {
			await saver.flush();
			return signature() === confirmed;
		},
		/** The "Try again" control: the same as a flush. */
		retry() {
			return this.flush();
		}
	};
}

// --- Add from the data ------------------------------------------------------------------------

/** A lesson holds at most this many items (the Worker refuses more). */
export const MAX_LESSON_ITEMS = 80;

/** The kind chips above the search results. */
export const SEARCH_KIND_OPTIONS: { value: '' | CourseKind; label: string }[] = [
	{ value: '', label: 'All' },
	{ value: 'verb', label: 'Verbs' },
	{ value: 'word', label: 'Words' },
	{ value: 'grammar', label: 'Grammar' },
	{ value: 'counter', label: 'Counters' },
	{ value: 'example', label: 'Examples' }
];

const SUGGEST_DATASETS: Record<string, string> = { verb: 'verbs', word: 'words', grammar: 'grammar', counter: 'counters' };

/** "Missing a word? Suggest adding it": the suggest page for the chosen kind (words when none, or examples). */
export const suggestHref = (kind: string) => `/add?dataset=${SUGGEST_DATASETS[kind] ?? 'words'}`;

/** The page that proposes a new grammar point into a lesson, with the search text as its starting pattern. */
export function proposeHref(courseId: string, lessonId: string, pattern = ''): string {
	const query = new URLSearchParams({ id: courseId, lesson: lessonId });
	if (pattern.trim()) query.set('pattern', pattern.trim());
	return `/courses/propose?${query}`;
}

/** "Propose a new grammar point" is offered when Grammar is the chosen kind, or the search found nothing. */
export const showProposeOffer = (kind: string, results: unknown[] | null) =>
	kind === 'grammar' || (results !== null && results.length === 0);

// --- Proposals ----------------------------------------------------------------------------------

export type ProposalPillInfo = { text: string; /** drawn dashed: still waiting */ open: boolean };

const PROPOSAL_PILLS: Record<string, ProposalPillInfo> = {
	open: { text: 'Proposed · waiting for a teacher', open: true },
	accepted: { text: 'Accepted · in the data with a later release', open: false },
	declined: { text: 'Declined · remove it or propose again', open: false },
	withdrawn: { text: 'Withdrawn · remove it or propose again', open: false }
};

/** The pill on a lesson item that was proposed from the course. Once the point is in the loaded data it is a
 * normal item, whatever its proposal says, so it has none. */
export const proposalPill = (item: Pick<CourseItem, 'loaded' | 'proposal'>): ProposalPillInfo | null =>
	!item.loaded && item.proposal ? (PROPOSAL_PILLS[item.proposal.status] ?? null) : null;

/** "No longer in the data" says an item left the data; a proposal that isn't in yet hasn't. */
export const showsGone = (item: Pick<CourseItem, 'loaded' | 'proposal'>) => !item.loaded && !item.proposal;

export const PROPOSAL_OPEN_NOTE =
	"New grammar point. The course can't be approved until a teacher or Martin accepts it, or you remove it.";

/** The author withdraws an open proposal of a draft; the item goes with it. */
export const mayWithdrawProposal = (item: Pick<CourseItem, 'loaded' | 'proposal'>, canEdit: boolean) =>
	canEdit && !item.loaded && item.proposal?.status === 'open';

/**
 * "Withdraw the proposal" in the builder: withdraws it, takes the item out of the lesson and saves. If the save
 * then fails the item comes back, now marked withdrawn (the suggestion is), so its pill never claims it is still
 * waiting. A failed withdraw throws and changes nothing.
 */
export async function withdrawProposal(options: {
	item: CourseItem;
	withdraw: () => Promise<unknown>;
	items: () => CourseItem[];
	set: (items: CourseItem[]) => void;
	save: () => Promise<boolean>;
}): Promise<'removed' | 'kept'> {
	await options.withdraw();
	const withdrawn: CourseItem = options.item.proposal
		? { ...options.item, proposal: { ...options.item.proposal, status: 'withdrawn' } }
		: options.item;
	const before = options.items();
	const at = before.findIndex((i) => sameItem(i, options.item));
	if (at < 0) return 'removed';
	options.set(removeItem(before, at));
	if (await options.save()) return 'removed';
	const now = options.items();
	options.set([...now.slice(0, at), withdrawn, ...now.slice(at)]);
	return 'kept';
}

/** The save body for a course without one item in one lesson (the propose page's Withdraw). */
export function outlineWithout(course: Course, lessonId: string, item: CourseItemRef): CourseSave {
	const lessons = toEditorLessons(course).map((l) =>
		l.id === lessonId ? { ...l, items: l.items.filter((i) => !sameItem(i, item)) } : l
	);
	return toSave(course.id, course.title, course.summary, lessons);
}

/** Why someone can't propose into this course, or null: only the author of a draft changes a lesson. */
export function proposeBlocked(course: Pick<Course, 'mine' | 'status'>): string | null {
	if (!course.mine) return 'Only the author of a course can propose a grammar point from it.';
	if (course.status !== 'draft') return 'Only a draft can be changed. Take the course back to edit it first.';
	return null;
}

/** What the page says when it stayed because the save failed (or the lesson has no id yet). */
export const LEAVE_REFUSED = 'Not saved yet, so this page stayed open.';

/** The items of one lesson (none when the lesson isn't there). */
export const lessonItems = (course: Pick<Course, 'lessons'>, lessonId: string): CourseItem[] =>
	course.lessons.find((l) => l.id === lessonId)?.items ?? [];

/** The same items with this one's proposal marked withdrawn. */
export const markWithdrawn = (items: CourseItem[], ref: CourseItemRef): CourseItem[] =>
	items.map((i) => (sameItem(i, ref) && i.proposal ? { ...i, proposal: { ...i.proposal, status: 'withdrawn' } } : i));

/** The item of a lesson tied to this suggestion (the one the propose answer names), or undefined. Never a guess:
 * another open proposal in the lesson is not it. */
export const itemOfProposal = (course: Pick<Course, 'lessons'>, lessonId: string, proposal: number | undefined): CourseItem | undefined =>
	proposal === undefined ? undefined : lessonItems(course, lessonId).find((i) => i.proposal?.id === proposal);

/** What the lesson-removal confirm adds when the lesson holds open grammar proposals (they stay in the inbox). */
export function openProposalsNote(items: Pick<CourseItem, 'loaded' | 'proposal'>[]): string {
	const n = items.filter((i) => !i.loaded && i.proposal?.status === 'open').length;
	if (n === 0) return '';
	return n === 1 ? 'Its open grammar proposal stays in the inbox.' : `Its ${n} open grammar proposals stay in the inbox.`;
}

/** Runs `fn` unless a run is still pending: a double tap sends one request, not two. */
export function singleFlight<A extends unknown[]>(fn: (...args: A) => Promise<void>): (...args: A) => Promise<void> {
	let pending = false;
	return async (...args) => {
		if (pending) return;
		pending = true;
		try {
			await fn(...args);
		} finally {
			pending = false;
		}
	};
}

/** Where the lesson with this id sits, or null (no id, or it isn't in the course). */
export const lessonIndexById = (lessons: { id?: string }[], id: string | null): number | null => {
	const at = id ? lessons.findIndex((l) => l.id === id) : -1;
	return at < 0 ? null : at;
};

/** On the phone page Add is a toggle: takes the item out if it is there, otherwise adds it. */
export function toggleInLesson<T extends CourseItemRef>(items: T[], item: T): T[] {
	const at = items.findIndex((i) => sameItem(i, item));
	return at < 0 ? [...items, item] : removeItem(items, at);
}

/**
 * The search box's glue: waits 250 ms after typing, never asks for a blank query, and shows only the latest
 * query's answer (an older one arriving late is dropped). Results are null while there is no query.
 */
export function createSearch(options: {
	search: (q: string, kind?: CourseKind) => Promise<CourseItem[]>;
	onResults: (results: CourseItem[] | null) => void;
	onError: (message: string | null) => void;
	onBusy?: (busy: boolean) => void;
	delay?: number;
}) {
	let timer: ReturnType<typeof setTimeout> | undefined;
	let round = 0;
	return {
		/** Drops a waiting or running search (the page is going away). */
		cancel() {
			if (timer !== undefined) clearTimeout(timer);
			timer = undefined;
			round++;
		},
		input(query: string, kind: string) {
			if (timer !== undefined) clearTimeout(timer);
			timer = undefined;
			const mine = ++round;
			const q = query.trim();
			if (!q) {
				options.onBusy?.(false);
				options.onError(null);
				options.onResults(null);
				return;
			}
			options.onBusy?.(true);
			timer = setTimeout(async () => {
				timer = undefined;
				try {
					const found = await options.search(q, kind ? (kind as CourseKind) : undefined);
					if (mine !== round) return;
					options.onError(null);
					options.onResults(found);
				} catch (error) {
					if (mine !== round) return;
					options.onResults(null);
					options.onError(error instanceof Error ? error.message : String(error));
				}
				if (mine === round) options.onBusy?.(false);
			}, options.delay ?? 250);
		}
	};
}

// --- Review -----------------------------------------------------------------------------------

/** Where a course card leads: your own to the builder, others' in review or approved to the review page. */
export const courseHref = (c: { id: string; mine: boolean; status: CourseStatus }) =>
	!c.mine && (c.status === 'in_review' || c.status === 'approved')
		? `/courses/review?id=${c.id}`
		: `/courses/edit?id=${c.id}`;

/** Whether the viewer may approve this course: a teacher or the owner, never its author, and only while it is
 * in review. The Worker checks all of it again. */
export const mayApprove = (decides: boolean, c: { mine: boolean; status: CourseStatus }) =>
	decides && !c.mine && c.status === 'in_review';

export type StepState = 'done' | 'current' | 'todo';

/** The four steps a course goes through, and where this one is. A draft is still being written; an approved
 * course waits for the next data release, so "In the app" is current until an export has carried it. */
export function reviewSteps(c: { status: CourseStatus; exported_at: string | null }): { label: string; state: StepState }[] {
	const labels = ['Written', 'In review', 'A teacher approves', 'In the app'];
	const at = c.status === 'draft' ? 0 : c.status === 'in_review' ? 1 : c.exported_at ? 4 : 3;
	return labels.map((label, i) => ({ label, state: i < at ? 'done' : i === at ? 'current' : 'todo' }));
}

/** What the steps strip says under "A teacher approves" and "In the app". */
export const STEP_NOTES: Record<string, string> = {
	'A teacher approves': 'Not the author',
	'In the app': 'With the next data release'
};

/** The lessons a failing check names, by title ("Lesson 2" for one without a title). */
export function failingLessons(check: CourseCheck, lessons: { id: string; title: string }[]): string[] {
	return check.lessons.map((id, i) => {
		const lesson = lessons.find((l) => l.id === id);
		return lesson?.title.trim() || `Lesson ${lesson ? lessons.indexOf(lesson) + 1 : i + 1}`;
	});
}

/** The comments on one lesson (`lessonId`), or on the course itself (null): those also take in the comments on
 * lessons the course no longer has (`lessonIds` are the ones it has), so nothing said is lost. */
export const commentsFor = (comments: CourseComment[], lessonId: string | null, lessonIds: string[]) =>
	lessonId === null
		? comments.filter((c) => !c.lesson_id || !lessonIds.includes(c.lesson_id))
		: comments.filter((c) => c.lesson_id === lessonId);

/** The request for changes a draft's author still has to answer: the latest one, unless the course was sent
 * again after it. */
export function changesToAnswer(course: Pick<Course, 'status' | 'submitted_at' | 'comments'>): CourseComment | null {
	if (course.status !== 'draft') return null;
	const latest = course.comments.filter((c) => c.kind === 'changes').at(-1);
	return latest && latest.created_at >= (course.submitted_at ?? '') ? latest : null;
}

/** The line the review page shows for the author's confirmation, or null if there isn't one. */
export const ownWordsLine = (authorName: string, at: string | null) =>
	at ? `${authorName} confirmed nothing is copied from a textbook.` : null;

export const STALE_COURSE = 'This course changed while you were looking. Reload to see the latest.';

/** "By Hana, Teacher · N5, N4 · 3 lessons · sent 1 Dec": the review page's line under the title. */
export function reviewMetaLine(
	c: { author_name: string; author_role: string; lessons: unknown[]; approved: { levels?: unknown } | null; submitted_at: string | null },
	format: (date: Date) => string
): string {
	const levels = Array.isArray(c.approved?.levels) ? (c.approved.levels as string[]) : [];
	const role = ROLE_NAMES[c.author_role] ?? c.author_role;
	return [
		c.author_name ? `By ${c.author_name}, ${role}` : `By ${role}`,
		levels.length ? levels.join(', ') : null,
		`${c.lessons.length} ${c.lessons.length === 1 ? 'lesson' : 'lessons'}`,
		c.submitted_at ? `sent ${format(new Date(c.submitted_at))}` : null
	]
		.filter(Boolean)
		.join(' · ');
}

export const CHECKS_FAIL = "This course doesn't pass its checks yet.";
export const NOT_IN_REVIEW = "This course isn't in review any more. The author may be editing it.";

/** What a failed Approve or Ask for changes means: the checks failed (the answer carries them), the course
 * changed since it was read (any other 409), its author has it back as a draft only they can see (404), or
 * something else (its message). */
export function decisionProblem(error: { status?: number; message: string; body?: Record<string, unknown> }): {
	stale: boolean;
	failure: string | null;
	checks: CourseChecksResult | null;
} {
	const checks = error.body && Array.isArray(error.body.checks) ? (error.body as unknown as CourseChecksResult) : null;
	if (error.status === 409 && checks) return { stale: false, failure: CHECKS_FAIL, checks };
	if (error.status === 409) return { stale: true, failure: null, checks: null };
	if (error.status === 404) return { stale: false, failure: NOT_IN_REVIEW, checks: null };
	return { stale: false, failure: error.message, checks: null };
}
