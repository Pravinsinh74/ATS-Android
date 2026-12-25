//! Windshield rain droplets and animated wipers in `ots play --weather rain`.
//!
//! Public sources:
//! - SCS Modding Wiki: `Documentation/Engine/Units/accessory_cabin_data`,
//!   `accessory_interior_data`, `glass_pane_data`, `wiper_data`, and
//!   `core_interior_glass_config` (`def/vehicle/interior_glass_config_rain.sii`).
//! - SCS Blender Tools: `eut2.glassdrops.rain.rfx`
//!   (`material/environment/blobs_rain.mat`).

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Affine3A, DVec3, Mat3, Quat, Vec2, Vec3};
use wts_cook::blob::{path_hash, resolve_material};
use wts_cook::mesh::{MeshInput, PieceExtra, Vertex, cook_mesh_ex};
use wts_formats::anim::Clip;
use wts_formats::material::Material;
use wts_formats::model::Model;
use wts_formats::sii::Unit;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_render::glass_drops::{GlassDrop, MAX_GLASS_DROPS};
use wts_render::gpu_types::NO_TEXTURE;
use wts_render::{Renderer, SharedChunk, SharedMesh};

use super::cab_anim::{Cab, affine, cut};
use super::truck_model::{Finished, Materials};

/// Default wiper timings when the interior unit omits `wiper_duration_and_delay[]`.
const DEFAULT_TIMINGS: [WiperTiming; 3] = [
    WiperTiming { duration: 2.0, delay: 2.0 },
    WiperTiming { duration: 2.0, delay: 0.0 },
    WiperTiming { duration: 1.0, delay: 0.0 },
];

/// Minimum movement to treat a wiper blade as sweeping droplets this frame.
const BLADE_HALF_WIDTH_M: f32 = 0.032;

/// One `(duration, delay)` wiper mode from `wiper_duration_and_delay[]` (seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WiperTiming {
    pub duration: f32,
    pub delay: f32,
}

/// One wiper arm/blade attached to a glass pane (`wiper_data`).
#[derive(Debug, Clone, PartialEq)]
pub struct WiperSpec {
    pub center_bone: String,
    pub length: f32,
}

/// One windshield or side pane (`glass_pane_data`).
#[derive(Debug, Clone, PartialEq)]
pub struct GlassPaneSpec {
    pub locator: String,
    pub size: [f32; 2],
    pub edge_angle_deg: f32,
    pub wipers: Vec<WiperSpec>,
}

/// Rain droplet physics & shader config (`core_interior_glass_config`).
#[derive(Debug, Clone)]
pub struct GlassRainConfig {
    pub drop_material: String,
    pub drop_count_per_meter: f32,
    pub min_initial_splash_scale: f32,
    pub max_initial_splash_scale: f32,
    pub min_splash_duration: f32,
    pub max_splash_duration: f32,
    pub minimal_lifetime: f32,
    pub maximal_lifetime: f32,
    pub minimal_fadeout: f32,
    pub maximal_fadeout: f32,
    pub min_distortion_strength: f32,
    pub max_distortion_strength: f32,
    pub deformation_duration: f32,
    pub maximal_deformation: f32,
    pub moving_size_threshold: f32,
    pub vertical_acceleration_factor: f32,
    pub movement_acceleration_factor: f32,
    pub min_adhesion_factor: f32,
    pub max_adhesion_factor: f32,
    pub min_speed_effect_mps: f32,
    pub max_speed_effect_mps: f32,
    pub drops_wiping_factor: f32,
    pub drops_moving_offset: f32,
}

impl Default for GlassRainConfig {
    fn default() -> Self {
        Self {
            drop_material: "/material/environment/blobs_rain.mat".into(),
            drop_count_per_meter: 5000.0,
            min_initial_splash_scale: 3.333,
            max_initial_splash_scale: 3.333,
            min_splash_duration: 0.2,
            max_splash_duration: 0.2,
            minimal_lifetime: 1.0,
            maximal_lifetime: 8.0,
            minimal_fadeout: 0.3,
            maximal_fadeout: 2.0,
            min_distortion_strength: 4.0,
            max_distortion_strength: 2.0,
            deformation_duration: 0.8,
            maximal_deformation: 2.8,
            moving_size_threshold: 0.5,
            vertical_acceleration_factor: -0.2,
            movement_acceleration_factor: 0.025,
            min_adhesion_factor: 0.2,
            max_adhesion_factor: 0.9,
            min_speed_effect_mps: 2.78,
            max_speed_effect_mps: 19.4,
            drops_wiping_factor: 0.05,
            drops_moving_offset: 0.01,
        }
    }
}

fn clean(v: &str) -> &str {
    v.split('#').next().unwrap_or("").trim().trim_matches('"')
}

fn parse_pair(s: &str) -> Option<[f32; 2]> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    let (a, b) = inner.split_once(',')?;
    Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
}

/// Parses `wiper_duration_and_delay[]` pairs from an interior `.sii` unit.
pub fn parse_wiper_timings(unit: &Unit) -> Vec<WiperTiming> {
    unit.all("wiper_duration_and_delay")
        .filter_map(parse_pair)
        .map(|[duration, delay]| WiperTiming { duration: duration.max(0.2), delay: delay.max(0.0) })
        .collect()
}

