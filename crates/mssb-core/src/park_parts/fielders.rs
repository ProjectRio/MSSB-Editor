//! Where the nine fielders stand. The game has one set for all stadiums, in four tables, and
//! `fielding_setStartingCoordinates` (`src/game/fielding/fielder.c`) says which it takes:
//!
//! - The pitcher and the catcher from `fieldingStartingCoords_regular`.
//! - The infield from `fielderStartingCoords_holdRunners`, which has three places for each: the
//!   usual one, one with a runner to hold before the pitch, and one during it. In a bunt the first
//!   and third basemen come from `fielderStartingCoords_bunt`.
//! - The outfield from `fielderStartingCoords_outfield`.
//!
//! `fieldingStartingCoords_regular` has the usual places of all nine too, where they run to from
//! the dugout (`moveFieldersFromDugoutToStartingPositions`). So a usual place is written to both.
//!
//! The pitcher then goes to the mound, which is a number in the code (`pitcher.c`), so moving the
//! pitcher does nothing.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use super::{can_edit, flip, kept, By, Can, Draft, Edit, Grid, Kind, Part};
use crate::edit::edit_error;
use crate::values::{Change, Values};

const REGULAR: &str = "fieldingStartingCoords_regular";
const HOLD: &str = "fielderStartingCoords_holdRunners";
const BUNT: &str = "fielderStartingCoords_bunt";
const OUTFIELD: &str = "fielderStartingCoords_outfield";
const TABLES: [&str; 4] = [REGULAR, HOLD, BUNT, OUTFIELD];

/// As the game numbers them.
const NAMES: [&str; 9] = [
    "Pitcher",
    "Catcher",
    "First baseman",
    "Second baseman",
    "Third baseman",
    "Shortstop",
    "Left fielder",
    "Center fielder",
    "Right fielder",
];
/// The parks end at about 130, and nobody can stand behind the catcher's wall.
const FARTHEST: f64 = 130.0;

/// Why the pitcher, who is the first of the usual places, stays.
const PITCHER: &str = "The pitcher always throws from the mound, which is set in the game's code.";

/// When they stand there: the id of the choice on the page, and its name.
pub const SITUATIONS: [(&str, &str); 4] = [
    ("fielders", "Normal"),
    ("fielders-before", "Runner on base, before the pitch"),
    ("fielders-during", "Runner on base, during the pitch"),
    ("fielders-bunt", "Bunt"),
];

const HELP: [&str; 4] = [
    "All stadiums share these places.",
    "All stadiums share these places. The first and third basemen stand here while a runner is on \
     their base. With a runner on second, the second baseman does for a right-handed batter, and \
     the shortstop for a left-handed one.",
    "All stadiums share these places. Who stands here is as before the pitch. When the runner on \
     first steals, the second baseman or the shortstop runs to second base instead.",
    "All stadiums share these places. The first and third basemen run here when the batter bunts.",
];

/// The number of a table in [`TABLES`], and of a value in it.
type Cell = (usize, usize);
/// A fielder, and where its place is written: the cells of the x.
type Spot = (usize, Vec<Cell>);

/// The fielders of a situation, each with where the tables have its place: the table and the
/// number of its x. The game takes the first.
fn spots(situation: usize) -> Vec<Spot> {
    let usual = |f: usize| match f {
        0 | 1 => vec![(0, f * 2)],
        2..=5 => vec![(1, (f - 2) * 6), (0, f * 2)],
        _ => vec![(3, (f - 6) * 2), (0, f * 2)],
    };
    match situation {
        0 => (0..9).map(|f| (f, usual(f))).collect(),
        3 => [2, 4].map(|f| (f, vec![(2, (f - 2) * 2)])).into(),
        column => (2..6)
            .map(|f| (f, vec![(1, (f - 2) * 6 + column * 2)]))
            .collect(),
    }
}

/// The tables as they are.
pub struct Now {
    grids: Vec<Grid>,
}

impl Now {
    /// None for a game without them, such as a demo.
    pub fn read(v: &Values<'_>) -> Option<Now> {
        let grids: Option<Vec<Grid>> = TABLES.iter().map(|t| Grid::open(v, t).ok()).collect();
        let sizes = [18, 24, 8, 8];
        let grids = grids?;
        let fits = |(g, n): (&Grid, usize)| g.table.values.len() == n;
        grids.iter().zip(sizes).all(fits).then_some(Now { grids })
    }

    fn at(&self, (table, i): Cell, original: bool) -> f64 {
        let g = &self.grids[table];
        let rows = if original { &g.original } else { &g.rows };
        rows[i / g.cols][i % g.cols].value
    }

