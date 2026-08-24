# Product Requirements Document (PRD)
# CodeVault

| | |
|---|---|
| **Version** | 1.1 |
| **Author** | Satria Divo Praditya |
| **Status** | Draft |
| **Target Platform** | Windows (MVP) → macOS → Linux |
| **Product Type** | Desktop Application |

---

## 1. Overview

### 1.1 Product Name
**CodeVault**

### 1.2 Tagline
*Manage your code. Reclaim your storage.*

### 1.3 Vision
CodeVault adalah aplikasi desktop yang membantu developer mengelola seluruh workspace mereka secara cerdas — mulai dari mendeteksi proyek, environment, package, dan cache, hingga memberikan rekomendasi pembersihan dan pengarsipan berdasarkan aktivitas proyek.

CodeVault bukan sekadar *disk cleaner*, melainkan **Developer Workspace Intelligence Platform**.

### 1.4 Problem Statement
Developer sering memiliki puluhan hingga ratusan proyek yang tersebar di berbagai kategori (AI, Web, Research, Kuliah, Freelance, Hackathon, dsb). Seiring waktu, hal ini menimbulkan masalah nyata:

- SSD/storage penuh
- `node_modules` berukuran sangat besar dan berulang di banyak proyek
- Banyak `.venv` / virtual environment yang tidak terpakai
- Cache dari npm, pip, pnpm, cargo, gradle menumpuk
- Proyek lama terlupakan dan tidak pernah dibuka lagi
- Developer tidak tahu proyek mana yang masih aktif
- Developer takut menghapus folder karena khawatir proyek jadi rusak

Saat ini **belum ada aplikasi yang memahami workspace developer secara menyeluruh** — kebanyakan disk cleaner hanya melihat ukuran folder tanpa memahami konteks proyek.

### 1.5 Solution
CodeVault melakukan:

1. Scan seluruh workspace
2. Mengenali berbagai jenis proyek (bahasa & tooling)
3. Menghitung ukuran environment, package, dan cache
4. Menentukan status aktif/tidak aktif proyek
5. Memberikan rekomendasi berbasis skor aktivitas
6. Smart Cleanup
7. Smart Archive
8. One-Click Restore

---

## 2. Target Users

### 2.1 Primary
- Frontend Developer
- Backend Developer
- Fullstack Developer
- AI Engineer / ML Engineer
- DevOps Engineer
- Mobile Developer

### 2.2 Secondary
- Mahasiswa
- Bootcamp Student
- Freelancer
- Open Source Contributor

---

## 3. Goals

### 3.1 Business Goal
Menjadi aplikasi standar untuk manajemen workspace developer.

### 3.2 User Goal
Developer dapat mengetahui:

- Proyek apa saja yang dimiliki
- Proyek mana yang memakan storage terbesar
- Proyek mana yang aman untuk dibersihkan
- Cara menghemat storage hanya dengan beberapa klik

---

## 4. Success Metrics

| Metric | Deskripsi |
|---|---|
| Disk space recovered | Total storage yang berhasil dibersihkan |
| Average cleanup size | Rata-rata ukuran pembersihan per sesi |
| Number of scanned projects | Total proyek terdeteksi |
| Number of archived projects | Total proyek yang diarsipkan |
| Restore success rate | Persentase restore yang berhasil tanpa error |
| Daily Active Users (DAU) | Pengguna aktif harian |
| Monthly Active Users (MAU) | Pengguna aktif bulanan |

---

## 5. MVP Scope

### 5.1 Included
- ✅ Workspace Scanner
- ✅ Project Detection
- ✅ Storage Analyzer
- ✅ `node_modules` Detection
- ✅ Python `venv` Detection
- ✅ Smart Recommendation
- ✅ Cleanup
- ✅ Archive
- ✅ Restore

### 5.2 Excluded (Future)
- ❌ Cloud Sync
- ❌ AI Chat
- ❌ Team Workspace
- ❌ Extension Marketplace

---

## 6. Supported Technologies (MVP)

| Ecosystem | Manifest File(s) | Environment/Cache Folder |
|---|---|---|
| JavaScript (npm/pnpm/yarn/bun) | `package.json` | `node_modules` |
| Python | `requirements.txt`, `pyproject.toml` (poetry/pipenv) | `.venv`, `venv`, `env`, `__pycache__` |
| Java | `pom.xml`, `build.gradle` | `.gradle`, `target` (Maven) |
| Rust | `Cargo.toml` | `target`, cargo registry cache |
| Flutter | `pubspec.yaml` | `.pub-cache`, `build` |
| Go | `go.mod` | `go/pkg`, module cache |
| .NET | `*.sln`, `*.csproj` | NuGet cache |

---

