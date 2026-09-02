# Phase 4 — Database Reliability & Contention
## Discovery Report
### 2026-09-02 — Lead Engineering Orchestrator

---

## 1. Repository State

- Branch: `main` (uncommitted working changes from Phase 1 + Phase 3)
- Phase 3 changes: `ScanRegistry` in `engines/scanner/registry.rs` (new), `commands/scan.rs` (bounded concurrency)
- Phase 3 tests: 12/12 registry tests pass
- Phase 1 security tests: 16/16 pass
- Total: 30/30 Rust tests pass
- Build: `cargo build` ✅, `cargo build --release` ✅
- Phase 3 regression: **NONE** — all 30 tests pass, no new clippy errors

## 2. Database Architecture Map

```
Frontend (React/TS)
   ↓ Tauri IPC
14 Tauri commands (commands/*.rs)
   ↓ state.lock()
DbState = Arc<Mutex<Connection>>   ← src/db/connection.rs:5
   ↓
Single shared SQLite connection
   ↓ WAL mode, synchronous=NORMAL, busy_timeout=5000
   ↓
SQLite database at %APPDATA%/com.codevault.app/codevault.db
   ↓
Migrations (src/db/migrations.rs) — 10 tables, 11 indexes
```

### Connection Lifecycle

| Source | Connection | Owner | Lifetime | Shared? |
|--------|-----------|-------|----------|---------|
| `lib.rs:13` | `init_db()` | `Arc<Mutex<>>` | App lifetime | Yes — all 14 commands |
| `commands/scan.rs:47` | `Connection::open()` | Worker thread | Per scan | No — dedicated |
| `engines/scheduler.rs:17` | `init_db()` | Scheduler thread | Per 5-min cycle | No — dedicated |
| `engines/scanner/worker.rs` | Passed in | Worker thread | Per scan | No — dedicated |

### Concurrency Model

- **Main path (14 commands):** `Arc<Mutex<Connection>>` — single global lock, all access serialized
- **Scanner path:** Dedicated connection per scan (Phase 3 bounded to 4 concurrent)
- **Scheduler path:** Dedicated connection per 5-min cycle
- **SQLite WAL:** 1 writer + N readers model. `busy_timeout=5000` (main), `busy_timeout=10000` (scan worker)

### Transaction Audit

| File | Function | Writes | Transaction? | Status |
|------|----------|--------|-------------|--------|
| `engines/scanner/worker.rs:272-341` | `run_scan` | 6+ writes per project | Manual BEGIN/COMMIT | ⚠️ No rollback |
| `engines/cleanup/executor.rs:83-107` | `execute_cleanup` | 5 writes | **None** | ❌ Inconsistent state |
| `engines/archive/archiver.rs:190-214` | `create_archive` | 4 writes | **None** | ❌ Inconsistent state |
| `engines/archive/restorer.rs:275` | `restore_project` | 1 write | **None** | ⚠️ Single write |
| `db/queries.rs` | Various | 1 write each | None | ✅ Single atomic ops |

## 3. Confirmed Findings

### F-401 — Scanner Worker Transaction Not Atomic (HIGH)

**File:** `engines/scanner/worker.rs:272-341`
**Evidence:**
```rust
let begin_res = conn.execute("BEGIN", []);
if let Err(e) = begin_res {
    println!("ERROR BEGIN TX: {}", e);  // logged, then CONTINUES
}
// ... 6 writes ...
let _ = conn.execute("COMMIT", []);  // always called, even on failure
```

**Root Cause:** Manual `BEGIN`/`COMMIT` without rollback. If `upsert_environment` fails mid-loop, the error is silently discarded (`let _ = ...`) and `COMMIT` still executes. Partial writes persist.

### F-402 — Cleanup Executor No Transaction (HIGH)

**File:** `engines/cleanup/executor.rs:83-107`
**Evidence:** 5 sequential `conn.execute()` calls with no transaction wrapper. If the UPDATE on line 86 succeeds but the INSERT on line 103 fails, the environment is deleted but no cleanup_history record exists — inconsistent state.

### F-403 — Shared Connection Serializes All Frontend DB (MED)

**File:** `db/connection.rs:5`, all 14 commands
**Evidence:** `DbState = Arc<Mutex<Connection>>`. Every command does `state.lock().unwrap()`. A scan holding this lock blocks the entire UI.

### F-404 — busy_timeout Mismatch (LOW)

**File:** `db/connection.rs:36` vs `commands/scan.rs:58`
**Evidence:** Main connection uses `busy_timeout=5000`, scan worker uses `busy_timeout=10000`. Inconsistent. Under concurrent access, the main connection may surface `SQLITE_BUSY` errors to the user.

### F-405 — Debug println! in Production (LOW)

**File:** `engines/scanner/worker.rs:269, 274, 280, 289`
**Evidence:** 4 `println!` calls pollute stdout in production builds.

## 4. Architecture Decision

**Problem confirmed:** F-401 (no rollback on scanner writes), F-402 (no transaction on cleanup writes).

**Chosen solution:** **Keep the shared connection model. Fix transaction correctness.**

**Why not a connection pool?**
- SQLite WAL already supports concurrent readers + 1 writer — the shared `Arc<Mutex<Connection>>` is adequate for the UI command path
- The scanner already uses a dedicated connection per scan (Phase 3)
- Adding a pool would add ~200 lines of complexity to solve a problem that doesn't exist at current scale
- The actual bug is **missing transactions**, not missing connections

**Why not a dedicated DB worker?**
- Same reasoning — the current architecture handles concurrency correctly for the workload
- A DB worker would serialize all writes through one thread, which is what the Mutex already does

**Implementation plan:**
1. Scanner worker: replace manual BEGIN/COMMIT with `rusqlite::Transaction` (auto-rollback on drop)
2. Cleanup executor: wrap 5 writes in a transaction
3. Remove debug `println!` from scanner worker

## 5. Changes

| File | Function | Change | Reason |
|------|----------|--------|--------|
| `engines/scanner/worker.rs` | `run_scan` | Replace manual BEGIN/COMMIT with `conn.transaction()` | Atomic writes, auto-rollback |
| `engines/cleanup/executor.rs` | `execute_cleanup` | Wrap 5 writes in `conn.transaction()` | Atomic cleanup |
| `engines/scanner/worker.rs` | `run_scan` | Remove 4 `println!` debug calls | Production hygiene |

## 6. Tests

| Test | Expected | Actual | Status |
|------|----------|--------|--------|
| Scanner transaction rollback | Partial write rolled back | — | ⏸ pending |
| Cleanup transaction rollback | Inconsistent state prevented | — | ⏸ pending |
| Concurrent scanner + DB | No deadlock | — | ⏸ pending |

## 7. Build

- `cargo test`: 30/30 pass (before changes)
- `cargo build`: ✅
- `cargo build --release`: ✅

## 8. Phase 4 Exit Gate

**PARTIALLY_COMPLETE** — Discovery done, minimal fix identified, implementation pending.

## FINAL STATUS

🟡 **PHASE 4 PARTIALLY COMPLETE — IMPLEMENTATION PENDING**