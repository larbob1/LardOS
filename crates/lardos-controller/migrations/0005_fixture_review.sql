-- DEV-11: reviewed synthetic draft metadata, not real approval or test evidence.
-- Apply only after migration 4.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE fixture_reviews (
    attempt_id INTEGER PRIMARY KEY REFERENCES task_attempts(id) ON DELETE RESTRICT,
    reviewer TEXT NOT NULL CHECK (reviewer IN ('fixture-worker-a','fixture-worker-b')),
    review_note TEXT NOT NULL CHECK (length(trim(review_note)) BETWEEN 1 AND 4000),
    owner_approved INTEGER NOT NULL CHECK (owner_approved=1)
) STRICT;

CREATE TRIGGER fixture_review_insert_guard BEFORE INSERT ON fixture_reviews
WHEN NOT EXISTS (
    SELECT 1 FROM task_attempts a
    JOIN scheduler_control c ON c.project_id=a.project_id
    WHERE a.id=NEW.attempt_id AND a.state='running'
    AND a.worker<>NEW.reviewer AND c.mode='ready' AND c.generation=a.generation
)
BEGIN
    SELECT RAISE(ABORT, 'fixture review must match a running assignment and different reviewer');
END;

CREATE TRIGGER fixture_review_no_update BEFORE UPDATE ON fixture_reviews
BEGIN
    SELECT RAISE(ABORT, 'fixture review is immutable');
END;

CREATE TRIGGER fixture_review_no_delete BEFORE DELETE ON fixture_reviews
BEGIN
    SELECT RAISE(ABORT, 'fixture review is retained');
END;

CREATE TRIGGER fixture_review_required BEFORE UPDATE OF state ON task_attempts
WHEN NEW.state='succeeded' AND NOT EXISTS (
    SELECT 1 FROM fixture_reviews WHERE attempt_id=OLD.id
)
BEGIN
    SELECT RAISE(ABORT, 'synthetic success requires reviewed and approved metadata');
END;

PRAGMA user_version = 5;
COMMIT;
