#!/usr/bin/env python3
"""Read-only repository validation using disposable SQLite records only."""
from contextlib import closing
from pathlib import Path
import sqlite3

from scheduler_regression import reject_sql, require

MIGRATIONS = Path(__file__).resolve().parents[1] / 'crates/lardos-controller/migrations'
FILES = (
    '0001_application.sql', '0002_scheduler.sql',
    '0003_scheduler_integrity.sql', '0004_fixture_controller.sql',
    '0005_fixture_review.sql', '0006_fixture_proposals.sql',
)


def migrate(db, start, end):
    for index in range(start, end):
        require(db.execute('PRAGMA user_version').fetchone() == (index,), 'unexpected version')
        db.executescript((MIGRATIONS / FILES[index]).read_text(encoding='utf-8'))
        require(db.execute('PRAGMA user_version').fetchone() == (index + 1,), 'migration failed')
    require(db.execute('PRAGMA foreign_keys').fetchone() == (1,), 'foreign keys disabled')


def integrity(db):
    require(db.execute('PRAGMA integrity_check').fetchone() == ('ok',), 'integrity failure')
    require(not db.execute('PRAGMA foreign_key_check').fetchall(), 'foreign key failure')


def seed(db):
    with db:
        db.executemany('INSERT INTO projects(id,name) VALUES (?,?)', [(1, 'Fixture A'), (2, 'Fixture B')])
        db.executemany('INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (1,?,?,?,?)',
                       [(1, 'Plan', 'Record plan', 80), (2, 'Review', 'Record review', 90)])
        db.execute('INSERT INTO task_dependencies VALUES (1,2,1)')
        db.execute("UPDATE scheduler_control SET project_id=1,mode='ready',generation=generation+1")
        db.execute("INSERT INTO task_attempts(project_id,task_id,generation,attempt_no,worker,state) "
                   "SELECT 1,1,generation,1,'fixture-worker-a','running' FROM scheduler_control")


def state(db, table):
    # Only fixed table names from the test harness, never user input.
    require(table in ('fixture_proposals', 'task_attempts'), 'unknown fixture table')
    return db.execute(f'SELECT state FROM {table} ORDER BY id').fetchall()


def check_upgrade():
    with closing(sqlite3.connect(':memory:')) as db:
        migrate(db, 0, 3)
        seed(db)
        migrate(db, 3, 6)
        require(state(db, 'task_attempts') == [('interrupted',)], 'migration replayed work')
        require(db.execute('SELECT project_id,mode FROM scheduler_control').fetchone() == (None, 'stopped'),
                'migration left admission open')
        require(db.execute('SELECT hex(record) FROM fixture_controller_latch').fetchone() ==
                ('4C535450010100000000000000000001',), 'initial latch changed')
        integrity(db)
    print('PASS: migration chain and interrupted assignment preservation')


def check_review():
    with closing(sqlite3.connect(':memory:')) as db:
        migrate(db, 0, 6)
        seed(db)
        reject_sql(db, "UPDATE task_attempts SET state='succeeded',result='fixture' WHERE id=1")
        reject_sql(db, "INSERT INTO fixture_reviews VALUES (1,'fixture-worker-a','self',1)")
        reject_sql(db, "INSERT INTO fixture_reviews VALUES (1,'fixture-worker-b','review',0)")
        db.execute('BEGIN IMMEDIATE')
        db.execute("INSERT INTO fixture_reviews VALUES (1,'fixture-worker-b','review',1)")
        db.execute("UPDATE task_attempts SET state='succeeded',result='fixture' WHERE id=1")
        db.rollback()
        require(state(db, 'task_attempts') == [('running',)], 'rollback changed assignment')
        require(db.execute('SELECT count(*) FROM fixture_reviews').fetchone() == (0,), 'rollback retained review')
        with db:
            db.execute("INSERT INTO fixture_reviews VALUES (1,'fixture-worker-b','review',1)")
            db.execute("UPDATE task_attempts SET state='succeeded',result='fixture' WHERE id=1")
            db.execute("UPDATE tasks SET state='completed' WHERE project_id=1 AND id=1")
        require(db.execute('SELECT id FROM scheduler_ready').fetchall() == [(2,)], 'dependency did not unlock')
        reject_sql(db, 'DELETE FROM fixture_reviews WHERE attempt_id=1')
        reject_sql(db, "UPDATE fixture_reviews SET review_note='changed' WHERE attempt_id=1")
        integrity(db)
    print('PASS: review constraints, rollback and dependency readiness')


