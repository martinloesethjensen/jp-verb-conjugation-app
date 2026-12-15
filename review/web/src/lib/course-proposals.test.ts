import { readFileSync } from 'node:fs';
import { describe, expect, test, vi } from 'vitest';
import { render } from 'svelte/server';
import AddResults from './AddResults.svelte';
import CourseChecks from './CourseChecks.svelte';
import LessonEditor from './LessonEditor.svelte';
import ProposalSent from './ProposalSent.svelte';
import ProposeLesson from './ProposeLesson.svelte';
import SendForReview from './SendForReview.svelte';
import SuggestionCard from './SuggestionCard.svelte';
import type { Course, CourseChecks as Checks, CourseItem, Field, ProposalCourse } from './api.ts';
import { addition } from './fixtures.ts';
import {
	canSend,
	goAfterSave,
	lessonItems,
	markWithdrawn,
	LEAVE_REFUSED,
	itemOfProposal,
	openProposalsNote,
	singleFlight,
	mayWithdrawProposal,
	outlineWithout,
	proposalPill,
	proposeBlocked,
	proposeHref,
	showProposeOffer,
	showsGone,
	stillNeeded,
	withdrawProposal,
	type EditorLesson
} from './courses.ts';

const item = (item_id: string, over: Partial<CourseItem> = {}): CourseItem => ({
	dataset: 'grammar',
	kind: 'entry',
	item_id,
	course_kind: 'grammar',
	title: item_id,
	subtitle: '',
	jlpt: null,
	loaded: false,
	proposal: { id: 7, status: 'open' },
	...over
});

describe('the proposal pill', () => {
	test('one wording per state, dashed only while open', () => {
		expect(proposalPill(item('a'))).toEqual({ text: 'Proposed · waiting for a teacher', open: true });
		expect(proposalPill(item('a', { proposal: { id: 7, status: 'accepted' } }))).toEqual({
			text: 'Accepted · in the data with a later release',
			open: false
		});
		expect(proposalPill(item('a', { proposal: { id: 7, status: 'declined' } }))).toEqual({ text: 'Declined · remove it or propose again', open: false });
		expect(proposalPill(item('a', { proposal: { id: 7, status: 'withdrawn' } }))).toEqual({ text: 'Withdrawn · remove it or propose again', open: false });
	});
	test('a loaded item, or one without a proposal, has none', () => {
		expect(proposalPill(item('a', { loaded: true }))).toBeNull();
		expect(proposalPill(item('a', { proposal: null }))).toBeNull();
	});
	test('"No longer in the data" is for items without a proposal only', () => {
		expect(showsGone(item('a'))).toBe(false);
		expect(showsGone(item('a', { proposal: null }))).toBe(true);
		expect(showsGone(item('a', { proposal: null, loaded: true }))).toBe(false);
	});
	test('withdrawing is for an open, unloaded proposal in a draft of mine', () => {
		expect(mayWithdrawProposal(item('a'), true)).toBe(true);
		expect(mayWithdrawProposal(item('a'), false)).toBe(false);
		expect(mayWithdrawProposal(item('a', { proposal: { id: 7, status: 'declined' } }), true)).toBe(false);
		expect(mayWithdrawProposal(item('a', { loaded: true }), true)).toBe(false);
		expect(mayWithdrawProposal(item('a', { proposal: null }), true)).toBe(false);
	});
});

