# CodeVault Filesystem Safety Gate Audit

## Executive Summary

**CRITICAL VULNERABILITIES FOUND:**
- **F-101**: Path traversal in cleanup executor (arbitrary file deletion)
- **F-102**: Path traversal in scanner (arbitrary directory reading)
- **F-103**: Symlink handling allows escape from project boundary
- **F-104**: Archive extraction has no path validation (Zip Slip variant)
- **F-105**: Restore destination path not validated

**HIGH VULNERABILITIES:**
- **F-201**: No canonicalization before path operations
- **F-202**: UNC path handling not considered
- **F-203**: Drive-letter junction traversal
- **F-204**: Race condition between size measurement and deletion

---

## Issue-by-Issue Analysis

### F-101: CRITICAL - Path Traversal in Cleanup Executor

**Location:** `src-tauri/src/engines/cleanup/executor.rs:10-94`

**Root Cause:** 
The `execute_cleanup_action` function validates the path only for:
1. Existence (`path.exists()`)
2. Not a root directory (`len <= 3 || ends_with ":\" || == "/"`)

**Vulnerabilities:**
- Accepts relative paths from token (e.g., `../../..`)
- No canonicalization before check
- Token stores raw path string; any path gets propagated
- Windows junctions can point outside project boundary

**Attack Vector:**
1. Create cleanup token with `target_path = "../../../../windows/system32"`
2. Token validates (exists, not root)
3. `fs::remove_dir_all` deletes system files

**Evidence from code:**
```rust
// Line 11: Raw path from token
let path = Path::new(target_path);

// Lines 12-18: Only checks existence
if !path.exists() {
    return CleanupResult { success: false, error: Some("Target directory no longer exists".to_string()), ... };
}

// Lines 22-28: Trivial root check only
if path_str.len() <= 3 || path_str.ends_with(":\\") || path_str == "/" {
    return CleanupResult { success: false, error: Some("Cannot delete root directory".to_string()), ... };
}

// Lines 34-38: NO BOUNDARY CHECK - directly enters deletion
let delete_result = if path.is_dir() {
    fs::remove_dir_all(path)  // ← ARBITRARY DELETION
} else {
    fs::remove_file(path)
};
```

**Fix Required:**
```rust
// REQUIRED: Validate that path is within project boundary
fn validate_deletion_path(target_path: &str, project_root: &Path) -> Result<PathBuf, String> {
    let canonical_target = target_path.canonicalize()
        .map_err(|e| format!("Path resolution failed: {}", e))?;
    let canonical_root = project_root.canonicalize()
        .map_err(|e| format!("Root resolution failed: {}", e))?;
    
    if !canonical_target.starts_with(&canonical_root) {
        return Err("Path outside project boundary".to_string());
    }
    
    Ok(canonical_target)
}
```

---

### F-102: CRITICAL - Path Traversal in Scanner

**Location:** `src-tauri/src/engines/scanner/worker.rs` through `src-tauri/src/commands/scan.rs`

**Root Cause:**
- `root_path` in `start_scan` command (scan.rs:14) comes directly from frontend
- No validation that `root_path` is a legitimate project directory
- `Path::new(root_path)` used directly in `jwalk::WalkDirGeneric::new(target_root)` (worker.rs:95)

**Attack Vector:**
1. Frontend passes `root_path = "C:\\Program Files\\Windows"`
2. Scanner walks entire Windows directory
3. Manifest detection, size calculation, and archiving occur on system files

**Evidence from code:**
```rust
// scan.rs:14 - unvalidated input from frontend
pub async fn start_scan(
    app: AppHandle,
    root_path: String,  // ← NO VALIDATION
    force_full: Option<bool>,
) -> Result<(), String> {

// worker.rs:95 - passes directly to walker
let walker = jwalk::WalkDirGeneric::<((), ())>::new(target_root)
    .skip_hidden(false)
    .follow_links(false)
```

**Additional Vulnerability:** `follow_links(false)` is set, but:
- Symlinks are still traversed inline during the walk
- Junction points on Windows resolve to their target before being checked
- No check that resolved symlink target stays within bounds

