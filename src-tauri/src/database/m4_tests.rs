use super::{
    covers::CoverConfig,
    publishing::{PublishInput, PublishRecordInput},
    *,
};
use std::{fs, path::Path};

pub(super) const PORTRAIT_VIDEO: &[u8] = include_bytes!("../../tests/fixtures/portrait.mp4");

fn landscape_video() -> Vec<u8> {
    let mut bytes = PORTRAIT_VIDEO.to_vec();
    let marker = bytes
        .windows(4)
        .position(|window| window == b"tkhd")
        .expect("fixture contains a video track header");
    let start = marker - 4;
    let size = u32::from_be_bytes(bytes[start..start + 4].try_into().unwrap()) as usize;
    let end = start + size;
    bytes[end - 8..end - 4].copy_from_slice(&(1920u32 << 16).to_be_bytes());
    bytes[end - 4..end].copy_from_slice(&(1080u32 << 16).to_be_bytes());
    bytes
}

pub(crate) fn project(db: &Database) -> Project {
    db.save_project(None,serde_json::from_value(serde_json::json!({"title":"中文书籍","author":"作者","publisher":"","isbn":"","description":"","sourceNotes":"原始资料","theme":"","targetAudience":"","contentStyle":"","targetDurationSeconds":600,"status":"draft"})).unwrap()).unwrap()
}
pub(super) fn scoped_cover(
    db: &Database,
    id: &str,
    width: u32,
    height: u32,
    chapter: Option<&str>,
) -> String {
    let config:CoverConfig = serde_json::from_value(serde_json::json!({"schemaVersion":1,"templateId":"classic","width":width,"height":height,"title":"中文标题","subtitle":"读书","brand":"甲子","fontFamily":"sans","titleSize":112,"subtitleSize":44,"align":"left","position":"center","backgroundColor":"#ffffff","textColor":"#24362f","accentColor":"#9a5938","backgroundAssetId":null,"overlayOpacity":0.45})).unwrap();
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&vec![180; (width * height * 3) as usize])
            .unwrap();
    }
    db.save_cover_version(id, config, Some(&bytes), chapter)
        .unwrap()
        .id
}
pub(crate) fn input(db: &Database, project: &Project) -> PublishInput {
    scoped_input(db, project, None)
}
pub(super) fn scoped_input(
    db: &Database,
    project: &Project,
    chapter: Option<&str>,
) -> PublishInput {
    let path =
        Path::new(&project.workspace_path).join(format!("{}中文 视频.mp4", chapter.unwrap_or("")));
    fs::write(&path, PORTRAIT_VIDEO).unwrap();
    let audio =
        Path::new(&project.workspace_path).join(format!("{}中文 音频.mp3", chapter.unwrap_or("")));
    fs::write(&audio, b"original audio").unwrap();
    PublishInput {
        platform: "douyin".into(),
        visibility: "public".into(),
        chapter_id: chapter.map(str::to_owned),

        writing_version_id: None,
        project_id: project.id.clone(),
        title: "中文发布标题".into(),
        description: "第一行\n第二行：保留换行".into(),
        tags: "#读书 #中文".into(),
        video_asset_id: Some(
            db.link_asset(&project.id, path.to_str().unwrap(), None, chapter)
                .unwrap(),
        ),
        audio_asset_id: Some(
            db.link_asset(&project.id, audio.to_str().unwrap(), None, chapter)
                .unwrap(),
        ),
        landscape_cover_id: Some(scoped_cover(db, &project.id, 1440, 1080, chapter)),
        portrait_cover_id: Some(scoped_cover(db, &project.id, 1080, 1440, chapter)),
        title_confirmed: true,
        covers_confirmed: true,
        allow_download: true,
        kuaishou_allow_duet: true,
        kuaishou_show_nearby: true,
        scheduled_at: None,
        kuaishou_collection: None,
    }
}
fn record() -> PublishRecordInput {
    PublishRecordInput {
        confirmed: true,
        published_at: "2026-10-24T02:00:00Z".into(),
        post_url: "https://www.douyin.com/video/123".into(),
        notes: "用户确认".into(),
    }
}

#[test]
fn kuaishou_tasks_keep_platform_settings_packages_and_results_separate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("platforms.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let original = input(&db, &p);
    let douyin = db.save_publish_task(None, original.clone()).unwrap();
    let mut value = serde_json::to_value(&original).unwrap();
    value["platform"] = serde_json::json!("kuaishou");
    value["visibility"] = serde_json::json!("private");
    let kuaishou: PublishInput = serde_json::from_value(value).unwrap();
    assert!(db
        .save_publish_task(Some(&douyin.id), kuaishou.clone())
        .is_err());
    let task = db.save_publish_task(None, kuaishou.clone()).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let directory = Path::new(ready.task_directory.as_deref().unwrap());
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["platform"], "kuaishou");
    let instructions = fs::read_to_string(directory.join("README.txt")).unwrap();
    assert!(instructions.contains("https://cp.kuaishou.com/"));
    assert!(instructions.contains("审核中"));
    assert!(fs::read_to_string(directory.join("publish-settings.txt"))
        .unwrap()
        .contains("私密"));
    let mut success = record();
    success.post_url.clear();
    assert!(db.record_publish_success(&task.id, success).is_err());
    let mut success = record();
    success.post_url = "https://www.kuaishou.com/short-video/test".into();
    db.record_publish_success(&task.id, success).unwrap();
    let tasks = db.list_publish_tasks(&p.id, None).unwrap();
    assert_eq!(
        tasks.iter().find(|t| t.id == douyin.id).unwrap().status,
        "draft"
    );
    assert!(tasks
        .iter()
        .find(|t| t.id == douyin.id)
        .unwrap()
        .record
        .is_none());
    drop(db);
    let db = Database::open(path);
    let restored = db
        .list_publish_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|t| t.id == task.id)
        .unwrap();
    assert_eq!(restored.input, kuaishou);
    assert_eq!(restored.status, "published");
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    db.restore_backup(&backup).unwrap();
    assert_eq!(
        db.list_publish_tasks(&p.id, None)
            .unwrap()
            .into_iter()
            .find(|t| t.id == task.id)
            .unwrap()
            .input,
        kuaishou
    );
}

#[test]
fn kuaishou_frame_and_single_cover_survive_full_backup_without_source_audio() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("frame.sqlite3"));
    let p = project(&db);
    let mut task = input(&db, &p);
    task.platform = "kuaishou".into();
    task.title.clear();
    task.audio_asset_id = None;
    task.landscape_cover_id = None;
    for _ in 0..2 {
        let created = db.save_publish_task(None, task.clone()).unwrap();
        let ready = db.prepare_publish_task(&created.id).unwrap();
        assert_eq!(ready.status, "ready");
        let directory = Path::new(ready.task_directory.as_deref().unwrap());
        assert!(!directory.join("cover-landscape.png").exists());
        assert_eq!(
            directory.join("cover-portrait.png").exists(),
            task.portrait_cover_id.is_some()
        );
        task.portrait_cover_id = None;
    }
    let root = dir.path().to_str().unwrap();
    let backup = db.create_full_backup(root, true).unwrap();
    db.restore_full_backup(&backup.manifest_path, root).unwrap();
    let restored = db.list_publish_tasks(&p.id, None).unwrap();
    assert_eq!(restored.len(), 2);
    assert!(restored.iter().all(|task| task.status == "ready"));
}

