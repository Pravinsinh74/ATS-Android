//! Visibility areas: map items that list other items and switch them on or
//! off by where the camera is.
//!
//! The item (type `VisibilityArea`, layout from the open map parsers this
//! project reads through `rw-scsmap`) is a rectangle on the ground, a list of
//! child item uids and a flag word. What the flag bits do is not documented;
//! it was worked out on stock ETS2 data (`ots probe vis`, `docs/ets2.md`
//! "Visibility areas"):
//!
//! - bit 1 set (`0x2`): the children are drawn only while the camera is
//!   inside the rectangle. Berlin has a 23 m tree wall listed by an area 770 m
//!   away; the wall stands across a city bridge and its road lanes.
//! - bit 1 clear: the children are hidden while the camera is inside.
//!
//! The engine has no per-camera switching yet, so the build makes one fixed
//! choice per child: the state it has for a viewer standing at the child. A
//! show-inside child is kept when it lies inside its rectangle and dropped
//! when it lies outside; a hide-inside child the other way round. That is
//! exact for whoever drives up to the thing (so for collisions and the road
//! under the wheels) and wrong for backdrop meant to be seen from the
//! rectangle only, which is then missing.

use std::collections::HashSet;

use glam::DVec3;
use wts_formats::map::kdop::node_position;
use wts_formats::map::{Item, ItemData, Node};

use crate::build::dquat;

/// The children are drawn only while the camera is inside the rectangle.
pub const SHOW_INSIDE: u32 = 0x2;

/// Metres a point may lie outside the rectangle and still count as inside.
const SLACK: f64 = 1.0;

/// Whether world point `p` is over the rectangle of an area at `node`.
pub fn inside(node: &Node, half_size: [f32; 2], p: [f64; 3]) -> bool {
    let c = node_position(node);
    let local = dquat(node.rotation).inverse() * DVec3::new(p[0] - c[0], 0.0, p[2] - c[2]);
    local.x.abs() <= f64::from(half_size[0]) + SLACK && local.z.abs() <= f64::from(half_size[1]) + SLACK
}

/// The uids of the items the build leaves out. `items` must hold the areas
/// that list them (an area lies within a few hundred metres of its
/// children, so a sector and its neighbors are enough).
pub fn hidden<'a>(items: impl Iterator<Item = &'a Item> + Clone, node: &dyn Fn(u64) -> Option<&'a Node>) -> HashSet<u64> {
    let mut wanted: HashSet<u64> = HashSet::new();
    for item in items.clone() {
        if let ItemData::VisibilityArea(a) = &item.data {
            wanted.extend(a.child_uids.iter().copied());
        }
    }
    if wanted.is_empty() {
        return wanted;
    }
    // Where each child is: the middle of its nodes.
    let mut place: std::collections::HashMap<u64, [f64; 3]> = std::collections::HashMap::new();
    for item in items.clone().filter(|i| wanted.contains(&i.header.uid)) {
        let ps: Vec<[f64; 3]> = item.data.node_uids().iter().filter_map(|u| node(*u)).map(node_position).collect();
        if !ps.is_empty() {
            let n = ps.len() as f64;
            place.insert(item.header.uid, [0, 1, 2].map(|k| ps.iter().map(|p| p[k]).sum::<f64>() / n));
        }
    }
    let mut out = HashSet::new();
    let mut kept = HashSet::new();
    for item in items {
        let ItemData::VisibilityArea(a) = &item.data else { continue };
        let Some(n) = node(a.node_uid) else { continue };
        let show_inside = item.header.flags & SHOW_INSIDE != 0;
        for u in &a.child_uids {
            let Some(p) = place.get(u) else { continue };
            if inside(n, a.half_size, *p) == show_inside {
                kept.insert(*u);
            } else {
                out.insert(*u);
            }
        }
    }
    // A child of two areas stays when either keeps it.
    out.retain(|u| !kept.contains(u));
    out
}
