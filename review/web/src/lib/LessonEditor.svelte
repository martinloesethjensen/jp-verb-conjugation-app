<script lang="ts">
	// One lesson: its title, what learners can do after it, the items in teaching order, and a note.
	import { tick } from 'svelte';
	import type { CourseItem } from './api.ts';
	import {
		afterMoveFocus,
		afterRemoveFocus,
		KIND_LABELS,
		MAX_TEXT,
		mayWithdrawProposal,
		moveItem,
		moveTo,
		openProposalsNote,
		PROPOSAL_OPEN_NOTE,
		removeItem,
		showsGone,
		type EditorLesson
	} from './courses.ts';
	import Japanese from './Japanese.svelte';
	import ProposalPill from './ProposalPill.svelte';

	let {
		lesson = $bindable(),
		index,
		total,
		readings,
		readonly,
		addHref,
		textbook = null,
		onchange,
		onremove,
		onmove,
		onadd,
		onwithdraw = () => {},
		addNote = null,
		onback
	}: {
		lesson: EditorLesson;
		index: number;
		total: number;
		readings: Record<string, string>;
		readonly: boolean;
		/** Where "Add" goes: the page that adds items from the data to this lesson. */
		addHref: string;
		/** "Genki II" when the course follows a textbook: shown with the lesson's number. */
		textbook?: string | null;
		onchange: () => void;
		onremove: () => void;
		/** Move the whole lesson one place earlier (-1) or later (1). */
		onmove: (direction: -1 | 1) => void;
		onadd: (event: MouseEvent) => void;
		/** "Withdraw the proposal" on an open one: withdraws it, removes the item and saves. */
		onwithdraw?: (item: CourseItem) => void;
		/** Said under "Add from the data" when leaving for it was refused (the save failed). */
		addNote?: string | null;
		/** Phone: back to the list of lessons. */
		onback: () => void;
	} = $props();

	let confirming = $state(false);
	let dragging = $state<number | null>(null);

	let root = $state<HTMLElement>();

	const set = (items: CourseItem[]) => {
		lesson.items = items;
		onchange();
	};
	/** Keeps keyboard focus on a control that still exists after the list changed. */
	async function focusAfter(selector: string) {
		await tick();
		root?.querySelector<HTMLElement>(selector)?.focus();
	}
	function move(i: number, direction: -1 | 1) {
		set(moveItem(lesson.items, i, direction));
		const act = afterMoveFocus(i + direction, lesson.items.length, direction);
		focusAfter(`[data-i="${i + direction}"] [data-act="${act}"]`);
	}
	function remove(i: number) {
		set(removeItem(lesson.items, i));
		const next = afterRemoveFocus(i, lesson.items.length);
		focusAfter(next === null ? '.add' : `[data-i="${next}"] [data-act="remove"]`);
	}
	function moveLesson(direction: -1 | 1) {
		onmove(direction);
		focusAfter(`[data-act="${afterMoveFocus(index + direction, total, direction) === 'up' ? 'earlier' : 'later'}"]`);
	}

	function drop(to: number) {
		if (dragging !== null) set(moveTo(lesson.items, dragging, to));
		dragging = null;
	}

	function askRemove() {
		if (lesson.items.length === 0) onremove();
		else confirming = true;
	}
</script>

