use crate::{database::Database, webview_host};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{webview::NewWindowResponse, AppHandle, Manager, State, WebviewUrl, WebviewWindow};
use tokio::time::{sleep, Duration, Instant};

pub const LABEL: &str = "kuaishou-publish";
const UPLOAD: &str = "https://cp.kuaishou.com/article/publish/video";

#[derive(Default)]
pub struct Publisher {
    operation: tokio::sync::Mutex<()>,
    sent_task: Mutex<Option<String>>,
}

impl Publisher {
    pub fn ensure_idle(&self) -> Result<(), String> {
        if self.operation.try_lock().is_err() {
            return Err("请先等待快手辅助发布结束或关闭快手窗口，再修改本地任务。".into());
        }
        Ok(())
    }

    pub fn release_recorded(&self, id: &str) {
        if let Ok(mut sent) = self.sent_task.lock() {
            if sent.as_deref() == Some(id) {
                *sent = None;
            }
        }
    }

    fn reserve_upload(&self, id: &str) -> Result<(), String> {
        let mut sent = self.sent_task.lock().map_err(|e| e.to_string())?;
        if sent.is_some() {
            return Err(
                "本窗口已发送过成片。请先回查作品并记录发布结果，或关闭快手窗口后再开始新上传。"
                    .into(),
            );
        }
        *sent = Some(id.to_owned());
        Ok(())
    }

    fn clear_window(&self) {
        if let Ok(mut sent) = self.sent_task.lock() {
            *sent = None;
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    id: String,
    name: String,
}

#[derive(Debug, PartialEq, Eq)]
enum AccountPoll {
    Ready(Account),
    NavigateToUpload,
    Wait,
}

fn classify_account_poll(url: &tauri::Url, value: &Value, navigated: bool) -> AccountPoll {
    if !allowed(url) || url.host_str() != Some("cp.kuaishou.com") {
        return AccountPoll::Wait;
    }
    if url.path() == "/article/publish/video" {
        if let Ok(account) = serde_json::from_value::<Account>(value.clone()) {
            if !account.id.trim().is_empty() && !account.name.trim().is_empty() {
                return AccountPoll::Ready(account);
            }
        }
        return AccountPoll::Wait;
    }
    if !navigated && !value.is_null() {
        AccountPoll::NavigateToUpload
    } else {
        AccountPoll::Wait
    }
}

fn allowed(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some("cp.kuaishou.com" | "id.kuaishou.com" | "passport.kuaishou.com")
        )
}

fn check_main(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "main" || !cfg!(windows) {
        return Err("快手辅助上传需要 Windows 版书引 AI 主窗口，请使用任务包手动发布。".into());
    }
    Ok(())
}

fn script(window: &WebviewWindow, action: &str, data: &Value) -> Result<String, String> {
    let url = window.url().map_err(|e| e.to_string())?;
    let on_creator = allowed(&url) && url.host_str() == Some("cp.kuaishou.com");
    if !on_creator || (action != "account" && url.path() != "/article/publish/video") {
        return Err("请在快手窗口登录并进入上传视频页面。".into());
    }
    Ok(format!(
        "({})('{action}',{data})",
        include_str!("kuaishou_editor.js")
    ))
}

async fn run(window: &WebviewWindow, action: &str, data: &Value) -> Result<Value, String> {
    let expression = script(window, action, data)?;
    let result = webview_host::call(
        window,
        "Runtime.evaluate",
        json!({"expression":expression,"returnByValue":true,"awaitPromise":true}),
    )
    .await?;
    if let Some(error) = result.get("exceptionDetails") {
        return Err(error["exception"]["description"]
            .as_str()
            .and_then(|s| s.lines().next())
            .unwrap_or("快手页面操作未完成，请在官方页检查。")
            .to_owned());
    }
    Ok(result["result"]["value"].clone())
}

#[tauri::command]
pub async fn open_kuaishou_window(
    app: AppHandle,
    window: WebviewWindow,
    publisher: State<'_, Publisher>,
) -> Result<Option<Account>, String> {
    check_main(&window)?;
    let _guard = publisher
        .operation
        .try_lock()
        .map_err(|_| "快手正在处理任务。")?;
    let site = if let Some(site) = app.get_webview_window(LABEL) {
        site.show().map_err(|e| e.to_string())?;
        site.unminimize().map_err(|e| e.to_string())?;
        site
    } else {
        let folder = app
            .path()
            .app_local_data_dir()
            .map_err(|e| e.to_string())?
            .join("kuaishou-webview");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let site = tauri::WebviewWindowBuilder::new(
            &app,
            LABEL,
            WebviewUrl::External(UPLOAD.parse().unwrap()),
        )
        .title("快手发布 · 书引 AI")
        .inner_size(1240., 860.)
        .data_directory(folder)
        .disable_drag_drop_handler()
        .on_navigation(allowed)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
        .map_err(|e| format!("无法打开快手发布窗口：{e}"))?;
        publisher.clear_window();
        let handle = app.clone();
        site.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                handle.state::<Publisher>().clear_window();
            }
        });
        site
    };
    let mut end = Instant::now() + Duration::from_secs(6);
    let mut navigated = false;
    loop {
        let url = site.url().map_err(|e| e.to_string())?;
        if allowed(&url) && url.host_str() == Some("cp.kuaishou.com") {
            if let Ok(value) = run(&site, "account", &Value::Null).await {
                match classify_account_poll(&url, &value, navigated) {
                    AccountPoll::Ready(account) => {
                        window.set_focus().map_err(|e| e.to_string())?;
                        return Ok(Some(account));
                    }
                    AccountPoll::NavigateToUpload => {
                        navigated = true;
                        site.navigate(UPLOAD.parse().unwrap())
                            .map_err(|e| format!("无法跳转到快手上传页：{e}"))?;
                        end = Instant::now() + Duration::from_secs(8);
                    }
                    AccountPoll::Wait => {}
                }
            }
        }
        if Instant::now() >= end {
            site.set_focus().map_err(|e| e.to_string())?;
            return Ok(None);
        }
        sleep(Duration::from_millis(300)).await;
    }
}

