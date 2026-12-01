<script lang="ts">
	// The search results of "Add from the data": each with its Japanese (furigana), English, kind and level, and an
	// Add button. On the phone page Add toggles (Added ⇄ Remove); on the desktop panel an added item stays "Added".
	import type { CourseItem } from './api.ts';
	import { KIND_LABELS, MAX_LESSON_ITEMS, sameItem, suggestHref } from './courses.ts';
	import Japanese from './Japanese.svelte';
	import LevelPill from './LevelPill.svelte';

	let {
		results,
		inLesson,
		readings,
		toggle,
		full,
		query,
		kind,
		onadd,
		onremove
	}: {
		/** null while nothing has been searched. */
		results: CourseItem[] | null;
		inLesson: CourseItem[];
		readings: Record<string, string>;
		/** Phone: an added item's button removes it again. */
		toggle: boolean;
		/** The lesson already holds the most items it can. */
		full: boolean;
		query: string;
		kind: string;
		onadd: (item: CourseItem) => void;
		onremove: (item: CourseItem) => void;
	} = $props();

	const has = (item: CourseItem) => inLesson.some((i) => sameItem(i, item));
</script>

<div class="results">
	{#if results === null}
		<p class="muted">Search by English, kana, kanji or romaji.</p>
	{:else if results.length === 0}
		<p class="muted">Nothing in the app matches “{query.trim()}”. <a href={suggestHref(kind)}>Suggest adding it</a></p>
	{:else}
		{#if full}<p class="muted full" role="status">This lesson holds {MAX_LESSON_ITEMS} items, the most it can.</p>{/if}
		<ul>
			{#each results as item (item.dataset + '/' + item.kind + '/' + item.item_id)}
				<li>
					<span class="body">
						<span class="jp"><Japanese text={item.title} {readings} /></span>
						{#if item.subtitle}<span class="en">{item.subtitle}</span>{/if}
						<span class="tags"><span class="kind">{KIND_LABELS[item.course_kind]}</span><LevelPill level={item.jlpt} /></span>
					</span>
					{#if has(item)}
						{#if toggle}
							<button type="button" class="add on" aria-pressed="true" aria-label="Remove {item.title}" onclick={() => onremove(item)}>Added</button>
						{:else}
							<button type="button" class="add on" disabled aria-label="Added {item.title}">Added</button>
						{/if}
					{:else}
						<button
							type="button"
							class="add"
							aria-pressed={toggle ? 'false' : undefined}
							aria-label="Add {item.title}"
							disabled={full}
							onclick={() => onadd(item)}>+ Add</button
						>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
	<p class="suggest">Missing a word? <a href={suggestHref(kind)}>Suggest adding it</a></p>
</div>

<style>
	.results p {
		margin: 0.5rem 0;
	}

	.results .suggest {
		margin-top: 1rem;
		color: var(--muted);
	}

	ul {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		padding: 0.6rem 0.75rem;
		border: 1px solid var(--rule);
		border-radius: var(--radius);
		background: var(--card);
	}

	.body {
		display: flex;
		flex: 1;
		flex-direction: column;
		gap: 0.15rem;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.jp {
		font-size: 1.15rem;
	}

	.en {
		color: var(--muted);
	}

	.tags {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		font-size: 0.8rem;
		color: var(--muted);
	}

	.kind {
		padding: 0.05rem 0.5rem;
		border: 1px dashed var(--muted);
		border-radius: 999px;
	}

	.add {
		flex: none;
		min-height: 44px;
		min-width: 44px;
		padding: 0 1rem;
		border: 1px solid var(--ink);
		border-radius: 999px;
		background: var(--ink);
		color: var(--card);
		font-weight: 500;
	}

	.add.on {
		background: var(--card);
		color: var(--ink);
	}

	.add:disabled {
		opacity: 0.6;
	}
</style>
