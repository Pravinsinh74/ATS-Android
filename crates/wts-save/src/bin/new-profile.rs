//! `new-profile <profiles dir> <name>`: write a new-career profile the way the New Career screens do.
use wts_save::profile::{NewProfile, Profile};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let new = NewProfile { name: a[1].clone(), face: 10, male: true, map_path: "/map/usa.mbd".into() };
    match Profile::create(std::path::Path::new(&a[0]), &new, now) {
        Ok(p) => println!("{}", p.dir.display()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
