use crate::db::connection::{get_db_path, DbState};
use crate::db::queries::{get_scan_roots as query_scan_roots, upsert_scan_root};
use crate::engines::scanner::registry::{global as registry, ScanHandle, ScanId};
use crate::engines::scanner::worker::ScanWorker;
use crate::models::ScanRoot;
use crate::utils::path_security::{get_trusted_workspace_root, validate_path, TrustedCaller};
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
) -> Result<String, String> {
    // SECURITY: Validate path is within trusted workspace BEFORE acquiring a
    // concurrency slot. We don't want to leak slot accounting on invalid input.
    let trusted_root = get_trusted_workspace_root();
    validate_path(&root_path, &trusted_root, TrustedCaller::Scan)
        .map_err(|e| format!("Scan root validation failed: {}", e))?;

    let reg = registry();
    let permit = reg
        .try_acquire()
        .map_err(|_| "Scan limit reached. Cancel an existing scan or wait for one to finish.")?;
    let id = reg.next_id();
    let cancel = Arc::new(AtomicBool::new(false));
    let is_force = force_full.unwrap_or(false);

    // The worker closure owns the semaphore permit: dropping it returns the
    // permit to the registry exactly when the worker exits (success, error,
    // panic — anything that causes the closure to return).
    let jh = std::thread::spawn({
        let app = app.clone();
        let cancel = cancel.clone();
        let id_for_finish = id.clone();
        let _permit_for_lifetime = permit;
        move || {
            // Catching panics keeps the registry bookkeeping consistent and
            // ensures the panic is logged instead of silently killing the
            // worker thread.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let db_path = get_db_path();
                let conn = match rusqlite::Connection::open(&db_path) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("Scan thread failed to open DB: {}", e);
                        return Err(format!("DB open failed: {}", e));
                    }
                };
                let _ = conn.execute_batch(
                    "PRAGMA journal_mode = WAL;
                     PRAGMA synchronous = NORMAL;
                     PRAGMA foreign_keys = ON;
                     PRAGMA busy_timeout = 10000;",
                );
                ScanWorker::run_scan(Some(app), &conn, &root_path, is_force, cancel)
            }));
            if let Err(panic_payload) = result {
                eprintln!(
                    "scan worker {} panicked: {:?}",
                    id_for_finish.0, panic_payload
                );
            }
            registry().finish(&id_for_finish);
        }
    });

    reg.register(ScanHandle {
        id: id.clone(),
        cancel: cancel.clone(),
        join: Some(jh),
    });

    Ok(id.0)
}

#[command]
pub fn cancel_scan(scan_id: String) -> Result<bool, String> {
    let id = ScanId(scan_id);
    Ok(registry().cancel(&id))
}

#[command]
pub fn get_scan_roots(state: State<'_, DbState>) -> Result<Vec<ScanRoot>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_scan_roots(&conn).map_err(|e| e.to_string())
}

#[command]
pub fn add_scan_root(
    state: State<'_, DbState>,
    path: String,
    label: Option<String>,
) -> Result<ScanRoot, String> {
    // SECURITY: Validate path is within trusted workspace before storing
    // allow_absolute=true because users select paths via OS folder picker (returns absolute)
    // But the canonicalized absolute path must still be within the trusted workspace
    let trusted_root = get_trusted_workspace_root();
    validate_path(&path, &trusted_root, TrustedCaller::AddScanRoot)
        .map_err(|e| format!("Scan root path validation failed: {}\nPath must be inside your CodeVault Projects directory.", e))?;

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
