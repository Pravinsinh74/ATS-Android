//! `wts fly --gpu-times FILE`: where the renderer's GPU time goes, and
//! `wts gpu-report A [B]`: the tables and the repeat check from those files.
//!
//! The file is tab-separated rows, one fact per row:
//!
//! ```text
//! info    <scope>  <key>     <value>
//! ms      <scope>  <config>  <metric>  <p50>  <mean>  <min>  <p95>  <frames>
//! count   <scope>  <config>  <name>    <value>
//! hidden  <scope>  <bucket>  <band>    <class>  <draws>  <triangles>  <exact draws>  <exact triangles>  <hi-z draws>  <hi-z triangles>
//! ```
//!
//! A scope is `route`, a tenth of the route (`route 0-10%`) or a parked spot
//! (`spot 14789 m`). A config is what the culling was allowed to emit: `all`,
//! one distance band and material class (`250-750 m plants`), or everything
//! but the draws hidden behind the final depth buffer (`no hidden (hi-z)`).
//! Metrics are the pass times of `wts_render::PassTimes`, milliseconds.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use wts_render::{BAND_EDGES_M, BandClass, Camera, HiddenReport, MeasureBand, PassTimes, Renderer};

use crate::shot::write_png;

const METRICS: usize = 10;
/// Pass times, then camera draws and triangles per bucket, shadow draws and triangles, route metres.
const COLUMNS: usize = METRICS + 9;
const COUNT_NAMES: [&str; 8] = ["draws opaque", "draws cutout", "draws blend", "tris opaque", "tris cutout", "tris blend", "draws shadow", "tris shadow"];
const BUCKET_NAMES: [&str; 3] = ["opaque", "cutout", "blend"];
const CLASS_NAMES: [&str; 2] = ["plants", "rest"];

fn band_name(b: usize) -> String {
    if b == 3 { format!("{:.0}+ m", BAND_EDGES_M[3]) } else { format!("{:.0}-{:.0} m", BAND_EDGES_M[b], BAND_EDGES_M[b + 1]) }
}

/// The culling configs of a cost split: everything, then each band for plants and for the rest.
fn split_configs() -> Vec<(String, Option<MeasureBand>)> {
    let mut v = vec![("all".to_string(), None)];
    for b in 0..4 {
        for (class, name) in [(BandClass::Plants, "plants"), (BandClass::Rest, "rest")] {
            v.push((format!("{} {name}", band_name(b)), Some(MeasureBand { min_m: BAND_EDGES_M[b], max_m: BAND_EDGES_M[b + 1], class })));
        }
    }
    v
}

fn sample(r: &Renderer, route_m: f64) -> [f32; COLUMNS] {
    let mut row = [0.0f32; COLUMNS];
    let t = r.pass_times().unwrap_or_default();
    for (o, v) in row.iter_mut().zip(t.as_array()) {
        *o = v as f32;
    }
    let s = r.frame_stats();
    for b in 0..3 {
        row[METRICS + b] = s.draws[b] as f32;
        row[METRICS + 3 + b] = s.triangles[b] as f32;
    }
    row[METRICS + 6] = s.draws[3..].iter().sum::<u32>() as f32;
    row[METRICS + 7] = s.triangles[3..].iter().map(|&t| f64::from(t)).sum::<f64>() as f32;
    row[METRICS + 8] = route_m as f32;
    row
}

/// p50, mean, min, p95 of one column.
fn stats(rows: &[[f32; COLUMNS]], column: usize) -> [f64; 4] {
    if rows.is_empty() {
        return [0.0; 4];
    }
    let mut v: Vec<f32> = rows.iter().map(|r| r[column]).collect();
    v.sort_by(f32::total_cmp);
    let at = |q: f64| f64::from(v[((v.len() - 1) as f64 * q).round() as usize]);
    let mean = v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len() as f64;
    [at(0.5), mean, f64::from(v[0]), at(0.95)]
}

