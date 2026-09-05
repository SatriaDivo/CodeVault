pub mod commands;
pub mod db;
pub mod engines;
pub mod models;
pub mod utils;

use db::{init_db, run_migrations};
use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Try to initialize the database with retries.
/// This handles the case where a previous crashed instance still holds a lock
/// on the DB file, or the WAL journal hasn't been fully checkpointed.
fn init_db_with_retry(max_retries: u32) -> rusqlite::Connection {
    let mut last_err = None;
    for attempt in 0..max_retries {
        match init_db() {
            Ok(conn) => {
                match run_migrations(&conn) {
                    Ok(()) => return conn,
                    Err(e) => {
                        eprintln!(
                            "[codevault] Migration failed (attempt {}/{}): {}",
                            attempt + 1,
                            max_retries,
                            e
                        );
                        last_err = Some(format!("Migration: {}", e));
                    }
                }
            }
            Err(e) => {
                eprintln!(
                    "[codevault] DB init failed (attempt {}/{}): {}",
                    attempt + 1,
                    max_retries,
                    e
                );
                last_err = Some(format!("Init: {}", e));
            }
        }
        if attempt + 1 < max_retries {
            let delay = std::time::Duration::from_millis(500 * (attempt as u64 + 1));
            eprintln!("[codevault] Retrying in {}ms...", delay.as_millis());
            std::thread::sleep(delay);
        }
    }
    panic!(
        "Failed to initialize CodeVault database after {} attempts. Last error: {}",
        max_retries,
        last_err.unwrap_or_else(|| "unknown".to_string())
    );
}

pub fn run() {
    // 1. Initialize SQLite Database with retry logic.
    //    Retries handle stale locks from previously crashed instances.
    let conn = init_db_with_retry(3);
    let db_state = Arc::new(Mutex::new(conn));

    // 2. Build Tauri application
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(db_state)
        .invoke_handler(tauri::generate_handler![
            commands::scan::start_scan,
            commands::scan::cancel_scan,
            commands::scan::get_scan_roots,
            commands::scan::add_scan_root,
            commands::scan::get_system_drives,
            commands::projects::get_projects,
            commands::projects::get_project_detail,
            commands::projects::get_dashboard_stats,
            commands::cleanup::get_recommendations,
            commands::cleanup::create_confirmation_token,
            commands::cleanup::execute_cleanup,
            commands::cleanup::get_cleanup_policies,
            commands::cleanup::add_cleanup_policy,
            commands::cleanup::delete_cleanup_policy,
            commands::archive::create_archive,
            commands::archive::get_archives,
            commands::archive::restore_project,
            commands::settings::get_settings,
            commands::settings::set_setting,
            commands::analytics::get_storage_analytics,
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
            }

            engines::scheduler::start_scheduler(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Error while running CodeVault application");
}
