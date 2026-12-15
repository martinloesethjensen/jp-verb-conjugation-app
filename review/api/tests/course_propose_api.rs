//! Proposing a new grammar point from a course lesson (step 7, PR 7D): `POST /api/course/propose`, how a
//! proposal item reads, the checks about proposals and the course shown on the inbox.

mod support;

use serde_json::{json, Value};
use support::review::*;
use support::sqlite::SqliteStore;

const T1: &str = "2026-11-06T12:00:00Z";

fn point(id: &str) -> Value {
    json!({"id": id, "title": "てみる", "summary": "Try doing something to see what happens.",
           "jlpt": "N4", "usage_heading": "Trying", "usage_explanation": "Try it and see.",
           "example_jp": "やってみます。", "example_en": "I will try it."})
}

fn verbs(s: &SqliteStore, n: usize) -> Vec<Value> {
    let conn = s.conn.borrow();
    let mut st = conn
        .prepare(
            "SELECT item_id FROM items WHERE dataset = 'verbs' AND kind = 'entry' ORDER BY item_id LIMIT ?1",
        )
        .unwrap();
    st.query_map([n as i64], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|id| json!({"dataset": "verbs", "kind": "entry", "item_id": id.unwrap()}))
        .collect()
}

/// A draft by `who` with one complete lesson holding `items`; returns (course id, lesson id).
async fn draft(s: &SqliteStore, who: &str, items: Vec<Value>) -> (String, String) {
    let r = post(
        s,
        "/api/course/create",
        json!({"start": "scratch", "title": "Secret title"}),
        who,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.body["id"].as_str().unwrap().to_string();
    let save = json!({"id": id, "title": "Secret title", "summary": "Eating", "lessons": [
        {"title": "Eat", "goal": "Order a meal", "note": "", "items": items}]});
    let r = post(s, "/api/course/save", save, who).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let lesson = r.body["lessons"][0]["id"].as_str().unwrap().to_string();
    (id, lesson)
}

async fn propose(
    s: &SqliteStore,
    who: &str,
    course: &str,
    lesson: &str,
    fields: Value,
) -> Response {
    post(
        s,
        "/api/course/propose",
        json!({"course": course, "lesson": lesson, "fields": fields}),
        who,
    )
    .await
}

async fn course(s: &SqliteStore, id: &str, who: &str) -> Value {
    get(s, &format!("/api/course?{}", q(&[("id", id)])), who)
        .await
        .body
}

async fn checks(s: &SqliteStore, id: &str, who: &str) -> Value {
    get(s, &format!("/api/course/checks?{}", q(&[("id", id)])), who)
        .await
        .body
}

fn failing(body: &Value) -> Vec<&str> {
    body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["ok"] == false)
        .map(|c| c["id"].as_str().unwrap())
        .collect()
}

