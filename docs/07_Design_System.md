# CodeVault — Design System

Author: Satria Divo Praditya
Companion to: UI/UX Specification

This document defines the aesthetic rules, typography, color palette, and component constraints for the CodeVault MVP. Since MVP development speed is a constraint, this system is explicitly designed to map directly to Tailwind CSS and `shadcn/ui` with zero custom CSS whenever possible.

---

## 1. Core Principles

1. **Information density over whitespace.** Developers using a desktop tool want to see data, not marketing fluff. Tables should be compact, padding should be functional.
2. **Native-feeling, not web-feeling.** Text should not be selectable unless it's a path or command to copy. Context menus should look like native desktop menus, not web dropdowns.
3. **Destructive actions must look destructive.** The user should never mistake an "Archive" button for a "Delete" button.
4. **Dark mode by default.** (With light mode support via OS preference sync).

---

## 2. Color Palette (Tailwind Tokens)

Mapped to `shadcn/ui` CSS variables for easy theming.

### Backgrounds
- `background`: `hsl(222.2 84% 4.9%)` — Dark, cool gray (slate-950)
- `surface`: `hsl(222.2 47.4% 11.2%)` — Slightly lighter for cards (slate-900)
- `surface-hover`: `hsl(217.2 32.6% 17.5%)` — Table row hover (slate-800)

### Text
- `foreground`: `hsl(210 40% 98%)` — Primary text, almost white (slate-50)
- `muted-foreground`: `hsl(215 20.2% 65.1%)` — Secondary text, metadata, paths (slate-400)

### Borders & Separators
- `border`: `hsl(217.2 32.6% 17.5%)` — Subtle dividers (slate-800)
- `input`: `hsl(217.2 32.6% 17.5%)` — Input field borders

### Action Colors (Semantic)
- `primary`: `hsl(217.2 91.2% 59.8%)` — Default actions, scans, accents (blue-500)
- `primary-foreground`: `hsl(222.2 47.4% 11.2%)` — Text on primary button (slate-900)
- `destructive`: `hsl(0 62.8% 30.6%)` — Hard deletes (red-900)
- `destructive-foreground`: `hsl(0 85.6% 86.7%)` (red-200)
- `warning`: `hsl(38 92% 50%)` — Archive, partial restore, warnings (amber-500)
- `success`: `hsl(142.1 70.6% 45.3%)` — Success states, full restore (emerald-500)

---

## 3. Typography

Targeting modern, monospace-friendly sans-serifs standard on desktop OS.

- **Sans-serif (UI):** `Inter`, fallback to system UI (`Segoe UI`, `-apple-system`)
- **Monospace (Paths, Code):** `JetBrains Mono`, fallback to `Consolas`, `Menlo`

### Type Scale

| Role | Tailwind Class | Size | Weight | Usage |
|---|---|---|---|---|
| Page Title | `text-2xl font-bold` | 24px | 700 | Top of main content area |
| Section Header | `text-lg font-semibold` | 18px | 600 | Card titles, panel sections |
| Body | `text-sm` | 14px | 400 | Default UI text |
| Metadata | `text-xs text-muted-foreground` | 12px | 400 | Dates, sizes, paths |
| Code/Path | `text-xs font-mono` | 12px | 400 | File paths, tokens |
| Big Stat | `text-3xl font-bold tracking-tight` | 30px | 700 | Dashboard number cards |

---

## 4. Layout Constraints

### Sizing & Spacing
- **Sidebar Width:** `w-64` (256px), collapses to `w-16` (64px)
- **Top Bar Height:** `h-10` (40px) — Tauri drag region (`data-tauri-drag-region`)
- **Page Content Padding:** `p-6` (24px)
- **Gap (Standard):** `gap-4` (16px) between sections/cards
- **Gap (Dense):** `gap-2` (8px) within forms/lists

### Radii
- Cards & Dialogs: `rounded-lg` (8px)
- Buttons & Inputs: `rounded-md` (6px)
- Badges: `rounded-full`

---

## 5. Component Library (shadcn/ui Mapping)

To speed up development, we use these exact `shadcn/ui` components:

### Buttons
- **Primary:** `variant="default"` — Scan, Save Settings
- **Secondary:** `variant="secondary"` — Cancel, Dismiss
- **Destructive:** `variant="destructive"` — Delete Environment
- **Outline:** `variant="outline"` — Filter dropdowns, Browse Path
- **Ghost:** `variant="ghost"` — Sidebar navigation items, table row actions

### Tables
- Use `Table` component for standard lists.
- **Rule:** Data tables (Projects, Cleanup) MUST use `table-fixed` and enforce column widths so columns don't jump when sorting.
- Use `@tanstack/react-table` for sorting/filtering state.

### Dialogs
- `AlertDialog` ONLY for destructive actions (Delete, Archive). Requires explicit click on Cancel or Confirm.
- `Dialog` for non-destructive actions (Settings, Add Root Path). Can be dismissed by clicking outside.

### Forms & Inputs
- `Input` for search bars and path entries.
- `Select` for filters (Score, Type, Sort).
- `Checkbox` for batch selection in the Cleanup table.

### Feedback
- `Toast` for non-blocking success/error (e.g. "Scan complete").
- `Progress` (progress bar) for long-running operations (Scan, Restore).
- `Badge` for Project Types and Score stars.

---

## 6. Iconography

Using `lucide-react` (standard in shadcn/ui).

- **Project Types:**
  - Node: `Box`
  - Python: `Terminal` (fallback, no python icon in lucide)
  - Rust: `Cog`
  - Multi-type: `Layers`
- **Actions:**
  - Scan: `Search` or `Radar`
  - Archive: `Archive`
  - Delete: `Trash2`
  - Restore: `Undo2`
- **Status:**
  - Success: `CheckCircle2` (success color)
  - Warning: `AlertTriangle` (warning color)
  - Error: `XCircle` (destructive color)

---

## 7. Desktop-Specific Behaviors

1. **Drag Region:** The top 40px of the window must have `data-tauri-drag-region="true"` so the user can drag the borderless window. This region must NOT contain clickable buttons (except window controls).
2. **Context Menus:** Right-clicking a project row opens a `ContextMenu` (from shadcn/ui) with quick actions: "Open in File Explorer" (via Tauri API), "Copy Path", "View Details".
3. **Selection:** UI text (labels, headers, table cells) should have `select-none` applied. Only file paths and error messages should be selectable for copying.
4. **Scrollbars:** Use custom webkit scrollbars that are thin (`w-2`), match the `surface-hover` color on hover, and disappear when not scrolling to save space.

---

## 8. The "Star Score" Component

The Smart Project Score is central to the UX.

- Displayed as 5 stars.
- **5 stars:** `text-primary` (Very active)
- **4 stars:** `text-primary` (Active)
- **3 stars:** `text-muted-foreground` (Occasional)
- **2 stars:** `text-warning` (Inactive)
- **1 star:** `text-destructive` (Archive Candidate)

*Implementation Note:* Render empty stars (`Star` icon) and filled stars (`Star` icon with fill) based on the integer value. Do not use half-stars to keep it simple.
