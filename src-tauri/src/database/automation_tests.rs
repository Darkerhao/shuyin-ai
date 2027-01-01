use super::{
    automation::*,
    m2_tests::{model, Vault},
    m4_tests, *,
};
use crate::douyin::flow::Account;
use std::{fs, path::Path};

fn setup() -> (tempfile::TempDir, Database, StartAutomationInput) {
    let directory = tempfile::tempdir().unwrap();
    let database = Database::open(directory.path().join("data.sqlite3"));
    let project = m4_tests::project(&database);
    let source = directory.path().join("原书.txt");
    fs::write(&source, "这是真实原书测试资料。").unwrap();
    let source_asset_id = database
        .link_asset(&project.id, source.to_str().unwrap(), None, None)
        .unwrap();
    let text = database
        .save_provider(None, model(), None, &Vault::default())
        .unwrap()
        .provider;
    let mut image = model();
    image.model_kind = "image".into();
    image.name = "测试图片".into();
    let image = database
        .save_provider(None, image, None, &Vault::default())
        .unwrap()
        .provider;
    (
        directory,
        database,
        StartAutomationInput {
            background_music: None,
            project_id: project.id,
            source: audio::AudioSourceInput::Asset {
                asset_id: source_asset_id,
            },
            text_provider_id: text.id,
            image_provider_id: image.id,
            format: "deep_dive".into(),
            request_key: "start-one".into(),
            theme: "classic".into(),
            video_mode: crate::video::animation_mode(),
            video_subtitle: crate::video::StaticSubtitle::default(),
            cover_text_mode: covers::CoverTextMode::Overlay,
            cover_template_id: None,
            cover_footer: None,
            detailed_ink: false,
            collection_name: None,
            allow_download: false,
            publish_mode: "scheduled".into(),
            scheduled_at: None,
            schedule_from_run_id: None,
            publish_delivery: "upload".into(),
            bind_account: None,
        },
    )
}
fn account() -> Account {
    Account {
        id: None,
        name: "测试账号".into(),
        key: "window-account-identity".into(),
    }
}

#[test]
fn queued_automation_schedule_follows_only_its_predecessor_and_uses_edited_time() {
    let (directory, database, mut input) = setup();
    input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();

    let second_project = m4_tests::project(&database);
    let source_path = directory.path().join("原书.txt");
    let source_asset_id = database
        .link_asset(
            &second_project.id,
            source_path.to_str().unwrap(),
            None,
            None,
        )
        .unwrap();
    let mut second_input = input.clone();
    second_input.project_id = second_project.id;
    second_input.source = audio::AudioSourceInput::Asset {
        asset_id: source_asset_id,
    };
    second_input.request_key = "start-second".into();
    second_input.scheduled_at = Some("2099-02-10T11:00:00+08:00".into());
    second_input.schedule_from_run_id = Some(first.id.clone());
    let second = database
        .create_automation(second_input.clone(), Some(account()))
        .unwrap();
    assert_eq!(
        database.automation_schedule(&second).unwrap().as_deref(),
        Some("2099-01-06T18:30:00+08:00")
    );

    let first_project = database.get_project(&input.project_id).unwrap();
    let mut publish = m4_tests::input(&database, &first_project);
    publish.scheduled_at = input.scheduled_at.clone();
    let task = database.save_publish_task(None, publish).unwrap();
    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE automation_runs SET publish_task_id=?1 WHERE id=?2",
                    rusqlite::params![task.id, first.id],
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();

    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE publish_tasks SET scheduled_at='2099-01-07T20:15:00+08:00' WHERE id=?1",
                    [&task.id],
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        database.automation_schedule(&second).unwrap().as_deref(),
        Some("2099-01-08T20:15:00+08:00")
    );
}

#[test]
fn automation_background_music_is_frozen_and_protected_until_cancelled() {
    let (directory, database, mut input) = setup();
    let chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: "第一章".into(),
                content: "章节正文".into(),
            },
        )
        .unwrap();
    let path = directory.path().join("配乐.wav");
    fs::write(&path, b"music").unwrap();
    let asset_id = database
        .link_asset(
            &input.project_id,
            path.to_str().unwrap(),
            None,
            Some(&chapter.id),
        )
        .unwrap();
    input.background_music = Some(crate::video::BackgroundMusic {
        asset_id: asset_id.clone(),
        sha256: String::new(),
        volume: 0.12,
    });
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    assert_eq!(
        run.input
            .selection
            .background_music
            .as_ref()
            .unwrap()
            .sha256
            .len(),
        64
    );
    assert_eq!(
        database
            .create_automation(input, Some(account()))
            .unwrap()
            .id,
        run.id
    );
    assert!(database.unlink_asset(&asset_id).is_err());
    assert!(database
        .link_asset(
            &run.project_id,
            path.to_str().unwrap(),
            Some(&asset_id),
            None
        )
        .is_err());
    let reopened = Database::open(directory.path().join("data.sqlite3"));
    assert_eq!(
        reopened
            .automation_run(&run.id)
            .unwrap()
            .input
            .selection
            .background_music,
        run.input.selection.background_music
    );
    database.control_automation(&run.id, "cancel").unwrap();
    database.unlink_asset(&asset_id).unwrap();
}

#[test]
fn automation_video_mode_defaults_validates_and_survives_restart() {
    let (directory, database, mut input) = setup();
    let mut legacy = serde_json::to_value(&input).unwrap();
    legacy.as_object_mut().unwrap().remove("videoMode");
    legacy.as_object_mut().unwrap().remove("videoSubtitle");
    assert_eq!(
        serde_json::from_value::<StartAutomationInput>(legacy.clone())
            .unwrap()
            .video_subtitle,
        crate::video::StaticSubtitle::default()
    );
    assert_eq!(
        serde_json::from_value::<StartAutomationInput>(legacy)
            .unwrap()
            .video_mode,
        "animation"
    );
    input.video_mode = "unknown".into();
    assert!(database
        .create_automation(input.clone(), Some(account()))
        .is_err());
    input.video_mode = "static".into();
    for invalid in [
        serde_json::json!({"fontSize":47}),
        serde_json::json!({"fontSize":121}),
        serde_json::json!({"position":"top"}),
        serde_json::json!({"style":"glow"}),
        serde_json::json!({"textColor":"red"}),
        serde_json::json!({"effectColor":"#xyzxyz"}),
    ] {
        let mut subtitle = serde_json::to_value(crate::video::StaticSubtitle::default()).unwrap();
        subtitle
            .as_object_mut()
            .unwrap()
            .extend(invalid.as_object().unwrap().clone());
        input.video_subtitle = serde_json::from_value(subtitle).unwrap();
        assert!(database
            .create_automation(input.clone(), Some(account()))
            .is_err());
    }
    input.video_subtitle = serde_json::from_value(serde_json::json!({"fontSize":96,"position":"center","textColor":"#ffd166","effectColor":"#123456","style":"box","bold":true})).unwrap();
    let expected_subtitle = input.video_subtitle.clone();
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    input.video_mode = "animation".into();
    assert!(database.create_automation(input, Some(account())).is_err());
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    database.recover_automation().unwrap();
    let restored = database.control_automation(&run.id, "resume").unwrap();
    assert_eq!(restored.input.selection.video_mode, "static");
    assert_eq!(restored.input.selection.video_subtitle, expected_subtitle);
}

#[test]
fn automation_cover_mode_defaults_for_old_runs_and_survives_restart() {
    use covers::CoverTextMode;
    let (directory, database, mut input) = setup();
    let mut legacy = serde_json::to_value(&input).unwrap();
    legacy.as_object_mut().unwrap().remove("coverTextMode");
    assert_eq!(
        serde_json::from_value::<StartAutomationInput>(legacy.clone())
            .unwrap()
            .cover_text_mode,
        CoverTextMode::Overlay
    );
    legacy["coverTextMode"] = serde_json::json!("unknown");
    assert!(serde_json::from_value::<StartAutomationInput>(legacy).is_err());
    input.cover_text_mode = CoverTextMode::Embedded;
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    input.cover_text_mode = CoverTextMode::Overlay;
    assert!(database.create_automation(input, Some(account())).is_err());
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    database.recover_automation().unwrap();
    let restored = database.automation_run(&run.id).unwrap();
    assert_eq!(
        restored.input.selection.cover_text_mode,
        CoverTextMode::Embedded
    );
    let resumed = database.control_automation(&run.id, "resume").unwrap();
    assert_eq!(
        resumed.input.selection.cover_text_mode,
        CoverTextMode::Embedded
    );
}

#[test]
fn automation_cover_template_validates_and_survives_restart() {
    let (directory, database, mut input) = setup();
    let mut legacy = serde_json::to_value(&input).unwrap();
    legacy.as_object_mut().unwrap().remove("coverTemplateId");
    assert!(serde_json::from_value::<StartAutomationInput>(legacy)
        .unwrap()
        .cover_template_id
        .is_none());
    input.cover_template_id = Some("unknown".into());
    assert!(database
        .create_automation(input.clone(), Some(account()))
        .is_err());
    input.cover_template_id = Some("spotlight".into());
    input.cover_text_mode = covers::CoverTextMode::Embedded;
    assert!(database
        .create_automation(input.clone(), Some(account()))
        .is_err());
    input.cover_text_mode = covers::CoverTextMode::Overlay;
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    input.cover_template_id = Some("classic".into());
    assert!(database.create_automation(input, Some(account())).is_err());
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    database.recover_automation().unwrap();
    let restored = database.control_automation(&run.id, "resume").unwrap();
    assert_eq!(
        restored.input.selection.cover_template_id.as_deref(),
        Some("spotlight")
    );
}

#[test]
fn automation_account_reuse_is_enabled_by_default_and_survives_restart_and_backup() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.sqlite3");
    let database = Database::open(path.clone());
    assert!(database.automation_account_reuse().unwrap());
    database.set_automation_account_reuse(false).unwrap();
    drop(database);
    let database = Database::open(path);
    assert!(!database.automation_account_reuse().unwrap());
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    database.set_automation_account_reuse(true).unwrap();
    assert!(database.automation_account_reuse().unwrap());
    database.restore_backup(&backup).unwrap();
    assert!(!database.automation_account_reuse().unwrap());
}

#[test]
fn automation_snapshot_only_loads_active_runs_without_losing_history() {
    let (_directory, database, input) = setup();
    let active = database.create_automation(input, Some(account())).unwrap();
    database.with_connection(|connection| {
        connection.execute("WITH RECURSIVE history(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM history WHERE n<40)
            INSERT INTO automation_runs(id,request_key,project_id,input_json,status,stage,created_at,updated_at)
            SELECT 'finished-'||n,'finished-request-'||n,project_id,input_json,CASE WHEN n%2=0 THEN 'completed' ELSE 'cancelled' END,stage,'9999','9999'
            FROM automation_runs,history WHERE id=?1", [&active.id]).unwrap();
        Ok(())
    }).unwrap();
    let snapshot = database.active_automation_runs().unwrap();
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].id, active.id);
    assert_eq!(
        database.automation_run("finished-1").unwrap().status,
        "cancelled"
    );
    assert_eq!(
        database.automation_run("finished-2").unwrap().status,
        "completed"
    );
    database.control_automation(&active.id, "cancel").unwrap();
    assert!(database.active_automation_runs().unwrap().is_empty());
}

fn legacy_duration_run(status: &str) -> (tempfile::TempDir, Database, AutomationRun) {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let task = database.start_automation_generation(&run).unwrap();
    database.with_connection(|connection| {
        connection.execute("UPDATE ai_tasks SET prompt_version='audio-duration-v4',status=?2,input_json=json_set(input_json,'$.recommendDuration',json('true')) WHERE id=?1", rusqlite::params![task,status]).unwrap();
        connection.execute("UPDATE automation_runs SET stage='duration',duration_task_id=writing_task_id,writing_task_id=NULL WHERE id=?1", [&run.id]).unwrap();
        Ok(())
    }).unwrap();
    let run = database.automation_run(&run.id).unwrap();
    (directory, database, run)
}

#[test]
fn retired_duration_resume_and_retry_leave_no_active_recommendation() {
    for retry in [false, true] {
        for status in ["failed", "cancelled", "succeeded", "pending", "running"] {
            let (_directory, database, run) = legacy_duration_run(status);
            let task = run.duration_task_id.clone().unwrap();
            let paused = database.control_automation(&run.id, "pause").unwrap();
            // Replay the command's resume/retry decision before the executor advances.
            if retry {
                database.retry_automation_generation(&paused, true).unwrap();
            } else if let Some(id) = paused.generation_task() {
                if matches!(
                    database.automation_ai_result(id).unwrap().0.as_str(),
                    "failed" | "cancelled"
                ) {
                    database
                        .retry_automation_generation(&paused, false)
                        .unwrap();
                }
            }
            assert_eq!(
                database.automation_ai_result(&task).unwrap().0,
                status,
                "retired recommendation must not be requeued: retry={retry}"
            );
            let resumed = database.control_automation(&run.id, "resume").unwrap();
            database.set_automation_stage(&resumed, "writing").unwrap();
            let writing = database.automation_run(&run.id).unwrap();
            let finished = finish_creation(&database, &writing);
            assert_eq!(finished.stage, "audio");
            assert!(finished.writing_version_id.is_some());
            assert_eq!(finished.duration_task_id.as_deref(), Some(task.as_str()));
            assert_eq!(
                database.automation_ai_result(&task).unwrap().0,
                if matches!(status, "pending" | "running") {
                    "cancelled"
                } else {
                    status
                }
            );
            assert!(database.workflow_snapshot().unwrap().running.is_empty());
        }
    }
}

#[test]
fn retired_duration_transition_rolls_back_on_failure_and_rejects_stale_runs() {
    let (_directory, database, run) = legacy_duration_run("pending");
    let task = run.duration_task_id.clone().unwrap();
    database.with_connection(|connection| {
        connection.execute_batch("CREATE TRIGGER reject_retirement BEFORE UPDATE ON ai_tasks WHEN NEW.status='cancelled' BEGIN SELECT RAISE(ABORT,'fixture retirement failure'); END;").unwrap();
        Ok(())
    }).unwrap();
    assert!(database.set_automation_stage(&run, "writing").is_err());
    assert_eq!(database.automation_run(&run.id).unwrap().stage, "duration");
    assert_eq!(database.automation_ai_result(&task).unwrap().0, "pending");
    database
        .with_connection(|connection| {
            connection
                .execute_batch("DROP TRIGGER reject_retirement")
                .unwrap();
            Ok(())
        })
        .unwrap();
    let paused = database.control_automation(&run.id, "pause").unwrap();
    assert!(database.set_automation_stage(&run, "writing").is_err());
    assert_eq!(database.automation_ai_result(&task).unwrap().0, "pending");
    assert_eq!(
        database.automation_run(&run.id).unwrap().run_id,
        paused.run_id
    );
}

