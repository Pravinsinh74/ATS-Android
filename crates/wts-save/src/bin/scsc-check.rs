//! For each file: does re-wrapping the decoded inner bytes reproduce the file? Tries zlib levels
//! and reports the first differing byte at the default level.
fn main() {
    for f in std::env::args().skip(1) {
        let b = std::fs::read(&f).unwrap();
        let d = wts_save::container::decode(&b).unwrap();
        let Some(h) = d.scsc_header else { continue };
        let hit: Vec<u32> = (0..=9).filter(|&l| wts_save::container::encode_scsc(&d.bytes, &h, l) == b).collect();
        let l6 = wts_save::container::encode_scsc(&d.bytes, &h, 6);
        let first = l6.iter().zip(&b).position(|(a, c)| a != c);
        println!("{f}: exact at levels {hit:?} (len {} vs {}), first diff {first:?}", l6.len(), b.len());
    }
}
