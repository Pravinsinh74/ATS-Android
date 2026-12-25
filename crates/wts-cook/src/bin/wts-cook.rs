//! `wts-cook`: the whole-map cooker.
//!
//! ```text
//! wts-cook all    [--game DIR] [--defs DIR ...] [--cache DIR] [--budget-secs N] [--level N] [--mesh-level N] [--texture-max N] [--threads N]
//!                 [--small]       smaller cache, about 3x the cold cook time (zstd 9; meshes index filter + zstd 19)
//!                 [--no-tex-shuffle] plain zstd for block-compressed textures (default: block-field shuffle first)
//!                 [--bc7-plain]   encode textures that are not block-compressed to BC7 (lossy) instead of storing them exactly
//!                 [--rg16-narrow] narrow two-channel 16-bit textures to 8 bits a channel instead of storing them exactly


//! wts-cook stats  [--cache DIR]
//! wts-cook verify [--cache DIR] [--threads N]
//! wts-cook ls     [--game DIR] --path DIR [--path DIR ...]
//! wts-cook check-map [--game DIR] --path MAPNAME   (usa, europe: every sector, definition and prefab descriptor through the readers)
//! wts-cook refs   [--game DIR] --path TEXT [--path TEXT ...]
//! ```
//!
//! `all` cooks every model, material and texture the map definitions name.
//! It exits 0 when everything is in the cache and 2 when it ran out of its
//! time budget (run it again; it carries on). A watchdog ends a run that passes
//! the budget by 30 s with exit code 3 and names the items it was stuck on. `stats` prints what the cache
//! holds. `verify` reads every entry back through the mmap API and checks it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use wts_cook::all::{self, KindStats, Options};
use wts_cook::blob::{MaterialView, MeshView, TextureView};
use wts_cook::store::{self, Decoder, KIND_MATERIAL, KIND_MESH, KIND_TEXTURE, STATUS_OK};
use wts_formats::vfs::Vfs;

const DEFAULT_GAME: &str = "F:/Steam/steamapps/common/American Truck Simulator";

/// Heavy runs sit below interactive work (project rule).
fn below_normal_priority() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn SetPriorityClass(process: *mut core::ffi::c_void, class: u32) -> i32;
        }
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
        // SAFETY: both calls take the pseudo-handle of this process and a constant.
        unsafe {
            SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        }
    }
}

struct Args {
    game: PathBuf,
    opts: Options,
    threads: usize,
    /// Operands of `ls` and `refs`.
    paths: Vec<String>,
    /// Definition folders `all` scans (default `def/world`).
    defs: Vec<String>,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut a = Args {
        game: std::env::var_os("WTS_GAME").map_or_else(|| PathBuf::from(DEFAULT_GAME), PathBuf::from),
        opts: Options::default(),
        threads: 0,
        paths: Vec::new(),
        defs: Vec::new(),
    };
    if let Some(c) = std::env::var_os("WTS_COOK_CACHE") {
        a.opts.cache = PathBuf::from(c);
    }
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().with_context(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--game" => a.game = PathBuf::from(value()?),
            "--cache" => a.opts.cache = PathBuf::from(value()?),
            "--budget-secs" => a.opts.budget = Duration::from_secs(value()?.parse()?),
            "--level" => a.opts.level = value()?.parse()?,
            "--mesh-level" => a.opts.mesh_level = value()?.parse()?,
            "--small" => a.opts = a.opts.clone().small(),
            "--no-tex-shuffle" => a.opts.tex_shuffle = false,
            "--bc7-plain" => a.opts.exact_textures = false,
            "--rg16-narrow" => a.opts.rg16_exact = false,
            "--texture-max" => a.opts.texture_max = value()?.parse()?,
            "--threads" => a.threads = value()?.parse()?,
            "--path" => a.paths.push(value()?.clone()),
            "--defs" => a.defs.push(value()?.trim_matches('/').to_string()),
            other => bail!("unknown option {other}"),
        }
    }
    Ok(a)
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| if e.path().is_dir() { dir_size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum())
        .unwrap_or(0)
}

fn gib(n: u64) -> f64 {
    n as f64 / (1u64 << 30) as f64
}

fn line(name: &str, k: &KindStats) {
    println!(
        "{name:<10} total {:>6}  cooked {:>6}  reused {:>5}  hit {:>6}  missing {:>4}  failed {:>4}  deferred {:>5}  {:>8.3} GiB raw -> {:>8.3} GiB stored  {:>6.1} s",
        k.total,
        k.cooked,
        k.reused,
        k.hit,
        k.missing,
        k.failed,
        k.deferred,
        gib(k.raw_bytes),
        gib(k.stored_bytes),
        k.seconds
    );
}

