-- Native synthetic composition only. Apply to a version-3 disposable fixture.
-- The Rust controller owns the latch; this table records its acknowledged intent.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE fixture_controller_latch (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    record BLOB NOT NULL CHECK (length(record) = 16)
) STRICT;

-- LSTP v1, Stopped, generation 1. No fixture starts armed.
INSERT INTO fixture_controller_latch VALUES (1, X'4C535450010100000000000000000001');

UPDATE task_attempts
SET state='interrupted', result='Controller composition requires reconciliation'
WHERE state='running';

UPDATE scheduler_control
SET project_id=NULL, mode='stopped', generation=generation+1,
    session_id=randomblob(16);

PRAGMA user_version = 4;
COMMIT;
