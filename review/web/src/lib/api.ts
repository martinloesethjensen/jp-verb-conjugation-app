// The Worker's API (review/api). Same origin, behind Cloudflare Access: the browser's Access cookie is the
// only credential, so every request just sends same-origin credentials.

export type Role = 'admin' | 'teacher' | 'native' | 'reviewer';
/** What the owner sets on the Reviewers page: every role but their own. */
export type AccessRole = Exclude<Role, 'admin'>;
/** How someone is credited in the public repo. */
export type PublicRole = 'owner' | 'teacher' | 'native';
export type Me = {
	email: string;
	display_name: string;
	role: Role;
	public_role: PublicRole;
	/** Null: credited by role only. */
	public_name: string | null;
};
export type User = Me & { active: boolean };

export class ApiError extends Error {
	status: number;
	/** The error answer's JSON, when it had one (a failing-checks 409 carries `checks`). */
	body: Record<string, unknown> | undefined;

	constructor(status: number, message: string, body?: Record<string, unknown>) {
		super(message);
		this.name = 'ApiError';
		this.status = status;
		this.body = body;
	}
}

const FALLBACK = 'Something went wrong. Try again in a minute.';

function message(status: number, serverText: unknown): string {
	if (status === 401) return 'Your sign-in has expired. Reload the page to sign in again.';
	if (status === 403) return "This account can't do that. Ask Martin if you think it should.";
	return typeof serverText === 'string' && serverText ? serverText : FALLBACK;
}

async function request<T>(path: string, body?: unknown): Promise<T> {
	const init: RequestInit =
		body === undefined
			? { credentials: 'same-origin', redirect: 'manual' }
			: {
					method: 'POST',
					headers: { 'content-type': 'application/json' },
					body: JSON.stringify(body),
					credentials: 'same-origin',
					redirect: 'manual'
				};
	let response: Response;
	try {
		response = await fetch(path, init);
	} catch {
		throw new ApiError(0, FALLBACK);
	}
	// An expired Access session answers with a redirect to the sign-in page; don't follow it.
	if (response.type === 'opaqueredirect') throw new ApiError(401, message(401, undefined));
	const data = await response.json().catch(() => undefined);
	if (!response.ok) throw new ApiError(response.status, message(response.status, data?.error), data && typeof data === 'object' ? data : undefined);
	return data as T;
}

export const getMe = () => request<Me>('/api/me');

export const listUsers = async () => (await request<{ users: User[] }>('/api/admin/users')).users;

export const addUser = (email: string, displayName: string) =>
	request<User>('/api/admin/users', { email, display_name: displayName });

export const setActive = (email: string, active: boolean) =>
	request<User>('/api/admin/users/active', { email, active });

export const setMyName = (displayName: string) =>
	request<Me>('/api/me/name', { display_name: displayName });

/** Null or blank: anonymous, credited by role only. */
export const setPublicName = (publicName: string | null) =>
	request<Me>('/api/me/public-name', { public_name: publicName });

/** Reviewer or teacher; the owner's own role never changes here. */
export const setAccessRole = (email: string, role: AccessRole) =>
	request<User>('/api/admin/users/access', { email, role });

export const setPublicRole = (email: string, publicRole: PublicRole) =>
	request<User>('/api/admin/users/role', { email, public_role: publicRole });

// --- Published data ---------------------------------------------------------------------------

/** The datasets reviewers browse. */
export const DATASETS = ['verbs', 'words', 'counters', 'grammar'] as const;
export type Dataset = (typeof DATASETS)[number];

/** Every published file, in the order the admin page loads them (reference files first). */
export const FILES = ['furigana', 'forms', 'words', 'counters', 'grammar', 'verbs'] as const;
export type DataFileName = (typeof FILES)[number];

export type SnapshotFile = {
	name: DataFileName;
	version: string;
	sha256: string;
	git_ref: string | null;
	item_count: number;
	imported_at: string;
	imported_by: string;
};

