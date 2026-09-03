# Security Architecture Audit — Phase 12

**Scope:** `D:\Belajar\Projek\CodeVault\src-tauri`
**Method:** Read-only static audit. No code modified.
**Files reviewed:** `src/utils/path_security.rs`, `src/engines/cleanup/token.rs`, `src/engines/cleanup/executor.rs`, `src/engines/archive/{archiver,restorer}.rs`, `src/commands/{cleanup,scan}.rs`.

---

## 1. Security Architecture Map

### 1.1 Centralized Controls (single source of truth in `path_security.rs`)

| Control | API | Where enforced |
|---|---|---|
| Path canonicalization + boundary check | `validate_path` | Called from every privileged command + engine entry |
| Destructive (write/delete) gate | `validate_path_for_destructive` | Only `executor.rs::execute_cleanup_action` |
| Archive entry path gate | `validate_archive_entry_path` | Only `restorer.rs::restore_archived_project` |
| TOCTOU re-check before op | `verify_no_toctou` | Only `executor.rs` (after `validate_path_for_destructive`) |
| Trusted caller policy | `TrustedCaller` enum (6 variants) | Type-level; `allows_absolute()` decides abs-path privilege |
| Protected system paths | `PROTECTED_SYSTEM_PATHS` + `is_protected_system_path` | Called inside `validate_path` |
| `\\?\` extended-length prefix strip | `strip_extended_prefix` | Used by `validate_path` and `verify_no_toctou` (canonicalize-strip-then-compare) |
| Symlink target boundary | `validate_symlink_target` | `validate_path` (in-loop) + `validate_path_for_destructive` |
| Junction/reparse target boundary | `validate_no_escaping_reparse_point` | `validate_path_for_destructive` + `verify_no_toctou` |
| `\\?\` detection | `is_extended_path` | `validate_path` |
| UNC detection | `is_unc_path` | `validate_path` |
| Parent traversal detection | `contains_parent_traversal` | `validate_path` + `validate_archive_entry_path` |
| Parent-preserving normalization | `normalize_path` | Used inside `validate_archive_entry_path` |

### 1.2 Subprocess env handling

- `restorer.rs::run_shell_cmd_with_timeout` (line 443+) is the **only** place that calls `Command::new` for installer subprocesses.
- `env_clear()` is called at line 475, then a fixed allowlist is re-applied: `HOME`, `USERPROFILE`, `PATH`, `SYSTEMROOT`, `TMP`, `TEMP`.
- Timeout enforced via `child.try_wait` loop with `child.kill()` + `child.wait()` on exceed (lines 502–549).

### 1.3 Token binding

- `token.rs::validate_and_consume_token`: single atomic `UPDATE ... WHERE consumed_at IS NULL AND expires_at > ? AND action_type = ?`. No read-then-write race. `target_path` re-read after the UPDATE.
- `action_type` is bound both at generation and at consumption (`delete_env` / `archive_project` / `restore_project`).

---

## 2. Audit Questions — Findings

### (1) Any code path that bypasses `validate_path` for privileged ops?

**No. All entry points are gated.**

Verified every `Command` + engine function that performs filesystem mutation:

| Caller | Path input source | Gate |
|---|---|---|
| `commands::cleanup::create_confirmation_token` | frontend | `validate_path` dispatched per `action_type` (3 branches) |
| `commands::cleanup::execute_cleanup` | DB token | token `action_type` checked, then `execute_cleanup_action` → `validate_path_for_destructive` + `verify_no_toctou` |
| `commands::scan::start_scan` | frontend | `validate_path` (TrustedCaller::Scan) before slot acquisition |
| `commands::scan::add_scan_root` | frontend | `validate_path` (TrustedCaller::AddScanRoot) |
| `engines::archive::archiver::create_project_archive` | DB project row | `validate_path` (TrustedCaller::ArchiveSource) |
| `engines::archive::restorer::restore_archived_project` | frontend (dest) + DB (archive_path) | `validate_path` (RestoreDestination) + per-entry `validate_archive_entry_path` |

**No alternative gate. No `Path::new(...).canonicalize()` outside `path_security.rs`.** Verified by grep — only the centralized module owns canonicalize+boundary+protected checks.

**Minor non-issue:** `commands::scan::get_system_drives` enumerates `A:\`–`Z:\` but performs no path mutation. It returns a list for the OS picker; no security gate needed.

### (2) Reparse/junction check centralized?

**Yes.** `is_junction_or_reparse_point` + `validate_no_escaping_reparse_point` are the only definitions. They are called from:
- `validate_path` (line 248) — only on symlinks (the junction check is in `validate_path_for_destructive`)
- `validate_path_for_destructive` (line 276)
- `verify_no_toctou` (line 457) — re-checks before destructive op (closes replace-symlink-with-junction window)

`executor.rs` is the only caller of `validate_path_for_destructive`, which is the only consumer of `validate_no_escaping_reparse_point` from production code paths.

### (3) Archive entry validation centralized?

**Yes.** `validate_archive_entry_path` (line 285) is the only entry-point. Called once per tar entry in `restorer.rs` line 150. Validation runs **before any write** — entire tar is buffered in memory and validated up-front; staging dir is only created after full validation passes (lines 123–191).

Recheck: tar extraction itself uses the `tar` crate with **no symlink/hardlink entry-type bypass** — `restorer.rs` lines 142–148 explicitly skip symlink/hardlink entries (`entry_type.is_symlink() || entry_type.is_hard_link()`).

### (4) Subprocess env_clear centralized?

**Yes for the live path.** `run_shell_cmd_with_timeout` is the only function called from `restore_archived_project` (lines 311, 344, 372). It has `env_clear()` + allowlist.

**Caveat — dead code:** A second helper `run_shell_cmd` exists at line 552 with no `env_clear()` and no timeout. **It has zero callers** (verified — restore path only invokes `run_shell_cmd_with_timeout`). It is dead code. **Classification: dead/redundant; should be deleted to prevent future accidental use.** Not a live vulnerability, but a future-proofing risk.

### (5) TrustedCaller correctly used?

**Yes — full coverage of all 6 variants for their intended use:**

| Variant | Used by | Caller-side allow-absolute | Boundary |
|---|---|---|---|
| `Cleanup` | `create_confirmation_token` (delete_env), `executor::execute_cleanup_action`, `cleanup.rs` validation | no | `get_trusted_workspace_root()` |
| `Scan` | `commands::scan::start_scan` | no | `get_trusted_workspace_root()` |
| `ArchiveSource` | `archiver::create_project_archive`, `create_confirmation_token` (archive_project) | no | `get_trusted_workspace_root()` |
| `RestoreDestination` | `restorer::restore_archived_project`, `create_confirmation_token` (restore_project) | yes | `get_trusted_restore_root()` |
| `AddScanRoot` | `commands::scan::add_scan_root` | yes | `get_trusted_workspace_root()` |
| `ArchiveFile` | **Not used anywhere in production code.** | yes | — |

**Gap — `ArchiveFile` variant is dead.** Defined but never instantiated. The archive file path is read from DB at `restorer.rs` line 31–47 and only checked via `archive_path.is_file()`. No `validate_path(..., TrustedCaller::ArchiveFile)` is called.

**Risk:** If an attacker can write to the `archive_records` table (e.g., via SQL injection elsewhere — currently no vector — or via direct DB tampering by a malicious local user), they can plant an archive file path pointing at, e.g., a file they own. The `is_file()` check passes; tar reads it; entries are then validated against `RestoreDestination` boundary. Archive entries themselves cannot escape, so practical impact is bounded — but the variant is unused and the call site relies on filesystem existence as the only check.

**Classification: latent gap, not an active bypass. Recommend either deleting `ArchiveFile` or adding a `validate_path(archive_path, trusted_archive_root, TrustedCaller::ArchiveFile)` call after the DB read.**

### (6) Duplicate security checks?

**Three duplicates worth noting; one is a real defense-in-depth, two are not:**

**D1 — Defensive duplication (KEEP):** `create_confirmation_token` validates the path at IPC boundary even though the downstream consumer (`execute_cleanup_action`, `archiver`, `restorer`) re-validates. This is intentional defense-in-depth — comment at line 20–24 explains. Prevents the `confirmation_tokens` table from accumulating poisoned entries. **KEEP.**

**D2 — Redundant boundary canon in `restorer.rs`:** `validate_path` is called on `destination_path`, producing `validated_destination` (canonical). Then `validate_archive_entry_path(&entry_path, &validated_destination)` is called per entry (line 150), which **internally re-canonicalizes the destination** at `validate_archive_entry_path` line 297. The redundant canonicalize is a minor perf hit, not a security issue. Both calls are inside the trusted module — no bypass risk. **KEEP (negligible).**

**D3 — `executor.rs` line 53–60:** After `validate_path_for_destructive` has already proven the path is inside the trusted workspace and not a root, a second ad-hoc check rejects `path_str.len() <= 3`, `path_str.ends_with(":\\")`, `path_str == "/"`. The first condition is unreachable after validation (the canonical workspace path will always be longer), but the `ends_with(":\\")` and `=="/"` checks are defense-in-depth for clarity. Not a duplicate of any centralized check. **KEEP, but document as belt-and-suspenders.**

**D4 — `normalize_path` not used in `validate_path`:** `validate_path` uses Rust's default `Path::canonicalize()` and the `canonicalize` syscall, which already handles `..`. The custom `normalize_path` (which preserves `..`) is only used inside `validate_archive_entry_path`. **This is correct design** — `validate_path` relies on the OS to resolve; `validate_archive_entry_path` rejects `..` explicitly and then joins+canonicalizes. No gap.

---

## 3. Classification

| # | Item | Severity | Status |
|---|---|---|---|
| 1 | `validate_path` bypass | — | None found |
| 2 | Reparse/junction centralization | — | Confirmed central; only `validate_path_for_destructive` + `verify_no_toctou` invoke `validate_no_escaping_reparse_point` |
| 3 | Archive entry centralization | — | Confirmed; pre-write full validation |
| 4 | `env_clear` centralization | LOW | **Dead code `run_shell_cmd` at `restorer.rs:552` lacks `env_clear` and timeout. Zero callers, but should be deleted** |
| 5 | `TrustedCaller::ArchiveFile` unused | LOW-MED | Variant defined, never instantiated. `archive_path` read from DB is only checked via `is_file()`. Recommend delete the variant or wire it in `restorer.rs` between lines 47 and 49 |
| 6 | Duplicate checks | — | D1, D2, D3 are intentional defense-in-depth. None are harmful |
| 7 | Token atomicity | — | Single-statement `UPDATE` is correct. `target_path` re-read after consume is correct |
| 8 | TOCTOU window | — | `verify_no_toctou` re-canonicalizes and re-checks reparse after `validate_path_for_destructive` and before `fs::remove_dir_all`. Narrows to single-thread nanosecond window. `\\?\` strip prevents false-positive rejection (Phase 11 fix) |
| 9 | `\\?\` TOCTOU (Phase 11) | — | Correctly handled by `strip_extended_prefix` symmetric strip in both `validate_path` and `verify_no_toctou` |
| 10 | `busy_timeout` (Phase 11) | — | `scan.rs:58` PRAGMA `busy_timeout = 10000` in worker thread DB connection. Confirmed |
| 11 | `cancel_scan` registration (Phase 11) | — | `commands::scan::cancel_scan` at line 82 is a `#[command]` exposed to frontend, calls `registry().cancel(&id)` |
| 12 | Stale scores (Phase 11) | — | Not in scope of this audit (not in files reviewed); trust prior phase report |
| 13 | `env_clear` on every subprocess | LOW | Only one subprocess path (`run_shell_cmd_with_timeout`); confirmed. The other function is dead |
| 14 | Symlink extraction in restore | — | `restorer.rs:142` rejects symlink and hardlink tar entry types |
| 15 | Followed symlink in archive walk | — | `archiver.rs:170` `follow_links(false)` and `filter_entry` skips `is_symlink()` |
| 16 | Cross-OS / cross-filesystem boundaries | — | `get_trusted_*_root` use `USERPROFILE`/`HOME` env vars. No `Path::canonicalize` on the root path itself before joining — relies on `validate_path` canonicalizing. Consistent |

