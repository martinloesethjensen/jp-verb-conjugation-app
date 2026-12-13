mod support;

use serde_json::{json, Value};
use support::review::*;
use support::sqlite::SqliteStore;

const NATIVE: &str = "nao@example.com";
const T1: &str = "2026-11-06T12:00:00Z";

async fn seeded_with_native() -> SqliteStore {
    let s = seeded().await;
    s.execute(&format!(
        "INSERT INTO users (email, display_name, role, active, created_at) \
         VALUES ('{NATIVE}', 'Nao', 'native', 1, '{T0}')"
    ));
    s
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

fn example(s: &SqliteStore) -> Value {
    let conn = s.conn.borrow();
    let (dataset, id): (String, String) = conn
        .query_row(
            "SELECT dataset, item_id FROM items WHERE kind = 'example' ORDER BY dataset, item_id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    json!({"dataset": dataset, "kind": "example", "item_id": id})
}

/// A complete draft by `who`: one lesson with a title, goal and the items.
async fn draft(s: &SqliteStore, who: &str, items: Vec<Value>) -> String {
    let r = post(
        s,
        "/api/course/create",
        json!({"start": "scratch", "title": "Food"}),
        who,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.body["id"].as_str().unwrap().to_string();
    let save = json!({"id": id, "title": "Food", "summary": "Eating", "lessons": [
        {"title": "Eat", "goal": "Order a meal", "note": "", "items": items}]});
    let r = post(s, "/api/course/save", save, who).await;
    assert_eq!(r.status, 200, "{}", r.body);
    id
}

async fn submit(s: &SqliteStore, id: &str, who: &str) -> Response {
    post(
        s,
        "/api/course/submit",
        json!({"id": id, "own_words": true}),
        who,
    )
    .await
}

async fn in_review(s: &SqliteStore, who: &str) -> String {
    let id = draft(s, who, verbs(s, 2)).await;
    assert_eq!(submit(s, &id, who).await.status, 200);
    id
}

/// The ids of the checks that fail in a checks answer (or a 409 that carries one).
fn failing(body: &Value) -> Vec<&str> {
    body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["ok"] == false)
        .map(|c| c["id"].as_str().unwrap())
        .collect()
}

async fn approve(s: &SqliteStore, id: &str, who: &str) -> Response {
    let version = course_version(s, id);
    post(
        s,
        "/api/course/approve",
        json!({"id": id, "version": version}),
        who,
    )
    .await
}

async fn course(s: &SqliteStore, id: &str, who: &str) -> Value {
    get(s, &format!("/api/course?{}", q(&[("id", id)])), who)
        .await
        .body
}

fn status_of(s: &SqliteStore, id: &str) -> String {
    s.conn
        .borrow()
        .query_row("SELECT status FROM courses WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
}

fn count(s: &SqliteStore, sql: &str) -> i64 {
    s.conn.borrow().query_row(sql, [], |r| r.get(0)).unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn submit_needs_the_own_words_tick_and_the_author() {
    let s = seeded().await;
    let id = draft(&s, AIKO, verbs(&s, 1)).await;
    let r = post(&s, "/api/course/submit", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(failing(&r.body), ["own_words"], "the missing tick fails");
    assert_eq!(status_of(&s, &id), "draft");
    assert_eq!(submit(&s, &id, BEN).await.status, 404, "a draft is hidden");
    assert_eq!(
        submit(&s, &id, MARTIN).await.status,
        403,
        "not even the owner"
    );
    let r = submit(&s, &id, AIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "in_review");
    assert!(r.body["own_words_at"].is_string());
    assert_eq!(submit(&s, &id, AIKO).await.status, 409, "already sent");
    assert_eq!(
        submit(&s, &id, BEN).await.status,
        403,
        "visible now, not Ben's"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn unsubmit_returns_the_course_to_its_author_only() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    let r = post(&s, "/api/course/unsubmit", json!({"id": id}), KEIKO).await;
    assert_eq!(r.status, 403);
    let r = post(&s, "/api/course/unsubmit", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "draft");
    let r = post(&s, "/api/course/unsubmit", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 409);
}

#[tokio::test(flavor = "current_thread")]
async fn author_cannot_approve_own_course() {
    let s = seeded().await;
    // A teacher, through the reviewer sign-in.
    let id = in_review(&s, KEIKO).await;
    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 403, "{}", r.body);
    // The owner too, through the admin sign-in.
    let id2 = in_review(&s, MARTIN).await;
    let r = approve(&s, &id2, MARTIN).await;
    assert_eq!(r.status, 403, "{}", r.body);
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id2, "version": course_version(&s, &id2), "comment": "no"}),
        MARTIN,
    )
    .await;
    assert_eq!(r.status, 403, "nor ask themselves for changes");
    assert_eq!(status_of(&s, &id), "in_review");
    assert_eq!(status_of(&s, &id2), "in_review");
    // Someone else can.
    assert_eq!(approve(&s, &id, MARTIN).await.status, 200);
    assert_eq!(approve(&s, &id2, KEIKO).await.status, 200);
}

#[tokio::test(flavor = "current_thread")]
async fn native_cannot_approve() {
    let s = seeded_with_native().await;
    let id = in_review(&s, AIKO).await;
    for who in [NATIVE, BEN] {
        let r = approve(&s, &id, who).await;
        assert_eq!(r.status, 403, "{who}: {}", r.body);
        let r = post(
            &s,
            "/api/course/changes",
            json!({"id": id, "version": course_version(&s, &id), "comment": "x"}),
            who,
        )
        .await;
        assert_eq!(r.status, 403, "{who}: {}", r.body);
    }
    assert_eq!(status_of(&s, &id), "in_review");
}

#[tokio::test(flavor = "current_thread")]
async fn approve_refused_while_checks_fail() {
    let s = seeded().await;
    // Its one lesson loses its items and goal after it was sent (submitting runs the same checks).
    let id = in_review(&s, AIKO).await;
    s.execute(&format!(
        "DELETE FROM course_items WHERE course_id = '{id}'"
    ));
    s.execute(&format!(
        "UPDATE course_lessons SET goal = '' WHERE course_id = '{id}'"
    ));

    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["ok"], false);
    assert_eq!(failing(&r.body), ["lesson_goals", "lesson_items"]);
    let lesson = course(&s, &id, KEIKO).await["lessons"][0]["id"].clone();
    assert_eq!(r.body["checks"][2]["lessons"], json!([lesson]));

    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(r.body["ok"], false);
    assert_eq!(status_of(&s, &id), "in_review");
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM courses WHERE approved_json IS NOT NULL"
        ),
        0
    );
}

