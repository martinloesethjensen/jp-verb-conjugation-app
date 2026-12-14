<script lang="ts">
	// Propose a new grammar point from a lesson. The address is /courses/propose?id=…&lesson=…&pattern=…, read in
	// the browser. Only the author of a draft may use it: the proposal goes into the lesson.
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { ApiError, getCourse, type Course, type Field } from '#lib/api.ts';
	import { courseHref, proposeBlocked } from '#lib/courses.ts';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import ProposeLesson from '#lib/ProposeLesson.svelte';
	import { loadReference } from '#lib/reference.ts';

	let course = $state<Course | null>(null);
	let failure = $state<string | null>(null);
	let fields = $state<Field[] | null>(null);
	let readings = $state<Record<string, string>>({});
	let forms = $state<Record<string, string>>({});
	let lessonId = $state('');
	let pattern = $state('');

	const blocked = $derived(course ? proposeBlocked(course) : null);
	const backHref = $derived(course ? `/courses/edit?id=${course.id}&lesson=${lessonId}` : '/courses');

	onMount(() => {
		const id = page.url.searchParams.get('id');
		const wanted = page.url.searchParams.get('lesson');
		if (!id || !wanted) {
			failure = 'This link is missing which lesson to propose into.';
			return;
		}
		lessonId = wanted;
		pattern = page.url.searchParams.get('pattern') ?? '';
		loadReference().then((reference) => {
			readings = reference.readings;
			forms = reference.forms;
			fields = reference.add_fields['grammar/entry'] ?? [];
		});
		getCourse(id)
			.then((loaded) => (course = loaded))
			.catch((error) => (failure = error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.'));
	});
</script>

<svelte:head>
	<title>Propose a grammar point · Kotoba Table review</title>
</svelte:head>

<ErrorLine message={failure} />

{#if failure && !course}
	<a class="back" href="/courses">← Back to courses</a>
{:else if course && blocked}
	<p class="notice" role="status">{blocked}</p>
	<a class="back" href={courseHref(course)}>← Back to the course</a>
{:else if course && fields !== null}
	{#if !fields.length}
		<p class="notice">Martin hasn't loaded the grammar data yet.</p>
		<a class="back" href={backHref}>← Back to the lesson</a>
	{:else}
		<ProposeLesson {course} {lessonId} {fields} {readings} {forms} {pattern} oncancel={() => goto(backHref)} />
	{/if}
{:else if !failure}
	<p class="notice">Loading…</p>
{/if}

<style>
	.back {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		color: var(--muted);
	}

	.notice {
		max-width: 34rem;
		padding: 0.75rem 1rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}
</style>
