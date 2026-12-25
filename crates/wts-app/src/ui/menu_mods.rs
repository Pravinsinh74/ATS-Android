//! The mod manager (`/ui/mod_manager.sii`, help `/ui/mod_manager_help.sii`).
//!
//! The scripts hold the windows and buttons. The cards, the active list, the search box and the
//! droplists are made by the game's code, so they are placed here: card geometry from the button
//! template `btn.mod_tile`, row geometry from `btn.enabled_mod2`, list places from the script.
//! Mods come from the `mod/` folder of the profiles' home ([`wts_formats::modpack`]); the choice is
//! the profile's `active_mods` list.

use std::path::Path;

use wts_formats::modpack::{self, ModPackage, Package};
use wts_formats::vfs::Vfs;
use wts_render::Renderer;
use wts_render::overlay::{AtlasId, Overlay};

use super::screen::{Fit, Locale, Screen, Templates};
use super::{Assets, DESIGN_HEIGHT, Markup};

const DEACTIVATE: i32 = 1000;
const ACTIVATE: i32 = 1001;
const DEACTIVATE_ALL: i32 = 1002;
const ACTIVATE_ALL: i32 = 1003;
const HELP: i32 = 1004;
const UP: i32 = 1005;
const DOWN: i32 = 1006;
const TOP: i32 = 1007;
const BOTTOM: i32 = 1008;
const CLOSE: i32 = 100;
const CONFIRM: i32 = 101;
const FAVORITES_ONLY: i32 = 155;
const CATEGORY: i32 = 157;
const WORKSHOP_ONLY: i32 = 168;
const NO_MODS: i32 = 1654;
const NO_ACTIVE: i32 = 1655;
const WORKSHOP_DOWNLOAD: i32 = 1010;
const PROFILE_HEADER: i32 = 1670;
const SORT: i32 = 9156;
const LEAVE_YES: i32 = 9201;
const LEAVE_NO: i32 = 9202;
const HELP_CLOSE: i32 = 20;
const HELP_OK: i32 = 21;
const CATEGORY_ROW: i32 = 9300;
const CARD: i32 = 20_000;
const STAR: i32 = 30_000;
const INFO_BUTTON: i32 = 40_000;
const DETAILS_CLOSE: i32 = 805;
const ROW: i32 = 50_000;

// Design units (1440 x 900, y up).
const CARD_SIZE: [f32; 2] = [296.0, 257.0];
const CARD_X: [f32; 3] = [30.0, 336.0, 642.0];
const CARD_TOP: f32 = 742.0;
const CARD_STEP: f32 = 267.0;
const CARDS_SHOWN: usize = 6;
const ROW_LEFT: f32 = 1065.0;
const ROW_RIGHT: f32 = 1395.0;
const ROW_TOP: f32 = 760.0;
const ROW_HEIGHT: f32 = 64.0;
const ROW_STEP: f32 = 68.0;
const ROWS_SHOWN: usize = 9;
const ICON: [u32; 2] = [276, 162];
const ATLAS_COLUMNS: u32 = 7;
const ATLAS_ROWS: u32 = 12;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    None,
    /// Back to the main menu without a change.
    Close,
    /// Back to the main menu with this `active_mods` list (the file's order).
    Confirm(Vec<(String, String)>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    None,
    Help,
    Leave,
    Details(usize),
}

/// The small markups the cards and rows are drawn with.
struct Pieces {
    left: Markup,
    right: Markup,
    center: Markup,
    name: Markup,
    status: Markup,
    dim: Markup,
    plain: Markup,
    big: Markup,
    stretch: Vec<Markup>,
    info: Markup,
    list_box: Markup,
}

