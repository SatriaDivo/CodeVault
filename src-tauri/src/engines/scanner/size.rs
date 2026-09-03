use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};

pub struct ProjectSizeResult {
    pub total_size_bytes: i64,
    pub source_size_bytes: i64,
    pub env_size_bytes: i64,
    pub env_sizes: Vec<(String, i64)>, // (env_path, size_bytes)
    pub last_modified_at: Option<i64>,
}

/// Fast single-pass directory size computation.
/// Instead of walking the project tree twice (once for envs, once for source),
/// we walk ONCE and bucket files into "env" or "source" based on path prefix.
pub fn compute_project_sizes(project_root: &Path, env_folder_names: &[&str]) -> ProjectSizeResult {
    // Collect existing env directories
    let env_paths: Vec<PathBuf> = env_folder_names
        .iter()
        .map(|name| project_root.join(name))
        .filter(|p| p.is_dir())
        .collect();

    let env_path_strings: Vec<String> = env_paths
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    let mut source_total: i64 = 0;
    let mut env_total: i64 = 0;
    let mut env_size_map: Vec<(String, i64)> =
        env_path_strings.iter().map(|p| (p.clone(), 0i64)).collect();
    let mut latest_mtime: i64 = 0;

    // Single-pass walk over the project directory
    for entry in jwalk::WalkDirGeneric::<((), ())>::new(project_root)
        .skip_hidden(false)
        .follow_links(false)
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        if entry.file_type.is_dir() {
            continue;
        }

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        let file_size = meta.len() as i64;
        let path_str = entry.path().to_string_lossy().to_string();

        // Check if this file belongs to any env folder
        let mut is_env = false;
        for (env_path, env_size) in env_size_map.iter_mut() {
            if path_str.starts_with(env_path.as_str()) {
                *env_size += file_size;
                is_env = true;
                break;
            }
        }

        if is_env {
            env_total += file_size;
        } else {
            source_total += file_size;
        }

        // Track modified time
        if let Ok(modified) = meta.modified() {
            if let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH) {
                let sec = dur.as_secs() as i64;
                if sec > latest_mtime {
                    latest_mtime = sec;
                }
            }
        }
    }

    ProjectSizeResult {
        total_size_bytes: source_total + env_total,
        source_size_bytes: source_total,
        env_size_bytes: env_total,
        env_sizes: env_size_map,
        last_modified_at: if latest_mtime > 0 {
            Some(latest_mtime)
        } else {
            None
        },
    }
}

/// A fast directory size measurer using jwalk
pub fn measure_dir_fast(dir: &Path) -> i64 {
    let mut total: i64 = 0;
    for entry in jwalk::WalkDirGeneric::<((), ())>::new(dir)
        .skip_hidden(false)
        .follow_links(false)
    {
        if let Ok(entry) = entry {
            if !entry.file_type.is_dir() {
                if let Ok(meta) = entry.metadata() {
                    total += meta.len() as i64;
                }
            }
        }
    }
    total
}
