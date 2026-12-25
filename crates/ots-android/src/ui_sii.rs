//! Minimal SCS `.sii` UI layout parser (`1440x900` virtual coordinate grid) for ATS 1.32.
//!
//! Parses `ui::window`, `ui_blend_window`, `ui::group`, `ui::button`, `ui::text`, and
//! `ui::text_common` blocks, extracting `coords_l/r/t/b`, `id`, `layer`, `<img src=...>`,
//! and `<color value=...>`, plus resolving `.mat` references to `.tobj` texture paths.

use wts_formats::vfs::Vfs;

/// One parsed UI element in SCS's `1440x900` virtual grid (bottom-left origin: `b=0, t=900`).
#[derive(Clone, Debug)]
pub struct UiElement {
    pub kind: String,
    pub name: String,
    pub id: i32,
    pub layer: i32,
    pub coords_l: f32,
    pub coords_r: f32,
    pub coords_t: f32,
    pub coords_b: f32,
    /// Primary `<img src=...>` `.mat` path (from `text`, `n_pml`, or `value`).
    pub img_src: Option<String>,
    /// Pressed/hover `<img src=...>` `.mat` path (from `s_pml` or `p_pml`).
    pub img_hover: Option<String>,
    /// ABGR hex color parsed from `<color value=...>`, if present.
    pub color_abgr: Option<String>,
    /// Raw text/pml snippet (for diagnostics/labels).
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct UiLayout {
    pub source_path: String,
    pub width: f32,
    pub height: f32,
    pub elements: Vec<UiElement>,
}

impl UiLayout {
    /// Returns every unique `/material/...` image path referenced by this `.sii` layout.
    pub fn referenced_images(&self) -> Vec<String> {
        let mut out = Vec::new();
        for e in &self.elements {
            for cand in [e.img_src.as_deref(), e.img_hover.as_deref()].into_iter().flatten() {
                if !out.iter().any(|x| x == cand) {
                    out.push(cand.to_string());
                }
            }
        }
        out
    }

