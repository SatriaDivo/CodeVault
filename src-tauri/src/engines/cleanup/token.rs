use chrono::Utc;
use rusqlite::{params, Connection, Result};
use sha2::{Digest, Sha256};
use ulid::Ulid;

pub fn generate_token(conn: &Connection, action_type: &str, target_path: &str) -> Result<String> {
    let raw_token = format!(
        "{}-{}-{}",
        Ulid::new(),
        action_type,
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    );
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    let token = format!("{:x}", hasher.finalize());

    let now = Utc::now().timestamp();
    let expires_at = now + 300; // 5 minutes TTL

    conn.execute(
        "INSERT INTO confirmation_tokens (token, action_type, target_path, created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![token, action_type, target_path, now, expires_at],
    )?;

    Ok(token)
}

/// Atomically validate and consume a confirmation token in a single SQL statement.
///
/// Security: P0-A fix — the previous implementation did SELECT then UPDATE
/// in two separate statements, which allowed a double-spend race when two
/// threads (e.g., archive command after dropping the shared DbState mutex
/// to open a dedicated connection) consumed the same token concurrently.
/// This implementation uses a single atomic UPDATE...WHERE that guarantees
/// only one caller can mark the token consumed.
pub fn validate_and_consume_token(
    conn: &Connection,
    token: &str,
    expected_action: &str,
) -> Result<Option<String>> {
    let now = Utc::now().timestamp();

    // Single atomic UPDATE: only set consumed_at if it is currently NULL,
    // the token is not expired, and the action_type matches.
    let updated = conn.execute(
        "UPDATE confirmation_tokens
         SET consumed_at = ?1
         WHERE token = ?2
           AND consumed_at IS NULL
           AND expires_at > ?1
           AND action_type = ?3",
        params![now, token, expected_action],
    )?;

    if updated == 0 {
        return Ok(None);
    }

    // Re-read the target_path after successful consumption.
    // F-R4: guard the SELECT with expires_at > ?1 so the expiry
    // contract is preserved even if wall-clock time crosses the
    // 5-minute boundary between the UPDATE and the SELECT.
    let path: String = conn.query_row(
        "SELECT target_path FROM confirmation_tokens WHERE token = ?1 AND expires_at > ?2",
        params![token, now],
        |row| row.get(0),
    )?;

    Ok(Some(path))
}
