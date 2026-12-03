<script lang="ts">
	// The course's lessons as a numbered list: title and how many items, the current one outlined.
	import { itemCountLabel, type EditorLesson } from './courses.ts';
	import Japanese from './Japanese.svelte';

	let {
		lessons,
		current,
		readonly,
		readings = {},
		textbook = null,
		onselect,
		onadd
	}: {
		lessons: EditorLesson[];
		current: number;
		readonly: boolean;
		readings?: Record<string, string>;
		/** The book's title when the course follows one. */
		textbook?: string | null;
		onselect: (index: number) => void;
		onadd: () => void;
	} = $props();
</script>

<nav aria-label="Lessons">
	<h2 tabindex="-1">Lessons</h2>
	<ol>
		{#each lessons as lesson, i (lesson.key)}
			<li>
				<button
					type="button"
					class={['row', { current: i === current }]}
					aria-current={i === current ? 'true' : undefined}
					onclick={() => onselect(i)}
				>
					<span class="number">{i + 1}</span>
					<span class="text">
						<span class="title">{#if lesson.title}<Japanese text={lesson.title} {readings} prose />{:else}Untitled lesson{/if}</span>
						{#if textbook && lesson.textbook_lesson}<span class="count">{textbook} · lesson {lesson.textbook_lesson}</span>{/if}
						<span class={['count', { empty: lesson.items.length === 0 }]}>{itemCountLabel(lesson.items.length)}</span>
					</span>
				</button>
			</li>
		{/each}
	</ol>
	{#if !readonly}
		<button type="button" class="add" onclick={onadd}>Add a lesson</button>
	{/if}
</nav>

<style>
	h2 {
		margin: 0 0 0.6rem;
		font-size: 1rem;
	}

	ol {
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
		margin: 0 0 0.75rem;
		padding: 0;
		list-style: none;
	}

	.row {
		justify-content: flex-start;
		gap: 0.75rem;
		width: 100%;
		min-height: 56px;
		padding: 0.5rem 0.9rem;
		border: 1px solid var(--rule);
		border-radius: var(--radius-input);
		font-weight: 400;
		text-align: left;
	}

	.row.current {
		border: 2px solid var(--ink);
	}

	.number {
		flex: none;
		min-width: 1.4rem;
		font-weight: 700;
	}

	.text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.title {
		font-weight: 500;
		overflow-wrap: anywhere;
	}

	.count {
		font-size: 0.9rem;
		color: var(--ink);
	}

	.count.empty {
		color: var(--muted);
	}

	.add {
		width: 100%;
		border-style: dashed;
		border-radius: var(--radius-input);
	}
</style>
