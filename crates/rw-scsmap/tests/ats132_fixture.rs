//! Native Linux integration test against an exported ATS 1.32 1-sector fixture.
//!
//! Run with:
//! ```bash
//! cargo test -p rw-scsmap --test ats132_fixture -- --nocapture
//! ```
//! Skips cleanly if `test_fixtures/ats132_fixture/` has not been populated yet.

use std::path::{Path, PathBuf};

use rw_scsmap::files::{data_kinds, DataFile, Mbd, Sector, Span};

fn fixture_dir() -> Option<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest.parent()?.parent()?;
    let candidate = repo_root.join("test_fixtures/ats132_fixture");
    if candidate.is_dir() {
        Some(candidate)
    } else {
        None
    }
}

fn hex_slice(bytes: &[u8], from: usize, len: usize) -> String {
    let end = (from + len).min(bytes.len());
    if from >= end {
        return String::new();
    }
    bytes[from..end]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_file(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
}

#[test]
fn ats132_fixture_parses_mbd_base_data_aux() {
    let Some(dir) = fixture_dir() else {
        eprintln!(
            "SKIP: test_fixtures/ats132_fixture/ not found (export ats132_fixture.zip from the Android app and extract it there)."
        );
        return;
    };

    let mbd_path = dir.join("map/usa.mbd");
    let mbd_bytes = read_file(&mbd_path);
    let mbd = Mbd::parse(&mbd_bytes).unwrap_or_else(|e| {
        let off = e.error.offset;
        panic!(
            "MBD FAIL {} at offset {off}: {e}\n  bytes[{}..]: {}",
            mbd_path.display(),
            off.saturating_sub(32),
            hex_slice(&mbd_bytes, off.saturating_sub(32), 64)
        );
    });
    eprintln!(
        "MBD OK: v{} ({} B) start={:?}",
        mbd.header.core_map_version,
        mbd_bytes.len(),
        mbd.body.start_position
    );

    let base_path = dir.join("map/usa/sec-0019+0009.base");
    let base_bytes = read_file(&base_path);
    let mut base_spans: Vec<Span> = Vec::new();
    let base = Sector::parse_with_spans(&base_bytes, &mut base_spans).unwrap_or_else(|e| {
        let off = e.error.offset;
        let last = base_spans.last();
        panic!(
            "BASE FAIL {} at offset {off}: {e}\n  last_span={last:?}\n  bytes[{}..]: {}",
            base_path.display(),
            off.saturating_sub(32),
            hex_slice(&base_bytes, off.saturating_sub(32), 64)
        );
    });
    eprintln!(
        "BASE OK: v{} ({} items, {} nodes)",
        base.header.core_map_version,
        base.items.len(),
        base.nodes.len()
    );

    let kinds = data_kinds(&base);
    let data_path = dir.join("map/usa/sec-0019+0009.data");
    let data_bytes = read_file(&data_path);
    let mut data_spans: Vec<Span> = Vec::new();
    let data = DataFile::parse_with_spans(&data_bytes, &kinds, &mut data_spans).unwrap_or_else(|e| {
        let off = e.error.offset;
        let last = data_spans.last();
        let s0 = last.map_or(0, |s| s.start);
        panic!(
            "DATA FAIL {} at offset {off}: {e}\n  last_span={last:?} (#{})\n  span[{}..]: {}\n  err[{}..]: {}",
            data_path.display(),
            data_spans.len(),
            s0,
            hex_slice(&data_bytes, s0, 48),
            off.saturating_sub(64),
            hex_slice(&data_bytes, off.saturating_sub(64), 128)
        );
    });
    eprintln!(
        "DATA OK: v{} ({} entries)",
        data.header.core_map_version,
        data.entries.len()
    );

    let aux_path = dir.join("map/usa/sec-0019+0009.aux");
    let aux_bytes = read_file(&aux_path);
    let mut aux_spans: Vec<Span> = Vec::new();
    let aux = Sector::parse_with_spans(&aux_bytes, &mut aux_spans).unwrap_or_else(|e| {
        let off = e.error.offset;
        let last = aux_spans.last();
        let s0 = last.map_or(0, |s| s.start);
        panic!(
            "AUX FAIL {} at offset {off}: {e}\n  last_span={last:?} (#{})\n  span[{}..]: {}\n  err[{}..]: {}",
            aux_path.display(),
            aux_spans.len(),
            s0,
            hex_slice(&aux_bytes, s0, 48),
            off.saturating_sub(64),
            hex_slice(&aux_bytes, off.saturating_sub(64), 128)
        );
    });
    eprintln!(
        "AUX OK: v{} ({} items, {} nodes)",
        aux.header.core_map_version,
        aux.items.len(),
        aux.nodes.len()
    );
}
