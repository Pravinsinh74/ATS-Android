//! Material effects of one cooked cache that another cache does not have.
//!
//! ```text
//! effects --cache DIR --other DIR     effects only in --cache: materials, texture slots, one example
//! effects --cache DIR --model PMD     every material of one cooked model
//! ```
//!
//! Used to find what ETS2 materials ask of the renderer that ATS never did.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use anyhow::{Context, Result};
use wts_cook::blob::MaterialView;
use wts_cook::store::{self, Decoder, KIND_MATERIAL, STATUS_OK};

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

/// effect -> (materials, texture slot names, first material path)
fn census(cache: &PathBuf) -> Result<BTreeMap<String, (usize, BTreeSet<String>, String)>> {
    let store = store::open(&store::index_path(cache))?;
    let mut dec = Decoder::new()?;
    let mut out: BTreeMap<String, (usize, BTreeSet<String>, String)> = BTreeMap::new();
    for e in store.entries().iter().filter(|e| e.kind == KIND_MATERIAL && e.status == STATUS_OK) {
        let Some(m) = store.blob(e, &mut dec).ok().and_then(MaterialView::new) else { continue };
        let row = out.entry(m.effect().to_string()).or_insert_with(|| (0, BTreeSet::new(), store.path(e).to_string()));
        row.0 += 1;
        row.1.extend(m.textures().map(|(slot, _, _)| slot.to_string()));
    }
    Ok(out)
}

/// Every material of one cooked model: look, slot, path, effect, textures, diffuse and tint.
fn model_materials(cache: &PathBuf, model: &str) -> Result<()> {
    let store = store::open(&store::index_path(cache))?;
    let (mut dec, mut dec2) = (Decoder::new()?, Decoder::new()?);
    let mesh = store.mesh(model, &mut dec).and_then(wts_cook::blob::MeshView::new).with_context(|| format!("{model}: not in the cache"))?;
    for look in 0..mesh.looks().len().max(1) {
        for slot in 0..mesh.header.material_slots as usize {
            let (_, path) = mesh.material(look, slot);
            let Some(m) = store.material(path, &mut dec2).and_then(MaterialView::new) else {
                println!("look {look} slot {slot}\t{path}\tnot in the cache");
                continue;
            };
            let tex: Vec<String> = m.textures().map(|(s, _, p)| format!("{s}={p}")).collect();
            println!("look {look} slot {slot}\t{path}\t{}\t{}\tdiffuse {:?}\ttint {:?}", m.effect(), tex.join(","), m.attribute("diffuse"), m.attribute("tint"));
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let cache = PathBuf::from(take(&mut args, "--cache").context("--cache DIR")?);
    if let Some(model) = take(&mut args, "--model") {
        return model_materials(&cache, &model);
    }
    let other = PathBuf::from(take(&mut args, "--other").context("--other DIR")?);
    let (a, b) = (census(&cache)?, census(&other)?);
    let only: Vec<_> = a.iter().filter(|(k, _)| !b.contains_key(*k)).collect();
    println!("{} effects ({} materials) in {}; {} effects in {}", a.len(), a.values().map(|r| r.0).sum::<usize>(), cache.display(), b.len(), other.display());
    println!("{} effects ({} materials) only in the first:", only.len(), only.iter().map(|(_, r)| r.0).sum::<usize>());
    let mut rows: Vec<_> = only.into_iter().collect();
    rows.sort_by(|x, y| y.1.0.cmp(&x.1.0));
    for (effect, (n, slots, first)) in rows {
        println!("{n}\t{effect}\t{}\t{first}", slots.iter().cloned().collect::<Vec<_>>().join(","));
    }
    Ok(())
}
