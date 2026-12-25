//! Where the companies are on the map: every Company item with its city and
//! the map nodes that mark its trailer places.
//!
//! Source for the item's layout: `rw_scsmap::items::triggers::Company` (city
//! token, company token, the item's node, then one node and one flag word per
//! spawn place). What the flag word's bits mean is in the clean-room spec
//! `trailer-parking.md` section 2 (see [`spot`]); before 12-07 the low four bits
//! were read as a prefab descriptor's spawn type, which they are not.
//!
//! Reading the items takes every sector file of the map, so the list is kept
//! as a text file beside the lane graph's cache, named by the same hash of
//! the game's archives.

use std::path::{Path, PathBuf};

use anyhow::Result;
use wts_formats::map::ItemData;
use wts_formats::map::kdop::{node_forward, node_position};
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::map::{self, MapIndex};

/// A company place's flag word (clean-room spec `trailer-parking.md` section 2;
/// on the 2186 ATS yards the low four bits are only 1, 2, 3 and 5: easy, medium
/// and hard unloading places and easy load points). Until 12-07 the low four
/// bits were read as prefab spawn types, which made the easy unloading places
/// pick-up places (they still are, see `offers::leave`) and left only the
/// medium ones to deliver to.
pub mod spot {
    /// Bits 0 and 1: how hard the place is to back into.
    pub const DIFFICULTY: u32 = 0x3;
    pub const EASY: u8 = 1;
    pub const MEDIUM: u8 = 2;
    pub const HARD: u8 = 3;
    /// Bit 2: a load point, where a trailer waits to be picked up; without it the place is an unloading place.
    pub const LOAD: u32 = 0x4;
    /// The length code (bits 4 to 7) that takes a trailer of any length.
    pub const ANY_LENGTH: u8 = 15;
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub position: [f64; 3],
    /// The way the map node faces (x, z), negated, unit length. Pass 1 took this
    /// as the nose direction of a trailer standing in the place, and the pick-up
    /// start still does (a pick-up trailer then points at the yard's exit; at
    /// Barstow the nodes of four of seven pick-up places face straight away from
    /// it). For unloading places the top views show the opposite: a dock's node
    /// sits at the wall and faces out over the lot, so the parking check uses
    /// [`Spot::axis`].
    pub heading: [f64; 2],
    /// The node's raw flag word of the company item.
    pub flags: u32,
}

impl Spot {
    /// The way the node faces: from an unloading place's tail end out over the
    /// lot. A trailer backed in points its nose this way.
    pub fn axis(&self) -> [f64; 2] {
        [-self.heading[0], -self.heading[1]]
    }

    /// [`spot::EASY`], [`spot::MEDIUM`] or [`spot::HARD`]; 0 on no place of the ATS map.
    pub fn difficulty(&self) -> u8 {
        (self.flags & spot::DIFFICULTY) as u8
    }

    /// A load point: a trailer waits here to be picked up.
    pub fn is_load(&self) -> bool {
        self.flags & spot::LOAD != 0
    }

    /// A place a trailer is delivered to.
    pub fn is_unload(&self) -> bool {
        !self.is_load() && self.difficulty() != 0
    }

    /// For listings: "load easy", "unload medium" and so on.
    pub fn name(&self) -> &'static str {
        match (self.is_load(), self.difficulty()) {
            (true, spot::EASY) => "load easy",
            (true, spot::MEDIUM) => "load medium",
            (true, spot::HARD) => "load hard",
            (false, spot::EASY) => "unload easy",
            (false, spot::MEDIUM) => "unload medium",
            (false, spot::HARD) => "unload hard",
            _ => "none",
        }
    }

    /// The longest trailer the place takes, metres (14 plus bits 4 to 7); `None` for any length.
    pub fn length_m(&self) -> Option<f32> {
        let code = ((self.flags >> 4) & 0xF) as u8;
        (code != spot::ANY_LENGTH).then_some(14.0 + f32::from(code))
    }

    /// Bits 16 to 19: the trailer type the place is for; 0 on most places, 1 to 6
    /// on a yard's extra places. Which number is which trailer is not in the spec.
    pub fn group(&self) -> u8 {
        ((self.flags >> 16) & 0xF) as u8
    }
}

#[derive(Clone, Debug)]
pub struct Site {
    pub company: String,
    pub city: String,
    pub position: [f64; 3],
    pub spots: Vec<Spot>,
    /// The yard's gates: the nodes of the company item's prefab where another
    /// map item (a road or a crossing) joins it. A yard's lot is reached
    /// through these; a street that only passes the fence is not a way in.
    pub gates: Vec<[f64; 3]>,
    /// Uid of the company item's prefab (0 when unknown).
    pub prefab: u64,
    /// Uid of the company map item.
    pub uid: u64,
    /// The prefab definition has a `disabled_depot` link (a road-works site, 12.13.1).
    pub timed: bool,
}

impl Site {
    /// The unloading places of one difficulty.
    pub fn unload_of(&self, difficulty: u8) -> impl Iterator<Item = &Spot> {
        self.spots.iter().filter(move |s| s.is_unload() && s.difficulty() == difficulty)
    }
}

fn list_path(nav_cache: &Path, map: &str) -> PathBuf {
    nav_cache.with_extension(format!("{map}.sites5"))
}

