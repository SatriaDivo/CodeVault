use crate::db::connection::{get_db_path, DbState};
use crate::db::queries::{get_scan_roots as query_scan_roots, seed_scan_root, upsert_scan_root};
use crate::engines::scanner::registry::{global as registry, ScanHandle, ScanId};
use crate::engines::scanner::worker::ScanWorker;
use crate::models::ScanRoot;
use crate::utils::path_security::validate_scan_target;
use chrono::Utc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::{command, AppHandle, State};
use ulid::Ulid;

pub fn detect_system_drives() -> Vec<String> {
    let mut drives = Vec::new();
    #[cfg(windows)]
    {
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
        }
        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26 {
            if (mask & (1 << i)) != 0 {
                let letter = (b'A' + i as u8) as char;
                let root: Vec<u16> = format!("{}:\\\0", letter).encode_utf16().collect();
                let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
                // 2 = DRIVE_REMOVABLE, 3 = DRIVE_FIXED, 4 = DRIVE_REMOTE, 6 = DRIVE_RAMDISK
                if drive_type == 2 || drive_type == 3 || drive_type == 4 || drive_type == 6 {
                    drives.push(format!("{}:\\", letter));
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        drives.push("/".to_string());
    }
    drives
}

#[command]
pub async fn start_scan(
    app: AppHandle,
    root_path: String,
    force_full: Option<bool>,
) -> Result<String, String> {
    let validated = validate_scan_target(&root_path)?;
    let canonical_root = validated.to_string_lossy().to_string();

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
        let scan_path = canonical_root.clone();
        move || {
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
                ScanWorker::run_scan(Some(app), &conn, &scan_path, is_force, cancel)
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
pub async fn get_scan_roots(state: State<'_, DbState>) -> Result<Vec<ScanRoot>, String> {
    let drives = detect_system_drives();
    let conn = state.lock().map_err(|e| e.to_string())?;
    let now = Utc::now().timestamp();
    for drive in &drives {
        let drive_label = format!("Local Disk ({})", drive.trim_end_matches('\\'));
        let root = ScanRoot {
            id: Ulid::new().to_string(),
            path: drive.clone(),
            label: Some(drive_label),
            last_scan_started_at: None,
            last_scan_finished_at: None,
            total_projects_found: 0,
            created_at: now,
        };
        let _ = seed_scan_root(&conn, &root);
    }
    query_scan_roots(&conn).map_err(|e| e.to_string())
}

#[command]
pub async fn add_scan_root(
    state: State<'_, DbState>,
    path: String,
    label: Option<String>,
) -> Result<ScanRoot, String> {
    let validated = validate_scan_target(&path)?;
    let clean_path = validated.to_string_lossy().to_string();

    let conn = state.lock().map_err(|e| e.to_string())?;
    let now = Utc::now().timestamp();
    let root = ScanRoot {
        id: Ulid::new().to_string(),
        path: clean_path,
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
pub async fn get_system_drives(state: State<'_, DbState>) -> Result<Vec<String>, String> {
    let drives = detect_system_drives();
    if let Ok(conn) = state.lock() {
        let now = Utc::now().timestamp();
        for drive in &drives {
            let drive_label = format!("Local Disk ({})", drive.trim_end_matches('\\'));
            let root = ScanRoot {
                id: Ulid::new().to_string(),
                path: drive.clone(),
                label: Some(drive_label),
                last_scan_started_at: None,
                last_scan_finished_at: None,
                total_projects_found: 0,
                created_at: now,
            };
            let _ = seed_scan_root(&conn, &root);
        }
    }
    Ok(drives)
}
