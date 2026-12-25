//! Textures: block-compressed sources pass through unchanged; uncompressed
//! RGBA/BGRA sources are encoded to BC7 (Intel ISPC Texture Compressor via
//! `intel_tex_2`).

use anyhow::Result;
use wts_formats::texture::{Format, Texture};

#[derive(Debug, Clone)]
pub struct CookedTexture {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    pub srgb: bool,
    pub repeat: [bool; 2],
    pub mips: Vec<Vec<u8>>,
}

fn to_rgba(format: Format, data: &[u8]) -> Vec<u8> {
    match format {
        Format::Bgra8 => data.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(),
        _ => data.to_vec(),
    }
}

/// Cooks one decoded texture.
pub fn cook_texture(t: &Texture) -> Result<CookedTexture> {
    wts_trace::span!("cook_texture");
    if t.format.is_bc() || t.format == Format::Rgb9e5 {
        return Ok(as_it_is(t));
    }

    #[cfg(not(target_os = "android"))]
    {
        let mut mips = Vec::new();
        let (mut w, mut h) = (t.width, t.height);
        for level in &t.mips {
            if w % 4 != 0 || h % 4 != 0 {
                break;
            }
            let rgba = to_rgba(t.format, level);
            let surface = intel_tex_2::RgbaSurface { data: &rgba, width: w, height: h, stride: w * 4 };
            let has_alpha = rgba.chunks_exact(4).any(|p| p[3] < 255);
            let settings = if has_alpha { intel_tex_2::bc7::alpha_basic_settings() } else { intel_tex_2::bc7::opaque_basic_settings() };
            mips.push(intel_tex_2::bc7::compress_blocks(&settings, &surface));
            w /= 2;
            h /= 2;
        }
        if !mips.is_empty() {
            return Ok(CookedTexture { width: t.width, height: t.height, format: Format::Bc7, srgb: t.srgb, repeat: t.repeat, mips });
        }
    }
    // Not a whole number of blocks (or Android, where ISPC BC7 encoding is disabled because
    // mobile GPUs decode to RGBA8 anyway): keep it uncompressed.
    Ok(CookedTexture {
        width: t.width,
        height: t.height,
        format: Format::Rgba8,
        srgb: t.srgb,
        repeat: t.repeat,
        mips: t.mips.iter().map(|m| to_rgba(t.format, m)).collect(),
    })
}

/// A source kept exactly: same format, every level, no encoding. This is what
/// block-compressed sources always get, and what plain RGBA8 and BGRA8
/// sources get unless the cooker is told to encode them.
pub fn as_it_is(t: &Texture) -> CookedTexture {
    CookedTexture { width: t.width, height: t.height, format: t.format, srgb: t.srgb, repeat: t.repeat, mips: t.mips.clone() }
}

/// A two-channel 16-bit source kept exactly: its 16-bit levels, untouched.
pub fn rg16_as_it_is(t: &Texture) -> CookedTexture {
    CookedTexture { width: t.width, height: t.height, format: Format::Rg16, srgb: false, repeat: t.repeat, mips: t.rg16.clone() }
}

/// A two-channel 16-bit source (normal map x and y) as BC5: each channel is
/// rounded to 8 bits and block-compressed on its own. Levels stop at the last
/// whole-block size.
///
/// Measured and not used by [`cook_texture`]: on ETS2's six R16G16 truck
/// normals BC5 came out at 44.3 to 49.0 dB against the 16-bit source, the BC7
/// path at 46.5 to 50.8 dB, at the same size (docs/bench-cook.md). Neither is
/// exact, so the cooker stores them as they are ([`rg16_as_it_is`]).

#[cfg(not(target_os = "android"))]
pub fn cook_rg16_bc5(t: &Texture) -> CookedTexture {
    let mut mips = Vec::new();
    let (mut w, mut h) = (t.width, t.height);
    for level in &t.rg16 {
        if w % 4 != 0 || h % 4 != 0 {
            break;
        }
        let rg: Vec<u8> = level.chunks_exact(2).map(|p| wts_formats::texture::narrow16(p[0], p[1])).collect();
        let surface = intel_tex_2::RgSurface { data: &rg, width: w, height: h, stride: w * 2 };
        mips.push(intel_tex_2::bc5::compress_blocks(&surface));
        w /= 2;
        h /= 2;
    }
    CookedTexture { width: t.width, height: t.height, format: Format::Bc5, srgb: false, repeat: t.repeat, mips }
}

#[cfg(target_os = "android")]
pub fn cook_rg16_bc5(t: &Texture) -> CookedTexture {
    rg16_as_it_is(t)
}

impl CookedTexture {
    pub fn bytes(&self) -> usize {
        self.mips.iter().map(Vec::len).sum()
    }

    pub fn to_bytes(&self, stamp: u64) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"WTST");
        b.extend_from_slice(&crate::COOK_VERSION.to_le_bytes());
        b.extend_from_slice(&stamp.to_le_bytes());
        for v in [self.width, self.height, self.format.code(), u32::from(self.srgb), u32::from(self.repeat[0]) | u32::from(self.repeat[1]) << 1, self.mips.len() as u32] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for m in &self.mips {
            b.extend_from_slice(&(m.len() as u32).to_le_bytes());
            b.extend_from_slice(m);
        }
        b
    }

    pub fn from_bytes(b: &[u8], stamp: u64) -> Option<Self> {
        let u = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)) };
        if b.get(0..4)? != b"WTST" || u(4)? != crate::COOK_VERSION || u64::from_le_bytes(b.get(8..16)?.try_into().ok()?) != stamp {
            return None;
        }
        let (width, height, format, srgb, repeat, count) = (u(16)?, u(20)?, Format::from_code(u(24)?)?, u(28)? != 0, u(32)?, u(36)?);
        let mut at = 40;
        let mut mips = Vec::new();
        for _ in 0..count {
            let n = u(at)? as usize;
            mips.push(b.get(at + 4..at + 4 + n)?.to_vec());
            at += 4 + n;
        }
        Some(CookedTexture { width, height, format, srgb, repeat: [repeat & 1 != 0, repeat & 2 != 0], mips })
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn rgba_becomes_bc7() {
        let px: Vec<u8> = (0..16 * 16).flat_map(|i| [(i % 251) as u8, 40, 200, 255]).collect();
        let t = Texture { width: 16, height: 16, format: Format::Rgba8, srgb: true, mips: vec![px], repeat: [true, false], rg16: Vec::new() };
        let c = cook_texture(&t).unwrap();
        assert_eq!(c.format, Format::Bc7);
        assert_eq!(c.mips[0].len(), 16 * 16);
        let back = CookedTexture::from_bytes(&c.to_bytes(5), 5).unwrap();
        assert_eq!(back.repeat, [true, false]);
        assert_eq!(back.mips, c.mips);
    }
}
