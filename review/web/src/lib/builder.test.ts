import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { CourseSave } from './api.ts';
import {
	addBlocker,
	afterMoveFocus,
	afterRemoveFocus,
	byLine,
	canSend,
	editApprovedConfirm,
	reviewChecks,
	sinceApprovalNote,
	copyCreditLine,
	createBuilder,
	droppedNotice,
	MAX_TEXT,
	textbookLabel,
	type EditorLesson,
	type SaveState
} from './courses.ts';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const lesson = (key: string, over: Partial<EditorLesson> = {}): EditorLesson => ({
	key,
	id: key.startsWith('local') ? undefined : key,
	title: 'T',
	goal: '',
	note: '',
	items: [],
	...over
});

function setup(options: { save?: (body: CourseSave) => Promise<{ lessons: { id: string }[] }> } = {}) {
	const screen = { title: 'Course', summary: '', lessons: [lesson('aaa111')] };
	const states: SaveState[] = [];
	const save = vi.fn(
		options.save ?? (async (body: CourseSave) => ({ lessons: body.lessons.map((l, i) => ({ id: l.id ?? `new00${i}` })) }))
	);
	const builder = createBuilder({
		save,
		read: () => ({ id: 'c1', ...screen }),
		apply: (lessons) => (screen.lessons = lessons),
		onState: (s) => states.push(s)
	});
	builder.reset();
	return { screen, states, save, builder };
}

describe('the builder controller', () => {
	test('saves an edit after the debounce and adopts the new lesson ids', async () => {
		const { screen, save, builder } = setup();
		screen.lessons = [...screen.lessons, lesson('local-1')];
		builder.changed();
		await vi.advanceTimersByTimeAsync(800);
		expect(save).toHaveBeenCalledTimes(1);
		expect(screen.lessons.map((l) => l.id)).toEqual(['aaa111', 'new001']);
		expect(builder.unsaved()).toBe(false);
	});

	test('does not save when nothing differs from what was loaded', async () => {
		const { save, builder } = setup();
		builder.changed();
		await vi.advanceTimersByTimeAsync(2000);
		expect(save).not.toHaveBeenCalled();
	});

	test('typing B then back to A within the debounce saves A, not B', async () => {
		const { screen, save, builder } = setup();
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(300);
		screen.title = 'Course';
		builder.changed();
		await vi.advanceTimersByTimeAsync(1000);
		const sent = save.mock.calls.map((c) => c[0].title);
		expect(sent.at(-1)).toBe('Course');
	});

	test('reverting while a save is in flight saves the reverted value after it', async () => {
		let release!: () => void;
		const gate = new Promise<void>((r) => (release = r));
		const { screen, save, builder } = setup({
			save: async (body) => (body.title === 'B' ? (await gate, { lessons: [{ id: 'aaa111' }] }) : { lessons: [{ id: 'aaa111' }] })
		});
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(800);
		screen.title = 'Course';
		builder.changed();
		release();
		await vi.advanceTimersByTimeAsync(2000);
		expect(save.mock.calls.map((c) => c[0].title)).toEqual(['B', 'Course']);
		expect(builder.unsaved()).toBe(false);
	});

	test('flush saves a pending change before leaving and says it is clean', async () => {
		const { screen, save, builder } = setup();
		screen.title = 'B';
		builder.changed();
		expect(builder.unsaved()).toBe(true);
		expect(await builder.flush()).toBe(true);
		expect(save).toHaveBeenCalledTimes(1);
	});

	test('a failed save keeps the edit; flush then reports it unsaved, and retry saves it', async () => {
		const { screen, save, builder, states } = setup({
			save: vi.fn().mockRejectedValueOnce(new Error('offline')).mockResolvedValue({ lessons: [{ id: 'aaa111' }] })
		});
		screen.title = 'B';
		builder.changed();
		expect(await builder.flush()).toBe(false);
		expect(states.at(-1)).toMatchObject({ kind: 'error', message: 'offline' });
		expect(builder.unsaved()).toBe(true);
		expect(await builder.retry()).toBe(true);
		expect(save).toHaveBeenCalledTimes(2);
	});

	test('a blank title is not sent but counts as unsaved', async () => {
		const { screen, save, builder, states } = setup();
		screen.title = '  ';
		builder.changed();
		await vi.advanceTimersByTimeAsync(2000);
		expect(save).not.toHaveBeenCalled();
		expect(states.at(-1)?.kind).toBe('error');
		expect(builder.unsaved()).toBe(true);
		expect(await builder.flush()).toBe(false);
	});
});

