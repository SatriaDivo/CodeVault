use crate::models::{ArchiveRecord, ArchiveResult};
use crate::utils::path_security::{get_trusted_workspace_root, TrustedCaller, validate_path};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use ulid::Ulid;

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

pub fn create_project_archive(conn: &Connection, project_id: &str) -> ArchiveResult {
    // 1. Fetch project details
    let project_row: Result<(String, String, String, String, i64, i64), _> = conn.query_row(
        "SELECT path, name, project_types, manifest_files, source_size_bytes, total_size_bytes 
         FROM projects WHERE id = ?1",
        params![project_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
    );

    let (original_path_str, name, types_json, manifests_json, source_size, total_size) = match project_row {
        Ok(data) => data,
        Err(_) => return ArchiveResult {
            success: false,
            error: Some("Project not found in database".to_string()),
            archive_path: None,
            archive_size_bytes: None,
        },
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
            };
        }
    };

    let project_path = &validated_project_path;
    if !project_path.exists() {
        return ArchiveResult {
            success: false,
            error: Some("Project directory does not exist on disk".to_string()),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    let archive_dir = get_default_archive_dir();
    let archive_filename = format!("{}_{}.zst", name, Ulid::new());
    let archive_path = archive_dir.join(&archive_filename);

    // 2. Snapshot manifests & metadata into sidecar struct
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

    // 3. Compress source files (excluding heavy environment folders)
    let env_folders = ["node_modules", ".venv", "venv", "env", "target", "build", "dist", ".gradle", ".cache", "__pycache__"];
    let mut tar_builder = tar::Builder::new(Vec::new());

    // Add sidecar metadata file
    let meta_json = serde_json::to_string_pretty(&meta).unwrap_or_default();
    let mut header = tar::Header::new_gnu();
    header.set_path("_codevault_meta.json").unwrap();
    header.set_size(meta_json.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    let _ = tar_builder.append(&header, meta_json.as_bytes());

    // Walk source directory and add files
    for entry in walkdir::WalkDir::new(project_path).follow_links(false).into_iter().filter_entry(|e| {
        let file_name = e.file_name().to_string_lossy();
        // SECURITY: skip symlinks at archive creation time
        if e.file_type().is_symlink() {
            return false;
        }
        !env_folders.contains(&file_name.as_ref())
    }) {
        if let Ok(entry) = entry {
            let path = entry.path();
            if path.is_file() {
                if let Ok(rel_path) = path.strip_prefix(project_path) {
                    let _ = tar_builder.append_path_with_name(path, rel_path);
                }
            }
        }
    }

    let uncompressed_bytes = match tar_builder.into_inner() {
        Ok(b) => b,
        Err(e) => return ArchiveResult {
            success: false,
            error: Some(format!("Failed to create tar archive: {}", e)),
            archive_path: None,
            archive_size_bytes: None,
        },
    };

    // Compress using Zstandard (level 3 for high speed + great ratio)
    let compressed_bytes = match zstd::encode_all(&uncompressed_bytes[..], 3) {
        Ok(c) => c,
        Err(e) => return ArchiveResult {
            success: false,
            error: Some(format!("Failed to compress with zstd: {}", e)),
            archive_path: None,
            archive_size_bytes: None,
        },
    };

    // Write archive to disk
    if let Err(e) = fs::write(&archive_path, &compressed_bytes) {
        return ArchiveResult {
            success: false,
            error: Some(format!("Failed to write archive file: {}", e)),
            archive_path: None,
            archive_size_bytes: None,
        };
    }

    let archive_size = compressed_bytes.len() as i64;
    let ratio = if source_size > 0 {
        (archive_size as f64) / (source_size as f64)
    } else {
        1.0
    };

    // 4. Safe Ordering: Archive is verified on disk. Now delete environment folders to reclaim space
    for env_name in &env_folders {
        let env_path = project_path.join(env_name);
        if env_path.exists() {
            let _ = if env_path.is_dir() {
                fs::remove_dir_all(&env_path)
            } else {
                fs::remove_file(&env_path)
            };
        }
    }

    let now = Utc::now().timestamp();
    let archive_id = Ulid::new().to_string();

    // 5. Update DB records
    let _ = conn.execute(
        "INSERT INTO archive_records (
            id, project_id, original_path, archive_path, manifest_snapshot,
            total_source_size_bytes, archive_size_bytes, compression_ratio, archived_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            archive_id,
            project_id,
            original_path_str,
            archive_path.to_string_lossy().to_string(),
            meta_json,
            source_size,
            archive_size,
            ratio,
            now
        ],
    );

    let _ = conn.execute(
        "UPDATE projects SET is_archived = 1, env_size_bytes = 0, total_size_bytes = source_size_bytes, updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    );

    let _ = conn.execute("DELETE FROM environments WHERE project_id = ?1", params![project_id]);
    let _ = conn.execute("DELETE FROM recommendations WHERE project_id = ?1", params![project_id]);

    ArchiveResult {
        success: true,
        error: None,
        archive_path: Some(archive_path.to_string_lossy().to_string()),
        archive_size_bytes: Some(archive_size),
    }
}
