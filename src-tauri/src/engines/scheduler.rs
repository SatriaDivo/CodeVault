use crate::db::connection::init_db;
use crate::db::queries;
use crate::engines::scanner::worker::ScanWorker;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn start_scheduler(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            // Sleep for a base interval (e.g. 5 minutes) to check if we should scan
            std::thread::sleep(Duration::from_secs(300));

            // Use a dedicated connection to prevent locking the main Tauri UI thread's Mutex
            let dedicated_conn = match init_db() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("[codevault] scheduler: failed to open DB: {}", e);
                    continue;
                }
            };

            let should_run = {
                let settings = queries::get_settings(&dedicated_conn).unwrap_or_default();

                let interval = settings
                    .get("auto_scan_interval")
                    .map(|s| s.as_str())
                    .unwrap_or("never");

                if interval == "never" {
                    false
                } else {
                    let interval_secs = match interval {
                        "daily" => 86400,
                        "weekly" => 604800,
                        _ => 86400,
                    };

                    let last_scan = settings
                        .get("last_auto_scan_at")
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or(0);
                    let now = chrono::Utc::now().timestamp();
                    now - last_scan >= interval_secs
                }
            };

            if should_run {
                let roots = queries::get_scan_roots(&dedicated_conn).unwrap_or_default();

                let mut total_found = 0;
                for root in roots {
                    let cancel_flag = Arc::new(AtomicBool::new(false));
                    let _ = ScanWorker::run_scan(
                        Some(app.clone()),
                        &dedicated_conn,
                        &root.path,
                        false,
                        cancel_flag,
                    );
                    total_found += 1;
                }

                if total_found > 0 {
                    let now = chrono::Utc::now().timestamp().to_string();
                    let _ = queries::set_setting(&dedicated_conn, "last_auto_scan_at", &now);

                    let num_actions = crate::engines::cleanup::policy_evaluator::evaluate_policies(
                        &dedicated_conn,
                    )
                    .unwrap_or(0);

                    // Dispatch notification to async runtime to prevent COM init crashes on raw threads
                    let app_clone = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = app_clone
                            .notification()
                            .builder()
                            .title("CodeVault")
                            .body(format!(
                                "Automatic workspace scan completed. Evaluated policies: {} actions.",
                                num_actions
                            ))
                            .show();
                    });
                }
            }
        }
    });
}
