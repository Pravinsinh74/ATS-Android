//! Load Game (`/ui/load_game.sii`): the save slots of the current profile, newest first, read with `wts-save`.
//! The script holds the window, the close button and the mods checkbox; the rows are made by stock's code, so
//! they are ours: one button per slot, Up/Down and PageUp/PageDown to move, Enter or a click to load.

use wts_formats::vfs::Vfs;
use wts_render::Renderer;
use wts_render::overlay::Overlay;
use wts_save::profile::SaveSlot;

use super::Assets;
use super::screen::{Locale, Screen, Templates};

const CLOSE: i32 = 20;
const ROW0: i32 = 9800;
/// Rows shown at once.
pub const ROWS: usize = 8;
const LEFT: f32 = 280.0;
const RIGHT: f32 = 1160.0;
const TOP: f32 = 740.0;
const STEP: f32 = 56.0;
const HEIGHT: f32 = 44.0;
const ROW_LOOK: &str = "btn.main.menu.item.launcher";

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    None,
    Back,
    /// Load this slot folder.
    Load(String),
}

pub struct LoadGame {
    pub screen: Screen,
    pub slots: Vec<SaveSlot>,
    /// First slot shown.
    top: usize,
    pub selected: usize,
}

/// "Day 12, 08:30" from in-game minutes (day 0 is the first day; the clock is in minutes).
fn game_clock(min: u64) -> String {
    format!("Day {}, {:02}:{:02}", min / 1440 + 1, min % 1440 / 60, min % 60)
}

impl LoadGame {
    #[allow(clippy::too_many_arguments)]
    pub fn new(vfs: &Vfs, assets: &mut Assets, locale: &Locale, templates: &Templates, o: &mut Overlay, r: &mut Renderer, slots: Vec<SaveSlot>) -> anyhow::Result<LoadGame> {
        let mut screen = Screen::load(vfs, "/ui/load_game.sii", assets, locale, templates, o, r)?;
        for n in 0..ROWS {
            let top = TOP - n as f32 * STEP;
            screen.add_button(vfs, assets, locale, templates, o, r, ROW0 + n as i32, ROW_LOOK, "", [LEFT, RIGHT, top, top - HEIGHT], 40);
        }
        let mut l = LoadGame { screen, slots, top: 0, selected: 0 };
        l.sync();
        Ok(l)
    }

    pub fn sync(&mut self) {
        for n in 0..ROWS {
            let slot = self.slots.get(self.top + n);
            let label = slot.map(|s| format!("{}   {}   [{}]", if s.name.is_empty() { &s.slot } else { &s.name }, game_clock(s.game_time), s.slot)).unwrap_or_default();
            if let Some(i) = self.screen.item_mut(ROW0 + n as i32) {
                i.visible = slot.is_some();
                i.enabled = slot.is_some();
            }
            self.screen.set_label(ROW0 + n as i32, &label);
        }
    }

    /// The row id the keyboard has selected.
    pub fn selected_id(&self) -> Option<i32> {
        (self.selected >= self.top && self.selected < self.top + ROWS && self.selected < self.slots.len()).then(|| ROW0 + (self.selected - self.top) as i32)
    }

    pub fn step(&mut self, delta: i32) {
        if self.slots.is_empty() {
            return;
        }
        self.selected = (self.selected as i32 + delta).clamp(0, self.slots.len() as i32 - 1) as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + ROWS {
            self.top = self.selected + 1 - ROWS;
        }
        self.sync();
    }

    pub fn act(&mut self, id: i32) -> Event {
        if id == CLOSE {
            return Event::Back;
        }
        if (ROW0..ROW0 + ROWS as i32).contains(&id)
            && let Some(s) = self.slots.get(self.top + (id - ROW0) as usize)
        {
            return Event::Load(s.slot.clone());
        }
        Event::None
    }

    pub fn enter(&mut self) -> Event {
        match self.slots.get(self.selected) {
            Some(s) => Event::Load(s.slot.clone()),
            None => Event::None,
        }
    }
}
