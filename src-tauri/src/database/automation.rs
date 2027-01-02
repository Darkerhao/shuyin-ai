use super::{
    ai,
    covers::{blue_gold, default_footer, CoverConfig, CoverTextMode, BLUE_GOLD, COVER_BRAND},
    image_generation::{BlueGoldLayout, CoverText, ImageGenerationInput},
    projects::{get, new_id, NOW},
    publishing::PublishInput,
    Database,
};
use crate::ai::WritingContent;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) const PRODUCTION_SLOT_STATUSES: &str = "('running','paused','waiting_user')";
pub(super) const PRODUCTION_QUEUE_STATUSES: &str = "('running','paused','waiting_user','queued')";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartAutomationInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_music: Option<crate::video::BackgroundMusic>,
    pub project_id: String,
    pub source: super::audio::AudioSourceInput,
    pub text_provider_id: String,
    pub image_provider_id: String,
    pub format: String,
    pub request_key: String,
    #[serde(default = "classic_theme")]
    pub theme: String,
    #[serde(default = "crate::video::animation_mode")]
    pub video_mode: String,
    #[serde(default)]
    pub video_subtitle: crate::video::StaticSubtitle,
    #[serde(default)]
    pub cover_text_mode: CoverTextMode,
    #[serde(default)]
    pub cover_template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_footer: Option<String>,
    #[serde(default)]
    pub detailed_ink: bool,
    #[serde(default)]
    pub collection_name: Option<String>,
    #[serde(default)]
    pub allow_download: bool,
    #[serde(default = "scheduled_publish_mode")]
    pub publish_mode: String,
    #[serde(default)]
    pub scheduled_at: Option<String>,
    #[serde(default)]
    pub schedule_from_run_id: Option<String>,
    #[serde(default = "default_publish_delivery")]
    pub publish_delivery: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind_account: Option<bool>,
}

fn default_publish_delivery() -> String {
    "upload".into()
}

fn scheduled_publish_mode() -> String {
    "scheduled".into()
}

fn classic_theme() -> String {
    "classic".into()
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrozenInput {
    #[serde(default)]
    pub workflow_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_layout_version: Option<u32>,
    pub selection: StartAutomationInput,
    pub title: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source_notes: String,
    pub source_sha256: String,
    pub text_provider: ai::ProviderInput,
    pub image_provider: ai::ProviderInput,
    #[serde(default)]
    pub model_retry: ModelRetry,
    #[serde(default = "enabled_retry")]
    pub image_model_retry: ModelRetry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<crate::douyin::flow::Account>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_source: Option<super::chapters::ChapterSource>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelRetry {
    pub enabled: bool,
    pub exhausted_provider_ids: Vec<String>,
}
fn enabled_retry() -> ModelRetry {
    ModelRetry {
        enabled: true,
        ..Default::default()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverImageProgress {
    pub stage: String,
    pub status: String,
    pub error: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRun {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    pub project_id: String,
    pub input: FrozenInput,
    pub status: String,
    pub stage: String,
    pub run_id: i64,
    pub error: String,
    pub audio_job_id: Option<String>,
    pub video_job_id: Option<String>,
    pub writing_task_id: Option<String>,
    pub duration_task_id: Option<String>,
    pub content_check_task_id: Option<String>,
    pub content_check_warnings: Vec<String>,
    pub writing_version_id: Option<String>,
    pub final_writing_version_id: Option<String>,
    pub actual_duration_seconds: Option<f64>,
    pub landscape_task_id: Option<String>,
    pub portrait_task_id: Option<String>,
    pub widescreen_task_id: Option<String>,
    pub cover_images: Vec<CoverImageProgress>,
    pub audio_status: Option<String>,
    pub landscape_cover_id: Option<String>,
    pub portrait_cover_id: Option<String>,
    pub widescreen_cover_id: Option<String>,
    pub render_plan_sha256: Option<String>,
    pub publish_task_id: Option<String>,
    pub publish_started: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Copy)]
pub enum Slot {
    Audio,
    Video,
    Writing,
    ContentCheck,
    LandscapeImage,
    PortraitImage,
    LandscapeCover,
    PortraitCover,
    WidescreenImage,
    WidescreenCover,
    Publish,
}
impl Slot {
    pub(super) fn column(self) -> &'static str {
        match self {
            Self::Audio => "audio_job_id",
            Self::Video => "video_job_id",
            Self::Writing => "writing_task_id",
            Self::ContentCheck => "content_check_task_id",
            Self::LandscapeImage => "landscape_task_id",
            Self::PortraitImage => "portrait_task_id",
            Self::LandscapeCover => "landscape_cover_id",
            Self::PortraitCover => "portrait_cover_id",
            Self::WidescreenImage => "widescreen_task_id",
            Self::WidescreenCover => "widescreen_cover_id",
            Self::Publish => "publish_task_id",
        }
    }
}
pub struct Binding<'a> {
    pub id: &'a str,
    pub run_id: i64,
    pub slot: Slot,
}
impl AutomationRun {
    pub(crate) fn generation_task(&self) -> Option<&str> {
        match self.stage.as_str() {
            "writing" => self.writing_task_id.as_deref(),
            "content_check" => self.content_check_task_id.as_deref(),
            "landscape_image" => self.landscape_task_id.as_deref(),
            "portrait_image" => self.portrait_task_id.as_deref(),
            "widescreen_image" => self.widescreen_task_id.as_deref(),
            _ => None,
        }
    }

    pub fn content_check_prompt(&self) -> (&'static str, &'static str) {
        if self.input.cover_layout_version.is_some() {
            (
                ai::BLUE_GOLD_CHECK,
                include_str!("../../../prompts/content-check-v8.md"),
            )
        } else {
            (
                crate::ai::content_check::VERSION,
                crate::ai::content_check::PROMPT,
            )
        }
    }

    pub fn require_current_workflow(&self) -> Result<(), String> {
        if self
            .input
            .cover_layout_version
            .is_some_and(|v| blue_gold()["version"] != v)
        {
            return Err("封面版式版本已变化，请核对已有成果。".into());
        }
        if self.input.workflow_version != 2 {
            return Err("此任务使用旧版制作顺序，已有成果已保留。请在原音频、视频或发布详情继续处理，或停止旧流程后重新制作。".into());
        }
        Ok(())
    }

    pub fn child_id(&self, slot: Slot) -> Option<&str> {
        match slot {
            Slot::Audio => &self.audio_job_id,
            Slot::Video => &self.video_job_id,
            Slot::Writing => &self.writing_task_id,
            Slot::ContentCheck => &self.content_check_task_id,
            Slot::Publish => &self.publish_task_id,
            Slot::LandscapeImage => &self.landscape_task_id,
            Slot::PortraitImage => &self.portrait_task_id,
            Slot::WidescreenImage => &self.widescreen_task_id,
            Slot::LandscapeCover => &self.landscape_cover_id,
            Slot::PortraitCover => &self.portrait_cover_id,
            Slot::WidescreenCover => &self.widescreen_cover_id,
        }
        .as_deref()
    }

    pub fn binding(&self, slot: Slot) -> Binding<'_> {
        Binding {
            id: &self.id,
            run_id: self.run_id,
            slot,
        }
    }
}

pub struct AutomaticPublishTarget {
    pub account: Option<crate::douyin::flow::Account>,
}

pub struct CoverStep {
    pub image_stage: &'static str,
    pub cover_stage: &'static str,
    pub next: &'static str,
    pub width: u32,
    pub height: u32,
    pub image_slot: Slot,
    pub cover_slot: Slot,
}
pub const COVER_STEPS: [CoverStep; 3] = [
    CoverStep {
        image_stage: "landscape_image",
        cover_stage: "landscape_cover",
        next: "portrait_image",
        width: 1440,
        height: 1080,
        image_slot: Slot::LandscapeImage,
        cover_slot: Slot::LandscapeCover,
    },
    CoverStep {
        image_stage: "portrait_image",
        cover_stage: "portrait_cover",
        next: "widescreen_image",
        width: 1080,
        height: 1440,
        image_slot: Slot::PortraitImage,
        cover_slot: Slot::PortraitCover,
    },
    CoverStep {
        image_stage: "widescreen_image",
        cover_stage: "widescreen_cover",
        next: "storyboard",
        width: 1920,
        height: 1080,
        image_slot: Slot::WidescreenImage,
        cover_slot: Slot::WidescreenCover,
    },
];
pub fn cover_step(stage: &str) -> Option<&'static CoverStep> {
    COVER_STEPS
        .iter()
        .find(|step| stage == step.image_stage || stage == step.cover_stage)
}
impl CoverStep {
    pub fn image_input(
        &self,
        run: &AutomationRun,
        content: &WritingContent,
    ) -> Result<ImageGenerationInput, String> {
        let WritingContent::Publishing {
            cover_title,
            cover_subtitle,
            ..
        } = content
        else {
            return Err("文案类型无效。".into());
        };
        let layout = run
            .input
            .cover_layout_version
            .map(|_| BlueGoldLayout::from_run(run, self.width))
            .transpose()?;
        Ok(ImageGenerationInput {
            layout,
            project_id: run.project_id.clone(),
            chapter_id: run.chapter_id.clone(),
            provider_id: run.input.selection.image_provider_id.clone(),
            description: self.prompt(content)?.into(),
            width: self.width,
            height: self.height,
            cover_text: (run.input.selection.cover_text_mode == CoverTextMode::Embedded).then(
                || CoverText {
                    book_label: run
                        .input
                        .cover_layout_version
                        .map(|_| run.input.title.clone()),
                    footer: run.input.selection.cover_footer.clone(),
                    title: cover_title.clone(),
                    subtitle: cover_subtitle.clone(),
                    brand: COVER_BRAND.into(),
                },
            ),
        })
    }

