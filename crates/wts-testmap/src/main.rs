//! Builds the test map (docs/testmap.md): pieces of the stock map copied out of the player's
//! install into a small local map mod, each moved to a new place, and joined by one loop of
//! road. Nothing it writes belongs in git.
//!
//! wts-testmap build --out DIR [--game DIR] [--src-map usa] [--name otstest] [--plan block|loop]
//! wts-testmap survey [--top N] [--fuel]      stock sectors ranked by metres of road steeper than 5 %
//! wts-testmap where X Z             how one stock sector's items sit in its square
//!
//! File layouts come from `rw-scsmap` (community map-docs wiki, see that crate).

use anyhow::{bail, Context, Result};
use rw_scsmap::files::{data_kinds, DataFile, DataPayload, Desc, LayerFile, Mbd, Sector};
use rw_scsmap::items::{Item, ItemData};
use rw_scsmap::{Header, Node};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use wts_formats::defs::WorldDefs;
use wts_formats::vfs::Vfs;

mod join;
mod plan;
mod survey;

/// Sector edge in metres.
pub const SECTOR: f64 = 4000.0;
const DEFAULT_GAME: &str = "F:/Steam/steamapps/common/American Truck Simulator";
const EXTS: [&str; 3] = ["base", "aux", "snd"];

/// One rectangle of the stock map and where it goes.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Piece {
    pub name: String,
    pub what: String,
    /// Source ground rectangle in metres: x0, z0, x1, z1.
    pub src: [f64; 4],
    /// Where the rectangle's (x0, z0) corner lands, when the plan fixes it. Pieces of a loop
    /// are placed by the joiner instead.
    pub dst: Option<[f64; 2]>,
    /// Prefer a way through that climbs or drops (the grade piece).
    pub climb: bool,
}

pub fn sectors(x0: i32, z0: i32, x1: i32, z1: i32) -> [f64; 4] {
    [f64::from(x0) * SECTOR, f64::from(z0) * SECTOR, f64::from(x1 + 1) * SECTOR, f64::from(z1 + 1) * SECTOR]
}

/// A road end cut open at a piece border.
#[derive(Debug, Clone, Copy)]
pub struct End {
    pub node: u64,
    pub road: u64,
    pub pos: [f64; 3],
    /// Unit ground direction of travel along the road at this end.
    pub dir: [f64; 2],
    /// Hash of the road look's lane layout (lane counts, offset, lane shifts). Two ends with the same
    /// value have lanes that meet when a road joins them.
    pub sig: u64,
}

/// A piece as cut out of the stock map, still at its stock position.
pub struct Cut {
    pub piece: Piece,
    pub items: Vec<(usize, Item)>,
    pub nodes: HashMap<u64, Node>,
    pub data: HashMap<u64, DataPayload>,
    pub layer: HashMap<u64, u8>,
    pub vis_children: HashSet<u64>,
    /// Road ends where a road comes into the piece (its earlier road was cut off).
    pub ins: Vec<End>,
    /// Road ends where a road leaves the piece.
    pub outs: Vec<End>,
    /// Roads with a lane for road vehicles from their first node to their second (not rails or paths).
    pub drivable: HashSet<u64>,
    pub report: PieceReport,
}

#[derive(Default, Clone, serde::Serialize)]
pub struct PieceReport {
    pub name: String,
    pub what: String,
    pub source_map: String,
    pub source_rect_m: [f64; 4],
    pub source_sectors: Vec<String>,
    pub shift_m: [f64; 3],
    pub items_kept: BTreeMap<String, usize>,
    pub items_dropped: BTreeMap<String, usize>,
    pub nodes_kept: usize,
    /// Where the loop comes into and leaves the piece (after the move), if it is on the loop.
    pub loop_in: Option<[f64; 3]>,
    pub loop_out: Option<[f64; 3]>,
}

#[derive(Clone, serde::Serialize)]
pub struct Pose {
    pub name: String,
    pub position: [f64; 3],
    /// Unit vector on the ground (x, z) along the road.
    pub facing: [f64; 2],
}

#[derive(serde::Serialize)]
struct Manifest {
    map: String,
    plan: String,
    pieces: Vec<PieceReport>,
    start: Option<Pose>,
    /// One pose per piece on the loop, for fixed-pose measurements.
    poses: Vec<Pose>,
    loop_length_m: f64,
    connector_roads: usize,
    written_sectors: Vec<String>,
}

