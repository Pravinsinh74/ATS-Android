# ATS-Android

Native Android (`arm64-v8a`) port of **American Truck Simulator** (1.32 assets), powered by the open-source Rust and Vulkan **Open Truck Sim** engine.

> **Disclaimer:** This repository contains engine and port source code only. You must provide your own legally obtained American Truck Simulator (`.scs`) game files. American Truck Simulator is a trademark of SCS Software; this project is an independent, unofficial port and is not affiliated with SCS Software.

## Features & Progress
- **Native Rust + Vulkan Bridge (`crates/ots-android/`):** Runs core world loading, truck rendering, and simulation directly on `arm64-v8a` Android devices, including Mali GPUs.
- **Original Asset Support:** Parses original ATS 1.32 `.scs` archives, map sectors, 3D truck/cab models, and textures.
- **Audio:** Gapless engine audio playback on Android.
- **Mobile Experience (WIP):** Ongoing work toward stock-style ATS menus, touch controls, improved terrain rendering, and mobile GPU optimization.

## Development Screenshots

*Development screenshots coming soon.*

<!--
Once you upload images to a `screenshots/` folder in this repo, remove the comment tags above and below this block and update the filenames:

| Main Menu | In-Cab Driving |
| :---: | :---: |
| ![Main Menu](screenshots/menu.jpg) | ![In-Cab Driving](screenshots/driving.jpg) |
-->

## AI Usage & Development Disclosure

This Android port is developed **phone-first (without a PC)** with heavy use of AI coding agents, AI chat assistants, and cloud CI builds. All testing, direction, asset verification, and on-device debugging are performed manually on Android hardware, while code generation, refactoring, and build troubleshooting are AI-assisted.

### AI Tools & Models Used
- **Google Antigravity:** Primary agentic coding environment used for multi-file Rust (`crates/ots-android/`), Android Kotlin/JNI integration, C-ABI bridge fixes, Vulkan/Mali GPU troubleshooting, and Gradle configuration.
- **Google Gemini (`Gemini 4 Neon` & `Gemini Helium`):** Used for debugging build/runtime logs, mobile performance tuning, GitHub Actions CI workflows, repository management, and documentation.
- **GitHub Actions:** Automated cloud compilation of `arm64-v8a` Android APKs.

*(If other tools or models such as OpenAI Codex CLI or Claude are used in future commits, they will be noted here and in commit history.)*

## Workspace Overview
- `crates/ots-android/` — Android native library bridge, truck rendering, and world systems
- `crates/rw-hashfs/` — `.scs` HashFS archive reader
- `crates/rw-scsmap/` — Map sector parser
- `crates/rw-catalog/` — Game definition, prefab, and model catalogs
- `crates/wts-audio/` — Audio decoding and playback backend

## Credits & Attribution
**ATS-Android** is built on top of the upstream **[Open Truck Sim](https://github.com/finalpantasy/open-truck-sim)** project by `finalpantasy`. Full credit for the core Rust engine, `.scs`/map/catalog parsers, Vulkan renderer architecture, and simulation systems belongs to the Open Truck Sim authors and contributors.

## License
Distributed under the same license as Open Truck Sim. See [`LICENSE`](LICENSE) and [`COPYRIGHT.md`](COPYRIGHT.md) for full copyright and licensing terms.
