//! A character's pictures in the menus: the name, the faces, and what a captain has.
//!
//! They are textures of files that all characters share. The game sets an element's frame to the
//! number of the character, so the layout says whose picture is whose (`menu_layout.rs`).

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::change;
use crate::menu_layout::Layout;
use crate::roster;
use crate::store::Store;
use crate::texedit;
use crate::together::Change;

const GLYPHS: &str = "tex/text_glyph_sheets.dat";
const PANORAMAS: &str = "tex/sky_and_stadium_background_panoramas.dat";
const LOGOS: &str = "tex/team_name_logos_all_captains.dat";

/// The captains by slot, in the order of the select screen's pictures.
const CAPTAINS: [usize; 12] = [0, 4, 10, 6, 2, 9, 1, 5, 11, 17, 3, 19];
/// And in the order of the teams (`captainCharIDs`), with the file of each captain's own teams.
const TEAMS: [(usize, &str); 12] = [
    (0, "mario"),
    (1, "luigi"),
    (4, "peach"),
    (5, "daisy"),
    (6, "yoshi"),
    (17, "birdo"),
    (10, "wario"),
    (11, "waluigi"),
    (2, "donkey_kong"),
    (3, "diddy_kong"),
    (9, "bowser"),
    (19, "bowser_jr"),
];
/// The captains of Challenge mode, in the order of the squares (`challengeTransitionPortraitIDs`).
const CHALLENGE: [usize; 6] = [0, 4, 6, 2, 10, 9];

/// A set of pictures: the file, and its element with a frame for each.
type Set = (&'static str, usize);

/// Which frames of a set are a character's.
enum By {
    /// The number of the slot, so each colour has one.
    Slot,
    /// The place in this list.
    List(&'static [usize]),
}

struct Kind {
    id: &'static str,
    label: &'static str,
    help: &'static str,
    by: By,
    sets: &'static [Set],
}

const KINDS: [Kind; 9] = [
    Kind {
        id: "name",
        label: "Name",
        help:
            "Where you choose players, and in minigames. The game gives it its colour, so only the \
               shape counts: draw it in white on nothing.",
        by: By::Slot,
        sets: &[(GLYPHS, 0x82)],
    },
    Kind {
        id: "front",
        label: "Face from the front",
        help: "In matches, minigames and Challenge mode, and when you form a team.",
        by: By::Slot,
        sets: &[(GLYPHS, 0x83)],
    },
    Kind {
        id: "side",
        label: "Face from the side",
        help: "In the rows of characters to choose from, and in practice.",
        by: By::Slot,
        sets: &[
            ("tex/help_text_pages.dat", 0x19),
            ("tex/hud_frames.dat", 0xd),
        ],
    },
    Kind {
        id: "body",
        label: "Whole body",
        help: "In Challenge mode.",
        by: By::Slot,
        sets: &[("stadium/previews.dat", 0)],
    },
    Kind {
        id: "captain",
        label: "Captain picture",
        help: "Faint, behind the captain, where you choose the teams.",
        by: By::List(&CAPTAINS),
        sets: &[(PANORAMAS, 3)],
    },
    Kind {
        id: "captain-name",
        label: "Captain name",
        help: "On the captain select screen.",
        by: By::List(&CAPTAINS),
        sets: &[(PANORAMAS, 8)],
    },
    Kind {
        id: "star-pitch",
        label: "Star pitch",
        help: "On the captain select screen.",
        by: By::List(&CAPTAINS),
        sets: &[(PANORAMAS, 0xa)],
    },
    Kind {
        id: "coin",
        label: "Star in the captain's colours",
        help: "In matches.",
        by: By::List(&CAPTAINS),
        sets: &[("tex/in_game_hud_text_counts_team_names_results.dat", 0x22)],
    },
    Kind {
        id: "square",
        label: "Square between scenes",
        help: "In Challenge mode, when the screen changes.",
        by: By::List(&CHALLENGE),
        sets: &[("tex/character_portraits_dotted.dat", 0x13)],
    },
];

/// The faces of the 32 characters without their colours, by character.
const FACES: Set = ("tex/menu_bars_and_cursors.dat", 0x42);

/// What each of a captain's four teams has: the element of all teams, and the captain's own.
const TEAM: [(&str, &str, usize, usize); 3] = [
    ("logo", "logo", 2, 0),
    ("emblem", "emblem", 1, 1),
    ("line", "name as a line", 0, 2),
];
const TEAM_COUNT: usize = 4;

/// A texture of a file: its number, as in `/api/entry/<id>/tex/<n>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Place {
    pub entry: u64,
    pub n: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    pub slot: usize,
    pub id: String,
    pub label: String,
    pub help: &'static str,
    /// Whose it is: the `colour`'s, or the character's as a `captain` or for a `team`.
    pub group: &'static str,
    pub width: usize,
    pub height: usize,
    /// The game has some pictures more than once. They are all changed together.
    pub places: Vec<Place>,
    /// The other colours that show the very same picture.
    pub shared: Vec<usize>,
    pub changed: bool,
}

/// What was read of a picture file.
struct File {
    entry: u64,
    data: std::sync::Arc<Vec<u8>>,
    /// Number, width, height and place of the pixels, by number in the file's table.
    textures: BTreeMap<usize, (usize, usize, usize, usize)>,
    changed: Vec<usize>,
}

/// The files, each read once.
struct Files<'a> {
    st: &'a Store,
    read: BTreeMap<String, Option<File>>,
}

