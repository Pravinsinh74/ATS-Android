//! Measures the textures the cooker stores without block compression (BGRA8,
//! RGBA8 and two-channel 16-bit sources), and who uses them.
//!
//! ```text
//! plaintex list   [--cache DIR]                 one row per texture, then totals by folder
//! plaintex routes [--cache DIR] [--level N]     lossless storage routes: bytes, round trip, decode speed
//! plaintex users  [--cache DIR] --path TEXT ... materials and models that use textures whose path holds TEXT
//! ```
//!
//! Every route in `routes` is a reversible byte transform followed by zstd; the
//! tool decodes each one back and compares it with the cached pixels, so a row
//! that prints is a route that changes no pixel.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Result, bail};
use rayon::prelude::*;
use wts_cook::blob::{MaterialView, MeshView, TextureView};
use wts_cook::store::{self, Decoder, IndexEntry, KIND_MATERIAL, KIND_MESH, KIND_TEXTURE, STATUS_OK, Store};
use wts_formats::texture::Format;

const MIB: f64 = (1u64 << 20) as f64;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    (i < args.len()).then(|| args.remove(i))
}

/// One level: tight pixels, width, height.
struct Level {
    px: Vec<u8>,
    w: usize,
    h: usize,
}

struct Plain {
    path: String,
    entry: IndexEntry,
    format: Format,
    width: u32,
    height: u32,
    levels: Vec<Level>,
}

impl Plain {
    /// Bytes per sample (1 or 2); every plain format has 4 bytes per pixel.
    fn sample(&self) -> usize {
        if self.format == Format::Rg16 { 2 } else { 1 }
    }
    fn bytes(&self) -> usize {
        self.levels.iter().map(|l| l.px.len()).sum()
    }
}

fn plain_entries(store: &Store) -> Vec<IndexEntry> {
    let mut seen = HashSet::new();
    store
        .entries()
        .iter()
        .filter(|e| e.kind == KIND_TEXTURE && e.status == STATUS_OK && !Format::from_code(u32::from(e.aux[1])).is_some_and(Format::is_bc) && seen.insert(e.key))
        .copied()
        .collect()
}

fn load(store: &Store) -> Vec<Plain> {
    plain_entries(store)
        .par_iter()
        .map_init(
            || Decoder::new().expect("zstd context"),
            |dec, e| {
                let v = store.blob(e, dec).ok().and_then(TextureView::new)?;
                let levels = (0..v.header.mip_count as usize)
                    .map(|i| Level { px: v.mip(i).to_vec(), w: (v.header.width as usize >> i).max(1), h: (v.header.height as usize >> i).max(1) })
                    .collect();
                Some(Plain { path: store.path(e).to_string(), entry: *e, format: v.format()?, width: v.header.width, height: v.header.height, levels })
            },
        )
        .flatten()
        .collect()
}

// ---------------------------------------------------------------- list

fn folder(path: &str) -> String {
    path.split('/').filter(|s| !s.is_empty()).take(2).collect::<Vec<_>>().join("/")
}

