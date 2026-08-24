# CodeVault — Testing Plan

Author: Satria Divo Praditya
Companion to: SRS, System Architecture

This plan defines how we verify the Software Requirement Specification (SRS) is met. Every test case here traces directly to an FR or NFR.

Because CodeVault modifies user filesystems, testing is not just about functionality — it's about proving negative cases (e.g., proving it *doesn't* delete things when a token is stale).

---

## 1. Scanner Engine (FR-001 to FR-011)

### 1.1 Discovery & Permissions
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-SCAN-01 | Scan standard folder tree | All project roots detected | FR-001 |
| TC-SCAN-02 | Scan hidden folders (`.my-hidden-project/`) | Hidden folders scanned and detected | FR-001 |
| TC-SCAN-03 | Scan symlinked directories | Follows symlinks within root path | FR-001 |
| TC-SCAN-04 | Scan path with OS permission denial (e.g. `C:\System Volume Information`) | Skips path, logs warning, scan completes successfully without crashing | FR-001 |

### 1.2 Manifest Detection
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-SCAN-05 | Node project (`package.json`) | Detected as Node project | FR-002 |
| TC-SCAN-06 | Python project (`requirements.txt`) | Detected as Python project | FR-003 |
| TC-SCAN-07 | Python project (`pyproject.toml` only) | Detected as Python project | FR-003 |
| TC-SCAN-08 | Rust project (`Cargo.toml`) | Detected as Rust project | FR-004 |
| TC-SCAN-09 | Java project (`pom.xml`) | Detected as Java project | FR-005 |
| TC-SCAN-10 | Flutter project (`pubspec.yaml`) | Detected as Flutter project | FR-006 |
| TC-SCAN-11 | Go project (`go.mod`) | Detected as Go project | FR-007 |
| TC-SCAN-12 | .NET project (`.sln` or `.csproj`) | Detected as .NET project | FR-008 |
| TC-SCAN-13 | Git repo presence (`.git/`) | `git_present` flag set | FR-009 |
| TC-SCAN-14 | Multi-type project (e.g. `package.json` + `Cargo.toml` in same root) | Registered as single project with multiple types | FR-010 |

### 1.3 Boundary Cases
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-SCAN-15 | `package.json` inside a `node_modules` folder | NOT detected as separate project | FR-011 |

---

## 2. Storage Analyzer (FR-012 to FR-016, NFR-001, NFR-002)

### 2.1 Environment Detection
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-ANAL-01 | Node project with `node_modules` | Environment folder identified, size computed | FR-012, FR-013 |
| TC-ANAL-02 | Python project with `.venv` | Environment folder identified, size computed | FR-012, FR-013 |
| TC-ANAL-03 | Python project with `venv/` | Environment folder identified, size computed | FR-012, FR-013 |
| TC-ANAL-04 | Rust project with `target/` | Environment folder identified, size computed | FR-012, FR-013 |

### 2.2 Size & Caching
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-ANAL-05 | Project total size vs environment size | Total size correctly split into source vs environment | FR-014 |
| TC-ANAL-06 | Incremental scan (unchanged project) | Reads sizes from cache (fast pass) | FR-015 |
| TC-ANAL-07 | Incremental scan (modified manifest) | Re-walks project and updates sizes | FR-015 |
| TC-ANAL-08 | Force full re-scan | Bypasses cache, re-walks all directories | FR-016 |

### 2.3 Performance (NFR)
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-PERF-01 | Scan 1,000,000 files on NVMe SSD | Completes in < 60 seconds | NFR-001 |
| TC-PERF-02 | Incremental scan of 500 unchanged projects | Completes in < 5 seconds | NFR-002 |
| TC-PERF-03 | UI interaction during full scan | Buttons hover/click, scrolling works without frame freezes | NFR-003 |

---

## 3. Smart Cleanup (FR-017 to FR-023)

