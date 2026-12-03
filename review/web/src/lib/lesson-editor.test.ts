import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import LessonEditor from './LessonEditor.svelte';
import LessonOutline from './LessonOutline.svelte';
import type { CourseItem } from './api.ts';
import { KIND_LABELS, type EditorLesson } from './courses.ts';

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

const lesson = (over: Partial<EditorLesson> = {}): EditorLesson => ({
	key: 'k1',
	id: 'les001',
	title: 'At the table',
	goal: 'Order a meal',
	note: '',
	items: [item('食べる'), item('飲む', { course_kind: 'word', dataset: 'words' })],
	...over
});

const props = (over: Record<string, unknown> = {}) => ({
	lesson: lesson(),
	index: 0,
	total: 3,
	readings: { 食: 'た', 飲: 'の' } as Record<string, string>,
	readonly: false,
	addHref: '/courses/add?id=abc123&lesson=les001',
	textbook: null,
	onchange: () => {},
	onremove: () => {},
	onmove: () => {},
	onadd: () => {},
	onback: () => {},
	...over
});

const html = (over: Record<string, unknown> = {}) => render(LessonEditor, { props: props(over) }).body;

test('shows the lesson number, its fields and the items with furigana', () => {
	const body = html();
	expect(body).toContain('Lesson 1 of 3');
	expect(body).toContain('value="At the table"');
	expect(body).toContain('What learners can do after it');
	expect(body).toContain('In this lesson');
	expect(body).toContain('2 items, in teaching order');
	expect(body).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
	expect(body).toContain('Note for learners (optional)');
});

test('each item has a kind pill', () => {
	const body = html();
	expect(body).toContain(KIND_LABELS.verb);
	expect(body).toContain(KIND_LABELS.word);
});

test('an item that is no longer loaded says so', () => {
	const body = html({ lesson: lesson({ items: [item('消えた', { loaded: false })] }) });
	expect(body).toContain('No longer in the data');
});

test('reorder and remove buttons are labelled per item', () => {
	const body = html();
	expect(body).toContain('aria-label="Move 食べる up"');
	expect(body).toContain('aria-label="Move 食べる down"');
	expect(body).toContain('aria-label="Remove 食べる"');
	// the first can't go up, the last can't go down
	expect(body).toMatch(/aria-label="Move 食べる up"[^>]*disabled/);
	expect(body).toMatch(/aria-label="Move 飲む down"[^>]*disabled/);
});

test('the controls are at least 44 px', () => {
	const source = readFileSync(new URL('./LessonEditor.svelte', import.meta.url), 'utf8');
	const rule = source.match(/\.tool\s*\{([^}]*)\}/)?.[1] ?? '';
	expect(rule).toMatch(/min-height:\s*44px/);
	expect(rule).toMatch(/min-width:\s*44px/);
});

test('the Add control goes to the add page for this lesson', () => {
	expect(html()).toContain('href="/courses/add?id=abc123&amp;lesson=les001"');
});

test('the read-only view has no inputs, buttons that change things, or Add', () => {
	const body = html({ readonly: true });
	expect(body).not.toMatch(/<input|<textarea/);
	expect(body).not.toContain('Remove ');
	expect(body).not.toContain('Move 食べる');
	expect(body).not.toContain('/courses/add');
	expect(body).toContain('At the table');
	expect(body).toContain('Order a meal');
});

test('an empty lesson invites adding', () => {
	expect(html({ lesson: lesson({ items: [] }) })).toContain('Nothing in this lesson yet');
});

test('the outline numbers lessons, shows counts and marks the current one', () => {
	const lessons = [lesson(), lesson({ key: 'k2', id: 'les002', title: 'Greetings', items: [] })];
	const body = render(LessonOutline, {
		props: { lessons, current: 0, readonly: false, onselect: () => {}, onadd: () => {} }
	}).body;
	expect(body).toContain('At the table');
	expect(body).toContain('2 items');
	expect(body).toContain('Empty');
	expect(body).toContain('aria-current="true"');
	expect(body).toContain('Add a lesson');
	const ro = render(LessonOutline, {
		props: { lessons, current: 0, readonly: true, onselect: () => {}, onadd: () => {} }
	}).body;
	expect(ro).not.toContain('Add a lesson');
});

