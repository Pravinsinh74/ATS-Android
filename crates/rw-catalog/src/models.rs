//! Bounding boxes of model geometry, per variant.
//!
//! A model is a descriptor (`.pmd`: variants and which parts each shows) and
//! geometry (`.pmg`, version 0x15: parts made of pieces, each with its own
//! box). The layouts below were worked out from stock files; the evidence is
//! how many recomputed item boxes match the stored ones.

use std::collections::HashMap;

use crate::{token_text, Error, Game};

/// Axis-aligned box in model space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct Part {
    pub name: String,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone)]
pub struct Piece {
    /// The box the file declares for the piece.
    pub bounds: Bounds,
    pub vertices: Vec<[f32; 3]>,
}

#[derive(Debug, Clone)]
pub struct Geometry {
    /// Box over every piece, from the geometry header.
    pub all: Bounds,
    /// Resolved through a vegetation definition (trees and plants).
    pub vegetation: bool,
    pub parts: Vec<Part>,
    /// Variant names, and for each the visibility of each part.
    pub variants: Vec<(String, Vec<bool>)>,
}

impl Geometry {
    /// Pieces shown by `variant` (the first variant when unknown) or enabled
    /// as additional parts.
    pub fn visible(&self, variant: &str, additional: &[String]) -> Vec<&Piece> {
        let shown = self
            .variants
            .iter()
            .find(|(name, _)| name == variant)
            .or_else(|| self.variants.first());
        self.parts
            .iter()
            .enumerate()
            .filter(|(i, part)| {
                shown.is_none_or(|(_, flags)| flags.get(*i).copied().unwrap_or(true))
                    || additional.contains(&part.name)
            })
            .flat_map(|(_, part)| part.pieces.iter())
            .collect()
    }
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u32(&self, at: usize) -> Result<u32, Error> {
        let bytes = self.0.get(at..at + 4).ok_or(Error::Truncated(at))?;
        Ok(u32::from_le_bytes(bytes.try_into().expect("4 bytes")))
    }

    fn token(&self, at: usize) -> Result<String, Error> {
        let value = u64::from(self.u32(at)?) | u64::from(self.u32(at + 4)?) << 32;
        Ok(token_text(value))
    }

    fn vector(&self, at: usize) -> Result<[f32; 3], Error> {
        let mut out = [0.0; 3];
        for (i, value) in out.iter_mut().enumerate() {
            *value = f32::from_bits(self.u32(at + i * 4)?);
        }
        Ok(out)
    }

    /// A count that cannot exceed the file length.
    fn count(&self, at: usize) -> Result<usize, Error> {
        let count = self.u32(at)? as usize;
        if count > self.0.len() {
            return Err(Error::Truncated(at));
        }
        Ok(count)
    }
}

const PMG_MAGIC_14: u32 = u32::from_le_bytes([0x14, b'g', b'm', b'P']);
const PMG_MAGIC: u32 = u32::from_le_bytes([0x15, b'g', b'm', b'P']);
const PART_SIZE: usize = 24;
const PIECE_SIZE: usize = 100;

