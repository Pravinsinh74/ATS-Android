//! The ground the truck drives on (`wts_drive::collision`) around a point, as a grid of
//! downward rays: every surface each ray meets from `--top` metres above the point's height
//! down to `--bottom` metres below it, with its height and the normal's y. For finding what
//! throws a truck up (a second surface a metre above the road) without a GPU.
//!
//! ```text
//! ground_scan [--game DIR] [--cook DIR] [--map NAME] [--half M] [--step M] [--top M] [--bottom M] X,Y,Z
//! ```
//!
//! Prints one line per grid cell that has more than one surface or a surface more than
//! `--gap` (default 0.3 m) off the lowest one near the road height `Y`. Ends itself after 300 s.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use wts_drive::collision::{SectorCollision, sector_of};
use wts_formats::defs::WorldDefs;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_world::SectorBuilder;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

fn main() -> Result<()> {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(300));
        std::process::exit(3);
    });
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).context("--game")?;
    let cook = PathBuf::from(take(&mut args, "--cook").context("--cook")?);
    let map = take(&mut args, "--map").unwrap_or_else(|| "usa".into());
    let num = |args: &mut Vec<String>, k: &str, d: f64| take(args, k).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (half, step, top, bottom, gap) = (num(&mut args, "--half", 10.0), num(&mut args, "--step", 1.0), num(&mut args, "--top", 6.0), num(&mut args, "--bottom", 6.0), num(&mut args, "--gap", 0.3));
    let p: Vec<f64> = args.first().context("X,Y,Z")?.split(',').filter_map(|x| x.parse().ok()).collect();
    anyhow::ensure!(p.len() == 3, "X,Y,Z");
    wts_trace::init("main");
    let vfs = Arc::new(Vfs::open(game.as_ref()).with_context(|| game.clone())?);
    let defs = Arc::new(WorldDefs::load(&vfs));
    let jobs = Jobs::new(0);
    let scratch = std::env::temp_dir().join(format!("wts-ground-scan-{}", std::process::id()));
    let builder = SectorBuilder::new(vfs, defs, &cook.join("index.wtsi"), &jobs, &map, &scratch)?;
    let store = wts_cook::open(&cook.join("index.wtsi"))?;
    let mut sectors: Vec<Arc<SectorCollision>> = Vec::new();
    let (lo, hi) = (sector_of(p[0] - half, p[2] - half), sector_of(p[0] + half, p[2] + half));
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            let id = wts_stream::SectorId::new(x, z);
            if builder.sectors().any(|s| s == id) {
                sectors.push(Arc::new(SectorCollision::build(&builder.build_cold(id)?, Some(&store))));
            }
        }
    }
    let mut cells = 0;
    let mut x = -half;
    while x <= half {
        let mut z = -half;
        while z <= half {
            let from = [p[0] + x, p[1] + top, p[2] + z];
            // Walk down: each hit moves the ray start just under it.
            let mut hits: Vec<(f64, f32)> = Vec::new();
            let mut y = from[1];
            while y > p[1] - bottom {
                let best = sectors.iter().filter_map(|s| s.cast([from[0], y, from[2]], [0.0, -1.0, 0.0], (y - (p[1] - bottom)) as f32)).min_by(|a, b| a.distance.total_cmp(&b.distance));
                let Some(h) = best else { break };
                hits.push((y - f64::from(h.distance), h.normal[1]));
                y -= f64::from(h.distance) + 0.01;
            }
            let near = hits.iter().map(|h| h.0).fold(f64::MAX, f64::min);
            if hits.len() > 1 || hits.iter().any(|h| (h.0 - near).abs() > gap) {
                cells += 1;
                let list: Vec<String> = hits.iter().map(|(y, n)| format!("{y:.2}(n{n:.2})")).collect();
                println!("{:.1},{:.1}: {}", p[0] + x, p[2] + z, list.join(" "));
            }
            z += step;
        }
        x += step;
    }
    println!("{cells} cells with more than one surface");
    Ok(())
}
