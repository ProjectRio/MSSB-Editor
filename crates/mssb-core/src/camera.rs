//! The camera moves of the game's scenes (`camera_data_sets.dat`).
//!
//! The file starts with where each move is, up to a 0. A move has a few channels, each with its
//! keys, and the game mixes the two keys around a frame (`camMotion_evalTrack` in the decomp).
//!
//! ```text
//! move: u32, u16 frames, s16 channels, u32 time table at, u32 channel at[channels]
//! channel: s16 parent, u16, u16 keys, u8 kind, u8 flags, s32 the channel it looks at, the keys
//! key: u16 frame, u16, f32 position[3], then by kind:
//!      0, a point to look at (52 bytes): f32 angles[3], scale[3], three more
//!      1, a camera (56 bytes): f32 angles[3], scale[3], f32, field of view, f32
//!      2, a camera that looks at a channel (48 bytes): f32 roll, scale[3], f32, field of view, f32
//! ```
//!
//! Heights are stored upside down. Angles are in radians.

use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Move {
    pub frames: u16,
    pub eye: Vec<Key>,
    /// The point it looks at. Empty for a camera that has angles instead.
    pub target: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Key {
    pub frame: u16,
    pub pos: [f32; 3],
    /// Field of view in radians, of a camera.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fov: Option<f32>,
    /// Yaw and pitch in radians, of a camera without a target. Yaw 0 looks along x, and a
    /// quarter turn along z.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<[f32; 2]>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u16(&self, at: usize) -> Result<u16> {
        let b = self.0.get(at..at + 2).context("it ends early")?;
        Ok(u16::from_be_bytes(b.try_into()?))
    }
    fn u32(&self, at: usize) -> Result<usize> {
        let b = self.0.get(at..at + 4).context("it ends early")?;
        Ok(u32::from_be_bytes(b.try_into()?) as usize)
    }
    fn f32(&self, at: usize) -> Result<f32> {
        let v = f32::from_bits(self.u32(at)? as u32);
        ensure!(v.is_finite(), "a number in it is not one");
        Ok(v)
    }
}

const POINT: u8 = 0;
const CAMERA: u8 = 1;
const AIMED: u8 = 2;

struct Channel {
    kind: u8,
    looks_at: usize,
    keys: Vec<Key>,
}

fn channel(r: &Reader, at: usize) -> Result<Channel> {
    let kind = *r.0.get(at + 6).context("it ends early")?;
    let (size, fov) = match kind {
        POINT => (52, None),
        CAMERA => (56, Some(0x2C)),
        AIMED => (48, Some(0x24)),
        _ => bail!("a channel of an unknown kind"),
    };
    let count = usize::from(r.u16(at + 4)?);
    ensure!(count > 0, "a channel has no keys");
    let keys = (0..count)
        .map(|k| {
            let at = at + 12 + k * size;
            Ok(Key {
                frame: r.u16(at)?,
                pos: [r.f32(at + 4)?, -r.f32(at + 8)?, r.f32(at + 12)?],
                fov: fov.map(|f| r.f32(at + f)).transpose()?,
                angles: match kind {
                    // the game's own yaw and pitch
                    CAMERA => Some([
                        std::f32::consts::FRAC_PI_2 - r.f32(at + 0x14)?,
                        r.f32(at + 0x10)? - std::f32::consts::FRAC_PI_2,
                    ]),
                    _ => None,
                },
            })
        })
        .collect::<Result<_>>()?;
    Ok(Channel {
        kind,
        looks_at: r.u32(at + 8)?,
        keys,
    })
}

/// Every move in the file, in the order the game counts them.
pub fn read(data: &[u8]) -> Result<Vec<Move>> {
    let r = Reader(data);
    let mut starts = Vec::new();
    loop {
        match r.u32(starts.len() * 4)? {
            0 => break,
            at => starts.push(at),
        }
    }
    ensure!(!starts.is_empty(), "it has no moves");
    let table = starts.len() * 4;
    starts
        .iter()
        .enumerate()
        .map(|(n, &at)| {
            ensure!(at > table, "move {n} starts in the table");
            let channels = (0..usize::from(r.u16(at + 6)?))
                .map(|c| channel(&r, at + r.u32(at + 12 + c * 4)?))
                .collect::<Result<Vec<_>>>()
                .with_context(|| format!("move {n}"))?;
            let camera = channels.first().context("a move without a camera")?;
            let target = match camera.kind {
                AIMED => {
                    let at = channels.get(camera.looks_at);
                    at.context("a camera that looks at nothing")?.keys.clone()
                }
                CAMERA => Vec::new(),
                _ => bail!("move {n} has no camera"),
            };
            Ok(Move {
                frames: r.u16(at + 4)?,
                eye: camera.keys.clone(),
                target,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_camera_with_its_target() {
        let mut d = vec![0u8; 8];
        d[3] = 8;
        let word = |d: &mut Vec<u8>, v: u32| d.extend(v.to_be_bytes());
        // 60 frames and two channels
        for v in [0, 60 << 16 | 2, 0, 20, 80] {
            word(&mut d, v);
        }
        // the camera: one key at 1, 2, 3 that looks at channel 1
        for v in [0xFFFF_0000, 0x0001_0201, 1, 0] {
            word(&mut d, v);
        }
        for v in [1.0f32, -2.0, 3.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.5, 0.0, 0.0] {
            word(&mut d, v.to_bits());
        }
        assert_eq!(d.len(), 8 + 80);
        for v in [0xFFFF_0000, 0x0001_0001, 0, 5 << 16] {
            word(&mut d, v);
        }
        for v in [4.0f32, 0.0, 6.0] {
            word(&mut d, v.to_bits());
        }
        let m = &read(&d).unwrap()[0];
        assert_eq!((m.frames, m.eye[0].pos), (60, [1.0, 2.0, 3.0]));
        assert_eq!(m.eye[0].fov, Some(0.5));
        assert_eq!((m.target[0].frame, m.target[0].pos[2]), (5, 6.0));
        d.truncate(40);
        assert!(read(&d).is_err());
        assert!(read(&[0; 8]).is_err());
    }
}
