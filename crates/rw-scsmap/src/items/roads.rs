//! Roads, prefabs and terrain, including the `.data` payloads.

use super::*;

wire_struct! {
    pub struct Railing {
        pub model: Token,
        pub offset: S16Hundredths,
    }

    pub struct RailingPair {
        pub right: Railing,
        pub left: Railing,
    }

    pub struct RoadModel {
        pub model: Token,
        pub offset: S16Hundredths,
        pub distance: S16Hundredths,
    }

    pub struct RoadSide {
        pub models: [RoadModel; 2],
        pub terrain_size: U16Tenths,
        pub vegetation: [Vegetation; 3],
        pub sidewalk: Token,
        pub terrain: QuadInfo,
    }

    pub struct EdgeOverride {
        pub position: i16,
        pub count: u16,
        pub edge: Token,
        pub look: Since<905, Token>,
    }

    pub struct VariantOverride {
        pub position: i16,
        pub count: u16,
        pub variant: Token,
    }

    pub struct EdgeLooks {
        pub right_edge_right: Token,
        pub right_edge_left: Token,
        pub left_edge_right: Token,
        pub left_edge_left: Token,
    }

    pub struct PrefabNode {
        pub terrain_profile: Token,
        pub terrain_profile_coef: f32,
    }

    /// Base part of a prefab.
    pub struct PrefabHead {
        pub model: Token,
        pub variant: Token,
        pub additional_parts: Vec<Token>,
        pub node_uids: Vec<u64>,
        pub slave_uids: Vec<u64>,
        pub ferry_link_uid: u64,
        pub origin_index: u16,
    }

    pub struct PrefabNodeTerrain {
        pub terrain_size: U16Tenths,
        pub detail_vegetation_min: u16,
        pub detail_vegetation_max: u16,
        pub vegetation: [Vegetation; 2],
    }

    /// A named planting part of a prefab (`veg_1`..`veg_4`) with two vegetation
    /// sets, 32 bytes.
    pub struct PrefabVegetationPart {
        pub part_name: Token,
        pub vegetation1: Token,
        pub density1: U16Tenths,
        pub scale1: u16,
        pub vegetation2: Token,
        pub density2: U16Tenths,
        pub scale2: u16,
    }

    pub struct PrefabCorner {
        pub model: Token,
        pub variant: Token,
        pub look: Token,
    }
}

/// Base part of a road.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Road {
    pub road_flags: u32,
    pub road_look: Token,
    pub right_lanes_variant: Token,
    pub left_lanes_variant: Token,
    pub right_template_variant: Token,
    pub left_template_variant: Token,
    pub right_edge_right: Token,
    pub right_edge_left: Token,
    pub left_edge_right: Token,
    pub left_edge_left: Token,
    pub right_profile: Token,
    pub right_profile_coef: f32,
    pub left_profile: Token,
    pub left_profile_coef: f32,
    pub right_template_look: Token,
    pub left_template_look: Token,
    pub road_material: Token,
    pub railings: [RailingPair; 3],
    pub right_road_height: S32Hundredths,
    pub left_road_height: S32Hundredths,
    pub node0_uid: u64,
    pub node1_uid: u64,
    pub length: f32,
}

impl Wire for Road {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let road_flags = r.read()?;
        let road_look = r.read()?;
        let right_lanes_variant = r.read()?;
        let left_lanes_variant = r.read()?;
        let (right_template_variant, left_template_variant) = if r.version >= 875 {
            (r.read()?, r.read()?)
        } else {
            (Token::default(), Token::default())
        };
        Ok(Self {
            road_flags,
            road_look,
            right_lanes_variant,
            left_lanes_variant,
            right_template_variant,
            left_template_variant,
            right_edge_right: r.read()?,
            right_edge_left: r.read()?,
            left_edge_right: r.read()?,
            left_edge_left: r.read()?,
            right_profile: r.read()?,
            right_profile_coef: r.read()?,
            left_profile: r.read()?,
            left_profile_coef: r.read()?,
            right_template_look: r.read()?,
            left_template_look: r.read()?,
            road_material: r.read()?,
            railings: r.read()?,
            right_road_height: r.read()?,
            left_road_height: r.read()?,
            node0_uid: r.read()?,
            node1_uid: r.read()?,
            length: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.road_flags);
        w.put(&self.road_look);
        w.put(&self.right_lanes_variant);
        w.put(&self.left_lanes_variant);
        if w.version >= 875 {
            w.put(&self.right_template_variant);
            w.put(&self.left_template_variant);
        }
        w.put(&self.right_edge_right);
        w.put(&self.right_edge_left);
        w.put(&self.left_edge_right);
        w.put(&self.left_edge_left);
        w.put(&self.right_profile);
        w.put(&self.right_profile_coef);
        w.put(&self.left_profile);
        w.put(&self.left_profile_coef);
        w.put(&self.right_template_look);
        w.put(&self.left_template_look);
        w.put(&self.road_material);
        w.put(&self.railings);
        w.put(&self.right_road_height);
        w.put(&self.left_road_height);
        w.put(&self.node0_uid);
        w.put(&self.node1_uid);
        w.put(&self.length);
    }
}

