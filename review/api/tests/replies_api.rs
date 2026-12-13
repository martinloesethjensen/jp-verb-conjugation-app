mod support;

use review_api::data::DataFile;
use serde_json::{json, Value};
use support::review::*;
use support::sqlite::SqliteStore;

/// A minute after T0's day starts, plus `n` minutes: distinct, ordered timestamps.
fn at(n: u32) -> String {
    format!("2026-11-10T12:{n:02}:00.000Z")
}

/// たべる's first example: `(id, hash)`.
async fn example(s: &SqliteStore) -> (String, String) {
    let r = get(
        s,
        &format!(
            "/api/review?{}",
            q(&[("dataset", "verbs"), ("id", "たべる")])
        ),
        AIKO,
    )
    .await;
    let part = r.body["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kind"] == "example")
        .unwrap()
        .clone();
    let _ = doc(DataFile::Verbs);
    (
        part["item_id"].as_str().unwrap().into(),
        part["content_hash"].as_str().unwrap().into(),
    )
}

async fn suggest(s: &SqliteStore, who: &str, en: &str, n: u32) -> Value {
    let (id, hash) = example(s).await;
    let body = json!({"dataset": "verbs", "kind": "example", "id": id, "base_hash": hash,
        "action": "change", "edits": {"en": en}});
    let r = post_at(s, "/api/suggest", body, who, &at(n)).await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].clone()
}

