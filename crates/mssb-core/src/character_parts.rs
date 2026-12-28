//! What a character's page edits besides files: sizes, running and batting numbers from the
//! game's tables, stats, and the name and profile from its text.
//!
//! The tables have a row for each of the 54 slots, so each colour has numbers of its own. Those
//! with a row for each of the 32 characters hold for all colours. [`FIELDS`] says which.

use std::collections::BTreeMap;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

use crate::chars;
use crate::disc::sha1_hex;
use crate::edit::edit_error;
use crate::index::Entry;
use crate::park_copy::Edit;
use crate::park_parts::Can;
use crate::presets;
use crate::resident;
use crate::roster::{character_ids, Character, NoCharacter};
use crate::store::Store;
use crate::text::{self, Script};
use crate::together::Change as FileChange;
use crate::values::{Change, Table, Values};

const MENU_TEXT: &str = "text/menus.dat";
const RECORDS_TEXT: &str = "text/records.dat";
/// TEXT_RECORDS_CHARACTER_PROFILE_BASE in the decomp: a string for each of the 32 characters.
const PROFILES: usize = 0x217;

/// Whose row of a table it is.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    /// Each colour has its own.
    Slot,
    /// One for the character, whatever its colour.
    Character,
}

struct Def {
    id: &'static str,
    /// Where it is in the list of the page.
    item: &'static str,
    head: &'static str,
    label: &'static str,
    unit: &'static str,
    table: &'static str,
    /// The numbers of a row, and which of them it is.
    of: (usize, usize),
    row: Row,
    min: f64,
    max: f64,
    step: f64,
    /// The page has the table's number times this.
    times: f64,
}

const FRAMES: Def = Def {
    id: "",
    item: "",
    head: "",
    label: "",
    unit: "frames",
    table: "",
    of: (1, 0),
    row: Row::Slot,
    min: 0.0,
    max: 255.0,
    step: 1.0,
    times: 1.0,
};
const METRES: Def = Def {
    unit: "m",
    min: 0.0,
    max: 20.0,
    step: 0.05,
    times: 0.01,
    ..FRAMES
};
/// The most that a byte of centimetres holds.
const PITCH: Def = Def {
    item: "size",
    head: "Size to a pitch",
    table: "hitByPitchHitboxes",
    row: Row::Character,
    max: 2.55,
    ..METRES
};
const CATCH: Def = Def {
    item: "size",
    head: "Reach to a ball",
    table: "FielderHitboxConsts",
    ..METRES
};
const BOX: Def = Def {
    item: "batting",
    head: "In the batter's box",
    table: "BatterHitbox",
    min: -5.0,
    max: 5.0,
    times: 1.0,
    ..METRES
};
const SLIDE: Def = Def {
    item: "running",
    head: "Sliding",
    table: "runnerCharConsts",
    ..FRAMES
};

