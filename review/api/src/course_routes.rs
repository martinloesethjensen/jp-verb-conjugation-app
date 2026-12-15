//! The course routes. `app::handle` has already checked who is asking and the `Origin`; these check
//! who may see or change a course (drafts belong to their author and the owner), the body and the limits.
//! The store enforces what a course may hold (only drafts change, only loaded items go in).

use crate::add_routes::{add_one, AddBody};
use crate::app::{error, parse, ApiResponse};
use crate::auth::Principal;
use crate::course_checks::{self, Book, Checks};
use crate::course_store::{
    course_kind, item_key, kind_targets, Course, CourseError, CourseMeta, CourseStore, LessonInput,
    NewCourse, COURSE_KINDS,
};
use crate::review_routes::{ok, text_field, tri, unavailable};
use crate::review_store::{ReviewStore, Target};
use crate::romaji;
use crate::store::{Role, Store};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_LESSONS: usize = 60;
pub const MAX_ITEMS: usize = 80;
pub const SEARCH_LIMIT: u32 = 40;
const MAX_QUERY: usize = 100;

const NO_COURSE: &str = "no such course";
const NOT_DRAFT: &str = "only a draft can be changed";
const NOT_GRAMMAR: &str = "grammar isn't loaded yet, so there are no textbooks to follow";

fn course_error(e: CourseError) -> ApiResponse {
    match e {
        CourseError::NotFound => error(404, NO_COURSE),
        CourseError::NotDraft => error(409, NOT_DRAFT),
        CourseError::Conflict => error(409, "this course changed while you were saving; try again"),
        CourseError::Invalid(message) => error(400, &message),
        CourseError::NotLoaded(name) => error(400, &format!("{name} is not in the loaded data")),
        CourseError::Backend(_) => error(500, "the database is unavailable"),
    }
}

/// Drafts are for their author and the owner; every other status is for everyone.
pub(crate) fn can_see(status: &str, author: &str, by: &Principal) -> bool {
    status != "draft" || author == by.email || by.role == Role::Admin
}

async fn visible_course<S: CourseStore>(
    store: &S,
    id: &str,
    by: &Principal,
) -> Result<Course, ApiResponse> {
    match store.course(id, &by.email).await {
        Ok(Some(course)) if can_see(&course.status, &course.author, by) => Ok(course),
        Ok(_) => Err(error(404, NO_COURSE)),
        Err(e) => Err(course_error(e)),
    }
}

fn course_json(status: u16, course: &Course) -> ApiResponse {
    ok(status, json!(course))
}

/// The course with `"proposed"`: the suggestion the proposal page's Withdraw acts on.
fn proposed_json(status: u16, course: &Course, suggestion: i64) -> ApiResponse {
    let mut body = json!(course);
    body["proposed"] = json!(suggestion);
    ok(status, body)
}

/// A suggestion `propose` just wrote that no item took: withdrawn, and the proposal refused.
async fn unlinked<S: Store + ReviewStore>(
    store: &S,
    id: i64,
    by: &Principal,
    now: &str,
) -> ApiResponse {
    if store.withdraw(id, &by.email, now).await.is_err() {
        return error(
            500,
            "your suggestion was sent but not added to the lesson, and it could not be withdrawn; withdraw it from your suggestions and try again",
        );
    }
    error(
        409,
        "the lesson changed while you were sending; check it and try again",
    )
}

/// The text of `name` in the query, or 400.
fn required(value: Option<String>, what: &str) -> Result<String, ApiResponse> {
    value
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| error(400, &format!("{what} is missing")))
}

fn title_field(raw: &str) -> Result<String, ApiResponse> {
    let title = text_field(raw, "title")?;
    if title.is_empty() {
        return Err(error(400, "a course needs a title"));
    }
    Ok(title)
}

// --- GET /api/courses, GET /api/course ----------------------------------------------------------

pub async fn list<S: CourseStore>(by: &Principal, store: &S) -> ApiResponse {
    match store.courses(&by.email).await {
        Ok(all) => {
            let courses: Vec<_> = all
                .into_iter()
                .filter(|c| can_see(&c.status, &c.author, by))
                .collect();
            ok(200, json!({ "courses": courses }))
        }
        Err(e) => course_error(e),
    }
}

