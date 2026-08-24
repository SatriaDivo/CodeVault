# CodeVault — API Specification (Tauri IPC)

Author: Satria Divo Praditya
Companion to: System Architecture, Database Design, PRD v1.1

CodeVault is a desktop app; it does not have a REST API. The "API" is the set of Tauri IPC commands invoked by the React frontend and handled by the Rust backend.

This document specifies the command signatures, request/response payloads, and emitted events.

All commands return a `Result<T, String>`, mapped to a Promise in the frontend. On success, the Promise resolves with `T`. On error, it rejects with the error string.

---

## 1. Scanner Commands

### `start_scan`
Initiates a workspace scan (FR-001). This is a long-running command; it returns immediately and progress is streamed via events.

- **Arguments:**
  - `root_path: string` (e.g. "D:\\Projects")
  - `force_full: boolean` (FR-016: bypass incremental cache)
- **Returns:** `null` (resolves immediately)
- **Events Emitted:**
  - `scan:progress` (see §6)
  - `scan:complete` (see §6)
  - `scan:error` (see §6)

### `get_scan_roots`
Retrieves all configured scan roots and their last scan status.

- **Arguments:** none
- **Returns:** `ScanRoot[]`
  ```typescript
  type ScanRoot = {
    id: string;
    path: string;
    label: string | null;
    last_scan_started_at: number | null;
    last_scan_finished_at: number | null;
    total_projects_found: number;
  };
  ```

---

## 2. Project Explorer & Analytics

### `get_projects`
Retrieves a list of scanned projects, with optional filtering/sorting (FR-033).

- **Arguments:**
  - `filter?: { types?: string[], min_score?: number, is_archived?: boolean }`
  - `sort?: { field: "size" | "score" | "name" | "recent", order: "asc" | "desc" }`
  - `limit?: number`
  - `offset?: number`
- **Returns:** `ProjectSummary[]`
  ```typescript
  type ProjectSummary = {
    id: string;
    name: string;
    path: string;
    project_types: string[]; // ["node", "python"]
    total_size_bytes: number;
    env_size_bytes: number;
    score: number;           // 0-100
    star_rating: number;     // 1-5
    is_archived: boolean;
    last_modified_at: number | null;
  };
  ```

### `get_project_detail`
Retrieves detailed breakdown for a single project, including environments and score factors (FR-034).

- **Arguments:**
  - `project_id: string`
- **Returns:** `ProjectDetail`
  ```typescript
  type ProjectDetail = {
    summary: ProjectSummary;
    environments: Environment[];
    score_breakdown: ScoreBreakdown;
  };

  type Environment = {
    id: string;
    kind: string; // "node_modules", ".venv"
    path: string;
    size_bytes: number;
    is_regenerable: boolean;
  };

  type ScoreBreakdown = {
    git_recency_score: number | null;
    modified_recency_score: number;
    opened_recency_score: number | null;
    env_freshness_score: number;
    build_recency_score: number | null;
    signals_used: number;
  };
  ```

### `get_dashboard_stats`
Retrieves aggregate metrics for the dashboard (FR-032).

- **Arguments:** none
- **Returns:** `DashboardStats`
  ```typescript
  type DashboardStats = {
    total_projects: number;
    total_storage_bytes: number;
    potential_savings_bytes: number;
    inactive_projects_count: number;
    archive_candidates_count: number;
  };
  ```

---

## 3. Recommendation & Cleanup

### `get_recommendations`
Retrieves active cleanup/archive recommendations.

- **Arguments:**
  - `include_dismissed?: boolean`
- **Returns:** `Recommendation[]`
  ```typescript
  type Recommendation = {
    id: string;
    project_id: string;
    project_name: string;
    environment_id: string | null;
    action_type: "delete_env" | "archive_project";
    reason: string;
    potential_saving_bytes: number;
  };
  ```

### `create_confirmation_token`
Generates a token required for destructive actions (FR-022).

- **Arguments:**
  - `action_type: "delete" | "archive" | "restore"`
  - `target_path: string` (e.g. "D:\\Projects\\app\\node_modules")
- **Returns:** `ConfirmationToken`
  ```typescript
  type ConfirmationToken = {
    token: string;
    target_path: string;
    expires_at: number; // unix timestamp
  };
  ```

### `execute_cleanup`
Executes a confirmed deletion of an environment folder.

- **Arguments:**
  - `token: string`
- **Returns:** `CleanupResult`
  ```typescript
  type CleanupResult = {
    success: boolean;
    error?: string;       // e.g. "Token expired", "Filesystem state changed"
    size_freed_bytes?: number;
  };
  ```
- **Events Emitted:**
  - `cleanup:complete` (see §6)

---

## 4. Archive & Restore

### `create_archive`
Compresses and moves a project, snapshotting its manifest (FR-024, FR-025, FR-026).

- **Arguments:**
  - `token: string`
  - `project_id: string`
- **Returns:** `ArchiveResult`
  ```typescript
  type ArchiveResult = {
    success: boolean;
    error?: string;
    archive_path?: string;
    archive_size_bytes?: number;
  };
  ```
- **Events Emitted:**
  - `archive:progress` (see §6)

### `get_archives`
Retrieves list of archived projects for the Archive Page.

- **Arguments:** none
- **Returns:** `ArchiveRecord[]`
  ```typescript
  type ArchiveRecord = {
    id: string;
    project_id: string;
    original_path: string;
    archive_path: string;
    total_source_size_bytes: number;
    archive_size_bytes: number;
    archived_at: number;
  };
  ```

### `restore_project`
Restores an archived project to a specific path and triggers dependency install (FR-028, FR-029).

- **Arguments:**
  - `token: string`
  - `archive_id: string`
  - `destination_path: string`
- **Returns:** `null` (resolves immediately, async progress)
- **Events Emitted:**
  - `restore:progress` (see §6)
  - `restore:complete` (see §6)

---

## 5. Settings

### `get_settings`
Retrieves app configuration.

- **Arguments:** none
- **Returns:** `Record<string, string>`

### `set_setting`
Updates a configuration key.

- **Arguments:**
  - `key: string`
  - `value: string`
- **Returns:** `null`

---

## 6. Events (Backend → Frontend)

Frontend subscribes using `@tauri-apps/api/event`.

### `scan:progress`
- **Payload:**
  ```typescript
  {
    files_scanned: number;
    projects_found: number;
    current_path: string;
  }
  ```

### `scan:complete`
- **Payload:**
  ```typescript
  {
    total_projects: number;
    total_size_bytes: number;
    duration_ms: number;
  }
  ```

### `scan:error`
- **Payload:**
  ```typescript
  {
    message: string;
    path: string;
  }
  ```

### `archive:progress`
- **Payload:**
  ```typescript
  {
    project_id: string;
    phase: "snapshot" | "compress" | "move" | "delete_env";
    percent: number;      // 0-100
    current_file: string;
  }
  ```

### `restore:progress`
- **Payload:**
  ```typescript
  {
    archive_id: string;
    phase: "decompress" | "install";
    percent: number;      // 0-100 (decompress only)
    output: string;       // stdout/stderr from install command
  }
  ```

### `restore:complete`
- **Payload:** (FR-030)
  ```typescript
  {
    archive_id: string;
    outcome: "success" | "partial" | "failed";
    warnings: string[];
    error_message: string | null;
  }
  ```

### `cleanup:complete`
- **Payload:**
  ```typescript
  {
    project_id: string;
    paths_deleted: string[];
    size_freed_bytes: number;
  }
  ```
