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
export function addToLesson<T extends CourseItemRef>(items: T[], item: T): T[] {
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

/** The card's lessons bar in words. `filled` is unknown (undefined) until the course itself is read. */
export const lessonsBarLabel = (filled: number | undefined, lessons: number) =>
	filled === undefined
		? `${lessons} ${lessons === 1 ? 'lesson' : 'lessons'}`
		: `${filled} of ${lessons} lessons have items`;

/** The credit a copy carries, as plain text (no link). */
export const copyCreditLine = (credit: { title: string; author: { name?: string | null; role: string } }) =>
	`Copied from “${credit.title}” by ${credit.author.name || credit.author.role}`;

const ROLE_NAMES: Record<string, string> = { owner: 'Owner', teacher: 'Teacher', native: 'Native speaker' };

/** The line under a card's title: who wrote it and in what role, lessons, items and levels. */
export const courseMetaLine = (c: {
	author_name: string;
	author_role: string;
	lessons: number;
	items: number;
	levels: string[];
}) =>
	[
		c.author_name ? `By ${c.author_name} · ${ROLE_NAMES[c.author_role] ?? c.author_role}` : null,
		`${c.lessons} ${c.lessons === 1 ? 'lesson' : 'lessons'}`,
		`${c.items} ${c.items === 1 ? 'item' : 'items'}`,
		c.levels.length ? c.levels.join(', ') : null
	]
		.filter(Boolean)
		.join(' · ');

/** The deciders-only "Waiting for a teacher" list: others' courses in review, for those who may approve. */
export const waitingForTeacher = <T extends { status: CourseStatus; mine: boolean }>(
	courses: T[],
	decides: boolean
): T[] => (decides ? courses.filter((c) => c.status === 'in_review' && !c.mine) : []);

/** What the Copy option says in place of its picker: nothing while the list loads, the list's error if it
 * failed, and "nothing to copy" only once the list is known to hold no approved course. */
export function copyEmptyNote(loaded: boolean, failed: boolean, approvedCount: number): string | null {
	if (approvedCount > 0) return null;
	if (failed) return "The list of courses didn't load, so there is nothing to copy yet. Reload the page to try again.";
	return loaded ? 'No course is in the app yet, so there is nothing to copy.' : 'Loading…';
}
