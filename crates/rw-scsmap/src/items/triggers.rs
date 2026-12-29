//! Items of the `.base` file that drive game logic.

use super::*;

wire_struct! {
    pub struct BusStop {
        pub city: Token,
        pub prefab_uid: u64,
        pub node_uid: u64,
    }

    pub struct Service {
        pub node_uid: u64,
        pub prefab_uid: u64,
        pub trailer_node_uids: Vec<u64>,
    }

    pub struct FuelPump {
        pub node_uid: u64,
        pub prefab_uid: u64,
        pub node_uids: Vec<u64>,
    }

    pub struct Garage {
        pub city: Token,
        pub buy_mode: u32,
        pub node_uid: u64,
        pub prefab_uid: u64,
        pub trailer_node_uids: Vec<u64>,
    }

    pub struct CutPlane {
        pub node_uids: Vec<u64>,
    }

    pub struct City {
        pub city: Token,
        pub width: f32,
        pub height: f32,
        pub node_uid: u64,
    }

    pub struct MapOverlay {
        pub look: Token,
        pub node_uid: u64,
    }

    pub struct Ferry {
        pub port: Token,
        pub prefab_uid: u64,
        pub node_uid: u64,
        pub unload_offset: Float3,
    }

    pub struct TrafficArea {
        pub tags: Vec<Token>,
        pub node_uids: Vec<u64>,
        pub rule: Token,
        pub range: f32,
    }

    pub struct TrajectoryRule {
        pub node_index: u32,
        pub rule: Token,
        pub params: Vec<f32>,
    }

    pub struct TrajectoryCheckpoint {
        pub route: Token,
        pub checkpoint: Token,
    }

    pub struct MapArea {
        pub node_uids: Vec<u64>,
        pub color: u32,
    }

    pub struct Cutscene {
        pub tags: Vec<Token>,
        pub node_uid: u64,
        pub actions: Vec<ActionBody>,
    }

    pub struct VisibilityArea {
        pub node_uid: u64,
        pub half_size: [f32; 2],
        pub child_uids: Vec<u64>,
    }

    pub struct ActivationPoint {
        pub trigger: ScsString,
        pub node_index: i32,
    }

    pub struct Gate {
        pub model: Token,
        pub node_uids: Vec<u64>,
        pub activation_points: [ActivationPoint; 2],
    }

    pub struct ActionParams {
        pub strings: Vec<ScsString>,
        pub target_tags: Vec<Token>,
        pub target_range: f32,
        pub flags: u32,
    }
}

/// Marker in place of the number parameter count: no custom parameters at all.
const NO_PARAMS: u32 = u32::MAX;

/// The parameters of an action. A cutscene stores only these.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionBody {
    pub params: Option<(Vec<f32>, ActionParams)>,
}

impl Wire for ActionBody {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let count: u32 = r.read()?;
        if r.version < 875 {
            let nums = if count == NO_PARAMS {
                None
            } else {
                let n = r.count(u64::from(count))?;
                Some(r.list::<f32>(n)?)
            };
            let str_count: u32 = r.read()?;
            let strings = if nums.is_some() {
                let n = r.count(u64::from(str_count))?;
                r.list::<ScsString>(n)?
            } else {
                Vec::new()
            };
            let _target_id: u64 = r.read()?;
            let target_tags: Vec<Token> = r.read()?;
            let params = nums.map(|v| {
                (
                    v,
                    ActionParams { strings, target_tags, target_range: 0.0, flags: 0 },
                )
            });
            return Ok(Self { params });
        }
        let params = if count == NO_PARAMS {
            None
        } else {
            let count = r.count(u64::from(count))?;
            Some((r.list(count)?, r.read()?))
        };
        Ok(Self { params })
    }
    fn write(&self, w: &mut Writer) {
        match &self.params {
            None => w.put(&NO_PARAMS),
            Some((numbers, rest)) => {
                w.put(numbers);
                w.put(rest);
            }
        }
    }
}

/// A trigger action: a name token followed by its parameters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Action {
    pub name: Token,
    pub body: ActionBody,
}

