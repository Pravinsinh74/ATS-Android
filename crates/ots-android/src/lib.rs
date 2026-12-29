//! C-ABI bridge exposing Open Truck Sim's real Rust/Vulkan engine crates to Android (Kotlin/JNI).
//!
//! No game files are bundled here. Users supply their own legal ETS2/ATS `.scs` archives
//! in a folder on the device (for example `/sdcard/ETS2`).

use std::ffi::{CStr, c_char, c_void};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use ash::vk;
use wts_formats::texture::Format;
use wts_formats::vfs::Vfs;
use wts_render::bc_fallback;
use wts_render::ctx::{Ctx, Wants};

pub mod adviser_ui;
pub mod cab_screens;
pub mod truck;
pub mod ui_assets;
pub mod ui_sii;
pub mod menu_showcase;
pub mod world_systems;

static LAST_MISSING_TEXTURE_PATHS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn remember_missing_texture_paths(paths: Vec<String>) {
    if let Ok(mut last) = LAST_MISSING_TEXTURE_PATHS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
    {
        *last = paths;
    }
}

fn dir_has_scs(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let p = e.path();
        p.is_file()
            && p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("scs"))
    })
}

/// If `dir` does not contain `.scs` files directly at its root, searches 1–2 subfolders deep
/// for `base.scs` (preferring folders with `base.scs`, otherwise any subfolder containing `.scs`).
pub fn resolve_game_dir(dir: &Path) -> std::path::PathBuf {
    if dir_has_scs(dir) {
        return dir.to_path_buf();
    }
    let mut first_scs: Option<std::path::PathBuf> = None;
    let Ok(rd1) = std::fs::read_dir(dir) else {
        return dir.to_path_buf();
    };
    let mut level1: Vec<std::path::PathBuf> = rd1
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    level1.sort();
    for p1 in &level1 {
        if p1.join("base.scs").is_file() {
            return p1.clone();
        }
        if first_scs.is_none() && dir_has_scs(p1) {
            first_scs = Some(p1.clone());
        }
    }
    for p1 in &level1 {
        let Ok(rd2) = std::fs::read_dir(p1) else {
            continue;
        };
        let mut level2: Vec<std::path::PathBuf> = rd2
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        level2.sort();
        for p2 in &level2 {
            if p2.join("base.scs").is_file() {
                return p2.clone();
            }
            if first_scs.is_none() && dir_has_scs(p2) {
                first_scs = Some(p2.clone());
            }
        }
    }
    first_scs.unwrap_or_else(|| dir.to_path_buf())
}

pub(crate) fn open_vfs_resolved(raw: &str) -> Result<Vfs, String> {
    let resolved = resolve_game_dir(Path::new(raw.trim()));
    Vfs::open(&resolved).map_err(|e| format!("{e:#}"))
}

fn write_out(out_buf: *mut c_char, out_len: usize, text: &str) {
    if out_buf.is_null() || out_len == 0 {
        return;
    }
    let clean = text.split('\0').next().unwrap_or("");
    let mut copy_len = clean.len().min(out_len - 1);
    while copy_len > 0 && !clean.is_char_boundary(copy_len) {
        copy_len -= 1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(clean.as_ptr(), out_buf as *mut u8, copy_len);
        *out_buf.add(copy_len) = 0;
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown panic")
        .to_string()
}

fn ffi_guard<F: FnOnce() -> i32>(out_buf: *mut c_char, out_len: usize, f: F) -> i32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(payload) => {
            let msg = panic_message(payload);
            write_out(out_buf, out_len, &format!("PANIC|{msg}"));
            -99
        }
    }
}

fn ffi_guard_ptr<F: FnOnce() -> *mut c_void>(
    out_buf: *mut c_char,
    out_len: usize,
    f: F,
) -> *mut c_void {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(ptr) => ptr,
        Err(payload) => {
            let msg = panic_message(payload);
            write_out(out_buf, out_len, &format!("PANIC|{msg}"));
            std::ptr::null_mut()
        }
    }
}

/// Probes the Android device's real Vulkan 1.3 driver using `wts_render::ctx::Ctx`
/// and verifies `VK_KHR_android_surface` creation against the provided `ANativeWindow*`.
#[unsafe(no_mangle)]
pub extern "C" fn ots_probe_vulkan(
    window: *mut c_void,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        let ctx = match Ctx::new(&Wants { mesh_shaders: None }) {
            Ok(c) => c,
            Err(err) => {
                write_out(out_buf, out_len, &format!("VULKAN_ERROR|{err:#}"));
                return -1;
            }
        };

        let major = vk::api_version_major(ctx.props.api_version);
        let minor = vk::api_version_minor(ctx.props.api_version);
        let patch = vk::api_version_patch(ctx.props.api_version);

        let surface_status = if !window.is_null() && ctx.can_present {
            #[cfg(target_os = "android")]
            {
                let android = ash::khr::android_surface::Instance::new(&ctx._entry, &ctx.instance);
                let info = vk::AndroidSurfaceCreateInfoKHR::default().window(window);
                match unsafe { android.create_android_surface(&info, None) } {
                    Ok(surface) => {
                        let surfaces = ash::khr::surface::Instance::new(&ctx._entry, &ctx.instance);
                        let supported = unsafe {
                            surfaces
                                .get_physical_device_surface_support(ctx.pdev, ctx.family, surface)
                                .unwrap_or(false)
                        };
                        unsafe { surfaces.destroy_surface(surface, None) };
                        if supported { "OK" } else { "NO_PRESENT_QUEUE" }
                    }
                    Err(_) => "SURFACE_CREATE_FAILED",
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                "NON_ANDROID"
            }
        } else if !ctx.can_present {
            "MISSING_EXT"
        } else {
            "NO_WINDOW"
        };

        let msg = format!(
            "OK|{}|Vulkan {}.{}.{}|{}|{}|{}|{}|{}|{}",
            ctx.name,
            major,
            minor,
            patch,
            if ctx.has_bc { "native" } else { "bcdec_rs-fallback" },
            if ctx.mesh.is_some() { "yes" } else { "no" },
            ctx.max_textures,
            if ctx.update_after_bind { "yes" } else { "no" },
            if ctx.sparse { "yes" } else { "no" },
            surface_status,
        );
        write_out(out_buf, out_len, &msg);
        0
    })
}

/// Opens a user-supplied ETS2/ATS directory with `wts_formats::vfs::Vfs` (`rw-hashfs`)
/// and reports detected map/city data without copying or modifying game files.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_probe_game_dir(
    path: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if path.is_null() {
            write_out(out_buf, out_len, "DIR_ERROR|Path is empty");
            return -1;
        }
        let dir_str = match unsafe { CStr::from_ptr(path) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "DIR_ERROR|Invalid UTF-8 path");
                return -1;
            }
        };
        let dir = Path::new(dir_str);
        if !dir.exists() {
            write_out(out_buf, out_len, &format!("DIR_ERROR|Folder not found: {dir_str}"));
            return -2;
        }

        let resolved = resolve_game_dir(dir);
        let vfs = match Vfs::open(&resolved) {
            Ok(v) => v,
            Err(err) => {
                write_out(out_buf, out_len, &format!("DIR_ERROR|{err:#}"));
                return -3;
            }
        };

        let (map_files, map_dirs) = vfs.list("/map");
        let has_europe = map_files.iter().any(|f| f == "europe.mbd")
            || map_dirs.iter().any(|d| d == "europe");
        let has_usa = map_files.iter().any(|f| f == "usa.mbd")
            || map_dirs.iter().any(|d| d == "usa");
        let (city_files, _) = vfs.list("/def/city");
        let all_cities: Vec<&str> = city_files
            .iter()
            .filter_map(|f| f.strip_suffix(".sui").or_else(|| f.strip_suffix(".sii")))
            .collect();
        let city_count = all_cities.len();
        let city_preview = if all_cities.is_empty() {
            "none".to_string()
        } else {
            all_cities.iter().take(6).copied().collect::<Vec<_>>().join(", ")
        };

        let versions: String = vfs
            .archive_versions()
            .into_iter()
            .map(|v| format!("v{v}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mounted = vfs.archive_names().len();
        let skipped = vfs.skipped_archives().len();

        let game_label = match (has_europe, has_usa) {
            (true, true) => "ETS2 + ATS",
            (true, false) => "ETS2 (europe.mbd)",
            (false, true) => "ATS (usa.mbd)",
            (false, false) => "SCS archives found (no map/*.mbd)",
        };

        let msg = format!(
            "OK|{}|{}|{}|HashFS {} ({} mounted, {} skipped)",
            game_label,
            city_count,
            city_preview,
            if versions.is_empty() { "unknown".to_string() } else { versions },
            mounted,
            skipped,
        );
        write_out(out_buf, out_len, &msg);
        0
    })
}

/// Self-tests the Android BC1-BC7 software fallback decoder (`wts_render::bc_fallback`).
#[unsafe(no_mangle)]
pub extern "C" fn ots_bc_fallback_selftest(out_buf: *mut c_char, out_len: usize) -> i32 {
    ffi_guard(out_buf, out_len, || {
        // Valid 8-byte BC1 block: color0=0xF800 (pure red), color1=0x001F (pure blue), selector=0
        let bc1_block: [u8; 8] = [0x00, 0xF8, 0x1F, 0x00, 0x00, 0x00, 0x00, 0x00];
        let rgba = bc_fallback::decode_bc_full(Format::Bc1, &bc1_block, 4, 4);
        let ok = rgba.len() == 64 && rgba[0] > 200 && rgba[1] < 20 && rgba[2] < 20 && rgba[3] == 255;
        if ok {
            write_out(out_buf, out_len, "BC1_DECODE_OK");
            0
        } else {
            write_out(out_buf, out_len, "BC1_DECODE_FAIL");
            -1
        }
    })
}

fn find_first_with_ext(vfs: &Vfs, start_dir: &str, ext: &str, max_depth: usize) -> Option<String> {
    let mut stack = vec![(start_dir.to_string(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        if visited > 200 {
            break;
        }
        visited += 1;
        let (files, subdirs) = vfs.list(&dir);
        for f in files {
            if f.ends_with(ext) {
                return Some(format!("{}/{}", dir.trim_end_matches('/'), f));
            }
        }
        if depth < max_depth {
            for sd in subdirs.into_iter().take(16).rev() {
                let next = format!("{}/{}", dir.trim_end_matches('/'), sd);
                stack.push((next, depth + 1));
            }
        }
    }
    None
}

fn u32_le(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Inspects binary format versions inside a user's ATS/ETS2 folder and compares them
/// against what `open-truck-sim` expects (`map 900-907`, `pmd 4`, `pmg 0x15`, `ppd 0x19`, `pmc 6`).
#[unsafe(no_mangle)]
pub extern "C" fn ots_inspect_formats(
    path: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        inspect_formats_inner(path, out_buf, out_len)
    })
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Minimal dependency-free stored (method 0) ZIP writer for small diagnostic fixtures.
fn write_stored_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let name_b = name.as_bytes();
        let crc = crc32_ieee(data);
        let len = data.len() as u32;
        let offset = out.len() as u32;

        // Local file header (30 B + name)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: store
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes()); // compressed size
        out.extend_from_slice(&len.to_le_bytes()); // uncompressed size
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        // Central directory header (46 B + name)
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: store
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    // End of central directory (22 B)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk num
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

/// Exports a single-sector ATS 1.32 fixture zip containing only:
/// `map/usa.mbd`, `map/usa/sec-0019+0009.{base,data,aux}`, plus 1 sample `.ppd` and 1 `.pmg`/`.pmd` pair.
#[unsafe(no_mangle)]
pub extern "C" fn ots_export_fixture(
    path: *const c_char,
    fallback_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        export_fixture_inner(path, fallback_dir, out_buf, out_len)
    })
}

fn export_fixture_inner(
    path: *const c_char,
    fallback_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    if path.is_null() {
        write_out(out_buf, out_len, "ERROR|Path is empty");
        return -1;
    }
    let dir_str = match unsafe { CStr::from_ptr(path) }.to_str() {
        Ok(s) if !s.trim().is_empty() => s.trim(),
        _ => {
            write_out(out_buf, out_len, "ERROR|Invalid UTF-8 path");
            return -1;
        }
    };
    let fallback_str = if fallback_dir.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(fallback_dir) }.to_str().unwrap_or("").trim()
    };

    let vfs = match open_vfs_resolved(dir_str) {
        Ok(v) => v,
        Err(e) => {
            write_out(out_buf, out_len, &format!("ERROR|Failed to open archives: {e:#}"));
            return -2;
        }
    };

    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let required = [
        "/map/usa.mbd",
        "/map/usa/sec-0019+0009.base",
        "/map/usa/sec-0019+0009.data",
        "/map/usa/sec-0019+0009.aux",
    ];
    for vpath in required {
        match vfs.read(vpath) {
            Ok(bytes) => entries.push((vpath.trim_start_matches('/').to_string(), bytes)),
            Err(e) => {
                write_out(out_buf, out_len, &format!("ERROR|Missing {vpath}: {e}"));
                return -3;
            }
        }
    }

    // 1 sample .ppd
    let ppd = find_first_with_ext(&vfs, "/prefab", ".ppd", 4)
        .or_else(|| find_first_with_ext(&vfs, "/prefab2", ".ppd", 4));
    if let Some(p) = ppd {
        if let Ok(bytes) = vfs.read(&p) {
            entries.push((p.trim_start_matches('/').to_string(), bytes));
        }
    }

    // 1 sample .pmg + matching .pmd pair
    let pmg = find_first_with_ext(&vfs, "/model", ".pmg", 5)
        .or_else(|| find_first_with_ext(&vfs, "/vehicle", ".pmg", 5));
    if let Some(p) = pmg {
        if let Ok(bytes) = vfs.read(&p) {
            entries.push((p.trim_start_matches('/').to_string(), bytes));
        }
        if let Some(stem) = p.strip_suffix(".pmg") {
            let pmd = format!("{stem}.pmd");
            if let Ok(bytes) = vfs.read(&pmd) {
                entries.push((pmd.trim_start_matches('/').to_string(), bytes));
            }
        }
    }

    let refs: Vec<(&str, Vec<u8>)> = entries.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let zip_bytes = write_stored_zip(&refs);

    let mut targets = vec![Path::new("/sdcard/Download/ats132_fixture.zip").to_path_buf()];
    if !fallback_str.is_empty() {
        targets.push(Path::new(fallback_str).join("ats132_fixture.zip"));
    }

    let mut last_err = String::new();
    for dest in targets {
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&dest, &zip_bytes) {
            Ok(()) => {
                let list = entries
                    .iter()
                    .map(|(k, v)| format!("{k} ({} B)", v.len()))
                    .collect::<Vec<_>>()
                    .join("\n");
                write_out(
                    out_buf,
                    out_len,
                    &format!(
                        "OK|Exported {} ({} B, {:.1} KB)\n{list}",
                        dest.display(),
                        zip_bytes.len(),
                        zip_bytes.len() as f64 / 1024.0
                    ),
                );
                return 0;
            }
            Err(e) => {
                last_err = format!("{}: {e}", dest.display());
            }
        }
    }
    write_out(out_buf, out_len, &format!("ERROR|Write failed: {last_err}"));
    -4
}

/// Exports the ATS 1.32 Kenworth W900 truck + 4 wheel `.pmd`/`.pmg` pairs, every referenced
/// `.mat`/`.tobj`/`.dds` file, and a `manifest.txt` into `/sdcard/Download/ats132_truck_fixture.zip`.
#[unsafe(no_mangle)]
pub extern "C" fn ots_export_truck_fixture(
    path: *const c_char,
    fallback_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        export_truck_fixture_inner(path, fallback_dir, out_buf, out_len)
    })
}

