//! Lightweight ATS 1.32 drivable truck loader and kinematic bicycle-model controller.
//!
//! Reuses `wts-render`'s dynamic object path (`Renderer::add_dynamic`, `set_dynamic_pose`,
//! `set_dynamic_instance`) with `wts-formats` (`PMG v0x14` + locators) and `wts-cook`.
//! Falls back cleanly to a chassis-only or missing-truck state if ATS 1.32 `.sii` or `.pmd`
//! assets are absent.

use std::sync::Arc;

use glam::{Mat3, Quat, Vec3};
use wts_cook::blob::{path_hash, resolve_material};
use wts_cook::mesh::{MeshInput, PieceExtra, cook_mesh_ex};
use wts_cook::{Cache, CookedMesh, CookedTexture};
use wts_formats::map::ItemData;
use wts_formats::model::Model;
use wts_formats::texture::Format;
use wts_formats::vfs::Vfs;
use wts_render::gpu_types::{FX_DIF, FX_GLASS, FX_PAINT, NO_TEXTURE};
use wts_render::scene::material_info;
use wts_render::{Renderer, SharedChunk, SharedMaterial, SharedMesh, SharedShading, SharedTexture};
use wts_world::Loaded;

use crate::find_first_with_ext;

/// A single road segment used for spawning on asphalt and snapping ground height.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoadSeg {
    pub(crate) a: [f64; 3],
    pub(crate) b: [f64; 3],
    pub(crate) mid: [f64; 3],
    pub(crate) yaw_deg: f64,
}

/// Lightweight road/terrain height sampler derived from the loaded sector nodes.
#[derive(Clone, Debug, Default)]
pub struct RoadGround {
    segs: Vec<RoadSeg>,
    fallback_nodes: Vec<[f64; 3]>,
}

impl RoadGround {
    pub fn from_loaded(loaded: &Loaded) -> Self {
        use wts_formats::map::kdop::node_position;
        let fallback_nodes: Vec<[f64; 3]> = loaded.nodes.values().map(node_position).collect();

        let mut segs = Vec::new();
        for it in &loaded.items {
            if let ItemData::Road(r) = &it.data {
                if let (Some(n0), Some(n1)) = (loaded.node(r.node0_uid), loaded.node(r.node1_uid)) {
                    let a = node_position(n0);
                    let b = node_position(n1);
                    let dx = b[0] - a[0];
                    let dz = b[2] - a[2];
                    let len2 = dx * dx + dz * dz;
                    if len2 < 4.0 {
                        continue;
                    }
                    // Forward in Open Truck Sim is (sin(yaw), 0, -cos(yaw))
                    let yaw_deg = dx.atan2(-dz).to_degrees().rem_euclid(360.0);
                    let mid = [
                        0.5 * (a[0] + b[0]),
                        0.5 * (a[1] + b[1]),
                        0.5 * (a[2] + b[2]),
                    ];
                    segs.push(RoadSeg { a, b, mid, yaw_deg });
                }
            }
        }
        Self {
            segs,
            fallback_nodes,
        }
    }

    /// Picks a valid road segment midpoint nearest `near`, returning `(pos, yaw_deg)`.
    pub fn pick_spawn(&self, near: [f64; 3]) -> Option<([f64; 3], f64)> {
        let mut best: Option<(f64, &RoadSeg)> = None;
        for s in &self.segs {
            let dx = s.mid[0] - near[0];
            let dz = s.mid[2] - near[2];
            let d2 = dx * dx + dz * dz;
            if best.is_none_or(|(bd, _)| d2 < bd) {
                best = Some((d2, s));
            }
        }
        best.map(|(_, s)| (s.mid, s.yaw_deg))
    }

    /// Estimates ground height at `(x, z)` from nearest road segments (or sector nodes).
    pub fn sample_y(&self, x: f64, z: f64, fallback_y: f64) -> f64 {
        let mut best_seg_d2 = f64::MAX;
        let mut best_seg_y = fallback_y;
        for s in &self.segs {
            let abx = s.b[0] - s.a[0];
            let abz = s.b[2] - s.a[2];
            let len2 = (abx * abx + abz * abz).max(1e-6);
            let t = (((x - s.a[0]) * abx + (z - s.a[2]) * abz) / len2).clamp(0.0, 1.0);
            let px = s.a[0] + abx * t;
            let pz = s.a[2] + abz * t;
            let d2 = (x - px) * (x - px) + (z - pz) * (z - pz);
            if d2 < best_seg_d2 {
                best_seg_d2 = d2;
                best_seg_y = s.a[1] + (s.b[1] - s.a[1]) * t;
            }
        }
        if best_seg_d2 < 35.0 * 35.0 {
            return best_seg_y;
        }
        // Farther from road centerlines, blend nearest nodes.
        let mut num = 0.0;
        let mut den = 0.0;
        for p in &self.fallback_nodes {
            let dx = x - p[0];
            let dz = z - p[2];
            let d2 = dx * dx + dz * dz;
            if d2 < 120.0 * 120.0 {
                let w = 1.0 / (d2 + 4.0);
                num += p[1] * w;
                den += w;
            }
        }
        if den > 0.0 { num / den } else { fallback_y }
    }

    pub(crate) fn segments(&self) -> &[RoadSeg] {
        &self.segs
    }

