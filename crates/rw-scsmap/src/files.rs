//! The map file kinds: `.base`/`.aux`/`.snd` sectors, `.data`, `.layer`,
//! `.desc` and `.mbd`.

use std::collections::HashMap;

use crate::common::{Header, Node};
use crate::items::{type_name, Item, ItemData, PrefabData, RoadData};
use crate::primitives::{Coord, Token};
use crate::wire::{Reader, Since, Wire, WireError, WireResult, Writer};

const END_OF_LIST: u64 = u64::MAX;

/// A parse failure with the part of the file that was being read.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{error} (while parsing {context})")]
pub struct ParseError {
    pub error: WireError,
    /// Item type name, or the file section.
    pub item_type: String,
    pub context: String,
}

pub type ParseResult<T> = Result<T, ParseError>;

/// A labelled stretch of a file, used to name where a byte difference falls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub label: &'static str,
}

trait Context<T> {
    fn context(self, label: &str) -> ParseResult<T>;
}

impl<T> Context<T> for WireResult<T> {
    fn context(self, label: &str) -> ParseResult<T> {
        self.map_err(|error| ParseError {
            error,
            item_type: label.to_string(),
            context: label.to_string(),
        })
    }
}

fn section<T: Wire>(r: &mut Reader<'_>, spans: &mut Vec<Span>, label: &'static str) -> ParseResult<T> {
    spans.push(Span {
        start: r.pos(),
        label,
    });
    r.read().context(label)
}

/// Contents of a `.base`, `.aux` or `.snd` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Sector {
    pub header: Header,
    pub items: Vec<Item>,
    pub nodes: Vec<Node>,
    /// Items of this file hidden outside a "show objects" visibility area.
    pub visibility_area_children: Vec<u64>,
}

impl Sector {
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        Self::parse_with_spans(data, &mut Vec::new())
    }

    pub fn parse_with_spans(data: &[u8], spans: &mut Vec<Span>) -> ParseResult<Self> {
        let mut r = Reader::new(data);
        let header = section(&mut r, spans, "header")?;
        let count: u32 = section(&mut r, spans, "item count")?;
        let count = r.count(u64::from(count)).context("item count")?;
        let mut items: Vec<Item> = Vec::with_capacity(count);
        let mut starts = Vec::with_capacity(count);
        for index in 0..count {
            let start = r.pos();
            match r.read::<Item>() {
                Ok(item) => {
                    spans.push(Span {
                        start,
                        label: item.data.name(),
                    });
                    starts.push(start);
                    items.push(item);
                }
                Err(error) => {
                    let type_id = data
                        .get(start..start + 4)
                        .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")));
                    let name = type_id.and_then(type_name).unwrap_or("unknown item");
                    let previous = match (items.last(), starts.last()) {
                        (Some(item), Some(at)) => format!(
                            "; previous item {} uid {:#x} at offset {at}",
                            item.data.name(),
                            item.header.uid
                        ),
                        _ => String::new(),
                    };
                    let hex_slice = |off: usize, len: usize| -> String {
                        let end = off.saturating_add(len).min(data.len());
                        data.get(off..end)
                            .map(|s| s.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(""))
                            .unwrap_or_default()
                    };
                    let err_off = error.offset;
                    return Err(ParseError {
                        error,
                        item_type: name.to_string(),
                        context: format!(
                            "{name} item {index} of {count} starting at offset {start}{previous} | start_hex={} | err_hex={}",
                            hex_slice(start, 48),
                            hex_slice(err_off.saturating_sub(8), 24),
                        ),
                    });
                }
            }
        }
        let nodes = section(&mut r, spans, "node list")?;
        let visibility_area_children = if r.version >= 891 {
            section(&mut r, spans, "visibility area child list")?
        } else {
            Vec::new()
        };
        r.expect_end().context("end of file")?;
        Ok(Self {
            header,
            items,
            nodes,
            visibility_area_children,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(self.header.core_map_version);
        w.put(&self.header);
        w.put(&self.items);
        w.put(&self.nodes);
        if w.version >= 891 {
            w.put(&self.visibility_area_children);
        }
        w.into_bytes()
    }
}

/// `.data` payload of one item.
#[derive(Debug, Clone, PartialEq)]
pub enum DataPayload {
    Road(Box<RoadData>),
    Prefab(Box<PrefabData>),
}

/// Contents of a `.data` file.
#[derive(Debug, Clone, PartialEq)]
pub struct DataFile {
    pub header: Header,
    pub entries: Vec<(u64, DataPayload)>,
}

/// Which items of a sector have a `.data` part. The `.data` file does not say,
/// so it comes from the items of the matching `.base` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataKind {
    Road,
    Prefab,
}

pub fn data_kinds(base: &Sector) -> HashMap<u64, DataKind> {
    base.items
        .iter()
        .filter_map(|item| {
            let kind = match item.data {
                ItemData::Road(_) => DataKind::Road,
                ItemData::Prefab(_) => DataKind::Prefab,
                _ => return None,
            };
            Some((item.header.uid, kind))
        })
        .collect()
}

impl DataFile {
    pub fn parse(data: &[u8], kinds: &HashMap<u64, DataKind>) -> ParseResult<Self> {
        Self::parse_with_spans(data, kinds, &mut Vec::new())
    }