#[test]
fn full_backup_skips_missing_package_dirs_and_handles_publish_settings_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("backup-packages.sqlite3"));
    let p = project(&db);

    let base_input = input(&db, &p);
    let mut ready_input = base_input.clone();
    ready_input.allow_download = false;
    ready_input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let ready_task = db.save_publish_task(None, ready_input).unwrap();
    let ready = db.prepare_publish_task(&ready_task.id).unwrap();
    let ready_dir = PathBuf::from(ready.task_directory.as_deref().unwrap());
    assert!(ready_dir.join("publish-settings.txt").is_file());

    let mut missing_ready_input = base_input.clone();
    missing_ready_input.title = "已丢包的待发布".into();
    let missing_ready_task = db.save_publish_task(None, missing_ready_input).unwrap();
    let missing_ready = db.prepare_publish_task(&missing_ready_task.id).unwrap();
    fs::remove_dir_all(missing_ready.task_directory.as_deref().unwrap()).unwrap();

    let mut missing_pub_input = base_input;
    missing_pub_input.title = "已丢包的已发布".into();
    let missing_pub_task = db.save_publish_task(None, missing_pub_input).unwrap();
    let missing_pub = db.prepare_publish_task(&missing_pub_task.id).unwrap();
    db.record_publish_success(&missing_pub.id, record())
        .unwrap();
    fs::remove_dir_all(missing_pub.task_directory.as_deref().unwrap()).unwrap();

    let root = dir.path().to_str().unwrap();
    let backup = db.create_full_backup(root, true).unwrap();
    let manifest_path = PathBuf::from(&backup.manifest_path);
    let manifest_bytes = fs::read(&manifest_path).unwrap();
    let manifest_json: serde_json::Value = serde_json::from_slice(&manifest_bytes).unwrap();
    assert!(manifest_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["originalPath"]
                .as_str()
                .is_some_and(|path| path.ends_with("publish-settings.txt"))
        }));

    // Verify backwards compatibility when publish-settings.txt is omitted from manifest.
    let mut legacy_manifest = manifest_json.clone();
    legacy_manifest["files"] = serde_json::Value::Array(
        legacy_manifest["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| {
                !entry["originalPath"]
                    .as_str()
                    .is_some_and(|path| path.ends_with("publish-settings.txt"))
            })
            .cloned()
            .collect(),
    );
    let legacy_manifest_path = manifest_path.parent().unwrap().join("legacy-manifest.json");
    fs::write(
        &legacy_manifest_path,
        serde_json::to_vec_pretty(&legacy_manifest).unwrap(),
    )
    .unwrap();
    assert!(db
        .inspect_full_backup(legacy_manifest_path.to_str().unwrap())
        .is_ok());

    db.restore_full_backup(&backup.manifest_path, root).unwrap();
    let restored_tasks = db.list_publish_tasks(&p.id, None).unwrap();
    let restored_ready = restored_tasks
        .iter()
        .find(|task| task.id == ready_task.id)
        .unwrap();
    assert_eq!(restored_ready.status, "ready");
    assert!(Path::new(restored_ready.task_directory.as_deref().unwrap())
        .join("publish-settings.txt")
        .is_file());

    let restored_missing_ready = restored_tasks
        .iter()
        .find(|task| task.id == missing_ready_task.id)
        .unwrap();
    assert_eq!(restored_missing_ready.status, "draft");
    assert!(restored_missing_ready.task_directory.is_none());

    let restored_missing_pub = restored_tasks
        .iter()
        .find(|task| task.id == missing_pub_task.id)
        .unwrap();
    assert_eq!(restored_missing_pub.status, "published");
    assert!(restored_missing_pub.task_directory.is_none());
    assert!(restored_missing_pub.record.is_some());
}

#[test]
fn platform_migration_preserves_ready_douyin_packages_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v30.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let task = db.save_publish_task(None, input(&db, &p)).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let package = Path::new(ready.task_directory.as_deref().unwrap());
    let manifest = fs::read(package.join("manifest.json")).unwrap();
    db.with_connection(|c| {
        c.execute_batch("ALTER TABLE publish_tasks DROP COLUMN platform; ALTER TABLE publish_tasks DROP COLUMN visibility; ALTER TABLE publish_tasks DROP COLUMN kuaishou_collection; ALTER TABLE publish_tasks DROP COLUMN kuaishou_allow_duet; ALTER TABLE publish_tasks DROP COLUMN kuaishou_show_nearby; ALTER TABLE automation_runs DROP COLUMN douyin_submission; PRAGMA user_version=30;").map_err(|error| error.to_string())?;
        Ok(())
    }).unwrap();
    drop(db);
    let db = Database::open(path);
    let restored = db.list_publish_tasks(&p.id, None).unwrap().remove(0);
    assert_eq!(restored.input.platform, "douyin");
    assert_eq!(restored.input.visibility, "public");
    assert_eq!(restored.status, "ready");
    assert_eq!(restored.created_at, ready.created_at);
    assert_eq!(restored.updated_at, ready.updated_at);
    assert_eq!(fs::read(package.join("manifest.json")).unwrap(), manifest);
}

