-- Durable inert review drafts, never execution approval or project changes.
-- A restarted session must revalidate the bound project and request fresh approval.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TABLE supervised_candidate_drafts (
    project_id INTEGER PRIMARY KEY REFERENCES local_projects(project_id) ON DELETE RESTRICT,
    relative_path TEXT NOT NULL CHECK (length(relative_path) BETWEEN 1 AND 240),
    expected_revision TEXT NOT NULL CHECK (
        length(expected_revision) IN (40,64)
        AND expected_revision NOT GLOB '*[^0-9a-fA-F]*'
    ),
    original_source TEXT NOT NULL CHECK (length(original_source) <= 65536),
    proposed_source TEXT NOT NULL CHECK (length(proposed_source) BETWEEN 1 AND 4096),
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
) STRICT;
PRAGMA user_version = 8;
COMMIT;