    /// Distance in metres to the nearest road segment centerline (or `f64::MAX` if no roads).
    pub fn nearest_dist(&self, x: f64, z: f64) -> f64 {
        let mut best_d2 = f64::MAX;
        for s in &self.segs {
            let abx = s.b[0] - s.a[0];
            let abz = s.b[2] - s.a[2];
            let len2 = (abx * abx + abz * abz).max(1e-6);
            let t = (((x - s.a[0]) * abx + (z - s.a[2]) * abz) / len2).clamp(0.0, 1.0);
            let px = s.a[0] + abx * t;
            let pz = s.a[2] + abz * t;
            let d2 = (x - px) * (x - px) + (z - pz) * (z - pz);
            if d2 < best_d2 {
                best_d2 = d2;
            }
        }
        if best_d2.is_finite() && best_d2 < f64::MAX {
            best_d2.sqrt()
        } else {
            f64::MAX
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WheelInstance {
    pub index: usize,
    pub local: Vec3,
    pub is_front: bool,
    pub is_right: bool,
}

#[derive(Clone, Debug)]
pub struct TruckState {
    pub pos: [f64; 3],
    pub yaw_deg: f64,
    pub speed: f64,
    pub steer_rad: f64,
    pub wheel_spin_rad: f64,
    pub chase_pos: [f64; 3],
    pub chase_yaw_deg: f64,
    pub label: String,
    pub variant_name: String,
    pub wheel_count: usize,
    pub wheel_info: String,
    pub bound_tex: usize,
    pub dyn_draws: usize,
    pub dyn_tris: usize,
    pub hidden_draws: usize,
    pub(crate) wheelbase: f64,
    pub(crate) wheel_radius: f64,
    pub(crate) wheels: Vec<WheelInstance>,
    pub throttle: f32,
    pub brake: f32,
    pub steer_in: f32,
    pub cam_mode: i32, // 0 = FREE, 1 = CHASE, 2 = CAB
}

impl TruckState {
    pub fn speed_mph(&self) -> f64 {
        self.speed.abs() * 2.23694
    }

    pub fn gear_label(&self) -> &'static str {
        if self.speed < -0.25 {
            "R"
        } else if self.speed.abs() <= 0.25 {
            "N"
        } else {
            let mph = self.speed_mph();
            match mph {
                m if m < 7.0 => "1",
                m if m < 13.0 => "2",
                m if m < 20.0 => "3",
                m if m < 27.0 => "4",
                m if m < 35.0 => "5",
                m if m < 43.0 => "6",
                m if m < 51.0 => "7",
                m if m < 59.0 => "8",
                m if m < 68.0 => "9",
                _ => "10",
            }
        }
    }

    pub fn rpm(&self) -> u32 {
        let mph = self.speed_mph();
        if self.speed.abs() <= 0.25 {
            return 650;
        }
        if self.speed < -0.25 {
            return (700.0 + (mph / 22.0) * 1200.0).clamp(650.0, 2100.0) as u32;
        }
        // Simple 10-speed automatic RPM sawtooth (650..1850 RPM).
        let (lo, hi) = match mph {
            m if m < 7.0 => (0.0, 7.0),
            m if m < 13.0 => (7.0, 13.0),
            m if m < 20.0 => (13.0, 20.0),
            m if m < 27.0 => (20.0, 27.0),
            m if m < 35.0 => (27.0, 35.0),
            m if m < 43.0 => (35.0, 43.0),
            m if m < 51.0 => (43.0, 51.0),
            m if m < 59.0 => (51.0, 59.0),
            m if m < 68.0 => (59.0, 68.0),
            _ => (68.0, 82.0),
        };
        let frac = ((mph - lo) / (hi - lo)).clamp(0.0, 1.0);
        (1050.0 + frac * 800.0).clamp(650.0, 2100.0) as u32
    }

    /// Driver-eye camera positioned inside the cab behind the W900 `swheel` locator.
    pub fn cab_camera(&self, look_yaw_deg: f64, look_pitch_deg: f64) -> ([f64; 3], f64, f64) {
        let local_eye = Vec3::new(-0.38, 2.38, -2.05);
        let world_off = self.rotation_quat() * local_eye;
        let pos = [
            self.pos[0] + world_off.x as f64,
            self.pos[1] + world_off.y as f64,
            self.pos[2] + world_off.z as f64,
        ];
        let yaw = (self.yaw_deg + look_yaw_deg).rem_euclid(360.0);
        let pitch = look_pitch_deg.clamp(-35.0, 35.0);
        (pos, yaw, pitch)
    }

    pub fn compass_dir(&self) -> &'static str {
        const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
        let idx = (((self.yaw_deg + 22.5).rem_euclid(360.0)) / 45.0) as usize;
        DIRS[idx.min(7)]
    }

    pub fn debug_tag(&self, cam_pos: [f64; 3]) -> String {
        let dx = self.pos[0] - cam_pos[0];
        let dy = self.pos[1] - cam_pos[1];
        let dz = self.pos[2] - cam_pos[2];
        let cam_dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if self.dyn_draws == 0 {
            return format!(
                "truck={}(err=0draws,h={},y={:.1},cam={:.1})",
                self.label, self.hidden_draws, self.pos[1], cam_dist
            );
        }
        format!(
            "truck={}[{}](d={},t={},tex={},w={}({}),y={:.1},cam={:.1})",
            self.label,
            self.variant_name,
            self.dyn_draws,
            self.dyn_tris,
            self.bound_tex,
            self.wheel_count,
            self.wheel_info,
            self.pos[1],
            cam_dist
        )
    }

    pub fn rotation_quat(&self) -> Quat {
        // Yaw=0 faces -Z; positive yaw turns right (clockwise looking down +Y).
        Quat::from_rotation_y(-self.yaw_deg.to_radians() as f32)
    }

    pub fn step(&mut self, dt: f64, ground: &RoadGround, renderer: &mut Renderer) {
        let dt = dt.clamp(0.0, 0.05);
        let throttle = self.throttle.clamp(0.0, 1.0) as f64;
        let brake = self.brake.clamp(0.0, 1.0) as f64;
        let steer_target = (self.steer_in.clamp(-1.0, 1.0) as f64) * 30.0f64.to_radians();

        // Smooth steering with auto-center.
        let steer_rate = if self.steer_in.abs() > 0.05 { 3.2 } else { 4.2 };
        let diff = steer_target - self.steer_rad;
        self.steer_rad += diff * (steer_rate * dt).min(1.0);

        // Longitudinal dynamics (acceleration, brake/reverse, rolling/aero drag).
        if throttle > 0.01 {
            self.speed += 8.5 * throttle * dt;
        }
        if brake > 0.01 {
            if self.speed > 0.6 {
                self.speed = (self.speed - 14.5 * brake * dt).max(0.0);
            } else {
                self.speed -= 5.0 * brake * dt;
            }
        }
        if throttle <= 0.01 && brake <= 0.01 {
            let drag = 1.6 * self.speed.signum();
            if self.speed.abs() <= drag.abs() * dt {
                self.speed = 0.0;
            } else {
                self.speed -= drag * dt;
            }
        }
        // Gentle aerodynamic drag & speed limits (~80 mph fwd / ~22 mph rev).
        self.speed *= (1.0 - 0.12 * dt).max(0.0);
        self.speed = self.speed.clamp(-10.0, 36.0);

        // Kinematic bicycle model: ω = (v / L) * tan(δ).
        let yaw_rate_rad = (self.speed / self.wheelbase) * self.steer_rad.tan();
        self.yaw_deg = (self.yaw_deg + yaw_rate_rad.to_degrees() * dt).rem_euclid(360.0);

        let yaw_rad = self.yaw_deg.to_radians();
        let fwd_x = yaw_rad.sin();
        let fwd_z = -yaw_rad.cos();
        self.pos[0] += fwd_x * self.speed * dt;
        self.pos[2] += fwd_z * self.speed * dt;

        // Smoothly snap vertical position to road/terrain.
        let target_y = ground.sample_y(self.pos[0], self.pos[2], self.pos[1]);
        let y_blend = (12.0 * dt).min(1.0);
        self.pos[1] += (target_y - self.pos[1]) * y_blend;

        // Wheel spin.
        self.wheel_spin_rad =
            (self.wheel_spin_rad + (self.speed / self.wheel_radius) * dt) % std::f64::consts::TAU;

        let rot = self.rotation_quat();
        renderer.set_dynamic_pose(self.pos, rot.to_array());
        renderer.set_lamps(
            0.5,
            0.8,
            if self.brake > 0.1 { 1.0 } else { 0.0 },
            if self.speed < -0.2 { 1.0 } else { 0.0 },
        );

        for w in &self.wheels {
            let steer_q = if w.is_front {
                Quat::from_rotation_y(-self.steer_rad as f32)
            } else {
                Quat::IDENTITY
            };
            let side_q = if w.is_right {
                Quat::from_rotation_y(std::f32::consts::PI)
            } else {
                Quat::IDENTITY
            };
            let spin_sign = if w.is_right { 1.0 } else { -1.0 };
            let spin_q = Quat::from_rotation_x((self.wheel_spin_rad as f32) * spin_sign);
            let basis = Mat3::from_quat(steer_q * side_q * spin_q);
            renderer.set_dynamic_instance(w.index, w.local.to_array(), basis.to_cols_array_2d());
        }

        // Smooth third-person chase camera.
        let yaw_diff = ((self.yaw_deg - self.chase_yaw_deg + 540.0).rem_euclid(360.0)) - 180.0;
        self.chase_yaw_deg = (self.chase_yaw_deg + yaw_diff * (6.0 * dt).min(1.0)).rem_euclid(360.0);
        let cy_rad = self.chase_yaw_deg.to_radians();
        let goal = [
            self.pos[0] - cy_rad.sin() * 13.5,
            self.pos[1] + 4.6,
            self.pos[2] + cy_rad.cos() * 13.5,
        ];
        let pos_blend = (8.0 * dt).min(1.0);
        for i in 0..3 {
            self.chase_pos[i] += (goal[i] - self.chase_pos[i]) * pos_blend;
        }
    }
}

fn white_fallback_tex() -> SharedTexture {
    SharedTexture {
        key: 0x075_0000_0000_0001,
        tex: Arc::new(CookedTexture {
            width: 1,
            height: 1,
            format: Format::Rgba8,
            srgb: true,
            repeat: [true; 2],
            mips: vec![vec![215, 215, 215, 255]],
        }),
    }
}

pub(crate) struct CookedPart {
    pub(crate) mesh: Arc<CookedMesh>,
    pub(crate) materials: Vec<SharedMaterial>,
    pub(crate) locators: Vec<(String, Vec3, usize)>,
    pub(crate) vis_mask: Option<Vec<bool>>,
    pub(crate) extras: u32,
    pub(crate) variant_name: String,
    pub(crate) bound_tex: usize,
    pub(crate) radius_y: f32,
}

#[derive(Clone, Copy)]
pub(crate) enum MatRole {
    Body,
    Tire,
    Rim,
}

pub fn is_shadow_part_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("shadow")
        || lower.contains("shd")
        || lower.contains("coll")
        || lower == "col"
}

