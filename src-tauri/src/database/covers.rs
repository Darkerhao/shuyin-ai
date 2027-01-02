use super::{
    projects::{get, new_id, safe_book_name, NOW},
    Database,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const MAX_IMAGE_BYTES: usize = 15 * 1024 * 1024;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum CoverTextMode {
    #[default]
    Overlay,
    Embedded,
}

pub(super) fn cover_file_stem(title: &str, width: u32, height: u32) -> String {
    let (mut divisor, mut remainder) = (width, height);
    while remainder != 0 {
        (divisor, remainder) = (remainder, divisor % remainder);
    }
    format!(
        "{}-{}比{}-{width}x{height}",
        safe_book_name(title),
        width / divisor,
        height / divisor
    )
}

pub(super) fn create_versioned_image(
    directory: &Path,
    stem: &str,
    extension: &str,
    mut version_no: u32,
) -> std::io::Result<(File, PathBuf, u32)> {
    loop {
        let path = directory.join(format!("{stem}-v{version_no}.{extension}"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path, version_no)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists || path.exists() => {
                version_no += 1
            }
            Err(error) => return Err(error),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverConfig {
    pub schema_version: u32,
    pub template_id: String,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub subtitle: String,
    pub brand: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_version: Option<u32>,
    pub font_family: String,
    pub title_size: u32,
    pub subtitle_size: u32,
    pub align: String,
    pub position: String,
    pub background_color: String,
    pub text_color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle_color: Option<String>,
    pub accent_color: String,
    pub background_asset_id: Option<String>,
    pub overlay_opacity: f64,
    #[serde(default = "center")]
    pub background_x: f64,
    #[serde(default = "center")]
    pub background_y: f64,
    #[serde(default = "one")]
    pub background_zoom: f64,
    #[serde(default)]
    pub background_prompt: String,
    #[serde(default)]
    pub text_mode: CoverTextMode,
}
fn center() -> f64 {
    0.5
}
fn one() -> f64 {
    1.0
}

impl CoverConfig {
    pub(super) fn video_text(self, book: String) -> Option<super::image_generation::CoverText> {
        (self.text_mode == CoverTextMode::Overlay).then_some(super::image_generation::CoverText {
            title: self.title,
            subtitle: self.subtitle,
            brand: self.brand,
            book_label: self.book_label.or(Some(book)),
            footer: None,
        })
    }

    pub(super) fn apply_template(&mut self, id: &str) -> Result<(), String> {
        let style = template_style(id)?;
        let mut config = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        for (key, value) in style.as_object().ok_or("封面样式目录无效。")? {
            config[key] = value.clone();
        }
        config["templateId"] = id.into();
        if id == BLUE_GOLD {
            let layout = blue_gold_layout(self.width)?;
            config["titleSize"] = layout["titleSize"].clone();
            config["subtitleSize"] = layout["subtitleSize"].clone();
            config["layoutVersion"] = blue_gold()["version"].clone();
        }
        *self = serde_json::from_value(config).map_err(|e| e.to_string())?;
        self.validate()
    }

    fn validate(&self) -> Result<(), String> {
        if self.text_mode == CoverTextMode::Embedded && self.background_asset_id.is_none() {
            return Err("完整封面需要选择图片。".into());
        }
        if self.schema_version != 1
            || template_style(&self.template_id).is_err()
            || !matches!(
                (self.width, self.height),
                (1440, 1080) | (1080, 1440) | (1920, 1080)
            )
            || !matches!(self.font_family.as_str(), "sans" | "serif")
            || !matches!(self.align.as_str(), "left" | "center")
            || !matches!(self.position.as_str(), "top" | "center" | "bottom")
            || !(40..=160).contains(&self.title_size)
            || !(24..=80).contains(&self.subtitle_size)
            || !(0.0..=0.85).contains(&self.overlay_opacity)
            || !(0.0..=1.0).contains(&self.background_x)
            || !(0.0..=1.0).contains(&self.background_y)
            || !(1.0..=3.0).contains(&self.background_zoom)
        {
            return Err("封面尺寸、模板或排版设置无效。".into());
        }
        if self.template_id == BLUE_GOLD
            && self.layout_version.map(serde_json::Value::from).as_ref()
                != Some(&blue_gold()["version"])
        {
            return Err("典藏蓝金版式版本无效。".into());
        }
        validate_labels(self.book_label.as_deref(), self.footer.as_deref())?;
        if self.title.trim().is_empty()
            || self.title.chars().count() > 200
            || self.subtitle.chars().count() > 300
            || self.brand.chars().count() > 60
            || self.background_prompt.chars().count() > 2000
        {
            return Err("主标题必填且最多 200 字，副标题最多 300 字，品牌标识最多 60 字，画面描述最多 2000 字。".into());
        }
        for color in [
            &self.background_color,
            &self.text_color,
            &self.accent_color,
            self.subtitle_color.as_ref().unwrap_or(&self.text_color),
        ] {
            if !valid_color(color) {
                return Err("封面颜色必须是六位十六进制颜色。".into());
            }
        }
        Ok(())
    }
}

pub(super) fn valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) const BLUE_GOLD: &str = "blueGold";
pub(super) const COVER_BRAND: &str = "甲子 · 读书";
pub(super) fn default_footer() -> String {
    blue_gold()["footer"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}
static TEMPLATES: std::sync::LazyLock<serde_json::Value> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/types/coverTemplates.json"))
        .expect("封面样式目录无效")
});

pub(super) fn blue_gold() -> &'static serde_json::Value {
    &TEMPLATES[BLUE_GOLD]
}

pub(super) fn blue_gold_layout(width: u32) -> Result<&'static serde_json::Value, String> {
    blue_gold()["layouts"]
        .as_array()
        .and_then(|layouts| layouts.iter().find(|item| item["width"] == width))
        .ok_or_else(|| "典藏蓝金尺寸无效。".into())
}