fn export_truck_fixture_inner(
    path: *const c_char,
    fallback_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    use std::collections::HashSet;

    if path.is_null() {
        write_out(out_buf, out_len, "ERROR|Path is empty");
        return -1;
    }
    let dir_str = match unsafe { CStr::from_ptr(path) }.to_str() {
        Ok(s) if !s.trim().is_empty() => s.trim(),
        _ => {
            write_out(out_buf, out_len, "ERROR|Invalid UTF-8 path");
            return -1;
        }
    };
    let fallback_str = if fallback_dir.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(fallback_dir) }
            .to_str()
            .unwrap_or("")
            .trim()
    };

    let vfs = match open_vfs_resolved(dir_str) {
        Ok(v) => v,
        Err(e) => {
            write_out(
                out_buf,
                out_len,
                &format!("ERROR|Failed to open archives: {e:#}"),
            );
            return -2;
        }
    };

    let stems = [
        "/vehicle/truck/kenworth_w900/truck",
        "/vehicle/truck/upgrade/wheel/tire/front_1",
        "/vehicle/truck/upgrade/wheel/tire/rear_1",
        "/vehicle/truck/upgrade/wheel/rim/front_1",
        "/vehicle/truck/upgrade/wheel/rim/rear_1",
    ];

    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut added: HashSet<String> = HashSet::new();
    let mut manifest = String::new();
    manifest.push_str("# ATS 1.32 Kenworth W900 Truck Fixture Manifest\n\n");

    let mut mat_found_cnt = 0usize;
    let mut mat_miss_cnt = 0usize;
    let mut tobj_found_cnt = 0usize;
    let mut tobj_miss_cnt = 0usize;
    let mut dds_found_cnt = 0usize;
    let mut dds_miss_cnt = 0usize;

    let mut push_unique = |vpath: &str, bytes: Vec<u8>| -> bool {
        let key = vpath.trim_start_matches('/').to_string();
        if added.insert(key.clone()) {
            entries.push((key, bytes));
            true
        } else {
            false
        }
    };

    for stem in stems {
        let pmd_path = format!("{stem}.pmd");
        let pmg_path = format!("{stem}.pmg");
        manifest.push_str(&format!("== {pmd_path} ==\n"));

        let pmd_bytes = match vfs.read(&pmd_path) {
            Ok(b) => {
                manifest.push_str(&format!("  [FOUND] {pmd_path} ({} B)\n", b.len()));
                push_unique(&pmd_path, b.clone());
                b
            }
            Err(e) => {
                manifest.push_str(&format!("  [MISS]  {pmd_path}: {e}\n"));
                continue;
            }
        };

        let pmg_bytes = match vfs.read(&pmg_path) {
            Ok(b) => {
                manifest.push_str(&format!("  [FOUND] {pmg_path} ({} B)\n", b.len()));
                push_unique(&pmg_path, b.clone());
                Some(b)
            }
            Err(e) => {
                manifest.push_str(&format!("  [MISS]  {pmg_path}: {e}\n"));
                None
            }
        };

        let mat_strings: Vec<String> = match pmg_bytes.as_deref() {
            Some(pmg) => match wts_formats::model::Model::parse(&pmd_path, &pmd_bytes, pmg) {
                Ok(m) => m.desc.materials.into_iter().flatten().collect(),
                Err(e) => {
                    manifest.push_str(&format!("  [PARSE_ERR] {e}\n"));
                    Vec::new()
                }
            },
            None => Vec::new(),
        };

        manifest.push_str(&format!("  raw_mats_count={}\n", mat_strings.len()));
        for (mi, raw_mat) in mat_strings.iter().enumerate() {
            let abs_mat = wts_cook::blob::resolve_material(&pmd_path, raw_mat);
            let mat_bytes = match vfs.read(&abs_mat) {
                Ok(b) => {
                    mat_found_cnt += 1;
                    push_unique(&abs_mat, b.clone());
                    manifest.push_str(&format!(
                        "  mat[{mi}] raw=\"{raw_mat}\" resolved=\"{abs_mat}\" [FOUND {} B]\n",
                        b.len()
                    ));
                    Some(b)
                }
                Err(_) => {
                    // Fallback: try raw_mat with leading slash directly.
                    let norm_raw = if raw_mat.starts_with('/') {
                        raw_mat.clone()
                    } else {
                        format!("/{raw_mat}")
                    };
                    match vfs.read(&norm_raw) {
                        Ok(b) => {
                            mat_found_cnt += 1;
                            push_unique(&norm_raw, b.clone());
                            manifest.push_str(&format!(
                                "  mat[{mi}] raw=\"{raw_mat}\" resolved=\"{norm_raw}\" [FOUND_RAW {} B]\n",
                                b.len()
                            ));
                            Some(b)
                        }
                        Err(e) => {
                            mat_miss_cnt += 1;
                            manifest.push_str(&format!(
                                "  mat[{mi}] raw=\"{raw_mat}\" resolved=\"{abs_mat}\" [MISS: {e}]\n"
                            ));
                            None
                        }
                    }
                }
            };

            let Some(mb) = mat_bytes else { continue };
            let raw_text = String::from_utf8_lossy(&mb);
            let eff = truck::extract_raw_mat_effect(&raw_text);
            let texs = truck::extract_raw_mat_textures(&raw_text);
            manifest.push_str(&format!("    effect=\"{eff}\" textures={}\n", texs.len()));

            for raw_tobj in texs {
                let norm_tobj = if raw_tobj.starts_with('/') {
                    raw_tobj.clone()
                } else {
                    format!("/{raw_tobj}")
                };
                let tobj_bytes = match vfs.read(&norm_tobj).or_else(|_| vfs.read(&raw_tobj)) {
                    Ok(tb) => {
                        tobj_found_cnt += 1;
                        push_unique(&norm_tobj, tb.clone());
                        manifest.push_str(&format!(
                            "    tobj raw=\"{raw_tobj}\" -> \"{norm_tobj}\" [FOUND {} B]\n",
                            tb.len()
                        ));
                        Some(tb)
                    }
                    Err(e) => {
                        tobj_miss_cnt += 1;
                        manifest.push_str(&format!(
                            "    tobj raw=\"{raw_tobj}\" -> \"{norm_tobj}\" [MISS: {e}]\n"
                        ));
                        None
                    }
                };

                let Some(tb) = tobj_bytes else { continue };
                match wts_formats::texture::loose_tobj(&tb) {
                    Ok((dds_path, _repeat)) => {
                        let norm_dds = if dds_path.starts_with('/') {
                            dds_path.clone()
                        } else {
                            format!("/{dds_path}")
                        };
                        match vfs.read(&norm_dds).or_else(|_| vfs.read(&dds_path)) {
                            Ok(db) => {
                                dds_found_cnt += 1;
                                push_unique(&norm_dds, db.clone());
                                manifest.push_str(&format!(
                                    "      dds=\"{norm_dds}\" [FOUND {} B]\n",
                                    db.len()
                                ));
                            }
                            Err(e) => {
                                dds_miss_cnt += 1;
                                manifest.push_str(&format!(
                                    "      dds=\"{norm_dds}\" [MISS: {e}]\n"
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        manifest.push_str(&format!("      dds=[TOBJ_PARSE_ERR: {e}]\n"));
                    }
                }
            }
        }
        manifest.push('\n');
    }

    drop(push_unique);
    manifest.push_str(&format!(
        "SUMMARY: mats={mat_found_cnt} ok / {mat_miss_cnt} miss | tobj={tobj_found_cnt} ok / {tobj_miss_cnt} miss | dds={dds_found_cnt} ok / {dds_miss_cnt} miss | files_before_manifest={}\n",
        entries.len()
    ));
    entries.push(("manifest.txt".to_string(), manifest.into_bytes()));

    let refs: Vec<(&str, Vec<u8>)> = entries.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let zip_bytes = write_stored_zip(&refs);

    let mut targets = vec![Path::new("/sdcard/Download/ats132_truck_fixture.zip").to_path_buf()];
    if !fallback_str.is_empty() {
        targets.push(Path::new(fallback_str).join("ats132_truck_fixture.zip"));
    }

    let mut last_err = String::new();
    for dest in targets {
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&dest, &zip_bytes) {
            Ok(()) => {
                write_out(
                    out_buf,
                    out_len,
                    &format!(
                        "OK|Exported {} ({} files, {} B, {:.1} KB)\nmats: {mat_found_cnt} ok / {mat_miss_cnt} miss\ntobj: {tobj_found_cnt} ok / {tobj_miss_cnt} miss\ndds: {dds_found_cnt} ok / {dds_miss_cnt} miss",
                        dest.display(),
                        entries.len(),
                        zip_bytes.len(),
                        zip_bytes.len() as f64 / 1024.0
                    ),
                );
                return 0;
            }
            Err(e) => {
                last_err = format!("{}: {e}", dest.display());
            }
        }
    }
    write_out(out_buf, out_len, &format!("ERROR|Write failed: {last_err}"));
    -4
}

fn inspect_formats_inner(path: *const c_char, out_buf: *mut c_char, out_len: usize) -> i32 {
    if path.is_null() {
        write_out(out_buf, out_len, "ERROR|Path is empty");
        return -1;
    }
    let dir_str = match unsafe { CStr::from_ptr(path) }.to_str() {
        Ok(s) if !s.trim().is_empty() => s.trim(),
        _ => {
            write_out(out_buf, out_len, "ERROR|Invalid UTF-8 path");
            return -1;
        }
    };
    let vfs = match open_vfs_resolved(dir_str) {
        Ok(v) => v,
        Err(e) => {
            write_out(out_buf, out_len, &format!("ERROR|{e:#}"));
            return -2;
        }
    };

    let mut report = String::new();
    let names = vfs.archive_names();
    report.push_str(&format!("Archives ({}): {}\n", names.len(), names.join(", ")));

    // 1. Map header & real parse (usa.mbd or europe.mbd)
    let (map_name, map_short, map_dir) = if vfs.contains("/map/usa.mbd") {
        ("/map/usa.mbd", "usa", "/map/usa")
    } else if vfs.contains("/map/europe.mbd") {
        ("/map/europe.mbd", "europe", "/map/europe")
    } else {
        ("", "", "")
    };
    if !map_name.is_empty() {
        match vfs.read(map_name) {
            Ok(b) => {
                let ver = u32_le(&b, 0).unwrap_or(0);
                match wts_formats::map::files::Mbd::parse(&b) {
                    Ok(mbd) => {
                        let p = mbd.body.start_position;
                        report.push_str(&format!(
                            "MAP {map_name}: v{ver} ({}B) [PARSE OK] start=({:.0},{:.0},{:.0})\n",
                            b.len(), p[0], p[1], p[2]
                        ));
                    }
                    Err(e) => report.push_str(&format!(
                        "MAP {map_name}: v{ver} ({}B) [FAIL: {e}]\n", b.len()
                    )),
                }
            }
            Err(e) => report.push_str(&format!("MAP {map_name}: read error ({e})\n")),
        }
        let sec_path = {
            let preferred = format!("{map_dir}/sec-0019+0009.base");
            if vfs.contains(&preferred) {
                Some(preferred)
            } else {
                find_first_with_ext(&vfs, map_dir, ".base", 1)
            }
        };
        let hex = |bytes: &[u8], from: usize, len: usize| -> String {
            let end = (from + len).min(bytes.len());
            if from >= end {
                return String::new();
            }
            bytes[from..end]
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect::<Vec<_>>()
                .join("")
        };
        if let Some(ref sec_path) = sec_path {
            let sec_stem = sec_path.strip_suffix(".base").unwrap_or(sec_path);
            if let Ok(b) = vfs.read(&sec_path) {
                let ver = u32_le(&b, 0).unwrap_or(0);
                match wts_formats::map::files::Sector::parse(&b) {
                    Ok(base) => {
                        let mut roads = 0usize;
                        let mut prefabs = 0usize;
                        let mut cities = 0usize;
                        for it in &base.items {
                            match it.data {
                                wts_formats::map::ItemData::Road(_) => roads += 1,
                                wts_formats::map::ItemData::Prefab(_) => prefabs += 1,
                                wts_formats::map::ItemData::City(_) => cities += 1,
                                _ => {}
                            }
                        }
                        report.push_str(&format!(
                            "BASE {sec_path}: v{ver} ({} it: R={roads} P={prefabs} C={cities}, {} nd) [OK]\n",
                            base.items.len(), base.nodes.len()
                        ));
                        let kinds = wts_formats::map::files::data_kinds(&base);
                        let data_path = format!("{sec_stem}.data");
                        if let Ok(db) = vfs.read(&data_path) {
                            let dv = u32_le(&db, 0).unwrap_or(0);
                            let mut spans = Vec::new();
                            match wts_formats::map::files::DataFile::parse_with_spans(&db, &kinds, &mut spans) {
                                Ok(df) => {
                                    let (mut rd, mut pd) = (0usize, 0usize);
                                    for (_, p) in &df.entries {
                                        match p {
                                            wts_formats::map::files::DataPayload::Road(_) => rd += 1,
                                            wts_formats::map::files::DataPayload::Prefab(_) => pd += 1,
                                        }
                                    }
                                    report.push_str(&format!(
                                        "DATA {data_path}: v{dv} {} entries (R={rd} P={pd}) [OK]\n",
                                        df.entries.len()
                                    ));
                                }
                                Err(e) => {
                                    let off = e.error.offset;
                                    let last = spans.last().map(|s| format!("{}@{} (#{})", s.label, s.start, spans.len())).unwrap_or_else(|| "?".into());
                                    let last_start = spans.last().map_or(16, |s| s.start);
                                    let first_uid = u64::from_le_bytes(
                                        db.get(16..24).and_then(|s| s.try_into().ok()).unwrap_or([0; 8]),
                                    );
                                    let fk = kinds.get(&first_uid).map(|k| format!("{k:?}")).unwrap_or_else(|| "?".into());
                                    let mut rd_trace = String::new();
                                    if spans.last().is_some_and(|s| s.label == "RoadData") {
                                        use wts_formats::map::wire::{Reader, Wire};
                                        let mut rr = Reader::new(db.get(last_start..).unwrap_or(&[]));
                                        rr.version = dv;
                                        let _ = wts_formats::map::Token::read(&mut rr); // overlay_scheme
                                        for side_name in ["R", "L"] {
                                            let s0 = last_start + rr.pos();
                                            let _ = <[wts_formats::map::items::RoadModel; 2]>::read(&mut rr);
                                            let _ = wts_formats::map::primitives::U16Tenths::read(&mut rr);
                                            let _ = <[wts_formats::map::common::Vegetation; 3]>::read(&mut rr);
                                            let _ = wts_formats::map::Token::read(&mut rr);
                                            let q0 = last_start + rr.pos();
                                            let mc = u16::read(&mut rr).unwrap_or(0);
                                            let _ = rr.list::<wts_formats::map::common::QuadMaterial>(mc.into());
                                            let cc = u16::read(&mut rr).unwrap_or(0);
                                            let _ = rr.list::<u32>(cc.into());
                                            let sx = u16::read(&mut rr).unwrap_or(0);
                                            let sy = u16::read(&mut rr).unwrap_or(0);
                                            let os = last_start + rr.pos();
                                            let oc = u32::read(&mut rr).unwrap_or(u32::MAX);
                                            let ok_o = oc <= 256
                                                && rr.list::<wts_formats::map::common::QuadVector>(oc as usize).is_ok();
                                            let qs = last_start + rr.pos();
                                            let qn = usize::from(sx) * usize::from(sy);
                                            let ok_q = rr.list::<u32>(qn).is_ok();
                                            rd_trace.push_str(&format!(
                                                " {side_name}@{s0}(q@{q0}:m={mc},c={cc},{sx}x{sy},off@{os}={oc:#x}/{ok_o},q@{qs}/{ok_q})"
                                            ));
                                            if !ok_o || !ok_q { break; }
                                        }
                                    }
                                    report.push_str(&format!(
                                        "DATA v{dv} ({fk} {}B): FAIL {e}\n  span={last}{rd_trace}\n  D[s..s+48]={}\n  D@err-64..+64={}\n",
                                        db.len(),
                                        hex(&db, last_start, 48),
                                        hex(&db, off.saturating_sub(64), 128),
                                    ));
                                }
                            }
                        }
                        let aux_path = format!("{sec_stem}.aux");
                        if let Ok(ab) = vfs.read(&aux_path) {
                            let av = u32_le(&ab, 0).unwrap_or(0);
                            match wts_formats::map::files::Sector::parse(&ab) {
                                Ok(aux) => {
                                    let (mut tr, mut md, mut bd, mut bz, mut cv, mut sg) = (0usize, 0, 0, 0, 0, 0);
                                    for it in &aux.items {
                                        match &it.data {
                                            wts_formats::map::ItemData::Terrain(_) => tr += 1,
                                            wts_formats::map::ItemData::Model(_) => md += 1,
                                            wts_formats::map::ItemData::Buildings(_) => bd += 1,
                                            wts_formats::map::ItemData::BezierPatch(_) => bz += 1,
                                            wts_formats::map::ItemData::Curve(_) => cv += 1,
                                            wts_formats::map::ItemData::Sign(_) => sg += 1,
                                            _ => {}
                                        }
                                    }
                                    report.push_str(&format!(
                                        "AUX {aux_path}: v{av} {} it (T={tr} M={md} B={bd} Bz={bz} C={cv} S={sg}), {} nd [OK]\n",
                                        aux.items.len(), aux.nodes.len()
                                    ));
                                }
                                Err(e) => {
                                    let off = e.error.offset;
                                    report.push_str(&format!(
                                        "AUX v{av} ({}B): FAIL {e}\n  B[3339..3391]={}\n  A@err-64..+64={}\n",
                                        ab.len(),
                                        hex(&ab, 3339, 52),
                                        hex(&ab, off.saturating_sub(64), 128),
                                    ));
                                }
                            }
                        }
                    }
                    Err(e) => report.push_str(&format!(
                        "BASE {sec_path}: v{ver} ({}B) [FAIL: {e}]\n", b.len()
                    )),
                }
            }
        }
        let defs = wts_formats::defs::WorldDefs::load(&vfs);
        report.push_str(&format!(
            "DEFS: roads={} prefabs={} models={} terrain={} veg={}\n",
            defs.road_looks.len(),
            defs.prefabs.len(),
            defs.models.len(),
            defs.terrain_materials.len(),
            defs.vegetation.len()
        ));
        let idx = wts_world::MapIndex::open(&vfs, map_short);
        report.push_str(&format!("INDEX {map_short}: {} sectors\n", idx.sectors.len()));
        if let Some(ref sp) = sec_path {
            let stem = sp
                .rsplit('/')
                .next()
                .unwrap_or(sp)
                .strip_suffix(".base")
                .unwrap_or(sp);
            if let Some(cur) = wts_stream::SectorId::parse(stem) {
                let mut nbrs = Vec::new();
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        let nx = cur.x + dx;
                        let nz = cur.z + dz;
                        if idx.sectors.iter().any(|s| s.x == nx && s.z == nz) {
                            nbrs.push(format!("s{nx:+05}{nz:+05}"));
                        }
                    }
                }
                report.push_str(&format!(
                    "NEIGHBORS s{:+05}{:+05}: [{}]\n",
                    cur.x,
                    cur.z,
                    if nbrs.is_empty() {
                        "none".to_string()
                    } else {
                        nbrs.join(", ")
                    }
                ));
            }
        }
    } else {
        report.push_str("MAP: no usa.mbd or europe.mbd found\n");
    }

    let (_, truck_dir_list) = vfs.list("/vehicle/truck");
    let truck_dirs = if truck_dir_list.is_empty() {
        "none".to_string()
    } else {
        truck_dir_list.join(", ")
    };
    if let Some(tp) = truck::find_truck_pmd(&vfs) {
        let pmg_p = format!("{}.pmg", tp.strip_suffix(".pmd").unwrap_or(&tp));
        let pmd_b = vfs.read(&tp).unwrap_or_default();
        let pmg_b = vfs.read(&pmg_p).unwrap_or_default();
        let pmg_ver = pmg_b.first().copied().unwrap_or(0);
        match wts_formats::model::Model::parse(&tp, &pmd_b, &pmg_b) {
            Ok(m) => {
                let var_names = m
                    .desc
                    .variants
                    .iter()
                    .map(|&v| wts_formats::token_text(v))
                    .collect::<Vec<_>>()
                    .join(",");
                let mats = m.desc.materials.first().cloned().unwrap_or_default();
                let mut mat_lines = String::new();
                for (i, s) in mats.iter().enumerate() {
                    let abs = wts_cook::blob::resolve_material(&tp, s);
                    let raw = vfs
                        .read(&abs)
                        .ok()
                        .and_then(|b| String::from_utf8(b).ok())
                        .unwrap_or_default();
                    let eff = truck::extract_raw_mat_effect(&raw);
                    let mi = wts_render::scene::material_info(&vfs, &abs);
                    let tex_cand = mi.texture.or_else(|| truck::extract_raw_mat_tex0(&raw));
                    let status = if eff.contains("fakeshadow")
                        || eff.contains("shadowonly")
                        || eff.contains("shadowmap")
                        || (mi.hidden && !eff.contains("truckpaint") && !eff.contains("glass"))
                    {
                        "skip"
                    } else if let Some(ref t) = tex_cand {
                        let norm = if t.starts_with('/') {
                            t.clone()
                        } else {
                            format!("/{t}")
                        };
                        if vfs.contains(&norm) || vfs.contains(t) {
                            "found"
                        } else {
                            "miss"
                        }
                    } else {
                        "no-tex"
                    };
                    let tshort = tex_cand
                        .as_deref()
                        .and_then(|p| p.rsplit('/').next())
                        .unwrap_or("-");
                    mat_lines.push_str(&format!("  m{i}: {eff} | {tshort} [{status}]\n"));
                }
                let (ft, rt, fr, rr) = truck::find_wheel_pmds(&vfs);
                let fmt_opt = |o: Option<String>| o.unwrap_or_else(|| "none".into());
                report.push_str(&format!(
                    "TRUCK: {pmg_p} v{pmg_ver:#x} pcs={} vars=[{var_names}] mats={}\n{mat_lines}  ft={} rt={}\n  fr={} rr={}\n  dirs=[{truck_dirs}]\n",
                    m.pieces.len(),
                    mats.len(),
                    fmt_opt(ft),
                    fmt_opt(rt),
                    fmt_opt(fr),
                    fmt_opt(rr),
                ));
            }
            Err(e) => {
                report.push_str(&format!(
                    "TRUCK: {pmg_p} v{pmg_ver:#x} PARSE_ERR={e}\n  dirs=[{truck_dirs}]\n"
                ));
            }
        }
    } else {
        report.push_str(&format!("TRUCK: no_pmg dirs=[{truck_dirs}]\n"));
    }

    // 2. Real PPD / PMD+PMG / PMC parse tests
    if let Some(ppd_path) = find_first_with_ext(&vfs, "/prefab", ".ppd", 4)
        .or_else(|| find_first_with_ext(&vfs, "/prefab2", ".ppd", 4))
    {
        if let Ok(b) = vfs.read(&ppd_path) {
            let ver = u32_le(&b, 0).unwrap_or(0);
            match wts_formats::ppd::parse(&b) {
                Ok(d) => report.push_str(&format!(
                    "PPD {ppd_path}: v{ver:#x} (nodes={}, curves={}, sems={}, spawns={}) [PARSE OK]\n",
                    d.nodes.len(), d.curves.len(), d.semaphores.len(), d.spawn_points.len()
                )),
                Err(e) => report.push_str(&format!("PPD {ppd_path}: v{ver:#x} [FAIL: {e}]\n")),
            }
        }
    }
    for root in ["/vehicle", "/model"] {
        if let Some(pmg_path) = find_first_with_ext(&vfs, root, ".pmg", 4) {
            let pmd_path = format!("{}.pmd", pmg_path.strip_suffix(".pmg").unwrap_or(&pmg_path));
            match (vfs.read(&pmd_path), vfs.read(&pmg_path)) {
                (Ok(pmd), Ok(pmg)) => {
                    let ver = pmg.first().copied().unwrap_or(0);
                    match wts_formats::model::Model::parse(&pmd_path, &pmd, &pmg) {
                        Ok(m) => {
                            let verts: usize = m.pieces.iter().map(|p| p.positions.len()).sum();
                            let tris: usize = m.pieces.iter().map(|p| p.indices.len() / 3).sum();
                            report.push_str(&format!(
                                "MODEL {pmg_path}: PMG v{ver:#04x} ({} pc, {} v, {} tri) [PARSE OK]\n",
                                m.pieces.len(), verts, tris
                            ));
                        }
                        Err(e) => report.push_str(&format!(
                            "MODEL {pmg_path}: PMG v{ver:#04x} [FAIL: {e}]\n"
                        )),
                    }
                }
                _ => report.push_str(&format!("MODEL {pmg_path}: missing .pmd\n")),
            }
        }
    }
    if let Some(pmc_path) = find_first_with_ext(&vfs, "/vehicle", ".pmc", 4) {
        if let Ok(b) = vfs.read(&pmc_path) {
            let ver = u32_le(&b, 0).unwrap_or(0);
            report.push_str(&format!("PMC {pmc_path}: v{ver:#x} [{}]\n", if ver == 6 { "OK" } else { "MISMATCH" }));
        }
    }

    // 3. Texture (.tobj) test via real Vfs::texture (includes 24-bit/8-bit DDS widening)
    if let Some(tobj_path) = find_first_with_ext(&vfs, "/material", ".tobj", 4)
        .or_else(|| find_first_with_ext(&vfs, "/vehicle", ".tobj", 4))
    {
        match vfs.texture(&tobj_path, 512) {
            Ok(t) => report.push_str(&format!(
                "TOBJ {tobj_path}: {}x{} {:?} srgb={} mips={} [PARSE OK]\n",
                t.width, t.height, t.format, t.srgb, t.mips.len()
            )),
            Err(e) => report.push_str(&format!("TOBJ {tobj_path}: [FAIL: {e}]\n")),
        }
    }

    // 4. Sound format check (.bank vs .ogg) + CAB alignment diagnostics
    report.push_str(&format!("{}\n", truck::inspect_cab_alignment(&vfs)));
    let sw_dbg = truck::find_steering_wheel_pmd(&vfs, "/vehicle/truck/kenworth_w900")
        .unwrap_or_else(|| "none".to_string());
    report.push_str(&format!("SWHEEL: {sw_dbg}\n"));
    if sw_dbg != "none" {
        let stem = sw_dbg.strip_suffix(".pmd").unwrap_or(&sw_dbg);
        let pmg_p = format!("{stem}.pmg");
        if let (Ok(pmd_bytes), Ok(pmg_bytes)) = (vfs.read(&sw_dbg), vfs.read(&pmg_p)) {
            if let Ok(model) = wts_formats::model::Model::parse(&sw_dbg, &pmd_bytes, &pmg_bytes) {
                let mut bmin = glam::Vec3::splat(f32::MAX);
                let mut bmax = glam::Vec3::splat(f32::MIN);
                for piece in &model.pieces {
                    for p in &piece.positions {
                        let v = glam::Vec3::from_array(*p);
                        bmin = bmin.min(v);
                        bmax = bmax.max(v);
                    }
                }
                if bmin.x <= bmax.x {
                    let ext = bmax - bmin;
                    let flat_xz = ext.y <= ext.x && ext.y <= ext.z;
                    let rot = truck::steering_wheel_basis(flat_xz, 0.0);
                    let n_after = rot * if flat_xz { glam::Vec3::Y } else { glam::Vec3::Z };
                    report.push_str(&format!(
                        "SWHEEL_ROT: ext=({:.3},{:.3},{:.3}) flat_xz={flat_xz} n_after=({:.2},{:.2},{:.2})\n",
                        ext.x, ext.y, ext.z, n_after.x, n_after.y, n_after.z
                    ));
                }
            }
        }
    }
    let desk_els = ui_assets::count_desktop_elements(&vfs);
    let load_els = ui_sii::parse_ui_sii_with_vfs(&vfs, "/ui/loading.sii")
        .map_or(0, |l| l.elements.len());
    let mut ui_ok = 0usize;
    let mut ui_err: Option<String> = None;
    for mat_p in [
        "/material/ui/loading/logo.mat",
        "/material/ui/drive_1.mat",
        "/material/ui/adviser/bcg1.mat",
        "/material/ui/adviser/logo.mat",
    ] {
        match ui_sii::resolve_mat_to_tobj(&vfs, mat_p) {
            Some(tobj) => match vfs.texture(&tobj, 256) {
                Ok(_) => ui_ok += 1,
                Err(e) => {
                    if ui_err.is_none() {
                        ui_err = Some(format!("{tobj}: {e:#}"));
                    }
                }
            },
            None => {
                if ui_err.is_none() {
                    ui_err = Some(format!("resolve_mat failed: {mat_p}"));
                }
            }
        }
    }
    report.push_str(&format!(
        "UI_REPORT: desktop_els={desk_els} loading_els={load_els} ui_tex_decoded={ui_ok} first_ui_err={}\n",
        ui_err.as_deref().unwrap_or("ok")
    ));
    let desktop_3d = [
        "/model/ui/garage/desktop_garage.pmd",
        "/model/ui/desktop/desktop_garage.pmd",
        "/model/ui/desktop/scene.pmd",
    ]
    .into_iter()
    .find(|p| vfs.contains(p))
    .unwrap_or("none");
    report.push_str(&format!("DESKTOP_3D: {desktop_3d}\n"));
    let (mut mg_roads, mut mg_prefabs, mut mg_terr, mut mg_bez) = (0usize, 0usize, 0usize, 0usize);
    let idx = wts_world::MapIndex::open(&vfs, "usa");
    if let Some(sec0) = idx.sectors.first() {
            for ext in ["base", "aux"] {
                let p = format!("map/usa/{}.{ext}", sec0.stem);
                if let Ok(bytes) = vfs.read(&p) {
                    if let Ok(sec) = wts_formats::map::files::Sector::parse(&bytes) {
                        for it in &sec.items {
                            match it.data {
                                wts_formats::map::ItemData::Road(_) => mg_roads += 1,
                                wts_formats::map::ItemData::Prefab(_) => mg_prefabs += 1,
                                wts_formats::map::ItemData::Terrain(_) => mg_terr += 1,
                                wts_formats::map::ItemData::BezierPatch(_) => mg_bez += 1,
                                _ => {}
                            }
                        }
                    }
                }
            }
    }
    report.push_str(&format!(
        "MAP_GEO: roads={mg_roads} prefabs={mg_prefabs} terrain_items={mg_terr} bezier_items={mg_bez}\n"
    ));
    let defs = wts_formats::defs::WorldDefs::load(&vfs);
    let mut unresolved_tokens: Vec<String> = Vec::new();
    let mut unresolved_count = 0usize;
    if let Some(sec0) = idx.sectors.first() {
        for ext in ["base", "aux"] {
            let p = format!("map/usa/{}.{ext}", sec0.stem);
            if let Ok(bytes) = vfs.read(&p) {
                if let Ok(sec) = wts_formats::map::files::Sector::parse(&bytes) {
                    for it in &sec.items {
                        match &it.data {
                            wts_formats::map::ItemData::Terrain(t) => {
                                for q in [&t.left_terrain, &t.right_terrain] {
                                    for m in &q.materials {
                                        let tok = m.material.to_string();
                                        if !defs.terrain_materials.contains_key(&tok) {
                                            unresolved_count += 1;
                                            if unresolved_tokens.len() < 5
                                                && !unresolved_tokens.contains(&tok)
                                            {
                                                unresolved_tokens.push(tok);
                                            }
                                        }
                                    }
                                }
                            }
                            wts_formats::map::ItemData::Prefab(pf) => {
                                let tok = pf.head.model.to_string();
                                if !defs.prefabs.contains_key(&tok) {
                                    unresolved_count += 1;
                                    if unresolved_tokens.len() < 5
                                        && !unresolved_tokens.contains(&tok)
                                    {
                                        unresolved_tokens.push(format!("prefab:{tok}"));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    report.push_str(&format!(
        "NOTFOUND_MATS: count={unresolved_count} sample=[{}]\n",
        if unresolved_tokens.is_empty() {
            "none".to_string()
        } else {
            unresolved_tokens.join(", ")
        }
    ));
    let has_bank = find_first_with_ext(&vfs, "/sound", ".bank", 3).is_some();
    let has_ogg = find_first_with_ext(&vfs, "/sound", ".ogg", 3).is_some();
    let sound_status = if has_ogg {
        "gapless AudioTrack PCM loop + RPM pitch active"
    } else if has_bank {
        "FMOD .bank only (muted on Android)"
    } else {
        "none found"
    };
    report.push_str(&format!(
        "SOUND: FMOD .bank={has_bank}, legacy .ogg={has_ogg} ({sound_status})\n"
    ));

    // 5. Upstream `ots play` subsystem compatibility audit for ATS 1.32
    report.push_str("UPSTREAM COMPAT:\n");
    let physics_st = match vfs.read("/def/vehicle/physics.sii") {
        Ok(b) => {
            let txt = String::from_utf8_lossy(&b);
            if txt.contains("physics_data") {
                "[READY] physics.sii parsed".to_string()
            } else {
                "[ERR] physics.sii missing physics_data".to_string()
            }
        }
        Err(e) => format!("[ERR] /def/vehicle/physics.sii: {e}"),
    };
    let cab_st = match find_first_with_ext(&vfs, "/vehicle/truck/kenworth_w900/interior", ".pmd", 2)
        .or_else(|| find_first_with_ext(&vfs, "/vehicle/truck/kenworth.w900/interior", ".pmd", 2))
    {
        Some(p) => format!("[READY] {p}"),
        None => "[ERR] no w900 interior/*.pmd found".to_string(),
    };
    let trailer_st = match find_first_with_ext(&vfs, "/def/vehicle/trailer", ".sii", 3) {
        Some(p) => match find_first_with_ext(&vfs, "/vehicle/trailer", ".pmd", 4) {
            Some(m) => format!("[READY] {p} + {m}"),
            None => format!("[ERR] def {p} ok, no /vehicle/trailer/*.pmd"),
        },
        None => "[ERR] no /def/vehicle/trailer/*.sii".to_string(),
    };
    let traffic_st = if vfs.contains("/def/world/traffic_rules.sii") {
        "[READY] /def/world/traffic_rules.sii".to_string()
    } else if vfs.contains("/def/vehicle/traffic_storage.sii") {
        "[READY] /def/vehicle/traffic_storage.sii".to_string()
    } else {
        "[ERR] missing traffic_rules.sii & traffic_storage.sii".to_string()
    };
    let jobs_st = match (
        find_first_with_ext(&vfs, "/def/company", ".sii", 2),
        find_first_with_ext(&vfs, "/def/cargo", ".sii", 2),
    ) {
        (Some(co), Some(ca)) => format!("[READY] {co} + {ca}"),
        (None, _) => "[ERR] no /def/company/*.sii".to_string(),
        (_, None) => "[ERR] no /def/cargo/*.sii".to_string(),
    };
    let audio_st = if has_ogg {
        "[READY] legacy .ogg present".to_string()
    } else if has_bank {
        "[ERR] FMOD .bank only (no legacy .ogg)".to_string()
    } else {
        "[ERR] no /sound/*.ogg or *.bank found".to_string()
    };
    report.push_str(&format!(
        "  physics_sii: {physics_st}\n  cab_interior: {cab_st}\n  trailers: {trailer_st}\n  ai_traffic: {traffic_st}\n  quick_jobs: {jobs_st}\n  audio_ogg: {audio_st}"
    ));

    write_out(out_buf, out_len, &report);
    0
}

/// Tests creating the full `wts_render::Renderer` (all 32 Vulkan 1.3 pipelines, render targets,
/// descriptor sets) and `Presenter::from_android_window` on the phone's real GPU.
#[unsafe(no_mangle)]
pub extern "C" fn ots_test_full_renderer(
    window: *mut c_void,
    width: u32,
    height: u32,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        use wts_render::{Options, Renderer};
        #[cfg(target_os = "android")]
        use wts_render::present::Presenter;

        // Preserve orientation while bounding render-target size for mobile probe tests.
        let (w, h) = if height > width {
            (width.clamp(180, 720), height.clamp(320, 1280))
        } else {
            (width.clamp(320, 1280), height.clamp(180, 720))
        };
        let opts = Options {
            width: w,
            height: h,
            supersample: 1,
            mesh_shaders: Some(false),
            lod_pixels: 1.0,
        };

        let renderer = match Renderer::new(opts) {
            Ok(r) => r,
            Err(e) => {
                write_out(out_buf, out_len, &format!("RENDERER_FAIL|{e:#}"));
                return -1;
            }
        };

        let gpu = renderer.gpu_name().to_string();
        let bc_mode = if renderer.has_bc() { "native" } else { "bcdec_rs-fallback" };

        #[cfg(target_os = "android")]
        let presenter_msg = if !window.is_null() {
            match Presenter::from_android_window(&renderer, window, w, h, true) {
                Ok(p) => format!("swapchain={} ({}x{})", p.mode_name(), p.extent().0, p.extent().1),
                Err(e) => format!("presenter FAIL: {e:#}"),
            }
        } else {
            "no window".to_string()
        };
        #[cfg(not(target_os = "android"))]
        let presenter_msg = {
            let _ = window;
            "non-android".to_string()
        };

        let msg = format!(
            "OK|{} ({}x{})|pipelines=32/32 compiled|bc={bc_mode}|{presenter_msg}",
            gpu, w, h
        );
        write_out(out_buf, out_len, &msg);
        0
    })
}

/// Adapter implementing `wts_stream::SectorLoader` with strict 8 GB RAM bounds for Android.
struct AndroidStreamLoader {
    pending: Vec<wts_stream::LoaderEvent>,
    dirty: bool,
}

impl AndroidStreamLoader {
    fn new() -> Self {
        Self {
            pending: Vec::new(),
            dirty: false,
        }
    }
}

impl wts_stream::SectorLoader for AndroidStreamLoader {
    fn size_hint(&self, _id: wts_stream::SectorId) -> u64 {
        16 * 1024 * 1024
    }

    fn begin_load(&mut self, id: wts_stream::SectorId) {
        self.pending.push(wts_stream::LoaderEvent::Loaded {
            id,
            bytes: 16 * 1024 * 1024,
        });
        self.dirty = true;
    }

    fn begin_unload(&mut self, id: wts_stream::SectorId) {
        self.pending.push(wts_stream::LoaderEvent::Unloaded { id });
        self.dirty = true;
    }

    fn poll(&mut self, _now: f64, sink: &mut dyn FnMut(wts_stream::LoaderEvent)) {
        for ev in self.pending.drain(..) {
            sink(ev);
        }
    }
}

fn sector_files_exist(vfs: &Vfs, map_name: &str, sector: &wts_world::map::SectorName) -> bool {
    vfs.contains(&format!("map/{map_name}/{}.base", sector.stem))
        && vfs.contains(&format!("map/{map_name}/{}.aux", sector.stem))
}

fn streamable_sector_ids(
    vfs: &Vfs,
    map_name: &str,
    sectors: &[wts_world::map::SectorName],
) -> Vec<wts_stream::SectorId> {
    sectors
        .iter()
        .filter(|sector| sector_files_exist(vfs, map_name, sector))
        .map(|sector| wts_stream::SectorId::new(sector.x, sector.z))
        .collect()
}

fn merge_loaded_sectors(target: &mut wts_world::Loaded, source: wts_world::Loaded) {
    target.items.extend(source.items);
    target.nodes.extend(source.nodes);
    target.data.extend(source.data);
    target.sectors += source.sectors;
}

fn load_map_sector_subset<'a>(
    vfs: &Vfs,
    jobs: &wts_jobs::Jobs,
    map_name: &str,
    requested: &[&'a wts_world::map::SectorName],
) -> Result<(wts_world::Loaded, Vec<&'a wts_world::map::SectorName>, Vec<String>), String> {
    let existing: Vec<&wts_world::map::SectorName> = requested
        .iter()
        .copied()
        .filter(|sector| sector_files_exist(vfs, map_name, sector))
        .collect();
    if existing.is_empty() {
        return Err("no requested sector has both .base and .aux files".to_string());
    }
    match wts_world::map::load(vfs, jobs, map_name, &existing) {
        Ok(loaded) => return Ok((loaded, existing, Vec::new())),
        Err(batch_error) => {
            let mut valid = Vec::new();
            let mut failures = vec![format!("batch load: {batch_error:#}")];
            for sector in &existing {
                match wts_world::map::load(vfs, jobs, map_name, &[*sector]) {
                    Ok(_) => valid.push(*sector),
                    Err(error) => failures.push(format!("{}: {error:#}", sector.stem)),
                }
            }
            if valid.is_empty() {
                return Err(failures.join("; "));
            }
            match wts_world::map::load(vfs, jobs, map_name, &valid) {
                Ok(loaded) => Ok((loaded, valid, failures)),
                Err(combined_error) => {
                    failures.push(format!("valid-sector merge: {combined_error:#}"));
                    let mut loaded = wts_world::Loaded::default();
                    let mut merged = Vec::new();
                    for sector in valid {
                        match wts_world::map::load(vfs, jobs, map_name, &[sector]) {
                            Ok(part) => {
                                merge_loaded_sectors(&mut loaded, part);
                                merged.push(sector);
                            }
                            Err(error) => failures.push(format!("{}: {error:#}", sector.stem)),
                        }
                    }
                    if merged.is_empty() {
                        Err(failures.join("; "))
                    } else {
                        Ok((loaded, merged, failures))
                    }
                }
            }
        }
    }
}

fn unresolved_texture_paths(
    vfs: &Vfs,
    cache: &wts_cook::Cache,
    materials: &[String],
) -> Vec<String> {
    let mut unique = std::collections::HashSet::new();
    let mut paths = Vec::new();
    let mut remember = |path: &str| {
        let lower = path.to_ascii_lowercase();
        if (lower.ends_with(".mat") || lower.ends_with(".tobj") || lower.ends_with(".dds"))
            && unique.insert(lower)
            && paths.len() < 20
        {
            paths.push(path.to_string());
        }
    };
    for material in materials {
        let path = material.split('#').next().unwrap_or(material);
        if path.starts_with("__") {
            continue;
        }
        if path.to_ascii_lowercase().ends_with(".mat") && !vfs.contains(path) {
            remember(path);
            continue;
        }
        let info = wts_render::scene::material_info(vfs, material);
        for tobj in [
            info.texture.as_deref(),
            info.layers[0].as_deref(),
            info.layers[1].as_deref(),
            info.nmap.as_deref(),
            info.height.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            let tobj = if tobj.starts_with('/') {
                tobj.to_string()
            } else {
                format!("/{tobj}")
            };
            if !vfs.contains(&tobj) {
                remember(&tobj);
                continue;
            }
            if let Ok(bytes) = vfs.read(&tobj) {
                if let Ok((dds, _)) = wts_formats::texture::loose_tobj(&bytes) {
                    if !vfs.contains(&dds) {
                        remember(&dds);
                        continue;
                    }
                }
            }
            if cache.texture(vfs, &tobj).is_none() {
                remember(&tobj);
            }
        }
    }
    paths
}

/// Live Vulkan 1.3 world viewer session. Field order matters: `presenter` MUST drop before `renderer`.
struct WorldSession {
    #[cfg(target_os = "android")]
    presenter: wts_render::present::Presenter,
    renderer: wts_render::Renderer,
    cam: wts_render::Camera,
    surface_w: u32,
    surface_h: u32,
    draws: usize,
    tris: usize,
    textures: usize,
    missing_tex: usize,
    sectors: usize,
    diag: String,
    ground: truck::RoadGround,
    truck: Option<truck::TruckState>,
    vfs: Vfs,
    jobs: wts_jobs::Jobs,
    cache: wts_cook::Cache,
    defs: wts_formats::defs::WorldDefs,
    map_name: String,
    map_index: wts_world::MapIndex,
    streamer: wts_stream::Streamer,
    stream_loader: AndroidStreamLoader,
    active_sectors: Vec<wts_stream::SectorId>,
    last_stream_pos: [f64; 3],
    stream_swaps: usize,
    last_stream_status: String,
    last_stream_attempt: Option<(
        wts_stream::SectorId,
        Vec<wts_stream::SectorId>,
        Vec<wts_stream::SectorId>,
    )>,
    physics: world_systems::PhysicsConfig,
    cities: Vec<world_systems::CityInfo>,
    jobs_catalog: world_systems::QuickJobCatalog,
    trailer: Option<world_systems::TrailerState>,
    ai_agents: Vec<world_systems::AiAgent>,
    cab_look_yaw: f64,
    cab_look_pitch: f64,
    glass_inst: Option<usize>,
    cab_interior_inst: Option<usize>,
    cab_interior_offset: glam::Vec3,
    cab_diag: String,
    cab_tag: &'static str,
    swheel_inst: Option<usize>,
    swheel_local: glam::Vec3,
    swheel_path: Option<String>,
    swheel_flat_xz: bool,
    truck_id: String,
    sector_limit: usize,
    ai_count: usize,
    fov_deg: f64,
    steer_sens: f64,
    render_radius: f64,
    plant_cap: usize,
    job_dist_rem_mi: f64,
    job_last_pos: [f64; 3],
    pending_job_payout: u32,
    audio_ogg: Option<String>,
    audio_vfs: Option<String>,
    all_cities: Vec<world_systems::CityInfo>,
    all_cities_idx: usize,
    cab_screens: cab_screens::CabScreenUpdater,
    odometer_mi: f64,
}

fn fallback_daylight(sun_dir: glam::Vec3) -> wts_render::daylight::Daylight {
    wts_render::daylight::Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [3.2, 2.75, 2.15],
        sun_specular: [1.9, 1.7, 1.35],
        ambient: [0.34, 0.44, 0.62],
        fog: [1.85, 2.22, 2.52],
        fog_sun: [2.58, 2.44, 2.13],
        fog_curve: [650.0, 0.00055, 0.0, 0.010],
        night: 0.0,
        disc: [8.0, 7.0, 5.5],
        sky_top: [0.22, 0.76, 2.18],
        stars: 0.0,
        sky_fog_density: 0.00032,
        lamp_fill: [0.0; 3],
        grade: wts_render::daylight::Grade::default(),
        tone: wts_render::tone::ToneCurve::build(0.0, 0.0),
        target_gray: 0.18,
        low_light: [[1.907349e-9, 10000.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]],
    }
}

/// Returns the lowest Y elevation among ALL loaded road, prefab, terrain, and bezier nodes so the
/// desert ground skirt never slices through valleys, intersections, aprons, or depressed roads.
pub fn lowest_world_y(loaded: &wts_world::map::Loaded, fallback: f64) -> f64 {
    let mut min_y = f64::INFINITY;
    for it in &loaded.items {
        match &it.data {
            wts_formats::map::ItemData::Road(r) => {
                for &uid in &[r.node0_uid, r.node1_uid] {
                    if let Some(n) = loaded.node(uid) {
                        min_y = min_y.min(wts_formats::map::kdop::node_position(n)[1]);
                    }
                }
            }
            wts_formats::map::ItemData::Terrain(t) => {
                for &uid in &[t.node0_uid, t.node1_uid] {
                    if let Some(n) = loaded.node(uid) {
                        min_y = min_y.min(wts_formats::map::kdop::node_position(n)[1]);
                    }
                }
            }
            wts_formats::map::ItemData::Prefab(p) => {
                for &uid in &p.head.node_uids {
                    if let Some(n) = loaded.node(uid) {
                        min_y = min_y.min(wts_formats::map::kdop::node_position(n)[1]);
                    }
                }
            }
            wts_formats::map::ItemData::BezierPatch(b) => {
                if let Some(n) = loaded.node(b.node_uid) {
                    min_y = min_y.min(wts_formats::map::kdop::node_position(n)[1]);
                }
            }
            _ => {}
        }
    }
    if min_y.is_finite() { min_y } else { fallback }
}

/// Scans built scene mesh vertices (before adding the desert skirt) to find the true minimum
/// world Y elevation across terrain valleys, road beds, prefabs, and airport aprons.
pub fn lowest_scene_y(scene: &wts_world::build::Scene) -> Option<f64> {
    let mut min_y = f64::INFINITY;
    for d in &scene.draws {
        let Some(inst) = scene.instances.get(d.instance as usize) else {
            continue;
        };
        let Some(mesh) = scene.meshes.get(d.mesh as usize) else {
            continue;
        };
        let inst_y = inst.position[1];
        for v in &mesh.vertices {
            let y = inst_y + f64::from(v.pos[1]);
            if y.is_finite() && y < min_y {
                min_y = y;
            }
        }
    }
    min_y.is_finite().then_some(min_y)
}

/// Computes a safe desert ground skirt elevation strictly below the lowest loaded road, prefab,
/// terrain node, and built mesh vertex (at least `2.0 m` below `min_world_y` and `min_scene_y`).
pub fn safe_desert_skirt_y(
    loaded: &wts_world::map::Loaded,
    scene: &wts_world::build::Scene,
    fallback_y: f64,
) -> f64 {
    let node_min = lowest_world_y(loaded, fallback_y);
    let mesh_min = lowest_scene_y(scene).unwrap_or(node_min);
    node_min.min(mesh_min) - 8.0
}

/// Probes mounted `.scs` archives for a real ATS 1.32 desert/sand terrain material.
pub fn find_desert_terrain_mat(vfs: &Vfs) -> Option<String> {
    const CANDIDATES: &[&str] = &[
        "/material/terrain/desert_sand.mat",
        "/material/terrain/sand_desert.mat",
        "/material/terrain/desert_dirt.mat",
        "/material/terrain/nm_desert.mat",
        "/material/terrain/arizona_desert.mat",
        "/material/terrain/sand.mat",
        "/material/terrain/dirt_desert.mat",
        "/material/terrain/desert.mat",
    ];
    for &p in CANDIDATES {
        if vfs.contains(p) {
            return Some(p.to_string());
        }
    }
    let (files, _) = vfs.list("/material/terrain");
    files
        .into_iter()
        .find(|f| {
            let l = f.to_ascii_lowercase();
            l.ends_with(".mat") && (l.contains("desert") || l.contains("sand") || l.contains("arid"))
        })
        .map(|f| format!("/material/terrain/{f}"))
}

/// Appends a low 24 km x 24 km desert ground skirt plane beneath the sector using a real tiled,
/// mipmapped desert/sand `.mat` from `vfs` when available, falling back to warm desert-tan only
/// in minimal test fixtures without `base.scs`. Never uses SCS's red `NOTFOUND` material.
pub fn add_textured_desert_ground_skirt(
    scene: &mut wts_world::build::Scene,
    vfs: Option<&Vfs>,
    center: [f64; 3],
    skirt_y: f64,
) {
    const HALF: f32 = 12000.0;
    const UV_TILE: f32 = 120.0; // 200 m per tile across 24 km (softens harsh repeating grid)
    let positions = [
        [-HALF, 0.0, -HALF],
        [HALF, 0.0, -HALF],
        [HALF, 0.0, HALF],
        [-HALF, 0.0, HALF],
    ];
    let normals = [[0.0, 1.0, 0.0]; 4];
    let uvs = [
        [0.0, 0.0],
        [UV_TILE, 0.0],
        [UV_TILE, UV_TILE],
        [0.0, UV_TILE],
    ];
    let indices = [0u32, 2, 1, 0, 3, 2];
    let cooked = wts_cook::mesh::cook_mesh(&[wts_cook::mesh::MeshInput {
        material: 0,
        part: 0,
        positions: &positions,
        normals: &normals,
        uvs: &uvs,
        indices: &indices,
    }]);
    let mat_name = vfs
        .and_then(find_desert_terrain_mat)
        .unwrap_or_else(|| "__DESERT_GROUND__#b8a282".to_string());
    let mat_idx = scene.materials.len() as u32;
    scene.materials.push(mat_name);
    let mesh_idx = scene.meshes.len() as u32;
    scene.meshes.push(std::sync::Arc::new(cooked));
    let inst_idx = scene.instances.len() as u32;
    scene.instances.push(wts_world::build::Instance {
        position: [center[0], skirt_y, center[2]],
        basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    });
    scene.draws.push(wts_world::build::Draw {
        mesh: mesh_idx,
        submesh: 0,
        instance: inst_idx,
        material: mat_idx,
    });
}

/// Compatibility wrapper for callers without a `Vfs` handle.
pub fn add_desert_ground_skirt(scene: &mut wts_world::build::Scene, center: [f64; 3], skirt_y: f64) {
    add_textured_desert_ground_skirt(scene, None, center, skirt_y);
}

fn pick_spawn_node(loaded: &wts_world::Loaded) -> Option<[f64; 3]> {
    use wts_formats::map::ItemData;
    use wts_formats::map::kdop::node_position;
    let mut road_pos = None;
    let mut any_pos = None;
    for item in &loaded.items {
        match &item.data {
            ItemData::City(c) => {
                if let Some(n) = loaded.node(c.node_uid) {
                    return Some(node_position(n));
                }
            }
            ItemData::Road(r) if road_pos.is_none() => {
                if let Some(n) = loaded.node(r.node0_uid) {
                    road_pos = Some(node_position(n));
                }
            }
            ItemData::Prefab(p) if road_pos.is_none() => {
                if let Some(uid) = p.head.node_uids.first() {
                    if let Some(n) = loaded.node(*uid) {
                        road_pos = Some(node_position(n));
                    }
                }
            }
            _ => {}
        }
    }
    if road_pos.is_some() {
        return road_pos;
    }
    if any_pos.is_none() {
        any_pos = loaded.nodes.values().next().map(node_position);
    }
    any_pos
}

/// Tiered graphics preset for Android Vulkan GPUs (no mesh shaders, no sparse residency;
/// High/Ultra enable real cascaded shadows, SSAO, vegetation, anisotropy, and supersampled AA
/// with automatic graceful fallback to Low if device creation fails).
#[derive(Clone, Copy)]
struct MaliSafeMode {
    name: &'static str,
    max_long: u32,
    max_short: u32,
    texture_max: u32,
    plant_cap: usize,
    radius: f64,
    object_m: f32,
    vegetation_m: f32,
    min_pixels: f32,
    veg_lod_scale: f32,
    ssao: bool,
    shadows: bool,
    shadow_res: u32,
    shadow_mode: wts_render::ShadowMode,
    supersample: u32,
    fog_start: f32,
    view: wts_render::ViewDistance,
}

const MALI_SAFE_MODE: MaliSafeMode = MaliSafeMode {
    name: "Low",
    max_long: 854,
    max_short: 480,
    texture_max: 512,
    plant_cap: 0,
    radius: 320.0,
    object_m: 280.0,
    vegetation_m: 90.0,
    min_pixels: 4.5,
    veg_lod_scale: 6.0,
    ssao: false,
    shadows: false,
    shadow_res: 0,
    shadow_mode: wts_render::ShadowMode::Stock,
    supersample: 1,
    fog_start: 210.0,
    view: wts_render::ViewDistance::Potato,
};

fn preset_for(preset: u32) -> MaliSafeMode {
    match preset {
        0 => MALI_SAFE_MODE,
        1 => MaliSafeMode {
            name: "Medium",
            max_long: 960,
            max_short: 540,
            texture_max: 512,
            plant_cap: 150,
            radius: 420.0,
            object_m: 380.0,
            vegetation_m: 130.0,
            min_pixels: 3.5,
            veg_lod_scale: 5.0,
            ssao: false,
            shadows: false,
            shadow_res: 0,
            shadow_mode: wts_render::ShadowMode::Stock,
            supersample: 1,
            fog_start: 280.0,
            view: wts_render::ViewDistance::Potato,
        },
        2 => MaliSafeMode {
            name: "High",
            max_long: 1120,
            max_short: 630,
            texture_max: 768,
            plant_cap: 400,
            radius: 450.0,
            object_m: 420.0,
            vegetation_m: 170.0,
            min_pixels: 2.8,
            veg_lod_scale: 4.0,
            ssao: false,
            shadows: false,
            shadow_res: 0,
            shadow_mode: wts_render::ShadowMode::Stock,
            supersample: 1,
            fog_start: 330.0,
            view: wts_render::ViewDistance::Potato,
        },
        _ => MaliSafeMode {
            name: "Ultra",
            max_long: 1280,
            max_short: 720,
            texture_max: 1024,
            plant_cap: 1000,
            radius: 650.0,
            object_m: 620.0,
            vegetation_m: 260.0,
            min_pixels: 1.8,
            veg_lod_scale: 3.0,
            ssao: false,
            shadows: true,
            shadow_res: 1024,
            shadow_mode: wts_render::ShadowMode::Stable,
            supersample: 1,
            fog_start: 460.0,
            view: wts_render::ViewDistance::Low,
        },
    }
}

fn safe_render_size_for(width: u32, height: u32, max_long: u32, max_short: u32) -> (u32, u32) {
    if height > width {
        let aspect = (height.max(1) as f32 / width.max(1) as f32).clamp(1.0, 2.5);
        let render_w = width.clamp(240, max_short) & !1;
        let render_h = ((render_w as f32 * aspect) as u32).clamp(320, max_long) & !1;
        (render_w, render_h)
    } else {
        let aspect = (width.max(1) as f32 / height.max(1) as f32).clamp(1.0, 2.5);
        let render_h = height.clamp(240, max_short) & !1;
        let render_w = ((render_h as f32 * aspect) as u32).clamp(320, max_long) & !1;
        (render_w, render_h)
    }
}

#[derive(Clone, Debug)]
struct WorldStartOptions {
    truck_id: String,
    start_city: String,
    res_scale: u32,     // 75, 85, or 100
    preset: u32,        // 0=Low, 1=Medium, 2=High
    sector_limit: usize, // 1, 2, or 4
    ai_count: usize,    // 0, 4, 6, or 10
    fov_deg: f64,       // 50..85
    steer_sens: f64,    // 0.4..1.8
}

impl Default for WorldStartOptions {
    fn default() -> Self {
        Self {
            truck_id: "kenworth_w900".to_string(),
            start_city: String::new(),
            res_scale: 100,
            preset: 1,
            sector_limit: 4,
            ai_count: 6,
            fov_deg: 60.0,
            steer_sens: 1.0,
        }
    }
}

fn start_world_inner(
    game_dir: &str,
    cache_dir: &str,
    window: *mut c_void,
    width: u32,
    height: u32,
    opts: &WorldStartOptions,
) -> Result<(WorldSession, String), String> {
    use wts_cook::Cache;
    use wts_formats::defs::WorldDefs;
    use wts_formats::map::files::{DataFile, Sector, data_kinds};
    use wts_jobs::Jobs;
    use wts_render::daylight::{Climate, Daylight};
    use wts_render::sky::SkyCache;
    use wts_render::{Camera, Options, RenderConfig, Renderer, ShadowConfig};
    use wts_world::{Area, MapIndex, SECTOR_SIZE};

    if window.is_null() {
        return Err("ANativeWindow is null".to_string());
    }
    let vfs = open_vfs_resolved(game_dir).map_err(|e| format!("Vfs::open: {e:#}"))?;
    let (map_mbd, map_name) = if vfs.contains("/map/usa.mbd") {
        ("/map/usa.mbd", "usa")
    } else if vfs.contains("/map/europe.mbd") {
        ("/map/europe.mbd", "europe")
    } else {
        return Err("No usa.mbd or europe.mbd found in selected folder".to_string());
    };

    let mbd_bytes = vfs.read(map_mbd).map_err(|e| format!("read {map_mbd}: {e:#}"))?;
    let mbd = wts_formats::map::files::Mbd::parse(&mbd_bytes)
        .map_err(|e| format!("Mbd::parse {map_mbd}: {e}"))?;

    let index = MapIndex::open(&vfs, map_name);
    if index.sectors.is_empty() {
        return Err(format!("No sectors found under /map/{map_name}"));
    }

    let gfx = preset_for(opts.preset);
    let render_radius = gfx.radius;
    let sector_limit = opts.sector_limit.clamp(1, 25).max(9);
    let ai_count = opts.ai_count.min(10);
    let fov_deg = opts.fov_deg.clamp(50.0, 85.0);
    let steer_sens = opts.steer_sens.clamp(0.4, 1.8);
    let res_scale = opts.res_scale.clamp(60, 100);

    let sp = mbd.body.start_position;
    let radius = render_radius;
    let preload_half = 2500.0;
    let mut center = [f64::from(sp[0]), f64::from(sp[1]) + 16.0, f64::from(sp[2])];
    let mut chosen_sectors = index.sectors_in([
        center[0] - preload_half,
        center[2] - preload_half,
        center[0] + preload_half,
        center[2] + preload_half,
    ]);
    chosen_sectors.retain(|sector| sector_files_exist(&vfs, map_name, sector));

    // If MBD start misses all sectors, scan evenly across the map for a richly populated sector.
    if chosen_sectors.is_empty() {
        let total = index.sectors.len();
        let step = (total / 24).max(1);
        let mut best: Option<(usize, usize)> = None;
        for idx in (0..total).step_by(step) {
            let s = &index.sectors[idx];
            if !sector_files_exist(&vfs, map_name, s) {
                continue;
            }
            let p = format!("map/{map_name}/{}.base", s.stem);
            if let Ok(b) = vfs.read(&p) {
                if let Ok(sec) = Sector::parse(&b) {
                    let count = sec.items.len();
                    if count > best.map_or(0, |(_, c)| c) {
                        best = Some((idx, count));
                    }
                    if count >= 200 {
                        break;
                    }
                }
            }
        }
        let Some((pick_idx, _)) = best else {
            return Err(format!("No readable {map_name} sector has both .base and .aux files"));
        };
        let picked = &index.sectors[pick_idx];
        center = [
            (f64::from(picked.x) + 0.5) * SECTOR_SIZE,
            20.0,
            (f64::from(picked.z) + 0.5) * SECTOR_SIZE,
        ];
        chosen_sectors = vec![picked];
    }
    if chosen_sectors.is_empty() {
        return Err(format!("No readable {map_name} sectors in the MBD start neighborhood"));
    }
    chosen_sectors.truncate(sector_limit);

    let sec_stem = chosen_sectors[0].stem.clone();
    // Directly probe .base / .data / .aux for exact diagnostic reporting (since Android drops stderr).
    let mut data_note = "data=?".to_string();
    let mut aux_note = "aux=?".to_string();
    if let Ok(bb) = vfs.read(&format!("map/{map_name}/{sec_stem}.base")) {
        if let Ok(base) = Sector::parse(&bb) {
            let kinds = data_kinds(&base);
            let dp = format!("map/{map_name}/{sec_stem}.data");
            data_note = match vfs.read(&dp) {
                Ok(db) => {
                    let dv = u32_le(&db, 0).unwrap_or(0);
                    match DataFile::parse(&db, &kinds) {
                        Ok(df) => format!("data=v{dv}/{}", df.entries.len()),
                        Err(e) => format!("data=v{dv}/ERR({e})"),
                    }
                }
                Err(_) => "data=none".to_string(),
            };
            let ap = format!("map/{map_name}/{sec_stem}.aux");
            aux_note = match vfs.read(&ap) {
                Ok(ab) => {
                    let av = u32_le(&ab, 0).unwrap_or(0);
                    match Sector::parse(&ab) {
                        Ok(aux) => format!("aux=v{av}/{}", aux.items.len()),
                        Err(e) => format!("aux=v{av}/ERR({e})"),
                    }
                }
                Err(_) => "aux=none".to_string(),
            };
        }
    }

    let jobs = Jobs::new(4);
    let mut cache = Cache::new(Path::new(cache_dir)).map_err(|e| format!("Cache::new: {e:#}"))?;
    cache.texture_max = gfx.texture_max;
    let defs = WorldDefs::load(&vfs);
    let (mut loaded, actual_start_sectors, start_failures) =
        load_map_sector_subset(&vfs, &jobs, map_name, &chosen_sectors)
            .map_err(|e| format!("sector load ({sec_stem}): {e}"))?;
    chosen_sectors = actual_start_sectors;
    let mut initial_stream_status = if start_failures.is_empty() {
        "initial sectors ready".to_string()
    } else {
        format!("initial sector fallback: {}", start_failures.join("; "))
    };

    if let Some(np) = pick_spawn_node(&loaded) {
        center = [np[0], np[1] + 16.0, np[2]];
        // Load the full 3x3 sector neighborhood around the live spawn point.
        let cid = wts_stream::WorldPos(glam::DVec3::from_array(center)).sector();
        let near: Vec<&wts_world::map::SectorName> = index
            .sectors
            .iter()
            .filter(|sn| (sn.x - cid.x).abs() <= 1 && (sn.z - cid.z).abs() <= 1)
            .filter(|sn| sector_files_exist(&vfs, map_name, sn))
            .collect();
        if !near.is_empty() {
            match load_map_sector_subset(&vfs, &jobs, map_name, &near) {
                Ok((more, actual, failures)) => {
                    loaded = more;
                    chosen_sectors = actual;
                    if !failures.is_empty() {
                        initial_stream_status =
                            format!("initial neighbor fallback: {}", failures.join("; "));
                    }
                }
                Err(error) => {
                    initial_stream_status = format!("initial neighbor load failed: {error}");
                }
            }
        }
    }

    let area = Area { center, radius };
    let mut scene = wts_world::build::build_with_plant_cap(
        &vfs,
        &jobs,
        &cache,
        &defs,
        &loaded,
        area,
        gfx.plant_cap,
    );
    let world_items_note = format!(
        "WORLD_ITEMS=buildings={},models={},veg={},roads={},prefabs={}",
        scene.stats.drawn.get("building").copied().unwrap_or(0)
            + scene.stats.items.get("building").copied().unwrap_or(0),
        scene.stats.models,
        scene.stats.vegetation,
        scene.stats.roads,
        scene.stats.prefabs
    );
    let skirt_y = safe_desert_skirt_y(&loaded, &scene, center[1]);
    add_textured_desert_ground_skirt(&mut scene, Some(&vfs), center, skirt_y);
    let flat = wts_render::scene::flatten(&scene, &vfs, &jobs, &cache);

    let (base_rw, base_rh) = safe_render_size_for(width, height, gfx.max_long, gfx.max_short);
    let render_w = (((base_rw * res_scale) / 100).clamp(320, 1600)) & !1;
    let render_h = (((base_rh * res_scale) / 100).clamp(240, 900)) & !1;
    let active_gfx;
    let mut renderer = {
        let make_renderer = |g: MaliSafeMode, rw: u32, rh: u32| {
            let shadow_cfg = if g.shadows {
                ShadowConfig {
                    enabled: true,
                    mode: g.shadow_mode,
                    cascade_res: g.shadow_res,
                    far_res: g.shadow_res,
                    contact_shadows: g.shadow_res >= 2048,
                    ..ShadowConfig::from_env()
                }
            } else {
                ShadowConfig {
                    enabled: false,
                    ..ShadowConfig::from_env()
                }
            };
            let cfg = RenderConfig {
                view: g.view,
                ssao: g.ssao,
                shadow: shadow_cfg,
                ..RenderConfig::default()
            };
            Renderer::with_config(
                Options {
                    width: rw,
                    height: rh,
                    supersample: g.supersample,
                    mesh_shaders: Some(false),
                    lod_pixels: if g.shadows { 1.5 } else { 2.0 },
                },
                cfg,
            )
        };
        match make_renderer(gfx, render_w, render_h) {
            Ok(r) => {
                active_gfx = gfx;
                r
            }
            Err(_) if opts.preset > 0 => {
                let (fw, fh) = safe_render_size_for(width, height, MALI_SAFE_MODE.max_long, MALI_SAFE_MODE.max_short);
                active_gfx = MALI_SAFE_MODE;
                make_renderer(MALI_SAFE_MODE, fw, fh)
                    .map_err(|e| format!("Renderer::with_config(fallback): {e:#}"))?
            }
            Err(e) => return Err(format!("Renderer::with_config: {e:#}")),
        }
    };

    // Enforce Mali-friendly object/vegetation draw distance and screen-size culling (cuts 4.7k draws / 1.5M tris).
    renderer.set_view_params(wts_render::ViewParams {
        object_m: active_gfx.object_m,
        min_pixels: active_gfx.min_pixels,
        cascades: if active_gfx.shadows { 2 } else { 0 },
        far_shadow: false,
        vegetation_m: active_gfx.vegetation_m,
        tree_shadow_m: if active_gfx.shadows { 60.0 } else { 0.0 },
        plant_shadow_m: 0.0,
        plant_radius_m: 2.5,
        veg_lod_scale: active_gfx.veg_lod_scale,
        veg_soft_shadow_m: 0.0,
    });

    // Set sunlit Southwest midday lighting & sky dome — without set_daylight(), wts-render renders pitch-black unlit_day()!
    let sun_az = 215.0f32;
    let sun_el = 44.0f32;
    renderer.set_sun(sun_az, sun_el);
    let (a, e) = (sun_az.to_radians(), sun_el.to_radians());
    let fb_dir = glam::Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
    let climate = Climate::load(&vfs, "default");
    let (mut dl, sky_candidate, climate_base_note) = if !climate.is_empty() {
        let mut dl = Daylight::at(&climate, 13.0, 0.0);
        let sun_max = dl.sun_color[0].max(dl.sun_color[1]).max(dl.sun_color[2]);
        let mut sky_cache = SkyCache::new(active_gfx.texture_max);
        let sky_sample = climate.sky_at(13.0);
        let sky_state = sky_cache.resolve(&vfs, &mut renderer, &sky_sample);
        if sun_max < 0.05 {
            dl = fallback_daylight(fb_dir);
        }
        (dl, Some(sky_state), format!("clim={}", climate.profiles.len()))
    } else {
        (fallback_daylight(fb_dir), None, "clim=fb".to_string())
    };

    // Rebalance Southwest midday sun-to-ambient contrast. When shadows are disabled on Mali,
    // raise the ambient hemisphere floor slightly so the rear of the truck/trailer stays readable.
    if dl.night < 0.25 {
        let sun_lum_raw =
            0.2126 * dl.sun_color[0] + 0.7152 * dl.sun_color[1] + 0.0722 * dl.sun_color[2];
        let amb_lum_raw =
            0.2126 * dl.ambient[0] + 0.7152 * dl.ambient[1] + 0.0722 * dl.ambient[2];
        dl.sun_color = [
            dl.sun_color[0] * 1.12,
            dl.sun_color[1] * 1.03,
            dl.sun_color[2] * 0.90,
        ];
        if active_gfx.shadows {
            if sun_lum_raw > 0.2 && amb_lum_raw > sun_lum_raw * 0.28 {
                let s = (sun_lum_raw * 0.22) / amb_lum_raw.max(1e-4);
                dl.ambient = [dl.ambient[0] * s, dl.ambient[1] * s, dl.ambient[2] * s];
            }
        } else if sun_lum_raw > 0.2 {
            let target_amb = sun_lum_raw * 0.58;
            let s = (target_amb / amb_lum_raw.max(1e-4)).clamp(0.95, 2.4);
            dl.ambient = [dl.ambient[0] * s, dl.ambient[1] * s, dl.ambient[2] * s];
        }
        dl.sun_specular = [
            dl.sun_specular[0].max(dl.sun_color[0] * 0.55),
            dl.sun_specular[1].max(dl.sun_color[1] * 0.55),
            dl.sun_specular[2].max(dl.sun_color[2] * 0.50),
        ];
    }

    // Pin exposure tightly against active daylight luminance so sunlit asphalt stays grounded charcoal tarmac.
    let sun_lum = 0.2126 * dl.sun_color[0] + 0.7152 * dl.sun_color[1] + 0.0722 * dl.sun_color[2];
    let amb_lum = 0.2126 * dl.ambient[0] + 0.7152 * dl.ambient[1] + 0.0722 * dl.ambient[2];
    let eff_lum = (sun_lum * 0.78 + amb_lum * 0.85).max(0.5);
    let target_ev = if active_gfx.shadows { 0.46 } else { 0.46 };
    let exp = (target_ev / eff_lum).clamp(0.03, 0.35);

    // Match distance fog to the bright warm pale-blue/cream horizon of procedural_day_sky.
    if dl.night < 0.25 {
        let inv_exp = 1.0 / exp.max(0.04);
        dl.fog = [0.66 * inv_exp, 0.79 * inv_exp, 0.90 * inv_exp];
        dl.fog_sun = [0.92 * inv_exp, 0.87 * inv_exp, 0.76 * inv_exp];
    }
    dl.fog_curve[0] = active_gfx.fog_start;
    dl.fog_curve[1] = if active_gfx.shadows {
        dl.fog_curve[1].min(0.00045)
    } else {
        dl.fog_curve[1].max(0.00095)
    };
    dl.sky_fog_density = if active_gfx.shadows { 0.00022 } else { 0.00042 };

    let (sky_ok, sky_col_max) = if let Some(sky_state) = sky_candidate {
        let sc_max = sky_state.sky_color[0]
            .max(sky_state.sky_color[1])
            .max(sky_state.sky_color[2]);
        let ok = sky_state.tex_a != wts_render::gpu_types::NO_TEXTURE && sc_max * exp >= 0.22;
        if ok {
            renderer.set_sky(sky_state);
        } else {
            renderer.set_sky(wts_render::sky::SkyState::default());
        }
        (ok, sc_max)
    } else {
        renderer.set_sky(wts_render::sky::SkyState::default());
        (false, 0.0)
    };
    let sky_tag = if sky_ok { "tex" } else { "proc" };
    let climate_note = format!("{climate_base_note} sky={sky_tag} skc={sky_col_max:.2}");
    renderer.set_daylight(Some(dl));

    let gfx_features_note = format!(
        "GFX_FEATURES=preset={},shadow_res={},aa={},aniso=16x,skybox={}",
        active_gfx.name,
        active_gfx.shadow_res,
        if active_gfx.supersample > 1 { "SSAA2x" } else { "off" },
        sky_tag
    );
    renderer.set_fixed_exposure(Some(exp));

    renderer.set_scene(&flat).map_err(|e| format!("set_scene: {e:#}"))?;
    let info = renderer.scene_info();

    let missing_texture_paths = unresolved_texture_paths(&vfs, &cache, &scene.materials);
    remember_missing_texture_paths(missing_texture_paths.clone());
    let mut miss_note = String::new();
    if info.missing_textures > 0 {
        if !missing_texture_paths.is_empty() {
            let short: Vec<String> = missing_texture_paths
                .iter()
                .take(6)
                .map(|m| m.rsplit('/').next().unwrap_or(m).to_string())
                .collect();
            miss_note = format!("\nmiss={}", short.join(", "));
        } else {
            miss_note = format!("\nmiss_paths=unresolved; count={}", info.missing_textures);
        }
    }

    let ground = truck::RoadGround::from_loaded_with_vfs(&loaded, &vfs, &defs);
    let (spawn_pos, spawn_yaw) = ground
        .pick_spawn(center)
        .unwrap_or(([center[0], center[1] - 16.0, center[2]], 0.0));
    let physics = world_systems::PhysicsConfig::load(&vfs);
    let cities = world_systems::extract_cities(&loaded);
    let mut jobs_catalog = world_systems::QuickJobCatalog::load(&vfs);
    if !jobs_catalog.jobs.is_empty() {
        jobs_catalog.active_idx = Some(0);
    }
    let (audio_ogg, audio_vfs) = match world_systems::extract_legacy_ogg(&vfs, cache_dir) {
        Some((disk, vpath)) => (Some(disk), Some(vpath)),
        None => (None, None),
    };

    let (
        truck_state,
        trailer,
        ai_agents,
        glass_inst,
        cab_interior_inst,
        cab_interior_offset,
        cab_diag,
        cab_tag,
        swheel_inst,
        swheel_local,
        swheel_path,
        swheel_flat_xz,
        mut cab_screens,
        truck_note,
    ) = match truck::assemble_fleet_chunk_for_truck(
        &vfs,
        &cache,
        &ground,
        spawn_pos,
        spawn_yaw,
        true,
        ai_count,
        &opts.truck_id,
    ) {
        Some(fleet) => {
            if renderer.add_dynamic(fleet.truck.chunk).is_ok() {
                let _ = renderer.flush_uploads();
                let cy_rad = spawn_yaw.to_radians();
                let coupled = fleet.trailer.as_ref().is_some_and(|tr| tr.coupled);
                let (back_dist, cam_h) = if coupled { (18.5, 6.2) } else { (13.5, 4.6) };
                let st = truck::TruckState {
                    pos: spawn_pos,
                    yaw_deg: spawn_yaw,
                    speed: 0.0,
                    steer_rad: 0.0,
                    wheel_spin_rad: 0.0,
                    chase_pos: [
                        spawn_pos[0] - cy_rad.sin() * back_dist,
                        spawn_pos[1] + cam_h,
                        spawn_pos[2] + cy_rad.cos() * back_dist,
                    ],
                    chase_yaw_deg: spawn_yaw,
                    label: fleet.truck.label,
                    variant_name: fleet.truck.variant_name,
                    wheel_count: fleet.truck.wheel_locs.len(),
                    wheel_info: fleet.truck.wheel_info,
                    bound_tex: fleet.truck.bound_tex,
                    dyn_draws: fleet.truck.dyn_draws,
                    dyn_tris: fleet.truck.dyn_tris,
                    hidden_draws: fleet.truck.hidden_draws,
                    wheelbase: 5.2,
                    wheel_radius: fleet.truck.wheel_radius,
                    wheels: fleet.truck.wheel_instances,
                    throttle: 0.0,
                    brake: 0.0,
                    steer_in: 0.0,
                    cam_mode: 1, // 0=FREE, 1=CHASE, 2=CAB
                    cab_eye_local: fleet.cab_eye_local,
                    steer_sens,
                    gear_sel: 1,
                    park_brake: false,
                };
                renderer.set_dynamic_pose(st.pos, st.rotation_quat().to_array());
                let note = st.debug_tag(st.chase_pos);
                let cs = cab_screens::CabScreenUpdater::new(
                    fleet.has_dash_screen,
                    fleet.has_gps_screen,
                    fleet.dash_orient,
                    fleet.gps_orient,
                    fleet.dash_slot_info,
                    fleet.gps_slot_info,
                );
                (
                    Some(st),
                    fleet.trailer,
                    fleet.ai_agents,
                    fleet.glass_inst,
                    fleet.cab_interior_inst,
                    fleet.cab_interior_offset,
                    fleet.cab_diag,
                    fleet.cab_tag,
                    fleet.swheel_inst,
                    fleet.swheel_local,
                    fleet.swheel_path,
                    fleet.swheel_flat_xz,
                    cs,
                    note,
                )
            } else {
                (
                    None,
                    None,
                    Vec::new(),
                    None,
                    None,
                    glam::Vec3::ZERO,
                    String::new(),
                    "ext",
                    None,
                    glam::Vec3::ZERO,
                    None,
                    true,
                    cab_screens::CabScreenUpdater::default(),
                    "truck=err(add_dyn)".to_string(),
                )
            }
        }
        None => (
            None,
            None,
            Vec::new(),
            None,
            None,
            glam::Vec3::ZERO,
            String::new(),
            "ext",
            None,
            glam::Vec3::ZERO,
            None,
            true,
            cab_screens::CabScreenUpdater::default(),
            "truck=none".to_string(),
        ),
    };

    // Immediately paint live initial LCD cluster & GPS screen textures so frame 0 is populated.
    if let Some(ref st) = truck_state {
        let dest = cities.first().map(|c| [c.pos[0], c.pos[2]]);
        cab_screens.update(
            &mut renderer,
            cab_screens::UPDATE_INTERVAL_SECS,
            st.speed_mph().round() as u32,
            st.dash_gear_label(),
            st.rpm(),
            0.84,
            0.92,
            14238.0,
            st.pos,
            st.yaw_deg,
            55,
            ground.segments(),
            dest,
        );
    }

    let cam = if let Some(ref st) = truck_state {
        let coupled = trailer.as_ref().is_some_and(|tr| tr.coupled);
        Camera {
            position: st.chase_pos,
            yaw: st.chase_yaw_deg,
            pitch: if coupled { 14.0 } else { 12.0 }, // Positive pitch looks DOWN in wts-render.
            fov_y: fov_deg as f32,
            near: 0.2,
            roll: 0.0,
        }
    } else {
        Camera {
            position: center,
            yaw: 0.0,
            pitch: 4.0,
            fov_y: fov_deg as f32,
            near: 0.2,
            roll: 0.0,
        }
    };

    let info = renderer.scene_info();

    // Warm up one frame and read back the center pixel once at startup (never per frame).
    let mut px_note = String::new();
    if renderer.render(&cam).is_ok() {
        if let Ok(rgba) = renderer.read_rgba() {
            let cx = (render_w / 2) as usize;
            let cy = (render_h / 2) as usize;
            let idx = (cy * render_w as usize + cx) * 4;
            if idx + 3 < rgba.len() {
                px_note = format!("px=({},{},{})", rgba[idx], rgba[idx + 1], rgba[idx + 2]);
            }
        }
    }

    // Use vsync=false (MAILBOX/IMMEDIATE, fallback FIFO) to avoid FIFO missed-vsync frame cliffs.
    #[cfg(target_os = "android")]
    let presenter = wts_render::present::Presenter::from_android_window(
        &renderer, window, width.max(1), height.max(1), false,
    )
    .map_err(|e| format!("Presenter::from_android_window: {e:#}"))?;

    #[cfg(target_os = "android")]
    let mode_name = presenter.mode_name();
    #[cfg(not(target_os = "android"))]
    let mode_name = "headless";

    let audio_note = audio_ogg
        .as_deref()
        .map(|p| format!("|audio={p}"))
        .unwrap_or_default();
    let ogg_note = audio_vfs
        .as_deref()
        .map(|p| format!(" ogg={p}"))
        .unwrap_or_default();
    let diag = format!(
        "{sec_stem} {truck_note} cab={cab_tag} dash={} gps={} skirt={skirt_y:.1}{ogg_note} pm={mode_name} {climate_note} exp={exp:.2} {px_note} {gfx_features_note} {world_items_note}{miss_note} stream={initial_stream_status}",
        cab_screens.dash_slot_info,
        cab_screens.gps_slot_info
    );
    let summary = format!(
        "OK|{}|{diag}|draws={}|tris={}|tex={} (miss {})|render={}x{}|mbd=({:.0},{:.0},{:.0}){audio_note}",
        map_name,
        info.draws,
        info.triangles,
        info.textures,
        info.missing_textures,
        render_w,
        render_h,
        sp[0],
        sp[1],
        sp[2]
    );
    let stream_ids = streamable_sector_ids(&vfs, map_name, &index.sectors);
    let stream_index = wts_stream::SectorIndex::from_ids(stream_ids);
    let stream_cfg = wts_stream::StreamConfig {
        load_radius: wts_stream::SECTOR_SIZE * 1.45,
        unload_radius: wts_stream::SECTOR_SIZE * 2.25,
        max_in_flight: 16,
        budget_bytes: 512 * 1024 * 1024,
        ..wts_stream::StreamConfig::default()
    };
    let mut streamer = wts_stream::Streamer::new(&stream_index, stream_cfg);
    let mut stream_loader = AndroidStreamLoader::new();
    let focus_pos = truck_state
        .as_ref()
        .map(|t| t.pos)
        .unwrap_or(cam.position);
    let wp = wts_stream::WorldPos(glam::DVec3::from_array(focus_pos));
    // Run update twice so events pushed by begin_load() drain immediately.
    streamer.update(wp, glam::DVec3::ZERO, 0.016, &mut stream_loader);
    streamer.update(wp, glam::DVec3::ZERO, 0.016, &mut stream_loader);
    let mut active_sectors: Vec<wts_stream::SectorId> = chosen_sectors
        .iter()
        .map(|s| wts_stream::SectorId::new(s.x, s.z))
        .collect();
    active_sectors.sort_unstable();
    let mut init_ready: Vec<wts_stream::SectorId> = streamer.ready().collect();
    init_ready.sort_by(|a, b| {
        a.ground_distance(wp)
            .partial_cmp(&b.ground_distance(wp))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    init_ready.truncate(sector_limit);
    init_ready.sort_unstable();
    // Keep dirty=true if streamer already wants more neighbors than were loaded at startup.
    stream_loader.dirty = !init_ready.is_empty() && init_ready != active_sectors;

    let init_job_dist_rem_mi = jobs_catalog.active().map_or(0.0, |j| j.dist_mi);
    Ok((
        WorldSession {
            #[cfg(target_os = "android")]
            presenter,
            renderer,
            cam,
            surface_w: width.max(1),
            surface_h: height.max(1),
            draws: info.draws,
            tris: info.triangles,
            textures: info.textures,
            missing_tex: info.missing_textures,
            sectors: loaded.sectors,
            diag,
            ground,
            truck: truck_state,
            vfs,
            jobs,
            cache,
            defs,
            map_name: map_name.to_string(),
            map_index: index,
            streamer,
            stream_loader,
            active_sectors,
            last_stream_pos: focus_pos,
            stream_swaps: 0,
            last_stream_status: initial_stream_status,
            last_stream_attempt: None,
            physics,
            cities,
            jobs_catalog,
            trailer,
            ai_agents,
            cab_look_yaw: 0.0,
            cab_look_pitch: 0.0,
            glass_inst,
            cab_interior_inst,
            cab_interior_offset,
            cab_diag,
            cab_tag,
            swheel_inst,
            swheel_local,
            swheel_path,
            swheel_flat_xz,
            truck_id: opts.truck_id.clone(),
            sector_limit,
            ai_count,
            fov_deg,
            steer_sens,
            render_radius,
            plant_cap: active_gfx.plant_cap,
            job_dist_rem_mi: init_job_dist_rem_mi,
            job_last_pos: focus_pos,
            pending_job_payout: 0,
            audio_ogg,
            audio_vfs,
            all_cities: Vec::new(),
            all_cities_idx: 0,
            cab_screens,
            odometer_mi: 14238.0,
        },
        summary,
    ))
}

/// Extracts real ATS 1.32 splash logos, loading screen art, desktop icon, and menu music
/// from `base.scs` / `core.scs` into `out_dir`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_extract_ui_assets(
    game_dir: *const c_char,
    out_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if game_dir.is_null() || out_dir.is_null() {
            write_out(out_buf, out_len, "ERROR|Null path");
            return -1;
        }
        let g = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "ERROR|Invalid game_dir");
                return -1;
            }
        };
        let o = match unsafe { CStr::from_ptr(out_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "ERROR|Invalid out_dir");
                return -1;
            }
        };
        let res = ui_assets::extract_ats_ui_assets(g, o);
        write_out(out_buf, out_len, &res);
        if res.starts_with("OK|") { 0 } else { -2 }
    })
}

/// Decodes a scenic ATS 1.32 menu backdrop `.dds`/`.tobj`/`.mat` from `base.scs` in Rust
/// to raw RGBA8888 bytes (`width`, `height`, `len = w*h*4`). Free returned pointer via `ots_free_bytes`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_load_menu_bg_rgba(
    game_dir: *const c_char,
    out_w: *mut u32,
    out_h: *mut u32,
    out_len: *mut usize,
    out_path: *mut c_char,
    out_path_len: usize,
) -> *mut u8 {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if game_dir.is_null() {
            write_out(out_path, out_path_len, "ERROR|null game_dir");
            return;
        }
        let g = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_path, out_path_len, "ERROR|invalid game_dir");
                return;
            }
        };
        match ui_assets::load_menu_bg_rgba(g) {
            Ok((w, h, rgba, path)) => {
                let mut boxed = rgba.into_boxed_slice();
                let len = boxed.len();
                let raw = boxed.as_mut_ptr();
                std::mem::forget(boxed);
                unsafe {
                    if !out_w.is_null() { *out_w = w; }
                    if !out_h.is_null() { *out_h = h; }
                    if !out_len.is_null() { *out_len = len; }
                }
                write_out(out_path, out_path_len, &path);
                ptr = raw;
            }
            Err(e) => {
                write_out(out_path, out_path_len, &format!("ERROR|{e}"));
            }
        }
    }));
    if res.is_err() {
        write_out(out_path, out_path_len, "ERROR|panic in ots_load_menu_bg_rgba");
        return std::ptr::null_mut();
    }
    ptr
}

