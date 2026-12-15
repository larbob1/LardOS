-- Synthetic decision history only; no authority to execute tasks.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE fixture_proposals (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    project_id INTEGER NOT NULL REFERENCES projects(id),
    session_id BLOB NOT NULL CHECK (length(session_id)=16),
    generation INTEGER NOT NULL CHECK (generation>0),
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    acceptance TEXT NOT NULL CHECK (length(trim(acceptance)) BETWEEN 1 AND 4000),
    priority INTEGER NOT NULL CHECK (priority BETWEEN 0 AND 100),
    expires_at INTEGER NOT NULL CHECK (expires_at>0),
    state TEXT NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending','approved','rejected','expired','invalidated')),
    task_id INTEGER,
    FOREIGN KEY (project_id,task_id) REFERENCES tasks(project_id,id),
    CHECK ((state='approved' AND task_id IS NOT NULL) OR
           (state<>'approved' AND task_id IS NULL))
) STRICT;

CREATE UNIQUE INDEX fixture_one_pending_proposal
    ON fixture_proposals(state) WHERE state='pending';
CREATE INDEX fixture_proposal_project ON fixture_proposals(project_id,id);

CREATE TRIGGER fixture_proposal_insert_guard BEFORE INSERT ON fixture_proposals
WHEN NEW.state<>'pending' OR NOT EXISTS (
    SELECT 1 FROM scheduler_control c JOIN projects p ON p.id=c.project_id
    WHERE c.project_id=NEW.project_id AND c.session_id=NEW.session_id
    AND c.generation=NEW.generation AND c.mode='ready' AND p.archived=0
)
BEGIN
    SELECT RAISE(ABORT, 'proposal not in selected fixture session');
END;

CREATE TRIGGER fixture_proposal_update_guard BEFORE UPDATE ON fixture_proposals
WHEN OLD.state<>'pending' OR NEW.state='pending'
    OR NEW.id<>OLD.id OR NEW.project_id<>OLD.project_id
    OR NEW.session_id<>OLD.session_id OR NEW.generation<>OLD.generation
    OR NEW.title<>OLD.title OR NEW.acceptance<>OLD.acceptance
    OR NEW.priority<>OLD.priority OR NEW.expires_at<>OLD.expires_at
    OR (NEW.state='approved' AND NOT EXISTS (
        SELECT 1 FROM tasks t JOIN scheduler_control c ON c.project_id=t.project_id
        WHERE t.project_id=OLD.project_id AND t.id=NEW.task_id
        AND t.title=OLD.title AND t.acceptance=OLD.acceptance AND t.priority=OLD.priority
        AND t.state='queued' AND c.mode='ready' AND c.generation=OLD.generation
        AND c.session_id=OLD.session_id
    ))
BEGIN
    SELECT RAISE(ABORT, 'invalid proposal decision');
END;

CREATE TRIGGER fixture_proposal_no_delete BEFORE DELETE ON fixture_proposals
BEGIN
    SELECT RAISE(ABORT, 'proposal history is retained');
END;

CREATE TRIGGER fixture_proposal_invalidate AFTER UPDATE ON scheduler_control
WHEN NEW.project_id IS NOT OLD.project_id OR NEW.mode<>OLD.mode
    OR NEW.generation<>OLD.generation OR NEW.session_id<>OLD.session_id
BEGIN
    UPDATE fixture_proposals SET state='invalidated' WHERE state='pending';
END;

PRAGMA user_version = 6;
COMMIT;
