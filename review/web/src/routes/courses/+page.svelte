<script lang="ts">
	// Courses: yours, the ones waiting for a teacher, the ones in the app, and three ways to start one.
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import {
		ApiError,
		createCourse,
		getBooks,
		getCourse,
		getCourses,
		type Book,
		type CourseStart,
		type CourseSummary
	} from '#lib/api.ts';
	import CourseCard from '#lib/CourseCard.svelte';
	import { copyCreditLine } from '#lib/courses.ts';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import { decidesAll } from '#lib/roles.ts';
	import { getSession } from '#lib/session.ts';

	const { me } = getSession();

	let courses = $state<CourseSummary[] | null>(null);
	let failure = $state<string | null>(null);
	// Lessons with at least one item, per course, read once for the courses you can edit.
	let filled = $state<Record<string, number>>({});

	const message = (error: unknown) =>
		error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.';

	onMount(() => {
		getCourses()
			.then((list) => {
				courses = list;
				for (const course of list.filter((c) => c.mine && c.status !== 'approved')) {
					getCourse(course.id)
						.then((full) => (filled[course.id] = full.lessons.filter((l) => l.items.length > 0).length))
						.catch(() => {});
				}
			})
			.catch((error) => (failure = message(error)));
	});

	const mine = $derived((courses ?? []).filter((c) => c.mine && c.status !== 'withdrawn'));
	const waiting = $derived(
		decidesAll(me().role) ? (courses ?? []).filter((c) => c.status === 'in_review' && !c.mine) : []
	);
	const inTheApp = $derived((courses ?? []).filter((c) => c.status === 'approved'));

	// Start a course.
	type Way = 'scratch' | 'textbook' | 'copy';
	let way = $state<Way | null>(null);
	let title = $state('');
	let books = $state<Book[] | null>(null);
	let book = $state('');
	let source = $state('');
	let starting = $state(false);
	let startFailure = $state<string | null>(null);

	const copyable = $derived(inTheApp);
	const sourceCourse = $derived(copyable.find((c) => c.id === source));

	async function choose(next: Way) {
		way = next;
		startFailure = null;
		if (next === 'textbook' && !books) {
			try {
				books = await getBooks();
				book = books[0]?.id ?? '';
			} catch (error) {
				startFailure = message(error);
			}
		}
		if (next === 'copy' && !source) source = copyable[0]?.id ?? '';
	}

	const ready = $derived(
		way === 'scratch' ? title.trim() !== '' : way === 'textbook' ? book !== '' : way === 'copy' ? source !== '' : false
	);

	async function start(event: SubmitEvent) {
		event.preventDefault();
		if (!way || !ready || starting) return;
		const name = title.trim();
		const request: CourseStart =
			way === 'scratch'
				? { start: 'scratch', title: name }
				: way === 'textbook'
					? { start: 'textbook', book, ...(name ? { title: name } : {}) }
					: { start: 'copy', from: source, ...(name ? { title: name } : {}) };
		starting = true;
		startFailure = null;
		try {
			const created = await createCourse(request);
			await goto(`/courses/edit?id=${created.id}`);
		} catch (error) {
			startFailure = message(error);
			starting = false;
		}
	}

	const ways: { way: Way; label: string; line: string }[] = [
		{ way: 'scratch', label: 'From scratch', line: 'Name your lessons and pick what goes in each.' },
		{
			way: 'textbook',
			label: 'Follow a textbook',
			line: "Lessons numbered like a book your students use. Store lesson numbers only, never the book's text or examples."
		},
		{
			way: 'copy',
			label: 'Copy a course',
			line: 'Start from a course in the app and make it yours. The original author is credited.'
		}
	];
</script>

<svelte:head>
	<title>Courses · Kotoba Table review</title>
</svelte:head>

<header class="top">
	<div>
		<h1>Courses</h1>
		<p class="quiet">
			Put the app's verbs, words, grammar and counters into lessons. Once a teacher approves a course, learners can
			pick it in the app, next to Genki.
		</p>
	</div>
	<a class="new" href="#start">New course</a>
</header>

<ErrorLine message={failure} />

