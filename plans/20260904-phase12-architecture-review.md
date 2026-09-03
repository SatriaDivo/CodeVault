# CodeVault — Phase 12 Architectural Inventory & Dependency Direction Review

**Project:** `D:\Belajar\Projek\CodeVault`
**Scope:** `src-tauri/src/{lib,main}.rs`, `src-tauri/src/{commands,engines,db,models,utils}/**/*.rs`, `src-tauri/src/bin/**`, `src/{App,main}.tsx`, `src/{lib,pages,components,types}/**`
**Method:** static read-only inspection. No code modified. 68/68 tests pass; release build verified (per Phase 11).
**Date:** 2026-09-04

---

## 1. Module Inventory (Rust)

| Layer | Module | Path | Responsibility |
|-------|--------|------|----------------|
| Bootstrap | `codevault_lib::run` | `src-tauri/src/lib.rs` | Tauri builder, manage `DbState`, register 23 `#[command]` handlers, start scheduler. |
| IPC | `commands::scan` | `src-tauri/src/commands/scan.rs` | 5 cmds: `start_scan`, `cancel_scan`, `get_scan_roots`, `add_scan_root`, `get_system_drives`. Spawns scanner worker thread. |
| IPC | `commands::projects` | `commands/projects.rs` | 3 cmds: `get_projects`, `get_project_detail`, `get_dashboard_stats` (last one composes cache + dup-dep analysis). |
| IPC | `commands::cleanup` | `commands/cleanup.rs` | 6 cmds: `get_recommendations`, `create_confirmation_token` (action-dispatched), `execute_cleanup`, policy CRUD. |
| IPC | `commands::archive` | `commands/archive.rs` | 3 cmds: `create_archive`, `get_archives`, `restore_project`. Each owns a `*_with_dedicated_conn` helper that drops the shared mutex before long work. |
| IPC | `commands::settings` | `commands/settings.rs` | 2 cmds: `get_settings`, `set_setting` (allowlist-enforced). |
| IPC | `commands::analytics` | `commands/analytics.rs` | 1 cmd: `get_storage_analytics` (mutex-poison-safe). |
| Engine | `engines::scanner` | `engines/scanner/{mod,worker,registry,detector,git,hasher,size}.rs` | Directory walk, project detection, manifest hashing, size compute, score/recommendation fan-out, concurrency registry. |
| Engine | `engines::cleanup` | `engines/cleanup/{mod,executor,token,policy_evaluator}.rs` | Token gen/consume (atomic), destructive path validation, FS deletion + DB tx, policy stub. |
| Engine | `engines::archive` | `engines/archive/{mod,archiver,restorer,tests}.rs` | tar.zst archive lifecycle, staging-rename pattern for restore, env install hooks. |
| Engine | `engines::analyzer` | `engines/analyzer/{mod,cache_analyzer,scorer,recommendation}.rs` | Cache/manifest analysis, project scoring, recommendation generation. |
| Engine | `engines::scheduler` | `engines/scheduler.rs` | 5-min loop, reads `auto_scan_interval`, runs `ScanWorker` per root, posts notification. |
| Infra | `db::connection` | `db/connection.rs` | `DbState = Arc<Mutex<Connection>>`, single shared conn, default PRAGMAs. |
| Infra | `db::queries` | `db/queries.rs` (746 LOC) | All `rusqlite` SQL lives here. No business logic. |
| Infra | `db::migrations` | `db/migrations.rs` | Schema (not opened, per existing inventory). |
| Model | `models::mod` | `models/mod.rs` | Pure DTOs: `Project`, `ProjectSummary`, `DashboardStats`, `Recommendation`, `ArchiveRecord`, `RestoreOutcome`, `ConfirmationToken`, `CleanupPolicy`, `StorageAnalytics`, etc. |
| Util | `utils::path_security` | `utils/path_security.rs` (803 LOC) | `validate_path`, `validate_path_for_destructive`, `validate_archive_entry_path`, `verify_no_toctou`, `TrustedCaller`, trusted-root resolvers. Pure infra. |
| Util | `utils::mod` | `utils/mod.rs` | Re-exports `path_security` only. |
| Bin | `bin/*` (7 files) | `bin/{bench_large,debug_scan,perf_profile,phase10_detect_perf,phase10_scan_perf,scan_bench,test_worker}.rs` | Benchmarks & debug entrypoints. Not linked into the Tauri binary. |

