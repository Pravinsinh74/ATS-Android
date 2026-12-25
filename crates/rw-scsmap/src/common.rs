//! Structures shared by several file kinds and item types.

use crate::primitives::{Coord, S8Of127, Token, U16Tenths, U8Tenths};
use crate::wire::{wire_struct, Reader, Wire, WireResult, Writer};

/// Oldest and newest map format versions this crate lays out.
pub const MIN_VERSION: u32 = 855;
pub const MAX_VERSION: u32 = 907;

/// Header of every map file except `.desc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub core_map_version: u32,
    pub game_id: Token,
    pub game_map_version: u32,
}

impl Wire for Header {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let core_map_version: u32 = r.read()?;
        if !(MIN_VERSION..=MAX_VERSION).contains(&core_map_version) {
            return Err(r.error(format!(
                "unsupported map format version {core_map_version} \
                 (supported: {MIN_VERSION} to {MAX_VERSION})"
            )));
        }
        r.version = core_map_version;
        Ok(Self {
            core_map_version,
            game_id: r.read()?,
            game_map_version: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.version = self.core_map_version;
        w.put(&self.core_map_version);
        w.put(&self.game_id);
        w.put(&self.game_map_version);
    }
}

wire_struct! {
    pub struct Float3 {
        pub x: f32,
        pub y: f32,
        pub z: f32,
    }

    pub struct Node {
        pub uid: u64,
        /// Global position.
        pub position: [Coord; 3],
        /// Quaternion, scalar part first.
        pub rotation: [f32; 4],
        pub backward_item_uid: u64,
        pub forward_item_uid: u64,
        pub flags: u32,
    }

    /// Bounding volume: five minimums, five maximums.
    pub struct Kdop {
        pub minimums: [f32; 5],
        pub maximums: [f32; 5],
    }

    /// Start of every item, after the `u32` item type.
    pub struct ItemHeader {
        pub uid: u64,
        pub kdop: Kdop,
        pub flags: u32,
        pub view_distance: U8Tenths,
    }

    pub struct Vegetation {
        pub name: Token,
        pub density: U16Tenths,
        pub high_poly_distance: U8Tenths,
        pub scale_type: u8,
        pub start: U16Tenths,
        pub end: U16Tenths,
    }

    pub struct VegetationSphere {
        pub center: Float3,
        pub radius: f32,
        pub kind: u32,
    }

    /// An overridden terrain vertex position or normal.
    pub struct QuadVector {
        pub x: u16,
        pub y: u16,
        pub value: Float3,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuadMaterial {
    pub material: Token,
    /// Added in map version 884.
    pub rotation: u16,
}

impl Wire for QuadMaterial {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self {
            material: r.read()?,
            rotation: if r.version >= 884 { r.read()? } else { 0 },
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("material");
        w.put(&self.material);
        if w.version >= 884 {
            w.put(&self.rotation);
        }
    }
}

/// Terrain quad settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuadInfo {
    pub materials: Vec<QuadMaterial>,
    pub colors: Vec<u32>,
    pub size_x: u16,
    pub size_y: u16,
    /// One packed value per quad.
    pub quads: Vec<u32>,
    pub offsets: Vec<QuadVector>,
    pub normals: Vec<QuadVector>,
}

impl Wire for QuadInfo {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let material_count: u16 = r.read()?;
        let materials = r.list(usize::from(material_count))?;
        let color_count: u16 = r.read()?;
        let colors = r.list(usize::from(color_count))?;
        let size_x: u16 = r.read()?;
        let size_y: u16 = r.read()?;
        let quads: Vec<u32> = r.read()?;
        // Verified against real ATS 1.32 (v855) sec-0019+0009.{data,aux}:
        // QuadInfo stores `u32` storage_size + `quads`, with neither `offsets` nor `normals`.
        let (offsets, normals) = if r.version >= 869 {
            (r.read()?, r.read()?)
        } else {
            (Vec::new(), Vec::new())
        };
        Ok(Self {
            materials,
            colors,
            size_x,
            size_y,
            quads,
            offsets,
            normals,
        })
    }
    fn write(&self, w: &mut Writer) {
        let short = |n: usize| u16::try_from(n).expect("quad info list longer than u16::MAX");
        w.put(&short(self.materials.len()));
        w.list(&self.materials);
        w.put(&short(self.colors.len()));
        w.list(&self.colors);
        w.put(&self.size_x);
        w.put(&self.size_y);
        w.put(&self.quads);
        if w.version >= 869 {
            w.put(&self.offsets);
            w.put(&self.normals);
        }
    }
}

/// Override of one board area of a template sign.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardOverride {
    pub area_name: Token,
    pub flags: u8,
    /// Present if flag bit 0 is set.
    pub offset: Option<[S8Of127; 2]>,
    /// Present if flag bit 1 is set.
    pub board: Option<Token>,
}

impl Wire for BoardOverride {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let area_name = r.read()?;
        let flags: u8 = r.read()?;
        let offset = if flags & 1 != 0 {
            Some(r.read()?)
        } else {
            None
        };
        let board = if flags & 2 != 0 {
            Some(r.read()?)
        } else {
            None
        };
        Ok(Self {
            area_name,
            flags,
            offset,
            board,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("area_name");
        w.put(&self.area_name);
        w.put(&self.flags);
        if self.flags & 1 != 0 {
            w.put(&self.offset.unwrap_or_default());
        }
        if self.flags & 2 != 0 {
            crate::wire::set_field("board");
            w.put(&self.board.unwrap_or_default());
        }
    }
}
