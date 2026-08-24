# CodeVault — Product Roadmap

Author: Satria Divo Praditya
Companion to: PRD v1.1, Technical Design Document

This roadmap exists to keep scope from creeping. Each version ships one capability, and each version has to work standing alone before the next one starts — if v0.3 isn't reliable, v0.4 has nothing solid to build "cleanup" on top of. The order isn't arbitrary: it follows the dependency chain of the product itself (you can't recommend cleanup on data you haven't measured, you can't archive what you haven't cleaned, you can't restore what you haven't archived).

If a feature doesn't fit the version it's assigned to, it moves to a later version. It doesn't get squeezed in.

---

## v0.1 — Workspace Scanner
**Ships:** the walker that finds projects on disk.

This is the foundation everything else reads from — there's no UI value yet, but there's no product at all without it. Success at this stage means: point it at a real drive with 100+ real projects, and it finds them all without hanging, crashing, or missing anything obvious.

**Done when:**
- Scans a chosen root path (or full drive) and detects project roots by manifest file.
- Results are written to the local SQLite store, not just held in memory.
- A second scan of an unchanged workspace is visibly faster than the first (incremental scanning works, per Design §2).

**Explicitly not in this version:** any UI beyond a barebones list to verify scan output. No size analysis, no scoring, no recommendations. If it's tempting to add "just a small dashboard" here — that's v0.2 leaking backward. Don't.

---

## v0.2 — Project Explorer
**Ships:** the UI to actually browse what v0.1 found.

Now that projects are detected and stored, this version is about making that data legible to a human — list view, filter by language, search, basic project detail page (path, type, git status, when it was last touched).

**Done when:**
- A user can open the app, see every detected project, and trust the list matches reality (no phantom entries, no missing projects they know exist).
- Clicking into a project shows its manifest-derived metadata.

**Explicitly not in this version:** storage size numbers. It's tempting to show size here since the data's almost there, but size requires the environment-folder walk from v0.3, and half-implemented size numbers (accurate for some project types, missing for others) will damage trust in the whole app before it's earned any.

---

## v0.3 — Storage Analyzer
**Ships:** the size breakdown — total size, environment size, package/cache size per project.

This is where the app starts answering "where did my disk space go," which is the actual hook that gets someone to open CodeVault in the first place.

**Done when:**
- Every detected environment folder (`node_modules`, `.venv`, `target`, etc.) has a real measured size, not an estimate.
- Dashboard-level aggregate numbers (total storage, potential savings) are accurate against `du`/Windows Explorer size checks — this gets manually verified against a few real machines before calling it done, since a wrong number here is worse than no number.

**Explicitly not in this version:** any delete/cleanup action. This version is read-only by design — measuring storage and acting on it are different trust levels, and users should get comfortable with the numbers being right before the app is allowed to touch their files.

---

## v0.4 — Smart Cleanup
**Ships:** the first destructive action — deleting environment folders, with recommendations.

This is the first version where a bug can actually cost the user something, so it's also where the safety mechanisms from Design §1 (confirmation-token-gated deletes) need to be fully in place, not partially.

**Done when:**
- Recommendations are generated from the Smart Project Score (Design §4) — not just "biggest folder gets flagged," but activity-aware.
- Every delete requires explicit per-item confirmation; there's no "clean everything" button yet that fires blind.
- Deleting a `node_modules`/`.venv`/etc. and reinstalling manually (outside the app) reproduces the original environment — i.e., we're not deleting anything that isn't actually regeneratable.

**Explicitly not in this version:** archive or restore. Cleanup here means "delete the regenerable stuff," not "put the project away." Those are different mental models for the user and different engineering guarantees (Design §6-7), and conflating them in one version risks getting both half-right.

---

## v0.5 — Archive
**Ships:** compress + move a whole project out of the active workspace.

Builds directly on v0.4's delete logic, but now the source itself is preserved (compressed) rather than left in place — this is for the "inactive project I don't want to lose" case, not the "regenerate the cache" case.

**Done when:**
- Archiving a project produces a single compressed file plus a manifest/lockfile snapshot (Design §6), and removes it from the active workspace view.
- The archive step follows the safe ordering from Design §6: snapshot confirmed on disk *before* the environment is deleted, not after.

**Explicitly not in this version:** restore. Archive-only means we get real-world data on compression time, ratio, and storage savings before committing to what restore needs to guarantee.

---

## v0.6 — Restore
**Ships:** bringing an archived project back to a working state.

This is the version that makes archiving actually safe to use — if v0.5 shipped without this, archiving would just be a scarier word for deleting. It's their own version because restore has real failure modes (Design §7) that need dedicated testing time, not a rushed add-on to v0.5.

**Done when:**
- Restoring a project runs the right install command per project type and reports success/partial/failed as three distinct states, not a boolean (Design §7).
- A failed restore never damages the archived source — verified by deliberately breaking a restore (e.g., unreachable registry) and confirming the archive is untouched afterward.

---

## v0.7 — AI Recommendation
**Ships:** natural-language, model-assisted recommendations layered on top of the existing rule-based Smart Recommendation engine.

This comes after cleanup/archive/restore are proven, not before, because AI recommendations are only as trustworthy as the underlying data — there's no point having a model reason about project activity if the activity signals themselves (v0.4) haven't already been validated against real usage.

**Done when:**
- Recommendations read from the same score/data pipeline as v0.4 — this is a smarter presentation and reasoning layer, not a second source of truth.
- Works with at least one of OpenAI / Anthropic / local LLM, and degrades cleanly (falls back to rule-based recommendations) if no AI provider is configured — this stays optional per the MVP scope, never a hard dependency.

---

## v1.0 — Stable Release
**Ships:** nothing new — this version is stabilization, not features.

- Bug bash across every prior version's core flows (scan → explore → analyze → clean → archive → restore).
- Performance validation on a large real workspace (hundreds of projects, not a demo folder).
- Cross-checking every destructive-action safeguard from Design §1, §6, §7 is actually enforced in the shipped build, not just in dev builds.

If a new feature idea shows up during this phase, it goes on the post-v1 roadmap (Cloud Sync, Git Analytics, VSCode Extension, per the PRD's Future Roadmap) — it does not get pulled into v1.0.

---

## Summary Table

| Version | Ships | Depends on |
|---|---|---|
| v0.1 | Workspace Scanner | — |
| v0.2 | Project Explorer | v0.1 |
| v0.3 | Storage Analyzer | v0.1 |
| v0.4 | Smart Cleanup | v0.3 |
| v0.5 | Archive | v0.4 |
| v0.6 | Restore | v0.5 |
| v0.7 | AI Recommendation | v0.4 |
| v1.0 | Stable Release | all of the above |
