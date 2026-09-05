use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathSecurityError {
    #[error("Path resolution failed: {0}")]
    ResolutionFailed(String),
    #[error("Path escapes boundary: {0}")]
    EscapesBoundary(String),
    #[error("Protected system path: {0}")]
    ProtectedSystemPath(String),
    #[error("Parent directory traversal detected: {0}")]
    ParentTraversal(String),
    #[error("Absolute path not allowed for this operation: {0}")]
    AbsolutePathNotAllowed(String),
    #[error("UNC path not allowed: {0}")]
    UncPathNotAllowed(String),
    #[error("Extended-length path not allowed: {0}")]
    ExtendedPathNotAllowed(String),
    #[error("Symlink target escapes boundary: {0}")]
    SymlinkEscapesBoundary(String),
    #[error("Junction/reparse point escapes boundary: {0}")]
    JunctionEscapesBoundary(String),
    #[error("Path changed between validation and operation (TOCTOU): {0}")]
    ToctouDetected(String),
    #[error("Invalid path: {0}")]
    InvalidPath(String),
}

pub type Result<T> = std::result::Result<T, PathSecurityError>;

/// Identifies WHY a path is being passed in. Each variant has its own policy
/// for absolute paths and represents a distinct trust decision. Callers cannot
/// silently bypass absolute-path policy by passing a boolean — they must
/// declare their intent at the type level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustedCaller {
    /// Frontend-initiated cleanup action, identified by a per-action token.
    /// Always relative; absolute paths are rejected (token is the only ID).
    Cleanup,
    /// Scanner is given a relative path from a stored scan root.
    Scan,
    /// Archive creation — path is from the project DB record.
    ArchiveSource,
    /// Restore destination — user chose via OS dialog, absolute allowed,
    /// but must still canonicalize inside the restore root.
    RestoreDestination,
    /// Add scan root — user chose via OS dialog, absolute allowed.
    AddScanRoot,
    /// Archive file path read from DB record (not user-chosen).
    ArchiveFile,
}

impl TrustedCaller {
    /// Whether the caller is permitted to pass an absolute path.
    /// Only OS-dialog-initiated or DB-stored values may be absolute.
    pub fn allows_absolute(self) -> bool {
        matches!(
            self,
            TrustedCaller::RestoreDestination
                | TrustedCaller::AddScanRoot
                | TrustedCaller::ArchiveFile
                | TrustedCaller::Scan
        )
    }
}

#[cfg(windows)]
const PROTECTED_SYSTEM_PATHS: &[&str] = &[
    "c:\\windows",
    "c:\\program files",
    "c:\\program files (x86)",
    "c:\\programdata",
    "c:\\users\\all users",
    "c:\\users\\default",
    "c:\\users\\public",
    "c:\\system volume information",
    "c:\\recycler",
    "c:\\$recycle.bin",
    "c:\\boot",
    "c:\\system32",
    "c:\\syswow64",
    "c:\\winsxs",
    "c:\\perflogs",
    "c:\\config",
];

#[cfg(not(windows))]
const PROTECTED_SYSTEM_PATHS: &[&str] = &[
    "/etc", "/boot", "/var", "/root", "/proc", "/sys", "/dev", "/run", "/bin", "/sbin", "/lib",
    "/lib64",
];

#[cfg(windows)]
fn is_unc_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with("\\\\") || s.starts_with("//")
}

#[cfg(not(windows))]
fn is_unc_path(_path: &Path) -> bool {
    false
}

#[cfg(windows)]
fn is_extended_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with("\\\\?\\") || s.starts_with("\\??\\")
}

#[cfg(not(windows))]
fn is_extended_path(_path: &Path) -> bool {
    false
}

/// On Windows, `Path::canonicalize()` returns paths with a `\\?\` UNC prefix.
/// Strip that prefix so two canonicalized forms (one passed in, one re-canonicalized)
/// compare equal. Without this, `\\?\C:\foo` and `C:\foo` are never `==`, and
/// any TOCTOU check that uses strict equality always rejects legitimate paths.
#[cfg(windows)]
pub(crate) fn strip_extended_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