export type ItemSummary = {
	item_id: string;
	title: string;
	subtitle: string;
	jlpt: string | null;
	parts: number;
	/** Targets (the entry and its parts) with a current approval. */
	approved: number;
	/** Open suggestions on the entry or its parts. */
	open: number;
	/** The entry and its parts: `parts + 1`. */
	targets: number;
};

export type ItemList = { dataset: Dataset; version: string; items: ItemSummary[] };

export type ItemResponse = {
	dataset: Dataset;
	version: string;
	id: string;
	content_hash: string;
	item: Record<string, unknown>;
};

/** A field a reviewer may edit, from the Worker's table (review/api/src/proposal.rs). */
export type Field = {
	name: string;
	input: 'text' | 'long' | 'jlpt' | 'choice' | 'form' | 'kana' | 'slug';
	optional: boolean;
	choices: string[];
	/** What an add form starts with (a new counter's symbol). */
	default?: string | null;
};

export type Reference = {
	readings: Record<string, string>;
	forms: Record<string, string>;
	/** Keyed `"<dataset>/<kind>"`. */
	fields: Record<string, Field[]>;
	/** The fields an add form asks for, keyed `"<dataset>/<kind>"`. */
	add_fields: Record<string, Field[]>;
	/** The kinds a new part may be added to, keyed `"<dataset>/<kind>"` (entries have none). */
	add_parents: Record<string, string[]>;
};

export const getSnapshot = async () => (await request<{ files: SnapshotFile[] }>('/api/snapshot')).files;

export const listItems = (dataset: Dataset) =>
	request<ItemList>(`/api/items?${new URLSearchParams({ dataset })}`);

export const getItem = (dataset: Dataset, id: string) =>
	request<ItemResponse>(`/api/item?${new URLSearchParams({ dataset, id })}`);

export const getReference = () => request<Reference>('/api/reference');

// Loading a file takes several requests (Workers Free allows ~10 ms of CPU each): begin, then each
// slice, then finish, which swaps the new data in at once.
export type LoadStarted = { load_id: string; file: DataFileName; version: string; slices: number };

export const beginLoad = (file: DataFileName) =>
	request<LoadStarted>('/api/admin/snapshot/begin', { file });

export const loadSlice = (loadId: string, slice: number) =>
	request<{ load_id: string; slice: number; rows: number }>('/api/admin/snapshot/slice', {
		load_id: loadId,
		slice
	});

export const finishLoad = (loadId: string) =>
	request<SnapshotFile>('/api/admin/snapshot/finish', { load_id: loadId });

// --- Reviewing ----------------------------------------------------------------------------------

/** One reviewable thing: an entry or a part of one. */
export type Target = { dataset: string; kind: string; id: string };

export type Approval = {
	kind: string;
	item_id: string;
	reviewer_name: string;
	mine: boolean;
	/** False once the item changed after the approval. */
	current: boolean;
	created_at: string;
};

export type Comment = { author_name: string; mine: boolean; body: string; created_at: string };

/** Something that happened in a thread the viewer is part of (review/api `reply_routes.rs`). */
export type Reply = {
	suggestion_id: number;
	what:
		| 'comment'
		| 'accepted'
		| 'declined'
		| 'opinion_asked'
		| 'opinion_answered'
		| 'opinion_cancelled'
		| 'course_comment'
		| 'course_approved'
		| 'course_changes';
	by_name: string;
	at: string;
	/** The comment, cut to 140 characters; empty for a decision. */
	body: string;
	item_title: string;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	action: string;
	parent_kind: string | null;
	parent_id: string | null;
	unread: boolean;
	/** Who was asked, on the opinion events; empty on the others. */
	asked_of_name: string;
	/** The viewer is the event's direct recipient, not an author being told of an opinion request. */
	to_you: boolean;
	/** Set on the three course events (their `suggestion_id` is 0 and `item_title` is the course title). */
	course_id: string | null;
};

