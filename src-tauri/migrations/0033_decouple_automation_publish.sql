DROP INDEX automation_single_active;
CREATE UNIQUE INDEX automation_single_active ON automation_runs((1))
WHERE status IN ('running','paused','waiting_user');