/// `.data` payload of a road.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoadData {
    pub overlay_scheme: Token,
    pub right: RoadSide,
    pub left: RoadSide,
    pub center_material: Token,
    pub center_material_color: u32,
    pub center_material_rotation: u16,
    pub random_seed: u32,
    pub previous_length: Since<903, f32>,
    pub center_vegetation: Token,
    pub center_vegetation_density: u16,
    pub center_vegetation_scale: u8,
    pub center_vegetation_offset: u8,
    pub left_detail_vegetation_min: u16,
    pub right_detail_vegetation_min: u16,
    pub left_detail_vegetation: u16,
    pub right_detail_vegetation: u16,
    pub vegetation_spheres: Vec<VegetationSphere>,
    pub left_additional_parts: Vec<Token>,
    pub right_additional_parts: Vec<Token>,
    pub left_edge_overrides: Vec<EdgeOverride>,
    pub right_edge_overrides: Vec<EdgeOverride>,
    pub left_variant_overrides: Vec<VariantOverride>,
    pub right_variant_overrides: Vec<VariantOverride>,
    pub edge_looks: Since<905, EdgeLooks>,
}

impl Wire for RoadData {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let overlay_scheme = r.read()?;
        let right = r.read()?;
        let left = r.read()?;
        let center_material = r.read()?;
        // Verified in ATS 1.32 (v855) RoadData #13: 3476..3512 is exactly 36 B between
        // left.terrain end (3476) and next entry UID (3512).
        let center_material_color = if r.version >= 869 { r.read()? } else { 0 };
        let center_material_rotation = if r.version >= 889 { r.read()? } else { 0 };
        let random_seed = r.read()?;
        let previous_length = r.read()?;
        let center_vegetation = r.read()?;
        let center_vegetation_density = r.read()?;
        let center_vegetation_scale = r.read()?;
        let center_vegetation_offset = r.read()?;
        let left_detail_vegetation_min = r.read()?;
        let right_detail_vegetation_min = r.read()?;
        let left_detail_vegetation = r.read()?;
        let right_detail_vegetation = r.read()?;
        let vegetation_spheres = r.read()?;
        let (left_additional_parts, right_additional_parts) = if r.version >= 875 {
            (r.read()?, r.read()?)
        } else {
            (Vec::new(), Vec::new())
        };
        let (left_edge_overrides, right_edge_overrides, left_variant_overrides, right_variant_overrides) =
            if r.version >= 888 {
                (r.read()?, r.read()?, r.read()?, r.read()?)
            } else {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new())
            };
        if (875..884).contains(&r.version) {
            let _: [f32; 2] = r.read()?;
        }
        let edge_looks = r.read()?;
        Ok(Self {
            overlay_scheme,
            right,
            left,
            center_material,
            center_material_color,
            center_material_rotation,
            random_seed,
            previous_length,
            center_vegetation,
            center_vegetation_density,
            center_vegetation_scale,
            center_vegetation_offset,
            left_detail_vegetation_min,
            right_detail_vegetation_min,
            left_detail_vegetation,
            right_detail_vegetation,
            vegetation_spheres,
            left_additional_parts,
            right_additional_parts,
            left_edge_overrides,
            right_edge_overrides,
            left_variant_overrides,
            right_variant_overrides,
            edge_looks,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.put(&self.overlay_scheme);
        w.put(&self.right);
        w.put(&self.left);
        w.put(&self.center_material);
        if w.version >= 869 {
            w.put(&self.center_material_color);
        }
        if w.version >= 889 {
            w.put(&self.center_material_rotation);
        }
        w.put(&self.random_seed);
        w.put(&self.previous_length);
        w.put(&self.center_vegetation);
        w.put(&self.center_vegetation_density);
        w.put(&self.center_vegetation_scale);
        w.put(&self.center_vegetation_offset);
        w.put(&self.left_detail_vegetation_min);
        w.put(&self.right_detail_vegetation_min);
        w.put(&self.left_detail_vegetation);
        w.put(&self.right_detail_vegetation);
        w.put(&self.vegetation_spheres);
        if w.version >= 875 {
            w.put(&self.left_additional_parts);
            w.put(&self.right_additional_parts);
        }
        if w.version >= 888 {
            w.put(&self.left_edge_overrides);
            w.put(&self.right_edge_overrides);
            w.put(&self.left_variant_overrides);
            w.put(&self.right_variant_overrides);
        }
        if (875..884).contains(&w.version) {
            w.put(&[0.0f32; 2]);
        }
        w.put(&self.edge_looks);
    }
}

