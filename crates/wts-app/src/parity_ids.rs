//! `ots parity --ids`: which meshes, submeshes, materials and effects cover the worst-differing
//! tiles of each slice pose.
//!
//! Each pose is rendered a second time in the renderer's ID view (`wts_render::set_id_view`,
//! debug view 17 of `draw.frag`) on a scene where every distinct (mesh, submesh, material) of the
//! draws has a material slot of its own (`wts_render::scene::flatten_ids`). A pixel of the ID
//! picture holds that slot: red and green its number (red the low byte), blue the effect kind,
//! alpha 255. The sky is slot 65535, kind 255. The nearest surface wins; a blended surface counts
//! from half alpha up. One sample per pixel, where the colour picture is the mean of four.
//!
//! The comparison is the one of `ots parity`: CIE76 difference of the 8x8-pixel block means of the
//! stock and our picture (masked boxes left out). Blocks are summed in tiles of 4x4 blocks
//! (32x32 pixels); the [`TILES`] tiles with the largest sum are the worst tiles. Each block of a
//! worst tile hands its difference to the draws under its pixels, in proportion to the pixels
//! each covers. The draws are ranked by that share, summed over the worst tiles.
//!
//! Output per pose, `<id>.ids.json`: the worst tiles and the ranked draws (mesh, submesh, scene
//! material file, its effect, shader family, mesh size, pixels, tiles, summed difference) and the
//! same summed per mesh. `<id>.ids.png` is the ID picture. `docs/parity-attribution.md` is the
//! table over all poses. Mesh numbers belong to one pose's scene; across poses the material is
//! the key that stays.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Result, ensure};
use serde_json::json;
use wts_formats::material::Material as Mat;
use wts_formats::vfs::Vfs;
use wts_render::gpu_types::{
    FX_AMOD, FX_DIF, FX_GLASS, FX_GRASS, FX_LAMP, FX_LEAVES, FX_MSDF, FX_MULT, FX_MULT_IAMOD, FX_OCLU, FX_OVER_OPAC, FX_PAINT, FX_SIGN, FX_WEIGHT, FX_WEIGHT_TG, MAT_GLOW, MAT_LAMP, MAT_LIGHT, MAT_VEG, MAT_WATER,
};
use wts_render::scene::Flat;
use wts_render::{Camera, Renderer};
use wts_world::Scene;

use crate::compare::{Rgba, lab};

/// The slot of the sky.
pub const SKY: u32 = 0xFFFF;
/// Blocks per tile side.
const TILE: u32 = 4;
/// Worst tiles attributed per pose.
const TILES: usize = 24;
/// Draws listed per pose.
const LISTED: usize = 30;

/// The ID picture of a pose and what its slots name.
pub struct Ids {
    pub px: Vec<u8>,
    /// Per slot: mesh, submesh, scene material.
    pub keys: Vec<(u32, u32, u32)>,
    /// Per slot: effect kind (`FX_*`) and `MAT_*` flags.
    pub kinds: Vec<(u32, u32)>,
    pub materials: Vec<String>,
    /// Per mesh: vertices, triangles of the first LOD of every submesh, generated from curves.
    pub meshes: Vec<(usize, usize, bool)>,
    pub unknown_pixels: u64,
}

/// The shader family that draws a material of this kind and these `MAT_*` flags.
fn family(kind: u32, flags: u32, effect: &str) -> &'static str {
    if flags & MAT_WATER != 0 {
        "water"
    } else if flags & MAT_VEG != 0 || kind == FX_LEAVES || kind == FX_GRASS {
        "veg"
    } else if flags & (MAT_LIGHT | MAT_LAMP | MAT_GLOW) != 0 || kind == FX_LAMP {
        "lamps"
    } else {
        match kind {
            FX_GLASS => "glass",
            FX_AMOD | FX_WEIGHT | FX_WEIGHT_TG | FX_OVER_OPAC => "layered",
            FX_MULT | FX_MULT_IAMOD | FX_OCLU => "mult",
            FX_SIGN | FX_MSDF => "signs",
            FX_PAINT => "paint",
            // The effect asks for a second layer the shader does not draw (`tg1`): the base layer stands in.
            FX_DIF if wts_render::scene::effect_kind(effect).0 != FX_DIF || effect.contains(".tg1") => "base (second layer not drawn)",
            _ => "base",
        }
    }
}

