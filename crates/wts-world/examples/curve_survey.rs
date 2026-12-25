//! Whether the item flag bit 21 of a curve item (fences, rails, walls) means "a straight line
//! between the two nodes".
//!
//! For every two-node curve item whose chord and Hermite arc differ by over 2%: is the length
//! stored in the item the chord, the arc or neither, split by the flag. Also counted: items whose
//! start node lies within 3 degrees of the chord while the end node is over 30 degrees off (a
//! corner at the end node).
//!
//! curve_survey [--game DIR] [--map NAME]

use std::sync::Arc;

use anyhow::{Context, Result};
use glam::DVec3;
use wts_formats::map::items::{Curve, ItemData};
use wts_formats::map::kdop::{node_forward, node_position};
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::bent::CurveRec;
use wts_world::map::{self, MapIndex, SectorName};

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        args.remove(i);
        (i < args.len()).then(|| args.remove(i))
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let name = take("--map").unwrap_or_else(|| "usa".into());
    let vfs = Arc::new(Vfs::open(game.as_ref()).with_context(|| game.clone())?);
    let jobs = Jobs::new(0);
    let index = MapIndex::open(&vfs, &name);
    let all: Vec<&SectorName> = index.sectors.iter().collect();
    let loaded = map::load(&vfs, &jobs, &name, &all)?;
    // Per flag state: items whose stored length is the chord, the Hermite arc, neither; and how many
    // of each have a start node within 3 degrees of the chord and an end node over 30 degrees off.
    let mut rows = [[(0usize, 0usize); 3]; 2];
    let mut extra_nodes = 0usize;
    for item in &loaded.items {
        let ItemData::Curve(c) = &item.data else { continue };
        let Curve::Multi(m) = &**c else { continue };
        let (Some(a), Some(b)) = (loaded.node(m.node_uids[0]), loaded.node(m.node_uids[1])) else { continue };
        if m.node_uids[2] != 0 || m.node_uids[3] != 0 {
            extra_nodes += 1;
        }
        let chord_v = DVec3::from(node_position(b)) - DVec3::from(node_position(a));
        let chord = chord_v.length();
        if chord < 4.0 {
            continue;
        }
        let rec = CurveRec::from_nodes(a, b);
        let mut arc = 0.0;
        let mut prev = rec.at(0.0).0;
        for i in 1..=48 {
            let p = rec.at(f64::from(i) / 48.0).0;
            arc += p.distance(prev);
            prev = p;
        }
        // Only items where the two readings differ enough to tell.
        if arc - chord < 0.02 * chord {
            continue;
        }
        let stored = f64::from(m.length);
        let class = if (stored - chord).abs() < 0.25 * (arc - chord) { 0 } else if (stored - arc).abs() < 0.25 * (arc - chord) { 1 } else { 2 };
        let angle = |n| DVec3::from(node_forward(n)).angle_between(chord_v).to_degrees();
        let cell = &mut rows[usize::from(item.header.flags & (1 << 21) != 0)][class];
        cell.0 += 1;
        if angle(a) < 3.0 && angle(b) > 30.0 {
            cell.1 += 1;
        }
    }
    println!("items with a third or fourth node: {extra_nodes}");
    for (set, r) in rows.iter().enumerate() {
        println!("bit 21 {}: stored length is the chord {} (corners {}), the Hermite arc {} (corners {}), neither {} (corners {})", if set == 1 { "set" } else { "clear" }, r[0].0, r[0].1, r[1].0, r[1].1, r[2].0, r[2].1);
    }
    Ok(())
}
