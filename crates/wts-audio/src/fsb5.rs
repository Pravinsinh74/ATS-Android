//! FSB5: the sample container inside an FMOD Studio `.bank` file.
//!
//! A bank is a RIFF file (form type `FEV `). Its event data sits in `LIST`
//! chunks and its audio in one `SND ` chunk that holds an FSB5 image. This
//! module only finds that image and reads its table of samples; it does not
//! read events.
//!
//! Sources (public, read for the layout; no code copied):
//! - python-fsb5, MIT, <https://github.com/HearthSim/python-fsb5> (`fsb5/__init__.py`):
//!   header fields, the packed 64-bit sample word, extra chunks, name table.
//! - vgmstream, ISC, <https://github.com/vgmstream/vgmstream> (`src/meta/fsb5.c`):
//!   the same layout, the codec numbers and the loop chunk.
//!
//! Layout (little-endian):
//! ```text
//! 0x00 "FSB5"
//! 0x04 u32 version (0 or 1)
//! 0x08 u32 sample count
//! 0x0c u32 size of the sample headers
//! 0x10 u32 size of the name table
//! 0x14 u32 size of the sample data
//! 0x18 u32 codec
//! 0x1c 32 bytes (flags, hash); version 0 has 4 more
//! then the sample headers, the name table, the sample data
//! ```
//! A sample header is one u64: bit 0 "extra chunks follow", bits 1..5 rate
//! index, bits 5..7 channel count code, bits 7..34 data offset in 32-byte
//! units, bits 34..64 length in frames. An extra chunk starts with a u32:
//! bit 0 "another follows", bits 1..25 size, bits 25..32 kind.

use std::ops::Range;

use anyhow::{Result, bail, ensure};

/// How the samples of one FSB5 image are coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Codec {
    Pcm8,
    Pcm16,
    Pcm24,
    Pcm32,
    PcmFloat,
    GcAdpcm,
    ImaAdpcm,
    Vag,
    HeVag,
    Xma,
    Mpeg,
    Celt,
    At9,
    Xwma,
    Vorbis,
    Fadpcm,
    Opus,
    Other(u32),
}

impl Codec {
    fn from_u32(v: u32) -> Codec {
        match v {
            1 => Codec::Pcm8,
            2 => Codec::Pcm16,
            3 => Codec::Pcm24,
            4 => Codec::Pcm32,
            5 => Codec::PcmFloat,
            6 => Codec::GcAdpcm,
            7 => Codec::ImaAdpcm,
            8 => Codec::Vag,
            9 => Codec::HeVag,
            10 => Codec::Xma,
            11 => Codec::Mpeg,
            12 => Codec::Celt,
            13 => Codec::At9,
            14 => Codec::Xwma,
            15 => Codec::Vorbis,
            16 => Codec::Fadpcm,
            17 => Codec::Opus,
            n => Codec::Other(n),
        }
    }
}

