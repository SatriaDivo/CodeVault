# CODEVAULT PHASE 5 — PERFORMANCE FINDINGS

## Baseline Datasets

| Dataset | Files | Directories | Duration |
|---------|-------|-------------|----------|
| CodeVault | 10141 | 1422 | 0.11s |
| portofolio | 11097 | 1196 | 0.11s |
| Nexus-CMS | 32625 | 3427 | 0.14s |

## Scanner Architecture — Current Flow

```
run_scan()
  ↓
jwalk main walk (filter: KNOWN_IGNORED_DIRS + symlinks) [TRAVERSAL 1]
  ↓
for each directory:
  check_manifests() → multiple .exists() calls per project type
  ↓
  if hits:
    canonicalize() [syscall]
    generate_project_id()
    check_manifests() [already done]
    calculate_manifest_hash() → reads manifest files
    inspect_git() → reads .git/HEAD
    compute_project_sizes() → jwalk AGAIN [TRAVERSAL 2]
      ↓
      measure_dir_fast() per env [TRAVERSAL 3 per env!]
    DB transaction
```

## Confirmed Bottlenecks

| ID | Component | Evidence | Severity |
|----|-----------|----------|----------|
| P-501 | **3x directory traversal per project** | main walk (worker.rs:110) → compute_project_sizes (worker.rs:228, size.rs:34) → measure_dir_fast (size.rs:94) | **P1** |
| P-502 | **Redundant manifest checks** | check_manifests called twice: once in worker.rs:177, again in hasher.rs (not inspected yet) | **P2** |
| P-503 | **Per-file canonicalize()** | worker.rs:184-196 calls canonicalize() on every project root | **P2** |
| P-504 | **Per-env measure_dir_fast()** | size.rs:94 called once per env folder (node_modules, .venv, target, dist, etc.) | **P2** |
| P-505 | **Repeated metadata() calls** | size.rs:47 calls entry.metadata() per file; also in measure_dir_fast | **P2** |
| P-506 | **IPC events every 500 files** | worker.rs:142-152 emits scan:progress | **P3** |
| P-507 | **Multiple .exists() in check_manifests** | detector.rs:21-22, 58-62 — 4-6 path.exists() calls per directory | **P3** |

## Root Cause Analysis

### P-501: Triple Traversal
- **Walk 1**: Main walk discovers projects, filters ignored dirs
- **Walk 2**: compute_project_sizes walks entire project tree to bucket files into env vs source
- **Walk 3**: measure_dir_fast walks EACH env folder again for cleanup size calculation

### P-504: Per-env re-walk
```rust
// size.rs:94 called once per env folder
for entry in jwalk::WalkDirGeneric::<((), ())>::new(dir) ...
```

If a project has node_modules + dist + .next → 3 extra full walks of those subtrees.

## Expected Gains

| Optimization | Estimated Gain | Complexity | Risk |
|--------------|----------------|------------|------|
| Single-pass: combine main walk + size | 2x-3x faster | Medium | Low (data flow) |
| Batch manifest reads | 10-20% | Low | Low |
| Cache canonicalize | 5-10% | Low | Low |
| Remove per-env walk (merge into size) | 20-40% | Low | Low |

## Constraints

**Must preserve:**
- Security: path validation, symlink filtering, junction detection
- Concurrency: ScanRegistry 4-worker limit, cancellation
- DB: Transaction boundaries from Phase 4
- Correctness: Same project detection, same sizes, same hashes

## Next Steps

1. **Hypothesis**: Single-pass traversal can collect all needed data
2. **Design**: Extend ScanContext with per-project accumulators
3. **Implement**: One change at a time with regression tests
4. **Benchmark**: Compare on 3 datasets

No changes implemented yet — this is discovery only.