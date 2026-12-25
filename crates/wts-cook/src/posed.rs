//! Standing people, cooked in one pose.
//!
//! The map places people as `Mover` items that name a `mover_model_group` unit
//! (`def/world/mover.group*.sii`): tags a body must carry (`desc_tags[]`, matched against the
//! `group_tags[]` of `mover_desc` units) and tags a clip must carry (`anim_tags[]`, matched
//! against `mover_anim` units). The game plays the clip on the body's skeleton. The world
//! renderer draws rigid models only, so the cook applies the first frame of the clip to the
//! vertices and stores the result as a model of its own, named `<body .pmd>@<clip .pma>`.
//!
//! Source: the unit files themselves, read from the player's install; the `.pma` and bone
//! layouts as cited in `wts_formats::anim` and `wts_formats::model` (ConverterPIX). The
//! matching rule (every tag of the group must be on the body or clip) is our reading of those
//! files, not confirmed against the game.

use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat4, Quat, Vec3};
use wts_formats::anim::Clip;
use wts_formats::defs::units;
use wts_formats::model::Model;
use wts_formats::vfs::Vfs;
use xxhash_rust::xxh3::xxh3_64;

/// Between the body and the clip in a posed model's name.
pub const SEP: char = '@';

/// Part of the stamp of a posed model: raise it when the way a pose is baked changes.
pub const REV: u32 = 5;

/// The body of a model name, and the clip when the name is a posed one.
pub fn split(name: &str) -> (&str, Option<&str>) {
    match name.split_once(SEP) {
        Some((body, clip)) => (body, Some(clip)),
        None => (name, None),
    }
}

fn clean(v: &str) -> String {
    v.trim().trim_matches('"').trim_start_matches('/').to_string()
}

/// A body: its tags, model and variants.
struct Body {
    tags: Vec<String>,
    pmd: String,
    variants: Vec<String>,
}

/// The people definitions of `def/world`.
#[derive(Default)]
pub struct People {
    /// Group name (the token a `Mover` item holds) to (body tags, clip tags).
    groups: HashMap<String, (Vec<String>, Vec<String>)>,
    bodies: Vec<Body>,
    /// Clip tags and file.
    clips: Vec<(Vec<String>, String)>,
}