impl Files<'_> {
    fn get(&mut self, path: &str) -> Result<Option<&File>> {
        if !self.read.contains_key(path) {
            let f = open(self.st, path)?;
            self.read.insert(path.to_string(), f);
        }
        Ok(self.read.get(path).and_then(Option::as_ref))
    }

    /// The texture of this frame, with its size and the place of its pixels.
    fn find(&mut self, path: &str, element: usize, frame: usize) -> Result<Option<Found>> {
        let Some(f) = self.get(path)? else {
            return Ok(None);
        };
        let drawn = Layout::read(&f.data).and_then(|l| l.picture(element, frame as u16));
        Ok(drawn.and_then(|t| {
            let &(n, width, height, pixels) = f.textures.get(&t)?;
            Some(Found {
                place: Place { entry: f.entry, n },
                size: (width, height),
                pixels,
                changed: f.changed.contains(&n),
            })
        }))
    }
}

struct Found {
    place: Place,
    size: (usize, usize),
    pixels: usize,
    changed: bool,
}

fn open(st: &Store, path: &str) -> Result<Option<File>> {
    let id = st.paths.iter().find(|(_, p)| *p == path).map(|p| *p.0);
    let Some(e) = id.and_then(|id| st.by_id(id)) else {
        return Ok(None);
    };
    let (data, info) = (st.data(e)?, st.info(e)?);
    let textures = info.all_textures().into_iter().enumerate();
    // the layout counts the textures of the file's first section
    let first = textures.filter(|(_, (s, _))| s.is_some_and(|s| s.index == 0));
    let textures = first
        .map(|(n, (_, t))| (t.index, (n, t.width, t.height, t.data_offset)))
        .collect();
    let changed = st.changed_textures(e)?;
    Ok(Some(File {
        entry: e.id,
        data,
        textures,
        changed,
    }))
}

/// Every menu picture of a character, colour by colour.
pub fn pictures(st: &Store, cid: usize) -> Result<Vec<Picture>> {
    let all = roster::character_ids();
    let c = all.get(cid).ok_or(roster::NoCharacter(cid))?;
    let slots: Vec<usize> = c.slots.iter().map(|s| s.slot).collect();
    let mut files = Files {
        st,
        read: BTreeMap::new(),
    };
    let mut out = Vec::new();
    for &slot in &slots {
        for k in &KINDS {
            let frame = match k.by {
                By::Slot => Some(slot),
                By::List(l) => l.iter().position(|&s| s == slot),
            };
            let Some(frame) = frame else { continue };
            let mut sets: Vec<(&str, usize, usize)> =
                k.sets.iter().map(|&(p, e)| (p, e, frame)).collect();
            if k.id == "side" && slot == c.slot {
                sets.push((FACES.0, FACES.1, cid));
            }
            let group = match k.by {
                By::Slot => "colour",
                By::List(_) => "captain",
            };
            out.extend(picture(
                &mut files, slot, group, k.id, k.label, k.help, &sets,
            )?);
        }
        let Some(t) = TEAMS.iter().position(|t| t.0 == slot) else {
            continue;
        };
        let own = format!("tex/team_name_logos_{}.dat", TEAMS[t].1);
        for team in 0..TEAM_COUNT {
            for (id, label, together, alone) in TEAM {
                let sets = [
                    (LOGOS, together, t * TEAM_COUNT + team),
                    (own.as_str(), alone, team),
                ];
                let id = format!("team-{team}-{id}");
                let label = format!("Team {}, {label}", team + 1);
                out.extend(picture(&mut files, slot, "team", &id, &label, "", &sets)?);
            }
        }
    }
    share(&mut files, &slots, &mut out)?;
    Ok(out)
}

