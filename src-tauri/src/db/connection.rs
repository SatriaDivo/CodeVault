use rusqlite::{Connection, Result};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub type DbState = Arc<Mutex<Connection>>;

pub fn get_db_path() -> PathBuf {
    let mut dir = dirs_or_fallback();
    dir.push("com.codevault.app");
    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
    }
    dir.push("codevault.db");
    dir
}

fn dirs_or_fallback() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        PathBuf::from(appdata)
    } else if let Some(home) = std::env::var_os("USERPROFILE") {
        PathBuf::from(home).join(".config")
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

pub fn init_db() -> Result<Connection> {
    let db_path = get_db_path();
    let conn = Connection::open(db_path)?;

    // Configure SQLite for high concurrency & performance
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 10000;",
    )?;

    // Force WAL checkpoint to release stale locks from a previous crash.
    // TRUNCATE mode checkpoints all frames back into the main DB file and
    // then truncates the WAL file to zero bytes, which releases file locks.
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    Ok(conn)
}

/// In-memory DB with same pragmas as production.
/// Use in unit tests to avoid polluting the user's real SQLite file on every `cargo test`.
pub fn init_test_db() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(
        "PRAGMA journal_mode = MEMORY;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 10000;",
    )?;
    Ok(conn)
}