const IMAGES: [&str; 8] = [
    "/material/ui/mod_manager/star_1_n.mat",
    "/material/ui/mod_manager/star_2_n.mat",
    "/material/ui/button/mod_manager_installed.mat",
    "/material/ui/button/mod_manager_mod_activated.mat",
    "/material/ui/button/mod_manager_incompatible.mat",
    "/material/ui/button/info.mat",
    "/material/ui/mod_manager/mod_icon_placeholder.mat",
    "/material/ui/button/checkbox_2.mat",
];
const STAR_OFF: usize = 0;
const STAR_ON: usize = 1;
const INSTALLED: usize = 2;
const ACTIVE: usize = 3;
const MISSING: usize = 4;
const INFO: usize = 5;
const PLACEHOLDER: usize = 6;
const CHECKED: usize = 7;

/// One mod of the list: a package of the folder, or an active one whose file is gone.
struct Entry {
    package: ModPackage,
    missing: bool,
    favorite: bool,
    /// Its icon's cell in the icon atlas.
    icon: Option<u32>,
}

pub struct ModManager {
    pub screen: Screen,
    help: Screen,
    leave: Screen,
    details: Screen,
    /// Labels of the details window with their places.
    detail_labels: Vec<([f32; 4], String)>,
    /// The open mod's description, wrapped.
    description: Vec<String>,
    pieces: Pieces,
    icons: Option<AtlasId>,
    entries: Vec<Entry>,
    /// Indices into `entries`, the top of the Active Mods list first (the highest priority).
    active: Vec<usize>,
    before: Vec<usize>,
    selected: Option<usize>,
    dialog: Dialog,
    search: String,
    category: Option<String>,
    categories: Vec<String>,
    category_open: bool,
    favorites_only: bool,
    workshop_only: bool,
    scroll: usize,
    /// Filtered entries, kept so a frame does not allocate.
    shown: Vec<usize>,
    labels: Vec<[String; 2]>,
    profile_line: [String; 2],
    category_label: String,
    sort_label: String,
    search_hint: String,
    status_active: String,
}

impl ModManager {
    /// `mod_dir` is the home's `mod/` folder; `active` the profile's `active_mods`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(vfs: &Vfs, assets: &mut Assets, locale: &Locale, templates: &Templates, o: &mut Overlay, r: &mut Renderer, mod_dir: Option<&Path>, active: &[(String, String)], profile: &str, first: bool) -> anyhow::Result<ModManager> {
        let mut screen = Screen::load(vfs, "/ui/mod_manager.sii", assets, locale, templates, o, r)?;
        let help = Screen::load(vfs, "/ui/mod_manager_help.sii", assets, locale, templates, o, r)?;
        screen.show(WORKSHOP_DOWNLOAD, false);
        screen.show(PROFILE_HEADER, false);
        screen.add_button(vfs, assets, locale, templates, o, r, SORT, "btn.listbox", "", [101.0, 391.0, 796.0, 766.0], 50);

        let mut details = Screen::load(vfs, "/ui/mod_details.sii", assets, locale, templates, o, r)?;
        // The values and labels carry markup in their `value`, which the loader would print: drawn here instead.
        let detail_labels = [(825, "status"), (823, "category"), (826, "package_name"), (824, "author"), (822, "version")]
            .iter()
            .filter_map(|&(id, key)| details.items.iter().find(|i| i.id == id).map(|i| (i.coords, format!("{}:", locale.get(key).unwrap_or(key)))))
            .collect();
        details.hide_ids(&[810, 811, 812, 813, 814, 815, 816, 817, 818, 820, 821, 822, 823, 824, 825, 826, 6000]);

        let mut leave = Screen { items: Vec::new() };
        leave.add_text(vfs, assets, locale, o, r, 0, "txt.window.bcg_rect4", &["@@clr_bg_main@@"], [470.0, 970.0, 540.0, 360.0], 0);
        leave.add_text(vfs, assets, locale, o, r, 0, "txt.normal.center", &["@@mm_confirm_leave@@"], [490.0, 950.0, 510.0, 430.0], 10);
        leave.add_button(vfs, assets, locale, templates, o, r, LEAVE_YES, "btn.normal", "@@yes@@", [520.0, 712.0, 410.0, 380.0], 20);
        leave.add_button(vfs, assets, locale, templates, o, r, LEAVE_NO, "btn.normal", "@@no@@", [728.0, 920.0, 410.0, 380.0], 20);