/// Parses `glass_pane_data` and `wiper_data` from an interior `.sii` unit file.
pub fn parse_glass_panes(units: &[Unit]) -> Vec<GlassPaneSpec> {
    let wipers_by_name: HashMap<&str, WiperSpec> = units
        .iter()
        .filter(|u| u.kind == "wiper_data")
        .filter_map(|u| {
            let bone = u.get("center_bone").map(clean)?.to_string();
            let length = u.get("length").and_then(|v| clean(v).parse().ok()).unwrap_or(0.45);
            Some((u.name.as_str(), WiperSpec { center_bone: bone, length }))
        })
        .collect();

    units
        .iter()
        .filter(|u| u.kind == "glass_pane_data")
        .filter_map(|u| {
            let locator = u.get("locator").map(clean)?.to_string();
            let size = u.get("size").and_then(parse_pair)?;
            let edge_angle_deg = u.get("edge_angle").and_then(|v| clean(v).parse().ok()).unwrap_or(0.0);
            let wipers = u.all("wipers").filter_map(|v| wipers_by_name.get(clean(v)).cloned()).collect();
            Some(GlassPaneSpec { locator, size, edge_angle_deg, wipers })
        })
        .collect()
}

/// Parses `def/vehicle/interior_glass_config_rain.sii`.
pub fn load_glass_rain_config(vfs: &Vfs) -> GlassRainConfig {
    let mut cfg = GlassRainConfig::default();
    let units = wts_formats::defs::units(vfs, "def/vehicle/interior_glass_config_rain.sii");
    let Some(u) = units.into_iter().find(|u| u.kind == "core_interior_glass_config") else {
        return cfg;
    };
    let num = |k: &str, def: f32| u.get(k).and_then(|v| clean(v).parse().ok()).unwrap_or(def);
    if let Some(m) = u.get("drop_material") {
        cfg.drop_material = clean(m).to_string();
    }
    cfg.drop_count_per_meter = num("drop_count_per_meter", cfg.drop_count_per_meter);
    cfg.min_initial_splash_scale = num("min_initial_splash_scale", cfg.min_initial_splash_scale);
    cfg.max_initial_splash_scale = num("max_initial_splash_scale", cfg.max_initial_splash_scale);
    cfg.min_splash_duration = num("min_splash_duration", cfg.min_splash_duration);
    cfg.max_splash_duration = num("max_splash_duration", cfg.max_splash_duration);
    cfg.minimal_lifetime = num("minimal_lifetime", cfg.minimal_lifetime);
    cfg.maximal_lifetime = num("maximal_lifetime", cfg.maximal_lifetime);
    cfg.minimal_fadeout = num("minimal_fadeout", cfg.minimal_fadeout);
    cfg.maximal_fadeout = num("maximal_fadeout", cfg.maximal_fadeout);
    cfg.min_distortion_strength = num("min_distortion_strength", cfg.min_distortion_strength);
    cfg.max_distortion_strength = num("max_distortion_strength", cfg.max_distortion_strength);
    cfg.deformation_duration = num("deformation_duration", cfg.deformation_duration);
    cfg.maximal_deformation = num("maximal_deformation", cfg.maximal_deformation);
    cfg.moving_size_threshold = num("moving_size_threshold", cfg.moving_size_threshold);
    cfg.vertical_acceleration_factor = num("vertical_acceleration_factor", cfg.vertical_acceleration_factor);
    cfg.movement_acceleration_factor = num("movement_acceleration_factor", cfg.movement_acceleration_factor);
    cfg.min_adhesion_factor = num("min_adhesion_factor", cfg.min_adhesion_factor);
    cfg.max_adhesion_factor = num("max_adhesion_factor", cfg.max_adhesion_factor);
    cfg.min_speed_effect_mps = num("min_speed_effect_mps", cfg.min_speed_effect_mps);
    cfg.max_speed_effect_mps = num("max_speed_effect_mps", cfg.max_speed_effect_mps);
    cfg.drops_wiping_factor = num("drops_wiping_factor", cfg.drops_wiping_factor);
    cfg.drops_moving_offset = num("drops_moving_offset", cfg.drops_moving_offset);
    cfg
}

/// Wiper speed mode & out-and-back sweep phase (`0.0` parked -> `0.5` outer -> `1.0` parked).
#[derive(Debug, Clone)]
pub struct WiperState {
    timings: Vec<WiperTiming>,
    pub mode: usize,
    phase: f32,
    wait: f32,
}

impl WiperState {
    pub fn new(mut timings: Vec<WiperTiming>, rain_default: bool) -> Self {
        if timings.is_empty() {
            timings = DEFAULT_TIMINGS.to_vec();
        }
        let mode = if rain_default { 2.min(timings.len()) } else { 0 };
        Self { timings, mode, phase: 0.0, wait: 0.0 }
    }