/// The list kept from an earlier start, if there is one for this game version and map.
pub fn cached(nav_cache: &Path, map: &str) -> Option<Vec<Site>> {
    let text = std::fs::read_to_string(list_path(nav_cache, map)).ok()?;
    let mut out: Vec<Site> = Vec::new();
    for line in text.lines() {
        let mut p = line.split('\t');
        let num = |p: &mut std::str::Split<'_, char>| -> Option<f64> { p.next()?.parse().ok() };
        match p.next()? {
            "S" => {
                let (company, city) = (p.next()?.to_string(), p.next()?.to_string());
                out.push(Site { company, city, position: [num(&mut p)?, num(&mut p)?, num(&mut p)?], spots: Vec::new(), gates: Vec::new(), prefab: p.next()?.parse().ok()?, uid: p.next()?.parse().ok()?, timed: p.next()? == "1" });
            }
            "G" => {
                let at = [num(&mut p)?, num(&mut p)?, num(&mut p)?];
                out.last_mut()?.gates.push(at);
            }
            "P" => {
                let flags = p.next()?.parse().ok()?;
                let position = [num(&mut p)?, num(&mut p)?, num(&mut p)?];
                out.last_mut()?.spots.push(Spot { position, heading: [num(&mut p)?, num(&mut p)?], flags });
            }
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Reads every company of the map from the game's files (sorted by city, then
/// company) and keeps the list for the next start.
pub fn read(vfs: &Vfs, jobs: &Jobs, map_name: &str, nav_cache: &Path) -> Result<Vec<Site>> {
    let index = MapIndex::open(vfs, map_name);
    let all: Vec<&map::SectorName> = index.sectors.iter().collect();
    let loaded = map::load(vfs, jobs, map_name, &all)?;
    let prefabs: std::collections::HashMap<u64, &ItemData> = loaded.items.iter().filter(|i| matches!(i.data, ItemData::Prefab(_))).map(|i| (i.header.uid, &i.data)).collect();
    // 12.13.1: a timed company stands on a prefab whose definition has a `disabled_depot` link.
    let prefab_defs = wts_formats::defs::definitions(vfs, "/def/world", "prefab");
    let timed_model = |model: u64| prefab_defs.get(&wts_formats::token_text(model)).is_some_and(|u| u.get("disabled_depot").is_some());
    let mut out = Vec::new();
    for item in &loaded.items {
        let ItemData::Company(c) = &item.data else { continue };
        let Some(position) = loaded.node_pos(c.node_uid) else { continue };
        let mut spots = Vec::with_capacity(c.spawn_node_uids.len());
        for (uid, flags) in c.spawn_node_uids.iter().zip(&c.spawn_node_flags) {
            let Some(n) = loaded.node(*uid) else { continue };
            let f = node_forward(n);
            let len = f[0].hypot(f[2]).max(1e-9);
            spots.push(Spot { position: node_position(n), heading: [-f[0] / len, -f[2] / len], flags: *flags });
        }
        let mut timed = false;
        let mut gates = Vec::new();
        if let Some(ItemData::Prefab(p)) = prefabs.get(&c.prefab_uid).copied() {
            timed = timed_model(p.head.model.0);
            for n in p.head.node_uids.iter().filter_map(|u| loaded.node(*u)) {
                let other = if n.forward_item_uid == c.prefab_uid { n.backward_item_uid } else { n.forward_item_uid };
                if other != 0 && other != c.prefab_uid {
                    gates.push(node_position(n));
                }
            }
        }
        out.push(Site { company: c.company.to_string(), city: c.city.to_string(), position, spots, gates, prefab: c.prefab_uid, uid: item.header.uid, timed });
    }
    out.sort_by(|a, b| (&a.city, &a.company).cmp(&(&b.city, &b.company)).then(a.position[0].total_cmp(&b.position[0])));
    let mut text = String::new();
    for s in &out {
        text += &format!("S\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", s.company, s.city, s.position[0], s.position[1], s.position[2], s.prefab, s.uid, u8::from(s.timed));
        for p in &s.spots {
            text += &format!("P\t{}\t{}\t{}\t{}\t{}\t{}\n", p.flags, p.position[0], p.position[1], p.position[2], p.heading[0], p.heading[1]);
        }
        for g in &s.gates {
            text += &format!("G\t{}\t{}\t{}\n", g[0], g[1], g[2]);
        }
    }
    let path = list_path(nav_cache, map_name);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, text) {
        eprintln!("company list not kept ({}): {e}", path.display());
    }
    Ok(out)
}

/// The cached list, or a fresh read.
pub fn load(vfs: &Vfs, jobs: &Jobs, map_name: &str, nav_cache: &Path) -> Result<Vec<Site>> {
    match cached(nav_cache, map_name) {
        Some(list) => Ok(list),
        None => read(vfs, jobs, map_name, nav_cache),
    }
}

#[cfg(test)]
mod flag_tests {
    use super::*;

    fn at(flags: u32) -> Spot {
        Spot { position: [0.0; 3], heading: [0.0, 1.0], flags }
    }

    #[test]
    fn flag_words_of_the_spec() {
        // re_train, Bakersfield: the spec's measured job unloads at 0xf1 (easy) or 0x62 (medium); 0x63 is hard.
        let easy = at(0xf1);
        assert!(easy.is_unload() && easy.difficulty() == spot::EASY && easy.length_m().is_none());
        let medium = at(0x62);
        assert!(medium.is_unload() && medium.difficulty() == spot::MEDIUM && medium.length_m() == Some(20.0));
        assert_eq!(at(0x63).difficulty(), spot::HARD);
        let load = at(0x65);
        assert!(load.is_load() && !load.is_unload() && load.length_m() == Some(20.0));
        assert_eq!(at(0x10000 | 0xf2).group(), 1);
    }
}
