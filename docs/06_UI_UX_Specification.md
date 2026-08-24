# CodeVault — UI/UX Specification

Author: Satria Divo Praditya
Companion to: PRD v1.1 §7–§9, System Architecture, API Specification

Describes pages, user flows, interaction patterns, and component mapping for the MVP. Aesthetic details (colors, typography, spacing) live in `07_Design_System.md`.

---

## 1. Navigation Structure

Single-window desktop app with a persistent sidebar.

```
┌──────────────────────────────────────────────────────────────┐
│ Title Bar (drag region)                           [_][□][×] │
├────────┬─────────────────────────────────────────────────────┤
│        │                                                     │
│ 🏠     │                Page Content                         │
│ 📁     │                                                     │
│ 💾     │                                                     │
│ 🧹     │                                                     │
│ 📦     │                                                     │
│ ⚙️     │                                                     │
│        │                                                     │
│        │                                                     │
│        │                                                     │
├────────┴─────────────────────────────────────────────────────┤
│ Status Bar: Scan status / Last scan time / Potential saving  │
└──────────────────────────────────────────────────────────────┘
```

**Sidebar pages (in order):**

| Icon | Page | Description |
|------|------|-------------|
| 🏠 | Dashboard | Aggregate stats, recent activity, quick actions |
| 📁 | Projects | Full project list with filters/search |
| 💾 | Storage | Size visualization (treemap / sorted list) |
| 🧹 | Cleanup | Recommendations + active cleanup |
| 📦 | Archive | Archived projects list + restore |
| ⚙️ | Settings | Scan roots, archive path, config |

---

## 2. Page Specifications

### 2.1 Dashboard

**Purpose:** Give the user a one-glance answer to "how much space can I reclaim?"

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ DASHBOARD                                                        │
├──────────┬──────────┬──────────┬──────────┬──────────┬──────────┤
│ Projects │ Storage  │ Potential│ Inactive │ Archive  │ Languages│
│   128    │  648 GB  │  183 GB  │    54    │    31    │    12    │
│          │          │ Savings  │          │ Candidates│         │
└──────────┴──────────┴──────────┴──────────┴──────────┴──────────┘

┌──────────────────────────────────────────────────────────────────┐
│ RECOMMENDATIONS                              [View All Cleanup] │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │ 🔴 Inventory (Node, Python)                                ││
│  │ Inactive 682 days · node_modules (5.8 GB), .venv (3.2 GB) ││
│  │ [Delete node_modules] [Archive Project]                     ││
│  └─────────────────────────────────────────────────────────────┘│
│  ┌─────────────────────────────────────────────────────────────┐│
│  │ 🟡 old-dashboard (Node)                                    ││
│  │ Inactive 412 days · node_modules (2.1 GB)                  ││
│  │ [Delete node_modules] [Archive Project]                     ││
│  └─────────────────────────────────────────────────────────────┘│
│                                                                  │
└──────────────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────────────┐
│ TOP PROJECTS BY SIZE                              [View All]    │
│                                                                  │
│  Project             Type       Size       Savings   Score      │
│  ─────────────────────────────────────────────────────────────  │
│  ml-training         Python     52.4 GB    48.1 GB   ★★☆☆☆     │
│  old-backend         Node       41.2 GB    38.7 GB   ★☆☆☆☆     │
│  new-dashboard       React      22.8 GB    18.4 GB   ★★★★★     │
│  ...                                                             │
└──────────────────────────────────────────────────────────────────┘
```

**Behaviors:**
- Stat cards are clickable → navigate to relevant page
- "Potential Savings" card shows combined value from all active recommendations
- Recommendations section shows top 3 highest-saving items
- Top projects shows top 5 by size with star rating and savings column
- All data from single query: `get_dashboard_stats` + `get_recommendations(limit: 3)` + `get_projects(sort: size_desc, limit: 5)`

---

### 2.2 Projects

**Purpose:** Browse, filter, search, and inspect all detected projects.

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ PROJECTS                                                         │
│                                                                  │
│  🔍 Search projects...    [Type ▾] [Score ▾] [Sort ▾] [Scan]   │
│                                                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │ Name             Type       Size       Env Size   Score     ││
│  ├──────────────────────────────────────────────────────────────┤│
│  │ new-dashboard    React      22.8 GB    18.4 GB   ★★★★★     ││
│  │ ml-training      Python     52.4 GB    48.1 GB   ★★☆☆☆     ││
│  │ old-backend      Node       41.2 GB    38.7 GB   ★☆☆☆☆     ││
│  │ ...                                                          ││
│  └──────────────────────────────────────────────────────────────┘│
│  Showing 1–50 of 128 projects                                    │
└──────────────────────────────────────────────────────────────────┘
```

**Filters:**
- **Type:** node, python, rust, flutter, java, go, .net, multi-type
- **Score:** 1★ (Archive Candidate) through 5★ (Very Active)
- **Sort:** Name (A-Z), Size (desc), Score (desc), Recently Modified (desc)

