//! `ots econ SAVE` (lane B1): the economy state of a stock save as our code reads it, with our pay
//! for the current job and every job-market offer, to compare with the pay stock shows.

use anyhow::{bail, Context, Result};
use wts_economy::{pay, save::EconomyState, CargoPay, EconomyDefs, JobInputs, Skills};
use wts_formats::vfs::Vfs;

use crate::Common;

fn cargo_pay(defs: &wts_freight::defs::Defs, token: &str) -> Option<CargoPay> {
    defs.cargoes.get(token).map(|c| CargoPay { unit_reward_per_km: c.unit_reward_per_km, fragility: c.fragility, valuable: c.valuable, adr_class: c.adr_class })
}

pub fn econ(c: &Common, args: Vec<String>) -> Result<()> {
    let path = args.first().context("ots econ SAVE/game.sii [--city CITY]")?;
    let city = args.iter().position(|a| a == "--city").and_then(|i| args.get(i + 1)).cloned();
    let bytes = std::fs::read(path).with_context(|| path.clone())?;
    let d = wts_save::container::decode(&bytes)?;
    let st = if d.bytes.starts_with(b"BSII") {
        EconomyState::read(&wts_save::game::GameSave::new(wts_save::bsii::Document::parse(&d.bytes)?))?
    } else if d.bytes.starts_with(b"SiiNunit") || d.bytes.starts_with("\u{feff}SiiNunit".as_bytes()) {
        EconomyState::read_text(&wts_save::text::TextDoc::parse(&String::from_utf8_lossy(&d.bytes)))?
    } else {
        bail!("{path}: neither a BSII nor a text save");
    };
    let vfs = Vfs::open(&c.game)?;
    let econ = EconomyDefs::load(&vfs);
    for n in &econ.notes {
        eprintln!("note: {n}");
    }
    let freight = wts_freight::defs::Defs::load(&vfs);
    let lvl = wts_economy::level::level(&econ.level_xp, st.xp);
    let Skills { long_distance, valuable, fragile, urgent, adr } = st.skills;
    println!("bank {} | xp {} level {lvl} | skills long {long_distance} valuable {valuable} fragile {fragile} urgent {urgent} adr {adr} | loans {} | game time {} min", st.money, st.xp, st.loans.len(), st.game_time_min);
    for l in &st.loans {
        println!("  loan {} of {} at {:.1}% for {} weeks, taken at game minute {}", l.amount, l.original_amount, l.interest_rate * 100.0, l.duration_weeks, l.time_stamp);
    }
    let show = |kind, cargo: &str, units, km, urgency, ferry| match cargo_pay(&freight, cargo) {
        Some(cp) => {
            let p = pay(&econ, &JobInputs { kind, units, distance_km: km, urgency, ferry_price: ferry, cargo: cp }, lvl, &st.skills);
            format!("${} (fixed {} base {} level {} long {} valuable {} fragile {} urgent {})", p.total(), p.fixed, p.base, p.level, p.long_distance, p.valuable, p.fragile, p.urgent)
        }
        None => format!("cargo {cargo} not in the install's defs"),
    };
    if let Some(j) = &st.job {
        println!("current job: {} x{} {} km urgency {} {:?}: {}", j.cargo, j.units, j.distance_km, j.urgency, j.kind, show(j.kind, &j.cargo, j.units, j.distance_km, j.urgency, j.ferry_price));
    }
    let mut n = 0;
    for o in &st.offers {
        if city.as_ref().is_some_and(|c| !o.source.ends_with(&format!(".{c}"))) {
            continue;
        }
        n += 1;
        println!("{} -> {}: {} x{} {} km urgency {} {:?}: {}", o.source.trim_start_matches("company.volatile."), o.target, o.cargo, o.units, o.distance_km, o.urgency, o.kind, show(o.kind, &o.cargo, o.units, o.distance_km, o.urgency, o.ferry_price));
    }
    println!("{n} offers");
    Ok(())
}
