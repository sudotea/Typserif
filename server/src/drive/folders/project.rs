use std::collections::{HashMap, HashSet};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::Serialize;
use uuid::Uuid;

use super::internal_error;
use crate::accounts::sessions::ActiveSession;
use crate::accounts::signed_in::ActingAccount;
use crate::compile::latex::{is_latex_path, policy::check_entrypoint, DRAWING_LANGUAGE};
use crate::db::sql;
use crate::desktop::devices::{notify_devices, DeviceEvent};
use crate::drive::downloads::{folder_entries, ArchiveEntry};
use crate::drive::files::data::load_many;
use crate::drive::imports::latex_entrypoint;
use crate::drive::projects::zip_import::handlers::create_project;
use crate::drive::projects::zip_import::{declared_entrypoint, entrypoint, stored_files, ArchiveFile};
use crate::drive::projects::ProjectReader;
use crate::trash::{move_to_trash, policy::retention_days, TrashKind};
use crate::AppState;

type ApiError = (StatusCode, String);

const DRAWING_EXTENSION: &str = ".excalidraw";

#[derive(Serialize)]
pub struct ConvertedFolder {
    pub id: String,
    pub name: String,
    pub folder_kept: bool,
}

struct SourceFolder {
    name: String,
    parent_id: Option<String>,
}

struct FolderDocuments {
    ids: Vec<String>,
    has_drawings: bool,
}

fn bad_request(message: &str) -> ApiError {
    (StatusCode::BAD_REQUEST, message.to_string())
}

fn is_source_path(path: &str) -> bool {
    path.to_lowercase().ends_with(".typ") || is_latex_path(path)
}

fn is_drawing_path(path: &str) -> bool {
    path.to_lowercase().ends_with(DRAWING_EXTENSION)
}

async fn source_folder(state: &AppState, folder_id: &str, owner_id: &str) -> Result<SourceFolder, ApiError> {
    let (name, parent_id) = sqlx::query_as::<_, (String, Option<String>)>(sql("SELECT name, parent_id FROM folders WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL"))
        .bind(folder_id)
        .bind(owner_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal_error)?
        .ok_or((StatusCode::NOT_FOUND, "Folder not found".to_string()))?;
    Ok(SourceFolder { name, parent_id })
}

async fn holds_project(state: &AppState, folder_id: &str) -> Result<bool, ApiError> {
    let (count,) = sqlx::query_as::<_, (i64,)>(sql(
        "WITH RECURSIVE tree(id) AS ( \
             SELECT id FROM folders WHERE id = $1 AND deleted_at IS NULL \
             UNION ALL SELECT f.id FROM folders f INNER JOIN tree ON f.parent_id = tree.id WHERE f.deleted_at IS NULL \
         ) SELECT COUNT(*) FROM projects WHERE folder_id IN (SELECT id FROM tree) AND deleted_at IS NULL",
    ))
    .bind(folder_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal_error)?;
    Ok(count > 0)
}

async fn folder_documents(state: &AppState, folder_id: &str) -> Result<FolderDocuments, ApiError> {
    let rows = sqlx::query_as::<_, (String, Option<String>)>(sql(
        "WITH RECURSIVE tree(id) AS ( \
             SELECT id FROM folders WHERE id = $1 AND deleted_at IS NULL \
             UNION ALL SELECT f.id FROM folders f INNER JOIN tree ON f.parent_id = tree.id WHERE f.deleted_at IS NULL \
         ) SELECT id, language FROM documents WHERE folder_id IN (SELECT id FROM tree) AND deleted_at IS NULL",
    ))
    .bind(folder_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal_error)?;
    let has_drawings = rows.iter().any(|(_, language)| language.as_deref() == Some(DRAWING_LANGUAGE));
    Ok(FolderDocuments { ids: rows.into_iter().map(|(id, _)| id).collect(), has_drawings })
}

async fn files_by_name(state: &AppState, owner_id: &str, document_ids: &[String]) -> Result<HashMap<String, String>, ApiError> {
    let own_files = sqlx::query_as::<_, (String, String)>(sql("SELECT name, id FROM files WHERE owner_id = $1 AND document_id IS NULL AND deleted_at IS NULL"))
        .bind(owner_id)
        .fetch_all(&state.db)
        .await
        .map_err(internal_error)?;
    let mut files: HashMap<String, String> = own_files.into_iter().collect();
    for document_id in document_ids {
        let attached = sqlx::query_as::<_, (String, String)>(sql("SELECT name, id FROM files WHERE document_id = $1 AND deleted_at IS NULL"))
            .bind(document_id)
            .fetch_all(&state.db)
            .await
            .map_err(internal_error)?;
        files.extend(attached);
    }
    Ok(files)
}

fn path_for_mention(document_path: &str, source: &str, file_name: &str) -> Option<String> {
    let beside_document = || match document_path.rsplit_once('/') {
        Some((directory, _)) => format!("{directory}/{file_name}"),
        None => file_name.to_string(),
    };
    let is_mentioned = if is_latex_path(document_path) { source.contains(file_name) } else { source.contains(&format!("\"{file_name}\"")) };
    if is_mentioned {
        return Some(beside_document());
    }
    source.contains(&format!("\"/{file_name}\"")).then(|| file_name.to_string())
}

