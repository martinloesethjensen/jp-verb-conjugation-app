import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { CourseSave } from './api.ts';
import {
	addBlocker,
	afterMoveFocus,
	afterRemoveFocus,
	byLine,
	createBuilder,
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
		expect(states.at(-1)).toEqual({ kind: 'error', message: 'offline' });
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
