<script lang="ts">
	// The comments on a course or on one of its lessons (`lessonId`), oldest first, and a box to add one. Anyone
	// signed in may comment while a course is in review or approved.
	import type { CourseComment } from './api.ts';
	import { commentsFor, MAX_TEXT } from './courses.ts';
	import { shortDate } from './dates.ts';
	import ErrorLine from './ErrorLine.svelte';
	import Japanese from './Japanese.svelte';

	let {
		comments,
		lessonId = null,
		lessonIds,
		readings,
		canComment = true,
		label = 'Comment',
		onsend
	}: {
		comments: CourseComment[];
		/** The lesson these comments belong to; null for the course's own. */
		lessonId?: string | null;
		/** The lessons the course has now: comments on any other show among the course's own. */
		lessonIds: string[];
		readings: Record<string, string>;
		canComment?: boolean;
		/** The box's button, and its label ("Comment on this lesson"). */
		label?: string;
		/** Sends the text; a rejection's message shows under the box. */
		onsend: (body: string) => Promise<void>;
	} = $props();

	const mine = $derived(commentsFor(comments, lessonId, lessonIds));
	let open = $state(false);
	let draft = $state('');
	let busy = $state(false);
	let failure = $state<string | null>(null);

	async function send(event: SubmitEvent) {
		event.preventDefault();
		const text = draft.trim();
		if (!text || busy) return;
		busy = true;
		failure = null;
		try {
			await onsend(text);
			draft = '';
			open = false;
		} catch (error) {
			failure = error instanceof Error ? error.message : 'Something went wrong. Try again in a minute.';
		} finally {
			busy = false;
		}
	}
</script>

{#if mine.length}
	<ul class="thread">
		{#each mine as c (c.id)}
			<li class={{ changes: c.kind === 'changes' }}>
				<p class="who">
					<strong>{c.author_name}</strong>
					{#if c.kind === 'changes'}<span class="tag">Asked for changes</span>{/if}
					<time datetime={c.created_at}>{shortDate(new Date(c.created_at))}</time>
				</p>
				{#if lessonId === null && c.lesson_id}<p class="removed">On a lesson that was removed</p>{/if}
				<p class="text"><Japanese text={c.body} {readings} prose /></p>
			</li>
		{/each}
	</ul>
{/if}

{#if canComment}
	{#if open}
		<form onsubmit={send}>
			<label>
				<span class="visually-hidden">{label}</span>
				<textarea bind:value={draft} rows="3" maxlength={MAX_TEXT} placeholder="Write a comment"></textarea>
			</label>
			<div class="row">
				<button type="submit" class="primary" disabled={busy || !draft.trim()}>{busy ? 'Sending…' : 'Send'}</button>
				<button type="button" class="link" onclick={() => (open = false)}>Cancel</button>
			</div>
			<ErrorLine message={failure} />
		</form>
	{:else}
		<button type="button" class="link add" onclick={() => (open = true)}>{label}</button>
	{/if}
{/if}

<style>
	.thread {
		display: grid;
		gap: 0.6rem;
		margin: 0 0 0.5rem;
		padding: 0;
		list-style: none;
	}

	li {
		padding: 0.6rem 0.8rem;
		background: var(--well);
		border-radius: var(--radius-input);
	}

	li.changes {
		border: 1px solid var(--ink);
	}

	p {
		margin: 0;
	}

	.who {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		align-items: baseline;
		font-size: 0.9rem;
	}

	.tag {
		padding: 0 0.5rem;
		border: 1px solid var(--ink);
		border-radius: 999px;
		font-size: 0.8rem;
	}

	time,
	.removed {
		color: var(--muted);
	}

	.removed {
		font-size: 0.9rem;
	}

	.text {
		overflow-wrap: anywhere;
		white-space: pre-wrap;
	}

	.add,
	.row button {
		min-height: 44px;
	}

	form {
		display: grid;
		gap: 0.5rem;
	}

	textarea {
		width: 100%;
		box-sizing: border-box;
	}

	.row {
		display: flex;
		gap: 0.75rem;
		align-items: center;
	}
</style>