pub(super) fn validate_labels(book: Option<&str>, footer: Option<&str>) -> Result<(), String> {
    if book.is_some_and(|s| s.chars().count() > 200)
        || footer.is_some_and(|s| s.chars().count() > 60)
    {
        return Err("封面书名最多 200 字，栏目文案最多 60 字。".into());
    }
    Ok(())
}

pub(super) fn template_style(id: &str) -> Result<serde_json::Value, String> {
    TEMPLATES
        .get(id)
        .and_then(|template| template.get("style"))
        .cloned()
        .ok_or_else(|| "请选择有效的封面排版样式。".into())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverVersion {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    pub project_id: String,
    pub version_no: u32,
    pub config: CoverConfig,
    pub exported_path: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct CoverPreset {
    pub id: String,
    pub name: String,
    pub style: serde_json::Value,
}

fn background_path(c: &Connection, project_id: &str, asset_id: &str) -> Result<String, String> {
    c.query_row(
        "SELECT file_path FROM assets WHERE id=?1 AND project_id=?2 AND asset_type='image'",
        params![asset_id, project_id],
        |r| r.get(0),
    )
    .map_err(|_| "背景图关联已失效，请重新选择图片。".into())
}

fn validate_png(bytes: &[u8], config: &CoverConfig) -> Result<(), String> {
    if bytes.len() < 45
        || bytes.len() > MAX_IMAGE_BYTES
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        || !bytes.ends_with(b"\0\0\0\0IEND\xaeB`\x82")
        || bytes[16..20] != config.width.to_be_bytes()
        || bytes[20..24] != config.height.to_be_bytes()
    {
        return Err("PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".into());
    }
    Ok(())
}

fn validate_png_file(path: &Path, config: &CoverConfig) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    let len = meta.len();
    if !meta.is_file() || len < 45 || len > MAX_IMAGE_BYTES as u64 {
        return Err("PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".into());
    }
    let mut header = [0u8; 24];
    file.read_exact(&mut header)
        .map_err(|_| "PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".to_owned())?;
    if &header[0..16] != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
        || header[16..20] != config.width.to_be_bytes()
        || header[20..24] != config.height.to_be_bytes()
    {
        return Err("PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".into());
    }
    file.seek(SeekFrom::End(-12))
        .map_err(|_| "PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".to_owned())?;
    let mut trailer = [0u8; 12];
    file.read_exact(&mut trailer)
        .map_err(|_| "PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".to_owned())?;
    if &trailer != b"\0\0\0\0IEND\xaeB`\x82" {
        return Err("PNG 数据无效、超过 15 MB 或与封面尺寸不一致。".into());
    }
    Ok(())
}

impl Database {
    pub fn list_cover_presets(&self) -> Result<Vec<CoverPreset>, String> {
        self.with_connection(|c| {
            let mut q = c
                .prepare("SELECT id,name,style_json FROM cover_presets ORDER BY created_at DESC,id")
                .map_err(|e| e.to_string())?;
            let rows = q
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            rows.map(|row| {
                let (id, name, json) = row.map_err(|e| e.to_string())?;
                Ok(CoverPreset {
                    id,
                    name,
                    style: serde_json::from_str(&json).map_err(|e| e.to_string())?,
                })
            })
            .collect()
        })
    }
    pub fn save_cover_preset(&self, name: &str, config: CoverConfig) -> Result<(), String> {
        config.validate()?;
        if name.trim().is_empty() || name.chars().count() > 60 {
            return Err("样式名称必填且最多 60 字。".into());
        }
        let mut style = serde_json::to_value(config).map_err(|e| e.to_string())?;
        style.as_object_mut().unwrap().retain(|key, _| {
            matches!(
                key.as_str(),
                "templateId"
                    | "brand"
                    | "footer"
                    | "layoutVersion"
                    | "fontFamily"
                    | "titleSize"
                    | "subtitleSize"
                    | "align"
                    | "position"
                    | "backgroundColor"
                    | "textColor"
                    | "subtitleColor"
                    | "accentColor"
                    | "overlayOpacity"
            )
        });
        self.with_connection(|c| {
            c.execute(&format!("INSERT INTO cover_presets(id,name,style_json,created_at) VALUES(?1,?2,?3,{NOW})"),params![new_id(c)?,name.trim(),style.to_string()]).map_err(|e| match e { rusqlite::Error::SqliteFailure(ref code,_) if code.code==rusqlite::ErrorCode::ConstraintViolation => "已有同名样式，请使用新名称。".into(), _=>e.to_string() })?;
            Ok(())
        })
    }
    pub fn delete_cover_preset(&self, id: &str) -> Result<(), String> {
        self.with_connection(|c| {
            c.execute("DELETE FROM cover_presets WHERE id=?1", [id])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }
    pub fn verify_cover_export(&self, project_id: &str, id: &str) -> Result<(), String> {
        let (path, config): (String, String) = self.with_connection(|c| {
            c.query_row(
                "SELECT exported_path,config_json FROM cover_versions WHERE id=?1 AND project_id=?2 AND exported_path IS NOT NULL",
                params![id, project_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "已导出的封面不存在。".to_owned())
        })?;
        let config: CoverConfig = serde_json::from_str(&config).map_err(|e| e.to_string())?;
        validate_png_file(Path::new(&path), &config)
    }
    pub fn read_cover_export(&self, project_id: &str, id: &str) -> Result<Vec<u8>, String> {
        let (path,config): (String,String) = self.with_connection(|c| c.query_row("SELECT exported_path,config_json FROM cover_versions WHERE id=?1 AND project_id=?2 AND exported_path IS NOT NULL",params![id,project_id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"已导出的封面不存在。".to_owned()))?;
        let config: CoverConfig = serde_json::from_str(&config).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take((MAX_IMAGE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        validate_png(&bytes, &config)?;
        Ok(bytes)
    }
    pub fn list_cover_versions(
        &self,
        project_id: &str,
        chapter_id: Option<&str>,
    ) -> Result<Vec<CoverVersion>, String> {
        self.with_connection(|c| {
            super::chapters::require_scope(c, project_id, chapter_id)?;
            let mut query = c.prepare("SELECT id,version_no,config_json,exported_path,created_at,chapter_id FROM cover_versions WHERE project_id=?1 AND chapter_id IS ?2 ORDER BY version_no DESC").map_err(|e| e.to_string())?;
            let rows = query.query_map(params![project_id,chapter_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, String>(4)?,r.get::<_,Option<String>>(5)?))).map_err(|e| e.to_string())?;
            rows.map(|row| {
                let (id, version_no, json, exported_path, created_at, chapter_id) = row.map_err(|e| e.to_string())?;
                let config = serde_json::from_str(&json).map_err(|_| "封面配置无法读取。")?;
                Ok(CoverVersion { id, chapter_id, project_id: project_id.into(), version_no, config, exported_path, created_at })
            }).collect()
        })
    }

    pub fn read_cover_background(
        &self,
        project_id: &str,
        asset_id: &str,
    ) -> Result<Vec<u8>, String> {
        let path = self.with_connection(|c| background_path(c, project_id, asset_id))?;
        let extension = Path::new(&path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err("背景仅支持 PNG、JPEG 或 WebP。".into());
        }
        let file =
            std::fs::File::open(path).map_err(|_| "背景图不存在或无法读取，请重新选择图片。")?;
        let mut bytes = Vec::new();
        file.take((MAX_IMAGE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "背景图读取失败。")?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err("背景图不能超过 15 MB。".into());
        }
        let valid = bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.starts_with(b"\xff\xd8\xff")
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"));
        if !valid {
            return Err("背景图片格式无效。".into());
        }
        Ok(bytes)
    }

    pub fn save_cover_version(
        &self,
        project_id: &str,
        config: CoverConfig,
        png: Option<&[u8]>,
        chapter_id: Option<&str>,
    ) -> Result<CoverVersion, String> {
        self.save_bound_cover_version(project_id, config, png, None, chapter_id)
    }

    pub(crate) fn save_bound_cover_version(
        &self,
        project_id: &str,
        config: CoverConfig,
        png: Option<&[u8]>,
        binding: Option<&super::automation::Binding<'_>>,
        chapter_id: Option<&str>,
    ) -> Result<CoverVersion, String> {
        config.validate()?;
        if let Some(bytes) = png {
            validate_png(bytes, &config)?;
        }
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e| e.to_string())?;
            super::chapters::require_scope(&tx,project_id,chapter_id)?;
            let project = get(&tx, project_id)?;
            // Saving a draft is allowed even when its background file is missing.
            if let Some(id) = &config.background_asset_id { super::chapters::asset_scope(&tx,project_id,id,chapter_id,true)?; background_path(&tx, project_id, id)?; }
            let id = new_id(&tx)?;
            let mut version_no: u32 = tx.query_row("SELECT coalesce(max(version_no),0)+1 FROM cover_versions WHERE project_id=?1", [project_id], |r| r.get(0)).map_err(|e| e.to_string())?;
            let mut created_file = None;
            if let Some(bytes) = png {
                let directory = Path::new(&project.workspace_path).join("covers");
                std::fs::create_dir_all(&directory).map_err(|e| format!("封面目录不可写：{e}"))?;
                let stem = cover_file_stem(&project.input.title, config.width, config.height);
                let (mut file, path, file_version) = create_versioned_image(&directory, &stem, "png", version_no).map_err(|e| format!("封面导出失败：{e}"))?;
                version_no = file_version;
                let written = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                if let Err(error) = written {
                    let _ = std::fs::remove_file(&path);
                    return Err(format!("封面导出失败：{error}"));
                }
                created_file = Some(path);
            }
            let exported_path = created_file.as_ref().map(|p| p.to_string_lossy().into_owned());
            let result = (|| {
                let created_at: String = tx.query_row(&format!("SELECT {NOW}"), [], |r| r.get(0)).map_err(|e| e.to_string())?;
                let json = serde_json::to_string(&config).map_err(|e| e.to_string())?;
                tx.execute("INSERT INTO cover_versions(id,project_id,version_no,config_json,exported_path,created_at,chapter_id) VALUES(?1,?2,?3,?4,?5,?6,?7)", params![id,project_id,version_no,json,exported_path,created_at,chapter_id]).map_err(|e| e.to_string())?;
                tx.execute("UPDATE book_projects SET updated_at=?1 WHERE id=?2", params![created_at,project_id]).map_err(|e| e.to_string())?;
                if let Some(binding) = binding { super::automation::bind(&tx,binding,project_id,&id)?; }
                tx.commit().map_err(|e| e.to_string())?;
                Ok(CoverVersion { id, chapter_id: chapter_id.map(str::to_owned), project_id: project_id.into(), version_no, config, exported_path, created_at })
            })();
            if result.is_err() {
                if let Some(path) = created_file { let _ = std::fs::remove_file(path); }
            }
            result
        })
    }
}
