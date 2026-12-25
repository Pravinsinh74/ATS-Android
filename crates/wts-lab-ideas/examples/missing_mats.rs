//! Which material names the sector packages on a route ask for, which of
//! them the cook store holds, and how much each is drawn.
//!
//! ```text
//! missing_mats --cache DIR --out FILE.tsv [--whole-name] [--ro DIR[,DIR]] [--route FILE] [--game DIR] [--cook DIR]
//! ```
//!
//! Writes one row per material name: `in_store`, draws, triangles (level 0),
//! draws by kind (model, curve item, road, other ground), the first model or
//! mesh class that draws it, then the name between `[` and `]` so stray
//! spaces show. Prints the totals. Ends itself after 570 s.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use wts_cook::blob::{MaterialView, MeshView};
use wts_cook::{CookedMesh, Decoder, Store};
use wts_formats::defs::WorldDefs;
use wts_formats::vfs::Vfs;
use wts_jobs::Jobs;
use wts_stream::SectorId;
use wts_world::{MeshClass, SectorBuilder, SectorPackage};

const SECTOR: f64 = 4000.0;
const LOAD_RADIUS: f64 = 5500.0;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

fn sector_distance(id: SectorId, x: f64, z: f64) -> f64 {
    let (x0, z0) = (f64::from(id.x) * SECTOR, f64::from(id.z) * SECTOR);
    let dx = (x0 - x).max(x - (x0 + SECTOR)).max(0.0);
    let dz = (z0 - z).max(z - (z0 + SECTOR)).max(0.0);
    dx.hypot(dz)
}

#[derive(Default, Clone)]
struct Row {
    draws: u64,
    tris: u64,
    /// model, curve item, road, other ground.
    kind: [u64; 4],
    first: String,
}

#[derive(Default)]
struct Totals {
    rows: HashMap<String, Row>,
    model_tris: HashMap<String, Arc<Vec<u64>>>,
}

fn digest(p: &SectorPackage, store: &Store, dec: &mut Decoder, totals: &Mutex<Totals>) {
    let nm = p.models.len();
    let model_tris: Vec<Arc<Vec<u64>>> = p
        .models
        .iter()
        .map(|path| {
            if let Some(t) = totals.lock().unwrap().model_tris.get(path) {
                return t.clone();
            }
            let t: Vec<u64> = store.mesh(path, dec).and_then(MeshView::new).map(|v| v.submeshes().iter().map(|s| u64::from(s.lods[0].index_count / 3)).collect()).unwrap_or_default();
            let t = Arc::new(t);
            totals.lock().unwrap().model_tris.insert(path.clone(), t.clone());
            t
        })
        .collect();
    let mut gen_tris: Vec<Vec<u64>> = vec![Vec::new(); p.mesh_count()];
    let mut m = CookedMesh::default();
    for (g, out) in gen_tris.iter_mut().enumerate() {
        p.decode_mesh(g, &mut m);
        *out = m.submeshes.iter().map(|s| u64::from(s.lods[0].index_count / 3)).collect();
    }
    let mut local: HashMap<u32, Row> = HashMap::new();
    for d in &p.draws {
        let r = local.entry(d.material).or_default();
        r.draws += 1;
        if (d.mesh as usize) < nm {
            r.tris += model_tris[d.mesh as usize].get(d.submesh as usize).copied().unwrap_or(0);
            r.kind[0] += 1;
            if r.first.is_empty() {
                r.first = p.models[d.mesh as usize].clone();
            }
        } else if let Some(g) = p.generated_index(d.mesh) {
            r.tris += gen_tris[g].get(d.submesh as usize).copied().unwrap_or(0);
            let class = p.mesh_classes.get(g).copied().unwrap_or_default();
            let k = match class {
                MeshClass::Item => 1,
                MeshClass::Road => 2,
                _ => 3,
            };
            r.kind[k] += 1;
            if r.first.is_empty() {
                r.first = format!("(generated {class:?})");
            }
        }
    }
    let mut t = totals.lock().unwrap();
    for (i, name) in p.materials.iter().enumerate() {
        let row = t.rows.entry(name.clone()).or_default();
        if let Some(l) = local.get(&(i as u32)) {
            row.draws += l.draws;
            row.tris += l.tris;
            for k in 0..4 {
                row.kind[k] += l.kind[k];
            }
            if row.first.is_empty() {
                row.first = l.first.clone();
            }
        }
    }
}

