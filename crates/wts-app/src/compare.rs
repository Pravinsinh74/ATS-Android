//! `ots compare GAME.png OURS.png OUT.png`: the two pictures side by side
//! (game left, ours right), both scaled to the same height.

use std::path::Path;

use anyhow::{Context, Result, bail};

pub(crate) struct Rgba {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) px: Vec<u8>,
}

pub(crate) fn read(path: &Path) -> Result<Rgba> {
    let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).with_context(|| path.display().to_string())?));
    let mut r = dec.read_info()?;
    let mut buf = vec![0; r.output_buffer_size().context("png size")?];
    let info = r.next_frame(&mut buf)?;
    let (w, h) = (info.width, info.height);
    let px = match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => buf[..(w * h * 4) as usize].to_vec(),
        (png::ColorType::Rgb, png::BitDepth::Eight) => buf[..(w * h * 3) as usize].chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        other => bail!("{}: unsupported png {other:?}", path.display()),
    };
    Ok(Rgba { w, h, px })
}

/// Bilinear resize to height `h`.
fn scale(img: &Rgba, h: u32) -> Rgba {
    let w = ((img.w as f64) * h as f64 / img.h as f64).round().max(1.0) as u32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let sy = ((y as f32 + 0.5) * img.h as f32 / h as f32 - 0.5).clamp(0.0, (img.h - 1) as f32);
        let (y0, fy) = (sy.floor() as u32, sy.fract());
        let y1 = (y0 + 1).min(img.h - 1);
        for x in 0..w {
            let sx = ((x as f32 + 0.5) * img.w as f32 / w as f32 - 0.5).clamp(0.0, (img.w - 1) as f32);
            let (x0, fx) = (sx.floor() as u32, sx.fract());
            let x1 = (x0 + 1).min(img.w - 1);
            for c in 0..4 {
                let p = |xx: u32, yy: u32| f32::from(img.px[((yy * img.w + xx) * 4 + c) as usize]);
                let v = (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy;
                px[((y * w + x) * 4 + c) as usize] = v.round() as u8;
            }
        }
    }
    Rgba { w, h, px }
}

/// `wts compare GAME.png OURS.png [MORE.png ...] OUT.png`: the pictures side by side at one height.
pub fn compare(args: &[String]) -> Result<()> {
    let [inputs @ .., out] = args else { bail!("compare GAME.png OURS.png [MORE.png ...] OUT.png") };
    if inputs.len() < 2 {
        bail!("compare GAME.png OURS.png [MORE.png ...] OUT.png");
    }
    let imgs = inputs.iter().map(|p| read(Path::new(p))).collect::<Result<Vec<_>>>()?;
    let h = imgs.iter().map(|i| i.h).min().unwrap_or(0).min(1080);
    let imgs: Vec<Rgba> = imgs.iter().map(|i| scale(i, h)).collect();
    let gap = 8;
    let w = imgs.iter().map(|i| i.w).sum::<u32>() + gap * (imgs.len() as u32 - 1);
    let mut px = vec![255u8; (w * h * 4) as usize];
    let mut x0 = 0;
    for img in &imgs {
        for y in 0..h {
            let src = &img.px[(y * img.w * 4) as usize..((y + 1) * img.w * 4) as usize];
            let at = ((y * w + x0) * 4) as usize;
            px[at..at + src.len()].copy_from_slice(src);
        }
        x0 += img.w + gap;
    }
    crate::shot::write_png(Path::new(out), w, h, &px)?;
    println!("wrote {out} ({w}x{h})");
    Ok(())
}

pub(crate) fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// `ots px IMAGE x0,y0,x1,y1 ...`: mean colour of each box, as sRGB bytes and
/// as linear light, to compare a surface between the game and our render.
pub fn px(args: &[String]) -> Result<()> {
    let img = read(Path::new(args.first().context("px IMAGE x0,y0,x1,y1 ...")?))?;
    for b in &args[1..] {
        let v: Vec<u32> = b.split(',').map(str::parse).collect::<Result<_, _>>().with_context(|| format!("box {b}"))?;
        if v.len() != 4 || v[2] > img.w || v[3] > img.h || v[0] >= v[2] || v[1] >= v[3] {
            bail!("box {b}: want x0,y0,x1,y1 inside {}x{}", img.w, img.h);
        }
        let (mut s, mut lin) = ([0.0f64; 3], [0.0f64; 3]);
        for y in v[1]..v[3] {
            for x in v[0]..v[2] {
                let i = ((y * img.w + x) * 4) as usize;
                for c in 0..3 {
                    s[c] += f64::from(img.px[i + c]);
                    lin[c] += srgb_to_linear(f64::from(img.px[i + c]) / 255.0);
                }
            }
        }
        let n = f64::from((v[2] - v[0]) * (v[3] - v[1]));
        let luma = (0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]) / n;
        println!("{b}: srgb {:.0} {:.0} {:.0}  linear {:.3} {:.3} {:.3}  luma {luma:.3}", s[0] / n, s[1] / n, s[2] / n, lin[0] / n, lin[1] / n, lin[2] / n);
    }
    Ok(())
}

