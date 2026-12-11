<script lang="ts">
	// The course builder. The address is /courses/edit?id=…: prerendering can't see the query, so it is read in the browser.
	// A draft of yours is edited and saved as you go; any other course is shown read-only.
	import { beforeNavigate, goto, replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount, tick } from 'svelte';
	import { ApiError, getBooks, getCourse, saveCourse, type Book, type Course, type CourseItem } from '#lib/api.ts';
	import {
		addBlocker,
		addToLesson,
		byLine,
		copyCreditLine,
		droppedNotice,
		MAX_TEXT,
		textbookLabel,
		lessonIndexById,
		courseStatusLabel,
		createBuilder,
		moveItem,
		newKey,
		toEditorLessons,
		type EditorLesson,
		type SaveState
	} from '#lib/courses.ts';
	import AddFromData from '#lib/AddFromData.svelte';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import Japanese from '#lib/Japanese.svelte';
	import LessonEditor from '#lib/LessonEditor.svelte';
	import LessonOutline from '#lib/LessonOutline.svelte';
	import { loadReference } from '#lib/reference.ts';
	import { replies } from '#lib/replies.svelte.ts';

	let course = $state<Course | null>(null);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	/** After a copy: how many items were left out. Shown once. */
	let droppedLine = $state<string | null>(null);
	let books = $state<Book[]>([]);
	let readings = $state<Record<string, string>>({});
	let title = $state('');
	let summary = $state('');
	let lessons = $state<EditorLesson[]>([]);
	let current = $state(0);
	/** Phone: the list of lessons, or one lesson full width. Wide screens show both. */
	let view = $state<'outline' | 'lesson'>('outline');
	let details = $state(false);
	let saveState = $state<SaveState>({ kind: 'idle' });
	let leaving = false;

	const editable = $derived(course !== null && course.mine && course.status === 'draft');
	const lesson = $derived(lessons[current]);

	const builder = createBuilder({
		save: saveCourse,
		read: () => ({ id: course?.id ?? '', title, summary, lessons }),
		apply: (next) => (lessons = next),
		onState: (state) => (saveState = state)
	});
	const changed = () => {
		notice = null;
		builder.changed();
	};

	// Leaving by a link inside the site: save what is waiting first, and stay if it can't be saved.
	beforeNavigate((navigation) => {
		if (leaving || !editable || !builder.unsaved()) return;
		navigation.cancel();
		const to = navigation.to?.url;
		if (!to || navigation.willUnload) return;
		builder.flush().then(async (saved) => {
			if (saved || confirm("Your latest changes haven't been saved. Leave anyway?")) {
				leaving = true;
				await goto(to);
			}
		});
	});

	onMount(() => {
		const id = page.url.searchParams.get('id');
		if (!id) {
			failure = 'This link is missing which course to show.';
			return;
		}
		loadReference().then((reference) => (readings = reference.readings));
		const dropped = Number(page.url.searchParams.get('dropped'));
		if (dropped) {
			droppedLine = droppedNotice(dropped);
			const clean = new URL(page.url.href);
			clean.searchParams.delete('dropped');
			replaceState(clean, {});
		}
		getCourse(id)
			.then((loaded) => {
				course = loaded;
				// The author seeing their course reads its events (comments, approval, changes asked).
				if (loaded.mine) replies.readCourse(loaded.id);
				// Only the book's title: if the books can't be read, the id stands in for it.
				if (loaded.follows_book) getBooks().then((list) => (books = list)).catch(() => {});
				title = loaded.title;
				summary = loaded.summary;
				lessons = toEditorLessons(loaded);
				builder.reset();
				const back = lessonIndexById(lessons, page.url.searchParams.get('lesson'));
				if (back !== null) current = back;
				view = back !== null || lessons.length === 1 ? 'lesson' : 'outline';
			})
			.catch((error) => (failure = error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.'));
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
		tick().then(() => document.querySelector<HTMLElement>('nav[aria-label="Lessons"] h2')?.focus());
	}

	function moveLesson(direction: -1 | 1) {
		lessons = moveItem(lessons, current, direction);
		current += direction;
		changed();
	}

	/** Save first so the add page finds this lesson (a new one has no id until then), then go there. */
	async function addItems(event: MouseEvent) {
		event.preventDefault();
		notice = addBlocker(title, lesson);
		if (notice) return;
		await builder.flush();
		const saved = lessons[current]?.id;
		if (saved && course && !builder.unsaved()) {
			leaving = true;
			await goto(`/courses/add?id=${course.id}&lesson=${saved}`);
		}
	}

	/** The panel's "+ Add": through the same edit path as the lesson's own buttons, so the one autosave sees it. */
	function addFromPanel(item: CourseItem) {
		const target = lessons[current];
		if (!target) return;
		target.items = addToLesson(target.items, item);
		changed();
	}

	const bookTitle = $derived(course?.follows_book ? (textbookLabel(books, course.follows_book, null) ?? '') : null);
	const addHref = $derived(`/courses/add?id=${course?.id ?? ''}&lesson=${lesson?.id ?? ''}`);
</script>

<svelte:head>
	<title>{course ? course.title : 'Course'} · Kotoba Table review</title>
</svelte:head>

<ErrorLine message={failure} />

{#if course}
	<a class="back" href="/courses">← Back to courses</a>
	<header class="top">
		<div class="who">
			<h1><Japanese text={title} {readings} prose /></h1>
			<p class="meta">
				<span class="status">{courseStatusLabel(course)}</span>
				{#if course.author_name}<span>{byLine(course.author_name, course.author_role)}</span>{/if}
				{#if course.copied_from}<span>{copyCreditLine(course.copied_from)}</span>{/if}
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

	{#if saveState.kind === 'error'}
		<ErrorLine message={saveState.message} />
		{#if saveState.retryable !== false}<button type="button" class="small retry" onclick={() => builder.retry()}>Try again</button>{/if}
	{/if}
	<ErrorLine message={notice} />
	{#if droppedLine}<p class="dropped" role="status">{droppedLine}</p>{/if}

	{#if !editable}
		<p class="readonly">
			This course is {courseStatusLabel(course).toLowerCase()}. Only a draft of your own can be edited.
		</p>
		{#if summary}<p class="summary"><Japanese text={summary} {readings} prose /></p>{/if}
	{:else if details}
		<section class="details" aria-label="Course details">
			<label class="field"><span class="label">Course title</span><input type="text" bind:value={title} oninput={changed} maxlength={MAX_TEXT} /></label>
			<label class="field">
				<span class="label">Summary</span>
				<textarea rows="3" bind:value={summary} oninput={changed} maxlength={MAX_TEXT}></textarea>
			</label>
		</section>
	{/if}

	<div class="layout">
		<div class={['outline-col', { hidden: view === 'lesson' }]}>
			<LessonOutline {lessons} {current} readonly={!editable} {readings} textbook={bookTitle} onselect={select} onadd={addLesson} />
		</div>
		<div class={['lesson-col', { hidden: view === 'outline' }]}>
			{#if lesson}
				{#key lesson.key}
				<LessonEditor
					bind:lesson={lessons[current]}
					index={current}
					total={lessons.length}
					{readings}
					readonly={!editable}
					{addHref}
					textbook={bookTitle}
					onchange={changed}
					onremove={removeLesson}
					onmove={moveLesson}
					onadd={addItems}
					onback={() => (view = 'outline')}
				/>
				{/key}
			{:else}
				<p class="empty">This course has no lessons yet.{editable ? ' Add one to begin.' : ''}</p>
			{/if}
		</div>
		<!-- The "Add from the data" panel: wide screens only (the phone uses /courses/add); empty, it takes no space. -->
		<aside class="data-panel" id="add-from-data-slot">
			{#if editable && lesson}
				<AddFromData inLesson={lesson.items} {readings} onadd={addFromPanel} />
			{/if}
		</aside>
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

	.dropped {
		margin: 0 0 1rem;
		color: var(--muted);
	}

	.retry {
		margin: 0.25rem 0 0.75rem;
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

	.data-panel {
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

		.data-panel {
			display: block;
		}

		.data-panel:empty {
			display: none;
		}
	}
</style>