#[test]
fn publish_settings_persist_in_snapshots_packages_reopening_and_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let mut i = input(&db, &p);
    i.allow_download = false;
    i.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let task = db.save_publish_task(None, i.clone()).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    assert_eq!(db.publish_snapshot(&task.id).unwrap().input, i);
    let package = Path::new(ready.task_directory.as_deref().unwrap());
    let settings = fs::read_to_string(package.join("publish-settings.txt")).unwrap();
    assert!(settings.contains("不允许") && settings.contains("2099-01-05 18:30"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(package.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["input"]["allowDownload"], false);
    assert_eq!(
        manifest["input"]["scheduledAt"],
        i.scheduled_at.as_deref().unwrap()
    );
    assert!(ready.record.is_none());
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    drop(db);
    let db = Database::open(path);
    assert_eq!(db.list_publish_queue(None).unwrap()[0].task.input, i);
    let mut immediate = i.clone();
    immediate.allow_download = true;
    immediate.scheduled_at = None;
    assert_eq!(
        db.save_publish_task(Some(&task.id), immediate.clone())
            .unwrap()
            .input,
        immediate
    );
    db.restore_backup(&backup).unwrap();
    let restored = db.list_publish_tasks(&p.id, None).unwrap().remove(0);
    assert_eq!(restored.input, i);
    assert_eq!(restored.status, "ready");
    assert!(restored.record.is_none());
}

#[test]
fn kuaishou_collection_persists_across_snapshot_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kuaishou-collection.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let base = input(&db, &p);

    let mut douyin_with_collection = base.clone();
    douyin_with_collection.kuaishou_collection = Some("非法快手合集".into());
    assert!(db.save_publish_task(None, douyin_with_collection).is_err());

    let mut oversized = base.clone();
    oversized.platform = "kuaishou".into();
    oversized.kuaishou_collection = Some("合".repeat(201));
    assert!(db.save_publish_task(None, oversized).is_err());

    let mut i = base.clone();
    i.platform = "kuaishou".into();
    i.kuaishou_collection = Some("  读书合集  ".into());
    let task = db.save_publish_task(None, i.clone()).unwrap();
    assert_eq!(task.input.kuaishou_collection.as_deref(), Some("读书合集"));
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let settings = fs::read_to_string(
        Path::new(ready.task_directory.as_deref().unwrap()).join("publish-settings.txt"),
    )
    .unwrap();
    assert!(settings.contains("加入合集：读书合集"));
    i.kuaishou_collection = Some("读书合集".into());
    assert_eq!(db.publish_snapshot(&task.id).unwrap().input, i);

    let mut without_collection = base;
    without_collection.platform = "kuaishou".into();
    without_collection.kuaishou_collection = Some("   ".into());
    let task_no_collection = db.save_publish_task(None, without_collection).unwrap();
    assert!(task_no_collection.input.kuaishou_collection.is_none());
    let ready_no_collection = db.prepare_publish_task(&task_no_collection.id).unwrap();
    let settings_no_collection = fs::read_to_string(
        Path::new(ready_no_collection.task_directory.as_deref().unwrap())
            .join("publish-settings.txt"),
    )
    .unwrap();
    assert!(!settings_no_collection.contains("加入合集："));

    drop(db);
    let db = Database::open(path);
    assert_eq!(
        db.list_publish_tasks(&p.id, None)
            .unwrap()
            .into_iter()
            .find(|t| t.id == task.id)
            .unwrap()
            .input,
        i
    );
}

