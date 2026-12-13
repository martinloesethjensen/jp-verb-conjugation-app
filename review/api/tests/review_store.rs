mod support;

use review_api::data::DataFile;
use review_api::items::{extract, ItemRow};
use review_api::review_store::{NewSuggestion, OwnerEdit, QueueFilter, ReviewStore, Target};
use review_api::store::{NewUser, Role, SnapshotFile, Store, StoreError};
use serde_json::Value;
use support::sqlite::SqliteStore;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const T0: &str = "2026-11-05T12:00:00Z";
const AIKO: &str = "aiko@example.com";
const BEN: &str = "ben@example.com";
const MARTIN: &str = "martin@example.com";
const II: &str = "i-adjective:いい";

fn real(file: DataFile) -> Vec<u8> {
    std::fs::read(format!("{ROOT}/data/{}", file.file_name())).unwrap()
}

fn doc(file: DataFile) -> Value {
    serde_json::from_slice(&real(file)).unwrap()
}

async fn load(store: &SqliteStore, file: DataFile, bytes: &[u8]) -> Vec<ItemRow> {
    let rows = extract(file, bytes).unwrap();
    let snapshot = SnapshotFile {
        name: file.name().into(),
        version: "1".into(),
        sha256: "abc".into(),
        git_ref: None,
        item_count: rows.len() as u32,
        imported_at: T0.into(),
        imported_by: MARTIN.into(),
    };
    store
        .replace_snapshot(&snapshot, None, &rows, MARTIN, T0)
        .await
        .unwrap();
    rows
}

async fn setup() -> SqliteStore {
    let s = SqliteStore::new();
    for (email, name, role) in [
        (AIKO, "Aiko", Role::Reviewer),
        (BEN, "Ben", Role::Reviewer),
        (MARTIN, "Martin", Role::Admin),
    ] {
        let user = NewUser {
            email: email.into(),
            display_name: name.into(),
            role,
        };
        s.add_user(&user, MARTIN, T0).await.unwrap();
    }
    load(&s, DataFile::Words, &real(DataFile::Words)).await;
    load(&s, DataFile::Verbs, &real(DataFile::Verbs)).await;
    s
}

fn target(dataset: &str, kind: &str, id: &str) -> Target {
    Target {
        dataset: dataset.into(),
        kind: kind.into(),
        item_id: id.into(),
    }
}

async fn hash(s: &SqliteStore, t: &Target) -> String {
    s.current_hash(t).await.unwrap().unwrap().0
}

fn change(t: &Target, base_hash: &str, proposed: &str) -> NewSuggestion {
    NewSuggestion {
        action: "change".into(),
        target: t.clone(),
        entry_id: t.item_id.clone(),
        item_title: "いい".into(),
        base_hash: base_hash.into(),
        proposed_json: Some(proposed.into()),
        furigana_json: None,
        dropped_blanks: 0,
        comment: String::new(),
        parent_kind: None,
        parent_id: None,
        fingerprint: None,
    }
}

