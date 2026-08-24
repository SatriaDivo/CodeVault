# CodeVault — Software Requirement Specification (SRS)

Author: Satria Divo Praditya
Companion to: PRD v1.1, Technical Design Document, Product Roadmap

The PRD says *what* CodeVault does and *why*. The SRS says exactly what "done" means for each capability, in terms specific enough that a QA pass can be pass/fail rather than a judgment call. Every FR below should be testable — if you can't write a test case for it as written, it's not specific enough yet.

Requirement IDs are stable once assigned. If a requirement changes meaningfully, it gets a new ID and the old one is marked deprecated — don't silently redefine FR-004 six months from now, since anything referencing it (test cases, bug reports, roadmap items) would go stale without anyone noticing.

---

## 1. Functional Requirements

### 1.1 Scanning

**FR-001** — System shall scan a user-specified root path (drive letter or custom folder) and enumerate all directories reachable from it, subject to OS permission boundaries.
*Not covered:* paths the OS denies read access to (e.g. system-protected folders) — these are skipped and logged, not treated as scan failures.

**FR-002** — System shall detect a directory as a Node.js project root if it contains a `package.json` file at that directory level.

**FR-003** — System shall detect a directory as a Python project root if it contains any of: `requirements.txt`, `pyproject.toml`, `Pipfile`, or `setup.py` at that directory level.

**FR-004** — System shall detect a directory as a Rust project root if it contains a `Cargo.toml` file at that directory level.

**FR-005** — System shall detect a directory as a Java project root if it contains `pom.xml` (Maven) or `build.gradle` / `build.gradle.kts` (Gradle) at that directory level.

**FR-006** — System shall detect a directory as a Flutter project root if it contains a `pubspec.yaml` file at that directory level.

**FR-007** — System shall detect a directory as a Go project root if it contains a `go.mod` file at that directory level.

**FR-008** — System shall detect a directory as a .NET project root if it contains one or more `*.sln` or `*.csproj` files at that directory level.

**FR-009** — System shall detect the presence of a Git repository by checking for a `.git` directory, independent of project-type detection (a folder can be both, e.g. a Node project that is also a git repo).

**FR-010** — When a directory matches more than one manifest type (e.g. a monorepo root with both `package.json` and `Cargo.toml`), system shall record all matching types against that single project entry rather than creating duplicate entries or arbitrarily picking one.

**FR-011** — System shall not descend into a detected environment folder (see FR-012) for the purpose of further project-type detection — a `node_modules/some-package/package.json` shall not be registered as a separate project.

### 1.2 Environment & Storage Detection

**FR-012** — System shall detect the following folder names as environment/cache folders when found inside a registered project: `node_modules`, `.venv`, `venv`, `env`, `__pycache__`, `dist`, `build`, `target`, `.gradle`, `.cache`, `.pub-cache`.

**FR-013** — System shall compute the total on-disk size (bytes) of each detected environment folder independently.

**FR-014** — System shall compute a project's total size as the sum of all files under its root, and separately report the portion attributable to detected environment folders vs. everything else (source, assets, data).

**FR-015** — System shall support incremental re-scans: if a project's manifest file content hash and root directory mtime are unchanged since the last scan, system may reuse the previously computed size rather than re-walking the directory tree.

**FR-016** — System shall allow the user to trigger a full re-scan that bypasses the incremental cache described in FR-015.

### 1.3 Scoring & Recommendation

**FR-017** — System shall compute a Smart Project Score (0–100, mapped to a 1–5 star scale) for every registered project, using the weighted signal model defined in the Technical Design Document §4.

**FR-018** — If any individual scoring signal is unavailable for a given project (e.g. no git history, no IDE recent-files data on that OS), system shall exclude that signal and renormalize remaining weights, rather than treating the missing signal as zero.

**FR-019** — System shall generate a cleanup recommendation for any project scoring in the bottom two star tiers (Inactive, Archive Candidate), including the specific folder(s) recommended for action and the potential space savings in bytes.

**FR-020** — System shall NOT generate a deletion recommendation for any environment folder if doing so is not reversible via a standard install command (i.e., only folders with a corresponding manifest/lockfile that can regenerate them are eligible for cleanup recommendations).

### 1.4 Cleanup

**FR-021** — System shall require an explicit, per-item user confirmation before deleting any file or folder. No batch "clean all" action shall exist without itemized confirmation of what is included.

**FR-022** — System shall generate a confirmation token at the time a recommendation is displayed, and shall validate that token against the current filesystem state before executing a delete — a delete request referencing stale/changed data shall be rejected and the user re-prompted with current data.

**FR-023** — System shall log every executed delete action (path, size freed, timestamp) to a local, user-viewable history.

### 1.5 Archive

**FR-024** — System shall, upon user-initiated archive of a project, copy all manifest and lockfile files to the archive payload before any deletion of the project's environment folders occurs.

