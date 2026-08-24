use crate::db::connection::DbState;
use crate::db::queries;
use crate::models::StorageAnalytics;
use tauri::State;

#[tauri::command]
pub fn get_storage_analytics(state: State<'_, DbState>) -> Result<StorageAnalytics, String> {
    let conn = state.lock().unwrap();
    queries::get_storage_analytics(&conn).map_err(|e| e.to_string())
}
