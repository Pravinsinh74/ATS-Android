//! The trailer's lift axles (key U, the stock "lift axle" key). Behaviour spec `paint-and-lift-axle.md` section 6:
//! the axle is down by default, only the player raises it, a move takes 5 s, the automatic rule only lowers.
//! The key sets a request; the simulation thread hands it to the truck once a step ([`apply`]) and publishes how far
//! each axle is raised for the drawing ([`raised`]). The raised height is the axle's `residual_travel` (spec 8.6: no separate field)
//! (0.12 m on every stock chassis). Nothing here allocates.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

/// 0 none, 1 raise, 2 lower: what the key asked for since the last step.
static REQUEST: AtomicU8 = AtomicU8::new(0);
/// Whether the next key press raises (true) or lowers; follows the axles' state.
static RAISED: [AtomicU32; 4] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

/// The key went down: raises the lift axles, or lowers them when they are up.
pub fn key() {
    let up = RAISED.iter().any(|a| f32::from_bits(a.load(Relaxed)) > 0.5);
    REQUEST.store(if up { 2 } else { 1 }, Relaxed);
}

/// Once a simulation step.
pub fn apply(truck: &mut wts_drive::Truck) {
    // Env `OTS_LIFT_AXLE=raise`: the key is pressed once, at the first step (a still of a raised axle).
    static ENV_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !ENV_DONE.swap(true, Relaxed) && std::env::var("OTS_LIFT_AXLE").is_ok_and(|v| v == "raise") {
        REQUEST.store(1, Relaxed);
    }
    let request = match REQUEST.swap(0, Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    };
    let Some((lift, refused)) = truck.trailer_lift(request, 1.0 / wts_drive::TICK_HZ as f32) else {
        if request.is_some() {
            crate::hud::notice("This trailer has no lift axle");
        }
        return;
    };
    for (a, l) in RAISED.iter().zip(lift) {
        a.store(l.to_bits(), Relaxed);
    }
    if refused {
        crate::hud::notice("The trailer is too heavy to lift the axle");
    }
}

/// How far axle `k` of the trailer is raised, 0 to 1.
pub fn raised(k: usize) -> f32 {
    RAISED.get(k).map_or(0.0, |a| f32::from_bits(a.load(Relaxed)))
}

/// Metres a fully raised axle's wheels stand above their place (the chassis `residual_travel`, spec 8.6).
pub const RAISE: f32 = 0.12;
