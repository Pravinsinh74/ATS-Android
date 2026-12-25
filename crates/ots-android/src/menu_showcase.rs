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

/// Warm sunset dusk studio lighting matching the glowing orange-amber SCS desktop horizon.
pub fn showroom_daylight() -> Daylight {
    let az = 225.0f32.to_radians();
    let el = 20.0f32.to_radians();
    let sun_dir = Vec3::new(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos());
    Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [3.65, 2.50, 1.75],
        sun_specular: [2.85, 1.95, 1.35],
        ambient: [0.76, 0.68, 0.74],
        fog: [0.28, 0.30, 0.40],
        fog_sun: [0.95, 0.42, 0.16],
        fog_curve: [32.0, 0.012, 0.0, 0.028],
        night: 0.0,
        disc: [0.0, 0.0, 0.0],
        sky_top: [0.16, 0.19, 0.30],
        stars: 0.0,
        sky_fog_density: 0.0018,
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
) -> Result<(Renderer, bool, Option<String>), String> {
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

    let mut truck_loaded = false;
    if let Some(assembled) = truck::assemble_truck_chunk_for_id(vfs, cache, truck_id) {
        if renderer.add_dynamic(assembled.chunk).is_ok() {
            let _ = renderer.flush_uploads();
            let ident_mat = Mat3::IDENTITY.to_cols_array_2d();
            renderer.set_dynamic_pose([0.0, 0.02, 0.0], [0.0, 0.0, 0.0, 1.0]);
            renderer.set_dynamic_instance(0, [0.0, 0.02, 0.0], ident_mat);
            truck_loaded = true;
        }
    }

    Ok((renderer, truck_loaded, garage_pmd))
}

struct MenuSession {
    renderer: Renderer,
    presenter: Option<wts_render::present::Presenter>,
    orbit_deg: f64,
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_start(
    game_dir: *const std::ffi::c_char,
    cache_dir: *const std::ffi::c_char,
    truck_id: *const std::ffi::c_char,
    window: *mut std::ffi::c_void,
    width: u32,
    height: u32,
) -> *mut std::ffi::c_void {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if game_dir.is_null() || cache_dir.is_null() {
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
        let Ok(vfs) = Vfs::open(std::path::Path::new(gdir.as_ref())) else {
            return std::ptr::null_mut();
        };
        let Ok(mut cache) = Cache::new(std::path::Path::new(cdir.as_ref())) else {
            return std::ptr::null_mut();
        };
        cache.texture_max = 512;
        let w = width.clamp(320, 854) & !1;
        let h = height.clamp(240, 480) & !1;
        let Ok((renderer, _truck_ok, _garage)) = build_showroom_renderer(&vfs, &cache, w, h, &tid) else {
            return std::ptr::null_mut();
        };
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
        })) as *mut std::ffi::c_void
    }));
    res.unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn ots_menu_step(handle: *mut std::ffi::c_void, dt: f32) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let s = unsafe { &mut *(handle as *mut MenuSession) };
        let dt_c = dt.clamp(0.0, 0.1) as f64;
        // Gentle slow showcase orbit around the front-left 3/4 view (±14 deg sway).
        s.orbit_deg += dt_c * 3.5;
        let sway = s.orbit_deg.to_radians().sin() * 14.0;
        let cam = showroom_camera(sway);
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
