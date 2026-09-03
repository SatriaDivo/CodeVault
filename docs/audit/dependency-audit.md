# CodeVault — Dependency & Supply-Chain Audit

**Date:** 2026-09-03
**Scope:** `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `package.json`, `package-lock.json`
**Tools:** `cargo-audit 0.22.2` (1239 advisories, 507 crates scanned), `npm audit`

---

## Executive Summary

| Stack | Vulns (Critical/High) | Warnings | Status |
|---|---|---|---|
| Rust (Tauri backend + 506 transitive) | 0 known CVEs | 17 unmaintained/unsound | CLEAN |
| npm (frontend + devDeps) | 0 | 0 | CLEAN |

**No exploitable CVEs in direct or transitive dependencies.** All cargo advisories are unmaintained/unsound warnings on transitive GTK3 / proc-macro-error / `unic` crates pulled in by the Tauri GTK backend (Linux only — irrelevant on Windows builds). No action required for shipping.

---

## 1. Rust Dependencies (Cargo)

### Direct dependencies (Cargo.toml)
| Crate | Version | Notes |
|---|---|---|
| tauri | 2.2 | current major; OK |
| tauri-plugin-opener | 2.2 | OK |
| tauri-plugin-notification | 2.2 | OK |
| rusqlite | 0.32 (`bundled`) | bundled SQLite — no system SQLite vuln surface |
| tokio | 1.43 (`full`) | current |
| serde / serde_json | 1.0 | evergreen |
| jwalk | 0.8 | OK (no advisories) |
| rayon | 1.10 | OK |
| chrono | 0.4 | OK |
| ulid | 1.2 | OK |
| zstd | 0.13 | OK |
| sha2 | 0.10 | OK |
| walkdir | 2.5 | OK |
| tempfile | 3.16 | OK |
| tar | 0.4 | OK |
| thiserror | 2.0 | OK |

### `cargo audit` findings — 17 warnings, 0 vulnerabilities

All are transitive, pulled by `tauri`/`webkit2gtk` Linux backend. Windows builds never link these.

**Unmaintained (gtk3-rs stack) — RUSTSEC-2024-0411..0420**
- `atk 0.18.2`, `atk-sys 0.18.2`
- `gdk 0.18.2`, `gdk-sys 0.18.2`
- `gdkwayland-sys 0.18.2`, `gdkx11 0.18.2`, `gdkx11-sys 0.18.2`
- `gtk 0.18.2`, `gtk-sys 0.18.2`, `gtk3-macros 0.18.2`
- Cause: gtk3-rs bindings abandoned upstream. Replaced by gtk4-rs; Tauri hasn't migrated its GTK3 Linux backend. No security exploit in the wild.

**Unmaintained**
- `proc-macro-error 1.0.4` — RUSTSEC-2024-0370. Pulled by `syn` 1.x transitively. Author archived repo; `syn` 2.x no longer depends on it for Tauri 2.x. No CVE.
- `unic-char-property 0.9.0`, `unic-char-range 0.9.0`, `unic-common 0.9.0`, `unic-ucd-ident 0.9.0`, `unic-ucd-version 0.9.0` — RUSTSEC-2025-0075/0080/0081/0098/0100. Pulled by `idna`/`url` for IDN handling. Replaced in upstream; no security impact at runtime for this app (no IDN URLs).

**Unsound**
- `glib 0.18.5` — RUSTSEC-2024-0429. Iterator impls for `VariantStrIter` panic/drop unsafely. Triggered only by GLib variant iteration not used in CodeVault. Transitive via Tauri GTK backend.

**Assessment:** Zero direct-dependency CVEs. The 17 warnings are all upstream Tauri/webkit2gtk-stack noise — not actionable from this project without a Tauri major version change.

---

## 2. npm Dependencies (Frontend)

### Runtime
| Package | Version | Status |
|---|---|---|
| @tauri-apps/api | ^2.2.0 | current |
| @tauri-apps/plugin-opener | ^2.2.0 | current |
| @tanstack/react-table | ^8.21.2 | current |
| @tanstack/react-virtual | ^3.13.0 | current |
| clsx | ^2.1.1 | OK |
| lucide-react | ^0.475.0 | OK |
| react / react-dom | ^18.3.1 | latest 18.x |
| tailwind-merge | ^3.0.1 | OK |

### Dev
- @tauri-apps/cli ^2.2.0
- @types/node ^22.13.4
- @types/react ^18.3.18 / @types/react-dom ^18.3.5
- @vitejs/plugin-react ^4.3.4
- autoprefixer ^10.4.20, postcss ^8.5.2, tailwindcss ^3.4.17
- typescript ^5.7.3
- vite ^6.1.0

### `npm audit` result
```
vulnerabilities: { critical: 0, high: 0, moderate: 0, low: 0, info: 0 }
prod deps: 15 | dev deps: 195 | optional: 64
```

**Clean.** No advisories in any prod or dev dependency.

---

## 3. Supply-Chain Hygiene Observations

- **Pinning:** All runtime deps use `^` semver ranges. Acceptable for a Tauri app (lockfile pins exact resolution). For reproducible builds, `npm ci` is used in CI (verify).
- **Bundled SQLite:** `rusqlite = { features = ["bundled"] }` — links against project's own SQLite, not system. **Eliminates** an entire class of OS-level SQLite CVEs. Good.
- **Bundle features:** `tauri` has `features = []` — only defaults, no unused plugin surface.
- **Tokio `full`:** Tauri 2.x already requires tokio; using `full` is overkill but not a security issue. Trim to `["rt-multi-thread", "macros", "sync", "fs"]` if bundle size matters. (Lazy recommendation — not a security fix.)
- **Lockfile present:** `Cargo.lock` and `package-lock.json` both committed. Good.
- **No git-based or path dependencies** in either manifest. No supply-chain red flag.

---

## 4. Recommendations

1. **Ship as-is.** No CVE blocks release.
2. Re-run `cargo audit` and `npm audit` in CI on dependency changes (cheap, ~10s).
3. When Tauri migrates to gtk4-rs / updates the Linux backend, the 17 GTK3 advisories will clear automatically.
4. Optional: `cargo update` periodically to ride patch versions of `tokio`, `chrono`, `serde` etc.
5. Optional: enable Dependabot / Renovate to surface upstream advisories on PRs.

---

## 5. Audit Reproducibility

```bash
cd src-tauri && cargo audit
cd .. && npm audit
```

Tooling installed: `cargo-audit 0.22.2`. Advisory DB fetched fresh from `https://github.com/RustSec/advisory-db.git` (1239 entries).