/// What the code does with each is from the decomp: `charSizeMultipliers` in model.c and
/// roster_init.c, `FielderHitboxConsts` in roster_init.c and fielder.c, `hitByPitchHitboxes` in
/// pitcher.c, `BatterHitbox` and `ChargePowerConstants` in batter.c, the rest in runner.c,
/// animation_dispatch.c and fielder_ai.c.
static FIELDS: &[Def] = &[
    Def {
        id: "size-match",
        item: "size",
        head: "How large it is drawn",
        label: "In a match",
        unit: "times",
        table: "charSizeMultipliers",
        of: (2, 0),
        min: 0.1,
        max: 5.0,
        step: 0.01,
        ..FRAMES
    },
    Def {
        id: "size-select",
        item: "size",
        head: "How large it is drawn",
        label: "Picking for minigames, practice",
        unit: "times",
        table: "charSizeMultipliers",
        of: (2, 1),
        min: 0.1,
        max: 5.0,
        step: 0.01,
        ..FRAMES
    },
    Def {
        id: "height",
        item: "size",
        head: "How large it is drawn",
        label: "Height",
        table: "characterHeightsCm",
        min: 0.1,
        ..METRES
    },
    Def {
        id: "reach",
        label: "Catching a hit or throw",
        of: (8, 0),
        ..CATCH
    },
    Def {
        id: "reach-loose",
        label: "Picking up a loose ball",
        of: (8, 1),
        ..CATCH
    },
    Def {
        id: "reach-up",
        label: "Highest ball",
        of: (8, 3),
        ..CATCH
    },
    Def {
        id: "reach-dive",
        label: "Diving",
        of: (8, 6),
        ..CATCH
    },
    Def {
        id: "reach-dive-up",
        label: "Highest ball to dive for",
        of: (8, 7),
        ..CATCH
    },
    Def {
        id: "pitch-far",
        label: "Toward the pitcher",
        of: (3, 0),
        ..PITCH
    },
    Def {
        id: "pitch-near",
        label: "Toward the plate",
        of: (3, 1),
        ..PITCH
    },
    Def {
        id: "pitch-back",
        label: "Away from the plate",
        of: (3, 2),
        ..PITCH
    },
    Def {
        id: "charge-full",
        item: "batting",
        head: "Charging a swing",
        label: "Full after",
        table: "ChargePowerConstants",
        of: (2, 0),
        min: 1.0,
        ..FRAMES
    },
    Def {
        id: "charge-drops",
        item: "batting",
        head: "Charging a swing",
        label: "Weaker after",
        table: "ChargePowerConstants",
        of: (2, 1),
        min: 1.0,
        ..FRAMES
    },
    Def {
        id: "box-near",
        label: "Farthest to one side",
        max: -0.01,
        of: (9, 0),
        ..BOX
    },
    Def {
        id: "box-far",
        label: "Farthest to the other",
        min: 0.01,
        of: (9, 1),
        ..BOX
    },
    Def {
        id: "box-back",
        label: "Farthest back",
        of: (9, 2),
        ..BOX
    },
    Def {
        id: "box-front",
        label: "Farthest forward",
        of: (9, 3),
        ..BOX
    },
    Def {
        id: "box-speed",
        label: "Speed",
        unit: "m a frame",
        min: 0.0,
        max: 1.0,
        step: 0.01,
        of: (9, 6),
        ..BOX
    },
    Def {
        id: "slide-near",
        label: "Slides from at least",
        of: (5, 0),
        ..SLIDE
    },
    Def {
        id: "slide-far",
        label: "Slides from at most",
        of: (5, 1),
        ..SLIDE
    },
    Def {
        id: "slide-long",
        label: "A slide takes",
        of: (5, 2),
        min: 1.0,
        ..SLIDE
    },
    Def {
        id: "slide-up",
        label: "Getting up takes",
        of: (5, 3),
        ..SLIDE
    },
    Def {
        id: "slide-home",
        label: "Sliding home or diving back takes",
        of: (5, 4),
        min: 1.0,
        ..SLIDE
    },
    Def {
        id: "turn",
        item: "running",
        head: "Between bases",
        label: "Turning around takes",
        table: "runnerAnimFrames",
        of: (3, 0),
        max: 600.0,
        ..FRAMES
    },
    Def {
        id: "walk",
        item: "running",
        head: "Between bases",
        label: "Walking speed in scenes",
        unit: "m a frame",
        table: "characterWalkSpeeds",
        max: 1.0,
        step: 0.01,
        ..FRAMES
    },
    Def {
        id: "down",
        item: "fielding",
        head: "Knocked over by a runner",
        label: "Down for",
        table: "bodyCheckAnimFrames",
        of: (4, 2),
        min: 1.0,
        ..FRAMES
    },
    Def {
        id: "drops",
        item: "fielding",
        head: "Knocked over by a runner",
        label: "Loses the ball after",
        table: "bodyCheckAnimFrames",
        of: (4, 3),
        ..FRAMES
    },
];

/// A number of the page.
#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub id: &'static str,
    pub item: &'static str,
    pub head: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Every colour has the same one.
    pub all: bool,
    pub can: Can,
}

/// A text, and what the disc has.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Words {
    pub now: String,
    pub original: String,
}