    /// Cycles `0 (off) -> 1 -> ... -> N -> 0`.
    pub fn cycle(&mut self) -> usize {
        self.mode = (self.mode + 1) % (self.timings.len() + 1);
        if self.mode > 0 {
            self.wait = 0.0;
        }
        self.mode
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn stick(&self) -> f32 {
        if self.timings.is_empty() { 0.0 } else { self.mode as f32 / self.timings.len() as f32 }
    }

    /// Advances the sweep and returns whether the wipers moved this step.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.25);
        if self.mode == 0 {
            if self.phase > 0.0 {
                let dur = self.timings.first().map_or(2.0, |t| t.duration);
                self.phase += dt / dur;
                if self.phase >= 1.0 {
                    self.phase = 0.0;
                }
                return true;
            }
            self.wait = 0.0;
            return false;
        }
        let t = self.timings[self.mode - 1];
        if self.wait > 0.0 {
            self.wait = (self.wait - dt).max(0.0);
            if self.wait > 0.0 {
                return false;
            }
        }
        self.phase += dt / t.duration;
        if self.phase >= 1.0 {
            self.phase = 0.0;
            self.wait = t.delay;
        }
        true
    }
}

/// Animated exterior wiper blades (`wipers.pmd` + `wipers_anim.pma`), drawn in chase view.
pub(super) struct ExteriorWipers {
    parent: Vec<Option<usize>>,
    bind_local: Vec<Affine3A>,
    bind_inverse: Vec<Affine3A>,
    local: Vec<Affine3A>,
    world: Vec<Affine3A>,
    frames: usize,
    bones: Vec<usize>,
    poses: Vec<(Quat, Vec3, Vec3)>,
    parts: Vec<(usize, usize)>,
}

impl ExteriorWipers {
    fn load(vfs: &Vfs, jobs: &Jobs, cabin: &Unit, paint: Vec3, chunk: &mut SharedChunk, notes: &mut Vec<String>) -> Option<Self> {
        let pmd = cabin.get("wiper_model").map(clean).filter(|s| !s.is_empty())?.trim_start_matches('/');
        let pma = cabin.get("wiper_anim").map(clean).filter(|s| !s.is_empty())?.trim_start_matches('/');
        let model = Model::load(vfs, pmd).ok()?;
        let clip = Clip::load(vfs, pma).ok()?;
        if model.bones.is_empty() || clip.frames() == 0 || !clip.bones.iter().all(|&b| (b as usize) < model.bones.len()) {
            notes.push(format!("{pmd}: wiper skeleton/clip mismatch"));
            return None;
        }
        let (cuts, _) = cut(&model);
        let look = model.look_index(wts_formats::token(cabin.get("look").map_or("default", clean)));
        let abs = format!("/{pmd}");
        let mut mats = Materials::new(paint);
        let mut meshes = Vec::new();
        let mut placed = Vec::new();
        for (&bone, list) in &cuts {
            let inputs: Vec<MeshInput<'_>> = list.iter().map(|c| MeshInput { material: c.material, part: 0, positions: &c.positions, normals: &c.normals, uvs: &c.uvs, indices: &c.indices }).collect();
            let extras: Vec<PieceExtra<'_>> = list.iter().map(|c| PieceExtra { colors: &c.colors, uv1: &c.uv1, uv2: &c.uv2 }).collect();
            let mut mesh = cook_mesh_ex(&inputs, &extras);
            let mut extra_offset = 0;
            if !mesh.vertices.is_empty() && mesh.extras.len() == mesh.vertices.len() {
                extra_offset = mesh.vertices.len() as u32;
                let e = std::mem::take(&mut mesh.extras);
                mesh.vertices.extend(e.iter().map(|x| Vertex { pos: [f32::from_bits(u32::from_le_bytes(x.color)), x.uv1[0], x.uv1[1]], normal: x.uv2[0].to_bits(), uv: [x.uv2[1], f32::from_bits(x.spare)] }));
            }
            let mut draws = Vec::new();
            for (si, s) in mesh.submeshes.iter().enumerate() {
                if let Some(path) = model.desc.materials.get(look).and_then(|r| r.get(s.material as usize)).filter(|p| !p.is_empty()) {
                    draws.push((si as u32, mats.index(vfs, &resolve_material(&abs, path))));
                }
            }
            meshes.push(SharedMesh { key: path_hash(&format!("/play/wipers/{pmd}#bone{bone}")), data: Arc::new(mesh) });
            placed.push((bone, extra_offset, draws));
        }
        let Finished { materials, .. } = mats.finish(vfs, jobs, notes);
        let mut own = SharedChunk::new(meshes, materials, placed.len(), placed.iter().map(|p| p.2.len()).sum());
        let mut parts = Vec::new();
        for (mesh, (bone, extras, draws)) in placed.iter().enumerate() {
            let i = own.instance([0.0; 3], Mat3::IDENTITY.to_cols_array_2d());
            for &(submesh, material) in draws {
                own.draw_extras(mesh as u32, submesh, i, material, *extras);
            }
            parts.push((i as usize, *bone));
        }
        let first = chunk.append(own) as usize;
        parts.iter_mut().for_each(|p| p.0 += first);
        let bind_local: Vec<Affine3A> = model.bones.iter().map(|b| Affine3A::from_scale_rotation_translation(Vec3::from_array(b.scale) * b.sign, Quat::from_array(b.rotation).normalize(), Vec3::from_array(b.translation))).collect();
        Some(Self {
            parent: model.bones.iter().map(|b| b.parent).collect(),
            bind_inverse: model.bones.iter().map(|b| affine(&b.matrix_inverse)).collect(),
            local: bind_local.clone(),
            world: bind_local.clone(),
            bind_local,
            frames: clip.frames(),
            bones: clip.bones.iter().map(|&b| b as usize).collect(),
            poses: clip.keys.iter().map(|k| (Quat::from_array(k.rotation).normalize(), Vec3::from_array(k.translation), Vec3::from_array(k.scale))).collect(),
            parts,
        })
    }