pub async fn get_one<S: CourseStore>(id: Option<String>, by: &Principal, store: &S) -> ApiResponse {
    let id = tri!(required(id, "id"));
    let course = tri!(visible_course(store, &id, by).await);
    course_json(200, &course)
}

// --- GET /api/books ------------------------------------------------------------------------------

/// The loaded grammar's textbooks: `{id, title, edition, first_lesson, lessons}`, `first_lesson` defaulting to 1.
async fn books<S: Store>(store: &S) -> Result<Vec<Value>, ApiResponse> {
    let stored = store.snapshot_json("grammar").await.map_err(unavailable)?;
    let doc: Value = stored
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| error(409, NOT_GRAMMAR))?;
    let books = doc["books"].as_array().cloned().unwrap_or_default();
    Ok(books
        .into_iter()
        .map(|mut book| {
            if book["first_lesson"].is_null() {
                book["first_lesson"] = json!(1);
            }
            book
        })
        .collect())
}

pub async fn list_books<S: Store>(store: &S) -> ApiResponse {
    let books = tri!(books(store).await);
    ok(200, json!({ "books": books }))
}

// --- POST /api/course/create ---------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBody {
    start: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    book: Option<String>,
    #[serde(default)]
    from: Option<String>,
}

pub async fn create<S: Store + ReviewStore + CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: CreateBody = tri!(parse(body));
    let course = match body.start.as_str() {
        "scratch" => {
            let title = tri!(title_field(&body.title));
            let new = NewCourse {
                title,
                ..NewCourse::default()
            };
            tri!(store
                .create_course(&new, &by.email, now)
                .await
                .map_err(course_error))
        }
        "textbook" => tri!(start_textbook(&body, by, store, now).await),
        "copy" => {
            let (id, dropped) = tri!(start_copy(&body, by, store, now).await);
            let course = tri!(visible_course(store, &id, by).await);
            let mut body = json!(course);
            body["dropped"] = json!(dropped);
            return ok(201, body);
        }
        _ => return error(400, "start must be scratch, textbook or copy"),
    };
    let course = tri!(visible_course(store, &course, by).await);
    course_json(201, &course)
}

/// A course following a textbook: one empty lesson per book lesson, "Lesson n", numbered.
async fn start_textbook<S: Store + CourseStore>(
    body: &CreateBody,
    by: &Principal,
    store: &S,
    now: &str,
) -> Result<String, ApiResponse> {
    let wanted = required(body.book.clone(), "the book")?;
    let book = books(store)
        .await?
        .into_iter()
        .find(|b| b["id"] == wanted.as_str())
        .ok_or_else(|| error(400, "that textbook isn't in the loaded grammar"))?;
    let first = book["first_lesson"].as_i64().unwrap_or(1);
    let last = book["lessons"].as_i64().unwrap_or(0);
    if last - first + 1 > MAX_LESSONS as i64 {
        return Err(error(400, "that textbook has too many lessons"));
    }
    let title = if body.title.trim().is_empty() {
        book["title"]
            .as_str()
            .unwrap_or("Textbook course")
            .to_string()
    } else {
        title_field(&body.title)?
    };
    let new = NewCourse {
        title,
        follows_book: Some(wanted),
        ..NewCourse::default()
    };
    let id = store
        .create_course(&new, &by.email, now)
        .await
        .map_err(course_error)?;
    let lessons: Vec<LessonInput> = (first..=last)
        .map(|n| LessonInput {
            title: format!("Lesson {n}"),
            textbook_lesson: Some(n),
            ..LessonInput::default()
        })
        .collect();
    if !lessons.is_empty() {
        if let Err(e) = store.save_lessons(&id, &lessons, &by.email, now).await {
            // Don't leave a half-made draft behind.
            let _ = store.delete_draft(&id, &by.email, now).await;
            return Err(course_error(e));
        }
    }
    Ok(id)
}

