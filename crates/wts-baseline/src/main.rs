//! `wts-baseline`: frame times of the real game at fixed map spots.
//!
//! ```text
//! wts-baseline run --spots FILE --runner RW-RUN.EXE --repo ROADWRIGHT --mod START-MOD --run-dir DIR
//!                  [--only ID,ID] [--secs 35] [--warm 25] [--size 1920x1080] [--cam cam2]
//!                  [--cfg k=v]...
//! wts-baseline summarize LOG...            mean, p50, p95, p99 and max of raw logs
//! wts-baseline report --spots FILE --out docs/bench.md --section TITLE=RUN_DIR=NAME ...
//! wts-baseline straights [--game DIR] [--lat M] [--dy M] [--radius M] [--keep N]   longest level lane runs
//! wts-baseline drive-mod --out MOD [--truck ..] [--chassis ..] [--engine ..] [--transmission ..]
//! wts-baseline drive --runner RW-RUN.EXE --repo ROADWRIGHT --mod MOD --run-dir DIR --out DIR --label NAME
//!                    --start x,y,z,fx,fz [--strip M] [--scripts a,b] [--set CVAR=VALUE]...   (see drive.rs)
//! wts-baseline drive-compare [--label NAME]... [--all]   (how far our curves are from stock; see drive_compare.rs)
//! wts-baseline drive-report [--stock DIR] [--ours DIR] [--doc FILE] [--repeat LABEL=LABEL]...
//! wts-baseline shots --spots FILE --runner RW-RUN.EXE --repo ROADWRIGHT --mod START-MOD --run-dir DIR --out DIR   (see shots.rs)
//! ```
//!
//! How a spot is measured. `rw-run launch --bridge --preview MAP --start ...` puts the truck on
//! the road and lets go of the bridge pipe. This tool takes the pipe, presses the camera button,
//! takes a screenshot, and asks the bridge for its frame counter about 10,000 times a second.
//!
//! That counter is the SCS telemetry frame, and it counts simulation steps of 1/60 s, not
//! rendered frames (measured: 60.0 per second of game time whatever the frame rate). So the game
//! runs with `t_locked_fps 1000`: every rendered frame then moves game time on by exactly 1 ms,
//! and one step of the counter is exactly 1000/60 = 16.67 rendered frames. One line per step goes
//! to `<run-dir>/logs/<id>.frames.csv` as `t_us,frame`; the gap between two lines divided by
//! 16.67 is the mean frame time of that block. `t_locked_fps` also paces the game to at most
//! that many frames a second (measured at 60), which is why it is set far above what the game
//! reaches. A true per-frame log needs a present-level capture (PresentMon), which needs an
//! elevated shell here.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

mod drive;
mod drive_compare;
mod drive_report;
mod script;
mod shots;
mod straights;

/// The game install read when `--game` is not given.
const GAME: &str = "F:/Steam/steamapps/common/American Truck Simulator";

/// Time between two polls of the bridge.
const POLL: Duration = Duration::from_micros(100);

/// `t_locked_fps` of a capture: game time per rendered frame is 1/LOCKED s.
const LOCKED: f64 = 1000.0;
/// The telemetry counter steps once per this much game time.
const STEP_S: f64 = 1.0 / 60.0;

#[derive(Deserialize)]
struct SpotFile {
    map: String,
    spots: Vec<Spot>,
}

#[derive(Deserialize, Clone)]
struct Spot {
    id: String,
    name: String,
    kind: String,
    pos: [f64; 3],
    forward: [f64; 2],
}

impl Spot {
    /// 0 north (-Z), 90 east (+X).
    fn heading_deg(&self) -> f64 {
        self.forward[0].atan2(-self.forward[1]).to_degrees().rem_euclid(360.0)
    }
}

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    if i + 1 >= args.len() {
        return None;
    }
    let v = args.remove(i + 1);
    args.remove(i);
    Some(v)
}

