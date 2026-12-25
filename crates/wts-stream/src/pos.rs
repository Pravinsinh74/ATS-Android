//! World positions and the sector grid.
//!
//! The grid is the SCS map sector grid: squares of [`SECTOR_SIZE`] = 4000 m on
//! the ground plane (X east, Z south, Y up). Sector `(x, z)` covers
//! `[x * 4000, (x + 1) * 4000)` on X and the same on Z, and its file is
//! `sec<x><z>` with signed four-digit numbers, for example `sec-0012+0003`.
//! Source: the SCS modding wiki (map format) and the `rw-scsmap` parser; it is
//! the same grid `wts-world::map` uses.
//!
//! World positions are `f64`. Static content is stored as a sector id plus
//! `f32` sector-local coordinates (0..4000 m). The only place a world position
//! becomes `f32` is [`to_render_space`]: the sector origin minus the camera,
//! both `f64`, cast once. The streamer keeps loaded sectors within
//! [`MAX_RENDER_OFFSET`] of the camera, so nothing larger reaches `f32`.

use glam::{DVec3, Vec3};

/// Sector edge in metres.
pub const SECTOR_SIZE: f64 = 4000.0;

/// The largest sector offset (metres, per axis) that may reach `f32`. At this
/// distance one `f32` step is about 1 mm.
pub const MAX_RENDER_OFFSET: f64 = 16_000.0;

/// A position in the world frame, metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WorldPos(pub DVec3);

impl WorldPos {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        WorldPos(DVec3::new(x, y, z))
    }

    /// The sector this position is in.
    pub fn sector(self) -> SectorId {
        SectorId { x: (self.0.x / SECTOR_SIZE).floor() as i32, z: (self.0.z / SECTOR_SIZE).floor() as i32 }
    }

    /// The sector and the `f32` position inside it (X and Z in 0..4000).
    pub fn to_sector_local(self) -> (SectorId, Vec3) {
        let s = self.sector();
        (s, (self.0 - s.origin()).as_vec3())
    }

    /// The world position of a sector-local point.
    pub fn from_sector_local(sector: SectorId, local: Vec3) -> Self {
        WorldPos(sector.origin() + local.as_dvec3())
    }
}

/// A sector of the SCS grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct SectorId {
    pub x: i32,
    pub z: i32,
}

impl SectorId {
    pub const fn new(x: i32, z: i32) -> Self {
        SectorId { x, z }
    }

    /// The sector's minimum corner at height 0, in the world frame.
    pub fn origin(self) -> DVec3 {
        DVec3::new(f64::from(self.x) * SECTOR_SIZE, 0.0, f64::from(self.z) * SECTOR_SIZE)
    }

    /// Distance on the ground plane from `p` to the nearest point of this
    /// sector's square (0 when `p` is over it).
    pub fn ground_distance(self, p: WorldPos) -> f64 {
        let o = self.origin();
        let dx = (o.x - p.0.x).max(p.0.x - (o.x + SECTOR_SIZE)).max(0.0);
        let dz = (o.z - p.0.z).max(p.0.z - (o.z + SECTOR_SIZE)).max(0.0);
        (dx * dx + dz * dz).sqrt()
    }

    /// Parses a sector file name or stem: `sec-0012+0003` or
    /// `sec-0012+0003.base`. Other names give `None`.
    pub fn parse(name: &str) -> Option<Self> {
        let stem = name.strip_suffix(".base").unwrap_or(name);
        let s = stem.strip_prefix("sec")?;
        if s.len() != 10 || !s.is_char_boundary(5) {
            return None;
        }
        Some(SectorId { x: s[0..5].parse().ok()?, z: s[5..10].parse().ok()? })
    }
}

/// The `f32` offset of a sector for this frame: add it to the sector-local
/// position of anything in the sector to get its camera-relative position.
///
/// The subtraction is done in `f64` and cast once, so the result does not
/// depend on how far the camera and the sector are from the world origin.
pub fn to_render_space(camera: WorldPos, sector: SectorId) -> Vec3 {
    let d = sector.origin() - camera.0;
    debug_assert!(
        d.x.abs() <= MAX_RENDER_OFFSET && d.z.abs() <= MAX_RENDER_OFFSET,
        "sector {sector:?} is {d:?} from the camera: too far for f32"
    );
    d.as_vec3()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_names() {
        assert_eq!(SectorId::parse("sec-0012+0003.base"), Some(SectorId::new(-12, 3)));
        assert_eq!(SectorId::parse("sec+0000-0001"), Some(SectorId::new(0, -1)));
        assert_eq!(SectorId::parse("sec-0012+0003.aux"), None);
        assert_eq!(SectorId::parse("usa.mbd"), None);
    }

    #[test]
    fn sector_of_position() {
        assert_eq!(WorldPos::new(-0.5, 10.0, 3999.9).sector(), SectorId::new(-1, 0));
        assert_eq!(WorldPos::new(4000.0, 0.0, -4000.0).sector(), SectorId::new(1, -1));
        let p = WorldPos::new(-47_123.25, 310.5, 12_001.75);
        let (s, l) = p.to_sector_local();
        assert!(l.x >= 0.0 && l.x < 4000.0 && l.z >= 0.0 && l.z < 4000.0);
        assert_eq!(WorldPos::from_sector_local(s, l), p);
    }
}
