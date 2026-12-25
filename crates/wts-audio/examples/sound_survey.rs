//! Lists every sound-related file of a game install: which archive it is in,
//! its size, its container (from the first bytes) and, for FMOD banks, the
//! codec and the samples of the FSB5 image inside. Reads the player's install;
//! writes nothing.
//!
//! ```text
//! sound_survey [--game DIR] [--samples PATH.bank] [--chunks PATH.bank]
//! ```
//! `--samples` prints the sample table of one bank, `--chunks` its RIFF chunks.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use wts_audio::fsb5::{Codec, Fsb5, bank_fsb5, riff_chunks};
use wts_formats::vfs::Vfs;

const SOUND_EXT: [&str; 12] = ["bank", "guids", "soundref", "ogg", "wav", "mp3", "flac", "opus", "fsb", "wem", "bnk", "fev"];

fn walk(vfs: &Vfs, dir: &str, out: &mut Vec<String>, all: &mut BTreeMap<String, u64>) {
    let (files, dirs) = vfs.list(dir);
    for f in files {
        let ext = f.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        *all.entry(ext.clone()).or_default() += 1;
        if SOUND_EXT.contains(&ext.as_str()) || dir.starts_with("sound") || dir.starts_with("offline_radio") {
            out.push(if dir.is_empty() { f } else { format!("{dir}/{f}") });
        }
    }
    for d in dirs {
        walk(vfs, &if dir.is_empty() { d } else { format!("{dir}/{d}") }, out, all);
    }
}

#[derive(Default)]
struct Tally {
    files: u64,
    bytes: u64,
    magic: BTreeMap<String, u64>,
    archives: BTreeMap<String, u64>,
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        let v = args.get(i + 1).cloned();
        args.drain(i..(i + 2).min(args.len()));
        v
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;

