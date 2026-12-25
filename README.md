# ATS-Android

Native Android (`arm64-v8a`) port of American Truck Simulator (1.32 assets), built on the Open Truck Sim Rust workspace.

> **Note:** Original American Truck Simulator game files (`.scs` archives) are required and are not included in this repository.

## Development Screenshots

| Main Menu | Gameplay |
| :---: | :---: |
| ![Main Menu](screenshots/menu.jpg) | ![Gameplay](screenshots/driving.jpg) |

## Android Port Highlights
- **Native Rust + Vulkan Bridge (`crates/ots-android/`):** Handles `.scs` archive loading, map sectors, 3D truck/trailer rendering, and engine audio on Android.
- **Target Hardware:** Tuned for `arm64-v8a` mobile devices and Mali GPUs.
- **Current Status:** Active development — see commits and releases for latest build progress.

## Credits & Attribution
This Android port is built on top of the upstream **Open Truck Sim** project, which provides the core Rust engine, `.scs`/map/catalog parsers, and simulation systems. Full credit for the underlying desktop engine and architecture goes to the Open Truck Sim authors and contributors.

See [`LICENSE`](LICENSE) and [`COPYRIGHT.md`](COPYRIGHT.md) for full licensing and copyright notices.
an, 99th percentile frame 5.69 ms | Same conditions |
| Truck behavior rows within 2.5% of stock | 269 of 336 | Speed, braking and turning traces recorded in the real game |
| Picture difference from the game, 12 ATS spots | mean color difference (dE) 16.2 | Lower is closer. A perfect match is 0 |
| Picture difference from the game, 54 Barstow job-route spots | mean dE 8.5 | Chase camera, sky and time pinned to match the stock stills |
| Automated tests | 1,127 | Counted 2026-12-09 |
| Oracle rows with 0 failures | 2,652,108 (959 runs) | Counted 2026-12-10 from run logs; 36 runs stopped on setup errors and are not counted |

These come from one PC. The one frame-time comparison with the stock game so far is in [docs/optimizations.md](docs/optimizations.md): stock was faster at that spot, and a run at matched settings is owed.

### How stock behavior is checked

Stock rules are read from the game once, written down as plain behavior specs, and then checked by running the original function in an emulator on a table of inputs. Our Rust code must give the same answer on every row. As of 2026-12-10, 2,652,108 rows across 959 runs finished with 0 failures, covering 35 areas from engine torque and tires to jobs, HUD, GPS and terrain. The economy tables (XP, loans, delivery window: 1,508 rows) are already tests on `main`. The oracle and the specs stay outside this repository, so the clean-room rule holds; the tests in this repository carry only the resulting tables. Details are in the [news entry](docs/news/2026-12-10.md).

### What made it faster, and what did not

[docs/optimizations.md](docs/optimizations.md) ranks the performance techniques measured on real game content so far, with the dead ends and the one frame-time comparison against stock ATS (stock was faster at that spot).
It is written for SCS engineers, modders and other engine writers. The ideas and measurements are free for anyone to use, and the performance crates may be used in open or closed software (see [COPYRIGHT.md](COPYRIGHT.md)).

### Where the code is

![Bar chart of lines of Rust per crate: wts-app 50,610, wts-world 18,821, wts-render 12,175, wts-drive 11,416, wts-audio 9,666, wts-nav 8,156, wts-save 7,855, wts-traffic-real 7,459 and 26 smaller crates 61,258 together](docs/media/code-by-crate.svg)

About 187,400 lines of Rust in 34 crates, plus about 2,500 lines of GLSL.

## What is Open Truck Sim?