fn list(store: &Store) {
    let all = load(store);
    println!("path\tsize\tlevels\tformat\tsRGB\tready bytes\tstored bytes\talpha all 255\tgray\tone-color 4x4 blocks %\tcopy of");
    let mut by: BTreeMap<String, [u64; 5]> = BTreeMap::new();
    let mut flags = [0usize; 3];
    let mut owner: std::collections::HashMap<[u64; 2], &str> = std::collections::HashMap::new();
    for e in store.entries().iter().filter(|e| e.kind == KIND_TEXTURE && e.status == STATUS_OK) {
        owner.entry(e.key).or_insert_with(|| store.path(e));
    }
    for t in &all {
        let top = &t.levels[0];
        let one = t.sample() == 1;
        let opaque = one && top.px.chunks_exact(4).all(|p| p[3] == 255);
        let gray = one && top.px.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]);
        let (mut flat, mut blocks) = (0usize, 0usize);
        for by in (0..top.h).step_by(4) {
            for bx in (0..top.w).step_by(4) {
                let first = &top.px[(by * top.w + bx) * 4..][..4];
                let same = (by..(by + 4).min(top.h)).all(|y| (bx..(bx + 4).min(top.w)).all(|x| &top.px[(y * top.w + x) * 4..][..4] == first));
                flat += usize::from(same);
                blocks += 1;
            }
        }
        flags[0] += usize::from(opaque);
        flags[1] += usize::from(gray);
        flags[2] += usize::from(flat == blocks);
        let r = by.entry(folder(&t.path)).or_default();
        r[0] += 1;
        r[1] += u64::from(t.entry.raw_len);
        r[2] += u64::from(t.entry.stored_len);
        r[3] += flat as u64;
        r[4] += blocks as u64;
        println!(
            "{}\t{}x{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}",
            t.path,
            t.width,
            t.height,
            t.levels.len(),
            t.format,
            t.entry.aux[0] & 16 != 0,
            t.entry.raw_len,
            t.entry.stored_len,
            opaque,
            gray,
            100.0 * flat as f64 / blocks as f64,
            owner.get(&t.entry.key).filter(|p| **p != t.path).copied().unwrap_or("")
        );
    }
    println!("\n| Folder | Textures | Ready MiB | Stored MiB | One-color 4x4 blocks, top level |");
    println!("|---|---|---|---|---|");
    let mut sum = [0u64; 5];
    for (f, r) in &by {
        println!("| /{f} | {} | {:.1} | {:.1} | {:.1}% |", r[0], r[1] as f64 / MIB, r[2] as f64 / MIB, 100.0 * r[3] as f64 / r[4] as f64);
        for i in 0..5 {
            sum[i] += r[i];
        }
    }
    println!("| total | {} | {:.1} | {:.1} | {:.1}% |", sum[0], sum[1] as f64 / MIB, sum[2] as f64 / MIB, 100.0 * sum[3] as f64 / sum[4] as f64);
    println!("\nof {} textures: alpha all 255 on {}, gray on {}, one color over the whole top level on {}", all.len(), flags[0], flags[1], flags[2]);
}

// ---------------------------------------------------------------- routes

#[derive(Clone, Copy, PartialEq)]
enum Route {
    /// The pixels as they are.
    Plain,
    /// One plane per channel.
    Planes,
    /// Each sample minus the one to its left, pixels kept interleaved.
    Left,
    /// One plane per channel, each sample minus the median edge predictor
    /// (left, up, up-left: the JPEG-LS predictor).
    Median,
    /// As `Median`, after subtracting the second channel (green) from the
    /// first and third.
    MedianGreen,
}

const ROUTES: [(Route, &str); 5] = [
    (Route::Plain, "zstd on the pixels (the cache today)"),
    (Route::Planes, "one plane per channel"),
    (Route::Left, "minus the left pixel"),
    (Route::Median, "planes, minus the median edge predictor"),
    (Route::MedianGreen, "the same after green is subtracted from the other two colors"),
];

fn get(px: &[u8], i: usize, s: usize) -> u16 {
    if s == 1 { u16::from(px[i]) } else { u16::from_le_bytes([px[i * 2], px[i * 2 + 1]]) }
}

fn median(a: u16, b: u16, c: u16) -> u16 {
    if c >= a.max(b) {
        a.min(b)
    } else if c <= a.min(b) {
        a.max(b)
    } else {
        a.wrapping_add(b).wrapping_sub(c)
    }
}

/// Samples of one level as channel-major u16 values, `channels` per pixel.
fn samples(l: &Level, s: usize) -> (usize, Vec<u16>) {
    let ch = 4 / s;
    let n = l.w * l.h;
    let mut v = vec![0u16; n * ch];
    for p in 0..n {
        for c in 0..ch {
            v[c * n + p] = get(&l.px, p * ch + c, s);
        }
    }
    (ch, v)
}

fn put(out: &mut Vec<u8>, plane: &[u16], s: usize) {
    if s == 1 {
        out.extend(plane.iter().map(|&x| x as u8));
    } else {
        out.extend(plane.iter().map(|&x| (x >> 8) as u8));
        out.extend(plane.iter().map(|&x| x as u8));
    }
}