    /// Every number, for the stamp.
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        let rows = self.grids.iter().flat_map(|g| &g.rows);
        rows.flatten().map(|c| c.value)
    }

    fn changed(&self, situation: usize) -> bool {
        let mut all = spots(situation).into_iter().flat_map(|(_, at)| at);
        all.any(|(t, i)| (0..2).any(|n| self.at((t, i + n), false) != self.at((t, i + n), true)))
    }

    pub fn kinds(&self, view_only: bool) -> Vec<Kind> {
        let fixed = || Can::no("There are nine fielders.", None);
        let each = SITUATIONS.iter().enumerate();
        each.map(|(s, (id, _))| {
            let spots = spots(s);
            let part = |(row, (_, at)): (usize, &Spot)| {
                let (t, i) = at[0];
                Part {
                    row: Some(row),
                    pos: [
                        self.at((t, i), false),
                        0.0,
                        flip(self.at((t, i + 1), false)),
                    ],
                    rot: 0.0,
                    scale: [1.0; 3],
                    fields: BTreeMap::new(),
                    area: Vec::new(),
                }
            };
            Kind {
                id: id.to_string(),
                name: "Fielder".into(),
                plural: "Fielders".into(),
                help: HELP[s].into(),
                layout: None,
                situation: Some(id),
                edit: can_edit(&self.grids, view_only),
                min: spots.len(),
                max: spots.len(),
                more: fixed(),
                fewer: fixed(),
                height: Can::no("Fielders stand on the ground.", None),
                turn: Can::no("The game turns them itself.", None),
                scale: Can::no("A fielder is as large as the character.", None),
                size: 1.0,
                fields: Vec::new(),
                numbers: Vec::new(),
                aims: Vec::new(),
                names: spots.iter().map(|(f, _)| NAMES[*f].into()).collect(),
                models: Vec::new(),
                by: By::All,
                held: if s == 0 {
                    vec![(0, PITCHER.into())]
                } else {
                    Vec::new()
                },
                parts: spots.iter().enumerate().map(part).collect(),
                new: None,
                changed: self.changed(s),
                tables: self.keys(s),
            }
        })
        .collect()
    }

    /// The keys of the tables that a situation is in.
    fn keys(&self, situation: usize) -> Vec<String> {
        let used: BTreeSet<usize> = spots(situation)
            .iter()
            .flat_map(|(_, at)| at.iter().map(|a| a.0))
            .collect();
        let key = |t: usize| self.grids[t].table.table.key.clone();
        used.into_iter().map(key).collect()
    }

    /// The tables that a change of these kinds can reach.
    pub fn tables(&self, only: &BTreeSet<String>) -> Vec<String> {
        let all = SITUATIONS.iter().enumerate();
        all.filter(|(_, (id, _))| only.contains(*id))
            .flat_map(|(s, _)| self.keys(s))
            .collect()
    }

    /// The edits that put `want` at these places.
    fn put(&self, want: Vec<(Cell, f64)>) -> Result<Vec<Edit>> {
        let mut out: BTreeMap<usize, BTreeMap<usize, Change>> = BTreeMap::new();
        for ((t, i), v) in want {
            let g = &self.grids[t];
            if self.at((t, i), false) == v {
                continue;
            }
            if let Some(why) = &g.table.why_not {
                return edit_error(why.clone());
            }
            if !g.writable(i) {
                return edit_error(format!(
                    "this folder's source writes a number of {} in a way the editor can't change",
                    TABLES[t]
                ));
            }
            out.entry(t).or_default().insert(i, Change::Num(v));
        }
        let key = |t: usize| self.grids[t].table.table.key.clone();
        Ok(out.into_iter().map(|(t, e)| (key(t), e)).collect())
    }

    /// The edits that make the kind `id` as the page wants it. None for another kind.
    pub fn wanted(&self, id: &str, drafts: &[Draft]) -> Result<Option<Vec<Edit>>> {
        let Some(s) = SITUATIONS.iter().position(|(i, _)| *i == id) else {
            return Ok(None);
        };
        let spots = spots(s);
        let rows = drafts.iter().map(|d| d.from);
        if !rows.eq((0..spots.len()).map(Some)) {
            return edit_error("there are nine fielders, and none can be added or removed");
        }
        let mut want = Vec::new();
        for ((f, at), d) in spots.iter().zip(drafts) {
            let (x, z) = (d.pos[0], flip(d.pos[2]));
            let now = |n: usize| self.at((at[0].0, at[0].1 + n), false);
            // one that wasn't moved keeps what it has, wherever that is
            if x == now(0) && z == now(1) {
                continue;
            }
            if *f == 0 {
                return edit_error(PITCHER);
            }
            let far = x.hypot(z);
            if !far.is_finite() || far > FARTHEST {
                return edit_error(format!(
                    "the {} can be at most {FARTHEST} m away from home plate",
                    NAMES[*f].to_lowercase()
                ));
            }
            for &(t, i) in at {
                want.push(((t, i), kept(x)));
                want.push(((t, i + 1), kept(z)));
            }
        }
        self.put(want).map(Some)
    }

    /// The edits that put the game's own places back.
    pub fn originals(&self, only: &BTreeSet<String>) -> Result<Vec<Edit>> {
        let each = SITUATIONS.iter().enumerate();
        let mine = each.filter(|(_, (id, _))| only.contains(*id));
        let cells = mine
            .flat_map(|(s, _)| spots(s))
            .flat_map(|(_, at)| at)
            .flat_map(|(t, i)| [(t, i), (t, i + 1)]);
        self.put(cells.map(|at| (at, self.at(at, true))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::Table;
    use serde_json::Value;

    fn now() -> Now {
        let grid = |cols: usize, values: Vec<f64>| {
            let values: Vec<Value> = values.into_iter().map(Value::from).collect();
            Grid::new(Table {
                cols: (0..cols).map(|c| c.to_string()).collect(),
                original: values.clone(),
                values,
                ..Table::default()
            })
            .unwrap()
        };
        let count = |from: usize, n: usize| (from..from + n).map(|v| v as f64).collect();
        let mut hold: Vec<f64> = count(50, 24);
        let regular: Vec<f64> = count(0, 18);
        for f in 0..4 {
            hold[f * 6..f * 6 + 2].copy_from_slice(&regular[f * 2 + 4..f * 2 + 6]);
        }
        let mut outfield = regular[12..].to_vec();
        outfield.extend([0.0, 0.0]);
        Now {
            grids: vec![
                grid(2, regular),
                grid(2, hold),
                grid(2, count(80, 8)),
                grid(1, outfield),
            ],
        }
    }

    fn drafts(k: &Kind) -> Vec<Draft> {
        let all = k.parts.iter();
        all.map(|p| Draft {
            from: p.row,
            pos: p.pos,
            rot: 0.0,
            scale: p.scale,
            fields: BTreeMap::new(),
            area: None,
        })
        .collect()
    }

    /// Which numbers of which table changed. The tables here have no keys, so they go by order.
    fn cells(edits: Option<Vec<Edit>>) -> Vec<Vec<usize>> {
        let all = edits.unwrap().into_iter();
        all.map(|(_, e)| e.into_keys().collect()).collect()
    }

    #[test]
    fn a_usual_place_goes_into_both_tables() {
        let n = now();
        let k = n.kinds(false);
        assert_eq!(
            k.iter().map(|k| k.parts.len()).collect::<Vec<_>>(),
            [9, 4, 4, 2]
        );
        let mut d = drafts(&k[0]);
        assert!(cells(n.wanted("fielders", &d).unwrap()).is_empty());
        d[0].pos[0] = 1.5; // the pitcher
        assert!(n.wanted("fielders", &d).is_err());
        d[0].pos[0] = 0.0;
        d[1].pos[0] = 1.5; // the catcher, in one table
        assert_eq!(cells(n.wanted("fielders", &d).unwrap()), [vec![2]]);
        d[3].pos = [-9.0, 0.0, -30.0]; // the second baseman
        assert_eq!(
            cells(n.wanted("fielders", &d).unwrap()),
            [vec![2, 6, 7], vec![6, 7]]
        );
        d[8].pos[2] = -70.0; // the right fielder
        assert_eq!(
            cells(n.wanted("fielders", &d).unwrap()),
            [vec![2, 6, 7, 17], vec![6, 7], vec![5]]
        );
        d[8].pos[2] = -170.0;
        assert!(n.wanted("fielders", &d).is_err());
        d.pop();
        assert!(n.wanted("fielders", &d).is_err());
        assert!(n.wanted("thwomps", &[]).unwrap().is_none());
    }

    #[test]
    fn the_other_situations_have_their_own() {
        let n = now();
        let k = n.kinds(false);
        for (s, cell) in [(1, 14), (2, 16)] {
            let mut d = drafts(&k[s]);
            d[2].pos[0] = -20.0; // the third baseman
            assert_eq!(cells(n.wanted(SITUATIONS[s].0, &d).unwrap()), [vec![cell]]);
        }
        let mut d = drafts(&k[3]);
        d[1].pos[2] = -20.0; // the third baseman, whose row isn't the next one
        assert_eq!(cells(n.wanted("fielders-bunt", &d).unwrap()), [vec![5]]);
    }
}