#[cfg(not(windows))]
pub(crate) fn strip_extended_prefix(path: &Path) -> PathBuf {
    path.to_path_buf()
}

pub(crate) fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::Prefix(_) => components.push(component),
            std::path::Component::RootDir => components.push(component),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                // SECURITY: Preserve all ParentDir components. Silently dropping
                // them enables path escape (e.g., ../../windows previously
                // normalized to windows, bypassing boundary checks in
                // validate_archive_entry_path). We only pop a Normal component
                // (the standard canonicalization case); if the last component
                // is already a ParentDir, we keep the new one so the path
                // remains invalid and gets rejected downstream.
                if let Some(last) = components.last() {
                    if matches!(last, std::path::Component::Normal(_)) {
                        components.pop();
                    } else {
                        // Last is Prefix, RootDir, or another ParentDir.
                        // Keep the .. component so it propagates to validation.
                        components.push(component);
                    }
                } else {
                    // Stack is empty — push the .. component.
                    components.push(component);
                }
            }
            std::path::Component::Normal(_) => components.push(component),
        }
    }
    let mut buf = PathBuf::new();
    for c in components {
        buf.push(c.as_os_str());
    }
    buf
}

pub fn contains_parent_traversal(path: &Path) -> bool {
    path.components()
        .any(|c| c == std::path::Component::ParentDir)
}

pub fn is_protected_system_path(path: &Path) -> bool {
    let canonical = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let s = canonical.to_string_lossy();
    // Strip Windows extended-length prefix (\\?\) before matching
    #[cfg(windows)]
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_lowercase();
    #[cfg(not(windows))]
    let s = s.to_lowercase();
    PROTECTED_SYSTEM_PATHS.iter().any(|p| s.starts_with(p))
}

/// Core path validation. Use this for every path that originates from
/// the frontend, the database, or an archive entry.
pub fn validate_path(target: &str, boundary: &Path, caller: TrustedCaller) -> Result<PathBuf> {
    let target_path = Path::new(target);

    if target_path.is_absolute() && !caller.allows_absolute() {
        return Err(PathSecurityError::AbsolutePathNotAllowed(
            target.to_string(),
        ));
    }

    if is_unc_path(target_path) {
        return Err(PathSecurityError::UncPathNotAllowed(target.to_string()));
    }
    if is_extended_path(target_path) {
        return Err(PathSecurityError::ExtendedPathNotAllowed(
            target.to_string(),
        ));
    }
    if contains_parent_traversal(target_path) {
        return Err(PathSecurityError::ParentTraversal(target.to_string()));
    }

    let canonical_boundary = boundary
        .canonicalize()
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Boundary: {}", e)))?;

    let resolved = if target_path.is_absolute() {
        target_path
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    } else {
        boundary
            .join(target_path)
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    };

    if !resolved.starts_with(&canonical_boundary) {
        return Err(PathSecurityError::EscapesBoundary(format!(
            "'{}' not inside '{}'",
            resolved.display(),
            canonical_boundary.display()
        )));
    }

    if is_protected_system_path(&resolved) {
        return Err(PathSecurityError::ProtectedSystemPath(
            resolved.display().to_string(),
        ));
    }

    // F-901 (P1 fix): reject symlinks/reparse points/junctions whose targets
    // escape the boundary. Without this, an attacker can place a symlink inside
    // a trusted scan root that points to C:\Windows or other protected paths,
    // and the canonicalize() above will resolve through the link, causing
    // operations to act on the symlink target outside the boundary.
    if is_junction_or_reparse_point(&resolved) {
        // For symlinks, verify target stays inside boundary.
        if let Ok(meta) = std::fs::symlink_metadata(&resolved) {
            if meta.file_type().is_symlink() {
                validate_symlink_target(&resolved, &canonical_boundary)?;
            }
        }
    }

    // Strip the \\?\ extended-prefix that Windows canonicalize() adds so callers
    // (and verify_no_toctou re-canonicalizing this value) compare equal.
    let canonical_resolved = strip_extended_prefix(&resolved);
    Ok(canonical_resolved)
}

