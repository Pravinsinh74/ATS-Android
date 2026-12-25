//! Layouts the stock files do not exercise (version 907 curves and sign board
//! overrides): these can only be checked for self-consistency.

use rw_scsmap::{Header, Item, ItemData, Kdop, Sector, Token};

fn header(version: u32) -> Header {
    Header {
        core_map_version: version,
        game_id: "euro2".parse::<Token>().unwrap(),
        game_map_version: 3,
    }
}

fn sector(version: u32, data: ItemData) -> Sector {
    Sector {
        header: header(version),
        items: vec![Item {
            header: rw_scsmap::common::ItemHeader {
                uid: 7,
                kdop: Kdop::default(),
                flags: 0,
                view_distance: Default::default(),
            },
            data,
        }],
        nodes: Vec::new(),
        visibility_area_children: Vec::new(),
    }
}

#[test]
fn curve_907_round_trips() {
    use rw_scsmap::items::{Curve, CurveMulti, Subcurve};
    let curve = Curve::Multi(CurveMulti {
        node_uids: [1, 2, 3, 4],
        length: 12.5,
        subcurve_mask: 0b0101,
        subcurves: vec![Subcurve::default(), Subcurve::default()],
    });
    let s = sector(907, ItemData::Curve(Box::new(curve)));
    let bytes = s.to_bytes();
    let again = Sector::parse(&bytes).unwrap();
    assert_eq!(again, s);
    assert_eq!(again.to_bytes(), bytes);
}

#[test]
fn sign_with_board_overrides_round_trips_at_906() {
    use rw_scsmap::items::Sign;
    let sign = Sign {
        override_template: rw_scsmap::ScsString(b"tmpl".to_vec()),
        board_overrides: rw_scsmap::wire::Since(Some(Vec::new())),
        ..Default::default()
    };
    let s = sector(906, ItemData::Sign(Box::new(sign)));
    let bytes = s.to_bytes();
    assert_eq!(Sector::parse(&bytes).unwrap().to_bytes(), bytes);
}

