use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use std::time::Duration;
use crate::db::connection::DbState;
use crate::db::queries;
use crate::engines::scanner::worker::ScanWorker;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn start_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            // Sleep for a base interval (e.g. 5 minutes) to check if we should scan
            tokio::time::sleep(Duration::from_secs(300)).await;
            
            let should_run = {
                let state = app.state::<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>>();
                let conn = state.lock().unwrap();
                    let settings = queries::get_settings(&conn).unwrap_or_default();
                    
                    let interval = settings.get("auto_scan_interval").map(|s| s.as_str()).unwrap_or("never");
                    if interval == "never" {
                        false
                    } else {
                        // For simplicity, if interval is not 'never', we check when the last scan was.
                        // "daily" -> 86400 secs, "weekly" -> 604800 secs
                        let interval_secs = match interval {
                            "daily" => 86400,
                            "weekly" => 604800,
                            _ => 86400,
                        };
                        
                        let last_scan = settings.get("last_auto_scan_at").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                        let now = chrono::Utc::now().timestamp();
                        now - last_scan >= interval_secs
                    }
            };

            if should_run {
                let state = app.state::<std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>>();
                let roots = {
                        let conn = state.lock().unwrap();
                        queries::get_scan_roots(&conn).unwrap_or_default()
                    };

                    let mut total_found = 0;
                    for root in roots {
                        let cancel_flag = Arc::new(AtomicBool::new(false));
                        let conn = state.lock().unwrap();
                        let _ = ScanWorker::run_scan(Some(app.clone()), &conn, &root.path, false, cancel_flag);
                        // Simplistic count
                        total_found += 1; // Just tracking successful roots for now
                    }

                    if total_found > 0 {
                        // Update last_auto_scan_at
                        let now = chrono::Utc::now().timestamp().to_string();
                        let conn = state.lock().unwrap();
                        let _ = queries::set_setting(&conn, "last_auto_scan_at", &now);
                        
                        let num_actions = crate::engines::cleanup::policy_evaluator::evaluate_policies(&conn).unwrap_or(0);

                        let _ = app.notification()
                            .builder()
                            .title("CodeVault")
                            .body(format!("Automatic workspace scan completed. Evaluated policies: {} actions.", num_actions))
                            .show();
                    }
            }
        }
    });
}
