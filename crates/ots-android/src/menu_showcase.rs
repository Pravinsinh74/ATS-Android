//! Live 3D ATS Desktop Garage / Showroom + active truck showcase behind the Main Menu.
//!
//! Uses `wts_render::Renderer` (Vulkan) with clean showroom daylight lighting, a dark
//! asphalt floor apron (plus the real ATS desktop garage `.pmd` from `/def/desktop_bg_config.sii`
//! when present in mounted `.scs` archives), and the player's active 3D truck + wheels.

use std::sync::Arc;

use glam::{DVec3, Mat3, Vec3};
use wts_cook::Cache;
use wts_cook::mesh::{MeshInput, cook_mesh};
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_render::daylight::{Daylight, Grade};
use wts_render::sky::SkyState;
use wts_render::tone::ToneCurve;
use wts_render::{Camera, Options, RenderConfig, Renderer, ShadowConfig};
use wts_world::build::{Draw, Instance, Scene};

use crate::truck;

/// Discovers the real ATS 1.32 desktop garage `.pmd` from `/def/desktop_bg_config.sii`
/// or common `/model/ui/` locations.
pub fn find_desktop_garage_pmd(vfs: &Vfs) -> Option<String> {
    if let Ok(bytes) = vfs.read("/def/desktop_bg_config.sii") {
        let txt = String::from_utf8_lossy(&bytes);
        for line in txt.lines() {
            let t = line.trim();
            if t.contains(".pmd") {
                if let Some(q1) = t.find('"') {
                    if let Some(q2) = t[q1 + 1..].find('"') {
                        let p = &t[q1 + 1..q1 + 1 + q2];
                        if p.ends_with(".pmd") && vfs.contains(p) {
                            return Some(p.to_string());
                        }
                    }
                }
            }
        }
    }
    for cand in [
        "/model/ui/garage/desktop_garage.pmd",
        "/model/ui/desktop/desktop_garage.pmd",
        "/model/ui/desktop/scene.pmd",
    ] {
        if vfs.contains(cand) {
            return Some(cand.to_string());
        }
    }
    None
}

/// Builds a seamless dark dusk-slate studio floor beneath the hero truck (no floating slab).
pub fn build_showroom_floor_scene() -> Scene {
    let mut scene = Scene::default();

    // Wide seamless dark slate-navy studio floor (240m x 240m at y = 0.0).
    let half = 120.0f32;
    let pos_outer = [
        [-half, 0.0, -half],
        [half, 0.0, -half],
        [half, 0.0, half],
        [-half, 0.0, half],
    ];
    let nrm = [[0.0, 1.0, 0.0]; 4];
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let idx = [0u32, 2, 1, 0, 3, 2];
    let outer_mesh = cook_mesh(&[MeshInput {
        material: 0,
        part: 0,
        positions: &pos_outer,
        normals: &nrm,
        uvs: &uv,
        indices: &idx,
    }]);
    let mat_outer = scene.materials.len() as u32;
    scene.materials.push("__DESERT_GROUND__#4a5266".to_string());
    let mesh_outer = scene.meshes.len() as u32;
    scene.meshes.push(Arc::new(outer_mesh));
    let inst_outer = scene.instances.len() as u32;
    scene.instances.push(Instance {
        position: [0.0, 0.0, 0.0],
        basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    });
    scene.draws.push(Draw {
        mesh: mesh_outer,
        submesh: 0,
        instance: inst_outer,
        material: mat_outer,
    });

    scene
}

/// Interactive 360-degree orbit camera for the dedicated 3D Vehicle Browser.
pub fn showroom_camera_orbit(yaw_deg: f64, pitch_deg: f64, dist: f64) -> Camera {
    let target = DVec3::new(0.0, 1.55, -1.6);
    let clamped_pitch = pitch_deg.clamp(4.0, 48.0);
    let clamped_dist = dist.clamp(6.5, 22.0);
    let yaw_r = yaw_deg.to_radians();
    let pitch_r = clamped_pitch.to_radians();
    let h_dist = clamped_dist * pitch_r.cos();
    let pos = DVec3::new(
        target.x + yaw_r.sin() * h_dist,
        target.y + clamped_dist * pitch_r.sin(),
        target.z - yaw_r.cos() * h_dist,
    );
    let d = target - pos;
    let horiz = (d.x * d.x + d.z * d.z).sqrt().max(1e-4);
    let yaw = d.x.atan2(-d.z).to_degrees();
    let pitch = (-d.y).atan2(horiz).to_degrees();
    Camera {
        position: pos.to_array(),
        yaw,
        pitch,
        roll: 0.0,
        fov_y: 44.0,
        near: 0.25,
    }
}

