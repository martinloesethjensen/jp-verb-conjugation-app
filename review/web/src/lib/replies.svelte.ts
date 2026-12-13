// The signed-in person's replies: one store the header bell, Home and the Replies page share. It loads when
// the site does and after each navigation (no push). A failed load leaves it as it was, quietly.
import { getReplies, markAllRead, markCoursesRead, markRead, type Reply, type Suggestion } from './api.ts';
import { loadReference } from './reference.ts';

class Replies {
	unread = $state(0);
	list = $state<Reply[]>([]);
	loaded = $state(false);
	/** Furigana for item titles in the bell's panel. */
	readings = $state<Record<string, string>>({});
	#pending = new Set<number>();
	/** Every settled read, in order (`'all'` for Mark all read, a course's id for a course): a refresh that
	 * started before some of them marks those read in its answer and keeps the newer count. */
	#readLog: (number | string)[] = [];

	async refresh() {
		const started = this.#readLog.length;
		if (!Object.keys(this.readings).length) {
			loadReference()
				.then((reference) => (this.readings = reference.readings))
				.catch(() => {});
		}
		try {
			const answer = await getReplies();
			const since = this.#readLog.slice(started);
			const read = (r: Reply) =>
				since.includes('all') || (r.course_id ? since.includes(r.course_id) : since.includes(r.suggestion_id));
			this.list = since.length ? answer.replies.map((r) => (read(r) ? { ...r, unread: false } : r)) : answer.replies;
			if (!since.length) this.unread = answer.unread;
			this.loaded = true;
		} catch {
			// The bell stays as it was; nothing else on the page depends on it.
		}
	}

	/** Marks a thread read. Calls in the same tick go out as one request. */
	read(id: number) {
		const first = this.#pending.size === 0;
		this.#pending.add(id);
		if (first) queueMicrotask(() => this.#flush());
	}

	async #flush() {
		const ids = [...this.#pending];
		this.#pending.clear();
		try {
			const answer = await markRead(ids);
			this.#readLog.push(...ids);
			this.#settle(answer.unread, (r) => !r.course_id && ids.includes(r.suggestion_id));
		} catch {
			// Still unread; the next visit tries again.
		}
	}

	/** Marks a course's events read: its page does this when it shows the course, so the bell clears. */
	async readCourse(id: string) {
		try {
			const answer = await markCoursesRead([id]);
			this.#readLog.push(id);
			this.#settle(answer.unread, (r) => r.course_id === id);
		} catch {
			// Still unread; the next visit tries again.
		}
	}

	async readAll() {
		try {
			const answer = await markAllRead();
			this.#readLog.push('all');
			this.#settle(answer.unread, () => true);
		} catch {
			// Nothing changes.
		}
	}

	#settle(unread: number, read: (r: Reply) => boolean) {
		this.unread = unread;
		this.list = this.list.map((r) => (read(r) ? { ...r, unread: false } : r));
	}
}

export const replies = new Replies();

/** The line a list shows for a reply. An opinion request reads differently to the person asked than to an
 * author who is only told of it (`to_you`). */
export function replyText(r: Reply): string {
	if (r.what === 'opinion_asked') {
		return r.to_you
			? `${r.by_name} asked for your opinion`
			: `${r.by_name} asked ${r.asked_of_name} for a second opinion`;
	}
	if (r.what === 'opinion_answered') return `${r.by_name} gave a second opinion`;
	if (r.what === 'opinion_cancelled') return `${r.by_name} cancelled the request for your opinion`;
	if (r.what === 'accepted') return `${r.by_name} accepted your suggestion`;
	if (r.what === 'declined') return `${r.by_name} declined your suggestion`;
	if (r.what === 'course_comment') return `${r.by_name} commented`;
	if (r.what === 'course_approved') return `${r.by_name} approved your course`;
	if (r.what === 'course_changes') return `${r.by_name} asked for changes`;
	return `${r.by_name} replied`;
}

export function groupReplies(list: Reply[]): { fresh: Reply[]; earlier: Reply[] } {
	return { fresh: list.filter((r) => r.unread), earlier: list.filter((r) => !r.unread) };
}

/** The index of the first comment in `s` that someone else wrote since the viewer last looked; -1 when
 * there is none, or when the viewer isn't in the thread (`last_read` null). */
export function firstNew(s: Pick<Suggestion, 'comments' | 'last_read'>): number {
	const since = s.last_read;
	if (since == null) return -1;
	return s.comments.findIndex((c) => !c.mine && c.created_at > since);
}

/** The viewer's own suggestion was decided since they last looked. */
export function newDecision(s: Pick<Suggestion, 'mine' | 'status' | 'decided_at' | 'last_read'>): boolean {
	return (
		s.mine &&
		s.last_read != null &&
		(s.status === 'accepted' || s.status === 'declined') &&
		(s.decided_at ?? '') > s.last_read
	);
}
