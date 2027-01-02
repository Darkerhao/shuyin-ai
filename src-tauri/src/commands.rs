use crate::database::drafts::EditorDraft;

#[tauri::command]
pub async fn video_asset_metadata(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
) -> Result<crate::media::VideoMetadata, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::database::Database>()
            .video_asset_metadata(&project_id, &id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn interface_preferences(
    database: tauri::State<'_, crate::database::Database>,
) -> Result<crate::database::workflow::InterfacePreferences, String> {
    database.interface_preferences()
}
#[tauri::command]
pub fn set_sidebar_prompt(
    database: tauri::State<'_, crate::database::Database>,
    visible: bool,
) -> Result<(), String> {
    database.set_sidebar_prompt(visible)
}
#[tauri::command]
pub async fn project_progress(
    app: tauri::AppHandle,
    project_id: String,
    chapter_id: Option<String>,
) -> Result<Vec<crate::database::workflow::ProjectStage>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::database::Database>()
            .project_progress(&project_id, chapter_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn export_video_asset(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    destination: String,
) -> Result<(), String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<crate::database::Database>()
            .export_video_asset(&project_id, &id, &destination)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn workflow_snapshot(
    app: tauri::AppHandle,
) -> Result<crate::database::workflow::WorkflowSnapshot, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().workflow_snapshot())
        .await
        .map_err(|e| e.to_string())?
}
use crate::database::{Asset, Database, Project, ProjectInput, WorkspaceSettings};
use tauri::State;

#[tauri::command]
pub fn list_chapters(
    database: State<'_, Database>,
    project_id: String,
) -> Result<Vec<crate::database::chapters::ChapterSummary>, String> {
    database.list_chapters(&project_id)
}
#[tauri::command]
pub fn get_chapter(
    database: State<'_, Database>,
    project_id: String,
    id: String,
) -> Result<crate::database::chapters::Chapter, String> {
    database.get_chapter(&project_id, &id)
}
#[tauri::command]
pub fn save_chapter(
    database: State<'_, Database>,
    project_id: String,
    id: Option<String>,
    input: crate::database::chapters::ChapterInput,
) -> Result<crate::database::chapters::Chapter, String> {
    database.save_chapter(&project_id, id.as_deref(), input)
}
#[tauri::command]
pub async fn delete_chapter(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
) -> Result<(), String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().delete_chapter(&project_id, &id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn last_backup(
    database: State<'_, Database>,
) -> Result<Option<crate::database::storage::BackupRecord>, String> {
    database.last_backup()
}
#[tauri::command]
pub async fn storage_usage(
    app: tauri::AppHandle,
) -> Result<Vec<crate::database::storage::StorageUsage>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().storage_usage())
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn preview_cache_cleanup(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<crate::database::storage::CachePreview, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().preview_cache_cleanup(&project_id)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn clean_video_cache(
    app: tauri::AppHandle,
    project_id: String,
    token: String,
    confirmed: bool,
) -> Result<u64, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .clean_video_cache(&project_id, &token, confirmed)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn list_model_calls(
    app: tauri::AppHandle,
    page: u32,
    page_size: u32,
) -> Result<crate::database::diagnostics::ModelCallPage, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().list_model_calls(page, page_size)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_model_calls(app: tauri::AppHandle, confirmed: bool) -> Result<usize, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().clear_model_calls(confirmed)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_model_call_retention(
    app: tauri::AppHandle,
    retention_days: u32,
    confirmed: bool,
) -> Result<usize, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .set_model_call_retention(retention_days, confirmed)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn read_editor_draft(
    database: State<'_, Database>,
    project_id: String,
    kind: String,
) -> Result<Option<EditorDraft>, String> {
    database.read_editor_draft(&project_id, &kind)
}
#[tauri::command]
pub fn save_editor_draft(
    database: State<'_, Database>,
    project_id: String,
    kind: String,
    draft: Option<EditorDraft>,
) -> Result<(), String> {
    database.save_editor_draft(&project_id, &kind, draft)
}
#[tauri::command]
pub async fn create_full_backup(
    app: tauri::AppHandle,
    directory: String,
    include_videos: bool,
) -> Result<crate::database::full_backup::BackupSummary, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .create_full_backup(&directory, include_videos)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn inspect_full_backup(
    app: tauri::AppHandle,
    path: String,
) -> Result<crate::database::full_backup::BackupSummary, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().inspect_full_backup(&path))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn restore_full_backup(
    app: tauri::AppHandle,
    path: String,
    directory: String,
) -> Result<crate::database::full_backup::RestoreResult, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .restore_full_backup(&path, &directory)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn list_projects(
    database: State<'_, Database>,
    search: String,
    status: String,
) -> Result<Vec<Project>, String> {
    database.list_projects(&search, &status)
}
#[tauri::command]
pub fn get_project(database: State<'_, Database>, id: String) -> Result<Project, String> {
    database.get_project(&id)
}
#[tauri::command]
pub fn save_project(
    database: State<'_, Database>,
    id: Option<String>,
    input: ProjectInput,
    source_paths: Option<Vec<String>>,
) -> Result<Project, String> {
    match source_paths {
        Some(paths) if !paths.is_empty() => {
            database.save_project_with_documents(id.as_deref(), input, &paths)
        }
        _ => database.save_project(id.as_deref(), input),
    }
}
#[tauri::command]
pub fn delete_project(database: State<'_, Database>, id: String) -> Result<(), String> {
    database.delete_project(&id)
}
#[tauri::command]
pub async fn list_assets(
    app: tauri::AppHandle,
    project_id: String,
    chapter_id: Option<String>,
) -> Result<Vec<Asset>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .list_assets(&project_id, chapter_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn list_music_assets(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<Asset>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().list_music_assets(&project_id)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn link_asset(
    database: State<'_, Database>,
    project_id: String,
    path: String,
    asset_id: Option<String>,
    chapter_id: Option<String>,
) -> Result<String, String> {
    database.link_asset(
        &project_id,
        &path,
        asset_id.as_deref(),
        chapter_id.as_deref(),
    )
}
#[tauri::command]
pub fn link_music_asset(
    database: State<'_, Database>,
    project_id: String,
    path: String,
    chapter_id: Option<String>,
) -> Result<String, String> {
    database.link_music_asset(&project_id, &path, chapter_id.as_deref())
}
#[tauri::command]
pub fn unlink_asset(database: State<'_, Database>, id: String) -> Result<(), String> {
    database.unlink_asset(&id)
}
#[tauri::command]
pub fn open_asset(
    database: State<'_, Database>,
    id: String,
    directory: bool,
) -> Result<(), String> {
    database.open_asset(&id, directory)
}
#[tauri::command]
pub fn workspace_settings(database: State<'_, Database>) -> Result<WorkspaceSettings, String> {
    database.workspace_settings()
}
#[tauri::command]
pub fn set_workspace_root(
    database: State<'_, Database>,
    path: String,
) -> Result<WorkspaceSettings, String> {
    database.set_workspace_root(&path)
}
#[tauri::command]
pub fn open_project_directory(database: State<'_, Database>, id: String) -> Result<(), String> {
    database.open_project_directory(&id)
}
#[tauri::command]
pub fn relocate_workspace(
    database: State<'_, Database>,
    id: String,
    path: String,
) -> Result<Project, String> {
    database.relocate_workspace(&id, &path)
}
#[tauri::command]
pub async fn create_backup(app: tauri::AppHandle, directory: String) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().create_backup(&directory))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn restore_backup(app: tauri::AppHandle, path: String) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().restore_backup(&path))
        .await
        .map_err(|e| e.to_string())?
}
