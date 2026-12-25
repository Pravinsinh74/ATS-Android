//! Windshield rain droplets rendered on cab glass (`ots play --weather rain`).
//!
//! Draws preallocated alpha-blended quads inside the camera pass after
//! opaque/blended scene geometry so interior wipers and A-pillars naturally
//! occlude them via the depth buffer.

use bytemuck::{Pod, Zeroable};

/// Maximum windshield droplets active in one frame.
pub const MAX_GLASS_DROPS: usize = 1024;

/// One windshield raindrop instance in `GlassDrops` (`binding = 13`, `std430`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlassDrop {
    /// `xyz`: center relative to camera; `w`: half-width in metres.
    pub pos_radius: [f32; 4],
    /// `xyz`: unit tangent along pane right; `w`: height/width stretch (`>= 1.0`).
    pub right_stretch: [f32; 4],
    /// `xyz`: unit tangent along pane up; `w`: opacity `0..1`.
    pub up_alpha: [f32; 4],
    /// `[tile_0_15, tex_slot, distortion.to_bits(), 0]`.
    pub meta: [u32; 4],
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn glass_drop_matches_std430() {
        assert_eq!(size_of::<GlassDrop>(), 64);
    }
}
