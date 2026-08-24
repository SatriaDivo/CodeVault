# CodeVault — Technical Design Document

Author: Satria Divo Praditya
Companion to: CodeVault PRD v1.1

This document covers *how* CodeVault is built, not what it does — the PRD already covers that. If you're implementing a feature, the reasoning behind a decision here should tell you what you're allowed to change and what you'll break if you do.

---

## 1. Why Rust for the core, and where the line is

The scanner has to walk potentially hundreds of thousands of files across a whole drive, stat each one, and do it without freezing the UI or eating all the RAM. That rules out doing this in the JS layer — even with worker threads, we'd be paying V8's overhead per file stat at a scale where it adds up to real seconds.

So the split is:

- **Rust core** owns anything that touches the filesystem directly: walking directories, reading manifests, computing sizes, compressing archives. This is the part that has to be fast and correct.
- **React frontend** owns presentation and user decisions. It never touches the filesystem itself — it asks the core for data and asks the core to perform actions, and waits for a result.

The boundary is a Tauri IPC command layer. Every filesystem mutation (delete, archive, restore) goes through a command that requires an explicit user-confirmed action id — there's no path in the frontend code that can delete a folder without a matching backend-side authorization token generated at the time the recommendation was shown. This matters more than it sounds: a stale UI state showing a "5.8GB inactive" project from ten minutes ago should not be able to trigger a delete on whatever now lives at that path.

### 1.1 Architectural Trade-off Analysis: Why Tauri v2 (Rust + React)?

| Framework / Language | Pros | Cons / Deal-breakers for CodeVault | Decision |
|---|---|---|---|
| **Tauri v2 (Rust + React)** | Zero-overhead native filesystem access, fearless multithreading (`rayon`/`jwalk`), compile-time memory safety for destructive actions, tiny binary (~15MB), rich web UI ecosystem (TanStack table/virtual, Lucide, Tailwind). | Requires knowledge of both Rust and Web stacks. | **Selected (Ideal fit)** |
| **Pure C / C++** | Raw speed, zero runtime overhead. | High risk of undefined behavior / buffer overflows on path manipulation (dangerous for a file deletion tool); manual multithreading prone to deadlocks; UI building (Win32/Qt) is bulky and slow to develop. | Rejected |
| **Flutter Desktop (Dart)** | Single-language stack, 60+ FPS custom canvas rendering. | Dart isolate concurrency adds serialization overhead when streaming metadata for 100k+ files; desktop virtualized table and OS integration ecosystem is less mature than React/Web. | Rejected |
| **Electron (Node.js + Chromium)** | Mature ecosystem, easy cross-platform build. | Heavy memory consumption (200MB+ RAM idle), bloated binary size (>120MB installer), slower filesystem stat throughput compared to compiled Rust. | Rejected |

## 2. Scan pipeline

A naive recursive walk of a drive is slow mostly because of two things: metadata syscalls (stat) and directory entries that are themselves huge (`node_modules` trees can have 30k+ files). CodeVault's scanner is built around avoiding unnecessary work in both.

```
Root paths (C:\, D:\, custom)
    │
    ▼
Directory walker (parallel, jwalk/rayon)
    │  — one thread pool entry per top-level directory
    │  — skip well-known "never descend into further" folders once detected
    ▼
Manifest detector
    │  — checks for package.json, Cargo.toml, pyproject.toml, etc.
    │  — first manifest hit = project root, stop climbing deeper for *type* detection
    ▼
Environment folder matcher
    │  — node_modules, .venv, target, .gradle, __pycache__, dist, build
    │  — once matched, switch to size-only aggregation (don't enumerate file-by-file
    │    metadata beyond what's needed for total size)
    ▼
Size aggregator → SQLite write (batched, not per-file)
```

The key optimization: once the walker identifies a directory as a known environment folder (say, `node_modules`), it doesn't need per-file project-type detection anymore — it just needs total bytes. That's a much cheaper walk (can use OS-level directory size APIs where available, e.g. `du`-style traversal without holding file handles open).

Scans are incremental after the first pass. CodeVault stores a `last_scanned_at` and a content hash of the top-level manifest file per project. On subsequent scans, if the manifest hasn't changed and mtimes on the project root haven't moved, we trust the cached size rather than re-walking. Full re-scan is a user-triggered action, not something that happens silently on every app launch — nobody wants their laptop fans spinning up because they opened a cleanup tool.

## 3. Data model

See **`05_Database_Design.md`** for the complete schema (10 tables, indexes, constraints, migration strategy).

The core principle: SQLite, single file, stored in the app's local data directory (`%APPDATA%/com.codevault.app/codevault.db` on Windows). WAL mode enabled to allow concurrent reads during scan writes.

Why one project can have many environment rows instead of a single `env_size` column (in the `environments` table): a monorepo can have a root `node_modules` *and* per-package `node_modules`, or a Python project with both `.venv` and a stray `venv/` someone forgot to delete. We want to be able to tell the user "you actually have 3 separate node_modules trees in this repo" rather than a flattened number.

