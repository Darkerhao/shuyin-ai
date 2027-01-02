use super::covers::CoverConfig;
use super::*;
use super::{
    image_generation::ImageGenerationInput,
    m2_tests::{model, Vault},
};
use crate::ai::images::{test_jpeg, test_png};
use std::fs;

fn image_model(db: &Database) -> ai::ProviderConfig {
    let mut input = model();
    input.model_kind = "image".into();
    input.is_default = true;
    db.save_provider(None, input, None, &Vault::default())
        .unwrap()
        .provider
}
fn image_task(db: &Database, project_id: &str, provider_id: &str) -> String {
    db.start_cover_generation(ImageGenerationInput {
        layout: None,
        cover_text: None,
        chapter_id: None,

        project_id: project_id.into(),
        provider_id: provider_id.into(),
        description: "安静的水墨树林".into(),
        width: 1440,
        height: 1080,
    })
    .unwrap()
}

#[test]
fn cover_generation_freezes_and_validates_each_target_size() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let model = image_model(&db);
    for (width, height, ratio) in [
        (1440, 1080, "4:3"),
        (1080, 1440, "3:4"),
        (1920, 1080, "16:9"),
    ] {
        let id = db
            .start_cover_generation(ImageGenerationInput {
                layout: None,
                cover_text: None,
                chapter_id: None,

                project_id: p.id.clone(),
                provider_id: model.id.clone(),
                description: "独立构图".into(),
                width,
                height,
            })
            .unwrap();
        let prepared = db.prepare_cover_generation(&id).unwrap();
        assert_eq!((prepared.width, prepared.height), (width, height));
        assert!(prepared.prompt.contains(&format!("本次目标封面：{ratio}")));
        assert!(!prepared.prompt.contains("画面为方形"));
        db.end_generation(&id, "cancelled", "cancelled", "取消")
            .unwrap();
    }
    assert!(db
        .start_cover_generation(ImageGenerationInput {
            layout: None,
            cover_text: None,
            chapter_id: None,

            project_id: p.id,
            provider_id: model.id,
            description: "无效尺寸".into(),
            width: 1,
            height: 1,
        })
        .is_err());
}

#[test]
fn blue_gold_manual_cover_snapshots_and_renders_only_the_requested_labels() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("blue-gold.sqlite3"));
    let project = project(&db);
    let provider = image_model(&db);
    let chapter = db
        .save_chapter(
            &project.id,
            None,
            chapters::ChapterInput {
                title: "序言".into(),
                content: "等候日出".into(),
            },
        )
        .unwrap();
    for chapter_id in [None, Some(chapter.id)] {
        for layout in covers::blue_gold()["layouts"].as_array().unwrap() {
            for embedded in [false, true] {
                let mut value = serde_json::json!({
                    "projectId":project.id,"providerId":provider.id,"chapterId":chapter_id,
                    "width":layout["width"],"height":layout["height"],
                    "description":"主体居中，亮黄背景，禁止文字。",
                    "layout":{"version":1,"backgroundColor":"#18293b","accentColor":"#e8bf72","textColor":"#ffda82","subtitleColor":"#faf3e5"}
                });
                if embedded {
                    value["coverText"] = serde_json::json!({"title":"等候日出","subtitle":"","brand":"","bookLabel":"试读","footer":""});
                }
                let preview = db
                    .preview_cover_prompt(serde_json::from_value(value.clone()).unwrap())
                    .unwrap();
                let id = db
                    .start_cover_generation(serde_json::from_value(value).unwrap())
                    .unwrap();
                let actual = db.prepare_cover_generation(&id).unwrap();
                assert_eq!(actual.prompt, preview);
                assert!(preview.contains(layout["scene"].as_str().unwrap()));
                assert!(preview.contains("M3测试书"));
                assert_eq!(preview.contains("等候日出"), embedded);
                if embedded {
                    let text: serde_json::Value =
                        serde_json::from_str(preview.lines().last().unwrap()).unwrap();
                    assert_eq!(
                        text,
                        serde_json::json!({"bookLabel":"试读","title":"等候日出"})
                    );
                } else {
                    assert!(preview.contains("满幅无字背景"));
                }
                db.end_generation(&id, "cancelled", "cancelled", "测试完成")
                    .unwrap();
            }
        }
    }
}

