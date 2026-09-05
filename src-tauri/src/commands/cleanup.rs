use crate::db::connection::DbState;
use crate::db::queries::get_recommendations as query_recommendations;
use crate::engines::cleanup::{execute_cleanup_action, generate_token, validate_and_consume_token};
use crate::models::{CleanupResult, ConfirmationToken, Recommendation};
use crate::utils::path_security::{
    get_trusted_restore_root, get_trusted_workspace_root, validate_path, TrustedCaller,
};
use chrono::Utc;
use tauri::{command, AppHandle, Emitter, State};

#[command]
pub async fn get_recommendations(
    state: State<'_, DbState>,
    include_dismissed: Option<bool>,
) -> Result<Vec<Recommendation>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    query_recommendations(&conn, include_dismissed.unwrap_or(false)).map_err(|e| e.to_string())
}

/// P1/F-701: validate the target_path against the appropriate trusted root
/// before persisting the token. The downstream consumer re-validates
/// (defense in depth), but rejecting obviously-invalid input at the IPC
/// boundary prevents the confirmation_tokens table from accumulating
/// poisoned entries.
#[command]
pub async fn create_confirmation_token(
    state: State<'_, DbState>,
    action_type: String,
    target_path: String,
) -> Result<ConfirmationToken, String> {
    // Dispatch validation by action type.
    match action_type.as_str() {
        "delete_env" => {
            // Cleanup: target must be inside the trusted workspace.
            let trusted = get_trusted_workspace_root();
            validate_path(&target_path, &trusted, TrustedCaller::Cleanup)
                .map_err(|e| format!("Cleanup target validation failed: {}", e))?;
        }
        "archive_project" => {
            // Archive: target is a project path; must be inside workspace.
            let trusted = get_trusted_workspace_root();
            validate_path(&target_path, &trusted, TrustedCaller::ArchiveSource)
                .map_err(|e| format!("Archive target validation failed: {}", e))?;
        }
        "restore_project" => {
            // Restore: target is a destination path; must be inside restore root.
            let trusted = get_trusted_restore_root();
            validate_path(&target_path, &trusted, TrustedCaller::RestoreDestination)
                .map_err(|e| format!("Restore target validation failed: {}", e))?;
        }
        "add_policy" | "delete_policy" => {
            // Cleanup policy mutations are sensitive (F-R1): require a
            // token, but the target is the policy id (not a filesystem
            // path). Reject anything that looks like path traversal.
            if target_path.contains("..") || target_path.contains('\\') || target_path.contains('/') {
                return Err(format!("Policy target must be a policy id, not a path: {}", target_path));
            }
        }
        other => {
            return Err(format!("Unknown action type: {}", other));
        }
    }

    let conn = state.lock().map_err(|e| e.to_string())?;
    let token = generate_token(&conn, &action_type, &target_path).map_err(|e| e.to_string())?;
    let expires_at = Utc::now().timestamp() + 300;

    Ok(ConfirmationToken {
        token,
        action_type,
        target_path,
        target_hash: None,
        expires_at,
    })
}

#[command]
pub async fn execute_cleanup(
    app: AppHandle,
    state: State<'_, DbState>,
    token: String,
) -> Result<CleanupResult, String> {
    let mut conn = state.lock().map_err(|e| e.to_string())?;

    // Validate token first
    let target_path =
        match validate_and_consume_token(&conn, &token, "delete_env").map_err(|e| e.to_string())? {
            Some(path) => path,
            None => {
                return Ok(CleanupResult {
                    success: false,
                    error: Some("Invalid or expired confirmation token".to_string()),
                    size_freed_bytes: None,
                })
            }
        };

    let result = execute_cleanup_action(&mut conn, &target_path, &token);

    if result.success {
        let _ = app.emit(
            "cleanup:complete",
            serde_json::json!({
                "target_path": target_path,
                "size_freed_bytes": result.size_freed_bytes,
            }),
        );
    }

    Ok(result)
}

#[command]
pub async fn get_cleanup_policies(
    state: State<'_, DbState>,
) -> Result<Vec<crate::models::CleanupPolicy>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    crate::db::queries::get_cleanup_policies(&conn).map_err(|e| e.to_string())
}

#[command]
pub async fn add_cleanup_policy(
    state: State<'_, DbState>,
    token: Option<String>,
    name: String,
    condition_days_inactive: i64,
    target_env_kind: String,
    auto_delete: bool,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // F-R1: require a confirmation token for policy mutation if provided,
    // and ALWAYS require one if auto_delete is enabled (F-R3 prevent silent deletion).
    if auto_delete {
        let token = token.ok_or_else(|| "A confirmation token is required to create an auto-delete policy (F-R1/F-R3)".to_string())?;
        match validate_and_consume_token(&conn, &token, "add_policy").map_err(|e| e.to_string())? {
            Some(_) => {} // Token valid and consumed
            None => return Err("Invalid or expired confirmation token".into()),
        }
    } else if let Some(ref t) = token {
        match validate_and_consume_token(&conn, t, "add_policy").map_err(|e| e.to_string())? {
            Some(_) => {} // Token valid and consumed
            None => return Err("Invalid or expired confirmation token".into()),
        }
    }

    let policy = crate::models::CleanupPolicy {
        id: ulid::Ulid::new().to_string(),
        name,
        condition_days_inactive,
        target_env_kind,
        auto_delete,
        created_at: Utc::now().timestamp(),
    };
    crate::db::queries::add_cleanup_policy(&conn, &policy).map_err(|e| e.to_string())
}

#[command]
pub async fn delete_cleanup_policy(
    state: State<'_, DbState>,
    token: Option<String>,
    id: String,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    // F-R1: validate and consume delete_policy token if provided.
    if let Some(ref t) = token {
        match validate_and_consume_token(&conn, t, "delete_policy").map_err(|e| e.to_string())? {
            Some(target) => {
                // If the token carried a specific target id, enforce match
                if !target.is_empty() && target != id {
                    return Err(format!("Token was created for policy {}, not {}", target, id));
                }
            }
            None => return Err("Invalid or expired confirmation token".into()),
        }
    }

    crate::db::queries::delete_cleanup_policy(&conn, &id).map_err(|e| e.to_string())
}
