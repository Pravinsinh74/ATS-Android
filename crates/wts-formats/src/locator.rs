//! Locators of a `.pmg` (version 0x15): named attachment points with a
//! position, a rotation and a scale, each owned by one part of the model.
//!
//! Source (public): mwl4's ConverterPIX, `structs/pmg_0x15.h`
//! (`pmg_locator_t`: name token, position, scale, rotation as w x y z,
//! hookup offset; 44 bytes) and `pmg_part_t` (name, piece count and first
//! piece, locator count and first locator; 24 bytes).

use anyhow::{Context, Result, ensure};

use crate::vfs::Vfs;

const PMG_MAGIC: u32 = u32::from_le_bytes([0x15, b'g', b'm', b'P']);
const PMG_MAGIC_14: u32 = u32::from_le_bytes([0x14, b'g', b'm', b'P']);
const PART: usize = 24;
const LOCATOR: usize = 44;

/// One attachment point, in the model's frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Locator {
    pub name: String,
    pub position: [f32; 3],
    /// Rotation as a quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    pub scale: f32,
    /// The part that owns it (index into the model's parts).
    pub part: usize,
}

fn u32_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).context("pmg cut short")?.try_into()?) as usize)
}

fn f32_at(b: &[u8], at: usize) -> Result<f32> {
    Ok(f32::from_le_bytes(b.get(at..at + 4).context("pmg cut short")?.try_into()?))
}

fn header_shift(pmg: &[u8]) -> Result<usize> {
    let magic = u32_at(pmg, 0)?;
    if magic == PMG_MAGIC as usize {
        Ok(0)
    } else if magic == PMG_MAGIC_14 as usize {
        Ok(8)
    } else {
        Err(anyhow::anyhow!("not a 0x14 or 0x15 pmg"))
    }
}

/// Every locator of a `.pmg` (0x14 or 0x15), in file order.
pub fn parse(pmg: &[u8]) -> Result<Vec<Locator>> {
    let shift = header_shift(pmg)?;
    let (part_count, count) = (u32_at(pmg, 8)?, u32_at(pmg, 0x14)?);
    let (part_off, off) = (u32_at(pmg, 0x4c - shift)?, u32_at(pmg, 0x50 - shift)?);
    ensure!(count <= pmg.len() / LOCATOR, "locator count {count} does not fit the file");
    let mut owner = vec![0usize; count];
    for part in 0..part_count {
        let p = part_off + part * PART;
        let (n, first) = (u32_at(pmg, p + 16)?, u32_at(pmg, p + 20)?);
        for o in owner.iter_mut().skip(first).take(n) {
            *o = part;
        }
    }
    let mut out = Vec::with_capacity(count);
    for (i, &part) in owner.iter().enumerate() {
        let o = off + i * LOCATOR;
        let name = crate::token_text(u64::from_le_bytes(pmg.get(o..o + 8).context("pmg cut short")?.try_into()?));
        let f = |k: usize| f32_at(pmg, o + 8 + 4 * k);
        out.push(Locator { name, position: [f(0)?, f(1)?, f(2)?], scale: f(3)?, rotation: [f(5)?, f(6)?, f(7)?, f(4)?], part });
    }
    Ok(out)
}

/// Locators of the model at `pmd` (the `.pmg` next to it).
pub fn load(vfs: &Vfs, pmd: &str) -> Result<Vec<Locator>> {
    let pmg = format!("{}.pmg", pmd.trim_start_matches('/').trim_end_matches(".pmd"));
    parse(&vfs.read(&pmg).with_context(|| pmg.clone())?).with_context(|| pmg.clone())
}

/// The hookup name of each locator, in file order (`None` where it has none).
/// A hookup names a unit under `/unit/hookup/` (a light source, a flare, a
/// particle emitter). Same public source as above: `pmg_locator_t` ends with
/// an `i32` offset into the file's string pool (-1 = none), and the header
/// holds the pool's offset at 0x58 and its size at 0x5c.
pub fn hookups(pmg: &[u8]) -> Result<Vec<Option<String>>> {
    let shift = header_shift(pmg)?;
    let (count, off) = (u32_at(pmg, 0x14)?, u32_at(pmg, 0x50 - shift)?);
    let (pool, pool_size) = (u32_at(pmg, 0x58 - shift)?, u32_at(pmg, 0x5c - shift)?);
    let pool = pmg.get(pool..pool + pool_size).context("pmg cut short")?;
    (0..count)
        .map(|i| {
            let at = u32_at(pmg, off + i * LOCATOR + 40)?;
            Ok(pool.get(at..).map(|s| String::from_utf8_lossy(&s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]).into_owned()).filter(|s| !s.is_empty()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A locator count no file could hold is an error, not a giant allocation.
    #[test]
    fn huge_locator_count_is_an_error() {
        let mut b = vec![0u8; 0x70];
        b[0..4].copy_from_slice(&super::PMG_MAGIC.to_le_bytes());
        b[0x14..0x18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(super::parse(&b).is_err());
    }

    fn fixture() -> Vec<u8> {
        let mut b = vec![0u8; 0xb1];
        for (at, value) in [(0, PMG_MAGIC), (8, 1), (0x14, 1), (0x4c, 0x60), (0x50, 0x78), (0x58, 0xac), (0x5c, 5)] {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        b[0x70..0x74].copy_from_slice(&1u32.to_le_bytes());
        b[0x78..0x80].copy_from_slice(&crate::token("lamp").to_le_bytes());
        for (i, value) in [1.0f32, 2.0, 3.0, 1.5, 1.0, 0.1, 0.2, 0.3].into_iter().enumerate() {
            b[0x80 + i * 4..0x84 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
        b[0xac..].copy_from_slice(b"lamp\0");
        b
    }

    #[test]
    fn reads_generated_locator_and_hookup() {
        let b = fixture();
        let locators = parse(&b).unwrap();
        assert_eq!(locators.len(), 1);
        assert_eq!(locators[0].name, "lamp");
        assert_eq!(locators[0].position, [1.0, 2.0, 3.0]);
        assert_eq!(locators[0].scale, 1.5);
        assert_eq!(locators[0].rotation, [0.1, 0.2, 0.3, 1.0]);
        assert_eq!(locators[0].part, 0);
        assert_eq!(hookups(&b).unwrap(), vec![Some("lamp".into())]);
    }

    #[test]
    fn rejects_a_short_locator() {
        let mut b = fixture();
        b[0x50..0x54].copy_from_slice(&0x90u32.to_le_bytes());
        assert!(parse(&b).is_err());
    }
}
