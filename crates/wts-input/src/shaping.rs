//! Axis shaping: plain functions from a raw axis value to the value the
//! truck reads. Bipolar axes (steering) are -1 to 1, pedals 0 to 1.
//!
//! The order the mapper applies them in, for a steering wheel:
//! [`centered`] (if the binding asks) -> [`invert`] -> [`rotation`] ->
//! [`dead_zone`] -> [`non_linearity`] -> [`sensitivity`]; for a pedal:
//! [`calibrate`] -> [`invert_pedal`] -> [`dead_zone`].
//!
//! `docs/input.md` lists which stock option each one stands for and which
//! curves still have to be measured against the stock game.

/// Dead zone around zero, rescaled so the output still reaches full travel:
/// 0 inside `dz`, then linear from 0 at `dz` to 1 at 1. Odd in `v`, so it
/// serves steering and pedals alike. `dz` is a fraction of travel (0 to 0.9).
///
/// This is the `normalize(abs(x), dz)` shape of the stock steering mix (the
/// SCS wiki's `normalize(x, lo)`: the position of x in lo..1).
pub fn dead_zone(v: f32, dz: f32) -> f32 {
    let dz = dz.clamp(0.0, 0.9);
    let m = (v.abs() - dz).max(0.0) / (1.0 - dz);
    m.min(1.0).copysign(v)
}

/// Sensitivity: a plain gain, clamped to full travel. 1 changes nothing,
/// 2 reaches full lock at half travel, 0.5 never passes half lock.
pub fn sensitivity(v: f32, gain: f32) -> f32 {
    (v * gain.max(0.0)).clamp(-1.0, 1.0)
}

/// Non-linearity: `sign(v) * |v|^(1 + n / 2)`. 0 is linear; larger values
/// flatten the centre and keep full travel at 1. This is the exponent form
/// of the stock steering mix as players quote it from their own
/// `controls.sii` (`pow(normalize(...), 1.0 + c_steer_func * 0.5)`).
pub fn non_linearity(v: f32, n: f32) -> f32 {
    let n = n.max(0.0);
    if n == 0.0 {
        return v.clamp(-1.0, 1.0);
    }
    v.abs().min(1.0).powf(1.0 + 0.5 * n).copysign(v)
}

/// Inverts a bipolar axis (left becomes right).
pub fn invert(v: f32, on: bool) -> f32 {
    if on { -v } else { v }
}

/// Inverts a pedal (released becomes pressed).
pub fn invert_pedal(v: f32, on: bool) -> f32 {
    if on { 1.0 - v } else { v }
}