    fn frame(&mut self, r: &mut Renderer, phase: f32, show: bool) {
        if show {
            self.local.copy_from_slice(&self.bind_local);
            let at = phase.clamp(0.0, 1.0) * (self.frames - 1) as f32;
            let a = (at as usize).min(self.frames.saturating_sub(2));
            let (b, f) = ((a + 1).min(self.frames - 1), at - a as f32);
            for (k, &bone) in self.bones.iter().enumerate() {
                let (p, q) = (self.poses[a * self.bones.len() + k], self.poses[b * self.bones.len() + k]);
                self.local[bone] = Affine3A::from_scale_rotation_translation(p.2.lerp(q.2, f), p.0.slerp(q.0, f), p.1.lerp(q.1, f));
            }
            for i in 0..self.local.len() {
                self.world[i] = match self.parent[i] {
                    Some(p) => self.world[p] * self.local[i],
                    None => self.local[i],
                };
            }
        }
        for &(instance, bone) in &self.parts {
            let skin = self.world[bone] * self.bind_inverse[bone];
            let m = if show { Mat3::from(skin.matrix3) } else { Mat3::ZERO };
            r.set_dynamic_instance(instance, Vec3::from(skin.translation).to_array(), m.to_cols_array_2d());
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Drop {
    alive: bool,
    pane: u8,
    u: f32,
    v: f32,
    radius: f32,
    age: f32,
    life: f32,
    fade: f32,
    adhesion: f32,
    tile: u32,
    stretch: f32,
}

#[derive(Clone, Copy)]
struct GlassPane {
    pos: Vec3,
    rot: Quat,
    half_w: f32,
    half_h: f32,
}

#[derive(Clone, Copy)]
struct BladeTrack {
    pane: u8,
    bone: usize,
    length: f32,
    prev: Option<(Vec2, Vec2)>,
}

/// True for front windshield panes across ATS and ETS2 (`front_glass`, `f_glasspane`,
/// `frnt_glass_0`/`1`, or any pane with attached `wiper_data`).
pub(crate) fn is_front_windshield(spec: &GlassPaneSpec) -> bool {
    !spec.wipers.is_empty() || matches!(spec.locator.as_str(), "front_glass" | "f_glasspane" | "frnt_glass_0" | "frnt_glass_1")
}

/// Fixed-pool raindrop simulation across one or more front windshield panes.
pub struct DropSim {
    cfg: GlassRainConfig,
    mat_distortion: f32,
    panes: Vec<GlassPane>,
    drops: Box<[Drop; MAX_GLASS_DROPS]>,
    blades: Vec<BladeTrack>,
    rng: u32,
    spawn_acc: f32,
    out_gpu: Vec<GlassDrop>,
}

impl DropSim {
    fn rand_f32(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32) * (1.0 / u32::MAX as f32)
    }

    fn step(&mut self, rain_intensity: f32, truck_speed_mps: f32, dt: f32, blade_poses: &[(Vec3, Vec3)], wiping: bool) {
        let dt = dt.clamp(0.0, 0.25);
        if self.panes.is_empty() {
            return;
        }
        // 1. Update age, splash/slide/deformation, fadeout.
        let speed = truck_speed_mps.abs();
        let speed_t = ((speed - self.cfg.min_speed_effect_mps) / (self.cfg.max_speed_effect_mps - self.cfg.min_speed_effect_mps).max(0.1)).clamp(0.0, 1.0);
        for d in self.drops.iter_mut() {
            if !d.alive {
                continue;
            }
            let Some(pane) = self.panes.get(d.pane as usize) else {
                d.alive = false;
                continue;
            };
            let lim_v = pane.half_h * 0.82;
            d.age += dt;
            if d.age >= d.life + d.fade {
                d.alive = false;
                continue;
            }
            let size_ratio = d.radius / 0.0085;
            if size_ratio >= self.cfg.moving_size_threshold {
                let up_flow = self.cfg.vertical_acceleration_factor + speed_t * 0.55;
                let slip = (up_flow * d.adhesion * (1.0 + speed_t) * 0.08).clamp(-0.07, 0.14);
                d.v += slip * dt;
                let deform_t = (d.age / self.cfg.deformation_duration.max(0.05)).clamp(0.0, 1.0);
                let target_stretch = 1.0 + (self.cfg.maximal_deformation - 1.0) * deform_t * (0.25 + 0.75 * speed_t);
                d.stretch = d.stretch.max(target_stretch);
                if d.v.abs() > lim_v {
                    d.alive = false;
                }
            }
        }

        // 2. Clear droplets under any swept wiper segment (0 allocation).
        for (i, b) in self.blades.iter_mut().enumerate() {
            let Some(&(c_truck, axis_truck)) = blade_poses.get(i) else { continue };
            let Some(pane) = self.panes.get(b.pane as usize) else { continue };
            let fg_inv = pane.rot.conjugate();
            let to_uv = |p: Vec3| -> Vec2 {
                let rel = fg_inv * (p - pane.pos);
                Vec2::new(rel.x, rel.y)
            };
            let tip_a = to_uv(c_truck - axis_truck * (0.5 * b.length));
            let tip_b = to_uv(c_truck + axis_truck * (0.5 * b.length));
            if let Some((prev_a, prev_b)) = b.prev {
                let moved = (tip_a - prev_a).length_squared().max((tip_b - prev_b).length_squared());
                if wiping && moved > 1e-7 {
                    clear_swept_quad(&mut *self.drops, b.pane, prev_a, prev_b, tip_a, tip_b, BLADE_HALF_WIDTH_M);
                }
            }
            b.prev = Some((tip_a, tip_b));
        }

        // 3. Spawn fresh drops proportional to rain intensity (only during rain).
        if rain_intensity > 0.01 {
            self.spawn_acc += rain_intensity * 420.0 * dt;
            let count = (self.spawn_acc as usize).min(64);
            self.spawn_acc -= count as f32;
            let mut slot_scan = 0usize;
            for _ in 0..count {
                while slot_scan < MAX_GLASS_DROPS && self.drops[slot_scan].alive {
                    slot_scan += 1;
                }
                if slot_scan >= MAX_GLASS_DROPS {
                    break;
                }
                let ru = self.rand_f32() * 2.0 - 1.0;
                let rv = self.rand_f32() * 2.0 - 1.0;
                let rr = self.rand_f32();
                let rl = self.rand_f32();
                let rf = self.rand_f32();
                let ra = self.rand_f32();
                let rt = (self.rng >> 4) & 15;
                let pane_idx = if self.panes.len() == 1 { 0 } else { (self.rng as usize % self.panes.len()) as u8 };
                let pane = self.panes[pane_idx as usize];
                let lim_u = pane.half_w * 0.84;
                let lim_v = pane.half_h * 0.82;
                self.drops[slot_scan] = Drop {
                    alive: true,
                    pane: pane_idx,
                    u: ru * lim_u,
                    v: rv * lim_v,
                    radius: 0.0048 + rr * 0.0076,
                    age: 0.0,
                    life: self.cfg.minimal_lifetime + rl * (self.cfg.maximal_lifetime - self.cfg.minimal_lifetime),
                    fade: self.cfg.minimal_fadeout + rf * (self.cfg.maximal_fadeout - self.cfg.minimal_fadeout),
                    adhesion: self.cfg.min_adhesion_factor + ra * (self.cfg.max_adhesion_factor - self.cfg.min_adhesion_factor),
                    tile: rt,
                    stretch: 1.0,
                };
                slot_scan += 1;
            }
        }
    }

    fn build_gpu(&mut self, truck_pos: DVec3, truck_rot: Quat, cam_pos: DVec3, tex_slot: u32) -> &[GlassDrop] {
        self.out_gpu.clear();
        if tex_slot == NO_TEXTURE {
            return &self.out_gpu;
        }
        let splash_dur = self.cfg.min_splash_duration.max(0.02);
        let splash_scale = self.cfg.min_initial_splash_scale;
        let dist_strength = self.mat_distortion * self.cfg.min_distortion_strength;
        for d in self.drops.iter() {
            if !d.alive {
                continue;
            }
            let Some(pane) = self.panes.get(d.pane as usize) else { continue };
            let xn = d.u / pane.half_w.max(0.1);
            // Curved windshield sits ~2.5 cm out in -Z at center and angles gently back (+Z) near edges.
            let z_local = -0.024 + 0.032 * xn * xn;
            let slope = 0.064 * xn / pane.half_w.max(0.1);
            let local_p = Vec3::new(d.u, d.v, z_local);
            let local_right = Vec3::new(1.0, 0.0, slope).normalize();
            let local_up = Vec3::Y;

            let p_truck = pane.pos + pane.rot * local_p;
            let p_world = truck_pos + (truck_rot * p_truck).as_dvec3();
            let rel = (p_world - cam_pos).as_vec3();

            let right_w = (truck_rot * (pane.rot * local_right)).normalize();
            let up_w = (truck_rot * (pane.rot * local_up)).normalize();

            let splash_t = (d.age / splash_dur).clamp(0.0, 1.0);
            let scale = 1.0 + (splash_scale - 1.0) * 0.25 * (1.0 - splash_t);
            let fade_t = if d.age > d.life { 1.0 - ((d.age - d.life) / d.fade.max(0.05)).clamp(0.0, 1.0) } else { 1.0 };
            let alpha = (0.85 * fade_t).clamp(0.0, 1.0);
            if alpha < 0.01 {
                continue;
            }
            self.out_gpu.push(GlassDrop {
                pos_radius: [rel.x, rel.y, rel.z, d.radius * scale],
                right_stretch: [right_w.x, right_w.y, right_w.z, d.stretch],
                up_alpha: [up_w.x, up_w.y, up_w.z, alpha],
                meta: [d.tile, tex_slot, dist_strength.to_bits(), 0],
            });
        }
        &self.out_gpu
    }
}

fn dist_sq_point_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 1e-10 {
        return (p - a).length_squared();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length_squared()
}

/// Deactivates droplets on `pane` swept between segment `prev_a..prev_b` and `curr_a..curr_b`.
fn clear_swept_quad(drops: &mut [Drop], pane: u8, prev_a: Vec2, prev_b: Vec2, curr_a: Vec2, curr_b: Vec2, half_width: f32) {
    let r2 = half_width * half_width;
    let steps = 4;
    for d in drops.iter_mut() {
        if !d.alive || d.pane != pane {
            continue;
        }
        let p = Vec2::new(d.u, d.v);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let sa = prev_a.lerp(curr_a, t);
            let sb = prev_b.lerp(curr_b, t);
            if dist_sq_point_segment(p, sa, sb) <= r2 {
                d.alive = false;
                break;
            }
        }
    }
}

/// Complete windshield raindrop + interior/exterior wiper controller in `ots play`.
pub struct Wipers {
    state: WiperState,
    ext: Option<ExteriorWipers>,
    sim: Option<DropSim>,
    drop_mat_tex: String,
    drop_tex: u32,
    blade_scratch: Vec<(Vec3, Vec3)>,
}

impl Wipers {
    pub const HELP: &'static str = "Wipers: V cycle modes (off / intermittent / slow / fast)\n";

