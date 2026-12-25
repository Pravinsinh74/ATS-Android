//! Compares event windows of two recordings (stock capture, our `--sound-wav`) numerically.
//!
//! Per event and file: window RMS and peak (dB full scale), the rise over the quiet window before it
//! (dB), the onset (ms from the press to the first 10 ms frame that rises 6 dB over that quiet level and
//! stays above for 30 ms), and the dominant frequency (Hz, FFT peak 40 to 3000 Hz of the loudest 0.5 s)
//! with the spectral centroid. Clock sync: `--a-zero` and `--b-zero` are the file second of the script's
//! time 0 (stock: capture start sidecar versus the first press; ours: 0).
//!
//! `cargo run --release -p wts-audio --example wav_events -- --a stock.wav --a-zero S --b ours.wav
//!   --b-zero S --events "name:time:dur,name:time:dur,..." [--pre 1.0] [--search 0.6]`
//!
//! `--search S`: also tries shifting window b by up to +-S seconds is NOT done; instead the onset is
//! looked for from `time - search` so a sync error shows as a negative onset.

use anyhow::{Context, Result, bail};
use wts_audio::decode;

struct Clip {
    mono: Vec<f32>,
    rate: f32,
}

fn load(path: &str) -> Result<Clip> {
    let bytes = std::fs::read(path).with_context(|| path.to_string())?;
    let w = decode::wav(&bytes)?;
    // `w` is interleaved f32 or i16 per the decoder; take channel mean.
    let ch = w.channels as usize;
    let mono = w.data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
    Ok(Clip { mono, rate: w.rate as f32 })
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-7).log10()
}

fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (ur, ui) = (re[i + k], im[i + k]);
                let (xr, xi) = (re[i + k + len / 2], im[i + k + len / 2]);
                let (vr, vi) = (xr * cr - xi * ci, xr * ci + xi * cr);
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                let t = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = t;
            }
        }
        len <<= 1;
    }
}

/// (dominant Hz, centroid Hz) of the loudest 0.5 s inside `s`.
fn pitch(s: &[f32], rate: f32) -> (f32, f32) {
    let n = 32768usize; // 0.68 s at 48 kHz, 1.4 Hz bins
    if s.len() < 4096 {
        return (0.0, 0.0);
    }
    let hop = (rate * 0.25) as usize;
    let mut best = (0usize, -1.0f32);
    let mut i = 0;
    while i + 1 < s.len() {
        let e = rms(&s[i..(i + n).min(s.len())]);
        if e > best.1 {
            best = (i, e);
        }
        i += hop;
    }
    let seg = &s[best.0..(best.0 + n).min(s.len())];
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    for (k, x) in seg.iter().enumerate() {
        let hann = 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / seg.len() as f32).cos();
        re[k] = x * hann;
    }
    fft(&mut re, &mut im);
    let bin = rate / n as f32;
    let (lo, hi) = ((40.0 / bin) as usize, (3000.0 / bin) as usize);
    let (mut pk, mut pv, mut num, mut den) = (lo, 0.0f32, 0.0f32, 0.0f32);
    for k in lo..hi.min(n / 2) {
        let m = (re[k] * re[k] + im[k] * im[k]).sqrt();
        if m > pv {
            pv = m;
            pk = k;
        }
        num += m * k as f32 * bin;
        den += m;
    }
    (pk as f32 * bin, num / den.max(1e-9))
}

struct Row {
    bands: [f32; 4],
    rms_db: f32,
    peak_db: f32,
    rise_db: f32,
    onset_ms: f32,
    hz: f32,
    centroid: f32,
}