fn write_config(out: &mut String, scope: &str, config: &str, rows: &[[f32; COLUMNS]]) {
    for (m, name) in PassTimes::NAMES.iter().enumerate() {
        let [p50, mean, min, p95] = stats(rows, m);
        let _ = writeln!(out, "ms\t{scope}\t{config}\t{name}\t{p50:.4}\t{mean:.4}\t{min:.4}\t{p95:.4}\t{}", rows.len());
    }
    for (c, name) in COUNT_NAMES.iter().enumerate() {
        let _ = writeln!(out, "count\t{scope}\t{config}\t{name}\t{:.0}", stats(rows, METRICS + c)[1]);
    }
}

fn write_binds(out: &mut String, scope: &str, t: &PassTimes) {
    let b = t.binds;
    for (name, v) in [
        ("descriptor set binds", b.descriptor_sets),
        ("pipeline binds", b.pipelines),
        ("index buffer binds", b.index_buffers),
        ("vertex buffer binds", b.vertex_buffers),
        ("push constants", b.push_constants),
        ("indirect draw calls", b.indirect_draws),
        ("direct draw calls", b.direct_draws),
        ("compute dispatches", b.dispatches),
    ] {
        let _ = writeln!(out, "count\t{scope}\tall\t{name}\t{v}");
    }
}

// ---- the flight ----------------------------------------------------------------

/// Collects pass times over a flight. With `cycle`, each frame draws the next
/// config of the cost split in turn (the picture flickers; a measuring flight only).
pub struct Recorder {
    path: PathBuf,
    configs: Vec<(String, Option<MeasureBand>)>,
    rows: Vec<Vec<[f32; COLUMNS]>>,
    current: usize,
    dropped: u64,
    last: PassTimes,
}

impl Recorder {
    pub fn new(renderer: &mut Renderer, path: PathBuf, cycle: bool, frames: usize) -> Result<Self> {
        renderer.set_pass_timing(true)?;
        let configs = if cycle { split_configs() } else { vec![("all".to_string(), None)] };
        let each = (frames / configs.len() + 1).min(1 << 20);
        let rows = configs.iter().map(|_| Vec::with_capacity(each)).collect();
        Ok(Recorder { path, configs, rows, current: 0, dropped: 0, last: PassTimes::default() })
    }

    pub fn before_frame(&mut self, renderer: &mut Renderer, frame: u64) {
        if self.configs.len() > 1 {
            self.current = (frame % self.configs.len() as u64) as usize;
            renderer.set_measure_band(self.configs[self.current].1);
        }
    }

    pub fn after_frame(&mut self, renderer: &Renderer, route_m: f64) {
        let rows = &mut self.rows[self.current];
        if rows.len() < rows.capacity() {
            rows.push(sample(renderer, route_m));
        } else {
            self.dropped += 1;
        }
        if self.current == 0 {
            self.last = renderer.pass_times().unwrap_or_default();
        }
    }

    /// Ends the measuring: the filter comes off, the rows of the flight are returned.
    pub fn finish(&mut self, renderer: &mut Renderer, length_m: f64) -> String {
        renderer.set_measure_band(None);
        let mut out = String::new();
        let _ = writeln!(out, "info\troute\tframes dropped from the record\t{}", self.dropped);
        for ((name, _), rows) in self.configs.iter().zip(&self.rows) {
            write_config(&mut out, "route", name, rows);
        }
        write_binds(&mut out, "route", &self.last);
        // Tenths of the route, everything drawn.
        for k in 0..10 {
            let (a, b) = (length_m * k as f64 / 10.0, length_m * (k + 1) as f64 / 10.0);
            let part: Vec<[f32; COLUMNS]> = self.rows[0].iter().filter(|r| f64::from(r[METRICS + 8]) >= a && f64::from(r[METRICS + 8]) < b).copied().collect();
            write_config(&mut out, &format!("route {}-{}%", k * 10, (k + 1) * 10), "all", &part);
        }
        out
    }

    pub fn save(&self, text: &str) -> Result<()> {
        save(&self.path, text)
    }
}

