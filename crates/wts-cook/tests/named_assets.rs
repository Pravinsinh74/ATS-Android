//! The definition scan names only assets that live definitions use.
//!
//! Reads the local installs at test time (`WTS_GAME` for ATS, `WTS_GAME_ETS2`
//! for ETS2, else the default Steam paths) and keeps nothing from them. A game
//! that is not installed is skipped.

use std::path::PathBuf;

use wts_cook::all::enumerate_defs;
use wts_formats::vfs::Vfs;

/// The stock definition files keep retired models as commented-out lines.
/// A scan that reads those reports them as missing (94 in ATS before the
/// scan skipped comments). After it, under 0.5% of the named models may be
/// absent from the archives.
#[test]
fn commented_out_models_are_not_named() {
    let games = [("WTS_GAME", "F:/Steam/steamapps/common/American Truck Simulator"), ("WTS_GAME_ETS2", "F:/Steam/steamapps/common/Euro Truck Simulator 2")];
    for (var, default) in games {
        let game = std::env::var_os(var).map_or_else(|| PathBuf::from(default), PathBuf::from);
        let Ok(vfs) = Vfs::open(&game) else {
            eprintln!("no game install at {}: skipped", game.display());
            continue;
        };
        let named = enumerate_defs(&vfs, "def/world");
        assert!(named.models.len() > 1000, "{}: only {} models named", game.display(), named.models.len());
        // Named only on a commented-out line of mover_desc.base_share.sii in both games.
        let retired = "/asset/character/human/farmer/f_farmer_01_mov.pmd";
        assert!(!named.models.contains(retired), "{}: {retired} is commented out and must not be named", game.display());
        let absent = named.models.iter().filter(|p| !vfs.contains(p)).count();
        assert!(absent * 200 < named.models.len(), "{}: {absent} of {} named models are not in the archives", game.display(), named.models.len());
    }
}