    /// The wiper stalk position for the sound (0 off, then the modes): the stalk click follows its changes.
    pub fn stalk_mode(&self) -> u8 {
        self.state.mode.min(255) as u8
    }

    /// Sweep phase for the sound: 0 parked, 0.5 at the outer edge, 1 back (the same value then reads 0 again).
    pub fn sweep_phase(&self) -> f32 {
        self.state.phase()
    }

    /// Loads W900 exterior `wipers.pmd`/`wipers_anim.pma`, interior `glass_panes[]`,
    /// `wiper_duration_and_delay[]`, and `interior_glass_config_rain.sii`.
    pub(super) fn load(
        vfs: &Vfs,
        jobs: &Jobs,
        cabin: &Unit,
        interior_source: Option<&str>,
        interior_unit: Option<&Unit>,
        locators: &HashMap<String, (Vec3, Quat)>,
        cab: Option<&Cab>,
        paint: Vec3,
        chunk: &mut SharedChunk,
        notes: &mut Vec<String>,
        rain_on: bool,
    ) -> Self {
        let ext = ExteriorWipers::load(vfs, jobs, cabin, paint, chunk, notes);
        let timings = interior_unit.map(parse_wiper_timings).unwrap_or_default();
        let state = WiperState::new(timings, rain_on);

        let cfg = load_glass_rain_config(vfs);
        let mat_path = cfg.drop_material.trim_start_matches('/');
        let (mat_distortion, drop_mat_tex) = match Material::load(vfs, mat_path) {
            Ok(m) => {
                let d = m.attribute("distortion_strength").and_then(|v| v.first()).copied().unwrap_or(0.1);
                let t = m.texture("texture_base").map(|s| s.trim_start_matches('/').to_string()).unwrap_or_else(|| "material/environment/blobs_rain.tobj".into());
                (d, t)
            }
            Err(_) => (0.1, "material/environment/blobs_rain.tobj".into()),
        };

        let raw_panes = interior_source.map(|s| parse_glass_panes(&wts_formats::defs::units(vfs, s))).unwrap_or_default();
        let mut panes = Vec::new();
        let mut blades = Vec::new();
        for spec in raw_panes.iter().filter(|p| is_front_windshield(p)) {
            let Some(&(pos, rot)) = locators.get(&spec.locator) else { continue };
            let pane_idx = panes.len() as u8;
            panes.push(GlassPane {
                pos,
                rot,
                half_w: (spec.size[0] * 0.5).max(0.2),
                half_h: (spec.size[1] * 0.5).max(0.1),
            });
            if let Some(c) = cab {
                for w in &spec.wipers {
                    if let Some(bone) = c.bone_index(&w.center_bone) {
                        blades.push(BladeTrack { pane: pane_idx, bone, length: w.length, prev: None });
                    }
                }
            }
        }
        let sim = (!panes.is_empty()).then(|| DropSim {
            cfg,
            mat_distortion,
            panes,
            drops: Box::new([Drop::default(); MAX_GLASS_DROPS]),
            blades,
            rng: 0x5769_7065,
            spawn_acc: 0.0,
            out_gpu: Vec::with_capacity(MAX_GLASS_DROPS),
        });

        let blade_cap = sim.as_ref().map_or(0, |s| s.blades.len());
        Self { state, ext, sim, drop_mat_tex, drop_tex: NO_TEXTURE, blade_scratch: Vec::with_capacity(blade_cap) }
    }

