# Phase 9 — Dependency & Supply-Chain Audit

**Project:** CodeVault (`D:\Belajar\Projek\CodeVault`)
**Scope:** `src-tauri/Cargo.lock`, `package-lock.json`
**Tools:** `cargo audit 0.22.2` (RustSec DB rev, 1239 advisories loaded), `npm audit` (lockfile v3)
**Posture:** Report only. No upgrades. No code modified. CVSS not used to inflate severity.

---

## 1. Tool Results

### npm audit
```
found 0 vulnerabilities
```
Exit 0. Clean.

### cargo audit
```
Scanning Cargo.lock for vulnerabilities (507 crate dependencies)
warning: 17 allowed warnings found
```
**Zero vulnerabilities.** All 17 findings are advisory warnings (unmaintained/unsound), not exploitable CVEs.

---

## 2. Versions Inspected (Cargo.lock + package-lock.json)

| Package | Version | Source location |
|---|---|---|
| tauri | 2.11.5 | `Cargo.lock:3643` |
| @tauri-apps/api | 2.11.1 | `package-lock.json` |
| @tauri-apps/plugin-opener | 2.5.4 | `package-lock.json` |
| rusqlite | 0.32.1 | `Cargo.lock:3052` (uses libsqlite3-sys 0.30.1) |
| jwalk | 0.8.1 | `Cargo.lock:2053` |
| sha2 | 0.10.9 | `Cargo.lock:3354` |
| ulid | 1.2.1 | `Cargo.lock:4329` |
| chrono | 0.4.45 | `Cargo.lock:472` |
| zstd | 0.13.3 | `Cargo.lock:5332` |
| tar | 0.4.46 | `Cargo.lock:3626` |
| react / react-dom | 18.3.1 | `package-lock.json` |
| vite | 6.4.3 | `package-lock.json` |

**Note:** jwalk is declared in `Cargo.toml` but the production code uses `walkdir` for the archiver walk (`src-tauri/src/engines/archive/archiver.rs:169`). jwalk remains as a transitive carry with **no live callsite in app code** — dead but kept by Cargo.lock.

---

## 3. Findings — Cargo (17 advisory warnings, 0 CVEs)

### 3.1 Unmaintained (all transitive, GTK3 / Tauri WebKitGTK path on Linux)

| Crate | Version | Advisory | Date |
|---|---|---|---|
| atk | 0.18.2 | RUSTSEC-2024-0413 | 2024-03-04 |
| atk-sys | 0.18.2 | RUSTSEC-2024-0416 | 2024-03-04 |
| gdk | 0.18.2 | RUSTSEC-2024-0412 | 2024-03-04 |
| gdk-sys | 0.18.2 | RUSTSEC-2024-0418 | 2024-03-04 |
| gdkwayland-sys | 0.18.2 | RUSTSEC-2024-0411 | 2024-03-04 |
| gdkx11 | 0.18.2 | RUSTSEC-2024-0417 | 2024-03-04 |
| gdkx11-sys | 0.18.2 | RUSTSEC-2024-0414 | 2024-03-04 |
| gtk | 0.18.2 | RUSTSEC-2024-0415 | 2024-03-04 |
| gtk-sys | 0.18.2 | RUSTSEC-2024-0420 | 2024-03-04 |
| gtk3-macros | 0.18.2 | RUSTSEC-2024-0419 | 2024-03-04 |

**Reachability:** Reachable on **Linux** only (Tauri uses WebKitGTK on Linux; on Windows/macOS these crates are not linked into the final binary).
**Exploitability:** None documented. No CVE attached. "Unmaintained" is a maintenance signal, not a vulnerability.
**Production relevance:** Low. Blocked behind Tauri upstream migration to GTK4-based `wry` — not actionable by this project. Same set is suppressed upstream by Tauri's own `cargo audit` run on 2.11.5.

### 3.2 Unmaintained (transitive)

| Crate | Version | Advisory | Date |
|---|---|---|---|
| proc-macro-error | 1.0.4 | RUSTSEC-2024-0370 | 2024-09-01 |
| unic-char-property | 0.9.0 | RUSTSEC-2025-0081 | 2025-10-18 |
| unic-char-range | 0.9.0 | RUSTSEC-2025-0075 | 2025-10-18 |
| unic-common | 0.9.0 | RUSTSEC-2025-0080 | 2025-10-18 |
| unic-ucd-ident | 0.9.0 | RUSTSEC-2025-0100 | 2025-10-18 |
| unic-ucd-version | 0.9.0 | RUSTSEC-2025-0098 | 2025-10-18 |