fn picture(
    files: &mut Files,
    slot: usize,
    group: &'static str,
    id: &str,
    label: &str,
    help: &'static str,
    sets: &[(&str, usize, usize)],
) -> Result<Option<Picture>> {
    let mut found = Vec::new();
    for &(path, element, frame) in sets {
        found.extend(files.find(path, element, frame)?);
    }
    Ok(found.first().map(|f| Picture {
        slot,
        id: id.to_string(),
        label: label.to_string(),
        help,
        group,
        width: f.size.0,
        height: f.size.1,
        places: found.iter().map(|f| f.place).collect(),
        shared: Vec::new(),
        changed: found.iter().any(|f| f.changed),
    }))
}

/// Says which colours have the same pixels in the file, such as both Koopa Troopas' faces.
fn share(files: &mut Files, slots: &[usize], all: &mut [Picture]) -> Result<()> {
    for k in KINDS.iter().filter(|k| matches!(k.by, By::Slot)) {
        let mut pixels = Vec::new();
        for &slot in slots {
            let (path, element) = k.sets[0];
            pixels.extend(files.find(path, element, slot)?.map(|f| (slot, f.pixels)));
        }
        for p in all.iter_mut().filter(|p| p.id == k.id) {
            let Some(own) = pixels.iter().find(|x| x.0 == p.slot).map(|x| x.1) else {
                continue;
            };
            let same = pixels.iter().filter(|x| x.0 != p.slot && x.1 == own);
            p.shared = same.map(|x| x.0).collect();
        }
    }
    Ok(())
}

fn one(st: &Store, cid: usize, slot: usize, id: &str) -> Result<Picture> {
    let mut all = pictures(st, cid)?.into_iter();
    let found = all.find(|p| p.slot == slot && p.id == id);
    found.with_context(|| format!("slot {slot} has no picture \"{id}\""))
}

pub struct Replaced {
    pub picture: Picture,
    pub files: Vec<(u64, Vec<u8>)>,
    /// The size of the PNG. It is made to fit when that isn't the picture's.
    pub source: (usize, usize),
}

/// The files with this picture replaced in every place, at the size it has.
///
/// The names are in a file that the game keeps below its code, which moves when that file grows
/// (`resident.rs`). All names have one palette there, so a new name keeps to that.
pub fn replace(st: &Store, cid: usize, slot: usize, id: &str, png: &[u8]) -> Result<Replaced> {
    let picture = one(st, cid, slot, id)?;
    let mut files = Vec::new();
    let mut source = (picture.width, picture.height);
    for p in &picture.places {
        let e = st.by_id(p.entry).context("the file is gone")?;
        let (data, info) = (st.data(e)?, st.info(e)?);
        let new = if picture.id == "name" {
            let (new, made) = texedit::replace_in_palette(&data, &info, p.n, png)?;
            source = made.source_size;
            new
        } else {
            let (new, made) = texedit::replace_texture(&data, &info, p.n as i64, png, false)?;
            source = made.source_size;
            new
        };
        files.push((p.entry, new));
    }
    Ok(Replaced {
        picture,
        files,
        source,
    })
}

/// The picture, and what puts its original back.
pub fn restore(
    st: &Store,
    cid: usize,
    slot: usize,
    id: &str,
) -> Result<(Picture, BTreeMap<u64, Change>)> {
    let picture = one(st, cid, slot, id)?;
    let files = back(st, std::slice::from_ref(&picture))?;
    Ok((picture, files))
}

/// What puts every picture of the character back that was changed.
pub fn original(st: &Store, cid: usize) -> Result<BTreeMap<u64, Change>> {
    back(st, &pictures(st, cid)?)
}

fn back(st: &Store, pictures: &[Picture]) -> Result<BTreeMap<u64, Change>> {
    let mut by: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for p in pictures.iter().filter(|p| p.changed) {
        for x in &p.places {
            by.entry(x.entry).or_default().push(x.n);
        }
    }
    let mut out = BTreeMap::new();
    for (id, which) in by {
        out.extend(change::restoring_textures(st, id, &which)?);
    }
    Ok(out)
}
