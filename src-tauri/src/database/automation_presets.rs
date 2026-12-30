use super::{covers, publishing, Database};
use crate::video::StaticSubtitle;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresetSettings {
    pub text_provider_id: String,
    pub image_provider_id: String,
    pub video_mode: String,
    pub theme: String,
    pub cover_text_mode: covers::CoverTextMode,
    pub cover_template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_footer: Option<String>,
    pub video_subtitle: StaticSubtitle,
    pub music_volume: f64,
    pub collection_name: Option<String>,
    #[serde(default)]
    pub allow_download: bool,
    #[serde(default = "default_preset_publish_delivery")]
    pub publish_delivery: String,
}

fn default_preset_publish_delivery() -> String {
    "pool".into()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutomationPreset {
    pub id: String,
    pub name: String,
    pub settings: PresetSettings,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutomationPresets {
    pub items: Vec<AutomationPreset>,
    pub default_id: Option<String>,
}

impl AutomationPresets {
    fn validate(&mut self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for item in &mut self.items {
            item.name = item.name.trim().to_string();
            if item.id.trim().is_empty() || item.id.len() > 100 || !ids.insert(item.id.clone()) {
                return Err("配置标识无效或重复。".into());
            }
            if item.name.is_empty()
                || item.name.chars().count() > 80
                || !names.insert(item.name.to_lowercase())
            {
                return Err("配置名称需为1—80个字符，且不能重复。".into());
            }
            let settings = &mut item.settings;
            if settings.text_provider_id.trim().is_empty()
                || settings.image_provider_id.trim().is_empty()
            {
                return Err("请选择文本模型和图片模型。".into());
            }
            if !matches!(settings.video_mode.as_str(), "animation" | "static") {
                return Err("视频制作方式无效。".into());
            }
            crate::video::validate_new_theme(&settings.theme)?;
            settings.video_subtitle.validate()?;
            if let Some(template) = &settings.cover_template_id {
                covers::template_style(template)?;
            }
            covers::validate_labels(None, settings.cover_footer.as_deref())?;
            if !settings.music_volume.is_finite() || !(0.0..=0.5).contains(&settings.music_volume) {
                return Err("配乐音量必须在0—50%之间。".into());
            }
            if let Some(name) = &mut settings.collection_name {
                *name = publishing::normalize_collection_name(name)?;
            }
            if !matches!(
                settings.publish_delivery.as_str(),
                "pool" | "upload" | "submit"
            ) {
                return Err("发布交付方式无效。".into());
            }
        }
        if self.default_id.as_ref().is_some_and(|id| !ids.contains(id)) {
            return Err("默认配置不存在。".into());
        }
        Ok(())
    }
}

impl Database {
    pub fn automation_presets(&self) -> Result<AutomationPresets, String> {
        self.with_connection(|connection| {
            let value: Option<String> = connection
                .query_row(
                    "SELECT value FROM app_settings WHERE key='automation_presets'",
                    [],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?;
            match value {
                Some(value) => {
                    let mut presets: AutomationPresets = serde_json::from_str(&value)
                        .map_err(|error| format!("常用配置读取失败：{error}"))?;
                    for preset in &mut presets.items {
                        // Older presets kept the hidden local style, but submitted null for embedded covers.
                        let settings = &mut preset.settings;
                        if settings.cover_text_mode == covers::CoverTextMode::Embedded
                            && settings.cover_template_id.as_deref() != Some(covers::BLUE_GOLD)
                        {
                            settings.cover_template_id = None;
                        }
                    }
                    Ok(presets)
                }
                None => Ok(AutomationPresets::default()),
            }
        })
    }

    pub fn save_automation_presets(
        &self,
        mut presets: AutomationPresets,
    ) -> Result<AutomationPresets, String> {
        presets.validate()?;
        let value = serde_json::to_string(&presets).map_err(|error| error.to_string())?;
        self.with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO app_settings(key,value) VALUES('automation_presets',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    [value],
                )
                .map_err(|error| error.to_string())?;
            Ok(presets)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AutomationPresets {
        serde_json::from_value(serde_json::json!({
            "defaultId": "one",
            "items": [{ "id": "one", "name": " 黑金图文 ", "settings": {
                "textProviderId": "text", "imageProviderId": "image", "videoMode": "static",
                "theme": "classic", "coverTextMode": "overlay", "coverTemplateId": "spotlight",
                "videoSubtitle": StaticSubtitle::default(), "musicVolume": 0.12, "collectionName": null,
                "allowDownload": false
            }}]
        })).unwrap()
    }

    #[test]
    fn embedded_cover_presets_restore_blue_gold_and_ignore_hidden_legacy_styles() {
        let db = Database::open(":memory:".into());
        let mut presets = sample();
        presets.items[0].settings.cover_text_mode = covers::CoverTextMode::Embedded;
        db.save_automation_presets(presets.clone()).unwrap();
        assert!(db.automation_presets().unwrap().items[0]
            .settings
            .cover_template_id
            .is_none());
        presets.items[0].settings.cover_template_id = Some(covers::BLUE_GOLD.into());
        presets.items[0].settings.cover_footer = Some(String::new());
        db.save_automation_presets(presets).unwrap();
        let saved = db.automation_presets().unwrap();
        assert_eq!(
            saved.items[0].settings.cover_template_id.as_deref(),
            Some(covers::BLUE_GOLD)
        );
        assert_eq!(saved.items[0].settings.cover_footer.as_deref(), Some(""));
    }

    #[test]
    fn automation_presets_round_trip_download_permission() {
        let database = Database::open(":memory:".into());
        let mut input = serde_json::to_value(sample()).unwrap();
        input["items"][0]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("allowDownload");
        let old_preset: AutomationPresets = serde_json::from_value(input.clone()).unwrap();
        assert!(!old_preset.items[0].settings.allow_download);

        for allowed in [true, false] {
            input["items"][0]["settings"]["allowDownload"] = serde_json::json!(allowed);
            let presets = serde_json::from_value(input.clone()).unwrap();
            database.save_automation_presets(presets).unwrap();
            let saved = serde_json::to_value(database.automation_presets().unwrap()).unwrap();
            assert_eq!(saved["items"][0]["settings"]["allowDownload"], allowed);
        }
    }

    #[test]
    fn automation_presets_survive_reopen_and_support_independent_updates_and_deletion() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("presets.sqlite3");
        let database = Database::open(path.clone());
        assert!(database.automation_presets().unwrap().items.is_empty());
        assert_eq!(sample().items[0].settings.publish_delivery, "pool");
        let mut presets = sample();
        let mut second = presets.items[0].clone();
        second.id = "two".into();
        second.name = "动画".into();
        second.settings.video_mode = "animation".into();
        second.settings.publish_delivery = "upload".into();
        presets.items.push(second);
        presets.default_id = Some("two".into());
        database.save_automation_presets(presets).unwrap();
        drop(database);
        let database = Database::open(path);
        let mut saved = database.automation_presets().unwrap();
        assert_eq!(saved.default_id.as_deref(), Some("two"));
        assert_eq!(saved.items[0].name, "黑金图文");
        assert_eq!(saved.items[0].settings.publish_delivery, "pool");
        assert_eq!(saved.items[1].settings.video_mode, "animation");
        assert_eq!(saved.items[1].settings.publish_delivery, "upload");
        saved.items[0].settings.music_volume = 0.3;
        database.save_automation_presets(saved.clone()).unwrap();
        assert_eq!(
            database.automation_presets().unwrap().items[1]
                .settings
                .music_volume,
            0.12
        );
        saved.items.remove(1);
        saved.default_id = None;
        database.save_automation_presets(saved).unwrap();
        assert_eq!(database.automation_presets().unwrap().items.len(), 1);
        assert!(database.automation_presets().unwrap().default_id.is_none());
    }

    #[test]
    fn automation_presets_reject_invalid_changes_without_overwriting_saved_data() {
        let database = Database::open(":memory:".into());
        database.save_automation_presets(sample()).unwrap();
        let mut invalid = Vec::new();
        let mut value = sample();
        value.default_id = Some("missing".into());
        invalid.push(value);
        let mut value = sample();
        value.items.push(value.items[0].clone());
        invalid.push(value);
        let mut value = sample();
        value.items[0].name = " ".into();
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.music_volume = 0.51;
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.video_subtitle.font_size = 1;
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.theme = "missing".into();
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.cover_template_id = Some("missing".into());
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.video_mode = "missing".into();
        invalid.push(value);
        let mut value = sample();
        value.items[0].settings.publish_delivery = "auto_click".into();
        invalid.push(value);
        for value in invalid {
            assert!(database.save_automation_presets(value).is_err());
            let saved = database.automation_presets().unwrap();
            assert_eq!(saved.items[0].name, "黑金图文");
            assert_eq!(saved.items.len(), 1);
            assert_eq!(saved.items[0].settings.music_volume, 0.12);
        }
        let mut unsafe_input = serde_json::to_value(sample()).unwrap();
        unsafe_input["items"][0]["settings"]["account"] = serde_json::json!({"confirmed": true});
        assert!(serde_json::from_value::<AutomationPresets>(unsafe_input).is_err());
    }
}
