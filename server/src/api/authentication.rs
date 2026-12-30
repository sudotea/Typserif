use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::FromRow;

use crate::accounts::client_info::ClientInfo;
use crate::api::key_items::{self, ItemLimits};
use crate::api::keys::hash_key;
use crate::api::permissions;
use crate::db::sql;
use crate::drive::documents::versions::VersionAuthor;
use crate::AppState;

const RATE_WINDOW_SECONDS: u64 = 60;
const WORKSPACE_HEADER: &str = "x-workspace";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiScope {
    Render,
    Read,
    Review,
    Edit,
    Git,
}

impl ApiScope {
    pub const ALL: [ApiScope; 5] = [ApiScope::Render, ApiScope::Read, ApiScope::Review, ApiScope::Edit, ApiScope::Git];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Render => "render",
            Self::Read => "read",
            Self::Review => "review",
            Self::Edit => "edit",
            Self::Git => "git",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == value.trim())
    }
}

pub fn scopes_from_text(text: &str) -> Vec<ApiScope> {
    text.split(',').filter_map(ApiScope::parse).collect()
}

pub struct ApiCaller {
    pub key_id: String,
    pub key_name: String,
    pub user_id: String,
    pub account_id: String,
    pub scopes: Vec<ApiScope>,
    pub include_shared: bool,
    pub items: Option<ItemLimits>,
}

#[derive(FromRow)]
struct KeyRow {
    id: String,
    name: String,
    user_id: String,
    scopes: String,
    expires_at: Option<String>,
    rate_limit: i64,
    include_shared: i64,
    limited_items: i64,
}

impl ApiCaller {
    pub fn version_author(&self) -> VersionAuthor<'_> {
        VersionAuthor::key(&self.user_id, &self.key_name)
    }

    pub fn may_use_document(&self, document_id: &str, folder_id: Option<&str>) -> bool {
        self.items.as_ref().is_none_or(|items| items.document(document_id, folder_id))
    }

    pub fn may_use_project(&self, project_id: &str, folder_id: Option<&str>) -> bool {
        self.items.as_ref().is_none_or(|items| items.project(project_id, folder_id))
    }

    pub fn may_use_folder(&self, folder_id: Option<&str>) -> bool {
        self.items.as_ref().is_none_or(|items| items.folder(folder_id))
    }

    pub fn may_use_file(&self, document_id: Option<&str>, folder_id: Option<&str>) -> bool {
        self.items.as_ref().is_none_or(|items| items.file(document_id, folder_id))
    }

    pub async fn record(&self, state: &AppState, client: &ClientInfo, action: &str, target: &str) {
        let details = format!("API key {}", self.key_name);
        crate::admin::audit::record(state, &self.user_id, client, action, target, &details).await;
    }
}

fn reject(status: StatusCode, message: &str) -> Response {
    (status, message.to_string()).into_response()
}