fn count(s: &SqliteStore, sql: &str) -> i64 {
    s.conn.borrow().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn suggestions(s: &SqliteStore) -> i64 {
    count(s, "SELECT COUNT(*) FROM suggestions")
}

fn course_items(s: &SqliteStore, id: &str) -> i64 {
    count(
        s,
        &format!("SELECT COUNT(*) FROM course_items WHERE course_id = '{id}'"),
    )
}

async fn inbox(s: &SqliteStore, who: &str) -> Vec<Value> {
    let r = get(s, "/api/inbox", who).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.body["suggestions"].as_array().unwrap().clone()
}

async fn decide(s: &SqliteStore, who: &str, id: &Value, decision: &str) -> Response {
    post(
        s,
        "/api/decide",
        json!({"id": id, "decision": decision}),
        who,
    )
    .await
}

#[tokio::test(flavor = "current_thread")]
async fn proposal_lands_in_inbox_and_lesson() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 2)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let items = r.body["lessons"][0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "it goes at the end");
    let item = &items[2];
    assert_eq!(item["dataset"], "grammar");
    assert_eq!(item["kind"], "entry");
    assert_eq!(item["item_id"], "miteiru");
    assert_eq!(item["course_kind"], "grammar");
    assert_eq!(item["title"], "てみる");
    assert_eq!(item["loaded"], false);
    assert_eq!(item["jlpt"], Value::Null);
    assert_eq!(item["proposal"]["status"], "open");

    assert!(!r.body.to_string().contains('@'), "no email in {}", r.body);
    // A teacher sees the proposal in the inbox, with the draft's title, lesson number and no link.
    let open = inbox(&s, KEIKO).await;
    assert!(
        !json!(open).to_string().contains('@'),
        "no email in the inbox"
    );
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["id"], item["proposal"]["id"]);
    assert_eq!(open[0]["action"], "add");
    assert_eq!(open[0]["item_title"], "てみる");
    assert_eq!(
        open[0]["course"],
        json!({"id": id, "title": "Secret title", "lesson": 1, "visible": false})
    );
    // The owner may open any draft: then it says whose it is and where it stands, never an email.
    let open = inbox(&s, MARTIN).await;
    assert_eq!(
        open[0]["course"],
        json!({"id": id, "title": "Secret title", "lesson": 1, "visible": true,
               "mine": false, "status": "draft"})
    );
    // The audit rows: the suggestion's and the course's.
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        1
    );
    assert_eq!(
        count(
            &s,
            &format!("SELECT COUNT(*) FROM audit_log WHERE target = 'course/{id}' AND action = 'course.propose' AND actor = '{AIKO}'")
        ),
        1
    );
    // The author, a teacher, sees it as theirs.
    let (own, own_lesson) = draft(&s, KEIKO, verbs(&s, 1)).await;
    let r = propose(&s, KEIKO, &own, &own_lesson, {
        let mut f = point("other");
        f["title"] = json!("ながら");
        f
    })
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let mine = inbox(&s, KEIKO).await;
    let theirs = mine
        .iter()
        .find(|x| x["course"]["id"] == json!(own))
        .unwrap();
    assert_eq!(theirs["course"]["mine"], true);
    assert_eq!(theirs["course"]["status"], "draft");
    assert!(!json!(mine).to_string().contains('@'));
}

#[tokio::test(flavor = "current_thread")]
async fn the_course_is_touched_and_a_second_lesson_gets_its_own_number() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // A second lesson, so the inbox says "lesson 2".
    let c = course(&s, &id, AIKO).await;
    let mut lessons = c["lessons"].as_array().unwrap().clone();
    lessons.push(json!({"title": "Drink", "goal": "Order a drink", "note": "", "items": []}));
    let save = json!({"id": id, "title": "Secret title", "lessons": lessons});
    let saved = post(&s, "/api/course/save", save, AIKO).await;
    let second = saved.body["lessons"][1]["id"].as_str().unwrap().to_string();
    assert_ne!(second, lesson);
    let r = post_at(
        &s,
        "/api/course/propose",
        json!({"course": id, "lesson": second, "fields": point("miteiru"), "comment": "Needed for lesson 2"}),
        AIKO,
        T1,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["updated_at"], T1);
    assert_eq!(
        inbox(&s, KEIKO).await[0]["course"]["lesson"],
        2,
        "numbered from 1"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn author_cannot_accept_own_proposal_in_own_course() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, MARTIN, verbs(&s, 1)).await;
    let r = propose(&s, MARTIN, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    let r = decide(&s, MARTIN, &sid, "accept").await;
    assert_eq!(r.status, 403, "{}", r.body);
    // A reviewer who is not a decider can't either; a teacher can.
    let (id2, lesson2) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id2, &lesson2, point("other")).await;
    let sid2 = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    assert_eq!(decide(&s, AIKO, &sid2, "accept").await.status, 403);
    assert_eq!(decide(&s, KEIKO, &sid2, "accept").await.status, 200);
}

