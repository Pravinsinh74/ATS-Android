//! Live CPU-rasterized in-cab LCD cluster and GPS infotainment textures for `ots-android`.
//!
//! Replaces SCS's red `DASH-BOARD` placeholder textures (`dashboard.tobj` / `gps.tobj`) on the
//! Kenworth T680 (and other ATS 1.32 trucks) with crisp, Mali-safe RGBA8 textures updated at
//! ~10 Hz via `Renderer::replace_texture` so Vulkan never stalls.

use std::sync::Arc;

use wts_cook::CookedTexture;
use wts_cook::blob::path_hash;
use wts_formats::texture::Format;

use crate::truck::RoadSeg;

pub const DASH_W: usize = 256;
pub const DASH_H: usize = 128;
pub const GPS_W: usize = 256;
pub const GPS_H: usize = 256;

/// Minimum seconds between live texture uploads (~10 Hz to stay zero-stall on Mali Vulkan).
pub const UPDATE_INTERVAL_SECS: f64 = 0.10;

/// Stable bindless texture keys for `Renderer::replace_texture`.
pub fn dash_screen_key() -> u64 {
    path_hash("/ots/android/truck/dash-screen")
}

pub fn gps_screen_key() -> u64 {
    path_hash("/ots/android/truck/gps-screen")
}

/// UV orientation detected from the interior screen mesh piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenOrientation {
    pub flip_u: bool,
    pub flip_v: bool,
}

impl Default for ScreenOrientation {
    fn default() -> Self {
        // SCS screen meshes map v=0 to the bottom edge and v=1 to the top edge by default.
        Self {
            flip_u: false,
            flip_v: true,
        }
    }
}

/// Infers whether a screen mesh piece maps U left-to-right and V bottom-to-top or top-to-bottom.
pub fn detect_screen_orientation(positions: &[[f32; 3]], uvs: &[[f32; 2]]) -> ScreenOrientation {
    if positions.len() < 3 || positions.len() != uvs.len() {
        return ScreenOrientation::default();
    }
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    for p in positions {
        sum_x += f64::from(p[0]);
        sum_y += f64::from(p[1]);
    }
    let n = positions.len() as f64;
    let cx = sum_x / n;
    let cy = sum_y / n;

    // Covariance of local X (right) with U, and local Y (up) with V.
    let mut cov_xu = 0.0f64;
    let mut cov_yv = 0.0f64;
    let mut var_y = 0.0f64;
    for (p, uv) in positions.iter().zip(uvs.iter()) {
        let dx = f64::from(p[0]) - cx;
        let dy = f64::from(p[1]) - cy;
        cov_xu += dx * f64::from(uv[0]);
        cov_yv += dy * f64::from(uv[1]);
        var_y += dy * dy;
    }

    // If mesh lies flat in Y, fall back to SCS bottom-up default.
    if var_y < 1e-6 {
        return ScreenOrientation::default();
    }
    // Looking forward (-Z) from the driver seat: +X is RIGHT, +Y is UP.
    // If cov_yv > 0, top (+Y) has larger V than bottom (-Y), so row 0 (V=0) must hold the bottom -> flip_v = true.
    ScreenOrientation {
        flip_u: cov_xu < -1e-6,
        flip_v: cov_yv >= 0.0,
    }
}

pub fn make_rgba_texture(w: usize, h: usize, rgba: Vec<u8>) -> Arc<CookedTexture> {
    debug_assert_eq!(rgba.len(), w * h * 4);
    Arc::new(CookedTexture {
        width: w as u32,
        height: h as u32,
        format: Format::Rgba8,
        srgb: true,
        repeat: [false; 2],
        mips: vec![rgba],
    })
}

pub fn dash_placeholder_tex(orient: ScreenOrientation) -> Arc<CookedTexture> {
    let rgba = render_dash_rgba(0, "N", 650, 0.84, 0.92, 14238.0, orient);
    make_rgba_texture(DASH_W, DASH_H, rgba)
}

pub fn gps_placeholder_tex(orient: ScreenOrientation) -> Arc<CookedTexture> {
    let rgba = render_gps_rgba([0.0, 0.0, 0.0], 0.0, 55, &[], None, orient);
    make_rgba_texture(GPS_W, GPS_H, rgba)
}