describe('the lesson items', () => {
	const lesson = (items: CourseItem[]): EditorLesson => ({ key: 'k', id: 'les001', title: 'L', goal: 'g', note: '', items });
	const props = (items: CourseItem[], over: Record<string, unknown> = {}) => ({
		lesson: lesson(items),
		index: 0,
		total: 1,
		readings: {},
		readonly: false,
		addHref: '/courses/add?id=c&lesson=les001',
		onchange: () => {},
		onremove: () => {},
		onmove: () => {},
		onadd: () => {},
		onback: () => {},
		onwithdraw: () => {},
		...over
	});
	const html = (items: CourseItem[], over: Record<string, unknown> = {}) => render(LessonEditor, { props: props(items, over) }).body;

	test('an open proposal: dashed pill, the note, Withdraw, and no "No longer in the data"', () => {
		const body = html([item('temiru')]);
		expect(body).toContain('Proposed · waiting for a teacher');
		expect(body).toMatch(/class="[^"]*\bopen\b[^"]*"[^>]*>Proposed/);
		expect(body).toContain("New grammar point. The course can't be approved until a teacher or Martin accepts it, or you remove it.");
		expect(body).toContain('Withdraw the proposal');
		expect(body).not.toContain('No longer in the data');
	});
	test('declined, withdrawn and accepted say what to do; no note, no Withdraw', () => {
		const body = html([
			item('a', { proposal: { id: 1, status: 'declined' } }),
			item('b', { proposal: { id: 2, status: 'withdrawn' } }),
			item('c', { proposal: { id: 3, status: 'accepted' } })
		]);
		expect(body).toContain('Declined · remove it or propose again');
		expect(body).toContain('Withdrawn · remove it or propose again');
		expect(body).toContain('Accepted · in the data with a later release');
		expect(body).not.toContain('New grammar point.');
		expect(body).not.toContain('Withdraw the proposal');
		expect(body).not.toContain('No longer in the data');
	});
	test('a loaded item shows no pill whatever its proposal says', () => {
		const body = html([item('a', { loaded: true, subtitle: 'now live', proposal: { id: 1, status: 'declined' } })]);
		expect(body).not.toContain('Declined');
		expect(body).not.toContain('Withdraw the proposal');
	});
	test('read-only shows the pill but no Withdraw', () => {
		const body = html([item('a')], { readonly: true });
		expect(body).toContain('Proposed · waiting for a teacher');
		expect(body).not.toContain('Withdraw the proposal');
	});
	test('an unloaded item with no proposal still says it left the data', () => {
		expect(html([item('a', { proposal: null })])).toContain('No longer in the data');
	});
});

describe('withdrawing from the lesson', () => {
	function setup(over: { withdraw?: () => Promise<unknown>; save?: () => Promise<boolean> } = {}) {
		let items = [item('x', { proposal: { id: 1, status: 'accepted' } }), item('a'), item('y', { proposal: null })];
		const shown: CourseItem[][] = [];
		const run = () =>
			withdrawProposal({
				item: items[1],
				withdraw: over.withdraw ?? (async () => ({})),
				items: () => items,
				set: (next) => ((items = next), shown.push(next)),
				save: over.save ?? (async () => true)
			});
		return { run, items: () => items, shown };
	}
	test('withdraws, removes the item and saves', async () => {
		const withdraw = vi.fn(async () => ({}));
		const save = vi.fn(async () => true);
		const s = setup({ withdraw, save });
		expect(await s.run()).toBe('removed');
		expect(withdraw).toHaveBeenCalledOnce();
		expect(s.items().map((i) => i.item_id)).toEqual(['x', 'y']);
		expect(save).toHaveBeenCalledOnce();
	});
	test('if the save fails the item stays, and its pill says Withdrawn, not Proposed', async () => {
		const s = setup({ save: async () => false });
		expect(await s.run()).toBe('kept');
		expect(s.items().map((i) => i.item_id)).toEqual(['x', 'a', 'y']);
		expect(s.items()[1].proposal).toEqual({ id: 7, status: 'withdrawn' });
		expect(proposalPill(s.items()[1])?.text).toBe('Withdrawn · remove it or propose again');
	});
	test('if the withdraw itself fails nothing changes and the error comes through', async () => {
		const s = setup({ withdraw: async () => Promise.reject(new Error('already decided')) });
		await expect(s.run()).rejects.toThrow('already decided');
		expect(s.shown).toEqual([]);
		expect(s.items()[1].proposal?.status).toBe('open');
	});
});

describe('removing a lesson and double taps', () => {
	test('the confirm mentions open proposals only when there are any', () => {
		const declined = item('d', { proposal: { id: 2, status: 'declined' } });
		expect(openProposalsNote([item('a', { proposal: null, loaded: true }), declined])).toBe('');
		expect(openProposalsNote([item('a'), declined])).toBe('Its open grammar proposal stays in the inbox.');
		expect(openProposalsNote([item('a'), item('b', { proposal: { id: 3, status: 'open' } })])).toBe('Its 2 open grammar proposals stay in the inbox.');
		// The note shows in the lesson's remove confirm: it is wired in the editor.
		expect(readFileSync('src/lib/LessonEditor.svelte', 'utf8')).toContain('openProposalsNote(lesson.items)');
	});
	test('a second tap while the first is pending does nothing', async () => {
		let release = () => {};
		const run = vi.fn(() => new Promise<void>((resolve) => (release = resolve)));
		const once = singleFlight(run);
		const first = once();
		await once();
		expect(run).toHaveBeenCalledOnce();
		release();
		await first;
		const again = once();
		release();
		await again;
		expect(run).toHaveBeenCalledTimes(2);
		expect(readFileSync('src/routes/courses/edit/+page.svelte', 'utf8')).toContain('singleFlight(async (item');
	});
});

