# Android Port & ATS 1.32 Status

Native ARM64 Vulkan 1.3 port of `open-truck-sim` targeting user-supplied ATS 1.32 (Oregon) `.scs` archives on Mali-G615 MC6 (8 GB RAM, no native BCn, no mesh shaders, no sparse residency).

## ATS 1.32 Binary Format Support

| Format | Version Seen | Status | Notes |
| --- | --- | --- | --- |
| HashFS archives (`.scs`) | v1 (23/23 mounted) | Supported | Tested on real phone (`rw-hashfs` / `wts-formats::vfs`) |
| World defs (`/def/...`) | ATS 1.32 | Supported | `roads=173 prefabs=536 models=2495 terrain=216 veg=76` |
| Map header (`/map/usa.mbd`) | `v855` (61 B) | Supported | Parses cleanly on phone |
| Map `.base` sectors | `v855` (288 sectors) | Supported | `sec-0019+0009.base` parsed (`R=52 P=28 C=1`, `389 nd`); renders roads/prefabs/warehouses upright (`1023` draws, `303k` tris) |
| Map `.data` payloads | Present (`65276 B`) | In progress (`v0.4.2`) | `QuadInfo::normals` gated on `>= 869` (verified in `v0.4.1` ELF & synthetic test at offset `320`); `v0.4.2` adds `(v=...)` to `Reader::count` and `v{dv}` to HUD to confirm on-device header version |
| Map `.aux` sectors | Present (`356548 B`) | In progress (`v0.4.2`) | Same `QuadInfo::normals` gate (`>= 869`, verified in synthetic `Terrain` test at offset `847`); `v0.4.2` logs `v{av}` on HUD |
| Prefab descriptors (`.ppd`) | `0x16` (`0x16..=0x19`) | Supported | `refinery1.ppd` parsed on phone (`nodes=2 spawns=7`) |
| Models (`.pmd` + `.pmg`) | `pmd 4`, `pmg 0x14` | Supported | Verified on phone (`range_rover/ai.pmg`, `bank_conc_sand.pmg`) |
| Collisions (`.pmc`) | `v6` | Supported | Verified header match on phone |
| Textures (`.tobj` + DDS) | BC1–BC7 + 24-bit/8-bit uncompressed | Supported | Uncompressed 24-bit/8-bit widened to RGBA8; BC decoded via `bcdec_rs` when GPU lacks native BC |
| Audio | Legacy `.ogg` (`FMOD .bank=false`) | Missing on Android | Muted for now |
| Driving physics (`wts-drive`) | — | Not wired yet | `WorldActivity` currently runs free-cam viewer |

## Android Build & Mali Optimizations

- **`tracy-client` disabled on Android** (`crates/wts-trace`): no-op shim replaces `tracy-client-sys` C++ compilation while preserving the in-process zone recorder.
- **`intel_tex_2` / `ispc_rt` disabled on Android** (`crates/wts-cook`): uncompressed textures stay `RGBA8` instead of encoding to BC7 only to decode back with `bcdec_rs`. `bcdec_rs` remains enabled in `wts-render`.
- **`panic = "unwind"` preserved** (`Cargo.toml`): required for `catch_unwind` FFI guards in `crates/ots-android/src/lib.rs`.
- **Non-sparse GPU fallback**: verified in `wts-render/src/lib.rs` (`ctx.sparse == false` allocates standard `MemoryLocation::GpuOnly` buffers and grows them via GPU copy + deferred drop + descriptor rewrite).
- **Mali safe-mode preset (`ots_world_start`)**: `mesh_shaders: Some(false)`, `supersample: 1`, internal resolution capped to `854×480` (aspect/orientation preserved), `cache.texture_max = 512` and `SkyCache::new(512)` (16× less RGBA8 RAM than 2048), `plant_cap = 0`, `ssao = false`, `shadows = false` (`16×16` dummy depth atlas instead of `8192×4096`).
- **Swapchain orientation (`present.rs`)**: prefers `VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR` over `caps.current_transform` (verified upright on phone in `v0.4.1`).
- **Sky fallback, exposure & frame pacing (`v0.4.2`)**: procedural daytime blue-sky gradient in `common.glsl` when sky texture is absent or evaluates black; `Renderer::set_fixed_exposure` pinned from daylight luminance so missing black terrain/sky voids do not blow out sunlit surfaces; `vsync = false` (`MAILBOX`/`IMMEDIATE`, fallback `FIFO`) avoids the 60→30→20→15 FPS vsync cliff.

## Fast Headless Linux Verification

Run before building Android APKs:

```bash
cargo test -p rw-scsmap && cargo test -p wts-formats -- model::tests texture::tests vfs::tests && cargo test -p wts-cook -- texture::tests && cargo test -p wts-render -- shadows::tests && cargo test -p ots-android
```

Optional Android cross-check (requires NDK 27.3.13750724):

```bash
export ANDROID_NDK_HOME=/opt/android-sdk/ndk/27.3.13750724
export GLSLC="$ANDROID_NDK_HOME/shader-tools/linux-x86_64/glslc"
export CC_aarch64_linux_android="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
cargo check -p ots-android --target aarch64-linux-android
```
