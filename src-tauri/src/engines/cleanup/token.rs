use chrono::Utc;
use rusqlite::{params, Connection, Result};
use sha2::{Digest, Sha256};
use ulid::Ulid;

pub fn generate_token(
    conn: &Connection,
    action_type: &str,
    target_path: &str,
) -> Result<String> {
    let raw_token = format!("{}-{}-{}", Ulid::new(), action_type, Utc::now().timestamp_nanos_opt().unwrap_or(0));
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

pub fn validate_and_consume_token(
    conn: &Connection,
    token: &str,
    expected_action: &str,
) -> Result<Option<String>> {
    let now = Utc::now().timestamp();

    let mut stmt = conn.prepare(
        "SELECT target_path, expires_at, consumed_at, action_type 
         FROM confirmation_tokens WHERE token = ?1"
    )?;

    let token_data = stmt.query_row(params![token], |row| {
        let path: String = row.get(0)?;
        let expires_at: i64 = row.get(1)?;
        let consumed_at: Option<i64> = row.get(2)?;
        let action: String = row.get(3)?;
        Ok((path, expires_at, consumed_at, action))
    });

    match token_data {
        Ok((path, expires_at, consumed_at, action)) => {
            if consumed_at.is_some() {
                return Ok(None); // already used
            }
            if now > expires_at {
                return Ok(None); // expired
            }
            if action != expected_action {
                return Ok(None); // wrong action
            }

            // Mark as consumed
            conn.execute(
                "UPDATE confirmation_tokens SET consumed_at = ?1 WHERE token = ?2",
                params![now, token],
            )?;

            Ok(Some(path))
        }
        Err(_) => Ok(None),
    }
}