#[tokio::test(flavor = "current_thread")]
async fn checks_cover_the_plan_list() {
    let s = seeded().await;
    // No lessons at all, and no tick (a draft: only Aiko and the owner see it).
    let r = post(
        &s,
        "/api/course/create",
        json!({"start": "scratch", "title": "Empty"}),
        AIKO,
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_string();
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    assert_eq!(failing(&r.body), ["has_lessons", "own_words"]);
    assert_eq!(r.body["info"], json!([]));
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        BEN,
    )
    .await;
    assert_eq!(r.status, 404);

    // A textbook lesson outside the book's range, a proposal that isn't accepted, an item that left.
    let books = get(&s, "/api/books", AIKO).await.body["books"].clone();
    let book = &books[0];
    let id = draft(&s, AIKO, verbs(&s, 1)).await;
    let c = course(&s, &id, AIKO).await;
    let mut lesson = c["lessons"][0].clone();
    lesson["textbook_lesson"] = json!(book["lessons"].as_i64().unwrap() + 1);
    s.execute(&format!(
        "UPDATE courses SET follows_book = '{}' WHERE id = '{id}'",
        book["id"].as_str().unwrap()
    ));
    let save = json!({"id": id, "title": "Food", "lessons": [lesson]});
    assert_eq!(post(&s, "/api/course/save", save, AIKO).await.status, 200);
    let item = verbs(&s, 1)[0]["item_id"].as_str().unwrap().to_string();
    s.execute(&format!(
        "INSERT INTO suggestions (id, action, dataset, kind, item_id, entry_id, item_title, base_hash, author, status, created_at) \
         VALUES (900, 'change', 'grammar', 'entry', 'ghost', 'ghost', 'Ghost', '', '{AIKO}', 'declined', '{T0}')"
    ));
    s.execute(&format!(
        "UPDATE course_items SET proposal_id = 900 WHERE course_id = '{id}' AND item_id = '{item}'"
    ));
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    // A loaded item ignores its proposal, whatever its status.
    assert_eq!(failing(&r.body), ["textbook_range", "own_words"]);
    // Once the item has left the data, the declined proposal shows.
    s.execute(&format!(
        "DELETE FROM items WHERE dataset = 'verbs' AND kind = 'entry' AND item_id = '{item}'"
    ));
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    assert_eq!(
        failing(&r.body),
        ["proposals_kept", "textbook_range", "own_words"]
    );
    // An accepted proposal that isn't loaded yet passes the item checks.
    s.execute("UPDATE suggestions SET status = 'accepted' WHERE id = 900");
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    assert_eq!(failing(&r.body), ["textbook_range", "own_words"]);
    // A lesson number needs a book: the same course following none fails too.
    s.execute(&format!(
        "UPDATE courses SET follows_book = NULL WHERE id = '{id}'"
    ));
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    assert_eq!(failing(&r.body), ["textbook_range", "own_words"]);
    let lesson = course(&s, &id, AIKO).await["lessons"][0]["id"].clone();
    let range = r.body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "textbook_range")
        .unwrap();
    assert_eq!(range["lessons"], json!([lesson]));
    // Without a proposal an item that left the data fails.
    s.execute(&format!(
        "UPDATE course_items SET proposal_id = NULL WHERE course_id = '{id}'"
    ));
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        AIKO,
    )
    .await;
    assert_eq!(r.body["checks"][5]["id"], "items_loaded");
    assert_eq!(r.body["checks"][5]["ok"], false);
}

