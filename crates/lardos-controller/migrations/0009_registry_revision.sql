-- Monotonic controller registry generation, committed in the same transaction
-- as each registered-project mutation. A tile's generation is not authority.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TABLE local_registry_revision (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    revision INTEGER NOT NULL CHECK (revision > 0)
) STRICT;
INSERT INTO local_registry_revision(singleton,revision) VALUES (1,1);
CREATE TRIGGER local_registry_added AFTER INSERT ON local_projects
BEGIN
    UPDATE local_registry_revision SET revision=revision+1 WHERE singleton=1;
END;
CREATE TRIGGER local_registry_changed AFTER UPDATE ON local_projects
BEGIN
    UPDATE local_registry_revision SET revision=revision+1 WHERE singleton=1;
END;
CREATE TRIGGER local_registry_removed AFTER DELETE ON local_projects
BEGIN
    UPDATE local_registry_revision SET revision=revision+1 WHERE singleton=1;
END;
CREATE TRIGGER local_registry_project_display_changed
AFTER UPDATE OF name, archived ON projects
WHEN EXISTS (SELECT 1 FROM local_projects WHERE project_id=NEW.id)
BEGIN
    UPDATE local_registry_revision SET revision=revision+1 WHERE singleton=1;
END;
PRAGMA user_version = 9;
COMMIT;