        let mut c = |m: String| assets.compile(vfs, o, r, &m);
        let text = |align: &str, font: &str, color: &str| format!("<align hstyle={align} vstyle=center><font face=/font/{font}.font><color value={color}>%0");
        let button = |n: &str| templates.buttons.get(n).map(|b| b.n.clone()).unwrap_or_default();
        let pieces = Pieces {
            left: c(text("left", "small", "@@clr_txt@@")),
            right: c(text("right", "small", "@@clr_txt@@")),
            center: c(text("center", "normal", "@@clr_txt@@")),
            name: c(text("left", "small", "@@clr_sel@@")),
            status: c(text("left", "small", "%1")),
            dim: c(text("left", "normal", "@@clr_txt_d@@")),
            plain: c(text("left", "normal", "%1")),
            big: c(text("left", "big", "@@clr_sel@@")),
            stretch: IMAGES.iter().map(|p| c(format!("<img src={p} xscale=stretch yscale=stretch>"))).collect(),
            info: c(button("btn.generic")),
            list_box: c(button("btn.list.item")),
        };

        let found = mod_dir.map(modpack::scan).unwrap_or_default();
        // Stock's "Installation time" is when the game first saw the file, which we do not record: mods seen
        // together come out by name there, and so does the scan.
        let mut entries: Vec<Entry> = found.into_iter().map(|package| Entry { package, missing: false, favorite: false, icon: None }).collect();
        let mut list = Vec::new();
        // The file lists the lowest priority first, the screen the highest first.
        for (id, name) in active.iter().rev() {
            let at = entries.iter().position(|e| &e.package.id == id).unwrap_or_else(|| {
                entries.push(Entry { package: ModPackage { id: id.clone(), name: name.clone(), ..Default::default() }, missing: true, favorite: false, icon: None });
                entries.len() - 1
            });
            list.push(at);
        }