#[tokio::test(flavor = "current_thread")]
async fn a_counter_course_shows_the_unreviewed_info_line() {
    let s = seeded().await;
    let counter: String = s
        .conn
        .borrow()
        .query_row(
            "SELECT item_id FROM items WHERE dataset = 'counters' AND kind = 'entry' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let id = draft(
        &s,
        AIKO,
        vec![json!({"dataset": "counters", "kind": "entry", "item_id": counter})],
    )
    .await;
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    let r = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        KEIKO,
    )
    .await;
    assert_eq!(r.body["ok"], true, "{}", r.body);
    assert_eq!(
        r.body["info"],
        json!(["Counter readings above 10 are unreviewed; the app labels them."])
    );
    assert_eq!(
        approve(&s, &id, KEIKO).await.status,
        200,
        "info never blocks"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn approved_json_matches_courses_data_shape() {
    let s = seeded().await;
    let mut items = verbs(&s, 2);
    items.push(example(&s));
    let ex_dataset = items[2]["dataset"].as_str().unwrap().to_string();
    let ex_id = items[2]["item_id"].as_str().unwrap().to_string();
    let id = draft(&s, AIKO, items).await;
    // A note on the lesson, and a textbook link on a copy-like course.
    let c = course(&s, &id, AIKO).await;
    let mut lesson = c["lessons"][0].clone();
    lesson["note"] = json!("Say it aloud");
    let lesson_id = lesson["id"].as_str().unwrap().to_string();
    let save = json!({"id": id, "title": "Food", "summary": "Eating", "lessons": [lesson,
        {"title": "Second", "goal": "Go on", "note": "", "items": [verbs(&s, 1)[0].clone()]}]});
    assert_eq!(post(&s, "/api/course/save", save, AIKO).await.status, 200);
    let c = course(&s, &id, AIKO).await;
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "approved");
    assert_eq!(r.body["approved_by_name"], "Keiko");

    let approved = r.body["approved"].clone();
    let mut levels: Vec<String> = c["lessons"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap().iter())
        .filter_map(|i| i["jlpt"].as_str().map(String::from))
        .collect();
    levels.sort_by(|a, b| b.cmp(a)); // N5 first
    levels.dedup();
    let lessons: Vec<Value> = c["lessons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let items: Vec<Value> = l["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| {
                    if i["kind"] == "example" {
                        json!({"kind": "example", "id": i["item_id"], "in": i["dataset"]})
                    } else {
                        json!({"kind": "verb", "id": i["item_id"]})
                    }
                })
                .collect();
            json!({"id": l["id"], "title": l["title"], "goal": l["goal"],
                   "note": if l["note"] == "" { Value::Null } else { l["note"].clone() },
                   "textbook_lesson": null, "items": items})
        })
        .collect();
    assert_eq!(lessons[0]["id"], json!(lesson_id));
    assert_eq!(
        lessons[0]["items"][2],
        json!({"kind": "example", "id": ex_id, "in": ex_dataset})
    );
    assert_eq!(lessons[0]["note"], "Say it aloud");
    assert_eq!(lessons[1]["note"], Value::Null);
    assert_eq!(
        approved,
        json!({"id": id, "title": "Food", "summary": "Eating", "levels": levels,
               "copied_from": null, "follows": null, "lessons": lessons})
    );
    // Exactly the keys of a courses.json course minus revision, since and author.
    let mut keys: Vec<&String> = approved.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "copied_from",
            "follows",
            "id",
            "lessons",
            "levels",
            "summary",
            "title"
        ]
    );
    assert!(!levels.is_empty());
    assert_eq!(approved["levels"].as_array().unwrap().len(), levels.len());
}

