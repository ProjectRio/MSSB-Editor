//! Reads every table of a decomp folder that nobody has edited. The source has to say what
//! the disc holds, or the editor would show a wrong value and count the table as changed.
//!
//! `MSSB_DECOMP=<folder> cargo test --release -p mssb-core --test decomp_tables`, with the
//! index made from the same commit.

use std::path::PathBuf;

use mssb_core::game::Game;
use mssb_core::park_parts;
use mssb_core::store::Store;
use mssb_core::values::Values;

#[test]
fn the_source_says_what_the_disc_holds() {
    let Some(root) = std::env::var_os("MSSB_DECOMP").map(PathBuf::from) else {
        eprintln!("skipped: set MSSB_DECOMP to a decomp folder with the disc extracted");
        return;
    };
    for release in ["GYQE01", "GYQJ01", "GYQP01"] {
        // a folder can have the files of some releases only
        if !root.join("orig").join(release).join("sys").is_dir() {
            eprintln!("skipped {release}: its disc isn't extracted");
            continue;
        }
        let game = Game::open_project(&root, Some(release));
        let st = Store::open(None, None, Some(game)).unwrap();
        let values = Values::open(&st.game, &st.layout).unwrap();
        assert!(values.list().version_ok, "{release}: no tables");
        let changed = values.modified();
        let n = changed.len();
        assert!(changed.is_empty(), "{release}, {n} tables: {changed:?}");
        for sid in 0..7 {
            let park = park_parts::park(&st.game, &st.layout, sid).unwrap();
            assert_eq!(park.why, None, "{release}: park {sid}");
            assert_eq!(park.points.len(), 5, "{release}: park {sid}");
            // how it behaves: the ball first, and in the European version for 50 and 60 Hz.
            // How it looks is beside that, and can be 0: a black light, no fog
            const LOOK: [&str; 3] = ["Fog, sky and sun", "Light", "Footprints"];
            let (look, plays): (Vec<_>, Vec<_>) =
                park.rules.iter().partition(|r| LOOK.contains(&r.item));
            assert!(!look.is_empty(), "{release}: park {sid} has no look");
            assert_eq!(
                plays.len(),
                [1, 3, 1, 2, 1, 2, 2][sid],
                "{release}: park {sid}"
            );
            for r in &park.rules {
                assert!(r.edit.ok && !r.changed, "{release}: {} {:?}", r.id, r.edit);
                for x in &r.rules {
                    let n = &x.number;
                    let fits = (n.min..=n.max).contains(&x.value)
                        && (x.value > 0.0 || LOOK.contains(&r.item));
                    assert!(fits, "{release}: {} {} is {}", r.id, n.id, x.value);
                }
            }
            for k in park.kinds {
                assert!(k.edit.ok && !k.changed, "{release}: {} {:?}", k.id, k.edit);
                let n = k.parts.len();
                assert!(n > 0 && n >= k.min && n <= k.max, "{release}: {n} {}", k.id);
            }
        }
    }
}
