<script lang="ts">
	// The course builder. The address is /courses/edit?id=…: prerendering can't see the query, so it is read in the browser.
	// A draft of yours is edited and saved as you go; any other course is shown read-only.
	import { beforeNavigate, goto, replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount, tick } from 'svelte';
	import {
		ApiError,
		commentOnCourse,
		editApprovedCourse,
		getBooks,
		getCourse,
		getCourseChecks,
		saveCourse,
		submitCourse,
		unsubmitCourse,
		withdrawSuggestion,
		type Book,
		type Course,
		type CourseChecks,
		type CourseItem
	} from '#lib/api.ts';
	import {
		addBlocker,
		addToLesson,
		byLine,
		copyCreditLine,
		droppedNotice,
		editApprovedConfirm,
		goAfterSave,
		LEAVE_REFUSED,
		proposeHref,
		sinceApprovalNote,
		MAX_TEXT,
		textbookLabel,
		lessonIndexById,
		courseStatusLabel,
		createBuilder,
		moveItem,
		newKey,
		singleFlight,
		withdrawProposal,
		toEditorLessons,
		type EditorLesson,
		type SaveState
	} from '#lib/courses.ts';
	import AddFromData from '#lib/AddFromData.svelte';
	import CourseComments from '#lib/CourseComments.svelte';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import Japanese from '#lib/Japanese.svelte';
	import LessonEditor from '#lib/LessonEditor.svelte';
	import LessonOutline from '#lib/LessonOutline.svelte';
	import SendForReview from '#lib/SendForReview.svelte';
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
	/** The "Send for review" panel: closed, or open with the checks as saved. */
	let sending = $state<{ result: CourseChecks } | null>(null);
	let ownWords = $state(false);
	let busy = $state(false);
	let reviewError = $state<string | null>(null);
	let confirmingEdit = $state(false);
	/** Shown next to the Add and Propose links when the save failed and the page stayed. */
	let leaveNote = $state<{ where: 'lesson' | 'panel'; text: string } | null>(null);

	const editable = $derived(course !== null && course.mine && course.status === 'draft');
	/** Inputs are inert while a send, take-back or edit request runs, so nothing typed then is lost. */
	const inert = $derived(!editable || busy);
	const lesson = $derived(lessons[current]);

	const builder = createBuilder({
		save: saveCourse,
		read: () => ({ id: course?.id ?? '', title, summary, lessons }),
		apply: (next) => (lessons = next),
		onState: (state) => (saveState = state)
	});
	const changed = () => {
		notice = null;
		// The checks were for the outline as it was; ask again.
		sending = null;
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
				// The author seeing their course reads its events (comments, approval, changes asked).
				if (loaded.mine) replies.readCourse(loaded.id);
				// Only the book's title: if the books can't be read, the id stands in for it.
				if (loaded.follows_book) getBooks().then((list) => (books = list)).catch(() => {});
				adopt(loaded);
				const back = lessonIndexById(lessons, page.url.searchParams.get('lesson'));
				if (back !== null) current = back;
				view = back !== null || lessons.length === 1 ? 'lesson' : 'outline';
			})
			.catch((error) => (failure = error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.'));
	});

	/** Shows a course as the server has it (after loading, taking it back, or editing an approved one). */
	function adopt(loaded: Course) {
		builder.cancel();
		course = loaded;
		title = loaded.title;
		summary = loaded.summary;
		lessons = toEditorLessons(loaded);
		builder.reset();
		saveState = { kind: 'idle' };
	}

	const problem = (error: unknown) =>
		error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.';

	/** Opens the panel: what is on screen is saved first, then the checks run on the saved outline. */
	async function openSend() {
		if (!course || busy) return;
		busy = true;
		reviewError = null;
		try {
			if (!(await builder.flush())) {
				reviewError = "Your latest changes couldn't be saved yet, so nothing was sent. Fix that first.";
				return;
			}
			sending = { result: await getCourseChecks(course.id) };
			ownWords = false;
		} catch (error) {
			reviewError = problem(error);
		} finally {
			busy = false;
		}
	}

	async function send() {
		if (!course || busy) return;
		busy = true;
		reviewError = null;
		try {
			// The outline that is submitted is the one on screen: save it, and don't submit if that fails.
			if (!(await builder.flush())) {
				reviewError = "Your latest changes couldn't be saved yet, so nothing was sent.";
				return;
			}
			adopt(await submitCourse(course.id, true));
			sending = null;
			notice = null;
		} catch (error) {
			// The Worker refuses with the checks it ran: show those.
			if (error instanceof ApiError && error.status === 409 && Array.isArray(error.body?.checks)) {
				sending = { result: error.body as unknown as CourseChecks };
				reviewError = "This course doesn't pass its checks yet.";
			} else reviewError = problem(error);
		} finally {
			busy = false;
		}
	}

	async function takeBack() {
		if (!course || busy) return;
		busy = true;
		reviewError = null;
		try {
			adopt(await unsubmitCourse(course.id));
		} catch (error) {
			reviewError = problem(error);
		} finally {
			busy = false;
		}
	}

	async function editApproved() {
		if (!course || busy) return;
		busy = true;
		reviewError = null;
		try {
			adopt(await editApprovedCourse(course.id));
			confirmingEdit = false;
		} catch (error) {
			reviewError = problem(error);
		} finally {
			busy = false;
		}
	}

	/** Only the comments come from the answer: the outline on screen may be ahead of the server. */
	async function comment(body: string, lesson?: string) {
		if (!course) return;
		try {
			const { comments } = await commentOnCourse(course.id, body, lesson);
			course = { ...course, comments };
		} catch (error) {
			throw new Error(problem(error));
		}
	}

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

	/** Save first, then go: the add and propose pages find this lesson (a new one has no id until saved), and the
	 * Worker replaces the whole outline on a save, so a late save would drop what the next page adds. */
	async function leaveAfterSave(event: MouseEvent, where: 'lesson' | 'panel', to: (lessonId: string) => string) {
		event.preventDefault();
		notice = addBlocker(title, lesson);
		leaveNote = null;
		if (notice) return;
		const went = await goAfterSave({
			flush: () => builder.flush(),
			lessonId: () => lessons[current]?.id,
			go: async (id) => {
				leaving = true;
				await goto(to(id));
			}
		});
		if (!went) leaveNote = { where, text: LEAVE_REFUSED };
	}
	const addItems = (event: MouseEvent) => leaveAfterSave(event, 'lesson', (id) => `/courses/add?id=${course?.id}&lesson=${id}`);
	/** The panel's "Propose a new grammar point" link (its address already carries the search text). */
	const proposeFromPanel = (href: string, event: MouseEvent) =>
		leaveAfterSave(event, 'panel', (id) => proposeHref(course?.id ?? '', id, new URL(href, 'https://x.invalid').searchParams.get('pattern') ?? ''));
	const proposeFor = (pattern: string) => proposeHref(course?.id ?? '', lesson?.id ?? '', pattern);

	/** "Withdraw the proposal": withdraws it, takes the item out of the lesson and saves. */
	const withdrawItem = singleFlight(async (item: CourseItem) => {
		const target = lessons[current];
		if (!target || busy) return;
		notice = null;
		try {
			const result = await withdrawProposal({
				item,
				withdraw: () => withdrawSuggestion(item.proposal!.id),
				items: () => target.items,
				set: (items) => {
					target.items = items;
					changed();
				},
				save: () => builder.flush()
			});
			if (result === 'kept') notice = "The proposal is withdrawn, but it couldn't be removed from the lesson yet. Try again, or press × on it.";
		} catch (error) {
			notice = problem(error);
		}
	});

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
				{#if !sending}<button type="button" class="primary" disabled={busy} onclick={openSend}>Send for review</button>{/if}
			</div>
		{:else if course.mine && course.status === 'in_review'}
			<div class="actions">
				<button type="button" disabled={busy} onclick={takeBack}>Take back to edit</button>
			</div>
		{:else if course.mine && course.status === 'approved'}
			<div class="actions">
				<button type="button" aria-expanded={confirmingEdit} disabled={busy} onclick={() => (confirmingEdit = true)}>Edit</button>
			</div>
		{/if}
	</header>

	{#if saveState.kind === 'error'}
		<ErrorLine message={saveState.message} />
		{#if saveState.retryable !== false}<button type="button" class="small retry" onclick={() => builder.retry()}>Try again</button>{/if}
	{/if}
	<ErrorLine message={notice} />
	<ErrorLine message={sending ? null : reviewError} />
	{#if editable && course.approved}<p class="since" role="status">{sinceApprovalNote(course.exported_at)}</p>{/if}
	{#if sending}
		<SendForReview
			result={sending.result}
			lessons={lessons.flatMap((l) => (l.id ? [{ id: l.id, title: l.title }] : []))}
			bind:ownWords
			{busy}
			error={reviewError}
			onsend={send}
			oncancel={() => ((sending = null), (reviewError = null))}
		/>
	{/if}
	{#if confirmingEdit}
		<section class="confirm" aria-label="Edit this approved course">
			<p>{editApprovedConfirm(course.exported_at)}</p>
			<div class="buttons">
				<button type="button" class="primary" disabled={busy} onclick={editApproved}>Edit this course</button>
				<button type="button" disabled={busy} onclick={() => ((confirmingEdit = false), (reviewError = null))}>Cancel</button>
			</div>
		</section>
	{/if}
	{#if droppedLine}<p class="dropped" role="status">{droppedLine}</p>{/if}

	{#if !editable}
		<p class="readonly">
			{#if course.mine && course.status === 'in_review'}
				This course is in review. A teacher or Martin approves it, and can ask you for changes. Take it back to edit it yourself.
			{:else if course.mine && course.status === 'approved'}
				This course is approved. Press Edit to change it.
			{:else}
				This course is {courseStatusLabel(course).toLowerCase()}. Only a draft of your own can be edited.
			{/if}
		</p>
		{#if summary}<p class="summary"><Japanese text={summary} {readings} prose /></p>{/if}
	{:else if details}
		<section class="details" aria-label="Course details">
			<label class="field"><span class="label">Course title</span><input type="text" bind:value={title} oninput={changed} maxlength={MAX_TEXT} readonly={busy} /></label>
			<label class="field">
				<span class="label">Summary</span>
				<textarea rows="3" bind:value={summary} oninput={changed} maxlength={MAX_TEXT} readonly={busy}></textarea>
			</label>
		</section>
	{/if}

	<CourseComments {course} {lessons} {readings} onsend={comment} />

	<div class="layout">
		<div class={['outline-col', { hidden: view === 'lesson' }]}>
			<LessonOutline {lessons} {current} readonly={inert} {readings} textbook={bookTitle} onselect={select} onadd={addLesson} />
		</div>
		<div class={['lesson-col', { hidden: view === 'outline' }]}>
			{#if lesson}
				{#key lesson.key}
				<LessonEditor
					bind:lesson={lessons[current]}
					index={current}
					total={lessons.length}
					{readings}
					readonly={inert}
					{addHref}
					textbook={bookTitle}
					onchange={changed}
					onremove={removeLesson}
					onmove={moveLesson}
					onadd={addItems}
					addNote={leaveNote?.where === 'lesson' ? leaveNote.text : null}
					onwithdraw={withdrawItem}
					onback={() => (view = 'outline')}
				/>
				{/key}
			{:else}
				<p class="empty">This course has no lessons yet.{editable ? ' Add one to begin.' : ''}</p>
			{/if}
		</div>
		<!-- The "Add from the data" panel: wide screens only (the phone uses /courses/add); empty, it takes no space. -->
		<aside class="data-panel" id="add-from-data-slot">
			{#if !inert && lesson}
				<AddFromData inLesson={lesson.items} {readings} onadd={addFromPanel} proposeHref={proposeFor} onpropose={proposeFromPanel} blocked={leaveNote?.where === 'panel' ? leaveNote.text : null} />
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

	.since {
		margin: 0 0 1rem;
		color: var(--muted);
	}

	.confirm {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		margin-bottom: 1rem;
		padding: 1rem;
		border-radius: var(--radius);
		background: var(--well);
	}

	.confirm p {
		margin: 0;
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: 0.75rem;
	}

	.buttons button,
	.actions button {
		min-height: 44px;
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