describe('the way in', () => {
	test('the link carries the course, the lesson and the search text', () => {
		expect(proposeHref('abc123', 'les001', '  te miru ')).toBe('/courses/propose?id=abc123&lesson=les001&pattern=te+miru');
		expect(proposeHref('abc123', 'les001')).toBe('/courses/propose?id=abc123&lesson=les001');
		expect(proposeHref('abc123', '', '')).toBe('/courses/propose?id=abc123&lesson=');
		expect(proposeHref('a', 'b', 'てみる')).toContain('pattern=%E3%81%A6');
	});
	test('offered for Grammar, or when the search found nothing', () => {
		expect(showProposeOffer('grammar', null)).toBe(true);
		expect(showProposeOffer('', [])).toBe(true);
		expect(showProposeOffer('verb', [])).toBe(true);
		expect(showProposeOffer('verb', [item('a')])).toBe(false);
		expect(showProposeOffer('', null)).toBe(false);
	});
	const results = (over: Record<string, unknown> = {}) =>
		render(AddResults, {
			props: {
				results: [item('a', { loaded: true, proposal: null })],
				inLesson: [],
				readings: {},
				toggle: false,
				full: false,
				query: 'te miru',
				kind: 'grammar',
				onadd: () => {},
				onremove: () => {},
				proposeHref: '/courses/propose?id=c&lesson=l&pattern=te+miru',
				onpropose: () => {},
				...over
			}
		}).body;
	test('Propose a new grammar point sits beside Suggest adding it', () => {
		const body = results();
		expect(body).toContain('Suggest adding it');
		expect(body).toMatch(/<a class="propose[^"]*" href="\/courses\/propose\?id=c&amp;lesson=l&amp;pattern=te\+miru">Propose a new grammar point<\/a>/);
	});
	test('not for another kind with results; yes when nothing matched; never without a target', () => {
		expect(results({ kind: 'verb' })).not.toContain('Propose a new grammar point');
		expect(results({ kind: 'verb', results: [] })).toContain('Propose a new grammar point');
		expect(results({ proposeHref: undefined })).not.toContain('Propose a new grammar point');
	});
	test('before anything is searched, Grammar alone offers it', () => {
		expect(results({ results: null, query: '' })).toContain('Propose a new grammar point');
		expect(results({ results: null, query: '', kind: '' })).not.toContain('Propose a new grammar point');
	});

	test('leaving waits for the pending save, and goes only when it worked and the lesson has an id', async () => {
		const order: string[] = [];
		let lessonId: string | undefined = undefined;
		const go = vi.fn(async (id: string) => void order.push(`go ${id}`));
		const flush = vi.fn(async () => {
			order.push('flush');
			lessonId = 'les001';
			return true;
		});
		expect(await goAfterSave({ flush, lessonId: () => lessonId, go })).toBe(true);
		expect(order).toEqual(['flush', 'go les001']);
		// The save failed: stay.
		go.mockClear();
		expect(await goAfterSave({ flush: async () => false, lessonId: () => 'les001', go })).toBe(false);
		// A lesson that still has no id (never saved): stay.
		expect(await goAfterSave({ flush: async () => true, lessonId: () => undefined, go })).toBe(false);
		expect(go).not.toHaveBeenCalled();
	});
	test('a refused leave says so next to the link', () => {
		expect(LEAVE_REFUSED).toBe('Not saved yet, so this page stayed open.');
		const body = results({ blocked: LEAVE_REFUSED });
		expect(body).toContain('Not saved yet, so this page stayed open.');
		expect(results()).not.toContain('Not saved yet');
		expect(readFileSync('src/routes/courses/edit/+page.svelte', 'utf8')).toContain('LEAVE_REFUSED');
		expect(readFileSync('src/routes/courses/add/+page.svelte', 'utf8')).toContain('LEAVE_REFUSED');
	});
	test('the builder and the phone page both go through it, for Propose as for Add', () => {
		const edit = readFileSync('src/routes/courses/edit/+page.svelte', 'utf8');
		expect(edit).toContain('goAfterSave');
		expect(edit).toContain('onpropose');
		expect(edit).toContain('proposeHref');
		const add = readFileSync('src/routes/courses/add/+page.svelte', 'utf8');
		expect(add).toContain('goAfterSave');
		expect(add).toContain('onpropose');
		expect(readFileSync('src/lib/AddFromData.svelte', 'utf8')).toContain('onpropose');
	});
});

