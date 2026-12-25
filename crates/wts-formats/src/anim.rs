//! Skeletal animation clips (`.pma`, versions 3, 4 and 5): for each frame a
//! time and, for each animated bone, a local pose (rotation, translation,
//! scale) relative to the bone's parent.
//!
//! Source (public): mwl4's ConverterPIX, `structs/pma_0x03.h`, `pma_0x04.h`,
//! `pma_0x05.h` (header layouts, `pma_frame_t`: scale orientation, rotation,
//! translation, scale; 56 bytes) and `model/animation.cpp` (frames are stored
//! frame by frame, every bone of one frame together; one length per frame (in
//! the stock files each is the frame's duration, 1/30 s, not a running time); the
//! bone list is one byte per bone; the movement track is one vector per frame
//! when flag bit 1 is set). Quaternions are stored w x y z, as in the `.pmg`.

use anyhow::{Context, Result, bail, ensure};

use crate::vfs::Vfs;

const KEY: usize = 56;
/// Header flag: the clip carries a movement track (ConverterPIX `pma_flags_t::movement`).
pub const FLAG_MOVEMENT: u16 = 1 << 1;

/// One bone's local pose in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    /// Scale orientation (x, y, z, w).
    pub scale_orient: [f32; 4],
    /// Rotation (x, y, z, w).
    pub rotation: [f32; 4],
    pub translation: [f32; 3],
    pub scale: [f32; 3],
}

/// One clip.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clip {
    pub version: u32,
    pub flags: u16,
    /// Version 3 only: the clip's name token.
    pub name: u64,
    /// Versions 4 and 5: hash of the skeleton file name.
    pub skeleton_hash: u64,
    /// Version 5 only: bounding sphere (centre, radius) and box (min, max), ten floats.
    pub bounds: [f32; 10],
    /// Seconds.
    pub length: f32,
    /// Seconds each frame lasts, one per frame.
    pub times: Vec<f32>,
    /// The skeleton bone each track moves.
    pub bones: Vec<u8>,
    /// `keys[frame * bones.len() + track]`.
    pub keys: Vec<Key>,
    /// One per frame when the movement flag is set.
    pub movement: Vec<[f32; 3]>,
}

fn at<const N: usize>(b: &[u8], o: usize) -> Result<[u8; N]> {
    Ok(b.get(o..o + N).with_context(|| format!("pma cut short at {o:#x}"))?.try_into()?)
}
fn u32_at(b: &[u8], o: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(at(b, o)?))
}
fn f32_at(b: &[u8], o: usize) -> Result<f32> {
    Ok(f32::from_le_bytes(at(b, o)?))
}
fn f32s<const N: usize>(b: &[u8], o: usize) -> Result<[f32; N]> {
    let mut out = [0.0; N];
    for (k, v) in out.iter_mut().enumerate() {
        *v = f32_at(b, o + 4 * k)?;
    }
    Ok(out)
}

impl Clip {
    pub fn parse(b: &[u8]) -> Result<Self> {
        let version = u32_at(b, 0)?;
        let mut c = Clip { version, ..Default::default() };
        // Where the fields after the version sit: frames, flags, bone count, then the tail
        // (length and five offsets).
        let (counts, tail) = match version {
            3 => {
                c.name = u64::from_le_bytes(at(b, 4)?);
                (12, 20)
            }
            4 => {
                c.skeleton_hash = u64::from_le_bytes(at(b, 12)?);
                (4, 20)
            }
            5 => {
                c.skeleton_hash = u64::from_le_bytes(at(b, 12)?);
                c.bounds = f32s(b, 20)?;
                (4, 60)
            }
            v => bail!("pma version {v}"),
        };
        let frames = u16::from_le_bytes(at(b, counts)?) as usize;
        c.flags = u16::from_le_bytes(at(b, counts + 2)?);
        let bones = u32_at(b, counts + 4)? as usize;
        c.length = f32_at(b, tail)?;
        let off = |k: usize| u32_at(b, tail + 4 + 4 * k).map(|v| v as usize);
        let (times_at, bones_at, keys_at, move_at) = (off(0)?, off(1)?, off(2)?, off(3)?);
        ensure!(keys_at + frames * bones * KEY <= b.len(), "pma keys out of range ({frames} frames, {bones} bones)");
        for f in 0..frames {
            c.times.push(f32_at(b, times_at + 4 * f)?);
        }
        c.bones = b.get(bones_at..bones_at + bones).context("pma bone list out of range")?.to_vec();
        for k in 0..frames * bones {
            let o = keys_at + k * KEY;
            let (s, r): ([f32; 4], [f32; 4]) = (f32s(b, o)?, f32s(b, o + 16)?);
            c.keys.push(Key { scale_orient: [s[1], s[2], s[3], s[0]], rotation: [r[1], r[2], r[3], r[0]], translation: f32s(b, o + 32)?, scale: f32s(b, o + 44)? });
        }
        if c.flags & FLAG_MOVEMENT != 0 {
            for f in 0..frames {
                c.movement.push(f32s(b, move_at + 12 * f)?);
            }
        }
        Ok(c)
    }