/// A copy of an approved course's approved version, with new ids, credited as text.
async fn start_copy<S: Store + ReviewStore + CourseStore>(
    body: &CreateBody,
    by: &Principal,
    store: &S,
    now: &str,
) -> Result<(String, usize), ApiResponse> {
    let from = required(body.from.clone(), "the course to copy")?;
    // A course with an approved version can be copied by anyone, whatever state its current edits are in;
    // only that approved version is read.
    let source = match store.course(&from, &by.email).await {
        Ok(Some(c)) if c.approved.is_some() || can_see(&c.status, &c.author, by) => c,
        Ok(_) => return Err(error(404, NO_COURSE)),
        Err(e) => return Err(course_error(e)),
    };
    let Some(approved) = source.approved.as_ref() else {
        return Err(error(400, "only an approved course can be copied"));
    };
    let source_title = approved["title"]
        .as_str()
        .unwrap_or(&source.title)
        .to_string();
    let credit = store.user(&source.author).await.map_err(unavailable)?;
    let mut author =
        json!({ "role": credit.as_ref().map_or("native", |u| u.public_role.as_str()) });
    if let Some(name) = credit.as_ref().and_then(|u| u.public_name.as_deref()) {
        author["name"] = json!(name);
    }
    let title = if body.title.trim().is_empty() {
        source_title.clone()
    } else {
        title_field(&body.title)?
    };
    let new = NewCourse {
        title,
        summary: approved["summary"].as_str().unwrap_or("").to_string(),
        follows_book: approved["follows"]["book"].as_str().map(String::from),
        copied_from: Some(json!({ "title": source_title, "author": author })),
    };
    let id = store
        .create_course(&new, &by.email, now)
        .await
        .map_err(course_error)?;
    // One lookup for every item; those no longer loaded are dropped from the copy.
    let wanted: Vec<Vec<Target>> = approved["lessons"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|l| l["items"].as_array().into_iter().flatten())
        .map(snapshot_targets)
        .collect();
    let all: Vec<Target> = wanted.iter().flatten().cloned().collect();
    let loaded = store.loaded_targets(&all).await.map_err(course_error)?;
    let loaded: BTreeSet<String> = loaded.iter().map(item_key).collect();
    let mut dropped = 0;
    let mut lessons = Vec::new();
    for lesson in approved["lessons"].as_array().into_iter().flatten() {
        let mut items = Vec::new();
        for item in lesson["items"].as_array().into_iter().flatten() {
            match snapshot_targets(item).into_iter().next() {
                Some(target) if loaded.contains(&item_key(&target)) => items.push(target),
                _ => dropped += 1,
            }
        }
        lessons.push(LessonInput {
            id: None,
            title: text_of(lesson, "title"),
            goal: text_of(lesson, "goal"),
            note: text_of(lesson, "note"),
            textbook_lesson: lesson["textbook_lesson"].as_i64(),
            items,
        });
    }
    if !lessons.is_empty() {
        if let Err(e) = store.save_lessons(&id, &lessons, &by.email, now).await {
            // Don't leave a half-made draft behind.
            let _ = store.delete_draft(&id, &by.email, now).await;
            return Err(course_error(e));
        }
    }
    Ok((id, dropped))
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

/// The `items` rows a snapshot item `{kind, id, in?}` stands for.
fn snapshot_targets(item: &Value) -> Vec<Target> {
    let (Some(kind), Some(id)) = (item["kind"].as_str(), item["id"].as_str()) else {
        return Vec::new();
    };
    kind_targets(kind)
        .iter()
        .filter(|(dataset, _)| kind != "example" || item["in"].as_str() == Some(dataset))
        .map(|(dataset, item_kind)| Target {
            dataset: dataset.to_string(),
            kind: item_kind.to_string(),
            item_id: id.to_string(),
        })
        .collect()
}

// --- POST /api/course/save -----------------------------------------------------------------------

/// An item as the page sends it. Extra fields are ignored so a course read can be saved back as it is.
#[derive(Deserialize)]
struct ItemBody {
    dataset: String,
    kind: String,
    item_id: String,
}

#[derive(Deserialize)]
struct LessonBody {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    goal: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    textbook_lesson: Option<i64>,
    #[serde(default)]
    items: Vec<ItemBody>,
}

#[derive(Deserialize)]
struct SaveBody {
    id: String,
    title: String,
    #[serde(default)]
    summary: String,
    lessons: Vec<LessonBody>,
}

fn lesson_input(lesson: LessonBody) -> Result<LessonInput, ApiResponse> {
    if lesson.items.len() > MAX_ITEMS {
        return Err(error(400, "a lesson holds at most 80 items"));
    }
    if lesson.textbook_lesson.is_some_and(|n| n < 1) {
        return Err(error(400, "a textbook lesson number starts at 1"));
    }
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    for item in lesson.items {
        if course_kind(&item.dataset, &item.kind).is_none() {
            return Err(error(400, "that kind of item can't be in a course"));
        }
        let target = Target {
            dataset: item.dataset,
            kind: item.kind,
            item_id: item.item_id,
        };
        let key = (
            target.dataset.clone(),
            target.kind.clone(),
            target.item_id.clone(),
        );
        if !seen.insert(key) {
            return Err(error(400, "an item can be in a lesson only once"));
        }
        items.push(target);
    }
    Ok(LessonInput {
        id: lesson.id.filter(|id| !id.is_empty()),
        title: text_field(&lesson.title, "lesson title")?,
        goal: text_field(&lesson.goal, "goal")?,
        note: text_field(&lesson.note, "note")?,
        textbook_lesson: lesson.textbook_lesson,
        items,
    })
}

pub async fn save<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: SaveBody = tri!(parse(body));
    let course = tri!(visible_course(store, &body.id, by).await);
    if course.author != by.email {
        return error(403, "only the author can change a course");
    }
    if course.status != "draft" {
        return error(409, NOT_DRAFT);
    }
    if body.lessons.len() > MAX_LESSONS {
        return error(400, "a course holds at most 60 lessons");
    }
    let meta = CourseMeta {
        title: tri!(title_field(&body.title)),
        summary: tri!(text_field(&body.summary, "summary")),
        follows_book: course.follows_book.clone(),
    };
    let mut lessons = Vec::new();
    for lesson in body.lessons {
        lessons.push(tri!(lesson_input(lesson)));
    }
    tri!(store
        .save_outline(&body.id, &meta, &lessons, &by.email, now)
        .await
        .map_err(course_error));
    let saved = tri!(visible_course(store, &body.id, by).await);
    course_json(200, &saved)
}