#[tokio::test(flavor = "current_thread")]
async fn levels_list_n5_first() {
    let s = seeded().await;
    let id = draft(&s, AIKO, verbs(&s, 3)).await;
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    s.execute("UPDATE items SET jlpt = NULL");
    s.execute(
        "UPDATE items SET jlpt = 'N1' WHERE rowid IN (SELECT rowid FROM items WHERE dataset = 'verbs' AND kind = 'entry' ORDER BY item_id LIMIT 1)",
    );
    s.execute(
        "UPDATE items SET jlpt = 'N5' WHERE rowid IN (SELECT rowid FROM items WHERE dataset = 'verbs' AND kind = 'entry' ORDER BY item_id LIMIT 1 OFFSET 1)",
    );
    s.execute(
        "UPDATE items SET jlpt = 'N3' WHERE rowid IN (SELECT rowid FROM items WHERE dataset = 'verbs' AND kind = 'entry' ORDER BY item_id LIMIT 1 OFFSET 2)",
    );
    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["approved"]["levels"], json!(["N5", "N3", "N1"]));
}

#[tokio::test(flavor = "current_thread")]
async fn editing_an_approved_course_keeps_the_approved_snapshot() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    let approved = approve(&s, &id, KEIKO).await.body["approved"].clone();
    assert!(approved.is_object());

    // Only the author may edit, and only an approved course.
    let r = post(&s, "/api/course/edit", json!({"id": id}), KEIKO).await;
    assert_eq!(r.status, 403);
    let r = post(&s, "/api/course/edit", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "draft");
    assert_eq!(
        r.body["approved"], approved,
        "the approved version still ships"
    );
    assert_eq!(
        post(&s, "/api/course/edit", json!({"id": id}), AIKO)
            .await
            .status,
        409
    );

    // Change the draft: the snapshot doesn't move.
    let save = json!({"id": id, "title": "Changed", "lessons": []});
    assert_eq!(post(&s, "/api/course/save", save, AIKO).await.status, 200);
    let c = course(&s, &id, AIKO).await;
    assert_eq!(c["title"], "Changed");
    assert_eq!(c["approved"], approved);
    // The summary list still reports it as approved, with the approved levels.
    let list = get(&s, "/api/courses", AIKO).await.body;
    assert_eq!(list["courses"][0]["approved"], true);

    // Re-approval replaces it.
    let save = json!({"id": id, "title": "Changed", "lessons": [
        {"title": "Eat", "goal": "Order", "items": verbs(&s, 1)}]});
    assert_eq!(post(&s, "/api/course/save", save, AIKO).await.status, 200);
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["approved"]["title"], "Changed");
}

