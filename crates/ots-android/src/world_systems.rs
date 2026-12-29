//! Upstream-backed gameplay subsystems for the Android ATS 1.32 port:
//! - `physics.sii` parameter loader (with graceful kinematic fallback)
//! - Route Advisor city extraction & distance/heading readout
//! - Quick Jobs catalog parsed from `/def/company/` + `/def/cargo/`
//! - Coupled trailer discovery & articulated hitch state
//! - Lightweight AI traffic lane agents (capped for 30+ FPS on Mali)
//! - Legacy `.ogg` engine audio extractor for Android `MediaPlayer`

use std::path::Path;

use glam::{Mat3, Quat, Vec3};
use wts_formats::map::ItemData;
use wts_formats::map::kdop::node_position;
use wts_formats::vfs::Vfs;
use wts_world::Loaded;

use crate::truck::RoadGround;

/// Parameters parsed from `/def/vehicle/physics.sii` (or defaults on fallback).
#[derive(Clone, Debug)]
pub struct PhysicsConfig {
    pub loaded_from_sii: bool,
    pub accel_mps2: f64,
    pub brake_mps2: f64,
    pub max_speed_mps: f64,
    pub status: String,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            loaded_from_sii: false,
            accel_mps2: 8.5,
            brake_mps2: 14.5,
            max_speed_mps: 36.0,
            status: "kinematic".to_string(),
        }
    }
}

impl PhysicsConfig {
    pub fn load(vfs: &Vfs) -> Self {
        let mut cfg = Self::default();
        let Ok(bytes) = vfs.read("/def/vehicle/physics.sii") else {
            cfg.status = "fallback(no physics.sii)".to_string();
            return cfg;
        };
        let text = String::from_utf8_lossy(&bytes);
        if !text.contains("physics_data") {
            cfg.status = "fallback(missing physics_data)".to_string();
            return cfg;
        }
        let mut brake_factor = 1.0f64;
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("brake_torque_factor") {
                if let Some(v) = rest.split(':').nth(1).and_then(|s| s.trim().parse::<f64>().ok()) {
                    brake_factor = v.clamp(0.5, 2.5);
                }
            } else if let Some(rest) = t.strip_prefix("max_visual_rotation") {
                let _ = rest;
            }
        }
        cfg.loaded_from_sii = true;
        cfg.brake_mps2 = (14.5 * brake_factor).clamp(9.0, 22.0);
        cfg.status = "physics.sii".to_string();
        cfg
    }
}

#[derive(Clone, Debug)]
pub struct CityInfo {
    pub name: String,
    pub pos: [f64; 3],
}

pub fn extract_cities(loaded: &Loaded) -> Vec<CityInfo> {
    let mut out = Vec::new();
    for item in &loaded.items {
        if let ItemData::City(c) = &item.data {
            if let Some(n) = loaded.node(c.node_uid) {
                let name = wts_formats::token_text(c.city.0);
                if !name.is_empty() {
                    out.push(CityInfo {
                        name,
                        pos: node_position(n),
                    });
                }
            }
        }
    }
    out
}

