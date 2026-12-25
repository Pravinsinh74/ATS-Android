//! Counting checks of the GPU bend against the CPU bend (`ots fly --bend-audit`).
//!
//! [`SectorPackage::audit_gpu_bent`] walks every recipe of a package that
//! [`SectorPackage::gpu_bent`] hands to the vertex stage and compares, vertex
//! by vertex, what the vertex stage computes (through [`bend_f32`], the Rust
//! twin of `bend_vertex` in `common.glsl`) with what `BentMesh::expand` builds:
//! positions as each path places them in the world, normals as the fragment
//! stage receives them, the draw sphere and LOD table of each recipe submesh,
//! and whether the spheres the task stage culls with (`bent_bounds`) hold every
//! vertex they stand for. [`replay`] then runs the culling shader's choices
//! (`cull.comp`: LOD by projected error, distance and size cut, frustum) for
//! both paths over a list of camera poses and counts where they part.
//!
//! The twin is 32-bit Rust, not the shader on the GPU: a driver may fuse a
//! multiply and an add, which moves a result by an ulp. Nothing here sees that.

use glam::{DVec3, Vec2, Vec3};
use wts_cook::CookedMesh;
use wts_cook::mesh::oct_encode;

use crate::bent::KIND_CURVE;
use crate::bent_gpu::{GpuCurve, bend_f32};
use crate::sector::{SectorPackage, StoredMesh};

/// Sums over the packages audited.
#[derive(Debug, Default, Clone)]
pub struct BendAudit {
    pub packages: u64,
    /// Recipe submeshes drawn on the GPU (one CPU draw each), and their GPU draws.
    pub groups: u64,
    pub draws: u64,
    pub vertices: u64,
    /// Largest distance between the two paths' world positions of one vertex, metres,
    /// and each path's largest distance from the 64-bit bend.
    pub pos_gpu_cpu: f64,
    pub pos_cpu_true: f64,
    pub pos_gpu_true: f64,
    /// Vertices whose two positions are further apart than 0.1 mm, 1 mm.
    pub pos_over_tenth_mm: u64,
    pub pos_over_mm: u64,
    /// Largest difference between the two normals (length of the difference of the
    /// unit vectors), and vertices over 1/255 (one 8-bit step of a fully lit colour).
    pub normal_worst: f64,
    pub normal_over_step: u64,
    /// Groups whose sphere is not bit for bit the CPU draw's, or whose LOD count,
    /// errors or index counts differ from the expanded submesh.
    pub sphere_differs: u64,
    pub lods_differ: u64,
    /// GPU-bent vertices outside their draw sphere, outside it by more than the 1 mm
    /// the culling shader adds, and the largest distance outside, metres.
    pub outside_sphere: u64,
    pub outside_padded_sphere: u64,
    pub outside_sphere_worst: f64,
    /// Task-stage spheres checked (one per meshlet and group of copies, per LOD),
    /// vertices checked against them, vertices outside, the largest distance outside.
    pub task_spheres: u64,
    pub task_vertices: u64,
    pub task_outside: u64,
    pub task_outside_worst: f64,
    /// Radius of the task-stage sphere over the radius of the tightest sphere around
    /// the same vertices' box, summed (divide by `task_spheres`).
    pub task_radius_ratio: f64,
}

impl BendAudit {
    pub fn add(&mut self, o: &BendAudit) {
        self.packages += o.packages;
        self.groups += o.groups;
        self.draws += o.draws;
        self.vertices += o.vertices;
        self.pos_gpu_cpu = self.pos_gpu_cpu.max(o.pos_gpu_cpu);
        self.pos_cpu_true = self.pos_cpu_true.max(o.pos_cpu_true);
        self.pos_gpu_true = self.pos_gpu_true.max(o.pos_gpu_true);
        self.pos_over_tenth_mm += o.pos_over_tenth_mm;
        self.pos_over_mm += o.pos_over_mm;
        self.normal_worst = self.normal_worst.max(o.normal_worst);
        self.normal_over_step += o.normal_over_step;
        self.sphere_differs += o.sphere_differs;
        self.lods_differ += o.lods_differ;
        self.outside_sphere += o.outside_sphere;
        self.outside_padded_sphere += o.outside_padded_sphere;
        self.outside_sphere_worst = self.outside_sphere_worst.max(o.outside_sphere_worst);
        self.task_spheres += o.task_spheres;
        self.task_vertices += o.task_vertices;
        self.task_outside += o.task_outside;
        self.task_outside_worst = self.task_outside_worst.max(o.task_outside_worst);
        self.task_radius_ratio += o.task_radius_ratio;
    }
}

