//! Whole-map reader check: runs the sector, definition and prefab-descriptor
//! readers over every file of one stock map, straight from the archives. Used
//! to see what a new game or game version breaks before anything is cooked.
//!
//! Nothing is written; game data stays in the player's install.

use std::collections::{BTreeMap, BTreeSet};

use rw_scsmap::check::{MAP_EXTENSIONS, Summary, roundtrip_with};

use crate::vfs::Vfs;

#[derive(Debug, Default)]
pub struct MapCheck {
    /// Sector files (`.base`, `.aux`, `.snd`, `.data`, `.desc`, `.layer`,
    /// `.mbd`): parsed, written back and compared byte for byte.
    pub sectors: Summary,
    pub def_files: usize,
    pub def_units: usize,
    /// Units by type, over all of `def/world`.
    pub def_units_by_kind: BTreeMap<String, usize>,
    /// Definition files the unit reader got nothing from although they
    /// declare something, with their first characters (a non-text encoding
    /// shows here).
    pub def_empty: Vec<(String, String)>,
    /// Definition files that hold no units, only comments.
    pub def_comment_only: usize,
    pub ppd_total: usize,
    /// Prefab descriptors by format version, counted from their first field.
    pub ppd_by_version: BTreeMap<u32, usize>,
    /// (path, reason) for descriptors a definition names that are absent or
    /// do not parse.
    pub ppd_failed: Vec<(String, String)>,
}

impl MapCheck {
    pub fn failures(&self) -> usize {
        self.sectors.files_failed + self.def_empty.len() + self.ppd_failed.len()
    }
}

/// `map/<name>.mbd` and every sector file under `map/<name>`, as tree paths.
pub fn map_files(vfs: &Vfs, name: &str) -> Vec<String> {
    let dir = format!("map/{name}");
    let mut out: Vec<String> = Vec::new();
    if vfs.contains(&format!("{dir}.mbd")) {
        out.push(format!("{dir}.mbd"));
    }
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let (files, dirs) = vfs.list(&d);
        out.extend(files.into_iter().filter(|f| f.rsplit_once('.').is_some_and(|(_, e)| MAP_EXTENSIONS.contains(&e))).map(|f| format!("{d}/{f}")));
        stack.extend(dirs.into_iter().map(|s| format!("{d}/{s}")));
    }
    out.sort();
    out
}

/// Runs every reader over the map `name` (`usa`, `europe`).
pub fn check_map(vfs: &Vfs, name: &str) -> MapCheck {
    let files = map_files(vfs, name);
    let mut out = MapCheck {
        sectors: roundtrip_with(&files, &|path| vfs.read(path).map_err(|e| std::io::Error::other(format!("{e:#}")))),
        ..Default::default()
    };

    let mut ppds = BTreeSet::new();
    let mut stack = vec!["def/world".to_string()];
    let mut defs = Vec::new();
    while let Some(d) = stack.pop() {
        let (files, dirs) = vfs.list(&d);
        defs.extend(files.into_iter().filter(|f| f.ends_with(".sii")).map(|f| format!("{d}/{f}")));
        stack.extend(dirs.into_iter().map(|s| format!("{d}/{s}")));
    }
    defs.sort();
    for f in &defs {
        let units = crate::defs::units(vfs, f);
        out.def_files += 1;
        out.def_units += units.len();
        if units.is_empty() {
            // Many stock files hold only comments. A file counts as unread
            // when a line outside `#` and `//` comments declares something.
            let bytes = vfs.read(f).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            let declares = text.lines().map(str::trim).any(|l| !l.starts_with('#') && !l.starts_with("//") && l.contains(':'));
            if declares || !text.starts_with("SiiNunit") {
                out.def_empty.push((f.clone(), text.chars().take(16).collect()));
            } else {
                out.def_comment_only += 1;
            }
        }
        for u in units {
            *out.def_units_by_kind.entry(u.kind.clone()).or_default() += 1;
            for (_, v) in &u.attributes {
                if v.to_ascii_lowercase().ends_with(".ppd") {
                    ppds.insert(v.to_ascii_lowercase());
                }
            }
        }
    }
    for p in ppds {
        out.ppd_total += 1;
        match vfs.read(&p) {
            Err(e) => out.ppd_failed.push((p, format!("{e:#}"))),
            Ok(b) => {
                if b.len() >= 4 {
                    *out.ppd_by_version.entry(u32::from_le_bytes([b[0], b[1], b[2], b[3]])).or_default() += 1;
                }
                if let Err(e) = crate::ppd::parse(&b) {
                    out.ppd_failed.push((p, format!("{e:?}")));
                }
            }
        }
    }
    out
}
