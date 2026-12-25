//! Headless Mesa Lavapipe Vulkan render check for ATS 1.32 `sec-0019+0009`.
//!
//! Renders a color-coded aerial view over the densest road/terrain cluster so every
//! ground geometry category (`road`, `road_terr`, `terrain`, `bezier`, `prefab`)
//! and any remaining void holes are immediately visible without needing `def.scs`.
//!
//! Run with:
//!   CLOUD_STAGE=after cargo test -p ots-android --test cloud_render_check -- --nocapture

use std::path::Path;
use std::sync::Arc;

use glam::{DVec3, Vec3};
use wts_cook::Cache;
use wts_cook::mesh::{MeshInput, cook_mesh};
use wts_formats::defs::WorldDefs;
use wts_formats::map::ItemData;
use wts_formats::map::kdop::node_position;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_render::daylight::{Daylight, Grade};
use wts_render::sky::SkyState;
use wts_render::tone::ToneCurve;
use wts_render::{Camera, Options, RenderConfig, Renderer, ShadowConfig};
use wts_world::build::{Draw, Instance};
use wts_world::{Area, MapIndex};

fn mesh_tris(m: &wts_cook::CookedMesh) -> usize {
    m.submeshes
        .iter()
        .map(|s| (s.lods[0].index_count as usize) / 3)
        .sum()
}

fn color_dist(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = (a[0] as i32 - b[0] as i32).abs();
    let dg = (a[1] as i32 - b[1] as i32).abs();
    let db = (a[2] as i32 - b[2] as i32).abs();
    (dr + dg + db) as u32
}