// --- POST /api/course/delete ---------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteBody {
    id: String,
}

pub async fn delete<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: DeleteBody = tri!(parse(body));
    let course = tri!(visible_course(store, &body.id, by).await);
    if course.author != by.email && by.role != Role::Admin {
        return error(403, "only the author or the owner can delete a course");
    }
    if course.exported_at.is_some() {
        return error(
            409,
            "this course was already published and can't be deleted",
        );
    }
    match store.delete_draft(&body.id, &by.email, now).await {
        Ok(()) => ok(200, json!({ "deleted": body.id })),
        Err(CourseError::NotDraft) => error(
            409,
            "only a draft that was never published can be deleted; take it back to a draft first",
        ),
        Err(e) => course_error(e),
    }
}

// --- GET /api/course/search ----------------------------------------------------------------------

pub async fn search<S: CourseStore>(
    query: Option<String>,
    kind: Option<String>,
    store: &S,
) -> ApiResponse {
    let Some(query) = query else {
        return error(400, "q is missing");
    };
    let query = query.trim().to_string();
    if query.is_empty() {
        return ok(200, json!({ "items": [] }));
    }
    if query.chars().count() > MAX_QUERY {
        return error(400, "that search is too long");
    }
    let kinds: Vec<String> = match kind.filter(|k| !k.is_empty()) {
        Some(k) if COURSE_KINDS.contains(&k.as_str()) => vec![k],
        Some(_) => return error(400, "unknown kind"),
        None => Vec::new(),
    };
    let mut queries = vec![query.clone()];
    queries.extend(romaji::to_hiragana(&query).filter(|k| *k != query));
    match store.search_items(&queries, &kinds, SEARCH_LIMIT).await {
        Ok(items) => ok(200, json!({ "items": items })),
        Err(e) => course_error(e),
    }
}

