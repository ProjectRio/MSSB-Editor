//! What is in the game's code modules, and which camera moves its scenes use.
//!
//! `mssbtool editor update-source-index <decomp folder>` makes `index/code_<version>.json` from
//! the public decompilation. It holds names only: the functions of each module by source file,
//! and the numbers of the moves (see `camera.rs`) that each scene's script asks for.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::index_dir;
use crate::cver;

/// The modules, by their files' names.
pub const MODULES: [&str; 3] = ["game", "menus", "debug"];
/// The scenes' scripts, and the file with the tables that some of them take a move from.
const CAMERA: [&str; 2] = [
    "src/game/camera/camera_script.c",
    "src/game/match_setup/versus_screens.c",
];

/// The header with the names of the files.
pub const HEADER: &str = "include/main/file/assets.h";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeIndex {
    pub commit: String,
    pub modules: BTreeMap<String, Vec<SourceFile>>,
    pub scenes: Vec<Scene>,
    /// The files of ZZZZ.dat that the game's code names.
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// The name C code has for one of the game's files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    /// such as `stadium/mario_stadium.dat`
    pub path: String,
    /// such as `ASSET_STADIUM_MARIO_STADIUM`
    pub name: String,
    /// its line in [`HEADER`]
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceFile {
    /// such as `src/game/ball/ball_physics.c`
    pub file: String,
    pub functions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// its name in the decompilation, without `camScene_`
    pub name: String,
    pub moves: Vec<usize>,
}

pub fn path(version: &str) -> PathBuf {
    index_dir().join(format!("code_{version}.json"))
}

static CACHE: Mutex<BTreeMap<String, Arc<CodeIndex>>> = Mutex::new(BTreeMap::new());

/// The index for `version`. A missing file gives an empty one.
pub fn load(version: &str) -> Result<Arc<CodeIndex>> {
    let mut cache = CACHE
        .lock()
        .map_err(|_| anyhow!("the code index cache is unusable"))?;
    if let Some(ix) = cache.get(version) {
        return Ok(ix.clone());
    }
    let file = path(version);
    if !file.exists() {
        return Ok(Arc::default());
    }
    let text = fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
    let ix: CodeIndex =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", file.display()))?;
    let ix = Arc::new(ix);
    cache.insert(version.to_string(), ix.clone());
    Ok(ix)
}

pub fn build(root: &Path, commit: String, key: &str) -> Result<CodeIndex> {
    let version = cver::build(key)
        .ok_or_else(|| anyhow!("{key} is not a release of the game"))?
        .version;
    let mut modules = BTreeMap::new();
    for module in MODULES {
        let dir = root.join("config").join(key).join(module);
        let read = |name: &str| {
            let file = dir.join(name);
            fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))
        };
        let files = by_file(&read("symbols.txt")?, &read("splits.txt")?);
        modules.insert(module.to_string(), files);
    }
    let mut text = String::new();
    for file in CAMERA.map(|f| root.join(f)) {
        let all = fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
        text += &cver::active(&String::from_utf8_lossy(&all), version);
    }
    let header = root.join(HEADER);
    let header =
        fs::read_to_string(&header).with_context(|| format!("reading {}", header.display()))?;
    Ok(CodeIndex {
        commit,
        modules,
        scenes: scenes(&text),
        assets: assets(&header, version),
    })
}

/// The files' names in the part of the header for `version`. The path is in the comment.
fn assets(header: &str, version: i64) -> Vec<Asset> {
    let here = cver::active(header, version);
    let mut out = Vec::new();
    for (i, (line, code)) in header.lines().zip(here.lines()).enumerate() {
        let name = code.strip_prefix("#define ");
        let name = name.and_then(|c| c.split_whitespace().next());
        let path = line.split_once("/* ").and_then(|(_, c)| {
            let c = c.split_once(" */")?.0;
            c.split([' ', ',']).next()
        });
        let (Some(name), Some(path)) = (name, path) else {
            continue;
        };
        if name.contains("ASSET_") {
            out.push(Asset {
                path: path.to_string(),
                name: name.to_string(),
                line: i as u32 + 1,
            });
        }
    }
    out
}