describe('the checks', () => {
	const result = (over: Partial<Checks['checks'][number]> = {}): Checks => ({
		ok: false,
		checks: [
			{ id: 'lesson_goals', ok: true, text: 'Every lesson says what learners can do after it', lessons: [], blocks_send: true },
			{
				id: 'proposals_accepted',
				ok: false,
				text: 'No grammar proposal is still waiting for a teacher or the owner',
				lessons: ['aaa111'],
				blocks_send: false,
				...over
			},
			{ id: 'own_words', ok: false, text: 'The author ticked that nothing is copied from a textbook', lessons: [], blocks_send: true }
		],
		info: []
	});
	const lessons = [{ id: 'aaa111', title: 'Trying things' }];

	test('only a failing check that blocks sending stops Send', () => {
		expect(canSend(result(), true)).toBe(true);
		expect(canSend(result(), false)).toBe(false);
		expect(canSend(result({ blocks_send: true }), true)).toBe(false);
		expect(canSend(result({ id: 'proposals_kept', blocks_send: true }), true)).toBe(false);
	});
	test('a failing check that does not block is "still needed before approval"', () => {
		expect(stillNeeded({ ok: false, blocks_send: false })).toBe(true);
		expect(stillNeeded({ ok: false, blocks_send: true })).toBe(false);
		expect(stillNeeded({ ok: true, blocks_send: false })).toBe(false);
		const body = render(CourseChecks, { props: { result: result(), lessons } }).body;
		expect(body).toContain('Still needed before approval');
		expect(body).toMatch(/<li class="[^"]*\blater\b/);
		expect(body.match(/<li class="[^"]*\blater\b[^"]*"/)?.[0]).not.toContain('failing');
	});
	test('a blocking failure is still plain "Not yet"', () => {
		const body = render(CourseChecks, { props: { result: result({ blocks_send: true }), lessons } }).body;
		expect(body).toContain('Not yet: ');
		expect(body).not.toContain('Still needed before approval');
	});
	test('the send panel enables Send with a waiting proposal and refuses with a blocking failure', () => {
		const panel = (r: Checks, ownWords: boolean) =>
			render(SendForReview, { props: { result: r, lessons, ownWords, busy: false, error: null, onsend: () => {}, oncancel: () => {} } }).body;
		expect(panel(result(), true)).not.toMatch(/<button[^>]*disabled[^>]*>Send for review/);
		expect(panel(result(), true)).toContain('Still needed before approval');
		expect(panel(result({ blocks_send: true }), true)).toMatch(/<button[^>]*disabled[^>]*>Send for review/);
	});
	test('the failing-but-not-blocking text is ink, never red', () => {
		const css = readFileSync('src/lib/CourseChecks.svelte', 'utf8');
		const rule = css.match(/\.later[^{]*\{[^}]*\}/g)?.join('\n') ?? '';
		expect(rule).not.toMatch(/var\(--red\)/);
	});
});

describe('the inbox card', () => {
	const props = (course: ProposalCourse | null) => ({ suggestion: addition, current: null, names: [], course });
	const card = (course: ProposalCourse | null) => render(SuggestionCard, { props: props(course) }).body;
	test('names the course and lesson', () => {
		const body = card({ id: 'c1', title: 'Eating out', lesson: 2, visible: false });
		expect(body).toMatch(/For the course “[\s\S]*Eating out[\s\S]*”, lesson 2/);
		expect(card(null)).not.toContain('For the course');
	});
	test('no link when the viewer may not open it', () => {
		expect(card({ id: 'c00001', title: 'Secret', lesson: 1, visible: false })).not.toContain('/courses/');
	});
	test("someone else's course in review or approved goes to the review page; my own to the builder; a draft to the read-only view", () => {
		const link = (mine: boolean, status: ProposalCourse['status']) =>
			card({ id: 'c00001', title: 'T', lesson: 1, visible: true, mine, status });
		expect(link(false, 'in_review')).toContain('href="/courses/review?id=c00001"');
		expect(link(false, 'approved')).toContain('href="/courses/review?id=c00001"');
		expect(link(true, 'in_review')).toContain('href="/courses/edit?id=c00001"');
		expect(link(true, 'draft')).toContain('href="/courses/edit?id=c00001"');
		expect(link(false, 'draft')).toContain('href="/courses/edit?id=c00001"');
	});
});

