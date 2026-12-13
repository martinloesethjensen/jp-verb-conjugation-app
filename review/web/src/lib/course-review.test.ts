import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import CourseComments from './CourseComments.svelte';
import CourseDecision from './CourseDecision.svelte';
import CourseThread from './CourseThread.svelte';
import CoursesWaiting from './CoursesWaiting.svelte';
import Tip, { TIP_TEXT } from './Tip.svelte';
import type { CourseComment, CourseSummary } from './api.ts';
import { ApiError } from './api.ts';
import { CHECKS_FAIL, changesToAnswer, commentsFor, decisionProblem, courseHref, mayApprove, NOT_IN_REVIEW, reviewSteps, STALE_COURSE } from './courses.ts';

const props = (over: Record<string, unknown> = {}) => ({
	course: { mine: false, status: 'in_review' as const, author_name: 'Hana' },
	decides: true,
	checksOk: true,
	onapprove: () => {},
	onchanges: () => {},
	...over
});

test('Approve is offered only to a decider who is not the author', () => {
	const decider = render(CourseDecision, { props: props() }).body;
	expect(decider).toContain('Approve for the next release');
	expect(decider).toContain('Ask Hana for changes');
	expect(decider).toContain('Approved courses go out with the next signed data release.');

	const author = render(CourseDecision, { props: props({ course: { mine: true, status: 'in_review', author_name: 'Hana' } }) }).body;
	expect(author).not.toContain('Approve for the next release');
	expect(author).toContain('A teacher or Martin approves this one.');

	const native = render(CourseDecision, { props: props({ decides: false }) }).body;
	expect(native).not.toContain('Approve for the next release');
	expect(native).toContain('A teacher or Martin approves this one.');
	expect(native).not.toContain('Martin decides');

	expect(mayApprove(true, { mine: false, status: 'in_review' })).toBe(true);
	expect(mayApprove(true, { mine: true, status: 'in_review' })).toBe(false);
	expect(mayApprove(false, { mine: false, status: 'in_review' })).toBe(false);
	expect(mayApprove(true, { mine: false, status: 'approved' })).toBe(false);
});

test('after a decision the outcome shows and the buttons are gone', () => {
	const { body } = render(CourseDecision, { props: props({ outcome: 'Approved. It goes out with the next release.' }) });
	expect(body).toContain('Approved. It goes out');
	expect(body).not.toContain('Approve for the next release');
});

test('failing checks disable Approve and point to asking for changes', () => {
	const { body } = render(CourseDecision, { props: props({ checksOk: false }) });
	expect(body).toMatch(/<button[^>]*disabled[^>]*>Approve for the next release/);
	expect(body).toContain("can't be approved yet");
});

test('a stale answer says the course changed and offers Reload', () => {
	const { body } = render(CourseDecision, { props: props({ stale: true }) });
	expect(body).toContain(STALE_COURSE);
	expect(body).toContain('>Reload<');
});

test('the steps strip follows the status', () => {
	const states = (status: Parameters<typeof reviewSteps>[0]['status'], exported_at: string | null = null) =>
		reviewSteps({ status, exported_at }).map((s) => s.state);
	expect(states('draft')).toEqual(['current', 'todo', 'todo', 'todo']);
	expect(states('in_review')).toEqual(['done', 'current', 'todo', 'todo']);
	expect(states('approved')).toEqual(['done', 'done', 'done', 'current']);
	expect(states('approved', '2026-12-01T00:00:00.000Z')).toEqual(['done', 'done', 'done', 'done']);
	expect(reviewSteps({ status: 'draft', exported_at: null }).map((s) => s.label)).toEqual([
		'Written',
		'In review',
		'A teacher approves',
		'In the app'
	]);
});

test('course cards lead others to the review page and your own to the builder', () => {
	expect(courseHref({ id: 'abc123', mine: false, status: 'in_review' })).toBe('/courses/review?id=abc123');
	expect(courseHref({ id: 'abc123', mine: false, status: 'approved' })).toBe('/courses/review?id=abc123');
	expect(courseHref({ id: 'abc123', mine: true, status: 'in_review' })).toBe('/courses/edit?id=abc123');
	expect(courseHref({ id: 'abc123', mine: false, status: 'draft' })).toBe('/courses/edit?id=abc123');
});

const comment = (over: Partial<CourseComment> = {}): CourseComment => ({
	id: 1,
	lesson_id: null,
	kind: 'comment',
	author_name: 'Yumi',
	mine: false,
	body: 'Maybe add 皿 to this lesson.',
	created_at: '2026-12-01T09:00:00.000Z',
	...over
});

test('a thread shows only the comments of its lesson, with furigana', () => {
	const comments = [comment(), comment({ id: 2, lesson_id: 'aaa111', body: 'Nice order.' })];
	expect(commentsFor(comments, 'aaa111', ['aaa111']).map((c) => c.id)).toEqual([2]);
	expect(commentsFor(comments, null, ['aaa111']).map((c) => c.id)).toEqual([1]);
	const { body } = render(CourseThread, { props: { comments, lessonId: null, lessonIds: ['aaa111'], readings: { 皿: 'さら' }, onsend: async () => {} } });
	expect(body).toContain('Yumi');
	expect(body).toContain('<rt>さら</rt>');
	expect(body).not.toContain('Nice order.');
	expect(body).toContain('>Comment<');
});

test('a thread marks the comment that asked for changes and can hide its box', () => {
	const { body } = render(CourseThread, {
		props: { comments: [comment({ kind: 'changes' })], lessonIds: [], readings: {}, canComment: false, onsend: async () => {} }
	});
	expect(body).toContain('Asked for changes');
	expect(body).not.toContain('>Comment<');
});

