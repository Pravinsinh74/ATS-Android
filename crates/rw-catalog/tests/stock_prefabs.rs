//! Sanity checks on every stock prefab descriptor: a misread block would give
//! non-unit vectors, dangling curve indices or impossible lengths. Skipped
//! when the game is not installed.

use std::path::PathBuf;

use rw_catalog::{prefabs, Game};

fn game_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("ROADWRIGHT_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    dir.is_dir().then_some(dir)
}

fn unit(v: &[f32]) -> bool {
    (v.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-2
}

#[derive(Default, Debug)]
struct Tally {
    checked: u64,
    bad: u64,
}

impl Tally {
    fn add(&mut self, ok: bool) {
        self.checked += 1;
        self.bad += u64::from(!ok);
    }
}

#[test]
fn stock_descriptors_are_consistent() {
    let Some(dir) = game_dir() else {
        eprintln!("game not installed; skipping");
        return;
    };
    let mut game = Game::open(&dir).unwrap();
    let entries = prefabs::catalog(&mut game).unwrap();
    let [mut direction, mut index, mut quat, mut length, mut kind, mut link] =
        <[Tally; 6]>::default();
    for entry in &entries {
        let Some(d) = &entry.descriptor else { continue };
        let curves = d.curves.len() as u32;
        for node in &d.nodes {
            direction.add(unit(&node.direction));
            for &i in node.input_lanes.iter().chain(&node.output_lanes) {
                index.add(i < curves);
            }
        }
        for (i, c) in d.curves.iter().enumerate() {
            quat.add(unit(&c.start_rotation) && unit(&c.end_rotation));
            let chord: f32 = (0..3).map(|a| (c.end[a] - c.start[a]).powi(2)).sum::<f32>().sqrt();
            length.add(c.length >= chord - 0.05 && c.length <= chord * 4.0 + 5.0);
            for &next in &c.next {
                index.add(next < curves);
                // The next curve must start where this one ends.
                if let Some(n) = d.curves.get(next as usize) {
                    let gap: f32 = (0..3).map(|a| (n.start[a] - c.end[a]).powi(2)).sum::<f32>().sqrt();
                    link.add(gap < 0.1 && n.previous.contains(&(i as u32)));
                }
            }
        }
        for s in &d.spawn_points {
            kind.add(s.kind < 26 && unit(&s.rotation));
        }
    }
    eprintln!("prefabs {}", entries.len());
    for (name, t) in [
        ("node direction", &direction),
        ("curve index", &index),
        ("curve rotation", &quat),
        ("curve length", &length),
        ("curve links", &link),
        ("spawn point", &kind),
    ] {
        eprintln!("{name:16} checked {:7} bad {}", t.checked, t.bad);
        assert!(t.checked > 0, "{name}: nothing checked");
        assert!(t.bad * 200 <= t.checked, "{name}: more than 0.5% inconsistent");
    }
}
