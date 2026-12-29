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
use wts_render::gpu_types::{ENV_ON, ENV_SCHLICK, FX_DIF, FX_UNLIT, pack_env};
use wts_render::scene::material_info;
use wts_render::{Renderer, SharedChunk, SharedMaterial, SharedMesh, SharedShading, SharedTexture};
use wts_world::Loaded;

use crate::find_first_with_ext;

/// A single road segment used for spawning on asphalt and snapping ground height.
#[derive(Clone, Copy, Debug)]
pub struct RoadSeg {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub mid: [f64; 3],
    pub yaw_deg: f64,
}

#[derive(Clone, Debug)]
pub struct MapPolyline {
    /// `0` = prefab connector/map edge, `1` = local road, `2` = highway, `3` = wide interstate.
    pub kind: u8,
    pub mid: [f64; 2],
    pub pts: Vec<[f64; 2]>,
}

#[derive(Clone, Copy, Debug)]
pub struct MapPad {
    pub cx: f64,
    pub cz: f64,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct MapMarker {
    /// `g` gas, `s` service, `c` company, `d` dealer, `p` parking, `T` city.
    pub kind: char,
    pub x: f64,
    pub z: f64,
    pub label: String,
}

/// Lightweight road/terrain height sampler and connected 2D Route Advisor map index.
#[derive(Clone, Debug, Default)]
pub struct RoadGround {
    segs: Vec<RoadSeg>,
    fallback_nodes: Vec<[f64; 3]>,
    polylines: Vec<MapPolyline>,
    pads: Vec<MapPad>,
    markers: Vec<MapMarker>,
    map_colors_hex: Option<String>,
}

fn abgr_to_rrggbb(raw: &str) -> Option<String> {
    let s = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
    let v = u32::from_str_radix(s, 16).ok()?;
    let r = v & 0xff;
    let g = (v >> 8) & 0xff;
    let b = (v >> 16) & 0xff;
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

fn parse_map_data_colors(vfs: &Vfs) -> Option<String> {
    let units = wts_formats::defs::units(vfs, "/def/map_data.sii");
    let u = units.iter().find(|u| u.kind == "map_data")?;
    let road = u
        .get("road_color")
        .and_then(abgr_to_rrggbb)
        .unwrap_or_else(|| "#9a988f".to_string());
    let hwy = u
        .get("road_discovered_color")
        .and_then(abgr_to_rrggbb)
        .unwrap_or_else(|| "#eeb834".to_string());
    let route = u
        .get("navigation_color")
        .and_then(abgr_to_rrggbb)
        .unwrap_or_else(|| "#e42a22".to_string());
    let prefab = u
        .get("prefab_color")
        .and_then(abgr_to_rrggbb)
        .unwrap_or_else(|| "#525045".to_string());
    Some(format!("{road},{hwy},{route},{prefab}"))
}

fn sample_ppd_curve_world(
    curve: &wts_formats::ppd::NavCurve,
    at: glam::DVec3,
    rot: glam::DQuat,
) -> Vec<[f64; 2]> {
    let p0 = glam::Vec3::from(curve.start).as_dvec3();
    let p1 = glam::Vec3::from(curve.end).as_dvec3();
    let len = f64::from(curve.length).max(p0.distance(p1)).max(1.0);
    let q0 = glam::DQuat::from_xyzw(
        f64::from(curve.start_rotation[1]),
        f64::from(curve.start_rotation[2]),
        f64::from(curve.start_rotation[3]),
        f64::from(curve.start_rotation[0]),
    )
    .normalize();
    let q1 = glam::DQuat::from_xyzw(
        f64::from(curve.end_rotation[1]),
        f64::from(curve.end_rotation[2]),
        f64::from(curve.end_rotation[3]),
        f64::from(curve.end_rotation[0]),
    )
    .normalize();
    let m0 = (q0 * glam::DVec3::NEG_Z) * len;
    let m1 = (q1 * glam::DVec3::NEG_Z) * len;
    let steps = ((len / 8.0).ceil() as usize).clamp(2, 6);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        let local = p0 * h00 + m0 * h10 + p1 * h01 + m1 * h11;
        let w = at + rot * local;
        pts.push([w.x, w.z]);
    }
    pts
}

impl RoadGround {
    pub fn from_loaded(loaded: &Loaded) -> Self {
        Self::build_internal(loaded, None, None)
    }

    pub fn from_loaded_with_vfs(
        loaded: &Loaded,
        vfs: &Vfs,
        defs: &wts_formats::defs::WorldDefs,
    ) -> Self {
        Self::build_internal(loaded, Some(vfs), Some(defs))
    }

