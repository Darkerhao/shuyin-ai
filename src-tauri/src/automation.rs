use crate::{
    ai::{ActiveTasks, AiError, OpenAiCompatible, TextProvider, WritingContent, TIMEOUT},
    ai_commands,
    audio::AudioAutomation,
    credentials::SystemCredentials,
    database::{
        automation::{cover_step, AutomationRun, Slot, StartAutomationInput},
        publishing::PublishInput,
        video::StartVideoInput,
        Database,
    },
    douyin::{self, DouyinPublisher},
    video_commands,
};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, WebviewWindow};

#[derive(Default)]
pub struct AutomationRuntime(Mutex<Option<String>>);

fn local_main(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("仅主工作台可以控制自动流程。".into());
    }
    Ok(())
}

#[tauri::command]
pub fn automation_presets(
    database: State<'_, Database>,
) -> Result<crate::database::automation_presets::AutomationPresets, String> {
    database.automation_presets()
}

#[tauri::command]
pub fn save_automation_presets(
    window: WebviewWindow,
    database: State<'_, Database>,
    presets: crate::database::automation_presets::AutomationPresets,
) -> Result<crate::database::automation_presets::AutomationPresets, String> {
    local_main(&window)?;
    database.save_automation_presets(presets)
}

#[tauri::command]
pub fn automation_account_reuse(database: State<'_, Database>) -> Result<bool, String> {
    database.automation_account_reuse()
}

#[tauri::command]
pub fn set_automation_account_reuse(
    database: State<'_, Database>,
    enabled: bool,
) -> Result<(), String> {
    database.set_automation_account_reuse(enabled)
}

#[tauri::command]
pub async fn automation_snapshot(app: AppHandle) -> Result<Vec<AutomationRun>, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Database>().active_automation_runs())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn start_automation(
    app: AppHandle,
    window: WebviewWindow,
    input: StartAutomationInput,
) -> Result<AutomationRun, String> {
    local_main(&window)?;
    app.state::<AudioAutomation>().require_available()?;
    let database = app.state::<Database>();
    // Queueing must not inspect or navigate the upload page owned by the current run.
    let existing_account = database
        .active_automation_runs()?
        .into_iter()
        .find_map(|run| run.input.account);
    let account = if input.publish_delivery == "pool" {
        if let Some(account) = existing_account {
            Some(account)
        } else if input.bind_account == Some(true) {
            Some(
                douyin::flow::require_automation_account(
                    &app,
                    &window,
                    &app.state::<DouyinPublisher>(),
                )
                .await?,
            )
        } else {
            None
        }
    } else if let Some(account) = existing_account {
        Some(account)
    } else {
        Some(
            douyin::flow::require_automation_account(
                &app,
                &window,
                &app.state::<DouyinPublisher>(),
            )
            .await?,
        )
    };
    for id in [&input.text_provider_id, &input.image_provider_id] {
        ai_commands::provider_key(
            &database.get_provider(id)?,
            &app.state::<SystemCredentials>(),
        )
        .map_err(|e| e.message)?;
    }
    let settings = database.video_settings()?;
    let video_mode = input.video_mode.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let database = handle.state::<Database>();
        let report =
            crate::video::environment::inspect_cached(&database, settings, true, &video_mode)?;
        report.require_ready()?;
        database.save_video_settings(&report.settings)
    })
    .await
    .map_err(|e| e.to_string())??;
    let run = database.create_automation(input, account)?;
    crate::completion::automation_changed(&app);
    Ok(run)
}

