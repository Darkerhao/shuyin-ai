ALTER TABLE publish_tasks ADD COLUMN platform TEXT NOT NULL DEFAULT 'douyin' CHECK(platform IN ('douyin','kuaishou'));
ALTER TABLE publish_tasks ADD COLUMN visibility TEXT NOT NULL DEFAULT 'public' CHECK(visibility IN ('public','friends','private'));