fn spots(path: &str) -> Result<SpotFile> {
    let text = std::fs::read_to_string(path).with_context(|| format!("spots file {path}"))?;
    Ok(serde_json::from_str(&text)?)
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = if args.is_empty() { String::new() } else { args.remove(0) };
    match cmd.as_str() {
        "run" => run(args),
        "summarize" => {
            if args.is_empty() {
                bail!("summarize LOG...");
            }
            println!("{}", Stats::header());
            for a in &args {
                let s = Stats::of_log(Path::new(a))?;
                println!("{}", s.row(a));
            }
            Ok(())
        }
        "report" => report(args),
        "drive-mod" => drive::make_mod(args),
        "drive" => drive::drive(args),
        "drive-report" => drive_report::main(args),
        "drive-compare" => drive_compare::main(args),
        "shots" => shots::main(args),
        "straights" => {
            let game = take(&mut args, "--game").unwrap_or_else(|| GAME.into());
            let lat = take(&mut args, "--lat").map_or(Ok(0.5), |s| s.parse())?;
            let dy = take(&mut args, "--dy").map_or(Ok(0.3), |s| s.parse())?;
            let keep = take(&mut args, "--keep").map_or(Ok(15), |s| s.parse())?;
            let radius = take(&mut args, "--radius").map_or(Ok(0.0), |s| s.parse())?;
            straights::main(Path::new(&game), lat, dy, radius, keep)
        }
        _ => bail!("wts-baseline run | summarize | report (see the top of main.rs)"),
    }
}

// ---------------------------------------------------------------- bridge pipe

struct Pipe {
    reader: BufReader<File>,
    writer: File,
    line: String,
}

impl Pipe {
    fn open(name: &str) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new().read(true).write(true).open(name)?;
        let writer = file.try_clone()?;
        Ok(Self { reader: BufReader::new(file), writer, line: String::new() })
    }

    fn ask(&mut self, request: &str) -> std::io::Result<&str> {
        self.writer.write_all(request.as_bytes())?;
        self.line.clear();
        if self.reader.read_line(&mut self.line)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(&self.line)
    }

    /// The bridge's frame counter.
    fn frames(&mut self) -> Result<u64> {
        let line = self.ask("{\"cmd\":\"status\"}\n")?;
        number_after(line, "\"frames\":").with_context(|| format!("no frame counter in {line}"))
    }

    fn state(&mut self) -> Result<serde_json::Value> {
        Ok(serde_json::from_str(self.ask("{\"cmd\":\"state\"}\n")?)?)
    }
}

