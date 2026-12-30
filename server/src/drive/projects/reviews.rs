use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::cookie::SignedCookieJar;

use crate::accounts::client_info::ClientInfo;
use crate::drive::comments::{self, CommentView, CreateCommentRequest, UpdateCommentRequest};
use crate::drive::review_target::{project_file_target, require_project_reviewer, ReviewKind};
use crate::drive::reviewer::Reviewer;
use crate::drive::suggestions::{self, CreateSuggestionRequest, SuggestionView, UpdateSuggestionRequest};
use crate::AppState;

type ApiError = (StatusCode, String);

fn internal_error(error: sqlx::Error) -> ApiError {
    crate::http::server_errors::hidden(error)
}

pub async fn list_comments(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    reviewer: Reviewer,
) -> Result<Json<Vec<CommentView>>, ApiError> {
    require_project_reviewer(&state, &project_id, &reviewer).await?;
    Ok(Json(comments::project_comments(&state, &project_id).await.map_err(internal_error)?))
}

pub async fn add_comment(
    State(state): State<AppState>,
    Path((project_id, file_id)): Path<(String, String)>,
    reviewer: Reviewer,
    client: ClientInfo,
    jar: SignedCookieJar,
    Json(payload): Json<CreateCommentRequest>,
) -> Result<(SignedCookieJar, Json<CommentView>), ApiError> {
    let target = project_file_target(&state, &project_id, &file_id).await?;
    let jar = reviewer.admit(&client, jar)?;
    Ok((jar, Json(comments::create_comment(&state, target, &reviewer, None, payload).await?)))
}

pub async fn update_comment(
    State(state): State<AppState>,
    Path(comment_id): Path<String>,
    reviewer: Reviewer,
    Json(payload): Json<UpdateCommentRequest>,
) -> Result<Json<CommentView>, ApiError> {
    Ok(Json(comments::change_comment(&state, ReviewKind::ProjectFile, &comment_id, &reviewer, payload).await?))
}

pub async fn delete_comment(
    State(state): State<AppState>,
    Path(comment_id): Path<String>,
    reviewer: Reviewer,
) -> Result<StatusCode, ApiError> {
    comments::remove_comment(&state, ReviewKind::ProjectFile, &comment_id, &reviewer).await
}

pub async fn list_suggestions(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    reviewer: Reviewer,
) -> Result<Json<Vec<SuggestionView>>, ApiError> {
    require_project_reviewer(&state, &project_id, &reviewer).await?;
    Ok(Json(suggestions::project_suggestions(&state, &project_id).await.map_err(internal_error)?))
}

pub async fn create_suggestion(
    State(state): State<AppState>,
    Path((project_id, file_id)): Path<(String, String)>,
    reviewer: Reviewer,
    client: ClientInfo,
    jar: SignedCookieJar,
    Json(payload): Json<CreateSuggestionRequest>,
) -> Result<(SignedCookieJar, Json<SuggestionView>), ApiError> {
    let target = project_file_target(&state, &project_id, &file_id).await?;
    let jar = reviewer.admit(&client, jar)?;
    Ok((jar, Json(suggestions::create_suggestion_for(&state, target, &reviewer, None, payload).await?)))
}

pub async fn update_suggestion(
    State(state): State<AppState>,
    Path(suggestion_id): Path<String>,
    reviewer: Reviewer,
    Json(payload): Json<UpdateSuggestionRequest>,
) -> Result<Json<SuggestionView>, ApiError> {
    Ok(Json(suggestions::change_suggestion(&state, ReviewKind::ProjectFile, &suggestion_id, &reviewer, payload).await?))
}
