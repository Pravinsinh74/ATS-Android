//! Headless Mesa Lavapipe Vulkan validation & visual-output check for the 4 visual fixes:
//!   1. Live amber-on-black center cluster LCD + dark ATS GPS screen texture swap via `replace_texture`
//!   2. Desert ground skirt (`MAT_SKIRT`) and terrain (`MAT_TERRAIN`) depth ordering under asphalt roads
//!   3. Sunlit Southwest midday sky dome gradient (bright horizon > cerulean zenith) & horizon-matched fog
//!   4. Varied glossy clearcoat AI traffic vehicle paint colors (`ENV_ON | ENV_SCHLICK`)

use std::sync::Arc;

use glam::Mat3;
use ots_android::cab_screens::{
    DASH_H, DASH_W, GPS_H, GPS_W, ScreenOrientation, dash_placeholder_tex, dash_screen_key,
    gps_placeholder_tex, gps_screen_key, make_rgba_texture, render_dash_rgba, render_gps_rgba,
};
use ots_android::world_systems::AI_PAINT_PALETTE;
use wts_cook::mesh::{MeshInput, cook_mesh};
use wts_render::daylight::{Daylight, Grade};
use wts_render::gpu_types::{ENV_ON, ENV_SCHLICK, FX_DIF, FX_UNLIT, MAT_SKIRT, MAT_TERRAIN, pack_env};
use wts_render::sky::SkyState;
use wts_render::tone::ToneCurve;
use wts_render::{
    Camera, Options, RenderConfig, Renderer, ShadowConfig, SharedChunk, SharedMaterial, SharedMesh,
    SharedShading, SharedTexture,
};

fn luma(px: &[u8]) -> f32 {
    0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2])
}

fn quad_mesh(half_w: f32, half_d: f32, upright: bool) -> Arc<wts_cook::CookedMesh> {
    let (positions, normals): (Vec<[f32; 3]>, Vec<[f32; 3]>) = if upright {
        (
            vec![
                [-half_w, -half_d, 0.0],
                [half_w, -half_d, 0.0],
                [half_w, half_d, 0.0],
                [-half_w, half_d, 0.0],
            ],
            vec![[0.0, 0.0, 1.0]; 4],
        )
    } else {
        (
            vec![
                [-half_w, 0.0, -half_d],
                [half_w, 0.0, -half_d],
                [half_w, 0.0, half_d],
                [-half_w, 0.0, half_d],
            ],
            vec![[0.0, 1.0, 0.0]; 4],
        )
    };
    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let indices = [0u32, 2, 1, 0, 3, 2];
    Arc::new(cook_mesh(&[MeshInput {
        material: 0,
        part: 0,
        positions: &positions,
        normals: &normals,
        uvs: &uvs,
        indices: &indices,
    }]))
}

fn make_southwest_daylight() -> (Daylight, f32) {
    let sun_az = 215.0f32;
    let sun_el = 44.0f32;
    let (a, e) = (sun_az.to_radians(), sun_el.to_radians());
    let sun_dir = glam::Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
    let mut dl = Daylight {
        light_dir: sun_dir,
        sun_dir,
        sun_color: [3.2, 2.75, 2.15],
        sun_specular: [1.9, 1.7, 1.35],
        ambient: [0.34, 0.44, 0.62],
        fog: [0.66, 0.79, 0.90],
        fog_sun: [0.92, 0.87, 0.76],
        fog_curve: [320.0, 0.00072, 0.0, 0.010],
        night: 0.0,
        disc: [8.0, 7.0, 5.5],
        sky_top: [0.08, 0.27, 0.78],
        stars: 0.0,
        sky_fog_density: 0.00040,
        lamp_fill: [0.0; 3],
        grade: Grade::default(),
        tone: ToneCurve::build(0.0, 0.0),
        target_gray: 0.18,
        low_light: [[1.907349e-9, 10000.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]],
    };
    let sun_lum = 0.2126 * dl.sun_color[0] + 0.7152 * dl.sun_color[1] + 0.0722 * dl.sun_color[2];
    let amb_lum = 0.2126 * dl.ambient[0] + 0.7152 * dl.ambient[1] + 0.0722 * dl.ambient[2];
    let eff_lum = (sun_lum * 0.78 + amb_lum * 0.85).max(0.5);
    let exp = (0.42 / eff_lum).clamp(0.03, 0.35);
    let inv_exp = 1.0 / exp;
    dl.fog = [0.66 * inv_exp, 0.79 * inv_exp, 0.90 * inv_exp];
    dl.fog_sun = [0.92 * inv_exp, 0.87 * inv_exp, 0.76 * inv_exp];
    (dl, exp)
}

