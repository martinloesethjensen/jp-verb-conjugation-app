import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { adoptIds, autosave, contentSignature, moveTo, type SaveState } from './courses.ts';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const deferred = <T>() => {
	let resolve!: (v: T) => void;
	let reject!: (e: unknown) => void;
	const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
	return { promise, resolve, reject };
};

describe('autosave', () => {
	test('waits 800 ms after the last change and saves only the latest value', async () => {
		const save = vi.fn(async (v: string) => v);
		const saver = autosave({ save });
		saver.change('a');
		await vi.advanceTimersByTimeAsync(700);
		saver.change('b');
		await vi.advanceTimersByTimeAsync(700);
		expect(save).not.toHaveBeenCalled();
		await vi.advanceTimersByTimeAsync(100);
		expect(save).toHaveBeenCalledTimes(1);
		expect(save).toHaveBeenCalledWith('b');
	});

	test('reports saving, then saved', async () => {
		const states: SaveState[] = [];
		const saver = autosave({ save: async (v: string) => v, onState: (s) => states.push(s) });
		saver.change('a');
		await vi.advanceTimersByTimeAsync(800);
		expect(states.map((s) => s.kind)).toEqual(['saving', 'saved']);
	});

	test('keeps one save in flight and saves the newer value after it', async () => {
		const first = deferred<string>();
		const save = vi.fn().mockReturnValueOnce(first.promise).mockResolvedValue('ok');
		const saver = autosave({ save });
		saver.change('a');
		await vi.advanceTimersByTimeAsync(800);
		saver.change('b');
		await vi.advanceTimersByTimeAsync(2000);
		expect(save).toHaveBeenCalledTimes(1);
		first.resolve('ok');
		await vi.advanceTimersByTimeAsync(0);
		await vi.advanceTimersByTimeAsync(800);
		expect(save).toHaveBeenCalledTimes(2);
		expect(save).toHaveBeenLastCalledWith('b');
	});

	test('a failed save shows the error and keeps the edit for the next try', async () => {
		const states: SaveState[] = [];
		const save = vi.fn().mockRejectedValueOnce(new Error('No such item')).mockResolvedValue('ok');
		const saver = autosave({ save, onState: (s) => states.push(s) });
		saver.change('a');
		await vi.advanceTimersByTimeAsync(800);
		expect(states.at(-1)).toEqual({ kind: 'error', message: 'No such item' });
		await saver.flush();
		expect(save).toHaveBeenCalledTimes(2);
		expect(save).toHaveBeenLastCalledWith('a');
		expect(states.at(-1)?.kind).toBe('saved');
	});

	test('passes the saved value and the answer to onSaved', async () => {
		const onSaved = vi.fn();
		const saver = autosave({ save: async (v: string) => v.toUpperCase(), onSaved });
		saver.change('a');
		await vi.advanceTimersByTimeAsync(800);
		expect(onSaved).toHaveBeenCalledWith('A', 'a');
	});

	test('flush saves a waiting change now; cancel drops it', async () => {
		const save = vi.fn(async (v: string) => v);
		const saver = autosave({ save });
		saver.change('a');
		await saver.flush();
		expect(save).toHaveBeenCalledTimes(1);
		saver.change('b');
		saver.cancel();
		await vi.advanceTimersByTimeAsync(2000);
		expect(save).toHaveBeenCalledTimes(1);
	});
});

describe('moveTo', () => {
	test('moves an entry to another place, shifting the rest', () => {
		expect(moveTo(['a', 'b', 'c', 'd'], 0, 2)).toEqual(['b', 'c', 'a', 'd']);
		expect(moveTo(['a', 'b', 'c', 'd'], 3, 1)).toEqual(['a', 'd', 'b', 'c']);
	});
	test('out of range or the same place changes nothing', () => {
		const list = ['a', 'b'];
		expect(moveTo(list, 1, 1)).toBe(list);
		expect(moveTo(list, 0, 5)).toBe(list);
		expect(moveTo(list, -1, 0)).toBe(list);
	});
});

describe('adoptIds', () => {
	test('gives new lessons the ids the server returned, by position of what was sent', () => {
		const local: { key: string; id?: string }[] = [{ key: 'k1', id: 'old001' }, { key: 'k2' }, { key: 'k3' }];
		const out = adoptIds(local, ['k1', 'k2', 'k3'], [{ id: 'old001' }, { id: 'new002' }, { id: 'new003' }]);
		expect(out.map((l) => l.id)).toEqual(['old001', 'new002', 'new003']);
	});
	test('lessons added after the save was sent stay without an id', () => {
		const local: { key: string; id?: string }[] = [{ key: 'k1' }, { key: 'k9' }];
		const out = adoptIds(local, ['k1'], [{ id: 'new001' }]);
		expect(out.map((l) => l.id)).toEqual(['new001', undefined]);
	});
	test('keeps a lesson that was moved while the save ran', () => {
		const local: { key: string; id?: string }[] = [{ key: 'k2' }, { key: 'k1' }];
		const out = adoptIds(local, ['k1', 'k2'], [{ id: 'aaa111' }, { id: 'bbb222' }]);
		expect(out.map((l) => [l.key, l.id])).toEqual([['k2', 'bbb222'], ['k1', 'aaa111']]);
	});
});

describe('contentSignature', () => {
	test('ignores lesson ids so adopting ids is not a change', () => {
		const lesson = { title: 'T', goal: 'G', note: '', items: [{ dataset: 'verbs', kind: 'entry', item_id: 'a' }] };
		const one = contentSignature('C', '', [{ ...lesson }]);
		const two = contentSignature('C', '', [{ ...lesson, id: 'abc123' } as typeof lesson]);
		expect(one).toBe(two);
		expect(contentSignature('C', '', [{ ...lesson, goal: 'H' }])).not.toBe(one);
	});
});
