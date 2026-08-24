# CodeVault — System Architecture

Author: Satria Divo Praditya
Companion to: PRD v1.1, Technical Design Document, Database Design

This document describes how CodeVault's components connect and communicate — the shapes of data flowing between layers, the boundaries that prevent one layer from reaching past another, and the runtime behavior of the system as a whole. Implementation details (crates, formulas, SQL schemas) live in the Technical Design Document and Database Design.

---

## 1. High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Tauri Shell (WebView)                        │
│  ┌───────────────────────────────────────────────────────────────┐  │
│  │                    React Frontend (TypeScript)                 │  │
│  │                                                               │  │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────┐  │  │
│  │  │ Dashboard │  │ Projects │  │ Storage  │  │  Cleanup /   │  │  │
│  │  │  Page     │  │  Page    │  │  Page    │  │ Archive Page │  │  │
│  │  └──────────┘  └──────────┘  └──────────┘  └──────────────┘  │  │
│  │                                                               │  │
│  │  ┌──────────────────────────────────────────────────────────┐ │  │
│  │  │              Shared UI Layer (shadcn/ui)                 │ │  │
│  │  │   Tables · Dialogs · Progress · Toasts · Charts         │ │  │
│  │  └──────────────────────────────────────────────────────────┘ │  │
│  │                                                               │  │
│  │  ┌──────────────────────────────────────────────────────────┐ │  │
│  │  │            State Management (TanStack Query)             │ │  │
│  │  │   Cache · Sync · Optimistic Updates · Event Ingestion   │ │  │
│  │  └──────────────────────────────────────────────────────────┘ │  │
│  └───────────────────────────────────────────────────────────────┘  │
│                              │  Tauri IPC                           │
│                              │  invoke() / listen()                  │
│                              ▼                                      │
│  ┌───────────────────────────────────────────────────────────────┐  │
│  │                   Rust Core (Backend)                         │  │
│  │                                                               │  │
│  │  ┌─────────────────────────────────────────────────────────┐  │  │
│  │  │                  Command Layer (IPC Handlers)           │  │  │
│  │  │  scan · analyze · cleanup · archive · restore · query   │  │  │
│  │  └────────────────────────┬────────────────────────────────┘  │  │
│  │                           │                                    │  │
│  │  ┌───────────┬────────────┼────────────┬───────────────┐      │  │
│  │  ▼           ▼            ▼            ▼               ▼      │  │
│  │  ┌────────┐ ┌──────────┐ ┌──────────┐ ┌────────────┐ ┌─────┐ │  │
│  │  │Scanner │ │ Analyzer │ │ Rec      │ │ Archive    │ │ DB  │ │  │
│  │  │Engine  │ │ Engine   │ │ Engine   │ │ Engine     │ │Layer│ │  │
│  │  └────────┘ └──────────┘ └──────────┘ └────────────┘ └─────┘ │  │
│  │                                                               │  │
│  └───────────────────────────────────────────────────────────────┘  │
│                              │                                      │
│                              ▼                                      │
│  ┌──────────────┐   ┌──────────────┐   ┌────────────────────┐      │
│  │   SQLite DB  │   │   Filesystem │   │  External (opt.)   │      │
│  │  (codevault  │   │   (Projects, │   │  OpenAI / Anthropic│      │
│  │   .db)       │   │    Archives) │   │  (v0.7+ only)      │      │
│  └──────────────┘   └──────────────┘   └────────────────────┘      │
└─────────────────────────────────────────────────────────────────────┘
```

---

## 2. Layer Descriptions

### 2.1 Tauri Shell

The outermost layer. Tauri provides:
- A native OS window embedding a WebView (Chromium on Windows)
- The IPC bridge between JavaScript and Rust
- The security model: every Rust function exposed to frontend must be explicitly declared in `capabilities/`

Tauri does NOT touch the filesystem directly. It delegates everything to the Rust core via registered commands.

### 2.2 React Frontend

Runs entirely inside the WebView. Responsibilities:
- Rendering UI (pages, tables, charts, dialogs)
- Managing user interaction state (which tab is active, which project is selected)
- Invoking backend commands via Tauri's `invoke()` API
- Listening for backend progress events via Tauri's `event.listen()` API
- Caching command results via TanStack Query (stale-while-revalidate, automatic refetch)

**Frontend never touches:**
- The filesystem
- SQLite database directly
- Project files, environment folders, or archive files

All data access goes through Tauri IPC commands.

### 2.3 Rust Core (Backend)

Owns all side effects. Structured into isolated engines:

| Engine | Responsibility | Crates |
|---|---|---|
| **Scanner** | Walk directories, detect project roots, measure sizes | `jwalk` (parallel walk), `rayon` (thread pool) |
| **Analyzer** | Compute project scores, generate recommendations | `rusqlite` (read signals), custom decay formulas |
| **Archive** | Snapshot manifests, compress/decompress, manage archive storage | `zstd-rs` (compression), `tempfile` |
| **Cleanup** | Execute confirmed deletions, validate tokens | `rusqlite` (token validation) |
| **Database** | Schema migrations, query helpers, transaction management | `rusqlite` (WAL mode) |

Each engine is a Rust module (`src/engines/`) that exposes a clean public API. The Command Layer wires these to Tauri IPC handlers.

### 2.4 Storage Layer

| Store | Type | Location |
|---|---|---|
| Application database | SQLite (WAL mode) | `%APPDATA%/com.codevault.app/codevault.db` |
| Archive files | `.zst` compressed | `%USERPROFILE%/CodeVault/Archives/` (configurable) |
| Active projects | Native filesystem | User's original project paths (read-only except during cleanup/archive) |

---

## 3. Communication Patterns

### 3.1 Frontend → Backend (Command Invocation)

```
Frontend                           Rust Core
    │                                  │
    │  invoke("scan_workspace",        │
    │    { root_path: "D:\\Projects" })│
    │ ────────────────────────────────►│
    │                                  │  → ScanEngine::start(root_path)
    │                                  │
    │  Promise<Result<ScanSummary>>    │
    │◄──────────────────────────────── │
    │                                  │
