//! One of the seven stadiums replaced with a copy of another.
//!
//! A park's file has its model, sky, textures and walls. Its lights, its fog, its sun and how the
//! ball bounces are rows of tables in the game's code, one row for each park, so those are copied
//! along. What moves in a park, its sounds and its name belong to the code of its slot and stay.
//!
//! The code of three slots draws into textures of the park by their number: Mario Stadium's and
//! Peach Garden's crowd, and the lightning of Bowser Castle. A copy that has other pictures at
//! those numbers gets spare ones in front of them, which no model uses.

use std::collections::{BTreeMap, HashMap};

use anyhow::{ensure, Context, Result};

use crate::edit::edit_error;
use crate::formats::Texture;
use crate::geo::Palette;
use crate::rebase::rebuild_container;
use crate::stadiums::{self, NAMES};
use crate::store::Store;
use crate::values::{Change, Values};

/// Its panels come from its own code and props, and its game mode has less memory.
const TOY_FIELD: usize = 6;
/// Sections of a stadium file.
const GEOMETRY: [usize; 2] = [3, 4];
const TEXTURES: usize = 5;
/// The first number that a slot's code draws into.
const FIRST: usize = 2;
const C4: u8 = 8;
const C8: u8 = 9;
const RECORD: usize = 0x20;
/// The part of a texture setting that is the texture's number.
const NUMBER: u32 = 0x1FFF;

type Size = (u16, u16, u8);

/// The textures from number 2 that a slot's code changes (`updateStadiumCrowdTextures` and
/// `marioStadium_updateCrowdForCamera`, `castleLightning_updateFlash`).
fn reserved(slot: usize) -> &'static [Size] {
    const SMALL: Size = (32, 32, C4);
    match slot {
        0 | 4 => &[
            (256, 256, C8),
            (256, 512, C8),
            (256, 128, C8),
            (256, 256, C8),
            SMALL,
            SMALL,
            SMALL,
            SMALL,
            SMALL,
        ],
        1 => &[SMALL, SMALL],
        _ => &[],
    }
}

/// A table with a row for each park.
struct ByPark {
    name: &'static str,
    /// values in a park's row
    values: usize,
    /// whether the minigames have seven rows of their own behind the matches'
    minigames: bool,
}

const fn by_park(name: &'static str, values: usize, minigames: bool) -> ByPark {
    ByPark {
        name,
        values,
        minigames,
    }
}

const TABLES: [ByPark; 8] = [
    by_park("inputParams", 28, true),
    by_park("stadiumDrawSettings", 45, true),
    by_park("sunLayers", 60, true),
    by_park("ballBounceConstants", 5, false),
    by_park("stadiumHitAngleCFOffsets", 1, false),
    by_park("dugoutCoordinates", 4, false),
    by_park("stadiumFootprintsEnabled", 1, false),
    by_park("stadiumFootprintColors", 3, false),
];

/// A file's new content, by its id.
pub type NewFile = (u64, Vec<u8>);
/// New cells of a table, by its key.
pub type Edit = (String, BTreeMap<usize, Change>);

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// A texture section with spare textures before number [`FIRST`]. They are clear, and share
/// their pixels: the game copies parts of one into another.
fn with_spares(section: &[u8], textures: &[Texture], spares: &[Size]) -> Result<Vec<u8>> {
    let shift = spares.len() * RECORD;
    let at = FIRST * RECORD;
    ensure!(textures.len() > FIRST, "the park has too few textures");
    let mut out = section[..at].to_vec();
    out.resize(at + shift, 0);
    out.extend_from_slice(&section[at..]);
    out.resize(out.len().next_multiple_of(RECORD), 0);
    let most = |&(w, h, format): &Size| {
        let pixels = usize::from(w) * usize::from(h);
        if format == C4 {
            pixels / 2
        } else {
            pixels
        }
    };
    let pixels = out.len();
    let colors = pixels + spares.iter().map(most).max().unwrap_or(0);
    out.resize(colors + 512, 0);

    let count = u16::try_from(textures.len() + spares.len())?;
    put(&mut out, 0, &count.to_be_bytes());
    for (i, t) in textures.iter().enumerate() {
        let at = RECORD * (i + if i < FIRST { 0 } else { spares.len() });
        let new = |offset: usize| u32::try_from(offset + shift).map(u32::to_be_bytes);
        put(&mut out, at + 4, &new(t.data_offset)?);
        if t.tlut_offset != 0 {
            put(&mut out, at + 8, &new(t.tlut_offset)?);
        }
    }
    for (i, &(w, h, format)) in spares.iter().enumerate() {
        let at = at + i * RECORD;
        put(&mut out, at + 4, &u32::try_from(pixels)?.to_be_bytes());
        put(&mut out, at + 8, &u32::try_from(colors)?.to_be_bytes());
        put(&mut out, at + 12, &h.to_be_bytes());
        put(&mut out, at + 14, &w.to_be_bytes());
        out[at + 27] = format;
        let colors: u16 = if format == C4 { 16 } else { 256 };
        put(&mut out, at + 28, &colors.to_be_bytes());
    }
    Ok(out)
}

