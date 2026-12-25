//! Round-trips every extracted stock map file. Skipped when the stock map has
//! not been extracted (it is game data and is never part of the repository).

use std::path::PathBuf;

use rw_scsmap::check::roundtrip_dir;

#[test]
fn stock_map_round_trips_byte_for_byte() {
    let dir = std::env::var_os("ROADWRIGHT_STOCK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../refs/stock/ats/map"));
    if !dir.is_dir() {
        eprintln!("stock map not extracted; skipping");
        return;
    }
    let summary = roundtrip_dir(&dir).unwrap();
    assert!(summary.files_passed > 0, "no map files found in {}", dir.display());
    assert_eq!(summary.files_failed, 0, "{:#?}", summary.failures);
}
