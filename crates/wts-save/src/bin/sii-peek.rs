//! Decodes saves, checks the BSII round trip, and prints a structure/unit census.
//! `--struct=<name>` also prints that structure's field types and names.
fn main() {
    let (opts, files): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let want: Vec<&str> = opts.iter().filter_map(|o| o.strip_prefix("--struct=")).collect();
    for f in files {
        let b = std::fs::read(&f).unwrap();
        let d = match wts_save::container::decode(&b) {
            Ok(d) => d,
            Err(e) => {
                println!("{f}: {e}");
                continue;
            }
        };
        print!("{f}: {:?} ", d.encoding);
        if d.bytes.starts_with(b"BSII") {
            let t = std::time::Instant::now();
            match wts_save::bsii::Document::parse(&d.bytes) {
                Ok(doc) => {
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    let same = doc.to_bytes() == d.bytes;
                    println!(
                        "v{} structs {} units {} trailer {} parse {ms:.1} ms round-trip {}",
                        doc.version,
                        doc.structs().count(),
                        doc.units().count(),
                        doc.trailer.len(),
                        if same { "EXACT" } else { "DIFFERS" }
                    );
                    for s in doc.structs().filter(|s| want.contains(&s.name.as_str())) {
                        println!("  {} (id {}):", s.name, s.id);
                        for x in &s.fields {
                            println!("    0x{:02x} {}", x.ty, x.name);
                        }
                    }
                }
                Err(e) => println!("parse error: {e}"),
            }
        } else {
            println!("text {} bytes", d.bytes.len());
        }
    }
}
