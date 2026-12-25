//! The UV set a truck piece's normal map reads (`tsnmapuv`): vertex slot 6, named by the piece's texture-coordinate
//! mask (spec paint-and-lift-axle 8.5). Set 1 is where the shader looks already. A later set (set 3 on the
//! Peterbilt 389 cab paint) is moved into whichever of the two extra sets the paint job's mask does not use:
//! the third (`uv2`), or the second (`uv1`) when the mask is on `alternate_uvset`.

use wts_formats::model::Model;

/// Moves the normal-map set of every piece that keeps it later than set 1. Returns the material slots whose
/// normal map is now on the third set (the shader's `nmap_uv` 2).
pub(super) fn reroute(model: &mut Model, into_uv1: bool) -> Vec<usize> {
    let mut third = Vec::new();
    for p in &mut model.pieces {
        if p.uv_nmap.is_empty() {
            continue;
        }
        let set = std::mem::take(&mut p.uv_nmap);
        if into_uv1 {
            p.uv1 = set;
        } else {
            p.uv2 = set;
            third.push(p.material);
        }
    }
    third
}
