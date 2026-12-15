//! Courses: their lessons and items. As in `review_store.rs`, the SQL is written once here and run by both
//! the D1 store and the SQLite store the tests use, and both read rows into the `*Row` structs below.
//!
//! The store doesn't decide who may see a course (the routes do, by role); `viewer` only sets `mine`.
//! It does decide what may be written: only a draft's meta, lessons and items change, enforced in SQL
//! (`status = 'draft'`) so a racing status change can't be overwritten. An item may be saved only when it
//! is loaded (in `items`) or already in that lesson of the stored course, so a kept item that has left the
//! data reads back with `loaded = false`. Every write adds its `audit_log` row in the same batch.

use crate::review_store::Target;
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Why a course write was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CourseError {
    NotFound,
    /// The course isn't a draft (or, for a delete, was exported).
    NotDraft,
    /// A write that lost to another one (a duplicate id, or the status moved on).
    Conflict,
    /// The input is wrong: an item that isn't loaded, an unknown kind, a bad or repeated lesson id.
    Invalid(String),
    /// An item (named for the message) that isn't in the loaded data.
    NotLoaded(String),
    Backend(String),
}

impl From<StoreError> for CourseError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Conflict => CourseError::Conflict,
            StoreError::NotFound => CourseError::NotFound,
            StoreError::Backend(m) => CourseError::Backend(m),
        }
    }
}

// --- Kinds ----------------------------------------------------------------------------------------

/// The course kinds, in the order the picker lists them.
pub const COURSE_KINDS: [&str; 5] = ["verb", "word", "grammar", "counter", "example"];

/// The course kind of an `items` row, or `None` for an item a course can't hold.
pub fn course_kind(dataset: &str, kind: &str) -> Option<&'static str> {
    match (dataset, kind) {
        ("verbs", "entry") => Some("verb"),
        ("words", "entry") => Some("word"),
        ("grammar", "entry") => Some("grammar"),
        ("counters", "entry") => Some("counter"),
        ("verbs" | "grammar" | "counters", "example") => Some("example"),
        _ => None,
    }
}

/// The `(dataset, kind)` pairs of a course kind: the inverse of `course_kind`.
pub fn kind_targets(course_kind: &str) -> &'static [(&'static str, &'static str)] {
    match course_kind {
        "verb" => &[("verbs", "entry")],
        "word" => &[("words", "entry")],
        "grammar" => &[("grammar", "entry")],
        "counter" => &[("counters", "entry")],
        "example" => &[
            ("verbs", "example"),
            ("grammar", "example"),
            ("counters", "example"),
        ],
        _ => &[],
    }
}

// --- API types ------------------------------------------------------------------------------------

/// A grammar proposal made from the course, as the item shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProposalState {
    pub id: i64,
    /// The suggestion's status: `open`, `accepted`, `declined` or `withdrawn`.
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseItem {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub course_kind: String,
    pub title: String,
    pub subtitle: String,
    pub jlpt: Option<String>,
    /// The item is among the loaded items; false once it leaves the data (or for an unaccepted proposal).
    pub loaded: bool,
    pub proposal: Option<ProposalState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub note: String,
    pub textbook_lesson: Option<i64>,
    pub items: Vec<CourseItem>,
}

/// A comment on a course or one of its lessons. The author is a display name, never an email.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseComment {
    pub id: i64,
    pub lesson_id: Option<String>,
    pub author_name: String,
    pub mine: bool,
    pub body: String,
    pub created_at: String,
    /// `comment`, or `changes` for the message that sent the course back to its author.
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Course {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// The author's email: for the routes' checks only, never serialized.
    #[serde(skip)]
    pub author: String,
    /// Display name; empty when the user is gone. Never an email.
    pub author_name: String,
    /// The author's public role (owner, teacher or native), a credit label.
    pub author_role: String,
    pub mine: bool,
    pub status: String,
    pub follows_book: Option<String>,
    pub copied_from: Option<Value>,
    pub own_words_at: Option<String>,
    /// The snapshot that ships; kept while an approved course is edited as a draft.
    pub approved: Option<Value>,
    #[serde(skip)]
    pub approved_by: Option<String>,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<String>,
    pub submitted_at: Option<String>,
    pub exported_at: Option<String>,
    pub withdrawn_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub lessons: Vec<Lesson>,
    /// Oldest first. Filled by the stores' `course`; `assemble_course` leaves it empty.
    pub comments: Vec<CourseComment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseSummary {
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(skip)]
    pub author: String,
    pub author_name: String,
    pub mine: bool,
    pub status: String,
    pub follows_book: Option<String>,
    pub lessons: u32,
    pub items: u32,
    /// Lessons with at least one item.
    pub filled_lessons: u32,
    /// The author's public role (owner, teacher or native), a credit label.
    pub author_role: String,
    /// The author's public name: what a copy would credit, else the role alone. Never an email.
    pub credit_name: Option<String>,
    /// The approved snapshot's levels, N5 first; empty until approved.
    pub levels: Vec<String>,
    pub approved: bool,
    pub updated_at: String,
}