/// Scans the map index for verified `ItemData::City` items whose sector exists in `index`
/// and contains at least one `ItemData::Road` segment (preventing broken/roadless city teleports).
/// Major hub cities are ordered first so the user can jump straight onto long highways.
pub fn scan_all_map_cities(
    vfs: &Vfs,
    map_name: &str,
    index: &wts_world::MapIndex,
) -> Vec<CityInfo> {
    use std::collections::HashSet;
    use wts_formats::map::files::Sector;

    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<CityInfo> = Vec::new();
    for sn in &index.sectors {
        let path = format!("map/{map_name}/{}.base", sn.stem);
        let Ok(bytes) = vfs.read(&path) else {
            continue;
        };
        let Ok(sec) = Sector::parse(&bytes) else {
            continue;
        };
        let has_roads = sec.items.iter().any(|it| matches!(it.data, ItemData::Road(_)));
        if !has_roads {
            continue;
        }
        // Only keep cities whose own world sector also exists in the map index.
        for item in &sec.items {
            if let ItemData::City(c) = &item.data {
                if let Some(n) = sec.nodes.iter().find(|n| n.uid == c.node_uid) {
                    let name = wts_formats::token_text(c.city.0);
                    if name.is_empty() || !seen.insert(name.clone()) {
                        continue;
                    }
                    let pos = node_position(n);
                    let target_sec = wts_stream::WorldPos(glam::DVec3::from_array(pos)).sector();
                    let target_exists = index
                        .sectors
                        .iter()
                        .any(|s| s.x == target_sec.x && s.z == target_sec.z);
                    if !target_exists {
                        continue;
                    }
                    // Verify the target sector is readable and parseable before offering teleport.
                    let ok_target = if target_sec.x == sn.x && target_sec.z == sn.z {
                        true
                    } else if let Some(tsn) = index
                        .sectors
                        .iter()
                        .find(|s| s.x == target_sec.x && s.z == target_sec.z)
                    {
                        let tp = format!("map/{map_name}/{}.base", tsn.stem);
                        vfs.read(&tp)
                            .ok()
                            .and_then(|tb| Sector::parse(&tb).ok())
                            .is_some_and(|tsec| {
                                tsec.items
                                    .iter()
                                    .any(|it| matches!(it.data, ItemData::Road(_)))
                            })
                    } else {
                        false
                    };
                    if ok_target {
                        out.push(CityInfo { name, pos });
                    }
                }
            }
        }
    }

    const PRIORITY: &[&str] = &[
        "tucson",
        "phoenix",
        "los_angeles",
        "las_vegas",
        "albuquerque",
        "san_diego",
        "flagstaff",
        "yuma",
        "sacramento",
        "san_francisco",
        "nogales",
    ];
    let rank = |name: &str| -> usize {
        PRIORITY
            .iter()
            .position(|&p| p == name)
            .unwrap_or(PRIORITY.len())
    };
    out.sort_by(|a, b| rank(&a.name).cmp(&rank(&b.name)).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Discovers playable ATS 1.32 trucks present in VFS (`/vehicle/truck/<id>/truck.pmd`).
pub fn discover_trucks(vfs: &Vfs) -> Vec<(String, String)> {
    let known = [
        ("kenworth_w900", "Kenworth W900"),
        ("kenworth_t680", "Kenworth T680"),
        ("peterbilt_389", "Peterbilt 389"),
        ("peterbilt_579", "Peterbilt 579"),
    ];
    let mut found: Vec<(String, String)> = Vec::new();
    for (id, label) in known {
        let dot = id.replace('_', ".");
        if vfs.contains(&format!("/vehicle/truck/{id}/truck.pmd"))
            || vfs.contains(&format!("/vehicle/truck/{dot}/truck.pmd"))
        {
            found.push((id.to_string(), label.to_string()));
        }
    }
    // Also pick up any extra installed truck mods/directories with truck.pmd.
    let (_, mut dirs) = vfs.list("/vehicle/truck");
    dirs.sort();
    for d in dirs {
        let norm = d.replace('.', "_");
        if found.iter().any(|(id, _)| id == &norm) {
            continue;
        }
        if vfs.contains(&format!("/vehicle/truck/{d}/truck.pmd")) {
            let nice = norm
                .split('_')
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(f) => format!("{}{}", f.to_ascii_uppercase(), c.as_str()),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            found.push((norm, nice));
        }
    }
    if found.is_empty() {
        found.push(("kenworth_w900".to_string(), "Kenworth W900".to_string()));
    }
    found
}

/// Returns `(city_name, distance_miles, compass_bearing)` for the nearest loaded city.
pub fn nearest_city(cities: &[CityInfo], pos: [f64; 3]) -> Option<(String, f64, &'static str)> {
    let mut best: Option<(f64, &CityInfo)> = None;
    for c in cities {
        let dx = c.pos[0] - pos[0];
        let dz = c.pos[2] - pos[2];
        let d2 = dx * dx + dz * dz;
        if best.is_none_or(|(bd, _)| d2 < bd) {
            best = Some((d2, c));
        }
    }
    let (d2, c) = best?;
    let dx = c.pos[0] - pos[0];
    let dz = c.pos[2] - pos[2];
    let bearing_deg = dx.atan2(-dz).to_degrees().rem_euclid(360.0);
    const DIRS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let dir = DIRS[(((bearing_deg + 22.5).rem_euclid(360.0)) / 45.0) as usize % 8];
    // Convert metres to miles (note: ATS uses ~1:20 map scale, show real metric->mi * 1.0).
    Some((c.name.clone(), d2.sqrt() / 1609.34, dir))
}

#[derive(Clone, Debug)]
pub struct QuickJob {
    pub cargo: String,
    pub company: String,
    pub dist_mi: f64,
    pub pay_usd: u32,
}

#[derive(Clone, Debug, Default)]
pub struct QuickJobCatalog {
    pub jobs: Vec<QuickJob>,
    pub active_idx: Option<usize>,
}

impl QuickJobCatalog {
    pub fn load(vfs: &Vfs) -> Self {
        let (mut companies, _) = vfs.list("/def/company");
        companies.retain(|f| f.ends_with(".sii"));
        companies.sort();
        let (mut cargos, _) = vfs.list("/def/cargo");
        cargos.retain(|f| f.ends_with(".sii"));
        cargos.sort();

        let mut jobs = Vec::new();
        let n = cargos.len().min(8);
        for i in 0..n {
            let cargo = cargos[i]
                .strip_suffix(".sii")
                .unwrap_or(&cargos[i])
                .replace('_', " ");
            let company = if companies.is_empty() {
                "freight".to_string()
            } else {
                companies[i % companies.len()]
                    .strip_suffix(".sii")
                    .unwrap_or(&companies[i % companies.len()])
                    .replace('_', " ")
            };
            let dist_mi = 42.0 + (i as f64) * 18.5;
            let pay_usd = (1800 + i * 650) as u32;
            jobs.push(QuickJob {
                cargo,
                company,
                dist_mi,
                pay_usd,
            });
        }
        Self {
            jobs,
            active_idx: None,
        }
    }

    pub fn active(&self) -> Option<&QuickJob> {
        self.active_idx.and_then(|i| self.jobs.get(i))
    }

    pub fn cycle(&mut self) -> Option<&QuickJob> {
        if self.jobs.is_empty() {
            return None;
        }
        self.active_idx = match self.active_idx {
            None => Some(0),
            Some(i) if i + 1 < self.jobs.len() => Some(i + 1),
            Some(_) => None,
        };
        self.active()
    }
}

/// Discovers a lightweight ATS 1.32 trailer `.pmd` path from `/vehicle/trailer`.
pub fn find_trailer_pmd(vfs: &Vfs) -> Option<String> {
    let preferred = [
        "/vehicle/trailer/acid/acid.pmd",
        "/vehicle/trailer/acid/lod_01.pmd",
        "/vehicle/trailer/reefer/reefer.pmd",
        "/vehicle/trailer/reefer/lod_01.pmd",
        "/vehicle/trailer/box/box.pmd",
        "/vehicle/trailer/box/lod_01.pmd",
        "/vehicle/trailer/tank/tank.pmd",
        "/vehicle/trailer/tank/lod_01.pmd",
    ];
    if let Some(p) = preferred.iter().copied().find(|p| vfs.contains(p)) {
        return Some(p.to_string());
    }
    let (_, mut dirs) = vfs.list("/vehicle/trailer");
    dirs.sort();
    for d in dirs.iter().take(24) {
        let sub = format!("/vehicle/trailer/{d}");
        let (mut files, _) = vfs.list(&sub);
        files.sort();
        for f in &files {
            if f.ends_with(".pmd") && !f.contains("shadow") && !f.contains("ui_") {
                return Some(format!("{sub}/{f}"));
            }
        }
    }
    None
}

/// Articulated trailer hitch state following the W900 fifth wheel.
#[derive(Clone, Debug)]
pub struct TrailerState {
    pub instance_index: usize,
    pub path: String,
    pub yaw_deg: f64,
    pub hitch_local: Vec3,
    pub trailer_len: f64,
    pub coupled: bool,
}

impl TrailerState {
    /// Steps articulated hitch yaw and updates the trailer's truck-local transform.
    pub fn step(
        &mut self,
        dt: f64,
        truck_speed: f64,
        truck_yaw_deg: f64,
        truck_rot: Quat,
    ) -> (Vec3, Mat3) {
        if !self.coupled {
            return (Vec3::new(0.0, -500.0, 0.0), Mat3::IDENTITY);
        }
        let diff_rad = ((truck_yaw_deg - self.yaw_deg + 540.0).rem_euclid(360.0) - 180.0)
            .to_radians();
        let eff_speed = if truck_speed < 0.0 { truck_speed * 0.65 } else { truck_speed };
        let yaw_rate = (eff_speed / self.trailer_len) * diff_rad.sin();
        self.yaw_deg = (self.yaw_deg + yaw_rate.to_degrees() * dt).rem_euclid(360.0);
        // Clamp jackknife angle to +/- 55 deg.
        let clamped_diff = ((truck_yaw_deg - self.yaw_deg + 540.0).rem_euclid(360.0) - 180.0)
            .clamp(-55.0, 55.0);
        self.yaw_deg = (truck_yaw_deg - clamped_diff).rem_euclid(360.0);

        let rel_yaw = (self.yaw_deg - truck_yaw_deg).to_radians() as f32;
        let _ = truck_rot;
        let basis = Mat3::from_rotation_y(-rel_yaw);
        let center_local = self.hitch_local + basis * Vec3::new(0.0, 0.0, 4.6);
        (center_local, basis)
    }
}

/// Discovers a lightweight ATS 1.32 AI vehicle `.pmd` from `/vehicle/ai`.
pub fn find_ai_pmd(vfs: &Vfs) -> Option<String> {
    let preferred = [
        "/vehicle/ai/1951_oldsmobile_88/ai.pmd",
        "/vehicle/ai/sedan/ai.pmd",
        "/vehicle/ai/pickup/ai.pmd",
    ];
    if let Some(p) = preferred.iter().copied().find(|p| vfs.contains(p)) {
        return Some(p.to_string());
    }
    let (_, mut dirs) = vfs.list("/vehicle/ai");
    dirs.sort();
    for d in dirs.iter().take(24) {
        let sub = format!("/vehicle/ai/{d}");
        let cand = format!("{sub}/ai.pmd");
        if vfs.contains(&cand) {
            return Some(cand);
        }
        let (mut files, _) = vfs.list(&sub);
        files.sort();
        for f in &files {
            if f.ends_with(".pmd") && !f.contains("shadow") && !f.contains("ui_") {
                return Some(format!("{sub}/{f}"));
            }
        }
    }
    None
}

/// Realistic linear-RGB automotive paint colors for AI traffic vehicles (no flat primer grey).
pub const AI_PAINT_PALETTE: [[f32; 3]; 10] = [
    [0.72, 0.74, 0.76], // Oxford White
    [0.06, 0.16, 0.42], // Deep Sapphire Blue
    [0.48, 0.50, 0.53], // Metallic Silver
    [0.52, 0.06, 0.06], // Crimson Red
    [0.44, 0.34, 0.21], // Desert Champagne / Bronze
    [0.06, 0.22, 0.12], // Forest Green
    [0.14, 0.16, 0.19], // Charcoal Graphite
    [0.62, 0.22, 0.05], // Burnt Copper / Sunset Orange
    [0.18, 0.34, 0.48], // Steel Sky Blue
    [0.34, 0.08, 0.14], // Burgundy Maroon
];

#[derive(Clone, Debug)]
pub struct AiAgent {
    pub instance_index: usize,
    pub seg_idx: usize,
    pub t: f64,
    pub speed_mps: f64,
    pub lane_offset: f64,
    pub dir: f64, // +1.0 or -1.0
    pub paint_color: [f32; 3],
}

pub fn spawn_ai_agents(count: usize, ground: &RoadGround, truck_pos: [f64; 3], base_inst: usize) -> Vec<AiAgent> {
    let segs = ground.segments();
    if segs.is_empty() || count == 0 {
        return Vec::new();
    }
    let mut ranked: Vec<(f64, usize)> = segs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let dx = s.mid[0] - truck_pos[0];
            let dz = s.mid[2] - truck_pos[2];
            (dx * dx + dz * dz, i)
        })
        .filter(|(d2, _)| *d2 > 25.0 * 25.0 && *d2 < 600.0 * 600.0)
        .collect();
    ranked.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let step = (ranked.len() / count.max(1)).max(1);
    let mut out = Vec::new();
    for (k, (_, seg_idx)) in ranked.into_iter().step_by(step).take(count).enumerate() {
        // Scramble index so adjacent spawned cars never share identical hues.
        let color_idx = (k * 3 + 1) % AI_PAINT_PALETTE.len();
        out.push(AiAgent {
            instance_index: base_inst + k,
            seg_idx,
            t: (k as f64 * 0.27) % 1.0,
            speed_mps: 11.0 + (k % 3) as f64 * 2.5,
            lane_offset: if k % 2 == 0 { 2.0 } else { -2.0 },
            dir: if k % 2 == 0 { 1.0 } else { -1.0 },
            paint_color: AI_PAINT_PALETTE[color_idx],
        });
    }
    out
}