```

**Pattern:** Request-Response via Tauri's `invoke()`. Returns a `Promise` that resolves when the command completes.

Used for: `get_projects`, `get_project_detail`, `get_dashboard_stats`, `get_recommendations`, `create_confirmation_token`.

**Critical rule:** Long-running commands (scan, archive, restore) must NOT block the WebView thread. They spawn async tasks and communicate progress via events (see §3.2).

### 3.2 Backend → Frontend (Event Streaming)

```
Rust Core                          Frontend
    │                                  │
    │  emit("scan:progress",           │
    │    { files_scanned: 45000,       │
    │      projects_found: 12,         │
    │      current_path: "...\\ai" }) │
    │ ────────────────────────────────►│
    │                                  │  event.listen("scan:progress",
    │                                  │    callback → updateProgressUI)
    │                                  │
    │  emit("scan:complete",           │
    │    { total_projects: 47,         │
    │      total_size: 184_000_000_000})│
    │ ────────────────────────────────►│
    │                                  │  event.listen("scan:complete",
    │                                  │    callback → refreshQueries)
```

**Pattern:** Backend emits named events. Frontend subscribes via `event.listen()`. Events are fire-and-forget — backend does not wait for frontend acknowledgement.

**Event namespaces:**

| Event | Payload | When |
|---|---|---|
| `scan:progress` | `{ files_scanned, projects_found, current_path }` | Every ~500 files during scan |
| `scan:complete` | `{ total_projects, total_size, duration_ms }` | Scan finishes |
| `scan:error` | `{ message, path }` | Non-fatal error (permission denied, etc.) |
| `archive:progress` | `{ phase, percent, current_file }` | During compression |
| `archive:complete` | `{ archive_path, original_size, compressed_size }` | Archive done |
| `restore:progress` | `{ phase, percent, output }` | During decompression + install |
| `restore:complete` | `{ outcome, warnings }` | Restore finished (FR-030: success/partial/failed) |
| `cleanup:complete` | `{ paths_deleted, size_freed }` | Cleanup batch done |

### 3.3 Frontend ↔ Database (via Rust commands)

Frontend never reads SQLite directly. Pattern:

```
Frontend                    Command Layer              Database Layer
    │                           │                          │
    │  invoke("get_projects",   │                          │
    │    { filter: "node",      │                          │
    │      sort: "size_desc" }) │                          │
    │ ─────────────────────────►│  query_projects(filter)  │
    │                           │ ────────────────────────►│
    │                           │                          │  SELECT...FROM projects
    │                           │  Vec<Project>            │
    │                           │◄─────────────────────────│
    │  Vec<ProjectSummary>      │                          │
    │◄───────────────────────── │                          │
