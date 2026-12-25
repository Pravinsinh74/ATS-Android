//! save-dealer.md 2: the first truck, applied to the stock pre-purchase save and compared with the
//! stock post-purchase save. `OTS_TEST_BUY` = a folder with `pre.sii` (autosave at game time 612, no
//! truck) and `post.sii` (quicksave right after buying the Volvo VNL 2018 offer at Grand Junction).

use std::path::Path;

use wts_save::bsii::Value;
use wts_save::game::{read_units, unit_tree, GameSave, Placement, Purchase};
use wts_save::profile::load_game_file;

fn place(v: &Value) -> Vec<u32> {
    match v {
        Value::Place(p) => p.clone(),
        v => panic!("not a placement: {v:?}"),
    }
}

#[test]
fn first_truck_matches_stock() {
    let Ok(dir) = std::env::var("OTS_TEST_BUY") else { return };
    let dir = Path::new(&dir);
    let post = load_game_file(&dir.join("post.sii")).unwrap();
    let mut g = load_game_file(&dir.join("pre.sii")).unwrap();
    // The measured pre-state had its balance edited to 131,500 before the purchase.
    g.set_money(131_500).unwrap();

    // The truck exactly as stock wrote it (building it from the offer file is the app's part).
    let pp = post.first("player").unwrap();
    let truck_id = post.ids(pp, "trucks").unwrap()[0].clone();
    let units = read_units(&wts_save::text::to_text(&post.doc)).unwrap();
    let truck = unit_tree(&units, &truck_id.to_string()).unwrap();
    assert_eq!(truck.len(), 42, "vehicle + 41 accessories");
    let mine = post.block_of(&post.ids(pp, "my_vehicles").unwrap()[0]).unwrap();
    let Value::Place(sp) = post.get(mine, "stored_vehicle_placement").unwrap().clone() else { panic!() };
    let f = |i: usize| f32::from_bits(sp[i]);
    let spawn = Placement { pos: [f(0) as f64, f(1) as f64, f(2) as f64], rot: [f(3), f(4), f(5), f(6)] };

    let id = g
        .buy_first_truck(&Purchase {
            truck,
            price: 126_705,
            garage: "garage.steamboat_sp".into(),
            city: "city.steamboat_sp".into(),
            spawn,
            owned: "vehicle.volvo.vnl2018".into(),
        })
        .unwrap();

    // Money, lists, garage.
    let money = |s: &GameSave| s.int(s.bank().unwrap(), "money_account").unwrap();
    assert_eq!(money(&g), money(&post));
    assert_eq!(money(&g), 4_795);
    let p = g.first("player").unwrap();
    assert_eq!(g.ids(p, "trucks").unwrap(), vec![id.clone()]);
    assert_eq!(g.ids(p, "truck_profit_logs").unwrap().len(), post.ids(pp, "truck_profit_logs").unwrap().len());
    let gar = |s: &GameSave| s.block_of(&wts_save::text::parse_id("garage.steamboat_sp").unwrap()).unwrap();
    assert_eq!(g.ids(gar(&g), "vehicles").unwrap(), vec![id.clone()]);
    for f in ["my_vehicles_mode", "assigned_vehicles_mode"] {
        assert_eq!(format!("{:?}", g.get(p, f).unwrap()), format!("{:?}", post.get(pp, f).unwrap()), "player.{f}");
    }
    // Own and assigned records.
    let gm = g.block_of(&g.ids(p, "my_vehicles").unwrap()[0]).unwrap();
    assert_eq!(g.id(gm, "vehicle").unwrap(), Some(id.clone()));
    assert_eq!(place(g.get(gm, "stored_vehicle_placement").unwrap()), place(post.get(mine, "stored_vehicle_placement").unwrap()));
    assert_eq!(g.get(gm, "stored_vehicle_city").unwrap(), post.get(mine, "stored_vehicle_city").unwrap());
    let ga = g.block_of(&g.id(p, "assigned_vehicles").unwrap().unwrap()).unwrap();
    assert_eq!(g.id(ga, "vehicle").unwrap(), Some(id.clone()));

    // The vehicle unit and every accessory, field by field.
    let gv = g.block_of(&id).unwrap();
    let pv = post.block_of(&truck_id).unwrap();
    for f in ["purchase_time", "fuel_relative", "license_plate", "odometer", "engine_wear", "wheels_wear", "rheostat_factor"] {
        assert_eq!(g.get(gv, f).unwrap(), post.get(pv, f).unwrap(), "vehicle.{f}");
    }
    let (ga, pa) = (g.ids(gv, "accessories").unwrap(), post.ids(pv, "accessories").unwrap());
    assert_eq!(ga.len(), pa.len());
    for (a, b) in ga.iter().zip(&pa) {
        assert_eq!(g.text(g.block_of(a).unwrap(), "data_path").unwrap(), post.text(post.block_of(b).unwrap(), "data_path").unwrap());
    }

    // Progress and screens (save-dealer.md 6). The pre-state is from before the dealer visit, which
    // (not the purchase) unlocked the dealer group: truck.dealer_map and truck.eshop.used_trucks; stock
    // wrote "zz.none" in the freed place. Those entries are left out of the comparison.
    let gp = |s: &GameSave| s.first("game_progress").unwrap();
    assert_eq!(g.get(gp(&g), "owned_trucks").unwrap(), post.get(gp(&post), "owned_trucks").unwrap());
    let screens = |s: &GameSave| match s.get(s.first("economy").unwrap(), "screen_access_list").unwrap() {
        Value::StrArr(a) => a.clone(),
        v => panic!("{v:?}"),
    };
    let (mut ours, stock) = (screens(&g), screens(&post));
    let skip = ["truck.eshop.used_trucks", "truck.dealer_map", "zz.none"];
    ours.retain(|s| !skip.contains(&s.as_str()));
    let stock: Vec<String> = stock.into_iter().filter(|s| !skip.contains(&s.as_str())).collect();
    assert_eq!(ours, stock);

    // Round trip of the written save.
    let doc = wts_save::from_text::to_document(&wts_save::text::to_text(&g.doc)).unwrap();
    let back = GameSave::new(doc);
    let bp = back.first("player").unwrap();
    assert_eq!(back.ids(bp, "trucks").unwrap(), vec![id]);
}