/// What one colour has.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Colour {
    pub values: BTreeMap<&'static str, f64>,
    pub original: BTreeMap<&'static str, f64>,
    /// The name, as the menus write it.
    pub name: Words,
    /// The name in a second list, where some colours are told apart.
    pub long_name: Words,
}

/// A character's profile in the Records book.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Profile {
    pub title: Words,
    pub text: Words,
}

#[derive(Debug, Clone, Serialize)]
pub struct Parts {
    /// Tells whether any of it changed since it was read.
    pub stamp: String,
    pub fields: Vec<Field>,
    pub slots: BTreeMap<usize, Colour>,
    pub profile: Option<Profile>,
    /// Whether the texts can be changed.
    pub words: Can,
    /// The file of stats, and what the disc's has for each of the slots' fields.
    pub stats: Option<u64>,
    pub original_stats: BTreeMap<usize, BTreeMap<String, i64>>,
    pub changed: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Text2 {
    pub title: Option<String>,
    pub text: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct ColourDraft {
    pub values: BTreeMap<String, f64>,
    pub name: Option<String>,
    pub long_name: Option<String>,
}

/// The edits of a page.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Drafts {
    pub slots: BTreeMap<usize, ColourDraft>,
    pub stats: Vec<presets::Change>,
    pub profile: Option<Text2>,
}

/// Changed files, and the changed cells of tables.
pub type Made = (BTreeMap<u64, FileChange>, Vec<Edit>);

fn character(cid: usize) -> Result<Character> {
    let c = character_ids().into_iter().nth(cid);
    c.ok_or_else(|| NoCharacter(cid).into())
}

fn slots_of(c: &Character) -> Vec<usize> {
    c.slots.iter().map(|s| s.slot).collect()
}

impl Def {
    fn at(&self, cid: usize, slot: usize) -> usize {
        let row = match self.row {
            Row::Slot => slot,
            Row::Character => cid,
        };
        row * self.of.0 + self.of.1
    }

    fn shown(&self, v: f64) -> f64 {
        // a table of f32 has 1.18 as 1.1799999475
        (v * self.times * 1e4).round() / 1e4
    }

    fn raw(&self, v: f64) -> f64 {
        if self.times == 1.0 {
            v
        } else {
            (v / self.times).round()
        }
    }
}

/// The tables of the fields that this game has.
struct Tables(BTreeMap<&'static str, Table>);

impl Tables {
    fn read(st: &Store) -> Tables {
        let mut all = BTreeMap::new();
        // the kiosk demos and a changed game have no tables to read
        let Ok(v) = Values::open(&st.game, &st.layout) else {
            return Tables(all);
        };
        for d in FIELDS {
            if all.contains_key(d.table) {
                continue;
            }
            let table = v.key_of(d.table).and_then(|k| v.table(&k).ok());
            if let Some(t) = table {
                all.insert(d.table, t);
            }
        }
        Tables(all)
    }

    fn number(&self, d: &Def, i: usize, original: bool) -> Option<f64> {
        let t = self.0.get(d.table)?;
        let from = if original { &t.original } else { &t.values };
        from.get(i)?.as_f64()
    }

    /// The fields that every one of these slots has.
    fn fields<'a>(
        &'a self,
        cid: usize,
        slots: &'a [usize],
    ) -> impl Iterator<Item = &'static Def> + 'a {
        FIELDS.iter().filter(move |d| {
            let has = |&s: &usize| self.number(d, d.at(cid, s), true).is_some();
            slots.iter().all(has)
        })
    }
}

/// A string cut into the tags before it, what people read, and the tags after it.
fn cut(s: &str) -> (&str, &str, &str) {
    let mut from = 0;
    while s[from..].starts_with('<') && !s[from..].starts_with("<lt>") {
        let Some(end) = s[from..].find('>') else {
            break;
        };
        from += end + 1;
    }
    let mut to = s.len();
    while to > from && s[from..to].ends_with('>') && !s[from..to].ends_with("<lt>") {
        let Some(start) = s[from..to].rfind('<') else {
            break;
        };
        to = from + start;
    }
    (&s[..from], &s[from..to], &s[to..])
}

/// A profile cut into its heading, what ends the heading, and the text.
fn cut_profile(s: &str) -> Option<(&str, &str, &str, &str)> {
    let tags = cut(s).0;
    // with the tags at its end, which can belong to the text
    let rest = &s[tags.len()..];
    let end = rest.find("\n</colour>")?;
    let (title, text) = rest.split_at(end);
    let name = title.trim_end_matches(' ');
    let gap = title.len() - name.len() + "\n</colour>".len();
    let at = tags.len() + name.len();
    Some((tags, name, &s[at..at + gap], &text["\n</colour>".len()..]))
}

/// The string with other words between its tags.
fn with_words(was: &str, new: &str) -> String {
    let (before, _, after) = cut(was);
    format!("{before}{new}{after}")
}

/// A file of text as it is and as the disc has it.
struct Strings {
    entry: Entry,
    data: Vec<u8>,
    now: Vec<String>,
    original: Vec<String>,
}

impl Strings {
    fn read(st: &Store, path: &str) -> Result<Option<Strings>> {
        let id = st.paths.iter().find(|(_, p)| *p == path).map(|(id, _)| *id);
        let Some(entry) = id.and_then(|id| st.by_id(id)).cloned() else {
            return Ok(None);
        };
        let of = |e: &Entry| -> Result<(Vec<u8>, Vec<String>)> {
            let data = st.data(e)?.to_vec();
            if !text::is_table(&data) {
                return Ok((data, Vec::new()));
            }
            let codes = text::codes_of(&data)?;
            let all = codes.iter().map(|c| text::editable(c, st.script()));
            Ok((data, all.collect()))
        };
        let (data, now) = of(&entry)?;
        let (_, original) = of(&st.as_it_was(&entry)?)?;
        Ok(Some(Strings {
            entry,
            data,
            now,
            original,
        }))
    }