/// Everything that goes into the map, in final positions.
#[derive(Default)]
pub struct MapOut {
    pub header: Option<Header>,
    pub desc: Option<Desc>,
    pub items: Vec<(usize, Item)>,
    pub nodes: HashMap<u64, Node>,
    pub data: HashMap<u64, DataPayload>,
    pub layer: HashMap<u64, u8>,
    pub vis_children: HashSet<u64>,
}

pub fn sector_stem(x: i32, z: i32) -> String {
    format!("sec{x:+05}{z:+05}")
}

fn take(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let i = args.iter().position(|a| a == flag)?;
    if i + 1 >= args.len() {
        return None;
    }
    args.remove(i);
    Some(args.remove(i))
}

pub fn node_pos(n: &Node) -> [f64; 3] {
    [n.position[0].to_f64(), n.position[1].to_f64(), n.position[2].to_f64()]
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game: PathBuf =
        take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| DEFAULT_GAME.into()).into();
    let src_map = take(&mut args, "--src-map").unwrap_or_else(|| "usa".into());
    match args.first().map(String::as_str) {
        Some("survey") => {
            let top = take(&mut args, "--top").and_then(|t| t.parse().ok()).unwrap_or(20);
            let by_fuel = args.iter().any(|a| a == "--fuel");
            return survey::survey(&Vfs::open(&game)?, &src_map, top, by_fuel);
        }
        Some("quads") => {
            let f = |i: usize| -> Result<f64> { Ok(args.get(i).context("quads X Z R")?.parse()?) };
            return survey::quads(&Vfs::open(&game)?, &src_map, f(1)?, f(2)?, f(3)?);
        }
        Some("where") => {
            let n = |i: usize| args.get(i).and_then(|a| a.parse::<i32>().ok()).context("where X Z (sector numbers)");
            return survey::where_rule(&Vfs::open(&game)?, &src_map, n(1)?, n(2)?);
        }
        Some("build") => {}
        _ => bail!(
            "usage: wts-testmap build --out DIR [--game DIR] [--src-map usa] [--name otstest] [--plan block|loop]\n       wts-testmap survey [--top N]\n       wts-testmap where X Z"
        ),
    }
    let out: PathBuf = take(&mut args, "--out").context("--out DIR is required")?.into();
    let name = take(&mut args, "--name").unwrap_or_else(|| "otstest".into());
    let plan_name = take(&mut args, "--plan").unwrap_or_else(|| "loop".into());


    let t0 = std::time::Instant::now();
    let vfs = Vfs::open(&game).with_context(|| game.display().to_string())?;
    let pieces = plan::pieces(&plan_name, &vfs, &src_map)?;
    let map_dir = out.join("map").join(&name);
    if map_dir.exists() {
        std::fs::remove_dir_all(&map_dir)?;
    }
    std::fs::create_dir_all(&map_dir)?;

    let defs = WorldDefs::load(&vfs);
    let mut world = MapOut::default();
    // Each slot of the plan lists places to try; a loop takes the first one a road crosses.
    let mut cuts = Vec::new();
    for slot in &pieces {
        let mut taken = None;
        // First choice: a place crossed by a plain two-lane road, the one lane layout every kind of
        // country has, so the lanes of the joining roads meet the lanes at both ends.
        for plain in [true, false] {
            if taken.is_some() || (plain && plan_name != "loop") {
                continue;
            }
            for p in slot {
                let cut = cut_piece(&vfs, &defs, &src_map, p, &mut world)?;
                let ok = plan_name != "loop" || join::through(&cut).iter().any(|w| !plain || (w.0.sig == PLAIN_SIG && w.1.sig == PLAIN_SIG));
                if ok {
                    if !plain && plan_name == "loop" {
                        eprintln!("warning: piece {}: no place has a plain two-lane road across; lanes will not meet at its joins", p.name);
                    }
                    taken = Some(cut);
                    break;
                }
            }
        }
        cuts.push(taken.with_context(|| format!("piece {}: none of its places has a road across", slot[0].name))?);
    }
    let joined = join::place_and_join(cuts, &mut world, plan_name == "loop")?;
    let written = write_map(&world, &map_dir)?;
    if plan_name == "probe-raw" {
        // The stock files of the probe sector, byte for byte, over the ones just written.
        let stem = sector_stem(-21, -2);
        for ext in ["base", "aux", "snd", "data", "desc", "layer"] {
            let from = format!("map/{src_map}/{stem}.{ext}");
            if vfs.contains(&from) {
                std::fs::write(map_dir.join(format!("{stem}.{ext}")), vfs.read(&from)?)?;
            }
        }
    }

    // Root file: the stock one, so every map-wide setting stays what the game expects.
    let mbd_bytes = vfs.read(&format!("map/{src_map}.mbd"))?;
    let mut mbd = Mbd::parse(&mbd_bytes).map_err(|e| anyhow::anyhow!("{src_map}.mbd: {e:?}"))?;
    if let Some(s) = &joined.start {
        mbd.body.start_position = [s.position[0] as f32, s.position[1] as f32, s.position[2] as f32, mbd.body.start_position[3]];
    }
    std::fs::write(out.join("map").join(format!("{name}.mbd")), mbd.to_bytes())?;

    let manifest = Manifest {
        map: name.clone(),
        plan: plan_name,
        pieces: joined.reports,
        start: joined.start,
        poses: joined.poses,
        loop_length_m: joined.loop_length,
        connector_roads: joined.connector_roads,
        written_sectors: written,
    };
    std::fs::write(out.join("testmap.json"), serde_json::to_string_pretty(&manifest)?)?;
    // The same poses as a spots file for `ots parity` and `wts-baseline` (camera and mask as in bench/parity-spots.json).
    let spots = serde_json::json!({
        "map": name, "time": "13 0", "weather": "0", "size": "1920x1080", "radius": 1500,
        "camera": { "back": 9.0, "up": 5.03, "yaw": 2.0, "pitch": 19.9, "fov": 55.0 },
        "mask": [[0.35, 0.22, 0.65, 1.0], [0.862, 0.075, 1.0, 0.375], [0.81, 0.635, 1.0, 0.99], [0.0, 0.825, 0.107, 0.99], [0.40, 0.04, 0.60, 0.15]],
        "spots": manifest.poses.iter().map(|p| serde_json::json!({
            "id": p.name, "name": p.name, "kind": "test map piece", "pos": p.position, "forward": p.facing, "regions": {}
        })).collect::<Vec<_>>(),
    });
    std::fs::write(out.join("spots.json"), serde_json::to_string_pretty(&spots)?)?;

    let kept: usize = manifest.pieces.iter().flat_map(|p| p.items_kept.values()).sum();
    let dropped: usize = manifest.pieces.iter().flat_map(|p| p.items_dropped.values()).sum();
    println!(
        "testmap {name}: {} pieces, {} sectors, {kept} items kept, {dropped} cut off at piece borders, {} connector roads, loop {:.0} m, {:.2} s",
        manifest.pieces.len(),
        manifest.written_sectors.len(),
        manifest.connector_roads,
        manifest.loop_length_m,
        t0.elapsed().as_secs_f64()
    );
    for p in &manifest.poses {
        println!("pose {} {:.2},{:.2},{:.2} facing {:.3},{:.3}", p.name, p.position[0], p.position[1], p.position[2], p.facing[0], p.facing[1]);
    }
    if let Some(s) = &manifest.start {
        println!("start {:.2},{:.2},{:.2},{:.3},{:.3}", s.position[0], s.position[1], s.position[2], s.facing[0], s.facing[1]);
    }
    println!("manifest {}", out.join("testmap.json").display());
    Ok(())
}

