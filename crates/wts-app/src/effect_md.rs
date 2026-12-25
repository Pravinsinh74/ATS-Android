//! The text of docs/effect-coverage.md, written by `ots effects --md` (a child module of `effect_cov`).

use std::collections::BTreeMap;

use super::{Row, kind_name};
use crate::effect_flags::{FLAGS, Flag, Status, find, tokens};

/// `(effect, materials)` of the "material effects" line of `who` ("truck" or "trailer") in a play log.
pub(super) fn vehicle_effects(log: &str, who: &str) -> Vec<(String, u32)> {
    let key = format!("{who} model: material effects: ");
    log.lines()
        .find_map(|l| l.strip_prefix(&key))
        .map(|l| {
            l.split(", ")
                .filter_map(|e| {
                    let (name, n) = e.rsplit_once(" x")?;
                    Some((name.to_string(), n.trim().parse().ok()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

struct TokenStat {
    draws: u64,
    draws_1500: u64,
    draws_300: u64,
    effects: u32,
    example: String,
    best: u64,
}

fn cell(s: &str) -> String {
    s.replace('|', "/")
}

fn flags_of(e: &str) -> String {
    tokens(e).iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(" ")
}

fn ignored_of(e: &str, unread: &[String]) -> String {
    let mut v: Vec<String> = tokens(e)
        .into_iter()
        .filter(|t| find(t).is_none_or(|f| f.status != Status::Done))
        .map(|t| match find(&t) {
            Some(f) => format!("`{t}` ({})", f.status.name()),
            None => format!("`{t}` (unclassified)"),
        })
        .collect();
    if !unread.is_empty() {
        v.push(format!("unread slots: {}", unread.join(", ")));
    }
    if v.is_empty() { "-".into() } else { v.join(", ") }
}

fn source_of(e: &str) -> String {
    let mut v: Vec<&str> = Vec::new();
    for tok in tokens(e) {
        if let Some(f) = find(&tok)
            && (f.status != Status::Done || matches!(tok.as_str(), "mult_dif" | "oclu" | "over_dif" | "iamod"))
            && !v.contains(&f.source)
        {
            v.push(f.source);
        }
    }
    if v.is_empty() {
        find("dif").map(|f| f.source.to_string()).unwrap_or_default()
    } else {
        v.iter().take(3).map(|s| cell(s)).collect::<Vec<_>>().join("; ")
    }
}

/// The whole of docs/effect-coverage.md.
pub(super) fn markdown(rows: &BTreeMap<String, Row>, truck: &[(String, u32)], trailer: &[(String, u32)], sectors: usize, radius: f64) -> String {
    let mut order: Vec<(&String, &Row)> = rows.iter().collect();
    order.sort_by_key(|(_, r)| std::cmp::Reverse((r.draws_1500, r.draws)));
    let total_draws: u64 = rows.values().map(|r| r.draws).sum();
    let near_draws: u64 = rows.values().map(|r| r.draws_1500).sum();
    let near_tris: u64 = rows.values().map(|r| r.tris_1500).sum();
    let mut stats: BTreeMap<String, TokenStat> = BTreeMap::new();
    for (e, r) in &order {
        for t in tokens(e) {
            let s = stats.entry(t).or_insert(TokenStat { draws: 0, draws_1500: 0, draws_300: 0, effects: 0, example: String::new(), best: 0 });
            s.draws += r.draws;
            s.draws_1500 += r.draws_1500;
            s.draws_300 += r.draws_300;
            s.effects += 1;
            if r.draws_1500 + 1 > s.best && !r.example_mesh.starts_with('(') {
                s.best = r.draws_1500 + 1;
                s.example = r.example_mesh.clone();
            }
        }
    }
    let mut o = String::new();
    o.push_str("# Effect coverage of the first slice\n\n");
    o.push_str("Written by `ots effects --md docs/effect-coverage.md --vehicle-log <ots play --trailer log>` (`crates/wts-app/src/effect_cov.rs`; the meaning and our treatment of each flag live in `effect_flags.rs`). CPU only. Rerun it when the renderer changes and update the statuses in `effect_flags.rs` in the same commit.\n\n");
    o.push_str("## What is counted\n\n");
    o.push_str(&format!("- The slice is the {sectors} map sectors within {radius:.0} m of the Barstow compare spot (-95851.8, 12555.4), read as the streamer reads them, plus the stock truck and the stock dry-van trailer of `ots play --spot barstow --trailer`.\n"));
    o.push_str(&format!("- **Uses** are draws (one submesh of one placed instance with one material). {total_draws} draws in all, {near_draws} of them within 1,500 m of the spot ({near_tris} triangles at LOD 0, before LOD and culling). Vegetation dominates the far count.\n"));
    o.push_str("- A flag is Done when the renderer reads it and what it draws follows the public formula; Partial when part of the meaning is drawn and part is left out; Missing when it is ignored or the draw is hidden. Statuses come from reading `wts-render`, not from a picture comparison.\n");
    o.push_str("- Sources: **BT** is SCS Blender Tools (GPL-2.0-or-later, published by SCS), file `eut2/<dir>/__init__.py` or `flavors/<name>.py`; **Wiki** is the SCS modding wiki page \"Supported shaders\". The number in brackets is the section of `docs/materials.md` that restates the formula. \"No public graph\" means neither source has one.\n\n");
    o.push_str("## How an effect name reaches the renderer\n\n");
    o.push_str("1. The material file names an effect (`eut2.dif.spec.weight.tsnmapcalc.rfx`). `wts_formats::material::Material::class()` reads it for the blend class: hidden (`none`, `shadowmap`, `light.tex`, `window.night`, `lightmap.night`, `flare`, `sky`, `awhite.decal.mult`, or no base texture), cut-out (a part `a`, `grass`, `foliage`, `.veg`, `leaves`), blend (`decal`, `over`, `glass`, `blend`), water, else opaque.\n");
    o.push_str("2. `wts_render::scene::effect_kind` picks the formula from substrings (`ui.font.msdf`, `ui.`, `glass`, `unlit.tex`, `.amod.`, `.iamod.`, `.mult.dif`, `.weight.dif`, `.over.dif.opac`, `.oclu`, `.leaves`, `.grass`, else plain `dif`) and `material_info_of` adds the `MAT_*` bits (veg, glow, light, decal, multiply) and the texture slots the formula reads.\n");
    o.push_str("3. `draw.frag` and its `fx_*.glsl` includes shade by that formula; the cull shader sorts draws into the opaque, cut-out and blend buckets by the `MAT_*` bits. Every other part of the name is not read. Vehicles take their own path (`truck_model.rs`, `truck_paint.rs`): the same `effect_kind` plus glass, paint, lamp and the vehicle environment.\n\n");

    // Ten largest gaps.
    let mut top: Vec<(&String, &TokenStat, &Flag)> = stats.iter().filter_map(|(t, s)| find(t).filter(|f| f.status != Status::Done).map(|f| (t, s, f))).collect();
    top.sort_by_key(|(_, s, _)| std::cmp::Reverse((s.draws_1500, s.draws)));
    o.push_str("## The ten largest gaps by slice use\n\n");
    o.push_str("Missing or Partial flags, by draws within 1,500 m (all draws in brackets). A draw carries every flag of its effect, so the rows overlap and do not add up.\n\n");
    o.push_str("| # | flag | status | draws within 1.5 km (all) | example model | what is left out |\n|---|---|---|---:|---|---|\n");
    for (i, (t, s, f)) in top.iter().take(10).enumerate() {
        o.push_str(&format!("| {} | `{t}` | {} | {} ({}) | `{}` | {} |\n", i + 1, f.status.name(), s.draws_1500, s.draws, cell(&s.example), cell(f.ignored)));
    }

    // Flag table.
    o.push_str("\n## Flags\n\nSorted by draws within 1,500 m of the spot. `effects` is how many distinct effect names carry the flag in the slice. Two-part flags are written joined: `add_env`, `mult_dif`, `over_dif`; the three normal-map spellings are folded into `tsnmap`, `tsnmapuv`, `tsnmapcalc`.\n\n");
    o.push_str("| flag | status | draws within 1.5 km | within 300 m | all | effects | what it means | our path | flags we ignore | example | public source |\n|---|---|---:|---:|---:|---:|---|---|---|---|---|\n");
    let mut flag_rows: Vec<(&String, &TokenStat)> = stats.iter().collect();
    flag_rows.sort_by_key(|(_, s)| std::cmp::Reverse((s.draws_1500, s.draws)));
    let mut unclassified: Vec<(&String, &TokenStat)> = Vec::new();
    for (t, s) in &flag_rows {
        let Some(f) = find(t) else {
            unclassified.push((t, s));
            continue;
        };
        o.push_str(&format!(
            "| `{t}` | {} | {} | {} | {} | {} | {} | {} | {} | `{}` | {} |\n",
            f.status.name(),
            s.draws_1500,
            s.draws_300,
            s.draws,
            s.effects,
            cell(f.means),
            cell(f.ours),
            cell(f.ignored),
            cell(&s.example),
            cell(f.source)
        ));
    }
    if !unclassified.is_empty() {
        o.push_str("\nNot classified (no public meaning found, or too rare to read): ");
        o.push_str(&unclassified.iter().map(|(t, s)| format!("`{t}` ({} draws, {} within 1.5 km)", s.draws, s.draws_1500)).collect::<Vec<_>>().join(", "));
        o.push_str(".\n");
    }
    let unused = FLAGS.iter().filter(|f| !stats.contains_key(f.token)).map(|f| format!("`{}`", f.token)).collect::<Vec<_>>();
    if !unused.is_empty() {
        o.push_str(&format!("\nFlags classified above that this slice does not use: {}.\n", unused.join(", ")));
    }

    // Effect table.
    o.push_str("\n## Effects used within 1,500 m of the spot\n\n");
    o.push_str("One row per effect name, sorted by draws within 1,500 m. `our path` is the formula (`effect_kind`) and the class (`material_info_of`) the renderer picks; `hidden` means the draw is dropped. Examples are the biggest near model, or a generated road, ground or item mesh when no model carries the effect.\n\n");
    o.push_str("| effect | draws within 1.5 km | within 300 m | all draws | materials | flags | our path | flags we ignore | example model | example material | public source |\n|---|---:|---:|---:|---:|---|---|---|---|---|---|\n");
    for (e, r) in order.iter().filter(|(_, r)| r.draws_1500 > 0) {
        o.push_str(&format!(
            "| `{e}` | {} | {} | {} | {} | {} | {} / {} | {} | `{}` | `{}` | {} |\n",
            r.draws_1500,
            r.draws_300,
            r.draws,
            r.materials.len(),
            flags_of(e),
            kind_name(r.rec.kind),
            r.rec.class,
            cell(&ignored_of(e, &r.rec.unread)),
            cell(&r.example_mesh),
            cell(&r.example_material),
            source_of(e)
        ));
    }
    let far: Vec<&(&String, &Row)> = order.iter().filter(|(_, r)| r.draws_1500 == 0).collect();
    o.push_str(&format!("\n## Effects seen only farther out ({} names, {} draws)\n\n", far.len(), far.iter().map(|(_, r)| r.draws).sum::<u64>()));
    o.push_str(
        &far.iter()
            .map(|(e, r)| format!("`{e}` ({}, {}{})", r.draws, kind_name(r.rec.kind), if r.rec.unread.is_empty() { String::new() } else { format!(", unread {}", r.rec.unread.join("/")) }))
            .collect::<Vec<_>>()
            .join("; "),
    );
    o.push('\n');

    // Vehicles.
    for (who, list) in [("Truck (Kenworth W900, the `ots play` start truck)", truck), ("Trailer (stock 53 ft dry van, `--trailer`)", trailer)] {
        if list.is_empty() {
            continue;
        }
        o.push_str(&format!("\n## {who}\n\nMaterials per effect, from the model loader's own line (`truck model: material effects`, `trailer model: material effects`). Vehicles are always near the camera. They run through `truck_model.rs`: glass, `truckpaint`, `lamp` and `add.env` have their own kinds there, with the vehicle environment stand-in instead of the cube map.\n\n"));
        o.push_str("| effect | materials | flags | flags we ignore | public source |\n|---|---:|---|---|---|\n");
        let mut l = list.to_vec();
        l.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for (e, n) in &l {
            o.push_str(&format!("| `{e}` | {n} | {} | {} | {} |\n", flags_of(e), cell(&ignored_of(e, &[])), source_of(e)));
        }
    }
    o
}
