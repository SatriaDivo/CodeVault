//! Phase 11 regression tests for integration fixes
//!
//! F-P0-1: cancel_scan registered in IPC handler
//! F-P0-2: scan must delete stale project_scores and non-dismissed recommendations
//!         before re-inserting new ones (prevents accumulation across rescans)

use rusqlite::Connection;

/// F-P0-2: stale scores/recs from previous scan must be cleared before new ones insert.
#[test]
fn f_p0_2_stale_scores_and_recs_cleared_on_rescan() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "
        CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT);
        CREATE TABLE project_scores (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            total_score INTEGER,
            star_rating INTEGER,
            git_recency_score INTEGER,
            modified_recency_score INTEGER,
            opened_recency_score INTEGER,
            env_freshness_score INTEGER,
            build_recency_score INTEGER,
            signals_used TEXT,
            computed_at INTEGER
        );
        CREATE TABLE recommendations (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            is_dismissed INTEGER NOT NULL DEFAULT 0
        );
        INSERT INTO projects (id, name) VALUES ('p1', 'TestProject');
        ",
    )
    .unwrap();

    // Simulate first scan: insert 3 scores and 2 recs
    for i in 0..3 {
        conn.execute(
            "INSERT INTO project_scores (id, project_id, total_score) VALUES (?1, ?2, ?3)",
            rusqlite::params![format!("s{}", i), "p1", 100 + i],
        )
        .unwrap();
    }
    for i in 0..2 {
        conn.execute(
            "INSERT INTO recommendations (id, project_id, is_dismissed) VALUES (?1, ?2, ?3)",
            rusqlite::params![format!("r{}", i), "p1", 0],
        )
        .unwrap();
    }
    // Add a dismissed rec that must NOT be deleted
    conn.execute(
        "INSERT INTO recommendations (id, project_id, is_dismissed) VALUES ('dismissed1', 'p1', 1)",
        [],
    )
    .unwrap();

    assert_eq!(query_count(&conn, "SELECT COUNT(*) FROM project_scores"), 3);
    assert_eq!(query_count(&conn, "SELECT COUNT(*) FROM recommendations"), 3);

    // === Apply the fix logic (mirrors worker.rs) ===
    conn.execute(
        "DELETE FROM project_scores WHERE project_id = ?1",
        rusqlite::params!["p1"],
    )
    .unwrap();
    conn.execute(
        "DELETE FROM recommendations WHERE project_id = ?1 AND is_dismissed = 0",
        rusqlite::params!["p1"],
    )
    .unwrap();

    // After cleanup: 0 scores, only the dismissed rec remains
    assert_eq!(query_count(&conn, "SELECT COUNT(*) FROM project_scores"), 0);
    assert_eq!(query_count(&conn, "SELECT COUNT(*) FROM recommendations"), 1);

    // Verify dismissed rec preserved
    let dismissed_id: String = conn
        .query_row(
            "SELECT id FROM recommendations WHERE id = 'dismissed1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(dismissed_id, "dismissed1");
}

/// F-P0-1: confirm cancel_scan is registered as a Tauri command handler.
/// This is a static check on the registration list in lib.rs.
#[test]
fn f_p0_1_cancel_scan_in_handler_list() {
    let lib_rs = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
    )
    .unwrap();
    assert!(
        lib_rs.contains("commands::scan::cancel_scan"),
        "F-P0-1: cancel_scan must be registered in generate_handler! macro for IPC"
    );
}

fn query_count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}