### 3.1 Scoring
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-CLEAN-01 | Project modified 1 day ago | Score high (5 stars), no recommendation | FR-017 |
| TC-CLEAN-02 | Project untouched for 400 days | Score low (1-2 stars), cleanup recommended | FR-017, FR-019 |
| TC-CLEAN-03 | Missing IDE recent-files signal | Signal excluded, remaining weights renormalized, project scored fairly | FR-018 |

### 3.2 Delete Safety (Critical)
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-SAFE-01 | Attempt batch delete without per-item confirmation | Action blocked / UI prevents | FR-021 |
| TC-SAFE-02 | Delete `node_modules` (regenerable) | Deletion succeeds, logged to history | FR-023 |
| TC-SAFE-03 | Try to recommend deletion of non-regenerable folder (e.g. data folder) | System never recommends it | FR-020 |
| TC-SAFE-04 | Execute delete with expired confirmation token | Rejected, user re-prompted | FR-022, NFR-017 |
| TC-SAFE-05 | Execute delete with token, but filesystem hash changed (stale token) | Rejected, re-scan triggered, user re-prompted | FR-022 |

---

## 4. Archive & Restore (FR-024 to FR-031)

### 4.1 Archive Creation
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-ARCH-01 | Archive typical project | Manifest snapshotted → env deleted → source compressed (.zst) → moved | FR-024..026 |
| TC-ARCH-02 | Verify archive record | Database links original path, archive path, and manifest snapshot | FR-027 |
| TC-ARCH-03 | Database rebuilt from scratch | Archives recovered from `_codevault_meta.json` sidecar | NFR-011 |
| TC-PERF-04 | Archive 2GB source tree | Completes in < 30 seconds | NFR-004 |

### 4.2 Restore Integrity
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-REST-01 | Restore Node project to valid destination | Decompresses, runs `npm install`, status = Success | FR-028, FR-029, FR-030 |
| TC-REST-02 | Restore Python project | Decompresses, runs `pip install -r requirements.txt`, status = Success | FR-029 |
| TC-REST-03 | Restore with warnings (e.g. npm audit warnings) | Status = Partial, warnings displayed to user | FR-030 |
| TC-REST-04 | Restore with failure (e.g. unreachable registry) | Status = Failed, error displayed | FR-030 |
| TC-REST-05 | Archive integrity after failed restore | Archive `.zst` file remains intact, unmodified | FR-031 |

---

## 5. UI & Resource Usage

### 5.1 Dashboard
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-UI-01 | Dashboard metrics | Shows total projects, total storage, savings, inactive count | FR-032 |
| TC-UI-02 | Project list filters | Filtering by type, score, and searching works correctly | FR-033 |
| TC-UI-03 | Project detail view | Shows size breakdown, score factors, recommendation | FR-034 |

### 5.2 Resource Limits
| Test Case | Description | Expected Outcome | SRS Ref |
|---|---|---|---|
| TC-RES-01 | Memory (idle) | < 150 MB resident memory | NFR-005 |
| TC-RES-02 | Memory (active scan) | < 500 MB resident memory | NFR-006 |
| TC-RES-03 | CPU (active scan) | Average < 20% on 4-core machine | NFR-007 |

---

## 6. Execution Strategy

- **Automated Unit Tests (Rust):** All Core Scanner logic (manifest matching, hash generation, incremental logic), Token Validation, and Score calculations.
- **Automated Integration Tests (Rust):** SQLite schema/migrations, DB queries, full Archive compress/decompress cycle using a mock filesystem folder.
- **Manual QA (Tauri + React):** Testing the full flow (UI → IPC → FileSystem) on Windows 10/11 machines with real, large developer workspaces. Crucial for verifying UI responsiveness (NFR-003) and memory limits (NFR-005/006).
- **Chaos Testing:** Deliberately corrupting/changing the filesystem mid-scan or mid-recommendation to verify the stale-token rejection logic (TC-SAFE-05).
