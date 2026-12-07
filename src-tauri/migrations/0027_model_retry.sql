ALTER TABLE model_providers ADD COLUMN retry_count INTEGER NOT NULL DEFAULT 3
    CHECK (retry_count BETWEEN 0 AND 10);
