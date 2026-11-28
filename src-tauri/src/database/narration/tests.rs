use super::*;
use crate::database::{drafts::EditorDraft, m4_tests, MIGRATIONS};
use crate::narration::{NarrationInput, NarrationSettings};

fn settings() -> NarrationSettings {
    NarrationSettings {
        python_path: "test-python".into(),
        model_path: "test-model".into(),
        profile_path: "test-profile".into(),
        ffmpeg_path: "test-ffmpeg".into(),
    }
}
fn input(project: &str) -> NarrationInput {
    NarrationInput {
        project_id: project.into(),
        chapter_id: None,
        title: "科普讲解".into(),
        text: "空气中的水蒸气，遇冷会凝结成小水滴。".into(),
    }
}

#[test]
fn narration_freezes_script_cancels_and_rejects_late_result() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let project = m4_tests::project(&db);
    let text = input(&project.id);
    let id = db.start_narration(&text, &settings()).unwrap();
    assert!(db.start_narration(&text, &settings()).is_err());
    assert!(db.delete_project(&project.id).is_err());
    assert!(db.cancel_narration("another", &id).is_err());
    db.cancel_narration(&project.id, &id).unwrap();
    let output = dir.path().join("cancelled.wav");
    std::fs::write(&output, b"data").unwrap();
    assert!(db.finish_narration(&id, &output, 1.0).is_err());
    assert!(db.list_assets(&project.id, None).unwrap().is_empty());
    let rows = db.narration_jobs(&project.id, None).unwrap();
    assert_eq!(rows[0].text, text.text);
    assert_eq!(rows[0].status, "cancelled");
}

#[test]
fn narration_completion_registers_once_and_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let db = Database::open(path.clone());
    let project = m4_tests::project(&db);
    let id = db
        .start_narration(&input(&project.id), &settings())
        .unwrap();
    let output = dir.path().join("complete.wav");
    std::fs::write(&output, b"test fixture").unwrap();
    let asset = db.finish_narration(&id, &output, 12.0).unwrap();
    assert!(db.finish_narration(&id, &output, 12.0).is_err());
    drop(db);
    let reopened = Database::open(path);
    let jobs = reopened.narration_jobs(&project.id, None).unwrap();
    assert_eq!(jobs[0].status, "succeeded");
    assert_eq!(jobs[0].result.as_ref().unwrap()["assetId"], asset);
    assert_eq!(reopened.list_assets(&project.id, None).unwrap().len(), 1);
}

#[test]
fn narration_draft_migration_preserves_existing_and_scope() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let db = Database::open(path.clone());
    let project = m4_tests::project(&db);
    let draft = EditorDraft {
        based_on: None,
        content: serde_json::json!({"title":"科普","text":"未完成也保存"}),
        updated_at: String::new(),
    };
    db.save_editor_draft(&project.id, "narration", Some(draft))
        .unwrap();
    assert!(db.read_editor_draft("unknown", "narration").is_err());
    drop(db);
    assert_eq!(
        Database::open(path)
            .read_editor_draft(&project.id, "narration")
            .unwrap()
            .unwrap()
            .content["text"],
        "未完成也保存"
    );
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    for sql in MIGRATIONS.iter().take(25) {
        c.execute_batch(sql).unwrap();
    }
    c.execute("INSERT INTO editor_drafts(owner_id,kind,content_json,updated_at) VALUES('new','project','{}','old')",[]).unwrap();
    c.pragma_update(None, "user_version", 25).unwrap();
    crate::database::migrate(&mut c).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT updated_at FROM editor_drafts WHERE owner_id='new'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "old"
    );
}

#[test]
fn narration_recovery_and_rollback_preserve_script() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let project = m4_tests::project(&db);
    let id = db
        .start_narration(&input(&project.id), &settings())
        .unwrap();
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    assert!(db.restore_backup(&backup).is_err());
    db.recover_ai_tasks().unwrap();
    assert_eq!(
        db.narration_jobs(&project.id, None).unwrap()[0].status,
        "failed"
    );
    assert!(!db.narration_jobs(&project.id, None).unwrap()[0]
        .text
        .is_empty());
    assert!(db
        .finish_narration(&id, &dir.path().join("missing.wav"), 10.0)
        .is_err());
    assert!(db.workflow_snapshot().unwrap().running.is_empty());
}

