//! Headless check of the scripted driver's way into an unloading place
//! (`wts-freight::backing`, `docs/jobs.md`): the real truck and trailer physics
//! on a flat strip, no map, no window.
//!
//! ```text
//! reverse_test [--game DIR] [--u0 51] [--v0 -8.6] [--trailer scs.box.single_53.dryvan] [--cargo-kg 10000] [--seconds 200] [--verbose]
//! ```
//!
//! The place's node is on the strip facing west. The truck starts `u0` metres out
//! along that axis and `v0` to its right, pointing at the node (a truck that
//! has just reached the end of the last lane). Prints the stage changes and the
//! fit of the trailer at the end; exit code 0 when it counts as parked.

use std::path::Path;

use anyhow::{Context, Result};
use glam::{Quat, Vec3};
use wts_drive::collision::{CollisionView, CollisionWorld, SectorCollision};
use wts_drive::truck::SteeringMode;
use wts_drive::{TICK_HZ, TrailerChoice, TrailerSpec, Truck, TruckChoice, TruckSpec, Tuning};
use wts_formats::vfs::Vfs;
use wts_freight::backing::{Backing, Input, Params};
use wts_freight::delivery::{Fit, TOLERANCE};
use wts_freight::sites::Spot;
use wts_input::Controls;
use wts_stream::SectorId;

fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    let v = args.get(i + 1)?.clone();
    args.drain(i..=i + 1);
    Some(v)
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "--verbose");
    let game = take(&mut args, "--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let num = |args: &mut Vec<String>, n: &str, d: f64| take(args, n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (u0, v0) = (num(&mut args, "--u0", 51.0), num(&mut args, "--v0", -8.6));
    let seconds = num(&mut args, "--seconds", 200.0);
    let cargo = num(&mut args, "--cargo-kg", 10000.0) as f32;
    let axis_deg = num(&mut args, "--axis", 180.0).to_radians();
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;
    // `--truck NAME` takes another truck with its first chassis, engine and gearbox (an ETS2 install has no Kenworth).
    let spec = match take(&mut args, "--truck") {
        Some(t) => TruckSpec::load(&vfs, &TruckChoice { truck: &t, chassis: None, engine: None, transmission: None })?,
        None => TruckSpec::load(&vfs, &TruckChoice { truck: "kenworth.w900", chassis: Some("6x4_mid"), engine: Some("isx15_550"), transmission: Some("18_speed_retarder") })?,
    };
    let owned;
    let choice = match take(&mut args, "--trailer") {
        Some(name) => {
            let defs = wts_freight::defs::Defs::load(&vfs);
            let i = defs.trailers.iter().position(|t| t.name == name).context("no such trailer definition")?;
            let a = defs.assets[i].clone().context("its files were not found")?;
            owned = (a.chassis, a.definition, a.body);
            TrailerChoice { chassis: &owned.0, definition: &owned.1, body: &owned.2, tire: None }
        }
        None => {
            let (_, a) = wts_freight::assets::stock(&vfs).context("no stock dry van")?;
            owned = (a.chassis, a.definition, a.body);
            TrailerChoice { chassis: &owned.0, definition: &owned.1, body: &owned.2, tire: None }
        }
    };
    let trailer = TrailerSpec::load(&vfs, &choice)?;
    println!("trailer {}: tail at z {:.2}, kingpin at z {:.2}, {} axles", trailer.chassis, trailer.body_max[2], trailer.kingpin[2], trailer.axles.len());

    // A flat strip.
    let origin = [802_000.0, 0.02, 802_000.0];
    let mut world = CollisionWorld::new();
    let v = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 0.0, 4000.0], [0.0, 0.0, 4000.0]];
    world.set_known((195..=200).map(|z| SectorId::new(200, z)));
    for z in 195..=200 {
        world.insert(SectorCollision::from_triangles(SectorId::new(200, z), [800_000.0, 0.0, f64::from(z) * 4000.0], &v, &[[0, 2, 1], [0, 3, 2]]));
    }

    // The place: the node at `origin`, facing along `axis_deg` (0 = east, 90 = south on the map).
    let axis = [axis_deg.cos(), axis_deg.sin()];
    let spot = Spot { position: origin, heading: [-axis[0], -axis[1]], flags: 2 };
    let right = [-axis[1], axis[0]];
    let start = [origin[0] + axis[0] * u0 + right[0] * v0, origin[1], origin[2] + axis[1] * u0 + right[1] * v0];
    let heading = [-axis[0], -axis[1]];
    let mut truck = Truck::new(spec.clone(), Tuning::default(), start, heading);
    truck.attach_trailer(trailer.clone(), cargo);
    truck.set_steering_mode(SteeringMode::Absolute);

    let params = Params { wheelbase: f64::from(spec.wheelbase()), max_steer: f64::from(spec.max_steering_angle.to_radians().max(0.1)) };
    let mut backing = Backing::new([origin[0], origin[2]], axis, params);
    let fwd = |q: [f32; 4]| {
        let f = Quat::from_array(q) * Vec3::NEG_Z;
        [f64::from(f.x), f64::from(f.z)]
    };
    let dt = 1.0 / f64::from(TICK_HZ);
    let mut state = truck.tick(Controls::default(), &view(&mut world, start));
    let mut last_shift = -9.0;
    let mut t = 0.0;
    let mut fit = Fit::default();
    let mut min_u = f64::MAX;
    let mut parked_for = 0.0;
    while t < seconds {
        let ts = truck.trailer_state().context("trailer")?;
        let h = fwd(state.orientation);
        let nose = fwd(ts.orientation);
        let tail = [ts.position[0] - nose[0] * f64::from(trailer.body_max[2]), ts.position[2] - nose[1] * f64::from(trailer.body_max[2])];
        let input = Input { truck: [state.position[0], state.position[2]], heading: h, speed: state.speed, gear: state.gear, tail, nose, dt };
        let cmd = backing.step(&input);
        if let Some(l) = backing.log.take() {
            println!("  t {t:6.1} s: {l}");
        }
        let c = Controls { steer: cmd.steer, throttle: cmd.throttle, brake: cmd.brake, gear_up: cmd.gear_up, gear_down: cmd.gear_down, ..Controls::default() };
        let _ = &mut last_shift;
        state = truck.tick(c, &view(&mut world, state.position));
        t += dt;
        fit = Fit::of(&spot, tail, nose);
        let (u, vv) = backing.uv(tail);
        min_u = min_u.min(u);
        if verbose && (t * 2.0).fract() < dt * 2.0 && (t as u64) % 2 == 0 {
            println!("    t {t:6.1}  {:?} tail u {u:6.1} v {vv:+5.1} steer {:+.2} thr {:.2} brk {:.2} gear {} speed {:+.2} artic {:+.0} deg", backing.phase, c.steer, c.throttle, c.brake, state.gear, state.speed, ts.articulation[0].to_degrees());
        }
        if backing.done() && state.speed.abs() < 0.1 {
            parked_for += dt;
            if parked_for > 1.5 {
                break;
            }
        }
    }
    let ok = fit.inside(&TOLERANCE) && backing.done();
    println!("end at {t:.1} s: tail {:.2} m beside the axis, {:.2} m short of the node, nose {:.1} degrees off the way out; phase {:?}; closest the tail came {:.1} m", fit.side, fit.along, fit.yaw_deg, backing.phase, min_u);
    println!("{}", if ok { "REVERSE PASS" } else { "REVERSE FAIL" });
    std::process::exit(i32::from(!ok));
}

fn view(world: &mut CollisionWorld, at: [f64; 3]) -> CollisionView {
    world.view(at).expect("the strip is always loaded")
}