/// Maps an axis that reports 0 to 1 onto -1 to 1 (0.5 is the centre).
pub fn centered(v: f32) -> f32 {
    (v * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// Pedal range calibration: `released` and `pressed` are the raw values at
/// the two ends of travel; the result is 0 at `released`, 1 at `pressed`,
/// clamped. `released > pressed` handles a pedal that reports backwards.
/// Equal ends give 0 (no travel to measure).
pub fn calibrate(raw: f32, released: f32, pressed: f32) -> f32 {
    let span = pressed - released;
    if span.abs() < 1e-6 {
        return 0.0;
    }
    ((raw - released) / span).clamp(0.0, 1.0)
}

/// Rotation range. The device reports -1 to 1 over `device_deg` degrees lock
/// to lock; the player wants full lock at `wanted_deg` lock to lock. A
/// 900-degree wheel with 540 wanted reaches full lock at 60 % of its travel.
/// Zero or negative on either side leaves the value alone.
pub fn rotation(v: f32, device_deg: f32, wanted_deg: f32) -> f32 {
    if device_deg <= 0.0 || wanted_deg <= 0.0 {
        return v.clamp(-1.0, 1.0);
    }
    (v * device_deg / wanted_deg).clamp(-1.0, 1.0)
}

/// Combined pedals: one bipolar axis carries both, throttle above the centre
/// and brake below. Returns `(throttle, brake)`.
pub fn split_combined(v: f32) -> (f32, f32) {
    (v.clamp(0.0, 1.0), (-v).clamp(0.0, 1.0))
}

/// The steering chain after rotation: dead zone, non-linearity, sensitivity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisShape {
    pub dead_zone: f32,
    pub non_linearity: f32,
    pub sensitivity: f32,
}

impl Default for AxisShape {
    fn default() -> Self {
        AxisShape { dead_zone: 0.0, non_linearity: 0.0, sensitivity: 1.0 }
    }
}

impl AxisShape {
    pub fn apply(&self, v: f32) -> f32 {
        sensitivity(non_linearity(dead_zone(v, self.dead_zone), self.non_linearity), self.sensitivity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn dead_zone_is_flat_then_reaches_full() {
        assert_eq!(dead_zone(0.05, 0.1), 0.0);
        assert_eq!(dead_zone(-0.1, 0.1), 0.0);
        assert!(near(dead_zone(0.55, 0.1), 0.5));
        assert!(near(dead_zone(-0.55, 0.1), -0.5));
        assert!(near(dead_zone(1.0, 0.1), 1.0));
        assert!(near(dead_zone(1.7, 0.1), 1.0));
        assert!(near(dead_zone(0.3, 0.0), 0.3));
        // A dead zone of 1 or more is held at 0.9: no division by zero.
        assert!(dead_zone(1.0, 5.0).is_finite());
    }

    #[test]
    fn dead_zone_never_goes_backwards() {
        let mut last = -1.0f32;
        for i in -100..=100 {
            let out = dead_zone(i as f32 / 100.0, 0.2);
            assert!(out >= last);
            last = out;
        }
    }

    #[test]
    fn sensitivity_is_a_clamped_gain() {
        assert!(near(sensitivity(0.25, 2.0), 0.5));
        assert!(near(sensitivity(0.75, 2.0), 1.0));
        assert!(near(sensitivity(-1.0, 0.5), -0.5));
        assert_eq!(sensitivity(0.5, -3.0), 0.0);
    }

    #[test]
    fn non_linearity_keeps_the_ends_and_flattens_the_centre() {
        assert!(near(non_linearity(0.5, 0.0), 0.5));
        assert!(near(non_linearity(1.0, 1.0), 1.0));
        assert!(near(non_linearity(-1.0, 1.0), -1.0));
        assert_eq!(non_linearity(0.0, 1.0), 0.0);
        // Exponent 1 + n/2: n = 2 squares the input.
        assert!(near(non_linearity(0.5, 2.0), 0.25));
        assert!(near(non_linearity(-0.5, 2.0), -0.25));
        assert!(non_linearity(0.3, 1.0) < 0.3);
        // A negative setting is treated as linear.
        assert!(near(non_linearity(0.3, -1.0), 0.3));
    }

    #[test]
    fn inverting() {
        assert_eq!(invert(0.4, true), -0.4);
        assert_eq!(invert(0.4, false), 0.4);
        assert!(near(invert_pedal(0.25, true), 0.75));
        assert_eq!(invert_pedal(0.25, false), 0.25);
        assert!(near(centered(0.5), 0.0));
        assert!(near(centered(0.0), -1.0));
        assert!(near(centered(1.0), 1.0));
    }

    #[test]
    fn calibration_maps_the_measured_ends() {
        assert!(near(calibrate(0.2, 0.2, 0.8), 0.0));
        assert!(near(calibrate(0.8, 0.2, 0.8), 1.0));
        assert!(near(calibrate(0.5, 0.2, 0.8), 0.5));
        assert_eq!(calibrate(0.1, 0.2, 0.8), 0.0);
        assert_eq!(calibrate(0.95, 0.2, 0.8), 1.0);
        // A pedal that rests at 1 and reads 0 when pressed.
        assert!(near(calibrate(1.0, 1.0, 0.0), 0.0));
        assert!(near(calibrate(0.25, 1.0, 0.0), 0.75));
        assert_eq!(calibrate(0.5, 0.3, 0.3), 0.0);
    }

    #[test]
    fn rotation_scales_to_the_wanted_range() {
        assert!(near(rotation(0.6, 900.0, 540.0), 1.0));
        assert!(near(rotation(0.3, 900.0, 540.0), 0.5));
        assert!(near(rotation(-0.3, 900.0, 540.0), -0.5));
        // Wanting more than the device has: full lock is never reached.
        assert!(near(rotation(1.0, 900.0, 1800.0), 0.5));
        assert!(near(rotation(0.7, 0.0, 540.0), 0.7));
        assert!(near(rotation(0.7, 900.0, 0.0), 0.7));
    }

    #[test]
    fn combined_pedals_split_at_the_centre() {
        assert_eq!(split_combined(0.0), (0.0, 0.0));
        assert_eq!(split_combined(0.6), (0.6, 0.0));
        assert_eq!(split_combined(-0.6), (0.0, 0.6));
        assert_eq!(split_combined(3.0), (1.0, 0.0));
    }

    #[test]
    fn the_chain_runs_dead_zone_then_curve_then_gain() {
        let s = AxisShape { dead_zone: 0.1, non_linearity: 2.0, sensitivity: 2.0 };
        // 0.55 -> 0.5 (dead zone) -> 0.25 (square) -> 0.5 (gain).
        assert!(near(s.apply(0.55), 0.5));
        assert!(near(s.apply(-0.55), -0.5));
        assert_eq!(s.apply(0.05), 0.0);
        assert!(near(AxisShape::default().apply(0.37), 0.37));
    }
}
