//! Textures: packed HashFS v2 `.tobj` entries (image metadata plus a GDeflate
//! pixel stream) and loose `.tobj` + `.dds` pairs.
//!
//! Sources (public): the DDS header layout from Microsoft's DDS documentation
//! (`DDS_HEADER`, `DDS_HEADER_DXT10`, DXGI_FORMAT numbers); the `.tobj` layout
//! and the packed image words from the SCS modding wiki ("Tobj") and sk-zk's
//! TruckLib (MIT); the GDeflate tile stream from Microsoft DirectStorage (MIT).

use anyhow::{Result, anyhow, bail, ensure};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
    Rgba8,
    Bgra8,
    /// Two 16-bit channels (DXGI R16G16_UNORM), 4 bytes a pixel. Only cooked
    /// textures carry it; the reader hands such a source out as RGBA8 with
    /// the 16-bit levels in [`Texture::rg16`].
    Rg16,
    /// HDR shared-exponent RGB (DXGI R9G9B9E5_SHAREDEXP = 67), 4 bytes a pixel,
    /// used by the game's panoramic skybox and star textures.
    Rgb9e5,
}

impl Format {
    /// (format, sRGB) for a DXGI format number.
    pub fn from_dxgi(n: u32) -> Option<(Format, bool)> {
        Some(match n {
            70 | 71 => (Format::Bc1, false),
            72 => (Format::Bc1, true),
            73 | 74 => (Format::Bc2, false),
            75 => (Format::Bc2, true),
            76 | 77 => (Format::Bc3, false),
            78 => (Format::Bc3, true),
            79..=81 => (Format::Bc4, false),
            82..=84 => (Format::Bc5, false),
            97 | 98 => (Format::Bc7, false),
            99 => (Format::Bc7, true),
            27 | 28 => (Format::Rgba8, false),
            29 => (Format::Rgba8, true),
            87 | 88 | 90 => (Format::Bgra8, false),
            91 | 93 => (Format::Bgra8, true),
            67 => (Format::Rgb9e5, false),
            _ => return None,
        })
    }

    pub fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(c: u32) -> Option<Format> {
        use Format::*;
        [Bc1, Bc2, Bc3, Bc4, Bc5, Bc7, Rgba8, Bgra8, Rg16, Rgb9e5].get(c as usize).copied()
    }

    /// Bytes per 4x4 block (BC) or per pixel (plain).
    pub fn block_bytes(self) -> usize {
        match self {
            Format::Bc1 | Format::Bc4 => 8,
            Format::Bc2 | Format::Bc3 | Format::Bc5 | Format::Bc7 => 16,
            Format::Rgba8 | Format::Bgra8 | Format::Rg16 | Format::Rgb9e5 => 4,
        }
    }

    pub fn block_dim(self) -> usize {
        match self {
            Format::Rgba8 | Format::Bgra8 | Format::Rg16 | Format::Rgb9e5 => 1,

            _ => 4,
        }
    }

    pub fn is_bc(self) -> bool {
        self.block_dim() == 4
    }

    /// (bytes per row, rows) of one tight mip level.
    pub fn level_size(self, w: u32, h: u32) -> (usize, usize) {
        let d = self.block_dim();
        let bw = (w as usize).div_ceil(d);
        let bh = (h as usize).div_ceil(d);
        (bw * self.block_bytes(), bh)
    }
}

#[derive(Debug, Clone)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    pub srgb: bool,
    /// Tight mip levels, top first.
    pub mips: Vec<Vec<u8>>,
    /// Wrap (true) or clamp, in u and v.
    pub repeat: [bool; 2],
    /// For a two-channel 16-bit source (R16G16): its tight levels as stored,
    /// little-endian (r, g) pairs, level for level with `mips` (which then
    /// holds the 8-bit narrowing). Empty for every other source.
    pub rg16: Vec<Vec<u8>>,
}

