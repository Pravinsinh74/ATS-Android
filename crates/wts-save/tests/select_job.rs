//! save-job-take.md 12.7 (measured 2026-12-08): a Freight Market pick with the own truck away from the
//! source only selects the job. `OTS_TEST_OWN` = a folder with `base/game.sii` (own truck at HQ) and
//! `fm-take/game.sii` (the same save after "Set as GPS Destination"), both written by stock.

use std::path::Path;

use wts_save::game::{GameSave, JobPick};
use wts_save::profile::load_game_file;

const FIELDS: [&str; 15] = [
    "cargo", "source_company", "target_company", "cargo_model_index", "is_articulated", "is_cargo_market_job", "start_time",
    "planned_distance_km", "ferry_time", "ferry_price", "urgency", "special", "car", "units_count", "fill_ratio",
];

fn selected(g: &GameSave) -> usize {
    let p = g.first("player").unwrap();
    let id = g.id(p, "selected_job").unwrap().expect("a selected job");
    g.block_of(&id).unwrap()
}

#[test]
fn freight_market_pick_matches_stock() {
    let Ok(dir) = std::env::var("OTS_TEST_OWN") else { return };
    let dir = Path::new(&dir);
    let stock = load_game_file(&dir.join("fm-take/game.sii")).unwrap();
    let mut g = load_game_file(&dir.join("base/game.sii")).unwrap();
    let sb = selected(&stock);
    let text = |f: &'static str| match stock.get(sb, f).unwrap() {
        wts_save::bsii::Value::Id(i) => i.to_string(),
        v => format!("{v:?}"),
    };
    let num = |f: &'static str| stock.int(sb, f).unwrap();
    let pick = JobPick {
        cargo: text("cargo"),
        source: text("source_company"),
        target: text("target_company"),
        cargo_model_index: num("cargo_model_index") as u32,
        is_articulated: false,
        planned_distance_km: num("planned_distance_km") as u32,
        ferry_time: num("ferry_time") as u32,
        ferry_price: num("ferry_price") as u32,
        urgency: num("urgency") as u8,
        units_count: num("units_count") as u32,
        fill_ratio: 1.0,
    };
    g.select_job(&pick).unwrap();
    let gb = selected(&g);
    for f in FIELDS {
        assert_eq!(g.get(gb, f).unwrap(), stock.get(sb, f).unwrap(), "job_info.{f}");
    }
    let (p, sp) = (g.first("player").unwrap(), stock.first("player").unwrap());
    assert_eq!(g.int(p, "flags").unwrap(), stock.int(sp, "flags").unwrap(), "player.flags");

    // Round trip, then a second pick replaces the first, and clearing restores the base.
    let doc = if g.is_text() { wts_save::from_text::to_document(&wts_save::text::to_text(&g.doc)).unwrap() } else { wts_save::bsii::Document::parse(&g.doc.to_bytes()).unwrap() };
    let back = GameSave::new(doc);
    // Text: struct numbers follow unit order, so compare what is written.
    if g.is_text() {
        assert!(wts_save::text::to_text(&back.doc) == wts_save::text::to_text(&g.doc), "text round trip");
    } else {
        assert!(back.doc.blocks == g.doc.blocks, "binary round trip");
    }
    assert_eq!(back.get(selected(&back), "cargo").unwrap(), stock.get(sb, "cargo").unwrap());
    let base = load_game_file(&dir.join("base/game.sii")).unwrap();
    let units = |g: &GameSave| g.all("job_info").len();
    g.select_job(&pick).unwrap();
    assert_eq!(units(&g), units(&base) + 1);
    g.clear_selected_job().unwrap();
    assert_eq!(units(&g), units(&base));
    let bp = base.first("player").unwrap();
    assert_eq!(g.int(p, "flags").unwrap(), base.int(bp, "flags").unwrap());
    assert!(g.id(p, "selected_job").unwrap().is_none());
}

