use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::cookie::SignedCookieJar;
use crate::accounts::client_info::ClientInfo;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::{sql_owned, timestamp_now};
use crate::drive::people::{load_people, PersonSummary};
use crate::drive::review_target::{check_anchors, reviewer_access, ReviewKind, ReviewTarget};
use crate::drive::reviewer::{guest_person, is_guest_author, Reviewer};
use crate::sharing::access;
use crate::AppState;

type ApiError = (StatusCode, String);

const MAX_TEXT_LENGTH: usize = 20_000;
pub const PENDING: &str = "pending";
pub const ACCEPTED: &str = "accepted";
pub const REJECTED: &str = "rejected";
pub const WITHDRAWN: &str = "withdrawn";

#[derive(Serialize)]
pub struct SuggestionView {
    pub id: String,
    #[serde(flatten)]
    pub target: ReviewTarget,
    pub user_id: String,
    pub author: Option<PersonSummary>,
    pub anchor_start: String,
    pub anchor_end: String,
    pub original_text: String,
    pub replacement_text: String,
    pub note: Option<String>,
    pub status: String,
    pub resolved_by: Option<PersonSummary>,
    pub resolved_at: Option<String>,
    pub created_at: String,
    pub via_key: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateSuggestionRequest {
    pub anchor_start: String,
    pub anchor_end: String,
    pub original_text: String,
    pub replacement_text: String,
    pub note: Option<String>,
    pub guest_name: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateSuggestionRequest {
    pub status: Option<String>,
    pub content: Option<SuggestionContent>,
    pub expected_replacement_text: Option<String>,
}

#[derive(Deserialize)]
pub struct SuggestionContent {
    pub anchor_start: String,
    pub anchor_end: String,
    pub original_text: String,
    pub replacement_text: String,
}

type SuggestionRow = (String, String, String, String, String, String, String, Option<String>, String, Option<String>, Option<String>, String, Option<String>, Option<String>, Option<String>);

fn select_suggestions(kind: ReviewKind) -> String {
    format!(
        "SELECT id, {}, user_id, anchor_start, anchor_end, original_text, replacement_text, note, status, resolved_by, resolved_at, created_at, via_key, guest_id, guest_name FROM {}",
        kind.target_column(),
        kind.suggestions_table()
    )
}

fn internal_error(error: sqlx::Error) -> ApiError {
    crate::http::server_errors::hidden(error)
}

fn not_found() -> ApiError {
    (StatusCode::NOT_FOUND, "Suggestion not found".to_string())
}

async fn to_views(state: &AppState, kind: ReviewKind, rows: Vec<SuggestionRow>) -> Vec<SuggestionView> {
    let mut ids: Vec<String> = rows.iter().map(|row| row.2.clone()).collect();
    ids.extend(rows.iter().filter_map(|row| row.9.clone()));
    let directory = load_people(state, &ids).await;
    rows.into_iter()
        .map(|(id, target_id, user_id, anchor_start, anchor_end, original_text, replacement_text, note, status, resolved_by, resolved_at, created_at, via_key, guest_id, guest_name)| {
            let guest = guest_id.map(|guest_id| guest_person(&guest_id, guest_name.as_deref()));
            SuggestionView {
                user_id: guest.as_ref().map_or_else(|| user_id.clone(), |person| person.id.clone()),
                author: guest.or_else(|| directory.get(&user_id).cloned()),
                resolved_by: resolved_by.and_then(|resolver_id| directory.get(&resolver_id).cloned()),
                target: ReviewTarget::new(kind, target_id),
                id,
                anchor_start,
                anchor_end,
                original_text,
                replacement_text,
                note,
                status,
                resolved_at,
                created_at,
                via_key,
            }
        })
        .collect()
}

pub async fn load_suggestion(state: &AppState, kind: ReviewKind, suggestion_id: &str) -> Result<SuggestionView, ApiError> {
    let row = sqlx::query_as::<_, SuggestionRow>(sql_owned(format!("{} WHERE id = $1", select_suggestions(kind))))
        .bind(suggestion_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal_error)?
        .ok_or_else(not_found)?;
    to_views(state, kind, vec![row]).await.pop().ok_or_else(not_found)
}

pub async fn document_suggestions(state: &AppState, document_id: &str) -> Result<Vec<SuggestionView>, sqlx::Error> {
    let kind = ReviewKind::Document;
    let rows = sqlx::query_as::<_, SuggestionRow>(sql_owned(format!("{} WHERE document_id = $1 ORDER BY created_at DESC", select_suggestions(kind))))
        .bind(document_id)
        .fetch_all(&state.db)
        .await?;
    Ok(to_views(state, kind, rows).await)
}

pub async fn project_suggestions(state: &AppState, project_id: &str) -> Result<Vec<SuggestionView>, sqlx::Error> {
    let kind = ReviewKind::ProjectFile;
    let statement = format!(
        "{} WHERE file_id IN (SELECT id FROM project_files WHERE project_id = $1) ORDER BY created_at DESC",
        select_suggestions(kind)
    );
    let rows = sqlx::query_as::<_, SuggestionRow>(sql_owned(statement))
        .bind(project_id)
        .fetch_all(&state.db)
        .await?;
    Ok(to_views(state, kind, rows).await)
}

fn validate_texts(original_text: &str, replacement_text: &str) -> Result<(), ApiError> {
    if original_text == replacement_text {
        return Err((StatusCode::BAD_REQUEST, "The suggestion does not change anything".to_string()));
    }
    if original_text.len() > MAX_TEXT_LENGTH || replacement_text.len() > MAX_TEXT_LENGTH {
        return Err((StatusCode::BAD_REQUEST, "The suggestion is too long".to_string()));
    }
    Ok(())
}

pub async fn create_suggestion_for(state: &AppState, target: ReviewTarget, reviewer: &Reviewer, via_key: Option<&str>, payload: CreateSuggestionRequest) -> Result<SuggestionView, ApiError> {
    let review = reviewer_access(state, &target, reviewer).await?;
    if !review.role.can_suggest() {
        return Err((StatusCode::FORBIDDEN, "You cannot suggest changes here".to_string()));
    }
    validate_texts(&payload.original_text, &payload.replacement_text)?;
    check_anchors(&[&payload.anchor_start, &payload.anchor_end])?;

    let kind = target.kind();
    let suggestion_id = Uuid::new_v4().to_string();
    let note = payload.note.map(|note| note.trim().to_string()).filter(|note| !note.is_empty() && !reviewer.is_guest());
    let statement = format!(
        "INSERT INTO {} (id, {}, user_id, anchor_start, anchor_end, original_text, replacement_text, note, status, created_at, via_key, guest_id, guest_name) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        kind.suggestions_table(),
        kind.target_column()
    );
    sqlx::query(sql_owned(statement))
        .bind(&suggestion_id)
        .bind(target.id())
        .bind(reviewer.account_id().unwrap_or(review.owner_id))
        .bind(&payload.anchor_start)
        .bind(&payload.anchor_end)
        .bind(&payload.original_text)
        .bind(&payload.replacement_text)
        .bind(note)
        .bind(PENDING)
        .bind(chrono::Utc::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string())
        .bind(via_key)
        .bind(reviewer.guest_id())
        .bind(reviewer.guest_name(payload.guest_name.as_deref()))
        .execute(&state.db)
        .await
        .map_err(internal_error)?;

    load_suggestion(state, kind, &suggestion_id).await
}

async fn replace_content(state: &AppState, kind: ReviewKind, suggestion: &SuggestionView, reviewer: &Reviewer, content: SuggestionContent) -> Result<(), ApiError> {
    if suggestion.user_id != reviewer.author_id() {
        return Err((StatusCode::FORBIDDEN, "Only the author can change a suggestion".to_string()));
    }
    validate_texts(&content.original_text, &content.replacement_text)?;
    check_anchors(&[&content.anchor_start, &content.anchor_end])?;

    let statement = format!(
        "UPDATE {} SET anchor_start = $1, anchor_end = $2, original_text = $3, replacement_text = $4 WHERE id = $5 AND status = $6",
        kind.suggestions_table()
    );
    let result = sqlx::query(sql_owned(statement))
        .bind(&content.anchor_start)
        .bind(&content.anchor_end)
        .bind(&content.original_text)
        .bind(&content.replacement_text)
        .bind(&suggestion.id)
        .bind(PENDING)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;
    if result.rows_affected() == 0 {
        return Err(already_handled());
    }
    Ok(())
}

fn already_handled() -> ApiError {
    (StatusCode::CONFLICT, "This suggestion was already handled".to_string())
}

fn changed_since_loaded() -> ApiError {
    (StatusCode::CONFLICT, "The suggestion changed since you loaded it".to_string())
}

async fn set_status(state: &AppState, kind: ReviewKind, suggestion_id: &str, reviewer: &Reviewer, status: &str, expected_replacement: Option<&str>) -> Result<(), ApiError> {
    let mut statement = format!(
        "UPDATE {} SET status = $1, resolved_by = $2, resolved_at = $3 WHERE id = $4 AND status = $5",
        kind.suggestions_table()
    );
    if expected_replacement.is_some() {
        statement.push_str(" AND replacement_text = $6");
    }
    let mut query = sqlx::query(sql_owned(statement))
        .bind(status)
        .bind(reviewer.account_id())
        .bind(timestamp_now())
        .bind(suggestion_id)
        .bind(PENDING);
    if let Some(expected) = expected_replacement {
        query = query.bind(expected);
    }
    let result = query.execute(&state.db).await.map_err(internal_error)?;
    if result.rows_affected() > 0 {
        return Ok(());
    }
    let latest = load_suggestion(state, kind, suggestion_id).await?;
    Err(if latest.status == PENDING { changed_since_loaded() } else { already_handled() })
}

pub async fn reopen(state: &AppState, kind: ReviewKind, suggestion_id: &str) -> Result<(), ApiError> {
    let statement = format!(
        "UPDATE {} SET status = $1, resolved_by = NULL, resolved_at = NULL WHERE id = $2 AND status = $3",
        kind.suggestions_table()
    );
    sqlx::query(sql_owned(statement))
        .bind(PENDING)
        .bind(suggestion_id)
        .bind(ACCEPTED)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;
    Ok(())
}

pub async fn change_suggestion(state: &AppState, kind: ReviewKind, suggestion_id: &str, reviewer: &Reviewer, payload: UpdateSuggestionRequest) -> Result<SuggestionView, ApiError> {
    let suggestion = load_suggestion(state, kind, suggestion_id).await?;
    let review = reviewer_access(state, &suggestion.target, reviewer).await?;

    if suggestion.status != PENDING {
        return Err(already_handled());
    }

    if let Some(content) = payload.content {
        replace_content(state, kind, &suggestion, reviewer, content).await?;
    }

    let Some(status) = payload.status else {
        return load_suggestion(state, kind, suggestion_id).await;
    };

    let allowed = match status.as_str() {
        ACCEPTED | REJECTED => review.role.can_edit(),
        WITHDRAWN => suggestion.user_id == reviewer.author_id(),
        _ => return Err((StatusCode::BAD_REQUEST, "Status must be accepted, rejected or withdrawn".to_string())),
    };
    if !allowed {
        return Err(access::forbidden());
    }

    let expected_replacement = payload.expected_replacement_text.as_deref().filter(|_| status == ACCEPTED);
    set_status(state, kind, suggestion_id, reviewer, &status, expected_replacement).await?;

    if status == ACCEPTED {
        let editor_id = if is_guest_author(&suggestion.user_id) { reviewer.account_id() } else { Some(suggestion.user_id) };
        if let Some(editor_id) = editor_id {
            crate::drive::activity::note_live_edit(&review.live_room, &editor_id);
        }
    }

    load_suggestion(state, kind, suggestion_id).await
}

pub async fn list_suggestions(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    reviewer: Reviewer,
) -> Result<Json<Vec<SuggestionView>>, ApiError> {
    reviewer_access(&state, &ReviewTarget::Document { document_id: document_id.clone() }, &reviewer).await?;
    Ok(Json(document_suggestions(&state, &document_id).await.map_err(internal_error)?))
}

pub async fn create_suggestion(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    reviewer: Reviewer,
    client: ClientInfo,
    jar: SignedCookieJar,
    Json(payload): Json<CreateSuggestionRequest>,
) -> Result<(SignedCookieJar, Json<SuggestionView>), ApiError> {
    let target = ReviewTarget::Document { document_id };
    let jar = reviewer.admit(&client, jar)?;
    Ok((jar, Json(create_suggestion_for(&state, target, &reviewer, None, payload).await?)))
}

pub async fn update_suggestion(
    State(state): State<AppState>,
    Path(suggestion_id): Path<String>,
    reviewer: Reviewer,
    Json(payload): Json<UpdateSuggestionRequest>,
) -> Result<Json<SuggestionView>, ApiError> {
    Ok(Json(change_suggestion(&state, ReviewKind::Document, &suggestion_id, &reviewer, payload).await?))
}