pub fn is_shadow_part(token: u64) -> bool {
    is_shadow_part_name(&wts_formats::token_text(token))
}

/// Selects ONE cab variant + ONE chassis variant (unioning their `visible` masks) while
/// excluding duplicate cabs/chassis and shadow/collision parts.
fn select_variant_union(model: &Model, use_variant: bool) -> (String, Option<Vec<bool>>) {
    if !use_variant || model.desc.variants.is_empty() || model.desc.visible.is_empty() {
        return ("all".to_string(), None);
    }
    let var_names: Vec<String> = model
        .desc
        .variants
        .iter()
        .map(|&v| wts_formats::token_text(v))
        .collect();
    let part_count = model.part_names.len().max(
        model
            .desc
            .visible
            .first()
            .map_or(0, Vec::len),
    );

    let pick_by = |prefs: &[&str], prefix: &str| -> Option<usize> {
        for p in prefs {
            if let Some(i) = var_names.iter().position(|n| n == *p) {
                return Some(i);
            }
        }
        for p in prefs {
            if let Some(i) = var_names.iter().position(|n| n.starts_with(p)) {
                return Some(i);
            }
        }
        var_names.iter().position(|n| n.starts_with(prefix))
    };

    let cab_idx = pick_by(&["cab_b", "cab_a", "cab_c", "cab_std"], "cab");
    let chs_idx = pick_by(
        &["chs_long1", "chs_short1", "chs_6x4_l", "chs_6x4_s", "chs_6x4", "chs_long", "chs_short"],
        "chs",
    );

    let mut labels = Vec::new();
    let mut union = vec![false; part_count];
    let mut any_picked = false;

    for idx_opt in [cab_idx, chs_idx] {
        if let Some(vi) = idx_opt {
            if let Some(mask) = model.desc.visible.get(vi) {
                labels.push(var_names[vi].clone());
                for (pi, &v) in mask.iter().enumerate() {
                    if pi < union.len() && v {
                        union[pi] = true;
                    }
                }
                any_picked = true;
            }
        }
    }

    if !any_picked {
        // Fallback: pick the first variant with any non-shadow piece.
        for (vi, mask) in model.desc.visible.iter().enumerate() {
            let has = model.pieces.iter().any(|p| {
                let p_tok = model.part_names.get(p.part).copied().unwrap_or(0);
                !is_shadow_part(p_tok) && mask.get(p.part).copied().unwrap_or(false)
            });
            if has {
                return (var_names[vi].clone(), Some(mask.clone()));
            }
        }
        return (var_names[0].clone(), model.desc.visible.first().cloned());
    }

    (labels.join("+"), Some(union))
}

fn first_quoted(line: &str) -> Option<String> {
    let start = line.find('"')?;
    let end = line[start + 1..].find('"')?;
    let s = &line[start + 1..start + 1 + end];
    if s.is_empty() { None } else { Some(s.to_string()) }
}

/// Extracts the `texture_base` `.tobj` path from raw `.mat` text (pairing `texture[i]` with
/// `texture_name[i] : "texture_base"`), falling back to the first `texture[...]` slot.
pub fn extract_raw_mat_tex0(raw: &str) -> Option<String> {
    let mut paths: Vec<(String, String)> = Vec::new();
    let mut base_idx: Option<String> = None;
    for line in raw.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("texture_name") {
            let idx = rest
                .split_once(':')
                .map(|(k, _)| k.trim().to_string())
                .unwrap_or_default();
            if let Some(name) = first_quoted(t) {
                if name == "texture_base" {
                    base_idx = Some(idx);
                }
            }
        } else if let Some(rest) = t.strip_prefix("texture") {
            let key_part = rest.split_once(':').map(|(k, _)| k.trim()).unwrap_or("");
            if key_part.is_empty() || key_part.starts_with('[') {
                if let Some(p) = first_quoted(t) {
                    paths.push((key_part.to_string(), p));
                }
            }
        }
    }
    if let Some(bi) = base_idx {
        if let Some((_, p)) = paths.iter().find(|(k, _)| k == &bi) {
            return Some(p.clone());
        }
    }
    paths.into_iter().next().map(|(_, p)| p)
}

/// Extracts all quoted `.tobj` paths from `texture[...]` / `texture :` lines (excluding `texture_name`).
pub fn extract_raw_mat_textures(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("texture_name") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("texture") {
            let key_part = rest.split_once(':').map(|(k, _)| k.trim()).unwrap_or("");
            if key_part.is_empty() || key_part.starts_with('[') {
                if let Some(s) = first_quoted(t) {
                    if !out.iter().any(|x| x == &s) {
                        out.push(s);
                    }
                }
            }
        }
    }
    out
}