---

## 4. Recommendations (Non-blocking, Priority-ordered)

1. **Delete `run_shell_cmd` at `restorer.rs:552`.** No callers. Removes future-foot-gun of someone calling it without `env_clear`/timeout.
2. **Either use or delete `TrustedCaller::ArchiveFile`.** Preferred action: insert `validate_path(&archive_path_str, &get_trusted_archive_root(), TrustedCaller::ArchiveFile)` in `restorer.rs` after line 47, then check `is_file()`.
3. **Document D3 in `executor.rs`** with a single-line comment naming it as defense-in-depth, so future reviewers don't try to remove it as "redundant".
4. No other code changes recommended. Centralized control surface is sound.

---

## 5. Centralization Score

| Dimension | Score | Notes |
|---|---|---|
| Path validation entry points | A | Single module, single API family, no parallel implementations |
| Reparse/junction check | A | Single check, called at validate + re-checked at TOCTOU |
| Archive entry validation | A | Single function, pre-write |
| Subprocess env | A- | One live helper with `env_clear`; one dead helper without |
| Trusted caller typing | B+ | 5/6 variants used; `ArchiveFile` is dead |
| Token binding | A | Atomic UPDATE + bound action_type |
| TOCTOU closure | A | Re-canonicalize + reparse re-check at op time |
| Defense-in-depth | A | Conscious duplications, not accidental |

**Overall: A-.** Centralization is consistent. Two small hygiene items (dead `run_shell_cmd`, dead `ArchiveFile` variant) prevent a clean A.