#[tauri::command]
pub async fn control_automation(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
    action: String,
) -> Result<AutomationRun, String> {
    local_main(&window)?;
    let database = app.state::<Database>();
    if action == "resume" || action == "retry" {
        if app
            .state::<AutomationRuntime>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .is_some()
        {
            return Err("当前阶段仍在结束，请稍后继续。已完成结果会保留。".into());
        }
        let run = database.automation_run(&id)?;
        if run.status == "queued" {
            return Err("排队任务会按顺序自动开始，可取消排队。".into());
        }
        run.require_current_workflow()?;
        if action == "retry" {
            database.retry_automation_generation(&run, true)?;
        }
        if run.stage == "publishing" {
            if let Some(task_id) = &run.publish_task_id {
                if database.renew_automatic_schedule(task_id)? {
                    database.prepare_publish_task(task_id)?;
                }
            }
        }
        if action == "resume" {
            if let Some(task) = run.generation_task() {
                if matches!(
                    database.automation_ai_result(task)?.0.as_str(),
                    "failed" | "cancelled"
                ) {
                    database.retry_automation_generation(&run, false)?;
                }
            }
            if let Some(id) = &run.audio_job_id {
                let audio = database.audio_job(id)?;
                if audio.status == "paused" {
                    let audio = database.control_audio_job(id, "resume")?;
                    let runtime = app.state::<AudioAutomation>();
                    runtime.open_notebook(&app, &audio, "resume").await?;
                    runtime.notify();
                }
            }
            if let Some(id) = &run.video_job_id {
                if matches!(
                    database.video_job(id)?.status.as_str(),
                    "failed" | "cancelled"
                ) && matches!(run.stage.as_str(), "transcript" | "storyboard" | "render")
                {
                    database.retry_automation_generation(&run, false)?;
                }
            }
        }
        let run = database.control_automation(&id, "resume")?;
        crate::completion::automation_changed(&app);
        return Ok(run);
    }
    let run = database.control_automation(&id, &action)?;
    if let Some(id) = &run.audio_job_id {
        let job = database.audio_job(id)?;
        if !matches!(job.status.as_str(), "succeeded" | "cancelled")
            && (action == "cancel" || job.status != "paused")
        {
            database.control_audio_job(
                id,
                if action == "cancel" {
                    "cancel"
                } else {
                    "pause"
                },
            )?;
            let audio = app.state::<AudioAutomation>();
            audio.interrupt(&app);
            audio.notify();
        }
    }
    if let Some(id) = &run.video_job_id {
        if database.video_job(id)?.status == "running" {
            video_commands::cancel_video_job(app.clone(), id.clone())?;
        }
    }
    if action == "cancel" {
        for id in [
            &run.duration_task_id,
            &run.writing_task_id,
            &run.content_check_task_id,
            &run.landscape_task_id,
            &run.portrait_task_id,
            &run.widescreen_task_id,
        ]
        .into_iter()
        .flatten()
        {
            database.end_generation(
                id,
                "cancelled",
                "cancelled",
                "自动流程已停止，已有成果保留。",
            )?;
            if let Some(sender) = app
                .state::<ActiveTasks>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .get(id)
            {
                let _ = sender.send(true);
            }
        }
    }
    if run.stage == "publishing" {
        if let Some(session) = douyin::flow::automation_session(&app.state::<DouyinPublisher>())? {
            if Some(&session.task_id) == run.publish_task_id.as_ref() {
                douyin::flow::stop_douyin_task(
                    app.clone(),
                    window,
                    app.state::<DouyinPublisher>(),
                    session.run_id,
                )
                .await?;
            }
        }
    }
    crate::completion::automation_changed(&app);
    Ok(run)
}

#[tauri::command]
pub fn automation_cover(
    database: State<'_, Database>,
    id: String,
) -> Result<crate::database::covers::CoverConfig, String> {
    let run = database.automation_run(&id)?;
    if run.status != "running" {
        return Err("自动流程已暂停。".into());
    }
    database.automation_cover_config(&run)
}

