# CodeVault — Development Plan

Author: Satria Divo Praditya
Companion to: Product Roadmap, System Architecture, Database Design, API Specification

This plan breaks the Roadmap's versions into implementable sprints. Each sprint has clear deliverables, task breakdowns, and definition-of-done. All sprints are sequential — a sprint only starts when the previous one is fully done.

**Trello Board:** https://trello.com/b/aBmYkjZQ/codevault
> Each sprint maps to a Trello list. Each task below maps to a Trello card.

---

## Sprint 0 — Project Setup & Foundation
**Duration:** ~3 days
**Goal:** Working Tauri + React dev environment, CI pipeline, DB migrations running.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 0.1 | Initialize Tauri v2 project (Rust + TypeScript) | Shell | — |
| 0.2 | Setup React + Tailwind + shadcn/ui | Frontend | — |
| 0.3 | Setup rusqlite + run initial schema migration (001_initial_schema.sql) | Backend | — |
| 0.4 | Define project folder structure (see `10_Folder_Structure.md`) | Both | — |
| 0.5 | Setup CI: `cargo build`, `cargo test`, `npm run build`, `npm run lint` | DevOps | — |
| 0.6 | Tauri window config: borderless, min-size 1280×720, single-instance | Shell | — |
| 0.7 | Setup Tauri capabilities manifest (empty commands for now) | Shell | — |

**Definition of Done:**
- `cargo tauri dev` launches a window with React + Tailwind rendering a placeholder
- `cargo test` passes with zero tests
- SQLite migration runs on first launch
- CI pipeline green

---

## Sprint 1 — Workspace Scanner (→ v0.1)
**Duration:** ~2 weeks
**Roadmap:** v0.1 — Workspace Scanner
**Goal:** Scan a root path, detect project roots by manifest, write to SQLite. No UI yet beyond barebones list.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 1.1 | Implement `jwalk` + `rayon` parallel directory walker | Backend/Scanner | — |
| 1.2 | Implement manifest detector (`package.json`, `Cargo.toml`, `pyproject.toml`, `pubspec.yaml`, `pom.xml`, `build.gradle`, `go.mod`, `*.sln`) — FR-002 through FR-008 | Backend/Scanner | — |
| 1.3 | Implement environment folder matcher (`node_modules`, `.venv`, `target`, etc.) — FR-012 | Backend/Scanner | — |
| 1.4 | Implement `is_regenerable` flag on environments — FR-020 | Backend/Scanner | — |
| 1.5 | Implement incremental scan logic (manifest hash + root mtime) — FR-015 | Backend/Scanner | — |
| 1.6 | Implement `start_scan` Tauri command | Backend/Commands | — |
| 1.7 | Implement `get_scan_roots` Tauri command | Backend/Commands | — |
| 1.8 | Implement scan event streaming (`scan:progress`, `scan:complete`, `scan:error`) | Backend/Commands | — |
| 1.9 | Git presence + last commit detection — FR-009 | Backend/Scanner | — |
| 1.10 | Handle symlinks, hidden folders, permission errors gracefully | Backend/Scanner | — |
| 1.11 | Build barebones frontend: root path input + "Scan" button + raw list of scanned projects | Frontend | — |
| 1.12 | Multi-type project detection (monorepo with both `package.json` and `Cargo.toml`) — FR-010 | Backend/Scanner | — |