/** One person's preferences and onboarding progress (review/api `UserSettings`). */
export type UserSettings = {
	welcome_seen_at: string | null;
	tour_seen_at: string | null;
	tips_on: boolean;
	tips_dismissed: string[];
	shortcuts_on: boolean;
};
export type SettingsChange = {
	tips_on?: boolean;
	shortcuts_on?: boolean;
	tour?: 'welcomed' | 'done' | 'reset';
	dismiss_tip?: string;
};
export const getSettings = () => request<UserSettings>('/api/settings');
export const changeSettings = (change: SettingsChange) => request<UserSettings>('/api/settings', change);

export const getReplies = () => request<{ unread: number; replies: Reply[] }>('/api/replies');
export const markRead = (ids: number[]) => request<{ unread: number }>('/api/replies/read', { ids });
/** Marks the events about these courses read (a course page does this when it shows the course). */
export const markCoursesRead = (courses: string[]) => request<{ unread: number }>('/api/replies/read', { courses });
export const markAllRead = () => request<{ unread: number }>('/api/replies/read', { all: true });

export type SuggestionAction = 'change' | 'delete' | 'note' | 'add';
export type SuggestionStatus = 'open' | 'accepted' | 'declined' | 'withdrawn';

export type Suggestion = {
	id: number;
	action: SuggestionAction;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	item_title: string;
	author_name: string;
	mine: boolean;
	status: SuggestionStatus;
	base_hash: string;
	proposed: Record<string, unknown> | null;
	furigana: Record<string, string> | null;
	dropped_blanks: number;
	comment: string;
	admin_edit: Record<string, unknown> | null;
	created_at: string;
	decided_at: string | null;
	/** The item changed since the suggestion was made. */
	stale: boolean;
	/** The item (an addition: the place it goes) is no longer in the loaded data. */
	gone: boolean;
	/** An addition's parent; null otherwise and for a new entry. */
	parent_kind: string | null;
	parent_id: string | null;
	/** An addition whose new item is now in the loaded data. */
	landed: boolean;
	/** When the viewer last saw this thread; null when they aren't in it. */
	last_read: string | null;
	comments: Comment[];
};

export type ReviewPart = { kind: string; item_id: string; content_hash: string };
/** A stamp the owner made, waiting for export. `name` is the reviewer's public name (null: anonymous). */
export type Stamp = {
	id: number;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	item_title: string;
	content_hash: string;
	by: PublicRole;
	name: string | null;
	reviewer_name: string;
	created_at: string;
};

/** A request for a second opinion on an item's open suggestions, as the viewer sees it (review/api `OpinionRequest`). */
export type Opinion = {
	id: number;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	item_title: string;
	/** The oldest open suggestion when it was asked: the thread the request appears in. */
	anchor_id: number;
	asked_by_name: string;
	asked_of_name: string;
	mine_asked: boolean;
	mine_to_answer: boolean;
	question: string;
	created_at: string;
	answered_at: string | null;
	/** The suggestion the answer picked; null for "neither" (and while unanswered). */
	pick: number | null;
	answer: string;
	cancelled_at: string | null;
	/** Set when the item's last open suggestion was decided or withdrawn while this was unanswered. */
	closed_at: string | null;
	/** Unanswered, not cancelled, not closed, and the item still has an open change (notes don't count). */
	waiting: boolean;
};

/** Someone who could be asked; `seen` is the first of these that applies to them on the item. */
export type Candidate = { user: number; name: string; role: string; seen: 'approved' | 'suggested' | 'commented' | null };

export type Review = {
	parts: ReviewPart[];
	approvals: Approval[];
	suggestions: Suggestion[];
	/** For an entry that takes a stamp: the pending stamp, and whether one can be made now. */
	stamp: Stamp | null;
	stampable: boolean;
	opinions: Opinion[];
};

export type QueueSummary = {
	id: number;
	title: string;
	description: string;
	total: number;
	done: number;
	with_suggestion: number;
	archived: boolean;
};

export type QueueItem = {
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	title: string;
	note: string;
	position: number;
	gone: boolean;
	mine: 'approved' | 'suggested' | 'skipped' | null;
};

export type Queue = { queue: QueueSummary; items: QueueItem[] };

export type QueueFilter = {
	dataset: string;
	kinds: string[];
	jlpt: string[];
	never_approved: boolean;
	ids: string[];
};