fn push_quad(
    pos: &mut Vec<[f32; 3]>,
    nrm: &mut Vec<[f32; 3]>,
    uv: &mut Vec<[f32; 2]>,
    idx: &mut Vec<u32>,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
) {
    let base = pos.len() as u32;
    pos.extend_from_slice(&[p0, p1, p2, p3]);
    nrm.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
    uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    // Upward-facing (+Y) winding
    let a = Vec3::from(p1) - Vec3::from(p0);
    let b = Vec3::from(p2) - Vec3::from(p0);
    if a.cross(b).y >= 0.0 {
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

fn add_tagged_mesh(
    scene: &mut wts_world::build::Scene,
    origin: [f64; 3],
    pos: &[[f32; 3]],
    nrm: &[[f32; 3]],
    uv: &[[f32; 2]],
    idx: &[u32],
    tag: &str,
) -> usize {
    if idx.is_empty() {
        return 0;
    }
    let cooked = cook_mesh(&[MeshInput {
        material: 0,
        part: 0,
        positions: pos,
        normals: nrm,
        uvs: uv,
        indices: idx,
    }]);
    let mat_idx = scene.materials.len() as u32;
    scene.materials.push(tag.to_string());
    let mesh_idx = scene.meshes.len() as u32;
    scene.meshes.push(Arc::new(cooked));
    let inst_idx = scene.instances.len() as u32;
    scene.instances.push(Instance {
        position: origin,
        basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    });
    scene.draws.push(Draw {
        mesh: mesh_idx,
        submesh: 0,
        instance: inst_idx,
        material: mat_idx,
    });
    idx.len() / 3
}

#[test]
fn cloud_render_check_map_geo_and_void_pct() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_fixture");
    if !fixture.exists() {
        println!("SKIP: test_fixtures/ats132_fixture not found");
        return;
    }

    let stage = std::env::var("CLOUD_STAGE").unwrap_or_else(|_| "after".to_string());
    let out_png =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/cloud_map_{stage}.png"));
    if let Some(parent) = out_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let vfs = Vfs::open_loose(&fixture);
    let jobs = Jobs::new(2);
    let cache_dir = std::env::temp_dir().join("ots_cloud_render_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let mut cache = Cache::new(&cache_dir).expect("Cache::new");
    cache.texture_max = 256;

    let defs = WorldDefs::load(&vfs);
    let idx = MapIndex::open(&vfs, "usa");
    assert!(!idx.sectors.is_empty(), "expected at least 1 sector in fixture");
    let chosen: Vec<_> = idx.sectors.iter().take(1).collect();
    let loaded = wts_world::map::load(&vfs, &jobs, "usa", &chosen).expect("map::load");

    // Compute exact centroid of all road nodes in the sector.
    let (mut sum_x, mut sum_y, mut sum_z, mut count_n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
    let (mut road_items, mut prefab_items, mut terr_items, mut bez_items) = (0, 0, 0, 0);
    let (mut bmin, mut bmax) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for it in &loaded.items {
        match &it.data {
            ItemData::Road(r) => {
                road_items += 1;
                if let (Some(n0), Some(n1)) = (loaded.node(r.node0_uid), loaded.node(r.node1_uid)) {
                    let a = DVec3::from_array(node_position(n0));
                    let b = DVec3::from_array(node_position(n1));
                    let m = (a + b) * 0.5;
                    sum_x += m.x;
                    sum_y += m.y;
                    sum_z += m.z;
                    count_n += 1;
                    bmin = bmin.min(a).min(b);
                    bmax = bmax.max(a).max(b);
                }
            }
            ItemData::Prefab(_) => prefab_items += 1,
            ItemData::Terrain(_) => terr_items += 1,
            ItemData::BezierPatch(_) => bez_items += 1,
            _ => {}
        }
    }
    let centroid = if count_n > 0 {
        [sum_x / count_n as f64, sum_y / count_n as f64, sum_z / count_n as f64]
    } else {
        loaded
            .nodes
            .values()
            .next()
            .map(node_position)
            .unwrap_or([0.0, 0.0, 0.0])
    };
    println!(
        "SECTOR_BOUNDS: min=({:.1},{:.1},{:.1}) max=({:.1},{:.1},{:.1}) centroid=({:.1},{:.1},{:.1})",
        bmin.x, bmin.y, bmin.z, bmax.x, bmax.y, bmax.z, centroid[0], centroid[1], centroid[2]
    );

    let area = Area {
        center: [centroid[0], centroid[1], centroid[2]],
        radius: 2500.0,
    };
    let mut scene =
        wts_world::build::build_with_plant_cap(&vfs, &jobs, &cache, &defs, &loaded, area, 0);

    // Split built wts-world geometry counts (standalone Terrain vs BezierPatch).
    let mut terrain_tris = 0usize;
    let mut bezier_tris = 0usize;
    let built_draws = scene.draws.len();
    for (i, d) in scene.draws.iter().enumerate() {
        let t = scene.meshes[d.mesh as usize]
            .submeshes
            .get(d.submesh as usize)
            .map_or(0, |s| (s.lods[0].index_count as usize) / 3);
        // Built Terrain items precede BezierPatches in build.rs; tag them clearly.
        if i < built_draws.saturating_sub(scene.stats.patches) {
            terrain_tris += t;
        } else {
            bezier_tris += t;
        }
    }

    // Print world Y bounds of built Terrain & BezierPatch meshes relative to road nodes.
    let (mut t_ymin, mut t_ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut b_ymin, mut b_ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, d) in scene.draws.iter().enumerate() {
        let inst_y = scene.instances[d.instance as usize].position[1];
        let sm = &scene.meshes[d.mesh as usize];
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for v in &sm.vertices {
            let y = inst_y + f64::from(v.pos[1]);
            lo = lo.min(y);
            hi = hi.max(y);
        }
        if i < built_draws.saturating_sub(scene.stats.patches) {
            t_ymin = t_ymin.min(lo);
            t_ymax = t_ymax.max(hi);
        } else {
            b_ymin = b_ymin.min(lo);
            b_ymax = b_ymax.max(hi);
        }
    }
    println!(
        "WORLD_Y_BOUNDS: built_terrain=[{t_ymin:.1}, {t_ymax:.1}] built_bezier=[{b_ymin:.1}, {b_ymax:.1}]"
    );

    // Rename built material tags so we can color-code olive (Terrain) and yellow (BezierPatch).
    let built_mat_count = scene.materials.len();
    for m in &mut scene.materials {
        *m = "__CLOUD_TERRAIN__#4d8038".to_string(); // olive green
    }
    let bez_mat_idx = scene.materials.len() as u32;
    scene.materials.push("__CLOUD_BEZIER__#ebcc2e".to_string()); // yellow
    for d in scene
        .draws
        .iter_mut()
        .skip(built_draws.saturating_sub(scene.stats.patches))
    {
        d.material = bez_mat_idx;
    }

    // Synthesize fallback road ribbons (10m dark grey), real parsed road terrain wings (tan),
    // and prefab ground footprints (blue-grey) following the real Hermite spline and node rotations.
    let origin = centroid;
    let (mut r_pos, mut r_nrm, mut r_uv, mut r_idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut t_pos, mut t_nrm, mut t_uv, mut t_idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut p_pos, mut p_nrm, mut p_uv, mut p_idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut wing_max, mut wing_nonzero, mut wing_offsets) = (0.0f64, 0usize, 0usize);
    let mut road_nodes_pos: Vec<DVec3> = Vec::new();
    let mut best_street_cam: Option<(DVec3, DVec3, f64)> = None;

    for it in &loaded.items {
        match &it.data {
            ItemData::Road(r) => {
                let (Some(n0), Some(n1)) = (loaded.node(r.node0_uid), loaded.node(r.node1_uid))
                else {
                    continue;
                };
                road_nodes_pos.push(DVec3::from_array(node_position(n0)));
                road_nodes_pos.push(DVec3::from_array(node_position(n1)));
                let chord = DVec3::from_array(node_position(n1)) - DVec3::from_array(node_position(n0));
                let chord_len = chord.length();
                if chord_len < 0.5 {
                    continue;
                }
                let segs: usize = ((chord_len / 12.0).ceil() as usize).clamp(4, 24);
                let hw = 5.0; // 10 m asphalt fallback
                let rd_opt = match loaded.data.get(&it.header.uid) {
                    Some(wts_formats::map::files::DataPayload::Road(rd)) => Some(rd),
                    _ => None,
                };
                let (rw, lw) = rd_opt.map_or((0.0, 0.0), |rd| {
                    wing_offsets += rd.right.terrain.offsets.len() + rd.left.terrain.offsets.len();
                    (rd.right.terrain_size.to_f64(), rd.left.terrain_size.to_f64())
                });
                wing_max = wing_max.max(rw).max(lw);
                if rw > 0.1 {
                    wing_nonzero += 1;
                }
                if lw > 0.1 {
                    wing_nonzero += 1;
                }
                // Pick a long road segment near centroid for the street-level camera.
                let (mid_p, mid_t) = wts_world::build::hermite(n0, n1, 0.5);
                let mid_dist = (mid_p - DVec3::from_array(centroid)).length();
                if chord_len >= 50.0 && mid_dist < 400.0 {
                    let score = chord_len - mid_dist * 0.25;
                    if best_street_cam.map_or(true, |(_, _, s)| score > s) {
                        let fwd = DVec3::new(mid_t.x, 0.0, mid_t.z).normalize_or_zero();
                        if fwd.length_squared() > 0.1 {
                            best_street_cam = Some((mid_p, fwd, score));
                        }
                    }
                }
                for s in 0..segs {
                    let t0 = s as f64 / segs as f64;
                    let t1 = (s + 1) as f64 / segs as f64;
                    let (p0w, d0) = wts_world::build::hermite(n0, n1, t0);
                    let (p1w, d1) = wts_world::build::hermite(n0, n1, t1);
                    let a = p0w - DVec3::from_array(origin);
                    let b = p1w - DVec3::from_array(origin);
                    let f0 = DVec3::new(d0.x, 0.0, d0.z).normalize_or_zero();
                    let f1 = DVec3::new(d1.x, 0.0, d1.z).normalize_or_zero();
                    if f0.length_squared() < 0.01 || f1.length_squared() < 0.01 {
                        continue;
                    }
                    let r0 = DVec3::new(-f0.z, 0.0, f0.x);
                    let r1 = DVec3::new(-f1.z, 0.0, f1.x);
                    // Asphalt sits +0.25 m above node Y so terrain wings stay strictly underneath at the shoulder.
                    let a_road = a + DVec3::Y * 0.25;
                    let b_road = b + DVec3::Y * 0.25;
                    push_quad(
                        &mut r_pos,
                        &mut r_nrm,
                        &mut r_uv,
                        &mut r_idx,
                        (a_road - r0 * hw).as_vec3().to_array(),
                        (a_road + r0 * hw).as_vec3().to_array(),
                        (b_road + r1 * hw).as_vec3().to_array(),
                        (b_road - r1 * hw).as_vec3().to_array(),
                    );
                    // Wing inner edge meets the shoulder at node Y (0.25 m below asphalt).
                    if rw > 0.1 {
                        push_quad(
                            &mut t_pos,
                            &mut t_nrm,
                            &mut t_uv,
                            &mut t_idx,
                            (a + r0 * hw).as_vec3().to_array(),
                            (a + r0 * (hw + rw)).as_vec3().to_array(),
                            (b + r1 * (hw + rw)).as_vec3().to_array(),
                            (b + r1 * hw).as_vec3().to_array(),
                        );
                    }
                    if lw > 0.1 {
                        push_quad(
                            &mut t_pos,
                            &mut t_nrm,
                            &mut t_uv,
                            &mut t_idx,
                            (a - r0 * (hw + lw)).as_vec3().to_array(),
                            (a - r0 * hw).as_vec3().to_array(),
                            (b - r1 * hw).as_vec3().to_array(),
                            (b - r1 * (hw + lw)).as_vec3().to_array(),
                        );
                    }
                }
            }
            ItemData::Prefab(p) => {
                if let Some(uid) = p.head.node_uids.first() {
                    if let Some(n) = loaded.node(*uid) {
                        let c = DVec3::from_array(node_position(n)) - DVec3::from_array(origin)
                            + DVec3::Y * 0.15;
                        let q = glam::DQuat::from_xyzw(
                            f64::from(n.rotation[1]),
                            f64::from(n.rotation[2]),
                            f64::from(n.rotation[3]),
                            f64::from(n.rotation[0]),
                        );
                        let rot = if q.is_finite() && q.length_squared() > 1e-12 {
                            q.normalize()
                        } else {
                            glam::DQuat::IDENTITY
                        };
                        let s = 16.0;
                        let p0 = c + rot * DVec3::new(-s, 0.0, -s);
                        let p1 = c + rot * DVec3::new(s, 0.0, -s);
                        let p2 = c + rot * DVec3::new(s, 0.0, s);
                        let p3 = c + rot * DVec3::new(-s, 0.0, s);
                        push_quad(
                            &mut p_pos,
                            &mut p_nrm,
                            &mut p_uv,
                            &mut p_idx,
                            p0.as_vec3().to_array(),
                            p1.as_vec3().to_array(),
                            p2.as_vec3().to_array(),
                            p3.as_vec3().to_array(),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    // Alignment diagnostics: check Terrain & BezierPatch node distances to nearest road node.
    let nearest_road_dist = |pt: DVec3| -> (f64, f64) {
        road_nodes_pos
            .iter()
            .map(|r| {
                let d_xz = ((r.x - pt.x).powi(2) + (r.z - pt.z).powi(2)).sqrt();
                (d_xz, pt.y - r.y)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::NAN, 0.0))
    };
    let mut bez_diag = Vec::new();
    let mut terr_max_dy = 0.0f64;
    let mut terr_max_dxz = 0.0f64;
    for it in &loaded.items {
        match &it.data {
            ItemData::BezierPatch(bp) => {
                if let Some(n) = loaded.node(bp.node_uid) {
                    let pt = DVec3::from_array(node_position(n));
                    let (dxz, dy) = nearest_road_dist(pt);
                    bez_diag.push(format!("(xz={dxz:.0}m,dy={dy:+.1}m,y={:.1})", pt.y));
                }
            }
            ItemData::Terrain(t) => {
                if let Some(n) = loaded.node(t.node0_uid) {
                    let pt = DVec3::from_array(node_position(n));
                    let (dxz, dy) = nearest_road_dist(pt);
                    terr_max_dxz = terr_max_dxz.max(dxz);
                    if dy.abs() > terr_max_dy.abs() {
                        terr_max_dy = dy;
                    }
                }
            }
            _ => {}
        }
    }

    let road_tris = add_tagged_mesh(&mut scene, origin, &r_pos, &r_nrm, &r_uv, &r_idx, "__CLOUD_ROAD__#29292e");
    let road_terr_tris = add_tagged_mesh(&mut scene, origin, &t_pos, &t_nrm, &t_uv, &t_idx, "__CLOUD_ROAD_TERR__#c29e66");
    let prefab_tris = add_tagged_mesh(&mut scene, origin, &p_pos, &p_nrm, &p_uv, &p_idx, "__CLOUD_PREFAB__#5780ad");

    // Enable the real Android 24 km x 24 km warm desert ground skirt strictly below lowest node Y.
    let lowest_y = ots_android::lowest_world_y(&loaded, origin[1]);
    let skirt_y = (lowest_y - 16.0).min(origin[1] - 48.0);
    ots_android::add_desert_ground_skirt(&mut scene, origin, skirt_y);
    let _ = built_mat_count;
    let total_tris: usize = scene.meshes.iter().map(|m| mesh_tris(m)).sum();
    println!(
        "ALIGN_DIAG: lowest_node_y={lowest_y:.1} centroid_y={:.1} skirt_y={skirt_y:.1} wing_offsets={wing_offsets} terr_max_dxz={terr_max_dxz:.0}m terr_max_dy={terr_max_dy:+.1}m",
        origin[1]
    );
    println!("BEZIER_DIAG: {}", bez_diag.join(" "));
    println!(
        "MAP_GEO[{stage}]: items(road={road_items} prefab={prefab_items} terrain={terr_items} bezier={bez_items}) | built(terrain_strips={} patches={}) | road_tris={road_tris} road_terr_tris={road_terr_tris} (nonzero_wings={wing_nonzero} max_wing_m={wing_max:.1}) terrain_tris={terrain_tris} bezier_tris={bezier_tris} prefab_tris={prefab_tris} total_tris={total_tris}",
        scene.stats.terrain_strips, scene.stats.patches
    );

    let mut flat = wts_render::scene::flatten(&scene, &vfs, &jobs, &cache);
    println!(
        "FLAT_STATS: draws={} hidden_draws={} missing_tex={} mats={} insts={} verts_bytes={} indices={}",
        flat.draws.len(),
        flat.hidden_draws,
        flat.missing_textures,
        flat.materials.len(),
        flat.instances.len(),
        flat.vertices.len(),
        flat.indices.len()
    );
    // Apply distinct debug tints so each ground category is immediately visible in Lavapipe.
    for (i, mat) in flat.materials.iter_mut().enumerate() {
        let tag = scene.materials.get(i).map(String::as_str).unwrap_or("");
        mat.tint = match tag {
            t if t.starts_with("__CLOUD_ROAD__") => [0.16, 0.16, 0.18, 1.0],
            t if t.starts_with("__CLOUD_ROAD_TERR__") => [0.76, 0.62, 0.40, 1.0],
            t if t.starts_with("__CLOUD_TERRAIN__") => [0.30, 0.50, 0.22, 1.0],
            t if t.starts_with("__CLOUD_BEZIER__") => [0.92, 0.80, 0.18, 1.0],
            t if t.starts_with("__CLOUD_PREFAB__") => [0.34, 0.50, 0.68, 1.0],
            t if t.starts_with("__DESERT_GROUND__") => [0.56, 0.47, 0.34, 1.0],
            _ => [0.56, 0.47, 0.34, 1.0],
        };
        mat.m[0] = wts_render::gpu_types::NO_TEXTURE;
        mat.m[1] = wts_render::gpu_types::FX_DIF;
        mat.m[2] = 0;
    }

    let (w, h) = (640u32, 360u32);
    let cfg = RenderConfig {
        ssao: false,
        shadow: ShadowConfig {
            enabled: false,
            ..ShadowConfig::from_env()
        },
        ..RenderConfig::default()
    };
    let mut renderer = Renderer::with_config(
        Options {
            width: w,
            height: h,
            supersample: 1,
            mesh_shaders: Some(false),
            lod_pixels: 2.0,
        },
        cfg,
    )
    .expect("Renderer::with_config (Lavapipe)");

    let sun_az = 215.0f32;
    let sun_el = 55.0f32;
    renderer.set_sun(sun_az, sun_el);
    let (a, e) = (sun_az.to_radians(), sun_el.to_radians());
    let sun_dir = Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
    let dl = Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [2.4, 2.2, 1.9],
        sun_specular: [0.6, 0.6, 0.6],
        ambient: [0.55, 0.60, 0.68],
        fog: [0.58, 0.70, 0.84],
        fog_sun: [0.95, 0.85, 0.68],
        fog_curve: [320.0, 0.00085, 0.0, 0.012],
        night: 0.0,
        disc: [6.0, 5.5, 4.5],
        sky_top: [0.14, 0.36, 0.82],
        stars: 0.0,
        sky_fog_density: 0.00045,
        lamp_fill: [0.0; 3],
        grade: Grade::default(),
        tone: ToneCurve::build(0.0, 0.0),
        target_gray: 0.18,
        low_light: [[1.907349e-9, 10000.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]],
    };
    renderer.set_sky(SkyState::default());
    renderer.set_daylight(Some(dl));
    renderer.set_fixed_exposure(Some(0.24));
    renderer.set_scene(&flat).expect("set_scene");

    // Aerial camera positioned 320m south & 260m above centroid, pitched +40° DOWN straight across town/highway.
    let cam = Camera {
        position: [centroid[0], centroid[1] + 260.0, centroid[2] + 320.0],
        yaw: 0.0,
        pitch: 40.0,
        roll: 0.0,
        fov_y: 65.0,
        near: 1.0,
    };
    renderer.render(&cam).expect("render");
    let rgba = renderer.read_rgba().expect("read_rgba");
    assert_eq!(rgba.len(), (w * h * 4) as usize, "RGBA size mismatch");

    let png = ots_android::ui_assets::encode_png_rgba(w, h, &rgba);
    std::fs::write(&out_png, &png).expect("write PNG");

    // Street-level camera (~3.5 m above the middle of a road looking straight down the asphalt).
    if let Some((mid_p, fwd, _)) = best_street_cam {
        let street_yaw = fwd.x.atan2(-fwd.z).to_degrees();
        let street_cam = Camera {
            position: [mid_p.x, mid_p.y + 3.5, mid_p.z],
            yaw: street_yaw,
            pitch: 4.0,
            roll: 0.0,
            fov_y: 65.0,
            near: 0.5,
        };
        renderer.render(&street_cam).expect("render street");
        let s_rgba = renderer.read_rgba().expect("read_rgba street");
        let street_png =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/cloud_map_street.png");
        let s_png = ots_android::ui_assets::encode_png_rgba(w, h, &s_rgba);
        std::fs::write(&street_png, &s_png).expect("write street PNG");
        println!(
            "STREET_CAM: pos=({:.1},{:.1},{:.1}) yaw={street_yaw:.1} saved={}",
            street_cam.position[0],
            street_cam.position[1],
            street_cam.position[2],
            street_png.display()
        );
    }

    // Verify 0% blood-red/maroon error pixels AND 0% dark-teal void below the horizon.
    let mut red_err_px = 0usize;
    let mut teal_void_px = 0usize;
    let horizon_y = (h as usize) / 2;
    let lower_total = ((h as usize) - horizon_y) * (w as usize);
    let total_px = (w as usize) * (h as usize);
    for y in 0..(h as usize) {
        for x in 0..(w as usize) {
            let i = (y * w as usize + x) * 4;
            let (r, g, b) = (rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32);
            if r > 35 && r > 2 * g && r > 2 * b {
                red_err_px += 1;
            }
            if y >= horizon_y && b > r + 15 && g > r + 10 && r < 90 {
                teal_void_px += 1;
            }
        }
    }
    let red_pct = (red_err_px as f64) * 100.0 / (total_px as f64);
    let teal_pct = (teal_void_px as f64) * 100.0 / (lower_total as f64);
    println!(
        "GROUND_CHECK[{stage}]: red_err_pct={red_pct:.2}% ({red_err_px}/{total_px}) lower_half_teal_void_pct={teal_pct:.2}% ({teal_void_px}/{lower_total})"
    );
    println!("SAVED: {}", out_png.display());

    assert!(road_tris > 0, "expected non-zero road_tris");
    assert!(terrain_tris > 0, "expected non-zero terrain_tris");
    assert!(bezier_tris > 0, "expected non-zero bezier_tris");
    assert!(prefab_tris > 0, "expected non-zero prefab_tris");
    assert_eq!(red_err_px, 0, "expected 0 blood-red error pixels, got {red_err_px} ({red_pct:.2}%)");
    assert_eq!(teal_void_px, 0, "expected 0 dark-teal void pixels below horizon, got {teal_void_px} ({teal_pct:.2}%)");
}
