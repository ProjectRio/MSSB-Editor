//! Every file on the disc is shown as what it is, and animations only play where they fit.
//!
//! Needs a game: set MSSB_GAME to an image or an extracted folder. Without it the tests pass
//! without doing anything.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use mssb_core::added::game_macro;
use mssb_core::game::Game;
use mssb_core::index::Entry;
use mssb_core::store::about::View;
use mssb_core::store::models::ModelOpts;
use mssb_core::store::play::Moves;
use mssb_core::store::Store;
use mssb_core::{assetlist, codeindex, loaded, srcindex};

/// Files that nobody understands yet. A new one here is a gap in the editor, not a fix.
const UNKNOWN: [&str; 0] = [];

fn store() -> Option<Store> {
    let Ok(game) = std::env::var("MSSB_GAME") else {
        eprintln!("MSSB_GAME is not set; skipped");
        return None;
    };
    let game = Game::detect(Some(Path::new(&game)), None);
    Some(Store::open(None, None, Some(game)).unwrap())
}

#[test]
fn every_file_has_a_view_and_a_line() {
    let Some(st) = store() else { return };
    let mut views: BTreeMap<View, usize> = BTreeMap::new();
    let mut unknown = Vec::new();
    for e in &st.entries {
        let a = st.about(e).unwrap();
        *views.entry(a.view).or_default() += 1;
        if a.view == View::Unknown {
            unknown.push(st.paths[&e.id].clone());
        }
        assert!(a.line.ends_with('.') && a.line.len() > 20, "{}", a.line);
        assert!(
            !a.line.contains("0x") && !a.line.contains('#'),
            "{}",
            a.line
        );
    }
    println!("{views:?}");
    assert_eq!(unknown, UNKNOWN);
}

fn glb_json(glb: &[u8]) -> serde_json::Value {
    let n = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + n]).unwrap()
}

/// How many times as large as the next one the largest mesh of a model is.
fn largest(st: &Store, e: &Entry, section: usize) -> f64 {
    let doc = glb_json(&st.glb(e, section, &ModelOpts::default()).unwrap());
    let size = |mesh: &serde_json::Value| {
        let at = mesh["primitives"][0]["attributes"]["POSITION"].as_u64();
        let at = &doc["accessors"][at.unwrap() as usize];
        let span = |i: usize| at["max"][i].as_f64().unwrap() - at["min"][i].as_f64().unwrap();
        (0..3).map(span).fold(0.0, f64::max)
    };
    let mut sizes: Vec<f64> = doc["meshes"].as_array().unwrap().iter().map(size).collect();
    sizes.sort_by(|a, b| b.total_cmp(a));
    sizes.get(1).map_or(1.0, |second| sizes[0] / second)
}

/// The unused Bowser with a skin made of floats, and a bat that is far too large.
#[test]
fn the_prototype_bowser_has_a_body_that_moves() {
    let Some(st) = store() else { return };
    let e = st
        .entries
        .iter()
        .find(|e| st.paths[&e.id] == "unreferenced/proto/taiki");
    let e = e.unwrap();
    let section = st.models(e).unwrap()[0].section;
    let weights = st.skin_weights(e, section).unwrap().unwrap();
    assert!(weights.len() > 2000, "{}", weights.len());
    let whole = |w: &Vec<(u16, f64)>| (w.iter().map(|w| w.1).sum::<f64>() - 1.0).abs() < 1e-6;
    assert!(weights.values().all(whole));
    let doc = glb_json(&st.glb(e, section, &ModelOpts::default()).unwrap());
    assert_eq!(doc["skins"].as_array().unwrap().len(), 1);
    assert!(largest(&st, e, section) > 1000.0);
}