#[test]
fn publish_tags_are_validated_and_schedule_expiry_is_separated_from_material_checks() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("tags-and-schedule.sqlite3"));
    let p = project(&db);
    let base = input(&db, &p);

    for invalid in ["#《三体》", "#AI-读书", "读书", "＃读书"] {
        let mut bad = base.clone();
        bad.tags = invalid.into();
        assert!(db.save_publish_task(None, bad).is_err(), "{invalid}");
    }

    let mut empty_tags = base.clone();
    empty_tags.tags = "   ".into();
    let saved_empty = db.save_publish_task(None, empty_tags).unwrap();
    assert_eq!(saved_empty.input.tags, "");

    let mut scheduled = base;
    scheduled.tags = "#读书 #AI_阅读".into();
    scheduled.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let task = db.save_publish_task(None, scheduled).unwrap();
    assert!(db.prepare_publish_task(&task.id).is_ok());

    db.with_connection(|c| {
        c.execute(
            "UPDATE publish_tasks SET tags='#《三体》' WHERE id=?1",
            [&task.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    let downgraded = db
        .list_publish_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|t| t.id == task.id)
        .unwrap();
    assert_eq!(downgraded.status, "draft");
    assert!(downgraded
        .checklist
        .iter()
        .any(|item| item.key == "tags" && !item.passed));
    assert!(db.prepare_publish_task(&task.id).is_err());

    db.with_connection(|c| {
        c.execute(
            "UPDATE publish_tasks SET tags='#读书 #AI_阅读', status='ready', scheduled_at='2000-01-01T18:30:00+08:00' WHERE id=?1",
            [&task.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    let dir_path = PathBuf::from(downgraded.task_directory.as_deref().unwrap());
    let settings_path = dir_path.join("publish-settings.txt");
    let settings = fs::read_to_string(&settings_path)
        .unwrap()
        .replace("2099-01-05 18:30", "2000-01-01 18:30");
    fs::write(&settings_path, settings).unwrap();
    let manifest_path = dir_path.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest["input"]["scheduledAt"] = serde_json::json!("2000-01-01T18:30:00+08:00");
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    assert!(db.publish_snapshot(&task.id).is_err());
    assert!(db.publish_snapshot_unchecked_schedule(&task.id).is_ok());
    assert!(db
        .validate_task_schedule(Some("2000-01-01T18:30:00+08:00"), "douyin")
        .is_err());
    assert!(db
        .validate_task_schedule(Some("2099-01-05T18:30:00+08:00"), "douyin")
        .is_ok());
}

#[test]
fn publish_settings_reject_invalid_or_expired_times_without_overwriting_the_task() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("settings.sqlite3"));
    let p = project(&db);
    let original = input(&db, &p);
    let task = db.save_publish_task(None, original.clone()).unwrap();
    let within_two_hours = db
        .with_connection(|connection| {
            connection
                .query_row(
                    "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00','now','+1 hour')",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .map_err(|error| error.to_string())
        })
        .unwrap();
    for value in [
        "".to_string(),
        "invalid".to_string(),
        "2026-02-30T12:00:00+08:00".to_string(),
        "2020-01-01T12:00:00+08:00".to_string(),
        "2099-01-05T18:30:00Z".to_string(),
        "2099-01-05T18:30:15+08:00".to_string(),
        within_two_hours,
    ] {
        let mut i = original.clone();
        i.title = "不应写入".into();
        i.scheduled_at = Some(value.clone());
        assert!(db.save_publish_task(Some(&task.id), i).is_err(), "{value}");
        assert_eq!(
            db.list_publish_tasks(&p.id, None).unwrap()[0].input,
            original
        );
    }
    let mut scheduled = original;
    scheduled.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    db.save_publish_task(Some(&task.id), scheduled).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    db.with_connection(|c| {
        c.execute(
            "UPDATE publish_tasks SET scheduled_at='2020-01-01T12:00:00+08:00' WHERE id=?1",
            [&task.id],
        )
        .unwrap();
        Ok(())
    })
    .unwrap();
    // Simulate time passing without changing the already exported media or settings.
    let package = Path::new(ready.task_directory.as_deref().unwrap());
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(package.join("manifest.json")).unwrap()).unwrap();
    manifest["input"]["scheduledAt"] = "2020-01-01T12:00:00+08:00".into();
    fs::write(
        package.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let settings = fs::read_to_string(package.join("publish-settings.txt"))
        .unwrap()
        .replace("2099-01-05 18:30", "2020-01-01 12:00");
    fs::write(package.join("publish-settings.txt"), settings).unwrap();
    let expired = db.list_publish_tasks(&p.id, None).unwrap().remove(0);
    assert_eq!(expired.status, "ready");
    assert!(db.publish_snapshot(&task.id).is_err());
    assert!(db.prepare_publish_task(&task.id).is_err());
    assert!(expired.record.is_none());
    // A scheduled work is recorded only after it actually appears, necessarily after its time.
    assert_eq!(
        db.record_publish_success(&task.id, record())
            .unwrap()
            .status,
        "published"
    );
}

#[test]
fn publish_settings_defaults_keep_existing_packages_valid() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("settings.sqlite3"));
    let p = project(&db);
    let task = db.save_publish_task(None, input(&db, &p)).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let package = Path::new(ready.task_directory.as_deref().unwrap());
    assert!(!package.join("publish-settings.txt").exists());
    let manifest_path = package.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    let old_input = manifest["input"].as_object_mut().unwrap();
    old_input.remove("allowDownload");
    old_input.remove("scheduledAt");
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let snapshot = db.publish_snapshot(&task.id).unwrap();
    assert!(snapshot.input.allow_download);
    assert!(snapshot.input.scheduled_at.is_none());
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "ready"
    );
}

#[test]
fn publish_settings_v18_migrates_old_backups_without_rewriting_history() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("v17.sqlite3");
    let c = Connection::open(&old).unwrap();
    for sql in MIGRATIONS.iter().take(17) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("INSERT INTO book_projects(id,title,source_notes,target_duration_seconds,status,workspace_path,created_at,updated_at) VALUES('old','旧书','手工资料',600,'published','missing','original','original'); INSERT INTO publish_tasks(id,project_id,title,description,tags,title_confirmed,covers_confirmed,status,created_at,updated_at) VALUES('task','old','旧标题','手工内容','',1,1,'published','original','original'); INSERT INTO publish_records VALUES('task','2026-10-26T00:00:00Z','','手工记录','original'); PRAGMA user_version=17;").unwrap();
    drop(c);
    let before = fs::read(&old).unwrap();
    let current = dir.path().join("current.sqlite3");
    fs::copy(&old, &current).unwrap();
    for restore in [false, true] {
        let db = Database::open(current.clone());
        if restore {
            db.restore_backup(old.to_str().unwrap()).unwrap();
        }
        let task = db.list_publish_tasks("old", None).unwrap().remove(0);
        assert!(task.input.allow_download);
        assert!(task.input.scheduled_at.is_none());
        assert_eq!(task.input.description, "手工内容");
        assert_eq!(task.updated_at, "original");
        assert_eq!(task.status, "published");
        assert_eq!(task.record.unwrap().notes, "手工记录");
        db.with_connection(|c| {
            assert_eq!(
                c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                    .unwrap(),
                MIGRATIONS.len() as u32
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
    assert_eq!(fs::read(old).unwrap(), before);
}

#[test]
fn douyin_account_nickname_survives_reopening_and_invalid_edits() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("account-name.sqlite3");
    let db = Database::open(path.clone());
    assert_eq!(db.douyin_account_name().unwrap(), "");
    db.save_douyin_account_name("  甲子  ").unwrap();
    assert_eq!(db.douyin_account_name().unwrap(), "甲子");
    assert!(db.save_douyin_account_name("  ").is_err());
    assert!(db.save_douyin_account_name(&"名".repeat(201)).is_err());
    assert_eq!(db.douyin_account_name().unwrap(), "甲子");
    drop(db);
    let reopened = Database::open(path);
    assert_eq!(reopened.douyin_account_name().unwrap(), "甲子");
    reopened
        .with_connection(|c| {
            assert_eq!(
                c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                    .unwrap(),
                MIGRATIONS.len() as u32
            );
            let saved: String = c
                .query_row(
                    "SELECT value FROM app_settings WHERE key='douyin_account_name'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(saved, "甲子");
            Ok(())
        })
        .unwrap();
}

#[test]
fn published_history_pages_and_searches_without_rechecking_archived_media() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("history.sqlite3"));
    let book = project(&db);
    for count in [20, 300, 3000] {
        db.with_connection(|c| {
            c.execute("WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n<?1)
                INSERT OR IGNORE INTO publish_tasks(id,project_id,title,description,tags,title_confirmed,covers_confirmed,status,created_at,updated_at)
                SELECT printf('%05d',n),?2,'标题'||n,'','',1,1,'published','now','now' FROM seq",
                rusqlite::params![count,book.id]).map_err(|e| e.to_string())?;
            c.execute("INSERT OR IGNORE INTO publish_records(publish_task_id,published_at,post_url,notes,created_at)
                SELECT id,'now','','','now' FROM publish_tasks", []).map_err(|e| e.to_string())?;
            Ok(())
        }).unwrap();
        let start = std::time::Instant::now();
        let page = db.list_publish_history("", 1).unwrap();
        eprintln!("{count} published rows, first page {:?}", start.elapsed());
        assert_eq!(page.items.len(), 20);
        assert_eq!(page.total, count);
        assert!(db.list_publish_queue(None).unwrap().is_empty());
    }
    assert_eq!(
        db.list_publish_history("", 2).unwrap().items[0].title,
        "标题21"
    );
    assert_eq!(db.list_publish_history("标题3000", 1).unwrap().matched, 1);
}

#[test]
fn publish_queue_rechecks_files_and_keeps_each_books_task_and_record() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let first_book = project(&db);
    let mut second_book_input = first_book.input.clone();
    second_book_input.title = "另一本书".into();
    let second_book = db.save_project(None, second_book_input).unwrap();
    let first = db.save_publish_task(None, input(&db, &first_book)).unwrap();
    db.prepare_publish_task(&first.id).unwrap();
    let second = db
        .save_publish_task(None, input(&db, &second_book))
        .unwrap();
    db.prepare_publish_task(&second.id).unwrap();
    db.record_publish_success(&second.id, record()).unwrap();
    let queue = db.list_publish_queue(None).unwrap();
    assert_eq!(queue.len(), 1);
    let history = db.list_publish_history("另一本", 1).unwrap();
    assert_eq!((history.total, history.matched), (1, 1));
    let item = &history.items[0];
    assert_eq!(item.id, second.id);
    assert_eq!(item.project_title, "另一本书");
    assert_eq!(item.project_id, second_book.id);
    assert_eq!(item.record.post_url, record().post_url);
    assert!(db
        .list_publish_history("没有结果", 1)
        .unwrap()
        .items
        .is_empty());
    assert!(db
        .list_publish_queue(Some(&[second.id]))
        .unwrap()
        .is_empty());
    let manifest = db.publish_snapshot(&first.id).unwrap();
    fs::remove_file(&manifest.landscape).unwrap();
    let queue = db.list_publish_queue(None).unwrap();
    assert_eq!(queue[0].task.id, first.id);
    assert_eq!(queue[0].task.status, "draft");
    assert_eq!(db.list_publish_history("", 1).unwrap().items[0].id, item.id);
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    db.restore_backup(&backup).unwrap();
    assert_eq!(
        serde_json::to_value(db.list_publish_queue(None).unwrap()).unwrap(),
        serde_json::to_value(queue).unwrap()
    );
}

#[test]
fn upload_snapshot_uses_selected_task_and_package_covers() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let task = db.save_publish_task(None, i.clone()).unwrap();
    assert!(db.publish_snapshot(&task.id).is_err());
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let snapshot = db.publish_snapshot(&task.id).unwrap();
    assert_eq!(snapshot.task_id, task.id);
    assert_eq!(snapshot.input, i);
    assert_eq!(snapshot.project_title, p.input.title);
    let pack = Path::new(ready.task_directory.as_ref().unwrap());
    assert_eq!(
        Path::new(&snapshot.landscape),
        pack.join("cover-landscape.png")
    );
    assert_eq!(
        Path::new(&snapshot.portrait),
        pack.join("cover-portrait.png")
    );
    assert_eq!(fs::read(&snapshot.video).unwrap(), PORTRAIT_VIDEO);

    let other = project(&db);
    let mut different = input(&db, &other);
    different.title = "另一本书的发布标题".into();
    let second = db.save_publish_task(None, different).unwrap();
    db.prepare_publish_task(&second.id).unwrap();
    assert_eq!(db.publish_snapshot(&task.id).unwrap(), snapshot);
    assert_ne!(
        db.publish_snapshot(&second.id).unwrap().video,
        snapshot.video
    );

    fs::write(pack.join("cover-landscape.png"), b"damaged").unwrap();
    assert!(db.publish_snapshot(&task.id).is_err());
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    db.prepare_publish_task(&task.id).unwrap();
    db.record_publish_success(&task.id, record()).unwrap();
    assert!(db.publish_snapshot(&task.id).is_err());
    assert_eq!(fs::read(&snapshot.video).unwrap(), PORTRAIT_VIDEO);
}

#[test]
fn incomplete_and_foreign_materials_cannot_be_ready() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let mut i = input(&db, &p);
    i.title_confirmed = false;
    i.covers_confirmed = false;
    let t = db.save_publish_task(None, i.clone()).unwrap();
    assert!(db.prepare_publish_task(&t.id).unwrap_err().contains("确认"));
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    i.title_confirmed = true;
    i.covers_confirmed = true;
    let other = project(&db);
    let mut foreign = i.clone();
    foreign.project_id = other.id;
    assert!(db.save_publish_task(None, foreign).is_err());
    let mut wrong = i.clone();
    wrong.landscape_cover_id = i.portrait_cover_id.clone();
    assert!(db.save_publish_task(None, wrong).is_err());
    i.title = "长".repeat(31);
    assert!(db.save_publish_task(Some(&t.id), i).is_err());
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].input.title,
        t.input.title
    );
}

