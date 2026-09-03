//! Micro-benchmark for scanner hot path.
//! Measures: walk only, walk + manifest checks, walk + canonicalize.

use jwalk::WalkDirGeneric;
use std::path::Path;
use std::time::Instant;

fn main() {
    let datasets = [
        ("CodeVault", "D:/Belajar/Projek/CodeVault"),
        ("Portfolio", "D:/Belajar/Projek/portofolio"),
        ("Nexus-CMS", "D:/Belajar/Projek/Nexus-CMS"),
    ];

    for (name, path) in &datasets {
        let root = Path::new(path);
        if !root.exists() {
            continue;
        }

        // --- Warm up ---
        let _ = WalkDirGeneric::<((), ())>::new(root)
            .skip_hidden(false)
            .follow_links(false)
            .into_iter()
            .count();

        // Benchmark 1: walk only
        let start = Instant::now();
        let (mut files, mut dirs) = (0u64, 0u64);
        for entry in WalkDirGeneric::<((), ())>::new(root)
            .skip_hidden(false)
            .follow_links(false)
        {
            if entry.is_ok() {
                let e = entry.unwrap();
                if e.file_type.is_dir() {
                    dirs += 1;
                } else {
                    files += 1;
                }
            }
        }
        let walk_ms = start.elapsed().as_secs_f64() * 1000.0;

        // Benchmark 2: walk + check_manifests (project detection overhead)
        let start = Instant::now();
        let mut hits = 0u64;
        for entry in WalkDirGeneric::<((), ())>::new(root)
            .skip_hidden(false)
            .follow_links(false)
        {
            if let Ok(e) = entry {
                if e.file_type.is_dir() {
                    if check_manifests(&e.path()).len() > 0 {
                        hits += 1;
                    }
                }
            }
        }
        let manifest_ms = start.elapsed().as_secs_f64() * 1000.0;

        // Benchmark 3: walk + manifest + canonicalize (security overhead)
        let start = Instant::now();
        let mut canon_count = 0u64;
        for entry in WalkDirGeneric::<((), ())>::new(root)
            .skip_hidden(false)
            .follow_links(false)
        {
            if let Ok(e) = entry {
                if e.file_type.is_dir() {
                    if !check_manifests(&e.path()).is_empty() {
                        let raw = e
                            .path()
                            .canonicalize()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if raw.len() > 0 {
                            canon_count += 1;
                        }
                    }
                }
            }
        }
        let canon_ms = start.elapsed().as_secs_f64() * 1000.0;

        println!("=== {} ({} files, {} dirs) ===", name, files, dirs);
        let walk_files_per_sec = if walk_ms > 0.0 { (files as f64) / (walk_ms / 1000.0) } else { 0.0 };
        let manifest_files_per_sec = if manifest_ms > 0.0 { (files as f64) / (manifest_ms / 1000.0) } else { 0.0 };
        println!("  Walk only:       {:.2}ms  ({:.0} files/sec)", walk_ms, walk_files_per_sec);
        println!("  + manifest:      {:.2}ms  ({:.0} files/sec, {} project roots)", manifest_ms, manifest_files_per_sec, hits);
        println!("  + canonicalize:  {:.2}ms  ({} canonicalizes)", canon_ms, canon_count);
        let overhead_pct = if walk_ms > 0.0 { 100.0 * (canon_ms - walk_ms) / walk_ms } else { 0.0 };
        println!("  overhead:        {:.0}% (walk vs full path)", overhead_pct);
        println!();
    }
}

/// Minimal manifest check — mirrors the hot path in worker.rs
fn check_manifests(dir: &Path) -> Vec<&'static str> {
    let mut hits = Vec::new();
    // Only the most common checks (Node + Python + Rust = most common)
    if dir.join("package.json").exists() || dir.join("node_modules").exists() {
        hits.push("node");
    }
    if dir.join("Cargo.toml").exists() || dir.join("Cargo.lock").exists() {
        hits.push("rust");
    }
    if dir.join("pyproject.toml").exists() || dir.join("requirements.txt").exists() || dir.join(".venv").exists() {
        hits.push("python");
    }
    hits
}
