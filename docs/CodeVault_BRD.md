# CodeVault — Business Requirements Document (BRD)

Author: Satria Divo Praditya
Companion to: PRD v1.1, SRS, Technical Design Document, Product Roadmap

The PRD and SRS describe the product. This document describes the business case for building it at all — why it's worth the engineering time, who it needs to convince, and what would make the effort a failure even if every FR in the SRS is technically satisfied.

---

## 1. Business Objective

Developers accumulate disk-heavy, uncategorized project sprawl as a side effect of normal work — this isn't a niche problem, it's a universal one for anyone writing code regularly. No existing tool treats this as a *workspace* problem rather than a generic "disk cleaner" problem, which means the entire category of tooling misses the thing that actually matters to a developer: not "what's big," but "what's big *and safe to touch*."

CodeVault's business objective is to become the default tool developers reach for when their machine runs low on space — the same reflexive status as "run `git status`" — by being the one tool that understands project structure well enough to make deletion recommendations a developer actually trusts.

**This only works if trust is earned early.** A single bad recommendation — deleting something that wasn't actually regenerable — doesn't just cost that user; word travels fast in developer communities, and "that tool deleted my uncommitted work" is the kind of review that kills adoption permanently. So the business case is explicitly **not** "ship fast and iterate" for anything destructive. Slower, safer delivery of cleanup/archive/restore is a business decision, not just an engineering one (see SRS §2.3, Design §6–7).

## 2. Business Problem

| Problem | Business Cost If Unaddressed |
|---|---|
| Developers run out of disk space repeatedly, buy more storage or delete things manually and unsafely | Developers keep solving this with brute force (manual `rm -rf`, buying bigger SSDs) — there's no product capturing this recurring pain point |
| No tool distinguishes "safe to delete because regenerable" from "irreplaceable source" | Existing disk-cleaner tools are avoided by developers specifically because they don't trust them near source code |
| No visibility into which of dozens/hundreds of projects are still active | Developers can't make an informed decision about what to archive even if they wanted to — the underlying data doesn't exist for them today |
| Archiving inactive projects today means manually zipping folders and hoping you remember how to restore them | No safety net — developers avoid archiving altogether and instead just let storage fill up, which is the root cause this product addresses |

## 3. Stakeholders

| Stakeholder | Interest |
|---|---|
| End users (developers, students, freelancers) | Reclaim disk space without risk of losing work; understand their own workspace |
| Product owner | Product-market fit, adoption, retention — this is a tool people use recurringly (whenever storage gets tight), not a one-time utility |
| Future contributors/maintainers (if open-sourced or team-scaled) | Codebase that's safe to extend without accidentally weakening the destructive-action safeguards |
| Potential AI provider partners (v0.7+) | Optional integration surface — not a dependency, per PRD's MVP exclusion of AI as core |

## 4. Scope (Business-Level)

### 4.1 In Scope
- A desktop tool that scans, analyzes, recommends, cleans, archives, and restores developer project workspaces.
- Windows first, because that's the primary developer OS reachable at MVP stage per PRD; macOS/Linux are expansion, not simultaneous launch.
- Solo-developer use case only for MVP — one machine, one user, no shared/team state.

### 4.2 Out of Scope (and why, business-wise — not just technical)
- **Cloud Sync** — introduces a hosting cost, a data-residency/privacy conversation, and a whole new failure mode (sync conflicts) before the core single-machine product has proven it's trusted. Premature infrastructure investment.
- **Team Workspace** — a completely different buyer (team lead / engineering manager) with different requirements (permissions, shared visibility) than the individual developer this MVP targets. Conflating the two audiences early would dilute both.
- **Extension Marketplace** — requires a plugin API surface and a review/trust process for third-party code touching users' filesystems. Not viable to support responsibly until the core product's own safety guarantees (Design §6-7, SRS §2.6) are proven in the wild.
- **AI Chat** — a generic chat interface isn't a business differentiator; AI-assisted *recommendation* (v0.7) is scoped narrowly because that's the part that's actually novel to this product, not chat for its own sake.

## 5. Assumptions

- Users are comfortable installing a desktop app that requests broad filesystem read access — this is a meaningful trust ask, and onboarding needs to explain *why* it's needed (scanning) before the OS permission prompt appears, not after.
- Most target users work primarily within a single drive or a small number of known root folders — the "scan literally everything on every drive" case is supported (FR-001) but the common case is a scoped custom folder scan, and UI/UX should default to guiding users toward scoping rather than defaulting to full-drive scans on first run.
- Developers already know, roughly, what `node_modules`/`.venv`/etc. are — the product doesn't need to educate users on what a dependency cache is, only on which specific folders are safe to remove right now.

## 6. Constraints

- **Solo-developer engineering capacity** (per project context) means the roadmap (v0.1–v1.0) has to be sequential, not parallelized across a team — this is already reflected in the Roadmap's dependency-chain structure, and any attempt to compress the timeline by working on multiple versions simultaneously risks the exact trust failures described in §1.
- **No revenue model defined yet for MVP** — this BRD does not assume a pricing/monetization decision; the business objective through v1.0 is adoption and trust, not revenue. A monetization strategy (if any) is a decision for post-v1.0 and should not distort MVP scope (e.g., no artificial feature-gating pressure during v0.1–v1.0).

## 7. Success Criteria (Business-Level)

These are different from the PRD's product success metrics — this is about whether the business bet was worth making at all:

- Users who try CodeVault come back and use it again the next time storage runs low (retention over a single-use "clean once, delete the app" pattern) — this is the strongest signal that trust was actually earned, not just that the pitch was compelling.
- Zero reported incidents of data loss from a "safe" recommended action through v1.0 — a single such incident, even if statistically rare, is a business-critical failure given how central trust is to §1.
- Organic word-of-mouth within developer communities (the audience is small and networked enough that reputation, not paid acquisition, is the realistic growth channel for a v1.0-stage tool).

## 8. Risks (Business Framing)

| Risk | Business Impact | Mitigation |
|---|---|---|
| A cleanup/archive/restore bug causes real data loss for a user | Reputational damage that's very difficult to recover from in a trust-dependent category | Safety-first engineering ordering already reflected in Design §6-7, SRS §2.3; no shortcuts on destructive-action testing before v1.0 |
| Scope creep toward Cloud Sync / Team features before MVP trust is established | Engineering effort spent on infrastructure the core audience hasn't asked for yet, delaying the trust-building MVP | Roadmap and PRD explicitly exclude these until post-v1.0 |
| Competing disk-cleaner tools add "project awareness" features reactively | Erodes CodeVault's core differentiator (Section 1) | Ship the trust-building destructive-action safety model as the actual moat, not just the detection logic, since that's harder to copy credibly and quickly |