/// Applies detected UV flip directly to an RGBA8 image buffer.
fn apply_orientation(buf: &mut [u8], w: usize, h: usize, orient: ScreenOrientation) {
    if orient.flip_v {
        let row = w * 4;
        for y in 0..h / 2 {
            let (top, bot) = buf.split_at_mut((h - 1 - y) * row);
            top[y * row..(y + 1) * row].swap_with_slice(&mut bot[..row]);
        }
    }
    if orient.flip_u {
        for y in 0..h {
            let row = &mut buf[y * w * 4..(y + 1) * w * 4];
            for x in 0..w / 2 {
                let a = x * 4;
                let b = (w - 1 - x) * 4;
                for c in 0..4 {
                    row.swap(a + c, b + c);
                }
            }
        }
    }
}

/// Minimal RGBA8 drawing surface for zero-allocation-overhead LCD/GPS rendering.
struct Surface {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Surface {
    fn new(w: usize, h: usize, bg: [u8; 4]) -> Self {
        let mut px = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            px.extend_from_slice(&bg);
        }
        Self { w, h, px }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        let a = col[3] as u32;
        if a == 255 {
            self.px[i..i + 4].copy_from_slice(&col);
        } else if a > 0 {
            let inv = 255 - a;
            for c in 0..3 {
                self.px[i + c] = ((col[c] as u32 * a + self.px[i + c] as u32 * inv) / 255) as u8;
            }
            self.px[i + 3] = 255;
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.put(xx, yy, col);
            }
        }
    }

    fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, thick: i32, col: [u8; 4]) {
        self.fill_rect(x, y, w, thick, col);
        self.fill_rect(x, y + h - thick, w, thick, col);
        self.fill_rect(x, y, thick, h, col);
        self.fill_rect(x + w - thick, y, thick, h, col);
    }

    fn fill_round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, col: [u8; 4]) {
        let r = r.max(0).min(w / 2).min(h / 2);
        for yy in y..y + h {
            for xx in x..x + w {
                let dx = if xx < x + r {
                    (x + r) - xx
                } else if xx >= x + w - r {
                    xx - (x + w - r - 1)
                } else {
                    0
                };
                let dy = if yy < y + r {
                    (y + r) - yy
                } else if yy >= y + h - r {
                    yy - (y + h - r - 1)
                } else {
                    0
                };
                if dx * dx + dy * dy <= r * r {
                    self.put(xx, yy, col);
                }
            }
        }
    }

    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, half_w: f32, col: [u8; 4]) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = dx * dx + dy * dy;
        let pad = half_w.ceil() as i32 + 1;
        let min_x = (x0.min(x1).floor() as i32 - pad).max(0);
        let max_x = (x0.max(x1).ceil() as i32 + pad).min(self.w as i32 - 1);
        let min_y = (y0.min(y1).floor() as i32 - pad).max(0);
        let max_y = (y0.max(y1).ceil() as i32 + pad).min(self.h as i32 - 1);
        let inner = (half_w - 0.5).max(0.0);
        let outer = half_w + 0.7;
        for yy in min_y..=max_y {
            let py = yy as f32 + 0.5;
            for xx in min_x..=max_x {
                let px = xx as f32 + 0.5;
                let dist = if len2 < 1e-4 {
                    ((px - x0).powi(2) + (py - y0).powi(2)).sqrt()
                } else {
                    let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
                    let cx = x0 + dx * t;
                    let cy = y0 + dy * t;
                    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
                };
                if dist <= outer {
                    let cov = if dist <= inner {
                        1.0
                    } else {
                        ((outer - dist) / (outer - inner).max(0.001)).clamp(0.0, 1.0)
                    };
                    let a = (col[3] as f32 * cov).round() as u8;
                    self.put(xx, yy, [col[0], col[1], col[2], a]);
                }
            }
        }
    }

    fn fill_triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], col: [u8; 4]) {
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as i32;
        let max_x = a[0].max(b[0]).max(c[0]).ceil().min(self.w as f32 - 1.0) as i32;
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as i32;
        let max_y = a[1].max(b[1]).max(c[1]).ceil().min(self.h as f32 - 1.0) as i32;
        let edge = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
            (r[0] - p[0]) * (q[1] - p[1]) - (r[1] - p[1]) * (q[0] - p[0])
        };
        let area = edge(a, b, c);
        if area.abs() < 1e-4 {
            return;
        }
        let s = if area >= 0.0 { 1.0 } else { -1.0 };
        for yy in min_y..=max_y {
            for xx in min_x..=max_x {
                let p = [xx as f32 + 0.5, yy as f32 + 0.5];
                let w0 = edge(b, c, p) * s;
                let w1 = edge(c, a, p) * s;
                let w2 = edge(a, b, p) * s;
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    self.put(xx, yy, col);
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
        let mut cx = x;
        for ch in text.chars() {
            let g = glyph_5x7(ch);
            for (row, &bits) in g.iter().enumerate() {
                for bit in 0..5 {
                    if (bits & (1 << (4 - bit))) != 0 {
                        self.fill_rect(
                            cx + bit * scale,
                            y + row as i32 * scale,
                            scale,
                            scale,
                            col,
                        );
                    }
                }
            }
            cx += 6 * scale;
        }
    }

    fn draw_text_centered(&mut self, cx: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
        let tw = (text.chars().count() as i32 * 6 - 1).max(0) * scale;
        self.draw_text(cx - tw / 2, y, text, scale, col);
    }

    fn draw_text_right(&mut self, rx: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
        let tw = (text.chars().count() as i32 * 6 - 1).max(0) * scale;
        self.draw_text(rx - tw, y, text, scale, col);
    }
}

