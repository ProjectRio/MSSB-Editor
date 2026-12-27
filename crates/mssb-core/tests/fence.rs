//! The fences of the seven parks, moved and raised.
//!
//! Skips unless `MSSB_GAME` names a disc (an image or a folder). Run it in release. With
//! `-- --nocapture` it prints where each fence can be taken hold of.

use std::path::Path;

use mssb_core::collision;
use mssb_core::fence::{fence, made, problems, Draft, Moved};
use mssb_core::formats::identify;
use mssb_core::game::Game;
use mssb_core::stadiums::NAMES;
use mssb_core::store::Store;

fn store() -> Option<Store> {
    let Ok(game) = std::env::var("MSSB_GAME") else {
        eprintln!("MSSB_GAME not set, skipping");
        return None;
    };
    let game = Game::detect(Some(Path::new(&game)), None);
    Some(Store::open(None, None, Some(game)).unwrap())
}

#[test]
fn every_fence_can_be_moved() {
    let Some(st) = store() else { return };
    for (sid, name) in NAMES.iter().enumerate() {
        let start = std::time::Instant::now();
        let f = fence(&st, sid).unwrap();
        println!(
            "{name}: {:?}, {} files, {} others",
            start.elapsed(),
            f.files.len(),
            f.others
        );
        for p in &f.points {
            let angle = p.at[0].atan2(-p.at[1]).to_degrees();
            if p.free {
                println!(
                    "  {angle:6.1} degrees, {:5.1} out, {:4.1} high",
                    p.far, p.top
                );
            }
        }
        for s in &f.stretches {
            println!(
                "  {} to {}: {:.1} high, {:?}",
                s.from, s.to, s.high, s.surface
            );
        }
        assert!(!f.changed && f.picture, "{name}");
        assert!(f.stretches.len() >= 5, "{name}");
        let still = Draft {
            stamp: f.stamp.clone(),
            points: vec![Moved::default(); f.points.len()],
            surfaces: f.stretches.iter().map(|s| s.surface).collect(),
            picture: true,
        };
        assert_eq!(made(&st, sid, &still).unwrap(), vec![], "{name}");
        assert_eq!(problems(&st, sid, &still).unwrap(), vec![], "{name}");

        for (out, lift) in [(15.0, 0.0), (0.0, 10.0), (-6.0, -0.9), (4.0, 2.0)] {
            let mut d = still.clone();
            for (m, p) in d.points.iter_mut().zip(&f.points) {
                if p.free {
                    *m = Moved { out, lift };
                }
            }
            let start = std::time::Instant::now();
            println!(
                "  all {out} out, {lift} up: {:#?} {:?}",
                problems(&st, sid, &d).unwrap(),
                start.elapsed()
            );
            let files = made(&st, sid, &d).unwrap();
            assert_eq!(files.len(), f.files.len(), "{name}");
            for (id, data) in files {
                let data = data.expect("a changed file");
                let was = st.data(st.get(&id.to_string()).unwrap()).unwrap();
                // no triangles are added, and nothing gets larger but a number format
                assert!(
                    data.len() < was.len() + 60_000,
                    "{name}: {}",
                    data.len() - was.len()
                );
                let info = identify(&data).unwrap();
                let s = info.sections.iter().find(|s| collision::is_table(s.magic));
                let s = s.unwrap();
                let (_, _, trouble) =
                    collision::triangles(&data[s.offset..s.offset + s.size]).unwrap();
                assert!(trouble.is_empty(), "{name}: {trouble:?}");
            }
        }
    }
}