#[tauri::command]
pub async fn start_kuaishou_task(
    app: AppHandle,
    window: WebviewWindow,
    database: State<'_, Database>,
    publisher: State<'_, Publisher>,
    id: String,
    account: Account,
    cover: String,
) -> Result<Option<String>, String> {
    check_main(&window)?;
    let _guard = publisher
        .operation
        .try_lock()
        .map_err(|_| "快手正在处理任务。")?;
    let site = app
        .get_webview_window(LABEL)
        .ok_or("请重新打开快手发布窗口并核对账号。")?;
    let snapshot = database.publish_snapshot(&id)?;
    let input = &snapshot.input;
    if input.platform != "kuaishou" {
        return Err("请选择快手发布任务。".into());
    }
    let image = match cover.as_str() {
        "landscape" if input.landscape_cover_id.is_some() => Some(&snapshot.landscape),
        "portrait" if input.portrait_cover_id.is_some() => Some(&snapshot.portrait),
        "frame" => None,
        _ => return Err("请重新选择本次快手封面。".into()),
    };
    let visibility = match input.visibility.as_str() {
        "public" => "所有人可见",
        "private" => "仅自己可见",
        "friends" => "好友可见",
        _ => return Err("请重新选择可见范围。".into()),
    };
    let mut data = json!({"account":account});
    let field = webview_host::file_input(&site, script(&site, "video", &data)?).await?;
    // Reserve before dispatch. A timeout does not tell us whether the site received the file.
    let check = publisher.reserve_upload(&id);
    webview_host::set_file(&site, field, &snapshot.video, check).await?;
    site.set_focus().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(1800);
    loop {
        let preview = run(&site, "preview", &data).await?;
        if preview.as_str().is_some_and(|src| !src.is_empty()) {
            data["video"] = preview;
            break;
        }
        if Instant::now() >= deadline {
            return Err("快手上传或处理仍未完成，请在官方页查看进度。".into());
        }
        sleep(Duration::from_secs(1)).await;
    }
    if database.publish_snapshot_unchecked_schedule(&id)? != snapshot {
        return Err("任务材料已变化，请在快手页面核对已上传的视频。".into());
    }
    let schedule_expired = input.scheduled_at.is_some()
        && database
            .validate_task_schedule(input.scheduled_at.as_deref(), &input.platform)
            .is_err();
    data["text"] = json!([input.description.as_str(), input.tags.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n"));
    data["visibility"] = json!(visibility);
    data["allowDuet"] = json!(input.kuaishou_allow_duet);
    data["allowDownload"] = json!(input.allow_download);
    data["showNearby"] = json!(input.kuaishou_show_nearby);
    data["time"] = json!(if schedule_expired {
        None
    } else {
        input.scheduled_at.as_deref()
    });
    data["skipSchedule"] = json!(schedule_expired);
    data["collection"] = json!(input
        .kuaishou_collection
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty()));
    let mut skipped_reason: Option<String> = None;
    let fill_result = run(&site, "fill", &data).await?;
    let skipped_interactions: Vec<String> = fill_result
        .get("skippedInteractions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if fill_result.get("skippedSchedule").and_then(Value::as_bool) == Some(true) {
        skipped_reason = Some(
            fill_result
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("快手限制了所选定时时间，请手动核对。")
                .to_owned(),
        );
        data["skipSchedule"] = json!(true);
        data["time"] = Value::Null;
    }
    if let Some(path) = image {
        let field = webview_host::file_input(&site, script(&site, "cover", &data)?).await?;
        webview_host::set_file(&site, field, path, Ok(())).await?;
        run(&site, "confirmCover", &data).await?;
    }
    run(&site, "review", &data).await?;
    let interaction_suffix = if skipped_interactions.is_empty() {
        String::new()
    } else {
        format!("另：{}。", skipped_interactions.join("；"))
    };
    if schedule_expired {
        return Err(format!("成片、描述、可见范围、合集与封面已填写，但原定定时时间在上传期间已过期，请在快手页面重新选择定时发布时间后亲自提交。{interaction_suffix}"));
    }
    if let Some(reason) = skipped_reason {
        return Err(format!(
            "成片、描述、可见范围、合集与封面已填写，但定时时间未自动设置（{reason}），请在快手页面重新选择定时发布时间后亲自提交。{interaction_suffix}"
        ));
    }
    if !skipped_interactions.is_empty() {
        return Ok(Some(format!(
            "填写完成，但{}，其余设置已填入；请核对预览和作者声明后亲自发布。",
            skipped_interactions.join("；")
        )));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publisher_guards_busy_state_and_releases_only_matching_recorded_task() {
        let publisher = Publisher::default();
        assert!(publisher.ensure_idle().is_ok());

        let guard = publisher.operation.lock().await;
        assert!(publisher.ensure_idle().is_err());
        drop(guard);
        assert!(publisher.ensure_idle().is_ok());

        assert!(publisher.reserve_upload("task-a").is_ok());
        assert!(publisher.reserve_upload("task-b").is_err());

        publisher.release_recorded("task-b");
        assert!(publisher.reserve_upload("task-b").is_err());

        publisher.release_recorded("task-a");
        assert!(publisher.reserve_upload("task-b").is_ok());

        publisher.clear_window();
        assert!(publisher.reserve_upload("task-c").is_ok());
    }

    #[test]
    fn classify_account_poll_redirects_only_logged_in_creator_pages_once() {
        let upload_url: tauri::Url = UPLOAD.parse().unwrap();
        let manage_url: tauri::Url = "https://cp.kuaishou.com/article/manage/video"
            .parse()
            .unwrap();
        let login_url: tauri::Url = "https://id.kuaishou.com/pass/kuaishou/login"
            .parse()
            .unwrap();
        let full = json!({"id": "123", "name": "甲子"});
        let badge_only = json!({"needsUploadPage": true});

        assert_eq!(
            classify_account_poll(&upload_url, &full, false),
            AccountPoll::Ready(Account {
                id: "123".into(),
                name: "甲子".into()
            })
        );
        assert_eq!(
            classify_account_poll(&upload_url, &badge_only, false),
            AccountPoll::Wait
        );
        assert_eq!(
            classify_account_poll(&manage_url, &full, false),
            AccountPoll::NavigateToUpload
        );
        assert_eq!(
            classify_account_poll(&manage_url, &badge_only, false),
            AccountPoll::NavigateToUpload
        );
        assert_eq!(
            classify_account_poll(&manage_url, &full, true),
            AccountPoll::Wait
        );
        assert_eq!(
            classify_account_poll(&manage_url, &Value::Null, false),
            AccountPoll::Wait
        );
        assert_eq!(
            classify_account_poll(&login_url, &full, false),
            AccountPoll::Wait
        );
    }
}
