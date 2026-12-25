//! `save-edit <game.sii> <out-dir> [--money N] [--move dx,dz]`
//! Prints the save summary; writes `game.sii` variants into out-dir: `text/` (SiiNunit),
//! `bsii/` (plain BSII) and `scsc/` (BSII in ScsC with the original HMAC).
use wts_save::{bsii::Document, container, game::GameSave, text};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0]).unwrap();
    let d = container::decode(&raw).unwrap();
    let mut s = GameSave::new(Document::parse(&d.bytes).unwrap());
    println!("before: {:#?}", s.summary().unwrap());
    let mut i = 2;
    while i < a.len() {
        match a[i].as_str() {
            "--money" => s.set_money(a[i + 1].parse().unwrap()).unwrap(),
            "--move" => {
                let v: Vec<f64> = a[i + 1].split(',').map(|x| x.parse().unwrap()).collect();
                let mut p = s.summary().unwrap().truck.unwrap();
                p.pos[0] += v[0];
                p.pos[2] += v[1];
                s.move_truck(p).unwrap();
            }
            "--forward" => {
                // Along the truck's nose: -Z rotated by the placement quaternion.
                let m: f64 = a[i + 1].parse().unwrap();
                let mut p = s.summary().unwrap().truck.unwrap();
                let [w, x, y, z] = p.rot.map(|v| v as f64);
                let f = [-2.0 * (x * z + w * y), -2.0 * (y * z - w * x), -(1.0 - 2.0 * (x * x + y * y))];
                for k in 0..3 {
                    p.pos[k] += f[k] * m;
                }
                s.move_truck(p).unwrap();
            }
            o => panic!("unknown {o}"),
        }
        i += 2;
    }
    let after = s.summary().unwrap();
    println!("after: money {} truck {:?} trailer {:?}", after.money, after.truck, after.trailer);
    let out = std::path::Path::new(&a[1]);
    let bin = s.doc.to_bytes();
    for (sub, bytes) in [
        ("text", text::to_text(&s.doc).into_bytes()),
        ("bsii", bin.clone()),
        ("scsc", container::encode_scsc(&bin, d.scsc_header.as_ref().unwrap(), 6)),
    ] {
        std::fs::create_dir_all(out.join(sub)).unwrap();
        std::fs::write(out.join(sub).join("game.sii"), bytes).unwrap();
    }
}
