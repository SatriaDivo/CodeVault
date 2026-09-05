use crate::db::connection::DbState;
use crate::db::queries;
use crate::models::StorageAnalytics;
use tauri::State;

#[tauri::command]
pub async fn get_storage_analytics(state: State<'_, DbState>) -> Result<StorageAnalytics, String> {
    // P1/F-702: do not panic on poisoned mutex. Surface as a recoverable error
    // so the frontend can retry instead of killing the IPC channel.
    let conn = state
        .lock()
        .map_err(|e| format!("DB lock poisoned: {}", e))?;
    queries::get_storage_analytics(&conn).map_err(|e| e.to_string())
}
