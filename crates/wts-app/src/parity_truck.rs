//! The game's preview truck in an `ots parity` picture (`docs/parity-set.md`).
//!
//! Stock's chase stills show the player's truck in frame; parity drew none. This builds the same
//! truck `ots play --preview-truck` builds (`truck_paint::preview_truck`, the preview save's parts and
//! paint, `truck_model::load`) and puts it at the pose the game reported for the still: no
//! trailer (the stills have none), wheels at the design load, the chase-view parts shown and the
//! cab-only parts hidden, as the frame loop does with `View::Chase`.
//!
//! A child of `play` so it reads the private truck types there; `play.rs` only declares the module.

use anyhow::{Context, Result};
use glam::{Mat3, Quat};
use wts_drive::{Truck, TruckChoice, TruckSpec, Tuning};
use wts_render::{ChunkId, Renderer};

use super::{TruckDraw, teaser, truck_model, truck_paint};

/// Adds the preview truck to `r` at `pos` heading `heading_turns` (0 north, 0.25 west), nose up by
/// `pitch_turns`. Returns the chunk to wait on (`Renderer::chunk_ready`).
pub(crate) fn add(world: &crate::World, r: &mut Renderer, pos: [f64; 3], heading_turns: f64, pitch_turns: f64) -> Result<ChunkId> {
    truck_paint::PREVIEW_TRUCK.store(true, std::sync::atomic::Ordering::Relaxed);
    let (truck_name, list) = truck_paint::preview_truck(&world.vfs).context("the preview save has no truck")?;
    let mut teaser = teaser::Teaser::take(&mut vec!["--truck-preset".to_string(), list])?;
    teaser.read_preset(&world.vfs)?;
    let preset = ["chassis", "engine", "transmission"].map(|slot| teaser.part(slot).map(str::to_string));
    let wanted = TruckChoice { truck: &truck_name, chassis: preset[0].as_deref().or(Some("6x4_mid")), engine: preset[1].as_deref().or(Some("isx15_550")), transmission: preset[2].as_deref().or(Some("18_speed_retarder")) };
    let (spec, chassis) = match TruckSpec::load(&world.vfs, &wanted) {
        Ok(s) => (s, wanted.chassis),
        Err(_) => (TruckSpec::load(&world.vfs, &TruckChoice { truck: &truck_name, chassis: None, engine: None, transmission: None }).with_context(|| format!("truck {truck_name}"))?, None),
    };
    let a = heading_turns * std::f64::consts::TAU;
    let t = Truck::new(spec.clone(), Tuning::default(), pos, [-a.sin(), -a.cos()]);
    let rest: Vec<f32> = (0..spec.axles.len() * 2).map(|i| t.suspension_limits(i).0).collect();
    let mut shape: TruckDraw = truck_model::load(&world.vfs, &world.jobs, &spec, chassis, &rest, &teaser.truck)?;
    let id = r.add_dynamic(shape.chunk.take().context("truck chunk")?)?;
    for w in &shape.wheels {
        for (instance, basis) in &w.parts {
            r.set_dynamic_instance(*instance, w.center.to_array(), basis.to_cols_array_2d());
        }
    }
    for (shown, list) in [(true, &shape.outside), (false, &shape.inside)] {
        for (i, center, basis) in list {
            r.set_dynamic_instance(*i, center.to_array(), if shown { *basis } else { Mat3::ZERO }.to_cols_array_2d());
        }
    }
    if let Some((i, center, _)) = &shape.steering_wheel {
        r.set_dynamic_instance(*i, center.to_array(), Mat3::ZERO.to_cols_array_2d());
    }
    // The chassis frame faces -Z; a positive turn is to the left (west), a positive pitch nose up.
    let rot = Quat::from_rotation_y(a as f32) * Quat::from_rotation_x((pitch_turns * std::f64::consts::TAU) as f32);
    r.set_dynamic_pose(pos, rot.to_array());
    Ok(id)
}