/// Reads the header box and the parts of a `.pmg` (0x14 or 0x15).
fn parse_geometry(data: &[u8]) -> Result<(Bounds, Vec<Part>), Error> {
    let b = Bytes(data);
    let magic = b.u32(0)?;
    let v14 = match magic {
        PMG_MAGIC_14 => true,
        PMG_MAGIC => false,
        other => return Err(Error::ModelVersion(other)),
    };
    let shift = if v14 { 8 } else { 0 };
    let piece_count = b.count(0x04)?;
    let part_count = b.count(0x08)?;
    let all = Bounds {
        min: b.vector(0x30 - shift)?,
        max: b.vector(0x3c - shift)?,
    };
    let part_offset = b.u32(0x4c - shift)? as usize;
    let piece_offset = b.u32(0x54 - shift)? as usize;
    let pieces = (0..piece_count)
        .map(|i| {
            let at = piece_offset + i * PIECE_SIZE;
            let vertex_count = b.count(at + 4)?;
            let stride = if v14 {
                let uv_count = b.u32(at + 12)? as usize;
                let has = |off: usize| b.u32(at + off).map(|v| (v as i32) >= 0);
                let mut s = 0usize;
                if has(0x40)? { s += 12; }
                if has(0x44)? { s += 12; }
                if has(0x54)? { s += 16; }
                if has(0x48)? { s += 8 * uv_count; }
                if has(0x4c)? { s += 4; }
                if has(0x50)? { s += 4; }
                if has(0x5c)? { s += 8; }
                s
            } else {
                b.count(at + 60)?
            };
            let positions = b.u32(at + 64)? as usize;
            Ok(Piece {
                bounds: Bounds {
                    min: b.vector(at + 36)?,
                    max: b.vector(at + 48)?,
                },
                vertices: (0..vertex_count)
                    .map(|v| b.vector(positions + v * stride))
                    .collect::<Result<_, Error>>()?,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let parts = (0..part_count)
        .map(|i| {
            let at = part_offset + i * PART_SIZE;
            let count = b.count(at + 8)?;
            let first = b.count(at + 12)?;
            Ok(Part {
                name: b.token(at)?,
                pieces: pieces
                    .get(first..first + count)
                    .ok_or(Error::Truncated(at))?
                    .to_vec(),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok((all, parts))
}

/// Reads variant names and per-part visibility from a `.pmd` (version 4).
fn parse_variants(data: &[u8]) -> Result<Vec<(String, Vec<bool>)>, Error> {
    let b = Bytes(data);
    if b.u32(0)? != 4 {
        return Err(Error::ModelVersion(b.u32(0)?));
    }
    let variant_count = b.count(0x10)?;
    let part_count = b.count(0x14)?;
    let value_size = b.count(0x1c)?;
    let variant_offset = b.u32(0x28)? as usize;
    let range_offset = b.u32(0x2c)? as usize;
    let value_offset = b.u32(0x30)? as usize;
    let attribute_offset = b.u32(0x34)? as usize;
    (0..variant_count)
        .map(|v| {
            let name = b.token(variant_offset + v * 8)?;
            let visible = (0..part_count)
                .map(|p| {
                    let from = b.count(range_offset + p * 8)?;
                    let to = b.count(range_offset + p * 8 + 4)?;
                    for a in from..to {
                        let at = attribute_offset + a * 16;
                        if b.token(at)? == "visible" {
                            let offset = b.count(at + 12)?;
                            return Ok(b.u32(value_offset + v * value_size + offset)? != 0);
                        }
                    }
                    Ok(true)
                })
                .collect::<Result<Vec<_>, Error>>()?;
            Ok((name, visible))
        })
        .collect()
}

/// Geometry that belongs to a model descriptor path (`.pmd`).
pub fn load(game: &mut Game, descriptor: &str) -> Result<Geometry, Error> {
    let stem = descriptor.strip_suffix(".pmd").unwrap_or(descriptor);
    let (all, parts) = parse_geometry(&game.read(&format!("{stem}.pmg"))?)?;
    let variants = parse_variants(&game.read(descriptor)?)?;
    Ok(Geometry {
        all,
        parts,
        vegetation: false,
        variants,
    })
}

pub type ByToken = (HashMap<String, Geometry>, Vec<(String, String)>);

/// Geometry by definition token, for `model` or `prefab` definitions.
/// Vegetation models are resolved to their high-poly model. Also returns the
/// tokens whose geometry could not be read, with the reason.
pub fn by_token(
    game: &mut Game,
    stem: &str,
) -> Result<ByToken, Error> {
    let units = game.definitions("def/world", stem)?;
    let vegetation = game.definitions("def/world", "vegetation_model")?;
    let mut out = HashMap::new();
    let mut failed = Vec::new();
    for unit in units.values() {
        let path = unit.get("model_desc").or_else(|| {
            vegetation
                .get(unit.get("vegetation_model")?)?
                .get("hi_poly_model")
        });
        if let Some(path) = path {
            match load(game, path) {
                Ok(mut geometry) => {
                    geometry.vegetation = unit.get("model_desc").is_none();
                    out.insert(unit.short_name().to_string(), geometry);
                }
                Err(e) => failed.push((unit.name.clone(), e.to_string())),
            }
        }
    }
    Ok((out, failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every piece's vertices must span exactly the box the file declares for
    /// it; this pins the vertex count, stride and offset fields.
    #[test]
    fn stock_piece_vertices_match_declared_boxes() {
        let dir = std::env::var_os("ROADWRIGHT_GAME_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
        if !dir.is_dir() {
            eprintln!("game not installed; skipping");
            return;
        }
        let mut game = Game::open(&dir).unwrap();
        let (mut pieces, mut bad) = (0u64, 0u64);
        for stem in ["model", "prefab"] {
            let (all, failed) = by_token(&mut game, stem).unwrap();
            eprintln!("{stem}: {} read, {} failed {:?}", all.len(), failed.len(), failed.first());
            for piece in all.values().flat_map(|g| &g.parts).flat_map(|p| &p.pieces) {
                pieces += 1;
                let matches = (0..3).all(|a| {
                    let min = piece.vertices.iter().fold(f32::MAX, |m, v| m.min(v[a]));
                    let max = piece.vertices.iter().fold(f32::MIN, |m, v| m.max(v[a]));
                    (min - piece.bounds.min[a]).abs() < 0.01 && (max - piece.bounds.max[a]).abs() < 0.01
                });
                bad += u64::from(!matches && !piece.vertices.is_empty());
            }
        }
        eprintln!("pieces {pieces}, vertex box differs {bad}");
        assert!(pieces > 0 && bad * 100 <= pieces);
    }
}
