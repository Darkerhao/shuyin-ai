DROP INDEX automation_single_active;
DROP INDEX automation_project;
ALTER TABLE automation_runs RENAME TO automation_runs_previous;

CREATE TABLE automation_runs (
    id TEXT PRIMARY KEY,
    request_key TEXT NOT NULL UNIQUE,
    project_id TEXT NOT NULL REFERENCES book_projects(id) ON DELETE CASCADE,
    input_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('queued','running','paused','waiting_user','awaiting_publish','completed','cancelled')),
    stage TEXT NOT NULL,
    run_id INTEGER NOT NULL DEFAULT 1,
    error TEXT NOT NULL DEFAULT '',
    audio_job_id TEXT REFERENCES audio_jobs(id),
    video_job_id TEXT REFERENCES video_jobs(id),
    writing_task_id TEXT REFERENCES ai_tasks(id),
    landscape_task_id TEXT REFERENCES ai_tasks(id),
    portrait_task_id TEXT REFERENCES ai_tasks(id),
    landscape_cover_id TEXT REFERENCES cover_versions(id),
    portrait_cover_id TEXT REFERENCES cover_versions(id),
    publish_task_id TEXT REFERENCES publish_tasks(id),
    publish_input_json TEXT,
    publish_started INTEGER NOT NULL DEFAULT 0 CHECK(publish_started IN (0,1)),
    publish_handed_off INTEGER NOT NULL DEFAULT 0 CHECK(publish_handed_off IN (0,1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    duration_task_id TEXT REFERENCES ai_tasks(id),
    content_check_task_id TEXT REFERENCES ai_tasks(id),
    widescreen_task_id TEXT REFERENCES ai_tasks(id),
    widescreen_cover_id TEXT REFERENCES cover_versions(id),
    render_plan_sha256 TEXT,
    chapter_id TEXT REFERENCES book_chapters(id)
);
INSERT INTO automation_runs (id,request_key,project_id,input_json,status,stage,run_id,error,audio_job_id,video_job_id,writing_task_id,landscape_task_id,portrait_task_id,landscape_cover_id,portrait_cover_id,publish_task_id,publish_input_json,publish_started,publish_handed_off,created_at,updated_at,duration_task_id,content_check_task_id,widescreen_task_id,widescreen_cover_id,render_plan_sha256,chapter_id)
SELECT id,request_key,project_id,input_json,status,stage,run_id,error,audio_job_id,video_job_id,writing_task_id,landscape_task_id,portrait_task_id,landscape_cover_id,portrait_cover_id,publish_task_id,publish_input_json,publish_started,publish_handed_off,created_at,updated_at,duration_task_id,content_check_task_id,widescreen_task_id,widescreen_cover_id,render_plan_sha256,chapter_id FROM automation_runs_previous ORDER BY rowid;
DROP TABLE automation_runs_previous;
CREATE UNIQUE INDEX automation_single_active ON automation_runs((1))
WHERE status IN ('running','paused','waiting_user','awaiting_publish');
CREATE INDEX automation_project ON automation_runs(project_id,created_at);
