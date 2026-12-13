mod support;

use review_api::data::DataFile;
use review_api::review_routes::{NATIVE_LIMIT, OWN_SUGGESTION};
use serde_json::{json, Value};
use support::review::*;
use support::sqlite::SqliteStore;

/// たべる's first example: `(id, hash, json)`.
async fn example(s: &SqliteStore) -> (String, String, Value) {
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
    let id = part["item_id"].as_str().unwrap().to_string();
    let json = doc(DataFile::Verbs)["verbs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["dict"] == "たべる")
        .unwrap()["examples"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id.as_str())
        .unwrap()
        .clone();
    (id, part["content_hash"].as_str().unwrap().into(), json)
}

async fn suggest_en(s: &SqliteStore, who: &str, en: &str) -> Value {
    let (id, hash, _) = example(s).await;
    let r = post(
        s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "example", "id": id, "base_hash": hash,
        "action": "change", "edits": {"en": en}}),
        who,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].clone()
}

async fn inbox(s: &SqliteStore, status: &str) -> Vec<Value> {
    let r = get(s, &format!("/api/inbox?status={status}"), MARTIN).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.body["suggestions"].as_array().unwrap().clone()
}

async fn decide(s: &SqliteStore, body: Value) -> support::review::Response {
    post(s, "/api/decide", body, MARTIN).await
}

#[tokio::test(flavor = "current_thread")]
async fn the_owner_sees_open_suggestions_with_the_current_text() {
    let s = seeded().await;
    suggest_en(&s, AIKO, "Better English.").await;
    let (_, _, current) = example(&s).await;
    let open = inbox(&s, "open").await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["current"], current);
    assert_eq!(open[0]["author_name"], "Aiko");
    let r = get(&s, "/api/inbox", MARTIN).await;
    assert_eq!(
        r.body["suggestions"].as_array().unwrap().len(),
        1,
        "open is the default"
    );
    let r = get(&s, "/api/inbox?status=nope", MARTIN).await;
    assert_eq!(r.status, 400);
}

#[tokio::test(flavor = "current_thread")]
async fn accept_decline_and_reply() {
    let s = seeded().await;
    let a = suggest_en(&s, AIKO, "One.").await;
    let b = suggest_en(&s, AIKO, "Two.").await;
    let r = decide(&s, json!({"id": b, "decision": "decline"})).await;
    assert_eq!(r.body["status"], "declined");
    let r = decide(
        &s,
        json!({"id": a, "decision": "accept", "reply": "Thanks!"}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "accepted");
    assert_eq!(r.body["comments"].as_array().unwrap().len(), 1);
    assert_eq!(r.body["comments"][0]["author_name"], "Martin");
    assert!(inbox(&s, "open").await.is_empty());
    assert_eq!(inbox(&s, "accepted").await.len(), 1);
    assert_eq!(inbox(&s, "declined").await.len(), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn a_stale_change_needs_edit_then_accept() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Mine.").await;
    let (ex, _, current) = example(&s).await;
    let mut d = doc(DataFile::Verbs);
    for verb in d["verbs"].as_array_mut().unwrap() {
        for e in verb["examples"].as_array_mut().unwrap() {
            if e["id"] == ex.as_str() {
                e["jp"] = json!(format!("{}よ", e["jp"].as_str().unwrap()));
            }
        }
    }
    load_bytes(&s, DataFile::Verbs, d.to_string().as_bytes()).await;
    let r = decide(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!(r.status, 409);
    assert_eq!(
        r.body["error"],
        "the data changed since this was suggested; use Edit then accept"
    );
    let r = decide(
        &s,
        json!({"id": id, "decision": "accept", "edits": {"en": "Martin's merge."}}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let mut expected = current.clone();
    expected["jp"] = json!(format!("{}よ", current["jp"].as_str().unwrap()));
    expected["en"] = json!("Martin's merge.");
    assert_eq!(r.body["admin_edit"], expected);
}

#[tokio::test(flavor = "current_thread")]
async fn two_suggestions_on_one_item_are_decided_separately() {
    let s = seeded().await;
    let a = suggest_en(&s, AIKO, "Aiko's.").await;
    suggest_en(&s, BEN, "Ben's.").await;
    decide(&s, json!({"id": a, "decision": "decline"})).await;
    let open = inbox(&s, "open").await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["author_name"], "Ben");
}

#[tokio::test(flavor = "current_thread")]
async fn deleting_a_verb_asks_for_confirmation() {
    let s = seeded().await;
    let r = get(
        &s,
        &format!(
            "/api/review?{}",
            q(&[("dataset", "verbs"), ("id", "たべる")])
        ),
        AIKO,
    )
    .await;
    let hash = r.body["parts"][0]["content_hash"].clone();
    let r = post(
        &s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "entry", "id": "たべる",
        "base_hash": hash, "action": "delete"}),
        AIKO,
    )
    .await;
    let id = r.body["id"].clone();
    let warning = "Saved favourites, quiz history and widgets that point at たべる (食べる) will be dropped when this is exported.";
    let r = decide(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!((r.status, r.body["error"].as_str()), (400, Some(warning)));
    let r = decide(&s, json!({"id": id, "decision": "accept", "confirm": true})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["warning"], warning);
    assert_eq!(r.body["status"], "accepted");
}

#[tokio::test(flavor = "current_thread")]
async fn edits_on_a_gone_target_are_refused() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Mine.").await;
    let mut d = doc(DataFile::Verbs);
    d["verbs"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v["dict"] != "たべる");
    load_bytes(&s, DataFile::Verbs, d.to_string().as_bytes()).await;
    let r = decide(
        &s,
        json!({"id": id, "decision": "accept", "edits": {"en": "x"}}),
    )
    .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (404, Some("that isn't in the loaded data"))
    );
    assert_eq!(inbox(&s, "open").await[0]["current"], Value::Null);
    let r = decide(&s, json!({"id": id, "decision": "decline"})).await;
    assert_eq!(r.status, 200);
}

#[tokio::test(flavor = "current_thread")]
async fn deciding_twice_is_refused() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Mine.").await;
    decide(&s, json!({"id": id, "decision": "decline"})).await;
    let r = decide(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (409, Some("this suggestion has already been decided"))
    );
    let r = decide(&s, json!({"id": 9999, "decision": "accept"})).await;
    assert_eq!(r.status, 404);
}

