# Bevy ecosystem crates without Bevy's renderer (2026-12-07)

Question: which crates can we take for work not started or done poorly, without Bevy's app or renderer.
Nothing was added or built. Evidence: Bevy 0.19 and 0.20 release notes, the crate sources in the local cargo registry
(bevy_ecs 0.20.1 Cargo.toml read), docs.rs/crates.io searches, and our code. Dependency counts and compile times below are
NOT measured; a spike must measure them before any adoption (a hypothesis, per the ledger rules).

State of play: Bevy 0.17 (2025-09-30), 0.18 (2026-01-13), 0.19 (2026-06-19), 0.20 (2026-10-08): a breaking release every
3 to 5 months, each with a migration guide. BSN (`bsn!` macro) shipped in 0.19; the `.bsn` file loader has NOT landed and
0.20 still changed the syntax. No upstream editor ("did not land a baseline editor platform"). Sources: bevy.org/news
(bevy-0-19, bevy-0-20, bevys-sixth-birthday).

What we already have (so a crate must beat it): wts-jobs (own pool, 2.1k lines, no allocator in the hot path, Tracy
spans), wts-input (gilrs + WGI wheel + FFB, 2.4k lines), wts-audio (cpal + rtrb + lewton + FEV/FSB5 banks, own mixer),
rapier3d in wts-drive, `save.rs` (serde JSON quicksave, 395 lines), `cpu_ui.rs` (fontdue, 763 lines) plus hud/job_menu
(1.3k lines), wts-bus (own JSON control bus), wts-traffic (2.1k lines). No ECS crate in use: "tight arrays" per goal.md.

## Ranked table

| # | Crate | Works without Bevy renderer/app? | Replaces or saves | Fit with our rules | Churn risk | Verdict |
|---|---|---|---|---|---|---|
| 1 | egui (+ own ash painter; egui-ash-renderer as a starting point) | Yes. Core `egui` is pure Rust, no wgpu; it emits meshes and texture deltas. `egui-wgpu` is the wgpu part: skip it. Draw the meshes with our Vulkan (about 300 to 500 lines, or egui-ash-renderer if its egui version matches; egui is at 0.38 in our registry, egui-ash 0.4 targets egui 0.24: stale) | Settings, menus, editor panels, photo-mode controls, mod list, dev tools: roughly 4 to 8 weeks of widget work. Not the in-cab HUD (stay stock-look, ours) | Immediate mode allocates per frame (Vec of meshes): fine for menus, keep out of the benchmark frame by drawing only when a menu is open. Text/layout on main thread, cheap. MIT/Apache | egui breaks API every 1 to 3 months (0.32, 0.36, 0.37, 0.38 already seen) but changes are small; pin a version | Adopt at M4 for menus/settings; reuse for editor and photo mode (M5) |
| 2 | renet2 / renet (netcode transport only) | Yes. `renet` 2.0.0 and `renet2` are engine-free (UDP, channels, netcode auth, optional encryption). Only the `bevy_*` wrappers need Bevy | Reliable/unreliable channels, connection handshake, resend: about 2 to 3 weeks. Prediction and rollback remain ours | Fixed buffers, no main-thread blocking if pumped from a job. MIT/Apache | Low for the core; renet2 is a community fork, renet lags | Adopt at M4 (two-player). Spike first against our truck state size |
| 3 | serde + RON/postcard (not Bevy, but what bevy_reflect would replace) | Yes | Saves, mod manifests, settings: already serde JSON | n/a | None | Keep as is; add RON or postcard only if JSON size or speed bites |
| 4 | bevy_ecs (standalone) | Yes: `World` and `Schedule` need only bevy_ecs, bevy_tasks, bevy_utils, bevy_platform, bevy_ptr, bevy_reflect (optional), plus about 12 small crates (arrayvec, bumpalo, concurrent-queue, fixedbitset, indexmap, nonmax, derive_more, serde, log). No wgpu. Edition 2024, MSRV 1.95 | Entity storage, queries, change detection, events, schedule ordering for economy, jobs, AI traffic, mod hooks. Would replace hand-rolled arrays only where we have none yet | Query iteration is fast (archetype tables); but the executor spawns tasks on bevy_tasks (a second thread pool), spawn/despawn and commands allocate, and per-system Tracy zones need our own wrapper. Violates "no heap alloc in a frame" unless commands are kept off the hot path | High: breaking every 3 to 5 months, and the ECS changes more than any crate here | Skip for the sim core and traffic (they are measured tight arrays); revisit at M4 only for gameplay/economy state if it grows past a few hundred lines, behind a feature flag. A lighter option is hecs or a plain `Vec` struct-of-arrays |
| 5 | bevy_reflect | Yes, needs only bevy_ptr, bevy_utils, bevy_platform, small crates | Auto UI for settings, mod-data overlays, editor inspector, save/load of arbitrary structs: 1 to 3 weeks | Runtime reflection is slow; use only off the frame path. Proc-macro compile cost is real | Medium: tied to Bevy releases | Skip now; revisit at the editor (M5) if egui inspectors are wanted. serde derive covers saves |
| 6 | gilrs | Yes, not Bevy: already in wts-input (0.11.2) | Nothing new | Already fits | Low | Already adopted. `bevy_input` adds nothing: it is just types, and our wheel/FFB code (WGI) is ahead of it |
| 7 | bevy_input | Yes in principle, but it is event/resource types tied to bevy_ecs | Nothing: our shaping, slots and FFB exist | Pulls bevy_ecs | High | Skip |
| 8 | bevy_asset | Needs bevy_ecs + bevy_tasks + async IO; loaders/processors built for Bevy's types, hot reload | Mod and loose-file overlay loading is the only fit; our hashfs/cook/memory-mapped async IO is the product and is faster than it | Own IO contract (mmap, GPU decompression) would fight it | High (0.20 "Assets as Entities" in flight) | Skip. Build mod loading on rw-hashfs overlays |
| 9 | bevy_ui (+ taffy) | bevy_ui needs bevy_ecs, text, render. Taffy alone (flexbox/grid layout, 0.15 here) is engine-free | Taffy for layout of menus: about 1 week saved if not using egui | Fine, no alloc after warmup | Taffy low, bevy_ui high | Skip bevy_ui. Taffy only if we skip egui |
| 10 | BSN / bevy_scene | Needs bevy_ecs; `.bsn` loader missing; syntax changed in 0.20 | Would be the editor and map-save format. Not usable today | n/a | Very high | Skip. Reassess when `.bsn` loads and an editor exists upstream (Jackdaw is a community prototype) |
| 11 | bevy_audio | Wraps rodio, ECS components | Nothing: wts-audio plays the stock FEV/FSB5 banks | Would regress | n/a | Skip. If anything, kira would beat it, and still not our banks |
| 12 | bevy_tasks | Standalone (async-executor based, allocates per task) | Nothing: wts-jobs has no per-task allocation beyond one Arc and Tracy spans | Fails our hot-path rule | Medium | Skip |
| 13 | lightyear / bevy_replicon | Both require Bevy ECS (lightyear 0.28 targets Bevy 0.19) | A full replication and prediction stack: 4 to 8 weeks | Needs the whole ECS app model | Highest (follows Bevy and Avian versions) | Skip. Use renet2 plus our own snapshot sync of the truck and trailer |