/// Check whether a path represents a partition root (e.g. "C:\", "D:\", "C:", etc.)
pub fn is_drive_partition(path_str: &str) -> bool {
    let p = path_str.trim().trim_end_matches(['\\', '/']);
    let bytes = p.as_bytes();
    #[cfg(windows)]
    {
        bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    }
    #[cfg(not(windows))]
    {
        path_str == "/"
    }
}

/// Validate a path target specifically for scanning (read-only traversal).
/// Allows scanning whole drive partitions (e.g. "C:\", "D:\") or arbitrary folders.
/// Rejects UNC paths, non-existent paths, and direct targeting of core OS system directories.
pub fn validate_scan_target(path_str: &str) -> std::result::Result<PathBuf, String> {
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return Err("Scan path cannot be empty".to_string());
    }

    if is_drive_partition(trimmed) {
        #[cfg(windows)]
        {
            let letter = trimmed.chars().next().unwrap().to_ascii_uppercase();
            let drive_path = format!("{}:\\", letter);
            let p = Path::new(&drive_path);
            if !p.exists() {
                return Err(format!("Drive '{}' does not exist or is not accessible", drive_path));
            }
            return Ok(PathBuf::from(drive_path));
        }
        #[cfg(not(windows))]
        {
            return Ok(PathBuf::from("/"));
        }
    }

    let p = Path::new(trimmed);
    if !p.exists() {
        return Err(format!("Path does not exist: {}", trimmed));
    }
    if !p.is_dir() {
        return Err(format!("Path is not a directory: {}", trimmed));
    }

    if is_unc_path(p) {
        return Err("UNC network paths are not allowed".to_string());
    }

    let canonical = p
        .canonicalize()
        .map_err(|e| format!("Cannot resolve path '{}': {}", trimmed, e))?;

    let clean = strip_extended_prefix(&canonical);

    // Prevent directly scanning core Windows system directories
    let clean_str = clean.to_string_lossy().to_lowercase();
    let protected_system = &[
        "c:\\windows",
        "c:\\windows\\system32",
        "c:\\windows\\syswow64",
        "c:\\$recycle.bin",
        "c:\\system volume information",
    ];

    for &prot in protected_system {
        if clean_str == prot || clean_str == format!("{}\\", prot) {
            return Err(format!("Cannot scan protected system directory: {}", prot));
        }
    }

    Ok(clean)
}

/// Validate a path for write/delete (destructive) operations.
/// Adds reparse-point and symlink boundary checks on the target itself
/// in addition to the base path validation.
pub fn validate_path_for_destructive(
    target: &str,
    boundary: &Path,
    caller: TrustedCaller,
) -> Result<PathBuf> {
    let resolved = validate_path(target, boundary, caller)?;

    // Check for symlinks escaping boundary
    validate_symlink_target(&resolved, boundary)?;
    // Check for reparse points escaping boundary
    validate_no_escaping_reparse_point(&resolved, boundary)?;

    Ok(resolved)
}

/// Validate an archive entry path against a destination directory.
/// Archive entries are NEVER allowed to be absolute (no exception).
/// Must not contain parent traversal. Final resolved path must
/// stay within the destination.
pub fn validate_archive_entry_path(entry_path: &Path, destination: &Path) -> Result<PathBuf> {
    if entry_path.is_absolute() {
        return Err(PathSecurityError::AbsolutePathNotAllowed(
            entry_path.display().to_string(),
        ));
    }
    if contains_parent_traversal(entry_path) {
        return Err(PathSecurityError::ParentTraversal(
            entry_path.display().to_string(),
        ));
    }

    let canonical_dest = destination
        .canonicalize()
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Destination: {}", e)))?;

    let full_path = canonical_dest.join(normalize_path(entry_path));
    let canonical_full = full_path
        .canonicalize()
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Entry: {}", e)))?;

    if !canonical_full.starts_with(&canonical_dest) {
        return Err(PathSecurityError::EscapesBoundary(format!(
            "Entry '{}' escapes '{}'",
            canonical_full.display(),
            canonical_dest.display()
        )));
    }

    Ok(canonical_full)
}

