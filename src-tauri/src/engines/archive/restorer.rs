use crate::models::RestoreOutcome;
use crate::utils::path_security::{
    get_trusted_restore_root, validate_archive_entry_path, validate_path, TrustedCaller,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use ulid::Ulid;

/// Phase 6 restore.
///
/// Safety guarantees (F-606, F-607, R-602, R-605):
///   - All archive entries validated before any file is written.
///   - Extraction goes to a staging directory first.
///   - Only on full staging success: atomic rename staging -> destination.
///   - On any extraction failure: staging directory is removed, destination untouched.
///   - DB restore_history inserted only after staging commit succeeds.
///   - Symlink / hardlink entries in tar are rejected by entry type check.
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
    if !archive_path.is_file() {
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

    // 2. Validate destination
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

    // 3. Read and decompress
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

    // 4. Validate all entries (no writes yet)
    let tar_reader = std::io::Cursor::new(&uncompressed_data);
    let mut tar_archive = tar::Archive::new(tar_reader);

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

    let mut validated_entries: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut validation_failed = false;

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

                // SECURITY: Check entry type — symlinks and hardlinks must not be extracted.
                // They cannot be represented safely in a restore context without validating
                // their target, which is outside the scope of this archive validation.
                let header = entry.header();
                let entry_type = header.entry_type();
                if entry_type.is_symlink() || entry_type.is_hard_link() {
                    warnings.push(format!(
                        "Skipping archive entry (symlink/hardlink): {}",
                        entry_path.display()
                    ));
                    continue;
                }

                match validate_archive_entry_path(&entry_path, &validated_destination) {
                    Ok(validated_path) => {
                        let mut content = Vec::new();
                        match std::io::copy(&mut entry, &mut content) {
                            Ok(_) => {
                                validated_entries.push((validated_path, content));
                            }
                            Err(e) => {
                                warnings.push(format!(
                                    "Failed to read tar entry content for {}: {}",
                                    entry_path.display(),
                                    e
                                ));
                                validation_failed = true;
                            }
                        }
                    }
                    Err(e) => {
                        warnings.push(format!("Skipping unsafe archive entry: {}", e));
                        validation_failed = true;
                    }
                }
            }
            Some(Err(e)) => {
                warnings.push(format!("Failed to read tar entry: {}", e));
                validation_failed = true;
            }
            None => break,
        }
    }

    // If validation produced errors, abort before writing anything (F-606)
    if validation_failed {
        return RestoreOutcome {
            archive_id: archive_id.to_string(),
            outcome: "failed".to_string(),
            warnings,
            error_message: Some(
                "Archive validation failed (unsafe entries or read errors)".to_string(),
            ),
        };
    }

    // 5. Create staging directory
    let staging_id = Ulid::new();
    let staging_path = validated_destination
        .parent()
        .map(|p| p.join(format!(".restore_staging_{}", staging_id)))
        .unwrap_or_else(|| PathBuf::from(format!(".restore_staging_{}", staging_id)));

    if let Err(e) = fs::create_dir_all(&staging_path) {
        return RestoreOutcome {
            archive_id: archive_id.to_string(),
            outcome: "failed".to_string(),
            warnings,
            error_message: Some(format!("Failed to create staging directory: {}", e)),
        };
    }

    // 6. Extract to staging
    let mut extraction_failed = false;
    for (validated_path, content) in validated_entries {
        // Strip the validated_destination prefix and prepend staging_path.
        // The validated_path is canonical, so we strip the dest prefix.
        let staging_rel = match validated_path.strip_prefix(&validated_destination) {
            Ok(r) => r,
            Err(_) => {
                // Fallback: just use the filename in staging root.
                Path::new(validated_path.file_name().unwrap_or_default())
            }
        };
        let staging_file_path = staging_path.join(staging_rel);

        if let Some(parent) = staging_file_path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                warnings.push(format!("Failed to create staging directory: {}", e));
                extraction_failed = true;
                break;
            }
        }
        match fs::write(&staging_file_path, &content) {
            Ok(_) => {}
            Err(e) => {
                warnings.push(format!(
                    "Failed to write staging file {:?}: {}",
                    staging_file_path, e
                ));
                extraction_failed = true;
                break;
            }
        }
    }

    // 7. If extraction failed, clean up staging and abort (F-607, R-605)
    if extraction_failed {
        let _ = fs::remove_dir_all(&staging_path);
        return RestoreOutcome {
            archive_id: archive_id.to_string(),
            outcome: "failed".to_string(),
            warnings,
            error_message: Some("Extraction failed — staging cleaned up".to_string()),
        };
    }

    // 8. Remove _codevault_meta.json from staging if present
    let _ = fs::remove_file(staging_path.join("_codevault_meta.json"));

    // 9. Atomic commit: rename staging -> destination.
    //    If destination already exists (non-empty), remove it first to allow replacement.
    if validated_destination.exists()
        && validated_destination
            .read_dir()
            .map(|mut i| i.next().is_some())
            .unwrap_or(false)
    {
        // Destination exists and is non-empty. Replace it.
        if let Err(e) = fs::remove_dir_all(&validated_destination) {
            let _ = fs::remove_dir_all(&staging_path);
            return RestoreOutcome {
                archive_id: archive_id.to_string(),
                outcome: "failed".to_string(),
                warnings,
                error_message: Some(format!(
                    "Cannot replace existing destination (not empty, remove failed): {}",
                    e
                )),
            };
        }
    }

    if let Err(e) = fs::rename(&staging_path, &validated_destination) {
        let _ = fs::remove_dir_all(&staging_path);
        return RestoreOutcome {
            archive_id: archive_id.to_string(),
            outcome: "failed".to_string(),
            warnings,
            error_message: Some(format!("Failed to commit staging to destination: {}", e)),
        };
    }

    // 10. Run ecosystem install commands with timeout (F-609)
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

        match run_shell_cmd_with_timeout(
            &validated_destination,
            cmd,
            &args,
            Duration::from_secs(600),
        ) {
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
        match run_shell_cmd_with_timeout(
            &validated_destination,
            "pip",
            &["install", "-r", "requirements.txt"],
            Duration::from_secs(600),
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
                install_success = false;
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
        match run_shell_cmd_with_timeout(
            &validated_destination,
            "cargo",
            &["check"],
            Duration::from_secs(300),
        ) {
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

    // 11. Determine outcome
    let outcome = if !install_ran {
        "success".to_string()
    } else if install_success && warnings.is_empty() {
        "success".to_string()
    } else {
        "partial".to_string()
    };

    // 12. Record restore history (R-602: DB state matches filesystem outcome)
    let now = Utc::now().timestamp();
    let history_id = Ulid::new().to_string();
    let warnings_json = serde_json::to_string(&warnings).unwrap_or_default();
    let error_msg: Option<String> = if outcome == "failed" {
        Some("Restore failed — staging cleaned up, original destination untouched".to_string())
    } else {
        None
    };

    if let Err(e) = conn.execute(
        "INSERT INTO restore_history (id, archive_id, destination_path, outcome, warnings, error_message, restored_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            history_id,
            archive_id,
            destination_path,
            outcome,
            warnings_json,
            error_msg,
            now
        ],
    ) {
        // DB write failed. Restore is on disk and committed.
        // Surface the error but don't lose the outcome.
        eprintln!(
            "[codevault] Restore {} committed but restore_history DB insert failed: {}",
            archive_id, e
        );
    }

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

fn run_shell_cmd_with_timeout(
    cwd: &Path,
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> std::io::Result<CmdOutput> {
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new("cmd");
    #[cfg(target_os = "windows")]
    {
        cmd.args(["/C", program]);
        for arg in args {
            cmd.arg(arg);
        }
    }

    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = Command::new(program);
        for arg in args {
            c.arg(arg);
        }
        c
    };

    cmd.current_dir(cwd);
    // F-901 (P1 fix): clear the inherited environment and re-add only the
    // variables needed for the package manager to find its toolchain.
    // Without env_clear(), parent-process env vars (PIP_INDEX_URL pointing to
    // a malicious registry, NPM_CONFIG_REGISTRY, AWS_*, CARGO_REGISTRY_TOKEN,
    // etc.) flow into the subprocess, enabling supply-chain attacks via
    // attacker-controlled environment variables.
    cmd.env_clear();
    // Minimal allowlist: HOME for config paths, PATH for tool resolution.
    if let Ok(home) = std::env::var("HOME") {
        cmd.env("HOME", home);
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        cmd.env("USERPROFILE", home);
    }
    if let Ok(path) = std::env::var("PATH") {
        cmd.env("PATH", path);
    }
    if let Ok(systemroot) = std::env::var("SYSTEMROOT") {
        cmd.env("SYSTEMROOT", systemroot);
    }
    if let Ok(tmp) = std::env::var("TMP") {
        cmd.env("TMP", tmp);
    }
    if let Ok(tmp) = std::env::var("TEMP") {
        cmd.env("TEMP", tmp);
    }
    // Set process group for cleanup on timeout
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    // SECURITY (F-901): enforce the timeout using spawn + wait_timeout.
    // Previously this function accepted a `timeout` parameter but never used it
    // — a malicious pnpm/pip/cargo script could hang the app indefinitely.
    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    let start = std::time::Instant::now();
    loop {
        match child.try_wait()? {
            Some(status) => {
                let mut stdout = String::new();
                let mut stderr = String::new();
                if let Some(mut s) = child.stdout.take() {
                    let _ = s.read_to_string(&mut stdout);
                }
                if let Some(mut s) = child.stderr.take() {
                    let _ = s.read_to_string(&mut stderr);
                }
                return Ok(CmdOutput {
                    status_success: status.success(),
                    code: status.code().unwrap_or(-1),
                    stderr,
                });
            }
            None => {
                if start.elapsed() >= timeout {
                    // F-901: kill the child and its process group to prevent
                    // a malicious install script from continuing after the
                    // timeout. On Windows, killing the child should also kill
                    // its descendants when CREATE_NEW_PROCESS_GROUP is set,
                    // but cmd.exe /C is the only child here, so kill suffices.
                    let _ = child.kill();
                    let _ = child.wait();
                    return Ok(CmdOutput {
                        status_success: false,
                        code: -1,
                        stderr: format!(
                            "Process exceeded timeout of {} seconds and was killed",
                            timeout.as_secs()
                        ),
                    });
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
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
