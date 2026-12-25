//! Decoders: bytes of a sound file to a [`Sound`].
//!
//! Decoding allocates and is slow; it runs on a job, never on the audio thread.
//!
//! - WAV (RIFF `WAVE`): our own reader, PCM 8/16/24/32-bit and 32-bit float.
//!   Format: "Multimedia Programming Interface and Data Specifications 1.0"
//!   (IBM and Microsoft, 1991) and the `WAVEFORMATEXTENSIBLE` page of Microsoft Learn.
//! - Ogg Vorbis: the `lewton` crate (MIT OR Apache-2.0). The game's offline
//!   radio tracks are plain Ogg Vorbis files.
//! - Vorbis packets of an FSB5 sample (the game's `.bank` files): `lewton`'s
//!   packet decoder. An FSB5 Vorbis sample carries no Vorbis headers; the
//!   caller supplies the setup header (see `docs/audio.md` for where it comes
//!   from). Framing per python-fsb5 (MIT, `fsb5/vorbis.py`): each packet is
//!   a little-endian u16 length and that many bytes; block sizes are 256 and 2048.

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::fsb5::{Codec, Fsb5};
use crate::mixer::Sound;

/// Interleaved samples of any channel count to at most two channels.
///
/// More than two channels are taken in Vorbis order (5.1: left, centre, right,
/// rear left, rear right, LFE): centre and rear go to both sides at -3 dB, the
/// LFE channel is dropped, and the result is scaled so it cannot clip.
pub fn fold(channels: u32, data: Vec<f32>) -> (u32, Vec<f32>) {
    const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match channels {
        0 => (1, Vec::new()),
        1 | 2 => (channels, data),
        6 => {
            let norm = 1.0 / (1.0 + 2.0 * H);
            let out = data.chunks_exact(6).flat_map(|f| [(f[0] + H * f[1] + H * f[3]) * norm, (f[2] + H * f[1] + H * f[4]) * norm]).collect();
            (2, out)
        }
        n => {
            // Unknown layout: even channels left, odd channels right.
            let n = n as usize;
            let half = n.div_ceil(2) as f32;
            let out = data
                .chunks_exact(n)
                .flat_map(|f| {
                    let l: f32 = f.iter().step_by(2).sum();
                    let r: f32 = f.iter().skip(1).step_by(2).sum();
                    [l / half, r / half]
                })
                .collect();
            (2, out)
        }
    }
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A RIFF WAVE file.
pub fn wav(b: &[u8]) -> Result<Sound> {
    ensure!(b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "not a WAV file");
    let mut fmt: Option<(u16, u32, u32, u32)> = None;
    let mut at = 12;
    while at + 8 <= b.len() {
        let id = &b[at..at + 4];
        let size = le32(b, at + 4) as usize;
        let body = &b[at + 8..(at + 8 + size).min(b.len())];
        if id == b"fmt " {
            ensure!(body.len() >= 16, "WAV fmt chunk too short");
            let mut tag = le16(body, 0);
            // WAVE_FORMAT_EXTENSIBLE: the real tag is the first two bytes of the sub-format GUID.
            if tag == 0xfffe && body.len() >= 26 {
                tag = le16(body, 24);
            }
            fmt = Some((tag, u32::from(le16(body, 2)), le32(body, 4), u32::from(le16(body, 14))));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = fmt.context("WAV data before fmt")?;
            ensure!(channels > 0 && rate > 0, "WAV with no channels or rate");
            let data: Vec<f32> = match (tag, bits) {
                (1, 8) => body.iter().map(|&v| (f32::from(v) - 128.0) / 128.0).collect(),
                (1, 16) => body.chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0).collect(),
                (1, 24) => body.chunks_exact(3).map(|s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0).collect(),
                (1, 32) => body.chunks_exact(4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0).collect(),
                (3, 32) => body.chunks_exact(4).map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]])).collect(),
                _ => bail!("WAV format tag {tag} with {bits} bits is not supported"),
            };
            let whole = data.len() - data.len() % channels as usize;
            let mut data = data;
            data.truncate(whole);
            let (channels, data) = fold(channels, data);
            return Ok(Sound::new(rate, channels, data));
        }
        at += 8 + size + (size & 1);
    }
    bail!("WAV file has no data chunk")
}

/// Writes 16-bit PCM WAV bytes. Samples outside ±1 are clipped.
pub fn wav_bytes(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    out
}

/// An Ogg Vorbis file, decoded whole.
pub fn ogg_vorbis(b: &[u8]) -> Result<Sound> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(b)).map_err(|e| anyhow!("Ogg Vorbis headers: {e}"))?;
    let channels = u32::from(r.ident_hdr.audio_channels);
    let rate = r.ident_hdr.audio_sample_rate;
    ensure!(channels > 0 && rate > 0, "Ogg Vorbis with no channels or rate");
    let mut data = Vec::new();
    while let Some(p) = r.read_dec_packet_itl().map_err(|e| anyhow!("Ogg Vorbis packet: {e}"))? {
        data.extend(p.iter().map(|&s| f32::from(s) / 32768.0));
    }
    let (channels, data) = fold(channels, data);
    Ok(Sound::new(rate, channels, data))
}