/// A suggested new verb example on `parent` (a verb id), with its new stable id.
fn addition(parent: &str, new_id: &str, jp: &str) -> NewSuggestion {
    NewSuggestion {
        action: "add".into(),
        target: target("verbs", "example", new_id),
        entry_id: parent.into(),
        item_title: jp.into(),
        base_hash: String::new(),
        proposed_json: Some(format!(
            r#"{{"id":"{new_id}","form":"te","jp":"{jp}","en":"x"}}"#
        )),
        furigana_json: None,
        dropped_blanks: 0,
        comment: String::new(),
        parent_kind: Some("entry".into()),
        parent_id: Some(parent.into()),
        fingerprint: Some(format!(r#"{{"form":"te","jp":"{jp}","en":"x"}}"#)),
    }
}

/// A suggested new word (an entry addition).
fn new_word(id: &str) -> NewSuggestion {
    NewSuggestion {
        action: "add".into(),
        target: target("words", "entry", id),
        entry_id: id.into(),
        item_title: id.into(),
        base_hash: String::new(),
        proposed_json: Some("{}".into()),
        furigana_json: None,
        dropped_blanks: 0,
        comment: String::new(),
        parent_kind: None,
        parent_id: None,
        fingerprint: Some(format!(r#"{{"id":"{id}"}}"#)),
    }
}

fn audit_actions(s: &SqliteStore) -> Vec<String> {
    let conn = s.conn.borrow();
    let mut st = conn
        .prepare("SELECT action FROM audit_log ORDER BY id")
        .unwrap();
    let rows = st.query_map([], |r| r.get::<_, String>(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

fn words_without(id_index: usize) -> Vec<u8> {
    let mut d = doc(DataFile::Words);
    d["words"].as_array_mut().unwrap().remove(id_index);
    d.to_string().into_bytes()
}

#[tokio::test(flavor = "current_thread")]
async fn an_approval_counts_while_the_hash_matches() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    s.approve(&t, &h, AIKO, T0).await.unwrap();
    let (approvals, _) = s.entry_review("words", II, BEN).await.unwrap();
    assert_eq!(approvals.len(), 1);
    assert!(approvals[0].current);
    assert!(!approvals[0].mine);
    assert_eq!(approvals[0].reviewer_name, "Aiko");
    let count = |counts: Vec<(String, u32, u32)>| {
        counts.into_iter().find(|c| c.0 == II).map(|c| c.1).unwrap()
    };
    assert_eq!(count(s.review_counts("words").await.unwrap()), 1);

    let mut d = doc(DataFile::Words);
    d["words"][0]["meaning"] = "good, fine".into();
    load(&s, DataFile::Words, d.to_string().as_bytes()).await;
    let (approvals, _) = s.entry_review("words", II, AIKO).await.unwrap();
    assert!(!approvals[0].current);
    assert!(approvals[0].mine);
    assert_eq!(count(s.review_counts("words").await.unwrap()), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn approving_twice_is_one_row() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    s.approve(&t, &h, AIKO, T0).await.unwrap();
    s.approve(&t, &h, AIKO, T0).await.unwrap();
    let (approvals, _) = s.entry_review("words", II, AIKO).await.unwrap();
    assert_eq!(approvals.len(), 1);
    let adds = audit_actions(&s)
        .into_iter()
        .filter(|a| a == "approval.add")
        .count();
    assert_eq!(adds, 2);
}

#[tokio::test(flavor = "current_thread")]
async fn an_identical_open_suggestion_is_not_duplicated() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let new = change(&t, &h, r#"{"meaning":"good"}"#);
    let first = s.add_suggestion(&new, AIKO, T0).await.unwrap().0;
    let second = s.add_suggestion(&new, AIKO, T0).await.unwrap().0;
    assert_eq!(first, second);
    let other = s
        .add_suggestion(&change(&t, &h, r#"{"meaning":"nice"}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    assert_ne!(first, other);
    s.withdraw(first, AIKO, T0).await.unwrap();
    let third = s.add_suggestion(&new, AIKO, T0).await.unwrap().0;
    assert_ne!(first, third);
    let got = s.suggestion(third, AIKO).await.unwrap().unwrap();
    assert_eq!(got.author_name, "Aiko");
    assert!(got.mine);
    assert_eq!(got.proposed, Some(serde_json::json!({"meaning": "good"})));
}

#[tokio::test(flavor = "current_thread")]
async fn stale_and_gone_are_computed_on_read() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let stale = s
        .add_suggestion(&change(&t, "old-hash", "{}"), AIKO, T0)
        .await
        .unwrap()
        .0;
    let fresh = s
        .add_suggestion(&change(&t, &h, r#"{"a":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    let got = s.suggestion(stale, BEN).await.unwrap().unwrap();
    assert!(got.stale && !got.gone);
    let got = s.suggestion(fresh, BEN).await.unwrap().unwrap();
    assert!(!got.stale && !got.gone);

    load(&s, DataFile::Words, &words_without(0)).await;
    let got = s.suggestion(fresh, BEN).await.unwrap().unwrap();
    assert!(got.gone && !got.stale);
    assert_eq!(got.item_title, "いい");
    let (_, suggestions) = s.entry_review("words", II, BEN).await.unwrap();
    assert_eq!(suggestions.len(), 2);
    assert_eq!(suggestions[0].id, fresh, "newest first");
}

#[tokio::test(flavor = "current_thread")]
async fn only_open_suggestions_can_be_decided_or_withdrawn() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let a = s
        .add_suggestion(&change(&t, &h, r#"{"a":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    assert_eq!(s.withdraw(a, BEN, T0).await, Err(StoreError::Conflict));
    s.decide(
        a,
        true,
        OwnerEdit {
            item_json: Some(r#"{"a":2}"#),
            ..OwnerEdit::default()
        },
        MARTIN,
        T0,
        &[],
        "",
    )
    .await
    .unwrap();
    let got = s.suggestion(a, MARTIN).await.unwrap().unwrap();
    assert_eq!(got.status, "accepted");
    assert_eq!(got.admin_edit, Some(serde_json::json!({"a": 2})));
    assert_eq!(got.decided_at.as_deref(), Some(T0));
    assert_eq!(
        s.decide(a, false, OwnerEdit::default(), MARTIN, T0, &[], "")
            .await,
        Err(StoreError::Conflict)
    );

    let b = s
        .add_suggestion(&change(&t, &h, r#"{"b":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.decide(b, false, OwnerEdit::default(), MARTIN, T0, &[], "")
        .await
        .unwrap();
    assert_eq!(s.withdraw(b, AIKO, T0).await, Err(StoreError::NotFound));
    assert_eq!(s.withdraw(9999, AIKO, T0).await, Err(StoreError::NotFound));
    assert_eq!(
        s.decide(9999, true, OwnerEdit::default(), MARTIN, T0, &[], "")
            .await,
        Err(StoreError::NotFound)
    );
}

#[tokio::test(flavor = "current_thread")]
async fn comments_are_listed_in_order_with_names() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let a = s
        .add_suggestion(&change(&t, &h, r#"{"a":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.add_comment(a, "Why?", MARTIN, T0).await.unwrap();
    s.add_comment(a, "Because.", AIKO, T0).await.unwrap();
    let got = s.suggestion(a, BEN).await.unwrap().unwrap();
    let names: Vec<_> = got
        .comments
        .iter()
        .map(|c| c.author_name.as_str())
        .collect();
    assert_eq!(names, ["Martin", "Aiko"]);
    assert_eq!(got.comments[1].body, "Because.");
    assert_eq!(
        s.add_comment(9999, "x", AIKO, T0).await,
        Err(StoreError::NotFound)
    );
    let inbox = s.inbox("open", MARTIN).await.unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].comments.len(), 2);
}

async fn four_word_queue(s: &SqliteStore) -> (i64, Vec<String>) {
    let ids: Vec<String> = s
        .entries("words")
        .await
        .unwrap()
        .into_iter()
        .take(4)
        .map(|e| e.item_id)
        .collect();
    let filter = QueueFilter {
        dataset: "words".into(),
        kinds: vec![],
        jlpt: vec![],
        never_approved: false,
        ids: ids.clone(),
    };
    assert_eq!(s.preview_queue(&filter).await.unwrap().len(), 4);
    let id = s
        .add_queue("Adjectives", "First four", &filter, MARTIN, T0)
        .await
        .unwrap();
    (id, ids)
}

#[tokio::test(flavor = "current_thread")]
async fn queue_progress_follows_the_counting_rules() {
    let s = setup().await;
    let (q, ids) = four_word_queue(&s).await;
    let t: Vec<Target> = ids.iter().map(|id| target("words", "entry", id)).collect();
    s.approve(&t[0], &hash(&s, &t[0]).await, AIKO, T0)
        .await
        .unwrap();
    let h1 = hash(&s, &t[1]).await;
    s.add_suggestion(&change(&t[1], &h1, "{}"), AIKO, T0)
        .await
        .unwrap();
    s.skip(q, &t[2], AIKO, T0).await.unwrap();

    let (summary, items) = s.queue(q, AIKO).await.unwrap().unwrap();
    assert_eq!(summary.title, "Adjectives");
    assert_eq!((summary.total, summary.done), (4, 3));
    let mine: Vec<_> = items.iter().map(|i| i.mine.as_deref()).collect();
    assert_eq!(
        mine,
        [Some("approved"), Some("suggested"), Some("skipped"), None]
    );
    assert_eq!(items[0].title, "いい");

    let (summary, _) = s.queue(q, BEN).await.unwrap().unwrap();
    assert_eq!((summary.done, summary.with_suggestion), (0, 1));
    let listed = s.queues(BEN, false).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].with_suggestion, 1);

    load(&s, DataFile::Words, &words_without(3)).await;
    let (summary, items) = s.queue(q, AIKO).await.unwrap().unwrap();
    assert_eq!(summary.done, 4);
    assert!(items[3].gone);
    assert!(!items[0].gone);
    let (summary, _) = s.queue(q, BEN).await.unwrap().unwrap();
    assert_eq!(summary.done, 1, "a gone item is done for everyone");
}

#[tokio::test(flavor = "current_thread")]
async fn queues_can_be_edited_noted_trimmed_and_archived() {
    let s = setup().await;
    let (q, ids) = four_word_queue(&s).await;
    let first = target("words", "entry", &ids[0]);
    s.set_queue_note(q, &first, "Is this natural?", MARTIN, T0)
        .await
        .unwrap();
    s.remove_queue_item(q, &target("words", "entry", &ids[3]), MARTIN, T0)
        .await
        .unwrap();
    let (summary, items) = s.queue(q, AIKO).await.unwrap().unwrap();
    assert_eq!(summary.total, 3);
    assert_eq!(items[0].note, "Is this natural?");
    assert_eq!(
        s.set_queue_note(q, &target("words", "entry", "nope"), "x", MARTIN, T0)
            .await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        s.skip(q, &target("words", "entry", "nope"), AIKO, T0).await,
        Err(StoreError::NotFound)
    );
    s.update_queue(q, "Renamed", "", true, MARTIN, T0)
        .await
        .unwrap();
    assert!(s.queues(AIKO, false).await.unwrap().is_empty());
    let all = s.queues(MARTIN, true).await.unwrap();
    assert_eq!(all[0].title, "Renamed");
    assert!(all[0].archived);
    assert_eq!(
        s.update_queue(999, "x", "", false, MARTIN, T0).await,
        Err(StoreError::NotFound)
    );
    assert!(s.queue(999, AIKO).await.unwrap().is_none());
}

#[tokio::test(flavor = "current_thread")]
async fn the_filter_picks_by_kind_level_and_never_approved() {
    let s = setup().await;
    let filter = QueueFilter {
        dataset: "verbs".into(),
        kinds: vec!["example".into()],
        jlpt: vec!["N5".into()],
        never_approved: false,
        ids: vec![],
    };
    let items = s.preview_queue(&filter).await.unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|i| i.kind == "example"));
    assert!(items.windows(2).all(|w| w[0].position < w[1].position));
    let verbs = doc(DataFile::Verbs);
    let n5: Vec<String> = verbs["verbs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["jlpt"] == "N5")
        .map(|v| {
            v.get("id")
                .unwrap_or(&v["dict"])
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert!(items.iter().all(|i| n5.contains(&i.entry_id)));
    let all_examples = s
        .preview_queue(&QueueFilter {
            jlpt: vec![],
            ..filter_clone(&filter)
        })
        .await
        .unwrap();
    assert!(all_examples.len() > items.len(), "other levels exist");

    let first = target("verbs", "example", &items[0].item_id);
    s.approve(&first, "an-old-hash", AIKO, T0).await.unwrap();
    let never = s
        .preview_queue(&QueueFilter {
            never_approved: true,
            ..filter_clone(&filter)
        })
        .await
        .unwrap();
    assert_eq!(never.len(), items.len() - 1);
    assert!(never.iter().all(|i| i.item_id != items[0].item_id));
}

fn filter_clone(f: &QueueFilter) -> QueueFilter {
    QueueFilter {
        dataset: f.dataset.clone(),
        kinds: f.kinds.clone(),
        jlpt: f.jlpt.clone(),
        never_approved: f.never_approved,
        ids: f.ids.clone(),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn every_write_is_audited() {
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    s.approve(&t, &h, AIKO, T0).await.unwrap();
    s.unapprove(&t, AIKO, T0).await.unwrap();
    let a = s
        .add_suggestion(&change(&t, &h, "{}"), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.withdraw(a, AIKO, T0).await.unwrap();
    let b = s
        .add_suggestion(&change(&t, &h, "{}"), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.decide(b, true, OwnerEdit::default(), MARTIN, T0, &[], "")
        .await
        .unwrap();
    let c = s
        .add_suggestion(&change(&t, &h, r#"{"c":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.decide(c, false, OwnerEdit::default(), MARTIN, T0, &[], "")
        .await
        .unwrap();
    s.add_comment(c, "ok", MARTIN, T0).await.unwrap();
    let (q, ids) = four_word_queue(&s).await;
    s.update_queue(q, "x", "", false, MARTIN, T0).await.unwrap();
    let second = target("words", "entry", &ids[1]);
    s.set_queue_note(q, &second, "n", MARTIN, T0).await.unwrap();
    s.skip(q, &second, AIKO, T0).await.unwrap();
    s.remove_queue_item(q, &second, MARTIN, T0).await.unwrap();
    let actions = audit_actions(&s);
    for name in [
        "approval.add",
        "approval.remove",
        "suggestion.add",
        "suggestion.withdraw",
        "suggestion.accept",
        "suggestion.decline",
        "comment.add",
        "queue.add",
        "queue.update",
        "queue.note",
        "queue.remove_item",
        "queue.skip",
    ] {
        assert_eq!(
            actions.iter().filter(|a| *a == name).count(),
            if name == "suggestion.add" { 3 } else { 1 },
            "{name}"
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_decision_that_loses_a_race_writes_no_audit_row() {
    use review_api::review_store::{DECIDE, INSERT_DECIDE_AUDIT, INSERT_WITHDRAW_AUDIT, WITHDRAW};
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let id = s
        .add_suggestion(&change(&t, &h, "{}"), AIKO, T0)
        .await
        .unwrap()
        .0;
    s.decide(id, true, OwnerEdit::default(), MARTIN, T0, &[], "")
        .await
        .unwrap();
    let before = audit_actions(&s).len();
    // The second tab's batch, run after the first one committed: audit first, then the update.
    let conn = s.conn.borrow();
    let logged = conn
        .execute(
            INSERT_DECIDE_AUDIT,
            rusqlite::params![T0, MARTIN, "suggestion.accept", "", id],
        )
        .unwrap();
    let changed = conn
        .execute(
            DECIDE,
            rusqlite::params![
                id,
                "accepted",
                None::<String>,
                MARTIN,
                T0,
                None::<String>,
                None::<String>,
                None::<String>
            ],
        )
        .unwrap();
    let withdrawn_log = conn
        .execute(INSERT_WITHDRAW_AUDIT, rusqlite::params![T0, AIKO, id])
        .unwrap();
    let withdrawn = conn
        .execute(WITHDRAW, rusqlite::params![id, AIKO, T0])
        .unwrap();
    drop(conn);
    assert_eq!((logged, changed, withdrawn_log, withdrawn), (0, 0, 0, 0));
    assert_eq!(audit_actions(&s).len(), before);
}

#[tokio::test(flavor = "current_thread")]
async fn the_extra_declines_write_nothing_when_the_accept_lost() {
    use review_api::review_store::{
        DECLINE_SUPERSEDED, INSERT_SUPERSEDED_AUDIT, INSERT_SUPERSEDED_COMMENT,
    };
    const T1: &str = "2026-11-05T12:00:01Z";
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let a = s
        .add_suggestion(&change(&t, &h, r#"{"a":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    let b = s
        .add_suggestion(&change(&t, &h, r#"{"b":1}"#), BEN, T0)
        .await
        .unwrap()
        .0;
    // The first tab declined Aiko's at T0; the second tab's accept of it, at T1, lost.
    s.decide(a, false, OwnerEdit::default(), MARTIN, T0, &[], "")
        .await
        .unwrap();
    let before = audit_actions(&s).len();
    let run = |sql: &str, p: &[&dyn rusqlite::ToSql]| s.conn.borrow().execute(sql, p).unwrap();
    let reason = "Declined: Aiko's suggestion was accepted instead.";
    let logged = run(INSERT_SUPERSEDED_AUDIT, rusqlite::params![T1, MARTIN, b, a]);
    let declined = run(DECLINE_SUPERSEDED, rusqlite::params![T1, MARTIN, b, a]);
    let commented = run(
        INSERT_SUPERSEDED_COMMENT,
        rusqlite::params![T1, MARTIN, b, a, reason],
    );
    let comments: i64 = s
        .conn
        .borrow()
        .query_row("SELECT COUNT(*) FROM comments", [], |r| r.get(0))
        .unwrap();
    assert_eq!((logged, declined, commented, comments), (0, 0, 0, 0));
    assert_eq!(audit_actions(&s).len(), before);
    assert_eq!(
        s.suggestion(b, MARTIN).await.unwrap().unwrap().status,
        "open"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn closing_a_request_writes_nothing_unless_this_decision_applied() {
    use review_api::review_store::{CLOSE_OPINIONS, INSERT_CLOSE_AUDIT};
    const T1: &str = "2026-11-05T12:00:01Z";
    let s = setup().await;
    let t = target("words", "entry", II);
    let h = hash(&s, &t).await;
    let a = s
        .add_suggestion(&change(&t, &h, r#"{"a":1}"#), AIKO, T0)
        .await
        .unwrap()
        .0;
    let request = s.ask_opinion(&t, BEN, "", MARTIN, T0).await.unwrap();
    // Another tab declined it at T0 without closing the request (as a Worker from before 0011 would).
    s.conn
        .borrow()
        .execute(
            "UPDATE suggestions SET status = 'declined', decided_by = ?2, decided_at = ?3 WHERE id = ?1",
            rusqlite::params![a, MARTIN, T0],
        )
        .unwrap();
    let before = audit_actions(&s).len();
    let run = |sql: &str, p: &[&dyn rusqlite::ToSql]| s.conn.borrow().execute(sql, p).unwrap();
    // This decision, at T1, lost: neither statement applies.
    let logged = run(INSERT_CLOSE_AUDIT, rusqlite::params![T1, MARTIN, a]);
    let closed = run(CLOSE_OPINIONS, rusqlite::params![T1, MARTIN, a]);
    assert_eq!((logged, closed), (0, 0));
    // Nor someone else's at T0.
    let logged = run(INSERT_CLOSE_AUDIT, rusqlite::params![T0, BEN, a]);
    let closed = run(CLOSE_OPINIONS, rusqlite::params![T0, BEN, a]);
    assert_eq!((logged, closed), (0, 0));
    // The decision that did apply closes it, with its audit row.
    let logged = run(INSERT_CLOSE_AUDIT, rusqlite::params![T0, MARTIN, a]);
    let closed = run(CLOSE_OPINIONS, rusqlite::params![T0, MARTIN, a]);
    assert_eq!((logged, closed), (1, 1));
    assert_eq!(audit_actions(&s).len(), before + 1);
    let o = s.opinion(request, MARTIN).await.unwrap().unwrap();
    assert_eq!(o.closed_at.as_deref(), Some(T0));
}

#[tokio::test(flavor = "current_thread")]
async fn an_addition_is_stored_with_its_parent() {
    let s = setup().await;
    let (id, created) = s
        .add_suggestion(
            &addition("たべる", "new001", "食べてから寝ます。"),
            AIKO,
            T0,
        )
        .await
        .unwrap();
    assert!(created);
    let got = s.suggestion(id, BEN).await.unwrap().unwrap();
    assert_eq!(got.action, "add");
    assert_eq!(got.parent_kind.as_deref(), Some("entry"));
    assert_eq!(got.parent_id.as_deref(), Some("たべる"));
    assert!(!got.stale && !got.gone && !got.landed);
    let (_, listed) = s.entry_review("verbs", "たべる", BEN).await.unwrap();
    assert_eq!(listed.iter().filter(|x| x.id == id).count(), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn the_same_addition_twice_is_one_row() {
    let s = setup().await;
    let (first, _) = s
        .add_suggestion(&addition("たべる", "new001", "同じ。"), AIKO, T0)
        .await
        .unwrap();
    let (second, created) = s
        .add_suggestion(&addition("たべる", "new002", "同じ。"), AIKO, T0)
        .await
        .unwrap();
    assert_eq!(first, second);
    assert!(!created);
}

#[tokio::test(flavor = "current_thread")]
async fn a_part_addition_goes_when_its_parent_goes() {
    let s = setup().await;
    let (id, _) = s
        .add_suggestion(&addition("たべる", "new001", "あ。"), AIKO, T0)
        .await
        .unwrap();
    let mut d = doc(DataFile::Verbs);
    d["verbs"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v["dict"] != "たべる");
    load(&s, DataFile::Verbs, d.to_string().as_bytes()).await;
    assert!(s.suggestion(id, AIKO).await.unwrap().unwrap().gone);
}

#[tokio::test(flavor = "current_thread")]
async fn an_addition_lands_after_export() {
    let s = setup().await;
    let (id, _) = s
        .add_suggestion(&new_word("noun:ねこ"), AIKO, T0)
        .await
        .unwrap();
    assert!(!s.suggestion(id, AIKO).await.unwrap().unwrap().gone);
    let mut d = doc(DataFile::Words);
    d["words"].as_array_mut().unwrap().push(serde_json::json!(
        {"class": "noun", "dict": "ねこ", "meaning": "cat", "jlpt": "N5", "forms": {}}
    ));
    load(&s, DataFile::Words, d.to_string().as_bytes()).await;
    assert!(s.suggestion(id, AIKO).await.unwrap().unwrap().landed);
}

#[tokio::test(flavor = "current_thread")]
async fn ids_in_use_cover_items_and_pending_additions() {
    let s = setup().await;
    let verbs = doc(DataFile::Verbs);
    let loaded = verbs["verbs"][0]["examples"][0]["id"].as_str().unwrap();
    assert!(s.id_in_use("verbs", loaded).await.unwrap());
    let (open, _) = s
        .add_suggestion(&addition("たべる", "open01", "あ。"), AIKO, T0)
        .await
        .unwrap();
    assert!(s.id_in_use("verbs", "open01").await.unwrap());
    let _ = open;
    let (gone, _) = s
        .add_suggestion(&addition("たべる", "gone01", "い。"), AIKO, T0)
        .await
        .unwrap();
    s.withdraw(gone, AIKO, T0).await.unwrap();
    assert!(!s.id_in_use("verbs", "gone01").await.unwrap());
    assert!(!s.id_in_use("verbs", "zzzzzz").await.unwrap());
    assert_eq!(
        s.open_add_for("verbs", "example", "open01").await.unwrap(),
        Some(open)
    );
    assert_eq!(
        s.open_add_for("verbs", "example", "gone01").await.unwrap(),
        None
    );
}

#[tokio::test(flavor = "current_thread")]
async fn additions_lists_new_entries_only() {
    let s = setup().await;
    let (word, _) = s
        .add_suggestion(&new_word("noun:ねこ"), AIKO, T0)
        .await
        .unwrap();
    s.add_suggestion(&addition("たべる", "new001", "あ。"), AIKO, T0)
        .await
        .unwrap();
    let words = s.additions("words", BEN).await.unwrap();
    assert_eq!(words.iter().map(|x| x.id).collect::<Vec<_>>(), [word]);
    assert!(s.additions("verbs", BEN).await.unwrap().is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn the_migration_keeps_existing_suggestions() {
    let s = SqliteStore::with_migrations_before("0005");
    {
        let conn = s.conn.borrow();
        conn.execute_batch(
            "INSERT INTO suggestions (action, dataset, kind, item_id, entry_id, item_title, base_hash, author, created_at)
             VALUES ('change', 'words', 'entry', 'noun:x', 'noun:x', 'x', 'h', 'aiko@example.com', 't');
             INSERT INTO comments (suggestion_id, author, body, created_at) VALUES (1, 'aiko@example.com', 'hi', 't');",
        )
        .unwrap();
    }
    s.apply_migrations_from("0005");
    let got = s.suggestion(1, AIKO).await.unwrap().unwrap();
    assert_eq!(got.action, "change");
    assert_eq!(got.parent_kind, None);
    assert_eq!(got.comments.len(), 1);
}

fn read_at(s: &SqliteStore, user: &str, id: i64) -> Option<String> {
    s.conn
        .borrow()
        .query_row(
            "SELECT read_at FROM thread_reads WHERE user = ?1 AND suggestion_id = ?2",
            rusqlite::params![user, id],
            |r| r.get(0),
        )
        .ok()
}

#[tokio::test(flavor = "current_thread")]
async fn migration_0008_marks_existing_threads_read() {
    let s = SqliteStore::with_migrations_before("0008");
    {
        let conn = s.conn.borrow();
        conn.execute_batch(
            "INSERT INTO suggestions (action, dataset, kind, item_id, entry_id, item_title, base_hash, author, created_at)
             VALUES ('change', 'words', 'entry', 'noun:x', 'noun:x', 'x', 'h', 'aiko@example.com', 't');
             INSERT INTO comments (suggestion_id, author, body, created_at) VALUES (1, 'ben@example.com', 'hi', 't');",
        )
        .unwrap();
    }
    s.apply_migrations_from("0008");
    for who in ["aiko@example.com", "ben@example.com"] {
        let at = read_at(&s, who, 1).unwrap_or_default();
        assert!(at.starts_with("20") && at.ends_with('Z'), "{who}: {at:?}");
    }
    assert_eq!(read_at(&s, "martin@example.com", 1), None);
}

#[tokio::test(flavor = "current_thread")]
async fn mark_read_never_moves_back() {
    let s = SqliteStore::new();
    {
        let conn = s.conn.borrow();
        conn.execute_batch(
            "INSERT INTO suggestions (action, dataset, kind, item_id, entry_id, item_title, base_hash, author, created_at)
             VALUES ('change', 'words', 'entry', 'noun:x', 'noun:x', 'x', 'h', 'aiko@example.com', 't');",
        )
        .unwrap();
    }
    s.mark_read(AIKO, &[1], "2026-11-10T12:00:00.000Z")
        .await
        .unwrap();
    s.mark_read(AIKO, &[1], "2026-11-09T12:00:00.000Z")
        .await
        .unwrap();
    assert_eq!(
        read_at(&s, AIKO, 1).as_deref(),
        Some("2026-11-10T12:00:00.000Z")
    );
    s.mark_read(AIKO, &[99], "2026-11-10T12:00:00.000Z")
        .await
        .unwrap();
    assert_eq!(read_at(&s, AIKO, 99), None);
}

#[test]
fn the_replies_query_reads_comments_through_indexes() {
    let s = SqliteStore::new();
    let conn = s.conn.borrow();
    let plan: Vec<String> = conn
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {}",
            review_api::review_store::SELECT_REPLIES
        ))
        .unwrap()
        .query_map(rusqlite::params![AIKO, 50], |r| r.get::<_, String>(3))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let scans: Vec<&String> = plan
        .iter()
        .filter(|l| {
            l.starts_with("SCAN")
                // The table's name or its alias; "SCAN course_events" reads a CTE already gathered.
                && l.split(' ').any(|w| matches!(w, "c" | "comments" | "course_comments"))
                && !l.contains("INDEX")
        })
        .collect();
    assert!(
        scans.is_empty(),
        "full scans of comments: {scans:?}\n{plan:#?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn many_threads_are_marked_read_in_one_statement() {
    let s = SqliteStore::new();
    {
        let conn = s.conn.borrow();
        for _ in 0..3 {
            conn.execute(
                "INSERT INTO suggestions (action, dataset, kind, item_id, entry_id, item_title, base_hash, author, created_at)
                 VALUES ('change', 'words', 'entry', 'noun:x', 'noun:x', 'x', 'h', 'aiko@example.com', 't')",
                [],
            )
            .unwrap();
        }
        let n = conn
            .execute(
                review_api::review_store::UPSERT_READS,
                rusqlite::params![AIKO, "[1, 2, 3, 99]", "2026-11-10T12:00:00.000Z"],
            )
            .unwrap();
        assert_eq!(n, 3);
    }
    for id in 1..=3 {
        assert_eq!(
            read_at(&s, AIKO, id).as_deref(),
            Some("2026-11-10T12:00:00.000Z")
        );
    }
}