**Fix Required:**
```rust
// REQUIRED: Path validation before scanning
fn validate_scan_root(root_path: &str) -> Result<PathBuf, String> {
    let path = Path::new(root_path);
    
    // Reject absolute system paths
    #[cfg(windows)]
    {
        let s = path.to_string_lossy().to_lowercase();
        let system_paths = ["c:\\windows", "c:\\program files", "c:\\program files (x86)"];
        for sys in &system_paths {
            if s.starts_with(sys) {
                return Err("Cannot scan system directories".to_string());
            }
        }
    }
    
    // Canonicalize and verify
    let canonical = path.canonicalize()
        .map_err(|e| format!("Path access denied: {}", e))?;
    
    // Verify it's a user-accessible directory (not system root)
    Ok(canonical)
}
```

---

### F-103: CRITICAL - Symlink Handling Allows Boundary Escape

**Location:** `worker.rs:95`, `restorer.rs:83`, `archiver.rs:101`
`follow_links(false)` ≠ no symlink issues

**Root Cause:**
- `jwalk::WalkDirGeneric` with `follow_links(false)` does NOT follow symlinks to other locations, BUT
- When iterating, `entry.path()` can still be a symlink pointing outside the tree
- `archiver.rs:108` uses `path.strip_prefix(project_path)` which preserves symlink paths
- `restorer.rs:83` calls `tar_archive.unpack(dest_dir)` which is vulnerable to Zip Slip

**Attack Vector (Symlink Escape):**
1. Create symlink in project: `ln -s /etc/passwd my_project/malicious`
2. Scan runs and follows file metadata
3. Archiver includes `malicious` in tar, storing it as a symlink
4. Restore creates symlink pointing to `/etc/passwd`
5. Reading from restored project reads `/etc/passwd`

**Attack Vector (Zip Slip via Restore):**
1. Malicious archive contains `../../../windows/system32/config/sam`
2. `tar_archive.unpack(dest_dir)` writes to arbitrary location
3. No validation of entry paths in archive

**Evidence from code:**
```rust
// archiver.rs:101-112 - Walk includes symlinks as entries
for entry in walkdir::WalkDir::new(project_path).into_iter().filter_entry(|e| {
    let file_name = e.file_name().to_string_lossy();
    !env_folders.contains(&file_name.as_ref())
}) {
    if let Ok(entry) = entry {
        let path = entry.path();
        if path.is_file() {
            if let Ok(rel_path) = path.strip_prefix(project_path) {
                let _ = tar_builder.append_path_with_name(path, rel_path);
            }
        }
    }
}

// restorer.rs:83 - unpack without validation
let mut tar_archive = tar::Archive::new(Cursor::new(uncompressed_data));
if let Err(e) = tar_archive.unpack(dest_dir) {
    // ← NO PATH VALIDATION
}
```

**Fix Required:**
```rust
// For archiving - reject symlinks that point outside project
fn safe_archive_entry(entry: &std::fs::DirEntry, project_root: &Path) -> Option<PathBuf> {
    let path = entry.path();
    
    // Skip symlinks entirely
    if path.is_symlink() {
        return None;
    }
    
    // Verify resolved path stays within project
    if let Ok(canonical) = path.canonicalize() {
        if !canonical.starts_with(project_root) {
            return None;
        }
    }
    
    Some(path)
}

// For restoring - validate each entry path
fn validate_tar_entry(entry: &tar::Entry, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let entry_path = entry.path()?.into_owned();
    let canonical_dest = dest_dir.canonicalize()?;
    let full_path = canonical_dest.join(entry_path);
    let canonical_entry = full_path.canonicalize()?;
    
    if !canonical_entry.starts_with(&canonical_dest) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Path traversal detected in archive entry"
        ));
    }
    
    Ok(full_path)
}
```

---

### F-104: CRITICAL - Archive Extraction Zip Slip Vulnerability

**Location:** `restorer.rs:83`

**Root Cause:**
- `tar::Archive::unpack()` extracts entries without validating paths
- Archive entries can contain `../` sequences
- No sanitization of entry paths before extraction

**Attack Vector:**
1. Malicious actor creates archive with entry `../../../../etc/cron.d/backdoor`
2. User restores archive
3. File written to system cron directory
4. Privilege escalation