/// Extracts the `effect : "..."` or ATS 1.32 `material : "..."` string from raw `.mat` text.
pub fn extract_raw_mat_effect(raw: &str) -> String {
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("effect") || t.starts_with("material") {
            if let Some(s) = first_quoted(t) {
                return s;
            }
        }
    }
    String::new()
}

pub(crate) fn cook_pmd_part(
    vfs: &Vfs,
    cache: &Cache,
    pmd_path: &str,
    use_variant: bool,
    role: MatRole,
) -> Option<CookedPart> {
    let stem = pmd_path.strip_suffix(".pmd")?;
    let pmd_bytes = vfs.read(pmd_path).ok()?;
    let pmg_bytes = vfs.read(&format!("{stem}.pmg")).ok()?;
    let model = Model::parse(pmd_path, &pmd_bytes, &pmg_bytes).ok()?;
    if model.pieces.is_empty() {
        return None;
    }

    let (variant_name, vis_mask) = select_variant_union(&model, use_variant);

    let look_mats = model.desc.materials.first().cloned().unwrap_or_default();
    let fallback_tex = white_fallback_tex();
    let mut materials = Vec::with_capacity(look_mats.len());
    let mut mat_is_shadow = Vec::with_capacity(look_mats.len());
    let mut bound_keys = std::collections::HashSet::<u64>::new();

    for raw_mat in &look_mats {
        let abs = resolve_material(pmd_path, raw_mat);
        let raw_text = vfs
            .read(&abs)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        let eff_name = extract_raw_mat_effect(&raw_text);
        let eff_lower = eff_name.to_ascii_lowercase();
        let raw_lower = raw_text.to_ascii_lowercase();
        let is_truckpaint = eff_lower.contains("truckpaint");
        let is_glass = eff_lower.contains("eut2.glass");
        let is_shadow_only = eff_lower.contains("eut2.fakeshadow")
            || eff_lower.contains("fakeshadow")
            || eff_lower.contains("eut2.shadowmap")
            || eff_lower.contains("eut2.shadowonly")
            || eff_lower.contains("shadowonly")
            || eff_lower.contains("none.rfx")
            || eff_lower.contains("flare")
            || eff_lower.contains("light.tex");

        let mi = material_info(vfs, &abs);
        // Apply the same hidden filter as the static world loader, except never hide truckpaint/glass.
        let hidden = is_shadow_only || (mi.hidden && !is_truckpaint && !is_glass);
        mat_is_shadow.push(hidden);

        let is_chrome = eff_lower.contains("chrome")
            || eff_lower.contains("metal")
            || abs.to_ascii_lowercase().contains("chrome")
            || (raw_lower.contains("env_factor") && !is_truckpaint && !is_glass);

        let tex_cand = mi
            .texture
            .clone()
            .or_else(|| extract_raw_mat_tex0(&raw_text));
        let loaded_tex = if hidden {
            None
        } else {
            tex_cand.as_deref().and_then(|t| {
                let norm = if t.starts_with('/') {
                    t.to_string()
                } else {
                    format!("/{t}")
                };
                cache
                    .texture(vfs, &norm)
                    .or_else(|| cache.texture(vfs, t))
                    .map(|tex| {
                        let k = path_hash(&norm);
                        bound_keys.insert(k);
                        SharedTexture { key: k, tex }
                    })
            })
        };
        let has_real_tex = loaded_tex.is_some();

        let mut tint = mi.tint;
        let mut specular = mi.specular;
        let mut shininess = mi.shininess;
        let kind;
        let mut flags = mi.flags & !0x04;

        let mut tex = loaded_tex.or_else(|| Some(fallback_tex.clone()));
        if is_glass {
            kind = FX_DIF;
            tint = [0.05, 0.08, 0.12];
            specular = [0.95, 0.95, 0.95];
            shininess = 96.0;
            flags = 0;
            tex = Some(fallback_tex.clone());
        } else if is_truckpaint {
            kind = FX_DIF;
            tint = [0.58, 0.09, 0.08]; // Classic deep metallic red
            specular = [0.85, 0.85, 0.85];
            shininess = 64.0;
            flags = 0;
        } else if is_chrome {
            kind = FX_DIF;
            tint = [0.78, 0.80, 0.84];
            specular = [1.0, 1.0, 1.0];
            shininess = 88.0;
            flags = 0;
        } else {
            kind = FX_DIF;
            if !has_real_tex {
                tint = match role {
                    MatRole::Tire => [0.10, 0.10, 0.11],
                    MatRole::Rim => {
                        specular = [0.95, 0.95, 0.95];
                        shininess = 72.0;
                        [0.78, 0.80, 0.82]
                    }
                    MatRole::Body => {
                        if tint[0] < 0.05 && tint[1] < 0.05 && tint[2] < 0.05 {
                            [0.45, 0.45, 0.48]
                        } else {
                            tint
                        }
                    }
                };
            }
        }

        materials.push(SharedMaterial {
            key: path_hash(&abs) ^ u64::from(hidden) ^ (u64::from(is_truckpaint) << 1),
            flags: if hidden { mi.flags } else { flags },
            tint,
            texture: tex,
            hidden,
            shading: SharedShading {
                kind,
                layers: [None, None, None],
                nmap_uv: 0,
                add_ambient: mi.add_ambient,
                specular,
                shininess: shininess.max(1.0),
                k: mi.k,
                n: [0, 0],
            },
        });
    }
    if materials.is_empty() {
        let tint = match role {
            MatRole::Tire => [0.10, 0.10, 0.11],
            MatRole::Rim => [0.78, 0.80, 0.82],
            MatRole::Body => [0.58, 0.09, 0.08],
        };
        materials.push(SharedMaterial {
            key: path_hash(pmd_path) ^ 0x55aa,
            flags: 0,
            tint,
            texture: Some(fallback_tex.clone()),
            hidden: false,
            shading: SharedShading::default(),
        });
    }

    // Filter pieces by cab+chassis union visibility and exclude shadow/collision helper parts.
    let mut selected: Vec<&wts_formats::model::Piece> = model
        .pieces
        .iter()
        .filter(|p| {
            if let Some(ref mask) = vis_mask {
                if !mask.get(p.part).copied().unwrap_or(false) {
                    return false;
                }
            }
            let p_tok = model.part_names.get(p.part).copied().unwrap_or(0);
            if is_shadow_part(p_tok) {
                return false;
            }
            if mat_is_shadow.get(p.material).copied().unwrap_or(false) {
                return false;
            }
            true
        })
        .collect();

    if selected.is_empty() {
        selected = model
            .pieces
            .iter()
            .filter(|p| {
                let p_tok = model.part_names.get(p.part).copied().unwrap_or(0);
                !is_shadow_part(p_tok) && !mat_is_shadow.get(p.material).copied().unwrap_or(false)
            })
            .collect();
    }
    if selected.is_empty() {
        return None;
    }

    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in &selected {
        for v in &p.positions {
            min_y = min_y.min(v[1]);
            max_y = max_y.max(v[1]);
        }
    }
    let radius_y = if max_y > min_y {
        0.5 * (max_y - min_y)
    } else {
        0.52
    };

    let inputs: Vec<MeshInput<'_>> = selected
        .iter()
        .map(|p| MeshInput {
            material: p.material as u32,
            part: p.part as u32,
            positions: &p.positions,
            normals: &p.normals,
            uvs: &p.uvs,
            indices: &p.indices,
        })
        .collect();
    let extras_in: Vec<PieceExtra<'_>> = selected
        .iter()
        .map(|p| PieceExtra {
            colors: &p.colors,
            uv1: &p.uv1,
            uv2: &p.uv2,
        })
        .collect();
    let mut mesh = cook_mesh_ex(&inputs, &extras_in);
    let mut extra_offset = 0u32;
    if !mesh.vertices.is_empty() && mesh.extras.len() == mesh.vertices.len() {
        extra_offset = mesh.vertices.len() as u32;
        let e = std::mem::take(&mut mesh.extras);
        mesh.vertices
            .extend(e.into_iter().map(bytemuck::cast::<_, wts_cook::mesh::Vertex>));
    }

    let locators = wts_formats::locator::parse(&pmg_bytes)
        .unwrap_or_default()
        .into_iter()
        .map(|l| (l.name, Vec3::from_array(l.position), l.part))
        .collect();

    Some(CookedPart {
        mesh: Arc::new(mesh),
        materials,
        locators,
        vis_mask,
        extras: extra_offset,
        variant_name,
        bound_tex: bound_keys.len(),
        radius_y,
    })
}