fn hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s.trim().trim_end_matches(';').strip_prefix("0x")?, 16).ok()
}

/// The functions in a module's list of symbols, by the source file whose span they are in.
fn by_file(symbols: &str, splits: &str) -> Vec<SourceFile> {
    let mut spans: Vec<(u64, u64, String)> = Vec::new();
    let mut file = String::new();
    for line in splits.lines() {
        if !line.starts_with(char::is_whitespace) {
            file = line.trim().trim_end_matches(':').to_string();
        } else if line.trim_start().starts_with(".text ") {
            let at = |k: &str| {
                line.split_whitespace()
                    .find_map(|w| hex(w.strip_prefix(k)?))
            };
            if let (Some(a), Some(b)) = (at("start:"), at("end:")) {
                spans.push((a, b, file.clone()));
            }
        }
    }
    let mut out: BTreeMap<u64, SourceFile> = BTreeMap::new();
    for line in symbols.lines().filter(|l| l.contains("type:function")) {
        let Some((name, rest)) = line.split_once(" = .text:") else {
            continue;
        };
        let Some(at) = rest.split_whitespace().next().and_then(hex) else {
            continue;
        };
        let span = spans.iter().find(|s| s.0 <= at && at < s.1);
        let Some((from, _, file)) = span.filter(|s| s.2.ends_with(".c")) else {
            continue;
        };
        let new = || SourceFile {
            file: format!("src/{file}"),
            functions: Vec::new(),
        };
        let functions = &mut out.entry(*from).or_insert_with(new).functions;
        functions.push(name.trim().to_string());
    }
    out.into_values().collect()
}

/// The words of the array `name`.
fn array<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    // where it is defined, not where it is used
    let start = format!(" {name}[");
    let mut found = text.split(start.as_str()).skip(1);
    let body = found.find_map(|t| t.split_once(']')?.1.strip_prefix(" = {"));
    body.and_then(|b| b.split_once('}'))
        .map_or(Vec::new(), |(b, _)| words(b))
}

