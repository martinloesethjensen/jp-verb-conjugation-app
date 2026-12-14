<script lang="ts">
	// After a proposal went in: it is in the lesson as "Proposed" and in the inbox. The author may go back to the
	// lesson or withdraw it (which takes the item out of the lesson as well).
	import ErrorLine from './ErrorLine.svelte';
	import Japanese from './Japanese.svelte';

	let {
		pattern,
		lessonNumber,
		readings,
		backHref,
		onwithdraw
	}: {
		pattern: string;
		lessonNumber: number;
		readings: Record<string, string>;
		backHref: string;
		/** Withdraws and removes it; a rejection's message shows here. */
		onwithdraw: () => Promise<void>;
	} = $props();

	let busy = $state(false);
	let withdrawn = $state(false);
	let failure = $state<string | null>(null);

	async function withdraw() {
		if (busy) return;
		busy = true;
		failure = null;
		try {
			await onwithdraw();
			withdrawn = true;
		} catch (error) {
			failure = error instanceof Error ? error.message : 'Something went wrong. Try again in a minute.';
		} finally {
			busy = false;
		}
	}
</script>

<section class="sent" role="status" aria-labelledby="sent-heading">
	{#if withdrawn}
		<h2 id="sent-heading">Withdrawn</h2>
		<p><Japanese text={pattern} {readings} /> is out of lesson {lessonNumber} and no longer waits for a teacher.</p>
		<p class="links"><a class="button" href={backHref}>Back to the lesson</a></p>
	{:else}
		<h2 id="sent-heading">Sent for review</h2>
		<p>
			<Japanese text={pattern} {readings} /> is in lesson {lessonNumber} as “Proposed”. You'll see the answer under Replies. Once a teacher or Martin accepts it, it becomes a normal grammar point that any course can use.
		</p>
		<p class="links">
			<a class="button primary" href={backHref}>Back to the lesson</a>
			<button type="button" disabled={busy} onclick={withdraw}>Withdraw the proposal</button>
		</p>
		<ErrorLine message={failure} />
	{/if}
</section>

<style>
	.sent {
		padding: 1rem 1.25rem;
		border: 1px solid var(--rule);
		border-radius: var(--radius);
		background: var(--card);
	}

	h2 {
		margin: 0 0 0.5rem;
		font-size: 1.15rem;
		font-weight: 500;
	}

	p {
		margin: 0 0 0.75rem;
		overflow-wrap: anywhere;
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.75rem;
	}

	.links > * {
		min-height: 44px;
	}

	.button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 0 1.2rem;
		border: 1.5px solid var(--ink);
		border-radius: 999px;
		color: var(--ink);
		font-weight: 500;
		text-decoration: none;
	}

	.button.primary {
		background: var(--ink);
		color: var(--card);
	}
</style>