/// Renders the ID picture of the scene. The renderer holds the colour scene on entry and again on exit.
pub fn capture(r: &mut Renderer, cam: &Camera, scene: &Scene, flat: &Flat, ids: (&Flat, Vec<(u32, u32, u32)>)) -> Result<Ids> {
    let (flat_ids, keys) = ids;
    ensure!(keys.len() < SKY as usize, "{} draws in the ID picture, it holds 65535", keys.len());
    r.set_scene(flat_ids)?;
    wts_render::set_id_view(true);
    // Four frames: the culling of a frame uses the depth of the one before.
    let px = (0..4).try_for_each(|_| r.render(cam).map(drop)).and_then(|()| r.read_rgba());
    wts_render::set_id_view(false);
    r.set_scene(flat)?;
    let mut px = px?;
    let kinds: Vec<(u32, u32)> = flat_ids.materials.iter().map(|m| (m.k[0], m.m[1])).collect();
    let mut unknown = 0;
    for p in px.chunks_exact_mut(4) {
        let (slot, kind) = (u32::from(p[0]) | u32::from(p[1]) << 8, u32::from(p[2]));
        let good = if slot == SKY { kind == 255 } else { kinds.get(slot as usize).is_some_and(|k| k.0 & 255 == kind) };
        p[3] = 255;
        unknown += u64::from(!good);
    }
    let meshes = scene
        .meshes
        .iter()
        .enumerate()
        .map(|(i, m)| (m.vertices.len(), m.submeshes.iter().map(|s| s.lods[0].index_count as usize / 3).sum(), i as u32 >= scene.first_generated_mesh))
        .collect();
    Ok(Ids { px, keys, kinds, materials: scene.materials.clone(), meshes, unknown_pixels: unknown })
}

/// One ranked draw of a pose.
pub struct Row {
    pub pose: String,
    pub mesh: u32,
    pub sub: u32,
    pub material: String,
    pub effect: String,
    pub family: String,
    pub verts: usize,
    pub tris: usize,
    pub generated: bool,
    pub pixels: u64,
    pub tiles: usize,
    pub diff: f64,
}

/// Mean linear colour of the unmasked pixels of a block; `None` when most of it is masked.
fn block(img: &Rgba, mask: &[bool], b: [u32; 4]) -> Option<[f64; 3]> {
    let lin = |v: u8| crate::compare::srgb_to_linear(f64::from(v) / 255.0);
    let (mut sum, mut n) = ([0.0; 3], 0u32);
    for y in b[1]..b[3] {
        for x in b[0]..b[2] {
            let i = (y * img.w + x) as usize;
            if !mask[i] {
                for c in 0..3 {
                    sum[c] += lin(img.px[i * 4 + c]);
                }
                n += 1;
            }
        }
    }
    (n * 2 >= (b[2] - b[0]) * (b[3] - b[1])).then(|| sum.map(|v| v / f64::from(n)))
}