#[test]
fn animations_play_on_their_own_character_or_one_that_fits() {
    let Some(st) = store() else { return };
    let (mut own, mut stand_in, mut nobody) = (0, 0, Vec::new());
    for e in st.entries.iter().filter(|e| e.kind == "anim") {
        let path = &st.paths[&e.id];
        let play = st.play_bank(e).unwrap().unwrap();
        match play.players.first() {
            Some(p) if p.own => own += 1,
            Some(_) => stand_in += 1,
            None => {
                assert!(play.why.is_some());
                nobody.push(path.clone());
            }
        }
        // a character's file has its character first
        assert_eq!(
            path.contains("char/"),
            play.players.first().is_some_and(|p| p.own),
            "{path}"
        );
        // it opens on a model that can be seen, with pictures and no mesh that dwarfs the rest
        if let Some(p) = play.players.first() {
            let body = st.by_id(p.entry).unwrap();
            let models = st.models(body).unwrap();
            let model = models.iter().find(|m| m.section == p.section).unwrap();
            assert!(!model.textures.is_empty(), "{path} on {}", p.name);
            let clips = &st
                .bank(&format!("{}:0", e.id))
                .unwrap()
                .unwrap()
                .1
                .sequences;
            let bowser = !p.own && clips.iter().any(|c| c.name.starts_with("Kuppa_"));
            assert_eq!(p.named, bowser, "{path}");
            assert!(
                largest(&st, body, p.section) < 1000.0,
                "{path} on {}",
                p.name
            );
            assert!(!bowser || p.name == "Bowser", "{path} on {}", p.name);
        }
        for p in play.players.iter().filter(|p| !p.own) {
            assert!(p.fit.unwrap().good(), "{path} on {}", p.name);
        }
    }
    println!("{own} on their own, {stand_in} on a stand-in, nobody for {nobody:?}");
}

#[test]
fn pose_tracks_find_the_shapes_they_ask_for() {
    let Some(st) = store() else { return };
    let mut nobody = Vec::new();
    let mut found = 0;
    for e in &st.entries {
        let Some(play) = st.play_tracks(e).unwrap().filter(|_| e.kind == "unknown") else {
            continue;
        };
        found += 1;
        let path = &st.paths[&e.id];
        let tracks = play.tracks.as_ref().unwrap();
        assert_eq!(
            play.moves == Some(Moves::Face),
            path.contains("event_set"),
            "{path}"
        );
        if play.players.is_empty() {
            assert!(play.why.is_some(), "{path}");
            nobody.push(path.clone());
        }
        for p in &play.players {
            // the lists are as long as the character's own banks
            for (list, kind) in tracks.lists.iter().zip(play.kinds) {
                let key = &p.banks[kind];
                let bank = st.bank(key).unwrap().unwrap().1;
                assert!(
                    bank.sequences.len() <= list.len(),
                    "{path}: {kind} of {}",
                    p.name
                );
            }
        }
    }
    println!("{found} files, nobody for {nobody:?}");
    // a leftover that asks for more shapes than any face in the game has
    assert!(
        nobody
            .iter()
            .all(|p| p == "char/shared/handpose_event_set_29.dat"),
        "{nobody:?}"
    );
}

#[test]
fn a_track_can_change_every_shape_in_the_view() {
    let Some(st) = store() else { return };
    let e = st
        .entries
        .iter()
        .find(|e| st.paths[&e.id] == "char/mario/model.dat");
    let Some(e) = e else { return };
    let section = st.models(e).unwrap()[0].section;
    let opts = ModelOpts {
        rig: true,
        parts: "L_hand,R_hand".into(),
        shapes: true,
        ..ModelOpts::default()
    };
    let glb = st.glb(e, section, &opts).unwrap();
    let text = String::from_utf8_lossy(&glb[..glb.len().min(400_000)]).to_string();
    assert!(text.contains("_UV_SHAPE4") && text.contains("uvShapes"));
    // the hands' highest shape
    assert!(text.contains("shape 11"));
    let plain = ModelOpts {
        shapes: false,
        ..opts
    };
    let glb = st.glb(e, section, &plain).unwrap();
    assert!(!String::from_utf8_lossy(&glb).contains("_UV_SHAPE"));
}

#[test]
fn the_camera_and_the_code_are_indexed() {
    let Some(st) = store() else { return };
    let ix = codeindex::load(&st.dolphin_id()).unwrap();
    let camera = st
        .entries
        .iter()
        .find(|e| e.category == "camera data")
        .unwrap();
    let moves = mssb_core::camera::read(&st.data(camera).unwrap()).unwrap();
    for s in &ix.scenes {
        assert!(s.moves.iter().all(|&m| m < moves.len()), "{}", s.name);
    }
    if ix.commit.is_empty() {
        return; // a release without an index
    }
    assert!(moves.len() > 300 && ix.scenes.len() > 90);
    for m in codeindex::MODULES {
        assert!(!ix.modules[m].is_empty());
    }
}