impl Texture {
    /// Drops top mips until the long side is at most `max`, and keeps only
    /// levels whose size is whole blocks (BC on the GPU needs that).
    pub fn cap(&mut self, max: u32) {
        while self.mips.len() > 1 && self.width.max(self.height) > max {
            self.mips.remove(0);
            if !self.rg16.is_empty() {
                self.rg16.remove(0);
            }
            self.width = (self.width / 2).max(1);
            self.height = (self.height / 2).max(1);
        }
        if self.format.is_bc() {
            let mut keep = 0;
            let (mut w, mut h) = (self.width, self.height);
            while keep < self.mips.len() && w.is_multiple_of(4) && h.is_multiple_of(4) {
                keep += 1;
                w /= 2;
                h /= 2;
            }
            self.mips.truncate(keep.max(1));
        }
    }

    pub fn bytes(&self) -> usize {
        self.mips.iter().map(Vec::len).sum()
    }
}

/// DirectStorage GDeflate tile stream: `u8` 4, `u8` 0xfb, `u16` tiles, `u32`
/// {tile size index: 2 bits, last tile size: 18 bits}, `u32` offsets[tiles]
/// (offsets[0] is the compressed size of the last tile), then the 64 KiB tiles.
pub fn gdeflate_stream(b: &[u8]) -> Result<Vec<u8>> {
    ensure!(b.len() >= 8 && b[0] == 4 && b[1] == 0xfb, "not a GDeflate stream");
    let n = usize::from(u16::from_le_bytes([b[2], b[3]]));
    let w = u32::from_le_bytes(b[4..8].try_into()?);
    let last = (w >> 2) & 0x3ffff;
    ensure!(b.len() >= 8 + n * 4, "GDeflate header cut short");
    let offs: Vec<u32> = (0..n).map(|i| u32::from_le_bytes(b[8 + i * 4..12 + i * 4].try_into().expect("4"))).collect();
    let data = &b[8 + n * 4..];
    let tiles: Vec<gdeflate::Tile> = (0..n)
        .map(|i| {
            let start = if i > 0 { offs[i] } else { 0 };
            let compressed_size = if i + 1 < n { offs[i + 1].checked_sub(start).ok_or_else(|| anyhow!("GDeflate tile {i} offsets go backwards"))? } else { offs[0] };
            Ok(gdeflate::Tile { compressed_size, uncompressed_size: if i + 1 < n || last == 0 { 65536 } else { last } })
        })
        .collect::<Result<_>>()?;
    // The gdeflate crate walks the tiles with raw pointers and checks nothing: the tiles must fit the data.
    let total = tiles.iter().try_fold(0u64, |s, t| s.checked_add(u64::from(t.compressed_size)));
    ensure!(total.is_some_and(|t| t <= data.len() as u64), "GDeflate tiles run past the stream ({} bytes)", data.len());
    let mut d = gdeflate::Decompressor::new().map_err(|e| anyhow!("gdeflate init {e:?}"))?;
    d.decompress(gdeflate::CompressionResult::new(data, &tiles, 65536)).map_err(|e| anyhow!("gdeflate {e:?}"))
}

/// The packed image chunk's two words.
#[derive(Debug, Clone, Copy)]
pub struct ImageMeta {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    pub dxgi: u32,
    pub faces: u32,
    pub count: u32,
    pub pitch_align: usize,
    pub image_align: usize,
}

impl ImageMeta {
    pub fn parse(w0: u32, w1: u32) -> Self {
        ImageMeta {
            width: (w0 & 0xffff) + 1,
            height: (w0 >> 16) + 1,
            mips: (w1 & 0xf) + 1,
            dxgi: (w1 >> 4) & 0xff,
            faces: if (w1 >> 12) & 3 != 0 { 6 } else { 1 },
            count: ((w1 >> 14) & 0x3f) + 1,
            pitch_align: 1 << ((w1 >> 20) & 0xf),
            image_align: 1 << ((w1 >> 24) & 0xf),
        }
    }
}

/// Repeat flags from the sample chunk word: 3-bit address modes from bit 4
/// (0 = repeat).
pub fn sample_repeat(word: u32) -> [bool; 2] {
    [(word >> 4) & 7 == 0, (word >> 7) & 7 == 0]
}

/// DXGI_FORMAT_R8_UNORM (61 in Microsoft's DXGI_FORMAT list): one byte per
/// pixel. ETS2 keeps a few old ground textures this way; ATS has none.
pub const DXGI_R8_UNORM: u32 = 61;

