//! The installed game as one read-only file tree made of its `.scs` archives.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rw_hashfs::Archive;

use crate::sii::{self, Unit};
use crate::Error;

pub struct Game {
    /// `(file name, archive)` in lookup order: the first archive that holds a
    /// path wins. Stock archives do not overlap in what the catalog reads.
    archives: Vec<(String, Archive)>,
}

impl Game {
    /// Opens every `.scs` archive in the game's install directory.
    pub fn open(dir: &Path) -> Result<Self, Error> {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| Error::Io(dir.display().to_string(), e))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "scs"))
            .collect();
        paths.sort();
        let mut archives = Vec::new();
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            archives.push((name, Archive::open(&path)?));
        }
        if archives.is_empty() {
            return Err(Error::NoArchives(dir.display().to_string()));
        }
        Ok(Self { archives })
    }

    /// Name of the archive that supplies `path`.
    pub fn source_of(&self, path: &str) -> Option<&str> {
        let path = path.trim_matches('/');
        self.archives
            .iter()
            .find(|(_, a)| a.contains(path))
            .map(|(name, _)| name.as_str())
    }

    pub fn contains(&self, path: &str) -> bool {
        self.source_of(path).is_some()
    }

    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, Error> {
        let path = path.trim_matches('/');
        match self.archives.iter_mut().find(|(_, a)| a.contains(path)) {
            Some((_, archive)) => Ok(archive.read_file(path)?),
            None => Err(Error::Missing(path.to_string())),
        }
    }

    /// File names directly under `dir`, merged over all archives.
    pub fn files_in(&mut self, dir: &str) -> Result<BTreeSet<String>, Error> {
        let dir = dir.trim_matches('/');
        let mut names = BTreeSet::new();
        for (_, archive) in &mut self.archives {
            if archive.is_directory(dir) {
                names.extend(archive.list_dir(dir)?.files);
            }
        }
        Ok(names)
    }

    /// Parses one `.sii` file, resolving includes relative to its directory.
    pub fn units(&mut self, path: &str) -> Result<Vec<Unit>, Error> {
        let path = path.trim_matches('/');
        let text = String::from_utf8_lossy(&self.read(path)?).into_owned();
        let base = path.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
        Ok(sii::parse(&text, &mut |include| {
            let target = match include.strip_prefix('/') {
                Some(absolute) => absolute.to_string(),
                None => format!("{base}/{include}"),
            };
            self.read(&target)
                .ok()
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        }))
    }

    /// Units from every `<dir>/<stem>.sii` and `<dir>/<stem>.<suffix>.sii`
    /// (base definitions plus those added by DLCs), keyed by unit name.
    pub fn definitions(&mut self, dir: &str, stem: &str) -> Result<BTreeMap<String, Unit>, Error> {
        let mut out = BTreeMap::new();
        for file in self.files_in(dir)? {
            let matches = file
                .strip_prefix(stem)
                .is_some_and(|rest| rest.starts_with('.') && rest.ends_with(".sii"));
            if matches {
                for unit in self.units(&format!("{dir}/{file}"))? {
                    out.insert(unit.name.clone(), unit);
                }
            }
        }
        Ok(out)
    }
}
