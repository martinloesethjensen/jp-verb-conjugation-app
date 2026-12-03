import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { render } from 'svelte/server';
import AddResults from './AddResults.svelte';
import type { CourseItem } from './api.ts';
import { createSearch, lessonIndexById, MAX_LESSON_ITEMS, suggestHref, toggleInLesson } from './courses.ts';

const item = (item_id: string, over: Partial<CourseItem> = {}): CourseItem => ({
	dataset: 'verbs',
	kind: 'entry',
	item_id,
	course_kind: 'verb',
	title: item_id,
	subtitle: 'to eat',
	jlpt: 'N5',
	loaded: true,
	proposal: null,
	...over
});

const html = (over: Record<string, unknown> = {}) =>
	render(AddResults, {
		props: {
			results: [item('食べる'), item('飲む')],
			inLesson: [item('食べる')],
			readings: { 食: 'た', 飲: 'の' },
			toggle: false,
			full: false,
			query: '食',
			kind: '',
			onadd: () => {},
			onremove: () => {},
			...over
		}
	}).body;

test('an item already in the lesson shows Added, disabled, on the panel', () => {
	const body = html();
	expect(body).toContain('aria-label="Add 飲む"');
	expect(body).toMatch(/<button[^>]*aria-disabled="true"[^>]*>Added<\/button>/);
	expect(body).not.toMatch(/<button[^>]*\sdisabled[\s>=]/);
	expect(body).not.toContain('aria-label="Add 食べる"');
});

test('results show furigana, English, kind and level', () => {
	const body = html();
	expect(body).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
	expect(body).toContain('to eat');
	expect(body).toContain('Verb');
	expect(body).toContain('N5');
});

test('on the phone page the added item is a pressed toggle with a steady name', () => {
	const body = html({ toggle: true });
	expect(body).toContain('aria-label="Add 食べる"');
	expect(body).not.toContain('Remove 食べる');
	expect(body).toMatch(/aria-pressed="true"[^>]*>Added/);
	expect(body).toContain('aria-label="Add 飲む"');
	expect(body).toMatch(/aria-pressed="false"/);
});

test('a full lesson disables Add and says why', () => {
	const body = html({ full: true });
	expect(body).toMatch(/<button[^>]*disabled[^>]*aria-label="Add 飲む"|aria-label="Add 飲む"[^>]*disabled/);
	expect(body).toContain(`${MAX_LESSON_ITEMS} items`);
});

test('empty states', () => {
	expect(html({ results: null, query: '' })).toContain('Search by English, kana, kanji or romaji.');
	const none = html({ results: [], query: 'zzz', kind: 'grammar' });
	expect(none).toContain('Nothing in the app matches “zzz”');
	expect(none).toContain('href="/add?dataset=grammar"');
	expect(none.match(/Suggest adding it/g)).toHaveLength(1);
});

test('the suggest link follows the kind chip, words by default', () => {
	expect(suggestHref('')).toBe('/add?dataset=words');
	expect(suggestHref('example')).toBe('/add?dataset=words');
	expect(suggestHref('verb')).toBe('/add?dataset=verbs');
	expect(suggestHref('counter')).toBe('/add?dataset=counters');
	expect(suggestHref('grammar')).toBe('/add?dataset=grammar');
	const body = html({ kind: 'verb' });
	expect(body).toContain('Missing a word?');
	expect(body).toContain('<a href="/add?dataset=verbs">Suggest adding it</a>');
});

test('the lesson to return to is found by id, or none', () => {
	const ls = [{ id: 'a' }, { id: 'b' }, {}];
	expect(lessonIndexById(ls, 'b')).toBe(1);
	expect(lessonIndexById(ls, 'zzz')).toBeNull();
	expect(lessonIndexById(ls, null)).toBeNull();
});

test('the add page and edit page pass the lesson back and forth', () => {
	const add = readFileSync('src/routes/courses/add/+page.svelte', 'utf8');
	expect(add).toContain('&lesson=${lessonId}');
	const edit = readFileSync('src/routes/courses/edit/+page.svelte', 'utf8');
	expect(edit).toContain("searchParams.get('lesson')");
});

test('toggleInLesson adds, then removes', () => {
	const a = item('食べる');
	const on = toggleInLesson([], a);
	expect(on).toEqual([a]);
	expect(toggleInLesson(on, a)).toEqual([]);
});

test('touch targets: 44 px results buttons, 48 px phone bar', () => {
	const results = readFileSync('src/lib/AddResults.svelte', 'utf8');
	expect(results).toMatch(/min-height: 44px/);
	const page = readFileSync('src/routes/courses/add/+page.svelte', 'utf8');
	expect(page).toMatch(/min-height: 48px/);
	expect(page).not.toMatch(/\sstyle=/);
});

test('the edit page mounts the panel in its slot', () => {
	const page = readFileSync('src/routes/courses/edit/+page.svelte', 'utf8');
	expect(page).toContain('<AddFromData');
});

// --- the search controller ---
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

function setup(search = vi.fn(async (q: string) => [item(q)])) {
	const results: (CourseItem[] | null)[] = [];
	const errors: (string | null)[] = [];
	const s = createSearch({ search, onResults: (r) => results.push(r), onError: (e) => errors.push(e) });
	return { search, results, errors, s };
}

test('a blank query makes no request and clears the results', async () => {
	const { search, results, s } = setup();
	s.input('  ', '');
	await vi.advanceTimersByTimeAsync(1000);
	expect(search).not.toHaveBeenCalled();
	expect(results.at(-1)).toBeNull();
});

test('typing is debounced and the chip kind is passed', async () => {
	const { search, s } = setup();
	s.input('t', 'verb');
	s.input('ta', 'verb');
	await vi.advanceTimersByTimeAsync(249);
	expect(search).not.toHaveBeenCalled();
	await vi.advanceTimersByTimeAsync(2);
	expect(search).toHaveBeenCalledTimes(1);
	expect(search).toHaveBeenCalledWith('ta', 'verb');
});

test('no kind chip sends no kind', async () => {
	const { search, s } = setup();
	s.input('ta', '');
	await vi.advanceTimersByTimeAsync(300);
	expect(search).toHaveBeenCalledWith('ta', undefined);
});

test('an older response that arrives late is ignored', async () => {
	let slow!: (v: CourseItem[]) => void;
	const search = vi.fn((q: string) => (q === 'a' ? new Promise<CourseItem[]>((r) => (slow = r)) : Promise.resolve([item(q)])));
	const { results, s } = setup(search);
	s.input('a', '');
	await vi.advanceTimersByTimeAsync(300);
	s.input('b', '');
	await vi.advanceTimersByTimeAsync(300);
	slow([item('a')]);
	await vi.advanceTimersByTimeAsync(0);
	expect(results.at(-1)?.[0].item_id).toBe('b');
	expect(results.some((r) => r?.[0]?.item_id === 'a')).toBe(false);
});

test('an error is reported, and cleared by the next good search', async () => {
	const search = vi.fn().mockRejectedValueOnce(new Error('boom')).mockResolvedValue([]);
	const { errors, results, s } = setup(search);
	s.input('a', '');
	await vi.advanceTimersByTimeAsync(300);
	expect(errors.at(-1)).toBe('boom');
	expect(results.at(-1)).toBeNull();
	s.input('ab', '');
	await vi.advanceTimersByTimeAsync(300);
	expect(errors.at(-1)).toBeNull();
});