export type QueuePreview = { count: number; items: QueueItem[]; unmatched: string[] };

/** The course a grammar proposal was made from. `lesson` counts from 1; `visible` false means do not link. */
export type ProposalCourse = {
	id: string;
	title: string;
	lesson: number;
	visible: boolean;
	/** Only when `visible`: the viewer wrote it, and where it stands. */
	mine?: boolean;
	status?: CourseStatus;
};

export type InboxSuggestion = Suggestion & {
	/** Set when the suggestion is a grammar point proposed from a course lesson; else null. */
	course?: ProposalCourse | null;
	/** The target's JSON now, or null when it left the data. */
	current: Record<string, unknown> | null;
	/** Set when accepting removes a whole verb or word. */
	warning?: string;
	/** A change whose every edited field is Japanese text: a native may decide it. */
	japanese_only: boolean;
	/** The request for a second opinion this item is waiting on (or has had), if any. */
	opinion: Opinion | null;
};

type Edits = { edits?: Record<string, string>; furigana?: Record<string, string> };

const body = (target: Target) => ({ dataset: target.dataset, kind: target.kind, id: target.id });

export const stampEntry = (dataset: string, id: string, kind = 'entry') =>
	request<Stamp>('/api/admin/stamp', { dataset, id, kind });

export const withdrawStamp = (dataset: string, id: string, kind = 'entry') =>
	request<{ withdrawn: boolean }>('/api/admin/stamp/withdraw', { dataset, id, kind });

/** An entry or verb example whose every covered part is approved, with nothing open and no stamp yet. */
export type ReadyEntry = { dataset: string; kind: string; item_id: string; entry_id: string; entry_title: string; title: string };

export const getStampable = async () =>
	(await request<{ entries: ReadyEntry[] }>('/api/admin/stampable')).entries;

/** An accepted suggestion as export carries it (no email: only how its author is credited). */
export type ExportSuggestion = {
	id: number;
	action: SuggestionAction;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	parent_kind: string | null;
	parent_id: string | null;
	item_title: string;
	item: Record<string, unknown> | null;
	editable: string[] | null;
	furigana: Record<string, string> | null;
	comment: string;
	credit: { role: PublicRole; name: string | null };
	decided_at: string | null;
};

export type ExportBatch = {
	files: Record<string, string>;
	suggestions: ExportSuggestion[];
	stamps: Stamp[];
};

export const getExport = () => request<ExportBatch>('/api/admin/export');

export const markExported = (suggestions: number[], stamps: number[]) =>
	request<{ suggestions: number; stamps: number }>('/api/admin/exported', { suggestions, stamps });

export const getReview = (dataset: string, id: string) =>
	request<Review>(`/api/review?${new URLSearchParams({ dataset, id })}`);

export const approve = (target: Target, contentHash: string) =>
	request<{ approvals: Approval[] }>('/api/approve', { ...body(target), content_hash: contentHash });

export const withdrawApproval = (target: Target) =>
	request<{ approvals: Approval[] }>('/api/approve/withdraw', body(target));

export const suggest = (
	target: Target,
	baseHash: string,
	action: SuggestionAction,
	extra: Edits & { comment?: string } = {}
) => request<Suggestion>('/api/suggest', { ...body(target), base_hash: baseHash, action, ...extra });

export const withdrawSuggestion = (id: number) => request<Suggestion>('/api/suggest/withdraw', { id });

export const comment = (suggestionId: number, text: string) =>
	request<Suggestion>('/api/comment', { suggestion_id: suggestionId, body: text });

export const listQueues = async () => (await request<{ queues: QueueSummary[] }>('/api/queues')).queues;

export const getQueue = (id: number) => request<Queue>(`/api/queue?${new URLSearchParams({ id: String(id) })}`);

export const skip = (queueId: number, target: Target) =>
	request<Queue>('/api/queue/skip', { queue_id: queueId, ...body(target) });

export const adminQueues = async () =>
	(await request<{ queues: QueueSummary[] }>('/api/admin/queues')).queues;

