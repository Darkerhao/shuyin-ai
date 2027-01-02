use crate::database::{
    publishing::{
        KuaishouPublishDefaults, KuaishouPublishPreset, PublishHistory, PublishInput,
        PublishQueueItem, PublishRecordInput, PublishTask,
    },
    Database,
};
use tauri::State;

#[tauri::command]
pub fn douyin_collection_options(database: State<'_, Database>) -> Result<Vec<String>, String> {
    database.douyin_collection_options()
}

#[tauri::command]
pub fn save_douyin_collection_options(
    database: State<'_, Database>,
    values: Vec<String>,
) -> Result<Vec<String>, String> {
    database.save_douyin_collection_options(values)
}

#[tauri::command]
pub fn kuaishou_publish_defaults(
    database: State<'_, Database>,
) -> Result<KuaishouPublishDefaults, String> {
    database.kuaishou_publish_defaults()
}

#[tauri::command]
pub fn save_kuaishou_publish_preset(
    database: State<'_, Database>,
    preset: Option<KuaishouPublishPreset>,
) -> Result<Option<KuaishouPublishPreset>, String> {
    database.save_kuaishou_publish_preset(preset)
}

#[tauri::command]
pub async fn list_publish_queue(
    app: tauri::AppHandle,
    task_ids: Option<Vec<String>>,
) -> Result<Vec<PublishQueueItem>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .list_publish_queue(task_ids.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_publish_history(
    app: tauri::AppHandle,
    query: String,
    page: u32,
) -> Result<PublishHistory, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().list_publish_history(&query, page)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_publish_tasks(
    app: tauri::AppHandle,
    project_id: String,
    chapter_id: Option<String>,
) -> Result<Vec<PublishTask>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .list_publish_tasks(&project_id, chapter_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn save_publish_task(
    database: State<'_, Database>,
    publisher: State<'_, crate::douyin::DouyinPublisher>,
    kuaishou: State<'_, crate::kuaishou::Publisher>,
    id: Option<String>,
    input: PublishInput,
) -> Result<PublishTask, String> {
    publisher.ensure_idle()?;
    kuaishou.ensure_idle()?;
    database.save_publish_task(id.as_deref(), input)
}
#[tauri::command]
pub async fn prepare_publish_task(
    app: tauri::AppHandle,
    id: String,
) -> Result<PublishTask, String> {
    use tauri::Manager;
    app.state::<crate::douyin::DouyinPublisher>()
        .ensure_idle()?;
    app.state::<crate::kuaishou::Publisher>().ensure_idle()?;
    let handle = app.clone();
    let task = tauri::async_runtime::spawn_blocking(move || {
        handle.state::<Database>().prepare_publish_task(&id)
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(directory) = &task.task_directory {
        crate::completion::notify(
            &app,
            directory,
            crate::completion::Completion::PublishPackage,
        );
    }
    Ok(task)
}
#[tauri::command]
pub fn record_publish_success(
    app: tauri::AppHandle,
    database: State<'_, Database>,
    publisher: State<'_, crate::douyin::DouyinPublisher>,
    kuaishou: State<'_, crate::kuaishou::Publisher>,
    id: String,
    input: PublishRecordInput,
) -> Result<PublishTask, String> {
    publisher.ensure_idle()?;
    kuaishou.ensure_idle()?;
    let task = database.record_publish_success(&id, input)?;
    publisher.release_task(&id);
    kuaishou.release_recorded(&id);
    crate::completion::notify(&app, &id, crate::completion::Completion::PublishRecorded);
    Ok(task)
}
#[tauri::command]
pub fn open_publish_item(
    database: State<'_, Database>,
    id: String,
    item: String,
) -> Result<(), String> {
    database.open_publish_item(&id, &item)
}
