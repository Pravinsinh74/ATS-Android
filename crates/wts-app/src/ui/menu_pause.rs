//! The in-game Escape menu: stock's top bar and "Menu" popup (`/ui/desktop_top_bar.sii`,
//! `/ui/desktop_burger_menu.sii`) over the frozen world. Stock's Escape opens its desktop (garage scene,
//! bottom bar, system popup); only the top bar and the popup are drawn here (`docs/ui.md`, defects).
//! Rows and strings: the popup's own entries from the game's locale (`profile_sel_link` Title Screen,
//! `options`, `quit_game`, `drive`, `overlay_map_job_list`). Which row does what is bound in `controls.rs`.

use wts_formats::vfs::Vfs;
use wts_render::Renderer;
use wts_render::overlay::Overlay;

use super::Assets;
use super::screen::{Fit, Locale, Screen, Templates};

/// The popup's rows, top to bottom: id, locale key. Ids are ours (the script has no rows).
pub const ROWS: [(i32, &str, Row); 5] = [
    (9001, "drive", Row::Resume),
    (9002, "overlay_map_job_list", Row::JobList),
    (9003, "options", Row::Options),
    (9004, "profile_sel_link", Row::TitleScreen),
    (9005, "quit_game", Row::Quit),
];

/// What a popup row does. `controls::row_act` maps rows through this table, so the drawn list and the actions cannot drift apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Resume,
    JobList,
    Options,
    TitleScreen,
    Quit,
}
/// The look of a popup row: the main menu's own item look (the popup's look is in stock's code).
const ROW_LOOK: &str = "btn.main.menu.item.launcher";
const ROW_LEFT: f32 = 17.0;
const ROW_RIGHT: f32 = 257.0;
const ROW_TOP: f32 = 790.0;
const ROW_STEP: f32 = 50.0;
const ROW_HEIGHT: f32 = 40.0;

pub struct Pause {
    assets: Assets,
    screen: Screen,
}

impl Pause {
    pub fn new(vfs: &Vfs, o: &mut Overlay, r: &mut Renderer) -> anyhow::Result<Pause> {
        let mut assets = Assets::new(vfs)?;
        super::screen::fix_text_templates(vfs, &mut assets);
        let (locale, templates) = (Locale::load(vfs), Templates::load(vfs));
        let mut screen = Screen::load(vfs, "/ui/desktop_top_bar.sii", &mut assets, &locale, &templates, o, r)?;
        let popup = Screen::load(vfs, "/ui/desktop_burger_menu.sii", &mut assets, &locale, &templates, o, r)?;
        screen.items.extend(popup.items);
        for (n, (id, key, _)) in ROWS.iter().enumerate() {
            let top = ROW_TOP - n as f32 * ROW_STEP;
            screen.add_button(vfs, &mut assets, &locale, &templates, o, r, *id, ROW_LOOK, locale.get(key).unwrap_or(key), [ROW_LEFT, ROW_RIGHT, top, top - ROW_HEIGHT], 40);
        }
        Ok(Pause { assets, screen })
    }

    /// Draws the menu with row `row` highlighted.
    pub fn draw(&self, o: &mut Overlay, window: (u32, u32), row: usize) {
        let (w, h) = (window.0 as f32, window.1 as f32);
        o.rect(0.0, 0.0, w, h, [0, 0, 0, 150]);
        let fit = Fit::new((w, h));
        self.screen.draw(o, &self.assets, fit, ROWS.get(row).map(|r| r.0), None);
    }

    /// The row under a window point.
    pub fn row_at(&self, window: (u32, u32), p: [f32; 2]) -> Option<usize> {
        let fit = Fit::new((window.0 as f32, window.1 as f32));
        let id = self.screen.hit(fit.design(p))?;
        ROWS.iter().position(|r| r.0 == id)
    }
}
