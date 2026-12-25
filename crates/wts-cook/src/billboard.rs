//! Leaf clumps of bushes and trees that the game turns to the camera.
//!
//! The newer vegetation models (for example `/model/vegetation/desert/bush2.pmd`)
//! store each leaf clump as a quad squeezed to about a millimetre across. The
//! second texture coordinate set of each corner holds how far that corner
//! stands from the clump's centre when it is drawn: x metres across the view,
//! y metres up. Drawn as stored, such a clump is a line and only the model's
//! flat backing card shows, so a belt of bushes looks like thin strips.
//!
//! Source: the model files themselves, read from the player's install (the
//! squeezed corners and their offsets are plain vertex data), and stock
//! pictures of the same bushes. Nothing here comes from the game binaries.
//!
//! Our own rule: the renderer has no camera-facing vertex path for models, so
//! the cook spreads every clump into two upright cards that cross at its
//! centre, turned by an angle taken from where the clump sits so a bush is
//! not a grid of parallel cards. From the side this reads as the same volume
//! the game draws; from straight above a clump is thinner than in the game.

use std::collections::HashMap;

use wts_formats::model::{Model, Piece};

/// Corners of one triangle closer together than this (level distance,
/// metres) while their offsets differ are a squeezed clump.
const SQUEEZED: f32 = 0.02;
/// Offsets shorter than this (metres) are not a clump corner.
const MIN_OFFSET: f32 = 0.02;
/// Part of the stamp of a cooked model: raise it when this file changes what
/// a cooked model holds, so stored models are cooked again.
pub const REV: u32 = 2;

/// Spreads the squeezed leaf clumps of every piece whose material is a leaf material
/// (`leaf` is asked with the material name as the model file holds it, any look).
/// Returns how many triangles were spread.
///
/// Only leaf materials: vehicle, trailer and machine models also hold thin triangles
/// with a second texture set (lamp and decal layers), and spreading those drew shards
/// around them and made their boxes tens of metres too big (2026-12-06).
pub fn expand_model(model: &mut Model, leaf: &dyn Fn(&str) -> bool) -> usize {
    let leafy: Vec<bool> = (0..model.desc.materials.iter().map(Vec::len).max().unwrap_or(0)).map(|i| model.desc.materials.iter().filter_map(|look| look.get(i)).any(|m| leaf(m))).collect();
    // `WTS_CLUMP_CENSUS=1`: name the materials whose squeezed triangles are now left alone.
    if std::env::var_os("WTS_CLUMP_CENSUS").is_some() {
        for p in model.pieces.iter().filter(|p| !leafy.get(p.material).copied().unwrap_or(false)) {
            let n = expand(&mut p.clone());
            if n > 0 {
                eprintln!("CLUMPS-LEFT {n} {}", model.desc.materials.first().and_then(|l| l.get(p.material)).map_or("", String::as_str));
            }
        }
    }
    model.pieces.iter_mut().filter(|p| leafy.get(p.material).copied().unwrap_or(false)).map(expand).sum()
}

/// The test both cooks use: the material file's effect names leaves (`eut2.leaves.shadow`).
/// `eut2.billboard.*` cards stay in as before this rule (77 materials, 3,650 triangles in the
/// ATS map cook): they are true camera-facing cards with another offset layout, and their own
/// fix is not written yet.
///
/// Census of the ATS map cook, 2026-12-06: before this test 494,442 squeezed triangles in 81
/// other effects were spread too, most of them lamp (`eut2.lamp.add.env`, 116,181) and building
/// layers (`eut2.dif.spec.amod.dif.spec.tsnmapuv`, 86,209). `WTS_CLUMP_CENSUS=1` lists them.
pub fn is_leaf_effect(effect: &str) -> bool {
    effect.contains("leaves") || effect.contains("billboard")
}