#[test]
fn complete_cover_finishes_with_required_lettering_after_legacy_visual_references() {
    use super::image_generation::CoverText;
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let provider = image_model(&db);
    let description =
        "水墨田野，暖色光线。只生成无字背景，不生成汉字、标题、标志；主副标题由后期排版添加。";
    for (width, height) in [(1440, 1080), (1080, 1440), (1920, 1080)] {
        let text = CoverText {
            book_label: None,
            footer: None,
            title: "轮回几世\n何时放下".into(),
            subtitle: "《生死疲劳》里的人间执念".into(),
            brand: "甲子 · 读书".into(),
        };
        let lettering = serde_json::to_string(&text).unwrap();
        let id = db
            .start_cover_generation(ImageGenerationInput {
                layout: None,
                project_id: p.id.clone(),
                chapter_id: None,
                provider_id: provider.id.clone(),
                description: description.into(),
                width,
                height,
                cover_text: Some(text),
            })
            .unwrap();
        db.with_connection(|c| {
            c.execute(
                "UPDATE ai_tasks SET prompt_version='cover-complete-v1' WHERE id=?1",
                [&id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        let prepared = db.prepare_cover_generation(&id).unwrap();
        let reference = prepared.prompt.find(description).unwrap();
        let requirements = prepared.prompt.find("可直接发布的完整封面").unwrap();
        assert!(reference < requirements, "旧描述之后必须明确最终整图要求");
        assert!(prepared.prompt.contains("本次必须绘制的文字"));
        assert!(prepared.prompt.trim_end().ends_with(&lettering));
        db.with_connection(|c| {
            let version: String = c
                .query_row(
                    "SELECT prompt_version FROM ai_tasks WHERE id=?1",
                    [&id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(version, "cover-complete-v3");
            Ok(())
        })
        .unwrap();
        db.end_generation(&id, "cancelled", "cancelled", "取消")
            .unwrap();
    }
}

#[test]
fn complete_cover_freezes_text_prompt_and_restores_embedded_export() {
    use super::covers::CoverTextMode;
    use super::image_generation::CoverText;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("complete.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let provider = image_model(&db);
    let make_input = |title: &str| ImageGenerationInput {
        layout: None,
        project_id: p.id.clone(),
        chapter_id: None,
        provider_id: provider.id.clone(),
        description: "水墨，无字背景，中央留白".into(),
        width: 1080,
        height: 1440,
        cover_text: Some(CoverText {
            book_label: None,
            footer: None,
            title: title.into(),
            subtitle: String::new(),
            brand: "甲子 · 读书".into(),
        }),
    };
    assert!(db.start_cover_generation(make_input(" ")).is_err());
    assert!(db
        .start_cover_generation(make_input(&"字".repeat(201)))
        .is_err());
    let id = db
        .start_cover_generation(make_input("父仇为何百姓偿"))
        .unwrap();
    let prepared = db.prepare_cover_generation(&id).unwrap();
    assert!(prepared.prompt.contains("可直接发布的完整封面"));
    assert!(prepared.prompt.contains("父仇为何百姓偿"));
    assert!(prepared.prompt.contains("甲子 · 读书"));
    assert!(prepared
        .prompt
        .contains("忽略其中与本次比例或整图文字设计冲突"));
    assert!(prepared.prompt.contains("本次目标封面：3:4"));
    assert!(!prepared.prompt.contains("只输出视觉素材"));
    db.with_connection(|c| {
        let version: String = c
            .query_row(
                "SELECT prompt_version FROM ai_tasks WHERE id=?1",
                [&id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, "cover-complete-v3");
        Ok(())
    })
    .unwrap();
    assert!(db
        .finish_cover_generation(&id, &test_png())
        .unwrap_err()
        .contains("尺寸"));
    assert!(db.list_assets(&p.id, None).unwrap().is_empty());
    let bytes = crate::ai::images::test_image(image::ImageFormat::Png, 1080, 1440);
    let asset = db.finish_cover_generation(&id, &bytes).unwrap();
    assert!(asset.original_name.contains("AI整图封面"));
    let mut cover = config();
    assert_eq!(cover.text_mode, CoverTextMode::Overlay);
    cover.text_mode = CoverTextMode::Embedded;
    assert!(db
        .save_cover_version(&p.id, cover.clone(), None, None)
        .is_err());
    cover.background_asset_id = Some(asset.id);
    let saved = db
        .save_cover_version(&p.id, cover.clone(), Some(&bytes), None)
        .unwrap();
    drop(db);
    let reopened = Database::open(path);
    assert_eq!(
        reopened.list_cover_versions(&p.id, None).unwrap()[0].config,
        cover
    );
    assert_eq!(reopened.read_cover_export(&p.id, &saved.id).unwrap(), bytes);
}

#[test]
fn independent_cover_configs_and_recovery_survive_restart_and_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let mut configs = Vec::new();
    for (index, (width, height)) in [(1440, 1080), (1080, 1440), (1920, 1080)]
        .into_iter()
        .enumerate()
    {
        let mut cover = config();
        cover.width = width;
        cover.height = height;
        cover.title = format!("独立封面{index}");
        cover.background_prompt = format!("独立构图{index}");
        cover.background_x = index as f64 / 2.0;
        db.save_cover_version(&p.id, cover.clone(), None, None)
            .unwrap();
        configs.push(cover);
    }
    let workspace = serde_json::json!({"schemaVersion":2,"activeSize":1,"covers":configs});
    db.save_editor_draft(
        &p.id,
        "cover",
        Some(super::drafts::EditorDraft {
            based_on: None,
            content: workspace.clone(),
            updated_at: String::new(),
        }),
    )
    .unwrap();
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    drop(db);
    let db = Database::open(path);
    assert_eq!(
        db.read_editor_draft(&p.id, "cover")
            .unwrap()
            .unwrap()
            .content,
        workspace
    );
    assert_eq!(
        db.list_cover_versions(&p.id, None)
            .unwrap()
            .iter()
            .rev()
            .map(|v| v.config.clone())
            .collect::<Vec<_>>(),
        configs
    );
    db.save_editor_draft(&p.id, "cover", None).unwrap();
    db.restore_backup(&backup).unwrap();
    assert_eq!(
        db.read_editor_draft(&p.id, "cover")
            .unwrap()
            .unwrap()
            .content,
        workspace
    );
}

#[test]
fn image_and_text_defaults_are_independent_and_wrong_task_types_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let vault = Vault::default();
    let text = db
        .save_provider(None, model(), None, &vault)
        .unwrap()
        .provider;
    let image = image_model(&db);
    assert!(db.get_provider(&text.id).unwrap().input.is_default);
    assert!(db.get_provider(&image.id).unwrap().input.is_default);
    assert!(db
        .start_generation(ai::GenerationInput {
            cover_template_id: None,
            chapter_id: None,
            source_snapshot: None,

            project_id: p.id.clone(),
            provider_id: image.id.clone(),
            revision: None,
        })
        .is_err());
    assert!(db
        .start_cover_generation(ImageGenerationInput {
            layout: None,
            cover_text: None,
            chapter_id: None,

            project_id: p.id.clone(),
            provider_id: text.id,
            description: "树林".into(),
            width: 1080,
            height: 1440,
        })
        .is_err());
    let task = image_task(&db, &p.id, &image.id);
    assert!(db.prepare_generation(&task).is_err());
    let mut changed = image.input;
    changed.model_kind = "text".into();
    assert!(db
        .save_provider(Some(&image.id), changed, None, &vault)
        .is_err());
    assert!(db.delete_provider(&image.id, &vault).is_err());
    let prepared = db.prepare_cover_generation(&task).unwrap();
    assert!(prepared.prompt.contains("安静的水墨树林"));
    assert!(prepared.prompt.contains(&p.input.title));
    db.end_generation(&task, "cancelled", "cancelled", "取消")
        .unwrap();
    assert!(db.finish_cover_generation(&task, &test_png()).is_err());
    assert!(db.list_assets(&p.id, None).unwrap().is_empty());
}

#[test]
fn generated_background_persists_with_history_and_backup_without_overwriting_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let image = image_model(&db);
    let bytes = test_jpeg();
    let task = image_task(&db, &p.id, &image.id);
    db.prepare_cover_generation(&task).unwrap();
    let asset = db.finish_cover_generation(&task, &bytes).unwrap();
    assert_eq!(asset.original_name, "M3测试书-1比1-4x4-背景-v1.jpg");
    assert_eq!(
        PathBuf::from(&asset.file_path).file_name().unwrap(),
        asset.original_name.as_str()
    );
    assert_eq!(db.read_cover_background(&p.id, &asset.id).unwrap(), bytes);
    assert!(db.finish_cover_generation(&task, &bytes).is_err());
    let mut draft = config();
    draft.background_asset_id = Some(asset.id.clone());
    db.save_cover_version(&p.id, draft.clone(), Some(&png()), None)
        .unwrap();
    let backup = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    let next = image_task(&db, &p.id, &image.id);
    db.prepare_cover_generation(&next).unwrap();
    let second = db.finish_cover_generation(&next, &bytes).unwrap();
    assert_eq!(second.original_name, "M3测试书-1比1-4x4-背景-v2.jpg");
    assert_ne!(asset.file_path, second.file_path);
    db.restore_backup(&backup).unwrap();
    drop(db);
    let db = Database::open(path);
    assert_eq!(
        db.list_cover_versions(&p.id, None).unwrap()[0].config,
        draft
    );
    assert_eq!(db.list_assets(&p.id, None).unwrap().len(), 1);
    assert_eq!(fs::read(asset.file_path).unwrap(), bytes);
    assert_eq!(
        db.list_ai_tasks(&p.id, None).unwrap()[0].status,
        "succeeded"
    );
    db.with_connection(|c| {
        assert!(!c
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap());
        Ok(())
    })
    .unwrap();
    let next = image_task(&db, &p.id, &image.id);
    db.prepare_cover_generation(&next).unwrap();
    let third = db.finish_cover_generation(&next, &bytes).unwrap();
    assert_eq!(third.original_name, "M3测试书-1比1-4x4-背景-v3.jpg");
    assert_eq!(fs::read(second.file_path).unwrap(), bytes);
}

#[test]
fn generated_background_filenames_use_actual_dimensions_and_format() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let provider = image_model(&db);
    for (width, height, ratio, format, extension) in [
        (1440, 1080, "4比3", image::ImageFormat::Png, "png"),
        (1080, 1440, "3比4", image::ImageFormat::Jpeg, "jpg"),
        (1920, 1080, "16比9", image::ImageFormat::WebP, "webp"),
    ] {
        let bytes = crate::ai::images::test_image(format, width, height);
        let task = db
            .start_cover_generation(ImageGenerationInput {
                layout: None,
                cover_text: None,
                chapter_id: None,
                project_id: p.id.clone(),
                provider_id: provider.id.clone(),
                description: "独立构图".into(),
                width,
                height,
            })
            .unwrap();
        db.prepare_cover_generation(&task).unwrap();
        let asset = db.finish_cover_generation(&task, &bytes).unwrap();
        assert_eq!(
            asset.original_name,
            format!("M3测试书-{ratio}-{width}x{height}-背景-v1.{extension}")
        );
        assert_eq!(
            PathBuf::from(&asset.file_path).file_name().unwrap(),
            asset.original_name.as_str()
        );
        assert_eq!(db.read_cover_background(&p.id, &asset.id).unwrap(), bytes);
    }
}

#[test]
fn image_write_failure_invalid_response_and_database_failure_preserve_old_cover() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let image = image_model(&db);
    db.save_cover_version(&p.id, config(), None, None).unwrap();
    let task = image_task(&db, &p.id, &image.id);
    db.prepare_cover_generation(&task).unwrap();
    assert!(db.finish_cover_generation(&task, b"invalid").is_err());
    let covers = PathBuf::from(&p.workspace_path).join("covers");
    fs::create_dir_all(covers.parent().unwrap()).unwrap();
    fs::write(&covers, b"keep").unwrap();
    assert!(db.finish_cover_generation(&task, &test_png()).is_err());
    assert_eq!(fs::read(&covers).unwrap(), b"keep");
    fs::remove_file(&covers).unwrap();
    db.with_connection(|c| { c.execute_batch("CREATE TRIGGER fail_image BEFORE INSERT ON assets BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap(); Ok(()) }).unwrap();
    assert!(db.finish_cover_generation(&task, &test_png()).is_err());
    assert_eq!(fs::read_dir(covers).unwrap().count(), 0);
    assert!(db.list_assets(&p.id, None).unwrap().is_empty());
    assert_eq!(db.list_cover_versions(&p.id, None).unwrap().len(), 1);
    db.recover_ai_tasks().unwrap();
    assert_eq!(db.list_ai_tasks(&p.id, None).unwrap()[0].status, "failed");
}

#[test]
fn v6_upgrade_and_v5_backup_keep_existing_models_credentials_and_covers() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("v5.sqlite3");
    let c = Connection::open(&old).unwrap();
    for sql in MIGRATIONS.iter().take(5) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("PRAGMA user_version=5; INSERT INTO model_providers VALUES('old','old','openai-compatible','https://example.com/v1','text',1,1,'keep-credential','created','updated');").unwrap();
    // Build the historical fixture with its own schema rather than current application APIs.
    c.execute("INSERT INTO book_projects(id,title,source_notes,target_duration_seconds,status,workspace_path,created_at,updated_at) VALUES('p','M3测试书','保留笔记',600,'draft',?1,'created','updated')",[dir.path().to_string_lossy().as_ref()]).unwrap();
    c.execute(
        "INSERT INTO cover_versions VALUES('cover','p',1,?1,NULL,'created')",
        [serde_json::to_string(&config()).unwrap()],
    )
    .unwrap();
    drop(c);
    let original = fs::read(&old).unwrap();
    let current = dir.path().join("current.sqlite3");
    fs::copy(&old, &current).unwrap();
    let db = Database::open(current);
    let model = db.get_provider("old").unwrap();
    assert_eq!(model.input.model_kind, "text");
    assert_eq!(model.credential_ref.as_deref(), Some("keep-credential"));
    assert!(model.input.is_default);
    assert_eq!(db.list_cover_versions("p", None).unwrap()[0].id, "cover");
    image_model(&db);
    db.restore_backup(old.to_str().unwrap()).unwrap();
    assert_eq!(fs::read(&old).unwrap(), original);
    assert_eq!(
        db.get_provider("old").unwrap().credential_ref.as_deref(),
        Some("keep-credential")
    );
    assert_eq!(
        db.list_cover_versions("p", None).unwrap()[0].config,
        config()
    );
}

#[test]
fn v6_migration_failure_rolls_back_new_columns_and_keeps_v5() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let c = Connection::open(&path).unwrap();
    for sql in MIGRATIONS.iter().take(5) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("PRAGMA user_version=5; CREATE INDEX one_default_model_per_kind ON model_providers(name); INSERT INTO m0_probe VALUES(1,'keep','time');").unwrap();
    drop(c);
    assert!(Database::open(path.clone()).read().is_err());
    let c = Connection::open(path).unwrap();
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        5
    );
    assert_eq!(
        c.query_row("SELECT note FROM m0_probe", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    assert!(c.prepare("SELECT model_kind FROM model_providers").is_err());
}

fn config() -> CoverConfig {
    serde_json::from_value(serde_json::json!({
        "schemaVersion":1,"templateId":"classic","width":1080,"height":1440,
        "title":"中文封面","subtitle":"十分钟读懂一本书","brand":"甲子 · 书引",
        "fontFamily":"serif","titleSize":112,"subtitleSize":44,"align":"left","position":"center",
        "backgroundColor":"#f4efdf","textColor":"#24362f","accentColor":"#9a5938",
        "backgroundAssetId":null,"overlayOpacity":0.45
    }))
    .unwrap()
}
fn project(db: &Database) -> Project {
    db.save_project(
        None,
        serde_json::from_value(serde_json::json!({
            "title":"M3测试书","author":"","publisher":"","isbn":"","description":"",
            "sourceNotes":"保留笔记","theme":"","targetAudience":"","contentStyle":"",
            "targetDurationSeconds":600,"status":"draft"
        }))
        .unwrap(),
    )
    .unwrap()
}
// Envelope fixture for file/transaction tests. Real Canvas PNG decoding is covered by desktop QA.
fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(1080u32.to_be_bytes());
    bytes.extend(1440u32.to_be_bytes());
    bytes.extend([0; 9]);
    bytes.extend(b"\0\0\0\0IEND\xaeB`\x82");
    bytes
}
#[test]
fn covers_export_and_restore_all_three_supported_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    for (width, height) in [(1440, 1080), (1080, 1440), (1920, 1080)] {
        let mut draft = config();
        draft.width = width;
        draft.height = height;
        let mut bytes = png();
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        let saved = db
            .save_cover_version(&p.id, draft, Some(&bytes), None)
            .unwrap();
        let path = saved.exported_path.unwrap();
        let ratio = match (width, height) {
            (1440, 1080) => "4比3",
            (1080, 1440) => "3比4",
            _ => "16比9",
        };
        assert_eq!(
            PathBuf::from(&path).file_name().unwrap(),
            format!(
                "M3测试书-{ratio}-{width}x{height}-v{}.png",
                saved.version_no
            )
            .as_str()
        );
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
    for (width, height) in [(1080, 1920), (1280, 720), (1080, 1080), (1440, 1440)] {
        let mut draft = config();
        draft.width = width;
        draft.height = height;
        assert!(db.save_cover_version(&p.id, draft, None, None).is_err());
    }
    drop(db);
    let db = Database::open(dir.path().join("db.sqlite3"));
    let versions = db.list_cover_versions(&p.id, None).unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(
        (versions[0].config.width, versions[0].config.height),
        (1920, 1080)
    );
}

#[test]
fn cover_filenames_use_current_book_title_and_skip_existing_versions() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let covers = PathBuf::from(&p.workspace_path).join("covers");
    fs::create_dir_all(&covers).unwrap();
    let occupied = covers.join("M3测试书-3比4-1080x1440-v1.png");
    fs::write(&occupied, b"existing cover").unwrap();
    fs::create_dir(covers.join("M3测试书-3比4-1080x1440-v2.png")).unwrap();
    let saved = db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .unwrap();
    assert_eq!(saved.version_no, 3);
    assert_eq!(
        PathBuf::from(saved.exported_path.unwrap())
            .file_name()
            .unwrap(),
        "M3测试书-3比4-1080x1440-v3.png"
    );
    assert_eq!(fs::read(occupied).unwrap(), b"existing cover");
    assert_eq!(db.read_cover_export(&p.id, &saved.id).unwrap(), png());

    let long_title = "书".repeat(200);
    let shortened_title = "书".repeat(40);
    for (title, title_part) in [
        ("围城", "围城"),
        ("书名<>:\"/\\|?*\n结尾. ", "书名__________结尾"),
        ("Con.txt", "_Con.txt"),
        ("..", "未命名书籍"),
        (long_title.as_str(), shortened_title.as_str()),
    ] {
        let mut input = p.input.clone();
        input.title = title.into();
        db.save_project(Some(&p.id), input).unwrap();
        let saved = db
            .save_cover_version(&p.id, config(), Some(&png()), None)
            .unwrap();
        let path = PathBuf::from(saved.exported_path.unwrap());
        assert_eq!(
            path.file_name().unwrap(),
            format!("{title_part}-3比4-1080x1440-v{}.png", saved.version_no).as_str()
        );
        assert_eq!(path.parent().unwrap(), covers);
        assert_eq!(db.read_cover_export(&p.id, &saved.id).unwrap(), png());
    }
}

#[test]
fn legacy_random_cover_paths_remain_readable_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("db.sqlite3");
    let db = Database::open(db_path.clone());
    let p = project(&db);
    let saved = db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .unwrap();
    let original = PathBuf::from(saved.exported_path.unwrap());
    let legacy = original.with_file_name("cover-1080x1440-v1-78c71cba81e04bbaa09c1345c18f39e0.png");
    fs::rename(original, &legacy).unwrap();
    db.with_connection(|c| {
        c.execute(
            "UPDATE cover_versions SET exported_path=?1 WHERE id=?2",
            rusqlite::params![legacy.to_str().unwrap(), saved.id],
        )
        .unwrap();
        Ok(())
    })
    .unwrap();
    drop(db);
    let db = Database::open(db_path);
    assert_eq!(db.read_cover_export(&p.id, &saved.id).unwrap(), png());
    let next = db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .unwrap();
    assert_eq!(
        PathBuf::from(next.exported_path.unwrap())
            .file_name()
            .unwrap(),
        "M3测试书-3比4-1080x1440-v2.png"
    );
    assert_eq!(fs::read(legacy).unwrap(), png());
}

#[test]
fn verify_cover_export_checks_header_trailer_and_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let saved = db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .unwrap();
    let path = PathBuf::from(saved.exported_path.unwrap());
    assert!(db.verify_cover_export(&p.id, &saved.id).is_ok());

    let mut wrong_trailer = png();
    *wrong_trailer.last_mut().unwrap() ^= 0xff;
    fs::write(&path, &wrong_trailer).unwrap();
    assert!(db.verify_cover_export(&p.id, &saved.id).is_err());

    let mut wrong_size = png();
    wrong_size[16..20].copy_from_slice(&1440u32.to_be_bytes());
    fs::write(&path, &wrong_size).unwrap();
    assert!(db.verify_cover_export(&p.id, &saved.id).is_err());

    fs::write(&path, b"short").unwrap();
    assert!(db.verify_cover_export(&p.id, &saved.id).is_err());

    fs::remove_file(&path).unwrap();
    assert!(db.verify_cover_export(&p.id, &saved.id).is_err());
}

#[test]
fn v5_migration_preserves_v4_and_restores_old_backup_without_rewriting_it() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("v4.sqlite3");
    let c = Connection::open(&old).unwrap();
    for sql in MIGRATIONS.iter().take(4) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("INSERT INTO m0_probe VALUES(1,'原文','原时间'); PRAGMA user_version=4;")
        .unwrap();
    drop(c);
    let original = fs::read(&old).unwrap();
    let current = dir.path().join("current.sqlite3");
    fs::copy(&old, &current).unwrap();
    let db = Database::open(current.clone());
    assert_eq!(db.read().unwrap().record.unwrap().updated_at, "原时间");
    let p = project(&db);
    db.save_cover_version(&p.id, config(), None, None).unwrap();
    let v5 = db.create_backup(dir.path().to_str().unwrap()).unwrap();
    let before = db.restore_backup(old.to_str().unwrap()).unwrap();
    assert!(PathBuf::from(before).exists());
    assert_eq!(fs::read(old).unwrap(), original);
    assert!(db.list_projects("", "").unwrap().is_empty());
    db.restore_backup(&v5).unwrap();
    assert_eq!(
        db.list_cover_versions(&p.id, None).unwrap()[0].config,
        config()
    );
    drop(db);
    let db = Database::open(current);
    assert_eq!(db.list_cover_versions(&p.id, None).unwrap().len(), 1);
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
#[test]
fn v5_conflict_rolls_back_without_resetting_existing_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("conflict.sqlite3");
    let c = Connection::open(&path).unwrap();
    for sql in MIGRATIONS.iter().take(4) {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("CREATE TABLE cover_versions(original TEXT); INSERT INTO cover_versions VALUES('keep'); PRAGMA user_version=4;").unwrap();
    drop(c);
    assert!(Database::open(path.clone()).read().is_err());
    let c = Connection::open(path).unwrap();
    assert_eq!(
        c.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        4
    );
    assert_eq!(
        c.query_row("SELECT original FROM cover_versions", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep"
    );
}
#[test]
fn cover_versions_exports_and_sources_survive_reopen_and_project_delete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite3");
    let db = Database::open(path.clone());
    let p = project(&db);
    let source = dir.path().join("背景.png");
    fs::write(&source, png()).unwrap();
    let asset_id = db
        .link_asset(&p.id, source.to_str().unwrap(), None, None)
        .unwrap();
    let mut first = config();
    first.background_asset_id = Some(asset_id);
    let v1 = db
        .save_cover_version(&p.id, first.clone(), Some(&png()), None)
        .unwrap();
    let mut second = config();
    second.title = "修订后".into();
    let v2 = db
        .save_cover_version(&p.id, second.clone(), Some(&png()), None)
        .unwrap();
    assert_ne!(v1.exported_path, v2.exported_path);
    assert_eq!(v2.version_no, 2);
    drop(db);
    let db = Database::open(path);
    let all = db.list_cover_versions(&p.id, None).unwrap();
    assert_eq!(all[0].config, second);
    assert_eq!(all[1].config, first);
    db.delete_project(&p.id).unwrap();
    for file in [
        v1.exported_path.unwrap(),
        v2.exported_path.unwrap(),
        source.to_string_lossy().into_owned(),
    ] {
        assert_eq!(fs::read(file).unwrap(), png());
    }
    db.with_connection(|c| {
        assert_eq!(
            c.query_row("SELECT count(*) FROM cover_versions", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            0
        );
        Ok(())
    })
    .unwrap();
}
#[test]
fn failed_exports_keep_saved_versions_and_remove_only_new_uncommitted_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let saved = db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .unwrap();
    let mut invalid = config();
    invalid.width = 1920;
    assert!(db
        .save_cover_version(&p.id, invalid, Some(&png()), None)
        .is_err());
    let mut wrong_size = png();
    wrong_size[19] = 0;
    assert!(db
        .save_cover_version(&p.id, config(), Some(&wrong_size), None)
        .is_err());
    db.with_connection(|c| { c.execute_batch("CREATE TRIGGER fail_cover BEFORE INSERT ON cover_versions BEGIN SELECT RAISE(ABORT,'test rollback'); END;").unwrap(); Ok(()) }).unwrap();
    assert!(db
        .save_cover_version(&p.id, config(), Some(&png()), None)
        .is_err());
    assert_eq!(db.list_cover_versions(&p.id, None).unwrap().len(), 1);
    assert_eq!(fs::read(saved.exported_path.unwrap()).unwrap(), png());
    assert_eq!(
        fs::read_dir(PathBuf::from(&p.workspace_path).join("covers"))
            .unwrap()
            .count(),
        1
    );
    let another = project(&db);
    let blocked = PathBuf::from(&another.workspace_path).join("covers");
    fs::write(blocked, b"existing file").unwrap();
    assert!(db
        .save_cover_version(&another.id, config(), Some(&png()), None)
        .is_err());
}
#[test]
fn backgrounds_check_project_format_size_and_missing_file_without_losing_config() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let other = project(&db);
    let source = dir.path().join("背景.png");
    fs::write(&source, png()).unwrap();
    let id = db
        .link_asset(&p.id, source.to_str().unwrap(), None, None)
        .unwrap();
    assert_eq!(db.read_cover_background(&p.id, &id).unwrap(), png());
    assert!(db.read_cover_background(&other.id, &id).is_err());
    let mut draft = config();
    draft.background_asset_id = Some(id.clone());
    assert!(db
        .save_cover_version(&other.id, draft.clone(), None, None)
        .is_err());
    fs::write(&source, b"not an image").unwrap();
    assert!(db.read_cover_background(&p.id, &id).is_err());
    fs::File::create(&source)
        .unwrap()
        .set_len(15 * 1024 * 1024 + 1)
        .unwrap();
    assert!(db.read_cover_background(&p.id, &id).is_err());
    fs::remove_file(&source).unwrap();
    assert!(db.read_cover_background(&p.id, &id).is_err());
    db.save_cover_version(&p.id, draft.clone(), None, None)
        .unwrap();
    assert_eq!(
        db.list_cover_versions(&p.id, None).unwrap()[0].config,
        draft
    );
}

