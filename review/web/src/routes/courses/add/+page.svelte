<script lang="ts">
	// Add to a lesson (the phone's way in; also works wide). The address is /courses/add?id=…&lesson=…, read in the
	// browser. Adding or removing saves through the same builder as the course page, and leaving saves first.
	import { beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { ApiError, getCourse, saveCourse, type Course, type CourseItem } from '#lib/api.ts';
	import AddFromData from '#lib/AddFromData.svelte';
	import { createBuilder, goAfterSave, LEAVE_REFUSED, proposeHref, toEditorLessons, toggleInLesson, type EditorLesson, type SaveState } from '#lib/courses.ts';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import Japanese from '#lib/Japanese.svelte';
	import { loadReference } from '#lib/reference.ts';

	let course = $state<Course | null>(null);
	let failure = $state<string | null>(null);
	let readings = $state<Record<string, string>>({});
	let lessons = $state<EditorLesson[]>([]);
	let lessonId = $state('');
	let saveState = $state<SaveState>({ kind: 'idle' });
	let leaving = false;
	let finishing = false;
	let leaveNote = $state<string | null>(null);

	const index = $derived(lessons.findIndex((l) => l.id === lessonId));
	const lesson = $derived(index >= 0 ? lessons[index] : undefined);
	const editable = $derived(course !== null && course.mine && course.status === 'draft');
	const backHref = $derived(`/courses/edit?id=${course?.id ?? ''}${lesson ? `&lesson=${lessonId}` : ''}`);

	const builder = createBuilder({
		save: saveCourse,
		read: () => ({ id: course?.id ?? '', title: course?.title ?? '', summary: course?.summary ?? '', lessons }),
		apply: (next) => (lessons = next),
		onState: (state) => (saveState = state)
	});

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
		const wanted = page.url.searchParams.get('lesson');
		if (!id || !wanted) {
			failure = 'This link is missing which lesson to add to.';
			return;
		}
		loadReference().then((reference) => (readings = reference.readings));
		getCourse(id)
			.then((loaded) => {
				course = loaded;
				lessons = toEditorLessons(loaded);
				lessonId = wanted;
				builder.reset();
				if (!lessons.some((l) => l.id === wanted)) failure = "That lesson isn't in this course any more.";
			})
			.catch((error) => (failure = error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.'));
	});

	const set = (items: CourseItem[]) => {
		const target = lessons[index];
		if (!target) return;
		target.items = items;
		builder.changed();
	};
	const toggle = (item: CourseItem) => lesson && set(toggleInLesson(lesson.items, item));

	/** "Propose a new grammar point": what is waiting is saved first (the Worker replaces the whole outline on a
	 * save), and the page stays if that fails. */
	async function propose(href: string, event: MouseEvent) {
		event.preventDefault();
		if (finishing) return;
		finishing = true;
		leaveNote = null;
		const went = await goAfterSave({
			flush: () => builder.flush(),
			lessonId: () => lessons[index]?.id,
			go: async () => {
				leaving = true;
				await goto(href);
			}
		});
		if (!went) leaveNote = LEAVE_REFUSED;
		finishing = false;
	}

	async function done() {
		if (finishing) return;
		finishing = true;
		const saved = await builder.flush();
		if (saved || confirm("Your latest changes haven't been saved. Leave anyway?")) {
			leaving = true;
			await goto(backHref);
		}
		finishing = false;
	}
</script>

<svelte:head>
	<title>Add to a lesson · Kotoba Table review</title>
</svelte:head>

<ErrorLine message={failure} />

{#if course}
	<a class="back" href={backHref}>← Back to the course</a>
{/if}

{#if course && lesson}
	<header>
		<h1>Add to lesson {index + 1}</h1>
		<p class="title"><Japanese text={lesson.title} {readings} prose /></p>
	</header>

	{#if !editable}
		<p class="muted">Only a draft of your own can be edited.</p>
	{:else}
		{#if saveState.kind === 'error'}
			<ErrorLine message={saveState.message} />
			{#if saveState.retryable !== false}<button type="button" class="small" onclick={() => builder.retry()}>Try again</button>{/if}
		{/if}
		<AddFromData
			inLesson={lesson.items}
			{readings}
			toggle
			onadd={toggle}
			onremove={toggle}
			proposeHref={(pattern) => proposeHref(course?.id ?? '', lessonId, pattern)}
			onpropose={propose}
			blocked={leaveNote}
		/>
		<div class="addbar">
			<p class="count" role="status">
				{lesson.items.length} {lesson.items.length === 1 ? 'item' : 'items'} in this lesson
			</p>
			{#if saveState.kind === 'saving'}<span class="saving">Saving…</span>{/if}
			<button type="button" class="done" onclick={done}>Done</button>
		</div>
	{/if}
{/if}

<style>
	.back {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		color: var(--muted);
	}

	header {
		margin-bottom: 1rem;
	}

	h1 {
		margin: 0;
	}

	.title {
		margin: 0.25rem 0 0;
		color: var(--muted);
		overflow-wrap: anywhere;
	}

	.muted {
		color: var(--muted);
	}

	/* Pinned to the bottom; the page keeps room under its content so nothing hides behind it. */
	.addbar {
		position: fixed;
		inset: auto 0 0 0;
		z-index: 5;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		box-sizing: border-box;
		min-height: 48px;
		padding: 0.5rem 16px calc(0.5rem + env(safe-area-inset-bottom));
		border-top: 1px solid var(--rule);
		background: var(--card);
	}

	.count {
		margin: 0;
		font-weight: 500;
	}

	.saving {
		color: var(--muted);
	}

	.done {
		min-height: 48px;
		padding: 0 1.5rem;
		border: 1px solid var(--ink);
		border-radius: 999px;
		background: var(--ink);
		color: var(--card);
		font-weight: 500;
	}

	:global(main:has(.addbar)) {
		padding-bottom: 5rem;
	}
</style>