    pub fn init_gpu(&mut self, vfs: &Vfs, r: &mut Renderer, rain_on: bool) {
        if !rain_on {
            return;
        }
        if self.state.mode == 0 && !self.state.timings.is_empty() {
            self.state.mode = 2.min(self.state.timings.len());
        }
        match vfs.texture(&self.drop_mat_tex, 1024) {
            Ok(t) => {
                let cooked = Arc::new(wts_cook::texture::as_it_is(&t));
                match r.flare_texture(path_hash(&format!("/play/{}", self.drop_mat_tex)), &cooked) {
                    Ok(slot) => self.drop_tex = slot,
                    Err(e) => eprintln!("wipers: {} upload failed ({e:#})", self.drop_mat_tex),
                }
            }
            Err(e) => eprintln!("wipers: {} not loaded ({e:#})", self.drop_mat_tex),
        }
    }

    pub fn toggle(&mut self) {
        let mode = self.state.cycle();
        println!("wipers: mode {mode}");
    }

    /// Updates wiper sweep, exterior blades, cab wiper bones, and droplet physics (zero allocation).
    pub(super) fn frame(&mut self, r: &mut Renderer, cab: Option<&mut Cab>, rain_intensity: f32, speed_mps: f32, dt: f32, seated: bool) {
        let wiping = self.state.step(dt);
        let (phase, stick) = (self.state.phase(), self.state.stick());
        if let Some(ext) = &mut self.ext {
            ext.frame(r, phase, !seated);
        }
        self.blade_scratch.clear();
        if let Some(c) = cab {
            c.set_wipers(phase, stick);
            if let Some(sim) = &self.sim {
                for b in &sim.blades {
                    let (pos, mat) = c.bone_truck_pose(b.bone);
                    self.blade_scratch.push((pos, mat.x_axis.normalize_or_zero()));
                }
            }
        }
        if let Some(sim) = &mut self.sim {
            sim.step(rain_intensity, speed_mps, dt, &self.blade_scratch, wiping);
        }
    }

