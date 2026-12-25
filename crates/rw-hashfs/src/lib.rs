//! Read-only reader for SCS HashFS version 2 archives (`.scs`).
//!
//! Layout (all little-endian):
//!
//! * Header: magic `SCS#`, u16 version, u16 salt, magic `CITY`, u32 entry count,
//!   u32 entry table compressed size, u32 metadata word count, u32 metadata table
//!   compressed size, u64 entry table offset, u64 metadata table offset.
//! * Entry table (zlib): 16 bytes per entry: u64 path hash, u32 metadata index,
//!   u16 metadata chunk count, u16 flags (bit 0: directory).
//! * Metadata table (zlib): u32 words. Each chunk reference has a 24-bit word
//!   index and an 8-bit chunk type. A plain or directory chunk is four words:
//!   compressed size (28 bits) and compression type (4 bits), size (28 bits),
//!   an unknown word, and the data offset divided by 16.
//! * Directory data: u32 count, `count` u8 name lengths, then the names.
//!   Subdirectory names start with `/`.

mod cityhash;

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;

pub use cityhash::city_hash64;

const CHUNK_PLAIN: u8 = 0x80;
const CHUNK_DIRECTORY: u8 = 0x81;

/// Largest single entry this reader will allocate.
const MAX_ENTRY_SIZE: u32 = (1 << 28) - 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("not a HashFS archive: {0}")]
    BadMagic(String),
    #[error("unsupported HashFS version {0} (only version 2 is supported)")]
    UnsupportedVersion(u16),
    #[error("unsupported hash method {0:?} (only CITY is supported)")]
    UnsupportedHashMethod(String),
    #[error("corrupt archive: {0}")]
    Corrupt(String),
    #[error("path not found in archive: {0:?}")]
    NotFound(String),
    #[error("{0:?} is not a plain file (texture or other packed entry), which is not supported")]
    NotPlain(String),
    #[error("{0:?} is not a directory")]
    NotDirectory(String),
    #[error("{path:?} uses compression type {kind} ({name}), which is not supported")]
    UnsupportedCompression {
        path: String,
        kind: u8,
        name: &'static str,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy)]
struct Payload {
    compression: u8,
    compressed_size: u32,
    size: u32,
    offset: u64,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    is_directory: bool,
    /// Absent for entries that only carry texture or sample chunks.
    payload: Option<Payload>,
}

/// Contents of one directory, names only.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Listing {
    pub dirs: Vec<String>,
    pub files: Vec<String>,
}

pub struct Archive {
    path: PathBuf,
    file: File,
    salt: u16,
    entries: HashMap<u64, Entry>,
}

impl Archive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let io = |source| Error::Io {
            path: path.clone(),
            source,
        };
        let mut file = File::open(&path).map_err(io)?;
        let file_len = file.metadata().map_err(io)?.len();

        let mut header = [0u8; 0x2c];
        file.read_exact(&mut header).map_err(io)?;
        if &header[0..4] != b"SCS#" {
            return Err(Error::BadMagic(path.display().to_string()));
        }
        let version = le_u16(&header, 4);
        if version != 2 {
            return Err(Error::UnsupportedVersion(version));
        }
        let salt = le_u16(&header, 6);
        if &header[8..12] != b"CITY" {
            return Err(Error::UnsupportedHashMethod(
                String::from_utf8_lossy(&header[8..12]).into_owned(),
            ));
        }
        let entry_count = le_u32(&header, 0x0c) as usize;
        let entry_table_len = le_u32(&header, 0x10);
        let metadata_words = le_u32(&header, 0x14) as usize;
        let metadata_table_len = le_u32(&header, 0x18);
        let entry_table_offset = le_u64(&header, 0x1c);
        let metadata_table_offset = le_u64(&header, 0x24);

        let mut table = |offset: u64, len: u32, expected: usize| -> Result<Vec<u8>> {
            let raw = read_at(&mut file, &path, offset, u64::from(len), file_len)?;
            inflate(&raw, expected)
        };
        let entry_table = table(
            entry_table_offset,
            entry_table_len,
            checked_len(entry_count, 16)?,
        )?;
        let metadata = table(
            metadata_table_offset,
            metadata_table_len,
            checked_len(metadata_words, 4)?,
        )?;

        let word = |index: usize| -> Result<u32> {
            metadata
                .get(index * 4..index * 4 + 4)
                .map(|b| le_u32(b, 0))
                .ok_or_else(|| Error::Corrupt(format!("metadata index {index} out of range")))
        };

        let mut entries = HashMap::with_capacity(entry_count);
        for raw in entry_table.chunks_exact(16) {
            let hash = le_u64(raw, 0);
            let first = le_u32(raw, 8) as usize;
            let chunk_count = usize::from(le_u16(raw, 12));
            let is_directory = le_u16(raw, 14) & 1 != 0;
            let mut payload = None;
            for i in 0..chunk_count {
                let reference = word(first + i)?;
                let kind = (reference >> 24) as u8;
                let at = (reference & 0x00ff_ffff) as usize;
                if kind == CHUNK_PLAIN || kind == CHUNK_DIRECTORY {
                    let w0 = word(at)?;
                    payload = Some(Payload {
                        compression: (w0 >> 28) as u8,
                        compressed_size: w0 & 0x0fff_ffff,
                        size: word(at + 1)? & 0x0fff_ffff,
                        offset: u64::from(word(at + 3)?) * 16,
                    });
                }
            }
            entries.insert(
                hash,
                Entry {
                    is_directory,
                    payload,
                },
            );
        }

        Ok(Self {
            path,
            file,
            salt,
            entries,
        })
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Uncompressed size of a plain file; `None` for directories, missing
    /// paths and entries that only carry texture or sample chunks.
    pub fn file_size(&self, path: &str) -> Option<u32> {
        let e = self.entries.get(&self.hash_path(path))?;
        if e.is_directory {
            return None;
        }
        e.payload.map(|p| p.size)
    }

    /// Hash of an in-archive path. Leading and trailing slashes are ignored.
    pub fn hash_path(&self, path: &str) -> u64 {
        let path = path.trim_matches('/');
        if self.salt == 0 {
            city_hash64(path.as_bytes())
        } else {
            city_hash64(format!("{}{path}", self.salt).as_bytes())
        }
    }

    pub fn is_directory(&self, path: &str) -> bool {
        self.entries
            .get(&self.hash_path(path))
            .is_some_and(|e| e.is_directory)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.entries.contains_key(&self.hash_path(path))
    }

    /// Decompressed contents of a plain file.
    pub fn read_file(&mut self, path: &str) -> Result<Vec<u8>> {
        let entry = self.entry(path)?;
        if entry.is_directory {
            return Err(Error::NotPlain(path.to_string()));
        }
        self.read_payload(path, entry)
    }

    pub fn list_dir(&mut self, path: &str) -> Result<Listing> {
        let entry = self.entry(path)?;
        if !entry.is_directory {
            return Err(Error::NotDirectory(path.to_string()));
        }
        let data = self.read_payload(path, entry)?;
        parse_listing(&data)
    }

    fn entry(&self, path: &str) -> Result<Entry> {
        self.entries
            .get(&self.hash_path(path))
            .copied()
            .ok_or_else(|| Error::NotFound(path.to_string()))
    }

    fn read_payload(&mut self, path: &str, entry: Entry) -> Result<Vec<u8>> {
        let payload = entry
            .payload
            .ok_or_else(|| Error::NotPlain(path.to_string()))?;
        if payload.size > MAX_ENTRY_SIZE {
            return Err(Error::Corrupt(format!("{path}: entry too large")));
        }
        let unsupported = |name| Error::UnsupportedCompression {
            path: path.to_string(),
            kind: payload.compression,
            name,
        };
        match payload.compression {
            0 | 1 => {}
            3 => return Err(unsupported("GDeflate")),
            4 => return Err(unsupported("zstd")),
            _ => return Err(unsupported("unknown")),
        }
        let file_len = self
            .file
            .metadata()
            .map_err(|source| Error::Io {
                path: self.path.clone(),
                source,
            })?
            .len();
        let stored = if payload.compression == 0 {
            payload.size
        } else {
            payload.compressed_size
        };
        let raw = read_at(
            &mut self.file,
            &self.path,
            payload.offset,
            u64::from(stored),
            file_len,
        )?;
        if payload.compression == 0 {
            Ok(raw)
        } else {
            inflate(&raw, payload.size as usize)
        }
    }
}

