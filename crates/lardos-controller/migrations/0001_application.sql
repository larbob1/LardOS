-- DEV-06 initial synthetic application schema. Not production authorization.
-- Apply only to a new disposable database. Foreign keys are per connection.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE projects (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 4000),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
) STRICT;

CREATE TABLE tasks (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    id INTEGER NOT NULL CHECK (id > 0),
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    acceptance TEXT NOT NULL CHECK (length(trim(acceptance)) BETWEEN 1 AND 4000),
    priority INTEGER NOT NULL DEFAULT 0 CHECK (priority BETWEEN 0 AND 100),
    state TEXT NOT NULL DEFAULT 'queued'
        CHECK (state IN ('queued', 'completed', 'cancelled')),
    PRIMARY KEY (project_id, id)
) STRICT;

CREATE TABLE task_dependencies (
    project_id INTEGER NOT NULL,
    task_id INTEGER NOT NULL,
    prerequisite_id INTEGER NOT NULL,
    PRIMARY KEY (project_id, task_id, prerequisite_id),
    FOREIGN KEY (project_id, task_id) REFERENCES tasks(project_id, id),
    FOREIGN KEY (project_id, prerequisite_id) REFERENCES tasks(project_id, id),
    CHECK (task_id <> prerequisite_id)
) STRICT;

CREATE INDEX task_dependency_reverse
    ON task_dependencies(project_id, prerequisite_id, task_id);

CREATE TRIGGER task_dependency_insert_guard
BEFORE INSERT ON task_dependencies
BEGIN
    SELECT CASE WHEN (
        SELECT state FROM tasks
        WHERE project_id = NEW.project_id AND id = NEW.task_id
    ) <> 'queued' THEN RAISE(ABORT, 'task is not queued') END;
    SELECT CASE WHEN EXISTS (
        WITH RECURSIVE ancestors(id) AS (
            SELECT NEW.prerequisite_id
            UNION
            SELECT d.prerequisite_id FROM task_dependencies AS d
            JOIN ancestors AS a ON d.task_id = a.id
            WHERE d.project_id = NEW.project_id
        )
        SELECT 1 FROM ancestors WHERE id = NEW.task_id
    ) THEN RAISE(ABORT, 'dependency cycle') END;
END;

CREATE TRIGGER task_dependency_no_update
BEFORE UPDATE ON task_dependencies
BEGIN
    SELECT RAISE(ABORT, 'replace queued dependencies explicitly');
END;

CREATE TRIGGER task_dependency_delete_guard
BEFORE DELETE ON task_dependencies
WHEN (SELECT state FROM tasks WHERE project_id = OLD.project_id AND id = OLD.task_id) <> 'queued'
BEGIN
    SELECT RAISE(ABORT, 'task is not queued');
END;

CREATE VIEW ready_tasks AS
SELECT t.project_id, t.id, t.title, t.acceptance, t.priority
FROM tasks AS t JOIN projects AS p ON p.id = t.project_id
WHERE p.archived = 0 AND t.state = 'queued'
AND NOT EXISTS (
    SELECT 1 FROM task_dependencies AS d
    JOIN tasks AS prerequisite
      ON prerequisite.project_id = d.project_id AND prerequisite.id = d.prerequisite_id
    WHERE d.project_id = t.project_id AND d.task_id = t.id
      AND prerequisite.state <> 'completed'
);

CREATE TRIGGER task_insert_guard
BEFORE INSERT ON tasks
WHEN NEW.state <> 'queued' OR (
    SELECT archived FROM projects WHERE id = NEW.project_id
) <> 0
BEGIN
    SELECT RAISE(ABORT, 'new task must be queued in an open project');
END;

CREATE TRIGGER task_state_guard
BEFORE UPDATE OF state ON tasks
WHEN NEW.state <> OLD.state
BEGIN
    SELECT CASE WHEN OLD.state <> 'queued'
        THEN RAISE(ABORT, 'terminal task cannot reopen') END;
    SELECT CASE WHEN NEW.state = 'completed' AND NOT EXISTS (
        SELECT 1 FROM ready_tasks
        WHERE project_id = OLD.project_id AND id = OLD.id
    ) THEN RAISE(ABORT, 'task prerequisites not complete') END;
END;

CREATE TRIGGER task_identity_guard
BEFORE UPDATE OF project_id, id ON tasks
WHEN NEW.project_id <> OLD.project_id OR NEW.id <> OLD.id
BEGIN
    SELECT RAISE(ABORT, 'task identity is immutable');
END;

CREATE TABLE memory_records (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    body TEXT NOT NULL CHECK (length(trim(body)) BETWEEN 1 AND 16000),
    kind TEXT NOT NULL CHECK (kind IN ('note', 'lesson', 'summary'))
) STRICT;

CREATE INDEX memory_project ON memory_records(project_id, id);

CREATE VIRTUAL TABLE memory_search USING fts5(
    title, body, content='memory_records', content_rowid='id'
);

CREATE TRIGGER memory_search_insert AFTER INSERT ON memory_records
BEGIN
    INSERT INTO memory_search(rowid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;

CREATE TRIGGER memory_search_delete AFTER DELETE ON memory_records
BEGIN
    INSERT INTO memory_search(memory_search, rowid, title, body)
    VALUES ('delete', OLD.id, OLD.title, OLD.body);
END;

CREATE TRIGGER memory_search_update AFTER UPDATE ON memory_records
BEGIN
    INSERT INTO memory_search(memory_search, rowid, title, body)
    VALUES ('delete', OLD.id, OLD.title, OLD.body);
    INSERT INTO memory_search(rowid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;

CREATE TRIGGER memory_identity_guard
BEFORE UPDATE OF project_id, id ON memory_records
WHEN NEW.project_id <> OLD.project_id OR NEW.id <> OLD.id
BEGIN
    SELECT RAISE(ABORT, 'memory identity is immutable');
END;

-- Always join memory_search with memory_records and filter by project_id.
-- Memory records are informational, never approval or authorization sources.
PRAGMA user_version = 1;
COMMIT;