pub fn step_ai_agent(
    agent: &mut AiAgent,
    dt: f64,
    ground: &RoadGround,
    truck_pos: [f64; 3],
    truck_rot: Quat,
) -> (Vec3, Mat3) {
    let segs = ground.segments();
    if segs.is_empty() {
        return (Vec3::new(0.0, -500.0, 0.0), Mat3::IDENTITY);
    }
    let s = &segs[agent.seg_idx % segs.len()];
    let dx = s.b[0] - s.a[0];
    let dz = s.b[2] - s.a[2];
    let len = (dx * dx + dz * dz).sqrt().max(1.0);
    agent.t += agent.dir * (agent.speed_mps / len) * dt;
    if agent.t >= 1.0 {
        agent.t = 0.0;
        agent.seg_idx = (agent.seg_idx + 1) % segs.len();
    } else if agent.t < 0.0 {
        agent.t = 1.0;
        agent.seg_idx = (agent.seg_idx + segs.len() - 1) % segs.len();
    }
    let s = &segs[agent.seg_idx % segs.len()];
    let wx = s.a[0] + (s.b[0] - s.a[0]) * agent.t;
    let wy = s.a[1] + (s.b[1] - s.a[1]) * agent.t;
    let wz = s.a[2] + (s.b[2] - s.a[2]) * agent.t;
    let yaw_deg = if agent.dir >= 0.0 {
        s.yaw_deg
    } else {
        (s.yaw_deg + 180.0).rem_euclid(360.0)
    };
    let yaw_rad = yaw_deg.to_radians();
    let rx = yaw_rad.cos() * agent.lane_offset;
    let rz = yaw_rad.sin() * agent.lane_offset;
    let world_delta = Vec3::new(
        (wx + rx - truck_pos[0]) as f32,
        (wy - truck_pos[1]) as f32,
        (wz + rz - truck_pos[2]) as f32,
    );
    let inv_truck = truck_rot.inverse();
    let local_pos = inv_truck * world_delta;
    let local_rot = inv_truck * Quat::from_rotation_y(-yaw_rad as f32);
    (local_pos, Mat3::from_quat(local_rot))
}