    /// Uploads active droplets when seated in rain, else clears GPU draw count.
    pub fn emit_drops(&mut self, r: &mut Renderer, truck_pos: DVec3, truck_rot: Quat, cam_pos: DVec3, seated: bool, rain_on: bool) {
        if !seated || !rain_on || self.drop_tex == NO_TEXTURE {
            r.set_glass_drops(NO_TEXTURE, &[]);
            return;
        }
        if let Some(sim) = &mut self.sim {
            let slice = sim.build_gpu(truck_pos, truck_rot, cam_pos, self.drop_tex);
            r.set_glass_drops(self.drop_tex, slice);
        } else {
            r.set_glass_drops(NO_TEXTURE, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiper_mode_cycle_and_park_round_trip() {
        let mut st = WiperState::new(DEFAULT_TIMINGS.to_vec(), false);
        assert_eq!(st.mode, 0);
        assert_eq!(st.phase(), 0.0);
        assert!(!st.step(0.5));

        assert_eq!(st.cycle(), 1);
        for _ in 0..4 {
            assert!(st.step(0.25));
        }
        assert!((st.phase() - 0.5).abs() < 1e-5);

        assert_eq!(st.cycle(), 2);
        assert_eq!(st.cycle(), 3);
        assert_eq!(st.cycle(), 0);
        // Must finish current sweep back to park before resting at 0.0.
        assert!(st.step(0.25));
        assert!(st.phase() > 0.5);
        for _ in 0..4 {
            st.step(0.25);
        }
        assert_eq!(st.phase(), 0.0);
        assert!(!st.step(0.25));
    }

    #[test]
    fn swept_blade_clears_only_drops_under_arc() {
        let mut drops = vec![
            Drop { alive: true, u: 0.0, v: 0.0, radius: 0.006, life: 5.0, fade: 1.0, ..Default::default() },
            Drop { alive: true, u: 0.10, v: 0.10, radius: 0.006, life: 5.0, fade: 1.0, ..Default::default() },
            Drop { alive: true, u: -0.75, v: 0.30, radius: 0.006, life: 5.0, fade: 1.0, ..Default::default() },
        ];
        clear_swept_quad(
            &mut drops,
            0,
            Vec2::new(-0.2, -0.2),
            Vec2::new(0.2, -0.2),
            Vec2::new(-0.2, 0.2),
            Vec2::new(0.2, 0.2),
            BLADE_HALF_WIDTH_M,
        );
        assert!(!drops[0].alive, "drop in swept path must be cleared");
        assert!(!drops[1].alive, "drop near edge of swept path must be cleared");
        assert!(drops[2].alive, "drop far outside swept arc must remain");
    }

    #[test]
    fn detects_front_windshield_across_ats_and_ets2() {
        let mk = |loc: &str, wipers: usize| GlassPaneSpec {
            locator: loc.into(),
            size: [1.0, 0.5],
            edge_angle_deg: 20.0,
            wipers: (0..wipers).map(|i| WiperSpec { center_bone: format!("w{i}"), length: 0.4 }).collect(),
        };
        assert!(is_front_windshield(&mk("front_glass", 0)));
        assert!(is_front_windshield(&mk("f_glasspane", 0)));
        assert!(is_front_windshield(&mk("frnt_glass_0", 0)));
        assert!(is_front_windshield(&mk("frnt_glass_1", 0)));
        assert!(is_front_windshield(&mk("custom_pane", 1)));
        assert!(!is_front_windshield(&mk("l_glasspane", 0)));
        assert!(!is_front_windshield(&mk("r_glasspane", 0)));
    }

    #[test]
    fn multi_pane_clears_only_matching_pane() {
        let mut drops = vec![
            Drop { alive: true, pane: 0, u: 0.0, v: 0.0, radius: 0.006, life: 5.0, fade: 1.0, ..Default::default() },
            Drop { alive: true, pane: 1, u: 0.0, v: 0.0, radius: 0.006, life: 5.0, fade: 1.0, ..Default::default() },
        ];
        clear_swept_quad(&mut drops, 1, Vec2::new(-0.2, -0.2), Vec2::new(0.2, -0.2), Vec2::new(-0.2, 0.2), Vec2::new(0.2, 0.2), BLADE_HALF_WIDTH_M);
        assert!(drops[0].alive, "pane 0 drop must remain when wiping pane 1");
        assert!(!drops[1].alive, "pane 1 drop must be cleared");
    }

    #[test]
    fn parses_sii_timings_and_glass_panes() {
        let mut int_u = Unit { kind: "accessory_interior_data".into(), name: "int".into(), attributes: Vec::new() };
        int_u.attributes.push(("wiper_duration_and_delay".into(), "(2.0, 2.0)".into()));
        int_u.attributes.push(("wiper_duration_and_delay".into(), "(2.0, 0.0)".into()));
        int_u.attributes.push(("wiper_duration_and_delay".into(), "(1.0, 0.0)".into()));
        let t = parse_wiper_timings(&int_u);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0], WiperTiming { duration: 2.0, delay: 2.0 });

        let mut w1 = Unit { kind: "wiper_data".into(), name: ".w1".into(), attributes: Vec::new() };
        w1.attributes.push(("center_bone".into(), "wiper_l_tip".into()));
        w1.attributes.push(("length".into(), "0.45".into()));
        let mut pane = Unit { kind: "glass_pane_data".into(), name: ".p".into(), attributes: Vec::new() };
        pane.attributes.push(("locator".into(), "front_glass".into()));
        pane.attributes.push(("size".into(), "(1.9, 0.75)".into()));
        pane.attributes.push(("edge_angle".into(), "30".into()));
        pane.attributes.push(("wipers".into(), ".w1".into()));

        let parsed = parse_glass_panes(&[w1, pane]);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].locator, "front_glass");
        assert_eq!(parsed[0].wipers, vec![WiperSpec { center_bone: "wiper_l_tip".into(), length: 0.45 }]);
    }

