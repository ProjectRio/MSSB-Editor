//! Who can show an animation or a pose track: the character it belongs to, or a stand-in.
//!
//! A bank of animations turns bones by their numbers, and says nothing about the skeleton it was
//! made for. A bank fits a skeleton that has all its bones, and whose bones are at rest about
//! where the bank puts them at some point. A character's own banks do so within a few degrees,
//! as most of its animations pass near the pose at rest.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use anyhow::Result;
use serde::Serialize;

use super::Store;
use crate::anim::Bank;
use crate::c3::Bone;
use crate::index::Entry;
use crate::posetrack::{self, Tracks};
use crate::{chars, names};

/// The largest difference, in degrees, between a stand-in's bones at rest and the animation.
/// The game's own pairs stay below 30, and those of characters built alike below 20.
const MOST: f64 = 25.0;
/// What a missing bone counts for in the order of the stand-ins.
const MISSING: f64 = 4.0;
/// A bone's number in a skeleton that has none for it.
const NO_NUMBER: u16 = 0xFFFF;
/// The characters whose hand files hold a bat or a ball, drawn only while they hold it: Monty
/// Mole, Petey Piranha, Goomba and Paragoomba, with the bones for the left and the right
/// (`initSpecialHandBones` in the decomp).
const GRIPS: [(usize, u16, u16); 4] = [(18, 74, 75), (38, 20, 26), (40, 60, 61), (41, 60, 61)];

/// The bones of what the character in a slot holds in place of hands.
pub(super) fn grip_bones(slot: usize) -> Option<(u16, u16)> {
    let found = GRIPS.iter().find(|g| g.0 == slot);
    found.map(|&(_, left, right)| (left, right))
}

/// Characters by the names that the makers' clips call them, where it isn't the English one.
const CLIP_NAMES: [(&str, &str); 1] = [("kuppa", "Bowser")];

/// The character that a clip is named after: `Kuppa_B_swing` is Bowser's.
fn named_after(clip: &str) -> Option<&'static str> {
    let first = clip.split('_').next()?.to_lowercase();
    let made = CLIP_NAMES.iter().find(|n| n.0 == first).map(|n| n.1);
    let english = chars::SLOT_NAMES.iter().find(|n| names::slug(n) == first);
    made.or(english.copied())
}

/// A model that can be animated: a character's, or one of the unused ones.
#[derive(Debug, Clone)]
pub struct Body {
    pub entry: u64,
    pub section: usize,
    pub name: String,
    pub slot: Option<usize>,
    /// It has no pictures, so it shows in plain grey.
    pub plain: bool,
    bones: HashMap<u16, [f64; 4]>,
}

/// How far a bank is from a skeleton.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Fit {
    /// bones that the bank turns and the skeleton doesn't have
    pub missing: usize,
    /// bones that the bank turns
    pub bones: usize,
    /// degrees, the mean over the bones
    pub angle: f64,
}

