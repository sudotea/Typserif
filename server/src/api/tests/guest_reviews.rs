use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use axum::response::IntoResponse;
use axum_extra::extract::cookie::{Cookie, SignedCookieJar};
use serde_json::{json, Value};

use super::server::{id_of, TestServer};
use crate::drive::reviewer::GUEST_COOKIE;

struct SharedDocument {
    server: TestServer,
    owner_key: String,
    id: String,
}

impl SharedDocument {
    async fn with_link_role(role: &str) -> Self {
        let server = TestServer::start().await;
        let owner = server.add_user("alice").await;
        let owner_key = server.add_key(&owner, "read,edit,review").await;
        let id = server.add_document(&owner_key, "one two", None).await;
        server.run("UPDATE documents SET public_role = $1 WHERE id = $2", &[role, &id]).await;
        Self { server, owner_key, id }
    }

    fn cookie_of(&self, guest: &str) -> String {
        let jar = SignedCookieJar::new(self.server.state.key.clone()).add(Cookie::new(GUEST_COOKIE, guest.to_string()));
        let response = jar.into_response();
        response.headers()[SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string()
    }

    async fn call(&self, guest: &str, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(COOKIE, self.cookie_of(guest))
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.server.send(request).await
    }

    async fn comment(&self, guest: &str, body: Value) -> (StatusCode, Value) {
        self.call(guest, "POST", &format!("/docs/{}/comments", self.id), body).await
    }
}

#[tokio::test]
async fn guests_comment_and_change_only_their_own_comments() {
    let document = SharedDocument::with_link_role("suggester").await;
    let (status, comment) = document.comment("ana", json!({ "content": "Typo", "guest_name": " Ana " })).await;
    assert_eq!(status, StatusCode::OK, "{comment}");
    assert_eq!((&comment["author"]["name"], &comment["user_id"]), (&json!("Ana (guest)"), &json!("guest:ana")));
    let (_, unnamed) = document.comment("ben", json!({ "content": "Same here" })).await;
    assert_eq!(unnamed["author"]["name"], "Anonymous");

    let path = format!("/comments/{}", id_of(&comment));
    assert_eq!(document.call("ben", "PATCH", &path, json!({ "content": "No" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(document.call("ben", "DELETE", &path, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(document.call("ana", "PATCH", &path, json!({ "resolved": true })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(document.call("ana", "PATCH", &path, json!({ "content": "Fixed" })).await.1["content"], "Fixed");

    let (_, seen_by_owner) = document.server.get(&document.owner_key, &format!("/documents/{}/comments", document.id)).await;
    assert_eq!(seen_by_owner.as_array().unwrap().len(), 2, "{seen_by_owner}");
    assert_eq!(document.call("ana", "DELETE", &path, json!({})).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn guests_suggest_and_withdraw_but_do_not_accept() {
    let document = SharedDocument::with_link_role("suggester").await;
    let suggestion = json!({ "anchor_start": "a", "anchor_end": "b", "original_text": "two", "replacement_text": "2" });
    let (status, created) = document.call("ana", "POST", &format!("/docs/{}/suggestions", document.id), suggestion).await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let path = format!("/suggestions/{}", id_of(&created));
    assert_eq!(document.call("ana", "PATCH", &path, json!({ "status": "accepted" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(document.call("ben", "PATCH", &path, json!({ "status": "withdrawn" })).await.0, StatusCode::FORBIDDEN);
    let (status, withdrawn) = document.call("ana", "PATCH", &path, json!({ "status": "withdrawn" })).await;
    assert_eq!((status, &withdrawn["status"]), (StatusCode::OK, &json!("withdrawn")));
}

#[tokio::test]
async fn guests_need_a_link_that_allows_comments() {
    let document = SharedDocument::with_link_role("viewer").await;
    let list = format!("/docs/{}/comments", document.id);
    assert_eq!(document.comment("ana", json!({ "content": "Hi" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(document.call("ana", "GET", &list, json!({})).await.0, StatusCode::FORBIDDEN);

    document.server.run("UPDATE documents SET public_role = 'suggester', link_expires_at = '2000-01-01 00:00:00' WHERE id = $1", &[&document.id]).await;
    assert_eq!(document.comment("ana", json!({ "content": "Hi" })).await.0, StatusCode::FORBIDDEN);
}