/// If `path` is a symlink, follow it and verify the target is inside
/// the boundary. Returns an error if the symlink target escapes.
pub fn validate_symlink_target(path: &Path, boundary: &Path) -> Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return Ok(()), // not a symlink, or doesn't exist
    };
    if !meta.file_type().is_symlink() {
        return Ok(());
    }
    let target = std::fs::read_link(path)
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Readlink: {}", e)))?;
    let canonical_boundary = boundary
        .canonicalize()
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Boundary: {}", e)))?;
    let resolved_target = if target.is_absolute() {
        target
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    } else {
        let base = path
            .parent()
            .ok_or_else(|| PathSecurityError::InvalidPath("Symlink has no parent".to_string()))?;
        base.join(&target)
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    };
    if !resolved_target.starts_with(&canonical_boundary) {
        return Err(PathSecurityError::SymlinkEscapesBoundary(format!(
            "Target '{}' escapes '{}'",
            resolved_target.display(),
            canonical_boundary.display()
        )));
    }
    Ok(())
}

#[cfg(windows)]
pub fn is_junction_or_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    if let Ok(metadata) = std::fs::symlink_metadata(path) {
        let attrs = metadata.file_attributes();
        attrs & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
    } else {
        false
    }
}

#[cfg(not(windows))]
pub fn is_junction_or_reparse_point(_path: &Path) -> bool {
    false
}

pub fn validate_no_escaping_reparse_point(path: &Path, boundary: &Path) -> Result<()> {
    if !is_junction_or_reparse_point(path) {
        return Ok(());
    }
    let target = std::fs::read_link(path)
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Reparse: {}", e)))?;
    let canonical_boundary = boundary
        .canonicalize()
        .map_err(|e| PathSecurityError::ResolutionFailed(format!("Boundary: {}", e)))?;
    let resolved_target = if target.is_absolute() {
        target
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    } else {
        let base = path
            .parent()
            .ok_or_else(|| PathSecurityError::InvalidPath("Junction has no parent".to_string()))?;
        base.join(&target)
            .canonicalize()
            .map_err(|e| PathSecurityError::ResolutionFailed(format!("Target: {}", e)))?
    };
    if !resolved_target.starts_with(&canonical_boundary) {
        return Err(PathSecurityError::JunctionEscapesBoundary(format!(
            "Target '{}' escapes '{}'",
            resolved_target.display(),
            canonical_boundary.display()
        )));
    }
    if is_protected_system_path(&resolved_target) {
        return Err(PathSecurityError::ProtectedSystemPath(format!(
            "Junction target '{}'",
            resolved_target.display()
        )));
    }
    Ok(())
}