/// What the culling shader reads of one recipe submesh, on each path.
#[derive(Debug, Clone, Copy)]
pub struct GroupRecord {
    /// The sector origin (chunk offsets are relative to it).
    pub origin: [f64; 3],
    /// CPU path: the instance (anchor from the origin, 32-bit) and the submesh sphere.
    pub cpu_instance: [f32; 3],
    pub cpu_sphere: [f32; 4],
    /// GPU path: the bounds instance (from the origin) and the radius.
    pub gpu_center: [f32; 3],
    pub gpu_radius: f32,
    pub cpu_lods: u32,
    pub cpu_errors: [f32; 4],
    pub gpu_lods: u32,
    pub gpu_errors: [f32; 4],
}

/// `oct_decode` of `common.glsl`.
fn oct_decode(n: u32) -> Vec3 {
    let s = |v: u32| (f32::from(v as u16 as i16) / 32767.0).clamp(-1.0, 1.0);
    let (x, y) = (s(n & 0xffff), s(n >> 16));
    let mut v = Vec3::new(x, y, 1.0 - x.abs() - y.abs());
    if v.z < 0.0 {
        let (sx, sy) = (if v.x >= 0.0 { 1.0 } else { -1.0 }, if v.y >= 0.0 { 1.0 } else { -1.0 });
        (v.x, v.y) = ((1.0 - y.abs()) * sx, (1.0 - x.abs()) * sy);
    }
    v.normalize()
}

/// `bent_bounds` of `common.glsl`: the sphere (relative to the mesh centre) the
/// task stage gives copies `k0..=k1` of a straight meshlet with bounds `sphere`.
fn bent_bounds(c: &GpuCurve, k0: u32, k1: u32, sphere: [f32; 4]) -> (Vec3, f32) {
    let (q0, d, m0, m1) = (Vec3::from(c.q0), Vec3::from(c.d), Vec3::from(c.m0), Vec3::from(c.m1));
    let copies = c.copies as f32;
    let (ta, tb) = (k0 as f32 / copies, ((k1 + 1) as f32 / copies).min(1.0));
    let t = 0.5 * (ta + tb);
    let (t2, t3) = (t * t, t * t * t);
    let p = q0 + (3.0 * t2 - 2.0 * t3) * d + (t3 - 2.0 * t2 + t) * m0 + (t3 - t2) * m1;
    let top = m0.length().max(m1.length()).max((3.0 * d - m0 - m1).length());
    let mut e = Vec2::new(sphere[0].abs(), sphere[1].abs()) + sphere[3];
    if c.kind == KIND_CURVE {
        e = e * c.scale.abs() + Vec2::from(c.start_off).abs().max(Vec2::from(c.end_off).abs());
    } else {
        e.x += c.offset.abs();
    }
    (p, 0.5 * (tb - ta) * top * 1.001 + e.length() + 0.01)
}