#[tokio::test(flavor = "current_thread")]
async fn only_the_author_of_a_draft_with_that_lesson_may_propose() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let before = (suggestions(&s), course_items(&s, &id));
    // A draft is hidden from others; the owner sees it but isn't its author.
    let r = propose(&s, BEN, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 404, "{}", r.body);
    let r = propose(&s, MARTIN, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 403, "{}", r.body);
    let r = propose(&s, AIKO, "nocour", &lesson, point("miteiru")).await;
    assert_eq!(r.status, 404);
    let r = propose(&s, AIKO, &id, "nolsn1", point("miteiru")).await;
    assert_eq!(r.status, 400, "{}", r.body);
    // Not a draft: in review, the author can't add to it, and nothing is written.
    s.execute(&format!(
        "UPDATE courses SET status = 'in_review' WHERE id = '{id}'"
    ));
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!((suggestions(&s), course_items(&s, &id)), before);
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        0
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_full_lesson_writes_nothing() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let n = 79;
    s.execute(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {n}) \
         INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id) \
         SELECT '{id}', '{lesson}', i, 'verbs', 'entry', 'filler' || i FROM n"
    ));
    assert_eq!(course_items(&s, &id), 80);
    let before = suggestions(&s);
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 400, "{}", r.body);
    assert_eq!(suggestions(&s), before, "no suggestion row either");
    assert_eq!(course_items(&s, &id), 80);
}

#[tokio::test(flavor = "current_thread")]
async fn the_add_errors_pass_through_and_write_nothing() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // Missing field.
    let mut bad = point("miteiru");
    bad.as_object_mut().unwrap().remove("summary");
    let r = propose(&s, AIKO, &id, &lesson, bad).await;
    assert_eq!(r.status, 400, "{}", r.body);
    // An id that a loaded grammar point already has.
    let loaded: String = s
        .conn
        .borrow()
        .query_row(
            "SELECT item_id FROM items WHERE dataset = 'grammar' AND kind = 'entry' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let r = propose(&s, AIKO, &id, &lesson, point(&loaded)).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(suggestions(&s), 0);
    assert_eq!(course_items(&s, &id), 1);
    // Unknown body keys are refused like everywhere else.
    let r = post(
        &s,
        "/api/course/propose",
        json!({"course": id, "lesson": lesson, "fields": point("miteiru"), "dataset": "verbs"}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 400, "{}", r.body);
}

#[tokio::test(flavor = "current_thread")]
async fn a_double_tap_gives_one_suggestion_and_one_item() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let second = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!((first.status, second.status), (201, 200), "{}", second.body);
    assert_eq!(suggestions(&s), 1);
    assert_eq!(course_items(&s, &id), 2);
    assert_eq!(
        second.body["lessons"][0]["items"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        1,
        "the repeat writes nothing"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn the_same_point_in_a_second_lesson_links_the_open_suggestion() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let c = course(&s, &id, AIKO).await;
    let mut lessons = c["lessons"].as_array().unwrap().clone();
    lessons.push(json!({"title": "Drink", "goal": "Order a drink", "note": "", "items": []}));
    let saved = post(
        &s,
        "/api/course/save",
        json!({"id": id, "title": "Secret title", "lessons": lessons}),
        AIKO,
    )
    .await;
    let second = saved.body["lessons"][1]["id"].as_str().unwrap().to_string();
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(first.status, 201);
    let again = propose(&s, AIKO, &id, &second, point("miteiru")).await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(suggestions(&s), 1);
    assert_eq!(again.body["lessons"][1]["items"][0]["item_id"], "miteiru");
    assert_eq!(
        again.body["lessons"][1]["items"][0]["proposal"]["id"],
        first.body["lessons"][0]["items"][1]["proposal"]["id"]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_lost_race_leaves_no_open_suggestion() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // The course leaves draft after the route's checks, as the suggestion row is written.
    s.execute(&format!(
        "CREATE TRIGGER race AFTER INSERT ON suggestions BEGIN \
         UPDATE courses SET status = 'in_review' WHERE id = '{id}'; END"
    ));
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(suggestions(&s), 1);
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM suggestions WHERE status = 'open'"),
        0,
        "no open suggestion"
    );
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM suggestions WHERE status = 'withdrawn'"
        ),
        1
    );
    assert_eq!(course_items(&s, &id), 1, "no course item");
}

