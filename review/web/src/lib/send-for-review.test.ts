import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import SendForReview from './SendForReview.svelte';
import type { CourseChecks } from './api.ts';

const result = (ok: boolean): CourseChecks => ({
	ok: false,
	checks: [
		{ id: 'lesson_goals', ok, text: 'Every lesson says what learners can do after it', lessons: ok ? [] : ['aaa111'], blocks_send: true },
		{ id: 'own_words', ok: false, text: 'The author ticked that nothing is copied from a textbook', lessons: [], blocks_send: true }
	],
	info: []
});
const lessons = [{ id: 'aaa111', title: 'At the table' }];
const send = (ok: boolean, ownWords: boolean) =>
	render(SendForReview, { props: { result: result(ok), lessons, ownWords, busy: false, error: null, onsend: () => {}, oncancel: () => {} } }).body;

test('lists the checks without the own-words one, and the checkbox with its wording', () => {
	const body = send(true, false);
	expect(body).toContain('Every lesson says what learners can do after it');
	expect(body).not.toContain('The author ticked');
	expect(body).toContain('Nothing here is copied from a textbook: titles, goals and notes are my own words.');
	expect(body).toContain('A teacher or Martin approves it');
});

test('Send is disabled while the box is unticked and while a check fails', () => {
	expect(send(true, false)).toMatch(/<button[^>]*disabled[^>]*>Send for review/);
	expect(send(false, true)).toMatch(/<button[^>]*disabled[^>]*>Send for review/);
	expect(send(true, true)).not.toMatch(/<button[^>]*disabled[^>]*>Send for review/);
});

test('neither button can be pressed while the request runs', () => {
	const { body } = render(SendForReview, {
		props: { result: result(true), lessons, ownWords: true, busy: true, error: null, onsend: () => {}, oncancel: () => {} }
	});
	expect(body).toMatch(/<button[^>]*disabled[^>]*>Cancel/);
	expect(send(true, true)).not.toMatch(/<button[^>]*disabled[^>]*>Cancel/);
});
