#!/usr/bin/env python3
"""Manually driven synthetic scheduler; no real dispatch or provider access."""
from contextlib import closing, contextmanager
from dataclasses import dataclass
from pathlib import Path
import tempfile

from application_preview import connect

MIGRATIONS = Path(__file__).resolve().parents[1] / "crates/lardos-controller/migrations"
WORKERS = ("fixture-worker-a", "fixture-worker-b")


@dataclass(frozen=True)
class Assignment:
    id: int
    project: int
    task: int
    generation: int
    attempt: int
    worker: str
    title: str
    session_id: bytes


@contextmanager
def transaction(db):
    db.execute("BEGIN IMMEDIATE")
    try:
        yield
        db.commit()
    except BaseException:
        db.rollback()
        raise


def migrate(db):
    for version, filename in enumerate(
        ("0001_application.sql", "0002_scheduler.sql", "0003_scheduler_integrity.sql")
    ):
        actual = db.execute("PRAGMA user_version").fetchone()[0]
        if actual != version:
            raise ValueError("unexpected fixture schema version")
        db.executescript((MIGRATIONS / filename).read_text(encoding="utf-8"))


class Scheduler:
    """Single-writer fixture API. The database is never passed to workers."""

    def __init__(self, db):
        self.db = db
        if db.execute("PRAGMA user_version").fetchone() != (3,):
            raise ValueError("unsupported scheduler schema")
        if db.execute("PRAGMA foreign_keys").fetchone() != (1,):
            raise ValueError("foreign keys required")
        # Every new session stops admission and parks interrupted attempts.
        self._halt("interrupted", "Session reopened; reconciliation required")

    def _halt(self, state, reason):
        with transaction(self.db):
            self.db.execute(
                "UPDATE task_attempts SET state=?, result=? WHERE state='running'",
                (state, reason),
            )
            self.db.execute(
                "UPDATE scheduler_control SET mode='stopped', generation=generation+1, "
                "session_id=randomblob(16)"
            )

    def stop(self):
        self._halt("cancelled", "Owner stopped synthetic work")

    def select(self, project):
        with transaction(self.db):
            if self.db.execute(
                "SELECT 1 FROM task_attempts WHERE state='running'"
            ).fetchone():
                raise ValueError("stop or finish the current assignment first")
            if not self.db.execute(
                "SELECT 1 FROM projects WHERE id=? AND archived=0", (project,)
            ).fetchone():
                raise ValueError("project unavailable")
            self.db.execute(
                "UPDATE scheduler_control SET project_id=?, mode='ready', "
                "generation=generation+1", (project,)
            )

    def claim(self, worker):
        if worker not in WORKERS:
            raise ValueError("unknown fixture worker")
        with transaction(self.db):
            row = self.db.execute(
                "SELECT project_id,id,title FROM scheduler_ready "
                "ORDER BY priority DESC,id LIMIT 1"
            ).fetchone()
            if row is None:
                return None
            project, task, title = row
            generation, session_id = self.db.execute(
                "SELECT generation,session_id FROM scheduler_control"
            ).fetchone()
            attempt = self.db.execute(
                "SELECT count(*)+1 FROM task_attempts WHERE project_id=? AND task_id=?",
                (project, task),
            ).fetchone()[0]
            cursor = self.db.execute(
                "INSERT INTO task_attempts(project_id,task_id,generation,attempt_no,worker,state) "
                "VALUES (?,?,?,?,?,'running')", (project, task, generation, attempt, worker)
            )
            return Assignment(cursor.lastrowid, project, task, generation, attempt, worker, title, session_id)

    def result(self, assignment, outcome, note):
        if outcome not in ("success", "retryable", "failed"):
            raise ValueError("unknown fixture outcome")
        if not isinstance(note, str) or not 1 <= len(note.strip()) <= 4000 or len(note) > 4000:
            raise ValueError("invalid result")
        with transaction(self.db):
            row = self.db.execute(
                "SELECT a.project_id,a.task_id,a.generation,a.attempt_no,a.worker,t.title,c.session_id "
                "FROM task_attempts a JOIN scheduler_control c ON c.project_id=a.project_id "
                "JOIN tasks t ON t.project_id=a.project_id AND t.id=a.task_id "
                "JOIN projects p ON p.id=a.project_id "
                "WHERE a.id=? AND a.state='running' AND c.mode='ready' "
                "AND c.generation=a.generation AND t.state='queued' AND p.archived=0",
                (assignment.id,),
            ).fetchone()
            if row != (assignment.project, assignment.task, assignment.generation,
                       assignment.attempt, assignment.worker, assignment.title, assignment.session_id):
                raise ValueError("stale or mismatched assignment")
            state = "succeeded" if outcome == "success" else outcome
            if state == "retryable" and assignment.attempt == 3:
                state = "failed"
            self.db.execute("UPDATE task_attempts SET state=?, result=? WHERE id=?",
                            (state, note, assignment.id))
            if state == "succeeded":
                changed = self.db.execute(
                    "UPDATE tasks SET state='completed' WHERE project_id=? AND id=?",
                    (assignment.project, assignment.task),
                ).rowcount
                if changed != 1:
                    raise ValueError("task completion failed")
            return state

    def history(self, project):
        return self.db.execute(
            "SELECT task_id,attempt_no,worker,state,result FROM task_attempts "
            "WHERE project_id=? ORDER BY id LIMIT 100", (project,)
        ).fetchall()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def rejected(action):
    try:
        action()
    except ValueError:
        return
    raise RuntimeError("invalid scheduler action accepted")