/// A new draft course. `copied_from` is the frozen credit text of a copy.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewCourse {
    pub title: String,
    pub summary: String,
    pub follows_book: Option<String>,
    pub copied_from: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CourseMeta {
    pub title: String,
    pub summary: String,
    pub follows_book: Option<String>,
}

/// One lesson of a saved outline. A kept lesson sends its `id`; a new one sends `None` and gets one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LessonInput {
    pub id: Option<String>,
    pub title: String,
    pub goal: String,
    pub note: String,
    pub textbook_lesson: Option<i64>,
    pub items: Vec<Target>,
}

// --- Rows, shared by both backends ----------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CourseRow {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub author: String,
    pub author_name: String,
    pub author_role: String,
    pub mine: i64,
    pub status: String,
    pub follows_book: Option<String>,
    pub copied_from_json: Option<String>,
    pub own_words_at: Option<String>,
    pub approved_json: Option<String>,
    pub approved_by: Option<String>,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<String>,
    pub submitted_at: Option<String>,
    pub exported_at: Option<String>,
    pub withdrawn_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct SummaryRow {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub author: String,
    pub author_name: String,
    pub mine: i64,
    pub status: String,
    pub follows_book: Option<String>,
    pub lessons: i64,
    pub items: i64,
    pub filled_lessons: i64,
    pub author_role: String,
    pub credit_name: Option<String>,
    pub levels_json: String,
    pub approved: i64,
    pub updated_at: String,
}