**Evidence from code:**
```rust
// restorer.rs:83
let mut tar_archive = tar::Archive::new(Cursor::new(uncompressed_data));
if let Err(e) = tar_archive.unpack(dest_dir) {
    return RestoreOutcome {
        error_message: Some(format!("Failed to unpack files into destination: {}", e)),
        ...
    };
}
// ← NO PATH VALIDATION BEFORE UNPACK
```

**Fix Required:**
```rust
// Override default unpack behavior with validation
fn safe_unpack(archive: tar::Archive<std::io::Cursor<Vec<u8>>>, dest_dir: &Path) -> std::io::Result<()> {
    for entry in archive.into_iter() {
        let entry = entry?;
        let entry_path = entry.path()?.into_owned();
        
        // Reject absolute paths
        if entry_path.is_absolute() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Absolute path not allowed in archive"
            ));
        }
        
        // Reject parent directory references
        if entry_path.components().any(|c| c == std::path::Component::ParentDir) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Parent directory traversal not allowed in archive"
            ));
        }
        
        // Verify final path stays within destination
        let full_path = dest_dir.join(&entry_path);
        if !full_path.starts_with(dest_dir) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Path escapes destination directory"
            ));
        }
    }
    
    // Re-open archive and safely extract
    // (implementation would need to re-read or buffer entries)
    todo!("Implement safe extraction")
}
```

---

### F-105: MEDIUM - Restore Destination Path Not Validated

**Location:** `restorer.rs:46`

**Root Cause:**
- `destination_path` comes from frontend (or database) with no validation
- `fs::create_dir_all(dest_dir)` can create directories anywhere

**Attack Vector:**
1. Malicious archive_id points to record with `destination_path = "/root/.ssh"`
2. Restore creates `.ssh` directory
3. Potential for overwriting sensitive files

**Evidence:**
```rust
// restorer.rs:46
let dest_dir = Path::new(destination_path);
if let Err(e) = fs::create_dir_all(dest_dir) {
    // No validation that dest_dir is within expected workspace
}
```

**Fix Required:**
- Validate `destination_path` is within allowed workspace (e.g., `Archives` directory)
- Reject absolute paths, parent traversals

---

### F-201: HIGH - No Canonicalization Before Path Operations

**Location:** Multiple files

**Root Cause:**
- Paths compared as strings without canonicalization
- Case-insensitive filesystems (Windows) allow bypass
- `String` comparison not `PathBuf`/`Path` comparison

**Evidence:**
```rust
// cleanup/executor.rs:22-28
let path_str = path.to_string_lossy();
if path_str.len() <= 3 || path_str.ends_with(":\\\\") || path_str == "/" {
    // String comparison, not canonicalized path boundary check
}
```

**Attack:** `C:\Program Files\` vs `c:\program files\` vs `c:\progra~1\`

---

### F-202: HIGH - UNC Path Handling Not Considered

**Root Cause:**
- UNC paths like `\\server\share\file` not handled
- Can bypass drive-letter checks
- Network file deletion risk

**Example attack:** `\\?\C:\windows\system32` or `\\server\share\..\\..\\`

---

### F-203: HIGH - Drive-letter Junction Traversal

**Location:** Windows-specific

**Root Cause:**
- NTFS junctions mount one directory as another
- `C:\Users\Public\junction` → `C:\Windows\System32`
- Current check `path_str.len() <= 3` doesn't catch junction escapes

---

### F-204: MEDIUM - Race Condition (TOCTOU)

**Location:** `executor.rs:12-31`, `archiver.rs:60-158`

**Root Cause:**
- Time-of-check to time-of-use gap
- Size measured, path checked, then deleted
- File system can change between check and delete

**Timeline:**
1. `path.exists()` → true
2. Another process renames `critical_system_file` to `project/important_file`
3. `fs::remove_dir_all(path)` deletes the moved system file

---

## Test Cases Required

### Test 1: Path Traversal Prevention
```rust
#[test]
fn test_cleanup_rejects_traversal_paths() {
    let result = execute_cleanup_action(&conn, "../../../../windows/system32", &token);
    assert!(!result.success);
    assert!(result.error.unwrap().contains("outside"));
}