/// Auto-discovers the best drivable truck `.pmd` path inside `/vehicle/truck`.
pub fn find_truck_pmd(vfs: &Vfs) -> Option<String> {
    let preferred = [
        "/vehicle/truck/kenworth.w900/truck.pmd",
        "/vehicle/truck/kenworth_w900/truck.pmd",
        "/vehicle/truck/kenworth.t680/truck.pmd",
        "/vehicle/truck/kenworth_t680/truck.pmd",
        "/vehicle/truck/peterbilt.579/truck.pmd",
        "/vehicle/truck/peterbilt_579/truck.pmd",
        "/vehicle/truck/peterbilt.389/truck.pmd",
        "/vehicle/truck/peterbilt_389/truck.pmd",
    ];
    if let Some(p) = preferred.iter().copied().find(|p| vfs.contains(p)) {
        return Some(p.to_string());
    }
    // Note: Vfs::list returns (files, dirs)!
    let (_, mut dirs) = vfs.list("/vehicle/truck");
    dirs.sort();
    for d in &dirs {
        let cand = format!("/vehicle/truck/{d}/truck.pmd");
        if vfs.contains(&cand) {
            return Some(cand);
        }
    }
    for d in &dirs {
        let dir = format!("/vehicle/truck/{d}");
        if let Some(p) = find_first_with_ext(vfs, &dir, ".pmd", 2) {
            let lower = p.to_ascii_lowercase();
            if !lower.contains("shadow") && !lower.contains("ui_") {
                return Some(p);
            }
        }
    }
    find_first_with_ext(vfs, "/vehicle/truck", ".pmd", 3)
}

