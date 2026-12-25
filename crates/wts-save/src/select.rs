//! A Freight Market pick that is not a take (save-job-take.md 12.7, measured 2026-12-08): with the
//! player's own truck away from the source company, stock offers only "Set as GPS Destination". The
//! save then gains one `job_info` unit, linked as `player.selected_job`, and player `flags` bit 10.
//! No `player_job`, no trailer and no `autosave_job`. The take itself (12.2) runs later, at the
//! source company.

use std::collections::HashMap;

use super::take::TextUnit;
use super::GameSave;
use crate::bsii::{Block, Id, Struct, Value};
use crate::game::Error;

/// Player `flags` bit set while a job is selected (measured; meaning beyond that not known).
const SELECTED: i64 = 0x400;

/// The offer fields a selected job keeps.
#[derive(Clone, Debug)]
pub struct JobPick {
    /// `cargo.<name>`.
    pub cargo: String,
    /// `company.volatile.<company>.<city>`.
    pub source: String,
    pub target: String,
    pub cargo_model_index: u32,
    pub is_articulated: bool,
    pub planned_distance_km: u32,
    pub ferry_time: u32,
    pub ferry_price: u32,
    pub urgency: u8,
    pub units_count: u32,
    pub fill_ratio: f32,
}

impl GameSave {
    /// Points `player.selected_job` at a new `job_info` unit built from `p` (replacing any earlier
    /// pick) and sets the selected flag. Fails while the player has a job.
    pub fn select_job(&mut self, p: &JobPick) -> Result<Id, Error> {
        let player = self.first("player")?;
        if self.id(player, "current_job")?.is_some() {
            return Err(Error::Take("the player already has a job".into()));
        }
        if !self.has(player, "selected_job") {
            return Err(Error::Take("this save has no player.selected_job".into()));
        }
        self.clear_selected_job()?;
        let next = self.by_id.keys().filter_map(|i| if let Id::Nameless(n) = i { Some(*n) } else { None }).max().unwrap_or(0) + 0x10;
        let id = Id::Nameless(next);
        let mut u = TextUnit { kind: "job_info".into(), name: id.to_string(), fields: vec![] };
        u.set("cargo", p.cargo.clone());
        u.set("source_company", p.source.clone());
        u.set("target_company", p.target.clone());
        u.set("cargo_model_index", p.cargo_model_index.to_string());
        u.set("is_articulated", p.is_articulated.to_string());
        u.set("is_cargo_market_job", "false");
        u.set("start_time", "0");
        u.set("planned_distance_km", p.planned_distance_km.to_string());
        u.set("ferry_time", p.ferry_time.to_string());
        u.set("ferry_price", p.ferry_price.to_string());
        u.set("urgency", p.urgency.to_string());
        u.set("special", "null");
        u.set("car", "null");
        u.set("units_count", p.units_count.to_string());
        u.set("fill_ratio", p.fill_ratio.to_string());
        let mut new_structs: Vec<Struct> = vec![];
        let unit = self.make_unit(&u, &HashMap::new(), id.clone(), &mut new_structs)?;
        let first_unit = self.doc.blocks.iter().position(|b| matches!(b, Block::Unit(_))).unwrap_or(self.doc.blocks.len());
        // Stock writes it after the player's own units; the first `vehicle` after the player is a safe
        // spot in every save (unit order carries no meaning for references).
        let at = self.all("vehicle").into_iter().find(|&b| b > player).unwrap_or(player + 1);
        self.doc.blocks.insert(at, Block::Unit(unit));
        for (i, s) in new_structs.into_iter().enumerate() {
            self.doc.blocks.insert(first_unit + i, Block::Struct(s));
        }
        self.reindex();
        let player = self.first("player")?;
        self.set(player, "selected_job", Value::Id(id.clone()))?;
        self.set_player_flag(SELECTED, true)?;
        Ok(id)
    }

    /// Drops the selected job, if any: the `job_info` unit goes, the link becomes null, the flag clears.
    pub fn clear_selected_job(&mut self) -> Result<(), Error> {
        let player = self.first("player")?;
        if !self.has(player, "selected_job") {
            return Ok(());
        }
        if let Some(old) = self.id(player, "selected_job")? {
            let b = self.block_of(&old)?;
            self.doc.blocks.remove(b);
            self.reindex();
            let player = self.first("player")?;
            self.set(player, "selected_job", Value::Id(Id::Named(vec![])))?;
        }
        self.set_player_flag(SELECTED, false)
    }

    fn set_player_flag(&mut self, bit: i64, on: bool) -> Result<(), Error> {
        let player = self.first("player")?;
        if !self.has(player, "flags") {
            return Ok(());
        }
        let old = self.int(player, "flags")?;
        let f = if on { old | bit } else { old & !bit };
        if f != old {
            let nv = super::like(self.get(player, "flags")?, f).ok_or(Error::Type("player".into(), "flags"))?;
            self.set(player, "flags", nv)?;
        }
        Ok(())
    }
}