describe('the propose page', () => {
	test('only the author of a draft may use it', () => {
		expect(proposeBlocked({ mine: true, status: 'draft' })).toBeNull();
		expect(proposeBlocked({ mine: false, status: 'draft' })).toMatch(/author/);
		expect(proposeBlocked({ mine: true, status: 'in_review' })).toMatch(/draft/);
		expect(proposeBlocked({ mine: true, status: 'approved' })).toMatch(/draft/);
	});

	test('the outline without the item, nothing else changed', () => {
		const course = {
			id: 'c1',
			title: 'T',
			summary: 's',
			lessons: [
				{ id: 'l1', title: 'One', goal: 'g', note: '', textbook_lesson: null, items: [item('a'), item('b', { proposal: null, loaded: true })] },
				{ id: 'l2', title: 'Two', goal: 'g', note: '', textbook_lesson: null, items: [item('a')] }
			]
		} as unknown as Course;
		const save = outlineWithout(course, 'l1', { dataset: 'grammar', kind: 'entry', item_id: 'a' });
		expect(save.lessons.map((l) => l.items.map((i) => i.item_id))).toEqual([['b'], ['a']]);
		expect(save.lessons[0]).not.toHaveProperty('items.0.proposal');
		expect(save.id).toBe('c1');
	});

	const fields: Field[] = [
		{ name: 'id', input: 'slug', optional: false, choices: [], default: '' } as unknown as Field,
		{ name: 'title', input: 'text', optional: false, choices: [], default: '' } as unknown as Field
	];
	const course = {
		id: 'c00001',
		title: 'Eating out',
		mine: true,
		status: 'draft',
		lessons: [
			{
				id: 'les001',
				title: 'Trying things',
				goal: 'g',
				note: '',
				textbook_lesson: null,
				items: [item('temiru', { title: 'てみる' }), item('ba', { title: 'ば', proposal: null, loaded: true })]
			}
		]
	} as unknown as Course;
	const page = () =>
		render(ProposeLesson, { props: { course, lessonId: 'les001', fields, readings: {}, forms: {}, pattern: 'てみる' } }).body;

	test('header, the lesson list, and the form with its wording', () => {
		const body = page();
		expect(body).toContain('Eating out');
		expect(body).toContain('Lesson 1');
		expect(body).toContain('Trying things');
		expect(body).toContain('In this lesson');
		expect(body).toContain('Proposed · waiting for a teacher');
		expect(body).toContain('Propose a new grammar point');
		expect(body).toContain('It goes to the inbox like any suggestion, and into this lesson as “Proposed”.');
		expect(body).toContain("Write your own explanation and example. Don't copy them from a textbook.");
		expect(body).toContain("Teachers and Martin see this course's title and lesson number with the proposal, even while it's a draft.");
		expect(body).toContain('Propose and add to lesson');
		// Read before sending: the visibility line comes before the buttons.
		expect(body.indexOf("Teachers and Martin see")).toBeLessThan(body.indexOf('Propose and add to lesson'));
		expect(body.indexOf("Don't copy them")).toBeLessThan(body.indexOf('Propose and add to lesson'));
		expect(body).toContain('Cancel');
		expect(body).toContain('href="/courses/edit?id=c00001&amp;lesson=les001"');
	});
	test('the pattern from the search starts the title field', () => {
		expect(page()).toMatch(/id="[^"]*-title"[^>]*value="てみる"|value="てみる"[^>]*id="[^"]*-title"/);
	});
	test('a lesson that is not there says so', () => {
		const body = render(ProposeLesson, { props: { course, lessonId: 'zzz', fields, readings: {}, forms: {}, pattern: '' } }).body;
		expect(body).toContain("That lesson isn't in this course any more.");
	});

	const sentProps = (over: Record<string, unknown> = {}) => ({
		pattern: 'てみる',
		lessonNumber: 1,
		readings: {},
		backHref: '/courses/edit?id=c00001&lesson=les001',
		state: 'idle' as 'idle' | 'kept' | 'removed',
		busy: false,
		failure: null,
		onwithdraw: () => {},
		...over
	});
	test('after sending: the confirmation, the way back and Withdraw', () => {
		const body = render(ProposalSent, { props: sentProps() }).body;
		expect(body).toContain('Sent for review');
		expect(body).toContain('is in lesson 1 as “Proposed”.');
		expect(body).toContain("You'll see the answer under Replies. Once a teacher or Martin accepts it, it becomes a normal grammar point that any course can use.");
		expect(body).toContain('Back to the lesson');
		expect(body).toContain('Withdraw the proposal');
	});
	test('withdrawn but still in the lesson: no Withdraw to press, and it says why', () => {
		const body = render(ProposalSent, { props: sentProps({ state: 'kept', failure: 'The proposal is withdrawn, but it is still in the lesson. Remove it there.' }) }).body;
		expect(body).not.toContain('Withdraw the proposal');
		expect(body).toContain('still in the lesson');
		expect(body).toContain('Back to the lesson');
	});
	test('withdrawn and removed: the lesson page is the only way on', () => {
		const body = render(ProposalSent, { props: sentProps({ state: 'removed' }) }).body;
		expect(body).not.toContain('Withdraw the proposal');
		expect(body).toContain('Withdrawn');
	});
	test('the lesson list follows the answers: sent adds the point, a withdraw takes it out or marks it', () => {
		const lesson = { id: 'l1', items: [item('a', { proposal: null, loaded: true })] };
		const c = (items: CourseItem[]) => ({ lessons: [{ ...lesson, items }, { id: 'l2', items: [] }] }) as unknown as Course;
		expect(lessonItems(c([item('a'), item('b')]), 'l1').map((i) => i.item_id)).toEqual(['a', 'b']);
		expect(lessonItems(c([]), 'zzz')).toEqual([]);
		const marked = markWithdrawn([item('a'), item('b', { proposal: { id: 9, status: 'open' } })], { dataset: 'grammar', kind: 'entry', item_id: 'b' });
		expect(marked[1].proposal).toEqual({ id: 9, status: 'withdrawn' });
		expect(marked[0].proposal?.status).toBe('open');
		const source = readFileSync('src/lib/ProposeLesson.svelte', 'utf8');
		expect(source).toContain('lessonItems(');
		expect(source).toContain('markWithdrawn(');
	});

	test('the item of a proposal is found by its id, never by position', () => {
		// A re-proposed point keeps its place: a later open proposal must not be taken for it.
		const c = {
			lessons: [{ id: 'l1', items: [item('a', { proposal: { id: 5, status: 'open' } }), item('b', { proposal: { id: 6, status: 'open' } })] }]
		} as unknown as Course;
		expect(itemOfProposal(c, 'l1', 5)?.item_id).toBe('a');
		expect(itemOfProposal(c, 'l1', 6)?.item_id).toBe('b');
		expect(itemOfProposal(c, 'l1', 99)).toBeUndefined();
		expect(itemOfProposal(c, 'l1', undefined)).toBeUndefined();
		expect(itemOfProposal(c, 'other', 5)).toBeUndefined();
	});
	test('no Withdraw when the proposal item could not be found', () => {
		expect(render(ProposalSent, { props: sentProps({ withdrawable: false }) }).body).not.toContain('Withdraw the proposal');
		expect(readFileSync('src/lib/ProposeLesson.svelte', 'utf8')).not.toContain('findLast');
	});

	test('chrome: the page is in the CSP list, has no inline style and 44 px targets', () => {
		expect(readFileSync('src/csp.test.ts', 'utf8')).toContain("'courses/propose.html'");
		for (const file of ['src/routes/courses/propose/+page.svelte', 'src/lib/ProposeLesson.svelte', 'src/lib/ProposalSent.svelte']) {
			const source = readFileSync(file, 'utf8');
			expect(source, file).not.toMatch(/\sstyle=/);
		}
		expect(readFileSync('src/lib/ProposeLesson.svelte', 'utf8')).toMatch(/min-height: 44px/);
	});
});

describe('the pages that show proposals', () => {
	test('the builder withdraws through the controller; the review page shows the pill and an inbox link to deciders', () => {
		const edit = readFileSync('src/routes/courses/edit/+page.svelte', 'utf8');
		expect(edit).toContain('withdrawProposal');
		expect(edit).toContain('withdrawSuggestion');
		const review = readFileSync('src/routes/courses/review/+page.svelte', 'utf8');
		expect(review).toContain('<ProposalPill');
		expect(review).toContain('href="/inbox"');
		expect(review).toContain('decidesAll');
		expect(review).toContain('showsGone(item)');
		expect(readFileSync('src/routes/inbox/+page.svelte', 'utf8')).toContain('course={s.course');
	});
});