/// Spreads the squeezed clumps of one piece into two crossed cards each.
/// A piece with no second texture coordinate set is left alone.
pub fn expand(p: &mut Piece) -> usize {
    let n = p.positions.len();
    if p.uv1.len() != n || n == 0 {
        return 0;
    }
    let corner = |i: u32| p.uv1[i as usize][0].abs() > MIN_OFFSET || p.uv1[i as usize][1].abs() > MIN_OFFSET;
    let level = |a: u32, b: u32| {
        let (a, b) = (p.positions[a as usize], p.positions[b as usize]);
        (a[0] - b[0]).hypot(a[2] - b[2])
    };
    let across = |a: u32, b: u32| (p.uv1[a as usize][0] - p.uv1[b as usize][0]).abs();
    let mut kept = Vec::with_capacity(p.indices.len());
    let mut clumps = Vec::new();
    for t in p.indices.chunks_exact(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        let squeezed = level(a, b).max(level(b, c)).max(level(c, a)) < SQUEEZED;
        let wide = across(a, b).max(across(b, c)).max(across(c, a)) > MIN_OFFSET;
        if squeezed && wide && (corner(a) || corner(b) || corner(c)) {
            clumps.push([a, b, c]);
        } else {
            kept.extend_from_slice(t);
        }
    }
    if clumps.is_empty() {
        return 0;
    }
    // One new corner per (stored corner, card): corners shared by the two
    // triangles of a quad stay shared.
    let mut made: HashMap<(u32, u8), u32> = HashMap::new();
    for card in 0..2u8 {
        for t in &clumps {
            let at = p.positions[t[0] as usize];
            // An angle from where the clump sits: the same model always cooks the same.
            let h = ((at[0] * 64.0) as i32 as u32).wrapping_mul(0x9e37_79b1) ^ ((at[2] * 64.0) as i32 as u32).wrapping_mul(0x85eb_ca6b) ^ ((at[1] * 64.0) as i32 as u32).wrapping_mul(0xc2b2_ae35);
            let turn = (h.wrapping_mul(0x27d4_eb2f) >> 16) as f32 / 65536.0 * std::f32::consts::PI;
            let (sin, cos) = (turn + f32::from(card) * std::f32::consts::FRAC_PI_2).sin_cos();
            for &i in t {
                let id = *made.entry((i, card)).or_insert_with(|| {
                    let (q, o) = (p.positions[i as usize], p.uv1[i as usize]);
                    p.positions.push([q[0] + cos * o[0], q[1] + o[1], q[2] + sin * o[0]]);
                    let copy = |v: &mut Vec<[f32; 2]>| {
                        if v.len() >= n {
                            v.push(v[i as usize]);
                        }
                    };
                    if p.normals.len() >= n {
                        p.normals.push(p.normals[i as usize]);
                    }
                    copy(&mut p.uvs);
                    copy(&mut p.uv1);
                    copy(&mut p.uv2);
                    copy(&mut p.uv_nmap);
                    for v in [&mut p.colors, &mut p.bone_index, &mut p.bone_weight] {
                        if v.len() >= n {
                            v.push(v[i as usize]);
                        }
                    }
                    p.positions.len() as u32 - 1
                });
                kept.push(id);
            }
        }
    }
    p.indices = kept;
    clumps.len()
}


