//! `sii-text <in> <out>`: writes any save (ScsC, BSII or text) as game-style text.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 2 {
        eprintln!("usage: sii-text <in> <out>");
        std::process::exit(2);
    }
    let b = std::fs::read(&a[0]).unwrap();
    let d = wts_save::container::decode(&b).unwrap();
    let t = if d.bytes.starts_with(b"BSII") {
        let doc = wts_save::bsii::Document::parse(&d.bytes).unwrap();
        let t0 = std::time::Instant::now();
        let s = wts_save::text::to_text(&doc);
        eprintln!("text in {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
        s
    } else {
        String::from_utf8_lossy(&d.bytes).into_owned()
    };
    std::fs::write(&a[1], t).unwrap();
}