```

**Why not direct SQLite from frontend:** The database file is on disk, accessible only to Rust. Keeping all DB access in Rust ensures:
- Single source of truth (no stale frontend caches that disagree with DB)
- Query logic co-located with business logic (score computation, token validation)
- No SQLite WASM overhead in the WebView

---

## 4. Security Model

### 4.1 Tauri Capabilities (IPC Gate)

Tauri v2 uses a capability-based permission system. Every command the frontend can call must be explicitly declared:

```jsonc
// src-tauri/capabilities/default.json
{
  "identifier": "default",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "scanner:allow-start-scan",
    "scanner:allow-get-projects",
    "scanner:allow-get-project-detail",
    "analyzer:allow-get-recommendations",
    "analyzer:allow-compute-scores",
    "cleanup:allow-create-confirmation-token",
    "cleanup:allow-execute-cleanup",
    "archive:allow-create-archive",
    "restore:allow-restore-project",
    "archive:allow-get-archives",
    "dashboard:allow-get-stats",
    "settings:allow-get",
    "settings:allow-set"
  ]
}
```

### 4.2 Confirmation Token Flow (FR-022, NFR-017)

This is the core safety mechanism. Every destructive action requires a token.

```
1.  Frontend:  invoke("get_recommendations")
    Backend:   generates token + hashes filesystem state
    Backend:   returns { recommendation, token, expires_at }

2.  Frontend:  shows confirmation dialog with exact paths + sizes
    User:      clicks "Confirm Delete"

3.  Frontend:  invoke("execute_cleanup", { token: "abc123..." })
    Backend:   validates: token exists? expired? already consumed?
    Backend:   validates: filesystem hash still matches? (FR-022)
    Backend:   if valid → delete → mark token consumed
    Backend:   if stale → reject + emit scan:error → frontend re-prompt
```

### 4.3 Data Flow Boundaries

```
                    ┌─────────────────────────────────────────────┐
  User interaction  │  React Frontend                             │
  UI state, queries │  (browser sandbox — no filesystem access)   │
                    └───────────────────┬─────────────────────────┘
                                        │ IPC only
                    ┌───────────────────▼─────────────────────────┐
  All side effects  │  Rust Core                                  │
  filesystem, DB,   │  (full system access, gated by commands)    │
  external APIs     │                                             │
                    └───────────────────┬─────────────────────────┘
                                        │
              ┌─────────────────────────┼─────────────────────────┐
              ▼                         ▼                         ▼
         Filesystem               SQLite DB                External APIs
    (projects, archives)     (codevault.db)           (OpenAI/Anthropic,
                                                       v0.7+ only)
```

**Key invariant:** The WebView sandbox prevents the frontend from reading arbitrary files. The only way to access the filesystem is through Rust commands that implement business logic (validation, confirmation tokens, permission checks). A compromised frontend cannot delete files — it can only call commands that enforce safety guarantees.

---

## 5. Concurrency Model

### 5.1 Scan Pipeline (Parallel)

```
Root path
    │
    ▼
┌───────────────────┐
│ Directory Walker   │  ← rayon thread pool (configurable, default 4 threads)
│ (jwalk parallel)   │
└─────────┬─────────┘
          │ batched directory entries
          ▼
┌───────────────────┐
│ Manifest Detector  │  ← runs on walker thread, minimal overhead
│ (check for known   │     just stat + filename match
│  manifest files)   │
└─────────┬─────────┘
          │ project candidates
          ▼