/// DXGI_FORMAT_R16G16_UNORM (35 in the same list): two 16-bit channels. A few
/// ETS2 truck normal maps use it. There is no 16-bit [`Format`] yet, so each
/// level is narrowed to RGBA8 on read (x and y rounded to 8 bits, blue and
/// alpha 255) and the 16-bit levels are kept next to it in [`Texture::rg16`],
/// for a cooker that wants the full precision.
pub const DXGI_R16G16_UNORM: u32 = 35;

/// (format, sRGB, source bytes per pixel when the level must be widened to
/// RGBA8) for a DXGI number. R8 has no [`Format`] of its own: its levels are
/// widened to gray RGBA8 (r, r, r, 255) on read. Showing the single channel as
/// gray, the way the old luminance formats were shown, is our choice; the
/// file only says "one red channel".
fn pixel_layout(dxgi: u32) -> Result<(Format, bool, Option<usize>)> {
    if dxgi == DXGI_R8_UNORM {
        return Ok((Format::Rgba8, false, Some(1)));
    }
    if dxgi == DXGI_R16G16_UNORM {
        return Ok((Format::Rgba8, false, Some(4)));
    }
    let (format, srgb) = Format::from_dxgi(dxgi).ok_or_else(|| anyhow!("DXGI format {dxgi} is not supported"))?;
    Ok((format, srgb, None))
}

/// (bytes per row, rows) of one tight source level.
fn source_level_size(format: Format, widen: Option<usize>, w: u32, h: u32) -> (usize, usize) {
    match widen {
        Some(bytes) => (w as usize * bytes, h as usize),
        None => format.level_size(w, h),
    }
}

/// A little-endian 16-bit unorm value as the nearest 8-bit unorm value.
pub fn narrow16(lo: u8, hi: u8) -> u8 {
    ((u32::from(u16::from_le_bytes([lo, hi])) * 255 + 32767) / 65535) as u8
}

fn finish_level(widen: Option<usize>, level: Vec<u8>) -> Vec<u8> {
    match widen {
        // Two little-endian 16-bit channels, each rounded to 8 bits.
        Some(4) => level.chunks_exact(4).flat_map(|p| [narrow16(p[0], p[1]), narrow16(p[2], p[3]), 255, 255]).collect(),
        Some(_) => level.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        None => level,
    }
}

/// Splits a packed pixel blob into tight mip levels of the first face. Rows
/// are padded to `pitch_align` (not the last row), levels start on
/// `image_align`.
pub fn unpack_levels(meta: &ImageMeta, blob: &[u8], first_mip: u32) -> Result<(Format, bool, Vec<Vec<u8>>, Vec<Vec<u8>>)> {
    let (format, srgb, widen) = pixel_layout(meta.dxgi)?;
    let mut at = 0usize;
    let mut mips = Vec::new();
    let mut rg16 = Vec::new();
    for m in first_mip..meta.mips {
        let (w, h) = ((meta.width >> m).max(1), (meta.height >> m).max(1));
        let (row, rows) = source_level_size(format, widen, w, h);
        let pitch = row.next_multiple_of(meta.pitch_align);
        at = at.next_multiple_of(meta.image_align);
        let size = (rows - 1) * pitch + row;
        if at + size > blob.len() {
            break;
        }
        let mut tight = Vec::with_capacity(row * rows);
        for r in 0..rows {
            tight.extend_from_slice(&blob[at + r * pitch..at + r * pitch + row]);
        }
        if widen == Some(4) {
            rg16.push(tight.clone());
        }
        mips.push(finish_level(widen, tight));
        at += size;
    }
    ensure!(!mips.is_empty(), "texture blob too short ({} bytes)", blob.len());
    Ok((format, srgb, mips, rg16))
}