        let icons = icon_atlas(o, r, &mut entries);
        let mut categories: Vec<String> = entries.iter().flat_map(|e| e.package.categories.iter().cloned()).collect();
        categories.sort();
        categories.dedup();
        let labels = entries.iter().map(|e| [category_name(locale, e.package.categories.first()), e.package.author.clone()]).collect();
        let word = |k: &str, or: &str| locale.get(k).unwrap_or(or).to_string();
        let mut m = ModManager {
            screen,
            help,
            leave,
            details,
            detail_labels,
            description: Vec::new(),
            pieces,
            icons,
            before: list.clone(),
            active: list,
            entries,
            selected: None,
            dialog: if first { Dialog::Help } else { Dialog::None },
            search: String::new(),
            category: None,
            categories,
            category_open: false,
            favorites_only: false,
            workshop_only: false,
            scroll: 0,
            shown: Vec::new(),
            labels,
            profile_line: [profile.to_string(), String::new()],
            category_label: word("mod_category_any", "Any"),
            sort_label: word("install_time", "Installation time"),
            search_hint: format!("{}..", word("search", "Search")),
            status_active: word("mod_activated", "Active"),
        };
        m.screen.set_label(SORT, &m.sort_label);
        m.screen.set_label(CATEGORY, &m.category_label);
        m.screen.add_button(vfs, assets, locale, templates, o, r, CATEGORY, "btn.listbox", &m.category_label, [520.0, 810.0, 796.0, 766.0], 50);
        m.sync();
        Ok(m)
    }

    /// Filters the list and sets which buttons answer, after any change.
    fn sync(&mut self) {
        let needle = self.search.to_lowercase();
        let category = self.category.as_deref();
        self.shown.clear();
        for (i, e) in self.entries.iter().enumerate() {
            if !self.workshop_only && !e.missing && (!self.favorites_only || e.favorite) && category.is_none_or(|c| e.package.categories.iter().any(|x| x == c)) && e.package.name.to_lowercase().contains(&needle) {
                self.shown.push(i);
            }
        }
        self.scroll = self.scroll.min(self.shown.len().saturating_sub(1) / 3);
        let at = self.selected.and_then(|s| self.active.iter().position(|&a| a == s));
        let last = self.active.len().saturating_sub(1);
        let inactive = |i: &usize| !self.active.contains(i);
        let enabled = [
            (ACTIVATE, self.selected.is_some() && at.is_none()),
            (DEACTIVATE, at.is_some()),
            (ACTIVATE_ALL, self.shown.iter().any(inactive)),
            (DEACTIVATE_ALL, !self.active.is_empty()),
            (UP, at.is_some_and(|a| a > 0)),
            (TOP, at.is_some_and(|a| a > 0)),
            (DOWN, at.is_some_and(|a| a < last)),
            (BOTTOM, at.is_some_and(|a| a < last)),
            (CONFIRM, self.active != self.before),
        ];
        for (id, on) in enabled {
            if let Some(i) = self.screen.item_mut(id) {
                i.enabled = on;
            }
        }
        self.screen.show(NO_MODS, self.shown.is_empty());
        self.screen.show(NO_ACTIVE, self.active.is_empty());
    }

    fn card(&self, slot: usize) -> [f32; 4] {
        let top = CARD_TOP - (slot / 3) as f32 * CARD_STEP;
        let left = CARD_X[slot % 3];
        [left, left + CARD_SIZE[0], top, top - CARD_SIZE[1]]
    }

    fn row(slot: usize) -> [f32; 4] {
        let top = ROW_TOP - slot as f32 * ROW_STEP;
        [ROW_LEFT, ROW_RIGHT, top, top - ROW_HEIGHT]
    }

    /// The button, card or row under a design point.
    pub fn hit(&self, p: [f32; 2]) -> Option<i32> {
        match self.dialog {
            Dialog::Help => return self.help.hit(p),
            Dialog::Leave => return self.leave.hit(p),
            Dialog::Details(_) => return self.details.hit(p),
            Dialog::None => {}
        }
        if self.category_open {
            return (0..=self.categories.len()).find(|&i| inside(category_row(i), p)).map(|i| CATEGORY_ROW + i as i32);
        }
        if let Some(id) = self.screen.hit(p) {
            return Some(id);
        }
        for (slot, &i) in self.shown.iter().skip(self.scroll * 3).take(CARDS_SHOWN).enumerate() {
            let c = self.card(slot);
            if inside([c[0] + 10.0, c[0] + 40.0, c[2] - 10.0, c[2] - 40.0], p) {
                return Some(STAR + i as i32);
            }
            if inside([c[0] + 47.0, c[0] + 77.0, c[2] - 10.0, c[2] - 40.0], p) {
                return Some(INFO_BUTTON + i as i32);
            }
            if inside(c, p) {
                return Some(CARD + i as i32);
            }
        }
        self.active.iter().take(ROWS_SHOWN).enumerate().find(|(slot, _)| inside(Self::row(*slot), p)).map(|(_, &i)| ROW + i as i32)
    }

    /// The middle of what `id` names, for the scripted pictures.
    pub fn center(&self, id: i32) -> Option<[f32; 2]> {
        let of = |c: [f32; 4]| [(c[0] + c[1]) * 0.5, (c[2] + c[3]) * 0.5];
        let screen = match self.dialog {
            Dialog::Help => &self.help,
            Dialog::Leave => &self.leave,
            Dialog::Details(_) => &self.details,
            Dialog::None => &self.screen,
        };
        if let Some(i) = screen.items.iter().find(|i| i.id == id && id != 0) {
            return Some(of(i.coords));
        }
        let slot = |i: usize| self.shown.iter().skip(self.scroll * 3).position(|&e| e == i);
        match id {
            CATEGORY_ROW..CARD => Some(of(category_row((id - CATEGORY_ROW) as usize))),
            CARD..STAR => slot((id - CARD) as usize).map(|s| of(self.card(s))),
            STAR..INFO_BUTTON => slot((id - STAR) as usize).map(|s| [self.card(s)[0] + 25.0, self.card(s)[2] - 25.0]),
            INFO_BUTTON..ROW => slot((id - INFO_BUTTON) as usize).map(|s| [self.card(s)[0] + 62.0, self.card(s)[2] - 25.0]),
            _ => self.active.iter().position(|&e| e == (id - ROW) as usize).map(|s| of(Self::row(s))),
        }
    }

    pub fn act(&mut self, id: i32) -> Event {
        match self.dialog {
            Dialog::Help => {
                if id == HELP_OK || id == HELP_CLOSE {
                    self.dialog = Dialog::None;
                }
                return Event::None;
            }
            Dialog::Leave => {
                self.dialog = Dialog::None;
                return if id == LEAVE_YES { Event::Close } else { Event::None };
            }
            Dialog::Details(_) => {
                if id == DETAILS_CLOSE {
                    self.dialog = Dialog::None;
                }
                return Event::None;
            }
            Dialog::None => {}
        }
        let at = self.selected.and_then(|s| self.active.iter().position(|&a| a == s));
        match id {
            CATEGORY => self.category_open = !self.category_open,
            CATEGORY_ROW..CARD => {
                let n = (id - CATEGORY_ROW) as usize;
                self.category = n.checked_sub(1).and_then(|n| self.categories.get(n).cloned());
                self.category_open = false;
                self.scroll = 0;
            }
            CARD..STAR => self.selected = Some((id - CARD) as usize),
            INFO_BUTTON..ROW => self.open_details((id - INFO_BUTTON) as usize),
            STAR..INFO_BUTTON => {
                if let Some(e) = self.entries.get_mut((id - STAR) as usize) {
                    e.favorite = !e.favorite;
                }
            }
            ROW.. => self.selected = Some((id - ROW) as usize),
            ACTIVATE => {
                if let Some(s) = self.selected.filter(|s| !self.active.contains(s)) {
                    self.active.insert(0, s);
                }
            }
            DEACTIVATE => {
                if let Some(a) = at {
                    self.active.remove(a);
                }
            }
            ACTIVATE_ALL => {
                for &i in &self.shown {
                    if !self.active.contains(&i) {
                        self.active.insert(0, i);
                    }
                }
            }
            DEACTIVATE_ALL => self.active.clear(),
            UP => {
                if let Some(a) = at.filter(|&a| a > 0) {
                    self.active.swap(a, a - 1);
                }
            }
            DOWN => {
                if let Some(a) = at.filter(|&a| a + 1 < self.active.len()) {
                    self.active.swap(a, a + 1);
                }
            }
            TOP => {
                if let Some(a) = at {
                    let m = self.active.remove(a);
                    self.active.insert(0, m);
                }
            }
            BOTTOM => {
                if let Some(a) = at {
                    let m = self.active.remove(a);
                    self.active.push(m);
                }
            }
            FAVORITES_ONLY => self.favorites_only = !self.favorites_only,
            WORKSHOP_ONLY => self.workshop_only = !self.workshop_only,
            HELP => self.dialog = Dialog::Help,
            CLOSE => self.dialog = Dialog::Leave,
            CONFIRM => return Event::Confirm(self.chosen()),
            _ => {}
        }
        self.sync();
        Event::None
    }

    fn open_details(&mut self, i: usize) {
        let Some(e) = self.entries.get(i) else { return };
        let text = Package::open(&e.package.path).ok().and_then(|p| p.read(&e.package.description_file).ok()).unwrap_or_default();
        self.description = wrap(&String::from_utf8_lossy(&text), 92, 28);
        self.dialog = Dialog::Details(i);
    }

    /// The `active_mods` list in the file's order.
    fn chosen(&self) -> Vec<(String, String)> {
        self.active.iter().rev().map(|&i| (self.entries[i].package.id.clone(), self.entries[i].package.name.clone())).collect()
    }

    /// Escape: closes what is open, else asks about leaving.
    pub fn escape(&mut self) {
        if self.category_open {
            self.category_open = false;
        } else {
            self.dialog = match self.dialog {
                Dialog::None => Dialog::Leave,
                _ => Dialog::None,
            };
        }
    }

    pub fn type_text(&mut self, t: &str) {
        if self.dialog == Dialog::None {
            self.search.extend(t.chars().filter(|c| !c.is_control()).take(64usize.saturating_sub(self.search.len())));
            self.sync();
        }
    }

    pub fn backspace(&mut self) {
        self.search.pop();
        self.sync();
    }

    /// Mouse wheel over the cards: whole rows.
    pub fn wheel(&mut self, rows: i32) {
        self.scroll = (self.scroll as i32 + rows).max(0) as usize;
        self.sync();
    }

    pub fn draw(&self, o: &mut Overlay, assets: &Assets, fit: Fit, selected: Option<i32>, pressed: Option<i32>) {
        let behind = |id: Option<i32>| if self.dialog == Dialog::None { id } else { None };
        self.screen.draw(o, assets, fit, behind(selected), behind(pressed));
        let p = &self.pieces;
        let text = |o: &mut Overlay, m: &Markup, args: &[&str], c: [f32; 4]| assets.draw(o, m, args, fit.rect(c), fit.u, 1.0);
        let image = |o: &mut Overlay, n: usize, c: [f32; 4]| assets.draw(o, &p.stretch[n], &[], fit.rect(c), fit.u, 1.0);
        let fill = |o: &mut Overlay, c: [f32; 4], color: [u8; 4]| {
            let [x, y, w, h] = fit.rect(c);
            o.rect(x, y, w, h, color);
        };
        let gray = |v: u8| [v, v, v, 255];

        // The search box (an input line, which the screen loader does not draw) and the checked boxes.
        fill(o, [101.0, 391.0, 840.0, 810.0], gray(110));
        fill(o, [103.0, 389.0, 838.0, 812.0], gray(56));
        let typed = if self.search.is_empty() { &self.search_hint } else { &self.search };
        text(o, &p.left, &[typed], [111.0, 385.0, 840.0, 810.0]);
        for (on, id) in [(self.favorites_only, FAVORITES_ONLY), (self.workshop_only, WORKSHOP_ONLY)] {
            if on && let Some(i) = self.screen.items.iter().find(|i| i.id == id) {
                image(o, CHECKED, i.coords);
            }
        }

        // The profile header.
        fill(o, [1065.0, 1395.0, 873.0, 819.0], gray(56));
        fill(o, [1075.0, 1107.0, 862.0, 830.0], gray(110));
        text(o, &p.name, &[&self.profile_line[0]], [1119.0, 1390.0, 873.0, 819.0]);

        for (slot, &i) in self.shown.iter().skip(self.scroll * 3).take(CARDS_SHOWN).enumerate() {
            let (e, c) = (&self.entries[i], self.card(slot));
            let [left, right, top, bottom] = c;
            let on = self.active.contains(&i);
            let lit = [CARD, STAR, INFO_BUTTON].iter().any(|&base| selected == Some(base + i as i32));
            fill(o, c, gray(if self.selected == Some(i) { 102 } else if lit { 82 } else { 56 }));
            image(o, if e.favorite { STAR_ON } else { STAR_OFF }, [left + 10.0, left + 40.0, top - 10.0, top - 40.0]);
            text(o, &p.info, &["", ""], [left + 47.0, left + 77.0, top - 10.0, top - 40.0]);
            image(o, INFO, [left + 47.0, left + 77.0, top - 10.0, top - 40.0]);
            text(o, &p.right, &[&self.labels[i][0]], [left, right - 20.0, top - 14.0, top - 40.0]);
            let picture = [left + 10.0, left + 286.0, top - 45.0, top - 207.0];
            match (self.icons, e.icon) {
                (Some(atlas), Some(cell)) => {
                    let [x, y, w, h] = fit.rect(picture);
                    o.image(atlas, x, y, w, h, cell_uv(cell), [255; 4]);
                }
                _ => {
                    fill(o, picture, gray(74));
                    image(o, PLACEHOLDER, picture);
                }
            }
            image(o, if e.missing { MISSING } else if on { ACTIVE } else { INSTALLED }, [left + 10.0, left + 42.0, bottom + 42.0, bottom + 10.0]);
            text(o, &p.name, &[&e.package.name], [left + 50.0, right - 10.0, bottom + 42.0, bottom + 24.0]);
            if on {
                text(o, &p.status, &[&self.status_active, "@@clr_green@@"], [left + 50.0, right - 90.0, bottom + 26.0, bottom + 8.0]);
            }
            text(o, &p.right, &[&self.labels[i][1]], [left + 50.0, right - 11.0, bottom + 26.0, bottom + 8.0]);
        }

        for (slot, &i) in self.active.iter().take(ROWS_SHOWN).enumerate() {
            let (e, c) = (&self.entries[i], Self::row(slot));
            let [left, _, top, _] = c;
            fill(o, c, gray(if self.selected == Some(i) { 102 } else if selected == Some(ROW + i as i32) { 82 } else { 56 }));
            let picture = [left + 9.0, left + 84.0, top - 11.0, top - 55.0];
            match (self.icons, e.icon) {
                (Some(atlas), Some(cell)) => {
                    let [x, y, w, h] = fit.rect(picture);
                    o.image(atlas, x, y, w, h, cell_uv(cell), [255; 4]);
                }
                _ => image(o, if e.missing { MISSING } else { PLACEHOLDER }, picture),
            }
            text(o, &p.left, &[&e.package.name], [left + 90.0, left + 320.0, top, top - ROW_HEIGHT]);
        }

        if self.category_open {
            for n in 0..=self.categories.len() {
                let name = n.checked_sub(1).map_or(self.category_label.as_str(), |n| self.categories[n].as_str());
                let row = category_row(n);
                fill(o, row, gray(if selected == Some(CATEGORY_ROW + n as i32) { 102 } else { 70 }));
                text(o, &p.list_box, &["", ""], row);
                text(o, &p.center, &[name], row);
            }
        }

        if self.dialog != Dialog::None {
            if self.dialog == Dialog::Leave {
                o.rect(0.0, 0.0, fit.ox * 2.0 + super::DESIGN_WIDTH * fit.u, fit.oy * 2.0 + DESIGN_HEIGHT * fit.u, [0, 0, 0, 170]);
            }
            let screen = match self.dialog {
                Dialog::Help => &self.help,
                Dialog::Details(_) => &self.details,
                _ => &self.leave,
            };
            screen.draw(o, assets, fit, selected, pressed);
        }
        if let Dialog::Details(i) = self.dialog {
            let e = &self.entries[i];
            if let (Some(atlas), Some(cell)) = (self.icons, e.icon) {
                let [x, y, w, h] = fit.rect([376.0, 652.0, 801.0, 639.0]);
                o.image(atlas, x, y, w, h, cell_uv(cell), [255; 4]);
            } else {
                image(o, PLACEHOLDER, [376.0, 652.0, 801.0, 639.0]);
            }
            text(o, &p.big, &[&e.package.name], [667.0, 1065.0, 801.0, 773.0]);
            for (place, label) in &self.detail_labels {
                text(o, &p.dim, &[label], *place);
            }
            let status = if self.active.contains(&i) { (self.status_active.as_str(), "@@clr_green@@") } else { ("", "@@clr_txt@@") };
            let values = [(743.0, status.0, status.1), (723.0, self.labels[i][0].as_str(), "@@clr_white@@"), (704.0, e.package.id.as_str(), "@@clr_white@@"), (684.0, e.package.author.as_str(), "@@clr_white@@"), (664.0, e.package.version.as_str(), "@@clr_white@@")];
            for (top, value, color) in values {
                text(o, &p.plain, &[value, color], [792.0, 1065.0, top, top - 26.0]);
            }
            for (n, line) in self.description.iter().enumerate() {
                let top = 584.0 - n as f32 * 17.0;
                text(o, &p.plain, &[line, "@@clr_txt@@"], [383.0, 1038.0, top, top - 18.0]);
            }
        }
    }
}