#[tauri::command]
pub fn complete_automation_cover(
    app: AppHandle,
    database: State<'_, Database>,
    id: String,
    run_id: i64,
    stage: String,
    png: Vec<u8>,
) -> Result<(), String> {
    let run = database.automation_run(&id)?;
    if run.run_id != run_id || run.status != "running" {
        return Err("封面结果已过期，原有成果保留。".into());
    }
    let step = cover_step(&stage)
        .filter(|step| step.cover_stage == stage)
        .ok_or("封面阶段无效。")?;
    if run.child_id(step.cover_slot).is_some() {
        return Ok(());
    }
    if run.stage != stage {
        return Err("封面阶段已变化。".into());
    }
    let config = database.automation_cover_config(&run)?;
    let version = database.save_bound_cover_version(
        &run.project_id,
        config,
        Some(&png),
        Some(&run.binding(step.cover_slot)),
        run.chapter_id.as_deref(),
    )?;
    crate::completion::cover(&app, &version);
    crate::completion::automation_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn fail_automation_cover(
    app: AppHandle,
    database: State<'_, Database>,
    id: String,
    run_id: i64,
    stage: String,
    layout_error: Option<String>,
) -> Result<(), String> {
    database.fail_automation_cover(&id, run_id, &stage, layout_error.as_deref())?;
    crate::completion::automation_changed(&app);
    Ok(())
}

/// One application-owned dispatcher; navigation and snapshot polling do not control execution.
pub fn start_queue(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            if app.get_webview_window("main").is_none() {
                break;
            }
            if let Err(error) = launch_next(&app) {
                eprintln!("自动任务队列调度失败：{error}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
}

fn launch_next(app: &AppHandle) -> Result<(), String> {
    let runtime = app.state::<AutomationRuntime>();
    let mut active = runtime.0.lock().map_err(|e| e.to_string())?;
    if active.is_some() {
        return Ok(());
    }
    let Some(run) = app.state::<Database>().next_automation()? else {
        return Ok(());
    };
    *active = Some(run.id.clone());
    crate::completion::automation_changed(app);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        // Keep the runtime slot until both branches have settled.
        tokio::join!(
            drive(&handle, &run.id),
            drive_images(&handle, &run.id, run.run_id)
        );
        if let Ok(mut active) = handle.state::<AutomationRuntime>().0.lock() {
            *active = None;
        }
        crate::completion::automation_changed(&handle);
    });
    Ok(())
}

async fn drive(app: &AppHandle, id: &str) {
    loop {
        let database = app.state::<Database>();
        let Ok(run) = database.automation_run(id) else {
            return;
        };
        if run.status != "running" {
            return;
        }
        if let Err(error) = database.verify_automation_input(&run) {
            let _ = database.set_automation_status(&run, "waiting_user", &error);
            crate::completion::automation_changed(app);
            return;
        }
        let previous = (
            run.stage.clone(),
            run.status.clone(),
            run.updated_at.clone(),
        );
        if let Err(error) = advance(app, &run).await {
            let retry = if cover_step(&run.stage).is_some() {
                Ok(None)
            } else {
                database.retry_automation_model(&run)
            };
            let error = match retry {
                Ok(Some(seconds)) => {
                    crate::completion::automation_changed(app);
                    tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
                    continue;
                }
                Ok(None) => error,
                Err(retry_error) => format!("{retry_error} 最后错误：{error}"),
            };
            let _ = database.set_automation_status(&run, "waiting_user", &error);
            crate::completion::automation_changed(app);
            return;
        }
        if let Ok(after) = database.automation_run(id) {
            if (after.stage, after.status, after.updated_at) != previous {
                crate::completion::automation_changed(app);
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

async fn drive_images(app: &AppHandle, id: &str, run_id: i64) {
    loop {
        let database = app.state::<Database>();
        let Ok(run) = database.automation_run(id) else {
            return;
        };
        if run.status != "running" || run.run_id != run_id {
            return;
        }
        match database.next_automation_image(&run) {
            Ok(Some((task, step))) => {
                let Ok((status, _, _, _)) = database.automation_ai_result(&task) else {
                    return;
                };
                if status == "pending" {
                    execute_automation_image(app, id, &task, step).await;
                    crate::completion::automation_changed(app);
                } else if status == "failed" {
                    let Ok(mut current) = database.automation_run(id) else {
                        return;
                    };
                    current.stage = step.image_stage.into();
                    if !matches!(database.retry_automation_model(&current), Ok(Some(_))) {
                        let _ = database.block_automation_images(&current);
                    }
                    crate::completion::automation_changed(app);
                } else if status == "cancelled" {
                    let _ = database.block_automation_images(&run);
                    crate::completion::automation_changed(app);
                }
            }
            Ok(None) => {}
            Err(error) => {
                let _ = database.set_automation_status(&run, "waiting_user", &error);
                crate::completion::automation_changed(app);
                return;
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

async fn execute_automation_image(
    app: &AppHandle,
    id: &str,
    task: &str,
    step: &crate::database::automation::CoverStep,
) {
    let database = app.state::<Database>();
    let vault = app.state::<SystemCredentials>();
    let active = app.state::<ActiveTasks>();
    let request = crate::cover_commands::execute_image_task(
        Some(app),
        &database,
        &vault,
        &active,
        task,
        "cover",
        None,
    );
    tokio::pin!(request);
    loop {
        tokio::select! {
            _ = &mut request => return,
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                let Ok(run) = database.automation_run(id) else { continue; };
                if run.status == "running" && run.final_writing_version_id.is_some()
                    && matches!(database.automation_image_matches(&run, step), Ok(false)) {
                    let _ = database.end_generation(task, "cancelled", "superseded", "内容校核更新了生图输入，等待重新生成。");
                    if let Ok(signals) = active.0.lock() {
                        if let Some(sender) = signals.get(task) { let _ = sender.send(true); }
                    }
                }
            }
        }
    }
}

async fn advance(app: &AppHandle, run: &AutomationRun) -> Result<(), String> {
    let database = app.state::<Database>();
    match run.stage.as_str() {
        // Older workflows can resume past their retired recommendation stage without a model call.
        "duration" => database.set_automation_stage(run, "writing")?,
        "writing" => {
            let existing = &run.writing_task_id;
            let id = match existing {
                Some(id) => id.clone(),
                None => database.start_automation_generation(run)?,
            };
            let (status, _, _, error) = database.automation_ai_result(&id)?;
            if status == "succeeded" {
                database.set_automation_stage(run, "audio")?;
            } else if status == "pending" {
                ai_commands::execute_writing_task(
                    app,
                    &database,
                    &app.state::<SystemCredentials>(),
                    &app.state::<ActiveTasks>(),
                    &id,
                    None,
                )
                .await
                .map_err(|e| e.message)?;
            } else if status != "running" {
                return Err(format!(
                    "前置创作未完成：{error}。已有成果保留，如需再次调用模型，请明确重试当前阶段。"
                ));
            }
        }
        "audio" => {
            let audio = app.state::<AudioAutomation>();
            let job = match &run.audio_job_id {
                Some(id) => database.audio_job(id)?,
                None => {
                    let job = database.start_automatic_audio(run)?;
                    audio.open_notebook(app, &job, "open_browser").await?;
                    audio.notify();
                    return Ok(());
                }
            };
            if job.status == "succeeded" {
                if job.asset_id.is_none() {
                    return Err("音频已完成但尚未归档素材。".into());
                }
                database.set_automation_stage(run, "transcript")?;
            } else if matches!(
                job.status.as_str(),
                "failed" | "paused" | "waiting_user" | "cancelled"
            ) {
                return Err(job
                    .error_message
                    .unwrap_or_else(|| "音频需要核对，请打开原音频任务处理后继续。".into()));
            }
        }
        "transcript" => {
            let job = match &run.video_job_id {
                Some(id) => database.video_job(id)?,
                None => {
                    let audio =
                        database.audio_job(run.audio_job_id.as_deref().ok_or("缺少音频任务。")?)?;
                    database.create_bound_video_job(
                        StartVideoInput {
                            mode: crate::video::animation_mode(),
                            static_config: None,
                            background_music: run.input.selection.background_music.clone(),
                            chapter_id: run.chapter_id.clone(),
                            project_id: run.project_id.clone(),
                            audio_asset_id: audio.asset_id.ok_or("音频尚未归档。")?,
                            subtitle_asset_id: None,
                            provider_id: run.input.selection.text_provider_id.clone(),
                            theme: Some(run.input.selection.theme.clone()),
                            image_provider_id: run
                                .input
                                .selection
                                .detailed_ink
                                .then(|| run.input.selection.image_provider_id.clone()),
                        },
                        Some(&run.binding(Slot::Video)),
                    )?
                }
            };
            match job.status.as_str() {
                "draft" if job.stage == "transcript_ready" => {
                    database.set_automation_stage(run, "content_check")?;
                }
                "draft" => {
                    video_commands::continue_bound_video_job(
                        app.clone(),
                        job.id,
                        false,
                        Some(run.input.selection.text_provider_id.clone()),
                        Some(run),
                    )?;
                }
                "failed" | "cancelled" => {
                    return Err(format!(
                        "视频准备未完成：{}。可进入视频页处理，或明确重试当前生成。",
                        job.error
                    ))
                }
                _ => {}
            }
        }
        "content_check" => {
            let id = match &run.content_check_task_id {
                Some(id) => id.clone(),
                None => database.create_content_check_task(run)?,
            };
            let (status, _, _, error) = database.automation_ai_result(&id)?;
            if status == "succeeded" {
                database.verify_automation_content(run)?;
                database.set_automation_stage(run, "landscape_image")?;
            } else if status == "pending" {
                check_content(app, run, &id).await.map_err(|e| e.message)?;
            } else if status != "running" {
                return Err(format!(
                    "文案生成未完成：{error}。如需再次调用模型，请明确重试当前生成。"
                ));
            }
        }
        stage if cover_step(stage).is_some() => {
            let step = cover_step(stage).ok_or("封面阶段无效。")?;
            database.verify_automation_content(run)?;
            if stage == step.cover_stage {
                if run.child_id(step.cover_slot).is_some() {
                    database.set_automation_stage(run, step.next)?;
                }
                return Ok(());
            }
            if !database.automation_image_matches(run, step)? {
                let failed = run.child_id(step.image_slot).is_some_and(|id| {
                    database
                        .automation_ai_result(id)
                        .is_ok_and(|result| matches!(result.0.as_str(), "failed" | "cancelled"))
                });
                if !run.input.image_model_retry.enabled || failed {
                    database.set_automation_status(
                        run,
                        "waiting_user",
                        "封面图片生成未完成。音频与内容校核已继续，处理图片后可重试当前尺寸。",
                    )?;
                }
                return Ok(());
            }
            let id = run.child_id(step.image_slot).ok_or("背景任务尚未创建。")?;
            let (status, _, _, error) = database.automation_ai_result(id)?;
            if status == "succeeded" {
                database.set_automation_stage(run, step.cover_stage)?;
            } else if !matches!(status.as_str(), "pending" | "running") {
                if run.input.image_model_retry.enabled {
                    return Ok(());
                }
                return Err(format!(
                    "背景生成未完成：{error}。成功的尺寸已保留，重试只处理当前尺寸。"
                ));
            }
        }
        "storyboard" => {
            database.verify_automation_content(run)?;
            if run.input.selection.video_mode == "static" {
                database.prepare_automation_render(run)?;
                return Ok(());
            }
            let job = database.video_job(run.video_job_id.as_deref().ok_or("缺少视频任务。")?)?;
            match job.status.as_str() {
                "draft" => {
                    video_commands::continue_bound_video_job(
                        app.clone(),
                        job.id,
                        false,
                        Some(run.input.selection.text_provider_id.clone()),
                        Some(run),
                    )?;
                }
                "awaiting_confirmation" => database.prepare_automation_render(run)?,
                "failed" | "cancelled" => {
                    return Err(format!(
                        "分镜未完成：{}。字幕与封面已保留，请重试当前阶段。",
                        job.error
                    ))
                }
                _ => {}
            }
        }
        "render" => {
            database.verify_automation_video(run)?;
            let job = database.video_job(run.video_job_id.as_deref().ok_or("缺少视频任务。")?)?;
            match job.status.as_str() {
                "awaiting_confirmation" => {
                    video_commands::continue_bound_video_job(
                        app.clone(),
                        job.id,
                        true,
                        None,
                        Some(run),
                    )?;
                }
                "succeeded" => {
                    database.set_automation_stage(run, "publishing")?;
                }
                "failed" | "cancelled" => {
                    return Err(format!(
                        "视频渲染未完成：{}。请在视频页处理或明确重试。",
                        job.error
                    ))
                }
                _ => {}
            }
        }
        "publishing" => {
            database.verify_automation_video(run)?;
            if run.publish_started {
                let session = douyin::flow::automation_session(&app.state::<DouyinPublisher>())?;
                let mut session = session.filter(|session|Some(&session.task_id)==run.publish_task_id.as_ref()).ok_or("上次上传已经开始，但网页会话已丢失。请在发布详情核对原草稿或已发布作品，不会自动再次上传。")?;
                if douyin::flow::can_resume_automation_session(
                    &app.state::<DouyinPublisher>(),
                    &session,
                )? {
                    let window = app.get_webview_window("main").ok_or("工作台窗口已关闭。")?;
                    session = douyin::flow::start_douyin_task(
                        app.clone(),
                        window,
                        database.clone(),
                        app.state::<DouyinPublisher>(),
                        session.task_id.clone(),
                    )
                    .await?;
                } else if session.status == "stopped" {
                    return Err("上次上传已经开始，发布窗口已关闭。请在发布详情核对原草稿或已发布作品，不会自动再次上传。".into());
                }
                if session.status == "review" {
                    database.set_automation_status(
                        run,
                        "awaiting_publish",
                        "发布材料已准备好，请在抖音窗口完成最终发布。实际发布后可记录结果。",
                    )?;
                    return Ok(());
                }
                if session.status != "running" {
                    return Err(format!("请在发布详情继续处理原会话：{}", session.message));
                }
                return Ok(());
            }
            let id = ensure_bound_publish_task(&database, run)?;
            if let Some(directory) = database.ensure_ready_publish_package(&id)? {
                crate::completion::notify(
                    app,
                    &directory,
                    crate::completion::Completion::PublishPackage,
                );
            }
            if run.input.selection.publish_delivery == "pool" {
                database.complete_automation_production(run)?;
                return Ok(());
            }
            let busy_message = "抖音发布窗口正被其他任务占用，本条任务包已就绪并留在待发布池；请稍后前往发布详情手动启动上传。";
            let submit = run.input.selection.publish_delivery == "submit";
            let window_busy = || {
                if submit {
                    return Err(
                        "前一项仍占用抖音窗口。请先核对其结果并释放窗口，再继续本次自动提交。"
                            .into(),
                    );
                }
                database.set_automation_status(run, "awaiting_publish", busy_message)
            };
            if douyin::flow::is_window_busy_for_other_task(&app.state::<DouyinPublisher>(), &id)? {
                return window_busy();
            }
            let window = app.get_webview_window("main").ok_or("工作台窗口已关闭。")?;
            let session = match douyin::flow::start_task(
                app.clone(),
                window,
                database.clone(),
                app.state::<DouyinPublisher>(),
                id.clone(),
                submit.then_some(run),
            )
            .await
            {
                Ok(session) => session,
                Err(message)
                    if !database.automation_run(&run.id)?.publish_started
                        && (message.contains("另一个任务正在执行")
                            || message.contains("另一个任务仍绑定官方页面")) =>
                {
                    return window_busy();
                }
                Err(message) => return Err(message),
            };
            if session.status == "submitted" {
                return Ok(());
            }
            if session.status == "review" {
                let (allow_download, scheduled) = database
                    .publish_snapshot_unchecked_schedule(&id)
                    .map(|snapshot| {
                        (
                            snapshot.input.allow_download,
                            snapshot.input.scheduled_at.is_some(),
                        )
                    })
                    .unwrap_or_else(|_| {
                        (
                            run.input.selection.allow_download,
                            run.input.selection.publish_mode == "scheduled",
                        )
                    });
                database.set_automation_status(
                    run,
                    "awaiting_publish",
                    &awaiting_publish_summary(allow_download, scheduled),
                )?;
            } else {
                return Err(session.message);
            }
        }
        _ => return Err("未知自动流程阶段。".into()),
    }
    Ok(())
}

fn ensure_bound_publish_task(database: &Database, run: &AutomationRun) -> Result<String, String> {
    if let Some(id) = &run.publish_task_id {
        return Ok(id.clone());
    }
    let job = database.video_job(run.video_job_id.as_deref().ok_or("缺少视频任务。")?)?;
    let version = database.automation_publish_writing(run)?;
    let WritingContent::Publishing {
        title,
        description,
        tags,
        ..
    } = version.content
    else {
        return Err("文案类型无效。".into());
    };
    let task = database.save_bound_publish_task(
        None,
        PublishInput {
            platform: "douyin".into(),
            visibility: "public".into(),
            chapter_id: run.chapter_id.clone(),
            project_id: run.project_id.clone(),
            writing_version_id: Some(version.id),
            title,
            description,
            tags,
            audio_asset_id: job.audio_asset_id,
            video_asset_id: job.video_asset_id,
            landscape_cover_id: run.landscape_cover_id.clone(),
            portrait_cover_id: run.portrait_cover_id.clone(),
            title_confirmed: false,
            covers_confirmed: false,
            allow_download: run.input.selection.allow_download,
            kuaishou_allow_duet: true,
            kuaishou_show_nearby: true,
            scheduled_at: database.automation_schedule(run)?,
            kuaishou_collection: None,
        },
        Some(&run.binding(Slot::Publish)),
    )?;
    Ok(task.id)
}

fn awaiting_publish_summary(allow_download: bool, scheduled: bool) -> String {
    let download = if allow_download {
        "允许保存"
    } else {
        "禁止保存"
    };
    let schedule = if scheduled {
        "定时发布设置"
    } else {
        "立即发布设置"
    };
    format!("视频、文案、双封面、{download}和{schedule}已填写。请在抖音窗口检查并点击发布；平台若要求声明，请按实际内容确认。")
}

async fn check_content(app: &AppHandle, run: &AutomationRun, id: &str) -> Result<(), AiError> {
    let database = app.state::<Database>();
    let database = database.inner();
    let active = app.state::<ActiveTasks>();
    ai_commands::run_task(database,&active,id,|mut receiver| async move {
        let user = database.prepare_content_check_task(id).map_err(AiError::database)?;
        let request = ai_commands::request(database.get_provider(&run.input.selection.text_provider_id).map_err(AiError::database)?,&app.state::<SystemCredentials>(),run.content_check_prompt().1,user)?;
        let provider = OpenAiCompatible::new(TIMEOUT,&request.base_url)?.observed(database,Some(id),"content_check");
        let raw = tokio::select! { biased; _=receiver.changed()=>return Err(AiError::new("cancelled","自动文案已取消。")), response=provider.generate(request)=>response? };
        database.finish_content_check_task(id,&raw).map_err(AiError::database)
    }).await?;
    crate::completion::notify(app, id, crate::completion::Completion::ContentCheck);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::awaiting_publish_summary;

    #[test]
    fn awaiting_publish_summary_reflects_actual_download_and_schedule_settings() {
        assert!(awaiting_publish_summary(false, true).contains("禁止保存和定时发布设置已填写"));
        assert!(awaiting_publish_summary(true, false).contains("允许保存和立即发布设置已填写"));
        assert!(awaiting_publish_summary(true, true).contains("允许保存和定时发布设置已填写"));
        assert!(awaiting_publish_summary(false, false).contains("禁止保存和立即发布设置已填写"));
    }
}
