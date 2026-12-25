//! Software BC1–BC7 to RGBA8 decoding for GPUs without native `textureCompressionBC`
//! (most Android Adreno and Mali mobile GPUs). Uses `bcdec_rs`, already a workspace dep.

use wts_formats::texture::Format;

/// Returns true for desktop BC block-compressed formats that need decoding when `!ctx.has_bc`.
pub fn is_bc(fmt: Format) -> bool {
    matches!(
        fmt,
        Format::Bc1 | Format::Bc2 | Format::Bc3 | Format::Bc4 | Format::Bc5 | Format::Bc7
    )
}

/// Decodes `block_row_count` rows of 4x4 BC blocks starting at `start_block_row` into tightly
/// packed RGBA8 texels written into `dst`.
///
/// `w` and `h` are the mip level's dimensions in texels. Each block row covers up to 4 texel rows
/// (`(block_row_count * 4).min(h - start_block_row * 4)`), so `dst` must hold at least
/// `w * actual_texel_rows * 4` bytes.
pub fn decode_bc_rows(
    fmt: Format,
    src: &[u8],
    w: u32,
    h: u32,
    start_block_row: u32,
    block_row_count: u32,
    dst: &mut [u8],
) {
    let bw = w.div_ceil(4) as usize;
    let bpb = match fmt {
        Format::Bc1 | Format::Bc4 => 8usize,
        Format::Bc2 | Format::Bc3 | Format::Bc5 | Format::Bc7 => 16usize,
        _ => return,
    };
    let w_usize = w as usize;
    let h_usize = h as usize;
    let y_start = (start_block_row * 4) as usize;
    let y_end = ((start_block_row + block_row_count) * 4).min(h) as usize;

    let mut blk = [0u8; 64];
    for by in start_block_row..(start_block_row + block_row_count) {
        let by_usize = by as usize;
        let base_y = by_usize * 4;
        if base_y >= y_end {
            break;
        }
        for bx in 0..bw {
            let at = (by_usize * bw + bx) * bpb;
            let Some(b) = src.get(at..at + bpb) else {
                continue;
            };
            match fmt {
                Format::Bc1 => bcdec_rs::bc1(b, &mut blk, 16),
                Format::Bc2 => bcdec_rs::bc2(b, &mut blk, 16),
                Format::Bc3 => bcdec_rs::bc3(b, &mut blk, 16),
                Format::Bc4 => bcdec_rs::bc4(b, &mut blk, 4, false),
                Format::Bc5 => bcdec_rs::bc5(b, &mut blk, 8, false),
                Format::Bc7 => bcdec_rs::bc7(b, &mut blk, 16),
                _ => unreachable!(),
            }
            let base_x = bx * 4;
            for r in 0..4usize {
                let py = base_y + r;
                if py >= y_end || py >= h_usize {
                    break;
                }
                let local_y = py - y_start;
                for c in 0..4usize {
                    let px = base_x + c;
                    if px >= w_usize {
                        break;
                    }
                    let idx = r * 4 + c;
                    let rgba = match fmt {
                        Format::Bc4 => [blk[idx], blk[idx], blk[idx], 255],
                        Format::Bc5 => [blk[idx * 2], blk[idx * 2 + 1], 255, 255],
                        _ => [blk[idx * 4], blk[idx * 4 + 1], blk[idx * 4 + 2], blk[idx * 4 + 3]],
                    };
                    let off = (local_y * w_usize + px) * 4;
                    if off + 4 <= dst.len() {
                        dst[off..off + 4].copy_from_slice(&rgba);
                    }
                }
            }
        }
    }
}

/// Decodes a complete BC mip level into tightly packed RGBA8 (`w * h * 4` bytes).
pub fn decode_bc_full(fmt: Format, src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut dst = vec![0u8; w as usize * h as usize * 4];
    let rows = h.div_ceil(4);
    decode_bc_rows(fmt, src, w, h, 0, rows, &mut dst);
    dst
}
