//! Reply alerts: what happened in the threads someone is part of, and marking threads read.

use crate::app::{error, parse, ApiResponse};
use crate::auth::Principal;
use crate::review_routes::{ok, tri, unavailable};
use crate::review_store::ReviewStore;
use serde::Deserialize;
use serde_json::json;

/// How many events the bell and the Replies page show.
pub const REPLIES_SHOWN: u32 = 50;
/// The most threads one request marks read.
pub const MAX_READ_IDS: usize = 200;

pub async fn replies<S: ReviewStore>(by: &Principal, store: &S) -> ApiResponse {
    let (list, unread) = tri!(store
        .replies(&by.email, REPLIES_SHOWN)
        .await
        .map_err(unavailable));
    ok(200, json!({ "unread": unread, "replies": list }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadBody {
    #[serde(default)]
    ids: Option<Vec<i64>>,
    #[serde(default)]
    courses: Option<Vec<String>>,
    #[serde(default)]
    all: bool,
}

pub async fn read<S: ReviewStore>(
    body: &[u8],
    by: &Principal,
    store: &S,
    now: &str,
) -> ApiResponse {
    let body: ReadBody = tri!(parse(body));
    let (ids, courses) = match (body.ids, body.courses, body.all) {
        (None, None, true) => (
            tri!(store.unread_threads(&by.email).await.map_err(unavailable)),
            tri!(store.unread_courses(&by.email).await.map_err(unavailable)),
        ),
        (ids, courses, false) => {
            let (ids, courses) = (ids.unwrap_or_default(), courses.unwrap_or_default());
            let fine = |n: usize| n <= MAX_READ_IDS;
            if ids.len() + courses.len() == 0 || !fine(ids.len()) || !fine(courses.len()) {
                return error(400, READ_NEEDS);
            }
            (ids, courses)
        }
        _ => return error(400, READ_NEEDS),
    };
    tri!(store
        .mark_read(&by.email, &ids, now)
        .await
        .map_err(unavailable));
    tri!(store
        .mark_courses_read(&by.email, &courses, now)
        .await
        .map_err(unavailable));
    let unread = tri!(store.unread_count(&by.email).await.map_err(unavailable));
    ok(200, json!({ "unread": unread }))
}

const READ_NEEDS: &str = "send ids (suggestions) or courses (up to 200 each), or all";