**Behaviors:**
- Clicking a row → Project Detail slide-over panel
- Scan button → triggers `start_scan` for the currently configured roots
- Table is virtualized (`@tanstack/react-virtual`) to handle 500+ rows smoothly (NFR-003)

---

### 2.3 Storage

**Purpose:** Visualize where disk space is consumed.

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ STORAGE                                                          │
│                                                                  │
│  Total: 648 GB │ Environments: 412 GB │ Source: 236 GB          │
│                                                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │              Treemap Visualization                           ││
│  │  ┌──────────────────────┬──────────┬──────────────┐         ││
│  │  │                      │          │              │         ││
│  │  │   ml-training        │ old-     │  new-        │         ││
│  │  │   52.4 GB            │ backend  │  dashboard   │         ││
│  │  │                      │ 41.2 GB  │  22.8 GB     │         ││
│  │  │                      │          │              │         ││
│  │  ├──────────────────────┴──────────┴──────────────┤         ││
│  │  │  ...  (smaller projects)                       │         ││
│  │  └────────────────────────────────────────────────┘         ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  Breakdown by Environment Type:                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │  node_modules    218 GB  ████████████████████                ││
│  │  .venv           142 GB  ████████████                        ││
│  │  target (Rust)    31 GB  ███                                 ││
│  │  build            12 GB  █                                   ││
│  │  __pycache__       9 GB  █                                   ││
│  └──────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────┘
```

**Behaviors:**
- Treemap is built from `get_projects` data — each rectangle = one project, sized by total_size_bytes
- Hover on treemap cell → tooltip with project name, types, size, score
- Click treemap cell → navigate to project detail
- Bottom breakdown table: aggregate env sizes grouped by `kind` — built from project detail query
- ponytail: MVP uses sorted bar chart instead of treemap if treemap library adds too much weight. Upgrade to treemap when chart lib is settled.

---

### 2.4 Cleanup

**Purpose:** Show actionable cleanup recommendations with one-click delete (after confirmation).

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ CLEANUP                                                          │
│                                                                  │
│  Potential Savings: 183 GB   Inactive Projects: 54              │
│                                                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │ □  Project          Action           Size        Saving     ││
│  ├──────────────────────────────────────────────────────────────┤│
│  │ □  Inventory        Delete node_mod  9.0 GB      5.8 GB    ││
│  │ □  old-backend      Delete .venv     41.2 GB     38.7 GB   ││
│  │ □  ml-training      Delete .venv     52.4 GB     48.1 GB   ││
│  │ □  hackathon-2023   Archive          12.1 GB     12.1 GB   ││
│  │ ...                                                          ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  [Dismiss Selected]              [Clean Selected (3 items)]      │
└──────────────────────────────────────────────────────────────────┘
```

**Confirmation Flow (FR-021, FR-022, NFR-012):**

```
User clicks "Clean Selected"
    │
    ▼
┌─────────────────────────────────────────────┐
│ ⚠️ Confirm Cleanup                          │
│                                             │
│ You are about to delete the following:      │
│                                             │
│  📁 Inventory/node_modules    5.8 GB        │
│  📁 old-backend/.venv         38.7 GB       │
│  📁 ml-training/.venv         48.1 GB       │
│                                             │
│  Total to free: 92.6 GB                     │
│                                             │
│  [Cancel]              [Confirm Delete]     │
└─────────────────────────────────────────────┘
```

**Behaviors:**
- Checkbox selection for batch cleanup
- Each row shows: project name, action type, total project size, potential saving
- "Dismiss Selected" hides recommendations without acting (user intentionally ignoring)
- Confirmation dialog shows EXACT paths and EXACT sizes (NFR-012)
- No "Clean All" button for MVP (FR-021)

---

### 2.5 Archive

**Purpose:** Manage archived projects and trigger restore.

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ ARCHIVE                                                          │
│                                                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │ Project        Original Path        Archived   Size (comp)  ││
│  ├──────────────────────────────────────────────────────────────┤│
│  │ old-frontend   D:\Projects\old-...  2024-01-12  456 MB      ││
│  │ hackathon      D:\Lomba\hacka...    2024-03-08  1.2 GB      ││
│  │ ...                                                          ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  [Restore Selected]        [Delete Archive (permanently)]        │
└──────────────────────────────────────────────────────────────────┘
```

**Restore Flow (FR-028, FR-029, FR-030):**

```
User selects archive, clicks "Restore"
    │
    ▼