def main():
    with tempfile.TemporaryDirectory(prefix="lardos-scheduler-preview-") as root:
        path = Path(root) / "scheduler.sqlite"
        with closing(connect(path)) as db:
            migrate(db)
            with db:
                db.executemany("INSERT INTO projects(id,name) VALUES (?,?)",
                               [(1, "Synthetic application"), (2, "Separate project")])
                db.executemany(
                    "INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (?,?,?,?,?)",
                    [(1, 1, "Plan", "Record plan", 50), (1, 2, "Review", "Record review", 90),
                     (1, 3, "Optional draft", "Record draft", 10),
                     (2, 1, "Other project", "Record note", 100)],
                )
                db.execute("INSERT INTO task_dependencies VALUES (1,2,1)")
            scheduler = Scheduler(db)
            require(scheduler.claim(WORKERS[0]) is None, "startup admitted work")
            scheduler.select(1)
            first = scheduler.claim(WORKERS[0])
            require(first.task == 1, "dependency or priority violated")
            require(scheduler.claim(WORKERS[1]) is None, "parallel claim accepted")
            rejected(lambda: scheduler.select(2))
            require(scheduler.result(first, "retryable", "Fixture transient failure") == "retryable", "retry lost")
            second = scheduler.claim(WORKERS[1])
            require(second.task == 1 and second.attempt == 2, "retry not assigned")
            rejected(lambda: scheduler.result(first, "success", "Late result"))
            scheduler.result(second, "success", "Synthetic plan recorded")
            review = scheduler.claim(WORKERS[0])
            require(review.task == 2, "dependency did not unlock")
            scheduler.result(review, "success", "Synthetic review recorded")
            print("Priority, dependency, bounded concurrency and stale-result checks passed")
            for attempt in range(1, 4):
                draft = scheduler.claim(WORKERS[0])
                require(draft.task == 3 and draft.attempt == attempt, "wrong retry attempt")
                expected = "failed" if attempt == 3 else "retryable"
                require(scheduler.result(draft, "retryable", "Fixture failure") == expected, "retry budget violated")
            require(scheduler.claim(WORKERS[0]) is None, "retry budget exceeded")
            scheduler.select(2)
            interrupted = scheduler.claim(WORKERS[1])
            print("Three-attempt limit enforced; second project assignment persisted")
        with closing(connect(path)) as db:
            scheduler = Scheduler(db)
            rejected(lambda: scheduler.result(interrupted, "success", "Late result after reopen"))
            require(scheduler.claim(WORKERS[0]) is None, "reopen admitted work")
            scheduler.select(2)
            require(scheduler.claim(WORKERS[0]) is None, "interrupted task retried blindly")
            require(scheduler.history(2)[0][3] == "interrupted", "interruption history missing")
            require(len(scheduler.history(1)) == 6, "attempt history lost")
            scheduler.stop()
            require(db.execute("PRAGMA integrity_check").fetchone() == ("ok",), "integrity failed")
            require(not db.execute("PRAGMA foreign_key_check").fetchall(), "foreign key check failed")
            print("Reopen parked interrupted work, rejected late result, preserved history")
    print("Synthetic scheduler preview passed; execution=disabled; live_providers=disabled")


if __name__ == "__main__":
    main()