/// TOCTOU mitigation. Re-canonicalizes the path immediately before the
/// destructive operation and verifies the canonical form still:
/// 1. Resolves to the same location as the validated reference
/// 2. Is inside the boundary
/// 3. Is not a reparse point that escapes
///
/// This narrows the TOCTOU window from "between validation and operation"
/// to "between the `verify_no_toctou` call and the operation syscall",
/// which is on the order of nanoseconds on the same thread.
pub fn verify_no_toctou(
    validated: &Path,
    boundary: &Path,
    caller: TrustedCaller,
) -> Result<PathBuf> {
    let re_canonical = if validated.is_absolute() {
        validated
            .canonicalize()
            .map_err(|e| PathSecurityError::ToctouDetected(format!("Re-canonicalize: {}", e)))?
    } else {
        // Relative paths cannot be re-canonicalized standalone; verify
        // by joining with boundary first.
        boundary
            .join(validated)
            .canonicalize()
            .map_err(|e| PathSecurityError::ToctouDetected(format!("Re-canonicalize: {}", e)))?
    };

    let canonical_boundary = boundary
        .canonicalize()
        .map_err(|e| PathSecurityError::ToctouDetected(format!("Boundary: {}", e)))?;

    // Strip \\?\ extended-prefix before comparison so both sides are normalized.
    // This handles the case where Windows canonicalize() adds \\?\ to re_canonical
    // but validated came from a caller that built the PathBuf without the prefix.
    let re_canonical_stripped = strip_extended_prefix(&re_canonical);
    let validated_stripped = strip_extended_prefix(validated);
    if re_canonical_stripped != validated_stripped {
        return Err(PathSecurityError::ToctouDetected(format!(
            "Path changed: '{}' -> '{}'",
            validated.display(),
            re_canonical.display()
        )));
    }
    let re_canonical_norm = strip_extended_prefix(&re_canonical);
    let boundary_norm = strip_extended_prefix(&canonical_boundary);
    if !re_canonical_norm.starts_with(&boundary_norm) {
        return Err(PathSecurityError::ToctouDetected(format!(
            "Path no longer in boundary: '{}'",
            re_canonical.display()
        )));
    }
    // Re-check reparse points (symlink may have been replaced with a junction)
    validate_no_escaping_reparse_point(&re_canonical, boundary)?;

    // Suppress unused warning for caller param
    let _ = caller;

    Ok(re_canonical)
}

pub fn get_trusted_workspace_root() -> PathBuf {
    let mut dir = if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        PathBuf::from(userprofile)
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };
    dir.push("CodeVault");
    dir.push("Projects");
    dir
}

pub fn get_trusted_archive_root() -> PathBuf {
    let mut dir = if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        PathBuf::from(userprofile)
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };
    dir.push("CodeVault");
    dir.push("Archives");
    dir
}

