use std::path::PathBuf;

use ots_android::truck::assemble_truck_chunk;
use wts_cook::cache::Cache;
use wts_formats::vfs::Vfs;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_fixtures/ats132_truck_fixture")
}

#[test]
fn ats132_truck_fixture_loads_cab_chassis_textures_and_wheels() {
    let dir = fixture_dir();
    if !dir.is_dir() {
        eprintln!(
            "SKIP: {} not present (export via Android 'Export Truck Fixture' button and extract here)",
            dir.display()
        );
        return;
    }

    let vfs = Vfs::open_loose(&dir);
    let cache_dir = std::env::temp_dir().join("ots_ats132_truck_fixture_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let cache = Cache::new(&cache_dir).expect("Cache::new failed");
    let assembled = assemble_truck_chunk(&vfs, &cache)
        .expect("assemble_truck_chunk failed on extracted ATS 1.32 truck fixture");

    println!(
        "TRUCK FIXTURE: path={} variant={} draws={} tris={} hidden={} bound_tex={} wheels_loaded={:?} wheel_locs={} wheel_paths={:?}",
        assembled.truck_path,
        assembled.variant_name,
        assembled.dyn_draws,
        assembled.dyn_tris,
        assembled.hidden_draws,
        assembled.bound_tex,
        assembled.wheels_loaded,
        assembled.wheel_locs.len(),
        assembled.wheel_paths,
    );

    let truck_model = {
        let pmd = vfs.read(&assembled.truck_path).expect("read truck.pmd");
        let pmg_path = format!("{}.pmg", assembled.truck_path.strip_suffix(".pmd").unwrap());
        let pmg = vfs.read(&pmg_path).expect("read truck.pmg");
        wts_formats::model::Model::parse(&assembled.truck_path, &pmd, &pmg).expect("parse truck")
    };
    let look0 = truck_model.desc.materials.first().expect("look 0");
    println!("TRUCK look0 ({} mats):", look0.len());
    for (i, raw_m) in look0.iter().enumerate() {
        let abs = wts_cook::blob::resolve_material(&assembled.truck_path, raw_m);
        let raw_txt = vfs
            .read(&abs)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        let eff = ots_android::truck::extract_raw_mat_effect(&raw_txt);
        let tex0 = ots_android::truck::extract_raw_mat_tex0(&raw_txt);
        println!("  m{i}: {abs} | eff={eff:?} | tex0={tex0:?}");
        if i == 0 {
            assert!(eff.contains("shadowonly"), "expected m0 shadowonly, got {eff:?}");
        }
        if i == 9 {
            assert!(eff.contains("fakeshadow"), "expected m9 fakeshadow, got {eff:?}");
        }
    }

    assert!(
        assembled.dyn_draws > 0 && assembled.dyn_tris > 0,
        "expected non-zero truck draws & triangles, got draws={} tris={}",
        assembled.dyn_draws,
        assembled.dyn_tris
    );
    assert!(
        assembled.variant_name.contains('+'),
        "expected cab+chassis combined variant (containing '+'), got {:?}",
        assembled.variant_name
    );
    assert!(
        assembled.bound_tex > 0,
        "expected non-zero bound truck textures (tex > 0), got {}",
        assembled.bound_tex
    );
    assert_eq!(
        assembled.wheels_loaded,
        [true, true, true, true],
        "expected all 4 wheel meshes loaded (ft, rt, fr, rr), got {:?} paths={:?}",
        assembled.wheels_loaded,
        assembled.wheel_paths
    );
    assert_eq!(
        assembled.wheel_locs.len(),
        6,
        "expected 6 wheel locators, got {}",
        assembled.wheel_locs.len()
    );
    let mut front_cnt = 0usize;
    let mut rear_cnt = 0usize;
    for &(pos, is_front, is_right) in &assembled.wheel_locs {
        println!(
            "  wheel loc: front={is_front} right={is_right} pos=({:.4}, {:.4}, {:.4})",
            pos.x, pos.y, pos.z
        );
        if is_front {
            front_cnt += 1;
            assert!(
                (-4.2..-3.5).contains(&pos.z),
                "front wheel Z {:.4} not aligned with W900 front fender arch (~-3.975)",
                pos.z
            );
        } else {
            rear_cnt += 1;
            assert!(
                (2.2..4.2).contains(&pos.z),
                "rear wheel Z {:.4} not aligned with chs_long1 rear tandem frame (~2.45..3.79)",
                pos.z
            );
        }
        assert!(
            (0.45..0.58).contains(&pos.y),
            "wheel Y {:.4} out of resting road range",
            pos.y
        );
    }
    assert_eq!((front_cnt, rear_cnt), (2, 4));
}
