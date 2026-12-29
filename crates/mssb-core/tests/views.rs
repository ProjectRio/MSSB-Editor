//! Every file on the disc is shown as what it is, and animations only play where they fit.
//!
//! Needs a game: set MSSB_GAME to an image or an extracted folder. Without it the tests pass
//! without doing anything.

use std::collections::BTreeMap;
use std::path::Path;

use mssb_core::codeindex;
use mssb_core::game::Game;
use mssb_core::store::about::View;
use mssb_core::store::models::ModelOpts;
use mssb_core::store::play::Moves;
use mssb_core::store::Store;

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
