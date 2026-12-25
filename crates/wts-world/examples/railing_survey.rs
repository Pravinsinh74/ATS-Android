//! How the game's railing building models (`railing_model: true` in
//! `def/world/building_model*.sii`) lay their parts out: which part names they
//! use and whether the parts follow one another along Z or share one place.
//! This is what `items.rs` rests its railing rule on.
//!
//! ```text
//! railing_survey [--game DIR] [--show N]
//! ```

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use wts_formats::defs::WorldDefs;
use wts_formats::model::Model;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        args.remove(i);
        (i < args.len()).then(|| args.remove(i))
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let show: usize = take("--show").and_then(|s| s.parse().ok()).unwrap_or(3);
    let vfs = Arc::new(Vfs::open(game.as_ref()).with_context(|| game.clone())?);
    let defs = WorldDefs::load(&vfs);
    let jobs = Jobs::new(0);
    let mut paths: Vec<(String, bool)> = defs.building_models.values().filter_map(|u| Some((u.get("model_desc")?.to_string(), u.get("railing_model") == Some("true")))).collect();
    paths.sort();
    paths.dedup();
    let rows: Vec<Option<(String, bool, f32)>> = jobs.map(&paths, 4, &|(p, _)| {
        let m = Model::load(&vfs, p).ok()?;
        // Z range of each part.
        let mut ext: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        for piece in &m.pieces {
            let e = ext.entry(piece.part).or_insert((f32::MAX, f32::MIN));
            for v in &piece.positions {
                *e = (e.0.min(v[2]), e.1.max(v[2]));
            }
        }
        let mut names: Vec<String> = ext.keys().map(|&i| wts_formats::token_text(m.part_names[i])).collect();
        names.sort();
        let find = |n: &str| m.part_names.iter().position(|t| wts_formats::token_text(*t) == n).and_then(|i| ext.get(&i)).copied();
        // Apart: `start`, `center` and `end` exist and overlap one another by under a tenth of the shortest.
        let apart = match (find("start"), find("center"), find("end")) {
            (Some(s), Some(c), Some(e)) => {
                let short = [s, c, e].iter().map(|r| r.1 - r.0).fold(f32::MAX, f32::min);
                let over = |a: (f32, f32), b: (f32, f32)| (a.1.min(b.1) - a.0.max(b.0)).max(0.0);
                short > 0.05 && over(s, c) < 0.1 * short && over(c, e) < 0.1 * short && over(s, e) < 0.1 * short
            }
            _ => false,
        };
        // Start first along +Z when its range lies below the centre's.
        let order = match (find("start"), find("end")) {
            (Some(s), Some(e)) => (e.0 + e.1) - (s.0 + s.1),
            _ => 0.0,
        };
        Some((names.join(" "), apart, order))
    });
    let mut by: BTreeMap<(bool, String, bool, i8), Vec<&str>> = BTreeMap::new();
    let mut unread = 0;
    for ((p, railing), row) in paths.iter().zip(&rows) {
        match row {
            Some((names, apart, order)) => by.entry((*railing, names.clone(), *apart, if *order > 0.01 { 1 } else if *order < -0.01 { -1 } else { 0 })).or_default().push(p),
            None => unread += 1,
        }
    }
    println!("{} building models, {unread} not readable", paths.len());
    let count = |f: &dyn Fn(&(bool, String, bool, i8)) -> bool| by.iter().filter(|(k, _)| f(k)).map(|(_, v)| v.len()).sum::<usize>();
    println!("railings: {}; with start, center, end apart on Z: {} (start at the low Z end: {}, at the high end: {})", count(&|k| k.0), count(&|k| k.0 && k.2), count(&|k| k.0 && k.2 && k.3 > 0), count(&|k| k.0 && k.2 && k.3 < 0));
    println!("railing | parts | start, center, end apart on Z | end minus start on Z (sign) | models | examples");
    let mut list: Vec<_> = by.into_iter().collect();
    list.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for ((railing, names, apart, order), v) in list.iter().take(40) {
        println!("{railing} | {names} | {apart} | {order:+} | {} | {}", v.len(), v.iter().take(show).copied().collect::<Vec<_>>().join(" "));
    }
    Ok(())
}