export const previewQueue = (filter: QueueFilter, idsText: string) =>
	request<QueuePreview>('/api/admin/queues/preview', { filter, ids_text: idsText });

export const createQueue = (title: string, description: string, filter: QueueFilter, idsText = '') =>
	request<Queue>('/api/admin/queues', { title, description, filter, ids_text: idsText });

export const updateQueue = (id: number, title: string, description: string, archived: boolean) =>
	request<Queue>('/api/admin/queues/update', { id, title, description, archived });

export const setQueueNote = (queueId: number, target: Target, note: string) =>
	request<Queue>('/api/admin/queues/note', { queue_id: queueId, ...body(target), note });

export const removeQueueItem = (queueId: number, target: Target) =>
	request<Queue>('/api/admin/queues/remove', { queue_id: queueId, ...body(target) });

export type InboxStatus = 'open' | 'waiting' | 'accepted' | 'declined';

/** The inbox: suggestions, and (for teachers and the owner) the courses waiting for a teacher. */
export const getInboxAll = async (status: InboxStatus = 'open') => {
	const answer = await request<{ suggestions: InboxSuggestion[]; courses_waiting?: CourseSummary[] }>(
		`/api/inbox?${new URLSearchParams({ status })}`
	);
	return { suggestions: answer.suggestions, coursesWaiting: answer.courses_waiting ?? [] };
};

export const getInbox = async (status: InboxStatus = 'open') => (await getInboxAll(status)).suggestions;

export const decide = (
	id: number,
	decision: 'accept' | 'decline',
	extra: Edits & { reply?: string; confirm?: boolean } = {}
) => request<Suggestion & { warning?: string; declined?: number[] }>('/api/decide', { id, decision, ...extra });

/** Declines with the reply box's draft, when it has text: the Worker writes it with the decision, so it is the
 * reason the author sees. */
export const decline = (id: number, draft: string) => {
	const reply = draft.trim();
	return decide(id, 'decline', reply ? { reply } : {});
};

// --- Second opinions ----------------------------------------------------------------------------

export const getCandidates = async (t: Target) =>
	(await request<{ candidates: Candidate[] }>(`/api/opinion/candidates?${new URLSearchParams(body(t))}`)).candidates;

/** Asks `user` (a candidate's number) for a second opinion; the new request's id. */
export const askOpinion = async (t: Target, user: number, question: string) =>
	(await request<{ id: number }>('/api/opinion/ask', { ...body(t), user, question })).id;

export const cancelOpinion = async (id: number) => {
	await request<unknown>('/api/opinion/cancel', { id });
};

/** `pick`: the suggestion chosen; null when neither works (then `text` says why). */
export const answerOpinion = async (id: number, pick: number | null, text: string) => {
	await request<unknown>('/api/opinion/answer', { id, pick, body: text });
};

/** The message to show for a failed request. */
export function problem(error: unknown): string {
	return error instanceof ApiError ? error.message : FALLBACK;
}

/** Whether a failed request means the item changed since the page loaded. */
export function isStale(error: unknown): boolean {
	return error instanceof ApiError && error.status === 409;
}

// --- Adding -------------------------------------------------------------------------------------

export type ParentRef = { kind: string; id: string };

/** Suggests a new part under `parent`, or a new entry when `parent` is null. */
export const addItem = (
	dataset: string,
	kind: string,
	parent: ParentRef | null,
	fields: Record<string, string>,
	extra: { furigana?: Record<string, string>; comment?: string } = {}
) => request<Suggestion>('/api/add', { dataset, kind, ...(parent ? { parent } : {}), fields, ...extra });

/** Suggested new entries in a dataset, newest first. */
export const getAdditions = async (dataset: string) =>
	(await request<{ suggestions: Suggestion[] }>(`/api/additions?${new URLSearchParams({ dataset })}`)).suggestions;

// --- Your contributions (review/api `GET /api/contributions`) ---------------------------------------------