#[tokio::test(flavor = "current_thread")]
async fn a_failed_withdraw_is_not_silent() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    s.execute(&format!(
        "CREATE TRIGGER race AFTER INSERT ON suggestions BEGIN \
         UPDATE courses SET status = 'in_review' WHERE id = '{id}'; END"
    ));
    s.execute(
        "CREATE TRIGGER stuck BEFORE UPDATE ON suggestions BEGIN SELECT RAISE(ABORT, 'no'); END",
    );
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert!(
        r.body["error"]
            .as_str()
            .unwrap()
            .contains("sent but not added to the lesson"),
        "{}",
        r.body
    );
    assert_eq!(course_items(&s, &id), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn a_repeat_in_a_full_lesson_is_still_ok_and_a_new_point_is_not() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(first.status, 201);
    s.execute(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 78) \
         INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id) \
         SELECT '{id}', '{lesson}', i + 10, 'verbs', 'entry', 'filler' || i FROM n"
    ));
    assert_eq!(course_items(&s, &id), 80);
    let before = (suggestions(&s), course_items(&s, &id));
    let again = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!((suggestions(&s), course_items(&s, &id)), before);
    let other = propose(&s, AIKO, &id, &lesson, point("another")).await;
    assert_eq!(other.status, 400, "{}", other.body);
    assert_eq!((suggestions(&s), course_items(&s, &id)), before);
}

#[tokio::test(flavor = "current_thread")]
async fn the_inbox_prefers_a_course_the_viewer_may_open() {
    let s = seeded().await;
    let (a, lesson_a) = draft(&s, AIKO, verbs(&s, 1)).await;
    let (b, lesson_b) = draft(&s, AIKO, verbs(&s, 1)).await;
    assert_eq!(
        propose(&s, AIKO, &a, &lesson_a, point("miteiru"))
            .await
            .status,
        201
    );
    assert_eq!(
        propose(&s, AIKO, &b, &lesson_b, point("miteiru"))
            .await
            .status,
        200
    );
    // One is a private draft, the other is in review: a teacher is pointed to the one she can open.
    for (draft_id, open_id) in [(&a, &b), (&b, &a)] {
        s.execute("UPDATE courses SET status = 'draft'");
        s.execute(&format!(
            "UPDATE courses SET status = 'in_review' WHERE id = '{open_id}'"
        ));
        let rows = inbox(&s, KEIKO).await;
        assert_eq!(rows[0]["course"]["id"], json!(open_id), "not {draft_id}");
        assert_eq!(rows[0]["course"]["visible"], true);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_store_refuses_a_link_once_the_course_left_draft() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // The status moves on between the route's checks and the link: the store refuses the link itself.
    s.execute(&format!(
        "UPDATE courses SET status = 'in_review' WHERE id = '{id}'"
    ));
    use review_api::course_store::CourseStore;
    use review_api::review_store::Target;
    let t = Target {
        dataset: "grammar".into(),
        kind: "entry".into(),
        item_id: "miteiru".into(),
    };
    let r = s.link_proposal(&id, &lesson, &t, 1, AIKO, T1).await;
    assert_eq!(r, Err(review_api::course_store::CourseError::Conflict));
    assert_eq!(course_items(&s, &id), 1);
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        0
    );
}