## 2. Module Inventory (Frontend)

| Module | File | Responsibility |
|--------|------|----------------|
| Shell | `src/main.tsx` | React 18 root, StrictMode, mounts `App`. |
| Shell | `src/App.tsx` (292 LOC) | Tab switcher, single mega-state container (7 useState buckets), `refreshAllData` orchestrator, dialog host, listener wiring. **No global store.** |
| IPC | `src/lib/tauri.ts` | `tauriInvoke`, `tauriListen`, `isTauri`, `formatBytes`, `formatRelativeDate`. Sole Tauri adapter. |
| IPC | `src/types/index.ts` | 152 lines of mirror DTOs. No code generation from Rust schemas. |
| UI | `src/pages/{TreeView,FileView,Cleanup,Archive,Analytics,Settings}*.tsx` | 6 tab pages, mostly presentational, fetch their own data only on `AnalyticsTab` (others receive props from `App`). |
| UI | `src/components/win32/{Win32TitleBar,MenuBar,TopPanel,Tabs,Dialog}.tsx` | Win32-style chrome; only `Win32TopPanel` calls `tauriInvoke` (for drives). |

## 3. Dependency Direction Map

```
┌────────────────────────────────────────────────────────────────────────────┐
│  React 18 UI                                                              │
│    pages/  components/win32/   ──reads──>  App.tsx (state owner)          │
│           \                \                                              │
│            \                ──reads──>   types/    (mirror DTOs)           │
│             \               /                                             │
│              ──call──>  lib/tauri.ts  (invoke / listen)                   │
└──────────────────────────────┬─────────────────────────────────────────────┘
                               │ tauri::command over IPC
                               ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  commands/   (23 #[command] fns)                                           │
│   scan  projects  cleanup  archive  settings  analytics  +mod +tests      │
│     │       │        │        │        │          │                        │
│     │       │        │        │        │          └─>  db::queries         │
│     │       │        │        │        └──> db::queries                    │
│     │       │        │        │                                            │
│     │       │        │        └─> engines::archive::{create_project_archive│
│     │       │        │              restore_archived_project}             │
│     │       │        │              + opens dedicated Connection           │
│     │       │        │                                                    │
│     │       │        └─> engines::cleanup::{execute_cleanup_action,       │
│     │       │                          generate_token,                     │
│     │       │                          validate_and_consume_token}        │
│     │       │                                                               │
│     │       └─> engines::analyzer::cache_analyzer::{analyze_global_caches,│
│     │              get_node_manifests, analyze_duplicate_dependencies}    │
│     │                                                                       │
│     └─> engines::scanner::{registry::global, worker::ScanWorker::run_scan} │
│         + std::thread::spawn + dedicated Connection                         │
│                                                                              │
│  commands/* all reach into: db::connection::DbState, utils::path_security   │
│                              models::*, db::queries::*                       │
└──────────────────────────────┬─────────────────────────────────────────────┘
                               │
                               ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  engines/                                                                   │
│   scanner/worker  ─>  scanner/{detector,git,hasher,size}  (siblings)       │
│                  ─>  db::queries::{upsert_project, upsert_environment,     │
│                                     upsert_scan_root, delete_project_envs} │
│                  ─>  analyzer::{scorer, recommendation}                     │
│                  ─>  tauri::AppHandle::emit  (progress events)              │
│                                                                              │
│   cleanup/executor ─>  utils::path_security + scanner/size::measure_dir     │
│                  ─>  db::queries (SELECT env) + raw tx()                    │
│                                                                              │
│   archive/archiver ─>  utils::path_security + models + raw tx()             │
│   archive/restorer ─>  utils::path_security + models + std::process::Command│
│                                                                              │
│   analyzer/*     ─>  scanner/size::measure_dir_fast + models + Connection   │
│                                                                              │
│   scheduler.rs   ─>  db::{connection::init_db, queries} + scanner::worker    │
│                  ─>  cleanup::policy_evaluator + tauri::notification        │
└──────────────────────────────┬─────────────────────────────────────────────┘
                               │
                               ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  db/  (infra — rusqlite only, no business logic)                            │
│   connection.rs   Arc<Mutex<Connection>> + PRAGMAs                          │
│   queries.rs      All SQL functions, return Result<_, rusqlite::Error>     │
│   migrations.rs   Schema (declarative; details not in scope)                │
└──────────────────────────────┬─────────────────────────────────────────────┘
                               │
                               ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  utils/  (pure infra, zero domain knowledge)                                │
│   path_security.rs   validate_*, verify_no_toctou, TrustedCaller            │
│                                                                              │
│  models/  (pure DTOs, serde derives)                                        │
└────────────────────────────────────────────────────────────────────────────┘
```

