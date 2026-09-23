# Security Boundary Contract Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make cleanup/archive/restore work for legitimate scanned projects while preserving path-security guarantees, then fix confirmed IPC, test-isolation, packaging, and CSP defects.

**Architecture:** Centralize allowed filesystem roots around persisted scan roots plus the dedicated restore root. Use one policy for token creation and execution-time revalidation. Keep frontend/backend setting names identical and require confirmation tokens for every policy mutation.

**Tech Stack:** Rust 2021, Tauri 2, rusqlite, React 18, TypeScript, Vite, Inno Setup 6.

**Spec:** `docs/superpowers/specs/2026-09-23-security-boundary-contract-fixes-design.md`

## Global Constraints

- Reject parent traversal, protected system paths, symlink/canonicalization escapes, and paths outside allowed roots.
- Token creation and operation execution must apply the same path policy.
- Never permit arbitrary absolute paths merely to make a test pass.
- Keep changes focused; no frontend state refactor or new test framework.
- Run targeted tests before full `cargo test` and `npm run build`.

## Review Focus

- A scanned project on a non-default drive is accepted for cleanup/archive; add regression coverage in Task 1.
- A path outside every configured scan root remains rejected; add rejection coverage in Task 1.
- Restore-to-original succeeds only when original path is inside an allowed scan root; outside path fails clearly; add coverage in Task 2.
- A policy delete without a valid token is rejected and cannot mutate DB; add coverage in Task 3.
- Settings, installer, and CSP use portable/local contracts rather than developer-machine paths or external startup resources; verify in Tasks 4-6.

---

### Task 1: Scan-root-aware cleanup and archive validation

**Files:**
- Modify: `src-tauri/src/utils/path_security.rs`
- Modify: `src-tauri/src/commands/cleanup.rs`
- Modify: `src-tauri/src/engines/cleanup/executor.rs`
- Modify: `src-tauri/src/engines/archive/archiver.rs`
- Modify: `src-tauri/src/db/queries.rs` if root lookup belongs in DB query layer
- Test: `src-tauri/src/utils/path_security.rs` tests and command/engine tests in existing Rust test modules

**Interfaces:**
- Produce a shared allowed-root validation helper with an exact signature chosen to accept a candidate `&Path`, a collection of trusted roots, and `TrustedCaller`, returning the existing validation result/error type.
- Preserve `get_trusted_workspace_root()` for compatibility only where a dedicated default root is required; cleanup/archive must use configured scan roots.

- [ ] **Step 1: Add failing tests**
  - Create a temporary scan root on a non-default drive/path.
  - Assert a canonical child environment/project path passes cleanup/archive validation.
  - Assert a sibling/outside path fails with boundary error.
  - Assert traversal and protected system paths remain rejected.
  - Assert symlink/canonicalization escape remains rejected where supported.

- [ ] **Step 2: Run targeted tests and verify failure**

Run from `src-tauri`:
```powershell
cargo test path_security -- --nocapture
cargo test cleanup -- --nocapture
cargo test archive -- --nocapture
```
Expected: new scan-root acceptance test fails because validation only uses the fixed workspace root.

- [ ] **Step 3: Implement minimal root policy**
  - Load persisted scan roots through the existing DB state/query path.
  - Canonicalize roots and candidate paths before comparison.
  - Pass the root set into token creation and engine execution.
  - Accept a path only when it is inside one allowed root and not protected.
  - Keep defense-in-depth revalidation immediately before filesystem mutation.
  - Return existing error variants/messages; do not silently fall back to an unrestricted root.

- [ ] **Step 4: Run targeted tests**

