-- Fixture registry revision; no repository authority.
BEGIN IMMEDIATE;
CREATE TABLE registry_revision (
 singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
 revision INTEGER NOT NULL CHECK(revision >= 0)
) STRICT;
INSERT INTO registry_revision VALUES (1, 0);
PRAGMA user_version = 9;
COMMIT;