**Direction verdict:** **UI → IPC → Engine → Infra (db, utils, models) holds in the large.** No cycle was found from a Rust perspective (see §4).

The dependency from `engines::analyzer::cache_analyzer` → `engines::scanner::size::measure_dir_fast` is an **engine→engine coupling** but is a single leaf function and points "down" the same logical layer (size is a measurement primitive, not a scanner). Acceptable.

`engines::cleanup::executor` → `engines::scanner::size::measure_dir_fast` is a similar cross-engine leaf dependency (executor needs to size a target before deletion). Acceptable but worth noting as a "scanner module is the de facto utilities namespace" smell (see §6).

## 4. Circular Dependency Check

| Cycle | Status |
|-------|--------|
| `commands` ↔ `engines` | None. Commands import engines; engines do not import commands. |
| `engines` ↔ `db` | None. Engines call `db::queries`; queries do not import engines. |
| `engines` ↔ `utils` | None. Engines call `utils::path_security`; utils knows nothing about engines. |
| `models` ↔ anything | None. Models are pure DTOs, no `use crate::…`. |
| `scheduler` ↔ `commands` | None. Scheduler calls `engines::scanner::worker` and `db::queries` directly, bypassing the command layer. |
| Frontend: `pages` ↔ `App` | None — pages receive props. |
| Frontend: `lib/tauri` ↔ `App` | None — pure adapter. |
| **`engines::scanner::registry` ↔ `engines::scanner::worker`** | None (registry holds `Arc<AtomicBool>`, worker reads it). |
| **`commands::scan` ↔ `engines::scanner::worker`** | One-way: command imports worker, calls `ScanWorker::run_scan`. |

**No cycles.** Phase 11 confirmed; static read confirms.

## 5. Duplicated Validation Inventory

