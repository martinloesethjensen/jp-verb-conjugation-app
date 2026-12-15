<script lang="ts">
	// The approval checks as a list: a mark per check, the lessons a failing check names, and the info lines that
	// never block. The review page shows it; the builder's "Send for review" panel shows the same one.
	import type { CourseChecks } from './api.ts';
	import { failingLessons, stillNeeded } from './courses.ts';

	let {
		result,
		lessons = [],
		confirmation = null
	}: {
		result: CourseChecks;
		/** Titles for the lessons a check names. */
		lessons?: { id: string; title: string }[];
		/** The author's own-words confirmation, as a line under the checks. */
		confirmation?: string | null;
	} = $props();
</script>

<ul class="checks">
	{#each result.checks as check (check.id)}
		{@const names = failingLessons(check, lessons)}
		{@const later = stillNeeded(check)}
		<li class={{ failing: !check.ok && !later, later }}>
			<span class="mark" aria-hidden="true">{check.ok ? '✓' : later ? '○' : '✕'}</span>
			<span class="body">
				{#if later}<span class="visually-hidden">Not yet: </span>{:else}<span class="visually-hidden">{check.ok ? 'Passed: ' : 'Not yet: '}</span>{/if}{check.text}
				{#if later}<span class="where">Still needed before approval</span>{/if}
				{#if names.length}<span class="where">In {names.join(', ')}</span>{/if}
			</span>
		</li>
	{/each}
	{#each result.info as line (line)}
		<li class="info">
			<span class="mark" aria-hidden="true">i</span>
			<span class="body">{line}</span>
		</li>
	{/each}
</ul>
{#if confirmation}<p class="confirmation">{confirmation}</p>{/if}

<style>
	.checks {
		display: grid;
		gap: 0.5rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		gap: 0.6rem;
		align-items: baseline;
	}

	.mark {
		flex: none;
		width: 1.25rem;
		font-weight: 700;
		text-align: center;
	}

	.body {
		overflow-wrap: anywhere;
	}

	.failing .body {
		font-weight: 700;
	}

	/* Ink, like the passing ones: waiting for a teacher isn't an error. */
	.later .body {
		color: var(--ink);
	}

	.where,
	.info {
		color: var(--muted);
	}

	.where {
		display: block;
		font-size: 0.9rem;
		font-weight: 400;
	}

	.info .mark {
		font-style: italic;
		font-weight: 400;
	}

	.confirmation {
		margin: 0.75rem 0 0;
		color: var(--muted);
		font-size: 0.9rem;
	}
</style>
