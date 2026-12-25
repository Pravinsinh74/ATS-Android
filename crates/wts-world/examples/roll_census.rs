//! How many curve items and road items have nodes whose up vector is tilted (roll over 1 degree),
//! over the whole map and over the Barstow slice, with the first few positions.
//!
//! roll_census [--game DIR] [--map NAME]

use std::sync::Arc;

use anyhow::{Context, Result};
use wts_formats::map::items::{Curve, ItemData};
use wts_formats::map::kdop::node_position;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::bent::node_roll;
use wts_world::map::{self, MapIndex, SectorName};

fn dpos_len(a: &wts_formats::map::Node, b: &wts_formats::map::Node) -> f64 {
    let (p, q) = (node_position(a), node_position(b));
    ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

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
    let barstow = |p: [f64; 3]| (-110_000.0..-90_000.0).contains(&p[0]) && (10_000.0..20_000.0).contains(&p[2]);
    // [curves all, curves rolled, roads all, roads rolled] for the whole map and for Barstow.
    let mut n = [[0usize; 4]; 2];
    let mut shown = 0;
    let mut shown_roads = 0;
    for item in &loaded.items {
        let (kind, a, b) = match &item.data {
            ItemData::Curve(c) => match &**c {
                Curve::Multi(m) => (0, m.node_uids[0], m.node_uids[1]),
                _ => continue,
            },
            ItemData::Road(r) => (2, r.node0_uid, r.node1_uid),
            _ => continue,
        };
        let (Some(a), Some(b)) = (loaded.node(a), loaded.node(b)) else { continue };
        let rolled = node_roll(a).abs().max(node_roll(b).abs()).to_degrees() > 1.0;
        let at = node_position(a);
        for (row, on) in [(0, true), (1, barstow(at))] {
            if on {
                n[row][kind] += 1;
                n[row][kind + 1] += usize::from(rolled);
            }
        }
        if kind == 2 && barstow(at) && node_roll(a).abs().min(node_roll(b).abs()).to_degrees() > 3.0 && dpos_len(a, b) > 40.0 && shown_roads < 12 {
            shown_roads += 1;
            println!("road at ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1}) roll {:.1} -> {:.1} deg", at[0], at[1], at[2], node_position(b)[0], node_position(b)[1], node_position(b)[2], node_roll(a).to_degrees(), node_roll(b).to_degrees());
        }
        if rolled && kind == 0 && barstow(at) && shown < 12 {
            shown += 1;
            println!("curve at ({:.0}, {:.0}, {:.0}) roll {:.1} -> {:.1} deg, {} subcurves", at[0], at[1], at[2], node_roll(a).to_degrees(), node_roll(b).to_degrees(), match &item.data { ItemData::Curve(c) => match &**c { Curve::Multi(m) => m.subcurves.len(), _ => 0 }, _ => 0 });
        }
    }
    for (row, label) in ["whole map", "Barstow slice"].iter().enumerate() {
        println!("{label}: curve items {} with roll {}; road items {} with roll {}", n[row][0], n[row][1], n[row][2], n[row][3]);
    }
    Ok(())
}
