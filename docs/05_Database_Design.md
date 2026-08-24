# CodeVault — Database Design

Author: Satria Divo Praditya
Companion to: Technical Design Document §3, SRS, PRD v1.1

SQLite, single file, stored in the app's local data directory (`%APPDATA%/com.codevault.app/codevault.db` on Windows). WAL mode enabled — concurrent reads during scan writes without blocking UI queries.

This document supersedes the "rough shape" in Design §3 with the full production schema, including indexes, constraints, and the rationale behind every table that isn't obvious.

---

## 1. Entity-Relationship Overview

```
┌──────────────┐       ┌──────────────────┐
│   scan_roots │       │     settings     │
└──────┬───────┘       └──────────────────┘
       │ 1:N
       ▼
┌──────────────┐ 1:N  ┌──────────────────┐
│   projects   │─────▶│  environments    │
└──────┬───────┘      └──────────────────┘
       │
       ├─ 1:N ──▶ ┌──────────────────┐
       │          │ project_scores   │
       │          └──────────────────┘
       │
       ├─ 1:N ──▶ ┌──────────────────┐
       │          │ recommendations  │
       │          └──────────────────┘
       │
       ├─ 1:N ──▶ ┌──────────────────┐
       │          │ archive_records  │
       │          └──────────────────┘
       │
       ├─ 1:N ──▶ ┌──────────────────┐
       │          │ cleanup_history  │
       │          └──────────────────┘
       │
       └─ 1:N ──▶ ┌──────────────────┐
                  │ restore_history  │
                  └──────────────────┘

┌──────────────────┐
│ confirmation_    │   (standalone — references by token, not FK)
│ tokens           │
└──────────────────┘
```

---

## 2. Table Definitions

### 2.1 scan_roots

Tracks user-configured root paths (FR-001). Enables per-root incremental scans.

```sql
CREATE TABLE scan_roots (
  id          TEXT PRIMARY KEY,             -- ULID
  path        TEXT NOT NULL UNIQUE,         -- e.g. 'C:\', 'D:\Projects'
  label       TEXT,                         -- user-friendly name, nullable
  last_scan_started_at  INTEGER,            -- unix timestamp
  last_scan_finished_at INTEGER,            -- null = scan interrupted (NFR-009)
  total_projects_found  INTEGER DEFAULT 0,
  created_at  INTEGER NOT NULL
);
```

**Why this table exists:** Design §2 says scans target user-specified root paths. Without tracking which roots were scanned and when, incremental scan logic (FR-015) has no baseline to compare against. Also detects interrupted scans (NFR-009) — `started_at` set but `finished_at` null means crash recovery needed.

### 2.2 projects

Core entity. One row per detected project root.

```sql
CREATE TABLE projects (
  id               TEXT PRIMARY KEY,        -- SHA-256 hash of canonical absolute path
  scan_root_id     TEXT REFERENCES scan_roots(id) ON DELETE CASCADE,
  path             TEXT NOT NULL UNIQUE,
  name             TEXT NOT NULL,            -- directory basename
  project_types    TEXT NOT NULL,            -- JSON array: ["node","python"] (FR-010 multi-type)
  manifest_files   TEXT NOT NULL,            -- JSON array: ["package.json","pyproject.toml"]
  manifest_hash    TEXT,                     -- combined content hash for incremental scan (FR-015)
  root_mtime       INTEGER,                 -- directory mtime for incremental scan (FR-015)
  git_present      INTEGER NOT NULL DEFAULT 0,  -- FR-009
  last_git_commit_at   INTEGER,             -- unix timestamp, null if no git
  last_opened_at       INTEGER,             -- IDE recent-files, best-effort (Design §5)
  last_modified_at     INTEGER,             -- most recent file mtime under root
  last_env_updated_at  INTEGER,             -- lockfile/env folder mtime
  last_build_at        INTEGER,             -- build artifact mtime if detectable
  total_size_bytes     INTEGER NOT NULL DEFAULT 0,  -- FR-014 total
  source_size_bytes    INTEGER NOT NULL DEFAULT 0,  -- FR-014 non-environment portion
  env_size_bytes       INTEGER NOT NULL DEFAULT 0,  -- FR-014 sum of environment portions
  is_archived          INTEGER NOT NULL DEFAULT 0,
  last_scanned_at      INTEGER,
  created_at           INTEGER NOT NULL,
  updated_at           INTEGER NOT NULL
);

CREATE INDEX idx_projects_scan_root ON projects(scan_root_id);
CREATE INDEX idx_projects_archived  ON projects(is_archived);
CREATE INDEX idx_projects_types     ON projects(project_types);
```