/// `text` as at most `rows` lines of at most `width` characters, broken between words.
fn wrap(text: &str, width: usize, rows: usize) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.lines().take(rows) {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.extend(word.chars().take(width));
        }
        out.push(line);
    }
    out.truncate(rows);
    out
}

fn inside(c: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= c[0] && p[0] <= c[1] && p[1] <= c[2] && p[1] >= c[3]
}

fn category_row(n: usize) -> [f32; 4] {
    let top = 766.0 - n as f32 * 30.0;
    [520.0, 810.0, top, top - 30.0]
}

fn category_name(locale: &Locale, id: Option<&String>) -> String {
    let Some(id) = id else { return String::new() };
    locale.get(&format!("mod_category_{id}")).map_or_else(|| id.clone(), str::to_string)
}

fn cell_uv(cell: u32) -> [f32; 4] {
    let (x, y) = ((cell % ATLAS_COLUMNS) as f32, (cell / ATLAS_COLUMNS) as f32);
    let (w, h) = (1.0 / ATLAS_COLUMNS as f32, 1.0 / ATLAS_ROWS as f32);
    // Half a texel in, so a neighbor's edge does not bleed.
    let (du, dv) = (0.5 / (ICON[0] * ATLAS_COLUMNS) as f32, 0.5 / (ICON[1] * ATLAS_ROWS) as f32);
    [x * w + du, y * h + dv, (x + 1.0) * w - du, (y + 1.0) * h - dv]
}

