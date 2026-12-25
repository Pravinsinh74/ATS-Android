//! Lists candidate compare spots of a map region: where the tunnels, bridges, fuel stations,
//! company yards, farms and overhead signs are, and the steepest and highest roads. Written to
//! pick the twelve spots of `docs/parity-set.md`.
//!
//! ```text
//! spot_find X0 Z0 X1 Z1 [--map NAME] [--game DIR]      one tab-separated line per hit
//! ```
//!
//! Lines: `kind  x  y  z  name  extra`. Kinds: `model`, `prefab`, `sign` (the definition's file
//! path, to grep for a word), `service`, `fuel`, `company`, `road` (look, length, slope in
//! percent, forward x,z at the first node).
//!
//! Map files (public format): SCS modding wiki "Map format" pages; parsing is `rw_scsmap`'s.

use anyhow::{Context, Result};
use wts_formats::defs::WorldDefs;
use wts_formats::map::ItemData;
use wts_formats::map::kdop::node_position;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::map::{self, MapIndex};

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let name = take(&mut args, "--map").unwrap_or_else(|| "usa".into());
    let b: Vec<f64> = args.iter().map(|a| a.parse::<f64>()).collect::<Result<_, _>>().context("X0 Z0 X1 Z1")?;
    let [x0, z0, x1, z1] = b[..] else { anyhow::bail!("X0 Z0 X1 Z1") };
    let vfs = Vfs::open(game.as_ref()).with_context(|| game.clone())?;
    let jobs = Jobs::new(0);
    let defs = WorldDefs::load(&vfs);
    let index = MapIndex::open(&vfs, &name);
    let sectors = index.sectors_in([x0, z0, x1, z1]);
    let loaded = map::load(&vfs, &jobs, &name, &sectors)?;
    let inside = |p: [f64; 3]| p[0] >= x0 && p[0] <= x1 && p[2] >= z0 && p[2] <= z1;
    let line = |kind: &str, p: [f64; 3], name: &str, extra: &str| println!("{kind}\t{:.1}\t{:.1}\t{:.1}\t{name}\t{extra}", p[0], p[1], p[2]);
    for item in &loaded.items {
        let Some(p) = item.data.node_uids().first().and_then(|u| loaded.node_pos(*u)) else { continue };
        if !inside(p) {
            continue;
        }
        match &item.data {
            ItemData::Model(m) => {
                let t = m.model.to_string();
                let path = defs.model_lods(&t).and_then(|l| l.first().map(|x| x.1.clone())).unwrap_or(t);
                line("model", p, &path, "");
            }
            ItemData::Prefab(pf) => {
                let t = pf.head.model.to_string();
                let path = defs.prefabs.get(&t).and_then(|u| u.get("prefab_desc")).map_or(t.clone(), ToString::to_string);
                line("prefab", p, &path, &t);
            }
            ItemData::Sign(s) => {
                let t = s.model.to_string();
                let path = defs.signs.get(&t).and_then(|u| u.get("model_desc")).map_or(t.clone(), ToString::to_string);
                line("sign", p, &path, &t);
            }
            ItemData::Service(_) => line("service", p, "", ""),
            ItemData::FuelPump(_) => line("fuel", p, "", ""),
            ItemData::Company(c) => line("company", p, &c.company.to_string(), &c.city.to_string()),
            ItemData::Road(r) => {
                let (Some(a), Some(b)) = (loaded.node(r.node0_uid), loaded.node(r.node1_uid)) else { continue };
                let (pa, pb) = (node_position(a), node_position(b));
                let run = (pb[0] - pa[0]).hypot(pb[2] - pa[2]).max(1.0);
                let q = a.rotation;
                let f = glam::DQuat::from_xyzw(q[1].into(), q[2].into(), q[3].into(), q[0].into()).normalize() * glam::DVec3::NEG_Z;
                line("road", pa, &r.road_look.to_string(), &format!("{:.0}\t{:+.1}\t{:.3},{:.3}", run, 100.0 * (pb[1] - pa[1]) / run, f.x, f.z));
            }
            _ => {}
        }
    }
    Ok(())
}