    pub fn prompt<'a>(&self, content: &'a WritingContent) -> Result<&'a str, String> {
        let WritingContent::Publishing {
            cover_prompt_landscape,
            cover_prompt_portrait,
            cover_prompt_widescreen,
            ..
        } = content
        else {
            return Err("文案类型无效。".into());
        };
        Ok(match self.image_slot {
            Slot::LandscapeImage => cover_prompt_landscape,
            Slot::PortraitImage => cover_prompt_portrait,
            _ => cover_prompt_widescreen,
        })
    }
}

pub(super) fn bind(
    connection: &Connection,
    binding: &Binding<'_>,
    project_id: &str,
    child: &str,
) -> Result<(), String> {
    let column = binding.slot.column();
    let table = match column {
        "audio_job_id" => "audio_jobs",
        "video_job_id" => "video_jobs",
        "publish_task_id" => "publish_tasks",
        "landscape_cover_id" | "portrait_cover_id" | "widescreen_cover_id" => "cover_versions",
        _ => "ai_tasks",
    };
    let child_scope: Option<String> = connection
        .query_row(
            &format!("SELECT chapter_id FROM {table} WHERE id=?1 AND project_id=?2"),
            params![child, project_id],
            |row| row.get(0),
        )
        .map_err(|_| "子任务不属于当前书籍。")?;
    let run_scope: Option<String> = connection
        .query_row(
            "SELECT chapter_id FROM automation_runs WHERE id=?1 AND project_id=?2",
            params![binding.id, project_id],
            |row| row.get(0),
        )
        .map_err(|_| "自动流程不属于当前书籍。")?;
    if child_scope != run_scope {
        return Err("子任务不属于本次创作章节。".into());
    }
    let count = connection.execute(&format!("UPDATE automation_runs SET {column}=?1,updated_at={NOW} WHERE id=?2 AND project_id=?3 AND run_id=?4 AND status='running' AND {column} IS NULL"), params![child,binding.id,project_id,binding.run_id]).map_err(|e| e.to_string())?;
    if count != 1 {
        return Err("自动流程已暂停、结束或该阶段已有任务。".into());
    }
    Ok(())
}

fn load(connection: &Connection, id: &str) -> Result<AutomationRun, String> {
    connection.query_row("SELECT id,project_id,input_json,status,stage,run_id,error,audio_job_id,video_job_id,writing_task_id,landscape_task_id,portrait_task_id,landscape_cover_id,portrait_cover_id,publish_task_id,created_at,updated_at,publish_started,duration_task_id,content_check_task_id,(SELECT version_id FROM ai_tasks WHERE id=automation_runs.writing_task_id AND status='succeeded'),widescreen_task_id,widescreen_cover_id,render_plan_sha256,(SELECT version_id FROM ai_tasks WHERE id=automation_runs.content_check_task_id AND status='succeeded'),(SELECT NULLIF(json_extract(plan_json,'$.duration'),0) FROM video_jobs WHERE id=automation_runs.video_job_id),chapter_id,(SELECT json_extract(preview_json,'$.warnings') FROM ai_tasks WHERE id=automation_runs.content_check_task_id AND status='succeeded') FROM automation_runs WHERE id=?1", [id], |row| {
        let json: String = row.get(2)?;
        let input = serde_json::from_str(&json).map_err(|error| rusqlite::Error::FromSqlConversionFailure(2,rusqlite::types::Type::Text,Box::new(error)))?;
        let warnings: Option<String> = row.get(27)?;
        let content_check_warnings = warnings.map(|json| serde_json::from_str(&json)
            .map_err(|error| rusqlite::Error::FromSqlConversionFailure(27,rusqlite::types::Type::Text,Box::new(error))))
            .transpose()?.unwrap_or_default();
        let mut cover_images = Vec::new();
        for (index, step) in [10, 11, 21].into_iter().zip(&COVER_STEPS) {
            if let Some(task) = row.get::<_, Option<String>>(index)? {
                let (status, error) = connection.query_row("SELECT status,COALESCE(error_message,'') FROM ai_tasks WHERE id=?1", [&task], |row| Ok((row.get(0)?, row.get(1)?)))?;
                cover_images.push(CoverImageProgress { stage: step.image_stage.into(), status, error });
            }
        }
        let audio_status = row.get::<_, Option<String>>(7)?.map(|id| connection.query_row("SELECT status FROM audio_jobs WHERE id=?1", [id], |row| row.get(0))).transpose()?;
        Ok(AutomationRun { cover_images,audio_status,content_check_warnings,chapter_id:row.get(26)?,id:row.get(0)?,project_id:row.get(1)?,input,status:row.get(3)?,stage:row.get(4)?,run_id:row.get(5)?,error:row.get(6)?,audio_job_id:row.get(7)?,video_job_id:row.get(8)?,writing_task_id:row.get(9)?,landscape_task_id:row.get(10)?,portrait_task_id:row.get(11)?,landscape_cover_id:row.get(12)?,portrait_cover_id:row.get(13)?,publish_task_id:row.get(14)?,created_at:row.get(15)?,updated_at:row.get(16)?,publish_started:row.get(17)?,duration_task_id:row.get(18)?,content_check_task_id:row.get(19)?,writing_version_id:row.get(20)?,widescreen_task_id:row.get(21)?,widescreen_cover_id:row.get(22)?,render_plan_sha256:row.get(23)?,final_writing_version_id:row.get(24)?,actual_duration_seconds:row.get(25)? })
    }).map_err(|error| format!("自动流程不可读取：{error}"))
}

fn load_optional(connection: &Connection, id: &str) -> Result<Option<AutomationRun>, String> {
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM automation_runs WHERE id=?1)",
            [id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !exists {
        return Ok(None);
    }
    load(connection, id).map(Some)
}

pub(super) fn video_run(
    connection: &Connection,
    video_id: &str,
) -> Result<Option<AutomationRun>, String> {
    let id: Option<String> = connection.query_row(
        "SELECT id FROM automation_runs WHERE video_job_id=?1 AND json_extract(input_json,'$.workflowVersion')=2 AND status NOT IN ('completed','cancelled')",
        [video_id], |row| row.get(0),
    ).optional().map_err(|error| error.to_string())?;
    id.map(|id| load(connection, &id)).transpose()
}

