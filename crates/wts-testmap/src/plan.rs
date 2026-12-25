//! Which parts of the stock map the test map is made of. Places come from `ots census`
//! (`bench/census/ats.csv`) and `wts-testmap survey`.

use crate::{node_pos, sectors, Piece, SECTOR};
use anyhow::{bail, Context, Result};
use rw_scsmap::files::Sector;
use rw_scsmap::items::ItemData;
use std::collections::HashMap;
use wts_formats::vfs::Vfs;

/// What a square is centred on inside its stock sector.
enum Centre {
    /// The road node nearest the middle of all the sector's roads.
    Roads,
    /// The middle of the sector's steepest road.
    Steepest,
    /// The sector's first fuel pump.
    Fuel,
}

fn square(name: &str, what: &str, centre: [f64; 2], size: f64) -> Piece {
    let h = size / 2.0;
    Piece { name: name.into(), what: what.into(), src: [centre[0] - h, centre[1] - h, centre[0] + h, centre[1] + h], dst: None, climb: false }
}

fn in_sector(vfs: &Vfs, map: &str, name: &str, what: &str, sector: [i32; 2], centre: Centre, size: f64) -> Result<Piece> {
    let path = format!("map/{map}/{}.base", crate::sector_stem(sector[0], sector[1]));
    let s = Sector::parse(&vfs.read(&path)?).map_err(|e| anyhow::anyhow!("{path}: {e:?}"))?;
    let pos: HashMap<u64, [f64; 3]> = s.nodes.iter().map(|n| (n.uid, node_pos(n))).collect();
    let roads: Vec<([f64; 3], [f64; 3])> = s
        .items
        .iter()
        .filter_map(|i| match &i.data {
            ItemData::Road(r) => Some((*pos.get(&r.node0_uid)?, *pos.get(&r.node1_uid)?)),
            _ => None,
        })
        .collect();
    let mid = |r: &([f64; 3], [f64; 3])| [(r.0[0] + r.1[0]) / 2.0, (r.0[2] + r.1[2]) / 2.0];
    // Keep the square inside the sector so the piece reads one set of files.
    let lo = [f64::from(sector[0]) * SECTOR + size / 2.0, f64::from(sector[1]) * SECTOR + size / 2.0];
    let hi = [lo[0] + SECTOR - size, lo[1] + SECTOR - size];
    let fits = |c: &[f64; 2]| c[0] >= lo[0] && c[0] <= hi[0] && c[1] >= lo[1] && c[1] <= hi[1];
    let centre = match centre {
        Centre::Roads => {
            let n = roads.len().max(1) as f64;
            let c = roads.iter().map(mid).fold([0.0, 0.0], |a, m| [a[0] + m[0] / n, a[1] + m[1] / n]);
            roads.iter().map(mid).filter(fits).min_by(|a, b| (a[0] - c[0]).hypot(a[1] - c[1]).total_cmp(&(b[0] - c[0]).hypot(b[1] - c[1])))
        }
        Centre::Fuel => s
            .items
            .iter()
            .filter(|i| matches!(i.data, ItemData::FuelPump(_)))
            .filter_map(|i| i.data.node_uids().first().and_then(|u| pos.get(u)).map(|p| [p[0].clamp(lo[0], hi[0]), p[2].clamp(lo[1], hi[1])]))
            .next(),
        Centre::Steepest => {
            let slope = |r: &([f64; 3], [f64; 3])| {
                let run = (r.1[0] - r.0[0]).hypot(r.1[2] - r.0[2]);
                // The longest climb on one road item at a grade a truck road can have (ramps and stairs are steeper).
                if run < 80.0 || (r.1[1] - r.0[1]).abs() / run > 0.12 { 0.0 } else { (r.1[1] - r.0[1]).abs() }
            };
            roads.iter().filter(|r| fits(&mid(r))).max_by(|a, b| slope(a).total_cmp(&slope(b))).map(mid)
        }
    }
    .with_context(|| format!("{path}: no road to centre piece {name} on"))?;
    Ok(square(name, what, centre, size))
}

/// The places to try for each slot of the plan, best first.
pub fn pieces(plan: &str, vfs: &Vfs, map: &str) -> Result<Vec<Vec<Piece>>> {
    let several = |name: &str, what: &str, sectors: &[[i32; 2]], centre: fn() -> Centre, size: f64, climb: bool| -> Vec<Piece> {
        sectors
            .iter()
            .filter_map(|s| in_sector(vfs, map, name, what, *s, centre(), size).ok())
            .map(|p| Piece { climb, ..p })
            .collect()
    };
    let slots = match plan {
        // Step 1: one dense city block, whole sectors, moved to the map origin.
        "block" => vec![vec![Piece {
            name: "la-block".into(),
            what: "dense city: Los Angeles centre, 2x2 sectors".into(),
            src: sectors(-27, 3, -26, 4),
            dst: Some([0.0, 0.0]),
            climb: false,
        }]],
        // Probes for a game-side load fault: one light desert sector at its stock place as cut and
        // written by this tool (`probe-same`), with the stock files put over it (`probe-raw`), and
        // moved to the origin (`probe-moved`).
        "probe-same" | "probe-raw" | "probe-moved" => vec![vec![Piece {
            name: "probe".into(),
            what: "one desert sector, to find what the game will not load".into(),
            src: sectors(-21, -2, -21, -2),
            dst: (plan == "probe-moved").then_some([0.0, 0.0]),
            climb: false,
        }]],
        // The loop map. Squares are small so that one lap takes a few minutes.
        "loop" => vec![
            around("la-city", "dense city block with an interchange: Los Angeles centre", [-103268.0, 17304.0], 1000.0),
            several("desert", "open desert: Nevada", &[[-21, -2], [-24, -2], [-23, -1], [-20, -3]], || Centre::Roads, 700.0, false),
            several(
                "truck-stop",
                "truck stop: a fuel station outside town",
                &[[-19, -7], [-21, -5], [-11, 1], [-5, -10], [-18, 7], [-3, 16], [-15, -1], [-14, 8], [-3, -4], [-18, -11], [-8, -3], [-4, -1]],
                || Centre::Fuel,
                600.0,
                false,
            ),
            around("oakland-signs", "many signs and traffic lights: Oakland centre", [-113111.0, -8335.0], 900.0),
            several("forest", "dense forest: redwoods near Eureka", &[[-30, -7], [-30, -8], [-31, -7], [-30, -6], [-29, -7], [-30, -9]], || Centre::Roads, 700.0, false),
            several(
                "grade",
                "steep grade: a sector high in `wts-testmap survey`",
                &[[-21, -14], [-11, -2], [-26, -3], [-11, -1], [-20, -16], [-25, 5], [-24, -16]],
                || Centre::Steepest,
                900.0,
                true,
            ),
        ],
        other => bail!("unknown plan {other} (known: block, loop, probe-same, probe-raw, probe-moved)"),
    };
    if let Some(i) = slots.iter().position(Vec::is_empty) {
        bail!("plan {plan}: slot {} has no usable place", i + 1);
    }
    Ok(slots)
}

/// Squares at and around a point, growing, for a place where the first square has no road across.
fn around(name: &str, what: &str, centre: [f64; 2], size: f64) -> Vec<Piece> {
    let mut out = Vec::new();
    for grow in [0.0, 200.0, 400.0] {
        for (dx, dz) in [(0.0, 0.0), (250.0, 0.0), (-250.0, 0.0), (0.0, 250.0), (0.0, -250.0)] {
            out.push(square(name, what, [centre[0] + dx, centre[1] + dz], size + grow));
        }
    }
    out
}