#[tokio::test(flavor = "current_thread")]
async fn asking_for_changes_returns_a_draft_with_the_comment() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id, "version": course_version(&s, &id), "comment": "  "}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 400, "a comment is required");
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id, "version": course_version(&s, &id), "comment": "Add a goal to lesson 2"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body, json!({"id": id, "status": "draft"}));
    // The author sees the comment, as not theirs; the owner sees it too.
    let c = course(&s, &id, AIKO).await;
    assert_eq!(c["status"], "draft");
    assert_eq!(c["comments"][0]["body"], "Add a goal to lesson 2");
    assert_eq!(c["comments"][0]["author_name"], "Keiko");
    assert_eq!(c["comments"][0]["mine"], false);
    assert_eq!(c["comments"][0]["lesson_id"], Value::Null);
    assert_eq!(course(&s, &id, MARTIN).await["comments"][0]["mine"], false);
    // No longer in review.
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id, "version": course_version(&s, &id), "comment": "again"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 404, "a draft is hidden from a teacher");
}

#[tokio::test(flavor = "current_thread")]
async fn anyone_signed_in_may_comment_on_a_course_in_review_or_approved() {
    let s = seeded_with_native().await;
    let id = draft(&s, AIKO, verbs(&s, 1)).await;
    let body = json!({"id": id, "body": "Nice"});
    assert_eq!(
        post(&s, "/api/course/comment", body.clone(), BEN)
            .await
            .status,
        404
    );
    assert_eq!(
        post(&s, "/api/course/comment", body.clone(), AIKO)
            .await
            .status,
        409
    );
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    let lesson = course(&s, &id, AIKO).await["lessons"][0]["id"].clone();

    let r = post(&s, "/api/course/comment", body.clone(), BEN).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let r = post(
        &s,
        "/api/course/comment",
        json!({"id": id, "lesson": lesson, "body": "About lesson one"}),
        NATIVE,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["comments"].as_array().unwrap().len(), 2);
    assert_eq!(r.body["comments"][1]["lesson_id"], lesson);
    assert_eq!(r.body["comments"][1]["author_name"], "Nao");
    let r = post(
        &s,
        "/api/course/comment",
        json!({"id": id, "lesson": "nolesn", "body": "x"}),
        BEN,
    )
    .await;
    assert_eq!(r.status, 400);
    let r = post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": " "}),
        BEN,
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(approve(&s, &id, KEIKO).await.status, 200);
    let r = post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "Thanks"}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 201, "approved courses take comments too");
    // Taken back to a draft, it takes none.
    let r = post(&s, "/api/course/edit", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 200);
    let r = post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "late"}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 409);
}