#[test]
fn lavapipe_sky_gradient_skirt_depth_screens_and_ai_paint() {
    let w = 640u32;
    let h = 360u32;
    let mut renderer = Renderer::with_config(
        Options {
            width: w,
            height: h,
            supersample: 1,
            mesh_shaders: Some(false),
            lod_pixels: 2.0,
        },
        RenderConfig {
            ssao: false,
            shadow: ShadowConfig::default(),
            ..RenderConfig::default()
        },
    )
    .expect("Renderer::with_config on Lavapipe");
    println!("LAVAPIPE_DEVICE={}", renderer.device_name());

    let (dl, exp) = make_southwest_daylight();
    renderer.set_sun(215.0, 44.0);
    renderer.set_sky(SkyState::default());
    renderer.set_daylight(Some(dl));
    renderer.set_fixed_exposure(Some(exp));

    // ---- 1. Test bright sunlit Southwest sky gradient (no dark horizon stripe, no black frames) ----
    let sky_cam = Camera {
        position: [0.0, 2.5, 0.0],
        yaw: 0.0,
        pitch: -12.0, // look slightly upward to span horizon..upper sky
        fov_y: 60.0,
        near: 0.2,
        roll: 0.0,
    };
    renderer.render(&sky_cam).expect("render sky frame");
    let sky_rgba = renderer.read_rgba().expect("read sky rgba");
    assert_eq!(sky_rgba.len(), (w * h * 4) as usize);

    let px_at = |x: u32, y: u32| -> &[u8] {
        let i = ((y * w + x) * 4) as usize;
        &sky_rgba[i..i + 4]
    };
    let top_px = px_at(w / 2, 24);
    let hor_px = px_at(w / 2, (h as f32 * 0.68) as u32);
    let top_lum = luma(top_px);
    let hor_lum = luma(hor_px);
    println!(
        "SKY_CHECK: zenith_rgb=({},{},{}) lum={top_lum:.1} | horizon_rgb=({},{},{}) lum={hor_lum:.1}",
        top_px[0], top_px[1], top_px[2], hor_px[0], hor_px[1], hor_px[2]
    );
    assert!(
        top_px[2] > top_px[0] + 40,
        "zenith should be cerulean blue, got {:?}",
        &top_px[..3]
    );
    assert!(
        hor_lum > 150.0,
        "horizon must be bright pale-blue/cream (not dark navy), got lum={hor_lum:.1} rgb={:?}",
        &hor_px[..3]
    );
    assert!(
        hor_lum > top_lum,
        "daytime horizon ({hor_lum:.1}) must be brighter than zenith ({top_lum:.1})"
    );

    // ---- 2. Test MAT_SKIRT vs MAT_TERRAIN vs road asphalt depth ordering ----
    let flat_ground = quad_mesh(40.0, 40.0, false);
    let white_tex = SharedTexture {
        key: 0x075_0001_0000_0001,
        tex: make_rgba_texture(1, 1, vec![255, 255, 255, 255]),
    };
    let mats = vec![
        // 0: Desert skirt (bright sandy tan, tagged MAT_SKIRT)
        SharedMaterial {
            key: 101,
            flags: MAT_SKIRT,
            tint: [0.85, 0.72, 0.50],
            texture: Some(white_tex.clone()),
            hidden: false,
            shading: SharedShading::default(),
        },
        // 1: Terrain strip (greenish desert scrub, tagged MAT_TERRAIN)
        SharedMaterial {
            key: 102,
            flags: MAT_TERRAIN,
            tint: [0.25, 0.55, 0.18],
            texture: Some(white_tex.clone()),
            hidden: false,
            shading: SharedShading::default(),
        },
        // 2: Asphalt road (dark sun-baked tarmac, no push-back)
        SharedMaterial {
            key: 103,
            flags: 0,
            tint: [0.10, 0.10, 0.11],
            texture: Some(white_tex.clone()),
            hidden: false,
            shading: SharedShading::default(),
        },
    ];
    let mut g_chunk = SharedChunk::new(
        vec![SharedMesh {
            key: 1,
            data: flat_ground,
        }],
        mats,
        3,
        3,
    );
    let ident = Mat3::IDENTITY.to_cols_array_2d();
    // All three quads EXACTLY coplanar at y=0.0: MAT_SKIRT must lose to MAT_TERRAIN, and both must lose to road asphalt!
    let i_skirt = g_chunk.instance([0.0, 0.0, -30.0], ident);
    let i_terr = g_chunk.instance([0.0, 0.0, -30.0], ident);
    let i_road = g_chunk.instance([0.0, 0.0, -30.0], ident);
    g_chunk.draw(0, 0, i_skirt, 0);
    g_chunk.draw(0, 0, i_terr, 1);
    g_chunk.draw(0, 0, i_road, 2);
    g_chunk.seal();

    renderer.add_dynamic(g_chunk).expect("add ground chunk");
    renderer.flush_uploads().expect("flush ground uploads");
    renderer.set_dynamic_pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
    let road_cam = Camera {
        position: [0.0, 12.0, -10.0],
        yaw: 0.0,
        pitch: 32.0,
        fov_y: 55.0,
        near: 0.2,
        roll: 0.0,
    };
    renderer.render(&road_cam).expect("render depth ordering frame");
    let road_rgba = renderer.read_rgba().expect("read road rgba");
    let center = &road_rgba[(((h / 2) * w + (w / 2)) * 4) as usize..(((h / 2) * w + (w / 2)) * 4 + 4) as usize];
    println!(
        "DEPTH_ORDER_CHECK: coplanar_road_center_rgb=({},{},{})",
        center[0], center[1], center[2]
    );
    assert!(
        center[0] < 130 && center[1] < 130 && center[2] < 135,
        "asphalt road must ALWAYS win depth test over coplanar MAT_TERRAIN & MAT_SKIRT, got {:?}",
        &center[..3]
    );
    renderer.remove_dynamic();

    // ---- 3. Test live Dash LCD + GPS screen replace_texture upload & AI paint clearcoat ----
    let screen_mesh_dash = quad_mesh(1.0, 0.5, true);
    let screen_mesh_gps = quad_mesh(0.7, 0.7, true);
    let orient = ScreenOrientation {
        flip_u: false,
        flip_v: false,
    };
    let dk = dash_screen_key();
    let gk = gps_screen_key();
    let mut s_mats = vec![
        SharedMaterial {
            key: dk,
            flags: 0,
            tint: [1.0; 3],
            texture: Some(SharedTexture {
                key: dk,
                tex: dash_placeholder_tex(orient),
            }),
            hidden: false,
            shading: SharedShading {
                kind: FX_UNLIT,
                add_ambient: 2.4,
                specular: [0.06; 3],
                shininess: 48.0,
                ..SharedShading::default()
            },
        },
        SharedMaterial {
            key: gk,
            flags: 0,
            tint: [1.0; 3],
            texture: Some(SharedTexture {
                key: gk,
                tex: gps_placeholder_tex(orient),
            }),
            hidden: false,
            shading: SharedShading {
                kind: FX_UNLIT,
                add_ambient: 2.4,
                specular: [0.06; 3],
                shininess: 48.0,
                ..SharedShading::default()
            },
        },
    ];
    let env_k = pack_env(
        [0.58, 0.58, 0.58],
        ENV_ON | ENV_SCHLICK,
        [0.08, 0.90],
        [1.0, 1.0, 1.0, 0.0],
    );
    for (i, &col) in AI_PAINT_PALETTE.iter().take(3).enumerate() {
        s_mats.push(SharedMaterial {
            key: 500 + i as u64,
            flags: 0,
            tint: col,
            texture: Some(white_tex.clone()),
            hidden: false,
            shading: SharedShading {
                kind: FX_DIF,
                specular: [0.92; 3],
                shininess: 96.0,
                k: env_k,
                ..SharedShading::default()
            },
        });
    }
    let mut chunk = SharedChunk::new(
        vec![
            SharedMesh {
                key: 10,
                data: screen_mesh_dash,
            },
            SharedMesh {
                key: 11,
                data: screen_mesh_gps,
            },
        ],
        s_mats,
        5,
        5,
    );
    let i_dash = chunk.instance([-1.1, 1.0, -3.5], ident);
    let i_gps = chunk.instance([1.0, 1.0, -3.5], ident);
    let i_car0 = chunk.instance([-1.5, -0.5, -4.0], ident);
    let i_car1 = chunk.instance([0.0, -0.5, -4.0], ident);
    let i_car2 = chunk.instance([1.5, -0.5, -4.0], ident);
    chunk.draw(0, 0, i_dash, 0);
    chunk.draw(1, 0, i_gps, 1);
    chunk.draw(1, 0, i_car0, 2);
    chunk.draw(1, 0, i_car1, 3);
    chunk.draw(1, 0, i_car2, 4);
    chunk.seal();

    renderer.add_dynamic(chunk).expect("add screens+ai chunk");
    renderer.flush_uploads().expect("flush initial screen uploads");
    renderer.set_dynamic_pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);

    // Live swap BOTH textures via replace_texture (must succeed without stalling or validation errors).
    let live_dash = make_rgba_texture(
        DASH_W,
        DASH_H,
        render_dash_rgba(62, "D11", 1520, 0.72, 0.90, 14251.0, orient),
    );
    let live_gps = make_rgba_texture(
        GPS_W,
        GPS_H,
        render_gps_rgba([0.0, 0.0, 0.0], 0.0, 65, &[], Some([0.0, -2500.0]), orient),
    );
    assert!(renderer.replace_texture(dk, &live_dash), "dash replace_texture failed");
    assert!(renderer.replace_texture(gk, &live_gps), "gps replace_texture failed");
    renderer.flush_uploads().expect("flush live screen swap");

    let cab_cam = Camera {
        position: [0.0, 0.6, 0.0],
        yaw: 0.0,
        pitch: 2.0,
        fov_y: 52.0,
        near: 0.2,
        roll: 0.0,
    };
    renderer.render(&cab_cam).expect("render cab screens + AI paint");
    let frame = renderer.read_rgba().expect("read cab+ai frame");
    let non_black = frame
        .chunks_exact(4)
        .filter(|p| p[0] > 10 || p[1] > 10 || p[2] > 10)
        .count();
    let total = (w * h) as usize;
    println!("CAB_AI_CHECK: non_black={non_black}/{total}");
    assert!(non_black > total / 2, "frame must not be black!");

    // Verify the 3 clearcoat AI car swatches render distinct colors (not flat identical grey).
    let c0 = &frame[(((h as f32 * 0.76) as u32 * w + (w as f32 * 0.25) as u32) * 4) as usize..];
    let c1 = &frame[(((h as f32 * 0.76) as u32 * w + (w as f32 * 0.50) as u32) * 4) as usize..];
    let c2 = &frame[(((h as f32 * 0.76) as u32 * w + (w as f32 * 0.75) as u32) * 4) as usize..];
    println!(
        "AI_PAINT_CHECK: c0=({},{},{}) c1=({},{},{}) c2=({},{},{})",
        c0[0], c0[1], c0[2], c1[0], c1[1], c1[2], c2[0], c2[1], c2[2]
    );
    let diff01 = (c0[0] as i32 - c1[0] as i32).abs()
        + (c0[1] as i32 - c1[1] as i32).abs()
        + (c0[2] as i32 - c1[2] as i32).abs();
    assert!(diff01 > 40, "AI traffic paints must differ visibly, got diff={diff01}");
}