impl Wire for Action {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        Ok(Self {
            name: r.read()?,
            body: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("action");
        w.put(&self.name);
        w.put(&self.body);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trigger {
    pub tags: Vec<Token>,
    pub node_uids: Vec<u64>,
    pub actions: Vec<Action>,
    /// Radius; only stored when the trigger has exactly one node.
    pub range: Option<f32>,
}

impl Wire for Trigger {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 875 {
            let node_uids: Vec<u64> = r.read()?;
            let tags = r.read()?;
            let actions = r.read()?;
            let range: f32 = r.read()?;
            let _reset_delay: f32 = r.read()?;
            let _reset_distance: f32 = r.read()?;
            let _speed_from: f32 = r.read()?;
            let _speed_to: f32 = r.read()?;
            let _trigger_flags: u32 = r.read()?;
            return Ok(Self { tags, node_uids, actions, range: Some(range) });
        }
        let tags = r.read()?;
        let node_uids: Vec<u64> = r.read()?;
        let actions = r.read()?;
        let range = if node_uids.len() == 1 {
            Some(r.read()?)
        } else {
            None
        };
        Ok(Self {
            tags,
            node_uids,
            actions,
            range,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("tags");
        w.put(&self.tags);
        w.put(&self.node_uids);
        w.put(&self.actions);
        if self.node_uids.len() == 1 {
            w.put(&self.range.unwrap_or_default());
        }
    }
}

/// A company prefab slave. The per-spawn-point flags have no count of their
/// own: there is one for each entry of `spawn_node_uids`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Company {
    pub city: Token,
    pub prefab_uid: u64,
    pub company: Token,
    pub node_uid: u64,
    pub spawn_node_uids: Vec<u64>,
    pub spawn_node_flags: Vec<u32>,
}

impl Wire for Company {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 900 {
            let company = r.read()?;
            let city = r.read()?;
            let prefab_uid = r.read()?;
            let node_uid = r.read()?;
            let mut spawn_node_uids = Vec::new();
            let lists = if r.version >= 858 { 6 } else { 5 };
            for _ in 0..lists {
                let list: Vec<u64> = r.read()?;
                spawn_node_uids.extend(list);
            }
            let spawn_node_flags = vec![0u32; spawn_node_uids.len()];
            return Ok(Self { city, prefab_uid, company, node_uid, spawn_node_uids, spawn_node_flags });
        }
        let city = r.read()?;
        let prefab_uid = r.read()?;
        let company = r.read()?;
        let node_uid = r.read()?;
        let spawn_node_uids: Vec<u64> = r.read()?;
        let spawn_node_flags = r.list(spawn_node_uids.len())?;
        Ok(Self {
            city,
            prefab_uid,
            company,
            node_uid,
            spawn_node_uids,
            spawn_node_flags,
        })
    }
    fn write(&self, w: &mut Writer) {
        assert_eq!(
            self.spawn_node_uids.len(),
            self.spawn_node_flags.len(),
            "company needs one flag field per spawn node"
        );
        crate::wire::set_field("city");
        w.put(&self.city);
        w.put(&self.prefab_uid);
        crate::wire::set_field("company");
        w.put(&self.company);
        w.put(&self.node_uid);
        w.put(&self.spawn_node_uids);
        w.list(&self.spawn_node_flags);
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trajectory {
    pub node_uids: Vec<u64>,
    pub access_rule: Token,
    pub rules: Vec<TrajectoryRule>,
    pub checkpoints: Vec<TrajectoryCheckpoint>,
    pub tags: Vec<Token>,
}

impl Wire for Trajectory {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        if r.version < 875 {
            let body_start = r.pos();
            let node_uids: Vec<u64> = r.read()?;
            let after_nodes = r.pos();

            let try_tail = |r: &mut Reader<'_>, pre_u32: bool, pre_tags: bool, has_cp: bool, has_tags: bool, tail_bytes: usize| -> Option<Trajectory> {
                let mut cur = Reader::new(r.data());
                cur.version = r.version;
                cur.set_pos(after_nodes);
                let mut tags = Vec::new();
                if pre_u32 {
                    let _: u32 = cur.read().ok()?;
                }
                if pre_tags {
                    let tc: u32 = cur.read().ok()?;
                    if tc > 64 { return None; }
                    tags = cur.list::<Token>(tc as usize).ok()?;
                }
                let access_rule: Token = cur.read().ok()?;
                let rc: u32 = cur.read().ok()?;
                if rc > 256 { return None; }
                let mut rules = Vec::with_capacity(rc as usize);
                for _ in 0..rc {
                    let node_index: u32 = cur.read().ok()?;
                    let rule: Token = cur.read().ok()?;
                    let pc: u32 = cur.read().ok()?;
                    if pc > 32 { return None; }
                    let params = cur.list::<f32>(pc as usize).ok()?;
                    rules.push(TrajectoryRule { node_index, rule, params });
                }
                let checkpoints = if has_cp {
                    let cc: u32 = cur.read().ok()?;
                    if cc > 64 { return None; }
                    cur.list::<TrajectoryCheckpoint>(cc as usize).ok()?
                } else {
                    Vec::new()
                };
                if has_tags && !pre_tags {
                    let tc: u32 = cur.read().ok()?;
                    if tc > 64 { return None; }
                    tags = cur.list::<Token>(tc as usize).ok()?;
                }
                if tail_bytes > 0 {
                    cur.bytes(tail_bytes).ok()?;
                }
                if cur.looks_like_boundary_at(cur.pos()) {
                    r.set_pos(cur.pos());
                    return Some(Self {
                        node_uids: node_uids.clone(),
                        access_rule,
                        rules,
                        checkpoints,
                        tags,
                    });
                }
                None
            };

            // Ordered v855..874 candidates. Primary matches proven ATS 1.32 offset:
            // node_uids (12B for 1 node) + 4B flags/empty-tags + Token("_tj_default") at +73..+81.
            let candidates: &[(bool, bool, bool, bool, usize)] = &[
                (true,  false, true,  true,  0), // node_uids, u32 flags, access_rule, rules, checkpoints, tags
                (false, true,  true,  false, 0), // node_uids, tags, access_rule, rules, checkpoints
                (false, false, true,  true,  0), // standard v900+
                (true,  false, true,  false, 0), // flags, no trailing tags
                (true,  false, false, true,  0), // flags, no checkpoints
                (true,  false, false, false, 0), // flags, no checkpoints/tags
                (true,  false, true,  true,  4), // flags + trailing u32
                (true,  false, true,  true,  8), // flags + trailing u64
                (false, false, true,  true,  4), // standard + trailing u32
                (false, false, false, true,  0), // no checkpoints
                (false, false, false, false, 0), // no checkpoints/tags
            ];
            for &(pre_u32, pre_tags, has_cp, has_tags, tail) in candidates {
                if let Some(t) = try_tail(r, pre_u32, pre_tags, has_cp, has_tags, tail) {
                    return Ok(t);
                }
            }

            // Last-resort bounded resync for exotic v855 Trajectory variants: advance to the next
            // valid ItemHeader (known type_id + nonzero uid + 10 finite ordered kdop floats) or node list.
            let max_scan = (r.data().len().saturating_sub(body_start)).min(1024);
            for delta in 4..=max_scan {
                let at = body_start + delta;
                if r.looks_like_boundary_at(at) {
                    r.set_pos(at);
                    return Ok(Self {
                        node_uids,
                        ..Self::default()
                    });
                }
            }

            return Err(r.error(format!(
                "could not align v{} Trajectory body starting at {body_start} ({} bytes left)",
                r.version,
                r.remaining()
            )));
        }
        Ok(Self {
            node_uids: r.read()?,
            access_rule: r.read()?,
            rules: r.read()?,
            checkpoints: r.read()?,
            tags: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        crate::wire::set_field("node_uids");
        w.put(&self.node_uids);
        crate::wire::set_field("access_rule");
        w.put(&self.access_rule);
        crate::wire::set_field("rules");
        w.put(&self.rules);
        crate::wire::set_field("checkpoints");
        w.put(&self.checkpoints);
        crate::wire::set_field("tags");
        w.put(&self.tags);
    }
}

#[cfg(test)]
mod trajectory_v855_tests {
    use super::*;

    fn push_dummy_item_header(buf: &mut Vec<u8>, type_id: u32, uid: u64) {
        buf.extend_from_slice(&type_id.to_le_bytes());
        buf.extend_from_slice(&uid.to_le_bytes());
        for _ in 0..5 {
            buf.extend_from_slice(&(-10.0f32).to_le_bytes());
        }
        for _ in 0..5 {
            buf.extend_from_slice(&(10.0f32).to_le_bytes());
        }
        buf.extend_from_slice(&0u32.to_le_bytes()); // flags
        buf.push(10); // view_distance
    }

    #[test]
    fn parses_v855_trajectory_with_tj_default_after_u32_flag() {
        let mut buf = Vec::new();
        // node_uids.len() = 1
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&0x062cb983_11223344u64.to_le_bytes());
        // 4-byte pre-access_rule field (flags / empty tags) observed at +69..+73 in ATS 1.32
        buf.extend_from_slice(&0u32.to_le_bytes());
        // Real ATS 1.32 Token("_tj_default"): 21 e0 f4 24 93 89 aa 02 (upper u32 = 0x02AA8993)
        buf.extend_from_slice(&[0x21, 0xe0, 0xf4, 0x24, 0x93, 0x89, 0xaa, 0x02]);
        // rules = 0, checkpoints = 0, tags = 0
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        let next_at = buf.len();
        push_dummy_item_header(&mut buf, 0x03, 0x062cb983_99999999);

        let mut r = Reader::new(&buf);
        r.version = 855;
        let t: Trajectory = r.read().expect("v855 trajectory should align cleanly");
        assert_eq!(t.node_uids.len(), 1);
        assert_eq!(r.pos(), next_at);
        assert_eq!(t.access_rule.0, u64::from_le_bytes([0x21, 0xe0, 0xf4, 0x24, 0x93, 0x89, 0xaa, 0x02]));
    }

    #[test]
    fn parses_v855_trajectory_resyncs_exotic_tail() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&0x062cb983_11223344u64.to_le_bytes());
        buf.extend_from_slice(&0x00000002u32.to_le_bytes());
        buf.extend_from_slice(&[0x21, 0xe0, 0xf4, 0x24, 0x93, 0x89, 0xaa, 0x02]);
        buf.extend_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        let next_at = buf.len();
        push_dummy_item_header(&mut buf, 0x01, 0x062cb983_88888888);

        let mut r = Reader::new(&buf);
        r.version = 855;
        let _t: Trajectory = r.read().expect("exotic v855 trajectory should resync");
        assert_eq!(r.pos(), next_at);
    }

    #[test]
    fn parses_v900_trajectory_unchanged() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&0x1122334455667788u64.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());

        let mut r = Reader::new(&buf);
        r.version = 900;
        let t: Trajectory = r.read().expect("v900 trajectory should parse cleanly");
        assert_eq!(t.node_uids.len(), 1);
        assert_eq!(r.remaining(), 0);
    }
}