**Definition of Done:**
- Point at `D:\` with 100+ real projects → all detected, none missed
- Second scan of unchanged workspace is visibly faster (< 5s for 500 projects — NFR-002)
- `scan:progress` events fire every ~500 files
- Barebones frontend shows project list from `get_projects`

---

## Sprint 2 — Storage Analyzer & Project Explorer (→ v0.2 + v0.3)
**Duration:** ~2 weeks
**Roadmap:** v0.2 — Project Explorer + v0.3 — Storage Analyzer
**Goal:** Size breakdown per project, filterable/searchable list, dashboard stats.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 2.1 | Implement size computation for each environment folder — FR-013 | Backend/Scanner | — |
| 2.2 | Implement total/source/env size split per project — FR-014 | Backend/Scanner | — |
| 2.3 | Implement `get_projects` command with filter/sort/pagination — FR-033 | Backend/Commands | — |
| 2.4 | Implement `get_project_detail` command — FR-034 | Backend/Commands | — |
| 2.5 | Implement `get_dashboard_stats` command — FR-032 | Backend/Commands | — |
| 2.6 | Validate size numbers against `du` / Explorer on 3+ real machines — NFR accuracy | QA | — |
| 2.7 | Build Projects page: table with search, type filter, score filter, sort — UI Spec §2.2 | Frontend | — |
| 2.8 | Build Project Detail slide-over panel — UI Spec §3 | Frontend | — |
| 2.9 | Build Dashboard page: stat cards + top projects table — UI Spec §2.1 | Frontend | — |
| 2.10 | Virtualized table for 500+ projects — NFR-003 | Frontend | — |

**Definition of Done:**
- Dashboard shows: total projects, total storage, potential savings, inactive count
- Projects page: searchable, filterable by type/score, sortable
- Project detail shows size breakdown, env list, git status
- Size numbers match filesystem reality (verified against `du` or Explorer)

---

## Sprint 3 — Smart Cleanup (→ v0.4)
**Duration:** ~2 weeks
**Roadmap:** v0.4 — Smart Cleanup
**Goal:** Activity-aware recommendations, confirmation-token-gated deletes, cleanup audit log.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 3.1 | Implement signal gathering: git recency, mtime, env freshness, build recency | Backend/Analyzer | — |
| 3.2 | Implement IDE recent-files provider (VS Code, JetBrains) — Design §5 | Backend/Analyzer | — |
| 3.3 | Implement score computation (weighted decay, renormalization) — Design §4, FR-017/FR-018 | Backend/Analyzer | — |
| 3.4 | Implement recommendation generator — FR-019, FR-020 | Backend/Analyzer | — |
| 3.5 | Implement confirmation token system — FR-022, NFR-017 | Backend/Token | — |
| 3.6 | Implement `get_recommendations` command | Backend/Commands | — |
| 3.7 | Implement `create_confirmation_token` command | Backend/Commands | — |
| 3.8 | Implement `execute_cleanup` command (with filesystem state validation) | Backend/Commands | — |
| 3.9 | Implement `cleanup_history` logging — FR-023 | Backend/Cleanup | — |
| 3.10 | Build Cleanup page: recommendation table, batch select, confirm dialog — UI Spec §2.4 | Frontend | — |
| 3.11 | Build star score component — Design System §8 | Frontend | — |
| 3.12 | Stale token handling: re-scan + re-prompt flow — FR-022 | Both | — |
| 3.13 | Safety testing: deliberate stale-token scenarios, permission-edge cases | QA | — |

**Definition of Done:**
- Recommendations generated for projects scoring ≤ 2 stars
- Every delete requires per-item confirmation dialog with exact paths + sizes (NFR-012)
- Stale token (filesystem changed since recommendation) → rejected, user re-prompted
- Every delete logged to `cleanup_history`
- Manual `npm install` after deleting `node_modules` reproduces original environment

---

## Sprint 4 — Archive (→ v0.5)
**Duration:** ~1.5 weeks
**Roadmap:** v0.5 — Archive
**Goal:** Compress project (excluding env folders), snapshot manifests, move to archive storage.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 4.1 | Implement manifest/lockfile snapshotting — FR-024 | Backend/Archive | — |
| 4.2 | Implement zstd compression of source tree (excluding env folders) — FR-025 | Backend/Archive | — |
| 4.3 | Implement archive move + project removal from active view — FR-026 | Backend/Archive | — |
| 4.4 | Implement `create_archive` command with confirmation token | Backend/Commands | — |
| 4.5 | Implement `get_archives` command | Backend/Commands | — |
| 4.6 | Write `_codevault_meta.json` sidecar inside archive — NFR-011 | Backend/Archive | — |
| 4.7 | Implement archive progress events (`archive:progress`) | Backend/Commands | — |
| 4.8 | Build Archive page: archived projects table — UI Spec §2.5 | Frontend | — |
| 4.9 | Safe ordering verification: snapshot confirmed ON DISK before env delete — Design §6 | QA | — |
| 4.10 | Compression benchmark: 2GB source tree < 30s — NFR-004 | QA | — |

**Definition of Done:**
- Archive produces single `.zst` file + `_codevault_meta.json` sidecar
- Manifest/lockfiles are snapshot BEFORE environment deletion (Design §6 safe ordering)
- Archived projects disappear from Projects page, appear in Archive page
- Compression of 2GB source tree completes in < 30s (NFR-004)

---

## Sprint 5 — Restore (→ v0.6)
**Duration:** ~1.5 weeks
**Roadmap:** v0.6 — Restore
**Goal:** Decompress archive, run install command, report 3-state outcome.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 5.1 | Implement zstd decompression to user-chosen path — FR-028 | Backend/Archive | — |
| 5.2 | Implement install command execution per project type — FR-029 | Backend/Archive | — |
| 5.3 | Implement 3-state outcome reporting (Success/Partial/Failed) — FR-030 | Backend/Archive | — |
| 5.4 | Guarantee: failed restore does NOT modify/delete archive — FR-031 | Backend/Archive | — |
| 5.5 | Implement `restore_project` command | Backend/Commands | — |
| 5.6 | Implement restore progress events (`restore:progress`, `restore:complete`) | Backend/Commands | — |
| 5.7 | Build restore flow in Archive page: destination picker, progress, outcome dialog — UI Spec §2.5 | Frontend | — |
| 5.8 | Restore failure testing: unreachable registry, deprecated package, wrong OS — Design §7 | QA | — |

**Definition of Done:**
- Restore decompresses to chosen path, runs `npm install` / `pip install` / etc.
- Three distinct outcomes reported (not boolean)
- Failed restore leaves archive file intact — verified by deliberate failure test
- `restore_history` records every attempt with outcome + warnings

---

## Sprint 6 — Dashboard Polish & Storage Page (→ v0.7 prep)
**Duration:** ~1 week
**Goal:** Finalize all pages, polish UI, complete Storage visualization, integrate all features.

| # | Task | Layer | Trello Card |
|---|------|-------|-------------|
| 6.1 | Build Storage page: treemap or sorted bar chart — UI Spec §2.3 | Frontend | — |
| 6.2 | Build Settings page: scan roots, archive path, thread count — UI Spec §2.6 | Frontend | — |
| 6.3 | Empty states for all pages — UI Spec §4 | Frontend | — |
| 6.4 | Loading states (skeleton shimmers) — UI Spec §6 | Frontend | — |
| 6.5 | Error handling: toast notifications for all command failures | Frontend | — |
| 6.6 | Keyboard shortcuts — UI Spec §7 | Frontend | — |
| 6.7 | Onboarding flow (first-run scan prompt) — UI Spec §6 | Frontend | — |
| 6.8 | Status bar: scan status, last scan time, potential savings | Frontend | — |
| 6.9 | Sidebar collapse behavior at 1024px — Design System §4 | Frontend | — |
| 6.10 | Full end-to-end walkthrough: scan → explore → analyze → clean → archive → restore | QA | — |

**Definition of Done:**
- All 6 pages functional and visually consistent with Design System
- Empty states, loading states, error states all handled
- Onboarding guides new user from first scan to first cleanup
- Keyboard navigation works

---

## Sprint Summary

| Sprint | Duration | Version | Deliverable |
|---|---|---|---|
| 0 | 3 days | — | Project scaffold, CI, DB |
| 1 | 2 weeks | v0.1 | Workspace Scanner |
| 2 | 2 weeks | v0.2+v0.3 | Storage Analyzer + Project Explorer |
| 3 | 2 weeks | v0.4 | Smart Cleanup |
| 4 | 1.5 weeks | v0.5 | Archive |
| 5 | 1.5 weeks | v0.6 | Restore |
| 6 | 1 week | — | Dashboard Polish |
| **Total** | **~10.5 weeks** | | **Full MVP** |

---

## Dependency Chain

```
Sprint 0 ──► Sprint 1 ──► Sprint 2 ──► Sprint 3 ──► Sprint 4 ──► Sprint 5
                  │                            │
                  │                            ▼
                  │                      Sprint 6 (can start
                  │                      after Sprint 3 completes)
                  └──► Sprint 2 (needs scan data)
```

Key constraint: Sprint 3 (Cleanup) cannot start until Sprint 2 (Analyzer) is done — you can't recommend cleanup on data you haven't measured. Sprint 4 (Archive) depends on Sprint 3's delete logic. Sprint 5 (Restore) depends on Sprint 4's archives existing.

Sprint 6 (Polish) can begin any time after Sprint 3, running in parallel with Sprints 4–5 for frontend-only tasks.