#[test]
fn chapter_automation_uses_the_full_workflow_and_freezes_only_its_own_source() {
    let (_directory, database, mut input) = setup();
    let chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: "第一章精讲".into(),
                content: "本章的概念、论证和具体细节。".into(),
            },
        )
        .unwrap();
    input.source = audio::AudioSourceInput::Chapter {
        chapter_id: chapter.id.clone(),
    };
    database
        .with_connection(|c| {
            c.execute(
                "UPDATE book_projects SET author='' WHERE id=?1",
                [&input.project_id],
            )
            .unwrap();
            c.execute(
                "UPDATE assets SET file_path='missing-book-file.pdf' WHERE project_id=?1",
                [&input.project_id],
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
    let mut missing_image = input.clone();
    missing_image.image_provider_id.clear();
    assert!(database
        .create_automation(missing_image, Some(account()))
        .is_err());
    let run = database.create_automation(input, Some(account())).unwrap();
    assert_eq!(run.stage, "writing");
    assert!(serde_json::to_value(&run.input)
        .unwrap()
        .get("targetDurationSeconds")
        .is_none());
    assert_eq!(run.input.image_provider.model_kind, "image");
    assert!(run.input.source_notes.is_empty());
    assert_eq!(run.chapter_id, Some(chapter.id.clone()));
    database
        .save_chapter(
            &run.project_id,
            Some(&chapter.id),
            chapters::ChapterInput {
                title: "已修改的第一章".into(),
                content: "编辑后的内容不属于正在执行的任务。".into(),
            },
        )
        .unwrap();
    let task = database.start_automation_generation(&run).unwrap();
    let prepared = database.prepare_generation(&task).unwrap();
    let sent: serde_json::Value = serde_json::from_str(&prepared.user).unwrap();
    assert_eq!(sent["book"]["sourceNotes"], chapter.input.content);
    assert!(sent["audio"].get("targetDurationSeconds").is_none());
    assert!(!prepared.user.contains("原始资料") && !prepared.user.contains("编辑后的内容"));
    database.finish_generation(&task,&prepared.input,serde_json::from_value(serde_json::json!({"format":"publishing","title":"第一章精讲","description":"细读本章的论证。","audioPrompt":"本章保存的完整指导。"})).unwrap(),"text").unwrap();
    database.set_automation_stage(&run, "audio").unwrap();
    let run = database.automation_run(&run.id).unwrap();
    let job = database.start_automatic_audio(&run).unwrap();
    assert_eq!(job.chapter_id, run.chapter_id);
    assert!(serde_json::to_value(&job)
        .unwrap()
        .get("targetDurationSeconds")
        .is_none());
    assert_eq!(
        database
            .project_progress(&run.project_id, Some(&chapter.id))
            .unwrap()[0]
            .status,
        "资料已保存"
    );
    database
        .with_connection(|c| {
            let text: String = c
                .query_row(
                    "SELECT json_extract(input_json,'$.source.text') FROM audio_jobs WHERE id=?1",
                    [&job.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(text, chapter.input.content);
            Ok(())
        })
        .unwrap();
}

#[test]
fn new_automations_reject_retired_ink_themes_and_painting_requests() {
    let (_directory, database, input) = setup();
    for (theme, detailed_ink) in [
        ("ink", false),
        ("ink", true),
        ("classic", true),
        ("watercolor", true),
        ("unknown", false),
    ] {
        let mut retired = input.clone();
        retired.theme = theme.into();
        retired.detailed_ink = detailed_ink;
        assert!(database
            .create_automation(retired, Some(account()))
            .is_err());
    }
    let run = database.create_automation(input, Some(account())).unwrap();
    assert_eq!(run.input.selection.theme, "classic");
    assert!(!run.input.selection.detailed_ink);
}

#[test]
fn new_automations_freeze_all_engine_styles() {
    for theme in crate::video::video_themes().keys() {
        let (_directory, database, mut input) = setup();
        input.theme = theme.clone();
        let run = database.create_automation(input, Some(account())).unwrap();
        assert_eq!(&run.input.selection.theme, theme);
        assert!(!run.input.selection.detailed_ink);
        assert_eq!(
            database
                .automation_run(&run.id)
                .unwrap()
                .input
                .selection
                .theme,
            *theme
        );
    }
}

#[test]
fn automation_collection_is_frozen_and_bound_to_the_publish_task_transaction() {
    let (directory, database, mut input) = setup();
    input.collection_name = Some("  甲子读书 | 读懂一本书  ".into());
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    assert_eq!(
        run.input.selection.collection_name.as_deref(),
        Some("甲子读书 | 读懂一本书")
    );
    assert_eq!(
        database
            .create_automation(input.clone(), Some(account()))
            .unwrap()
            .id,
        run.id
    );
    input.collection_name = Some("其他合集".into());
    assert!(database.create_automation(input, Some(account())).is_err());

    let project = database.get_project(&run.project_id).unwrap();
    let publish = m4_tests::input(&database, &project);
    let task = database
        .save_bound_publish_task(None, publish.clone(), Some(&run.binding(Slot::Publish)))
        .unwrap();
    let expected = publishing::CollectionChoice {
        account_id: None,
        account_name: account().name,
        id: None,
        name: Some("甲子读书 | 读懂一本书".into()),
    };
    assert_eq!(task.douyin_collection.as_ref(), Some(&expected));
    assert!(database
        .save_bound_publish_task(None, publish, Some(&run.binding(Slot::Publish)))
        .is_err());
    assert_eq!(
        database
            .list_publish_tasks(&run.project_id, None)
            .unwrap()
            .len(),
        1
    );
    let ready = database.prepare_publish_task(&task.id).unwrap();
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.douyin_collection.as_ref(), Some(&expected));
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    database.control_automation(&run.id, "pause").unwrap();
    database.restore_backup(&backup).unwrap();
    drop(database);

    let reopened = Database::open(directory.path().join("data.sqlite3"));
    let saved = reopened.automation_run(&run.id).unwrap();
    assert_eq!(saved.input.selection.collection_name, expected.name);
    assert_eq!(saved.input.account, Some(account()));
    assert_eq!(
        reopened.douyin_collection(&task.id).unwrap(),
        Some(expected)
    );
    assert!(reopened
        .default_douyin_collection("unrelated-account")
        .unwrap()
        .is_none());
}

#[test]
fn automation_collection_validates_before_creating_work_and_old_inputs_keep_no_collection() {
    let (_directory, database, mut input) = setup();
    for name in [" ".to_owned(), "书".repeat(201)] {
        input.collection_name = Some(name);
        assert!(database
            .create_automation(input.clone(), Some(account()))
            .is_err());
        assert!(database.active_automation_runs().unwrap().is_empty());
    }
    let mut old = serde_json::to_value(&input).unwrap();
    old.as_object_mut().unwrap().remove("collectionName");
    let legacy: StartAutomationInput = serde_json::from_value(old).unwrap();
    assert!(legacy.collection_name.is_none());
    let run = database.create_automation(legacy, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let task = database
        .save_bound_publish_task(
            None,
            m4_tests::input(&database, &project),
            Some(&run.binding(Slot::Publish)),
        )
        .unwrap();
    assert_eq!(task.douyin_collection.unwrap().name, None);
}

#[test]
fn automation_collection_write_failure_rolls_back_publish_task_and_binding() {
    let (_directory, database, mut input) = setup();
    input.collection_name = Some("本次合集".into());
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let publish = m4_tests::input(&database, &project);
    database.with_connection(|connection| {
        connection.execute_batch("CREATE TRIGGER fail_collection_write BEFORE UPDATE OF douyin_collection ON publish_tasks BEGIN SELECT RAISE(ABORT,'fixture collection write failed'); END;").map_err(|error| error.to_string())
    }).unwrap();
    let result =
        database.save_bound_publish_task(None, publish.clone(), Some(&run.binding(Slot::Publish)));
    assert!(result
        .unwrap_err()
        .contains("fixture collection write failed"));
    assert!(database
        .list_publish_tasks(&run.project_id, None)
        .unwrap()
        .is_empty());
    assert!(database
        .automation_run(&run.id)
        .unwrap()
        .publish_task_id
        .is_none());
    database
        .with_connection(|connection| {
            let policy: Option<String> = connection
                .query_row(
                    "SELECT publish_input_json FROM automation_runs WHERE id=?1",
                    [&run.id],
                    |row| row.get(0),
                )
                .map_err(|error| error.to_string())?;
            assert!(policy.is_none());
            connection
                .execute_batch("DROP TRIGGER fail_collection_write;")
                .map_err(|error| error.to_string())
        })
        .unwrap();
    let task = database
        .save_bound_publish_task(None, publish, Some(&run.binding(Slot::Publish)))
        .unwrap();
    assert_eq!(
        task.douyin_collection.unwrap().name.as_deref(),
        Some("本次合集")
    );
    assert_eq!(
        database
            .automation_run(&run.id)
            .unwrap()
            .publish_task_id
            .as_deref(),
        Some(task.id.as_str())
    );
}

#[test]
fn automation_model_retry_preserves_selection_then_switches_and_stops() {
    let (directory, database, input) = setup();
    let original = input.text_provider_id.clone();
    let mut fallback = model();
    fallback.name = "备用文本".into();
    fallback.model_name = "fallback-text".into();
    fallback.is_default = true;
    let fallback = database
        .save_provider(None, fallback, None, &Vault::default())
        .unwrap()
        .provider;
    let run = database.create_automation(input, Some(account())).unwrap();
    let task = database.start_automation_generation(&run).unwrap();
    for attempt in 0..2 {
        let current = database.automation_run(&run.id).unwrap();
        let expected = if attempt == 0 {
            &original
        } else {
            &fallback.id
        };
        assert_eq!(&current.input.selection.text_provider_id, expected);
        let prepared = database.prepare_generation(&task).unwrap();
        assert_eq!(&prepared.provider.id, expected);
        database
            .end_generation(&task, "failed", "http", "HTTP 503")
            .unwrap();
        let result = database.retry_automation_model(&current);
        if attempt == 1 {
            assert!(result.unwrap_err().contains("均已用尽"));
            assert_eq!(database.automation_ai_result(&task).unwrap().0, "failed");
        } else {
            assert_eq!(result.unwrap(), Some(2));
            database
                .verify_automation_input(&database.automation_run(&run.id).unwrap())
                .unwrap();
        }
        if attempt == 0 {
            database.recover_ai_tasks().unwrap();
            database.recover_automation().unwrap();
            let reopened = Database::open(directory.path().join("data.sqlite3"));
            assert_eq!(
                reopened
                    .automation_run(&run.id)
                    .unwrap()
                    .input
                    .model_retry
                    .exhausted_provider_ids,
                vec![original.clone()]
            );
            database
                .retry_automation_generation(&database.automation_run(&run.id).unwrap(), false)
                .unwrap();
            database.control_automation(&run.id, "resume").unwrap();
        }
    }
    assert_eq!(database.active_automation_runs().unwrap().len(), 1);
    assert_eq!(
        database.list_ai_tasks(&run.project_id, None).unwrap().len(),
        1
    );
    assert!(database
        .list_versions(&run.project_id, "publishing", None)
        .unwrap()
        .is_empty());
}

#[test]
fn automation_model_retry_ignores_storage_cancellation_pause_and_stale_runs() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let task = database.start_automation_generation(&run).unwrap();
    database
        .end_generation(&task, "failed", "storage", "磁盘写入失败")
        .unwrap();
    assert_eq!(database.retry_automation_model(&run).unwrap(), None);
    let paused = database.control_automation(&run.id, "pause").unwrap();
    database.retry_automation_generation(&paused, true).unwrap();
    let run = database.control_automation(&run.id, "resume").unwrap();
    database
        .end_generation(&task, "cancelled", "cancelled", "停止")
        .unwrap();
    assert_eq!(database.retry_automation_model(&run).unwrap(), None);
    let paused = database.control_automation(&run.id, "pause").unwrap();
    assert_eq!(database.retry_automation_model(&paused).unwrap(), None);
    database.control_automation(&run.id, "resume").unwrap();
    assert_eq!(database.retry_automation_model(&run).unwrap(), None);
    assert!(database.retry_automation_generation(&paused, true).is_err());
}

#[test]
fn automation_model_retry_switches_only_enabled_images_and_skips_local_export() {
    let (_directory, database, input) = setup();
    let mut replacement = model();
    replacement.model_kind = "image".into();
    replacement.name = "备用图片".into();
    let replacement = database
        .save_provider(None, replacement, None, &Vault::default())
        .unwrap()
        .provider;
    let mut disabled = model();
    disabled.model_kind = "image".into();
    disabled.is_enabled = false;
    disabled.is_default = false;
    disabled.name = "不可用图片".into();
    database
        .save_provider(None, disabled, None, &Vault::default())
        .unwrap();
    let run = database.create_automation(input, Some(account())).unwrap();
    database
        .set_automation_stage(&run, "portrait_image")
        .unwrap();
    let run = database.automation_run(&run.id).unwrap();
    let task = database
        .start_bound_cover_generation(
            image_generation::ImageGenerationInput {
                layout: None,
                cover_text: None,
                chapter_id: None,

                project_id: run.project_id.clone(),
                provider_id: run.input.selection.image_provider_id.clone(),
                description: "原书背景".into(),
                width: 1080,
                height: 1440,
            },
            &run.binding(Slot::PortraitImage),
        )
        .unwrap();
    for _attempt in 0..1 {
        database.prepare_cover_generation(&task).unwrap();
        database
            .end_generation(&task, "failed", "http", "HTTP 503")
            .unwrap();
        database
            .retry_automation_model(&database.automation_run(&run.id).unwrap())
            .unwrap();
    }
    let saved = database.automation_run(&run.id).unwrap();
    assert_eq!(saved.input.selection.image_provider_id, replacement.id);
    assert_eq!(
        saved.input.selection.text_provider_id,
        run.input.selection.text_provider_id
    );
    let prepared = database.prepare_cover_generation(&task).unwrap();
    assert_eq!(prepared.provider.id, replacement.id);
    assert_eq!((prepared.width, prepared.height), (1080, 1440));
    assert_eq!(saved.portrait_task_id.as_deref(), Some(task.as_str()));
    database
        .set_automation_stage(&saved, "portrait_cover")
        .unwrap();
    assert_eq!(
        database
            .retry_automation_model(&database.automation_run(&run.id).unwrap())
            .unwrap(),
        None
    );
}

#[test]
fn automation_storyboard_retry_preserves_saved_media_and_partial_plan() {
    let (_directory, database, run) = transcript_fixture();
    let fallback = database
        .save_provider(None, model(), None, &Vault::default())
        .unwrap()
        .provider;
    database.set_automation_stage(&run, "storyboard").unwrap();
    let run = database.automation_run(&run.id).unwrap();
    let mut original = database
        .video_job(run.video_job_id.as_ref().unwrap())
        .unwrap();
    original.plan.duration = 4.0;
    original.plan.cues.push(crate::video::Cue {
        start: 2.0,
        end: 4.0,
        text: "待生成分镜的字幕".into(),
    });
    original.plan.scenes = vec![serde_json::from_value(serde_json::json!({"first":0,"last":0,"kind":"opening","title":"已完成镜头","beats":[{"cue":0,"object":"book","action":"draw","label":"书"}]})).unwrap()];
    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
                    rusqlite::params![serde_json::to_string(&original.plan).unwrap(), original.id],
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();
    for _attempt in 0..1 {
        let current = database.automation_run(&run.id).unwrap();
        let video = database
            .claim_bound_video_job(
                &original.id,
                crate::video::VideoWork::Prepare,
                Some(&current.input.selection.text_provider_id),
                Some(&current),
            )
            .unwrap();
        database
            .save_video_progress(&video.id, video.run_id, &video.plan, "storyboard")
            .unwrap();
        database
            .end_video_job(
                &video.id,
                video.run_id,
                "failed",
                &crate::video::model_failure("HTTP 503"),
            )
            .unwrap();
        assert!(database.retry_automation_model(&current).unwrap().is_some());
    }
    let saved = database.video_job(&original.id).unwrap();
    assert_eq!(saved.provider_id.as_deref(), Some(fallback.id.as_str()));
    assert_eq!(
        serde_json::to_string(&saved.plan).unwrap(),
        serde_json::to_string(&original.plan).unwrap()
    );
    assert_eq!(saved.audio_asset_id, original.audio_asset_id);
    assert_eq!(saved.subtitle_asset_id, original.subtitle_asset_id);
    let current = database.automation_run(&run.id).unwrap();
    assert_eq!(current.writing_version_id, run.writing_version_id);
    let running = database
        .claim_bound_video_job(
            &saved.id,
            crate::video::VideoWork::Prepare,
            Some(&fallback.id),
            Some(&current),
        )
        .unwrap();
    database
        .save_video_progress(&running.id, running.run_id, &running.plan, "storyboard")
        .unwrap();
    database
        .end_video_job(&running.id, running.run_id, "failed", "本地文件写入失败")
        .unwrap();
    assert_eq!(database.retry_automation_model(&current).unwrap(), None);
}

#[test]
fn automation_video_can_recover_locally_without_cancelling_the_flow() {
    for status in ["paused", "waiting_user"] {
        for (stage, work) in [
            ("transcript", crate::video::VideoWork::Transcript),
            ("storyboard", crate::video::VideoWork::Prepare),
        ] {
            let (_directory, database, run) = transcript_fixture();
            database.set_automation_stage(&run, stage).unwrap();
            let run = database.automation_run(&run.id).unwrap();
            let mut original = database
                .claim_bound_video_job(run.video_job_id.as_ref().unwrap(), work, None, Some(&run))
                .unwrap();
            if stage == "storyboard" {
                original.plan.duration = 4.0;
                original.plan.cues.push(crate::video::Cue {
                    start: 2.0,
                    end: 4.0,
                    text: "尚未编排的字幕".into(),
                });
                original.plan.scenes = vec![serde_json::from_value(serde_json::json!({"first":0,"last":0,"kind":"opening","title":"已保存镜头","beats":[{"cue":0,"object":"book","action":"draw","label":"书"}]})).unwrap()];
                database
                    .save_video_progress(
                        &original.id,
                        original.run_id,
                        &original.plan,
                        "storyboard",
                    )
                    .unwrap();
            }
            database
                .end_video_job(&original.id, original.run_id, "failed", "物体分镜无效")
                .unwrap();
            database
                .set_automation_status(&run, status, "当前阶段失败")
                .unwrap();
            let replacement = database
                .save_provider(None, model(), None, &Vault::default())
                .unwrap()
                .provider;
            let recovered = database
                .claim_video_job(&original.id, work, Some(&replacement.id))
                .unwrap();
            assert_eq!(recovered.id, original.id);
            assert_eq!(recovered.status, "running");
            assert_eq!(recovered.run_id, original.run_id + 1);
            assert_eq!(
                recovered.provider_id.as_deref(),
                Some(replacement.id.as_str())
            );
            assert_eq!(recovered.audio_asset_id, original.audio_asset_id);
            assert_eq!(recovered.subtitle_asset_id, original.subtitle_asset_id);
            assert_eq!(
                serde_json::to_value(&recovered.plan).unwrap(),
                serde_json::to_value(&original.plan).unwrap()
            );
            let paused = database.automation_run(&run.id).unwrap();
            assert_eq!(paused.status, "paused");
            assert_eq!(paused.stage, stage);
            assert_eq!(paused.video_job_id, run.video_job_id);
            assert_eq!(paused.writing_version_id, run.writing_version_id);
            assert_eq!(paused.input.selection.text_provider_id, replacement.id);
            assert_eq!(
                paused.input.text_provider.model_name,
                replacement.input.model_name
            );
            assert!(database.claim_video_job(&original.id, work, None).is_err());
            assert!(database.set_automation_stage(&run, "render").is_err());
            if stage == "transcript" {
                database
                    .finish_video_transcript(&recovered.id, recovered.run_id)
                    .unwrap();
                assert_eq!(
                    database.video_job(&recovered.id).unwrap().stage,
                    "transcript_ready"
                );
            } else {
                database
                    .end_video_job(&recovered.id, recovered.run_id, "awaiting_confirmation", "")
                    .unwrap();
            }
            let resumed = database.control_automation(&run.id, "resume").unwrap();
            assert_eq!(resumed.status, "running");
            assert_eq!(resumed.video_job_id, run.video_job_id);
        }
    }
}

#[test]
fn automation_video_local_recovery_rejects_conflicts_without_changing_state() {
    use crate::video::VideoWork;
    for (status, stage, work, valid_provider) in [
        ("running", "storyboard", VideoWork::Prepare, true),
        ("awaiting_publish", "storyboard", VideoWork::Prepare, true),
        ("paused", "content_check", VideoWork::Prepare, true),
        ("waiting_user", "landscape_image", VideoWork::Prepare, true),
        ("paused", "transcript", VideoWork::Prepare, true),
        ("paused", "storyboard", VideoWork::Transcript, true),
        ("paused", "storyboard", VideoWork::Render, true),
        (
            "paused",
            "storyboard",
            VideoWork::Preview(crate::video::PreviewRequest {
                first_cue: None,
                first_scene: 0,
                seconds: 30,
            }),
            true,
        ),
        ("paused", "storyboard", VideoWork::Prepare, false),
    ] {
        let (_directory, database, run) = transcript_fixture();
        database.set_automation_stage(&run, stage).unwrap();
        if status != "running" {
            database
                .set_automation_status(&run, status, "保留原错误")
                .unwrap();
        }
        let before = database.automation_run(&run.id).unwrap();
        let video = database
            .video_job(run.video_job_id.as_ref().unwrap())
            .unwrap();
        let provider = if valid_provider {
            run.input.selection.text_provider_id.as_str()
        } else {
            "missing-model"
        };
        assert!(database
            .claim_video_job(&video.id, work, Some(provider))
            .is_err());
        assert_eq!(
            serde_json::to_value(database.automation_run(&run.id).unwrap()).unwrap(),
            serde_json::to_value(before).unwrap()
        );
        assert_eq!(
            serde_json::to_value(database.video_job(&video.id).unwrap()).unwrap(),
            serde_json::to_value(video).unwrap()
        );
    }
}

#[test]
fn automation_video_local_recovery_rolls_back_when_flow_update_fails() {
    let (_directory, database, run) = transcript_fixture();
    database.set_automation_stage(&run, "storyboard").unwrap();
    database
        .set_automation_status(&run, "waiting_user", "保留原错误")
        .unwrap();
    let before = database.automation_run(&run.id).unwrap();
    let video = database
        .video_job(run.video_job_id.as_ref().unwrap())
        .unwrap();
    database
        .with_connection(|connection| {
            connection.execute_batch("CREATE TEMP TRIGGER reject_flow_recovery BEFORE UPDATE ON automation_runs BEGIN SELECT RAISE(ABORT, 'injected flow write failure'); END;").map_err(|error| error.to_string())
        })
        .unwrap();
    let error = database
        .claim_video_job(
            &video.id,
            crate::video::VideoWork::Prepare,
            Some(&run.input.selection.text_provider_id),
        )
        .expect_err("flow update failure must abort video recovery");
    assert!(error.contains("injected flow write failure"));
    assert_eq!(
        serde_json::to_value(database.automation_run(&run.id).unwrap()).unwrap(),
        serde_json::to_value(before).unwrap()
    );
    assert_eq!(
        serde_json::to_value(database.video_job(&video.id).unwrap()).unwrap(),
        serde_json::to_value(video).unwrap()
    );
}

#[test]
fn automation_content_check_fallback_keeps_the_original_content_snapshot() {
    let (_directory, database, run) = transcript_fixture();
    let mut fallback = model();
    fallback.model_name = "replacement-text".into();
    let fallback = database
        .save_provider(None, fallback, None, &Vault::default())
        .unwrap()
        .provider;
    let task = database.create_content_check_task(&run).unwrap();
    let original = database.prepare_content_check_task(&task).unwrap();
    for attempt in 0..1 {
        if attempt > 0 {
            assert_eq!(
                database.prepare_content_check_task(&task).unwrap(),
                original
            );
        }
        database
            .end_generation(&task, "failed", "timeout", "HTTP 524")
            .unwrap();
        assert!(database
            .retry_automation_model(&database.automation_run(&run.id).unwrap())
            .unwrap()
            .is_some());
    }
    let saved = database.automation_run(&run.id).unwrap();
    assert_eq!(saved.input.selection.text_provider_id, fallback.id);
    assert_eq!(saved.input.text_provider.model_name, "replacement-text");
    assert_eq!(
        database.prepare_content_check_task(&task).unwrap(),
        original
    );
    database
        .finish_content_check_task(
            &task,
            r#"{"verified":true,"reason":"与原音频一致","changes":{}}"#,
        )
        .unwrap();
    assert_eq!(
        database
            .automation_run(&run.id)
            .unwrap()
            .final_writing_version_id,
        run.writing_version_id
    );
}

#[test]
fn automation_legacy_retry_state_is_enabled_by_resume_without_losing_saved_input() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    database.with_connection(|connection| {
        connection.execute("UPDATE automation_runs SET input_json=json_remove(input_json,'$.modelRetry') WHERE id=?1", [&run.id]).map_err(|error| error.to_string())?;
        Ok(())
    }).unwrap();
    let old = database.automation_run(&run.id).unwrap();
    assert!(!old.input.model_retry.enabled);
    database.control_automation(&old.id, "pause").unwrap();
    let resumed = database.control_automation(&old.id, "resume").unwrap();
    assert!(resumed.input.model_retry.enabled);
    assert!(resumed.input.model_retry.exhausted_provider_ids.is_empty());
    assert_eq!(
        resumed.input.selection.text_provider_id,
        old.input.selection.text_provider_id
    );
    assert_eq!(resumed.input.source_notes, old.input.source_notes);
}

fn finish_creation(database: &Database, run: &AutomationRun) -> AutomationRun {
    let run = database.automation_run(&run.id).unwrap();
    let id = database.start_automation_generation(&run).unwrap();
    let prepared = database.prepare_generation(&id).unwrap();
    let content: crate::ai::WritingContent = serde_json::from_value(serde_json::json!({"format":"publishing","title":"已保存的创作标题","description":"这期依据原书介绍核心问题","audioPrompt":"本次保存的完整指导，请依据上传原书制作，不补造情节。","tags":"#读书 #主题 #理解","coverTitle":"封面标题","coverSubtitle":"书籍副标题","coverPromptLandscape":"4:3横向书房","coverPromptPortrait":"3:4竖向书架","coverPromptWidescreen":"16:9宽阔空间","coverDesign":{"titleSize":136,"subtitleSize":50,"textColor":"#ffffff","subtitleColor":"#ffffff","accentColor":"#abcdef","backgroundColor":"#123456","overlayOpacity":0.7}})).unwrap();
    database
        .finish_generation(&id, &prepared.input, content, "text")
        .unwrap();
    database.set_automation_stage(&run, "audio").unwrap();
    database.automation_run(&run.id).unwrap()
}

#[test]
fn parallel_cover_images_wait_for_audio_submission_and_never_export_early() {
    let (_dir, db, input) = setup();
    let run = db.create_automation(input, Some(account())).unwrap();
    assert!(db.next_automation_image(&run).unwrap().is_none());
    let run = finish_creation(&db, &run);
    let audio = db.start_automatic_audio(&run).unwrap();
    let run = db.automation_run(&run.id).unwrap();
    assert!(db.next_automation_image(&run).unwrap().is_none());
    db.with_connection(|c| {
        c.execute(
            "UPDATE audio_jobs SET status='generating',stage='generating' WHERE id=?1",
            [&audio.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    let (id, step) = db.next_automation_image(&run).unwrap().unwrap();
    assert_eq!(step.image_stage, "landscape_image");
    let current = db.automation_run(&run.id).unwrap();
    assert_eq!(current.stage, "audio");
    assert_eq!(current.landscape_task_id.as_deref(), Some(id.as_str()));
    assert!(current.landscape_cover_id.is_none());
    assert!(db.automation_cover_config(&current).is_err());
    assert_eq!(db.next_automation_image(&current).unwrap().unwrap().0, id);
    db.control_automation(&run.id, "pause").unwrap();
    assert!(db.next_automation_image(&run).unwrap().is_none());
}

#[test]
fn blue_gold_cover_prompts_match_previews_and_reuse_only_unchanged_images() {
    use covers::CoverTextMode::{Embedded, Overlay};
    for (chapter, mode) in [
        (false, Overlay),
        (true, Overlay),
        (false, Embedded),
        (true, Embedded),
    ] {
        let (_dir, db, run) =
            transcript_fixture_with_layout(chapter, false, mode.clone(), "static", true);
        let version = db.automation_writing(&run).unwrap();
        assert_eq!(version.cover_template_id, Some(covers::BLUE_GOLD));
        assert_eq!(version.prompt_version, "publishing-v17");
        let (first, _) = db.next_automation_image(&run).unwrap().unwrap();
        db.prepare_cover_generation(&first).unwrap();
        let check = db.create_content_check_task(&run).unwrap();
        let user: serde_json::Value =
            serde_json::from_str(&db.prepare_content_check_task(&check).unwrap()).unwrap();
        assert_eq!(user["coverLayout"]["label"], "典藏蓝金");
        assert_eq!(run.content_check_prompt().0, "content-check-v8");
        db.finish_content_check_task(&check,r#"{"verified":true,"reason":"核对完成","changes":{"coverTitle":"真正的强者","coverSubtitle":"乱世中的选择"}}"#).unwrap();
        let current = db.automation_run(&run.id).unwrap();
        assert_eq!(
            db.automation_image_matches(&current, &COVER_STEPS[0])
                .unwrap(),
            mode == Overlay
        );
        let checked = db.automation_publish_writing(&current).unwrap();
        assert_eq!(checked.prompt_version, "content-check-v8");
        for step in &COVER_STEPS {
            let run = db.automation_run(&run.id).unwrap();
            let (task, selected) = db.next_automation_image(&run).unwrap().unwrap();
            assert_eq!(selected.width, step.width);
            let input = step.image_input(&run, &checked.content).unwrap();
            let expected = if mode == Embedded {
                "cover-complete-v4"
            } else {
                "cover-background-v4"
            };
            assert_eq!(input.cover_prompt_version(), expected);
            let preview = db.preview_cover_prompt(input).unwrap();
            if task != first {
                let actual = db.prepare_cover_generation(&task).unwrap();
                assert_eq!(preview, actual.prompt);
            }
            let layout = covers::blue_gold_layout(step.width).unwrap();
            assert!(preview.contains(layout["scene"].as_str().unwrap()));
            assert_eq!(
                preview.contains("视频居中字幕"),
                step.width == 1920 && mode == Overlay
            );
            assert_eq!(preview.contains("真正的强者"), mode == Embedded);
            assert_eq!(preview.contains("经典名著 · 深度解读"), mode == Embedded);
            if mode == Embedded {
                let text: serde_json::Value =
                    serde_json::from_str(preview.lines().last().unwrap()).unwrap();
                assert_eq!(text["bookLabel"], run.input.title);
                assert_eq!(text["subtitle"], "乱世中的选择");
            }
            let png = parallel_cover_png(step.width, step.height);
            db.finish_cover_generation(&task, &png).unwrap();
            let run = db.automation_run(&run.id).unwrap();
            assert!(db.automation_image_matches(&run, step).unwrap());
            db.set_automation_stage(&run, step.cover_stage).unwrap();
            let run = db.automation_run(&run.id).unwrap();
            let config = db.automation_cover_config(&run).unwrap();
            assert_eq!(config.title_size, layout["titleSize"]);
            assert_eq!(config.book_label.as_deref(), Some(run.input.title.as_str()));
            assert_eq!(config.footer.as_deref(), Some("经典名著 · 深度解读"));
            assert_eq!(config.text_mode, mode);
            db.save_bound_cover_version(
                &run.project_id,
                config,
                Some(&png),
                Some(&run.binding(step.cover_slot)),
                run.chapter_id.as_deref(),
            )
            .unwrap();
            db.set_automation_stage(&run, step.next).unwrap();
        }
        let run = db.automation_run(&run.id).unwrap();
        db.prepare_automation_render(&run).unwrap();
        let job = db.video_job(run.video_job_id.as_deref().unwrap()).unwrap();
        let asset = db
            .automation_ai_result(run.widescreen_task_id.as_deref().unwrap())
            .unwrap()
            .2
            .unwrap();
        let config = job.plan.static_config.unwrap();
        assert_eq!(config.background.asset_id, asset);
        assert_eq!(config.cover_text.is_some(), mode == Overlay);
        let scope = run.chapter_id.as_deref();
        let wide = db
            .list_cover_versions(&run.project_id, scope)
            .unwrap()
            .remove(0);
        let exported = db
            .import_video_image(
                &run.project_id,
                wide.exported_path.as_deref().unwrap(),
                scope,
            )
            .unwrap();
        assert!(db
            .video_cover_text(&run.project_id, &exported, scope)
            .unwrap()
            .is_none());
        assert_eq!(
            db.video_cover_text(&run.project_id, &asset, run.chapter_id.as_deref())
                .unwrap(),
            config.cover_text
        );
        if let Some(text) = config.cover_text {
            assert_eq!(text.title, "真正的强者");
            assert_eq!(text.subtitle, "乱世中的选择");
            assert_eq!(text.book_label.as_deref(), Some(run.input.title.as_str()));
            assert!(text.footer.is_none());
        }
    }
}

#[test]
fn parallel_cover_images_only_replace_inputs_changed_by_content_check() {
    for mode in [
        covers::CoverTextMode::Overlay,
        covers::CoverTextMode::Embedded,
    ] {
        let (_dir, db, run) = transcript_fixture_with_theme(true, false, mode.clone());
        let (first, _) = db.next_automation_image(&run).unwrap().unwrap();
        db.prepare_cover_generation(&first).unwrap();
        let check = db.create_content_check_task(&run).unwrap();
        db.prepare_content_check_task(&check).unwrap();
        db.finish_content_check_task(&check, r#"{"verified":true,"reason":"与讲述一致","changes":{"coverTitle":"最终标题","description":"最终介绍"}}"#).unwrap();
        let current = db.automation_run(&run.id).unwrap();
        let (next, _) = db.next_automation_image(&current).unwrap().unwrap();
        if mode == covers::CoverTextMode::Overlay {
            assert_eq!(next, first, "本地排字变化不应重做无字背景");
        } else {
            assert_ne!(next, first, "整图内文字变化必须替换图片任务");
            assert_eq!(db.automation_ai_result(&first).unwrap().0, "cancelled");
            assert!(db
                .finish_cover_generation(&first, &parallel_cover_png(1440, 1080))
                .is_err());
        }
        assert_eq!(
            db.automation_run(&run.id).unwrap().chapter_id,
            current.chapter_id
        );
    }
}

fn parallel_cover_png(width: u32, height: u32) -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

#[test]
fn parallel_cover_images_reuse_success_and_keep_candidates_separate_from_exports() {
    let (_dir, db, run) = transcript_fixture();
    let (first, _) = db.next_automation_image(&run).unwrap().unwrap();
    db.prepare_cover_generation(&first).unwrap();
    db.finish_cover_generation(&first, &parallel_cover_png(512, 512))
        .unwrap();
    let current = db.automation_run(&run.id).unwrap();
    assert_eq!(current.cover_images[0].status, "succeeded");
    assert!(current.landscape_cover_id.is_none());
    let check = db.create_content_check_task(&current).unwrap();
    db.prepare_content_check_task(&check).unwrap();
    db.finish_content_check_task(
        &check,
        r#"{"verified":true,"reason":"材料一致","changes":{"description":"仅更新发布介绍"}}"#,
    )
    .unwrap();
    let current = db.automation_run(&run.id).unwrap();
    assert!(db
        .automation_image_matches(&current, &COVER_STEPS[0])
        .unwrap());
    let (_, step) = db.next_automation_image(&current).unwrap().unwrap();
    assert_eq!(step.image_stage, "portrait_image");
    assert_eq!(
        db.automation_run(&run.id)
            .unwrap()
            .landscape_task_id
            .as_deref(),
        Some(first.as_str())
    );
}

#[test]
fn automation_frontloaded_writing_starts_without_duration_before_audio() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    assert_eq!(run.stage, "writing");
    let frozen = serde_json::to_value(&run.input).unwrap();
    assert!(frozen.get("targetDurationSeconds").is_none());
    assert!(frozen.get("durationReason").is_none());
    assert!(run.duration_task_id.is_none());
    assert_eq!(frozen["sourceNotes"], "原始资料");
    assert!(database.start_automatic_audio(&run).is_err());
}

#[test]
fn automation_frontloaded_ignores_legacy_fifteen_minute_target() {
    let (_directory, database, input) = setup();
    database
        .seed_legacy_duration(&input.project_id, 900, None)
        .unwrap();
    let run = database.create_automation(input, Some(account())).unwrap();
    assert_eq!(
        serde_json::to_value(&run.input)
            .unwrap()
            .get("targetDurationSeconds"),
        None
    );
    assert_eq!(run.stage, "writing");
    assert!(database.start_automatic_audio(&run).is_err());
}

#[test]
fn automation_frontloaded_ignores_legacy_long_target() {
    let (_directory, database, input) = setup();
    database
        .seed_legacy_duration(&input.project_id, 1200, None)
        .unwrap();
    let run = database.create_automation(input, Some(account())).unwrap();
    assert!(serde_json::to_value(&run.input)
        .unwrap()
        .get("targetDurationSeconds")
        .is_none());
    assert_eq!(run.stage, "writing");
    let task = database.start_automation_generation(&run).unwrap();
    let prepared = database.prepare_generation(&task).unwrap();
    let user: serde_json::Value = serde_json::from_str(&prepared.user).unwrap();
    assert!(user["audio"].get("targetDurationSeconds").is_none());
}

#[test]
fn automation_frontloaded_freezes_notes_and_saves_creation_when_paused() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let id = database.start_automation_generation(&run).unwrap();
    assert!(database.start_automation_generation(&run).is_err());
    let mut changed = database.get_project(&run.project_id).unwrap().input;
    changed.source_notes = "启动后另写的资料".into();
    database
        .save_project(Some(&run.project_id), changed)
        .unwrap();
    let prepared = database.prepare_generation(&id).unwrap();
    let user: serde_json::Value = serde_json::from_str(&prepared.user).unwrap();
    assert_eq!(user["book"]["sourceNotes"], "原始资料");
    assert!(user.get("durationLimits").is_none());
    assert!(user.get("audio").is_none(), "生成输入不应注入固定系列名");
    assert_eq!(database.automation_ai_result(&id).unwrap().0, "running");
    database.control_automation(&run.id, "pause").unwrap();
    database
        .finish_generation(&id, &prepared.input, super::m2_tests::publishing(), "text")
        .unwrap();
    let saved = database.automation_run(&run.id).unwrap();
    assert_eq!(saved.status, "paused");
    assert!(saved.writing_version_id.is_some());
    assert!(database
        .get_project(&run.project_id)
        .unwrap()
        .audio_duration_source
        .is_none());
    assert!(database.set_automation_stage(&run, "audio").is_err());
}

#[test]
fn automation_frontloaded_cancel_rejects_late_result_and_stale_binding() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let id = database.start_automation_generation(&run).unwrap();
    let prepared = database.prepare_generation(&id).unwrap();
    database.control_automation(&run.id, "cancel").unwrap();
    assert!(database
        .finish_generation(&id, &prepared.input, super::m2_tests::publishing(), "text")
        .is_err());
    assert!(database.start_automation_generation(&run).is_err());
    assert!(database
        .list_versions(&run.project_id, "publishing", None)
        .unwrap()
        .is_empty());
}

#[test]
fn automation_frontloaded_restart_keeps_creation_and_requires_explicit_retry() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let id = database.start_automation_generation(&run).unwrap();
    database.prepare_generation(&id).unwrap();
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    database.recover_ai_tasks().unwrap();
    database.recover_automation().unwrap();
    let paused = database.automation_run(&run.id).unwrap();
    assert_eq!(paused.writing_task_id.as_deref(), Some(id.as_str()));
    assert_eq!(database.automation_ai_result(&id).unwrap().0, "failed");
    assert!(database.prepare_generation(&id).is_err());
    database.retry_automation_generation(&paused, true).unwrap();
    assert!(database.prepare_generation(&id).is_err());
    let resumed = database.control_automation(&run.id, "resume").unwrap();
    let prepared = database.prepare_generation(&id).unwrap();
    database
        .finish_generation(&id, &prepared.input, super::m2_tests::publishing(), "text")
        .unwrap();
    database.set_automation_stage(&resumed, "audio").unwrap();
    let ready = database.automation_run(&run.id).unwrap();
    let version = ready.writing_version_id.clone();
    database.control_automation(&run.id, "pause").unwrap();
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    let snapshot = super::backup::read_snapshot(Path::new(&backup)).unwrap();
    let saved: String = snapshot.query_row("SELECT version_id FROM ai_tasks WHERE id=(SELECT writing_task_id FROM automation_runs WHERE id=?1)", [&run.id], |row| row.get(0)).unwrap();
    assert_eq!(Some(saved), version);
    assert_eq!(database.automation_run(&run.id).unwrap().stage, "audio");
}

#[test]
fn automation_frontloaded_blocks_manual_duplicate_generation() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let request = ai::GenerationInput {
        cover_template_id: None,
        chapter_id: None,
        source_snapshot: None,

        project_id: run.project_id.clone(),
        provider_id: run.input.selection.text_provider_id.clone(),

        revision: None,
    };
    assert!(database.start_generation(request.clone()).is_err());
    database.control_automation(&run.id, "cancel").unwrap();
    assert!(database.start_generation(request).is_ok());
    let mut next = run.input.selection;
    next.request_key = "next-run".into();
    assert!(database.create_automation(next, Some(account())).is_err());
}

#[test]
fn automation_v21_upgrade_preserves_post_audio_writing_and_publish_markers() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&database, &run);
    freeze_v20_schema(&database, false);
    database.with_connection(|connection| {
        super::migrate(connection)?;
        connection.execute_batch("ALTER TABLE automation_runs DROP COLUMN duration_task_id; ALTER TABLE automation_runs DROP COLUMN content_check_task_id; ALTER TABLE automation_runs DROP COLUMN widescreen_task_id; ALTER TABLE automation_runs DROP COLUMN widescreen_cover_id; ALTER TABLE automation_runs DROP COLUMN render_plan_sha256;").map_err(|e|e.to_string())?;
        freeze_model_call_index(connection);
        freeze_chapter_schema(connection);
        connection.execute("UPDATE automation_runs SET writing_task_id=?1,input_json=json_remove(input_json,'$.workflowVersion'),status='awaiting_publish',publish_started=1,publish_handed_off=1",[run.writing_task_id.as_deref().unwrap()]).map_err(|e|e.to_string())?;
        connection.pragma_update(None,"user_version",21).map_err(|e|e.to_string())
    }).unwrap();
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    let saved = database.automation_run(&run.id).unwrap();
    assert_eq!(saved.status, "paused");
    assert_eq!(saved.content_check_task_id, run.writing_task_id);
    assert!(saved.writing_task_id.is_none());
    assert_eq!(
        database.automation_publish_writing(&saved).unwrap().id,
        run.writing_version_id.unwrap()
    );
    assert!(saved.publish_started);
    assert!(database.control_automation(&saved.id, "resume").is_err());
    let snapshot = super::backup::read_snapshot(Path::new(&backup)).unwrap();
    assert_eq!(
        snapshot
            .query_row(
                "SELECT publish_handed_off FROM automation_runs",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
    assert_eq!(
        Connection::open(backup)
            .unwrap()
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        21
    );
}

#[test]
fn automation_v22_migration_conflict_rolls_back_without_changing_v21() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("conflict.sqlite3");
    let mut connection = Connection::open(&path).unwrap();
    for sql in super::MIGRATIONS.iter().take(21) {
        connection.execute_batch(sql).unwrap();
    }
    connection.pragma_update(None, "user_version", 21).unwrap();
    connection
        .execute_batch("ALTER TABLE automation_runs ADD COLUMN content_check_task_id TEXT;")
        .unwrap();
    assert!(super::migrate(&mut connection).is_err());
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        21
    );
    assert!(connection
        .prepare("SELECT duration_task_id FROM automation_runs")
        .is_err());
    assert!(connection
        .prepare("SELECT writing_task_id,publish_started,publish_handed_off FROM automation_runs")
        .is_ok());
}

#[test]
fn automation_start_is_idempotent_and_exclusive() {
    let (_directory, database, input) = setup();
    let run = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    assert_eq!(
        database
            .create_automation(input.clone(), Some(account()))
            .unwrap()
            .id,
        run.id
    );
    let mut other = input.clone();
    other.request_key = "second".into();
    assert!(database.create_automation(other, Some(account())).is_err());
    let mut changed = input;
    changed.format = "brief".into();
    assert!(database
        .create_automation(changed, Some(account()))
        .is_err());
    assert_eq!(database.active_automation_runs().unwrap().len(), 1);
    assert!(serde_json::to_value(&run.input)
        .unwrap()
        .get("targetDurationSeconds")
        .is_none());
    assert_eq!(run.input.account.as_ref().unwrap().key, account().key);
}

#[test]
fn automatic_audio_uses_saved_creation_without_legacy_duration() {
    let (_directory, database, input) = setup();
    database
        .seed_legacy_duration(&input.project_id, 900, None)
        .unwrap();
    let run = database.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&database, &run);
    database
        .seed_legacy_duration(&run.project_id, 300, None)
        .unwrap();
    assert!(database
        .start_audio_job(audio::StartAudioJobInput {
            project_id: run.project_id.clone(),
            writing_version_id: run.writing_version_id.clone().unwrap(),
            source: run.input.selection.source.clone(),
            format: "deep_dive".into(),
        })
        .is_err());
    let audio = database.start_automatic_audio(&run).unwrap();
    assert_eq!(audio.writing_version_id, run.writing_version_id);
    assert!(serde_json::to_value(&audio)
        .unwrap()
        .get("targetDurationSeconds")
        .is_none());
    assert_eq!(
        database
            .automation_run(&run.id)
            .unwrap()
            .audio_job_id
            .as_deref(),
        Some(audio.id.as_str())
    );
    assert_eq!(
        database
            .list_versions(&run.project_id, "publishing", None)
            .unwrap()
            .len(),
        1
    );
    let frozen: String = database
        .with_connection(|connection| {
            connection
                .query_row(
                    "SELECT input_json FROM audio_jobs WHERE id=?1",
                    [&audio.id],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert!(frozen.contains(crate::ai::PROMPT_VERSION));
    assert!(frozen.contains(&run.input.source_sha256));
    assert!(frozen.contains("本次保存的完整指导"));
    assert!(database.start_automatic_audio(&run).is_err());
}

#[test]
fn automatic_audio_rejects_changed_source_and_paused_stale_run() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&database, &run);
    fs::write(directory.path().join("原书.txt"), "完全不同的内容").unwrap();
    assert!(database.start_automatic_audio(&run).is_err());
    assert!(database
        .automation_run(&run.id)
        .unwrap()
        .audio_job_id
        .is_none());
    fs::write(directory.path().join("原书.txt"), "这是真实原书测试资料。").unwrap();
    database.control_automation(&run.id, "pause").unwrap();
    assert!(database.start_automatic_audio(&run).is_err());
    let count: i64 = database
        .with_connection(|connection| {
            connection
                .query_row("SELECT count(*) FROM audio_jobs", [], |row| row.get(0))
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn automatic_image_binding_rolls_back_after_pause_and_preserves_single_task() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let image = || image_generation::ImageGenerationInput {
        layout: None,
        cover_text: None,
        chapter_id: None,

        project_id: run.project_id.clone(),
        provider_id: run.input.selection.image_provider_id.clone(),
        description: "4:3原书背景".into(),
        width: 1440,
        height: 1080,
    };
    database.control_automation(&run.id, "pause").unwrap();
    assert!(database
        .start_bound_cover_generation(image(), &run.binding(Slot::LandscapeImage))
        .is_err());
    assert!(database
        .list_ai_tasks(&run.project_id, None)
        .unwrap()
        .is_empty());
    let resumed = database.control_automation(&run.id, "resume").unwrap();
    let id = database
        .start_bound_cover_generation(image(), &resumed.binding(Slot::LandscapeImage))
        .unwrap();
    assert!(database
        .start_bound_cover_generation(image(), &resumed.binding(Slot::LandscapeImage))
        .is_err());
    assert_eq!(
        database.list_ai_tasks(&run.project_id, None).unwrap().len(),
        1
    );
    assert_eq!(
        database
            .automation_run(&run.id)
            .unwrap()
            .landscape_task_id
            .as_deref(),
        Some(id.as_str())
    );
}

#[test]
fn automation_publish_policy_never_sets_manual_confirmation_and_invalidates_on_edit() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let mut publish = m4_tests::input(&database, &project);
    publish.title_confirmed = false;
    publish.covers_confirmed = false;
    publish.allow_download = false;
    publish.scheduled_at = Some(database.next_automation_schedule().unwrap());
    let task = database
        .save_bound_publish_task(None, publish.clone(), Some(&run.binding(Slot::Publish)))
        .unwrap();
    assert!(!task.input.title_confirmed && !task.input.covers_confirmed);
    assert!(task
        .checklist
        .iter()
        .filter(|item| ["title", "covers"].contains(&item.key))
        .all(|item| item.passed));
    let ready = database.prepare_publish_task(&task.id).unwrap();
    assert_eq!(ready.status, "ready");
    let snapshot = database.publish_snapshot(&task.id).unwrap();
    assert!(!snapshot.input.allow_download);
    assert!(snapshot
        .input
        .scheduled_at
        .unwrap()
        .ends_with("T01:11:00+08:00"));
    publish.title = "编辑后需要重新核对".into();
    let changed = database.save_publish_task(Some(&task.id), publish).unwrap();
    assert!(
        !changed
            .checklist
            .iter()
            .find(|item| item.key == "title")
            .unwrap()
            .passed
    );
    assert!(database.prepare_publish_task(&task.id).is_err());
}

#[test]
fn automation_restart_and_backup_keep_upload_intent_without_replay() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    database.mark_automation_upload(&run).unwrap();
    assert!(database.mark_automation_upload(&run).is_err());
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    assert!(database.restore_backup(&backup).is_err());
    database.control_automation(&run.id, "pause").unwrap();
    database.restore_backup(&backup).unwrap();
    let restored = database.automation_run(&run.id).unwrap();
    assert_eq!(restored.status, "paused");
    assert!(restored.publish_started);
    assert!(restored.run_id > run.run_id);
    database.control_automation(&run.id, "resume").unwrap();
    database.recover_automation().unwrap();
    assert_eq!(database.automation_run(&run.id).unwrap().status, "paused");
}

#[test]
fn automation_model_changes_are_detected_before_next_step() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    database.verify_automation_input(&run).unwrap();
    let mut model = run.input.text_provider.clone();
    model.model_name = "another-model".into();
    database
        .save_provider(
            Some(&run.input.selection.text_provider_id),
            model,
            None,
            &Vault::default(),
        )
        .unwrap();
    assert!(database.verify_automation_input(&run).is_err());
}

