//! Tokens spent, read from the engine's own database.

use std::path::Path;
use std::time::Duration;

use fennec_core::conversation::Usage;
use rusqlite::{Connection, OpenFlags};

/// What each answer read and wrote, oldest first.
const ANSWERS: &str = "
    select session_id,
           coalesce(json_extract(data, '$.tokens.input'), 0) + coalesce(json_extract(data, '$.tokens.cache.read'), 0),
           coalesce(json_extract(data, '$.tokens.output'), 0) + coalesce(json_extract(data, '$.tokens.reasoning'), 0)
    from session_message where type = 'assistant' order by time_created";

/// Adds up every session kept in `memory`. The context is the last exchange of `session`, of any when not given.
///
/// `None` when the engine has not run here, or when its database is not the one this was written for: no figure
/// beats a wrong one.
pub fn read(memory: &Path, session: Option<&str>) -> Option<Usage> {
    let path = memory.join("data/opencode/opencode.db");
    path.exists().then(|| query(&path, session).ok()).flatten()
}

/// Reads the database without ever writing to it.
fn query(path: &Path, session: Option<&str>) -> rusqlite::Result<Usage> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(1))?;
    let mut statement = db.prepare(ANSWERS)?;
    let mut answers = statement.query([])?;
    let mut usage = Usage::default();
    while let Some(answer) = answers.next()? {
        let tokens = |at| answer.get(at).map(|count: i64| count.unsigned_abs());
        let (owner, read, written): (String, _, _) = (answer.get(0)?, tokens(1)?, tokens(2)?);
        usage.input += read;
        usage.output += written;
        if read + written > 0 && session.is_none_or(|session| session == owner) {
            usage.context = read + written;
        }
    }
    Ok(usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(schema: &str) -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("data/opencode")).unwrap();
        let db = Connection::open(dir.path().join("data/opencode/opencode.db")).unwrap();
        db.execute_batch(schema).unwrap();
        (dir, db)
    }

    #[test]
    fn every_session_counts_and_the_last_exchange_gives_the_context() {
        let (dir, db) = database(
            "create table session_message (session_id text, type text, time_created integer, data text)",
        );
        let tokens = |read, cached, written| {
            format!(
                r#"{{"tokens": {{"input": {read}, "output": {written}, "reasoning": 0, "cache": {{"read": {cached}}}}}}}"#
            )
        };
        let answers = [
            ("s1", tokens(500, 6000, 100)),
            ("s1", tokens(300, 13000, 200)),
            ("side", tokens(900, 0, 50)),
            ("s1", "{}".into()),
        ];
        for (at, (session, data)) in answers.iter().enumerate() {
            let at = i64::try_from(at).unwrap();
            db.execute(
                "insert into session_message values (?, 'assistant', ?, ?)",
                (session, at, data),
            )
            .unwrap();
        }
        assert_eq!(
            read(dir.path(), Some("s1")),
            Some(Usage {
                input: 20700,
                output: 350,
                context: 13500
            })
        );
        assert_eq!(read(dir.path(), None).unwrap().context, 950);
        assert_eq!(read(dir.path(), Some("unknown")).unwrap().context, 0);
    }

    #[test]
    fn no_figure_from_a_database_it_does_not_know() {
        assert!(read(database("create table other (x)").0.path(), None).is_none());
        assert!(read(Path::new("/nowhere"), None).is_none());
    }
}
