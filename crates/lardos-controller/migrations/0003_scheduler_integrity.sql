-- DEV-07/08 scheduler integrity fixes for disposable fixtures.
-- The caller must verify user_version=2 and enable foreign keys first.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

ALTER TABLE scheduler_control ADD COLUMN session_id BLOB NOT NULL
    DEFAULT X'00000000000000000000000000000000' CHECK (length(session_id) = 16);

-- Old assignments may lack valid correlation or have changed dependencies.
-- Preserve history and park them instead of replaying or accepting results.
UPDATE task_attempts SET state='interrupted', result='Migration requires reconciliation'
WHERE state='running';
UPDATE scheduler_control SET mode='stopped', generation=generation+1,
    session_id=randomblob(16);

CREATE TRIGGER dependency_assigned_insert_guard BEFORE INSERT ON task_dependencies
WHEN EXISTS (SELECT 1 FROM task_attempts
    WHERE project_id=NEW.project_id AND task_id=NEW.task_id)
BEGIN
    SELECT RAISE(ABORT, 'assigned task dependencies are frozen');
END;

CREATE TRIGGER dependency_assigned_delete_guard BEFORE DELETE ON task_dependencies
WHEN EXISTS (SELECT 1 FROM task_attempts
    WHERE project_id=OLD.project_id AND task_id=OLD.task_id)
BEGIN
    SELECT RAISE(ABORT, 'assigned task dependencies are frozen');
END;

CREATE TRIGGER assigned_task_scope_guard BEFORE UPDATE OF title, acceptance ON tasks
WHEN (NEW.title<>OLD.title OR NEW.acceptance<>OLD.acceptance) AND EXISTS (
    SELECT 1 FROM task_attempts WHERE project_id=OLD.project_id AND task_id=OLD.id
)
BEGIN
    SELECT RAISE(ABORT, 'assigned task scope is frozen');
END;

CREATE TRIGGER running_project_archive_guard BEFORE UPDATE OF archived ON projects
WHEN NEW.archived=1 AND EXISTS (
    SELECT 1 FROM task_attempts WHERE project_id=OLD.id AND state='running'
)
BEGIN
    SELECT RAISE(ABORT, 'project has a running assignment');
END;

DROP TRIGGER task_state_guard;
DROP VIEW scheduler_ready;
DROP VIEW ready_tasks;

-- Dependency eligibility alone is used for atomic completion checks.
CREATE VIEW dependency_ready AS
SELECT t.project_id,t.id,t.title,t.acceptance,t.priority
FROM tasks t JOIN projects p ON p.id=t.project_id
WHERE p.archived=0 AND t.state='queued' AND NOT EXISTS (
    SELECT 1 FROM task_dependencies d JOIN tasks prerequisite
    ON prerequisite.project_id=d.project_id AND prerequisite.id=d.prerequisite_id
    WHERE d.project_id=t.project_id AND d.task_id=t.id
    AND prerequisite.state<>'completed'
);

-- Public readiness excludes running, parked and exhausted attempts.
CREATE VIEW ready_tasks AS
SELECT r.* FROM dependency_ready r
WHERE (SELECT count(*) FROM task_attempts a
    WHERE a.project_id=r.project_id AND a.task_id=r.id)<3
AND NOT EXISTS (SELECT 1 FROM task_attempts a
    WHERE a.project_id=r.project_id AND a.task_id=r.id
    AND a.state<>'retryable');

CREATE VIEW scheduler_ready AS
SELECT r.* FROM ready_tasks r JOIN scheduler_control c ON c.project_id=r.project_id
WHERE c.mode='ready'
AND NOT EXISTS (SELECT 1 FROM task_attempts WHERE state='running');

CREATE TRIGGER task_state_guard BEFORE UPDATE OF state ON tasks
WHEN NEW.state<>OLD.state
BEGIN
    SELECT CASE WHEN OLD.state<>'queued'
        THEN RAISE(ABORT, 'terminal task cannot reopen') END;
    SELECT CASE WHEN EXISTS (SELECT 1 FROM task_attempts
        WHERE project_id=OLD.project_id AND task_id=OLD.id AND state='running')
        THEN RAISE(ABORT, 'finish or stop the assignment first') END;
    SELECT CASE WHEN NEW.state='completed' AND (
        NOT EXISTS (SELECT 1 FROM dependency_ready
            WHERE project_id=OLD.project_id AND id=OLD.id)
        OR (EXISTS (SELECT 1 FROM task_attempts
            WHERE project_id=OLD.project_id AND task_id=OLD.id)
            AND NOT EXISTS (SELECT 1 FROM task_attempts
                WHERE project_id=OLD.project_id AND task_id=OLD.id AND state='succeeded'))
    ) THEN RAISE(ABORT, 'task completion requirements not met') END;
END;

-- Reporting state is derived from authoritative attempt history. It is not
-- admission: scheduler_ready still applies the selected-project/stop gate.
CREATE VIEW task_status AS
SELECT t.project_id,t.id,t.title,t.acceptance,t.priority,
    CASE
        WHEN t.state<>'queued' THEN t.state
        WHEN a.state IN ('running','failed','interrupted','cancelled') THEN a.state
        WHEN a.state='retryable' AND a.attempt_no=3 THEN 'failed'
        WHEN r.id IS NOT NULL THEN 'ready'
        ELSE 'blocked'
    END AS state
FROM tasks t
LEFT JOIN task_attempts a ON a.id=(SELECT latest.id FROM task_attempts latest
    WHERE latest.project_id=t.project_id AND latest.task_id=t.id
    ORDER BY latest.attempt_no DESC LIMIT 1)
LEFT JOIN ready_tasks r ON r.project_id=t.project_id AND r.id=t.id;

PRAGMA user_version = 3;
COMMIT;
