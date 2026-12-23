//! The store of the live view: `$HOME/.tf/.tf.db`, a SQLite file. It holds the state of the live
//! view only, which no `tf.md` has: the sessions and the agents the server started for them. It
//! holds nothing about a task, so deleting it loses no task. The live server is its only writer.
//!
//! The tables are made when they are missing. There is no migration: when a version of tf changes
//! them, the file of the earlier version is deleted by hand.

use crate::live::{Run, RunState, Session, Status};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS session (
    id    INTEGER PRIMARY KEY, -- the goal: the first task of the plan
    pos   INTEGER NOT NULL,    -- the place among the sessions, oldest first
    root  TEXT NOT NULL,       -- the home folder of the .tf the agent works in
    at    INTEGER NOT NULL,    -- the unix time of its last word
    ended INTEGER,             -- the unix time it ended; NULL while it runs
    run   INTEGER              -- the agent the server started for it, if it did
);
CREATE TABLE IF NOT EXISTS session_task (
    session INTEGER NOT NULL,
    pos     INTEGER NOT NULL,  -- the place in the plan
    task    INTEGER NOT NULL,
    status  TEXT NOT NULL,     -- pending, working, blocked, done
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS run (
    n      INTEGER PRIMARY KEY, -- the number of the run: the unix time of its start
    agent  TEXT NOT NULL,
    state  TEXT NOT NULL,       -- planning, plan ready, resumed, failed
    resume TEXT,                -- the line that resumes its session, when it is known
    log    TEXT NOT NULL,       -- the file of its output
    note   TEXT NOT NULL
);
";

/// The file of the store of the home `home`.
pub fn file(home: &Path) -> PathBuf {
    home.join(".tf").join(".tf.db")
}

pub struct Store {
    db: Connection,
}

/// A file path as the text the store keeps.
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

impl Store {
    /// Opens the store in the file `path`, which is created with its tables when it is missing.
    pub fn open(path: &Path) -> Result<Store, String> {
        let said = |e: rusqlite::Error| format!("{}: {e}", path.display());
        let db = Connection::open(path).map_err(said)?;
        db.execute_batch(TABLES).map_err(said)?;
        Ok(Store { db })
    }

    /// The sessions, oldest first, and the agents the server started, oldest first.
    pub fn sessions(&self) -> Result<(Vec<Session>, Vec<Run>), String> {
        self.read().map_err(|e| format!("the store: {e}"))
    }

    fn read(&self) -> rusqlite::Result<(Vec<Session>, Vec<Run>)> {
        let mut tasks = self
            .db
            .prepare("SELECT task, status FROM session_task WHERE session = ?1 ORDER BY pos")?;
        let mut rows = self
            .db
            .prepare("SELECT id, root, at, ended, run FROM session ORDER BY pos")?;
        let rows = rows.query_map([], |r| {
            Ok(Session {
                id: r.get::<_, i64>(0)? as u64,
                root: PathBuf::from(r.get::<_, String>(1)?),
                tasks: Vec::new(),
                at: r.get::<_, i64>(2)? as u64,
                ended: r.get::<_, Option<i64>>(3)?.map(|t| t as u64),
                run: r.get::<_, Option<i64>>(4)?.map(|n| n as u64),
            })
        })?;
        let mut sessions = Vec::new();
        for s in rows {
            let mut s = s?;
            let of = tasks.query_map([s.id as i64], |r| {
                Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?))
            })?;
            for t in of {
                let (task, status) = t?;
                // a status this version does not know is a task that waits
                s.tasks
                    .push((task, Status::named(&status).unwrap_or(Status::Pending)));
            }
            sessions.push(s);
        }
        let mut rows = self
            .db
            .prepare("SELECT n, agent, state, resume, log, note FROM run ORDER BY n")?;
        let rows = rows.query_map([], |r| {
            Ok(Run {
                n: r.get::<_, i64>(0)? as u64,
                agent: r.get(1)?,
                // a state this version does not know is an agent nobody follows: failed
                state: RunState::named(&r.get::<_, String>(2)?).unwrap_or(RunState::Failed),
                resume: r.get(3)?,
                log: PathBuf::from(r.get::<_, String>(4)?),
                note: r.get(5)?,
            })
        })?;
        let runs = rows.collect::<rusqlite::Result<Vec<Run>>>()?;
        Ok((sessions, runs))
    }

    /// Writes the sessions and the started agents in place of the stored ones, in one transaction:
    /// the file holds the old ones or the new ones, never a part of either.
    pub fn save_sessions(&mut self, sessions: &[Session], runs: &[Run]) -> Result<(), String> {
        self.write(sessions, runs)
            .map_err(|e| format!("the store: {e}"))
    }

    fn write(&mut self, sessions: &[Session], runs: &[Run]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch("DELETE FROM session; DELETE FROM session_task; DELETE FROM run;")?;
        for (pos, s) in sessions.iter().enumerate() {
            tx.execute(
                "INSERT INTO session (id, pos, root, at, ended, run) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    s.id as i64,
                    pos as i64,
                    text(&s.root),
                    s.at as i64,
                    s.ended.map(|t| t as i64),
                    s.run.map(|n| n as i64)
                ],
            )?;
            for (at, (task, status)) in s.tasks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO session_task (session, pos, task, status) VALUES (?1, ?2, ?3, ?4)",
                    params![s.id as i64, at as i64, *task as i64, status.name()],
                )?;
            }
        }
        for r in runs {
            tx.execute(
                "INSERT INTO run (n, agent, state, resume, log, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    r.n as i64,
                    r.agent,
                    r.state.name(),
                    r.resume,
                    text(&r.log),
                    r.note
                ],
            )?;
        }
        tx.commit()
    }
}

