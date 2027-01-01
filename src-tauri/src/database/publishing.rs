use super::{
    assets::open_path,
    covers::CoverConfig,
    projects::{create_named_directory, get, new_id, NOW},
    Database,
};
use crate::media;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const PORTAL: &str = "https://creator.douyin.com/";
const MAX_IMAGE_BYTES: u64 = 15 * 1024 * 1024;

pub(super) fn normalize_collection_name(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 200 {
        return Err("请填写1—200字的合集完整名称，或选择不加入合集。".into());
    }
    Ok(value.into())
}

pub(super) fn validate_tags(tags: &str) -> Result<(), String> {
    for tag in tags.split_whitespace() {
        let valid = tag.strip_prefix('#').is_some_and(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|character| character.is_alphanumeric() || character == '_')
        });
        if !valid {
            return Err(format!(
                "发布标签「{tag}」格式无效：请使用空格分隔的 #标签，且仅包含中英文、数字或下划线。"
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublishInput {
    #[serde(default = "default_platform", skip_serializing_if = "is_douyin")]
    pub platform: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    #[serde(default)]
    pub writing_version_id: Option<String>,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub tags: String,
    pub video_asset_id: Option<String>,
    #[serde(default)]
    pub audio_asset_id: Option<String>,
    pub landscape_cover_id: Option<String>,
    pub portrait_cover_id: Option<String>,
    pub title_confirmed: bool,
    pub covers_confirmed: bool,
    #[serde(default = "default_allow_download")]
    pub allow_download: bool,
    #[serde(default = "default_allow_download", skip_serializing_if = "is_true")]
    pub kuaishou_allow_duet: bool,
    #[serde(default = "default_allow_download", skip_serializing_if = "is_true")]
    pub kuaishou_show_nearby: bool,
    #[serde(default)]
    pub scheduled_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kuaishou_collection: Option<String>,
    #[serde(default = "default_visibility", skip_serializing_if = "is_public")]
    pub visibility: String,
}

fn is_douyin(value: &str) -> bool {
    value == "douyin"
}

fn is_public(value: &str) -> bool {
    value == "public"
}

fn default_platform() -> String {
    "douyin".into()
}

fn default_visibility() -> String {
    "public".into()
}

fn default_allow_download() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KuaishouPublishPreset {
    pub visibility: String,
    pub allow_download: bool,
    pub kuaishou_allow_duet: bool,
    pub kuaishou_show_nearby: bool,
    #[serde(default)]
    pub kuaishou_collection: Option<String>,
    pub publish_mode: String,
    #[serde(default)]
    pub scheduled_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KuaishouPublishDefaults {
    pub preset: Option<KuaishouPublishPreset>,
    pub last_scheduled_at: Option<String>,
}

fn validate_hh_mm(value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    let valid = bytes.len() == 5
        && bytes[2] == b':'
        && bytes[..2].iter().all(u8::is_ascii_digit)
        && bytes[3..].iter().all(u8::is_ascii_digit)
        && value[..2].parse::<u32>().is_ok_and(|h| h <= 23)
        && value[3..].parse::<u32>().is_ok_and(|m| m <= 59);
    if !valid {
        return Err("默认定时发布时间格式无效，请使用 HH:mm。".into());
    }
    Ok(())
}

pub(super) fn validate_schedule(
    c: &Connection,
    scheduled_at: Option<&str>,
    require_future: bool,
    platform: &str,
) -> Result<(), String> {
    let Some(value) = scheduled_at else {
        return Ok(());
    };
    let (canonical, seconds, exceeds_max_date): (Option<String>, Option<i64>, Option<bool>) = c
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00',?1,'+8 hours'),
                    unixepoch(?1)-unixepoch('now'),
                    date(?1,'+8 hours') > date('now','+8 hours','+12 days')",
            [value],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| e.to_string())?;
    if canonical.as_deref() != Some(value) || seconds.is_none() {
        return Err("请选择有效的定时发布时间（北京时间，精确到分钟）。".into());
    }
    if require_future {
        if let Some(seconds) = seconds {
            if platform == "kuaishou" {
                if seconds < 60 * 60 {
                    return Err("快手定时发布时间至少需要在当前时间 1 小时后。".into());
                }
                if exceeds_max_date == Some(true) {
                    return Err("快手定时发布日期不能超过今天起 12 天内，请调整日期。".into());
                }
            } else if seconds < 2 * 60 * 60 {
                return Err("定时发布时间至少需要在当前时间两小时后。".into());
            }
        }
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckItem {
    pub key: &'static str,
    pub label: &'static str,
    pub passed: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublishRecordInput {
    pub confirmed: bool,
    pub published_at: String,
    pub post_url: String,
    pub notes: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishRecord {
    pub published_at: String,
    pub post_url: String,
    pub notes: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishTask {
    pub id: String,
    #[serde(flatten)]
    pub input: PublishInput,
    pub status: String,
    pub task_directory: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub checklist: Vec<CheckItem>,
    pub record: Option<PublishRecord>,
    pub douyin_collection: Option<CollectionChoice>,
    pub douyin_submission: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_check_warnings: Vec<String>,
}

/// Online classification is independent of the immutable media package.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CollectionChoice {
    pub account_id: Option<String>,
    pub account_name: String,
    pub id: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishQueueItem {
    pub project_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_title: Option<String>,
    #[serde(flatten)]
    pub task: PublishTask,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedItem {
    pub id: String,
    pub project_id: String,
    pub project_title: String,
    pub chapter_id: Option<String>,
    pub chapter_title: Option<String>,
    pub platform: String,
    pub title: String,
    pub record: PublishRecord,
}

#[derive(Serialize)]
pub struct PublishHistory {
    pub items: Vec<PublishedItem>,
    pub total: i64,
    pub matched: i64,
}

/// A validated, saved task. Callers cannot supply arbitrary upload paths or text.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublishSnapshot {
    pub task_id: String,
    pub project_title: String,
    pub task_directory: String,
    pub input: PublishInput,
    pub video: String,
    pub landscape: String,
    pub portrait: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct FileReference {
    path: String,
    size: u64,
    modified: u64,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    task_id: String,
    platform: String,
    input: PublishInput,
    video: FileReference,
    #[serde(default)]
    audio: Option<FileReference>,
    landscape: Option<FileReference>,
    portrait: Option<FileReference>,
}

fn reference(path: &str) -> Result<FileReference, String> {
    let metadata = fs::metadata(path).map_err(|_| "素材文件缺失或无法读取，请重新定位。")?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err("素材必须是非空文件。".into());
    }
    let modified = metadata
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis() as u64;
    Ok(FileReference {
        path: path.into(),
        size: metadata.len(),
        modified,
    })
}

fn video_path(c: &Connection, input: &PublishInput) -> Result<String, String> {
    c.query_row(
        "SELECT file_path FROM assets WHERE id=?1 AND project_id=?2 AND asset_type='video' AND chapter_id IS ?3",
        params![input.video_asset_id, input.project_id,input.chapter_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "请选择本书剪映导出的最终成片。".into())
}

fn audio_path(c: &Connection, input: &PublishInput) -> Result<String, String> {
    c.query_row(
        "SELECT file_path FROM assets WHERE id=?1 AND project_id=?2 AND asset_type='audio' AND chapter_id IS ?3",
        params![input.audio_asset_id, input.project_id,input.chapter_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "请选择本书的音频成品。".into())
}

fn final_video_ready(c: &Connection, input: &PublishInput) -> bool {
    video_path(c, input)
        .and_then(|path| media::inspect(Path::new(&path)))
        .is_ok_and(|metadata| {
            metadata.duration_seconds > 0.0
                && metadata.width > 0
                && metadata.height > 0
                && metadata.has_audio
        })
}

fn cover_path(
    c: &Connection,
    project_id: &str,
    id: &Option<String>,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let (json, path): (String, Option<String>) = c
        .query_row(
            "SELECT config_json,exported_path FROM cover_versions WHERE id=?1 AND project_id=?2",
            params![id, project_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "请选择本书已导出的封面。")?;
    let config: CoverConfig = serde_json::from_str(&json).map_err(|_| "封面配置无法读取。")?;
    if (config.width, config.height) != (width, height) {
        return Err("封面比例不匹配，请分别选择 4:3 和 3:4 封面。".into());
    }
    path.ok_or_else(|| "封面尚未导出，请先在封面工坊导出两张图片。".into())
}

fn cover_in_scope(
    c: &Connection,
    project: &str,
    id: &Option<String>,
    chapter: Option<&str>,
) -> bool {
    id.as_ref().is_some_and(|id| c.query_row("SELECT EXISTS(SELECT 1 FROM cover_versions WHERE id=?1 AND project_id=?2 AND chapter_id IS ?3)",params![id,project,chapter],|row| row.get::<_,bool>(0)).unwrap_or(false))
}

fn load(c: &Connection, id: &str) -> Result<PublishTask, String> {
    let mut task = c.query_row("SELECT id,project_id,title,description,tags,video_asset_id,audio_asset_id,landscape_cover_id,portrait_cover_id,title_confirmed,covers_confirmed,status,task_directory,created_at,updated_at,writing_version_id,allow_download,scheduled_at,chapter_id,platform,visibility,kuaishou_collection,kuaishou_allow_duet,kuaishou_show_nearby,(SELECT douyin_submission FROM automation_runs WHERE publish_task_id=?1) FROM publish_tasks WHERE id=?1", [id], |r| Ok(PublishTask {
        id: r.get(0)?, input: PublishInput { chapter_id:r.get(18)?, platform:r.get(19)?, visibility:r.get(20)?, project_id:r.get(1)?, title:r.get(2)?, description:r.get(3)?, tags:r.get(4)?, video_asset_id:r.get(5)?, audio_asset_id:r.get(6)?, landscape_cover_id:r.get(7)?, portrait_cover_id:r.get(8)?, title_confirmed:r.get(9)?, covers_confirmed:r.get(10)?, writing_version_id:r.get(15)?, allow_download:r.get(16)?, kuaishou_allow_duet:r.get(22)?, kuaishou_show_nearby:r.get(23)?, scheduled_at:r.get(17)?, kuaishou_collection:r.get(21)? }, status:r.get(11)?, task_directory:r.get(12)?, created_at:r.get(13)?, updated_at:r.get(14)?, checklist:Vec::new(), record:None, douyin_collection:None, douyin_submission:r.get(24)?, content_check_warnings:Vec::new()
    })).optional().map_err(|e| e.to_string())?.ok_or("发布任务不存在。")?;
    let warnings_json: Option<String> = c
        .query_row(
            "SELECT json_extract(t.preview_json,'$.warnings')
             FROM automation_runs r
             JOIN ai_tasks t ON t.id=r.content_check_task_id AND t.status='succeeded'
             WHERE r.publish_task_id=?1
             ORDER BY r.rowid DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    if let Some(json) = warnings_json {
        task.content_check_warnings = serde_json::from_str(&json).unwrap_or_default();
    }
    task.douyin_collection = c
        .query_row(
            "SELECT douyin_collection FROM publish_tasks WHERE id=?1",
            [id],
            |r| r.get::<_, Option<String>>(0),
        )
        .map_err(|e| e.to_string())?
        .map(|json| serde_json::from_str(&json).map_err(|_| "合集设置无法读取。".to_string()))
        .transpose()?;
    task.record = c
        .query_row(
            "SELECT published_at,post_url,notes FROM publish_records WHERE publish_task_id=?1",
            [id],
            |r| {
                Ok(PublishRecord {
                    published_at: r.get(0)?,
                    post_url: r.get(1)?,
                    notes: r.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(task)
}

fn cover_reference(
    c: &Connection,
    input: &PublishInput,
    id: &Option<String>,
    width: u32,
    height: u32,
) -> Result<Option<FileReference>, String> {
    if input.platform == "kuaishou" && id.is_none() {
        return Ok(None);
    }
    let path = cover_path(c, &input.project_id, id, width, height)?;
    reference(&path).map(Some)
}

fn manifest(c: &Connection, task: &PublishTask) -> Result<Manifest, String> {
    let i = &task.input;
    Ok(Manifest {
        schema_version: 2,
        task_id: task.id.clone(),
        platform: task.input.platform.clone(),
        input: i.clone(),
        video: reference(&video_path(c, i)?)?,
        audio: i
            .audio_asset_id
            .as_ref()
            .map(|_| audio_path(c, i).and_then(|path| reference(&path)))
            .transpose()?,
        landscape: cover_reference(c, i, &i.landscape_cover_id, 1440, 1080)?,
        portrait: cover_reference(c, i, &i.portrait_cover_id, 1080, 1440)?,
    })
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("文件超过允许大小。".into());
    }
    Ok(bytes)
}

fn cover_bytes(path: &Path, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let bytes = read_limited(path, MAX_IMAGE_BYTES)?;
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "封面 PNG 损坏或尺寸不正确，请重新导出。")?;
    if (decoded.width(), decoded.height()) != (width, height) {
        return Err("封面 PNG 尺寸不正确。".into());
    }
    Ok(bytes)
}

fn text_files(m: &Manifest) -> Vec<(&'static str, String)> {
    let mut files = vec![
        ("title.txt", m.input.title.clone()),
        ("description.txt", m.input.description.clone()),
        ("tags.txt", m.input.tags.clone()),
        ("video-path.txt", m.video.path.clone()),
        (
            "README.txt",
            if m.platform == "douyin" {
                format!("书引 AI · 抖音发布准备\n\n1. 在 {PORTAL} 登录自己的账号。\n2. 从 video-path.txt 的原路径选择视频上传；任务包未复制视频。\n3. 分别上传 cover-landscape.png（4:3）和 cover-portrait.png（3:4）。\n4. 复制 title.txt、description.txt 与可选 tags.txt，检查预览后手动发布。\n5. 发布成功后回到书引 AI，确认并记录作品链接。\n\n音频仅作制作记录，不上传抖音；请保留音频和视频源文件。此任务包不代表已发布。\n")
            } else {
                "书引 AI · 快手发布准备\n\n1. 在 https://cp.kuaishou.com/ 扫码登录，并核对右上角账号昵称。\n2. 进入内容发布，选择 video-path.txt 的视频原路径，等待上传与转码完成。\n3. 复制 description.txt 与 tags.txt，选择相关话题；上传任务包封面或选择清晰的视频画面。\n4. 按 publish-settings.txt 核对发布时间、可见范围，根据实际作品填写原创、AI 生成等声明，亲自提交。\n5. 到内容管理/作品管理回查。审核中或定时等待中不记录已发布，不重复上传；确认状态正常后回到书引 AI 填写作品链接和实际发布时间。\n\n任务包不代表已发布；视频只记录原路径，音频仅作制作记录。\n".into()
            },
        ),
    ];
    // Default settings keep existing packages valid; customized tasks include a manual checklist.
    if m.platform == "douyin" && (!m.input.allow_download || m.input.scheduled_at.is_some()) {
        files.push(("publish-settings.txt", format!("允许保存视频：{}\n发布时间：{}\n\n请在官方页面核对并亲自提交。提交定时发布后，作品实际发布时再回到书引 AI 记录成功。\n",
            if m.input.allow_download { "允许" } else { "不允许" },
            m.input.scheduled_at.as_deref().map(|s| format!("{}（北京时间）", s.replace('T', " "))).unwrap_or_else(|| "立即发布".into()))));
    }
    if m.platform == "kuaishou" {
        let collection_line = m
            .input
            .kuaishou_collection
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| format!("加入合集：{name}\n"))
            .unwrap_or_default();
        let interaction_line = if !m.input.allow_download
            || !m.input.kuaishou_allow_duet
            || !m.input.kuaishou_show_nearby
        {
            format!(
                "互动设置：{}拍同框 / {}下载 / {}同城页\n",
                if m.input.kuaishou_allow_duet {
                    "允许"
                } else {
                    "禁止"
                },
                if m.input.allow_download {
                    "允许"
                } else {
                    "禁止"
                },
                if m.input.kuaishou_show_nearby {
                    "展示"
                } else {
                    "不展示"
                },
            )
        } else {
            String::new()
        };
        files.push(("publish-settings.txt", format!("话题：{}\n发布时间：{}\n可见范围：{}\n{collection_line}{interaction_line}\n请在快手页面手动设置并核对。提交后到作品管理回查；审核中或定时等待中不记录已发布。\n",
            m.input.tags,
            m.input.scheduled_at.as_deref().unwrap_or("立即发布"),
            match m.input.visibility.as_str() { "friends" => "好友可见", "private" => "私密", _ => "公开" })));
    }
    files
}

fn package_valid(c: &Connection, task: &PublishTask) -> bool {
    let Some(directory) = task.task_directory.as_deref() else {
        return false;
    };
    let Ok(current) = manifest(c, task) else {
        return false;
    };
    let directory = Path::new(directory);
    let Ok(bytes) = read_limited(&directory.join("manifest.json"), 64 * 1024) else {
        return false;
    };
    let Ok(saved) = serde_json::from_slice::<Manifest>(&bytes) else {
        return false;
    };
    if saved != current {
        return false;
    }
    text_files(&current).iter().all(|(name, text)| {
        read_limited(&directory.join(name), 64 * 1024).is_ok_and(|bytes| bytes == text.as_bytes())
    }) && [
        ("cover-landscape.png", &current.landscape),
        ("cover-portrait.png", &current.portrait),
    ]
    .iter()
    .all(|(name, source)| {
        let Some(source) = source else { return true };
        // Covers are bounded small files; matching size alone cannot detect a damaged copy.
        let Ok(original) = read_limited(Path::new(&source.path), MAX_IMAGE_BYTES) else {
            return false;
        };
        read_limited(&directory.join(name), MAX_IMAGE_BYTES).is_ok_and(|copy| copy == original)
    })
}

// Called only for a newly copied restore directory, never for original task packages.
pub(super) fn rebase_package(c: &Connection, id: &str) -> Result<(), String> {
    let task = load(c, id)?;
    let directory = Path::new(task.task_directory.as_deref().ok_or("任务包位置缺失。")?);
    let mut m: Manifest =
        serde_json::from_slice(&read_limited(&directory.join("manifest.json"), 64 * 1024)?)
            .map_err(|e| e.to_string())?;
    m.input = task.input.clone();
    m.task_id = task.id.clone();
    let video = video_path(c, &m.input)?;
    m.video = reference(&video).unwrap_or(FileReference {
        path: video,
        size: m.video.size,
        modified: m.video.modified,
    });
    m.audio = if m.input.audio_asset_id.is_some() {
        Some(reference(&audio_path(c, &m.input)?)?)
    } else {
        None
    };
    m.landscape = cover_reference(c, &m.input, &m.input.landscape_cover_id, 1440, 1080)?;
    m.portrait = cover_reference(c, &m.input, &m.input.portrait_cover_id, 1080, 1440)?;
    for (name, text) in text_files(&m) {
        fs::write(directory.join(name), text).map_err(|e| e.to_string())?;
    }
    fs::write(
        directory.join("manifest.json"),
        serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    checked(c, id).map(|_| ())
}

fn checked(c: &Connection, id: &str) -> Result<PublishTask, String> {
    let mut task = load(c, id)?;
    let i = &task.input;
    let kuaishou = i.platform == "kuaishou";
    let policy = !kuaishou && super::automation::policy_matches(c, id, i)?;
    task.checklist = [
        (
            "title",
            if kuaishou {
                "已核对作品描述"
            } else if policy {
                "标题已通过自动流程校验"
            } else {
                "已填写并确认发布标题"
            },
            (kuaishou || !i.title.trim().is_empty()) && (i.title_confirmed || policy),
        ),
        (
            "description",
            "已填写发布内容",
            !i.description.trim().is_empty(),
        ),
        (
            "audio",
            "音频成品已导入且文件可用",
            audio_path(c, i).and_then(|p| reference(&p)).is_ok(),
        ),
        ("video", "最终成片含音轨且文件可用", final_video_ready(c, i)),
        (
            "landscape",
            "横版 4:3 封面已导出且可用",
            cover_path(c, &i.project_id, &i.landscape_cover_id, 1440, 1080)
                .and_then(|p| reference(&p))
                .is_ok()
                && cover_in_scope(
                    c,
                    &i.project_id,
                    &i.landscape_cover_id,
                    i.chapter_id.as_deref(),
                ),
        ),
        (
            "portrait",
            "竖版 3:4 封面已导出且可用",
            cover_path(c, &i.project_id, &i.portrait_cover_id, 1080, 1440)
                .and_then(|p| reference(&p))
                .is_ok()
                && cover_in_scope(
                    c,
                    &i.project_id,
                    &i.portrait_cover_id,
                    i.chapter_id.as_deref(),
                ),
        ),
        (
            "covers",
            if kuaishou {
                "已核对快手封面选择"
            } else if policy {
                "双封面已通过自动流程校验"
            } else {
                "已确认两张封面"
            },
            i.covers_confirmed || policy,
        ),
        (
            "schedule",
            "定时发布时间格式有效（立即发布无需设置）",
            validate_schedule(c, i.scheduled_at.as_deref(), false, &i.platform).is_ok(),
        ),
        (
            "package",
            "任务包完整且与当前素材一致",
            package_valid(c, &task),
        ),
    ]
    .into_iter()
    .filter(|(key, _, _)| {
        !kuaishou
            || match *key {
                "audio" => i.audio_asset_id.is_some(),
                "landscape" => i.landscape_cover_id.is_some(),
                "portrait" => i.portrait_cover_id.is_some(),
                _ => true,
            }
    })
    .map(|(key, label, passed)| CheckItem { key, label, passed })
    .collect();
    if validate_tags(&i.tags).is_err() {
        task.checklist.push(CheckItem {
            key: "tags",
            label: "发布标签格式有效（空格分隔的 #标签）",
            passed: false,
        });
    }
    // Recheck external files on every read. A once-ready task must not remain ready after relocation or loss.
    if task.status == "ready"
        && task.douyin_submission.is_none()
        && task.checklist.iter().any(|item| !item.passed)
    {
        let missing_directory = task
            .task_directory
            .as_deref()
            .is_some_and(|dir| !Path::new(dir).is_dir());
        task.updated_at = c
            .query_row(
                &format!(
                    "UPDATE publish_tasks
                 SET status='draft',
                     task_directory=CASE WHEN ?2 THEN NULL ELSE task_directory END,
                     updated_at={NOW}
                 WHERE id=?1 RETURNING updated_at"
                ),
                params![id, missing_directory],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        task.status = "draft".into();
        if missing_directory {
            task.task_directory = None;
        }
    }
    Ok(task)
}

impl Database {
    pub fn douyin_account_name(&self) -> Result<String, String> {
        self.with_connection(|c| {
            c.query_row(
                "SELECT value FROM app_settings WHERE key='douyin_account_name'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map(Option::unwrap_or_default)
            .map_err(|e| e.to_string())
        })
    }

    pub fn save_douyin_account_name(&self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 200 {
            return Err("请填写官方窗口显示的账号昵称。".into());
        }
        self.with_connection(|c| {
            c.execute(
                "INSERT INTO app_settings(key,value) VALUES('douyin_account_name',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [name],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
        })
    }

    pub fn douyin_collection_options(&self) -> Result<Vec<String>, String> {
        self.with_connection(|c| {
            let json: Option<String> = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key='douyin_collection_options'",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            json.map(|json| serde_json::from_str(&json).map_err(|error| error.to_string()))
                .transpose()
                .map(Option::unwrap_or_default)
        })
    }

    pub fn kuaishou_publish_defaults(&self) -> Result<KuaishouPublishDefaults, String> {
        self.with_connection(|c| {
            let json: Option<String> = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key='kuaishou_publish_preset'",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            let preset = json
                .map(|json| {
                    serde_json::from_str::<KuaishouPublishPreset>(&json)
                        .map_err(|_| "快手默认发布设置无法读取。".to_string())
                })
                .transpose()?;
            let last_scheduled_at: Option<String> = c
                .query_row(
                    "SELECT scheduled_at FROM publish_tasks
                     WHERE platform='kuaishou' AND scheduled_at IS NOT NULL
                     ORDER BY scheduled_at DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            Ok(KuaishouPublishDefaults {
                preset,
                last_scheduled_at,
            })
        })
    }

    pub fn save_kuaishou_publish_preset(
        &self,
        preset: Option<KuaishouPublishPreset>,
    ) -> Result<Option<KuaishouPublishPreset>, String> {
        let Some(mut preset) = preset else {
            self.with_connection(|c| {
                c.execute(
                    "DELETE FROM app_settings WHERE key='kuaishou_publish_preset'",
                    [],
                )
                .map_err(|error| error.to_string())?;
                Ok(())
            })?;
            return Ok(None);
        };
        if !matches!(preset.visibility.as_str(), "public" | "friends" | "private") {
            return Err("默认可见范围无效。".into());
        }
        if !matches!(preset.publish_mode.as_str(), "immediate" | "scheduled") {
            return Err("默认发布时间模式无效。".into());
        }
        preset.kuaishou_collection = preset
            .kuaishou_collection
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if let Some(collection) = &preset.kuaishou_collection {
            normalize_collection_name(collection)?;
        }
        if preset.publish_mode == "immediate" {
            preset.scheduled_time = None;
        } else {
            preset.scheduled_time = preset
                .scheduled_time
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned);
            if let Some(time) = &preset.scheduled_time {
                validate_hh_mm(time)?;
            }
        }
        let json = serde_json::to_string(&preset).map_err(|error| error.to_string())?;
        self.with_connection(|c| {
            c.execute(
                "INSERT INTO app_settings(key,value) VALUES('kuaishou_publish_preset',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [json],
            )
            .map_err(|error| error.to_string())?;
            Ok(Some(preset))
        })
    }

    pub fn save_douyin_collection_options(
        &self,
        values: Vec<String>,
    ) -> Result<Vec<String>, String> {
        let mut normalized = Vec::new();
        for value in values {
            let value = normalize_collection_name(&value)?;
            if !normalized.contains(&value) {
                normalized.push(value);
            }
        }
        let json = serde_json::to_string(&normalized).map_err(|error| error.to_string())?;
        self.with_connection(|c| {
            c.execute(
                "INSERT INTO app_settings(key,value) VALUES('douyin_collection_options',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [json],
            )
            .map_err(|error| error.to_string())?;
            Ok(normalized)
        })
    }

    pub fn douyin_collection(&self, id: &str) -> Result<Option<CollectionChoice>, String> {
        self.with_connection(|c| Ok(load(c, id)?.douyin_collection))
    }

    pub fn default_douyin_collection(
        &self,
        account_id: &str,
    ) -> Result<Option<CollectionChoice>, String> {
        self.with_connection(|c| {
            let json: Option<String> = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key=?1",
                    [format!("douyin_collection:{account_id}")],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            json.map(|json| serde_json::from_str(&json).map_err(|_| "默认合集无法读取。".into()))
                .transpose()
        })
    }

    pub fn save_douyin_collection(
        &self,
        id: &str,
        choice: &CollectionChoice,
        remember: bool,
    ) -> Result<(), String> {
        if choice.account_name.trim().is_empty()
            || choice.account_name.chars().count() > 200
            || choice
                .account_id
                .as_ref()
                .is_some_and(|v| v.is_empty() || v.len() > 200)
            || choice
                .id
                .as_ref()
                .is_some_and(|v| v.is_empty() || v.len() > 200)
            || choice
                .name
                .as_ref()
                .is_some_and(|v| v.trim().is_empty() || v.chars().count() > 200)
            || (choice.id.is_some() && choice.name.is_none())
        {
            return Err("合集设置无效。".into());
        }
        if remember && choice.account_id.is_none() {
            return Err("网页没有可验证的稳定账号标识，不能跨重启记住默认合集。".into());
        }
        let json = serde_json::to_string(choice).map_err(|e| e.to_string())?;
        self.with_connection(|c| {
            let task = load(c, id)?;
            if task.input.platform != "douyin" { return Err("只有抖音任务支持设置抖音合集。".into()); }
            if task.status == "published" { return Err("已发布任务的合集记录不能修改。".into()); }
            let tx = c.transaction().map_err(|e| e.to_string())?;
            tx.execute("UPDATE publish_tasks SET douyin_collection=?2 WHERE id=?1", params![id, json]).map_err(|e| e.to_string())?;
            if let Some(account_id) = choice.account_id.as_ref().filter(|_| remember) {
                tx.execute("INSERT INTO app_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![format!("douyin_collection:{account_id}"), json]).map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())
        })
    }

    pub fn list_publish_queue(
        &self,
        ids: Option<&[String]>,
    ) -> Result<Vec<PublishQueueItem>, String> {
        let filter = ids
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| e.to_string())?;
        self.with_connection(|c| {
            let mut statement = c.prepare(
                "SELECT t.id,p.title,ch.title FROM publish_tasks t
                 JOIN book_projects p ON p.id=t.project_id
                 LEFT JOIN book_chapters ch ON ch.id=t.chapter_id AND ch.project_id=t.project_id
                 WHERE t.status!='published' AND (?1 IS NULL OR t.id IN (SELECT value FROM json_each(?1)))
                 ORDER BY t.created_at,t.id"
            ).map_err(|e|e.to_string())?;
            let rows = statement.query_map([filter], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?))).map_err(|e|e.to_string())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?;
            rows.into_iter().map(|(id, project_title, chapter_title)| Ok(PublishQueueItem { project_title, chapter_title, task: checked(c,&id)? })).collect()
        })
    }

    pub fn list_publish_history(&self, query: &str, page: u32) -> Result<PublishHistory, String> {
        const SOURCE: &str = "FROM publish_records r JOIN publish_tasks t ON t.id=r.publish_task_id
            JOIN book_projects p ON p.id=t.project_id
            LEFT JOIN book_chapters ch ON ch.id=t.chapter_id AND ch.project_id=t.project_id
            WHERE t.status='published' AND (?1='' OR instr(lower(p.title),?1)>0
                OR instr(lower(ch.title),?1)>0 OR instr(lower(t.title),?1)>0)";
        let query = query.trim().to_lowercase();
        self.with_connection(|c| {
            let total = c.query_row("SELECT count(*) FROM publish_records", [], |r| r.get(0)).map_err(|e| e.to_string())?;
            let matched = if query.is_empty() { total } else {
                c.query_row(&format!("SELECT count(*) {SOURCE}"), [&query], |r| r.get(0)).map_err(|e| e.to_string())?
            };
            let mut statement = c.prepare(&format!(
                "SELECT t.id,t.project_id,p.title,t.chapter_id,ch.title,t.platform,
                 CASE WHEN t.platform='kuaishou' AND t.title='' THEN substr(t.description,1,30) ELSE t.title END,
                 r.published_at,r.post_url,r.notes {SOURCE} ORDER BY t.created_at,t.id LIMIT 20 OFFSET ?2"
            )).map_err(|e| e.to_string())?;
            let items = statement.query_map(params![query, i64::from(page.saturating_sub(1)) * 20], |r| Ok(PublishedItem {
                id: r.get(0)?, project_id: r.get(1)?, project_title: r.get(2)?, chapter_id: r.get(3)?, chapter_title: r.get(4)?,
                platform: r.get(5)?, title: r.get(6)?,
                record: PublishRecord { published_at: r.get(7)?, post_url: r.get(8)?, notes: r.get(9)? },
            })).map_err(|e| e.to_string())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())?;
            Ok(PublishHistory { items, total, matched })
        })
    }

    pub fn publish_snapshot(&self, id: &str) -> Result<PublishSnapshot, String> {
        self.publish_snapshot_at(id, true)
    }

    pub(crate) fn publish_snapshot_unchecked_schedule(
        &self,
        id: &str,
    ) -> Result<PublishSnapshot, String> {
        self.publish_snapshot_at(id, false)
    }

    pub(crate) fn validate_task_schedule(
        &self,
        scheduled_at: Option<&str>,
        platform: &str,
    ) -> Result<(), String> {
        self.with_connection(|c| validate_schedule(c, scheduled_at, true, platform))
    }

    pub(crate) fn publish_snapshot_during_upload(
        &self,
        id: &str,
    ) -> Result<PublishSnapshot, String> {
        let automatic = self.with_connection(|connection|connection.query_row("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE publish_task_id=?1 AND publish_handed_off=0)",[id],|row|row.get::<_,bool>(0)).map_err(|e|e.to_string()))?;
        self.publish_snapshot_at(id, !automatic)
    }

    fn publish_snapshot_at(
        &self,
        id: &str,
        require_future: bool,
    ) -> Result<PublishSnapshot, String> {
        self.with_connection(|c| {
            let task = checked(c, id)?;
            validate_schedule(
                c,
                task.input.scheduled_at.as_deref(),
                require_future,
                &task.input.platform,
            )?;
            if task.douyin_submission.is_some() {
                return Err("已尝试自动提交，请在抖音作品管理核对，不会重复上传。".into());
            }
            if task.status != "ready" {
                return Err("请先生成有效任务包；已发布任务不能再次上传。".into());
            }
            let directory = Path::new(task.task_directory.as_deref().ok_or("任务包位置缺失。")?);
            Ok(PublishSnapshot {
                task_id: task.id.clone(),
                project_title: get(c, &task.input.project_id)?.input.title,
                task_directory: directory.to_string_lossy().into_owned(),
                video: video_path(c, &task.input)?,
                landscape: directory
                    .join("cover-landscape.png")
                    .to_string_lossy()
                    .into_owned(),
                portrait: directory
                    .join("cover-portrait.png")
                    .to_string_lossy()
                    .into_owned(),
                input: task.input,
            })
        })
    }

    pub(crate) fn renew_automatic_schedule(&self, id: &str) -> Result<bool, String> {
        self.with_connection(|connection| {
            let task = checked(connection,id)?;
            if !super::automation::policy_matches(connection,id,&task.input)? { return Ok(false); }
            let handed_off: bool = connection.query_row("SELECT publish_handed_off FROM automation_runs WHERE publish_task_id=?1",[id],|row|row.get(0)).map_err(|e|e.to_string())?;
            if handed_off || validate_schedule(connection,task.input.scheduled_at.as_deref(),true,&task.input.platform).is_ok() { return Ok(false); }
            let mut input = task.input;
            input.scheduled_at = Some(match input.scheduled_at.as_deref() {
                Some(value)
                    if validate_schedule(connection, Some(value), false, &input.platform)
                        .is_ok() =>
                {
                    super::automation::ensure_schedule_lead_time(connection, value)?
                }
                _ => super::automation::next_schedule(connection, "now")?,
            });
            let transaction = connection.transaction().map_err(|e|e.to_string())?;
            transaction.execute(&format!("UPDATE publish_tasks SET scheduled_at=?1,status='draft',task_directory=NULL,updated_at={NOW} WHERE id=?2 AND status!='published'"),params![input.scheduled_at,id]).map_err(|e|e.to_string())?;
            transaction.execute(&format!("UPDATE automation_runs SET publish_input_json=?1,updated_at={NOW} WHERE publish_task_id=?2 AND publish_handed_off=0"),params![serde_json::to_string(&input).map_err(|e|e.to_string())?,id]).map_err(|e|e.to_string())?;
            transaction.commit().map_err(|e|e.to_string())?;
            Ok(true)
        })
    }

    pub(crate) fn hand_off_automatic_publish(&self, id: &str) -> Result<(), String> {
        self.with_connection(|connection| {
            connection
                .execute(
                    &format!(
                        "UPDATE automation_runs
                         SET publish_handed_off=1,
                             status=CASE WHEN status IN ('paused','waiting_user') AND stage='publishing' THEN 'awaiting_publish' ELSE status END,
                             error=CASE WHEN status IN ('paused','waiting_user') AND stage='publishing' THEN '发布材料已准备好，请在抖音窗口完成最终发布。实际发布后可记录结果。' ELSE error END,
                             updated_at={NOW}
                         WHERE publish_task_id=?1"
                    ),
                    [id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    pub(super) fn latest_publish_status(
        &self,
        project_id: &str,
        chapter_id: Option<&str>,
    ) -> Result<Option<String>, String> {
        self.with_connection(|c| {
            let latest = c.query_row(
                "SELECT t.id, CASE WHEN t.status='published' THEN t.status ELSE COALESCE(r.douyin_submission,t.status) END
                 FROM publish_tasks t LEFT JOIN automation_runs r ON r.publish_task_id=t.id
                 WHERE t.project_id=?1 AND t.chapter_id IS ?2 ORDER BY t.created_at DESC,t.id DESC LIMIT 1",
                params![project_id, chapter_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            ).optional().map_err(|e| e.to_string())?;
            match latest {
                Some((id, status)) if status == "ready" => Ok(Some(checked(c, &id)?.status)),
                other => Ok(other.map(|(_, status)| status)),
            }
        })
    }

    pub fn list_publish_tasks(
        &self,
        project_id: &str,
        chapter_id: Option<&str>,
    ) -> Result<Vec<PublishTask>, String> {
        self.with_connection(|c| {
            super::chapters::require_scope(c,project_id,chapter_id)?;
            let ids = c.prepare("SELECT id FROM publish_tasks WHERE project_id=?1 AND chapter_id IS ?2 ORDER BY created_at DESC,id DESC").map_err(|e|e.to_string())?.query_map(params![project_id,chapter_id],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?;
            ids.iter().map(|id|checked(c,id)).collect()
        })
    }

    pub fn save_publish_task(
        &self,
        id: Option<&str>,
        input: PublishInput,
    ) -> Result<PublishTask, String> {
        self.save_bound_publish_task(id, input, None)
    }

    pub(crate) fn save_bound_publish_task(
        &self,
        id: Option<&str>,
        mut input: PublishInput,
        binding: Option<&super::automation::Binding<'_>>,
    ) -> Result<PublishTask, String> {
        input.title = input.title.trim().into();
        input.description = input.description.trim().into();
        input.tags = input.tags.trim().into();
        if !matches!(input.platform.as_str(), "douyin" | "kuaishou")
            || !matches!(input.visibility.as_str(), "public" | "friends" | "private")
        {
            return Err("发布平台或可见范围无效。".into());
        }
        if input.platform == "douyin" && input.visibility != "public" {
            return Err("抖音任务暂不提供可见范围设置。".into());
        }
        if input.title.chars().count() > 30
            || input.description.chars().count() > 1000
            || input.tags.chars().count() > 500
        {
            return Err("标题最多 30 字，发布内容最多 1000 字，标签最多 500 字。".into());
        }
        validate_tags(&input.tags)?;
        input.kuaishou_collection = input
            .kuaishou_collection
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if input.platform == "douyin" && input.kuaishou_collection.is_some() {
            return Err("只有快手任务支持设置快手合集。".into());
        }
        if input.platform == "douyin" && (!input.kuaishou_allow_duet || !input.kuaishou_show_nearby)
        {
            return Err("只有快手任务支持设置拍同框与同城展示。".into());
        }
        if let Some(collection) = &input.kuaishou_collection {
            normalize_collection_name(collection)?;
        }
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e|e.to_string())?;
            validate_schedule(&tx, input.scheduled_at.as_deref(), true, &input.platform)?;
            let draft_owner = if id.is_none() {
                input.chapter_id.as_ref().map_or_else(||format!("{}:new",input.project_id),|chapter|format!("{}:chapter:{chapter}:new",input.project_id))
            } else { format!("{}:{}",input.project_id,id.unwrap_or("new")) };
            super::chapters::require_scope(&tx,&input.project_id,input.chapter_id.as_deref())?;
            if let Some(version)=&input.writing_version_id {
                if !tx.query_row("SELECT EXISTS(SELECT 1 FROM writing_versions WHERE id=?1 AND project_id=?2 AND chapter_id IS ?3 AND kind='publishing')",params![version,input.project_id,input.chapter_id],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())? { return Err("文案版本不属于当前书籍。".into()); }
            }
            if input.video_asset_id.is_some() { video_path(&tx,&input)?; }
            if input.audio_asset_id.is_some() { audio_path(&tx,&input)?; }
            for (id,w,h) in [(&input.landscape_cover_id,1440,1080),(&input.portrait_cover_id,1080,1440)] { if id.is_some() { if !cover_in_scope(&tx,&input.project_id,id,input.chapter_id.as_deref()) { return Err("封面不属于本次创作章节。".into()); } cover_path(&tx,&input.project_id,id,w,h)?; } }
            let id = if let Some(id)=id {
                let old = load(&tx,id)?;
                if old.douyin_submission.is_some() { return Err("已尝试自动提交，原任务不可修改，请核对抖音作品管理。".into()); }
                if old.input.project_id != input.project_id || old.input.chapter_id != input.chapter_id || old.input.platform != input.platform || old.status=="published" { return Err("任务平台或书籍不匹配，或任务已发布；请新建对应平台任务。".into()); }
                id.to_owned()
            } else { new_id(&tx)? };
            tx.execute(&format!("INSERT INTO publish_tasks(id,project_id,title,description,tags,video_asset_id,audio_asset_id,landscape_cover_id,portrait_cover_id,title_confirmed,covers_confirmed,status,created_at,updated_at,platform,visibility) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,'draft',{NOW},{NOW},?12,?13) ON CONFLICT(id) DO UPDATE SET title=excluded.title,description=excluded.description,tags=excluded.tags,video_asset_id=excluded.video_asset_id,audio_asset_id=excluded.audio_asset_id,landscape_cover_id=excluded.landscape_cover_id,portrait_cover_id=excluded.portrait_cover_id,title_confirmed=excluded.title_confirmed,covers_confirmed=excluded.covers_confirmed,status='draft',task_directory=NULL,updated_at=excluded.updated_at,visibility=excluded.visibility"),params![id,input.project_id,input.title,input.description,input.tags,input.video_asset_id,input.audio_asset_id,input.landscape_cover_id,input.portrait_cover_id,input.title_confirmed,input.covers_confirmed,input.platform,input.visibility]).map_err(|e|e.to_string())?;
            tx.execute(&format!("UPDATE book_projects SET updated_at={NOW} WHERE id=?1"),[&input.project_id]).map_err(|e|e.to_string())?;
            tx.execute("UPDATE publish_tasks SET writing_version_id=?1,allow_download=?2,scheduled_at=?3,chapter_id=?5,kuaishou_collection=?6,kuaishou_allow_duet=?7,kuaishou_show_nearby=?8 WHERE id=?4",params![input.writing_version_id,input.allow_download,input.scheduled_at,id,input.chapter_id,input.kuaishou_collection,input.kuaishou_allow_duet,input.kuaishou_show_nearby]).map_err(|e|e.to_string())?;
            if let Some(binding) = binding {
                super::automation::bind(&tx,binding,&input.project_id,&id)?;
                tx.execute("UPDATE automation_runs SET publish_input_json=?1 WHERE id=?2",params![serde_json::to_string(&input).map_err(|e|e.to_string())?,binding.id]).map_err(|e|e.to_string())?;
                tx.execute("UPDATE publish_tasks SET douyin_collection=(SELECT json_object('accountId',json_extract(input_json,'$.account.id'),'accountName',COALESCE(json_extract(input_json,'$.account.name'),''),'id',NULL,'name',json_extract(input_json,'$.selection.collectionName')) FROM automation_runs WHERE id=?1) WHERE id=?2",params![binding.id,id]).map_err(|e|e.to_string())?;
            } else {
                tx.execute("DELETE FROM editor_drafts WHERE kind='publishing' AND owner_id=?1", [&draft_owner]).map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e|e.to_string())?;
            checked(c,&id)
        })
    }

    pub fn ensure_ready_publish_package(&self, id: &str) -> Result<Option<String>, String> {
        let renewed = self.renew_automatic_schedule(id)?;
        if !renewed && self.publish_snapshot(id).is_ok() {
            return Ok(None);
        }
        let task = self.prepare_publish_task(id)?;
        Ok(task.task_directory)
    }

    pub fn prepare_publish_task(&self, id: &str) -> Result<PublishTask, String> {
        self.with_connection(|c| {
            let task = checked(c,id)?;
            if task.douyin_submission.is_some() { return Err("已尝试自动提交，请核对抖音作品管理，不会重复准备。".into()); }
            if task.status=="published" { return Err("已发布任务不再生成任务包，请新建任务。".into()); }
            validate_schedule(c, task.input.scheduled_at.as_deref(), true, &task.input.platform)?;
            validate_tags(&task.input.tags)?;
            let missing:Vec<_> = task.checklist.iter().filter(|i|i.key!="package" && !i.passed).map(|i|i.label).collect();
            if !missing.is_empty() { return Err(format!("发布准备未完成：{}。",missing.join("；"))); }
            let snapshot = manifest(c,&task)?;
            let landscape = snapshot.landscape.as_ref().map(|file| cover_bytes(Path::new(&file.path),1440,1080)).transpose()?;
            let portrait = snapshot.portrait.as_ref().map(|file| cover_bytes(Path::new(&file.path),1080,1440)).transpose()?;
            let project = get(c,&task.input.project_id)?;
            let workspace = PathBuf::from(project.workspace_path);
            if !workspace.is_dir() { return Err("项目工作目录不可用，请在设置中重新定位。".into()); }
            let parent = workspace.join("publish");
            fs::create_dir_all(&parent).map_err(|e|format!("无法创建发布目录：{e}"))?;
            let directory = create_named_directory(&fs::canonicalize(parent).map_err(|e|e.to_string())?, &format!("{}-发布任务包", project.input.title))?;
            let result = (|| {
                let write = |name:&str,bytes:&[u8]| -> Result<(),String> {
                    let mut file = OpenOptions::new().write(true).create_new(true).open(directory.join(name)).map_err(|e|e.to_string())?;
                    file.write_all(bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())
                };
                for (name,text) in text_files(&snapshot) { write(name,text.as_bytes())?; }
                if let Some(bytes) = landscape { write("cover-landscape.png",&bytes)?; }
                if let Some(bytes) = portrait { write("cover-portrait.png",&bytes)?; }
                write("manifest.json",&serde_json::to_vec_pretty(&snapshot).map_err(|e|e.to_string())?)?;
                if snapshot != manifest(c,&task)? { return Err("生成期间素材发生变化，请刷新并重试。".into()); }
                let tx = c.transaction().map_err(|e|e.to_string())?;
                tx.execute(&format!("UPDATE publish_tasks SET status='ready',task_directory=?1,updated_at={NOW} WHERE id=?2"),params![directory.to_string_lossy(),id]).map_err(|e|e.to_string())?;
                tx.commit().map_err(|e|e.to_string())
            })();
            if let Err(error) = result {
                // Only this call's freshly created directory is removed; old packages and sources stay intact.
                let cleanup = fs::remove_dir_all(&directory);
                return Err(if cleanup.is_err() { format!("任务包生成失败：{error}。未完成目录保留在 {}",directory.display()) } else { format!("任务包生成失败：{error}；源素材和已保存草稿保留。") });
            }
            checked(c,id)
        })
    }

    pub fn record_publish_success(
        &self,
        id: &str,
        input: PublishRecordInput,
    ) -> Result<PublishTask, String> {
        if !input.confirmed {
            return Err("请明确确认作品已在平台发布成功。".into());
        }
        if input.post_url.chars().count() > 2048 || input.notes.chars().count() > 2000 {
            return Err("作品链接或备注过长。".into());
        }
        if !input.post_url.trim().is_empty() {
            let url = reqwest::Url::parse(input.post_url.trim())
                .map_err(|_| "作品链接必须是完整的 HTTPS 地址。")?;
            if url.scheme() != "https"
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err("作品链接必须是完整的 HTTPS 地址。".into());
            }
        }
        let task = self.with_connection(|c| load(c, id))?;
        if task.input.platform == "kuaishou" {
            let host = reqwest::Url::parse(input.post_url.trim())
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned));
            if !host.is_some_and(|host| host == "kuaishou.com" || host.ends_with(".kuaishou.com")) {
                return Err("请填写快手作品链接，审核中请等待作品发布后再记录。".into());
            }
        }
        self.with_connection(|c| {
            let task = checked(c,id)?;
            if task.status!="ready" { return Err("请先生成完整任务包；已发布任务不能重复确认。".into()); }
            let published_at:Option<String> = c.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1)",[&input.published_at],|r|r.get(0)).map_err(|e|e.to_string())?;
            let published_at = published_at.ok_or("发布时间无效。")?;
            let tx = c.transaction().map_err(|e|e.to_string())?;
            tx.execute(&format!("INSERT INTO publish_records(publish_task_id,published_at,post_url,notes,created_at) VALUES(?1,?2,?3,?4,{NOW})"),params![id,published_at,input.post_url.trim(),input.notes.trim()]).map_err(|e|e.to_string())?;
            tx.execute(&format!("UPDATE publish_tasks SET status='published',updated_at={NOW} WHERE id=?1"),[id]).map_err(|e|e.to_string())?;
            tx.execute(&format!("UPDATE book_projects SET status=CASE WHEN status='archived' OR ?2 IS NOT NULL THEN status ELSE 'published' END,updated_at={NOW} WHERE id=?1"),params![task.input.project_id,task.input.chapter_id]).map_err(|e|e.to_string())?;
            tx.execute(&format!("UPDATE automation_runs SET status='completed',error='',updated_at={NOW} WHERE publish_task_id=?1 AND status!='cancelled'"),[id]).map_err(|e|e.to_string())?;
            tx.commit().map_err(|e|e.to_string())?;
            checked(c,id)
        })
    }

    pub fn open_publish_item(&self, id: &str, item: &str) -> Result<(), String> {
        if item == "portal" {
            let platform = self.with_connection(|c| load(c, id).map(|task| task.input.platform))?;
            return open_portal(&platform);
        }
        if item == "video" {
            let asset_id = self.with_connection(|c| {
                let task = load(c, id)?;
                video_path(c, &task.input)?;
                task.input
                    .video_asset_id
                    .ok_or_else(|| "请先关联最终成片。".into())
            })?;
            return self.open_asset(&asset_id, false);
        }
        let path = self.with_connection(|c| {
            let task = checked(c, id)?;
            let directory = PathBuf::from(task.task_directory.ok_or("尚未生成任务包。")?);
            if !directory.is_dir() {
                return Err("任务包目录已丢失或无法读取。".into());
            }
            match item {
                "directory" => Ok(directory),
                "landscape" if task.input.landscape_cover_id.is_some() => {
                    Ok(directory.join("cover-landscape.png"))
                }
                "portrait" if task.input.portrait_cover_id.is_some() => {
                    Ok(directory.join("cover-portrait.png"))
                }
                _ => Err("不支持的发布文件操作。".into()),
            }
        })?;
        open_path(&path)
    }
}

fn open_portal(platform: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("explorer.exe");
        command.creation_flags(0x08000000);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(if platform == "kuaishou" {
            "https://cp.kuaishou.com/"
        } else {
            PORTAL
        })
        .spawn()
        .map_err(|e| format!("无法打开发布入口：{e}"))?;
    Ok(())
}
