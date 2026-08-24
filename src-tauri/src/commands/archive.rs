use crate::db::connection::DbState;
use crate::db::queries::get_archives as query_archives;
use crate::engines::archive::{create_project_archive, restore_archived_project};
use crate::engines::cleanup::validate_and_consume_token;
use crate::models::{ArchiveRecord, ArchiveResult, RestoreOutcome};
use tauri::{command, AppHandle, Emitter, State};

#[command]
pub fn create_archive(
    app: AppHandle,
    state: State<'_, DbState>,
    token: String,
    project_id: String,
) -> Result<ArchiveResult, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // Validate confirmation token
    let target_path = match validate_and_consume_token(&conn, &token, "archive_project").map_err(|e| e.to_string())? {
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

    let result = create_project_archive(&conn, &project_id);
    if result.success {
        let _ = app.emit("archive:complete", serde_json::json!({
            "project_id": project_id,
            "archive_path": result.archive_path,
            "archive_size_bytes": result.archive_size_bytes,
        }));
    }

    Ok(result)
}

#[command]
pub fn get_archives(state: State<'_, DbState>) -> Result<Vec<ArchiveRecord>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_archives(&conn).map_err(|e| e.to_string())
}

#[command]
pub fn restore_project(
    app: AppHandle,
    state: State<'_, DbState>,
    token: String,
    archive_id: String,
    destination_path: String,
) -> Result<RestoreOutcome, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // Validate restore token
    let _ = match validate_and_consume_token(&conn, &token, "restore_project").map_err(|e| e.to_string())? {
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

    let outcome = restore_archived_project(&conn, &archive_id, &destination_path);
    let _ = app.emit("restore:complete", serde_json::json!(&outcome));
    Ok(outcome)
}
