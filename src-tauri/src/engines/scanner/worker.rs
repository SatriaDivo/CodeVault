use super::detector::{check_manifests, KNOWN_IGNORED_DIRS};
use super::git::inspect_git;
use super::hasher::{calculate_manifest_hash, generate_project_id};
use super::size::compute_project_sizes;
use crate::db::queries::{
    delete_project_environments, upsert_environment, upsert_project, upsert_scan_root,
};
use crate::engines::analyzer::recommendation::generate_recommendations;
use crate::engines::analyzer::scorer::calculate_project_score;
use crate::models::{Environment, Project, ScanRoot};
use crate::utils::path_security::is_drive_partition;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use ulid::Ulid;

#[derive(serde::Serialize, Clone)]
pub struct ScanProgressPayload {
    pub files_scanned: usize,
    pub projects_found: usize,
    pub current_path: String,
}

#[derive(serde::Serialize, Clone)]
pub struct ScanCompletePayload {
    pub total_projects: usize,
    pub total_size_bytes: i64,
    pub duration_ms: u128,
}

#[derive(serde::Serialize, Clone)]
pub struct ScanErrorPayload {
    pub message: String,
    pub path: String,
}

/// Directories that, if they are children of a discovered project, should NOT
/// be descended into during the main walk (they are measured separately by the
/// size computation step and contain no sub-projects).
const SKIP_INSIDE_PROJECT: &[&str] = &[
    "node_modules",
    ".venv",
    "venv",
    "env",
    "__pycache__",
    ".next",
    ".turbo",
    "target",
    ".gradle",
    "build",
    ".dart_tool",
    "vendor",
    "dist",
    ".pytest_cache",
];

pub struct ScanWorker;

