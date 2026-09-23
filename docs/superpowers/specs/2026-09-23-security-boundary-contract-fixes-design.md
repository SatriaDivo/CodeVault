# CodeVault Security Boundary and Contract Fixes

## Goal
Restore functional cleanup/archive/restore flows without weakening path-traversal and system-path protections, then remove confirmed frontend/backend and deployment contract defects.

## Scope

### P0: filesystem boundaries
- Cleanup and archive-source validation accept canonical paths under configured scan roots, not only the default `%USERPROFILE%\\CodeVault\\Projects` directory.
- Validation continues to reject parent traversal, protected system paths, symlink/canonicalization escapes, and paths outside the caller's allowed roots.
- Restore destination uses the trusted restore root by default. “Restore to original” must use an explicit policy: either allow the original path only when it is under a configured scan root, or return a clear validation error. Token creation and restore execution use the same policy.
- Add regression tests for valid scanned paths, invalid outside-root paths, restore destinations, and boundary escapes.

### P1: contracts and controls
- Rename frontend settings key `archive_directory` to backend key `archive_destination` for read/write parity.
- Require a valid confirmation token for every cleanup-policy mutation, including delete. The token target must match the policy ID.
- Replace machine-specific Cargo target and installer binary paths with repository-relative/default build paths. Keep installer input deterministic and document the build command.
- Replace `csp: null` with a restrictive CSP matching actual local resources. Remove external Google Fonts or self-host equivalent fonts so startup does not depend on a CDN.
- Change integration tests to use isolated temporary database state.

## Data flow
1. Scanner records canonical project/environment paths.
2. Commands derive permitted roots from persisted scan roots plus protected-root checks.
3. Token creation validates the requested action and target against the same root policy consumed by the engine.
4. Execution consumes token atomically, revalidates target, performs operation, and emits completion event.
5. Frontend sends backend setting names and passes tokens for policy mutations.

## Error handling
- Reject invalid paths before token persistence with existing typed/path-security errors converted to IPC strings.
- Never broaden validation to permit system directories or arbitrary absolute paths.
- Keep restore failures explicit when original destination is no longer inside an allowed scan root.
- Preserve existing defense-in-depth validation at execution time.

## Testing
- Add focused Rust tests before each production fix where practical.
- Run targeted Rust tests for path security, cleanup, archive, restore, and commands.
- Run full `cargo test` and `npm run build` after implementation.
- Verify installer source resolution and inspect generated configuration without publishing artifacts.

## Out of scope
- Frontend state refactor or new frontend test framework.
- Scheduler redesign.
- CI workflow creation beyond documenting the required local gates.
- Implementing `auto_delete`, which remains disabled/unsupported until its engine exists.