┌─────────────────────────────────────────────┐
│ Restore Project                             │
│                                             │
│ Destination: [D:\Projects\  ] [Browse]      │
│                                             │
│  [Cancel]              [Restore]            │
└─────────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────────┐
│ Restoring "old-frontend"...                 │
│                                             │
│ ████████████░░░░░░░░  60% Decompressing     │
│                                             │
│ Running: npm install                        │
│ > added 847 packages...                     │
│                                             │
└─────────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────────┐
│ ✅ Restore Complete                         │
│                                             │
│ Project restored to D:\Projects\old-frontend│
│ npm install completed with warnings.        │
│                                             │
│ [View Warnings]            [Done]           │
└─────────────────────────────────────────────┘
```

---

### 2.6 Settings

**Layout:**

```
┌──────────────────────────────────────────────────────────────────┐
│ SETTINGS                                                         │
│                                                                  │
│  Scan Roots                                                       │
│  ┌──────────────────────────────────────────────────────────────┐│
│  │ C:\                      Last scan: 2024-06-12  [Remove]    ││
│  │ D:\Projects              Last scan: 2024-06-12  [Remove]    ││
│  │ [+ Add Root]                                                 ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  Archive Storage                                                  │
│  ┌──────────────────────────────────────────────────────────────┐│
│  Path: C:\Users\ACER\CodeVault\Archives          [Change]       ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  Performance                                                      │
│  ┌──────────────────────────────────────────────────────────────┐│
│  Scan threads: [4 ▾]                                             ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  AI (Optional — v0.7+)                                           │
│  ┌──────────────────────────────────────────────────────────────┐│
│  Provider: [None ▾]   API Key: [••••••••]   [Test Connection]  ││
│  └──────────────────────────────────────────────────────────────┘│
│                                                                  │
│  Data                                                             │
│  ┌──────────────────────────────────────────────────────────────┐│
│  [Clear Scan Data]   [Export Settings]   [Import Settings]      ││
│  └──────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────┘
```

---

## 3. Project Detail Slide-over

Clicking a project row in Projects page or Dashboard opens a slide-over panel (not a new page).

```
┌────────────────────────────────────────┐
│ ← Back                                 │
│                                        │
│ old-backend                            │
│ Node.js · Git repo                     │
│ ★☆☆☆☆ Inactive 412 days               │
│                                        │
│ ── Storage Breakdown ──────────────── │
│ Source:        2.5 GB                  │
│ node_modules: 38.7 GB  ⚠️ Regenerable │
│ Total:        41.2 GB                  │
│                                        │
│ ── Score Breakdown ─────────────────  │
│ Git recency:     0/30   (412 days)    │
│ File modified:   2/20   (380 days)    │
│ IDE opened:      —/25   (no data)     │
│ Env freshness:   0/15   (400 days)    │
│ Build recency:   —/10   (no data)     │
│                                        │
│ ── Recommendation ─────────────────── │
│ 🟡 Delete node_modules (38.7 GB)      │
│                                        │
│ [Delete node_modules]  [Archive]       │
└────────────────────────────────────────┘
```

**Behaviors:**
- Slide-over opens from right, overlays content (400px wide)
- All data from `get_project_detail`
- Score breakdown shows each signal weight, current value, and days-since for context (Design §4)
- Missing signals shown as "—" with tooltip: "IDE recent-files not available for this IDE"
- Action buttons generate confirmation token on click → show confirmation dialog

---

## 4. Empty States (FR-compliant)

### 4.1 No Projects Found (after scan)
```
┌──────────────────────────────────────────────────┐
│          🔍 No projects found                    │
│                                                  │
│  No developer projects detected in the scanned   │
│  directories. Try scanning additional folders.   │
│                                                  │
│  [Scan a Folder]                                 │
└──────────────────────────────────────────────────┘
```

### 4.2 No Recommendations
```
┌──────────────────────────────────────────────────┐
│          ✅ Workspace is clean                    │
│                                                  │
│  All detected projects are active. No cleanup    │
│  recommendations at this time.                   │
│                                                  │
└──────────────────────────────────────────────────┘
```

### 4.3 No Archives
```
┌──────────────────────────────────────────────────┐
│          📦 No archived projects                  │
│                                                  │
│  You haven't archived any projects yet.          │
│  Archived projects are compressed and stored     │
│  separately for later restore.                   │
│                                                  │
└──────────────────────────────────────────────────┘
```

---

## 5. Responsive Behavior

CodeVault targets desktop (1280×720 minimum). No mobile.

| Breakpoint | Behavior |
|---|---|
| ≥ 1280px | Full layout as specified |
| 1024–1279px | Sidebar collapses to icons only, content fills width |
| < 1024px | Not supported — minimum resolution enforced by Tauri window config |

---

## 6. Loading & Error States

| Scenario | UI Treatment |
|---|---|
| Initial scan (no data yet) | Full-page onboarding: "Scan your first folder to get started" with CTA button |
| Scan in progress | Progress bar in Status Bar + overlay indicator on Dashboard |
| Command loading | Skeleton shimmer on affected section |
| Command error | Toast notification (top-right, auto-dismiss 5s) |
| Stale delete token (FR-022) | Dialog: "This recommendation is outdated. Re-scanning..." → new recommendation shown |

---

## 7. Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+R` | Trigger scan |
| `Ctrl+F` | Focus search bar (Projects page) |
| `Escape` | Close slide-over panel / dismiss dialog |
| `Ctrl+,` | Open Settings |
| `1`–`6` | Navigate sidebar pages (when no input focused) |
