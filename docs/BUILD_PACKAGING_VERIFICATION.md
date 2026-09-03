# Build/Packaging Verification Manifest — CodeVault 0.1.0

**Audit date:** 2026-09-04
**Project:** D:\Belajar\Projek\CodeVault
**Auditor:** Sub-agent E (CodeVault cleanup)

---

## 1. Build Configs — ALL PRESENT

| File | Path | Status |
|---|---|---|
| `package.json` | `D:\Belajar\Projek\CodeVault\package.json` | ✅ Present |
| `vite.config.ts` | `D:\Belajar\Projek\CodeVault\vite.config.ts` | ✅ Present |
| `tsconfig.json` | `D:\Belajar\Projek\CodeVault\tsconfig.json` | ✅ Present |
| `tailwind.config.js` | `D:\Belajar\Projek\CodeVault\tailwind.config.js` | ✅ Present |
| `postcss.config.js` | `D:\Belajar\Projek\CodeVault\postcss.config.js` | ✅ Present |
| `src-tauri/Cargo.toml` | `D:\Belajar\Projek\CodeVault\src-tauri\Cargo.toml` | ✅ Present |
| `src-tauri/Cargo.lock` | `D:\Belajar\Projek\CodeVault\src-tauri\Cargo.lock` | ✅ Present |
| `src-tauri/build.rs` | `D:\Belajar\Projek\CodeVault\src-tauri\build.rs` | ✅ Present (tauri_build::build) |
| `src-tauri/tauri.conf.json` | `D:\Belajar\Projek\CodeVault\src-tauri\tauri.conf.json` | ✅ Present |
| `src-tauri/setup.iss` | `D:\Belajar\Projek\CodeVault\src-tauri\setup.iss` | ✅ Present |
| `index.html` | `D:\Belajar\Projek\CodeVault\index.html` | ✅ Present |
| `src-tauri/capabilities/` | exists | ✅ Present |
| `.gitignore` | `D:\Belajar\Projek\CodeVault\.gitignore` | ✅ Present |

### package.json scripts
- `dev`: `vite` ✅
- `build`: `tsc && vite build` ✅
- `tauri`: `tauri` ✅
- `preview`: `vite preview` ✅
- `lint`: ❌ NOT DEFINED (listed in task description but missing)
- `typecheck`: ❌ NOT DEFINED (listed in task description but missing)

**Note:** Task description mentions `lint` and `typecheck` scripts. They are absent from `package.json`. `tsc` runs as part of `build`, so typecheck is indirectly available. No lint dependency is configured (no eslint/prettier in devDependencies). Decision left to maintainer.

---

## 2. Icons — ALL REQUIRED PRESENT

`src-tauri/icons/` (total 24 files, 2 subdirs):

| Required by `tauri.conf.json` | Present | Size |
|---|---|---|
| `icons/32x32.png` | ✅ | 2,533 B |
| `icons/128x128.png` | ✅ | 27,774 B |
| `icons/128x128@2x.png` | ✅ | 86,978 B |
| `icons/icon.icns` | ✅ | 1,787,055 B (macOS) |
| `icons/icon.ico` | ✅ | 105,877 B (Windows) |
| `icons/icon.png` | ✅ | 276,481 B (default) |

Bonus assets present:
- `icons/64x64.png`
- `icons/StoreLogo.png`
- `icons/Square30x30Logo.png` … `Square310x310Logo.png` (MSIX/Windows Store)
- `icons/android/` (subdir)
- `icons/ios/` (subdir)

**Verdict:** Complete. Tauri Windows/MSI bundle requirements (32, 128, 128@2x, ico) all present.

---

## 3. Inno Setup Script — Binary Path Check

`src-tauri/setup.iss` line 39:
```
Source: "C:\Users\ACER\AppData\Local\Temp\cargo-codevault-target\release\codevault.exe"; ...
```

**⚠️ ISSUE: Hard-coded absolute path on builder machine.**

