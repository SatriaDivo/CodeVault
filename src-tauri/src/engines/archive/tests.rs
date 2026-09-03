//! Phase 6 archive/restore tests.
//!
//! These tests use real temp directories, real SQLite DBs, and real filesystem
//! operations to verify archive creation and restoration safety.

use crate::engines::archive::archiver::{compute_sha256, verify_archive_on_disk};
use crate::models::ArchiveResult;
use std::fs;
use std::path::Path;

/// Test: verify_archive_on_disk rejects a non-existent file.
#[test]
fn test_verify_on_disk_nonexistent() {
    let result = verify_archive_on_disk(Path::new("/nonexistent/archive.zst"));
    assert!(result.is_err(), "verify must fail for non-existent path");
}

/// Test: verify_archive_on_disk rejects a truncated (non-zstd) file.
#[test]
fn test_verify_on_disk_invalid_data() {
    let tmp = tempfile::TempDir::new().unwrap();
    let fake = tmp.path().join("fake.zst");
    fs::write(&fake, b"this is not a zstd archive").unwrap();
    let result = verify_archive_on_disk(&fake);
    assert!(result.is_err(), "verify must reject invalid zstd data");
    drop(tmp); // cleanup
}

/// Test: compute_sha256 produces consistent hex output for same content.
#[test]
fn test_sha256_consistent() {
    let tmp = tempfile::TempDir::new().unwrap();
    let file = tmp.path().join("data.bin");
    fs::write(&file, b"hello world").unwrap();
    let hash1 = compute_sha256(&file).unwrap();
    let hash2 = compute_sha256(&file).unwrap();
    assert_eq!(hash1, hash2, "same content must produce same hash");
    assert_eq!(hash1.len(), 64, "SHA-256 hex must be 64 chars");
    drop(tmp);
}

/// Test: compute_sha256 fails for non-existent file.
#[test]
fn test_sha256_nonexistent() {
    let result = compute_sha256(Path::new("/nonexistent/file"));
    assert!(result.is_err());
}

/// Test: verify_archive_on_disk accepts a valid tar.zst and counts entries.
#[test]
fn test_verify_on_disk_valid_archive() {
    let tmp = tempfile::TempDir::new().unwrap();
    let archive_path = tmp.path().join("project.tar.zst");

    // Build a minimal tar in memory.
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_path("hello.txt").unwrap();
    header.set_size(5);
    header.set_mode(0o644);
    header.set_cksum();
    let _ = builder.append(&header, &b"hello"[..]);
    let tar_bytes = builder.into_inner().unwrap();
    let compressed = zstd::encode_all(&tar_bytes[..], 3).unwrap();
    fs::write(&archive_path, &compressed).unwrap();

    let result = verify_archive_on_disk(&archive_path).unwrap();
    let (count, size) = result;
    assert!(count >= 1, "should count at least the hello.txt entry");
    assert!(size > 0, "archive size must be positive");

    drop(tmp);
}

/// Test: archive result structure serializes correctly.
#[test]
fn test_archive_result_serialization() {
    let r = ArchiveResult {
        success: true,
        error: None,
        archive_path: Some("/path/to/archive.zst".to_string()),
        archive_size_bytes: Some(1024),
    };
    let json = serde_json::to_string(&r).unwrap();
    assert!(json.contains("\"success\":true"));
    assert!(json.contains("\"archive_path\""));
    assert!(json.contains("\"archive_size_bytes\":1024"));

    let r2 = ArchiveResult {
        success: false,
        error: Some("disk full".to_string()),
        archive_path: None,
        archive_size_bytes: None,
    };
    let json2 = serde_json::to_string(&r2).unwrap();
    assert!(json2.contains("\"success\":false"));
    assert!(json2.contains("disk full"));
}

/// Test: F-606 / F-607 safety — archive entry validation must reject path traversal.
/// This tests the path_security module's validate_archive_entry_path.
#[test]
fn test_archive_entry_traversal_rejected() {
    use crate::utils::path_security::validate_archive_entry_path;
    use std::path::PathBuf;

    let dest = PathBuf::from("/tmp/cv_dest");
    let result = validate_archive_entry_path(Path::new("../../../etc/passwd"), &dest);
    assert!(result.is_err(), "parent traversal must be rejected");
}

/// Test: archive entry must reject absolute paths.
#[test]
fn test_archive_entry_absolute_rejected() {
    use crate::utils::path_security::validate_archive_entry_path;
    use std::path::PathBuf;

    let dest = PathBuf::from("/tmp/cv_dest");
    let result = validate_archive_entry_path(Path::new("/etc/passwd"), &dest);
    assert!(result.is_err(), "absolute archive entry must be rejected");
}

/// Test: valid relative archive entry is accepted.
#[test]
fn test_archive_entry_valid_relative() {
    use crate::utils::path_security::validate_archive_entry_path;

    let tmp = tempfile::TempDir::new().unwrap();
    let dest = tmp.path().join("project");
    fs::create_dir_all(&dest).unwrap();
    // canonicalize() requires the full path to exist on disk.
    fs::create_dir_all(dest.join("src")).unwrap();
    fs::write(dest.join("src/main.rs"), b"// hello").unwrap();

    let result = validate_archive_entry_path(Path::new("src/main.rs"), &dest);
    assert!(result.is_ok(), "valid relative path must be accepted");
    drop(tmp);
}