impl SectorPackage {
    /// Compares the GPU bend of this package with the CPU bend (see the module
    /// text). Bends every vertex several times: a measuring tool, not a load step.
    pub fn audit_gpu_bent(&self) -> (BendAudit, Vec<GroupRecord>) {
        let mut a = BendAudit { packages: 1, ..Default::default() };
        let mut records = Vec::new();
        let gb = self.gpu_bent();
        if gb.draws.is_empty() {
            return (a, records);
        }
        let origin = DVec3::from(self.origin);
        let first_generated = self.models.len() as u32;
        let mut cpu = CookedMesh::default();
        let mut decoded = usize::MAX;
        let (mut g, mut next_draw) = (0usize, 0usize);
        // The same walk as `gpu_bent`: one group per draw of a recipe submesh.
        for d in &self.draws {
            let Some(mi) = d.mesh.checked_sub(first_generated).map(|m| m as usize) else { continue };
            let Some(StoredMesh::Bent(b)) = self.meshes.get(mi) else { continue };
            if !gb.on_gpu[mi] {
                continue;
            }
            let first: usize = b.submeshes[..d.submesh as usize].iter().map(|n| *n as usize).sum();
            let segs = &b.segments[first..first + b.submeshes[d.submesh as usize] as usize];
            if segs.is_empty() {
                continue;
            }
            let group = &gb.groups[g];
            let d0 = next_draw;
            while next_draw < gb.draws.len() && gb.draws[next_draw].group as usize == g {
                next_draw += 1;
            }
            let gdraws = &gb.draws[d0..next_draw];
            g += 1;
            if decoded != mi {
                self.decode_mesh(mi, &mut cpu);
                decoded = mi;
            }
            let sub = cpu.submeshes[d.submesh as usize];
            let inst = self.instances[d.instance as usize];
            let gm = gb.meshes[group.mesh as usize];
            let curves = &gb.curves[gm.first_curve as usize..][..gm.curve_count as usize];
            a.groups += 1;
            a.draws += gdraws.len() as u64;

            // The draw sphere and the LOD table.
            let cpu_at = Vec3::from(inst.local) + Vec3::from(sub.center);
            if group.center.map(f32::to_bits) != cpu_at.to_array().map(f32::to_bits) || group.radius.to_bits() != sub.radius.to_bits() {
                a.sphere_differs += 1;
            }
            let mut same = gdraws.iter().all(|x| x.lod_count == sub.lod_count);
            for l in 0..sub.lod_count as usize {
                same &= gdraws.iter().all(|x| x.lods[l].error.to_bits() == sub.lods[l].error.to_bits());
                same &= gdraws.iter().map(|x| u64::from(x.lods[l].index_count) * u64::from(x.copies)).sum::<u64>() == u64::from(sub.lods[l].index_count);
            }
            a.lods_differ += u64::from(!same);
            let errors = |lods: &[wts_cook::Lod]| [lods[0].error, lods[1].error, lods[2].error, lods[3].error];
            records.push(GroupRecord {
                origin: self.origin,
                cpu_instance: inst.local,
                cpu_sphere: [sub.center[0], sub.center[1], sub.center[2], sub.radius],
                gpu_center: group.center,
                gpu_radius: group.radius,
                cpu_lods: sub.lod_count,
                cpu_errors: errors(&sub.lods),
                gpu_lods: gdraws[0].lod_count,
                gpu_errors: errors(&gdraws[0].lods),
            });

            // Every vertex, both ways, as each path places it in the world.
            let cpu_base = origin + Vec3::from(inst.local).as_dvec3();
            let gpu_base = origin + Vec3::from(gm.center).as_dvec3();
            let sphere_at = origin + Vec3::from(group.center).as_dvec3();
            let mut vi = sub.vertex_base as usize;
            for s in segs {
                let (p, piece, c) = (&b.params[s.params as usize], &self.pieces[s.piece as usize], &curves[s.params as usize]);
                for i in 0..piece.pos.len() {
                    let v = cpu.vertices[vi];
                    vi += 1;
                    let cpu_w = cpu_base + Vec3::from(v.pos).as_dvec3();
                    let truth = p.bend(s.k, piece.pos[i], piece.nrm[i]).0;
                    // The vertex stage reads the straight normal from its 2x16-bit form.
                    let (gp, gn) = bend_f32(c, s.k, piece.pos[i], oct_decode(oct_encode(piece.nrm[i])).to_array());
                    let gpu_w = gpu_base + gp.as_dvec3();
                    let apart = gpu_w.distance(cpu_w);
                    a.pos_gpu_cpu = a.pos_gpu_cpu.max(apart);
                    a.pos_cpu_true = a.pos_cpu_true.max(cpu_w.distance(truth));
                    a.pos_gpu_true = a.pos_gpu_true.max(gpu_w.distance(truth));
                    a.pos_over_tenth_mm += u64::from(apart > 1e-4);
                    a.pos_over_mm += u64::from(apart > 1e-3);
                    let dn = f64::from(gn.normalize_or_zero().distance(oct_decode(v.normal)));
                    a.normal_worst = a.normal_worst.max(dn);
                    a.normal_over_step += u64::from(dn > 1.0 / 255.0);
                    let out = gpu_w.distance(sphere_at) - f64::from(group.radius);
                    if out > 0.0 {
                        a.outside_sphere += 1;
                        a.outside_padded_sphere += u64::from(out > 1e-3);
                        a.outside_sphere_worst = a.outside_sphere_worst.max(out);
                    }
                }
            }
            a.vertices += (vi - sub.vertex_base as usize) as u64;

            // The task stage's spheres: one per meshlet and group of copies, per LOD.
            for gd in gdraws {
                let psub = gb.pieces.submeshes[gd.piece as usize];
                let list = &gb.pieces.meshlet_vertices[gd.first_copy as usize..][..gd.copies as usize];
                let batch = gd.batch.clamp(1, 31) as usize;
                for lod in &gd.lods[..gd.lod_count as usize] {
                    for m in &gb.pieces.meshlets[lod.first_meshlet as usize..][..lod.meshlet_count as usize] {
                        let nv = (m.counts & 0xff) as usize;
                        let straight = |j: usize| gb.pieces.vertices[psub.vertex_base as usize + gb.pieces.meshlet_vertices[m.vertex_offset as usize + j] as usize];
                        let sphere = [m.center[0], m.center[1], m.center[2], m.radius];
                        for run in list.chunks(batch) {
                            let (e0, e1) = (run[0], run[run.len() - 1]);
                            let one = e0 >> 12 == e1 >> 12;
                            // One sphere for the run when it stays on one curve, else one per copy.
                            let spans: Vec<&[u32]> = if one { vec![run] } else { run.chunks(1).collect() };
                            for span in spans {
                                let c = &curves[(span[0] >> 12) as usize];
                                let (at, radius) = bent_bounds(c, span[0] & 0xfff, span[span.len() - 1] & 0xfff, sphere);
                                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                                for e in span {
                                    let c = &curves[(e >> 12) as usize];
                                    for j in 0..nv {
                                        let v = straight(j);
                                        let p = bend_f32(c, e & 0xfff, v.pos, oct_decode(v.normal).to_array()).0;
                                        lo = lo.min(p);
                                        hi = hi.max(p);
                                        let out = f64::from(p.distance(at) - radius);
                                        if out > 0.0 {
                                            a.task_outside += 1;
                                            a.task_outside_worst = a.task_outside_worst.max(out);
                                        }
                                    }
                                }
                                a.task_spheres += 1;
                                a.task_vertices += (nv * span.len()) as u64;
                                a.task_radius_ratio += f64::from(radius / (0.5 * (hi - lo).length()).max(1e-3));
                            }
                        }
                    }
                }
            }
        }
        (a, records)
    }
}

