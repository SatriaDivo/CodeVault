<div align="center">
  <h1>CodeVault</h1>
  <p>A lightning-fast, retro Win32-style disk cleanup utility for developers.</p>
</div>

## 💾 Overview
CodeVault is an ultra-fast project scanner and disk cleanup utility built with **Tauri v2**, **Rust**, and **React**. It scours your hard drive for heavy project environments (\
ode_modules\, \.venv\, \.next\, \	arget\, etc.) and helps you reclaim gigabytes of disk space with a single click—all wrapped in a nostalgic, authentic Windows 9x graphical user interface.

## ⚡ Features
- **Blazing Fast Scanning:** Powered by Rust's \jwalk\ (multi-threaded directory traversal) and a high-performance SQLite backend.
- **Smart Detection:** Automatically detects React/Node, Python, Rust, Flutter, and other environments.
- **Retro Win32 UI:** Pixel-perfect Windows 95/98 aesthetics built with Tailwind CSS.
- **Actionable Cleanup:** Safely deletes massive environment folders while preserving your source code.
- **Real-Time Telemetry:** Monitors scanning speed and elapsed time right in the UI.

## 🛠️ Tech Stack
- **Frontend:** React, TypeScript, Tailwind CSS
- **Backend:** Rust, Tauri v2 API
- **Database:** SQLite (Rusqlite)

## 🚀 Getting Started

### Prerequisites
Make sure you have installed:
- [Node.js](https://nodejs.org/)
- [Rust](https://www.rust-lang.org/)

### Installation
1. Clone the repository:
   \\\ash
   git clone https://github.com/yourusername/codevault.git
   cd codevault
   \\\
2. Install dependencies:
   \\\ash
   npm install
   \\\
3. Run the application in development mode:
   \\\ash
   npm run tauri dev
   \\\

### Building for Production
To build a standalone executable for your operating system:
\\\ash
npm run tauri build
\\\

## 📜 License
This project is open-source and available under the MIT License.