/** One of the viewer's own suggestions, with what the contributions page adds to it. */
export type Change = {
	id: number;
	action: SuggestionAction;
	dataset: string;
	kind: string;
	item_id: string;
	entry_id: string;
	parent_kind: string | null;
	parent_id: string | null;
	item_title: string;
	proposed: Record<string, unknown> | null;
	admin_edit: Record<string, unknown> | null;
	furigana: Record<string, string> | null;
	comment: string;
	created_at: string;
	decided_at: string | null;
	/** The target before the change: as it is now for an open one, as it was when accepted for an accepted one. Null when unknown. */
	before: Record<string, unknown> | null;
	replies: number;
	/** Declined only: the decider's newest comment. */
	reason: { by_name: string; body: string } | null;
};

/** The data a release put live. `loaded_at` is null for the "Earlier releases" row. */
export type Release = { label: string; loaded_at: string | null; changes: Change[] };

export type Contributions = {
	counts: { approved: number; suggested: number; accepted: number; live: number };
	credit: { name: string | null; role: PublicRole };
	releases: Release[];
	accepted: Change[];
	waiting: Change[];
	declined: Change[];
	datasets: { dataset: string; approved: number; suggested: number }[];
};

export const getContributions = () => request<Contributions>('/api/contributions');

// --- Courses ----------------------------------------------------------------------------------

/** Where a course item lives: the dataset, the kind of row and its id (what a save sends). */
export type CourseItemRef = { dataset: string; kind: string; item_id: string };

export type CourseKind = 'verb' | 'word' | 'grammar' | 'counter' | 'example';
export const COURSE_KINDS: CourseKind[] = ['verb', 'word', 'grammar', 'counter', 'example'];

/** An item in a lesson or a search hit. `proposal` is set on a grammar point proposed from the course. */
export type CourseItem = CourseItemRef & {
	course_kind: CourseKind;
	title: string;
	subtitle: string;
	jlpt: string | null;
	loaded: boolean;
	proposal: { id: number; status: SuggestionStatus } | null;
};

export type CourseLesson = {
	id: string;
	title: string;
	goal: string;
	note: string;
	textbook_lesson: number | null;
	items: CourseItem[];
};

export type CourseStatus = 'draft' | 'in_review' | 'approved' | 'withdrawn';

export type CourseCredit = { title: string; author: { name?: string | null; role: string } };

/** A comment on a course (`lesson_id` null) or on one of its lessons. `kind` 'changes' is the one that came with
 * "Ask for changes". Never carries an email. */
export type CourseComment = {
	id: number;
	lesson_id: string | null;
	kind: 'comment' | 'changes';
	author_name: string;
	mine: boolean;
	body: string;
	created_at: string;
};

/** Never carries an email: `author_name` and `approved_by_name` are display names. */
export type Course = {
	id: string;
	title: string;
	summary: string;
	author_name: string;
	/** The author's credit label: owner, teacher or native. */
	author_role: string;
	mine: boolean;
	status: CourseStatus;
	follows_book: string | null;
	copied_from: CourseCredit | null;
	own_words_at: string | null;
	/** The approved snapshot, kept while a draft is being edited again; null if never approved. */
	approved: Record<string, unknown> | null;
	approved_by_name: string | null;
	approved_at: string | null;
	submitted_at: string | null;
	exported_at: string | null;
	withdrawn_at: string | null;
	created_at: string;
	updated_at: string;
	lessons: CourseLesson[];
	/** Oldest first. */
	comments: CourseComment[];
};

export type CourseSummary = {
	id: string;
	title: string;
	summary: string;
	author_name: string;
	mine: boolean;
	status: CourseStatus;
	follows_book: string | null;
	/** Counts of lessons and items. */
	lessons: number;
	items: number;
	/** Lessons with at least one item. */
	filled_lessons: number;
	/** The author's credit label: owner, teacher or native. */
	author_role: string;
	/** The author's public name, which a copy credits; null when only the role is credited. Never an email. */
	credit_name: string | null;
	/** The approved snapshot's levels, N5 first; empty until approved. */
	levels: string[];
	approved: boolean;
	updated_at: string;
};

export type Book = { id: string; title: string; edition: string; first_lesson?: number; lessons: number };