/// A loose `.tobj`: the `.dds` it points at and its address modes.
pub fn loose_tobj(b: &[u8]) -> Result<(String, [bool; 2])> {
    ensure!(b.len() >= 0x30 && b[0..4] == [0x01, 0x0a, 0xb1, 0x70], "not a .tobj");
    let len = u32::from_le_bytes(b[0x28..0x2c].try_into()?) as usize;
    ensure!(b.len() >= 0x30 + len, ".tobj path cut short");
    let path = String::from_utf8_lossy(&b[0x30..0x30 + len]).into_owned();
    Ok((path, [b[0x1a] == 3 || b[0x1a] == 0, b[0x1b] == 3 || b[0x1b] == 0]))
}

/// A `.dds` file: legacy header (RGBA8/BGRA8, DXT1/3/5, ATI1/2) or DX10.
pub fn dds(b: &[u8]) -> Result<Texture> {
    ensure!(b.len() >= 128 && &b[0..4] == b"DDS ", "not a DDS file");
    let u = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().expect("4"));
    let height = u(12);
    let width = u(16);
    let mips = u(28).max(1);
    let pf_flags = u(80);
    let fourcc = &b[84..88];
    let mut at = 128;
    let mut widen = None;
    let (format, srgb, bgr24) = if pf_flags & 4 != 0 {
        match fourcc {
            b"DXT1" => (Format::Bc1, false, false),
            b"DXT3" => (Format::Bc2, false, false),
            b"DXT5" => (Format::Bc3, false, false),
            b"ATI1" | b"BC4U" => (Format::Bc4, false, false),
            b"ATI2" | b"BC5U" => (Format::Bc5, false, false),
            b"DX10" => {
                ensure!(b.len() >= 148, "DX10 header cut short");
                at = 148;
                let (format, srgb, w) = pixel_layout(u(128))?;
                widen = w;
                (format, srgb, false)
            }
            f => bail!("DDS fourcc {:?} is not supported", String::from_utf8_lossy(f)),
        }
    } else {
        let bits = u(88);
        match bits {
            32 => {
                if u(92) == 0x00ff_0000 {
                    (Format::Bgra8, false, false)
                } else {
                    (Format::Rgba8, false, false)
                }
            }
            24 => {
                widen = Some(3);
                (Format::Rgba8, false, u(92) == 0x00ff_0000)
            }
            8 => {
                widen = Some(1);
                (Format::Rgba8, false, false)
            }
            _ => bail!("DDS with {bits}-bit pixels is not supported"),
        }
    };
    let mut levels = Vec::new();
    let mut rg16 = Vec::new();
    for m in 0..mips.min(32) {
        let (w, h) = ((width >> m).max(1), (height >> m).max(1));
        let (row, rows) = source_level_size(format, widen, w, h);
        let Some(size) = row.checked_mul(rows).filter(|&s| s <= b.len() - at) else {
            break;
        };
        if widen == Some(4) {
            rg16.push(b[at..at + size].to_vec());
        }
        let raw = b[at..at + size].to_vec();
        let level = if widen == Some(3) {
            raw.chunks_exact(3)
                .flat_map(|p| if bgr24 { [p[2], p[1], p[0], 255] } else { [p[0], p[1], p[2], 255] })
                .collect()
        } else {
            finish_level(widen, raw)
        };
        levels.push(level);
        at += size;
    }
    ensure!(!levels.is_empty(), "DDS has no pixel data");
    Ok(Texture { width, height, format, srgb, mips: levels, repeat: [true, true], rg16 })
}

/// A cube texture: six faces (+X, -X, +Y, -Y, +Z, -Z), each with its tight mip levels, top first.
pub struct CubeTexture {
    pub size: u32,
    pub format: Format,
    pub srgb: bool,
    pub faces: Vec<Vec<Vec<u8>>>,
}

