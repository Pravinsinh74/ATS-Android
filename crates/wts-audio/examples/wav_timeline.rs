//! Prints a loudness timeline of a WAV: `wav_timeline FILE FROM_S TO_S STEP_S` gives, per step, the
//! window RMS and peak in dBFS (channel mean), one line each. For finding where events sit in a capture.

use anyhow::Result;

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    anyhow::ensure!(a.len() == 5, "usage: wav_timeline FILE FROM_S TO_S STEP_S");
    let w = wts_audio::decode::wav(&std::fs::read(&a[1])?)?;
    let (from, to, step): (f32, f32, f32) = (a[2].parse()?, a[3].parse()?, a[4].parse()?);
    let ch = w.channels as usize;
    let rate = w.rate as f32;
    let n = w.data.len() / ch;
    let mut t = from;
    while t < to {
        let (i0, i1) = ((t * rate) as usize, (((t + step) * rate) as usize).min(n));
        if i1 <= i0 {
            break;
        }
        let (mut e, mut pk) = (0.0f64, 0.0f32);
        for i in i0..i1 {
            let x = w.data[i * ch..(i + 1) * ch].iter().sum::<f32>() / ch as f32;
            e += f64::from(x) * f64::from(x);
            pk = pk.max(x.abs());
        }
        println!("{t:.1} {:.1} {:.1}", 10.0 * (e / (i1 - i0) as f64).max(1e-12).log10(), 20.0 * pk.max(1e-6).log10());
        t += step;
    }
    Ok(())
}