fn stats(cache: &Path) -> Result<()> {
    let store = store::open(&store::index_path(cache))?;
    let head = store.header();
    let mut by_kind = [(0usize, 0u64, 0u64, 0usize); 4];
    let mut unique = std::collections::HashSet::new();
    for e in store.entries() {
        let k = &mut by_kind[usize::from(e.kind.min(3))];
        if e.status != STATUS_OK {
            k.3 += 1;
            continue;
        }
        k.0 += 1;
        if unique.insert(e.key) {
            k.1 += u64::from(e.raw_len);
            k.2 += u64::from(e.stored_len);
        }
    }
    println!("cache {}: {} entries, {} unique blobs, {} pack(s), complete {}", cache.display(), head.entry_count, unique.len(), head.pack_count, head.complete == 1);
    for (name, kind) in [("meshes", KIND_MESH), ("textures", KIND_TEXTURE), ("materials", KIND_MATERIAL)] {
        let k = by_kind[usize::from(kind)];
        println!("{name:<10} ok {:>6}  failed {:>4}  {:>8.3} GiB raw -> {:>8.3} GiB stored (unique blobs)", k.0, k.3, gib(k.1), gib(k.2));
    }
    let formats = all::texture_formats(&store);
    println!("texture formats ({} kinds; source format, sRGB, cooked format, count):", formats.len());
    for ((src, srgb, cooked), n) in &formats {
        println!("  {src:<6} {:<6} -> {cooked:<5} {n:>6}", if *srgb { "sRGB" } else { "linear" });
    }
    println!("size on disk: {:.3} GiB", gib(dir_size(cache)));
    Ok(())
}

/// Reads every entry back through the mmap API and checks its header.
fn verify(cache: &Path) -> Result<()> {
    let start = Instant::now();
    let store = store::open(&store::index_path(cache))?;
    let results: Vec<(usize, usize, u64)> = store
        .entries()
        .par_iter()
        .map_init(
            || Decoder::new().expect("zstd context"),
            |dec, e| {
                if e.status != STATUS_OK {
                    return (0, 0, 0);
                }
                let ok = match store.blob(e, dec) {
                    Ok(b) => match e.kind {
                        KIND_MESH => MeshView::new(b).is_some_and(|v| v.header.vertices.count as usize == v.vertices().len()),
                        KIND_TEXTURE => TextureView::new(b).is_some_and(|v| v.format().is_some() && !v.mip(0).is_empty()),
                        KIND_MATERIAL => MaterialView::new(b).is_some(),
                        _ => false,
                    },
                    Err(_) => false,
                };
                if !ok {
                    eprintln!("bad entry: {}", store.path(e));
                }
                (usize::from(ok), usize::from(!ok), u64::from(e.raw_len))
            },
        )
        .collect();
    let (ok, bad, bytes) = results.iter().fold((0, 0, 0u64), |a, r| (a.0 + r.0, a.1 + r.1, a.2 + r.2));
    let secs = start.elapsed().as_secs_f64();
    println!("verify: {ok} entries read and checked, {bad} bad, {:.3} GiB decoded in {secs:.2} s ({:.0} MiB/s on all cores)", gib(bytes), bytes as f64 / (1 << 20) as f64 / secs);
    if bad > 0 {
        bail!("{bad} bad entries");
    }
    Ok(())
}

fn run() -> Result<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        bail!("usage: wts-cook all|stats|verify [--game DIR] [--cache DIR] [--budget-secs N] [--level N] [--texture-max N] [--threads N]");
    };
    let a = parse(&args[1..])?;
    if a.threads > 0 {
        rayon::ThreadPoolBuilder::new().num_threads(a.threads).build_global()?;
    }
    below_normal_priority();
    match cmd.as_str() {
        "all" => {
            // Malformed inputs are caught and reported per file, not printed as panics.
            std::panic::set_hook(Box::new(|_| {}));
            let start = Instant::now();
            let vfs = Vfs::open(&a.game)?;
            let opened = start.elapsed().as_secs_f64();
            let cache = a.opts.cache.clone();
            // The world never comes without its sign boards: their atlases, frames and
            // fonts are named only under def/sign and font/sign.
            let mut roots = if a.defs.is_empty() { vec!["def/world".to_string()] } else { a.defs.clone() };
            if roots.iter().any(|r| r == "def/world") {
                roots.extend(all::MAP_ROOTS.iter().map(|r| r.to_string()).filter(|r| !a.defs.contains(r) && r != "def/world"));
            }
            let sum = all::cook_all_roots(&vfs, a.opts, &roots, true)?;
            println!("{} archives mounted, {} not mounted", vfs.archive_names().len(), sum.skipped_archives.len());
            for (name, why) in &sum.skipped_archives {
                println!("  NOT MOUNTED {name}: {why}");
            }
            line("models", &sum.models);
            line("materials", &sum.materials);
            line("textures", &sum.textures);
            println!(
                "cooked {} files, skipped {} missing, failed {}; archives opened in {opened:.2} s, definitions scanned in {:.2} s, whole run {:.2} s",
                sum.cooked(),
                sum.missing.len(),
                sum.failures.len(),
                sum.enumerate_seconds,
                start.elapsed().as_secs_f64()
            );
            println!("report: {}", cache.join("report.txt").display());
            println!("size on disk: {:.3} GiB", gib(dir_size(&cache)));
            if !sum.complete {
                println!("INCOMPLETE: the time budget ran out; run the same command again to carry on");
                return Ok(2);
            }
            Ok(0)
        }
        "stats" => stats(&a.opts.cache).map(|()| 0),
        "verify" => verify(&a.opts.cache).map(|()| 0),
        "check-map" => check_map(&a),
        "ls" => inspect(&a, false).map(|()| 0),
        "refs" => inspect(&a, true).map(|()| 0),
        other => bail!("unknown command {other}"),
    }
}

