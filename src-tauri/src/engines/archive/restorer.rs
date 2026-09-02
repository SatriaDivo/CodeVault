use crate::models::RestoreOutcome;
use crate::utils::path_security::{
    get_trusted_restore_root, validate_archive_entry_path, TrustedCaller, validate_path,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use ulid::Ulid;

pub fn restore_archived_project(
    conn: &Connection,
    archive_id: &str,
    destination_path: &str,
) -> RestoreOutcome {
    let mut warnings = Vec::new();

    // 1. Find archive record
    let archive_path_res: Result<String, _> = conn.query_row(
        "SELECT archive_path FROM archive_records WHERE id = ?1",
        params![archive_id],
        |row| row.get(0),
    );

    let archive_path_str = match archive_path_res {
        Ok(p) => p,
        Err(_) => {
            return RestoreOutcome {
                archive_id: archive_id.to_string(),
                outcome: "failed".to_string(),
                warnings: vec![],
                error_message: Some("Archive record not found".to_string()),
            };
        }
    };

    let archive_path = Path::new(&archive_path_str);
    if !archive_path.exists() {
        return RestoreOutcome {
            archive_id: archive_id.to_string(),
            outcome: "failed".to_string(),
            warnings: vec![],
            error_message: Some(format!(
                "Archive file not found on disk at {}",
                archive_path_str
            )),
        };
    }

    // SECURITY: Validate destination_path is within trusted restore root
    let trusted_root = get_trusted_restore_root();
    let validated_destination = match validate_path(
        destination_path,
        &trusted_root,
        TrustedCaller::RestoreDestination,
    ) {
            Ok(path) => path,
            Err(e) => {
                return RestoreOutcome {
                    archive_id: archive_id.to_string(),
                    outcome: "failed".to_string(),
                    warnings: vec![],
                    error_message: Some(format!("Path validation failed: {}", e)),
                };
            }
        };

    // 2. Read and decompress zstd archive
    let compressed_data = match fs::read(archive_path) {
        Ok(data) => data,
        Err(e) => {
            return RestoreOutcome {
                archive_id: archive_id.to_string(),
                outcome: "failed".to_string(),
                warnings: vec![],
                error_message: Some(format!("Failed to read archive file: {}", e)),
            };
        }
    };

    let uncompressed_data = match zstd::decode_all(Cursor::new(compressed_data)) {
        Ok(data) => data,
        Err(e) => {
            return RestoreOutcome {
                archive_id: archive_id.to_string(),
                outcome: "failed".to_string(),
                warnings: vec![],
                error_message: Some(format!("Failed to decompress zstd data: {}", e)),
            };
        }
    };

    // 3. Safe tar extraction with path validation
    // Collect all valid entries first, then extract them
    let tar_reader = std::io::Cursor::new(uncompressed_data);
    let mut tar_archive = tar::Archive::new(tar_reader);

    // First pass: validate all entries and collect them
    let mut validated_entries: Vec<(PathBuf, Vec<u8>)> = Vec::new();

    // Iterate over all entries in the tar archive
    let entries_result = tar_archive.entries();
    let mut entries = match entries_result {
        Ok(e) => e,
        Err(e) => {
            warnings.push(format!("Failed to read tar entries: {}", e));
            return RestoreOutcome {
                archive_id: archive_id.to_string(),
                outcome: "failed".to_string(),
                warnings,
                error_message: Some(format!("Failed to read tar entries: {}", e)),
            };
        }
    };

    loop {
        match entries.next() {
            Some(Ok(mut entry)) => {
                let entry_path = match entry.path() {
                    Ok(p) => p.into_owned(),
                    Err(e) => {
                        warnings.push(format!("Failed to get tar entry path: {}", e));
                        continue;
                    }
                };

                // SECURITY: Validate each archive entry path
                match validate_archive_entry_path(&entry_path, &validated_destination) {
                    Ok(validated_path) => {
                        // Read entry content into memory
                        let mut content = Vec::new();
                        match std::io::copy(&mut entry, &mut content) {
                            Ok(_) => {
                                validated_entries.push((validated_path, content));
                            }
                            Err(e) => {
                                warnings.push(format!("Failed to read tar entry content: {}", e));
                            }
                        }
                    }
                    Err(e) => {
                        warnings.push(format!("Skipping unsafe archive entry: {}", e));
                    }
                }
            }
            Some(Err(e)) => {
                warnings.push(format!("Failed to read tar entry: {}", e));
            }
            None => break,
        }
    }

    // Second pass: extract validated entries to disk
    for (validated_path, content) in validated_entries {
        if let Some(parent) = validated_path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                warnings.push(format!("Failed to create directory: {}", e));
                continue;
            }
        }
        match fs::write(&validated_path, &content) {
            Ok(_) => {}
            Err(e) => {
                warnings.push(format!("Failed to write file {:?}: {}", validated_path, e));
            }
        }
    }

    // Remove _codevault_meta.json from restored project root if extracted
    let _ = fs::remove_file(validated_destination.join("_codevault_meta.json"));

    // 4. Ecosystem dependency restore step
    let mut install_ran = false;
    let mut install_success = true;

    // Node ecosystem
    if validated_destination.join("package.json").exists() {
        install_ran = true;
        let pnpm_lock = validated_destination.join("pnpm-lock.yaml").exists();
        let yarn_lock = validated_destination.join("yarn.lock").exists();
        let bun_lock = validated_destination.join("bun.lockb").exists();

        let (cmd, args) = if pnpm_lock {
            ("pnpm", vec!["install"])
        } else if yarn_lock {
            ("yarn", vec!["install"])
        } else if bun_lock {
            ("bun", vec!["install"])
        } else {
            ("npm", vec!["install"])
        };

        match run_shell_cmd(&validated_destination, cmd, &args) {
            Ok(output) => {
                if !output.status_success {
                    install_success = false;
                    warnings.push(format!(
                        "{} exited with code: {}. Output: {}",
                        cmd, output.code, output.stderr
                    ));
                } else if !output.stderr.is_empty() {
                    warnings.push(format!(
                        "{} completed with warnings: {}",
                        cmd, output.stderr
                    ));
                }
            }
            Err(e) => {
                install_success = false;
                warnings.push(format!(
                    "Could not run {}: {}. Run manually in restored directory.",
                    cmd, e
                ));
            }
        }
    }

    // Python ecosystem
    if validated_destination.join("requirements.txt").exists() {
        install_ran = true;
        match run_shell_cmd(
            &validated_destination,
            "pip",
            &["install", "-r", "requirements.txt"],
        ) {
            Ok(output) => {
                if !output.status_success {
                    install_success = false;
                    warnings.push(format!(
                        "pip exited with code: {}. Output: {}",
                        output.code, output.stderr
                    ));
                }
            }
            Err(e) => {
                warnings.push(format!(
                    "Could not run pip: {}. Re-create virtualenv manually.",
                    e
                ));
            }
        }
    }

    // Rust ecosystem
    if validated_destination.join("Cargo.toml").exists() {
        install_ran = true;
        match run_shell_cmd(&validated_destination, "cargo", &["check"]) {
            Ok(output) => {
                if !output.status_success {
                    warnings.push(format!("cargo check had warnings: {}", output.stderr));
                }
            }
            Err(e) => {
                warnings.push(format!("Could not run cargo: {}", e));
            }
        }
    }

    let outcome = if !install_ran {
        "success".to_string()
    } else if install_success && warnings.is_empty() {
        "success".to_string()
    } else if install_success && !warnings.is_empty() {
        "partial".to_string()
    } else {
        "partial".to_string() // Source restored, dependencies need manual install
    };

    let now = Utc::now().timestamp();
    let history_id = Ulid::new().to_string();
    let warnings_json = serde_json::to_string(&warnings).unwrap_or_default();

    let _ = conn.execute(
        "INSERT INTO restore_history (id, archive_id, destination_path, outcome, warnings, error_message, restored_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            history_id,
            archive_id,
            destination_path,
            outcome,
            warnings_json,
            None::<String>,
            now
        ],
    );

    RestoreOutcome {
        archive_id: archive_id.to_string(),
        outcome,
        warnings,
        error_message: None,
    }
}

struct CmdOutput {
    status_success: bool,
    code: i32,
    stderr: String,
}

fn run_shell_cmd(cwd: &Path, program: &str, args: &[&str]) -> std::io::Result<CmdOutput> {
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new("cmd");
    #[cfg(target_os = "windows")]
    cmd.args(["/C", program]).args(args);

    #[cfg(not(target_os = "windows"))]
    let mut cmd = Command::new(program);
    #[cfg(not(target_os = "windows"))]
    cmd.args(args);

    cmd.current_dir(cwd);
    let output = cmd.output()?;

    Ok(CmdOutput {
        status_success: output.status.success(),
        code: output.status.code().unwrap_or(-1),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}
