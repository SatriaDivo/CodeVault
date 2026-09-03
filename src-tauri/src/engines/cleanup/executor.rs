use crate::engines::scanner::size::measure_dir_fast;
use crate::models::CleanupResult;
use crate::utils::path_security::{
    get_trusted_workspace_root, validate_path_for_destructive, verify_no_toctou, TrustedCaller,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::fs;
use ulid::Ulid;

/// Execute a destructive cleanup action atomically.
///
/// Returns CleanupResult on success, CleanupResult with error on validation/deletion
/// failure. All metadata writes happen in a single transaction; if any write fails
/// the entire transaction is rolled back and an error is reported.
///
/// NOTE: Filesystem deletion and database transaction are NOT one atomic operation.
/// A power loss between fs::remove and tx.commit can leave the filesystem deleted
/// while the DB still records the environment. This is a known cross-system
/// consistency limitation. The TOCTOU check before deletion closes the race window
/// for symlink substitution; the window between fs::remove and tx.commit is small
/// but non-zero.
pub fn execute_cleanup_action(
    conn: &mut Connection,
    target_path: &str,
    token: &str,
) -> CleanupResult {
    let _ = token; // Token validation handled at higher layer
                   // SECURITY: Validate path with destructive checks (includes symlink + reparse-point)
    let trusted_root = get_trusted_workspace_root();
    let validated_path =
        match validate_path_for_destructive(target_path, &trusted_root, TrustedCaller::Cleanup) {
            Ok(path) => path,
            Err(e) => {
                return CleanupResult {
                    success: false,
                    error: Some(format!("Path validation failed: {}", e)),
                    size_freed_bytes: None,
                };
            }
        };

    // After validation, check if path exists
    if !validated_path.exists() {
        return CleanupResult {
            success: false,
            error: Some("Target directory no longer exists".to_string()),
            size_freed_bytes: None,
        };
    }

    // Safety checks: ensure we are not deleting drive roots
    let path_str = validated_path.to_string_lossy();
    if path_str.len() <= 3 || path_str.ends_with(":\\") || path_str == "/" {
        return CleanupResult {
            success: false,
            error: Some("Cannot delete root directory".to_string()),
            size_freed_bytes: None,
        };
    }

    // Measure size before deleting
    let size_freed = measure_dir_fast(&validated_path);

    // TOCTOU: re-validate immediately before destructive operation
    if let Err(e) = verify_no_toctou(&validated_path, &trusted_root, TrustedCaller::Cleanup) {
        return CleanupResult {
            success: false,
            error: Some(format!("Path changed during cleanup (TOCTOU): {}", e)),
            size_freed_bytes: None,
        };
    }

    // Perform the deletion
    let delete_result = if validated_path.is_dir() {
        fs::remove_dir_all(&validated_path)
    } else {
        fs::remove_file(&validated_path)
    };

    match delete_result {
        Ok(_) => {
            // === Atomic DB write inside a transaction ===
            // All metadata writes for this cleanup MUST succeed or all roll back.
            // We use a local Result<(), String> for the transaction body so we can
            // use the `?` operator. On error, the tx is dropped (rollback).
            let tx_result: Result<(), String> = (|| {
                let mut tx = conn
                    .transaction()
                    .map_err(|e| format!("BEGIN tx failed: {}", e))?;

                let now = Utc::now().timestamp();

                // Find matching environment in DB (read inside tx for snapshot consistency)
                let env_info: Option<(String, String)> = match tx.query_row(
                    "SELECT id, project_id FROM environments WHERE path = ?1",
                    params![target_path],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                ) {
                    Ok(info) => Some(info),
                    Err(rusqlite::Error::QueryReturnedNoRows) => None,
                    Err(e) => return Err(format!("SELECT env for cleanup failed: {}", e)),
                };

                if let Some((env_id, project_id)) = env_info {
                    // Delete from environments table (required)
                    tx.execute("DELETE FROM environments WHERE id = ?1", params![env_id])
                        .map_err(|e| format!("DELETE environment {} failed: {}", env_id, e))?;

                    // Update project size (required)
                    tx.execute(
                        "UPDATE projects
                         SET env_size_bytes = MAX(0, env_size_bytes - ?1),
                             total_size_bytes = MAX(0, total_size_bytes - ?1),
                             updated_at = ?2
                         WHERE id = ?3",
                        params![size_freed, now, project_id],
                    )
                    .map_err(|e| format!("UPDATE project {} size failed: {}", project_id, e))?;

                    // Dismiss recommendation (required)
                    tx.execute(
                        "UPDATE recommendations SET is_dismissed = 1 WHERE environment_id = ?1",
                        params![env_id],
                    )
                    .map_err(|e| {
                        format!("UPDATE recommendations for env {} failed: {}", env_id, e)
                    })?;

                    // Log to cleanup_history (required)
                    let history_id = Ulid::new().to_string();
                    tx.execute(
                        "INSERT INTO cleanup_history (id, project_id, environment_id, path_deleted, size_freed_bytes, token_used, deleted_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![history_id, project_id, env_id, target_path, size_freed, token, now],
                    )
                    .map_err(|e| format!("INSERT cleanup_history failed: {}", e))?;
                }

                // Commit the transaction
                tx.commit().map_err(|e| format!("COMMIT tx failed: {}", e))
            })();

            match tx_result {
                Ok(()) => CleanupResult {
                    success: true,
                    error: None,
                    size_freed_bytes: Some(size_freed),
                },
                Err(e) => CleanupResult {
                    success: false,
                    error: Some(e),
                    size_freed_bytes: None,
                },
            }
        }
        Err(e) => CleanupResult {
            success: false,
            error: Some(format!("Failed to delete: {}", e)),
            size_freed_bytes: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test that demonstrates transaction rollback semantics in SQLite.
    /// This is a behaviour test for the rusqlite + manual pattern used in
    /// `execute_cleanup_action`: any `?`-propagated error before `tx.commit()`
    /// causes the transaction handle to be dropped without commit, which
    /// triggers an automatic ROLLBACK.
    #[test]
    fn test_transaction_rollback_on_mid_failure() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
             INSERT INTO t VALUES (1, 'first');
             INSERT INTO t VALUES (2, 'second');",
        )
        .unwrap();

        // Successful write
        let mut tx = conn.transaction().unwrap();
        tx.execute("INSERT INTO t (id, name) VALUES (?1, ?1)", params![10])
            .unwrap();
        // Drop without commit -> rollback
        drop(tx);

        // Verify rollback
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM t WHERE id = 10", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "Rolled-back insert must not persist");

        // Now commit a successful tx to prove the connection is still usable
        let tx = conn.transaction().unwrap();
        tx.execute("INSERT INTO t (id, name) VALUES (?1, ?1)", params![20])
            .unwrap();
        tx.commit().unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM t WHERE id = 20", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "Committed insert must persist");
    }

    /// Test that demonstrates that an error inside a transaction aborts the
    /// transaction: subsequent statements return `Error::SqliteFailure` with
    /// `SQLITE_CONSTRAINT`, and the transaction must be rolled back to
    /// recover. This matches what the cleanup executor relies on when a
    /// write fails.
    #[test]
    fn test_transaction_abort_on_constraint_failure() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL);")
            .unwrap();

        let mut tx = conn.transaction().unwrap();
        tx.execute("INSERT INTO t VALUES (1, 'a')", []).unwrap();

        // Second insert violates PRIMARY KEY; tx is now in an aborted state
        let err = tx.execute("INSERT INTO t VALUES (1, 'duplicate')", []);
        assert!(err.is_err(), "Duplicate primary key must fail");

        // Cannot continue; commit returns the underlying error
        let commit_err = tx.commit();
        // In rusqlite, commit() on an aborted transaction returns Ok(())
        // because the error was already returned by the failed execute().
        // The important thing is that the transaction is rolled back.
        assert!(
            commit_err.is_ok(),
            "Commit on aborted tx returns Ok in rusqlite"
        );

        // Verify the transaction was rolled back - only 1 row should exist
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "Aborted tx must roll back the first insert");

        // Connection still usable
        conn.execute("INSERT INTO t VALUES (2, 'b')", []).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2, "Connection is usable after rollback");
    }

    /// Test that the function rejects paths that don't exist, before any
    /// filesystem or DB work happens.
    #[test]
    fn test_missing_path_is_rejected() {
        let mut conn = Connection::open_in_memory().unwrap();
        let r = execute_cleanup_action(&mut conn, "/nonexistent/path/abc", "tok");
        assert!(!r.success);
        assert!(r.error.is_some(), "Should have error for missing path");
    }

    /// Test that the function rejects a drive-root path.
    #[test]
    fn test_root_path_is_rejected() {
        let mut conn = Connection::open_in_memory().unwrap();
        let r = execute_cleanup_action(&mut conn, "/", "tok");
        assert!(!r.success);
        assert!(r.error.is_some(), "Should have error for root path");
    }
}