#[tokio::test(flavor = "current_thread")]
async fn send_works_with_an_open_proposal_but_approve_waits() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, KEIKO, verbs(&s, 1)).await;
    propose(&s, KEIKO, &id, &lesson, point("miteiru")).await;
    let c = checks(&s, &id, KEIKO).await;
    assert_eq!(failing(&c), ["proposals_accepted", "own_words"]);
    let by_id = |id: &str| {
        c["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by_id("proposals_accepted")["blocks_send"], false);
    assert_eq!(by_id("proposals_kept")["blocks_send"], true);
    assert_eq!(
        by_id("items_loaded")["ok"],
        true,
        "an open proposal isn't missing"
    );
    let r = post(
        &s,
        "/api/course/submit",
        json!({"id": id, "own_words": true}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "in_review");
    // Approving is refused with the checks, until the teacher has ruled.
    let version = course_version(&s, &id);
    let a = post(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": version}),
        MARTIN,
    )
    .await;
    assert_eq!(a.status, 409, "{}", a.body);
    assert_eq!(failing(&a.body), ["proposals_accepted"]);
    // Accept it (Martin is a decider, not the author) and the course approves, with the point's level.
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    assert_eq!(decide(&s, MARTIN, &sid, "accept").await.status, 200);
    let c = course(&s, &id, MARTIN).await;
    assert_eq!(
        c["lessons"][0]["items"][1]["proposal"]["status"],
        "accepted"
    );
    assert_eq!(c["lessons"][0]["items"][1]["jlpt"], "N4");
}

#[tokio::test(flavor = "current_thread")]
async fn accepted_proposal_counts_as_present() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    assert_eq!(decide(&s, KEIKO, &sid, "accept").await.status, 200);
    let c = checks(&s, &id, AIKO).await;
    assert_eq!(failing(&c), ["own_words"]);
    let r = post(
        &s,
        "/api/course/submit",
        json!({"id": id, "own_words": true}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let version = course_version(&s, &id);
    let r = post(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": version}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let levels = r.body["approved"]["levels"].as_array().unwrap().clone();
    assert!(levels.contains(&json!("N4")), "{levels:?}");
    // The item is in the snapshot though the point isn't loaded yet.
    assert_eq!(
        r.body["approved"]["lessons"][0]["items"][1]["id"],
        "miteiru"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn an_admin_edit_at_acceptance_gives_the_title_and_level() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    let r = post(
        &s,
        "/api/decide",
        json!({"id": sid, "decision": "accept", "edits": {"title": "〜てみる", "jlpt": "N3"}}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let item = course(&s, &id, AIKO).await["lessons"][0]["items"][1].clone();
    assert_eq!(item["title"], "〜てみる");
    assert_eq!(item["jlpt"], "N3");
}

#[tokio::test(flavor = "current_thread")]
async fn declined_proposal_blocks_approval() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    assert_eq!(decide(&s, KEIKO, &sid, "decline").await.status, 200);
    let c = checks(&s, &id, AIKO).await;
    assert_eq!(failing(&c), ["proposals_kept", "own_words"]);
    // It stops sending too, though the own-words tick is given.
    let r = post(
        &s,
        "/api/course/submit",
        json!({"id": id, "own_words": true}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(failing(&r.body), ["proposals_kept"]);
    // And approving, once something put it in review anyway.
    s.execute(&format!(
        "UPDATE courses SET status = 'in_review', own_words_at = '{T0}' WHERE id = '{id}'"
    ));
    let version = course_version(&s, &id);
    let r = post(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": version}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(failing(&r.body), ["proposals_kept"]);
    // Withdrawn is the same.
    s.execute(&format!(
        "UPDATE suggestions SET status = 'withdrawn' WHERE id = {sid}"
    ));
    let c = checks(&s, &id, KEIKO).await;
    assert_eq!(failing(&c), ["proposals_kept"]);
}

#[tokio::test(flavor = "current_thread")]
async fn a_loaded_item_ignores_its_proposal() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let sid = r.body["lessons"][0]["items"][1]["proposal"]["id"].clone();
    assert_eq!(decide(&s, KEIKO, &sid, "decline").await.status, 200);
    // The point is in the data after all (a later load): the declined proposal no longer counts.
    s.execute(
        "INSERT INTO items (dataset, kind, item_id, entry_id, position, title, subtitle, jlpt, content_hash, json) \
         VALUES ('grammar', 'entry', 'miteiru', 'miteiru', 999999, 'てみる', '', 'N4', 'h', '{}')",
    );
    let c = course(&s, &id, AIKO).await;
    let item = &c["lessons"][0]["items"][1];
    assert_eq!(item["loaded"], true);
    assert_eq!(item["proposal"], Value::Null);
    assert_eq!(failing(&checks(&s, &id, AIKO).await), ["own_words"]);
}

#[tokio::test(flavor = "current_thread")]
async fn saving_the_outline_keeps_a_proposal_in_its_lesson() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 2)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let sid = r.body["lessons"][0]["items"][2]["proposal"]["id"].clone();
    let items = r.body["lessons"][0]["items"].as_array().unwrap().clone();
    // Reordered: the proposal first. Open, then accepted, then declined: it stays tied each time.
    let reordered = vec![items[2].clone(), items[1].clone(), items[0].clone()];
    for status in ["open", "accepted", "declined"] {
        s.execute(&format!(
            "UPDATE suggestions SET status = '{status}' WHERE id = {sid}"
        ));
        let save = json!({"id": id, "title": "Secret title", "lessons": [
            {"id": lesson, "title": "Eat", "goal": "Order a meal", "items": reordered}]});
        let r = post(&s, "/api/course/save", save, AIKO).await;
        assert_eq!(r.status, 200, "{status}: {}", r.body);
        let first = &r.body["lessons"][0]["items"][0];
        assert_eq!(first["item_id"], "miteiru", "{status}");
        assert_eq!(first["proposal"]["id"], sid, "{status}");
        assert_eq!(first["proposal"]["status"], status);
    }
    // Removing it (the ×) leaves the suggestion where it was.
    let without = vec![items[0].clone(), items[1].clone()];
    let save = json!({"id": id, "title": "Secret title", "lessons": [
        {"id": lesson, "title": "Eat", "goal": "Order a meal", "items": without}]});
    let r = post(&s, "/api/course/save", save, AIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["lessons"][0]["items"].as_array().unwrap().len(), 2);
    assert_eq!(
        count(
            &s,
            &format!("SELECT COUNT(*) FROM suggestions WHERE id = {sid} AND status = 'declined'")
        ),
        1
    );
    s.execute(&format!(
        "UPDATE suggestions SET status = 'open' WHERE id = {sid}"
    ));
    assert_eq!(inbox(&s, KEIKO).await.len(), 1);
    assert_eq!(
        inbox(&s, KEIKO).await[0]["course"],
        Value::Null,
        "no longer in a course"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn the_inbox_shows_the_course_to_deciders_and_nowhere_else() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let _sid = r.body["lessons"][0]["items"][1]["proposal"]["id"]
        .as_i64()
        .unwrap();
    // An ordinary suggestion beside it has no course.
    let hash: String = s
        .conn
        .borrow()
        .query_row(
            "SELECT content_hash FROM items WHERE dataset = 'verbs' AND kind = 'entry' ORDER BY item_id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let v = verbs(&s, 1)[0]["item_id"].as_str().unwrap().to_string();
    let r = post(
        &s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "entry", "id": v, "base_hash": hash,
               "action": "change", "edits": {"meaning": "to eat food"}}),
        BEN,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let rows = inbox(&s, KEIKO).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["course"]["title"], "Secret title");
    assert_eq!(rows[1]["course"], Value::Null);
    // The draft's author may open it.
    assert_eq!(inbox(&s, MARTIN).await[0]["course"]["visible"], true);

    // No other route shows the title: the item page, the additions list, the replies.
    let others = [
        get(&s, "/api/additions?dataset=grammar", BEN).await,
        get(&s, "/api/replies", BEN).await,
        get(&s, "/api/items?dataset=grammar", BEN).await,
        get(&s, "/api/review?dataset=grammar&id=miteiru", BEN).await,
    ];
    for r in others {
        assert!(!r.body.to_string().contains("Secret title"), "{}", r.body);
        assert!(r.body.get("course").is_none());
    }
    // Once the course is in review everyone may open it.
    s.execute(&format!(
        "UPDATE courses SET status = 'in_review' WHERE id = '{id}'"
    ));
    assert_eq!(inbox(&s, KEIKO).await[0]["course"]["visible"], true);
}

/// The item of a point in a lesson (by position in the course JSON).
fn item_of(c: &Value, lesson: usize, i: usize) -> Value {
    c["lessons"][lesson]["items"][i].clone()
}

#[tokio::test(flavor = "current_thread")]
async fn proposing_again_after_a_decline_or_withdrawal_moves_the_item() {
    for dead in ["declined", "withdrawn"] {
        let s = seeded().await;
        let (id, lesson) = draft(&s, AIKO, verbs(&s, 2)).await;
        let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
        let old = item_of(&first.body, 0, 2)["proposal"]["id"].clone();
        // Another point after it, so the item has a neighbour to keep its place against.
        let mut other = point("another");
        other["title"] = json!("ながら");
        let after = propose(&s, AIKO, &id, &lesson, other).await;
        assert_eq!(after.status, 201, "{}", after.body);
        s.execute(&format!(
            "UPDATE suggestions SET status = '{dead}' WHERE id = {old}"
        ));
        let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
        assert_eq!(r.status, 201, "{dead}: {}", r.body);
        let item = item_of(&r.body, 0, 2);
        assert_eq!(item["item_id"], "miteiru", "same position");
        assert_eq!(item["proposal"]["status"], "open", "{dead}");
        assert_ne!(item["proposal"]["id"], old);
        assert_eq!(r.body["lessons"][0]["items"].as_array().unwrap().len(), 4);
        assert_eq!(
            count(
                &s,
                "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
            ),
            3,
            "one audit row for the move"
        );
        let rows = inbox(&s, KEIKO).await;
        let mine = rows
            .iter()
            .find(|x| x["id"] == item["proposal"]["id"])
            .unwrap();
        assert_eq!(mine["course"]["id"], json!(id));
        assert_eq!(mine["course"]["lesson"], 1);
        // Once it is open again, a repeat changes nothing.
        let again = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
        assert_eq!(again.status, 200, "{}", again.body);
        assert_eq!(
            item_of(&again.body, 0, 2)["proposal"]["id"],
            item["proposal"]["id"]
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn moving_the_proposal_works_in_a_full_lesson() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let old = item_of(&first.body, 0, 1)["proposal"]["id"].clone();
    s.execute(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 78) \
         INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id) \
         SELECT '{id}', '{lesson}', i + 10, 'verbs', 'entry', 'filler' || i FROM n"
    ));
    s.execute(&format!(
        "UPDATE suggestions SET status = 'declined' WHERE id = {old}"
    ));
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(course_items(&s, &id), 80);
    assert_eq!(item_of(&r.body, 0, 1)["proposal"]["status"], "open");
}

#[tokio::test(flavor = "current_thread")]
async fn only_the_lesson_proposed_from_moves() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let c = course(&s, &id, AIKO).await;
    let mut lessons = c["lessons"].as_array().unwrap().clone();
    lessons.push(json!({"title": "Drink", "goal": "Order a drink", "note": "", "items": []}));
    let saved = post(
        &s,
        "/api/course/save",
        json!({"id": id, "title": "Secret title", "lessons": lessons}),
        AIKO,
    )
    .await;
    let second = saved.body["lessons"][1]["id"].as_str().unwrap().to_string();
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let old = item_of(&first.body, 0, 1)["proposal"]["id"].clone();
    assert_eq!(
        propose(&s, AIKO, &id, &second, point("miteiru"))
            .await
            .status,
        200
    );
    s.execute(&format!(
        "UPDATE suggestions SET status = 'declined' WHERE id = {old}"
    ));
    let r = propose(&s, AIKO, &id, &second, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(
        item_of(&r.body, 0, 1)["proposal"]["id"],
        old,
        "lesson 1 is left alone"
    );
    assert_eq!(item_of(&r.body, 0, 1)["proposal"]["status"], "declined");
    assert_eq!(item_of(&r.body, 1, 0)["proposal"]["status"], "open");
    assert_ne!(item_of(&r.body, 1, 0)["proposal"]["id"], old);
}

#[tokio::test(flavor = "current_thread")]
async fn a_failed_move_withdraws_the_new_suggestion() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    let old = item_of(&first.body, 0, 1)["proposal"]["id"].clone();
    s.execute(&format!(
        "UPDATE suggestions SET status = 'declined' WHERE id = {old}"
    ));
    s.execute(&format!(
        "CREATE TRIGGER race AFTER INSERT ON suggestions BEGIN \
         UPDATE courses SET status = 'in_review' WHERE id = '{id}'; END"
    ));
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM suggestions WHERE status = 'open'"),
        0
    );
}

#[tokio::test(flavor = "current_thread")]
async fn the_answer_names_the_linked_suggestion() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // New: the point just sent.
    let a = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(a.status, 201, "{}", a.body);
    let a_id = item_of(&a.body, 0, 1)["proposal"]["id"].clone();
    assert_eq!(a.body["proposed"], a_id);
    let mut other = point("another");
    other["title"] = json!("ながら");
    let b = propose(&s, AIKO, &id, &lesson, other).await;
    let b_id = item_of(&b.body, 0, 2)["proposal"]["id"].clone();
    assert_eq!(b.body["proposed"], b_id);
    // A repeat of the first, with the second after it: the first's.
    let again = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.body["proposed"], a_id, "not the last open one");
    // The same content under another id finds the same suggestion.
    let mut renamed = point("miteiru-two");
    renamed["title"] = json!("てみる");
    let twin = propose(&s, AIKO, &id, &lesson, renamed).await;
    assert_eq!(
        (twin.status, twin.body["proposed"].clone()),
        (200, a_id.clone()),
        "{}",
        twin.body
    );
    // Moved: after a decline, the new suggestion, in the first's place.
    s.execute(&format!(
        "UPDATE suggestions SET status = 'declined' WHERE id = {a_id}"
    ));
    let moved = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(moved.status, 201, "{}", moved.body);
    assert_eq!(
        moved.body["proposed"],
        item_of(&moved.body, 0, 1)["proposal"]["id"]
    );
    assert_ne!(moved.body["proposed"], a_id);
    assert_ne!(moved.body["proposed"], b_id);
    assert!(!moved.body.to_string().contains('@'));
}

#[tokio::test(flavor = "current_thread")]
async fn an_item_that_left_the_data_is_tied_to_the_new_suggestion() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    // The lesson holds a grammar point that isn't in the data (and has no proposal).
    s.execute(&format!(
        "INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id) \
         VALUES ('{id}', '{lesson}', 5, 'grammar', 'entry', 'miteiru')"
    ));
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(course_items(&s, &id), 2, "no second item");
    let item = item_of(&r.body, 0, 1);
    assert_eq!(item["item_id"], "miteiru");
    assert_eq!(item["proposal"]["status"], "open");
    assert_eq!(r.body["proposed"], item["proposal"]["id"]);
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        1
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_new_suggestion_that_links_nothing_is_withdrawn() {
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("other")).await;
    let held = item_of(&first.body, 0, 1)["proposal"]["id"].clone();
    // As the suggestion is written, the lesson gets the point tied to another open suggestion.
    s.execute(&format!(
        "CREATE TRIGGER late AFTER INSERT ON suggestions WHEN NEW.item_id = 'miteiru' BEGIN \
         INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id, proposal_id) \
         VALUES ('{id}', '{lesson}', 9, 'grammar', 'entry', 'miteiru', {held}); END"
    ));
    let mut fresh = point("miteiru");
    fresh["title"] = json!("ながら");
    let r = propose(&s, AIKO, &id, &lesson, fresh).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM suggestions WHERE status = 'open'"),
        1,
        "only the first stays open"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_never_sees_a_private_drafts_title() {
    let s = seeded().await;
    s.execute(&format!(
        "UPDATE users SET role = 'native' WHERE email = '{BEN}'"
    ));
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let rows = inbox(&s, BEN).await;
    let row = rows.iter().find(|x| x["item_title"] == "てみる").unwrap();
    assert_eq!(row["course"], Value::Null);
    assert!(!json!(rows).to_string().contains("Secret title"));
}

#[tokio::test(flavor = "current_thread")]
async fn tying_without_an_old_proposal_needs_a_proposal_less_item_that_is_not_loaded() {
    use review_api::course_store::{CourseError, CourseStore};
    use review_api::review_store::Target;
    let s = seeded().await;
    let (id, lesson) = draft(&s, AIKO, verbs(&s, 1)).await;
    let first = propose(&s, AIKO, &id, &lesson, point("miteiru")).await;
    assert_eq!(first.status, 201);
    let target = |item_id: &str| Target {
        dataset: "grammar".into(),
        kind: "entry".into(),
        item_id: item_id.into(),
    };
    // It has a proposal.
    let r = s
        .move_proposal(&id, &lesson, &target("miteiru"), (None, 99), AIKO, T1)
        .await;
    assert_eq!(r, Err(CourseError::Conflict));
    // It has none, but the point is in the data.
    let loaded: String = s
        .conn
        .borrow()
        .query_row(
            "SELECT item_id FROM items WHERE dataset = 'grammar' AND kind = 'entry' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    s.execute(&format!(
        "INSERT INTO course_items (course_id, lesson_id, position, dataset, kind, item_id) \
         VALUES ('{id}', '{lesson}', 7, 'grammar', 'entry', '{loaded}')"
    ));
    let r = s
        .move_proposal(&id, &lesson, &target(&loaded), (None, 99), AIKO, T1)
        .await;
    assert_eq!(r, Err(CourseError::Conflict));
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM audit_log WHERE action = 'course.propose'"
        ),
        1,
        "only the first proposal's row"
    );
}
