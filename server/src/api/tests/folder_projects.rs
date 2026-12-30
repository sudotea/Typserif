use axum::http::StatusCode;
use serde_json::{json, Value};

use super::device::{call, sign_in_device};
use super::server::{id_of, TestServer};

fn has_id(items: &Value, id: &str) -> bool {
    items.as_array().unwrap().iter().any(|item| item["id"] == id)
}

async fn turn_into_project(server: &TestServer, device: &str, folder: &str) -> (StatusCode, Value) {
    call(server, device, "POST", &format!("/folders/{folder}/project"), json!({})).await
}

#[tokio::test]
async fn a_folder_becomes_a_project_and_goes_to_the_trash() {
    let server = TestServer::start().await;
    let alice = server.add_user("alice").await;
    let bob = server.add_user("bob").await;
    let key = server.add_key(&alice, "read,edit").await;
    let device = sign_in_device(&server, &alice).await;
    let folder = server.add_folder(&alice, None).await;
    let chapters = server.add_folder(&alice, Some(&folder)).await;
    server.add_document(&key, "= Report", Some(&folder)).await;
    server.add_document(&key, "= Chapter", Some(&chapters)).await;
    server.run("INSERT INTO folder_collaborators (id, folder_id, user_id, role) VALUES ('shared', $1, $2, 'editor')", &[&folder, &bob]).await;

    let (status, project) = turn_into_project(&server, &device, &folder).await;
    assert_eq!(status, StatusCode::OK, "{project}");
    assert_eq!((&project["name"], &project["folder_kept"]), (&json!("Folder"), &json!(false)));

    let (_, manifest) = call(&server, &device, "GET", &format!("/projects/{}/manifest", id_of(&project)), json!({})).await;
    let mut paths: Vec<&str> = manifest["files"].as_array().unwrap().iter().map(|file| file["path"].as_str().unwrap()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["Folder/Report.typ", "Report.typ"]);
    assert_eq!(manifest["entrypoint"], "Report.typ");
    assert!(!has_id(&call(&server, &device, "GET", "/folders", json!({})).await.1, &folder));

    let other_device = sign_in_device(&server, &bob).await;
    assert!(has_id(&call(&server, &other_device, "GET", "/projects", json!({})).await.1, &id_of(&project)));
}

#[tokio::test]
async fn a_folder_with_drawings_is_kept() {
    let server = TestServer::start().await;
    let alice = server.add_user("alice").await;
    let key = server.add_key(&alice, "read,edit").await;
    let device = sign_in_device(&server, &alice).await;
    let folder = server.add_folder(&alice, None).await;
    server.add_document(&key, "= Report", Some(&folder)).await;
    let drawing = server.add_document(&key, "", Some(&folder)).await;
    server.run("UPDATE documents SET language = 'drawing' WHERE id = $1", &[&drawing]).await;

    let (status, project) = turn_into_project(&server, &device, &folder).await;
    assert_eq!(status, StatusCode::OK, "{project}");
    assert_eq!(project["folder_kept"], true);
    assert!(has_id(&call(&server, &device, "GET", "/folders", json!({})).await.1, &folder));
}

#[tokio::test]
async fn some_folders_cannot_become_a_project() {
    let server = TestServer::start().await;
    let alice = server.add_user("alice").await;
    let bob = server.add_user("bob").await;
    let key = server.add_key(&alice, "read,edit").await;
    let device = sign_in_device(&server, &alice).await;
    let other_device = sign_in_device(&server, &bob).await;
    let folder = server.add_folder(&alice, None).await;
    assert_eq!(turn_into_project(&server, &device, &folder).await.0, StatusCode::BAD_REQUEST);

    server.add_document(&key, "= Report", Some(&folder)).await;
    assert_eq!(turn_into_project(&server, &other_device, &folder).await.0, StatusCode::NOT_FOUND);

    server.run("INSERT INTO projects (id, owner_id, folder_id, name, entrypoint) VALUES ('inner', $1, $2, 'Inner', 'main.typ')", &[&alice, &folder]).await;
    assert_eq!(turn_into_project(&server, &device, &folder).await.0, StatusCode::BAD_REQUEST);
}
