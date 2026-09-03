//! Phase 10 micro-benchmark: scanner hot path breakdown
//! Measures walk, manifest, canonicalize, size, db insert individually

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use walkdir::WalkDir;

fn warmup(path: &Path) {
    for _ in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {}
}

fn bench_walk(path: &Path) -> Duration {
    let start = Instant::now();
    let mut count = 0u64;
    for entry in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            count += 1;
        }
    }
    start.elapsed()
}

fn bench_walk_jwalk(path: &Path) -> Duration {
    let start = Instant::now();
    let mut count = 0u64;
    for entry in jwalk::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            count += 1;
        }
    }
    let elapsed = start.elapsed();
    println!("jwalk: {} files in {:.3}s ({:.0} files/sec)", count, elapsed.as_secs_f64(), count as f64 / elapsed.as_secs_f64());
    elapsed
}

fn bench_walk_only(path: &Path) -> Duration {
    let start = Instant::now();
    let mut files = 0u64;
    let mut dirs = 0u64;
    for entry in jwalk::WalkDir::new(path).follow_links(false) {
        if let Ok(e) = entry {
            if e.file_type().is_dir() { dirs += 1; } else { files += 1; }
        }
    }
    let elapsed = start.elapsed();
    println!("walk: {} files, {} dirs in {:.3}s ({:.0} files/sec)",
        files, dirs, elapsed.as_secs_f64(), files as f64 / elapsed.as_secs_f64());
    elapsed
}

fn bench_stat(path: &Path) -> Duration {
    let start = Instant::now();
    let mut count = 0u64;
    for entry in jwalk::WalkDir::new(path).follow_links(false) {
        if let Ok(e) = entry {
            if e.file_type().is_file() {
                if std::fs::metadata(e.path()).is_ok() { count += 1; }
            }
        }
    }
    let elapsed = start.elapsed();
    println!("stat: {} files in {:.3}s ({:.0} files/sec)",
        count, elapsed.as_secs_f64(), count as f64 / elapsed.as_secs_f64());
    elapsed
}

fn bench_canonicalize(path: &Path) -> Duration {
    let start = Instant::now();
    let mut count = 0u64;
    for entry in jwalk::WalkDir::new(path).follow_links(false) {
        if let Ok(e) = entry {
            if e.file_type().is_file() {
                if e.path().canonicalize().is_ok() { count += 1; }
            }
        }
    }
    let elapsed = start.elapsed();
    println!("canonicalize: {} files in {:.3}s ({:.0} files/sec)",
        count, elapsed.as_secs_f64(), count as f64 / elapsed.as_secs_f64());
    elapsed
}

fn main() {
    let datasets = [
        ("CodeVault", "D:/Belajar/Projek/CodeVault"),
        ("Portfolio",  "D:/Belajar/Projek/portofolio"),
        ("Nexus-CMS", "D:/Belajar/Projek/Nexus-CMS"),
    ];

    for (name, path_str) in &datasets {
        let path = Path::new(path_str);
        if !path.exists() { continue; }
        println!("\n=== {} ===", name);
        warmup(path);

        let walk_t  = bench_walk_only(path);
        let _stat_t = bench_stat(path);
        let _canon_t = bench_canonicalize(path);
        let _jw_t   = bench_walk_jwalk(path);

        // cumulative check: walk + stat
        let start = Instant::now();
        for entry in jwalk::WalkDir::new(path).follow_links(false) {
            if let Ok(e) = entry {
                if e.file_type().is_file() {
                    let _ = std::fs::metadata(e.path()).is_ok();
                    let _ = e.path().canonicalize();
                }
            }
        }
        let cum = start.elapsed();
        println!("cumulative(walk+stat+canon): {:.3}s", cum.as_secs_f64());
        println!("  breakdown: walk={:.3}s stat={:.3}s canon={:.3}s",
            walk_t.as_secs_f64(), (_stat_t).as_secs_f64(), (_canon_t).as_secs_f64());
        println!("  walk+stat+canon vs cumulative: {:.1}% overhead",
            (walk_t.as_secs_f64() + _stat_t.as_secs_f64() + _canon_t.as_secs_f64()) / cum.as_secs_f64() * 100.0 - 100.0);
    }
}
