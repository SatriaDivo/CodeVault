use crate::db::connection::{get_db_path, DbState};
use crate::db::queries::get_archives as query_archives;
use crate::engines::archive::{create_project_archive, restore_archived_project};
use crate::engines::cleanup::validate_and_consume_token;
use crate::models::{ArchiveRecord, ArchiveResult, RestoreOutcome};
use rusqlite::params;
use tauri::{command, AppHandle, Emitter, State};

#[command]
pub async fn create_archive(
    app: AppHandle,
    state: State<'_, DbState>,
    token: String,
    project_id: String,
) -> Result<ArchiveResult, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // Validate confirmation token
    let target_path = match validate_and_consume_token(&conn, &token, "archive_project")
        .map_err(|e| e.to_string())?
    {
        Some(p) => p,
        None => {
            return Ok(ArchiveResult {
                success: false,
                error: Some("Invalid or expired confirmation token".to_string()),
                archive_path: None,
                archive_size_bytes: None,
            })
        }
    };

    // F-901 (P1 fix): token's target_path must match the project's path.
    // Without this, an attacker could create a token for project A but pass
    // project_id=project_B to archive a different (or unauthorized) project.
    let project_path: Option<String> = conn
        .query_row(
            "SELECT path FROM projects WHERE id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .ok();

    match project_path {
        Some(p) if p == target_path => {}
        Some(_) => {
            return Ok(ArchiveResult {
                success: false,
                error: Some("Token not authorized for this project".to_string()),
                archive_path: None,
                archive_size_bytes: None,
            });
        }
        None => {
            return Ok(ArchiveResult {
                success: false,
                error: Some(format!("Project {} not found", project_id)),
                archive_path: None,
                archive_size_bytes: None,
            });
        }
    };

    // F-708: drop the DbState mutex BEFORE running the long archive operation.
    // The engine opens its own connection (dedicated) to avoid blocking other
    // Tauri commands on the shared Mutex. The token has already been consumed,
    // so the contract (one-shot token) is preserved.
    #[allow(clippy::drop_non_drop)]
    drop(conn);
    #[allow(clippy::drop_non_drop)]
    drop(state);

    let result = create_project_archive_with_dedicated_conn(&project_id, &target_path)?;
    if result.success {
        let _ = app.emit(
            "archive:complete",
            serde_json::json!({
                "project_id": project_id,
                "archive_path": result.archive_path,
                "archive_size_bytes": result.archive_size_bytes,
            }),
        );
    }

    Ok(result)
}

/// P2/F-708: open a dedicated DB connection for the archive operation. This
/// keeps the shared Tauri DbState Mutex free for other commands while the
/// (potentially long) archive runs. Mirrors the scan worker pattern.
fn create_project_archive_with_dedicated_conn(
    project_id: &str,
    target_path: &str,
) -> Result<ArchiveResult, String> {
    let db_path = get_db_path();
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("DB open failed for archive: {}", e))?;
    let _ = conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 10000;",
    );

    // Note: target_path is included for parity but the engine resolves the
    // project via the DB row (project_id) and re-validates the path itself.
    let _ = target_path;
    Ok(create_project_archive(&conn, project_id))
}

#[command]
pub async fn get_archives(state: State<'_, DbState>) -> Result<Vec<ArchiveRecord>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_archives(&conn).map_err(|e| e.to_string())
}

#[command]
pub async fn restore_project(
    app: AppHandle,
    state: State<'_, DbState>,
    token: String,
    archive_id: String,
    destination_path: String,
) -> Result<RestoreOutcome, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // Validate restore token
    let token_destination = match validate_and_consume_token(&conn, &token, "restore_project")
        .map_err(|e| e.to_string())?
    {
        Some(p) => p,
        None => {
            return Ok(RestoreOutcome {
                archive_id,
                outcome: "failed".to_string(),
                warnings: vec![],
                error_message: Some("Invalid or expired confirmation token".to_string()),
            })
        }
    };

    // F-901 (P1 fix): token's target_path must match the destination_path argument.
    // Without this, an attacker could create a token for restoring to path A but pass
    // destination_path=path_B to restore to an unauthorized location.
    if destination_path != token_destination {
        return Ok(RestoreOutcome {
            archive_id,
            outcome: "failed".to_string(),
            warnings: vec![],
            error_message: Some("Token not authorized for this destination".to_string()),
        });
    }

    // F-709: release the shared mutex before the long-running restore.
    // Restore can take minutes (pnpm install etc.).
    #[allow(clippy::drop_non_drop)]
    drop(conn);
    #[allow(clippy::drop_non_drop)]
    drop(state);

    let outcome = restore_with_dedicated_conn(&archive_id, &destination_path)?;
    let _ = app.emit("restore:complete", serde_json::json!(&outcome));
    Ok(outcome)
}

/// P2/F-709: dedicated connection for restore. Same rationale as archive.
fn restore_with_dedicated_conn(
    archive_id: &str,
    destination_path: &str,
) -> Result<RestoreOutcome, String> {
    let db_path = get_db_path();
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("DB open failed for restore: {}", e))?;
    let _ = conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 10000;",
    );

    Ok(restore_archived_project(
        &conn,
        archive_id,
        destination_path,
    ))
}
