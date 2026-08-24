use crate::db::queries::get_projects;
use crate::engines::scanner::size::measure_dir_fast;
use crate::models::CleanupResult;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;
use ulid::Ulid;

pub fn execute_cleanup_action(conn: &Connection, target_path: &str, token: &str) -> CleanupResult {
    let path = Path::new(target_path);
    if !path.exists() {
        return CleanupResult {
            success: false,
            error: Some("Target directory no longer exists".to_string()),
            size_freed_bytes: None,
        };
    }

    // Safety checks: ensure we are not deleting drive roots or critical system folders
    let path_str = path.to_string_lossy();
    if path_str.len() <= 3 || path_str.ends_with(":\\") || path_str == "/" {
        return CleanupResult {
            success: false,
            error: Some("Cannot delete root directory".to_string()),
            size_freed_bytes: None,
        };
    }

    // Measure exact size before deleting
    let size_freed = measure_dir_fast(path);

    // Perform the deletion
    let delete_result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };

    match delete_result {
        Ok(_) => {
            let now = Utc::now().timestamp();

            // Find matching environment in DB
            let env_info: Option<(String, String)> = conn
                .query_row(
                    "SELECT id, project_id FROM environments WHERE path = ?1",
                    params![target_path],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .ok();

            if let Some((env_id, project_id)) = env_info {
                // Delete from environments table
                let _ = conn.execute("DELETE FROM environments WHERE id = ?1", params![env_id]);
                
                // Update project size
                let _ = conn.execute(
                    "UPDATE projects 
                     SET env_size_bytes = MAX(0, env_size_bytes - ?1),
                         total_size_bytes = MAX(0, total_size_bytes - ?1),
                         updated_at = ?2
                     WHERE id = ?3",
                    params![size_freed, now, project_id],
                );

                // Dismiss recommendation
                let _ = conn.execute(
                    "UPDATE recommendations SET is_dismissed = 1 WHERE environment_id = ?1",
                    params![env_id],
                );

                // Log to cleanup_history
                let history_id = Ulid::new().to_string();
                let _ = conn.execute(
                    "INSERT INTO cleanup_history (id, project_id, environment_id, path_deleted, size_freed_bytes, token_used, deleted_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![history_id, project_id, env_id, target_path, size_freed, token, now],
                );
            }

            CleanupResult {
                success: true,
                error: None,
                size_freed_bytes: Some(size_freed),
            }
        }
        Err(e) => CleanupResult {
            success: false,
            error: Some(format!("Failed to delete: {}", e)),
            size_freed_bytes: None,
        },
    }
}
