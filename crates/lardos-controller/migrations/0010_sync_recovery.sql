-- Candidate only: requires integrated migration 0007 and controller wiring.
BEGIN IMMEDIATE;
CREATE TABLE sync_recovery (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    project_id INTEGER NOT NULL REFERENCES local_projects(project_id) ON DELETE RESTRICT,
    remote_url TEXT NOT NULL CHECK (length(remote_url) BETWEEN 1 AND 2048),
    repository_id TEXT NOT NULL CHECK (length(repository_id) BETWEEN 1 AND 20 AND repository_id NOT GLOB '*[^0-9]*' AND substr(repository_id,1,1) <> '0'),
    expires_at TEXT NOT NULL CHECK (length(expires_at) BETWEEN 1 AND 20 AND expires_at NOT GLOB '*[^0-9]*' AND substr(expires_at,1,1) <> '0'),
    request_id TEXT NOT NULL CHECK (length(request_id) BETWEEN 1 AND 20 AND request_id NOT GLOB '*[^0-9]*'),
    lease_generation TEXT NOT NULL CHECK (length(lease_generation) BETWEEN 1 AND 20 AND lease_generation NOT GLOB '*[^0-9]*'),
    branch TEXT NOT NULL CHECK (length(branch) BETWEEN 9 AND 200 AND substr(branch,1,8) = 'feature/'),
    expected_revision TEXT NOT NULL CHECK (length(expected_revision) IN (40,64) AND expected_revision NOT GLOB '*[^0-9a-f]*' AND trim(expected_revision,'0') <> ''),
    target_revision TEXT NOT NULL CHECK (length(target_revision) = length(expected_revision) AND target_revision NOT GLOB '*[^0-9a-f]*' AND trim(target_revision,'0') <> '' AND target_revision <> expected_revision)
) STRICT;
PRAGMA user_version = 10;
COMMIT;
