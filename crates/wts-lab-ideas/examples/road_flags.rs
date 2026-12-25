//! Counts the Road items of a map by header flag bit and by what their look
//! is for, to find which bit goes with roads a truck can stand on.
//!
//! ```text
//! road_flags [--map NAME] [--game DIR]
//! ```
//!
//! Map files (public format): `map/<map>/sec<x><z>.base`, per the SCS modding
//! wiki "Map format" pages; parsing is `rw_scsmap`'s. Look classes come from
//! `lanes_left` / `lanes_right` of the road look definitions.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rw_scsmap::items::{Item, ItemData};
use rw_scsmap::Sector;
use wts_formats::defs::WorldDefs;
use wts_formats::vfs::Vfs;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

const CLASSES: [&str; 5] = ["road lane", "road lane, lowpoly", "rail", "no vehicles", "other"];

fn walk(items: &[Item], out: &mut Vec<(u32, u32, String, u64, u64)>) {
    for i in items {
        match &i.data {
            ItemData::Road(r) => out.push((i.header.flags, r.road_flags, r.road_look.to_string(), r.node0_uid, r.node1_uid)),
            ItemData::Compound(c) => walk(&c.items, out),
            _ => {}
        }
    }
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let map = take(&mut args, "--map").unwrap_or_else(|| "usa".into());
    let vfs = Vfs::open(game.as_ref()).with_context(|| game.clone())?;
    let defs = WorldDefs::load(&vfs);
    let class_of = |look: &str| -> usize {
        let Some(u) = defs.road_looks.get(look) else { return 4 };
        let lanes: Vec<&str> = u.attributes.iter().filter(|(k, _)| k == "lanes_left" || k == "lanes_right").map(|(_, v)| v.as_str()).collect();
        let low = u.get("name").is_some_and(|n| n.contains("lowpoly"));
        if lanes.iter().any(|l| l.starts_with("traffic_lane.road")) {
            usize::from(low)
        } else if lanes.iter().any(|l| l.contains("rail")) {
            2
        } else if lanes.iter().any(|l| l.contains("no_vehicles")) {
            3
        } else {
            4
        }
    };
    let (files, _) = vfs.list(&format!("map/{map}"));
    let mut roads = Vec::new();
    for f in files.iter().filter(|f| f.ends_with(".base")) {
        let path = format!("map/{map}/{f}");
        if let Some(Ok(s)) = vfs.read(&path).ok().map(|b| Sector::parse(&b)) {
            walk(&s.items, &mut roads);
        }
    }
    // A node used by one road only and by no other item kind is not known
    // here; "end" below means no other Road shares the node.
    let mut uses: HashMap<u64, u32> = HashMap::new();
    for r in &roads {
        *uses.entry(r.3).or_insert(0) += 1;
        *uses.entry(r.4).or_insert(0) += 1;
    }
    let mut total = [0u64; 5];
    let mut bits = [[0u64; 5]; 64];
    for (h, rf, look, ..) in &roads {
        let c = class_of(look);
        total[c] += 1;
        for b in 0..32 {
            bits[b][c] += u64::from(h >> b & 1);
            bits[32 + b][c] += u64::from(rf >> b & 1);
        }
    }
    println!("{} roads; share of each class with the bit set (classes: {CLASSES:?}, totals {total:?})", roads.len());
    for (b, row) in bits.iter().enumerate() {
        if row.iter().sum::<u64>() == 0 {
            continue;
        }
        let cells: Vec<String> = (0..5).map(|c| format!("{:6.1} %", 100.0 * row[c] as f64 / total[c].max(1) as f64)).collect();
        println!("{} bit {:2}: {}", if b < 32 { "header" } else { "road  " }, b % 32, cells.join("  "));
    }
    Ok(())
}