describe('a title blanked while a save is in flight', () => {
	test('reports the blank-title error (not retryable), not saved, when the request returns', async () => {
		let release!: () => void;
		const gate = new Promise<void>((r) => (release = r));
		const { screen, builder, states } = setup({
			save: async () => (await gate, { lessons: [{ id: 'aaa111' }] })
		});
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(800);
		screen.title = '  ';
		builder.changed();
		release();
		await vi.advanceTimersByTimeAsync(2000);
		expect(states.at(-1)).toMatchObject({ kind: 'error', retryable: false });
		expect(states.at(-1)?.kind).not.toBe('saved');
		expect(builder.unsaved()).toBe(true);
	});
});

describe('cancel and the blank banner', () => {
	test('an edit queued just before cancel() never sends', async () => {
		const { screen, save, builder } = setup();
		screen.title = 'B';
		builder.changed();
		builder.cancel();
		await vi.advanceTimersByTimeAsync(3000);
		expect(save).not.toHaveBeenCalled();
	});

	test('cancel() also drops an edit made while a save is in flight', async () => {
		let release!: () => void;
		const gate = new Promise<void>((r) => (release = r));
		const { screen, save, builder } = setup({ save: async () => (await gate, { lessons: [{ id: 'aaa111' }] }) });
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(800);
		screen.title = 'C';
		builder.changed();
		builder.cancel();
		release();
		await vi.advanceTimersByTimeAsync(3000);
		expect(save).toHaveBeenCalledTimes(1);
	});

	test('restoring a blanked title to the saved value clears the blank banner', async () => {
		const { screen, builder, states } = setup();
		screen.title = ' ';
		builder.changed();
		expect(states.at(-1)?.kind).toBe('error');
		screen.title = 'Course';
		builder.changed();
		expect(states.at(-1)?.kind).not.toBe('error');
	});
});

describe('sending for review', () => {
	const checks = (over: Record<string, boolean> = {}) => ({
		ok: false,
		checks: [
			{ id: 'has_lessons', ok: over.has_lessons ?? true, text: 'a', lessons: [], blocks_send: true },
			{ id: 'own_words', ok: false, text: 'b', lessons: [], blocks_send: true }
		],
		info: []
	});
	test('the own-words check is the checkbox, so it is not listed and does not block', () => {
		expect(reviewChecks(checks()).checks.map((c) => c.id)).toEqual(['has_lessons']);
		expect(canSend(checks(), true)).toBe(true);
	});
	test('a failing check blocks, and so does an unticked box', () => {
		expect(canSend(checks({ has_lessons: false }), true)).toBe(false);
		expect(canSend(checks(), false)).toBe(false);
	});
	test('the approved-edit confirm says the app keeps the approved version', () => {
		const exported = '2026-12-01T00:00:00.000Z';
		expect(editApprovedConfirm(exported)).toContain('a teacher or Martin approves them again');
		expect(editApprovedConfirm(exported)).toContain('stays in the app meanwhile');
		expect(sinceApprovalNote(exported)).toBe("Changes since approval aren't in the app yet.");
	});
	test('a course that never went out says its approved version still goes with the next release', () => {
		expect(editApprovedConfirm(null)).toContain('a teacher or Martin approves them again');
		for (const line of [editApprovedConfirm(null), sinceApprovalNote(null)]) {
			expect(line).toContain('The approved version still goes out with the next data release.');
			expect(line).not.toContain('in the app');
		}
	});
});

describe('addBlocker', () => {
	test('a lesson without an id and a blank title cannot be added to yet', () => {
		expect(addBlocker('Course', { title: ' ', id: undefined })).toBe('Give the lesson a title first.');
		expect(addBlocker(' ', { title: 'x', id: undefined })).toBe('Give the course a title first.');
		expect(addBlocker('Course', { title: 'x', id: undefined })).toBeNull();
		expect(addBlocker('Course', { title: 'x', id: 'abc123' })).toBeNull();
	});
});

describe('focus after a change', () => {
	test('after moving, focus the same direction button unless that end is reached', () => {
		expect(afterMoveFocus(2, 5, -1)).toBe('up');
		expect(afterMoveFocus(0, 5, -1)).toBe('down');
		expect(afterMoveFocus(1, 5, 1)).toBe('down');
		expect(afterMoveFocus(4, 5, 1)).toBe('up');
	});
	test('after removing, focus the item now in that place, else the one before, else nothing', () => {
		expect(afterRemoveFocus(1, 3)).toBe(1);
		expect(afterRemoveFocus(2, 2)).toBe(1);
		expect(afterRemoveFocus(0, 0)).toBeNull();
	});
});

