<script lang="ts">
	// The inbox's "Courses waiting for a teacher (n)": others' courses in review, each linking to its review page.
	import type { CourseSummary } from './api.ts';
	import { courseHref, courseMetaLine } from './courses.ts';
	import Japanese from './Japanese.svelte';

	let { courses, readings = {} }: { courses: CourseSummary[]; readings?: Record<string, string> } = $props();
</script>

{#if courses.length}
	<section class="waiting" aria-labelledby="courses-waiting-heading">
		<h2 id="courses-waiting-heading">Courses waiting for a teacher ({courses.length})</h2>
		<ul>
			{#each courses as course (course.id)}
				<li>
					<a href={courseHref(course)}>
						<span class="title"><Japanese text={course.title} {readings} prose /></span>
						<span class="meta">{courseMetaLine(course)}</span>
					</a>
				</li>
			{/each}
		</ul>
	</section>
{/if}

<style>
	.waiting {
		max-width: 62rem;
		margin-bottom: 1.5rem;
		padding: 1rem 1.5rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	h2 {
		margin: 0 0 0.5rem;
		font-size: 1.15rem;
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li + li {
		border-top: 1px solid var(--rule);
	}

	a {
		display: grid;
		gap: 0.15rem;
		min-height: 44px;
		padding: 0.6rem 0;
		color: inherit;
		text-decoration: none;
	}

	a:hover .title {
		text-decoration: underline;
	}

	.title {
		font-weight: 700;
		overflow-wrap: anywhere;
	}

	.meta {
		color: var(--muted);
		font-size: 0.9rem;
	}

	@media (max-width: 720px) {
		.waiting {
			padding: 1rem;
		}
	}
</style>
