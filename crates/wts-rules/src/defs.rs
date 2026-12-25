//! The rule numbers of the player's install, read at run time.
//!
//! Source (public): the SCS modding wiki "Game data" page for the `def/` folder, and the comments
//! SCS wrote inside the files themselves (`police_data.sii`, `damage_data.sii`, `economy_data.sii`,
//! `service_data.sii`, `game_data.sii`). A key the file lacks keeps the zero/empty value of
//! [`RulesDefs::default`] and is listed in `notes`, so a missing number shows instead of hiding.

use wts_formats::defs::units;
use wts_formats::sii::Unit;
use wts_formats::vfs::Vfs;

/// `police_data`: fines, delays, probabilities and messages, indexed by offence kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoliceData {
    pub fine_factor_base: f32,
    pub fine_factor_step: f32,
    pub fine_factor_limit: f32,
    pub fine_amount_rounding: f32,
    /// m/s of overspeed per progression step.
    pub fine_overspeed_step: f32,
    pub fine_overspeed_step_multiplier: f32,
    pub fine_overspeed_multiplier_limit: f32,
    pub fine_amounts: Vec<f32>,
    /// Seconds of real time, by kind (the file lists the first nine).
    pub offence_check_delay: Vec<f32>,
    pub offence_police_check_delay: Vec<f32>,
    pub offence_probability: Vec<f32>,
    pub offence_police_probability: Vec<f32>,
    pub offence_message: Vec<String>,
    pub police_nearby_fine_rate: f32,
    pub timer_decrease_rate: f32,
    pub police_nearby_offence_timer: f32,
}

/// `damage_data`: hit coefficients, the split to the parts and wear per km.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DamageData {
    pub truck_damage_coef: f32,
    pub trailer_damage_coef: f32,
    pub dragged_trailer_damage_coef: f32,
    pub truck_to_trailer_dmg: f32,
    pub side_damage_factor: f32,
    pub roof_damage_factor: f32,
    /// Fraction of a hit each truck part takes: cabin, chassis, engine, transmission, wheels.
    pub truck_ratio: [f32; 5],
    pub truck_unfixable_ratio: [f32; 5],
    /// Trailer body, chassis, wheels.
    pub trailer_ratio: [f32; 3],
    pub trailer_unfixable_ratio: [f32; 3],
    pub cargo_damage_ratio: f32,
    /// Wear per km: cabin, chassis, engine, transmission, wheels.
    pub truck_wear: [f32; 5],
    pub truck_wear_unfixable: [f32; 5],
    pub trailer_wear: [f32; 3],
    pub trailer_wear_unfixable: [f32; 3],
}

/// The parts of `economy_data` the rules use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EconomyRules {
    /// `maximum_driving_time`, game minutes.
    pub maximum_driving_time: f32,
    /// `sleeping_time`, game minutes.
    pub sleeping_time: f32,
    pub abandoned_job_fine: f32,
    pub tow_price_base: f32,
    pub tow_price_factor: f32,
    pub tow_time_base: f32,
    pub tow_time_factor: f32,
    pub tow_fuel_ratio: f32,
    /// `refuel_fuel`: liters an emergency refuel gives.
    pub refuel_fuel: f32,
    /// `refuel_fuel_small` (tanks under 100 l): stock leaves it out, the compiled default is 10 l (spec 1.7).
    pub refuel_fuel_small: f32,
    pub refuel_price_base: f32,
    pub refuel_price_factor: f32,
    pub refuel_time_base: f32,
    /// `truck_scales_cost`: the paid (CAT) scale's flat price; stock leaves it out, the compiled default is 10.
    pub truck_scales_cost: f32,
    pub fuel_discount_in_garage: f32,
    pub cargo_damage_cost: f32,
    pub cargo_damage_cost_factor: f32,
    pub reward_damage_level: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServiceData {
    pub truck_restore_fixed_price: f32,
    pub truck_restore_accessory_fixed_price: f32,
    pub truck_restore_accessory_price_coef: f32,
    pub trailer_restore_fixed_price: f32,
    pub trailer_restore_accessory_fixed_price: f32,
    pub trailer_restore_accessory_price_coef: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RulesDefs {
    pub police: PoliceData,
    pub damage: DamageData,
    pub economy: EconomyRules,
    pub service: ServiceData,
    /// `game_data.truck_speed_limit`, m/s.
    pub truck_speed_limit_mps: f32,
    /// Keys the files did not give.
    pub notes: Vec<String>,
}

fn first(us: &[Unit]) -> Option<&Unit> {
    us.first()
}

struct Reader<'a> {
    unit: Option<&'a Unit>,
    file: &'static str,
    notes: &'a mut Vec<String>,
}