#[test]
fn prefab_vegetation_part_fields_sit_at_the_spec_offsets() {
    use rw_scsmap::items::PrefabVegetationPart;
    use rw_scsmap::wire::{Reader, Writer};
    let token = |s: &str| s.parse::<Token>().unwrap();
    // +0 part, +8 set 1, +16 density 1, +18 scale 1, +20 set 2, +28 density 2, +30 scale 2.
    let mut bytes = Vec::new();
    bytes.extend(token("veg_1").0.to_le_bytes());
    bytes.extend(token("or_4").0.to_le_bytes());
    bytes.extend(1500u16.to_le_bytes());
    bytes.extend(3u16.to_le_bytes());
    bytes.extend(token("or_9").0.to_le_bytes());
    bytes.extend(4000u16.to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    assert_eq!(bytes.len(), 32);
    let part: PrefabVegetationPart = Reader::new(&bytes).read().unwrap();
    assert_eq!(part.part_name, token("veg_1"));
    assert_eq!(part.vegetation1, token("or_4"));
    assert_eq!((part.density1.to_f64(), part.scale1), (150.0, 3));
    assert_eq!(part.vegetation2, token("or_9"));
    assert_eq!((part.density2.to_f64(), part.scale2), (400.0, 2));
    let mut w = Writer::new(907);
    w.put(&part);
    assert_eq!(w.into_bytes(), bytes);
}

#[test]
fn quad_info_855_round_trips_exact_24b_sequence() {
    use rw_scsmap::common::QuadInfo;
    use rw_scsmap::wire::{Reader, Writer};
    // Exact 24-byte QuadInfo q1 sequence from ATS 1.32 (v855) PrefabData D[316..340]:
    // material_count(u16=1) + token(8B=0x0618) + color_count(u16=1) + color(4B=0x00ffffff)
    // + size_x(u16=6) + size_y(u16=0) + storage_size(u32=0), no offsets or normals.
    let bytes: [u8; 24] = [
        0x01, 0x00, // material_count = 1
        0x18, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // material = 0x0618
        0x01, 0x00, // color_count = 1
        0xff, 0xff, 0xff, 0x00, // color = 0x00ffffff
        0x06, 0x00, // size_x = 6
        0x00, 0x00, // size_y = 0
        0x00, 0x00, 0x00, 0x00, // storage_size = 0
    ];
    let mut r = Reader::new(&bytes);
    r.version = 855;
    let q: QuadInfo = r.read().unwrap();
    r.expect_end().unwrap();
    assert_eq!(q.materials.len(), 1);
    assert_eq!(q.materials[0].material.0, 0x0618);
    assert_eq!(q.colors, [0x00ff_ffff]);
    assert_eq!((q.size_x, q.size_y), (6, 0));
    assert!(q.quads.is_empty() && q.offsets.is_empty() && q.normals.is_empty());
    let mut w = Writer::new(855);
    w.put(&q);
    assert_eq!(w.into_bytes(), bytes);
}

#[test]
fn prefab_data_855_round_trips_exact_d316_to_d352() {
    use std::collections::HashMap;
    use rw_scsmap::common::{Header, QuadInfo, QuadMaterial};
    use rw_scsmap::files::{DataFile, DataKind, DataPayload};
    use rw_scsmap::items::PrefabData;
    use rw_scsmap::Token;

    let mk = |tok: u64, sx: u16, sy: u16| QuadInfo {
        materials: vec![QuadMaterial {
            material: Token(tok),
            rotation: 0,
        }],
        colors: vec![0x00ff_ffff],
        size_x: sx,
        size_y: sy,
        quads: Vec::new(),
        offsets: Vec::new(),
        normals: Vec::new(),
    };
    let mut pd = PrefabData::default();
    pd.quads[0] = mk(0x0000, 6, 0);
    pd.quads[1] = mk(0x0618, 6, 0);
    pd.quads[2] = mk(0x0001, 0, 0);
    let uid = 0x062c_b983_0a13_058d_u64;
    let df = DataFile {
        header: Header {
            core_map_version: 855,
            game_id: "ats".parse::<Token>().unwrap(),
            game_map_version: 1,
        },
        entries: vec![(uid, DataPayload::Prefab(Box::new(pd)))],
    };
    let bytes = df.to_bytes();
    // Reader::count reports pos AFTER reading the 4-byte u32, so error at 320 read D[316..320].
    assert_eq!(&bytes[316..320], &[0x01, 0x00, 0x18, 0x06]);
    assert_eq!(&bytes[326..332], &[0x01, 0x00, 0xff, 0xff, 0xff, 0x00]);
    assert_eq!(&bytes[340..344], &[0x01, 0x00, 0x01, 0x00]);
    let mut kinds = HashMap::new();
    kinds.insert(uid, DataKind::Prefab);
    let parsed = DataFile::parse(&bytes, &kinds).unwrap();
    assert_eq!(parsed, df);
    assert_eq!(parsed.to_bytes(), bytes);
}

#[test]
fn terrain_855_round_trips_exact_a843_to_a867() {
    use rw_scsmap::common::{QuadInfo, QuadMaterial};
    use rw_scsmap::items::Terrain;
    use rw_scsmap::Token;

    let mut terrain = Terrain::default();
    // 528B right_terrain: 2 + 8 + 2 + 4 + 2 + 2 + (9*14)*4 + 4 = 528 -> ends at byte 843.
    terrain.right_terrain = QuadInfo {
        materials: vec![QuadMaterial {
            material: Token(0x1111),
            rotation: 0,
        }],
        colors: vec![0x00ff_ffff],
        size_x: 9,
        size_y: 14,
        quads: vec![0; 9 * 14],
        offsets: Vec::new(),
        normals: Vec::new(),
    };
    // Exact left_terrain sequence from sec-0019+0009.aux A[843..867].
    terrain.left_terrain = QuadInfo {
        materials: vec![QuadMaterial {
            material: Token(0x27ca),
            rotation: 0,
        }],
        colors: vec![0x00ff_ffff],
        size_x: 0,
        size_y: 14,
        quads: Vec::new(),
        offsets: Vec::new(),
        normals: Vec::new(),
    };
    let s = sector(855, ItemData::Terrain(Box::new(terrain)));
    let bytes = s.to_bytes();
    // Reader::count reports pos AFTER reading the 4-byte u32, so error at 847 read A[843..847].
    assert_eq!(&bytes[843..847], &[0x01, 0x00, 0xca, 0x27]);
    assert_eq!(&bytes[853..863], &[0x01, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x0e, 0x00]);
    let parsed = Sector::parse(&bytes).unwrap();
    assert_eq!(parsed, s);
    assert_eq!(parsed.to_bytes(), bytes);
}

#[test]
fn quad_info_907_keeps_storage_size_rotation_and_normals() {
    use rw_scsmap::common::{Float3, QuadInfo, QuadMaterial, QuadVector};
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let q = QuadInfo {
        materials: vec![QuadMaterial {
            material: Token(0x0618),
            rotation: 2,
        }],
        colors: vec![0x00ff_ffff],
        size_x: 2,
        size_y: 1,
        quads: vec![0x11, 0x22],
        offsets: vec![QuadVector { x: 0, y: 1, value: Float3 { x: 0.0, y: 1.5, z: 0.0 } }],
        normals: vec![QuadVector { x: 0, y: 1, value: Float3 { x: 0.0, y: 1.0, z: 0.0 } }],
    };
    let mut w = Writer::new(907);
    w.put(&q);
    let bytes = w.into_bytes();
    // material_count(2) + mat(10) + color_count(2) + color(4) + sx(2) + sy(2) + storage_size(4)
    // + quads(8) + offsets(4+16) + normals(4+16) = 74 bytes.
    assert_eq!(bytes.len(), 74);
    let mut r = Reader::new(&bytes);
    r.version = 907;
    assert_eq!(r.read::<QuadInfo>().unwrap(), q);
    r.expect_end().unwrap();
}

#[test]
fn model_855_round_trips_56b_body() {
    use rw_scsmap::common::Float3;
    use rw_scsmap::items::Model;
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let m = Model {
        model: Token(0x1234),
        look: Token(0x5678),
        variant: Token(0x9abc),
        additional_parts: Vec::new(),
        node_uid: 0x062c_b983_00b3_090c,
        scale: Float3 { x: 1.0, y: 1.0, z: 1.0 },
        terrain_material: Token(0),
        terrain_color: 0,
        terrain_rotation: 0.0,
    };
    let mut w = Writer::new(855);
    w.put(&m);
    let bytes = w.into_bytes();
    assert_eq!(bytes.len(), 56);
    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<Model>().unwrap(), m);
    r.expect_end().unwrap();
}