<section class="lesson" aria-label="Lesson {index + 1}" bind:this={root}>
	<button type="button" class="back link" onclick={onback}>← All lessons</button>
	<div class="head">
		<p class="count">
			Lesson {index + 1} of {total}{#if textbook && lesson.textbook_lesson}<span class="book"> · {textbook} · lesson {lesson.textbook_lesson}</span>{/if}
		</p>
		{#if !readonly}
			<span class="lesson-tools">
				<button type="button" class="small" aria-label="Move lesson earlier" data-act="earlier" disabled={index === 0} onclick={() => moveLesson(-1)}
					>Earlier</button
				>
				<button
					type="button"
					class="small"
					aria-label="Move lesson later"
					data-act="later"
					disabled={index === total - 1}
					onclick={() => moveLesson(1)}>Later</button
				>
			</span>
		{/if}
	</div>

	{#if readonly}
		<h2 class="read-title"><Japanese text={lesson.title} {readings} prose /></h2>
		<p class="read-goal">
			<span class="label">What learners can do after it</span>
			{#if lesson.goal}<Japanese text={lesson.goal} {readings} prose />{:else}Not written yet{/if}
		</p>
	{:else}
		<label class="field">
			<span class="label">Lesson title</span>
			<input type="text" bind:value={lesson.title} oninput={onchange} maxlength={MAX_TEXT} />
		</label>
		<label class="field">
			<span class="label">What learners can do after it</span>
			<input type="text" bind:value={lesson.goal} oninput={onchange} maxlength={MAX_TEXT} />
		</label>
	{/if}

	<div class="card">
		<div class="card-head">
			<h3>In this lesson</h3>
			<span class="muted">{lesson.items.length} {lesson.items.length === 1 ? 'item' : 'items'}, in teaching order</span>
		</div>
		{#if lesson.items.length === 0}
			<p class="muted none">Nothing in this lesson yet.</p>
		{:else}
			<ol class="items">
				{#each lesson.items as item, i (item.dataset + '/' + item.kind + '/' + item.item_id)}
					<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
					<li
						data-i={i}
						class={['item', { over: dragging !== null && dragging !== i }]}
						draggable={!readonly}
						ondragstart={(event) => {
							dragging = i;
							event.dataTransfer?.setData('text/plain', '');
						}}
						ondragover={(event) => dragging !== null && event.preventDefault()}
						ondrop={(event) => (event.preventDefault(), drop(i))}
						ondragend={() => (dragging = null)}
					>
						{#if !readonly}<span class="grip" aria-hidden="true">⋮⋮</span>{/if}
						<span class="body">
							<span class="jp">
								<Japanese text={item.title} {readings} />
							</span>
							{#if item.loaded}
								{#if item.subtitle}<span class="en">{item.subtitle}</span>{/if}
							{:else if showsGone(item)}
								<span class="gone">No longer in the data</span>
							{/if}
							<ProposalPill {item} />
							{#if !item.loaded && item.proposal?.status === 'open'}
								<span class="en">{PROPOSAL_OPEN_NOTE}</span>
								{#if mayWithdrawProposal(item, !readonly)}
									<button type="button" class="link withdraw" onclick={() => onwithdraw(item)}>Withdraw the proposal</button>
								{/if}
							{/if}
						</span>
						<span class="row2">
						<span class="pill"><span class="dot {item.course_kind}" aria-hidden="true"></span>{KIND_LABELS[item.course_kind]}</span>
						{#if !readonly}
							<span class="tools">
								<button
									type="button"
									class="tool"
									aria-label="Move {item.title} up"
									data-act="up"
									disabled={i === 0}
									onclick={() => move(i, -1)}>↑</button
								>
								<button
									type="button"
									class="tool"
									aria-label="Move {item.title} down"
									data-act="down"
									disabled={i === lesson.items.length - 1}
									onclick={() => move(i, 1)}>↓</button
								>
								<button type="button" class="tool" aria-label="Remove {item.title}" data-act="remove" onclick={() => remove(i)}>×</button>
							</span>
						{/if}
						</span>
					</li>
				{/each}
			</ol>
		{/if}
		{#if !readonly}
			<a class="add" href={addHref} onclick={onadd}>Add from the data</a>
			{#if addNote}<p class="note-refused" role="alert">{addNote}</p>{/if}
		{/if}
	</div>

	{#if readonly}
		{#if lesson.note}
			<div class="field"><span class="label">Note for learners</span><p class="note"><Japanese text={lesson.note} {readings} prose /></p></div>
		{/if}
	{:else}
		<label class="field">
			<span class="label">Note for learners (optional)</span>
			<textarea rows="3" bind:value={lesson.note} oninput={onchange} maxlength={MAX_TEXT}></textarea>
		</label>

		{#if confirming}
			<div class="confirm" role="alert">
				<p>Remove this lesson and its {lesson.items.length} {lesson.items.length === 1 ? 'item' : 'items'}? {openProposalsNote(lesson.items)}</p>
				<button type="button" class="danger" onclick={onremove}>Remove lesson</button>
				<button type="button" onclick={() => (confirming = false)}>Keep it</button>
			</div>
		{:else}
			<button type="button" class="link remove" onclick={askRemove}>Remove this lesson</button>
		{/if}
	{/if}
</section>

<style>
	.lesson {
		display: flex;
		flex-direction: column;
		gap: 1rem;
		min-width: 0;
	}

	.back {
		align-self: flex-start;
	}

	@media (min-width: 960px) {
		.back {
			display: none;
		}
	}

	.head {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem;
	}

	.count {
		margin: 0;
		color: var(--muted);
		font-weight: 500;
	}

	.lesson-tools {
		display: flex;
		gap: 0.4rem;
	}

	.field {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
	}

	.label {
		display: block;
		font-size: 0.9rem;
		font-weight: 500;
	}

	.read-title {
		margin: 0;
	}

	.read-goal,
	.note {
		margin: 0;
		overflow-wrap: anywhere;
	}

	.card {
		padding: 1rem;
		border: 1px solid var(--rule);
		border-radius: var(--radius);
		background: var(--card);
	}

	.card-head {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: 0.25rem 1rem;
		margin-bottom: 0.5rem;
	}

	h3 {
		margin: 0;
		font-size: 1rem;
	}

	.muted {
		color: var(--muted);
		font-size: 0.9rem;
	}

	.none {
		margin: 0.5rem 0 1rem;
	}

	.items {
		margin: 0 0 0.75rem;
		padding: 0;
		list-style: none;
	}

	.item {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: center;
		column-gap: 0.6rem;
		padding: 0.5rem 0;
		border-top: 1px solid var(--rule);
	}

	.grip {
		grid-column: 1;
		grid-row: 1 / span 2;
	}

	.body,
	.row2 {
		grid-column: 2;
	}

	/* The text takes the whole row; the kind and the buttons sit on the line beneath it. */
	.row2 {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.25rem 0.75rem;
	}

	.item.over {
		outline: 1px dashed var(--muted);
	}

	.grip {
		display: none;
		color: var(--muted);
		cursor: grab;
	}

	@media (hover: hover) and (min-width: 960px) {
		.grip {
			display: inline;
		}
	}

	.body {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.book {
		font-weight: 400;
	}

	.jp {
		font-family: var(--mincho);
		font-size: 1.15rem;
		overflow-wrap: anywhere;
	}

	.en {
		color: var(--muted);
		font-size: 0.9rem;
		overflow-wrap: anywhere;
	}

	.gone {
		font-size: 0.9rem;
		font-weight: 700;
	}

	.withdraw {
		align-self: flex-start;
		min-height: 44px;
	}

	.pill {
		display: inline-flex;
		flex: none;
		align-items: center;
		gap: 0.35rem;
		padding: 0.1rem 0.6rem;
		border: 1px solid var(--rule);
		border-radius: 999px;
		font-size: 0.8rem;
	}

	.dot {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--ink);
	}

	.dot.word {
		background: #3b5b8c;
	}

	.dot.grammar {
		background: #8a5a14;
	}

	.dot.counter {
		background: #6b4a8c;
	}

	.dot.example {
		background: var(--muted);
	}

	.tools {
		display: flex;
		flex: none;
	}

	.tool {
		min-width: 44px;
		min-height: 44px;
		padding: 0;
		border-color: transparent;
		background: none;
		font-size: 1.2rem;
	}

	.add {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		padding: 0 1.2rem;
		border: 1.5px solid var(--ink);
		border-radius: 999px;
		color: var(--ink);
		font-weight: 500;
		text-decoration: none;
	}

	.note-refused {
		margin: 0.5rem 0 0;
		color: var(--red);
	}

	.confirm {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
	}

	.confirm p {
		flex-basis: 100%;
		margin: 0;
	}

	.remove {
		align-self: flex-start;
	}
</style>