    pub fn parse_with_spans(
        data: &[u8],
        kinds: &HashMap<u64, DataKind>,
        spans: &mut Vec<Span>,
    ) -> ParseResult<Self> {
        let mut r = Reader::new(data);
        let header = section(&mut r, spans, "header")?;
        let mut entries = Vec::new();
        loop {
            let uid: u64 = section(&mut r, spans, "data uid")?;
            if uid == END_OF_LIST {
                break;
            }
            let payload = match kinds.get(&uid) {
                Some(DataKind::Road) => {
                    DataPayload::Road(Box::new(section(&mut r, spans, "RoadData")?))
                }
                Some(DataKind::Prefab) => {
                    DataPayload::Prefab(Box::new(section(&mut r, spans, "PrefabData")?))
                }
                None => {
                    return Err(r.error(format!(
                        "uid {uid:#x} is not a road or prefab of the .base file"
                    )))
                    .context("data uid")
                }
            };
            entries.push((uid, payload));
        }
        r.expect_end().context("end of file")?;
        Ok(Self { header, entries })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(self.header.core_map_version);
        w.put(&self.header);
        for (uid, payload) in &self.entries {
            w.put(uid);
            match payload {
                DataPayload::Road(road) => w.put(road.as_ref()),
                DataPayload::Prefab(prefab) => w.put(prefab.as_ref()),
            }
        }
        w.put(&END_OF_LIST);
        w.into_bytes()
    }
}

/// Contents of a `.layer` file: editor layer of each item not on layer 0.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerFile {
    pub header: Header,
    pub entries: Vec<(u64, u8)>,
}

impl LayerFile {
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        Self::parse_with_spans(data, &mut Vec::new())
    }

    pub fn parse_with_spans(data: &[u8], spans: &mut Vec<Span>) -> ParseResult<Self> {
        let mut r = Reader::new(data);
        let header = section(&mut r, spans, "header")?;
        let mut entries = Vec::new();
        loop {
            let uid: u64 = section(&mut r, spans, "layer entry")?;
            if uid == END_OF_LIST {
                break;
            }
            entries.push((uid, r.read().context("layer entry")?));
        }
        r.expect_end().context("end of file")?;
        Ok(Self { header, entries })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(self.header.core_map_version);
        w.put(&self.header);
        for (uid, layer) in &self.entries {
            w.put(uid);
            w.put(layer);
        }
        w.put(&END_OF_LIST);
        w.into_bytes()
    }
}

/// Contents of a `.desc` file. It has its own version instead of the header.
#[derive(Debug, Clone, PartialEq)]
pub struct Desc {
    pub desc_version: u32,
    pub min_boundary: [Coord; 2],
    pub max_boundary: [Coord; 2],
    pub flags: u32,
    pub climate: Token,
    /// Stored from desc version 3.
    pub reflection_cube: Since<3, Token>,
}

impl Desc {
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = Reader::new(data);
        let desc_version: u32 = r.read().context("desc version")?;
        if !(2..=3).contains(&desc_version) {
            return Err(r.error(format!("unsupported desc version {desc_version}")))
                .context("desc version");
        }
        // Versioned fields here follow the desc version, not the map version.
        r.version = desc_version;
        let body = (|| {
            Ok(Self {
                desc_version,
                min_boundary: r.read()?,
                max_boundary: r.read()?,
                flags: r.read()?,
                climate: r.read()?,
                reflection_cube: r.read()?,
            })
        })()
        .context("desc body")?;
        r.expect_end().context("end of file")?;
        Ok(body)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(self.desc_version);
        w.put(&self.desc_version);
        w.put(&self.min_boundary);
        w.put(&self.max_boundary);
        w.put(&self.flags);
        w.put(&self.climate);
        w.put(&self.reflection_cube);
        w.into_bytes()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MbdBody {
    pub editor_map_id: u64,
    /// Preview mode start: X, Y, Z and an unknown fourth value.
    pub start_position: [f32; 4],
    pub start_rotation: [f32; 4],
    pub game_tag: u32,
    pub time_compression: f32,
    pub city_time_compression: f32,
    pub europe_map_ui_corrections: u8,
}

impl Wire for MbdBody {
    fn read(r: &mut Reader<'_>) -> WireResult<Self> {
        let editor_map_id = if r.version >= 888 || r.remaining() == 53 {
            r.read()?
        } else {
            0
        };
        Ok(Self {
            editor_map_id,
            start_position: r.read()?,
            start_rotation: r.read()?,
            game_tag: r.read()?,
            time_compression: r.read()?,
            city_time_compression: r.read()?,
            europe_map_ui_corrections: r.read()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        if w.version >= 888 {
            w.put(&self.editor_map_id);
        }
        w.put(&self.start_position);
        w.put(&self.start_rotation);
        w.put(&self.game_tag);
        w.put(&self.time_compression);
        w.put(&self.city_time_compression);
        w.put(&self.europe_map_ui_corrections);
    }
}

/// Contents of the `.mbd` root file of a map.
#[derive(Debug, Clone, PartialEq)]
pub struct Mbd {
    pub header: Header,
    pub body: MbdBody,
}

impl Mbd {
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        Self::parse_with_spans(data, &mut Vec::new())
    }

    pub fn parse_with_spans(data: &[u8], spans: &mut Vec<Span>) -> ParseResult<Self> {
        let mut r = Reader::new(data);
        let header = section(&mut r, spans, "header")?;
        let body = section(&mut r, spans, "mbd body")?;
        r.expect_end().context("end of file")?;
        Ok(Self { header, body })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(self.header.core_map_version);
        w.put(&self.header);
        w.put(&self.body);
        w.into_bytes()
    }
}