impl People {
    pub fn load(vfs: &Vfs) -> Self {
        let mut out = Self::default();
        let tags = |u: &wts_formats::sii::Unit, key: &str| -> Vec<String> { u.all(key).map(|t| t.trim().trim_matches('"').to_string()).collect() };
        let (mut files, _) = vfs.list("def/world");
        files.sort();
        for f in files.iter().filter(|f| f.starts_with("mover") && f.ends_with(".sii")) {
            for u in units(vfs, &format!("def/world/{f}")) {
                match u.kind.as_str() {
                    "mover_model_group" => {
                        out.groups.insert(u.short_name().to_string(), (tags(&u, "desc_tags"), tags(&u, "anim_tags")));
                    }
                    "mover_desc" => {
                        if let Some(pmd) = u.get("model_desc").map(clean) {
                            out.bodies.push(Body { tags: tags(&u, "group_tags"), pmd, variants: tags(&u, "variants") });
                        }
                    }
                    "mover_anim" => {
                        if let Some(pma) = u.get("model_anim").map(clean) {
                            out.clips.push((tags(&u, "group_tags"), pma));
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// The clip a body stands in for a group's clip tags: one of the fitting clips, fixed by
    /// the body's name so each body is cooked in one pose per tag set.
    fn clip(&self, body: &Body, clip_tags: &[String]) -> Option<&str> {
        let fit: Vec<&str> = self.clips.iter().filter(|c| clip_tags.iter().all(|t| c.0.contains(t))).map(|c| c.1.as_str()).collect();
        // The clips under `characters/animations/man` are for the old rig: on a new-generation body they
        // bend it into a heap. Use only same-rig clips when there are some.
        let same: Vec<&str> = fit.iter().copied().filter(|c| c.contains("new_generation") == body.pmd.contains("new_generation")).collect();
        let fit = if same.is_empty() { fit } else { same };
        fit.get((xxh3_64(body.pmd.as_bytes()) % fit.len().max(1) as u64) as usize).copied()
    }

    /// The posed model and variant for a person of `group`; `a` and `b` in 0..1 pick the body
    /// and its variant. None when the group is unknown or nothing fits.
    pub fn pick(&self, group: &str, a: f32, b: f32) -> Option<(String, Option<&str>)> {
        let (body_tags, clip_tags) = self.groups.get(group)?;
        let fit: Vec<&Body> = self.bodies.iter().filter(|d| body_tags.iter().all(|t| d.tags.contains(t))).collect();
        let body = fit.get(((a * fit.len() as f32) as usize).min(fit.len().saturating_sub(1)))?;
        let clip = self.clip(body, clip_tags)?;
        let variant = body.variants.get(((b * body.variants.len() as f32) as usize).min(body.variants.len().saturating_sub(1)));
        Some((format!("{}{SEP}{clip}", body.pmd), variant.map(String::as_str)))
    }

    /// Every posed model a group can ask for, for `wts-cook all`.
    pub fn names(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (body_tags, clip_tags) in self.groups.values() {
            for body in self.bodies.iter().filter(|d| body_tags.iter().all(|t| d.tags.contains(t))) {
                if let Some(clip) = self.clip(body, clip_tags) {
                    out.insert(format!("{}{SEP}{clip}", body.pmd));
                }
            }
        }
        out
    }
}

/// Moves the vertices of `model` to the pose of `frame` of `clip` and makes it a rigid model.
/// A model with no skeleton is left as it is.
pub fn pose(model: &mut Model, clip: &Clip, frame: usize) {
    let n = model.bones.len();
    if n == 0 || clip.frames() == 0 {
        return;
    }
    let frame = frame.min(clip.frames() - 1);
    // Stored matrices are row-major with the translation in the last column (as `cab_anim` reads them).
    let affine = |m: &[f32; 16]| Affine3A::from_mat4(Mat4::from_cols_array(m).transpose());
    // A bone the clip does not drive keeps its bind pose. Taken from the stored bind matrices (the
    // inverse of the parent's against this bone's), not from the stored local rotation, scale and
    // translation: the accessory bones of the people (hats, glasses) disagree with their own
    // matrices when built that way, and their pieces came out in shards.
    let bind: Vec<Affine3A> = model.bones.iter().map(|b| affine(&b.matrix_inverse).inverse()).collect();
    let mut local: Vec<Affine3A> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| match b.parent {
            Some(p) => bind[p].inverse() * bind[i],
            None => bind[i],
        })
        .collect();
    for (k, &bone) in clip.bones.iter().enumerate() {
        // Face and accessory bones under the head (eyelids, brows, hats) keep their bind pose: their
        // keys carry blink and expression poses that tear the hat pieces off the head.
        let mut up = model.bones.get(bone as usize).and_then(|b| b.parent);
        let mut under_head = false;
        for _ in 0..64 {
            let Some(a) = up else { break };
            if model.bones[a].name == "ahead" { under_head = true; break; }
            up = model.bones[a].parent;
        }
        if under_head { continue; }
        let key = clip.keys[frame * clip.bones.len() + k];
        if let Some(l) = local.get_mut(bone as usize) {
            *l = Affine3A::from_scale_rotation_translation(Vec3::from_array(key.scale), Quat::from_array(key.rotation).normalize(), Vec3::from_array(key.translation));
        }
    }
    // Parents may come after their children in the file: resolve by walking up.
    let mut world: Vec<Option<Affine3A>> = vec![None; n];
    fn resolve(i: usize, model: &Model, local: &[Affine3A], world: &mut [Option<Affine3A>], depth: usize) -> Affine3A {
        if let Some(w) = world[i] {
            return w;
        }
        let w = match model.bones[i].parent {
            Some(p) if depth < 256 => resolve(p, model, local, world, depth + 1) * local[i],
            _ => local[i],
        };
        world[i] = Some(w);
        w
    }
    let skin: Vec<Affine3A> = (0..n).map(|i| resolve(i, model, &local, &mut world, 0) * affine(&model.bones[i].matrix_inverse)).collect();
    for p in &mut model.pieces {
        if p.bone_index.len() != p.positions.len() || p.bone_weight.len() != p.positions.len() {
            continue;
        }
        for v in 0..p.positions.len() {
            let (at, normal) = (Vec3::from_array(p.positions[v]), p.normals.get(v).copied().map(Vec3::from_array));
            let (mut q, mut m, mut total) = (Vec3::ZERO, Vec3::ZERO, 0.0f32);
            for k in 0..4 {
                let w = f32::from(p.bone_weight[v][k]) / 255.0;
                let Some(s) = skin.get(p.bone_index[v][k] as usize).filter(|_| w > 0.0) else { continue };
                q += s.transform_point3(at) * w;
                if let Some(nm) = normal {
                    m += s.transform_vector3(nm) * w;
                }
                total += w;
            }
            if total > 0.0 {
                p.positions[v] = (q / total).to_array();
                if normal.is_some() {
                    p.normals[v] = m.normalize_or_zero().to_array();
                }
            }
        }
        p.bone_index.clear();
        p.bone_weight.clear();
    }
    model.bones.clear();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for q in model.pieces.iter().flat_map(|p| &p.positions) {
        lo = lo.min(Vec3::from_array(*q));
        hi = hi.max(Vec3::from_array(*q));
    }
    if lo.x <= hi.x {
        (model.min, model.max) = (lo.to_array(), hi.to_array());
    }
}