#[test]
fn audio_and_final_video_checks_are_required() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let original = input(&db, &p);
    let mut missing_audio = original.clone();
    missing_audio.audio_asset_id = None;
    let task = db.save_publish_task(None, missing_audio).unwrap();
    assert!(db
        .prepare_publish_task(&task.id)
        .unwrap_err()
        .contains("音频成品"));
    let bad = Path::new(&p.workspace_path).join("不是成片.mp4");
    fs::write(&bad, b"not a video").unwrap();
    let mut bad_video = original;
    bad_video.video_asset_id = Some(
        db.link_asset(&p.id, bad.to_str().unwrap(), None, None)
            .unwrap(),
    );
    let task = db.save_publish_task(None, bad_video).unwrap();
    assert!(db
        .prepare_publish_task(&task.id)
        .unwrap_err()
        .contains("最终成片"));
}

#[test]
fn non_portrait_final_video_with_audio_can_be_ready() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let mut publish = input(&db, &p);
    let landscape = Path::new(&p.workspace_path).join("横版 成片.mp4");
    fs::write(&landscape, landscape_video()).unwrap();
    let metadata = crate::media::inspect(&landscape).unwrap();
    assert_eq!((metadata.width, metadata.height), (1920, 1080));
    assert!(metadata.has_audio);
    publish.video_asset_id = Some(
        db.link_asset(&p.id, landscape.to_str().unwrap(), None, None)
            .unwrap(),
    );
    let task = db.save_publish_task(None, publish).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    assert_eq!(ready.status, "ready");
    assert!(
        ready
            .checklist
            .iter()
            .find(|item| item.key == "video")
            .unwrap()
            .passed
    );
}

#[test]
fn package_is_complete_unique_and_preserves_sources_and_unicode() {
    let dir = tempfile::tempdir().unwrap();
    let dbpath = dir.path().join("db.sqlite3");
    let db = Database::open(dbpath.clone());
    let p = project(&db);
    let i = input(&db, &p);
    let t = db.save_publish_task(None, i.clone()).unwrap();
    let ready = db.prepare_publish_task(&t.id).unwrap();
    assert_eq!(ready.status, "ready");
    assert!(ready.checklist.iter().all(|c| c.passed));
    let pack = PathBuf::from(ready.task_directory.unwrap());
    assert_eq!(pack.file_name().unwrap(), "中文书籍-发布任务包");
    assert_eq!(fs::read_dir(&pack).unwrap().count(), 8);
    assert_eq!(
        fs::read_to_string(pack.join("description.txt")).unwrap(),
        i.description
    );
    assert_eq!(fs::read_to_string(pack.join("tags.txt")).unwrap(), i.tags);
    let video = fs::read_to_string(pack.join("video-path.txt")).unwrap();
    assert_eq!(fs::read(&video).unwrap(), PORTRAIT_VIDEO);
    assert!(!pack.join("中文 视频.mp4").exists());
    for (name, w, h) in [
        ("cover-landscape.png", 1440, 1080),
        ("cover-portrait.png", 1080, 1440),
    ] {
        let image = image::open(pack.join(name)).unwrap();
        assert_eq!((image.width(), image.height()), (w, h));
    }
    let next = db.prepare_publish_task(&t.id).unwrap();
    assert_eq!(
        Path::new(next.task_directory.as_ref().unwrap())
            .file_name()
            .unwrap(),
        "中文书籍-发布任务包 (2)"
    );
    assert_ne!(next.task_directory.as_deref(), pack.to_str());
    assert!(pack.is_dir());
    drop(db);
    let db = Database::open(dbpath);
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "ready"
    );
    db.delete_project(&p.id).unwrap();
    assert!(pack.is_dir());
    assert_eq!(fs::read(video).unwrap(), PORTRAIT_VIDEO);
}

#[test]
fn missing_relocated_changed_or_unlinked_materials_invalidate_ready_packages() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let task = db.save_publish_task(None, i.clone()).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let pack = PathBuf::from(ready.task_directory.unwrap());
    let source = Path::new(&p.workspace_path).join("中文 视频.mp4");
    let moved = Path::new(&p.workspace_path).join("移动.mp4");
    fs::rename(&source, &moved).unwrap();
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    assert!(db.prepare_publish_task(&task.id).is_err());
    db.link_asset(
        &p.id,
        moved.to_str().unwrap(),
        i.video_asset_id.as_deref(),
        None,
    )
    .unwrap();
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    let ready = db.prepare_publish_task(&task.id).unwrap();
    assert_eq!(ready.status, "ready");
    assert!(fs::read_to_string(
        Path::new(ready.task_directory.as_ref().unwrap()).join("video-path.txt")
    )
    .unwrap()
    .ends_with("移动.mp4"));
    fs::write(
        Path::new(ready.task_directory.as_ref().unwrap()).join("title.txt"),
        "外部编辑",
    )
    .unwrap();
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    db.prepare_publish_task(&task.id).unwrap();
    db.unlink_asset(i.video_asset_id.as_ref().unwrap()).unwrap();
    let current = db.list_publish_tasks(&p.id, None).unwrap().remove(0);
    assert!(current.input.video_asset_id.is_none());
    assert_eq!(current.status, "draft");
    assert!(pack.is_dir());
    assert_eq!(fs::read(moved).unwrap(), PORTRAIT_VIDEO);
}