#[tokio::test(flavor = "current_thread")]
async fn every_review_write_is_audited_and_marks_the_writer_as_read() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "Hi"}),
        BEN,
    )
    .await;
    let r = post_at(
        &s,
        "/api/course/changes",
        json!({"id": id, "version": course_version(&s, &id), "comment": "More"}),
        KEIKO,
        T1,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(submit(&s, &id, AIKO).await.status, 200);
    let r = post_at(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": course_version(&s, &id)}),
        MARTIN,
        T1,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);

    let actions: Vec<String> = {
        let conn = s.conn.borrow();
        let mut st = conn
            .prepare("SELECT action || ' ' || actor FROM audit_log WHERE action LIKE 'course.%' AND action NOT IN ('course.create', 'course.save', 'course.outline') ORDER BY id")
            .unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert_eq!(
        actions,
        [
            format!("course.status {AIKO}"),
            format!("course.comment {BEN}"),
            format!("course.changes {KEIKO}"),
            format!("course.status {AIKO}"),
            format!("course.approve {MARTIN}"),
        ]
    );
    let reads = |who: &str| -> Option<String> {
        s.conn
            .borrow()
            .query_row(
                "SELECT read_at FROM course_reads WHERE user = ?1 AND course_id = ?2",
                [who, &id],
                |r| r.get(0),
            )
            .ok()
    };
    assert_eq!(reads(BEN).as_deref(), Some(T0), "the commenter has read it");
    assert_eq!(reads(KEIKO).as_deref(), Some(T1));
    assert_eq!(reads(MARTIN).as_deref(), Some(T1));
    assert_eq!(reads(AIKO), None, "the author has read nothing yet");
}

#[tokio::test(flavor = "current_thread")]
async fn a_lost_race_writes_nothing() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    // The course moves on between the route's read and its write: the store refuses and leaves no trace.
    use review_api::course_store::CourseStore;
    s.execute(&format!(
        "UPDATE courses SET status = 'draft' WHERE id = '{id}'"
    ));
    let e = s.ask_changes(&id, "late", T0, KEIKO, T1).await.unwrap_err();
    assert_eq!(e, review_api::course_store::CourseError::Conflict);
    let e = s
        .approve_course(&id, &json!({}), T0, KEIKO, T1)
        .await
        .unwrap_err();
    assert_eq!(e, review_api::course_store::CourseError::Conflict);
    let e = s
        .add_course_comment(&id, None, "late", KEIKO, T1)
        .await
        .unwrap_err();
    assert_eq!(e, review_api::course_store::CourseError::Conflict);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_comments"), 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_reads"), 0);
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM audit_log WHERE action IN ('course.approve', 'course.changes', 'course.comment')"),
        0
    );
}

#[tokio::test(flavor = "current_thread")]
async fn review_responses_never_carry_an_email() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "Hi"}),
        BEN,
    )
    .await;
    let r = approve(&s, &id, KEIKO).await;
    let checks = get(
        &s,
        &format!("/api/course/checks?{}", q(&[("id", &id)])),
        BEN,
    )
    .await;
    for body in [r.body.to_string(), checks.body.to_string()] {
        assert!(!body.contains("@example.com"), "{body}");
    }
    assert!(
        !course(&s, &id, BEN)
            .await
            .to_string()
            .contains("@example.com"),
        "comments carry names"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_draft_taken_back_from_review_can_be_deleted_with_its_comments_and_reads() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "Hi"}),
        BEN,
    )
    .await;
    post(&s, "/api/course/unsubmit", json!({"id": id}), AIKO).await;
    let r = post(&s, "/api/course/delete", json!({"id": id}), AIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_comments"), 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_reads"), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn comments_carry_their_kind() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    post(
        &s,
        "/api/course/comment",
        json!({"id": id, "body": "Hi"}),
        BEN,
    )
    .await;
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id, "version": course_version(&s, &id), "comment": "Fix it"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let c = course(&s, &id, AIKO).await;
    assert_eq!(c["comments"][0]["kind"], "comment");
    assert_eq!(c["comments"][1]["kind"], "changes");
}