fn main() {
    wts_trace::init("main");
    match run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("wts-cook: {e:#}");
            std::process::exit(1);
        }
    }
}

/// `ls`: what the archives hold in each folder. `refs`: every line under
/// `def/world` that contains one of the texts (which definition names a
/// path, and how). Both are for sorting a missing list by cause.
fn inspect(a: &Args, refs: bool) -> Result<()> {
    let vfs = Vfs::open(&a.game)?;
    if !refs {
        for dir in &a.paths {
            let (files, dirs) = vfs.list(dir.trim_matches('/'));
            println!("{dir}: {} files, {} folders", files.len(), dirs.len());
            for d in dirs {
                println!("  {d}/");
            }
            for f in files {
                println!("  {f}");
            }
        }
        return Ok(());
    }
    let mut files = Vec::new();
    let mut stack = vec!["def/world".to_string()];
    while let Some(d) = stack.pop() {
        let (f, sub) = vfs.list(&d);
        files.extend(f.into_iter().map(|n| format!("{d}/{n}")));
        stack.extend(sub.into_iter().map(|n| format!("{d}/{n}")));
    }
    files.sort();
    for f in &files {
        let Ok(bytes) = vfs.read(f) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        for (n, l) in text.lines().enumerate() {
            let low = l.to_ascii_lowercase();
            if a.paths.iter().any(|p| low.contains(&p.to_ascii_lowercase())) {
                println!("{f}:{}: {}", n + 1, l.trim());
            }
        }
    }
    Ok(())
}

/// Runs the sector, definition and prefab-descriptor readers over whole maps.
/// Exit code 0 when every file parsed, 4 otherwise.
fn check_map(a: &Args) -> Result<i32> {
    let vfs = Vfs::open(&a.game)?;
    let mut bad = 0;
    for name in &a.paths {
        let start = Instant::now();
        let c = wts_formats::stock::check_map(&vfs, name);
        let s = &c.sectors;
        println!("map {name}: {:.1} s", start.elapsed().as_secs_f64());
        println!("  sector files: {} passed, {} failed, {:.3} GiB round-tripped byte for byte", s.files_passed, s.files_failed, gib(s.bytes_checked));
        println!("  by extension: {:?}", s.passed_by_extension);
        println!("  by map version: {:?}", s.passed_by_version);
        println!("  items: {} of {} types", s.items_by_type.values().sum::<u64>(), s.items_by_type.len());
        let mut reasons: std::collections::BTreeMap<String, usize> = Default::default();
        for f in &s.failures {
            *reasons.entry(format!("{}: {}", f.item_type, f.message.split(" at ").next().unwrap_or(&f.message))).or_default() += 1;
        }
        for (why, n) in &reasons {
            println!("    {n}\t{why}");
        }
        for f in s.failures.iter().take(20) {
            println!("    {} @{:#x} [{}] {}", f.file, f.offset, f.item_type, f.message);
        }
        println!("  definitions: {} files, {} units of {} types, {} comment-only files, {} files not read", c.def_files, c.def_units, c.def_units_by_kind.len(), c.def_comment_only, c.def_empty.len());
        for (f, head) in &c.def_empty {
            println!("    {f}\t{head:?}");
        }
        println!("  prefab descriptors: {} named, {} failed, versions {:?}", c.ppd_total, c.ppd_failed.len(), c.ppd_by_version);
        for (p, why) in c.ppd_failed.iter().take(40) {
            println!("    {p}\t{why}");
        }
        bad += c.failures();
    }
    Ok(if bad == 0 { 0 } else { 4 })
}
