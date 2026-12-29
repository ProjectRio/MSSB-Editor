//! Pose tracks: which of a model's shapes to show at which frame, for each animation.
//!
//! A character's hands, gloves and face have several shapes (see `morph.rs`). While an animation
//! plays, a track goes from one shape to the next (`updateMorphTrack` and `selectMorphTrack` in
//! the decomp). A character has one file of tracks for its hands at bat, one for the throwing
//! hand and one for the glove, and another one for its face.
//!
//! ```text
//! 0x00 u32 tracks, u32 track table at, u32 list table at, u32 lists, u32 length of each list
//! track table: u32 track at
//! track: u16 frames, u16 keys, then the keys
//! key: u16 flags and frame, u8 weight in percent, u8 shape
//! list table: u32 list at
//! list: s8 track by animation, -1 for none
//! ```
//!
//! There are six lists, one for each kind of animation, in the order of `KINDS`. A file in the
//! game without the length of the lists is of an older layout: its tracks can still be read.

use anyhow::{ensure, Context, Result};
use serde::Serialize;

/// The kinds of animation, in the order of a file's lists.
pub const KINDS: [&str; 6] = [
    "batting", "running", "fielding", "pitching", "catching", "menus",
];

const WEIGHTED: u16 = 0x8000;
const HOLD: u16 = 0x4000;
const GRIP: u16 = 0x2000;
const TIME: u16 = 0x0FFF;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Key {
    pub frame: u16,
    pub shape: u8,
    /// Percent of this shape, mixed with the other key's. Whole when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u8>,
    /// The shape before stays until this key, with no mix in between.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hold: bool,
    /// The hand has hold of something from this key on (`updateSpecialBatAttach` in the decomp).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub grip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Track {
    pub frames: u16,
    pub keys: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tracks {
    pub tracks: Vec<Track>,
    /// By kind of animation: the track of each animation. Empty in a file of the older layout.
    pub lists: Vec<Vec<Option<usize>>>,
    /// How many animations ask for a track that isn't in the file. Ten of the game's files for
    /// the glove have one track and lists for two.
    pub absent: usize,
}

fn word(d: &[u8], at: usize) -> Result<usize> {
    let b = d.get(at..at + 4).context("it ends early")?;
    Ok(u32::from_be_bytes(b.try_into()?) as usize)
}

fn half(d: &[u8], at: usize) -> Result<u16> {
    let b = d.get(at..at + 2).context("it ends early")?;
    Ok(u16::from_be_bytes(b.try_into()?))
}

impl Tracks {
    pub fn read(d: &[u8]) -> Result<Tracks> {
        let (count, table) = (word(d, 0)?, word(d, 4)?);
        ensure!((1..=127).contains(&count), "it has no tracks");
        // the older layout has no lists' lengths, so its track table comes right after
        let older = table == 0x0C;
        ensure!(older || table == 0x28, "the table of tracks is elsewhere");
        let mut tracks = Vec::with_capacity(count);
        for i in 0..count {
            let at = word(d, table + i * 4)?;
            ensure!(at >= table + count * 4, "a track starts in the table");
            let (frames, keys) = (half(d, at)?, usize::from(half(d, at + 2)?));
            ensure!(keys > 0, "a track has no keys");
            let keys = (0..keys)
                .map(|k| {
                    let at = at + 4 + k * 4;
                    let flags = half(d, at)?;
                    let end = half(d, at + 2)?.to_be_bytes();
                    Ok(Key {
                        frame: flags & TIME,
                        shape: end[1],
                        weight: (flags & WEIGHTED != 0).then_some(end[0]),
                        hold: flags & HOLD != 0,
                        grip: flags & GRIP != 0,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            ensure!(
                keys.windows(2).all(|k| k[0].frame <= k[1].frame),
                "the keys are out of order"
            );
            ensure!(
                keys.iter().all(|k| k.frame <= frames),
                "a key is after the end"
            );
            tracks.push(Track { frames, keys });
        }
        let mut lists = Vec::new();
        let mut absent = 0;
        if !older {
            ensure!(word(d, 12)? == KINDS.len(), "it has other lists");
            let at = word(d, 8)?;
            for i in 0..KINDS.len() {
                let (from, len) = (word(d, at + i * 4)?, word(d, 16 + i * 4)?);
                let end = from.checked_add(len).context("a list is too long")?;
                let list = d.get(from..end).context("a list is too long")?;
                let list = list.iter().map(|&t| usize::try_from(t as i8).ok());
                let list: Vec<Option<usize>> = list.collect();
                absent += list.iter().flatten().filter(|&&t| t >= count).count();
                lists.push(list.into_iter().map(|t| t.filter(|&t| t < count)).collect());
            }
        }
        Ok(Tracks {
            tracks,
            lists,
            absent,
        })
    }

    /// The highest shape that a track shows.
    pub fn shapes(&self) -> usize {
        let keys = self.tracks.iter().flat_map(|t| &t.keys);
        keys.map(|k| usize::from(k.shape)).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Vec<u8> {
        let mut d = Vec::new();
        let mut put = |v: &[u32]| v.iter().for_each(|v| d.extend(v.to_be_bytes()));
        put(&[1, 0x28, 0x38, 6]);
        put(&[2, 1, 1, 1, 1, 1]);
        put(&[0x2C]);
        // 40 frames: shape 0, half of shape 2 at 10, and shape 1 at once at 20
        d.extend([0, 40, 0, 3, 0, 0, 0, 0, 0x80, 10, 50, 2, 0x40, 20, 0, 1]);
        d.truncate(0x3C);
        // the list table and the lists
        d[8..12].copy_from_slice(&0x3Cu32.to_be_bytes());
        for i in 0..6u32 {
            d.extend((0x54 + if i == 0 { 0 } else { i + 1 }).to_be_bytes());
        }
        d.extend([0, 0xFF, 0, 0, 0, 0, 0xFF]);
        d
    }

    #[test]
    fn reads_tracks_and_lists() {
        let t = Tracks::read(&file()).unwrap();
        assert_eq!(t.tracks[0].frames, 40);
        assert_eq!(t.tracks[0].keys[1].weight, Some(50));
        assert!(t.tracks[0].keys[2].hold);
        assert_eq!(t.shapes(), 2);
        assert_eq!(t.lists[0], [Some(0), None]);
        assert_eq!(t.lists[5], [None]);
    }

    #[test]
    fn refuses_other_data() {
        assert!(Tracks::read(&[]).is_err());
        assert!(Tracks::read(&[0; 64]).is_err());
        let mut d = file();
        d[0x54] = 1;
        let t = Tracks::read(&d).unwrap();
        assert_eq!((t.absent, t.lists[0][0]), (1, None));
        d = file();
        d.truncate(0x50);
        assert!(Tracks::read(&d).is_err());
    }
}