// --- Review: submit, checks, approve, ask for changes, comment ------------------------------------

const NOT_AUTHOR: &str = "only the author can do that";
const NOT_IN_REVIEW: &str = "this course isn't waiting for review";
const STALE: &str = "this course changed since you opened it; reload to see the latest";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdBody {
    id: String,
}

/// The textbook a course follows, looked up in the loaded grammar.
async fn book_of<S: Store>(course: &Course, store: &S) -> Book {
    let Some(wanted) = course.follows_book.as_deref() else {
        return Book::NotFollowing;
    };
    let Ok(books) = books(store).await else {
        return Book::Unknown;
    };
    match books.iter().find(|b| b["id"] == wanted) {
        Some(b) => Book::Range(
            b["first_lesson"].as_i64().unwrap_or(1),
            b["lessons"].as_i64().unwrap_or(0),
        ),
        None => Book::Unknown,
    }
}

/// `GET /api/course/checks?id=`: anyone who can see the course may ask.
pub async fn checks<S: Store + CourseStore>(
    id: Option<String>,
    by: &Principal,
    store: &S,
) -> ApiResponse {
    let id = tri!(required(id, "id"));
    let course = tri!(visible_course(store, &id, by).await);
    let book = book_of(&course, store).await;
    ok(200, json!(course_checks::run(&course, book)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitBody {
    id: String,
    #[serde(default)]
    own_words: bool,
}

/// `POST /api/course/submit {id, own_words}`: the author sends a draft for review. It has to pass the checks that
/// block sending (all but those waiting for a teacher's ruling); the own-words one is judged by the tick sent
/// with it, not an earlier one.
pub async fn submit<S: Store + CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: SubmitBody = tri!(parse(body));
    let mut course = tri!(visible_course(store, &body.id, by).await);
    if course.author != by.email {
        return error(403, NOT_AUTHOR);
    }
    if course.status != "draft" {
        return error(409, NOT_DRAFT);
    }
    course.own_words_at = body.own_words.then(|| now.to_string());
    let result = course_checks::run(&course, book_of(&course, store).await);
    if result.blocks_send() {
        return checks_fail(&result);
    }
    tri!(store
        .set_status(&body.id, "draft", "in_review", true, &by.email, now)
        .await
        .map_err(course_error));
    let saved = tri!(visible_course(store, &body.id, by).await);
    course_json(200, &saved)
}

/// The author moves their course between statuses: in review back to a draft, or approved to a draft that
/// keeps the approved version.
async fn author_moves<S: CourseStore>(
    body: &[u8],
    from: &str,
    wrong_status: &str,
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: IdBody = tri!(parse(body));
    let course = tri!(visible_course(store, &body.id, by).await);
    if course.author != by.email {
        return error(403, NOT_AUTHOR);
    }
    if course.status != from {
        return error(409, wrong_status);
    }
    tri!(store
        .set_status(&body.id, from, "draft", false, &by.email, now)
        .await
        .map_err(course_error));
    let saved = tri!(visible_course(store, &body.id, by).await);
    course_json(200, &saved)
}

/// `POST /api/course/unsubmit {id}`: the author takes a course in review back to edit.
pub async fn unsubmit<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    author_moves(body, "in_review", NOT_IN_REVIEW, by, store, now).await
}

/// `POST /api/course/edit {id}`: the author edits an approved course. It becomes a draft; the approved
/// version keeps shipping until the new one is approved.
pub async fn edit<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    author_moves(
        body,
        "approved",
        "only an approved course can be edited this way",
        by,
        store,
        now,
    )
    .await
}

/// Who may decide a course in review: teachers and the owner, never its author.
fn decider(course: &Course, by: &Principal) -> Result<(), ApiResponse> {
    if !by.role.decides_all() {
        return Err(error(
            403,
            "only a teacher or the owner can decide a course",
        ));
    }
    if course.author == by.email {
        return Err(error(
            403,
            "you can't decide your own course; another teacher or Martin approves it",
        ));
    }
    if course.status != "in_review" {
        return Err(error(409, NOT_IN_REVIEW));
    }
    Ok(())
}

