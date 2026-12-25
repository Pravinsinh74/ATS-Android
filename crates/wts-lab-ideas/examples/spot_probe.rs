//! Lists the map items that have a node near a world position, with their
//! flags, tokens and node heights. Written to find why a start spot drops
//! the truck through the map.
//!
//! ```text
//! spot_probe X Z [--radius M] [--map NAME] [--game DIR] [--full]
//! ```
//!
//! Map files (public format): `map/<map>/sec<x><z>.base` and `.aux`, per the
//! SCS modding wiki "Map format" pages; parsing is `rw_scsmap`'s. `--full`
//! prints the whole item in debug form.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rw_scsmap::items::{Item, ItemData};
use rw_scsmap::kdop::node_position;
use rw_scsmap::Sector;
use wts_formats::defs::WorldDefs;
use wts_formats::vfs::Vfs;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

fn walk<'a>(items: &'a [Item], file: &'a str, depth: usize, out: &mut Vec<(&'a Item, &'a str, usize)>) {
    for i in items {
        out.push((i, file, depth));
        if let ItemData::Compound(c) = &i.data {
            walk(&c.items, file, depth + 1, out);
        }
    }
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let map = take(&mut args, "--map").unwrap_or_else(|| "usa".into());
    let radius: f64 = take(&mut args, "--radius").map_or(Ok(30.0), |s| s.parse())?;
    let full = args.iter().any(|a| a == "--full");
    args.retain(|a| a != "--full");
    let x: f64 = args.first().context("X")?.parse()?;
    let z: f64 = args.get(1).context("Z")?.parse()?;
    let vfs = Vfs::open(game.as_ref()).with_context(|| game.clone())?;
    let defs = WorldDefs::load(&vfs);
    let (sx, sz) = ((x / 4000.0).floor() as i32, (z / 4000.0).floor() as i32);
    let mut sectors: Vec<(String, Sector)> = Vec::new();
    for dx in -1..=1 {
        for dz in -1..=1 {
            for ext in ["base", "aux"] {
                let path = format!("map/{map}/sec{:+05}{:+05}.{ext}", sx + dx, sz + dz);
                match vfs.read(&path).ok().map(|b| Sector::parse(&b)) {
                    Some(Ok(s)) => sectors.push((path, s)),
                    Some(Err(e)) => println!("{path}: does not parse: {e}"),
                    None => println!("{path}: not in the archives"),
                }
            }
        }
    }
    let mut nodes: HashMap<u64, (&rw_scsmap::common::Node, &str)> = HashMap::new();
    let mut items: Vec<(&Item, &str, usize)> = Vec::new();
    for (path, s) in &sectors {
        for n in &s.nodes {
            nodes.insert(n.uid, (n, path));
        }
        walk(&s.items, path, 0, &mut items);
        for i in &s.items {
            if let ItemData::Compound(c) = &i.data {
                for n in &c.nodes {
                    nodes.insert(n.uid, (n, path));
                }
            }
        }
    }
    println!("{} files, {} nodes, {} items; items with a node within {radius} m of ({x}, {z}):", sectors.len(), nodes.len(), items.len());
    for (item, file, depth) in items {
        let uids = item.data.node_uids();
        let near = uids.iter().filter_map(|u| nodes.get(u)).map(|(n, _)| node_position(n)).map(|p| (p[0] - x).hypot(p[2] - z)).fold(f64::INFINITY, f64::min);
        if near > radius {
            continue;
        }
        println!("\n{} in {file} (compound depth {depth}), nearest node {near:.2} m\n  header {:?}", item.data.name(), item.header);
        match &item.data {
            ItemData::Road(r) => {
                println!("  road_flags {:#010x} look {} material {} length {:.1} heights r {:?} l {:?}", r.road_flags, r.road_look, r.road_material, r.length, r.right_road_height, r.left_road_height);
                println!("  road look definition: {:?}", defs.road_looks.get(&r.road_look.to_string()));
            }
            ItemData::Prefab(p) => println!("  model {} variant {} parts {:?} origin_index {} nodes {}", p.head.model, p.head.variant, p.head.additional_parts, p.head.origin_index, p.head.node_uids.len()),
            _ => {}
        }
        if full {
            println!("  {:?}", item.data);
        }
        for u in &uids {
            match nodes.get(u) {
                Some((n, f)) => {
                    let p = node_position(n);
                    println!("  node {u:#x} ({:.2}, {:.2}, {:.2}) flags {:#010x} back {:#x} fwd {:#x} [{f}]", p[0], p[1], p[2], n.flags, n.backward_item_uid, n.forward_item_uid);
                }
                None => println!("  node {u:#x} not in the 9 sectors read"),
            }
        }
    }
    Ok(())
}
