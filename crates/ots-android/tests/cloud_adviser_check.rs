//! Headless cloud visual check for the authentic ATS 1.32 Route Advisor (`960x540`).
//!
//! Parses `/ui/adviser.sii` + `/ui/adviser_map.sii`, audits all `/material/ui/adviser/`
//! textures against `ui_inventory.txt`, composites the Route Advisor over a 3D road scene,
//! asserts zero overlap with touch controls, and saves `target/cloud_adviser_ui.png`.
//!
//! Run with:
//!   cargo test -p ots-android --test cloud_adviser_check -- --nocapture

use std::path::Path;

use wts_cook::Cache;
use wts_formats::vfs::Vfs;

#[test]
fn cloud_adviser_ui_renders_real_sii_and_icons() {
    let ui_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_ui_fixture");
    let truck_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_truck_fixture");
    if !ui_fixture.exists() {
        println!("SKIP: ats132_ui_fixture not found");
        return;
    }

    let (w, h) = (960u32, 540u32);
    let ui_vfs = Vfs::open_loose(&ui_fixture);
    let spec = ots_android::adviser_ui::build_adviser_ui_spec(&ui_vfs);
    assert!(spec.source_files.len() == 2, "expected adviser.sii + adviser_map.sii parsed");
    assert!(spec.source_elements >= 20, "expected >=20 parsed adviser elements, got {}", spec.source_elements);

    // Audit all 12 Route Advisor /material/ui/adviser/ paths against ui_inventory.txt.
    let inv_set: std::collections::HashSet<String> = std::fs::read_to_string(ui_fixture.join("ui_inventory.txt"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .collect();
    let mut hits = 0usize;
    let mut misses = Vec::new();
    for p in ots_android::adviser_ui::ADVISER_ICON_MATS {
        if inv_set.contains(p) {
            hits += 1;
        } else {
            misses.push(p);
        }
    }
    println!("REAL_ADVISER_ICONS={hits}/{} misses={misses:?}", ots_android::adviser_ui::ADVISER_ICON_MATS.len());
    assert_eq!(hits, ots_android::adviser_ui::ADVISER_ICON_MATS.len(), "expected all adviser icons in ui_inventory.txt");

    // Assert zero overlap between Route Advisor frame and driving touch controls (960x540 px).
    let sx = w as f32 / spec.virtual_w;
    let sy = h as f32 / spec.virtual_h;
    let adv_px = (
        (spec.frame_rect.0 * sx).round() as i32,
        ((spec.virtual_h - spec.frame_rect.2) * sy).round() as i32,
        (spec.frame_rect.1 * sx).round() as i32,
        ((spec.virtual_h - spec.frame_rect.3) * sy).round() as i32,
    );
    let brake_gas = (w as i32 - 164, h as i32 - 66, w as i32 - 16, h as i32 - 14);
    let steer_pad = (16, h as i32 - 66, 162, h as i32 - 14);
    let top_strip = (w as i32 - 240, 10, w as i32 - 14, 34);
    for (name, r) in [("BRAKE/GAS", brake_gas), ("LEFT/RIGHT", steer_pad), ("TOP_STRIP", top_strip)] {
        let overlap_x = adv_px.0 < r.2 && r.0 < adv_px.2;
        let overlap_y = adv_px.1 < r.3 && r.1 < adv_px.3;
        assert!(!(overlap_x && overlap_y), "Route Advisor {adv_px:?} overlaps {name} {r:?}");
    }

    // Render a real 3D driving background via Lavapipe (chase view behind W900 on dusk asphalt).
    let mut rgba = if truck_fixture.exists() {
        let tvfs = Vfs::open_loose(&truck_fixture);
        let cdir = std::env::temp_dir().join("ots_cloud_adviser_cache");
        let _ = std::fs::create_dir_all(&cdir);
        let mut cache = Cache::new(&cdir).expect("Cache::new");
        cache.texture_max = 256;
        let (mut renderer, _, _) =
            ots_android::menu_showcase::build_showroom_renderer(&tvfs, &cache, w, h, "kenworth_w900")
                .expect("build_showroom_renderer");
        let chase_cam = wts_render::Camera {
            position: [0.0, 4.2, 13.5],
            yaw: 0.0,
            pitch: 10.0,
            roll: 0.0,
            fov_y: 58.0,
            near: 0.4,
        };
        renderer.render(&chase_cam).expect("render chase");
        renderer.read_rgba().expect("read_rgba chase")
    } else {
        vec![48u8; (w * h * 4) as usize]
    };

    let used_paths = ots_android::adviser_ui::composite_adviser_ui_rgba_logged(
        &mut rgba,
        w,
        h,
        &spec,
        Some(&ui_vfs),
        45,
        "G6",
        65,
        "ALBUQUERQUE",
        "41.9 MI  $1800",
    );

    let mut seen = std::collections::HashSet::new();
    let mut used_misses = Vec::new();
    for p in &used_paths {
        assert!(seen.insert(p.as_str()), "duplicate adviser texture path used: {p}");
        if !inv_set.contains(p.as_str()) {
            used_misses.push(p.as_str());
        }
    }
    println!("ADVISER_USED_TEXTURES ({}) misses={used_misses:?}:", used_paths.len());
    for p in &used_paths {
        println!("  - {p}");
    }
    assert!(used_misses.is_empty(), "missing adviser textures in ui_inventory.txt: {used_misses:?}");
    assert!(used_paths.len() >= 9, "expected >=9 unique decoded adviser textures, got {}", used_paths.len());

    let out_png = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/cloud_adviser_ui_v2.png");
    if let Some(parent) = out_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let png = ots_android::ui_assets::encode_png_rgba(w, h, &rgba);
    std::fs::write(&out_png, &png).expect("write PNG");

    println!(
        "ADVISER_CHECK: files={:?} source_elements={} decoded_tex={} adv_px={adv_px:?} saved={}",
        spec.source_files,
        spec.source_elements,
        used_paths.len(),
        out_png.display()
    );
}