async fn comment(s: &SqliteStore, id: &Value, who: &str, body: &str, n: u32) {
    let r = post_at(
        s,
        "/api/comment",
        json!({"suggestion_id": id, "body": body}),
        who,
        &at(n),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
}

async fn replies(s: &SqliteStore, who: &str) -> (u64, Vec<Value>) {
    let r = get(s, "/api/replies", who).await;
    assert_eq!(r.status, 200, "{}", r.body);
    (
        r.body["unread"].as_u64().unwrap(),
        r.body["replies"].as_array().unwrap().clone(),
    )
}

fn summary(list: &[Value]) -> Vec<(String, String, bool)> {
    list.iter()
        .map(|r| {
            (
                r["what"].as_str().unwrap().to_string(),
                r["by_name"].as_str().unwrap().to_string(),
                r["unread"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "current_thread")]
async fn the_author_hears_about_replies_and_decisions() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Hear about it.", 1).await;
    comment(&s, &id, BEN, "Nice.", 2).await;
    let r = post_at(
        &s,
        "/api/decide",
        json!({"id": id, "decision": "accept", "reply": "Thanks!"}),
        KEIKO,
        &at(3),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let (unread, list) = replies(&s, AIKO).await;
    assert_eq!(unread, 3);
    assert_eq!(
        summary(&list),
        [
            ("comment".into(), "Keiko".into(), true),
            ("accepted".into(), "Keiko".into(), true),
            ("comment".into(), "Ben".into(), true),
        ]
    );
    assert_eq!(list[0]["body"], "Thanks!");
    assert_eq!(list[1]["body"], "");
    assert_eq!(list[2]["suggestion_id"], id);
    assert_eq!(list[2]["dataset"], "verbs");
    assert_eq!(list[2]["entry_id"], "たべる");
    assert_eq!(list[2]["action"], "change");
}

#[tokio::test(flavor = "current_thread")]
async fn a_commenter_hears_only_what_came_after_their_comment() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Order matters.", 1).await;
    comment(&s, &id, BEN, "First.", 2).await;
    comment(&s, &id, KEIKO, "Second.", 3).await;
    comment(&s, &id, BEN, "Third.", 4).await;
    comment(&s, &id, AIKO, "Fourth.", 5).await;
    let (unread, list) = replies(&s, BEN).await;
    assert_eq!(unread, 1);
    let fresh: Vec<_> = list.iter().filter(|r| r["unread"] == true).collect();
    assert_eq!(fresh.len(), 1);
    assert_eq!(fresh[0]["body"], "Fourth.");
    assert!(list.iter().all(|r| r["by_name"] != "Ben"));
}

#[tokio::test(flavor = "current_thread")]
async fn nothing_you_did_yourself_is_an_event() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Keiko decides.", 1).await;
    let r = post_at(
        &s,
        "/api/decide",
        json!({"id": id, "decision": "accept", "reply": "Done."}),
        KEIKO,
        &at(2),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(replies(&s, KEIKO).await, (0, vec![]));
    let gone = suggest(&s, BEN, "Withdrawn.", 3).await;
    let r = post_at(
        &s,
        "/api/suggest/withdraw",
        json!({"id": gone}),
        BEN,
        &at(4),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(replies(&s, BEN).await, (0, vec![]));
}

#[tokio::test(flavor = "current_thread")]
async fn marking_read_clears_the_count() {
    let s = seeded().await;
    let a = suggest(&s, AIKO, "One.", 1).await;
    let b = suggest(&s, AIKO, "Two.", 2).await;
    let c = suggest(&s, AIKO, "Three.", 3).await;
    for id in [&a, &b, &c] {
        comment(&s, id, BEN, "Reply.", 4).await;
    }
    assert_eq!(replies(&s, AIKO).await.0, 3);
    let r = post_at(&s, "/api/replies/read", json!({"ids": [a]}), AIKO, &at(5)).await;
    assert_eq!(
        (r.status, r.body["unread"].as_u64()),
        (200, Some(2)),
        "{}",
        r.body
    );
    let (unread, list) = replies(&s, AIKO).await;
    assert_eq!(unread, 2);
    assert_eq!(list.len(), 3);
    assert_eq!(list.iter().filter(|r| r["unread"] == false).count(), 1);
    let r = post_at(&s, "/api/replies/read", json!({"all": true}), AIKO, &at(6)).await;
    assert_eq!(
        (r.status, r.body["unread"].as_u64()),
        (200, Some(0)),
        "{}",
        r.body
    );
    for body in [
        json!({}),
        json!({"ids": []}),
        json!({"ids": (0..201).collect::<Vec<_>>()}),
    ] {
        let r = post_at(&s, "/api/replies/read", body.clone(), AIKO, &at(7)).await;
        assert_eq!(r.status, 400, "{body}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn an_uninvolved_person_hears_nothing() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Just us.", 1).await;
    comment(&s, &id, BEN, "Yes.", 2).await;
    assert_eq!(replies(&s, MARTIN).await, (0, vec![]));
}

#[tokio::test(flavor = "current_thread")]
async fn a_long_comment_is_cut_in_the_list() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Long.", 1).await;
    let long: String = "長".repeat(300);
    comment(&s, &id, BEN, &long, 2).await;
    let (_, list) = replies(&s, AIKO).await;
    let body = list[0]["body"].as_str().unwrap();
    assert_eq!(body.chars().count(), 141);
    assert!(body.ends_with('…'));
}

// --- Second opinions ---------------------------------------------------------------------------------

fn number(s: &SqliteStore, email: &str) -> i64 {
    s.conn
        .borrow()
        .query_row("SELECT rowid FROM users WHERE email = ?1", [email], |r| {
            r.get(0)
        })
        .unwrap()
}

/// Keiko asks Ben about the example; returns the request's id.
async fn ask(s: &SqliteStore, question: &str, n: u32) -> i64 {
    let (id, _) = example(s).await;
    let r = post_at(
        s,
        "/api/opinion/ask",
        json!({"dataset": "verbs", "kind": "example", "id": id, "user": number(s, BEN),
            "question": question}),
        KEIKO,
        &at(n),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].as_i64().unwrap()
}

fn of_kind<'a>(list: &'a [Value], what: &str) -> Vec<&'a Value> {
    list.iter().filter(|r| r["what"] == what).collect()
}

#[tokio::test(flavor = "current_thread")]
async fn the_asked_person_and_the_authors_are_told_when_asked() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Which reads better?", 1).await;
    ask(&s, "Does this sound natural?", 2).await;
    for who in [BEN, AIKO] {
        let (unread, list) = replies(&s, who).await;
        let asked = of_kind(&list, "opinion_asked");
        assert_eq!(asked.len(), 1, "{who}");
        assert_eq!(unread, 1, "{who}");
        assert_eq!(asked[0]["by_name"], "Keiko");
        assert_eq!(asked[0]["asked_of_name"], "Ben");
        assert_eq!(asked[0]["body"], "Does this sound natural?");
        assert_eq!(asked[0]["suggestion_id"], id);
        assert_eq!(asked[0]["unread"], true);
        // Ben is asked; Aiko only hears of it.
        assert_eq!(asked[0]["to_you"], who == BEN, "{who}");
    }
    let (unread, list) = replies(&s, KEIKO).await;
    assert_eq!((unread, list.len()), (0, 0));
}

#[tokio::test(flavor = "current_thread")]
async fn a_suggestion_made_after_the_question_is_not_told() {
    let s = seeded().await;
    suggest(&s, AIKO, "Before.", 1).await;
    ask(&s, "Which one?", 2).await;
    let (id, hash) = example(&s).await;
    let r = post_at(
        &s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "example", "id": id, "base_hash": hash,
            "action": "change", "edits": {"en": "After."}}),
        MARTIN,
        &at(3),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let (_, list) = replies(&s, MARTIN).await;
    assert!(list.is_empty(), "{list:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn the_asker_and_authors_are_told_the_answer() {
    let s = seeded().await;
    let sid = suggest(&s, AIKO, "Pick me.", 1).await;
    let req = ask(&s, "Which one?", 2).await;
    let r = post_at(
        &s,
        "/api/opinion/answer",
        json!({"id": req, "pick": sid, "body": "This one is natural."}),
        BEN,
        &at(3),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    for who in [KEIKO, AIKO] {
        let (_, list) = replies(&s, who).await;
        let answered = of_kind(&list, "opinion_answered");
        assert_eq!(answered.len(), 1, "{who}");
        assert_eq!(answered[0]["by_name"], "Ben");
        assert_eq!(answered[0]["asked_of_name"], "Ben");
        assert_eq!(answered[0]["body"], "This one is natural.");
        assert_eq!(answered[0]["unread"], true);
        // Keiko asked, so the answer is for her; Aiko only hears of it.
        assert_eq!(answered[0]["to_you"], who == KEIKO, "{who}");
    }
    let (_, list) = replies(&s, BEN).await;
    assert!(of_kind(&list, "opinion_answered").is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn the_asked_person_is_told_of_a_cancel() {
    let s = seeded().await;
    suggest(&s, AIKO, "Never mind.", 1).await;
    let req = ask(&s, "Which one?", 2).await;
    let r = post_at(&s, "/api/opinion/cancel", json!({"id": req}), KEIKO, &at(3)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let (_, list) = replies(&s, BEN).await;
    let cancelled = of_kind(&list, "opinion_cancelled");
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0]["by_name"], "Keiko");
    assert_eq!(cancelled[0]["asked_of_name"], "Ben");
    assert_eq!(cancelled[0]["to_you"], true);
    let (_, list) = replies(&s, KEIKO).await;
    assert!(of_kind(&list, "opinion_cancelled").is_empty());
    let (_, list) = replies(&s, AIKO).await;
    assert!(of_kind(&list, "opinion_cancelled").is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn reading_the_anchor_thread_reads_opinion_events() {
    let s = seeded().await;
    let id = suggest(&s, AIKO, "Read me.", 1).await;
    ask(&s, "Which one?", 2).await;
    for who in [BEN, AIKO] {
        assert_eq!(replies(&s, who).await.0, 1, "{who}");
        let r = post_at(&s, "/api/replies/read", json!({"ids": [id]}), who, &at(10)).await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.body["unread"], 0, "{who}");
    }
}

// --- Course events (step 7, PR 7C) -------------------------------------------------------------------

async fn course_comment(s: &SqliteStore, id: &str, who: &str, n: u32) {
    let body = json!({"id": id, "body": "Nice order."});
    let r = post_at(s, "/api/course/comment", body, who, &at(n)).await;
    assert_eq!(r.status, 201, "{}", r.body);
}

fn course_events(list: &[Value]) -> Vec<(String, String, bool)> {
    summary(list)
        .into_iter()
        .filter(|(what, _, _)| what.starts_with("course_"))
        .collect()
}

#[tokio::test(flavor = "current_thread")]
async fn author_told_of_comment_approval_and_changes() {
    let s = seeded().await;
    let id = course_in_review(&s, AIKO).await;
    course_comment(&s, &id, BEN, 1).await;
    let r = post_at(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": course_version(&s, &id)}),
        KEIKO,
        &at(2),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let (unread, list) = replies(&s, AIKO).await;
    assert_eq!(unread, 2);
    assert_eq!(
        summary(&list),
        vec![
            ("course_approved".into(), "Keiko".into(), true),
            ("course_comment".into(), "Ben".into(), true),
        ]
    );
    let approved = &list[0];
    assert_eq!(approved["course_id"], json!(id));
    assert_eq!(approved["suggestion_id"], 0);
    assert_eq!(approved["item_title"], "Food");
    assert_eq!(approved["dataset"], "");
    assert_eq!(list[1]["body"], "Nice order.");
    assert!(!approved.to_string().contains("@example.com"));

    // Changes asked is one event, not also a comment.
    let id = course_in_review(&s, AIKO).await;
    let body = json!({"id": id, "version": course_version(&s, &id), "comment": "Add a goal."});
    let r = post_at(&s, "/api/course/changes", body, KEIKO, &at(3)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let (_, list) = replies(&s, AIKO).await;
    let mine: Vec<_> = list
        .iter()
        .filter(|e| e["course_id"] == json!(id))
        .collect();
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0]["what"], "course_changes");
    assert_eq!(mine[0]["body"], "Add a goal.");
}

#[tokio::test(flavor = "current_thread")]
async fn commenter_told_of_later_comments() {
    let s = seeded().await;
    let id = course_in_review(&s, AIKO).await;
    course_comment(&s, &id, MARTIN, 1).await;
    course_comment(&s, &id, BEN, 2).await;
    course_comment(&s, &id, KEIKO, 3).await;
    // Ben hears only Keiko's, which came after his own.
    let (unread, list) = replies(&s, BEN).await;
    assert_eq!(unread, 1);
    assert_eq!(
        course_events(&list),
        vec![("course_comment".into(), "Keiko".into(), true)]
    );
    // Martin hears Ben's and Keiko's.
    assert_eq!(replies(&s, MARTIN).await.0, 2);
    // Someone who never commented hears nothing.
    assert_eq!(replies(&s, KEIKO).await.0, 0);
}

#[tokio::test(flavor = "current_thread")]
async fn never_told_of_own_course_actions() {
    let s = seeded().await;
    let id = course_in_review(&s, AIKO).await;
    course_comment(&s, &id, AIKO, 1).await;
    course_comment(&s, &id, BEN, 2).await;
    course_comment(&s, &id, BEN, 3).await;
    let r = post_at(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": course_version(&s, &id)}),
        KEIKO,
        &at(4),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        replies(&s, BEN).await.0,
        0,
        "his own comments, her approval is not his"
    );
    assert_eq!(replies(&s, KEIKO).await, (0, vec![]));
    let (_, list) = replies(&s, AIKO).await;
    assert!(list.iter().all(|e| e["by_name"] != "Aiko"), "{list:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn reading_the_course_clears_its_events() {
    let s = seeded().await;
    let a = course_in_review(&s, AIKO).await;
    let b = course_in_review(&s, AIKO).await;
    course_comment(&s, &a, BEN, 1).await;
    course_comment(&s, &b, BEN, 2).await;
    assert_eq!(replies(&s, AIKO).await.0, 2);
    let r = post_at(
        &s,
        "/api/replies/read",
        json!({"courses": [a]}),
        AIKO,
        &at(3),
    )
    .await;
    assert_eq!(
        (r.status, r.body["unread"].as_u64()),
        (200, Some(1)),
        "{}",
        r.body
    );
    let (unread, list) = replies(&s, AIKO).await;
    assert_eq!((unread, list.len()), (1, 2));
    let r = post_at(&s, "/api/replies/read", json!({"all": true}), AIKO, &at(4)).await;
    assert_eq!(
        (r.status, r.body["unread"].as_u64()),
        (200, Some(0)),
        "{}",
        r.body
    );
    // A later comment is unread again.
    course_comment(&s, &a, BEN, 5).await;
    assert_eq!(replies(&s, AIKO).await.0, 1);
    for body in [json!({"courses": []}), json!({"courses": [1]})] {
        let r = post_at(&s, "/api/replies/read", body.clone(), AIKO, &at(6)).await;
        assert_eq!(r.status, 400, "{body}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn course_events_count_in_unread() {
    let s = seeded().await;
    let sid = suggest(&s, AIKO, "One.", 1).await;
    comment(&s, &sid, BEN, "Reply.", 2).await;
    let id = course_in_review(&s, AIKO).await;
    course_comment(&s, &id, BEN, 3).await;
    let r = post_at(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": course_version(&s, &id)}),
        KEIKO,
        &at(4),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let (unread, list) = replies(&s, AIKO).await;
    assert_eq!((unread, list.len()), (3, 3));
    // Marking only the suggestion thread leaves the course events.
    let r = post_at(&s, "/api/replies/read", json!({"ids": [sid]}), AIKO, &at(5)).await;
    assert_eq!(r.body["unread"], 2);
}
