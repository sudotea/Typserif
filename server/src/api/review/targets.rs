use std::collections::HashMap;

use axum::http::StatusCode;
use axum::response::Response;

use crate::api::access::Needed;
use crate::api::authentication::ApiCaller;
use crate::api::read::{database_error, not_found};
use crate::api::text::item::TextItem;
use crate::db::sql_owned;
use crate::drive::review_target::{ReviewKind, ReviewTarget};
use crate::drive::reviewer::guest_author_id;
use crate::realtime::text_positions::TextPositions;
use crate::AppState;

pub struct FoundReview {
    pub kind: ReviewKind,
    pub target: ReviewTarget,
    pub author_id: String,
}

pub async fn find_review(state: &AppState, review_id: &str, table: fn(ReviewKind) -> &'static str, label: &str) -> Result<FoundReview, Response> {
    for kind in [ReviewKind::Document, ReviewKind::ProjectFile] {
        let statement = format!("SELECT {}, user_id, guest_id FROM {} WHERE id = $1", kind.target_column(), table(kind));
        let row = sqlx::query_as::<_, (String, String, Option<String>)>(sql_owned(statement))
            .bind(review_id)
            .fetch_optional(&state.db)
            .await
            .map_err(database_error)?;
        if let Some((target_id, user_id, guest_id)) = row {
            let author_id = guest_id.map_or(user_id, |guest_id| guest_author_id(&guest_id));
            return Ok(FoundReview { kind, target: ReviewTarget::new(kind, target_id), author_id });
        }
    }
    Err(not_found(label))
}

pub fn hidden_review(response: Response, label: &str) -> Response {
    if response.status() == StatusCode::NOT_FOUND { not_found(label) } else { response }
}

pub struct FilePositions(HashMap<String, TextPositions>);

impl FilePositions {
    pub async fn load(state: &AppState, caller: &ApiCaller, project_id: &str, mut file_ids: Vec<String>) -> Self {
        file_ids.sort();
        file_ids.dedup();
        let mut positions = HashMap::new();
        for file_id in file_ids {
            let Ok(item) = TextItem::project_file(state, caller, project_id, &file_id, Needed::View).await else {
                continue;
            };
            positions.insert(file_id, TextPositions::new(&item.current_state(state).await));
        }
        Self(positions)
    }

    pub fn resolve(&self, target: &ReviewTarget, start: &str, end: &str) -> Option<(u32, u32)> {
        self.0.get(target.id())?.resolve(start, end)
    }
}