test('the byline gives the name and the role', () => {
	expect(byLine('Keiko', 'teacher')).toBe('by Keiko, Teacher');
	expect(byLine('Aiko', 'native')).toBe('by Aiko, Native speaker');
	expect(byLine('', 'native')).toBe('');
});

describe('the body is built when it is sent', () => {
	// A fake Worker: keeps the lesson ids it knows, mints ids for lessons without one, refuses an unknown id.
	function worker() {
		let known = ['aaa111'];
		let minted = 0;
		const bodies: (string | undefined)[][] = [];
		const save = async (body: CourseSave) => {
			bodies.push(body.lessons.map((l) => l.id));
			await new Promise((r) => setTimeout(r, 300));
			for (const l of body.lessons) if (l.id && !known.includes(l.id)) throw new Error(`unknown lesson id ${l.id}`);
			known = body.lessons.map((l) => l.id ?? `new00${++minted}`);
			return { lessons: known.map((id) => ({ id })) };
		};
		return { save, bodies };
	}

	test('an edit during the first save of a new lesson still carries that lesson\'s id', async () => {
		const w = worker();
		const { screen, builder, states } = setup({ save: w.save });
		screen.lessons = [...screen.lessons, lesson('local-1')];
		builder.changed();
		await vi.advanceTimersByTimeAsync(900); // save 1 is in flight
		screen.lessons = screen.lessons.map((l) => (l.key === 'local-1' ? { ...l, title: 'Lesson two' } : l));
		builder.changed();
		await vi.advanceTimersByTimeAsync(3000);
		expect(w.bodies).toEqual([
			['aaa111', undefined],
			['aaa111', 'new001']
		]);
		expect(states.at(-1)).toEqual({ kind: 'saved' });
		expect(builder.unsaved()).toBe(false);
	});

	test('flush after an edit made during a save sends the adopted id too', async () => {
		const w = worker();
		const { screen, builder } = setup({ save: w.save });
		screen.lessons = [...screen.lessons, lesson('local-1')];
		builder.changed();
		await vi.advanceTimersByTimeAsync(900);
		screen.lessons = screen.lessons.map((l) => (l.key === 'local-1' ? { ...l, goal: 'g' } : l));
		builder.changed();
		const done = builder.flush();
		await vi.advanceTimersByTimeAsync(3000);
		expect(await done).toBe(true);
		expect(w.bodies.at(-1)).toEqual(['aaa111', 'new001']);
	});

	test('a title blanked after an earlier edit was queued is not saved over, and is not retryable', async () => {
		const { screen, save, builder, states } = setup();
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(300);
		screen.title = '';
		builder.changed();
		await vi.advanceTimersByTimeAsync(2000);
		expect(save).not.toHaveBeenCalled();
		expect(states.at(-1)).toMatchObject({ kind: 'error', retryable: false });
		expect(builder.unsaved()).toBe(true);
	});

	test('a failed request is retryable', async () => {
		const { screen, builder, states } = setup({ save: vi.fn().mockRejectedValue(new Error('offline')) });
		screen.title = 'B';
		builder.changed();
		await vi.advanceTimersByTimeAsync(800);
		expect(states.at(-1)).toMatchObject({ kind: 'error', message: 'offline', retryable: true });
	});
});

test('a copy credits the public name, else the role in words', () => {
	expect(copyCreditLine({ title: 'Daily life', author: { name: 'Keiko S.', role: 'teacher' } })).toBe(
		'Copied from “Daily life” by Keiko S.'
	);
	expect(copyCreditLine({ title: 'Daily life', author: { role: 'owner' } })).toBe('Copied from “Daily life” by the owner');
	expect(copyCreditLine({ title: 'Daily life', author: { name: '', role: 'native' } })).toBe(
		'Copied from “Daily life” by a native speaker'
	);
});

test('the dropped-items notice is calm and says how many', () => {
	expect(droppedNotice(0)).toBeNull();
	expect(droppedNotice(NaN)).toBeNull();
	expect(droppedNotice(1)).toBe("1 item was left out because it's no longer in the data.");
	expect(droppedNotice(2)).toBe("2 items were left out because they're no longer in the data.");
});

test('a textbook lesson reads "Book · lesson n"', () => {
	const books = [{ id: 'genki-2', title: 'Genki II', edition: '3rd', lessons: 23 }];
	expect(textbookLabel(books, 'genki-2', 13)).toBe('Genki II · lesson 13');
	expect(textbookLabel([], 'genki-2', 13)).toBe('genki-2 · lesson 13');
	expect(textbookLabel(books, 'genki-2', null)).toBe('Genki II');
	expect(textbookLabel(books, null, 13)).toBeNull();
});

test('every text limit is the Worker limit', () => {
	expect(MAX_TEXT).toBe(2000);
});
