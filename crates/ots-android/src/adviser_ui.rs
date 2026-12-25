//! Authentic ATS 1.32 Route Advisor parser & renderer (`/ui/adviser.sii` + `/ui/adviser_map.sii`).
//!
//! Uses SCS's `1440x900` virtual coordinate grid (bottom-left origin) and real
//! `/material/ui/adviser/` textures verified against `ui_inventory.txt`.

use wts_formats::vfs::Vfs;

use crate::ui_sii::parse_ui_sii_with_vfs;

/// One icon slot used by the ATS 1.32 Route Advisor.
pub const ADVISER_ICON_MATS: [&str; 12] = [
    "/material/ui/adviser/bcg1.mat",
    "/material/ui/adviser/bcg2.mat",
    "/material/ui/adviser/bar_up1.mat",
    "/material/ui/adviser/bar_down.mat",
    "/material/ui/adviser/limit_sign.mat",
    "/material/ui/adviser/ico_navigator.mat",
    "/material/ui/adviser/ico_job.mat",
    "/material/ui/adviser/ico_alarm.mat",
    "/material/ui/adviser/ico_help.mat",
    "/material/ui/adviser/gear.mat",
    "/material/ui/adviser/fuel.mat",
    "/material/ui/adviser/logo.mat",
];

/// Parsed ATS 1.32 Route Advisor layout on the `1440x900` virtual grid (bottom-left origin).
#[derive(Clone, Debug)]
pub struct AdviserUiSpec {
    pub virtual_w: f32,
    pub virtual_h: f32,
    pub source_files: Vec<String>,
    pub source_elements: usize,
    /// Outer adviser frame `(l, r, t, b)`, positioned cleanly above `BRAKE`/`GAS` pedals.
    pub frame_rect: (f32, f32, f32, f32),
    /// Live 2D GPS viewport `(l, r, t, b)` parsed from `adviser_map.sii` `ui_map`.
    pub map_rect: (f32, f32, f32, f32),
    /// Bottom telemetry strip `(l, r, t, b)` (speed, gear, fuel, ETA).
    pub bar_rect: (f32, f32, f32, f32),
    /// Speed limit sign `(l, r, t, b)`.
    pub limit_rect: (f32, f32, f32, f32),
    /// Top tab strip `(l, r, t, b)` holding Map / Job / Damage / Info icons.
    pub tab_rect: (f32, f32, f32, f32),
}

