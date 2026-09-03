use crate::engines::scanner::size::measure_dir_fast;
use crate::models::{DuplicateDependency, GlobalCache};
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;

pub fn analyze_global_caches() -> Vec<GlobalCache> {
    let mut caches = Vec::new();

    let mut userprofile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| userprofile.clone());
    let localappdata = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| userprofile.clone());

    // NPM Cache
    let npm_cache1 = appdata.join("npm-cache");
    let npm_cache2 = userprofile.join(".npm");
    let npm_target = if npm_cache1.exists() {
        npm_cache1
    } else {
        npm_cache2
    };
    if npm_target.exists() {
        caches.push(GlobalCache {
            name: "NPM Cache".to_string(),
            path: npm_target.to_string_lossy().to_string(),
            size_bytes: measure_dir_fast(&npm_target),
        });
    }

    // Cargo Registry
    let cargo_cache = userprofile.join(".cargo").join("registry");
    if cargo_cache.exists() {
        caches.push(GlobalCache {
            name: "Cargo Registry".to_string(),
            path: cargo_cache.to_string_lossy().to_string(),
            size_bytes: measure_dir_fast(&cargo_cache),
        });
    }

    // Pub Cache
    let pub_cache1 = localappdata.join("Pub").join("Cache");
    let pub_cache2 = userprofile.join(".pub-cache");
    let pub_target = if pub_cache1.exists() {
        pub_cache1
    } else {
        pub_cache2
    };
    if pub_target.exists() {
        caches.push(GlobalCache {
            name: "Pub Cache".to_string(),
            path: pub_target.to_string_lossy().to_string(),
            size_bytes: measure_dir_fast(&pub_target),
        });
    }

    // Pip Cache
    let pip_cache1 = localappdata.join("pip").join("Cache");
    let pip_cache2 = userprofile.join(".cache").join("pip");
    let pip_target = if pip_cache1.exists() {
        pip_cache1
    } else {
        pip_cache2
    };
    if pip_target.exists() {
        caches.push(GlobalCache {
            name: "Pip Cache".to_string(),
            path: pip_target.to_string_lossy().to_string(),
            size_bytes: measure_dir_fast(&pip_target),
        });
    }

    caches
}

pub fn get_node_manifests(conn: &Connection) -> Vec<String> {
    let mut stmt = match conn
        .prepare("SELECT manifest_files FROM projects WHERE project_types LIKE '%Node%'")
    {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let rows = stmt.query_map([], |row| {
        let json_str: String = row.get(0)?;
        Ok(json_str)
    });

    let mut all_manifests = Vec::new();
    if let Ok(iter) = rows {
        for row in iter.flatten() {
            if let Ok(manifests) = serde_json::from_str::<Vec<String>>(&row) {
                for m in manifests {
                    if m.ends_with("package.json") {
                        all_manifests.push(m);
                    }
                }
            }
        }
    }

    all_manifests
}

pub fn analyze_duplicate_dependencies_from_manifests(
    all_manifests: Vec<String>,
) -> Vec<DuplicateDependency> {
    let mut dep_counts: HashMap<String, i64> = HashMap::new();
    for m in all_manifests {
        if let Ok(content) = std::fs::read_to_string(&m) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(deps) = json.get("dependencies").and_then(|d| d.as_object()) {
                    for key in deps.keys() {
                        *dep_counts.entry(key.clone()).or_insert(0) += 1;
                    }
                }
                if let Some(dev_deps) = json.get("devDependencies").and_then(|d| d.as_object()) {
                    for key in dev_deps.keys() {
                        *dep_counts.entry(key.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let mut duplicates: Vec<DuplicateDependency> = dep_counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(package_name, count)| DuplicateDependency {
            package_name,
            count,
        })
        .collect();

    duplicates.sort_by(|a, b| b.count.cmp(&a.count));
    duplicates.truncate(10);

    duplicates
}