fn measure(c: &Clip, zero: f32, t: f32, dur: f32, pre: f32, search: f32) -> Option<Row> {
    let at = |s: f32| ((zero + s) * c.rate).max(0.0) as usize;
    let (a, b) = (at(t), at(t + dur));
    let p1 = at(t - search);
    let p0 = p1.saturating_sub((pre * c.rate) as usize);
    if b > c.mono.len() || p1 <= p0 {
        return None;
    }
    let quiet = rms(&c.mono[p0..p1]);
    let win = &c.mono[a..b];
    let peak = win.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    // Onset: 10 ms frames from t - search.
    let frame = (c.rate * 0.01) as usize;
    let thr = quiet * 2.0; // +6 dB
    let mut onset = f32::NAN;
    let mut i = at(t - search);
    while i + 4 * frame < b {
        let ok = (0..3).all(|k| rms(&c.mono[i + k * frame..i + (k + 1) * frame]) > thr.max(1e-5));
        if ok {
            onset = (i as f32 / c.rate - zero - t) * 1000.0;
            break;
        }
        i += frame;
    }
    let (hz, centroid) = pitch(win, c.rate);
    Some(Row { bands: bands(win, c.rate), rms_db: db(rms(win)), peak_db: db(peak), rise_db: db(rms(win)) - db(quiet), onset_ms: onset, hz, centroid })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let (Some(a), Some(b), Some(ev)) = (get("--a"), get("--b"), get("--events")) else {
        bail!("usage: wav_events --a stock.wav --a-zero S --b ours.wav --b-zero S --events name:t:dur,... [--pre 1.0] [--search 0.6]");
    };
    let az: f32 = get("--a-zero").map_or(0.0, |s| s.parse().unwrap_or(0.0));
    let bz: f32 = get("--b-zero").map_or(0.0, |s| s.parse().unwrap_or(0.0));
    let pre: f32 = get("--pre").map_or(1.0, |s| s.parse().unwrap_or(1.0));
    let search: f32 = get("--search").map_or(0.6, |s| s.parse().unwrap_or(0.6));
    let (ca, cb) = (load(&a)?, load(&b)?);
    println!("| event | file | rms dB | peak dB | rise dB | onset ms | Hz | centroid Hz | bands <120 / 120-500 / 500-2k / >2k dB |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for item in ev.split(',') {
        let p: Vec<&str> = item.split(':').collect();
        if p.len() != 3 {
            bail!("bad event {item}");
        }
        let (t, d): (f32, f32) = (p[1].parse()?, p[2].parse()?);
        for (tag, c, z) in [("stock", &ca, az), ("ours", &cb, bz)] {
            match measure(c, z, t, d, pre, search) {
                Some(r) => println!(
                    "| {} | {} | {:.1} | {:.1} | {:+.1} | {:.0} | {:.0} | {:.0} | {:.0} / {:.0} / {:.0} / {:.0} |",
                    p[0], tag, r.rms_db, r.peak_db, r.rise_db, r.onset_ms, r.hz, r.centroid, r.bands[0], r.bands[1], r.bands[2], r.bands[3]
                ),
                None => println!("| {} | {} | out of file | | | | | |", p[0], tag),
            }
        }
    }
    Ok(())
}

/// RMS of four bands (first-order crossovers at 120, 500 and 2000 Hz), dBFS.
fn bands(s: &[f32], rate: f32) -> [f32; 4] {
    let lp = |hz: f32| {
        let rc = 1.0 / (std::f32::consts::TAU * hz);
        let dt = 1.0 / rate;
        dt / (rc + dt)
    };
    let (a1, a2, a3) = (lp(120.0), lp(500.0), lp(2000.0));
    let (mut y1, mut y2, mut y3) = (0.0f32, 0.0f32, 0.0f32);
    let mut e = [0.0f64; 4];
    for x in s {
        y1 += a1 * (x - y1);
        y2 += a2 * (x - y2);
        y3 += a3 * (x - y3);
        for (k, v) in [y1, y2 - y1, y3 - y2, x - y3].into_iter().enumerate() {
            e[k] += f64::from(v) * f64::from(v);
        }
    }
    let n = s.len().max(1) as f64;
    e.map(|v| db((v / n).sqrt() as f32))
}