pub fn save(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text).with_context(|| path.display().to_string())
}

// ---- a parked spot -------------------------------------------------------------

fn run(renderer: &mut Renderer, cam: &Camera, warm: usize, frames: usize) -> Result<Vec<[f32; COLUMNS]>> {
    for _ in 0..warm {
        renderer.render(cam)?;
    }
    let mut rows = Vec::with_capacity(frames);
    for _ in 0..frames {
        renderer.render(cam)?;
        rows.push(sample(renderer, 0.0));
    }
    Ok(rows)
}

fn differing_pixels(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x, y)| x != y).count()
}

/// Everything measured at one parked camera, streaming at rest: pass times
/// for every config of the cost split, the draws hidden behind the final depth
/// buffer, the frame without them, and the picture checks. Returns the rows.
pub fn measure_spot(renderer: &mut Renderer, cam: &Camera, scope: &str, frames: usize, shots: Option<&Path>, size: (u32, u32)) -> Result<String> {
    let mut out = String::new();
    // The picture with the marks off, then on.
    renderer.set_measure_band(None);
    renderer.set_pass_timing(false)?;
    for _ in 0..4 {
        renderer.render(cam)?;
    }
    let plain = renderer.read_rgba()?;
    // The noise floor: the culling appends draws in whatever order its threads finish, so two
    // frames at the same settings can differ where surfaces lie in the same plane.
    let mut floor = 0;
    for _ in 0..3 {
        for _ in 0..4 {
            renderer.render(cam)?;
        }
        floor = floor.max(differing_pixels(&plain, &renderer.read_rgba()?));
    }
    let _ = writeln!(out, "info	{scope}	pixels differing, pass timing off against off (noise floor, worst of 3)	{floor}");
    renderer.set_pass_timing(true)?;
    for _ in 0..4 {
        renderer.render(cam)?;
    }
    let timed = renderer.read_rgba()?;
    let _ = writeln!(out, "info\t{scope}\tpixels differing, pass timing on against off\t{}", differing_pixels(&plain, &timed));

    for (name, band) in split_configs() {
        renderer.set_measure_band(band);
        let rows = run(renderer, cam, 6, if band.is_some() { frames / 2 } else { frames })?;
        write_config(&mut out, scope, &name, &rows);
        if band.is_none() {
            write_binds(&mut out, scope, &renderer.pass_times().unwrap_or_default());
        }
    }
    renderer.set_measure_band(None);

    // What the final depth buffer hides, and the frame without it.
    let hidden: HiddenReport = renderer.measure_hidden(cam)?;
    for bucket in 0..3 {
        for band in 0..4 {
            for class in 0..2 {
                let (t, e, h) = (hidden.total[bucket][band][class], hidden.hidden_exact[bucket][band][class], hidden.hidden_hiz[bucket][band][class]);
                let _ = writeln!(out, "hidden\t{scope}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", BUCKET_NAMES[bucket], band_name(band), CLASS_NAMES[class], t.draws, t.triangles, e.draws, e.triangles, h.draws, h.triangles);
            }
        }
    }
    let _ = writeln!(out, "info\t{scope}\tdraws reaching the near plane (counted visible)\t{}", hidden.near_plane.draws);
    let _ = writeln!(out, "info\t{scope}\tdraws beyond the record buffer (not tested)\t{}", hidden.truncated);
    let _ = writeln!(out, "info\t{scope}\thidden test on the CPU, ms (not a frame cost)\t{:.1}", hidden.test_ms);
    // Three rounds, each config in turn, so drift from other programs on the GPU shows as spread between rounds.
    let masks: [(&str, Option<&[u32]>); 3] = [("all (again)", None), ("no hidden (hi-z)", Some(&hidden.mask_hiz)), ("no hidden (exact)", Some(&hidden.mask_exact))];
    let mut rows: [Vec<[f32; COLUMNS]>; 3] = Default::default();
    let mut pictures: [Vec<u8>; 3] = Default::default();
    for round in 0..3 {
        for (k, (_, mask)) in masks.iter().enumerate() {
            renderer.set_hidden_mask(*mask)?;
            rows[k].extend(run(renderer, cam, 6, frames / 3)?);
            if round == 2 {
                pictures[k] = renderer.read_rgba()?;
            }
        }
    }
    renderer.set_hidden_mask(None)?;
    for (k, (name, _)) in masks.iter().enumerate() {
        write_config(&mut out, scope, name, &rows[k]);
    }
    let _ = writeln!(out, "info\t{scope}\tpixels differing, hidden (hi-z) draws removed against all\t{}", differing_pixels(&pictures[0], &pictures[1]));
    let _ = writeln!(out, "info\t{scope}\tpixels differing, hidden (exact) draws removed against all\t{}", differing_pixels(&pictures[0], &pictures[2]));
    let _ = writeln!(out, "info\t{scope}\tpixels differing, last frame against the first (same settings)\t{}", differing_pixels(&pictures[0], &timed));
    // The exact picture checks, with the draw order fixed.
    renderer.set_ordered_culling(true)?;
    let ordered = |renderer: &mut Renderer, timing: bool, mask: Option<&[u32]>| -> Result<Vec<u8>> {
        renderer.set_pass_timing(timing)?;
        renderer.set_hidden_mask(mask)?;
        for _ in 0..4 {
            renderer.render(cam)?;
        }
        renderer.read_rgba()
    };
    let base = ordered(renderer, false, None)?;
    let again = ordered(renderer, false, None)?;
    let with_timing = ordered(renderer, true, None)?;
    let no_hiz = ordered(renderer, true, Some(&hidden.mask_hiz))?;
    let no_exact = ordered(renderer, true, Some(&hidden.mask_exact))?;
    renderer.set_hidden_mask(None)?;
    renderer.set_ordered_culling(false)?;
    let _ = writeln!(out, "info	{scope}	fixed draw order: pixels differing, pass timing off against off	{}", differing_pixels(&base, &again));
    let _ = writeln!(out, "info	{scope}	fixed draw order: pixels differing, pass timing on against off	{}", differing_pixels(&base, &with_timing));
    let _ = writeln!(out, "info	{scope}	fixed draw order: pixels differing, hidden (hi-z) draws removed against all	{}", differing_pixels(&with_timing, &no_hiz));
    let _ = writeln!(out, "info	{scope}	fixed draw order: pixels differing, hidden (exact) draws removed against all	{}", differing_pixels(&with_timing, &no_exact));
    let _ = writeln!(out, "info	{scope}	fixed draw order against the normal order: pixels differing	{}", differing_pixels(&base, &plain));
    if let Some(dir) = shots {
        std::fs::create_dir_all(dir)?;
        let name = scope.replace(' ', "-");
        write_png(&dir.join(format!("{name}-timing-off.png")), size.0, size.1, &plain)?;
        write_png(&dir.join(format!("{name}-timing-on.png")), size.0, size.1, &timed)?;
        write_png(&dir.join(format!("{name}-no-hidden-hiz.png")), size.0, size.1, &pictures[1])?;
    }
    Ok(out)
}