impl Fit {
    fn cost(&self) -> f64 {
        self.angle + MISSING * self.missing as f64
    }
    pub fn good(&self) -> bool {
        self.missing == 0 && self.bones > 0 && self.angle <= MOST
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Player {
    pub entry: u64,
    pub section: usize,
    pub name: String,
    /// It is this character's own, or one that the game uses it for.
    pub own: bool,
    /// The clips' names say that they were made for it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// An unused model, and not a character of the game.
    pub unused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<Fit>,
    /// For a pose track: the character's banks, by kind of animation.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub banks: BTreeMap<&'static str, String>,
    /// What it needs in its hands (`ModelOpts::parts`).
    pub parts: String,
    /// Its hands are things it holds, which the game draws only while it does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub grips: bool,
}

/// What a pose track moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Moves {
    Face,
    Hands,
}

#[derive(Debug, Clone, Serialize)]
pub struct Play {
    /// Those that can show it, the best first.
    pub players: Vec<Player>,
    /// Why nobody can, or why its owner can't.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The animations' key (`Store::bank`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bank: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moves: Option<Moves>,
    /// For the hands: the kind of file it is among a character's three.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracks: Option<Tracks>,
    pub kinds: [&'static str; 6],
}

/// The bones a bank turns, with every direction it turns them to.
fn turns(bank: &Bank) -> BTreeMap<u16, Vec<[f64; 4]>> {
    let mut out: BTreeMap<u16, Vec<[f64; 4]>> = BTreeMap::new();
    for t in bank.sequences.iter().flat_map(|s| &s.tracks) {
        let keys = t.keys.iter().filter_map(|k| k.quat);
        out.entry(t.bone).or_default().extend(keys);
    }
    out
}

fn degrees(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let dot = |a: &[f64; 4], b: &[f64; 4]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let len = (dot(a, a) * dot(b, b)).sqrt().max(1e-9);
    (2.0 * (dot(a, b).abs() / len).min(1.0).acos()).to_degrees()
}

fn fit(turns: &BTreeMap<u16, Vec<[f64; 4]>>, bones: &HashMap<u16, [f64; 4]>) -> Fit {
    let mut missing = 0;
    let mut all = Vec::new();
    for (bone, keys) in turns {
        match bones.get(bone) {
            None => missing += 1,
            Some(rest) if !keys.is_empty() => {
                all.push(keys.iter().map(|k| degrees(k, rest)).fold(180.0, f64::min));
            }
            Some(_) => {}
        }
    }
    Fit {
        missing,
        bones: turns.len(),
        angle: all.iter().sum::<f64>() / all.len().max(1) as f64,
    }
}

/// The character's folder in a file's path: `char/mario/anim_batting.dat` is Mario's.
pub(super) fn folder(path: &str) -> Option<&str> {
    let who = path.split("char/").nth(1)?.split('/').next()?;
    (who != "shared").then_some(who)
}

/// The character with this folder.
pub(super) fn slot_of(folder: &str) -> Option<usize> {
    chars::SLOT_NAMES
        .iter()
        .position(|n| names::slug(n) == folder)
}

/// Which kind of pose track a file's name says it is, of those for the hands.
fn hand_kind(path: &str) -> Option<&'static str> {
    let kinds = ["batting", "pitching", "catching"];
    let named = |k: &&str| path.contains(&format!("handpose_{k}"));
    if let Some(k) = kinds.into_iter().find(|k| named(k)) {
        return Some(k);
    }
    // Monty Mole's track for pitching is in the place of the right glove too, and named so
    path.contains("/glove_r").then_some("pitching")
}

impl Store {
    fn path(&self, e: &Entry) -> &str {
        self.paths.get(&e.id).map_or("", String::as_str)
    }

    /// Every body that animations can play on, characters first and in the game's order.
    pub fn bodies(&self) -> Result<Arc<Vec<Body>>> {
        if let Some(b) = super::lock(&self.models.bodies).clone() {
            return Ok(b);
        }
        let mut out = Vec::new();
        for e in &self.entries {
            if e.kind != "container" || e.archive != "ZZZZ.dat" {
                continue;
            }
            let path = self.path(e).trim_end_matches(".dat");
            let character = path
                .strip_prefix("char/")
                .and_then(|p| p.strip_suffix("/model"));
            let proto = path.strip_prefix("unreferenced/proto/");
            let (name, slot) = match (character, proto) {
                (Some(who), _) => {
                    let slot = slot_of(who);
                    let name = slot.map_or(who, |s| chars::SLOT_NAMES[s]);
                    (name.to_string(), slot)
                }
                // its largest mesh is called kuppaout1; taiki is the clip it was exported in
                (_, Some(p)) if p.starts_with("taiki") => (
                    p.replace("taiki", "Prototype Bowser").replace('_', " "),
                    None,
                ),
                (_, Some(p)) => (format!("Prototype model \"{}\"", p.replace('_', " ")), None),
                _ => continue,
            };
            let Some(model) = self.models(e)?.into_iter().next() else {
                continue;
            };
            let Some(bones) = self.actor_for(e, model.section)? else {
                continue;
            };
            let numbered = bones.iter().filter(|b: &&Bone| b.id != NO_NUMBER);
            out.push(Body {
                entry: e.id,
                section: model.section,
                name,
                slot,
                plain: model.textures.is_empty(),
                bones: numbered.map(|b| (b.id, b.quat)).collect(),
            });
        }
        out.sort_by_key(|b| (b.slot.is_none(), b.slot, b.entry));
        let out = Arc::new(out);
        *super::lock(&self.models.bodies) = Some(out.clone());
        Ok(out)
    }

    /// The bone that a hand or glove of this character hangs from, where it isn't the wrist.
    pub(super) fn held_bone(&self, e: &Entry, part: &str) -> Option<u16> {
        let (left, right) = grip_bones(slot_of(folder(self.path(e))?)?)?;
        match part {
            "L_hand" | "L_glove" => Some(left),
            "R_hand" | "R_glove" => Some(right),
            _ => None,
        }
    }

    fn player(&self, b: &Body, own: bool, parts: &str) -> Player {
        Player {
            entry: b.entry,
            section: b.section,
            name: b.name.clone(),
            own,
            named: false,
            unused: b.slot.is_none(),
            fit: None,
            banks: BTreeMap::new(),
            parts: parts.to_string(),
            grips: false,
        }
    }

