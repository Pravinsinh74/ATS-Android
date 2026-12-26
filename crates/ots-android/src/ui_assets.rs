//! Extracts authentic ATS 1.32 UI textures (`.tobj`/`.dds` -> PNG) and main menu music
//! (`.ogg`) from user-supplied `base.scs` / `core.scs` archives via `wts_formats::vfs::Vfs`.

use std::path::Path;

use wts_formats::texture::Format;
use wts_formats::vfs::Vfs;
use wts_render::bc_fallback;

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

fn adler32(data: &[u8]) -> u32 {
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in data {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) | s1
}

fn png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(body);
    let mut crc_buf = Vec::with_capacity(4 + body.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(body);
    out.extend_from_slice(&crc32_ieee(&crc_buf).to_be_bytes());
}

/// Zero-dependency valid RGBA8 PNG encoder using uncompressed (stored) zlib blocks.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0); // filter type 0 (None)
        let start = y * row_bytes;
        let end = (start + row_bytes).min(rgba.len());
        if start < end {
            raw.extend_from_slice(&rgba[start..end]);
            let pad = row_bytes - (end - start);
            if pad > 0 {
                raw.resize(raw.len() + pad, 0);
            }
        } else {
            raw.resize(raw.len() + row_bytes, 0);
        }
    }

    // Wrap raw scanlines in a minimal stored zlib stream.
    let mut zdata = Vec::with_capacity(raw.len() + 64);
    zdata.extend_from_slice(&[0x78, 0x01]);
    let chunks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, ch) in chunks.iter().enumerate() {
        let is_last = i + 1 == chunks.len();
        zdata.push(if is_last { 0x01 } else { 0x00 });
        let len = ch.len() as u16;
        zdata.extend_from_slice(&len.to_le_bytes());
        zdata.extend_from_slice(&(!len).to_le_bytes());
        zdata.extend_from_slice(ch);
    }
    zdata.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zdata.len() + 64);
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", &zdata);
    png_chunk(&mut png, b"IEND", &[]);
    png
}

