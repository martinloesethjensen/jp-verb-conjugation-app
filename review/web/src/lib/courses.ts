// Pure helpers for the course builder: no Svelte, no fetch, so they are unit-tested on their own.
import type { CourseItemRef, CourseLesson, CourseStatus } from './api.ts';

/** The same item: dataset, kind and id. */
export const sameItem = (a: CourseItemRef, b: CourseItemRef) =>
	a.dataset === b.dataset && a.kind === b.kind && a.item_id === b.item_id;

/** Moves the entry at `index` one place up (-1) or down (1). At either end it changes nothing. */
export function moveItem<T>(items: T[], index: number, direction: -1 | 1): T[] {
	const to = index + direction;
	if (index < 0 || index >= items.length || to < 0 || to >= items.length) return items;
	const next = items.slice();
	[next[index], next[to]] = [next[to], next[index]];
	return next;
}

/** Appends an item to a lesson unless it is already there (the same item may sit in another lesson). */
export function addItem<T extends CourseItemRef>(items: T[], item: T): T[] {
	return items.some((i) => sameItem(i, item)) ? items : [...items, item];
}

/** Takes out the entry at `index`, keeping the order of the rest. */
export const removeItem = <T>(items: T[], index: number): T[] =>
	index < 0 || index >= items.length ? items : items.filter((_, i) => i !== index);

/** A lesson is ready for review with a title, a goal and at least one item. */
export const lessonFilled = (lesson: Pick<CourseLesson, 'title' | 'goal' | 'items'>) =>
	lesson.title.trim() !== '' && lesson.goal.trim() !== '' && lesson.items.length > 0;

/** The course's status in words; an approved course being edited again says so. */
export function courseStatusLabel(course: { status: CourseStatus; approved: unknown }): string {
	switch (course.status) {
		case 'draft':
			return course.approved ? 'Changes since approval' : 'Draft';
		case 'in_review':
			return 'In review';
		case 'approved':
			return 'Approved';
		case 'withdrawn':
			return 'Withdrawn';
	}
}
