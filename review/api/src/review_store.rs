//! What reviewers do: approvals, suggestions, comments, queues and skips. As in `store.rs`, the SQL is
//! written once here and run by both the D1 store and the SQLite store the tests use.
//!
//! Every row names its target as `(dataset, kind, item_id)` and copies in the entry id and title, so it
//! keeps rendering after the item leaves the data. Whether an approval is current, and whether a
//! suggestion is stale or its item gone, is computed on read against `items.content_hash`.
//!
//! Both backends read rows into the `*Row` structs below (D1 through serde, SQLite by column name), so
//! turning rows into the API's types happens once, here.

use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
}

impl Target {
    /// How the audit log names a target.
    pub fn audit_name(&self) -> String {
        format!("{}/{}/{}", self.dataset, self.kind, self.item_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Approval {
    pub kind: String,
    pub item_id: String,
    pub reviewer_name: String,
    pub mine: bool,
    /// The approval's hash is the item's current hash.
    pub current: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub author_name: String,
    /// The viewer wrote it.
    pub mine: bool,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub id: i64,
    pub action: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub item_title: String,
    pub author_name: String,
    pub mine: bool,
    pub status: String,
    pub base_hash: String,
    pub proposed: Option<Value>,
    pub furigana: Option<Value>,
    pub dropped_blanks: u32,
    pub comment: String,
    pub admin_edit: Option<Value>,
    pub created_at: String,
    pub decided_at: Option<String>,
    /// The item changed since the suggestion was made.
    pub stale: bool,
    /// The item (an addition: its parent) is no longer in the loaded data.
    pub gone: bool,
    /// An addition's parent; `None` otherwise and for a new entry.
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    /// An addition whose new item is now among the loaded items (after export and reload).
    pub landed: bool,
    /// When the viewer last saw this thread; `None` when they never have (they aren't in it).
    pub last_read: Option<String>,
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueueSummary {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub total: u32,
    /// Done for the asking reviewer (see `ReviewStore::queue`).
    pub done: u32,
    pub with_suggestion: u32,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueueItem {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub title: String,
    pub note: String,
    pub position: i64,
    pub gone: bool,
    /// `"approved"`, `"suggested"` or `"skipped"`, for the asking reviewer.
    pub mine: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSuggestion {
    pub action: String,
    pub target: Target,
    pub entry_id: String,
    pub item_title: String,
    pub base_hash: String,
    pub proposed_json: Option<String>,
    pub furigana_json: Option<String>,
    pub dropped_blanks: u32,
    pub comment: String,
    /// An addition's parent: `None` for a change, removal, note or new entry.
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    /// An addition's item without its ids, so a double tap finds the first one.
    pub fingerprint: Option<String>,
}

/// Which items a queue holds. Empty lists mean "any"; `ids` match `item_id` exactly within the dataset.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueueFilter {
    pub dataset: String,
    pub kinds: Vec<String>,
    pub jlpt: Vec<String>,
    pub never_approved: bool,
    pub ids: Vec<String>,
}

impl QueueFilter {
    /// The filter's bind values, in the order `FILTER_WHERE` numbers them from `?1`.
    pub fn binds(&self) -> (String, String, String, i64, String) {
        let list = |v: &Vec<String>| serde_json::to_string(v).unwrap_or_else(|_| "[]".into());
        (
            self.dataset.clone(),
            list(&self.kinds),
            list(&self.jlpt),
            self.never_approved as i64,
            list(&self.ids),
        )
    }
}

// --- Rows, shared by both backends ---------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct HashRow {
    pub content_hash: String,
    pub entry_id: String,
    pub title: String,
}

/// One target of an entry, as `GET /api/review` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub kind: String,
    pub item_id: String,
    pub content_hash: String,
}

#[derive(Debug, Deserialize)]
pub struct ItemIdRow {
    pub item_id: String,
}

#[derive(Debug, Deserialize)]
pub struct IdRow {
    pub id: i64,
}

#[derive(Debug, Deserialize)]
pub struct TextIdRow {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct NRow {
    pub n: i64,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalRow {
    pub kind: String,
    pub item_id: String,
    pub reviewer_name: String,
    pub mine: i64,
    pub current: i64,
    pub created_at: String,
}

impl From<ApprovalRow> for Approval {
    fn from(r: ApprovalRow) -> Self {
        Approval {
            kind: r.kind,
            item_id: r.item_id,
            reviewer_name: r.reviewer_name,
            mine: r.mine != 0,
            current: r.current != 0,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SuggestionRow {
    pub id: i64,
    pub action: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub item_title: String,
    pub author: String,
    pub author_name: String,
    pub mine: i64,
    pub status: String,
    pub base_hash: String,
    pub proposed_json: Option<String>,
    pub furigana_json: Option<String>,
    pub dropped_blanks: i64,
    pub comment: String,
    pub admin_edit_json: Option<String>,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub stale: i64,
    pub gone: i64,
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    pub landed: i64,
    pub last_read: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommentRow {
    pub suggestion_id: i64,
    pub author_name: String,
    pub mine: i64,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct QueueRow {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub total: i64,
    pub done: i64,
    pub with_suggestion: i64,
    pub archived: i64,
}

impl From<QueueRow> for QueueSummary {
    fn from(r: QueueRow) -> Self {
        QueueSummary {
            id: r.id,
            title: r.title,
            description: r.description,
            total: r.total as u32,
            done: r.done as u32,
            with_suggestion: r.with_suggestion as u32,
            archived: r.archived != 0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct QueueItemRow {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub title: String,
    pub note: String,
    pub position: i64,
    pub gone: i64,
    pub mine: Option<String>,
}

impl From<QueueItemRow> for QueueItem {
    fn from(r: QueueItemRow) -> Self {
        QueueItem {
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            entry_id: r.entry_id,
            title: r.title,
            note: r.note,
            position: r.position,
            gone: r.gone != 0,
            mine: r.mine,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CountRow {
    pub entry_id: String,
    pub approved: i64,
    pub open: i64,
}

#[derive(Debug, Deserialize)]
pub struct StatusRow {
    pub status: String,
    pub author: String,
}

fn parse_json(text: Option<String>) -> Option<Value> {
    text.and_then(|t| serde_json::from_str(&t).ok())
}

/// Suggestions with their comments attached, in the rows' order.
pub fn assemble(rows: Vec<SuggestionRow>, comments: Vec<CommentRow>) -> Vec<Suggestion> {
    rows.into_iter()
        .map(|r| Suggestion {
            comments: comments
                .iter()
                .filter(|c| c.suggestion_id == r.id)
                .map(|c| Comment {
                    author_name: c.author_name.clone(),
                    mine: c.mine != 0,
                    body: c.body.clone(),
                    created_at: c.created_at.clone(),
                })
                .collect(),
            id: r.id,
            action: r.action,
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            entry_id: r.entry_id,
            item_title: r.item_title,
            author_name: r.author_name,
            mine: r.mine != 0,
            status: r.status,
            base_hash: r.base_hash,
            proposed: parse_json(r.proposed_json),
            furigana: parse_json(r.furigana_json),
            dropped_blanks: r.dropped_blanks as u32,
            comment: r.comment,
            admin_edit: parse_json(r.admin_edit_json),
            created_at: r.created_at,
            decided_at: r.decided_at,
            stale: r.stale != 0,
            gone: r.gone != 0,
            parent_kind: r.parent_kind,
            parent_id: r.parent_id,
            landed: r.landed != 0,
            last_read: r.last_read,
        })
        .collect()
}

// --- SQL ------------------------------------------------------------------------------------------

/// ?1 dataset, ?2 entry id: the entry and its parts in file order.
/// A stamp the owner made, waiting for export. `by` is the reviewer's public role when stamped; `name` is
/// their public name now (they can change it until export); `reviewer_name` is their site name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub id: i64,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub item_title: String,
    pub content_hash: String,
    pub by: String,
    pub name: Option<String>,
    pub reviewer_name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStamp {
    pub target: Target,
    pub entry_id: String,
    pub item_title: String,
    pub content_hash: String,
    pub by_role: String,
    pub reviewer: String,
}

/// Whether an entry can be stamped: parts without a current approval, open suggestions on it, and the most
/// senior reviewer among its current approvals (by public role, then the earliest approval).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StampReadiness {
    pub missing: i64,
    pub open: i64,
    pub reviewer: Option<String>,
    pub reviewer_role: Option<String>,
    pub content_hash: Option<String>,
    pub title: Option<String>,
}

macro_rules! stamp_columns {
    () => {
        "SELECT s.id, s.dataset, s.kind, s.item_id, s.entry_id, s.item_title, s.content_hash, \
     s.by_role AS \"by\", u.public_name AS name, IFNULL(u.display_name, '') AS reviewer_name, s.created_at \
     FROM stamps s LEFT JOIN users u ON u.email = s.reviewer "
    };
}
/// ?1–?3 the target.
pub const SELECT_PENDING_STAMP: &str = concat!(
    stamp_columns!(),
    "WHERE s.dataset = ?1 AND s.kind = ?2 AND s.item_id = ?3 AND s.exported_at IS NULL"
);
/// What a stamp on the target (?1 dataset, ?2 kind, ?3 item id) vouches for, as a condition on the row alias
/// given: an entry's stamp covers the whole entry except a verb's examples, which carry their own stamps; any
/// other stamp (a verb example's) covers just that item. Mirrors `scripts/review_export.covers`.
macro_rules! covered {
    ($a:literal) => {
        concat!(
            $a,
            ".dataset = ?1 AND ((?2 = 'entry' AND ",
            $a,
            ".entry_id = ?3 AND NOT (",
            $a,
            ".dataset = 'verbs' AND ",
            $a,
            ".kind = 'example')) OR (?2 <> 'entry' AND ",
            $a,
            ".kind = ?2 AND ",
            $a,
            ".item_id = ?3))"
        )
    };
}
/// The current approvals of what a stamp covers, most senior reviewer first. ?1–?3 the target.
macro_rules! senior_approval {
    () => {
        concat!(
            "FROM approvals a \
     JOIN items i ON i.dataset = a.dataset AND i.kind = a.kind AND i.item_id = a.item_id AND i.content_hash = a.content_hash \
     JOIN users u ON u.email = a.reviewer WHERE ",
            covered!("i"),
            " ORDER BY CASE u.public_role WHEN 'owner' THEN 0 WHEN 'teacher' THEN 1 ELSE 2 END, a.created_at, a.reviewer LIMIT 1"
        )
    };
}
/// ?1–?3 the target.
pub const SELECT_STAMP_READINESS: &str = concat!(
    "SELECT (SELECT COUNT(*) FROM items i WHERE ",
    covered!("i"),
    " AND NOT EXISTS \
     (SELECT 1 FROM approvals a WHERE a.dataset = i.dataset AND a.kind = i.kind AND a.item_id = i.item_id \
     AND a.content_hash = i.content_hash)) AS missing, \
     (SELECT COUNT(*) FROM suggestions s WHERE ",
    covered!("s"),
    " AND s.status = 'open') AS open, \
     (SELECT a.reviewer ",
    senior_approval!(),
    ") AS reviewer, (SELECT u.public_role ",
    senior_approval!(),
    ") AS reviewer_role, \
     (SELECT content_hash FROM items WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3) AS content_hash, \
     (SELECT title FROM items WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3) AS title"
);
/// An accepted suggestion as export reads it: the item to write (the owner's edit, else the reviewer's),
/// and how its author is credited. Never the author's email.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportRow {
    pub id: i64,
    pub action: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    pub item_title: String,
    pub item_json: Option<String>,
    pub furigana_json: Option<String>,
    pub comment: String,
    pub credit_role: String,
    pub credit_name: Option<String>,
    pub decided_at: Option<String>,
    /// A change whose target's hash is no longer the one it was built on.
    pub stale: i64,
}

pub const SELECT_EXPORT_SUGGESTIONS: &str = "SELECT s.id, s.action, s.dataset, s.kind, s.item_id, s.entry_id, \
     s.parent_kind, s.parent_id, s.item_title, IFNULL(s.admin_edit_json, s.proposed_json) AS item_json, \
     s.furigana_json, s.comment, IFNULL(u.public_role, 'native') AS credit_role, u.public_name AS credit_name, \
     s.decided_at, (s.action = 'change' AND i.content_hash IS NOT NULL AND i.content_hash <> s.base_hash) AS stale \
     FROM suggestions s LEFT JOIN users u ON u.email = s.author \
     LEFT JOIN items i ON i.dataset = s.dataset AND i.kind = s.kind AND i.item_id = s.item_id \
     WHERE s.status = 'accepted' AND s.exported_at IS NULL ORDER BY s.id";
pub const SELECT_EXPORT_STAMPS: &str = concat!(
    stamp_columns!(),
    "WHERE s.exported_at IS NULL ORDER BY s.id"
);
/// ?1 a JSON array of ids, ?2 now. Only accepted, not yet exported suggestions change.
pub const MARK_SUGGESTIONS_EXPORTED: &str = "UPDATE suggestions SET exported_at = ?2 \
     WHERE id IN (SELECT value FROM json_each(?1)) AND status = 'accepted' AND exported_at IS NULL";
/// ?1 a JSON array of ids, ?2 now.
pub const MARK_STAMPS_EXPORTED: &str = "UPDATE stamps SET exported_at = ?2 \
     WHERE id IN (SELECT value FROM json_each(?1)) AND exported_at IS NULL";

/// Something ready for the owner's stamp: an entry, or a verb example (`kind`), with the entry it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyEntry {
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub entry_title: String,
    pub title: String,
}

/// Entries of the stamped datasets, and verb examples, ready for the owner's stamp: everything the stamp
/// covers (`covered!`) approved at its current hash, nothing open, no pending stamp, and no stamp in the
/// published data already.
pub const SELECT_READY_TO_STAMP: &str = "SELECT dataset, kind, item_id, entry_id, entry_title, title FROM ( \
     SELECT e.dataset, e.kind, e.item_id, e.entry_id, e.title AS entry_title, e.title, e.position AS entry_pos, \
       e.position FROM items e \
     WHERE e.kind = 'entry' AND e.dataset IN ('counters', 'grammar', 'verbs', 'words') \
     AND json_extract(e.json, '$.review') IS NULL \
     AND NOT EXISTS (SELECT 1 FROM items i WHERE i.dataset = e.dataset AND i.entry_id = e.item_id \
       AND NOT (i.dataset = 'verbs' AND i.kind = 'example') AND NOT EXISTS \
       (SELECT 1 FROM approvals a WHERE a.dataset = i.dataset AND a.kind = i.kind AND a.item_id = i.item_id \
        AND a.content_hash = i.content_hash)) \
     AND NOT EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = e.dataset AND s.entry_id = e.item_id \
       AND NOT (s.dataset = 'verbs' AND s.kind = 'example') AND s.status = 'open') \
     AND NOT EXISTS (SELECT 1 FROM stamps t WHERE t.dataset = e.dataset AND t.kind = 'entry' \
       AND t.item_id = e.item_id AND t.exported_at IS NULL) \
     UNION ALL \
     SELECT x.dataset, x.kind, x.item_id, x.entry_id, p.title AS entry_title, x.title, p.position AS entry_pos, \
       x.position FROM items x JOIN items p ON p.dataset = x.dataset AND p.kind = 'entry' AND p.item_id = x.entry_id \
     WHERE x.dataset = 'verbs' AND x.kind = 'example' AND json_extract(x.json, '$.review') IS NULL \
     AND EXISTS (SELECT 1 FROM approvals a WHERE a.dataset = x.dataset AND a.kind = x.kind \
       AND a.item_id = x.item_id AND a.content_hash = x.content_hash) \
     AND NOT EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = x.dataset AND s.kind = 'example' \
       AND s.item_id = x.item_id AND s.status = 'open') \
     AND NOT EXISTS (SELECT 1 FROM stamps t WHERE t.dataset = x.dataset AND t.kind = 'example' \
       AND t.item_id = x.item_id AND t.exported_at IS NULL) \
     ) ORDER BY dataset, entry_pos, position";
/// ?1–?3 target, ?4 entry id, ?5 title, ?6 hash, ?7 role, ?8 reviewer, ?9 by, ?10 now.
pub const INSERT_STAMP: &str =
    "INSERT INTO stamps (dataset, kind, item_id, entry_id, item_title, content_hash, \
     by_role, reviewer, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
     ON CONFLICT (dataset, kind, item_id) WHERE exported_at IS NULL DO NOTHING";
/// ?1–?3 the target.
pub const DELETE_PENDING_STAMP: &str =
    "DELETE FROM stamps WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3 AND exported_at IS NULL";

pub const SELECT_PARTS: &str = "SELECT kind, item_id, content_hash FROM items WHERE dataset = ?1 AND entry_id = ?2 ORDER BY position";

pub const SELECT_HASH: &str = "SELECT content_hash, entry_id, title FROM items WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3";

/// ?1–?3 the target, ?4 reviewer, ?5 hash, ?6 now. Takes the entry id from `items`; a second approval
/// by the same reviewer replaces the first.
pub const UPSERT_APPROVAL: &str = "INSERT INTO approvals (dataset, kind, item_id, entry_id, reviewer, content_hash, created_at) \
     SELECT ?1, ?2, ?3, entry_id, ?4, ?5, ?6 FROM items WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3 \
     ON CONFLICT (dataset, kind, item_id, reviewer) DO UPDATE SET content_hash = excluded.content_hash, created_at = excluded.created_at";
pub const DELETE_APPROVAL: &str =
    "DELETE FROM approvals WHERE dataset = ?1 AND kind = ?2 AND item_id = ?3 AND reviewer = ?4";

/// ?1 action, ?2–?4 target, ?5 author, ?6 proposed, ?7 furigana, ?8 comment.
pub const SELECT_IDENTICAL_OPEN: &str = "SELECT id FROM suggestions WHERE action = ?1 AND dataset = ?2 AND kind = ?3 \
     AND item_id = ?4 AND author = ?5 AND status = 'open' AND IFNULL(proposed_json, '') = IFNULL(?6, '') \
     AND IFNULL(furigana_json, '') = IFNULL(?7, '') AND comment = ?8 ORDER BY id LIMIT 1";
/// An identical open addition: same author, dataset, kind, parent and item (ids aside). ?1 dataset,
/// ?2 kind, ?3 parent id, ?4 author, ?5 fingerprint, ?6 furigana, ?7 comment.
pub const SELECT_IDENTICAL_ADD: &str = "SELECT id FROM suggestions WHERE action = 'add' AND dataset = ?1 AND kind = ?2 \
     AND IFNULL(parent_id, '') = IFNULL(?3, '') AND author = ?4 AND status = 'open' AND fingerprint = ?5 \
     AND IFNULL(furigana_json, '') = IFNULL(?6, '') AND comment = ?7 ORDER BY id LIMIT 1";
/// ?1 dataset, ?2 id: a loaded item, or an open or accepted addition, already uses it.
pub const SELECT_ID_IN_USE: &str = "SELECT 1 AS id FROM items WHERE dataset = ?1 AND item_id = ?2 \
     UNION ALL SELECT 1 AS id FROM suggestions WHERE dataset = ?1 AND item_id = ?2 AND action = 'add' \
     AND status IN ('open', 'accepted') LIMIT 1";
/// ?1 dataset: every loaded item's id.
pub const SELECT_LOADED_IDS: &str = "SELECT item_id FROM items WHERE dataset = ?1";
/// ?1 dataset: the ids of open and accepted additions.
pub const SELECT_SUGGESTED_IDS: &str =
    "SELECT item_id FROM suggestions WHERE dataset = ?1 AND action = 'add' \
     AND status IN ('open', 'accepted')";
/// ?1 dataset, ?2 kind, ?3 item id.
pub const SELECT_OPEN_ADD: &str =
    "SELECT id FROM suggestions WHERE action = 'add' AND dataset = ?1 AND kind = ?2 \
     AND item_id = ?3 AND status = 'open' ORDER BY id LIMIT 1";
pub const INSERT_SUGGESTION: &str =
    "INSERT INTO suggestions (action, dataset, kind, item_id, entry_id, item_title, base_hash, \
     proposed_json, furigana_json, dropped_blanks, comment, author, created_at, parent_kind, parent_id, fingerprint) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16) RETURNING id";
/// The audit row for the suggestion just inserted by ?2 in this batch: ?1 now, ?2 author, ?3 detail.
pub const INSERT_SUGGESTION_AUDIT: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, 'suggestion.add', 'suggestion/' || MAX(id), ?3 FROM suggestions WHERE author = ?2";

pub const SELECT_STATUS: &str = "SELECT status, author FROM suggestions WHERE id = ?1";
/// ?1 id, ?2 author, ?3 now.
pub const WITHDRAW: &str =
    "UPDATE suggestions SET status = 'withdrawn', decided_at = ?3, decided_by = ?2 \
     WHERE id = ?1 AND author = ?2 AND status = 'open'";
/// ?1 id, ?2 status, ?3 admin edit, ?4 by, ?5 now, ?6 the owner's furigana (replaces the reviewer's
/// when set), ?7 the hash the owner's edit was built on (replaces the reviewer's base, so export can tell
/// whether the data moved on since).
/// What an accept with the owner's edit stores: the edited item, the owner's readings (replacing the
/// reviewer's), and the hash of the data the edit was built on (replacing the reviewer's base).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnerEdit<'a> {
    pub item_json: Option<&'a str>,
    pub furigana_json: Option<&'a str>,
    pub base_hash: Option<&'a str>,
    /// The target's JSON at the decision (what "Your contributions" strikes through once an accept
    /// ships, and what a decline was declined against). Not an edit, but it travels with the decision.
    pub before_json: Option<&'a str>,
}

/// ?8 the target's JSON when decided (NULL when it isn't in the data).
pub const DECIDE: &str =
    "UPDATE suggestions SET status = ?2, admin_edit_json = ?3, decided_by = ?4, \
     decided_at = ?5, furigana_json = IFNULL(?6, furigana_json), base_hash = IFNULL(?7, base_hash), \
     before_json = ?8 WHERE id = ?1 AND status = 'open'";
/// A decision's audit row, written before `DECIDE` in the same batch and only while the suggestion is
/// still open, so a decision that loses a race to another tab logs nothing. ?1 now, ?2 by, ?3 action,
/// ?4 detail, ?5 id.
pub const INSERT_DECIDE_AUDIT: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, ?3, 'suggestion/' || id, ?4 FROM suggestions WHERE id = ?5 AND status = 'open'";
/// The other suggestions an accept supersedes, in the accept's batch after its own statements: each runs
/// only while the accept (?4) went through at this `now` by this decider, and only on a suggestion still
/// open. ?1 now, ?2 by, ?3 id, ?4 the accepted id, ?5 the comment.
macro_rules! accepted_here {
    () => {
        "EXISTS (SELECT 1 FROM suggestions m WHERE m.id = ?4 AND m.status = 'accepted' \
         AND m.decided_by = ?2 AND m.decided_at = ?1)"
    };
}
pub const INSERT_SUPERSEDED_AUDIT: &str = concat!(
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, 'suggestion.decline', 'suggestion/' || id, '' FROM suggestions \
     WHERE id = ?3 AND status = 'open' AND ",
    accepted_here!()
);
/// Records the accepted one's `before_json` too: the same item, read at the same moment.
pub const DECLINE_SUPERSEDED: &str = concat!(
    "UPDATE suggestions SET status = 'declined', decided_by = ?2, decided_at = ?1, \
     before_json = (SELECT m.before_json FROM suggestions m WHERE m.id = ?4) \
     WHERE id = ?3 AND status = 'open' AND ",
    accepted_here!()
);
/// After `DECLINE_SUPERSEDED`: the reason, only where that decline happened.
pub const INSERT_SUPERSEDED_COMMENT: &str = concat!(
    "INSERT INTO comments (suggestion_id, author, body, created_at) SELECT ?3, ?2, ?5, ?1 \
     WHERE EXISTS (SELECT 1 FROM suggestions WHERE id = ?3 AND status = 'declined' \
     AND decided_by = ?2 AND decided_at = ?1) AND ",
    accepted_here!()
);
/// As `INSERT_DECIDE_AUDIT`, for `WITHDRAW`: ?1 now, ?2 author, ?3 id.
pub const INSERT_WITHDRAW_AUDIT: &str =
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, 'suggestion.withdraw', 'suggestion/' || id, '' FROM suggestions \
     WHERE id = ?3 AND status = 'open' AND author = ?2";
/// One reply event for the viewer: a comment in a thread they're in, a decision on their suggestion, or a
/// second opinion asked, answered or cancelled on an item they're part of.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reply {
    pub suggestion_id: i64,
    /// `comment`, `accepted`, `declined`, `opinion_asked`, `opinion_answered`, `opinion_cancelled`,
    /// `course_comment`, `course_approved` or `course_changes`. For the opinion events `suggestion_id` is the request's anchor suggestion and `body` the question or answer.
    pub what: String,
    pub by_name: String,
    pub at: String,
    /// The comment, cut to `MAX_REPLY_BODY` characters (empty for a decision).
    pub body: String,
    pub item_title: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub action: String,
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    pub unread: bool,
    /// Who was asked, on the opinion events; empty on the others.
    pub asked_of_name: String,
    /// The viewer is the event's direct recipient, not an author being told of an opinion request.
    pub to_you: bool,
    /// The course, on the course events (`suggestion_id` is 0 there); null on the others.
    pub course_id: Option<String>,
}

pub const MAX_REPLY_BODY: usize = 140;

#[derive(Debug, Deserialize)]
pub struct ReplyRow {
    pub suggestion_id: i64,
    pub what: String,
    pub by_name: String,
    pub at: String,
    pub body: String,
    pub item_title: String,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub action: String,
    pub parent_kind: Option<String>,
    pub parent_id: Option<String>,
    pub unread: i64,
    pub asked_of_name: String,
    pub to_you: i64,
    pub course_id: Option<String>,
    pub total_unread: i64,
}

impl From<ReplyRow> for Reply {
    fn from(r: ReplyRow) -> Reply {
        let body = if r.body.chars().count() > MAX_REPLY_BODY {
            r.body.chars().take(MAX_REPLY_BODY).collect::<String>() + "…"
        } else {
            r.body
        };
        Reply {
            suggestion_id: r.suggestion_id,
            what: r.what,
            by_name: r.by_name,
            at: r.at,
            body,
            item_title: r.item_title,
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            entry_id: r.entry_id,
            action: r.action,
            parent_kind: r.parent_kind,
            parent_id: r.parent_id,
            unread: r.unread != 0,
            asked_of_name: r.asked_of_name,
            to_you: r.to_you != 0,
            course_id: r.course_id,
        }
    }
}

macro_rules! opinion_joins {
    ($actor:literal) => {
        concat!(
            "JOIN suggestions a ON a.id = o.anchor_id LEFT JOIN users ua ON ua.email = ",
            $actor,
            " ",
            "LEFT JOIN users ub ON ub.email = o.asked_of ",
            "LEFT JOIN thread_reads r ON r.user = ?1 AND r.suggestion_id = o.anchor_id "
        )
    };
}

/// The `SELECT` in `with_reply_events!` for one opinion event aimed at one person (`$direct`,
/// through the `asked_of`/`asked_by` index), rank 2 and sequenced by request. `$actor` did it, `$has` says it
/// happened. Unread: newer than the viewer's read of the request's anchor suggestion. A missing display name
/// stays empty, never an email.
macro_rules! opinion_event {
    ($what:literal, $at:literal, $body:literal, $actor:literal, $direct:literal, $has:literal) => {
        concat!(
            "SELECT '",
            $what,
            "', 2, o.id, o.anchor_id, o.",
            $at,
            ", IFNULL(ua.display_name, ''), ",
            "o.",
            $body,
            ", o.item_title, o.dataset, o.kind, o.item_id, o.entry_id, a.action, a.parent_kind, ",
            "a.parent_id, (o.",
            $at,
            " > IFNULL(r.read_at, '')), IFNULL(ub.display_name, ''), 1, NULL ",
            "FROM opinion_requests o ",
            opinion_joins!($actor),
            "WHERE ",
            $direct,
            " AND ",
            $has,
            " "
        )
    };
}

/// As `opinion_event!`, for the authors of suggestions on the item that were open when it was asked, found
/// from the viewer's own suggestions. `$authors` leaves out whoever else already hears it or acted.
macro_rules! opinion_event_authors {
    ($what:literal, $at:literal, $body:literal, $actor:literal, $authors:literal, $has:literal) => {
        concat!(
            "SELECT '",
            $what,
            "', 2, o.id, o.anchor_id, o.",
            $at,
            ", IFNULL(ua.display_name, ''), ",
            "o.",
            $body,
            ", o.item_title, o.dataset, o.kind, o.item_id, o.entry_id, a.action, a.parent_kind, ",
            "a.parent_id, (o.",
            $at,
            " > IFNULL(r.read_at, '')), IFNULL(ub.display_name, ''), 0, NULL ",
            "FROM (SELECT DISTINCT o2.id FROM suggestions m JOIN opinion_requests o2 ",
            "ON o2.dataset = m.dataset AND o2.kind = m.kind AND o2.item_id = m.item_id ",
            "WHERE m.author = ?1 AND m.created_at <= o2.created_at AND m.status <> 'withdrawn' ",
            "AND (m.decided_at IS NULL OR m.decided_at = '' OR m.decided_at > o2.created_at) AND ",
            $authors,
            ") k JOIN opinion_requests o ON o.id = k.id ",
            opinion_joins!($actor),
            "WHERE ",
            $has,
            " "
        )
    };
}

/// The `SELECT`s in `with_reply_events!` for courses (step 7): rank 0 for comments, 1 for the
/// approval, `suggestion_id` 0, the course title as `item_title` and the course id as the last column. Unread:
/// newer than the viewer's `course_reads` row. The author hears every comment by someone else (a "changes
/// asked" one as `course_changes`, not also a comment) and the approval; a commenter hears the later comments
/// by others on a course still in review or approved. Never the viewer's own.
macro_rules! course_events {
    () => {
        concat!(
            "SELECT CASE c.kind WHEN 'changes' THEN 'course_changes' ELSE 'course_comment' END, 0, c.id, 0, ",
            "c.created_at, IFNULL(u.display_name, ''), c.body, k.title, '', '', '', '', '', NULL, NULL, ",
            "(c.created_at > IFNULL(r.read_at, '')), '', 1, k.id ",
            "FROM courses k JOIN course_comments c ON c.course_id = k.id LEFT JOIN users u ON u.email = c.author ",
            "LEFT JOIN course_reads r ON r.user = ?1 AND r.course_id = k.id ",
            "WHERE k.author = ?1 AND c.author <> ?1 ",
            "UNION ALL SELECT 'course_approved', 1, 0, 0, k.approved_at, IFNULL(u.display_name, ''), '', k.title, ",
            "'', '', '', '', '', NULL, NULL, (k.approved_at > IFNULL(r.read_at, '')), '', 1, k.id ",
            "FROM courses k LEFT JOIN users u ON u.email = k.approved_by ",
            "LEFT JOIN course_reads r ON r.user = ?1 AND r.course_id = k.id ",
            "WHERE k.author = ?1 AND k.approved_at IS NOT NULL AND k.approved_by <> ?1 ",
            "UNION ALL SELECT 'course_comment', 0, c.id, 0, c.created_at, IFNULL(u.display_name, ''), c.body, k.title, ",
            "'', '', '', '', '', NULL, NULL, (c.created_at > IFNULL(r.read_at, '')), '', 1, k.id ",
            "FROM (SELECT course_id, MIN(id) AS first FROM course_comments WHERE author = ?1 GROUP BY course_id) m ",
            "JOIN courses k ON k.id = m.course_id JOIN course_comments c ON c.course_id = k.id AND c.id > m.first ",
            "LEFT JOIN users u ON u.email = c.author ",
            "LEFT JOIN course_reads r ON r.user = ?1 AND r.course_id = k.id ",
            "WHERE k.author <> ?1 AND k.status IN ('in_review', 'approved') AND c.author <> ?1 AND c.kind = 'comment' "
        )
    };
}

/// Every reply event for ?1, the viewer, as the CTE `events`. A comment counts when someone else wrote it in
/// a thread the viewer wrote or commented in; a decision counts when someone else accepted or declined the
/// viewer's suggestion. Unread: newer than the viewer's `thread_reads` row. Withdrawals aren't events.
/// The viewer's threads come first (indexes on `suggestions.author` and `comments.author`), and their
/// comments are reached through `comments_by_suggestion`, so nothing scans every comment.
/// D1 allows at most 5 terms in a compound SELECT (SQLite's default is 500), so the events are gathered in
/// groups of up to 5 (threads, opinions, courses) and `events` joins the groups. A sixth opinion event needs
/// a new group; the test store has D1's limit.
macro_rules! with_reply_events {
    () => {
        concat!(
            "WITH threads AS (SELECT id FROM suggestions WHERE author = ?1 ",
            "UNION SELECT suggestion_id FROM comments WHERE author = ?1), ",
            "thread_events AS (",
            "SELECT 'comment' AS what, 0 AS rank, c.id AS seq, s.id AS suggestion_id, c.created_at AS at, ",
            "IFNULL(u.display_name, '') AS by_name, c.body AS body, s.item_title, s.dataset, s.kind, s.item_id, ",
            "s.entry_id, s.action, s.parent_kind, s.parent_id, (c.created_at > IFNULL(r.read_at, '')) AS unread, '' AS asked_of_name, 1 AS to_you, NULL AS course_id ",
            "FROM threads t JOIN comments c ON c.suggestion_id = t.id JOIN suggestions s ON s.id = t.id ",
            "LEFT JOIN users u ON u.email = c.author ",
            "LEFT JOIN thread_reads r ON r.user = ?1 AND r.suggestion_id = t.id ",
            "WHERE c.author <> ?1 ",
            "UNION ALL ",
            "SELECT s.status, 1, s.id, s.id, s.decided_at, IFNULL(u.display_name, ''), '', s.item_title, s.dataset, ",
            "s.kind, s.item_id, s.entry_id, s.action, s.parent_kind, s.parent_id, ",
            "(s.decided_at > IFNULL(r.read_at, '')), '', 1, NULL ",
            "FROM suggestions s LEFT JOIN users u ON u.email = s.decided_by ",
            "LEFT JOIN thread_reads r ON r.user = ?1 AND r.suggestion_id = s.id ",
            "WHERE s.author = ?1 AND s.status IN ('accepted', 'declined') AND s.decided_by <> ?1), ",
            "opinion_events AS (",
            opinion_event!("opinion_asked", "created_at", "question", "o.asked_by", "o.asked_of = ?1", "1"),
            "UNION ALL ",
            opinion_event_authors!("opinion_asked", "created_at", "question", "o.asked_by",
                "m.author <> o2.asked_by", "1"),
            "UNION ALL ",
            opinion_event!("opinion_answered", "answered_at", "answer", "o.asked_of", "o.asked_by = ?1",
                "o.answered_at IS NOT NULL"),
            "UNION ALL ",
            opinion_event_authors!("opinion_answered", "answered_at", "answer", "o.asked_of",
                "m.author NOT IN (o2.asked_by, o2.asked_of)", "o.answered_at IS NOT NULL"),
            "UNION ALL ",
            opinion_event!("opinion_cancelled", "cancelled_at", "question", "o.asked_by", "o.asked_of = ?1",
                "o.cancelled_at IS NOT NULL"),
            "), ",
            "course_events AS (",
            course_events!(),
            "), ",
            "events AS (SELECT * FROM thread_events UNION ALL SELECT * FROM opinion_events ",
            "UNION ALL SELECT * FROM course_events) "
        )
    };
}

/// ?1 viewer, ?2 limit. Newest first; a reply posted with a decision comes before the decision. Each row also
/// carries `total_unread`, the unread count over every event (not just the ones returned), from the same pass.
pub const SELECT_REPLIES: &str = concat!(
    with_reply_events!(),
    "SELECT *, SUM(unread) OVER () AS total_unread FROM events ORDER BY at DESC, rank, seq DESC LIMIT ?2"
);
/// ?1 viewer.
pub const SELECT_UNREAD_COUNT: &str = concat!(
    with_reply_events!(),
    "SELECT COUNT(*) AS n FROM events WHERE unread"
);
/// ?1 viewer: the threads with an unread event.
pub const SELECT_UNREAD_THREADS: &str = concat!(
    with_reply_events!(),
    "SELECT DISTINCT suggestion_id AS id FROM events WHERE unread AND course_id IS NULL"
);
/// ?1 viewer: the courses with an unread event.
pub const SELECT_UNREAD_COURSES: &str = concat!(
    with_reply_events!(),
    "SELECT DISTINCT course_id AS id FROM events WHERE unread AND course_id IS NOT NULL"
);
/// ?1 user, ?2 course ids as a JSON array, ?3 read_at. Only forward; skips ids that aren't courses.
pub const UPSERT_COURSE_READS: &str = "INSERT INTO course_reads (user, course_id, read_at) \
     SELECT ?1, k.id, ?3 FROM courses k WHERE k.id IN (SELECT value FROM json_each(?2)) \
     ON CONFLICT (user, course_id) DO UPDATE SET read_at = MAX(read_at, excluded.read_at)";

/// ?1 user, ?2 suggestion ids as a JSON array, ?3 read_at. Only ever moves forward, and skips ids that aren't
/// suggestions. One statement however many threads.
pub const UPSERT_READS: &str = "INSERT INTO thread_reads (user, suggestion_id, read_at) \
     SELECT ?1, s.id, ?3 FROM suggestions s WHERE s.id IN (SELECT value FROM json_each(?2)) \
     ON CONFLICT (user, suggestion_id) DO UPDATE SET read_at = MAX(read_at, excluded.read_at)";
/// ?1 suggestion, ?2 author, ?3 body, ?4 now.
pub const INSERT_COMMENT: &str = "INSERT INTO comments (suggestion_id, author, body, created_at) \
     SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM suggestions WHERE id = ?1)";

macro_rules! suggestions_where {
    ($where:expr, $order:literal) => {
        concat!(
            "SELECT s.id, s.action, s.dataset, s.kind, s.item_id, s.entry_id, s.item_title, s.author, ",
            "IFNULL(u.display_name, '') AS author_name, (s.author = ?1) AS mine, s.status, s.base_hash, s.proposed_json, ",
            "s.furigana_json, s.dropped_blanks, s.comment, s.admin_edit_json, s.created_at, s.decided_at, ",
            // An addition is never stale; it is gone when its parent left, and landed once its item is loaded.
            "CASE WHEN s.action = 'add' THEN 0 ELSE (i.content_hash IS NOT NULL AND i.content_hash <> s.base_hash) END AS stale, ",
            "CASE WHEN s.action = 'add' THEN (s.parent_id IS NOT NULL AND p.item_id IS NULL) ELSE (i.content_hash IS NULL) END AS gone, ",
            "s.parent_kind, s.parent_id, (s.action = 'add' AND i.content_hash IS NOT NULL) AS landed, ",
            "r.read_at AS last_read ",
            "FROM suggestions s LEFT JOIN users u ON u.email = s.author ",
            "LEFT JOIN thread_reads r ON r.user = ?1 AND r.suggestion_id = s.id ",
            "LEFT JOIN items i ON i.dataset = s.dataset AND i.kind = s.kind AND i.item_id = s.item_id ",
            "LEFT JOIN items p ON p.dataset = s.dataset AND p.kind = s.parent_kind AND p.item_id = s.parent_id ",
            $where,
            " ",
            $order
        )
    };
}

macro_rules! comments_where {
    ($where:expr) => {
        concat!(
            "SELECT c.suggestion_id, IFNULL(u.display_name, '') AS author_name, (c.author = ?1) AS mine, c.body, c.created_at ",
            "FROM comments c LEFT JOIN users u ON u.email = c.author WHERE c.suggestion_id IN (SELECT s.id FROM suggestions s ",
            $where,
            ") ORDER BY c.id"
        )
    };
}

/// ?1 viewer, ?2 id.
pub const SELECT_SUGGESTION: &str = suggestions_where!("WHERE s.id = ?2", "");
pub const SELECT_SUGGESTION_COMMENTS: &str = comments_where!("WHERE s.id = ?2 AND ?1 IS NOT NULL");
/// ?1 viewer, ?2 dataset, ?3 entry id. Every status, newest first.
pub const SELECT_ENTRY_SUGGESTIONS: &str = suggestions_where!(
    "WHERE s.dataset = ?2 AND s.entry_id = ?3",
    "ORDER BY s.id DESC"
);
pub const SELECT_ENTRY_COMMENTS: &str =
    comments_where!("WHERE s.dataset = ?2 AND s.entry_id = ?3 AND ?1 IS NOT NULL");
/// ?1 viewer, ?2 dataset. Suggested new entries, not withdrawn, newest first.
pub const SELECT_ADDITIONS: &str = suggestions_where!(
    "WHERE s.dataset = ?2 AND s.action = 'add' AND s.kind = 'entry' AND s.status <> 'withdrawn'",
    "ORDER BY s.id DESC"
);
pub const SELECT_ADDITIONS_COMMENTS: &str = comments_where!(
    "WHERE s.dataset = ?2 AND s.action = 'add' AND s.kind = 'entry' AND ?1 IS NOT NULL"
);
/// The inbox's filter. `waiting` is `open` for items with an open request for an opinion (unanswered, not
/// cancelled, not closed); `open` leaves those out. The other statuses ignore requests.
macro_rules! inbox_where {
    () => {
        "WHERE s.status = IIF(?2 = 'waiting', 'open', ?2) AND (?2 NOT IN ('open', 'waiting') \
         OR (?2 = 'waiting') = EXISTS (SELECT 1 FROM opinion_requests o WHERE o.dataset = s.dataset \
         AND o.kind = s.kind AND o.item_id = s.item_id AND o.answered_at IS NULL AND o.cancelled_at IS NULL \
         AND o.closed_at IS NULL))"
    };
}
/// ?1 viewer, ?2 status: open, waiting, accepted or declined. Oldest first.
pub const SELECT_INBOX: &str = suggestions_where!(inbox_where!(), "ORDER BY s.id");
pub const SELECT_INBOX_COMMENTS: &str =
    comments_where!(concat!(inbox_where!(), " AND ?1 IS NOT NULL"));

// --- Your contributions ----------------------------------------------------------------------------

/// The extra columns a contribution carries beyond `SuggestionRow`; both are read by suggestion id.
#[derive(Debug, Deserialize)]
pub struct ContributionRow {
    pub id: i64,
    pub before_json: Option<String>,
    pub released_in: Option<i64>,
    pub release_label: Option<String>,
    pub released_at: Option<String>,
    /// The backfill row for releases the site never recorded.
    pub earlier: Option<i64>,
    pub replies: i64,
    pub reason_by: Option<String>,
    pub reason_body: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DatasetCountRow {
    pub dataset: String,
    pub n: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    pub by_name: String,
    pub body: String,
}

/// One of the viewer's suggestions, with what the contributions page adds to it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contribution {
    pub suggestion: Suggestion,
    /// The target's JSON when it was decided; `None` for older decisions and open suggestions.
    pub before: Option<Value>,
    pub replies: u32,
    /// The decider's newest comment, for a declined suggestion.
    pub reason: Option<Reason>,
    pub release: Option<ReleaseInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseInfo {
    pub id: i64,
    pub label: String,
    pub loaded_at: Option<String>,
    /// The "Earlier releases" row: listed last.
    pub earlier: bool,
}

/// Everything `GET /api/contributions` reads: the viewer's non-withdrawn suggestions (newest first) and how
/// many approvals they have in each dataset. Never anyone else's rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Contributions {
    pub suggestions: Vec<Contribution>,
    pub approvals: Vec<(String, u32)>,
}

pub fn assemble_contributions(
    rows: Vec<SuggestionRow>,
    extras: Vec<ContributionRow>,
    approvals: Vec<DatasetCountRow>,
) -> Result<Contributions, StoreError> {
    let extras: HashMap<i64, ContributionRow> = extras.into_iter().map(|e| (e.id, e)).collect();
    let suggestions = assemble(rows, Vec::new())
        .into_iter()
        .map(|suggestion| {
            let e = extras.get(&suggestion.id).ok_or_else(|| {
                StoreError::Backend(format!(
                    "suggestion {} has no contribution row",
                    suggestion.id
                ))
            })?;
            let release = e.released_in.map(|id| ReleaseInfo {
                id,
                label: e.release_label.clone().unwrap_or_default(),
                loaded_at: e.released_at.clone(),
                earlier: e.earlier.unwrap_or(0) != 0,
            });
            let reason = match (&e.reason_by, &e.reason_body) {
                (by, Some(body)) if suggestion.status == "declined" => Some(Reason {
                    by_name: by.clone().unwrap_or_default(),
                    body: body.clone(),
                }),
                _ => None,
            };
            Ok(Contribution {
                before: parse_json(e.before_json.clone()),
                replies: e.replies as u32,
                reason,
                release,
                suggestion,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok(Contributions {
        suggestions,
        approvals: approvals
            .into_iter()
            .map(|r| (r.dataset, r.n as u32))
            .collect(),
    })
}

/// The viewer's own suggestions that aren't withdrawn (?1 viewer).
macro_rules! contributions_where {
    () => {
        "WHERE s.author = ?1 AND s.status <> 'withdrawn'"
    };
}
/// ?1 viewer: their suggestions that aren't withdrawn, newest first.
pub const SELECT_CONTRIBUTIONS: &str =
    suggestions_where!(contributions_where!(), "ORDER BY s.id DESC");
/// ?1 viewer: the same rows' release, recorded "before", others' comment count and the decider's newest
/// comment at or after the decision.
pub const SELECT_CONTRIBUTION_EXTRAS: &str = concat!("SELECT s.id, s.before_json, s.released_in, \
     r.label AS release_label, r.first_loaded_at AS released_at, (r.manifest_sha256 IS NULL) AS earlier, \
     (SELECT COUNT(*) FROM comments c WHERE c.suggestion_id = s.id AND c.author <> s.author) AS replies, \
     (SELECT IFNULL(d.display_name, '') FROM users d WHERE d.email = s.decided_by) AS reason_by, \
     (SELECT c.body FROM comments c WHERE c.suggestion_id = s.id AND c.author = s.decided_by \
      AND c.created_at >= s.decided_at ORDER BY c.id DESC LIMIT 1) AS reason_body \
     FROM suggestions s LEFT JOIN data_releases r ON r.id = s.released_in ",
    contributions_where!()
);
/// ?1 viewer: their approvals per dataset.
pub const SELECT_APPROVAL_COUNTS: &str =
    "SELECT dataset, COUNT(*) AS n FROM approvals WHERE reviewer = ?1 GROUP BY dataset ORDER BY dataset";

/// ?1 viewer, ?2 dataset, ?3 entry id.
pub const SELECT_ENTRY_APPROVALS: &str = "SELECT a.kind, a.item_id, IFNULL(u.display_name, '') AS reviewer_name, \
     (a.reviewer = ?1) AS mine, (i.content_hash IS NOT NULL AND i.content_hash = a.content_hash) AS current, a.created_at \
     FROM approvals a LEFT JOIN users u ON u.email = a.reviewer \
     LEFT JOIN items i ON i.dataset = a.dataset AND i.kind = a.kind AND i.item_id = a.item_id \
     WHERE a.dataset = ?2 AND a.entry_id = ?3 ORDER BY a.created_at, a.reviewer";

/// ?1 dataset. Per entry: targets with a current approval, and open suggestions.
pub const SELECT_REVIEW_COUNTS: &str = "SELECT e.item_id AS entry_id, \
     (SELECT COUNT(*) FROM items t WHERE t.dataset = e.dataset AND t.entry_id = e.item_id AND EXISTS \
       (SELECT 1 FROM approvals a WHERE a.dataset = t.dataset AND a.kind = t.kind AND a.item_id = t.item_id \
        AND a.content_hash = t.content_hash)) AS approved, \
     (SELECT COUNT(*) FROM suggestions s WHERE s.dataset = e.dataset AND s.entry_id = e.item_id AND s.status = 'open') AS open \
     FROM items e WHERE e.dataset = ?1 AND e.kind = 'entry' ORDER BY e.position";

// Queue progress. `qi` is a queue_items row and ?1 the viewer.
macro_rules! gone {
    () => {
        "NOT EXISTS (SELECT 1 FROM items i WHERE i.dataset = qi.dataset AND i.kind = qi.kind AND i.item_id = qi.item_id)"
    };
}
macro_rules! approved_by_viewer {
    () => {
        "EXISTS (SELECT 1 FROM approvals a JOIN items i ON i.dataset = a.dataset AND i.kind = a.kind AND i.item_id = a.item_id \
         WHERE a.dataset = qi.dataset AND a.kind = qi.kind AND a.item_id = qi.item_id AND a.reviewer = ?1 \
         AND a.content_hash = i.content_hash)"
    };
}
macro_rules! suggested_by_viewer {
    () => {
        "EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = qi.dataset AND s.kind = qi.kind AND s.item_id = qi.item_id \
         AND s.author = ?1 AND s.status IN ('open', 'accepted'))"
    };
}
macro_rules! skipped_by_viewer {
    () => {
        "EXISTS (SELECT 1 FROM skips k WHERE k.queue_id = qi.queue_id AND k.dataset = qi.dataset AND k.kind = qi.kind \
         AND k.item_id = qi.item_id AND k.reviewer = ?1)"
    };
}
macro_rules! queue_summary {
    ($where:literal) => {
        concat!(
            "SELECT q.id, q.title, q.description, q.archived, COUNT(qi.item_id) AS total, ",
            "IFNULL(SUM(CASE WHEN qi.item_id IS NOT NULL AND (",
            gone!(),
            " OR ",
            approved_by_viewer!(),
            " OR ",
            suggested_by_viewer!(),
            " OR ",
            skipped_by_viewer!(),
            ") THEN 1 ELSE 0 END), 0) AS done, ",
            "IFNULL(SUM(CASE WHEN EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = qi.dataset AND s.kind = qi.kind ",
            "AND s.item_id = qi.item_id AND s.status = 'open') THEN 1 ELSE 0 END), 0) AS with_suggestion ",
            "FROM queues q LEFT JOIN queue_items qi ON qi.queue_id = q.id ",
            $where,
            " GROUP BY q.id ORDER BY q.id DESC"
        )
    };
}

/// ?1 viewer, ?2 1 to include archived queues. Newest first.
pub const SELECT_QUEUES: &str = queue_summary!("WHERE (?2 = 1 OR q.archived = 0)");
/// ?1 viewer, ?2 queue id.
pub const SELECT_QUEUE: &str = queue_summary!("WHERE q.id = ?2");
/// ?1 viewer, ?2 queue id. In position order.
pub const SELECT_QUEUE_ITEMS: &str = concat!(
    "SELECT qi.dataset, qi.kind, qi.item_id, qi.entry_id, qi.item_title AS title, qi.note, qi.position, (",
    gone!(),
    ") AS gone, CASE WHEN ",
    approved_by_viewer!(),
    " THEN 'approved' WHEN ",
    suggested_by_viewer!(),
    " THEN 'suggested' WHEN ",
    skipped_by_viewer!(),
    " THEN 'skipped' END AS mine FROM queue_items qi WHERE qi.queue_id = ?2 ORDER BY qi.position"
);

/// The items a `QueueFilter` picks, as `i`, in file order. ?1 dataset, ?2 kinds, ?3 levels, ?4 never
/// approved, ?5 ids (JSON arrays). A part's level is its own, else its entry's.
macro_rules! filter_from {
    () => {
        "FROM items i JOIN items e ON e.dataset = i.dataset AND e.kind = 'entry' AND e.item_id = i.entry_id \
         WHERE i.dataset = ?1 \
         AND (json_array_length(?2) = 0 OR i.kind IN (SELECT value FROM json_each(?2))) \
         AND (json_array_length(?3) = 0 OR IFNULL(i.jlpt, e.jlpt) IN (SELECT value FROM json_each(?3))) \
         AND (?4 = 0 OR NOT EXISTS (SELECT 1 FROM approvals a WHERE a.dataset = i.dataset AND a.kind = i.kind AND a.item_id = i.item_id)) \
         AND (json_array_length(?5) = 0 OR i.item_id IN (SELECT value FROM json_each(?5)))"
    };
}

pub const SELECT_FILTERED: &str = concat!(
    "SELECT i.dataset, i.kind, i.item_id, i.entry_id, i.title, '' AS note, i.position, 0 AS gone, NULL AS mine ",
    filter_from!(),
    " ORDER BY i.position"
);
/// ?1 title, ?2 description, ?3 by, ?4 now.
pub const INSERT_QUEUE: &str = "INSERT INTO queues (title, description, created_by, created_at) \
     VALUES (?1, ?2, ?3, ?4) RETURNING id";
/// Fills the queue just inserted by ?6 (the creator) in this batch.
pub const INSERT_QUEUE_ITEMS: &str = concat!(
    "INSERT INTO queue_items (queue_id, dataset, kind, item_id, entry_id, item_title, position) ",
    "SELECT (SELECT MAX(id) FROM queues WHERE created_by = ?6), i.dataset, i.kind, i.item_id, i.entry_id, i.title, i.position ",
    filter_from!()
);
/// ?1 now, ?2 by, ?3 detail.
pub const INSERT_QUEUE_AUDIT: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, 'queue.add', 'queue/' || MAX(id), ?3 FROM queues WHERE created_by = ?2";

pub const SELECT_QUEUE_EXISTS: &str = "SELECT id FROM queues WHERE id = ?1";
/// ?1 id, ?2 title, ?3 description, ?4 archived.
pub const UPDATE_QUEUE: &str =
    "UPDATE queues SET title = ?2, description = ?3, archived = ?4 WHERE id = ?1";
/// ?1 queue, ?2–?4 target.
pub const SELECT_QUEUE_ITEM_EXISTS: &str = "SELECT queue_id AS id FROM queue_items WHERE queue_id = ?1 AND dataset = ?2 AND kind = ?3 AND item_id = ?4";
/// ?1 queue, ?2–?4 target, ?5 note.
pub const UPDATE_QUEUE_NOTE: &str = "UPDATE queue_items SET note = ?5 WHERE queue_id = ?1 AND dataset = ?2 AND kind = ?3 AND item_id = ?4";
pub const DELETE_QUEUE_ITEM: &str =
    "DELETE FROM queue_items WHERE queue_id = ?1 AND dataset = ?2 AND kind = ?3 AND item_id = ?4";
/// ?1 queue, ?2–?4 target, ?5 reviewer, ?6 now.
pub const INSERT_SKIP: &str =
    "INSERT OR IGNORE INTO skips (queue_id, dataset, kind, item_id, reviewer, created_at) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

/// A request for a second opinion on an item's open suggestions, as the viewer sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpinionRequest {
    pub id: i64,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub item_title: String,
    /// The oldest open suggestion when it was asked: the thread the request appears in.
    pub anchor_id: i64,
    pub asked_by_name: String,
    pub asked_of_name: String,
    pub mine_asked: bool,
    pub mine_to_answer: bool,
    pub question: String,
    pub created_at: String,
    pub answered_at: Option<String>,
    pub pick: Option<i64>,
    pub answer: String,
    pub cancelled_at: Option<String>,
    /// When the decision or withdrawal that closed the item's last open suggestion closed this unanswered
    /// request. Not a cancellation: nobody is told.
    pub closed_at: Option<String>,
    /// Unanswered, not cancelled, not closed, and the item still has an open suggestion other than a note.
    pub waiting: bool,
}

#[derive(Debug, Deserialize)]
pub struct OpinionRow {
    pub id: i64,
    pub dataset: String,
    pub kind: String,
    pub item_id: String,
    pub entry_id: String,
    pub item_title: String,
    pub anchor_id: i64,
    pub asked_by_name: String,
    pub asked_of_name: String,
    pub mine_asked: i64,
    pub mine_to_answer: i64,
    pub question: String,
    pub created_at: String,
    pub answered_at: Option<String>,
    pub pick: Option<i64>,
    pub answer: String,
    pub cancelled_at: Option<String>,
    pub closed_at: Option<String>,
    pub waiting: i64,
}

impl From<OpinionRow> for OpinionRequest {
    fn from(r: OpinionRow) -> OpinionRequest {
        OpinionRequest {
            id: r.id,
            dataset: r.dataset,
            kind: r.kind,
            item_id: r.item_id,
            entry_id: r.entry_id,
            item_title: r.item_title,
            anchor_id: r.anchor_id,
            asked_by_name: r.asked_by_name,
            asked_of_name: r.asked_of_name,
            mine_asked: r.mine_asked != 0,
            mine_to_answer: r.mine_to_answer != 0,
            question: r.question,
            created_at: r.created_at,
            answered_at: r.answered_at,
            pick: r.pick,
            answer: r.answer,
            cancelled_at: r.cancelled_at,
            closed_at: r.closed_at,
            waiting: r.waiting != 0,
        }
    }
}

/// Someone who could be asked. `user` is the number the API uses for them (`users.rowid`); `seen` is the
/// first of `approved`, `suggested` or `commented` that applies to them on the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub user: i64,
    pub name: String,
    pub role: String,
    pub seen: Option<String>,
}

/// A user by number: `email`, `role`, `active`.
#[derive(Debug, Deserialize)]
pub struct UserNumberRow {
    pub email: String,
    pub role: String,
    pub active: i64,
}

/// The state `cancel_opinion` and `answer_opinion` check before writing.
#[derive(Debug, Deserialize)]
pub struct OpinionStateRow {
    pub asked_by: String,
    pub asked_of: String,
    pub open: i64,
}

macro_rules! opinions_select {
    ($where:literal) => {
        concat!(
            "SELECT o.id, o.dataset, o.kind, o.item_id, o.entry_id, o.item_title, o.anchor_id, \
             IFNULL(ub.display_name, '') AS asked_by_name, \
             IFNULL(uo.display_name, '') AS asked_of_name, \
             o.asked_by = ?1 AS mine_asked, o.asked_of = ?1 AS mine_to_answer, \
             o.question, o.created_at, o.answered_at, o.pick, o.answer, o.cancelled_at, o.closed_at, \
             (o.answered_at IS NULL AND o.cancelled_at IS NULL AND o.closed_at IS NULL AND EXISTS ( \
                SELECT 1 FROM suggestions s WHERE s.dataset = o.dataset AND s.kind = o.kind \
                AND s.item_id = o.item_id AND s.status = 'open' AND s.action <> 'note')) AS waiting \
             FROM opinion_requests o \
             LEFT JOIN users ub ON ub.email = o.asked_by LEFT JOIN users uo ON uo.email = o.asked_of ",
            $where,
            " ORDER BY o.id DESC"
        )
    };
}

/// ?1 viewer, ?2 id.
pub const SELECT_OPINION: &str = opinions_select!("WHERE o.id = ?2");
/// ?1 viewer, ?2 dataset, ?3 entry id.
pub const SELECT_ENTRY_OPINIONS: &str =
    opinions_select!("WHERE o.dataset = ?2 AND o.entry_id = ?3");
/// ?1 viewer, ?2 targets as a JSON array of `{dataset, kind, item_id}`.
pub const SELECT_TARGET_OPINIONS: &str = opinions_select!(
    "WHERE EXISTS (SELECT 1 FROM json_each(?2) j WHERE json_extract(j.value, '$.dataset') = o.dataset \
     AND json_extract(j.value, '$.kind') = o.kind AND json_extract(j.value, '$.item_id') = o.item_id)"
);

/// ?1 viewer, ?2–?4 the target. Active people other than the viewer and the authors of the item's open
/// suggestions; those who haven't seen the item come first.
pub const SELECT_OPINION_CANDIDATES: &str = "SELECT u.rowid AS user, u.display_name AS name, u.role AS role, \
     CASE WHEN EXISTS (SELECT 1 FROM approvals a WHERE a.dataset = ?2 AND a.kind = ?3 AND a.item_id = ?4 \
            AND a.reviewer = u.email) THEN 'approved' \
          WHEN EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = ?2 AND s.kind = ?3 AND s.item_id = ?4 \
            AND s.author = u.email) THEN 'suggested' \
          WHEN EXISTS (SELECT 1 FROM comments c JOIN suggestions s ON s.id = c.suggestion_id \
            WHERE s.dataset = ?2 AND s.kind = ?3 AND s.item_id = ?4 AND c.author = u.email) THEN 'commented' \
     END AS seen \
     FROM users u WHERE u.active = 1 AND u.email <> ?1 \
     AND u.email NOT IN (SELECT s.author FROM suggestions s WHERE s.dataset = ?2 AND s.kind = ?3 \
            AND s.item_id = ?4 AND s.status = 'open') \
     ORDER BY seen IS NOT NULL, u.display_name, u.email";
/// ?1 number.
pub const SELECT_USER_NUMBER: &str = "SELECT email, role, active FROM users WHERE rowid = ?1";

/// Opens a request on the item's oldest open suggestion that isn't a note, unless one is already open, so no
/// row back means a conflict (or nothing to ask about). ?1–?3 target, ?4 asker, ?5 asked of, ?6 question,
/// ?7 now.
pub const INSERT_OPINION: &str = "INSERT INTO opinion_requests \
     (dataset, kind, item_id, entry_id, item_title, anchor_id, asked_by, asked_of, question, created_at) \
     SELECT ?1, ?2, ?3, s.entry_id, s.item_title, s.id, ?4, ?5, ?6, ?7 FROM suggestions s \
     WHERE s.dataset = ?1 AND s.kind = ?2 AND s.item_id = ?3 AND s.status = 'open' AND s.action <> 'note' \
     AND NOT EXISTS (SELECT 1 FROM opinion_requests o WHERE o.dataset = ?1 AND o.kind = ?2 \
        AND o.item_id = ?3 AND o.answered_at IS NULL AND o.cancelled_at IS NULL AND o.closed_at IS NULL) \
     ORDER BY s.id LIMIT 1 RETURNING id";

/// The request `INSERT_OPINION` just made, by its natural key: the item's one open request, from this
/// asker at this time. The batch's later statements find it this way, and write nothing if it didn't open.
macro_rules! just_asked {
    () => {
        "FROM opinion_requests o WHERE o.dataset = ?1 AND o.kind = ?2 AND o.item_id = ?3 \
         AND o.answered_at IS NULL AND o.cancelled_at IS NULL AND o.closed_at IS NULL \
         AND o.asked_by = ?4 AND o.created_at = ?5"
    };
}
/// ?1–?3 target, ?4 asker, ?5 now.
pub const INSERT_OPINION_AUDIT: &str = concat!(
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?5, ?4, 'opinion.ask', 'opinion/' || o.id, o.asked_of ",
    just_asked!()
);
/// As `INSERT_OPINION_AUDIT`: the asker has read the thread they asked in.
pub const READ_ASKED_THREAD: &str = concat!(
    "INSERT INTO thread_reads (user, suggestion_id, read_at) SELECT ?4, o.anchor_id, ?5 ",
    just_asked!(),
    " ON CONFLICT (user, suggestion_id) DO UPDATE SET read_at = MAX(read_at, excluded.read_at)"
);

/// ?1 id: who asked whom, and whether it is still open (not answered, cancelled or closed).
pub const SELECT_OPINION_STATE: &str = "SELECT asked_by, asked_of, \
     (answered_at IS NULL AND cancelled_at IS NULL AND closed_at IS NULL) AS open \
     FROM opinion_requests WHERE id = ?1";

/// ?1 id, ?2 asker, ?3 now.
pub const CANCEL_OPINION: &str = "UPDATE opinion_requests SET cancelled_at = ?3 \
     WHERE id = ?1 AND asked_by = ?2 AND answered_at IS NULL AND cancelled_at IS NULL AND closed_at IS NULL";
/// As `INSERT_WITHDRAW_AUDIT`, for `CANCEL_OPINION`: ?1 id, ?2 asker, ?3 now.
pub const INSERT_CANCEL_AUDIT: &str = "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?3, ?2, 'opinion.cancel', 'opinion/' || id, '' FROM opinion_requests \
     WHERE id = ?1 AND asked_by = ?2 AND answered_at IS NULL AND cancelled_at IS NULL AND closed_at IS NULL";

/// What an answer needs to be written: the request is open, the answerer is who was asked, and a pick is
/// an open suggestion on the same item, not a note and not the answerer's own. ?1 id, ?2 by, ?3 pick.
macro_rules! answerable {
    () => {
        "o.id = ?1 AND o.asked_of = ?2 AND o.answered_at IS NULL AND o.cancelled_at IS NULL \
         AND o.closed_at IS NULL \
         AND (?3 IS NULL OR EXISTS (SELECT 1 FROM suggestions p WHERE p.id = ?3 AND p.dataset = o.dataset \
            AND p.kind = o.kind AND p.item_id = o.item_id AND p.status = 'open' AND p.action <> 'note' \
            AND p.author <> ?2))"
    };
}
/// ?1 id, ?2 by, ?3 pick, ?4 now.
pub const INSERT_ANSWER_AUDIT: &str = concat!(
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?4, ?2, 'opinion.answer', 'opinion/' || o.id, IFNULL('suggestion/' || ?3, '') \
     FROM opinion_requests o WHERE ",
    answerable!()
);
/// ?1 id, ?2 by, ?3 pick, ?4 now.
pub const READ_ANSWERED_THREAD: &str = concat!(
    "INSERT INTO thread_reads (user, suggestion_id, read_at) SELECT ?2, o.anchor_id, ?4 \
     FROM opinion_requests o WHERE ",
    answerable!(),
    " ON CONFLICT (user, suggestion_id) DO UPDATE SET read_at = MAX(read_at, excluded.read_at)"
);
/// ?1 id, ?2 by, ?3 pick, ?4 now, ?5 answer text.
pub const ANSWER_OPINION: &str = concat!(
    "UPDATE opinion_requests AS o SET answered_at = ?4, pick = ?3, answer = ?5 WHERE ",
    answerable!()
);

/// The item's open requests that the decision or withdrawal of suggestion ?3 closes, in that write's batch
/// after its own statements: only where it went through (decided or withdrawn by ?2 at ?1) and left the item
/// no open suggestion other than a note. ?1 now, ?2 by, ?3 the suggestion.
macro_rules! closed_here {
    () => {
        "o.answered_at IS NULL AND o.cancelled_at IS NULL AND o.closed_at IS NULL \
         AND EXISTS (SELECT 1 FROM suggestions m WHERE m.id = ?3 AND m.dataset = o.dataset \
            AND m.kind = o.kind AND m.item_id = o.item_id AND m.status <> 'open' \
            AND m.decided_by = ?2 AND m.decided_at = ?1) \
         AND NOT EXISTS (SELECT 1 FROM suggestions s WHERE s.dataset = o.dataset AND s.kind = o.kind \
            AND s.item_id = o.item_id AND s.status = 'open' AND s.action <> 'note')"
    };
}
/// The audit row for each request `CLOSE_OPINIONS` closes, written just before it.
pub const INSERT_CLOSE_AUDIT: &str = concat!(
    "INSERT INTO audit_log (at, actor, action, target, detail) \
     SELECT ?1, ?2, 'opinion.close', 'opinion/' || o.id, 'suggestion/' || ?3 \
     FROM opinion_requests o WHERE ",
    closed_here!()
);
pub const CLOSE_OPINIONS: &str = concat!(
    "UPDATE opinion_requests AS o SET closed_at = ?1 WHERE ",
    closed_here!()
);

/// Review data. `viewer` is the asking user's email, used only for `mine` and queue progress; names come
/// from `users.display_name`. Every write inserts its audit row in the same batch (actions
/// `approval.add|remove`, `suggestion.add|withdraw|accept|decline`, `comment.add`,
/// `queue.add|update|note|remove_item|skip`, `opinion.ask|cancel|answer|close`).
#[allow(async_fn_in_trait)]
pub trait ReviewStore {
    /// `(content_hash, entry_id, title)` of a loaded target.
    async fn current_hash(
        &self,
        t: &Target,
    ) -> Result<Option<(String, String, String)>, StoreError>;
    /// Records (or replaces) the reviewer's approval of the target at `hash`.
    async fn approve(
        &self,
        t: &Target,
        hash: &str,
        reviewer: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    async fn unapprove(&self, t: &Target, reviewer: &str, now: &str) -> Result<(), StoreError>;
    /// The entry and its parts, in file order; empty when the entry isn't loaded.
    async fn parts(&self, dataset: &str, entry_id: &str) -> Result<Vec<Part>, StoreError>;
    /// Stores a suggestion and returns `(id, true)`, or `(id, false)` for an identical open one by the
    /// same author.
    async fn add_suggestion(
        &self,
        s: &NewSuggestion,
        author: &str,
        now: &str,
    ) -> Result<(i64, bool), StoreError>;
    async fn suggestion(&self, id: i64, viewer: &str) -> Result<Option<Suggestion>, StoreError>;
    /// Whether a loaded item, or an open or accepted addition, in the dataset uses `id`.
    async fn id_in_use(&self, dataset: &str, id: &str) -> Result<bool, StoreError>;
    /// The ids the dataset's loaded items use, and the ids its open and accepted additions use.
    async fn ids_taken(
        &self,
        dataset: &str,
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), StoreError>;
    /// The open addition of `(dataset, kind, item_id)`, if any.
    async fn open_add_for(
        &self,
        dataset: &str,
        kind: &str,
        item_id: &str,
    ) -> Result<Option<i64>, StoreError>;
    /// Suggested new entries in a dataset, not withdrawn, newest first.
    async fn additions(&self, dataset: &str, viewer: &str) -> Result<Vec<Suggestion>, StoreError>;
    /// `NotFound` unless the suggestion is open; `Conflict` if it isn't the author's.
    async fn withdraw(&self, id: i64, author: &str, now: &str) -> Result<(), StoreError>;
    /// `NotFound` for an unknown id; `Conflict` unless it is open. `furigana_json`, when given, replaces
    /// the readings the reviewer proposed. An accept also declines each of `also_decline` that is still
    /// open, as `by` at `now`, each with `reason` as a comment: all or none.
    #[allow(clippy::too_many_arguments)]
    async fn decide(
        &self,
        id: i64,
        accept: bool,
        edit: OwnerEdit<'_>,
        by: &str,
        now: &str,
        also_decline: &[i64],
        reason: &str,
    ) -> Result<(), StoreError>;
    /// Records that `user` has seen these threads as of `now`. Unknown ids are skipped; no audit row
    /// (reading changes nothing).
    async fn mark_read(&self, user: &str, ids: &[i64], now: &str) -> Result<(), StoreError>;
    /// As `mark_read`, for courses' events.
    async fn mark_courses_read(
        &self,
        user: &str,
        ids: &[String],
        now: &str,
    ) -> Result<(), StoreError>;
    /// The courses with an unread event for the viewer.
    async fn unread_courses(&self, viewer: &str) -> Result<Vec<String>, StoreError>;
    /// The newest `limit` reply events for `viewer`, and how many of all of them are unread.
    async fn replies(&self, viewer: &str, limit: u32) -> Result<(Vec<Reply>, u32), StoreError>;
    /// How many of `viewer`'s reply events are unread.
    async fn unread_count(&self, viewer: &str) -> Result<u32, StoreError>;
    /// The threads where `viewer` has an unread event.
    async fn unread_threads(&self, viewer: &str) -> Result<Vec<i64>, StoreError>;
    /// `NotFound` for an unknown suggestion.
    async fn add_comment(
        &self,
        suggestion_id: i64,
        body: &str,
        author: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    /// The entry's approvals, and its suggestions in every status, newest first.
    async fn entry_review(
        &self,
        dataset: &str,
        entry_id: &str,
        viewer: &str,
    ) -> Result<(Vec<Approval>, Vec<Suggestion>), StoreError>;
    async fn stamp_readiness(&self, t: &Target) -> Result<StampReadiness, StoreError>;
    async fn pending_stamp(&self, t: &Target) -> Result<Option<Stamp>, StoreError>;
    async fn ready_to_stamp(&self) -> Result<Vec<ReadyEntry>, StoreError>;
    /// Accepted suggestions and stamps not yet exported, oldest first.
    async fn export_batch(&self) -> Result<(Vec<ExportRow>, Vec<Stamp>), StoreError>;
    /// Marks those still waiting as exported (audit row `export.mark`); returns how many of each changed.
    async fn mark_exported(
        &self,
        suggestions: &[i64],
        stamps: &[i64],
        actor: &str,
        now: &str,
    ) -> Result<(usize, usize), StoreError>;
    /// Stores a pending stamp with its audit row (`stamp.add`); a pending one for the target is kept.
    async fn add_stamp(&self, s: &NewStamp, actor: &str, now: &str) -> Result<(), StoreError>;
    /// Deletes the pending stamp (audit row `stamp.withdraw`); false when there was none.
    async fn withdraw_stamp(&self, t: &Target, actor: &str, now: &str) -> Result<bool, StoreError>;
    /// The viewer's own suggestions and approvals, for "Your contributions".
    async fn contributions(&self, viewer: &str) -> Result<Contributions, StoreError>;
    /// Suggestions in a status, oldest first.
    async fn inbox(&self, status: &str, viewer: &str) -> Result<Vec<Suggestion>, StoreError>;
    /// `(entry_id, approved targets, open suggestions)` per entry of a dataset.
    async fn review_counts(&self, dataset: &str) -> Result<Vec<(String, u32, u32)>, StoreError>;
    /// Newest first. An item is done for the viewer when they have a current approval of it, an open or
    /// accepted suggestion on it, or skipped it in this queue, or when it left the data.
    async fn queues(
        &self,
        viewer: &str,
        include_archived: bool,
    ) -> Result<Vec<QueueSummary>, StoreError>;
    async fn queue(
        &self,
        id: i64,
        viewer: &str,
    ) -> Result<Option<(QueueSummary, Vec<QueueItem>)>, StoreError>;
    /// The items a filter picks, in file order.
    async fn preview_queue(&self, f: &QueueFilter) -> Result<Vec<QueueItem>, StoreError>;
    async fn add_queue(
        &self,
        title: &str,
        description: &str,
        f: &QueueFilter,
        by: &str,
        now: &str,
    ) -> Result<i64, StoreError>;
    async fn update_queue(
        &self,
        id: i64,
        title: &str,
        description: &str,
        archived: bool,
        by: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    /// `NotFound` when the target isn't in the queue.
    async fn set_queue_note(
        &self,
        id: i64,
        t: &Target,
        note: &str,
        by: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    async fn remove_queue_item(
        &self,
        id: i64,
        t: &Target,
        by: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    /// `NotFound` when the target isn't in the queue.
    async fn skip(&self, id: i64, t: &Target, reviewer: &str, now: &str) -> Result<(), StoreError>;
    /// Who `viewer` could ask about the target: active people other than the viewer and the authors of its
    /// open suggestions, those who haven't seen it first, then by name.
    async fn opinion_candidates(
        &self,
        t: &Target,
        viewer: &str,
    ) -> Result<Vec<Candidate>, StoreError>;
    /// `(email, role, active)` of the user with this number.
    async fn user_by_number(&self, user: i64)
        -> Result<Option<(String, String, bool)>, StoreError>;
    /// Opens a request to `asked_of` on the item's open suggestions and returns its id. `Conflict` when
    /// the item already has an open request or has no open suggestion.
    async fn ask_opinion(
        &self,
        t: &Target,
        asked_of: &str,
        question: &str,
        asker: &str,
        now: &str,
    ) -> Result<i64, StoreError>;
    async fn opinion(&self, id: i64, viewer: &str) -> Result<Option<OpinionRequest>, StoreError>;
    /// `NotFound` unless the request is open; `Conflict` if `asker` didn't ask it.
    async fn cancel_opinion(&self, id: i64, asker: &str, now: &str) -> Result<(), StoreError>;
    /// `NotFound` unless the request is open; `Conflict` unless `by` is who was asked and `pick`, when
    /// given, is a suggestion on the same item.
    async fn answer_opinion(
        &self,
        id: i64,
        pick: Option<i64>,
        body: &str,
        by: &str,
        now: &str,
    ) -> Result<(), StoreError>;
    /// Every request on the entry's items, newest first.
    async fn opinions_for_entry(
        &self,
        dataset: &str,
        entry_id: &str,
        viewer: &str,
    ) -> Result<Vec<OpinionRequest>, StoreError>;
    /// Every request on these targets, newest first.
    async fn opinions_for_targets(
        &self,
        targets: &[Target],
        viewer: &str,
    ) -> Result<Vec<OpinionRequest>, StoreError>;
}
