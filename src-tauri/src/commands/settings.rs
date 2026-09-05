use crate::db::connection::DbState;
use crate::db::queries::{get_settings as query_settings, set_setting as query_set_setting};
use std::collections::HashMap;
use tauri::{command, State};

#[command]
pub async fn get_settings(state: State<'_, DbState>) -> Result<HashMap<String, String>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_settings(&conn).map_err(|e| e.to_string())
}

/// P1/F-703: restrict `set_setting` to a known key allowlist. The frontend
/// must not be able to inject arbitrary settings — `archive_destination` in
/// particular is a path that could later be consumed by the archive engine
/// (Phase 6 deferred this), so the boundary is enforced here preemptively.
#[command]
pub async fn set_setting(state: State<'_, DbState>, key: String, value: String) -> Result<(), String> {
    const ALLOWED_KEYS: &[&str] = &[
        "archive_destination",
        "scanner_threads",
        "auto_scan_interval",
        "auto_recompute_scores",
        "last_auto_scan_at",
    ];
    if !ALLOWED_KEYS.contains(&key.as_str()) {
        return Err(format!("Setting '{}' is not user-settable", key));
    }
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_set_setting(&conn, &key, &value).map_err(|e| e.to_string())
}
