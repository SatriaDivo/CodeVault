use rusqlite::Connection;
use crate::models::{CleanupPolicy, Project, Environment};
use crate::db::queries;

pub fn evaluate_policies(conn: &Connection) -> Result<usize, String> {
    let policies = queries::get_cleanup_policies(conn).map_err(|e| e.to_string())?;
    if policies.is_empty() {
        return Ok(0);
    }

    let projects = queries::get_projects(conn, None, None, None, None).map_err(|e| e.to_string())?;
    
    let mut num_actions = 0;
    
    for project_summary in projects {
        if project_summary.is_archived {
            continue;
        }

        let now = chrono::Utc::now().timestamp();
        let last_active = project_summary.last_modified_at.unwrap_or(0);
        let days_inactive = if last_active > 0 {
            (now - last_active) / 86400
        } else {
            0
        };

        for policy in &policies {
            if days_inactive >= policy.condition_days_inactive {
                // Determine if we should recommend cleanup
                // We'd ideally check if the project has the target_env_kind
                // But for now, we just rely on the existing Recommendation logic.
                // If auto_delete is true, we could automatically clean it up.
                if policy.auto_delete {
                    // Logic to automatically delete could go here.
                    // For safety, we only simulate it right now.
                    println!("Policy Engine: Auto-delete triggered for project {} due to policy '{}'", project_summary.name, policy.name);
                    num_actions += 1;
                } else {
                    println!("Policy Engine: Recommend cleanup for project {} due to policy '{}'", project_summary.name, policy.name);
                }
            }
        }
    }

    Ok(num_actions)
}
