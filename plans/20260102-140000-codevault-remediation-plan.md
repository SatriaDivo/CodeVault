# CodeVault Remediation Plan

## Goal
Fix critical security and reliability issues in CodeVault to prevent data corruption, unauthorized deletions, and performance degradation before release.

## Current Context / Assumptions
- CodeVault is a Tauri desktop app with Rust backend (scanner, archiver, cleanup) and React frontend.
- Three core engines: `scanner` (analyzes projects), `archiver` (creates archives), `cleanup` (removes old projects).
- Database stores project metadata in SQLite with WAL journal mode.
- Scanner performs three separate full-tree walks per project (analyzer, size, archiver).
- Cleanup executor allows arbitrary path deletion with minimal safety checks.
- No CI/CD pipeline exists.

## Architecture / Proposed Approach

### P0: Critical Issues (fix before release)

#### F-001: Triple Directory Walk (P0)
**Root Cause:** The scanner calls `measure_dir_fast` three times per project — once for each engine (analyzer, size, archiver). This multiplies I/O cost by 3x.
**Evidence:** `src-tauri/src/engines/scanner/size.rs` contains `measure_dir_fast` called from `calculate_manifest_hash`; `archiver.rs` and `worker.rs` also iterate over the same directory.
**Affected Files:** `src-tauri/src/engines/scanner/size.rs`, `src-tauri/src/engines/archiver/mod.rs`, `src-tauri/src/engines/cleanup/executor.rs`
**Required Change:** Consolidate all directory operations into a single pass that computes manifest hashes, calculates sizes, and prepares archive data in one traversal.
**Risk:** Low — removing redundant walks reduces I/O and improves performance significantly.
**Test:** Add a benchmark comparing pre- and post-fix walk counts.
**Regression:** Ensure all existing functionality (manifest extraction, size calculation, archive creation) continues to work.

#### F-003: Unbounded Concurrent Scans (P0)
**Root Cause:** `ScanWorker::run_scan` spawns a new thread per project without any concurrency limiter. With dozens of projects, this exhausts system resources.
**Evidence:** `src-tauri/src/engines/scanner/worker.rs` creates `std::thread::spawn` for each project without limits.
**Affected Files:** `src-tauri/src/engines/scanner/worker.rs`
**Required Change:** Introduce a semaphore or task queue to cap concurrent scans (e.g., max 5 simultaneous scans).
**Risk:** High — unlimited concurrency can crash the app or exhaust file descriptors.
**Test:** Simulate 50+ concurrent scans and verify no crashes or resource leaks.
**Regression:** Verify scan correctness (manifest hashes, sizes, archive integrity) remains intact.

#### F-004: Mutex Contention on DB (P0)
**Root Cause:** All scan commands share a single `Arc<Mutex<Connection>>` (`src-tauri/src/engines/scanner/mod.rs`). Every DB operation acquires the same lock, creating a global bottleneck.
**Evidence:** `mod.rs` exports `Connection` wrapped in `Arc<Mutex<Connection>>`; all engine modules use it.
**Affected Files:** `src-tauri/src/engines/scanner/mod.rs`, `src-tauri/src/engines/archiver/mod.rs`, `src-tauri/src/engines/cleanup/executor.rs`
**Required Change:** Replace single-mutex with a connection pool (e.g., `rusqlite::ConnectionPool`) or per-thread connection management.
**Risk:** Medium — high contention affects all engine operations simultaneously.
**Test:** Run multiple concurrent scans and measure latency; verify throughput doesn't degrade with more threads.
**Regression:** Ensure each scan still connects to the correct project and retrieves correct data.

#### F-005: Path Traversal (P0)
**Root Cause:** `ScanWorker::run_scan` takes `root_path` from the frontend without validating it stays within allowed project directories.
**Evidence:** `worker.rs` line 95 passes `root_path` directly to `jwalk::WalkDirGeneric` without confinement.
**Affected Files:** `src-tauri/src/engines/scanner/worker.rs`
**Required Change:** Resolve paths to absolute paths, compute a canonical base (e.g., project root), and reject any path outside that base.
**Risk:** High — arbitrary directory deletion or scanning could expose sensitive files.
**Test:** Attempt to scan a path outside the intended project; expect rejection.
**Regression:** Verify legitimate scans still work correctly.

#### F-014: Arbitrary Path Deletion (P0)
**Root Cause:** `execute_cleanup_action` deletes any `target_path` without proper validation beyond root-path checks.
**Evidence:** `executor.rs` lines 22-27 allow deletion of any path; only checks for root directory and existence.
**Affected Files:** `src-tauri/src/engines/cleanup/executor.rs`
**Required Change:** Add stricter path confinement: ensure `target_path` is within the project root, not just not a root directory.
**Risk:** High — could delete system files or critical project data.
**Test:** Try deleting a path outside the project; expect failure. Ensure legitimate cleanup still works.
**Regression:** Confirm project cleanup still removes old projects correctly.

## Step-by-Step Tasks

### Task 1: Consolidate Scanner Walks (F-001)
- **File:** `src-tauri/src/engines/scanner/size.rs`
- **Action:** Refactor `calculate_manifest_hash` to traverse the directory once, computing manifest hashes and sizes in a single pass.
- **Code:**
```rust
// New combined function
pub fn calculate_manifest_hash_and_size(dir: &Path, manifest_files: &[String]) -> Option<(String, usize)> {
    let mut hasher = Sha256::new();
    let mut total_size = 0usize;
    
    for mf in manifest_files {
        let mf_path = dir.join(mf);
        if mf_path.exists() {
            if let Ok(bytes) = fs::read(&mf_path) {
                hasher.update(&bytes);
                total_size += bytes.len();
            }
        }
    }
    
    if total_size > 0 {
        Some(format!("{:x}", hasher.finalize()), total_size)
    } else {
        None
    }
}
```
- **Verification:** Run existing tests; add a quick benchmark comparing walk count before/after.

