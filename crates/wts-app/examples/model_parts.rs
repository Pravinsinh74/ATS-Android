//! Per-part bounding boxes of a model: `model_parts GAME_DIR /model2/x.pmd [part names to label]`. For checking
//! what a curve model's parts hold (sizes along X, Y and Z) against the way the curve builder places them.
use anyhow::{Context, Result};
use wts_formats::model::Model;
use wts_formats::vfs::Vfs;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let vfs = Vfs::open(args.first().context("GAME_DIR")?.as_ref())?;
    let path = args.get(1).context("model path")?;
    if let Some(name) = path.strip_prefix("def:") {
        // `def:2k000`: the curve model definition's lines.
        let defs = wts_formats::defs::WorldDefs::load(&vfs);
        let u = defs.curve_models.get(name).context("no such curve model")?;
        for (k, v) in &u.attributes {
            println!("{k}: {v}");
        }
        return Ok(());
    }
    let model = Model::load(&vfs, path)?;
    let mut rows: std::collections::BTreeMap<usize, ([f32; 3], [f32; 3], usize)> = Default::default();
    for p in &model.pieces {
        let e = rows.entry(p.part).or_insert(([f32::MAX; 3], [f32::MIN; 3], 0));
        for v in &p.positions {
            for k in 0..3 {
                e.0[k] = e.0[k].min(v[k]);
                e.1[k] = e.1[k].max(v[k]);
            }
        }
        e.2 += p.indices.len() / 3;
    }
    for (part, (lo, hi, tris)) in rows {
        let token = model.part_names[part];
        let name = args.iter().skip(2).find(|n| wts_formats::token(n) == token).cloned().unwrap_or_default();
        println!("part {part} {name} token {token:#x} tris {tris}: x {:.2}..{:.2} y {:.2}..{:.2} z {:.2}..{:.2}", lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]);
    }
    Ok(())
}
