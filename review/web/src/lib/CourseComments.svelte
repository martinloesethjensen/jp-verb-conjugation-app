<script lang="ts">
	// What reviewers said, for the author in the builder: the request for changes still to answer as a card of its
	// own, then the comments on the course and on each lesson that has any. Comments are added while the course is
	// in review or approved, as on the review page.
	import type { Course } from './api.ts';
	import { changesToAnswer, commentsFor } from './courses.ts';
	import CourseThread from './CourseThread.svelte';
	import { shortDate } from './dates.ts';
	import Japanese from './Japanese.svelte';

	let {
		course,
		lessons,
		readings,
		onsend
	}: {
		course: Pick<Course, 'status' | 'submitted_at' | 'comments'>;
		/** The course's lessons in order, as on screen. */
		lessons: { id?: string; title: string }[];
		readings: Record<string, string>;
		onsend: (body: string, lesson?: string) => Promise<void>;
	} = $props();

	const asked = $derived(changesToAnswer(course));
	const rest = $derived(course.comments.filter((c) => c.id !== asked?.id));
	const commentable = $derived(course.status === 'in_review' || course.status === 'approved');
	const lessonIds = $derived(lessons.flatMap((l) => (l.id ? [l.id] : [])));
</script>

{#if asked}
	<section class="asked" aria-labelledby="asked-heading">
		<h2 id="asked-heading">{asked.author_name || 'A teacher'} asked for changes</h2>
		<p class="text"><Japanese text={asked.body} {readings} prose /></p>
		<p class="when"><time datetime={asked.created_at}>{shortDate(new Date(asked.created_at))}</time></p>
	</section>
{/if}

{#if rest.length || commentable}
	<details open>
		<summary>Comments{rest.length ? ` (${rest.length})` : ''}</summary>
		<CourseThread comments={rest} {lessonIds} {readings} canComment={commentable} onsend={(text) => onsend(text)} />
		{#each lessons as lesson, i (lesson.id ?? `new-${i}`)}
			{#if lesson.id && commentsFor(rest, lesson.id, lessonIds).length}
				<h3><span class="number">{i + 1}</span> <Japanese text={lesson.title} {readings} prose /></h3>
				<CourseThread
					comments={rest}
					lessonId={lesson.id}
					{lessonIds}
					{readings}
					canComment={commentable}
					label="Comment on this lesson"
					onsend={(text) => onsend(text, lesson.id)}
				/>
			{/if}
		{/each}
	</details>
{/if}

<style>
	.asked,
	details {
		margin-bottom: 1rem;
		padding: 1rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	.asked {
		border: 2px solid var(--ink);
	}

	details {
		padding-top: 0.25rem;
	}

	h2 {
		margin: 0 0 0.5rem;
		font-size: 1.1rem;
	}

	h3 {
		display: flex;
		gap: 0.5rem;
		align-items: baseline;
		margin: 1rem 0 0.5rem;
		font-size: 1rem;
		overflow-wrap: anywhere;
	}

	summary {
		min-height: 44px;
		line-height: 44px;
		font-weight: 700;
		cursor: pointer;
	}

	p {
		margin: 0;
	}

	.text {
		overflow-wrap: anywhere;
		white-space: pre-wrap;
	}

	.number,
	.when {
		color: var(--muted);
	}

	.when {
		margin-top: 0.5rem;
		font-size: 0.9rem;
	}
</style>
