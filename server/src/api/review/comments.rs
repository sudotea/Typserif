use std::collections::HashSet;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use super::targets::{find_review, hidden_review, FilePositions, FoundReview};
use super::{anchored_text, Located, StatusQuery, READING, REVIEWING};
use crate::accounts::client_info::ClientInfo;
use crate::api::access::{self, Needed};
use crate::api::authentication::{authenticate_any, authenticate_write, ApiCaller};
use crate::api::read::database_error;
use crate::api::text::item::TextItem;
use crate::api::text::place::Place;
use crate::drive::comments::{self, CommentView, CreateCommentRequest, UpdateCommentRequest};
use crate::drive::review_target::ReviewKind;
use crate::drive::reviewer::Reviewer;
use crate::realtime::review_signal::review_changed;
use crate::realtime::text_positions::TextPositions;
use crate::AppState;

#[derive(Deserialize)]
pub struct NewComment {
    #[serde(flatten)]
    place: Place,
    content: String,
}

#[derive(Deserialize)]
pub struct NewReply {
    content: String,
}

#[derive(Deserialize)]
pub struct CommentChange {
    content: Option<String>,
    resolved: Option<bool>,
}

fn with_status(comments: Vec<CommentView>, status: Option<&str>) -> Result<Vec<CommentView>, Response> {
    let resolved = match status {
        None | Some("") => return Ok(comments),
        Some("open") => false,
        Some("resolved") => true,
        Some(_) => return Err((StatusCode::BAD_REQUEST, "Status must be open or resolved").into_response()),
    };
    let threads: HashSet<String> = comments
        .iter()
        .filter(|comment| comment.parent_id.is_none() && comment.resolved == resolved)
        .map(|comment| comment.id.clone())
        .collect();
    Ok(comments.into_iter().filter(|comment| threads.contains(comment.parent_id.as_ref().unwrap_or(&comment.id))).collect())
}

fn anchors_of(comment: &CommentView) -> Option<(&str, &str)> {
    Some((comment.anchor_start.as_deref()?, comment.anchor_end.as_deref()?))
}

pub async fn list_document_comments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(document_id): Path<String>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<Vec<Located<CommentView>>>, Response> {
    let caller = authenticate_any(&state, &headers, READING).await?;
    let item = TextItem::document(&state, &caller, &document_id, Needed::View).await?;
    let found = with_status(comments::document_comments(&state, &document_id).await.map_err(database_error)?, query.status.as_deref())?;
    let positions = TextPositions::new(&item.current_state(&state).await);
    let located = found.into_iter().map(|comment| {
        let position = anchors_of(&comment).and_then(|(start, end)| positions.resolve(start, end));
        Located::new(comment, position)
    });
    Ok(Json(located.collect()))
}

pub async fn list_project_comments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<Vec<Located<CommentView>>>, Response> {
    let caller = authenticate_any(&state, &headers, READING).await?;
    access::project(&state, &caller, &project_id, Needed::View).await?;
    let found = with_status(comments::project_comments(&state, &project_id).await.map_err(database_error)?, query.status.as_deref())?;
    let file_ids = found.iter().map(|comment| comment.target.id().to_string()).collect();
    let positions = FilePositions::load(&state, &caller, &project_id, file_ids).await;
    let located = found.into_iter().map(|comment| {
        let position = anchors_of(&comment).and_then(|(start, end)| positions.resolve(&comment.target, start, end));
        Located::new(comment, position)
    });
    Ok(Json(located.collect()))
}

async fn create(state: &AppState, caller: &ApiCaller, client: &ClientInfo, item: &TextItem, request: CreateCommentRequest) -> Result<(StatusCode, Json<CommentView>), Response> {
    let created = comments::create_comment(state, item.target.clone(), &Reviewer::Account(caller.user_id.clone()), Some(&caller.key_name), request)
        .await
        .map_err(IntoResponse::into_response)?;
    review_changed(state, &item.room_id, item.project_id.as_deref()).await;
    caller.record(state, client, "api_key.comment_create", &created.id).await;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn add(state: &AppState, caller: &ApiCaller, client: &ClientInfo, item: &TextItem, payload: NewComment) -> Result<(StatusCode, Json<CommentView>), Response> {
    let anchored = anchored_text(state, item, &payload.place).await?;
    let (anchor_start, anchor_end, quoted_text) = match anchored {
        Some(anchored) => (Some(anchored.anchors.start), Some(anchored.anchors.end), Some(anchored.text)),
        None => (None, None, None),
    };
    create(state, caller, client, item, CreateCommentRequest { content: payload.content, parent_id: None, anchor_start, anchor_end, quoted_text, guest_name: None }).await
}

pub async fn add_document_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(document_id): Path<String>,
    Json(payload): Json<NewComment>,
) -> Result<(StatusCode, Json<CommentView>), Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let item = TextItem::document(&state, &caller, &document_id, Needed::Comment).await?;
    add(&state, &caller, &client, &item, payload).await
}

pub async fn add_file_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path((project_id, file_id)): Path<(String, String)>,
    Json(payload): Json<NewComment>,
) -> Result<(StatusCode, Json<CommentView>), Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let item = TextItem::project_file(&state, &caller, &project_id, &file_id, Needed::Comment).await?;
    add(&state, &caller, &client, &item, payload).await
}

async fn find_comment(state: &AppState, caller: &ApiCaller, comment_id: &str) -> Result<(FoundReview, TextItem), Response> {
    let found = find_review(state, comment_id, ReviewKind::comments_table, "Comment").await?;
    let item = TextItem::of_target(state, caller, &found.target, Needed::Comment).await.map_err(|response| hidden_review(response, "Comment"))?;
    Ok((found, item))
}

pub async fn add_reply(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(comment_id): Path<String>,
    Json(payload): Json<NewReply>,
) -> Result<(StatusCode, Json<CommentView>), Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let (_, item) = find_comment(&state, &caller, &comment_id).await?;
    let request = CreateCommentRequest { content: payload.content, parent_id: Some(comment_id), anchor_start: None, anchor_end: None, quoted_text: None, guest_name: None };
    create(&state, &caller, &client, &item, request).await
}

pub async fn change(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(comment_id): Path<String>,
    Json(payload): Json<CommentChange>,
) -> Result<Json<CommentView>, Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let (found, item) = find_comment(&state, &caller, &comment_id).await?;
    let request = UpdateCommentRequest { content: payload.content, resolved: payload.resolved, assigned_to: None };
    let changed = comments::change_comment(&state, found.kind, &comment_id, &Reviewer::Account(caller.user_id.clone()), request)
        .await
        .map_err(IntoResponse::into_response)?;
    review_changed(&state, &item.room_id, item.project_id.as_deref()).await;
    caller.record(&state, &client, "api_key.comment_change", &comment_id).await;
    Ok(Json(changed))
}

pub async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: ClientInfo,
    Path(comment_id): Path<String>,
) -> Result<StatusCode, Response> {
    let caller = authenticate_write(&state, &headers, REVIEWING).await?;
    let (found, item) = find_comment(&state, &caller, &comment_id).await?;
    if found.author_id != caller.user_id {
        return Err((StatusCode::FORBIDDEN, "Only your own comments can be deleted through the API").into_response());
    }
    let status = comments::remove_comment(&state, found.kind, &comment_id, &Reviewer::Account(caller.user_id.clone())).await.map_err(IntoResponse::into_response)?;
    review_changed(&state, &item.room_id, item.project_id.as_deref()).await;
    caller.record(&state, &client, "api_key.comment_delete", &comment_id).await;
    Ok(status)
}