## 7. Core Features

### 7.1 Workspace Scanner
Scan direktori target: `C:\`, `D:\`, `E:\`, atau custom folder pilihan pengguna.

Scanner mendeteksi jenis proyek berikut:
- Git Project
- Node Project
- Python Project
- Flutter Project
- Rust Project
- Java Project
- Go Project

### 7.2 Project Detection
Mendeteksi proyek berdasarkan manifest file, antara lain:
`package.json`, `requirements.txt`, `pyproject.toml`, `Cargo.toml`, `pom.xml`, `build.gradle`, `pubspec.yaml`, `go.mod`, `*.sln`.

### 7.3 Storage Analyzer
Menampilkan breakdown ukuran storage per proyek.

**Contoh:**

| Item | Ukuran |
|---|---|
| AI Chatbot (Total) | 14 GB |
| — `node_modules` | 4 GB |
| — `.venv` | 5 GB |
| — Dataset | 4 GB |

### 7.4 Environment Detection
Mendeteksi folder environment/cache seperti:
`node_modules`, `.venv`, `venv`, `env`, `dist`, `build`, `target`, `.gradle`, `.cache`, `__pycache__`.

### 7.5 Smart Project Score
CodeVault memberikan skor aktivitas proyek berdasarkan kombinasi sinyal berikut:
- Aktivitas Git (commit terakhir)
- Waktu terakhir dibuka
- Waktu modifikasi terakhir
- Recent files di IDE
- Update environment/dependency
- Riwayat build

**Skala skor:**

| Skor | Status |
|---|---|
| ★★★★★ | Very Active |
| ★★★★☆ | Active |
| ★★★☆☆ | Occasional |
| ★★☆☆☆ | Inactive |
| ★☆☆☆☆ | Archive Candidate |

### 7.6 Smart Recommendation
Sistem memberikan rekomendasi otomatis berdasarkan skor dan status proyek.

**Contoh:**

| Field | Value |
|---|---|
| Project | Inventory |
| Status | Inactive — unused 682 days |
| Recommendation | Delete `node_modules` |
| Potential Saving | 5.8 GB |

### 7.7 Cleanup
One-click cleanup untuk:
- Menghapus `node_modules`
- Menghapus `.venv`
- Menghapus cache
- Menghapus build folder

### 7.8 Archive
Alur kerja archive:

`Project → Delete Environment → Compress → Move → Archive`

### 7.9 Restore
Jika proyek dibuka kembali, sistem melakukan restore otomatis sesuai jenis proyek:

`Restore → npm install / pip install / cargo build / flutter pub get`

---

## 8. Dashboard (Contoh Tampilan)

| Metric | Value |
|---|---|
| Projects | 128 |
| Languages | 12 |
| Storage | 648 GB |
| Potential Saving | 183 GB |
| Inactive Projects | 54 |
| Archive Candidates | 31 |

---

## 9. UI Pages

| Halaman | Deskripsi |
|---|---|
| Dashboard | Ringkasan seluruh workspace |
| Projects | Daftar seluruh proyek |
| Storage | Visualisasi storage |
| Cleanup | Rekomendasi pembersihan |
| Archive | Daftar proyek yang telah diarsipkan |
| Restore | Restore proyek dari archive |
| Settings | Pengaturan aplikasi |

---

## 10. Tech Stack & Architecture Decision

| Layer | Teknologi | Rationale |
|---|---|---|
| Desktop Shell | **Tauri v2** | Ringan (~15 MB binary), hemat RAM (menggunakan WebView OS), IPC aman via permission capabilities. |
| Frontend | **React + TypeScript + Tailwind CSS** | Ekosistem data-table & dashboard matang (`@tanstack/react-table`, `@tanstack/react-virtual`, Lucide icons). |
| Backend Core | **Rust** | Memory safety mutlak (mencegah bug manipulasi path saat cleanup/delete), multithreading tinggi (`rayon`, `jwalk`), zero-cost abstraction. |
| Database | **SQLite (WAL Mode)** | Local-first, ACID-compliant, performa tinggi untuk concurrent read/write tanpa network overhead. |
| Compression | **Zstandard (`zstd-rs`)** | Rasio kompresi tinggi dan dekompresi sangat cepat untuk source code. |

### 10.1 Comparative Analysis (Why Tauri v2 + Rust + React?)
- **vs. Pure C/C++**: C sangat cepat tetapi rawan *memory safety bugs* (buffer overflow/use-after-free) yang berbahaya pada operasi manipulasi file/penghapusan folder. GUI di C juga rumit dan berat (Qt/Win32). Rust memberikan performa setara C dengan *compile-time safety*.
- **vs. Flutter Desktop**: Flutter menggunakan model konkurensi berbasis *Isolates* dengan overhead serialisasi data, serta ekosistem komponen desktop data-table belum sematang React. Tauri memisahkan scanning multi-thread sejati di Rust dan UI fleksibel di React.
- **vs. Electron**: Electron membundel seluruh browser Chromium dan Node.js runtime (>120 MB installer, konsumsi RAM ratusan MB). Tauri v2 jauh lebih ramping dan aman.

---

## 11. Architecture

```
UI (React + Tailwind + Lucide)
 ↓ (Tauri IPC invoke / listen)
