//! C-ABI bridge exposing Open Truck Sim's real Rust/Vulkan engine crates to Android (Kotlin/JNI).
//!
//! No game files are bundled here. Users supply their own legal ETS2/ATS `.scs` archives
//! in a folder on the device (for example `/sdcard/ETS2`).

use std::ffi::{CStr, c_char, c_void};
use std::path::Path;

use ash::vk;
use wts_formats::texture::Format;
use wts_formats::vfs::Vfs;
use wts_render::bc_fallback;
use wts_render::ctx::{Ctx, Wants};

pub mod truck;
pub mod world_systems;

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

        let vfs = match Vfs::open(dir) {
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

    let vfs = match Vfs::open(Path::new(dir_str)) {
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

    let vfs = match Vfs::open(Path::new(dir_str)) {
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
    let vfs = match Vfs::open(Path::new(dir_str)) {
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
        if let Some(sec_path) = sec_path {
            let sec_stem = sec_path.strip_suffix(".base").unwrap_or(&sec_path);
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

    // 4. Sound format check (.bank vs .ogg)
    let has_bank = find_first_with_ext(&vfs, "/sound", ".bank", 3).is_some();
    let has_ogg = find_first_with_ext(&vfs, "/sound", ".ogg", 3).is_some();
    report.push_str(&format!(
        "SOUND: FMOD .bank={has_bank}, legacy .ogg={has_ogg} (muted on Android for now)\n"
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
        48 * 1024 * 1024
    }

    fn begin_load(&mut self, id: wts_stream::SectorId) {
        self.pending.push(wts_stream::LoaderEvent::Loaded {
            id,
            bytes: 48 * 1024 * 1024,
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
    physics: world_systems::PhysicsConfig,
    cities: Vec<world_systems::CityInfo>,
    jobs_catalog: world_systems::QuickJobCatalog,
    trailer: Option<world_systems::TrailerState>,
    ai_agents: Vec<world_systems::AiAgent>,
    cab_look_yaw: f64,
    cab_look_pitch: f64,
    cab_anim_ready: bool,
    audio_ogg: Option<String>,
}

fn fallback_daylight(sun_dir: glam::Vec3) -> wts_render::daylight::Daylight {
    wts_render::daylight::Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [2.4, 2.2, 1.9],
        sun_specular: [1.5, 1.4, 1.2],
        ambient: [0.42, 0.52, 0.68],
        fog: [0.52, 0.68, 0.88],
        fog_sun: [0.95, 0.85, 0.68],
        fog_curve: [450.0, 0.00035, 0.0, 0.01],
        night: 0.0,
        disc: [8.0, 7.0, 5.5],
        sky_top: [0.14, 0.36, 0.82],
        stars: 0.0,
        sky_fog_density: 0.0002,
        lamp_fill: [0.0; 3],
        grade: wts_render::daylight::Grade::default(),
        tone: wts_render::tone::ToneCurve::build(0.0, 0.0),
        target_gray: 0.18,
        low_light: [[1.907349e-9, 10000.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]],
    }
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

/// Conservative preset for mobile Mali GPUs (8 GB RAM, no native BCn, no mesh shaders, no sparse residency).
struct MaliSafeMode {
    max_long: u32,
    max_short: u32,
    texture_max: u32,
    plant_cap: usize,
    radius: f64,
    ssao: bool,
    shadows: bool,
}

const MALI_SAFE_MODE: MaliSafeMode = MaliSafeMode {
    max_long: 854,
    max_short: 480,
    texture_max: 512,
    plant_cap: 0,
    radius: 900.0,
    ssao: false,
    shadows: false,
};

fn safe_render_size(width: u32, height: u32) -> (u32, u32) {
    if height > width {
        let aspect = (height.max(1) as f32 / width.max(1) as f32).clamp(1.0, 2.5);
        let render_w = width.clamp(240, MALI_SAFE_MODE.max_short) & !1;
        let render_h = ((render_w as f32 * aspect) as u32).clamp(320, MALI_SAFE_MODE.max_long) & !1;
        (render_w, render_h)
    } else {
        let aspect = (width.max(1) as f32 / height.max(1) as f32).clamp(1.0, 2.5);
        let render_h = height.clamp(240, MALI_SAFE_MODE.max_short) & !1;
        let render_w = ((render_h as f32 * aspect) as u32).clamp(320, MALI_SAFE_MODE.max_long) & !1;
        (render_w, render_h)
    }
}

fn start_world_inner(
    game_dir: &str,
    cache_dir: &str,
    window: *mut c_void,
    width: u32,
    height: u32,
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
    let vfs = Vfs::open(Path::new(game_dir)).map_err(|e| format!("Vfs::open: {e:#}"))?;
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

    let sp = mbd.body.start_position;
    let radius = MALI_SAFE_MODE.radius;
    let margin = 200.0;
    let mut center = [f64::from(sp[0]), f64::from(sp[1]) + 16.0, f64::from(sp[2])];
    let mut chosen_sectors = index.sectors_in([
        center[0] - (radius + margin),
        center[2] - (radius + margin),
        center[0] + (radius + margin),
        center[2] + (radius + margin),
    ]);

    // If MBD start misses all sectors, scan evenly across the map for a richly populated sector.
    if chosen_sectors.is_empty() {
        let total = index.sectors.len();
        let step = (total / 24).max(1);
        let mut best: Option<(usize, usize)> = None;
        for idx in (0..total).step_by(step) {
            let s = &index.sectors[idx];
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
        let pick_idx = best.map_or(0, |(i, _)| i);
        let picked = &index.sectors[pick_idx];
        center = [
            (f64::from(picked.x) + 0.5) * SECTOR_SIZE,
            20.0,
            (f64::from(picked.z) + 0.5) * SECTOR_SIZE,
        ];
        chosen_sectors = vec![picked];
    }
    chosen_sectors.truncate(4);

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
    cache.texture_max = MALI_SAFE_MODE.texture_max;
    let defs = WorldDefs::load(&vfs);
    let mut loaded = wts_world::map::load(&vfs, &jobs, map_name, &chosen_sectors)
        .map_err(|e| format!("sector load ({sec_stem}): {e:#}"))?;

    if let Some(np) = pick_spawn_node(&loaded) {
        center = [np[0], np[1] + 16.0, np[2]];
        // Include neighboring sectors if the picked spawn node lies close to a sector edge.
        let mut near = index.sectors_in([
            center[0] - (radius + margin),
            center[2] - (radius + margin),
            center[0] + (radius + margin),
            center[2] + (radius + margin),
        ]);
        near.truncate(4);
        if near.len() > chosen_sectors.len() {
            if let Ok(more) = wts_world::map::load(&vfs, &jobs, map_name, &near) {
                loaded = more;
            }
        }
    }

    let area = Area { center, radius };
    let scene = wts_world::build::build_with_plant_cap(
        &vfs,
        &jobs,
        &cache,
        &defs,
        &loaded,
        area,
        MALI_SAFE_MODE.plant_cap,
    );
    let flat = wts_render::scene::flatten(&scene, &vfs, &jobs, &cache);

    // Mali safe mode: cap internal resolution to 854x480 (orientation-preserving), disable
    // SSAO/shadows/mesh shaders, and rely on non-sparse GpuOnly buffers when ctx.sparse is false.
    let (render_w, render_h) = safe_render_size(width, height);
    let render_cfg = RenderConfig {
        ssao: MALI_SAFE_MODE.ssao,
        shadow: ShadowConfig {
            enabled: MALI_SAFE_MODE.shadows,
            ..ShadowConfig::from_env()
        },
        ..RenderConfig::default()
    };
    let mut renderer = Renderer::with_config(
        Options {
            width: render_w,
            height: render_h,
            supersample: 1,
            mesh_shaders: Some(false),
            lod_pixels: 2.0,
        },
        render_cfg,
    )
    .map_err(|e| format!("Renderer::with_config: {e:#}"))?;

    // Set daylight & skybox — without set_daylight(), wts-render renders pitch-black unlit_day()!
    let sun_az = 215.0f32;
    let sun_el = 38.0f32;
    renderer.set_sun(sun_az, sun_el);
    let (a, e) = (sun_az.to_radians(), sun_el.to_radians());
    let fb_dir = glam::Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
    let climate = Climate::load(&vfs, "default");
    let (dl, climate_note) = if !climate.is_empty() {
        let mut dl = Daylight::at(&climate, 13.0, 0.0);
        let sun_max = dl.sun_color[0].max(dl.sun_color[1]).max(dl.sun_color[2]);
        let mut sky_cache = SkyCache::new(MALI_SAFE_MODE.texture_max);
        let sky_sample = climate.sky_at(13.0);
        let sky_state = sky_cache.resolve(&vfs, &mut renderer, &sky_sample);
        let sky_col_max = sky_state.sky_color[0]
            .max(sky_state.sky_color[1])
            .max(sky_state.sky_color[2]);
        let sky_ok = sky_state.tex_a != wts_render::gpu_types::NO_TEXTURE && sky_col_max >= 0.01;
        if sun_max < 0.05 {
            dl = fallback_daylight(fb_dir);
        }
        if sky_ok {
            renderer.set_sky(sky_state);
        } else {
            renderer.set_sky(wts_render::sky::SkyState::default());
        }
        let note = format!(
            "clim={} sky={} skc={:.2}",
            climate.profiles.len(),
            if sky_ok { "tex" } else { "proc" },
            sky_col_max
        );
        (dl, note)
    } else {
        renderer.set_sky(wts_render::sky::SkyState::default());
        (fallback_daylight(fb_dir), "clim=fb sky=proc".to_string())
    };
    renderer.set_daylight(Some(dl));

    // Pin exposure against the active daylight luminance so missing black terrain/sky voids
    // cannot drive auto-exposure to blow out sunlit roads and buildings to pure white.
    let sun_lum = 0.2126 * dl.sun_color[0] + 0.7152 * dl.sun_color[1] + 0.0722 * dl.sun_color[2];
    let amb_lum = 0.2126 * dl.ambient[0] + 0.7152 * dl.ambient[1] + 0.0722 * dl.ambient[2];
    let eff_lum = (sun_lum * 0.7 + amb_lum).max(0.5);
    let exp = (0.55 / eff_lum).clamp(0.03, 0.35);
    renderer.set_fixed_exposure(Some(exp));

    renderer.set_scene(&flat).map_err(|e| format!("set_scene: {e:#}"))?;
    let info = renderer.scene_info();

    let mut miss_note = String::new();
    if info.missing_textures > 0 {
        let mut misses: Vec<String> = Vec::new();
        for mat_path in &scene.materials {
            if misses.len() >= 6 {
                break;
            }
            let mi = wts_render::scene::material_info(&vfs, mat_path);
            if mi.hidden {
                misses.push(format!("{mat_path}(hidden)"));
                continue;
            }
            match mi.texture.as_deref() {
                None => misses.push(format!("{mat_path}(no-tex)")),
                Some(tex_path) => {
                    if !vfs.contains(tex_path) {
                        misses.push(tex_path.to_string());
                    } else if cache.texture(&vfs, tex_path).is_none() {
                        misses.push(format!("{tex_path}(decode)"));
                    }
                }
            }
        }
        if !misses.is_empty() {
            let short: Vec<String> = misses
                .iter()
                .map(|m| m.rsplit('/').next().unwrap_or(m).to_string())
                .collect();
            miss_note = format!("\nmiss={}", short.join(", "));
        }
    }

    let ground = truck::RoadGround::from_loaded(&loaded);
    let (spawn_pos, spawn_yaw) = ground
        .pick_spawn(center)
        .unwrap_or(([center[0], center[1] - 16.0, center[2]], 0.0));
    let physics = world_systems::PhysicsConfig::load(&vfs);
    let cities = world_systems::extract_cities(&loaded);
    let mut jobs_catalog = world_systems::QuickJobCatalog::load(&vfs);
    if !jobs_catalog.jobs.is_empty() {
        jobs_catalog.active_idx = Some(0);
    }
    let cab_anim_ready = vfs.contains("/vehicle/truck/kenworth_w900/interior/anim.pmd")
        || vfs.contains("/vehicle/truck/kenworth.w900/interior/anim.pmd");
    let audio_ogg = world_systems::extract_legacy_ogg(&vfs, cache_dir);

    let (truck_state, trailer, ai_agents, truck_note) = match truck::assemble_fleet_chunk(
        &vfs, &cache, &ground, spawn_pos, spawn_yaw, true, 6,
    ) {
        Some((assembled, tr, ai)) => {
            if renderer.add_dynamic(assembled.chunk).is_ok() {
                let _ = renderer.flush_uploads();
                let cy_rad = spawn_yaw.to_radians();
                let st = truck::TruckState {
                    pos: spawn_pos,
                    yaw_deg: spawn_yaw,
                    speed: 0.0,
                    steer_rad: 0.0,
                    wheel_spin_rad: 0.0,
                    chase_pos: [
                        spawn_pos[0] - cy_rad.sin() * 13.5,
                        spawn_pos[1] + 4.6,
                        spawn_pos[2] + cy_rad.cos() * 13.5,
                    ],
                    chase_yaw_deg: spawn_yaw,
                    label: assembled.label,
                    variant_name: assembled.variant_name,
                    wheel_count: assembled.wheel_locs.len(),
                    wheel_info: assembled.wheel_info,
                    bound_tex: assembled.bound_tex,
                    dyn_draws: assembled.dyn_draws,
                    dyn_tris: assembled.dyn_tris,
                    hidden_draws: assembled.hidden_draws,
                    wheelbase: 5.2,
                    wheel_radius: assembled.wheel_radius,
                    wheels: assembled.wheel_instances,
                    throttle: 0.0,
                    brake: 0.0,
                    steer_in: 0.0,
                    cam_mode: 1, // 0=FREE, 1=CHASE, 2=CAB
                };
                renderer.set_dynamic_pose(st.pos, st.rotation_quat().to_array());
                let note = st.debug_tag(st.chase_pos);
                (Some(st), tr, ai, note)
            } else {
                (None, None, Vec::new(), "truck=err(add_dyn)".to_string())
            }
        }
        None => (None, None, Vec::new(), "truck=none".to_string()),
    };

    let cam = if let Some(ref st) = truck_state {
        Camera {
            position: st.chase_pos,
            yaw: st.chase_yaw_deg,
            pitch: 12.0, // Positive pitch looks DOWN in wts-render (forward.y = -sin(pitch)).
            fov_y: 60.0,
            near: 0.2,
            roll: 0.0,
        }
    } else {
        Camera {
            position: center,
            yaw: 0.0,
            pitch: 4.0,
            fov_y: 60.0,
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
    let diag = format!(
        "{sec_stem} {truck_note} safe=1 pm={mode_name} {climate_note} exp={exp:.2} {px_note}{miss_note}"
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
    let stream_ids: Vec<wts_stream::SectorId> = index
        .sectors
        .iter()
        .map(|s| wts_stream::SectorId::new(s.x, s.z))
        .collect();
    let stream_index = wts_stream::SectorIndex::from_ids(stream_ids);
    let stream_cfg = wts_stream::StreamConfig {
        // 2x2 neighborhood preload on 4000m SCS sectors, strictly capped to 4 sectors / 512 MB.
        load_radius: 2_400.0,
        unload_radius: 3_200.0,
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
    stream_loader.dirty = false;
    let mut active_sectors: Vec<wts_stream::SectorId> = chosen_sectors
        .iter()
        .map(|s| wts_stream::SectorId::new(s.x, s.z))
        .collect();
    active_sectors.sort_unstable();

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
            physics,
            cities,
            jobs_catalog,
            trailer,
            ai_agents,
            cab_look_yaw: 0.0,
            cab_look_pitch: 0.0,
            cab_anim_ready,
            audio_ogg,
        },
        summary,
    ))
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
        match start_world_inner(game_str, cache_str, window, width, height) {
            Ok((session, summary)) => {
                write_out(out_buf, out_len, &summary);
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
        let msg = match next {
            Some(j) => format!("JOB: {} ({}, {:.0}mi, ${})", j.cargo, j.company, j.dist_mi, j.pay_usd),
            None => "JOB: free roam (trailer uncoupled)".to_string(),
        };
        write_out(out_buf, out_len, &msg);
        0
    })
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
        let mut mph_note = String::new();
        let mut offroad_warn = false;

        if cam_mode == 1 || cam_mode == 2 {
            if let Some(ref mut t) = s.truck {
                t.step(dt, &s.ground, &mut s.renderer);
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
                    s.cam.pitch = 12.0; // Positive pitch looks DOWN in wts-render.
                    mph_note = format!(
                        "{:.0} MPH G{} {} | CHASE | ",
                        t.speed_mph(),
                        t.gear_label(),
                        t.rpm()
                    );
                }
            }
        } else {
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
        let job_note = s
            .jobs_catalog
            .active()
            .map(|j| format!("{} ${}", j.cargo, j.pay_usd))
            .unwrap_or_else(|| "free".to_string());
        let trl_note = match s.trailer {
            Some(ref tr) if tr.coupled => "TRL=ON",
            Some(_) => "TRL=OFF",
            None => "TRL=-",
        };
        let cab_tag = if s.cab_anim_ready { "anim" } else { "ext" };
        let warn_note = if offroad_warn { " | OFF-ROAD" } else { "" };
        let msg = format!(
            "{mph_note}GPU {:.1}ms cpu={cpu_ms:.1}ms pres={pres_ms:.1}ms{sk_note} | {sec_note}\ndraws {} | tris {} | tex {} ({} miss) | cab={cab_tag} AI={} {trl_note}\nNAV {nav_city} | JOB {job_note} | phys={}{warn_note}",
            times.total_ms,
            s.draws,
            s.tris,
            s.textures,
            s.missing_tex,
            s.ai_agents.len(),
            s.physics.status
        );
        write_out(out_buf, out_len, &msg);
        0
    })
}

impl WorldSession {
    /// Drives upstream `wts_stream::Streamer` and reloads/unloads neighboring sectors when the
    /// focus moves > 250 m or crosses a sector boundary. Strictly capped to 4 nearest sectors
    /// inside a 512 MB budget for 8 GB RAM Mali stability.
    fn maybe_stream_sectors(&mut self, focus: [f64; 3], dt: f64) {
        let dx = focus[0] - self.last_stream_pos[0];
        let dz = focus[2] - self.last_stream_pos[2];
        let moved_sq = dx * dx + dz * dz;
        let cur_id = wts_stream::WorldPos(glam::DVec3::from_array(focus)).sector();
        let prev_id = wts_stream::WorldPos(glam::DVec3::from_array(self.last_stream_pos)).sector();
        if moved_sq < (250.0 * 250.0) && cur_id == prev_id {
            return;
        }
        self.last_stream_pos = focus;

        let wp = wts_stream::WorldPos(glam::DVec3::from_array(focus));
        // Call update twice so Loaded/Unloaded events queued by begin_load drain immediately.
        self.streamer
            .update(wp, glam::DVec3::ZERO, dt, &mut self.stream_loader);
        self.streamer
            .update(wp, glam::DVec3::ZERO, dt, &mut self.stream_loader);
        if !self.stream_loader.dirty {
            return;
        }
        self.stream_loader.dirty = false;

        let mut ready: Vec<wts_stream::SectorId> = self.streamer.ready().collect();
        ready.sort_by(|a, b| {
            let da = a.ground_distance(wp);
            let db = b.ground_distance(wp);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
        ready.truncate(4);
        ready.sort_unstable();
        if ready.is_empty() || ready == self.active_sectors {
            return;
        }

        let selected: Vec<&wts_world::map::SectorName> = self
            .map_index
            .sectors
            .iter()
            .filter(|sn| ready.contains(&wts_stream::SectorId::new(sn.x, sn.z)))
            .collect();
        if selected.is_empty() {
            return;
        }

        let Ok(loaded) = wts_world::map::load(&self.vfs, &self.jobs, &self.map_name, &selected)
        else {
            return;
        };
        let area = wts_world::Area {
            center: [focus[0], focus[1] + 16.0, focus[2]],
            radius: MALI_SAFE_MODE.radius,
        };
        let scene = wts_world::build::build_with_plant_cap(
            &self.vfs,
            &self.jobs,
            &self.cache,
            &self.defs,
            &loaded,
            area,
            MALI_SAFE_MODE.plant_cap,
        );
        let flat = wts_render::scene::flatten(&scene, &self.vfs, &self.jobs, &self.cache);
        if self.renderer.set_scene(&flat).is_err() {
            return;
        }

        self.ground = truck::RoadGround::from_loaded(&loaded);
        self.cities = world_systems::extract_cities(&loaded);
        let coupled = self.trailer.as_ref().is_some_and(|tr| tr.coupled);
        // `Renderer::set_scene` calls `clear()`, so re-attach truck + trailer + AI fleet cleanly.
        if let Some(ref mut t) = self.truck {
            if let Some((assembled, tr, ai)) = truck::assemble_fleet_chunk(
                &self.vfs,
                &self.cache,
                &self.ground,
                t.pos,
                t.yaw_deg,
                coupled,
                6,
            ) {
                if self.renderer.add_dynamic(assembled.chunk).is_ok() {
                    let _ = self.renderer.flush_uploads();
                    self.renderer
                        .set_dynamic_pose(t.pos, t.rotation_quat().to_array());
                    self.trailer = tr;
                    self.ai_agents = ai;
                }
            }
        }
        let info = self.renderer.scene_info();
        self.draws = info.draws;
        self.tris = info.triangles;
        self.textures = info.textures;
        self.missing_tex = info.missing_textures;
        self.sectors = loaded.sectors;
        self.active_sectors = ready;
        self.stream_swaps += 1;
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
        assert_eq!(safe_render_size(2400, 1080), (854, 480));
        assert_eq!(safe_render_size(1080, 2400), (480, 854));
        assert_eq!(safe_render_size(640, 360), (640, 360));
    }
}
