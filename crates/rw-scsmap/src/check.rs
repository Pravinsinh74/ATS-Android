//! Round-trip proof: parse every map file under a directory, write it back to
//! memory and compare the bytes.

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;

use crate::files::{data_kinds, DataFile, Desc, LayerFile, Mbd, ParseError, Sector, Span};
use crate::items::{Item, ItemData};

/// Extensions of the files that are checked.
pub const MAP_EXTENSIONS: [&str; 7] = ["mbd", "base", "aux", "snd", "data", "desc", "layer"];

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    /// Path relative to the checked directory.
    pub file: String,
    /// First byte that differs, or where parsing stopped.
    pub offset: usize,
    pub item_type: String,
    pub message: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub files_passed: usize,
    pub files_failed: usize,
    pub bytes_checked: u64,
    /// Passing files by extension.
    pub passed_by_extension: BTreeMap<String, usize>,
    /// Passing files by map format version (desc version for `.desc`).
    pub passed_by_version: BTreeMap<String, usize>,
    /// Items in passing sector files by type, compound children included.
    pub items_by_type: BTreeMap<&'static str, u64>,
    pub failures: Vec<Failure>,
}

struct Passed {
    extension: String,
    version: String,
    bytes: u64,
    items: BTreeMap<&'static str, u64>,
}

/// Every map file under `dir`, sorted.
pub fn map_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(&path, out)?;
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| MAP_EXTENSIONS.contains(&e))
            {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, &mut out)?;
    out.sort();
    Ok(out)
}

pub fn roundtrip_dir(dir: &Path) -> io::Result<Summary> {
    let files = map_files(dir)?;
    let results: Vec<Result<Passed, Failure>> = files
        .par_iter()
        .map(|path| {
            let name = path
                .strip_prefix(dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            roundtrip_file(path).map_err(|mut failure| {
                failure.file = name;
                failure
            })
        })
        .collect();
    Ok(summarize(results))
}

fn summarize(results: Vec<Result<Passed, Failure>>) -> Summary {
    let mut summary = Summary::default();
    for result in results {
        match result {
            Ok(passed) => {
                summary.files_passed += 1;
                summary.bytes_checked += passed.bytes;
                *summary
                    .passed_by_extension
                    .entry(passed.extension)
                    .or_default() += 1;
                *summary.passed_by_version.entry(passed.version).or_default() += 1;
                for (name, count) in passed.items {
                    *summary.items_by_type.entry(name).or_default() += count;
                }
            }
            Err(failure) => {
                summary.files_failed += 1;
                summary.failures.push(failure);
            }
        }
    }
    summary
}

fn failure(offset: usize, item_type: &str, message: String) -> Failure {
    Failure {
        file: String::new(),
        offset,
        item_type: item_type.to_string(),
        message,
    }
}

impl From<ParseError> for Failure {
    fn from(e: ParseError) -> Self {
        failure(e.error.offset, &e.item_type.clone(), e.to_string())
    }
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|e| failure(0, "file", format!("{}: {e}", path.display())))
}

fn roundtrip_file(path: &Path) -> Result<Passed, Failure> {
    roundtrip_named(&path.to_string_lossy(), &|name| read(Path::new(name)))
}

/// Every map file in `names`, each read through `read` (an archive tree, for
/// example), parsed, written back and compared. A `.data` file also reads the
/// `.base` file of the same stem.
pub fn roundtrip_with(names: &[String], read: &(dyn Fn(&str) -> io::Result<Vec<u8>> + Sync)) -> Summary {
    let get = |name: &str| read(name).map_err(|e| failure(0, "file", format!("{name}: {e}")));
    let results: Vec<Result<Passed, Failure>> = names
        .par_iter()
        .map(|name| {
            roundtrip_named(name, &get).map_err(|mut failure| {
                failure.file = name.clone();
                failure
            })
        })
        .collect();
    summarize(results)
}

fn roundtrip_named(name: &str, read: &dyn Fn(&str) -> Result<Vec<u8>, Failure>) -> Result<Passed, Failure> {
    let path = Path::new(name);
    let data = read(name)?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_string();
    let mut spans = Vec::new();
    let mut items = BTreeMap::new();

    let (version, written) = match extension.as_str() {
        "base" | "aux" | "snd" => {
            let sector = Sector::parse_with_spans(&data, &mut spans)?;
            count_items(&sector.items, &mut items);
            (sector.header.core_map_version, sector.to_bytes())
        }
        "data" => {
            let base_path = path.with_extension("base");
            let base = Sector::parse(&read(&base_path.to_string_lossy())?).map_err(|e| {
                failure(0, "base file", format!("matching .base file failed: {e}"))
            })?;
            let kinds = data_kinds(&base);
            let file = DataFile::parse_with_spans(&data, &kinds, &mut spans)?;
            let present: HashSet<u64> = file.entries.iter().map(|(uid, _)| *uid).collect();
            if let Some(uid) = kinds.keys().find(|uid| !present.contains(uid)) {
                return Err(failure(
                    0,
                    "data uid",
                    format!("no .data entry for road or prefab {uid:#x}"),
                ));
            }
            (file.header.core_map_version, file.to_bytes())
        }
        "layer" => {
            let file = LayerFile::parse_with_spans(&data, &mut spans)?;
            (file.header.core_map_version, file.to_bytes())
        }
        "desc" => {
            let file = Desc::parse(&data)?;
            (file.desc_version, file.to_bytes())
        }
        "mbd" => {
            let file = Mbd::parse_with_spans(&data, &mut spans)?;
            (file.header.core_map_version, file.to_bytes())
        }
        other => return Err(failure(0, "file", format!("not a map file: .{other}"))),
    };

    if let Some(offset) = first_difference(&data, &written) {
        return Err(failure(
            offset,
            label_at(&spans, offset),
            format!(
                "rewritten file differs (original {} bytes, rewritten {} bytes)",
                data.len(),
                written.len()
            ),
        ));
    }

    let version = if extension == "desc" {
        format!("desc {version}")
    } else {
        version.to_string()
    };
    Ok(Passed {
        extension,
        version,
        bytes: data.len() as u64,
        items,
    })
}

fn count_items(items: &[Item], counts: &mut BTreeMap<&'static str, u64>) {
    for item in items {
        *counts.entry(item.data.name()).or_default() += 1;
        if let ItemData::Compound(compound) = &item.data {
            count_items(&compound.items, counts);
        }
    }
}

fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b)
        .position(|(x, y)| x != y)
        .or_else(|| (a.len() != b.len()).then(|| a.len().min(b.len())))
}

fn label_at(spans: &[Span], offset: usize) -> &'static str {
    spans
        .iter()
        .rev()
        .find(|span| span.start <= offset)
        .map_or("file", |span| span.label)
}
