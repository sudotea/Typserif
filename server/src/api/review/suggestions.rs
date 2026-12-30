use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use super::targets::{find_review, hidden_review, FilePositions};
use super::{anchored_text, Located, StatusQuery, READING, REVIEWING};
use crate::accounts::client_info::ClientInfo;
use crate::api::access::{self, Needed};
use crate::api::authentication::{authenticate_any, authenticate_write, ApiCaller, ApiScope};
use crate::api::read::database_error;
use crate::api::text::edits::{plan_edits, TextEdit};
use crate::api::text::item::TextItem;
use crate::api::text::place::{OffsetUnit, Place};
use crate::api::text::with_unix_line_ends;
use crate::drive::review_target::ReviewKind;
use crate::drive::reviewer::Reviewer;
use crate::drive::suggestions::{self, CreateSuggestionRequest, SuggestionView, UpdateSuggestionRequest, ACCEPTED, PENDING, REJECTED, WITHDRAWN};
use crate::realtime::review_signal::review_changed;
use crate::realtime::text_positions::TextPositions;
use crate::AppState;

#[derive(Deserialize)]
pub struct NewSuggestion {
    #[serde(flatten)]
    place: Place,
    replacement: String,
    note: Option<String>,
}

#[derive(Deserialize)]
pub struct SuggestionChange {
    status: String,
}

fn with_status(suggestions: Vec<SuggestionView>, status: Option<&str>) -> Result<Vec<SuggestionView>, Response> {
    match status {
        None | Some("") => Ok(suggestions),
        Some(wanted) if [PENDING, ACCEPTED, REJECTED, WITHDRAWN].contains(&wanted) => {
            Ok(suggestions.into_iter().filter(|suggestion| suggestion.status == wanted).collect())
        }
        Some(_) => Err((StatusCode::BAD_REQUEST, "Status must be pending, accepted, rejected or withdrawn").into_response()),
    }
}

pub async fn list_document_suggestions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(document_id): Path<String>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<Vec<Located<SuggestionView>>>, Response> {
    let caller = authenticate_any(&state, &headers, READING).await?;
    let item = TextItem::document(&state, &caller, &document_id, Needed::View).await?;
    let found = with_status(suggestions::document_suggestions(&state, &document_id).await.map_err(database_error)?, query.status.as_deref())?;
    let positions = TextPositions::new(&item.current_state(&state).await);
    let located = found.into_iter().map(|suggestion| {
        let position = positions.resolve(&suggestion.anchor_start, &suggestion.anchor_end);
        Located::new(suggestion, position)
    });
    Ok(Json(located.collect()))
}

pub async fn list_project_suggestions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<Vec<Located<SuggestionView>>>, Response> {
    let caller = authenticate_any(&state, &headers, READING).await?;
    access::project(&state, &caller, &project_id, Needed::View).await?;
    let found = with_status(suggestions::project_suggestions(&state, &project_id).await.map_err(database_error)?, query.status.as_deref())?;
    let file_ids = found.iter().map(|suggestion| suggestion.target.id().to_string()).collect();
    let positions = FilePositions::load(&state, &caller, &project_id, file_ids).await;
    let located = found.into_iter().map(|suggestion| {
        let position = positions.resolve(&suggestion.target, &suggestion.anchor_start, &suggestion.anchor_end);
        Located::new(suggestion, position)
    });
    Ok(Json(located.collect()))
}

async fn add(state: &AppState, caller: &ApiCaller, client: &ClientInfo, item: &TextItem, payload: NewSuggestion) -> Result<(StatusCode, Json<SuggestionView>), Response> {
    let anchored = anchored_text(state, item, &payload.place)
        .await?
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Send 'quote', or 'from', 'to' and 'expected', to say what to change").into_response())?;
    let request = CreateSuggestionRequest {
        anchor_start: anchored.anchors.start,
        anchor_end: anchored.anchors.end,
        original_text: anchored.text,
        replacement_text: with_unix_line_ends(&payload.replacement),
        note: payload.note,
        guest_name: None,
    };
    let created = suggestions::create_suggestion_for(state, item.target.clone(), &Reviewer::Account(caller.user_id.clone()), Some(&caller.key_name), request)
        .await
        .map_err(IntoResponse::into_response)?;
    review_changed(state, &item.room_id, item.project_id.as_deref()).await;
    caller.record(state, client, "api_key.suggestion_create", &created.id).await;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn add_document_suggestion(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(document_id): Path<String>,
    Json(payload): Json<NewSuggestion>,
) -> Result<(StatusCode, Json<SuggestionView>), Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let item = TextItem::document(&state, &caller, &document_id, Needed::Comment).await?;
    add(&state, &caller, &client, &item, payload).await
}

