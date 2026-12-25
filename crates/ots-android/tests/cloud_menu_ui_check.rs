//! Headless Mesa Lavapipe visual check for the ATS 1.32 Main Menu (`960x540`).
//!
//! Renders the brightened 3D showroom floor + active truck showcase, measures
//! `floor_avg_luma`, composites the real parsed `/ui/desktop.sii` + `/ui/button_bar.sii`
//! layout (with decoded `/material/ui/` icons), asserts bounds & non-overlap, and saves
//! `target/cloud_menu_ui.png`.
//!
//! Run with:
//!   cargo test -p ots-android --test cloud_menu_ui_check -- --nocapture

use std::path::Path;

use wts_cook::Cache;
use wts_formats::vfs::Vfs;

#[test]
fn cloud_menu_ui_renders_lit_floor_and_desktop_sii() {
    let truck_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_truck_fixture");
    let ui_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_ui_fixture");
    if !truck_fixture.exists() || !ui_fixture.exists() {
        println!("SKIP: ats132_truck_fixture or ats132_ui_fixture not found");
        return;
    }

    let (w, h) = (960u32, 540u32);
    let truck_vfs = Vfs::open_loose(&truck_fixture);
    let ui_vfs = Vfs::open_loose(&ui_fixture);
    let cache_dir = std::env::temp_dir().join("ots_cloud_menu_ui_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let mut cache = Cache::new(&cache_dir).expect("Cache::new");
    cache.texture_max = 256;

    // 1. Render the live 3D showroom floor + matching active truck.
    let (mut renderer, truck_loaded, garage_pmd) =
        ots_android::menu_showcase::build_showroom_renderer(
            &truck_vfs,
            &cache,
            w,
            h,
            "kenworth_w900",
        )
        .expect("build_showroom_renderer");
    assert!(truck_loaded, "expected 3D truck to load in menu showcase");

    let cam = ots_android::menu_showcase::showroom_camera(0.0);
    renderer.render(&cam).expect("render menu showcase");
    let mut rgba = renderer.read_rgba().expect("read_rgba");
    assert_eq!(rgba.len(), (w * h * 4) as usize);

    // Measure floor luminance on the concrete pad left & right of the truck (before UI overlay).
    let (mut sum_luma, mut count) = (0.0f64, 0usize);
    for y in (h * 62 / 100)..(h * 78 / 100) {
        for x in (w * 8 / 100)..(w * 24 / 100) {
            let i = ((y * w + x) * 4) as usize;
            let luma = 0.2126 * rgba[i] as f64
                + 0.7152 * rgba[i + 1] as f64
                + 0.0722 * rgba[i + 2] as f64;
            sum_luma += luma;
            count += 1;
        }
    }
    let floor_avg_luma = if count > 0 { sum_luma / count as f64 } else { 0.0 };

    // 2. Parse ALL real desktop .sii files (desktop, button_double_bar, time_widget, personal_widget, company_widget, notifications).
    let spec = ots_android::ui_sii::build_desktop_ui_spec(&ui_vfs);
    assert!(spec.source_files.len() >= 6, "expected >=6 desktop .sii files parsed, got {:?}", spec.source_files);
    assert!(spec.source_elements >= 25, "expected >=25 parsed desktop .sii elements, got {}", spec.source_elements);
    assert_eq!(spec.dock_tiles.len(), 10, "expected 10 bottom dock tiles");
    assert_eq!(spec.player_tiles.len(), 8, "expected 8 PLAYER tiles");
    assert_eq!(spec.company_tiles.len(), 6, "expected 6 COMPANY tiles");

    // Assert every tile sits inside [0, 1440] x [0, 900] with zero overlap.
    for (i, a) in spec.tiles.iter().enumerate() {
        assert!(
            a.coords_l >= 0.0 && a.coords_r <= spec.virtual_w && a.coords_b >= 0.0 && a.coords_t <= spec.virtual_h,
            "tile {} out of bounds: ({},{},{},{})",
            a.key, a.coords_l, a.coords_r, a.coords_t, a.coords_b
        );
        for b in &spec.tiles[i + 1..] {
            let overlap_x = a.coords_l < b.coords_r - 0.5 && b.coords_l < a.coords_r - 0.5;
            let overlap_y = a.coords_b < b.coords_t - 0.5 && b.coords_b < a.coords_t - 0.5;
            assert!(!(overlap_x && overlap_y), "tiles {} and {} overlap!", a.key, b.key);
        }
    }

    // Audit all 24 tile icons + driver portrait + company emblem against ui_inventory.txt.
    let inv_path = ui_fixture.join("ui_inventory.txt");
    let inv_set: std::collections::HashSet<String> = std::fs::read_to_string(&inv_path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .collect();
    let mut real_hits = 0usize;
    let mut real_misses = Vec::new();
    let mut check_paths: Vec<&str> = spec
        .dock_tiles
        .iter()
        .chain(&spec.player_tiles)
        .chain(&spec.company_tiles)
        .map(|t| t.mat_path.as_str())
        .collect();
    check_paths.push("/material/ui/driver_plate.mat"); // driver portrait slot
    check_paths.push("/material/ui/adviser/money_icon.mat"); // company emblem slot
    for p in &check_paths {
        if inv_set.contains(*p) {
            real_hits += 1;
        } else {
            real_misses.push(*p);
        }
    }
    println!("REAL_MENU_ICONS={real_hits}/{} misses={real_misses:?}", check_paths.len());
    assert_eq!(real_hits, check_paths.len(), "expected all {} menu icon .mat paths in ui_inventory.txt", check_paths.len());

    // 3. Apply warm SCS sunset gradient backdrop behind hero truck, then composite full desktop UI.
    ots_android::ui_sii::paint_sunset_backdrop(&mut rgba, w, h);
    let decoded_tex = ots_android::ui_sii::composite_desktop_ui_rgba(&mut rgba, w, h, &spec, Some(&ui_vfs));

    let out_png = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/cloud_menu_ui.png");
    if let Some(parent) = out_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let png = ots_android::ui_assets::encode_png_rgba(w, h, &rgba);
    std::fs::write(&out_png, &png).expect("write PNG");

    println!("PARSED_DESKTOP_SII ({} files): {}", spec.source_files.len(), spec.source_files.join(", "));
    println!(
        "MENU_UI_CHECK: garage_pmd={garage_pmd:?} truck_loaded={truck_loaded} floor_avg_luma={floor_avg_luma:.1} source_elements={} tiles={} (dock={} player={} company={}) decoded_tex={decoded_tex} saved={}",
        spec.source_elements,
        spec.tiles.len(),
        spec.dock_tiles.len(),
        spec.player_tiles.len(),
        spec.company_tiles.len(),
        out_png.display()
    );
    assert!(floor_avg_luma > 35.0, "expected lit dusk studio floor (luma > 35), got {floor_avg_luma:.1}");
}
