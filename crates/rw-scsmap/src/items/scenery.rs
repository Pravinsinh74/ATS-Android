//! Models, buildings, curves, signs and other items of the `.aux` file.

use super::*;

wire_struct! {
    /// Vegetation setting of a bezier patch: the wiki's vegetation struct
    /// without its scale and start/end fields.
    pub struct BezierVegetation {
        pub name: Token,
        pub density: U16Tenths,
        pub high_poly_distance: U8Tenths,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Buildings {
    pub scheme: Token,
    pub look: Token,
    /// Present in ATS 1.32 (v855) before `node_uids`: item 8 at 3282 has 44 B before
    /// `stretch_coef` (3383..3387 = 1.0f) and `height_offsets` count (3387..3391 = 10).
    pub pre869_extra: u32,
    pub node_uids: [u64; 2],
    pub length: f32,
    pub random_seed: u32,
    pub stretch_coef: f32,
    pub height_offsets: Vec<f32>,
}

impl Wire for Buildings {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let scheme = r.read()?;
        let look = r.read()?;
        let pre869_extra = if r.version < 869 { r.read()? } else { 0 };
        Ok(Self {
            scheme,
            look,
            pre869_extra,
            node_uids: r.read()?,
            length: r.read()?,
            random_seed: r.read()?,
            stretch_coef: r.read()?,
            height_offsets: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.scheme);
        w.put(&self.look);
        if w.version < 869 {
            w.put(&self.pre869_extra);
        }
        w.put(&self.node_uids);
        w.put(&self.length);
        w.put(&self.random_seed);
        w.put(&self.stretch_coef);
        w.put(&self.height_offsets);
    }
}

wire_struct! {

    pub struct Subcurve {
        pub model: Token,
        pub flags: u32,
        pub random_seed: u32,
        pub stretch_coef: f32,
        pub scale: f32,
        pub fixed_step: f32,
        pub terrain_material: Token,
        pub terrain_color: u32,
        pub terrain_rotation: f32,
        pub first_part: Token,
        pub last_part: Token,
        pub center_part_variation: Token,
        pub look: Token,
        pub height_offsets: Vec<f32>,
        pub initial_height_offset: f32,
        pub start_offset: [f32; 2],
        pub end_offset: [f32; 2],
    }

    pub struct FarModelEntry {
        pub model: Token,
        pub scale: Float3,
    }

    pub struct Walker {
        pub name_prefix: Token,
        pub speed: f32,
        pub end_delay: f32,
        pub count: u32,
        pub width: f32,
        pub angle: f32,
        pub lengths: Vec<f32>,
        pub node_uids: Vec<u64>,
    }

    pub struct Hinge {
        pub model: Token,
        pub look: Token,
        pub node_uid: u64,
        pub min_rotation: f32,
        pub max_rotation: f32,
    }

    pub struct AnimatedModel {
        pub tags: Vec<Token>,
        pub model: Token,
        pub node_uid: u64,
    }

    pub struct CameraPoint {
        pub tags: Vec<Token>,
        pub node_uid: u64,
    }

    pub struct Keyframe {
        pub speed_easing: i32,
        pub rotation_easing: i32,
        pub speed_multiplier: f32,
        pub fov: f32,
        pub control_point1: Float3,
        pub control_point2: Float3,
    }

    pub struct CameraPath {
        pub tags: Vec<Token>,
        pub node_uids: Vec<u64>,
        pub track_node_uids: Vec<u64>,
        pub curve_control_node_uids: Vec<u64>,
        pub keyframes: Vec<Keyframe>,
        pub camera_speed: f32,
    }

    pub struct Hookup {
        pub name: ScsString,
        pub node_uid: u64,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub model: Token,
    pub look: Token,
    pub variant: Token,
    pub additional_parts: Vec<Token>,
    pub node_uid: u64,
    pub scale: Float3,
    pub terrain_material: Token,
    pub terrain_color: u32,
    pub terrain_rotation: f32,
}

impl Wire for Model {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self {
            model: r.read()?,
            look: r.read()?,
            variant: r.read()?,
            additional_parts: r.read()?,
            node_uid: r.read()?,
            scale: r.read()?,
            terrain_material: r.read()?,
            // ATS 1.32 (v855) Model body is 56 B (item 1 at 899..1012 -> item 2 kdop ends at 1064).
            terrain_color: if r.version >= 869 { r.read()? } else { 0 },
            terrain_rotation: if r.version >= 888 { r.read()? } else { 0.0 },
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.model);
        w.put(&self.look);
        w.put(&self.variant);
        w.put(&self.additional_parts);
        w.put(&self.node_uid);
        w.put(&self.scale);
        w.put(&self.terrain_material);
        if w.version >= 869 {
            w.put(&self.terrain_color);
        }
        if w.version >= 888 {
            w.put(&self.terrain_rotation);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FarModel {
    pub half_size: [f32; 2],
    pub models: Vec<FarModelEntry>,
    pub child_uids: Vec<u64>,
    pub node_uids: Vec<u64>,
}

impl Wire for FarModel {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let half_size = r.read()?;
        let models = r.read()?;
        let child_uids = if r.version >= 888 { r.read()? } else { Vec::new() };
        let node_uids = r.read()?;
        Ok(Self { half_size, models, child_uids, node_uids })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.half_size);
        w.put(&self.models);
        if w.version >= 888 {
            w.put(&self.child_uids);
        }
        w.put(&self.node_uids);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BezierPatch {
    pub control_points: [Float3; 16],
    pub x_tessellation: u16,
    pub z_tessellation: u16,
    pub node_uid: u64,
    pub random_seed: u32,
    pub vegetation: [BezierVegetation; 3],
    pub vegetation_spheres: Vec<VegetationSphere>,
    pub terrain: QuadInfo,
}

impl Wire for BezierPatch {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let control_points = r.read()?;
        let x_tessellation = r.read()?;
        let z_tessellation = r.read()?;
        if (869..884).contains(&r.version) {
            let _uv_rotation: f32 = r.read()?;
        }
        Ok(Self {
            control_points,
            x_tessellation,
            z_tessellation,
            node_uid: r.read()?,
            random_seed: r.read()?,
            vegetation: r.read()?,
            vegetation_spheres: r.read()?,
            terrain: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.control_points);
        w.put(&self.x_tessellation);
        w.put(&self.z_tessellation);
        if (869..884).contains(&w.version) {
            w.put(&0.0f32);
        }
        w.put(&self.node_uid);
        w.put(&self.random_seed);
        w.put(&self.vegetation);
        w.put(&self.vegetation_spheres);
        w.put(&self.terrain);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mover {
    pub tags: Vec<Token>,
    pub model: Token,
    pub look: Token,
    pub variant: Token,
    pub speed: f32,
    pub end_delay: f32,
    pub width: f32,
    pub count: u32,
    pub lengths: Vec<f32>,
    pub node_uids: Vec<u64>,
}

impl Wire for Mover {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 869 {
            // Verified against real ATS 1.32 (v855) sec-0019+0009.aux item 654 (141254..141363).
            let model = r.read()?;
            let look = r.read()?;
            let speed = r.read()?;
            let end_delay = r.read()?;
            let count = r.read()?;
            let width = r.read()?;
            let node_uids = r.read()?;
            return Ok(Self {
                tags: Vec::new(),
                model,
                look,
                variant: Token::default(),
                speed,
                end_delay,
                width,
                count,
                lengths: Vec::new(),
                node_uids,
            });
        }
        Ok(Self {
            tags: r.read()?,
            model: r.read()?,
            look: r.read()?,
            variant: if r.version >= 888 { r.read()? } else { Token::default() },
            speed: r.read()?,
            end_delay: r.read()?,
            width: r.read()?,
            count: r.read()?,
            lengths: r.read()?,
            node_uids: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        if w.version < 869 {
            w.put(&self.model);
            w.put(&self.look);
            w.put(&self.speed);
            w.put(&self.end_delay);
            w.put(&self.count);
            w.put(&self.width);
            w.put(&self.node_uids);
            return;
        }
        w.put(&self.tags);
        w.put(&self.model);
        w.put(&self.look);
        if w.version >= 888 {
            w.put(&self.variant);
        }
        w.put(&self.speed);
        w.put(&self.end_delay);
        w.put(&self.width);
        w.put(&self.count);
        w.put(&self.lengths);
        w.put(&self.node_uids);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvironmentArea {
    pub half_size: [f32; 2],
    pub fog_mask_preset: i32,
    pub climate: Since<901, Token>,
    pub reflection_cube: Since<901, Token>,
    pub node_uid: u64,
}

impl Wire for EnvironmentArea {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self {
            half_size: r.read()?,
            fog_mask_preset: if r.version >= 888 { r.read()? } else { 0 },
            climate: r.read()?,
            reflection_cube: r.read()?,
            node_uid: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.half_size);
        if w.version >= 888 {
            w.put(&self.fog_mask_preset);
        }
        w.put(&self.climate);
        w.put(&self.reflection_cube);
        w.put(&self.node_uid);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sound {
    pub sound: Token,
    pub reverb: Token,
    pub area_size: [f32; 2],
    pub node_uid: u64,
}

impl Wire for Sound {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 888 {
            let sound = r.read()?;
            let _full: f32 = r.read()?;
            let _act: f32 = r.read()?;
            let _flags: u32 = r.read()?;
            let node_uid = r.read()?;
            Ok(Self { sound, reverb: Token::default(), area_size: [0.0; 2], node_uid })
        } else {
            Ok(Self { sound: r.read()?, reverb: r.read()?, area_size: r.read()?, node_uid: r.read()? })
        }
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.sound);
        if w.version < 888 {
            w.put(&0.0f32);
            w.put(&0.0f32);
            w.put(&0u32);
        } else {
            w.put(&self.reverb);
            w.put(&self.area_size);
        }
        w.put(&self.node_uid);
    }
}

wire_struct! {

    pub struct SignBoard {
        pub road: Token,
        pub city1: Token,
        pub city2: Token,
    }

    pub struct SignAttributeOverride {
        pub id: u32,
        pub area_name: Token,
        pub attributes: Vec<SignAttribute>,
    }

    /// An item grouping `.aux` items; their data and nodes live inside it.
    pub struct Compound {
        pub node_uid: u64,
        pub items: Vec<Item>,
        pub nodes: Vec<Node>,
    }
}

/// A curve model placed along a path. Up to version 906 a curve places one
/// scheme; 907 allows four, selected by a slot mask.
#[derive(Debug, Clone, PartialEq)]
pub enum Curve {
    Single(CurveSingle),
    Multi(CurveMulti),
}

impl Default for Curve {
    fn default() -> Self {
        Self::Multi(CurveMulti::default())
    }
}

/// Layout before version 907.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveSingle {
    pub model: Token,
    pub node_uids: [u64; 4],
    pub length: f32,
    pub random_seed: u32,
    pub stretch_coef: f32,
    pub scale: f32,
    pub fixed_step: f32,
    pub terrain_material: Token,
    pub terrain_color: u32,
    pub terrain_rotation: f32,
    pub first_part: Token,
    pub last_part: Token,
    pub center_part_variation: Token,
    pub look: Token,
    pub height_offsets: Vec<f32>,
}

impl Wire for CurveSingle {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let model = r.read()?;
        let node_uids = if r.version >= 889 {
            r.read()?
        } else {
            let pair: [u64; 2] = r.read()?;
            [pair[0], pair[1], 0, 0]
        };
        let length = r.read()?;
        let random_seed = r.read()?;
        let stretch_coef = r.read()?;
        let scale = r.read()?;
        let fixed_step = r.read()?;
        let terrain_material = r.read()?;
        let terrain_color = r.read()?;
        let terrain_rotation = if r.version >= 888 { r.read()? } else { 0.0 };
        Ok(Self {
            model,
            node_uids,
            length,
            random_seed,
            stretch_coef,
            scale,
            fixed_step,
            terrain_material,
            terrain_color,
            terrain_rotation,
            first_part: r.read()?,
            last_part: r.read()?,
            center_part_variation: r.read()?,
            look: r.read()?,
            height_offsets: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.model);
        if w.version >= 889 {
            w.put(&self.node_uids);
        } else {
            w.put(&[self.node_uids[0], self.node_uids[1]]);
        }
        w.put(&self.length);
        w.put(&self.random_seed);
        w.put(&self.stretch_coef);
        w.put(&self.scale);
        w.put(&self.fixed_step);
        w.put(&self.terrain_material);
        w.put(&self.terrain_color);
        if w.version >= 888 {
            w.put(&self.terrain_rotation);
        }
        w.put(&self.first_part);
        w.put(&self.last_part);
        w.put(&self.center_part_variation);
        w.put(&self.look);
        w.put(&self.height_offsets);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveMulti {
    pub node_uids: [u64; 4],
    pub length: f32,
    pub subcurve_mask: u32,
    /// One per set bit of the mask, lowest slot first.
    pub subcurves: Vec<Subcurve>,
}

impl Wire for Curve {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 907 {
            return Ok(Self::Single(r.read()?));
        }
        let node_uids = r.read()?;
        let length = r.read()?;
        let subcurve_mask: u32 = r.read()?;
        let subcurves = r.list((subcurve_mask & 0xf).count_ones() as usize)?;
        Ok(Self::Multi(CurveMulti {
            node_uids,
            length,
            subcurve_mask,
            subcurves,
        }))
    }
    /// The variant must match the writer's version.
    fn write(&self, w: &mut Writer) {
        match self {
            Self::Single(curve) => {
                assert!(w.version < 907, "single-scheme curve cannot be written as version 907");
                w.put(curve);
            }
            Self::Multi(curve) => {
                assert!(w.version >= 907, "multi-scheme curve needs version 907");
                assert_eq!(
                    curve.subcurves.len(),
                    (curve.subcurve_mask & 0xf).count_ones() as usize,
                    "curve needs one subcurve per mask bit"
                );
                w.put(&curve.node_uids);
                w.put(&curve.length);
                w.put(&curve.subcurve_mask);
                w.list(&curve.subcurves);
            }
        }
    }
}

/// Value of an overridden sign template attribute.
#[derive(Debug, Clone, PartialEq)]
pub enum SignValue {
    Byte(i8),
    Int(i32),
    Uint(u32),
    Float(f32),
    Text(ScsString),
    Ulong(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignAttribute {
    pub index: u32,
    pub value: SignValue,
}

impl Default for SignAttribute {
    fn default() -> Self {
        Self {
            index: 0,
            value: SignValue::Byte(0),
        }
    }
}

impl Wire for SignAttribute {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let kind: u16 = r.read()?;
        let index = r.read()?;
        let value = match kind {
            1 => SignValue::Byte(r.read()?),
            2 => SignValue::Int(r.read()?),
            3 => SignValue::Uint(r.read()?),
            4 => SignValue::Float(r.read()?),
            5 => SignValue::Text(r.read()?),
            6 => SignValue::Ulong(r.read()?),
            other => return Err(r.error(format!("unknown sign attribute type {other}"))),
        };
        Ok(Self { index, value })
    }
    fn write(&self, w: &mut Writer) {
        let kind: u16 = match self.value {
            SignValue::Byte(_) => 1,
            SignValue::Int(_) => 2,
            SignValue::Uint(_) => 3,
            SignValue::Float(_) => 4,
            SignValue::Text(_) => 5,
            SignValue::Ulong(_) => 6,
        };
        w.put(&kind);
        w.put(&self.index);
        match &self.value {
            SignValue::Byte(v) => w.put(v),
            SignValue::Int(v) => w.put(v),
            SignValue::Uint(v) => w.put(v),
            SignValue::Float(v) => w.put(v),
            SignValue::Text(v) => w.put(v),
            SignValue::Ulong(v) => w.put(v),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sign {
    pub model: Token,
    pub node_uid: u64,
    pub look: Token,
    pub variant: Token,
    /// Legacy navigation boards, counted by a single byte.
    pub boards: Vec<SignBoard>,
    pub override_template: ScsString,
    /// The two lists below exist only when `override_template` is not empty.
    pub board_overrides: Since<906, Vec<BoardOverride>>,
    pub overrides: Vec<SignAttributeOverride>,
}

impl Wire for Sign {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let model = r.read()?;
        let node_uid = r.read()?;
        let (look, variant, boards) = if r.version >= 875 {
            let look = r.read()?;
            let variant = r.read()?;
            let board_count: u8 = r.read()?;
            let boards = r.list(usize::from(board_count))?;
            (look, variant, boards)
        } else {
            (Token::default(), Token::default(), r.list(3)?)
        };
        let override_template: ScsString = r.read()?;
        let (board_overrides, overrides) = if override_template.is_empty() {
            (Since(None), Vec::new())
        } else {
            (r.read()?, r.read()?)
        };
        Ok(Self {
            model,
            node_uid,
            look,
            variant,
            boards,
            override_template,
            board_overrides,
            overrides,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("model");
        w.put(&self.model);
        w.put(&self.node_uid);
        crate::wire::set_field("look");
        w.put(&self.look);
        crate::wire::set_field("variant");
        w.put(&self.variant);
        w.put(&u8::try_from(self.boards.len()).expect("more than 255 sign boards"));
        w.list(&self.boards);
        w.put(&self.override_template);
        if !self.override_template.is_empty() {
            w.put(&self.board_overrides);
            w.put(&self.overrides);
        }
    }
}