Rust Command Layer
 ↓
Rust Core Engines (Scanner, Analyzer, Cleanup, Archive/Restore)
 ↓
SQLite (codevault.db - WAL Mode) & Local Filesystem
```

---

## 12. Folder Structure

```
CodeVault/
├── src-tauri/                  # Rust Backend & Tauri Core
│   ├── src/
│   │   ├── commands/           # Tauri IPC handlers (scan, projects, cleanup, archive)
│   │   ├── db/                 # SQLite connection, migrations, and queries
│   │   ├── engines/            # Core business engines
│   │   │   ├── scanner/        # Directory walker, manifest & env detector
│   │   │   ├── analyzer/       # Score calculator & recommendation generator
│   │   │   ├── cleanup/        # Safe deletion & audit logger
│   │   │   └── archive/        # zstd compression, snapshot, and restore logic
│   │   ├── models/             # Shared data models & IPC types
│   │   ├── lib.rs              # Tauri builder & plugin registration
│   │   └── main.rs             # Application entry point
│   ├── capabilities/           # Tauri v2 security & permission manifests
│   ├── Cargo.toml              # Rust crate dependencies
│   └── tauri.conf.json         # Tauri v2 window & build configuration
├── src/                        # React Frontend
│   ├── assets/                 # Static assets & icons
│   ├── components/             # Reusable UI components (Tables, Modals, Cards)
│   │   ├── common/
│   │   └── layout/             # TitleBar, Sidebar, StatusBar
│   ├── hooks/                  # Custom React hooks (IPC, queries)
│   ├── lib/                    # Utilities, formatters, and Tauri bridge
│   ├── pages/                  # Application views (Dashboard, Projects, Storage, Cleanup, Archive, Settings)
│   ├── types/                  # TypeScript interface definitions
│   ├── App.tsx                 # Root router & layout
│   ├── main.tsx                # React DOM entry point
│   └── index.css               # Tailwind CSS and Design System tokens
├── docs/                       # Project Documentation & Specifications
├── package.json                # Frontend dependencies & scripts
├── tsconfig.json               # TypeScript configuration
├── vite.config.ts              # Vite bundler configuration
└── tailwind.config.js          # Tailwind CSS theme tokens
```

---

## 13. Future Roadmap

| Version | Milestone |
|---|---|
| v1 | Workspace Scanner (MVP) |
| v1.5 | AI Recommendation |
| v2 | Git Analytics |
| v2.5 | VSCode Extension |
| v3 | Cloud Sync |
| v4 | Team Workspace |
| v5 | Full Developer Workspace Intelligence Platform |

---

## 14. Competitive Advantage

| Existing Tools | CodeVault |
|---|---|
| Hanya melihat ukuran folder | Memahami struktur proyek |
| Tidak mengenali environment | Mengenali environment lintas bahasa |
| Tidak ada rekomendasi | Smart Recommendation |
| Tidak tahu proyek aktif | Project Activity Score |
| Tidak ada restore | One-Click Restore |
| Tidak ada archive | Smart Archive |
| Tidak ada insight | AI Workspace Intelligence |

---

## 15. Open Risks & Considerations
*(Ditambahkan — belum ada di draft sebelumnya, perlu direview)*

- **Risiko penghapusan tidak sengaja**: perlu safeguard (confirmation dialog, trash/undo window) sebelum delete permanen.
- **Akurasi Smart Project Score**: perlu validasi dengan data real agar rekomendasi tidak salah menandai proyek aktif sebagai "archive candidate".
- **Cross-platform path handling**: Windows, macOS, dan Linux punya struktur path dan permission berbeda — perlu ditangani di scanner engine.
- **Performance pada workspace besar**: scan ratusan proyek dengan ribuan file harus tetap responsif (perlu indexing/caching, bukan full re-scan tiap kali).
- **Restore reliability**: `npm install` / `pip install` dsb bisa gagal karena versi dependency sudah deprecated — perlu fallback/error handling yang jelas ke user.
- **Privasi/keamanan**: jika fitur AI (OpenAI/Anthropic) digunakan, perlu kejelasan data apa yang dikirim ke luar (nama file/proyek vs isi source code).