    #[test]
    #[ignore]
    fn scan_all_trucks_wipers() {
        for (label, dir) in [("ATS", "F:/Steam/steamapps/common/American Truck Simulator"), ("ETS2", "F:/Steam/steamapps/common/Euro Truck Simulator 2")] {
            let Ok(vfs) = Vfs::open(std::path::Path::new(dir)) else { continue };
            let (_, mut trucks) = vfs.list("def/vehicle/truck");
            trucks.sort();
            println!("\n=== {label} TRUCKS ({}) ===", trucks.len());
            for tr in trucks {
                let (mut cabs, _) = vfs.list(&format!("def/vehicle/truck/{tr}/cabin"));
                cabs.retain(|f| f.ends_with(".sii"));
                cabs.sort();
                let (mut ints, _) = vfs.list(&format!("def/vehicle/truck/{tr}/interior"));
                ints.retain(|f| f.ends_with(".sii"));
                ints.sort();
                if cabs.is_empty() && ints.is_empty() {
                    continue;
                }
                let mut ext_ok = false;
                if let Some(cf) = cabs.first() {
                    let us = wts_formats::defs::units(&vfs, &format!("def/vehicle/truck/{tr}/cabin/{cf}"));
                    if let Some(u) = us.first() {
                        let wm = u.get("wiper_model").map(clean).unwrap_or("");
                        let wa = u.get("wiper_anim").map(clean).unwrap_or("");
                        if let (Ok(m), Ok(c)) = (Model::load(&vfs, wm.trim_start_matches('/')), Clip::load(&vfs, wa.trim_start_matches('/'))) {
                            ext_ok = !m.bones.is_empty() && c.frames() > 0 && c.bones.iter().all(|&b| (b as usize) < m.bones.len());
                        }
                    }
                }
                let mut front_cnt = 0usize;
                let mut missing_bones = Vec::new();
                let mut timings = 0usize;
                if let Some(inf) = ints.first() {
                    let ipath = format!("def/vehicle/truck/{tr}/interior/{inf}");
                    let us = wts_formats::defs::units(&vfs, &ipath);
                    timings = us.first().map(parse_wiper_timings).unwrap_or_default().len();
                    let panes = parse_glass_panes(&us);
                    let anim_pmd = us.first().and_then(|u| u.get("anim_model")).map(clean).unwrap_or("");
                    let anim_model = (!anim_pmd.is_empty()).then(|| Model::load(&vfs, anim_pmd.trim_start_matches('/')).ok()).flatten();
                    for p in panes.iter().filter(|p| is_front_windshield(p)) {
                        front_cnt += 1;
                        if let Some(pmd) = &anim_model {
                            for w in &p.wipers {
                                if !pmd.bones.iter().any(|pb| pb.name == w.center_bone) {
                                    missing_bones.push(w.center_bone.clone());
                                }
                            }
                        }
                    }
                }
                println!("  {tr:24} | ext_ok={ext_ok} | front_panes={front_cnt} timings={timings} miss_bones={missing_bones:?}");
                assert!(ext_ok, "{tr}: exterior wipers failed to load/validate");
                assert!(front_cnt >= 1, "{tr}: no front windshield pane found");
                assert!(missing_bones.is_empty(), "{tr}: missing wiper bones {missing_bones:?}");
            }
        }
    }
}