fn words(body: &str) -> Vec<&str> {
    body.split([',', '\n', '\\'])
        .map(|w| w.split("//").next().unwrap_or("").trim())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The moves that each scene's script names. The one a scene takes can depend on the play.
fn scenes(text: &str) -> Vec<Scene> {
    let numbers = |name: &str| -> Vec<usize> {
        let all = array(text, name);
        all.iter().filter_map(|w| w.parse().ok()).collect()
    };
    let sets = array(text, "camMotionSets");
    let plain = |s: &str| s.replace('_', "").to_lowercase();
    let set_at = |name: &str| {
        let want = plain(name);
        name.parse()
            .ok()
            .or_else(|| sets.iter().position(|s| plain(s) == want))
    };
    let mut out = Vec::new();
    for part in text.split("\ns32 camScene_").skip(1) {
        let Some((name, rest)) = part.split_once("[] = {") else {
            continue;
        };
        let body = words(rest.split_once('}').map_or("", |r| r.0));
        let mut moves = BTreeSet::new();
        for (i, word) in body.iter().enumerate() {
            let number = |n: usize| body.get(i + n).and_then(|w| w.parse::<usize>().ok());
            // the sets that the words from `from` name, `count` of them after each
            let from_sets = |named: &[usize], count: usize| -> Vec<&str> {
                let first = named.iter().filter_map(|&n| set_at(body.get(i + n)?));
                first
                    .flat_map(|f| (f..f + count).filter_map(|n| sets.get(n).copied()))
                    .collect()
            };
            match word.strip_prefix("CAM_CMD_SET_") {
                Some("MOTION") => moves.extend(number(1)),
                Some("MOTION_BY_BATTER_HAND" | "MOTION_BY_HIT_SIDE") => {
                    moves.extend(number(1));
                    moves.extend(number(2));
                }
                Some("RANDOM_MOTION") => {
                    let count = number(2).unwrap_or(0);
                    for set in from_sets(&[1], 1) {
                        moves.extend(numbers(set).into_iter().take(count));
                    }
                }
                Some("RANDOM_MOTION_BY_BATTER_HAND" | "RANDOM_MOTION_BY_HIT_SIDE") => {
                    let count = number(3).unwrap_or(0);
                    for set in from_sets(&[1, 2], 1) {
                        moves.extend(numbers(set).into_iter().take(count));
                    }
                }
                Some("MOTION_ROLLED") => {
                    for set in from_sets(&[1], number(2).unwrap_or(0)) {
                        moves.extend(number(3).and_then(|n| numbers(set).get(n).copied()));
                    }
                }
                Some("MOTION_ROLLED_BY_BATTER_HAND") => {
                    for set in from_sets(&[1, 2], number(3).unwrap_or(0)) {
                        moves.extend(number(4).and_then(|n| numbers(set).get(n).copied()));
                    }
                }
                Some(other) => {
                    // the player at bat or the captain chooses from a table
                    let table = match other {
                        "MOTION_BY_CAPTAIN" => Some("captain"),
                        "MOTION_BY_CAPTAIN_2" => Some("championship"),
                        _ => None,
                    };
                    if let Some(table) = table {
                        moves.extend(numbers(&format!("{table}CameraMotionIDs")));
                    }
                    let kind = other.strip_prefix("MOTION_");
                    if let Some(kind) = kind.and_then(|k| k.strip_suffix("_BY_BATTER")) {
                        let mut table = plain(kind);
                        if table == "homerun" {
                            table = "homeRun".into();
                        }
                        moves.extend(numbers(&format!("{table}CameraMotionIDs")));
                    }
                }
                None => {}
            }
        }
        if !moves.is_empty() {
            out.push(Scene {
                name: name.to_string(),
                moves: moves.into_iter().collect(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_functions_in_their_files() {
        let symbols = "one = .text:0x00000000; // type:function size:0x8\n\
            two = .text:0x00000008; // type:function size:0x8\n\
            start = .text:0x00000010; // type:function size:0x8\n\
            data = .data:0x00000000; // type:object size:0x8\n";
        let splits = "Sections:\n\t.text type:code\n\ngame/a.c:\n\t.text start:0x00000000 \
            end:0x00000008\n\ngame/b.c:\n\t.text start:0x00000008 end:0x00000010\n";
        let files = by_file(symbols, splits);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].file, "src/game/a.c");
        assert_eq!(files[1].functions, ["two"]);
    }

    #[test]
    fn reads_the_names_of_the_files() {
        let header = "#if VERSION == VERSION_JP\n\
            #define ASSET_TEX_A 0x0, 0x1 /* tex/a.dat */\n#else\n\
            #define ASSET_ARAM_CHUNK_OFFSET 0x10\n\
            #define ASSET_TEX_A 0x0, 0x2 /* tex/a.dat, dev: a.gpc */\n\
            #define ARAM_ASSET_B 0x0, 0x3 /* aram/b.dat @ 0x00000020 */\n#endif\n";
        let of = |key| assets(header, cver::build(key).unwrap().version);
        let us = of("GYQE01");
        let all: Vec<_> = us.iter().map(|a| (&*a.path, &*a.name, a.line)).collect();
        let a = ("tex/a.dat", "ASSET_TEX_A", 5);
        assert_eq!(all, [a, ("aram/b.dat", "ARAM_ASSET_B", 6)]);
        assert_eq!((of("GYQJ01").len(), of("GYQJ01")[0].line), (1, 2));
    }

    #[test]
    fn finds_the_moves_of_a_scene() {
        let text = "\ns32 camMotionsReplayA[] = { 5, 6, 7 };\ns32 camMotionsReplayB[] = { 8, 9 };\
            \ns32* camMotionSets[] = {\n    camMotionsReplayA, camMotionsReplayB,\n};\
            \ns32 camScene_one[] = {\n    CAM_CMD_SET_MOTION, 3,\n    CAM_CMD_WAIT, 30,\n\
            CAM_CMD_SET_RANDOM_MOTION, CAM_MOTIONS_REPLAY_A, 2,\n};\
            \ns32 camScene_two[] = {\n    CAM_CMD_SET_MOTION_ROLLED, CAM_MOTIONS_REPLAY_A, 2, 1,\n};";
        let found = scenes(text);
        assert_eq!(found[0].moves, [3, 5, 6]);
        assert_eq!(found[1].moves, [6, 9]);
    }
}
