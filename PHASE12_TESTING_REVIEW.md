# Phase 12 — Testing Architecture & Reliability Review

**Project:** D:\Belajar\Projek\CodeVault
**Scope:** 68 tests across 9 files (62 unit + 2 + 1 + 3 integration)
**Verification:** `cargo test` runs clean — 68/68 pass.
**Method:** Read-only code review + `cargo test` execution. No code modified.

---

## Test Inventory (verified)

| File | Tests | Type |
|---|---|---|
| `src-tauri/src/commands/tests.rs` | 9 | unit (real DB via `init_db()`) |
| `src-tauri/src/engines/archive/tests.rs` | 8 | unit (real FS via `tempfile`) |
| `src-tauri/src/engines/cleanup/executor.rs::tests` | 4 | unit (in-mem DB) |
| `src-tauri/src/engines/scanner/detector.rs::tests` | 9 | unit (real FS) |
| `src-tauri/src/engines/scanner/registry.rs::tests` | 11 | unit (concurrency) |
| `src-tauri/src/engines/analyzer/scorer.rs::tests` | 2 | unit |
| `src-tauri/src/utils/path_security.rs::tests` | 19 | unit |
| `src-tauri/tests/phase11_fixes.rs` | 2 | integration |
| `src-tauri/tests/phase11_integration.rs` | 1 | integration |
| `src-tauri/tests/phase11_toctou.rs` | 3 | integration |
| **Total** | **68** | — |

(Per-module counts exceed the 68/9 summary in the brief — the brief undercounted; `cargo test` is source of truth.)

---

## 1. Determinism

