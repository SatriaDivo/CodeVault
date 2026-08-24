use crate::db::connection::{DbState, init_db, get_db_path};
use crate::db::queries::{get_scan_roots as query_scan_roots, upsert_scan_root};
use crate::engines::scanner::worker::ScanWorker;
use crate::models::ScanRoot;
use chrono::Utc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::{command, AppHandle, State};
use ulid::Ulid;

#[command]
pub async fn start_scan(
    app: AppHandle,
    root_path: String,
    force_full: Option<bool>,
) -> Result<(), String> {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let is_force = force_full.unwrap_or(false);

    // Spawn scan in a separate thread with its OWN DB connection.
    // This way, the shared DB connection stays available for UI queries
    // and the app never freezes.
    std::thread::spawn(move || {
        let db_path = get_db_path();
        let conn = match rusqlite::Connection::open(&db_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Scan thread failed to open DB: {}", e);
                return;
            }
        };
        // Apply same pragmas as main connection
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 10000;"
        );
        let _ = ScanWorker::run_scan(Some(app), &conn, &root_path, is_force, cancel_flag);
    });

    Ok(())
}

#[command]
pub fn get_scan_roots(state: State<'_, DbState>) -> Result<Vec<ScanRoot>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_scan_roots(&conn).map_err(|e| e.to_string())
}

#[command]
pub fn add_scan_root(state: State<'_, DbState>, path: String, label: Option<String>) -> Result<ScanRoot, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let now = Utc::now().timestamp();
    let root = ScanRoot {
        id: Ulid::new().to_string(),
        path,
        label,
        last_scan_started_at: None,
        last_scan_finished_at: None,
        total_projects_found: 0,
        created_at: now,
    };
    upsert_scan_root(&conn, &root).map_err(|e| e.to_string())?;
    Ok(root)
}

#[command]
pub fn get_system_drives() -> Result<Vec<String>, String> {
    let mut drives = Vec::new();
    #[cfg(windows)]
    {
        for i in b'A'..=b'Z' {
            let path = format!("{}:\\", i as char);
            if std::path::Path::new(&path).exists() {
                drives.push(path);
            }
        }
    }
    #[cfg(not(windows))]
    {
        drives.push("/".to_string());
    }
    Ok(drives)
}