/// Crisp 5x7 uppercase/digit bitmap font for LCD readouts and speed limit badges.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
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
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        _ => [0; 7],
    }
}

/// Renders the Kenworth amber-on-black center cluster LCD (256x128 RGBA8).
pub fn render_dash_rgba(
    speed_mph: u32,
    gear: &str,
    rpm: u32,
    fuel_frac: f32,
    air_frac: f32,
    odometer_mi: f64,
    orient: ScreenOrientation,
) -> Vec<u8> {
    let bg = [8, 9, 12, 255];
    let panel = [18, 20, 24, 255];
    let border = [125, 76, 18, 255];
    let amber = [255, 168, 32, 255];
    let amber_hi = [255, 214, 112, 255];
    let amber_dim = [96, 62, 18, 255];
    let red = [235, 62, 36, 255];
    let off_seg = [38, 28, 16, 255];

    let mut s = Surface::new(DASH_W, DASH_H, bg);
    // Outer bezel frame + subtle inner divider lines
    s.stroke_rect(2, 2, DASH_W as i32 - 4, DASH_H as i32 - 4, 2, border);
    s.fill_rect(6, 24, DASH_W as i32 - 12, 1, amber_dim);
    s.fill_rect(6, 98, DASH_W as i32 - 12, 1, amber_dim);

    // Top bar: Kenworth header & segmented RPM bar (500..2200 RPM).
    s.draw_text(10, 9, "RPM", 1, amber_dim);
    let bar_x = 34;
    let bar_y = 7;
    let seg_count = 20i32;
    let seg_w = 8;
    let seg_gap = 2;
    let rpm_frac = ((rpm as f32 - 500.0) / 1700.0).clamp(0.0, 1.0);
    let lit_segs = (rpm_frac * seg_count as f32).round() as i32;
    for i in 0..seg_count {
        let col = if i < lit_segs {
            if i >= 16 {
                red
            } else if i >= 12 {
                amber_hi
            } else {
                amber
            }
        } else {
            off_seg
        };
        s.fill_rect(bar_x + i * (seg_w + seg_gap), bar_y, seg_w, 11, col);
    }

    // Center-left: bold digital speedometer readout.
    let spd_str = format!("{speed_mph:>2}");
    s.draw_text(18, 36, &spd_str, 6, amber_hi);
    s.draw_text(98, 62, "MPH", 2, amber);

    // Center-right: gear indicator box (`N` / `R` / `D1`..`D12`).
    let gbox_x = 166;
    let gbox_y = 32;
    let gbox_w = 78;
    let gbox_h = 58;
    s.fill_rect(gbox_x, gbox_y, gbox_w, gbox_h, panel);
    s.stroke_rect(gbox_x, gbox_y, gbox_w, gbox_h, 2, amber);
    let g_scale = if gear.len() >= 3 { 3 } else { 4 };
    let gy = if g_scale == 3 { gbox_y + 18 } else { gbox_y + 15 };
    s.draw_text_centered(gbox_x + gbox_w / 2, gy, gear, g_scale, amber_hi);

    // Lower telemetry row: FUEL bar, AIR bar, and ODOMETER.
    let f = fuel_frac.clamp(0.0, 1.0);
    s.draw_text(10, 105, "FUEL", 1, amber);
    s.stroke_rect(39, 105, 52, 8, 1, amber_dim);
    let fw = (48.0 * f).round() as i32;
    if fw > 0 {
        s.fill_rect(41, 107, fw, 4, if f < 0.18 { red } else { amber });
    }

    let a = air_frac.clamp(0.0, 1.0);
    s.draw_text(100, 105, "AIR", 1, amber);
    s.stroke_rect(123, 105, 48, 8, 1, amber_dim);
    let aw = (44.0 * a).round() as i32;
    if aw > 0 {
        s.fill_rect(125, 107, aw, 4, if a < 0.35 { red } else { amber_hi });
    }

    let odo_str = format!("{:.0} MI", odometer_mi.max(0.0));
    s.draw_text_right(DASH_W as i32 - 10, 105, &odo_str, 1, amber);

    // Subtle RPM numeric caption under MPH
    let rpm_str = format!("{rpm} RPM");
    s.draw_text(18, 84, &rpm_str, 1, amber_dim);

    apply_orientation(&mut s.px, DASH_W, DASH_H, orient);
    s.px
}

