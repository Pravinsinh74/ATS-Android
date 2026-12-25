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

    pub struct Trajectory {
        pub node_uids: Vec<u64>,
        pub access_rule: Token,
        pub rules: Vec<TrajectoryRule>,
        pub checkpoints: Vec<TrajectoryCheckpoint>,
        pub tags: Vec<Token>,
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