pub async fn add_file_suggestion(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path((project_id, file_id)): Path<(String, String)>,
    Json(payload): Json<NewSuggestion>,
) -> Result<(StatusCode, Json<SuggestionView>), Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let item = TextItem::project_file(&state, &caller, &project_id, &file_id, Needed::Comment).await?;
    add(&state, &caller, &client, &item, payload).await
}

async fn accepted_edit(state: &AppState, item: &TextItem, suggestion: &SuggestionView) -> Result<TextEdit, Response> {
    let positions = TextPositions::new(&item.current_state(state).await);
    let (from, to) = positions
        .resolve(&suggestion.anchor_start, &suggestion.anchor_end)
        .ok_or_else(|| (StatusCode::CONFLICT, "The suggested text is no longer in the document").into_response())?;
    Ok(TextEdit {
        from: from as usize,
        to: to as usize,
        expected: suggestion.original_text.clone(),
        insert: suggestion.replacement_text.clone(),
    })
}

async fn accept(state: &AppState, caller: &ApiCaller, item: &TextItem, kind: ReviewKind, suggestion_id: &str) -> Result<SuggestionView, Response> {
    let suggestion = suggestions::load_suggestion(state, kind, suggestion_id).await.map_err(IntoResponse::into_response)?;
    let edit = accepted_edit(state, item, &suggestion).await?;
    let max_bytes = crate::api::permissions::load(state).await.max_text_bytes as usize;
    let request = UpdateSuggestionRequest {
        status: Some(ACCEPTED.to_string()),
        content: None,
        expected_replacement_text: Some(suggestion.replacement_text.clone()),
    };
    let accepted = suggestions::change_suggestion(state, kind, suggestion_id, &Reviewer::Account(caller.user_id.clone()), request)
        .await
        .map_err(IntoResponse::into_response)?;
    let added_bytes = edit.insert.len().saturating_sub(edit.expected.len());
    let edits = [edit];
    let changed = item.change(state, caller, added_bytes, |text| plan_edits(text, &edits, OffsetUnit::Utf16, max_bytes)).await;
    if let Err(problem) = changed {
        suggestions::reopen(state, kind, suggestion_id).await.map_err(IntoResponse::into_response)?;
        return Err(problem);
    }
    Ok(accepted)
}

pub async fn change(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(suggestion_id): Path<String>,
    Json(payload): Json<SuggestionChange>,
) -> Result<Json<SuggestionView>, Response> {
    let (scope, needed) = match payload.status.as_str() {
        WITHDRAWN => (ApiScope::Review, Needed::Comment),
        ACCEPTED | REJECTED => (ApiScope::Edit, Needed::Edit),
        _ => return Err((StatusCode::BAD_REQUEST, "Status must be accepted, rejected or withdrawn").into_response()),
    };
    let caller = authenticate_write(&state, &headers, &[scope]).await?;
    let found = find_review(&state, &suggestion_id, ReviewKind::suggestions_table, "Suggestion").await?;
    let item = TextItem::of_target(&state, &caller, &found.target, needed).await.map_err(|response| hidden_review(response, "Suggestion"))?;
    let changed = if payload.status == ACCEPTED {
        accept(&state, &caller, &item, found.kind, &suggestion_id).await?
    } else {
        let request = UpdateSuggestionRequest { status: Some(payload.status.clone()), content: None, expected_replacement_text: None };
        suggestions::change_suggestion(&state, found.kind, &suggestion_id, &Reviewer::Account(caller.user_id.clone()), request)
            .await
            .map_err(IntoResponse::into_response)?
    };
    review_changed(&state, &item.room_id, item.project_id.as_deref()).await;
    caller.record(&state, &client, &format!("api_key.suggestion_{}", payload.status), &suggestion_id).await;
    Ok(Json(changed))
}