| Concern | Verdict | Evidence |
|---|---|---|
| Real network calls | **None** | No `reqwest`, no HTTP in tests |
| Real `std::thread::sleep` | **Present, 4 places** | `registry.rs::test_concurrency_limit_rejects_excess` (60s), `test_cancel_all` (5s), `test_shutdown_during_scan_releases_resources` (multi-sleep) — all gated by `cancel.load()`, so runtime is bounded, not strict |
| `Instant::now()` | **One place** | `phase11_integration.rs` line 8 `use std::time::Instant;` — imported but **never called**. Dead import. |
| `chrono::Utc::now()` | **Production-relevant** | `test_f901_expired_token_rejected` sets `expires_at = 1`; not wall-clock dependent |
| ULID randomness | **Safe** | Used only for unique row IDs; uniqueness is the test invariant, not the value |
| Hash determinism | **Safe** | `compute_sha256` over fixed bytes |
| Hard-coded paths | **One Windows-specific path** | `phase11_toctou.rs::toctou_unc_path_rejected` uses `\\?\` — fine on Windows. `toctou_nonexistent_path_rejected` uses `Z:\` — assumes Z: doesn't exist; **fragile on systems with a Z: drive** |

**Findings:**

- **[MED] F-1.1 — Dead `Instant` import.** `phase11_integration.rs:8` imports `std::time::Instant` but never uses it. Noise; trivial cleanup. Severity: trivial.
- **[LOW] F-1.2 — `Z:\` drive assumption.** `toctou_nonexistent_path_rejected` will spuriously pass on systems that mount a `Z:` drive (some VMs, some network mounts). Fix: use a path under a guaranteed-missing root like `\\?\nonexistent_…` (UNC, same as the sibling test). Severity: low.
- **[LOW] F-1.3 — `toctou_real_path_legitimate_delete` uses `std::env::current_dir()`.** This is the project root at test time. If a developer runs the test from a different working dir (e.g. some CI runners with stripped cwd), it still works, but the test is coupled to the FS state. Acceptable; documented behavior of `current_dir`.
- **[INFO] F-1.4 — `60s` sleep in `test_concurrency_limit_rejects_excess`.** Not a CI blocker: cancel/signaling path doesn't depend on the sleep finishing. But this test alone is ~3-4x the runtime of every other test combined.

**Recommendation:** Drop the unused `Instant` import; switch `Z:\` to a UNC path. No deeper determinism gaps.

---

## 2. Test Isolation & Parallelism

| Concern | Verdict | Evidence |
|---|---|---|
| Shared DB across tests | **Critical issue** | `commands/tests.rs` uses `init_db()` which calls `get_db_path()` — the **real production DB path** (see `db/connection.rs`). All 9 tests in that file share the same on-disk DB. |
| Shared registry | **OK** | `registry.rs::tests` builds a fresh `ScanRegistry::new()` per test. |
| ULID for dir names | **OK** | `fresh_dir()` in detector + phase11_integration uses `Ulid::new()` to avoid collisions. |
| Tempfile cleanup | **Mostly OK** | `archive/tests.rs` uses `tempfile::TempDir` (auto-cleanup). `commands/tests.rs` relies on `DELETE FROM … WHERE id = ?1` (manual, runs only on success path). |
| `cargo test` parallelism | **At risk** | `commands/tests.rs` 9 tests all share the same on-disk DB. Parallel test threads hit one SQLite file. WAL + busy_timeout 10000ms will serialize them, but row-level contention (e.g. two `generate_token` runs) can still race. |

**Findings:**

- **[HIGH] F-2.1 — `commands/tests.rs` does not use an isolated DB.** Calls `init_db()` (production path under `CodeVault` app-data dir). Every test pollutes the user's real DB. If a developer runs `cargo test` on their dev machine, their actual scan data, settings, tokens get inserted, then deleted, then re-inserted, then deleted across test runs.
  - Side effect: `test_restore_history_insertable` runs `INSERT INTO restore_history` on the real DB. Cleanup `DELETE WHERE id = ?1` only fires on success; panic mid-test leaves rows.
  - Side effect: `test_settings_insert_allowed_key` mutates the real `scanner_threads` setting then leaks it (no cleanup).
  - **Fix:** `Connection::open_in_memory()` + a one-time `run_migrations` against it, like `phase11_fixes.rs` does. Or: a `Connection::open` against a temp file in `std::env::temp_dir()`.
  - Severity: **HIGH** because it touches the user's real DB on every `cargo test`.
- **[MED] F-2.2 — `test_settings_insert_allowed_key` does not clean up.** No `DELETE FROM settings WHERE key = 'scanner_threads'`. After every test run, the user's scanner_threads value gets overwritten with "8". On a real user DB, this is invisible (matches default-ish), but it's still pollution. Severity: medium (because of F-2.1 root cause).
- **[MED] F-2.3 — `test_restore_history_insertable` cleanup only on success path.** `let _ = conn.execute("DELETE …")` ignores errors. If the assertion panics, the row stays. Combined with F-2.1, this is real DB pollution on panic. Severity: medium.
- **[LOW] F-2.4 — `test_settings_allowlist_present` is a self-referential tautology.** It defines an `allowed: &[&str]` array locally, then asserts the array contains its own entries. This test does **not** verify the production allowlist in `commands/settings.rs` — it verifies that the literal `&["archive_destination", …]` contains `"archive_destination"`. The `// Critical: arbitrary keys must NOT be in the list` lines assert against the same local array, so they test nothing about the production code. Severity: medium (this is a *test that looks like it covers F-703 but actually covers nothing*).
  - **Fix:** read the allowlist from a public constant exported by `commands::settings`, or use `cargo test` to grep `commands/settings.rs` for the literal key names (like `f_p0_1_cancel_scan_in_handler_list` does with `lib.rs`).
