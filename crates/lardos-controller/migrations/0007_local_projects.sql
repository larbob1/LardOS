-- Disposable candidate metadata only; never grants repository authority.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TABLE local_projects (
    project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE RESTRICT,
    remote_url TEXT NOT NULL UNIQUE CHECK (length(remote_url) BETWEEN 1 AND 2048 AND remote_url LIKE 'https://github.com/%'),
    relative_path TEXT NOT NULL UNIQUE CHECK (
        length(relative_path) BETWEEN 1 AND 4096
        AND substr(relative_path,1,1) <> '/'
        AND instr(relative_path,char(92)) = 0
        AND instr(relative_path,':') = 0
        AND instr('/' || relative_path || '/', '/../') = 0
        AND instr('/' || relative_path || '/', '/./') = 0
        AND instr('/' || relative_path || '/', '//') = 0
    ),
    branch TEXT CHECK (branch IS NULL OR length(branch) BETWEEN 1 AND 1024),
    revision TEXT NOT NULL CHECK (length(revision) IN (40,64) AND revision NOT GLOB '*[^0-9a-fA-F]*'),
    sync_status TEXT NOT NULL DEFAULT 'registered'
        CHECK (sync_status IN ('unknown','registered','up_to_date','behind','diverged','unavailable')),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at)
) STRICT;
PRAGMA user_version = 7;
COMMIT;