┌───────────────────┐
│ Environment        │  ← once env folder matched, switch to size-only
│ Matcher            │     (no deeper manifest scan inside node_modules)
└─────────┬─────────┘
          │ sized projects
          ▼
┌───────────────────┐
│ SQLite Batch       │  ← write in transactions of ~100 rows, not per-file
│ Writer             │     avoids SQLite lock contention
└───────────────────┘
```

### 5.2 Long-Running Operations (Async)

```
Frontend                          Rust Core
    │                                 │
    │  invoke("start_scan")           │
    │ ──────────────────────────────► │
    │                                 │  tokio::spawn(async move {
    │                                 │    scan_engine.run().await
    │                                 │  })
    │  returns immediately            │
    │◄──────────────────────────────  │
    │                                 │
    │  (UI stays interactive)         │
    │                                 │  scan progress emits events
    │  listen("scan:progress")        │
    │◄ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─  │
    │  update progress bar            │
    │                                 │
    │  listen("scan:complete")        │
    │◄ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─  │
    │  refetch queries + show summary │
```

NFR-003 (UI stays interactive during scan) is enforced by this async pattern — the scan runs in a background tokio task, never on the WebView's IPC thread.

---

## 6. Module Dependency Graph

```
                    ┌──────────────┐
                    │  main.rs     │  ← Tauri app setup, register commands
                    └──────┬───────┘
                           │
              ┌────────────┼────────────┐
              ▼            ▼            ▼
        ┌──────────┐ ┌──────────┐ ┌──────────┐
        │commands/ │ │ engines/ │ │ models/  │
        │(IPC layer│ │(business │ │(data     │
        │ handlers)│ │ logic)   │ │ structs) │
        └────┬─────┘ └────┬─────┘ └──────────┘
             │             │
             │    ┌────────┼────────┬────────────┐
             │    ▼        ▼        ▼            ▼
             │  ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐
             │  │scan  │ │anal  │ │arch  │ │clean │
             │  │engine│ │yzer  │ │ive   │ │up    │
             │  └──┬───┘ └──┬───┘ └──┬───┘ └──┬───┘
             │     │        │        │        │
             │     └────┬───┴────┬───┘        │
             │          ▼        ▼            │
             │     ┌────────┐ ┌──────────┐    │
             │     │ db     │ │ fs_utils │    │
             │     │(sqlite)│ │(path,    │    │
             │     │        │ │ hash,    │    │
             │     │        │ │ permissions)  │
             │     └────────┘ └──────────┘    │
             │                                │
             └──── commands depend on engines │
                   engines depend on db + fs  │
                   models are pure data (no deps)
```

### Module Responsibilities

| Module | Responsibility |
|---|---|
| `main.rs` | Tauri app initialization, register all commands + managed state, run migrations |
| `commands/` | Thin IPC handlers — validate input, call engine, return result. No business logic here. |
| `engines/` | All business logic. Scanner, Analyzer, Archive, Cleanup, Recommendation. |
| `models/` | Data structs (`Project`, `Environment`, `Score`, `Recommendation`, etc.) with serde serialization |
| `db/` | SQLite connection pool, migration runner, query helpers |
| `fs_utils/` | Path canonicalization, permission checks, size computation, manifest parsing |
| `score/` | Decay functions, weight normalization, signal aggregation (Design §4) |
| `token/` | Confirmation token generation, validation, expiry (FR-022) |

---

## 7. Data Flow: End-to-End Scan Example

```
User clicks "Scan D:\Projects"
    │
    ▼
Frontend: invoke("scan_workspace", { root_path: "D:\\Projects" })
    │
    ▼
commands::scan::start_scan()
    │  validates path exists + readable
    │  creates scan_roots row (started_at = now)
    │  spawns async task
    │
    ▼
engines::scanner::run(root_path)
    │
    │  jwalk parallel walker
    │    ├─ "D:\Projects\my-app\" → found package.json → Node project
    │    │   ├─ node_modules\ → environment, size=2.1GB
    │    │   └─ .venv\ → environment, size=890MB
    │    ├─ "D:\Projects\ml-model\" → found pyproject.toml → Python project
    │    │   └─ .venv\ → environment, size=5.2GB
    │    └─ "D:\Projects\node_modules\foo\" → FR-011: skip, inside env folder
    │
    │  emit("scan:progress", { files_scanned: 45000, projects_found: 12, ... })
    │
    ▼