pub(super) fn generation_run(
    connection: &Connection,
    task_id: &str,
) -> Result<Option<AutomationRun>, String> {
    let id: Option<String> = connection
        .query_row(
            "SELECT id FROM automation_runs WHERE writing_task_id=?1",
            [task_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    id.map(|id| {
        let run = load(connection, &id)?;
        run.require_current_workflow()?;
        if matches!(run.status.as_str(), "cancelled" | "completed") {
            return Err("自动流程已结束，生成结果未采用。".into());
        }
        Ok(run)
    })
    .transpose()
}

fn task_version(
    connection: &Connection,
    task_id: Option<&str>,
) -> Result<ai::WritingVersion, String> {
    let id: String = connection
        .query_row(
            "SELECT version_id FROM ai_tasks WHERE id=?1 AND status='succeeded'",
            [task_id.ok_or("流程缺少文案任务。")?],
            |row| row.get(0),
        )
        .map_err(|_| "流程文案尚未完成。")?;
    ai::version(connection, &id)
}

fn reset_generation(connection: &Connection, run: &AutomationRun) -> Result<(), String> {
    let changed = if let Some(id) = run.generation_task() {
        connection.execute("UPDATE ai_tasks SET status='pending',error_code=NULL,error_message=NULL,completed_at=NULL WHERE id=?1 AND status IN ('failed','cancelled') AND version_id IS NULL AND asset_id IS NULL", [id])
    } else if matches!(run.stage.as_str(), "transcript" | "storyboard" | "render") {
        connection.execute("UPDATE video_jobs SET status=?1,error='' WHERE id=?2 AND status IN ('failed','cancelled')", params![if run.stage == "render" { "awaiting_confirmation" } else { "draft" }, run.video_job_id])
    } else {
        return Err("请在原业务页面处理当前问题后继续。".into());
    }.map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("当前任务不需要重试。".into());
    }
    Ok(())
}

pub(super) fn recover(connection: &Connection) -> Result<(), String> {
    connection.execute(&format!("UPDATE automation_runs SET status='paused',run_id=run_id+1,error='应用已重开或恢复备份。请核对原任务后继续，已有音频和网页上传不会自动重发。',updated_at={NOW} WHERE status IN ('running','waiting_user')"), []).map_err(|e| e.to_string())?;
    connection.execute(&format!("UPDATE automation_runs SET run_id=run_id+1,error='应用已重开或恢复备份，原抖音窗口已关闭。请前往发布详情核对原草稿或已发布作品并记录结果。',updated_at={NOW} WHERE status='awaiting_publish' AND douyin_submission IS NULL"), []).map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn policy_matches(
    connection: &Connection,
    task_id: &str,
    input: &PublishInput,
) -> Result<bool, String> {
    let frozen: Option<String> = connection
        .query_row(
            "SELECT publish_input_json FROM automation_runs WHERE publish_task_id=?1",
            [task_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    frozen
        .map(|json| {
            serde_json::from_str::<PublishInput>(&json)
                .map(|saved| saved == *input)
                .map_err(|e| e.to_string())
        })
        .unwrap_or(Ok(false))
}

impl Database {
    pub fn automation_account_reuse(&self) -> Result<bool, String> {
        self.with_connection(|connection| {
            let value: Option<String> = connection
                .query_row(
                    "SELECT value FROM app_settings WHERE key='automation_account_reuse'",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            serde_json::from_str(value.as_deref().unwrap_or("true"))
                .map_err(|error| format!("自动流程账号设置读取失败：{error}"))
        })
    }

    pub fn set_automation_account_reuse(&self, enabled: bool) -> Result<(), String> {
        self.with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO app_settings(key,value) VALUES('automation_account_reuse',?1)
                     ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    [if enabled { "true" } else { "false" }],
                )
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
    }

    pub fn fail_automation_cover(
        &self,
        id: &str,
        run_id: i64,
        stage: &str,
        layout_error: Option<&str>,
    ) -> Result<(), String> {
        if !cover_step(stage).is_some_and(|step| step.cover_stage == stage) {
            return Err("封面阶段无效。".into());
        }
        self.with_connection(|connection| {
            let column = cover_step(stage).ok_or("封面阶段无效。")?.cover_slot.column();
            let message = layout_error.filter(|s| s.chars().count() <= 100).unwrap_or("封面排版或导出失败，请检查图片和字体后继续。已生成背景保留。");
            connection.execute(&format!("UPDATE automation_runs SET status='waiting_user',error=?4,updated_at={NOW} WHERE id=?1 AND run_id=?2 AND stage=?3 AND status='running' AND {column} IS NULL"),params![id,run_id,stage,message]).map_err(|e|e.to_string())?;
            Ok(())
        })
    }
    #[cfg(test)]
    pub fn mark_automation_upload(&self, run: &AutomationRun) -> Result<(), String> {
        self.with_connection(|connection| {
            let changed = connection.execute(&format!("UPDATE automation_runs SET publish_started=1,updated_at={NOW} WHERE id=?1 AND run_id=?2 AND status='running' AND publish_started=0"),params![run.id,run.run_id]).map_err(|e|e.to_string())?;
            if changed != 1 { return Err("上传已经开始或流程已暂停，请先核对原网页任务。".into()); }
            Ok(())
        })
    }
    pub(crate) fn mark_publish_task_upload_started(
        &self,
        task_id: &str,
        allow_existing: bool,
    ) -> Result<(), String> {
        self.with_connection(|connection| {
            let row: Option<(String, String, bool, String)> = connection
                .query_row(
                    "SELECT r.id,r.status,r.publish_started,t.status
                     FROM automation_runs r
                     JOIN publish_tasks t ON t.id=r.publish_task_id
                     WHERE r.publish_task_id=?1",
                    [task_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let Some((id, status, started, task_status)) = row else {
                return Ok(());
            };
            if status == "cancelled" || task_status == "published" {
                return Err("自动流程已取消或作品已发布，已停止上传。".into());
            }
            if started {
                return if allow_existing {
                    Ok(())
                } else {
                    Err(
                        "上次上传已经开始，请先核对官方页草稿或已发布作品，不会自动再次上传。"
                            .into(),
                    )
                };
            }
            connection
                .execute(
                    &format!(
                        "UPDATE automation_runs SET publish_started=1,updated_at={NOW}
                         WHERE id=?1 AND status!='cancelled'"
                    ),
                    [&id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }
    // Commit before dispatch. A lost WebView response must never authorize a second click.
    pub(crate) fn reserve_douyin_submission(
        &self,
        task_id: &str,
        run_id: i64,
        input: &PublishInput,
    ) -> Result<(), String> {
        self.with_connection(|connection| {
            if !policy_matches(connection, task_id, input)? {
                return Err("材料已变更，不能沿用自动提交授权。".into());
            }
            let changed = connection.execute(&format!(
                "UPDATE automation_runs SET douyin_submission='unknown',publish_handed_off=1,
                 status='awaiting_publish',error='自动提交结果待核对，请查看抖音作品管理，不会重复提交。',updated_at={NOW}
                 WHERE publish_task_id=?1 AND run_id=?2 AND status='running' AND stage='publishing'
                 AND publish_started=1 AND publish_handed_off=0 AND douyin_submission IS NULL
                 AND json_extract(input_json,'$.selection.publishDelivery')='submit'
                 AND json_extract(input_json,'$.account') IS NOT NULL
                 AND EXISTS (SELECT 1 FROM publish_tasks WHERE id=?1 AND platform='douyin' AND status='ready')"
            ), params![task_id,run_id]).map_err(|e|e.to_string())?;
            if changed != 1 { return Err("自动提交授权已失效或任务已提交，请核对抖音作品管理。".into()); }
            Ok(())
        })
    }

    pub(crate) fn accept_douyin_submission(&self, task_id: &str) -> Result<(), String> {
        self.with_connection(|connection| {
            let changed = connection.execute(&format!(
                "UPDATE automation_runs SET douyin_submission='accepted',status='completed',error='',updated_at={NOW}
                 WHERE publish_task_id=?1 AND douyin_submission='unknown' AND status='awaiting_publish'"
            ), [task_id]).map_err(|e|e.to_string())?;
            if changed != 1 { return Err("抖音已返回成功，任务状态有变，请核对作品管理。".into()); }
            Ok(())
        })
    }

    #[cfg(test)]
    pub fn next_automation_schedule(&self) -> Result<String, String> {
        self.with_connection(|connection| next_schedule(connection, "now"))
    }
    pub fn automation_schedule(&self, run: &AutomationRun) -> Result<Option<String>, String> {
        self.with_connection(|connection| {
            let mut visited = std::collections::HashSet::new();
            let mut cursor = run.input.selection.schedule_from_run_id.clone();
            let mut effective_previous = None;
            while let Some(previous_id) = cursor {
                if !visited.insert(previous_id.clone()) {
                    break;
                }
                let Some(previous) = load_optional(connection, &previous_id)? else {
                    break;
                };
                if previous.status == "cancelled" {
                    let published = previous
                        .publish_task_id
                        .as_deref()
                        .map(|task_id| {
                            connection
                                .query_row(
                                    "SELECT EXISTS(SELECT 1 FROM publish_tasks WHERE id=?1 AND status='published')",
                                    [task_id],
                                    |row| row.get::<_, bool>(0),
                                )
                                .map_err(|error| error.to_string())
                        })
                        .transpose()?
                        .unwrap_or(false);
                    if !published {
                        cursor = previous.input.selection.schedule_from_run_id.clone();
                        continue;
                    }
                }
                effective_previous = Some(previous);
                break;
            }
            match effective_previous {
                Some(previous) => {
                    let (scheduled_at, has_publish_task) =
                        if let Some(task_id) = previous.publish_task_id.as_deref() {
                            let value: Option<Option<String>> = connection
                                .query_row(
                                    "SELECT scheduled_at FROM publish_tasks WHERE id=?1",
                                    [task_id],
                                    |row| row.get(0),
                                )
                                .optional()
                                .map_err(|error| error.to_string())?;
                            match value {
                                Some(value) => (value, true),
                                None if previous.input.selection.publish_mode == "immediate" => {
                                    return Ok(None);
                                }
                                None => (previous.input.selection.scheduled_at.clone(), false),
                            }
                        } else if previous.input.selection.publish_mode == "immediate" {
                            return Ok(None);
                        } else {
                            (previous.input.selection.scheduled_at.clone(), false)
                        };
                    match scheduled_at {
                        Some(value) => next_day_schedule(connection, &value).map(Some),
                        None if has_publish_task => Ok(None),
                        None => next_schedule(connection, "now").map(Some),
                    }
                }
                None if run.input.selection.publish_mode == "immediate" => Ok(None),
                None => match run.input.selection.scheduled_at.as_deref() {
                    Some(value) => ensure_schedule_lead_time(connection, value).map(Some),
                    None => next_schedule(connection, "now").map(Some),
                },
            }
        })
    }
    pub fn retry_automation_generation(
        &self,
        run: &AutomationRun,
        restart_cycle: bool,
    ) -> Result<(), String> {
        run.require_current_workflow()?;
        self.with_connection(|connection| {
            let transaction = connection.transaction().map_err(|error| error.to_string())?;
            let current = load(&transaction, &run.id)?;
            if current.run_id != run.run_id || !matches!(current.status.as_str(), "paused" | "waiting_user") { return Err("请先等待流程结束当前操作。".into()); }
            // Retired recommendation stages resume by advancing, never by requeuing the old request.
            if current.stage == "duration" { return Ok(()); }
            reset_generation(&transaction, &current)?;
            if restart_cycle {
                let path = if cover_step(&current.stage).is_some() { "$.imageModelRetry" } else { "$.modelRetry" };
                transaction.execute("UPDATE automation_runs SET input_json=json_set(input_json,?1,json(?2)) WHERE id=?3", params![path,serde_json::to_string(&enabled_retry()).map_err(|error| error.to_string())?, run.id]).map_err(|error| error.to_string())?;
            }
            transaction.commit().map_err(|error| error.to_string())
        })
    }

    pub fn retry_automation_model(&self, run: &AutomationRun) -> Result<Option<u64>, String> {
        self.with_connection(|connection| {
            let transaction = connection.transaction().map_err(|error| error.to_string())?;
            let mut current = load(&transaction, &run.id)?;
            let image = cover_step(&run.stage).is_some_and(|step| step.image_stage == run.stage);
            if current.run_id != run.run_id || (!image && current.stage != run.stage) || current.status != "running" {
                return Ok(None);
            }
            if image {
                if current.child_id(cover_step(&run.stage).unwrap().image_slot) != run.generation_task() { return Ok(None); }
                current.stage.clone_from(&run.stage);
            }
            let retry = if image { &mut current.input.image_model_retry } else { &mut current.input.model_retry };
            if !retry.enabled { return Ok(None); }
            let failed = if let Some(task) = current.generation_task() {
                transaction.query_row("SELECT status='failed' AND version_id IS NULL AND asset_id IS NULL AND COALESCE(error_code,'') NOT IN ('storage','internal','cancelled') FROM ai_tasks WHERE id=?1", [task], |row| row.get::<_, bool>(0)).map_err(|error| error.to_string())?
            } else if matches!(current.stage.as_str(), "transcript" | "storyboard") {
                transaction.query_row("SELECT status='failed' AND stage IN ('proofreading','storyboard') AND instr(error,?2)=1 FROM video_jobs WHERE id=?1", params![current.video_job_id, crate::video::MODEL_FAILURE_PREFIX], |row| row.get::<_, bool>(0)).optional().map_err(|error| error.to_string())?.unwrap_or(false)
            } else { false };
            if !failed { return Ok(None); }
            let provider_id = if image { &current.input.selection.image_provider_id } else { &current.input.selection.text_provider_id }.clone();
            let retry = if image { &mut current.input.image_model_retry } else { &mut current.input.model_retry };
            if !retry.exhausted_provider_ids.contains(&provider_id) {
                retry.exhausted_provider_ids.push(provider_id);
            }
            let next = {
                let mut query = transaction.prepare("SELECT id FROM model_providers WHERE is_enabled=1 AND model_kind=?1 ORDER BY is_default DESC,name,id").map_err(|error| error.to_string())?;
                let ids = query.query_map([if image { "image" } else { "text" }], |row| row.get::<_, String>(0)).map_err(|error| error.to_string())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|error| error.to_string())?;
                ids.into_iter().find(|id| !retry.exhausted_provider_ids.contains(id))
            };
            let Some(next) = next else {
                return Err("当前及其他已启用的同类模型均已用尽重试次数。已有成果保留，请检查模型服务后重试当前阶段。".into());
            };
            let provider = ai::provider(&transaction, &next)?;
            let message = format!("原模型调用失败，已自动切换到「{}」，继续当前未完成步骤。", provider.input.name);
            if let Some(task) = current.generation_task() {
                transaction.execute("UPDATE ai_tasks SET provider_id=?1,model_name=?2,input_json=CASE WHEN kind='content_check' THEN input_json ELSE json_set(input_json,'$.providerId',?1) END WHERE id=?3", params![next, provider.input.model_name, task]).map_err(|error| error.to_string())?;
            } else {
                transaction.execute("UPDATE video_jobs SET provider_id=?1 WHERE id=?2", params![next, current.video_job_id]).map_err(|error| error.to_string())?;
            }
            if image {
                current.input.selection.image_provider_id = next;
                current.input.image_provider = provider.input;
            } else {
                current.input.selection.text_provider_id = next;
                current.input.text_provider = provider.input;
            }
            reset_generation(&transaction, &current)?;
            let (selection_path, provider_path, retry_path, provider, retry) = if image {
                ("$.selection.imageProviderId", "$.imageProvider", "$.imageModelRetry", &current.input.image_provider, &current.input.image_model_retry)
            } else {
                ("$.selection.textProviderId", "$.textProvider", "$.modelRetry", &current.input.text_provider, &current.input.model_retry)
            };
            let provider_id = if image { &current.input.selection.image_provider_id } else { &current.input.selection.text_provider_id };
            transaction.execute(&format!("UPDATE automation_runs SET input_json=json_set(input_json,?1,?2,?3,json(?4),?5,json(?6)),error=CASE WHEN ?7 THEN error ELSE ?8 END,updated_at={NOW} WHERE id=?9"), params![selection_path,provider_id,provider_path,serde_json::to_string(provider).map_err(|e|e.to_string())?,retry_path,serde_json::to_string(retry).map_err(|e|e.to_string())?,image,message,current.id]).map_err(|error| error.to_string())?;
            transaction.commit().map_err(|error| error.to_string())?;
            Ok(Some(2))
        })
    }
    pub fn automation_run(&self, id: &str) -> Result<AutomationRun, String> {
        self.with_connection(|connection| load(connection, id))
    }
    pub fn video_automation(&self, id: &str) -> Result<Option<AutomationRun>, String> {
        self.with_connection(|connection| video_run(connection, id))
    }
    pub fn active_automation_runs(&self) -> Result<Vec<AutomationRun>, String> {
        self.with_connection(|connection| {
            let mut query = connection
                .prepare("SELECT id FROM automation_runs WHERE status NOT IN ('completed','cancelled') ORDER BY rowid ASC")
                .map_err(|e| e.to_string())?;
            let ids = query
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| e.to_string())?;
            ids.iter().map(|id| load(connection, id)).collect()
        })
    }
    pub fn create_automation(
        &self,
        mut input: StartAutomationInput,
        account: Option<crate::douyin::flow::Account>,
    ) -> Result<AutomationRun, String> {
        if input.request_key.trim().is_empty()
            || input.request_key.len() > 100
            || !matches!(input.format.as_str(), "deep_dive" | "brief")
        {
            return Err("自动任务标识或音频形式无效。".into());
        }
        if !matches!(
            input.publish_delivery.as_str(),
            "pool" | "upload" | "submit"
        ) {
            return Err("请选择有效的发布交付方式。".into());
        }
        if input.publish_delivery != "pool" && account.is_none() {
            return Err("请先打开抖音窗口、登录并确认本次自动制作使用的账号。".into());
        }
        crate::video::validate_new_theme(&input.theme)?;
        if !matches!(input.publish_mode.as_str(), "immediate" | "scheduled") {
            return Err("请选择有效的发布时间方式。".into());
        }
        if input.publish_mode == "immediate" && input.scheduled_at.is_some() {
            return Err("立即发布不能同时设置定时时间。".into());
        }
        if let Some(template) = &input.cover_template_id {
            if input.cover_text_mode == CoverTextMode::Embedded
                && (template != BLUE_GOLD || blue_gold()["embedded"] != true)
            {
                return Err("AI 整图封面支持自由设计或典藏蓝金。".into());
            }
            super::covers::template_style(template)?;
        }
        let cover_layout_version = if input.cover_template_id.as_deref() == Some(BLUE_GOLD) {
            super::covers::validate_labels(None, input.cover_footer.as_deref())?;
            input.cover_footer.get_or_insert_with(default_footer);
            Some(
                serde_json::from_value(blue_gold()["version"].clone())
                    .map_err(|e| e.to_string())?,
            )
        } else {
            input.cover_footer = None;
            None
        };
        if !matches!(input.video_mode.as_str(), "animation" | "static") {
            return Err("请选择动画视频或背景图文视频。".into());
        }
        if input.video_mode == "static" {
            input.video_subtitle.validate()?;
        }
        if input.detailed_ink {
            return Err("新任务不支持逐镜水墨图片生成。".into());
        }
        if let Some(name) = &mut input.collection_name {
            *name = super::publishing::normalize_collection_name(name)?;
        }
        self.with_connection(|connection| {
            if input.publish_mode == "scheduled" {
                super::publishing::validate_schedule(connection, input.scheduled_at.as_deref(), true, "douyin")?;
            }
            if let Some(music) = &mut input.background_music {
                let chapter = match &input.source { super::audio::AudioSourceInput::Chapter { chapter_id } => Some(chapter_id.as_str()), _ => None };
                super::video::freeze_background_music(connection, &input.project_id, chapter, music)?;
            }
            if let Some(id)=connection.query_row("SELECT id FROM automation_runs WHERE request_key=?1",[&input.request_key],|row| row.get::<_,String>(0)).optional().map_err(|error|error.to_string())? {
                let run=load(connection,&id)?;
                if serde_json::to_value(&run.input.selection).map_err(|error|error.to_string())? != serde_json::to_value(&input).map_err(|error|error.to_string())? { return Err("重复启动标识对应其他输入。".into()); }
                return Ok(run);
            }
            let transaction=connection.transaction().map_err(|error|error.to_string())?;
            if let Some(predecessor_id) = &input.schedule_from_run_id {
                let latest: Option<String> = transaction
                    .query_row(
                        &format!("SELECT id FROM automation_runs WHERE status IN {PRODUCTION_QUEUE_STATUSES} ORDER BY rowid DESC LIMIT 1"),
                        [],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| error.to_string())?;
                if latest.as_deref() != Some(predecessor_id) {
                    return Err("自动发布时间队列已变化，请刷新后重试。".into());
                }
            }
            let book=get(&transaction,&input.project_id)?;
            let chapter_id = match &input.source { super::audio::AudioSourceInput::Chapter { chapter_id } => Some(chapter_id.as_str()), _ => None };
            if transaction.query_row("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE project_id=?1 AND chapter_id IS ?2 AND status NOT IN ('completed','cancelled'))",params![input.project_id,chapter_id],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string())? {
                return Err("当前书籍或章节已有自动流程，请处理原任务，不能重复加入队列。".into());
            }
            let queued = transaction.query_row(&format!("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE status IN {PRODUCTION_QUEUE_STATUSES})"),[],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string())?;
            if !queued && transaction.query_row("SELECT EXISTS(SELECT 1 FROM ai_tasks WHERE project_id=?1 AND status IN ('pending','running')) OR EXISTS(SELECT 1 FROM audio_jobs WHERE status NOT IN ('succeeded','cancelled')) OR EXISTS(SELECT 1 FROM video_jobs WHERE status='running')",[&input.project_id],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string())? {
                return Err("已有未完成的内容、音频或视频任务，请先处理原任务。".into());
            }
            let chapter_source=match &input.source {
                super::audio::AudioSourceInput::Chapter { chapter_id } => Some(super::chapters::snapshot(&transaction,&input.project_id,chapter_id)?),
                super::audio::AudioSourceInput::Asset { .. } => None,
                super::audio::AudioSourceInput::Text => return Err("整书自动制作请选择原书文件；章节制作请使用已保存的章节正文。".into()),
            };
            let source_sha256=if let Some(source)=&chapter_source { source.sha256.clone() } else {
                if book.input.author.trim().is_empty() { return Err("自动制作请先填写作者，避免同名书混淆。".into()); }
                let super::audio::AudioSourceInput::Asset {
 asset_id }=&input.source else { return Err("原书来源无效。".into()); };
                let path:String=transaction.query_row("SELECT file_path FROM assets WHERE id=?1 AND project_id=?2 AND chapter_id IS NULL AND asset_type='document'",params![asset_id,input.project_id],|row|row.get(0)).map_err(|_|"请选择本书已保存的原书文件。")?;
                if !super::audio::supported_source_name(Path::new(&path)) { return Err("自动制作支持 PDF、EPUB、TXT、Markdown 原书。".into()); }
                super::audio::hash_file(Path::new(&path))?.1
            };
            let text=ai::provider(&transaction,&input.text_provider_id)?;
            if !text.input.is_enabled || text.input.model_kind!="text" { return Err("请选择可用的文本模型。".into()); }
            let image=ai::provider(&transaction,&input.image_provider_id)?;
            if !image.input.is_enabled || image.input.model_kind!="image" { return Err("请选择可用的图片模型。".into()); }
            let chapter_id=chapter_source.as_ref().map(|source|source.chapter_id.clone());
            let id=new_id(&transaction)?;
            let frozen=FrozenInput {
                cover_layout_version,workflow_version:2,title:book.input.title,author:book.input.author,
                description:if chapter_id.is_some() {String::new()} else {book.input.description},
                source_notes:if chapter_id.is_some() {String::new()} else {book.input.source_notes},
                source_sha256,text_provider:text.input,image_provider:image.input,image_model_retry:enabled_retry(),model_retry:ModelRetry {enabled:true,..Default::default()},selection:input.clone(),account,chapter_source,
            };
            transaction.execute(&format!("INSERT INTO automation_runs(id,request_key,project_id,input_json,status,stage,created_at,updated_at,chapter_id) VALUES(?1,?2,?3,?4,?7,?5,{NOW},{NOW},?6)"),params![id,input.request_key,input.project_id,serde_json::to_string(&frozen).map_err(|error|error.to_string())?,"writing",chapter_id,if queued {"queued"} else {"running"}]).map_err(|error|error.to_string())?;
            transaction.commit().map_err(|error|error.to_string())?;
            load(connection,&id)
        })
    }
    /// Called only while the runtime execution slot is held. The transaction preserves FIFO.
    pub fn next_automation(&self) -> Result<Option<AutomationRun>, String> {
        self.with_connection(|connection| {
            let tx = connection.transaction().map_err(|e|e.to_string())?;
            let active: Option<String> = tx.query_row(&format!("SELECT id FROM automation_runs WHERE status IN {PRODUCTION_SLOT_STATUSES}"),[],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
            if let Some(id) = active {
                let run = load(&tx, &id)?;
                return Ok((run.status == "running").then_some(run));
            }
            // A stopped workflow can still have a child winding down; don't overlap its work.
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM audio_jobs WHERE status NOT IN ('succeeded','cancelled')) OR EXISTS(SELECT 1 FROM video_jobs WHERE status='running') OR EXISTS(SELECT 1 FROM ai_tasks WHERE status IN ('pending','running'))",[],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string())? {
                return Ok(None);
            }
            let id: Option<String> = tx.query_row("SELECT id FROM automation_runs WHERE status='queued' ORDER BY rowid LIMIT 1",[],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
            let Some(id) = id else { return Ok(None); };
            tx.execute(&format!("UPDATE automation_runs SET status='running',updated_at={NOW} WHERE id=?1 AND status='queued'"),[&id]).map_err(|e|e.to_string())?;
            let run = load(&tx, &id)?;
            tx.commit().map_err(|e|e.to_string())?;
            Ok(Some(run))
        })
    }
    pub fn verify_automation_input(&self, run: &AutomationRun) -> Result<(), String> {
        run.require_current_workflow()?;
        self.with_connection(|connection| {
            let book = get(connection, &run.project_id)?;
            if book.input.title != run.input.title || book.input.author != run.input.author {
                return Err("书名或作者已变化，请停止本流程并重新开始。".into());
            }
            for (id, expected) in [
                (
                    &run.input.selection.text_provider_id,
                    &run.input.text_provider,
                ),
                (
                    &run.input.selection.image_provider_id,
                    &run.input.image_provider,
                ),
            ] {
                let current = ai::provider(connection, id)?.input;
                if current.model_kind != expected.model_kind
                    || current.base_url != expected.base_url
                    || current.model_name != expected.model_name
                    || current.reasoning_effort != expected.reasoning_effort
                    || current.is_enabled != expected.is_enabled
                {
                    return Err("流程使用的模型调用配置已变化，请恢复原配置后继续。".into());
                }
            }
            Ok(())
        })
    }
    pub fn automation_publish_target(
        &self,
        task_id: &str,
    ) -> Result<Option<AutomaticPublishTarget>, String> {
        self.with_connection(|connection| {
            let id: Option<String> = connection
                .query_row(
                    "SELECT id FROM automation_runs WHERE publish_task_id=?1",
                    [task_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            id.map(|id| {
                load(connection, &id).map(|run| AutomaticPublishTarget {
                    account: run.input.account,
                })
            })
            .transpose()
        })
    }
    #[cfg(test)]
    pub fn automation_publish_account(
        &self,
        task_id: &str,
    ) -> Result<Option<crate::douyin::flow::Account>, String> {
        Ok(self
            .automation_publish_target(task_id)?
            .and_then(|target| target.account))
    }
    pub fn complete_automation_production(&self, run: &AutomationRun) -> Result<(), String> {
        self.with_connection(|connection| {
            let changed = connection.execute(
                &format!("UPDATE automation_runs SET status='completed',error='',updated_at={NOW} WHERE id=?1 AND run_id=?2 AND status='running' AND stage='publishing' AND publish_task_id IS NOT NULL"),
                params![run.id, run.run_id],
            ).map_err(|e| e.to_string())?;
            if changed != 1 {
                return Err("自动流程已变化，未完成生产交接。".into());
            }
            Ok(())
        })
    }
    pub fn set_automation_stage(&self, run: &AutomationRun, stage: &str) -> Result<(), String> {
        self.with_connection(|connection| {
            let transaction = connection.transaction().map_err(|error| error.to_string())?;
            let changed = transaction.execute(&format!("UPDATE automation_runs SET stage=?1,error='',input_json=json_set(input_json,'$.modelRetry.retries',0),updated_at={NOW} WHERE id=?2 AND run_id=?3 AND status='running'"),params![stage,run.id,run.run_id]).map_err(|e|e.to_string())?;
            if changed != 1 { return Err("自动流程已暂停或结束。".into()); }
            if run.stage == "duration" && stage == "writing" {
                transaction.execute(&format!("UPDATE ai_tasks SET status='cancelled',error_code='retired',error_message='推荐时长已取消，流程直接生成内容。',completed_at={NOW} WHERE id=?1 AND status IN ('pending','running')"), [run.duration_task_id.as_deref()]).map_err(|error| error.to_string())?;
            }
            transaction.commit().map_err(|error| error.to_string())
        })
    }
    pub fn set_automation_status(
        &self,
        run: &AutomationRun,
        status: &str,
        message: &str,
    ) -> Result<(), String> {
        if !matches!(status, "paused" | "waiting_user" | "awaiting_publish") {
            return Err("自动流程状态无效。".into());
        }
        self.with_connection(|connection| {
            connection.execute(&format!("UPDATE automation_runs SET status=?1,error=?2,updated_at={NOW} WHERE id=?3 AND run_id=?4 AND status='running'"),params![status,message,run.id,run.run_id]).map_err(|e|e.to_string())?;
            Ok(())
        })
    }
    pub fn control_automation(&self, id: &str, action: &str) -> Result<AutomationRun, String> {
        self.with_connection(|connection| {
            let run = load(connection,id)?;
            if matches!(run.status.as_str(),"completed"|"cancelled") { return Err("该流程已经结束。".into()); }
            if run.status == "queued" && action != "cancel" { return Err("排队任务会按顺序自动开始，可取消排队。".into()); }
            if run.status == "awaiting_publish" && action != "cancel" { return Err("等待最终发布的流程无需在制作队列恢复，请在发布详情继续处理或停止流程。".into()); }
            if action == "resume" { run.require_current_workflow()?; }
            let status = match action { "pause" => "paused", "resume" if run.status != "running" => "running", "cancel" => "cancelled", _ => return Err("当前流程不支持此操作。".into()) };
            connection.execute(&format!("UPDATE automation_runs SET status=?1,run_id=run_id+1,error='',input_json=CASE WHEN ?1='running' THEN json_set(input_json,'$.modelRetry.enabled',json('true'),'$.imageModelRetry.enabled',json('true')) ELSE input_json END,updated_at={NOW} WHERE id=?2"),params![status,id]).map_err(|e|e.to_string())?;
            load(connection,id)
        })
    }
    pub fn recover_automation(&self) -> Result<(), String> {
        self.with_connection(|connection| recover(connection))
    }
    pub fn automation_ai_result(
        &self,
        id: &str,
    ) -> Result<(String, Option<String>, Option<String>, String), String> {
        self.with_connection(|connection|connection.query_row("SELECT status,version_id,asset_id,COALESCE(error_message,'') FROM ai_tasks WHERE id=?1",[id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(|e|e.to_string()))
    }
    pub fn automation_writing(&self, run: &AutomationRun) -> Result<ai::WritingVersion, String> {
        self.with_connection(|connection| task_version(connection, run.writing_task_id.as_deref()))
    }
    pub fn automation_publish_writing(
        &self,
        run: &AutomationRun,
    ) -> Result<ai::WritingVersion, String> {
        self.with_connection(|connection| {
            task_version(connection, run.content_check_task_id.as_deref())
        })
    }
    fn automation_image_content(&self, run: &AutomationRun) -> Result<WritingContent, String> {
        if run.final_writing_version_id.is_some() {
            self.verify_automation_content(run)?;
            Ok(self.automation_publish_writing(run)?.content)
        } else {
            Ok(self.automation_writing(run)?.content)
        }
    }
    pub fn block_automation_images(&self, run: &AutomationRun) -> Result<(), String> {
        self.with_connection(|c| {
            c.execute("UPDATE automation_runs SET input_json=json_set(input_json,'$.imageModelRetry.enabled',json('false')) WHERE id=?1 AND run_id=?2 AND status='running'", params![run.id,run.run_id]).map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub fn automation_image_matches(
        &self,
        run: &AutomationRun,
        step: &CoverStep,
    ) -> Result<bool, String> {
        let Some(task) = run.child_id(step.image_slot) else {
            return Ok(false);
        };
        let mut expected = step.image_input(run, &self.automation_image_content(run)?)?;
        expected.description = expected.description.trim().into();
        self.with_connection(|c| {
            let (json, version): (String, String) = c
                .query_row(
                    "SELECT input_json,prompt_version FROM ai_tasks WHERE id=?1",
                    [task],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|e| e.to_string())?;
            let actual: ImageGenerationInput =
                serde_json::from_str(&json).map_err(|e| e.to_string())?;
            // A fallback model must not invalidate successful images from the earlier model.
            expected.provider_id.clone_from(&actual.provider_id);
            let prompt = expected.cover_prompt_version();
            Ok(expected == actual && version == prompt)
        })
    }

    pub fn next_automation_image(
        &self,
        run: &AutomationRun,
    ) -> Result<Option<(String, &'static CoverStep)>, String> {
        let current = self.automation_run(&run.id)?;
        if current.status != "running" || current.run_id != run.run_id {
            return Ok(None);
        }
        if !matches!(
            current.stage.as_str(),
            "audio" | "transcript" | "content_check"
        ) && cover_step(&current.stage).is_none()
        {
            return Ok(None);
        }
        if !matches!(
            current.audio_status.as_deref(),
            Some("generating" | "downloading" | "importing" | "succeeded")
        ) {
            return Ok(None);
        }
        self.verify_automation_input(&current)?;
        let content = self.automation_image_content(&current)?;
        for step in &COVER_STEPS {
            if current.child_id(step.cover_slot).is_some() {
                continue;
            }
            let previous = current.child_id(step.image_slot);
            if let Some(id) = previous {
                if self.automation_image_matches(&current, step)? {
                    if self.automation_ai_result(id)?.0 == "succeeded" {
                        continue;
                    }
                    return Ok(current
                        .input
                        .image_model_retry
                        .enabled
                        .then(|| (id.into(), step)));
                }
            }
            let input = step.image_input(&current, &content)?;
            let id = match previous {
                Some(previous) => self.replace_bound_cover_generation(
                    input,
                    &current.binding(step.image_slot),
                    previous,
                )?,
                None => {
                    self.start_bound_cover_generation(input, &current.binding(step.image_slot))?
                }
            };
            // New content starts a new bounded image retry cycle; text retries are independent.
            self.with_connection(|c| {
                c.execute("UPDATE automation_runs SET input_json=json_set(input_json,'$.imageModelRetry',json(?1)) WHERE id=?2 AND run_id=?3 AND status='running'", params![serde_json::to_string(&enabled_retry()).map_err(|e| e.to_string())?, current.id, current.run_id]).map_err(|e| e.to_string())?;
                Ok(())
            })?;
            return Ok(Some((id, step)));
        }
        Ok(None)
    }
    pub fn start_automation_generation(&self, run: &AutomationRun) -> Result<String, String> {
        run.require_current_workflow()?;
        if run.stage != "writing" {
            return Err("流程不在前置创作阶段。".into());
        }
        self.start_bound_generation(
            ai::GenerationInput {
                cover_template_id: run.input.cover_layout_version.map(|_| BLUE_GOLD.into()),
                chapter_id: run.chapter_id.clone(),
                source_snapshot: run.input.chapter_source.clone(),

                project_id: run.project_id.clone(),
                provider_id: run.input.selection.text_provider_id.clone(),
                revision: None,
            },
            Some(&run.binding(Slot::Writing)),
        )
    }
    pub fn create_content_check_task(&self, run: &AutomationRun) -> Result<String, String> {
        run.require_current_workflow()?;
        self.with_connection(|connection| {
            let tx = connection.transaction().map_err(|e|e.to_string())?;
            let current = load(&tx,&run.id)?;
            if current.stage != "content_check" { return Err("流程不在内容校核阶段。".into()); }
            let (video, version) = content_video(&tx,&current)?;
            let transcript = crate::video::to_srt(&video.plan.cues);
            if transcript.chars().count() > 80_000 { return Err("完整字幕超过8万字，已保留原稿和音频，请处理后再继续。".into()); }
            let mut user = serde_json::json!({"bookTitle":run.input.title,"author":run.input.author,"chapterSource":run.input.chapter_source,"sourceVersionId":version.id,"currentContent":version.content,"audioJobId":current.audio_job_id,"audioAssetId":video.audio_asset_id,"videoJobId":video.id,"transcript":transcript,"transcriptSha256":content_digest(&video.plan)?});
            if current.input.cover_layout_version.is_some() { user["coverLayout"] = blue_gold().clone(); }
            let id = new_id(&tx)?;
            tx.execute(&format!("INSERT INTO ai_tasks(id,project_id,kind,provider_id,model_name,prompt_version,status,input_json,created_at,chapter_id) VALUES(?1,?2,'content_check',?3,?4,?5,'pending',?6,{NOW},?7)"),params![id,run.project_id,run.input.selection.text_provider_id,run.input.text_provider.model_name,current.content_check_prompt().0,user.to_string(),run.chapter_id]).map_err(|e|e.to_string())?;
            bind(&tx,&run.binding(Slot::ContentCheck),&run.project_id,&id)?;
            tx.commit().map_err(|e|e.to_string())?;
            Ok(id)
        })
    }
    pub fn verify_automation_content(&self, run: &AutomationRun) -> Result<(), String> {
        self.with_connection(|c| {
            let current = load(c, &run.id)?;
            verify_content(c, &current)?;
            task_version(c, current.content_check_task_id.as_deref())?;
            Ok(())
        })
    }
    pub fn prepare_automation_render(&self, run: &AutomationRun) -> Result<(), String> {
        self.verify_automation_content(run)?;
        for step in COVER_STEPS {
            self.verify_cover_export(
                &run.project_id,
                run.child_id(step.cover_slot)
                    .ok_or("三尺寸封面尚未全部导出。")?,
            )?;
        }
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            let current=load(&tx,&run.id)?;
            let mut video=verify_content(&tx,&current)?;
            if current.input.selection.video_mode == "static" {
                if video.status != "draft" || video.stage != "transcript_ready" {
                    return Err("背景图文视频的字幕尚未准备完成。".into());
                }
                let (asset_id, json): (String, String) = tx.query_row(
                    "SELECT t.asset_id, v.config_json FROM ai_tasks t JOIN cover_versions v
                     ON v.project_id=t.project_id AND v.chapter_id IS t.chapter_id
                     AND json_extract(v.config_json,'$.backgroundAssetId')=t.asset_id
                     WHERE t.id=?1 AND t.project_id=?2 AND t.status='succeeded' AND v.id=?3",
                    params![current.widescreen_task_id, current.project_id, current.widescreen_cover_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                ).map_err(|_| "16:9 背景图片尚未生成成功。")?;
                let cover: CoverConfig = serde_json::from_str(&json).map_err(|e| e.to_string())?;
                let mut config = crate::video::StaticVideoConfig {
                    cover_text: cover.video_text(current.input.title.clone()),
                    background: crate::video::StaticBackground { asset_id, sha256: String::new(), fit: "cover".into() },
                    subtitle: current.input.selection.video_subtitle.clone(),
                };
                super::video::freeze_static_background(&tx, &current.project_id, current.chapter_id.as_deref(), &mut config)?;
                video.plan.mode = "static".into();
                video.plan.static_config = Some(config);
                video.plan.scenes.clear();
                video.plan.image_provider_id = None;
                video.status = "awaiting_confirmation".into();
                tx.execute(&format!("UPDATE video_jobs SET plan_json=?1,status='awaiting_confirmation',stage='layout_ready',editor_draft_json=NULL,updated_at={NOW} WHERE id=?2"),
                    params![serde_json::to_string(&video.plan).map_err(|e| e.to_string())?, video.id]).map_err(|e| e.to_string())?;
            }
            crate::video::VideoWork::Render.window(&video.plan)?;
            if video.status != "awaiting_confirmation" { return Err("视频画面尚未准备完成。".into()); }
            let count=tx.execute(&format!("UPDATE automation_runs SET render_plan_sha256=?1,stage='render',updated_at={NOW} WHERE id=?2 AND run_id=?3 AND status='running' AND stage='storyboard'"),params![plan_digest(&video.plan)?,run.id,run.run_id]).map_err(|e|e.to_string())?;
            if count!=1 { return Err("流程已变化，未开始渲染。".into()); }
            tx.commit().map_err(|e| e.to_string())
        })
    }
    pub fn verify_automation_video(&self, run: &AutomationRun) -> Result<(), String> {
        self.with_connection(|c| {
            let current = load(c, &run.id)?;
            let video = verify_content(c, &current)?;
            task_version(c, current.content_check_task_id.as_deref())?;
            if current.render_plan_sha256.as_deref() != Some(plan_digest(&video.plan)?.as_str()) {
                return Err("分镜与本次渲染快照不一致，请停止流程后重新准备成片。".into());
            }
            Ok(())
        })
    }
    pub fn prepare_content_check_task(&self, id: &str) -> Result<String, String> {
        self.with_connection(|c| {
            let run_id:String=c.query_row("SELECT id FROM automation_runs WHERE content_check_task_id=?1",[id],|row|row.get(0)).map_err(|e|e.to_string())?;
            let run=load(c,&run_id)?;
            if run.status!="running" { return Err("自动流程已暂停，校核尚未发送。".into()); }
            verify_content(c,&run)?;
            let input=c.query_row("SELECT input_json FROM ai_tasks WHERE id=?1 AND kind='content_check' AND status='pending'",[id],|row|row.get(0)).map_err(|_|"内容校核已执行，不能重复请求。")?;
            c.execute("UPDATE ai_tasks SET status='running',prompt_version=?2 WHERE id=?1",params![id,run.content_check_prompt().0]).map_err(|e|e.to_string())?;
            Ok(input)
        })
    }
    pub fn finish_content_check_task(&self, id: &str, raw: &str) -> Result<(), String> {
        self.with_connection(|connection| {
            let tx=connection.transaction().map_err(|e|e.to_string())?;
            let run_id:String=tx.query_row("SELECT id FROM automation_runs WHERE content_check_task_id=?1 AND status NOT IN ('cancelled','completed')",[id],|row|row.get(0)).map_err(|_|"流程已结束，校核结果未采用。")?;
            let run=load(&tx,&run_id)?;
            verify_content(&tx,&run)?;
            let (model,input):(String,String)=tx.query_row("SELECT model_name,input_json FROM ai_tasks WHERE id=?1 AND kind='content_check' AND status='running'",[id],|row|Ok((row.get(0)?,row.get(1)?))).map_err(|_|"校核任务已取消或结束。")?;
            let input:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
            let base=ai::version(&tx,input["sourceVersionId"].as_str().ok_or("缺少创作版本。")?)?;
            let content=crate::ai::content_check::apply(raw,&base.content,&run.input.title)?;
            let prompt_version = run.content_check_prompt().0;
            let version = if content == base.content { base.id } else {
                ai::append(&tx,&ai::SaveWritingInput {
        chapter_id: run.chapter_id.clone(),
 project_id:run.project_id,kind:"publishing".into(),content,based_on:Some(base.id),is_confirmed:false },"ai",&model,prompt_version, None)?.id
            };
            tx.execute(&format!("UPDATE ai_tasks SET status='succeeded',version_id=?1,preview_json=?2,completed_at={NOW} WHERE id=?3"),params![version,raw,id]).map_err(|e|e.to_string())?;
            tx.commit().map_err(|e|e.to_string())
        })
    }
    pub fn automation_cover_config(&self, run: &AutomationRun) -> Result<CoverConfig, String> {
        let step = cover_step(&run.stage)
            .filter(|step| step.cover_stage == run.stage)
            .ok_or("流程不在封面导出阶段。")?;
        self.verify_automation_content(run)?;
        let task_id = run.child_id(step.image_slot);
        let (status, _, asset, _) =
            self.automation_ai_result(task_id.ok_or("背景任务尚未创建。")?)?;
        if status != "succeeded" {
            return Err("背景尚未生成成功。".into());
        }
        let content = self.automation_publish_writing(run)?.content;
        let background_prompt = step.prompt(&content)?.to_owned();
        let WritingContent::Publishing {
            cover_title,
            cover_subtitle,
            cover_design,
            ..
        } = content
        else {
            return Err("文案类型无效。".into());
        };
        let design = cover_design.ok_or("缺少封面排版配置。")?;
        let mut config = CoverConfig {
            book_label: run
                .input
                .cover_layout_version
                .map(|_| run.input.title.clone()),
            footer: run.input.selection.cover_footer.clone(),
            layout_version: run.input.cover_layout_version,
            text_mode: run.input.selection.cover_text_mode.clone(),
            schema_version: 1,
            template_id: "spotlight".into(),
            width: step.width,
            height: step.height,
            title: cover_title,
            subtitle: cover_subtitle,
            brand: COVER_BRAND.into(),
            font_family: "sans".into(),
            title_size: design.title_size,
            subtitle_size: design.subtitle_size,
            align: "center".into(),
            position: "center".into(),
            background_color: design.background_color,
            text_color: design.text_color,
            subtitle_color: Some(design.subtitle_color),
            accent_color: design.accent_color,
            background_asset_id: Some(asset.ok_or("背景素材缺失。")?),
            overlay_opacity: design.overlay_opacity,
            background_x: 0.5,
            background_y: 0.5,
            background_zoom: 1.0,
            background_prompt,
        };
        if let Some(template) = &run.input.selection.cover_template_id {
            config.apply_template(template)?;
        }
        Ok(config)
    }
}

fn content_video(
    c: &Connection,
    run: &AutomationRun,
) -> Result<(super::video::VideoJob, ai::WritingVersion), String> {
    let video = super::video::get(c, run.video_job_id.as_deref().ok_or("缺少视频任务。")?)?;
    let audio = super::audio::job(c, run.audio_job_id.as_deref().ok_or("缺少音频任务。")?)?;
    let base = task_version(c, run.writing_task_id.as_deref())?;
    let WritingContent::Publishing { audio_prompt, .. } = &base.content else {
        return Err("前置创作版本类型无效。".into());
    };
    let actual_prompt: String = c
        .query_row(
            "SELECT json_extract(input_json,'$.prompt') FROM audio_jobs WHERE id=?1",
            [&audio.id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if audio.writing_version_id.as_deref() != Some(base.id.as_str())
        || &actual_prompt != audio_prompt
    {
        return Err("实际音频指导与前置方案不一致，请检查原音频任务。".into());
    }
    crate::video::validate_cues(&video.plan.cues, video.plan.duration)?;
    if video.project_id != run.project_id
        || audio.project_id != run.project_id
        || audio.status != "succeeded"
        || video.audio_asset_id.is_none()
        || video.audio_asset_id != audio.asset_id
        || video.plan.audio_sha256.is_empty()
        || Some(&video.plan.audio_sha256) != audio.output_sha256.as_ref()
        || video
            .plan
            .subtitle_review
            .as_ref()
            .is_none_or(|r| r.completed != video.plan.cues.len())
    {
        return Err("实际音频与完整校对字幕尚未通过检查，已有成果保留。".into());
    }
    Ok((video, base))
}
fn verify_content(c: &Connection, run: &AutomationRun) -> Result<super::video::VideoJob, String> {
    let (video, base) = content_video(c, run)?;
    let json: String = c
        .query_row(
            "SELECT input_json FROM ai_tasks WHERE id=?1",
            [run.content_check_task_id
                .as_deref()
                .ok_or("缺少内容校核任务。")?],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let input: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if input["transcriptSha256"].as_str() != Some(content_digest(&video.plan)?.as_str())
        || input["sourceVersionId"].as_str() != Some(base.id.as_str())
        || input["audioJobId"].as_str() != run.audio_job_id.as_deref()
        || input["audioAssetId"].as_str() != video.audio_asset_id.as_deref()
        || input["videoJobId"].as_str() != Some(video.id.as_str())
    {
        return Err("音频、字幕或来源版本在校核后变化，请停止流程并重新准备对应材料。".into());
    }
    Ok(video)
}
fn content_digest(plan: &crate::video::VideoPlan) -> Result<String, String> {
    let input = serde_json::json!({"audioSha256":plan.audio_sha256,"duration":plan.duration,"cues":plan.cues});
    Ok(
        Sha256::digest(serde_json::to_vec(&input).map_err(|e| e.to_string())?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

fn plan_digest(plan: &crate::video::VideoPlan) -> Result<String, String> {
    Ok(
        Sha256::digest(serde_json::to_vec(plan).map_err(|e| e.to_string())?)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

pub(super) fn next_schedule(connection: &Connection, now: &str) -> Result<String, String> {
    connection.query_row("SELECT strftime('%Y-%m-%dT01:11:00+08:00',?1,'+8 hours',CASE WHEN time(?1,'+8 hours') > '23:11:00' THEN '+2 days' ELSE '+1 day' END)",[now],|row|row.get(0)).map_err(|e|e.to_string())
}

fn next_day_schedule(connection: &Connection, value: &str) -> Result<String, String> {
    let next_day: String = connection
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00',?1,'+8 hours','+1 day')",
            [value],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    ensure_schedule_lead_time(connection, &next_day)
}

pub(super) fn ensure_schedule_lead_time(
    connection: &Connection,
    value: &str,
) -> Result<String, String> {
    connection
        .query_row(
            "WITH base(value) AS (
                 SELECT CASE
                     WHEN unixepoch(?1) - unixepoch('now') >= 7200 THEN ?1
                     ELSE strftime('%Y-%m-%d', 'now', '+8 hours') || 'T' || strftime('%H:%M', ?1, '+8 hours') || ':00+08:00'
                 END
             ),
             candidates(value) AS (
                 SELECT value FROM base
                 UNION ALL
                 SELECT strftime('%Y-%m-%dT%H:%M:00+08:00', value, '+8 hours', '+1 day')
                 FROM candidates WHERE unixepoch(value) - unixepoch('now') < 7200
             )
             SELECT value FROM candidates WHERE unixepoch(value) - unixepoch('now') >= 7200 LIMIT 1",
            [value],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_schedule_uses_beijing_across_day_month_year_boundaries() {
        let connection = Connection::open_in_memory().unwrap();
        for (now, expected) in [
            ("2026-11-07T00:30:00+08:00", "2026-11-08T01:11:00+08:00"),
            ("2026-11-07T01:11:00+08:00", "2026-11-08T01:11:00+08:00"),
            ("2026-11-07T10:00:00+08:00", "2026-11-08T01:11:00+08:00"),
            ("2026-12-31T18:00:00Z", "2027-01-02T01:11:00+08:00"),
            ("2026-11-30T17:10:00Z", "2026-12-02T01:11:00+08:00"),
        ] {
            assert_eq!(next_schedule(&connection, now).unwrap(), expected);
        }
        let next: String = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00','2026-12-14T01:11:00+08:00','+8 hours','+1 day')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(next, "2026-12-15T01:11:00+08:00");
    }

    #[test]
    fn selected_schedule_moves_forward_by_days_until_two_hour_lead_time_is_met() {
        let connection = Connection::open_in_memory().unwrap();
        let soon: String = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00','now','+8 hours','+1 hour')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let adjusted = ensure_schedule_lead_time(&connection, &soon).unwrap();
        let expected: String = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00',?1,'+8 hours','+1 day')",
                [&soon],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(adjusted, expected);
    }
}