impl From<SummaryRow> for CourseSummary {
    fn from(r: SummaryRow) -> Self {
        CourseSummary {
            id: r.id,
            title: r.title,
            summary: r.summary,
            author: r.author,
            author_name: r.author_name,
            mine: r.mine != 0,
            status: r.status,
            follows_book: r.follows_book,
            lessons: r.lessons as u32,
            items: r.items as u32,
            filled_lessons: r.filled_lessons as u32,
            author_role: r.author_role,
            credit_name: r.credit_name,
            levels: serde_json::from_str(&r.levels_json).unwrap_or_default(),
            approved: r.approved != 0,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct LessonRow {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub note: String,
    pub textbook_lesson: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CourseItemRow {
    pub lesson_id: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub proposal_id: Option<i64>,
    pub title: String,
    pub subtitle: String,
    pub jlpt: Option<String>,
    pub loaded: i64,
    pub proposal_status: Option<String>,
}

impl From<CourseItemRow> for CourseItem {
    fn from(r: CourseItemRow) -> Self {
        let loaded = r.loaded != 0;
        CourseItem {
            course_kind: course_kind(&r.dataset, &r.kind).unwrap_or("other").into(),
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            title: r.title,
            subtitle: r.subtitle,
            jlpt: r.jlpt,
            loaded,
            // Once the point is in the data it is a normal item, whatever became of its proposal.
            proposal: match (r.proposal_id, r.proposal_status, loaded) {
                (Some(id), Some(status), false) => Some(ProposalState { id, status }),
                _ => None,
            },
        }
    }
}

/// A search hit: a loaded item.
#[derive(Debug, Deserialize)]
pub struct SearchRow {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub title: String,
    pub subtitle: String,
    pub jlpt: Option<String>,
}

impl From<SearchRow> for CourseItem {
    fn from(r: SearchRow) -> Self {
        CourseItem {
            course_kind: course_kind(&r.dataset, &r.kind).unwrap_or("other").into(),
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            title: r.title,
            subtitle: r.subtitle,
            jlpt: r.jlpt,
            loaded: true,
            proposal: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CourseCommentRow {
    pub id: i64,
    pub lesson_id: Option<String>,
    pub author_name: String,
    pub mine: i64,
    pub body: String,
    pub created_at: String,
    pub kind: String,
}

impl From<CourseCommentRow> for CourseComment {
    fn from(r: CourseCommentRow) -> Self {
        CourseComment {
            id: r.id,
            lesson_id: r.lesson_id,
            author_name: r.author_name,
            mine: r.mine != 0,
            body: r.body,
            created_at: r.created_at,
            kind: r.kind,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct KeyRow {
    pub key: String,
}

fn parse_json(text: Option<String>) -> Option<Value> {
    text.and_then(|t| serde_json::from_str(&t).ok())
}

/// A course with its lessons and items attached, in the rows' order.
pub fn assemble_course(
    row: CourseRow,
    lessons: Vec<LessonRow>,
    items: Vec<CourseItemRow>,
) -> Course {
    let mut by_lesson: BTreeMap<String, Vec<CourseItem>> = BTreeMap::new();
    for item in items {
        by_lesson
            .entry(item.lesson_id.clone())
            .or_default()
            .push(item.into());
    }
    Course {
        lessons: lessons
            .into_iter()
            .map(|l| Lesson {
                items: by_lesson.remove(&l.id).unwrap_or_default(),
                id: l.id,
                title: l.title,
                goal: l.goal,
                note: l.note,
                textbook_lesson: l.textbook_lesson,
            })
            .collect(),
        id: row.id,
        title: row.title,
        summary: row.summary,
        author: row.author,
        author_name: row.author_name,
        author_role: row.author_role,
        mine: row.mine != 0,
        status: row.status,
        follows_book: row.follows_book,
        copied_from: parse_json(row.copied_from_json),
        own_words_at: row.own_words_at,
        approved: parse_json(row.approved_json),
        approved_by: row.approved_by,
        approved_by_name: row.approved_by_name,
        approved_at: row.approved_at,
        submitted_at: row.submitted_at,
        exported_at: row.exported_at,
        withdrawn_at: row.withdrawn_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        comments: Vec::new(),
    }
}

// --- Saving an outline: the planning both backends share ------------------------------------------

/// A lesson of the outline as it will be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedLesson {
    pub id: String,
    pub position: i64,
    pub title: String,
    pub goal: String,
    pub note: String,
    pub textbook_lesson: Option<i64>,
    pub items: Vec<PlannedItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedItem {
    pub position: i64,
    pub target: Target,
    /// Kept from the stored row, so a reordered proposal item stays tied to its proposal.
    pub proposal_id: Option<i64>,
}

/// The `key` a `KeyRow` carries for an item (the unit separator can't occur in an id).
pub fn item_key(t: &Target) -> String {
    format!("{}\u{1f}{}\u{1f}{}", t.dataset, t.kind, t.item_id)
}

fn stored_key(lesson: &str, t: &Target) -> String {
    format!("{lesson}\u{1f}{}", item_key(t))
}

/// The keys the backend must check against `items`: every item that isn't already in that lesson of the
/// stored course.
pub fn keys_to_check(inputs: &[LessonInput], stored: &[CourseItemRow]) -> Vec<Target> {
    let kept = kept_set(stored);
    let mut seen = BTreeSet::new();
    let mut targets = Vec::new();
    for l in inputs {
        for t in &l.items {
            if !kept.contains(&stored_key(l.id.as_deref().unwrap_or(""), t))
                && seen.insert(item_key(t))
            {
                targets.push(t.clone());
            }
        }
    }
    targets
}

/// ?1 of `SELECT_LOADED_KEYS`: the targets as a JSON array of `{d, k, i}` (dataset, kind, item id).
pub fn targets_json(targets: &[Target]) -> String {
    let rows: Vec<Value> = targets
        .iter()
        .map(|t| serde_json::json!({ "d": t.dataset, "k": t.kind, "i": t.item_id }))
        .collect();
    Value::Array(rows).to_string()
}

/// The `targets` whose `item_key` is among the found `keys`, each once.
pub fn loaded_subset(targets: &[Target], keys: &[KeyRow]) -> Vec<Target> {
    let found: BTreeSet<&str> = keys.iter().map(|k| k.key.as_str()).collect();
    let mut seen = BTreeSet::new();
    targets
        .iter()
        .filter(|t| found.contains(item_key(t).as_str()) && seen.insert(item_key(t)))
        .cloned()
        .collect()
}

/// How many rows one bulk item insert carries.
pub const ITEM_CHUNK: usize = 250;

/// ?2 of `INSERT_LESSONS`: the planned lessons as a JSON array.
pub fn lessons_json(plan: &[PlannedLesson]) -> String {
    let rows: Vec<Value> = plan
        .iter()
        .map(|l| {
            serde_json::json!({ "id": l.id, "position": l.position, "title": l.title, "goal": l.goal,
                "note": l.note, "textbook_lesson": l.textbook_lesson })
        })
        .collect();
    Value::Array(rows).to_string()
}

/// ?2 of `INSERT_COURSE_ITEMS`, in chunks of `ITEM_CHUNK` rows so a statement stays small.
pub fn item_chunks_json(plan: &[PlannedLesson]) -> Vec<String> {
    let rows: Vec<Value> = plan
        .iter()
        .flat_map(|l| {
            l.items.iter().map(move |i| {
                serde_json::json!({ "lesson_id": l.id, "position": i.position,
                    "dataset": i.target.dataset, "kind": i.target.kind, "item_id": i.target.item_id,
                    "proposal_id": i.proposal_id })
            })
        })
        .collect();
    rows.chunks(ITEM_CHUNK)
        .map(|c| Value::Array(c.to_vec()).to_string())
        .collect()
}

fn kept_set(stored: &[CourseItemRow]) -> BTreeSet<String> {
    stored
        .iter()
        .map(|r| {
            let t = Target {
                dataset: r.dataset.clone(),
                kind: r.kind.clone(),
                item_id: r.item_id.clone(),
            };
            stored_key(&r.lesson_id, &t)
        })
        .collect()
}

/// Checks an outline and gives it ids and positions. `lesson_ids` are the course's stored lesson ids (a
/// lesson that keeps its id must be one of them), `stored` its current items and `loaded` the keys (from
/// `keys_to_check`) found in `items`. Lessons without an id get one from `new_id`; an item repeated within
/// a lesson is kept once.
pub fn plan_outline(
    inputs: &[LessonInput],
    lesson_ids: &BTreeSet<String>,
    stored: &[CourseItemRow],
    loaded: &BTreeSet<String>,
    new_id: &mut dyn FnMut() -> String,
) -> Result<Vec<PlannedLesson>, CourseError> {
    let kept = kept_set(stored);
    let proposals: BTreeMap<String, i64> = stored
        .iter()
        .filter_map(|r| {
            let t = Target {
                dataset: r.dataset.clone(),
                kind: r.kind.clone(),
                item_id: r.item_id.clone(),
            };
            r.proposal_id.map(|p| (stored_key(&r.lesson_id, &t), p))
        })
        .collect();

    let mut ids: BTreeSet<String> = BTreeSet::new();
    for l in inputs {
        if let Some(id) = &l.id {
            if !lesson_ids.contains(id) {
                return Err(CourseError::Invalid(format!("unknown lesson id {id:?}")));
            }
            if !ids.insert(id.clone()) {
                return Err(CourseError::Invalid(format!("lesson id {id:?} twice")));
            }
        }
    }

    let mut lessons = Vec::new();
    for (position, l) in inputs.iter().enumerate() {
        let id = match &l.id {
            Some(id) => id.clone(),
            None => loop {
                let id = new_id();
                if !lesson_ids.contains(&id) && ids.insert(id.clone()) {
                    break id;
                }
            },
        };
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        for t in &l.items {
            if course_kind(&t.dataset, &t.kind).is_none() {
                return Err(CourseError::Invalid(format!(
                    "{} can't be in a course",
                    t.audit_name()
                )));
            }
            let key = item_key(t);
            let stored_here = stored_key(&id, t);
            let in_course = l.id.is_some() && kept.contains(&stored_here);
            if !in_course && !loaded.contains(&key) {
                return Err(CourseError::NotLoaded(t.audit_name()));
            }
            if seen.insert(key) {
                items.push(PlannedItem {
                    position: items.len() as i64,
                    target: t.clone(),
                    proposal_id: if l.id.is_some() {
                        proposals.get(&stored_here).copied()
                    } else {
                        None
                    },
                });
            }
        }
        lessons.push(PlannedLesson {
            id,
            position: position as i64,
            title: l.title.clone(),
            goal: l.goal.clone(),
            note: l.note.clone(),
            textbook_lesson: l.textbook_lesson,
            items,
        });
    }
    Ok(lessons)
}

/// A fresh 6-character id (from `STABLE_ID_ALPHABET`) for a course or lesson; a course's caller retries
/// on `Conflict`.
pub fn new_course_id() -> String {
    crate::addition::random_stable_id()
}

/// A guarded write that changed nothing lost a race (the status moved on after the pre-check).
pub fn require_written(changes: usize, otherwise: CourseError) -> Result<(), CourseError> {
    if changes == 0 {
        Err(otherwise)
    } else {
        Ok(())
    }
}

/// How many times creating a course retries after an id collision.
pub const ID_TRIES: usize = 8;

// --- SQL ------------------------------------------------------------------------------------------

/// Appends the "course ?1 is a draft" condition to a statement's `WHERE`/`AND` head.
macro_rules! when_draft {
    ($head:literal) => {
        concat!(
            $head,
            " (SELECT status FROM courses WHERE id = ?1) = 'draft'"
        )
    };
}

/// ?1 viewer, ?2 course id.
pub const SELECT_COURSE: &str = concat!(
    "SELECT ",
    "c.id, c.title, c.summary, c.author, IFNULL(u.display_name, '') AS author_name, \
     IFNULL(u.public_role, 'native') AS author_role, (c.author = ?1) AS mine, c.status, c.follows_book, c.copied_from_json, c.own_words_at, c.approved_json, \
     c.approved_by, (SELECT a.display_name FROM users a WHERE a.email = c.approved_by) AS approved_by_name, \
     c.approved_at, c.submitted_at, c.exported_at, c.withdrawn_at, c.created_at, c.updated_at \
     FROM courses c LEFT JOIN users u ON u.email = c.author WHERE c.id = ?2"
);

/// ?1 course id: the course's lessons in order.
pub const SELECT_LESSONS: &str =
    "SELECT id, title, goal, note, textbook_lesson FROM course_lessons \
     WHERE course_id = ?1 ORDER BY position";

/// The JSON of an accepted proposal: the owner's edit when there is one, else what was proposed.
macro_rules! accepted_json {
    () => {
        "CASE WHEN s.status = 'accepted' AND i.item_id IS NULL \
         THEN IFNULL(s.admin_edit_json, s.proposed_json) END"
    };
}

/// ?1 course id: its items in lesson and item order, with the loaded item (if any) and proposal status. A
/// proposal that was accepted but isn't loaded yet gives its title and level from the accepted JSON.
pub const SELECT_COURSE_ITEMS: &str = concat!(
    "SELECT ci.lesson_id, ci.dataset, ci.kind, ci.item_id, ci.proposal_id, \
     COALESCE(i.title, json_extract(",
    accepted_json!(),
    ", '$.title'), s.item_title, ci.item_id) AS title, IFNULL(i.subtitle, '') AS subtitle, \
     COALESCE(i.jlpt, json_extract(",
    accepted_json!(),
    ", '$.jlpt')) AS jlpt, \
     (i.item_id IS NOT NULL) AS loaded, s.status AS proposal_status \
     FROM course_items ci JOIN course_lessons l ON l.course_id = ci.course_id AND l.id = ci.lesson_id \
     LEFT JOIN items i ON i.dataset = ci.dataset AND i.kind = ci.kind AND i.item_id = ci.item_id \
     LEFT JOIN suggestions s ON s.id = ci.proposal_id \
     WHERE ci.course_id = ?1 ORDER BY l.position, ci.position"
);

/// ?1 viewer, ?2 course id: the course's comments, oldest first.
pub const SELECT_COURSE_COMMENTS: &str = "SELECT c.id, c.lesson_id, IFNULL(u.display_name, '') AS author_name, \
     (c.author = ?1) AS mine, c.body, c.created_at, c.kind \
     FROM course_comments c LEFT JOIN users u ON u.email = c.author WHERE c.course_id = ?2 ORDER BY c.id";

/// ?1 viewer: every course, newest change first.
pub const SELECT_COURSES: &str =
    "SELECT c.id, c.title, c.summary, c.author, IFNULL(u.display_name, '') AS author_name, \
     (c.author = ?1) AS mine, c.status, c.follows_book, \
     (SELECT COUNT(*) FROM course_lessons l WHERE l.course_id = c.id) AS lessons, \
     (SELECT COUNT(*) FROM course_items i WHERE i.course_id = c.id) AS items, \
     (SELECT COUNT(*) FROM course_lessons l WHERE l.course_id = c.id AND \
       EXISTS (SELECT 1 FROM course_items i WHERE i.lesson_id = l.id)) AS filled_lessons, \
     IFNULL(u.public_role, 'native') AS author_role, u.public_name AS credit_name, \
     IFNULL(json_extract(c.approved_json, '$.levels'), '[]') AS levels_json, \
     (c.approved_json IS NOT NULL) AS approved, c.updated_at \
     FROM courses c LEFT JOIN users u ON u.email = c.author ORDER BY c.updated_at DESC, c.id";

/// ?1 `targets_json`: those that are loaded items, as `item_key`s. Joins on the three key columns so the
/// `items` primary key is used.
pub const SELECT_LOADED_KEYS: &str =
    "SELECT i.dataset || char(31) || i.kind || char(31) || i.item_id AS key \
     FROM json_each(?1) j JOIN items i ON i.dataset = json_extract(j.value, '$.d') \
     AND i.kind = json_extract(j.value, '$.k') AND i.item_id = json_extract(j.value, '$.i')";

/// ?1 JSON array of search texts, ?2 JSON array of `dataset/kind` pairs, ?3 limit: loaded items whose
/// title or subtitle contains any text, ignoring ASCII case.
pub const SEARCH_ITEMS: &str = "SELECT i.dataset, i.kind, i.item_id, i.title, i.subtitle, i.jlpt \
     FROM items i WHERE (i.dataset || '/' || i.kind) IN (SELECT value FROM json_each(?2)) \
     AND EXISTS (SELECT 1 FROM json_each(?1) q WHERE q.value <> '' AND \
       (instr(lower(i.title), lower(q.value)) > 0 OR instr(lower(i.subtitle), lower(q.value)) > 0)) \
     ORDER BY i.title, i.item_id LIMIT ?3";

/// `dataset/kind` pairs for the `kinds` a search names (all kinds when empty), as `SEARCH_ITEMS` ?2.
pub fn search_pairs(kinds: &[String]) -> String {
    let all: Vec<String> = COURSE_KINDS.iter().map(|k| k.to_string()).collect();
    let kinds = if kinds.is_empty() { &all } else { kinds };
    let pairs: Vec<String> = kinds
        .iter()
        .flat_map(|k| kind_targets(k))
        .map(|(d, k)| format!("{d}/{k}"))
        .collect();
    serde_json::to_string(&pairs).unwrap_or_else(|_| "[]".into())
}

/// ?1 JSON of a list of strings, for `SEARCH_ITEMS` ?1 and `SELECT_LOADED_KEYS` ?1.
pub fn json_list(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".into())
}

/// ?1 id, ?2 title, ?3 summary, ?4 author, ?5 follows_book, ?6 copied_from_json, ?7 now.
pub const INSERT_COURSE: &str = "INSERT INTO courses (id, title, summary, author, follows_book, copied_from_json, created_at, updated_at) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)";

/// ?1 id, ?2 title, ?3 summary, ?4 follows_book, ?5 now.
pub const UPDATE_COURSE_META: &str =
    "UPDATE courses SET title = ?2, summary = ?3, follows_book = ?4, updated_at = ?5 \
     WHERE id = ?1 AND status = 'draft'";

/// ?1 id, ?2 now: a saved outline touches the course.
pub const TOUCH_COURSE: &str =
    "UPDATE courses SET updated_at = ?2 WHERE id = ?1 AND status = 'draft'";

pub const DELETE_COURSE_ITEMS: &str =
    when_draft!("DELETE FROM course_items WHERE course_id = ?1 AND");
pub const DELETE_COURSE_LESSONS: &str =
    when_draft!("DELETE FROM course_lessons WHERE course_id = ?1 AND");

/// ?1 course, ?2 `lessons_json`: the whole outline's lessons in one statement.
pub const INSERT_LESSONS: &str = when_draft!(
    "INSERT INTO course_lessons (course_id, id, position, title, goal, note, textbook_lesson) \
     SELECT ?1, json_extract(value, '$.id'), json_extract(value, '$.position'), json_extract(value, '$.title'), \
     json_extract(value, '$.goal'), json_extract(value, '$.note'), json_extract(value, '$.textbook_lesson') \
     FROM json_each(?2) WHERE"
);

/// ?1 course, ?2 one chunk of `item_chunks_json`.
pub const INSERT_COURSE_ITEMS: &str = when_draft!(
    "INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id, proposal_id) \
     SELECT ?1, json_extract(value, '$.lesson_id'), json_extract(value, '$.position'), json_extract(value, '$.dataset'), \
     json_extract(value, '$.kind'), json_extract(value, '$.item_id'), json_extract(value, '$.proposal_id') \
     FROM json_each(?2) WHERE"
);

/// The most items a lesson holds.
pub const MAX_LESSON_ITEMS: i64 = 80;

/// ?1 course, ?2 lesson, ?3 dataset, ?4 kind, ?5 item id, ?6 proposal id, ?7 limit: the proposal's item goes
/// at the end of the lesson, if the course is still a draft, has the lesson, the lesson has room and the
/// item isn't in it already.
pub const INSERT_PROPOSAL_ITEM: &str = "INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id, proposal_id) \
     SELECT ?1, ?2, (SELECT IFNULL(MAX(position) + 1, 0) FROM course_items WHERE course_id = ?1 AND lesson_id = ?2), \
     ?3, ?4, ?5, ?6 \
     WHERE (SELECT status FROM courses WHERE id = ?1) = 'draft' \
     AND EXISTS (SELECT 1 FROM course_lessons WHERE course_id = ?1 AND id = ?2) \
     AND (SELECT COUNT(*) FROM course_items WHERE course_id = ?1 AND lesson_id = ?2) < ?7 \
     AND NOT EXISTS (SELECT 1 FROM course_items WHERE course_id = ?1 AND lesson_id = ?2 \
       AND dataset = ?3 AND kind = ?4 AND item_id = ?5)";

/// ?1 course, ?2 lesson, ?3 dataset, ?4 kind, ?5 item id, ?6 old proposal id or NULL, ?7 new proposal id: the item
/// in that lesson keeps its place and points at the new suggestion, if the course is still a draft and either the
/// old proposal was declined or withdrawn, or (?6 NULL) the item has no proposal and isn't in the data.
pub const MOVE_PROPOSAL_ITEM: &str = "UPDATE course_items SET proposal_id = ?7 \
     WHERE course_id = ?1 AND lesson_id = ?2 AND dataset = ?3 AND kind = ?4 AND item_id = ?5 \
     AND ((?6 IS NOT NULL AND proposal_id = ?6 \
           AND (SELECT status FROM suggestions WHERE id = ?6) IN ('declined', 'withdrawn')) \
       OR (?6 IS NULL AND proposal_id IS NULL \
           AND NOT EXISTS (SELECT 1 FROM items WHERE dataset = ?3 AND kind = ?4 AND item_id = ?5))) \
     AND (SELECT status FROM courses WHERE id = ?1) = 'draft'";

/// ?1 course, ?2 now: the link touches the course, after `INSERT_PROPOSAL_ITEM` wrote its row.
pub const TOUCH_AFTER_WRITE: &str =
    "UPDATE courses SET updated_at = ?2 WHERE id = ?1 AND status = 'draft' AND changes() > 0";

/// ?1 JSON array of suggestion ids: the courses holding them, for the inbox. One row per (proposal, lesson);
/// `lesson` counts from 1.
pub const SELECT_PROPOSAL_COURSES: &str = "SELECT ci.proposal_id AS proposal_id, c.id AS course_id, c.title AS title, \
     c.status AS status, c.author AS author, \
     1 + (SELECT COUNT(*) FROM course_lessons l2 WHERE l2.course_id = c.id AND l2.position < l.position) AS lesson \
     FROM course_items ci JOIN courses c ON c.id = ci.course_id \
     JOIN course_lessons l ON l.course_id = ci.course_id AND l.id = ci.lesson_id \
     WHERE ci.proposal_id IN (SELECT value FROM json_each(?1)) \
     ORDER BY ci.proposal_id, c.created_at, c.id, l.position";

/// A course holding a proposal, for the inbox. `author` is for the route's visibility check only.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ProposalCourse {
    pub proposal_id: i64,
    pub course_id: String,
    pub title: String,
    pub status: String,
    pub author: String,
    pub lesson: i64,
}

/// ?1 id, ?2 from, ?3 to, ?4 now, ?5 1 to record "nothing is copied from a textbook" (`own_words_at`).
pub const UPDATE_COURSE_STATUS: &str = "UPDATE courses SET status = ?3, updated_at = ?4, \
     own_words_at = CASE WHEN ?5 = 1 THEN ?4 ELSE own_words_at END, \
     submitted_at = CASE WHEN ?3 = 'in_review' THEN ?4 ELSE submitted_at END, \
     withdrawn_at = CASE WHEN ?3 = 'withdrawn' THEN ?4 ELSE withdrawn_at END \
     WHERE id = ?1 AND status = ?2";

// The review writes below are batches whose statements follow one another: each after the first runs only
// `WHERE changes() > 0`, that is, only if the statement before it wrote a row (SQLite's `changes()` is the
// last write's count, and an upsert that writes counts 1). So a guarded write that lost a race leaves no
// comment, read mark or audit row behind. The caller checks the first statement's change count.

/// ?1 id, ?2 snapshot JSON, ?3 approver, ?4 now, ?5 the `updated_at` the approver read: in review,
/// still that version, and not the approver's own course.
pub const APPROVE_COURSE: &str =
    "UPDATE courses SET status = 'approved', approved_json = ?2, approved_by = ?3, \
     approved_at = ?4, updated_at = ?4 WHERE id = ?1 AND status = 'in_review' AND author <> ?3 \
     AND updated_at = ?5";

/// ?1 id, ?2 now, ?3 the one asking, ?4 the `updated_at` the reviewer read: back to a draft; the approved
/// snapshot, if any, is kept.
pub const ASK_CHANGES: &str = "UPDATE courses SET status = 'draft', updated_at = ?2 \
     WHERE id = ?1 AND status = 'in_review' AND author <> ?3 AND updated_at = ?4";

/// ?1 course, ?2 author, ?3 body, ?4 now: the "changes asked" message, after the write that returned the course.
pub const INSERT_COMMENT_AFTER_WRITE: &str =
    "INSERT INTO course_comments (course_id, lesson_id, author, body, created_at, kind) \
     SELECT ?1, NULL, ?2, ?3, ?4, 'changes' WHERE changes() > 0";

/// The same for a comment on its own: only on a course in review or approved, and on a lesson it has.
pub const INSERT_COURSE_COMMENT: &str = "INSERT INTO course_comments (course_id, lesson_id, author, body, created_at) \
     SELECT ?1, ?2, ?3, ?4, ?5 WHERE (SELECT status FROM courses WHERE id = ?1) IN ('in_review', 'approved') \
     AND (?2 IS NULL OR EXISTS (SELECT 1 FROM course_lessons WHERE course_id = ?1 AND id = ?2))";

/// ?1 user, ?2 course, ?3 now: the writer has read the course (their own action is never news to them).
pub const READ_COURSE_AFTER_WRITE: &str = "INSERT INTO course_reads (user, course_id, read_at) \
     SELECT ?1, ?2, ?3 WHERE changes() > 0 \
     ON CONFLICT (user, course_id) DO UPDATE SET read_at = MAX(read_at, excluded.read_at)";

/// ?1 now, ?2 actor, ?3 action, ?4 target, ?5 detail.
pub const AUDIT_AFTER_WRITE: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, ?3, ?4, ?5 WHERE changes() > 0";

/// A never-exported draft goes with its lessons, items and comments. Children first; each is guarded by
/// the course still being a never-exported draft, and the course row goes last.
pub const DELETE_DRAFT_ITEMS: &str = "DELETE FROM course_items WHERE course_id = ?1 AND \
     EXISTS (SELECT 1 FROM courses WHERE id = ?1 AND status = 'draft' AND exported_at IS NULL)";
pub const DELETE_DRAFT_LESSONS: &str = "DELETE FROM course_lessons WHERE course_id = ?1 AND \
     EXISTS (SELECT 1 FROM courses WHERE id = ?1 AND status = 'draft' AND exported_at IS NULL)";
pub const DELETE_DRAFT_COMMENTS: &str = "DELETE FROM course_comments WHERE course_id = ?1 AND \
     EXISTS (SELECT 1 FROM courses WHERE id = ?1 AND status = 'draft' AND exported_at IS NULL)";
pub const DELETE_DRAFT_READS: &str = "DELETE FROM course_reads WHERE course_id = ?1 AND \
     EXISTS (SELECT 1 FROM courses WHERE id = ?1 AND status = 'draft' AND exported_at IS NULL)";
pub const DELETE_DRAFT: &str =
    "DELETE FROM courses WHERE id = ?1 AND status = 'draft' AND exported_at IS NULL";

/// ?1 now, ?2 actor, ?3 action, ?4 target, ?5 detail, ?6 course id: the audit row of a write that left the
/// course's `updated_at` at `now`; nothing is logged if the write didn't happen.
pub const INSERT_COURSE_AUDIT: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, ?3, ?4, ?5 WHERE EXISTS (SELECT 1 FROM courses WHERE id = ?6 AND updated_at = ?1)";

/// The same for a delete: logged only once the course is gone.
pub const INSERT_COURSE_DELETE_AUDIT: &str =
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (SELECT 1 FROM courses WHERE id = ?6)";

/// How the audit log names a course.
pub fn audit_target(id: &str) -> String {
    format!("course/{id}")
}

// --- The trait ------------------------------------------------------------------------------------

#[allow(async_fn_in_trait)]
pub trait CourseStore {
    /// A new draft owned by `by`; returns its id. Audit `course.create`.
    async fn create_course(
        &self,
        new: &NewCourse,
        by: &str,
        now: &str,
    ) -> Result<String, CourseError>;

    /// The course whatever its status (who may see it is the routes' call); `viewer` sets `mine`.
    async fn course(&self, id: &str, viewer: &str) -> Result<Option<Course>, CourseError>;

    async fn courses(&self, viewer: &str) -> Result<Vec<CourseSummary>, CourseError>;

    /// A draft's title, summary and book. Audit `course.save`.
    async fn save_course_meta(
        &self,
        id: &str,
        meta: &CourseMeta,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// A draft's title, summary and book together with its whole outline, in ONE batch: all or nothing.
    /// Audit `course.save` and `course.outline`.
    async fn save_outline(
        &self,
        course_id: &str,
        meta: &CourseMeta,
        lessons: &[LessonInput],
        by: &str,
        now: &str,
    ) -> Result<Vec<String>, CourseError>;

    /// Replaces a draft's whole outline in one batch (lesson ids, order, fields, items); returns the
    /// lesson ids in order. Audit `course.outline`.
    async fn save_lessons(
        &self,
        course_id: &str,
        lessons: &[LessonInput],
        by: &str,
        now: &str,
    ) -> Result<Vec<String>, CourseError>;

    /// Which of `targets` are loaded items, in one query.
    async fn loaded_targets(&self, targets: &[Target]) -> Result<Vec<Target>, CourseError>;

    /// Deletes a never-exported draft with its lessons, items and comments. Audit `course.delete`.
    async fn delete_draft(&self, id: &str, by: &str, now: &str) -> Result<(), CourseError>;

    /// Moves a course from one status to another (`Conflict` when it isn't in `from`). `own_words` records
    /// the author's "nothing is copied from a textbook" tick. Audit `course.status`.
    async fn set_status(
        &self,
        id: &str,
        from: &str,
        to: &str,
        own_words: bool,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// In review to approved, storing `snapshot` as the version that ships; `Conflict` unless it is in review,
    /// still at `version`, and `by` isn't its author. `version` is the `updated_at` of the course `by` had on
    /// screen, sent with the decision: the route must build `snapshot` from that same version, and must not
    /// pass the `updated_at` it just read instead. Audit `course.approve`; `by` has read the course.
    async fn approve_course(
        &self,
        id: &str,
        snapshot: &Value,
        version: &str,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// In review back to a draft with the reviewer's `comment` (`Conflict` unless it is in review, still at
    /// `version` (the `updated_at` of the course `by` had on screen, as for `approve_course`), and `by` isn't
    /// its author). Audit `course.changes`; `by` has read the course.
    async fn ask_changes(
        &self,
        id: &str,
        comment: &str,
        version: &str,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// A comment on the course or one of its lessons; `Conflict` unless the course is in review or approved
    /// (and has that lesson). Audit `course.comment`; `by` has read the course.
    async fn add_course_comment(
        &self,
        id: &str,
        lesson_id: Option<&str>,
        body: &str,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// Puts a grammar proposal's item at the end of a draft's lesson (`proposal_id` is its suggestion) and
    /// touches the course, with its audit row, in one batch. `Conflict` when nothing was written: the course
    /// isn't a draft any more, the lesson is gone or full, or the item is already in it.
    async fn link_proposal(
        &self,
        course_id: &str,
        lesson_id: &str,
        target: &Target,
        proposal_id: i64,
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// Points a lesson's item at a new suggestion in place of its declined or withdrawn one (or, with no old
    /// one, of none, for an item that left the data), touching the course with its audit row in one batch
    /// (`proposals` are the old and the new suggestion ids). `Conflict` when nothing was written: not a draft
    /// any more, or the old proposal isn't dead or isn't the item's, or there was none and the item has one.
    async fn move_proposal(
        &self,
        course_id: &str,
        lesson_id: &str,
        target: &Target,
        proposals: (Option<i64>, i64),
        by: &str,
        now: &str,
    ) -> Result<(), CourseError>;

    /// The courses (and lessons) holding these proposals, in one query.
    async fn proposal_courses(&self, ids: &[i64]) -> Result<Vec<ProposalCourse>, CourseError>;

    /// Loaded items of the course kinds `kinds` (all when empty) whose title or subtitle contains any of
    /// `queries`, at most `limit`.
    async fn search_items(
        &self,
        queries: &[String],
        kinds: &[String],
        limit: u32,
    ) -> Result<Vec<CourseItem>, CourseError>;
}