/// The numbers of `cull.comp` that do not depend on the draw.
#[derive(Debug, Clone, Copy)]
pub struct CullParams {
    /// `F.params.x`: pixels per metre at one metre.
    pub proj_scale: f32,
    /// `F.params.y`: the pixel error a LOD may show.
    pub lod_pixels: f32,
    /// `F.view.x`, `F.view.z`: object distance, smallest radius in pixels.
    pub object_m: f32,
    pub min_pixels: f32,
}

/// A camera: eye, and the five frustum planes of `Frame.planes` (camera-relative).
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub eye: [f64; 3],
    pub planes: [[f32; 4]; 5],
}

/// What [`replay`] counted.
#[derive(Debug, Default, Clone, Copy)]
pub struct Replay {
    /// (pose, piece) pairs within reach, and those either path draws.
    pub pairs: u64,
    pub drawn: u64,
    /// Pairs where the paths pick different LODs; where only the CPU path draws the
    /// piece (the GPU path misses it); where only the GPU path draws it.
    pub lod_differs: u64,
    pub missing: u64,
    pub extra: u64,
    /// LOD switches from one pose to the next, CPU path and GPU path, and the
    /// switches one path makes at a step where the other does not.
    pub cpu_switches: u64,
    pub gpu_switches: u64,
    pub switch_differs: u64,
}