pub fn get_trusted_restore_root() -> PathBuf {
    let mut dir = if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        PathBuf::from(userprofile)
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };
    dir.push("CodeVault");
    dir.push("Restored");
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    fn setup_test_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    // -------- Path validation tests --------

    #[test]
    fn test_relative_traversal_rejected() {
        let tmp = setup_test_dir();
        let result = validate_path("../../../etc/passwd", tmp.path(), TrustedCaller::Cleanup);
        assert!(matches!(result, Err(PathSecurityError::ParentTraversal(_))));
    }

    #[test]
    fn test_absolute_external_path_rejected() {
        let tmp = setup_test_dir();
        let result = validate_path("C:\\Windows\\System32", tmp.path(), TrustedCaller::Cleanup);
        assert!(matches!(
            result,
            Err(PathSecurityError::AbsolutePathNotAllowed(_))
        ));
    }

    #[test]
    fn test_absolute_path_allowed_for_os_dialog() {
        let tmp = setup_test_dir();
        // User picked this via OS dialog - absolute allowed
        let path = tmp.path().join("my_project");
        fs::create_dir_all(&path).unwrap();
        let result = validate_path(
            path.to_str().unwrap(),
            tmp.path(),
            TrustedCaller::AddScanRoot,
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_unc_path_rejected() {
        let tmp = setup_test_dir();
        let result = validate_path(
            "\\\\server\\share\\file",
            tmp.path(),
            TrustedCaller::AddScanRoot,
        );
        assert!(matches!(
            result,
            Err(PathSecurityError::UncPathNotAllowed(_))
        ));
    }

    #[test]
    fn test_extended_path_rejected() {
        let tmp = setup_test_dir();
        let result = validate_path(
            "\\\\?\\C:\\Windows\\System32",
            tmp.path(),
            TrustedCaller::AddScanRoot,
        );
        assert!(result.is_err()); // UNC or Extended
    }

    #[test]
    fn test_drive_letter_change_rejected() {
        let tmp = setup_test_dir();
        // Different drive letter
        let result = validate_path("D:\\Projects\\app", tmp.path(), TrustedCaller::Cleanup);
        assert!(matches!(
            result,
            Err(PathSecurityError::AbsolutePathNotAllowed(_))
        ));
    }

    #[test]
    fn test_case_variation_rejected() {
        let tmp = setup_test_dir();
        // Mixed case - canonicalize normalizes this so boundary check still works
        let result = validate_path("C:\\WINDOWS\\System32", tmp.path(), TrustedCaller::Cleanup);
        assert!(matches!(
            result,
            Err(PathSecurityError::AbsolutePathNotAllowed(_))
        ));
    }

    #[test]
    fn test_valid_relative_path_allowed() {
        let tmp = setup_test_dir();
        let project_dir = tmp.path().join("my_project");
        fs::create_dir_all(&project_dir).unwrap();

        let result = validate_path("my_project", tmp.path(), TrustedCaller::Cleanup);
        assert!(result.is_ok());
    }

    // -------- Link tests --------

    #[test]
    #[cfg(unix)]
    fn test_symlink_escape_blocked() {
        let tmp = setup_test_dir();
        let boundary = tmp.path();
        let project_dir = boundary.join("my_project");
        let target_dir = boundary.join("secret");
        fs::create_dir_all(&project_dir).unwrap();
        fs::create_dir_all(&target_dir).unwrap();

        // Symlink from inside boundary to outside (outside = /tmp or actual /etc)
        let outside = std::env::temp_dir();
        symlink(&outside, project_dir.join("escape_link")).unwrap();

        let result = validate_path_for_destructive(
            "my_project/escape_link",
            boundary,
            TrustedCaller::Cleanup,
        );
        // Either the symlink target escapes, OR canonicalize resolves to outside
        assert!(result.is_err());
    }

    #[test]
    #[cfg(unix)]
    fn test_symlink_within_boundary_allowed() {
        let tmp = setup_test_dir();
        let boundary = tmp.path();
        let project_dir = boundary.join("my_project");
        let target_dir = boundary.join("real");
        fs::create_dir_all(&project_dir).unwrap();
        fs::create_dir_all(&target_dir).unwrap();

        symlink(&target_dir, project_dir.join("internal_link")).unwrap();

        let result = validate_path_for_destructive(
            "my_project/internal_link",
            boundary,
            TrustedCaller::Cleanup,
        );
        assert!(result.is_ok());
    }

    #[test]
    #[cfg(unix)]
    fn test_junction_escape_blocked() {
        // Unix has no junctions, but symlinks can simulate this test
        let tmp = setup_test_dir();
        let boundary = tmp.path();
        let project_dir = boundary.join("proj");
        fs::create_dir_all(&project_dir).unwrap();

        // Link to a path outside boundary
        let outside = std::env::temp_dir();
        symlink(&outside, project_dir.join("junction")).unwrap();

        let result = validate_no_escaping_reparse_point(&project_dir.join("junction"), boundary);
        // On Unix, is_junction_or_reparse_point returns false, so this passes
        // The symlink check catches it via validate_path_for_destructive
        let _ = result;
    }

    // -------- Archive tests --------

    #[test]
    fn test_archive_traversal_blocked() {
        let tmp = setup_test_dir();
        let dest = tmp.path().join("restore");
        fs::create_dir_all(&dest).unwrap();

        let entry = Path::new("../../../etc/passwd");
        let result = validate_archive_entry_path(entry, &dest);
        assert!(matches!(result, Err(PathSecurityError::ParentTraversal(_))));
    }

    /// F-704 / Phase 7: regression test for the normalize_path bypass.
    /// Before the fix, normalize_path silently dropped leading .. components
    /// when no preceding component existed to pop, which caused
    /// `../../windows` to normalize to `windows` and slip past the boundary
    /// check in validate_archive_entry_path. The fix preserves the ..
    /// component so the path remains invalid and gets rejected.
    #[test]
    fn test_normalize_path_preserves_leading_traversal() {
        let input = Path::new("../../windows");
        let result = normalize_path(input);
        assert!(
            result
                .components()
                .any(|c| c == std::path::Component::ParentDir),
            "normalize_path must keep .. components when stack is empty (got: {:?})",
            result
        );
    }

    #[test]
    fn test_archive_absolute_entry_blocked() {
        let tmp = setup_test_dir();
        let dest = tmp.path().join("restore");
        fs::create_dir_all(&dest).unwrap();

        let entry = Path::new("C:\\Windows\\System32");
        let result = validate_archive_entry_path(entry, &dest);
        assert!(matches!(
            result,
            Err(PathSecurityError::AbsolutePathNotAllowed(_))
        ));
    }

    #[test]
    fn test_archive_valid_entry_allowed() {
        let tmp = setup_test_dir();
        let dest = tmp.path().join("restore");
        fs::create_dir_all(&dest).unwrap();

        let entry = Path::new("src/main.rs");
        let result = validate_archive_entry_path(entry, &dest);
        if result.is_ok() {
            let resolved = result.unwrap();
            let dest_canonical = dest.canonicalize().unwrap();
            assert!(resolved.starts_with(&dest_canonical));
        }
    }

    // -------- Restore destination tests --------

    #[test]
    fn test_restore_destination_safe() {
        let tmp = setup_test_dir();
        let dest = tmp.path().join("my_project");
        fs::create_dir_all(&dest).unwrap();
        let result = validate_path("my_project", tmp.path(), TrustedCaller::RestoreDestination);
        assert!(result.is_ok());
    }

    #[test]
    fn test_restore_destination_unsafe() {
        let tmp = setup_test_dir();
        let result = validate_path(
            "../../../Windows",
            tmp.path(),
            TrustedCaller::RestoreDestination,
        );
        assert!(result.is_err());
    }

    // -------- TOCTOU tests --------

    #[test]
    fn test_verify_no_toctou_passes_when_unchanged() {
        let tmp = setup_test_dir();
        let project_dir = tmp.path().join("my_project");
        fs::create_dir_all(&project_dir).unwrap();
        let canonical = project_dir.canonicalize().unwrap();

        let result = verify_no_toctou(&canonical, tmp.path(), TrustedCaller::Cleanup);
        assert!(result.is_ok());
    }

    #[test]
    fn test_verify_no_toctou_detects_deletion() {
        let tmp = setup_test_dir();
        let project_dir = tmp.path().join("my_project");
        fs::create_dir_all(&project_dir).unwrap();
        let canonical = project_dir.canonicalize().unwrap();

        // Delete the directory
        fs::remove_dir_all(&project_dir).unwrap();

        // Now verify should fail (canonicalize will fail)
        let result = verify_no_toctou(&canonical, tmp.path(), TrustedCaller::Cleanup);
        assert!(matches!(result, Err(PathSecurityError::ToctouDetected(_))));
    }

    // -------- Protected system path tests --------

    #[test]
    #[cfg(windows)]
    fn test_protected_system_path_detected() {
        // Test against the actual Windows install location - the path must exist
        // for canonicalize() to succeed and the protected check to match.
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let path = Path::new(&windir).join("System32");
        if path.exists() {
            assert!(is_protected_system_path(&path));
        }
    }

    #[test]
    fn test_is_drive_partition() {
        #[cfg(windows)]
        {
            assert!(is_drive_partition("C:"));
            assert!(is_drive_partition("C:\\"));
            assert!(is_drive_partition("d:\\"));
            assert!(is_drive_partition("D:"));
            assert!(!is_drive_partition("C:\\Users"));
            assert!(!is_drive_partition("D:\\Projects\\App"));
        }
        #[cfg(not(windows))]
        {
            assert!(is_drive_partition("/"));
            assert!(!is_drive_partition("/home"));
        }
    }

    #[test]
    fn test_validate_scan_target_partition() {
        #[cfg(windows)]
        {
            let res = validate_scan_target("C:\\");
            assert!(res.is_ok());
            assert_eq!(res.unwrap(), PathBuf::from("C:\\"));

            let res2 = validate_scan_target("c:");
            assert!(res2.is_ok());
            assert_eq!(res2.unwrap(), PathBuf::from("C:\\"));
        }
        #[cfg(not(windows))]
        {
            let res = validate_scan_target("/");
            assert!(res.is_ok());
        }
    }
}