impl Reader<'_> {
    fn f(&mut self, key: &str) -> f32 {
        match self.unit.and_then(|u| u.get(key)).and_then(|v| v.trim().parse::<f32>().ok()) {
            Some(v) => v,
            None => {
                self.notes.push(format!("{}: no {key}", self.file));
                0.0
            }
        }
    }
    fn list(&mut self, key: &str) -> Vec<f32> {
        let v: Vec<f32> = self.unit.map(|u| u.all(key).filter_map(|v| v.trim().parse().ok()).collect()).unwrap_or_default();
        if v.is_empty() {
            self.notes.push(format!("{}: no {key}[]", self.file));
        }
        v
    }
    fn strings(&mut self, key: &str) -> Vec<String> {
        self.unit.map(|u| u.all(key).map(|v| v.to_string()).collect()).unwrap_or_default()
    }
    fn arr<const N: usize>(&mut self, keys: [&str; N]) -> [f32; N] {
        keys.map(|k| self.f(k))
    }
}

impl RulesDefs {
    /// From the parsed units of the five files (any may be empty).
    pub fn from_units(police: &[Unit], damage: &[Unit], economy: &[Unit], service: &[Unit], game: &[Unit]) -> Self {
        let mut notes = Vec::new();
        let p = {
            let mut r = Reader { unit: first(police), file: "police_data", notes: &mut notes };
            PoliceData {
                fine_factor_base: r.f("fine_factor_base"),
                fine_factor_step: r.f("fine_factor_step"),
                fine_factor_limit: r.f("fine_factor_limit"),
                fine_amount_rounding: r.f("fine_amount_rounding"),
                // Loaded values under 1.0 become 1.0 (enforcement.md 9.17.7).
                fine_overspeed_step: r.f("fine_overspeed_step").max(1.0),
                fine_overspeed_step_multiplier: r.f("fine_overspeed_step_multiplier").max(1.0),
                fine_overspeed_multiplier_limit: r.f("fine_overspeed_multiplier_limit").max(1.0),
                fine_amounts: r.list("fine_amounts"),
                offence_check_delay: r.list("offence_check_delay"),
                offence_police_check_delay: r.list("offence_police_check_delay"),
                offence_probability: r.list("offence_probabilty"), // the file's spelling
                offence_police_probability: r.list("offence_police_probabilty"),
                offence_message: r.strings("offence_message"),
                police_nearby_fine_rate: r.f("police_nearby_fine_rate"),
                // The loader replaces it with its inverse: the timer drains slower than it fills (enforcement.md 9.17.7).
                timer_decrease_rate: { let v = r.f("timer_decrease_rate"); if v > 0.0 { 1.0 / v } else { 0.0 } },
                police_nearby_offence_timer: r.f("police_nearby_offence_timer"),
            }
        };
        let d = {
            let mut r = Reader { unit: first(damage), file: "damage_data", notes: &mut notes };
            DamageData {
                truck_damage_coef: r.f("truck_damage_coef"),
                trailer_damage_coef: r.f("trailer_damage_coef"),
                dragged_trailer_damage_coef: r.f("dragged_trailer_damage_coef"),
                truck_to_trailer_dmg: r.f("truck_to_trailer_dmg"),
                side_damage_factor: r.f("side_damage_factor"),
                roof_damage_factor: r.f("roof_damage_factor"),
                truck_ratio: r.arr(["cabin_damage_ratio", "chassis_damage_ratio", "engine_damage_ratio", "transmission_damage_ratio", "wheel_damage_ratio"]),
                truck_unfixable_ratio: r.arr(["cabin_unfixable_damage_ratio", "chassis_unfixable_damage_ratio", "engine_unfixable_damage_ratio", "transmission_unfixable_damage_ratio", "wheel_unfixable_damage_ratio"]),
                trailer_ratio: r.arr(["trailer_body_damage_ratio", "trailer_chassis_damage_ratio", "trailer_wheel_damage_ratio"]),
                trailer_unfixable_ratio: r.arr(["trailer_body_unfixable_damage_ratio", "trailer_chassis_unfixable_damage_ratio", "trailer_wheel_unfixable_damage_ratio"]),
                cargo_damage_ratio: r.f("cargo_damage_ratio"),
                truck_wear: r.arr(["cabin_wear", "chassis_wear", "engine_wear", "transmission_wear", "wheel_wear"]),
                truck_wear_unfixable: r.arr(["cabin_wear_unfixable", "chassis_wear_unfixable", "engine_wear_unfixable", "transmission_wear_unfixable", "wheel_wear_unfixable"]),
                trailer_wear: r.arr(["trailer_body_wear", "trailer_chassis_wear", "trailer_wheel_wear"]),
                trailer_wear_unfixable: r.arr(["trailer_body_wear_unfixable", "trailer_chassis_wear_unfixable", "trailer_wheel_wear_unfixable"]),
            }
        };
        let e = {
            let mut r = Reader { unit: first(economy), file: "economy_data", notes: &mut notes };
            EconomyRules {
                maximum_driving_time: r.f("maximum_driving_time"),
                sleeping_time: r.f("sleeping_time"),
                abandoned_job_fine: r.f("abandoned_job_fine"),
                tow_price_base: r.f("tow_price_base"),
                tow_price_factor: r.f("tow_price_factor"),
                tow_time_base: r.f("tow_time_base"),
                tow_time_factor: r.f("tow_time_factor"),
                tow_fuel_ratio: r.f("tow_fuel_ratio"),
                refuel_fuel: r.f("refuel_fuel"),
                refuel_fuel_small: r.unit.and_then(|u| u.get("refuel_fuel_small")).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(10.0),
                refuel_price_base: r.f("refuel_price_base"),
                refuel_price_factor: r.f("refuel_price_factor"),
                refuel_time_base: r.f("refuel_time_base"),
                truck_scales_cost: r.unit.and_then(|u| u.get("truck_scales_cost")).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(10.0),
                fuel_discount_in_garage: r.f("fuel_discount_in_garage"),
                cargo_damage_cost: r.f("cargo_damage_cost"),
                cargo_damage_cost_factor: r.f("cargo_damage_cost_factor"),
                reward_damage_level: r.list("reward_damage_level"),
            }
        };
        let s = {
            let mut r = Reader { unit: first(service), file: "service_data", notes: &mut notes };
            ServiceData {
                truck_restore_fixed_price: r.f("truck_restore_fixed_price"),
                truck_restore_accessory_fixed_price: r.f("truck_restore_accessory_fixed_price"),
                truck_restore_accessory_price_coef: r.f("truck_restore_accessory_price_coef"),
                trailer_restore_fixed_price: r.f("trailer_restore_fixed_price"),
                trailer_restore_accessory_fixed_price: r.f("trailer_restore_accessory_fixed_price"),
                trailer_restore_accessory_price_coef: r.f("trailer_restore_accessory_price_coef"),
            }
        };
        let truck_speed_limit_mps = Reader { unit: first(game), file: "game_data", notes: &mut notes }.f("truck_speed_limit");
        RulesDefs { police: p, damage: d, economy: e, service: s, truck_speed_limit_mps, notes }
    }

