import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import CourseCard from './CourseCard.svelte';
import type { CourseSummary } from './api.ts';
import { copyCreditLine, copyEmptyNote, courseMetaLine, lessonsBarLabel, waitingForTeacher } from './courses.ts';
import { decidesAll } from './roles.ts';

const course = (over: Partial<CourseSummary> = {}): CourseSummary => ({
	id: 'abc123',
	title: 'Ordering food',
	summary: 'Words for the table.',
	author_name: 'Keiko',
	mine: false,
	status: 'draft',
	follows_book: null,
	lessons: 10,
	items: 24,
	filled_lessons: 0,
	author_role: 'teacher',
	credit_name: null,
	levels: [],
	approved: false,
	updated_at: '2026-11-20T09:00:00.000Z',
	...over
});

test('each status has its own label and pill style', () => {
	const draft = render(CourseCard, { props: { course: course() } }).body;
	expect(draft).toContain('>Draft<');
	expect(draft).toMatch(/class="tag draft /);
	const review = render(CourseCard, { props: { course: course({ status: 'in_review' }) } }).body;
	expect(review).toContain('>In review<');
	expect(review).toMatch(/class="tag review /);
	const live = render(CourseCard, { props: { course: course({ status: 'approved', approved: true }) } }).body;
	// Nothing has shipped until an export carries it (7E): approved is not "In the app", and not green.
	expect(live).toContain('>Approved<');
	expect(live).not.toContain('In the app');
	expect(live).not.toMatch(/class="tag live /);
});

test('the lessons bar says how many lessons have items, one segment per lesson', () => {
	const { body } = render(CourseCard, { props: { course: course({ filled_lessons: 6 }) } });
	expect(body).toContain('aria-label="6 of 10 lessons have items"');
	expect(body.match(/class="seg on /g)).toHaveLength(6);
	expect(body.match(/class="seg svelte/g)).toHaveLength(4);
});

test('the bar label counts filled lessons', () => {
	const live = render(CourseCard, { props: { course: course({ status: 'approved', lessons: 3, filled_lessons: 3 }) } }).body;
	expect(live).toContain('aria-label="3 of 3 lessons have items"');
	expect(render(CourseCard, { props: { course: course() } }).body).toContain('aria-label="0 of 10 lessons have items"');
	expect(lessonsBarLabel(undefined, 1)).toBe('1 lesson');
});

test('the card links to the editor and shows the meta line', () => {
	const { body } = render(CourseCard, { props: { course: course() } });
	expect(body).toContain('href="/courses/edit?id=abc123"');
	expect(courseMetaLine(course())).toBe('By Keiko · Teacher · 10 lessons · 24 items');
	expect(courseMetaLine(course({ author_name: '', lessons: 1, items: 1 }))).toBe('1 lesson · 1 item');
});

test('a copy credits the original as text', () => {
	expect(copyCreditLine({ title: 'Daily life', author: { name: 'Keiko', role: 'teacher' } })).toBe(
		'Copied from “Daily life” by Keiko'
	);
	expect(copyCreditLine({ title: 'Daily life', author: { name: null, role: 'teacher' } })).toBe(
		'Copied from “Daily life” by a teacher'
	);
});

test('no inline style anywhere on the courses page or card (CSP)', () => {
	for (const file of ['./CourseCard.svelte', '../routes/courses/+page.svelte']) {
		const source = readFileSync(new URL(file, import.meta.url), 'utf8');
		expect(source, file).not.toMatch(/\sstyle[=:{]/);
	}
});

test('the card shows the author role and levels, and furigana on kanji in the title', () => {
	const c = course({ author_role: 'teacher', levels: ['N5', 'N4'], title: '食べる', filled_lessons: 2 });
	const { body } = render(CourseCard, { props: { course: c, readings: { 食: 'た' } } });
	expect(body).toContain('By Keiko · Teacher · 10 lessons · 24 items · N5, N4');
	expect(body).toContain('<ruby lang="ja">食<rt>た</rt></ruby>');
});

test('the deciders-only section is for teachers and the owner, others courses in review only', () => {
	const list = [
		course({ id: 'a', status: 'in_review' }),
		course({ id: 'b', status: 'in_review', mine: true }),
		course({ id: 'c' })
	];
	expect(waitingForTeacher(list, true).map((x) => x.id)).toEqual(['a']);
	expect(waitingForTeacher(list, false)).toEqual([]);
	expect(decidesAll('reviewer')).toBe(false);
	expect(decidesAll('teacher')).toBe(true);
	expect(decidesAll('admin')).toBe(true);
});

test('the copy option waits for the list and reports a failed one', () => {
	expect(copyEmptyNote(false, false, 0)).toBe('Loading…');
	expect(copyEmptyNote(false, true, 0)).toMatch(/didn't load/);
	expect(copyEmptyNote(true, false, 0)).toMatch(/No course is in the app yet/);
	expect(copyEmptyNote(true, false, 2)).toBeNull();
});

test('the page uses the well colour for Start, never green, and reads author_role', () => {
	const source = readFileSync(new URL('../routes/courses/+page.svelte', import.meta.url), 'utf8');
	const start = source.slice(source.indexOf('.start {'), source.indexOf('.reassure'));
	expect(start).toContain('var(--well)');
	expect(start).not.toContain('green');
	expect(source).toContain('sourceCourse.author_role');
	expect(source).toContain('getBooks');
	expect(source).not.toContain('getCourse(');
});
