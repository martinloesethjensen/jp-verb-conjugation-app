<script lang="ts">
	// The review page's decision: Approve and Ask for changes for a teacher or the owner who isn't the author;
	// a line saying who decides for everyone else. After a decision it shows the outcome and no buttons.
	import type { CourseStatus } from './api.ts';
	import { mayApprove, STALE_COURSE } from './courses.ts';
	import ErrorLine from './ErrorLine.svelte';

	let {
		course,
		decides,
		checksOk,
		outcome = null,
		stale = false,
		failure = null,
		busy = false,
		onapprove,
		onchanges
	}: {
		course: { mine: boolean; status: CourseStatus; author_name: string };
		/** The viewer is a teacher or the owner. */
		decides: boolean;
		checksOk: boolean;
		/** What happened, once a decision went through. */
		outcome?: string | null;
		/** The course changed under the viewer: say so, with a Reload button. */
		stale?: boolean;
		failure?: string | null;
		busy?: boolean;
		onapprove: () => void;
		onchanges: (comment: string) => void;
	} = $props();

	let asking = $state(false);
	let comment = $state('');
</script>

<section class="decision" aria-labelledby="decision-heading">
	<h2 id="decision-heading">Decision</h2>
	{#if outcome}
		<p class="outcome" role="status">{outcome}</p>
	{:else if mayApprove(decides, course)}
		<div class="actions">
			<button type="button" class="primary" disabled={busy || !checksOk} onclick={onapprove}>Approve for the next release</button>
			<button type="button" aria-expanded={asking} disabled={busy} onclick={() => (asking = !asking)}>
				Ask {course.author_name} for changes
			</button>
		</div>
		{#if !checksOk}<p class="quiet">Some checks fail, so this can't be approved yet. Ask {course.author_name} for changes.</p>{/if}
		{#if asking}
			<form
				onsubmit={(event) => {
					event.preventDefault();
					if (comment.trim()) onchanges(comment.trim());
				}}
			>
				<label>
					What should change?
					<textarea bind:value={comment} rows="4" required></textarea>
				</label>
				<button type="submit" class="primary" disabled={busy || !comment.trim()}>Send to {course.author_name}</button>
			</form>
		{/if}
		<p class="quiet">Approved courses go out with the next signed data release.</p>
	{:else if course.status === 'in_review'}
		<p class="quiet">A teacher or Martin approves this one.</p>
	{:else if course.status === 'approved'}
		<p class="quiet">Approved courses go out with the next signed data release.</p>
	{/if}
	<ErrorLine message={stale ? STALE_COURSE : failure} {stale} />
</section>

<style>
	.decision {
		padding: 1.25rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	h2 {
		margin: 0 0 0.75rem;
		font-size: 1.15rem;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}

	.quiet {
		margin: 0.75rem 0 0;
		color: var(--muted);
	}

	.outcome {
		margin: 0;
		font-weight: 700;
	}

	form {
		display: grid;
		gap: 0.75rem;
		margin-top: 1rem;
	}

	label {
		display: grid;
		gap: 0.25rem;
		font-weight: 500;
	}

	textarea {
		width: 100%;
		box-sizing: border-box;
	}

	form button {
		justify-self: start;
	}
</style>