/// Renders the dark ATS-style in-cab GPS infotainment screen (256x256 RGBA8).
pub fn render_gps_rgba(
    truck_pos: [f64; 3],
    truck_yaw_deg: f64,
    speed_limit_mph: u32,
    segments: &[RoadSeg],
    dest_world_xz: Option<[f64; 2]>,
    orient: ScreenOrientation,
) -> Vec<u8> {
    let bg = [14, 19, 26, 255];
    let grid = [22, 30, 40, 255];
    let road_casing = [26, 33, 42, 255];
    let road_fill = [104, 114, 128, 255];
    let route_red = [232, 46, 38, 255];
    let route_glow = [148, 24, 24, 180];
    let white = [245, 247, 250, 255];
    let black = [16, 18, 22, 255];
    let amber = [255, 178, 36, 255];
    let bar_bg = [10, 14, 19, 235];

    let mut s = Surface::new(GPS_W, GPS_H, bg);
    let cx = (GPS_W / 2) as f32;
    let cy = 172.0f32; // Truck sits in lower third so map shows road ahead.
    let scale = 0.72f32; // ~355m wide view for clear highway curves & intersections.
    let yaw = truck_yaw_deg.to_radians();
    // Right and forward unit vectors matching TruckState (yaw=0 -> -Z forward, +X right).
    let fwd_x = yaw.sin();
    let fwd_z = -yaw.cos();
    let right_x = yaw.cos();
    let right_z = yaw.sin();

    let to_screen = |wx: f64, wz: f64| -> [f32; 2] {
        let dx = wx - truck_pos[0];
        let dz = wz - truck_pos[2];
        let local_r = (dx * right_x + dz * right_z) as f32;
        let local_f = (dx * fwd_x + dz * fwd_z) as f32;
        [cx + local_r * scale, cy - local_f * scale]
    };

    // Subtle dark ATS map grid lines aligned to world 100m blocks.
    let step = 100.0;
    let gx0 = (truck_pos[0] / step).floor() * step - 400.0;
    let gz0 = (truck_pos[2] / step).floor() * step - 400.0;
    for i in 0..9 {
        let gx = gx0 + i as f64 * step;
        let p0 = to_screen(gx, gz0);
        let p1 = to_screen(gx, gz0 + 800.0);
        s.draw_line(p0[0], p0[1], p1[0], p1[1], 0.6, grid);

        let gz = gz0 + i as f64 * step;
        let q0 = to_screen(gx0, gz);
        let q1 = to_screen(gx0 + 800.0, gz);
        s.draw_line(q0[0], q0[1], q1[0], q1[1], 0.6, grid);
    }

    // Filter nearby road segments and collect them for casing + fill passes.
    let mut near: Vec<([f32; 2], [f32; 2], f64)> = Vec::new();
    let max_r2 = 420.0 * 420.0;
    for seg in segments {
        let dx = seg.mid[0] - truck_pos[0];
        let dz = seg.mid[2] - truck_pos[2];
        let d2 = dx * dx + dz * dz;
        if d2 <= max_r2 {
            near.push((to_screen(seg.a[0], seg.a[2]), to_screen(seg.b[0], seg.b[2]), d2));
        }
    }

    // Road casing pass, then asphalt road fill pass.
    for &(p0, p1, _) in &near {
        s.draw_line(p0[0], p0[1], p1[0], p1[1], 5.5, road_casing);
    }
    for &(p0, p1, _) in &near {
        s.draw_line(p0[0], p0[1], p1[0], p1[1], 3.8, road_fill);
    }

    // Fallback stylized road corridor if no sector road segments are passed yet (e.g. startup placeholder).
    if near.is_empty() {
        s.draw_line(cx, GPS_H as f32, cx, 0.0, 7.0, road_casing);
        s.draw_line(cx, GPS_H as f32, cx, 0.0, 5.0, road_fill);
        s.draw_line(0.0, 96.0, GPS_W as f32, 96.0, 4.5, road_casing);
        s.draw_line(0.0, 96.0, GPS_W as f32, 96.0, 3.0, road_fill);
    }

    // Active red ATS navigation route line: trace nearest road segments ahead or toward destination.
    let mut route_drawn = false;
    if !near.is_empty() {
        // Pick segments close to the forward ray / heading up corridor to highlight as the active route.
        for &(p0, p1, d2) in &near {
            if d2 < 240.0 * 240.0 && (p0[1] <= cy + 40.0 || p1[1] <= cy + 40.0) {
                let x_ok = (p0[0] - cx).abs() < 68.0 || (p1[0] - cx).abs() < 68.0;
                if x_ok {
                    s.draw_line(p0[0], p0[1], p1[0], p1[1], 4.2, route_glow);
                    s.draw_line(p0[0], p0[1], p1[0], p1[1], 2.6, route_red);
                    route_drawn = true;
                }
            }
        }
    }
    if !route_drawn {
        let target = if let Some(dst) = dest_world_xz {
            let p = to_screen(dst[0], dst[1]);
            let dx = p[0] - cx;
            let dy = p[1] - cy;
            let l = dx.hypot(dy).max(1.0);
            [cx + dx / l * 145.0, cy + dy / l * 145.0]
        } else {
            [cx, 18.0]
        };
        s.draw_line(cx, cy, target[0], target[1], 4.2, route_glow);
        s.draw_line(cx, cy, target[0], target[1], 2.6, route_red);
    }

    // Crisp heading-up player navigation arrow (white border + amber/red fill).
    s.fill_triangle([cx, cy - 16.0], [cx - 12.0, cy + 12.0], [cx + 12.0, cy + 12.0], white);
    s.fill_triangle([cx, cy - 12.0], [cx - 8.5, cy + 9.0], [cx + 8.5, cy + 9.0], route_red);
    s.fill_triangle([cx, cy - 12.0], [cx - 8.5, cy + 9.0], [cx, cy + 5.0], amber);

    // Top status bar + bottom compass/heading pill.
    s.fill_rect(0, 0, GPS_W as i32, 24, bar_bg);
    s.fill_rect(0, 24, GPS_W as i32, 1, [60, 74, 92, 255]);
    let dirs = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let dir_txt = dirs[(((truck_yaw_deg + 22.5).rem_euclid(360.0)) / 45.0) as usize % 8];
    s.draw_text(10, 8, "GPS NAV", 1, amber);
    s.draw_text_right(GPS_W as i32 - 10, 8, dir_txt, 1, white);

    // Crisp US speed limit sign badge (top-right under header).
    let sx = GPS_W as i32 - 48;
    let sy = 34;
    s.fill_round_rect(sx, sy, 40, 48, 4, white);
    s.stroke_rect(sx + 2, sy + 2, 36, 44, 2, black);
    s.draw_text_centered(sx + 20, sy + 8, "LIMIT", 1, black);
    let lim_str = format!("{}", speed_limit_mph.clamp(15, 85));
    s.draw_text_centered(sx + 20, sy + 22, &lim_str, 2, black);

    // Bottom info bar
    s.fill_rect(0, GPS_H as i32 - 26, GPS_W as i32, 26, bar_bg);
    s.fill_rect(0, GPS_H as i32 - 26, GPS_W as i32, 1, [60, 74, 92, 255]);
    s.draw_text(10, GPS_H as i32 - 16, "ROUTE ACTIVE", 1, route_red);
    if let Some(dst) = dest_world_xz {
        let dist_mi = ((dst[0] - truck_pos[0]).hypot(dst[1] - truck_pos[2]) / 1609.34).max(0.0);
        let dstr = format!("{dist_mi:.1} MI");
        s.draw_text_right(GPS_W as i32 - 10, GPS_H as i32 - 16, &dstr, 1, white);
    } else {
        s.draw_text_right(GPS_W as i32 - 10, GPS_H as i32 - 16, "ATS", 1, amber);
    }

    // Subtle outer bevel border so the screen integrates smoothly into the dash housing.
    s.stroke_rect(0, 0, GPS_W as i32, GPS_H as i32, 2, [34, 42, 54, 255]);

    apply_orientation(&mut s.px, GPS_W, GPS_H, orient);
    s.px
}