- Path points to `C:\Users\ACER\AppData\Local\Temp\cargo-codevault-target\release\codevault.exe`
- This is a **local build artifact path** (a temp dir used by `cargo` with `CARGO_TARGET_DIR`).
- Path is **not reproducible** on any other machine or user account.
- Path **will not exist** after a clean build with default cargo target dir (`src-tauri/target/release/codevault.exe`).
- Setup.iss is the only file referencing this path; the Tauri build itself uses `tauri.conf.json` `bundle.targets = "all"`.

**Recommended fix** (no changes applied — audit only):
- Set `CARGO_TARGET_DIR=src-tauri/target` and reference `..\target\release\codevault.exe` from setup.iss (relative to setup.iss location).
- Or build with `cargo tauri build` then point setup.iss at `src-tauri\target\release\codevault.exe`.
- Or invoke Inno Setup from a build script that sets `CARGO_TARGET_DIR` consistently.

Other setup.iss notes:
- `OutputDir=..\dist-installer` → produces `dist-installer/CodeVault-0.1.0-Setup.exe` ✅ matches the existing file
- `OutputBaseFilename=CodeVault-0.1.0-Setup` ✅
- `SetupIconFile=icons\icon.ico` ✅
- `UninstallDisplayIcon={app}\codevault.exe` ⚠️ should be `{app}\icon.ico` (cosmetic; shows wrong icon in Programs & Features)
- `Compression=lzma2/ultra64` + `SolidCompression=yes` ✅ reproducible compression
- `[UninstallDelete]` cleans `{app}\data` and `{app}\logs` ✅

---

## 4. Installer Reproducibility

`D:\Belajar\Projek\CodeVault\src-tauri\dist-installer\CodeVault-0.1.0-Setup.exe`
- Size: **6,116,525 bytes (5.83 MB)** — matches task description's "5.9 MB" approx
- Modified: 2026-09-04 02:41
- Currently **untracked** by git (in `.gitignore` via `src-tauri/dist-installer/` rule)
- Also present in **root** `D:\Belajar\Projek\CodeVault\dist-installer\CodeVault-0.1.0-Setup.exe` (untracked, same file)

### Reproducibility assessment

**Partial.** The installer file IS present and built, but:
- ⚠️ Source binary path in `setup.iss` is hard-coded to a per-user temp dir — **not reproducible** on another machine/account.
- ✅ Compression settings (lzma2/ultra64, solid) are deterministic.
- ✅ Version string baked in (`AppVersion=0.1.0`).
- ⚠️ Inno Setup adds a timestamp in PE resource metadata by default; for **bit-identical** reproducibility add `SignTool=` with a deterministic signing cert, or accept byte-level variance (functional reproducibility is OK).
- ⚠️ No SHA256/checksum file committed alongside the installer.

---

## 5. Version Consistency — `0.1.0` ✅

| File | Field | Value |
|---|---|---|
| `src-tauri/Cargo.toml` | `package.version` | `0.1.0` ✅ |
| `src-tauri/tauri.conf.json` | `version` | `0.1.0` ✅ |
| `package.json` | `version` | `0.1.0` ✅ |
| `src-tauri/setup.iss` | `AppVersion` | `0.1.0` ✅ |
| `src-tauri/setup.iss` | `OutputBaseFilename` | `CodeVault-0.1.0-Setup` ✅ |
| `src-tauri/setup.iss` | `VersionInfoVersion` | `0.1.0.0` ✅ |
| `src-tauri/setup.iss` | `VersionInfoProductVersion` | `0.1.0` ✅ |
| Installer filename | — | `CodeVault-0.1.0-Setup.exe` ✅ |

**Verdict:** All five sources (Cargo.toml, tauri.conf.json, package.json, setup.iss, installer filename) agree on `0.1.0`.

---

## 6. Build/Release Scripts

- ❌ **No `Makefile`, `build.sh`, `build.ps1`, or `scripts/` directory** in project root or `src-tauri/`.
- ❌ **No `.cargo/config.toml`** in project (no CARGO_TARGET_DIR override committed).
- ❌ **No `beforeBuildCommand`/`beforeDevCommand` wrapper** beyond `npm run build` (tauri.conf.json line 9).
- ❌ **No installer-build script** in repo — Inno Setup is invoked manually per the script comment (`Run: ISCC setup.iss`).

