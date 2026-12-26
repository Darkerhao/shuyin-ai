use super::{
    assets,
    projects::{self, NOW},
    Database,
};
use crate::narration::{NarrationInput, NarrationSettings};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NarrationJob {
    pub id: String,
    pub project_id: String,
    pub chapter_id: Option<String>,
    pub title: String,
    pub text: String,
    pub status: String,
    pub error: Option<String>,
    pub result: Option<Value>,
    pub created_at: String,
}

impl Database {
    pub fn narration_settings(&self) -> Result<Option<NarrationSettings>, String> {
        self.with_connection(|c| {
            let raw: Option<String> = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key='local_narration'",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            raw.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
                .transpose()
        })
    }

    pub fn save_narration_settings(&self, settings: &NarrationSettings) -> Result<(), String> {
        let raw = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        self.with_connection(|c| {
            c.execute("INSERT INTO app_settings(key,value) VALUES('local_narration',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [raw]).map_err(|e|e.to_string())?;
            Ok(())
        })
    }

    pub fn narration_voice_directory(&self) -> std::path::PathBuf {
        self.path
            .parent()
            .expect("database has parent")
            .join("voices")
    }

    pub fn narration_jobs(
        &self,
        project: &str,
        chapter: Option<&str>,
    ) -> Result<Vec<NarrationJob>, String> {
        self.with_connection(|c| {
            super::chapters::require_scope(c, project, chapter)?;
            let mut q = c.prepare("SELECT id,project_id,chapter_id,json_extract(input_json,'$.title'),json_extract(input_json,'$.text'),status,error_message,preview_json,created_at FROM ai_tasks WHERE project_id=?1 AND chapter_id IS ?2 AND kind='local_narration' ORDER BY created_at DESC,id DESC LIMIT 20").map_err(|e|e.to_string())?;
            let rows = q.query_map(params![project,chapter], |r| {
                let raw: Option<String> = r.get(7)?;
                Ok(NarrationJob { id:r.get(0)?,project_id:r.get(1)?,chapter_id:r.get(2)?,title:r.get(3)?,text:r.get(4)?,status:r.get(5)?,error:r.get(6)?,result:raw.map(|s|serde_json::from_str(&s)).transpose().map_err(|e|rusqlite::Error::FromSqlConversionFailure(7,rusqlite::types::Type::Text,Box::new(e)))?,created_at:r.get(8)? })
            }).map_err(|e|e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())
        })
    }

    pub fn start_narration(
        &self,
        input: &NarrationInput,
        settings: &NarrationSettings,
    ) -> Result<String, String> {
        input.validate()?;
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e|e.to_string())?;
            super::chapters::require_scope(&tx,&input.project_id,input.chapter_id.as_deref())?;
            let book = projects::get(&tx,&input.project_id)?;
            if book.input.status == "archived" { return Err("请先恢复已归档的项目。".into()); }
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM ai_tasks WHERE kind='local_narration' AND status IN ('pending','running'))", [], |r|r.get::<_,bool>(0)).map_err(|e|e.to_string())? { return Err("已有单人配音正在生成，请等待完成或取消。".into()); }
            if tx.query_row(&format!("SELECT EXISTS(SELECT 1 FROM automation_runs WHERE project_id=?1 AND status IN {})", super::automation::PRODUCTION_QUEUE_STATUSES), [&input.project_id], |r|r.get::<_,bool>(0)).map_err(|e|e.to_string())? {return Err("请先结束本书的自动制作流程，再开始单人配音。".into());}
            let id = projects::new_id(&tx)?;
            let mut frozen = serde_json::to_value(input).map_err(|e|e.to_string())?;
            frozen["settings"] = serde_json::to_value(settings).map_err(|e|e.to_string())?;
            tx.execute(&format!("INSERT INTO ai_tasks(id,project_id,chapter_id,kind,model_name,prompt_version,status,input_json,created_at) VALUES(?1,?2,?3,'local_narration','Qwen3-TTS-0.6B','local-narration-v1','running',?4,{NOW})"),params![id,input.project_id,input.chapter_id,frozen.to_string()]).map_err(|e|e.to_string())?;
            tx.commit().map_err(|e|e.to_string())?;
            Ok(id)
        })
    }

    pub fn cancel_narration(&self, project: &str, id: &str) -> Result<(), String> {
        self.with_connection(|c| {
            if !c.query_row("SELECT EXISTS(SELECT 1 FROM ai_tasks WHERE id=?1 AND project_id=?2 AND kind='local_narration')", params![id,project],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())? {return Err("配音任务不属于当前项目。".into());}
            c.execute(&format!("UPDATE ai_tasks SET status='cancelled',error_code='cancelled',error_message='已停止配音，讲稿已保留。',completed_at={NOW} WHERE id=?1 AND status IN ('running','pending')"),[id]).map_err(|e|e.to_string())?;
            Ok(())
        })
    }

    pub fn finish_narration(&self, id: &str, path: &Path, duration: f64) -> Result<String, String> {
        self.with_connection(|c| {
            let tx = c.transaction().map_err(|e|e.to_string())?;
            let (project,chapter):(String,Option<String>) = tx.query_row("SELECT project_id,chapter_id FROM ai_tasks WHERE id=?1 AND kind='local_narration' AND status='running'", [id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"配音已停止或结束，未登记本次结果。")?;
            let asset = assets::register_existing(&tx,&project,path,Some("audio"),None,chapter.as_deref())?;
            let result = serde_json::json!({"assetId":asset,"durationSeconds":duration});
            tx.execute(&format!("UPDATE ai_tasks SET status='succeeded',preview_json=?2,completed_at={NOW} WHERE id=?1"),params![id,result.to_string()]).map_err(|e|e.to_string())?;
            tx.commit().map_err(|e|e.to_string())?;
            Ok(asset)
        })
    }
}

#[cfg(test)]
mod tests;