#[test]
fn model_907_keeps_terrain_color_and_rotation() {
    use rw_scsmap::common::Float3;
    use rw_scsmap::items::Model;
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let m = Model {
        model: Token(0x1234),
        look: Token(0x5678),
        variant: Token(0x9abc),
        additional_parts: Vec::new(),
        node_uid: 42,
        scale: Float3 { x: 1.0, y: 1.0, z: 1.0 },
        terrain_material: Token(0x0618),
        terrain_color: 0x00ff_ffff,
        terrain_rotation: 1.5,
    };
    let mut w = Writer::new(907);
    w.put(&m);
    let bytes = w.into_bytes();
    assert_eq!(bytes.len(), 64);
    let mut r = Reader::new(&bytes);
    r.version = 907;
    assert_eq!(r.read::<Model>().unwrap(), m);
    r.expect_end().unwrap();
}

#[test]
fn buildings_855_round_trips_exact_item8_layout() {
    use rw_scsmap::items::Buildings;
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let b = Buildings {
        scheme: Token(0x1111),
        look: Token(0x2222),
        pre869_extra: 0,
        node_uids: [0x0102_0304_0506_0708, 0x062c_b983_f413_1088],
        length: f32::from_bits(0x42b8_2120), // 92.0647f
        random_seed: 0x0004_e3b4,            // 320436
        stretch_coef: 1.0,                   // 00 00 80 3f
        height_offsets: vec![
            f32::from_bits(0x3580_0000),
            f32::from_bits(0xb580_0000),
            f32::from_bits(0x3580_0000),
            f32::from_bits(0x3600_0000),
            f32::from_bits(0x3600_0000),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
    };
    let mut w = Writer::new(855);
    w.put(&b);
    let bytes = w.into_bytes();
    // 48 B before height_offsets count (3339 + 48 = 3387) + 4 B count + 10 * 4 B floats = 92 B.
    assert_eq!(&bytes[28..36], &0x062c_b983_f413_1088u64.to_le_bytes());
    assert_eq!(&bytes[36..40], &[0x20, 0x21, 0xb8, 0x42]);
    assert_eq!(&bytes[40..44], &[0xb4, 0xe3, 0x04, 0x00]);
    assert_eq!(&bytes[44..48], &[0x00, 0x00, 0x80, 0x3f]);
    assert_eq!(&bytes[48..52], &[0x0a, 0x00, 0x00, 0x00]);
    assert_eq!(bytes.len(), 92);

    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<Buildings>().unwrap(), b);
    r.expect_end().unwrap();
}