fn forward(route: Route, l: &Level, s: usize, out: &mut Vec<u8>) {
    let mask = if s == 1 { 0xff } else { 0xffff };
    match route {
        Route::Plain => out.extend_from_slice(&l.px),
        Route::Left => {
            let step = 4;
            let row = l.w * step;
            for y in 0..l.h {
                for x in 0..row {
                    let i = y * row + x;
                    out.push(if x < step { l.px[i] } else { l.px[i].wrapping_sub(l.px[i - step]) });
                }
            }
        }
        Route::Planes | Route::Median | Route::MedianGreen => {
            let (ch, mut v) = samples(l, s);
            let n = l.w * l.h;
            if route == Route::MedianGreen && ch == 4 {
                for p in 0..n {
                    let g = v[n + p];
                    v[p] = v[p].wrapping_sub(g) & mask;
                    v[2 * n + p] = v[2 * n + p].wrapping_sub(g) & mask;
                }
            }
            for c in 0..ch {
                let plane = &v[c * n..(c + 1) * n];
                if route == Route::Planes {
                    put(out, plane, s);
                    continue;
                }
                let mut r = vec![0u16; n];
                for y in 0..l.h {
                    for x in 0..l.w {
                        let i = y * l.w + x;
                        let pred = match (x, y) {
                            (0, 0) => 0,
                            (_, 0) => plane[i - 1],
                            (0, _) => plane[i - l.w],
                            _ => median(plane[i - 1], plane[i - l.w], plane[i - l.w - 1]),
                        };
                        r[i] = plane[i].wrapping_sub(pred) & mask;
                    }
                }
                put(out, &r, s);
            }
        }
    }
}

/// Undoes [`forward`]: reads one level's worth of bytes from `data`.
fn backward(route: Route, data: &[u8], w: usize, h: usize, s: usize) -> Vec<u8> {
    let mask = if s == 1 { 0xff } else { 0xffff };
    let n = w * h;
    match route {
        Route::Plain => data.to_vec(),
        Route::Left => {
            let mut px = data.to_vec();
            let row = w * 4;
            for y in 0..h {
                for x in 4..row {
                    let i = y * row + x;
                    px[i] = px[i].wrapping_add(px[i - 4]);
                }
            }
            px
        }
        Route::Planes | Route::Median | Route::MedianGreen => {
            let ch = 4 / s;
            let mut v = vec![0u16; n * ch];
            for c in 0..ch {
                let at = c * n * s;
                let plane = &mut v[c * n..(c + 1) * n];
                for i in 0..n {
                    plane[i] = if s == 1 { u16::from(data[at + i]) } else { u16::from(data[at + i]) << 8 | u16::from(data[at + n + i]) };
                }
                if route == Route::Planes {
                    continue;
                }
                for y in 0..h {
                    for x in 0..w {
                        let i = y * w + x;
                        let pred = match (x, y) {
                            (0, 0) => 0,
                            (_, 0) => plane[i - 1],
                            (0, _) => plane[i - w],
                            _ => median(plane[i - 1], plane[i - w], plane[i - w - 1]),
                        };
                        plane[i] = plane[i].wrapping_add(pred) & mask;
                    }
                }
            }
            if route == Route::MedianGreen && ch == 4 {
                for p in 0..n {
                    let g = v[n + p];
                    v[p] = v[p].wrapping_add(g) & mask;
                    v[2 * n + p] = v[2 * n + p].wrapping_add(g) & mask;
                }
            }
            let mut px = vec![0u8; n * 4];
            for p in 0..n {
                for c in 0..ch {
                    let x = v[c * n + p];
                    if s == 1 {
                        px[p * 4 + c] = x as u8;
                    } else {
                        px[(p * ch + c) * 2..][..2].copy_from_slice(&x.to_le_bytes());
                    }
                }
            }
            px
        }
    }
}

