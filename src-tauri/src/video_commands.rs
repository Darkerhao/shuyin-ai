use crate::{
    ai::{OpenAiCompatible, TextProvider, TextRequest, TIMEOUT},
    ai_commands,
    credentials::SystemCredentials,
    database::{
        video::{StartVideoInput, VideoJob},
        Database,
    },
    video::{self, subtitles, Cue, PreviewRequest, Scene, VideoProgress, VideoSettings, VideoWork},
    video_process as process,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub struct VideoRuntime(Mutex<Option<ActiveVideo>>);

struct ActiveVideo {
    id: String,
    run_id: i64,
    flag: Arc<AtomicBool>,
    started_at: u64,
    directory: Option<PathBuf>,
}

#[derive(Serialize)]
pub struct VideoJobView {
    #[serde(flatten)]
    job: VideoJob,
    progress: Option<VideoProgress>,
    preview: Option<VideoPreview>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoPreview {
    start: f64,
    end: f64,
    signature: String,
    scenes: Vec<usize>,
}

fn preview_signature(plan: &video::VideoPlan) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(plan).map_err(|e| e.to_string())?);
    hash.update(include_bytes!("../video/render.mjs"));
    hash.update(include_bytes!("../video/static-video.mjs"));
    hash.update(include_bytes!("../video/reading-layout.mjs"));
    hash.update(include_bytes!("../video/illustrations.js"));
    hash.update(include_bytes!("../video/ink-painting.js"));
    hash.update(include_bytes!("../video/visual-catalog.json"));
    hash.update(include_bytes!("../video/themes.json"));
    hash.update(include_bytes!("../video/scene-kits.json"));
    hash.update(include_bytes!("../video/scene-kits.js"));
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn needs_text_model(plan: &video::VideoPlan) -> bool {
    if plan.is_static() {
        return false;
    }
    plan.cues.is_empty()
        || plan.scenes.last().map_or(0, |scene| scene.last + 1) < plan.cues.len()
        || (plan.image_provider_id.is_some()
            && plan.scenes.iter().any(|scene| scene.painting.is_none()))
        || subtitles::pending(plan)
}

fn preview_directory(database: &Database, job: &VideoJob) -> Result<PathBuf, String> {
    Ok(
        Path::new(&database.get_project(&job.project_id)?.workspace_path)
            .join("video")
            .join(&job.id)
            .join(format!("preview-{}", job.run_id)),
    )
}

fn cached_preview(database: &Database, job: &VideoJob) -> Option<VideoPreview> {
    if job.status != "awaiting_confirmation" || job.stage != "previewing" {
        return None;
    }
    let directory = preview_directory(database, job).ok()?;
    let output: serde_json::Value =
        serde_json::from_str(&process::read_small(&directory.join("render-output.json")).ok()?)
            .ok()?;
    let preview: VideoPreview = serde_json::from_value(output.get("preview")?.clone()).ok()?;
    if database
        .video_image_snapshots(&job.project_id, &job.plan.scenes, job.chapter_id.as_deref())
        .is_err()
        || database.static_video_background(job).is_err()
        || database.video_background_music(job).is_err()
        || preview.signature != preview_signature(&job.plan).ok()?
        || !preview.start.is_finite()
        || !preview.end.is_finite()
        || preview.start < 0.0
        || preview.end > job.plan.duration
        || preview.end <= preview.start
        || preview.end - preview.start > 60.0
        || preview.scenes.len() > 12
        || !directory.join("video.mp4").is_file()
        || preview.scenes.iter().any(|i| {
            *i >= job.plan.scenes.len() || !directory.join(format!("scene-{i}.png")).is_file()
        })
    {
        return None;
    }
    Some(preview)
}

fn active_progress(active: &ActiveVideo, job: &VideoJob) -> Option<VideoProgress> {
    if job.status != "running" || active.id != job.id || active.run_id != job.run_id {
        return None;
    }
    let mut progress = active
        .directory
        .as_ref()
        .and_then(|dir| process::read_small(&dir.join("progress.json")).ok())
        .and_then(|raw| serde_json::from_str::<VideoProgress>(&raw).ok())
        .filter(|progress| progress.stage == job.stage)
        .unwrap_or_default();
    progress.started_at = active.started_at;
    progress.stage.clone_from(&job.stage);
    Some(progress)
}

impl VideoRuntime {
    pub fn stop_all(&self) {
        if let Ok(active) = self.0.lock() {
            if let Some(active) = &*active {
                active.flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

#[tauri::command]
pub fn start_video_illustration(
    database: State<'_, Database>,
    input: crate::database::image_generation::ImageGenerationInput,
) -> Result<String, String> {
    database.start_video_illustration(input)
}

#[tauri::command]
pub fn start_video_scene_revision(
    database: State<'_, Database>,
    input: video::revision::SceneRevisionInput,
) -> Result<String, String> {
    database.start_video_scene_revision(input)
}

#[tauri::command]
pub async fn execute_video_scene_revision(
    app: AppHandle,
    database: State<'_, Database>,
    vault: State<'_, SystemCredentials>,
    active: State<'_, crate::ai::ActiveTasks>,
    id: String,
) -> Result<Scene, crate::ai::AiError> {
    use crate::ai::AiError;
    let database = database.inner();
    let vault = vault.inner();
    let id = id.as_str();
    let scene = ai_commands::run_task(database, active.inner(), id, |mut receiver| async move {
        let prepared = database.prepare_video_scene_revision(id).map_err(AiError::database)?;
        let request = ai_commands::request(prepared.provider, vault, &video::revision::prompt(), prepared.user)?;
        let provider = OpenAiCompatible::new(TIMEOUT, &request.base_url)?.observed(database,Some(id),"video_scene_revision");
        let raw = tokio::select! {
            biased;
            _ = receiver.changed() => return Err(AiError::new("cancelled", "单镜生成已停止，原字幕和分镜保留。")),
            response = provider.generate(request) => response?,
        };
        database.finish_video_scene_revision(id, &raw).map_err(AiError::database)
    }).await?;
    crate::completion::notify(&app, id, crate::completion::Completion::SceneRevision);
    Ok(scene)
}
#[tauri::command]
pub async fn execute_video_illustration(
    app: AppHandle,
    database: State<'_, Database>,
    vault: State<'_, SystemCredentials>,
    active: State<'_, crate::ai::ActiveTasks>,
    id: String,
) -> Result<crate::database::Asset, crate::ai::AiError> {
    crate::cover_commands::execute_image_task(
        Some(&app),
        database.inner(),
        vault.inner(),
        active.inner(),
        &id,
        "video_illustration",
        None,
    )
    .await
}
#[tauri::command]
pub fn import_video_image(
    database: State<'_, Database>,
    project_id: String,
    path: String,
    chapter_id: Option<String>,
) -> Result<String, String> {
    database.import_video_image(&project_id, &path, chapter_id.as_deref())
}

#[tauri::command]
pub fn video_cover_text(
    database: State<'_, Database>,
    project_id: String,
    asset_id: String,
    chapter_id: Option<String>,
) -> Result<Option<crate::database::image_generation::CoverText>, String> {
    database.video_cover_text(&project_id, &asset_id, chapter_id.as_deref())
}

#[tauri::command]
pub async fn read_video_image(
    app: AppHandle,
    project_id: String,
    asset_id: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .read_video_image(&project_id, &asset_id)
            .map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn video_settings(database: State<'_, Database>) -> Result<VideoSettings, String> {
    database.video_settings()
}
#[tauri::command]
pub async fn check_video_environment(
    app: AppHandle,
    settings: VideoSettings,
    needs_transcription: bool,
    mode: Option<String>,
) -> Result<video::environment::EnvironmentReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mode = mode.as_deref().unwrap_or("animation");
        video::environment::invalidate_cache();
        let report = video::environment::inspect(
            app.state::<Database>().inner(),
            settings.clone(),
            needs_transcription,
            mode,
        )?;
        video::environment::store_cache(&settings, needs_transcription, mode, &report);
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn save_video_settings(
    database: State<'_, Database>,
    settings: VideoSettings,
) -> Result<(), String> {
    database.save_video_settings(&settings)?;
    video::environment::invalidate_cache();
    Ok(())
}
#[tauri::command]
pub async fn list_video_jobs(
    app: AppHandle,
    project_id: String,
    chapter_id: Option<String>,
    job_id: Option<String>,
) -> Result<Vec<VideoJobView>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let database = app.state::<Database>();
        let runtime = app.state::<VideoRuntime>();
        let jobs = if let Some(id) = job_id {
            let job = database.video_job(&id)?;
            if job.project_id != project_id || job.chapter_id != chapter_id {
                return Err("视频任务不属于当前书籍或章节。".into());
            }
            vec![job]
        } else {
            database.video_jobs(&project_id, chapter_id.as_deref())?
        };
        let active = runtime.0.lock().map_err(|e| e.to_string())?;
        Ok(jobs
            .into_iter()
            .map(|job| VideoJobView {
                preview: cached_preview(&database, &job),
                progress: active
                    .as_ref()
                    .and_then(|active| active_progress(active, &job)),
                job,
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn start_video_job(app: AppHandle, input: StartVideoInput) -> Result<VideoJob, String> {
    if !cfg!(target_os = "windows") {
        return Err("MG 视频首版暂仅支持 Windows。".into());
    }
    let runtime = app.state::<VideoRuntime>();
    let mut active = runtime.0.lock().map_err(|e| e.to_string())?;
    if active.is_some() {
        return Err("已有视频任务正在执行。".into());
    }
    let db = app.state::<Database>();
    let job = db.create_video_job(input)?;
    let job = db.claim_video_job(&job.id, VideoWork::Prepare, None)?;
    spawn(&app, &mut active, &job, VideoWork::Prepare);
    crate::completion::workflow_changed(&app);
    Ok(job)
}

#[tauri::command]
pub fn continue_video_job(
    app: AppHandle,
    id: String,
    render: bool,
    provider_id: Option<String>,
    proofread: Option<bool>,
) -> Result<VideoJob, String> {
    continue_video_work(
        app,
        id,
        render,
        provider_id,
        None,
        proofread.unwrap_or(false),
    )
}

pub(crate) fn continue_bound_video_job(
    app: AppHandle,
    id: String,
    render: bool,
    provider_id: Option<String>,
    automation: Option<&crate::database::automation::AutomationRun>,
) -> Result<VideoJob, String> {
    continue_video_work(app, id, render, provider_id, automation, false)
}

fn continue_video_work(
    app: AppHandle,
    id: String,
    render: bool,
    provider_id: Option<String>,
    automation: Option<&crate::database::automation::AutomationRun>,
    proofread: bool,
) -> Result<VideoJob, String> {
    if !cfg!(target_os = "windows") {
        return Err("MG 视频首版暂仅支持 Windows。".into());
    }
    let runtime = app.state::<VideoRuntime>();
    let mut active = runtime.0.lock().map_err(|e| e.to_string())?;
    if active.is_some() {
        return Err("已有视频任务正在执行或停止中。".into());
    }
    let database = app.state::<Database>();
    if proofread && (render || provider_id.is_none()) {
        return Err("AI 校对请选择文本模型，不能与渲染同时执行。".into());
    }
    if !render && provider_id.is_none() && needs_text_model(&database.video_job(&id)?.plan) {
        return Err("请选择已启用的文本模型生成分镜。".into());
    }
    let owner = if automation.is_none() {
        database.video_automation(&id)?
    } else {
        None
    };
    let work = if proofread {
        VideoWork::Proofread
    } else if render {
        VideoWork::Render
    } else if automation
        .or(owner.as_ref())
        .is_some_and(|run| run.stage == "transcript")
    {
        VideoWork::Transcript
    } else {
        VideoWork::Prepare
    };
    let job = database.claim_bound_video_job(&id, work, provider_id.as_deref(), automation)?;
    spawn(&app, &mut active, &job, work);
    crate::completion::workflow_changed(&app);
    Ok(job)
}

#[tauri::command]
pub fn preview_video_job(
    app: AppHandle,
    id: String,
    request: PreviewRequest,
) -> Result<VideoJob, String> {
    if !cfg!(target_os = "windows") {
        return Err("MG 视频首版暂仅支持 Windows。".into());
    }
    let runtime = app.state::<VideoRuntime>();
    let mut active = runtime.0.lock().map_err(|e| e.to_string())?;
    if active.is_some() {
        return Err("已有视频任务正在执行或停止中。".into());
    }
    let work = VideoWork::Preview(request);
    let job = app.state::<Database>().claim_video_job(&id, work, None)?;
    spawn(&app, &mut active, &job, work);
    crate::completion::workflow_changed(&app);
    Ok(job)
}

#[tauri::command]
pub fn cancel_video_job(app: AppHandle, id: String) -> Result<(), String> {
    let runtime = app.state::<VideoRuntime>();
    let active = runtime.0.lock().map_err(|e| e.to_string())?;
    if let Some(active) = &*active {
        if active.id == id {
            let db = app.state::<Database>();
            let job = db.video_job(&id)?;
            db.end_video_job(
                &id,
                job.run_id,
                "cancelled",
                "用户已停止任务，已保存内容保留。",
            )?;
            active.flag.store(true, Ordering::SeqCst);
            crate::completion::workflow_changed(&app);
            return Ok(());
        }
    }
    Err("该视频没有正在执行的进程。".into())
}

#[tauri::command]
pub fn save_video_plan(
    database: State<'_, Database>,
    id: String,
    subtitles: String,
    scenes: Vec<Scene>,
    static_config: Option<video::StaticVideoConfig>,
    background_music: Option<video::BackgroundMusic>,
) -> Result<(), String> {
    let job = database.video_job(&id)?;
    let cues = video::parse_srt(&subtitles, job.plan.duration)?;
    database.edit_video_plan_with_settings(&id, cues, scenes, static_config, Some(background_music))
}

#[tauri::command]
pub fn video_subtitles(database: State<'_, Database>, id: String) -> Result<String, String> {
    Ok(video::to_srt(&database.video_job(&id)?.plan.cues))
}

#[tauri::command]
pub fn original_video_cues(database: State<'_, Database>, id: String) -> Result<Vec<Cue>, String> {
    database.original_video_cues(&id)
}

#[tauri::command]
pub fn read_video_draft(
    database: State<'_, Database>,
    id: String,
) -> Result<Option<crate::database::drafts::EditorDraft>, String> {
    database.read_video_draft(&id)
}

#[tauri::command]
pub fn save_video_draft(
    database: State<'_, Database>,
    id: String,
    draft: Option<crate::database::drafts::EditorDraft>,
) -> Result<(), String> {
    database.save_video_draft(&id, draft)
}

#[tauri::command]
pub fn export_video_subtitles(database: State<'_, Database>, id: String) -> Result<String, String> {
    database.export_video_subtitles(&id)
}

#[tauri::command]
pub fn media_asset_path(
    app: AppHandle,
    project_id: String,
    asset_id: String,
) -> Result<String, String> {
    let db = app.state::<Database>();
    let path = db.media_asset_path(&project_id, &asset_id)?;
    app.asset_protocol_scope()
        .allow_file(&path)
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn video_preview_media(
    app: AppHandle,
    project_id: String,
    id: String,
    run_id: i64,
    scene: Option<usize>,
) -> Result<String, String> {
    let db = app.state::<Database>();
    let job = db.video_job(&id)?;
    if job.project_id != project_id || job.run_id != run_id {
        return Err("试片不属于本书或已失效，请重新预览。".into());
    }
    let preview = cached_preview(&db, &job).ok_or("试片已失效或文件缺失，请重新预览。")?;
    let name = match scene {
        Some(index) if preview.scenes.contains(&index) => format!("scene-{index}.png"),
        Some(_) => return Err("该分镜没有可用的试片缩略图。".into()),
        None => "video.mp4".into(),
    };
    let directory =
        std::fs::canonicalize(preview_directory(&db, &job)?).map_err(|e| e.to_string())?;
    let path = std::fs::canonicalize(directory.join(name)).map_err(|e| e.to_string())?;
    if !path.starts_with(&directory) {
        return Err("试片文件不在本次渲染目录中。".into());
    }
    app.asset_protocol_scope()
        .allow_file(&path)
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

fn spawn(app: &AppHandle, active: &mut Option<ActiveVideo>, job: &VideoJob, work: VideoWork) {
    let flag = Arc::new(AtomicBool::new(false));
    *active = Some(ActiveVideo {
        id: job.id.clone(),
        run_id: job.run_id,
        flag: flag.clone(),
        started_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        directory: None,
    });
    let app = app.clone();
    let job = job.clone();
    tauri::async_runtime::spawn(async move {
        let result = execute(&app, job.clone(), work, flag.clone()).await;
        if let Err(error) = result {
            let status = if flag.load(Ordering::SeqCst) {
                "cancelled"
            } else {
                "failed"
            };
            let _ = app
                .state::<Database>()
                .end_video_job(&job.id, job.run_id, status, &error);
        }
        if let Ok(mut active) = app.state::<VideoRuntime>().0.lock() {
            *active = None;
        }
    });
}

async fn stage(
    settings: &VideoSettings,
    directory: &Path,
    name: &str,
    input: serde_json::Value,
    python: bool,
    flag: Arc<AtomicBool>,
    seconds: u64,
) -> Result<String, String> {
    let input_path = directory.join(format!("{name}-input.json"));
    let output = directory.join(format!("{name}-output.json"));
    process::write_new(
        &input_path,
        &serde_json::to_vec(&input).map_err(|e| e.to_string())?,
    )?;
    let script = directory.join(if python {
        "transcribe.py"
    } else {
        "render.mjs"
    });
    let exe = if python {
        settings.python_path.clone()
    } else {
        settings.node_path.clone()
    };
    tauri::async_runtime::spawn_blocking(move || {
        process::run(
            &exe,
            &script,
            &input_path,
            &output,
            flag,
            Duration::from_secs(seconds),
        )?;
        process::read_small(&output)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) async fn cancelled(flag: Arc<AtomicBool>) {
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn digest(path: PathBuf) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || process::fingerprint(&path))
        .await
        .map_err(|e| e.to_string())?
}

async fn proofread_subtitles(
    db: &Database,
    job: &mut VideoJob,
    provider: &impl TextProvider,
    request: &TextRequest,
    flag: Arc<AtomicBool>,
) -> Result<(), String> {
    while subtitles::pending(&job.plan) {
        let first = job
            .plan
            .subtitle_review
            .as_ref()
            .ok_or("字幕校对进度缺失。")?
            .completed;
        let end = (first + subtitles::BATCH_SIZE).min(job.plan.cues.len());
        let mut request = request.clone();
        request.system = subtitles::PROMPT.into();
        request.user = subtitles::input(&job.plan, first, end);
        let raw = tokio::select! { biased;
            _ = cancelled(flag.clone()) => return Err("视频任务已停止。".into()),
            response = provider.generate(request) => response.map_err(|error| video::model_failure(format!("字幕校对失败：{} 已保存进度保留。", error.message)))?,
        };
        if flag.load(Ordering::SeqCst) {
            return Err("视频任务已停止。".into());
        }
        subtitles::apply(&mut job.plan, first, end, &raw).map_err(video::model_failure)?;
        db.save_video_progress(&job.id, job.run_id, &job.plan, "proofreading")?;
    }
    Ok(())
}

async fn execute(
    app: &AppHandle,
    mut job: VideoJob,
    work: VideoWork,
    flag: Arc<AtomicBool>,
) -> Result<(), String> {
    let db = app.state::<Database>();
    let settings = db.video_settings()?;
    let audio = db.video_asset_path(
        &job.project_id,
        job.audio_asset_id
            .as_deref()
            .ok_or("源音频关联已被移除。")?,
        "audio",
    )?;
    let hash = digest(audio.clone()).await?;
    let audio_external = process::external_path(&audio);
    let engine_external = process::external_path(Path::new(&settings.engine_root));
    if !job.plan.audio_sha256.is_empty() && job.plan.audio_sha256 != hash {
        return Err("原音频已变化，请新建视频任务，不能沿用旧字幕。".into());
    }
    job.plan.audio_sha256 = hash;
    let project = db.get_project(&job.project_id)?;
    let root = Path::new(&project.workspace_path)
        .join("video")
        .join(&job.id);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let directory = if matches!(work, VideoWork::Preview(_)) {
        root.join(format!("preview-{}", job.run_id))
    } else {
        root.join(format!(
            "run-{}-{}",
            job.run_id,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos()
        ))
    };
    std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
    if let Some(active) = app
        .state::<VideoRuntime>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .as_mut()
    {
        if active.id == job.id && active.run_id == job.run_id {
            active.directory = Some(directory.clone());
        }
    }
    process::write_new(
        &directory.join("render.mjs"),
        include_bytes!("../video/render.mjs"),
    )?;
    process::write_new(
        &directory.join("static-video.mjs"),
        include_bytes!("../video/static-video.mjs"),
    )?;
    process::write_new(
        &directory.join("reading-layout.mjs"),
        include_bytes!("../video/reading-layout.mjs"),
    )?;
    process::write_new(
        &directory.join("runtime.mjs"),
        include_bytes!("../video/runtime.mjs"),
    )?;
    process::write_new(
        &directory.join("themes.json"),
        include_bytes!("../video/themes.json"),
    )?;
    process::write_new(
        &directory.join("scene-kits.json"),
        include_bytes!("../video/scene-kits.json"),
    )?;
    process::write_new(
        &directory.join("scene-kits.js"),
        include_bytes!("../video/scene-kits.js"),
    )?;
    process::write_new(
        &directory.join("illustrations.js"),
        include_bytes!("../video/illustrations.js"),
    )?;
    process::write_new(
        &directory.join("ink-painting.js"),
        include_bytes!("../video/ink-painting.js"),
    )?;
    process::write_new(
        &directory.join("visual-catalog.json"),
        include_bytes!("../video/visual-catalog.json"),
    )?;
    process::write_new(
        &directory.join("transcribe.py"),
        include_bytes!("../video/transcribe.py"),
    )?;
    // Automatic transcription runs before its generated background is available.
    let mode = db
        .video_automation(&job.id)?
        .map(|run| run.input.selection.video_mode)
        .unwrap_or_else(|| job.plan.mode.clone());
    let base = serde_json::json!({"action":"probe", "audioPath": audio_external, "engineRoot":engine_external, "mode":mode});
    let raw = stage(
        &settings,
        &directory,
        "probe",
        base,
        false,
        flag.clone(),
        60,
    )
    .await?;
    #[derive(Deserialize)]
    struct Probe {
        duration: f64,
    }
    let probe: Probe = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if job.plan.duration == 0.0 {
        job.plan.duration = probe.duration;
    }
    if (probe.duration - job.plan.duration).abs() > 0.15 {
        return Err("音频时长与任务不一致。".into());
    }
    if !matches!(
        work,
        VideoWork::Prepare | VideoWork::Transcript | VideoWork::Proofread
    ) {
        let window = work.window(&job.plan)?;
        let snapshots =
            db.video_image_snapshots(&job.project_id, &job.plan.scenes, job.chapter_id.as_deref())?;
        let mut images = serde_json::Map::new();
        for (id, snapshot) in snapshots {
            let path = directory.join(format!("image-{}.{}", snapshot.sha256, snapshot.extension));
            if !path.exists() {
                process::write_new(&path, &snapshot.bytes)?;
            }
            images.insert(id, serde_json::json!({"path":process::external_path(&path), "sha256":snapshot.sha256, "extension":snapshot.extension}));
        }
        let background = if let Some(snapshot) = db.static_video_background(&job)? {
            let path = directory.join(format!(
                "background-{}.{}",
                snapshot.sha256, snapshot.extension
            ));
            process::write_new(&path, &snapshot.bytes)?;
            Some(
                serde_json::json!({"path":process::external_path(&path), "sha256":snapshot.sha256, "extension":snapshot.extension}),
            )
        } else {
            None
        };
        let music = db.video_background_music(&job)?.map(|path| {
            let config = job.plan.background_music.as_ref().expect("validated music config");
            serde_json::json!({"path":process::external_path(&path), "sha256":config.sha256, "volume":config.volume})
        });
        db.save_video_progress(&job.id, job.run_id, &job.plan, work.stage())?;
        let input = serde_json::json!({"action":if window.is_some() {"preview"} else {"render"}, "window":window, "signature":preview_signature(&job.plan)?, "audioPath":audio_external, "engineRoot":engine_external, "cacheRoot":process::external_path(&root.join("cache")), "plan":job.plan, "images":images, "background":background, "backgroundMusic":music});
        stage(
            &settings,
            &directory,
            "render",
            input,
            false,
            flag.clone(),
            21600,
        )
        .await?;
        if flag.load(Ordering::SeqCst) {
            return Err("视频任务已停止。".into());
        }
        if digest(audio).await? != job.plan.audio_sha256 {
            return Err("渲染期间源音频发生变化，未登记成片。".into());
        }
        db.video_image_snapshots(&job.project_id, &job.plan.scenes, job.chapter_id.as_deref())?;
        db.static_video_background(&job)?;
        db.video_background_music(&job)?;
        if let Some(window) = window {
            let metadata = crate::media::inspect(&directory.join("video.mp4"))?;
            if !metadata.has_audio
                || metadata.width != 1920
                || metadata.height != 1080
                || (metadata.duration_seconds - (window.end - window.start)).abs() > 0.2
            {
                return Err("试片尺寸、时长或音轨未通过校验。".into());
            }
            db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")?;
            crate::completion::notify(
                app,
                &format!("{}:{}", job.id, job.run_id),
                crate::completion::Completion::Preview,
            );
            return Ok(());
        }
        db.save_video_progress(&job.id, job.run_id, &job.plan, "validating")?;
        let subtitle = directory.join("subtitles.srt");
        process::write_new(&subtitle, video::to_srt(&job.plan.cues).as_bytes())?;
        db.finish_video_job(&job.id, job.run_id, &directory.join("video.mp4"), &subtitle)?;
        crate::completion::notify(
            app,
            &format!("{}:{}", job.id, job.run_id),
            crate::completion::Completion::Video,
        );
        return Ok(());
    }
    if job.plan.cues.is_empty() {
        db.save_video_progress(&job.id, job.run_id, &job.plan, "transcribing")?;
        job.plan.cues = if let Some(id) = &job.source_subtitle_id {
            let path = db.video_asset_path(&job.project_id, id, "subtitle")?;
            video::parse_srt(&process::read_small(&path)?, job.plan.duration)?
        } else {
            if !Path::new(&settings.model_path).join("model.bin").is_file() {
                return Err(
                    "请先在视频运行环境中选择已下载的 faster-whisper 多语言模型目录。".into(),
                );
            }
            let input = serde_json::json!({"audioPath":audio_external, "modelPath":process::external_path(Path::new(&settings.model_path)), "context":format!("{} {}", project.input.title, project.input.author)});
            let raw = stage(
                &settings,
                &directory,
                "transcription",
                input,
                true,
                flag.clone(),
                7200,
            )
            .await?;
            #[derive(Deserialize)]
            struct Transcript {
                duration: f64,
                cues: Vec<Cue>,
            }
            let transcript: Transcript = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            if (transcript.duration - job.plan.duration).abs() > 0.15 {
                return Err("转写音频时长不一致。".into());
            }
            video::validate_cues(&transcript.cues, job.plan.duration)?;
            transcript.cues
        };
        if digest(audio.clone()).await? != job.plan.audio_sha256 {
            return Err("转写期间音频发生变化，未采用字幕。".into());
        }
        db.save_original_video_cues(&job.id, job.run_id, &job.plan.cues)?;
        db.save_video_progress(&job.id, job.run_id, &job.plan, "transcribing")?;
    }
    if flag.load(Ordering::SeqCst) {
        return Err("视频任务已停止。".into());
    }
    let subtitle = directory.join("transcript.srt");
    process::write_new(&subtitle, video::to_srt(&job.plan.cues).as_bytes())?;
    if job.plan.is_static() && !matches!(work, VideoWork::Proofread) {
        db.static_video_background(&job)?;
        db.register_video_subtitle(&job.id, job.run_id, &subtitle)?;
        db.save_video_progress(&job.id, job.run_id, &job.plan, "layout_ready")?;
        db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")?;
        return Ok(());
    }
    if job.plan.subtitle_review.is_none() && job.plan.scenes.is_empty() {
        job.plan.subtitle_review = Some(subtitles::SubtitleReview::new(
            db.video_subtitle_reference(&job.id)?,
        ));
        db.save_video_progress(&job.id, job.run_id, &job.plan, "proofreading")?;
    }
    db.register_video_subtitle(&job.id, job.run_id, &subtitle)?;
    let mut first = job.plan.scenes.last().map_or(0, |s| s.last + 1);
    if first > 0 {
        video::validate_scenes(&job.plan.scenes, 0, first)?;
    }
    let text_required =
        subtitles::pending(&job.plan) || (!job.plan.is_static() && first < job.plan.cues.len());
    let config = text_required
        .then(|| -> Result<crate::database::ai::ProviderConfig, String> {
            let provider_id = job
                .provider_id
                .as_deref()
                .ok_or("分镜模型已被移除，请新建任务。")?;
            db.get_provider(provider_id)
        })
        .transpose()?;
    if subtitles::pending(&job.plan) {
        let config = config.as_ref().ok_or("分镜模型已被移除，请新建任务。")?;
        let request = ai_commands::request(
            config.clone(),
            app.state::<SystemCredentials>().inner(),
            subtitles::PROMPT,
            String::new(),
        )
        .map_err(|error| video::model_failure(error.message))?;
        let provider = OpenAiCompatible::new(TIMEOUT, &request.base_url)
            .map_err(|error| video::model_failure(error.message))?
            .observed(&db, Some(&job.id), "proofreading");
        proofread_subtitles(&db, &mut job, &provider, &request, flag.clone()).await?;
        if digest(audio.clone()).await? != job.plan.audio_sha256 {
            return Err("校对期间原音频发生变化，请新建视频任务。".into());
        }
        let corrected = directory.join("proofread.srt");
        process::write_new(&corrected, video::to_srt(&job.plan.cues).as_bytes())?;
        db.register_video_subtitle(&job.id, job.run_id, &corrected)?;
        crate::completion::notify(
            app,
            &format!("{}:{}", job.id, job.run_id),
            crate::completion::Completion::Subtitles,
        );
    }
    if job.plan.is_static() {
        db.save_video_progress(&job.id, job.run_id, &job.plan, "layout_ready")?;
        db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")?;
        return Ok(());
    }
    if matches!(work, VideoWork::Transcript) {
        db.finish_video_transcript(&job.id, job.run_id)?;
        return Ok(());
    }
    while first < job.plan.cues.len() {
        let config = config.as_ref().ok_or("分镜模型已被移除，请新建任务。")?;
        if flag.load(Ordering::SeqCst) {
            return Err("视频任务已停止。".into());
        }
        let end = video::storyboard_batch_end(&job.plan.cues, first);
        let user = video::storyboard_input(&job.plan, first, end);
        let request = ai_commands::request(
            config.clone(),
            app.state::<SystemCredentials>().inner(),
            &if job.plan.image_provider_id.is_some() {
                video::ink::prompt()
            } else {
                video::storyboard_prompt()
            },
            if job.plan.image_provider_id.is_some() {
                video::ink::input(&job.plan, first, end)
            } else {
                user
            },
        )
        .map_err(|error| video::model_failure(error.message))?;
        let provider = OpenAiCompatible::new(TIMEOUT, &request.base_url)
            .map_err(|error| video::model_failure(error.message))?
            .observed(&db, Some(&job.id), "storyboard");
        let raw = tokio::select! { biased; _ = cancelled(flag.clone()) => return Err("视频任务已停止。".into()), response = provider.generate(request) => response.map_err(|error| video::model_failure(error.message))? };
        let scenes = if job.plan.image_provider_id.is_some() {
            video::ink::parse(&raw, first, end)
        } else {
            video::parse_storyboard(&raw, first, end)
        }
        .map_err(video::model_failure)?;
        video::scene_kits::validate(&job.plan.theme, &scenes).map_err(video::model_failure)?;
        job.plan.scenes.extend(scenes);
        db.save_video_progress(&job.id, job.run_id, &job.plan, "storyboard")?;
        first = end;
    }
    if flag.load(Ordering::SeqCst) {
        return Err("视频任务已停止。".into());
    }
    if job.plan.image_provider_id.is_some() {
        for index in 0..job.plan.scenes.len() {
            if flag.load(Ordering::SeqCst) {
                return Err("视频任务已停止。".into());
            }
            if job.plan.scenes[index].image.is_some() {
                continue;
            }
            let task = db.prepare_video_painting(&job.id, job.run_id, index)?;
            crate::cover_commands::execute_image_task(
                None,
                &db,
                app.state::<SystemCredentials>().inner(),
                app.state::<crate::ai::ActiveTasks>().inner(),
                &task,
                "video_ink",
                Some(flag.clone()),
            )
            .await
            .map_err(|e| {
                format!(
                    "第{}镜水墨画作生成失败：{} 已完成画作保留，继续时只处理未完成镜头。",
                    index + 1,
                    e.message
                )
            })?;
            job = db.video_job(&job.id)?;
        }
        db.video_image_snapshots(&job.project_id, &job.plan.scenes, job.chapter_id.as_deref())?;
    }
    db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")?;
    crate::completion::notify(
        app,
        &format!("{}:{}", job.id, job.run_id),
        crate::completion::Completion::Storyboard,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_storyboards_do_not_require_a_text_model_for_painting_resume() {
        let mut plan: video::VideoPlan = serde_json::from_value(serde_json::json!({
            "title":"原书","audioSha256":"hash","duration":2,
            "cues":[{"start":0,"end":1,"text":"第一句"}],
            "scenes":[{"first":0,"last":0,"kind":"opening","title":"开场",
                "beats":[{"cue":0,"object":"book","action":"draw","label":"书"}]}]
        }))
        .unwrap();
        assert!(!needs_text_model(&plan));
        plan.image_provider_id = Some("ink-model".into());
        assert!(needs_text_model(&plan));
        plan.image_provider_id = None;
        plan.cues.push(Cue {
            start: 1.0,
            end: 2.0,
            text: "第二句".into(),
        });
        assert!(needs_text_model(&plan));
        plan.scenes.clear();
        plan.cues.clear();
        assert!(needs_text_model(&plan));
        plan.mode = "static".into();
        assert!(!needs_text_model(&plan));
    }

    struct ReviewProvider {
        requests: Mutex<Vec<TextRequest>>,
        fail_at: Option<usize>,
    }

    impl TextProvider for ReviewProvider {
        fn generate(
            &self,
            request: TextRequest,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<String, crate::ai::AiError>> + Send + '_>,
        > {
            Box::pin(async move {
                let user: serde_json::Value = serde_json::from_str(&request.user).unwrap();
                assert_eq!(request.system, subtitles::PROMPT);
                assert_eq!(request.reasoning_effort.as_deref(), Some("high"));
                self.requests.lock().unwrap().push(request);
                if user["cues"][0]["index"].as_u64().map(|i| i as usize) == self.fail_at {
                    return Err(crate::ai::AiError::new("timeout", "本机模拟超时"));
                }
                Ok(serde_json::to_string(
                    &user["cues"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|cue| serde_json::json!({"index":cue["index"],"text":"我是甲子"}))
                        .collect::<Vec<_>>(),
                )
                .unwrap())
            })
        }
    }

    #[tokio::test]
    async fn subtitle_proofreading_resumes_saved_batches_and_preserves_original_srt() {
        let (dir, db, input) = crate::database::video::tests::fixture();
        let job = db.create_video_job(input).unwrap();
        let mut job = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        job.plan.duration = 65.0;
        job.plan.cues = (0..65)
            .map(|i| Cue {
                start: i as f64,
                end: i as f64 + 0.9,
                text: "我是夹子".into(),
            })
            .collect();
        job.plan.subtitle_review = Some(subtitles::SubtitleReview::new(
            subtitles::SubtitleReference::from_prompt(
                "原书".into(),
                String::new(),
                "## 固定开场\n我是甲子",
            ),
        ));
        db.save_video_progress(&job.id, job.run_id, &job.plan, "proofreading")
            .unwrap();
        let original = video::to_srt(&job.plan.cues);
        let original_path = dir.path().join("original.srt");
        process::write_new(&original_path, original.as_bytes()).unwrap();
        db.register_video_subtitle(&job.id, job.run_id, &original_path)
            .unwrap();
        assert_eq!(db.video_job(&job.id).unwrap().stage, "proofreading");
        let request = TextRequest {
            base_url: "http://localhost/v1".into(),
            provider_name: "测试文本服务".into(),
            model: "selected-model".into(),
            reasoning_effort: Some("high".into()),
            retry_count: 0,
            key: None,
            system: String::new(),
            user: String::new(),
        };
        let flag = Arc::new(AtomicBool::new(false));
        let provider = ReviewProvider {
            requests: Mutex::new(vec![]),
            fail_at: Some(60),
        };
        assert!(
            proofread_subtitles(&db, &mut job, &provider, &request, flag.clone())
                .await
                .unwrap_err()
                .contains("本机模拟超时")
        );
        assert_eq!(provider.requests.lock().unwrap().len(), 2);
        let saved = db.video_job(&job.id).unwrap();
        assert_eq!(saved.plan.subtitle_review.as_ref().unwrap().completed, 60);
        assert_eq!(saved.plan.cues[59].text, "我是甲子");
        assert_eq!(saved.plan.cues[60].text, "我是夹子");
        assert!(saved.plan.scenes.is_empty());
        assert_eq!(std::fs::read_to_string(&original_path).unwrap(), original);
        db.recover_video_jobs().unwrap();
        assert!(db
            .save_video_progress(&job.id, job.run_id, &job.plan, "proofreading")
            .is_err());
        drop(db);
        let db = Database::open(dir.path().join("data.sqlite3"));
        let mut resumed = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let provider = ReviewProvider {
            requests: Mutex::new(vec![]),
            fail_at: None,
        };
        proofread_subtitles(&db, &mut resumed, &provider, &request, flag.clone())
            .await
            .unwrap();
        assert_eq!(provider.requests.lock().unwrap().len(), 1);
        assert_eq!(resumed.plan.subtitle_review.as_ref().unwrap().completed, 65);
        assert!(resumed.plan.cues.iter().all(|cue| cue.text == "我是甲子"));
        let corrected = dir.path().join("proofread.srt");
        process::write_new(&corrected, video::to_srt(&resumed.plan.cues).as_bytes()).unwrap();
        db.register_video_subtitle(&resumed.id, resumed.run_id, &corrected)
            .unwrap();
        assert_eq!(db.video_job(&resumed.id).unwrap().stage, "storyboard");
        assert_eq!(std::fs::read_to_string(&original_path).unwrap(), original);
        proofread_subtitles(&db, &mut resumed, &provider, &request, flag.clone())
            .await
            .unwrap();
        assert_eq!(
            provider.requests.lock().unwrap().len(),
            1,
            "completed review must not be requested again"
        );
        db.end_video_job(&resumed.id, resumed.run_id, "awaiting_confirmation", "")
            .unwrap();
        db.edit_video_plan(&resumed.id, resumed.plan.cues.clone(), vec![])
            .unwrap();
        assert!(db
            .video_job(&resumed.id)
            .unwrap()
            .plan
            .subtitle_review
            .is_none());

        // A stop before the next request does not call the provider or advance the saved cursor.
        resumed = db
            .claim_video_job(&resumed.id, VideoWork::Prepare, None)
            .unwrap();
        resumed.plan.subtitle_review = Some(subtitles::SubtitleReview::new(Default::default()));
        db.save_video_progress(&resumed.id, resumed.run_id, &resumed.plan, "proofreading")
            .unwrap();
        flag.store(true, Ordering::SeqCst);
        assert!(
            proofread_subtitles(&db, &mut resumed, &provider, &request, flag)
                .await
                .is_err()
        );
        assert_eq!(provider.requests.lock().unwrap().len(), 1);
        assert_eq!(
            db.video_job(&resumed.id)
                .unwrap()
                .plan
                .subtitle_review
                .unwrap()
                .completed,
            0
        );
    }

    fn fixture(directory: &Path) -> (ActiveVideo, VideoJob) {
        (
            ActiveVideo {
                id: "job".into(),
                run_id: 2,
                flag: Arc::new(AtomicBool::new(false)),
                started_at: 1234,
                directory: Some(directory.to_path_buf()),
            },
            VideoJob {
                chapter_id: None,

                draft_updated_at: None,
                id: "job".into(),
                project_id: "book".into(),
                audio_asset_id: None,
                source_subtitle_id: None,
                provider_id: None,
                status: "running".into(),
                stage: "transcribing".into(),
                run_id: 2,
                plan: Default::default(),
                error: String::new(),
                subtitle_asset_id: None,
                video_asset_id: None,
                created_at: String::new(),
                updated_at: String::new(),
            },
        )
    }

    #[test]
    fn progress_is_scoped_to_the_active_job_run_and_stage() {
        let directory = tempfile::tempdir().unwrap();
        let (active, mut job) = fixture(directory.path());
        std::fs::write(directory.path().join("progress.json"), r#"{"stage":"transcribing","phase":"recognizing","startedAt":99,"completed":30,"total":100,"cueCount":3,"preview":[{"start":27,"end":30,"text":"preview"}]}"#).unwrap();
        let progress = active_progress(&active, &job).unwrap();
        assert_eq!(progress.started_at, 1234);
        assert_eq!(progress.completed, 30.0);
        assert_eq!(progress.preview[0].text, "preview");
        job.stage = "storyboard".into();
        let progress = active_progress(&active, &job).unwrap();
        assert_eq!(progress.started_at, 1234);
        assert!(progress.preview.is_empty());
        assert!(progress.phase.is_empty());
        job.run_id = 3;
        assert!(active_progress(&active, &job).is_none());
        job.run_id = 2;
        job.id = "other-job".into();
        assert!(active_progress(&active, &job).is_none());
        job.id = "job".into();
        job.status = "cancelled".into();
        assert!(active_progress(&active, &job).is_none());
    }

    #[test]
    fn missing_or_invalid_telemetry_keeps_the_job_and_run_clock_available() {
        let directory = tempfile::tempdir().unwrap();
        let (active, job) = fixture(directory.path());
        assert_eq!(active_progress(&active, &job).unwrap().started_at, 1234);
        std::fs::write(directory.path().join("progress.json"), "incomplete").unwrap();
        let progress = active_progress(&active, &job).unwrap();
        assert_eq!(progress.started_at, 1234);
        assert_eq!(progress.completed, 0.0);
        assert!(progress.preview.is_empty());
    }

    #[test]
    fn rendering_frame_counts_are_exposed_in_the_existing_job_view() {
        let directory = tempfile::tempdir().unwrap();
        let (active, mut job) = fixture(directory.path());
        job.stage = "rendering".into();
        std::fs::write(
            directory.path().join("progress.json"),
            r#"{"stage":"rendering","phase":"rendering_frames","completed":144,"total":480}"#,
        )
        .unwrap();
        let view = serde_json::to_value(VideoJobView {
            progress: active_progress(&active, &job),
            preview: None,
            job,
        })
        .unwrap();
        assert_eq!(view["id"], "job");
        assert_eq!(view["progress"]["startedAt"], 1234);
        assert_eq!(view["progress"]["phase"], "rendering_frames");
        assert_eq!(view["progress"]["completed"], 144.0);
        assert_eq!(view["progress"]["total"], 480.0);
        assert_eq!(view["progress"]["preview"], serde_json::json!([]));
    }

    #[test]
    fn subtitle_encoding_telemetry_keeps_its_units_speed_and_timestamp() {
        let directory = tempfile::tempdir().unwrap();
        let (active, mut job) = fixture(directory.path());
        job.stage = "rendering".into();
        std::fs::write(
            directory.path().join("progress.json"),
            r#"{"stage":"rendering","phase":"rendering_subtitles","completed":41.5,"total":100,"unit":"seconds","speed":1.25,"updatedAt":60000}"#,
        )
        .unwrap();
        let progress = serde_json::to_value(active_progress(&active, &job).unwrap()).unwrap();
        assert_eq!(progress["startedAt"], 1234);
        assert_eq!(progress["completed"], 41.5);
        assert_eq!(progress["unit"], "seconds");
        assert_eq!(progress["speed"], 1.25);
        assert_eq!(progress["updatedAt"], 60000);
    }
}