#[test]
fn buildings_907_omits_pre869_extra() {
    use rw_scsmap::items::Buildings;
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let b = Buildings {
        scheme: Token(0x1111),
        look: Token(0x2222),
        pre869_extra: 0,
        node_uids: [1, 2],
        length: 50.0,
        random_seed: 7,
        stretch_coef: 1.0,
        height_offsets: vec![0.0, 0.5],
    };
    let mut w = Writer::new(907);
    w.put(&b);
    let bytes = w.into_bytes();
    // 44 B before height_offsets count + 4 B count + 2 * 4 B floats = 56 B.
    assert_eq!(bytes.len(), 56);
    let mut r = Reader::new(&bytes);
    r.version = 907;
    assert_eq!(r.read::<Buildings>().unwrap(), b);
    r.expect_end().unwrap();
}

#[test]
fn road_data_855_round_trips() {
    use rw_scsmap::common::{QuadInfo, QuadMaterial};
    use rw_scsmap::items::{RoadData, RoadSide};
    use rw_scsmap::wire::{Reader, Writer, Since};
    use rw_scsmap::Token;

    let side = |sx: u16, sy: u16| RoadSide {
        terrain: QuadInfo {
            materials: vec![QuadMaterial {
                material: Token(0x0618),
                rotation: 0,
            }],
            colors: vec![0x00ff_ffff],
            size_x: sx,
            size_y: sy,
            quads: vec![0x1000_0210; usize::from(sx) * usize::from(sy)],
            offsets: Vec::new(),
            normals: Vec::new(),
        },
        ..Default::default()
    };
    let rd = RoadData {
        right: side(2, 3),
        left: side(1, 2),
        center_material: Token(0x0618),
        center_vegetation_density: 4000,
        left_detail_vegetation_min: 50,
        right_detail_vegetation_min: 50,
        left_detail_vegetation: 571,
        right_detail_vegetation: 571,
        previous_length: Since::default(),
        edge_looks: Since::default(),
        ..Default::default()
    };
    let mut w = Writer::new(855);
    w.put(&rd);
    let bytes = w.into_bytes();
    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<RoadData>().unwrap(), rd);
    r.expect_end().unwrap();
}

#[test]
fn quad_info_855_storage_size_no_offsets_no_normals() {
    use rw_scsmap::common::{QuadInfo, QuadMaterial};
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let q = QuadInfo {
        materials: vec![QuadMaterial {
            material: Token(0x0618),
            rotation: 0,
        }],
        colors: vec![0x00ff_ffff],
        size_x: 2,
        size_y: 2,
        quads: vec![0x1000_0510, 0x1000_0011, 0x1000_0a10, 0x0000_0000],
        offsets: Vec::new(),
        normals: Vec::new(),
    };
    let mut w = Writer::new(855);
    w.put(&q);
    let bytes = w.into_bytes();
    // m(2+8) + c(2+4) + sx(2) + sy(2) + storage_size(4) + quads(4*4) = 40 bytes.
    assert_eq!(bytes.len(), 40);
    assert_eq!(&bytes[20..24], &4u32.to_le_bytes()); // storage_size before quads
    assert_eq!(&bytes[24..28], &0x1000_0510u32.to_le_bytes()); // first quad right after storage_size

    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<QuadInfo>().unwrap(), q);
    r.expect_end().unwrap();
}