#[test]
fn test_cleanup_rejects_absolute_system_path() {
    let result = execute_cleanup_action(&conn, "C:\\Windows\\System32", &token);
    assert!(!result.success);
}
```

### Test 2: Symlink Boundary Check
```rust
#[test]
fn test_symlink_escape_blocked() {
    // Create project with symlink to /etc
    // Attempt archive/create
    // Should reject or skip symlink
}
```

### Test 3: Zip Slip Prevention
```rust
#[test]
fn test_archive_zip_slip_blocked() {
    // Create tar with entry ../../../etc/passwd
    // Attempt restore
    // Should reject entire archive or skip malicious entry
}
```

### Test 4: UNC Path Handling
```rust
#[test]
fn test_unc_path_rejected() {
    let result = execute_cleanup_action(&conn, "\\\\server\\share\\file", &token);
    assert!(!result.success);
}
```

### Test 5: Case-insensitive Bypass
```rust
#[test]
fn test_case_insensitive_path_bypass() {
    // On Windows, c:\windows and C:\WINDOWS same
    let result = execute_cleanup_action(&conn, "C:\\WINDOWS\\system32", &token);
    assert!(!result.success);
}
```

### Test 6: Junction Escape
```rust
#[test]
fn test_junction_escape_blocked() {
    // Create junction: project/junction -> C:\Windows
    // Attempt to delete via junction path
    // Should reject
}
```

---

## Remediation Priority

| Issue | Severity | Priority | Files |
|-------|----------|----------|-------|
| F-101 | CRITICAL | P0 | executor.rs |
| F-102 | CRITICAL | P0 | scan.rs, worker.rs |
| F-103 | CRITICAL | P0 | worker.rs, archiver.rs, restorer.rs |
| F-104 | CRITICAL | P0 | restorer.rs |
| F-105 | MEDIUM | P2 | restorer.rs |
| F-201 | HIGH | P1 | Multiple |
| F-202 | HIGH | P1 | scan.rs, restorer.rs |
| F-203 | HIGH | P1 | cleanup/mod.rs |
| F-204 | MEDIUM | P2 | executor.rs, archiver.rs |

---

## Required Infrastructure Changes

### New File: `src-tauri/src/utils/path_validation.rs`

```rust
use std::path::{Path, PathBuf};

/// Resolve and validate a path stays within allowed boundary
pub fn validate_path_within_boundary(
    target: &str,
    boundary: &Path,
) -> Result<PathBuf, String> {
    // Canonicalize both paths
    let canonical_target = Path::new(target)
        .canonicalize()
        .map_err(|e| format!("Cannot resolve path: {}", e))?;
    let canonical_boundary = boundary
        .canonicalize()
        .map_err(|e| format!("Cannot resolve boundary: {}", e))?;
    
    // Check containment
    if !canonical_target.starts_with(&canonical_boundary) {
        return Err("Path escapes allowed boundary".to_string());
    }
    
    Ok(canonical_target)
}

/// Check if path is a system/protected directory
pub fn is_protected_system_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy().to_lowercase();
        let protected = [
            "c:\\windows",
            "c:\\program files",
            "c:\\program files (x86)",
            "c:\\systemvolumeinformation",
            "c:\\Recycler",
            "c:\\Boot",
        ];
        protected.iter().any(|p| s.starts_with(p))
    }
    #[cfg(not(windows))]
    {
        let s = path.to_string_lossy();
        let protected = ["/etc", "/boot", "/var", "/root", "/proc", "/sys"];
        protected.iter().any(|p| s.starts_with(p))
    }
}

/// Validate path contains no traversal attempts
pub fn contains_traversal(path: &Path) -> bool {
    path.components().any(|c| c == std::path::Component::ParentDir)
}
```

---

## Verification Commands

```bash
# Build with sanitizers
cargo build

# Run filesystem safety tests
cargo test filesystem_safety

# Static analysis for path issues
cargo clippy -- -W clippy::pedantic
```

---

## Conclusion

**CodeVault is NOT SAFE for production deployment.** Critical path traversal vulnerabilities could allow arbitrary file deletion, system file modification, and potential privilege escalation. All destructive operations must implement comprehensive path validation before any code reaches production.

**Immediate actions required:**
1. Block all destructive operations (delete, restore, archive creation)
2. Implement path validation module
3. Add comprehensive edge-case tests
4. Security review of all filesystem interactions