def add_proposal(db, ident):
    db.execute('INSERT INTO fixture_proposals(id,project_id,session_id,generation,title,acceptance,priority,expires_at) '
               "SELECT ?,project_id,session_id,generation,'Summary','Record summary',10,60 FROM scheduler_control", (ident,))


def check_proposals():
    with closing(sqlite3.connect(':memory:')) as db:
        migrate(db, 0, 6)
        with db:
            db.executemany('INSERT INTO projects(id,name) VALUES (?,?)', [(1, 'Fixture A'), (2, 'Fixture B')])
            db.execute("UPDATE scheduler_control SET project_id=1,mode='ready',generation=generation+1")
            add_proposal(db, 1)
        require(db.execute('SELECT count(*) FROM tasks').fetchone() == (0,), 'proposal created a task')
        reject_sql(db, "UPDATE fixture_proposals SET title='changed' WHERE id=1")
        reject_sql(db, "UPDATE fixture_proposals SET state='approved',task_id=1 WHERE id=1")
        with db:
            db.execute("UPDATE fixture_proposals SET state='rejected' WHERE id=1")
            add_proposal(db, 2)
        db.execute('BEGIN IMMEDIATE')
        db.execute("INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (1,1,'Summary','Record summary',10)")
        db.execute("UPDATE fixture_proposals SET state='approved',task_id=1 WHERE id=2")
        db.rollback()
        require(db.execute('SELECT count(*) FROM tasks').fetchone() == (0,), 'rollback retained task')
        require(state(db, 'fixture_proposals') == [('rejected',), ('pending',)], 'rollback changed decision')
        with db:
            db.execute("INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (1,1,'Summary','Record summary',10)")
            db.execute("UPDATE fixture_proposals SET state='approved',task_id=1 WHERE id=2")
            add_proposal(db, 3)
            db.execute("UPDATE fixture_proposals SET state='expired' WHERE state='pending' AND expires_at<=60")
            add_proposal(db, 4)
            db.execute('UPDATE scheduler_control SET project_id=2,generation=generation+1')
            add_proposal(db, 5)
            db.execute("UPDATE scheduler_control SET project_id=NULL,mode='stopped',generation=generation+1")
        require(state(db, 'fixture_proposals') == [('rejected',), ('approved',), ('expired',),
                                                   ('invalidated',), ('invalidated',)], 'decision history wrong')
        require(db.execute('SELECT task_id FROM fixture_proposals WHERE id=2').fetchone() == (1,), 'task linkage lost')
        reject_sql(db, "UPDATE fixture_proposals SET state='rejected',task_id=NULL WHERE id=2")
        reject_sql(db, 'DELETE FROM fixture_proposals WHERE id=2')
        integrity(db)
    print('PASS: proposal history, rollback, expiry and selection/stop invalidation')


def check_expired_assignment():
    with closing(sqlite3.connect(':memory:')) as db:
        migrate(db, 0, 6)
        seed(db)
        session = db.execute('SELECT session_id FROM scheduler_control').fetchone()[0]
        generation = db.execute('SELECT generation FROM scheduler_control').fetchone()[0]
        # Mirrors the exact-attempt update in ApplicationStore::expire_assignment.
        sql = """UPDATE task_attempts SET state='interrupted',result='Assignment expired'
                 WHERE id=? AND project_id=? AND task_id=? AND generation=?
                 AND attempt_no=? AND worker=? AND state='running'
                 AND EXISTS (SELECT 1 FROM scheduler_control c
                     WHERE c.project_id=task_attempts.project_id AND c.mode='ready'
                     AND c.generation=task_attempts.generation AND c.session_id=?)"""
        with db:
            require(db.execute(sql, (1, 1, 1, generation, 1, 'fixture-worker-a', bytes(16))).rowcount == 0,
                    'foreign session changed an attempt')
            require(db.execute(sql, (1, 1, 1, generation, 1, 'fixture-worker-a', session)).rowcount == 1,
                    'exact expired attempt was not parked')
            require(db.execute(sql, (1, 1, 1, generation, 1, 'fixture-worker-a', session)).rowcount == 0,
                    'expired attempt changed twice')
            db.execute("INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (1,3,'Other','Check',10)")
        require(db.execute("SELECT id FROM scheduler_ready ORDER BY priority DESC,id LIMIT 1").fetchone() == (3,),
                'parked attempt obstructed other work')
        require(state(db, 'task_attempts') == [('interrupted',)], 'attempt history lost')
        integrity(db)
    print('PASS: exact expired attempt parked, stale updates rejected, other work eligible')


def main():
    check_upgrade()
    check_review()
    check_proposals()
    check_expired_assignment()
    print('Schema validation passed; synthetic records only; no Rust or production acceptance claimed')


if __name__ == '__main__':
    main()