/// Prints what [`expand`] sees in each piece of `model` (`WTS_PROBE_CLUMPS=<part of the path>`).
pub fn describe(pmd: &str, model: &Model) {
    for (pi, p) in model.pieces.iter().enumerate() {
        let n = p.positions.len();
        if p.uv1.len() != n {
            eprintln!("clumps {pmd} piece {pi}: no second texture coordinates");
            continue;
        }
        let level = |a: u32, b: u32| {
            let (a, b) = (p.positions[a as usize], p.positions[b as usize]);
            (a[0] - b[0]).hypot(a[2] - b[2])
        };
        let (mut squeezed, mut shown) = (0, 0);
        for t in p.indices.chunks_exact(3) {
            let size = level(t[0], t[1]).max(level(t[1], t[2])).max(level(t[2], t[0]));
            let tall = t.iter().map(|&i| p.positions[i as usize][1]).fold(f32::MIN, f32::max) - t.iter().map(|&i| p.positions[i as usize][1]).fold(f32::MAX, f32::min);
            if size < SQUEEZED {
                squeezed += 1;
            }
            if shown < 24 && (size < SQUEEZED || shown < 8) {
                shown += 1;
                let c = |i: u32| format!("p {:.2?} uv0 {:.2?} uv1 {:.2?} uv2 {:.2?} col {:?}", p.positions[i as usize], p.uvs.get(i as usize), p.uv1[i as usize], p.uv2.get(i as usize), p.colors.get(i as usize));
                eprintln!("clumps {pmd} piece {pi} tri level {size:.3} tall {tall:.3}\n   {}\n   {}\n   {}", c(t[0]), c(t[1]), c(t[2]));
            }
        }
        eprintln!("clumps {pmd} piece {pi}: {} triangles, {squeezed} squeezed", p.indices.len() / 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece() -> Piece {
        // One ordinary triangle, then one clump: a quad squeezed onto (1, 2, 3).
        let mut positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let mut uv1 = vec![[0.0, 0.0]; 3];
        for o in [[-2.0, 0.0], [2.0, 0.0], [-2.0, 1.5], [2.0, 1.5]] {
            positions.push([1.0, 2.0, 3.0]);
            uv1.push(o);
        }
        let n = positions.len();
        Piece {
            part: 0,
            material: 0,
            uv_mask: 0,
            positions,
            normals: vec![[0.0, 1.0, 0.0]; n],
            uvs: vec![[0.5, 0.5]; n],
            colors: vec![[1, 2, 3, 4]; n],
            uv1,
            uv2: Vec::new(),
            uv_nmap: Vec::new(),
            bone_index: Vec::new(),
            bone_weight: Vec::new(),
            indices: vec![0, 1, 2, 3, 4, 5, 4, 6, 5],
        }
    }

    #[test]
    fn a_clump_becomes_two_crossed_cards_of_its_stored_size() {
        let mut p = piece();
        assert_eq!(expand(&mut p), 2);
        // The ordinary triangle stays, each clump triangle is drawn twice.
        assert_eq!(p.indices.len(), 3 + 2 * 6);
        assert_eq!(&p.indices[..3], &[0, 1, 2]);
        // Four corners per card, every stream as long as the positions.
        assert_eq!(p.positions.len(), 7 + 8);
        assert_eq!(p.normals.len(), p.positions.len());
        assert_eq!(p.uvs.len(), p.positions.len());
        assert_eq!(p.colors.len(), p.positions.len());
        assert_eq!(p.uv1.len(), p.positions.len());
        assert!(p.uv2.is_empty());
        for card in 0..2 {
            let c: Vec<[f32; 3]> = p.positions[7 + card * 4..][..4].to_vec();
            // 4 m across, 1.5 m tall, centred on the clump.
            let wide = (c[0][0] - c[1][0]).hypot(c[0][2] - c[1][2]);
            assert!((wide - 4.0).abs() < 1e-4, "{wide}");
            assert!((c[2][1] - c[0][1] - 1.5).abs() < 1e-5);
            assert!(((c[0][0] + c[1][0]) / 2.0 - 1.0).abs() < 1e-4 && ((c[0][2] + c[1][2]) / 2.0 - 3.0).abs() < 1e-4);
        }
        // The two cards stand square to each other.
        let d = |a: usize, b: usize| [p.positions[b][0] - p.positions[a][0], p.positions[b][2] - p.positions[a][2]];
        let (u, v) = (d(7, 8), d(11, 12));
        assert!((u[0] * v[0] + u[1] * v[1]).abs() < 1e-3);
    }

    #[test]
    fn a_piece_without_clumps_is_unchanged() {
        let mut p = piece();
        p.indices.truncate(3);
        let before = p.clone();
        assert_eq!(expand(&mut p), 0);
        assert_eq!((&p.positions, &p.indices), (&before.positions, &before.indices));
        // A real quad with a second texture coordinate set is not a clump.
        let mut q = piece();
        q.positions[3] = [0.0, 2.0, 3.0];
        q.positions[4] = [2.0, 2.0, 3.0];
        q.positions[5] = [0.0, 3.5, 3.0];
        q.positions[6] = [2.0, 3.5, 3.0];
        assert_eq!(expand(&mut q), 0);
    }
}
