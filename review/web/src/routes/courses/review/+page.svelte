<script lang="ts">
	// A course in review, or an approved one, for anyone but its author to read: the steps it goes through, the
	// approval checks, each lesson with its items and comments, and (for a teacher or the owner who isn't the
	// author) Approve and Ask for changes. The address is /courses/review?id=…, read in the browser.
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		ApiError,
		approveCourse,
		askForChanges,
		commentOnCourse,
		getCourse,
		getCourseChecks,
		type Course,
		type CourseChecks as Checks
	} from '#lib/api.ts';
	import CourseChecks from '#lib/CourseChecks.svelte';
	import CourseDecision from '#lib/CourseDecision.svelte';
	import CourseThread from '#lib/CourseThread.svelte';
	import { decisionProblem, ownWordsLine, reviewMetaLine, reviewSteps, showsGone, STEP_NOTES } from '#lib/courses.ts';
	import { shortDate } from '#lib/dates.ts';
	import ErrorLine from '#lib/ErrorLine.svelte';
	import Japanese from '#lib/Japanese.svelte';
	import ProposalPill from '#lib/ProposalPill.svelte';
	import { loadReference } from '#lib/reference.ts';
	import { replies } from '#lib/replies.svelte.ts';
	import { decidesAll } from '#lib/roles.ts';
	import { getSession } from '#lib/session.ts';

	const { me } = getSession();

	let course = $state<Course | null>(null);
	let checks = $state<Checks | null>(null);
	let failure = $state<string | null>(null);
	let readings = $state<Record<string, string>>({});
	let outcome = $state<string | null>(null);
	let stale = $state(false);
	let decisionFailure = $state<string | null>(null);
	let busy = $state(false);

	const message = (error: unknown) =>
		error instanceof ApiError ? error.message : 'Something went wrong. Try again in a minute.';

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
				// Looking at the course reads its events, so the bell clears.
				replies.readCourse(id);
				if (loaded.status === 'in_review' || loaded.status === 'approved') {
					getCourseChecks(id).then((result) => (checks = result)).catch(() => {});
				}
			})
			.catch((error) => (failure = message(error)));
	});

	const steps = $derived(course ? reviewSteps(course) : []);
	const commentable = $derived(course !== null && (course.status === 'in_review' || course.status === 'approved'));
	const lessonList = $derived(course?.lessons.map((l) => ({ id: l.id, title: l.title })) ?? []);

	const lessonIds = $derived(lessonList.map((l) => l.id));

	/** Runs a decision. What a refusal means is `decisionProblem`'s to say. */
	async function decide(run: () => Promise<void>) {
		busy = true;
		decisionFailure = null;
		stale = false;
		try {
			await run();
		} catch (error) {
			if (error instanceof ApiError) {
				const problem = decisionProblem(error);
				stale = problem.stale;
				decisionFailure = problem.failure;
				if (problem.checks) checks = problem.checks;
			} else decisionFailure = message(error);
		} finally {
			busy = false;
		}
	}

	const approve = () =>
		decide(async () => {
			if (!course) return;
			course = await approveCourse(course.id, course.updated_at);
			outcome = 'Approved. It goes out with the next signed data release.';
		});

	const changes = (text: string) =>
		decide(async () => {
			if (!course) return;
			await askForChanges(course.id, course.updated_at, text);
			const sent = { id: -1, lesson_id: null, kind: 'changes' as const, author_name: me().display_name, mine: true, body: text, created_at: new Date().toISOString() };
			course = { ...course, status: 'draft', comments: [...course.comments, sent] };
			outcome = `Sent back to ${course.author_name} with your comment. It is a draft again.`;
		});

	async function comment(body: string, lesson?: string) {
		if (!course) return;
		try {
			course = await commentOnCourse(course.id, body, lesson);
		} catch (error) {
			throw new Error(message(error));
		}
	}
</script>

<svelte:head>
	<title>{course ? `${course.title} · ` : ''}Course review · Kotoba Table review</title>
</svelte:head>

<a class="back" href="/courses">← Courses</a>

<ErrorLine message={failure} />