/// The prefab a slave item belongs to.
fn owner_prefab(d: &ItemData) -> Option<u64> {
    use ItemData::*;
    match d {
        BusStop(i) => Some(i.prefab_uid),
        Service(i) => Some(i.prefab_uid),
        FuelPump(i) => Some(i.prefab_uid),
        Garage(i) => Some(i.prefab_uid),
        Ferry(i) => Some(i.prefab_uid),
        Company(i) => Some(i.prefab_uid),
        _ => None,
    }
}

pub fn move_node(n: &mut Node, s: [f64; 3]) {
    for (axis, d) in s.iter().enumerate() {
        n.position[axis].0 += (d * 256.0).round() as i32;
    }
}

pub fn move_item(item: &mut Item, s: [f64; 3]) {
    let k = &mut item.header.kdop;
    let d = [s[0], s[1], s[2], (s[0] + s[2]) / 2.0, (s[0] - s[2]) / 2.0];
    for axis in 0..5 {
        k.minimums[axis] = (f64::from(k.minimums[axis]) + d[axis]) as f32;
        k.maximums[axis] = (f64::from(k.maximums[axis]) + d[axis]) as f32;
    }
    if let ItemData::Compound(c) = &mut item.data {
        c.nodes.iter_mut().for_each(|n| move_node(n, s));
        c.items.iter_mut().for_each(|i| move_item(i, s));
    }
}