    fn words(&self, n: usize) -> Words {
        let of = |all: &[String]| all.get(n).map(|s| cut(s).1.to_string());
        Words {
            now: of(&self.now).unwrap_or_default(),
            original: of(&self.original).unwrap_or_default(),
        }
    }
}

/// The string with the first slot's name: TEXT_MENUS_CHARACTER_NAME_BASE in the decomp.
fn names_from(script: Script) -> usize {
    match script {
        Script::Japanese => 6,
        Script::Latin => 8,
    }
}

/// The second list of names comes right after the first.
fn long_names_from(script: Script) -> usize {
    names_from(script) + chars::SLOTS
}

fn profile(records: &Strings, cid: usize) -> Option<Profile> {
    let now = cut_profile(records.now.get(PROFILES + cid)?)?;
    let original = cut_profile(records.original.get(PROFILES + cid)?)?;
    let words = |now: &str, original: &str| Words {
        now: now.to_string(),
        original: original.to_string(),
    };
    Some(Profile {
        title: words(now.1, original.1),
        text: words(now.3, original.3),
    })
}

fn stats_entry(st: &Store) -> Option<Entry> {
    st.entries.iter().find(|e| e.kind == "roster").cloned()
}

/// The numbers of a slot's row of stats, by the names that a change of them has.
fn stats_of(data: &[u8], slot: usize) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let Some(row) = data.get(slot * presets::ROW..(slot + 1) * presets::ROW) else {
        return out;
    };
    for (name, at) in presets::FIELDS {
        out.insert(name.to_string(), i64::from(row[at]));
    }
    let flags = [row[0x20], row[0x21], row[0x22], row[0x23]];
    out.insert(
        "fielding_flags".into(),
        i64::from(u32::from_be_bytes(flags)),
    );
    for n in 0..presets::ROWS {
        out.insert(format!("chemistry.{n}"), i64::from(row[0x3B + n]));
    }
    out
}

fn view_only(st: &Store) -> Option<Can> {
    (!st.game.project() && !st.game.writable()).then(|| {
        Can::no(
            "A disc image can only be looked at. Extract the game to change it.",
            Some("folder"),
        )
    })
}

