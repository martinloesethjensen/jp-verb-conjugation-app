<script lang="ts">
	// The pill on a lesson item that was proposed from the course: dashed while a teacher hasn't ruled yet, solid
	// after. Nothing for an item that is in the loaded data (it is a normal item then) or has no proposal.
	import type { CourseItem } from './api.ts';
	import { proposalPill } from './courses.ts';

	let { item }: { item: Pick<CourseItem, 'loaded' | 'proposal'> } = $props();

	const pill = $derived(proposalPill(item));
</script>

{#if pill}<span class={['proposal', { open: pill.open }]}>{pill.text}</span>{/if}

<style>
	.proposal {
		display: inline-flex;
		align-self: flex-start;
		padding: 0.1rem 0.6rem;
		border: 1px solid var(--ink);
		max-width: 100%;
		border-radius: 1rem;
		font-size: 0.8rem;
		overflow-wrap: anywhere;
		font-weight: 500;
	}

	.proposal.open {
		border: 1px dashed var(--ink);
	}
</style>
