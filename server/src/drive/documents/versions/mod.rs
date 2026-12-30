mod author;
mod history;
mod merge;
pub mod pages;
mod restore;
pub mod retention;

pub use author::{credits, VersionAuthor};
pub use history::{current_text, find_version, list_versions, save_when_leaving, split_ids, VersionView, KIND_AUTO, KIND_MANUAL, KIND_RESTORE};
pub use merge::{is_plain_auto_save, started_recently};
pub use restore::restore;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use crate::accounts::signed_in::SignedInUser;
use serde::{Deserialize, Serialize};

use crate::db::sql;
use crate::sharing::access;
use crate::AppState;
use history::{save_version, NewVersion};

type ApiError = (StatusCode, String);

#[derive(Deserialize)]
pub struct SaveVersionRequest {
    pub label: Option<String>,
}

#[derive(Deserialize)]
pub struct RenameVersionRequest {
    pub label: Option<String>,
}

#[derive(Serialize)]
pub struct SaveVersionResponse {
    pub created: bool,
    pub version: Option<VersionView>,
}

fn internal_error(error: sqlx::Error) -> ApiError {
    crate::http::server_errors::hidden(error)
}

pub fn clean_label(label: Option<String>) -> Option<String> {
    label.map(|label| label.trim().chars().take(120).collect::<String>()).filter(|label| !label.is_empty())
}

async fn require_editor(state: &AppState, document_id: &str, user_id: &str) -> Result<(), ApiError> {
    let (_, role) = access::document_role(state, document_id, &Some(user_id.to_string()))
        .await
        .ok_or((StatusCode::NOT_FOUND, "Document not found".to_string()))?;
    if role.can_edit() {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, "Only editors can use version history".to_string()))
    }
}

pub async fn get_versions(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    SignedInUser(user_id): SignedInUser,
) -> Result<Json<Vec<VersionView>>, ApiError> {
    require_editor(&state, &document_id, &user_id).await?;
    Ok(Json(list_versions(&state, &document_id).await.map_err(internal_error)?))
}

pub async fn create_version(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    SignedInUser(user_id): SignedInUser,
    Json(payload): Json<SaveVersionRequest>,
) -> Result<Json<SaveVersionResponse>, ApiError> {
    require_editor(&state, &document_id, &user_id).await?;
    Ok(Json(save_manual_version(&state, &document_id, VersionAuthor::person(&user_id), payload.label).await?))
}

pub async fn save_manual_version(state: &AppState, document_id: &str, author: VersionAuthor<'_>, label: Option<String>) -> Result<SaveVersionResponse, ApiError> {
    let content = history::current_snapshot(state, document_id)
        .await
        .ok_or((StatusCode::NOT_FOUND, "Document not found".to_string()))?;

    let label = clean_label(label);
    let new_version = NewVersion { document_id, author, content: &content, kind: KIND_MANUAL, label: label.as_deref() };
    let created_id = save_version(state, new_version).await.map_err(internal_error)?;

    let version = match &created_id {
        Some(version_id) => find_version(state, document_id, version_id).await.map_err(internal_error)?,
        None => None,
    };
    Ok(SaveVersionResponse { created: created_id.is_some(), version })
}

pub async fn rename_version(
    State(state): State<AppState>,
    Path((document_id, version_id)): Path<(String, String)>,
    SignedInUser(user_id): SignedInUser,
    Json(payload): Json<RenameVersionRequest>,
) -> Result<StatusCode, ApiError> {
    require_editor(&state, &document_id, &user_id).await?;
    let result = sqlx::query(sql("UPDATE document_versions SET label = $1 WHERE id = $2 AND document_id = $3"))
        .bind(clean_label(payload.label))
        .bind(&version_id)
        .bind(&document_id)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;
    if result.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, "Version not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn restore_version(
    State(state): State<AppState>,
    Path((document_id, version_id)): Path<(String, String)>,
    SignedInUser(user_id): SignedInUser,
) -> Result<StatusCode, ApiError> {
    require_editor(&state, &document_id, &user_id).await?;
    restore(&state, &document_id, &version_id, VersionAuthor::person(&user_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
