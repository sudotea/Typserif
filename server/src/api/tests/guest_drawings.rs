use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{Request, StatusCode};
use serde_json::json;

use super::server::TestServer;

const PICTURE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";

async fn save_picture(server: &TestServer, drawing_id: &str) -> StatusCode {
    let body = format!("--edge\r\nContent-Disposition: form-data; name=\"svg\"; filename=\"drawing.svg\"\r\nContent-Type: image/svg+xml\r\n\r\n{PICTURE}\r\n--edge--\r\n");
    let request = Request::builder()
        .method("PUT")
        .uri(format!("/api/docs/{drawing_id}/drawing-export"))
        .header(CONTENT_TYPE, "multipart/form-data; boundary=edge")
        .body(Body::from(body))
        .unwrap();
    server.send(request).await.0
}

#[tokio::test]
async fn guests_save_a_drawing_picture_only_through_an_editor_link() {
    let server = TestServer::start().await;
    let owner = server.add_user("alice").await;
    let owner_key = server.add_key(&owner, "read,edit").await;
    let drawing = server.add_document(&owner_key, "", None).await;
    server.run("UPDATE documents SET language = 'drawing' WHERE id = $1", &[&drawing]).await;
    assert_eq!(save_picture(&server, &drawing).await, StatusCode::NOT_FOUND);

    server.run("UPDATE documents SET public_role = 'suggester' WHERE id = $1", &[&drawing]).await;
    assert_eq!(save_picture(&server, &drawing).await, StatusCode::FORBIDDEN);

    server.run("UPDATE documents SET public_role = 'editor' WHERE id = $1", &[&drawing]).await;
    assert_eq!(save_picture(&server, &drawing).await, StatusCode::NO_CONTENT);

    let request = Request::builder().uri(format!("/api/drawings/{drawing}/image.svg")).body(Body::empty()).unwrap();
    assert_eq!(server.send(request).await, (StatusCode::OK, json!(PICTURE)));
}