/// Scores an ATS 1.32 `.ogg` filename for suitability as a seamless looping diesel engine sound.
pub fn score_engine_ogg(vpath: &str) -> i32 {
    let lower = vpath.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if !name.ends_with(".ogg") {
        return i32::MIN;
    }
    let bad = [
        "start", "stop", "horn", "air", "brake", "blink", "shift", "gear", "reverse",
        "door", "wiper", "beep", "warn", "click", "tick", "switch", "menu", "ui_",
        "crash", "scrape", "bump", "turbo_off", "retarder",
    ];
    if bad.iter().any(|b| name.contains(b)) {
        return -100;
    }
    let mut score = 0i32;
    if lower.contains("kenworth") || lower.contains("w900") {
        score += 30;
    }
    if lower.contains("/engine/") || lower.contains("eng_") {
        score += 25;
    }
    if name.contains("idle") {
        score += 50;
    }
    if name.contains("loaded") || name.contains("rpm") || name.contains("1000") || name.contains("1200") {
        score += 20;
    }
    if lower.contains("/int/") || name.contains("int_") {
        score += 10;
    }
    if lower.contains("/ext/") || name.contains("ext_") {
        score += 8;
    }
    if name.contains("loop") {
        score += 15;
    }
    score
}

/// Extracts the best continuous legacy `.ogg` engine loop from ATS 1.32 archives into `cache_dir`.
/// Returns `(disk_path, vfs_path)` if found.
pub fn extract_legacy_ogg(vfs: &Vfs, cache_dir: &str) -> Option<(String, String)> {
    let roots = [
        "/sound/truck/kenworth_w900/int",
        "/sound/truck/kenworth_w900/ext",
        "/sound/truck/kenworth_w900",
        "/sound/truck/default",
        "/sound/truck",
        "/sound",
    ];
    let mut best: Option<(i32, String)> = None;
    for root in roots {
        let (mut files, mut dirs) = vfs.list(root);
        files.sort();
        for f in files.iter().filter(|f| f.ends_with(".ogg")) {
            let vp = format!("{root}/{f}");
            let sc = score_engine_ogg(&vp);
            if sc > best.as_ref().map_or(-50, |(bs, _)| *bs) {
                best = Some((sc, vp));
            }
        }
        dirs.sort();
        for d in dirs.iter().take(10) {
            let sub = format!("{root}/{d}");
            let (mut sfiles, mut sdirs) = vfs.list(&sub);
            sfiles.sort();
            for f in sfiles.iter().filter(|f| f.ends_with(".ogg")) {
                let vp = format!("{sub}/{f}");
                let sc = score_engine_ogg(&vp);
                if sc > best.as_ref().map_or(-50, |(bs, _)| *bs) {
                    best = Some((sc, vp));
                }
            }
            sdirs.sort();
            for sd in sdirs.iter().take(6) {
                let sub2 = format!("{sub}/{sd}");
                let (mut s2files, _) = vfs.list(&sub2);
                s2files.sort();
                for f in s2files.iter().filter(|f| f.ends_with(".ogg")) {
                    let vp = format!("{sub2}/{f}");
                    let sc = score_engine_ogg(&vp);
                    if sc > best.as_ref().map_or(-50, |(bs, _)| *bs) {
                        best = Some((sc, vp));
                    }
                }
            }
        }
        if best.as_ref().is_some_and(|(sc, _)| *sc >= 60) {
            break;
        }
    }
    let (_, vpath) = best?;
    let bytes = vfs.read(&vpath).ok()?;
    let out = Path::new(cache_dir).join("engine_loop.ogg");
    std::fs::write(&out, &bytes).ok()?;
    Some((out.to_string_lossy().into_owned(), vpath))
}
