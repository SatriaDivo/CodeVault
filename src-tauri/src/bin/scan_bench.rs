use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    // Find a test fixture
    let fixtures = [
        "D:/Belajar/Projek/CodeVault",
        "D:/Belajar/Projek/portofolio",
        "D:/Belajar/Projek/Nexus-CMS",
    ];

    for fixture in &fixtures {
        let path = PathBuf::from(fixture);
        if !path.exists() {
            continue;
        }

        let start = Instant::now();
        let (files, dirs) = walk_count(&path);
        let elapsed = start.elapsed();

        println!(
            "Dataset: {}\n  Files: {}\n  Dirs: {}\n  Duration: {:.2}s\n",
            fixture,
            files,
            dirs,
            elapsed.as_secs_f64()
        );
    }
}

fn walk_count(root: &PathBuf) -> (u64, u64) {
    let files = Arc::new(AtomicU64::new(0));
    let dirs = Arc::new(AtomicU64::new(0));

    for entry in jwalk::WalkDirGeneric::<((), ())>::new(root)
        .skip_hidden(false)
        .follow_links(false)
    {
        if let Ok(entry) = entry {
            if entry.file_type.is_dir() {
                dirs.fetch_add(1, Ordering::Relaxed);
            } else {
                files.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    (files.load(Ordering::Relaxed), dirs.load(Ordering::Relaxed))
}