**Design decisions:**
- `project_types` as JSON array, not enum — handles multi-type projects (FR-010) without junction table overhead for what's always read together.
- `source_size_bytes` + `env_size_bytes` precomputed — avoids aggregating environments table on every dashboard render (FR-032). Updated atomically during scan.
- `manifest_hash` + `root_mtime` together drive incremental scan skip logic (FR-015): if both unchanged, reuse cached sizes.

### 2.3 environments

One row per detected environment/cache folder inside a project. Multiple per project possible (monorepo with nested node_modules, or .venv + venv coexisting).

```sql
CREATE TABLE environments (
  id          TEXT PRIMARY KEY,             -- ULID
  project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL,                -- 'node_modules', 'venv', 'target', '__pycache__', etc.
  path        TEXT NOT NULL,                -- absolute path to the folder
  size_bytes  INTEGER NOT NULL DEFAULT 0,
  is_regenerable  INTEGER NOT NULL DEFAULT 1,  -- FR-020: only recommend if regenerable
  scanned_at  INTEGER NOT NULL
);

CREATE INDEX idx_env_project ON environments(project_id);
CREATE INDEX idx_env_kind    ON environments(kind);
```

**Why `is_regenerable`:** FR-020 says system shall NOT recommend deletion of environment folders that can't be regenerated via standard install command. A `node_modules` with a `package.json` + lockfile = regenerable. A `venv` without any `requirements.txt`/`pyproject.toml` = NOT regenerable. Scanner sets this flag during detection.

### 2.4 project_scores

Separated from projects — scores are recomputed on each scan, keeping history enables trend display.

```sql
CREATE TABLE project_scores (
  id              TEXT PRIMARY KEY,         -- ULID
  project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  total_score     INTEGER NOT NULL,         -- 0-100
  star_rating     INTEGER NOT NULL,         -- 1-5 (bucketed from total_score)
  -- individual signal contributions (after weight + decay, Design §4)
  git_recency_score     REAL,               -- null if signal unavailable (FR-018)
  modified_recency_score REAL,
  opened_recency_score   REAL,              -- null if IDE data unavailable
  env_freshness_score    REAL,
  build_recency_score    REAL,              -- null if undetectable
  signals_used    INTEGER NOT NULL,         -- count of non-null signals above
  computed_at     INTEGER NOT NULL
);

CREATE INDEX idx_scores_project ON project_scores(project_id);
CREATE INDEX idx_scores_stars   ON project_scores(star_rating);
```

**Why separate table:** Design §4 says users should see *why* a project scored low. Storing individual signal scores enables the detail view (FR-034). Keeping history (not just latest) enables future trend visualization without schema change.

### 2.5 recommendations

Generated from scores. Links a project to a suggested action.

```sql
CREATE TABLE recommendations (
  id              TEXT PRIMARY KEY,         -- ULID
  project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  environment_id  TEXT REFERENCES environments(id) ON DELETE CASCADE,  -- nullable: project-level vs env-level
  action_type     TEXT NOT NULL,            -- 'delete_env', 'archive_project'
  reason          TEXT NOT NULL,            -- human-readable: "Inactive 682 days"
  potential_saving_bytes INTEGER NOT NULL,
  is_dismissed    INTEGER NOT NULL DEFAULT 0,  -- user explicitly dismissed
  created_at      INTEGER NOT NULL
);

CREATE INDEX idx_rec_project ON recommendations(project_id);
CREATE INDEX idx_rec_dismissed ON recommendations(is_dismissed);
```

### 2.6 confirmation_tokens

Single-use, time-limited tokens for destructive actions (FR-022, NFR-017).

```sql
CREATE TABLE confirmation_tokens (
  token        TEXT PRIMARY KEY,            -- crypto-random, 32 bytes hex
  action_type  TEXT NOT NULL,               -- 'delete', 'archive', 'restore'
  target_path  TEXT NOT NULL,               -- path at time of recommendation
  target_hash  TEXT NOT NULL,               -- filesystem state hash at generation time
  payload      TEXT NOT NULL,               -- JSON: full action details for audit
  expires_at   INTEGER NOT NULL,            -- unix timestamp, ~5 min from creation
  consumed_at  INTEGER,                     -- null until used, set on execution
  created_at   INTEGER NOT NULL
);

CREATE INDEX idx_tokens_expires ON confirmation_tokens(expires_at);
```