    pub fn load(vfs: &Vfs, path: &str) -> Result<Self> {
        let path = path.trim_start_matches('/');
        Self::parse(&vfs.read(path).with_context(|| path.to_string())?).with_context(|| path.to_string())
    }

    pub fn frames(&self) -> usize {
        self.times.len()
    }

    /// The key of `track` in `frame`.
    pub fn key(&self, frame: usize, track: usize) -> &Key {
        &self.keys[frame * self.bones.len() + track]
    }

    /// The two frames around `at` and how far between them. `at` runs from 0 (first frame)
    /// to 1 (last frame); the stock clips have frames of equal length.
    pub fn around(&self, at: f32) -> (usize, usize, f32) {
        let n = self.times.len();
        if n < 2 {
            return (0, 0, 0.0);
        }
        let x = at.clamp(0.0, 1.0) * (n - 1) as f32;
        let a = (x as usize).min(n - 2);
        (a, a + 1, x - a as f32)
    }

    /// The file again, laid out as the stock files are: header, frame lengths, bone list,
    /// keys, movement. Both movement offsets are written whether or not the track exists
    /// (the rotation one points past a movement track's worth of bytes).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(self.version.to_le_bytes());
        if self.version == 3 {
            b.extend(self.name.to_le_bytes());
        }
        b.extend((self.times.len() as u16).to_le_bytes());
        b.extend(self.flags.to_le_bytes());
        b.extend((self.bones.len() as u32).to_le_bytes());
        if self.version >= 4 {
            b.extend(self.skeleton_hash.to_le_bytes());
        }
        if self.version == 5 {
            self.bounds.iter().for_each(|v| b.extend(v.to_le_bytes()));
        }
        b.extend(self.length.to_le_bytes());
        let head = b.len() + 20;
        let times_at = head;
        let bones_at = times_at + 4 * self.times.len();
        let keys_at = bones_at + self.bones.len();
        let move_at = keys_at + self.keys.len() * KEY;
        for o in [times_at, bones_at, keys_at, move_at, move_at + 12 * self.times.len()].map(|o| o as i32) {
            b.extend(o.to_le_bytes());
        }
        self.times.iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend(&self.bones);
        for k in &self.keys {
            let (s, r) = (k.scale_orient, k.rotation);
            for v in [s[3], s[0], s[1], s[2], r[3], r[0], r[1], r[2]].iter().chain(&k.translation).chain(&k.scale) {
                b.extend(v.to_le_bytes());
            }
        }
        self.movement.iter().flatten().for_each(|v| b.extend(v.to_le_bytes()));
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        let key = |n: f32| Key { scale_orient: [0.0, 0.0, 0.0, 1.0], rotation: [0.0, n.sin(), 0.0, n.cos()], translation: [n, 2.0, 3.0], scale: [1.0; 3] };
        Clip { version: 5, flags: FLAG_MOVEMENT, skeleton_hash: 77, length: 1.0, times: vec![0.0, 0.5, 1.0], bones: vec![4, 9, 2], keys: (0..9).map(|k| key(k as f32)).collect(), movement: vec![[0.0; 3], [0.0, 0.0, 1.0], [0.0, 0.0, 2.0]], ..Default::default() }
    }

    #[test]
    fn made_up_clip_survives_a_round_trip() {
        for version in [3, 4, 5] {
            let mut c = clip();
            c.version = version;
            if version == 3 {
                (c.name, c.skeleton_hash) = (5, 0);
            }
            assert_eq!(Clip::parse(&c.to_bytes()).unwrap(), c, "version {version}");
        }
    }

    #[test]
    fn around_picks_the_frames_either_side() {
        let c = clip();
        assert_eq!(c.around(-1.0), (0, 1, 0.0));
        assert_eq!(c.around(0.75), (1, 2, 0.5));
        assert_eq!(c.around(9.0), (1, 2, 1.0));
    }
}
