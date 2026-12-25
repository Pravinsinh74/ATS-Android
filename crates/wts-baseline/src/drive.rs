//! `wts-baseline drive-mod | drive`: the fixed driving scripts in the real game.
//!
//! ```text
//! wts-baseline drive-mod --out MOD [--game DIR] [--truck kenworth.w900] [--chassis 6x4_mid]
//!                        [--engine isx15_550] [--transmission 18_speed_retarder]
//! wts-baseline drive --runner RW-RUN.EXE --repo ROADWRIGHT --mod MOD --run-dir DIR --out DIR
//!                    --label NAME --start x,y,z,fx,fz [--strip 1900] [--scripts a,b,...]
//!                    [--set cvar=value]... [--console LINE]... [--secs 560] [--probe SECS]
//! ```
//!
//! `drive-mod` writes a start mod for the game's preview mode: the stock map header (so
//! `rw-run --start` can place the truck) and a `vehicle.sui` that is the game's own preview
//! truck file with the chassis, engine and transmission lines pointed at the parts asked for.
//! Both are read from the player's install when the command runs; nothing of them is kept
//! in the repository.
//!
//! `drive` starts the game through `rw-run` (hidden, muted, its own home), takes the bridge
//! pipe and runs each script of `script.rs`:
//! - Telemetry: the bridge's `state` (SCS telemetry SDK channels), polled about 2,000 times a
//!   second; one line of the curve per telemetry frame. The game runs with `t_locked_fps 60`,
//!   so every rendered frame is one simulation step of 1/60 s whatever the machine load.
//! - Inputs: the bridge's `controls` (SCS input SDK axes `aforward`, `abackward`, `steering`),
//!   sent every frame. A phase of the curve starts on the frame the game reports the new pedal
//!   values as its input (`truck.input.*`), so the pipe delay (one or two frames) is not in
//!   the numbers.
//! - On a straight the steering keeps the lane: steer left = 0.01 x metres right of the line
//!   + 0.5 x radians right of the line, at most 0.15.
//! - Settings are the game's own console variables, set through the bridge's `console` after
//!   the map has loaded, each followed by a query so the game log shows the value in use.
//! - Between scripts the truck goes back to the start with the game's `cheat teleport`.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use wts_formats::vfs::Vfs;

use crate::script::{Cmd, Curve, Obs, Runner, Sample, Script, metrics, phase, shifts};
use crate::{GAME, Pipe, take};

// ---------------------------------------------------------------- start mod

