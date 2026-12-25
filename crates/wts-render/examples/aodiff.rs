//! Debug: compares two `WTS_SSAO_DUMP` files (u32 width, u32 height, RGBA8 rows) and prints the largest and mean
//! absolute difference per channel. Usage: `aodiff A B`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (x, y) = (std::fs::read(&a[0]).expect("read A"), std::fs::read(&a[1]).expect("read B"));
    assert_eq!(x.len(), y.len(), "sizes differ");
    let mut max = [0u8; 4];
    let mut sum = [0u64; 4];
    let mut differ = 0u64;
    for (p, q) in x[8..].chunks_exact(4).zip(y[8..].chunks_exact(4)) {
        let mut any = false;
        for c in 0..4 {
            let d = p[c].abs_diff(q[c]);
            max[c] = max[c].max(d);
            sum[c] += u64::from(d);
            any |= d != 0;
        }
        differ += u64::from(any);
    }
    if std::env::var_os("GRID").is_some() {
        let w = u32::from_le_bytes(x[0..4].try_into().unwrap()) as usize;
        let h = u32::from_le_bytes(x[4..8].try_into().unwrap()) as usize;
        let mut cells = [[0u32; 8]; 6];
        for py in 0..h {
            for px in 0..w {
                let i = 8 + (py * w + px) * 4;
                if x[i..i + 4] != y[i..i + 4] {
                    cells[py * 6 / h][px * 8 / w] += 1;
                }
            }
        }
        for r in cells {
            println!("{r:?}");
        }
    }
    let n = ((x.len() - 8) / 4) as f64;
    println!("pixels {n}, differing {differ}, max abs diff (rgba, of 255) {max:?}, mean {:?}", sum.map(|s| s as f64 / n));
}