#[test]
fn automation_model_display_changes_do_not_interrupt_the_frozen_provider() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let mut renamed = run.input.text_provider.clone();
    renamed.name = "已整理的模型名称".into();
    database
        .save_provider(
            Some(&run.input.selection.text_provider_id),
            renamed,
            None,
            &Vault::default(),
        )
        .unwrap();
    assert!(database.verify_automation_input(&run).is_ok());

    let mut default = model();
    default.name = "另一任务的默认文本模型".into();
    database
        .save_provider(None, default, None, &Vault::default())
        .unwrap();
    assert!(
        !database
            .get_provider(&run.input.selection.text_provider_id)
            .unwrap()
            .input
            .is_default
    );
    assert!(database.verify_automation_input(&run).is_ok());

    let mut changed = database
        .get_provider(&run.input.selection.text_provider_id)
        .unwrap()
        .input;
    changed.base_url = "https://different.example/v1".into();
    database
        .save_provider(
            Some(&run.input.selection.text_provider_id),
            changed,
            None,
            &Vault::default(),
        )
        .unwrap();
    assert!(database.verify_automation_input(&run).is_err());
}

#[test]
fn automation_v19_upgrade_keeps_previous_data_and_manual_defaults() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("v19.sqlite3");
    let connection = Connection::open(&path).unwrap();
    for sql in MIGRATIONS.iter().take(19) {
        connection.execute_batch(sql).unwrap();
    }
    connection.pragma_update(None, "user_version", 19).unwrap();
    connection
        .execute(
            "INSERT INTO app_settings(key,value) VALUES('old-setting','keep')",
            [],
        )
        .unwrap();
    drop(connection);
    let database = Database::open(path);
    database
        .with_connection(|connection| {
            assert_eq!(
                connection
                    .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
                    .unwrap(),
                MIGRATIONS.len() as u32
            );
            assert_eq!(
                connection
                    .query_row(
                        "SELECT value FROM app_settings WHERE key='old-setting'",
                        [],
                        |row| row.get::<_, String>(0)
                    )
                    .unwrap(),
                "keep"
            );
            assert_eq!(
                connection
                    .query_row("SELECT count(*) FROM automation_runs", [], |row| row
                        .get::<_, i64>(0))
                    .unwrap(),
                0
            );
            Ok(())
        })
        .unwrap();
}