pub fn make_mod(mut args: Vec<String>) -> Result<()> {
    let out = PathBuf::from(take(&mut args, "--out").context("--out MOD")?);
    let game = take(&mut args, "--game").unwrap_or_else(|| GAME.into());
    let truck = take(&mut args, "--truck").unwrap_or_else(|| "kenworth.w900".into());
    let chassis = take(&mut args, "--chassis").unwrap_or_else(|| "6x4_mid".into());
    let engine = take(&mut args, "--engine").unwrap_or_else(|| "isx15_550".into());
    let transmission = take(&mut args, "--transmission").unwrap_or_else(|| "18_speed_retarder".into());
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;

    let source = format!("def/initial_save/preview/{}.sui", truck.replace('.', "_"));
    let text = String::from_utf8_lossy(&vfs.read(&source).with_context(|| source.clone())?).into_owned();
    let base = format!("/def/vehicle/truck/{truck}");
    // The parts a definition file names as its defaults (`defaults[]: "path"`).
    let defaults = |file: &str| -> Vec<String> {
        let text = vfs.read(file.trim_start_matches('/')).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        text.lines().filter_map(|l| l.trim().strip_prefix("defaults[]:").map(|p| p.trim().trim_matches('"').to_string())).collect()
    };
    // The preview file can name a cabin or interior the game no longer ships: take the chassis's default cabin and that cabin's default interior.
    let cabin = defaults(&format!("{base}/chassis/{chassis}.sii")).into_iter().find(|p| p.contains("/cabin/"));
    let interior = cabin.as_deref().and_then(|c| defaults(c).into_iter().find(|p| p.contains("/interior/")));
    let mut lines: Vec<String> = Vec::new();
    let mut unit = String::new();
    let mut missing: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some((_, rest)) = t.split_once(':').filter(|_| t.ends_with('{') && !t.starts_with("//")) {
            unit = rest.trim_end_matches('{').trim().to_string();
        }
        let mut line = line.to_string();
        if let Some(path) = t.strip_prefix("data_path:").map(|p| p.trim().trim_matches('"').to_string()) {
            let path = if path.contains("/chassis/") {
                format!("{base}/chassis/{chassis}.sii")
            } else if path.contains("/engine/") {
                format!("{base}/engine/{engine}.sii")
            } else if path.contains("/transmission/") {
                format!("{base}/transmission/{transmission}.sii")
            } else if path.contains("/cabin/") && !vfs.contains(path.trim_start_matches('/')) {
                cabin.clone().unwrap_or(path)
            } else if path.contains("/interior/") && !vfs.contains(path.trim_start_matches('/')) {
                interior.clone().unwrap_or(path)
            } else {
                path
            };
            if !vfs.contains(path.trim_start_matches('/')) {
                missing.push((unit.clone(), path.clone()));
            }
            line = format!(" data_path: \"{path}\"");
        }
        lines.push(line);
    }
    for (unit, path) in &missing {
        ensure!(!["chassis", "engine", "transm"].iter().any(|p| unit.ends_with(p)), "{path} is not in the install");
        eprintln!("left out {unit}: {path} is not in the install");
    }
    // Drop the units whose file is missing, and their entries in the truck's list.
    let mut kept = String::new();
    let mut skipping = false;
    for line in &lines {
        let t = line.trim();
        if missing.iter().any(|(u, _)| t.ends_with('{') && t.trim_end_matches('{').trim().ends_with(&format!(": {u}"))) {
            skipping = true;
        }
        let listed = missing.iter().any(|(u, _)| t.strip_prefix("accessories[]:").is_some_and(|r| r.trim() == u));
        if !skipping && !listed {
            kept.push_str(line);
            kept.push('\n');
        }
        if skipping && t == "}" {
            skipping = false;
        }
    }
    let preview = out.join("def/initial_save/preview");
    std::fs::create_dir_all(&preview)?;
    std::fs::write(preview.join("vehicle.sui"), kept)?;
    std::fs::create_dir_all(out.join("map"))?;
    std::fs::write(out.join("map/usa.mbd"), vfs.read("map/usa.mbd").context("map/usa.mbd")?)?;
    println!("wrote {}: {truck}, chassis {chassis}, engine {engine}, transmission {transmission}, cabin {}, interior {} (from {source}, {} parts left out)", out.display(), cabin.as_deref().unwrap_or("as the preview file"), interior.as_deref().unwrap_or("as the preview file"), missing.len());
    Ok(())
}

// ---------------------------------------------------------------- the game side

struct Line {
    origin: [f64; 2],
    dir: [f64; 2],
}

impl Line {
    /// Metres along the line and to its right.
    fn place(&self, p: [f64; 2]) -> (f64, f64) {
        let (x, z) = (p[0] - self.origin[0], p[1] - self.origin[1]);
        (x * self.dir[0] + z * self.dir[1], -x * self.dir[1] + z * self.dir[0])
    }