/// Ranks the draws of one pose by the difference of the worst tiles; writes `<id>.ids.json` and `.ids.png`.
pub fn attribute(id: &str, game: &Rgba, ours: &Rgba, mask: &[bool], ids: &Ids, vfs: &Vfs, out: &Path) -> Result<()> {
    let (w, h) = (game.w, game.h);
    ensure!(ids.px.len() == (w * h * 4) as usize, "the ID picture does not have the size of the pictures");
    let (bw, bh) = (w / crate::parity::BLOCK, h / crate::parity::BLOCK);
    let b = crate::parity::BLOCK;
    let mut de = vec![0.0f64; (bw * bh) as usize];
    for by in 0..bh {
        for bx in 0..bw {
            let px = [bx * b, by * b, (bx + 1) * b, (by + 1) * b];
            if let (Some(g), Some(o)) = (block(game, mask, px), block(ours, mask, px)) {
                let (g, o) = (lab(g), lab(o));
                de[(by * bw + bx) as usize] = ((g[0] - o[0]).powi(2) + (g[1] - o[1]).powi(2) + (g[2] - o[2]).powi(2)).sqrt();
            }
        }
    }
    let (tw, th) = (bw.div_ceil(TILE), bh.div_ceil(TILE));
    let mut tiles: Vec<(f64, u32, u32)> = Vec::new();
    for ty in 0..th {
        for tx in 0..tw {
            let sum: f64 = (ty * TILE..((ty + 1) * TILE).min(bh)).flat_map(|y| (tx * TILE..((tx + 1) * TILE).min(bw)).map(move |x| (x, y))).map(|(x, y)| de[(y * bw + x) as usize]).sum();
            tiles.push((sum, tx, ty));
        }
    }
    let total: f64 = tiles.iter().map(|t| t.0).sum();
    tiles.sort_by(|a, b| b.0.total_cmp(&a.0));
    tiles.truncate(TILES);

    // slot -> (diff, pixels, tiles)
    let mut by_slot: BTreeMap<u32, (f64, u64, usize)> = BTreeMap::new();
    for &(_, tx, ty) in &tiles {
        let mut seen: BTreeMap<u32, ()> = BTreeMap::new();
        for y in ty * TILE..((ty + 1) * TILE).min(bh) {
            for x in tx * TILE..((tx + 1) * TILE).min(bw) {
                let e = de[(y * bw + x) as usize];
                if e == 0.0 {
                    continue;
                }
                let mut count: BTreeMap<u32, u64> = BTreeMap::new();
                for py in y * b..(y + 1) * b {
                    for px in x * b..(x + 1) * b {
                        let i = ((py * w + px) * 4) as usize;
                        *count.entry(u32::from(ids.px[i]) | u32::from(ids.px[i + 1]) << 8).or_default() += 1;
                    }
                }
                for (slot, n) in count {
                    let s = by_slot.entry(slot).or_default();
                    s.0 += e * n as f64 / f64::from(b * b);
                    s.1 += n;
                    if seen.insert(slot, ()).is_none() {
                        s.2 += 1;
                    }
                }
            }
        }
    }
    let mut effects: BTreeMap<u32, String> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut sky = (0.0, 0u64);
    for (&slot, &(diff, pixels, n)) in &by_slot {
        if slot == SKY {
            sky = (diff, pixels);
            continue;
        }
        let Some(&(mesh, sub, mat)) = ids.keys.get(slot as usize) else { continue };
        let name = ids.materials[mat as usize].clone();
        let effect = effects
            .entry(mat)
            .or_insert_with(|| {
                let file = name.rsplit_once('#').map_or(name.as_str(), |(p, _)| p);
                Mat::load(vfs, file).map(|m| m.effect).unwrap_or_default()
            })
            .clone();
        let (kind, flags) = ids.kinds[slot as usize];
        let (verts, tris, generated) = ids.meshes[mesh as usize];
        rows.push(Row { pose: id.to_string(), mesh, sub, material: name, family: family(kind, flags, &effect).to_string(), effect, verts, tris, generated, pixels, tiles: n, diff });
    }
    rows.sort_by(|a, b| b.diff.total_cmp(&a.diff));

    let mut meshes: BTreeMap<u32, (f64, u64, usize)> = BTreeMap::new();
    for r in &rows {
        let m = meshes.entry(r.mesh).or_default();
        m.0 += r.diff;
        m.1 += r.pixels;
        m.2 += 1;
    }
    let mut meshes: Vec<_> = meshes.into_iter().collect();
    meshes.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    let doc = json!({
        "id": id,
        "metric": "CIE76 of 8x8 block means; tiles are 32x32 pixels; diff is each block's difference shared by pixel count",
        "picture_diff_sum": r1(total),
        "worst_tiles": tiles.iter().map(|(s, x, y)| json!({ "px": [x * TILE * b, y * TILE * b, ((x + 1) * TILE * b).min(w), ((y + 1) * TILE * b).min(h)], "diff": r1(*s) })).collect::<Vec<_>>(),
        "attributed_diff": r1(by_slot.values().map(|s| s.0).sum()),
        "sky": { "diff": r1(sky.0), "pixels": sky.1 },
        "unknown_pixels": ids.unknown_pixels,
        "meshes": meshes.iter().take(10).map(|(m, (d, p, n))| json!({ "mesh": m, "diff": r1(*d), "pixels": p, "draws": n, "vertices": ids.meshes[*m as usize].0, "generated": ids.meshes[*m as usize].2 })).collect::<Vec<_>>(),
        "draws": rows.iter().take(LISTED).map(|r| json!({
            "mesh": r.mesh, "submesh": r.sub, "material": r.material, "effect": r.effect, "family": r.family,
            "vertices": r.verts, "triangles": r.tris, "generated": r.generated, "pixels": r.pixels, "tiles": r.tiles, "diff": r1(r.diff),
        })).collect::<Vec<_>>(),
    });
    std::fs::write(out.join(format!("{id}.ids.json")), serde_json::to_string_pretty(&doc)?)?;
    crate::shot::write_png(&out.join(format!("{id}.ids.png")), w, h, &ids.px)?;
    Ok(())
}