fn find_model_in_sii_dir(vfs: &Vfs, def_dir: &str) -> Option<String> {
    let (mut files, _) = vfs.list(def_dir);
    files.sort();
    for f in files.iter().take(12) {
        if !f.ends_with(".sii") {
            continue;
        }
        let path = format!("{def_dir}/{f}");
        let Ok(bytes) = vfs.read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with("model:") || t.starts_with("model :") {
                if let Some(start) = t.find('"') {
                    if let Some(end) = t[start + 1..].find('"') {
                        let m = &t[start + 1..start + 1 + end];
                        if m.ends_with(".pmd") && vfs.contains(m) {
                            return Some(m.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_matching_pmd(vfs: &Vfs, roots: &[&str], keywords: &[&str]) -> Option<String> {
    for root in roots {
        // Note: Vfs::list returns (files, dirs)!
        let (mut files, mut dirs) = vfs.list(root);
        files.sort();
        for f in &files {
            if !f.ends_with(".pmd") {
                continue;
            }
            let lower = f.to_ascii_lowercase();
            if lower.contains("shadow") || lower.contains("ui_") {
                continue;
            }
            if keywords.is_empty() || keywords.iter().any(|k| lower.contains(k)) {
                return Some(format!("{root}/{f}"));
            }
        }
        dirs.sort();
        for d in dirs.iter().take(16) {
            let sub = format!("{root}/{d}");
            let (mut sub_files, _) = vfs.list(&sub);
            sub_files.sort();
            for f in &sub_files {
                if !f.ends_with(".pmd") {
                    continue;
                }
                let lower = f.to_ascii_lowercase();
                if lower.contains("shadow") || lower.contains("ui_") {
                    continue;
                }
                if keywords.is_empty() || keywords.iter().any(|k| lower.contains(k)) {
                    return Some(format!("{sub}/{f}"));
                }
            }
        }
    }
    None
}

/// Discovers ATS 1.32 front/rear tire and rim `.pmd` paths via `def.scs` first, then `vfs.list`.
pub fn find_wheel_pmds(
    vfs: &Vfs,
) -> (Option<String>, Option<String>, Option<String>, Option<String>) {
    let tire_roots = [
        "/vehicle/truck/upgrade/wheel/tire",
        "/vehicle/truck/upgrade/tire",
        "/vehicle/wheel",
    ];
    let rim_roots = [
        "/vehicle/truck/upgrade/wheel/disc",
        "/vehicle/truck/upgrade/wheel/rim",
        "/vehicle/truck/upgrade/rim",
    ];
    let f_tire = find_model_in_sii_dir(vfs, "/def/vehicle/f_tire")
        .or_else(|| find_matching_pmd(vfs, &tire_roots, &["front", "f_"]))
        .or_else(|| find_matching_pmd(vfs, &tire_roots, &[]));
    let r_tire = find_model_in_sii_dir(vfs, "/def/vehicle/r_tire")
        .or_else(|| find_matching_pmd(vfs, &tire_roots, &["rear", "r_"]))
        .or_else(|| f_tire.clone());
    let f_rim = find_model_in_sii_dir(vfs, "/def/vehicle/f_rim")
        .or_else(|| find_model_in_sii_dir(vfs, "/def/vehicle/f_disc"))
        .or_else(|| find_matching_pmd(vfs, &rim_roots, &["front", "f_"]))
        .or_else(|| find_matching_pmd(vfs, &rim_roots, &[]));
    let r_rim = find_model_in_sii_dir(vfs, "/def/vehicle/r_rim")
        .or_else(|| find_model_in_sii_dir(vfs, "/def/vehicle/r_disc"))
        .or_else(|| find_matching_pmd(vfs, &rim_roots, &["rear", "r_"]))
        .or_else(|| f_rim.clone());
    (f_tire, r_tire, f_rim, r_rim)
}

/// Result of assembling the truck and wheel meshes on CPU (no Vulkan required).
pub struct AssembledTruck {
    pub chunk: SharedChunk,
    pub truck_path: String,
    pub variant_name: String,
    pub wheel_paths: (Option<String>, Option<String>, Option<String>, Option<String>),
    pub wheels_loaded: [bool; 4],
    pub wheel_locs: Vec<(Vec3, bool, bool)>,
    pub wheel_radius: f64,
    pub bound_tex: usize,
    pub dyn_draws: usize,
    pub dyn_tris: usize,
    pub hidden_draws: usize,
    pub wheel_instances: Vec<WheelInstance>,
    pub label: String,
    pub wheel_info: String,
}

/// Loads and assembles the truck `.pmd`/`.pmg` plus front/rear tires and rims into a `SharedChunk`.
pub fn assemble_truck_chunk(vfs: &Vfs, cache: &Cache) -> Option<AssembledTruck> {
    let truck_path = find_truck_pmd(vfs)?;
    let truck = cook_pmd_part(vfs, cache, &truck_path, true, MatRole::Body)?;

    // Pick wheel locators belonging to the selected cab+chassis variant mask.
    let mut wheel_locs: Vec<(Vec3, bool, bool)> = Vec::new();
    for (name, pos, part_idx) in &truck.locators {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("wheel_f_") || lower.starts_with("wheel_r_") {
            if let Some(mask) = &truck.vis_mask {
                if !mask.get(*part_idx).copied().unwrap_or(false) {
                    continue;
                }
            }
            let is_front = lower.starts_with("wheel_f_");
            let is_right = pos.x > 0.0;
            wheel_locs.push((*pos, is_front, is_right));
        }
    }
    if wheel_locs.is_empty() {
        wheel_locs = vec![
            (Vec3::new(-1.0707, 0.5060, -3.9747), true, false),
            (Vec3::new(1.0689, 0.5060, -3.9756), true, true),
            (Vec3::new(-0.9589, 0.5060, 2.4501), false, false),
            (Vec3::new(0.9604, 0.5060, 2.4497), false, true),
            (Vec3::new(-0.9589, 0.5060, 3.7943), false, false),
            (Vec3::new(0.9604, 0.5060, 3.7939), false, true),
        ];
    }

    let wheel_paths = find_wheel_pmds(vfs);
    let (ft_path, rt_path, fr_path, rr_path) = &wheel_paths;
    let f_tire = ft_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Tire));
    let r_tire = rt_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Tire));
    let f_rim = fr_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Rim));
    let r_rim = rr_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Rim));

    let wheels_loaded = [
        f_tire.is_some(),
        r_tire.is_some(),
        f_rim.is_some(),
        r_rim.is_some(),
    ];

    let wheel_radius = f_tire
        .as_ref()
        .map_or(0.52, |t| t.radius_y.clamp(0.45, 0.58) as f64);

    let mut meshes = vec![SharedMesh {
        key: path_hash(&truck_path),
        data: truck.mesh.clone(),
    }];
    let mut materials = truck.materials;
    let truck_mat_count = materials.len();
    let mut total_bound_tex = truck.bound_tex;

    let mut push_part = |part: &Option<CookedPart>, key_tag: &str| -> Option<(u32, usize)> {
        let p = part.as_ref()?;
        let mesh_idx = meshes.len() as u32;
        meshes.push(SharedMesh {
            key: path_hash(key_tag),
            data: p.mesh.clone(),
        });
        let mat_base = materials.len();
        materials.extend(p.materials.iter().cloned());
        total_bound_tex += p.bound_tex;
        Some((mesh_idx, mat_base))
    };

    let ft_slot = push_part(&f_tire, ft_path.as_deref().unwrap_or("ftire"));
    let rt_slot = push_part(&r_tire, rt_path.as_deref().unwrap_or("rtire"));
    let fr_slot = push_part(&f_rim, fr_path.as_deref().unwrap_or("frim"));
    let rr_slot = push_part(&r_rim, rr_path.as_deref().unwrap_or("rrim"));

    let inst_cap = 1 + wheel_locs.len() * 2;
    let draw_cap = truck.mesh.submeshes.len() + wheel_locs.len() * 12;
    let mut chunk = SharedChunk::new(meshes, materials, inst_cap, draw_cap);

    let mut dyn_draws = 0usize;
    let mut dyn_tris = 0usize;
    let mut hidden_draws = 0usize;

    let body_inst = chunk.instance([0.0, 0.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
    for (si, sub) in truck.mesh.submeshes.iter().enumerate() {
        let mi = (sub.material as usize).min(truck_mat_count.saturating_sub(1)) as u32;
        let ok = if truck.extras > 0 {
            chunk.draw_extras(0, si as u32, body_inst, mi, truck.extras)
        } else {
            chunk.draw(0, si as u32, body_inst, mi)
        };
        if ok {
            dyn_draws += 1;
            dyn_tris += sub.lods.first().map_or(0, |l| (l.index_count / 3) as usize);
        } else {
            hidden_draws += 1;
        }
    }

    let mut wheel_instances = Vec::new();
    let mut attach_wheel_part = |part: &Option<CookedPart>,
                                 slot: Option<(u32, usize)>,
                                 loc: Vec3,
                                 is_front: bool,
                                 is_right: bool| {
        let (Some(p), Some((wm_idx, mat_base))) = (part.as_ref(), slot) else {
            return;
        };
        let basis = if is_right {
            Mat3::from_rotation_y(std::f32::consts::PI)
        } else {
            Mat3::IDENTITY
        };
        let inst_idx = chunk.instance(loc.to_array(), basis.to_cols_array_2d());
        for (si, sub) in p.mesh.submeshes.iter().enumerate() {
            let local_mi = (sub.material as usize).min(p.materials.len().saturating_sub(1));
            let mi = (mat_base + local_mi) as u32;
            let ok = if p.extras > 0 {
                chunk.draw_extras(wm_idx, si as u32, inst_idx, mi, p.extras)
            } else {
                chunk.draw(wm_idx, si as u32, inst_idx, mi)
            };
            if ok {
                dyn_draws += 1;
                dyn_tris += sub.lods.first().map_or(0, |l| (l.index_count / 3) as usize);
            } else {
                hidden_draws += 1;
            }
        }
        wheel_instances.push(WheelInstance {
            index: inst_idx as usize,
            local: loc,
            is_front,
            is_right,
        });
    };

    for &(loc, is_front, is_right) in &wheel_locs {
        let loc_adj = Vec3::new(loc.x, loc.y.max(wheel_radius as f32 * 0.85), loc.z);
        if is_front {
            attach_wheel_part(&f_tire, ft_slot, loc_adj, true, is_right);
            attach_wheel_part(&f_rim, fr_slot, loc_adj, true, is_right);
        } else {
            attach_wheel_part(&r_tire, rt_slot, loc_adj, false, is_right);
            attach_wheel_part(&r_rim, rr_slot, loc_adj, false, is_right);
        }
    }

    chunk.seal();

    let short_name = truck_path
        .rsplit('/')
        .nth(1)
        .unwrap_or(&truck_path)
        .replace("kenworth_", "")
        .replace("kenworth.", "")
        .replace("peterbilt_", "pete_")
        .replace("peterbilt.", "pete_");
    let wheel_info = format!(
        "{}{}",
        if f_tire.is_some() || r_tire.is_some() { "T" } else { "-" },
        if f_rim.is_some() || r_rim.is_some() { "R" } else { "-" }
    );

    Some(AssembledTruck {
        chunk,
        truck_path,
        variant_name: truck.variant_name,
        wheel_paths,
        wheels_loaded,
        wheel_locs,
        wheel_radius,
        bound_tex: total_bound_tex,
        dyn_draws,
        dyn_tris,
        hidden_draws,
        wheel_instances,
        label: short_name,
        wheel_info,
    })
}

/// Attempts to load an ATS 1.32 truck `.pmd`/`.pmg` (+ front/rear tires & rims) as a
/// dynamic chunk and spawn it at `spawn_pos` with heading `spawn_yaw_deg`.
pub fn try_load_truck(
    vfs: &Vfs,
    cache: &Cache,
    renderer: &mut Renderer,
    spawn_pos: [f64; 3],
    spawn_yaw_deg: f64,
) -> Option<(TruckState, String)> {
    let assembled = assemble_truck_chunk(vfs, cache)?;
    if renderer.add_dynamic(assembled.chunk).is_err() {
        return None;
    }
    // Upload truck geometry/materials/textures immediately so ready_seq <= done_seq on frame 1.
    let _ = renderer.flush_uploads();

    let cy_rad = spawn_yaw_deg.to_radians();
    let state = TruckState {
        pos: spawn_pos,
        yaw_deg: spawn_yaw_deg,
        speed: 0.0,
        steer_rad: 0.0,
        wheel_spin_rad: 0.0,
        chase_pos: [
            spawn_pos[0] - cy_rad.sin() * 13.5,
            spawn_pos[1] + 4.6,
            spawn_pos[2] + cy_rad.cos() * 13.5,
        ],
        chase_yaw_deg: spawn_yaw_deg,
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
        cam_mode: 1, // start in DRIVE mode when truck loads
    };
    renderer.set_dynamic_pose(state.pos, state.rotation_quat().to_array());
    let note = state.debug_tag(state.chase_pos);
    Some((state, note))
}

/// Packs the player Kenworth W900 (+6 wheels) together with an optional coupled ATS 1.32 trailer
/// and up to `ai_count` road-lane AI vehicles inside a single `SharedChunk` (one draw batch for Mali).
pub fn assemble_fleet_chunk(
    vfs: &Vfs,
    cache: &Cache,
    ground: &RoadGround,
    truck_pos: [f64; 3],
    truck_yaw_deg: f64,
    trailer_coupled: bool,
    ai_count: usize,
) -> Option<(
    AssembledTruck,
    Option<crate::world_systems::TrailerState>,
    Vec<crate::world_systems::AiAgent>,
)> {
    let truck_path = find_truck_pmd(vfs)?;
    let truck = cook_pmd_part(vfs, cache, &truck_path, true, MatRole::Body)?;

    let mut wheel_locs: Vec<(Vec3, bool, bool)> = Vec::new();
    for (name, pos, part_idx) in &truck.locators {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("wheel_f_") || lower.starts_with("wheel_r_") {
            if let Some(mask) = &truck.vis_mask {
                if !mask.get(*part_idx).copied().unwrap_or(false) {
                    continue;
                }
            }
            let is_front = lower.starts_with("wheel_f_");
            let is_right = pos.x > 0.0;
            wheel_locs.push((*pos, is_front, is_right));
        }
    }
    if wheel_locs.is_empty() {
        wheel_locs = vec![
            (Vec3::new(-1.0707, 0.5060, -3.9747), true, false),
            (Vec3::new(1.0689, 0.5060, -3.9756), true, true),
            (Vec3::new(-0.9589, 0.5060, 2.4501), false, false),
            (Vec3::new(0.9604, 0.5060, 2.4497), false, true),
            (Vec3::new(-0.9589, 0.5060, 3.7943), false, false),
            (Vec3::new(0.9604, 0.5060, 3.7939), false, true),
        ];
    }

    let wheel_paths = find_wheel_pmds(vfs);
    let (ft_path, rt_path, fr_path, rr_path) = &wheel_paths;
    let f_tire = ft_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Tire));
    let r_tire = rt_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Tire));
    let f_rim = fr_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Rim));
    let r_rim = rr_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Rim));

    let trailer_path = crate::world_systems::find_trailer_pmd(vfs);
    let trailer_part = trailer_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Body));

    let ai_path = if ai_count > 0 {
        crate::world_systems::find_ai_pmd(vfs)
    } else {
        None
    };
    let ai_part = ai_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Body));

    let wheels_loaded = [
        f_tire.is_some(),
        r_tire.is_some(),
        f_rim.is_some(),
        r_rim.is_some(),
    ];
    let wheel_radius = f_tire
        .as_ref()
        .map_or(0.52, |t| t.radius_y.clamp(0.45, 0.58) as f64);

    let mut meshes = vec![SharedMesh {
        key: path_hash(&truck_path),
        data: truck.mesh.clone(),
    }];
    let mut materials = truck.materials;
    let truck_mat_count = materials.len();
    let mut total_bound_tex = truck.bound_tex;

    let mut push_part = |part: &Option<CookedPart>, key_tag: &str| -> Option<(u32, usize)> {
        let p = part.as_ref()?;
        let mesh_idx = meshes.len() as u32;
        meshes.push(SharedMesh {
            key: path_hash(key_tag),
            data: p.mesh.clone(),
        });
        let mat_base = materials.len();
        materials.extend(p.materials.iter().cloned());
        total_bound_tex += p.bound_tex;
        Some((mesh_idx, mat_base))
    };

    let ft_slot = push_part(&f_tire, ft_path.as_deref().unwrap_or("ftire"));
    let rt_slot = push_part(&r_tire, rt_path.as_deref().unwrap_or("rtire"));
    let fr_slot = push_part(&f_rim, fr_path.as_deref().unwrap_or("frim"));
    let rr_slot = push_part(&r_rim, rr_path.as_deref().unwrap_or("rrim"));
    let tr_slot = push_part(&trailer_part, trailer_path.as_deref().unwrap_or("trailer"));
    let ai_slot = push_part(&ai_part, ai_path.as_deref().unwrap_or("ai_car"));

    let actual_ai = if ai_part.is_some() {
        ai_count.min(8)
    } else {
        0
    };
    let inst_cap = 1 + wheel_locs.len() * 2 + usize::from(trailer_part.is_some()) + actual_ai;
    let draw_cap = truck.mesh.submeshes.len()
        + wheel_locs.len() * 12
        + trailer_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + actual_ai * ai_part.as_ref().map_or(0, |p| p.mesh.submeshes.len());
    let mut chunk = SharedChunk::new(meshes, materials, inst_cap, draw_cap);

    let mut dyn_draws = 0usize;
    let mut dyn_tris = 0usize;
    let mut hidden_draws = 0usize;

    let body_inst = chunk.instance([0.0, 0.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
    for (si, sub) in truck.mesh.submeshes.iter().enumerate() {
        let mi = (sub.material as usize).min(truck_mat_count.saturating_sub(1)) as u32;
        let ok = if truck.extras > 0 {
            chunk.draw_extras(0, si as u32, body_inst, mi, truck.extras)
        } else {
            chunk.draw(0, si as u32, body_inst, mi)
        };
        if ok {
            dyn_draws += 1;
            dyn_tris += sub.lods.first().map_or(0, |l| (l.index_count / 3) as usize);
        } else {
            hidden_draws += 1;
        }
    }

    let mut wheel_instances = Vec::new();
    let mut attach_wheel_part = |part: &Option<CookedPart>,
                                 slot: Option<(u32, usize)>,
                                 loc: Vec3,
                                 is_front: bool,
                                 is_right: bool| {
        let (Some(p), Some((wm_idx, mat_base))) = (part.as_ref(), slot) else {
            return;
        };
        let basis = if is_right {
            Mat3::from_rotation_y(std::f32::consts::PI)
        } else {
            Mat3::IDENTITY
        };
        let inst_idx = chunk.instance(loc.to_array(), basis.to_cols_array_2d());
        for (si, sub) in p.mesh.submeshes.iter().enumerate() {
            let local_mi = (sub.material as usize).min(p.materials.len().saturating_sub(1));
            let mi = (mat_base + local_mi) as u32;
            let ok = if p.extras > 0 {
                chunk.draw_extras(wm_idx, si as u32, inst_idx, mi, p.extras)
            } else {
                chunk.draw(wm_idx, si as u32, inst_idx, mi)
            };
            if ok {
                dyn_draws += 1;
                dyn_tris += sub.lods.first().map_or(0, |l| (l.index_count / 3) as usize);
            } else {
                hidden_draws += 1;
            }
        }
        wheel_instances.push(WheelInstance {
            index: inst_idx as usize,
            local: loc,
            is_front,
            is_right,
        });
    };

    for &(loc, is_front, is_right) in &wheel_locs {
        let loc_adj = Vec3::new(loc.x, loc.y.max(wheel_radius as f32 * 0.85), loc.z);
        if is_front {
            attach_wheel_part(&f_tire, ft_slot, loc_adj, true, is_right);
            attach_wheel_part(&f_rim, fr_slot, loc_adj, true, is_right);
        } else {
            attach_wheel_part(&r_tire, rt_slot, loc_adj, false, is_right);
            attach_wheel_part(&r_rim, rr_slot, loc_adj, false, is_right);
        }
    }

    let mut trailer_state = None;
    if let (Some(tp), Some((tm_idx, t_mat_base)), Some(t_path)) =
        (trailer_part.as_ref(), tr_slot, trailer_path)
    {
        let init_pos = if trailer_coupled {
            [0.0, 0.0, 7.2]
        } else {
            [0.0, -500.0, 0.0]
        };
        let t_inst = chunk.instance(init_pos, Mat3::IDENTITY.to_cols_array_2d());
        for (si, sub) in tp.mesh.submeshes.iter().enumerate() {
            let local_mi = (sub.material as usize).min(tp.materials.len().saturating_sub(1));
            let mi = (t_mat_base + local_mi) as u32;
            let _ = if tp.extras > 0 {
                chunk.draw_extras(tm_idx, si as u32, t_inst, mi, tp.extras)
            } else {
                chunk.draw(tm_idx, si as u32, t_inst, mi)
            };
        }
        trailer_state = Some(crate::world_systems::TrailerState {
            instance_index: t_inst as usize,
            path: t_path,
            yaw_deg: truck_yaw_deg,
            hitch_local: Vec3::new(0.0, 0.0, 2.85),
            trailer_len: 10.5,
            coupled: trailer_coupled,
        });
    }

    let mut ai_agents = Vec::new();
    if let (Some(ap), Some((am_idx, a_mat_base))) = (ai_part.as_ref(), ai_slot) {
        if actual_ai > 0 {
            ai_agents = crate::world_systems::spawn_ai_agents(actual_ai, ground, truck_pos, 0);
            for ag in &mut ai_agents {
                let a_inst = chunk.instance([0.0, -500.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
                ag.instance_index = a_inst as usize;
                for (si, sub) in ap.mesh.submeshes.iter().enumerate() {
                    let local_mi =
                        (sub.material as usize).min(ap.materials.len().saturating_sub(1));
                    let mi = (a_mat_base + local_mi) as u32;
                    let _ = if ap.extras > 0 {
                        chunk.draw_extras(am_idx, si as u32, a_inst, mi, ap.extras)
                    } else {
                        chunk.draw(am_idx, si as u32, a_inst, mi)
                    };
                }
            }
        }
    }

    chunk.seal();

    let short_name = truck_path
        .rsplit('/')
        .nth(1)
        .unwrap_or(&truck_path)
        .replace("kenworth_", "")
        .replace("kenworth.", "")
        .replace("peterbilt_", "pete_")
        .replace("peterbilt.", "pete_");
    let wheel_info = format!(
        "{}{}",
        if f_tire.is_some() || r_tire.is_some() {
            "T"
        } else {
            "-"
        },
        if f_rim.is_some() || r_rim.is_some() {
            "R"
        } else {
            "-"
        }
    );

    Some((
        AssembledTruck {
            chunk,
            truck_path,
            variant_name: truck.variant_name,
            wheel_paths,
            wheels_loaded,
            wheel_locs,
            wheel_radius,
            bound_tex: total_bound_tex,
            dyn_draws,
            dyn_tris,
            hidden_draws,
            wheel_instances,
            label: short_name,
            wheel_info,
        },
        trailer_state,
        ai_agents,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_ground_picks_nearest_segment_and_tangent() {
        let g = RoadGround {
            segs: vec![
                RoadSeg {
                    a: [0.0, 10.0, 0.0],
                    b: [0.0, 12.0, -40.0],
                    mid: [0.0, 11.0, -20.0],
                    yaw_deg: 0.0,
                },
                RoadSeg {
                    a: [100.0, 20.0, 0.0],
                    b: [140.0, 20.0, 0.0],
                    mid: [120.0, 20.0, 0.0],
                    yaw_deg: 90.0,
                },
            ],
            fallback_nodes: Vec::new(),
        };
        let (pos, yaw) = g.pick_spawn([5.0, 15.0, -18.0]).unwrap();
        assert_eq!(pos, [0.0, 11.0, -20.0]);
        assert!((yaw - 0.0).abs() < 1e-6);
        let y = g.sample_y(0.0, -10.0, 0.0);
        assert!((y - 10.5).abs() < 1e-5);
    }
}