#[test]
fn the_names_of_files_are_the_decomps_own() {
    for key in srcindex::VERSIONS {
        let list = assetlist::load(key).unwrap();
        let named = codeindex::load(key).unwrap();
        let mut left: HashMap<_, _> = named.assets.iter().map(|a| (&*a.path, a)).collect();
        assert_eq!(left.len(), named.assets.len(), "{key}");
        for f in &list {
            let a = left
                .remove(&*f.path)
                .unwrap_or_else(|| panic!("{key} {}", f.path));
            assert_eq!(a.name, game_macro(&f.path), "{key}");
        }
        assert!(left.is_empty(), "{key} {left:?}");
    }
}

#[test]
fn every_file_the_game_loads_has_a_name_and_a_row() {
    let Some(st) = store() else { return };
    let ix = srcindex::load(&st.dolphin_id()).unwrap();
    let named = codeindex::load(&st.dolphin_id()).unwrap();
    let (mut no_row, mut odd) = (Vec::new(), Vec::new());
    let mut names = HashMap::new();
    for e in &st.entries {
        let path = &st.paths[&e.id];
        let found = loaded::name(&st, e).unwrap();
        let uses = loaded::uses(&ix, &e.refs);
        for r in uses
            .iter()
            .flat_map(|u| &u.rows)
            .filter(|r| r.at.contains(" + "))
        {
            no_row.push(r.at.clone());
        }
        if e.archive == "ZZZZ.dat" && found.is_some() == uses.is_empty() {
            odd.push((path, uses.len()));
        }
        let Some(n) = found else { continue };
        assert!(n.line.is_some(), "{path}");
        assert_eq!(names.insert(n.name, path), None, "{path}");
    }
    // The other releases' lists leave out the file whose one record runs over the end of its table.
    let left_out = usize::from(st.dolphin_id() != "GYQE01");
    assert_eq!(odd.len(), left_out, "{odd:?}");
    assert_eq!(names.len(), named.assets.len());
    // symbols whose parts the decompilation doesn't tell apart
    let mut tables: Vec<_> = no_row.iter().filter_map(|r| r.split(' ').next()).collect();
    tables.sort();
    tables.dedup();
    assert_eq!(
        tables
            .iter()
            .filter(|t| !t.starts_with("lbl_"))
            .collect::<Vec<_>>(),
        [&"debugMenuText_characterSelectOverlay", &"vsSituations"]
    );
    let id = |path: &str| st.entries.iter().find(|e| st.paths[&e.id] == path).unwrap();
    let rows = |path: &str, table: &str| -> Vec<String> {
        let u = loaded::uses(&ix, &id(path).refs);
        let u = u.into_iter().find(|u| u.table == table).unwrap();
        u.rows.into_iter().map(|r| r.at).collect()
    };
    let mario = "stadium/mario_stadium.dat";
    let name = loaded::name(&st, id(mario)).unwrap().unwrap();
    assert_eq!(name.name, "ASSET_STADIUM_MARIO_STADIUM");
    assert_eq!(rows(mario, "StadiumFiles"), ["StadiumFiles[0]"]);
    let wario = rows("stadium/wario_palace.dat", "StadiumFiles");
    assert_eq!(
        wario.join(" "),
        "StadiumFiles[6] StadiumFiles[7] StadiumFiles[8]"
    );
}

#[test]
fn stadium_actor_placements() {
    let Some(st) = store() else { return };
    let park = |id| mssb_core::stadiums::detail(&st, id).unwrap();
    let placements = |id, section| {
        park(id).props[0]
            .models
            .iter()
            .find(|m| m.section == section)
            .unwrap()
            .instances
            .clone()
    };

    let launchers = placements(5, 8);
    assert_eq!(launchers.len(), 2);
    assert!(launchers.iter().all(|p| p.pos[1] > 0.));
    assert_eq!(placements(2, 11).len(), 2);
    for section in [2, 4] {
        assert_eq!(placements(2, section)[0].scale, [0.75; 3]);
    }

    // The floor and the outfield use different mystery maps, even at rest.
    for (section, count, texture) in [(55, 8, 1), (57, 7, 0)] {
        let faces = placements(6, section);
        assert_eq!(faces.len(), count);
        let maps: Vec<_> = faces
            .iter()
            .filter_map(|p| p.panel.as_ref().unwrap().texture)
            .collect();
        assert_eq!(maps, [texture; 2]);
    }
    let boards = placements(6, 59);
    assert_eq!(boards.len(), 7);
    for (i, board) in boards.iter().enumerate() {
        assert_eq!(&placements(6, 34 + 3 * i)[0], board);
    }
}