test('no inline style, no green outside Saved (CSP and colour rules)', () => {
	for (const file of ['./LessonEditor.svelte', './LessonOutline.svelte', '../routes/courses/edit/+page.svelte']) {
		const source = readFileSync(new URL(file, import.meta.url), 'utf8');
		expect(source, file).not.toMatch(/\sstyle[=:{]/);
	}
	for (const file of ['./LessonEditor.svelte', './LessonOutline.svelte']) {
		expect(readFileSync(new URL(file, import.meta.url), 'utf8'), file).not.toContain('--green');
	}
});

test('the read-only view puts furigana on kanji in the title, goal and note', () => {
	const body = html({
		readonly: true,
		lesson: lesson({ title: '食べる', goal: '飲む', note: '食べる', items: [] })
	});
	expect(body).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
	expect(body).toContain('<ruby lang="ja">飲<rt>の</rt></ruby>');
	expect(body.match(/<ruby lang="ja">食/g)?.length).toBe(2);
});

test('the page keys the editor by lesson so a pending confirmation does not carry over', () => {
	const source = readFileSync(new URL('../routes/courses/edit/+page.svelte', import.meta.url), 'utf8');
	expect(source).toMatch(/\{#key lesson\.key\}/);
});

const outline = (over: Record<string, unknown> = {}) =>
	render(LessonOutline, {
		props: {
			lessons: [lesson({ title: '食べる' })],
			current: 0,
			readonly: false,
			readings: { 食: 'た' },
			onselect: () => {},
			onadd: () => {},
			...over
		}
	}).body;

test('outline titles, editable or read-only, carry furigana', () => {
	expect(outline()).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
	expect(outline({ readonly: true })).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
});

test('the outline row and the lesson header show the textbook lesson', () => {
	const lessons = [lesson({ textbook_lesson: 13 })];
	expect(outline({ lessons, textbook: 'Genki II' })).toContain('Genki II · lesson 13');
	expect(html({ lesson: lesson({ textbook_lesson: 13 }), textbook: 'Genki II' })).toContain('Genki II · lesson 13');
	expect(outline({ lessons: [lesson()], textbook: 'Genki II' })).not.toContain('Genki II');
});

test('an item no longer loaded still gets furigana on its title', () => {
	const body = html({ lesson: lesson({ items: [item('食べる', { loaded: false })] }) });
	expect(body).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
	expect(body).toContain('No longer in the data');
});

test('dragging sets drag data (Firefox needs it) and limits are the Worker limit', () => {
	const source = readFileSync(new URL('./LessonEditor.svelte', import.meta.url), 'utf8');
	expect(source).toContain("dataTransfer?.setData('text/plain'");
	expect(source).not.toMatch(/maxlength="(200|500)"/);
	expect(readFileSync(new URL('../routes/courses/edit/+page.svelte', import.meta.url), 'utf8')).not.toMatch(/maxlength="200"/);
});

test('item text gets the full row; pill and buttons sit on their own line', () => {
	const source = readFileSync(new URL('./LessonEditor.svelte', import.meta.url), 'utf8');
	expect(source).toMatch(/\.row2\s*\{/);
	expect(html()).toContain('class="row2');
});

test('the phone add page uses its own bar class, not the card progress bar', () => {
	const add = readFileSync(new URL('../routes/courses/add/+page.svelte', import.meta.url), 'utf8');
	expect(add).not.toMatch(/\.bar\b|class="bar"|main:has\(\.bar\)/);
	expect(add).toContain('addbar');
});

test('the add page keeps "Saving…" out of the live count and shows Try again only for a failed request', () => {
	const add = readFileSync(new URL('../routes/courses/add/+page.svelte', import.meta.url), 'utf8');
	expect(add).toMatch(/role="status"[^>]*>\s*\{lesson\.items\.length\}[^<]*<\/p>/);
	expect(add).toContain('retryable !== false');
	expect(readFileSync(new URL('../routes/courses/edit/+page.svelte', import.meta.url), 'utf8')).toContain('retryable !== false');
});
