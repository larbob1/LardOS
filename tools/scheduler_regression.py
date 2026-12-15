#!/usr/bin/env python3
"""Regression checks for the disposable scheduler, never a live workspace."""
from contextlib import closing
from dataclasses import replace
import sqlite3

from application_preview import connect
from scheduler_preview import MIGRATIONS, Scheduler, WORKERS, migrate, rejected, require


def seed(db):
    with db:
        db.execute("INSERT INTO projects(id,name) VALUES (1,'Fixture')")
        db.executemany(
            "INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (1,?,?,?,?)",
            [(1, 'Plan', 'Record plan', 90), (2, 'Draft', 'Record draft', 20),
             (3, 'Review', 'Record review', 100)],
        )
        db.execute("INSERT INTO task_dependencies VALUES (1,3,1)")


def status(db, task):
    return db.execute(
        "SELECT state FROM task_status WHERE project_id=1 AND id=?", (task,)
    ).fetchone()[0]


def reject_sql(db, sql):
    try:
        with db:
            db.execute(sql)
    except sqlite3.IntegrityError:
        return
    raise RuntimeError("invalid mutation accepted")


def check_assignments_and_reporting():
    with closing(connect(':memory:')) as db, closing(connect(':memory:')) as other:
        for connection in (db, other):
            migrate(connection)
            seed(connection)
        a, b = Scheduler(db), Scheduler(other)
        a.select(1)
        b.select(1)
        require(status(db, 3) == 'blocked', 'dependency not reflected')
        first, foreign = a.claim(WORKERS[0]), b.claim(WORKERS[0])
        require(replace(first, session_id=foreign.session_id) == foreign,
                'fixture did not reproduce previous identity collision')
        require(first.session_id != foreign.session_id, 'session collision')
        rejected(lambda: b.result(first, 'success', 'Wrong session'))
        require(status(db, 1) == 'running', 'running state not reflected')
        reject_sql(db, "INSERT INTO task_dependencies VALUES (1,1,2)")
        reject_sql(db, "UPDATE tasks SET title='Changed' WHERE project_id=1 AND id=1")
        reject_sql(db, "UPDATE projects SET archived=1 WHERE id=1")
        reject_sql(db, "UPDATE tasks SET state='cancelled' WHERE project_id=1 AND id=1")
        require(a.result(first, 'retryable', 'Transient') == 'retryable', 'retry lost')
        require(status(db, 1) == 'ready', 'retry not ready')
        reject_sql(db, "INSERT INTO task_dependencies VALUES (1,1,2)")
        second = a.claim(WORKERS[1])
        a.result(second, 'success', 'Completed')
        require(status(db, 1) == 'completed', 'completion blocked')
        review = a.claim(WORKERS[0])
        require(review.task == 3, 'dependent task not unlocked')
        reject_sql(db, "DELETE FROM task_dependencies WHERE project_id=1 AND task_id=3")
        for attempt in range(1, 4):
            require(review.attempt == attempt, 'retry number incorrect')
            expected = 'failed' if attempt == 3 else 'retryable'
            require(a.result(review, 'retryable', 'Failure') == expected, 'retry limit incorrect')
            if attempt < 3:
                review = a.claim(WORKERS[0])
        require(status(db, 3) == 'failed', 'terminal failure reported as ready')
        require(not db.execute('SELECT 1 FROM ready_tasks WHERE project_id=1 AND id=3').fetchone(),
                'failed task in ready view')
        draft = a.claim(WORKERS[0])
        require(draft.task == 2, 'failed task blocked other work')
        a.stop()
        require(status(db, 2) == 'cancelled', 'stop not reflected')
        rejected(lambda: a.result(draft, 'success', 'Late result'))
        b.result(foreign, 'success', 'Own result')
        require(db.execute('PRAGMA integrity_check').fetchone() == ('ok',), 'integrity failure')
        require(not db.execute('PRAGMA foreign_key_check').fetchall(), 'foreign key failure')
    print('PASS: assignment correlation, dependency/scope freeze, terminal status and cancellation')


def check_upgrade():
    with closing(connect(':memory:')) as db:
        for name in ('0001_application.sql', '0002_scheduler.sql'):
            db.executescript((MIGRATIONS / name).read_text(encoding='utf-8'))
        seed(db)
        with db:
            db.execute("UPDATE scheduler_control SET project_id=1,mode='ready',generation=1")
            db.execute("INSERT INTO task_attempts(project_id,task_id,generation,attempt_no,worker,state) "
                       "VALUES(1,1,1,1,'fixture-worker-a','running')")
            # Reproduce the old defect: mutate dependencies during a running attempt.
            db.execute('INSERT INTO task_dependencies VALUES (1,1,2)')
        db.executescript((MIGRATIONS / '0003_scheduler_integrity.sql').read_text(encoding='utf-8'))
        require(db.execute('PRAGMA user_version').fetchone() == (3,), 'upgrade failed')
        require(status(db, 1) == 'interrupted', 'old running attempt not parked')
        require(db.execute('SELECT mode FROM scheduler_control').fetchone() == ('stopped',),
                'upgrade resumed work')
        require(db.execute('SELECT count(*) FROM task_attempts').fetchone() == (1,), 'history lost')
        scheduler = Scheduler(db)
        scheduler.select(1)
        require(scheduler.claim(WORKERS[0]).task == 2, 'interrupted task replayed')
        require(db.execute('PRAGMA integrity_check').fetchone() == ('ok',), 'integrity failure')
        require(not db.execute('PRAGMA foreign_key_check').fetchall(), 'foreign key failure')
    print('PASS: version-2 interrupted assignment migration preserves history and stops admission')


if __name__ == '__main__':
    check_assignments_and_reporting()
    check_upgrade()