{#if course}
	<header>
		<h1><Japanese text={course.title} {readings} prose /></h1>
		<p class="meta">{reviewMetaLine(course, (d) => shortDate(d))}</p>
		{#if course.summary}<p class="summary"><Japanese text={course.summary} {readings} prose /></p>{/if}
	</header>

	<ol class="steps" aria-label="Where this course is">
		{#each steps as step (step.label)}
			<li class={step.state} aria-current={step.state === 'current' ? 'step' : undefined}>
				<span class="dot" aria-hidden="true">{step.state === 'done' ? '✓' : ''}</span>
				<span class="label">{step.label}</span>
				{#if STEP_NOTES[step.label]}<span class="note">{STEP_NOTES[step.label]}</span>{/if}
			</li>
		{/each}
	</ol>

	{#if course.status === 'draft' || course.status === 'withdrawn'}
		<p class="notice">
			{course.status === 'withdrawn' ? 'This course was withdrawn.' : 'This course is a draft.'}
			{#if course.mine}<a href="/courses/edit?id={course.id}">Open it in the builder</a>{/if}
		</p>
	{/if}

	<div class="stack">
		{#if checks}
			<section aria-labelledby="checks-heading">
				<h2 id="checks-heading">Checks</h2>
				<CourseChecks
					result={checks}
					lessons={lessonList}
					confirmation={ownWordsLine(course.author_name, course.own_words_at)}
				/>
			</section>
		{/if}

		<section aria-labelledby="lessons-heading">
			<h2 id="lessons-heading">Lessons</h2>
			{#if course.lessons.length}
				<ol class="lessons">
					{#each course.lessons as lesson, i (lesson.id)}
						<li>
							<h3><span class="number">{i + 1}</span> <Japanese text={lesson.title} {readings} prose /></h3>
							{#if lesson.goal}<p class="goal"><Japanese text={lesson.goal} {readings} prose /></p>{/if}
							{#if lesson.note}<p class="goal"><Japanese text={lesson.note} {readings} prose /></p>{/if}
							<p class="count">{lesson.items.length} {lesson.items.length === 1 ? 'item' : 'items'}</p>
							{#if lesson.items.length}
								<ul class="chips">
									{#each lesson.items as item (`${item.dataset}/${item.kind}/${item.item_id}`)}
										<li class={['chip', { gone: showsGone(item) }]}>
											<Japanese text={item.title} {readings} />
											{#if showsGone(item)}<span class="gone-note">No longer in the data</span>{/if}
											<ProposalPill {item} />
											{#if !item.loaded && item.proposal?.status === 'open' && decidesAll(me().role)}
												<a class="inbox-link" href="/inbox">Open it in the inbox</a>
											{/if}
										</li>
									{/each}
								</ul>
							{/if}
							<CourseThread
								comments={course.comments}
								lessonId={lesson.id}
								{lessonIds}
								{readings}
								canComment={commentable}
								label="Comment on this lesson"
								onsend={(text) => comment(text, lesson.id)}
							/>
						</li>
					{/each}
				</ol>
			{:else}
				<p class="quiet">This course has no lessons yet.</p>
			{/if}
		</section>

		<section aria-labelledby="comments-heading">
			<h2 id="comments-heading">Comments on the course</h2>
			<CourseThread comments={course.comments} {lessonIds} {readings} canComment={commentable} onsend={(text) => comment(text)} />
		</section>

		{#if commentable || outcome}
			<CourseDecision
				{course}
				decides={decidesAll(me().role)}
				checksOk={checks?.ok ?? true}
				{outcome}
				{stale}
				failure={decisionFailure}
				{busy}
				onapprove={approve}
				onchanges={changes}
			/>
		{/if}
	</div>
{:else if !failure}
	<p class="quiet">Loading…</p>
{/if}

<style>
	.back {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		color: var(--muted);
	}

	h1 {
		margin: 0 0 0.25rem;
		font-size: 34px;
		overflow-wrap: anywhere;
	}

	.meta,
	.summary,
	.quiet,
	.goal,
	.count {
		margin: 0;
		color: var(--muted);
	}

	.summary {
		margin-top: 0.5rem;
	}

	.steps {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 0.5rem;
		margin: 1.25rem 0;
		padding: 0;
		list-style: none;
	}

	.steps li {
		display: grid;
		gap: 0.15rem;
		padding-top: 0.6rem;
		border-top: 3px solid var(--rule);
		color: var(--muted);
	}

	.steps li.done,
	.steps li.current {
		border-top-color: var(--ink);
		color: var(--ink);
	}

	.dot {
		min-height: 1rem;
		font-weight: 700;
	}

	.label {
		font-weight: 700;
	}

	.steps li.todo .label {
		font-weight: 400;
	}

	.note {
		font-size: 0.85rem;
		color: var(--muted);
	}

	.notice {
		margin: 0 0 1rem;
		padding: 0.75rem 1rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	.stack {
		display: grid;
		gap: 1.25rem;
		margin-bottom: 1.5rem;
	}

	.stack > section {
		padding: 1.25rem;
		background: var(--card);
		border: 1px solid var(--rule);
		border-radius: var(--radius);
	}

	h2 {
		margin: 0 0 0.75rem;
		font-size: 1.15rem;
	}

	h3 {
		display: flex;
		gap: 0.5rem;
		align-items: baseline;
		margin: 0;
		font-size: 1.05rem;
		overflow-wrap: anywhere;
	}

	.number {
		color: var(--muted);
	}

	.lessons,
	.chips {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.lessons {
		display: grid;
		gap: 1.25rem;
	}

	.lessons > li {
		display: grid;
		gap: 0.4rem;
		padding-top: 1rem;
		border-top: 1px solid var(--rule);
	}

	.lessons > li:first-child {
		padding-top: 0;
		border-top: 0;
	}

	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
	}

	.chip {
		display: inline-flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		align-items: center;
		padding: 0.25rem 0.7rem;
		border: 1px solid var(--ink);
		border-radius: 1.2rem;
		overflow-wrap: anywhere;
	}

	.chip.gone {
		border-style: dashed;
		border-color: var(--muted);
		color: var(--muted);
	}

	.gone-note {
		font-size: 0.8rem;
	}

	.inbox-link {
		display: inline-flex;
		align-items: center;
		min-height: 44px;
		font-size: 0.9rem;
	}

	@media (max-width: 720px) {
		h1 {
			font-size: 1.65rem;
		}

		.steps {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.stack > section {
			padding: 1rem;
		}
	}
</style>