fn number_after(text: &str, key: &str) -> Option<u64> {
    let rest = &text[text.find(key)? + key.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

// ---------------------------------------------------------------- run

fn run(mut args: Vec<String>) -> Result<()> {
    let file = spots(&take(&mut args, "--spots").context("--spots FILE")?)?;
    let runner = PathBuf::from(take(&mut args, "--runner").context("--runner RW-RUN.EXE")?);
    let repo = take(&mut args, "--repo").context("--repo ROADWRIGHT")?;
    let start_mod = take(&mut args, "--mod").context("--mod START-MOD")?;
    let run_dir = PathBuf::from(take(&mut args, "--run-dir").context("--run-dir DIR")?);
    let secs: u64 = take(&mut args, "--secs").map_or(Ok(35), |s| s.parse())?;
    let warm: u64 = take(&mut args, "--warm").map_or(Ok(25), |s| s.parse())?;
    let size = take(&mut args, "--size").unwrap_or_else(|| "1920x1080".into());
    let cam = take(&mut args, "--cam").unwrap_or_else(|| "cam2".into());
    let only: Option<Vec<String>> = take(&mut args, "--only").map(|s| s.split(',').map(str::to_string).collect());
    let mut cfg = Vec::new();
    while let Some(kv) = take(&mut args, "--cfg") {
        cfg.push(kv);
    }
    let (w, h) = size.split_once('x').context("--size WxH")?;
    for p in [&run_dir, &PathBuf::from(&start_mod), &PathBuf::from(&repo), &runner] {
        if !p.is_absolute() {
            bail!("{} must be an absolute path", p.display());
        }
    }
    for d in ["logs", "shots", "reports"] {
        std::fs::create_dir_all(run_dir.join(d))?;
    }
    let home = run_dir.join("home");

    for spot in &file.spots {
        if only.as_ref().is_some_and(|o| !o.contains(&spot.id)) {
            continue;
        }
        eprintln!("== {} ({})", spot.id, spot.name);
        let report = run_dir.join("reports").join(format!("{}.json", spot.id));
        let start = format!("{},{},{},{},{}", spot.pos[0], spot.pos[1], spot.pos[2], spot.forward[0], spot.forward[1]);
        let mut c = Command::new(&runner);
        c.args(["launch", "--repo", &repo, "--mod", &start_mod, "--preview", &file.map, "--bridge"])
            .arg("--home")
            .arg(&home)
            .args(["--start", &start])
            // rw-run ends once the game log has been quiet this long after it let go of the
            // pipe; that must outlast the capture.
            .args(["--secs", "420", "--settle", &(warm + secs + 40).to_string()])
            .args(["--cfg", &format!("r_mode_width={w}"), "--cfg", &format!("r_mode_height={h}")])
            .args(["--cfg", "r_vsync=0"])
            // The game caps frames at 300 a second, and at 30 when its window is not the active one.
            .args(["--cfg", "t_limit_fps=1000", "--cfg", "t_limit_fps_inactive=1000", "--cfg", &format!("t_locked_fps={LOCKED}")])
            .arg("--out")
            .arg(&report);
        // Scaling 100 % unless the caller sets its own.
        for key in ["r_scale_x", "r_scale_y"] {
            if !cfg.iter().any(|kv| kv.starts_with(&format!("{key}="))) {
                c.args(["--cfg", &format!("{key}=1")]);
            }
        }
        for kv in &cfg {
            c.args(["--cfg", kv]);
        }
        let mut child = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().with_context(|| format!("start {}", runner.display()))?;
        // rw-run prints "rw-run: pid N pipe NAME" once the game is started.
        let mut pipe_name = None;
        let mut err = BufReader::new(child.stderr.take().context("stderr")?);
        let mut line = String::new();
        while err.read_line(&mut line)? > 0 {
            eprint!("  {line}");
            if let Some(i) = line.find(" pipe ") {
                pipe_name = Some(line[i + 6..].trim().to_string());
                break;
            }
            line.clear();
        }
        // Keep draining so rw-run never blocks on a full pipe.
        let drain = std::thread::spawn(move || {
            let mut l = String::new();
            while err.read_line(&mut l).is_ok_and(|n| n > 0) {
                eprint!("  {l}");
                l.clear();
            }
        });
        let result = match pipe_name {
            Some(name) => capture(&name, spot, &run_dir, &home, warm, secs, &cam, &size, &mut child),
            None => Err(anyhow::anyhow!("rw-run printed no pipe name")),
        };
        let status = child.wait()?;
        let _ = drain.join();
        if let Err(e) = &result {
            eprintln!("  {}: capture failed: {e:#}", spot.id);
        }
        eprintln!("  rw-run exit {status}");
        keep_outputs(&report, &home, &run_dir, &spot.id)?;
        if let Ok(log) = result {
            let s = Stats::of_log(&log)?;
            println!("{}", Stats::header());
            println!("{}", s.row(&spot.id));
        }
    }
    Ok(())
}

/// Waits for rw-run to let go of the bridge pipe, warms up, then logs frames.
#[allow(clippy::too_many_arguments)]
fn capture(pipe_name: &str, spot: &Spot, run_dir: &Path, home: &Path, warm: u64, secs: u64, cam: &str, size: &str, child: &mut std::process::Child) -> Result<PathBuf> {
    let t0 = Instant::now();
    // The bridge serves one client at a time: the pipe cannot be opened until
    // rw-run has disconnected.
    let mut pipe = loop {
        match Pipe::open(pipe_name) {
            Ok(p) => break p,
            Err(_) if t0.elapsed() < Duration::from_secs(360) => {
                if child.try_wait()?.is_some() {
                    bail!("rw-run ended before the bridge pipe was free");
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => bail!("bridge pipe {pipe_name}: {e}"),
        }
    };
    // rw-run can let go while the map still loads: wait for a placed truck and running frames.
    let mut load_s = None;
    loop {
        let v = pipe.state()?;
        let placed = v["position"][0].as_f64().is_some_and(|x| x != 0.0);
        if placed && load_s.is_none() && v["frame"].as_u64().unwrap_or(0) > 0 {
            load_s = Some(t0.elapsed().as_secs_f64());
        }
        if placed && v["frame"].as_u64().unwrap_or(0) > 300 && v["paused"].as_bool() == Some(false) {
            break;
        }
        if t0.elapsed() > Duration::from_secs(300) {
            bail!("the game never reached a driving truck: {v}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let load_s = load_s.unwrap_or(0.0);
    eprintln!("  truck placed after {load_s:.1} s; warming up {warm} s");
    // Camera first (a press while the map still loads is lost, so it is sent twice), then
    // the picture, then the rest of the warm-up.
    let t = Instant::now();
    let press = format!("{{\"cmd\":\"press\",\"input\":\"{cam}\"}}
");
    std::thread::sleep(Duration::from_secs(5));
    pipe.ask(&press)?;
    std::thread::sleep(Duration::from_secs(3));
    pipe.ask(&press)?;
    std::thread::sleep(Duration::from_secs(2));
    let shots = home.join("American Truck Simulator").join("screenshot");
    let count = || std::fs::read_dir(&shots).map_or(0, |d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).count());
    let had = count();
    pipe.ask("{\"cmd\":\"press\",\"input\":\"screenshot\"}
")?;
    let s = Instant::now();
    while count() == had && s.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
    }
    if count() == had {
        eprintln!("  no screenshot appeared");
    }
    while t.elapsed() < Duration::from_secs(warm) {
        pipe.frames()?;
        std::thread::sleep(Duration::from_millis(50));
    }
    let before = pipe.state()?;
    if before["paused"].as_bool() == Some(true) {
        bail!("the game is paused");
    }

    let path = run_dir.join("logs").join(format!("{}.frames.csv", spot.id));
    let mut rows: Vec<(u64, u64)> = Vec::with_capacity(secs as usize * 1000);
    let mut polls = 0u64;
    let begin = Instant::now();
    let mut last = pipe.frames()?;
    rows.push((0, last));
    let limit = Duration::from_secs(secs);
    loop {
        let sent = Instant::now();
        let f = pipe.frames()?;
        let now = Instant::now();
        polls += 1;
        if f != last {
            rows.push(((now - begin).as_micros() as u64, f));
            last = f;
        }
        if now - begin >= limit {
            break;
        }
        while sent.elapsed() < POLL {
            std::hint::spin_loop();
        }
    }
    let took = begin.elapsed();
    let after = pipe.state()?;
    drop(pipe);
    let y = after["position"][1].as_f64().unwrap_or(f64::MIN);
    if (y - spot.pos[1]).abs() > 20.0 {
        bail!("the truck is at height {y:.1}, start was {:.1}: it fell through the map, no log kept", spot.pos[1]);
    }

    let mut out = std::io::BufWriter::new(File::create(&path)?);
    let pose = |v: &serde_json::Value| format!("pos {} heading_turns {} speed {}", v["position"], v["heading"], v["speed"]);
    writeln!(out, "# wts-baseline frame log v1")?;
    writeln!(out, "# spot {} | {} | {}", spot.id, spot.name, spot.kind)?;
    writeln!(out, "# start {},{},{} forward {},{} heading_deg {:.1}", spot.pos[0], spot.pos[1], spot.pos[2], spot.forward[0], spot.forward[1], spot.heading_deg())?;
    writeln!(out, "# camera {cam} (bridge button, pressed before the warm-up), window {size}")?;
    writeln!(out, "# load {load_s:.1} s from the game process start to the first telemetry frame with the truck placed (state polled every 0.1 s)")?;
    writeln!(out, "# truck before: {}", pose(&before))?;
    writeln!(out, "# truck after: {}", pose(&after))?;
    let sim = |v: &serde_json::Value| v["simulation_us"].as_u64().unwrap_or(0);
    writeln!(out, "# game simulation time advanced {:.3} s during the capture", (sim(&after) - sim(&before)) as f64 / 1e6)?;
    writeln!(out, "# source: rw-bridge status.frames (SCS telemetry frame counter), polled {polls} times in {:.3} s = one poll per {:.0} us", took.as_secs_f64(), took.as_micros() as f64 / polls as f64)?;
    writeln!(out, "# locked_fps {LOCKED}: one step of the counter is 1/60 s of game time = {:.3} rendered frames", LOCKED * STEP_S)?;
    writeln!(out, "# columns: t_us since capture start, frame counter")?;
    for (t, f) in &rows {
        writeln!(out, "{t},{f}")?;
    }
    out.flush()?;
    eprintln!("  wrote {} ({} lines)", path.display(), rows.len());
    Ok(path)
}

/// Copies the last screenshot and the game's config out of the test home.
fn keep_outputs(report: &Path, home: &Path, run_dir: &Path, id: &str) -> Result<()> {
    let shots = home.join("American Truck Simulator").join("screenshot");
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&shots)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "png")).collect())
        .unwrap_or_default();
    pngs.sort();
    if let Some(last) = pngs.last() {
        std::fs::copy(last, run_dir.join("shots").join(format!("{id}.png")))?;
    } else {
        eprintln!("  no screenshot in {}", shots.display());
    }
    // One game at a time uses this home, so the pictures of this spot can go.
    for p in pngs {
        let _ = std::fs::remove_file(p);
    }
    let cfg = home.join("American Truck Simulator").join("config.cfg");
    if cfg.is_file() {
        std::fs::copy(&cfg, run_dir.join("config.cfg"))?;
    }
    if !report.is_file() {
        eprintln!("  rw-run wrote no report");
    }
    Ok(())
}

// ---------------------------------------------------------------- statistics

struct Stats {
    frames: usize,
    merged: usize,
    seconds: f64,
    mean: f64,
    min: f64,
    p50: f64,
    p95: f64,
    p99: f64,
    max: f64,
    poll_us: Option<f64>,
    load_s: Option<f64>,
    /// Rendered frames per line of the log (1 for a per-frame log).
    per_row: f64,
    /// The longest block, whole (ms): no single frame in the log took longer.
    worst_block: f64,
}

impl Stats {
    fn of_log(path: &Path) -> Result<Stats> {
        let text = std::fs::read_to_string(path).with_context(|| format!("log {}", path.display()))?;
        let mut poll_us = None;
        let mut load_s = None;
        let mut per_row = 1.0;
        let mut rows: Vec<(u64, u64)> = Vec::new();
        for line in text.lines() {
            if let Some(c) = line.strip_prefix('#') {
                if let Some(rest) = c.trim_start().strip_prefix("locked_fps ") {
                    let n: f64 = rest.split(':').next().and_then(|v| v.trim().parse().ok()).context("locked_fps line")?;
                    per_row = n * STEP_S;
                }
                if let Some(rest) = c.trim_start().strip_prefix("load ") {
                    load_s = rest.split_whitespace().next().and_then(|v| v.parse().ok());
                }
                if let Some(i) = c.find("one poll per ") {
                    poll_us = c[i + 13..].split_whitespace().next().and_then(|v| v.parse().ok());
                }
                continue;
            }
            let (t, f) = line.split_once(',').with_context(|| format!("bad line {line}"))?;
            rows.push((t.parse()?, f.parse()?));
        }
        if rows.len() < 3 {
            bail!("{}: fewer than two frames", path.display());
        }
        let mut ms = Vec::with_capacity(rows.len());
        let mut merged = 0;
        let mut worst_block = 0f64;
        for pair in rows.windows(2) {
            let k = (pair[1].1 - pair[0].1).max(1);
            let block = (pair[1].0 - pair[0].0) as f64 / 1000.0 / k as f64;
            worst_block = worst_block.max(block);
            merged += (k - 1) as usize;
            for _ in 0..k {
                ms.push(block / per_row);
            }
        }
        let rendered = ms.len() as f64 * per_row;
        let seconds = (rows[rows.len() - 1].0 - rows[0].0) as f64 / 1e6;
        ms.sort_by(|a, b| a.total_cmp(b));
        // Nearest rank.
        let pct = |p: f64| ms[((p / 100.0 * ms.len() as f64).ceil() as usize).clamp(1, ms.len()) - 1];
        Ok(Stats {
            frames: rendered.round() as usize,
            merged,
            seconds,
            mean: seconds * 1000.0 / rendered,
            min: ms[0],
            p50: pct(50.0),
            p95: pct(95.0),
            p99: pct(99.0),
            max: ms[ms.len() - 1],
            poll_us,
            load_s,
            per_row,
            worst_block,
        })
    }

    fn header() -> &'static str {
        "spot                      secs  frames  merged  mean ms   p50 ms   p95 ms   p99 ms   max ms   min ms  mean fps  max fps  worst block ms  frames/row  load s"
    }

    fn row(&self, name: &str) -> String {
        let name = Path::new(name).file_name().map_or(name.to_string(), |n| n.to_string_lossy().replace(".frames.csv", ""));
        format!(
            "{name:24} {:5.1} {:7} {:7} {:8.3} {:8.3} {:8.3} {:8.3} {:8.3} {:8.3} {:9.1} {:8.1} {:15.2} {:11.3} {:7}",
            self.seconds,
            self.frames,
            self.merged,
            self.mean,
            self.p50,
            self.p95,
            self.p99,
            self.max,
            self.min,
            1000.0 / self.mean,
            1000.0 / self.min,
            self.worst_block,
            self.per_row,
            self.load_s.map_or("-".into(), |l| format!("{l:.1}"))
        )
    }
}

// ---------------------------------------------------------------- report

/// Config lines worth quoting: display mode, vsync and caps, scaling, the quality settings.
const CONFIG_KEYS: &[&str] = &[
    "r_mode_width", "r_mode_height", "r_mode_refresh", "r_fullscreen", "r_vsync", "r_scale_x", "r_scale_y", "r_aa", "r_ssao", "r_dof", "r_sunshafts",
    "r_normal_maps", "r_texture_detail", "r_anisotropy_factor", "r_sun_shadow_quality", "r_sun_shadow_texture_size", "r_fake_shadows",
    "r_interior_shadow", "r_cloud_shadows", "r_light_flares", "r_color_correction", "r_mirror_group", "r_mirror_view_distance",
    "r_mirror_scale_x", "r_mirror_scale_y", "r_deferred_mirrors", "g_reflection", "g_reflection_scale", "g_grass_density", "g_veg_detail",
    "g_traffic", "g_pedestrian", "g_lod_factor_traffic", "g_lod_factor_parked", "g_lod_factor_pedestrian", "g_light_distance_factor",
    "g_light_span_factor", "g_hq_3d_scale",
];

fn report(mut args: Vec<String>) -> Result<()> {
    let file = spots(&take(&mut args, "--spots").context("--spots FILE")?)?;
    let out = take(&mut args, "--out").context("--out FILE")?;
    // Each section: TITLE=RUN_DIR=NAME, NAME being how the run folder is written in the document.
    let mut sections = Vec::new();
    while let Some(s) = take(&mut args, "--section") {
        let mut it = s.splitn(3, '=');
        let (Some(title), Some(dir), Some(shown)) = (it.next(), it.next(), it.next()) else { bail!("--section TITLE=RUN_DIR=NAME") };
        sections.push((title.to_string(), PathBuf::from(dir), shown.to_string()));
    }
    if sections.is_empty() {
        bail!("report needs at least one --section TITLE=RUN_DIR=NAME");
    }
    let mut md = String::new();
    md.push_str("# Real-game frame-time baseline (ATS)\n\n");
    md.push_str("Written by `wts-baseline report`; do not edit by hand. Every number here is measured.\n\n");
    md.push_str("## Method and what the numbers are\n\n");
    md.push_str(&format!(
        "- The game runs through Roadwright's `rw-run` (preview of the stock map, `--start` on a road, hidden desktop, muted, its own home). The truck stands still; the view is the chase camera (bridge button `cam2`).\n\
         - Time source: the `rw-bridge` telemetry frame counter, polled about 10,000 times a second and stamped with the tool's own clock. That counter steps once per 1/60 s of game time, not once per rendered frame. With `t_locked_fps {LOCKED}` each rendered frame is exactly 1/{LOCKED} s of game time, so one step is exactly {:.2} rendered frames.\n\
         - So **Mean ms and Mean fps are exact** (capture time / rendered frames), while **p50, p95, p99 and Max are of {:.2}-frame block averages**, not of single frames. A single slow frame is diluted inside its block. **Worst block ms** is the whole time of the slowest block: no single frame took longer than that.\n\
         - Not a per-frame log. The present-level tool for that (PresentMon 2.3.0, already on this PC) fails without an elevated shell (`failed to start trace session: access denied`), and the game has no per-frame log of its own. The bridge counter is per frame only with `t_locked_fps 60`, which also caps the game at 60 fps (measured 59.8).\n\
         - Uncapped: `r_vsync 0`, `t_limit_fps 1000`, `t_limit_fps_inactive 1000` and the lock at {LOCKED}, all far above the rates measured. Side effect of the lock: game time runs slower than the clock (rate / {LOCKED}), so traffic and animation move in slow motion.\n\
         - Load s: from the game process start (`rw-run`'s pid line) to the first telemetry frame with the truck placed, state polled every 0.1 s. Every launch was a warm start (the game had already run on this PC the same day, files in the OS cache).\n\
         - Heading: 0 north (-Z), 90 east (+X). Positions are world metres (x east, y up, z south).\n",
        LOCKED * STEP_S,
        LOCKED * STEP_S
    ));
    for (title, run_dir, shown) in &sections {
        md.push_str(&format!("\n## {title}\n\n"));
        md.push_str("| Spot | Position (x, y, z) | Heading | Load s | Secs | Frames | Mean ms | Mean fps | p50 ms | p95 ms | p99 ms | Max ms | Worst block ms |\n");
        md.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        let mut logs = String::new();
        let mut poll: Vec<f64> = Vec::new();
        for s in &file.spots {
            let log = run_dir.join("logs").join(format!("{}.frames.csv", s.id));
            let Ok(st) = Stats::of_log(&log) else { continue };
            md.push_str(&format!(
                "| {} (`{}`) | {:.1}, {:.1}, {:.1} | {:.1} | {} | {:.1} | {} | {:.3} | {:.1} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2} |\n",
                s.name,
                s.id,
                s.pos[0],
                s.pos[1],
                s.pos[2],
                s.heading_deg(),
                st.load_s.map_or("-".into(), |l| format!("{l:.1}")),
                st.seconds,
                st.frames,
                st.mean,
                1000.0 / st.mean,
                st.p50,
                st.p95,
                st.p99,
                st.max,
                st.worst_block
            ));
            logs.push_str(&format!("- `{shown}/logs/{}.frames.csv`, picture `{shown}/shots/{}.png`\n", s.id, s.id));
            poll.extend(st.poll_us);
        }
        let mean_poll = poll.iter().sum::<f64>() / poll.len().max(1) as f64;
        md.push_str(&format!("\nPolled once per {mean_poll:.0} us on average: each block time is good to that, which is under 1 % of a block.\n"));
        if let Ok(notes) = std::fs::read_to_string(run_dir.join("notes.md")) {
            md.push('\n');
            md.push_str(notes.trim_end());
            md.push('\n');
        }
        md.push_str("\nSettings:\n\n");
        if let Ok(sys) = std::fs::read_to_string(run_dir.join("system.txt")) {
            for l in sys.lines().filter(|l| !l.trim().is_empty()) {
                md.push_str(&format!("- {l}\n"));
            }
        }
        md.push_str(&format!("\nLines of `{shown}/config.cfg` as the game left it after the last run:\n\n```\n"));
        let cfg = std::fs::read_to_string(run_dir.join("config.cfg")).unwrap_or_default();
        for key in CONFIG_KEYS {
            if let Some(l) = cfg.lines().find(|l| l.starts_with(&format!("uset {key} "))) {
                md.push_str(l.trim_end());
                md.push('\n');
            }
        }
        // Anything that looks like a frame cap, whatever its name.
        for l in cfg.lines().filter(|l| l.starts_with("uset t_l") || l.starts_with("uset g_fps")) {
            md.push_str(l.trim_end());
            md.push('\n');
        }
        md.push_str("```\n\nRaw logs (gitignored, on this PC only; `wts-baseline summarize <log>` prints the same numbers):\n\n");
        md.push_str(&logs);
    }
    std::fs::write(&out, md)?;
    println!("wrote {out}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_split_merged_frames() {
        let dir = std::env::temp_dir().join(format!("wts-baseline-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x.frames.csv");
        std::fs::write(&p, "# one poll per 100 us\n0,10\n4000,11\n8000,12\n20000,14\n").unwrap();
        let s = Stats::of_log(&p).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((s.frames, s.merged), (4, 1));
        assert_eq!(s.mean, 5.0);
        assert_eq!((s.min, s.p50, s.max), (4.0, 4.0, 6.0));
        assert_eq!(s.poll_us, Some(100.0));
        assert_eq!((s.per_row, s.worst_block), (1.0, 6.0));
    }

    #[test]
    fn frame_counter_is_read_from_a_status_line() {
        assert_eq!(number_after("{\"reply\":\"status\",\"frames\":1234,\"hooks\":[]}", "\"frames\":"), Some(1234));
    }

    #[test]
    fn heading_follows_the_forward_vector() {
        let s = Spot { id: String::new(), name: String::new(), kind: String::new(), pos: [0.0; 3], forward: [1.0, 0.0] };
        assert_eq!(s.heading_deg(), 90.0);
    }
}
