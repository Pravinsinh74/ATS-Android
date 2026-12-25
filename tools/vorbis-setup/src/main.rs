//! Makes the Vorbis setup headers that the game's FMOD banks need.
//!
//! An FSB5 Vorbis sample has no Vorbis headers of its own. It carries the
//! CRC32 of the setup header its encoder used. Those setup headers are what
//! the open libvorbis encoder writes for a given channel count, sample rate
//! and quality, so this tool asks libvorbis for every such header, takes the
//! CRC32 of each, and writes the ones whose CRC32 is in the wanted list.
//! Nothing is read from the game or from FMOD.
//!
//! ```text
//! vorbis-setup [OUT_DIR] [CRC32 ...]
//! ```
//! With no CRC32 list it uses the ids found in ATS 1.5x and ETS2 1.5x
//! (`sound_survey` prints them). Without OUT_DIR it only prints the table.

use aotuv_lancer_vorbis_sys::*;
use ogg_next_sys::ogg_packet;
use std::collections::BTreeMap;
use std::mem::MaybeUninit;

fn setup(channels: i32, rate: i32, q: f32) -> Option<Vec<u8>> {
    unsafe {
        let mut vi = MaybeUninit::<vorbis_info>::zeroed();
        vorbis_info_init(vi.as_mut_ptr());
        if vorbis_encode_init_vbr(vi.as_mut_ptr(), channels.into(), rate.into(), q) != 0 {
            vorbis_info_clear(vi.as_mut_ptr());
            return None;
        }
        let mut vc = MaybeUninit::<vorbis_comment>::zeroed();
        vorbis_comment_init(vc.as_mut_ptr());
        let mut vd = MaybeUninit::<vorbis_dsp_state>::zeroed();
        vorbis_analysis_init(vd.as_mut_ptr(), vi.as_mut_ptr());
        let mut a = MaybeUninit::<ogg_packet>::zeroed();
        let mut b = MaybeUninit::<ogg_packet>::zeroed();
        let mut c = MaybeUninit::<ogg_packet>::zeroed();
        vorbis_analysis_headerout(vd.as_mut_ptr(), vc.as_mut_ptr(), a.as_mut_ptr(), b.as_mut_ptr(), c.as_mut_ptr());
        let c = c.assume_init();
        let out = std::slice::from_raw_parts(c.packet, c.bytes as usize).to_vec();
        vorbis_dsp_clear(vd.as_mut_ptr());
        vorbis_comment_clear(vc.as_mut_ptr());
        vorbis_info_clear(vi.as_mut_ptr());
        Some(out)
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out_dir = args.next();
    let mut want: Vec<u32> = args.filter_map(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok()).collect();
    if want.is_empty() {
        want = vec![0x355295ca, 0x56e8ad09, 0x571c7954, 0x69ef6302, 0x6d39bf3e, 0xb62ad8df, 0xbe82e3b1, 0xc4c30a29];
    }
    let mut seen: BTreeMap<u32, (i32, i32, f32, f32, usize)> = BTreeMap::new();
    for channels in [1, 2, 6] {
        for rate in [48000, 44100, 32000, 24000, 22050] {
            for qi in -100..=1000 {
                let q = qi as f32 / 1000.0;
                let Some(s) = setup(channels, rate, q) else { continue };
                let crc = crc32fast::hash(&s);
                let e = seen.entry(crc).or_insert((channels, rate, q, q, s.len()));
                e.3 = q;
                if e.2 == q {
                    if let (Some(d), true) = (&out_dir, want.contains(&crc)) {
                        std::fs::write(format!("{d}/{crc:08x}.setup"), &s).unwrap();
                    }
                }
            }
        }
    }
    println!("{} distinct setup headers", seen.len());
    for (crc, (ch, rate, q0, q1, len)) in &seen {
        println!("{crc:08x} ch {ch} rate {rate} q {q0:.3}..{q1:.3} {len} bytes{}", if want.contains(crc) { "  <== MATCH" } else { "" });
    }
    println!("matched {} of {}", want.iter().filter(|w| seen.contains_key(w)).count(), want.len());
}
