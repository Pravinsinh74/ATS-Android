//! Headless Mesa Lavapipe render check for the live 3D ATS Main Menu showcase.
//!
//! Run with:
//!   cargo test -p ots-android --test cloud_menu_check -- --nocapture

use std::path::PathBuf;

use ots_android::menu_showcase::{build_showroom_renderer, showroom_camera};
use wts_cook::cache::Cache;
use wts_formats::vfs::Vfs;

#[test]
fn cloud_menu_check_renders_3d_truck_showroom() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_fixtures/ats132_truck_fixture");
    if !dir.is_dir() {
        println!("SKIP: test_fixtures/ats132_truck_fixture not present");
        return;
    }

    let out_png = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/cloud_menu_bg.png");
    if let Some(parent) = out_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let vfs = Vfs::open_loose(&dir);
    let cache_dir = std::env::temp_dir().join("ots_cloud_menu_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let cache = Cache::new(&cache_dir).expect("Cache::new");

    let (w, h) = (640u32, 360u32);
    let (mut renderer, truck_loaded, garage_pmd) =
        build_showroom_renderer(&vfs, &cache, w, h, "kenworth_w900")
            .expect("build_showroom_renderer");
    assert!(truck_loaded, "expected active 3D truck to load in showroom");

    let cam = showroom_camera(0.0);
    renderer.render(&cam).expect("showroom render");
    let rgba = renderer.read_rgba().expect("read_rgba");
    assert_eq!(rgba.len(), (w * h * 4) as usize);

    let png = ots_android::ui_assets::encode_png_rgba(w, h, &rgba);
    std::fs::write(&out_png, &png).expect("write target/cloud_menu_bg.png");

    // Measure luminance and non-floor / non-sky pixels in the upper/center frame.
    let mut luma_sum = 0u64;
    let total_px = (w * h) as u64;
    for px in rgba.chunks_exact(4) {
        luma_sum += (px[0] as u64 * 299 + px[1] as u64 * 587 + px[2] as u64 * 114) / 1000;
    }
    let avg_luma = (luma_sum as f64) / (total_px as f64);

    // Sample sky color (top-left) and check contrast variation in the center truck box.
    let bg_r = rgba[0] as i32;
    let bg_g = rgba[1] as i32;
    let bg_b = rgba[2] as i32;
    let mut truck_region_px = 0usize;
    let mut varied_px = 0usize;
    for y in (h as usize / 6)..(h as usize * 3 / 4) {
        for x in (w as usize / 5)..(w as usize * 4 / 5) {
            let i = (y * w as usize + x) * 4;
            truck_region_px += 1;
            let dr = (rgba[i] as i32 - bg_r).abs();
            let dg = (rgba[i + 1] as i32 - bg_g).abs();
            let db = (rgba[i + 2] as i32 - bg_b).abs();
            if dr + dg + db > 45 {
                varied_px += 1;
            }
        }
    }
    let varied_pct = (varied_px as f64) * 100.0 / (truck_region_px as f64);
    println!(
        "MENU_SHOWROOM: truck_loaded={truck_loaded} garage_pmd={garage_pmd:?} avg_luma={avg_luma:.1} center_varied_pct={varied_pct:.2}% saved={}",
        out_png.display()
    );
    assert!(avg_luma > 25.0, "frame too dark/black: avg_luma={avg_luma:.1}");
    assert!(varied_pct > 15.0, "expected visible truck geometry in center frame, got {varied_pct:.2}%");
}