/// Unit ground direction a node faces. SCS forward is -Z; the rotation is stored scalar first.
pub fn node_dir(n: &Node) -> [f64; 2] {
    let [w, x, y, z] = n.rotation.map(f64::from);
    let f = [-2.0 * (x * z + w * y), -(1.0 - 2.0 * (x * x + y * y))];
    let len = f[0].hypot(f[1]).max(1e-9);
    [f[0] / len, f[1] / len]
}

/// Reads the stock sectors a piece touches and keeps what lies wholly inside its rectangle.
fn cut_piece(vfs: &Vfs, defs: &WorldDefs, map: &str, p: &Piece, world: &mut MapOut) -> Result<Cut> {
    let r = p.src;
    let inside = |q: [f64; 3]| q[0] >= r[0] && q[0] < r[2] && q[2] >= r[1] && q[2] < r[3];
    let (sx0, sz0) = ((r[0] / SECTOR).floor() as i32, (r[1] / SECTOR).floor() as i32);
    let (sx1, sz1) = (((r[2] - 0.01) / SECTOR).floor() as i32, ((r[3] - 0.01) / SECTOR).floor() as i32);

    let mut rep = PieceReport { name: p.name.clone(), what: p.what.clone(), source_map: map.to_string(), source_rect_m: r, ..Default::default() };
    let mut all_items: Vec<(usize, Item)> = Vec::new();
    let mut all_nodes: HashMap<u64, Node> = HashMap::new();
    let mut data: HashMap<u64, DataPayload> = HashMap::new();
    let mut layer: HashMap<u64, u8> = HashMap::new();
    let mut vis_children: HashSet<u64> = HashSet::new();
    let mut seen: HashSet<u64> = HashSet::new();
    for z in sz0..=sz1 {
        for x in sx0..=sx1 {
            let stem = format!("map/{map}/{}", sector_stem(x, z));
            if !vfs.contains(&format!("{stem}.base")) {
                eprintln!("piece {}: stock sector {} does not exist", p.name, sector_stem(x, z));
                continue;
            }
            rep.source_sectors.push(sector_stem(x, z));
            let mut base_kinds = None;
            for (e, ext) in EXTS.iter().enumerate() {
                let path = format!("{stem}.{ext}");
                if !vfs.contains(&path) {
                    continue;
                }
                let s = Sector::parse(&vfs.read(&path)?).map_err(|e| anyhow::anyhow!("{path}: {e:?}"))?;
                if e == 0 {
                    base_kinds = Some(data_kinds(&s));
                }
                world.header.get_or_insert_with(|| s.header.clone());
                vis_children.extend(s.visibility_area_children.iter().copied());
                for n in s.nodes {
                    all_nodes.entry(n.uid).or_insert(n);
                }
                for i in s.items {
                    if seen.insert(i.header.uid) {
                        all_items.push((e, i));
                    }
                }
            }
            if let (Some(kinds), true) = (&base_kinds, vfs.contains(&format!("{stem}.data"))) {
                let d = DataFile::parse(&vfs.read(&format!("{stem}.data"))?, kinds).map_err(|e| anyhow::anyhow!("{stem}.data: {e:?}"))?;
                data.extend(d.entries);
            }
            if vfs.contains(&format!("{stem}.desc")) && world.desc.is_none() {
                world.desc = Some(Desc::parse(&vfs.read(&format!("{stem}.desc"))?).map_err(|e| anyhow::anyhow!("{stem}.desc: {e:?}"))?);
            }
            if vfs.contains(&format!("{stem}.layer")) {
                let l = LayerFile::parse(&vfs.read(&format!("{stem}.layer"))?).map_err(|e| anyhow::anyhow!("{stem}.layer: {e:?}"))?;
                layer.extend(l.entries);
            }
        }
    }
    if all_items.is_empty() {
        bail!("piece {}: nothing found in map {map}", p.name);
    }

    // Items stay when every node they use lies inside the rectangle, and (for slaves) their prefab stays.
    let node_ok = |u: &u64| *u == 0 || all_nodes.get(u).is_some_and(|n| inside(node_pos(n)));
    let mut keep: HashSet<u64> =
        all_items.iter().filter(|(_, i)| i.data.node_uids().iter().all(node_ok)).map(|(_, i)| i.header.uid).collect();
    loop {
        let gone: Vec<u64> = all_items
            .iter()
            .filter(|(_, i)| keep.contains(&i.header.uid) && owner_prefab(&i.data).is_some_and(|o| o != 0 && !keep.contains(&o)))
            .map(|(_, i)| i.header.uid)
            .collect();
        if gone.is_empty() {
            break;
        }
        gone.iter().for_each(|u| {
            keep.remove(u);
        });
    }

    let mut cut = Cut {
        piece: p.clone(),
        items: Vec::new(),
        nodes: HashMap::new(),
        data: HashMap::new(),
        layer: HashMap::new(),
        vis_children: vis_children.into_iter().filter(|u| keep.contains(u)).collect(),
        ins: Vec::new(),
        outs: Vec::new(),
        drivable: HashSet::new(),
        report: PieceReport::default(),
    };
    for (e, mut item) in all_items {
        let uid = item.header.uid;
        if !keep.contains(&uid) {
            *rep.items_dropped.entry(item.data.name().to_string()).or_default() += 1;
            continue;
        }
        *rep.items_kept.entry(item.data.name().to_string()).or_default() += 1;
        match &mut item.data {
            ItemData::Prefab(pf) => {
                pf.head.slave_uids.retain(|u| keep.contains(u));
                if !keep.contains(&pf.head.ferry_link_uid) {
                    pf.head.ferry_link_uid = 0;
                }
            }
            ItemData::FarModel(f) => f.child_uids.retain(|u| keep.contains(u)),
            ItemData::VisibilityArea(v) => v.child_uids.retain(|u| keep.contains(u)),
            ItemData::Road(road)
                if e == 0
                    && defs.road_looks.get(&road.road_look.to_string()).is_some_and(|u| u.all("lanes_right").any(|l| l.starts_with("traffic_lane.road"))) =>
            {
                cut.drivable.insert(uid);
                let sig = lane_sig(defs, &road.road_look.to_string());
                // A road whose neighbour was cut off is an open end the loop can join.
                if let (Some(a), Some(b)) = (all_nodes.get(&road.node0_uid), all_nodes.get(&road.node1_uid)) {
                    let (pa, pb) = (node_pos(a), node_pos(b));
                    let chord = [pb[0] - pa[0], pb[2] - pa[2]];
                    let along = |n: &Node| {
                        let d = node_dir(n);
                        if d[0] * chord[0] + d[1] * chord[1] < 0.0 { [-d[0], -d[1]] } else { d }
                    };
                    if a.backward_item_uid != 0 && !keep.contains(&a.backward_item_uid) && a.forward_item_uid == uid {
                        cut.ins.push(End { node: a.uid, road: uid, pos: pa, dir: along(a), sig });
                    }
                    if b.forward_item_uid != 0 && !keep.contains(&b.forward_item_uid) && b.backward_item_uid == uid {
                        cut.outs.push(End { node: b.uid, road: uid, pos: pb, dir: along(b), sig });
                    }
                }
            }
            _ => {}
        }
        for u in item.data.node_uids() {
            if let Some(n) = all_nodes.get(&u) {
                let mut n = n.clone();
                if n.backward_item_uid != 0 && !keep.contains(&n.backward_item_uid) {
                    n.backward_item_uid = 0;
                }
                if n.forward_item_uid != 0 && !keep.contains(&n.forward_item_uid) {
                    n.forward_item_uid = 0;
                }
                cut.nodes.entry(u).or_insert(n);
            }
        }
        if let Some(d) = data.remove(&uid) {
            cut.data.insert(uid, d);
        }
        if let Some(l) = layer.get(&uid) {
            cut.layer.insert(uid, *l);
        }
        cut.items.push((e, item));
    }
    rep.nodes_kept = cut.nodes.len();
    cut.report = rep;
    Ok(cut)
}

