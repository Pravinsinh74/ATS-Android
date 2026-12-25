//! What the installed game offers a generated map: prefab descriptors, model
//! bounds and the definitions that name them. Everything is read from the
//! game's archives; nothing is copied out of them.

pub mod game;
pub mod models;
pub mod ppd;
pub mod prefabs;
pub mod sii;

pub use game::Game;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(String, #[source] std::io::Error),
    #[error("no .scs archives in {0}")]
    NoArchives(String),
    #[error(transparent)]
    Archive(#[from] rw_hashfs::Error),
    #[error("{0} is not in any game archive")]
    Missing(String),
    #[error("model file version {0:#x} is not supported")]
    ModelVersion(u32),
    #[error("prefab descriptor version {0:#x} is not supported")]
    PrefabVersion(u32),
    #[error("file ends before offset {0:#x}")]
    Truncated(usize),
}

/// Decodes a base-38 packed token.
pub fn token_text(mut value: u64) -> String {
    const CHARS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz_";
    let mut out = String::new();
    while value != 0 {
        let digit = (value % 38) as usize;
        if digit > 0 {
            out.push(char::from(CHARS[digit - 1]));
        }
        value /= 38;
    }
    out
}
