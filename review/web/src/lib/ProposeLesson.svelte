<script lang="ts">
	// Propose a new grammar point from a lesson: the course and lesson at the top, what the lesson holds beside the
	// form (above it on a phone), the suggest form, and after sending the confirmation. The page loads the course.
	import {
		getCourse,
		proposeGrammar,
		saveCourse,
		withdrawSuggestion,
		type Course,
		type CourseItem,
		type Field
	} from './api.ts';
	import { itemOfProposal, lessonItems, markWithdrawn, outlineWithout } from './courses.ts';
	import ErrorLine from './ErrorLine.svelte';
	import Japanese from './Japanese.svelte';
	import ProposalPill from './ProposalPill.svelte';
	import ProposalSent from './ProposalSent.svelte';
	import SuggestForm from './SuggestForm.svelte';

	let {
		course,
		lessonId,
		fields,
		readings,
		forms,
		pattern = '',
		oncancel = () => {}
	}: {
		course: Course;
		lessonId: string;
		/** `reference.add_fields["grammar/entry"]`: what a new grammar point is made of. */
		fields: Field[];
		readings: Record<string, string>;
		forms: Record<string, string>;
		/** The search text the author came with: the point's starting title. */
		pattern?: string;
		oncancel?: () => void;
	} = $props();

	/** `item` is null when the answer didn't show the proposal's item: then there is nothing safe to take out. */
	type Sent = { pattern: string; proposal: number; item: { dataset: string; kind: string; item_id: string } | null; furigana: Record<string, string> };
	let sent = $state<Sent | null>(null);
	/** The lesson's items as the last answer had them, so the list beside the form follows what was sent or withdrawn. */
	let items = $state<CourseItem[] | null>(null);
	let withdrawState = $state<'idle' | 'kept' | 'removed'>('idle');
	let withdrawBusy = $state(false);
	let withdrawFailure = $state<string | null>(null);

	const at = $derived(course.lessons.findIndex((l) => l.id === lessonId));
	const lesson = $derived(at >= 0 ? course.lessons[at] : undefined);
	const shown = $derived(items ?? lessonItems(course, lessonId));
	const backHref = $derived(`/courses/edit?id=${course.id}&lesson=${lessonId}`);
	const initial = $derived(
		Object.fromEntries([
			...fields.filter((f) => f.default).map((f) => [f.name, f.default]),
			...(pattern && fields.some((f) => f.name === 'title') ? [['title', pattern]] : [])
		])
	);

	async function propose(values: Record<string, string>, furigana: Record<string, string>) {
		const answer = await proposeGrammar({
			course: course.id,
			lesson: lessonId,
			fields: values,
			...(Object.keys(furigana).length ? { furigana } : {})
		});
		items = lessonItems(answer, lessonId);
		// The answer names the suggestion the lesson holds for this point: a re-proposed point keeps its place.
		const placed = itemOfProposal(answer, lessonId, answer.proposed);
		if (answer.proposed === undefined) throw new Error("It was sent, but the lesson doesn't show it yet. Reload the lesson to check.");
		sent = { pattern: values.title ?? values.id ?? placed?.title ?? '', proposal: answer.proposed, item: placed ?? null, furigana };
	}

	/** Withdraws the suggestion, then takes its item out of the lesson (the lesson as the server has it now). If
	 * that save fails the proposal is still withdrawn: Withdraw goes away and the list says so. */
	async function withdraw() {
		if (!sent?.item || withdrawBusy) return;
		const { proposal, item } = sent;
		withdrawBusy = true;
		withdrawFailure = null;
		try {
			await withdrawSuggestion(proposal);
		} catch (error) {
			withdrawFailure = error instanceof Error ? error.message : 'Something went wrong. Try again in a minute.';
			withdrawBusy = false;
			return;
		}
		try {
			items = lessonItems(await saveCourse(outlineWithout(await getCourse(course.id), lessonId, item)), lessonId);
			withdrawState = 'removed';
		} catch {
			items = markWithdrawn(items ?? [], item);
			withdrawState = 'kept';
			withdrawFailure = 'The proposal is withdrawn, but it is still in the lesson. Remove it there.';
		}
		withdrawBusy = false;
	}
</script>

<a class="back" href={backHref}>← Back to the lesson</a>

<header>
	<h1><Japanese text={course.title} {readings} prose /></h1>
	{#if lesson}<p class="where">Lesson {at + 1} · <Japanese text={lesson.title} {readings} prose /></p>{/if}
</header>

{#if !lesson}
	<ErrorLine message="That lesson isn't in this course any more." />
{:else}
	<div class="layout">
		<section class="lesson" aria-labelledby="in-lesson">
			<h2 id="in-lesson">In this lesson</h2>
			{#if shown.length === 0}
				<p class="muted">Nothing in this lesson yet.</p>
			{:else}
				<ol>
					{#each shown as item (`${item.dataset}/${item.kind}/${item.item_id}`)}
						<li>
							<span class="jp"><Japanese text={item.title} {readings} /></span>
							<ProposalPill {item} />
						</li>
					{/each}
				</ol>
			{/if}
		</section>

		<section class="form" aria-labelledby="propose-heading">
			{#if sent}
				<ProposalSent pattern={sent.pattern} lessonNumber={at + 1} readings={{ ...readings, ...sent.furigana }} {backHref} withdrawable={sent.item !== null} state={withdrawState} busy={withdrawBusy} failure={withdrawFailure} onwithdraw={withdraw} />
			{:else}
				<h2 id="propose-heading">Propose a new grammar point</h2>
				<p class="muted">It goes to the inbox like any suggestion, and into this lesson as “Proposed”.</p>
				<SuggestForm
					{fields}
					current={{}}
					{initial}
					{readings}
					{forms}
					submitLabel="Propose and add to lesson"
					hint="Write your own explanation and example. Don't copy them from a textbook. Teachers and Martin see this course's title and lesson number with the proposal, even while it's a draft."
					conflictIsStale={false}
					onsubmit={propose}
					{oncancel}
				/>
			{/if}
		</section>
	</div>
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
		overflow-wrap: anywhere;
	}

	.where {
		margin: 0.25rem 0 0;
		color: var(--muted);
		overflow-wrap: anywhere;
	}

	h2 {
		margin: 0 0 0.5rem;
		font-size: 1.1rem;
		font-weight: 500;
	}

	.muted {
		margin: 0 0 0.75rem;
		color: var(--muted);
		overflow-wrap: anywhere;
	}

	.layout {
		display: grid;
		gap: 1.5rem;
		grid-template-columns: minmax(0, 1fr);
	}

	.lesson ol {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.lesson li {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		min-height: 44px;
		padding: 0.5rem 0;
		border-top: 1px solid var(--rule);
	}

	.jp {
		font-family: var(--mincho);
		font-size: 1.1rem;
		overflow-wrap: anywhere;
	}

	.form {
		max-width: 42rem;
		min-width: 0;
	}

	@media (min-width: 960px) {
		.layout {
			grid-template-columns: 16rem minmax(0, 1fr);
		}
	}
</style>
