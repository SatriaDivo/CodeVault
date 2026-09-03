use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub fn calculate_manifest_hash(dir: &Path, manifest_files: &[String]) -> Option<String> {
    let mut hasher = Sha256::new();
    let mut found_any = false;

    for mf in manifest_files {
        let mf_path = dir.join(mf);
        if mf_path.exists() {
            if let Ok(bytes) = fs::read(&mf_path) {
                hasher.update(&bytes);
                found_any = true;
            }
        }
    }

    // Also check lockfiles
    for lockfile in &[
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lockb",
        "Cargo.lock",
        "poetry.lock",
        "pubspec.lock",
    ] {
        let lock_path = dir.join(lockfile);
        if lock_path.exists() {
            if let Ok(bytes) = fs::read(&lock_path) {
                hasher.update(&bytes);
                found_any = true;
            }
        }
    }

    if found_any {
        Some(format!("{:x}", hasher.finalize()))
    } else {
        None
    }
}

pub fn generate_project_id(canonical_path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(canonical_path.as_bytes());
    format!("{:x}", hasher.finalize())
}