fn parse_listing(data: &[u8]) -> Result<Listing> {
    let corrupt = || Error::Corrupt("truncated directory listing".to_string());
    if data.len() < 4 {
        return Err(corrupt());
    }
    let count = le_u32(data, 0) as usize;
    let lengths = data.get(4..4 + count).ok_or_else(corrupt)?;
    let mut pos = 4 + count;
    let mut listing = Listing::default();
    for &len in lengths {
        let bytes = data.get(pos..pos + usize::from(len)).ok_or_else(corrupt)?;
        pos += usize::from(len);
        let name = std::str::from_utf8(bytes)
            .map_err(|_| Error::Corrupt("directory name is not UTF-8".to_string()))?;
        match name.strip_prefix('/') {
            Some(dir) => listing.dirs.push(dir.to_string()),
            None => listing.files.push(name.to_string()),
        }
    }
    Ok(listing)
}

fn checked_len(count: usize, size: usize) -> Result<usize> {
    count
        .checked_mul(size)
        .filter(|&n| n <= MAX_ENTRY_SIZE as usize)
        .ok_or_else(|| Error::Corrupt("table size out of range".to_string()))
}

fn read_at(file: &mut File, path: &Path, offset: u64, len: u64, file_len: u64) -> Result<Vec<u8>> {
    if offset.checked_add(len).is_none_or(|end| end > file_len) {
        return Err(Error::Corrupt(format!(
            "data at {offset}+{len} is past the end of the file"
        )));
    }
    let io = |source| Error::Io {
        path: path.to_path_buf(),
        source,
    };
    file.seek(SeekFrom::Start(offset)).map_err(io)?;
    let mut buf = vec![0; len as usize];
    file.read_exact(&mut buf).map_err(io)?;
    Ok(buf)
}

/// Zlib inflate that must produce exactly `expected` bytes.
fn inflate(raw: &[u8], expected: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(expected);
    ZlibDecoder::new(raw)
        .take(expected as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::Corrupt(format!("zlib: {e}")))?;
    if out.len() != expected {
        return Err(Error::Corrupt(format!(
            "zlib stream gave {} bytes, expected {expected}",
            out.len()
        )));
    }
    Ok(out)
}

fn le_u16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn le_u64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn city_hash_of_empty_input_is_k2() {
        assert_eq!(city_hash64(b""), 0x9ae1_6a3b_2f90_404f);
    }

    #[test]
    fn listing_splits_dirs_and_files() {
        let mut data = 2u32.to_le_bytes().to_vec();
        data.extend([4, 5]);
        data.extend(b"/usaa.mbd");
        let listing = parse_listing(&data).unwrap();
        assert_eq!(listing.dirs, ["usa"]);
        assert_eq!(listing.files, ["a.mbd"]);
    }

    #[test]
    fn truncated_listing_is_an_error() {
        assert!(parse_listing(&[2, 0, 0, 0, 9]).is_err());
    }
}
