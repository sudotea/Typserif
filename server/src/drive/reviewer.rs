use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum_extra::extract::cookie::{Cookie, Key, SameSite, SignedCookieJar};
use uuid::Uuid;

use crate::accounts::client_info::ClientInfo;
use crate::accounts::signed_in::{is_desktop_route, SignedInUser};
use crate::drive::guest_limit;
use crate::drive::people::PersonSummary;
use crate::AppState;

type ApiError = (StatusCode, String);

pub const GUEST_COOKIE: &str = "typserif_guest";
const GUEST_COOKIE_DAYS: i64 = 365;
const GUEST_ID_PREFIX: &str = "guest:";
const MAX_GUEST_NAME_CHARACTERS: usize = 40;

pub enum Reviewer {
    Account(String),
    Guest(String),
}

impl Reviewer {
    pub fn is_guest(&self) -> bool {
        matches!(self, Self::Guest(_))
    }

    pub fn account_id(&self) -> Option<String> {
        match self {
            Self::Account(user_id) => Some(user_id.clone()),
            Self::Guest(_) => None,
        }
    }

    pub fn guest_id(&self) -> Option<String> {
        match self {
            Self::Account(_) => None,
            Self::Guest(guest_id) => Some(guest_id.clone()),
        }
    }

    pub fn author_id(&self) -> String {
        match self {
            Self::Account(user_id) => user_id.clone(),
            Self::Guest(guest_id) => guest_author_id(guest_id),
        }
    }

    pub fn guest_name(&self, typed_name: Option<&str>) -> Option<String> {
        if self.is_guest() { clean_guest_name(typed_name?) } else { None }
    }

    pub fn admit(&self, client: &ClientInfo, jar: SignedCookieJar) -> Result<SignedCookieJar, ApiError> {
        let Self::Guest(guest_id) = self else {
            return Ok(jar);
        };
        guest_limit::check(&client.ip_address)?;
        Ok(jar.add(guest_cookie(guest_id)))
    }
}

pub fn guest_author_id(guest_id: &str) -> String {
    format!("{GUEST_ID_PREFIX}{guest_id}")
}

pub fn is_guest_author(author_id: &str) -> bool {
    author_id.starts_with(GUEST_ID_PREFIX)
}

pub fn guest_person(guest_id: &str, guest_name: Option<&str>) -> PersonSummary {
    PersonSummary {
        id: guest_author_id(guest_id),
        name: guest_name.map_or_else(|| "Anonymous".to_string(), |name| format!("{name} (guest)")),
        avatar_url: None,
    }
}

fn clean_guest_name(typed_name: &str) -> Option<String> {
    let visible: String = typed_name.chars().filter(|character| !character.is_control()).collect();
    let name: String = visible.trim().chars().take(MAX_GUEST_NAME_CHARACTERS).collect();
    Some(name.trim_end().to_string()).filter(|name| !name.is_empty())
}

fn guest_cookie(guest_id: &str) -> Cookie<'static> {
    let mut cookie = Cookie::new(GUEST_COOKIE, guest_id.to_string());
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    cookie.set_path("/");
    cookie.set_secure(crate::http::site_url::uses_https());
    cookie.set_max_age(cookie::time::Duration::days(GUEST_COOKIE_DAYS));
    cookie
}

async fn saved_guest_id(parts: &mut Parts, state: &AppState) -> Option<String> {
    let jar = SignedCookieJar::<Key>::from_request_parts(parts, state).await.ok()?;
    jar.get(GUEST_COOKIE).map(|cookie| cookie.value().to_string())
}

impl FromRequestParts<AppState> for Reviewer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let uses_device_token = parts.headers.contains_key(AUTHORIZATION) && is_desktop_route(parts);
        match SignedInUser::from_request_parts(parts, state).await {
            Ok(SignedInUser(user_id)) => Ok(Self::Account(user_id)),
            Err(rejection) if uses_device_token => Err(rejection),
            Err(_) => Ok(Self::Guest(saved_guest_id(parts, state).await.unwrap_or_else(|| Uuid::new_v4().to_string()))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_names_are_cleaned_and_marked() {
        assert_eq!(clean_guest_name("  Ana\n "), Some("Ana".to_string()));
        assert_eq!(clean_guest_name(" \t "), None);
        assert_eq!(clean_guest_name(&"a".repeat(100)).unwrap().len(), MAX_GUEST_NAME_CHARACTERS);
        assert_eq!(guest_person("1", Some("Ana")).name, "Ana (guest)");
        assert_eq!(guest_person("1", None).name, "Anonymous");
    }
}