/// The file of a park for another slot: as it is, or with spare textures.
fn fitted(st: &Store, id: u64, slot: usize) -> Result<Vec<u8>> {
    let e = st.get(&id.to_string())?;
    let data = st.data(e)?;
    let spares = reserved(slot);
    if spares.is_empty() {
        return Ok(data.to_vec());
    }
    let info = st.info(e)?;
    let section = |i: usize| {
        let s = info.sections.get(i).context("no such section")?;
        Ok::<_, anyhow::Error>(&data[s.offset..(s.offset + s.size).min(data.len())])
    };
    let table = info.sections.get(TEXTURES).context("no textures")?;
    let textures = &table.textures;
    ensure!(!textures.is_empty(), "the park has no textures");
    let mut models = Vec::new();
    for i in GEOMETRY {
        models.push((i, Palette::read(section(i)?)?));
    }
    let states = |p: &Palette| {
        let all = p.objects.iter().flat_map(|o| &o.states);
        let used = all.filter(|s| s.id == 1).map(|s| s.setting & NUMBER);
        used.map(|n| n as usize).collect::<Vec<_>>()
    };
    let last = FIRST + spares.len();
    let free = !models
        .iter()
        .flat_map(|(_, p)| states(p))
        .any(|n| (FIRST..last).contains(&n));
    // the parks with a crowd, or a copy that has the spares already
    let same = |(t, s): (&Texture, &Size)| {
        (t.width, t.height, t.fmt) == (s.0.into(), s.1.into(), s.2.into())
    };
    let large = spares.iter().take_while(|s| s.2 == C8).count();
    let at = textures.iter().skip(FIRST);
    let fits = textures.len() > last && at.zip(&spares[..large]).all(same);
    if fits && (large > 0 || free) {
        return Ok(data.to_vec());
    }
    let mut changed = HashMap::new();
    changed.insert(TEXTURES, with_spares(section(TEXTURES)?, textures, spares)?);
    for (i, mut p) in models {
        for s in p.objects.iter_mut().flat_map(|o| &mut o.states) {
            if s.id == 1 && (s.setting & NUMBER) as usize >= FIRST {
                s.setting += spares.len() as u32;
            }
        }
        changed.insert(i, p.write()?);
    }
    rebuild_container(&data, &info.sections, &changed)
}

/// A park's file for matches, and the kinds of game it is for: 0 matches, 1 minigames, 2 practice.
pub fn match_file(st: &Store, sid: usize) -> Result<(u64, Vec<usize>)> {
    let d = stadiums::detail(st, sid)?;
    let f = d.files.first().context("this park has no file")?;
    Ok((f.entry, f.slots.clone()))
}

fn check(sid: usize) -> Result<()> {
    ensure!(sid < NAMES.len(), "no stadium {sid}");
    if sid == TOY_FIELD {
        return edit_error(
            "Toy Field can't be copied or replaced: its panels belong to the game's code.",
        );
    }
    Ok(())
}

/// The cells of `slot`'s rows where `new` gives another value. It gets the table, the row that
/// would be copied and the cell in it.
fn rows(
    st: &Store,
    slot: usize,
    from: usize,
    new: impl Fn(&crate::values::Table, usize, usize) -> Option<f64>,
) -> Result<Vec<Edit>> {
    let v = Values::open(&st.game, &st.layout)?;
    let (_, modes) = match_file(st, slot)?;
    let mut out = Vec::new();
    for t in &TABLES {
        let key = v.key_of(t.name).with_context(|| {
            format!(
                "this game's table {} wasn't found, so the park's light and ball can't be copied",
                t.name
            )
        })?;
        let table = v.table(&key)?;
        let parks = NAMES.len() * t.values;
        // the European version has a second set for 50 Hz
        let sets = if t.minigames {
            1
        } else {
            (table.values.len() / parks).max(1)
        };
        let games = modes.iter().filter(|m| **m == 0 || t.minigames && **m == 1);
        let mut edit = BTreeMap::new();
        for set in 0..sets {
            for game in games.clone() {
                let row = (set * NAMES.len() + from) * t.values;
                let at = ((set + game) * NAMES.len() + slot) * t.values;
                for i in 0..t.values {
                    let (Some(want), Some(now)) =
                        (new(&table, row + i, at + i), table.values.get(at + i))
                    else {
                        continue;
                    };
                    if now.as_f64() != Some(want) {
                        edit.insert(at + i, Change::Num(want));
                    }
                }
            }
        }
        if edit.is_empty() {
            continue;
        }
        if let Some(why) = &table.why_not {
            return edit_error(format!("{} can't be changed: {why}", t.name));
        }
        out.push((key, edit));
    }
    Ok(out)
}

/// The file for matches that makes `slot` a copy of `from` as it is now.
pub fn file(st: &Store, slot: usize, from: usize) -> Result<NewFile> {
    check(slot)?;
    check(from)?;
    ensure!(slot != from, "a park can't be replaced with itself");
    let data = fitted(st, match_file(st, from)?.0, slot)?;
    Ok((match_file(st, slot)?.0, data))
}

/// The values that go with it.
pub fn values(st: &Store, slot: usize, from: usize) -> Result<Vec<Edit>> {
    check(slot)?;
    check(from)?;
    rows(st, slot, from, |t, row, _| t.values.get(row)?.as_f64())
}

/// The values that a copy changed, as the original game has them.
pub fn original_values(st: &Store, slot: usize) -> Result<Vec<Edit>> {
    check(slot)?;
    rows(st, slot, slot, |t, _, at| t.original.get(at)?.as_f64())
}

/// Writes the values.
pub fn write(st: &Store, edits: &[Edit]) -> Result<()> {
    for (key, e) in edits {
        // opened again each time: two tables can be in one source file
        Values::open(&st.game, &st.layout)?.save(key, e)?;
    }
    Ok(())
}
