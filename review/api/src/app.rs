//! The API: one function from a request to a response, so every rule is tested natively. The Worker glue
//! only translates to and from workers-rs.
//!
//! Order of checks: the Access token (401), the route (404), the method (405), who is asking (403), the
//! `Origin` of anything that changes state (403), then the body (400). A route not in `ROUTES` doesn't exist.

use crate::access::{verify, AccessConfig, Jwk};
use crate::add_routes;
use crate::auth::{authorize, authorize_export, normalize_email, Need, Principal};
use crate::course_routes;
use crate::course_store::CourseStore;
use crate::data::DataFile;
use crate::export_routes;
use crate::items::{extract_slice, slices};
use crate::manifest::{self, TRUSTED_KEYS};
use crate::review_routes::{self, tri, QueueItemAction};
use crate::review_store::ReviewStore;
use crate::source::Source;
use crate::stamp_routes;
use crate::store::{
    NewUser, PublicRole, ReleaseClaim, Role, SnapshotFile, SnapshotLoad, Store, StoreError,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub struct ApiRequest {
    pub method: String,
    pub path: String,
    pub origin: Option<String>,
    /// The raw query string, without `?`.
    pub query: String,
    /// The `Cf-Access-Jwt-Assertion` header.
    pub jwt: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApiResponse {
    pub status: u16,
    pub body: Value,
}

pub struct AppConfig {
    pub access: AccessConfig,
    /// `https://review.martinloeseth.dev`; state-changing requests must come from it.
    pub site_origin: String,
}

#[derive(Clone, Copy)]
enum Handler {
    Snapshot,
    Items,
    Item,
    Reference,
    LoadBegin,
    LoadSlice,
    LoadFinish,
    Me,
    Rename,
    PublicName,
    PublicRole,
    AccessRole,
    ListUsers,
    AddUser,
    SetActive,
    Review,
    Approve,
    WithdrawApproval,
    Suggest,
    WithdrawSuggestion,
    Comment,
    Queues,
    Queue,
    Skip,
    AdminQueues,
    PreviewQueue,
    CreateQueue,
    UpdateQueue,
    QueueNote,
    RemoveQueueItem,
    Inbox,
    Decide,
    Replies,
    ReadReplies,
    Contributions,
    OpinionCandidates,
    AskOpinion,
    CancelOpinion,
    AnswerOpinion,
    Settings,
    ChangeSettings,
    Add,
    Additions,
    Stamp,
    WithdrawStamp,
    Stampable,
    Export,
    AdminExport,
    MarkExported,
    Courses,
    CourseGet,
    CourseCreate,
    CourseSave,
    CourseDelete,
    CourseSearch,
    CourseChecks,
    CourseSubmit,
    CourseUnsubmit,
    CourseEdit,
    CourseApprove,
    CourseChanges,
    CourseComment,
    CoursePropose,
    Books,
}

struct Route {
    method: &'static str,
    path: &'static str,
    need: Need,
    handler: Handler,
}

/// Every route and what it needs. The single place access is declared.
const ROUTES: &[Route] = &[
    Route {
        method: "GET",
        path: "/api/snapshot",
        need: Need::Reviewer,
        handler: Handler::Snapshot,
    },
    Route {
        method: "GET",
        path: "/api/items",
        need: Need::Reviewer,
        handler: Handler::Items,
    },
    Route {
        method: "GET",
        path: "/api/item",
        need: Need::Reviewer,
        handler: Handler::Item,
    },
    Route {
        method: "GET",
        path: "/api/reference",
        need: Need::Reviewer,
        handler: Handler::Reference,
    },
    Route {
        method: "POST",
        path: "/api/admin/snapshot/begin",
        need: Need::Admin,
        handler: Handler::LoadBegin,
    },
    Route {
        method: "POST",
        path: "/api/admin/snapshot/slice",
        need: Need::Admin,
        handler: Handler::LoadSlice,
    },
    Route {
        method: "POST",
        path: "/api/admin/snapshot/finish",
        need: Need::Admin,
        handler: Handler::LoadFinish,
    },
    Route {
        method: "GET",
        path: "/api/me",
        need: Need::Reviewer,
        handler: Handler::Me,
    },
    Route {
        method: "POST",
        path: "/api/me/name",
        need: Need::Reviewer,
        handler: Handler::Rename,
    },
    Route {
        method: "POST",
        path: "/api/me/public-name",
        need: Need::Reviewer,
        handler: Handler::PublicName,
    },
    Route {
        method: "POST",
        path: "/api/admin/users/role",
        need: Need::Admin,
        handler: Handler::PublicRole,
    },
    Route {
        method: "POST",
        path: "/api/admin/users/access",
        need: Need::Admin,
        handler: Handler::AccessRole,
    },
    Route {
        method: "GET",
        path: "/api/admin/users",
        need: Need::Admin,
        handler: Handler::ListUsers,
    },
    Route {
        method: "POST",
        path: "/api/admin/users",
        need: Need::Admin,
        handler: Handler::AddUser,
    },
    Route {
        method: "POST",
        path: "/api/admin/users/active",
        need: Need::Admin,
        handler: Handler::SetActive,
    },
    Route {
        method: "GET",
        path: "/api/review",
        need: Need::Reviewer,
        handler: Handler::Review,
    },
    Route {
        method: "POST",
        path: "/api/approve",
        need: Need::Reviewer,
        handler: Handler::Approve,
    },
    Route {
        method: "POST",
        path: "/api/approve/withdraw",
        need: Need::Reviewer,
        handler: Handler::WithdrawApproval,
    },
    Route {
        method: "POST",
        path: "/api/suggest",
        need: Need::Reviewer,
        handler: Handler::Suggest,
    },
    Route {
        method: "POST",
        path: "/api/suggest/withdraw",
        need: Need::Reviewer,
        handler: Handler::WithdrawSuggestion,
    },
    Route {
        method: "POST",
        path: "/api/comment",
        need: Need::Reviewer,
        handler: Handler::Comment,
    },
    Route {
        method: "GET",
        path: "/api/queues",
        need: Need::Reviewer,
        handler: Handler::Queues,
    },
    Route {
        method: "GET",
        path: "/api/queue",
        need: Need::Reviewer,
        handler: Handler::Queue,
    },
    Route {
        method: "POST",
        path: "/api/queue/skip",
        need: Need::Reviewer,
        handler: Handler::Skip,
    },
    Route {
        method: "GET",
        path: "/api/admin/queues",
        need: Need::Admin,
        handler: Handler::AdminQueues,
    },
    Route {
        method: "POST",
        path: "/api/admin/queues/preview",
        need: Need::Admin,
        handler: Handler::PreviewQueue,
    },
    Route {
        method: "POST",
        path: "/api/admin/queues",
        need: Need::Admin,
        handler: Handler::CreateQueue,
    },
    Route {
        method: "POST",
        path: "/api/admin/queues/update",
        need: Need::Admin,
        handler: Handler::UpdateQueue,
    },
    Route {
        method: "POST",
        path: "/api/admin/queues/note",
        need: Need::Admin,
        handler: Handler::QueueNote,
    },
    Route {
        method: "POST",
        path: "/api/admin/queues/remove",
        need: Need::Admin,
        handler: Handler::RemoveQueueItem,
    },
    Route {
        method: "GET",
        path: "/api/inbox",
        need: Need::Decider,
        handler: Handler::Inbox,
    },
    Route {
        method: "POST",
        path: "/api/decide",
        need: Need::Decider,
        handler: Handler::Decide,
    },
    Route {
        method: "GET",
        path: "/api/settings",
        need: Need::Reviewer,
        handler: Handler::Settings,
    },
    Route {
        method: "POST",
        path: "/api/settings",
        need: Need::Reviewer,
        handler: Handler::ChangeSettings,
    },
    Route {
        method: "GET",
        path: "/api/contributions",
        need: Need::Reviewer,
        handler: Handler::Contributions,
    },
    Route {
        method: "GET",
        path: "/api/replies",
        need: Need::Reviewer,
        handler: Handler::Replies,
    },
    Route {
        method: "POST",
        path: "/api/replies/read",
        need: Need::Reviewer,
        handler: Handler::ReadReplies,
    },
    Route {
        method: "GET",
        path: "/api/opinion/candidates",
        need: Need::Decider,
        handler: Handler::OpinionCandidates,
    },
    Route {
        method: "POST",
        path: "/api/opinion/ask",
        need: Need::Decider,
        handler: Handler::AskOpinion,
    },
    Route {
        method: "POST",
        path: "/api/opinion/cancel",
        need: Need::Decider,
        handler: Handler::CancelOpinion,
    },
    Route {
        method: "POST",
        path: "/api/opinion/answer",
        need: Need::Reviewer,
        handler: Handler::AnswerOpinion,
    },
    Route {
        method: "POST",
        path: "/api/add",
        need: Need::Reviewer,
        handler: Handler::Add,
    },
    Route {
        method: "GET",
        path: "/api/additions",
        need: Need::Reviewer,
        handler: Handler::Additions,
    },
    Route {
        method: "POST",
        path: "/api/admin/stamp",
        need: Need::Admin,
        handler: Handler::Stamp,
    },
    Route {
        method: "POST",
        path: "/api/admin/stamp/withdraw",
        need: Need::Admin,
        handler: Handler::WithdrawStamp,
    },
    Route {
        method: "GET",
        path: "/api/admin/stampable",
        need: Need::Admin,
        handler: Handler::Stampable,
    },
    Route {
        method: "GET",
        path: "/api/export",
        need: Need::Export,
        handler: Handler::Export,
    },
    Route {
        method: "GET",
        path: "/api/admin/export",
        need: Need::Admin,
        handler: Handler::AdminExport,
    },
    Route {
        method: "POST",
        path: "/api/admin/exported",
        need: Need::Admin,
        handler: Handler::MarkExported,
    },
    Route {
        method: "GET",
        path: "/api/courses",
        need: Need::Reviewer,
        handler: Handler::Courses,
    },
    Route {
        method: "GET",
        path: "/api/course",
        need: Need::Reviewer,
        handler: Handler::CourseGet,
    },
    Route {
        method: "POST",
        path: "/api/course/create",
        need: Need::Reviewer,
        handler: Handler::CourseCreate,
    },
    Route {
        method: "POST",
        path: "/api/course/save",
        need: Need::Reviewer,
        handler: Handler::CourseSave,
    },
    Route {
        method: "POST",
        path: "/api/course/delete",
        need: Need::Reviewer,
        handler: Handler::CourseDelete,
    },
    Route {
        method: "GET",
        path: "/api/course/search",
        need: Need::Reviewer,
        handler: Handler::CourseSearch,
    },
    Route {
        method: "GET",
        path: "/api/course/checks",
        need: Need::Reviewer,
        handler: Handler::CourseChecks,
    },
    Route {
        method: "POST",
        path: "/api/course/submit",
        need: Need::Reviewer,
        handler: Handler::CourseSubmit,
    },
    Route {
        method: "POST",
        path: "/api/course/unsubmit",
        need: Need::Reviewer,
        handler: Handler::CourseUnsubmit,
    },
    Route {
        method: "POST",
        path: "/api/course/edit",
        need: Need::Reviewer,
        handler: Handler::CourseEdit,
    },
    Route {
        method: "POST",
        path: "/api/course/approve",
        need: Need::Reviewer,
        handler: Handler::CourseApprove,
    },
    Route {
        method: "POST",
        path: "/api/course/changes",
        need: Need::Reviewer,
        handler: Handler::CourseChanges,
    },
    Route {
        method: "POST",
        path: "/api/course/comment",
        need: Need::Reviewer,
        handler: Handler::CourseComment,
    },
    Route {
        method: "POST",
        path: "/api/course/propose",
        need: Need::Reviewer,
        handler: Handler::CoursePropose,
    },
    Route {
        method: "GET",
        path: "/api/books",
        need: Need::Reviewer,
        handler: Handler::Books,
    },
];

pub const MAX_DISPLAY_NAME: usize = 40;

pub(crate) fn error(status: u16, message: &str) -> ApiResponse {
    ApiResponse {
        status,
        body: json!({ "error": message }),
    }
}

fn store_error(e: StoreError) -> ApiResponse {
    match e {
        StoreError::Conflict => error(409, "that email is already a reviewer"),
        StoreError::NotFound => error(404, "no reviewer has that email"),
        StoreError::Backend(_) => error(500, "the database is unavailable"),
    }
}

pub async fn handle<S: Store + ReviewStore + CourseStore, R: Source>(
    req: ApiRequest,
    cfg: &AppConfig,
    keys: &[Jwk],
    store: &S,
    source: &R,
    now: i64,
    today: &str,
) -> ApiResponse {
    let Some(jwt) = req.jwt.as_deref() else {
        return error(401, "sign in first");
    };
    let Ok((claims, audience)) = verify(jwt, keys, &cfg.access, now) else {
        return error(401, "sign in first");
    };
    let candidates: Vec<&Route> = ROUTES.iter().filter(|r| r.path == req.path).collect();
    if candidates.is_empty() {
        return error(404, "no such endpoint");
    }
    let Some(route) = candidates.into_iter().find(|r| r.method == req.method) else {
        return error(405, "method not allowed");
    };
    let principal = if route.need == Need::Export {
        authorize_export(&claims, audience, &cfg.access)
    } else {
        authorize(&claims, audience, route.need, store).await
    };
    let Ok(principal) = principal else {
        return error(403, "this account can't do that");
    };
    if !matches!(req.method.as_str(), "GET" | "HEAD")
        && req.origin.as_deref() != Some(cfg.site_origin.as_str())
    {
        return error(403, "cross-site request refused");
    }
    match route.handler {
        Handler::Snapshot => snapshot(store).await,
        Handler::Items => items(&req.query, store).await,
        Handler::Item => item(&req.query, store).await,
        Handler::Reference => reference(store).await,
        Handler::LoadBegin => load_begin(&req.body, &principal, store, source, today).await,
        Handler::LoadSlice => load_slice(&req.body, store, source).await,
        Handler::LoadFinish => load_finish(&req.body, &principal, store, source, today).await,
        Handler::Me => me_response(store, &principal.email).await,
        Handler::Rename => rename(&req.body, &principal, store, today).await,
        Handler::PublicName => public_name(&req.body, &principal, store, today).await,
        Handler::PublicRole => public_role(&req.body, &principal, store, today).await,
        Handler::AccessRole => access_role(&req.body, &principal, store, today).await,
        Handler::ListUsers => match store.users().await {
            Ok(users) => ApiResponse {
                status: 200,
                body: json!({ "users": users }),
            },
            Err(e) => store_error(e),
        },
        Handler::AddUser => add_user(&req.body, &principal, store, today).await,
        Handler::SetActive => set_active(&req.body, &principal, store, today).await,
        Handler::Review => {
            let (dataset, id) = (param(&req.query, "dataset"), param(&req.query, "id"));
            review_routes::review(dataset, id, &principal, store).await
        }
        Handler::Approve => review_routes::approve(&req.body, &principal, store, today).await,
        Handler::WithdrawApproval => {
            review_routes::withdraw_approval(&req.body, &principal, store, today).await
        }
        Handler::Suggest => review_routes::suggest(&req.body, &principal, store, today).await,
        Handler::WithdrawSuggestion => {
            review_routes::withdraw_suggestion(&req.body, &principal, store, today).await
        }
        Handler::Comment => review_routes::comment(&req.body, &principal, store, today).await,
        Handler::Queues => review_routes::list_queues(&principal, store, false).await,
        Handler::Queue => {
            review_routes::get_queue(param(&req.query, "id"), &principal, store).await
        }
        Handler::Skip => {
            review_routes::queue_item(QueueItemAction::Skip, &req.body, &principal, store, today)
                .await
        }
        Handler::AdminQueues => review_routes::list_queues(&principal, store, true).await,
        Handler::PreviewQueue => review_routes::preview_queue(&req.body, store).await,
        Handler::CreateQueue => {
            review_routes::create_queue(&req.body, &principal, store, today).await
        }
        Handler::UpdateQueue => {
            review_routes::update_queue(&req.body, &principal, store, today).await
        }
        Handler::QueueNote => {
            review_routes::queue_item(QueueItemAction::Note, &req.body, &principal, store, today)
                .await
        }
        Handler::RemoveQueueItem => {
            review_routes::queue_item(QueueItemAction::Remove, &req.body, &principal, store, today)
                .await
        }
        Handler::Inbox => {
            review_routes::inbox(param(&req.query, "status"), &principal, store).await
        }
        Handler::Decide => review_routes::decide(&req.body, &principal, store, today).await,
        Handler::Settings => crate::settings_routes::settings(&principal, store).await,
        Handler::ChangeSettings => {
            crate::settings_routes::change(&req.body, &principal, store, today).await
        }
        Handler::Contributions => {
            crate::contribution_routes::contributions(&principal, store).await
        }
        Handler::Replies => crate::reply_routes::replies(&principal, store).await,
        Handler::ReadReplies => {
            crate::reply_routes::read(&req.body, &principal, store, today).await
        }
        Handler::OpinionCandidates => {
            let (d, k, i) = (
                param(&req.query, "dataset"),
                param(&req.query, "kind"),
                param(&req.query, "id"),
            );
            crate::opinion_routes::candidates(d, k, i, &principal, store).await
        }
        Handler::AskOpinion => {
            crate::opinion_routes::ask(&req.body, &principal, store, today).await
        }
        Handler::CancelOpinion => {
            crate::opinion_routes::cancel(&req.body, &principal, store, today).await
        }
        Handler::AnswerOpinion => {
            crate::opinion_routes::answer(&req.body, &principal, store, today).await
        }
        Handler::Add => add_routes::add(&req.body, &principal, store, today).await,
        Handler::Additions => {
            add_routes::additions(param(&req.query, "dataset"), &principal, store).await
        }
        Handler::Stamp => stamp_routes::stamp(&req.body, &principal, store, today).await,
        Handler::WithdrawStamp => stamp_routes::withdraw(&req.body, &principal, store, today).await,
        Handler::Stampable => stamp_routes::ready_list(store).await,
        Handler::Export | Handler::AdminExport => export_routes::batch(store).await,
        Handler::MarkExported => export_routes::mark(&req.body, &principal, store, today).await,
        Handler::Courses => course_routes::list(&principal, store).await,
        Handler::CourseGet => {
            course_routes::get_one(param(&req.query, "id"), &principal, store).await
        }
        Handler::CourseCreate => course_routes::create(&req.body, &principal, store, today).await,
        Handler::CourseSave => course_routes::save(&req.body, &principal, store, today).await,
        Handler::CourseDelete => course_routes::delete(&req.body, &principal, store, today).await,
        Handler::CourseSearch => {
            course_routes::search(param(&req.query, "q"), param(&req.query, "kind"), store).await
        }
        Handler::CourseChecks => {
            course_routes::checks(param(&req.query, "id"), &principal, store).await
        }
        Handler::CourseSubmit => course_routes::submit(&req.body, &principal, store, today).await,
        Handler::CourseUnsubmit => {
            course_routes::unsubmit(&req.body, &principal, store, today).await
        }
        Handler::CourseEdit => course_routes::edit(&req.body, &principal, store, today).await,
        Handler::CourseApprove => course_routes::approve(&req.body, &principal, store, today).await,
        Handler::CourseChanges => {
            course_routes::changes_asked(&req.body, &principal, store, today).await
        }
        Handler::CourseComment => course_routes::comment(&req.body, &principal, store, today).await,
        Handler::CoursePropose => course_routes::propose(&req.body, &principal, store, today).await,
        Handler::Books => course_routes::list_books(store).await,
    }
}

/// The signed-in user as they see themselves: their site name, role and how they're credited.
async fn me_response<S: Store>(store: &S, email: &str) -> ApiResponse {
    match store.user(email).await {
        Ok(Some(u)) => ApiResponse {
            status: 200,
            body: json!({ "email": u.email, "display_name": u.display_name, "role": u.role,
                          "public_role": u.public_role, "public_name": u.public_name }),
        },
        Ok(None) => store_error(StoreError::NotFound),
        Err(e) => store_error(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameBody {
    display_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicNameBody {
    public_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccessRoleBody {
    email: String,
    role: Role,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicRoleBody {
    email: String,
    public_role: PublicRole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddUserBody {
    email: String,
    display_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetActiveBody {
    email: String,
    active: bool,
}

pub(crate) fn parse<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, ApiResponse> {
    serde_json::from_slice(body).map_err(|_| error(400, "the request body is not valid"))
}

fn email_field(raw: &str) -> Result<String, ApiResponse> {
    normalize_email(raw).ok_or_else(|| error(400, "that isn't an email address"))
}

async fn user_response<S: Store>(store: &S, email: &str, status: u16) -> ApiResponse {
    match store.user(email).await {
        Ok(Some(user)) => ApiResponse {
            status,
            body: json!(user),
        },
        Ok(None) => store_error(StoreError::NotFound),
        Err(e) => store_error(e),
    }
}

/// Trimmed, 1 to 40 characters.
fn display_name_field(raw: &str) -> Result<String, ApiResponse> {
    let name = raw.trim().to_string();
    let length = name.chars().count();
    if length == 0 || length > MAX_DISPLAY_NAME {
        return Err(error(400, "the display name must be 1 to 40 characters"));
    }
    Ok(name)
}

/// Changes the caller's own site name; the request can't name anyone else.
async fn rename<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: RenameBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let name = match display_name_field(&body.display_name) {
        Ok(name) => name,
        Err(response) => return response,
    };
    match store
        .set_display_name(&by.email, &name, &by.email, today)
        .await
    {
        Ok(()) => me_response(store, &by.email).await,
        Err(e) => store_error(e),
    }
}

/// The caller's own public name; null or blank makes them anonymous (credited by role only).
async fn public_name<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: PublicNameBody = tri!(parse(body));
    let name = match body
        .public_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        Some(name) if name.chars().count() > MAX_DISPLAY_NAME => {
            return error(400, "the public name must be 1 to 40 characters")
        }
        other => other,
    };
    match store
        .set_public_name(&by.email, name, &by.email, today)
        .await
    {
        Ok(()) => me_response(store, &by.email).await,
        Err(e) => store_error(e),
    }
}

/// The owner sets how a reviewer is credited. Only an admin is credited as the owner.
async fn public_role<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: PublicRoleBody = tri!(parse(body));
    let email = tri!(email_field(&body.email));
    let user = match store.user(&email).await {
        Ok(Some(user)) => user,
        Ok(None) => return store_error(StoreError::NotFound),
        Err(e) => return store_error(e),
    };
    if body.public_role == PublicRole::Owner && user.role != Role::Admin {
        return error(400, "only the owner is credited as the owner");
    }
    match store
        .set_public_role(&email, body.public_role, &by.email, today)
        .await
    {
        Ok(()) => user_response(store, &email, 200).await,
        Err(e) => store_error(e),
    }
}

/// Reviewer or teacher. There is one owner, set by hand at setup, and this never changes them.
async fn access_role<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: AccessRoleBody = tri!(parse(body));
    let email = tri!(email_field(&body.email));
    if body.role == Role::Admin {
        return error(400, "there is only one owner");
    }
    let user = match store.user(&email).await {
        Ok(Some(user)) => user,
        Ok(None) => return store_error(StoreError::NotFound),
        Err(e) => return store_error(e),
    };
    if user.role == Role::Admin {
        return error(400, "the owner's role can't change here");
    }
    match store.set_role(&email, body.role, &by.email, today).await {
        Ok(()) => user_response(store, &email, 200).await,
        Err(e) => store_error(e),
    }
}

async fn add_user<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: AddUserBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let email = match email_field(&body.email) {
        Ok(email) => email,
        Err(response) => return response,
    };
    let display_name = match display_name_field(&body.display_name) {
        Ok(name) => name,
        Err(response) => return response,
    };
    let user = NewUser {
        email: email.clone(),
        display_name,
        role: Role::Reviewer,
    };
    match store.add_user(&user, &by.email, today).await {
        Ok(()) => user_response(store, &email, 201).await,
        Err(e) => store_error(e),
    }
}

async fn set_active<S: Store>(body: &[u8], by: &Principal, store: &S, today: &str) -> ApiResponse {
    let body: SetActiveBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let email = match email_field(&body.email) {
        Ok(email) => email,
        Err(response) => return response,
    };
    if email == by.email {
        return error(400, "you can't deactivate yourself");
    }
    match store
        .set_active(&email, body.active, &by.email, today)
        .await
    {
        Ok(()) => user_response(store, &email, 200).await,
        Err(e) => store_error(e),
    }
}

// --- Published data -----------------------------------------------------------------------------

const NOT_LOADED: &str = "Martin hasn't loaded this data yet.";

fn param(query: &str, name: &str) -> Option<String> {
    form_urlencoded::parse(query.as_bytes())
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

fn browsable(query: &str) -> Result<DataFile, ApiResponse> {
    param(query, "dataset")
        .and_then(|name| DataFile::parse_name(&name))
        .filter(|file| file.is_browsable())
        .ok_or_else(|| error(400, "unknown dataset"))
}

async fn loaded<S: Store>(store: &S, file: DataFile) -> Result<SnapshotFile, ApiResponse> {
    match store.snapshot_file(file.name()).await {
        Ok(Some(snapshot)) => Ok(snapshot),
        Ok(None) => Err(error(404, NOT_LOADED)),
        Err(e) => Err(store_error(e)),
    }
}

async fn snapshot<S: Store>(store: &S) -> ApiResponse {
    match store.snapshot_files().await {
        Ok(mut files) => {
            let order = |name: &str| DataFile::ALL.iter().position(|f| f.name() == name);
            files.sort_by_key(|f| order(&f.name));
            ApiResponse {
                status: 200,
                body: json!({ "files": files }),
            }
        }
        Err(e) => store_error(e),
    }
}

async fn items<S: Store + ReviewStore>(query: &str, store: &S) -> ApiResponse {
    let file = match browsable(query) {
        Ok(file) => file,
        Err(response) => return response,
    };
    let snapshot = match loaded(store, file).await {
        Ok(snapshot) => snapshot,
        Err(response) => return response,
    };
    let (entries, counts) = match (
        store.entries(file.name()).await,
        store.review_counts(file.name()).await,
    ) {
        (Ok(entries), Ok(counts)) => (entries, counts),
        (Err(e), _) | (_, Err(e)) => return store_error(e),
    };
    let counts: std::collections::HashMap<String, (u32, u32)> = counts
        .into_iter()
        .map(|(id, approved, open)| (id, (approved, open)))
        .collect();
    let items: Vec<Value> = entries
        .into_iter()
        .map(|item| {
            let (approved, open) = counts.get(&item.item_id).copied().unwrap_or((0, 0));
            let targets = item.parts + 1;
            let mut value = json!(item);
            value["approved"] = json!(approved);
            value["open"] = json!(open);
            value["targets"] = json!(targets);
            value
        })
        .collect();
    ApiResponse {
        status: 200,
        body: json!({ "dataset": file.name(), "version": snapshot.version, "items": items }),
    }
}

async fn item<S: Store>(query: &str, store: &S) -> ApiResponse {
    let file = match browsable(query) {
        Ok(file) => file,
        Err(response) => return response,
    };
    let Some(id) = param(query, "id") else {
        return error(400, "which item? (id is missing)");
    };
    let snapshot = match loaded(store, file).await {
        Ok(snapshot) => snapshot,
        Err(response) => return response,
    };
    match store.entry(file.name(), &id).await {
        Ok(Some((json, content_hash))) => {
            let item: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
            ApiResponse {
                status: 200,
                body: json!({
                    "dataset": file.name(),
                    "version": snapshot.version,
                    "id": id,
                    "content_hash": content_hash,
                    "item": item,
                }),
            }
        }
        Ok(None) => error(404, "no such item"),
        Err(e) => store_error(e),
    }
}

async fn reference<S: Store>(store: &S) -> ApiResponse {
    let stored = |name: &'static str| async move {
        store
            .snapshot_json(name)
            .await
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    };
    let readings = stored("furigana")
        .await
        .map(|doc| doc["readings"].clone())
        .unwrap_or_else(|| json!({}));
    let mut forms = serde_json::Map::new();
    if let Some(doc) = stored("forms").await {
        for form in doc["forms"].as_array().into_iter().flatten() {
            if let (Some(id), Some(label)) = (form["id"].as_str(), form["label"].as_str()) {
                forms.insert(id.to_string(), json!(label));
            }
        }
    }
    let fields: serde_json::Map<String, Value> = crate::proposal::editable_targets()
        .into_iter()
        .map(|(name, fields)| (name, json!(fields)))
        .collect();
    let add_fields: serde_json::Map<String, Value> = crate::proposal::addable_targets()
        .into_iter()
        .map(|(name, fields)| (name, json!(fields)))
        .collect();
    let add_parents: serde_json::Map<String, Value> = crate::proposal::addable_targets()
        .into_iter()
        .filter_map(|(name, _)| {
            let (dataset, kind) = name.split_once('/')?;
            let file = DataFile::parse_name(dataset)?;
            let kind = crate::items::Kind::parse(kind)?;
            let parents: Vec<&str> = crate::proposal::add_parents(file, kind)
                .iter()
                .map(|k| k.as_str())
                .collect();
            (!parents.is_empty()).then(|| (name, json!(parents)))
        })
        .collect();
    ApiResponse {
        status: 200,
        body: json!({ "readings": readings, "forms": forms, "fields": fields,
                      "add_fields": add_fields, "add_parents": add_parents }),
    }
}

// --- Loading published data, one request at a time ----------------------------------------------
//
// Workers Free allows ~10 ms of CPU per request, so a load is begin → one request per slice → finish.
// Every request re-verifies the published file (signature, ref, hash) before trusting anything.

const FETCH_FAILED: &str = "couldn't fetch the published data; try again in a minute";
const NOT_RUNNING: &str = "this load is no longer running; start again";
const CHANGED: &str = "the published data changed while loading; start again";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeginBody {
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SliceBody {
    load_id: String,
    slice: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FinishBody {
    load_id: String,
}

/// What `begin` hands the page: how many slice requests to make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoadStarted {
    pub load_id: String,
    pub file: String,
    pub version: String,
    pub slices: usize,
}

/// The signed manifest's entry for `file`, the file's bytes and the manifest's SHA-256 (the release's
/// identity), after checking the signature, the ref and the file's SHA-256 (with the source's hasher:
/// Web Crypto in the Worker).
async fn published<R: Source>(
    file: DataFile,
    source: &R,
    keys: &[&str],
) -> Result<(manifest::Entry, Vec<u8>, String), String> {
    let name = file.file_name();
    let manifest_bytes = source
        .get(&manifest::manifest_url())
        .await
        .map_err(|_| FETCH_FAILED.to_string())?;
    let signature = source
        .get(&manifest::signature_url())
        .await
        .map_err(|_| FETCH_FAILED.to_string())?;
    let signature = String::from_utf8_lossy(&signature);
    let manifest = manifest::verify(&manifest_bytes, &signature, keys).map_err(|e| match e {
        manifest::ManifestError::BadSignature => {
            // Usually a cache race right after a data PR merges, not tampering: GitHub can serve
            // the new manifest with the old signature for a few minutes.
            "the published manifest doesn't match Martin's signature. Right after a data PR merges, GitHub can briefly serve an old signature; try again in a few minutes".to_string()
        }
        _ => "the published manifest is malformed".to_string(),
    })?;
    let entry = manifest
        .entry(file)
        .ok_or_else(|| format!("the manifest has no entry for {name}"))?;
    let url = manifest::file_url(file, &entry)
        .map_err(|_| format!("the manifest has an invalid ref for {name}"))?;
    let bytes = source
        .get(&url)
        .await
        .map_err(|_| FETCH_FAILED.to_string())?;
    if source.sha256(&bytes).await != entry.sha256 {
        return Err(format!(
            "{name} doesn't match its signed manifest; try again in a minute"
        ));
    }
    let manifest_sha256 = source.sha256(&manifest_bytes).await;
    Ok((entry, bytes, manifest_sha256))
}

/// Refuses a version older than the one already loaded (a replayed manifest or a reset branch). `true`
/// when `version` is strictly newer: nothing was loaded before, or an older version was.
async fn not_older<S: Store>(store: &S, file: DataFile, version: &str) -> Result<bool, String> {
    let loaded = store
        .snapshot_file(file.name())
        .await
        .map_err(|_| "the database is unavailable".to_string())?;
    match loaded {
        Some(current) if manifest::is_older(version, &current.version) => Err(format!(
            "{} {version} is older than the loaded {}",
            file.file_name(),
            current.version
        )),
        Some(current) => Ok(manifest::is_older(&current.version, version)),
        None => Ok(true),
    }
}

/// The load `load_id`, with its file re-verified and still the version and hash it began with, and
/// the SHA-256 of the manifest it was verified against.
async fn running<S: Store, R: Source>(
    load_id: &str,
    store: &S,
    source: &R,
    keys: &[&str],
) -> Result<(SnapshotLoad, DataFile, Vec<u8>, String), (u16, String)> {
    let load = store
        .load(load_id)
        .await
        .map_err(|_| (500, "the database is unavailable".to_string()))?
        .ok_or((409, NOT_RUNNING.to_string()))?;
    let file = DataFile::parse_name(&load.name).ok_or((409, NOT_RUNNING.to_string()))?;
    let (entry, bytes, manifest_sha256) =
        published(file, source, keys).await.map_err(|e| (502, e))?;
    if entry.version != load.version || entry.sha256 != load.sha256 {
        return Err((409, CHANGED.to_string()));
    }
    Ok((load, file, bytes, manifest_sha256))
}

/// `<dataset>-<16 random hex digits>`: unique even for two loads begun in the same second.
fn new_load_id(file: DataFile) -> Result<String, String> {
    let mut random = [0u8; 8];
    getrandom::getrandom(&mut random)
        .map_err(|_| "couldn't start the load; try again".to_string())?;
    let hex: String = random.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{}-{hex}", file.name()))
}

/// Starts loading `file`: verifies it, checks its top level, splits it into slices and records the
/// load (discarding any unfinished load of the same file). The error is the owner's message.
pub async fn begin_load<S: Store, R: Source>(
    file: DataFile,
    store: &S,
    source: &R,
    actor: &str,
    now: &str,
) -> Result<LoadStarted, String> {
    begin_load_with_keys(file, store, source, TRUSTED_KEYS, actor, now).await
}

/// `begin_load` with the trusted keys as a parameter, for tests that sign with their own key.
pub async fn begin_load_with_keys<S: Store, R: Source>(
    file: DataFile,
    store: &S,
    source: &R,
    keys: &[&str],
    actor: &str,
    now: &str,
) -> Result<LoadStarted, String> {
    let name = file.file_name();
    let (entry, bytes, _) = published(file, source, keys).await?;
    not_older(store, file, &entry.version).await?;
    let slices =
        slices(file, &bytes).map_err(|e| format!("{name} doesn't fit the data schema: {e}"))?;
    let load = SnapshotLoad {
        load_id: new_load_id(file)?,
        name: file.name().to_string(),
        version: entry.version.clone(),
        sha256: entry.sha256,
        git_ref: entry.git_ref,
        slices,
        started_by: actor.to_string(),
        started_at: now.to_string(),
    };
    store
        .begin_load(&load)
        .await
        .map_err(|_| "the database is unavailable".to_string())?;
    Ok(LoadStarted {
        load_id: load.load_id,
        file: load.name,
        version: load.version,
        slices: load.slices.len(),
    })
}

/// Loads slice `index` of a running load into staging. Repeating a slice replaces it.
pub async fn load_slice_with_keys<S: Store, R: Source>(
    load_id: &str,
    index: u32,
    store: &S,
    source: &R,
    keys: &[&str],
) -> Result<usize, (u16, String)> {
    let (load, file, bytes, _) = running(load_id, store, source, keys).await?;
    let slice = load
        .slices
        .get(index as usize)
        .ok_or((400, "no such part of the file".to_string()))?;
    let rows = extract_slice(file, &bytes, slice).map_err(|e| {
        (
            502,
            format!("{} doesn't fit the data schema: {e}", file.file_name()),
        )
    })?;
    store
        .stage_slice(&load, index, &rows)
        .await
        .map_err(|_| (500, "couldn't save this part; try again".to_string()))?;
    Ok(rows.len())
}

/// Swaps a fully staged load in for the dataset's current rows, in one batch.
pub async fn finish_load_with_keys<S: Store, R: Source>(
    load_id: &str,
    store: &S,
    source: &R,
    keys: &[&str],
    actor: &str,
    now: &str,
) -> Result<SnapshotFile, (u16, String)> {
    let (load, file, bytes, manifest_sha256) = running(load_id, store, source, keys).await?;
    let name = file.file_name();
    let done = store
        .slices_done(load_id)
        .await
        .map_err(|_| (500, "the database is unavailable".to_string()))?;
    if done as usize != load.slices.len() {
        return Err((
            409,
            format!("not every part of {name} was loaded; start again"),
        ));
    }
    let newer = not_older(store, file, &load.version)
        .await
        .map_err(|e| (502, e))?;
    let release = ReleaseClaim {
        manifest_sha256,
        date: now.get(..10).unwrap_or(now).replace('-', "."),
        newer,
    };
    let json = crate::data::stored_json(file, &bytes)
        .map_err(|e| (502, format!("{name} isn't readable: {e}")))?;
    let snapshot = SnapshotFile {
        name: load.name.clone(),
        version: load.version.clone(),
        sha256: load.sha256.clone(),
        git_ref: load.git_ref.clone(),
        item_count: load.slices.iter().map(|s| s.entries.len() as u32).sum(),
        imported_at: now.to_string(),
        imported_by: actor.to_string(),
    };
    store
        .finish_load(&load, &snapshot, json.as_deref(), &release, actor, now)
        .await
        .map_err(|e| match e {
            StoreError::NotFound => (409, NOT_RUNNING.to_string()),
            _ => (
                500,
                "couldn't save the data; the previous version is still loaded".to_string(),
            ),
        })?;
    Ok(snapshot)
}

async fn load_begin<S: Store, R: Source>(
    body: &[u8],
    by: &Principal,
    store: &S,
    source: &R,
    today: &str,
) -> ApiResponse {
    let body: BeginBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(file) = DataFile::parse_name(&body.file) else {
        return error(400, "unknown data file");
    };
    match begin_load(file, store, source, &by.email, today).await {
        Ok(started) => ApiResponse {
            status: 200,
            body: json!(started),
        },
        Err(message) => error(502, &message),
    }
}

async fn load_slice<S: Store, R: Source>(body: &[u8], store: &S, source: &R) -> ApiResponse {
    let body: SliceBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    match load_slice_with_keys(&body.load_id, body.slice, store, source, TRUSTED_KEYS).await {
        Ok(rows) => ApiResponse {
            status: 200,
            body: json!({ "load_id": body.load_id, "slice": body.slice, "rows": rows }),
        },
        Err((status, message)) => error(status, &message),
    }
}

async fn load_finish<S: Store, R: Source>(
    body: &[u8],
    by: &Principal,
    store: &S,
    source: &R,
    today: &str,
) -> ApiResponse {
    let body: FinishBody = match parse(body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    match finish_load_with_keys(&body.load_id, store, source, TRUSTED_KEYS, &by.email, today).await
    {
        Ok(snapshot) => ApiResponse {
            status: 200,
            body: json!(snapshot),
        },
        Err((status, message)) => error(status, &message),
    }
}
