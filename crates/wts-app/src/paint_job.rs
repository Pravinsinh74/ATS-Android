//! The mask half of a paint job (`accessory_paint_job_data`): the sheet and the colours that make stripes
//! and liveries. Behaviour spec: `paint-and-lift-axle.md` sections 1 and 2 (clean-room, no addresses).
//! The shader side is `draw.frag` (colormask and airbrush, `MAT_PAINTMASK`). Fields are from the SCS modding
//! wiki's `accessory_paint_job_data` page and the install's own files.

use glam::Vec3;
use wts_formats::sii::Unit;

use super::truck_model::triple;

/// What a paint job adds to its flat `base_color`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaintMask {
    /// The mask sheet, a `.tobj` path in the game's file system.
    pub sheet: String,
    /// `mask_r_color`, `mask_g_color`, `mask_b_color` (white where the file has none).
    pub colors: [Vec3; 3],
    /// `airbrush: true`: the sheet's rgb is the colour and its alpha the weight (colormask otherwise).
    pub airbrush: bool,
    /// `alternate_uvset: true`: the sheet is on the second UV set.
    pub alt_uv: bool,
    /// `flipflake: true`: the flake and flip flavors, not drawn from the mask (flip colour and strength are applied; the flake highlight stays off until the flake light is known).
    pub flipflake: bool,
}

impl PaintMask {
    /// The mask of a paint job unit, `None` for a flat paint job.
    pub(crate) fn read(u: &Unit) -> Option<PaintMask> {
        let sheet = u.get("paint_job_mask")?.trim().trim_matches('"').to_string();
        if sheet.is_empty() {
            return None;
        }
        let flag = |k: &str| u.get(k).is_some_and(|v| v.trim() == "true");
        let color = |k: &str| u.get(k).and_then(triple).unwrap_or(Vec3::ONE);
        Some(PaintMask { sheet, colors: [color("mask_r_color"), color("mask_g_color"), color("mask_b_color")], airbrush: flag("airbrush"), alt_uv: flag("alternate_uvset"), flipflake: flag("flipflake") })
    }

    /// A short text for the material key and the run notes.
    pub(crate) fn tag(&self) -> String {
        format!("{} {:?} {}{}", self.sheet, self.colors, if self.airbrush { "airbrush" } else { "colormask" }, if self.alt_uv { " uv2" } else { "" })
    }
}

/// The flip fields a flipflake paint job gives in place of the material's (spec 8.1: "a paint-job unit replaces
/// these values by its own fields"). `None` keeps the material's value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FlipFields {
    pub color: Option<Vec3>,
    pub strength: Option<f32>,
}

impl FlipFields {
    pub(crate) fn read(u: &Unit) -> FlipFields {
        FlipFields { color: u.get("flip_color").and_then(triple), strength: u.get("flip_strength").and_then(|v| v.trim().parse().ok()) }
    }
}