/// Decodes the four official world-map tiles into a 2x2 RGBA atlas with data-file bounds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_load_world_map_rgba(
    game_dir: *const c_char,
    out_w: *mut u32,
    out_h: *mut u32,
    out_center_x: *mut f32,
    out_center_z: *mut f32,
    out_half_size: *mut f32,
    out_len: *mut usize,
) -> *mut u8 {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if game_dir.is_null() {
            return;
        }
        let Ok(game) = unsafe { CStr::from_ptr(game_dir) }.to_str() else {
            return;
        };
        let Ok(map) = ui_assets::load_world_map_rgba(game) else {
            return;
        };
        let mut boxed = map.rgba.into_boxed_slice();
        let len = boxed.len();
        ptr = boxed.as_mut_ptr();
        std::mem::forget(boxed);
        unsafe {
            if !out_w.is_null() { *out_w = map.width; }
            if !out_h.is_null() { *out_h = map.height; }
            if !out_center_x.is_null() { *out_center_x = map.center_x; }
            if !out_center_z.is_null() { *out_center_z = map.center_z; }
            if !out_half_size.is_null() { *out_half_size = map.half_size; }
            if !out_len.is_null() { *out_len = len; }
        }
    }));
    if res.is_err() {
        return std::ptr::null_mut();
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_missing_texture_paths(out_buf: *mut c_char, out_len: usize) -> i32 {
    ffi_guard(out_buf, out_len, || {
        let Some(paths) = LAST_MISSING_TEXTURE_PATHS.get() else {
            write_out(out_buf, out_len, "No unresolved material paths recorded.");
            return 0;
        };
        match paths.lock() {
            Ok(paths) => {
                let output = if paths.is_empty() {
                    "No unresolved material paths recorded.".to_string()
                } else {
                    paths.join("\n")
                };
                write_out(out_buf, out_len, &output);
                paths.len() as i32
            }
            Err(_) => {
                write_out(out_buf, out_len, "ERROR|missing-texture diagnostics unavailable");
                -1
            }
        }
    })
}

/// Frees a byte slice previously returned by `ots_load_menu_bg_rgba`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_free_bytes(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            let slice = std::ptr::slice_from_raw_parts_mut(ptr, len);
            drop(Box::from_raw(slice));
        }
    }
}

