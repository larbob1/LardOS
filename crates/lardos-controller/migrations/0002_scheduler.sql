-- DEV-07/08 disposable scheduler metadata. No authority to execute work.
-- The caller must verify user_version=1 and enable foreign keys first.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE scheduler_control (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    project_id INTEGER REFERENCES projects(id),
    generation INTEGER NOT NULL CHECK (generation >= 0),
    mode TEXT NOT NULL CHECK (mode IN ('stopped', 'ready')),
    CHECK (mode <> 'ready' OR project_id IS NOT NULL)
) STRICT;
INSERT INTO scheduler_control VALUES (1, NULL, 0, 'stopped');

CREATE TABLE task_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    task_id INTEGER NOT NULL,
    generation INTEGER NOT NULL CHECK (generation > 0),
    attempt_no INTEGER NOT NULL CHECK (attempt_no BETWEEN 1 AND 3),
    worker TEXT NOT NULL CHECK (worker IN ('fixture-worker-a', 'fixture-worker-b')),
    state TEXT NOT NULL CHECK (state IN (
        'running', 'succeeded', 'retryable', 'failed', 'interrupted', 'cancelled'
    )),
    result TEXT CHECK (length(trim(result)) BETWEEN 1 AND 4000),
    FOREIGN KEY (project_id, task_id) REFERENCES tasks(project_id, id),
    UNIQUE (project_id, task_id, attempt_no),
    CHECK ((state = 'running' AND result IS NULL) OR
           (state <> 'running' AND result IS NOT NULL))
) STRICT;

CREATE UNIQUE INDEX scheduler_one_running
    ON task_attempts(state) WHERE state = 'running';

CREATE VIEW scheduler_ready AS
SELECT r.project_id, r.id, r.title, r.acceptance, r.priority
FROM ready_tasks AS r JOIN scheduler_control AS c ON c.project_id = r.project_id
WHERE c.mode = 'ready'
AND NOT EXISTS (SELECT 1 FROM task_attempts WHERE state = 'running')
AND (SELECT count(*) FROM task_attempts AS a
     WHERE a.project_id = r.project_id AND a.task_id = r.id) < 3
AND NOT EXISTS (
    SELECT 1 FROM task_attempts AS a
    WHERE a.project_id = r.project_id AND a.task_id = r.id
      AND a.state IN ('failed', 'interrupted', 'cancelled', 'succeeded')
);

CREATE TRIGGER attempt_insert_guard BEFORE INSERT ON task_attempts
BEGIN
    SELECT CASE WHEN NEW.state <> 'running' OR NOT EXISTS (
        SELECT 1 FROM scheduler_ready
        WHERE project_id = NEW.project_id AND id = NEW.task_id
    ) OR NEW.generation <> (SELECT generation FROM scheduler_control)
    OR NEW.attempt_no <> 1 + (SELECT count(*) FROM task_attempts
        WHERE project_id = NEW.project_id AND task_id = NEW.task_id)
    THEN RAISE(ABORT, 'assignment not eligible') END;
END;

CREATE TRIGGER attempt_update_guard BEFORE UPDATE ON task_attempts
WHEN OLD.state <> 'running' OR NEW.state = 'running'
    OR NEW.id <> OLD.id OR NEW.project_id <> OLD.project_id
    OR NEW.task_id <> OLD.task_id OR NEW.generation <> OLD.generation
    OR NEW.attempt_no <> OLD.attempt_no OR NEW.worker <> OLD.worker
BEGIN
    SELECT RAISE(ABORT, 'attempt history is immutable');
END;

CREATE TRIGGER attempt_no_delete BEFORE DELETE ON task_attempts
BEGIN
    SELECT RAISE(ABORT, 'attempt history is retained');
END;

PRAGMA user_version = 2;
COMMIT;