```powershell
cargo test path_security -- --nocapture
cargo test cleanup -- --nocapture
cargo test archive -- --nocapture
```
Expected: all targeted tests pass, including old traversal/system-path tests.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/utils/path_security.rs src-tauri/src/commands/cleanup.rs src-tauri/src/engines/cleanup/executor.rs src-tauri/src/engines/archive/archiver.rs src-tauri/src/db/queries.rs
git commit -m "fix: validate cleanup paths against scan roots"
```

### Task 2: Align restore destination policy

**Files:**
- Modify: `src-tauri/src/commands/cleanup.rs`
- Modify: `src-tauri/src/engines/archive/restorer.rs`
- Modify: `src-tauri/src/utils/path_security.rs`
- Modify: `src/App.tsx`
- Test: existing archive/restorer and command tests

**Interfaces:**
- Token action `restore_project` and command `restore_project` must call the same destination-policy helper.
- Frontend continues sending `archiveId`, `destinationPath`, and token, but destination selection must reflect backend policy.

- [ ] **Step 1: Add failing tests**
  - Add a restore test for destination under the dedicated restore root.
  - Add a restore-to-original test where `original_path` is inside configured scan root.
  - Add a rejection test where `original_path` is outside all allowed roots.
  - Assert token creation and execution reject/accept identically.

- [ ] **Step 2: Run targeted tests and verify failure**

```powershell
cargo test restore -- --nocapture
cargo test archive -- --nocapture
```
Expected: current original-path flow fails because token creation only accepts the dedicated restore root.

- [ ] **Step 3: Implement one destination policy**
  - Permit dedicated restore-root destinations.
  - Permit original destinations only when they are inside configured scan roots and satisfy all existing system/traversal checks.
  - Use the same helper in `create_confirmation_token` and `restore_project`/restorer execution.
  - Update frontend error handling/message only if needed; keep token-gated flow.

- [ ] **Step 4: Run targeted and full Rust tests**

```powershell
cargo test restore -- --nocapture
cargo test archive -- --nocapture
cargo test
```
Expected: all pass; no path-security regression.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/commands/cleanup.rs src-tauri/src/engines/archive/restorer.rs src-tauri/src/utils/path_security.rs src/App.tsx
git commit -m "fix: align restore destination validation"
```

### Task 3: Make cleanup-policy mutations token-required

**Files:**
- Modify: `src-tauri/src/commands/cleanup.rs`
- Modify: `src/pages/SettingsPage.tsx`
- Modify: `src-tauri/src/commands/tests.rs`

**Interfaces:**
- `add_cleanup_policy` and `delete_cleanup_policy` require `token: String`.
- Delete token target must equal policy ID.

- [ ] **Step 1: Add failing tests**
  - Call delete without token and assert command returns an error and leaves the policy.
  - Call delete with wrong-target token and assert rejection.
  - Call delete with valid token and assert removal.
  - Keep auto-delete creation token tests.

- [ ] **Step 2: Run targeted tests and verify failure**

```powershell
cargo test commands -- --nocapture
```
Expected: current optional-token implementation allows deletion without token.

- [ ] **Step 3: Implement required token contract**
  - Change command parameter to required `String`.
  - Consume and validate token before deletion.
  - Update SettingsPage to request `create_confirmation_token` with `actionType: 'delete_policy'` and `targetPath: id` before invoking delete.
  - For auto-delete creation, request `add_policy` token; for non-auto-delete creation, preserve existing UX only if backend explicitly allows it, otherwise use token consistently.

- [ ] **Step 4: Run tests/build**

```powershell
cargo test commands -- --nocapture
npm run build
```
Expected: Rust tests and TypeScript build pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/commands/cleanup.rs src-tauri/src/commands/tests.rs src/pages/SettingsPage.tsx
git commit -m "fix: require tokens for policy mutations"
```

### Task 4: Fix settings IPC key mismatch

**Files:**
- Modify: `src/pages/SettingsPage.tsx`
- Modify: `src/types/index.ts` only if settings DTO is defined there
- Test: TypeScript build and existing Rust settings tests

**Interfaces:**
- Frontend reads/writes `archive_destination`, matching backend allowlist and DB seed.

- [ ] **Step 1: Add/update contract assertion**
  - Replace all frontend uses of `archive_directory` with `archive_destination`.
  - Add a source-level or typed constant assertion if existing test conventions allow; do not add a framework.

- [ ] **Step 2: Verify failure before change**

```powershell
npm run build
cargo test settings -- --nocapture
```
Expected before edit: build may pass, but runtime contract remains wrong; backend settings allowlist test confirms only `archive_destination`.

- [ ] **Step 3: Implement rename and verify**

```powershell
npm run build
cargo test settings -- --nocapture
```
Expected: PASS; no `archive_directory` remains in frontend settings flow.

- [ ] **Step 4: Commit**

```powershell
git add src/pages/SettingsPage.tsx src/types/index.ts
 git commit -m "fix: align archive settings key"