Implication: rebuilding the installer is **operator-dependent**. No committed record of the exact command sequence that produced `CodeVault-0.1.0-Setup.exe`. Recommend committing a `scripts/build-installer.ps1` or `Makefile` target that:
1. Sets `CARGO_TARGET_DIR=src-tauri/target`
2. Runs `npm ci && npm run tauri build` (or `cargo tauri build`)
3. Runs `ISCC src-tauri\setup.iss`
4. Outputs SHA256 of the resulting installer.

---

## 7. GitHub Actions Workflows

- ❌ **No `.github/` directory exists** at project root.
- ❌ **No CI workflow** for build, test, or release.
- ❌ **No automated installer artifact upload** to GitHub Releases.

**Verdict:** No GitHub Actions present. The release pipeline is fully manual.

---

## 8. .gitignore Coverage

`D:\Belajar\Projek\CodeVault\.gitignore` covers:
- ✅ `node_modules/`, `dist/`, build outputs
- ✅ `src-tauri/target/`
- ✅ `.agents/` (agent configs)
- ✅ `src-tauri/dist-installer/` ← **causes installer to be untracked**

`git status` confirms only untracked: `dist-installer/` (root level copy). The nested `src-tauri/dist-installer/` is also ignored.

**Observation:** the installer is intentionally gitignored. If distribution via GitHub Releases is intended, the workflow (none currently exists) would build and upload — not commit the .exe.

---

## 9. Summary

| # | Check | Result |
|---|---|---|
| 1 | All required build configs present | ✅ Yes (minor: `lint`/`typecheck` scripts absent — see note) |
| 2 | All required icons present | ✅ Yes (all 5 tauri.conf.json entries + bonus MSIX/Store icons) |
| 3 | Inno Setup binary path correct | ⚠️ Hard-coded to per-user temp path; not portable |
| 4 | Installer output reproducible | ⚠️ Functionally yes; bit-identical no; source path not portable |
| 5 | Version 0.1.0 consistent everywhere | ✅ Yes (7/7 locations agree) |
| 6 | Build/release scripts committed | ❌ No scripts committed; no .cargo/config.toml; no Makefile |
| 7 | GitHub Actions workflows exist | ❌ No `.github/` directory; no CI/CD |

## 10. Issues Found

### Critical
- **setup.iss line 39:** hard-coded `C:\Users\ACER\AppData\Local\Temp\cargo-codevault-target\release\codevault.exe` will fail on any other machine.

### Moderate
- No build script committed — installer rebuild requires undocumented manual steps.
- `lint` and `typecheck` scripts in `package.json` mentioned in task description but not present.

### Minor
- `setup.iss` `UninstallDisplayIcon` points to `codevault.exe` instead of `icon.ico` (cosmetic; install/uninstall icon may show Tauri default).
- No SHA256 checksum committed for the installer.
- No CI/CD — release pipeline is fully manual.

## 11. Files Audited (no modifications)

- `D:\Belajar\Projek\CodeVault\package.json`
- `D:\Belajar\Projek\CodeVault\vite.config.ts`
- `D:\Belajar\Projek\CodeVault\tsconfig.json`
- `D:\Belajar\Projek\CodeVault\tailwind.config.js`
- `D:\Belajar\Projek\CodeVault\postcss.config.js`
- `D:\Belajar\Projek\CodeVault\.gitignore`
- `D:\Belajar\Projek\CodeVault\src-tauri\Cargo.toml`
- `D:\Belajar\Projek\CodeVault\src-tauri\Cargo.lock`
- `D:\Belajar\Projek\CodeVault\src-tauri\build.rs`
- `D:\Belajar\Projek\CodeVault\src-tauri\tauri.conf.json`
- `D:\Belajar\Projek\CodeVault\src-tauri\setup.iss`
- `D:\Belajar\Projek\CodeVault\src-tauri\icons/` (24 files)
- `D:\Belajar\Projek\CodeVault\src-tauri\dist-installer/CodeVault-0.1.0-Setup.exe`
- `D:\Belajar\Projek\CodeVault\dist-installer/CodeVault-0.1.0-Setup.exe`

**No files created, modified, or deleted.** This manifest is a read-only audit.