fn main() -> Result<()> {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(570));
        eprintln!("missing_mats: hard deadline of 570 s reached, stopping");
        std::process::exit(3);
    });
    let t0 = Instant::now();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let cook = PathBuf::from(take(&mut args, "--cook").unwrap_or_else(|| "A:/dev/cache/wts-cook".into()));
    let cache = PathBuf::from(take(&mut args, "--cache").context("--cache DIR is required")?);
    let out_path = take(&mut args, "--out").context("--out FILE is required")?;
    let whole_name = args.iter().any(|a| a == "--whole-name");
    let ro: Vec<PathBuf> = take(&mut args, "--ro").map(|s| s.split(',').map(PathBuf::from).collect()).unwrap_or_default();
    let route_path = take(&mut args, "--route").unwrap_or_else(|| "bench/route-ats-gate.json".into());
    let route: serde_json::Value = serde_json::from_slice(&std::fs::read(&route_path).with_context(|| route_path.clone())?)?;
    let map = route["map"].as_str().unwrap_or("usa").to_string();
    let pts: Vec<[f64; 3]> = route["points"].as_array().context("points")?.iter().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?])).collect();

    wts_trace::init("main");
    let vfs = Arc::new(Vfs::open(game.as_ref()).with_context(|| game.clone())?);
    let defs = Arc::new(WorldDefs::load(&vfs));
    let jobs = Jobs::new(0);
    let builder = SectorBuilder::new(vfs, defs, &cook.join("index.wtsi"), &jobs, &map, &cache)?;
    let store = Arc::new(wts_cook::open(&cook.join("index.wtsi"))?);

    let mut ids: Vec<SectorId> = builder.sectors().filter(|&id| pts.iter().any(|p| sector_distance(id, p[0], p[2]) <= LOAD_RADIUS)).collect();
    ids.sort_by_key(|i| (i.x, i.z));
    let totals = Mutex::new(Totals::default());
    let next = AtomicUsize::new(0);
    let read = AtomicUsize::new(0);
    let built = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                let mut dec = Decoder::new().expect("zstd");
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&id) = ids.get(i) else { break };
                    let key = builder.key(id);
                    let name = builder.cache_path(id).file_name().map(PathBuf::from).unwrap_or_default();
                    let from_ro = ro.iter().find_map(|d| builder.decode(&std::fs::read(d.join(&name)).ok()?, key, Instant::now()));
                    if from_ro.is_none() {
                        built.fetch_add(1, Ordering::Relaxed);
                    }
                    let pkg = match from_ro.map(Ok).unwrap_or_else(|| builder.build(id)) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("sector {} {}: {e:#}", id.x, id.z);
                            continue;
                        }
                    };
                    digest(&pkg, &store, &mut dec, &totals);
                    read.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    let totals = totals.into_inner().unwrap();
    let mut dec = Decoder::new()?;
    // A name is a `.mat` path plus, on painted ground, a `#rrggbb` colour.
    // `--whole-name` looks the whole name up, as the lab tools did before
    // 2026-12-05 (that gave the 5,236 of docs/ideas.md).
    let mut rows: Vec<(String, bool, Row)> = Vec::new();
    let mut paths: HashMap<String, bool> = HashMap::new();
    let mut tinted = 0u64;
    for (name, row) in totals.rows {
        let (path, tint) = wts_world::terrain::split_tint(&name);
        tinted += u64::from(tint.is_some());
        let path_in = store.material(path, &mut dec).and_then(MaterialView::new).is_some();
        paths.insert(path.to_string(), path_in);
        let found = if whole_name { store.material(&name, &mut dec).and_then(MaterialView::new).is_some() } else { path_in };
        rows.push((name, found, row));
    }
    rows.sort_by(|a, b| b.2.draws.cmp(&a.2.draws).then_with(|| a.0.cmp(&b.0)));
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out_path).with_context(|| out_path.clone())?);
    writeln!(f, "in_store\tdraws\ttris\tmodel\tcurve\troad\tground\tfirst\tname")?;
    let (mut n_missing, mut d_all, mut d_miss, mut t_all, mut t_miss) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for (name, in_store, r) in &rows {
        writeln!(f, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t[{}]", u8::from(*in_store), r.draws, r.tris, r.kind[0], r.kind[1], r.kind[2], r.kind[3], r.first, name)?;
        d_all += r.draws;
        t_all += r.tris;
        if !in_store {
            n_missing += 1;
            d_miss += r.draws;
            t_miss += r.tris;
        }
    }
    f.flush()?;
    let pct = |a: u64, b: u64| if b > 0 { 100.0 * a as f64 / b as f64 } else { 0.0 };
    println!("{} of {} sectors read ({} built here) in {:.0} s", read.load(Ordering::Relaxed), ids.len(), built.load(Ordering::Relaxed), t0.elapsed().as_secs_f32());
    println!("materials: {}; not in the store: {n_missing}{}", rows.len(), if whole_name { " (whole name looked up)" } else { "" });
    println!("names with a colour suffix: {tinted}; distinct .mat paths: {}; paths not in the store: {}", paths.len(), paths.values().filter(|&&v| !v).count());
    println!("draws: {d_all}; with a material not in the store: {d_miss} ({:.2} %)", pct(d_miss, d_all));
    println!("triangles (level 0): {t_all}; with a material not in the store: {t_miss} ({:.2} %)", pct(t_miss, t_all));
    Ok(())
}
