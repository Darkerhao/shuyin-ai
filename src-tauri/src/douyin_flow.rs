use super::*;
use crate::database::automation::AutomationRun;
use crate::database::publishing::{CollectionChoice, PublishInput};
use serde_json::json;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: Option<String>,
    pub name: String,
    pub key: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionOption {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Collections {
    available: bool,
    loaded: bool,
    options: Vec<CollectionOption>,
    selected: Option<String>,
    #[serde(default)]
    option_keys: Vec<String>,
    #[serde(default)]
    scroll_top: f64,
    #[serde(default)]
    max_scroll: f64,
    #[serde(skip)]
    option_positions: std::collections::HashMap<String, f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PublishSettings {
    allow_download: Option<bool>,
    scheduled: Option<bool>,
    scheduled_at: Option<String>,
}

impl PublishSettings {
    fn matches(&self, input: &PublishInput) -> bool {
        self.allow_download == Some(input.allow_download)
            && self.scheduled == Some(input.scheduled_at.is_some())
            && self.scheduled_at == input.scheduled_at
    }

    fn has_conflict(&self, input: &PublishInput) -> bool {
        self.allow_download
            .is_some_and(|value| value != input.allow_download)
            || self
                .scheduled
                .is_some_and(|value| value != input.scheduled_at.is_some())
            || self
                .scheduled_at
                .as_ref()
                .is_some_and(|value| Some(value) != input.scheduled_at.as_ref())
    }
}

impl Collections {
    fn merge_page(&mut self, seen: &mut std::collections::HashSet<String>, page: &Collections) {
        for (index, option) in page.options.iter().enumerate() {
            let key = page
                .option_keys
                .get(index)
                .filter(|k| !k.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("row:{index}"));
            if seen.insert(key.clone()) {
                self.option_positions
                    .entry(option.name.clone())
                    .or_insert(page.scroll_top);
                self.options.push(option.clone());
                self.option_keys.push(key);
            }
        }
    }

    fn matches_choice(&self, name: Option<&str>) -> bool {
        self.available && self.selected.as_deref() == name
    }

    fn validate_choice(&self, name: Option<&str>, require_unique: bool) -> Result<(), String> {
        if !self.available {
            return Err("无法读取官方页合集，请在官方页设置并人工确认。".into());
        }
        if self.matches_choice(name) && (!require_unique || name.is_none()) {
            return Ok(());
        }
        if name.is_none() {
            return Err("网页已加入合集，请先在官方页移除后重新核对。".into());
        }
        if !self.loaded
            || self
                .options
                .iter()
                .filter(|o| Some(o.name.as_str()) == name)
                .count()
                != 1
        {
            return Err("合集重名、未加载或已失效，请重新读取。".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub run_id: u64,
    pub task_id: String,
    pub status: String,
    pub step: String,
    pub message: String,
    pub waiting_for: Option<String>,
    pub account: Option<Account>,
    pub completed: Vec<String>,
    pub manual: Vec<String>,
    pub collection: Option<CollectionChoice>,
    pub options: Vec<CollectionOption>,
    #[serde(skip)]
    sent_video: bool,
    #[serde(skip)]
    video_key: String,
    #[serde(skip)]
    covers: Vec<CoverSnapshot>,
    #[serde(skip)]
    verified_text: Option<(String, String, Vec<String>)>,
    #[serde(skip)]
    account_confirmed: bool,
    #[serde(skip)]
    cover_previews: Vec<(String, serde_json::Value)>,
    #[serde(skip)]
    cover_pending: bool,
    #[serde(skip)]
    collection_authorized: bool,
}

impl Session {
    fn new(run_id: u64, task_id: String) -> Self {
        Self {
            run_id,
            task_id,
            status: "running".into(),
            step: "connect".into(),
            message: "正在连接抖音…".into(),
            waiting_for: None,
            account: None,
            completed: vec![],
            manual: vec![],
            collection: None,
            options: vec![],
            sent_video: false,
            video_key: String::new(),
            covers: vec![],
            verified_text: None,
            account_confirmed: false,
            cover_previews: vec![],
            cover_pending: false,
            collection_authorized: false,
        }
    }
    fn done(&mut self, field: &str, manual: bool) {
        if !self.completed.iter().any(|v| v == field) {
            self.completed.push(field.into());
        }
        if manual && !self.manual.iter().any(|v| v == field) {
            self.manual.push(field.into());
        }
    }
    fn wait(&mut self, reason: &str, message: &str) {
        self.completed.retain(|field| field != reason);
        self.manual.retain(|field| field != reason);
        self.status = "waiting".into();
        self.waiting_for = Some(reason.into());
        self.message = message.into();
    }
    fn reset_page_proofs(&mut self) {
        self.sent_video = false;
        self.video_key.clear();
        self.covers.clear();
        self.verified_text = None;
        self.account_confirmed = false;
        self.completed.clear();
        self.manual.clear();
        self.cover_previews.clear();
        self.cover_pending = false;
        self.collection = None;
        self.options.clear();
        self.collection_authorized = false;
    }
    fn use_account(
        &mut self,
        observed: &Account,
        confirmed: Option<&Account>,
        expected: Option<&Account>,
        reuse_automatic_account: bool,
    ) -> bool {
        if expected.is_some() && !same_account(expected, Some(observed)) {
            self.reset_page_proofs();
            self.account = Some(observed.clone());
            self.wait(
                "account",
                "当前抖音账号与自动流程启动时不同，请恢复原账号；不会上传到另一账号。",
            );
            return false;
        }
        if !same_account(self.account.as_ref(), Some(observed)) {
            self.reset_page_proofs();
        }
        if !self.account_confirmed {
            if let Some(account) = confirmed
                .filter(|a| same_account(Some(a), Some(observed)))
                .or_else(|| expected.filter(|_| reuse_automatic_account))
            {
                self.account = Some(account.clone());
                self.account_confirmed = true;
            } else {
                self.account = Some(observed.clone());
                self.wait("account", "请在官方窗口核对账号，并确认使用这个账号继续。");
                return false;
            }
        }
        true
    }
    fn restore_collection(
        &mut self,
        choice: CollectionChoice,
        expected: Option<&Account>,
        automatic_unbound: bool,
    ) {
        if !self.account_confirmed {
            return;
        }
        let Some(account) = self.account.as_ref() else {
            return;
        };
        if automatic_unbound
            && expected.is_none()
            && choice.account_id.is_none()
            && choice.account_name.is_empty()
        {
            self.collection = Some(CollectionChoice {
                account_id: account.id.clone(),
                account_name: account.name.clone(),
                id: None,
                name: choice.name,
            });
            self.collection_authorized = true;
            return;
        }
        if choice.account_id == account.id
            && match expected {
                Some(expected) => same_account(Some(expected), Some(account)),
                None => choice.account_id.is_some(),
            }
        {
            self.collection = Some(choice);
            self.collection_authorized = expected.is_some();
        }
    }
    fn validate_decision(&self, run_id: u64, stopped: bool) -> Result<(), String> {
        if self.run_id != run_id || self.status != "waiting" || stopped {
            return Err("此操作已过期，请重新读取当前进度。".into());
        }
        Ok(())
    }
}

pub(super) fn window_closed(app: &AppHandle, publisher: &DouyinPublisher) {
    publisher.stopped.store(true, Ordering::SeqCst);
    if let Ok(mut confirmed) = publisher.confirmed.lock() {
        *confirmed = None;
    }
    if let Ok(mut task) = publisher.task.lock() {
        *task = None;
    }
    if let Ok(mut active) = publisher.session.lock() {
        if let Some(session) = active.as_mut() {
            session.reset_page_proofs();
            session.status = "stopped".into();
            session.waiting_for = None;
            session.message = "发布窗口已关闭，重新开始后需要核对账号和已有草稿。".into();
            let _ = app.emit_to("main", "douyin-progress", &*session);
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Decision {
    Account {
        name: String,
    },
    ExistingVideo,
    Processing,
    Page,
    Text,
    Covers,
    Settings,
    Collection {
        name: Option<String>,
        remember: bool,
        manual: bool,
    },
}

fn current(publisher: &DouyinPublisher) -> Result<Option<Session>, String> {
    Ok(publisher.session.lock().map_err(|e| e.to_string())?.clone())
}

pub(crate) fn automation_session(publisher: &DouyinPublisher) -> Result<Option<Session>, String> {
    current(publisher)
}

pub(crate) fn can_resume_automation_session(
    publisher: &DouyinPublisher,
    session: &Session,
) -> Result<bool, String> {
    let attached = publisher
        .task
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .is_some_and(|task| task.task_id == session.task_id);
    Ok(session.waiting_for.as_deref() == Some("account")
        || (attached && matches!(session.status.as_str(), "failed" | "stopped")))
}

pub(crate) fn is_window_busy_for_other_task(
    publisher: &DouyinPublisher,
    task_id: &str,
) -> Result<bool, String> {
    let bound_other = publisher
        .task
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .is_some_and(|task| task.task_id != task_id);
    if bound_other {
        return Ok(true);
    }
    if publisher.operation.try_lock().is_err() {
        let same_task = publisher
            .session
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .is_some_and(|session| session.task_id == task_id);
        return Ok(!same_task);
    }
    Ok(false)
}

pub(crate) async fn require_automation_account(
    app: &AppHandle,
    window: &WebviewWindow,
    publisher: &DouyinPublisher,
) -> Result<Account, String> {
    let _operation = publisher
        .operation
        .try_lock()
        .map_err(|_| "正在核对抖音账号，请稍后开始。")?;
    let account = publisher
        .confirmed
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("请先打开抖音窗口、登录并确认本次自动制作使用的账号。")?;
    if publisher.task.lock().map_err(|e| e.to_string())?.is_some() {
        return Err("抖音窗口仍绑定其他发布任务，请先完成原任务并关闭窗口。".into());
    }
    publisher.stopped.store(false, Ordering::SeqCst);
    let observed = read_automation_account(app, window, publisher).await?;
    if !same_account(Some(&account), Some(&observed)) {
        *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
        return Err("账号已变化，请在开始区域重新读取并确认；尚未开始制作。".into());
    }
    Ok(account)
}

#[tauri::command]
pub async fn prepare_automation_account(
    app: AppHandle,
    window: WebviewWindow,
    publisher: tauri::State<'_, DouyinPublisher>,
) -> Result<Account, String> {
    local_main(&window)?;
    let _operation = publisher
        .operation
        .try_lock()
        .map_err(|_| "正在核对抖音账号，请稍后再试。")?;
    if publisher.task.lock().map_err(|e| e.to_string())?.is_some() {
        return Err("请先完成当前抖音任务。".into());
    }
    publisher.stopped.store(false, Ordering::SeqCst);
    *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
    open_douyin_window(app.clone(), window.clone(), publisher.clone()).await?;
    let mut account = read_automation_account(&app, &window, &publisher).await?;
    if account.name.is_empty() {
        account.name = app.state::<Database>().douyin_account_name()?;
    }
    Ok(account)
}

async fn read_automation_account(
    app: &AppHandle,
    window: &WebviewWindow,
    publisher: &DouyinPublisher,
) -> Result<Account, String> {
    let mut page = inspect_douyin_window(app.clone(), window.clone()).await?;
    if !page.blocked && page.kind == "home" {
        publish_window(app)?
            .navigate(
                "https://creator.douyin.com/creator-micro/content/upload"
                    .parse()
                    .unwrap(),
            )
            .map_err(|e| e.to_string())?;
    }
    if !page.blocked && (page.kind == "home" || (page.kind == "upload" && !page.upload_ready)) {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            page = inspect_douyin_window(app.clone(), window.clone()).await?;
            if upload_navigation_finished(&page) {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("发布视频入口加载超时，请检查官方窗口后重新读取账号。".into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }
    if page.login_visible {
        *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
    }
    if !page.authenticated || page.login_visible || !page.online {
        return Err("请在打开的抖音窗口登录后，再读取账号。".into());
    }
    if page.kind != "upload" || !page.upload_ready || page.blocked {
        return Err("抖音页面已有草稿或不在空白上传页，请先处理原内容。".into());
    }
    page.account
        .ok_or_else(|| "无法识别当前账号，请在官方窗口检查。".into())
}

#[tauri::command]
pub async fn confirm_automation_account(
    app: AppHandle,
    window: WebviewWindow,
    publisher: tauri::State<'_, DouyinPublisher>,
    expected: Account,
) -> Result<Account, String> {
    local_main(&window)?;
    let _operation = publisher
        .operation
        .try_lock()
        .map_err(|_| "正在核对抖音账号，请稍后再试。")?;
    if publisher.task.lock().map_err(|e| e.to_string())?.is_some() {
        return Err("请先完成当前抖音任务。".into());
    }
    *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
    let mut observed = read_automation_account(&app, &window, &publisher).await?;
    if !same_account(Some(&expected), Some(&observed)) {
        return Err("账号已变化，请重新读取并核对。".into());
    }
    app.state::<Database>()
        .save_douyin_account_name(&expected.name)?;
    observed.name = expected.name.trim().into();
    *publisher.confirmed.lock().map_err(|e| e.to_string())? = Some(observed.clone());
    Ok(observed)
}

fn resumable_session(
    publisher: &DouyinPublisher,
    snapshot: &PublishSnapshot,
) -> Result<Option<Session>, String> {
    Ok(current(publisher)?.filter(|session| {
        session.task_id == snapshot.task_id
            && ["running", "waiting", "review"].contains(&session.status.as_str())
            && session.waiting_for.as_deref() != Some("account")
            && running(publisher, snapshot).is_ok()
    }))
}

fn publish(app: &AppHandle, publisher: &DouyinPublisher, session: &Session) -> Result<(), String> {
    let mut active = publisher.session.lock().map_err(|e| e.to_string())?;
    if active.as_ref().is_some_and(|s| s.run_id != session.run_id) {
        return Err("此运行已经结束，请重新读取进度。".into());
    }
    let ready = session.status == "review"
        && active
            .as_ref()
            .is_none_or(|previous| previous.status != "review");
    *active = Some(session.clone());
    let _ = app.emit_to("main", "douyin-progress", session);
    if ready {
        crate::completion::notify(
            app,
            &format!("{}:{}", session.task_id, session.run_id),
            crate::completion::Completion::PublishReady,
        );
    }
    Ok(())
}

#[tauri::command]
pub fn douyin_session(
    window: WebviewWindow,
    publisher: tauri::State<'_, DouyinPublisher>,
) -> Result<Option<Session>, String> {
    local_main(&window)?;
    current(&publisher)
}

#[tauri::command]
pub async fn start_douyin_task(
    app: AppHandle,
    window: WebviewWindow,
    database: tauri::State<'_, Database>,
    publisher: tauri::State<'_, DouyinPublisher>,
    id: String,
) -> Result<Session, String> {
    start_task(app, window, database, publisher, id, None).await
}

pub(crate) async fn start_task(
    app: AppHandle,
    window: WebviewWindow,
    database: tauri::State<'_, Database>,
    publisher: tauri::State<'_, DouyinPublisher>,
    id: String,
    submit_run: Option<&AutomationRun>,
) -> Result<Session, String> {
    local_main(&window)?;
    if !cfg!(windows) {
        return Err("应用内抖音辅助发布目前仅支持 Windows，请使用任务包。".into());
    }
    let _operation = match publisher.operation.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            return current(&publisher)?
                .filter(|s| s.task_id == id)
                .ok_or("另一个任务正在执行。".into())
        }
    };
    if let Some(session) = current(&publisher)? {
        if session.task_id != id && publisher.task.lock().map_err(|e| e.to_string())?.is_some() {
            return Err(
                "另一个任务仍绑定官方页面，请先记录实际结果或关闭发布窗口后处理下一篇。".into(),
            );
        }
    }
    database.renew_automatic_schedule(&id)?;
    let mut snapshot = database.publish_snapshot(&id).or_else(|_| {
        database.prepare_publish_task(&id)?;
        database.publish_snapshot(&id)
    })?;
    if snapshot.input.platform != "douyin" {
        return Err("此任务属于快手，请在快手创作者服务平台发布。".into());
    }
    if let Some(session) = resumable_session(&publisher, &snapshot)? {
        open_douyin_window(app, window, publisher.clone()).await?;
        return Ok(session);
    }
    let mut previous = current(&publisher)?;
    if publisher
        .task
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .is_some_and(|expected| expected != &snapshot)
    {
        previous = None;
    }
    let run_id = publisher.sequence.fetch_add(1, Ordering::SeqCst) + 1;
    let mut session = previous
        .filter(|s| s.task_id == id)
        .unwrap_or_else(|| Session::new(run_id, id));
    session.run_id = run_id;
    session.status = "running".into();
    session.waiting_for = None;
    publisher.stopped.store(false, Ordering::SeqCst);
    *publisher.task.lock().map_err(|e| e.to_string())? = Some(snapshot.clone());
    *publisher.session.lock().map_err(|e| e.to_string())? = Some(session.clone());
    if let Err(error) = open_douyin_window(app.clone(), window.clone(), publisher.clone()).await {
        session.status = "failed".into();
        session.message = error;
        publish(&app, &publisher, &session)?;
        return Ok(session);
    }
    execute(
        &app,
        &window,
        &database,
        &publisher,
        &mut snapshot,
        &mut session,
        submit_run,
    )
    .await;
    if session.status == "submitted" {
        publisher.release_task(&session.task_id);
    }
    Ok(session)
}

#[tauri::command]
pub async fn continue_douyin_task(
    app: AppHandle,
    window: WebviewWindow,
    database: tauri::State<'_, Database>,
    publisher: tauri::State<'_, DouyinPublisher>,
    run_id: u64,
    decision: Decision,
) -> Result<Session, String> {
    local_main(&window)?;
    let _operation = publisher
        .operation
        .try_lock()
        .map_err(|_| "正在执行，请等待当前操作。")?;
    let mut session = current(&publisher)?.ok_or("没有等待中的辅助任务。")?;
    session.validate_decision(run_id, publisher.stopped.load(Ordering::SeqCst))?;
    let mut snapshot = database.publish_snapshot_during_upload(&session.task_id)?;
    running(&publisher, &snapshot)?;
    let publish_window = publish_window(&app)?;
    let page = inspect_douyin_window(app.clone(), window.clone()).await?;
    if !page.online || page.login_visible || !page.authenticated {
        return Err("请先恢复网络并在官方页登录。".into());
    }
    let account = page
        .account
        .as_ref()
        .ok_or("无法识别当前账号，请在官方窗口核对。")?;
    let reason = session.waiting_for.as_deref().unwrap_or_default();
    if reason != "account" && !same_account(session.account.as_ref(), Some(account)) {
        session.reset_page_proofs();
        session.account = Some(account.clone());
        session.wait("account", "账号已变化，请重新核对；不会沿用原账号的合集。");
        publish(&app, &publisher, &session)?;
        return Ok(session);
    }
    match decision {
        Decision::Account { name } if reason == "account" => {
            if let Some(expected) = session.account.as_ref() {
                if !same_account(Some(expected), Some(account)) {
                    return Err("账号在确认期间已变化，请重新开始核对。".into());
                }
            }
            database.save_douyin_account_name(&name)?;
            let mut confirmed = account.clone();
            confirmed.name = name.trim().into();
            session.account = Some(confirmed.clone());
            session.account_confirmed = true;
            *publisher.confirmed.lock().map_err(|e| e.to_string())? = Some(confirmed);
        }
        Decision::ExistingVideo if reason == "video" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            database.mark_publish_task_upload_started(&snapshot.task_id, true)?;
            session.sent_video = true;
            session.video_key = editor.video_key;
        }
        Decision::Processing if reason == "processing" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            if page.uploading || page.processing {
                return Err("平台仍在上传或处理中，请稍后核对。".into());
            }
            verify_video(&session, &editor)?;
            session.done("video", true);
        }
        Decision::Text if reason == "text" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            verify_video(&session, &editor)?;
            session.verified_text = Some((editor.title, editor.description, editor.topics));
            session.done("text", true);
        }
        Decision::Covers if reason == "covers" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            verify_video(&session, &editor)?;
            if editor.cover_dialog
                || editor.covers.len() != 2
                || editor.covers.iter().any(|c| !c.selected)
            {
                return Err("请先在官方页确认两张封面并关闭弹窗。".into());
            }
            session.covers = editor.covers;
            session.done("covers", true);
            session.cover_previews.clear();
            session.cover_pending = false;
        }
        Decision::Collection {
            name,
            remember,
            manual,
        } if reason == "collection" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            verify_video(&session, &editor)?;
            if !manual {
                let mut options = read_collections(&publish_window).await?;
                if name.is_some() && options.available && !options.matches_choice(name.as_deref()) {
                    options =
                        load_collection_options(&publish_window, &publisher, &snapshot).await?;
                }
                options.validate_choice(name.as_deref(), false)?;
            }
            let account = session.account.as_ref().ok_or("请先确认账号。")?;
            let choice = CollectionChoice {
                account_id: account.id.clone(),
                account_name: account.name.clone(),
                id: None,
                name,
            };
            running(&publisher, &snapshot)?;
            database.save_douyin_collection(&session.task_id, &choice, remember)?;
            session.collection = Some(choice);
            session.collection_authorized = true;
            session.completed.retain(|s| s != "collection");
            session.manual.retain(|s| s != "collection");
            if manual {
                session.done("collection", true);
            }
        }
        Decision::Settings if reason == "settings" => {
            let editor = read_video_editor(&publish_window, &publisher, &snapshot).await?;
            verify_video(&session, &editor)?;
            if read_settings(&publish_window)
                .await?
                .has_conflict(&snapshot.input)
            {
                return Err(
                    "官方页保存权限或发布时间与本次任务不同，请先按任务设置后再确认。".into(),
                );
            }
            session.done("settings", true);
        }
        Decision::Page if reason == "text" => session.verified_text = None,
        Decision::Page if reason == "page" || reason == "collection" || reason == "settings" => {}
        _ => return Err("此决定不适用于当前步骤。".into()),
    }
    session.status = "running".into();
    session.waiting_for = None;
    execute(
        &app,
        &window,
        &database,
        &publisher,
        &mut snapshot,
        &mut session,
        None,
    )
    .await;
    Ok(session)
}

fn same_account(a: Option<&Account>, b: Option<&Account>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => match (&a.id, &b.id) {
            (Some(a), Some(b)) => a == b,
            _ => !a.key.is_empty() && a.key != "0" && a.key == b.key,
        },
        _ => false,
    }
}

fn verify_video(session: &Session, editor: &EditorSnapshot) -> Result<(), String> {
    if session.video_key.is_empty() || editor.video_key != session.video_key {
        return Err("网页视频身份无法与当前会话核对，请停止后重新确认视频。".into());
    }
    Ok(())
}

async fn read_video_editor(
    window: &WebviewWindow,
    publisher: &DouyinPublisher,
    snapshot: &PublishSnapshot,
) -> Result<EditorSnapshot, String> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        running(publisher, snapshot)?;
        let editor: EditorSnapshot =
            serde_json::from_value(page_action(window, "read", json!({"video":true})).await?)
                .map_err(|_| "无法回读视频预览，请人工检查。")?;
        if editor.video_preview && !editor.video_key.is_empty() {
            return Ok(editor);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err("视频预览尚未就绪，请在官方页打开“预览视频”后重试。".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}

async fn read_collections(window: &WebviewWindow) -> Result<Collections, String> {
    serde_json::from_value(page_action(window, "collections", json!({})).await?)
        .map_err(|_| "无法回读合集。".into())
}

async fn read_settings(window: &WebviewWindow) -> Result<PublishSettings, String> {
    serde_json::from_value(page_action(window, "settings", json!({})).await?)
        .map_err(|_| "无法读取官方页发布设置。".into())
}

async fn load_collection_options(
    window: &WebviewWindow,
    publisher: &DouyinPublisher,
    snapshot: &PublishSnapshot,
) -> Result<Collections, String> {
    const MAX_COLLECTION_SCROLL_STEPS: usize = 40;
    running(publisher, snapshot)?;
    page_action(window, "openCollections", json!({})).await?;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut current = loop {
        running(publisher, snapshot)?;
        let collections = read_collections(window).await?;
        if collections.loaded || !collections.available || tokio::time::Instant::now() >= deadline {
            break collections;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    };
    if !current.available || current.max_scroll <= 0.0 {
        return Ok(current);
    }
    if current.scroll_top > 0.0 {
        running(publisher, snapshot)?;
        page_action(window, "scrollCollections", json!({"top": 0.0})).await?;
        tokio::time::sleep(std::time::Duration::from_millis(180)).await;
        current = read_collections(window).await?;
    }
    if !current.available || !current.loaded {
        return Ok(current);
    }
    let mut merged = current.clone();
    merged.options.clear();
    merged.option_keys.clear();
    merged.option_positions.clear();
    let mut seen = std::collections::HashSet::new();
    merged.merge_page(&mut seen, &current);
    for _ in 0..MAX_COLLECTION_SCROLL_STEPS {
        if current.scroll_top + 1.0 >= current.max_scroll {
            break;
        }
        let previous_top = current.scroll_top;
        running(publisher, snapshot)?;
        page_action(window, "scrollCollections", json!({"step": true})).await?;
        tokio::time::sleep(std::time::Duration::from_millis(180)).await;
        current = read_collections(window).await?;
        if !current.available {
            break;
        }
        merged.merge_page(&mut seen, &current);
        if (current.scroll_top - previous_top).abs() < 1.0 {
            break;
        }
    }
    merged.scroll_top = current.scroll_top;
    merged.max_scroll = current.max_scroll;
    Ok(merged)
}

async fn execute(
    app: &AppHandle,
    main: &WebviewWindow,
    database: &Database,
    publisher: &DouyinPublisher,
    snapshot: &mut PublishSnapshot,
    session: &mut Session,
    submit_run: Option<&AutomationRun>,
) {
    let result = drive(
        app, main, database, publisher, snapshot, session, submit_run,
    )
    .await;
    if let Err(error) = result {
        session.status = if publisher.stopped.load(Ordering::SeqCst) {
            "stopped"
        } else {
            "failed"
        }
        .into();
        session.waiting_for = None;
        session.message = error;
    }
    if publisher.task.lock().is_ok_and(|task| task.is_none()) {
        session.reset_page_proofs();
    }
    let _ = publish(app, publisher, session);
}

fn upload_navigation_finished(page: &DouyinPage) -> bool {
    page.login_visible
        || page.blocked
        || !page.online
        || page.kind == "draft"
        || (page.kind == "upload" && page.upload_ready)
        || (page.kind == "editor" && page.editor_ready)
}

const MAX_UPLOAD_NAV_ATTEMPTS: usize = 2;

#[derive(Debug, PartialEq, Eq)]
enum UploadNavAction {
    Proceed,
    Navigate,
    WaitManual,
}

fn upload_navigation_action(page: &DouyinPage, attempts: usize) -> UploadNavAction {
    if !page.blocked && (page.kind == "home" || (page.kind == "upload" && !page.upload_ready)) {
        if attempts >= MAX_UPLOAD_NAV_ATTEMPTS {
            UploadNavAction::WaitManual
        } else {
            UploadNavAction::Navigate
        }
    } else {
        UploadNavAction::Proceed
    }
}

fn is_dialog_blocked_error(error: &str) -> bool {
    error.contains("弹窗")
}

async fn drive(
    app: &AppHandle,
    main: &WebviewWindow,
    database: &Database,
    publisher: &DouyinPublisher,
    snapshot: &mut PublishSnapshot,
    session: &mut Session,
    submit_run: Option<&AutomationRun>,
) -> Result<(), String> {
    let mut nav_attempts = 0usize;
    let (page, window) = loop {
        running(publisher, snapshot)?;
        session.step = "connect".into();
        session.message = "正在连接抖音，未登录时请在官方窗口扫码…".into();
        publish(app, publisher, session)?;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(600);
        let page = loop {
            running(publisher, snapshot)?;
            let page = inspect_douyin_window(app.clone(), main.clone()).await?;
            if !page.open {
                return Err("发布窗口已关闭。".into());
            }
            if !page.online {
                session.wait("page", "网络不可用，请恢复网络后继续。");
                return Ok(());
            }
            if page.authenticated && !page.login_visible {
                break page;
            }
            if page.login_visible {
                session.account_confirmed = false;
                *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("等待登录超时，请重新开始。".into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(750)).await;
        };
        let window = publish_window(app)?;
        match upload_navigation_action(&page, nav_attempts) {
            UploadNavAction::Navigate => {
                nav_attempts += 1;
                running(publisher, snapshot)?;
                session.message = "正在打开发布视频入口，等待上传页面就绪…".into();
                publish(app, publisher, session)?;
                if page.kind == "home" {
                    window
                        .navigate(
                            "https://creator.douyin.com/creator-micro/content/upload"
                                .parse()
                                .unwrap(),
                        )
                        .map_err(|e| e.to_string())?;
                }
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
                loop {
                    running(publisher, snapshot)?;
                    let next = inspect_douyin_window(app.clone(), main.clone()).await?;
                    if upload_navigation_finished(&next) {
                        break;
                    }
                    if tokio::time::Instant::now() >= deadline {
                        return Err(
                            "发布视频入口或上传控件加载超时，请在官方窗口检查后重新开始。".into(),
                        );
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
            UploadNavAction::WaitManual => {
                session.wait(
                    "page",
                    "多次尝试进入抖音上传页仍未就绪，请在官方窗口手动进入发布视频页后继续。",
                );
                return Ok(());
            }
            UploadNavAction::Proceed => break (page, window),
        }
    };
    let account = page
        .account
        .as_ref()
        .ok_or("无法识别账号，请在官方窗口检查。")?;
    let automatic_target = database.automation_publish_target(&session.task_id)?;
    let is_automatic = automatic_target.is_some();
    let automatic_account = automatic_target.and_then(|target| target.account);
    let automatic_unbound = is_automatic && automatic_account.is_none();
    let confirmed = publisher
        .confirmed
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let reuse_account = automatic_account.is_some() && database.automation_account_reuse()?;
    if !session.use_account(
        account,
        confirmed.as_ref(),
        automatic_account.as_ref(),
        reuse_account,
    ) {
        if let Some(account) = session.account.as_mut().filter(|a| a.name.is_empty()) {
            account.name = database.douyin_account_name()?;
        }
        return Ok(());
    }
    if reuse_account {
        *publisher.confirmed.lock().map_err(|e| e.to_string())? = session.account.clone();
    }
    session.done("connect", false);
    if session.cover_pending {
        session.wait(
            "covers",
            "上次封面发送结果尚未确认。请在官方页检查并完成双封面后采用网页结果，不会重复上传。",
        );
        return Ok(());
    }
    let own_cover_dialog =
        !session.cover_previews.is_empty() && page.editor.as_ref().is_some_and(|e| e.cover_dialog);
    if page.kind == "draft" || page.kind == "unknown" || (page.blocked && !own_cover_dialog) {
        session.wait(
            "page",
            "抖音有未完成草稿、弹窗或未知页面，请查看处理后继续；已有内容会保留。",
        );
        return Ok(());
    }
    session.step = "video".into();
    if page.kind == "upload" {
        if session.sent_video {
            session.wait(
                "page",
                "当前会话已发送过视频，请在官方页核对结果，不会重复上传。",
            );
            return Ok(());
        }
        session.message = "正在发送当前任务成片…".into();
        publish(app, publisher, session)?;
        verify_snapshot(
            &database.publish_snapshot_during_upload(&snapshot.task_id)?,
            snapshot,
        )?;
        ensure_account(app, main, session).await?;
        running(publisher, snapshot)?;
        database.mark_publish_task_upload_started(&snapshot.task_id, false)?;
        session.sent_video = true; // Reserve before dispatch; timeout cannot prove that dispatch failed.
        publish(app, publisher, session)?;
        set_local_file(
            &window,
            "videoInput",
            None,
            &snapshot.video,
            publisher,
            snapshot,
        )
        .await?;
    } else if !session.sent_video {
        session.wait(
            "video",
            "网页已有视频，无法证明属于本任务。请核对成片后确认；不会重传或清空草稿。",
        );
        return Ok(());
    }
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(1800);
    let editor = loop {
        running(publisher, snapshot)?;
        let page = inspect_douyin_window(app.clone(), main.clone()).await?;
        if !page.online
            || page.login_visible
            || !same_account(session.account.as_ref(), page.account.as_ref())
        {
            if page.login_visible
                || (page.authenticated
                    && !same_account(session.account.as_ref(), page.account.as_ref()))
            {
                session.account_confirmed = false;
                *publisher.confirmed.lock().map_err(|e| e.to_string())? = None;
            }
            session.wait("page", "网络或账号已变化，请检查后继续核对。");
            return Ok(());
        }
        session.message = if page.uploading {
            "视频上传中…"
        } else if page.processing {
            "平台正在处理视频…"
        } else {
            "等待平台确认上传和处理…"
        }
        .into();
        publish(app, publisher, session)?;
        if page.blocked && !own_cover_dialog {
            session.wait(
                "page",
                "检测到官方页弹窗，请先关闭弹窗后继续核对；已上传的视频会保留。",
            );
            return Ok(());
        }
        if let Some(editor) = page.editor {
            if editor.cover_dialog && !own_cover_dialog {
                session.wait("page", "请先关闭官方页弹窗后继续。");
                return Ok(());
            }
            if editor.video_preview && !editor.video_key.is_empty() {
                if session.video_key.is_empty() {
                    session.video_key = editor.video_key.clone();
                } else {
                    verify_video(session, &editor)?;
                }
                if !page.uploading
                    && !page.processing
                    && (session.completed.iter().any(|v| v == "video") || page.processed)
                {
                    session.done("video", false);
                    break editor;
                }
                if !page.uploading && !page.processing {
                    session.wait("processing", "预览已可播放，但平台完成信号尚无法自动核实。请核对上传及处理均完成后继续。");
                    return Ok(());
                }
            } else if !page.uploading && !page.processing {
                running(publisher, snapshot)?;
                if let Err(error) = page_action(&window, "previewVideo", json!({})).await {
                    if is_dialog_blocked_error(&error) {
                        session.wait(
                            "page",
                            "检测到官方页弹窗，请先关闭弹窗后继续核对；已上传的视频会保留。",
                        );
                        return Ok(());
                    }
                    return Err(error);
                }
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err("等待视频处理超时，已保留页面，不会重新上传。".into());
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    };
    session.step = "text".into();
    session.message = "正在填写并回读发布内容…".into();
    publish(app, publisher, session)?;
    if let Some((title, description, topics)) = &session.verified_text {
        if &editor.title != title || &editor.description != description || &editor.topics != topics
        {
            session.wait(
                "text",
                "网页文案已被修改。可保留并采用网页结果，或停止后人工处理。",
            );
            return Ok(());
        }
    } else {
        let description = [&snapshot.input.description, &snapshot.input.tags]
            .into_iter()
            .filter(|v| !v.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n\n");
        if (!editor.title.is_empty() && editor.title != snapshot.input.title)
            || (!editor.description.is_empty()
                && normalize_editor_text(&editor.description)
                    != normalize_editor_text(&description))
        {
            session.wait(
                "text",
                "网页已有不同文案。可明确采用网页结果，或停止后人工处理。",
            );
            return Ok(());
        }
        ensure_account(app, main, session).await?;
        running(publisher, snapshot)?;
        let prepared = page_action(
            &window,
            "prepareText",
            serde_json::to_value(&snapshot.input).map_err(|e| e.to_string())?,
        )
        .await?;
        if prepared["needsInput"] == true {
            let text = prepared["text"]
                .as_str()
                .ok_or("抖音编辑器未返回待填写正文。")?;
            running(publisher, snapshot)?;
            crate::webview_host::call(&window, "Input.insertText", json!({ "text": text })).await?;
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let result = async {
            let tags = snapshot.input.tags.split_whitespace().collect::<Vec<_>>();
            for (index, tag) in tags.iter().enumerate() {
                session.message = format!("正在确认话题 {tag}（{}/{}）…", index + 1, tags.len());
                publish(app, publisher, session)?;
                ensure_account(app, main, session).await?;
                running(publisher, snapshot)?;
                let occurrence = tags[..=index].iter().filter(|name| *name == tag).count();
                let prepared = page_action(
                    &window,
                    "prepareTopic",
                    json!({"tag":tag,"occurrence":occurrence}),
                )
                .await?;
                if prepared["confirmed"] == true {
                    continue;
                }
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
                let mut selected = false;
                loop {
                    running(publisher, snapshot)?;
                    let editor = read_editor(&window).await?;
                    if editor.topics.iter().filter(|name| name.as_str() == *tag).count()
                        >= occurrence
                    {
                        break;
                    }
                    if tokio::time::Instant::now() >= deadline {
                        return Err(format!("话题 {tag} 未能自动确认，请在官方页选择同名话题后重试，或核对并采用网页结果。已填写内容保留。"));
                    }
                    if !selected {
                        running(publisher, snapshot)?;
                        selected = page_action(&window, "selectTopic", json!({"tag":tag}))
                            .await?["selected"]
                            == true;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                }
            }
            let editor = read_editor(&window).await?;
            verify_editor(&editor, snapshot)?;
            Ok::<_, String>(editor)
        }
        .await;
        running(publisher, snapshot)?;
        let editor = match result {
            Ok(editor) => editor,
            Err(error) => {
                session.wait("text", &error);
                return Ok(());
            }
        };
        session.verified_text = Some((editor.title, editor.description, editor.topics));
        session.done("text", false);
    }
    session.step = "covers".into();
    session.message = "正在设置并核对双封面…".into();
    publish(app, publisher, session)?;
    let editor = read_editor(&window).await?;
    if !session.covers.is_empty() {
        if editor.covers != session.covers {
            session.wait(
                "covers",
                "封面已变化或身份无法核对，请在官方页确认双封面后采用网页结果。",
            );
            return Ok(());
        }
    } else if editor.covers.iter().any(|c| c.selected) && session.cover_previews.is_empty() {
        session.wait(
            "covers",
            "网页已有封面，来源尚未核对。请检查两张封面后采用网页结果；不会覆盖。",
        );
        return Ok(());
    } else {
        for ratio in ["landscape", "portrait"] {
            running(publisher, snapshot)?;
            verify_snapshot(
                &database.publish_snapshot_during_upload(&snapshot.task_id)?,
                snapshot,
            )?;
            ensure_account(app, main, session).await?;
            running(publisher, snapshot)?;
            let has_dialog = read_editor(&window).await?.cover_dialog;
            page_action(
                &window,
                if has_dialog {
                    "switchCover"
                } else {
                    "openCover"
                },
                json!({"ratio":ratio}),
            )
            .await?;
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            running(publisher, snapshot)?;
            let before = page_action(&window, "coverReady", json!({"ratio":ratio})).await?;
            if let Some((_, expected)) = session
                .cover_previews
                .iter()
                .find(|(saved, _)| saved == ratio)
            {
                if before["ready"] != true || &before["previewKey"] != expected {
                    session.wait("covers", "已填写封面的预览身份发生变化，请人工核对双封面。");
                    return Ok(());
                }
                continue;
            }
            session.cover_pending = true;
            publish(app, publisher, session)?;
            set_local_file(
                &window,
                "coverInput",
                Some(ratio),
                if ratio == "landscape" {
                    &snapshot.landscape
                } else {
                    &snapshot.portrait
                },
                publisher,
                snapshot,
            )
            .await?;
            let Some(preview_key) =
                wait_cover(&window, publisher, snapshot, ratio, &before["previewKey"]).await?
            else {
                let label = if ratio == "landscape" {
                    "横封面"
                } else {
                    "竖封面"
                };
                session.wait(
                    "covers",
                    &format!("未能自动核对{label}预览。请在抖音窗口检查双封面并点击完成，再采用网页结果。"),
                );
                return Ok(());
            };
            session.cover_previews.push((ratio.into(), preview_key));
            session.cover_pending = false;
            publish(app, publisher, session)?;
        }
        running(publisher, snapshot)?;
        ensure_account(app, main, session).await?;
        running(publisher, snapshot)?;
        page_action(&window, "confirmCover", json!({})).await?;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(120);
        loop {
            running(publisher, snapshot)?;
            let editor = read_editor(&window).await?;
            if !editor.cover_dialog
                && editor.covers.len() == 2
                && editor.covers.iter().all(|c| c.selected)
            {
                session.covers = editor.covers;
                if session.covers.iter().any(|c| c.preview.is_empty()) {
                    session.wait(
                        "covers",
                        "封面已保存，但预览身份无法自动核对，请在官方页检查两张封面后确认。",
                    );
                    return Ok(());
                }
                session.done("covers", false);
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("封面保存尚未确认，请检查官方页，重试时会保留已有封面。".into());
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }
    session.step = "collection".into();
    session.message = "正在核对目标合集…".into();
    publish(app, publisher, session)?;
    ensure_account(app, main, session).await?;
    if session.collection.is_none() {
        let saved = database.douyin_collection(&session.task_id)?;
        let had_choice = saved.is_some();
        if let Some(choice) = saved {
            session.restore_collection(choice, automatic_account.as_ref(), automatic_unbound);
        }
        if session.collection.is_none() && !had_choice {
            let account = session.account.as_ref().unwrap();
            if let Some(id) = account.id.as_ref() {
                session.collection = database.default_douyin_collection(id)?;
                if let Some(choice) = &session.collection {
                    database.save_douyin_collection(&session.task_id, choice, false)?;
                }
            }
        }
    }
    let mut collections = read_collections(&window).await?;
    if session.collection.is_none()
        && collections.available
        && collections.selected.is_none()
        && is_automatic
    {
        let account = session.account.as_ref().ok_or("账号尚未核对。")?;
        session.collection = Some(CollectionChoice {
            account_id: account.id.clone(),
            account_name: account.name.clone(),
            id: None,
            name: None,
        });
    }
    if !session.manual.iter().any(|s| s == "collection") {
        let require_unique = is_automatic
            && !session.completed.iter().any(|field| field == "collection")
            && session
                .collection
                .as_ref()
                .is_some_and(|choice| choice.name.is_some());
        if collections.available
            && (require_unique
                || !session
                    .collection
                    .as_ref()
                    .is_some_and(|c| collections.matches_choice(c.name.as_deref())))
        {
            collections = load_collection_options(&window, publisher, snapshot).await?;
            session.options = collections.options.clone();
        }
        let changed = session
            .collection
            .as_ref()
            .is_some_and(|choice| collections.selected != choice.name);
        if changed && collections.selected.is_some() && !session.collection_authorized {
            session.completed.retain(|s| s != "collection");
            session.wait(
                "collection",
                "网页合集与目标不同，请重新选择或人工确认，已有选择会保留。",
            );
            return Ok(());
        }
        session.completed.retain(|s| s != "collection");
        if let Some(choice) = &session.collection {
            if let Err(message) =
                collections.validate_choice(choice.name.as_deref(), require_unique)
            {
                session.wait("collection", &message);
                return Ok(());
            }
            if collections.matches_choice(choice.name.as_deref()) {
                session.done("collection", false);
            } else {
                running(publisher, snapshot)?;
                ensure_account(app, main, session).await?;
                running(publisher, snapshot)?;
                if let Some(target_name) = choice.name.as_deref() {
                    if let Some(&target_top) = collections.option_positions.get(target_name) {
                        if (target_top - collections.scroll_top).abs() > 1.0 {
                            page_action(&window, "scrollCollections", json!({"top": target_top}))
                                .await?;
                            tokio::time::sleep(std::time::Duration::from_millis(180)).await;
                        }
                    }
                }
                page_action(&window, "selectCollection", json!({"name":choice.name})).await?;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                if read_collections(&window)
                    .await?
                    .matches_choice(choice.name.as_deref())
                {
                    session.done("collection", false);
                }
            }
        }
        if !session.completed.iter().any(|s| s == "collection") {
            session.wait(
                "collection",
                "请选择目标合集或明确不加入；入口无法读取时可在官方页设置并人工确认。",
            );
            return Ok(());
        }
    }
    session.step = "settings".into();
    if database.renew_automatic_schedule(&snapshot.task_id)? {
        database.prepare_publish_task(&snapshot.task_id)?;
        *snapshot = database.publish_snapshot(&snapshot.task_id)?;
        *publisher.task.lock().map_err(|e| e.to_string())? = Some(snapshot.clone());
        session.completed.retain(|field| field != "settings");
        session.manual.retain(|field| field != "settings");
    }
    session.message = "正在核对保存权限和发布时间…".into();
    publish(app, publisher, session)?;
    running(publisher, snapshot)?;
    ensure_account(app, main, session).await?;
    if !session.manual.iter().any(|s| s == "settings") {
        let result = async {
            page_action(
                &window,
                "setDownload",
                json!({"allowDownload":snapshot.input.allow_download}),
            )
            .await?;
            running(publisher, snapshot)?;
            page_action(
                &window,
                "setPublishMode",
                json!({"scheduled":snapshot.input.scheduled_at.is_some()}),
            )
            .await?;
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            running(publisher, snapshot)?;
            if let Some(time) = &snapshot.input.scheduled_at {
                page_action(&window, "setSchedule", json!({"scheduledAt":time})).await?;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
            read_settings(&window).await
        }
        .await;
        running(publisher, snapshot)?;
        if !result.is_ok_and(|settings| settings.matches(&snapshot.input)) {
            session.wait("settings", "保存权限或发布时间未通过回读。请在官方页按本次任务设置并核对；若使用定时发布，请检查当前账号的可选范围。");
            return Ok(());
        }
        session.done("settings", false);
    }
    running(publisher, snapshot)?;
    // Uploading and manual review may take long enough for the chosen time to expire.
    if !verify_final_snapshot(database, snapshot, session)? {
        return Ok(());
    }
    ensure_account(app, main, session).await?;
    let final_editor = match read_video_editor(&window, publisher, snapshot).await {
        Ok(editor) => editor,
        Err(error) if is_dialog_blocked_error(&error) => {
            session.wait(
                "page",
                "最终核对时检测到官方页弹窗，请先关闭弹窗后继续核对；已填写内容会保留。",
            );
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    verify_video(session, &final_editor)?;
    if session.verified_text.as_ref()
        != Some(&(
            final_editor.title.clone(),
            final_editor.description.clone(),
            final_editor.topics.clone(),
        ))
    {
        session.wait("text", "最终核对发现文案变化，请确认网页结果。");
        return Ok(());
    }
    if final_editor.cover_dialog || final_editor.covers != session.covers {
        session.wait("covers", "最终核对发现封面变化，请确认网页结果。");
        return Ok(());
    }
    if !session.manual.iter().any(|s| s == "collection")
        && !read_collections(&window)
            .await?
            .matches_choice(session.collection.as_ref().and_then(|c| c.name.as_deref()))
    {
        session.wait("collection", "最终核对发现合集变化，请重新确认。");
        return Ok(());
    }
    session.collection_authorized = false;
    if !read_settings(&window).await.is_ok_and(|s| {
        if session.manual.iter().any(|s| s == "settings") {
            !s.has_conflict(&snapshot.input)
        } else {
            s.matches(&snapshot.input)
        }
    }) {
        session.wait(
            "settings",
            "最终核对发现保存权限或发布时间变化，请重新按本次任务设置并确认。",
        );
        return Ok(());
    }
    if let Some(run) = submit_run {
        let account = run
            .input
            .account
            .as_ref()
            .ok_or("自动提交缺少已确认的抖音账号。")?;
        if !same_account(Some(account), session.account.as_ref())
            || !session.manual.is_empty()
            || session.collection.as_ref().and_then(|c| c.name.as_ref())
                != run.input.selection.collection_name.as_ref()
        {
            return Err("账号、合集或人工接管内容无法与原任务核对，请在抖音窗口检查。".into());
        }
        let payload = json!({"accountKey":account.key, "editor":final_editor,
            "collection":run.input.selection.collection_name, "allowDownload":snapshot.input.allow_download,
            "scheduledAt":snapshot.input.scheduled_at});
        page_action(&window, "checkSubmit", payload.clone()).await?;
        running(publisher, snapshot)?;
        database.reserve_douyin_submission(&snapshot.task_id, run.run_id, &snapshot.input)?;
        running(publisher, snapshot)?;
        page_action(&window, "submit", payload).await?;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(20);
        while tokio::time::Instant::now() < deadline {
            running(publisher, snapshot)?;
            if page_action(&window, "receipt", json!({})).await?["accepted"] == true {
                database.accept_douyin_submission(&snapshot.task_id)?;
                session.status = "submitted".into();
                session.message = "抖音已受理，实际公开状态以作品管理为准。".into();
                return Ok(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        return Err("未收到抖音成功提示，请核对作品管理，不会重复提交。".into());
    }
    session.step = "review".into();
    database.hand_off_automatic_publish(&snapshot.task_id)?;
    session.status = "review".into();
    session.waiting_for = None;
    session.message = if snapshot.input.scheduled_at.is_some() {
        "已准备好定时发布，请在官方页核对预览、声明、保存权限和定时时间，亲自提交；作品实际发布后再回来记录成功。"
    } else {
        "已准备好，请检查并发布。请在官方页核对预览、声明、可见范围和保存权限，亲自点击发布，再回来记录实际结果。"
    }.into();
    Ok(())
}

fn verify_final_snapshot(
    database: &Database,
    snapshot: &PublishSnapshot,
    session: &mut Session,
) -> Result<bool, String> {
    verify_snapshot(
        &database.publish_snapshot_unchecked_schedule(&session.task_id)?,
        snapshot,
    )?;
    if let Err(reason) = database.validate_task_schedule(
        snapshot.input.scheduled_at.as_deref(),
        &snapshot.input.platform,
    ) {
        session.wait(
            "settings",
            &format!(
                "{reason} 已保留当前网页内容，请在官方页调整发布时间后核对，或停止并修改任务时间。"
            ),
        );
        return Ok(false);
    }
    Ok(true)
}

async fn ensure_account(
    app: &AppHandle,
    main: &WebviewWindow,
    session: &Session,
) -> Result<(), String> {
    let page = inspect_douyin_window(app.clone(), main.clone()).await?;
    if page.login_visible
        || !page.online
        || !page.authenticated
        || !same_account(session.account.as_ref(), page.account.as_ref())
    {
        return Err("账号或网络已变化，已停止写入，请重新核对。".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_douyin_task(
    app: AppHandle,
    window: WebviewWindow,
    publisher: tauri::State<'_, DouyinPublisher>,
    run_id: u64,
) -> Result<Session, String> {
    local_main(&window)?;
    let session = stop_current(&publisher, run_id).await?;
    publish(&app, &publisher, &session)?;
    Ok(session)
}

async fn stop_current(publisher: &DouyinPublisher, run_id: u64) -> Result<Session, String> {
    let session = current(publisher)?
        .filter(|s| s.run_id == run_id)
        .ok_or("停止请求已过期。")?;
    publisher.stopped.store(true, Ordering::SeqCst);
    // Acknowledge only after in-flight host operations have settled.
    let _operation = publisher.operation.lock().await;
    let mut session = current(publisher)?.unwrap_or(session);
    if session.run_id != run_id {
        return Err("运行已变化，请读取当前进度。".into());
    }
    session.status = "stopped".into();
    session.waiting_for = None;
    session.message = "已停止并交由人工接管。网页已开始的上传可能仍在继续，请在官方页检查。".into();
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_account_is_rechecked_instead_of_returning_the_same_wait() {
        let publisher = DouyinPublisher::default();
        let snapshot = super::super::tests::snapshot();
        let mut session = Session::new(1, snapshot.task_id.clone());
        session.sent_video = true;
        session.video_key = "existing-upload".into();
        session.wait("account", "等待再次确认账号");
        *publisher.task.lock().unwrap() = Some(snapshot.clone());
        *publisher.session.lock().unwrap() = Some(session);
        assert!(resumable_session(&publisher, &snapshot).unwrap().is_none());
        let retained = current(&publisher).unwrap().unwrap();
        assert!(retained.sent_video);
        assert_eq!(retained.video_key, "existing-upload");
        // Other decisions still require their explicit handling.
        publisher
            .session
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .wait("text", "文案需要处理");
        assert!(resumable_session(&publisher, &snapshot).unwrap().is_some());
    }

    #[test]
    fn changed_publish_settings_cannot_reuse_a_review_session() {
        let publisher = DouyinPublisher::default();
        let original = super::super::tests::snapshot();
        let mut session = Session::new(1, original.task_id.clone());
        session.status = "review".into();
        session.done("settings", false);
        *publisher.task.lock().unwrap() = Some(original.clone());
        *publisher.session.lock().unwrap() = Some(session);
        assert!(resumable_session(&publisher, &original).unwrap().is_some());
        let mut changed = original.clone();
        changed.input.allow_download = false;
        assert!(resumable_session(&publisher, &changed).unwrap().is_none());
        changed = original.clone();
        changed.input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
        assert!(resumable_session(&publisher, &changed).unwrap().is_none());
        changed.input.scheduled_at = None;
        assert!(resumable_session(&publisher, &changed).unwrap().is_some());
        publisher.stopped.store(true, Ordering::SeqCst);
        assert!(resumable_session(&publisher, &original).unwrap().is_none());
    }

    #[test]
    fn publish_settings_readback_requires_both_permission_and_the_exact_schedule() {
        let input: PublishInput = serde_json::from_value(json!({"projectId":"book","title":"标题","description":"内容","tags":"","videoAssetId":null,"audioAssetId":null,"landscapeCoverId":null,"portraitCoverId":null,"titleConfirmed":true,"coversConfirmed":true,"allowDownload":false,"scheduledAt":"2099-01-05T18:30:00+08:00"})).unwrap();
        let mut settings = PublishSettings {
            allow_download: Some(false),
            scheduled: Some(true),
            scheduled_at: input.scheduled_at.clone(),
        };
        assert!(settings.matches(&input));
        settings.allow_download = Some(true);
        assert!(!settings.matches(&input));
        settings.allow_download = Some(false);
        for value in [
            None,
            Some(String::new()),
            Some("2099-01-05T18:35:00+08:00".into()),
        ] {
            settings.scheduled_at = value;
            assert!(!settings.matches(&input));
        }
        let mut immediate = input;
        immediate.scheduled_at = None;
        settings.scheduled = Some(false);
        settings.scheduled_at = None;
        assert!(settings.matches(&immediate));
    }

    #[test]
    fn manual_settings_confirmation_cannot_skip_readable_conflicts() {
        let mut input = super::super::tests::snapshot().input;
        input.allow_download = false;
        input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
        let mut settings = PublishSettings {
            allow_download: Some(true),
            scheduled: None,
            scheduled_at: None,
        };
        assert!(settings.has_conflict(&input));
        settings.allow_download = None;
        settings.scheduled = Some(false);
        assert!(settings.has_conflict(&input));
        settings.scheduled = Some(true);
        settings.scheduled_at = Some("2099-01-05T18:35:00+08:00".into());
        assert!(settings.has_conflict(&input));
        settings.scheduled_at = Some(String::new());
        assert!(settings.has_conflict(&input));
        settings.scheduled_at = None;
        assert!(!settings.has_conflict(&input));
        assert!(!settings.matches(&input));
        input.scheduled_at = None;
        assert!(settings.has_conflict(&input));
        settings.scheduled = Some(false);
        settings.allow_download = Some(false);
        assert!(settings.matches(&input));
    }

    #[test]
    fn selected_collection_remains_valid_after_the_popup_closes() {
        let collections = Collections {
            available: true,
            selected: Some("甲子读书 | 10分钟读懂一本书".into()),
            ..Default::default()
        };
        assert!(collections
            .validate_choice(collections.selected.as_deref(), false)
            .is_ok());
        assert!(collections
            .validate_choice(Some("另一个合集"), false)
            .is_err());
    }

    #[test]
    fn collection_changes_require_a_loaded_unique_option_and_no_collection_requires_readback() {
        let mut collections = Collections::default();
        assert!(collections.validate_choice(None, false).is_err());
        collections.available = true;
        assert!(collections.validate_choice(None, false).is_ok());
        collections.options = vec![CollectionOption {
            id: None,
            name: "读书".into(),
        }];
        assert!(collections.validate_choice(Some("读书"), false).is_err());
        collections.loaded = true;
        assert!(collections.validate_choice(Some("读书"), false).is_ok());
        collections.options.push(collections.options[0].clone());
        assert!(collections.validate_choice(Some("读书"), false).is_err());
        assert!(collections.validate_choice(Some("已失效"), false).is_err());
        collections.selected = Some("手工合集".into());
        assert!(collections.validate_choice(None, false).is_err());
    }

    #[test]
    fn initial_automatic_collection_checks_uniqueness_even_when_already_selected() {
        let mut collections = Collections {
            available: true,
            loaded: true,
            selected: Some("读书".into()),
            options: vec![
                CollectionOption {
                    id: None,
                    name: "读书".into()
                };
                2
            ],
            ..Default::default()
        };
        assert!(collections.validate_choice(Some("读书"), true).is_err());
        collections.options.pop();
        assert!(collections.validate_choice(Some("读书"), true).is_ok());
        collections.loaded = false;
        collections.options.clear();
        assert!(collections.validate_choice(Some("读书"), true).is_err());
        // A previously verified choice may be read back with its dropdown closed.
        assert!(collections.validate_choice(Some("读书"), false).is_ok());
        collections.selected = None;
        assert!(collections.validate_choice(None, true).is_ok());
    }

    #[test]
    fn navigation_waits_for_account_controls_but_login_and_offline_are_observable() {
        let mut page: DouyinPage = serde_json::from_value(json!({
            "open": true, "path": "/creator-micro/content/upload", "loginVisible": false,
            "online": true, "kind": "upload"
        }))
        .unwrap();
        assert!(page.account_loading());
        page.authenticated = true;
        page.account = Some(Account {
            id: None,
            name: String::new(),
            key: "0".into(),
        });
        assert!(page.account_loading());
        page.account.as_mut().unwrap().key = "123".into();
        assert!(!page.account_loading());
        page.account = None;
        page.login_visible = true;
        assert!(!page.account_loading());
        page.login_visible = false;
        page.online = false;
        assert!(!page.account_loading());
        page.online = true;
        page.path = "/unsupported".into();
        assert!(!page.account_loading());
    }

    #[test]
    fn upload_navigation_waits_for_controls_and_returns_for_manual_blockers() {
        let mut page: DouyinPage = serde_json::from_value(json!({
            "open": true, "path": "/creator-micro/home", "loginVisible": false,
            "online": true, "kind": "home"
        }))
        .unwrap();
        assert!(!upload_navigation_finished(&page));
        page.kind = "unknown".into();
        assert!(!upload_navigation_finished(&page));
        page.kind = "upload".into();
        assert!(!upload_navigation_finished(&page));
        page.upload_ready = true;
        assert!(upload_navigation_finished(&page));
        page.kind = "editor".into();
        assert!(!upload_navigation_finished(&page));
        page.editor_ready = true;
        assert!(upload_navigation_finished(&page));
        page.kind = "draft".into();
        assert!(upload_navigation_finished(&page));
        page.kind = "unknown".into();
        page.blocked = true;
        assert!(upload_navigation_finished(&page));
        page.blocked = false;
        page.login_visible = true;
        assert!(upload_navigation_finished(&page));
        page.login_visible = false;
        page.online = false;
        assert!(upload_navigation_finished(&page));
    }

    #[test]
    fn changed_fields_require_confirmation_again_without_losing_other_results() {
        let mut session = Session::new(1, "task".into());
        session.done("video", false);
        session.done("text", true);
        session.wait("text", "文案已变化，请重新确认。");
        assert_eq!(session.completed, ["video"]);
        assert!(session.manual.is_empty());
        assert_eq!(session.waiting_for.as_deref(), Some("text"));
    }

    #[test]
    fn old_decisions_and_stopped_runs_cannot_authorize_work() {
        let mut session = Session::new(2, "task".into());
        session.wait("account", "确认账号");
        assert!(session.validate_decision(1, false).is_err());
        assert!(session.validate_decision(2, true).is_err());
        assert!(session.validate_decision(2, false).is_ok());
        session.status = "review".into();
        assert!(session.validate_decision(2, false).is_err());
    }

    #[tokio::test]
    async fn stop_acknowledgement_waits_for_the_operation_and_stale_stop_cannot_cancel_new_work() {
        let publisher = DouyinPublisher::default();
        *publisher.session.lock().unwrap() = Some(Session::new(2, "task".into()));
        assert!(stop_current(&publisher, 1).await.is_err());
        assert!(!publisher.stopped.load(Ordering::SeqCst));
        let operation = publisher.operation.lock().await;
        let stop = stop_current(&publisher, 2);
        tokio::pin!(stop);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(10), &mut stop)
                .await
                .is_err()
        );
        assert!(publisher.stopped.load(Ordering::SeqCst));
        drop(operation);
        assert_eq!(stop.await.unwrap().status, "stopped");
    }

    #[test]
    fn closing_reset_discards_page_proofs_and_collection_permissions() {
        let mut session = Session::new(1, "task".into());
        session.sent_video = true;
        session.video_key = "old-video".into();
        session.account_confirmed = true;
        session
            .cover_previews
            .push(("landscape".into(), json!(123)));
        session.cover_pending = true;
        session.collection_authorized = true;
        session.options.push(CollectionOption {
            id: None,
            name: "旧账号合集".into(),
        });
        session.done("video", true);
        session.reset_page_proofs();
        assert!(
            !session.sent_video
                && !session.account_confirmed
                && !session.cover_pending
                && !session.collection_authorized
        );
        assert!(
            session.video_key.is_empty()
                && session.completed.is_empty()
                && session.manual.is_empty()
                && session.options.is_empty()
                && session.cover_previews.is_empty()
        );
    }
    #[test]
    fn nickname_alone_never_proves_identity() {
        let a = Account {
            id: None,
            name: "相同昵称".into(),
            key: "123".into(),
        };
        let mut b = a.clone();
        b.key = "456".into();
        assert!(!same_account(Some(&a), Some(&b)));
        b.key = "123".into();
        assert!(same_account(Some(&a), Some(&b)));
        b.key = "0".into();
        assert!(!same_account(Some(&b), Some(&b)));
    }
    #[test]
    fn automatic_account_confirmation_survives_a_reopened_window() {
        let expected = Account {
            id: None,
            name: "启动时已确认账号".into(),
            key: "same-visible-account".into(),
        };
        let observed = Account {
            name: String::new(),
            ..expected.clone()
        };
        let mut session = Session::new(2, "automatic-task".into());
        assert!(session.use_account(&observed, None, Some(&expected), true));
        assert_eq!(session.account.as_ref(), Some(&expected));
        assert!(session.waiting_for.is_none());
    }

    #[test]
    fn automatic_account_reuse_requires_the_same_identity_and_can_be_disabled() {
        let expected = Account {
            id: None,
            name: "相同昵称".into(),
            key: "original-account".into(),
        };
        for reuse in [false, true] {
            let mut session = Session::new(1, "automatic-task".into());
            assert_eq!(
                session.use_account(&expected, None, Some(&expected), reuse),
                reuse
            );
            let mut manual = Session::new(2, "manual-task".into());
            assert!(!manual.use_account(&expected, None, None, reuse));
            for key in ["another-account", "", "0"] {
                let observed = Account {
                    key: key.into(),
                    ..expected.clone()
                };
                let mut session = Session::new(3, "automatic-task".into());
                assert!(!session.use_account(&observed, None, Some(&expected), reuse));
                assert_eq!(session.waiting_for.as_deref(), Some("account"));
                assert!(!session.account_confirmed);
                assert!(!session.sent_video);
            }
        }
    }

    #[test]
    fn startup_account_confirmation_is_reused_across_steps_and_same_task_recovery() {
        let confirmed = Account {
            id: None,
            name: "开始时核对的昵称".into(),
            key: "visible-account".into(),
        };
        let mut observed = confirmed.clone();
        observed.name.clear();
        let mut session = Session::new(1, "automatic-task".into());
        assert!(session.use_account(&observed, Some(&confirmed), Some(&confirmed), false));
        assert_eq!(session.account.as_ref(), Some(&confirmed));
        let choice = CollectionChoice {
            account_id: None,
            account_name: confirmed.name.clone(),
            id: None,
            name: Some("开始时选定的合集".into()),
        };
        session.restore_collection(choice.clone(), Some(&confirmed), false);
        assert_eq!(session.collection.as_ref(), Some(&choice));
        assert!(session.collection_authorized);
        for step in [
            "video",
            "text",
            "covers",
            "collection",
            "settings",
            "review",
        ] {
            session.done(step, false);
            assert!(session.use_account(&observed, None, Some(&confirmed), false));
            assert!(session.waiting_for.is_none());
            assert_eq!(session.collection.as_ref(), Some(&choice));
            assert!(session.completed.iter().any(|field| field == step));
        }
        // Stopping/continuing the same window keeps proofs; closing it does not.
        session.status = "stopped".into();
        assert!(session.use_account(&observed, Some(&confirmed), Some(&confirmed), false));
        session.reset_page_proofs();
        assert!(!session.use_account(&observed, None, Some(&confirmed), false));
        assert_eq!(session.waiting_for.as_deref(), Some("account"));
    }

    #[test]
    fn automatic_confirmation_never_transfers_to_a_different_account_or_manual_task() {
        let original = Account {
            id: None,
            name: "同名昵称".into(),
            key: "original".into(),
        };
        let another = Account {
            key: "another".into(),
            ..original.clone()
        };
        let choice = CollectionChoice {
            account_id: None,
            account_name: original.name.clone(),
            id: None,
            name: Some("原账号合集".into()),
        };
        let mut session = Session::new(1, "automatic-task".into());
        assert!(session.use_account(&original, Some(&original), Some(&original), true));
        session.restore_collection(choice.clone(), Some(&original), false);
        assert!(!session.use_account(&another, Some(&another), Some(&original), true));
        assert!(!session.account_confirmed);
        assert!(session.collection.is_none());
        session.restore_collection(choice.clone(), Some(&original), false);
        assert!(session.collection.is_none());

        let mut manual = Session::new(2, "manual-task".into());
        assert!(manual.use_account(&original, Some(&original), None, true));
        manual.restore_collection(choice, None, false);
        assert!(manual.collection.is_none());
        let stable = Account {
            id: Some("public-account-id".into()),
            ..original
        };
        let mut manual = Session::new(3, "manual-stable-account-task".into());
        assert!(manual.use_account(&stable, Some(&stable), None, true));
        manual.restore_collection(
            CollectionChoice {
                account_id: stable.id,
                account_name: stable.name,
                id: None,
                name: Some("手动任务合集".into()),
            },
            None,
            false,
        );
        assert!(manual.collection.is_some());
        assert!(!manual.collection_authorized);
    }
    #[test]
    fn recovery_requires_the_same_video_and_marks_manual_results() {
        let mut session = Session::new(1, "task".into());
        let mut editor = EditorSnapshot {
            title: "".into(),
            description: "".into(),
            topics: vec![],
            video_preview: true,
            cover_dialog: false,
            covers: vec![],
            video_key: "blob:video".into(),
        };
        assert!(verify_video(&session, &editor).is_err());
        session.video_key = editor.video_key.clone();
        assert!(verify_video(&session, &editor).is_ok());
        editor.video_key = "blob:another".into();
        assert!(verify_video(&session, &editor).is_err());
        session.done("covers", true);
        session.done("covers", true);
        assert_eq!(session.completed, ["covers"]);
        assert_eq!(session.manual, ["covers"]);
    }

    #[test]
    fn paused_attached_automation_session_can_resume_but_closed_window_cannot() {
        let publisher = DouyinPublisher::default();
        let snapshot = super::super::tests::snapshot();
        let mut session = Session::new(1, snapshot.task_id.clone());
        session.status = "stopped".into();
        session.sent_video = true;

        assert!(!can_resume_automation_session(&publisher, &session).unwrap());

        *publisher.task.lock().unwrap() = Some(snapshot);
        assert!(can_resume_automation_session(&publisher, &session).unwrap());

        session.status = "failed".into();
        assert!(can_resume_automation_session(&publisher, &session).unwrap());

        session.status = "waiting".into();
        session.waiting_for = Some("collection".into());
        assert!(!can_resume_automation_session(&publisher, &session).unwrap());

        *publisher.task.lock().unwrap() = None;
        session.waiting_for = Some("account".into());
        assert!(can_resume_automation_session(&publisher, &session).unwrap());
    }

    #[test]
    fn final_snapshot_moves_expired_manual_schedule_to_settings_wait_without_ignoring_material_changes(
    ) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("douyin-final-snapshot.sqlite3"));
        let project = crate::database::m4_tests::project(&db);
        let mut input = crate::database::m4_tests::input(&db, &project);
        input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
        let saved = db.save_publish_task(None, input).unwrap();
        db.prepare_publish_task(&saved.id).unwrap();
        let snapshot = db.publish_snapshot(&saved.id).unwrap();

        db.with_connection(|c| {
            c.execute(
                "UPDATE publish_tasks SET scheduled_at='2000-01-01T18:30:00+08:00' WHERE id=?1",
                [&saved.id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
        let mut expired_snapshot = snapshot.clone();
        expired_snapshot.input.scheduled_at = Some("2000-01-01T18:30:00+08:00".into());
        assert!(db.prepare_publish_task(&saved.id).is_err());
        // Rebuild the package against the valid unchecked snapshot shape by re-writing manifest/title.
        let mut expired_session = Session::new(1, saved.id.clone());
        expired_session.done("video", false);
        expired_session.done("text", false);
        expired_session.done("covers", false);
        // When DB task time changed relative to snapshot, verify_final_snapshot rejects as material change.
        assert!(verify_final_snapshot(&db, &snapshot, &mut expired_session).is_err());

        let package = std::path::Path::new(&snapshot.task_directory);
        let settings_path = package.join("publish-settings.txt");
        let settings = std::fs::read_to_string(&settings_path)
            .unwrap()
            .replace("2099-01-05 18:30", "2000-01-01 18:30");
        std::fs::write(&settings_path, settings).unwrap();
        let manifest_path = package.join("manifest.json");
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
        manifest["input"]["scheduledAt"] = serde_json::json!("2000-01-01T18:30:00+08:00");
        std::fs::write(
            &manifest_path,
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        db.with_connection(|c| {
            c.execute(
                "UPDATE publish_tasks SET status='ready' WHERE id=?1",
                [&saved.id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
        let matching_snapshot = db.publish_snapshot_unchecked_schedule(&saved.id).unwrap();
        assert_eq!(matching_snapshot.task_id, saved.id);

        assert!(!verify_final_snapshot(&db, &matching_snapshot, &mut expired_session).unwrap());
        assert_eq!(expired_session.status, "waiting");
        assert_eq!(expired_session.waiting_for.as_deref(), Some("settings"));
        assert!(expired_session.completed.contains(&"video".into()));
        assert!(expired_session.completed.contains(&"text".into()));
        assert!(expired_session.completed.contains(&"covers".into()));
    }

    #[test]
    fn upload_navigation_bounds_retries_and_dialog_errors_are_recoverable() {
        let mut page: DouyinPage = serde_json::from_value(json!({
            "open": true, "path": "/creator-micro/home", "loginVisible": false,
            "online": true, "kind": "home", "blocked": false, "uploadReady": false
        }))
        .unwrap();
        assert_eq!(
            upload_navigation_action(&page, 0),
            UploadNavAction::Navigate
        );
        assert_eq!(
            upload_navigation_action(&page, 1),
            UploadNavAction::Navigate
        );
        assert_eq!(
            upload_navigation_action(&page, MAX_UPLOAD_NAV_ATTEMPTS),
            UploadNavAction::WaitManual
        );
        page.blocked = true;
        assert_eq!(upload_navigation_action(&page, 0), UploadNavAction::Proceed);
        page.blocked = false;
        page.kind = "upload".into();
        assert_eq!(
            upload_navigation_action(&page, 0),
            UploadNavAction::Navigate
        );
        page.upload_ready = true;
        assert_eq!(upload_navigation_action(&page, 0), UploadNavAction::Proceed);

        assert!(is_dialog_blocked_error("请先处理官方页弹窗，再核对视频。"));
        assert!(!is_dialog_blocked_error("视频预览入口已变化。"));
    }

    #[test]
    fn merged_collection_pages_deduplicate_overlapping_rows_and_flag_cross_page_duplicates() {
        let mut merged = Collections {
            available: true,
            loaded: true,
            ..Default::default()
        };
        let mut seen = std::collections::HashSet::new();
        let page1 = Collections {
            available: true,
            loaded: true,
            options: vec![
                CollectionOption {
                    id: None,
                    name: "读书".into(),
                },
                CollectionOption {
                    id: None,
                    name: "历史".into(),
                },
            ],
            option_keys: vec!["row:0".into(), "row:1".into()],
            scroll_top: 0.0,
            max_scroll: 100.0,
            ..Default::default()
        };
        let page2 = Collections {
            available: true,
            loaded: true,
            options: vec![
                CollectionOption {
                    id: None,
                    name: "历史".into(),
                },
                CollectionOption {
                    id: None,
                    name: "哲学".into(),
                },
                CollectionOption {
                    id: None,
                    name: "读书".into(),
                },
            ],
            option_keys: vec!["row:1".into(), "row:2".into(), "row:3".into()],
            scroll_top: 64.0,
            max_scroll: 100.0,
            ..Default::default()
        };
        merged.merge_page(&mut seen, &page1);
        merged.merge_page(&mut seen, &page2);
        assert_eq!(merged.options.len(), 4);
        assert_eq!(merged.option_positions.get("读书"), Some(&0.0));
        assert_eq!(merged.option_positions.get("历史"), Some(&0.0));
        assert_eq!(merged.option_positions.get("哲学"), Some(&64.0));
        assert!(merged.validate_choice(Some("哲学"), true).is_ok());
        assert!(merged.validate_choice(Some("历史"), true).is_ok());
        assert!(merged.validate_choice(Some("读书"), true).is_err());
    }

    #[test]
    fn unbound_pool_collection_restores_named_or_explicit_none_without_affecting_manual_tasks() {
        let confirmed = Account {
            id: Some("stable-account-id".into()),
            name: "已确认账号".into(),
            key: "confirmed-key".into(),
        };
        for expected_name in [Some("三国演义".to_owned()), None] {
            let mut session = Session::new(1, "unbound-pool-task".into());
            assert!(session.use_account(&confirmed, Some(&confirmed), None, false));
            session.restore_collection(
                CollectionChoice {
                    account_id: None,
                    account_name: String::new(),
                    id: None,
                    name: expected_name.clone(),
                },
                None,
                true,
            );
            assert_eq!(
                session.collection.as_ref(),
                Some(&CollectionChoice {
                    account_id: confirmed.id.clone(),
                    account_name: confirmed.name.clone(),
                    id: None,
                    name: expected_name,
                })
            );
            assert!(session.collection_authorized);
        }

        // Manual task with empty account_id must still refuse to restore by nickname/blank identity.
        let mut manual = Session::new(2, "manual-task".into());
        assert!(manual.use_account(&confirmed, Some(&confirmed), None, false));
        manual.restore_collection(
            CollectionChoice {
                account_id: None,
                account_name: "已确认账号".into(),
                id: None,
                name: Some("不应恢复".into()),
            },
            None,
            false,
        );
        assert!(manual.collection.is_none());
        assert!(!manual.collection_authorized);
    }

    #[test]
    fn is_window_busy_for_other_task_detects_bound_other_task_and_ignores_same_task() {
        let publisher = DouyinPublisher::default();
        assert!(!is_window_busy_for_other_task(&publisher, "task-a").unwrap());
        let snapshot = PublishSnapshot {
            task_id: "task-a".into(),
            project_title: "书".into(),
            task_directory: String::new(),
            input: crate::database::publishing::PublishInput {
                platform: "douyin".into(),
                visibility: "public".into(),
                chapter_id: None,
                writing_version_id: None,
                project_id: "p1".into(),
                title: "标题".into(),
                description: "内容".into(),
                tags: String::new(),
                video_asset_id: None,
                audio_asset_id: None,
                landscape_cover_id: None,
                portrait_cover_id: None,
                title_confirmed: false,
                covers_confirmed: false,
                allow_download: false,
                kuaishou_allow_duet: true,
                kuaishou_show_nearby: true,
                scheduled_at: None,
                kuaishou_collection: None,
            },
            video: String::new(),
            landscape: String::new(),
            portrait: String::new(),
        };
        *publisher.task.lock().unwrap() = Some(snapshot);
        assert!(!is_window_busy_for_other_task(&publisher, "task-a").unwrap());
        assert!(is_window_busy_for_other_task(&publisher, "task-b").unwrap());
    }
}
