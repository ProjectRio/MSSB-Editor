//! What a file is, in plain words, and which view shows it.

use anyhow::Result;
use serde::Serialize;

use super::play::{folder, grip_bones, slot_of};
use super::Store;
use crate::index::Entry;
use crate::posetrack::Tracks;
use crate::{anim, camera, chars, codeindex};

/// How a file is shown. The bytes are never the only way, except for `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Model,
    Textures,
    Audio,
    Songs,
    Movie,
    Text,
    Stats,
    Animation,
    Pose,
    Camera,
    Code,
    /// A plain page with what is known: nobody has worked out what it holds.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct About {
    pub view: View,
    /// What it is, whose it is, and whether the game uses it.
    pub line: String,
}

/// 'Mario' -> "Mario's", 'Bros' -> "Bros'".
fn whose(name: &str) -> String {
    format!("{name}'{}", if name.ends_with('s') { "" } else { "s" })
}

/// The file's name in words: `char/mario/anim_batting_minigame.dat` is 'batting minigame'.
fn words(path: &str, start: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.split('.').next().unwrap_or(name);
    let name = name.strip_prefix(start).unwrap_or(name);
    // copies of one name are numbered
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
    name.replace('_', " ")
}

/// The animations that a file's name says it has.
fn animations(path: &str) -> String {
    let named = words(path, "anim");
    let named = named.trim_start_matches("src").trim();
    let place = [
        (" minigame", " for minigames"),
        (" practice", " for practice"),
        (" toy field", " for Toy Field"),
        (" select", " for choosing a character"),
        (" results", " for the results"),
        (" championship", " for the championship"),
    ];
    let mut kind = named;
    let mut at = "";
    for (word, said) in place {
        if let Some(k) = named.strip_suffix(word) {
            (kind, at) = (k, said);
        }
    }
    match kind {
        "" | "motes" => "animations".to_string(),
        "misc" => "other animations".to_string(),
        k => format!("{k} animations{at}"),
    }
}

/// What a file that belongs to no character is for, by its folder.
fn shared(path: &str, kind: &str) -> Option<&'static str> {
    let path = path.strip_prefix("unreferenced/").unwrap_or(path);
    let (folder, name) = path.rsplit_once('/')?;
    Some(match folder {
        "audio" => match kind {
            "instrument bank" => "The instruments that the menus' songs are played with",
            "sequenced music" => "Songs that the game plays from notes",
            "sound effects" => "A group of sound effects, with the recordings that they play",
            _ => "A recording",
        },
        "hand/debug_viewer" => "The hands, gloves and bat of a character, for the character viewer in the debug menu",
        "movie" => "A movie",
        "prop" => "A 3D model of a thing in the game",
        "prop/captain_select" => "A 3D model for choosing the captain",
        "prop/challenge_map" => "A 3D model on the map of Challenge Mode",
        "prop/skin_test" => "A 3D model from the developers' tests",
        "proto" if path.contains("/taiki") => "A 3D model of Bowser from a prototype of the game",
        "proto" => "A 3D model from a prototype of the game",
        "snd/my_snd_h" => "A piece of music",
        "stadium" if name.starts_with("previews") => "The parks in small, for choosing one",
        "stadium" if name.contains("_minigame") => "A park as it is in minigames: its 3D model, its pictures and the walls that the ball bounces off",
        "stadium" if name.contains("_practice") => "The park for practice: its 3D model, its pictures and the walls that the ball bounces off",
        "stadium" => "A park: its 3D model, its pictures and the walls that the ball bounces off",
        "stadium/props" => "The things that stand or move in a park",
        "tex" => "Pictures for the screens and effects of the game",
        "text" => "Words that the game shows on the screen",
        _ => return None,
    })
}

impl Store {
    pub fn view(&self, e: &Entry) -> Result<View> {
        let fi = self.info(e)?;
        Ok(match e.kind.as_str() {
            "rel" => View::Code,
            "anim" if anim::parse_bank(&self.data(e)?, 0).is_some() => View::Animation,
            _ if fi.kind == "container" && !self.models(e)?.is_empty() => View::Model,
            _ if !fi.all_textures().is_empty() => View::Textures,
            _ if !fi.audio.is_empty() => View::Audio,
            _ if !fi.songs.is_empty() => View::Songs,
            _ if fi.hvqm4.is_some() => View::Movie,
            _ if fi.text.is_some() => View::Text,
            _ if fi.roster.is_some() => View::Stats,
            _ if Tracks::read(&self.data(e)?).is_ok() => View::Pose,
            _ if camera::read(&self.data(e)?).is_ok() => View::Camera,
            _ => View::Unknown,
        })
    }