/// Block sizes of every FSB5 Vorbis stream, as powers of two (256 and 2048).
const FSB5_BLOCKS: (u8, u8) = (8, 11);

/// The Vorbis packets of one FSB5 sample.
///
/// `setup` is the Vorbis setup header packet (starting `\x05vorbis`) the
/// sample was coded with; `frames` is the sample's length from the FSB5 table
/// (the decode is cut to it).
pub fn fsb5_vorbis(packets: &[u8], rate: u32, channels: u32, frames: u32, setup: &[u8]) -> Result<Sound> {
    ensure!((1..=255).contains(&channels) && rate > 0, "FSB5 Vorbis sample with {channels} channels at {rate} Hz");
    // The identification header the stream would have had (Vorbis I specification, section 4.2.2).
    let mut ident = Vec::with_capacity(30);
    ident.extend_from_slice(b"\x01vorbis");
    ident.extend_from_slice(&0u32.to_le_bytes());
    ident.push(channels as u8);
    ident.extend_from_slice(&rate.to_le_bytes());
    ident.extend_from_slice(&[0; 12]);
    ident.push(FSB5_BLOCKS.1 << 4 | FSB5_BLOCKS.0);
    ident.push(1);
    let ident = lewton::header::read_header_ident(&ident).map_err(|e| anyhow!("Vorbis identification header: {e}"))?;
    let setup = lewton::header::read_header_setup(setup, channels as u8, FSB5_BLOCKS).map_err(|e| anyhow!("Vorbis setup header: {e}"))?;
    let mut pwr = lewton::audio::PreviousWindowRight::new();
    let mut data: Vec<f32> = Vec::with_capacity(frames as usize * channels as usize);
    let mut at = 0;
    while at + 2 <= packets.len() {
        let len = usize::from(le16(packets, at));
        at += 2;
        if len == 0 {
            break;
        }
        let Some(packet) = packets.get(at..at + len) else { break };
        at += len;
        let pcm: Vec<Vec<i16>> = lewton::audio::read_audio_packet(&ident, &setup, packet, &mut pwr).map_err(|e| anyhow!("Vorbis packet at {at:#x}: {e}"))?;
        let n = pcm.first().map_or(0, Vec::len);
        for i in 0..n {
            for ch in &pcm {
                data.push(f32::from(ch[i]) / 32768.0);
            }
        }
    }
    data.truncate(frames as usize * channels as usize);
    let (channels, data) = fold(channels, data);
    Ok(Sound::new(rate, channels, data))
}

/// 16-bit PCM of an FSB5 sample (a few ETS2 banks).
pub fn fsb5_pcm16(bytes: &[u8], rate: u32, channels: u32, frames: u32) -> Result<Sound> {
    ensure!(channels > 0 && rate > 0, "FSB5 PCM sample with {channels} channels at {rate} Hz");
    let mut data: Vec<f32> = bytes.chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0).collect();
    data.truncate(frames as usize * channels as usize);
    let whole = data.len() - data.len() % channels as usize;
    data.truncate(whole);
    let (channels, data) = fold(channels, data);
    Ok(Sound::new(rate, channels, data))
}

/// One sample of an FSB5 image (`image` is the slice [`Fsb5::parse`] read).
///
/// Vorbis and 16-bit PCM are decoded; they are the only codecs the two games
/// use. A Vorbis sample needs its setup header in [`crate::vorbis_setup`].
pub fn fsb5_sample(image: &[u8], fsb: &Fsb5, index: usize) -> Result<Sound> {
    let s = fsb.samples.get(index).with_context(|| format!("FSB5 has no sample {index}"))?;
    let bytes = image.get(s.data.clone()).context("FSB5 sample data out of range")?;
    let mut sound = match fsb.codec {
        Codec::Vorbis => {
            let crc = s.vorbis_setup_crc.context("FSB5 Vorbis sample without a setup id")?;
            let setup = crate::vorbis_setup::lookup(crc).with_context(|| format!("no Vorbis setup header {crc:08x} (make it with tools/vorbis-setup)"))?;
            fsb5_vorbis(bytes, s.rate, s.channels, s.frames, setup)?
        }
        Codec::Pcm16 => fsb5_pcm16(bytes, s.rate, s.channels, s.frames)?,
        other => bail!("FSB5 codec {other:?} is not supported"),
    };
    if let Some((start, end)) = s.loop_frames {
        let frames = sound.frames();
        let end = end.saturating_add(1).min(frames);
        if start < end {
            sound.loop_frames = (start, end);
        }
    }
    Ok(sound)
}