#[test]
fn package_io_and_commit_failure_keep_draft_sources_and_previous_package() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let task = db.save_publish_task(None, i.clone()).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let previous = ready.task_directory.unwrap();
    db.with_connection(|c|{ c.execute_batch("CREATE TRIGGER fail_package BEFORE UPDATE ON publish_tasks WHEN NEW.status='ready' BEGIN SELECT RAISE(ABORT,'write rejected'); END;").unwrap(); Ok(()) }).unwrap();
    assert!(db
        .prepare_publish_task(&task.id)
        .unwrap_err()
        .contains("write rejected"));
    assert_eq!(
        fs::read_dir(Path::new(&p.workspace_path).join("publish"))
            .unwrap()
            .count(),
        1
    );
    assert!(Path::new(&previous).exists());
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "ready"
    );
    let mut edit = i;
    edit.title = "修改后".into();
    db.save_publish_task(Some(&task.id), edit).unwrap();
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    let source = Path::new(&p.workspace_path).join("中文 视频.mp4");
    assert_eq!(fs::read(source).unwrap(), PORTRAIT_VIDEO);
    let p2 = project(&db);
    let i2 = input(&db, &p2);
    let t2 = db.save_publish_task(None, i2).unwrap();
    fs::write(
        Path::new(&p2.workspace_path).join("publish"),
        b"existing file",
    )
    .unwrap();
    assert!(db.prepare_publish_task(&t2.id).is_err());
    assert_eq!(
        fs::read(Path::new(&p2.workspace_path).join("publish")).unwrap(),
        b"existing file"
    );
}

#[test]
fn corrupt_cover_is_rejected_without_ready_or_lost_draft() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let t = db.save_publish_task(None, i).unwrap();
    let covers = db.list_cover_versions(&p.id, None).unwrap();
    fs::write(covers[0].exported_path.as_ref().unwrap(), b"invalid PNG").unwrap();
    assert!(db.prepare_publish_task(&t.id).is_err());
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].status,
        "draft"
    );
    assert_eq!(
        db.list_publish_tasks(&p.id, None).unwrap()[0].input.title,
        t.input.title
    );
}

#[test]
fn changed_package_cover_with_same_size_cannot_remain_ready() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let task = db.save_publish_task(None, i).unwrap();
    for name in ["cover-landscape.png", "cover-portrait.png"] {
        let ready = db.prepare_publish_task(&task.id).unwrap();
        let copy = Path::new(ready.task_directory.as_ref().unwrap()).join(name);
        let original = fs::read(&copy).unwrap();
        let mut corrupt = original.clone();
        corrupt[0] ^= 0xff;
        fs::write(&copy, &corrupt).unwrap();
        assert_eq!(fs::metadata(&copy).unwrap().len(), original.len() as u64);
        let current = db.list_publish_tasks(&p.id, None).unwrap().remove(0);
        assert_eq!(current.status, "draft");
        assert!(
            !current
                .checklist
                .iter()
                .find(|c| c.key == "package")
                .unwrap()
                .passed
        );
        assert!(db.record_publish_success(&task.id, record()).is_err());
        assert_eq!(fs::read(&copy).unwrap(), corrupt);
        assert_eq!(db.list_cover_versions(&p.id, None).unwrap().len(), 2);
    }
    assert_eq!(db.prepare_publish_task(&task.id).unwrap().status, "ready");
}

#[test]
fn success_requires_confirmation_and_record_task_project_commit_together() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let i = input(&db, &p);
    let t = db.save_publish_task(None, i.clone()).unwrap();
    assert!(db.record_publish_success(&t.id, record()).is_err());
    db.prepare_publish_task(&t.id).unwrap();
    let mut denied = record();
    denied.confirmed = false;
    assert!(db.record_publish_success(&t.id, denied).is_err());
    let mut invalid = record();
    invalid.post_url = "javascript:alert(1)".into();
    assert!(db.record_publish_success(&t.id, invalid).is_err());
    let mut invalid = record();
    invalid.published_at = "invalid".into();
    assert!(db.record_publish_success(&t.id, invalid).is_err());
    db.with_connection(|c|{ c.execute_batch("CREATE TRIGGER fail_record BEFORE UPDATE ON publish_tasks WHEN NEW.status='published' BEGIN SELECT RAISE(ABORT,'transaction rejected'); END;").unwrap(); Ok(()) }).unwrap();
    assert!(db.record_publish_success(&t.id, record()).is_err());
    assert!(db.list_publish_tasks(&p.id, None).unwrap()[0]
        .record
        .is_none());
    assert_eq!(db.get_project(&p.id).unwrap().input.status, "draft");
    db.with_connection(|c| {
        c.execute_batch("DROP TRIGGER fail_record").unwrap();
        Ok(())
    })
    .unwrap();
    let done = db.record_publish_success(&t.id, record()).unwrap();
    assert_eq!(done.status, "published");
    assert_eq!(done.record.unwrap().notes, "用户确认");
    assert_eq!(db.get_project(&p.id).unwrap().input.status, "published");
    assert!(db.record_publish_success(&t.id, record()).is_err());
    assert!(db.save_publish_task(Some(&t.id), i).is_err());
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    db.delete_project(&p.id).unwrap();
    db.restore_backup(&backup).unwrap();
    let restored = db.list_publish_tasks(&p.id, None).unwrap();
    assert_eq!(restored[0].status, "published");
    assert_eq!(
        restored[0].record.as_ref().unwrap().post_url,
        record().post_url
    );
}