| # | Pattern | Sites | Notes |
|---|---------|-------|-------|
| 1 | Path validation against trusted workspace | `commands::scan::start_scan` (`Scan`), `commands::scan::add_scan_root` (`AddScanRoot`), `commands::cleanup::create_confirmation_token` (`Cleanup`/`ArchiveSource`/`RestoreDestination` ×3 branches), `engines::archive::archiver` (`ArchiveSource`), `engines::archive::restorer` (`RestoreDestination`), `engines::cleanup::executor` (`validate_path_for_destructive`) | **8 distinct call sites, all dispatching through `utils::path_security`.** `TrustedCaller` enum prevents bypass. **Good** — but a `ActionType` enum in `models` would let `create_confirmation_token` collapse its match arm into a single `(action_type → TrustedCaller)` lookup instead of the 4-arm match. |
| 2 | `\\?\` extended-prefix stripping | `utils::path_security::strip_extended_prefix` (defined once), called by `validate_path` and `verify_no_toctou`. Re-stripped in `engines::scanner::worker::run_scan` (lines 188-193) and `engines::cleanup::executor` (line 53). | **One in-process helper, but two engine sites re-implement the same strip** (`raw.starts_with(r"\\?\") → raw[4..]`) instead of calling `strip_extended_prefix`. Minor duplication. |
| 3 | Path-prefix LIKE clause (UNC + canonical) | `db::queries::get_projects` (lines 198-218) **and** `db::queries::get_dashboard_stats` (lines 362-444) | **Both hand-build the same 4-tuple `(exact, like, unc_exact, unc_like)` parameter set and the same 4-clause WHERE fragment.** This is the largest piece of duplicated SQL. A `fn path_prefix_filter(prefix: &Option<String>) -> (&str, Vec<Value>)` helper would collapse it. |
| 4 | PRAGMA block | `db::connection::init_db` (authoritative), and then **re-applied inline** in `commands::scan::start_scan` (worker closure), `commands::archive::create_project_archive_with_dedicated_conn`, `commands::archive::restore_with_dedicated_conn` | 3 copies of the same 4-line `execute_batch`. The dedicated-conn helpers duplicate the entire init path instead of calling `init_db()`. |
| 5 | Settings key allowlist | `commands::settings::set_setting` (production) **and** `commands::tests::test_settings_allowlist_present` (mirrored) | The test asserts the literal list is present by repeating it. If a key is added in one place and not the other, the test still passes (it only checks containment). Brittle. |
| 6 | `serde_json::to_string(&warnings).unwrap_or_default()` | `engines::archive::restorer.rs:401` only | Single use, not a duplicate. Listed for completeness. |

## 6. Layering Violations (P0 → P3)

| # | Pri | Location | Violation | Why it matters | Fix when |
|---|-----|----------|-----------|----------------|----------|
| 1 | **P0** | `commands::scan::start_scan` (lines 36-70) | **Command owns thread-spawning, dedicated-connection plumbing, PRAGMA re-application, and panic-catch wiring.** It also re-implements `init_db` minus the path-resolve step. This is engine work leaking into the IPC layer. | Mixing IPC ergonomics with concurrency primitives means a new long-running command (e.g. "rebuild scores") will repeat the same boilerplate. | Add 2+ long-running commands. |
| 2 | **P0** | `commands::archive::{create_project_archive_with_dedicated_conn, restore_with_dedicated_conn}` | **Same dedicated-conn + PRAGMA + DB-open pattern duplicated twice in the IPC layer** (~30 lines each), with no shared helper. Also re-implements `init_db` minus the path resolve. | Future long-running commands will keep forking copies. The pattern is now load-bearing for not blocking the shared `DbState` mutex, but the rule is "cargo-culted" into each site. | Extract `db::with_dedicated_conn(\|conn\| …)` helper and call from all 3+ sites. |
| 3 | **P0** | `commands::projects::get_dashboard_stats` (lines 40-50) | **Command reaches directly into two analyzer internals** (`cache_analyzer::analyze_global_caches`, `get_node_manifests`, `analyze_duplicate_dependencies_from_manifests`) and composes them with DB-side stats, while locking the `DbState` mutex twice in one call (release + re-acquire between the two analyzer calls). | The two-lock pattern can deadlock with another command that holds the lock + calls a Tauri signal callback. Also, the IPC layer is composing engine outputs, which is the analyzer's job. | One more analyzer composition in this command, or deadlock observed. |
| 4 | **P1** | `engines::scheduler::start_scheduler` | **Scheduler bypasses `commands::*` and calls `engines::scanner::worker::ScanWorker::run_scan` directly** with a *dedicated* `init_db()` connection — re-applying PRAGMAs, opening DB on a foreign thread, no semaphore. | The scan concurrency registry (`registry::global()`, `MAX_CONCURRENT_SCANS = 4`) is bypassed, so scheduler scans stack unboundedly on top of user-initiated scans. | A scheduler scan ever runs concurrently with a user-initiated scan. |
| 5 | **P1** | `engines::cleanup::policy_evaluator::evaluate_policies` | The function builds a `num_actions` counter for `auto_delete=true` policies but **does not actually execute** the cleanup. The comment admits this is a "simulation." The policy is a no-op. | UI displays a "policy X" count from `num_actions` that never reflects real actions. The auto-delete toggle is currently a lie. | Any user enables `auto_delete`. |
| 6 | **P1** | `engines::cleanup::executor` → `engines::scanner::size::measure_dir_fast` | Engine A (`cleanup`) imports an `engine` from a different domain (`scanner`) to do plain directory sizing. The size module has no scanner semantics — it walks a dir. | Couples two engines. Future "measure arbitrary tree" needs will re-import from `scanner`. | A 3rd consumer of `measure_dir_fast` outside `scanner`. |
| 7 | **P1** | `engines::analyzer::cache_analyzer` (5 hard-coded well-known dirs: `~/.npm`, `~/.cargo/registry`, `~/AppData/Local/Pub/Cache`, `~/.pub-cache`, `~/AppData/Local/pip/Cache`, `~/.cache/pip`) | **Engines hardcode absolute OS-specific paths** (USERPROFILE, APPDATA, LOCALAPPDATA) without going through `utils::path_security::get_trusted_*` or any central path-resolution helper. Analyzer knows about Windows registry paths. | The "no platform code outside `cfg(windows)` blocks" convention is broken. | Any non-Windows build, or adding a 4th ecosystem. |
| 8 | **P2** | `commands::scan::start_scan` + `commands::scan::cancel_scan` + `engines::scanner::registry` | The scan `ScanId(String)` is exposed raw to the UI; the UI has no helper to construct one. Not a layering violation, but a thin abstraction miss. | None today. | UI calls `cancel_scan` with a typed id. |
| 9 | **P2** | `utils::path_security::get_trusted_workspace_root` / `get_trusted_archive_root` / `get_trusted_restore_root` | Three near-identical functions differing only in the leaf folder name. | Drift risk: if one forgets to add a new env var, paths silently change. | A 4th trusted root. |
| 10 | **P2** | `engines::archive::restorer::run_shell_cmd_with_timeout` (line 501 onward) | Truncation in inventory; this function runs `cmd /C` (Windows) or `program` (Unix) with `env_clear` + a 6-var allowlist. Engine-level subprocess management. The function lives in `engines::archive::restorer` but is a general utility. | Couples the archive engine to a shell runner that no other engine uses. Reuse friction. | A 2nd subprocess-orchestrating feature. |
| 11 | **P2** | `src/App.tsx` (292 LOC) | **Single useState-cluster owner for the entire app**; 7 useState buckets + 1 ref + 1 callback. `handleStartScan`, `handleAddScanRoot`, `handleUpdateSetting` defined inline. Pages receive props and have no autonomy (except `AnalyticsTab`, which calls `tauriInvoke` itself). | The "no global store" choice was deliberate (per context), but `App.tsx` is now a god-component and a `Promise.all` of 6 IPC calls in `refreshAllData` runs on every `scan:complete` / `cleanup:complete` / `archive:complete` event. | A 3rd feature needs shared state. |
| 12 | **P2** | `src/types/index.ts` | **Manual mirror of 11 Rust DTOs.** No serde-json-schema export, no codegen. Fields like `archive_hash`, `entry_count`, `archive_format` are missing on the TS side even though they're in the Rust `ArchiveRecord`. | Drift on the next model change. Frontend silently drops fields. | A model field is added without a TS update. |
| 13 | **P3** | `commands::scan::get_system_drives` (lines 122-138) | Hand-rolled `A:..=Z` drive probe lives in a Tauri command, not in an engine. Minor — drives are a system fact, not a domain concept. | None. | Multi-OS generalization. |
| 14 | **P3** | `commands::cleanup::create_confirmation_token` (lines 32-54) | Dispatch table uses string match on `action_type` against 3 literal strings. Adding a 4th action means editing this match **and** `engines::cleanup::token` and `engines::cleanup::executor` and the frontend. | Compile-time safety is lost. | A 4th action type. |
| 15 | **P3** | `engines::analyzer::cache_analyzer::analyze_duplicate_dependencies_from_manifests` (line 100) | Filters by `m.ends_with("package.json")` after JSON-decoding `project_types` looking for "Node" — but the filter is on the file name, not the project type. A non-Node project that happens to have a file named `package.json` (e.g. `docs/package.json`) is counted. | False-positive duplicate-dependency counts. | A docs project lands a `package.json`. |
| 16 | **P3** | `commands::tests` | Test file is named `tests.rs` (plural) inside `commands/`, so it runs as a unit test. It re-implements allowlist assertions and ad-hoc SQL poking. | Tests bypass the command layer. | A refactor moves the allowlist, tests still pass. |
| 17 | **P3** | `engines::analyzer::recommendation` (not opened; referenced by `worker.rs:8`) | Generator is called inline inside the scan worker's tx body. Recommendation logic is bound to scan timing — there is no "recompute recommendations" command. | Recommendations can only be refreshed by a full re-scan. | User dismisses a rec and wants a fresh one without re-scanning. |
| 18 | **P3** | `engines::scanner::worker::run_scan` (lines 289-371) | Manual `BEGIN` / per-statement `execute()` / `COMMIT` rather than `conn.transaction()`. The `delete_project_environments` + `INSERT project_scores` + `INSERT recommendations` are not a single rusqlite transaction. If `INSERT recommendations` fails after `INSERT project_scores`, **the scores and env upserts are committed but the tx wrapping fails to commit the final `COMMIT` only on panic** — actually, here it's a manual `COMMIT` so any failure between `BEGIN` and `COMMIT` simply leaves the DB in auto-commit. | Power loss mid-scan could leave the DB half-updated for one project. The `cleanup::executor` uses `conn.transaction()` correctly; `scanner::worker` does not. | Production scan failure on a real-world workspace. |
| 19 | **P3** | `bin/*` (7 binaries) | `debug_scan`, `phase10_detect_perf`, `phase10_scan_perf`, `scan_bench`, `test_worker`, `perf_profile`, `bench_large` — perf harnesses and debug entry points. | Repo hygiene; they're not in the Tauri binary, but they grow. | A new dev tool needs a 3rd file. |
| 20 | **P3** | `commands::scan::start_scan` — `_force_full: bool` parameter | The flag is accepted, passed into `ScanWorker::run_scan`, and ignored (`_force_full`). The frontend always sends `false`. | Dead parameter. | Frontend ever sends `true`. |

## 7. Technical Debt Inventory (phase 12 classified)

### P0 — Must fix (correctness / security)
- (none new beyond Phase 11 P0s; the scan-cancel, double-consume, busy-timeout, and `\\?\` TOCTOU fixes from Phase 11 already hold. New P0s are **architectural smells**: items 1-3 above — pattern duplication that compounds with each new long-running command, and a hidden 2-lock re-acquisition in `get_dashboard_stats`.)

### P1 — Should fix before v1 release
- **#4 Scheduler bypasses scan registry.** `scheduler::start_scheduler` opens its own DB and calls `ScanWorker::run_scan` without `registry().try_acquire()`. If a user starts a scan while the scheduler fires, no cap is enforced.
- **#5 `auto_delete` is a no-op.** Policy evaluator counts actions but never executes them; UI displays a number that is not real.
- **#6 Engine cross-dependency.** `engines::cleanup::executor` imports `engines::scanner::size::measure_dir_fast`; move the size primitive to `utils::fs_size` (or similar) and have both engines import it.
- **#7 Path-resolution knowledge leaks into an engine.** `engines::analyzer::cache_analyzer` hardcodes USERPROFILE/APPDATA/LOCALAPPDATA. Centralize.
- **#5 (validation) Duplicated SQL path-prefix filter.** `get_projects` and `get_dashboard_stats` both hand-build the same 4-tuple. Extract.

### P2 — Should fix during normal maintenance
- **#11 `App.tsx` is a god-component.** 7 useState buckets, one 6-call `Promise.all` re-runs on every event. Consider splitting per-tab data owners or extracting the event-driven refresh into a hook.
- **#12 TS DTO drift.** Missing `archive_hash`, `entry_count`, `archive_format` on `ArchiveRecord` TS mirror. Add a CI check, or generate from JSON schema.
- **#9 Three near-identical `get_trusted_*_root()` functions.** Collapse into one parameterized helper.
- **#10 Subprocess runner in `engines::archive::restorer`.** Move to `engines::process` or `utils::process`.
- **#18 Manual BEGIN/COMMIT in `scanner::worker`.** Replace with `conn.transaction()` for consistency with `cleanup::executor`.
- **#17 No "recompute recommendations" command.** Recommendations can only be regenerated by a full scan.

### P3 — Nice to have
- **#13 Drives probe in a command, not an engine.** Move to `engines::system`.
- **#14 String-keyed `action_type` dispatch.** Promote to a Rust enum shared with the frontend.
- **#15 Cache-analyzer `package.json` false positives.** Filter by `project_types` LIKE, not by file name.
- **#16 `commands::tests` mirrors the allowlist.** Use `include_str!` or `const ALLOWED_KEYS` shared with `commands::settings`.
- **#19 `bin/*` proliferation.** Group debug/bench under one `tools/` workspace or feature-gate.
- **#20 Unused `force_full` parameter.** Either implement or drop from the IPC contract.

## 8. Cross-Cutting Findings (Not a violation, but noteworthy)

1. **Path-prefix handling is the #1 source of complexity.** Five distinct sites each hand-build the canonical+UNC prefix filter, the `\\?\` strip appears in 3 files, and the workspace/archive/restore root resolvers are 3 near-clones. Centralizing in `db::path_filter` and `utils::path_security::normalize_*` would remove ~150 lines.
2. **Dedicated-conn pattern is now load-bearing** (Phase 8) but spread across 3 sites. It needs a single helper.
3. **The `App.tsx` "one owner" pattern is consistent with the "no Redux/Zustand" choice** but pushes the IPC contract outward — every page that wants data on its own mount (e.g. `AnalyticsTab`) ends up calling `tauriInvoke` directly, which means two fetch paths (prop-injected vs. self-fetch) coexist. Either commit to "App owns all" or "pages own their data" — the current mix is inconsistent.
4. **The `TrustedCaller` enum is the strongest piece of layering in the codebase.** It collapses what would otherwise be a boolean soup of `allow_absolute` flags into a type-level intent. Worth replicating for other trust decisions (e.g. `action_type` in tokens, `operation` in IPC args).
5. **Scheduler is the only module that breaks the engine pattern.** It opens DB, walks engines, dispatches notifications — all from a free function. Wrapping it in an `AutoScanService` would align it with the rest of the system.

## 9. Summary

- **Dependency direction holds**: UI → IPC → Engine → Infra. No cycles.
- **`utils` is the cleanest layer** (zero domain knowledge). **`models` is the second cleanest.**
- **The biggest P0-P1 risks are the dedicated-conn pattern duplication (#1, #2), the command-as-compositor pattern in `get_dashboard_stats` (#3), the scheduler bypassing the scan registry (#4), and the silent `auto_delete` no-op (#5).**
- **`engines::scanner::size` has become an accidental shared utility**; promoting it to `utils::fs_size` would remove the only meaningful cross-engine coupling.
- **The frontend is one god-component away from collapse** but is internally consistent with its chosen architecture.
- **Test surface is 68/68 green** but `#16` (allowlist mirroring) is a brittle test that gives false confidence.
- **No `commands/*` circular import, no `engines/*` ↔ `commands/*` reverse import, no Rust→frontend type-coupling beyond string-typed `action_type` dispatch.**

### Files created
- `D:\Belajar\Projek\CodeVault\plans\20260904-phase12-architecture-review.md` (this file)

### Code modified
- None.