fn freeze_model_call_index(connection: &Connection) {
    connection.execute_batch("DROP INDEX model_calls_recent; CREATE INDEX model_calls_recent ON model_calls(started_at DESC);").unwrap();
}

fn freeze_chapter_schema(connection: &Connection) {
    connection
        .execute_batch("DROP TABLE IF EXISTS background_music_assets; ALTER TABLE publish_tasks DROP COLUMN platform; ALTER TABLE publish_tasks DROP COLUMN visibility; ALTER TABLE publish_tasks DROP COLUMN kuaishou_collection; ALTER TABLE publish_tasks DROP COLUMN kuaishou_allow_duet; ALTER TABLE publish_tasks DROP COLUMN kuaishou_show_nearby;")
        .unwrap();
    connection
        .execute_batch("ALTER TABLE model_providers DROP COLUMN retry_count; ALTER TABLE model_calls DROP COLUMN provider_name;")
        .unwrap();
    // Historical fixtures must also restore the pre-v26 editor constraint exactly.
    let expected = Connection::open_in_memory().unwrap();
    for sql in MIGRATIONS.iter().take(25) {
        expected.execute_batch(sql).unwrap();
    }
    let editor_sql: String = expected
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name='editor_drafts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    connection.execute_batch("ALTER TABLE editor_drafts RENAME TO editor_drafts_fixture; DROP INDEX editor_drafts_project;").unwrap();
    connection.execute_batch(&editor_sql).unwrap();
    connection.execute_batch("INSERT INTO editor_drafts SELECT * FROM editor_drafts_fixture; DROP TABLE editor_drafts_fixture; CREATE INDEX editor_drafts_project ON editor_drafts(project_id);").unwrap();
    connection.execute_batch("UPDATE automation_runs SET input_json=json_remove(json_set(input_json,'$.selection.sourceAssetId',json_extract(input_json,'$.selection.source.assetId')),'$.selection.source');
        ALTER TABLE writing_versions DROP COLUMN source_snapshot_json;
        ALTER TABLE writing_versions DROP COLUMN chapter_id;
        ALTER TABLE ai_tasks DROP COLUMN chapter_id;
        ALTER TABLE audio_jobs DROP COLUMN chapter_id;
        ALTER TABLE video_jobs DROP COLUMN chapter_id;
        ALTER TABLE automation_runs DROP COLUMN chapter_id;
        ALTER TABLE cover_versions DROP COLUMN chapter_id;
        ALTER TABLE publish_tasks DROP COLUMN chapter_id;
        ALTER TABLE assets DROP COLUMN chapter_id;
        DROP TABLE book_chapters;").unwrap();
    // Restore the original CHECK constraint and exact column order for old backup fixtures.
    let version = if connection.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('automation_runs') WHERE name='widescreen_task_id')", [], |r| r.get::<_, bool>(0)).unwrap() { 23 }
        else if connection.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('automation_runs') WHERE name='duration_task_id')", [], |r| r.get::<_, bool>(0)).unwrap() { 22 } else { 21 };
    freeze_automation_schema(connection, version);
}