// ---- wts gpu-report ------------------------------------------------------------

#[derive(Default)]
struct Loaded {
    info: Vec<(String, String, String)>,
    /// (scope, config) -> metric -> p50
    ms: BTreeMap<(String, String), BTreeMap<String, f64>>,
    counts: BTreeMap<(String, String), BTreeMap<String, f64>>,
    hidden: Vec<(String, String, String, String, [f64; 6])>,
    /// Scopes and configs in file order.
    order: Vec<(String, String)>,
}

fn load(path: &str, column: usize) -> Result<Loaded> {
    let text = std::fs::read_to_string(path).with_context(|| path.to_string())?;
    let mut l = Loaded::default();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        match f.first().copied() {
            Some("info") if f.len() >= 4 => l.info.push((f[1].into(), f[2].into(), f[3].into())),
            Some("ms") if f.len() >= 9 => {
                let key = (f[1].to_string(), f[2].to_string());
                if !l.order.contains(&key) {
                    l.order.push(key.clone());
                }
                l.ms.entry(key).or_default().insert(f[3].into(), num(column));
            }
            Some("count") if f.len() >= 5 => {
                l.counts.entry((f[1].into(), f[2].into())).or_default().insert(f[3].into(), num(4));
            }
            Some("hidden") if f.len() >= 11 => l.hidden.push((f[1].into(), f[2].into(), f[3].into(), f[4].into(), [num(5), num(6), num(7), num(8), num(9), num(10)])),
            _ => {}
        }
    }
    if l.order.is_empty() {
        bail!("{path}: no rows");
    }
    Ok(l)
}

