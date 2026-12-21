use super::{
    assets,
    projects::{self, NOW},
    Database,
};
use crate::video::{
    validate_cues, validate_scenes, validate_theme, Cue, Scene, VideoPlan, VideoSettings, VideoWork,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};

mod editor;
pub(super) mod ink;
mod revision;

#[derive(Debug)]
pub struct VideoImageSnapshot {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub sha256: String,
}
fn read_image(c: &Connection, project: &str, id: &str) -> Result<VideoImageSnapshot, String> {
    let path = asset_path(c, project, id, "image")?;
    read_image_file(&path)
}
fn read_image_file(path: &Path) -> Result<VideoImageSnapshot, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take((crate::ai::images::MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let (extension, _, _) = crate::ai::images::validate_image(&bytes).map_err(|e| e.message)?;
    let sha256 = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(VideoImageSnapshot {
        bytes,
        extension,
        sha256,
    })
}

pub(super) fn freeze_static_background(
    c: &Connection,
    project: &str,
    chapter_id: Option<&str>,
    config: &mut crate::video::StaticVideoConfig,
) -> Result<(), String> {
    config.validate()?;
    super::chapters::asset_scope(c, project, &config.background.asset_id, chapter_id, true)?;
    let sha256 = read_image(c, project, &config.background.asset_id)?.sha256;
    if !config.background.sha256.is_empty() && config.background.sha256 != sha256 {
        return Err("背景图内容已变化，请重新选择图片后保存。".into());
    }
    config.background.sha256 = sha256;
    Ok(())
}

const COLUMNS: &str = "id,project_id,audio_asset_id,source_subtitle_id,provider_id,status,stage,run_id,plan_json,error,subtitle_asset_id,video_asset_id,created_at,updated_at,json_extract(editor_draft_json,'$.updatedAt'),chapter_id";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoJob {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    pub project_id: String,
    pub audio_asset_id: Option<String>,
    pub source_subtitle_id: Option<String>,
    pub provider_id: Option<String>,
    pub status: String,
    pub stage: String,
    pub run_id: i64,
    pub plan: VideoPlan,
    pub error: String,
    pub subtitle_asset_id: Option<String>,
    pub video_asset_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub draft_updated_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartVideoInput {
    #[serde(default)]
    pub background_music: Option<crate::video::BackgroundMusic>,
    #[serde(default = "crate::video::animation_mode")]
    pub mode: String,
    #[serde(default)]
    pub static_config: Option<crate::video::StaticVideoConfig>,
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    pub audio_asset_id: String,
    pub subtitle_asset_id: Option<String>,
    pub provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_provider_id: Option<String>,
}

fn row(r: &Row<'_>) -> rusqlite::Result<VideoJob> {
    let raw: String = r.get(8)?;
    let plan = crate::video::parse_saved_plan(&raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(VideoJob {
        id: r.get(0)?,
        chapter_id: r.get(15)?,
        project_id: r.get(1)?,
        audio_asset_id: r.get(2)?,
        source_subtitle_id: r.get(3)?,
        provider_id: r.get(4)?,
        status: r.get(5)?,
        stage: r.get(6)?,
        run_id: r.get(7)?,
        plan,
        error: r.get(9)?,
        subtitle_asset_id: r.get(10)?,
        video_asset_id: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
        draft_updated_at: r.get(14)?,
    })
}

pub(super) fn get(c: &Connection, id: &str) -> Result<VideoJob, String> {
    c.query_row(
        &format!("SELECT {COLUMNS} FROM video_jobs WHERE id=?1"),
        [id],
        row,
    )
    .map_err(|_| "视频任务不存在。".into())
}

pub(super) fn recover(c: &Connection) -> Result<(), String> {
    c.execute("UPDATE video_jobs SET status='failed',run_id=run_id+1,error='上次执行被中断，请手动重试；已保存字幕和分镜保留。' WHERE status='running'", []).map_err(|e| e.to_string())?;
    Ok(())
}

fn asset_path(c: &Connection, project: &str, id: &str, kind: &str) -> Result<PathBuf, String> {
    let path: String = c
        .query_row(
            "SELECT file_path FROM assets WHERE id=?1 AND project_id=?2 AND asset_type=?3",
            params![id, project, kind],
            |r| r.get(0),
        )
        .map_err(|_| "请选择本书中对应类型的素材。")?;
    let path = std::fs::canonicalize(path).map_err(|_| "素材文件缺失，请先重新定位。")?;
    if !path.is_file() || assets::asset_type(&path)? != kind {
        return Err("素材不是对应类型的可读取文件。".into());
    }
    Ok(path)
}

pub(super) fn freeze_background_music(
    c: &Connection,
    project: &str,
    chapter: Option<&str>,
    music: &mut crate::video::BackgroundMusic,
) -> Result<PathBuf, String> {
    music.validate()?;
    super::chapters::require_scope(c, project, chapter)?;
    let path = asset_path(c, project, &music.asset_id, "audio")?;
    let hash = crate::video_process::fingerprint(&path)?;
    if !music.sha256.is_empty() && music.sha256 != hash {
        return Err("背景音乐文件已变化，请重新选择音乐后保存。".into());
    }
    music.sha256 = hash;
    Ok(path)
}

impl Database {
    pub fn video_background_music(&self, job: &VideoJob) -> Result<Option<PathBuf>, String> {
        self.with_connection(|c| {
            job.plan
                .background_music
                .clone()
                .map(|mut music| {
                    freeze_background_music(
                        c,
                        &job.project_id,
                        job.chapter_id.as_deref(),
                        &mut music,
                    )
                })
                .transpose()
        })
    }
    pub fn import_video_image(
        &self,
        project: &str,
        path: &str,
        chapter_id: Option<&str>,
    ) -> Result<String, String> {
        let path = Path::new(path);
        if assets::asset_type(path)? != "image" {
            return Err("请选择静态PNG、JPEG或WebP图片。".into());
        }
        read_image_file(path)?;
        self.with_connection(|c| {
            assets::register_existing(c, project, path, Some("image"), None, chapter_id)
        })
    }
    pub fn read_video_image(&self, project: &str, id: &str) -> Result<Vec<u8>, String> {
        self.with_connection(|c| Ok(read_image(c, project, id)?.bytes))
    }
    pub fn video_cover_text(
        &self,
        project: &str,
        asset: &str,
        chapter: Option<&str>,
    ) -> Result<Option<super::image_generation::CoverText>, String> {
        self.with_connection(|c| {
            super::chapters::asset_scope(c, project, asset, chapter, true)?;
            let path = asset_path(c, project, asset, "image")?;
            // Exports retain the workspace path, which can include directory aliases.
            let mut covers = c.prepare(
                "SELECT exported_path FROM cover_versions WHERE project_id=?1 AND exported_path IS NOT NULL
                 UNION ALL
                 SELECT a.file_path FROM ai_tasks t JOIN assets a ON a.id=t.asset_id
                 WHERE t.project_id=?1 AND t.kind='cover' AND json_extract(t.input_json,'$.coverText') IS NOT NULL",
            ).map_err(|e| e.to_string())?;
            let paths = covers.query_map([project], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            for candidate in paths {
                let candidate = PathBuf::from(candidate.map_err(|e| e.to_string())?);
                if candidate == path || candidate.canonicalize().is_ok_and(|resolved| resolved == path) {
                    return Ok(None);
                }
            }
            let book = projects::get(c, project)?.input.title;
            let saved: Option<String> = c.query_row(
                "SELECT config_json FROM cover_versions WHERE project_id=?1 AND chapter_id IS ?2
                 AND json_extract(config_json,'$.backgroundAssetId')=?3 ORDER BY version_no DESC LIMIT 1",
                params![project, chapter, asset], |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?;
            if let Some(json) = saved {
                let cover: super::covers::CoverConfig = serde_json::from_str(&json).map_err(|e| e.to_string())?;
                return Ok(cover.video_text(book));
            }
            let title = match chapter {
                Some(id) => super::chapters::get_chapter(c, project, id)?.input.title,
                None => book.clone(),
            };
            Ok(Some(super::image_generation::CoverText {
                title,
                subtitle: String::new(),
                book_label: chapter.map(|_| book),
                brand: super::covers::COVER_BRAND.into(),
                footer: None,
            }))
        })
    }
    pub fn video_image_snapshots(
        &self,
        project: &str,
        scenes: &[Scene],
        chapter_id: Option<&str>,
    ) -> Result<BTreeMap<String, VideoImageSnapshot>, String> {
        self.with_connection(|c| {
            let mut snapshots = BTreeMap::new();
            for image in scenes.iter().filter_map(|s| s.image.as_ref()) {
                image.validate()?;
                super::chapters::asset_scope(c, project, &image.asset_id, chapter_id, true)?;
                if !snapshots.contains_key(&image.asset_id) {
                    snapshots.insert(
                        image.asset_id.clone(),
                        read_image(c, project, &image.asset_id)?,
                    );
                }
                if image.sha256 != snapshots[&image.asset_id].sha256 {
                    return Err(
                        "图片内容已变化，请重新核对来源和裁切并保存校对，再生成试片或整片。".into(),
                    );
                }
            }
            Ok(snapshots)
        })
    }
    pub fn static_video_background(
        &self,
        job: &VideoJob,
    ) -> Result<Option<VideoImageSnapshot>, String> {
        job.plan.validate_mode()?;
        let Some(config) = &job.plan.static_config else {
            return Ok(None);
        };
        self.with_connection(|c| {
            super::chapters::asset_scope(
                c,
                &job.project_id,
                &config.background.asset_id,
                job.chapter_id.as_deref(),
                true,
            )?;
            let snapshot = read_image(c, &job.project_id, &config.background.asset_id)?;
            if snapshot.sha256 != config.background.sha256 {
                return Err("背景图内容已变化，请重新选择并保存设置。".into());
            }
            Ok(Some(snapshot))
        })
    }

    pub fn video_settings(&self) -> Result<VideoSettings, String> {
        self.with_connection(|c| {
            let raw: Option<String> = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key='video_runtime'",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            raw.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
                .unwrap_or(Ok(VideoSettings::default()))
        })
    }

    pub fn save_video_settings(&self, settings: &VideoSettings) -> Result<(), String> {
        for path in [
            &settings.engine_root,
            &settings.node_path,
            &settings.python_path,
            &settings.model_path,
        ] {
            if !path.is_empty() && (!Path::new(path).is_absolute() || path.len() > 4096) {
                return Err("运行环境必须使用绝对路径。".into());
            }
        }
        self.with_connection(|c| {
            c.execute("INSERT INTO app_settings(key,value) VALUES('video_runtime',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [serde_json::to_string(settings).map_err(|e| e.to_string())?]).map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn video_jobs(
        &self,
        project_id: &str,
        chapter_id: Option<&str>,
    ) -> Result<Vec<VideoJob>, String> {
        self.with_connection(|c| {
            super::chapters::require_scope(c, project_id, chapter_id)?;
            let mut q = c.prepare(&format!("SELECT {COLUMNS} FROM video_jobs WHERE project_id=?1 AND chapter_id IS ?2 ORDER BY created_at DESC,id DESC")).map_err(|e| e.to_string())?;
            let rows = q.query_map(params![project_id,chapter_id], row).map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
        })
    }

    pub fn video_job(&self, id: &str) -> Result<VideoJob, String> {
        self.with_connection(|c| get(c, id))
    }
    pub fn video_subtitle_reference(
        &self,
        id: &str,
    ) -> Result<crate::video::subtitles::SubtitleReference, String> {
        self.with_connection(|c| {
            let job = get(c, id)?;
            let book = projects::get(c, &job.project_id)?;
            let frozen = match &job.audio_asset_id {
                Some(asset) => super::audio::prompt_for_asset(c, &job.project_id, asset)?,
                None => None,
            };
            let prompt = match frozen {
                Some(prompt) => prompt,
                None => c.query_row(
                    "SELECT json_extract(content_json,'$.audioPrompt') FROM writing_versions WHERE project_id=?1 AND chapter_id IS ?2 AND kind='publishing' ORDER BY version_no DESC LIMIT 1",
                    params![job.project_id,job.chapter_id], |row| row.get::<_, String>(0),
                ).optional().map_err(|e| e.to_string())?.unwrap_or_default(),
            };
            Ok(crate::video::subtitles::SubtitleReference::from_prompt(book.input.title, book.input.author, &prompt))
        })
    }
    pub fn recover_video_jobs(&self) -> Result<(), String> {
        self.with_connection(|c| recover(c))
    }
    pub fn export_video_subtitles(&self, id: &str) -> Result<String, String> {
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            let job = get(&tx, id)?;
            validate_cues(&job.plan.cues, job.plan.duration)?;
            let book = projects::get(&tx, &job.project_id)?;
            let directory = Path::new(&book.workspace_path).join("video").join(id);
            std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
            let path = directory.join(format!("subtitles-{}.srt", projects::new_id(&tx)?));
            crate::video_process::write_new(
                &path,
                crate::video::to_srt(&job.plan.cues).as_bytes(),
            )?;
            let asset = assets::register_existing(
                &tx,
                &job.project_id,
                &path,
                Some("subtitle"),
                None,
                job.chapter_id.as_deref(),
            )?;
            tx.execute(
                "UPDATE video_jobs SET subtitle_asset_id=?1 WHERE id=?2",
                params![asset, id],
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(asset)
        })
    }
    pub fn video_asset_path(&self, project: &str, id: &str, kind: &str) -> Result<PathBuf, String> {
        self.with_connection(|c| asset_path(c, project, id, kind))
    }

    pub fn create_video_job(&self, input: StartVideoInput) -> Result<VideoJob, String> {
        crate::video::validate_new_theme(input.theme.as_deref().unwrap_or("classic"))?;
        self.create_bound_video_job(input, None)
    }

    pub(crate) fn create_bound_video_job(
        &self,
        input: StartVideoInput,
        binding: Option<&super::automation::Binding<'_>>,
    ) -> Result<VideoJob, String> {
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            super::chapters::require_scope(&tx,&input.project_id,input.chapter_id.as_deref())?;
            let book = projects::get(&tx, &input.project_id)?;
            super::chapters::asset_scope(&tx,&book.id,&input.audio_asset_id,input.chapter_id.as_deref(),false)?;
            asset_path(&tx, &book.id, &input.audio_asset_id, "audio")?;
            if let Some(id) = &input.subtitle_asset_id {
                super::chapters::asset_scope(&tx,&book.id,id,input.chapter_id.as_deref(),false)?;
                let path = asset_path(&tx, &book.id, id, "subtitle")?;
                if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("srt")) { return Err("原声字幕请使用 SRT 格式。".into()); }
            }
            if input.mode != "static" {
                let provider = super::ai::provider(&tx, &input.provider_id)?;
                if provider.input.model_kind != "text" || !provider.input.is_enabled { return Err("请选择已启用的文本模型生成分镜。".into()); }
            }
            let id = projects::new_id(&tx)?;
            let theme = input.theme.as_deref().unwrap_or("classic");
            validate_theme(theme)?;
            if let Some(id) = &input.image_provider_id {
                let image = super::ai::provider(&tx,id)?;
                if theme != "ink" || image.input.model_kind != "image" || !image.input.is_enabled { return Err("水墨视频请选择已启用的图片模型。".into()); }
            }
            let mut plan = VideoPlan { background_music: input.background_music, mode: input.mode, static_config: input.static_config, title: book.input.title, theme: theme.into(), image_provider_id: input.image_provider_id, ..Default::default() };
            plan.validate_mode()?;
            if let Some(music) = &mut plan.background_music {
                freeze_background_music(&tx, &book.id, input.chapter_id.as_deref(), music)?;
            }
            if let Some(config) = &mut plan.static_config {
                freeze_static_background(&tx, &book.id, input.chapter_id.as_deref(), config)?;
            }
            let provider_id = if plan.is_static() { None } else { Some(input.provider_id.as_str()) };
            if let Some(binding) = binding {
                plan.audio_sha256 = tx.query_row("SELECT a.output_sha256 FROM automation_runs r JOIN audio_jobs a ON a.id=r.audio_job_id WHERE r.id=?1 AND a.asset_id=?2 AND a.status='succeeded'",params![binding.id,input.audio_asset_id],|row|row.get::<_,String>(0)).map_err(|_|"自动视频缺少对应音频的归档摘要。")?;
                if plan.audio_sha256.is_empty() { return Err("自动视频缺少音频摘要。".into()); }
            }
            tx.execute(&format!("INSERT INTO video_jobs(id,project_id,audio_asset_id,source_subtitle_id,provider_id,status,stage,plan_json,created_at,updated_at,chapter_id) VALUES(?1,?2,?3,?4,?5,'draft','preparing',?6,{NOW},{NOW},?7)"), params![id, book.id, input.audio_asset_id, input.subtitle_asset_id, provider_id, serde_json::to_string(&plan).map_err(|e| e.to_string())?,input.chapter_id]).map_err(|e| e.to_string())?;
            let job = get(&tx, &id)?;
            if let Some(binding) = binding { super::automation::bind(&tx,binding,&input.project_id,&id)?; }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(job)
        })
    }

    pub fn claim_video_job(
        &self,
        id: &str,
        work: VideoWork,
        provider_id: Option<&str>,
    ) -> Result<VideoJob, String> {
        self.claim_bound_video_job(id, work, provider_id, None)
    }

    pub(crate) fn claim_bound_video_job(
        &self,
        id: &str,
        work: VideoWork,
        provider_id: Option<&str>,
        automation: Option<&super::automation::AutomationRun>,
    ) -> Result<VideoJob, String> {
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|error| error.to_string())?;
            let mut recovery = None;
            if let Some(run) = automation {
                if !tx.query_row("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE id=?1 AND video_job_id=?2 AND status='running' AND run_id=?3)",params![run.id,id,run.run_id],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string())? { return Err("自动流程已暂停或结束，未启动视频。".into()); }
            } else if let Some(run) = super::automation::video_run(&tx, id)? {
                if !matches!(run.status.as_str(), "paused" | "waiting_user") {
                    return Err("自动流程仍在运行或等待发布，请先暂停当前阶段再单独处理视频。".into());
                }
                if !matches!((run.stage.as_str(), work), ("transcript", VideoWork::Transcript) | ("storyboard", VideoWork::Prepare)) {
                    return Err("只能单独继续自动流程当前的字幕或分镜准备阶段，请在全局任务中查看当前步骤。".into());
                }
                recovery = Some(run);
            }
            let job = get(&tx, id)?;
            if matches!(job.status.as_str(), "running" | "succeeded") { return Err("该视频已完成或正在执行。".into()); }
            work.window(&job.plan)?;
            if let Some(id) = provider_id {
                if !matches!(work, VideoWork::Prepare | VideoWork::Transcript | VideoWork::Proofread) { return Err("仅准备字幕与分镜时可更换文本模型。".into()); }
                let provider = super::ai::provider(&tx, id)?;
                if provider.input.model_kind != "text" || !provider.input.is_enabled { return Err("请选择已启用的文本模型生成分镜。".into()); }
                if let Some(run) = &mut recovery {
                    run.input.selection.text_provider_id = id.to_owned();
                    run.input.text_provider = provider.input;
                }
            }
            tx.execute(&format!("UPDATE video_jobs SET status='running',stage=?1,provider_id=COALESCE(?2,provider_id),run_id=run_id+1,error='',editor_draft_json=NULL,updated_at={NOW} WHERE id=?3"), params![work.stage(), provider_id, id]).map_err(|_| "已有视频任务正在执行，请等待或停止后重试。")?;
            if let Some(mut run) = recovery {
                run.input.model_retry = super::automation::ModelRetry { enabled: true, ..Default::default() };
                tx.execute(&format!("UPDATE automation_runs SET status='paused',run_id=run_id+1,input_json=?1,error='已在视频页单独处理当前阶段，完成后可继续自动流程。已有成果保留。',updated_at={NOW} WHERE id=?2"), params![serde_json::to_string(&run.input).map_err(|error| error.to_string())?, run.id]).map_err(|error| error.to_string())?;
            }
            let job = get(&tx, id)?;
            tx.commit().map_err(|error| error.to_string())?;
            Ok(job)
        })
    }

    pub fn save_video_progress(
        &self,
        id: &str,
        run_id: i64,
        plan: &VideoPlan,
        stage: &str,
    ) -> Result<(), String> {
        self.with_connection(|c| {
            let count = c.execute(&format!("UPDATE video_jobs SET plan_json=?1,stage=?2,updated_at={NOW} WHERE id=?3 AND run_id=?4 AND status='running'"), params![serde_json::to_string(plan).map_err(|e| e.to_string())?, stage, id, run_id]).map_err(|e| e.to_string())?;
            if count != 1 { return Err("视频任务已停止或过期。".into()); }
            Ok(())
        })
    }

    pub(crate) fn finish_video_transcript(&self, id: &str, run_id: i64) -> Result<(), String> {
        self.with_connection(|c| {
            let job = get(c,id)?;
            validate_cues(&job.plan.cues,job.plan.duration)?;
            if job.status != "running" || job.run_id != run_id || job.subtitle_asset_id.is_none()
                || job.plan.subtitle_review.as_ref().is_none_or(|review|review.completed != job.plan.cues.len()) {
                return Err("字幕校对尚未完成或任务已停止。".into());
            }
            c.execute(&format!("UPDATE video_jobs SET status='draft',stage='transcript_ready',error='',updated_at={NOW} WHERE id=?1"),[id]).map_err(|e|e.to_string())?;
            Ok(())
        })
    }

    pub fn end_video_job(
        &self,
        id: &str,
        run_id: i64,
        status: &str,
        error: &str,
    ) -> Result<(), String> {
        if !matches!(status, "failed" | "cancelled" | "awaiting_confirmation") {
            return Err("无效的视频状态。".into());
        }
        self.with_connection(|c| {
            let changed = c.execute(&format!("UPDATE video_jobs SET status=?1,error=?2,updated_at={NOW} WHERE id=?3 AND run_id=?4 AND status='running'"), params![status, error, id, run_id]).map_err(|e| e.to_string())?;
            if changed != 1 { return Err("视频任务已停止或运行代次已变化。".into()); }
            Ok(())
        })
    }

    #[cfg(test)]
    pub fn edit_video_plan(
        &self,
        id: &str,
        cues: Vec<Cue>,
        scenes: Vec<Scene>,
    ) -> Result<(), String> {
        self.edit_video_plan_with_settings(id, cues, scenes, None, None)
    }

    pub fn edit_video_plan_with_settings(
        &self,
        id: &str,
        cues: Vec<Cue>,
        mut scenes: Vec<Scene>,
        static_config: Option<crate::video::StaticVideoConfig>,
        background_music: Option<Option<crate::video::BackgroundMusic>>,
    ) -> Result<(), String> {
        self.with_connection(|c| {
            let mut job = get(c, id)?;
            if matches!(job.status.as_str(), "running" | "succeeded") { return Err("执行中或已完成的视频不能改写。".into()); }
            validate_cues(&cues, job.plan.duration)?;
            if let Some(music) = background_music {
                job.plan.background_music = music;
            }
            if let Some(music) = &mut job.plan.background_music {
                freeze_background_music(c, &job.project_id, job.chapter_id.as_deref(), music)?;
            }
            if let Some(config) = static_config {
                if !job.plan.is_static() { return Err("动画任务不能保存静态图文设置。".into()); }
                job.plan.static_config = Some(config);
            }
            if job.plan.is_static() {
                if !scenes.is_empty() { return Err("静态图文不使用分镜。".into()); }
                let config = job.plan.static_config.as_mut().ok_or("静态图文设置缺失。")?;
                freeze_static_background(c, &job.project_id, job.chapter_id.as_deref(), config)?;
            }
            job.plan.validate_mode()?;
            if job.plan.image_provider_id.is_some() && cues != job.plan.cues {
                scenes.clear();
            }
            if !scenes.is_empty() { validate_scenes(&scenes, 0, cues.len())?; }
            crate::video::scene_kits::validate(&job.plan.theme, &scenes)?;
            if job.plan.image_provider_id.is_some() && scenes.iter().any(|scene|scene.painting.is_none()) { return Err("水墨视频的每一镜都须保留画面描述。".into()); }
            for scene in &mut scenes {
                if let Some(painting) = &mut scene.painting {
                    let original = job.plan.scenes.iter().find(|old|old.first == scene.first && old.last == scene.last);
                    if original.and_then(|s|s.painting.as_ref()).map(|p|p.description.as_str()) != Some(painting.description.as_str()) {
                        painting.task_id = None;
                        scene.image = None;
                    } else if scene.image.is_none() {
                        painting.task_id = original.filter(|old|old.image.is_none()).and_then(|old|old.painting.as_ref()).and_then(|p|p.task_id.clone());
                    } else {
                        painting.task_id = original.and_then(|s|s.painting.as_ref()).and_then(|p|p.task_id.clone());
                    }
                }
            }
            let mut snapshots = BTreeMap::new();
            for image in scenes.iter_mut().filter_map(|s| s.image.as_mut()) {
                super::chapters::asset_scope(c, &job.project_id, &image.asset_id, job.chapter_id.as_deref(), true)?;
                if !snapshots.contains_key(&image.asset_id) {
                    snapshots.insert(image.asset_id.clone(), read_image(c, &job.project_id, &image.asset_id)?);
                }
                image.sha256.clone_from(&snapshots[&image.asset_id].sha256);
            }
            if cues != job.plan.cues || (!job.plan.is_static() && scenes.is_empty()) { job.plan.subtitle_review = None; }
            job.plan.cues = cues; job.plan.scenes = scenes;
            let stage = if job.plan.is_static() { "layout_ready" } else { "storyboard" };
            c.execute(&format!("UPDATE video_jobs SET plan_json=?1,editor_draft_json=NULL,status='awaiting_confirmation',stage=?3,updated_at={NOW} WHERE id=?2"), params![serde_json::to_string(&job.plan).map_err(|e| e.to_string())?, id, stage]).map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn register_video_subtitle(
        &self,
        id: &str,
        run_id: i64,
        path: &Path,
    ) -> Result<String, String> {
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            let job = get(&tx, id)?;
            if job.run_id != run_id || job.status != "running" {
                return Err("视频任务已过期。".into());
            }
            let asset = assets::register_existing(
                &tx,
                &job.project_id,
                path,
                Some("subtitle"),
                None,
                job.chapter_id.as_deref(),
            )?;
            let stage = if crate::video::subtitles::pending(&job.plan) {
                "proofreading"
            } else {
                "storyboard"
            };
            tx.execute(
                "UPDATE video_jobs SET subtitle_asset_id=?1,stage=?2 WHERE id=?3",
                params![asset, stage, id],
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(asset)
        })
    }

    pub fn finish_video_job(
        &self,
        id: &str,
        run_id: i64,
        video: &Path,
        subtitle: &Path,
    ) -> Result<VideoJob, String> {
        let metadata = crate::media::inspect(video)?;
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            let job = get(&tx, id)?;
            if job.status == "succeeded" { return Ok(job); }
            if job.status != "running" || job.run_id != run_id { return Err("视频任务已停止或过期。".into()); }
            if job.stage != "validating" { return Err("只有完整成片校验阶段可以登记视频，试片不能用于发布。".into()); }
            if !metadata.has_audio || metadata.width != 1920 || metadata.height != 1080 || (metadata.duration_seconds - job.plan.duration).abs() > 0.2 { return Err("成片画面、音轨或时长未通过校验。".into()); }
            let video_id = assets::register_existing(&tx, &job.project_id, video, Some("video"), None, job.chapter_id.as_deref())?;
            let subtitle_id = assets::register_existing(&tx, &job.project_id, subtitle, Some("subtitle"), None, job.chapter_id.as_deref())?;
            tx.execute(&format!("UPDATE video_jobs SET status='succeeded',stage='complete',video_asset_id=?1,subtitle_asset_id=?2,error='',updated_at={NOW} WHERE id=?3"), params![video_id, subtitle_id, id]).map_err(|e| e.to_string())?;
            let result = get(&tx, id)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(result)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn background_music_is_frozen_restored_protected_and_can_be_disabled() {
        let (dir, db, mut input) = fixture();
        let chapter = db
            .save_chapter(
                &input.project_id,
                None,
                super::super::chapters::ChapterInput {
                    title: "第一章".into(),
                    content: "章节正文".into(),
                },
            )
            .unwrap();
        let path = dir.path().join("国风.wav");
        std::fs::write(&path, b"music fixture").unwrap();
        let id = db
            .link_asset(
                &input.project_id,
                path.to_str().unwrap(),
                None,
                Some(&chapter.id),
            )
            .unwrap();
        input.background_music = Some(crate::video::BackgroundMusic {
            asset_id: id.clone(),
            sha256: String::new(),
            volume: 0.12,
        });
        let job = db.create_video_job(input).unwrap();
        assert_eq!(job.plan.background_music.as_ref().unwrap().sha256.len(), 64);
        assert_eq!(
            db.video_background_music(&job).unwrap(),
            Some(std::fs::canonicalize(&path).unwrap())
        );
        assert!(db.unlink_asset(&id).is_err());
        let reopened = Database::open(dir.path().join("data.sqlite3"));
        assert_eq!(
            reopened.video_job(&job.id).unwrap().plan.background_music,
            job.plan.background_music
        );
        std::fs::write(&path, b"changed music").unwrap();
        assert!(db
            .video_background_music(&job)
            .unwrap_err()
            .contains("背景音乐文件已变化"));
        // Explicitly turning music off is allowed even when the linked file changed.
        db.with_connection(|c| {
            c.execute(
                "UPDATE video_jobs SET plan_json=json_set(plan_json,'$.duration',2) WHERE id=?1",
                [&job.id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        let cues = vec![Cue {
            start: 0.0,
            end: 2.0,
            text: "原声".into(),
        }];
        db.edit_video_plan_with_settings(&job.id, cues, vec![], None, Some(None))
            .unwrap();
        assert!(db
            .video_job(&job.id)
            .unwrap()
            .plan
            .background_music
            .is_none());
        db.unlink_asset(&id).unwrap();
    }

    #[test]
    fn background_music_rejects_invalid_volume_and_foreign_assets() {
        let (_dir, db, mut input) = fixture();
        input.background_music = Some(crate::video::BackgroundMusic {
            asset_id: input.audio_asset_id.clone(),
            sha256: String::new(),
            volume: 0.51,
        });
        assert!(db.create_video_job(input).unwrap_err().contains("音量"));
        let (_other_dir, other_db, other) = fixture();
        let mut other = other;
        other.background_music = Some(crate::video::BackgroundMusic {
            asset_id: "foreign".into(),
            sha256: String::new(),
            volume: 0.12,
        });
        assert!(other_db.create_video_job(other).is_err());
    }
    pub(crate) fn fixture() -> (tempfile::TempDir, Database, StartVideoInput) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("data.sqlite3"));
        let book = db.save_project(None, serde_json::from_value(serde_json::json!({"title":"视频测试书", "author":"", "publisher":"", "isbn":"", "description":"", "sourceNotes":"", "theme":"", "targetAudience":"", "contentStyle":"", "targetDurationSeconds":600,"status":"draft"})).unwrap()).unwrap();
        let path = dir.path().join("audio.m4a");
        std::fs::write(&path, b"source").unwrap();
        let audio = db
            .link_asset(&book.id, path.to_str().unwrap(), None, None)
            .unwrap();
        db.with_connection(|c| {
            c.execute("INSERT INTO model_providers(id,name,provider_type,base_url,model_name,is_default,is_enabled,model_kind,created_at,updated_at) VALUES('model','test','openai-compatible','http://localhost:1234/v1','test',1,1,'text','now','now')", []).unwrap();
            Ok(())
        }).unwrap();
        (
            dir,
            db,
            StartVideoInput {
                mode: crate::video::animation_mode(),
                static_config: None,
                background_music: None,
                chapter_id: None,

                project_id: book.id,
                audio_asset_id: audio,
                subtitle_asset_id: None,
                provider_id: "model".into(),
                theme: Some("classic".into()),
                image_provider_id: None,
            },
        )
    }

    #[test]
    fn reimported_cover_skips_video_text_through_a_directory_alias() {
        use crate::database::m4_tests;
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join(".").join("books");
        std::fs::create_dir(&data).unwrap();
        let db = Database::open(data.join("data.sqlite3"));
        let project = m4_tests::project(&db);
        m4_tests::scoped_cover(&db, &project.id, 1920, 1080, None);
        let cover = db.list_cover_versions(&project.id, None).unwrap().remove(0);
        let asset = db
            .import_video_image(&project.id, &cover.exported_path.unwrap(), None)
            .unwrap();
        assert!(db
            .video_cover_text(&project.id, &asset, None)
            .unwrap()
            .is_none());
    }

    #[test]
    fn static_jobs_need_no_model_preserve_settings_and_protect_background() {
        let (dir, db, mut input) = fixture();
        let image = dir.path().join("background.png");
        std::fs::write(&image, crate::ai::images::test_png()).unwrap();
        let asset = db
            .import_video_image(&input.project_id, image.to_str().unwrap(), None)
            .unwrap();
        input.mode = "static".into();
        input.provider_id.clear();
        let text = db
            .video_cover_text(&input.project_id, &asset, None)
            .unwrap()
            .unwrap();
        assert_eq!(text.title, "视频测试书");
        assert!(text.book_label.is_none());
        assert!(text.footer.is_none());
        input.static_config = Some(serde_json::from_value(serde_json::json!({"background":{"assetId":asset,"fit":"cover"},"subtitle":{"fontSize":120,"position":"center"}})).unwrap());
        input.static_config.as_mut().unwrap().cover_text = Some(text);
        let job = db.create_video_job(input).unwrap();
        assert!(job.provider_id.is_none());
        assert!(job.plan.scenes.is_empty());
        assert_eq!(
            job.plan
                .static_config
                .as_ref()
                .unwrap()
                .background
                .sha256
                .len(),
            64
        );
        assert!(db.unlink_asset(&asset).is_err());
        assert_eq!(
            db.static_video_background(&job).unwrap().unwrap().bytes,
            crate::ai::images::test_png()
        );
        let mut active = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        active.plan.duration = 90.0;
        active.plan.cues = vec![Cue {
            start: 5.0,
            end: 9.0,
            text: "静态字幕".into(),
        }];
        db.save_video_progress(&job.id, active.run_id, &active.plan, "layout_ready")
            .unwrap();
        db.end_video_job(&job.id, active.run_id, "awaiting_confirmation", "")
            .unwrap();
        let mut config = job.plan.static_config.clone().unwrap();
        config.subtitle.font_size = 100;
        config.subtitle.text_color = "#ffd166".into();
        config.subtitle.effect_color = "#123456".into();
        config.subtitle.style = "box".into();
        config.subtitle.bold = true;
        db.edit_video_plan_with_settings(
            &job.id,
            active.plan.cues.clone(),
            vec![],
            Some(config.clone()),
            None,
        )
        .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        assert_eq!(saved.plan.static_config.as_ref(), Some(&config));
        assert_eq!(saved.stage, "layout_ready");
        assert_eq!(
            saved
                .plan
                .static_config
                .as_ref()
                .unwrap()
                .subtitle
                .font_size,
            100
        );
        assert!(VideoWork::Render.window(&saved.plan).is_ok());
        let backup = db
            .create_full_backup(dir.path().to_str().unwrap(), false)
            .unwrap();
        db.restore_full_backup(&backup.manifest_path, dir.path().to_str().unwrap())
            .unwrap();
        std::fs::rename(&image, image.with_extension("original.png")).unwrap();
        let recovered = db.video_job(&job.id).unwrap();
        assert_eq!(
            serde_json::to_value(&recovered.plan).unwrap(),
            serde_json::to_value(&saved.plan).unwrap()
        );
        assert!(db.static_video_background(&recovered).unwrap().is_some());
        let current = db
            .video_asset_path(&job.project_id, &asset, "image")
            .unwrap();
        std::fs::write(current, crate::ai::images::test_jpeg()).unwrap();
        assert!(db.static_video_background(&recovered).is_err());
        assert!(db
            .edit_video_plan_with_settings(
                &job.id,
                recovered.plan.cues.clone(),
                vec![],
                recovered.plan.static_config.clone(),
                None,
            )
            .unwrap_err()
            .contains("背景图内容已变化"));
        assert_eq!(
            db.video_job(&job.id).unwrap().plan.static_config,
            recovered.plan.static_config,
            "Saving subtitle settings must not silently adopt a changed image."
        );
    }

    #[test]
    fn static_config_rejects_bad_size_and_missing_assets() {
        let (_dir, db, mut input) = fixture();
        let mut config: crate::video::StaticVideoConfig = serde_json::from_value(serde_json::json!({"background":{"assetId":"missing","fit":"cover"},"subtitle":{"fontSize":121,"position":"bottom"}})).unwrap();
        assert!(config.validate().is_err());
        config.subtitle.font_size = 72;
        config.validate().unwrap();
        input.mode = "static".into();
        input.provider_id.clear();
        input.static_config = Some(config);
        assert!(db.create_video_job(input).is_err());
    }

    fn alternative_models(db: &Database) {
        db.with_connection(|c| {
            c.execute("INSERT INTO model_providers(id,name,provider_type,base_url,model_name,is_default,is_enabled,model_kind,created_at,updated_at) VALUES('replacement','new','openai-compatible','http://127.0.0.1:4321/v1','replacement-model',0,1,'text','now','now'),('disabled','disabled','openai-compatible','http://localhost/v1','disabled-model',0,0,'text','now','now'),('image','image','openai-compatible','http://localhost/v1','image-model',0,1,'image','now','now')", []).unwrap();
            Ok(())
        }).unwrap();
    }

    #[test]
    fn new_jobs_default_to_classic_and_reject_retired_themes() {
        let (_dir, db, mut input) = fixture();
        input.theme = None;
        let classic = db.create_video_job(input).unwrap();
        assert_eq!(classic.plan.theme, "classic");
        assert!(classic.plan.image_provider_id.is_none());
        for theme in crate::video::video_themes()
            .keys()
            .map(String::as_str)
            .chain(["ink", "../study", "unknown"])
        {
            let (_dir, db, mut input) = fixture();
            input.theme = Some(theme.into());
            let result = db.create_video_job(input);
            if theme == "ink" || theme == "../study" || theme == "unknown" {
                assert!(result.is_err());
            } else {
                assert_eq!(result.unwrap().plan.theme, theme);
            }
        }
    }

    #[test]
    fn native_subject_edits_round_trip_and_reject_foreign_themes_without_changing_the_plan() {
        let (_dir, db, mut input) = fixture();
        input.theme = Some("cosmos".into());
        let job = db.create_video_job(input).unwrap();
        let mut active = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        active.plan.duration = 6.0;
        active.plan.cues = vec![Cue {
            start: 0.0,
            end: 6.0,
            text: "讲述地球".into(),
        }];
        active.plan.scenes = serde_json::from_value(serde_json::json!([{"first":0,"last":0,"kind":"focus","title":"地球示意","beats":[{"cue":0,"object":"space_earth","action":"draw","label":"地球"}]}])).unwrap();
        db.save_video_progress(&job.id, active.run_id, &active.plan, "storyboard")
            .unwrap();
        db.end_video_job(&job.id, active.run_id, "awaiting_confirmation", "")
            .unwrap();
        db.edit_video_plan(
            &job.id,
            active.plan.cues.clone(),
            active.plan.scenes.clone(),
        )
        .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        assert_eq!(saved.plan.theme, "cosmos");
        assert_eq!(saved.plan.scenes[0].beats[0].object, "space_earth");
        let mut foreign = saved.plan.scenes.clone();
        foreign[0].beats[0].object = "micro_water".into();
        assert!(db
            .edit_video_plan(&job.id, saved.plan.cues.clone(), foreign)
            .is_err());
        assert_eq!(
            db.video_job(&job.id).unwrap().plan.scenes[0].beats[0].object,
            "space_earth"
        );
    }

    #[test]
    fn subtitle_reference_prefers_the_audio_snapshot_and_stays_with_its_book() {
        let (_dir, db, input) = fixture();
        let project = input.project_id.clone();
        let audio = input.audio_asset_id.clone();
        let job = db.create_video_job(input).unwrap();
        assert!(db
            .video_subtitle_reference(&job.id)
            .unwrap()
            .opening
            .is_empty());
        let prompt = "## 固定开场（逐字朗读）\n最新提示词的开场\n## 固定结尾（逐字朗读）\n最新结尾";
        db.save_writing(serde_json::from_value(serde_json::json!({"projectId":project,"kind":"publishing","content":{"format":"publishing","title":"标题","description":"描述","audioPrompt":prompt},"basedOn":null,"isConfirmed":false})).unwrap()).unwrap();
        assert_eq!(
            db.video_subtitle_reference(&job.id).unwrap().opening,
            "最新提示词的开场"
        );
        let frozen = serde_json::json!({"promptVersion":"audio-template-v3","prompt":"## 固定开场（逐字朗读）\n生成这份音频时的开场\n## 固定结尾（逐字朗读）\n原始结尾","targetDurationSeconds":600,"format":"deep_dive","source":{"kind":"text","text":"书籍来源"}}).to_string();
        db.with_connection(|c| {
            c.execute("INSERT INTO audio_jobs(id,project_id,input_json,status,stage,run_id,asset_id,created_at,updated_at) VALUES('frozen',?1,?2,'succeeded','completed',1,?3,'now','now')", params![project,frozen,audio]).map_err(|e|e.to_string())?;
            Ok(())
        }).unwrap();
        let reference = db.video_subtitle_reference(&job.id).unwrap();
        assert_eq!(reference.opening, "生成这份音频时的开场");
        assert_eq!(reference.ending, "原始结尾");
        assert_eq!(reference.book, "视频测试书");
        assert!(reference.author.is_empty());
        db.with_connection(|c| {
            assert!(super::super::audio::prompt_for_asset(c, "other-book", &audio)?.is_none());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn resuming_a_storyboard_uses_the_selected_model_and_preserves_saved_work() {
        let (_dir, db, input) = fixture();
        alternative_models(&db);
        let job = db.create_video_job(input).unwrap();
        let running = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let plan: VideoPlan = serde_json::from_value(serde_json::json!({
            "title":"原书", "audioSha256":"keep-source-audio", "duration":8,
            "cues":[{"start":0,"end":3,"text":"已经完成的原声字幕"},{"start":4,"end":7,"text":"还未生成分镜的字幕"}],
            "scenes":[{"first":0,"last":0,"kind":"focus","title":"已保存的分镜","beats":[{"cue":0,"object":"book","action":"draw","label":"原书"}]}]
        })).unwrap();
        db.save_video_progress(&job.id, running.run_id, &plan, "storyboard")
            .unwrap();
        db.end_video_job(&job.id, running.run_id, "failed", "HTTP 524")
            .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        let before = serde_json::to_string(&saved).unwrap();
        for invalid in ["missing", "disabled", "image"] {
            assert!(db
                .claim_video_job(&job.id, VideoWork::Prepare, Some(invalid))
                .is_err());
            assert_eq!(
                serde_json::to_string(&db.video_job(&job.id).unwrap()).unwrap(),
                before
            );
        }
        let resumed = db
            .claim_video_job(&job.id, VideoWork::Prepare, Some("replacement"))
            .unwrap();
        assert_eq!(resumed.provider_id.as_deref(), Some("replacement"));
        assert_eq!(resumed.run_id, running.run_id + 1);
        assert_eq!(resumed.status, "running");
        assert!(resumed.error.is_empty());
        assert_eq!(
            serde_json::to_string(&resumed.plan).unwrap(),
            serde_json::to_string(&plan).unwrap()
        );
        assert_eq!(resumed.audio_asset_id, saved.audio_asset_id);
        assert_eq!(resumed.subtitle_asset_id, saved.subtitle_asset_id);
        assert_eq!(resumed.plan.scenes.last().unwrap().last + 1, 1);
        let config = db
            .get_provider(resumed.provider_id.as_deref().unwrap())
            .unwrap();
        assert_eq!(config.input.base_url, "http://127.0.0.1:4321/v1");
        assert_eq!(config.input.model_name, "replacement-model");
        assert!(db
            .claim_video_job(&job.id, VideoWork::Prepare, Some("model"))
            .is_err());
        assert_eq!(
            db.video_job(&job.id).unwrap().provider_id,
            resumed.provider_id
        );
    }

    #[test]
    fn a_running_video_prevents_rebinding_another_job() {
        let (_dir, db, input) = fixture();
        alternative_models(&db);
        let second = StartVideoInput {
            mode: crate::video::animation_mode(),
            static_config: None,
            background_music: None,
            chapter_id: None,

            project_id: input.project_id.clone(),
            audio_asset_id: input.audio_asset_id.clone(),
            subtitle_asset_id: None,
            provider_id: input.provider_id.clone(),
            theme: Some("classic".into()),
            image_provider_id: None,
        };
        let running = db.create_video_job(input).unwrap();
        let waiting = db.create_video_job(second).unwrap();
        db.claim_video_job(&running.id, VideoWork::Prepare, None)
            .unwrap();
        let before = serde_json::to_string(&waiting).unwrap();
        assert!(db
            .claim_video_job(&waiting.id, VideoWork::Prepare, Some("replacement"))
            .is_err());
        assert_eq!(
            serde_json::to_string(&db.video_job(&waiting.id).unwrap()).unwrap(),
            before
        );
    }

    fn image_job(
        dir: &tempfile::TempDir,
        db: &Database,
        input: StartVideoInput,
    ) -> (VideoJob, String, PathBuf) {
        let path = dir.path().join("中文 原图.png");
        std::fs::write(&path, crate::ai::images::test_png()).unwrap();
        let asset = db
            .import_video_image(&input.project_id, path.to_str().unwrap(), None)
            .unwrap();
        let job = db.create_video_job(input).unwrap();
        let raw = serde_json::json!({"title":"原声", "audioSha256":"keep-audio", "duration":5, "cues":[{"start":0.5,"end":4,"text":"原声不变"}], "scenes":[]});
        db.with_connection(|c| {
            c.execute(
                "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
                params![raw.to_string(), job.id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        (db.video_job(&job.id).unwrap(), asset, path)
    }
    fn image_scene(asset: &str) -> Scene {
        serde_json::from_value(serde_json::json!({"first":0,"last":0,"kind":"focus","title":"关键图片","beats":[],"image":{"assetId":asset,"source":"本人创作","rights":"自有图片，允许本次视频使用","fit":"cover","x":0.2,"y":0.7}})).unwrap()
    }
    #[test]
    fn video_images_freeze_content_and_reject_invalid_inputs_without_losing_the_plan() {
        let (dir, db, input) = fixture();
        let (job, asset, path) = image_job(&dir, &db, input);
        db.edit_video_plan(&job.id, job.plan.cues.clone(), vec![image_scene(&asset)])
            .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        let image = saved.plan.scenes[0].image.as_ref().unwrap();
        assert_eq!(image.sha256.len(), 64);
        assert!(image.creator.is_empty());
        assert_eq!(
            db.video_image_snapshots(
                &saved.project_id,
                &saved.plan.scenes,
                saved.chapter_id.as_deref()
            )
            .unwrap()[&asset]
                .bytes,
            crate::ai::images::test_png()
        );
        let before = serde_json::to_string(&saved.plan).unwrap();
        for invalid in [
            "foreign",
            "https://example.com/image.png",
            path.to_str().unwrap(),
        ] {
            assert!(db
                .edit_video_plan(&job.id, job.plan.cues.clone(), vec![image_scene(invalid)])
                .is_err());
        }
        let mut missing_rights = image_scene(&asset);
        missing_rights.image.as_mut().unwrap().rights.clear();
        assert!(db
            .edit_video_plan(&job.id, job.plan.cues.clone(), vec![missing_rights])
            .is_err());
        assert_eq!(
            serde_json::to_string(&db.video_job(&job.id).unwrap().plan).unwrap(),
            before
        );
        let claimed = db
            .claim_video_job(&job.id, VideoWork::Render, None)
            .unwrap();
        assert!(db.unlink_asset(&asset).is_err());
        assert!(db
            .link_asset(&job.project_id, path.to_str().unwrap(), Some(&asset), None)
            .is_err());
        db.end_video_job(&job.id, claimed.run_id, "cancelled", "stop")
            .unwrap();
        std::fs::write(&path, crate::ai::images::test_jpeg()).unwrap();
        assert!(db
            .video_image_snapshots(
                &saved.project_id,
                &saved.plan.scenes,
                saved.chapter_id.as_deref()
            )
            .unwrap_err()
            .contains("变化"));
        std::fs::rename(&path, path.with_extension("moved.png")).unwrap();
        assert!(db
            .video_image_snapshots(
                &saved.project_id,
                &saved.plan.scenes,
                saved.chapter_id.as_deref()
            )
            .is_err());
        assert_eq!(
            serde_json::to_string(&db.video_job(&job.id).unwrap().plan).unwrap(),
            before
        );
    }
    #[test]
    fn video_image_references_survive_restart_and_full_backup_with_remapped_files() {
        let (dir, db, input) = fixture();
        let (job, asset, source) = image_job(&dir, &db, input);
        db.edit_video_plan(&job.id, job.plan.cues.clone(), vec![image_scene(&asset)])
            .unwrap();
        let expected = serde_json::to_string(&db.video_job(&job.id).unwrap().plan).unwrap();
        let backup = db
            .create_full_backup(dir.path().to_str().unwrap(), false)
            .unwrap();
        drop(db);
        let db = Database::open(dir.path().join("data.sqlite3"));
        assert_eq!(
            serde_json::to_string(&db.video_job(&job.id).unwrap().plan).unwrap(),
            expected
        );
        let restore = db
            .restore_full_backup(&backup.manifest_path, dir.path().to_str().unwrap())
            .unwrap();
        assert!(Path::new(&restore.workspace_path).exists());
        std::fs::rename(&source, source.with_extension("original.png")).unwrap();
        let recovered = db.video_job(&job.id).unwrap();
        assert_eq!(serde_json::to_string(&recovered.plan).unwrap(), expected);
        assert_eq!(
            db.video_image_snapshots(
                &job.project_id,
                &recovered.plan.scenes,
                job.chapter_id.as_deref()
            )
            .unwrap()[&asset]
                .bytes,
            crate::ai::images::test_png()
        );
    }
    #[test]
    fn imported_video_images_are_fully_decoded_before_registration() {
        let (dir, db, input) = fixture();
        let path = dir.path().join("bad.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\ntruncated").unwrap();
        let before = db.list_assets(&input.project_id, None).unwrap().len();
        assert!(db
            .import_video_image(&input.project_id, path.to_str().unwrap(), None)
            .is_err());
        assert_eq!(
            db.list_assets(&input.project_id, None).unwrap().len(),
            before
        );
    }

    #[test]
    fn video_job_rejects_foreign_assets_and_runs_only_once() {
        let (_dir, db, input) = fixture();
        let mut bad = StartVideoInput {
            mode: crate::video::animation_mode(),
            static_config: None,
            background_music: None,
            chapter_id: None,

            project_id: input.project_id.clone(),
            audio_asset_id: "foreign".into(),
            subtitle_asset_id: None,
            provider_id: "model".into(),
            theme: Some("classic".into()),
            image_provider_id: None,
        };
        assert!(db.create_video_job(bad).is_err());
        bad = StartVideoInput {
            mode: crate::video::animation_mode(),
            static_config: None,
            background_music: None,
            chapter_id: None,

            project_id: input.project_id.clone(),
            audio_asset_id: input.audio_asset_id.clone(),
            subtitle_asset_id: None,
            provider_id: "model".into(),
            theme: Some("classic".into()),
            image_provider_id: None,
        };
        let a = db.create_video_job(input).unwrap();
        let b = db.create_video_job(bad).unwrap();
        let running = db.claim_video_job(&a.id, VideoWork::Prepare, None).unwrap();
        assert!(db.claim_video_job(&a.id, VideoWork::Prepare, None).is_err());
        assert!(db.claim_video_job(&b.id, VideoWork::Prepare, None).is_err());
        assert!(db.delete_project(&a.project_id).is_err());
        assert!(db
            .unlink_asset(a.audio_asset_id.as_deref().unwrap())
            .is_err());
        db.end_video_job(&a.id, running.run_id, "cancelled", "stop")
            .unwrap();
        assert!(db
            .save_video_progress(&a.id, running.run_id, &a.plan, "storyboard")
            .is_err());
        assert!(db.claim_video_job(&b.id, VideoWork::Prepare, None).is_ok());
    }

    #[test]
    fn resumed_subtitles_enter_storyboard_before_a_model_failure() {
        let (dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let job = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let mut plan = job.plan.clone();
        plan.duration = 5.0;
        plan.cues = vec![Cue {
            start: 0.5,
            end: 2.0,
            text: "已保存字幕".into(),
        }];
        db.save_video_progress(&job.id, job.run_id, &plan, "storyboard")
            .unwrap();
        db.end_video_job(&job.id, job.run_id, "failed", "HTTP 524")
            .unwrap();
        let resumed = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        assert_eq!(resumed.stage, "preparing");
        let subtitle = dir.path().join("resumed.srt");
        std::fs::write(&subtitle, crate::video::to_srt(&resumed.plan.cues)).unwrap();
        // Both fresh transcription and resume use this boundary before the first model call.
        db.register_video_subtitle(&resumed.id, resumed.run_id, &subtitle)
            .unwrap();
        db.end_video_job(&resumed.id, resumed.run_id, "failed", "HTTP 524")
            .unwrap();
        let failed = db.video_job(&resumed.id).unwrap();
        assert_eq!(failed.stage, "storyboard");
        assert_eq!(
            serde_json::to_string(&failed.plan).unwrap(),
            serde_json::to_string(&plan).unwrap()
        );
        assert!(failed.subtitle_asset_id.is_some());
    }

    #[test]
    fn video_recovery_keeps_subtitles_but_invalidates_old_workers() {
        let (dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let job = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let mut plan = job.plan.clone();
        plan.duration = 5.0;
        plan.cues = vec![Cue {
            start: 0.5,
            end: 2.0,
            text: "保存的原声".into(),
        }];
        db.save_video_progress(&job.id, job.run_id, &plan, "storyboard")
            .unwrap();
        let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
        assert!(db.restore_backup(&backup).is_err());
        drop(db);
        let db = Database::open(dir.path().join("data.sqlite3"));
        db.recover_video_jobs().unwrap();
        let recovered = db.video_job(&job.id).unwrap();
        assert_eq!(recovered.status, "failed");
        assert_eq!(recovered.plan.cues[0].text, "保存的原声");
        assert!(db
            .save_video_progress(&job.id, job.run_id, &plan, "storyboard")
            .is_err());
        db.restore_backup(&backup).unwrap();
        assert_eq!(db.video_job(&job.id).unwrap().status, "failed");
    }

    #[test]
    fn legacy_storyboards_remain_readable_and_only_explicitly_upgrade_the_scenes() {
        let (_dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let old = serde_json::json!({"title":"旧视频", "audioSha256":"preserved", "duration":5.0, "cues":[{"start":0.5,"end":4.0,"text":"保留的字幕"}], "scenes":[{"first":0,"last":0,"kind":"book","title":"旧图解","labels":["书籍"]}]});
        db.with_connection(|c| {
            c.execute(
                "UPDATE video_jobs SET plan_json=?1,status='awaiting_confirmation' WHERE id=?2",
                params![old.to_string(), job.id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        assert_eq!(saved.plan.scenes[0].labels[0], "书籍");
        assert!(db
            .claim_video_job(&job.id, VideoWork::Render, None)
            .unwrap_err()
            .contains("重新生成分镜"));
        assert_eq!(
            db.video_job(&job.id).unwrap().status,
            "awaiting_confirmation"
        );
        db.edit_video_plan(&job.id, saved.plan.cues, vec![])
            .unwrap();
        let upgraded = db.video_job(&job.id).unwrap();
        assert_eq!(upgraded.plan.cues[0].text, "保留的字幕");
        assert_eq!(upgraded.plan.audio_sha256, "preserved");
        assert!(upgraded.plan.scenes.is_empty());
        assert!(db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .is_ok());
    }

    #[test]
    fn scene_layers_round_trip_and_backup_without_rewriting_old_plan_json() {
        let (dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let old = serde_json::json!({"title":"原书", "audioSha256":"source", "duration":5.0, "cues":[{"start":0.5,"end":4.0,"text":"寻找方向"}], "scenes":[{"first":0,"last":0,"kind":"focus","title":"方向","beats":[{"cue":0,"object":"book","action":"draw","label":"方向"}]}]}).to_string();
        db.with_connection(|c| {
            c.execute(
                "UPDATE video_jobs SET plan_json=?1,status='awaiting_confirmation' WHERE id=?2",
                params![old, job.id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        let saved = db.video_job(&job.id).unwrap();
        let decoded = serde_json::to_value(&saved.plan).unwrap();
        assert_eq!(decoded["scenes"][0]["environment"], "plain");
        assert_eq!(decoded["scenes"][0]["framing"], "reference");
        db.with_connection(|c| {
            let json: String = c
                .query_row(
                    "SELECT plan_json FROM video_jobs WHERE id=?1",
                    [&job.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(
                json, old,
                "Reading defaults must not rewrite historical JSON."
            );
            Ok(())
        })
        .unwrap();
        let scenes: Vec<Scene> = serde_json::from_value(serde_json::json!([{"first":0,"last":0,"kind":"focus","title":"方向","environment":"path","framing":"detail","beats":[{"cue":0,"object":"compass","action":"draw","label":"方向"}]}])).unwrap();
        db.edit_video_plan(&job.id, saved.plan.cues.clone(), scenes)
            .unwrap();
        let expected = serde_json::to_value(db.video_job(&job.id).unwrap().plan).unwrap();
        let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
        db.edit_video_plan(&job.id, saved.plan.cues, vec![])
            .unwrap();
        db.restore_backup(&backup).unwrap();
        let recovered = serde_json::to_value(db.video_job(&job.id).unwrap().plan).unwrap();
        assert_eq!(recovered, expected);
        assert_eq!(recovered["audioSha256"], "source");
        assert_eq!(recovered["scenes"][0]["environment"], "path");
        assert_eq!(recovered["scenes"][0]["framing"], "detail");
        assert_eq!(recovered["scenes"][0]["beats"][0]["object"], "compass");
    }

    #[test]
    fn history_list_loads_retired_pencil_plans_without_rewriting_their_json() {
        let (_dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let old = serde_json::json!({
            "title": "原书",
            "audioSha256": "source",
            "duration": 5.0,
            "theme": "ink",
            "cues": [{"start": 0.5, "end": 4.0, "text": "寻找方向"}],
            "pencil": {"characters": [], "pending": []},
            "scenes": [{
                "first": 0,
                "last": 0,
                "kind": "focus",
                "title": "旧画稿",
                "beats": [],
                "artwork": {"design": "旧画稿", "layers": []}
            }, {
                "first": 0,
                "last": 0,
                "kind": "focus",
                "title": "旧笔画",
                "beats": [{
                    "cue": 0,
                    "object": "营门与长枪",
                    "action": "draw",
                    "label": "营门",
                    "drawing": {"strokes": [[[0, 0], [1, 1]]]}
                }]
            }]
        })
        .to_string();
        db.with_connection(|c| {
            c.execute(
                "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
                params![old, job.id],
            )
            .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();

        let history = db.video_jobs(&job.project_id, None).unwrap();
        let saved = history.iter().find(|saved| saved.id == job.id).unwrap();
        assert!(saved.plan.scenes.iter().all(|scene| scene.beats.is_empty()));
        db.with_connection(|c| {
            let raw: String = c
                .query_row(
                    "SELECT plan_json FROM video_jobs WHERE id=?1",
                    [&job.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(raw, old);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn completion_requires_the_current_running_video_job() {
        let (_dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let running = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        db.end_video_job(&job.id, running.run_id, "cancelled", "用户停止")
            .unwrap();
        assert!(db
            .end_video_job(&job.id, running.run_id, "awaiting_confirmation", "")
            .is_err());
        assert_eq!(db.video_job(&job.id).unwrap().status, "cancelled");
        let resumed = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        assert!(db
            .end_video_job(&job.id, running.run_id, "awaiting_confirmation", "")
            .is_err());
        assert_eq!(db.video_job(&job.id).unwrap().status, "running");
        db.end_video_job(&job.id, resumed.run_id, "awaiting_confirmation", "")
            .unwrap();
        assert!(db
            .end_video_job(&job.id, resumed.run_id, "awaiting_confirmation", "")
            .is_err());
        assert_eq!(
            db.video_job(&job.id).unwrap().status,
            "awaiting_confirmation"
        );
    }

    #[test]
    fn preview_returns_to_confirmation_without_registering_assets_and_edits_invalidate_it() {
        use crate::video::{PreviewRequest, VideoWork};
        let (dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let job = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let video = rendered_video(dir.path());
        let duration = crate::media::inspect(&video).unwrap().duration_seconds;
        let plan: VideoPlan = serde_json::from_value(serde_json::json!({
            "title":"原书", "audioSha256":"preserved", "duration":duration,
            "cues":[{"start":0,"end":duration,"text":"原声"}],
            "scenes":[{"first":0,"last":0,"kind":"focus","title":"书籍","beats":[{"cue":0,"object":"book","action":"draw","label":"原书"}]}]
        })).unwrap();
        db.save_video_progress(&job.id, job.run_id, &plan, "storyboard")
            .unwrap();
        db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")
            .unwrap();
        let original = serde_json::to_string(&db.video_job(&job.id).unwrap().plan).unwrap();
        let preview = db
            .claim_video_job(
                &job.id,
                VideoWork::Preview(PreviewRequest {
                    first_cue: None,
                    first_scene: 0,
                    seconds: 30,
                }),
                None,
            )
            .unwrap();
        assert_eq!(preview.stage, "previewing");
        assert_eq!(preview.status, "running");
        assert!(db
            .unlink_asset(preview.audio_asset_id.as_deref().unwrap())
            .is_err());
        let srt = dir.path().join("preview.srt");
        std::fs::write(&srt, crate::video::to_srt(&plan.cues)).unwrap();
        assert!(
            db.finish_video_job(&job.id, preview.run_id, &video, &srt)
                .is_err(),
            "A valid preview MP4 still must not be accepted as a completed film."
        );
        db.end_video_job(&job.id, preview.run_id, "awaiting_confirmation", "")
            .unwrap();
        let done = db.video_job(&job.id).unwrap();
        assert_eq!(done.stage, "previewing");
        assert_eq!(done.status, "awaiting_confirmation");
        assert_eq!(serde_json::to_string(&done.plan).unwrap(), original);
        assert!(done.video_asset_id.is_none());
        assert_eq!(db.list_assets(&job.project_id, None).unwrap().len(), 1);
        db.edit_video_plan(&job.id, done.plan.cues, done.plan.scenes)
            .unwrap();
        assert_eq!(db.video_job(&job.id).unwrap().stage, "storyboard");
    }

    fn rendered_video(directory: &Path) -> PathBuf {
        let mut bytes = include_bytes!("../../tests/fixtures/portrait.mp4").to_vec();
        let start = bytes.windows(4).position(|w| w == b"tkhd").unwrap() - 4;
        let size = u32::from_be_bytes(bytes[start..start + 4].try_into().unwrap()) as usize;
        bytes[start + size - 8..start + size - 4].copy_from_slice(&(1920u32 << 16).to_be_bytes());
        bytes[start + size - 4..start + size].copy_from_slice(&(1080u32 << 16).to_be_bytes());
        let video = directory.join("rendered.mp4");
        std::fs::write(&video, bytes).unwrap();
        video
    }

    #[test]
    fn video_completion_registers_both_files_atomically_and_is_idempotent() {
        let (dir, db, input) = fixture();
        let job = db.create_video_job(input).unwrap();
        let job = db
            .claim_video_job(&job.id, VideoWork::Prepare, None)
            .unwrap();
        let video = rendered_video(dir.path());
        let subtitle = dir.path().join("subtitles.srt");
        let mut plan = job.plan.clone();
        plan.duration = crate::media::inspect(&video).unwrap().duration_seconds;
        db.save_video_progress(&job.id, job.run_id, &plan, "validating")
            .unwrap();
        assert!(db
            .finish_video_job(&job.id, job.run_id, &video, &subtitle)
            .is_err());
        assert_eq!(db.list_assets(&job.project_id, None).unwrap().len(), 1);
        std::fs::write(&subtitle, "1\n00:00:00,000 --> 00:00:00,500\n原声字幕\n").unwrap();
        let completed = db
            .finish_video_job(&job.id, job.run_id, &video, &subtitle)
            .unwrap();
        assert_eq!(completed.status, "succeeded");
        assert_eq!(db.list_assets(&job.project_id, None).unwrap().len(), 3);
        assert_eq!(
            db.finish_video_job(&job.id, job.run_id, &video, &subtitle)
                .unwrap()
                .video_asset_id,
            completed.video_asset_id
        );
        assert_eq!(db.list_assets(&job.project_id, None).unwrap().len(), 3);
        let restore = dir.path().join("restored");
        std::fs::create_dir(&restore).unwrap();
        let backup = db
            .create_full_backup(dir.path().to_str().unwrap(), true)
            .unwrap();
        db.restore_full_backup(&backup.manifest_path, restore.to_str().unwrap())
            .unwrap();
        assert!(db
            .list_assets(&job.project_id, None)
            .unwrap()
            .iter()
            .all(|a| a.exists_status == "available"));
        assert_eq!(
            db.video_job(&job.id).unwrap().video_asset_id,
            completed.video_asset_id
        );
    }

    #[test]
    fn schema_thirteen_upgrades_without_losing_existing_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite3");
        let connection = Connection::open(&path).unwrap();
        for sql in super::super::MIGRATIONS.iter().take(13) {
            connection.execute_batch(sql).unwrap();
        }
        connection.pragma_update(None, "user_version", 13).unwrap();
        connection
            .execute(
                "INSERT INTO app_settings(key,value) VALUES('preserved','yes')",
                [],
            )
            .unwrap();
        drop(connection);
        let db = Database::open(path);
        db.with_connection(|c| {
            assert_eq!(
                c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                    .unwrap(),
                super::super::MIGRATIONS.len() as u32
            );
            assert_eq!(
                c.query_row(
                    "SELECT value FROM app_settings WHERE key='preserved'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                "yes"
            );
            assert!(!c
                .prepare("PRAGMA foreign_key_check")
                .unwrap()
                .exists([])
                .unwrap());
            Ok(())
        })
        .unwrap();
    }
}