## 4. Smart Project Score — actual formula, not just the star description

The PRD lists six signals. In practice we don't want a black box — a user needs to be able to click on a score and see *why* it's a two-star project, or they'll stop trusting the recommendation the first time it's wrong.

Score is a weighted sum, normalized to 0–100, then bucketed into the five-star scale:

| Signal | Weight | Decay |
|---|---|---|
| Days since last git commit | 30% | exponential, half-life 60 days |
| Days since last modified (any file) | 20% | exponential, half-life 45 days |
| Days since last opened (IDE recent-files) | 25% | exponential, half-life 30 days |
| Dependency/environment last updated | 15% | linear over 180 days |
| Build/test run recency (if detectable) | 10% | exponential, half-life 30 days |

Exponential decay rather than a hard cutoff is deliberate — a project untouched for 45 days shouldn't fall off a cliff from "active" to "dead" the way a threshold-based system would. It should visibly and gradually earn its way down the scale, so a user glancing at score history understands the trend instead of being surprised by a sudden reclassification.

Any signal that's simply unavailable (e.g., we can't get IDE recent-files on a given OS/IDE combo) is dropped from the weighted sum and the remaining weights are renormalized — we don't silently treat "unknown" as "zero recency," which would unfairly tank scores for perfectly active projects.

## 5. The IDE recent-files signal is the fragile one — treat it as best-effort

This is worth calling out explicitly because it's the piece most likely to break silently. "Last opened" isn't something the filesystem tracks — we're inferring it from IDE-specific state:

- VS Code: `storage.json` / workspace state under the user's config dir
- JetBrains IDEs: `.RecentProjects.xml` per product
- Others: not supported in MVP, and the score formula should degrade gracefully (see §4) rather than assume zero signal

This data format is not documented or stable — it's an implementation detail of the IDE that can change between versions. The design decision here is: **treat every IDE integration as optional and versioned, wrapped in a trait/interface (`RecentFilesProvider`) so that when VS Code changes its storage format, one implementation breaks instead of the whole scoring pipeline.** Also: parse defensively, and if parsing fails, log and fall back rather than panic — this runs in a background scan, and a user should never see a crash because their VS Code version bumped its internal schema.

## 6. Archive is a move, not a delete-and-forget

The archive workflow in the PRD (`Delete Environment → Compress → Move → Archive`) hides an important guarantee: **archiving must be reversible even if the environment is destroyed**, because the whole point is restoring the ability to work in that project later.

What actually gets preserved:

1. Manifest files (`package.json`, `Cargo.toml`, lockfiles, etc.) — copied into the archive *before* environment deletion, not reconstructed after.
2. A snapshot of the environment's dependency versions where lockfiles exist (so restore is deterministic, not "whatever's latest today").
3. The project source itself, compressed (zstd, not zip — meaningfully faster and smaller for source-heavy trees, and Rust has solid native support via `zstd` crate).

The order matters: environment deletion happens **after** the manifest/lockfile snapshot is confirmed written to disk, not before. If we deleted first and the snapshot step failed, the user loses both the environment and the ability to restore it cleanly. Slower but safer ordering, and disk space savings from the delete step are a few seconds later than they could be — that trade is obviously worth it.

## 7. Restore isn't guaranteed to succeed, and the UI needs to say so

`npm install` / `pip install` / `cargo build` / `flutter pub get` are the restore actions from the PRD, but any of these can fail — a `package.json` referencing a private registry that's no longer reachable, a Python package that dropped support for the interpreter version originally used, and so on.

Restore is modeled as a job with three terminal states, not a boolean:

- **Success** — environment rebuilt, ready to open.
- **Partial** — process completed but with warnings (e.g., npm audit warnings, deprecated package notices) — still usable, but shown to the user rather than hidden.
- **Failed** — command exited non-zero. The archived source itself is *never* deleted or altered by a failed restore attempt; a failed restore should leave the user exactly where they'd be if they'd tried the command manually in a fresh clone.

This is the same principle as §6: destructive operations only happen after the safer operation is confirmed to have worked, never before.

## 8. What we're explicitly not solving for in MVP

Worth writing down so it's a decision, not an omission:

- **Cross-machine consistency.** If a project's environment is restored on a different machine than it was archived on, we don't attempt to resolve OS-specific native deps (e.g., a Python package with compiled C extensions). Restore assumes same machine/same OS for MVP.
- **Partial project detection inside monorepos beyond one level.** A pnpm workspace with 40 packages will be treated as one project with many environment folders (see §3), not 40 separately-scored projects. That's a v2 problem once we have real usage data to know if users actually want per-package granularity or if it's noise.
- **Git submodules and worktrees.** Detected as present, not specially handled — a submodule's own manifest isn't separately scored.

These aren't things we forgot; they're things that add real complexity for a use case we don't have evidence users need yet, so they're deferred until we have that evidence rather than built speculatively.
