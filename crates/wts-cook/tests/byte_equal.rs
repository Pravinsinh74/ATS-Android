//! A mesh read back through the mmap API is byte-equal to a fresh in-memory
//! cook of the same source file.
//!
//! Reads the local game install at test time (`WTS_GAME`, else the default
//! Steam path); nothing from the game is kept in the repository. Without an
//! install the test says so and passes.

use std::path::PathBuf;
use std::time::Duration;

use wts_cook::all::{Cooker, Options, Outcome, enumerate_defs};
use wts_cook::blob::{MaterialView, MeshView, cook_model_blob};
use wts_cook::store::{self, Decoder};
use wts_formats::vfs::Vfs;

#[test]
fn cached_mesh_equals_fresh_cook() {
    let game = std::env::var_os("WTS_GAME").map_or_else(|| PathBuf::from("F:/Steam/steamapps/common/American Truck Simulator"), PathBuf::from);
    let Ok(vfs) = Vfs::open(&game) else {
        eprintln!("no game install at {}: test skipped", game.display());
        return;
    };
    let cache = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("byte-equal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    let opts = Options { cache: cache.clone(), budget: Duration::from_secs(120), ..Options::default() };

    // Every 97th model the definitions name: a spread over the content.
    let named = enumerate_defs(&vfs, "def/world");
    assert!(named.models.len() > 1000, "the stock map names thousands of models, found {}", named.models.len());
    let picks: Vec<&String> = named.models.iter().step_by(97).take(40).collect();

    let mut cooked = Vec::new();
    let mut one_material = None;
    {
        let cooker = Cooker::new(&vfs, opts.clone()).unwrap();
        for p in &picks {
            let (outcome, materials) = cooker.model(p);
            if matches!(outcome, Outcome::Cooked { .. } | Outcome::Reused) {
                cooked.push(p.as_str());
                if one_material.is_none() {
                    one_material = materials.into_iter().find(|m| matches!(cooker.material(m).0, Outcome::Cooked { .. }));
                }
            }
        }
        cooker.finish(true).unwrap();
    }
    assert!(cooked.len() >= 20, "only {} of {} picked models cooked", cooked.len(), picks.len());

    {
        let store = store::open(&store::index_path(&cache)).unwrap();
        let mut dec = Decoder::new().unwrap();
        for p in &cooked {
            let pmg = format!("{}.pmg", p.trim_end_matches(".pmd"));
            let fresh = cook_model_blob(p, &vfs.read(p).unwrap(), &vfs.read(&pmg).unwrap(), None, &|m| wts_formats::material::Material::load(&vfs, &wts_cook::blob::resolve_material(p, m)).is_ok_and(|m| wts_cook::billboard::is_leaf_effect(&m.effect))).unwrap();
            let cached = store.mesh(p, &mut dec).unwrap_or_else(|| panic!("{p}: not in the cache"));
            assert!(cached == &fresh[..], "{p}: cached bytes differ from a fresh cook");
            let view = MeshView::new(cached).expect("casts in place");
            assert_eq!(view.vertices().len() as u32, view.header.vertices.count);
        }
        let mat = one_material.expect("a picked model has a material");
        let view = MaterialView::new(store.material(&mat, &mut dec).unwrap()).unwrap();
        assert!(!view.effect().is_empty());
    }

    // A second cooker over the same cache re-cooks nothing.
    {
        let cooker = Cooker::new(&vfs, opts).unwrap();
        for p in &cooked {
            assert_eq!(cooker.model(p).0, Outcome::Hit, "{p}");
        }
    }
    std::fs::remove_dir_all(&cache).unwrap();
}
