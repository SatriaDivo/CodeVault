# 💾 CodeVault

<div align="center">

<img src="https://upload.wikimedia.org/wikipedia/commons/e/eb/Windows_95_logo.png" width="100" alt="Windows 95 Logo" />

<h1>CodeVault</h1>

<p><em>Manage your code. Reclaim your storage.</em></p>

<p>
  <strong>Developer Workspace Intelligence Platform</strong>
</p>

</div>

---

## 💾 Overview

**CodeVault** is a developer-focused workspace management tool designed to help you understand, clean, and organize the projects stored on your machine.

Developers often accumulate dozens or even hundreds of projects over time. These projects can leave behind large amounts of regenerable data such as `node_modules`, Python virtual environments, Rust build artifacts, Flutter caches, and package caches.

Instead of treating your disk as a collection of anonymous files, CodeVault understands the **structure and activity of your development workspace**.

It scans your projects, identifies their ecosystems, analyzes their activity, estimates their storage impact, and provides intelligent recommendations for cleanup or archiving.

All of this is wrapped in a fast, lightweight desktop application inspired by the nostalgic **Windows 95 / classic Win32 aesthetic**.

---

## ✨ Key Features

### 🔍 Intelligent Workspace Scanning

Scan your development directories and automatically identify different project ecosystems, including:

* Node.js
* Python
* Rust
* Flutter / Dart
* And other supported development environments

CodeVault analyzes project structures to identify source code, dependencies, build artifacts, caches, and other generated data.

---

### 🧠 Smart Project Scoring

CodeVault evaluates project activity and generates an activity score to help determine whether a project is:

* 🟢 Active
* 🟡 Inactive
* 🟠 Stale
* 🔴 Potentially Abandoned

The score can be used to generate recommendations for cleanup, review, or archival.

---

### 🧹 Smart Cleanup

Recover disk space by safely removing **regenerable development artifacts** without deleting your source code.

Examples include:

```text
node_modules/
.venv/
target/
build/
dist/
```

CodeVault is designed around the principle:

> **Delete what can be regenerated, preserve what cannot.**

Cleanup recommendations are presented before destructive operations so users remain in control of what gets removed.

---

### 📦 Smart Archive & Restore

> **Work in Progress**

Archive projects that are no longer actively used while preserving their contents for future restoration.

Planned capabilities include:

* Project archival
* Compressed storage
* Project metadata preservation
* One-click restore
* Archive browsing
* Archive size analysis

---

### 💽 Storage Intelligence

Understand where your development storage is going.

CodeVault can identify storage-heavy areas such as:

```text
node_modules/
.venv/
target/
.gradle/
.dart_tool/
package caches
build artifacts
```

This allows developers to prioritize cleanup based on actual storage impact rather than blindly deleting files.

---

### ⚡ Fast & Lightweight

CodeVault is built with a native Rust backend and optimized filesystem traversal to handle large development workspaces efficiently.

The backend uses:

* **Rust** for native performance
* **Tauri v2** for the desktop runtime
* **jwalk** for parallel directory traversal
* **SQLite** for local application data

The goal is to keep CodeVault lightweight while still being capable of scanning large workspaces.

---

## 🖥️ Interface

CodeVault intentionally uses a nostalgic **Windows 95 / classic Win32-inspired interface**.

The interface combines:

* Pixel-inspired visual design
* Classic window layouts
* Retro buttons and controls
* Compact information panels
* Developer-oriented dashboards

The retro aesthetic is not only visual—it is part of CodeVault's identity.

---

## 🏗️ Architecture

```text
┌─────────────────────────────────────────────┐
│                 CodeVault UI                │
│                                             │
│        React + TypeScript + Tailwind        │
└──────────────────────┬──────────────────────┘
                       │
                       │ Tauri v2
                       ▼
┌─────────────────────────────────────────────┐
│              Rust Application Core          │
│                                             │
│  ┌────────────┐  ┌────────────┐             │
│  │ Workspace  │  │ Project    │             │
│  │ Scanner    │  │ Analyzer   │             │
│  └────────────┘  └────────────┘             │
│                                             │
│  ┌────────────┐  ┌────────────┐             │
│  │ Cleanup    │  │ Archive    │             │
│  │ Engine     │  │ Engine     │             │
│  └────────────┘  └────────────┘             │
│                                             │
│             jwalk + Rust FS APIs             │
└──────────────────────┬──────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────┐
│                   SQLite                    │
│                                             │
│  Projects • Scans • Activity • Recommendations│
└─────────────────────────────────────────────┘
```

---

## 🛠️ Tech Stack

| Layer                | Technology               |
| -------------------- | ------------------------ |
| Frontend             | React                    |
| Language             | TypeScript               |
| Styling              | Tailwind CSS             |
| Desktop Runtime      | Tauri v2                 |
| Backend              | Rust                     |
| Filesystem Traversal | jwalk                    |
| Database             | SQLite                   |
| SQLite Driver        | rusqlite                 |
| UI Style             | Windows 95 / Win32 Retro |

---

## 📋 Requirements

Before running CodeVault, make sure the following are installed:

* [Node.js](https://nodejs.org/)
* [Rust](https://www.rust-lang.org/)
* Tauri v2 prerequisites for your operating system

For Tauri requirements, see the official documentation:

https://v2.tauri.app/start/prerequisites/

---

## 🚀 Getting Started

### 1. Clone the Repository

```bash
git clone https://github.com/yourusername/codevault.git
cd codevault
```

### 2. Install Frontend Dependencies

```bash
npm install
```

### 3. Start Development Mode

```bash
npm run tauri dev
```

CodeVault should now launch as a native desktop application.

---

## 📦 Building for Production

To create a production build:

```bash
npm run tauri build
```

The generated application bundles can be found inside the Tauri build output directory.

---

## 🔐 Safety Philosophy

CodeVault is designed around a **non-destructive-by-default** philosophy.

The application should distinguish between:

### 🟢 Safe to Regenerate

Examples:

```text
node_modules/
.venv/
target/
build/
dist/
```

### 🔵 User Source

Examples:

```text
src/
lib/
app/
components/
README.md
package.json
Cargo.toml
```

### 🟠 User Data

Examples:

```text
.env
database files
uploads/
assets/
configuration files
```

CodeVault should never assume that every large directory is safe to delete.

Before performing cleanup, the application should provide enough information for the user to understand **what will be removed and how much storage will be recovered**.

---

## 🗺️ Roadmap

* [x] Workspace scanning
* [x] Project detection
* [x] Project ecosystem identification
* [x] Storage analysis
* [x] Basic cleanup recommendations
* [x] Advanced activity scoring
* [x] Smart cleanup execution
* [x] Project archive
* [x] Project restore
* [x] Archive compression
* [x] Package cache analysis
* [x] Duplicate dependency detection
* [x] Advanced storage analytics
* [x] Scheduled workspace scans
* [x] Cleanup history
* [x] Configurable cleanup policies

---

## 📸 Screenshots

> Screenshots will be added as the interface develops.

---

## 🤝 Contributing

Contributions, ideas, bug reports, and feature requests are welcome.

If you would like to contribute:

1. Fork the repository.
2. Create a feature branch.
3. Make your changes.
4. Test the application.
5. Open a pull request.

Please make sure your changes follow the existing project architecture and coding conventions.

---

## 👨‍💻 Author

**Satria Divo Praditya**

---

## 📜 License

CodeVault is open-source software licensed under the **MIT License**.

See the `LICENSE` file for more information.

---

<div align="center">

**CodeVault**

*Manage your code. Reclaim your storage.*

</div>
