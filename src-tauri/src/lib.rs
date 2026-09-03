pub mod commands;
pub mod db;
pub mod engines;
pub mod models;
pub mod utils;

use db::{init_db, run_migrations};
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub fn run() {
    // 1. Initialize SQLite Database and run initial migrations
    let conn = init_db().expect("Failed to initialize CodeVault SQLite database");
    run_migrations(&conn).expect("Failed to run database migrations");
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
            #[cfg(debug_assertions)]
            {
                if let Some(window) = app.get_webview_window("main") {
                    // Window ready in debug mode
                    let _ = window.show();
                }
            }

            engines::scheduler::start_scheduler(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Error while running CodeVault application");
}
