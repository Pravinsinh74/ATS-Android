//! Pull-away on a slope with a truck read from the game: a plane of our own rising toward the
//! nose, the truck dropped on it, left to roll for `--wait` seconds with no pedal, then full
//! throttle. Prints one line per second. For launch faults the map drives show (Roma, Paris)
//! without a GPU.
//!
//! ```text
//! hill_start [--game DIR] [--truck NAME] [--grade PERCENT] [--wait S] [--seconds S] [--trailer-kg CARGO_KG] [--throttle 0..1]
//! ```

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use wts_drive::collision::{CollisionView, SectorCollision};
use wts_drive::{Truck, TruckChoice, TruckSpec, Tuning};
use wts_formats::vfs::Vfs;
use wts_input::Controls;
use wts_stream::SectorId;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    Some(args.remove(i))
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = take(&mut args, "--game").unwrap_or_else(|| "F:/Steam/steamapps/common/Euro Truck Simulator 2".into());
    let name = take(&mut args, "--truck").unwrap_or_else(|| "daf.xf_euro6".into());
    let grade: f64 = take(&mut args, "--grade").map_or(Ok(12.0), |s| s.parse())?;
    let wait: f32 = take(&mut args, "--wait").map_or(Ok(2.0), |s| s.parse())?;
    let fine: u32 = take(&mut args, "--fine").map_or(Ok(0), |s| s.parse())?;
    let seconds: u32 = take(&mut args, "--seconds").map_or(Ok(20), |s| s.parse())?;
    let cargo: Option<f32> = take(&mut args, "--trailer-kg").map(|s| s.parse()).transpose()?;
    let pedal: f32 = take(&mut args, "--throttle").map_or(Ok(1.0), |s| s.parse())?;
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;
    let spec = TruckSpec::load(&vfs, &TruckChoice { truck: &name, chassis: None, engine: None, transmission: None })?;
    println!("{} / {} / {} / {}, {} forward gears, grade {grade} %", spec.truck, spec.chassis, spec.engine.name, spec.gearbox.name, spec.gearbox.forward.len());
    println!("body box {:?} to {:?}", spec.body_min, spec.body_max);
    let y = |z: f64| ((2500.0 - z) * grade / 100.0) as f32;
    let v = [[0.0, y(0.0), 0.0], [4000.0, y(0.0), 0.0], [4000.0, y(4000.0), 4000.0], [0.0, y(4000.0), 4000.0f32]];
    let col = Arc::new(SectorCollision::from_triangles(SectorId::new(0, 0), [0.0, 0.0, 0.0], &v, &[[0, 2, 1], [0, 3, 2]]));
    let view = CollisionView::of(&[col]);
    let mut truck = Truck::new(spec, Tuning::default(), [2000.0, 1.0, 2500.0], [0.0, -1.0]);
    if let Some(kg) = cargo {
        let choice = wts_drive::TrailerChoice::ATS_DRY_VAN; // ATS only
        truck.attach_trailer(wts_drive::TrailerSpec::load(&vfs, &choice)?, kg);
    }
    let mut last = Default::default();
    for _ in 0..(wait * 60.0) as u32 {
        last = truck.tick(Controls::default(), &view);
    }
    let z0 = last.position[2];
    for i in 0..seconds * 60 {
        last = truck.tick(Controls { throttle: pedal, ..Controls::default() }, &view);
        if fine > 0 && i % fine == 0 {
            println!("  {:6.2} s  {:6.2} m/s  gear {:2}  {:5.0} rpm  clutch torque {:6.0}  wheel {:6.2} rad/s", i as f32 / 60.0, last.speed, last.gear, last.rpm, last.clutch_torque, last.wheel_speed[2]);
        }
        if i % 60 == 59 {
            println!("t {:2} s  {:6.2} m/s  gear {:2}  {:5.0} rpm  climbed {:7.2} m", i / 60 + 1, last.speed, last.gear, last.rpm, z0 - last.position[2]);
        }
    }
    Ok(())
}