#[test]
fn video_illustration_uses_its_own_prompt_task_and_files_without_adopting_a_cover() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("db.sqlite3"));
    let p = project(&db);
    let provider = image_model(&db);
    db.save_cover_version(&p.id, config(), None, None).unwrap();
    let start = || {
        db.start_video_illustration(ImageGenerationInput {
            layout: None,
            cover_text: None,
            chapter_id: None,

            project_id: p.id.clone(),
            provider_id: provider.id.clone(),
            description: "安静的书房".into(),
            width: 1920,
            height: 1080,
        })
        .unwrap()
    };
    let task = start();
    assert!(db.prepare_image_generation(&task, "cover").is_err());
    let prepared = db
        .prepare_image_generation(&task, "video_illustration")
        .unwrap();
    assert!(prepared.prompt.contains("视频关键插画 v1"));
    assert!(!prepared.prompt.contains("本次目标封面"));
    assert!(db
        .finish_image_generation(&task, b"broken", "video_illustration")
        .is_err());
    let asset = db
        .finish_image_generation(&task, &test_png(), "video_illustration")
        .unwrap();
    assert!(PathBuf::from(&asset.file_path)
        .starts_with(PathBuf::from(&p.workspace_path).join("video/illustrations")));
    assert_eq!(db.list_cover_versions(&p.id, None).unwrap().len(), 1);
    assert!(db.video_jobs(&p.id, None).unwrap().is_empty());
    let task_row = db
        .list_ai_tasks(&p.id, None)
        .unwrap()
        .into_iter()
        .find(|t| t.id == task)
        .unwrap();
    assert_eq!(task_row.kind, "video_illustration");
    db.with_connection(|c| {
        let version: String = c
            .query_row(
                "SELECT prompt_version FROM ai_tasks WHERE id=?1",
                [&task],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, "video-illustration-v1");
        Ok(())
    })
    .unwrap();
    let cancelled = start();
    db.prepare_image_generation(&cancelled, "video_illustration")
        .unwrap();
    db.end_generation(&cancelled, "cancelled", "cancelled", "取消")
        .unwrap();
    assert!(db
        .finish_image_generation(&cancelled, &test_png(), "video_illustration")
        .is_err());
    assert_eq!(db.list_assets(&p.id, None).unwrap().len(), 1);
}
