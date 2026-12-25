//! Skinned models and `.pma` clips read from the local ATS install at test
//! time (`WTS_GAME`, else the default Steam path). Nothing is kept from it.
//! Without an install each test says so and passes.

use std::path::PathBuf;

use wts_formats::anim::Clip;
use wts_formats::model::Model;
use wts_formats::vfs::Vfs;

const DIR: &str = "vehicle/truck/kenworth_w900/interior/anim";

fn ats() -> Option<Vfs> {
    let game = std::env::var_os("WTS_GAME").map_or_else(|| PathBuf::from("F:/Steam/steamapps/common/American Truck Simulator"), PathBuf::from);
    let vfs = Vfs::open(&game).ok().filter(|v| v.contains(&format!("{DIR}/anim.pmd")));
    if vfs.is_none() {
        eprintln!("no ATS install with the W900 at {}: test skipped", game.display());
    }
    vfs
}

type M = [f32; 16];

fn mul(a: &M, b: &M) -> M {
    let mut o = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            o[r * 4 + c] = (0..4).map(|k| a[r * 4 + k] * b[k * 4 + c]).sum();
        }
    }
    o
}

/// Rotation, translation and scale as a matrix stored row by row, translation in the last
/// column (the layout found in the files).
fn trs(q: [f32; 4], t: [f32; 3], s: [f32; 3]) -> M {
    let [x, y, z, w] = q;
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut o = [0.0; 16];
    for i in 0..3 {
        for j in 0..3 {
            o[i * 4 + j] = r[i][j] * s[j];
        }
        o[i * 4 + 3] = t[i];
    }
    o[15] = 1.0;
    o
}

fn far(a: &M, b: &M) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

const ID: M = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The W900's animated interior: the skeleton is consistent with itself and
/// every skinned vertex names real bones with weights that sum to 255.
#[test]
fn skeleton_and_skin_are_consistent() {
    let Some(vfs) = ats() else { return };
    let m = Model::load(&vfs, &format!("{DIR}/anim.pmd")).unwrap();
    assert!(m.bones.len() > 20, "{} bones", m.bones.len());
    let mut world: Vec<M> = Vec::new();
    for (i, b) in m.bones.iter().enumerate() {
        assert!(far(&mul(&b.matrix, &b.matrix_inverse), &ID) < 2e-3, "bone {} ({}): matrix times its inverse is not identity", i, b.name);
        assert!(b.parent.is_none_or(|p| p < i), "bone {i}: parent comes later");
        // The bind matrix is the parent-relative pose chained up from the root.
        let local = trs(b.rotation, b.translation, b.scale.map(|s| s * b.sign));
        let w = b.parent.map_or(local, |p| mul(&world[p], &local));
        assert!(far(&w, &b.matrix) < 2e-3, "bone {i} ({}): bind matrix is not the chained parent-relative pose (off by {})", b.name, far(&w, &b.matrix));
        world.push(w);
    }
    let (mut verts, mut skinned, mut single) = (0, 0, 0);
    for p in &m.pieces {
        verts += p.positions.len();
        assert!(p.bone_index.is_empty() || p.bone_index.len() == p.positions.len());
        for (ix, w) in p.bone_index.iter().zip(&p.bone_weight) {
            skinned += 1;
            assert_eq!(w.iter().map(|&x| u32::from(x)).sum::<u32>(), 255, "weights {w:?}");
            assert!(ix.iter().zip(w).all(|(&i, &w)| w == 0 || (i as usize) < m.bones.len()), "bone index {ix:?} of {}", m.bones.len());
            single += usize::from(w.contains(&255));
        }
    }
    println!("{} bones, {} pieces, {verts} vertices, {skinned} skinned, {single} on one bone", m.bones.len(), m.pieces.len());
    assert_eq!(verts, skinned, "every vertex of the animated model is skinned");
}

/// Every clip of the W900 interior parses, names bones of the skeleton, has
/// frame lengths that add up to its length, and writes back to the same bytes.
#[test]
fn clips_parse_and_round_trip() {
    let Some(vfs) = ats() else { return };
    let m = Model::load(&vfs, &format!("{DIR}/anim.pmd")).unwrap();
    let (files, _) = vfs.list(DIR);
    let (mut n, mut same) = (0, 0);
    for f in files.iter().filter(|f| f.ends_with(".pma")) {
        let bytes = vfs.read(&format!("{DIR}/{f}")).unwrap();
        let c = Clip::parse(&bytes).unwrap_or_else(|e| panic!("{f}: {e:#}"));
        n += 1;
        assert!(c.frames() >= 1 && !c.bones.is_empty(), "{f}: empty");
        assert!(c.bones.iter().all(|&b| (b as usize) < m.bones.len()), "{f}: bone list {:?}", c.bones);
        // One length per frame; the clip's length leaves the last frame out.
        let total: f32 = c.times.iter().sum();
        assert!(c.times.iter().all(|&t| t > 0.0) && (total - c.times[0] - c.length).abs() < 1e-3, "{f}: frame lengths sum to {total}, clip length {}", c.length);
        for k in &c.keys {
            let q: f32 = k.rotation.iter().map(|v| v * v).sum();
            assert!((q - 1.0).abs() < 1e-2, "{f}: rotation {:?} is not a unit quaternion", k.rotation);
        }
        same += usize::from(c.to_bytes() == bytes);
        if std::env::var_os("WTS_TEST_PRINT").is_some() {
            let names: Vec<&str> = c.bones.iter().map(|&b| m.bones[b as usize].name.as_str()).collect();
            println!("{f}: v{} flags {} {} frames {:.3} s bones {names:?} same {}", c.version, c.flags, c.frames(), c.length, c.to_bytes() == bytes);
        }
    }
    println!("{n} clips, {same} written back byte for byte");
    assert!(n >= 40, "{n} clips");
    assert_eq!(same, n, "round trip");
}