#[tokio::test(flavor = "current_thread")]
async fn reviewers_cannot_use_the_inbox() {
    let s = seeded().await;
    for aud in ["reviewer-aud", "admin-aud"] {
        let jwt = jwt_via(AIKO, aud);
        let r = call_via(&s, "GET", "/api/inbox", None, &jwt).await;
        assert_eq!(r.status, 403, "{aud}");
        let body = json!({"id": 1, "decision": "accept"});
        let r = call_via(&s, "POST", "/api/decide", Some(body), &jwt).await;
        assert_eq!(r.status, 403, "{aud}");
    }
}

fn decided_by(s: &SqliteStore, id: &Value) -> String {
    s.conn
        .borrow()
        .query_row(
            "SELECT decided_by FROM suggestions WHERE id = ?1",
            [id.as_i64().unwrap()],
            |r| r.get(0),
        )
        .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn a_teacher_sees_the_inbox_and_accepts_someone_elses_suggestion() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Keiko accepts this.").await;
    let r = get(&s, "/api/inbox?status=open", KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["suggestions"].as_array().unwrap().len(), 1);
    let r = post(
        &s,
        "/api/decide",
        json!({"id": id, "decision": "accept"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "accepted");
    assert_eq!(decided_by(&s, &id), KEIKO);
}

#[tokio::test(flavor = "current_thread")]
async fn nobody_decides_their_own_suggestion() {
    let s = seeded().await;
    let own = suggest_en(&s, KEIKO, "Mine.").await;
    for decision in ["accept", "decline"] {
        let r = post(
            &s,
            "/api/decide",
            json!({"id": own, "decision": decision}),
            KEIKO,
        )
        .await;
        assert_eq!(r.status, 403, "{decision}");
        assert_eq!(r.body["error"], OWN_SUGGESTION);
    }
    let martins = suggest_en(&s, MARTIN, "The owner's.").await;
    let r = decide(&s, json!({"id": martins, "decision": "accept"})).await;
    assert_eq!(r.status, 403);
    assert_eq!(r.body["error"], OWN_SUGGESTION);
    let r = post(
        &s,
        "/api/decide",
        json!({"id": martins, "decision": "accept"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let r = decide(&s, json!({"id": own, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test(flavor = "current_thread")]
async fn an_own_addition_is_guarded_too() {
    let s = seeded().await;
    let r = post(&s, "/api/add", json!({"dataset": "words", "kind": "entry",
        "fields": {"class": "noun", "dict": "ねこ", "kanji": "猫", "meaning": "cat", "jlpt": "N5"}}), KEIKO).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let r = post(
        &s,
        "/api/decide",
        json!({"id": r.body["id"], "decision": "accept"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 403, "{}", r.body);
    assert_eq!(r.body["error"], OWN_SUGGESTION);
}

#[tokio::test(flavor = "current_thread")]
async fn the_owner_decides_through_the_reviewer_sign_in() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Through the PIN sign-in.").await;
    let jwt = jwt_via(MARTIN, "reviewer-aud");
    let r = call_via(&s, "GET", "/api/inbox", None, &jwt).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let body = json!({"id": id, "decision": "decline"});
    let r = call_via(&s, "POST", "/api/decide", Some(body), &jwt).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test(flavor = "current_thread")]
async fn the_old_admin_inbox_routes_are_gone() {
    let s = seeded().await;
    assert_eq!(get(&s, "/api/admin/inbox", MARTIN).await.status, 404);
    let r = post(
        &s,
        "/api/admin/decide",
        json!({"id": 1, "decision": "accept"}),
        MARTIN,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[tokio::test(flavor = "current_thread")]
async fn a_removal_cannot_be_edited_then_accepted() {
    let s = seeded().await;
    let (id, hash, _) = example(&s).await;
    let r = post(
        &s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "example", "id": id,
        "base_hash": hash, "action": "delete"}),
        AIKO,
    )
    .await;
    let sid = r.body["id"].clone();
    let r = decide(
        &s,
        json!({"id": sid, "decision": "accept", "edits": {"en": "Kept, but changed."}}),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(
        r.body["error"],
        "a removal can't be edited; decline it and suggest a change instead"
    );
    assert_eq!(inbox(&s, "open").await.len(), 1, "still open");
}

#[tokio::test(flavor = "current_thread")]
async fn a_demoted_teacher_can_no_longer_decide() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "Decided after a demotion?").await;
    assert_eq!(get(&s, "/api/inbox", KEIKO).await.status, 200);
    let r = post(
        &s,
        "/api/admin/users/access",
        json!({"email": KEIKO, "role": "reviewer"}),
        MARTIN,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let r = post(
        &s,
        "/api/decide",
        json!({"id": id, "decision": "accept"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 403);
}

// --- Natives (step 3b): other people's changes to Japanese text only --------------------------------

/// Ben becomes a native through the owner's Reviewers page.
async fn make_native(s: &SqliteStore) {
    let r = post(
        s,
        "/api/admin/users/access",
        json!({"email": BEN, "role": "native"}),
        MARTIN,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["role"], "native");
}

async fn suggest_edits(s: &SqliteStore, who: &str, edits: Value) -> Value {
    let (id, hash, _) = example(s).await;
    let r = post(
        s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "example", "id": id, "base_hash": hash,
        "action": "change", "edits": edits}),
        who,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].clone()
}

async fn suggest_jp(s: &SqliteStore, who: &str) -> Value {
    let (_, _, json) = example(s).await;
    let jp = format!("{}ね", json["jp"].as_str().unwrap());
    suggest_edits(s, who, json!({ "jp": jp })).await
}

async fn ben_decides(s: &SqliteStore, body: Value) -> support::review::Response {
    post(s, "/api/decide", body, BEN).await
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_sees_the_inbox_with_japanese_only_flags() {
    let s = seeded().await;
    make_native(&s).await;
    let jp = suggest_jp(&s, AIKO).await;
    let en = suggest_en(&s, AIKO, "English.").await;
    let r = get(&s, "/api/inbox", BEN).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let flags: Vec<(Value, Value)> = r.body["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].clone(), s["japanese_only"].clone()))
        .collect();
    assert!(flags.contains(&(jp, json!(true))), "{flags:?}");
    assert!(flags.contains(&(en, json!(false))), "{flags:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_accepts_and_declines_a_japanese_only_change() {
    let s = seeded().await;
    make_native(&s).await;
    let a = suggest_jp(&s, AIKO).await;
    let r = ben_decides(&s, json!({"id": a, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(decided_by(&s, &a), BEN);
    let b = suggest_jp(&s, AIKO).await;
    let r = ben_decides(&s, json!({"id": b, "decision": "decline"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["status"], "declined");
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_cannot_decide_english_or_mixed_changes() {
    let s = seeded().await;
    make_native(&s).await;
    let (_, _, json) = example(&s).await;
    let en = suggest_en(&s, AIKO, "English.").await;
    let mixed = suggest_edits(
        &s,
        AIKO,
        json!({"jp": format!("{}ね", json["jp"].as_str().unwrap()), "en": "Both."}),
    )
    .await;
    for id in [&en, &mixed] {
        for decision in ["accept", "decline"] {
            let r = ben_decides(&s, json!({"id": id, "decision": decision})).await;
            assert_eq!(r.status, 403, "{id} {decision}");
            assert_eq!(r.body["error"], NATIVE_LIMIT);
        }
    }
    assert_eq!(inbox(&s, "open").await.len(), 2, "both still open");
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_cannot_decide_additions_removals_or_notes() {
    let s = seeded().await;
    make_native(&s).await;
    let (id, hash, _) = example(&s).await;
    let mut ids = Vec::new();
    for (action, comment) in [("delete", ""), ("note", "Hmm.")] {
        let r = post(
            &s,
            "/api/suggest",
            json!({"dataset": "verbs", "kind": "example", "id": id,
            "base_hash": hash, "action": action, "comment": comment}),
            AIKO,
        )
        .await;
        assert_eq!(r.status, 201, "{}", r.body);
        ids.push(r.body["id"].clone());
    }
    let r = post(&s, "/api/add", json!({"dataset": "words", "kind": "entry",
        "fields": {"class": "noun", "dict": "ねこ", "kanji": "猫", "meaning": "cat", "jlpt": "N5"}}), AIKO).await;
    assert_eq!(r.status, 201, "{}", r.body);
    ids.push(r.body["id"].clone());
    for id in ids {
        for decision in ["accept", "decline"] {
            let r = ben_decides(&s, json!({"id": id, "decision": decision, "confirm": true})).await;
            assert_eq!(r.status, 403, "{id} {decision}: {}", r.body);
            assert_eq!(r.body["error"], NATIVE_LIMIT);
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_natives_edit_then_accept_may_only_edit_japanese() {
    let s = seeded().await;
    make_native(&s).await;
    let id = suggest_jp(&s, AIKO).await;
    let r = ben_decides(
        &s,
        json!({"id": id, "decision": "accept", "edits": {"en": "Sneaked in."}}),
    )
    .await;
    assert_eq!(r.status, 403, "{}", r.body);
    assert_eq!(r.body["error"], NATIVE_LIMIT);
    let r = ben_decides(
        &s,
        json!({"id": id, "decision": "accept", "edits": {"jp": "パンを食べるよ。"}}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["admin_edit"]["jp"], "パンを食べるよ。");
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_does_not_decide_their_own_suggestion() {
    let s = seeded().await;
    make_native(&s).await;
    let own = suggest_jp(&s, BEN).await;
    let r = ben_decides(&s, json!({"id": own, "decision": "accept"})).await;
    assert_eq!(r.status, 403);
    assert_eq!(r.body["error"], OWN_SUGGESTION);
}

#[tokio::test(flavor = "current_thread")]
async fn a_stale_japanese_change_goes_to_a_teacher_once_the_english_moved() {
    let s = seeded().await;
    make_native(&s).await;
    let id = suggest_jp(&s, AIKO).await;
    let (ex, _, _) = example(&s).await;
    let mut d = doc(DataFile::Verbs);
    for verb in d["verbs"].as_array_mut().unwrap() {
        for e in verb["examples"].as_array_mut().unwrap() {
            if e["id"] == ex.as_str() {
                e["en"] = json!("Changed in the data since.");
            }
        }
    }
    load_bytes(&s, DataFile::Verbs, d.to_string().as_bytes()).await;
    let r = ben_decides(&s, json!({"id": id, "decision": "decline"})).await;
    assert_eq!(r.status, 403, "{}", r.body);
    assert_eq!(r.body["error"], NATIVE_LIMIT);
}

#[tokio::test(flavor = "current_thread")]
async fn a_demoted_native_can_no_longer_decide() {
    let s = seeded().await;
    make_native(&s).await;
    let id = suggest_jp(&s, AIKO).await;
    let r = post(
        &s,
        "/api/admin/users/access",
        json!({"email": BEN, "role": "reviewer"}),
        MARTIN,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(get(&s, "/api/inbox", BEN).await.status, 403);
    let r = ben_decides(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!(r.status, 403);
}

/// An entry's `(id, hash)` from the review route.
async fn entry_target(s: &SqliteStore, dataset: &str, id: &str) -> String {
    let r = get(
        s,
        &format!("/api/review?{}", q(&[("dataset", dataset), ("id", id)])),
        AIKO,
    )
    .await;
    let part = r.body["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kind"] == "entry")
        .unwrap()
        .clone();
    part["content_hash"].as_str().unwrap().into()
}

async fn suggest_entry(s: &SqliteStore, dataset: &str, id: &str, edits: Value) -> Value {
    let hash = entry_target(s, dataset, id).await;
    let r = post(
        s,
        "/api/suggest",
        json!({"dataset": dataset, "kind": "entry", "id": id, "base_hash": hash,
        "action": "change", "edits": edits}),
        AIKO,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].clone()
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_decides_a_counters_reading_but_not_its_meaning() {
    let s = seeded().await;
    make_native(&s).await;
    let reading = suggest_entry(&s, "counters", "tsu", json!({"reading": "っつ"})).await;
    let meaning = suggest_entry(&s, "counters", "tsu", json!({"meaning": "things"})).await;
    let r = ben_decides(&s, json!({"id": meaning, "decision": "accept"})).await;
    assert_eq!(r.status, 403, "{}", r.body);
    assert_eq!(r.body["error"], NATIVE_LIMIT);
    let r = ben_decides(&s, json!({"id": reading, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_accepts_removing_a_words_optional_kanji() {
    let s = seeded().await;
    make_native(&s).await;
    let id = suggest_entry(&s, "words", "i-adjective:おおきい", json!({"kanji": ""})).await;
    let r = ben_decides(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

// --- Second opinions (step 6): waiting, the opinion on a row, and declining the others ----------------

fn number(s: &SqliteStore, email: &str) -> i64 {
    s.conn
        .borrow()
        .query_row("SELECT rowid FROM users WHERE email = ?1", [email], |r| {
            r.get(0)
        })
        .unwrap()
}

/// `who` asks Ben about the example; returns the request's id.
async fn ask_ben(s: &SqliteStore, who: &str) -> i64 {
    let (id, _, _) = example(s).await;
    let r = post(
        s,
        "/api/opinion/ask",
        json!({"dataset": "verbs", "kind": "example", "id": id, "user": number(s, BEN),
        "question": "Which reads better?"}),
        who,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].as_i64().unwrap()
}

fn status_of(s: &SqliteStore, id: &Value) -> (String, Option<String>) {
    s.conn
        .borrow()
        .query_row(
            "SELECT status, decided_by FROM suggestions WHERE id = ?1",
            [id.as_i64().unwrap()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn a_waiting_item_leaves_open_for_waiting() {
    let s = seeded().await;
    suggest_en(&s, AIKO, "One.").await;
    suggest_en(&s, AIKO, "Two.").await;
    ask_ben(&s, KEIKO).await;
    assert!(inbox(&s, "open").await.is_empty());
    let waiting = inbox(&s, "waiting").await;
    assert_eq!(waiting.len(), 2);
    for row in &waiting {
        assert_eq!(row["opinion"]["asked_of_name"], "Ben");
    }
    let r = get(&s, "/api/inbox?status=waiting", MARTIN).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test(flavor = "current_thread")]
async fn an_answered_opinion_returns_the_item_to_open_with_the_answer() {
    let s = seeded().await;
    suggest_en(&s, AIKO, "One.").await;
    let request = ask_ben(&s, KEIKO).await;
    let r = post(
        &s,
        "/api/opinion/answer",
        json!({"id": request, "pick": null, "body": "Neither."}),
        BEN,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(inbox(&s, "waiting").await.is_empty());
    let open = inbox(&s, "open").await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0]["opinion"]["answer"], "Neither.");
    assert_eq!(open[0]["opinion"]["asked_of_name"], "Ben");
}

#[tokio::test(flavor = "current_thread")]
async fn a_cancelled_opinion_is_not_shown_and_a_row_without_one_has_null() {
    let s = seeded().await;
    suggest_en(&s, AIKO, "One.").await;
    assert!(inbox(&s, "open").await[0]["opinion"].is_null());
    let request = ask_ben(&s, KEIKO).await;
    let r = post(&s, "/api/opinion/cancel", json!({"id": request}), KEIKO).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let open = inbox(&s, "open").await;
    assert_eq!(open.len(), 1);
    assert!(open[0]["opinion"].is_null());
}

#[tokio::test(flavor = "current_thread")]
async fn deciding_while_an_opinion_is_pending_ends_the_wait() {
    let s = seeded().await;
    let a = suggest_en(&s, AIKO, "One.").await;
    ask_ben(&s, KEIKO).await;
    let r = decide(&s, json!({"id": a, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(inbox(&s, "waiting").await.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn accepting_one_of_two_declines_the_other_with_a_reason() {
    let s = seeded().await;
    let aiko = suggest_en(&s, AIKO, "Aiko's.").await;
    let ben = suggest_en(&s, BEN, "Ben's.").await;
    let r = decide(&s, json!({"id": aiko, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["declined"], json!([ben]));
    assert_eq!(
        status_of(&s, &ben),
        ("declined".into(), Some(MARTIN.into()))
    );
    let declined = inbox(&s, "declined").await;
    assert_eq!(declined.len(), 1);
    let comments = declined[0]["comments"].as_array().unwrap();
    assert_eq!(
        comments.last().unwrap()["body"],
        "Declined: Aiko's suggestion was accepted instead."
    );
    let audit: i64 = s
        .conn
        .borrow()
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE action = 'suggestion.decline' AND target = ?1",
            [format!("suggestion/{ben}")],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 1);
}

#[tokio::test(flavor = "current_thread")]
async fn a_plain_decline_or_accepting_alone_declines_nothing() {
    let s = seeded().await;
    let a = suggest_en(&s, AIKO, "One.").await;
    let b = suggest_en(&s, BEN, "Two.").await;
    let r = decide(&s, json!({"id": a, "decision": "decline"})).await;
    assert_eq!(r.body["declined"], json!(null));
    assert_eq!(status_of(&s, &b).0, "open");
    let r = decide(&s, json!({"id": b, "decision": "accept"})).await;
    assert_eq!(r.body["declined"], json!([]));
}

#[tokio::test(flavor = "current_thread")]
async fn accepting_never_declines_the_deciders_own_suggestion() {
    let s = seeded().await;
    let keiko = suggest_en(&s, KEIKO, "Keiko's.").await;
    let aiko = suggest_en(&s, AIKO, "Aiko's.").await;
    let r = post(
        &s,
        "/api/decide",
        json!({"id": aiko, "decision": "accept"}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["declined"], json!([]));
    assert_eq!(status_of(&s, &keiko).0, "open");
}

#[tokio::test(flavor = "current_thread")]
async fn a_natives_accept_declines_another_persons_japanese_only_change() {
    let s = seeded().await;
    make_native(&s).await;
    let (_, _, json) = example(&s).await;
    let jp = json["jp"].as_str().unwrap();
    let keiko = suggest_edits(&s, KEIKO, json!({ "jp": format!("{jp}ね") })).await;
    let aiko = suggest_edits(&s, AIKO, json!({ "jp": format!("{jp}よ") })).await;
    let r = ben_decides(&s, json!({"id": aiko, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["declined"], json!([keiko]));
    assert_eq!(status_of(&s, &keiko), ("declined".into(), Some(BEN.into())));
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_accepting_leaves_changes_they_cannot_decide_open() {
    let s = seeded().await;
    make_native(&s).await;
    let jp = suggest_jp(&s, AIKO).await;
    let en = suggest_edits(&s, AIKO, json!({"en": "English."})).await;
    let r = ben_decides(&s, json!({"id": jp, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["declined"], json!([]));
    assert_eq!(status_of(&s, &en).0, "open");
}

#[tokio::test(flavor = "current_thread")]
async fn notes_and_additions_are_not_declined() {
    let s = seeded().await;
    let (id, hash, _) = example(&s).await;
    let r = post(
        &s,
        "/api/suggest",
        json!({"dataset": "verbs", "kind": "example", "id": id,
        "base_hash": hash, "action": "note", "comment": "Hmm."}),
        BEN,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let note = r.body["id"].clone();
    let a = suggest_en(&s, AIKO, "One.").await;
    let r = decide(&s, json!({"id": a, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["declined"], json!([]));
    assert_eq!(status_of(&s, &note).0, "open");
}

fn before_json(s: &SqliteStore, id: &Value) -> Option<Value> {
    s.conn
        .borrow()
        .query_row(
            "SELECT before_json FROM suggestions WHERE id = ?1",
            [id.as_i64().unwrap()],
            |r| r.get::<_, Option<String>>(0),
        )
        .unwrap()
        .map(|json| serde_json::from_str(&json).unwrap())
}

#[tokio::test(flavor = "current_thread")]
async fn deciding_records_the_text_before() {
    let s = seeded().await;
    let (_, _, current) = example(&s).await;
    let declined = suggest_en(&s, AIKO, "One.").await;
    let accepted = suggest_en(&s, AIKO, "Two.").await;
    let r = decide(&s, json!({"id": declined, "decision": "decline"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let r = decide(&s, json!({"id": accepted, "decision": "accept"})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(before_json(&s, &accepted), Some(current.clone()));
    // A decline keeps it too: the text the suggestion was declined against.
    assert_eq!(before_json(&s, &declined), Some(current));
}

#[tokio::test(flavor = "current_thread")]
async fn an_accept_that_cannot_read_the_target_changes_nothing() {
    let s = seeded().await;
    let id = suggest_en(&s, AIKO, "One.").await;
    // Reading the entry's JSON now fails, as a transient D1 error would.
    s.conn
        .borrow()
        .execute(
            "ALTER TABLE items RENAME COLUMN json TO json_unreadable",
            [],
        )
        .unwrap();
    let r = decide(&s, json!({"id": id, "decision": "accept"})).await;
    assert_eq!(
        (r.status, r.body),
        (500, json!({"error": "the database is unavailable"}))
    );
    let status: String = s
        .conn
        .borrow()
        .query_row(
            "SELECT status FROM suggestions WHERE id = ?1",
            [id.as_i64().unwrap()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "open");
}

// --- Courses waiting (step 7, PR 7C) -----------------------------------------------------------------

async fn waiting(s: &SqliteStore, who: &str) -> Vec<Value> {
    let r = get(s, "/api/inbox", who).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.body["courses_waiting"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "current_thread")]
async fn courses_waiting_listed_for_teachers_and_owner() {
    let s = seeded().await;
    let id = course_in_review(&s, AIKO).await;
    let draft = post(
        &s,
        "/api/course/create",
        json!({"start": "scratch", "title": "Draft"}),
        AIKO,
    )
    .await;
    assert_eq!(draft.status, 201);
    for who in [KEIKO, MARTIN] {
        let list = waiting(&s, who).await;
        assert_eq!(list.len(), 1, "{who}: {list:?}");
        assert_eq!(list[0]["id"], json!(id));
        assert_eq!(list[0]["title"], "Food");
        assert_eq!(list[0]["author_name"], "Aiko");
        assert_eq!(list[0]["status"], "in_review");
        assert!(!list[0].to_string().contains("@example.com"));
    }
    // Once approved it leaves the list.
    let r = post(
        &s,
        "/api/course/approve",
        json!({"id": id, "version": course_version(&s, &id)}),
        KEIKO,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(waiting(&s, KEIKO).await.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn not_for_natives_or_reviewers() {
    let s = seeded().await;
    s.execute(&format!(
        "INSERT INTO users (email, display_name, role, active, created_at) \
         VALUES ('nao@example.com', 'Nao', 'native', 1, '{T0}')"
    ));
    course_in_review(&s, AIKO).await;
    assert!(waiting(&s, "nao@example.com").await.is_empty());
    // Reviewers have no inbox at all.
    assert_eq!(get(&s, "/api/inbox", BEN).await.status, 403);
}

#[tokio::test(flavor = "current_thread")]
async fn own_course_not_in_my_waiting_list() {
    let s = seeded().await;
    let mine = course_in_review(&s, KEIKO).await;
    let theirs = course_in_review(&s, AIKO).await;
    let list = waiting(&s, KEIKO).await;
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["id"], json!(theirs));
    let list = waiting(&s, MARTIN).await;
    assert_eq!(list.len(), 2, "the owner did not write either: {list:?}");
    assert!(list.iter().any(|c| c["id"] == json!(mine)));
}
