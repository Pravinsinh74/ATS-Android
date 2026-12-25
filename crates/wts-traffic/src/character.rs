//! Each AI vehicle's safety `s` and patience `p` (spec `traffic.md` 5.1,
//! part B section 1).
//!
//! Drawn once at creation. Every float2 traffic parameter becomes a
//! per-vehicle value by a lerp with `s` or `p`; the methods below are those
//! lerps, each with the direction the spec gives.

use crate::params::{self as k, lerp};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    /// Safety, in [0.3, 1] with the stock modifier.
    pub s: f32,
    /// Patience, in [0, 1]; a vehicle with a trailer starts 0.2 higher.
    pub p: f32,
}

/// `shape(u, m)`: pulls a uniform `u` toward 1 (m >= 0) or 0 by the fraction |m|.
pub fn shape(u: f32, m: f32) -> f32 {
    let x = u.clamp(0.0, 1.0);
    let goal = if m >= 0.0 { 1.0 } else { 0.0 };
    x + (goal - x) * m.abs().min(1.0)
}

/// A uniform number in [0, 1) from a 32-bit random integer (24-bit mantissa).
pub fn unit(r: u32) -> f32 {
    (r >> 8) as f32 / (1u32 << 24) as f32
}

impl Character {
    /// From two uniform draws in [0, 1).
    pub fn new(u1: f32, u2: f32, trailer: bool) -> Character {
        let s = shape(u1, k::AI_SAFETY_MODIFIER);
        let p = shape((u2 + if trailer { 0.2 } else { 0.0 }).min(1.0), k::AI_PATIENCE_MODIFIER);
        Character { s, p }
    }

    /// `ai_spacing_time`: the time gap kept to a leader.
    pub fn spacing_time(&self) -> f32 {
        lerp(k::AI_SPACING_TIME[0], k::AI_SPACING_TIME[1], self.s)
    }
    /// `ai_stop_distance`: the standing gap behind a leader.
    pub fn stop_distance(&self) -> f32 {
        lerp(k::AI_STOP_DISTANCE[0], k::AI_STOP_DISTANCE[1], self.s)
    }
    /// `ai_deceleration_coef`, reversed: careful drivers plan gentler braking.
    pub fn deceleration_coef(&self) -> f32 {
        lerp(k::AI_DECELERATION_COEF[1], k::AI_DECELERATION_COEF[0], self.s)
    }
    /// `ai_speed_coef_curvature`, reversed.
    pub fn curvature_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_CURVATURE[1], k::AI_SPEED_COEF_CURVATURE[0], self.s)
    }
    /// `ai_speed_coef_dangerous_actor`, reversed.
    pub fn dangerous_actor_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_DANGEROUS_ACTOR[1], k::AI_SPEED_COEF_DANGEROUS_ACTOR[0], self.s)
    }
    /// `ai_speed_coef_sunlight`, `_wetness`, `_fog`, each reversed.
    pub fn sunlight_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_SUNLIGHT[1], k::AI_SPEED_COEF_SUNLIGHT[0], self.s)
    }
    pub fn wetness_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_WETNESS[1], k::AI_SPEED_COEF_WETNESS[0], self.s)
    }
    pub fn fog_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_FOG[1], k::AI_SPEED_COEF_FOG[0], self.s)
    }
    /// `ai_patience_time`.
    pub fn patience_time(&self) -> f32 {
        lerp(k::AI_PATIENCE_TIME[0], k::AI_PATIENCE_TIME[1], self.p)
    }
    /// `ai_avoid_speed_coef`, reversed.
    pub fn avoid_speed_coef(&self) -> f32 {
        lerp(k::AI_AVOID_SPEED_COEF[1], k::AI_AVOID_SPEED_COEF[0], self.p)
    }
    /// `ai_speed_coef_preferred`, reversed.
    pub fn preferred_coef(&self) -> f32 {
        lerp(k::AI_SPEED_COEF_PREFERRED[1], k::AI_SPEED_COEF_PREFERRED[0], self.p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_is_uniform_from_0_3_to_1() {
        assert!((Character::new(0.0, 0.5, false).s - 0.3).abs() < 1e-6);
        assert!((Character::new(1.0, 0.5, false).s - 1.0).abs() < 1e-6);
        assert!((Character::new(0.5, 0.5, false).s - 0.65).abs() < 1e-6);
    }

    #[test]
    fn patience_gets_0_2_with_a_trailer_and_clamps() {
        assert_eq!(Character::new(0.5, 0.0, false).p, 0.0);
        assert!((Character::new(0.5, 0.0, true).p - 0.2).abs() < 1e-6);
        assert_eq!(Character::new(0.5, 0.95, true).p, 1.0);
    }

    #[test]
    fn negative_modifier_pulls_toward_zero() {
        assert!((shape(0.8, -0.5) - 0.4).abs() < 1e-6);
        assert_eq!(shape(0.8, -2.0), 0.0);
    }

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn lerps_follow_the_measured_ranges_and_directions() {
        let careless = Character { s: 0.0, p: 0.0 };
        let careful = Character { s: 1.0, p: 1.0 };
        near(careless.spacing_time(), 0.6); near(careful.spacing_time(), 2.0);
        near(careless.stop_distance(), 0.4); near(careful.stop_distance(), 1.3);
        near(careless.deceleration_coef(), 0.25); near(careful.deceleration_coef(), 0.1);
        near(careless.curvature_coef(), 1.1); near(careful.curvature_coef(), 0.9);
        near(careless.dangerous_actor_coef(), 0.5); near(careful.dangerous_actor_coef(), 0.25);
        near(careless.sunlight_coef(), 1.0); near(careful.sunlight_coef(), 0.9);
        near(careless.wetness_coef(), 0.98); near(careful.wetness_coef(), 0.93);
        near(careless.fog_coef(), 0.95); near(careful.fog_coef(), 0.85);
        near(careless.patience_time(), 1.0); near(careful.patience_time(), 4.0);
        near(careless.avoid_speed_coef(), 1.0); near(careful.avoid_speed_coef(), 0.6);
        near(careless.preferred_coef(), 1.1); near(careful.preferred_coef(), 0.8);
    }

    #[test]
    fn unit_stays_below_one() {
        assert!(unit(u32::MAX) < 1.0);
        assert_eq!(unit(0), 0.0);
    }
}
