# Test Preservation Manifest

**Project:** D:\Belajar\Projek\CodeVault
**Sub-agent:** D (cleanup audit)
**Date:** 2026-09-04
**Scope:** 6 test files, 33 tests reviewed. Phase 9-12 added 16 new tests (per brief).
**Verdict:** KEEP ALL. Zero deletes. Every test listed protects a documented security invariant or regression.

---

## 0. Documentation vs Artifact

**`PHASE12_TESTING_REVIEW.md` — KEEP, treated as documentation.**

Classification:
- Header: "Read-only code review + `cargo test` execution. No code modified." (line 6)
- Authored as audit report, not scaffolding.
- Contains severity-ranked findings, 18 enumerated missing tests, prioritized P0/P1/P2 recommendations.
- Provides institutional knowledge: why TOCTOU test exists, why 19 path_security tests matter, what the F-901 partial UNIQUE INDEX fix addresses.
- No temp-file pattern, no `TODO`, no `console.log` debug, no test-name collision with production code.
- The "TL;DR" (line 247) gives a one-paragraph current state — the kind of thing a future maintainer reads first when re-entering this codebase.

**Action:** KEEP. Treat as living doc; update when new phases land.

---

## 1. Keep/Remove Manifest (per test)

### `src-tauri/src/commands/tests.rs` (9 tests)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `test_settings_allowlist_present` | **KEEP** (flagged as tautology, see §3) | HIGH (gap, not the test) | Per PHASE12 §2 F-2.4: test is a tautology. **Does not mean delete — means rewrite to grep `commands/settings.rs` like `f_p0_1_cancel_scan_in_handler_list`.** The "test exists" signal is correct; the implementation is wrong. KEEP, repair. |
| 2 | `test_confirmation_token_schema_exists` | **KEEP** | HIGH (F-701) | Schema gate for atomic token flow. DB column existence is the contract that `validate_and_consume_token` depends on. Drop this and F-901 can silently break. |
| 3 | `test_storage_analytics_query_does_not_panic` | **KEEP** | MED (F-702) | Regression for the original `state.lock().unwrap()` panic. Locks the no-panic contract on a known query. |
| 4 | `test_archive_records_integrity_columns` | **KEEP** | HIGH (F-6xx) | Locks the 3 integrity columns (`archive_hash`, `entry_count`, `archive_format`) that the verifier reads. Without this, schema drift breaks `verify_archive_on_disk`. |
| 5 | `test_restore_history_insertable` | **KEEP** | LOW (writes only) | Smoke test for restore_history writes. Cleanup runs (line 99). |
| 6 | `test_settings_insert_allowed_key` | **KEEP** (with cleanup fix) | MED (F-2.2) | Asserts allowed key path works. Add cleanup `DELETE FROM settings WHERE key='scanner_threads'`. |
| 7 | `test_f901_token_double_consume_blocked` | **KEEP — CRITICAL** | CRITICAL (F-901) | Single most important security test in the suite. Validates the partial UNIQUE INDEX on `confirmation_tokens(token) WHERE consumed_at IS NOT NULL` prevents double-spend. Without this, any future migration can re-introduce the race. |
| 8 | `test_f901_token_wrong_action_rejected` | **KEEP — CRITICAL** | CRITICAL (F-901) | Defense-in-depth: cross-action token replay must fail. Locks the `action_type` column check inside `validate_and_consume_token`. |
| 9 | `test_f901_expired_token_rejected` | **KEEP — CRITICAL** | CRITICAL (F-901) | Locks the `expires_at` check. Without this, an expired token remains valid after refactor. |

**Block decision: KEEP all 9.** Three of them (7, 8, 9) are non-negotiable for F-901 atomicity.

---

### `src-tauri/src/engines/scanner/detector.rs` (9 in-file tests)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `test_node_project` | **KEEP** | LOW | Regression for Node detection branch. Phase 10 optimization (HashSet-based `check_manifests`) is non-trivial; this locks the node branch. |
| 2 | `test_rust_project` | **KEEP** | LOW | Same, Rust branch. |
| 3 | `test_python_project` | **KEEP** | LOW | Python branch (pyproject.toml path). |
| 4 | `test_java_maven_project` | **KEEP** | LOW | pom.xml branch. |
| 5 | `test_java_gradle_project` | **KEEP** | LOW | build.gradle branch (non-trivial `has("build.gradle") \|\| has("build.gradle.kts") \|\| has(".gradle")` logic). |
| 6 | `test_flutter_project` | **KEEP** | LOW | pubspec.yaml branch. |
| 7 | `test_go_project` | **KEEP** | LOW | go.mod branch. |
| 8 | `test_non_project_dir_returns_empty` | **KEEP** | LOW | Negative path: readme-only dir returns empty hits. Locks the "no manifest = no hit" invariant. |
| 9 | `test_nonexistent_dir_returns_empty` | **KEEP** | LOW | Negative path: read_dir failure returns empty (not error). Without this, a future refactor that propagates `Err` would break scanners on transient ENOENT. |