{#if courses}
	<div class="stack">
		<section aria-labelledby="mine-heading">
			<div class="head"><h2 id="mine-heading">Your courses</h2></div>
			{#if mine.length}
				<ul>
					{#each mine as course (course.id)}<CourseCard {course} filled={filled[course.id]} />{/each}
				</ul>
			{:else}
				<p class="none">You haven't started a course yet. Start one below.</p>
			{/if}
		</section>

		{#if waiting.length}
			<section aria-labelledby="waiting-heading">
				<div class="head"><h2 id="waiting-heading">Waiting for a teacher</h2></div>
				<ul>
					{#each waiting as course (course.id)}<CourseCard {course} />{/each}
				</ul>
			</section>
		{/if}

		<section aria-labelledby="app-heading">
			<div class="head"><h2 id="app-heading">In the app</h2></div>
			<ul>
				<li class="genki">
					<span class="tag textbook">Textbook lessons</span>
					<span class="name">Genki I and II</span>
					<span class="quiet">Grammar by Genki lesson number, 1 to 23. Lesson numbers only, no book content.</span>
					<span class="meta">By Martin · 23 lessons · Grammar</span>
				</li>
				{#each inTheApp as course (course.id)}<CourseCard {course} />{/each}
			</ul>
		</section>
	</div>
{:else if !failure}
	<p class="quiet">Loading…</p>
{/if}

<section id="start" class="start" aria-labelledby="start-heading">
	<h2 id="start-heading">Start a course</h2>
	<p class="reassure">
		You can change everything later. Nothing reaches the app until another teacher or Martin approves it.
	</p>
	<div class="ways">
		{#each ways as option (option.way)}
			<button
				type="button"
				class={['way', { on: way === option.way }]}
				aria-pressed={way === option.way}
				onclick={() => choose(option.way)}
			>
				<span class="way-label">{option.label}</span>
				<span class="way-line">{option.line}</span>
			</button>
		{/each}
	</div>

	{#if way}
		<form onsubmit={start}>
			{#if way === 'textbook'}
				<label>
					Book
					<select bind:value={book} disabled={!books}>
						{#each books ?? [] as b (b.id)}<option value={b.id}>{b.title}, {b.edition}</option>{/each}
					</select>
				</label>
			{/if}
			{#if way === 'copy'}
				{#if copyable.length}
					<label>
						Course to copy
						<select bind:value={source}>
							{#each copyable as c (c.id)}<option value={c.id}>{c.title} by {c.author_name}</option>{/each}
						</select>
					</label>
					{#if sourceCourse}
						<p class="quiet">{copyCreditLine({ title: sourceCourse.title, author: { name: sourceCourse.author_name, role: 'teacher' } })}</p>
					{/if}
				{:else}
					<p class="quiet">No course is in the app yet, so there is nothing to copy.</p>
				{/if}
			{/if}
			<label>
				{way === 'scratch' ? 'Title' : 'Title (optional)'}
				<input bind:value={title} maxlength="120" autocomplete="off" />
			</label>
			<button type="submit" class="primary" disabled={!ready || starting}>
				{starting ? 'Starting…' : 'Start course'}
			</button>
		</form>
	{/if}
	<ErrorLine message={startFailure} />
</section>

<style>
	.top {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 1.5rem;
		margin-top: 1.5rem;
	}

	h1 {
		margin: 0 0 0.25rem;
		font-size: 34px;
	}

	.quiet {
		margin: 0;
		color: var(--muted);
	}

	.new {
		flex: none;
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		padding: 0 1.3rem;
		border-radius: 999px;
		background: var(--ink);
		color: var(--card);
		font-weight: 500;
		text-decoration: none;
	}

	.stack {
		display: grid;
		gap: 1.25rem;
		margin-top: 1.5rem;
	}

	section {
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	.head {
		padding: 1rem 1.25rem 0.25rem;
	}

	h2 {
		margin: 0;
		font-size: 1.15rem;
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	ul > :global(li + li) {
		border-top: 1px solid var(--rule);
	}

	.none {
		margin: 0;
		padding: 0.75rem 1.25rem 1rem;
		color: var(--muted);
	}

	.genki {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.35rem;
		padding: 1rem 1.25rem;
	}

	.tag {
		padding: 0.05rem 0.6rem;
		border: 1px solid var(--rule);
		border-radius: 999px;
		font-size: 0.8rem;
		color: var(--muted);
	}

	.name {
		font-size: 1.1rem;
		font-weight: 700;
	}

	.meta {
		font-size: 0.9rem;
		color: var(--muted);
	}

	.start {
		margin: 1.5rem 0;
		padding: 1.25rem;
		background: var(--green-soft);
		border-color: var(--green);
		scroll-margin-top: 1rem;
	}

	.reassure {
		margin: 0.25rem 0 1rem;
	}

	.ways {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 0.75rem;
	}

	.way {
		flex-direction: column;
		align-items: flex-start;
		justify-content: flex-start;
		gap: 0.35rem;
		padding: 0.9rem 1rem;
		border-radius: var(--radius-input);
		text-align: left;
	}

	.way.on {
		background: var(--ink);
		color: var(--card);
	}

	.way-label {
		font-weight: 700;
	}

	.way-line {
		font-size: 0.9rem;
		font-weight: 400;
	}

	form {
		display: grid;
		gap: 0.75rem;
		max-width: 28rem;
		margin-top: 1rem;
	}

	label {
		display: grid;
		gap: 0.25rem;
		font-weight: 500;
	}

	@media (max-width: 720px) {
		h1 {
			font-size: 1.65rem;
		}

		.top {
			flex-direction: column;
		}

		.ways {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
