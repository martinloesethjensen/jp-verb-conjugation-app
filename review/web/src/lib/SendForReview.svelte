<script lang="ts">
	// The builder's "Send for review" panel: the approval checks, the author's own-words tick, and Send.
	// Failing checks block sending; info lines don't. The own-words check is the tick, so it isn't listed.
	import type { CourseChecks as Checks } from './api.ts';
	import CourseChecks from './CourseChecks.svelte';
	import ErrorLine from './ErrorLine.svelte';
	import { canSend, OWN_WORDS_LABEL, reviewChecks } from './courses.ts';

	let {
		result,
		lessons,
		ownWords = $bindable(false),
		busy,
		error,
		onsend,
		oncancel
	}: {
		result: Checks;
		lessons: { id: string; title: string }[];
		ownWords: boolean;
		busy: boolean;
		error: string | null;
		onsend: () => void;
		oncancel: () => void;
	} = $props();

	const shown = $derived(reviewChecks(result));
	const allowed = $derived(canSend(result, ownWords));
</script>

<section class="panel" aria-label="Send for review">
	<h2>Send for review</h2>
	<p class="lead">A teacher or Martin approves it, and can ask you for changes. Until then it can't be edited.</p>
	<CourseChecks result={shown} {lessons} />
	<label class="own">
		<input type="checkbox" bind:checked={ownWords} />
		<span>{OWN_WORDS_LABEL}</span>
	</label>
	<ErrorLine message={error} />
	<div class="buttons">
		<button type="button" class="primary" disabled={!allowed || busy} onclick={onsend}>Send for review</button>
		<button type="button" disabled={busy} onclick={oncancel}>Cancel</button>
	</div>
</section>

<style>
	.panel {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		margin-bottom: 1rem;
		padding: 1rem;
		border-radius: var(--radius);
		background: var(--well);
	}

	h2 {
		margin: 0;
		font-size: 1.1rem;
	}

	.lead {
		margin: 0;
		color: var(--muted);
	}

	.own {
		display: flex;
		align-items: flex-start;
		gap: 0.75rem;
		min-height: 44px;
	}

	.own input {
		flex: none;
		width: 1.4rem;
		height: 1.4rem;
		margin: 0.1rem 0 0;
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}

	.buttons button {
		min-height: 44px;
	}
</style>
