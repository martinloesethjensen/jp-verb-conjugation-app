import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import CourseCard from './CourseCard.svelte';
import type { CourseSummary } from './api.ts';
import { copyCreditLine, courseMetaLine, lessonsBarLabel } from './courses.ts';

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
	expect(live).toContain('>In the app<');
	expect(live).toMatch(/class="tag live /);
});

test('the lessons bar says how many lessons have items, one segment per lesson', () => {
	const { body } = render(CourseCard, { props: { course: course(), filled: 6 } });
	expect(body).toContain('aria-label="6 of 10 lessons have items"');
	expect(body.match(/class="seg on /g)).toHaveLength(6);
	expect(body.match(/class="seg svelte/g)).toHaveLength(4);
});

test('an approved course has every lesson filled; an unread draft only counts lessons', () => {
	const live = render(CourseCard, { props: { course: course({ status: 'approved', lessons: 3 }) } }).body;
	expect(live).toContain('aria-label="3 of 3 lessons have items"');
	expect(render(CourseCard, { props: { course: course() } }).body).toContain('aria-label="10 lessons"');
	expect(lessonsBarLabel(undefined, 1)).toBe('1 lesson');
});

test('the card links to the editor and shows the meta line', () => {
	const { body } = render(CourseCard, { props: { course: course() } });
	expect(body).toContain('href="/courses/edit?id=abc123"');
	expect(courseMetaLine(course())).toBe('By Keiko · 10 lessons · 24 items');
	expect(courseMetaLine(course({ author_name: '', lessons: 1, items: 1 }))).toBe('1 lesson · 1 item');
});

test('a copy credits the original as text', () => {
	expect(copyCreditLine({ title: 'Daily life', author: { name: 'Keiko', role: 'teacher' } })).toBe(
		'Copied from “Daily life” by Keiko'
	);
	expect(copyCreditLine({ title: 'Daily life', author: { name: null, role: 'teacher' } })).toBe(
		'Copied from “Daily life” by teacher'
	);
});

test('no inline style anywhere on the courses page or card (CSP)', () => {
	for (const file of ['./CourseCard.svelte', '../routes/courses/+page.svelte']) {
		const source = readFileSync(new URL(file, import.meta.url), 'utf8');
		expect(source, file).not.toMatch(/\sstyle[=:{]/);
	}
});