fn freeze_automation_schema(connection: &Connection, version: usize) {
    let expected = Connection::open_in_memory().unwrap();
    for sql in MIGRATIONS.iter().take(version) {
        expected.execute_batch(sql).unwrap();
    }
    let schema: String = expected
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name='automation_runs'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let columns: String = expected
        .query_row(
            "SELECT group_concat(name, ',') FROM pragma_table_info('automation_runs')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    connection.execute_batch("DROP INDEX automation_single_active; DROP INDEX automation_project; ALTER TABLE automation_runs RENAME TO automation_fixture;").unwrap();
    connection.execute_batch(&schema).unwrap();
    connection.execute_batch(&format!("INSERT INTO automation_runs ({columns}) SELECT {columns} FROM automation_fixture; DROP TABLE automation_fixture; CREATE UNIQUE INDEX automation_single_active ON automation_runs((1))
WHERE status IN ('running','paused','waiting_user','awaiting_publish'); CREATE INDEX automation_project ON automation_runs(project_id,created_at);")).unwrap();
}

fn freeze_v20_schema(database: &Database, missing_markers: bool) {
    database
        .with_connection(|connection| {
            let tx = connection.transaction().unwrap();
            freeze_chapter_schema(&tx);
            tx.execute_batch("DROP INDEX automation_single_active; DROP INDEX automation_project; ALTER TABLE automation_runs RENAME TO automation_previous;").unwrap();
            let sql = MIGRATIONS[19]
                .lines()
                .filter(|line| !missing_markers || !(line.trim_start().starts_with("publish_started ") || line.trim_start().starts_with("publish_handed_off ")))
                .collect::<Vec<_>>()
                .join("\n");
            tx.execute_batch(&sql).unwrap();
            let columns = "id,request_key,project_id,input_json,status,stage,run_id,error,audio_job_id,video_job_id,writing_task_id,landscape_task_id,portrait_task_id,landscape_cover_id,portrait_cover_id,publish_task_id,publish_input_json,created_at,updated_at";
            tx.execute_batch(&format!("INSERT INTO automation_runs({columns}) SELECT {columns} FROM automation_previous;")).unwrap();
            if !missing_markers {
                tx.execute_batch("UPDATE automation_runs SET publish_started=(SELECT publish_started FROM automation_previous WHERE id=automation_runs.id),publish_handed_off=(SELECT publish_handed_off FROM automation_previous WHERE id=automation_runs.id);").unwrap();
            }
            tx.execute_batch("DROP TABLE automation_previous; PRAGMA user_version=20;").unwrap();
            freeze_model_call_index(&tx);
            tx.commit().unwrap();
            Ok(())
        })
        .unwrap();
}

#[test]
fn automation_legacy_v20_reopens_and_restores_without_losing_the_run() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&database, &run);
    let audio = database.start_automatic_audio(&run).unwrap();
    freeze_v20_schema(&database, true);
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    drop(database);

    let database = Database::open(directory.path().join("data.sqlite3"));
    let upgraded = database.automation_run(&run.id).unwrap();
    assert_eq!(upgraded.audio_job_id.as_deref(), Some(audio.id.as_str()));
    assert_eq!(upgraded.input.source_sha256, run.input.source_sha256);
    assert!(!upgraded.publish_started);
    assert_eq!(upgraded.input.workflow_version, 0);
    assert!(database.control_automation(&run.id, "resume").is_err());
    assert_eq!(
        database.audio_job(&audio.id).unwrap().writing_version_id,
        run.writing_version_id
    );
    let snapshot = super::backup::read_snapshot(Path::new(&backup)).unwrap();
    assert_eq!(
        snapshot
            .query_row("SELECT id FROM automation_runs", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        run.id
    );
    assert_eq!(
        snapshot
            .query_row("SELECT status FROM automation_runs", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "paused"
    );
    let source = Connection::open(&backup).unwrap();
    assert_eq!(
        source
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        20
    );
    assert!(source
        .prepare("SELECT publish_started FROM automation_runs")
        .is_err());
    database
        .create_backup(directory.path().to_str().unwrap())
        .and_then(|path| super::backup::read_snapshot(Path::new(&path)).map(|_| ()))
        .unwrap();
}

#[test]
fn automation_v20_upgrade_keeps_existing_upload_and_handoff_markers() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    database.mark_automation_upload(&run).unwrap();
    database
        .with_connection(|c| {
            c.execute("UPDATE automation_runs SET publish_handed_off=1", [])
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
        .unwrap();
    freeze_v20_schema(&database, false);
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    drop(database);

    for _ in 0..2 {
        let database = Database::open(directory.path().join("data.sqlite3"));
        assert!(database.automation_run(&run.id).unwrap().publish_started);
        database
            .with_connection(|c| {
                assert_eq!(
                    c.query_row("SELECT publish_handed_off FROM automation_runs", [], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap(),
                    1
                );
                Ok(())
            })
            .unwrap();
    }
    let snapshot = super::backup::read_snapshot(Path::new(&backup)).unwrap();
    assert_eq!(
        snapshot
            .query_row(
                "SELECT publish_started,publish_handed_off FROM automation_runs",
                [],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            )
            .unwrap(),
        (1, 1)
    );
}

#[test]
fn automation_legacy_v20_failed_upgrade_keeps_the_original_schema_and_run() {
    let (directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    freeze_v20_schema(&database, true);
    database
        .with_connection(|c| {
            c.execute_batch("CREATE TABLE automation_runs_previous (original TEXT);")
                .map_err(|e| e.to_string())
        })
        .unwrap();
    drop(database);
    let path = directory.path().join("data.sqlite3");
    assert!(Database::open(path.clone()).read().is_err());
    let original = Connection::open(path).unwrap();
    assert_eq!(
        original
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        20
    );
    assert_eq!(
        original
            .query_row("SELECT id FROM automation_runs", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        run.id
    );
    assert!(original
        .prepare("SELECT publish_started FROM automation_runs")
        .is_err());
    assert_eq!(original.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('automation_single_active','automation_project')", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
}

#[test]
fn automation_legacy_v20_backup_still_rejects_unexpected_schema_changes() {
    let (directory, database, input) = setup();
    database.create_automation(input, Some(account())).unwrap();
    freeze_v20_schema(&database, true);
    database
        .with_connection(|c| {
            c.execute_batch("ALTER TABLE automation_runs ADD COLUMN unexpected TEXT;")
                .map_err(|e| e.to_string())
        })
        .unwrap();
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    assert!(super::backup::read_snapshot(Path::new(&backup))
        .err()
        .unwrap()
        .contains("结构不匹配"));
}

#[test]
fn automation_late_cover_failure_does_not_pause_the_next_size_or_generation() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    database
        .set_automation_stage(&run, "portrait_cover")
        .unwrap();
    database
        .fail_automation_cover(&run.id, run.run_id, "landscape_cover", None)
        .unwrap();
    assert_eq!(database.automation_run(&run.id).unwrap().status, "running");
    database.control_automation(&run.id, "pause").unwrap();
    let resumed = database.control_automation(&run.id, "resume").unwrap();
    database
        .fail_automation_cover(&run.id, run.run_id, "portrait_cover", None)
        .unwrap();
    assert_eq!(database.automation_run(&run.id).unwrap().status, "running");
    database
        .fail_automation_cover(&run.id, resumed.run_id, "portrait_cover", None)
        .unwrap();
    assert_eq!(
        database.automation_run(&run.id).unwrap().status,
        "waiting_user"
    );
}

fn transcript_fixture() -> (tempfile::TempDir, Database, AutomationRun) {
    transcript_fixture_for(false)
}

fn transcript_fixture_for(chapter: bool) -> (tempfile::TempDir, Database, AutomationRun) {
    transcript_fixture_with_theme(chapter, false, covers::CoverTextMode::Overlay)
}

fn transcript_fixture_with_theme(
    chapter: bool,
    detailed_ink: bool,
    cover_text_mode: covers::CoverTextMode,
) -> (tempfile::TempDir, Database, AutomationRun) {
    transcript_fixture_with_mode(chapter, detailed_ink, cover_text_mode, "animation")
}

fn transcript_fixture_with_mode(
    chapter: bool,
    detailed_ink: bool,
    cover_text_mode: covers::CoverTextMode,
    video_mode: &str,
) -> (tempfile::TempDir, Database, AutomationRun) {
    transcript_fixture_with_layout(chapter, detailed_ink, cover_text_mode, video_mode, false)
}

fn transcript_fixture_with_layout(
    chapter: bool,
    detailed_ink: bool,
    cover_text_mode: covers::CoverTextMode,
    video_mode: &str,
    blue_gold: bool,
) -> (tempfile::TempDir, Database, AutomationRun) {
    let (directory, database, mut input) = setup();
    input.video_mode = video_mode.into();
    if video_mode == "static" {
        input.video_subtitle = serde_json::from_value(serde_json::json!({"fontSize":96,"position":"center","textColor":"#ffd166","effectColor":"#123456","style":"box","bold":true})).unwrap();
    }
    input.cover_text_mode = cover_text_mode;
    if blue_gold {
        input.cover_template_id = Some(covers::BLUE_GOLD.into());
        input.cover_footer = Some("经典名著 · 深度解读".into());
    }
    if chapter {
        let chapter = database
            .save_chapter(
                &input.project_id,
                None,
                chapters::ChapterInput {
                    title: "第一章：细读与理解".into(),
                    content: "实际声音里的句子".into(),
                },
            )
            .unwrap();
        input.source = audio::AudioSourceInput::Chapter {
            chapter_id: chapter.id,
        };
    }
    let run = database.create_automation(input, Some(account())).unwrap();
    if detailed_ink {
        // Reproduce a frozen historical run without reopening ink creation.
        database.with_connection(|c| {
            c.execute("UPDATE automation_runs SET input_json=json_set(input_json,'$.selection.theme','ink','$.selection.detailedInk',json('true')) WHERE id=?1",[&run.id]).map_err(|e|e.to_string())?;
            Ok(())
        }).unwrap();
    }
    let run = database.automation_run(&run.id).unwrap();
    let run = finish_creation(&database, &run);
    let audio = database.start_automatic_audio(&run).unwrap();
    let path = directory.path().join("original.wav");
    fs::write(&path, b"audio fixture").unwrap();
    let asset = database
        .link_asset(
            &run.project_id,
            path.to_str().unwrap(),
            None,
            run.chapter_id.as_deref(),
        )
        .unwrap();
    let hash = super::audio::hash_file(&path).unwrap().1;
    database
        .with_connection(|c| {
            c.execute(
                "UPDATE audio_jobs SET status='succeeded',asset_id=?1,output_sha256=?2 WHERE id=?3",
                rusqlite::params![asset, hash, audio.id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    let run = database.automation_run(&run.id).unwrap();
    let video = database
        .create_bound_video_job(
            video::StartVideoInput {
                mode: crate::video::animation_mode(),
                static_config: None,
                background_music: None,
                chapter_id: run.chapter_id.clone(),

                project_id: run.project_id.clone(),
                audio_asset_id: asset,
                subtitle_asset_id: None,
                provider_id: run.input.selection.text_provider_id.clone(),
                theme: Some(run.input.selection.theme.clone()),
                image_provider_id: run
                    .input
                    .selection
                    .detailed_ink
                    .then(|| run.input.selection.image_provider_id.clone()),
            },
            Some(&run.binding(Slot::Video)),
        )
        .unwrap();
    assert_eq!(video.plan.theme, run.input.selection.theme);
    let run = database.automation_run(&run.id).unwrap();
    let video = database
        .claim_bound_video_job(
            &video.id,
            crate::video::VideoWork::Transcript,
            Some(&run.input.selection.text_provider_id),
            Some(&run),
        )
        .unwrap();
    assert!(database
        .finish_video_transcript(&video.id, video.run_id)
        .is_err());
    let mut plan = video.plan;
    plan.duration = 2.0;
    plan.cues = vec![crate::video::Cue {
        start: 0.0,
        end: 2.0,
        text: "实际声音里的句子".into(),
    }];
    let mut review = crate::video::subtitles::SubtitleReview::new(Default::default());
    review.completed = 1;
    plan.subtitle_review = Some(review);
    database
        .save_video_progress(&video.id, video.run_id, &plan, "proofreading")
        .unwrap();
    let subtitle = directory.path().join("proofread.srt");
    fs::write(&subtitle, crate::video::to_srt(&plan.cues)).unwrap();
    database
        .register_video_subtitle(&video.id, video.run_id, &subtitle)
        .unwrap();
    database
        .finish_video_transcript(&video.id, video.run_id)
        .unwrap();
    let ready = database.video_job(&video.id).unwrap();
    assert_eq!(ready.status, "draft");
    assert_eq!(ready.stage, "transcript_ready");
    assert!(ready.plan.scenes.is_empty());
    database
        .set_automation_stage(&run, "content_check")
        .unwrap();
    let run = database.automation_run(&run.id).unwrap();
    (directory, database, run)
}

#[test]
fn automatic_content_check_preserves_audio_and_does_not_duplicate_consistent_version() {
    let (_dir, db, run) = transcript_fixture();
    let id = db.create_content_check_task(&run).unwrap();
    let input: serde_json::Value =
        serde_json::from_str(&db.prepare_content_check_task(&id).unwrap()).unwrap();
    assert_eq!(
        input["sourceVersionId"],
        run.writing_version_id.clone().unwrap()
    );
    db.finish_content_check_task(
        &id,
        r#"{"verified":true,"reason":"符合实际讲述","changes":{}}"#,
    )
    .unwrap();
    let run = db.automation_run(&run.id).unwrap();
    assert_eq!(run.final_writing_version_id, run.writing_version_id);
    assert_eq!(
        db.list_versions(&run.project_id, "publishing", None)
            .unwrap()
            .len(),
        1
    );
    db.verify_automation_content(&run).unwrap();
    assert!(db
        .finish_content_check_task(&id, r#"{"verified":true,"reason":"重复","changes":{}}"#)
        .is_err());
    let mut video = db.video_job(run.video_job_id.as_ref().unwrap()).unwrap();
    video.plan.scenes=vec![serde_json::from_value(serde_json::json!({"first":0,"last":0,"kind":"opening","title":"阅读","beats":[{"cue":0,"object":"book","action":"draw","label":"书"}]})).unwrap()];
    db.with_connection(|c| {
        c.execute(
            "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
            rusqlite::params![serde_json::to_string(&video.plan).unwrap(), video.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    db.verify_automation_content(&run).unwrap();
    video.plan.cues[0].text = "改写字幕".into();
    db.with_connection(|c| {
        c.execute(
            "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
            rusqlite::params![serde_json::to_string(&video.plan).unwrap(), video.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    assert!(db.verify_automation_content(&run).is_err());
    assert!(db
        .claim_video_job(&video.id, crate::video::VideoWork::Prepare, None)
        .is_err());
}

#[test]
fn automatic_content_check_warnings_continue_and_survive_stage_changes_and_reopen() {
    for chapter in [false, true] {
        let (directory, db, run) = transcript_fixture_for(chapter);
        let task = db.create_content_check_task(&run).unwrap();
        db.prepare_content_check_task(&task).unwrap();
        let warning = if chapter {
            "00:13—00:36 的开场只报出章节编号，字幕中疑似遗漏完整章节名称，请试听确认。"
        } else {
            "00:13—00:36 的开场字幕中疑似遗漏本期书名，请试听确认。"
        };
        let response = serde_json::json!({
            "verified": true,
            "reason": "发布文案仅保留本期可确认的内容",
            "changes": {},
            "warnings": [warning]
        });
        db.finish_content_check_task(&task, &response.to_string())
            .expect("内容疑点不应暂停后续制作");
        let checked = db.automation_run(&run.id).unwrap();
        assert_eq!(checked.status, "running");
        assert!(checked.error.is_empty());
        assert_eq!(checked.final_writing_version_id, run.writing_version_id);
        assert_eq!(checked.audio_job_id, run.audio_job_id);
        assert_eq!(checked.video_job_id, run.video_job_id);
        db.verify_automation_content(&checked).unwrap();
        db.set_automation_stage(&checked, "landscape_image")
            .unwrap();
        let advanced = db.automation_run(&run.id).unwrap();
        assert_eq!(advanced.stage, "landscape_image");
        assert_eq!(advanced.status, "running");
        assert_eq!(
            serde_json::to_value(&advanced).unwrap()["contentCheckWarnings"],
            response["warnings"]
        );
        db.control_automation(&run.id, "pause").unwrap();
        drop(db);
        let reopened = Database::open(directory.path().join("data.sqlite3"));
        let resumed = reopened.control_automation(&run.id, "resume").unwrap();
        assert_eq!(resumed.stage, "landscape_image");
        assert_eq!(
            serde_json::to_value(&resumed).unwrap()["contentCheckWarnings"],
            response["warnings"]
        );
        reopened.verify_automation_content(&resumed).unwrap();
    }
}

#[test]
fn automatic_content_check_retries_a_legacy_audio_quality_rejection_with_current_prompt() {
    let (_directory, db, run) = transcript_fixture_for(true);
    let task = db.create_content_check_task(&run).unwrap();
    let original_input = db.prepare_content_check_task(&task).unwrap();
    let error = db.finish_content_check_task(&task,
        r#"{"verified":false,"reason":"04:30—05:14 的人物心理推断缺少本章依据，保留原声交由处理","changes":{}}"#
    ).unwrap_err();
    assert!(error.contains("无法完成内容校核"));
    db.end_generation(&task, "failed", "storage", &error)
        .unwrap();
    db.with_connection(|c| {
        c.execute(
            "UPDATE ai_tasks SET prompt_version='content-check-v2' WHERE id=?1",
            [&task],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    db.set_automation_status(&run, "waiting_user", &error)
        .unwrap();
    let waiting = db.automation_run(&run.id).unwrap();
    assert!(waiting.content_check_warnings.is_empty());
    db.retry_automation_generation(&waiting, false).unwrap();
    let resumed = db.control_automation(&run.id, "resume").unwrap();
    assert_eq!(resumed.content_check_task_id.as_ref(), Some(&task));
    assert_eq!(
        db.prepare_content_check_task(&task).unwrap(),
        original_input
    );
    let version: String = db
        .with_connection(|c| {
            c.query_row(
                "SELECT prompt_version FROM ai_tasks WHERE id=?1",
                [&task],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(version, crate::ai::content_check::VERSION);
    db.finish_content_check_task(&task,
        r#"{"verified":true,"reason":"发布材料保留有依据的内容，音频疑点另作提醒","changes":{},"warnings":["04:30—05:14 的人物心理推断可能缺少章节依据，发布前请试听确认。"]}"#
    ).unwrap();
    let checked = db.automation_run(&run.id).unwrap();
    assert_eq!(checked.content_check_warnings.len(), 1);
    assert_eq!(checked.audio_job_id, run.audio_job_id);
    assert_eq!(checked.video_job_id, run.video_job_id);
    assert_eq!(checked.final_writing_version_id, run.writing_version_id);
    db.verify_automation_content(&checked).unwrap();
    db.set_automation_stage(&checked, "landscape_image")
        .unwrap();
    assert_eq!(db.automation_run(&run.id).unwrap().status, "running");
}

#[test]
fn automatic_content_check_accepts_actual_audio_beyond_target_and_two_hours() {
    let (_directory, database, run) = transcript_fixture();
    let mut video = database
        .video_job(run.video_job_id.as_ref().unwrap())
        .unwrap();
    video.plan.duration = 10800.0;
    video.plan.cues[0].end = 10800.0;
    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE video_jobs SET plan_json=?1 WHERE id=?2",
                    rusqlite::params![serde_json::to_string(&video.plan).unwrap(), video.id],
                )
                .map_err(|error| error.to_string())?;
            Ok(())
        })
        .unwrap();
    let task = database.create_content_check_task(&run).unwrap();
    database.prepare_content_check_task(&task).unwrap();
    database
        .finish_content_check_task(
            &task,
            r#"{"verified":true,"reason":"符合实际讲述","changes":{}}"#,
        )
        .unwrap();
    let saved = database.automation_run(&run.id).unwrap();
    database.verify_automation_content(&saved).unwrap();
    assert_eq!(saved.input.source_sha256, run.input.source_sha256);
    assert_eq!(
        database.video_job(&video.id).unwrap().plan.duration,
        10800.0
    );
    assert_eq!(saved.final_writing_version_id, run.writing_version_id);
}

#[test]
fn automatic_content_check_revises_only_needed_fields_and_rejects_late_changes() {
    let (_dir, db, run) = transcript_fixture();
    let id = db.create_content_check_task(&run).unwrap();
    db.prepare_content_check_task(&id).unwrap();
    assert!(db
        .finish_content_check_task(
            &id,
            r#"{"verified":true,"reason":"不允许","changes":{"audioPrompt":"替换音频指导"}}"#
        )
        .is_err());
    assert_eq!(
        db.list_versions(&run.project_id, "publishing", None)
            .unwrap()
            .len(),
        1
    );
    db.control_automation(&run.id, "pause").unwrap();
    db.finish_content_check_task(
        &id,
        r#"{"verified":true,"reason":"标题应对应实际内容","changes":{"title":"实际声音里的句子"}}"#,
    )
    .unwrap();
    let saved = db.automation_run(&run.id).unwrap();
    assert_eq!(saved.status, "paused");
    let mut expected =
        serde_json::to_value(db.automation_writing(&saved).unwrap().content).unwrap();
    expected["title"] = serde_json::json!("实际声音里的句子");
    assert_eq!(
        serde_json::to_value(db.automation_publish_writing(&saved).unwrap().content).unwrap(),
        expected
    );
    assert_eq!(
        db.audio_job_prompt(run.audio_job_id.as_ref().unwrap())
            .unwrap(),
        expected["audioPrompt"].as_str().unwrap()
    );
    assert_eq!(
        db.list_versions(&run.project_id, "publishing", None)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn automatic_content_check_rejects_subtitle_changes_while_request_is_running() {
    let (_dir, db, run) = transcript_fixture();
    let id = db.create_content_check_task(&run).unwrap();
    db.prepare_content_check_task(&id).unwrap();
    db.with_connection(|c|{c.execute("UPDATE video_jobs SET plan_json=json_set(plan_json,'$.cues[0].text','新字幕') WHERE id=?1",[&run.video_job_id]).map_err(|e|e.to_string())?;Ok(())}).unwrap();
    assert!(db
        .finish_content_check_task(&id, r#"{"verified":true,"reason":"之前一致","changes":{}}"#)
        .is_err());
    assert_eq!(
        db.list_versions(&run.project_id, "publishing", None)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn automatic_schedule_renews_only_before_hand_off_and_preserves_same_task() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let mut input = m4_tests::input(&database, &project);
    input.title_confirmed = false;
    input.covers_confirmed = false;
    input.allow_download = false;
    input.scheduled_at = Some(database.next_automation_schedule().unwrap());
    let task = database
        .save_bound_publish_task(None, input, Some(&run.binding(Slot::Publish)))
        .unwrap();
    let expire = || {
        database.with_connection(|connection| {
        let expired = "2000-01-01T01:11:00+08:00";
        connection.execute("UPDATE publish_tasks SET scheduled_at=?1 WHERE id=?2",rusqlite::params![expired,task.id]).map_err(|e|e.to_string())?;
        connection.execute("UPDATE automation_runs SET publish_input_json=json_set(publish_input_json,'$.scheduledAt',?1) WHERE id=?2",rusqlite::params![expired,run.id]).map_err(|e|e.to_string())?;
        Ok(())
    }).unwrap()
    };
    expire();
    assert!(database.renew_automatic_schedule(&task.id).unwrap());
    let prepared = database.prepare_publish_task(&task.id).unwrap();
    assert_eq!(prepared.id, task.id);
    assert!(!prepared.input.allow_download);
    assert!(prepared
        .input
        .scheduled_at
        .unwrap()
        .ends_with("T01:11:00+08:00"));
    assert!(database.publish_snapshot(&task.id).is_ok());
    database.hand_off_automatic_publish(&task.id).unwrap();
    expire();
    assert!(!database.renew_automatic_schedule(&task.id).unwrap());
    assert!(database.publish_snapshot(&task.id).is_err());
}

#[test]
fn automatic_schedule_renewal_preserves_selected_hour_and_minute() {
    let (_directory, database, mut input) = setup();
    input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let mut publish = m4_tests::input(&database, &project);
    publish.title_confirmed = false;
    publish.covers_confirmed = false;
    publish.allow_download = false;
    publish.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let task = database
        .save_bound_publish_task(None, publish, Some(&run.binding(Slot::Publish)))
        .unwrap();
    database
        .with_connection(|connection| {
            let expired = "2000-01-01T18:30:00+08:00";
            connection
                .execute(
                    "UPDATE publish_tasks SET scheduled_at=?1 WHERE id=?2",
                    rusqlite::params![expired, task.id],
                )
                .map_err(|e| e.to_string())?;
            connection
                .execute(
                    "UPDATE automation_runs SET publish_input_json=json_set(publish_input_json,'$.scheduledAt',?1) WHERE id=?2",
                    rusqlite::params![expired, run.id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    assert!(database.renew_automatic_schedule(&task.id).unwrap());
    let renewed = database.prepare_publish_task(&task.id).unwrap();
    assert!(renewed
        .input
        .scheduled_at
        .as_deref()
        .unwrap()
        .ends_with("T18:30:00+08:00"));
    assert!(database.publish_snapshot(&task.id).is_ok());
}

#[test]
fn douyin_submission_requires_frozen_authorization_and_never_replays_after_restart() {
    for delivery in ["pool", "upload", "submit"] {
        let (directory, database, mut input) = setup();
        input.publish_delivery = delivery.into();
        input.publish_mode = "immediate".into();
        if delivery == "submit" {
            assert!(database.create_automation(input.clone(), None).is_err());
        }
        let run = database.create_automation(input, Some(account())).unwrap();
        let project = database.get_project(&run.project_id).unwrap();
        let mut publish = m4_tests::input(&database, &project);
        publish.title_confirmed = false;
        publish.covers_confirmed = false;
        let task = database
            .save_bound_publish_task(None, publish.clone(), Some(&run.binding(Slot::Publish)))
            .unwrap();
        database.prepare_publish_task(&task.id).unwrap();
        database
            .with_connection(|c| {
                c.execute(
                    "UPDATE automation_runs SET stage='publishing' WHERE id=?1",
                    [&run.id],
                )
                .map_err(|e| e.to_string())
            })
            .unwrap();
        let reserve = |generation, materials| {
            database.reserve_douyin_submission(&task.id, generation, materials)
        };
        assert!(reserve(run.run_id, &publish).is_err());
        database
            .mark_publish_task_upload_started(&task.id, false)
            .unwrap();
        assert!(reserve(run.run_id + 1, &publish).is_err());
        let mut changed = publish.clone();
        changed.title.push('改');
        assert!(reserve(run.run_id, &changed).is_err());
        if delivery != "submit" {
            assert!(reserve(run.run_id, &publish).is_err());
            continue;
        }
        reserve(run.run_id, &publish).unwrap();
        assert!(reserve(run.run_id, &publish).is_err());
        drop(database);
        let db = Database::open(directory.path().join("data.sqlite3"));
        db.recover_automation().unwrap();
        assert!(db
            .reserve_douyin_submission(&task.id, run.run_id, &publish)
            .is_err());
        assert!(db.publish_snapshot(&task.id).is_err());
        assert!(db.prepare_publish_task(&task.id).is_err());
        assert!(db.save_publish_task(Some(&task.id), changed).is_err());
        assert_eq!(
            db.list_publish_tasks(&project.id, None).unwrap()[0]
                .douyin_submission
                .as_deref(),
            Some("unknown")
        );
        db.accept_douyin_submission(&task.id).unwrap();
        assert!(db.accept_douyin_submission(&task.id).is_err());
        assert_eq!(db.automation_run(&run.id).unwrap().status, "completed");
        let accepted = db.list_publish_tasks(&project.id, None).unwrap().remove(0);
        assert_eq!(accepted.douyin_submission.as_deref(), Some("accepted"));
        assert_eq!(accepted.status, "ready");
        assert!(accepted.record.is_none());
        assert_eq!(
            db.project_progress(&project.id, None)
                .unwrap()
                .last()
                .unwrap()
                .status,
            "已提交"
        );
        assert_eq!(db.workflow_snapshot().unwrap().resume[0].status, "accepted");
    }
}

#[test]
fn mark_publish_task_upload_started_guards_repeats_and_ended_runs() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let manual_input = m4_tests::input(&database, &project);
    let manual_task = database
        .save_publish_task(None, manual_input.clone())
        .unwrap();
    assert!(database
        .mark_publish_task_upload_started(&manual_task.id, false)
        .is_ok());

    let mut bound_input = manual_input;
    bound_input.title_confirmed = false;
    bound_input.covers_confirmed = false;
    let bound_task = database
        .save_bound_publish_task(None, bound_input, Some(&run.binding(Slot::Publish)))
        .unwrap();
    assert!(database
        .mark_publish_task_upload_started(&bound_task.id, false)
        .is_ok());
    assert!(database.automation_run(&run.id).unwrap().publish_started);
    assert!(database
        .mark_publish_task_upload_started(&bound_task.id, false)
        .is_err());
    assert!(database
        .mark_publish_task_upload_started(&bound_task.id, true)
        .is_ok());

    database.control_automation(&run.id, "cancel").unwrap();
    assert!(database
        .mark_publish_task_upload_started(&bound_task.id, true)
        .is_err());
}

#[test]
fn hand_off_syncs_waiting_or_paused_publishing_run_without_overwriting_running_or_cancelled() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let project = database.get_project(&run.project_id).unwrap();
    let mut publish = m4_tests::input(&database, &project);
    publish.title_confirmed = false;
    publish.covers_confirmed = false;
    let task = database
        .save_bound_publish_task(None, publish, Some(&run.binding(Slot::Publish)))
        .unwrap();
    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE automation_runs SET stage='publishing', status='waiting_user', error='待人工确认' WHERE id=?1",
                    [&run.id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    database.hand_off_automatic_publish(&task.id).unwrap();
    let synced = database.automation_run(&run.id).unwrap();
    assert_eq!(synced.status, "awaiting_publish");
    assert!(synced.error.contains("最终发布"));

    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE automation_runs SET status='paused', error='已暂停' WHERE id=?1",
                    [&run.id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    database.hand_off_automatic_publish(&task.id).unwrap();
    assert_eq!(
        database.automation_run(&run.id).unwrap().status,
        "awaiting_publish"
    );

    database
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE automation_runs SET status='running', error='' WHERE id=?1",
                    [&run.id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    database.hand_off_automatic_publish(&task.id).unwrap();
    assert_eq!(database.automation_run(&run.id).unwrap().status, "running");

    database.control_automation(&run.id, "cancel").unwrap();
    database.hand_off_automatic_publish(&task.id).unwrap();
    assert_eq!(
        database.automation_run(&run.id).unwrap().status,
        "cancelled"
    );
}

#[test]
fn queued_automation_schedule_skips_cancelled_and_handles_deleted_predecessor() {
    let (directory, database, mut input) = setup();
    input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();

    let second_project = m4_tests::project(&database);
    let source_path = directory.path().join("原书.txt");
    let second_asset = database
        .link_asset(
            &second_project.id,
            source_path.to_str().unwrap(),
            None,
            None,
        )
        .unwrap();
    let mut second_input = input.clone();
    second_input.project_id = second_project.id.clone();
    second_input.source = audio::AudioSourceInput::Asset {
        asset_id: second_asset,
    };
    second_input.request_key = "chain-second".into();
    second_input.scheduled_at = Some("2099-03-01T09:00:00+08:00".into());
    second_input.schedule_from_run_id = Some(first.id.clone());
    let second = database
        .create_automation(second_input, Some(account()))
        .unwrap();

    let third_project = m4_tests::project(&database);
    let third_asset = database
        .link_asset(&third_project.id, source_path.to_str().unwrap(), None, None)
        .unwrap();
    let mut third_input = input.clone();
    third_input.project_id = third_project.id;
    third_input.source = audio::AudioSourceInput::Asset {
        asset_id: third_asset,
    };
    third_input.request_key = "chain-third".into();
    third_input.scheduled_at = Some("2099-04-01T10:15:00+08:00".into());
    third_input.schedule_from_run_id = Some(second.id.clone());
    let third = database
        .create_automation(third_input, Some(account()))
        .unwrap();

    database.control_automation(&second.id, "cancel").unwrap();
    assert_eq!(
        database.automation_schedule(&third).unwrap().as_deref(),
        Some("2099-01-06T18:30:00+08:00")
    );

    database.delete_project(&input.project_id).unwrap();
    assert_eq!(
        database.automation_schedule(&third).unwrap().as_deref(),
        Some("2099-04-01T10:15:00+08:00")
    );
}

#[test]
fn automatic_three_covers_retry_locally_then_freeze_the_same_video_plan() {
    use super::automation::COVER_STEPS;
    use covers::CoverTextMode::{Embedded, Overlay};
    for (chapter, detailed_ink, mode, video_mode) in [
        (false, false, Overlay, "animation"),
        (true, false, Overlay, "animation"),
        (false, true, Overlay, "animation"),
        (true, true, Overlay, "animation"),
        (false, false, Embedded, "animation"),
        (true, false, Embedded, "animation"),
        (false, false, Overlay, "static"),
        (true, false, Overlay, "static"),
        (false, false, Embedded, "static"),
        (true, false, Embedded, "static"),
    ] {
        let (_dir, db, run) =
            transcript_fixture_with_mode(chapter, detailed_ink, mode.clone(), video_mode);
        let template = if mode != Overlay {
            None
        } else if video_mode == "static" {
            Some(if chapter { "classic" } else { "spotlight" })
        } else if detailed_ink {
            Some("signal")
        } else {
            None
        };
        if let Some(template) = template {
            db.with_connection(|c| {
                c.execute("UPDATE automation_runs SET input_json=json_set(input_json,'$.selection.coverTemplateId',?1) WHERE id=?2", rusqlite::params![template, run.id]).map_err(|e| e.to_string())?;
                Ok(())
            }).unwrap();
        }
        let run = db.automation_run(&run.id).unwrap();
        let check = db.create_content_check_task(&run).unwrap();
        db.prepare_content_check_task(&check).unwrap();
        let warnings = if chapter {
            vec!["人物心理推断待试听确认"]
        } else {
            Vec::new()
        };
        let response = serde_json::json!({"verified":true,"reason":"发布材料一致","changes":{"coverTitle":"校核后的标题","coverSubtitle":"校核后的副标题"},"warnings":warnings});
        db.finish_content_check_task(&check, &response.to_string())
            .unwrap();
        for step in &COVER_STEPS {
            let run = db.automation_run(&run.id).unwrap();
            db.set_automation_stage(&run, step.image_stage).unwrap();
            let mut input = step
                .image_input(&run, &db.automation_publish_writing(&run).unwrap().content)
                .unwrap();
            assert_eq!(input.chapter_id, run.chapter_id);
            assert_eq!(input.cover_text.is_some(), mode == Embedded);
            if let Some(text) = &input.cover_text {
                assert_eq!(text.title, "校核后的标题");
                assert_eq!(text.subtitle, "校核后的副标题");
                assert_eq!(text.brand, "甲子 · 读书");
                input.description =
                    "水墨田野。只生成无字背景，不生成汉字、标题，主副标题由后期排版添加。".into();
            }
            let lettering = input
                .cover_text
                .as_ref()
                .map(|text| serde_json::to_string(text).unwrap());
            let image = db
                .start_bound_cover_generation(input, &run.binding(step.image_slot))
                .unwrap();
            if step.width == 1920 {
                db.end_generation(&image, "failed", "timeout", "第三张背景失败")
                    .unwrap();
                db.set_automation_status(&run, "waiting_user", "重试当前背景")
                    .unwrap();
                let waiting = db.automation_run(&run.id).unwrap();
                assert!(
                    waiting.landscape_cover_id.is_some() && waiting.portrait_cover_id.is_some()
                );
                assert_eq!(
                    db.list_cover_versions(&run.project_id, run.chapter_id.as_deref())
                        .unwrap()
                        .len(),
                    2
                );
                db.retry_automation_generation(&waiting, true).unwrap();
                db.control_automation(&run.id, "resume").unwrap();
            }
            let prepared = db.prepare_cover_generation(&image).unwrap();
            assert_eq!((prepared.width, prepared.height), (step.width, step.height));
            assert_eq!(prepared.prompt.contains("\"coverText\""), mode == Embedded);
            if mode == Embedded {
                assert!(prepared.prompt.contains("校核后的标题"));
                assert!(prepared.prompt.contains("校核后的副标题"));
                assert!(
                    prepared.prompt.find("后期排版添加").unwrap()
                        < prepared.prompt.find("可直接发布的完整封面").unwrap()
                );
                assert!(prepared
                    .prompt
                    .trim_end()
                    .ends_with(lettering.as_ref().unwrap()));
            }
            let mut background = std::io::Cursor::new(Vec::new());
            let (width, height) = if mode == Embedded {
                (step.width, step.height)
            } else {
                (512, 512)
            };
            image::DynamicImage::new_rgb8(width, height)
                .write_to(&mut background, image::ImageFormat::Png)
                .unwrap();
            db.finish_cover_generation(&image, background.get_ref())
                .unwrap();
            let run = db.automation_run(&run.id).unwrap();
            db.set_automation_stage(&run, step.cover_stage).unwrap();
            let run = db.automation_run(&run.id).unwrap();
            let config = db.automation_cover_config(&run).unwrap();
            assert_eq!(config.text_mode, mode);
            assert_eq!(config.title, "校核后的标题");
            assert_eq!(config.subtitle, "校核后的副标题");
            assert_eq!((config.width, config.height), (step.width, step.height));
            if let Some(template) = template {
                assert_eq!(config.template_id, template);
                let expected = covers::template_style(template).unwrap();
                let actual = serde_json::to_value(&config).unwrap();
                for (field, value) in expected.as_object().unwrap() {
                    assert_eq!(&actual[field], value, "{template}.{field}");
                }
            }
            assert!(db
                .save_bound_cover_version(
                    &run.project_id,
                    config.clone(),
                    Some(b"invalid"),
                    Some(&run.binding(step.cover_slot)),
                    run.chapter_id.as_deref()
                )
                .is_err());
            db.fail_automation_cover(&run.id, run.run_id, step.cover_stage, None)
                .unwrap();
            let resumed = db.control_automation(&run.id, "resume").unwrap();
            assert_eq!(db.automation_cover_config(&resumed).unwrap(), config);
            assert_eq!(db.automation_ai_result(&image).unwrap().0, "succeeded");
            let mut png = std::io::Cursor::new(Vec::new());
            image::DynamicImage::new_rgb8(step.width, step.height)
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            db.save_bound_cover_version(
                &run.project_id,
                config,
                Some(png.get_ref()),
                Some(&resumed.binding(step.cover_slot)),
                run.chapter_id.as_deref(),
            )
            .unwrap();
            db.set_automation_stage(&resumed, step.next).unwrap();
        }
        let run = db.automation_run(&run.id).unwrap();
        assert_eq!(run.stage, "storyboard");
        assert_eq!(run.content_check_warnings, warnings);
        assert_eq!(
            db.list_cover_versions(&run.project_id, run.chapter_id.as_deref())
                .unwrap()
                .len(),
            3
        );
        let images: i64 = db
            .with_connection(|c| {
                c.query_row(
                    "SELECT count(*) FROM ai_tasks WHERE kind='cover'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(images, 3);
        if video_mode == "static" {
            let before = db.video_job(run.video_job_id.as_ref().unwrap()).unwrap();
            // A stale worker must not convert the plan or advance the task.
            let mut stale = run.clone();
            stale.run_id -= 1;
            assert!(db.prepare_automation_render(&stale).is_err());
            assert!(!db.video_job(&before.id).unwrap().plan.is_static());
            db.prepare_automation_render(&run).unwrap();
            let job = db.video_job(&before.id).unwrap();
            assert!(job.plan.is_static());
            assert_eq!(job.plan.cues, before.plan.cues);
            assert_eq!(job.audio_asset_id, before.audio_asset_id);
            assert!(job.plan.scenes.is_empty());
            assert_eq!(job.status, "awaiting_confirmation");
            assert_eq!(job.stage, "layout_ready");
            let config = job.plan.static_config.as_ref().unwrap();
            let (_, _, background, _) = db
                .automation_ai_result(run.widescreen_task_id.as_ref().unwrap())
                .unwrap();
            assert_eq!(Some(&config.background.asset_id), background.as_ref());
            assert!(!config.background.sha256.is_empty());
            assert_eq!(config.subtitle, run.input.selection.video_subtitle);
            assert_eq!(config.subtitle.font_size, 96);
            assert_eq!(config.cover_text.is_some(), mode == Overlay);
            if let Some(text) = &config.cover_text {
                assert_eq!(text.title, "校核后的标题");
                assert_eq!(text.subtitle, "校核后的副标题");
            }
            assert!(db.static_video_background(&job).unwrap().is_some());
            db.verify_automation_video(&run).unwrap();
            db.recover_automation().unwrap();
            let resumed = db.control_automation(&run.id, "resume").unwrap();
            assert_eq!(resumed.stage, "render");
            assert_eq!(resumed.input.selection.video_mode, "static");
            db.verify_automation_video(&resumed).unwrap();
            let rendering = db
                .claim_bound_video_job(
                    &job.id,
                    crate::video::VideoWork::Render,
                    None,
                    Some(&resumed),
                )
                .unwrap();
            db.end_video_job(&rendering.id, rendering.run_id, "failed", "编码中断")
                .unwrap();
            db.set_automation_status(&resumed, "waiting_user", "编码中断")
                .unwrap();
            let waiting = db.automation_run(&run.id).unwrap();
            db.retry_automation_generation(&waiting, true).unwrap();
            assert_eq!(
                db.video_job(&job.id).unwrap().plan.static_config.as_ref(),
                Some(config)
            );
            db.verify_automation_video(&waiting).unwrap();
            db.with_connection(|c| {
                c.execute("UPDATE video_jobs SET plan_json=json_set(plan_json,'$.staticConfig.subtitle.fontSize',90) WHERE id=?1", [&job.id]).map_err(|e| e.to_string())?;
                Ok(())
            }).unwrap();
            assert!(db.verify_automation_video(&waiting).is_err());
            continue;
        }
        let job = db
            .claim_bound_video_job(
                run.video_job_id.as_ref().unwrap(),
                crate::video::VideoWork::Prepare,
                None,
                Some(&run),
            )
            .unwrap();
        let mut plan = job.plan;
        plan.scenes = vec![serde_json::from_value(if detailed_ink {
            serde_json::json!({"first":0,"last":0,"kind":"opening","title":"阅读","painting":{"description":"近景以细密的毛笔线条刻画书页的边缘和木桌的纹理，中景是安静阅读的人物侧影，以浓淡变化描绘衣褶与手势，远景用淡墨铺开室内空间，留出适当呼吸和层次。画面保持清楚的主体关系，不加入旁白之外的情节。","motion":"push_in"}})
        } else {
            serde_json::json!({"first":0,"last":0,"kind":"opening","title":"阅读","beats":[{"cue":0,"object":"book","action":"draw","label":"书"}]})
        }).unwrap()];
        db.save_video_progress(&job.id, job.run_id, &plan, "storyboard")
            .unwrap();
        db.end_video_job(&job.id, job.run_id, "failed", "分镜请求中断")
            .unwrap();
        db.set_automation_status(&run, "waiting_user", "分镜失败")
            .unwrap();
        let recovered = db
            .claim_video_job(
                &job.id,
                crate::video::VideoWork::Prepare,
                Some(&run.input.selection.text_provider_id),
            )
            .unwrap();
        db.end_video_job(&recovered.id, recovered.run_id, "awaiting_confirmation", "")
            .unwrap();
        let run = db.control_automation(&run.id, "resume").unwrap();
        if detailed_ink {
            assert!(db
                .prepare_automation_render(&run)
                .unwrap_err()
                .contains("画作尚未全部完成"));
            let job = db
                .claim_bound_video_job(&job.id, crate::video::VideoWork::Prepare, None, Some(&run))
                .unwrap();
            let task = db.prepare_video_painting(&job.id, job.run_id, 0).unwrap();
            let prepared = db.prepare_image_generation(&task, "video_ink").unwrap();
            assert_eq!(prepared.provider.id, run.input.selection.image_provider_id);
            assert!(prepared.prompt.contains("实际声音里的句子"));
            let bytes = crate::ai::images::test_image(image::ImageFormat::Png, 1920, 1080);
            let asset = db
                .finish_image_generation(&task, &bytes, "video_ink")
                .unwrap();
            assert_eq!(asset.chapter_id, run.chapter_id);
            db.end_video_job(&job.id, job.run_id, "awaiting_confirmation", "")
                .unwrap();
        }
        assert_eq!(
            db.list_cover_versions(&run.project_id, run.chapter_id.as_deref())
                .unwrap()
                .len(),
            3
        );
        db.verify_automation_content(&run).unwrap();
        db.prepare_automation_render(&run).unwrap();
        db.verify_automation_video(&run).unwrap();
        let ids: i64 = db
            .with_connection(|c| {
                c.query_row("SELECT count(*) FROM video_jobs", [], |r| r.get(0))
                    .map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(ids, 1);
        db.with_connection(|c| { c.execute("UPDATE video_jobs SET plan_json=json_set(plan_json,'$.scenes[0].title','变更后的分镜') WHERE id=?1", [&job.id]).map_err(|e|e.to_string())?; Ok(()) }).unwrap();
        db.verify_automation_content(&run).unwrap();
        assert!(db.verify_automation_video(&run).is_err());
    }
}

#[test]
fn automation_v23_upgrades_old_authorization_and_restores_exact_new_artifacts() {
    let (dir, db, input) = setup();
    let run = db.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&db, &run);
    let audio = db.start_automatic_audio(&run).unwrap();
    db.with_connection(|c| {
        c.execute_batch("ALTER TABLE automation_runs DROP COLUMN widescreen_task_id; ALTER TABLE automation_runs DROP COLUMN widescreen_cover_id; ALTER TABLE automation_runs DROP COLUMN render_plan_sha256; PRAGMA user_version=22;").map_err(|e|e.to_string())?;
        freeze_model_call_index(c);
        freeze_chapter_schema(c);
        c.execute("UPDATE automation_runs SET input_json=json_set(input_json,'$.workflowVersion',1),publish_started=1,publish_handed_off=1 WHERE id=?1",[&run.id]).map_err(|e|e.to_string())?;
        Ok(())
    }).unwrap();
    let backup = dir.path().join("old-v22.sqlite3");
    db.with_connection(|c| c.backup("main", &backup, None).map_err(|e| e.to_string()))
        .unwrap();
    db.with_connection(super::migrate).unwrap();
    let upgraded = db.automation_run(&run.id).unwrap();
    assert_eq!(upgraded.status, "paused");
    assert_eq!(upgraded.input.workflow_version, 1);
    assert_eq!(upgraded.writing_version_id, run.writing_version_id);
    assert_eq!(upgraded.audio_job_id.as_deref(), Some(audio.id.as_str()));
    assert!(upgraded.publish_started && upgraded.error.contains("双封面授权"));
    assert!(db.control_automation(&run.id, "resume").is_err());
    db.control_audio_job(&audio.id, "cancel").unwrap();
    db.restore_backup(backup.to_str().unwrap()).unwrap();
    let restored = db.automation_run(&run.id).unwrap();
    assert_eq!(restored.writing_version_id, run.writing_version_id);
    assert!(restored.publish_started);
    assert!(db.control_automation(&run.id, "resume").is_err());
    let original = Connection::open(&backup).unwrap();
    assert_eq!(
        original
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        22
    );
    assert_eq!(
        db.with_connection(|c| c
            .query_row(
                "SELECT publish_handed_off FROM automation_runs WHERE id=?1",
                [&run.id],
                |r| r.get::<_, i64>(0)
            )
            .map_err(|e| e.to_string()))
            .unwrap(),
        1
    );
}

#[test]
fn automation_v23_migration_failure_preserves_v22_schema_and_data() {
    let mut connection = Connection::open_in_memory().unwrap();
    for sql in MIGRATIONS.iter().take(22) {
        connection.execute_batch(sql).unwrap();
    }
    connection.pragma_update(None, "user_version", 22).unwrap();
    connection
        .execute_batch("ALTER TABLE automation_runs ADD COLUMN widescreen_cover_id TEXT;")
        .unwrap();
    assert!(super::migrate(&mut connection).is_err());
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        22
    );
    assert!(!connection.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('automation_runs') WHERE name='widescreen_task_id')", [], |r|r.get::<_,bool>(0)).unwrap());
}

#[test]
fn automatic_audio_stop_prevents_late_source_and_generation_actions() {
    let (_directory, database, input) = setup();
    let run = database.create_automation(input, Some(account())).unwrap();
    let run = finish_creation(&database, &run);
    let audio = database.start_automatic_audio(&run).unwrap();
    let waiting = database
        .observe_audio_job(
            &audio.id,
            audio.run_id,
            &audio::AudioObservation::LoginReady,
        )
        .unwrap();
    assert_eq!(waiting.stage, "creating_notebook");
    database.control_automation(&run.id, "cancel").unwrap();
    database.control_audio_job(&audio.id, "cancel").unwrap();
    assert!(database
        .observe_audio_job(
            &audio.id,
            audio.run_id,
            &audio::AudioObservation::NotebookCreated {
                notebook_url: "https://notebooklm.google.com/notebook/original".into()
            }
        )
        .is_err());
    assert!(database
        .observe_audio_job(
            &audio.id,
            audio.run_id,
            &audio::AudioObservation::SourceSubmitted
        )
        .is_err());
    assert!(database
        .observe_audio_job(
            &audio.id,
            audio.run_id,
            &audio::AudioObservation::GenerationSubmitted
        )
        .is_err());
    let stopped = database.audio_job(&audio.id).unwrap();
    assert_eq!(stopped.status, "cancelled");
    assert!(stopped.submitted_at.is_none());
}

fn queue_chapter(database: &Database, input: &StartAutomationInput, key: &str) -> AutomationRun {
    let chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: key.into(),
                content: format!("{key} 的完整章节正文。"),
            },
        )
        .unwrap();
    let mut next = input.clone();
    next.request_key = key.into();
    next.source = audio::AudioSourceInput::Chapter {
        chapter_id: chapter.id,
    };
    database.create_automation(next, Some(account())).unwrap()
}

#[test]
fn automation_queue_is_fifo_and_preserves_frozen_chapter_input() {
    let (_directory, database, input) = setup();
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    // A running AI child must not prevent queueing another chapter of the same book.
    let task = database.start_automation_generation(&first).unwrap();
    let second = queue_chapter(&database, &input, "second");
    let third = queue_chapter(&database, &input, "third");
    assert_eq!(second.status, "queued");
    assert_eq!(third.status, "queued");
    assert!(second.writing_task_id.is_none());
    assert_eq!(database.next_automation().unwrap().unwrap().id, first.id);
    assert!(database.control_automation(&second.id, "resume").is_err());
    assert!(database.control_automation(&second.id, "pause").is_err());
    assert_eq!(
        database
            .create_automation(second.input.selection.clone(), Some(account()))
            .unwrap()
            .id,
        second.id
    );
    let mut duplicate = second.input.selection.clone();
    duplicate.request_key = "duplicate".into();
    assert!(database
        .create_automation(duplicate, Some(account()))
        .is_err());
    database
        .save_chapter(
            &input.project_id,
            second.chapter_id.as_deref(),
            chapters::ChapterInput {
                title: "改名".into(),
                content: "后来修改的正文".into(),
            },
        )
        .unwrap();
    database.control_automation(&first.id, "cancel").unwrap();
    assert!(database.next_automation().unwrap().is_none()); // wait for the prior child
    database
        .end_generation(&task, "cancelled", "cancelled", "test")
        .unwrap();
    let claimed = database.next_automation().unwrap().unwrap();
    assert_eq!(claimed.id, second.id);
    assert_eq!(
        claimed.input.chapter_source.unwrap().content,
        "second 的完整章节正文。"
    );
    assert_eq!(database.automation_run(&third.id).unwrap().status, "queued");
    database.control_automation(&second.id, "cancel").unwrap();
    assert_eq!(database.next_automation().unwrap().unwrap().id, third.id);
}

#[test]
fn automation_queue_waits_for_intervention_publish_and_restart() {
    let (directory, database, input) = setup();
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    let second = queue_chapter(&database, &input, "second");
    let third = queue_chapter(&database, &input, "third");
    for status in ["paused", "waiting_user"] {
        let running = database.automation_run(&first.id).unwrap();
        database
            .set_automation_status(&running, status, "test")
            .unwrap();
        assert!(database.next_automation().unwrap().is_none());
        database.control_automation(&first.id, "resume").unwrap();
    }
    // Entering awaiting_publish frees the production slot immediately for the next queued item.
    let running = database.automation_run(&first.id).unwrap();
    database
        .set_automation_status(&running, "awaiting_publish", "待发布")
        .unwrap();
    assert!(database.control_automation(&first.id, "resume").is_err());
    let claimed = database.next_automation().unwrap().unwrap();
    assert_eq!(claimed.id, second.id);
    assert_eq!(claimed.status, "running");
    assert_eq!(
        database.automation_run(&first.id).unwrap().status,
        "awaiting_publish"
    );
    assert_eq!(database.automation_run(&third.id).unwrap().status, "queued");
    // Restart keeps awaiting_publish intact while pausing only the running production job.
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    database.recover_automation().unwrap();
    let first_after = database.automation_run(&first.id).unwrap();
    assert_eq!(first_after.status, "awaiting_publish");
    assert_eq!(first_after.run_id, running.run_id + 1);
    assert_eq!(
        database.automation_run(&second.id).unwrap().status,
        "paused"
    );
    assert_eq!(database.automation_run(&third.id).unwrap().status, "queued");
    assert!(database.next_automation().unwrap().is_none());
    database.control_automation(&second.id, "cancel").unwrap();
    assert_eq!(database.next_automation().unwrap().unwrap().id, third.id);
    assert_eq!(database.active_automation_runs().unwrap().len(), 2);
}

#[test]
fn automation_pool_delivery_completes_production_chains_schedule_and_allows_deferred_upload() {
    let (_directory, database, mut input) = setup();
    input.publish_delivery = "pool".into();
    input.collection_name = Some("三国精讲".into());
    input.scheduled_at = Some("2099-01-05T18:30:00+08:00".into());
    let chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: "第一回".into(),
                content: "第一章正文内容。".into(),
            },
        )
        .unwrap();
    input.source = audio::AudioSourceInput::Chapter {
        chapter_id: chapter.id.clone(),
    };
    let first = database.create_automation(input.clone(), None).unwrap();
    assert!(first.input.account.is_none());

    let mut second_input = input.clone();
    let second_chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: "第二回".into(),
                content: "第二章正文内容。".into(),
            },
        )
        .unwrap();
    second_input.request_key = "pool-second".into();
    second_input.source = audio::AudioSourceInput::Chapter {
        chapter_id: second_chapter.id,
    };
    second_input.scheduled_at = None;
    second_input.schedule_from_run_id = Some(first.id.clone());
    let second = database.create_automation(second_input, None).unwrap();
    assert_eq!(second.status, "queued");

    let project = database.get_project(&first.project_id).unwrap();
    let mut publish_input = m4_tests::scoped_input(&database, &project, Some(&chapter.id));
    publish_input.title = "第一回标题".into();
    publish_input.description = "第一回内容".into();
    publish_input.tags = "#三国".into();
    publish_input.title_confirmed = false;
    publish_input.covers_confirmed = false;
    publish_input.allow_download = false;
    database
        .with_connection(|c| {
            c.execute(
                "INSERT INTO ai_tasks(id,project_id,chapter_id,kind,model_name,prompt_version,status,input_json,preview_json,created_at,completed_at)
                 VALUES('pool-check',?1,?2,'content_check','text','content-check-v8','succeeded','{}',?3,'now','now')",
                rusqlite::params![project.id, chapter.id, r#"{"verified":true,"reason":"ok","changes":{},"warnings":["请试听核对 00:30 处的史料引用"]}"#],
            )
            .map_err(|e| e.to_string())?;
            c.execute(
                "UPDATE automation_runs SET stage='publishing',content_check_task_id='pool-check' WHERE id=?1",
                [&first.id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    let first_publishing = database.automation_run(&first.id).unwrap();
    publish_input.scheduled_at = database.automation_schedule(&first_publishing).unwrap();
    let task = database
        .save_bound_publish_task(
            None,
            publish_input,
            Some(&first_publishing.binding(Slot::Publish)),
        )
        .unwrap();
    assert_eq!(
        task.douyin_collection
            .as_ref()
            .and_then(|c| c.name.as_deref()),
        Some("三国精讲")
    );
    assert_eq!(
        task.douyin_collection
            .as_ref()
            .map(|c| c.account_name.as_str()),
        Some("")
    );
    let ready = database.prepare_publish_task(&task.id).unwrap();
    assert_eq!(ready.status, "ready");
    let first_dir = ready.task_directory.clone().unwrap();
    // Reusing an already valid package creates no duplicate directory (P2-01/P2-05).
    assert!(database
        .ensure_ready_publish_package(&task.id)
        .unwrap()
        .is_none());
    let publish_root = std::path::Path::new(&first_dir).parent().unwrap();
    let count_before = std::fs::read_dir(publish_root).unwrap().count();
    assert_eq!(
        database.publish_snapshot(&task.id).unwrap().task_directory,
        first_dir
    );
    assert_eq!(
        std::fs::read_dir(publish_root).unwrap().count(),
        count_before
    );
    // Damaging/removing a package file rebuilds it cleanly.
    std::fs::remove_file(std::path::Path::new(&first_dir).join("title.txt")).unwrap();
    let rebuilt = database.ensure_ready_publish_package(&task.id).unwrap();
    assert!(rebuilt.is_some());
    assert_ne!(rebuilt.as_deref(), Some(first_dir.as_str()));

    let first_bound = database.automation_run(&first.id).unwrap();
    database
        .complete_automation_production(&first_bound)
        .unwrap();
    assert_eq!(
        database.automation_run(&first.id).unwrap().status,
        "completed"
    );
    assert!(database
        .automation_publish_account(&task.id)
        .unwrap()
        .is_none());
    assert!(database
        .automation_publish_target(&task.id)
        .unwrap()
        .is_some_and(|target| target.account.is_none()));

    // Unbound automation with explicit "不加入合集" stores a non-null CollectionChoice with name=None (P1-03).
    let mut no_collection_input = second.input.selection.clone();
    no_collection_input.collection_name = None;
    let third_chapter = database
        .save_chapter(
            &input.project_id,
            None,
            chapters::ChapterInput {
                title: "第三回".into(),
                content: "第三章正文内容。".into(),
            },
        )
        .unwrap();
    no_collection_input.request_key = "pool-third-no-collection".into();
    no_collection_input.source = audio::AudioSourceInput::Chapter {
        chapter_id: third_chapter.id.clone(),
    };
    no_collection_input.schedule_from_run_id = Some(second.id.clone());
    let third = database
        .create_automation(no_collection_input, None)
        .unwrap();
    let mut third_publish_input =
        m4_tests::scoped_input(&database, &project, Some(&third_chapter.id));
    third_publish_input.title_confirmed = false;
    third_publish_input.covers_confirmed = false;
    database
        .with_connection(|c| {
            c.execute(
                "UPDATE automation_runs SET status='running',stage='publishing' WHERE id=?1",
                [&third.id],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .unwrap();
    let third_running = database.automation_run(&third.id).unwrap();
    let third_task = database
        .save_bound_publish_task(
            None,
            third_publish_input,
            Some(&third_running.binding(Slot::Publish)),
        )
        .unwrap();
    assert_eq!(
        third_task.douyin_collection,
        Some(publishing::CollectionChoice {
            account_id: None,
            account_name: String::new(),
            id: None,
            name: None,
        })
    );
    database.control_automation(&third.id, "cancel").unwrap();
    // Manual task remains None for both automation_publish_target and unset douyin_collection.
    let manual_task = database
        .save_publish_task(None, m4_tests::input(&database, &project))
        .unwrap();
    assert!(database
        .automation_publish_target(&manual_task.id)
        .unwrap()
        .is_none());
    assert!(manual_task.douyin_collection.is_none());

    // Queue metadata carries chapter title and content check warnings into the ready pool.
    let queue = database.list_publish_queue(None).unwrap();
    let item = queue.iter().find(|i| i.task.id == task.id).unwrap();
    assert_eq!(item.chapter_title.as_deref(), Some("第一回"));
    assert_eq!(
        item.task.content_check_warnings,
        vec!["请试听核对 00:30 处的史料引用"]
    );

    // Production slot is immediately free and schedule chains +1 day from task1.scheduled_at.
    let claimed = database.next_automation().unwrap().unwrap();
    assert_eq!(claimed.id, second.id);
    assert_eq!(claimed.status, "running");
    assert_eq!(
        database.automation_schedule(&claimed).unwrap().as_deref(),
        Some("2099-01-06T18:30:00+08:00")
    );

    // Deferred upload of the pool-completed task still prevents duplicates and stops once published.
    assert!(database
        .mark_publish_task_upload_started(&task.id, false)
        .is_ok());
    assert!(database
        .mark_publish_task_upload_started(&task.id, false)
        .is_err());
    assert!(database
        .mark_publish_task_upload_started(&task.id, true)
        .is_ok());
    database
        .record_publish_success(
            &task.id,
            publishing::PublishRecordInput {
                confirmed: true,
                published_at: "2099-01-05T18:35:00Z".into(),
                post_url: "https://www.douyin.com/video/12345".into(),
                notes: "".into(),
            },
        )
        .unwrap();
    assert!(database
        .mark_publish_task_upload_started(&task.id, true)
        .is_err());
}

#[test]
fn automation_v33_decouples_awaiting_publish_index_and_restores_backup() {
    let (directory, database, input) = setup();
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    database
        .set_automation_status(&first, "awaiting_publish", "待发布")
        .unwrap();
    database
        .with_connection(|c| {
            freeze_automation_schema(c, 32);
            c.execute_batch("ALTER TABLE publish_tasks DROP COLUMN kuaishou_allow_duet; ALTER TABLE publish_tasks DROP COLUMN kuaishou_show_nearby;")
                .map_err(|error| error.to_string())?;
            c.pragma_update(None, "user_version", 32).unwrap();
            Ok(())
        })
        .unwrap();
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    assert_eq!(
        database
            .with_connection(|c| c
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .map_err(|e| e.to_string()))
            .unwrap(),
        MIGRATIONS.len() as u32
    );
    let second = queue_chapter(&database, &input, "second-after-upgrade");
    assert_eq!(second.status, "running");
    assert_eq!(
        database.automation_run(&first.id).unwrap().status,
        "awaiting_publish"
    );
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    database.control_automation(&second.id, "pause").unwrap();
    database.restore_backup(&backup).unwrap();
    assert_eq!(
        database.automation_run(&first.id).unwrap().status,
        "awaiting_publish"
    );
    assert_eq!(
        database.automation_run(&second.id).unwrap().status,
        "paused"
    );
}

#[test]
fn automation_queue_v28_migration_preserves_every_column_and_validates_backup() {
    let (directory, database, input) = setup();
    let first = database
        .create_automation(input.clone(), Some(account()))
        .unwrap();
    database.control_automation(&first.id, "pause").unwrap();
    let before = serde_json::to_value(database.automation_run(&first.id).unwrap()).unwrap();
    database
        .with_connection(|c| {
            freeze_automation_schema(c, 28);
            c.execute_batch("DROP TABLE background_music_assets; ALTER TABLE publish_tasks DROP COLUMN platform; ALTER TABLE publish_tasks DROP COLUMN visibility; ALTER TABLE publish_tasks DROP COLUMN kuaishou_collection; ALTER TABLE publish_tasks DROP COLUMN kuaishou_allow_duet; ALTER TABLE publish_tasks DROP COLUMN kuaishou_show_nearby;")
                .map_err(|error| error.to_string())?;
            c.pragma_update(None, "user_version", 28).unwrap();
            Ok(())
        })
        .unwrap();
    drop(database);
    let database = Database::open(directory.path().join("data.sqlite3"));
    assert_eq!(
        serde_json::to_value(database.automation_run(&first.id).unwrap()).unwrap(),
        before
    );
    let second = queue_chapter(&database, &input, "second");
    let backup = database
        .create_backup(directory.path().to_str().unwrap())
        .unwrap();
    database.control_automation(&second.id, "cancel").unwrap();
    database.restore_backup(&backup).unwrap();
    assert_eq!(
        database.automation_run(&second.id).unwrap().status,
        "queued"
    );
    assert!(database.next_automation().unwrap().is_none());
}