/** What a save sends: a kept lesson keeps its `id`; a new one has none. A course read posts back as is. */
export type CourseSave = {
	id: string;
	title: string;
	summary: string;
	lessons: {
		id?: string;
		title: string;
		goal: string;
		note: string;
		textbook_lesson?: number | null;
		items: CourseItemRef[];
	}[];
};

export type CourseStart =
	| { start: 'scratch'; title: string }
	| { start: 'textbook'; book: string; title?: string }
	| { start: 'copy'; from: string; title?: string };

export const getCourses = async () => (await request<{ courses: CourseSummary[] }>('/api/courses')).courses;

export const getCourse = (id: string) => request<Course>(`/api/course?${new URLSearchParams({ id })}`);

/** A new draft. A copy's answer also says how many items were left out because they are no longer loaded. */
export const createCourse = (start: CourseStart) =>
	request<Course & { dropped?: number }>('/api/course/create', start);

export const saveCourse = (course: CourseSave) => request<Course>('/api/course/save', course);

/** What `POST /api/course/propose` takes: a new grammar point's fields (as `/api/add`), and the lesson it joins. */
export type CourseProposal = {
	course: string;
	lesson: string;
	fields: Record<string, string>;
	furigana?: Record<string, string>;
	comment?: string;
};

/** Suggests a new grammar point and puts it in the lesson as "Proposed"; answers the course, with `proposed`: the
 * suggestion the lesson now holds for this point (a re-proposed point keeps its place, so find the item by this id,
 * not by position). The author's own identical open suggestion is linked instead of failing. */
export const proposeGrammar = (proposal: CourseProposal) =>
	request<Course & { proposed?: number }>('/api/course/propose', proposal);

export const deleteCourse = (id: string) => request<{ deleted: string }>('/api/course/delete', { id });

export const searchCourseItems = async (q: string, kind?: CourseKind) =>
	(
		await request<{ items: CourseItem[] }>(
			`/api/course/search?${new URLSearchParams(kind ? { q, kind } : { q })}`
		)
	).items;

export const getBooks = async () => (await request<{ books: Book[] }>('/api/books')).books;

// --- Course review ------------------------------------------------------------------------------

/** One approval check; `lessons` are the ids of the lessons that fail it (empty for a whole-course check). */
export type CourseCheck = {
	id: string;
	ok: boolean;
	text: string;
	lessons: string[];
	/** Only a failing check with this stops "Send for review"; the others stop only Approve. */
	blocks_send: boolean;
};

/** The answer of `GET /api/course/checks`: `info` lines never block. */
export type CourseChecks = { ok: boolean; checks: CourseCheck[]; info: string[] };

export const getCourseChecks = (id: string) =>
	request<CourseChecks>(`/api/course/checks?${new URLSearchParams({ id })}`);

/** Sends a draft for review. `ownWords` is the author's tick: nothing is copied from a textbook. A 409 with
 * `checks` in its body means one fails. */
export const submitCourse = (id: string, ownWords: boolean) =>
	request<Course>('/api/course/submit', { id, own_words: ownWords });

/** Takes an in-review course back to a draft. */
export const unsubmitCourse = (id: string) => request<Course>('/api/course/unsubmit', { id });

/** Makes an approved course editable again; the approved version keeps shipping until a new approval. */
export const editApprovedCourse = (id: string) => request<Course>('/api/course/edit', { id });

/** A teacher or the owner, never the author. `version` is the `updated_at` of the course on screen: a 409
 * without `checks` means it changed since. */
export const approveCourse = (id: string, version: string) => request<Course>('/api/course/approve', { id, version });

/** Returns the course to its author as a draft; the comment is required. `version` as for `approveCourse`. */
export const askForChanges = (id: string, version: string, comment: string) =>
	request<{ id: string; status: CourseStatus }>('/api/course/changes', { id, version, comment });

/** Anyone signed in may comment on a course in review or approved; `lesson` makes it a comment on one lesson. */
export const commentOnCourse = (id: string, body: string, lesson?: string) =>
	request<Course>('/api/course/comment', { id, body, ...(lesson ? { lesson } : {}) });
