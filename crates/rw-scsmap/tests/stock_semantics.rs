//! Cross-checks on the stock map that do not depend on our own writer: if a
//! field were misaligned, node references and lengths would stop making sense.

use std::collections::HashMap;
use std::path::PathBuf;

use rayon::prelude::*;
use rw_scsmap::check::map_files;
use rw_scsmap::{ItemData, Sector};

fn stock_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("ROADWRIGHT_STOCK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../refs/stock/ats/map"));
    dir.is_dir().then_some(dir)
}

fn sectors(dir: &std::path::Path) -> Vec<PathBuf> {
    map_files(dir)
        .unwrap()
        .into_iter()
        .filter(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("base" | "aux" | "snd")
            )
        })
        .collect()
}

#[test]
fn node_references_resolve() {
    let Some(dir) = stock_dir() else {
        eprintln!("stock map not extracted; skipping");
        return;
    };
    let files = sectors(&dir);
    let parsed: Vec<Sector> = files
        .par_iter()
        .map(|p| Sector::parse(&std::fs::read(p).unwrap()).unwrap())
        .collect();

    // uid -> (forward item uid, backward item uid)
    let mut nodes: HashMap<u64, (u64, u64)> = HashMap::new();
    let mut bad_rotation = 0u64;
    let mut node_total = 0u64;
    let mut collect_node = |n: &rw_scsmap::Node| {
        node_total += 1;
        let norm: f32 = n.rotation.iter().map(|q| q * q).sum();
        if (norm - 1.0).abs() > 1e-3 {
            bad_rotation += 1;
        }
        nodes.insert(n.uid, (n.forward_item_uid, n.backward_item_uid));
    };
    for sector in &parsed {
        sector.nodes.iter().for_each(&mut collect_node);
        for item in &sector.items {
            if let ItemData::Compound(c) = &item.data {
                c.nodes.iter().for_each(&mut collect_node);
            }
        }
    }
    // A handful of stock nodes carry a non-unit quaternion; a misparse would hit most of them.
    eprintln!("non-unit rotations: {bad_rotation} of {node_total} nodes");
    assert!(bad_rotation * 100_000 < node_total);

    // Every node an item names must exist (uid 0 marks an unused slot), and
    // nearly all must point back at the item. Chains share nodes between
    // neighbouring items, so a few percent may legitimately point elsewhere.
    #[derive(Default)]
    struct Tally {
        refs: u64,
        missing: u64,
        elsewhere: u64,
        example: String,
    }
    let mut tallies: HashMap<&'static str, Tally> = HashMap::new();
    let mut check = |name: &'static str, uid: u64, node_uids: Vec<u64>| {
        let t = tallies.entry(name).or_default();
        for n in node_uids.into_iter().filter(|&n| n != 0) {
            t.refs += 1;
            match nodes.get(&n) {
                None => {
                    t.missing += 1;
                    if t.example.is_empty() {
                        t.example = format!("item {uid:#x} names absent node {n:#x}");
                    }
                }
                Some(&(f, b)) if f != uid && b != uid => {
                    t.elsewhere += 1;
                    if t.example.is_empty() {
                        t.example = format!("item {uid:#x} node {n:#x} -> fwd {f:#x} back {b:#x}");
                    }
                }
                Some(_) => {}
            }
        }
    };
    for sector in &parsed {
        for item in &sector.items {
            check(item.data.name(), item.header.uid, item.data.node_uids());
            if let ItemData::Compound(c) = &item.data {
                for child in &c.items {
                    check(child.data.name(), child.header.uid, child.data.node_uids());
                }
            }
        }
    }
    let mut report: Vec<_> = tallies.iter().collect();
    report.sort_by_key(|(name, _)| **name);
    for (name, t) in &report {
        eprintln!(
            "{name:16} refs {:9}  absent {:7}  elsewhere {:7}  {}",
            t.refs, t.missing, t.elsewhere, t.example
        );
    }
    for (name, t) in &report {
        assert!(t.missing * 1000 <= t.refs, "{name}: too many absent nodes");
        assert!(t.elsewhere * 50 <= t.refs, "{name}: too many nodes point elsewhere");
    }
}
