<script lang="ts">
	// The course builder. The address is /courses/edit?id=…: prerendering can't see the query, so it is read in the browser.
	// A draft of yours is edited and saved as you go; any other course is shown read-only.
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { ApiError, getCourse, saveCourse, type Course } from '#lib/api.ts';
	import {
		adoptIds,
		autosave,
		contentSignature,
		courseStatusLabel,
		moveItem,
		newKey,
		toEditorLessons,
		toSave,
		type EditorLesson,
		type SaveState
	} from '#lib/courses.ts';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import Japanese from '#lib/Japanese.svelte';
	import LessonEditor from '#lib/LessonEditor.svelte';
	import LessonOutline from '#lib/LessonOutline.svelte';
	import { loadReference } from '#lib/reference.ts';

	let course = $state<Course | null>(null);
	let failure = $state<string | null>(null);
	let readings = $state<Record<string, string>>({});
	let title = $state('');
	let summary = $state('');
	let lessons = $state<EditorLesson[]>([]);
	let current = $state(0);
	/** Phone: the list of lessons, or one lesson full width. Wide screens show both. */
	let view = $state<'outline' | 'lesson'>('outline');
	let details = $state(false);
	let saveState = $state<SaveState>({ kind: 'idle' });
	let baseline = '';

	const editable = $derived(course !== null && course.mine && course.status === 'draft');
	const lesson = $derived(lessons[current]);
	const signature = () => contentSignature(title, summary, lessons);

	type Sent = { body: ReturnType<typeof toSave>; keys: string[]; signature: string };
	const saver = autosave<Sent, Course>({
		save: (sent) => saveCourse(sent.body),
		onState: (state) => (saveState = state),
		onSaved: (answer, sent) => {
			baseline = sent.signature;
			lessons = adoptIds(lessons, sent.keys, answer.lessons);
		}
	});

	/** Called after every edit: saves once something really differs from what was last saved. */
	function changed() {
		if (!course || signature() === baseline) return;
		if (!title.trim() || lessons.some((l) => !l.title.trim())) {
			saver.cancel();
			saveState = { kind: 'error', message: 'Give the course and every lesson a title and it will save.' };
			return;
		}
		saver.change({ body: toSave(course.id, title, summary, lessons), keys: lessons.map((l) => l.key), signature: signature() });
	}

	onMount(() => {
		const id = page.url.searchParams.get('id');
		if (!id) {
			failure = 'This link is missing which course to show.';
			return;
		}
		loadReference().then((reference) => (readings = reference.readings));
		getCourse(id)
			.then((loaded) => {
				course = loaded;
				title = loaded.title;
				summary = loaded.summary;
				lessons = toEditorLessons(loaded);
				baseline = signature();
				view = lessons.length === 1 ? 'lesson' : 'outline';
			})
			.catch((error) => (failure = error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.'));
		return () => saver.cancel();
	});

	function select(index: number) {
		current = index;
		view = 'lesson';
	}

	function addLesson() {
		lessons = [...lessons, { key: newKey(), title: `Lesson ${lessons.length + 1}`, goal: '', note: '', items: [] }];
		select(lessons.length - 1);
		changed();
	}

	function removeLesson() {
		lessons = lessons.filter((_, i) => i !== current);
		current = Math.max(0, Math.min(current, lessons.length - 1));
		view = 'outline';
		changed();
	}

	function moveLesson(direction: -1 | 1) {
		lessons = moveItem(lessons, current, direction);
		current += direction;
		changed();
	}

	/** Save first so the add page finds this lesson (a new one has no id until then), then go there. */
	async function addItems(event: MouseEvent) {
		event.preventDefault();
		await saver.flush();
		const saved = lessons[current]?.id;
		if (saved && saveState.kind !== 'error' && course) await goto(`/courses/add?id=${course.id}&lesson=${saved}`);
	}

	const addHref = $derived(`/courses/add?id=${course?.id ?? ''}&lesson=${lesson?.id ?? ''}`);
</script>

<svelte:head>
	<title>{course ? course.title : 'Course'} · Kotoba Table review</title>
</svelte:head>

<svelte:window
	onbeforeunload={(event) => {
		if (saveState.kind === 'saving' || saveState.kind === 'error' || (course && editable && signature() !== baseline))
			event.preventDefault();
	}}
/>

<ErrorLine message={failure} />

{#if course}
	<a class="back" href="/courses">← Back to courses</a>
	<header class="top">
		<div class="who">
			<h1><Japanese text={title} {readings} prose /></h1>
			<p class="meta">
				<span class="status">{courseStatusLabel(course)}</span>
				{#if course.author_name}<span>by {course.author_name}</span>{/if}
			</p>
		</div>
		{#if editable}
			<div class="actions">
				<p class={['state', saveState.kind]} role="status">
					{#if saveState.kind === 'saved'}Saved{:else if saveState.kind === 'saving'}Saving…{/if}
				</p>
				<button type="button" aria-expanded={details} onclick={() => (details = !details)}>Course details</button>
			</div>
		{/if}
	</header>

	{#if saveState.kind === 'error'}<ErrorLine message={saveState.message} />{/if}

	{#if !editable}
		<p class="readonly">
			This course is {courseStatusLabel(course).toLowerCase()}. Only a draft of your own can be edited.
		</p>
		{#if summary}<p class="summary"><Japanese text={summary} {readings} prose /></p>{/if}
	{:else if details}
		<section class="details" aria-label="Course details">
			<label class="field"><span class="label">Course title</span><input type="text" bind:value={title} oninput={changed} maxlength="200" /></label>
			<label class="field">
				<span class="label">Summary</span>
				<textarea rows="3" bind:value={summary} oninput={changed} maxlength="2000"></textarea>
			</label>
		</section>
	{/if}

	<div class="layout">
		<div class={['outline-col', { hidden: view === 'lesson' }]}>
			<LessonOutline {lessons} {current} readonly={!editable} onselect={select} onadd={addLesson} />
		</div>
		<div class={['lesson-col', { hidden: view === 'outline' }]}>
			{#if lesson}
				<LessonEditor
					bind:lesson={lessons[current]}
					index={current}
					total={lessons.length}
					{readings}
					readonly={!editable}
					{addHref}
					onchange={changed}
					onremove={removeLesson}
					onmove={moveLesson}
					onadd={addItems}
					onback={() => (view = 'outline')}
				/>
			{:else}
				<p class="empty">This course has no lessons yet.{editable ? ' Add one to begin.' : ''}</p>
			{/if}
		</div>
		<!-- Task B4 fills this aside with the "Add from the data" panel; it takes no space while empty. -->
		<aside class="data-panel" id="add-from-data-slot" aria-label="Add from the data"></aside>
	</div>
{/if}

<style>
	.back {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		color: var(--muted);
	}

	.top {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: 0.75rem 1.5rem;
		margin-bottom: 1rem;
	}

	h1 {
		margin: 0;
		overflow-wrap: anywhere;
	}

	.meta {
		display: flex;
		flex-wrap: wrap;
		gap: 0.25rem 0.75rem;
		margin: 0.4rem 0 0;
		color: var(--muted);
	}

	.status {
		padding: 0 0.6rem;
		border: 1px dashed var(--muted);
		border-radius: 999px;
		font-size: 0.85rem;
	}

	.actions {
		display: flex;
		align-items: center;
		gap: 1rem;
	}

	.state {
		margin: 0;
		font-weight: 500;
	}

	.state.saved {
		color: var(--green);
	}

	.state.saving {
		color: var(--muted);
	}

	.readonly,
	.summary,
	.empty {
		margin: 0 0 1rem;
		color: var(--muted);
	}

	.details {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		margin-bottom: 1rem;
		padding: 1rem;
		border-radius: var(--radius);
		background: var(--well);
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

	.layout {
		display: grid;
		gap: 1.5rem;
		grid-template-columns: minmax(0, 1fr);
	}

	.hidden {
		display: none;
	}

	.data-panel:empty {
		display: none;
	}

	@media (min-width: 960px) {
		.layout {
			grid-template-columns: 16rem minmax(0, 1fr);
		}

		.layout:has(.data-panel:not(:empty)) {
			grid-template-columns: 16rem minmax(0, 1fr) minmax(0, 22rem);
		}

		.hidden {
			display: block;
		}
	}
</style>