**How it works (FR-022 flow):**
1. UI shows recommendation → backend generates token, hashes current filesystem state of target
2. User confirms → frontend sends token back
3. Backend validates: token exists, not expired, not consumed, AND `target_hash` still matches current filesystem state
4. If stale (hash mismatch) → reject, re-scan, re-prompt
5. If valid → execute, mark `consumed_at`

### 2.7 cleanup_history

Audit log of every executed delete (FR-023).

```sql
CREATE TABLE cleanup_history (
  id              TEXT PRIMARY KEY,         -- ULID
  project_id      TEXT REFERENCES projects(id) ON DELETE SET NULL,  -- SET NULL: project may be gone
  token           TEXT NOT NULL,            -- which confirmation_token authorized this
  action_type     TEXT NOT NULL,            -- 'delete_env', 'delete_cache'
  target_path     TEXT NOT NULL,
  target_kind     TEXT,                     -- 'node_modules', 'venv', etc.
  size_freed_bytes INTEGER NOT NULL,
  executed_at     INTEGER NOT NULL
);

CREATE INDEX idx_cleanup_project ON cleanup_history(project_id);
CREATE INDEX idx_cleanup_date    ON cleanup_history(executed_at);
```

### 2.8 archive_records

Links archived project to its compressed file and manifest snapshot (FR-024, FR-027, NFR-011).

```sql
CREATE TABLE archive_records (
  id              TEXT PRIMARY KEY,         -- ULID
  project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,  -- never orphan
  original_path   TEXT NOT NULL,            -- where project lived before archive
  archive_path    TEXT NOT NULL,            -- path to .zst compressed file
  manifest_snapshot TEXT NOT NULL,          -- JSON: {filename: content} of all manifest/lockfiles
  total_source_size_bytes INTEGER NOT NULL, -- pre-compression size
  archive_size_bytes      INTEGER NOT NULL, -- post-compression size
  archived_at     INTEGER NOT NULL
);

CREATE INDEX idx_archive_project ON archive_records(project_id);
```

**NFR-011 sidecar guarantee:** This table is the DB record. Additionally, archive metadata is written as `_codevault_meta.json` inside the .zst archive itself — so even if DB is rebuilt from scratch, archives are self-describing.

### 2.9 restore_history

Tracks restore attempts with 3-state outcome (FR-030).

```sql
CREATE TABLE restore_history (
  id              TEXT PRIMARY KEY,         -- ULID
  archive_id      TEXT NOT NULL REFERENCES archive_records(id),
  restore_path    TEXT NOT NULL,            -- where project was restored to
  outcome         TEXT NOT NULL CHECK(outcome IN ('success','partial','failed')),  -- FR-030
  install_command TEXT,                     -- what was executed: 'npm install', etc.
  warnings        TEXT,                     -- JSON array of warning messages (partial outcome)
  error_message   TEXT,                     -- null unless failed
  started_at      INTEGER NOT NULL,
  finished_at     INTEGER
);

CREATE INDEX idx_restore_archive ON restore_history(archive_id);
```

### 2.10 settings

Application-level key-value config.

```sql
CREATE TABLE settings (
  key    TEXT PRIMARY KEY,
  value  TEXT NOT NULL
);

-- Default rows:
-- ('archive_storage_path', '%USERPROFILE%\CodeVault\Archives')
-- ('scan_thread_count', '4')
-- ('token_expiry_seconds', '300')
-- ('ai_provider', 'none')
```

---

## 3. Migration Strategy

Migrations managed as numbered SQL files embedded in the Rust binary:

```
src-tauri/migrations/
  001_initial_schema.sql
  002_add_scores.sql
  ...
```

Schema version tracked in SQLite `PRAGMA user_version`. On app launch, Rust core runs any unapplied migrations sequentially before accepting commands. No ORM — raw SQL via `rusqlite` with compile-time checked queries where possible.

---

## 4. Integrity Guarantees

| Concern | Mechanism |
|---|---|
| Crash during scan (NFR-009) | `scan_roots.last_scan_finished_at` stays null → detected on next launch, triggers re-scan |
| Stale delete (FR-022) | `confirmation_tokens.target_hash` validated against live filesystem before execution |
| Archive record survives DB rebuild (NFR-011) | `_codevault_meta.json` sidecar inside every .zst archive |
| Failed restore preserves archive (FR-031) | `archive_records` row + .zst file never modified by restore; `ON DELETE RESTRICT` prevents orphaning |
| Partial scan data never shown as complete | Scan writes are batched in a transaction; `last_scan_finished_at` only set on commit |
