//! Bench: 14x exists() per dir vs single read_dir()

use std::fs;
use std::path::Path;
use std::time::Instant;

const MANIFEST_NAMES: &[&str] = &[
    "package.json", "node_modules", "pyproject.toml", "requirements.txt", "Pipfile",
    ".venv", "venv", "env", "Cargo.toml", "pom.xml", "build.gradle", "build.gradle.kts",
    ".gradle", "pubspec.yaml", ".dart_tool", "go.mod", "vendor",
];

fn detect_old(dir: &Path) -> bool {
    // Simulate the existing 14 exists() calls
    dir.join("package.json").exists() ||
    dir.join("node_modules").exists() ||
    dir.join("pyproject.toml").exists() ||
    dir.join("requirements.txt").exists() ||
    dir.join("Pipfile").exists() ||
    dir.join(".venv").exists() ||
    dir.join("venv").exists() ||
    dir.join("env").exists() ||
    dir.join("Cargo.toml").exists() ||
    dir.join("pom.xml").exists() ||
    dir.join("build.gradle").exists() ||
    dir.join("build.gradle.kts").exists() ||
    dir.join(".gradle").exists() ||
    dir.join("pubspec.yaml").exists() ||
    dir.join(".dart_tool").exists() ||
    dir.join("go.mod").exists() ||
    dir.join("vendor").exists()
}

fn detect_new(dir: &Path) -> bool {
    // Single read_dir, check names in memory
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if MANIFEST_NAMES.contains(&name) {
                    return true;
                }
            }
        }
    }
    false
}

fn main() {
    let root = Path::new("D:/Belajar/Projek/Nexus-CMS");
    let mut old_total = 0u128;
    let mut new_total = 0u128;
    let mut count = 0u64;

    // Walk and bench both methods on the same directories
    for entry in walkdir::WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_dir() {
            let s = Instant::now();
            let _ = detect_old(entry.path());
            old_total += s.elapsed().as_micros();

            let s = Instant::now();
            let _ = detect_new(entry.path());
            new_total += s.elapsed().as_micros();

            count += 1;
            if count >= 1000 { break; } // sample
        }
    }

    println!("Over {} directories:", count);
    println!("  OLD (14x exists()):    {} µs total ({:.1} µs/dir)", old_total, old_total as f64 / count as f64);
    println!("  NEW (1x read_dir()):   {} µs total ({:.1} µs/dir)", new_total, new_total as f64 / count as f64);
    println!("  Speedup: {:.1}x", old_total as f64 / new_total as f64);
}