/// Rate-limited uploader for the live in-cab LCD cluster and GPS screen (~10 Hz).
pub struct CabScreenUpdater {
    pub has_dash: bool,
    pub has_gps: bool,
    pub dash_orient: ScreenOrientation,
    pub gps_orient: ScreenOrientation,
    pub dash_slot_info: String,
    pub gps_slot_info: String,
    elapsed: f64,
    last_dash_key: (u32, &'static str, u32, u32, u32),
    last_gps_pos: Option<([i32; 2], i32, u32)>,
    dash_uploaded: bool,
    gps_uploaded: bool,
}

impl Default for CabScreenUpdater {
    fn default() -> Self {
        Self {
            has_dash: false,
            has_gps: false,
            dash_orient: ScreenOrientation::default(),
            gps_orient: ScreenOrientation::default(),
            dash_slot_info: "none".to_string(),
            gps_slot_info: "none".to_string(),
            elapsed: UPDATE_INTERVAL_SECS,
            last_dash_key: (u32::MAX, "", u32::MAX, u32::MAX, u32::MAX),
            last_gps_pos: None,
            dash_uploaded: false,
            gps_uploaded: false,
        }
    }
}

impl CabScreenUpdater {
    pub fn new(
        has_dash: bool,
        has_gps: bool,
        dash_orient: ScreenOrientation,
        gps_orient: ScreenOrientation,
        dash_slot_info: String,
        gps_slot_info: String,
    ) -> Self {
        Self {
            has_dash,
            has_gps,
            dash_orient,
            gps_orient,
            dash_slot_info,
            gps_slot_info,
            ..Self::default()
        }
    }

