ALTER TABLE automation_runs ADD COLUMN douyin_submission TEXT
    CHECK (douyin_submission IN ('unknown', 'accepted'));
