//! The `coll` part of a prefab model, read from the local ATS install at test time (`WTS_GAME`,
//! else the default Steam path). Nothing is kept from it. Without an install the test says so
//! and passes.

use std::path::PathBuf;

use wts_formats::model::collision_mesh;
use wts_formats::vfs::Vfs;

const PMG: &str = "prefab/depots/road_service/id_road_service.pmg";

/// The Barstow road-service depot: one piece of 933 vertices and 503 triangles, reaching the
/// 7.2 m roof (spec item-collision-and-curves section 9.1, measured on the live actor).
#[test]
fn road_service_collision_part() {
    let game = std::env::var_os("WTS_GAME").map_or_else(|| PathBuf::from("F:/Steam/steamapps/common/American Truck Simulator"), PathBuf::from);
    let Some(vfs) = Vfs::open(&game).ok().filter(|v| v.contains(PMG)) else {
        eprintln!("no ATS install with {PMG} at {}: test skipped", game.display());
        return;
    };
    let (points, tris) = collision_mesh(&vfs.read(PMG).unwrap(), &|_| true).unwrap();
    assert_eq!((points.len(), tris.len()), (933, 503));
    let top = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!((7.0..7.5).contains(&top), "top {top}");
}

/// `OTS_COLL_PARTS=/prefab/a.pmd,...`: each model's parts, which variants show them, and which are `coll`.
#[test]
fn print_parts_env() {
    let Ok(list) = std::env::var("OTS_COLL_PARTS") else { return };
    let game = std::env::var_os("WTS_GAME").map_or_else(|| PathBuf::from("F:/Steam/steamapps/common/American Truck Simulator"), PathBuf::from);
    let vfs = Vfs::open(&game).unwrap();
    for pmd in list.split(',') {
        let m = wts_formats::model::Model::load(&vfs, pmd).unwrap();
        let variants: Vec<String> = m.desc.variants.iter().map(|&v| wts_formats::token_text(v)).collect();
        println!("{pmd}: variants {variants:?}, looks {}", m.desc.looks.len());
        for (p, &n) in m.part_names.iter().enumerate() {
            let shown: Vec<usize> = (0..variants.len()).filter(|&v| m.shows(v, p)).collect();
            println!("  part {p} {}: shown in variants {shown:?}", wts_formats::token_text(n));
        }
    }
}
