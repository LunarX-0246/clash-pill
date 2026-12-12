<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="clash-pill icon" width="84" height="84" />

# clash-pill

**A Lightweight Dual-Mode Frosted-Glass Desktop Companion Widget for Clash Verge Rev (Mihomo Core) on Windows**

[![License: MIT](https://img.shields.io/badge/License-MIT-22c985.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078d4.svg)](#installation)
[![Built with Tauri v2](https://img.shields.io/badge/Built%20with-Tauri%20v2-ffc131.svg)](https://v2.tauri.app/)

[简体中文](README.md) · English · [Development Guide (ZH)](docs/DEVELOPMENT.md) · [Changelog](CHANGELOG.md)

</div>

---

## Preview

| Dynamic Island Mode (Top-Center Dock) | Side Card Mode (Free Drag & Edge Snap) |
| :---: | :---: |
| ![Pill Mode Preview](docs/images/preview-pill.jpg) | ![Side Mode Preview](docs/images/preview-side.jpg) |

---

## Features

- **Dual-Mode Single-Shell Morphing UI**
  - **Pill Mode (Locked Top-Center)**: Ultra-slim borderless frosted capsule with adjustable vertical top offset (`0–120px`, default `32px` to clear browser tabs), displaying status light, `Proxy` & `TUN` badges, fixed-width live proxy speeds with bold SVG arrows, and remaining quota ring; smoothly expands downward into a 2-row horizontal control island.
  - **Side Micro-Card Mode (`162 × 54px`)**: Compact dual-row frosted micro-card (status + `Proxy`/`TUN` badges on top, live upload/download speeds below) supporting free drag, left/right edge snapping, and position persistence. Anchors to the **top-right corner** when docked right or floating freely (and top-left when docked left) to expand smoothly inward into a 4-section vertical card.
  - **Flicker-Free Click-Through Window Engine**: Fixed transparent canvas (`680 × 568`) paired with a lock-free Win32 cursor hit-test watcher (`set_ignore_cursor_events`) and `WS_EX_TOOLWINDOW`, eliminating WebView2 resize flicker while keeping all transparent outer areas 100% click-through.
  - **Flexible Interaction & Crisp Scaling**: Selectable **Hover** or **Click** expand trigger, outside-click dismissal for Settings, Light (default) / Dark themes, glass opacity slider, and **3-level native WebView2 DirectWrite vector UI scaling** (`Compact` / `Normal` / `Large`).
- **Zero-Config Clash Verge Rev Integration**
  - Connects directly to Clash Verge Rev's Windows **Named Pipe** (`\\.\pipe\verge-mihomo` and sidecar pipes) with automatic fallback to HTTP External Controller + manual override.
  - **Conflict-Free Dual-Track Sync**: Watches OS System Proxy changes via zero-polling Win32 Registry notifications (`RegNotifyChangeKeyValue`) and reads true TUN state from Mihomo `/configs`. Automatically bridges all 5 Clash Verge Rev hotkeys (`verge.yaml`) for 100% UI/tray/core synchronization, with optimistic locks preventing toggle bounce.
- **Live Proxy Traffic & Multi-Subscription Quota**
  - Real-time upload/download throughput (`K/s` minimum unit, auto-scaling to `M/s` & `G/s`) via Mihomo `/traffic` WebSocket with exponential backoff reconnect.
  - Strictly **read-only** monitoring of `profiles.yaml` for subscription usage progress bar, remaining percentage ring, and expiration date (gracefully hides when unavailable).
  - Supports **read-only live `Subscription-Userinfo` header refresh** (`↻` on hover, optional `30m / 60m` auto-refresh, direct + local proxy fallback without ever editing Clash Verge Rev files) and an inline **multi-subscription quota overview drawer** (`1/N ▾`) with per-profile or one-click "Refresh All".
- **Lightweight & Native Windows Experience**
  - Built with **Tauri v2 + Rust + React + Framer Motion**, hidden from Taskbar & `Alt+Tab`, native System Tray menu, Auto-Start, single-instance lock, and tiny installer/portable builds.

---

## Installation

Download the latest release from [GitHub Releases](https://github.com/LunarX-0246/clash-pill/releases):

- **Installer**: `clash-pill_x.x.x_x64-setup.exe`
- **Portable**: `clash-pill_x.x.x_x64-portable.zip`

### Recommended Sync Tip (5-Hotkey Native Sync)
In Clash Verge Rev → **Settings → Hotkeys**, enable global hotkeys and bind shortcuts for **Rule**, **Global**, **Direct**, **Toggle System Proxy**, and **Toggle TUN Mode**. `clash-pill` automatically detects all 5 bindings in `verge.yaml` and triggers Clash Verge Rev natively for 100% UI/tray/Proxy Guard/core synchronization.

---

## Build from Source

Prerequisites: Windows 10/11, Node.js 20+, Rust (MSVC toolchain), and Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/LunarX-0246/clash-pill.git
cd clash-pill
npm install
npm run tauri:dev     # Development mode
npm run tauri:build   # Production NSIS installer & binary
```

---

## License

Licensed under the [MIT License](LICENSE).