pub(crate) fn decode_to_rgba(tex: &wts_formats::texture::Texture) -> Option<Vec<u8>> {
    let mip0 = tex.mips.first()?;
    let (w, h) = (tex.width, tex.height);
    if w == 0 || h == 0 {
        return None;
    }
    match tex.format {
        Format::Rgba8 => {
            let expected = (w as usize) * (h as usize) * 4;
            if mip0.len() >= expected {
                Some(mip0[..expected].to_vec())
            } else {
                None
            }
        }
        Format::Bgra8 => {
            let expected = (w as usize) * (h as usize) * 4;
            if mip0.len() >= expected {
                let mut out = Vec::with_capacity(expected);
                for px in mip0[..expected].chunks_exact(4) {
                    out.push(px[2]); // R
                    out.push(px[1]); // G
                    out.push(px[0]); // B
                    out.push(px[3]); // A
                }
                Some(out)
            } else {
                None
            }
        }
        Format::Bc1 | Format::Bc2 | Format::Bc3 | Format::Bc4 | Format::Bc5 | Format::Bc7 => {
            let out = bc_fallback::decode_bc_full(tex.format, mip0, w, h);
            if out.len() == (w as usize) * (h as usize) * 4 {
                Some(out)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Loads and decodes a UI `.mat` or `.tobj` texture from `vfs` into RGBA8 pixels.
pub fn load_mat_rgba(vfs: &Vfs, path: &str, max_dim: u32) -> Option<(u32, u32, Vec<u8>)> {
    let tobj = if path.ends_with(".tobj") {
        path.to_string()
    } else {
        crate::ui_sii::resolve_mat_to_tobj(vfs, path)?
    };
    let tex = vfs.texture(&tobj, max_dim).ok()?;
    let rgba = decode_to_rgba(&tex)?;
    Some((tex.width, tex.height, rgba))
}

fn save_tobj_png(vfs: &Vfs, tobj_path: &str, max_dim: u32, dest: &Path) -> Result<(), String> {
    let tex = vfs
        .texture(tobj_path, max_dim)
        .map_err(|e| format!("{tobj_path}: {e:#}"))?;
    let rgba = decode_to_rgba(&tex)
        .ok_or_else(|| format!("{tobj_path}: unsupported format {:?}", tex.format))?;
    let png = encode_png_rgba(tex.width, tex.height, &rgba);
    std::fs::write(dest, png).map_err(|e| format!("write {}: {e}", dest.display()))
}

fn find_matching_tobj(vfs: &Vfs, dirs: &[&str], keywords: &[&str]) -> Option<String> {
    for dir in dirs {
        let (mut files, _) = vfs.list(dir);
        files.sort();
        for f in &files {
            if !f.ends_with(".tobj") {
                continue;
            }
            let lower = f.to_ascii_lowercase();
            if keywords.is_empty() || keywords.iter().any(|k| lower.contains(k)) {
                return Some(format!("{}/{}", dir.trim_end_matches('/'), f));
            }
        }
    }
    None
}

fn save_mat_or_tobj_png(vfs: &Vfs, path: &str, max_dim: u32, dest: &Path) -> Result<String, String> {
    let tobj = crate::ui_sii::resolve_mat_to_tobj(vfs, path)
        .ok_or_else(|| format!("resolve_mat failed: {path}"))?;
    save_tobj_png(vfs, &tobj, max_dim, dest)?;
    Ok(tobj)
}

fn is_scenic_bg_candidate(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    if !(l.ends_with(".dds") || l.ends_with(".tobj") || l.ends_with(".mat")) {
        return false;
    }
    let name = l.rsplit('/').next().unwrap_or(&l);
    const BAD: &[&str] = &[
        "logo", "corner", "icon", "ico_", "spin", "globe", "world_of_trucks",
        "wotr", "arrow", "button", "btn", "cursor", "shadow", "mask", "border",
        "frame", "map_radius", "progress", "checkbox", "slider", "font", "glyph",
        "flag", "plate", "driver", "avatar", "skill", "star", "dot_", "slot",
        "empty", "cross", "bar_", "bar1", "bar2", "gradient", "noise", "white",
        "black", "blank", "alpha", "fade", "vignette", "dlc_", "hint", "steam",
    ];
    !BAD.iter().any(|b| name.contains(b))
}

fn decode_vfs_image_rgba(vfs: &Vfs, path: &str, max_dim: u32) -> Option<(u32, u32, Vec<u8>)> {
    let l = path.to_ascii_lowercase();
    let tex = if l.ends_with(".dds") {
        let bytes = vfs.read(path).ok()?;
        let mut t = wts_formats::texture::dds(&bytes).ok()?;
        t.cap(max_dim);
        t
    } else {
        let tobj = if l.ends_with(".tobj") {
            path.to_string()
        } else {
            crate::ui_sii::resolve_mat_to_tobj(vfs, path)?
        };
        vfs.texture(&tobj, max_dim).ok()?
    };
    let rgba = decode_to_rgba(&tex)?;
    Some((tex.width, tex.height, rgba))
}

/// Returns quality tier: `0` = reject (blank/tiny/transparent/portrait),
/// `1` = acceptable fallback (`>=256x180`, `w>=h`), `2` = preferred scenic widescreen (`>=512`, `1.2..=2.5`).
fn score_menu_backdrop(w: u32, h: u32, rgba: &[u8]) -> u8 {
    if w < 256 || h < 180 || rgba.len() < (w as usize) * (h as usize) * 4 {
        return 0;
    }
    let aspect = w as f32 / h as f32;
    if aspect < 1.0 || aspect > 2.8 {
        return 0;
    }
    let total_px = (w as usize) * (h as usize);
    let step = (total_px / 512).max(1);
    let mut sum_a = 0f64;
    let mut sum_l = 0f64;
    let mut sum_l2 = 0f64;
    let mut n = 0usize;
    let mut i = 0usize;
    while i < total_px {
        let off = i * 4;
        let r = rgba[off] as f64;
        let g = rgba[off + 1] as f64;
        let b = rgba[off + 2] as f64;
        let a = rgba[off + 3] as f64;
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        sum_a += a;
        sum_l += luma;
        sum_l2 += luma * luma;
        n += 1;
        i += step;
    }
    if n == 0 {
        return 0;
    }
    let mean_a = sum_a / n as f64;
    let mean_l = sum_l / n as f64;
    let var_l = (sum_l2 / n as f64 - mean_l * mean_l).max(0.0);
    // Reject transparent overlays, solid black/white cards, and flat gradient bars.
    if mean_a < 210.0 || mean_l < 6.0 || var_l.sqrt() < 12.0 {
        return 0;
    }
    if w >= 512 && w > h && (1.2..=2.5).contains(&aspect) {
        2
    } else {
        1
    }
}

/// Enumerates `/material/ui/loading/`, `/material/ui/desktop/`, and `/material/ui/background/`
/// inside the mounted ATS 1.32 archives, decodes the best scenic `.dds`/`.tobj`/`.mat` texture
/// in Rust to raw RGBA8888 bytes, and returns `(width, height, rgba, vfs_path)`.
pub fn load_menu_bg_rgba(game_dir: &str) -> Result<(u32, u32, Vec<u8>, String), String> {
    let vfs = crate::open_vfs_resolved(game_dir)?;
    load_menu_bg_rgba_from_vfs(&vfs)
}

pub struct WorldMapRgba {
    pub width: u32,
    pub height: u32,
    pub center_x: f32,
    pub center_z: f32,
    pub half_size: f32,
    pub rgba: Vec<u8>,
}

fn stitch_map_quadrants(
    decoded: &[(u32, u32, Vec<u8>)],
) -> Result<(u32, u32, Vec<u8>), String> {
    if decoded.len() != 4 {
        return Err("world map requires four quadrants".to_string());
    }
    let (tile_w, tile_h) = (decoded[0].0, decoded[0].1);
    if decoded
        .iter()
        .any(|(w, h, _)| *w != tile_w || *h != tile_h)
    {
        return Err("world-map quadrant textures have different dimensions".to_string());
    }
    let (width, height) = (tile_w * 2, tile_h * 2);
    let mut rgba = vec![0; width as usize * height as usize * 4];
    for (i, (_, _, tile)) in decoded.iter().enumerate() {
        let col = i / 2;
        let row = i % 2;
        let row_bytes = tile_w as usize * 4;
        for y in 0..tile_h as usize {
            let src = y * row_bytes;
            let dst =
                ((row * tile_h as usize + y) * width as usize + col * tile_w as usize) * 4;
            rgba[dst..dst + row_bytes].copy_from_slice(&tile[src..src + row_bytes]);
        }
    }
    Ok((width, height, rgba))
}

/// Decodes the four ATS world-map quadrants and uses the map definition's world bounds.
pub fn load_world_map_rgba(game_dir: &str) -> Result<WorldMapRgba, String> {
    let vfs = crate::open_vfs_resolved(game_dir)?;
    let map_data = wts_formats::defs::units(&vfs, "/def/map_data.sii")
        .into_iter()
        .find(|unit| unit.kind == "map_data")
        .ok_or_else(|| "map_data unit missing from /def/map_data.sii".to_string())?;
    let numbers = |value: &str| -> Vec<f32> {
        value
            .split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    let center = numbers(
        map_data
            .get("ui_map_center")
            .ok_or_else(|| "ui_map_center missing from map_data".to_string())?,
    );
    if center.len() < 2 {
        return Err("ui_map_center must contain two coordinates".to_string());
    }
    let size_km = numbers(
        map_data
            .get("ui_map_size")
            .ok_or_else(|| "ui_map_size missing from map_data".to_string())?,
    )
    .first()
    .copied()
    .filter(|size| size.is_finite() && *size > 0.0)
    .ok_or_else(|| "ui_map_size is invalid".to_string())?;
    let half_size = size_km * 25.0;

    let mut decoded = Vec::with_capacity(4);
    for i in 0..4 {
        let mut first_error = None;
        let mut image = None;
        for ext in ["mat", "tobj", "dds"] {
            let path = format!("/material/ui/map/map{i}.{ext}");
            if !vfs.contains(&path) {
                continue;
            }
            match decode_vfs_image_rgba(&vfs, &path, 768) {
                Some(image_data) => {
                    image = Some(image_data);
                    break;
                }
                None => first_error = Some(format!("failed to decode {path}")),
            }
        }
        decoded.push(image.ok_or_else(|| {
            first_error.unwrap_or_else(|| format!("map{i} texture missing under /material/ui/map"))
        })?);
    }
    let (width, height, rgba) = stitch_map_quadrants(&decoded)?;
    Ok(WorldMapRgba {
        width,
        height,
        center_x: center[0],
        center_z: center[1],
        half_size,
        rgba,
    })
}

pub(crate) fn load_menu_bg_rgba_from_vfs(vfs: &Vfs) -> Result<(u32, u32, Vec<u8>, String), String> {
    // 1. Check common explicit ATS 1.32 loading/desktop backdrop paths first.
    let explicit = [
        "/material/ui/loading/loading_01.mat",
        "/material/ui/loading/loading_02.mat",
        "/material/ui/loading/loading_03.mat",
        "/material/ui/loading/loading_01.tobj",
        "/material/ui/loading/loading_02.tobj",
        "/material/ui/loading/background.mat",
        "/material/ui/background/default.mat",
        "/material/ui/desktop/background.mat",
        "/material/ui/desktop/bg.mat",
    ];
    let mut fallback: Option<(u32, u32, Vec<u8>, String)> = None;
    for p in explicit {
        if let Some((w, h, rgba)) = decode_vfs_image_rgba(vfs, p, 1280) {
            let tier = score_menu_backdrop(w, h, &rgba);
            if tier == 2 {
                return Ok((w, h, rgba, p.to_string()));
            } else if tier == 1 && fallback.is_none() {
                fallback = Some((w, h, rgba, p.to_string()));
            }
        }
    }

    // 2. Recursively enumerate real ATS 1.32 background folders in VFS (no blind hardcoding).
    let roots = [
        "/material/ui/loading",
        "/material/ui/desktop",
        "/material/ui/background",
        "/material/ui/title",
        "/material/ui/intro",
    ];
    for root in roots {
        let mut entries = collect_tree(vfs, root, 3, 400);
        // Prefer .tobj, then .dds, then .mat (so direct textures decode fastest).
        entries.sort_by_key(|p| {
            let ext_pri = if p.ends_with(".tobj") {
                0u8
            } else if p.ends_with(".dds") {
                1u8
            } else {
                2u8
            };
            (ext_pri, p.clone())
        });
        for p in entries {
            if !is_scenic_bg_candidate(&p) {
                continue;
            }
            if let Some((w, h, rgba)) = decode_vfs_image_rgba(vfs, &p, 1280) {
                let tier = score_menu_backdrop(w, h, &rgba);
                if tier == 2 {
                    return Ok((w, h, rgba, p));
                } else if tier == 1 && fallback.is_none() {
                    fallback = Some((w, h, rgba, p));
                }
            }
        }
    }

    fallback.ok_or_else(|| "no scenic ATS 1.32 backdrop texture found in /material/ui/{loading,desktop,background}".to_string())
}

/// Counts total UI elements across the ATS 1.32 desktop `.sii` file group.
pub fn count_desktop_elements(vfs: &Vfs) -> usize {
    let desktop_files = [
        "/ui/desktop.sii",
        "/ui/desktop_background.sii",
        "/ui/desktop_overlay.sii",
        "/ui/widget_links.sii",
        "/ui/widget.sii",
        "/ui/time_widget.sii",
        "/ui/truck_widget.sii",
        "/ui/personal_widget.sii",
        "/ui/weblinks_widget.sii",
    ];
    let mut total = 0usize;
    for p in desktop_files {
        if let Some(layout) = crate::ui_sii::parse_ui_sii_with_vfs(vfs, p) {
            total += layout.elements.len();
        }
    }
    total
}

/// Extracts authentic ATS 1.32 UI sprites and menu music discovered in `ats132_ui_fixture.zip`
/// straight from `base.scs` / `core.scs` into `out_dir`, returning a `|`-separated manifest.
pub fn extract_ats_ui_assets(game_dir: &str, out_dir: &str) -> String {
    let Ok(vfs) = crate::open_vfs_resolved(game_dir) else {
        return "ERROR|Vfs::open failed".to_string();
    };
    let out = Path::new(out_dir);
    let _ = std::fs::create_dir_all(out);

    let desktop_els = count_desktop_elements(&vfs);
    let loading_els = crate::ui_sii::parse_ui_sii_with_vfs(&vfs, "/ui/loading.sii")
        .map_or(0, |l| l.elements.len());

    let mut manifest = Vec::new();
    let mut tex_decoded = 0usize;
    let mut first_ui_err: Option<String> = None;

    // Exact .mat assets parsed from ATS 1.32 /ui/desktop.sii, /ui/loading.sii, /ui/adviser.sii,
    // and all 24 unique desktop tiles + driver portrait + company emblem (no recycling 6 icons).
    let exact_mats: &[(&str, &str, u32, &str)] = &[
        ("ats_logo", "/material/ui/loading/logo.mat", 512, "ats_logo.png"),
        ("drive_1", "/material/ui/drive_1.mat", 256, "drive_1.png"),
        ("drive_2", "/material/ui/drive_2.mat", 256, "drive_2.png"),
        ("drive_3", "/material/ui/drive_3.mat", 256, "drive_3.png"),
        ("loading_corner", "/material/ui/loading/corner.mat", 256, "loading_corner.png"),
        ("wotr_logo", "/material/ui/loading/world_of_trucks_logo.mat", 256, "wotr_logo.png"),
        ("adviser_bg", "/material/ui/adviser/bcg1.mat", 512, "adviser_bg.png"),
        ("adviser_logo", "/material/ui/adviser/logo.mat", 256, "adviser_logo.png"),
        ("adviser_fuel", "/material/ui/adviser/fuel.mat", 128, "adviser_fuel.png"),
        ("adviser_bar", "/material/ui/adviser/bar_up1.mat", 256, "adviser_bar.png"),
        ("adviser_limit", "/material/ui/adviser/limit_sign.mat", 128, "adviser_limit.png"),
        ("map_player", "/material/ui/map/player.mat", 128, "player_arrow.png"),
        // Legacy shared aliases (kept for compatibility with loading/adviser)
        ("ico_job", "/material/ui/adviser/ico_job.mat", 128, "ico_job.png"),
        ("ico_map", "/material/ui/adviser/ico_navigator.mat", 128, "ico_map.png"),
        ("ico_truck", "/material/ui/adviser/truck.mat", 128, "ico_truck.png"),
        ("ico_options", "/material/ui/adviser/ico_assistance.mat", 128, "ico_options.png"),
        ("ico_exit", "/material/ui/adviser/cancel.mat", 128, "ico_exit.png"),
        ("ico_cargo", "/material/ui/adviser/cargo.mat", 128, "ico_cargo.png"),
        ("ico_trailer", "/material/ui/adviser/trailer.mat", 128, "ico_trailer.png"),
    ];
    for &(key, mat_path, max_dim, out_name) in exact_mats {
        match save_mat_or_tobj_png(&vfs, mat_path, max_dim, &out.join(out_name)) {
            Ok(tobj) => {
                tex_decoded += 1;
                manifest.push(format!("{key}={tobj}"));
            }
            Err(e) => {
                if first_ui_err.is_none() {
                    first_ui_err = Some(e);
                }
            }
        }
    }

    // 26 unique Main Menu icons (24 tiles + driver portrait + company emblem) with per-slot fallbacks.
    let menu_unique: &[(&str, &[&str], &str)] = &[
        // Bottom dock (10)
        ("ico_job_market", &["/material/ui/adviser/ico_job.mat"], "ico_job_market.png"),
        ("ico_world_map", &["/material/ui/adviser/ico_navigator.mat"], "ico_world_map.png"),
        ("ico_radio", &["/material/ui/button/play_1.mat", "/material/ui/adviser/ico_help.mat"], "ico_radio.png"),
        ("ico_email", &["/material/ui/adviser/mail1.mat", "/material/ui/adviser/mail2.mat"], "ico_email.png"),
        ("ico_photo", &["/material/ui/button/camera.mat", "/material/ui/adviser/ico_press.mat"], "ico_photo.png"),
        ("ico_browser", &["/material/ui/button/dlc_browser_open.mat", "/material/ui/adviser/truck.mat"], "ico_browser.png"),
        ("ico_saveload", &["/material/ui/autosave.mat", "/material/ui/adviser/ico_job.mat"], "ico_saveload.png"),
        ("ico_dock_opts", &["/material/ui/adviser/ico_assistance.mat", "/material/ui/adviser/ico_help.mat"], "ico_dock_opts.png"),
        ("ico_profiles", &["/material/ui/button/profile1.mat", "/material/ui/driver_plate.mat"], "ico_profiles.png"),
        ("ico_quit", &["/material/ui/adviser/cancel.mat"], "ico_quit.png"),
        // PLAYER 4x2 grid (8)
        ("ico_progress", &["/material/ui/button/bar_1.mat", "/material/ui/adviser/ico_current.mat"], "ico_progress.png"),
        ("ico_skills", &["/material/ui/icon/skill_distance.mat", "/material/ui/skill_pt_active.mat"], "ico_skills.png"),
        ("ico_tdealer", &["/material/ui/button/tdealer_pin_n_big.mat", "/material/ui/adviser/truck.mat"], "ico_tdealer.png"),
        ("ico_trdealer", &["/material/ui/adviser/trailer.mat"], "ico_trdealer.png"),
        ("ico_tupgrade", &["/material/ui/button/customize_n.mat", "/material/ui/adviser/ico_assistance.mat"], "ico_tupgrade.png"),
        ("ico_trupgrade", &["/material/ui/adviser/cargo.mat"], "ico_trupgrade.png"),
        ("ico_cabin", &["/material/ui/button/cabin.mat", "/material/ui/adviser/gear.mat"], "ico_cabin.png"),
        ("ico_diag", &["/material/ui/adviser/ico_alarm.mat"], "ico_diag.png"),
        // COMPANY 4x2 grid (6)
        ("ico_truckmgr", &["/material/ui/adviser/truck_small.mat", "/material/ui/adviser/truck.mat"], "ico_truckmgr.png"),
        ("ico_trailermgr", &["/material/ui/company_manager/trailer_dummy_icon.mat", "/material/ui/adviser/trailer.mat"], "ico_trailermgr.png"),
        ("ico_drivermgr", &["/material/ui/company_manager/driver_skills_icons.mat", "/material/ui/adviser/fatigue.mat"], "ico_drivermgr.png"),
        ("ico_garagemgr", &["/material/ui/company_manager/garage_ico_big_n.mat", "/material/ui/job_start.mat"], "ico_garagemgr.png"),
        ("ico_bank", &["/material/ui/button/loan_n.mat", "/material/ui/adviser/money_icon.mat"], "ico_bank.png"),
        ("ico_recruit", &["/material/ui/button/recruit_0.mat", "/material/ui/job_target.mat"], "ico_recruit.png"),
        // Header portrait & emblem (2)
        ("driver_portrait", &["/material/ui/driver/0.mat", "/material/ui/driver_plate.mat"], "driver_portrait.png"),
        ("company_emblem", &["/material/ui/company_manager/green_arrow.mat", "/material/ui/adviser/money_icon.mat"], "company_emblem.png"),
    ];
    for &(key, cands, out_name) in menu_unique {
        let mut ok = false;
        for &cand in cands {
            if let Ok(tobj) = save_mat_or_tobj_png(&vfs, cand, 128, &out.join(out_name)) {
                tex_decoded += 1;
                manifest.push(format!("{key}={tobj}"));
                ok = true;
                break;
            }
        }
        if !ok && first_ui_err.is_none() {
            first_ui_err = Some(format!("{key} missing"));
        }
    }

    // Fallback SCS logo search (when not present under /material/ui/loading/).
    if let Some(vp) = find_matching_tobj(
        &vfs,
        &["/material/ui/logo", "/material/ui/desktop", "/material/ui"],
        &["scs", "intro_scs"],
    ) {
        if save_tobj_png(&vfs, &vp, 512, &out.join("scs_logo.png")).is_ok() {
            tex_decoded += 1;
            manifest.push(format!("scs_logo={vp}"));
        }
    }

    // Extract a real scenic 2D ATS 1.32 background artwork for MainMenuActivity & WorldActivity loading screen.
    match load_menu_bg_rgba_from_vfs(&vfs) {
        Ok((bw, bh, brgba, bpath)) => {
            let png = encode_png_rgba(bw, bh, &brgba);
            if std::fs::write(out.join("menu_bg.png"), &png).is_ok() {
                let _ = std::fs::write(out.join("loading_bg.png"), &png);
                tex_decoded += 1;
                manifest.push(format!("menu_bg={bpath} ({bw}x{bh})"));
            }
        }
        Err(e) => {
            manifest.push(format!("menu_bg_err={e}"));
        }
    }

    // Real ATS 1.32 desktop menu music from /sound/music/.
    let music_prefs = [
        "/sound/music/desktop_1.ogg",
        "/sound/music/desktop_2.ogg",
        "/sound/music/desktop_3.ogg",
        "/sound/music/garage.ogg",
    ];
    if let Some(vp) = music_prefs.into_iter().find(|p| vfs.contains(p)) {
        if let Ok(bytes) = vfs.read(vp) {
            if std::fs::write(out.join("menu_music.ogg"), bytes).is_ok() {
                manifest.push(format!("music={vp}"));
            }
        }
    }

    let err_str = first_ui_err.unwrap_or_else(|| "ok".to_string());
    let summary = format!(
        "ui_report=desktop_els={desktop_els} loading_els={loading_els} ui_tex_decoded={tex_decoded} first_ui_err={err_str}"
    );
    manifest.push(summary);
    format!("OK|{}", manifest.join("|"))
}

/// Writes a Deflate-compressed (method 8) ZIP archive using `flate2`.
pub fn write_deflated_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let name_b = name.as_bytes();
        let crc = crc32_ieee(data);
        let uncomp_len = data.len() as u32;

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        let comp = if enc.write_all(data).is_ok() {
            enc.finish().unwrap_or_else(|_| data.clone())
        } else {
            data.clone()
        };
        let (method, payload): (u16, &[u8]) = if comp.len() < data.len() {
            (8, &comp)
        } else {
            (0, data)
        };
        let comp_len = payload.len() as u32;
        let offset = out.len() as u32;

        // Local file header (30 B + name)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(payload);

        // Central directory header (46 B + name)
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&comp_len.to_le_bytes());
        central.extend_from_slice(&uncomp_len.to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn collect_tree(vfs: &Vfs, root: &str, max_depth: usize, max_files: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.trim_end_matches('/').to_string(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if out.len() >= max_files {
            break;
        }
        let (mut files, mut subdirs) = vfs.list(&dir);
        files.sort();
        for f in files {
            out.push(format!("{dir}/{f}"));
            if out.len() >= max_files {
                break;
            }
        }
        if depth < max_depth {
            subdirs.sort();
            for sd in subdirs.into_iter().rev() {
                stack.push((format!("{dir}/{sd}"), depth + 1));
            }
        }
    }
    out
}

/// Scans `base.scs`, `core.scs`, and `locale.scs` via `Vfs` and exports:
/// - `ui_inventory.txt` listing all paths under `/ui/`, `/material/ui/`, `/video/`, `/sound/music/`
/// - All `/ui/*.sii` and `/ui/template/*.sii` layout files (priority first)
/// - Smallest/essential `.mat`/`.tobj`/`.dds` assets for logo, loading, desktop, and adviser
/// Strictly capped under 7.5 MB and 440 entries per zip using Deflate compression.
pub fn export_ats_ui_fixture(game_dir: &str, fallback_dir: &str) -> String {
    use std::collections::HashSet;
    use std::io::Write;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    const MAX_PART_BYTES: usize = 7_300_000;
    const MAX_PART_ENTRIES: usize = 440;

    let vfs = match crate::open_vfs_resolved(game_dir) {
        Ok(v) => v,
        Err(e) => return format!("ERROR|Vfs::open failed: {e:#}"),
    };

    let ui_paths = collect_tree(&vfs, "/ui", 3, 1500);
    let mat_ui_paths = collect_tree(&vfs, "/material/ui", 3, 2500);
    let video_paths = collect_tree(&vfs, "/video", 2, 200);
    let music_paths = collect_tree(&vfs, "/sound/music", 2, 200);

    let mut inv = String::new();
    inv.push_str("# ATS 1.32 UI Asset Inventory\n");
    inv.push_str(&format!("# Archives: {}\n", vfs.archive_names().join(", ")));
    inv.push_str(&format!(
        "# Counts: /ui={} /material/ui={} /video={} /sound/music={}\n\n",
        ui_paths.len(),
        mat_ui_paths.len(),
        video_paths.len(),
        music_paths.len()
    ));
    for (label, list) in [
        ("== /ui ==", &ui_paths),
        ("== /material/ui ==", &mat_ui_paths),
        ("== /video ==", &video_paths),
        ("== /sound/music ==", &music_paths),
    ] {
        inv.push_str(label);
        inv.push('\n');
        for p in list {
            inv.push_str(p);
            inv.push('\n');
        }
        inv.push('\n');
    }

    // Prioritize core .sii layouts first.
    let mut sii_files: Vec<String> = ui_paths
        .iter()
        .filter(|p| p.ends_with(".sii"))
        .cloned()
        .collect();
    let sii_rank = |p: &str| -> u8 {
        let l = p.to_ascii_lowercase();
        if l.contains("desktop") || l.contains("loading") || l.contains("adviser") {
            0
        } else if l.contains("title") || l.contains("splash") || l.contains("menu") {
            1
        } else if l.contains("/template/") {
            2
        } else {
            3
        }
    };
    sii_files.sort_by(|a, b| sii_rank(a).cmp(&sii_rank(b)).then_with(|| a.cmp(b)));

    // Collect essential textures from logo, loading, desktop, adviser (smallest first).
    let mut tex_candidates: Vec<(usize, String, Vec<u8>)> = Vec::new();
    let tex_roots = [
        "/material/ui/logo",
        "/material/ui/loading",
        "/material/ui/desktop",
        "/material/ui/adviser",
    ];
    for root in tex_roots {
        let mut group: Vec<(String, Vec<u8>)> = Vec::new();
        for p in &mat_ui_paths {
            if !p.starts_with(root) {
                continue;
            }
            if !(p.ends_with(".mat") || p.ends_with(".tobj") || p.ends_with(".dds")) {
                continue;
            }
            if let Ok(b) = vfs.read(p) {
                // Skip huge single DDS files > 1.5 MB so we stay comfortably under 7.5 MB.
                if b.len() <= 1_500_000 {
                    group.push((p.clone(), b));
                }
            }
        }
        group.sort_by_key(|(_, b)| b.len());
        for (p, b) in group.into_iter().take(120) {
            tex_candidates.push((b.len(), p, b));
        }
    }
    // Keep .mat/.tobj first, then smaller .dds.
    tex_candidates.sort_by_key(|(len, p, _)| {
        let ext_pri = if p.ends_with(".mat") {
            0usize
        } else if p.ends_with(".tobj") {
            1
        } else {
            2
        };
        (ext_pri, *len)
    });

    let mut added: HashSet<String> = HashSet::new();
    let mut parts: Vec<Vec<(String, Vec<u8>)>> = vec![Vec::new()];
    let mut part_est_bytes: usize = 0;

    let mut push_entry = |name: String, bytes: Vec<u8>| {
        if !added.insert(name.clone()) {
            return;
        }
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
        let est = if enc.write_all(&bytes).is_ok() {
            enc.finish().map_or(bytes.len(), |v| v.len())
        } else {
            bytes.len()
        } + name.len()
            + 96;

        let cur = parts.last().unwrap();
        if !cur.is_empty() && (cur.len() + 1 > MAX_PART_ENTRIES || part_est_bytes + est > MAX_PART_BYTES) {
            if parts.len() >= 2 {
                return; // Cap at 2 parts max (<= 15 MB total).
            }
            parts.push(Vec::new());
            part_est_bytes = 0;
        }
        if est <= MAX_PART_BYTES {
            parts.last_mut().unwrap().push((name, bytes));
            part_est_bytes += est;
        }
    };

    push_entry("ui_inventory.txt".to_string(), inv.into_bytes());
    for p in &sii_files {
        if let Ok(b) = vfs.read(p) {
            push_entry(p.trim_start_matches('/').to_string(), b);
        }
    }
    for (_, p, b) in tex_candidates {
        push_entry(p.trim_start_matches('/').to_string(), b);
    }

    let mut written_notes = Vec::new();
    let mut last_err = String::new();
    let base_dirs = [
        Path::new("/sdcard/Download").to_path_buf(),
        Path::new(fallback_dir).to_path_buf(),
    ];

    for (idx, entries) in parts.iter().enumerate() {
        let fname = if parts.len() == 1 {
            "ats132_ui_fixture.zip".to_string()
        } else {
            format!("ats132_ui_fixture_part{}.zip", idx + 1)
        };
        let zip_bytes = write_deflated_zip(entries);
        let mut wrote = false;
        for d in &base_dirs {
            if d.as_os_str().is_empty() {
                continue;
            }
            let _ = std::fs::create_dir_all(d);
            let dest = d.join(&fname);
            match std::fs::write(&dest, &zip_bytes) {
                Ok(()) => {
                    written_notes.push(format!(
                        "{} ({} entries, {:.2} MB)",
                        dest.display(),
                        entries.len(),
                        zip_bytes.len() as f64 / (1024.0 * 1024.0)
                    ));
                    wrote = true;
                    break;
                }
                Err(e) => last_err = format!("{}: {e}", dest.display()),
            }
        }
        if !wrote {
            return format!("ERROR|Write failed: {last_err}");
        }
    }

    format!(
        "OK|Exported:\n{}\nCounts: /ui={} /material/ui={} /video={} /sound/music={}",
        written_notes.join("\n"),
        ui_paths.len(),
        mat_ui_paths.len(),
        video_paths.len(),
        music_paths.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_png_rgba_writes_valid_png_signature_and_chunks() {
        let rgba = [255u8, 128, 0, 255, 0, 64, 255, 255];
        let png = encode_png_rgba(2, 1, &rgba);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert!(png.windows(4).any(|w| w == b"IHDR"));
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn write_deflated_zip_produces_valid_archive_header() {
        let entries = vec![("ui_inventory.txt".to_string(), b"hello world ".repeat(40))];
        let z = write_deflated_zip(&entries);
        assert_eq!(&z[..4], &[0x50, 0x4b, 0x03, 0x04]);
        assert!(z.len() < entries[0].1.len(), "expected Deflate compression to shrink text");
    }

    #[test]
    fn scenic_bg_filter_allows_loading_art_and_rejects_logos_or_blank() {
        assert!(is_scenic_bg_candidate("/material/ui/loading/loading_01.dds"));
        assert!(is_scenic_bg_candidate("/material/ui/desktop/sunset.tobj"));
        assert!(!is_scenic_bg_candidate("/material/ui/loading/logo.dds"));
        assert!(!is_scenic_bg_candidate("/material/ui/loading/corner.tobj"));
        assert!(!is_scenic_bg_candidate("/material/ui/loading/spinner.dds"));

        // Flat grey image must be rejected (tier 0).
        let flat = vec![128u8; 640 * 360 * 4];
        assert_eq!(score_menu_backdrop(640, 360, &flat), 0);

        // High-contrast opaque widescreen image must score tier 2.
        let mut scenic = vec![255u8; 640 * 360 * 4];
        for y in 0..360u32 {
            for x in 0..640u32 {
                let i = ((y * 640 + x) * 4) as usize;
                scenic[i] = ((x * 220) / 640) as u8;
                scenic[i + 1] = ((y * 180) / 360) as u8;
                scenic[i + 2] = 60;
                scenic[i + 3] = 255;
            }
        }
        assert_eq!(score_menu_backdrop(640, 360, &scenic), 2);
    }

    #[test]
    fn world_map_quadrants_stitch_in_north_west_south_west_north_east_south_east_order() {
        let tile = |r| (1, 1, vec![r, 0, 0, 255]);
        let (width, height, rgba) =
            stitch_map_quadrants(&[tile(1), tile(2), tile(3), tile(4)]).unwrap();
        assert_eq!((width, height), (2, 2));
        assert_eq!(
            rgba.chunks_exact(4).map(|pixel| pixel[0]).collect::<Vec<_>>(),
            [1, 3, 2, 4]
        );
        assert!(stitch_map_quadrants(&[tile(1), tile(2), tile(3), (2, 1, vec![4; 8])]).is_err());
    }
}