async fn add_mentioned_files(state: &AppState, owner_id: &str, document_ids: &[String], files: &mut Vec<ArchiveFile>) -> Result<(), ApiError> {
    let known_files = files_by_name(state, owner_id, document_ids).await?;
    let mut taken: HashSet<String> = files.iter().map(|file| file.path.to_lowercase()).collect();
    let mut wanted: Vec<(String, String)> = Vec::new();
    for document in files.iter().filter(|file| is_source_path(&file.path)) {
        let source = String::from_utf8_lossy(&document.data);
        for (name, file_id) in &known_files {
            let Some(path) = path_for_mention(&document.path, &source, name) else { continue };
            if taken.insert(path.to_lowercase()) {
                wanted.push((path, file_id.clone()));
            }
        }
    }

    let file_ids: Vec<String> = wanted.iter().map(|(_, file_id)| file_id.clone()).collect::<HashSet<_>>().into_iter().collect();
    let loaded = load_many(state, &file_ids).await;
    for (path, file_id) in wanted {
        if let Some(data) = loaded.get(&file_id) {
            files.push(ArchiveFile { path, data: data.clone() });
        }
    }
    Ok(())
}

async fn files_in_folder(state: &AppState, folder_id: &str, folder: &SourceFolder, owner_id: &str, documents: &FolderDocuments) -> Result<Vec<ArchiveFile>, ApiError> {
    let entries = folder_entries(state, folder_id, &folder.name, owner_id, ProjectReader::Owner).await?;
    let mut files: Vec<ArchiveFile> = entries
        .into_iter()
        .filter_map(|entry| match entry {
            ArchiveEntry::File(path, data) => path.split_once('/').map(|(_, inside)| ArchiveFile { path: inside.to_string(), data }),
            ArchiveEntry::Directory(_) => None,
        })
        .filter(|file| !documents.has_drawings || !is_drawing_path(&file.path))
        .collect();
    add_mentioned_files(state, owner_id, &documents.ids, &mut files).await?;
    Ok(files)
}

async fn copy_sharing(state: &AppState, folder_id: &str, project_id: &str) -> Result<(), ApiError> {
    let people = sqlx::query_as::<_, (String, String)>(sql("SELECT user_id, role FROM folder_collaborators WHERE folder_id = $1"))
        .bind(folder_id)
        .fetch_all(&state.db)
        .await
        .map_err(internal_error)?;
    for (user_id, role) in people {
        sqlx::query(sql("INSERT INTO project_collaborators (id, project_id, user_id, role) VALUES ($1, $2, $3, $4)"))
            .bind(Uuid::new_v4().to_string())
            .bind(project_id)
            .bind(user_id)
            .bind(role)
            .execute(&state.db)
            .await
            .map_err(internal_error)?;
    }
    Ok(())
}

pub async fn turn_into_project(
    State(state): State<AppState>,
    Path(folder_id): Path<String>,
    ActingAccount(owner_id): ActingAccount,
    session: Option<Extension<ActiveSession>>,
) -> Result<Json<ConvertedFolder>, ApiError> {
    let folder = source_folder(&state, &folder_id, &owner_id).await?;
    if holds_project(&state, &folder_id).await? {
        return Err(bad_request("This folder already holds a project. Move the project out first"));
    }
    let documents = folder_documents(&state, &folder_id).await?;
    let files = files_in_folder(&state, &folder_id, &folder, &owner_id, &documents).await?;
    if !files.iter().any(|file| is_source_path(&file.path)) {
        return Err(bad_request("Add a Typst or LaTeX document to this folder first"));
    }

    let file_count = files.len();
    let declared = declared_entrypoint(&files).or_else(|| latex_entrypoint(&files));
    let stored = stored_files(files);
    let holds_every_file = stored.len() == file_count;
    let main_file = entrypoint(declared, &stored);
    check_entrypoint(&main_file)?;
    let total_bytes: i64 = stored.iter().map(|file| file.content.len() as i64).sum();
    crate::accounts::storage::ensure_room(&state, &owner_id, total_bytes).await?;

    let project_id = create_project(&state, &owner_id, &folder.parent_id, &folder.name, &main_file, stored).await?;
    copy_sharing(&state, &folder_id, &project_id).await?;

    let folder_kept = documents.has_drawings || !holds_every_file || retention_days(&state).await == 0;
    if !folder_kept {
        let deleted_by = session.map(|Extension(active)| active.user_id).unwrap_or_else(|| owner_id.clone());
        move_to_trash(&state, TrashKind::Folder, &folder_id, &owner_id, &deleted_by).await?;
    }
    notify_devices(&state, &owner_id, DeviceEvent::structure()).await;
    Ok(Json(ConvertedFolder { id: project_id, name: folder.name, folder_kept }))
}

#[cfg(test)]
mod tests {
    use super::path_for_mention;

    #[test]
    fn mentioned_files_go_next_to_the_document() {
        assert_eq!(path_for_mention("parts/one.typ", "#image(\"cat.png\")", "cat.png").as_deref(), Some("parts/cat.png"));
        assert_eq!(path_for_mention("one.typ", "#image(\"cat.png\")", "cat.png").as_deref(), Some("cat.png"));
        assert_eq!(path_for_mention("parts/one.tex", "\\includegraphics{cat.png}", "cat.png").as_deref(), Some("parts/cat.png"));
    }

    #[test]
    fn absolute_paths_and_unused_files() {
        assert_eq!(path_for_mention("parts/one.typ", "#image(\"/cat.png\")", "cat.png").as_deref(), Some("cat.png"));
        assert_eq!(path_for_mention("one.typ", "A cat.png in plain text", "cat.png"), None);
    }
}