#[tokio::test(flavor = "current_thread")]
async fn a_decision_on_a_stale_version_writes_nothing() {
    use review_api::course_store::{CourseError, CourseStore};
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    let version = course(&s, &id, KEIKO).await["updated_at"]
        .as_str()
        .unwrap()
        .to_string();
    // Only the store's own guard: the routes compare the version the page sent first
    // (`a_decision_on_a_course_resubmitted_since_it_was_read_is_refused`), and this covers a write between
    // that comparison and the update.
    s.execute(&format!(
        "UPDATE courses SET updated_at = '2026-11-07T00:00:00Z' WHERE id = '{id}'"
    ));
    let e = s
        .approve_course(&id, &json!({}), &version, KEIKO, T1)
        .await
        .unwrap_err();
    assert_eq!(e, CourseError::Conflict);
    let e = s
        .ask_changes(&id, "old", &version, KEIKO, T1)
        .await
        .unwrap_err();
    assert_eq!(e, CourseError::Conflict);
    assert_eq!(status_of(&s, &id), "in_review");
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_comments"), 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_reads"), 0);
    // The current version goes through.
    s.approve_course(&id, &json!({}), "2026-11-07T00:00:00Z", KEIKO, T1)
        .await
        .unwrap();
    assert_eq!(status_of(&s, &id), "approved");
}

#[tokio::test(flavor = "current_thread")]
async fn a_decision_on_a_course_resubmitted_since_it_was_read_is_refused() {
    let s = seeded().await;
    let id = in_review(&s, AIKO).await;
    // Keiko opens the course; while she reads, Aiko takes it back, edits it and sends it again.
    let seen = course(&s, &id, KEIKO).await;
    let version = seen["updated_at"].clone();
    let at = |n: u32| format!("2026-11-06T12:00:0{n}Z");
    let r = post_at(&s, "/api/course/unsubmit", json!({"id": id}), AIKO, &at(1)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let save = json!({"id": id, "title": "Something else", "lessons": seen["lessons"]});
    let r = post_at(&s, "/api/course/save", save, AIKO, &at(2)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let again = json!({"id": id, "own_words": true});
    let r = post_at(&s, "/api/course/submit", again, AIKO, &at(3)).await;
    assert_eq!(r.status, 200, "{}", r.body);

    let audits = count(&s, "SELECT COUNT(*) FROM audit_log");
    for (path, body) in [
        ("/api/course/approve", json!({"id": id, "version": version})),
        (
            "/api/course/changes",
            json!({"id": id, "version": version, "comment": "Add a goal"}),
        ),
    ] {
        let r = post_at(&s, path, body, KEIKO, &at(4)).await;
        assert_eq!(r.status, 409, "{path}: {}", r.body);
        assert!(
            r.body["error"].as_str().unwrap().contains("changed since"),
            "{path}: {}",
            r.body
        );
        assert!(r.body.get("checks").is_none(), "stale, not failing checks");
    }
    assert_eq!(status_of(&s, &id), "in_review");
    assert_eq!(count(&s, "SELECT COUNT(*) FROM audit_log"), audits);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_comments"), 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM course_reads"), 0);

    // A decision that names no version is refused; one on what is there now goes through.
    let r = post(&s, "/api/course/approve", json!({"id": id}), KEIKO).await;
    assert_eq!(r.status, 400, "{}", r.body);
    let r = post(
        &s,
        "/api/course/changes",
        json!({"id": id, "comment": "x"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 400, "{}", r.body);
    let r = approve(&s, &id, KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["approved"]["title"], "Something else");
}

#[tokio::test(flavor = "current_thread")]
async fn submit_refused_while_checks_fail() {
    let s = seeded().await;
    // No items in its one lesson, and no goal.
    let r = post(
        &s,
        "/api/course/create",
        json!({"start": "scratch", "title": "Thin"}),
        AIKO,
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_string();
    let save =
        json!({"id": id, "title": "Thin", "lessons": [{"title": "One", "goal": "", "items": []}]});
    assert_eq!(post(&s, "/api/course/save", save, AIKO).await.status, 200);

    let audits = count(&s, "SELECT COUNT(*) FROM audit_log");
    let r = submit(&s, &id, AIKO).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(r.body["ok"], false);
    assert_eq!(
        failing(&r.body),
        ["lesson_goals", "lesson_items"],
        "the tick sent with it counts"
    );
    assert_eq!(status_of(&s, &id), "draft");
    assert_eq!(course(&s, &id, AIKO).await["own_words_at"], Value::Null);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM audit_log"), audits);
}