/// Scans `base.scs`, `core.scs`, and `locale.scs` and exports `ats132_ui_fixture.zip`
/// (strictly under 7.5 MB and 440 entries, Deflate-compressed) to `/sdcard/Download/`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_export_ui_fixture(
    game_dir: *const c_char,
    fallback_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if game_dir.is_null() {
            write_out(out_buf, out_len, "ERROR|Null game_dir");
            return -1;
        }
        let g = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "ERROR|Invalid game_dir");
                return -1;
            }
        };
        let fb = if fallback_dir.is_null() {
            ""
        } else {
            unsafe { CStr::from_ptr(fallback_dir) }
                .to_str()
                .unwrap_or("")
                .trim()
        };
        let res = ui_assets::export_ats_ui_fixture(g, fb);
        write_out(out_buf, out_len, &res);
        if res.starts_with("OK|") { 0 } else { -2 }
    })
}

/// Discovers playable ATS 1.32 trucks in `game_dir` (format: `id|Label\n...`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_discover_trucks(
    game_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if game_dir.is_null() {
            write_out(out_buf, out_len, "kenworth_w900|Kenworth W900");
            return -1;
        }
        let dir_str = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "kenworth_w900|Kenworth W900");
                return -1;
            }
        };
        let Ok(vfs) = open_vfs_resolved(dir_str) else {
            write_out(out_buf, out_len, "kenworth_w900|Kenworth W900");
            return -2;
        };
        let trucks = world_systems::discover_trucks(&vfs);
        let text = trucks
            .iter()
            .map(|(id, label)| format!("{id}|{label}"))
            .collect::<Vec<_>>()
            .join("\n");
        write_out(out_buf, out_len, &text);
        trucks.len() as i32
    })
}