- **A new engine for ATS and ETS2 content.** It reads the game's archives (HashFS `.scs`), map sectors, models, materials, textures, sound banks and definitions straight from your install.
- **Built to use every core.** The stock engine does most of its work on one CPU core. Here streaming, cooking, the simulation and audio run as jobs, and moving the rest of the frame onto the job system is active work.
- **GPU-driven.** Vulkan through `ash`, GPU culling and indirect draws.
- **Made for big maps.** 64-bit world positions with camera-relative rendering, sector streaming, and a cooked asset cache that re-converts only what changed after a game update.
- **Open to mods.** One data bus is the planned source for exact telemetry, a local API, an MCP server and mods that can replace whole systems.
- **A reimplementation, with a recompiler beside it.** This repository holds no SCS code, and only the file parsers depend on the game. A separate tool, [recomp-forge](https://github.com/finalpantasy/recomp-forge), translates your own copy of the game's Linux program into code that runs on Windows. The translated code stays on your machine. The plan is to plug this engine's renderer, loaders and tools into the recompiled game one part at a time.

## Roadmap

| Milestone | Goal |
|---|---|
| M0 | One stock-map spot renders, checked side by side with the game |
| M1 | Stream the whole ATS map with a free camera, faster than the game |
| M2 | Drive one truck with our own physics, matched to the stock game |
| M3 | Living world: day and night, sky, weather, lights, traffic, sound |
| M4 | The full game loop: jobs, trailers, economy, saves, UI, mod loading, two-player sessions |
| M5 | ATS, ETS2 and community maps merged into one world, variable map scale, editor, photo mode |

Traffic comes in two steps. First the stock AI model is finished (lane changes, right of way, revive) and checked against the game. Then an optional upgrade, `traffic_model = stock | real`, targets the most common player complaints: merges, brake checks, right of way, gridlock and fines for crashes the AI caused. Stock stays the default, and whether it ships as presets (stock, realistic, busy) is open. The draft plan is in the [news entry](docs/news/2026-12-10.md).

The order of work is parity first: the same picture at the same spot and the same truck behavior as the stock game. New looks come after that.

## Build and run

Requirements:
- Windows 11 and a recent stable Rust toolchain (edition 2024).
- The Vulkan SDK, for `glslc`. Set `VULKAN_SDK`, or set `GLSLC` to the path of `glslc`.
- A GPU with Vulkan 1.3 support.
- Your own copy of American Truck Simulator.

```
cargo build --release -p wts-app
target/release/ots probe --game "C:/path/to/American Truck Simulator" cities
target/release/ots play --game "C:/path/to/American Truck Simulator" --spot barstow
target/release/ots play --game "C:/path/to/American Truck Simulator" --city las_vegas --trailer --traffic
```

Set `WTS_GAME` to the game folder to leave out `--game`. The first run cooks the game's assets into a cache under `%LOCALAPPDATA%\OpenTruckSim\cache` (set `OTS_CACHE_ROOT` to use another folder), which takes a while. Later runs read the cache.

Keys in `ots play`:

| Key | Action |
|---|---|
| W / S, A / D | Throttle and brake, steer |
| 1, 2, 9 | Cab camera, camera behind the truck, next camera. The mouse looks around in the cab |
| Left Shift / Left Ctrl | Range up, down |
| Space | Parking brake |
| P | Wipers |
| T | Couple or uncouple the trailer |
| J | Job list (Barstow): arrows choose, Enter takes the job |
| L | Light switch: parking, low beam, off |
| K, [ ], F, H | High beam, turn signals, hazards, horn |
| C, 0, - | Cruise control, set speed up, down |
| E | Engine off, start |
| B, ; and ' | Engine brake (held), retarder up, down |
| 3 to 8 | Top, roof, window, bumper, wheel and roadside cameras |
| . / , and / | Clock forward and back 30 minutes, run or stop the clock |
| M, F5 | World map, map zoom |
| F1 | Key list |
| F7, F9 | Back on the road, next city |
| F3, F8 | Frame time, collision view |
| F10, F11 | Save a picture, sound on or off |

The keys follow the stock game's defaults; `docs/controls.md` has the full table and the gamepad layout.

Run `ots` with no arguments to see all commands.

## Questions

**Is this a mod for ATS or ETS2?**
No. It is a separate program that reads the game's files. It does not change your install or your saves.

**Do I need to own American Truck Simulator or Euro Truck Simulator 2?**
Yes. The engine ships no maps, trucks or other game content. It reads them from the copy you bought.

**Can I play it now?**
You can drive around the ATS map with traffic and a trailer, start a career the stock way, and take cargo jobs from the desktop's Quick Job screen or from the Barstow list (press J). Careers are saved in the stock format in Open Truck Sim's own folder (`%LOCALAPPDATA%\OpenTruckSim`); your game's profiles are never touched. Only some yards accept a delivery so far, and the pictures above list faults you will see.

**Will my ATS and ETS2 map mods work?**
That is the goal for M5: stock maps and community map mods loaded into one world. It does not work yet.

**Is there multiplayer, telemetry or an API?**
They are planned and designed in from the start. See the owner's list in [docs/goal.md](docs/goal.md).

**Does it use code from the games?**
The repository contains no game code. File formats come from public sources such as the SCS modding wiki. An optional translator (`wts-translate`) rebuilds selected functions from **your own copy** of the game when you build, finds them by fingerprint, and checks them bit for bit against the game. The generated code is never committed. Without a game folder at build time, the engine uses its own implementations.

**Why are the crates called `wts-*` when the program is `ots`?**
The project was first called World Truck Sim. The crate names stayed.

## Contributing

The repository holds no game code: no decompiled or translated functions, no pseudo-code from decompilers, and no addresses or byte patterns from the game executables. The translator is public, its fingerprint list holds only hashes, lengths and role names, and its output is built from the player's copy and never committed. Read [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md) before you send a change. Every tool in the repo is Rust.

## License

[GNU GPL version 3](LICENSE), with an extra permission for mods in [COPYRIGHT.md](COPYRIGHT.md). You may use, change and share it. If you release a changed version, you release its source under the same license, so improvements can be merged back here. Mods that only use the mod API can carry any license.

## Support

If you want to see this engine reach M5, you can support its development.

[![Support on Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20Open%20Truck%20Sim-FF5E5B?logo=ko-fi&logoColor=white)](https://ko-fi.com/finalpantasy)
[![Follow on X](https://img.shields.io/badge/X-Follow-000000?logo=x&logoColor=white)](https://x.com/final_pantasy)

American Truck Simulator, Euro Truck Simulator 2 and all game content are trademarks and property of SCS Software.