```

### Task 5: Isolate integration database and repair fragile tests

**Files:**
- Modify: `src-tauri/tests/phase11_integration.rs`
- Modify: `src-tauri/tests/phase11_toctou.rs`
- Modify: `src-tauri/src/engines/scanner/registry.rs` tests only
- Modify: `src-tauri/src/commands/tests.rs`

**Interfaces:**
- Integration tests use temporary DB/path helpers and never `%APPDATA%` production DB.

- [ ] **Step 1: Add failing isolation assertion**
  - Assert test DB path is under `tempfile::TempDir` and distinct from `get_db_path()`.
  - Replace fixed `Z:\` test path with a guaranteed nonexistent unique temp child.
  - Replace 60-second worker sleep test with cancellation/join or a bounded test seam preserving production behavior.
  - Replace tautological settings allowlist assertion with assertion against production `ALLOWED_KEYS` or a public helper.

- [ ] **Step 2: Run affected tests and verify current defects**

```powershell
cargo test --test phase11_integration -- --nocapture
cargo test --test phase11_toctou -- --nocapture
cargo test commands -- --nocapture
```
Expected: tests expose production DB access, fragile path assumption, or tautological assertion before changes.

- [ ] **Step 3: Implement isolated helpers and deterministic timing**
  - Reuse existing `init_test_db()`/temp helpers.
  - Ensure cleanup runs on failure via guard/drop.
  - Use a short cancellation signal and join worker threads.
  - Keep test-only seams behind `#[cfg(test)]` where needed.

- [ ] **Step 4: Run full Rust suite**

```powershell
cargo test
```
Expected: PASS without writing the user DB and without 60-second sleeps.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/tests/phase11_integration.rs src-tauri/tests/phase11_toctou.rs src-tauri/src/engines/scanner/registry.rs src-tauri/src/commands/tests.rs
git commit -m "test: isolate integration database and timing"
```

### Task 6: Remove machine-specific packaging paths and harden startup CSP

**Files:**
- Modify: `src-tauri/.cargo/config.toml`
- Modify: `src-tauri/setup.iss`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `index.html`
- Add: local font assets only if already available; otherwise use existing system font stack
- Modify: `README.md` or `docs/BUILD_PACKAGING_VERIFICATION.md` with exact build instructions

**Interfaces:**
- Cargo uses repository-default target output or a portable `CARGO_TARGET_DIR` override.
- Installer consumes the binary from the documented build output relative to the installer script.
- CSP permits only local app resources and required Tauri IPC; no external font CDN.

- [ ] **Step 1: Add configuration checks**
  - Add a deterministic text/config check that fails if `C:\Users\ACER` or `fonts.googleapis.com` remains in production config.
  - Verify installer source path resolves from a clean checkout after `npx tauri build`.

- [ ] **Step 2: Implement portable packaging**
  - Remove hardcoded absolute `target-dir`, or replace with a relative path under repository control.
  - Update `Source:` in `setup.iss` to the actual relative release binary path.
  - Add a non-empty `LicenseFile` only if a repository license exists; otherwise do not invent legal content.
  - Document required build order and paths.

- [ ] **Step 3: Implement local CSP**
  - Remove Google Fonts stylesheet from `index.html`.
  - Use existing system font fallbacks.
  - Set restrictive Tauri CSP matching local `self` assets and Tauri IPC; avoid wildcard external sources.

- [ ] **Step 4: Verify**

```powershell
npm run build
npx tauri build
```
If Inno Setup is installed:
```powershell
ISCC src-tauri/setup.iss
```
Expected: no machine-specific path lookup; frontend loads without external network resources; installer input exists.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/.cargo/config.toml src-tauri/setup.iss src-tauri/tauri.conf.json index.html README.md docs/BUILD_PACKAGING_VERIFICATION.md
 git commit -m "fix: make packaging and startup policy portable"
```

### Task 7: Final verification and review

**Files:**
- Modify only if verification exposes defects.

- [ ] **Step 1: Run complete gates**

```powershell
cargo test
npm run build
```

- [ ] **Step 2: Inspect diff and status**

```powershell
git diff --check
git status --short
git log --oneline -8
```

- [ ] **Step 3: Manually verify flows**
  - Scan project outside default workspace.
  - Create cleanup recommendation and confirm cleanup token succeeds.
  - Create archive and restore to approved destination.
  - Save archive destination setting.
  - Add/delete policy through token-gated UI.

- [ ] **Step 4: Commit any verification-only fix separately**

```powershell
git add <verified-files>
git commit -m "fix: address verification findings"
```