db::batch_insert_projects + environments
    │  BEGIN TRANSACTION
    │  INSERT INTO projects (...)
    │  INSERT INTO environments (...) × N
    │  UPDATE scan_roots SET last_scan_finished_at = now
    │  COMMIT
    │
    ▼
engines::analyzer::compute_scores()
    │  for each project:
    │    gather signals (git, mtime, IDE, env freshness, build)
    │    apply weights + decay
    │    normalize to 0-100
    │    insert project_scores row
    │
    ▼
engines::analyzer::generate_recommendations()
    │  for projects with score ≤ 2 stars:
    │    check is_regenerable flag on environments
    │    create recommendations row (action, potential_saving)
    │
    ▼
emit("scan:complete", { total_projects: 47, total_size: 184_000_000_000, ... })
    │
    ▼
Frontend: TanStack Query auto-refetches
    │  get_dashboard_stats → fresh data
    │  get_projects → updated list
    │  get_recommendations → new cleanup suggestions
```

---

## 8. Configuration & Runtime

| Item | Value |
|---|---|
| App data dir | `%APPDATA%/com.codevault.app/` |
| Database file | `%APPDATA%/com.codevault.app/codevault.db` |
| Archive storage | `%USERPROFILE%/CodeVault/Archives/` (configurable) |
| Log file | `%APPDATA%/com.codevault.app/logs/codevault.log` |
| Scan thread count | 4 (configurable via settings table) |
| Token expiry | 300 seconds (configurable) |
| Event emit frequency | Every ~500 files scanned |
| SQLite WAL mode | Always on |
| SQLite batch write size | ~100 rows per transaction |

---

## 9. Technology Stack Summary

| Layer | Technology | Why |
|---|---|---|
| Shell | Tauri v2 | Native WebView, small binary (~5MB vs Electron's ~150MB), built-in security model |
| Frontend Framework | React 18 + TypeScript | Component model, ecosystem, team familiarity |
| Frontend UI | Tailwind CSS + shadcn/ui | Unstyled utility CSS + copy-paste component library, no runtime cost |
| Frontend State | TanStack Query | Cache + sync for async data, perfect for IPC command pattern |
| Frontend Routing | React Router | Simple page-based routing (Dashboard, Projects, Storage, Cleanup, Archive, Settings) |
| Frontend Tables | @tanstack/react-table + @tanstack/react-virtual | Headless table + virtualization for 500+ project lists |
| Backend Language | Rust | Performance (parallel filesystem walking), safety (no null, no data races), small binary |
| Scanner | jwalk + rayon | Parallel directory walking, thread pool, skip-optimization |
| Database | SQLite via rusqlite | Single file, zero config, WAL concurrent reads, embedded |
| Compression | zstd | Faster and better ratio than gzip/zip for source trees, native Rust crate |
| ID Generation | ULID | Time-sortable, no auto-increment coordination, works offline |
| Serialization | serde + serde_json | De facto Rust standard for JSON serialization |

---

## 10. Boundaries & Constraints

These are explicit "we do NOT do this" boundaries — important for anyone extending the architecture:

1. **Frontend does not own side effects.** It requests actions; Rust executes them. No exceptions.
2. **No REST API.** Tauri IPC is the only communication channel between frontend and backend. There is no HTTP server, no API endpoints, no CORS.
3. **No ORM.** Raw SQL via rusqlite. Queries are compile-time checked where possible. Migrations are numbered `.sql` files.
4. **No background daemons.** CodeVault does the scan/archive/restore when the user asks, then stops. No persistent service, no auto-scan on boot.
5. **No cloud.** All data stays local. External API calls (v0.7 AI) send only metadata, never source code (NFR-016).
6. **Single-instance app.** Tauri handles this — if the user launches CodeVault while it's already running, the existing window is focused.