**Reachability:** `proc-macro-error` is build-time only (procedural macro). `unic-*` are pulled in by `tauri` for Unicode handling.
**Exploitability:** None. No CVE.
**Production relevance:** Low. `unic-*` family was forked by `unicode-ident` upstream — migration is Tauri's responsibility, not ours.

### 3.3 Unsoundness (transitive)

| Crate | Version | Advisory | Date |
|---|---|---|---|
| glib | 0.18.5 | RUSTSEC-2024-0429 | 2024-03-30 |

Title: *Unsoundness in `Iterator` and `DoubleEndedIterator` impls for `glib::VariantStrIter`*.

**Reachability:** Linux-only via GTK3 stack (same gate as 3.1). VariantStrIter only triggers when iterating over GLib Variant strings.
**Exploitability:** CodeVault does not use `glib::Variant` directly. Unsoundness in safe-API iter impls, but trigger requires iterating a Variant constructed with malformed data. Tauri upstream use is bounded.
**Production relevance:** Low — no CVE, no active exploit, no live callsite in CodeVault code.

### 3.4 Notable absences (CVEs that do NOT apply)

Verified these advisories do **not** match versions in the lockfile:

- **RUSTSEC-2021-0128** (rusqlite closure lifetimes, <0.26.2) — Fixed long ago; 0.32.1 is clean.
- **RUSTSEC-2022-0090** (libsqlite3-sys via SQLite CVE-2022-35737, <0.25.1) — Bundled SQLite in libsqlite3-sys 0.30.1 is far newer.
- **RUSTSEC-2020-0159** (chrono localtime_r segfault, <0.4.20) — 0.4.45 is patched.
- **RUSTSEC-2021-0080** (tar links in archive, <0.4.36) — 0.4.46 is patched.
- **RUSTSEC-2026-0067** (tar unpack_in symlink chmod, <0.4.45) — 0.4.46 is patched.
- **RUSTSEC-2026-0068** (tar PAX size headers, <0.4.45) — 0.4.46 is patched.
- **CVE-2026-70622 / GHSA-c2qp-v5vm-7vxf** (tar `append_dir_all` symlink escape, 0.4.11–0.4.46) — **AFFECTS THIS VERSION.** See §3.5.

### 3.5 CVE-2026-70622 — tar `Builder::append_dir_all` symlink escape

**Affects:** `tar` 0.4.11 through 0.4.46. **This lockfile pins 0.4.46 — in range.**
**CVSS 7.1 (High)** per OSV/NVD, but CVSS is informational; reachability matters more here.

**Trigger:** `Builder::append_dir_all()` follows symlinks in attacker-controlled directory tree and archives files *outside* the intended source root.

**Codevault callsite check:**
- `archiver.rs:158` — uses `tar::Builder::new(Vec::new())` followed by manual `append(...)` for metadata + `append_path_with_name(...)` for files (line 194).
- `archiver.rs:169` — the actual directory traversal uses **`walkdir::WalkDir` with `.follow_links(false)`** (line 170) and explicitly filters out symlinks via `filter_entry` (lines 173–176: `if e.file_type().is_symlink() { return false; }`).
- **`Builder::append_dir_all` is never called in CodeVault source.** Grep confirms zero callsites.

**Reachability:** **Not reachable in current code path.** The vulnerable function is never invoked. The directory walk that feeds the builder skips symlinks at the walk layer.
**Exploitability:** **None** given current code. The walker's `.follow_links(false)` + symlink filter eliminates the precondition before any tar API sees the paths.
**Production relevance:** Low for CodeVault. The advisory's precondition ("privileged process archives an untrusted directory") also requires `append_dir_all`, which CodeVault does not use.

**However:** This is a **latent risk**. A future contributor calling `append_dir_all` would re-introduce exposure without code review surfacing the CVE. Recommend documenting in `CONTRIBUTING.md` or a code comment near `archiver.rs:158`.

---

## 4. Findings — npm (0 vulnerabilities)

`npm audit --audit-level=high` returns **0 vulnerabilities**.

Inspected pinned versions:
- **react 18.3.1** — Current stable. No CVE in React 18 series for 18.3.1.
- **react-dom 18.3.1** — Same.
- **vite 6.4.3** — Latest 6.x at lock time. **No known CVE.**
  - Historical: `vite` dev-server middlewares had GHSA-x574-m823-4x7w (May 2024, path traversal) — fixed in 5.0.12+. 6.4.3 is well past it.
  - Vite CVE-2025-30208 / CVE-2025-31125 (fs.allow / server.options) — fixed in 6.2.7, 6.3.6. **6.4.3 is patched.**
- **@tauri-apps/api 2.11.1** — Matches Tauri runtime 2.11.5. No CVE.
- **@tauri-apps/plugin-opener 2.5.4** — No CVE.

