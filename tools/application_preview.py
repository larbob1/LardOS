#!/usr/bin/env python3
"""Disposable DEV-06/07 application preview; not a runtime dependency.

Uses only fixed synthetic data and a fresh temporary database. Never opens
an actual LardOS workspace, executes tasks, or connects to a provider.
"""
from contextlib import closing
from pathlib import Path
import sqlite3
import tempfile


def connect(path):
    db = sqlite3.connect(path)
    db.execute("PRAGMA foreign_keys = ON")
    return db


def ready(db, project):
    return db.execute(
        "SELECT id, title FROM ready_tasks WHERE project_id = ? "
        "ORDER BY priority DESC, id", (project,)
    ).fetchall()


def complete(db, project, task):
    with db:
        changed = db.execute(
            "UPDATE tasks SET state = 'completed' "
            "WHERE project_id = ? AND id = ? AND state = 'queued'",
            (project, task),
        ).rowcount
        if changed != 1:
            raise ValueError("task missing or already terminal")


def search(db, project, term):
    return db.execute(
        "SELECT m.title, m.body FROM memory_search "
        "JOIN memory_records AS m ON m.id = memory_search.rowid "
        "WHERE m.project_id = ? AND memory_search MATCH ? ORDER BY m.id LIMIT 20",
        (project, term),
    ).fetchall()


def rejected(db, sql, args):
    try:
        with db:
            db.execute(sql, args)
    except sqlite3.IntegrityError:
        return
    raise RuntimeError("invalid fixture mutation was accepted")


def main():
    migration = (
        Path(__file__).resolve().parents[1]
        / "crates/lardos-controller/migrations/0001_application.sql"
    ).read_text(encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="lardos-application-preview-") as root:
        path = Path(root) / "preview.sqlite"
        with closing(connect(path)) as db:
            db.executescript(migration)
            with db:
                db.executemany(
                    "INSERT INTO projects(id, name) VALUES (?, ?)",
                    [(1, "Example application"), (2, "Separate example")],
                )
                db.executemany(
                    "INSERT INTO tasks(project_id,id,title,acceptance,priority) "
                    "VALUES (?,?,?,?,?)",
                    [
                        (1, 1, "Plan interface", "Record a plan", 40),
                        (1, 2, "Review plan", "Review recorded plan", 90),
                        (2, 3, "Other task", "Separate project", 10),
                    ],
                )
                db.execute("INSERT INTO task_dependencies VALUES (1,2,1)")
                db.executemany(
                    "INSERT INTO memory_records(project_id,title,body,kind) VALUES (?,?,?,?)",
                    [
                        (1, "Project lesson", "Use a bounded interface", "lesson"),
                        (2, "Other lesson", "Use a separate interface", "lesson"),
                    ],
                )
            before = ready(db, 1)
            if before != [(1, "Plan interface")]:
                raise RuntimeError("unexpected initial ready tasks")
            print("Ready before completion:", before)
            rejected(db, "INSERT INTO task_dependencies VALUES (?,?,?)", (1, 1, 2))
            rejected(db, "INSERT INTO task_dependencies VALUES (?,?,?)", (1, 1, 3))
            rejected(db, "UPDATE tasks SET state='completed' WHERE project_id=? AND id=?", (1, 2))
            complete(db, 1, 1)
            after = ready(db, 1)
            if after != [(2, "Review plan")]:
                raise RuntimeError("dependency did not unlock")
            print("Ready after completion:", after)
            print("Cycle, cross-project dependency and premature completion rejected")

        with closing(connect(path)) as db:
            results = search(db, 1, "interface")
            if results != [("Project lesson", "Use a bounded interface")]:
                raise RuntimeError("unexpected project search result")
            if ready(db, 1) != after:
                raise RuntimeError("task state did not survive reopen")
            if db.execute("PRAGMA integrity_check").fetchone() != ("ok",):
                raise RuntimeError("database integrity failure")
            if db.execute("PRAGMA foreign_key_check").fetchall():
                raise RuntimeError("foreign key integrity failure")
            print("Reopened project memory:", results)
            print("Persistence and database integrity: ok")
    print("Synthetic preview finished; execution=disabled; live_providers=disabled")


if __name__ == "__main__":
    main()