/// One sample of an FSB5 image.
#[derive(Debug, Clone)]
pub struct Sample {
    pub name: Option<String>,
    pub rate: u32,
    pub channels: u32,
    /// Length in frames after decoding.
    pub frames: u32,
    /// Where the coded bytes sit in the slice given to [`Fsb5::parse`].
    pub data: Range<usize>,
    /// Loop start and end, in frames (end inclusive), when the sample has a loop chunk.
    pub loop_frames: Option<(u32, u32)>,
    /// Vorbis only: the CRC32 that names the setup header this stream was coded with.
    pub vorbis_setup_crc: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Fsb5 {
    pub version: u32,
    pub codec: Codec,
    pub samples: Vec<Sample>,
}

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    let s = b.get(at..at + 4).ok_or_else(|| anyhow::anyhow!("FSB5 cut short at {at:#x}"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

const RATES: [u32; 11] = [4000, 8000, 11000, 11025, 16000, 22050, 24000, 32000, 44100, 48000, 96000];

impl Fsb5 {
    /// Reads the sample table of an FSB5 image that starts at `b[0]`.
    pub fn parse(b: &[u8]) -> Result<Fsb5> {
        ensure!(b.len() >= 0x3c && &b[0..4] == b"FSB5", "not an FSB5 image");
        let version = u32_at(b, 4)?;
        let count = u32_at(b, 8)? as usize;
        let headers_size = u32_at(b, 0x0c)? as usize;
        let names_size = u32_at(b, 0x10)? as usize;
        let data_size = u32_at(b, 0x14)? as usize;
        let codec = Codec::from_u32(u32_at(b, 0x18)?);
        let base = match version {
            0 => 0x40,
            1 => 0x3c,
            v => bail!("FSB5 version {v}"),
        };
        let names_at = base + headers_size;
        let data_at = names_at + names_size;
        ensure!(data_at + data_size <= b.len(), "FSB5 sizes run past the end ({} + {data_size} > {})", data_at, b.len());
        ensure!(count <= headers_size / 8, "FSB5 sample count {count} does not fit its headers");

        let mut samples = Vec::with_capacity(count);
        let mut starts = Vec::with_capacity(count);
        let mut at = base;
        for _ in 0..count {
            let word = u64::from(u32_at(b, at)?) | u64::from(u32_at(b, at + 4)?) << 32;
            at += 8;
            let mut more = word & 1 != 0;
            let mut rate = RATES.get(((word >> 1) & 0xf) as usize).copied().unwrap_or(0);
            let mut channels = match (word >> 5) & 3 {
                0 => 1,
                1 => 2,
                2 => 6,
                _ => 8,
            };
            let start = ((word >> 7) & 0x7ff_ffff) as usize * 32;
            let frames = (word >> 34) as u32;
            let mut loop_frames = None;
            let mut vorbis_setup_crc = None;
            while more {
                let c = u32_at(b, at)?;
                at += 4;
                more = c & 1 != 0;
                let size = ((c >> 1) & 0xff_ffff) as usize;
                ensure!(at + size <= names_at, "FSB5 extra chunk runs past the headers");
                match c >> 25 {
                    1 if size >= 1 => channels = u32::from(b[at]),
                    2 if size >= 4 => rate = u32_at(b, at)?,
                    3 if size >= 8 => loop_frames = Some((u32_at(b, at)?, u32_at(b, at + 4)?)),
                    11 if size >= 4 => vorbis_setup_crc = Some(u32_at(b, at)?),
                    _ => {}
                }
                at += size;
            }
            starts.push(start);
            samples.push(Sample { name: None, rate, channels, frames, data: 0..0, loop_frames, vorbis_setup_crc });
        }
        // A sample's bytes run to the next sample's start (they are stored in order).
        for i in 0..count {
            let end = starts.iter().copied().filter(|&s| s > starts[i]).min().unwrap_or(data_size);
            ensure!(end <= data_size, "FSB5 sample {i} starts past the data");
            samples[i].data = data_at + starts[i]..data_at + end.max(starts[i]);
        }
        // Name table: one u32 offset per sample, then zero-terminated names.
        if names_size >= count * 4 {
            for (i, s) in samples.iter_mut().enumerate() {
                let off = u32_at(b, names_at + i * 4)? as usize;
                if let Some(tail) = b.get(names_at + off..data_at) {
                    let end = tail.iter().position(|&c| c == 0).unwrap_or(tail.len());
                    s.name = Some(String::from_utf8_lossy(&tail[..end]).into_owned());
                }
            }
        }
        Ok(Fsb5 { version, codec, samples })
    }
}

/// The top-level chunks of a RIFF file: (four-character id, form or list type
/// for `RIFF`/`LIST`, data range).
pub fn riff_chunks(b: &[u8]) -> Result<Vec<([u8; 4], Range<usize>)>> {
    ensure!(b.len() >= 12 && &b[0..4] == b"RIFF", "not a RIFF file");
    let mut out = Vec::new();
    let mut at = 12;
    while at + 8 <= b.len() {
        let id = [b[at], b[at + 1], b[at + 2], b[at + 3]];
        let size = u32_at(b, at + 4)? as usize;
        let end = (at + 8 + size).min(b.len());
        out.push((id, at + 8..end));
        at = end + (size & 1);
    }
    Ok(out)
}

/// Finds the FSB5 images inside a `.bank` file: the `SND ` chunk's data after
/// its alignment padding. Returns the byte range of each image.
pub fn bank_fsb5(bank: &[u8]) -> Result<Vec<Range<usize>>> {
    ensure!(bank.len() >= 12 && &bank[0..4] == b"RIFF" && &bank[8..12] == b"FEV ", "not an FMOD Studio bank (RIFF FEV)");
    let mut out = Vec::new();
    for (id, range) in riff_chunks(bank)? {
        if &id != b"SND " {
            continue;
        }
        // The image is aligned inside the chunk; zero padding comes first.
        let data = &bank[range.clone()];
        if let Some(p) = data.windows(4).take(4096).position(|w| w == b"FSB5") {
            out.push(range.start + p..range.end);
        }
    }
    Ok(out)
}