/// `wts diff A.png B.png [OUT.png]`: how two same-sized pictures differ, pixel
/// by pixel (largest channel difference of each pixel, 0..255). OUT shows the
/// differing pixels: grey up to 2, yellow up to 8, red above.
pub fn diff(args: &[String]) -> Result<()> {
    let [a, b, rest @ ..] = args else { bail!("diff A.png B.png [OUT.png [x,y,w,h]]") };
    let (ia, ib) = (read(Path::new(a))?, read(Path::new(b))?);
    if (ia.w, ia.h) != (ib.w, ib.h) {
        bail!("sizes differ: {}x{} and {}x{}", ia.w, ia.h, ib.w, ib.h);
    }
    let n = (ia.w * ia.h) as usize;
    let mut out = vec![0u8; n * 4];
    let (mut any, mut over2, mut over8, mut over32, mut worst, mut sum) = (0u64, 0u64, 0u64, 0u64, 0u8, 0u64);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut worst_at = (0u32, 0u32);
    for i in 0..n {
        let d = (0..3).map(|c| ia.px[i * 4 + c].abs_diff(ib.px[i * 4 + c])).max().unwrap_or(0);
        sum += u64::from(d);
        if d > worst {
            (worst, worst_at) = (d, (i as u32 % ia.w, i as u32 / ia.w));
        }
        any += u64::from(d > 0);
        over2 += u64::from(d > 2);
        over8 += u64::from(d > 8);
        over32 += u64::from(d > 32);
        if d > 2 {
            let (x, y) = (i as u32 % ia.w, i as u32 / ia.w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let colour = match d {
            0 => [0, 0, 0],
            1..=2 => [96, 96, 96],
            3..=8 => [255, 220, 0],
            _ => [255, 0, 0],
        };
        out[i * 4..i * 4 + 3].copy_from_slice(&colour);
        out[i * 4 + 3] = 255;
    }
    let pct = |v: u64| 100.0 * v as f64 / n as f64;
    println!(
        "{a} vs {b}: {}x{}; pixels that differ {any} ({:.4}%), by more than 2: {over2} ({:.4}%), more than 8: {over8} ({:.4}%), more than 32: {over32} ({:.4}%); largest difference {worst} at {},{}; mean {:.5}; box of differences over 2: {}",
        ia.w,
        ia.h,
        pct(any),
        pct(over2),
        pct(over8),
        pct(over32),
        worst_at.0,
        worst_at.1,
        sum as f64 / n as f64,
        if over2 > 0 { format!("{x0},{y0}..{x1},{y1}") } else { "none".into() }
    );
    if let Some(path) = rest.first() {
        crate::shot::write_png(Path::new(path), ia.w, ia.h, &out)?;
        println!("wrote {path}");
    }
    // OUT.png x,y,w,h: that part of A and of B side by side, four times as large.
    if let (Some(path), Some(crop)) = (rest.first(), rest.get(1)) {
        let c: Vec<u32> = crop.split(',').filter_map(|v| v.parse().ok()).collect();
        let [x, y, w, h] = c[..] else { bail!("crop is x,y,w,h") };
        if x + w > ia.w || y + h > ia.h {
            bail!("crop outside the picture");
        }
        const Z: u32 = 4;
        let (ow, oh) = ((2 * w + 1) * Z, h * Z);
        let mut side = vec![255u8; (ow * oh * 4) as usize];
        for (n, img) in [&ia, &ib].into_iter().enumerate() {
            for oy in 0..oh {
                for ox in 0..w * Z {
                    let src = (((y + oy / Z) * ia.w + x + ox / Z) * 4) as usize;
                    let dst = ((oy * ow + n as u32 * (w + 1) * Z + ox) * 4) as usize;
                    side[dst..dst + 4].copy_from_slice(&img.px[src..src + 4]);
                }
            }
        }
        let path = path.replace(".png", "-crop.png");
        crate::shot::write_png(Path::new(&path), ow, oh, &side)?;
        println!("wrote {path}");
    }
    Ok(())
}

/// Mean colour of a box in linear light.
fn box_mean(img: &Rgba, b: [u32; 4]) -> Result<[f64; 3]> {
    if b[2] > img.w || b[3] > img.h || b[0] >= b[2] || b[1] >= b[3] {
        bail!("box {b:?} is not inside {}x{}", img.w, img.h);
    }
    let mut lin = [0.0f64; 3];
    for y in b[1]..b[3] {
        for x in b[0]..b[2] {
            let i = ((y * img.w + x) * 4) as usize;
            for c in 0..3 {
                lin[c] += srgb_to_linear(f64::from(img.px[i + c]) / 255.0);
            }
        }
    }
    let n = f64::from((b[2] - b[0]) * (b[3] - b[1]));
    Ok(lin.map(|v| v / n))
}

/// Linear sRGB to CIE L*a*b* (D65).
pub(crate) fn lab(c: [f64; 3]) -> [f64; 3] {
    let x = (0.4124 * c[0] + 0.3576 * c[1] + 0.1805 * c[2]) / 0.95047;
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let z = (0.0193 * c[0] + 0.1192 * c[1] + 0.9505 * c[2]) / 1.08883;
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    [116.0 * f(y) - 16.0, 500.0 * (f(x) - f(y)), 200.0 * (f(y) - f(z))]
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// `wts regions GAME.png OURS.png name=x0,y0,x1,y1[/x0,y0,x1,y1] ...`: per named
/// region, the mean colour of the box in each picture and the colour error
/// between the two means (CIE76 delta E in L*a*b*; 2.3 is about one just
/// noticeable step). A second box after `/` is the same surface in OURS when
/// the two cameras do not line up. Regions that share a name before `.` are
/// also averaged into one line (`road.1`, `road.2` -> `road`).
pub fn regions(args: &[String]) -> Result<()> {
    let (game, ours) = (read(Path::new(args.first().context("regions GAME.png OURS.png name=box ...")?))?, read(Path::new(args.get(1).context("OURS.png")?))?);
    let mut groups: Vec<(String, f64, u32)> = Vec::new();
    println!("{:<14} {:>15} {:>15} {:>7}  {:>6} {:>6} {:>6}", "region", "game sRGB", "ours sRGB", "dE", "dL", "da", "db");
    for spec in &args[2..] {
        let (name, boxes) = spec.split_once('=').with_context(|| format!("region {spec}: want name=box"))?;
        let parse = |t: &str| -> Result<[u32; 4]> {
            let v: Vec<u32> = t.split(',').map(str::parse).collect::<Result<_, _>>().with_context(|| format!("box {t}"))?;
            <[u32; 4]>::try_from(v).map_err(|_| anyhow::anyhow!("box {t}: want x0,y0,x1,y1"))
        };
        let (a, b) = boxes.split_once('/').unwrap_or((boxes, boxes));
        let (ga, oa) = (box_mean(&game, parse(a)?)?, box_mean(&ours, parse(b)?)?);
        let (gl, ol) = (lab(ga), lab(oa));
        let d = [ol[0] - gl[0], ol[1] - gl[1], ol[2] - gl[2]];
        let de = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let s = |c: [f64; 3]| format!("{:>3.0} {:>3.0} {:>3.0}", linear_to_srgb(c[0]) * 255.0, linear_to_srgb(c[1]) * 255.0, linear_to_srgb(c[2]) * 255.0);
        println!("{name:<14} {:>15} {:>15} {de:>7.1}  {:>+6.1} {:>+6.1} {:>+6.1}", s(ga), s(oa), d[0], d[1], d[2]);
        let group = name.split('.').next().unwrap_or(name).to_string();
        match groups.iter_mut().find(|g| g.0 == group) {
            Some(g) => {
                g.1 += de;
                g.2 += 1;
            }
            None => groups.push((group, de, 1)),
        }
    }
    println!("--");
    let mut total = 0.0;
    for (name, sum, n) in &groups {
        println!("{name:<14} mean dE {:>6.1}  ({n} boxes)", sum / f64::from(*n));
        total += sum / f64::from(*n);
    }
    println!("{:<14} mean dE {:>6.1}", "all", total / groups.len().max(1) as f64);
    Ok(())
}

/// `ots diff3 A.png B.png CONTROL.png [T]`: the differences between A and B that a
/// control does not explain. CONTROL is A's own path rendered again with a change
/// that must not matter (the camera a fraction of a millimetre further on): where A
/// and CONTROL differ, the picture is not stable in A's own path (two surfaces in
/// one plane, an edge on a pixel centre). The picture is cut into 8x8 blocks; a
/// block is unstable when any of its pixels differs by more than T (default 2)
/// between A and CONTROL. Prints the A-B differences inside and outside unstable
/// blocks, and the stable blocks that differ, joined into regions with their boxes.
pub fn diff3(args: &[String]) -> Result<()> {
    let [a, b, c, rest @ ..] = args else { bail!("diff3 A.png B.png CONTROL.png [T]") };
    let t: u8 = rest.first().map(|v| v.parse()).transpose().context("T")?.unwrap_or(2);
    let (ia, ib, ic) = (read(Path::new(a))?, read(Path::new(b))?, read(Path::new(c))?);
    if (ia.w, ia.h) != (ib.w, ib.h) || (ia.w, ia.h) != (ic.w, ic.h) {
        bail!("sizes differ");
    }
    const B: u32 = 8;
    let (bw, bh) = (ia.w.div_ceil(B), ia.h.div_ceil(B));
    let d = |x: &Rgba, y: &Rgba, i: usize| (0..3).map(|k| x.px[i * 4 + k].abs_diff(y.px[i * 4 + k])).max().unwrap_or(0);
    let mut unstable = vec![false; (bw * bh) as usize];
    let mut control_over = 0u64;
    for i in 0..(ia.w * ia.h) as usize {
        if d(&ia, &ic, i) > t {
            control_over += 1;
            unstable[((i as u32 / ia.w) / B * bw + (i as u32 % ia.w) / B) as usize] = true;
        }
    }
    // Per threshold: A-B differences in unstable blocks, in stable ones.
    let levels = [0u8, 2, 8, 32];
    let mut counts = [[0u64; 2]; 4];
    let mut stable_diff = vec![0u32; (bw * bh) as usize];
    let mut worst_stable = 0u8;
    for i in 0..(ia.w * ia.h) as usize {
        let v = d(&ia, &ib, i);
        let block = ((i as u32 / ia.w) / B * bw + (i as u32 % ia.w) / B) as usize;
        for (l, level) in levels.iter().enumerate() {
            if v > *level {
                counts[l][usize::from(!unstable[block])] += 1;
            }
        }
        if v > t && !unstable[block] {
            stable_diff[block] += 1;
            worst_stable = worst_stable.max(v);
        }
    }
    let n = f64::from(ia.w * ia.h);
    println!("{a} vs {b}, control {c}: {} of {} blocks unstable in the control ({control_over} control pixels over {t})", unstable.iter().filter(|u| **u).count(), bw * bh);
    for (l, level) in levels.iter().enumerate() {
        println!("  over {level}: {} pixels ({:.4}%) in unstable blocks, {} ({:.4}%) in stable blocks", counts[l][0], 100.0 * counts[l][0] as f64 / n, counts[l][1], 100.0 * counts[l][1] as f64 / n);
    }
    // Stable blocks that differ, joined with their 8 neighbours into regions.
    let mut seen = vec![false; (bw * bh) as usize];
    let mut regions: Vec<(u64, [u32; 4])> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..(bw * bh) as usize {
        if stable_diff[start] == 0 || seen[start] {
            continue;
        }
        let (mut px, mut bx) = (0u64, [u32::MAX, u32::MAX, 0, 0]);
        seen[start] = true;
        stack.push(start as u32);
        while let Some(at) = stack.pop() {
            let (x, y) = (at % bw, at / bw);
            px += u64::from(stable_diff[at as usize]);
            bx = [bx[0].min(x * B), bx[1].min(y * B), bx[2].max(x * B + B - 1), bx[3].max(y * B + B - 1)];
            for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 {
                    continue;
                }
                let next = (ny as u32 * bw + nx as u32) as usize;
                if stable_diff[next] > 0 && !seen[next] {
                    seen[next] = true;
                    stack.push(next as u32);
                }
            }
        }
        regions.push((px, bx));
    }
    regions.sort_unstable_by(|x, y| y.0.cmp(&x.0));
    println!("  stable regions that differ by more than {t}: {}; largest difference there {worst_stable}", regions.len());
    for (px, bx) in regions.iter().take(12) {
        println!("    {px} pixels in {},{}..{},{}", bx[0], bx[1], bx[2], bx[3]);
    }
    Ok(())
}
