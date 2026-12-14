import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import CourseChecks from './CourseChecks.svelte';
import type { CourseChecks as Result } from './api.ts';
import { failingLessons } from './courses.ts';

const lessons = [
	{ id: 'aaa111', title: 'At the table' },
	{ id: 'bbb222', title: '' }
];

const result = (over: Partial<Result> = {}): Result => ({
	ok: false,
	checks: [
		{ id: 'has_lessons', ok: true, text: 'The course has at least one lesson', lessons: [], blocks_send: true },
		{ id: 'lesson_goals', ok: false, text: 'Every lesson says what learners can do after it', lessons: ['aaa111'], blocks_send: true },
		{ id: 'lesson_items', ok: false, text: 'Every lesson has at least one item', lessons: ['aaa111', 'bbb222'], blocks_send: true },
		{ id: 'own_words', ok: false, text: 'The author ticked that nothing is copied from a textbook', lessons: [], blocks_send: true }
	],
	info: [],
	...over
});

test('each check is listed with its wording and a pass or fail mark', () => {
	const { body } = render(CourseChecks, { props: { result: result(), lessons } });
	for (const text of [
		'The course has at least one lesson',
		'Every lesson says what learners can do after it',
		'Every lesson has at least one item',
		'The author ticked that nothing is copied from a textbook'
	]) {
		expect(body).toContain(text);
	}
	expect(body.match(/>✓</g)).toHaveLength(1);
	expect(body.match(/>✕</g)).toHaveLength(3);
	expect(body).toContain('Not yet: ');
	expect(body).toContain('Passed: ');
});

test('a failing check names its lessons, by title or by number', () => {
	const { body } = render(CourseChecks, { props: { result: result(), lessons } });
	expect(body).toContain('In At the table');
	expect(body).toContain('In At the table, Lesson 2');
	expect(failingLessons(result().checks[2], lessons)).toEqual(['At the table', 'Lesson 2']);
});

test('the info line for unreviewed counters shows without a mark of failing', () => {
	const line = 'Counter readings above 10 are unreviewed; the app labels them.';
	const { body } = render(CourseChecks, { props: { result: { ok: true, checks: [], info: [line] }, lessons: [] } });
	expect(body).toContain(line);
	expect(body).toMatch(/class="[^"]*info/);
	expect(body).not.toContain('✕');
});

test('the own-words confirmation line shows when given', () => {
	const line = 'Keiko confirmed nothing is copied from a textbook.';
	expect(render(CourseChecks, { props: { result: result(), confirmation: line } }).body).toContain(line);
	expect(render(CourseChecks, { props: { result: result() } }).body).not.toContain('confirmed');
});