    if let Some(path) = take("--chunks") {
        let b = vfs.read(&path)?;
        println!("{path}: {} bytes, form {:?}, format version {}", b.len(), String::from_utf8_lossy(&b[8..12]), if b.len() >= 0x18 { u32::from_le_bytes([b[0x14], b[0x15], b[0x16], b[0x17]]) } else { 0 });
        // Chunk ids with their count and total size, LIST chunks opened to any depth.
        fn walk_chunks(b: &[u8], mut at: usize, end: usize, prefix: &str, out: &mut BTreeMap<String, (u64, u64)>) {
            while at + 8 <= end {
                let id = String::from_utf8_lossy(&b[at..at + 4]).into_owned();
                let size = u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]) as usize;
                let stop = (at + 8 + size).min(end);
                if id == "LIST" && size >= 4 {
                    let kind = String::from_utf8_lossy(&b[at + 8..at + 12]).into_owned();
                    walk_chunks(b, at + 12, stop, &format!("{prefix}{kind}/"), out);
                } else {
                    let e = out.entry(format!("{prefix}{id}")).or_default();
                    e.0 += 1;
                    e.1 += size as u64;
                }
                at = stop + (size & 1);
            }
        }
        let mut out = BTreeMap::new();
        walk_chunks(&b, 12, b.len(), "", &mut out);
        for (id, (count, bytes)) in out {
            println!("  {id:40} x{count:<5} {bytes} bytes");
        }
        return Ok(());
    }
    if let Some(path) = take("--samples") {
        let b = vfs.read(&path)?;
        for r in bank_fsb5(&b)? {
            let f = Fsb5::parse(&b[r])?;
            println!("{path}: FSB5 v{} {:?}, {} samples", f.version, f.codec, f.samples.len());
            for s in &f.samples {
                println!(
                    "  {:40} {} Hz {} ch {:8} frames {:6.2} s {:8} bytes loop {:?} setup {:08x?}",
                    s.name.as_deref().unwrap_or("?"),
                    s.rate,
                    s.channels,
                    s.frames,
                    f64::from(s.frames) / f64::from(s.rate.max(1)),
                    s.data.len(),
                    s.loop_frames,
                    s.vorbis_setup_crc
                );
            }
        }
        return Ok(());
    }

    let mut paths = Vec::new();
    let mut all = BTreeMap::new();
    walk(&vfs, "", &mut paths, &mut all);
    println!("game: {game}");
    println!("files of every kind: {}", all.values().sum::<u64>());

    // Per (top folder, extension).
    let mut tallies: BTreeMap<(String, String), Tally> = BTreeMap::new();
    // Per codec: banks, samples, seconds, coded bytes.
    let mut codecs: BTreeMap<Codec, (u64, u64, f64, u64)> = BTreeMap::new();
    let mut shapes: BTreeMap<(u32, u32), u64> = BTreeMap::new();
    let mut setups: BTreeMap<u32, u64> = BTreeMap::new();
    let mut banks_without_audio = 0u64;
    let mut riff_ids: BTreeMap<String, u64> = BTreeMap::new();
    let mut bad = Vec::new();
    for p in &paths {
        let Ok(b) = vfs.read(p) else {
            bad.push(p.clone());
            continue;
        };
        let top = p.split('/').take(if p.starts_with("sound/") { 2 } else { 1 }).collect::<Vec<_>>().join("/");
        let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let t = tallies.entry((top, ext.clone())).or_default();
        t.files += 1;
        t.bytes += b.len() as u64;
        let magic: String = b.iter().take(4).map(|&c| if c.is_ascii_graphic() || c == b' ' { c as char } else { '.' }).collect();
        let magic = if ext == "bank" && b.len() >= 12 { format!("{magic}/{}", String::from_utf8_lossy(&b[8..12])) } else if matches!(ext.as_str(), "guids" | "soundref" | "sii" | "sui") { "text".into() } else { magic };
        *t.magic.entry(magic).or_default() += 1;
        *t.archives.entry(vfs.archive_of(p).unwrap_or("?").to_string()).or_default() += 1;
        if ext == "bank" {
            match riff_chunks(&b) {
                Ok(chunks) => {
                    for (id, r) in chunks {
                        let mut name = String::from_utf8_lossy(&id).into_owned();
                        if &id == b"LIST" && r.len() >= 4 {
                            name += &format!(":{}", String::from_utf8_lossy(&b[r.start..r.start + 4]));
                        }
                        *riff_ids.entry(name).or_default() += 1;
                    }
                }
                Err(e) => bad.push(format!("{p}: {e:#}")),
            }
            match bank_fsb5(&b) {
                Ok(images) if images.is_empty() => banks_without_audio += 1,
                Ok(images) => {
                    for r in images {
                        match Fsb5::parse(&b[r]) {
                            Ok(f) => {
                                let c = codecs.entry(f.codec).or_default();
                                c.0 += 1;
                                for s in &f.samples {
                                    c.1 += 1;
                                    c.2 += f64::from(s.frames) / f64::from(s.rate.max(1));
                                    c.3 += s.data.len() as u64;
                                    *shapes.entry((s.rate, s.channels)).or_default() += 1;
                                    if let Some(crc) = s.vorbis_setup_crc {
                                        *setups.entry(crc).or_default() += 1;
                                    }
                                }
                            }
                            Err(e) => bad.push(format!("{p}: {e:#}")),
                        }
                    }
                }
                Err(e) => bad.push(format!("{p}: {e:#}")),
            }
        }
    }
    println!("\nfolder | ext | files | bytes | first bytes | archives");
    for ((top, ext), t) in &tallies {
        println!("{top} | {ext} | {} | {} | {:?} | {:?}", t.files, t.bytes, t.magic, t.archives);
    }
    println!("\nRIFF chunks over all banks: {riff_ids:?}");
    println!("banks with no SND chunk: {banks_without_audio}");
    println!("\ncodec | FSB5 images | samples | hours | coded bytes");
    for (c, (banks, samples, secs, bytes)) in &codecs {
        println!("{c:?} | {banks} | {samples} | {:.2} | {bytes}", secs / 3600.0);
    }
    println!("\n(rate, channels): samples {shapes:?}");
    println!("\nVorbis setup ids ({}): {:08x?}", setups.len(), setups);
    println!("\nunreadable: {bad:?}");
    Ok(())
}
