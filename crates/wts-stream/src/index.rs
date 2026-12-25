//! Which sectors of a map exist, with a dense grid for constant-time lookup.

use crate::pos::SectorId;

/// "No sector here" in the grid.
const NONE: u32 = u32::MAX;

/// The sectors of one map. Each has a slot number `0..len()`, in sorted order.
#[derive(Debug, Clone)]
pub struct SectorIndex {
    ids: Vec<SectorId>,
    min: SectorId,
    w: i32,
    h: i32,
    grid: Vec<u32>,
}

impl SectorIndex {
    /// From the file names of a map folder (`map/<map>`): every
    /// `sec<x><z>.base` is a sector, other names are skipped.
    pub fn from_file_names<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Self {
        Self::from_ids(names.into_iter().filter_map(|n| {
            let n = n.as_ref();
            if n.ends_with(".base") { SectorId::parse(n) } else { None }
        }))
    }

    pub fn from_ids(ids: impl IntoIterator<Item = SectorId>) -> Self {
        let mut ids: Vec<SectorId> = ids.into_iter().collect();
        ids.sort_unstable();
        ids.dedup();
        let (mut min, mut max) = (SectorId::new(0, 0), SectorId::new(-1, -1));
        if let Some(f) = ids.first() {
            (min, max) = (*f, *f);
            for s in &ids {
                min = SectorId::new(min.x.min(s.x), min.z.min(s.z));
                max = SectorId::new(max.x.max(s.x), max.z.max(s.z));
            }
        }
        let (w, h) = (max.x - min.x + 1, max.z - min.z + 1);
        let mut grid = vec![NONE; (w as usize) * (h as usize)];
        for (i, s) in ids.iter().enumerate() {
            grid[((s.z - min.z) as usize) * (w as usize) + (s.x - min.x) as usize] = i as u32;
        }
        SectorIndex { ids, min, w, h, grid }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Every sector, sorted by `(x, z)`; the position is the slot number.
    pub fn ids(&self) -> &[SectorId] {
        &self.ids
    }

    pub fn id(&self, slot: u32) -> SectorId {
        self.ids[slot as usize]
    }

    /// The slot of a sector, or `None` when the map has no such sector.
    #[inline]
    pub fn slot(&self, id: SectorId) -> Option<u32> {
        let (x, z) = (id.x.wrapping_sub(self.min.x), id.z.wrapping_sub(self.min.z));
        if x < 0 || z < 0 || x >= self.w || z >= self.h {
            return None;
        }
        let s = self.grid[(z as usize) * (self.w as usize) + x as usize];
        (s != NONE).then_some(s)
    }

    pub fn contains(&self, id: SectorId) -> bool {
        self.slot(id).is_some()
    }

    /// The smallest and largest sector coordinates (inclusive).
    pub fn bounds(&self) -> (SectorId, SectorId) {
        (self.min, SectorId::new(self.min.x + self.w - 1, self.min.z + self.h - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup() {
        let ix = SectorIndex::from_file_names(["sec-0002+0001.base", "sec+0003-0004.base", "sec-0002+0001.aux", "x.txt", "sec-0002+0001.base"]);
        assert_eq!(ix.len(), 2);
        assert!(ix.contains(SectorId::new(-2, 1)) && ix.contains(SectorId::new(3, -4)));
        assert!(!ix.contains(SectorId::new(0, 0)) && !ix.contains(SectorId::new(100, 100)));
        assert_eq!(ix.bounds(), (SectorId::new(-2, -4), SectorId::new(3, 1)));
        assert_eq!(ix.id(ix.slot(SectorId::new(3, -4)).unwrap()), SectorId::new(3, -4));
        assert!(SectorIndex::from_ids([]).slot(SectorId::new(0, 0)).is_none());
    }
}
