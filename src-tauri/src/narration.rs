use crate::{
    database::{narration::NarrationJob, Database},
    video_process as process,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Manager, State, WebviewWindow};

pub const MAX_SCRIPT_CHARS: usize = 30_000;

const MODEL: &str = "Qwen/Qwen3-TTS-12Hz-0.6B-Base";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NarrationSettings {
    pub python_path: String,
    pub model_path: String,
    pub profile_path: String,
    pub ffmpeg_path: String,
}

impl NarrationSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !cfg!(windows) {
            return Err("本地单人配音目前支持 Windows。".into());
        }
        for (label, path) in [
            ("Python", &self.python_path),
            ("FFmpeg", &self.ffmpeg_path),
            ("音色", &self.profile_path),
        ] {
            if !Path::new(path).is_absolute() || !Path::new(path).is_file() {
                return Err(format!("{label}文件缺失，请重新导入本机配音配置。"));
            }
        }
        let model = Path::new(&self.model_path);
        if !model.is_absolute()
            || !model.join("model.safetensors").is_file()
            || !model.join("speech_tokenizer/model.safetensors").is_file()
        {
            return Err("本地 Qwen3-TTS 模型文件不完整，请检查模型目录。".into());
        }
        if Path::new(&self.profile_path)
            .extension()
            .and_then(|x| x.to_str())
            != Some("safetensors")
        {
            return Err("音色必须为 safetensors 文件。".into());
        }
        let info: serde_json::Value = serde_json::from_str(&process::read_small(
            &Path::new(&self.profile_path).with_extension("json"),
        )?)
        .map_err(|_| "音色说明文件无效。")?;
        if info["model"] != MODEL
            || info["reference_text"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty() || s.chars().count() > 1000)
        {
            return Err("请选择已确认的 Qwen3-TTS 0.6B 音色文件及对应说明。".into());
        }
        if fs::metadata(&self.profile_path)
            .map_err(|e| e.to_string())?
            .len()
            > 2_000_000
        {
            return Err("音色文件过大。".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NarrationInput {
    pub project_id: String,
    pub chapter_id: Option<String>,
    pub title: String,
    pub text: String,
}
impl NarrationInput {
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || self.title.chars().count() > 100 {
            return Err("请填写不超过 100 字的配音标题。".into());
        }
        if self.text.trim().is_empty() || self.text.chars().count() > MAX_SCRIPT_CHARS {
            return Err("请填写 1—30000 字的正式讲稿。".into());
        }
        Ok(())
    }
}

struct Active {
    id: String,
    project: String,
    directory: PathBuf,
    flag: Arc<AtomicBool>,
}
#[derive(Default)]
pub struct NarrationRuntime(Mutex<Option<Active>>);
impl NarrationRuntime {
    pub fn stop_all(&self) {
        if let Ok(active) = self.0.lock() {
            if let Some(a) = active.as_ref() {
                a.flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NarrationView {
    configured: bool,
    settings_error: Option<String>,
    jobs: Vec<NarrationJob>,
    active_id: Option<String>,
    active_project_id: Option<String>,
    progress: Option<serde_json::Value>,
}
fn main_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("仅主工作台可以操作本地配音。".into())
    }
}

#[tauri::command]
pub fn narration_snapshot(
    database: State<'_, Database>,
    runtime: State<'_, NarrationRuntime>,
    project_id: String,
    chapter_id: Option<String>,
) -> Result<NarrationView, String> {
    let settings = database.narration_settings()?;
    let settings_error = settings.as_ref().and_then(|s| s.validate().err());
    let active = runtime.0.lock().map_err(|_| "配音状态不可用。")?;
    let progress = active
        .as_ref()
        .filter(|a| a.project == project_id)
        .and_then(|a| process::read_small(&a.directory.join("progress.json")).ok())
        .and_then(|s| serde_json::from_str(&s).ok());
    Ok(NarrationView {
        configured: settings.is_some() && settings_error.is_none(),
        settings_error,
        jobs: database.narration_jobs(&project_id, chapter_id.as_deref())?,
        active_id: active.as_ref().map(|a| a.id.clone()),
        active_project_id: active.as_ref().map(|a| a.project.clone()),
        progress,
    })
}

pub fn import_settings(database: &Database, path: &Path) -> Result<(), String> {
    let mut settings: NarrationSettings = serde_json::from_str(&process::read_small(path)?)
        .map_err(|_| "请选择本机配音配置 JSON 文件。")?;
    settings.validate()?;
    let tensor = fs::read(&settings.profile_path).map_err(|e| e.to_string())?;
    let metadata = fs::read(Path::new(&settings.profile_path).with_extension("json"))
        .map_err(|e| e.to_string())?;
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(&tensor);
    hash.update(&metadata);
    let key: String = hash.finalize().iter().map(|v| format!("{v:02x}")).collect();
    let directory = database.narration_voice_directory().join(key);
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    for (name, bytes) in [
        ("voice-profile.safetensors", tensor),
        ("voice-profile.json", metadata),
    ] {
        let target = directory.join(name);
        if target.exists() {
            if fs::read(&target).map_err(|e| e.to_string())? != bytes {
                return Err("已导入音色文件发生变化，请检查本地数据目录。".into());
            }
        } else {
            process::write_new(&target, &bytes)?;
        }
    }
    settings.profile_path = directory
        .join("voice-profile.safetensors")
        .to_string_lossy()
        .into();
    database.save_narration_settings(&settings)
}

#[tauri::command]
pub async fn import_narration_settings(
    app: AppHandle,
    window: WebviewWindow,
    path: String,
) -> Result<(), String> {
    main_only(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = app.state::<NarrationRuntime>();
        let active = runtime.0.lock().map_err(|_| "配音状态不可用。")?;
        if active.is_some() {
            return Err("请先等待配音完成或取消，再更换配置。".into());
        }
        import_settings(&app.state::<Database>(), Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn import_narration_text(window: WebviewWindow, path: String) -> Result<String, String> {
    main_only(&window)?;
    let path = PathBuf::from(path);
    if !matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("txt" | "md")
    ) {
        return Err("请选择 UTF-8 TXT 或 Markdown 讲稿。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let text = process::read_small(&path)?
            .trim_start_matches('\u{feff}')
            .trim()
            .to_owned();
        if text.is_empty() || text.chars().count() > MAX_SCRIPT_CHARS {
            return Err("讲稿须为 1—30000 字。".into());
        }
        Ok(text)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn narration_error(output: &Path, process_error: String) -> String {
    process::read_small(output)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|value| value["error"].as_str().map(str::to_owned))
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| process_error.replace("视频", "配音"))
}

pub fn run_local(
    database: &Database,
    id: &str,
    input: &NarrationInput,
    settings: &NarrationSettings,
    directory: &Path,
    flag: Arc<AtomicBool>,
) -> Result<String, String> {
    settings.validate()?;
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    // Resolve Windows redirected app-data paths before atomic file operations.
    let resolved_directory = fs::canonicalize(directory).map_err(|e| e.to_string())?;
    let directory = resolved_directory.as_path();
    let script = directory.join("narration.py");
    process::write_new(&script, include_bytes!("../narration/worker.py"))?;
    let request = serde_json::json!({"text":input.text,"settings":settings});
    let source = directory.join("input.json");
    process::write_new(
        &source,
        &serde_json::to_vec(&request).map_err(|e| e.to_string())?,
    )?;
    process::write_new(&directory.join("讲稿.txt"), input.text.as_bytes())?;
    let output = directory.join("output.json");
    process::run(
        &settings.python_path,
        &script,
        &source,
        &output,
        flag.clone(),
        Duration::from_secs(36 * 3600),
    )
    .map_err(|error| narration_error(&output, error))?;
    if flag.load(Ordering::SeqCst) {
        return Err("配音已停止。".into());
    }
    let result: serde_json::Value =
        serde_json::from_str(&process::read_small(&output)?).map_err(|_| "配音输出信息无效。")?;
    let duration = result["durationSeconds"]
        .as_f64()
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or("配音时长无效。")?;
    let audio = directory.join("我的声音.wav");
    if result["sampleRate"] != 48000
        || result["channels"] != 1
        || fs::metadata(&audio).map_err(|e| e.to_string())?.len() < 44
    {
        return Err("配音文件校验失败。".into());
    }
    let named_audio = directory.join(format!(
        "{}-我的声音.wav",
        crate::database::safe_book_name(&input.title)
    ));
    fs::rename(&audio, &named_audio).map_err(|e| e.to_string())?;
    database.finish_narration(id, &named_audio, duration)
}

#[tauri::command]
pub fn start_narration(
    app: AppHandle,
    window: WebviewWindow,
    input: NarrationInput,
) -> Result<String, String> {
    main_only(&window)?;
    input.validate()?;
    let database = app.state::<Database>();
    let settings = database
        .narration_settings()?
        .ok_or("请先导入本机配音配置。")?;
    settings.validate()?;
    let runtime = app.state::<NarrationRuntime>();
    let mut active = runtime.0.lock().map_err(|_| "配音状态不可用。")?;
    if active.is_some() {
        return Err("已有单人配音正在处理，请稍后再试。".into());
    }
    let book = database.get_project(&input.project_id)?;
    let id = database.start_narration(&input, &settings)?;
    let directory = Path::new(&book.workspace_path).join("narration").join(&id);
    let flag = Arc::new(AtomicBool::new(false));
    *active = Some(Active {
        id: id.clone(),
        project: input.project_id.clone(),
        directory: directory.clone(),
        flag: flag.clone(),
    });
    crate::completion::workflow_changed(&app);
    let task = id.clone();
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let database = app.state::<Database>();
        let outcome = run_local(
            &database,
            &task,
            &input,
            &settings,
            &directory,
            flag.clone(),
        );
        match outcome {
            Ok(asset) => {
                crate::completion::notify(&app, &asset, crate::completion::Completion::Audio)
            }
            Err(error) => {
                let cancelled = flag.load(Ordering::SeqCst);
                let _ = database.end_generation(
                    &task,
                    if cancelled { "cancelled" } else { "failed" },
                    if cancelled {
                        "cancelled"
                    } else {
                        "local_narration"
                    },
                    &error,
                );
                crate::completion::workflow_changed(&app);
            }
        }
        if let Ok(mut active) = app.state::<NarrationRuntime>().0.lock() {
            if active.as_ref().is_some_and(|a| a.id == task) {
                *active = None;
            }
        }
    });
    Ok(id)
}

#[tauri::command]
pub fn cancel_narration(
    app: AppHandle,
    window: WebviewWindow,
    database: State<'_, Database>,
    runtime: State<'_, NarrationRuntime>,
    project_id: String,
    id: String,
) -> Result<(), String> {
    main_only(&window)?;
    database.cancel_narration(&project_id, &id)?;
    if let Some(active) = runtime
        .0
        .lock()
        .map_err(|_| "配音状态不可用。")?
        .as_ref()
        .filter(|a| a.id == id)
    {
        active.flag.store(true, Ordering::SeqCst);
    }
    crate::completion::workflow_changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narration_accepts_thirty_thousand_characters_but_rejects_larger_or_blank_text() {
        let mut input = NarrationInput {
            project_id: "book".into(),
            chapter_id: None,
            title: "讲稿".into(),
            text: "字".repeat(30_000),
        };
        assert!(input.validate().is_ok());
        input.text.push('字');
        assert!(input.validate().is_err());
        input.text = "  ".into();
        assert!(input.validate().is_err());
    }

    #[test]
    fn reports_the_worker_error_without_dependency_warnings_or_tracebacks() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("output.json");
        let message = "第 11/25 段（193 字）配音失败：模型生成的单段音频异常偏长。";
        fs::write(&output, serde_json::json!({"error": message}).to_string()).unwrap();
        assert_eq!(
            narration_error(&output, "SoX warning; Traceback".into()),
            message
        );
    }

    #[test]
    fn keeps_process_errors_when_the_worker_cannot_report_one() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("output.json");
        let fallback = || "视频处理失败：无法启动 Python".to_owned();
        assert_eq!(
            narration_error(&output, fallback()),
            "配音处理失败：无法启动 Python"
        );
        for invalid in ["not json", r#"{"error":" "}"#, r#"{"durationSeconds":10}"#] {
            fs::write(&output, invalid).unwrap();
            assert_eq!(
                narration_error(&output, fallback()),
                "配音处理失败：无法启动 Python"
            );
        }
    }
}