    /// The parts of a body whose names start with a side and end in one of `kinds`, in order.
    fn part_of(&self, b: &Body, side: &str, kinds: &[&str]) -> Result<Option<String>> {
        let Some(e) = self.by_id(b.entry) else {
            return Ok(None);
        };
        let all = self.parts(e)?;
        let names = kinds.iter().map(|k| format!("{side}_{k}"));
        Ok(names.into_iter().find(|n| all.iter().any(|p| p.name == *n)))
    }

    /// Who can play the animations in this file.
    pub fn play_bank(&self, e: &Entry) -> Result<Option<Play>> {
        let key = format!("{}:0", e.id);
        let Some((_, bank)) = self.bank(&key)? else {
            return Ok(None);
        };
        let turns = turns(&bank);
        let bodies = self.bodies()?;
        let who = folder(self.path(e)).and_then(slot_of);
        let mut clips = bank.sequences.iter();
        let named = clips
            .find_map(|s| named_after(&s.name))
            .filter(|_| who.is_none());
        let mut found: Vec<(bool, Fit, &Body)> = bodies
            .iter()
            .map(|b| (who.is_some() && b.slot == who, fit(&turns, &b.bones), b))
            // the game plays a character's own bank on it, so the few bones it
            // turns that the skeleton hasn't got don't matter there
            .filter(|(own, fit, _)| *own || fit.good())
            .collect();
        found.sort_by(|a, b| {
            let rank = |f: &(bool, Fit, &Body)| {
                (
                    !f.0,
                    Some(f.2.name.as_str()) != named,
                    f.2.plain,
                    f.1.cost(),
                )
            };
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut players = Vec::new();
        for (own, fit, b) in found {
            let hands = [
                self.part_of(b, "L", &["hand"])?,
                self.part_of(b, "R", &["hand"])?,
            ];
            let hands: Vec<String> = hands.into_iter().flatten().collect();
            players.push(Player {
                fit: Some(fit),
                named: named == Some(b.name.as_str()),
                ..self.player(b, own, &hands.join(","))
            });
        }
        let why = players.is_empty().then(|| {
            let best = bodies.iter().map(|b| fit(&turns, &b.bones));
            let best = best.min_by(|a, b| a.cost().total_cmp(&b.cost()));
            match best {
                Some(f) if f.missing > 0 => format!(
                    "No model in the game has a skeleton for it: it turns {} bones, and the closest one doesn't have {} of them.",
                    f.bones, f.missing
                ),
                Some(f) => format!(
                    "No model in the game has a skeleton for it: the closest one has its bones, but they are {:.0} degrees off.",
                    f.angle
                ),
                None => "The open game has no character models to play it on.".to_string(),
            }
        });
        Ok(Some(Play {
            players,
            why,
            bank: Some(key),
            moves: None,
            kind: "",
            tracks: None,
            kinds: posetrack::KINDS,
        }))
    }

    /// The number of shapes that a body has for a pose track to choose from.
    fn face_shapes(&self, b: &Body) -> usize {
        let e = self.by_id(b.entry);
        let morph = e.and_then(|e| self.morph(e, b.section).ok().flatten());
        morph.map_or(0, |m| m.shapes)
    }

    fn part_shapes(&self, b: &Body, part: &str) -> usize {
        let get = || -> Option<usize> {
            let parts = self.parts(self.by_id(b.entry)?).ok()?;
            let p = parts.into_iter().find(|p| p.name == part)?;
            let e = self.by_id(p.entry)?;
            let models = self.models(e).ok()?;
            let section = p.section.or_else(|| Some(models.first()?.section))?;
            Some(self.morph(e, section).ok()??.shapes)
        };
        get().unwrap_or(0)
    }

    /// A character's banks, by the kind of animation in a track's lists.
    fn banks_by_kind(&self, b: &Body) -> BTreeMap<&'static str, String> {
        // a colour of a character plays the banks of the first one
        let first = b.slot.and_then(|s| {
            let id = chars::CHARACTER_ID.get(s)?;
            Some(chars::ID_BASE_SLOT[*id] as usize)
        });
        let folder = first.map_or(String::new(), |s| names::slug(chars::SLOT_NAMES[s]));
        let ids: HashMap<&str, u64> = self
            .paths
            .iter()
            .filter_map(|(id, p)| {
                let name = p.strip_prefix("char/")?.strip_prefix(folder.as_str())?;
                Some((name.strip_prefix("/anim_")?.trim_end_matches(".dat"), *id))
            })
            .collect();
        posetrack::KINDS
            .into_iter()
            .filter_map(|k| {
                let name = if k == "menus" { "cutscene_select" } else { k };
                Some((k, format!("{}:0", ids.get(name)?)))
            })
            .collect()
    }

    /// Who a pose track is for.
    pub fn play_tracks(&self, e: &Entry) -> Result<Option<Play>> {
        let Ok(tracks) = Tracks::read(&self.data(e)?) else {
            return Ok(None);
        };
        let path = self.path(e);
        let needs = tracks.shapes() + 1;
        let bodies = self.bodies()?;
        let mut players = Vec::new();
        let mut why = None;
        let hands = hand_kind(path);
        if let Some(kind) = hands {
            let who = folder(path).and_then(slot_of);
            for b in bodies.iter().filter(|b| b.slot.is_some() && b.slot == who) {
                // a right-handed player: the glove is on the left hand
                let parts = match kind {
                    "batting" => vec![
                        self.part_of(b, "L", &["hand"])?,
                        self.part_of(b, "R", &["hand"])?,
                    ],
                    "pitching" => vec![self.part_of(b, "R", &["hand"])?],
                    _ => vec![self.part_of(b, "L", &["glove", "hand"])?],
                };
                let parts: Vec<String> = parts.into_iter().flatten().collect();
                let least = parts.iter().map(|p| self.part_shapes(b, p)).min();
                let glove = parts.iter().any(|p| p.ends_with("glove"));
                let grips = !glove && b.slot.and_then(grip_bones).is_some();
                if least.unwrap_or(0) < needs && !(grips && least.is_some()) {
                    why = Some(format!(
                        "{}'s hands have {} shapes, and the track asks for a shape {}.",
                        b.name,
                        least.unwrap_or(0).max(1),
                        needs - 1
                    ));
                    continue;
                }
                players.push(Player {
                    banks: self.banks_by_kind(b),
                    grips,
                    ..self.player(b, true, &parts.join(","))
                });
            }
        } else {
            let set = path.split("handpose_event_set_").nth(1);
            let set: Option<i8> = set.and_then(|s| s.get(..2)?.parse().ok());
            let uses = |b: &Body| {
                let own = b.slot.and_then(|s| chars::EVENT_SETS.get(s));
                own.is_some_and(|n| *n >= 0 && Some(*n) == set)
            };
            let known = bodies.iter().any(uses);
            for b in bodies.iter().filter(|b| b.slot.is_some()) {
                let own = uses(b);
                if (known && !own) || self.face_shapes(b) < needs {
                    continue;
                }
                players.push(Player {
                    banks: self.banks_by_kind(b),
                    ..self.player(b, own, "")
                });
            }
            if players.is_empty() {
                let most = bodies
                    .iter()
                    .map(|b| self.face_shapes(b))
                    .max()
                    .unwrap_or(0);
                why = Some(format!(
                    "It asks for a shape {}, and no character's face has more than {most} shapes (0 to {}).",
                    needs - 1,
                    most.saturating_sub(1)
                ));
            }
        }
        Ok(Some(Play {
            players,
            why,
            bank: None,
            moves: Some(if hands.is_some() {
                Moves::Hands
            } else {
                Moves::Face
            }),
            kind: hands.unwrap_or(""),
            tracks: Some(tracks),
            kinds: posetrack::KINDS,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skeleton_fits_by_its_bones_and_how_they_rest() {
        let up = [0.0, 0.0, 0.0, 1.0];
        let quarter = [0.5f64.sqrt(), 0.0, 0.0, 0.5f64.sqrt()];
        let bank = BTreeMap::from([(1, vec![up, quarter]), (2, vec![quarter])]);
        let same = HashMap::from([(1, up), (2, quarter), (3, up)]);
        assert!(fit(&bank, &same).good());
        let turned = HashMap::from([(1, up), (2, up)]);
        let f = fit(&bank, &turned);
        assert_eq!((f.missing, f.angle.round()), (0, 45.0));
        assert!(!f.good());
        let short = HashMap::from([(1, up)]);
        assert_eq!(fit(&bank, &short).missing, 1);
        assert!(!fit(&bank, &short).good());
        // a quaternion and its opposite are the same turn
        assert!(degrees(&up, &up.map(|v| -v)) < 1e-6);
    }

    #[test]
    fn a_clip_can_name_its_character() {
        assert_eq!(named_after("Kuppa_B_swing"), Some("Bowser"));
        assert_eq!(named_after("mario_01"), Some("Mario"));
        for clip in ["b_05", "f_k_04", "taiki", "test", "B_taiki"] {
            assert_eq!(named_after(clip), None, "{clip}");
        }
    }

    #[test]
    fn a_path_names_its_character() {
        assert_eq!(
            folder("aram/char/mario/handpose_batting.dat"),
            Some("mario")
        );
        assert_eq!(folder("char/shared/handpose_event_set_00.dat"), None);
        assert_eq!(slot_of("baby_luigi"), Some(8));
        assert_eq!(slot_of("koopa_troopa_green"), Some(12));
    }
}