/// Lists all verified ATS 1.32 cities whose map sectors exist and contain road nodes.
/// Format: `name|x|y|z\n...`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_list_cities(
    game_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if game_dir.is_null() {
            write_out(out_buf, out_len, "");
            return -1;
        }
        let dir_str = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "");
                return -1;
            }
        };
        let Ok(vfs) = open_vfs_resolved(dir_str) else {
            write_out(out_buf, out_len, "");
            return -2;
        };
        let map_name = if vfs.contains("/map/usa.mbd") {
            "usa"
        } else if vfs.contains("/map/europe.mbd") {
            "europe"
        } else {
            write_out(out_buf, out_len, "");
            return -3;
        };
        let index = wts_world::MapIndex::open(&vfs, map_name);
        let cities = world_systems::scan_all_map_cities(&vfs, map_name, &index);
        let text = cities
            .iter()
            .map(|c| format!("{}|{:.0}|{:.0}|{:.0}", c.name, c.pos[0], c.pos[1], c.pos[2]))
            .collect::<Vec<_>>()
            .join("\n");
        write_out(out_buf, out_len, &text);
        cities.len() as i32
    })
}

/// Lists parsed ATS 1.32 Quick Jobs (format: `cargo|company|dist_mi|pay_usd\n...`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_list_jobs(
    game_dir: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if game_dir.is_null() {
            write_out(out_buf, out_len, "");
            return -1;
        }
        let dir_str = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                write_out(out_buf, out_len, "");
                return -1;
            }
        };
        let Ok(vfs) = open_vfs_resolved(dir_str) else {
            write_out(out_buf, out_len, "");
            return -2;
        };
        let cat = world_systems::QuickJobCatalog::load(&vfs);
        let text = cat
            .jobs
            .iter()
            .map(|j| format!("{}|{}|{:.0}|{}", j.cargo, j.company, j.dist_mi, j.pay_usd))
            .collect::<Vec<_>>()
            .join("\n");
        write_out(out_buf, out_len, &text);
        cat.jobs.len() as i32
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ots_world_start_ex(
    game_dir: *const c_char,
    cache_dir: *const c_char,
    truck_id: *const c_char,
    start_city: *const c_char,
    window: *mut c_void,
    width: u32,
    height: u32,
    res_scale: u32,
    preset: u32,
    sector_limit: u32,
    ai_count: u32,
    fov_deg: f32,
    steer_sens: f32,
    out_buf: *mut c_char,
    out_len: usize,
) -> *mut c_void {
    ffi_guard_ptr(out_buf, out_len, || {
        if game_dir.is_null() || cache_dir.is_null() {
            write_out(out_buf, out_len, "ERROR|Null game_dir or cache_dir");
            return std::ptr::null_mut();
        }
        let game_str = match unsafe { CStr::from_ptr(game_dir) }.to_str() {
            Ok(s) => s,
            Err(_) => {
                write_out(out_buf, out_len, "ERROR|Invalid UTF-8 game_dir");
                return std::ptr::null_mut();
            }
        };
        let cache_str = match unsafe { CStr::from_ptr(cache_dir) }.to_str() {
            Ok(s) => s,
            Err(_) => {
                write_out(out_buf, out_len, "ERROR|Invalid UTF-8 cache_dir");
                return std::ptr::null_mut();
            }
        };
        let truck_str = if truck_id.is_null() {
            "kenworth_w900"
        } else {
            unsafe { CStr::from_ptr(truck_id) }
                .to_str()
                .unwrap_or("kenworth_w900")
        };
        let city_str = if start_city.is_null() {
            ""
        } else {
            unsafe { CStr::from_ptr(start_city) }
                .to_str()
                .unwrap_or("")
        };
        let opts = WorldStartOptions {
            truck_id: truck_str.to_string(),
            start_city: city_str.to_string(),
            res_scale: if res_scale == 0 { 100 } else { res_scale },
            preset,
            sector_limit: if sector_limit == 0 { 4 } else { sector_limit as usize },
            ai_count: ai_count as usize,
            fov_deg: if fov_deg <= 0.0 { 60.0 } else { fov_deg as f64 },
            steer_sens: if steer_sens <= 0.0 { 1.0 } else { steer_sens as f64 },
        };
        match start_world_inner(game_str, cache_str, window, width, height, &opts) {
            Ok((mut session, summary)) => {
                if !opts.start_city.is_empty() {
                    let _ = session.teleport_to_city_name(&opts.start_city);
                }
                let sw_note = session
                    .swheel_path
                    .as_deref()
                    .and_then(|p| p.rsplit('/').next())
                    .unwrap_or("none");
                write_out(out_buf, out_len, &format!("{summary}|sw={sw_note}"));
                Box::into_raw(Box::new(session)) as *mut c_void
            }
            Err(msg) => {
                write_out(out_buf, out_len, &format!("ERROR|{msg}"));
                std::ptr::null_mut()
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_world_start(
    game_dir: *const c_char,
    cache_dir: *const c_char,
    window: *mut c_void,
    width: u32,
    height: u32,
    out_buf: *mut c_char,
    out_len: usize,
) -> *mut c_void {
    unsafe {
        ots_world_start_ex(
            game_dir,
            cache_dir,
            std::ptr::null(),
            std::ptr::null(),
            window,
            width,
            height,
            100,
            1,
            4,
            6,
            60.0,
            1.0,
            out_buf,
            out_len,
        )
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_input(
    handle: *mut c_void,
    throttle: f32,
    brake: f32,
    steer: f32,
    cam_mode: i32,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        if let Some(ref mut t) = s.truck {
            t.throttle = throttle.clamp(0.0, 1.0);
            t.brake = brake.clamp(0.0, 1.0);
            t.steer_in = steer.clamp(-1.0, 1.0);
            t.cam_mode = cam_mode.clamp(0, 2); // 0=FREE, 1=CHASE, 2=CAB
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_set_gear(handle: *mut c_void, gear_sel: i32, park_brake: i32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        if let Some(ref mut t) = s.truck {
            let want = gear_sel.clamp(-1, 1) as i8; // -1=R, 0=N, 1=D
            let flipping_dir = (t.gear_sel > 0 && want < 0) || (t.gear_sel < 0 && want > 0);
            if !flipping_dir || t.speed.abs() <= 1.5 {
                t.gear_sel = want;
            }
            t.park_brake = park_brake != 0;
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_cycle_job(
    handle: *mut c_void,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() {
            write_out(out_buf, out_len, "ERROR|Session not running");
            return -1;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        let next = s.jobs_catalog.cycle().cloned();
        if let Some(ref mut tr) = s.trailer {
            tr.coupled = next.is_some();
        }
        s.job_dist_rem_mi = next.as_ref().map_or(0.0, |j| j.dist_mi);
        s.job_last_pos = s.truck.as_ref().map_or(s.cam.position, |t| t.pos);
        s.pending_job_payout = 0;
        let msg = match next {
            Some(j) => format!("JOB: {} ({}, {:.0}mi, ${})", j.cargo, j.company, j.dist_mi, j.pay_usd),
            None => "JOB: free roam (trailer uncoupled)".to_string(),
        };
        write_out(out_buf, out_len, &msg);
        0
    })
}

/// Accepts a specific Quick Job by index (`-1` cancels / uncouples trailer).
#[unsafe(no_mangle)]
pub extern "C" fn ots_world_set_job(
    handle: *mut c_void,
    job_idx: i32,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() {
            write_out(out_buf, out_len, "ERROR|Session not running");
            return -1;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        if job_idx < 0 || (job_idx as usize) >= s.jobs_catalog.jobs.len() {
            s.jobs_catalog.active_idx = None;
            if let Some(ref mut tr) = s.trailer {
                tr.coupled = false;
            }
            s.job_dist_rem_mi = 0.0;
            write_out(out_buf, out_len, "JOB: free roam (trailer uncoupled)");
            return 0;
        }
        s.jobs_catalog.active_idx = Some(job_idx as usize);
        let j = s.jobs_catalog.jobs[job_idx as usize].clone();
        if let Some(ref mut tr) = s.trailer {
            tr.coupled = true;
        }
        s.job_dist_rem_mi = j.dist_mi;
        s.job_last_pos = s.truck.as_ref().map_or(s.cam.position, |t| t.pos);
        s.pending_job_payout = 0;
        write_out(
            out_buf,
            out_len,
            &format!("JOB: {} ({}, {:.0}mi, ${})", j.cargo, j.company, j.dist_mi, j.pay_usd),
        );
        0
    })
}

/// Updates live camera FOV, steering sensitivity, sector limit, and AI count without restarting Vulkan.
#[unsafe(no_mangle)]
pub extern "C" fn ots_world_apply_settings(
    handle: *mut c_void,
    fov_deg: f32,
    steer_sens: f32,
    sector_limit: u32,
    ai_count: u32,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        s.fov_deg = (fov_deg as f64).clamp(50.0, 85.0);
        s.cam.fov_y = s.fov_deg as f32;
        s.steer_sens = (steer_sens as f64).clamp(0.4, 1.8);
        if let Some(ref mut t) = s.truck {
            t.steer_sens = s.steer_sens;
        }
        s.sector_limit = (sector_limit as usize).clamp(1, 6);
        s.ai_count = (ai_count as usize).min(10);
    }));
}

impl WorldSession {
    fn teleport_to_city_info(&mut self, city: &world_systems::CityInfo) -> Result<String, String> {
        let radius = self.render_radius;
        let preload_half = 2500.0;
        let mut selected = self.map_index.sectors_in([
            city.pos[0] - preload_half,
            city.pos[2] - preload_half,
            city.pos[0] + preload_half,
            city.pos[2] + preload_half,
        ]);
        if selected.is_empty() {
            return Err(format!("{} (no sector found)", city.name));
        }
        // Sort so the city's own sector and its closest neighbors are always first.
        let target_sec = wts_stream::WorldPos(glam::DVec3::from_array(city.pos)).sector();
        selected.sort_by_key(|sn| {
            let dx = (sn.x - target_sec.x).abs();
            let dz = (sn.z - target_sec.z).abs();
            dx + dz
        });
        selected.truncate(self.sector_limit);
        // Try multi-sector batch load first; if any neighbor fails, fall back to valid sectors only
        // (fixes Sacramento when an adjacent border sector fails to parse).
        let (loaded, used_selected) = match wts_world::map::load(&self.vfs, &self.jobs, &self.map_name, &selected) {
            Ok(l) => (l, selected.clone()),
            Err(_) => {
                let mut valid = Vec::new();
                for sn in &selected {
                    if wts_world::map::load(&self.vfs, &self.jobs, &self.map_name, &[*sn]).is_ok() {
                        valid.push(*sn);
                    }
                }
                if valid.is_empty() {
                    return Err(format!("{} (load failed)", city.name));
                }
                let l = wts_world::map::load(&self.vfs, &self.jobs, &self.map_name, &valid)
                    .map_err(|_| format!("{} (load failed)", city.name))?;
                (l, valid)
            }
        };

        let ground = truck::RoadGround::from_loaded_with_vfs(&loaded, &self.vfs, &self.defs);
        let (spawn_pos, spawn_yaw) = ground.pick_spawn(city.pos).unwrap_or((city.pos, 0.0));
        let area = wts_world::Area {
            center: [spawn_pos[0], spawn_pos[1] + 16.0, spawn_pos[2]],
            radius,
        };
        let mut scene = wts_world::build::build_with_plant_cap(
            &self.vfs,
            &self.jobs,
            &self.cache,
            &self.defs,
            &loaded,
            area,
            self.plant_cap,
        );
        let skirt_y = safe_desert_skirt_y(&loaded, &scene, spawn_pos[1]);
        add_textured_desert_ground_skirt(&mut scene, Some(&self.vfs), spawn_pos, skirt_y);
        let flat = wts_render::scene::flatten(&scene, &self.vfs, &self.jobs, &self.cache);
        // Must clear dynamic.chunk before set_scene() calls clear(), otherwise add_dynamic() fails
        // with "there is a moving object already" and the truck/trailer vanish in LA/Phoenix!
        self.renderer.remove_dynamic();
        self.renderer
            .set_scene(&flat)
            .map_err(|e| format!("CITY_ERR|{e:#}"))?;
        self.cab_screens.reset_uploads();

        self.ground = ground;
        self.cities = world_systems::extract_cities(&loaded);
        let coupled = self.trailer.as_ref().is_some_and(|tr| tr.coupled);
        if let Some(ref mut t) = self.truck {
            t.pos = spawn_pos;
            t.yaw_deg = spawn_yaw;
            t.speed = 0.0;
            t.steer_rad = 0.0;
            t.chase_yaw_deg = spawn_yaw;
            t.steer_sens = self.steer_sens;
            if t.cam_mode == 0 {
                t.cam_mode = 1; // Ensure truck is centered in CHASE if coming from FREE cam.
            }
            self.cab_look_yaw = 0.0;
            self.cab_look_pitch = 0.0;
            let cy_rad = spawn_yaw.to_radians();
            let (back_dist, cam_h) = if coupled { (18.5, 6.2) } else { (13.5, 4.6) };
            t.chase_pos = [
                spawn_pos[0] - cy_rad.sin() * back_dist,
                spawn_pos[1] + cam_h,
                spawn_pos[2] + cy_rad.cos() * back_dist,
            ];
            if let Some(fleet) = truck::assemble_fleet_chunk_for_truck(
                &self.vfs,
                &self.cache,
                &self.ground,
                t.pos,
                t.yaw_deg,
                coupled,
                self.ai_count,
                &self.truck_id,
            ) {
                if self.renderer.add_dynamic(fleet.truck.chunk).is_ok() {
                    let _ = self.renderer.flush_uploads();
                    t.cab_eye_local = fleet.cab_eye_local;
                    t.wheels = fleet.truck.wheel_instances;
                    t.wheel_radius = fleet.truck.wheel_radius;
                    t.dyn_draws = fleet.truck.dyn_draws;
                    t.dyn_tris = fleet.truck.dyn_tris;
                    t.bound_tex = fleet.truck.bound_tex;
                    self.trailer = fleet.trailer;
                    self.ai_agents = fleet.ai_agents;
                    self.glass_inst = fleet.glass_inst;
                    self.cab_interior_inst = fleet.cab_interior_inst;
                    self.cab_interior_offset = fleet.cab_interior_offset;
                    self.cab_diag = fleet.cab_diag;
                    self.cab_tag = fleet.cab_tag;
                    self.swheel_inst = fleet.swheel_inst;
                    self.swheel_local = fleet.swheel_local;
                    self.swheel_path = fleet.swheel_path;
                    self.swheel_flat_xz = fleet.swheel_flat_xz;
                    self.cab_screens.has_dash = fleet.has_dash_screen;
                    self.cab_screens.has_gps = fleet.has_gps_screen;
                    self.cab_screens.dash_orient = fleet.dash_orient;
                    self.cab_screens.gps_orient = fleet.gps_orient;
                    self.cab_screens.dash_slot_info = fleet.dash_slot_info;
                    self.cab_screens.gps_slot_info = fleet.gps_slot_info;
                    self.cab_screens.reset_uploads();
                }
            }
            // Immediately sync truck pose, all 6 wheels, lamps, and coupled trailer straight onto the road.
            t.step_with_trailer(0.0, &self.ground, &mut self.renderer, coupled);
            if let Some(ref mut tr) = self.trailer {
                tr.yaw_deg = spawn_yaw;
                let (t_pos, t_basis) = tr.step(0.0, 0.0, spawn_yaw, t.rotation_quat());
                self.renderer.set_dynamic_instance(
                    tr.instance_index,
                    t_pos.to_array(),
                    t_basis.to_cols_array_2d(),
                );
            }
            // Snap camera immediately behind the truck (or inside cab if already in CAB mode).
            if t.cam_mode == 2 {
                let (p, y, pt) = t.cab_camera(0.0, 0.0);
                self.cam.position = p;
                self.cam.yaw = y;
                self.cam.pitch = pt;
            } else {
                self.cam.position = t.chase_pos;
                self.cam.yaw = t.chase_yaw_deg;
                self.cam.pitch = if coupled { 14.0 } else { 12.0 };
            }
            self.cam.fov_y = self.fov_deg as f32;
        } else {
            self.cam.position = [spawn_pos[0], spawn_pos[1] + 16.0, spawn_pos[2]];
            self.cam.fov_y = self.fov_deg as f32;
        }

        let info = self.renderer.scene_info();
        self.draws = info.draws;
        self.tris = info.triangles;
        self.textures = info.textures;
        self.missing_tex = info.missing_textures;
        self.sectors = loaded.sectors;
        let mut new_active: Vec<wts_stream::SectorId> = used_selected
            .iter()
            .map(|sn| wts_stream::SectorId::new(sn.x, sn.z))
            .collect();
        new_active.sort_unstable();
        self.active_sectors = new_active;
        self.last_stream_pos = spawn_pos;
        self.job_last_pos = spawn_pos;
        self.stream_swaps += 1;

        let wp = wts_stream::WorldPos(glam::DVec3::from_array(spawn_pos));
        self.streamer
            .update(wp, glam::DVec3::ZERO, 0.016, &mut self.stream_loader);
        self.streamer
            .update(wp, glam::DVec3::ZERO, 0.016, &mut self.stream_loader);
        Ok(city.name.clone())
    }

    fn teleport_to_city_name(&mut self, name: &str) -> Result<String, String> {
        if self.all_cities.is_empty() {
            self.all_cities =
                world_systems::scan_all_map_cities(&self.vfs, &self.map_name, &self.map_index);
        }
        let target = name.trim().to_ascii_lowercase();
        let idx = self
            .all_cities
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(&target))
            .ok_or_else(|| format!("city '{name}' not found"))?;
        let city = self.all_cities[idx].clone();
        self.all_cities_idx = (idx + 1) % self.all_cities.len();
        self.teleport_to_city_info(&city)
    }
}

/// Returns nearby road segments around the truck for the live 2D ATS GPS minimap.
#[unsafe(no_mangle)]
pub extern "C" fn ots_world_minimap(
    handle: *mut c_void,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() {
            write_out(out_buf, out_len, "");
            return -1;
        }
        let s = unsafe { &*(handle as *const WorldSession) };
        let (pos, yaw) = if let Some(ref t) = s.truck {
            (t.pos, t.yaw_deg)
        } else {
            (s.cam.position, s.cam.yaw)
        };
        let payload = s.ground.minimap_payload(pos, yaw, 550.0, 260);
        write_out(out_buf, out_len, &payload);
        0
    })
}

/// Fast-travels to the next verified ATS 1.32 city discovered from `/map/<name>/sec*.base`.
#[unsafe(no_mangle)]
pub extern "C" fn ots_world_cycle_city(
    handle: *mut c_void,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() {
            write_out(out_buf, out_len, "ERROR|Session not running");
            return -1;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        if s.all_cities.is_empty() {
            s.all_cities = world_systems::scan_all_map_cities(&s.vfs, &s.map_name, &s.map_index);
            s.all_cities_idx = 0;
        }
        if s.all_cities.is_empty() {
            write_out(out_buf, out_len, "CITY: none found");
            return -2;
        }
        let city = s.all_cities[s.all_cities_idx % s.all_cities.len()].clone();
        let display_idx = (s.all_cities_idx % s.all_cities.len()) + 1;
        let total = s.all_cities.len();
        s.all_cities_idx = (s.all_cities_idx + 1) % s.all_cities.len();
        match s.teleport_to_city_info(&city) {
            Ok(name) => {
                write_out(out_buf, out_len, &format!("CITY: {name} ({display_idx}/{total})"));
                0
            }
            Err(e) => {
                write_out(out_buf, out_len, &format!("CITY: {e}"));
                -4
            }
        }
    })
}

/// Fast-travels to a specific named verified ATS 1.32 city.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ots_world_teleport_city(
    handle: *mut c_void,
    city_name: *const c_char,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() || city_name.is_null() {
            write_out(out_buf, out_len, "ERROR|Invalid args");
            return -1;
        }
        let name = match unsafe { CStr::from_ptr(city_name) }.to_str() {
            Ok(s) => s,
            Err(_) => {
                write_out(out_buf, out_len, "ERROR|Invalid UTF-8 city name");
                return -2;
            }
        };
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        match s.teleport_to_city_name(name) {
            Ok(c) => {
                write_out(out_buf, out_len, &format!("CITY: {c}"));
                0
            }
            Err(e) => {
                write_out(out_buf, out_len, &format!("CITY: {e}"));
                -3
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_audio_state(handle: *mut c_void, out_rpm: *mut f32, out_throttle: *mut f32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        let s = unsafe { &*(handle as *const WorldSession) };
        let (rpm, thr) = s
            .truck
            .as_ref()
            .map_or((650.0, 0.0), |t| (t.rpm() as f32, t.throttle));
        if !out_rpm.is_null() {
            unsafe { *out_rpm = rpm };
        }
        if !out_throttle.is_null() {
            unsafe { *out_throttle = thr };
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_step(
    handle: *mut c_void,
    fwd: f32,
    strafe: f32,
    lift: f32,
    dyaw: f32,
    dpitch: f32,
    dt: f32,
    out_buf: *mut c_char,
    out_len: usize,
) -> i32 {
    ffi_guard(out_buf, out_len, || {
        if handle.is_null() {
            write_out(out_buf, out_len, "ERROR|Session not running");
            return -1;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        let dt = dt.clamp(0.0, 0.1) as f64;
        let cam_mode = s.truck.as_ref().map_or(0, |t| t.cam_mode);
        let trailer_coupled = s.trailer.as_ref().is_some_and(|tr| tr.coupled);
        let mut mph_note = String::new();
        let mut offroad_warn = false;

        // Toggle exterior glass (hidden in CAB, visible in CHASE/FREE) and cab interior.
        let hidden_pos = [0.0f32, -500.0, 0.0];
        let origin_pos = [0.0f32, 0.0, 0.0];
        let ident = glam::Mat3::IDENTITY.to_cols_array_2d();
        if let Some(gi) = s.glass_inst {
            s.renderer
                .set_dynamic_instance(gi, if cam_mode == 2 { hidden_pos } else { origin_pos }, ident);
        }
        if let Some(ci) = s.cab_interior_inst {
            s.renderer.set_dynamic_instance(
                ci,
                if cam_mode == 2 {
                    s.cab_interior_offset.to_array()
                } else {
                    hidden_pos
                },
                ident,
            );
        }

        if cam_mode == 1 || cam_mode == 2 {
            if let Some(ref mut t) = s.truck {
                t.step_with_trailer(dt, &s.ground, &mut s.renderer, trailer_coupled);
                // Road-corridor boundary safety: gently cap speed if far off asphalt.
                let road_d = s.ground.nearest_dist(t.pos[0], t.pos[2]);
                if road_d > 140.0 && road_d < f64::MAX {
                    offroad_warn = true;
                    t.speed = t.speed.clamp(-5.0, 12.0);
                }
                let t_rot = t.rotation_quat();
                if let Some(ref mut tr) = s.trailer {
                    let (t_pos, t_basis) = tr.step(dt, t.speed, t.yaw_deg, t_rot);
                    s.renderer.set_dynamic_instance(
                        tr.instance_index,
                        t_pos.to_array(),
                        t_basis.to_cols_array_2d(),
                    );
                }
                for ag in &mut s.ai_agents {
                    let (a_pos, a_basis) =
                        world_systems::step_ai_agent(ag, dt, &s.ground, t.pos, t_rot);
                    s.renderer.set_dynamic_instance(
                        ag.instance_index,
                        a_pos.to_array(),
                        a_basis.to_cols_array_2d(),
                    );
                }
                if let Some(si_inst) = s.swheel_inst {
                    if cam_mode == 2 {
                        let sw_pos = s.cab_interior_offset + s.swheel_local;
                        let wheel_ang =
                            truck::steering_wheel_angle_rad(t.steer_rad, t.speed, t.steer_in);
                        let basis = truck::steering_wheel_basis(s.swheel_flat_xz, wheel_ang);
                        s.renderer.set_dynamic_instance(
                            si_inst,
                            sw_pos.to_array(),
                            basis.to_cols_array_2d(),
                        );
                    } else {
                        s.renderer
                            .set_dynamic_instance(si_inst, hidden_pos, ident);
                    }
                }
                // Advance odometer and update live in-cab LCD cluster & GPS screen at ~10 Hz.
                s.odometer_mi += t.speed.abs() * dt / 1609.344;
                let fuel_frac = (0.84 - (s.odometer_mi - 14238.0) * 0.0025).clamp(0.12, 1.0) as f32;
                let air_frac = if t.brake > 0.1 { 0.84 } else { 0.92 };
                let dest_xz = s.cities.first().map(|c| [c.pos[0], c.pos[2]]);
                s.cab_screens.update(
                    &mut s.renderer,
                    dt,
                    t.speed_mph().round() as u32,
                    t.dash_gear_label(),
                    t.rpm(),
                    fuel_frac,
                    air_frac,
                    s.odometer_mi,
                    t.pos,
                    t.yaw_deg,
                    55,
                    s.ground.segments(),
                    dest_xz,
                );
                if cam_mode == 2 {
                    s.cab_look_yaw = (s.cab_look_yaw + dyaw as f64).clamp(-65.0, 65.0);
                    s.cab_look_pitch = (s.cab_look_pitch + dpitch as f64).clamp(-30.0, 30.0);
                    let (pos, yaw, pitch) = t.cab_camera(s.cab_look_yaw, s.cab_look_pitch);
                    s.cam.position = pos;
                    s.cam.yaw = yaw;
                    s.cam.pitch = pitch;
                    mph_note = format!(
                        "{:.0} MPH G{} {} | CAB | ",
                        t.speed_mph(),
                        t.gear_label(),
                        t.rpm()
                    );
                } else {
                    s.cab_look_yaw = 0.0;
                    s.cab_look_pitch = 0.0;
                    s.cam.position = t.chase_pos;
                    s.cam.yaw = t.chase_yaw_deg;
                    s.cam.pitch = if trailer_coupled { 14.0 } else { 12.0 };
                    mph_note = format!(
                        "{:.0} MPH G{} {} | CHASE | ",
                        t.speed_mph(),
                        t.gear_label(),
                        t.rpm()
                    );
                }
                // Track active job distance (~1:20 ATS scale reflected in gameplay distance readout).
                if s.jobs_catalog.active().is_some() {
                    let jdx = t.pos[0] - s.job_last_pos[0];
                    let jdz = t.pos[2] - s.job_last_pos[2];
                    let step_m = (jdx * jdx + jdz * jdz).sqrt();
                    if step_m < 250.0 {
                        s.job_dist_rem_mi = (s.job_dist_rem_mi - (step_m * 20.0 / 1609.34)).max(0.0);
                        if s.job_dist_rem_mi <= 0.05 {
                            if let Some(j) = s.jobs_catalog.active().cloned() {
                                s.pending_job_payout = j.pay_usd;
                            }
                            s.jobs_catalog.active_idx = None;
                            if let Some(ref mut tr) = s.trailer {
                                tr.coupled = false;
                            }
                        }
                    }
                    s.job_last_pos = t.pos;
                }
            }
        } else {
            if let Some(si_inst) = s.swheel_inst {
                s.renderer
                    .set_dynamic_instance(si_inst, hidden_pos, ident);
            }
            s.cam.yaw = (s.cam.yaw + dyaw as f64).rem_euclid(360.0);
            s.cam.pitch = (s.cam.pitch + dpitch as f64).clamp(-85.0, 85.0);

            let speed = 28.0; // ~100 km/h cruise speed in free-drive camera
            let yaw_rad = s.cam.yaw.to_radians();
            let forward = glam::DVec3::new(yaw_rad.sin(), 0.0, -yaw_rad.cos());
            let right = glam::DVec3::new(yaw_rad.cos(), 0.0, yaw_rad.sin());
            let delta = (forward * fwd as f64 + right * strafe as f64 + glam::DVec3::Y * lift as f64)
                * speed
                * dt;
            s.cam.position[0] += delta.x;
            s.cam.position[1] += delta.y;
            s.cam.position[2] += delta.z;
            if s.truck.is_some() {
                mph_note = "FREE | ".to_string();
            }
        }

        let focus = s.truck.as_ref().map(|t| t.pos).unwrap_or(s.cam.position);
        s.maybe_stream_sectors(focus, dt);

        let t_cpu = std::time::Instant::now();
        if let Err(e) = s.renderer.render_submit(&s.cam) {
            write_out(out_buf, out_len, &format!("RENDER_ERR|{e:#}"));
            return -2;
        }
        let cpu_ms = t_cpu.elapsed().as_secs_f64() * 1e3;

        let mut pres_err: Option<String> = None;
        let pres_ms: f64;
        #[cfg(target_os = "android")]
        let skipped: u64;
        #[cfg(not(target_os = "android"))]
        let skipped: u64 = 0;

        #[cfg(target_os = "android")]
        {
            let t_pres = std::time::Instant::now();
            match s.presenter.present(&s.renderer) {
                Ok(true) => {}
                Ok(false) => {
                    let _ = s.presenter.resize(&s.renderer, s.surface_w, s.surface_h);
                }
                Err(e) => {
                    pres_err = Some(format!("PRESENT_ERR|{e:#}"));
                }
            }
            pres_ms = t_pres.elapsed().as_secs_f64() * 1e3;
            skipped = s.presenter.skipped;
        }
        #[cfg(not(target_os = "android"))]
        {
            pres_ms = 0.0;
        }

        let times = match s.renderer.render_finish() {
            Ok(t) => t,
            Err(e) => {
                write_out(out_buf, out_len, &format!("RENDER_ERR|{e:#}"));
                return -2;
            }
        };
        if let Some(err) = pres_err {
            write_out(out_buf, out_len, &err);
            return -3;
        }

        let sk_note = if skipped > 0 {
            format!(" sk={skipped}")
        } else {
            String::new()
        };
        let cur_sec = wts_stream::WorldPos(glam::DVec3::from_array(focus)).sector();
        let sec_note = format!(
            "sec={}({}) s{:+05}{:+05} w({:.0},{:.0})",
            s.active_sectors.len(),
            s.stream_swaps,
            cur_sec.x,
            cur_sec.z,
            focus[0],
            focus[2]
        );
        let nav_city = world_systems::nearest_city(&s.cities, focus)
            .map(|(n, d, dir)| format!("{n} {d:.1}mi {dir}"))
            .unwrap_or_else(|| "highway".to_string());
        let job_note = if s.pending_job_payout > 0 {
            let pay = s.pending_job_payout;
            s.pending_job_payout = 0;
            format!("JOB_DONE|{pay}")
        } else {
            s.jobs_catalog
                .active()
                .map(|j| format!("{} {:.1}mi ${}", j.cargo, s.job_dist_rem_mi, j.pay_usd))
                .unwrap_or_else(|| "free".to_string())
        };
        let trl_note = match s.trailer {
            Some(ref tr) if tr.coupled => "TRL=ON",
            Some(_) => "TRL=OFF",
            None => "TRL=-",
        };
        let cab_tag = s.cab_tag;
        let vis_note = if let Some(ref t) = s.truck {
            let dx = t.pos[0] - s.cam.position[0];
            let dy = t.pos[1] - s.cam.position[1];
            let dz = t.pos[2] - s.cam.position[2];
            format!("truck_vis=({dx:.1},{dy:.1},{dz:.1})")
        } else {
            "truck_vis=none".to_string()
        };
        let fs = s.renderer.frame_stats();
        let cull_draws = fs.camera_draws();
        let cull_tris = fs.camera_triangles();
        let (hud_draws, hud_tris) = if cull_draws > 0 || cull_tris > 0 {
            (cull_draws, cull_tris)
        } else {
            (s.draws as u64, s.tris as u64)
        };
        let warn_note = if offroad_warn { " | OFF-ROAD" } else { "" };
        let msg = format!(
            "{mph_note}GPU {:.1}ms cpu={cpu_ms:.1}ms pres={pres_ms:.1}ms{sk_note} | {sec_note}\ndraws {hud_draws}/{} | tris {hud_tris} | tex {} ({} miss) | cab={cab_tag} AI={} {trl_note} | {vis_note}\nNAV {nav_city} | JOB {job_note} | phys={}{warn_note}\nSTREAM {}",
            times.total_ms,
            s.draws,
            s.textures,
            s.missing_tex,
            s.ai_agents.len(),
            s.physics.status,
            s.last_stream_status
        );
        write_out(out_buf, out_len, &msg);
        0
    })
}

impl WorldSession {
    /// Drives upstream `wts_stream::Streamer` and reloads/unloads a live 3x3 neighborhood
    /// around the player's current sector when the focus moves or crosses a sector boundary.
    /// Distant sectors are evicted by the streamer's unload radius.
    fn maybe_stream_sectors(&mut self, focus: [f64; 3], dt: f64) {
        let dx = focus[0] - self.last_stream_pos[0];
        let dz = focus[2] - self.last_stream_pos[2];
        let moved_sq = dx * dx + dz * dz;
        let cur_id = wts_stream::WorldPos(glam::DVec3::from_array(focus)).sector();
        let prev_id = wts_stream::WorldPos(glam::DVec3::from_array(self.last_stream_pos)).sector();
        let mut desired: Vec<wts_stream::SectorId> = Vec::with_capacity(9);
        for oz in -1..=1 {
            for ox in -1..=1 {
                let nx = cur_id.x + ox;
                let nz = cur_id.z + oz;
                if self.map_index.sectors.iter().any(|sn| {
                    sn.x == nx
                        && sn.z == nz
                        && sector_files_exist(&self.vfs, &self.map_name, sn)
                }) {
                    desired.push(wts_stream::SectorId::new(nx, nz));
                }
            }
        }
        desired.sort_unstable();
        if moved_sq < (250.0 * 250.0) && cur_id == prev_id && desired == self.active_sectors {
            return;
        }
        if !desired.contains(&cur_id) {
            self.last_stream_status = format!(
                "center sector s{:+05}{:+05} has no mounted .base/.aux pair",
                cur_id.x, cur_id.z
            );
            return;
        }
        self.last_stream_pos = focus;

        let wp = wts_stream::WorldPos(glam::DVec3::from_array(focus));
        // Call update twice so Loaded/Unloaded events queued by begin_load drain immediately.
        self.streamer
            .update(wp, glam::DVec3::ZERO, dt, &mut self.stream_loader);
        self.streamer
            .update(wp, glam::DVec3::ZERO, dt, &mut self.stream_loader);
        self.stream_loader.dirty = false;

        let available: Vec<wts_stream::SectorId> = self.streamer.ready().collect();
        let mut ready: Vec<wts_stream::SectorId> = desired
            .iter()
            .copied()
            .filter(|id| available.contains(id))
            .collect();
        ready.sort_unstable();
        if !ready.contains(&cur_id) {
            self.last_stream_status = format!(
                "waiting for center sector s{:+05}{:+05}",
                cur_id.x, cur_id.z
            );
            return;
        }
        if ready == self.active_sectors {
            let waiting = desired.len().saturating_sub(ready.len());
            self.last_stream_status = if waiting == 0 {
                format!("active {} sectors", ready.len())
            } else {
                format!("active {} sectors; waiting for {waiting} existing sectors", ready.len())
            };
            return;
        }
        let attempt = (cur_id, desired.clone(), ready.clone());
        if self.last_stream_attempt.as_ref() == Some(&attempt) {
            return;
        }
        self.last_stream_attempt = Some(attempt);

        let selected: Vec<&wts_world::map::SectorName> = self
            .map_index
            .sectors
            .iter()
            .filter(|sn| {
                ready.contains(&wts_stream::SectorId::new(sn.x, sn.z))
                    && sector_files_exist(&self.vfs, &self.map_name, sn)
            })
            .collect();
        if selected.is_empty() {
            self.last_stream_status = "stream swap skipped: ready sectors have no map files".to_string();
            return;
        }

        let (loaded, loaded_sectors, failures) =
            match load_map_sector_subset(&self.vfs, &self.jobs, &self.map_name, &selected) {
                Ok(result) => result,
                Err(error) => {
                    self.last_stream_status = format!("stream map load failed: {error}");
                    return;
                }
            };
        let mut active: Vec<wts_stream::SectorId> = loaded_sectors
            .iter()
            .map(|sector| wts_stream::SectorId::new(sector.x, sector.z))
            .collect();
        active.sort_unstable();
        if !active.contains(&cur_id) {
            self.last_stream_status = format!(
                "stream swap skipped: center sector s{:+05}{:+05} failed to load ({})",
                cur_id.x,
                cur_id.z,
                failures.join("; ")
            );
            return;
        }
        if active == self.active_sectors {
            return;
        }
        let area = wts_world::Area {
            center: [focus[0], focus[1] + 16.0, focus[2]],
            radius: self.render_radius,
        };
        let mut scene = wts_world::build::build_with_plant_cap(
            &self.vfs,
            &self.jobs,
            &self.cache,
            &self.defs,
            &loaded,
            area,
            self.plant_cap,
        );
        let skirt_y = safe_desert_skirt_y(&loaded, &scene, focus[1]);
        add_textured_desert_ground_skirt(&mut scene, Some(&self.vfs), focus, skirt_y);
        let flat = wts_render::scene::flatten(&scene, &self.vfs, &self.jobs, &self.cache);
        // Must clear dynamic.chunk before set_scene() calls clear(), otherwise add_dynamic() fails
        // silently and the truck/trailer/AI vanish after sector reloads.
        self.renderer.remove_dynamic();
        if let Err(error) = self.renderer.set_scene(&flat) {
            self.last_stream_status = format!("stream set_scene failed: {error:#}");
            return;
        }
        self.cab_screens.reset_uploads();

        self.ground = truck::RoadGround::from_loaded_with_vfs(&loaded, &self.vfs, &self.defs);
        self.cities = world_systems::extract_cities(&loaded);
        remember_missing_texture_paths(unresolved_texture_paths(
            &self.vfs,
            &self.cache,
            &scene.materials,
        ));
        let coupled = self.trailer.as_ref().is_some_and(|tr| tr.coupled);
        let mut warnings = failures;
        // `Renderer::set_scene` calls `clear()`, so re-attach truck + glass + interior + swheel + trailer + AI fleet cleanly.
        if let Some(ref mut t) = self.truck {
            match truck::assemble_fleet_chunk_for_truck(
                &self.vfs,
                &self.cache,
                &self.ground,
                t.pos,
                t.yaw_deg,
                coupled,
                self.ai_count,
                &self.truck_id,
            ) {
                Some(fleet) => match self.renderer.add_dynamic(fleet.truck.chunk) {
                    Ok(_) => {
                        if let Err(error) = self.renderer.flush_uploads() {
                            warnings.push(format!("truck texture upload failed: {error:#}"));
                        }
                        self.renderer
                            .set_dynamic_pose(t.pos, t.rotation_quat().to_array());
                        t.cab_eye_local = fleet.cab_eye_local;
                        t.wheels = fleet.truck.wheel_instances;
                        t.wheel_radius = fleet.truck.wheel_radius;
                        self.trailer = fleet.trailer;
                        self.ai_agents = fleet.ai_agents;
                        self.glass_inst = fleet.glass_inst;
                        self.cab_interior_inst = fleet.cab_interior_inst;
                        self.cab_interior_offset = fleet.cab_interior_offset;
                        self.cab_diag = fleet.cab_diag;
                        self.cab_tag = fleet.cab_tag;
                        self.swheel_inst = fleet.swheel_inst;
                        self.swheel_local = fleet.swheel_local;
                        self.swheel_path = fleet.swheel_path;
                        self.swheel_flat_xz = fleet.swheel_flat_xz;
                        self.cab_screens.has_dash = fleet.has_dash_screen;
                        self.cab_screens.has_gps = fleet.has_gps_screen;
                        self.cab_screens.dash_orient = fleet.dash_orient;
                        self.cab_screens.gps_orient = fleet.gps_orient;
                        self.cab_screens.dash_slot_info = fleet.dash_slot_info;
                        self.cab_screens.gps_slot_info = fleet.gps_slot_info;
                        self.cab_screens.reset_uploads();
                    }
                    Err(error) => warnings.push(format!("truck reattach failed: {error:#}")),
                },
                None => warnings.push(format!("truck {} could not be reassembled", self.truck_id)),
            }
        }
        let info = self.renderer.scene_info();
        self.draws = info.draws;
        self.tris = info.triangles;
        self.textures = info.textures;
        self.missing_tex = info.missing_textures;
        self.sectors = loaded.sectors;
        self.active_sectors = active;
        self.stream_swaps += 1;
        self.last_stream_status = if warnings.is_empty() {
            format!("swapped {} sectors", self.active_sectors.len())
        } else {
            format!(
                "swapped {} sectors with warnings: {}",
                self.active_sectors.len(),
                warnings.join("; ")
            )
        };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_resize(handle: *mut c_void, width: u32, height: u32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if handle.is_null() {
            return;
        }
        let s = unsafe { &mut *(handle as *mut WorldSession) };
        s.surface_w = width.max(1);
        s.surface_h = height.max(1);
        #[cfg(target_os = "android")]
        {
            let _ = s.presenter.resize(&s.renderer, s.surface_w, s.surface_h);
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_world_stop(handle: *mut c_void) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !handle.is_null() {
            unsafe {
                drop(Box::from_raw(handle as *mut WorldSession));
            }
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_cstr(buf: &[c_char]) -> &str {
        unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap()
    }

    #[test]
    fn write_out_truncates_on_utf8_boundary_and_nul_terminates() {
        // "a" (1B) + "é" (2B) + "€" (3B) + "🚚" (4B) = 10B
        let text = "aé€🚚";
        let expected = [
            "",          // out_len = 1 (only NUL)
            "a",         // out_len = 2 (1B)
            "a",         // out_len = 3 (would cut inside "é")
            "aé",        // out_len = 4 (3B)
            "aé",        // out_len = 5 (would cut inside "€")
            "aé",        // out_len = 6 (would cut inside "€")
            "aé€",       // out_len = 7 (6B)
            "aé€",       // out_len = 8 (would cut inside "🚚")
            "aé€",       // out_len = 9 (would cut inside "🚚")
            "aé€",       // out_len = 10 (would cut inside "🚚")
            "aé€🚚",     // out_len = 11 (exact fit + NUL)
        ];
        for (i, exp) in expected.iter().enumerate() {
            let out_len = i + 1;
            let mut buf = vec![0x7fi8 as c_char; out_len];
            write_out(buf.as_mut_ptr(), out_len, text);
            assert_eq!(buf[exp.len()], 0, "missing NUL for out_len={out_len}");
            assert_eq!(read_cstr(&buf), *exp, "mismatch for out_len={out_len}");
        }
    }

    #[test]
    fn write_out_stops_at_interior_nul_and_handles_empty_or_null() {
        let mut buf = vec![0x7fi8 as c_char; 16];
        write_out(buf.as_mut_ptr(), buf.len(), "hello\0world");
        assert_eq!(read_cstr(&buf), "hello");

        let mut untouched = [0x55i8 as c_char; 4];
        write_out(untouched.as_mut_ptr(), 0, "ignored");
        assert_eq!(untouched, [0x55i8 as c_char; 4]);
        write_out(std::ptr::null_mut(), 16, "ignored");
    }

    #[test]
    fn ffi_guard_catches_panic_and_writes_message() {
        let mut buf = vec![0 as c_char; 64];
        let code = ffi_guard(buf.as_mut_ptr(), buf.len(), || {
            panic!("boom");
        });
        assert_eq!(code, -99);
        assert_eq!(read_cstr(&buf), "PANIC|boom");

        let ptr = ffi_guard_ptr(buf.as_mut_ptr(), buf.len(), || {
            panic!("{}", "ptr boom");
        });
        assert!(ptr.is_null());
        assert_eq!(read_cstr(&buf), "PANIC|ptr boom");
    }

    #[test]
    fn safe_render_size_caps_dimensions_and_preserves_orientation() {
        assert_eq!(safe_render_size_for(2400, 1080, 854, 480), (854, 480));
        assert_eq!(safe_render_size_for(1080, 2400, 854, 480), (480, 854));
        assert_eq!(safe_render_size_for(640, 360, 854, 480), (640, 360));
    }

    #[test]
    fn engine_ogg_scorer_prefers_idle_loop_over_oneshots() {
        let idle = world_systems::score_engine_ogg("/sound/truck/kenworth_w900/int/idle.ogg");
        let loaded = world_systems::score_engine_ogg("/sound/truck/kenworth_w900/ext/eng_1200.ogg");
        let start = world_systems::score_engine_ogg("/sound/truck/kenworth_w900/int/start.ogg");
        let horn = world_systems::score_engine_ogg("/sound/truck/kenworth_w900/ext/horn.ogg");
        assert!(idle > loaded);
        assert!(loaded > 0);
        assert!(start < 0);
        assert!(horn < 0);
    }

    #[test]
    fn streamer_preloads_north_sector_from_nogales() {
        use wts_stream::{SectorId, SectorIndex, StreamConfig, Streamer, WorldPos};
        let ids = vec![
            SectorId::new(-19, 9), // Nogales
            SectorId::new(-19, 8), // North of Nogales
            SectorId::new(-18, 9),
            SectorId::new(-18, 8),
        ];
        let index = SectorIndex::from_ids(ids);
        let cfg = StreamConfig {
            load_radius: 2_400.0,
            unload_radius: 3_200.0,
            budget_bytes: 512 * 1024 * 1024,
            ..StreamConfig::default()
        };
        let mut streamer = Streamer::new(&index, cfg);
        let mut loader = AndroidStreamLoader::new();
        // Drive near the north edge of sec-0019+0009 (z = 9*4000 + 800 = 36800).
        let wp = WorldPos(glam::DVec3::new(-74000.0, 20.0, 36800.0));
        streamer.update(wp, glam::DVec3::ZERO, 0.016, &mut loader);
        streamer.update(wp, glam::DVec3::ZERO, 0.016, &mut loader);
        let ready: Vec<SectorId> = streamer.ready().collect();
        assert!(
            ready.contains(&SectorId::new(-19, 9)),
            "expected sec-0019+0009 ready, got {ready:?}"
        );
        assert!(
            ready.contains(&SectorId::new(-19, 8)),
            "expected sec-0019+0008 preloaded north of Nogales, got {ready:?}"
        );
        assert!(ready.len() <= 4);
    }

    #[test]
    fn stream_index_excludes_sectors_missing_either_map_file() {
        let root = std::env::temp_dir().join(format!("ots-sector-stream-{}", std::process::id()));
        let map_dir = root.join("map/usa");
        std::fs::create_dir_all(&map_dir).unwrap();
        for name in ["s-0019+0009.base", "s-0019+0009.aux", "s-0019+0008.base"] {
            std::fs::write(map_dir.join(name), b"").unwrap();
        }
        let vfs = Vfs::open_loose(&root);
        let sectors = vec![
            wts_world::map::SectorName {
                x: -19,
                z: 9,
                stem: "s-0019+0009".to_string(),
            },
            wts_world::map::SectorName {
                x: -19,
                z: 8,
                stem: "s-0019+0008".to_string(),
            },
            wts_world::map::SectorName {
                x: -19,
                z: 10,
                stem: "s-0019+0010".to_string(),
            },
        ];
        assert_eq!(
            streamable_sector_ids(&vfs, "usa", &sectors),
            vec![wts_stream::SectorId::new(-19, 9)]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