    /// Marks textures needing upload again after a scene reload (`Renderer::set_scene`).
    pub fn reset_uploads(&mut self) {
        self.dash_uploaded = false;
        self.gps_uploaded = false;
        self.elapsed = UPDATE_INTERVAL_SECS;
    }

    /// Throttles updates cleanly to ~10 Hz and never stalls Vulkan if a previous swap is in flight.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        renderer: &mut wts_render::Renderer,
        dt: f64,
        speed_mph: u32,
        gear: &'static str,
        rpm: u32,
        fuel_frac: f32,
        air_frac: f32,
        odometer_mi: f64,
        truck_pos: [f64; 3],
        truck_yaw_deg: f64,
        speed_limit_mph: u32,
        segments: &[RoadSeg],
        dest_world_xz: Option<[f64; 2]>,
    ) {
        if !self.has_dash && !self.has_gps {
            return;
        }
        self.elapsed += dt.max(0.0);
        if self.elapsed < UPDATE_INTERVAL_SECS && self.dash_uploaded && self.gps_uploaded {
            return;
        }
        self.elapsed = 0.0;

        if self.has_dash {
            let rpm_q = (rpm / 50) * 50;
            let fuel_q = (fuel_frac.clamp(0.0, 1.0) * 100.0).round() as u32;
            let odo_q = odometer_mi.max(0.0) as u32;
            let key = (speed_mph, gear, rpm_q, fuel_q, odo_q);
            if !self.dash_uploaded || key != self.last_dash_key {
                let rgba = render_dash_rgba(
                    speed_mph,
                    gear,
                    rpm,
                    fuel_frac,
                    air_frac,
                    odometer_mi,
                    self.dash_orient,
                );
                let tex = make_rgba_texture(DASH_W, DASH_H, rgba);
                if renderer.replace_texture(dash_screen_key(), &tex) {
                    self.last_dash_key = key;
                    self.dash_uploaded = true;
                }
            }
        }

        if self.has_gps {
            let gkey = (
                [
                    (truck_pos[0] * 0.5).round() as i32,
                    (truck_pos[2] * 0.5).round() as i32,
                ],
                (truck_yaw_deg * 0.5).round() as i32,
                speed_limit_mph,
            );
            if !self.gps_uploaded || self.last_gps_pos != Some(gkey) {
                let rgba = render_gps_rgba(
                    truck_pos,
                    truck_yaw_deg,
                    speed_limit_mph,
                    segments,
                    dest_world_xz,
                    self.gps_orient,
                );
                let tex = make_rgba_texture(GPS_W, GPS_H, rgba);
                if renderer.replace_texture(gps_screen_key(), &tex) {
                    self.last_gps_pos = Some(gkey);
                    self.gps_uploaded = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_rgba_has_amber_on_dark_background() {
        let px = render_dash_rgba(55, "D9", 1450, 0.78, 0.90, 14250.0, ScreenOrientation::default());
        assert_eq!(px.len(), DASH_W * DASH_H * 4);
        let amber_px = px
            .chunks_exact(4)
            .filter(|c| c[0] > 200 && c[1] > 120 && c[2] < 130)
            .count();
        let dark_px = px
            .chunks_exact(4)
            .filter(|c| c[0] < 30 && c[1] < 30 && c[2] < 35)
            .count();
        assert!(amber_px > 500, "expected crisp amber LCD pixels, got {amber_px}");
        assert!(dark_px > 10_000, "expected dark LCD background pixels, got {dark_px}");
    }

    #[test]
    fn gps_rgba_has_dark_map_red_route_and_white_limit_sign() {
        let segs = vec![RoadSeg {
            a: [0.0, 0.0, 100.0],
            b: [0.0, 0.0, -200.0],
            mid: [0.0, 0.0, -50.0],
            yaw_deg: 0.0,
        }];
        let px = render_gps_rgba(
            [0.0, 0.0, 0.0],
            0.0,
            65,
            &segs,
            Some([0.0, -1600.0]),
            ScreenOrientation::default(),
        );
        assert_eq!(px.len(), GPS_W * GPS_H * 4);
        let red_px = px
            .chunks_exact(4)
            .filter(|c| c[0] > 190 && c[1] < 70 && c[2] < 60)
            .count();
        let white_px = px
            .chunks_exact(4)
            .filter(|c| c[0] > 225 && c[1] > 225 && c[2] > 225)
            .count();
        assert!(red_px > 100, "expected red GPS route pixels, got {red_px}");
        assert!(white_px > 400, "expected white speed limit sign pixels, got {white_px}");
    }

    #[test]
    fn screen_orientation_detects_bottom_up_and_top_down_uvs() {
        let pos = [
            [-0.1, -0.05, 0.0],
            [0.1, -0.05, 0.0],
            [0.1, 0.05, 0.0],
            [-0.1, 0.05, 0.0],
        ];
        let uv_bottom_up = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let o1 = detect_screen_orientation(&pos, &uv_bottom_up);
        assert_eq!(o1, ScreenOrientation { flip_u: false, flip_v: true });

        let uv_top_down = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let o2 = detect_screen_orientation(&pos, &uv_top_down);
        assert_eq!(o2, ScreenOrientation { flip_u: false, flip_v: false });
    }
}
