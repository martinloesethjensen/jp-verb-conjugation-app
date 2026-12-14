<script lang="ts">
	// "Add from the data": a search over the loaded data with kind chips. On the desktop it is the panel beside the
	// lesson; on the phone it is the body of the add page (where Add toggles).
	import { onDestroy, untrack } from 'svelte';
	import { searchCourseItems, type CourseItem } from './api.ts';
	import AddResults from './AddResults.svelte';
	import { createSearch, MAX_LESSON_ITEMS, SEARCH_KIND_OPTIONS } from './courses.ts';
	import ErrorLine from './ErrorLine.svelte';
	import FilterChips from './FilterChips.svelte';

	let {
		inLesson,
		readings,
		toggle = false,
		proposeHref,
		onpropose,
		blocked = null,
		onadd,
		onremove = () => {}
	}: {
		/** The items the lesson holds now (so Added shows). */
		inLesson: CourseItem[];
		readings: Record<string, string>;
		toggle?: boolean;
		/** The address of "Propose a new grammar point" for a search text; none: not offered. */
		proposeHref?: (pattern: string) => string;
		/** Clicking it: the page saves what is waiting, then goes (so the late save can't drop the new item). */
		onpropose?: (href: string, event: MouseEvent) => void;
		/** Shown under the link when it stayed on the page because the save failed. */
		blocked?: string | null;
		onadd: (item: CourseItem) => void;
		onremove?: (item: CourseItem) => void;
	} = $props();

	let query = $state('');
	let kind = $state('');
	let results = $state<CourseItem[] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	/** Said aloud on the panel, where the button gives no other sign. */
	let said = $state('');

	const full = $derived(inLesson.length >= MAX_LESSON_ITEMS);

	const search = createSearch({
		search: searchCourseItems,
		onResults: (found) => (results = found),
		onError: (message) => (failure = message),
		onBusy: (value) => (busy = value)
	});
	const run = () => search.input(query, kind);
	// Picking another kind searches again.
	$effect(() => {
		kind;
		untrack(run);
	});
	onDestroy(() => search.cancel());
</script>

<section class="panel" aria-label="Add from the data">
	<label class="field">
		<span class="label">Search the data</span>
		<input type="search" bind:value={query} oninput={run} placeholder="English, kana, kanji or romaji" autocomplete="off" />
	</label>
	<FilterChips label="Kind" options={SEARCH_KIND_OPTIONS} bind:value={kind} />
	<ErrorLine message={failure} />
	<p class="busy muted" role="status">{busy ? 'Searching…' : ''}</p>
	<AddResults {results} {inLesson} {readings} {toggle} {full} {query} {kind} proposeHref={proposeHref?.(query)} {onpropose} {blocked}
		onadd={(item) => ((said = `Added ${item.title}`), onadd(item))}
		onremove={(item) => ((said = `Removed ${item.title}`), onremove(item))}
	/>
	{#if !toggle}<p class="sr" aria-live="polite">{said}</p>{/if}
</section>

<style>
	.panel {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
	}

	.field {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
	}

	.label {
		font-size: 0.9rem;
		font-weight: 500;
	}

	.sr {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip-path: inset(50%);
		white-space: nowrap;
	}

	.busy {
		min-height: 1.2rem;
		margin: 0;
		font-size: 0.85rem;
	}
</style>