fn lookup_failed(error: sqlx::Error) -> Response {
    tracing::error!("API key lookup failed: {error}");
    reject(StatusCode::INTERNAL_SERVER_ERROR, crate::http::server_errors::GENERIC_MESSAGE)
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get("Authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

pub fn effective_rate_limit(key_rate_limit: i64, account_rate_limit: i64) -> i64 {
    if key_rate_limit > 0 { key_rate_limit.min(account_rate_limit) } else { account_rate_limit }
}

async fn within_rate_limit(state: &AppState, key_id: &str, rate_limit: i64) -> bool {
    let mut limiter = state.rate_limiter.lock().await;
    let now = std::time::Instant::now();
    let window = std::time::Duration::from_secs(RATE_WINDOW_SECONDS);
    let entry = limiter.entry(key_id.to_string()).or_insert((0u32, now));
    if now.duration_since(entry.1) > window {
        *entry = (1, now);
        true
    } else if (entry.0 as i64) < rate_limit {
        entry.0 += 1;
        true
    } else {
        false
    }
}

fn requested_workspace(headers: &HeaderMap) -> Option<String> {
    headers
        .get(WORKSPACE_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value != "personal")
}

async fn acting_account(state: &AppState, headers: &HeaderMap, user_id: &str) -> Result<String, Response> {
    let Some(team_id) = requested_workspace(headers) else {
        return Ok(user_id.to_string());
    };
    if !crate::teams::policy::load_policy(state).await.enabled {
        return Err(reject(StatusCode::FORBIDDEN, "Team spaces are turned off on this server"));
    }
    if crate::teams::membership(state, &team_id, user_id).await.is_none() {
        return Err(reject(StatusCode::FORBIDDEN, "You are not a member of this team"));
    }
    Ok(team_id)
}

fn check_scope(accepted: &[ApiScope], granted: &[ApiScope], usable: &[ApiScope]) -> Result<(), Response> {
    if accepted.iter().any(|scope| usable.contains(scope)) {
        return Ok(());
    }
    let names = accepted.iter().map(|scope| format!("'{}'", scope.as_str())).collect::<Vec<_>>().join(" or ");
    if accepted.iter().any(|scope| granted.contains(scope)) {
        return Err(reject(StatusCode::FORBIDDEN, &format!("The {names} scope is turned off on this server")));
    }
    Err(reject(StatusCode::FORBIDDEN, &format!("This API key does not have the {names} scope")))
}

pub async fn authenticate(state: &AppState, headers: &HeaderMap, scope: ApiScope) -> Result<ApiCaller, Response> {
    authenticate_any(state, headers, &[scope]).await
}

pub async fn authenticate_write(state: &AppState, headers: &HeaderMap, accepted: &[ApiScope]) -> Result<ApiCaller, Response> {
    let caller = authenticate_any(state, headers, accepted).await?;
    let write_rate_limit = permissions::load(state).await.write_rate_limit;
    if !within_rate_limit(state, &format!("write:{}", caller.key_id), write_rate_limit).await {
        return Err(reject(StatusCode::TOO_MANY_REQUESTS, "Too many changes with this API key. Wait a minute and try again."));
    }
    Ok(caller)
}

fn presented_key(headers: &HeaderMap) -> Result<String, Response> {
    bearer_token(headers).map(|token| hash_key(&token)).ok_or_else(|| {
        reject(StatusCode::UNAUTHORIZED, "Missing or invalid Authorization header. Use: Authorization: Bearer <api-key>")
    })
}

pub async fn identify_key(state: &AppState, headers: &HeaderMap) -> Result<(String, String), Response> {
    sqlx::query_as::<_, (String, String)>(sql("SELECT id, user_id FROM api_keys WHERE key_hash = $1"))
        .bind(presented_key(headers)?)
        .fetch_optional(&state.db)
        .await
        .map_err(lookup_failed)?
        .ok_or_else(|| reject(StatusCode::UNAUTHORIZED, "Invalid API key"))
}

pub async fn authenticate_any(state: &AppState, headers: &HeaderMap, accepted: &[ApiScope]) -> Result<ApiCaller, Response> {
    let row = sqlx::query_as::<_, KeyRow>(sql(
        "SELECT id, name, user_id, scopes, expires_at, rate_limit, include_shared, limited_items FROM api_keys WHERE key_hash = $1",
    ))
    .bind(presented_key(headers)?)
    .fetch_optional(&state.db)
    .await
    .map_err(lookup_failed)?;

    let Some(KeyRow { id: key_id, name: key_name, user_id, scopes, expires_at, rate_limit: key_rate_limit, include_shared, limited_items }) = row else {
        return Err(reject(StatusCode::UNAUTHORIZED, "Invalid API key"));
    };

    if expires_at.is_some_and(|expiry| expiry <= crate::db::timestamp_now()) {
        return Err(reject(StatusCode::UNAUTHORIZED, "This API key has expired"));
    }
    let granted = scopes_from_text(&scopes);
    let permissions = permissions::for_user(state, &user_id).await.map_err(lookup_failed)?;
    let usable: Vec<ApiScope> = granted.iter().copied().filter(|scope| permissions.allows(*scope)).collect();
    check_scope(accepted, &granted, &usable)?;

    let limits = crate::api::limits::effective_limits(state, &user_id).await;
    if !limits.api_enabled {
        return Err(reject(StatusCode::FORBIDDEN, "API access is disabled for this account"));
    }
    if limits.daily_quota > 0 && crate::api::limits::requests_today(state, &user_id).await + crate::api::usage_buffer::pending_today(&user_id) >= limits.daily_quota {
        return Err(reject(StatusCode::TOO_MANY_REQUESTS, "Daily request quota reached for this account."));
    }

    let key_limited = key_rate_limit > 0 && !within_rate_limit(state, &format!("key:{key_id}"), key_rate_limit).await;
    if key_limited || !within_rate_limit(state, &format!("account:{user_id}"), limits.rate_limit).await {
        return Err(reject(StatusCode::TOO_MANY_REQUESTS, "Rate limit exceeded. Max requests per minute reached."));
    }

    let account_id = acting_account(state, headers, &user_id).await?;
    let items = if limited_items != 0 { Some(key_items::load(state, &key_id).await.map_err(lookup_failed)?) } else { None };
    let include_shared = include_shared != 0 && permissions.allow_shared && account_id == user_id;
    crate::api::usage_buffer::note(&key_id, &user_id);
    Ok(ApiCaller { key_id, key_name, user_id, account_id, scopes: usable, include_shared, items })
}

#[cfg(test)]
mod tests {
    use super::{check_scope, scopes_from_text, ApiScope};

    #[test]
    fn scopes_are_read_from_text() {
        assert_eq!(scopes_from_text("render,review,unknown,edit"), vec![ApiScope::Render, ApiScope::Review, ApiScope::Edit]);
    }

    #[test]
    fn a_key_needs_a_scope_that_is_turned_on() {
        let granted = [ApiScope::Read, ApiScope::Edit];
        assert!(check_scope(&[ApiScope::Edit], &granted, &granted).is_ok());
        assert!(check_scope(&[ApiScope::Edit], &granted, &[ApiScope::Read]).is_err());
        assert!(check_scope(&[ApiScope::Review], &granted, &granted).is_err());
        assert!(check_scope(&[ApiScope::Read, ApiScope::Review], &granted, &granted).is_ok());
    }
}
