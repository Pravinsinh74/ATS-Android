//! Euro Truck Simulator 2 through the same readers as ATS.
//!
//! Each test reads the local install at test time (`WTS_GAME_ETS2`, else the
//! default Steam path) and keeps nothing from it. Without an install the test
//! says so and passes.

use std::path::PathBuf;

use wts_formats::texture::Format;
use wts_formats::vfs::Vfs;

fn ets2() -> Option<Vfs> {
    let game = std::env::var_os("WTS_GAME_ETS2").map_or_else(|| PathBuf::from("F:/Steam/steamapps/common/Euro Truck Simulator 2"), PathBuf::from);
    let vfs = Vfs::open(&game).ok();
    if vfs.is_none() {
        eprintln!("no ETS2 install at {}: test skipped", game.display());
    }
    vfs
}

/// ETS2 has ground textures stored as one 8-bit channel (DXGI 61), which ATS
/// never uses. They come out as gray RGBA8.
#[test]
fn single_channel_texture_reads_as_gray() {
    let Some(vfs) = ets2() else { return };
    let mut seen = 0;
    for tobj in ["/prefab/heavy_factory/ground.tobj", "/prefab/hotel/ground_002.tobj", "/prefab/light_factory/ground.tobj"] {
        if !vfs.contains(tobj) {
            continue;
        }
        seen += 1;
        let t = vfs.texture(tobj, 16384).unwrap_or_else(|e| panic!("{tobj}: {e:#}"));
        assert_eq!(t.format, Format::Rgba8, "{tobj}");
        assert_eq!(t.mips[0].len(), (t.width * t.height * 4) as usize, "{tobj}: top level is tight RGBA8");
        assert!(t.mips[0].chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255), "{tobj}: gray with full alpha");
        let (lo, hi) = t.mips[0].chunks_exact(4).fold((255u8, 0u8), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
        assert!(hi > lo, "{tobj}: the picture is not one flat value ({lo}..{hi})");
    }
    if seen == 0 {
        eprintln!("this ETS2 version has none of the known single-channel textures: nothing checked");
    }
}

/// Every sector file of `map/europe` parses and writes back byte for byte,
/// every definition file gives units, and every prefab descriptor parses.
#[test]
fn europe_map_goes_through_every_reader() {
    let Some(vfs) = ets2() else { return };
    let c = wts_formats::stock::check_map(&vfs, "europe");
    assert!(c.sectors.files_passed > 1000, "only {} sector files found", c.sectors.files_passed);
    assert_eq!(c.sectors.files_failed, 0, "{:#?}", &c.sectors.failures[..c.sectors.failures.len().min(5)]);
    assert!(c.def_empty.is_empty(), "definition files not read: {:?}", c.def_empty);
    assert!(c.ppd_total > 1000 && c.ppd_failed.is_empty(), "prefab descriptors: {:?}", &c.ppd_failed[..c.ppd_failed.len().min(5)]);
}

/// A few ETS2 truck normal maps hold two 16-bit channels (DXGI 35). They are
/// narrowed to RGBA8: x and y in red and green, blue and alpha full.
#[test]
fn two_channel_16_bit_normal_map_reads() {
    let Some(vfs) = ets2() else { return };
    let tobj = "/vehicle/truck/mercedes_actros_2014/carpaint_normal.tobj";
    if !vfs.contains(tobj) {
        eprintln!("{tobj} is not in this ETS2 version: nothing checked");
        return;
    }
    let t = vfs.texture(tobj, 16384).unwrap_or_else(|e| panic!("{tobj}: {e:#}"));
    assert_eq!(t.format, Format::Rgba8);
    assert_eq!(t.mips[0].len(), (t.width * t.height * 4) as usize);
    assert!(t.mips[0].chunks_exact(4).all(|p| p[2] == 255 && p[3] == 255), "blue and alpha are filled");
    // A tangent-space normal map averages near the middle value in x and y.
    let n = (t.width * t.height) as u64;
    let mean = |c: usize| t.mips[0].chunks_exact(4).map(|p| u64::from(p[c])).sum::<u64>() / n;
    assert!((96..160).contains(&mean(0)) && (96..160).contains(&mean(1)), "mean x {} y {}", mean(0), mean(1));
}