/// The ranked draws of every `<id>.ids.json` in `dir` (a pose from an earlier run counts too).
fn read_rows(dir: &Path) -> Result<Vec<Row>> {
    let mut rows = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".ids.json")).map(str::to_string) else { continue };
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p)?)?;
        for d in v["draws"].as_array().into_iter().flatten() {
            let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
            let n = |k: &str| d[k].as_u64().unwrap_or(0);
            rows.push(Row { pose: id.clone(), mesh: n("mesh") as u32, sub: n("submesh") as u32, material: s("material"), effect: s("effect"), family: s("family"), verts: n("vertices") as usize, tris: n("triangles") as usize, generated: d["generated"].as_bool().unwrap_or(false), pixels: n("pixels"), tiles: n("tiles") as usize, diff: d["diff"].as_f64().unwrap_or(0.0) });
        }
    }
    Ok(rows)
}

/// `docs/parity-attribution.md`: the draws with the largest difference over all poses, and the same by material.
pub fn write_doc(path: &Path, dir: &Path) -> Result<()> {
    let rows = read_rows(dir)?;
    let poses = rows.iter().map(|r| r.pose.as_str()).collect::<std::collections::BTreeSet<_>>().len();
    let rows = &rows[..];
    let mut all: Vec<&Row> = rows.iter().collect();
    all.sort_by(|a, b| b.diff.total_cmp(&a.diff));
    let mut md = format!(
        "# Parity attribution\n\nGenerated by `ots parity --ids` over {poses} poses. Each row is one draw (mesh, submesh, material) in one pose, \
         ranked by its share of the colour difference of that pose's {TILES} worst 32x32 tiles (CIE76 of 8x8 block means, summed). \
         Mesh numbers belong to one pose's scene; `ots pick` for the same pose shows the same numbers. \
         See `crates/wts-app/src/parity_ids.rs` for the method.\n\n## Top 30 draws\n\n\
         | # | Pose | Mesh | Sub | Material | Effect | Family | Verts | Pixels | Tiles | Diff |\n|---|---|---|---|---|---|---|---|---|---|---|\n"
    );
    for (i, r) in all.iter().take(30).enumerate() {
        md += &format!("| {} | `{}` | {}{} | {} | `{}` | `{}` | {} | {} | {} | {} | {:.0} |\n", i + 1, r.pose, r.mesh, if r.generated { " (generated)" } else { "" }, r.sub, r.material, r.effect, r.family, r.verts, r.pixels, r.tiles, r.diff);
    }
    let mut by: BTreeMap<(&str, &str), (f64, usize, Vec<&str>)> = BTreeMap::new();
    for r in rows {
        let e = by.entry((r.material.as_str(), r.effect.as_str())).or_default();
        e.0 += r.diff;
        e.1 += 1;
        if !e.2.contains(&r.pose.as_str()) {
            e.2.push(&r.pose);
        }
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    md += "\n## Top 20 materials, summed over poses\n\n| # | Material | Effect | Diff | Draws | Poses |\n|---|---|---|---|---|---|\n";
    for (i, ((m, e), (d, n, p))) in by.iter().take(20).enumerate() {
        md += &format!("| {} | `{m}` | `{e}` | {d:.0} | {n} | {} |\n", i + 1, p.len());
    }
    std::fs::write(path, md)?;
    Ok(())
}