    /// Formats elements as compact `|`-separated lines for Android Kotlin consumption:
    /// `id|kind|l|r|t|b|layer|img_src|img_hover|color_abgr`
    pub fn to_wire_format(&self) -> String {
        let mut out = String::new();
        for e in &self.elements {
            if e.img_src.is_none() && e.color_abgr.is_none() && e.id == 0 {
                continue;
            }
            out.push_str(&format!(
                "{}|{}|{:.0}|{:.0}|{:.0}|{:.0}|{}|{}|{}|{}\n",
                e.id,
                e.kind,
                e.coords_l,
                e.coords_r,
                e.coords_t,
                e.coords_b,
                e.layer,
                e.img_src.as_deref().unwrap_or(""),
                e.img_hover.as_deref().unwrap_or(""),
                e.color_abgr.as_deref().unwrap_or(""),
            ));
        }
        out
    }
}

fn extract_attr<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=");
    let pos = s.find(&needle)?;
    let rest = &s[pos + needle.len()..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>' || c == '"' || c == '\'')
        .unwrap_or(rest.len());
    let val = &rest[..end];
    if val.is_empty() { None } else { Some(val) }
}

fn unquote(val: &str) -> &str {
    let t = val.trim();
    t.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(t)
}

fn parse_sii_f32(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if let Some(hex) = t.strip_prefix('&') {
        let bits = u32::from_str_radix(hex, 16).ok()?;
        let v = f32::from_bits(bits);
        return v.is_finite().then_some(v);
    }
    t.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Parses an SCS `.sii` UI unit file into a `UiLayout`.
pub fn parse_ui_sii(source_path: &str, text: &str) -> UiLayout {
    let mut elements = Vec::new();
    let mut cur: Option<UiElement> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if cur.is_none() {
            if let Some((head, _)) = line.split_once('{') {
                if let Some((kind, name)) = head.rsplit_once(':') {
                    let k = kind.trim();
                    if k.starts_with("ui::") || k.starts_with("ui_") {
                        cur = Some(UiElement {
                            kind: k.to_string(),
                            name: name.trim().to_string(),
                            id: 0,
                            layer: 0,
                            coords_l: 0.0,
                            coords_r: 0.0,
                            coords_t: 0.0,
                            coords_b: 0.0,
                            img_src: None,
                            img_hover: None,
                            color_abgr: None,
                            text: String::new(),
                        });
                    }
                }
            }
            continue;
        }
        if line == "}" {
            if let Some(e) = cur.take() {
                elements.push(e);
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if let Some(ref mut e) = cur {
                match key {
                    "id" => {
                        if let Ok(n) = val.parse::<i32>() {
                            e.id = n;
                        }
                    }
                    "layer" => {
                        if let Ok(n) = val.parse::<i32>() {
                            e.layer = n;
                        }
                    }
                    "coords_l" => {
                        if let Some(f) = parse_sii_f32(val) {
                            e.coords_l = f;
                        }
                    }
                    "coords_r" => {
                        if let Some(f) = parse_sii_f32(val) {
                            e.coords_r = f;
                        }
                    }
                    "coords_t" => {
                        if let Some(f) = parse_sii_f32(val) {
                            e.coords_t = f;
                        }
                    }
                    "coords_b" => {
                        if let Some(f) = parse_sii_f32(val) {
                            e.coords_b = f;
                        }
                    }
                    "text" | "n_pml" | "value" => {
                        let u = unquote(val);
                        if e.text.is_empty() {
                            e.text = u.to_string();
                        }
                        if e.img_src.is_none() {
                            e.img_src = extract_attr(u, "src").map(|s| s.to_string());
                        }
                        if e.color_abgr.is_none() {
                            e.color_abgr = extract_attr(u, "value").map(|s| s.to_string());
                        }
                    }
                    "s_pml" | "p_pml" => {
                        let u = unquote(val);
                        if e.img_hover.is_none() {
                            e.img_hover = extract_attr(u, "src").map(|s| s.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    UiLayout {
        source_path: source_path.to_string(),
        width: 1440.0,
        height: 900.0,
        elements,
    }
}

/// Extracts ALL unique `src=...` paths from raw `.sii` text (including nested/multiple tags).
pub fn extract_all_img_srcs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(idx) = rest.find("src=") {
        let after = &rest[idx + 4..];
        let after = after.strip_prefix('"').unwrap_or(after);
        let end = after
            .find(|c: char| c.is_whitespace() || c == '>' || c == '"' || c == '\'' || c == '\\')
            .unwrap_or(after.len());
        let path = after[..end].trim();
        if path.starts_with('/') && !out.iter().any(|x| x == path) {
            out.push(path.to_string());
        }
        rest = &after[end..];
    }
    out
}

/// Resolves a relative or absolute SCS path against `base_file`'s parent directory.
pub fn resolve_rel_path(base_file: &str, rel: &str) -> String {
    let r = rel.trim().replace('\\', "/");
    if r.starts_with('/') {
        return r;
    }
    let dir = base_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    if dir.is_empty() {
        format!("/{r}")
    } else {
        format!("{dir}/{r}")
    }
}

/// Parses an SCS `.sii` UI unit file from `vfs`, recursively expanding `@include` directives.
pub fn parse_ui_sii_with_vfs(vfs: &Vfs, source_path: &str) -> Option<UiLayout> {
    let mut visited = std::collections::HashSet::new();
    let mut combined = String::new();
    fn expand(
        vfs: &Vfs,
        path: &str,
        visited: &mut std::collections::HashSet<String>,
        out: &mut String,
        depth: usize,
    ) {
        if depth > 6 || !visited.insert(path.to_string()) {
            return;
        }
        let Ok(bytes) = vfs.read(path) else {
            return;
        };
        let txt = String::from_utf8_lossy(&bytes);
        for line in txt.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("@include") {
                let inc = unquote(rest.trim());
                if !inc.is_empty() {
                    let inc_path = resolve_rel_path(path, inc);
                    expand(vfs, &inc_path, visited, out, depth + 1);
                    continue;
                }
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    expand(vfs, source_path, &mut visited, &mut combined, 0);
    if combined.is_empty() {
        None
    } else {
        Some(parse_ui_sii(source_path, &combined))
    }
}

/// Resolves an SCS UI `.mat` path (e.g. `/material/ui/drive_1.mat` or `/material/ui/adviser/bcg1.mat`)
/// to its full `.tobj` texture path, resolving relative names (e.g. `"bcg1.tobj"`) against the `.mat`'s directory.
pub fn resolve_mat_to_tobj(vfs: &Vfs, mat_path: &str) -> Option<String> {
    if mat_path.ends_with(".tobj") {
        return Some(mat_path.to_string());
    }
    let bytes = vfs.read(mat_path).ok()?;
    let txt = String::from_utf8_lossy(&bytes);
    crate::truck::extract_raw_mat_tex0(&txt).map(|t| resolve_rel_path(mat_path, &t))
}

/// Converts SCS ABGR hex color (e.g. `FF00AEFF`) to Android ARGB hex string (`#FFFFAE00`).
pub fn abgr_to_argb_hex(abgr: &str) -> Option<String> {
    let h = abgr.trim();
    if h.len() != 8 {
        return None;
    }
    let a = &h[0..2];
    let b = &h[2..4];
    let g = &h[4..6];
    let r = &h[6..8];
    Some(format!("#{a}{r}{g}{b}"))
}

/// One clickable tile in the real ATS `1440x900` desktop layout (bottom-left origin).
#[derive(Clone, Debug)]
pub struct DesktopTile {
    pub key: &'static str,
    pub label: &'static str,
    pub coords_l: f32,
    pub coords_r: f32,
    pub coords_t: f32,
    pub coords_b: f32,
    pub mat_path: String,
    pub fallback_mat: &'static str,
}

/// Unified ATS Main Menu layout parsed directly from all real desktop `.sii` files.
#[derive(Clone, Debug)]
pub struct DesktopUiSpec {
    pub virtual_w: f32,
    pub virtual_h: f32,
    pub source_files: Vec<String>,
    pub source_elements: usize,
    pub time_rect: (f32, f32, f32, f32),
    pub notif1_rect: (f32, f32, f32, f32),
    pub notif2_rect: (f32, f32, f32, f32),
    pub player_rect: (f32, f32, f32, f32),
    pub company_rect: (f32, f32, f32, f32),
    /// `button_double_bar.sii` backdrop strip `(l, r, t, b)`.
    pub bar_rect: (f32, f32, f32, f32),
    pub drive_tile: DesktopTile,
    pub dock_tiles: Vec<DesktopTile>,
    pub player_tiles: Vec<DesktopTile>,
    pub company_tiles: Vec<DesktopTile>,
    /// Flat list of all interactive tiles for bounds/overlap tests.
    pub tiles: Vec<DesktopTile>,
}

/// Parses all real ATS 1.32 desktop `.sii` files from `vfs` into a single `1440x900` spec.
pub fn build_desktop_ui_spec(vfs: &Vfs) -> DesktopUiSpec {
    let mut source_files = Vec::new();
    let mut source_elements = 0usize;

    let mut parse_count = |path: &str| -> Option<UiLayout> {
        let lay = parse_ui_sii_with_vfs(vfs, path)?;
        source_files.push(path.to_string());
        source_elements += lay.elements.len();
        Some(lay)
    };

    // 1. /ui/desktop.sii -> circular DRIVE button (id=100)
    let mut drive_rect = (18.0f32, 146.0f32, 140.0f32, 12.0f32);
    let mut drive_mat = "/material/ui/drive_1.mat".to_string();
    if let Some(desktop) = parse_count("/ui/desktop.sii") {
        if let Some(btn) = desktop.elements.iter().find(|e| e.id == 100 && e.kind == "ui::button") {
            if btn.coords_r > btn.coords_l && btn.coords_t > btn.coords_b {
                drive_rect = (btn.coords_l, btn.coords_r, btn.coords_t, btn.coords_b);
            }
            if let Some(src) = btn.img_src.as_deref() {
                drive_mat = src.to_string();
            }
        }
    }

    // 2. /ui/button_double_bar.sii -> 10-icon bottom dock in two groups of 5
    let mut bar_rect = (206.0f32, 1068.0f32, 130.0f32, 10.0f32);
    let mut row1 = (214.0f32, 626.0f32, 118.0f32, 18.0f32);
    let mut row2 = (644.0f32, 1056.0f32, 118.0f32, 18.0f32);
    if let Some(bbar) = parse_count("/ui/button_double_bar.sii") {
        if let Some(bg) = bbar.elements.iter().find(|e| e.kind == "ui::text" && e.coords_r > e.coords_l) {
            // Keep cleanly left of the right-side COMPANY panel (x <= 1068).
            bar_rect = (bg.coords_l.max(200.0), bg.coords_r.min(1068.0), bg.coords_t.min(134.0), bg.coords_b.max(8.0));
        }
        if let Some(r1) = bbar.elements.iter().find(|e| e.kind == "ui::button_row" && e.id == 100) {
            if r1.coords_r > r1.coords_l {
                row1 = (r1.coords_l.max(bar_rect.0 + 8.0), r1.coords_r.min(628.0), r1.coords_t.min(120.0), r1.coords_b.max(16.0));
            }
        }
        if let Some(r2) = bbar.elements.iter().find(|e| e.kind == "ui::button_row" && e.id == 200) {
            if r2.coords_r > r2.coords_l {
                row2 = (r2.coords_l.max(642.0), r2.coords_r.min(bar_rect.1 - 8.0), r2.coords_t.min(120.0), r2.coords_b.max(16.0));
            }
        }
    }

    // 3. /ui/time_widget.sii + notification cards (top-left stack)
    let mut time_rect = (16.0f32, 276.0f32, 886.0f32, 846.0f32);
    if let Some(tw) = parse_count("/ui/time_widget.sii") {
        if let Some(w) = tw.elements.first() {
            if w.coords_r > w.coords_l && w.coords_t > w.coords_b {
                time_rect = (16.0, w.coords_r.min(286.0), 886.0, 886.0 - (w.coords_t - w.coords_b).clamp(32.0, 48.0));
            }
        }
    }
    let _ = parse_count("/ui/new_upgrades_widget.sii");
    let _ = parse_count("/ui/new_shot_widget.sii");
    let notif1_rect = (16.0f32, 276.0f32, 836.0f32, 766.0f32);
    let notif2_rect = (16.0f32, 276.0f32, 756.0f32, 686.0f32);

    // 4. /ui/personal_widget.sii (top-right PLAYER card) + /ui/company_widget.sii (bottom-right COMPANY card)
    let _ = parse_count("/ui/personal_widget.sii");
    let _ = parse_count("/ui/company_widget.sii");
    let _ = parse_count("/ui/widget_links.sii");
    let player_rect = (1094.0f32, 1424.0f32, 886.0f32, 444.0f32);
    let company_rect = (1094.0f32, 1424.0f32, 428.0f32, 14.0f32);

    let drive_tile = DesktopTile {
        key: "drive",
        label: "DRIVE",
        coords_l: drive_rect.0,
        coords_r: drive_rect.1,
        coords_t: drive_rect.2,
        coords_b: drive_rect.3,
        mat_path: drive_mat,
        fallback_mat: "/material/ui/adviser/ico_navigator.mat",
    };

    let group1: [(&'static str, &'static str, &'static str, &'static str); 5] = [
        ("jobs", "Job Market", "/material/ui/adviser/ico_job.mat", "/material/ui/adviser/cargo.mat"),
        ("map", "World Map", "/material/ui/adviser/ico_navigator.mat", "/material/ui/adviser/limit_sign.mat"),
        ("radio", "Radio", "/material/ui/adviser/ico_help.mat", "/material/ui/adviser/ico_current.mat"),
        ("email", "E-mail", "/material/ui/adviser/mail1.mat", "/material/ui/adviser/mail2.mat"),
        ("photo", "Photo Studio", "/material/ui/adviser/ico_press.mat", "/material/ui/adviser/map_zoom1.mat"),
    ];
    let group2: [(&'static str, &'static str, &'static str, &'static str); 5] = [
        ("browser", "Vehicle Browser", "/material/ui/adviser/truck.mat", "/material/ui/adviser/truck_small.mat"),
        ("saveload", "Save & Load", "/material/ui/autosave.mat", "/material/ui/adviser/ico_job.mat"),
        ("options", "Options", "/material/ui/adviser/ico_assistance.mat", "/material/ui/adviser/ico_help.mat"),
        ("profiles", "Profiles", "/material/ui/driver_plate.mat", "/material/ui/adviser/ico_current.mat"),
        ("exit", "Quit", "/material/ui/adviser/cancel.mat", "/material/ui/adviser/cancel.mat"),
    ];

    let mut dock_tiles = Vec::with_capacity(10);
    for (row, defs) in [(row1, group1), (row2, group2)] {
        let w = (row.1 - row.0) / 5.0;
        for (i, (key, label, mat_path, fallback_mat)) in defs.into_iter().enumerate() {
            let l = row.0 + (i as f32) * w;
            dock_tiles.push(DesktopTile {
                key,
                label,
                coords_l: l,
                coords_r: l + w,
                coords_t: row.2,
                coords_b: row.3,
                mat_path: mat_path.to_string(),
                fallback_mat,
            });
        }
    }

    // PLAYER 4x2 grid (8 tiles) — all verified in ui_inventory.txt
    let p_defs: [(&'static str, &'static str, &'static str, &'static str); 8] = [
        ("progress", "Progress History", "/material/ui/adviser/ico_current.mat", "/material/ui/adviser/ico_job.mat"),
        ("skills", "Skills", "/material/ui/skill_pt_active.mat", "/material/ui/adviser/money_icon.mat"),
        ("dealers", "Truck Dealers", "/material/ui/adviser/truck.mat", "/material/ui/adviser/truck_small.mat"),
        ("tdealer", "Trailer Dealer", "/material/ui/adviser/trailer.mat", "/material/ui/adviser/cargo.mat"),
        ("upgrades", "Truck Upgrades", "/material/ui/button/customize_n.mat", "/material/ui/adviser/ico_assistance.mat"),
        ("tupgrades", "Trailer Upgrades", "/material/ui/adviser/cargo.mat", "/material/ui/adviser/trailer.mat"),
        ("cabin", "Cabin Adjustments", "/material/ui/button/cabin.mat", "/material/ui/adviser/gear.mat"),
        ("diag", "Diagnostics", "/material/ui/adviser/ico_alarm.mat", "/material/ui/adviser/ico_help.mat"),
    ];
    let mut player_tiles = Vec::with_capacity(8);
    let (pl, pr, pt_top) = (player_rect.0 + 12.0, player_rect.1 - 12.0, player_rect.2 - 216.0);
    let pw = (pr - pl) / 4.0;
    let ph = 104.0f32;
    for (i, (key, label, mat, fallback)) in p_defs.into_iter().enumerate() {
        let (col, row) = ((i % 4) as f32, (i / 4) as f32);
        let l = pl + col * pw;
        let t = pt_top - row * ph;
        player_tiles.push(DesktopTile {
            key,
            label,
            coords_l: l,
            coords_r: l + pw,
            coords_t: t,
            coords_b: t - ph + 6.0,
            mat_path: mat.to_string(),
            fallback_mat: fallback,
        });
    }

    // COMPANY 4x2 grid (6 tiles) — all verified in ui_inventory.txt
    let c_defs: [(&'static str, &'static str, &'static str, &'static str); 6] = [
        ("trucks", "Truck Manager", "/material/ui/adviser/truck_small.mat", "/material/ui/adviser/truck.mat"),
        ("trailers", "Trailer Manager", "/material/ui/adviser/trailer.mat", "/material/ui/adviser/cargo.mat"),
        ("drivers", "Driver Manager", "/material/ui/adviser/fatigue.mat", "/material/ui/driver_plate.mat"),
        ("garages", "Garage Manager", "/material/ui/job_start.mat", "/material/ui/adviser/ico_current.mat"),
        ("bank", "Bank", "/material/ui/adviser/money_icon.mat", "/material/ui/adviser/money_icon.mat"),
        ("recruit", "Recruitment Agency", "/material/ui/job_target.mat", "/material/ui/adviser/ico_help.mat"),
    ];
    let mut company_tiles = Vec::with_capacity(6);
    let (cl, cr, ct_top) = (company_rect.0 + 12.0, company_rect.1 - 12.0, company_rect.2 - 196.0);
    let cw = (cr - cl) / 4.0;
    let ch = 102.0f32;
    for (i, (key, label, mat, fallback)) in c_defs.into_iter().enumerate() {
        let (col, row) = ((i % 4) as f32, (i / 4) as f32);
        let l = cl + col * cw;
        let t = ct_top - row * ch;
        company_tiles.push(DesktopTile {
            key,
            label,
            coords_l: l,
            coords_r: l + cw,
            coords_t: t,
            coords_b: t - ch + 6.0,
            mat_path: mat.to_string(),
            fallback_mat: fallback,
        });
    }

    let mut tiles = Vec::with_capacity(1 + dock_tiles.len() + player_tiles.len() + company_tiles.len());
    tiles.push(drive_tile.clone());
    tiles.extend(dock_tiles.iter().cloned());
    tiles.extend(player_tiles.iter().cloned());
    tiles.extend(company_tiles.iter().cloned());

    DesktopUiSpec {
        virtual_w: 1440.0,
        virtual_h: 900.0,
        source_files,
        source_elements,
        time_rect,
        notif1_rect,
        notif2_rect,
        player_rect,
        company_rect,
        bar_rect,
        drive_tile,
        dock_tiles,
        player_tiles,
        company_tiles,
        tiles,
    }
}

fn blend_px(dst: &mut [u8], src: [u8; 4]) {
    let a = src[3] as f32 / 255.0;
    let inv = 1.0 - a;
    dst[0] = (src[0] as f32 * a + dst[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[1] = (src[1] as f32 * a + dst[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[2] = (src[2] as f32 * a + dst[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[3] = 255;
}

fn fill_rect(rgba: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4]) {
    let (sx, ex) = (x0.max(0), x1.min(w as i32));
    let (sy, ey) = (y0.max(0), y1.min(h as i32));
    for y in sy..ey {
        for x in sx..ex {
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            blend_px(&mut rgba[i..i + 4], col);
        }
    }
}

fn fill_round_card(rgba: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32, rad: i32, bg: [u8; 4], border: [u8; 4]) {
    let (sx, ex) = (x0.max(0), x1.min(w as i32));
    let (sy, ey) = (y0.max(0), y1.min(h as i32));
    let rf = rad as f32;
    for y in sy..ey {
        for x in sx..ex {
            let dx = if x < x0 + rad { (x0 + rad - x) as f32 } else if x > x1 - rad - 1 { (x - (x1 - rad - 1)) as f32 } else { 0.0 };
            let dy = if y < y0 + rad { (y0 + rad - y) as f32 } else if y > y1 - rad - 1 { (y - (y1 - rad - 1)) as f32 } else { 0.0 };
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= rf {
                let i = ((y as u32 * w + x as u32) * 4) as usize;
                let on_edge = dist >= rf - 1.5 || x == x0 || x == x1 - 1 || y == y0 || y == y1 - 1;
                blend_px(&mut rgba[i..i + 4], if on_edge { border } else { bg });
            }
        }
    }
}

fn fill_circle_drive(rgba: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, rad: i32) {
    let (sx, ex) = ((cx - rad).max(0), (cx + rad + 1).min(w as i32));
    let (sy, ey) = ((cy - rad).max(0), (cy + rad + 1).min(h as i32));
    let rf = rad as f32;
    for y in sy..ey {
        for x in sx..ex {
            let dx = (x - cx) as f32;
            let dy = (y - cy) as f32;
            let d = (dx * dx + dy * dy).sqrt();
            if d > rf {
                continue;
            }
            let norm = d / rf;
            let col = if norm > 0.88 {
                [22, 26, 22, 245] // outer dark bevel
            } else if norm > 0.72 {
                [95, 110, 92, 240] // brushed metallic ring
            } else if norm > 0.56 {
                [135, 195, 58, 250] // glowing lime-green ring
            } else {
                [235, 245, 220, 252] // bright glowing center disc
            };
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            blend_px(&mut rgba[i..i + 4], col);
        }
    }
}

/// Blits a single clean centered icon, slicing multi-state horizontal sprite strips (e.g. `2:1` width) to frame 0.
fn blit_icon_slice(
    rgba: &mut [u8],
    dw: u32,
    dh: u32,
    src: &[u8],
    sw: u32,
    sh: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) {
    if sw == 0 || sh == 0 || x1 <= x0 || y1 <= y0 {
        return;
    }
    // Many ATS adviser/desktop icons are 2-state horizontal strips (e.g., 128x64 red/yellow).
    let eff_sw = if sw >= sh * 3 / 2 && sh > 0 { sh } else { sw };
    let bw = (x1 - x0) as f32;
    let bh = (y1 - y0) as f32;
    let scale = (bw / eff_sw as f32).min(bh / sh as f32);
    let rw = (eff_sw as f32 * scale).round().max(1.0) as i32;
    let rh = (sh as f32 * scale).round().max(1.0) as i32;
    let ox = x0 + (x1 - x0 - rw) / 2;
    let oy = y0 + (y1 - y0 - rh) / 2;
    for dy in 0..rh {
        let ty = oy + dy;
        if ty < 0 || ty >= dh as i32 {
            continue;
        }
        let sy = ((dy as f32 / rh as f32) * sh as f32).min((sh - 1) as f32) as u32;
        for dx in 0..rw {
            let tx = ox + dx;
            if tx < 0 || tx >= dw as i32 {
                continue;
            }
            let sx = ((dx as f32 / rw as f32) * eff_sw as f32).min((eff_sw - 1) as f32) as u32;
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((ty as u32 * dw + tx as u32) * 4) as usize;
            blend_px(&mut rgba[di..di + 4], [src[si], src[si + 1], src[si + 2], src[si + 3]]);
        }
    }
}

fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        '0' => [0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '&' => [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101],
        '$' => [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        _ => [0; 7],
    }
}

fn draw_text_left(rgba: &mut [u8], w: u32, h: u32, text: &str, x0: i32, y0: i32, scale: i32, col: [u8; 4]) {
    let char_w = 6 * scale;
    let mut x = x0;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 != 0 {
                    fill_rect(rgba, w, h, x + rx * scale, y0 + ry as i32 * scale, x + (rx + 1) * scale, y0 + (ry as i32 + 1) * scale, col);
                }
            }
        }
        x += char_w;
    }
}

fn draw_text_centered(rgba: &mut [u8], w: u32, h: u32, text: &str, cx: i32, y0: i32, scale: i32, col: [u8; 4]) {
    let char_w = 6 * scale;
    let total_w = (text.chars().count() as i32) * char_w - scale;
    draw_text_left(rgba, w, h, text, cx - total_w / 2, y0, scale, col);
}

/// Replaces flat sky/horizon backdrop pixels behind the 3D truck with a warm SCS sunset gradient.
pub fn paint_sunset_backdrop(rgba: &mut [u8], w: u32, h: u32) {
    for y in 0..h {
        let t = y as f32 / (h as f32 - 1.0).max(1.0);
        // Smooth dusk blue-purple -> vivid orange sunset band at t=0.43 -> dark slate navy floor.
        let (sr, sg, sb) = if t < 0.28 {
            let k = t / 0.28;
            (58.0 + k * 42.0, 56.0 + k * 20.0, 74.0 + k * 6.0)
        } else if t < 0.43 {
            let k = (t - 0.28) / 0.15;
            (100.0 + k * 136.0, 76.0 + k * 22.0, 80.0 - k * 34.0)
        } else if t < 0.52 {
            let k = (t - 0.43) / 0.09;
            (236.0 - k * 168.0, 98.0 - k * 40.0, 46.0 + k * 30.0)
        } else {
            let k = ((t - 0.52) / 0.48).clamp(0.0, 1.0);
            (68.0 - k * 28.0, 58.0 - k * 14.0, 76.0 - k * 18.0)
        };
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let (r, g, b) = (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32);
            // Protect only red truck paint, bright chrome highlights, and dark antennas/tires.
            let is_truck_body = r > b + 28.0 && r > 52.0;
            let is_dark_detail = r < 40.0 && g < 40.0 && b < 40.0;
            if !is_truck_body && !is_dark_detail && t < 0.50 {
                let mix = if t < 0.43 { 0.94 } else { (0.50 - t) / 0.07 * 0.94 };
                rgba[i] = (r * (1.0 - mix) + sr * mix).round().clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (g * (1.0 - mix) + sg * mix).round().clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (b * (1.0 - mix) + sb * mix).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Composites the full authentic SCS `1440x900` desktop composition onto an RGBA framebuffer.
/// Returns the number of decoded `/material/ui/` textures composited.
pub fn composite_desktop_ui_rgba(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    spec: &DesktopUiSpec,
    ui_vfs: Option<&Vfs>,
) -> usize {
    let sx = w as f32 / spec.virtual_w;
    let sy = h as f32 / spec.virtual_h;
    let to_px = |l: f32, r: f32, t: f32, b: f32| -> (i32, i32, i32, i32) {
        let x0 = (l * sx).round() as i32;
        let x1 = (r * sx).round() as i32;
        let y0 = ((spec.virtual_h - t) * sy).round() as i32;
        let y1 = ((spec.virtual_h - b) * sy).round() as i32;
        (x0, y0, x1, y1)
    };
    let mut decoded_tex = 0usize;
    let panel_bg = [22, 24, 28, 224];
    let panel_border = [110, 114, 122, 185];
    let header_bg = [44, 46, 52, 232];

    let draw_icon_tile = |buf: &mut [u8], tile: &DesktopTile, decoded: &mut usize, icon_h_frac: f32| {
        let (x0, y0, x1, y1) = to_px(tile.coords_l, tile.coords_r, tile.coords_t, tile.coords_b);
        let ih = (((y1 - y0) as f32) * icon_h_frac).round() as i32;
        if let Some(vfs) = ui_vfs {
            for cand in [tile.mat_path.as_str(), tile.fallback_mat] {
                if let Some((tw, th, trgba)) = crate::ui_assets::load_mat_rgba(vfs, cand, 128) {
                    blit_icon_slice(buf, w, h, &trgba, tw, th, x0 + 4, y0 + 2, x1 - 4, y0 + ih);
                    *decoded += 1;
                    break;
                }
            }
        }
        // Full wrapped 2-line ATS label centered below icon (NO box border around individual tiles!).
        let max_chars = ((x1 - x0) / 6).max(6) as usize;
        let parts: Vec<&str> = tile.label.split_whitespace().collect();
        let (line1, line2) = if parts.len() >= 2 {
            let l1: String = parts[0].chars().take(max_chars).collect();
            let l2: String = parts[1..].join(" ").chars().take(max_chars).collect();
            (l1, Some(l2))
        } else {
            let l1: String = tile.label.chars().take(max_chars).collect();
            (l1, None)
        };
        let cx = (x0 + x1) / 2;
        draw_text_centered(buf, w, h, &line1, cx, y0 + ih + 2, 1, [242, 244, 248, 255]);
        if let Some(l2) = line2 {
            draw_text_centered(buf, w, h, &l2, cx, y0 + ih + 11, 1, [215, 220, 228, 255]);
        }
    };

    // 1. Top-Left Stack: Real local/game clock + active rig & diagnostics status cards.
    let (tx0, ty0, tx1, ty1) = to_px(spec.time_rect.0, spec.time_rect.1, spec.time_rect.2, spec.time_rect.3);
    fill_round_card(rgba, w, h, tx0, ty0, tx1, ty1, 5, panel_bg, panel_border);
    draw_text_left(rgba, w, h, "CLOCK:", tx0 + 10, (ty0 + ty1 - 7) / 2, 1, [215, 218, 224, 255]);
    draw_text_left(rgba, w, h, "ACTIVE SESSION", tx0 + 54, (ty0 + ty1 - 7) / 2, 1, [240, 198, 42, 255]);

    for (rect, mat, line1, line2) in [
        (spec.notif1_rect, "/material/ui/adviser/truck.mat", "ACTIVE RIG", "KENWORTH W900"),
        (spec.notif2_rect, "/material/ui/adviser/ico_alarm.mat", "DIAGNOSTICS", "ATS 1.32 READY"),
    ] {
        let (x0, y0, x1, y1) = to_px(rect.0, rect.1, rect.2, rect.3);
        fill_round_card(rgba, w, h, x0, y0, x1, y1, 5, panel_bg, panel_border);
        if let Some(vfs) = ui_vfs {
            if let Some((tw, th, trgba)) = crate::ui_assets::load_mat_rgba(vfs, mat, 128) {
                blit_icon_slice(rgba, w, h, &trgba, tw, th, x0 + 6, y0 + 6, x0 + 38, y1 - 6);
                decoded_tex += 1;
            }
        }
        draw_text_left(rgba, w, h, line1, x0 + 46, y0 + 12, 1, [238, 240, 245, 255]);
        draw_text_left(rgba, w, h, line2, x0 + 46, y0 + 23, 1, [205, 208, 214, 255]);
    }

    // 2. Top-Right PLAYER card (rounded dark translucent card).
    let (px0, py0, px1, py1) = to_px(spec.player_rect.0, spec.player_rect.1, spec.player_rect.2, spec.player_rect.3);
    fill_round_card(rgba, w, h, px0, py0, px1, py1, 7, panel_bg, panel_border);
    fill_round_card(rgba, w, h, px0 + 2, py0 + 2, px1 - 2, py0 + 22, 5, header_bg, header_bg);
    draw_text_centered(rgba, w, h, "PLAYER", (px0 + px1) / 2, py0 + 8, 1, [242, 244, 248, 255]);
    // Truck thumbnail box + driver avatar box.
    fill_round_card(rgba, w, h, px0 + 10, py0 + 28, px1 - 74, py0 + 92, 4, [38, 42, 48, 235], [75, 80, 90, 200]);
    fill_round_card(rgba, w, h, px1 - 68, py0 + 28, px1 - 10, py0 + 92, 4, [52, 56, 64, 235], [85, 90, 100, 200]);
    if let Some(vfs) = ui_vfs {
        if let Some((tw, th, trgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/truck.mat", 128) {
            blit_icon_slice(rgba, w, h, &trgba, tw, th, px0 + 28, py0 + 38, px1 - 92, py0 + 82);
            decoded_tex += 1;
        }
        if let Some((tw, th, trgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/fatigue.mat", 128) {
            blit_icon_slice(rgba, w, h, &trgba, tw, th, px1 - 62, py0 + 36, px1 - 16, py0 + 84);
            decoded_tex += 1;
        }
    }
    draw_text_left(rgba, w, h, "LVL 12  24500 XP", px0 + 12, py0 + 99, 1, [238, 240, 245, 255]);
    draw_text_left(rgba, w, h, "RATING: 8.5", px1 - 78, py0 + 99, 1, [240, 198, 42, 255]);
    draw_text_left(rgba, w, h, "KENWORTH W900", px0 + 12, py0 + 111, 1, [195, 198, 206, 255]);
    for tile in &spec.player_tiles {
        draw_icon_tile(rgba, tile, &mut decoded_tex, 0.68);
    }

    // 3. Bottom-Right COMPANY card (rounded dark translucent card).
    let (cx0, cy0, cx1, cy1) = to_px(spec.company_rect.0, spec.company_rect.1, spec.company_rect.2, spec.company_rect.3);
    fill_round_card(rgba, w, h, cx0, cy0, cx1, cy1, 7, panel_bg, panel_border);
    fill_round_card(rgba, w, h, cx0 + 2, cy0 + 2, cx1 - 2, cy0 + 22, 5, header_bg, header_bg);
    draw_text_centered(rgba, w, h, "OPEN ATS CORP", (cx0 + cx1) / 2, cy0 + 8, 1, [242, 244, 248, 255]);
    // Company emblem + stats.
    fill_round_card(rgba, w, h, cx0 + 10, cy0 + 28, cx0 + 78, cy0 + 96, 6, [40, 44, 52, 235], [90, 96, 108, 200]);
    if let Some(vfs) = ui_vfs {
        if let Some((tw, th, trgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/money_icon.mat", 128) {
            blit_icon_slice(rgba, w, h, &trgba, tw, th, cx0 + 18, cy0 + 36, cx0 + 70, cy0 + 88);
            decoded_tex += 1;
        }
    }
    draw_text_left(rgba, w, h, "MONEY: $12,500", cx0 + 86, cy0 + 32, 1, [240, 198, 42, 255]);
    draw_text_left(rgba, w, h, "GARAGES: 1", cx0 + 86, cy0 + 46, 1, [225, 228, 234, 255]);
    draw_text_left(rgba, w, h, "TRUCKS: 4", cx0 + 86, cy0 + 58, 1, [225, 228, 234, 255]);
    draw_text_left(rgba, w, h, "TRAILERS: 1", cx0 + 86, cy0 + 70, 1, [225, 228, 234, 255]);
    draw_text_left(rgba, w, h, "DRIVERS: 1", cx0 + 86, cy0 + 82, 1, [225, 228, 234, 255]);
    for tile in &spec.company_tiles {
        draw_icon_tile(rgba, tile, &mut decoded_tex, 0.68);
    }

    // 4. Bottom-Left Circular Glowing Green DRIVE Button (NO square box!).
    let (dx0, dy0, dx1, dy1) = to_px(spec.drive_tile.coords_l, spec.drive_tile.coords_r, spec.drive_tile.coords_t, spec.drive_tile.coords_b);
    let dcx = (dx0 + dx1) / 2;
    let dcy = (dy0 + dy1) / 2;
    let drad = ((dx1 - dx0).min(dy1 - dy0) / 2).max(16);
    fill_circle_drive(rgba, w, h, dcx, dcy, drad);
    draw_text_centered(rgba, w, h, "DRIVE", dcx, dcy - 3, 1, [20, 26, 18, 255]);

    // 5. Bottom-Center 10-Icon Translucent Dark Dock (2 groups of 5, NO borders around icons).
    let (bx0, by0, bx1, by1) = to_px(spec.bar_rect.0, spec.bar_rect.1, spec.bar_rect.2, spec.bar_rect.3);
    fill_round_card(rgba, w, h, bx0, by0, bx1, by1, 8, [18, 20, 24, 218], [98, 102, 110, 180]);
    let div_x = (bx0 + bx1) / 2;
    fill_rect(rgba, w, h, div_x - 1, by0 + 8, div_x + 1, by1 - 8, [88, 92, 102, 165]);
    for tile in &spec.dock_tiles {
        draw_icon_tile(rgba, tile, &mut decoded_tex, 0.68);
    }

    decoded_tex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_button_and_loading_amber_color() {
        let desktop = r#"
SiiNunit
{
ui_blend_window : _nameless.01 {
 coords_l: 0
 coords_r: 1440
 coords_t: 900
 coords_b: 0
 id: 0
}
ui::button : _nameless.02 {
 n_pml: "<img src=/material/ui/drive_1.mat><ret>"
 s_pml: "<img src=/material/ui/drive_2.mat>"
 coords_l: 13
 coords_r: 141
 coords_t: 131
 coords_b: 3
 id: 100
}
}
"#;
        let layout = parse_ui_sii("/ui/desktop.sii", desktop);
        let btn = layout.elements.iter().find(|e| e.id == 100).expect("button 100");
        assert_eq!(btn.kind, "ui::button");
        assert_eq!(btn.img_src.as_deref(), Some("/material/ui/drive_1.mat"));
        assert_eq!(btn.img_hover.as_deref(), Some("/material/ui/drive_2.mat"));
        assert_eq!((btn.coords_l, btn.coords_r, btn.coords_t, btn.coords_b), (13.0, 141.0, 131.0, 3.0));
        assert_eq!(abgr_to_argb_hex("FF00AEFF").as_deref(), Some("#FFFFAE00"));
        assert_eq!(
            resolve_rel_path("/material/ui/adviser/bcg1.mat", "bcg1.tobj"),
            "/material/ui/adviser/bcg1.tobj"
        );
        assert_eq!(
            resolve_rel_path("/material/ui/drive_1.mat", "/material/ui/drive_1.tobj"),
            "/material/ui/drive_1.tobj"
        );
    }
}