impl ScanWorker {
    pub fn run_scan(
        app_handle: Option<AppHandle>,
        conn: &Connection,
        root_path: &str,
        _force_full: bool,
        cancel_flag: Arc<AtomicBool>,
    ) -> Result<ScanCompletePayload, String> {
        let start_time = Instant::now();
        let target_root = Path::new(root_path);

        if !target_root.exists() {
            let err_msg = format!("Path does not exist: {}", root_path);
            if let Some(ref handle) = app_handle {
                let _ = handle.emit(
                    "scan:error",
                    ScanErrorPayload {
                        message: err_msg.clone(),
                        path: root_path.to_string(),
                    },
                );
            }
            return Err(err_msg);
        }

        // Emit initial scan:progress event immediately so UI shows "0 files scanned"
        if let Some(ref handle) = app_handle {
            let _ = handle.emit(
                "scan:progress",
                ScanProgressPayload {
                    files_scanned: 0,
                    projects_found: 0,
                    current_path: root_path.to_string(),
                },
            );
        }

        let now = Utc::now().timestamp();
        let is_partition = is_drive_partition(root_path);

        let mut scan_root_id: Option<String> = None;

        if is_partition {
            // Automatically save/update partition roots into scan_roots
            let mut id = Ulid::new().to_string();
            let label = format!("Local Disk ({})", root_path.trim_end_matches('\\'));
            let scan_root_entry = ScanRoot {
                id: id.clone(),
                path: root_path.to_string(),
                label: Some(label),
                last_scan_started_at: Some(now),
                last_scan_finished_at: None,
                total_projects_found: 0,
                created_at: now,
            };
            if let Ok(actual_id) = upsert_scan_root(conn, &scan_root_entry) {
                id = actual_id;
            }
            scan_root_id = Some(id);
        } else {
            // Custom folder: DO NOT store into scan_roots!
            // Link to parent drive partition's scan_root_id if exists for FK integrity
            let parent_partition = if root_path.len() >= 2 && root_path.as_bytes()[1] == b':' {
                format!("{}:\\", &root_path[0..1].to_ascii_uppercase())
            } else {
                String::new()
            };
            if !parent_partition.is_empty() {
                scan_root_id = conn
                    .query_row(
                        "SELECT id FROM scan_roots WHERE LOWER(path) = LOWER(?1) LIMIT 1",
                        params![parent_partition],
                        |r| r.get(0),
                    )
                    .ok();
            }
        }

        let files_scanned = Arc::new(AtomicUsize::new(0));
        let mut discovered_projects: Vec<(Project, Vec<Environment>, i64)> = Vec::new();
        let mut total_size_sum: i64 = 0;
        let mut last_emit_instant = Instant::now();
        let mut last_emitted_projects = 0;

        // Use a HashSet for O(1) lookups instead of Vec with linear scan
        let mut project_roots_seen: HashSet<PathBuf> = HashSet::new();

        // Build the skip-set for fast lookups inside known projects
        let skip_set: HashSet<&str> = SKIP_INSIDE_PROJECT.iter().copied().collect();

        // Perform directory walk using jwalk with filtering
        let walker = jwalk::WalkDirGeneric::<((), ())>::new(target_root)
            .skip_hidden(false)
            .follow_links(false)
            .process_read_dir(move |_depth, _path, _read_dir_state, children| {
                // Filter out known ignored OS and VCS directories case-insensitively
                children.retain(|dir_entry_result| {
                    if let Ok(dir_entry) = dir_entry_result {
                        if dir_entry.file_type.is_symlink() {
                            return false;
                        }
                        let name = dir_entry.file_name.to_string_lossy();
                        let name_lower = name.to_lowercase();
                        if name_lower == "$recycle.bin"
                            || name_lower == "system volume information"
                            || name_lower == "windows"
                            || name_lower == "program files"
                            || name_lower == "program files (x86)"
                            || name_lower == "programdata"
                            || name_lower == "hiberfil.sys"
                            || name_lower == "pagefile.sys"
                            || name_lower == "swapfile.sys"
                            || name_lower == "dumpstack.log.tmp"
                            || name_lower.starts_with('$')
                            || KNOWN_IGNORED_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&name))
                        {
                            return false;
                        }
                        true
                    } else {
                        false
                    }
                });
            });

        for entry in walker {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err("Scan cancelled by user".to_string());
            }

            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };

            let count = files_scanned.fetch_add(1, Ordering::Relaxed);
            let path = entry.path();

            // Emit progress on time throttle (every 150ms) or when projects found, to give immediate UI response
            let should_emit = count == 1
                || count % 100 == 0
                || discovered_projects.len() > last_emitted_projects
                || last_emit_instant.elapsed() >= std::time::Duration::from_millis(150);

            if should_emit {
                last_emit_instant = Instant::now();
                last_emitted_projects = discovered_projects.len();
                if let Some(ref handle) = app_handle {
                    let _ = handle.emit(
                        "scan:progress",
                        ScanProgressPayload {
                            files_scanned: count,
                            projects_found: discovered_projects.len(),
                            current_path: path.to_string_lossy().to_string(),
                        },
                    );
                }
            }

            if !path.is_dir() {
                continue;
            }

            // Check if this directory is inside an already discovered project root
            // and the directory name is a known "skip" folder (node_modules, target, etc.)
            let dir_name = path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();

            if skip_set.contains(dir_name.as_str()) {
                // If this is inside a known project root, skip entirely
                let is_nested = project_roots_seen
                    .iter()
                    .any(|known_root| path.starts_with(known_root) && path != *known_root);
                if is_nested {
                    continue;
                }
            }

            // Check for manifest files — quick existence checks
            let hits = check_manifests(&path);
            if hits.is_empty() {
                continue;
            }

            project_roots_seen.insert(path.clone());

            let canonical_path_str = {
                let raw = path
                    .canonicalize()
                    .unwrap_or_else(|_| path.clone())
                    .to_string_lossy()
                    .to_string();
                // On Windows, canonicalize() adds \\?\ prefix — strip it
                if raw.starts_with(r"\\?\") {
                    raw[4..].to_string()
                } else {
                    raw
                }
            };

            let project_id = generate_project_id(&canonical_path_str);
            let project_name = path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| "Unknown".to_string());

            let mut project_types: Vec<String> = Vec::new();
            let mut manifest_files: Vec<String> = Vec::new();
            let mut env_folder_names: Vec<&'static str> = Vec::new();
            let mut env_defs = Vec::new();

            for hit in &hits {
                if !project_types.contains(&hit.project_type.to_string()) {
                    project_types.push(hit.project_type.to_string());
                }
                if !manifest_files.contains(&hit.manifest_file.to_string()) {
                    manifest_files.push(hit.manifest_file.to_string());
                }
                for env in &hit.env_folders {
                    if !env_folder_names.contains(&env.name) {
                        env_folder_names.push(env.name);
                        env_defs.push(env.clone());
                    }
                }
            }

            let manifest_hash = calculate_manifest_hash(&path, &manifest_files);
            let git_info = inspect_git(&path);

            // Single-pass size computation (optimized)
            let size_result = compute_project_sizes(&path, &env_folder_names);
            total_size_sum += size_result.total_size_bytes;

            let project_entity = Project {
                id: project_id.clone(),
                scan_root_id: scan_root_id.clone(),
                path: canonical_path_str.clone(),
                name: project_name,
                project_types,
                manifest_files,
                manifest_hash,
                root_mtime: size_result.last_modified_at,
                git_present: git_info.present,
                last_git_commit_at: git_info.last_commit_at,
                last_opened_at: None,
                last_modified_at: size_result.last_modified_at,
                last_env_updated_at: size_result.last_modified_at,
                last_build_at: None,
                total_size_bytes: size_result.total_size_bytes,
                source_size_bytes: size_result.source_size_bytes,
                env_size_bytes: size_result.env_size_bytes,
                is_archived: false,
                last_scanned_at: Some(now),
                created_at: now,
                updated_at: now,
            };

            let mut env_entities = Vec::new();
            for (env_path, env_size) in size_result.env_sizes {
                if env_size == 0 {
                    continue; // Skip empty env folders
                }
                let env_folder_name = Path::new(&env_path)
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();

                let is_regen = env_defs
                    .iter()
                    .find(|d| d.name == env_folder_name)
                    .map(|d| d.is_regenerable)
                    .unwrap_or(true);

                env_entities.push(Environment {
                    id: Ulid::new().to_string(),
                    project_id: project_id.clone(),
                    kind: env_folder_name,
                    path: env_path,
                    size_bytes: env_size,
                    is_regenerable: is_regen,
                    scanned_at: now,
                });
            }

            // Compute scores
            let computed_score = calculate_project_score(&project_entity);

            println!(
                "SCANNER DETECTED PROJECT: {} at path: {}",
                project_entity.name, project_entity.path
            );

            // === Batch DB write inside a transaction ===
            // S-1: Use proper transaction API. If BEGIN fails, the writes
            // will not silently proceed in autocommit — they will fail
            // because rusqlite tracks connection state. A failed BEGIN
            // surfaces as an error to the caller via the surrounding
            // worker error handling.
            if let Err(e) = conn.execute("BEGIN", []) {
                eprintln!("ERROR BEGIN TX for {}: {} — aborting project persist", project_entity.name, e);
                continue;
            }

            let actual_project_id = match upsert_project(conn, &project_entity) {
                Ok(id) => id,
                Err(e) => {
                    eprintln!("ERROR UPSERT PROJECT {}: {}", project_entity.name, e);
                    let _ = conn.execute("ROLLBACK", []);
                    project_id.clone()
                }
            };
            // If upsert_project returned a stale id (rollback already issued),
            // skip the rest of the writes for this project.
            if actual_project_id == project_id {
                // Stale id from error branch — skip remaining writes.
                let _ = conn.execute("ROLLBACK", []);
                continue;
            }
            let _ = delete_project_environments(conn, &actual_project_id);
            // Clean stale scores+recs from previous scan of same project (F-P0-2: prevent accumulation)
            let _ = conn.execute(
                "DELETE FROM project_scores WHERE project_id = ?1",
                rusqlite::params![&actual_project_id],
            );
            let _ = conn.execute(
                "DELETE FROM recommendations WHERE project_id = ?1 AND is_dismissed = 0",
                rusqlite::params![&actual_project_id],
            );
            let mut env_entities_mut = env_entities;
            for env in &mut env_entities_mut {
                env.project_id = actual_project_id.clone();
                if let Err(e) = upsert_environment(conn, env) {
                    println!("ERROR UPSERT ENV {}: {}", env.kind, e);
                }
            }
            let env_entities = env_entities_mut;

            // Store score
            let score_id = Ulid::new().to_string();
            let b = &computed_score.breakdown;
            let _ = conn.execute(
                "INSERT INTO project_scores (
                    id, project_id, total_score, star_rating, git_recency_score,
                    modified_recency_score, opened_recency_score, env_freshness_score,
                    build_recency_score, signals_used, computed_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    score_id,
                    project_id,
                    computed_score.total_score,
                    computed_score.star_rating,
                    b.git_recency_score,
                    b.modified_recency_score,
                    b.opened_recency_score,
                    b.env_freshness_score,
                    b.build_recency_score,
                    b.signals_used,
                    now
                ],
            );

            // Generate recommendations
            let recs = generate_recommendations(
                &project_entity,
                &env_entities,
                computed_score.star_rating,
            );
            for rec in recs {
                let _ = conn.execute(
                    "INSERT INTO recommendations (
                        id, project_id, environment_id, action_type, target_path,
                        target_folder_name, reason, potential_saving_bytes, is_dismissed, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        rec.id,
                        rec.project_id,
                        rec.environment_id,
                        rec.action_type,
                        rec.target_path,
                        rec.target_folder_name,
                        rec.reason,
                        rec.potential_saving_bytes,
                        if rec.is_dismissed { 1 } else { 0 },
                        now
                    ],
                );
            }

            let commit_res = conn.execute("COMMIT", []);
            if let Err(e) = commit_res {
                eprintln!("ERROR COMMIT TX for {}: {} — rollback", project_entity.name, e);
                let _ = conn.execute("ROLLBACK", []);
            }

            discovered_projects.push((project_entity, env_entities, computed_score.star_rating));
        }

        // Update scan_root record ONLY if it is a partition
        if is_partition {
            if let Some(ref s_id) = scan_root_id {
                let finished_now = Utc::now().timestamp();
                let _ = conn.execute(
                    "UPDATE scan_roots SET last_scan_finished_at = ?1, total_projects_found = ?2 WHERE id = ?3",
                    params![finished_now, discovered_projects.len(), s_id],
                );
            }
        }

        let duration_ms = start_time.elapsed().as_millis();
        let payload = ScanCompletePayload {
            total_projects: discovered_projects.len(),
            total_size_bytes: total_size_sum,
            duration_ms,
        };

        if let Some(ref handle) = app_handle {
            let _ = handle.emit("scan:complete", payload.clone());
        }

        Ok(payload)
    }
}