    pub fn about(&self, e: &Entry) -> Result<About> {
        let view = self.view(e)?;
        let path = self.paths.get(&e.id).map_or("", String::as_str);
        let slot = folder(path).and_then(slot_of);
        let who = slot.map(|s| chars::SLOT_NAMES[s]);
        // "Mario's batting animations", or "Batting animations" of nobody
        let of = |thing: &str| match who {
            Some(w) => format!("{} {thing}", whose(w)),
            None => {
                let mut c = thing.chars();
                c.next().map_or(String::new(), |f| {
                    f.to_uppercase().collect::<String>() + c.as_str()
                })
            }
        };
        let kind = match e.category.as_str() {
            _ if e.archive == "disc" => "music",
            "" => "data",
            c => c,
        };
        let mut what = match view {
            View::Animation if path.starts_with("unreferenced/proto/") => {
                let named = self
                    .play_bank(e)?
                    .and_then(|p| p.players.into_iter().next());
                match named.filter(|p| p.named) {
                    Some(p) => format!("Animations made for {} in a prototype of the game", p.name),
                    None => format!("{} from a prototype of the game", of(&animations(path))),
                }
            }
            View::Animation => of(&animations(path)),
            View::Pose if path.contains("handpose_event_set") => {
                let users: Vec<&str> = match self.play_tracks(e)? {
                    Some(p) if p.players.iter().any(|p| p.own) => (0..chars::SLOTS)
                        .filter(|&s| p.players.iter().any(|p| p.name == chars::SLOT_NAMES[s]))
                        .map(|s| chars::SLOT_NAMES[s])
                        .collect(),
                    _ => Vec::new(),
                };
                let thing = "how the face changes during each animation";
                match users[..] {
                    [] => format!("Face track: {thing}. No character is set to use this one"),
                    _ => format!("Face track of {}: {thing}", users.join(", ")),
                }
            }
            View::Pose => {
                let hands = self.play_tracks(e)?;
                let kind = hands.as_ref().map_or("", |h| h.kind);
                let held = hands.iter().any(|h| h.players.iter().any(|p| p.grips));
                let part = match kind {
                    _ if held => "the bat or ball it holds comes and goes",
                    "batting" => "the hands change at bat",
                    "pitching" => "the throwing hand changes",
                    _ => "the glove changes",
                };
                format!(
                    "{}: how {part} during each animation",
                    of("hand-pose track")
                )
            }
            View::Camera => {
                "The camera moves of the game's scenes: match intros, replays and results"
                    .to_string()
            }
            View::Code => match code_module(path) {
                Some("game") => "The code that runs a match and its minigames",
                Some("menus") => "The code of the menus",
                Some("debug") => "The code of the developers' debug menu",
                _ => "Code of the game",
            }
            .to_string(),
            View::Model if kind == "hand model" && slot.and_then(grip_bones).is_some() => {
                of("bat or ball, drawn in place of a hand")
            }
            View::Unknown => "Nobody has worked out yet what this file holds".to_string(),
            _ => match who.is_none().then(|| shared(path, kind)).flatten() {
                Some(said) => said.to_string(),
                None => of(kind),
            },
        };
        let twin = u64::try_from(e.twin).ok().and_then(|t| self.by_id(t));
        let debug = !e.refs.is_empty() && e.refs.iter().all(|r| r.starts_with("debug:"));
        let tag = e.tag.split(':').next().unwrap_or("");
        let used = if e.archive == "added" {
            "This mod adds it."
        } else if what.ends_with("to use this one") && !path.starts_with("unreferenced/") {
            "It is in the game's list of face tracks, but never shown."
        } else if tag == "animsrc" {
            "The game never loads this file: it has the animations as they were before a used file was made from them."
        } else if tag == "mirror" && twin.is_some() {
            "The game never loads this file, an exact copy of one that it does load."
        } else if path.starts_with("unreferenced/") {
            "The game never loads this file."
        } else if debug {
            "Only the debug menu loads this file."
        } else if path.starts_with("aram/") {
            "The game uses it, from its audio memory."
        } else {
            "The game uses it."
        };
        what.push_str(". ");
        Ok(About {
            view,
            line: what + used,
        })
    }
}

/// The module that a file of code is, as the code index names it.
pub fn code_module(path: &str) -> Option<&'static str> {
    let name = path.strip_prefix("code/")?.trim_end_matches(".rel");
    codeindex::MODULES.into_iter().find(|m| *m == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_animations_by_their_file() {
        let said = |p| animations(p);
        assert_eq!(said("char/mario/anim_batting.dat"), "batting animations");
        assert_eq!(
            said("char/mario/anim_running_toy_field.dat"),
            "running animations for Toy Field"
        );
        assert_eq!(
            said("unreferenced/char/mario/animsrc_batting_2"),
            "batting animations"
        );
        assert_eq!(said("unreferenced/proto/anim_5"), "animations");
        assert_eq!(
            said("char/mario/anim_cutscene_select.dat"),
            "cutscene animations for choosing a character"
        );
        assert_eq!(whose("Dry Bones"), "Dry Bones'");
    }
}