#[test]
fn mover_855_round_trips_without_tags_or_lengths() {
    use rw_scsmap::items::Mover;
    use rw_scsmap::wire::{Reader, Writer};
    use rw_scsmap::Token;

    let m = Mover {
        model: Token(0x4e1f58),
        look: Token(0x046d),
        speed: 0.0,
        end_delay: 0.0,
        count: 1,
        width: f32::from_bits(0x4157_c000),
        node_uids: vec![0x062c_b983_c4b3_1b5f, 0x062c_b983_6973_1b60],
        ..Default::default()
    };
    let mut w = Writer::new(855);
    w.put(&m);
    let bytes = w.into_bytes();
    // 8 + 8 + 4 + 4 + 4 + 4 + 4 + 16 = 52 bytes.
    assert_eq!(bytes.len(), 52);
    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<Mover>().unwrap(), m);
    r.expect_end().unwrap();
}

#[test]
fn road_data_855_exact_entry13_layout_36b_tail() {
    use rw_scsmap::common::{QuadInfo, QuadMaterial};
    use rw_scsmap::items::{RoadData, RoadSide};
    use rw_scsmap::wire::{Reader, Since, Writer};
    use rw_scsmap::Token;

    let side = |sx: u16, sy: u16| RoadSide {
        terrain: QuadInfo {
            materials: vec![
                QuadMaterial { material: Token(1), rotation: 0 },
                QuadMaterial { material: Token(2), rotation: 0 },
                QuadMaterial { material: Token(3), rotation: 0 },
            ],
            colors: vec![0x00ff_ffff],
            size_x: sx,
            size_y: sy,
            quads: vec![0x1000_0210; usize::from(sx) * usize::from(sy)],
            offsets: Vec::new(),
            normals: Vec::new(),
        },
        ..Default::default()
    };
    let rd = RoadData {
        right: side(10, 9),
        left: side(11, 9),
        center_material: Token(0x0618), // "120"
        center_material_color: 0,
        random_seed: 0,
        center_vegetation: Token(0),
        center_vegetation_density: 4000,
        center_vegetation_scale: 0,
        center_vegetation_offset: 0,
        left_detail_vegetation_min: 50,
        right_detail_vegetation_min: 50,
        left_detail_vegetation: 571,
        right_detail_vegetation: 571,
        previous_length: Since::default(),
        edge_looks: Since::default(),
        ..Default::default()
    };
    let mut w = Writer::new(855);
    w.put(&rd);
    let bytes = w.into_bytes();

    // overlay(8) + R(82 + 36 + 4 + 360 = 482) + L(82 + 36 + 4 + 396 = 518) + tail(36) = 1044 bytes.
    // Tail starts right after left's 99th quad (offset 1008) with zero bytes in between.
    assert_eq!(bytes.len(), 1044);
    assert_eq!(&bytes[608..612], &99u32.to_le_bytes()); // L storage_size = 99 (0x63)
    assert_eq!(&bytes[1008..1016], &[0x18, 0x06, 0, 0, 0, 0, 0, 0]); // center_material "120"
    assert_eq!(&bytes[1028..1040], &[0xa0, 0x0f, 0, 0, 0x32, 0, 0x32, 0, 0x3b, 0x02, 0x3b, 0x02]);
    assert_eq!(&bytes[1040..1044], &[0, 0, 0, 0]); // vegetation_spheres count

    let mut r = Reader::new(&bytes);
    r.version = 855;
    assert_eq!(r.read::<RoadData>().unwrap(), rd);
    r.expect_end().unwrap();
}