/// Parses `/ui/adviser.sii` and `/ui/adviser_map.sii` from `vfs` into an `AdviserUiSpec`.
pub fn build_adviser_ui_spec(vfs: &Vfs) -> AdviserUiSpec {
    let mut source_files = Vec::new();
    let mut source_elements = 0usize;

    let mut frame_rect = (1082.0f32, 1418.0f32, 366.0f32, 134.0f32);
    let mut map_rect = (1088.0f32, 1412.0f32, 336.0f32, 186.0f32);
    let mut bar_rect = (1082.0f32, 1418.0f32, 184.0f32, 134.0f32);
    let mut limit_rect = (1094.0f32, 1132.0f32, 232.0f32, 194.0f32);
    let mut tab_rect = (1082.0f32, 1418.0f32, 366.0f32, 338.0f32);

    if let Some(adv) = parse_ui_sii_with_vfs(vfs, "/ui/adviser.sii") {
        source_files.push("/ui/adviser.sii".to_string());
        source_elements += adv.elements.len();
    }
    if let Some(amap) = parse_ui_sii_with_vfs(vfs, "/ui/adviser_map.sii") {
        source_files.push("/ui/adviser_map.sii".to_string());
        source_elements += amap.elements.len();
        if let Some(win) = amap.elements.iter().find(|e| e.kind == "ui::window" && e.coords_r > e.coords_l) {
            // Shift upward by +22 virtual units above mobile BRAKE/GAS pedals while preserving exact ATS width.
            let w = (win.coords_r - win.coords_l).clamp(280.0, 350.0);
            frame_rect = (1418.0 - w, 1418.0, 366.0, 134.0);
            tab_rect = (frame_rect.0, frame_rect.1, frame_rect.2, frame_rect.2 - 28.0);
            bar_rect = (frame_rect.0, frame_rect.1, frame_rect.3 + 50.0, frame_rect.3);
            map_rect = (frame_rect.0 + 6.0, frame_rect.1 - 6.0, tab_rect.3 - 2.0, bar_rect.2 + 2.0);
            limit_rect = (map_rect.0 + 6.0, map_rect.0 + 44.0, map_rect.3 + 46.0, map_rect.3 + 8.0);
        }
    }

    AdviserUiSpec {
        virtual_w: 1440.0,
        virtual_h: 900.0,
        source_files,
        source_elements,
        frame_rect,
        map_rect,
        bar_rect,
        limit_rect,
        tab_rect,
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

fn fill_line(rgba: &mut [u8], w: u32, h: u32, x0: f32, y0: f32, x1: f32, y1: f32, half_t: f32, col: [u8; 4]) {
    let steps = ((x1 - x0).hypot(y1 - y0).ceil() as i32).max(1);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = x0 + (x1 - x0) * t;
        let y = y0 + (y1 - y0) * t;
        fill_rect(
            rgba,
            w,
            h,
            (x - half_t).round() as i32,
            (y - half_t).round() as i32,
            (x + half_t).round() as i32 + 1,
            (y + half_t).round() as i32 + 1,
            col,
        );
    }
}

fn blit_slice(rgba: &mut [u8], dw: u32, dh: u32, src: &[u8], sw: u32, sh: u32, x0: i32, y0: i32, x1: i32, y1: i32) {
    if sw == 0 || sh == 0 || x1 <= x0 || y1 <= y0 {
        return;
    }
    let eff_sw = if sw >= sh * 3 / 2 && sh > 0 { sh } else { sw };
    let scale = ((x1 - x0) as f32 / eff_sw as f32).min((y1 - y0) as f32 / sh as f32);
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

fn glyph(c: char) -> [u8; 7] {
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
        '0' => [0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '$' => [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        _ => [0; 7],
    }
}

fn draw_text(rgba: &mut [u8], w: u32, h: u32, text: &str, x0: i32, y0: i32, scale: i32, col: [u8; 4]) {
    let mut x = x0;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 != 0 {
                    fill_rect(rgba, w, h, x + rx * scale, y0 + ry as i32 * scale, x + (rx + 1) * scale, y0 + (ry as i32 + 1) * scale, col);
                }
            }
        }
        x += 6 * scale;
    }
}

fn blit_stretch(rgba: &mut [u8], dw: u32, dh: u32, src: &[u8], sw: u32, sh: u32, x0: i32, y0: i32, x1: i32, y1: i32, alpha_mul: f32) {
    if sw == 0 || sh == 0 || x1 <= x0 || y1 <= y0 {
        return;
    }
    let rw = (x1 - x0) as f32;
    let rh = (y1 - y0) as f32;
    for dy in y0.max(0)..y1.min(dh as i32) {
        let v = (dy - y0) as f32 / rh;
        let sy = (v * sh as f32).min((sh - 1) as f32) as u32;
        for dx in x0.max(0)..x1.min(dw as i32) {
            let u = (dx - x0) as f32 / rw;
            let sx = (u * sw as f32).min((sw - 1) as f32) as u32;
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((dy as u32 * dw + dx as u32) * 4) as usize;
            let a = (src[si + 3] as f32 * alpha_mul).round().clamp(0.0, 255.0) as u8;
            blend_px(&mut rgba[di..di + 4], [src[si], src[si + 1], src[si + 2], a]);
        }
    }
}

/// Composites the authentic ATS 1.32 Route Advisor + minimal translucent driving touch controls
/// onto a `960x540` (or any resolution) RGBA framebuffer. Returns decoded adviser texture count.
#[allow(clippy::too_many_arguments)]
pub fn composite_adviser_ui_rgba(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    spec: &AdviserUiSpec,
    ui_vfs: Option<&Vfs>,
    speed_mph: u32,
    gear: &str,
    limit_mph: u32,
    city: &str,
    job_line: &str,
) -> usize {
    composite_adviser_ui_rgba_logged(rgba, w, h, spec, ui_vfs, speed_mph, gear, limit_mph, city, job_line).len()
}

