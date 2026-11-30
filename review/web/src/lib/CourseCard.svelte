<script lang="ts">
	// One course on the list: status tag, title, summary, a bar with a segment per lesson, and who made it.
	import type { CourseSummary } from './api.ts';
	import { courseMetaLine, courseStatusLabel, lessonsBarLabel } from './courses.ts';

	let { course, filled }: { course: CourseSummary; filled?: number } = $props();

	// Approval needs an item in every lesson, so an approved course's bar is full.
	const full = $derived(filled ?? (course.status === 'approved' ? course.lessons : undefined));
	const segments = $derived(Array.from({ length: course.lessons }, (_, i) => i < (full ?? 0)));
	const tone = $derived(
		course.status === 'approved' ? 'live' : course.status === 'in_review' ? 'review' : 'draft'
	);
	const label = $derived(
		course.status === 'approved' ? 'In the app' : courseStatusLabel(course)
	);
</script>

<li class="course">
	<a class="link" href="/courses/edit?id={course.id}">
		<span class="tag {tone}">{label}</span>
		<span class="title">{course.title}</span>
		{#if course.summary}<span class="summary">{course.summary}</span>{/if}
		{#if course.lessons > 0}
			<span class="bar" role="img" aria-label={lessonsBarLabel(full, course.lessons)}>
				{#each segments as on, i (i)}<span class={['seg', { on }]}></span>{/each}
			</span>
		{/if}
		<span class="meta">{courseMetaLine(course)}</span>
	</a>
</li>

<style>
	.course {
		list-style: none;
	}

	.link {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.35rem;
		min-height: 44px;
		padding: 1rem 1.25rem;
		color: inherit;
		text-decoration: none;
	}

	.link:hover .title {
		text-decoration: underline;
	}

	.tag {
		padding: 0.05rem 0.6rem;
		border: 1px solid var(--ink);
		border-radius: 999px;
		font-size: 0.8rem;
		font-weight: 500;
	}

	.tag.draft {
		border-style: dashed;
		border-color: var(--muted);
		color: var(--muted);
	}

	.tag.live {
		border-color: var(--green);
		background: var(--green-soft);
		color: var(--green);
	}

	.title {
		font-size: 1.1rem;
		font-weight: 700;
		overflow-wrap: anywhere;
	}

	.summary,
	.meta {
		color: var(--muted);
		overflow-wrap: anywhere;
	}

	.meta {
		font-size: 0.9rem;
	}

	.bar {
		display: flex;
		gap: 3px;
		width: 100%;
		max-width: 20rem;
	}

	.seg {
		flex: 1;
		height: 6px;
		border-radius: 3px;
		background: var(--rule);
	}

	.seg.on {
		background: var(--ink);
	}
</style>
