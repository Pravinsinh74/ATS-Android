//! Map sectors: which exist, and loading the ones around a spot in parallel.
//!
//! A sector is `map/<map>/sec<x><z>.base` (items and nodes), `.aux` (more
//! items), and `.data` (road and prefab payloads). Names carry signed
//! five-digit sector coordinates, e.g. `sec-0012+0003`. Source: the SCS
//! modding wiki "Map format" pages; parsing is `rw_scsmap`'s.

use std::collections::HashMap;

use anyhow::{Context, Result};
use wts_formats::map::files::{DataFile, DataPayload, Sector, data_kinds};
use wts_formats::map::kdop::node_position;
use wts_formats::map::{Item, ItemData, Node};
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;

/// Sector edge in metres.
pub const SECTOR_SIZE: f64 = 4000.0;

#[derive(Debug, Clone)]
pub struct SectorName {
    pub x: i32,
    pub z: i32,
    pub stem: String,
}

pub fn parse_sector_name(file: &str) -> Option<SectorName> {
    let stem = file.strip_suffix(".base")?;
    let s = stem.strip_prefix("sec")?;
    if s.len() != 10 {
        return None;
    }
    Some(SectorName { x: s[0..5].parse().ok()?, z: s[5..10].parse().ok()?, stem: stem.to_string() })
}

/// Every sector of a map.
pub struct MapIndex {
    pub map: String,
    pub sectors: Vec<SectorName>,
}

impl MapIndex {
    pub fn open(vfs: &Vfs, map: &str) -> Self {
        let (files, _) = vfs.list(&format!("map/{map}"));
        let sectors = files.iter().filter_map(|f| parse_sector_name(f)).collect();
        MapIndex { map: map.to_string(), sectors }
    }

    /// Sectors whose square overlaps the ground box `[x0, z0, x1, z1]`.
    pub fn sectors_in(&self, area: [f64; 4]) -> Vec<&SectorName> {
        self.sectors
            .iter()
            .filter(|s| {
                let (x0, z0) = (f64::from(s.x) * SECTOR_SIZE, f64::from(s.z) * SECTOR_SIZE);
                x0 < area[2] && x0 + SECTOR_SIZE > area[0] && z0 < area[3] && z0 + SECTOR_SIZE > area[1]
            })
            .collect()
    }
}

/// Items, nodes and payloads of a set of sectors.
#[derive(Default)]
pub struct Loaded {
    pub items: Vec<Item>,
    pub nodes: HashMap<u64, Node>,
    pub data: HashMap<u64, DataPayload>,
    pub sectors: usize,
}

impl Loaded {
    pub fn node(&self, uid: u64) -> Option<&Node> {
        self.nodes.get(&uid)
    }

    pub fn node_pos(&self, uid: u64) -> Option<[f64; 3]> {
        self.nodes.get(&uid).map(node_position)
    }
}

pub(crate) struct One {
    pub(crate) items: Vec<Item>,
    pub(crate) nodes: Vec<Node>,
    pub(crate) data: Vec<(u64, DataPayload)>,
}

pub(crate) fn load_one(vfs: &Vfs, map: &str, stem: &str) -> Result<One> {
    wts_trace::span!("load sector");
    let base_path = format!("map/{map}/{stem}.base");
    let base = Sector::parse(&vfs.read(&base_path)?).map_err(|e| anyhow::anyhow!("{base_path}: {e}"))?;
    let kinds = data_kinds(&base);
    let mut one = One { items: Vec::new(), nodes: Vec::new(), data: Vec::new() };
    let data_path = format!("map/{map}/{stem}.data");
    if let Ok(b) = vfs.read(&data_path) {
        match DataFile::parse(&b, &kinds) {
            Ok(d) => one.data = d.entries,
            Err(e) => eprintln!("{data_path}: {e}"),
        }
    }
    let aux_path = format!("map/{map}/{stem}.aux");
    if let Ok(b) = vfs.read(&aux_path) {
        match Sector::parse(&b) {
            Ok(a) => {
                one.items.extend(a.items);
                one.nodes.extend(a.nodes);
            }
            Err(e) => eprintln!("{aux_path}: {e}"),
        }
    }
    one.items.extend(base.items);
    one.nodes.extend(base.nodes);
    flatten_compounds(&mut one);
    Ok(one)
}

/// A compound groups `.aux` items and keeps their nodes inside itself. The world
/// build walks one flat list, so the children and their nodes are moved out
/// (compounds can nest).
fn flatten_compounds(one: &mut One) {
    let mut i = 0;
    while i < one.items.len() {
        if let ItemData::Compound(c) = &mut one.items[i].data {
            let (items, nodes) = (std::mem::take(&mut c.items), std::mem::take(&mut c.nodes));
            one.items.extend(items);
            one.nodes.extend(nodes);
        }
        i += 1;
    }
}

/// Loads the given sectors on the job system, one job per sector.
pub fn load(vfs: &Vfs, jobs: &Jobs, map: &str, sectors: &[&SectorName]) -> Result<Loaded> {
    wts_trace::zone!("map load");
    let stems: Vec<String> = sectors.iter().map(|s| s.stem.clone()).collect();
    let parts = jobs.map(&stems, 1, &|stem| load_one(vfs, map, stem).with_context(|| stem.clone()));
    let mut out = Loaded::default();
    for p in parts {
        let p = p?;
        out.items.extend(p.items);
        out.nodes.extend(p.nodes.into_iter().map(|n| (n.uid, n)));
        out.data.extend(p.data);
        out.sectors += 1;
    }
    // Items a visibility area switches off for a viewer standing at them (see `visibility.rs`).
    let hidden = crate::visibility::hidden(out.items.iter(), &|u| out.nodes.get(&u));
    if !hidden.is_empty() {
        out.items.retain(|i| !hidden.contains(&i.header.uid));
    }
    Ok(out)
}

/// The cities of the loaded sectors: (x, z, state). The state is the `country:` of the city's `def/city/<name>.sui`
/// (`california`); stock reads the nearest city's state to pick variant units (`world-content-2.md` 13.1).
pub fn city_states(vfs: &Vfs, loaded: &Loaded) -> Vec<([f64; 2], String)> {
    let mut state_of: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    for item in &loaded.items {
        let ItemData::City(c) = &item.data else { continue };
        let Some(node) = loaded.node(c.node_uid) else { continue };
        let name = c.city.to_string();
        let state = state_of
            .entry(name.clone())
            .or_insert_with(|| {
                let text = vfs.read(&format!("def/city/{name}.sui")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                text.lines().find_map(|l| l.trim().strip_prefix("country:").map(|v| v.trim().trim_matches('"').to_string())).unwrap_or_default()
            })
            .clone();
        let np = node_position(node);
        out.push(([np[0], np[2]], state));
    }
    out
}

/// The state of the city nearest to `(x, z)` in `cities` (empty without cities).
pub fn nearest_state(cities: &[([f64; 2], String)], x: f64, z: f64) -> &str {
    cities.iter().min_by(|a, b| (a.0[0] - x).hypot(a.0[1] - z).total_cmp(&(b.0[0] - x).hypot(b.0[1] - z))).map_or("", |c| c.1.as_str())
}
