CREATE TABLE background_music_assets (
    asset_id TEXT PRIMARY KEY NOT NULL REFERENCES assets(id) ON DELETE CASCADE
);

INSERT OR IGNORE INTO background_music_assets(asset_id)
SELECT json_extract(plan_json, '$.backgroundMusic.assetId')
FROM video_jobs
WHERE json_type(plan_json, '$.backgroundMusic.assetId') = 'text'
  AND EXISTS (
      SELECT 1 FROM assets
      WHERE id = json_extract(video_jobs.plan_json, '$.backgroundMusic.assetId')
        AND asset_type = 'audio'
  );

INSERT OR IGNORE INTO background_music_assets(asset_id)
SELECT json_extract(input_json, '$.selection.backgroundMusic.assetId')
FROM automation_runs
WHERE json_type(input_json, '$.selection.backgroundMusic.assetId') = 'text'
  AND EXISTS (
      SELECT 1 FROM assets
      WHERE id = json_extract(automation_runs.input_json, '$.selection.backgroundMusic.assetId')
        AND asset_type = 'audio'
  );

INSERT OR IGNORE INTO background_music_assets(asset_id)
SELECT json_extract(editor_draft_json, '$.backgroundMusic.assetId')
FROM video_jobs
WHERE json_type(editor_draft_json, '$.backgroundMusic.assetId') = 'text'
  AND EXISTS (
      SELECT 1 FROM assets
      WHERE id = json_extract(video_jobs.editor_draft_json, '$.backgroundMusic.assetId')
        AND asset_type = 'audio'
  );
