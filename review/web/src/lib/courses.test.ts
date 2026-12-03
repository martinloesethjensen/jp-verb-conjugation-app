import { describe, expect, test } from 'vitest';
import { addToLesson, courseStatusLabel, lessonFilled, moveItem, removeItem } from './courses.ts';

const item = (item_id: string, dataset = 'verbs', kind = 'entry') => ({ dataset, kind, item_id });
const a = item('a');
const b = item('b');
const c = item('c');

describe('addToLesson', () => {
	test('refuses a duplicate in one lesson', () => {
		const lesson = [a, b];
		expect(addToLesson(lesson, item('a'))).toEqual([a, b]);
	});
	test('allows the same item in another lesson', () => {
		const one = addToLesson([], a);
		const two = addToLesson([b], a);
		expect(one).toEqual([a]);
		expect(two).toEqual([b, a]);
	});
	test('the same id in another dataset is a different item', () => {
		expect(addToLesson([a], item('a', 'words'))).toHaveLength(2);
	});
});

describe('moveItem', () => {
	test('moves up and down', () => {
		expect(moveItem([a, b, c], 1, -1)).toEqual([b, a, c]);
		expect(moveItem([a, b, c], 1, 1)).toEqual([a, c, b]);
	});
	test('is a no-op at both ends', () => {
		expect(moveItem([a, b, c], 0, -1)).toEqual([a, b, c]);
		expect(moveItem([a, b, c], 2, 1)).toEqual([a, b, c]);
	});
	test('does not change its input', () => {
		const list = [a, b];
		moveItem(list, 0, 1);
		expect(list).toEqual([a, b]);
	});
});

describe('removeItem', () => {
	test('keeps the order of the rest', () => {
		expect(removeItem([a, b, c], 1)).toEqual([a, c]);
	});
	test('an index outside the list changes nothing', () => {
		expect(removeItem([a, b], 5)).toEqual([a, b]);
	});
});

describe('lessonFilled', () => {
	const lesson = { title: 'Eating', goal: 'Order food', items: [a] as never[] };
	test('true with a title, a goal and an item', () => expect(lessonFilled(lesson)).toBe(true));
	test('false without items', () => expect(lessonFilled({ ...lesson, items: [] })).toBe(false));
	test('false without a goal', () => {
		expect(lessonFilled({ ...lesson, goal: '' })).toBe(false);
		expect(lessonFilled({ ...lesson, goal: '  ' })).toBe(false);
	});
	test('false without a title', () => expect(lessonFilled({ ...lesson, title: '' })).toBe(false));
});

describe('courseStatusLabel', () => {
	test('names each state', () => {
		expect(courseStatusLabel({ status: 'draft', approved: null })).toBe('Draft');
		expect(courseStatusLabel({ status: 'in_review', approved: null })).toBe('In review');
		expect(courseStatusLabel({ status: 'approved', approved: {} })).toBe('Approved');
		expect(courseStatusLabel({ status: 'withdrawn', approved: {} })).toBe('Withdrawn');
	});
	test('an approved course edited again says changes since approval', () => {
		expect(courseStatusLabel({ status: 'draft', approved: {} })).toBe('Changes since approval');
		expect(courseStatusLabel({ status: 'draft', approved: true })).toBe('Changes since approval');
	});
});
