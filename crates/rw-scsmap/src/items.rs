//! Every map item type. A struct here holds what follows the common
//! [`ItemHeader`]; the item type id is implied by the [`ItemData`] variant.
//!
//! Layouts follow the community map-docs wiki. Where stock files disagree with
//! it, the difference is listed in `docs/format-notes.md`.

use crate::common::{
    BoardOverride, Float3, ItemHeader, Node, QuadInfo, Vegetation, VegetationSphere,
};
use crate::primitives::{ScsString, S16Hundredths, S32Hundredths, Token, U16Tenths, U8Tenths};
use crate::wire::{wire_struct, Reader, Since, Wire, WireResult, Writer};

mod roads;
mod scenery;
mod triggers;

pub use roads::*;
pub use scenery::*;
pub use triggers::*;

macro_rules! item_types {
    ($($id:literal => $variant:ident,)*) => {
        /// Type-specific part of an item.
        #[derive(Debug, Clone, PartialEq)]
        pub enum ItemData {
            $($variant(Box<$variant>),)*
        }

        impl ItemData {
            pub fn type_id(&self) -> u32 {
                match self { $(Self::$variant(_) => $id,)* }
            }

            pub fn name(&self) -> &'static str {
                match self { $(Self::$variant(_) => stringify!($variant),)* }
            }

            fn read_body(type_id: u32, r: &mut Reader<'_>) -> WireResult<Self> {
                match type_id {
                    $($id => Ok(Self::$variant(Box::new(r.read()?))),)*
                    other => Err(r.error(format!("unknown item type {other} (0x{other:02x})"))),
                }
            }

            fn write_body(&self, w: &mut Writer) {
                match self { $(Self::$variant(body) => w.put(body.as_ref()),)* }
            }
        }

        /// Name of an item type id, if it is a known one.
        pub fn type_name(type_id: u32) -> Option<&'static str> {
            match type_id {
                $($id => Some(stringify!($variant)),)*
                _ => None,
            }
        }
    };
}

item_types! {
    0x01 => Terrain,
    0x02 => Buildings,
    0x03 => Road,
    0x04 => Prefab,
    0x05 => Model,
    0x06 => Company,
    0x07 => Service,
    0x08 => CutPlane,
    0x09 => Mover,
    0x0B => EnvironmentArea,
    0x0C => City,
    0x0D => Hinge,
    0x0F => AnimatedModel,
    0x12 => MapOverlay,
    0x13 => Ferry,
    0x15 => Sound,
    0x16 => Garage,
    0x17 => CameraPoint,
    0x1C => Walker,
    0x22 => Trigger,
    0x23 => FuelPump,
    0x24 => Sign,
    0x25 => BusStop,
    0x26 => TrafficArea,
    0x27 => BezierPatch,
    0x28 => Compound,
    0x29 => Trajectory,
    0x2A => MapArea,
    0x2B => FarModel,
    0x2C => Curve,
    0x2D => CameraPath,
    0x2E => Cutscene,
    0x2F => Hookup,
    0x30 => VisibilityArea,
    0x31 => Gate,
}

/// One map item as stored in a `.base`, `.aux` or `.snd` file or a compound.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub header: ItemHeader,
    pub data: ItemData,
}

impl Wire for Item {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let type_id: u32 = r.read()?;
        let header = r.read()?;
        Ok(Self {
            header,
            data: ItemData::read_body(type_id, r)?,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("");
        w.put(&self.data.type_id());
        w.put(&self.header);
        self.data.write_body(w);
    }
}

impl ItemData {
    /// UIDs of the nodes the item refers to, in file order. For items with
    /// several kinds of node (prefab slaves, gates with trigger nodes) this is
    /// all of them; the item's own node comes first.
    pub fn node_uids(&self) -> Vec<u64> {
        use ItemData::*;
        match self {
            Terrain(i) => vec![i.node0_uid, i.node1_uid],
            Buildings(i) => i.node_uids.to_vec(),
            Road(i) => vec![i.node0_uid, i.node1_uid],
            Prefab(i) => i.head.node_uids.clone(),
            Model(i) => vec![i.node_uid],
            Company(i) => [vec![i.node_uid], i.spawn_node_uids.clone()].concat(),
            Service(i) => [vec![i.node_uid], i.trailer_node_uids.clone()].concat(),
            CutPlane(i) => i.node_uids.clone(),
            Mover(i) => i.node_uids.clone(),
            EnvironmentArea(i) => vec![i.node_uid],
            City(i) => vec![i.node_uid],
            Hinge(i) => vec![i.node_uid],
            AnimatedModel(i) => vec![i.node_uid],
            MapOverlay(i) => vec![i.node_uid],
            Ferry(i) => vec![i.node_uid],
            Sound(i) => vec![i.node_uid],
            Garage(i) => [vec![i.node_uid], i.trailer_node_uids.clone()].concat(),
            CameraPoint(i) => vec![i.node_uid],
            Walker(i) => i.node_uids.clone(),
            Trigger(i) => i.node_uids.clone(),
            FuelPump(i) => [vec![i.node_uid], i.node_uids.clone()].concat(),
            Sign(i) => vec![i.node_uid],
            BusStop(i) => vec![i.node_uid],
            TrafficArea(i) => i.node_uids.clone(),
            BezierPatch(i) => vec![i.node_uid],
            // A compound's children and their nodes are stored inside it.
            Compound(i) => vec![i.node_uid],
            Trajectory(i) => i.node_uids.clone(),
            MapArea(i) => i.node_uids.clone(),
            FarModel(i) => i.node_uids.clone(),
            Curve(i) => match &**i {
                scenery::Curve::Single(c) => c.node_uids.to_vec(),
                scenery::Curve::Multi(c) => c.node_uids.to_vec(),
            },
            CameraPath(i) => [
                i.node_uids.clone(),
                i.track_node_uids.clone(),
                i.curve_control_node_uids.clone(),
            ]
            .concat(),
            Cutscene(i) => vec![i.node_uid],
            Hookup(i) => vec![i.node_uid],
            VisibilityArea(i) => vec![i.node_uid],
            Gate(i) => i.node_uids.clone(),
        }
    }
}
