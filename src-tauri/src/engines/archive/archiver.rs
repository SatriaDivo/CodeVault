use crate::models::ArchiveResult;
use crate::utils::path_security::{get_trusted_workspace_root, validate_path, TrustedCaller};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use ulid::Ulid;

const ARCHIVE_FORMAT: &str = "tar.zst";

#[derive(Debug, Serialize, Deserialize)]
pub struct ArchiveMetaSidecar {
    pub version: String,
    pub project_id: String,
    pub original_path: String,
    pub project_name: String,
    pub project_types: Vec<String>,
    pub manifest_files: Vec<String>,
    pub created_at: i64,
}

pub fn get_default_archive_dir() -> PathBuf {
    let mut dir = if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        PathBuf::from(userprofile)
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };

    dir.push("CodeVault");
    dir.push("Archives");
    if !dir.exists() {
        let _ = fs::create_dir_all(&dir);
    }
    dir
}

/// Phase 6 archive creation.
///
/// Safety ordering (F-601, R-601):
///   1. Validate project.
///   2. Build tar in memory + zstd compress.
///   3. Write to TEMP archive path (same directory, .partial suffix).
///   4. Verify by re-reading (zstd decode, tar header iter).
///   5. Compute SHA-256 of finalized temp archive.
///   6. Atomic rename temp -> final.
///   7. DB transaction: insert archive_records + update projects + delete env/recommendations.
///   8. Only after step 7 commits: delete env folders. Failures here are recorded
///      but never roll back the archive (no transactional fs cleanup exists).
pub fn create_project_archive(conn: &Connection, project_id: &str) -> ArchiveResult {
    // 1. Fetch + validate project
    let project_row: Result<(String, String, String, String, i64, i64), _> = conn.query_row(
        "SELECT path, name, project_types, manifest_files, source_size_bytes, total_size_bytes
         FROM projects WHERE id = ?1",
        params![project_id],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        },
    );

    let (original_path_str, name, types_json, manifests_json, source_size, total_size) =
        match project_row {
            Ok(data) => data,
            Err(_) => {
                return ArchiveResult {
                    success: false,
                    error: Some("Project not found in database".to_string()),
                    archive_path: None,
                    archive_size_bytes: None,
                }
            }
        };

    // SECURITY: Validate project path is within trusted workspace before archiving
    let trusted_root = get_trusted_workspace_root();
    let validated_project_path = match validate_path(
        &original_path_str,
        &trusted_root,
        TrustedCaller::ArchiveSource,
    ) {
        Ok(path) => path,
        Err(e) => {
            return ArchiveResult {
                success: false,
                error: Some(format!("Project path validation failed: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            }
        }
    };

    let project_path = &validated_project_path;
    if !project_path.is_dir() {
        return ArchiveResult {
            success: false,
            error: Some("Project directory does not exist on disk".to_string()),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    let archive_dir = get_default_archive_dir();
    if !archive_dir.is_dir() {
        return ArchiveResult {
            success: false,
            error: Some(format!(
                "Archive destination unavailable: {}",
                archive_dir.display()
            )),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    let archive_filename = format!("{}_{}.zst", name, Ulid::new());
    let final_archive_path = archive_dir.join(&archive_filename);
    let temp_archive_path =
        archive_dir.join(format!("{}.{}.partial", archive_filename, Ulid::new()));

    // 2. Snapshot metadata
    let types: Vec<String> = serde_json::from_str(&types_json).unwrap_or_default();
    let manifests: Vec<String> = serde_json::from_str(&manifests_json).unwrap_or_default();

    let meta = ArchiveMetaSidecar {
        version: "1.0".to_string(),
        project_id: project_id.to_string(),
        original_path: original_path_str.clone(),
        project_name: name.clone(),
        project_types: types,
        manifest_files: manifests,
        created_at: Utc::now().timestamp(),
    };

    // 3. Build tar in memory, compressing on the fly
    let env_folders = [
        "node_modules",
        ".venv",
        "venv",
        "env",
        "target",
        "build",
        "dist",
        ".gradle",
        ".cache",
        "__pycache__",
    ];
    let mut tar_builder = tar::Builder::new(Vec::new());

    let meta_json = serde_json::to_string_pretty(&meta).unwrap_or_default();
    let mut header = tar::Header::new_gnu();
    header.set_path("_codevault_meta.json").unwrap();
    header.set_size(meta_json.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    let _ = tar_builder.append(&header, meta_json.as_bytes());

    let mut entry_count: i64 = 0;
    for entry in walkdir::WalkDir::new(project_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            // Skip symlinks for safety; archive cannot represent them safely.
            if e.file_type().is_symlink() {
                return false;
            }
            // Skip env folders.
            let file_name = e.file_name().to_string_lossy();
            !env_folders.contains(&file_name.as_ref())
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let rel_path = match path.strip_prefix(project_path) {
            Ok(r) => r,
            Err(_) => continue,
        };
        if tar_builder.append_path_with_name(path, rel_path).is_ok() {
            entry_count += 1;
        }
    }

    let uncompressed_bytes = match tar_builder.into_inner() {
        Ok(b) => b,
        Err(e) => {
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to create tar archive: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            }
        }
    };

    // 4. Compress with zstd
    let compressed_bytes = match zstd::encode_all(&uncompressed_bytes[..], 3) {
        Ok(c) => c,
        Err(e) => {
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to compress with zstd: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            }
        }
    };

    // 5. Write to TEMP path
    {
        let mut f = match fs::File::create(&temp_archive_path) {
            Ok(f) => f,
            Err(e) => {
                return ArchiveResult {
                    success: false,
                    error: Some(format!("Failed to create temp archive file: {}", e)),
                    archive_path: None,
                    archive_size_bytes: None,
                }
            }
        };
        if let Err(e) = f.write_all(&compressed_bytes) {
            let _ = fs::remove_file(&temp_archive_path);
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to write temp archive: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            };
        }
        if let Err(e) = f.flush() {
            let _ = fs::remove_file(&temp_archive_path);
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to flush temp archive: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            };
        }
        // Sync to disk before rename to minimize loss window
        #[cfg(unix)]
        let _ = f.sync_all();
    }

    // 6. Verify archive by re-reading and decoding (F-604-style integrity check)
    let verified = match verify_archive_on_disk(&temp_archive_path) {
        Ok((entries, _)) => {
            if entries == 0 {
                false
            } else {
                // Use the actual re-read count for fidelity.
                entry_count = entries as i64;
                true
            }
        }
        Err(_) => false,
    };
    if !verified {
        let _ = fs::remove_file(&temp_archive_path);
        return ArchiveResult {
            success: false,
            error: Some("Archive verification failed (cannot re-decode)".to_string()),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    // 7. Compute SHA-256 of finalized temp archive (F-608)
    let archive_hash = match compute_sha256(&temp_archive_path) {
        Ok(h) => h,
        Err(e) => {
            let _ = fs::remove_file(&temp_archive_path);
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to hash archive: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            };
        }
    };

    // 8. Atomic rename temp -> final
    if let Err(e) = fs::rename(&temp_archive_path, &final_archive_path) {
        let _ = fs::remove_file(&temp_archive_path);
        return ArchiveResult {
            success: false,
            error: Some(format!("Failed to finalize archive: {}", e)),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    let archive_size = match fs::metadata(&final_archive_path) {
        Ok(m) => m.len() as i64,
        Err(_) => compressed_bytes.len() as i64,
    };
    let ratio = if source_size > 0 {
        archive_size as f64 / source_size as f64
    } else {
        1.0
    };

    // 9. DB transaction (F-605)
    let archive_id = Ulid::new().to_string();
    let now = Utc::now().timestamp();

    let tx_result: std::result::Result<(), rusqlite::Error> = {
        if let Err(e) = conn.execute("BEGIN", []) {
            return ArchiveResult {
                success: false,
                error: Some(format!("Failed to begin transaction: {}", e)),
                archive_path: None,
                archive_size_bytes: None,
            };
        }
        let r: std::result::Result<(), rusqlite::Error> = (|| -> rusqlite::Result<()> {
            conn.execute(
                "INSERT INTO archive_records (
                    id, project_id, original_path, archive_path, manifest_snapshot,
                    total_source_size_bytes, archive_size_bytes, compression_ratio,
                    archived_at, archive_hash, entry_count, archive_format
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    archive_id,
                    project_id,
                    original_path_str,
                    final_archive_path.to_string_lossy().to_string(),
                    meta_json,
                    source_size,
                    archive_size,
                    ratio,
                    now,
                    archive_hash,
                    entry_count,
                    ARCHIVE_FORMAT,
                ],
            )?;
            conn.execute(
                "UPDATE projects SET is_archived = 1, env_size_bytes = 0,
                 total_size_bytes = source_size_bytes, updated_at = ?1 WHERE id = ?2",
                params![now, project_id],
            )?;
            conn.execute(
                "DELETE FROM environments WHERE project_id = ?1",
                params![project_id],
            )?;
            conn.execute(
                "DELETE FROM recommendations WHERE project_id = ?1",
                params![project_id],
            )?;
            Ok(())
        })();
        match r {
            Err(e) => {
                let _ = conn.execute("ROLLBACK", []);
                Err(e)
            }
            Ok(()) => match conn.execute("COMMIT", []) {
                Ok(_) => Ok(()),
                Err(e) => {
                    let _ = conn.execute("ROLLBACK", []);
                    Err(e)
                }
            },
        }
    };

    if let Err(e) = tx_result {
        // Archive is on disk; DB failed. Surface error; do not delete env folders.
        return ArchiveResult {
            success: false,
            error: Some(format!(
                "Archive created at {} but DB transaction failed: {}. Archive and project left intact for manual reconciliation.",
                final_archive_path.display(),
                e
            )),
            archive_path: Some(final_archive_path.to_string_lossy().to_string()),
            archive_size_bytes: Some(archive_size),
        };
    }

    // 10. ONLY NOW delete environment folders (F-601, R-601).
    //     Failures here do not roll back the archive. Record them.
    let mut deletion_errors: Vec<String> = Vec::new();
    for env_name in &env_folders {
        let env_path = project_path.join(env_name);
        if !env_path.exists() {
            continue;
        }
        let result = if env_path.is_dir() {
            fs::remove_dir_all(&env_path)
        } else if env_path.is_file() {
            fs::remove_file(&env_path)
        } else {
            Ok(())
        };
        if let Err(e) = result {
            deletion_errors.push(format!("{}: {}", env_name, e));
        }
    }

    if !deletion_errors.is_empty() {
        // Archive exists, DB committed, but env cleanup partial.
        // Caller sees the success=true result; deletion_errors included via warning path.
        // We do NOT mark success=false here because the archive is durable and DB-consistent.
        eprintln!(
            "[codevault] Archive {} committed but env deletion partial: {}",
            archive_id,
            deletion_errors.join("; ")
        );
    }

    ArchiveResult {
        success: true,
        error: None,
        archive_path: Some(final_archive_path.to_string_lossy().to_string()),
        archive_size_bytes: Some(archive_size),
    }
}

/// Re-open the archive, decompress, and count entries. Returns (entry_count, byte_size).
pub(crate) fn verify_archive_on_disk(path: &Path) -> std::io::Result<(usize, u64)> {
    let bytes = fs::read(path)?;
    let size = bytes.len() as u64;
    let cursor = std::io::Cursor::new(bytes);
    let decoded = zstd::decode_all(cursor)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut archive = tar::Archive::new(std::io::Cursor::new(decoded));
    let mut count = 0usize;
    for entry in archive
        .entries()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
    {
        let mut e =
            entry.map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        // Touch header to force read; ignore content.
        let _ = e.header();
        count += 1;
    }
    Ok((count, size))
}
pub(crate) fn compute_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
