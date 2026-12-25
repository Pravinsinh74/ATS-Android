//! The paint a truck gets when nothing chose one: the dealer's.
//!
//! A truck's own `fallback[]` paint job is what the game uses for a truck with
//! no paint unit at all; no truck a player can buy is in it. The dealer's
//! offers (`def/vehicle/truck_dealer/<brand>/*.sii`, one `vehicle` unit each,
//! SCS modding wiki "Documentation/Engine/Units/vehicle") name a paint job per
//! offer, so the truck `ots play` builds on a chassis takes the paint of the
//! dealer's offer on that chassis: the W900 on `6x4_mid` is graphite black,
//! not the fallback's white.

use glam::Vec3;
use wts_formats::defs::units;
use wts_formats::sii::Unit;
use wts_formats::vfs::Vfs;

use super::truck_model::triple;

/// The paint job file and base colour of the dealer's offer of `truck` on the chassis file
/// `chassis_file` (`6x4_mid.sii`). Offers whose paint unit sets its own colours (special
/// editions) come after plain ones; within each group the first file by name wins.
/// `ots play --preview-paint`: paint the truck as the game's preview truck is, the one the
/// stock comparison pictures show (`wts-baseline` starts the game in preview mode).
pub(super) static PREVIEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The paint job file and base colour of the game's preview truck
/// (`def/initial_save/preview/<truck>.sui`, its `vehicle_paint_job_accessory` unit).
fn preview(vfs: &Vfs, truck: &str) -> Option<(String, Vec3)> {
    let text = String::from_utf8_lossy(&vfs.read(&format!("def/initial_save/preview/{}.sui", truck.replace('.', "_"))).ok()?).into_owned();
    let unit = &text[text.find("vehicle_paint_job_accessory")?..];
    let job = unit[unit.find("data_path:")? + 10..].split('"').nth(1)?.to_string();
    let c = units(vfs, job.trim_start_matches('/')).iter().find(|u| u.kind == "accessory_paint_job_data").and_then(|u| u.get("base_color").and_then(triple))?;
    Some((job, c))
}

pub(super) fn dealer(vfs: &Vfs, truck: &str, chassis_file: &str) -> Option<(String, Vec3)> {
    if PREVIEW.load(std::sync::atomic::Ordering::Relaxed)
        && let Some(p) = preview(vfs, truck)
    {
        return Some(p);
    }
    let data = format!("/def/vehicle/truck/{truck}/data.sii");
    let chassis = format!("/def/vehicle/truck/{truck}/chassis/{chassis_file}");
    let path = |u: &Unit| u.get("data_path").map(|p| p.trim().trim_matches('"').to_string());
    let (_, mut brands) = vfs.list("def/vehicle/truck_dealer");
    brands.sort();
    let mut special = None;
    for brand in brands {
        let (mut files, _) = vfs.list(&format!("def/vehicle/truck_dealer/{brand}"));
        files.sort();
        for f in files.iter().filter(|f| f.ends_with(".sii")) {
            let us = units(vfs, &format!("def/vehicle/truck_dealer/{brand}/{f}"));
            if !us.iter().any(|u| path(u).as_deref() == Some(&data)) || !us.iter().any(|u| path(u).as_deref() == Some(&chassis)) {
                continue;
            }
            let Some(p) = us.iter().find(|u| u.kind == "vehicle_paint_job_accessory") else { continue };
            let Some(job) = path(p) else { continue };
            match p.get("base_color").and_then(triple) {
                Some(c) => special = special.or(Some((job, c))),
                None => {
                    let of_job = units(vfs, job.trim_start_matches('/')).iter().find(|u| u.kind == "accessory_paint_job_data").and_then(|u| u.get("base_color").and_then(triple));
                    if let Some(c) = of_job {
                        return Some((job, c));
                    }
                }
            }
        }
    }
    special
}

/// `ots play --preview-truck`: start in the truck the game's preview mode starts in, with its
/// parts and paint, so pictures of ours pair with stock pictures taken through `wts-baseline`.
pub(super) static PREVIEW_TRUCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The preview save's truck: `def/initial_save/preview/vehicle.sui` includes one truck file that
/// is not commented out (`@include "peterbilt_389.sui"`), a list of accessory units. Gives the
/// truck's name (from the `data.sii` path in that list) and the list's path, which `ots play`
/// takes as `--truck NAME --truck-preset FILE`. `None` when the flag is off or the save has no truck.
pub(super) fn preview_truck(vfs: &Vfs) -> Option<(String, String)> {
    if !PREVIEW_TRUCK.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    PREVIEW.store(true, std::sync::atomic::Ordering::Relaxed);
    let dir = "def/initial_save/preview";
    // game.sii includes vehicle.sui, which includes the truck's file; commented includes start with '#'.
    let includes = |f: &str| -> Vec<String> {
        let text = vfs.read(&format!("{dir}/{f}")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        text.lines().filter_map(|l| l.trim().strip_prefix("@include")).filter_map(|l| l.split('"').nth(1)).map(str::to_string).collect()
    };
    let file = includes("game.sii").into_iter().chain(includes("vehicle.sui")).find(|f| f != "vehicle.sui")?;
    let list = String::from_utf8_lossy(&vfs.read(&format!("{dir}/{file}")).ok()?).into_owned();
    let truck = list.split("/def/vehicle/truck/").skip(1).find_map(|s| s.split_once("/data.sii\"").map(|(name, _)| name.to_string()))?;
    println!("preview truck: {truck}, parts from {dir}/{file}");
    Some((truck, format!("{dir}/{file}")))
}