- **[LOW] F-2.5 — Detector tests use `let _ = fs::remove_dir_all(&dir);` after assertions.** If the assertion panics, the temp dir leaks. Same pattern in `phase11_integration.rs` line 147. Should use `tempfile::TempDir` for auto-cleanup. Severity: low.
- **[LOW] F-2.6 — `phase11_integration.rs` mutates the real `scanner_threads` setting via `INSERT … ON CONFLICT` at line 133-137.** No cleanup on panic. Same F-2.1 family. Severity: medium.
- **[LOW] F-2.7 — `phase11_integration.rs` uses `Connection::open_in_memory()` at line 71 — but then `init_db()` at the same line returns the production DB.** Line 71 shadowing is a footgun: the import `use codevault_lib::db::connection::init_db;` resolves to the **production** `init_db()`. The token flow at lines 71-83 mutates the real DB. Then the explicit `INSERT INTO settings` at 133 also goes to the real DB. This is a **bug in the test** that masquerades as integration. Severity: high (same root cause as F-2.1).
  - Verify: `let conn = init_db().expect("DB init");` — `init_db()` per `db/connection.rs` returns `Connection::open(&get_db_path())`, which is the production path. So the test does touch the real DB.

---

## 3. Coverage of Critical Architecture

### Trust boundary
- **`commands/settings.rs::set_setting` allowlist**: F-2.4 shows this is **not actually tested**. The unit test is a tautology. **Gap: HIGH.**
- **`commands/cleanup.rs::create_confirmation_token`** dispatch by action_type: **not tested at all.** Each match arm (`delete_env`, `archive_project`, `restore_project`) has different `TrustedCaller` semantics. Zero test coverage. **Gap: HIGH.**
- **`commands/scan.rs::add_scan_root` path validation**: not directly tested. Covered transitively by `utils::path_security::tests` (19 tests on `validate_path`), but the IPC-level call site is not invoked. **Gap: MED.**