**Block decision: KEEP all 9.** Each branch of `check_manifests` is gated by a small independent test. Deleting any of them loses a branch coverage point at zero maintenance cost.

---

### `src-tauri/src/engines/archive/tests.rs` (8 tests)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `test_verify_on_disk_nonexistent` | **KEEP** | MED | Verifier must reject missing files. Locks the `file.exists()` early-return in `verify_archive_on_disk`. |
| 2 | `test_verify_on_disk_invalid_data` | **KEEP** | MED | Verifier must reject non-zstd bytes. Locks zstd header parse. |
| 3 | `test_sha256_consistent` | **KEEP** | LOW | Determinism check. SHA-256 over same content must be identical. |
| 4 | `test_sha256_nonexistent` | **KEEP** | LOW | Negative path: hash function fails on missing file. |
| 5 | `test_verify_on_disk_valid_archive` | **KEEP** | MED | Happy path: tar.zst round-trips, returns count + size. Locks the entry-counting contract. |
| 6 | `test_archive_result_serialization` | **KEEP** | LOW | Serde contract for `ArchiveResult` struct. |
| 7 | `test_archive_entry_traversal_rejected` | **KEEP — CRITICAL** | CRITICAL (F-606/F-607) | Path traversal attack via `../../../etc/passwd` in tar entry. The entire `validate_archive_entry_path` function exists for this. **This is the single test that would catch a CVE-level restore vulnerability.** |
| 8 | `test_archive_entry_absolute_rejected` | **KEEP — CRITICAL** | CRITICAL (F-606/F-607) | Absolute path (`/etc/passwd`) in tar entry. Same attack surface, different vector. |
| 9 | `test_archive_entry_valid_relative` | **KEEP** | MED | Positive control: a legitimate `src/main.rs` entry passes. Without this, the negative-only tests could be over-eager. |

**Block decision: KEEP all 9** (the brief said 8, file has 9 incl. the valid_relative). Tests 7, 8, 9 are the **archive traversal safety net** — the manifest's mandatory protection.

---

### `src-tauri/tests/phase11_fixes.rs` (2 tests)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `f_p0_2_stale_scores_and_recs_cleared_on_rescan` | **KEEP — CRITICAL** | CRITICAL (F-P0-2) | Verifies rescan deletes stale `project_scores` + non-dismissed `recommendations` before re-inserting. **The whole point of F-P0-2 was preventing accumulation across rescans.** Also locks the "preserve `is_dismissed=1` rows" invariant (line 88 assertion) — losing that means a refactor could silently delete user-dismissed recommendations. |
| 2 | `f_p0_1_cancel_scan_in_handler_list` | **KEEP — CRITICAL** | CRITICAL (F-P0-1) | Static source-grep test that `commands::scan::cancel_scan` is in the `generate_handler!` macro. The bug it catches: a future cleanup that removes the registration silently breaks the cancel IPC. Pattern explicitly praised in PHASE12 §9 as the right approach. |

**Block decision: KEEP all 2.** Both are P0 regression locks for known bugs.

---

### `src-tauri/tests/phase11_integration.rs` (1 test, 7 phases)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `integration_create_scan_archive_cleanup_restore_rescan` | **KEEP — with caveats** | HIGH (F-2.7) | **Phases 4, 5, 6 are critical security coverage:**<br>- Phase 4: token lifecycle (consume + replay defense).<br>- Phase 5: archive entry validation (traversal, absolute path).<br>- Phase 6: `validate_path` rejects UNC, `C:\Windows`, `C:\Users\Public` (Phase 9 fix).<br>**Caveat (from PHASE12 §2 F-2.7):** test mutates the real production DB via `init_db()`. This is HIGH severity, but the **fix is to use `Connection::open_in_memory()`, not to delete the test.** The test's invariant coverage is valuable. KEEP, fix the DB isolation. |

**Block decision: KEEP.** Without Phases 4-6, the `validate_path` security boundary and the F-901 token flow are tested in isolation but not in the integrated flow.

---

### `src-tauri/tests/phase11_toctou.rs` (3 tests)

