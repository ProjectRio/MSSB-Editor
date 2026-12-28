//! Where the players of a park come out of the dugouts and go back into them: a place for each
//! team, in `dugoutCoordinates`.

use std::collections::BTreeMap;

use anyhow::Result;

use super::{can_edit, flip, kept, By, Can, Draft, Edit, Grid, Kind, Part};
use crate::edit::edit_error;
use crate::values::{Change, Values};

pub const ID: &str = "dugouts";
pub const TABLE: &str = "dugoutCoordinates";
/// By `battingTeamIsHome`.
const TEAMS: [&str; 2] = ["of the away team", "of the home team"];
/// The numbers of a park: x and z for each team.
const EACH: usize = 4;
const PARKS: usize = 7;
const FARTHEST: f64 = 130.0;

pub struct Now {
    grid: Grid,
    sid: usize,
}

impl Now {
    /// None for a game without the table.
    pub fn read(v: &Values<'_>, sid: usize) -> Option<Now> {
        let grid = Grid::open(v, TABLE).ok()?;
        let fits = grid.table.values.len() == PARKS * EACH && sid < PARKS;
        fits.then_some(Now { grid, sid })
    }

    fn at(&self, n: usize, original: bool) -> f64 {
        let (g, i) = (&self.grid, self.sid * EACH + n);
        let rows = if original { &g.original } else { &g.rows };
        rows[i / g.cols][i % g.cols].value
    }

    /// The park's numbers, for the stamp.
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        (0..EACH).map(|n| self.at(n, false))
    }

    pub fn kind(&self, view_only: bool) -> Kind {
        let fixed = || Can::no("Each team has one dugout.", None);
        let part = |t: usize| Part {
            row: Some(t),
            pos: [self.at(t * 2, false), 0.0, flip(self.at(t * 2 + 1, false))],
            rot: 0.0,
            scale: [1.0; 3],
            fields: BTreeMap::new(),
            area: Vec::new(),
        };
        Kind {
            id: ID.into(),
            name: "Dugout".into(),
            plural: "Dugouts".into(),
            help:
                "Where a team's players come from, and where they run to when their turn is over."
                    .into(),
            layout: None,
            situation: None,
            edit: can_edit(std::slice::from_ref(&self.grid), view_only),
            min: TEAMS.len(),
            max: TEAMS.len(),
            more: fixed(),
            fewer: fixed(),
            height: Can::no("Players run on the ground.", None),
            turn: Can::no("Players run straight between it and their place.", None),
            scale: Can::no("It is a place, and has no size.", None),
            size: 1.0,
            fields: Vec::new(),
            numbers: Vec::new(),
            aims: Vec::new(),
            names: TEAMS.map(Into::into).into(),
            models: Vec::new(),
            by: By::All,
            held: Vec::new(),
            parts: (0..TEAMS.len()).map(part).collect(),
            new: None,
            changed: (0..EACH).any(|n| self.at(n, false) != self.at(n, true)),
            tables: vec![self.grid.table.table.key.clone()],
        }
    }

    fn put(&self, want: impl Iterator<Item = (usize, f64)>) -> Result<Vec<Edit>> {
        let mut out = BTreeMap::new();
        for (n, v) in want.filter(|&(n, v)| self.at(n, false) != v) {
            let i = self.sid * EACH + n;
            if let Some(why) = &self.grid.table.why_not {
                return edit_error(why.clone());
            }
            if !self.grid.writable(i) {
                return edit_error(format!(
                    "this folder's source writes a number of {TABLE} in a way the editor can't \
                     change"
                ));
            }
            out.insert(i, Change::Num(v));
        }
        if out.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![(self.grid.table.table.key.clone(), out)])
    }

    /// The edits that put them where the page wants them.
    pub fn wanted(&self, drafts: &[Draft]) -> Result<Vec<Edit>> {
        if !drafts.iter().map(|d| d.from).eq((0..TEAMS.len()).map(Some)) {
            return edit_error("each team has one dugout, and none can be added or removed");
        }
        let mut want = Vec::new();
        for (t, d) in drafts.iter().enumerate() {
            let (x, z) = (d.pos[0], flip(d.pos[2]));
            let far = x.hypot(z);
            if !far.is_finite() || far > FARTHEST {
                return edit_error(format!(
                    "a dugout can be at most {FARTHEST} m away from home plate"
                ));
            }
            want.extend([(t * 2, x), (t * 2 + 1, z)]);
        }
        self.put(want.into_iter().map(|(n, v)| {
            let same = v == self.at(n, false);
            (n, if same { v } else { kept(v) })
        }))
    }

    /// The edits that put the game's own places back.
    pub fn originals(&self) -> Result<Vec<Edit>> {
        self.put((0..EACH).map(|n| (n, self.at(n, true))))
    }
}
