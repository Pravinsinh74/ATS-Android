use std::collections::HashSet;
use std::path::PathBuf;

use ots_android::ui_sii::{abgr_to_argb_hex, extract_all_img_srcs, parse_ui_sii};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_fixtures/ats132_ui_fixture")
}

#[test]
fn ats132_ui_fixture_parses_real_sii_layouts_and_verifies_inventory() {
    let dir = fixture_dir();
    if !dir.is_dir() {
        eprintln!(
            "SKIP: {} not present (export via Android 'Export ATS UI Fixture' button and extract here)",
            dir.display()
        );
        return;
    }

    let inv_text =
        std::fs::read_to_string(dir.join("ui_inventory.txt")).expect("read ui_inventory.txt");
    let inv_paths: HashSet<&str> = inv_text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .collect();

    // Verify core music & adviser paths recorded in ui_inventory.txt.
    assert!(
        inv_paths.contains("/sound/music/desktop_1.ogg"),
        "expected /sound/music/desktop_1.ogg in ui_inventory.txt"
    );
    assert!(
        inv_paths.contains("/material/ui/adviser/bcg1.mat"),
        "expected /material/ui/adviser/bcg1.mat in ui_inventory.txt"
    );
    assert!(
        inv_paths.contains("/material/ui/adviser/logo.mat"),
        "expected /material/ui/adviser/logo.mat in ui_inventory.txt"
    );

    // Parse real ATS 1.32 .sii layouts.
    let desktop_txt =
        std::fs::read_to_string(dir.join("ui/desktop.sii")).expect("read ui/desktop.sii");
    let desktop = parse_ui_sii("/ui/desktop.sii", &desktop_txt);
    assert!(
        desktop.elements.iter().any(|e| e.id == 100 && e.kind == "ui::button"),
        "expected DRIVE button (id=100) in ui/desktop.sii"
    );
    let desktop_imgs = extract_all_img_srcs(&desktop_txt);
    assert!(
        desktop_imgs.contains(&"/material/ui/drive_1.mat".to_string()),
        "expected /material/ui/drive_1.mat in desktop.sii, got {desktop_imgs:?}"
    );

    let loading_txt =
        std::fs::read_to_string(dir.join("ui/loading.sii")).expect("read ui/loading.sii");
    let loading = parse_ui_sii("/ui/loading.sii", &loading_txt);
    let bar = loading
        .elements
        .iter()
        .find(|e| e.id == 110)
        .expect("loading progress bar (id=110) in ui/loading.sii");
    assert_eq!(bar.color_abgr.as_deref(), Some("FF00AEFF"));
    assert_eq!(abgr_to_argb_hex("FF00AEFF").as_deref(), Some("#FFFFAE00"));
    let loading_imgs = extract_all_img_srcs(&loading_txt);
    assert!(
        loading_imgs.contains(&"/material/ui/loading/logo.mat".to_string()),
        "expected /material/ui/loading/logo.mat in loading.sii, got {loading_imgs:?}"
    );

    let adviser_txt =
        std::fs::read_to_string(dir.join("ui/adviser.sii")).expect("read ui/adviser.sii");
    let adviser = parse_ui_sii("/ui/adviser.sii", &adviser_txt);
    assert!(
        adviser.elements.len() > 20,
        "expected rich element tree in ui/adviser.sii, got {}",
        adviser.elements.len()
    );
    let adviser_imgs = extract_all_img_srcs(&adviser_txt);
    let mut adviser_in_inv = 0usize;
    for p in &adviser_imgs {
        if p.starts_with("/material/ui/adviser/") {
            assert!(
                inv_paths.contains(p.as_str()),
                "adviser.sii references {p}, missing from ui_inventory.txt"
            );
            adviser_in_inv += 1;
        }
    }
    assert!(adviser_in_inv >= 5, "expected >=5 adviser sprites in inventory, got {adviser_in_inv}");

    println!(
        "UI FIXTURE OK: desktop={} els ({:?}), loading={} els ({:?}), adviser={} els ({} verified in inv)",
        desktop.elements.len(),
        desktop_imgs,
        loading.elements.len(),
        loading_imgs,
        adviser.elements.len(),
        adviser_in_inv,
    );
}