    /// Radians the truck points to the right of the line. `heading` is in turns, 0 north (-Z), 0.25 west.
    fn yaw(&self, heading: f64) -> f64 {
        let a = heading * std::f64::consts::TAU;
        let (fx, fz) = (-a.sin(), -a.cos());
        (-fx * self.dir[1] + fz * self.dir[0]).atan2(fx * self.dir[0] + fz * self.dir[1])
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn console(pipe: &mut Pipe, line: &str) -> Result<()> {
    let reply = pipe.ask(&format!("{}\n", serde_json::json!({ "cmd": "console", "line": line })))?.to_string();
    ensure!(reply.contains("\"ok\""), "console `{line}`: {reply}");
    Ok(())
}

fn controls(pipe: &mut Pipe, steer_right: f64, throttle: f32, brake: f32) -> Result<()> {
    pipe.ask(&format!("{}\n", serde_json::json!({ "cmd": "controls", "steering": steer_right, "throttle": throttle, "brake": brake, "hold_ms": 1500 })))?;
    Ok(())
}

/// The next telemetry frame after `last`.
fn next_frame(pipe: &mut Pipe, last: u64) -> Result<Value> {
    let t = Instant::now();
    loop {
        let v = pipe.state()?;
        if v["frame"].as_u64().unwrap_or(0) != last {
            return Ok(v);
        }
        ensure!(t.elapsed() < Duration::from_secs(20), "no new telemetry frame for 20 s (frame {last})");
        std::thread::sleep(Duration::from_micros(400));
    }
}

/// Keeps every pedal up for `secs` of wall time. Not the brake: at a standstill the game's default
/// shifting mode takes it as "reverse". Also keeps the bridge from applying its own brake when unfed.
fn hold(pipe: &mut Pipe, secs: f64) -> Result<Value> {
    let t = Instant::now();
    loop {
        controls(pipe, 0.0, 0.0, 0.0)?;
        let v = pipe.state()?;
        if t.elapsed().as_secs_f64() >= secs {
            return Ok(v);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

struct Recorded {
    samples: Vec<Sample>,
    missed_frames: u64,
    /// Frames between a phase's command and the game reporting it as input, worst case.
    worst_delay: u32,
    off_pavement: u64,
    max_side: f64,
}

fn run_script(pipe: &mut Pipe, script: Script, line: &Line, strip: f64, neutral_line: &str, mut wheels: Option<&mut String>) -> Result<Recorded> {
    let mut runner = Runner::new(script, strip);
    let first = pipe.state()?;
    let (t0, mut last_frame) = (first["simulation_us"].as_u64().unwrap_or(0), first["frame"].as_u64().unwrap_or(0));
    let along0 = line.place([f(&first["position"][0]), f(&first["position"][2])]).0;
    let mut rec = Recorded { samples: Vec::with_capacity(20_000), missed_frames: 0, worst_delay: 0, off_pavement: 0, max_side: 0.0 };
    // The phase the game has taken up, the command that belongs to the next one, and how long it has been waited for.
    let mut seen_phase = phase::SETTLE;
    let mut waiting: Option<(Cmd, u32)> = None;
    let mut last_cmd = Cmd::default();
    let mut in_neutral = false;
    loop {
        let v = next_frame(pipe, last_frame)?;
        let frame = v["frame"].as_u64().unwrap_or(0);
        rec.missed_frames += frame.saturating_sub(last_frame + 1);
        last_frame = frame;
        ensure!(v["paused"].as_bool() != Some(true), "the game paused during {}", script.name());
        let t = (v["simulation_us"].as_u64().unwrap_or(0).saturating_sub(t0)) as f64 / 1e6;
        let speed = f(&v["speed"]);
        let (along, side) = line.place([f(&v["position"][0]), f(&v["position"][2])]);
        let yaw = line.yaw(f(&v["heading"]));
        let Some(cmd) = runner.step(&Obs { t, speed, along: along - along0 }) else { break };

        // The bridge's steering axis is positive to the right (measured: -0.05 turned the truck left).
        let steer = if cmd.steer_right != 0.0 { f64::from(cmd.steer_right) } else { -(0.01 * side + 0.5 * yaw).clamp(-0.15, 0.15) };
        controls(pipe, steer, cmd.throttle, cmd.brake)?;
        if let Some(button) = cmd.press {
            pipe.ask(&format!("{}
", serde_json::json!({ "cmd": "press", "input": button })))?;
        }
        // The bridge has no gear input: neutral is reached with a console line (see `--neutral`).
        if cmd.neutral && !in_neutral {
            console(pipe, neutral_line)?;
            in_neutral = true;
        }
        if let Some(w) = wheels.as_deref_mut() {
            use std::fmt::Write as _;
            let list = |v: &Value| v.as_array().map(|a| a.iter().map(|x| format!("{:.4}", f(x))).collect::<Vec<_>>().join(",")).unwrap_or_default();
            // The last three columns need a bridge that passes `truck.brake.temperature` (they read 0 from one that does not).
            let _ = writeln!(w, "{t:.4},{},{speed:.4},{},{},{:.3},{:.3},{}", cmd.phase, list(&v["wheel_spin"]), list(&v["wheel_deflection"]), f(&v["brake_temperature"]), f(&v["effective"]["brake"]), v["game_time_min"].as_u64().unwrap_or(0));
        }

        // A phase begins in the curve when the game shows its pedals as input.
        if cmd.phase != seen_phase {
            let (_, waited) = waiting.get_or_insert((cmd, 0));
            let arrived = (f(&v["input"]["throttle"]) - f64::from(cmd.throttle)).abs() < 0.02 && (f(&v["input"]["brake"]) - f64::from(cmd.brake)).abs() < 0.02;
            // A phase that keeps the pedals where they were (the turn's steering) starts with its command.
            let same_pedals = (last_cmd.throttle - cmd.throttle).abs() < 0.02 && (last_cmd.brake - cmd.brake).abs() < 0.02;
            // A steering phase starts when the game shows the steering as input.
            let steered = cmd.steer_right == 0.0 || (f(&v["input"]["steering"]).abs() - f64::from(cmd.steer_right).abs()).abs() < 0.02;
            if ((arrived || same_pedals) && steered) || *waited > 30 {
                rec.worst_delay = rec.worst_delay.max(*waited);
                seen_phase = cmd.phase;
                waiting = None;
            } else {
                *waited += 1;
            }
        }
        last_cmd = cmd;
        let on_ground = v["wheel_on_ground"].as_array();
        let substances = v["substances"].as_array();
        if let (Some(g), Some(w), Some(names)) = (on_ground, v["wheel_substance"].as_array(), substances) {
            let off = g.iter().zip(w).any(|(on, s)| {
                on.as_bool() == Some(true) && names.get(s.as_u64().unwrap_or(0) as usize).and_then(Value::as_str).is_some_and(|n| !["road", "tarmac", "asphalt", "concrete"].iter().any(|p| n.contains(p)))
            });
            rec.off_pavement += u64::from(off);
        }
        rec.max_side = rec.max_side.max(side.abs());
        rec.samples.push(Sample {
            t,
            phase: seen_phase,
            speed,
            along: along - along0,
            side,
            gear: v["gear"].as_i64().unwrap_or(0) as i32,
            rpm: f(&v["engine_rpm"]),
            throttle: f(&v["effective"]["throttle"]),
            brake: f(&v["effective"]["brake"]),
            // The SDK's steering is positive to the left.
            steer: -f(&v["effective"]["steering"]),
            // SDK local frame: z points backward.
            accel: -f(&v["acceleration_local"][2]),
            yaw,
            pitch: f(&v["pitch"]) * std::f64::consts::TAU,
        });
        ensure!(rec.samples.len() < 60 * 900, "{} ran over 15 minutes of game time", script.name());
    }
    controls(pipe, 0.0, 0.0, 0.0)?;
    Ok(rec)
}

fn truck_attr<'a>(state: &'a Value, key: &str) -> &'a str {
    state["truck"].as_array().and_then(|a| a.iter().find(|kv| kv[0].as_str() == Some(key))).and_then(|kv| kv[1].as_str()).unwrap_or("?")
}

/// Lines of the game log that mention `word`, newest last.
fn log_lines(home: &Path, word: &str) -> Vec<String> {
    let text = std::fs::read(home.join("American Truck Simulator/game.log.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    text.lines().filter(|l| l.contains(word)).map(|l| l.trim().to_string()).collect()
}

pub fn drive(mut args: Vec<String>) -> Result<()> {
    let runner = PathBuf::from(take(&mut args, "--runner").context("--runner RW-RUN.EXE")?);
    let repo = take(&mut args, "--repo").context("--repo ROADWRIGHT")?;
    let start_mod = take(&mut args, "--mod").context("--mod MOD")?;
    let run_dir = PathBuf::from(take(&mut args, "--run-dir").context("--run-dir DIR")?);
    let out = PathBuf::from(take(&mut args, "--out").context("--out DIR")?);
    let label = take(&mut args, "--label").context("--label NAME")?;
    let start = take(&mut args, "--start").context("--start x,y,z,fx,fz")?;
    let strip: f64 = take(&mut args, "--strip").map_or(Ok(1900.0), |s| s.parse())?;
    let secs: u64 = take(&mut args, "--secs").map_or(Ok(560), |s| s.parse())?;
    let probe: Option<f64> = take(&mut args, "--probe").map(|s| s.parse()).transpose()?;
    // Console lines that put the gearbox in neutral for the neutral coast scripts, and back.
    let neutral = (take(&mut args, "--neutral").unwrap_or_else(|| "g_trans 1".into()), take(&mut args, "--neutral-back").unwrap_or_else(|| "g_trans 0".into()));
    // A folder for per-wheel spin and spring travel of every frame (not part of the curve files).
    let wheels_dir = take(&mut args, "--wheels").map(PathBuf::from);
    let scripts: Vec<Script> = match take(&mut args, "--scripts") {
        Some(list) => list.split(',').filter(|s| !s.is_empty()).map(|s| Script::parse(s).with_context(|| format!("no script named {s}"))).collect::<Result<_>>()?,
        None => Script::ALL.to_vec(),
    };
    let mut sets: Vec<(String, String)> = Vec::new();
    while let Some(kv) = take(&mut args, "--set") {
        let (k, v) = kv.split_once('=').with_context(|| format!("--set {kv}: cvar=value"))?;
        sets.push((k.to_string(), v.to_string()));
    }
    let mut lines: Vec<String> = Vec::new();
    while let Some(l) = take(&mut args, "--console") {
        lines.push(l);
    }
    ensure!(args.is_empty(), "unknown arguments {args:?}");
    let s: Vec<f64> = start.split(',').map(|p| p.trim().parse::<f64>()).collect::<Result<_, _>>().context("--start x,y,z,fx,fz")?;
    ensure!(s.len() == 5, "--start x,y,z,fx,fz");
    let norm = (s[3] * s[3] + s[4] * s[4]).sqrt();
    let line = Line { origin: [s[0], s[2]], dir: [s[3] / norm, s[4] / norm] };
    for p in [&run_dir, &PathBuf::from(&start_mod), &PathBuf::from(&repo), &runner] {
        ensure!(p.is_absolute(), "{} must be an absolute path", p.display());
    }
    let home = run_dir.join(format!("home-{label}"));
    std::fs::create_dir_all(run_dir.join("reports"))?;

    let mut c = Command::new(&runner);
    c.args(["launch", "--repo", &repo, "--mod", &start_mod, "--preview", "usa", "--bridge"])
        .arg("--home")
        .arg(&home)
        .args(["--start", &start])
        .args(["--secs", &secs.to_string(), "--settle", &secs.to_string()])
        .args(["--cfg", "r_mode_width=1280", "--cfg", "r_mode_height=720", "--cfg", "r_vsync=0"])
        // One simulation step of 1/60 s per rendered frame, whatever the load; no AI traffic.
        .args(["--cfg", "t_locked_fps=60", "--cfg", "t_limit_fps_inactive=1000", "--cfg", "g_traffic=0", "--cfg", "g_developer=1", "--cfg", "g_console=1"])
        .arg("--out")
        .arg(run_dir.join("reports").join(format!("{label}.json")));
    let mut child = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().with_context(|| format!("start {}", runner.display()))?;
    let mut pipe_name = None;
    let mut err = BufReader::new(child.stderr.take().context("stderr")?);
    let mut text = String::new();
    while err.read_line(&mut text)? > 0 {
        eprint!("  {text}");
        if let Some(i) = text.find(" pipe ") {
            pipe_name = Some(text[i + 6..].trim().to_string());
            break;
        }
        text.clear();
    }
    let drain = std::thread::spawn(move || {
        let mut l = String::new();
        while err.read_line(&mut l).is_ok_and(|n| n > 0) {
            eprint!("  {l}");
            l.clear();
        }
    });
    let result = match pipe_name {
        Some(name) => session(&name, &mut child, &home, &out, &label, &start, &line, strip, &scripts, &sets, &lines, probe, &neutral, wheels_dir.as_deref()),
        None => Err(anyhow::anyhow!("rw-run printed no pipe name")),
    };
    let status = child.wait()?;
    let _ = drain.join();
    eprintln!("  rw-run exit {status}");
    result
}

#[allow(clippy::too_many_arguments)]
fn session(
    pipe_name: &str,
    child: &mut std::process::Child,
    home: &Path,
    out: &Path,
    label: &str,
    start: &str,
    line: &Line,
    strip: f64,
    scripts: &[Script],
    sets: &[(String, String)],
    lines: &[String],
    probe: Option<f64>,
    neutral: &(String, String),
    wheels_dir: Option<&Path>,
) -> Result<()> {
    let t0 = Instant::now();
    let mut pipe = loop {
        match Pipe::open(pipe_name) {
            Ok(p) => break p,
            Err(_) if t0.elapsed() < Duration::from_secs(300) => {
                if child.try_wait()?.is_some() {
                    bail!("rw-run ended before the bridge pipe was free");
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => bail!("bridge pipe {pipe_name}: {e}"),
        }
    };
    loop {
        let v = pipe.state()?;
        let placed = v["position"][0].as_f64().is_some_and(|x| x != 0.0);
        if placed && v["frame"].as_u64().unwrap_or(0) > 300 && v["paused"].as_bool() == Some(false) {
            break;
        }
        ensure!(t0.elapsed() < Duration::from_secs(300), "the game never reached a driving truck: {v}");
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("  truck placed after {:.1} s", t0.elapsed().as_secs_f64());
    let result = (|| -> Result<()> {
        hold(&mut pipe, 4.0)?;
        console(&mut pipe, "rw_enable_cheats")?;
        for (k, v) in sets {
            console(&mut pipe, &format!("{k} {v}"))?;
            console(&mut pipe, k)?;
        }
        for l in lines {
            console(&mut pipe, l)?;
        }
        let mut state = hold(&mut pipe, 2.0)?;
        // Engine running, parking brake off.
        for _ in 0..3 {
            if state["engine_enabled"].as_bool() == Some(false) {
                pipe.ask("{\"cmd\":\"press\",\"input\":\"engine\"}\n")?;
            }
            if state["parking_brake"].as_bool() == Some(true) {
                pipe.ask("{\"cmd\":\"press\",\"input\":\"parkingbrake\"}\n")?;
            }
            state = hold(&mut pipe, 3.0)?;
        }
        ensure!(state["engine_enabled"].as_bool() == Some(true) && state["parking_brake"].as_bool() == Some(false), "engine on {}, parking brake {}", state["engine_enabled"], state["parking_brake"]);
        let status: Value = serde_json::from_str(pipe.ask("{\"cmd\":\"status\"}\n")?)?;
        let echoes: Vec<String> = sets.iter().filter_map(|(k, _)| log_lines(home, k).pop()).collect();
        for e in &echoes {
            eprintln!("  game log: {e}");
        }
        if let Some(secs) = probe {
            let v = hold(&mut pipe, secs)?;
            println!("status: {status}");
            println!("state: {v}");
            for l in lines {
                let word = l.split_whitespace().next().unwrap_or(l);
                for hit in log_lines(home, word).iter().rev().take(4).rev() {
                    println!("log [{word}]: {hit}");
                }
            }
        }
        let mut azimuth_form: Option<usize> = None;
        let p0 = [f(&state["position"][0]), f(&state["position"][1]), f(&state["position"][2])];
        for (i, &script) in scripts.iter().enumerate() {
            if i > 0 {
                // `cheat teleport X;Y;Z;A;E` also sets the heading. The unit and sense of A are not
                // documented, so the first teleport of a launch tries the forms until one fits.
                let target = (-line.dir[0]).atan2(-line.dir[1]);
                let forms: Vec<usize> = match azimuth_form {
                    Some(k) => vec![k],
                    None => (0..16).collect(),
                };
                let mut v = Value::Null;
                for k in forms {
                    let sign = if k & 1 == 0 { 1.0 } else { -1.0 };
                    let quarter = (k >> 2) as f64 * std::f64::consts::FRAC_PI_2;
                    let rad = sign * target + quarter;
                    let a = if k & 2 == 0 { rad } else { rad.to_degrees() };
                    console(&mut pipe, &format!("cheat teleport {};{};{};{a:.5};0", p0[0], p0[1] + 0.3, p0[2]))?;
                    v = hold(&mut pipe, if azimuth_form.is_some() { 6.0 } else { 2.5 })?;
                    if line.yaw(f(&v["heading"])).abs() < 0.05 {
                        if azimuth_form.is_none() {
                            eprintln!("  teleport heading form {k}: A = {a:.5} for a truck heading of {:.4} turns", f(&v["heading"]));
                            v = hold(&mut pipe, 4.0)?;
                        }
                        azimuth_form = Some(k);
                        break;
                    }
                }
                let (along, side) = line.place([f(&v["position"][0]), f(&v["position"][2])]);
                let yaw = line.yaw(f(&v["heading"]));
                ensure!(along.abs() < 30.0 && side.abs() < 3.0 && yaw.abs() < 0.1 && f(&v["speed"]).abs() < 0.1, "after the teleport the truck is {along:.1} m along, {side:.1} m right, {yaw:.3} rad off, {:.2} m/s", f(&v["speed"]));
            }
            eprintln!("  {} ...", script.name());
            let mut wheel_text = wheels_dir.map(|_| String::from("t_s,phase,speed_m_s,spin turns/s per wheel...,spring travel m per wheel...,brake temperature C,effective brake,game time min
"));
            let rec = run_script(&mut pipe, script, line, strip, &neutral.0, wheel_text.as_mut())?;
            if matches!(script, Script::CoastNeutral | Script::CoastNeutral30) {
                console(&mut pipe, &neutral.1)?;
                hold(&mut pipe, 1.0)?;
            }
            if let (Some(dir), Some(text)) = (wheels_dir, wheel_text) {
                std::fs::create_dir_all(dir.join(label))?;
                std::fs::write(dir.join(label).join(format!("{}.wheels.csv", script.name())), text)?;
            }
            let mut header: Vec<(String, String)> = vec![
                ("side".into(), "stock".into()),
                ("script".into(), script.name().into()),
                ("inputs".into(), script.inputs().into()),
                ("label".into(), label.into()),
                ("settings".into(), if sets.is_empty() { "defaults".into() } else { sets.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ") }),
                ("settings as the game log shows them".into(), echoes.join(" | ")),
                ("game".into(), format!("{} {}", status["game_id"].as_str().unwrap_or("?"), status["game_version"])),
                ("truck".into(), format!("{} {} ({})", truck_attr(&state, "brand"), truck_attr(&state, "name"), truck_attr(&state, "id"))),
                ("forward gears".into(), truck_attr(&state, "gears.forward").into()),
                ("differential ratio".into(), truck_attr(&state, "differential.ratio").into()),
                ("start".into(), start.into()),
                ("strip m".into(), format!("{strip}")),
                ("tick".into(), "1/60 s of game time per telemetry frame (t_locked_fps 60)".into()),
                ("frames".into(), format!("{} recorded, {} not seen by the poll", rec.samples.len(), rec.missed_frames)),
                ("input delay".into(), format!("at most {} frames between a command and the game showing it as input (not in the curve's phases)", rec.worst_delay)),
                ("lane".into(), format!("at most {:.2} m from the line; {} frames with a wheel off the pavement", rec.max_side, rec.off_pavement)),
                ("accel column".into(), "truck.local.acceleration.linear, forward".into()),
                ("order in the launch".into(), format!("{} of {}", i + 1, scripts.len())),
            ];
            let s = shifts(&rec.samples);
            header.push(("shifts".into(), s.iter().map(|x| format!("{}>{} at {:.2} s {:.1} mph {:.0} rpm", x.from, x.to, x.t, x.speed_mph, x.rpm)).collect::<Vec<_>>().join("; ")));
            let path = out.join(label).join(format!("{}.csv.gz", script.name()));
            let curve = Curve { header, samples: rec.samples };
            curve.write(&path)?;
            println!("{} / {}: {}", label, script.name(), path.display());
            for m in metrics(script, &curve.samples) {
                println!("  {:44} {}", m.name, m.value.map_or("-".into(), |v| format!("{v:.*} {}", m.digits, m.unit)));
            }
            println!("  shifts: {}", curve.get("shifts").unwrap_or(""));
            println!("  {}; {}; {}", curve.get("frames").unwrap_or(""), curve.get("input delay").unwrap_or(""), curve.get("lane").unwrap_or(""));
        }
        Ok(())
    })();
    // Ask the game to close; rw-run ends it at its own limit otherwise.
    let _ = controls(&mut pipe, 0.0, 0.0, 0.0);
    let _ = console(&mut pipe, "quit");
    drop(pipe);
    result
}