fn routes(store: &Store, level: i32) -> Result<()> {
    let t0 = Instant::now();
    let all = load(store);
    let ready: usize = all.iter().map(Plain::bytes).sum();
    let stored: u64 = all.iter().map(|t| u64::from(t.entry.stored_len)).sum();
    println!("{} textures, {:.1} MiB of pixels, {:.1} MiB stored in the cache now; loaded in {:.1} s", all.len(), ready as f64 / MIB, stored as f64 / MIB, t0.elapsed().as_secs_f64());
    println!("\n| Route, then zstd {level} | Stored MiB | Against the cache | 8-bit textures MiB | 16-bit two-channel MiB | Encode MiB/s a core | Decode MiB/s a core | Round trip |");
    println!("|---|---|---|---|---|---|---|---|");
    for (route, name) in ROUTES {
        // (stored 8-bit, stored 16-bit, encode ns, decode ns, mismatches)
        let sums = all
            .par_iter()
            .map(|t| {
                let s = t.sample();
                let t0 = Instant::now();
                let mut stream = Vec::with_capacity(t.bytes());
                for l in &t.levels {
                    forward(route, l, s, &mut stream);
                }
                let z = zstd::bulk::compress(&stream, level).expect("zstd");
                let enc = t0.elapsed().as_nanos() as u64;
                let t1 = Instant::now();
                let back = zstd::bulk::decompress(&z, stream.len()).expect("zstd");
                let mut at = 0;
                let mut bad = 0u64;
                for l in &t.levels {
                    let px = backward(route, &back[at..at + l.px.len()], l.w, l.h, s);
                    at += l.px.len();
                    bad += u64::from(px != l.px);
                }
                let dec = t1.elapsed().as_nanos() as u64;
                if s == 1 { [z.len() as u64, 0, enc, dec, bad] } else { [0, z.len() as u64, enc, dec, bad] }
            })
            .reduce(|| [0; 5], |a, b| std::array::from_fn(|i| a[i] + b[i]));
        let total = sums[0] + sums[1];
        println!(
            "| {name} | {:.1} | {:+.1}% | {:.1} | {:.1} | {:.0} | {:.0} | {} |",
            total as f64 / MIB,
            100.0 * (total as f64 / stored as f64 - 1.0),
            sums[0] as f64 / MIB,
            sums[1] as f64 / MIB,
            ready as f64 / MIB / (sums[2] as f64 / 1e9),
            ready as f64 / MIB / (sums[3] as f64 / 1e9),
            if sums[4] == 0 { "exact".to_string() } else { format!("{} levels differ", sums[4]) }
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- users

fn users(store: &Store, texts: &[String]) {
    let hit = |p: &str| texts.iter().any(|t| p.contains(t.as_str()));
    let mut dec = Decoder::new().expect("zstd context");
    let mut mats: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in store.entries().iter().filter(|e| e.kind == KIND_MATERIAL && e.status == STATUS_OK) {
        let Some(m) = store.blob(e, &mut dec).ok().and_then(MaterialView::new) else { continue };
        let used: Vec<String> = m.textures().filter(|(_, _, p)| hit(p)).map(|(slot, _, p)| format!("{slot}={p}")).collect();
        if !used.is_empty() {
            mats.insert(store.path(e).to_string(), std::iter::once(format!("effect {}", m.effect())).chain(used).collect());
        }
    }
    println!("materials ({}):", mats.len());
    for (m, u) in &mats {
        println!("  {m}\t{}", u.join("\t"));
    }
    let want: HashSet<u64> = mats.keys().map(|m| wts_cook::blob::path_hash(m)).collect();
    let mut models = Vec::new();
    for e in store.entries().iter().filter(|e| e.kind == KIND_MESH && e.status == STATUS_OK) {
        let Some(v) = store.blob(e, &mut dec).ok().and_then(MeshView::new) else { continue };
        let slots = v.header.material_slots as usize;
        if (0..v.looks().len().max(1)).any(|look| (0..slots).any(|s| want.contains(&v.material(look, s).0))) {
            models.push(store.path(e).to_string());
        }
    }
    models.sort();
    println!("models ({}):", models.len());
    for m in &models {
        println!("  {m}");
    }
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let cache = PathBuf::from(take(&mut args, "--cache").unwrap_or_else(|| "cache".into()));
    let level: i32 = take(&mut args, "--level").map_or(Ok(3), |v| v.parse())?;
    let mut texts = Vec::new();
    while let Some(t) = take(&mut args, "--path") {
        texts.push(t);
    }
    let store = store::open(&store::index_path(&cache))?;
    match args.first().map(String::as_str) {
        Some("list") => list(&store),
        Some("routes") => routes(&store, level)?,
        Some("users") => users(&store, &texts),
        _ => bail!("usage: plaintex list|routes|users [--cache DIR] [--level N] [--path TEXT ...]"),
    }
    Ok(())
}