    /// Reads the five files from the install.
    pub fn load(vfs: &Vfs) -> Self {
        let u = |name: &str| units(vfs, &format!("/def/{name}.sii"));
        Self::from_units(&u("police_data"), &u("damage_data"), &u("economy_data"), &u("service_data"), &u("game_data"))
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    use super::*;
    use wts_formats::sii;

    /// Text in the shape of the install's files, with round test numbers (ours, not stock's).
    pub const POLICE: &str = "SiiNunit\n{\npolice_data : police.data\n{\n fine_factor_base: 0.2\n fine_factor_step: 0.08\n fine_factor_limit: 1.0\n fine_amount_rounding: 20\n police_nearby_fine_rate: 2\n timer_decrease_rate: 10\n police_nearby_offence_timer: 25.0\n fine_overspeed_step: 2.0\n fine_overspeed_step_multiplier: 2.0\n fine_overspeed_multiplier_limit: 8.0\n fine_amounts[0]: 900\n fine_amounts[1]: 500\n fine_amounts[2]: 250\n fine_amounts[3]: 200\n fine_amounts[4]: 250\n fine_amounts[5]: 700\n fine_amounts[6]: 200\n offence_check_delay[0]: 0\n offence_check_delay[1]: 60\n offence_check_delay[2]: 15\n offence_check_delay[3]: 0\n offence_check_delay[4]: 70\n offence_check_delay[5]: 0\n offence_check_delay[6]: 60\n offence_police_check_delay[0]: 0\n offence_police_check_delay[1]: 30\n offence_police_check_delay[2]: 5\n offence_police_check_delay[3]: 0\n offence_police_check_delay[4]: 7\n offence_police_check_delay[5]: 0\n offence_police_check_delay[6]: 3\n offence_probabilty[0]: 1.0\n offence_probabilty[1]: 0.3\n offence_probabilty[2]: 0.4\n offence_probabilty[3]: 1.0\n offence_probabilty[4]: 0.3\n offence_probabilty[5]: 0.7\n offence_probabilty[6]: 0.0\n offence_police_probabilty[0]: 1.0\n offence_police_probabilty[1]: 0.3\n offence_police_probabilty[2]: 0.7\n offence_police_probabilty[3]: 1.0\n offence_police_probabilty[4]: 0.8\n offence_police_probabilty[5]: 1.0\n offence_police_probabilty[6]: 0.9\n offence_message[0]: \"@@offence_crash@@\"\n offence_message[1]: \"@@offence_mandatory_break@@\"\n offence_message[2]: \"@@offence_wrong_way@@\"\n offence_message[3]: \"@@offence_speeding@@\"\n offence_message[4]: \"@@offence_lights@@\"\n offence_message[5]: \"@@offence_red_signal@@\"\n offence_message[6]: \"@@offence_speeding@@\"\n}\n}\n";
    pub const DAMAGE: &str = "SiiNunit\n{\nvehicle_damage_data : .damage_data\n{\n truck_damage_coef: 0.001\n trailer_damage_coef: 0.001\n dragged_trailer_damage_coef: 0.00002\n truck_to_trailer_dmg: 0.2\n side_damage_factor: 6.0\n roof_damage_factor: 11.0\n cabin_damage_ratio: 0.8\n chassis_damage_ratio: 1.0\n engine_damage_ratio: 0.5\n transmission_damage_ratio: 0.3\n wheel_damage_ratio: 0.15\n cabin_unfixable_damage_ratio: 0.04\n chassis_unfixable_damage_ratio: 0.05\n engine_unfixable_damage_ratio: 0.02\n transmission_unfixable_damage_ratio: 0.01\n wheel_unfixable_damage_ratio: 0.01\n trailer_body_damage_ratio: 0.8\n trailer_chassis_damage_ratio: 1.0\n trailer_wheel_damage_ratio: 0.15\n trailer_body_unfixable_damage_ratio: 0.04\n trailer_chassis_unfixable_damage_ratio: 0.05\n trailer_wheel_unfixable_damage_ratio: 0.01\n cargo_damage_ratio: 1.0\n cabin_wear: 0.0\n chassis_wear: 0.0\n engine_wear: 2e-6\n transmission_wear: 2e-6\n wheel_wear: 2e-6\n cabin_wear_unfixable: 0.0\n chassis_wear_unfixable: 0.0\n engine_wear_unfixable: 2e-7\n transmission_wear_unfixable: 2e-7\n wheel_wear_unfixable: 2e-5\n trailer_body_wear: 0.0\n trailer_chassis_wear: 0.0\n trailer_wheel_wear: 2e-6\n trailer_body_wear_unfixable: 0.0\n trailer_chassis_wear_unfixable: 0.0\n trailer_wheel_wear_unfixable: 2e-5\n}\n}\n";
    pub const ECONOMY: &str = "SiiNunit\n{\neconomy_data : economy.data.storage\n{\n abandoned_job_fine: 12000\n maximum_driving_time: 840 # minutes\n sleeping_time: 600\n tow_price_base: 150\n tow_price_factor: 0.4\n tow_time_base: 1800\n tow_time_factor: 3\n tow_fuel_ratio: 0.0\n refuel_fuel: 56.79\n refuel_price_base: 150\n refuel_price_factor: 3\n refuel_time_base: 1800\n fuel_discount_in_garage: 0.15\n cargo_damage_cost: 5.0\n cargo_damage_cost_factor: 0.04\n reward_damage_level[]: 0.5\n reward_damage_level[]: 2.0\n}\n}\n";
    pub const SERVICE: &str = "SiiNunit\n{\nvehicle_service_data : .service_data\n{\n truck_restore_fixed_price: 0\n truck_restore_accessory_fixed_price: 1000\n truck_restore_accessory_price_coef: 1.1\n trailer_restore_fixed_price: 0\n trailer_restore_accessory_fixed_price: 1000\n trailer_restore_accessory_price_coef: 1.1\n}\n}\n";
    pub const GAME: &str = "SiiNunit\n{\ngame_data : .game.data {\n truck_speed_limit: 104.607 // 65 mph\n}\n}\n";

    pub fn parse(text: &str) -> Vec<Unit> {
        sii::parse(text, &mut |_| None)
    }

    pub fn defs() -> RulesDefs {
        RulesDefs::from_units(&parse(POLICE), &parse(DAMAGE), &parse(ECONOMY), &parse(SERVICE), &parse(GAME))
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::*;

    #[test]
    fn reads_every_file() {
        let d = defs();
        assert_eq!(d.police.fine_amounts.len(), 7);
        assert_eq!(d.police.fine_amounts[5], 700.0);
        assert_eq!(d.police.offence_probability[2], 0.4);
        assert_eq!(d.police.offence_police_probability[6], 0.9);
        assert_eq!(d.police.offence_message[3], "@@offence_speeding@@");
        assert_eq!(d.damage.truck_ratio, [0.8, 1.0, 0.5, 0.3, 0.15]);
        assert!((d.damage.truck_wear[2] - 2e-6).abs() < 1e-12);
        assert_eq!(d.economy.maximum_driving_time, 840.0);
        assert_eq!(d.economy.reward_damage_level, vec![0.5, 2.0]);
        assert!((d.truck_speed_limit_mps - 104.607).abs() < 1e-3);
        assert!(d.notes.is_empty(), "{:?}", d.notes);
    }

    #[test]
    fn missing_keys_are_listed_not_hidden() {
        let d = super::RulesDefs::from_units(&[], &[], &[], &[], &[]);
        assert!(d.notes.iter().any(|n| n == "police_data: no fine_amounts[]"));
        assert_eq!(d.economy.maximum_driving_time, 0.0);
    }
}