## Notes

1. What actually saves time is egui and renet2, not Bevy's core. Both are independent of Bevy. The Bevy crates that look
   attractive (ecs, reflect, asset, scene) all pull each other and move with every Bevy release, so adopting one means
   adopting a dependency cluster that needs a migration every 3 to 5 months, for features we mostly have.
2. egui on Vulkan: no maintained, current egui-on-ash crate was confirmed (egui-ash 0.4 is on egui 0.24; egui-ash-renderer
   0.11.0 dated 2025-11-27, its egui version unchecked). Plan on a thin own painter: upload `TexturesDelta`, one vertex/index
   buffer per frame from a ring, scissor per `ClippedPrimitive`. Input comes from winit via `egui-winit` (no wgpu).
   Keep egui out of the player's stock-look HUD: parity rule. It is for menus, settings, photo mode, editor, mod list.
3. Wheel/gamepad: nothing to buy. Remaining work is in-game rebinding UI (egui) and stock-parity of force feedback.
4. Economy and saves are data problems, not engine problems: serde structs plus our own tick. No crate helps beyond serde.
5. AI traffic: wts-traffic is 2.1k lines on our nav graph. An ECS would not speed it; rapier/parry (already used) cover
   collisions. Nothing to adopt.
6. Two-player: expect the hard part (truck physics sync, trailer coupling authority, world-state agreement) to be ours
   whichever transport is chosen. Spike renet2 with a 2-truck loopback test before M4 starts.
7. Mod loading: the cheapest large win is overlay of loose files through rw-hashfs plus serde manifests; no crate needed.

## Next steps (not done)

- Spike A: egui meshes drawn by our renderer in a menu, measure frame time with and without it (Tracy).
- Spike B: renet2 loopback with two simulated trucks; measure bytes per tick.
- If bevy_ecs is ever considered: build it alone (`cargo build --release -p bevy_ecs` in a scratch dir), record
  dependency count and clean compile time, then add a row to `docs/research/README.md`.
