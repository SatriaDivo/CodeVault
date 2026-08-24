use crate::db::connection::DbState;
use crate::db::queries::{get_settings as query_settings, set_setting as query_set_setting};
use std::collections::HashMap;
use tauri::{command, State};

#[command]
pub fn get_settings(state: State<'_, DbState>) -> Result<HashMap<String, String>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_settings(&conn).map_err(|e| e.to_string())
}

#[command]
pub fn set_setting(
    state: State<'_, DbState>,
    key: String,
    value: String,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_set_setting(&conn, &key, &value).map_err(|e| e.to_string())
}