/// Cube pixels of a packed blob: face after face, each level aligned to the image alignment.
pub fn unpack_cube(meta: &ImageMeta, blob: &[u8], first_mip: u32) -> Result<CubeTexture> {
    let (format, srgb, widen) = pixel_layout(meta.dxgi)?;
    ensure!(widen.is_none(), "cube texture format {} is not a plain pixel format", meta.dxgi);
    let mut at = 0usize;
    let mut faces = Vec::new();
    for _ in 0..6 {
        let mut mips = Vec::new();
        for m in first_mip..meta.mips {
            let (w, h) = ((meta.width >> m).max(1), (meta.height >> m).max(1));
            let (row, rows) = source_level_size(format, None, w, h);
            let pitch = row.next_multiple_of(meta.pitch_align);
            at = at.next_multiple_of(meta.image_align);
            let size = (rows - 1) * pitch + row;
            ensure!(at + size <= blob.len(), "cube blob too short ({} bytes)", blob.len());
            let mut tight = Vec::with_capacity(row * rows);
            for r in 0..rows {
                tight.extend_from_slice(&blob[at + r * pitch..at + r * pitch + row]);
            }
            mips.push(tight);
            at += size;
        }
        faces.push(mips);
    }
    Ok(CubeTexture { size: (meta.width >> first_mip).max(1), format, srgb, faces })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tile offsets that go backwards (tile 2 starts before tile 1) must be an error, not a wrapped
    /// size handed to the unchecked decompressor.
    #[test]
    fn gdeflate_backward_offsets_are_an_error() {
        let mut b = vec![4, 0xfb, 3, 0];
        b.extend(0u32.to_le_bytes());
        for o in [4u32, 8, 2] {
            b.extend(o.to_le_bytes());
        }
        b.extend([0u8; 16]);
        assert!(gdeflate_stream(&b).is_err());
    }

    /// A last-tile size past the end of the stream must be an error.
    #[test]
    fn gdeflate_tiles_past_the_stream_are_an_error() {
        let mut b = vec![4, 0xfb, 1, 0];
        b.extend(0u32.to_le_bytes());
        b.extend(0x7fff_0000u32.to_le_bytes());
        b.extend([0u8; 8]);
        assert!(gdeflate_stream(&b).is_err());
    }

    /// A DDS whose sizes overflow `row * rows` must not pass the length check.
    #[test]
    fn dds_with_huge_size_is_an_error() {
        let mut b = vec![0u8; 256];
        b[0..4].copy_from_slice(b"DDS ");
        b[12..16].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        b[16..20].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        b[88..92].copy_from_slice(&32u32.to_le_bytes());
        assert!(dds(&b).is_err());
    }

    /// More mip levels than a 32-bit size has halvings: stops instead of shifting past 31 bits.
    #[test]
    fn dds_with_too_many_mips_stops() {
        let mut b = vec![0u8; 128 + 4 * 40];
        b[0..4].copy_from_slice(b"DDS ");
        b[12..16].copy_from_slice(&1u32.to_le_bytes());
        b[16..20].copy_from_slice(&1u32.to_le_bytes());
        b[28..32].copy_from_slice(&40u32.to_le_bytes());
        b[88..92].copy_from_slice(&32u32.to_le_bytes());
        assert_eq!(dds(&b).unwrap().mips.len(), 32);
    }

    #[test]
    fn dds_24bit_bgr_and_8bit_widen_to_rgba8() {
        let mut bgr = vec![0u8; 128 + 6];
        bgr[0..4].copy_from_slice(b"DDS ");
        bgr[12..16].copy_from_slice(&1u32.to_le_bytes());
        bgr[16..20].copy_from_slice(&2u32.to_le_bytes());
        bgr[88..92].copy_from_slice(&24u32.to_le_bytes());
        bgr[92..96].copy_from_slice(&0x00ff_0000u32.to_le_bytes());
        bgr[128..134].copy_from_slice(&[10, 20, 30, 1, 2, 3]);
        let tex = dds(&bgr).unwrap();
        assert_eq!(tex.format, Format::Rgba8);
        assert_eq!(tex.mips[0], [30, 20, 10, 255, 3, 2, 1, 255]);

        let mut l8 = vec![0u8; 128 + 2];
        l8[0..4].copy_from_slice(b"DDS ");
        l8[12..16].copy_from_slice(&1u32.to_le_bytes());
        l8[16..20].copy_from_slice(&2u32.to_le_bytes());
        l8[88..92].copy_from_slice(&8u32.to_le_bytes());
        l8[128..130].copy_from_slice(&[42, 200]);
        let tex8 = dds(&l8).unwrap();
        assert_eq!(tex8.format, Format::Rgba8);
        assert_eq!(tex8.mips[0], [42, 42, 42, 255, 200, 200, 200, 255]);
    }
}