    fn build_internal(
        loaded: &Loaded,
        vfs: Option<&Vfs>,
        defs: Option<&wts_formats::defs::WorldDefs>,
    ) -> Self {
        use std::collections::HashMap;
        use wts_formats::map::kdop::node_position;

        let fallback_nodes: Vec<[f64; 3]> = loaded.nodes.values().map(node_position).collect();
        let mut segs = Vec::new();
        let mut polylines = Vec::new();
        let mut pads = Vec::new();
        let mut markers = Vec::new();
        let mut ppd_cache: HashMap<String, Option<wts_formats::ppd::Descriptor>> = HashMap::new();

        for it in &loaded.items {
            match &it.data {
                ItemData::Road(r) => {
                    if let (Some(n0), Some(n1)) = (loaded.node(r.node0_uid), loaded.node(r.node1_uid)) {
                        let a = node_position(n0);
                        let b = node_position(n1);
                        let dx = b[0] - a[0];
                        let dz = b[2] - a[2];
                        let len2 = dx * dx + dz * dz;
                        if len2 < 4.0 {
                            continue;
                        }
                        let len = len2.sqrt().max(f64::from(r.length));
                        // Forward in Open Truck Sim is (sin(yaw), 0, -cos(yaw))
                        let yaw_deg = dx.atan2(-dz).to_degrees().rem_euclid(360.0);
                        let mid = [
                            0.5 * (a[0] + b[0]),
                            0.5 * (a[1] + b[1]),
                            0.5 * (a[2] + b[2]),
                        ];
                        segs.push(RoadSeg { a, b, mid, yaw_deg });

                        let look_tok = r.road_look.to_string().to_ascii_lowercase();
                        let road_offset = defs
                            .and_then(|d| d.road_looks.get(&look_tok))
                            .and_then(|u| u.get("road_offset"))
                            .and_then(|s| s.trim().parse::<f32>().ok())
                            .unwrap_or(0.0);
                        let kind = if road_offset > 1.0
                            || look_tok.contains("frw")
                            || look_tok.contains("inter")
                            || look_tok.contains("hw3")
                            || look_tok.contains("tmpl1")
                        {
                            3u8
                        } else if road_offset > 0.2
                            || look_tok.contains("hw")
                            || look_tok.contains("us_") && len >= 55.0
                            || len >= 85.0
                        {
                            2u8
                        } else {
                            1u8
                        };

                        let steps = ((len / 14.0).ceil() as usize).clamp(2, 10);
                        let mut pts = Vec::with_capacity(steps + 1);
                        for i in 0..=steps {
                            let (p, _) = wts_world::build::hermite(n0, n1, i as f64 / steps as f64);
                            pts.push([p.x, p.z]);
                        }
                        polylines.push(MapPolyline {
                            kind,
                            mid: [mid[0], mid[2]],
                            pts,
                        });
                    }
                }
                ItemData::Prefab(p) => {
                    let (Some(vfs_ref), Some(defs_ref)) = (vfs, defs) else {
                        continue;
                    };
                    let Some(node) = p.head.node_uids.first().and_then(|u| loaded.node(*u)) else {
                        continue;
                    };
                    let token = p.head.model.to_string();
                    let Some(ppd_path) = defs_ref
                        .prefabs
                        .get(&token)
                        .and_then(|u| u.get("prefab_desc"))
                    else {
                        continue;
                    };
                    let desc_opt = ppd_cache
                        .entry(ppd_path.to_string())
                        .or_insert_with(|| {
                            vfs_ref
                                .read(ppd_path)
                                .ok()
                                .and_then(|b| wts_formats::ppd::parse(&b).ok())
                        });
                    let Some(desc) = desc_opt.as_ref() else {
                        continue;
                    };
                    let Some(origin) = desc.nodes.get(usize::from(p.head.origin_index)) else {
                        continue;
                    };
                    let dir = Vec3::from(origin.direction);
                    let ppd_yaw = f64::from((-dir.x).atan2(-dir.z));
                    let nq = glam::DQuat::from_xyzw(
                        f64::from(node.rotation[1]),
                        f64::from(node.rotation[2]),
                        f64::from(node.rotation[3]),
                        f64::from(node.rotation[0]),
                    )
                    .normalize();
                    let rot = nq * glam::DQuat::from_rotation_y(-ppd_yaw);
                    let at = glam::DVec3::from_array(node_position(node))
                        - rot * Vec3::from(origin.position).as_dvec3();

                    // Shaded intersection / company yard pad from map_points extent.
                    if !desc.map_points.is_empty() {
                        let (mut sx, mut sz) = (0.0f64, 0.0f64);
                        let mut world_mp = Vec::with_capacity(desc.map_points.len());
                        for mp in &desc.map_points {
                            let w = at + rot * Vec3::from(mp.position).as_dvec3();
                            sx += w.x;
                            sz += w.z;
                            world_mp.push((w.x, w.z, mp));
                        }
                        let inv = 1.0 / world_mp.len() as f64;
                        let (cx, cz) = (sx * inv, sz * inv);
                        let max_r = world_mp
                            .iter()
                            .map(|(x, z, _)| (x - cx).hypot(z - cz))
                            .fold(10.0f64, f64::max)
                            .clamp(10.0, 62.0) as f32;
                        pads.push(MapPad { cx, cz, radius: max_r });

                        // Connected map_points polygon/yard edges (deduplicated i < j).
                        for (i, &(x0, z0, mp)) in world_mp.iter().enumerate() {
                            let cnt = (mp.count as usize).min(mp.neighbours.len());
                            for &nb in &mp.neighbours[..cnt] {
                                let j = nb as usize;
                                if j > i && j < world_mp.len() {
                                    let (x1, z1, _) = world_mp[j];
                                    polylines.push(MapPolyline {
                                        kind: 0,
                                        mid: [0.5 * (x0 + x1), 0.5 * (z0 + z1)],
                                        pts: vec![[x0, z0], [x1, z1]],
                                    });
                                }
                            }
                        }
                    }

                    // Smooth PPD nav_curves so ramps, T-junctions, and turns connect seamlessly.
                    for c in desc.curves.iter().take(24) {
                        let pts = sample_ppd_curve_world(c, at, rot);
                        if pts.len() >= 2 {
                            let m = pts[pts.len() / 2];
                            polylines.push(MapPolyline {
                                kind: 0,
                                mid: m,
                                pts,
                            });
                        }
                    }

                    // Authentic SCS spawn-point icons (gas, service, company, dealer, parking).
                    let mut seen_kinds = 0u8;
                    for sp in &desc.spawn_points {
                        let (ch, bit) = match sp.kind_name {
                            "gas" => ('g', 1u8),
                            "service" => ('s', 2u8),
                            "company" | "company_unload" | "unload_easy" => ('c', 4u8),
                            "truck_dealer" => ('d', 8u8),
                            "parking" | "truck_stop" | "garage" => ('p', 16u8),
                            _ => continue,
                        };
                        if seen_kinds & bit != 0 {
                            continue;
                        }
                        seen_kinds |= bit;
                        let w = at + rot * Vec3::from(sp.position).as_dvec3();
                        markers.push(MapMarker {
                            kind: ch,
                            x: w.x,
                            z: w.z,
                            label: String::new(),
                        });
                    }
                }
                ItemData::City(c) => {
                    if let Some(n) = loaded.node(c.node_uid) {
                        let np = node_position(n);
                        let raw = wts_formats::token_text(c.city.0);
                        if !raw.is_empty() {
                            let nice = raw
                                .split('_')
                                .map(|w| {
                                    let mut ch = w.chars();
                                    match ch.next() {
                                        Some(f) => format!("{}{}", f.to_ascii_uppercase(), ch.as_str()),
                                        None => String::new(),
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join(" ");
                            markers.push(MapMarker {
                                kind: 'T',
                                x: np[0],
                                z: np[2],
                                label: nice,
                            });
                        }
                    }
                }
                ItemData::Company(c) => {
                    if let Some(n) = loaded.node(c.node_uid) {
                        let np = node_position(n);
                        markers.push(MapMarker {
                            kind: 'c',
                            x: np[0],
                            z: np[2],
                            label: String::new(),
                        });
                    }
                }
                ItemData::Service(s) => {
                    if let Some(n) = loaded.node(s.node_uid) {
                        let np = node_position(n);
                        markers.push(MapMarker {
                            kind: 's',
                            x: np[0],
                            z: np[2],
                            label: String::new(),
                        });
                    }
                }
                ItemData::FuelPump(f) => {
                    if let Some(n) = loaded.node(f.node_uid) {
                        let np = node_position(n);
                        markers.push(MapMarker {
                            kind: 'g',
                            x: np[0],
                            z: np[2],
                            label: String::new(),
                        });
                    }
                }
                _ => {}
            }
        }

        let map_colors_hex = vfs.and_then(parse_map_data_colors);

        Self {
            segs,
            fallback_nodes,
            polylines,
            pads,
            markers,
            map_colors_hex,
        }
    }

    /// Emits truck pose + nearby connected curved road splines, prefab curves/map_points,
    /// intersection pads, map icons, and `def/map_data.sii` colors:
    /// `tx,tz,tyaw|C:road,hwy,route,prefab|A:cx,cz,r;...|P:x0,z0,x1,z1,...;...|R:k,x0,z0,...;...|I:g,x,z;T,x,z,City;...`
    pub fn minimap_payload(&self, truck_pos: [f64; 3], truck_yaw_deg: f64, radius: f64, max_segs: usize) -> String {
        use std::fmt::Write;
        const MAX_BYTES: usize = 28_000;
        let r2 = radius * radius;
        let mut out = String::with_capacity(8192);
        let _ = write!(out, "{:.1},{:.1},{:.1}", truck_pos[0], truck_pos[2], truck_yaw_deg);

        if let Some(ref cols) = self.map_colors_hex {
            let _ = write!(out, "|C:{cols}");
        }

        // Prefab intersection / company yard pads.
        let mut near_pads: Vec<(f64, &MapPad)> = self
            .pads
            .iter()
            .filter_map(|p| {
                let d2 = (p.cx - truck_pos[0]).powi(2) + (p.cz - truck_pos[2]).powi(2);
                (d2 <= r2 * 1.2).then_some((d2, p))
            })
            .collect();
        near_pads.sort_by(|a, b| a.0.total_cmp(&b.0));
        if !near_pads.is_empty() {
            out.push_str("|A:");
            for (i, (_, p)) in near_pads.iter().take(40).enumerate() {
                if i > 0 {
                    out.push(';');
                }
                let _ = write!(
                    out,
                    "{:.0},{:.0},{:.0}",
                    p.cx - truck_pos[0],
                    p.cz - truck_pos[2],
                    p.radius
                );
            }
        }

        // Sort polylines nearest-first so local roads and junctions always fit inside budget.
        let mut near_poly: Vec<(f64, &MapPolyline)> = self
            .polylines
            .iter()
            .filter_map(|pl| {
                let d2 = (pl.mid[0] - truck_pos[0]).powi(2) + (pl.mid[1] - truck_pos[2]).powi(2);
                (d2 <= r2).then_some((d2, pl))
            })
            .collect();
        near_poly.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Prefab curves & map_points edges (P:).
        let mut wrote_p = false;
        let mut count_p = 0usize;
        for (_, pl) in &near_poly {
            if pl.kind != 0 || pl.pts.len() < 2 {
                continue;
            }
            if out.len() > MAX_BYTES / 2 || count_p >= max_segs {
                break;
            }
            if !wrote_p {
                out.push_str("|P:");
                wrote_p = true;
            } else {
                out.push(';');
            }
            for (j, pt) in pl.pts.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{:.0},{:.0}", pt[0] - truck_pos[0], pt[1] - truck_pos[2]);
            }
            count_p += 1;
        }

        // Curved Hermite road splines (R:k,x0,z0,x1,z1,...).
        let mut wrote_r = false;
        let mut count_r = 0usize;
        for (_, pl) in &near_poly {
            if pl.kind == 0 || pl.pts.len() < 2 {
                continue;
            }
            if out.len() > MAX_BYTES - 2048 || count_r >= max_segs {
                break;
            }
            if !wrote_r {
                out.push_str("|R:");
                wrote_r = true;
            } else {
                out.push(';');
            }
            let _ = write!(out, "{}", pl.kind);
            for pt in &pl.pts {
                let _ = write!(out, ",{:.0},{:.0}", pt[0] - truck_pos[0], pt[1] - truck_pos[2]);
            }
            count_r += 1;
        }

        // Map icons (gas/service/company/dealer/parking) & nearby city labels (I:).
        let mut near_markers: Vec<(f64, &MapMarker)> = self
            .markers
            .iter()
            .filter_map(|m| {
                let d2 = (m.x - truck_pos[0]).powi(2) + (m.z - truck_pos[2]).powi(2);
                let lim = if m.kind == 'T' { r2 * 9.0 } else { r2 * 1.4 };
                (d2 <= lim).then_some((d2, m))
            })
            .collect();
        near_markers.sort_by(|a, b| a.0.total_cmp(&b.0));
        if !near_markers.is_empty() && out.len() < MAX_BYTES - 256 {
            out.push_str("|I:");
            for (i, (_, m)) in near_markers.iter().take(28).enumerate() {
                if out.len() > MAX_BYTES - 64 {
                    break;
                }
                if i > 0 {
                    out.push(';');
                }
                let _ = write!(
                    out,
                    "{},{:.0},{:.0}",
                    m.kind,
                    m.x - truck_pos[0],
                    m.z - truck_pos[2]
                );
                if !m.label.is_empty() {
                    out.push(',');
                    out.push_str(&m.label.replace([';', '|', ','], " "));
                }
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
    pub gear_sel: i8, // 1 = D, 0 = N, -1 = R
    pub park_brake: bool,
}

impl TruckState {
    pub fn speed_mph(&self) -> f64 {
        self.speed.abs() * 2.23694
    }

    pub fn gear_label(&self) -> &'static str {
        if self.park_brake {
            "P"
        } else if self.gear_sel < 0 {
            "R"
        } else if self.gear_sel == 0 {
            "N"
        } else if self.speed.abs() <= 0.25 {
            "D"
        } else {
            let mph = self.speed_mph();
            match mph {
                m if m < 7.0 => "D1",
                m if m < 13.0 => "D2",
                m if m < 20.0 => "D3",
                m if m < 27.0 => "D4",
                m if m < 35.0 => "D5",
                m if m < 43.0 => "D6",
                m if m < 51.0 => "D7",
                m if m < 59.0 => "D8",
                m if m < 68.0 => "D9",
                _ => "D10",
            }
        }
    }

    /// 12-speed automatic display label (`P`, `R`, `N`, `D`, `D1`..`D12`) for the in-cab LCD cluster.
    pub fn dash_gear_label(&self) -> &'static str {
        if self.park_brake {
            "P"
        } else if self.gear_sel < 0 {
            "R"
        } else if self.gear_sel == 0 {
            "N"
        } else if self.speed.abs() <= 0.25 {
            "D"
        } else {
            let mph = self.speed_mph();
            match mph {
                m if m < 5.0 => "D1",
                m if m < 10.0 => "D2",
                m if m < 15.0 => "D3",
                m if m < 21.0 => "D4",
                m if m < 27.0 => "D5",
                m if m < 33.0 => "D6",
                m if m < 39.0 => "D7",
                m if m < 45.0 => "D8",
                m if m < 51.0 => "D9",
                m if m < 57.0 => "D10",
                m if m < 64.0 => "D11",
                _ => "D12",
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

        // Strict P / D / N / R longitudinal dynamics (BRAKE NEVER auto-reverses in D).
        if self.park_brake {
            let stop_f = 24.0 * dt;
            if self.speed.abs() <= stop_f {
                self.speed = 0.0;
            } else {
                self.speed -= self.speed.signum() * stop_f;
            }
        } else {
            if throttle > 0.01 {
                if self.gear_sel > 0 {
                    // Drive (D): accelerate forward.
                    self.speed += 8.5 * throttle * dt;
                } else if self.gear_sel < 0 {
                    // Reverse (R): accelerate backward.
                    self.speed -= 5.2 * throttle * dt;
                }
                // Neutral (N): engine revs in place (no wheel thrust).
            }
            if brake > 0.01 {
                // BRAKE always decelerates toward 0 MPH and holds stationary.
                let decel = 16.5 * brake * dt;
                if self.speed.abs() <= decel {
                    self.speed = 0.0;
                } else {
                    self.speed -= self.speed.signum() * decel;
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
        }
        // Strictly clamp direction to the selected gear (no reverse in D, no forward in R).
        if self.gear_sel > 0 && self.speed < 0.0 {
            self.speed = 0.0;
        } else if self.gear_sel < 0 && self.speed > 0.0 {
            self.speed = 0.0;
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
    pub(crate) paint_mats: Vec<bool>,
    pub(crate) locators: Vec<(String, Vec3, usize)>,
    pub(crate) vis_mask: Option<Vec<bool>>,
    pub(crate) extras: u32,
    pub(crate) variant_name: String,
    pub(crate) bound_tex: usize,
    pub(crate) radius_y: f32,
    pub(crate) bbox_min: Vec3,
    pub(crate) bbox_max: Vec3,
    pub(crate) has_dash_screen: bool,
    pub(crate) has_gps_screen: bool,
    pub(crate) dash_orient: crate::cab_screens::ScreenOrientation,
    pub(crate) gps_orient: crate::cab_screens::ScreenOrientation,
    pub(crate) dash_slot_info: String,
    pub(crate) gps_slot_info: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatRole {
    Body,
    AiBody,
    Tire,
    Rim,
    Interior,
}

/// Identifies SCS placeholder LCD cluster (`DASH-BOARD`) and GPS screen slots inside cab interiors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteriorScreen {
    Dash,
    Gps,
}

pub fn classify_interior_screen(
    abs_mat: &str,
    tex_path: Option<&str>,
    raw_mat: &str,
) -> Option<InteriorScreen> {
    let mat_l = abs_mat.to_ascii_lowercase();
    let tex_l = tex_path.unwrap_or("").to_ascii_lowercase();
    let raw_l = raw_mat.to_ascii_lowercase();

    let is_gps = tex_l.contains("/share/gps")
        || tex_l.contains("gps.tobj")
        || tex_l.contains("gps.dds")
        || tex_l.contains("gps_screen")
        || tex_l.contains("gps_display")
        || tex_l.contains("navi_screen")
        || mat_l.ends_with("/gps.mat")
        || mat_l.contains("gps_screen")
        || mat_l.contains("gps_display")
        || mat_l.contains("navi_screen")
        || raw_l.contains("/share/gps.tobj")
        || raw_l.contains("gps_screen.tobj");
    if is_gps {
        return Some(InteriorScreen::Gps);
    }

    let is_dash = tex_l.contains("/share/dashboard")
        || tex_l.contains("dashboard.tobj")
        || tex_l.contains("dashboard.dds")
        || tex_l.contains("ui_dashboard")
        || tex_l.contains("dash_screen")
        || tex_l.contains("dash_display")
        || mat_l.ends_with("/dashboard.mat")
        || mat_l.contains("ui_dashboard")
        || mat_l.contains("dash_screen")
        || mat_l.contains("dash_display")
        || raw_l.contains("/share/dashboard.tobj")
        || raw_l.contains("ui_dashboard.tobj");
    if is_dash {
        return Some(InteriorScreen::Dash);
    }
    None
}

/// Returns true for AI vehicle body shell materials that should receive varied automotive paint
/// colors and specular clearcoat instead of flat matte primer grey.
pub fn is_ai_paint_material(
    eff_lower: &str,
    abs_lower: &str,
    tex_lower: &str,
    is_glass: bool,
    is_chrome: bool,
    is_shadow_only: bool,
) -> bool {
    if is_glass || is_chrome || is_shadow_only {
        return false;
    }
    let excl = [
        "tire", "tyre", "wheel", "rim", "rubber", "lamp", "light", "headlight", "taillight",
        "brake_light", "plate", "license", "glass", "window", "windshield", "interior",
        "under", "bottom", "chassis", "exhaust", "grille", "grill", "mirror", "emblem",
        "logo", "badge", "wiper", "dash", "seat", "carpet", "mat_",
    ];
    let has_explicit_paint = eff_lower.contains("truckpaint")
        || eff_lower.contains("carpaint")
        || abs_lower.contains("paint")
        || abs_lower.contains("car_color")
        || abs_lower.contains("body_color")
        || abs_lower.contains("lacquer")
        || tex_lower.contains("paint")
        || tex_lower.contains("car_color");
    if has_explicit_paint {
        return !excl.iter().any(|k| abs_lower.contains(k));
    }
    // Many ATS 1.32 AI cars use `eut2.dif.spec.add.env` on `body.mat` or `color.mat` with a neutral grey AO texture.
    let is_body_name = abs_lower.contains("body")
        || abs_lower.contains("color")
        || abs_lower.contains("car_")
        || tex_lower.contains("body")
        || tex_lower.contains("generic")
        || tex_lower.contains("main_color")
        || tex_lower.contains("base_color");
    let is_excluded = excl
        .iter()
        .any(|k| abs_lower.contains(k) || tex_lower.contains(k));
    let has_env_paint = eff_lower.contains("add.env") || eff_lower.contains("dif.spec");
    is_body_name && !is_excluded && has_env_paint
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
    let mut paint_mats = Vec::with_capacity(look_mats.len());
    let mut mat_screen: Vec<Option<InteriorScreen>> = Vec::with_capacity(look_mats.len());
    let mut mat_abs_names: Vec<String> = Vec::with_capacity(look_mats.len());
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
        let abs_lower = abs.to_ascii_lowercase();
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
        let screen_kind = if role == MatRole::Interior && !hidden {
            classify_interior_screen(&abs, tex_cand.as_deref(), &raw_text)
        } else {
            None
        };
        let hide_in_cab = is_glass
            || (matches!(role, MatRole::Body | MatRole::AiBody)
                && (tex_lower.contains("interior_clr") || tex_lower.contains("wpass")));
        mat_is_shadow.push(hidden);
        glass_mats.push(hide_in_cab);
        mat_screen.push(screen_kind);
        mat_abs_names.push(format!(
            "{}({})",
            abs.rsplit('/').next().unwrap_or(&abs),
            tex_cand
                .as_deref()
                .and_then(|t| t.rsplit('/').next())
                .unwrap_or("-")
        ));

        let is_chrome = eff_lower.contains("chrome")
            || eff_lower.contains("metal")
            || abs_lower.contains("chrome")
            || (raw_lower.contains("env_factor")
                && !is_truckpaint
                && !is_glass
                && role != MatRole::AiBody);
        let is_ai_paint = role == MatRole::AiBody
            && is_ai_paint_material(
                &eff_lower,
                &abs_lower,
                &tex_lower,
                is_glass,
                is_chrome,
                is_shadow_only,
            );
        paint_mats.push(is_truckpaint || is_ai_paint);

        let loaded_tex = if hidden || screen_kind.is_some() {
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
        let mut env_k = mi.k;
        let kind;
        let mut flags = mi.flags & !0x04;

        let mut tex = loaded_tex.or_else(|| Some(fallback_tex.clone()));
        if let Some(sk) = screen_kind {
            // Backlit self-lit digital LCD / GPS screen (orientation updated after piece selection).
            kind = FX_UNLIT;
            tint = [1.0, 1.0, 1.0];
            specular = [0.06, 0.06, 0.06];
            shininess = 48.0;
            flags = 0;
            env_k = [0; 3];
            tex = Some(match sk {
                InteriorScreen::Dash => {
                    let k = crate::cab_screens::dash_screen_key();
                    bound_keys.insert(k);
                    SharedTexture {
                        key: k,
                        tex: crate::cab_screens::dash_placeholder_tex(
                            crate::cab_screens::ScreenOrientation::default(),
                        ),
                    }
                }
                InteriorScreen::Gps => {
                    let k = crate::cab_screens::gps_screen_key();
                    bound_keys.insert(k);
                    SharedTexture {
                        key: k,
                        tex: crate::cab_screens::gps_placeholder_tex(
                            crate::cab_screens::ScreenOrientation::default(),
                        ),
                    }
                }
            });
        } else if is_glass {
            kind = FX_DIF;
            tint = [0.05, 0.08, 0.12];
            specular = [0.95, 0.95, 0.95];
            shininess = 96.0;
            flags = 0;
            tex = Some(fallback_tex.clone());
        } else if is_ai_paint {
            // Varied per-agent automotive clearcoat paint (tint overridden per spawned car).
            // Uses ENV_ON | ENV_SCHLICK without ENV_VEHICLE so env_radiance reflects our sky dome.
            kind = FX_DIF;
            tint = [0.06, 0.16, 0.42];
            specular = [0.92, 0.92, 0.92];
            shininess = 96.0;
            flags = 0;
            env_k = pack_env(
                [0.58, 0.58, 0.58],
                ENV_ON | ENV_SCHLICK,
                [0.08, 0.90],
                [1.0, 1.0, 1.0, 0.0],
            );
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
                    MatRole::Body | MatRole::AiBody | MatRole::Interior => {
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

        let add_ambient = if screen_kind.is_some() {
            2.4
        } else if role == MatRole::Interior {
            mi.add_ambient.max(0.85)
        } else {
            mi.add_ambient
        };

        materials.push(SharedMaterial {
            key: path_hash(&abs)
                ^ u64::from(hidden)
                ^ (u64::from(is_truckpaint || is_ai_paint) << 1)
                ^ (u64::from(role == MatRole::Interior) << 2)
                ^ (u64::from(screen_kind.is_some()) << 3)
                ^ (u64::from(matches!(screen_kind, Some(InteriorScreen::Gps))) << 4),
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
                k: env_k,
                n: [0, 0],
            },
        });
    }
    if materials.is_empty() {
        let tint = match role {
            MatRole::Tire => [0.10, 0.10, 0.11],
            MatRole::Rim => [0.78, 0.80, 0.82],
            MatRole::Interior => [0.58, 0.56, 0.54],
            MatRole::Body | MatRole::AiBody => [0.58, 0.09, 0.08],
        };
        paint_mats.push(matches!(role, MatRole::Body | MatRole::AiBody));
        mat_screen.push(None);
        mat_abs_names.push("fallback".to_string());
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

    // Track interior screen slots, UV orientation, and promote the right-side screen to GPS if
    // both cluster LCD and infotainment screen on a truck (e.g. Kenworth T680) resolve to `dashboard`.
    let mut piece_mat_overrides: Vec<u32> = selected.iter().map(|p| p.material as u32).collect();
    let mut has_dash_screen = false;
    let mut has_gps_screen = false;
    let mut dash_orient = crate::cab_screens::ScreenOrientation::default();
    let mut gps_orient = crate::cab_screens::ScreenOrientation::default();
    let mut dash_slots = Vec::<String>::new();
    let mut gps_slots = Vec::<String>::new();

    if role == MatRole::Interior {
        let mut dash_pieces: Vec<(usize, f32)> = Vec::new();
        for (idx, p) in selected.iter().enumerate() {
            match mat_screen.get(p.material).copied().flatten() {
                Some(InteriorScreen::Gps) => {
                    has_gps_screen = true;
                    gps_orient = crate::cab_screens::detect_screen_orientation(&p.positions, &p.uvs);
                    let info = mat_abs_names.get(p.material).cloned().unwrap_or_default();
                    if !gps_slots.contains(&info) {
                        gps_slots.push(info);
                    }
                }
                Some(InteriorScreen::Dash) => {
                    let avg_x = if p.positions.is_empty() {
                        0.0
                    } else {
                        p.positions.iter().map(|v| v[0]).sum::<f32>() / p.positions.len() as f32
                    };
                    dash_pieces.push((idx, avg_x));
                }
                None => {}
            }
        }

        if !has_gps_screen && dash_pieces.len() >= 2 {
            let min_x = dash_pieces.iter().map(|(_, x)| *x).fold(f32::INFINITY, f32::min);
            let max_x = dash_pieces.iter().map(|(_, x)| *x).fold(f32::NEG_INFINITY, f32::max);
            if max_x - min_x > 0.20 {
                // Split at midpoint: leftmost (driver cluster) = Dash LCD, rightmost (center console) = GPS!
                let split_x = 0.5 * (min_x + max_x);
                let mut gps_mat_idx: Option<u32> = None;
                for (sel_idx, px) in dash_pieces {
                    let p = selected[sel_idx];
                    if px >= split_x {
                        let mat_i = match gps_mat_idx {
                            Some(m) => m,
                            None => {
                                let base_mi = p.material;
                                let mut gm = materials[base_mi].clone();
                                let orient = crate::cab_screens::detect_screen_orientation(
                                    &p.positions,
                                    &p.uvs,
                                );
                                gps_orient = orient;
                                let gk = crate::cab_screens::gps_screen_key();
                                gm.key = gk;
                                gm.texture = Some(SharedTexture {
                                    key: gk,
                                    tex: crate::cab_screens::gps_placeholder_tex(orient),
                                });
                                let new_idx = materials.len() as u32;
                                materials.push(gm);
                                glass_mats.push(false);
                                paint_mats.push(false);
                                gps_mat_idx = Some(new_idx);
                                let info = format!(
                                    "{}[split->gps]",
                                    mat_abs_names.get(base_mi).cloned().unwrap_or_default()
                                );
                                gps_slots.push(info);
                                has_gps_screen = true;
                                new_idx
                            }
                        };
                        piece_mat_overrides[sel_idx] = mat_i;
                    } else {
                        has_dash_screen = true;
                        dash_orient =
                            crate::cab_screens::detect_screen_orientation(&p.positions, &p.uvs);
                        let info = mat_abs_names.get(p.material).cloned().unwrap_or_default();
                        if !dash_slots.contains(&info) {
                            dash_slots.push(info);
                        }
                    }
                }
            } else {
                for (sel_idx, _) in dash_pieces {
                    let p = selected[sel_idx];
                    has_dash_screen = true;
                    dash_orient =
                        crate::cab_screens::detect_screen_orientation(&p.positions, &p.uvs);
                    let info = mat_abs_names.get(p.material).cloned().unwrap_or_default();
                    if !dash_slots.contains(&info) {
                        dash_slots.push(info);
                    }
                }
            }
        } else {
            for (sel_idx, _) in dash_pieces {
                let p = selected[sel_idx];
                has_dash_screen = true;
                dash_orient = crate::cab_screens::detect_screen_orientation(&p.positions, &p.uvs);
                let info = mat_abs_names.get(p.material).cloned().unwrap_or_default();
                if !dash_slots.contains(&info) {
                    dash_slots.push(info);
                }
            }
        }

        // Update placeholder textures to match the exact detected UV orientation.
        if has_dash_screen {
            let dk = crate::cab_screens::dash_screen_key();
            for m in &mut materials {
                if m.texture.as_ref().is_some_and(|t| t.key == dk) {
                    m.texture = Some(SharedTexture {
                        key: dk,
                        tex: crate::cab_screens::dash_placeholder_tex(dash_orient),
                    });
                }
            }
        }
        if has_gps_screen {
            let gk = crate::cab_screens::gps_screen_key();
            for m in &mut materials {
                if m.texture.as_ref().is_some_and(|t| t.key == gk) {
                    m.texture = Some(SharedTexture {
                        key: gk,
                        tex: crate::cab_screens::gps_placeholder_tex(gps_orient),
                    });
                }
            }
        }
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
        .zip(piece_mat_overrides.iter())
        .map(|(p, &mat_override)| MeshInput {
            material: mat_override,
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

    let dash_slot_info = if dash_slots.is_empty() {
        "none".to_string()
    } else {
        dash_slots.join(",")
    };
    let gps_slot_info = if gps_slots.is_empty() {
        "none".to_string()
    } else {
        gps_slots.join(",")
    };

    Some(CookedPart {
        mesh: Arc::new(mesh),
        materials,
        glass_mats,
        paint_mats,
        locators,
        vis_mask,
        extras: extra_offset,
        variant_name,
        bound_tex: bound_keys.len(),
        radius_y,
        bbox_min,
        bbox_max,
        has_dash_screen,
        has_gps_screen,
        dash_orient,
        gps_orient,
        dash_slot_info,
        gps_slot_info,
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

fn canonical_truck_id(value: &str) -> String {
    value
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if matches!(c, '.' | '-' | ' ') { '_' } else { c })
        .collect()
}

pub fn showroom_paint_tint(finish: &str) -> [f32; 3] {
    match finish.trim().to_ascii_lowercase().as_str() {
        "pacific blue" => [0.06, 0.16, 0.42],
        "desert gold" => [0.58, 0.31, 0.06],
        "graphite black" => [0.08, 0.09, 0.11],
        "arctic white" => [0.72, 0.75, 0.78],
        _ => [0.58, 0.09, 0.08],
    }
}

fn truck_model_from_definition(vfs: &Vfs, path: &str) -> Option<String> {
    let bytes = vfs.read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        if !matches!(key.trim(), "model" | "truck_model") {
            continue;
        }
        let Some(start) = value.find('"').map(|at| at + 1) else { continue };
        let Some(model) = value[start..].split('"').next() else { continue };
        if model.to_ascii_lowercase().ends_with(".pmd") && vfs.contains(model) {
            return Some(model.to_string());
        }
    }
    None
}

/// Resolves a specific truck ID without substituting another truck when the requested one is absent.
pub fn find_truck_pmd_by_id(vfs: &Vfs, truck_id: &str) -> Option<String> {
    if truck_id.trim().is_empty() {
        return find_truck_pmd(vfs);
    }
    let wanted = canonical_truck_id(truck_id);
    let root = "/vehicle/truck";
    let (_, mut dirs) = vfs.list(root);
    dirs.sort();
    for dir in dirs {
        if canonical_truck_id(&dir) != wanted {
            continue;
        }
        let path = format!("{root}/{dir}/truck.pmd");
        if vfs.contains(&path) {
            return Some(path);
        }
        if let Some(path) = find_first_with_ext(vfs, &format!("{root}/{dir}"), ".pmd", 2) {
            if !path.to_ascii_lowercase().contains("shadow")
                && !path.to_ascii_lowercase().contains("ui_")
            {
                return Some(path);
            }
        }
    }

    let defs_root = "/def/vehicle/truck";
    let (mut files, mut dirs) = vfs.list(defs_root);
    files.sort();
    dirs.sort();
    for file in files {
        let Some(stem) = file.strip_suffix(".sii") else { continue };
        if canonical_truck_id(stem) == wanted {
            if let Some(path) = truck_model_from_definition(vfs, &format!("{defs_root}/{file}")) {
                return Some(path);
            }
        }
    }
    for dir in dirs {
        if canonical_truck_id(&dir) != wanted {
            continue;
        }
        let subdir = format!("{defs_root}/{dir}");
        let (mut files, _) = vfs.list(&subdir);
        files.sort();
        for file in files.into_iter().filter(|f| f.ends_with(".sii")) {
            if let Some(path) = truck_model_from_definition(vfs, &format!("{subdir}/{file}")) {
                return Some(path);
            }
        }
    }
    None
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
    assemble_truck_chunk_for_id_with_paint(vfs, cache, truck_id, "Crimson Red")
}

pub fn assemble_truck_chunk_for_id_with_paint(
    vfs: &Vfs,
    cache: &Cache,
    truck_id: &str,
    paint_finish: &str,
) -> Option<AssembledTruck> {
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
    let paint_mats = truck.paint_mats;
    let mut materials = truck.materials;
    let paint_tint = showroom_paint_tint(paint_finish);
    for (material, is_paint) in materials.iter_mut().zip(paint_mats) {
        if is_paint {
            material.tint = paint_tint;
        }
    }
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
        gear_sel: 1,
        park_brake: false,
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
    pub has_dash_screen: bool,
    pub has_gps_screen: bool,
    pub dash_orient: crate::cab_screens::ScreenOrientation,
    pub gps_orient: crate::cab_screens::ScreenOrientation,
    pub dash_slot_info: String,
    pub gps_slot_info: String,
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
    let mut ai_agents = Vec::new();
    let mut ai_mat_bases: Vec<usize> = Vec::new();
    if let (Some(ap), Some((_, base_mi))) = (ai_part.as_ref(), ai_slot) {
        if actual_ai > 0 {
            ai_agents = crate::world_systems::spawn_ai_agents(actual_ai, ground, truck_pos, 0);
            for (k, ag) in ai_agents.iter().enumerate() {
                if k == 0 {
                    // Recolor slot 0 in place with the first agent's paint color.
                    for (local_mi, &is_paint) in ap.paint_mats.iter().enumerate() {
                        if is_paint {
                            if let Some(m) = materials.get_mut(base_mi + local_mi) {
                                m.tint = ag.paint_color;
                            }
                        }
                    }
                    ai_mat_bases.push(base_mi);
                } else {
                    let mat_base_k = materials.len();
                    for (local_mi, mut m) in ap.materials.iter().cloned().enumerate() {
                        if ap.paint_mats.get(local_mi).copied().unwrap_or(false) {
                            m.key = m.key.wrapping_add(((k as u64) + 1) * 0x9e37_79b9_7f4a_7c15);
                            m.tint = ag.paint_color;
                        }
                        materials.push(m);
                    }
                    ai_mat_bases.push(mat_base_k);
                }
            }
        }
    }

    let inst_cap = 1
        + usize::from(has_ext_glass)
        + usize::from(has_interior)
        + usize::from(swheel_part.is_some())
        + wheel_locs.len() * 2
        + usize::from(trailer_part.is_some())
        + ai_agents.len();
    let draw_cap = truck.mesh.submeshes.len()
        + int_model_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + int_anim_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + swheel_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + wheel_locs.len() * 12
        + trailer_part.as_ref().map_or(0, |p| p.mesh.submeshes.len())
        + ai_agents.len() * ai_part.as_ref().map_or(0, |p| p.mesh.submeshes.len());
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

    if let (Some(ap), Some((am_idx, _))) = (ai_part.as_ref(), ai_slot) {
        for (k, ag) in ai_agents.iter_mut().enumerate() {
            let mat_base_k = ai_mat_bases.get(k).copied().unwrap_or(0);
            let a_inst = chunk.instance([0.0, -500.0, 0.0], Mat3::IDENTITY.to_cols_array_2d());
            ag.instance_index = a_inst as usize;
            for (si, sub) in ap.mesh.submeshes.iter().enumerate() {
                let local_mi =
                    (sub.material as usize).min(ap.materials.len().saturating_sub(1));
                let mi = (mat_base_k + local_mi) as u32;
                let _ = if ap.extras > 0 {
                    chunk.draw_extras(am_idx, si as u32, a_inst, mi, ap.extras)
                } else {
                    chunk.draw(am_idx, si as u32, a_inst, mi)
                };
            }
        }
    }

    chunk.seal();

    let has_dash_screen = int_model_part.as_ref().is_some_and(|p| p.has_dash_screen)
        || int_anim_part.as_ref().is_some_and(|p| p.has_dash_screen);
    let has_gps_screen = int_model_part.as_ref().is_some_and(|p| p.has_gps_screen)
        || int_anim_part.as_ref().is_some_and(|p| p.has_gps_screen);
    let dash_orient = int_model_part
        .as_ref()
        .filter(|p| p.has_dash_screen)
        .or_else(|| int_anim_part.as_ref().filter(|p| p.has_dash_screen))
        .map_or_else(crate::cab_screens::ScreenOrientation::default, |p| p.dash_orient);
    let gps_orient = int_model_part
        .as_ref()
        .filter(|p| p.has_gps_screen)
        .or_else(|| int_anim_part.as_ref().filter(|p| p.has_gps_screen))
        .map_or_else(crate::cab_screens::ScreenOrientation::default, |p| p.gps_orient);
    let dash_slot_info = int_model_part
        .as_ref()
        .filter(|p| p.has_dash_screen)
        .or_else(|| int_anim_part.as_ref().filter(|p| p.has_dash_screen))
        .map_or_else(|| "none".to_string(), |p| p.dash_slot_info.clone());
    let gps_slot_info = int_model_part
        .as_ref()
        .filter(|p| p.has_gps_screen)
        .or_else(|| int_anim_part.as_ref().filter(|p| p.has_gps_screen))
        .map_or_else(|| "none".to_string(), |p| p.gps_slot_info.clone());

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
        has_dash_screen,
        has_gps_screen,
        dash_orient,
        gps_orient,
        dash_slot_info,
        gps_slot_info,
    })
}

/// Computes a smooth, speed-adaptive visual steering wheel angle (radians) so cab steering feels
/// responsive both during low-speed yard turns and at highway speeds (~±210° full lock).
pub fn steering_wheel_angle_rad(steer_rad: f64, speed_mps: f64, steer_in: f32) -> f32 {
    let max_steer_rad = (30.0 / (1.0 + speed_mps.abs() * 0.045))
        .clamp(9.0, 30.0)
        .to_radians();
    let wheel_norm = (steer_rad / max_steer_rad.max(0.05)).clamp(-1.0, 1.0);
    let blended = (0.80 * wheel_norm + 0.20 * f64::from(steer_in.clamp(-1.0, 1.0))).clamp(-1.0, 1.0);
    (blended * 1.15 * std::f64::consts::PI) as f32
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
    fn requested_truck_resolves_dot_and_underscore_paths_without_fallback() {
        let root = std::env::temp_dir().join(format!("ots-truck-resolver-{}", std::process::id()));
        for (dir, file) in [
            ("kenworth.t680", "truck.pmd"),
            ("peterbilt_389", "truck.pmd"),
        ] {
            let path = root.join("vehicle/truck").join(dir);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join(file), b"").unwrap();
        }
        let vfs = Vfs::open_loose(&root);
        assert_eq!(
            find_truck_pmd_by_id(&vfs, "kenworth_t680"),
            Some("/vehicle/truck/kenworth.t680/truck.pmd".to_string())
        );
        assert_eq!(
            find_truck_pmd_by_id(&vfs, "peterbilt.389"),
            Some("/vehicle/truck/peterbilt_389/truck.pmd".to_string())
        );
        assert_eq!(find_truck_pmd_by_id(&vfs, "peterbilt_579"), None);
        std::fs::remove_dir_all(root).unwrap();
    }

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
            ..Default::default()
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

    #[test]
    fn classifies_interior_dashboard_and_gps_slots() {
        assert_eq!(
            classify_interior_screen(
                "/vehicle/truck/kenworth.t680/interior/dashboard.mat",
                Some("/vehicle/truck/share/dashboard.tobj"),
                ""
            ),
            Some(InteriorScreen::Dash)
        );
        assert_eq!(
            classify_interior_screen(
                "/vehicle/truck/kenworth.t680/interior/gps.mat",
                Some("/vehicle/truck/share/gps.tobj"),
                ""
            ),
            Some(InteriorScreen::Gps)
        );
        assert_eq!(
            classify_interior_screen(
                "/vehicle/truck/kenworth.t680/interior/plastic.mat",
                Some("/vehicle/truck/kenworth.t680/interior/ui_dashboard.dds"),
                ""
            ),
            Some(InteriorScreen::Dash)
        );
        assert_eq!(
            classify_interior_screen(
                "/vehicle/truck/kenworth.t680/interior/nav.mat",
                Some("/vehicle/truck/kenworth.t680/interior/gps_screen.dds"),
                ""
            ),
            Some(InteriorScreen::Gps)
        );
        assert_eq!(
            classify_interior_screen(
                "/vehicle/truck/kenworth.t680/interior/dashboard_plastic.mat",
                Some("/vehicle/truck/share/plastic.tobj"),
                ""
            ),
            None
        );
    }

    #[test]
    fn classifies_ai_paint_materials_without_tires_or_glass() {
        assert!(is_ai_paint_material(
            "eut2.truckpaint.altuv.rfx",
            "/vehicle/ai/sedan/paint.mat",
            "/vehicle/ai/sedan/color.tobj",
            false,
            false,
            false
        ));
        assert!(is_ai_paint_material(
            "eut2.dif.spec.add.env.rfx",
            "/vehicle/ai/1951_oldsmobile_88/body.mat",
            "/vehicle/ai/1951_oldsmobile_88/body_ao.tobj",
            false,
            false,
            false
        ));
        assert!(!is_ai_paint_material(
            "eut2.dif.spec.rfx",
            "/vehicle/ai/sedan/tire.mat",
            "/vehicle/ai/sedan/tire.tobj",
            false,
            false,
            false
        ));
        assert!(!is_ai_paint_material(
            "eut2.glass.rfx",
            "/vehicle/ai/sedan/glass.mat",
            "/vehicle/ai/sedan/glass.tobj",
            true,
            false,
            false
        ));
        assert!(!is_ai_paint_material(
            "eut2.dif.spec.add.env.rfx",
            "/vehicle/ai/sedan/chrome.mat",
            "/vehicle/ai/sedan/chrome.tobj",
            false,
            true,
            false
        ));
    }

    #[test]
    fn steering_wheel_angle_scales_responsively_at_highway_speed() {
        let low = steering_wheel_angle_rad(0.25, 0.0, 0.5);
        let hwy = steering_wheel_angle_rad(0.18, 28.0, 1.0);
        assert!(low > 0.5, "low-speed turn should visibly spin wheel, got {low}");
        assert!(hwy > 2.5, "highway full steering input should stay responsive, got {hwy}");
        assert!(
            steering_wheel_angle_rad(-0.2, 10.0, -1.0) < -1.0,
            "left turn must rotate opposite direction"
        );
    }
}