/// All the icons in one picture: the overlay holds few atlases.
fn icon_atlas(o: &mut Overlay, r: &mut Renderer, entries: &mut [Entry]) -> Option<AtlasId> {
    let (w, h) = (ICON[0] * ATLAS_COLUMNS, ICON[1] * ATLAS_ROWS);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut next = 0;
    for e in entries.iter_mut() {
        if next == ATLAS_COLUMNS * ATLAS_ROWS {
            break;
        }
        if e.missing || e.package.icon.is_empty() {
            continue;
        }
        let Some((pixels, iw, ih)) = Package::open(&e.package.path).ok().and_then(|p| p.read(&e.package.icon).ok()).and_then(|b| decode(&b)) else { continue };
        let (cx, cy) = (next % ATLAS_COLUMNS * ICON[0], next / ATLAS_COLUMNS * ICON[1]);
        for y in 0..ICON[1] {
            for x in 0..ICON[0] {
                let from = (((y * ih / ICON[1]) * iw + x * iw / ICON[0]) * 4) as usize;
                let to = (((cy + y) * w + cx + x) * 4) as usize;
                rgba[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
            }
        }
        e.icon = Some(next);
        next += 1;
    }
    if next == 0 {
        return None;
    }
    o.add_atlas(r, &rgba, w, h).ok()
}

/// A mod's icon (JPEG or PNG) as RGBA, with its size.
fn decode(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    const LIMIT: u32 = 4096;
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().ok()?;
        let (w, h) = (reader.info().width, reader.info().height);
        if w == 0 || h == 0 || w > LIMIT || h > LIMIT {
            return None;
        }
        let mut out = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut out).ok()?;
        out.truncate(info.buffer_size());
        if info.color_type == png::ColorType::GrayscaleAlpha {
            out = out.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect();
        }
        return (out.len() == (w * h * 4) as usize).then_some((out, w, h));
    }
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().set_max_width(LIMIT as usize).set_max_height(LIMIT as usize).jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let out = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    (w > 0 && h > 0 && out.len() == w * h * 4).then_some((out, w as u32, h as u32))
}