#[test]
fn v7_migration_old_backup_and_failure_preserve_v6_data() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("v6.sqlite3");
    let c = Connection::open(&old).unwrap();
    for sql in MIGRATIONS.iter().take(6) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("INSERT INTO m0_probe VALUES(1,'历史内容','原时间'); PRAGMA user_version=6;")
        .unwrap();
    drop(c);
    let before = fs::read(&old).unwrap();
    let current = dir.path().join("current.sqlite3");
    fs::copy(&old, &current).unwrap();
    let db = Database::open(current.clone());
    assert_eq!(db.read().unwrap().record.unwrap().updated_at, "原时间");
    let p = project(&db);
    let i = input(&db, &p);
    db.save_publish_task(None, i).unwrap();
    db.restore_backup(old.to_str().unwrap()).unwrap();
    assert!(db.list_projects("", "").unwrap().is_empty());
    assert_eq!(fs::read(&old).unwrap(), before);
    db.with_connection(|c| {
        assert_eq!(
            c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            MIGRATIONS.len() as u32
        );
        assert!(!c
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap());
        Ok(())
    })
    .unwrap();
    drop(db);
    let conflict = dir.path().join("conflict.sqlite3");
    fs::copy(&old, &conflict).unwrap();
    let c = Connection::open(&conflict).unwrap();
    c.execute_batch(
        "CREATE TABLE publish_records(original TEXT); INSERT INTO publish_records VALUES('keep');",
    )
    .unwrap();
    drop(c);
    assert!(Database::open(conflict.clone()).read().is_err());
    let c = Connection::open(conflict).unwrap();
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        6
    );
    assert_eq!(
        c.query_row("SELECT original FROM publish_records", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    assert!(!c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='publish_tasks')",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
}

#[test]
fn three_book_workflows_keep_writing_covers_packages_and_credentials_after_restore() {
    use super::{
        ai::{GenerationInput, SaveWritingInput},
        m2_tests::{model, Vault},
    };
    use crate::ai::WritingContent;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("books.sqlite3");
    let db = Database::open(path.clone());
    let vault = Vault::default();
    let provider = db
        .save_provider(None, model(), Some("M5-test-only-secret"), &vault)
        .unwrap()
        .provider;
    let mut expected = Vec::new();
    for title in ["论语", "西游记", "朝花夕拾"] {
        let mut p = project(&db);
        p.input.title = title.into();
        let p = db.save_project(Some(&p.id), p.input).unwrap();
        let generation = GenerationInput {
            cover_template_id: None,
            chapter_id: None,
            source_snapshot: None,

            project_id: p.id.clone(),
            provider_id: provider.id.clone(),
            revision: None,
        };
        let task = db.start_generation(generation.clone()).unwrap();
        db.prepare_generation(&task).unwrap();
        let content = WritingContent::Publishing {
            title: format!("一起读《{title}》"),
            description: format!("读《{title}》\n从原书出发。"),
            tags: format!("#读书 #{title} #经典阅读"),
            narration_script: "完整正式讲稿。".into(),
            audio_prompt: format!("请以《{title}》原书为来源。"),
            cover_title: format!("一起读《{title}》"),
            cover_subtitle: "从书中看见生活".into(),
            cover_prompt_landscape: format!("横版 4:3，《{title}》的主题，无字背景。").into(),
            cover_prompt_portrait: format!("竖版 3:4，《{title}》的主题，纵向构图，无字背景。")
                .into(),
            cover_prompt_widescreen: format!("横版 16:9，《{title}》的主题，宽屏构图，无字背景。"),
            cover_design: None,
        };
        let first = db
            .finish_generation(&task, &generation, content.clone(), "test")
            .unwrap();
        db.save_writing(SaveWritingInput {
            chapter_id: None,

            project_id: p.id.clone(),
            kind: "publishing".into(),
            content,
            based_on: Some(first.id),
            is_confirmed: true,
        })
        .unwrap();
        let failed = db.start_generation(generation).unwrap();
        db.prepare_generation(&failed).unwrap();
        db.end_generation(&failed, "failed", "timeout", "模型请求超时")
            .unwrap();
        let writing = db.list_versions(&p.id, "publishing", None).unwrap();
        assert_eq!(writing.len(), 2);
        let mut i = input(&db, &p);
        if let WritingContent::Publishing {
            title,
            description,
            tags,
            ..
        } = &writing[0].content
        {
            i.title = title.clone();
            i.description = description.clone();
            i.tags = tags.clone();
        }
        let publish = db.save_publish_task(None, i).unwrap();
        db.prepare_publish_task(&publish.id).unwrap();
        expected.push((
            p.id.clone(),
            serde_json::to_value(writing).unwrap(),
            serde_json::to_value(db.list_cover_versions(&p.id, None).unwrap()).unwrap(),
            serde_json::to_value(db.list_publish_tasks(&p.id, None).unwrap()).unwrap(),
        ));
    }
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    assert!(!fs::read(&backup)
        .unwrap()
        .windows(b"M5-test-only-secret".len())
        .any(|s| s == b"M5-test-only-secret"));
    for (id, ..) in &expected {
        db.delete_project(id).unwrap();
    }
    let recovery = db.restore_backup(&backup).unwrap();
    assert!(Path::new(&recovery).is_file());
    drop(db);
    let db = Database::open(path);
    assert_eq!(
        db.list_providers(&vault).unwrap()[0].credential_status,
        "available"
    );
    for (id, writing, covers, tasks) in expected {
        assert_eq!(
            serde_json::to_value(db.list_versions(&id, "publishing", None).unwrap()).unwrap(),
            writing
        );
        assert_eq!(
            serde_json::to_value(db.list_cover_versions(&id, None).unwrap()).unwrap(),
            covers
        );
        assert_eq!(
            serde_json::to_value(db.list_publish_tasks(&id, None).unwrap()).unwrap(),
            tasks
        );
        assert_eq!(db.list_ai_tasks(&id, None).unwrap().len(), 2);
        let video = db
            .list_assets(&id, None)
            .unwrap()
            .into_iter()
            .find(|asset| asset.asset_type == "video")
            .unwrap();
        assert_eq!(fs::read(&video.file_path).unwrap(), PORTRAIT_VIDEO);
    }
}

#[test]
fn kuaishou_schedule_enforces_one_hour_to_twelve_days_while_allowing_historical_records() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("ks-schedule.sqlite3"));
    let p = project(&db);
    let mut base = input(&db, &p);
    base.platform = "kuaishou".into();

    let offset = |modifier: &str| {
        db.with_connection(|c| {
            c.query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:00+08:00','now',?1,'+8 hours')",
                [modifier],
                |r| r.get::<_, String>(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap()
    };

    let too_soon = offset("+30 minutes");
    let mut bad_soon = base.clone();
    bad_soon.scheduled_at = Some(too_soon);
    assert!(db
        .save_publish_task(None, bad_soon)
        .unwrap_err()
        .contains("1 小时后"));

    let too_far = offset("+13 days");
    let mut bad_far = base.clone();
    bad_far.scheduled_at = Some(too_far);
    assert!(db
        .save_publish_task(None, bad_far)
        .unwrap_err()
        .contains("12 天"));

    let end_of_day_12: String = db
        .with_connection(|c| {
            c.query_row(
                "SELECT strftime('%Y-%m-%dT23:59:00+08:00','now','+8 hours','+12 days')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    let mut valid_day_12 = base.clone();
    valid_day_12.scheduled_at = Some(end_of_day_12);
    assert!(db.save_publish_task(None, valid_day_12).is_ok());

    let start_of_day_13: String = db
        .with_connection(|c| {
            c.query_row(
                "SELECT strftime('%Y-%m-%dT00:00:00+08:00','now','+8 hours','+13 days')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    let mut bad_day_13 = base.clone();
    bad_day_13.scheduled_at = Some(start_of_day_13);
    assert!(db
        .save_publish_task(None, bad_day_13)
        .unwrap_err()
        .contains("12 天"));

    let two_hours = offset("+2 hours");
    let mut valid_short = base.clone();
    valid_short.scheduled_at = Some(two_hours);
    assert!(db.save_publish_task(None, valid_short).is_ok());

    let eleven_days = offset("+11 days");
    let mut valid_long = base;
    valid_long.scheduled_at = Some(eleven_days);
    let saved = db.save_publish_task(None, valid_long).unwrap();
    let ready = db.prepare_publish_task(&saved.id).unwrap();

    // Simulate a task whose schedule is now far outside the window; listing and recording still succeed.
    let package = Path::new(ready.task_directory.as_deref().unwrap());
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(package.join("manifest.json")).unwrap()).unwrap();
    let old_iso = "2020-01-01T12:00:00+08:00";
    let old_settings = fs::read_to_string(package.join("publish-settings.txt"))
        .unwrap()
        .replace(saved.input.scheduled_at.as_deref().unwrap(), old_iso);
    fs::write(package.join("publish-settings.txt"), old_settings).unwrap();
    manifest["input"]["scheduledAt"] = serde_json::json!(old_iso);
    fs::write(
        package.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    db.with_connection(|c| {
        c.execute(
            "UPDATE publish_tasks SET scheduled_at=?1 WHERE id=?2",
            rusqlite::params![old_iso, saved.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();

    let listed = db
        .list_publish_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|task| task.id == saved.id)
        .unwrap();
    assert_eq!(listed.status, "ready");
    assert!(db.publish_snapshot(&saved.id).is_err());
    let mut success = record();
    success.post_url = "https://www.kuaishou.com/short-video/range-test".into();
    assert_eq!(
        db.record_publish_success(&saved.id, success)
            .unwrap()
            .status,
        "published"
    );
}

#[test]
fn kuaishou_interaction_settings_persist_reject_douyin_and_survive_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ks-interactions.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let base = input(&db, &p);

    let mut bad_douyin_duet = base.clone();
    bad_douyin_duet.kuaishou_allow_duet = false;
    assert!(db.save_publish_task(None, bad_douyin_duet).is_err());

    let mut bad_douyin_nearby = base.clone();
    bad_douyin_nearby.kuaishou_show_nearby = false;
    assert!(db.save_publish_task(None, bad_douyin_nearby).is_err());

    let mut default_ks = base.clone();
    default_ks.platform = "kuaishou".into();
    let default_task = db.save_publish_task(None, default_ks).unwrap();
    assert!(default_task.input.kuaishou_allow_duet);
    assert!(default_task.input.allow_download);
    assert!(default_task.input.kuaishou_show_nearby);
    let default_ready = db.prepare_publish_task(&default_task.id).unwrap();
    let default_settings = fs::read_to_string(
        Path::new(default_ready.task_directory.as_deref().unwrap()).join("publish-settings.txt"),
    )
    .unwrap();
    assert!(!default_settings.contains("互动设置："));

    let mut custom_ks = base;
    custom_ks.platform = "kuaishou".into();
    custom_ks.kuaishou_allow_duet = false;
    custom_ks.allow_download = false;
    custom_ks.kuaishou_show_nearby = false;
    let task = db.save_publish_task(None, custom_ks.clone()).unwrap();
    let ready = db.prepare_publish_task(&task.id).unwrap();
    let settings = fs::read_to_string(
        Path::new(ready.task_directory.as_deref().unwrap()).join("publish-settings.txt"),
    )
    .unwrap();
    assert!(settings.contains("互动设置：禁止拍同框 / 禁止下载 / 不展示同城页"));
    assert_eq!(db.publish_snapshot(&task.id).unwrap().input, custom_ks);

    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    drop(db);
    let db = Database::open(path);
    let restored = db
        .list_publish_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|item| item.id == task.id)
        .unwrap();
    assert_eq!(restored.input, custom_ks);
    db.restore_backup(&backup).unwrap();
    let after_backup = db
        .list_publish_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|item| item.id == task.id)
        .unwrap();
    assert_eq!(after_backup.input, custom_ks);
    assert_eq!(after_backup.status, "ready");
}

#[test]
fn kuaishou_publish_preset_validates_persists_tracks_latest_schedule_and_clears() {
    use super::publishing::KuaishouPublishPreset;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ks-preset.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    assert_eq!(db.kuaishou_publish_defaults().unwrap().preset, None);

    let invalid_time = KuaishouPublishPreset {
        visibility: "public".into(),
        allow_download: false,
        kuaishou_allow_duet: true,
        kuaishou_show_nearby: true,
        kuaishou_collection: Some("读书合集".into()),
        publish_mode: "scheduled".into(),
        scheduled_time: Some("25:99".into()),
    };
    assert!(db.save_kuaishou_publish_preset(Some(invalid_time)).is_err());

    let preset = KuaishouPublishPreset {
        visibility: "friends".into(),
        allow_download: false,
        kuaishou_allow_duet: true,
        kuaishou_show_nearby: false,
        kuaishou_collection: Some("  三国演义  ".into()),
        publish_mode: "scheduled".into(),
        scheduled_time: Some("20:30".into()),
    };
    let saved = db
        .save_kuaishou_publish_preset(Some(preset))
        .unwrap()
        .unwrap();
    assert_eq!(saved.kuaishou_collection.as_deref(), Some("三国演义"));

    let immediate = db
        .save_kuaishou_publish_preset(Some(KuaishouPublishPreset {
            publish_mode: "immediate".into(),
            ..saved.clone()
        }))
        .unwrap()
        .unwrap();
    assert!(immediate.scheduled_time.is_none());
    db.save_kuaishou_publish_preset(Some(saved.clone()))
        .unwrap();

    let offset_time = |days: &str, hhmm: &str| {
        db.with_connection(|c| {
            c.query_row(
                &format!("SELECT strftime('%Y-%m-%dT{hhmm}:00+08:00','now','+8 hours','{days}')"),
                [],
                |r| r.get::<_, String>(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap()
    };
    let earlier_schedule = offset_time("+2 days", "20:30");
    let later_schedule = offset_time("+5 days", "20:30");
    let mut base = input(&db, &p);
    base.platform = "kuaishou".into();
    let mut earlier = base.clone();
    earlier.scheduled_at = Some(earlier_schedule);
    let earlier_task = db.save_publish_task(None, earlier).unwrap();
    let mut later = base;
    later.scheduled_at = Some(later_schedule.clone());
    db.save_publish_task(None, later).unwrap();

    // Recording an earlier published task must not rewind last_scheduled_at.
    db.prepare_publish_task(&earlier_task.id).unwrap();
    let mut success = record();
    success.post_url = "https://www.kuaishou.com/short-video/earlier".into();
    db.record_publish_success(&earlier_task.id, success)
        .unwrap();

    let defaults = db.kuaishou_publish_defaults().unwrap();
    assert_eq!(defaults.preset.as_ref(), Some(&saved));
    assert_eq!(
        defaults.last_scheduled_at.as_deref(),
        Some(later_schedule.as_str())
    );

    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    drop(db);
    let db = Database::open(path);
    assert_eq!(
        db.kuaishou_publish_defaults().unwrap().preset,
        Some(saved.clone())
    );
    db.save_kuaishou_publish_preset(None).unwrap();
    assert_eq!(db.kuaishou_publish_defaults().unwrap().preset, None);
    db.restore_backup(&backup).unwrap();
    assert_eq!(db.kuaishou_publish_defaults().unwrap().preset, Some(saved));
}
