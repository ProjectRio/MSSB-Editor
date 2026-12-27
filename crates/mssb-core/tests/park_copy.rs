//! Every park as a copy in the place of every other one.
//!
//! `cargo test -p mssb-core --test park_copy` with MSSB_GAME set.

use std::path::Path;

use mssb_core::formats::{identify, FileInfo};
use mssb_core::game::Game;
use mssb_core::geo::Palette;
use mssb_core::park_copy::{self, match_file};
use mssb_core::stadiums::NAMES;
use mssb_core::store::Store;

fn store() -> Option<Store> {
    let game = std::env::var("MSSB_GAME").ok()?;
    let game = Game::detect(Some(Path::new(&game)), None);
    Some(Store::open(None, None, Some(game)).unwrap())
}

/// The numbers of the textures that the park and its sky use, in order.
fn used(data: &[u8], info: &FileInfo) -> Vec<usize> {
    let mut out = Vec::new();
    for s in &info.sections[3..5] {
        let p = Palette::read(&data[s.offset..s.offset + s.size]).unwrap();
        let states = p.objects.iter().flat_map(|o| &o.states);
        out.extend(
            states
                .filter(|s| s.id == 1)
                .map(|s| (s.setting & 0x1FFF) as usize),
        );
    }
    out
}

#[test]
fn every_copy_looks_the_same() {
    let Some(st) = store() else { return };
    for (from, copied) in NAMES.iter().enumerate().take(6) {
        let (id, _) = match_file(&st, from).unwrap();
        let old = st.data(st.get(&id.to_string()).unwrap()).unwrap();
        let old_info = identify(&old).unwrap();
        let old_textures = &old_info.sections[5].textures;
        let was = used(&old, &old_info);
        for slot in (0..6).filter(|s| *s != from) {
            let pair = format!("{copied} in place of {}", NAMES[slot]);
            let (file, data) = park_copy::file(&st, slot, from).unwrap();
            assert_eq!(file, match_file(&st, slot).unwrap().0);
            let info = identify(&data).unwrap();
            assert_eq!(info.sections.len(), old_info.sections.len(), "{pair}");
            let textures = &info.sections[5].textures;
            let now = used(&data, &info);
            assert_eq!(now.len(), was.len(), "{pair}");
            let mut pairs: Vec<_> = now.iter().zip(&was).collect();
            pairs.sort_unstable();
            pairs.dedup();
            for (n, w) in pairs {
                assert_eq!(
                    textures[*n].decode_rgba(&data).unwrap(),
                    old_textures[*w].decode_rgba(&old).unwrap(),
                    "{pair}, texture {w}"
                );
            }
            // what the slot's code draws into is there, and nothing else shows it
            let crowd = [0, 4];
            if crowd.contains(&slot) {
                let sizes: Vec<_> = textures[2..6].iter().map(|t| (t.width, t.height)).collect();
                assert_eq!(
                    sizes,
                    [(256, 256), (256, 512), (256, 128), (256, 256)],
                    "{pair}"
                );
            }
            let spare = if crowd.contains(&slot) { 2..11 } else { 2..4 };
            if slot == 1 || crowd.contains(&slot) && !crowd.contains(&from) {
                assert!(!now.iter().any(|n| spare.contains(n)), "{pair}");
            }
        }
    }
    for (slot, from) in [(6, 0), (0, 6), (2, 2), (0, 7)] {
        assert!(park_copy::file(&st, slot, from).is_err());
    }
}