/// A file of its own in the temp folder for a test, removed when the test ends.
#[cfg(test)]
pub struct TempDb(pub PathBuf);

#[cfg(test)]
impl TempDb {
    pub fn new(name: &str) -> TempDb {
        let name = format!("tf-store-{name}-{}.db", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&path);
        TempDb(path)
    }
}

#[cfg(test)]
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> (Vec<Session>, Vec<Run>) {
        let sessions = vec![
            Session {
                id: 20,
                root: PathBuf::from("/h/dev/p"),
                tasks: vec![(20, Status::Done), (7, Status::Blocked)],
                at: 100,
                ended: Some(140),
                run: None,
            },
            Session {
                id: 5,
                root: PathBuf::from("/h/dev/it's \"q\""),
                tasks: vec![(5, Status::Working), (6, Status::Pending)],
                at: 150,
                ended: None,
                run: Some(1798000000),
            },
        ];
        let runs = vec![Run {
            n: 1798000000,
            agent: "claude".into(),
            state: RunState::Ready,
            resume: Some("cd '/h/dev/p' && claude --resume x".into()),
            log: PathBuf::from("/h/.tf/.agents/1798000000.log"),
            note: "a note\nof two lines".into(),
        }];
        (sessions, runs)
    }

    #[test]
    fn the_sessions_and_the_runs_come_back_as_they_were_saved() {
        let file = TempDb::new("round");
        let (sessions, runs) = some();
        {
            let mut store = Store::open(&file.0).unwrap();
            assert_eq!(store.sessions().unwrap(), (vec![], vec![]));
            store.save_sessions(&sessions, &runs).unwrap();
        }
        // another process that opens the file finds them, in their order
        let mut store = Store::open(&file.0).unwrap();
        assert_eq!(store.sessions().unwrap(), (sessions.clone(), runs.clone()));
        // a save replaces what was there
        store.save_sessions(&sessions[1..], &[]).unwrap();
        assert_eq!(store.sessions().unwrap(), (sessions[1..].to_vec(), vec![]));
    }

    #[test]
    fn a_file_that_is_no_store_is_an_error_that_names_it() {
        let file = TempDb::new("bad");
        std::fs::write(
            &file.0,
            "not a database, but long enough to be read as a header",
        )
        .unwrap();
        let e = Store::open(&file.0).err().unwrap();
        assert!(e.contains(&file.0.display().to_string()), "{e}");
    }
}