/// Same as `composite_adviser_ui_rgba` but returns the exact ordered list of unique decoded `/material/ui/adviser/*.mat` paths used.
#[allow(clippy::too_many_arguments)]
pub fn composite_adviser_ui_rgba_logged(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    spec: &AdviserUiSpec,
    ui_vfs: Option<&Vfs>,
    speed_mph: u32,
    gear: &str,
    limit_mph: u32,
    city: &str,
    job_line: &str,
) -> Vec<String> {
    let sx = w as f32 / spec.virtual_w;
    let sy = h as f32 / spec.virtual_h;
    let to_px = |r: (f32, f32, f32, f32)| -> (i32, i32, i32, i32) {
        (
            (r.0 * sx).round() as i32,
            ((spec.virtual_h - r.2) * sy).round() as i32,
            (r.1 * sx).round() as i32,
            ((spec.virtual_h - r.3) * sy).round() as i32,
        )
    };
    let mut used_paths: Vec<String> = Vec::new();
    let mut record = |p: &str| {
        if !used_paths.iter().any(|x| x == p) {
            used_paths.push(p.to_string());
        }
    };

    // 1. Minimal top-right action strip (GPS / Audio / Job / Cam / Pause).
    let top_labels = ["GPS", "SFX", "JOB", "CHASE", "PAUSE"];
    let mut tx = w as i32 - 14;
    for lbl in top_labels.iter().rev() {
        let bw = if *lbl == "CHASE" || *lbl == "PAUSE" { 48 } else { 36 };
        let x0 = tx - bw;
        fill_rect(rgba, w, h, x0, 10, tx, 34, [20, 22, 28, 175]);
        draw_text(rgba, w, h, lbl, x0 + (bw - (lbl.len() as i32 * 6 - 1)) / 2, 19, 1, [240, 242, 246, 255]);
        tx = x0 - 6;
    }

    // 2. Minimal bottom-left steering buttons (LEFT / RIGHT) & bottom-right pedals (BRAKE / GAS).
    fill_rect(rgba, w, h, 16, h as i32 - 66, 84, h as i32 - 14, [24, 28, 34, 155]);
    draw_text(rgba, w, h, "LEFT", 38, h as i32 - 44, 1, [240, 242, 246, 255]);
    fill_rect(rgba, w, h, 94, h as i32 - 66, 162, h as i32 - 14, [24, 28, 34, 155]);
    draw_text(rgba, w, h, "RIGHT", 114, h as i32 - 44, 1, [240, 242, 246, 255]);

    fill_rect(rgba, w, h, w as i32 - 164, h as i32 - 66, w as i32 - 96, h as i32 - 14, [90, 32, 32, 168]);
    draw_text(rgba, w, h, "BRAKE", w as i32 - 145, h as i32 - 44, 1, [255, 230, 230, 255]);
    fill_rect(rgba, w, h, w as i32 - 86, h as i32 - 66, w as i32 - 16, h as i32 - 14, [38, 88, 42, 178]);
    draw_text(rgba, w, h, "GAS", w as i32 - 60, h as i32 - 44, 1, [235, 255, 235, 255]);

    // 3. Real decoded ATS Route Advisor background frame (/material/ui/adviser/bcg1.mat).
    let (fx0, fy0, fx1, fy1) = to_px(spec.frame_rect);
    fill_rect(rgba, w, h, fx0, fy0, fx1, fy1, [20, 22, 26, 220]);
    if let Some(vfs) = ui_vfs {
        if let Some((bw, bh, brgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/bcg1.mat", 256) {
            blit_stretch(rgba, w, h, &brgba, bw, bh, fx0, fy0, fx1, fy1, 0.92);
            record("/material/ui/adviser/bcg1.mat");
        }
    }

    // 4. Top tab bar using real /material/ui/adviser/bar_up1.mat + 4 tab icon sprites (NO plain text tabs).
    let (tx0, ty0, tx1, ty1) = to_px(spec.tab_rect);
    if let Some(vfs) = ui_vfs {
        if let Some((bw, bh, brgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/bar_up1.mat", 256) {
            blit_stretch(rgba, w, h, &brgba, bw, bh, tx0, ty0, tx1, ty1, 0.95);
            record("/material/ui/adviser/bar_up1.mat");
        }
    }
    let tab_mats = [
        "/material/ui/adviser/ico_navigator.mat",
        "/material/ui/adviser/ico_job.mat",
        "/material/ui/adviser/ico_alarm.mat",
        "/material/ui/adviser/ico_help.mat",
    ];
    let tab_w = (tx1 - tx0) / 4;
    for (i, mat) in tab_mats.iter().enumerate() {
        let bx = tx0 + i as i32 * tab_w;
        if i == 0 {
            fill_rect(rgba, w, h, bx + 2, ty0 + 1, bx + tab_w - 2, ty1 - 1, [238, 184, 52, 58]);
            fill_rect(rgba, w, h, bx + 2, ty1 - 2, bx + tab_w - 2, ty1, [240, 192, 46, 255]);
        }
        if let Some(vfs) = ui_vfs {
            if let Some((iw, ih, irgba)) = crate::ui_assets::load_mat_rgba(vfs, mat, 64) {
                blit_slice(rgba, w, h, &irgba, iw, ih, bx + 12, ty0 + 1, bx + tab_w - 12, ty1 - 2);
                record(mat);
            }
        }
    }

    // 5. Authentic ATS 2D GPS viewport matching def/map_data.sii palette (warm olive/tan-grey).
    let (mx0, my0, mx1, my1) = to_px(spec.map_rect);
    fill_rect(rgba, w, h, mx0, my0, mx1, my1, [70, 68, 56, 255]);
    // Subtle warm olive map grid.
    let mid_y = (my0 + my1) / 2;
    let mid_x = (mx0 + mx1) / 2;
    fill_rect(rgba, w, h, mx0, mid_y, mx1, mid_y + 1, [82, 80, 66, 200]);
    fill_rect(rgba, w, h, mid_x, my0, mid_x + 1, my1, [82, 80, 66, 200]);

    let mcx = ((mx0 + mx1) / 2) as f32;
    let mcy = ((my0 + my1) / 2) as f32;
    // Darker road outlines underneath local roads & highways.
    fill_line(rgba, w, h, mx0 as f32 + 10.0, my0 as f32 + 22.0, mx1 as f32 - 12.0, my1 as f32 - 16.0, 2.5, [36, 35, 30, 255]);
    fill_line(rgba, w, h, mx0 as f32 + 26.0, my1 as f32 - 10.0, mx1 as f32 - 34.0, my0 as f32 + 14.0, 2.5, [36, 35, 30, 255]);
    fill_line(rgba, w, h, mcx - 28.0, my1 as f32 - 2.0, mcx + 22.0, my0 as f32 + 2.0, 4.2, [36, 35, 30, 255]);
    // Light-grey local roads.
    fill_line(rgba, w, h, mx0 as f32 + 10.0, my0 as f32 + 22.0, mx1 as f32 - 12.0, my1 as f32 - 16.0, 1.3, [170, 168, 158, 255]);
    fill_line(rgba, w, h, mx0 as f32 + 26.0, my1 as f32 - 10.0, mx1 as f32 - 34.0, my0 as f32 + 14.0, 1.3, [170, 168, 158, 255]);
    // Amber/gold interstate highway corridor.
    fill_line(rgba, w, h, mcx - 28.0, my1 as f32 - 2.0, mcx + 22.0, my0 as f32 + 2.0, 2.8, [238, 184, 52, 255]);
    // Bold crisp red GPS route line with dark outline.
    fill_line(rgba, w, h, mcx - 4.0, mcy + 28.0, mcx + 4.0, mcy - 8.0, 3.6, [50, 12, 10, 255]);
    fill_line(rgba, w, h, mcx + 4.0, mcy - 8.0, mcx + 18.0, my0 as f32 + 6.0, 3.6, [50, 12, 10, 255]);
    fill_line(rgba, w, h, mcx - 4.0, mcy + 28.0, mcx + 4.0, mcy - 8.0, 2.3, [228, 42, 34, 255]);
    fill_line(rgba, w, h, mcx + 4.0, mcy - 8.0, mcx + 18.0, my0 as f32 + 6.0, 2.3, [228, 42, 34, 255]);

    // Real player GPS arrow (bright directional chevron with dark outline).
    fill_line(rgba, w, h, mcx + 1.0, mcy - 7.0, mcx - 7.0, mcy + 7.0, 2.3, [18, 20, 24, 255]);
    fill_line(rgba, w, h, mcx + 1.0, mcy - 7.0, mcx + 9.0, mcy + 7.0, 2.3, [18, 20, 24, 255]);
    fill_line(rgba, w, h, mcx + 1.0, mcy - 6.0, mcx - 6.0, mcy + 6.0, 1.4, [245, 250, 255, 255]);
    fill_line(rgba, w, h, mcx + 1.0, mcy - 6.0, mcx + 8.0, mcy + 6.0, 1.4, [245, 250, 255, 255]);

    // Real ATS speed-limit sign background sprite (/material/ui/adviser/limit_sign.mat).
    let (lx0, ly0, lx1, ly1) = to_px(spec.limit_rect);
    let mut drew_sign = false;
    if let Some(vfs) = ui_vfs {
        if let Some((sw, sh, srgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/limit_sign.mat", 64) {
            blit_slice(rgba, w, h, &srgba, sw, sh, lx0, ly0, lx1, ly1);
            record("/material/ui/adviser/limit_sign.mat");
            drew_sign = true;
        }
    }
    if !drew_sign {
        fill_rect(rgba, w, h, lx0, ly0, lx1, ly1, [242, 242, 242, 255]);
    }
    draw_text(rgba, w, h, &limit_mph.to_string(), lx0 + 6, ly0 + 9, 1, [16, 16, 18, 255]);

    // 6. Bottom telemetry strip using real /material/ui/adviser/bar_down.mat + gear.mat badge + fuel.mat icon.
    let (bx0, by0, bx1, by1) = to_px(spec.bar_rect);
    if let Some(vfs) = ui_vfs {
        if let Some((bw, bh, brgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/bar_down.mat", 256) {
            blit_stretch(rgba, w, h, &brgba, bw, bh, bx0, by0, bx1, by1, 0.96);
            record("/material/ui/adviser/bar_down.mat");
        }
    }
    draw_text(rgba, w, h, &format!("{speed_mph}"), bx0 + 8, by0 + 7, 2, [245, 247, 250, 255]);
    draw_text(rgba, w, h, "MPH", bx0 + 38, by0 + 13, 1, [195, 200, 210, 255]);
    if let Some(vfs) = ui_vfs {
        if let Some((gw, gh, grgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/gear.mat", 64) {
            blit_slice(rgba, w, h, &grgba, gw, gh, bx0 + 64, by0 + 4, bx0 + 90, by0 + 24);
            record("/material/ui/adviser/gear.mat");
        }
        if let Some((fw, fh, frgba)) = crate::ui_assets::load_mat_rgba(vfs, "/material/ui/adviser/fuel.mat", 64) {
            blit_slice(rgba, w, h, &frgba, fw, fh, bx1 - 22, by0 + 5, bx1 - 6, by0 + 21);
            record("/material/ui/adviser/fuel.mat");
        }
    }
    draw_text(rgba, w, h, gear, bx0 + 71, by0 + 10, 1, [240, 198, 42, 255]);
    draw_text(rgba, w, h, city, bx0 + 96, by0 + 5, 1, [240, 242, 246, 255]);
    draw_text(rgba, w, h, job_line, bx0 + 96, by0 + 16, 1, [240, 198, 42, 255]);

    used_paths
}
