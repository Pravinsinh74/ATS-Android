//! `wts-baseline drive-compare`: the yardstick for truck tuning. Prints, for every script
//! both sides recorded, how far our curve is from the stock curve.
//!
//! ```text
//! wts-baseline drive-compare [--stock bench/drive/stock] [--ours bench/drive/ours]
//!                            [--label NAME]... [--all] [--cold SCRIPT=LABEL]... [--tol 2.5]
//! ```
//!
//! With no `--label` it compares `default`; `--all` adds every setting label the stock side
//! has. Per script: the speed error over time (root mean square and largest, mph, at the same
//! time since the start of each part of the script), every milestone of `script::metrics`
//! with its difference, and the gear changes of both sides with their times. A milestone
//! further from stock than `--tol` percent is marked `<<`. The stock default run of the two
//! braking scripts is the cold one of each (`default-cold-a`, `default-cold-b`) unless
//! `--cold` says otherwise; `docs/bench-drive.md` says why.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::script::{Curve, MPH, Sample, Script, metrics, phase, shifts};
use crate::take;

fn load(dir: &Path, label: &str, script: Script) -> Option<Curve> {
    Curve::read(&dir.join(label).join(format!("{}.csv.gz", script.name()))).ok()
}

/// (root mean square, largest, time of the largest) of ours minus stock, mph, over one phase,
/// at the same time since the phase began. Stock is read between its two nearest ticks, so its
/// missed telemetry frames do not shift anything. Only the time both sides spent in the phase counts.
fn speed_error(stock: &[Sample], ours: &[Sample], ph: u8) -> Option<(f64, f64, f64)> {
    let a: Vec<&Sample> = stock.iter().filter(|s| s.phase == ph).collect();
    let b: Vec<&Sample> = ours.iter().filter(|s| s.phase == ph).collect();
    let (a0, b0) = (a.first()?.t, b.first()?.t);
    let (mut sum, mut n, mut worst, mut worst_t) = (0.0f64, 0u32, 0.0f64, 0.0f64);
    let mut j = 0;
    for x in &b {
        let t = x.t - b0;
        while j + 1 < a.len() && a[j + 1].t - a0 < t {
            j += 1;
        }
        let Some(hi) = a.get(j + 1) else { break };
        let lo = a[j];
        let k = ((t - (lo.t - a0)) / (hi.t - lo.t).max(1e-9)).clamp(0.0, 1.0);
        let d = (x.speed - (lo.speed + (hi.speed - lo.speed) * k)) / MPH;
        sum += d * d;
        n += 1;
        if d.abs() > worst.abs() {
            (worst, worst_t) = (d, t);
        }
    }
    (n > 0).then(|| ((sum / f64::from(n)).sqrt(), worst, worst_t))
}

fn shift_line(c: &Curve) -> String {
    let s = shifts(&c.samples);
    if s.is_empty() {
        return "none".into();
    }
    s.iter().map(|x| format!("{}>{} {:.1}s {:.1}mph {:.0}rpm", x.from, x.to, x.t, x.speed_mph, x.rpm)).collect::<Vec<_>>().join("; ")
}

pub fn main(mut args: Vec<String>) -> Result<()> {
    let stock = PathBuf::from(take(&mut args, "--stock").unwrap_or_else(|| "bench/drive/stock".into()));
    let ours = PathBuf::from(take(&mut args, "--ours").unwrap_or_else(|| "bench/drive/ours".into()));
    let tol: f64 = take(&mut args, "--tol").map_or(Ok(2.5), |s| s.parse())?;
    let mut cold: Vec<(String, String)> = vec![("brake_full".into(), "default-cold-a".into()), ("brake_half".into(), "default-cold-b".into())];
    while let Some(r) = take(&mut args, "--cold") {
        let (a, b) = r.split_once('=').context("--cold SCRIPT=LABEL")?;
        cold.retain(|(s, _)| s != a);
        cold.push((a.to_string(), b.to_string()));
    }
    let mut labels = Vec::new();
    while let Some(l) = take(&mut args, "--label") {
        labels.push(l);
    }
    if labels.is_empty() {
        labels.push("default".to_string());
    }
    if let Some(i) = args.iter().position(|a| a == "--all") {
        args.remove(i);
        let mut found: Vec<String> = std::fs::read_dir(&stock)
            .with_context(|| stock.display().to_string())?
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|l| !l.starts_with("default"))
            .collect();
        found.sort();
        labels.extend(found);
    }
    let (mut outside, mut total) = (0u32, 0u32);
    for label in &labels {
        for script in Script::ALL {
            let stock_label = if label == "default" { cold.iter().find(|(s, _)| s == script.name()).map_or("default", |(_, l)| l.as_str()) } else { label.as_str() };
            let (Some(a), Some(b)) = (load(&stock, stock_label, script), load(&ours, label, script)) else { continue };
            println!("== {label} / {}  (stock run: {stock_label})", script.name());
            for (name, ph) in [("run-up", phase::RUN), ("manoeuvre", phase::ACT)] {
                // The run-up of `accel` is its manoeuvre; the others' run-ups repeat it to 60 mph.
                if let Some((rms, worst, at)) = speed_error(&a.samples, &b.samples, ph) {
                    println!("  speed error, {name:9}  rms {rms:6.2} mph   largest {worst:+6.2} mph at {at:5.1} s");
                }
            }
            let (ma, mb) = (metrics(script, &a.samples), metrics(script, &b.samples));
            for m in &ma {
                let y = mb.iter().find(|o| o.name == m.name).and_then(|o| o.value);
                let f = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.*}", m.digits));
                let pct = match (m.value, y) {
                    (Some(x), Some(y)) if x.abs() > 1e-9 => Some((y - x) / x * 100.0),
                    (Some(x), Some(y)) if (y - x).abs() < 1e-9 => Some(0.0),
                    _ => None,
                };
                let mark = match pct {
                    Some(p) => {
                        total += 1;
                        if p.abs() > tol {
                            outside += 1;
                            " <<"
                        } else {
                            ""
                        }
                    }
                    None => "",
                };
                println!("  {:44} {:>9} {:>9} {:>8} {}{mark}", m.name, f(m.value), f(y), pct.map_or("-".into(), |p| format!("{p:+.1}%")), m.unit);
            }
            println!("  gears stock: {}", shift_line(&a));
            println!("  gears ours:  {}", shift_line(&b));
        }
    }
    println!("{outside} of {total} numbers further than {tol} % from stock");
    Ok(())
}