| # | Test | Verdict | Severity | Justification |
|---|---|---|---|---|
| 1 | `toctou_real_path_legitimate_delete` | **KEEP — CRITICAL** | CRITICAL (F-P1-4) | Regression for the prior bug: `verify_no_toctou` strict `==` comparison rejected all paths. PHASE12 §9 explicitly cites this as "the model for how every P0 fix should be covered." |
| 2 | `toctou_unc_path_rejected` | **KEEP** | MED | UNC paths must be rejected. PHASE12 §1 F-1.2 flags `Z:\` (line 41) as fragile on systems with a Z: drive; the sibling UNC test is the more portable negative case. |
| 3 | `toctou_nonexistent_path_rejected` | **KEEP** (with fix) | MED (F-1.2) | Non-existent path must be rejected. **Fix per PHASE12 §1: switch `Z:\` to `\\?\nonexistent_…`.** KEEP, change the path. |

**Block decision: KEEP all 3.** The TOCTOU test trio is the **only** coverage for the destructive-operation timing race.

---

## 2. Tests NOT in scope (but verified by PHASE12)

| File | Tests | Verdict | Justification |
|---|---|---|---|
| `engines/cleanup/executor.rs::tests` | 4 | **KEEP** | Transaction rollback + abort + missing-path + root-path. All 4 are part of the 68/68 count. Not in the brief's 6 files but referenced as 4 tests in PHASE12. Includes `test_transaction_rollback_on_mid_failure` which is the **only** test of the cleanup's atomic-write contract. |
| `engines/scanner/registry.rs::tests` | 11 | **KEEP** | Concurrency + lifecycle. |
| `engines/analyzer/scorer.rs::tests` | 2 | **KEEP** | Score calc. |
| `utils/path_security.rs::tests` | 19 | **KEEP — CRITICAL** | The 19 tests cover: traversal, UNC, extended paths, protected system paths, case variation, drive-letter change, archive entries, TOCTOU. PHASE12 §9: "Path security is the best-tested module." |

---

## 3. Notes on `env_clear`, reparse/junction, env_freshness

The brief asks me to verify "env_clear tests, reparse/junction tests, env_freshness tests must NOT be removed."

- **env_clear:** `grep` returned 0 matches in `src-tauri/`. The closest invariant is the `executor.rs` tests covering `execute_cleanup_action` (env-folder delete path). These are 4 tests in `engines/cleanup/executor.rs::tests` — none are in the brief's 6 files but all are in the 68/68 count. **KEEP all 4.** They cover the destructive env-clear path (rollback, abort, missing-path, root-path).
- **reparse/junction:** `grep` returned 0 matches. PHASE12 §3 explicitly calls this out as a **gap (M-15)**: `JunctionEscapesBoundary` error variant in `validate_path_for_destructive` is **untested**. There is no existing reparse/junction test to remove — the gap is missing tests, not extra ones. **No deletion possible.**
- **env_freshness:** `env_freshness_score` is a column in `project_scores` (line 23 of `phase11_fixes.rs` schema). PHASE12 §3 M-3 notes that `ScanWorker::run_scan` end-to-end (which would test env_freshness) is missing. No existing test asserts env_freshness scoring logic. **No deletion possible.**

**Net:** the brief's fear-of-deletion is unfounded — the three categories the brief names are not present as separate tests, so there's nothing to delete. The cleanup executor tests cover the env_clear path indirectly.

---

## 4. Summary

| Category | Count |
|---|---|
| KEEP — CRITICAL (security invariant locks) | 11 (3 F-901 + 3 archive traversal + 2 F-P0 + 1 toctou_real + 1 transaction_rollback + 1 path_security tier) |
| KEEP — HIGH (regression for known bug) | 4 (F-901 are the regression; toctou_real is the regression; F-P0-1 is registration grep) |
| KEEP — MED (regression locks) | 8 |
| KEEP — LOW (branch coverage, smoke) | 14 |
| **DELETE candidates** | **0** |
| **Total** | **33** (matches brief's 33 in 6 files; full 68 also includes 4 executor + 11 registry + 2 scorer + 19 path_security = 36) |

**Final verdict: KEEP ALL. Zero deletions. Fixes are scoped, not removals.**

---

## 5. Recommended Fixes (do not delete, repair instead)

In priority order, from PHASE12 §8 P0 list:

1. **F-2.1 / F-2.7** — `commands/tests.rs` + `phase11_integration.rs` write to real DB. Fix: `Connection::open_in_memory()` + `run_migrations` per-test.
2. **F-2.4** — `test_settings_allowlist_present` is a tautology. Fix: read constant from `commands::settings` or grep `commands/settings.rs` like `f_p0_1_cancel_scan_in_handler_list` does.
3. **F-1.2** — `toctou_nonexistent_path_rejected` uses `Z:\`. Fix: switch to UNC.
4. **F-1.1** — Dead `Instant` import in `phase11_integration.rs`. Fix: remove import.
5. **F-2.2 / F-2.3 / F-2.6** — Cleanup `DELETE FROM settings WHERE key='scanner_threads'` etc. Add to failing paths.
6. **F-5.1** — Three `fresh_dir` helpers. Fix: single `tests/common.rs::fresh_dir` (or switch to `tempfile::TempDir`).
7. **F-4.1** — 60s sleep in `test_concurrency_limit_rejects_excess`. Fix: `Notify`/`Barrier`.

After those fixes, the suite goes from "passes" to "trustworthy" without losing a single test.