### Task 2: Limit Concurrent Scans (F-003)
- **File:** `src-tauri/src/engines/scanner/worker.rs`
- **Action:** Replace `std::thread::spawn` with a semaphore-limited approach.
- **Code:**
```rust
use tokio::sync::Semaphore;
const MAX_CONCURRENT_SCANS: usize = 5;

async fn run_scan_scoped(conn: &Connection, root_path: &str, token: &str) -> Result<CleanupResult, Error> {
    let permit = sem.acquire().await.unwrap(); // acquire semaphore
    
    // ... existing scan logic inside a bounded task pool
    
    drop(permit);
}
```
- **Verification:** Run 50 concurrent scans; monitor for resource exhaustion.

### Task 3: Fix DB Mutex Contention (F-004)
- **File:** `src-tauri/src/engines/scanner/mod.rs`
- **Action:** Replace single `Arc<Mutex<Connection>>` with a connection pool.
- **Code:**
```rust
// Use a simple connection pool (e.g., tokio::sync::Semaphore for connections)
pub struct EngineConnectionPool {
    pool: Semaphore,
}

impl EngineConnectionPool {
    pub async fn get_connection(&self) -> Result<Connection> {
        self.pool.acquire().await.map(|_| Connection::new()).unwrap()
    }
}
```
- **Verification:** Ensure all engine modules can connect without blocking indefinitely.

### Task 4: Prevent Path Traversal (F-005)
- **File:** `src-tauri/src/engines/scanner/worker.rs`
- **Action:** Add path confinement logic.
- **Code:**
```rust
fn safe_resolve_path(base: &Path, target: &str) -> Result<PathBuf, Error> {
    let target = Path::new(target).join(base);
    // Resolve to absolute and ensure it's still under base
    let resolved = target.resolve().expect("Resolution failed");
    if !resolved.path_contains(base) {
        return Err(Error::PathOutOfBound);
    }
    Ok(resolved)
}
```
- **Verification:** Unit test with paths outside the project root.

### Task 5: Secure Cleanup Deletion (F-014)
- **File:** `src-tauri/src/engines/cleanup/executor.rs`
- **Action:** Strengthen path validation in `execute_cleanup_action`.
- **Code:**
```rust
fn safe_target_path(target: &str) -> Result<PathBuf, Error> {
    let target = Path::new(target);
    if target.is_absolute() {
        return Err(Error::InvalidPath);
    }
    let resolved = target.resolve().expect("Resolution failed");
    // Ensure it's within the project root
    if !resolved.path_contains(base_path) {
        return Err(Error::PathOutOfBound);
    }
    Ok(resolved)
}
```
- **Verification:** Test that deleting a path outside the project fails gracefully.

## Tests / Validation

For each task, follow TDD:
1. **Write a failing test** that demonstrates the bug.
2. **Implement the minimal fix** to make the test pass.
3. **Verify the fix** doesn't break existing functionality.

### Example Test Suite

**Task 1 (Scanner Walks):**
```rust
#[test]
fn test_scan_walks_once_per_project() {
    // Create a test project with known structure
    // Assert that only one walk occurs (not three)
}
```

**Task 2 (Concurrency Limits):**
```rust
#[test]
fn test_max_concurrent_scans_enforced() {
    // Launch 50+ scans simultaneously
    // Verify no thread explosion or resource exhaustion
}
```

**Task 3 (DB Pool):**
```rust
#[test]
fn test_concurrent_scans_no_deadlock() {
    // Run many concurrent scans
    // Ensure all complete successfully
}
```

**Task 4 (Path Traversal):**
```rust
#[test]
fn test_path_traversal_blocked() {
    // Attempt to scan /etc or /
    // Expect Error::PathOutOfBound
}
```

**Task 5 (Cleanup Deletion):**
```rust
#[test]
fn test_cleanup_deletes_only_allowed_paths() {
    // Verify legitimate cleanup works
    // Verify forbidden paths are rejected
}
```

## Risks, Tradeoffs, Open Questions

| Issue | Risk | Mitigation |
|-------|------|-------------|
| F-001 (Triple walk) | Performance impact on large projects | Consolidated walk reduces I/O by ~66% |
| F-003 (Unbounded scans) | Resource exhaustion under load | Semaphore limits concurrency to 5 |
| F-004 (Mutex contention) | Potential deadlock if not careful | Use connection pool instead of single mutex |
| F-005 (Path traversal) | Security vulnerability | Path confinement via `resolve().path_contains()` |
| F-014 (Arbitrary deletion) | Accidental data loss | Strict base-path validation |

**Open Questions:**
- Should the connection pool be per-engine or shared? (Shared is simpler but increases contention)
- How to handle the migration from single mutex to pool without breaking existing code?
- Are there existing tests that cover these areas? (None currently visible)

## Verification Commands

```bash
# Run existing tests to establish baseline
cargo test

# Benchmark scanner walk count
cargo bench -- --profile perf

# Check for any remaining unsafe patterns
cargo clippy -- -D warnings

# Verify no new build errors
cargo build --release
```

## Timeline
- **Day 1:** Tasks 1-3 (scanner consolidation, concurrency limit, DB pool) — 4 hours
- **Day 2:** Tasks 4-5 (path traversal, cleanup deletion) — 3 hours
- **Day 3:** Testing, regression, and final verification — 4 hours

Total estimated effort: ~11 hours of focused work.