const waiting = (over: Partial<CourseSummary> = {}): CourseSummary => ({
	id: 'abc123',
	title: 'Travel phrases',
	summary: '',
	author_name: 'Hana',
	mine: false,
	status: 'in_review',
	follows_book: null,
	lessons: 3,
	items: 9,
	filled_lessons: 3,
	author_role: 'teacher',
	credit_name: null,
	levels: [],
	approved: false,
	updated_at: '2026-12-01T09:00:00.000Z',
	...over
});

test('the inbox row counts the courses waiting and links each to its review page', () => {
	const { body } = render(CoursesWaiting, { props: { courses: [waiting(), waiting({ id: 'def456', title: 'Daily life' })] } });
	expect(body).toContain('Courses waiting for a teacher (2)');
	expect(body).toContain('href="/courses/review?id=abc123"');
	expect(body).toContain('Travel phrases');
	expect(render(CoursesWaiting, { props: { courses: [] } }).body).not.toContain('Courses waiting');
});

test('the courses tip has its own text', () => {
	expect(TIP_TEXT.courses).toMatch(/teacher/);
	expect(Tip).toBeDefined();
});

test('a failing-checks 409 shows the checks, not the stale text; other 409s are stale', () => {
	const checks = { ok: false, checks: [{ id: 'lesson_goals', ok: false, text: 'Every lesson says what learners can do after it', lessons: ['a'] }], info: [] };
	const failing = decisionProblem(new ApiError(409, "this course doesn't pass its checks yet", { error: 'x', ...checks }));
	expect(failing).toEqual({ stale: false, failure: CHECKS_FAIL, checks: { error: 'x', ...checks } });
	expect(decisionProblem(new ApiError(409, 'this course is not in review', { error: 'y' }))).toEqual({ stale: true, failure: null, checks: null });
	// A teacher can't see a draft, so a course its author took back answers 404.
	expect(decisionProblem(new ApiError(404, 'no such course'))).toEqual({ stale: false, failure: NOT_IN_REVIEW, checks: null });
	expect(decisionProblem(new ApiError(403, 'no'))).toMatchObject({ stale: false, failure: 'no' });
	const { body } = render(CourseDecision, { props: props({ failure: CHECKS_FAIL }) });
	expect(body).toContain(CHECKS_FAIL);
	expect(body).not.toContain('>Reload<');
});

test('comments on a removed lesson stay, under the course, and say so', () => {
	const comments = [comment(), comment({ id: 2, lesson_id: 'gone11', body: 'Too long.' }), comment({ id: 3, lesson_id: 'aaa111', body: 'Nice order.' })];
	expect(commentsFor(comments, null, ['aaa111']).map((c) => c.id)).toEqual([1, 2]);
	const { body } = render(CourseThread, { props: { comments, lessonIds: ['aaa111'], readings: {}, onsend: async () => {} } });
	expect(body).toContain('Too long.');
	expect(body.match(/On a lesson that was removed/g)).toHaveLength(1);
	expect(body).not.toContain('Nice order.');
});

const reviewed = (over: Record<string, unknown> = {}) => ({
	status: 'draft' as const,
	submitted_at: '2026-12-01T08:00:00.000Z' as string | null,
	comments: [
		comment({ id: 1, kind: 'changes', author_name: 'Keiko', body: 'Old request.', created_at: '2026-11-01T09:00:00.000Z' }),
		comment({ id: 2, kind: 'changes', author_name: 'Keiko', body: 'Add 皿 to lesson 2.' }),
		comment({ id: 3, lesson_id: 'bbb222', body: 'Nice order.' }),
		comment({ id: 4, body: 'Good idea.' })
	],
	...over
});

test('the request an author has to answer is the latest one since the course was last sent', () => {
	expect(changesToAnswer(reviewed())?.id).toBe(2);
	expect(changesToAnswer(reviewed({ submitted_at: null }))?.id).toBe(2);
	// Sent again since, or taken back by the author: nothing new was asked.
	expect(changesToAnswer(reviewed({ status: 'in_review' }))).toBeNull();
	expect(changesToAnswer(reviewed({ submitted_at: '2026-12-02T08:00:00.000Z' }))).toBeNull();
	expect(changesToAnswer(reviewed({ comments: [comment()] }))).toBeNull();
});

test('the builder shows what was asked first, then the comments with their lessons', () => {
	const lessons = [
		{ id: 'aaa111', title: 'At the table' },
		{ id: 'bbb222', title: 'At the station' }
	];
	const show = (course: ReturnType<typeof reviewed>) =>
		render(CourseComments, { props: { course, lessons, readings: { 皿: 'さら' }, onsend: async () => {} } }).body;
	const body = show(reviewed());
	expect(body).toContain('Keiko asked for changes');
	expect(body.match(/<rt>さら<\/rt>/g), 'shown once, not again in the thread').toHaveLength(1);
	expect(body.indexOf('asked for changes')).toBeLessThan(body.indexOf('Good idea.'));
	expect(body).toContain('Old request.');
	expect(body).toMatch(/<h3[^>]*><span[^>]*>2<\/span> /);
	expect(body).toContain('At the station');
	expect(body).not.toContain('At the table');
	expect(body).not.toContain('role="alert"');
	// A draft takes no comments; one in review does.
	expect(body).not.toContain('>Comment<');
	expect(show(reviewed({ status: 'in_review' }))).toContain('>Comment<');
	expect(show(reviewed({ comments: [] }))).not.toContain('Comments');
});