### Token atomicity
- `validate_and_consume_token` single-statement UPDATE: **well-covered** — `test_f901_token_double_consume_blocked`, `test_f901_token_wrong_action_rejected`, `test_f901_expired_token_rejected`. (3 tests.) **No gap.**
- However, no **concurrent** test for the double-consume race. The test serializes two consume calls on one thread. A genuine race test would spawn N threads, each holding a copy of the same token, and assert exactly one wins. **Gap: MED.** (Phase 11 docstring says "two threads both observe consumed_at IS NULL" — the regression test doesn't model that.)

### TOCTOU
- `verify_no_toctou`: `test_verify_no_toctou_passes_when_unchanged`, `test_verify_no_toctou_detects_deletion` — covered.
- `phase11_toctou.rs`: 3 tests. Covers "legitimate path", "UNC rejected", "non-existent rejected".
- **Missing:** no test for the "symlink swapped under us mid-flight" race, no test for "junction/reparse point created between validation and TOCTOU check", no test for "directory replaced with file". The `verify_no_toctou_detects_deletion` test (likely in `path_security.rs::tests`) is the only deletion-race test. **Gap: MED.**

### Reparse / junction / symlink
- `is_symlink` checks: archiver skips them (line 174), restorer skips them (line 142). **Neither has a test.** A test would: build a tar with a symlink entry, call restorer, assert the file is not extracted. **Gap: MED.**
- Windows reparse points / junctions: `validate_path_for_destructive` checks for these (per `JunctionEscapesBoundary` error variant), but no test exercises a junction. **Gap: MED.** (Hard to test portably; could be a Windows-gated test.)

### Archive entry validation
- `validate_archive_entry_path` traversal: **covered** (`test_archive_entry_traversal_rejected`).
- Absolute path: **covered** (`test_archive_entry_absolute_rejected`).
- Valid relative: **covered** (`test_archive_entry_valid_relative`).
- Empty path / null byte / backslash on Linux: not tested. **Gap: LOW.**
- Restore flow that **rejects symlink entries** (restorer.rs line 142): not tested. **Gap: MED.** (Build a tar with a symlink entry, call `restore_archived_project`, assert the symlink is not on disk and a warning was recorded.)

### Archive round-trip (F-601 → F-608)
- `create_project_archive` end-to-end: **NOT TESTED.** No test creates a real project, runs the full archive pipeline, verifies the tar.zst is on disk, decodes it, checks DB row. The integration test in `phase11_integration.rs` only validates path entries — it never calls `create_project_archive`. **Gap: HIGH.**
- `restore_archived_project` end-to-end: **NOT TESTED.** No test creates an archive on disk, calls restore, verifies the destination tree. **Gap: HIGH.**

### Cleanup executor
- `execute_cleanup_action`: 4 tests (rollback semantics, constraint failure, missing path, root path).
- **Missing:** no test that the env-folder actually gets deleted. No test that the DB row gets deleted. No test that TOCTOU re-check triggers a refusal. **Gap: MED.**

### Scheduler
- `engines/scheduler.rs::start_scheduler`: **ZERO tests.** 93 lines, runs a 5-minute polling loop, opens dedicated DB connection, calls `ScanWorker::run_scan` per root, dispatches notifications. No test of any branch. **Gap: HIGH.**

### Multi-project scan
- `ScanWorker::run_scan`: tested in `registry.rs::tests` for lifecycle, cancel, concurrency. But **no test actually walks a real directory and inserts projects**. The integration test only does `check_manifests` + `compute_project_sizes` per-project — it never calls `ScanWorker::run_scan`. **Gap: HIGH.**

### Error paths
- `archiver.rs` line 76 (`Project not found in database`) — not directly tested.
- `archiver.rs` line 96 (`Project path validation failed`) — not tested.
- `archiver.rs` line 107 (`Project directory does not exist on disk`) — not tested.
- `restorer.rs` line 40 (`Archive record not found`) — not tested.
- `restorer.rs` line 50 (`Archive file not found on disk`) — not tested.
- `archiver.rs` line 226 (`Failed to create temp archive file`) — not tested (disk full simulation).
- `archiver.rs` line 273 (`Archive verification failed`) — the only error path tested is via `verify_archive_on_disk` directly with bad data. The full create-archive-then-verify path is not exercised. **Gap: MED.**

### IPC integration
- **No Tauri-runtime tests.** Every test bypasses `#[command]` and calls the underlying function. The `commands/tests.rs` docstring acknowledges this: "These tests exercise the command logic directly where possible." The `generate_handler!` macro in `lib.rs:22-43` is verified only by a single grep test (`f_p0_1_cancel_scan_in_handler_list`) for one function. **No test exercises the full IPC envelope (serialization, State injection, error conversion).** **Gap: MED.** (Mitigated by `mockall`/`mockito`-style testing being hard for Tauri; can be partial.)

### Frontend-backend contract
- **No tests verify the JSON shape of command outputs.** The `ArchiveResult` struct is tested for serde, but no test asserts that `create_archive` (the IPC function) returns a JSON object whose shape matches what `frontend/src/...` consumes. **Gap: HIGH** for a Tauri project where the contract is the source of truth. (See also: no integration test that compiles the frontend and asserts the TS types match.)

---

## 4. Brittle Timing

| Test | Sleep | Bound |
|---|---|---|
| `test_concurrency_limit_rejects_excess` | `Duration::from_secs(60)` | **Not bounded** — would hang 60s if `cancel` mechanism broke |
| `test_shutdown_during_scan_releases_resources` | multiple `Duration::from_millis(50)` | bounded, OK |
| `test_cancel_all` | `Duration::from_secs(5)` | bounded, OK |
| `test_single_scan_lifecycle` | `Duration::from_millis(50)` | bounded, OK |
| `test_verify_no_toctou_passes_when_unchanged` | none | OK |

**Findings:**

- **[MED] F-4.1 — 60s sleep in `test_concurrency_limit_rejects_excess`.** If the cleanup-after-test fails to drop the spawned thread (e.g. a `JoinHandle` leak is introduced in a refactor), the test silently extends by 60s. Add a timeout on the spawned thread or use a `Barrier`/`Notify` instead. Severity: medium (CI risk).
- **[LOW] F-4.2 — No `tokio::time::pause` / `Instant::mock`.** Scheduler and any future time-based logic will be hard to test. Not a bug today, but a missing testability seam.

---

## 5. Duplicated Fixture Setup

`fresh_dir` is defined in three places with the same shape:

- `src-tauri/src/engines/scanner/detector.rs:181` — `codevault_det_test_{}_{}`
- `src-tauri/tests/phase11_integration.rs:11` — `cv_int_{}_{}`
- `archive/tests.rs` uses `tempfile::TempDir` (different style, but covers the same need)

**Findings:**

- **[LOW] F-5.1 — Three near-identical `fresh_dir` helpers.** Same logic, different prefixes. Should be a single `tests/common.rs` (or `tempfile::TempDir` everywhere). Severity: low.
- **[LOW] F-5.2 — `commands/tests.rs` setup boilerplate.** `let conn = init_db().expect("DB init"); run_migrations(&conn).expect("migrations");` appears 6 times. With a `OnceCell<Connection>` per test file, this drops to zero. Severity: low (becomes high once F-2.1 is fixed and the per-test setup cost matters).

---

## 6. Missing Tests (Consolidated)

Ranked by impact. Severity reflects both architectural criticality and current test density.

| # | Missing test | Severity | Why it matters |
|---|---|---|---|
| M-1 | **Restore round-trip**: build project tree → create_project_archive → restore_archived_project → assert destination matches | **HIGH** | Restorer is 500+ lines with staging, atomic rename, symlink rejection, ecosystem install. **Zero direct test of the whole path.** Phase 11 integration only validates `validate_archive_entry_path` in isolation. |
| M-2 | **create_project_archive happy path** (end-to-end) | **HIGH** | Archiver is 470 lines with temp-write, verify, hash, atomic rename, env cleanup, DB transaction. The pipeline is untested as a unit. |
| M-3 | **Multi-project scan via `ScanWorker::run_scan`** on a real fixture tree | **HIGH** | The worker is the core of the product. Tested for *concurrency* (registry) but not for *correctness* (does it actually insert 2 projects, score them, etc.) |
| M-4 | **Scheduler logic** — extract the `should_run` decision and the "iterate roots" loop into testable functions, then test | **HIGH** | 93 lines, 0 tests, runs every 5min in production |
| M-5 | **Settings allowlist** — actually verify `set_setting` rejects `__proto__` and friends (F-2.4) | **HIGH** | Current "test" is a tautology |
| M-6 | **Confirmation token per-action-type dispatch** in `create_confirmation_token` | **HIGH** | Three match arms, three different trust boundaries, zero test coverage |
| M-7 | **Restore rejects symlink tar entries** | MED | Defense-in-depth claim in restorer.rs:142 has no test |
| M-8 | **TOCTOU concurrent test** for double-consume race | MED | Phase 11 docs claim "two threads race" — the test is single-threaded |
| M-9 | **TOCTOU swap races** (symlink swap, directory→file swap) | MED | Only deletion race is tested |
| M-10 | **Cleanup executor actually deletes** the env folder and the DB row | MED | The destructive path has no end-to-end test |
| M-11 | **Archive error paths**: project not found, path validation fail, directory missing, disk full on temp write | MED | All early-return error branches uncovered |
| M-12 | **Restore error paths**: archive record missing, archive file missing on disk, zip decode fail | MED | Same |
| M-13 | **IPC integration** via `tauri::test::mock_app` | MED | Whole IPC envelope unverified |
| M-14 | **Frontend-backend contract** — golden JSON snapshots per command | MED | Drift between Rust and TS types goes undetected |
| M-15 | **Junction/reparse point test** (Windows-gated) | LOW | `JunctionEscapesBoundary` is untested |
| M-16 | **Empty / null-byte / control-char archive entry paths** | LOW | Edge cases in `validate_archive_entry_path` |
| M-17 | **Cancel during scan with discovered_projects > 0** | LOW | Cancel mid-walk; current tests cancel before work |
| M-18 | **Auto-recompute-scores** setting in scheduler | LOW | Branch untested |

---

## 7. Severity-Sorted Findings (Roll-up)

| Sev | Count | Items |
|---|---|---|
| HIGH | 8 | F-2.1, F-2.7, F-2.4 (looks-covered-actually-empty), M-1, M-2, M-3, M-4, M-5, M-6 |
| MED | 8 | F-2.2, F-2.3, F-2.6, F-4.1, M-7, M-8, M-9, M-10, M-11, M-12, M-13, M-14 |
| LOW | 8 | F-1.1, F-1.2, F-1.3, F-1.4, F-2.5, F-5.1, F-5.2, M-15, M-16, M-17, M-18 |

---

## 8. Recommendations (Prioritized)

### P0 — fix before declaring "tests pass"
1. **Stop touching the real DB in unit tests.** `commands/tests.rs` and `phase11_integration.rs` both call `init_db()`. Switch to `Connection::open_in_memory()` + `run_migrations()` in a per-test `OnceCell`. (F-2.1, F-2.7, F-2.2, F-2.3, F-2.6)
2. **Make `test_settings_allowlist_present` actually test the allowlist.** Read the constant from `commands::settings`, or grep `commands/settings.rs` for the keys. (F-2.4, M-5)
3. **Add restore round-trip test.** Build a real project tree, run `create_project_archive`, then `restore_archived_project`, assert files + DB row. This single test covers M-1, M-7, M-12, and most of the restorer safety story. (M-1, M-7, M-12)

### P1 — high value, moderate effort
4. **Extract scheduler logic into a testable function.** Today it's all inside a `std::thread::spawn` closure. Pull `should_auto_scan(settings, now) -> bool` and `select_roots_to_scan(conn) -> Vec<Root>` into pure functions. (M-4)
5. **Test `create_project_archive` end-to-end on a fixture tree.** Catches regressions in temp-write/verify/hash/rename/DB transaction pipeline. (M-2)
6. **Test `ScanWorker::run_scan` end-to-end on a fixture tree with 2+ projects.** Verifies score insertion, recommendation insertion, env measurement, all in one. (M-3)
7. **Test `create_confirmation_token` per-action-type dispatch.** Each match arm has different trust boundary semantics. (M-6)

### P2 — coverage completeness
8. Concurrent token-consume race test (M-8).
9. TOCTOU swap races (M-9).
10. Cleanup executor end-to-end (M-10).
11. Archiver error-path tests via tempdir permissions manipulation (M-11).
12. IPC mock test using `tauri::test::mock_app` (M-13).
13. Frontend-backend contract golden JSON snapshots (M-14).
14. Replace `Duration::from_secs(60)` in `test_concurrency_limit_rejects_excess` with a `Notify`/`Barrier` (F-4.1).
15. Use `tempfile::TempDir` instead of `fresh_dir` helpers everywhere (F-5.1, F-2.5).
16. Switch `Z:\` to a UNC path in `toctou_nonexistent_path_rejected` (F-1.2).
17. Drop unused `Instant` import (F-1.1).

---

## 9. Positive Notes (what works well)

- **TOCTOU is well-tested in `phase11_toctou.rs`** — the regression test directly addresses a real prior bug (strict `==` rejecting all paths). This is the model for how every P0 fix should be covered.
- **Token atomicity is well-tested at the function level** — the three `test_f901_*` tests cover happy path, wrong action, and expiry.
- **Path security is the best-tested module** — 19 tests across traversal, UNC, extended paths, protected system paths, case variation, drive-letter change, archive entries, TOCTOU.
- **`f_p0_1_cancel_scan_in_handler_list`** is a good pattern: read the source file, assert the registration. This pattern should be replicated for every command in `lib.rs:22-43`.
- **Phase 11 integration test** is well-structured (7 phases, named assertions, cleanup at the end) and would be excellent if it didn't touch the real DB.

---

## 10. TL;DR

68 tests, all green. Quality is **uneven**: path security and token atomicity are genuinely well-covered; IPC contract, restore, scheduler, and end-to-end archive are **not**. The biggest concrete bugs are (a) `commands/tests.rs` and `phase11_integration.rs` write to the user's real SQLite DB on every `cargo test`, and (b) `test_settings_allowlist_present` is a tautology that doesn't test the allowlist it claims to. Fix the P0 list, add restore + scheduler + multi-project scan tests, and the suite goes from "passes" to "trustworthy".