/// LOD and visibility of one draw, as `cull.comp` decides them. `c` is the sphere
/// centre relative to the camera; `pad` widens the frustum test only.
fn cull(c: Vec3, r: f32, pad: f32, lods: u32, errors: &[f32; 4], planes: &[[f32; 4]; 5], p: &CullParams) -> (u32, bool) {
    let dist = (c.length() - r).max(0.05);
    let mut lod = 0;
    for l in 1..lods {
        if errors[l as usize] / dist * p.proj_scale < p.lod_pixels {
            lod = l;
        }
    }
    let near_enough = dist < p.object_m && r * p.proj_scale >= p.min_pixels * dist;
    let seen = planes.iter().all(|pl| Vec3::new(pl[0], pl[1], pl[2]).dot(c) + pl[3] >= -(r + pad));
    (lod, near_enough && seen)
}

/// Runs both paths' culling over `poses` in order (a flight): the CPU path adds
/// the chunk offset, the instance and the submesh centre in the shader; the GPU
/// path adds the chunk offset to one stored centre. `records` are not vegetation
/// (roads, fences, rails), so the vegetation scale and distance are left out.
pub fn replay(records: &[GroupRecord], poses: &[Pose], p: &CullParams, gpu_pad: f32) -> Replay {
    let mut out = Replay::default();
    // Last LOD of each piece on each path (u32::MAX: was not in reach).
    let mut last = vec![(u32::MAX, u32::MAX); records.len()];
    // Pieces by 1 km cell, to skip the far ones.
    let mut cells: std::collections::HashMap<(i32, i32), Vec<u32>> = std::collections::HashMap::new();
    for (i, r) in records.iter().enumerate() {
        let at = DVec3::from(r.origin) + Vec3::from(r.gpu_center).as_dvec3();
        cells.entry(((at.x / 1000.0).floor() as i32, (at.z / 1000.0).floor() as i32)).or_default().push(i as u32);
    }
    let reach = (f64::from(p.object_m) / 1000.0).ceil() as i32 + 3;
    for pose in poses {
        let eye = DVec3::from(pose.eye);
        let (cx, cz) = ((eye.x / 1000.0).floor() as i32, (eye.z / 1000.0).floor() as i32);
        for x in cx - reach..=cx + reach {
            for z in cz - reach..=cz + reach {
                let Some(cell) = cells.get(&(x, z)) else { continue };
                for &i in cell {
                    let r = &records[i as usize];
                    let off = (DVec3::from(r.origin) - eye).as_vec3();
                    let cpu_c = (off + Vec3::from(r.cpu_instance)) + Vec3::new(r.cpu_sphere[0], r.cpu_sphere[1], r.cpu_sphere[2]);
                    let gpu_c = off + Vec3::from(r.gpu_center);
                    let (cl, cs) = cull(cpu_c, r.cpu_sphere[3], 0.0, r.cpu_lods, &r.cpu_errors, &pose.planes, p);
                    let (gl, gs) = cull(gpu_c, r.gpu_radius, gpu_pad, r.gpu_lods, &r.gpu_errors, &pose.planes, p);
                    out.pairs += 1;
                    out.drawn += u64::from(cs || gs);
                    out.missing += u64::from(cs && !gs);
                    out.extra += u64::from(gs && !cs);
                    out.lod_differs += u64::from(cl != gl);
                    let was = last[i as usize];
                    if was.0 != u32::MAX {
                        let (a, b) = (was.0 != cl, was.1 != gl);
                        out.cpu_switches += u64::from(a);
                        out.gpu_switches += u64::from(b);
                        out.switch_differs += u64::from(a != b);
                    }
                    last[i as usize] = (cl, gl);
                }
            }
        }
    }
    out
}
