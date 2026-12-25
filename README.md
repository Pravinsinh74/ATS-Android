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

## Workspace Overview
- `crates/ots-android/` — Android native library bridge, truck rendering, and world systems
- `crates/rw-hashfs/` — `.scs` HashFS archive reader
- `crates/rw-scsmap/` — Map sector parser
- `crates/rw-catalog/` — Game definition, prefab, and model catalogs
- `crates/wts-audio/` — Audio decoding and playback backend

## Credits & Attribution
**ATS-Android** is built on top of the upstream **Open Truck Sim** project. Full credit for the core Rust engine, file format parsers, Vulkan renderer architecture, and simulation work belongs to the Open Truck Sim authors and contributors.

## License
Distributed under the same license as Open Truck Sim. See [`LICENSE`](LICENSE) and [`COPYRIGHT.md`](COPYRIGHT.md) for full copyright and licensing terms.
