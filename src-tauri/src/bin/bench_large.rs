use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    // Create a large synthetic fixture: 100K files in deep tree
    let fixture_root = std::env::temp_dir().join("codevault_bench_large");
    let _ = fs::remove_dir_all(&fixture_root);

    println!("Creating 100K file fixture...");
    let create_start = Instant::now();

    // 100 directories x 1000 files each = 100K files
    for d in 0..100 {
        let dir = fixture_root.join(format!("project_{:03}", d));
        fs::create_dir_all(&dir).unwrap();
        for f in 0..1000 {
            let path = dir.join(format!("file_{:04}.txt", f));
            fs::write(&path, format!("content {}", f)).unwrap();
        }
    }
    println!(
        "Fixture created in {:.2}s",
        create_start.elapsed().as_secs_f64()
    );

    // Benchmark: simple walk (matches scan_bench)
    let walk_start = Instant::now();
    let mut files = 0u64;
    let mut dirs = 0u64;
    for entry in jwalk::WalkDirGeneric::<((), ())>::new(&fixture_root)
        .skip_hidden(false)
        .follow_links(false)
    {
        if let Ok(e) = entry {
            if e.file_type.is_dir() {
                dirs += 1;
            } else {
                files += 1;
            }
        }
    }
    let walk_dur = walk_start.elapsed();
    println!(
        "Walk: {} files, {} dirs in {:.3}s",
        files,
        dirs,
        walk_dur.as_secs_f64()
    );

    // Cleanup
    let _ = fs::remove_dir_all(&fixture_root);
}