/// Everything the page needs of character `cid`.
pub fn parts(st: &Store, cid: usize) -> Result<Parts> {
    let c = character(cid)?;
    let slots = slots_of(&c);
    let tables = Tables::read(st);
    let locked = view_only(st);
    let mut print = Vec::new();
    let mut fields = Vec::new();
    let mut out: BTreeMap<usize, Colour> = slots.iter().map(|&s| (s, Colour::default())).collect();
    for d in tables.fields(cid, &slots) {
        let t = &tables.0[d.table];
        let fixed = slots.iter().any(|&s| t.locked.contains(&d.at(cid, s)));
        fields.push(Field {
            id: d.id,
            item: d.item,
            head: d.head,
            label: d.label,
            unit: d.unit,
            min: d.min,
            max: d.max,
            step: d.step,
            all: d.row == Row::Character,
            can: match (&locked, &t.why_not) {
                (Some(can), _) => can.clone(),
                (_, Some(why)) => Can::no(why.clone(), None),
                _ if fixed => Can::no(
                    "This folder's source writes it in a way the editor can't change.",
                    None,
                ),
                _ => Can::yes(),
            },
        });
        for (&s, colour) in &mut out {
            let i = d.at(cid, s);
            let [now, was] = [false, true].map(|o| tables.number(d, i, o).unwrap_or_default());
            print.extend(now.to_bits().to_be_bytes());
            colour.values.insert(d.id, d.shown(now));
            colour.original.insert(d.id, d.shown(was));
        }
    }

    let menus = Strings::read(st, MENU_TEXT)?;
    let records = Strings::read(st, RECORDS_TEXT)?;
    let words = match (&locked, st.text_locked()?) {
        (Some(can), _) => can.clone(),
        (_, Some(why)) => Can::no(why, None),
        _ => Can::yes(),
    };
    if let Some(m) = &menus {
        for (&s, colour) in &mut out {
            colour.name = m.words(names_from(st.script()) + s);
            colour.long_name = m.words(long_names_from(st.script()) + s);
        }
    }
    let profile = records.as_ref().and_then(|r| profile(r, cid));

    let stats = stats_entry(st);
    let mut original_stats = BTreeMap::new();
    let mut stats_changed = false;
    if let Some(e) = &stats {
        let (now, was) = (st.data(e)?, st.data(&st.as_it_was(e)?)?);
        for &s in &slots {
            let original = stats_of(&was, s);
            stats_changed |= original != stats_of(&now, s);
            original_stats.insert(s, original);
            print.extend(
                now.get(s * presets::ROW..(s + 1) * presets::ROW)
                    .unwrap_or(&[]),
            );
        }
    }
    let own = |c: &Colour| [c.name.clone(), c.long_name.clone()];
    let about = profile
        .iter()
        .flat_map(|p| [p.title.clone(), p.text.clone()]);
    let texts: Vec<Words> = out.values().flat_map(own).chain(about).collect();
    for w in &texts {
        print.extend(w.now.as_bytes());
        print.push(0);
    }
    let changed = stats_changed
        || out.values().any(|c| c.values != c.original)
        || texts.iter().any(|w| w.now != w.original);
    Ok(Parts {
        stamp: sha1_hex(&print),
        fields,
        slots: out,
        profile,
        words,
        stats: stats.map(|e| e.id),
        original_stats,
        changed,
    })
}

