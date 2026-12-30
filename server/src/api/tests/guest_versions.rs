use super::server::TestServer;
use crate::drive::documents::versions::{list_versions, save_when_leaving, VersionAuthor};

async fn set_text(server: &TestServer, document_id: &str, text: &str) {
    let content = crate::drive::projects::encode_text_blob(text);
    sqlx::query(crate::db::sql("UPDATE documents SET content = $1 WHERE id = $2"))
        .bind(content)
        .bind(document_id)
        .execute(&server.state.db)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_guest_version_does_not_replace_the_owners_version() {
    let server = TestServer::start().await;
    let owner = server.add_user("alice").await;
    let owner_key = server.add_key(&owner, "read,edit").await;
    let id = server.add_document(&owner_key, "", None).await;
    server.run("DELETE FROM document_versions WHERE document_id = $1", &[&id]).await;

    set_text(&server, &id, "by the owner").await;
    save_when_leaving(&server.state, &id, VersionAuthor::person(&owner)).await;
    let pause = std::time::Duration::from_millis(5);
    for text in ["by a guest", "by a guest again"] {
        tokio::time::sleep(pause).await;
        set_text(&server, &id, text).await;
        save_when_leaving(&server.state, &id, VersionAuthor::guest(&owner)).await;
    }

    let versions = list_versions(&server.state, &id).await.unwrap();
    let mut saved: Vec<(&str, &str)> = versions.iter().map(|version| (version.content.as_str(), version.author.as_ref().unwrap().name.as_str())).collect();
    saved.sort();
    assert_eq!(saved, [("by a guest again", "Anonymous"), ("by the owner", "alice")]);
}