/// A decision is on the version its maker read: `version` is that course's `updated_at`. Any edit, take-back
/// or new submission since moves it on, and the decision is refused before anything else is judged.
fn same_version(course: &Course, version: &str) -> Result<(), ApiResponse> {
    if course.updated_at == version {
        Ok(())
    } else {
        Err(error(409, STALE))
    }
}

/// The store's refusal of a decision: the course moved on after `same_version` read it.
fn decision_error(e: CourseError) -> ApiResponse {
    match e {
        CourseError::Conflict => error(409, STALE),
        e => course_error(e),
    }
}

/// A 409 carrying the checks, for a course that can't be sent or approved while one fails.
fn checks_fail(result: &Checks) -> ApiResponse {
    let mut body = json!(result);
    body["error"] = json!("this course doesn't pass its checks yet");
    ApiResponse { status: 409, body }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproveBody {
    id: String,
    version: String,
}

/// `POST /api/course/approve {id, version}`: stores the approved snapshot of the version the approver read.
pub async fn approve<S: Store + CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: ApproveBody = tri!(parse(body));
    let course = tri!(visible_course(store, &body.id, by).await);
    tri!(decider(&course, by));
    tri!(same_version(&course, &body.version));
    let result = course_checks::run(&course, book_of(&course, store).await);
    if !result.ok {
        return checks_fail(&result);
    }
    let snapshot = course_checks::approved_snapshot(&course);
    tri!(store
        .approve_course(&body.id, &snapshot, &body.version, &by.email, now)
        .await
        .map_err(decision_error));
    let saved = tri!(visible_course(store, &body.id, by).await);
    course_json(200, &saved)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangesBody {
    id: String,
    version: String,
    comment: String,
}

/// `POST /api/course/changes {id, version, comment}`: a teacher or the owner sends a course in review back to its
/// author as a draft, with a comment saying what to change.
pub async fn changes_asked<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: ChangesBody = tri!(parse(body));
    let comment = tri!(text_field(&body.comment, "comment"));
    let course = tri!(visible_course(store, &body.id, by).await);
    tri!(decider(&course, by));
    tri!(same_version(&course, &body.version));
    if comment.is_empty() {
        return error(400, "say what needs to change");
    }
    tri!(store
        .ask_changes(&body.id, &comment, &body.version, &by.email, now)
        .await
        .map_err(decision_error));
    // The course is the author's draft now, which the asker can't read: answer with its id and status.
    ok(200, json!({ "id": body.id, "status": "draft" }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentBody {
    id: String,
    #[serde(default)]
    lesson: Option<String>,
    body: String,
}

/// `POST /api/course/comment {id, lesson?, body}`: anyone signed in may comment on a course in review or
/// approved, on the course or one of its lessons.
pub async fn comment<S: CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: CommentBody = tri!(parse(body));
    let text = tri!(text_field(&body.body, "comment"));
    if text.is_empty() {
        return error(400, "a comment can't be empty");
    }
    let course = tri!(visible_course(store, &body.id, by).await);
    if !matches!(course.status.as_str(), "in_review" | "approved") {
        return error(
            409,
            "only a course in review or in the app can be commented on",
        );
    }
    let lesson = body.lesson.filter(|l| !l.is_empty());
    if let Some(id) = &lesson {
        if !course.lessons.iter().any(|l| &l.id == id) {
            return error(400, "that course has no such lesson");
        }
    }
    tri!(store
        .add_course_comment(&body.id, lesson.as_deref(), &text, &by.email, now)
        .await
        .map_err(course_error));
    let saved = tri!(visible_course(store, &body.id, by).await);
    course_json(201, &saved)
}

// --- POST /api/course/propose ---------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposeBody {
    course: String,
    lesson: String,
    fields: Map<String, Value>,
    #[serde(default)]
    furigana: Option<BTreeMap<String, String>>,
    #[serde(default)]
    comment: Option<String>,
}

/// `POST /api/course/propose {course, lesson, fields, furigana?, comment?}`: the author suggests a new grammar
/// point (the same code as `POST /api/add`) and puts it at the end of one of the draft's lessons. The course,
/// lesson and room are all checked before the suggestion is written; if the link is lost to a race after a new
/// suggestion was written, that suggestion is withdrawn so no proposal is left without its item. Answers the
/// course: 201 for a new suggestion, 200 when the author's own identical one was linked or was already there.
pub async fn propose<S: Store + ReviewStore + CourseStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: ProposeBody = tri!(parse(body));
    let course = tri!(visible_course(store, &body.course, by).await);
    if course.author != by.email {
        return error(403, "only the author can change a course");
    }
    if course.status != "draft" {
        return error(409, NOT_DRAFT);
    }
    let Some(lesson) = course.lessons.iter().find(|l| l.id == body.lesson) else {
        return error(400, "that course has no such lesson");
    };
    // A full lesson takes no new point; the author's own point that is already in it passes (its id is the
    // entry's id), and `add_one` then finds their identical suggestion and writes nothing.
    let already = body
        .fields
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(|id| {
            lesson
                .items
                .iter()
                .any(|i| i.dataset == "grammar" && i.kind == "entry" && i.item_id == id)
        });
    if lesson.items.len() >= MAX_ITEMS && !already {
        return error(400, "a lesson holds at most 80 items");
    }
    let add = AddBody {
        dataset: "grammar".into(),
        kind: "entry".into(),
        parent: None,
        fields: body.fields,
        furigana: body.furigana,
        comment: body.comment,
    };
    let (id, created) = tri!(add_one(add, by, store, now).await);
    let item_id = match store.suggestion(id, &by.email).await {
        Ok(Some(s)) => s.item_id,
        _ => return error(500, "the database is unavailable"),
    };
    let target = Target {
        dataset: "grammar".into(),
        kind: "entry".into(),
        item_id,
    };
    // The item of this point in this lesson, if the lesson has it, with its proposal.
    let held = |c: &Course| {
        c.lessons
            .iter()
            .filter(|l| l.id == body.lesson)
            .flat_map(|l| l.items.iter())
            .find(|i| {
                i.dataset == target.dataset && i.kind == target.kind && i.item_id == target.item_id
            })
            .cloned()
    };
    // The course as it is now: a suggestion just written may have raced a decision or an edit.
    let course = if created {
        tri!(visible_course(store, &body.course, by).await)
    } else {
        course
    };
    // The item is there. If its proposal is dead (declined or withdrawn) the new suggestion replaces it in
    // place, and so for an item that left the data and has none; otherwise nothing is written.
    let moved_from = match held(&course) {
        Some(item) => match item.proposal {
            Some(p) if p.id != id && matches!(p.status.as_str(), "declined" | "withdrawn") => {
                Some(Some(p.id))
            }
            None if !item.loaded => Some(None),
            other => {
                if created {
                    // A suggestion was written and nothing links it: it must not stay open.
                    return unlinked(store, id, by, now).await;
                }
                let linked = other.map_or(id, |p| p.id);
                return proposed_json(200, &course, linked);
            }
        },
        None => None,
    };
    let written = match moved_from {
        Some(old) => {
            store
                .move_proposal(
                    &body.course,
                    &body.lesson,
                    &target,
                    (old, id),
                    &by.email,
                    now,
                )
                .await
        }
        None => {
            store
                .link_proposal(&body.course, &body.lesson, &target, id, &by.email, now)
                .await
        }
    };
    match written {
        Ok(()) => {
            let saved = tri!(visible_course(store, &body.course, by).await);
            proposed_json(if created { 201 } else { 200 }, &saved, id)
        }
        Err(e) => {
            if created {
                if store.withdraw(id, &by.email, now).await.is_err() {
                    return error(
                        500,
                        "your suggestion was sent but not added to the lesson, and it could not be withdrawn; withdraw it from your suggestions and try again",
                    );
                }
            } else if let Ok(saved) = visible_course(store, &body.course, by).await {
                // A repeat that raced the first one: the item is there now.
                if held(&saved).is_some_and(|i| i.proposal.is_some_and(|p| p.id == id)) {
                    return proposed_json(200, &saved, id);
                }
            }
            course_error(e)
        }
    }
}