/// The edits of the tables' cells, one for each table.
fn cells(
    tables: &Tables,
    cid: usize,
    wanted: impl IntoIterator<Item = (&'static Def, usize, f64)>,
) -> Result<Vec<Edit>> {
    let mut by: BTreeMap<&str, BTreeMap<usize, Change>> = BTreeMap::new();
    for (d, slot, v) in wanted {
        let i = d.at(cid, slot);
        let now = tables.number(d, i, false);
        if now.is_some_and(|n| d.shown(n) == d.shown(v)) {
            continue;
        }
        by.entry(d.table).or_default().insert(i, Change::Num(v));
    }
    let mut out = Vec::new();
    for (name, e) in by {
        let t = &tables.0[name];
        if let Some(why) = &t.why_not {
            return edit_error(why.clone());
        }
        out.push((t.table.key.clone(), e));
    }
    Ok(out)
}

fn checked(d: &Def, v: f64) -> Result<f64> {
    if !v.is_finite() || v < d.min || v > d.max {
        return edit_error(format!(
            "{} must be from {} to {}, not {v}",
            d.label, d.min, d.max
        ));
    }
    Ok(d.raw(v))
}

/// The new file of text, or None when nothing in it changes.
fn rewritten(
    st: &Store,
    s: &Strings,
    changes: &BTreeMap<usize, String>,
) -> Result<Option<(u64, FileChange)>> {
    let differs = |(n, t): &(&usize, &String)| s.now.get(**n) != Some(*t);
    let changes: BTreeMap<usize, String> = changes
        .iter()
        .filter(differs)
        .map(|(n, t)| (*n, t.clone()))
        .collect();
    if changes.is_empty() {
        return Ok(None);
    }
    if let Some(why) = st.text_locked()? {
        return edit_error(why);
    }
    // the disc's own file, when this makes all of its text the disc's again
    let will = |n: usize| changes.get(&n).or(s.now.get(n));
    if s.now.len() == s.original.len() && (0..s.now.len()).all(|n| will(n) == s.original.get(n)) {
        return Ok(Some((s.entry.id, FileChange::Restore)));
    }
    let new = text::with_strings(&s.data, &changes, st.script())?;
    let new = resident::keep_place(st, s.entry.id, new)?;
    Ok(Some((s.entry.id, FileChange::Write(new.into()))))
}

/// What makes `new` of the file of stats, if that is a change.
fn table_file(st: &Store, e: &Entry, new: Vec<u8>) -> Result<Option<(u64, FileChange)>> {
    if new == *st.data(e)? {
        return Ok(None);
    }
    let change = if new == *st.data(&st.as_it_was(e)?)? {
        FileChange::Restore
    } else {
        FileChange::Write(new.into())
    };
    Ok(Some((e.id, change)))
}

/// What a save writes. `was` is the stamp of what the page showed.
pub fn save(st: &Store, cid: usize, was: &str, d: &Drafts) -> Result<Made> {
    if parts(st, cid)?.stamp != was {
        return edit_error("This character was changed somewhere else. Read it again first.");
    }
    let c = character(cid)?;
    let slots = slots_of(&c);
    let mine = |s: usize| match slots.contains(&s) {
        true => Ok(()),
        false => edit_error(format!("slot {s} is another character")),
    };
    for &s in d.slots.keys() {
        mine(s)?;
    }
    for s in &d.stats {
        mine(s.row)?;
    }

    let tables = Tables::read(st);
    let mut wanted = Vec::new();
    for (&slot, colour) in &d.slots {
        for (id, &v) in &colour.values {
            let def = tables.fields(cid, &slots).find(|f| f.id == id);
            let def = def.ok_or_else(|| anyhow!("this game has no number {id}"))?;
            wanted.push((def, slot, checked(def, v)?));
        }
    }
    let edits = cells(&tables, cid, wanted)?;

    let mut files = BTreeMap::new();
    if let (Some(e), false) = (stats_entry(st), d.stats.is_empty()) {
        let new = presets::apply(&st.data(&e)?, &d.stats)?;
        files.extend(table_file(st, &e, new)?);
    }
    if let Some(m) = Strings::read(st, MENU_TEXT)? {
        let mut changes = BTreeMap::new();
        for (&slot, colour) in &d.slots {
            let both = [
                (names_from(st.script()), &colour.name),
                (long_names_from(st.script()), &colour.long_name),
            ];
            for (from, new) in both {
                if let (Some(new), Some(was)) = (new, m.now.get(from + slot)) {
                    if new.trim().is_empty() {
                        return edit_error("A character needs a name.");
                    }
                    changes.insert(from + slot, with_words(was, new));
                }
            }
        }
        files.extend(rewritten(st, &m, &changes)?);
    }
    if let (Some(p), Some(r)) = (&d.profile, Strings::read(st, RECORDS_TEXT)?) {
        let n = PROFILES + cid;
        let was = r.now.get(n).and_then(|s| cut_profile(s));
        let (tags, title, gap, text) =
            was.ok_or_else(|| anyhow!("this character's profile can't be read"))?;
        let title = p.title.as_deref().unwrap_or(title);
        let text = p.text.as_deref().unwrap_or(text);
        let new = format!("{tags}{title}{gap}{text}");
        files.extend(rewritten(st, &r, &BTreeMap::from([(n, new)]))?);
    }
    Ok((files, edits))
}

/// What puts the disc's numbers, stats and texts of this character back.
pub fn original(st: &Store, cid: usize) -> Result<Made> {
    let c = character(cid)?;
    let slots = slots_of(&c);
    let tables = Tables::read(st);
    let mut wanted = Vec::new();
    for d in tables.fields(cid, &slots) {
        for &s in &slots {
            if let Some(v) = tables.number(d, d.at(cid, s), true) {
                wanted.push((d, s, v));
            }
        }
    }
    let edits = cells(&tables, cid, wanted)?;

    let mut files = BTreeMap::new();
    if let Some(e) = stats_entry(st) {
        let was = st.data(&st.as_it_was(&e)?)?;
        let mut new = st.data(&e)?.to_vec();
        for &s in &slots {
            let at = s * presets::ROW..(s + 1) * presets::ROW;
            if let (Some(to), Some(from)) = (new.get_mut(at.clone()), was.get(at)) {
                to.copy_from_slice(from);
            }
        }
        files.extend(table_file(st, &e, new)?);
    }
    let script = st.script();
    let names = slots
        .iter()
        .flat_map(|s| [names_from(script) + s, long_names_from(script) + s])
        .collect();
    for (path, which) in [(MENU_TEXT, names), (RECORDS_TEXT, vec![PROFILES + cid])] {
        if let Some(t) = Strings::read(st, path)? {
            let was = |n: usize| Some((n, t.original.get(n)?.clone()));
            let changes = which.into_iter().filter_map(was).collect();
            files.extend(rewritten(st, &t, &changes)?);
        }
    }
    Ok((files, edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_the_tags_around_it() {
        let s = "<grid font>Boomerang Bro<prop font>";
        assert_eq!(cut(s).1, "Boomerang Bro");
        assert_eq!(with_words(s, "Bob"), "<grid font>Bob<prop font>");
        assert_eq!(with_words("Mario", "Bob"), "Bob");
        assert_eq!(cut("<lt>3 Mario").1, "<lt>3 Mario");
        assert_eq!(cut("<grid font>"), ("<grid font>", "", ""));
    }

    #[test]
    fn a_profile_has_a_heading_and_a_text() {
        let s = "<grid font><blue>Yoshi \n</colour>A denizen.\nPress <A>";
        let (tags, name, gap, text) = cut_profile(s).unwrap();
        assert_eq!((tags, name), ("<grid font><blue>", "Yoshi"));
        assert_eq!(text, "A denizen.\nPress <A>");
        assert_eq!(format!("{tags}{name}{gap}{text}"), s);
        assert!(cut_profile("none").is_none());
    }

    #[test]
    fn the_fields_fit_their_tables() {
        let mut ids: Vec<_> = FIELDS.iter().map(|d| d.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), FIELDS.len());
        for d in FIELDS {
            assert!(d.of.1 < d.of.0 && d.min < d.max, "{}", d.id);
            assert_eq!(d.raw(d.shown(d.raw(0.5))), d.raw(0.5), "{}", d.id);
        }
    }

    #[test]
    fn a_row_is_the_colours_or_the_characters() {
        let by = |id: &str| FIELDS.iter().find(|d| d.id == id).unwrap();
        // Toad is character 13, and blue Toad slot 29
        assert_eq!(by("reach-up").at(13, 29), 29 * 8 + 3);
        assert_eq!(by("pitch-near").at(13, 29), 13 * 3 + 1);
    }
}