/// Files every item by the middle of its box, as the stock map does (`wts-testmap where`), and
/// writes each sector with the nodes its items use.
fn write_map(world: &MapOut, dir: &Path) -> Result<Vec<String>> {
    let header = world.header.clone().context("no source sector was read")?;
    let mut by_sector: BTreeMap<(i32, i32), [Vec<&Item>; 3]> = BTreeMap::new();
    for (e, item) in &world.items {
        let k = &item.header.kdop;
        let cx = f64::from(k.minimums[0] + k.maximums[0]) / 2.0;
        let cz = f64::from(k.minimums[2] + k.maximums[2]) / 2.0;
        let key = ((cx / SECTOR).floor() as i32, (cz / SECTOR).floor() as i32);
        by_sector.entry(key).or_default()[*e].push(item);
    }
    let mut written = Vec::new();
    for ((x, z), parts) in &by_sector {
        let stem = sector_stem(*x, *z);
        for (e, items) in parts.iter().enumerate() {
            // The game wants a base file for every sector; aux and snd only when they hold something.
            if e != 0 && items.is_empty() {
                continue;
            }
            let mut uids: Vec<u64> = Vec::new();
            let mut have = HashSet::new();
            for i in items {
                for u in i.data.node_uids() {
                    if u != 0 && have.insert(u) {
                        uids.push(u);
                    }
                }
            }
            let own: HashSet<u64> = items.iter().map(|i| i.header.uid).collect();
            let sector = Sector {
                header: header.clone(),
                items: items.iter().map(|i| (*i).clone()).collect(),
                nodes: uids.iter().filter_map(|u| world.nodes.get(u).cloned()).collect(),
                visibility_area_children: world.vis_children.iter().copied().filter(|u| own.contains(u)).collect(),
            };
            std::fs::write(dir.join(format!("{stem}.{}", EXTS[e])), sector.to_bytes())?;
        }
        let entries: Vec<(u64, DataPayload)> =
            parts[0].iter().filter_map(|i| world.data.get(&i.header.uid).map(|d| (i.header.uid, d.clone()))).collect();
        std::fs::write(dir.join(format!("{stem}.data")), DataFile { header: header.clone(), entries }.to_bytes())?;
        let entries: Vec<(u64, u8)> =
            parts.iter().flatten().filter_map(|i| world.layer.get(&i.header.uid).map(|l| (i.header.uid, *l))).collect();
        std::fs::write(dir.join(format!("{stem}.layer")), LayerFile { header: header.clone(), entries }.to_bytes())?;
        if let Some(d) = &world.desc {
            std::fs::write(dir.join(format!("{stem}.desc")), survey::desc_for(d, *x, *z).to_bytes())?;
        }
        written.push(stem);
    }
    Ok(written)
}