/// Dramatic close-up 3/4 hero camera framing the full truck in the left/center ~70% of the screen,
/// cleanly clear of the right-side PLAYER / COMPANY panels and bottom dock.
pub fn showroom_camera(orbit_deg: f64) -> Camera {
    // Shift look-at target toward camera-right so the entire W900 front grille & bumper shift LEFT clear of right panels.
    let target = DVec3::new(-1.35, 1.45, -1.9);
    let base_angle_deg = 40.0 + orbit_deg;
    let dist = 13.4f64;
    let cam_h = 2.15f64;
    let rad = base_angle_deg.to_radians();
    let pos = DVec3::new(
        target.x + rad.sin() * dist,
        cam_h,
        target.z - rad.cos() * dist,
    );
    let d = target - cam_pos_to_dvec(pos);
    let horiz = (d.x * d.x + d.z * d.z).sqrt().max(1e-4);
    let yaw = d.x.atan2(-d.z).to_degrees();
    let pitch = (-d.y).atan2(horiz).to_degrees();
    Camera {
        position: pos.to_array(),
        yaw,
        pitch,
        roll: 0.0,
        fov_y: 46.0,
        near: 0.25,
    }
}

#[inline]
fn cam_pos_to_dvec(p: DVec3) -> DVec3 {
    p
}

/// Warm studio showroom lighting so red paint, chrome grille, and dark slate floor read cleanly.
pub fn showroom_daylight() -> Daylight {
    let az = 225.0f32.to_radians();
    let el = 24.0f32.to_radians();
    let sun_dir = Vec3::new(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos());
    Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [3.95, 3.10, 2.35],
        sun_specular: [3.10, 2.40, 1.80],
        ambient: [0.92, 0.88, 0.94],
        fog: [0.24, 0.27, 0.36],
        fog_sun: [0.85, 0.52, 0.26],
        fog_curve: [42.0, 0.008, 0.0, 0.018],
        night: 0.0,
        disc: [0.0, 0.0, 0.0],
        sky_top: [0.18, 0.22, 0.34],
        stars: 0.0,
        sky_fog_density: 0.0014,
        lamp_fill: [0.0; 3],
        grade: Grade::default(),
        tone: ToneCurve::build(0.0, 0.0),
        target_gray: 0.18,
        low_light: [[1.907349e-9, 10000.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]],
    }
}

/// Initializes a headless or windowed showroom `Renderer` with the active truck + wheels.
/// Returns `(renderer, truck_loaded, garage_pmd_path)`.
pub fn build_showroom_renderer(
    vfs: &Vfs,
    cache: &Cache,
    width: u32,
    height: u32,
    truck_id: &str,
    paint_finish: &str,
) -> Result<(Renderer, String, Option<String>), String> {
    let garage_pmd = find_desktop_garage_pmd(vfs);
    let scene = build_showroom_floor_scene();
    let jobs = Jobs::new(2);
    let flat = wts_render::scene::flatten(&scene, vfs, &jobs, cache);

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
            width,
            height,
            supersample: 1,
            mesh_shaders: Some(false),
            lod_pixels: 2.0,
        },
        cfg,
    )
    .map_err(|e| format!("Renderer::with_config: {e:#}"))?;

    let dl = showroom_daylight();
    renderer.set_sun(225.0, 34.0);
    renderer.set_sky(SkyState::default());
    renderer.set_daylight(Some(dl));
    renderer.set_fixed_exposure(Some(0.24));
    renderer
        .set_scene(&flat)
        .map_err(|e| format!("set_scene: {e:#}"))?;

    let status = match truck::find_truck_pmd_by_id(vfs, truck_id) {
        None => format!("truck={truck_id}|error=requested truck model not found in mounted VFS"),
        Some(path) => match truck::assemble_truck_chunk_for_id_with_paint(vfs, cache, truck_id, paint_finish) {
            None => format!("truck={truck_id}|error=failed to assemble model {path}"),
            Some(assembled) => {
                let actual_id = assembled
                    .truck_path
                    .split('/')
                    .rev()
                    .nth(1)
                    .unwrap_or(truck_id);
                match renderer.add_dynamic(assembled.chunk) {
                    Ok(_) => match renderer.flush_uploads() {
                        Ok(()) => {
                            let ident_mat = Mat3::IDENTITY.to_cols_array_2d();
                            renderer.set_dynamic_pose([0.0, 0.02, 0.0], [0.0, 0.0, 0.0, 1.0]);
                            renderer.set_dynamic_instance(0, [0.0, 0.02, 0.0], ident_mat);
                            format!(
                                "truck={truck_id}|loaded={actual_id}|paint={paint_finish}|model={}",
                                assembled.truck_path
                            )
                        }
                        Err(e) => format!("truck={truck_id}|error=texture upload failed: {e:#}"),
                    },
                    Err(e) => format!("truck={truck_id}|error=renderer rejected model: {e:#}"),
                }
            }
        },
    };

    Ok((renderer, status, garage_pmd))
}