/// `.data` payload of a prefab.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrefabData {
    pub look: Token,
    pub node_terrain: [PrefabNodeTerrain; 6],
    pub vegetation_parts: Vec<PrefabVegetationPart>,
    pub random_seed: u32,
    pub vegetation_spheres: Vec<VegetationSphere>,
    pub corners: [PrefabCorner; 6],
    pub quads: [QuadInfo; 6],
}

impl Wire for PrefabData {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let count = if r.version >= 884 { 6 } else { 4 };
        let look = r.read()?;
        let mut node_terrain: [PrefabNodeTerrain; 6] = Default::default();
        for slot in node_terrain.iter_mut().take(count) {
            *slot = if (875..884).contains(&r.version) {
                let terrain_size = r.read()?;
                let detail_vegetation_min = r.read()?;
                let detail_vegetation_max = r.read()?;
                let _: f32 = r.read()?;
                let vegetation = r.read()?;
                PrefabNodeTerrain { terrain_size, detail_vegetation_min, detail_vegetation_max, vegetation }
            } else {
                r.read()?
            };
        }
        let vegetation_parts = r.read()?;
        let random_seed = r.read()?;
        let vegetation_spheres = r.read()?;
        let mut corners: [PrefabCorner; 6] = Default::default();
        for slot in corners.iter_mut().take(count) {
            *slot = r.read()?;
        }
        let mut quads: [QuadInfo; 6] = Default::default();
        for slot in quads.iter_mut().take(count) {
            *slot = r.read()?;
        }
        Ok(Self { look, node_terrain, vegetation_parts, random_seed, vegetation_spheres, corners, quads })
    }
    fn write(&self, w: &mut Writer) {
        let count = if w.version >= 884 { 6 } else { 4 };
        w.put(&self.look);
        for slot in self.node_terrain.iter().take(count) {
            w.put(slot);
        }
        w.put(&self.vegetation_parts);
        w.put(&self.random_seed);
        w.put(&self.vegetation_spheres);
        for slot in self.corners.iter().take(count) {
            w.put(slot);
        }
        for slot in self.quads.iter().take(count) {
            w.put(slot);
        }
    }
}

wire_struct! {

    pub struct TerrainSide {
        pub terrain_size: U16Tenths,
        pub profile: Token,
        pub profile_coef: f32,
        /// Profile of the previous terrain in the chain.
        pub previous_profile: Token,
        pub previous_profile_coef: f32,
        pub vegetation: [Vegetation; 3],
        pub detail_vegetation_min: u16,
        pub detail_vegetation_max: u16,
    }

    pub struct Terrain {
        pub node0_uid: u64,
        pub node1_uid: u64,
        pub node0_offset: Float3,
        pub node1_offset: Float3,
        pub length: f32,
        pub previous_length: Since<903, f32>,
        pub random_seed: u32,
        pub railings: [Railing; 3],
        pub right: TerrainSide,
        pub left: TerrainSide,
        pub vegetation_spheres: Vec<VegetationSphere>,
        pub right_terrain: QuadInfo,
        pub left_terrain: QuadInfo,
        pub right_edge: Token,
        pub right_edge_look: Token,
        pub left_edge: Token,
        pub left_edge_look: Token,
    }
}

/// Base part of a prefab, followed by per-node terrain and the semaphore
/// profile. The per-node list has no count of its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefab {
    pub head: PrefabHead,
    pub nodes: Vec<PrefabNode>,
    pub semaphore_profile: Token,
}

impl Wire for Prefab {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let head: PrefabHead = r.read()?;
        let nodes = r.list(head.node_uids.len())?;
        Ok(Self {
            head,
            nodes,
            semaphore_profile: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        assert_eq!(
            self.nodes.len(),
            self.head.node_uids.len(),
            "prefab needs one node info per node"
        );
        w.put(&self.head);
        w.list(&self.nodes);
        crate::wire::set_field("semaphore_profile");
        w.put(&self.semaphore_profile);
    }
}