fn pct(part: f64, whole: f64) -> String {
    if whole > 0.0 { format!("{:.1}%", 100.0 * part / whole) } else { "-".into() }
}

/// `wts gpu-report A [B] [--tolerance PCT]`: markdown tables from a
/// `--gpu-times` file; with a second file of the same run, the repeat check.
pub fn report(mut args: Vec<String>) -> Result<()> {
    let tolerance: f64 = crate::take(&mut args, "--tolerance").and_then(|t| t.parse().ok()).unwrap_or(10.0);
    let floor_ms: f64 = crate::take(&mut args, "--floor-ms").and_then(|t| t.parse().ok()).unwrap_or(0.02);
    // Which statistic of the frames to print and compare: min is the steadiest on a shared PC.
    let stat = crate::take(&mut args, "--stat").unwrap_or_else(|| "p50".into());
    let column = match stat.as_str() {
        "p50" => 4,
        "mean" => 5,
        "min" => 6,
        "p95" => 7,
        other => bail!("--stat {other}: use p50, mean, min or p95"),
    };
    let Some(a_path) = args.first() else { bail!("usage: wts gpu-report A.tsv [B.tsv] [--stat p50|mean|min|p95] [--tolerance PCT] [--floor-ms MS]") };
    let a = load(a_path, column)?;
    println!("### Pass times, {stat} ms ({a_path})\n");
    println!("| scope | config | {} |", PassTimes::NAMES.join(" | "));
    println!("|---|---|{}", "---:|".repeat(METRICS));
    for key in &a.order {
        let m = &a.ms[key];
        let cells: Vec<String> = PassTimes::NAMES.iter().map(|n| format!("{:.3}", m.get(*n).copied().unwrap_or(0.0))).collect();
        println!("| {} | {} | {} |", key.0, key.1, cells.join(" | "));
    }
    println!("\n### Draws and triangles the culling emitted, mean per frame\n");
    println!("| scope | config | {} |", COUNT_NAMES.join(" | "));
    println!("|---|---|{}", "---:|".repeat(COUNT_NAMES.len()));
    for key in &a.order {
        let Some(c) = a.counts.get(key) else { continue };
        let cells: Vec<String> = COUNT_NAMES.iter().map(|n| format!("{:.0}", c.get(*n).copied().unwrap_or(0.0))).collect();
        println!("| {} | {} | {} |", key.0, key.1, cells.join(" | "));
    }
    println!("\n### Render-thread state changes per frame (config all)\n");
    let bind_names = ["descriptor set binds", "pipeline binds", "index buffer binds", "vertex buffer binds", "push constants", "indirect draw calls", "direct draw calls", "compute dispatches"];
    println!("| scope | {} |", bind_names.join(" | "));
    println!("|---|{}", "---:|".repeat(bind_names.len()));
    for key in a.order.iter().filter(|k| k.1 == "all") {
        let Some(c) = a.counts.get(key).filter(|c| c.contains_key(bind_names[0])) else { continue };
        let cells: Vec<String> = bind_names.iter().map(|n| format!("{:.0}", c.get(*n).copied().unwrap_or(0.0))).collect();
        println!("| {} | {} |", key.0, cells.join(" | "));
    }
    if !a.hidden.is_empty() {
        println!("\n### Camera draws hidden behind the final depth buffer\n");
        println!("| scope | part | draws | triangles | hidden draws (exact) | hidden triangles (exact) | hidden draws (Hi-Z 2x2) | hidden triangles (Hi-Z 2x2) |");
        println!("|---|---|---:|---:|---:|---:|---:|---:|");
        let mut scopes: Vec<&String> = Vec::new();
        for h in &a.hidden {
            if !scopes.contains(&&h.0) {
                scopes.push(&h.0);
            }
        }
        for scope in scopes {
            let rows: Vec<_> = a.hidden.iter().filter(|h| &h.0 == scope).collect();
            let line = |part: String, keep: &dyn Fn(&(String, String, String, String, [f64; 6])) -> bool| {
                let mut s = [0.0f64; 6];
                for h in rows.iter().filter(|h| keep(h)) {
                    for (o, v) in s.iter_mut().zip(h.4) {
                        *o += v;
                    }
                }
                if s[0] > 0.0 {
                    println!("| {scope} | {part} | {:.0} | {:.0} | {:.0} ({}) | {:.0} ({}) | {:.0} ({}) | {:.0} ({}) |", s[0], s[1], s[2], pct(s[2], s[0]), s[3], pct(s[3], s[1]), s[4], pct(s[4], s[0]), s[5], pct(s[5], s[1]));
                }
            };
            line("all".into(), &|_| true);
            for class in CLASS_NAMES {
                line(class.into(), &|h| h.3 == class);
            }
            for bucket in BUCKET_NAMES {
                line(bucket.into(), &|h| h.1 == bucket);
            }
            for b in 0..4 {
                for class in CLASS_NAMES {
                    line(format!("{} {class}", band_name(b)), &|h| h.2 == band_name(b) && h.3 == class);
                }
            }
        }
    }
    println!("\n### Notes from the run\n");
    for (scope, key, value) in &a.info {
        println!("- {scope}: {key}: {value}");
    }
    let Some(b_path) = args.get(1) else { return Ok(()) };
    let b = load(b_path, column)?;
    println!("\n### Repeat check: {a_path} against {b_path}\n");
    println!("Tolerance {tolerance}% of the larger {stat}, or {floor_ms} ms for small values.\n");
    println!("| scope | config | gpu_total A | gpu_total B | difference | worst pass | A | B | verdict |");
    println!("|---|---|---:|---:|---:|---|---:|---:|---|");
    let (mut worst, mut failed, mut checked) = (0.0f64, 0, 0);
    for key in &a.order {
        let (Some(ma), Some(mb)) = (a.ms.get(key), b.ms.get(key)) else { continue };
        let gpu = |m: &BTreeMap<String, f64>| m.get("gpu_total").copied().unwrap_or(0.0);
        let (ta, tb) = (gpu(ma), gpu(mb));
        let rel = |x: f64, y: f64| if x.max(y) > 0.0 { 100.0 * (x - y).abs() / x.max(y) } else { 0.0 };
        // The pass (GPU passes only) that moved the most in milliseconds.
        let (mut pass, mut pa, mut pb) = ("-", 0.0f64, 0.0f64);
        for name in &PassTimes::NAMES[..7] {
            let (x, y) = (ma.get(*name).copied().unwrap_or(0.0), mb.get(*name).copied().unwrap_or(0.0));
            if (x - y).abs() >= (pa - pb).abs() {
                (pass, pa, pb) = (name, x, y);
            }
        }
        let ok = rel(ta, tb) <= tolerance || (ta - tb).abs() <= floor_ms;
        checked += 1;
        failed += usize::from(!ok);
        worst = worst.max(rel(ta, tb));
        println!("| {} | {} | {ta:.3} | {tb:.3} | {:.1}% | {pass} | {pa:.3} | {pb:.3} | {} |", key.0, key.1, rel(ta, tb), if ok { "ok" } else { "OUT" });
    }
    println!("\n{checked} rows checked, {failed} outside the tolerance, largest difference of a frame total {worst:.1}%.");
    Ok(())
}
