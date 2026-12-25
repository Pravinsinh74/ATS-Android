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

    /// Emits truck pose + nearby road segments in compact wire format for the Android GPS minimap:
    /// `tx,tz,tyaw|x0,z0,x1,z1;x0,z0,x1,z1;...`
    pub fn minimap_payload(&self, truck_pos: [f64; 3], truck_yaw_deg: f64, radius: f64, max_segs: usize) -> String {
        use std::fmt::Write;
        let r2 = radius * radius;
        let mut out = String::with_capacity(2048);
        let _ = write!(out, "{:.1},{:.1},{:.1}|", truck_pos[0], truck_pos[2], truck_yaw_deg);
        let mut emitted = 0usize;
        for seg in &self.segs {
            let dx = seg.mid[0] - truck_pos[0];
            let dz = seg.mid[2] - truck_pos[2];
            if dx * dx + dz * dz > r2 {
                continue;
            }
            if emitted > 0 {
                out.push(';');
            }
            let _ = write!(
                out,
                "{:.0},{:.0},{:.0},{:.0}",
                seg.a[0] - truck_pos[0],
                seg.a[2] - truck_pos[2],
                seg.b[0] - truck_pos[0],
                seg.b[2] - truck_pos[2]
            );
            emitted += 1;
            if emitted >= max_segs {
                break;
            }
        }
        out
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
    pub cab_eye_local: Vec3,
    pub steer_sens: f64,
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

    /// Driver-eye camera positioned inside the cab using the aligned `interior` locator.
    pub fn cab_camera(&self, look_yaw_deg: f64, look_pitch_deg: f64) -> ([f64; 3], f64, f64) {
        let local_eye = self.cab_eye_local;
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
        self.step_with_trailer(dt, ground, renderer, false);
    }

    pub fn step_with_trailer(
        &mut self,
        dt: f64,
        ground: &RoadGround,
        renderer: &mut Renderer,
        trailer_coupled: bool,
    ) {
        let dt = dt.clamp(0.0, 0.05);
        let throttle = self.throttle.clamp(0.0, 1.0) as f64;
        let brake = self.brake.clamp(0.0, 1.0) as f64;
        // Speed-sensitive steering lock + progressive input curve (smooth highway control, no snapping).
        let sens = self.steer_sens.clamp(0.4, 1.8);
        let max_steer_deg = (30.0 / (1.0 + self.speed.abs() * 0.045)).clamp(9.0, 30.0);
        let raw_s = self.steer_in.clamp(-1.0, 1.0) as f64;
        let curved_s = raw_s.signum() * raw_s.abs().powf(1.35);
        let steer_target = curved_s * max_steer_deg.to_radians();

        let steer_rate = if self.steer_in.abs() > 0.05 {
            (2.0 * sens).clamp(0.8, 4.0)
        } else {
            3.2
        };
        let diff = steer_target - self.steer_rad;
        self.steer_rad += diff * (1.0 - (-steer_rate * dt).exp());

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

        // Smooth third-person chase camera: pull further back & higher when tanker trailer is coupled.
        let (back_dist, cam_height) = if trailer_coupled {
            (18.5, 6.2)
        } else {
            (13.5, 4.6)
        };
        let yaw_diff = ((self.yaw_deg - self.chase_yaw_deg + 540.0).rem_euclid(360.0)) - 180.0;
        self.chase_yaw_deg = (self.chase_yaw_deg + yaw_diff * (6.0 * dt).min(1.0)).rem_euclid(360.0);
        let cy_rad = self.chase_yaw_deg.to_radians();
        let goal = [
            self.pos[0] - cy_rad.sin() * back_dist,
            self.pos[1] + cam_height,
            self.pos[2] + cy_rad.cos() * back_dist,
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
    pub(crate) glass_mats: Vec<bool>,
    pub(crate) locators: Vec<(String, Vec3, usize)>,
    pub(crate) vis_mask: Option<Vec<bool>>,
    pub(crate) extras: u32,
    pub(crate) variant_name: String,
    pub(crate) bound_tex: usize,
    pub(crate) radius_y: f32,
    pub(crate) bbox_min: Vec3,
    pub(crate) bbox_max: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatRole {
    Body,
    Tire,
    Rim,
    Interior,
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
    let mut glass_mats = Vec::with_capacity(look_mats.len());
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
        // For interior models, hide glass panes so the driver looks cleanly out over the hood.
        let hidden = is_shadow_only
            || (role == MatRole::Interior && is_glass)
            || (mi.hidden && !is_truckpaint && !is_glass);
        let tex_cand = mi
            .texture
            .clone()
            .or_else(|| extract_raw_mat_tex0(&raw_text));
        let tex_lower = tex_cand
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let hide_in_cab = is_glass
            || (role == MatRole::Body
                && (tex_lower.contains("interior_clr") || tex_lower.contains("wpass")));
        mat_is_shadow.push(hidden);
        glass_mats.push(hide_in_cab);

        let is_chrome = eff_lower.contains("chrome")
            || eff_lower.contains("metal")
            || abs.to_ascii_lowercase().contains("chrome")
            || (raw_lower.contains("env_factor") && !is_truckpaint && !is_glass);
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
                    MatRole::Body | MatRole::Interior => {
                        if tint[0] < 0.05 && tint[1] < 0.05 && tint[2] < 0.05 {
                            if role == MatRole::Interior {
                                [0.58, 0.56, 0.54]
                            } else {
                                [0.45, 0.45, 0.48]
                            }
                        } else {
                            tint
                        }
                    }
                };
            }
        }

        let add_ambient = if role == MatRole::Interior {
            mi.add_ambient.max(0.85)
        } else {
            mi.add_ambient
        };

        materials.push(SharedMaterial {
            key: path_hash(&abs)
                ^ u64::from(hidden)
                ^ (u64::from(is_truckpaint) << 1)
                ^ (u64::from(role == MatRole::Interior) << 2),
            flags: if hidden { mi.flags } else { flags },
            tint,
            texture: tex,
            hidden,
            shading: SharedShading {
                kind,
                layers: [None, None, None],
                nmap_uv: 0,
                add_ambient,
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
            MatRole::Interior => [0.58, 0.56, 0.54],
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

    let mut bbox_min = Vec3::splat(f32::MAX);
    let mut bbox_max = Vec3::splat(f32::MIN);
    for p in &selected {
        for v in &p.positions {
            bbox_min = bbox_min.min(Vec3::from_array(*v));
            bbox_max = bbox_max.max(Vec3::from_array(*v));
        }
    }
    if bbox_min.x > bbox_max.x {
        bbox_min = Vec3::ZERO;
        bbox_max = Vec3::ZERO;
    }
    let radius_y = if bbox_max.y > bbox_min.y {
        0.5 * (bbox_max.y - bbox_min.y)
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
        glass_mats,
        locators,
        vis_mask,
        extras: extra_offset,
        variant_name,
        bound_tex: bound_keys.len(),
        radius_y,
        bbox_min,
        bbox_max,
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

/// Resolves a specific truck ID (e.g. `kenworth_w900`, `peterbilt_389`) to its `truck.pmd`,
/// falling back cleanly to `find_truck_pmd` if the requested truck is missing.
pub fn find_truck_pmd_by_id(vfs: &Vfs, truck_id: &str) -> Option<String> {
    let clean = truck_id.trim();
    if !clean.is_empty() {
        let under = clean.replace('.', "_");
        let dot = clean.replace('_', ".");
        for cand in [
            format!("/vehicle/truck/{clean}/truck.pmd"),
            format!("/vehicle/truck/{under}/truck.pmd"),
            format!("/vehicle/truck/{dot}/truck.pmd"),
        ] {
            if vfs.contains(&cand) {
                return Some(cand);
            }
        }
    }
    find_truck_pmd(vfs)
}

/// Discovers an ATS 1.32 3D steering wheel `.pmd` for the given truck directory.
pub fn find_steering_wheel_pmd(vfs: &Vfs, truck_dir: &str) -> Option<String> {
    let short = truck_dir
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("kenworth_w900");
    let dot = short.replace('_', ".");
    let under = short.replace('.', "_");
    let direct = [
        format!("/vehicle/truck/upgrade/steering_w/{short}/standard.pmd"),
        format!("/vehicle/truck/upgrade/steering_w/{under}/standard.pmd"),
        format!("/vehicle/truck/upgrade/steering_w/{dot}/standard.pmd"),
        format!("/vehicle/truck/upgrade/steering_w/{short}/wood.pmd"),
        format!("/vehicle/truck/upgrade/steering_w/{under}/wood.pmd"),
        format!("/vehicle/truck/upgrade/steering_w/{dot}/wood.pmd"),
        format!("{truck_dir}/interior/steering_w.pmd"),
        format!("{truck_dir}/interior/swheel.pmd"),
    ];
    if let Some(p) = direct.into_iter().find(|p| vfs.contains(p)) {
        return Some(p);
    }
    for root in [
        format!("/vehicle/truck/upgrade/steering_w/{short}"),
        format!("/vehicle/truck/upgrade/steering_w/{under}"),
        format!("/vehicle/truck/upgrade/steering_w/{dot}"),
        "/vehicle/truck/upgrade/steering_w".to_string(),
    ] {
        if let Some(p) = find_first_with_ext(vfs, &root, ".pmd", 2) {
            let lower = p.to_ascii_lowercase();
            if !lower.contains("shadow") && !lower.contains("ui_") {
                return Some(p);
            }
        }
    }
    None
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
    assemble_truck_chunk_for_id(vfs, cache, "")
}

/// Loads and assembles the requested truck ID (e.g. `kenworth_t680`, `peterbilt_389`,
/// `peterbilt_579`, `kenworth_w900`) plus front/rear tires and rims into a `SharedChunk`.
pub fn assemble_truck_chunk_for_id(vfs: &Vfs, cache: &Cache, truck_id: &str) -> Option<AssembledTruck> {
    let truck_path = find_truck_pmd_by_id(vfs, truck_id)?;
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
        cab_eye_local: Vec3::new(-0.388, 2.443, -1.658),
        steer_sens: 1.0,
    };
    renderer.set_dynamic_pose(state.pos, state.rotation_quat().to_array());
    let note = state.debug_tag(state.chase_pos);
    Some((state, note))
}

/// Result of packing the truck, wheels, exterior glass toggle, interior cab, trailer, and AI traffic.
pub struct FleetAssembly {
    pub truck: AssembledTruck,
    pub trailer: Option<crate::world_systems::TrailerState>,
    pub ai_agents: Vec<crate::world_systems::AiAgent>,
    pub glass_inst: Option<usize>,
    pub cab_interior_inst: Option<usize>,
    pub cab_interior_offset: Vec3,
    pub cab_eye_local: Vec3,
    pub cab_diag: String,
    pub cab_tag: &'static str,
    pub swheel_inst: Option<usize>,
    pub swheel_local: Vec3,
    pub swheel_path: Option<String>,
    pub swheel_flat_xz: bool,
}

/// Computes `(interior_offset, eye_local, diag)` matching `interior/model.pmd`'s coordinate space
/// to the exterior truck's `interior` locator (defaulting to W900 `(-0.388, 2.443, -1.658)`).
pub fn align_interior_to_cab(
    truck_locators: &[(String, Vec3, usize)],
    int_bbox_min: Vec3,
    int_bbox_max: Vec3,
    has_interior: bool,
) -> (Vec3, Vec3, String) {
    let interior_loc = truck_locators
        .iter()
        .find(|(n, _, _)| n == "interior")
        .map(|(_, p, _)| *p)
        .unwrap_or(Vec3::new(-0.388, 2.443, -1.658));

    if !has_interior {
        let diag = format!(
            "cab_loc=({:.2},{:.2},{:.2}) int=none eye=({:.2},{:.2},{:.2})",
            interior_loc.x,
            interior_loc.y,
            interior_loc.z,
            interior_loc.x,
            interior_loc.y,
            interior_loc.z
        );
        return (Vec3::ZERO, interior_loc, diag);
    }

    // In SCS games, interior/model.pmd is authored with its origin (0,0,0) at the `interior` locator
    // (driver head/eye position), so its bbox wraps Y=0 (roughly -1.0..+0.6). If an interior ever
    // sits entirely in chassis space (min_y > 0.5 && max_y > 2.0), avoid double-shifting it.
    let in_chassis_space = int_bbox_min.y > 0.5 && int_bbox_max.y > 2.0;
    let offset = if in_chassis_space {
        Vec3::ZERO
    } else {
        interior_loc
    };
    let eye = if in_chassis_space {
        interior_loc
    } else {
        // Place camera at the driver eye point inside the aligned interior space (slightly forward
        // if needed so the headrest/seatback never clips).
        interior_loc
    };
    let diag = format!(
        "cab_bb=({:.2},{:.2},{:.2})..({:.2},{:.2},{:.2}) off=({:.2},{:.2},{:.2}) eye=({:.2},{:.2},{:.2})",
        int_bbox_min.x,
        int_bbox_min.y,
        int_bbox_min.z,
        int_bbox_max.x,
        int_bbox_max.y,
        int_bbox_max.z,
        offset.x,
        offset.y,
        offset.z,
        eye.x,
        eye.y,
        eye.z
    );
    (offset, eye, diag)
}

/// Inspects the W900 `interior` locator and `interior/model.pmd` bounding box for `Copy Report`.
pub fn inspect_cab_alignment(vfs: &Vfs) -> String {
    let Some(truck_path) = find_truck_pmd(vfs) else {
        return "CAB_ALIGN: no truck.pmd".to_string();
    };
    let pmg_path = format!("{}.pmg", truck_path.strip_suffix(".pmd").unwrap_or(&truck_path));
    let locators: Vec<(String, Vec3, usize)> = vfs
        .read(&pmg_path)
        .ok()
        .and_then(|b| wts_formats::locator::parse(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|l| (l.name, Vec3::from_array(l.position), l.part))
        .collect();

    let int_path = [
        "/vehicle/truck/kenworth_w900/interior/model.pmd",
        "/vehicle/truck/kenworth.w900/interior/model.pmd",
    ]
    .into_iter()
    .find(|p| vfs.contains(p));

    let (bb_min, bb_max, has_int) = if let Some(ip) = int_path {
        let stem = ip.strip_suffix(".pmd").unwrap_or(ip);
        let parsed = vfs
            .read(ip)
            .ok()
            .zip(vfs.read(&format!("{stem}.pmg")).ok())
            .and_then(|(pmd, pmg)| Model::parse(ip, &pmd, &pmg).ok());
        if let Some(m) = parsed {
            let mut mn = Vec3::splat(f32::MAX);
            let mut mx = Vec3::splat(f32::MIN);
            for p in &m.pieces {
                for v in &p.positions {
                    mn = mn.min(Vec3::from_array(*v));
                    mx = mx.max(Vec3::from_array(*v));
                }
            }
            if mn.x <= mx.x {
                (mn, mx, true)
            } else {
                (Vec3::ZERO, Vec3::ZERO, false)
            }
        } else {
            (Vec3::ZERO, Vec3::ZERO, false)
        }
    } else {
        (Vec3::ZERO, Vec3::ZERO, false)
    };
    let (_, _, diag) = align_interior_to_cab(&locators, bb_min, bb_max, has_int);
    format!("CAB_ALIGN: {diag}")
}

/// Packs the selected player truck (+6 wheels) together with toggleable exterior glass,
/// cab interior (`interior/model.pmd` + `anim.pmd`), 3D steering wheel, optional coupled
/// ATS 1.32 trailer, and up to `ai_count` road-lane AI vehicles inside a single `SharedChunk`.
pub fn assemble_fleet_chunk(
    vfs: &Vfs,
    cache: &Cache,
    ground: &RoadGround,
    truck_pos: [f64; 3],
    truck_yaw_deg: f64,
    trailer_coupled: bool,
    ai_count: usize,
) -> Option<FleetAssembly> {
    assemble_fleet_chunk_for_truck(
        vfs,
        cache,
        ground,
        truck_pos,
        truck_yaw_deg,
        trailer_coupled,
        ai_count,
        "",
    )
}

#[allow(clippy::too_many_arguments)]
pub fn assemble_fleet_chunk_for_truck(
    vfs: &Vfs,
    cache: &Cache,
    ground: &RoadGround,
    truck_pos: [f64; 3],
    truck_yaw_deg: f64,
    trailer_coupled: bool,
    ai_count: usize,
    truck_id: &str,
) -> Option<FleetAssembly> {
    let truck_path = find_truck_pmd_by_id(vfs, truck_id)?;
    let truck_dir = truck_path
        .rsplit_once('/')
        .map(|(d, _)| d)
        .unwrap_or("/vehicle/truck/kenworth_w900");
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

    // Load truck-specific interior/model.pmd (and interior/anim.pmd) for CAB view with boosted ambient lighting.
    let int_model_owned = [
        format!("{truck_dir}/interior/model.pmd"),
        "/vehicle/truck/kenworth_w900/interior/model.pmd".to_string(),
        "/vehicle/truck/kenworth.w900/interior/model.pmd".to_string(),
    ]
    .into_iter()
    .find(|p| vfs.contains(p));
    let int_anim_owned = [
        format!("{truck_dir}/interior/anim.pmd"),
        "/vehicle/truck/kenworth_w900/interior/anim.pmd".to_string(),
        "/vehicle/truck/kenworth.w900/interior/anim.pmd".to_string(),
    ]
    .into_iter()
    .find(|p| vfs.contains(p));
    let int_model_part = int_model_owned
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Interior));
    let int_anim_part = int_anim_owned
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Interior));
    let cab_tag = match (int_model_part.is_some(), int_anim_part.is_some()) {
        (true, true) => "model+anim",
        (true, false) => "model",
        (false, true) => "anim",
        (false, false) => "ext",
    };
    let has_interior = int_model_part.is_some() || int_anim_part.is_some();
    let mut int_bb_min = Vec3::splat(f32::MAX);
    let mut int_bb_max = Vec3::splat(f32::MIN);
    for p in [&int_model_part, &int_anim_part].into_iter().flatten() {
        int_bb_min = int_bb_min.min(p.bbox_min);
        int_bb_max = int_bb_max.max(p.bbox_max);
    }
    if int_bb_min.x > int_bb_max.x {
        int_bb_min = Vec3::ZERO;
        int_bb_max = Vec3::ZERO;
    }
    let (cab_interior_offset, cab_eye_local, cab_diag) =
        align_interior_to_cab(&truck.locators, int_bb_min, int_bb_max, has_interior);

    let int_model_slot = push_part(&int_model_part, int_model_owned.as_deref().unwrap_or("int_model"));
    let int_anim_slot = push_part(&int_anim_part, int_anim_owned.as_deref().unwrap_or("int_anim"));

    // Discover and load 3D steering wheel accessory mesh for CAB view.
    let swheel_path = if has_interior {
        find_steering_wheel_pmd(vfs, truck_dir)
    } else {
        None
    };
    let swheel_part = swheel_path
        .as_deref()
        .and_then(|p| cook_pmd_part(vfs, cache, p, false, MatRole::Interior));
    // SCS steering wheel accessories are typically authored lying flat in XZ (Y-up hub axis).
    // Check if Y is the thinnest axis so we always stand the wheel upright facing the driver (~22° tilt).
    let swheel_flat_xz = swheel_part.as_ref().map_or(true, |swp| {
        let ext = swp.bbox_max - swp.bbox_min;
        ext.y <= ext.x && ext.y <= ext.z
    });
    let swheel_local = int_model_part
        .as_ref()
        .and_then(|im| {
            im.locators
                .iter()
                .find(|(n, _, _)| n == "steering_w" || n == "swheel")
                .map(|(_, p, _)| *p)
        })
        .unwrap_or(Vec3::new(0.0, -0.45, -0.58));
    let swheel_slot = push_part(&swheel_part, swheel_path.as_deref().unwrap_or("swheel"));

    let has_ext_glass = truck.mesh.submeshes.iter().any(|sub| {
        truck
            .glass_mats
            .get(sub.material as usize)
            .copied()
            .unwrap_or(false)
    });

    let actual_ai = if ai_part.is_some() {
        ai_count.min(10)
    } else {
        0
    };
    let inst_cap = 1
        + usize::from(has_ext_glass)
        + usize::from(has_interior)
        + usize::from(swheel_part.is_some())
        + wheel_locs.len() * 2
        + usize::from(trailer_part.is_some())
        + actual_ai;
    let draw_cap = truck.mesh.submeshes.len()
        + int_model_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + int_anim_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + swheel_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + wheel_locs.len() * 12
        + trailer_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + actual_ai * ai_part.as_ref().map_or(0, |p| p.mesh.submeshes.len());
    let mut chunk = SharedChunk::new(meshes, materials, inst_cap, draw_cap);

    let mut dyn_draws = 0usize;
    let mut dyn_tris = 0usize;
    let mut hidden_draws = 0usize;

    let body_inst = chunk.instance([0.0, 0.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
    let glass_inst_idx = if has_ext_glass {
        Some(chunk.instance([0.0, 0.0, 0.0], Mat3::IDENTITY.to_cols_array_2d()))
    } else {
        None
    };
    for (si, sub) in truck.mesh.submeshes.iter().enumerate() {
        let mi = (sub.material as usize).min(truck_mat_count.saturating_sub(1)) as u32;
        let is_glass = truck
            .glass_mats
            .get(sub.material as usize)
            .copied()
            .unwrap_or(false);
        let inst = if is_glass {
            glass_inst_idx.unwrap_or(body_inst)
        } else {
            body_inst
        };
        let ok = if truck.extras > 0 {
            chunk.draw_extras(0, si as u32, inst, mi, truck.extras)
        } else {
            chunk.draw(0, si as u32, inst, mi)
        };
        if ok {
            dyn_draws += 1;
            dyn_tris += sub.lods.first().map_or(0, |l| (l.index_count / 3) as usize);
        } else {
            hidden_draws += 1;
        }
    }

    // Attach interior model + anim on a dedicated instance (hidden in CHASE/FREE, shown in CAB).
    let cab_interior_inst = if has_interior {
        let ci = chunk.instance([0.0, -500.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
        for (part, slot) in [
            (&int_model_part, int_model_slot),
            (&int_anim_part, int_anim_slot),
        ] {
            if let (Some(p), Some((pm_idx, mat_base))) = (part.as_ref(), slot) {
                for (si, sub) in p.mesh.submeshes.iter().enumerate() {
                    let local_mi = (sub.material as usize).min(p.materials.len().saturating_sub(1));
                    let mi = (mat_base + local_mi) as u32;
                    let _ = if p.extras > 0 {
                        chunk.draw_extras(pm_idx, si as u32, ci, mi, p.extras)
                    } else {
                        chunk.draw(pm_idx, si as u32, ci, mi)
                    };
                }
            }
        }
        Some(ci as usize)
    } else {
        None
    };

    // Attach 3D steering wheel on its own instance so it rotates smoothly with steering angle in CAB view.
    let swheel_inst = if let (Some(swp), Some((sm_idx, s_mat_base))) =
        (swheel_part.as_ref(), swheel_slot)
    {
        let si_inst = chunk.instance([0.0, -500.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
        for (si, sub) in swp.mesh.submeshes.iter().enumerate() {
            let local_mi = (sub.material as usize).min(swp.materials.len().saturating_sub(1));
            let mi = (s_mat_base + local_mi) as u32;
            let _ = if swp.extras > 0 {
                chunk.draw_extras(sm_idx, si as u32, si_inst, mi, swp.extras)
            } else {
                chunk.draw(sm_idx, si as u32, si_inst, mi)
            };
        }
        Some(si_inst as usize)
    } else {
        None
    };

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

    Some(FleetAssembly {
        truck: AssembledTruck {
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
        trailer: trailer_state,
        ai_agents,
        glass_inst: glass_inst_idx.map(|i| i as usize),
        cab_interior_inst,
        cab_interior_offset,
        cab_eye_local,
        cab_diag,
        cab_tag,
        swheel_inst,
        swheel_local,
        swheel_path,
        swheel_flat_xz,
    })
}

/// Computes the 3x3 rotation matrix that stands the steering wheel upright facing the driver
/// (tilted ~22° from vertical like a truck steering column) and rotates smoothly around its column axis.
pub fn steering_wheel_basis(flat_xz: bool, wheel_ang_rad: f32) -> Mat3 {
    if flat_xz {
        // Mesh lies flat in XZ (hub axis = +Y): pitch +90° - 22° around X so it faces the driver,
        // then spin cleanly around its local Y column axis.
        let tilt = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.38);
        let spin = Quat::from_rotation_y(-wheel_ang_rad);
        Mat3::from_quat(tilt * spin)
    } else {
        // Mesh is already upright facing Z: tilt -22° around X and spin around Z.
        let tilt = Quat::from_rotation_x(-0.38);
        let spin = Quat::from_rotation_z(-wheel_ang_rad);
        Mat3::from_quat(tilt * spin)
    }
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

    #[test]
    fn align_interior_to_cab_uses_interior_locator_for_eye_relative_mesh() {
        let locs = vec![(
            "interior".to_string(),
            Vec3::new(-0.388, 2.443, -1.658),
            6usize,
        )];
        let (off, eye, diag) = align_interior_to_cab(
            &locs,
            Vec3::new(-0.8, -0.9, -1.2),
            Vec3::new(1.5, 0.5, 0.6),
            true,
        );
        assert!((off - Vec3::new(-0.388, 2.443, -1.658)).length() < 1e-4);
        assert!((eye - Vec3::new(-0.388, 2.443, -1.658)).length() < 1e-4);
        assert!(diag.contains("cab_bb="));

        // If already in chassis space, do not double-shift.
        let (off2, eye2, _) = align_interior_to_cab(
            &locs,
            Vec3::new(-1.1, 1.4, -2.8),
            Vec3::new(1.1, 3.0, -0.8),
            true,
        );
        assert_eq!(off2, Vec3::ZERO);
        assert!((eye2 - Vec3::new(-0.388, 2.443, -1.658)).length() < 1e-4);
    }

    #[test]
    fn steering_wheel_basis_stands_flat_mesh_upright() {
        let b0 = steering_wheel_basis(true, 0.0);
        let hub0 = b0 * Vec3::Y;
        assert!(hub0.z.abs() > hub0.y.abs(), "expected |nz| > |ny|, got {hub0:?}");
        assert!(hub0.z > 0.85, "expected flat wheel hub to face driver (+Z), got {hub0:?}");
        assert!(hub0.y > 0.25 && hub0.y < 0.55, "expected ~22 deg column tilt, got {hub0:?}");
        // Spinning the steering wheel must keep the hub axis fixed along the tilted column.
        let b1 = steering_wheel_basis(true, 1.2);
        let hub1 = b1 * Vec3::Y;
        assert!((hub0 - hub1).length() < 1e-4, "hub axis drifted while spinning: {hub0:?} vs {hub1:?}");
        // Upright mesh must also keep |nz| > |ny|.
        let bu = steering_wheel_basis(false, 0.5);
        let nu = bu * Vec3::Z;
        assert!(nu.z.abs() > nu.y.abs(), "expected upright |nz| > |ny|, got {nu:?}");
    }
}