/// The lane layout of a plain two-lane road: one lane each way, no centre offset, no lane shifts.
pub const PLAIN_SIG: u64 = 1;

/// Hash of what places a road look's lanes sideways: lanes each way, the centre offset and lane shifts.
fn lane_sig(defs: &WorldDefs, look: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(u) = defs.road_looks.get(look) {
        for key in ["lanes_left", "lanes_right"] {
            u.all(key).count().hash(&mut h);
        }
        for key in ["road_offset", "lane_offsets_left", "lane_offsets_right"] {
            for v in u.all(key) {
                v.hash(&mut h);
            }
            0u8.hash(&mut h);
        }
    }
    let plain = defs.road_looks.get(look).is_some_and(|u| {
        u.all("lanes_left").count() == 1 && u.all("lanes_right").count() == 1 && ["road_offset", "lane_offsets_left", "lane_offsets_right"].iter().all(|k| u.all(k).next().is_none())
    });
    let sig = if plain { PLAIN_SIG } else { h.finish() | 2 };
    if std::env::var_os("WTS_TESTMAP_SIGS").is_some() && let Some(u) = defs.road_looks.get(look) {
        eprintln!("sig {sig:016x} {look} L{} R{} off {:?} shifts {:?} {:?}", u.all("lanes_left").count(), u.all("lanes_right").count(), u.all("road_offset").collect::<Vec<_>>(), u.all("lane_offsets_left").collect::<Vec<_>>(), u.all("lane_offsets_right").collect::<Vec<_>>());
    }
    sig
}