**FR-025** — System shall compress the project's remaining source tree (post-environment-deletion) into a single archive file using zstd compression.

**FR-026** — System shall move the resulting archive file to a user-configured archive storage location and remove the original project directory from the active workspace view.

**FR-027** — System shall record an archive entry linking the original project path, the archive file location, and the manifest snapshot, to support later restore.

### 1.6 Restore

**FR-028** — System shall, upon user-initiated restore, decompress the archived project to a user-chosen destination path.

**FR-029** — System shall execute the appropriate environment install command based on detected project type (`npm install` / `pip install -r requirements.txt` / `cargo build` / `flutter pub get`, etc.).

**FR-030** — System shall report restore outcome as one of exactly three states: Success, Partial (completed with warnings), or Failed — never a binary success/failure.

**FR-031** — A Failed restore outcome shall not modify or delete the archived source archive file — the archive must remain restorable via retry or manual extraction.

### 1.7 Dashboard & UI

**FR-032** — System shall display, at minimum: total projects scanned, total storage consumed by scanned projects, total potential savings identified, count of inactive projects, count of archive-candidate projects.

**FR-033** — System shall provide a filterable/searchable project list (by name, language/type, and score tier).

**FR-034** — System shall provide a per-project detail view showing size breakdown, score, score contributing factors, and recommendation (if any).

---

## 2. Non-Functional Requirements

### 2.1 Performance

| Requirement ID | Metric | Target |
|---|---|---|
| NFR-001 | Scan throughput | Scan 1,000,000 files in under 60 seconds on a typical NVMe SSD (reference: consumer-grade NVMe, not network storage) |
| NFR-002 | Incremental re-scan | An unchanged workspace of 500 projects re-scans in under 5 seconds |
| NFR-003 | UI responsiveness during scan | Application UI remains interactive (no frozen frame) throughout a full scan |
| NFR-004 | Archive compression | Compress a 2 GB source tree (excluding environment folders) in under 30 seconds |

### 2.2 Resource Usage

| Requirement ID | Metric | Target |
|---|---|---|
| NFR-005 | Memory (idle) | Under 150 MB resident memory when idle, no scan running |
| NFR-006 | Memory (active scan) | Under 500 MB resident memory during an active full-drive scan |
| NFR-007 | CPU (active scan) | Under 20% average CPU utilization on a 4-core reference machine during scan (may burst higher briefly, but sustained average must stay under target) |
| NFR-008 | CPU (idle) | Under 1% CPU utilization when idle |

### 2.3 Reliability

**NFR-009** — A scan interrupted by application crash or forced quit shall not corrupt the SQLite database; on next launch, the app shall detect an incomplete scan and resume or restart it rather than presenting corrupted/partial data as if it were complete.

**NFR-010** — No delete, archive, or restore operation shall be a single non-atomic step where partial completion leaves the filesystem in an ambiguous state (see Design §6–7 for the specific ordering guarantees this implies).

**NFR-011** — The application shall not lose archive records even if the SQLite database is rebuilt from scratch — archive metadata (manifest snapshot, original path) is also written as a sidecar file within the archive itself, not solely in the database.

### 2.4 Usability

**NFR-012** — Any action that deletes data shall present the total size to be freed and the exact list of affected paths before requiring confirmation — no delete confirmation dialog may say only "Are you sure?" without specifics.

**NFR-013** — Score explanations (Design §4) shall be visible from the project detail view within two clicks/taps of the dashboard.

### 2.5 Compatibility

**NFR-014** — MVP shall run on Windows 10 and Windows 11 (x64). macOS and Linux support are post-MVP per the Roadmap and PRD.

**NFR-015** — IDE recent-files detection (Design §5) shall be implemented as an isolated, versioned provider per IDE, such that failure to parse one IDE's data format does not affect scanning, scoring for other signals, or application stability.

### 2.6 Security & Privacy

**NFR-016** — If an AI recommendation provider (OpenAI/Anthropic/local LLM) is configured, the system shall send only project metadata (name, type, size, score signals) to the external provider — never raw source code content — unless the user explicitly opts into a separate, clearly-labeled "send source" mode.

**NFR-017** — All destructive-action confirmation tokens (FR-022) shall be single-use and expire after a fixed short window (e.g. 5 minutes) to prevent a stale UI state from executing an unintended delete.

---

## 3. Traceability Notes

Every FR above maps back to a PRD feature section and forward to a Roadmap version — this isn't a coincidence, it's how the SRS should be read: PRD tells you which version a requirement belongs to, Roadmap tells you when it's expected to exist, SRS tells you how to verify it actually does. If a new requirement doesn't fit cleanly into an existing PRD feature or Roadmap version, that's usually a sign scope is drifting and worth flagging before implementation, not after.