struct MenuSession {
    renderer: Renderer,
    presenter: Option<wts_render::present::Presenter>,
    orbit_deg: f64,
    interactive: bool,
    cam_yaw_deg: f64,
    cam_pitch_deg: f64,
    cam_dist: f64,
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_start(
    game_dir: *const std::ffi::c_char,
    cache_dir: *const std::ffi::c_char,
    truck_id: *const std::ffi::c_char,
    paint_finish: *const std::ffi::c_char,
    window: *mut std::ffi::c_void,
    width: u32,
    height: u32,
    out_buf: *mut std::ffi::c_char,
    out_len: usize,
) -> *mut std::ffi::c_void {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if game_dir.is_null() || cache_dir.is_null() {
            crate::write_out(out_buf, out_len, "ERROR|null game_dir or cache_dir");
            return std::ptr::null_mut();
        }
        let gdir = unsafe { std::ffi::CStr::from_ptr(game_dir) }.to_string_lossy();
        let cdir = unsafe { std::ffi::CStr::from_ptr(cache_dir) }.to_string_lossy();
        let tid = if truck_id.is_null() {
            "kenworth_w900".to_string()
        } else {
            unsafe { std::ffi::CStr::from_ptr(truck_id) }
                .to_string_lossy()
                .to_string()
        };
        let paint = if paint_finish.is_null() {
            "Crimson Red".to_string()
        } else {
            unsafe { std::ffi::CStr::from_ptr(paint_finish) }
                .to_string_lossy()
                .to_string()
        };
        let vfs = match crate::open_vfs_resolved(gdir.as_ref()) {
            Ok(vfs) => vfs,
            Err(e) => {
                crate::write_out(out_buf, out_len, &format!("ERROR|Vfs::open: {e}"));
                return std::ptr::null_mut();
            }
        };
        let mut cache = match Cache::new(std::path::Path::new(cdir.as_ref())) {
            Ok(cache) => cache,
            Err(e) => {
                crate::write_out(out_buf, out_len, &format!("ERROR|Cache::new: {e:#}"));
                return std::ptr::null_mut();
            }
        };
        cache.texture_max = 512;
        let w = width.clamp(320, 854) & !1;
        let h = height.clamp(240, 480) & !1;
        let (renderer, truck_status, _garage) = match build_showroom_renderer(&vfs, &cache, w, h, &tid, &paint) {
            Ok(built) => built,
            Err(e) => {
                crate::write_out(out_buf, out_len, &format!("ERROR|showroom: {e}"));
                return std::ptr::null_mut();
            }
        };
        let required_archives = [
            "base.scs",
            "def.scs",
            "dlc_kenworth_w900.scs",
            "dlc_kenworth_t680.scs",
            "dlc_peterbilt_389.scs",
            "dlc_peterbilt_579.scs",
        ];
        let mounted = vfs.archive_names();
        let missing: Vec<&str> = required_archives
            .iter()
            .copied()
            .filter(|required| {
                !mounted
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(required))
            })
            .collect();
        let archive_note = if missing.is_empty() {
            "archives=base,def,all-four-trucks".to_string()
        } else {
            format!("archives-missing={}", missing.join(","))
        };
        crate::write_out(out_buf, out_len, &format!("{truck_status}|{archive_note}"));
        #[cfg(target_os = "android")]
        let presenter = if !window.is_null() {
            wts_render::present::Presenter::from_android_window(&renderer, window, width, height, false).ok()
        } else {
            None
        };
        #[cfg(not(target_os = "android"))]
        let presenter: Option<wts_render::present::Presenter> = {
            let _ = window;
            None
        };
        Box::into_raw(Box::new(MenuSession {
            renderer,
            presenter,
            orbit_deg: 0.0,
            interactive: false,
            cam_yaw_deg: 42.0,
            cam_pitch_deg: 12.0,
            cam_dist: 12.0,
        })) as *mut std::ffi::c_void
    }));
    match res {
        Ok(handle) => handle,
        Err(_) => {
            crate::write_out(out_buf, out_len, "ERROR|panic while starting showroom");
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_set_camera(
    handle: *mut std::ffi::c_void,
    yaw_deg: f32,
    pitch_deg: f32,
    dist: f32,
) {
    if handle.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let s = unsafe { &mut *(handle as *mut MenuSession) };
        s.interactive = true;
        s.cam_yaw_deg = yaw_deg as f64;
        s.cam_pitch_deg = (pitch_deg as f64).clamp(4.0, 48.0);
        s.cam_dist = (dist as f64).clamp(6.5, 22.0);
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_step(handle: *mut std::ffi::c_void, dt: f32) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let s = unsafe { &mut *(handle as *mut MenuSession) };
        let cam = if s.interactive {
            showroom_camera_orbit(s.cam_yaw_deg, s.cam_pitch_deg, s.cam_dist)
        } else {
            let dt_c = dt.clamp(0.0, 0.1) as f64;
            s.orbit_deg += dt_c * 3.5;
            let sway = s.orbit_deg.to_radians().sin() * 14.0;
            showroom_camera(sway)
        };
        if s.renderer.render_submit(&cam).is_err() {
            return -2;
        }
        if let Some(ref mut p) = s.presenter {
            let _ = p.present_with(&s.renderer, None);
        }
        let _ = s.renderer.render_finish();
        0
    }));
    res.unwrap_or(-99)
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_stop(handle: *mut std::ffi::c_void) {
    if handle.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut s = unsafe { Box::from_raw(handle as *mut MenuSession) };
        s.presenter = None;
        drop(s);
    }));
}