---

## 5. Reachability Matrix — All 10 inspected packages

| Package | Used in code? | Vulnerable code reachable? | Severity |
|---|---|---|---|
| **tauri 2.11.5** | Yes (runtime) | N/A — no CVE | — |
| **rusqlite 0.32.1** | Yes (`db/`, `engines/`) | No (patched) | — |
| **jwalk 0.8.1** | **No** (declared in Cargo.toml; archiver uses walkdir) | Not in binary | Unmaintained (per docs.rs banner); no security CVE |
| **sha2 0.10.9** | Yes (hashing) | No (no advisory for this version) | — |
| **ulid 1.2.1** | Yes (IDs) | No (no advisory) | — |
| **chrono 0.4.45** | Yes (timestamps) | No (patched past RUSTSEC-2020-0159) | — |
| **zstd 0.13.3** | Yes (archive compression) | No (no advisory) | — |
| **tar 0.4.46** | Yes (archiver + restorer) | **Yes for `append_dir_all`** (CVE-2026-70622) — but **CodeVault does not call that function** | Low (latent only) |
| **react 18.3.1** | Yes (UI) | No (no CVE) | — |
| **vite 6.4.3** | DevDep only | N/A in production runtime | — |

---

## 6. Unmaintained Packages (informational, not exploit)

- **jwalk 0.8.1** — docs.rs banner: *"This crate is no longer maintained or supported. Use `dua-core` instead."* Unmaintained as of jwalk 0.9.0. **CodeVault does not call jwalk**; the banner's replacement (`dua-core`) is unrelated to walk-only use cases. Removal from `Cargo.toml` is the correct fix; not a security issue. [Source: `docs.rs/crate/jwalk/latest`]

- GTK3 stack (atk/gdk/gtk) — see §3.1.

---

## 7. Exploitability Assessment (Summary)

**No live, exploitable vulnerability found in either lockfile.**

One latent risk identified:
- **CVE-2026-70622 (tar `append_dir_all`)** — affects pinned version 0.4.46, but CodeVault never calls the vulnerable function. Reachability = zero today. CVSS 7.1 is **not** used to inflate severity here; classified Low.

All 17 cargo-audit warnings are advisory-only (unmaintained/unsound), not vulnerabilities. All are transitive (Tauri/Linux-GTK3 path), and all are suppressed upstream by Tauri's own audit run on 2.11.5.

`npm audit` returns zero vulnerabilities.

---

## 8. Recommendations (Advisory, Not Applied)

These are **observations**, not changes. The task forbids upgrades and modifications.

1. **Document the `append_dir_all` exclusion** in `archiver.rs:158` with a code comment citing CVE-2026-70622, so future contributors don't accidentally re-enable the path.
2. **Remove `jwalk` from `Cargo.toml`** — unused. Keeps the dependency tree clean. (Not a security action.)
3. **Track GTK3 EOL upstream** — when Tauri migrates to GTK4-wry, the 10 gtk-rs unmaintained warnings will clear automatically. No project action available today.
4. **Re-run audits on dependency bumps** — current state is clean; preserve that posture on next update.

---

## 9. Files Inspected (Read-Only)

- `D:\Belajar\Projek\CodeVault\src-tauri\Cargo.lock` (5397 lines)
- `D:\Belajar\Projek\CodeVault\package-lock.json` (3192 lines)
- `D:\Belajar\Projek\CodeVault\src-tauri\src\engines\archive\archiver.rs` (lines 1–229 read for tar-usage evidence)
- `D:\Belajar\Projek\CodeVault\src-tauri\src\engines\archive\restorer.rs` (lines 1–179 read)

**No files modified.** Audit run was non-destructive (`cargo audit`, `npm audit`).

---

## 10. Methodology Note

- Cargo audit DB: 1239 advisories loaded from `https://github.com/RustSec/advisory-db` (live fetch during this run).
- npm audit: lockfileVersion 3, scoped to `codevault` production tree. DevDependencies included.
- CVE/version cross-check performed against RustSec advisory pages directly (RUSTSEC-2021-0128, RUSTSEC-2020-0159, RUSTSEC-2021-0080, RUSTSEC-2022-0090, RUSTSEC-2026-0067, RUSTSEC-2026-0068) and OSV/NVD/GHSA for CVE-2026-70622.
- Reachability determined by grep over `src-tauri/src/` for callsite evidence (tar `append_dir_all`, jwalk `WalkDir`, glib `VariantStrIter`).
- **CVSS scores referenced for completeness only — not used to assign severity.** Severity = reachability × exploitability × production relevance, per task instructions.