#[test]
fn narration_chapter_scope_and_failed_commit_preserve_consistency() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let project = m4_tests::project(&db);
    let other = m4_tests::project(&db);
    let chapter = db
        .save_chapter(
            &project.id,
            None,
            crate::database::chapters::ChapterInput {
                title: "凝结".into(),
                content: "水蒸气遇冷。".into(),
            },
        )
        .unwrap();
    let mut request = input(&other.id);
    request.chapter_id = Some(chapter.id.clone());
    assert!(db.start_narration(&request, &settings()).is_err());
    request.project_id = project.id.clone();
    let id = db.start_narration(&request, &settings()).unwrap();
    assert!(db.narration_jobs(&project.id, None).unwrap().is_empty());
    assert_eq!(db.workflow_snapshot().unwrap().running[0].kind, "narration");
    let output = dir.path().join("chapter.wav");
    std::fs::write(&output, b"fixture").unwrap();
    db.with_connection(|c|{c.execute_batch("CREATE TRIGGER reject_narration_finish BEFORE UPDATE OF status ON ai_tasks WHEN NEW.status='succeeded' BEGIN SELECT RAISE(ABORT,'storage failure'); END;").map_err(|e|e.to_string())}).unwrap();
    assert!(db.finish_narration(&id, &output, 5.0).is_err());
    assert!(db
        .list_assets(&project.id, Some(&chapter.id))
        .unwrap()
        .is_empty());
    assert_eq!(
        db.narration_jobs(&project.id, Some(&chapter.id)).unwrap()[0].status,
        "running"
    );
    db.with_connection(|c| {
        c.execute_batch("DROP TRIGGER reject_narration_finish")
            .map_err(|e| e.to_string())
    })
    .unwrap();
    db.finish_narration(&id, &output, 5.0).unwrap();
    assert_eq!(
        db.list_assets(&project.id, Some(&chapter.id)).unwrap()[0]
            .chapter_id
            .as_deref(),
        Some(chapter.id.as_str())
    );
}

#[test]
#[ignore = "Requires SHUYIN_NARRATION_CONFIG pointing to the user's local voice configuration"]
fn narration_live_local_provider_imports_and_registers_audio() {
    let config = std::env::var("SHUYIN_NARRATION_CONFIG").unwrap();
    let evidence = std::env::var("SHUYIN_NARRATION_EVIDENCE").unwrap();
    let dir = Path::new(&evidence);
    std::fs::create_dir_all(dir).unwrap();
    let db = Database::open(dir.join("native.sqlite3"));
    db.recover_ai_tasks().unwrap();
    crate::narration::import_settings(&db, Path::new(&config)).unwrap();
    let settings = db.narration_settings().unwrap().unwrap();
    assert!(Path::new(&settings.profile_path).starts_with(db.narration_voice_directory()));
    let project = m4_tests::project(&db);
    let text = input(&project.id);
    let id = db.start_narration(&text, &settings).unwrap();
    let work = Path::new(&project.workspace_path)
        .join("narration")
        .join(&id);
    let asset = crate::narration::run_local(
        &db,
        &id,
        &text,
        &settings,
        &work,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )
    .unwrap();
    let audio = db.media_asset_path(&project.id, &asset).unwrap();
    assert!(audio.is_file());
    assert_eq!(
        db.narration_jobs(&project.id, None).unwrap()[0].status,
        "succeeded"
    );
    std::fs::write(dir.join("receipt.json"),serde_json::to_vec_pretty(&serde_json::json!({"projectId":project.id,"jobId":id,"assetId":asset,"audio":audio,"settings":settings})).unwrap()).unwrap();
}
