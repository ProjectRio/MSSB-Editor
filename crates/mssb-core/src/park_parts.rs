//! The things that stand in each park: Thwomps, trees, blocks, barrel cannons. What there is,
//! where it is, what can be done with it, and writing it back.
//!
//! The game keeps them in tables of game.rel, one row for each, with a row that ends the list.
//! Adding and removing is moving that last row. How many rows a park takes comes from its code
//! in the decomp (`src/game/stadium/sta_c*.c`): the size of the table, the models and
//! animations loaded for each row, and what else counts on the rows. `kinds` says so for each.
//!
//! The tables are read and written through [`Values`], so this works the same for an extracted
//! disc and for a decomp folder.
//!
//! Places are given in the viewer's space: x, -y, -z and a turn about Y the other way.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::disc::sha1_hex;
use crate::edit::edit_error;
use crate::game::Game;
use crate::layout::Layout;
use crate::values::{Change, Choice, Table, Values};

mod kinds;
use kinds::{Ends, FieldDef, KindDef, Model, With, KINDS, TOY_LAYOUTS};

/// How far from home plate a thing can be put. The parks end at about 130.
const FARTHEST: f64 = 500.0;
/// The corners of the area a Klaptrap walks in.
const CORNERS: usize = 4;

/// Whether something can be done, why not, and what it would take.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Can {
    pub ok: bool,
    pub why: Option<String>,
    /// `mod`: a change to the game's code. `folder`: the game has to be extracted first.
    pub needs: Option<&'static str>,
}

impl Can {
    fn yes() -> Can {
        Can {
            ok: true,
            ..Can::default()
        }
    }

    fn no(why: impl Into<String>, needs: Option<&'static str>) -> Can {
        Can {
            ok: false,
            why: Some(why.into()),
            needs,
        }
    }
}

/// One thing, or how a new one starts out.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// Its row now. None for a new one.
    pub row: Option<usize>,
    pub pos: [f64; 3],
    pub rot: f64,
    pub scale: [f64; 3],
    pub fields: BTreeMap<String, f64>,
    /// The corners of the area it walks in: x and z.
    pub area: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub options: Vec<(f64, String)>,
    pub layout: Option<String>,
}

/// What picks the model of one of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// They all have the first.
    All,
    /// The row it is in.
    Row,
    /// The value of its field, of the layout shown.
    Field,
}

/// A place on the field that the game counts on.
#[derive(Debug, Clone, Serialize)]
pub struct Point {
    pub name: String,
    /// `base` or `fielder`.
    pub what: &'static str,
    pub pos: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub plural: String,
    pub help: String,
    pub layout: Option<String>,
    /// Whether any can be changed at all.
    pub edit: Can,
    pub min: usize,
    pub max: usize,
    /// What to say about one more than `max`, and one fewer than `min`.
    pub more: Can,
    pub fewer: Can,
    pub height: Can,
    pub turn: Can,
    pub scale: Can,
    /// How large the game draws the model.
    pub size: f64,
    pub fields: Vec<Field>,
    /// What each row is called, when they aren't alike.
    pub names: Vec<String>,
    /// The models one is drawn with, of day and night. `by` says what the number before them is.
    pub models: Vec<(f64, Vec<u32>)>,
    pub by: By,
    pub parts: Vec<Part>,
    /// What a new one starts as. None for a kind that can't have more.
    pub new: Option<Part>,
    /// Whether it differs from the original game.
    pub changed: bool,
    pub tables: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Park {
    pub kinds: Vec<Kind>,
    /// Sets a park has more than one of: the id a kind or field gives as its layout, and a name.
    pub layouts: Vec<(&'static str, &'static str)>,
    pub points: Vec<Point>,
    /// Tells what was read apart from what is there when it is saved.
    pub stamp: String,
    /// Why there is nothing to show, when there isn't.
    pub why: Option<String>,
}

/// A thing as the page wants it.
#[derive(Debug, Clone, Deserialize)]
pub struct Draft {
    /// The row it was or was copied from. None starts from the game's own first one.
    pub from: Option<usize>,
    pub pos: [f64; 3],
    pub rot: f64,
    pub scale: [f64; 3],
    pub fields: BTreeMap<String, f64>,
}

/// A value of a row, with its name when the source writes one.
#[derive(Debug, Clone, Default, PartialEq)]
struct Cell {
    value: f64,
    name: Option<String>,
}

impl From<f64> for Cell {
    fn from(value: f64) -> Cell {
        Cell { value, name: None }
    }
}

type Row = Vec<Cell>;

/// A table cut into rows.
struct Grid {
    table: Table,
    cols: usize,
    rows: Vec<Row>,
    original: Vec<Row>,
}

impl Grid {
    fn open(v: &Values<'_>, name: &str) -> Result<Grid> {
        let key = v
            .key_of(name)
            .ok_or_else(|| anyhow!("this game has no table {name}"))?;
        Grid::new(v.table(&key)?).ok_or_else(|| anyhow!("{name} isn't a table of numbers"))
    }

    fn new(table: Table) -> Option<Grid> {
        let cols = table.cols.len();
        let named = |i: usize, v: &Value| {
            let value = v.as_f64()?;
            let list = table.choose.get(i).copied().flatten();
            let is = |c: &&Choice| c.value == value;
            let name = list.and_then(|l| table.choices[l].iter().find(is));
            let plain = table.plain.contains(&i);
            Some(Cell {
                value,
                name: name.filter(|_| !plain).map(|c| c.name.clone()),
            })
        };
        let cut = |v: &[Value]| -> Option<Vec<Row>> {
            let all: Option<Vec<Cell>> = v.iter().enumerate().map(|(i, v)| named(i, v)).collect();
            Some(all?.chunks(cols.max(1)).map(<[Cell]>::to_vec).collect())
        };
        let (rows, original) = (cut(&table.values)?, cut(&table.original)?);
        Some(Grid {
            cols,
            rows,
            original,
            table,
        })
    }

    fn col(&self, name: &str) -> Result<usize> {
        let at = self.table.cols.iter().position(|c| c == name);
        at.ok_or_else(|| anyhow!("{} has no {name}", self.table.table.name))
    }

    /// Whether the cell can be written.
    fn writable(&self, i: usize) -> bool {
        !self.table.locked.contains(&i) || self.table.open.is_some_and(|from| i >= from)
    }

    /// The edits that make the table hold `rows`.
    fn edits(&self, rows: &[Row]) -> Result<BTreeMap<usize, Change>> {
        let mut out = BTreeMap::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, new) in row.iter().enumerate() {
                let i = r * self.cols + c;
                if self.rows[r][c].value == new.value {
                    continue;
                }
                if !self.writable(i) {
                    return edit_error(format!(
                        "this folder's source writes {} of row {} of {} in a way the editor \
                         can't change",
                        self.table.cols[c],
                        r + 1,
                        self.table.table.name
                    ));
                }
                let list = self.table.choose.get(i).copied().flatten();
                let known = |n: &String| {
                    list.is_some_and(|l| self.table.choices[l].iter().any(|c| c.name == *n))
                };
                let change = match new.name.clone().filter(known) {
                    Some(n) => Change::Text(n),
                    None => Change::Num(new.value),
                };
                out.insert(i, change);
            }
        }
        Ok(out)
    }
}

/// The other way around. `-0.0` and `0.0` are one place.
fn flip(v: f64) -> f64 {
    0.0 - v
}

/// A kind's tables as they are now.
struct Now {
    grids: Vec<Grid>,
    pos: [usize; 3],
    turn: Option<(usize, usize, bool)>,
    scale: Option<[usize; 3]>,
    fields: Vec<(usize, usize)>,
    /// How many there are.
    count: usize,
}

fn columns(g: &Grid, names: [&str; 3]) -> Result<[usize; 3]> {
    Ok([g.col(names[0])?, g.col(names[1])?, g.col(names[2])?])
}

/// The tables that go with a kind's own.
fn also(with: With) -> &'static [&'static str] {
    match with {
        With::Post => &["chompRightHomePos", "chompLeftHomePos"],
        With::Zone => &["klaptrapZones"],
        With::Nothing | With::GroupIsRow => &[],
    }
}

fn all_tables(k: &KindDef) -> impl Iterator<Item = &'static str> {
    k.tables.iter().chain(also(k.with)).copied()
}

impl Now {
    fn read(v: &Values<'_>, k: &KindDef) -> Result<Now> {
        let grids: Result<_> = all_tables(k).map(|n| Grid::open(v, n)).collect();
        Now::from(k, grids?)
    }

    fn from(k: &KindDef, grids: Vec<Grid>) -> Result<Now> {
        let main = &grids[0];
        let count = match k.ends {
            Ends::Never => k.max,
            Ends::Type(t) => {
                let at = main.col("type")?;
                let end = main.rows.iter().position(|r| r[at].value == t);
                end.ok_or_else(|| anyhow!("{} has no end", k.tables[0]))?
            }
        };
        let fields = k.fields.iter();
        Ok(Now {
            pos: columns(main, k.pos)?,
            turn: match k.turn {
                Some((t, c, same)) => Some((t, grids[t].col(c)?, same)),
                None => None,
            },
            scale: match k.scale {
                Some(names) => Some(columns(main, names)?),
                None => None,
            },
            fields: fields
                .map(|f| Ok((f.table, grids[f.table].col(f.col)?)))
                .collect::<Result<_>>()?,
            count,
            grids,
        })
    }

    /// The row of one thing in each of the kind's own tables. None: the first one of the
    /// original game.
    fn rows(&self, k: &KindDef, row: Option<usize>) -> Vec<Row> {
        let pick = |g: &Grid| match row {
            Some(r) => g.rows[r].clone(),
            None => g.original[0].clone(),
        };
        self.grids[..k.tables.len()].iter().map(pick).collect()
    }

    /// The four corners that go with a Klaptrap's row.
    fn corners(&self, k: &KindDef, row: Option<usize>, zone: &Cell) -> &[Row] {
        let zones = &self.grids[k.tables.len()];
        let all = match row {
            Some(_) => &zones.rows,
            None => &zones.original,
        };
        let at = zone.value as usize * CORNERS;
        all.get(at..at + CORNERS).unwrap_or(&[])
    }

    fn part(&self, k: &KindDef, row: Option<usize>) -> Result<Part> {
        let rows = self.rows(k, row);
        let [x, y, z] = self.pos.map(|c| rows[0][c].value);
        let fields = k.fields.iter().zip(&self.fields);
        let fields: BTreeMap<_, _> = fields
            .map(|(f, &(t, c))| (f.id.to_string(), rows[t][c].value))
            .collect();
        let area = match k.with {
            With::Zone => {
                let zone = &rows[0][self.grids[0].col("zone")?];
                let corners = self.corners(k, row, zone).iter();
                corners.map(|c| [c[0].value, flip(c[1].value)]).collect()
            }
            _ => Vec::new(),
        };
        let turned = |v: f64, same: bool| if same { v } else { flip(v) };
        Ok(Part {
            row,
            pos: [x, turned(y, k.y_up), flip(z)],
            rot: self
                .turn
                .map_or(0.0, |(t, c, same)| turned(rows[t][c].value, same)),
            scale: self
                .scale
                .map_or([1.0; 3], |cols| cols.map(|c| rows[0][c].value)),
            fields,
            area,
        })
    }
}

fn kinds(sid: usize) -> &'static [KindDef] {
    KINDS.get(sid).copied().unwrap_or(&[])
}

fn stamp(all: &[Now]) -> String {
    let mut b = Vec::new();
    for g in all.iter().flat_map(|n| &n.grids) {
        for c in g.rows.iter().flatten() {
            b.extend(c.value.to_bits().to_be_bytes());
        }
    }
    sha1_hex(&b)
}

fn read_all(v: &Values<'_>, sid: usize) -> Result<Vec<Now>> {
    kinds(sid).iter().map(|k| Now::read(v, k)).collect()
}

fn kind(k: &KindDef, n: &Now, view_only: bool) -> Result<Kind> {
    let locked = n.grids.iter().find_map(|g| g.table.why_not.clone());
    let edit = match locked {
        _ if view_only => Can::no(
            "A disc image can only be looked at. Extract the game to change it.",
            Some("folder"),
        ),
        Some(why) => Can::no(why, None),
        None => Can::yes(),
    };
    // more than the code has room for takes a change to the code
    let limit = |why: &str| match why {
        "" => Can::yes(),
        why => Can::no(why, Some("mod")),
    };
    let used = |used: bool, what: &str| match used {
        true => Can::yes(),
        false => Can::no(
            format!("The game has no {what} for a {}.", k.name.to_lowercase()),
            None,
        ),
    };
    let field = |f: &FieldDef| Field {
        id: f.id.into(),
        label: f.label.into(),
        options: f.options.iter().map(|(v, l)| (*v, l.to_string())).collect(),
        layout: f.layout.map(Into::into),
    };
    let (by, models) = match &k.model {
        Model::All(s) => (By::All, vec![(0.0, s.to_vec())]),
        Model::Row(v) => {
            let each = v.iter().enumerate();
            (By::Row, each.map(|(n, s)| (n as f64, s.to_vec())).collect())
        }
        Model::Field(v) => (By::Field, v.iter().map(|(n, s)| (*n, s.to_vec())).collect()),
    };
    Ok(Kind {
        id: k.id.into(),
        name: k.name.into(),
        plural: k.plural.into(),
        help: k.help.into(),
        layout: k.layout.map(Into::into),
        edit,
        min: k.min,
        max: k.max,
        more: limit(k.most),
        fewer: limit(k.least),
        height: match k.height {
            true => Can::yes(),
            false => Can::no("It stays on the ground.", None),
        },
        turn: used(n.turn.is_some(), "turn"),
        scale: used(n.scale.is_some(), "size"),
        size: k.size,
        fields: k.fields.iter().map(field).collect(),
        names: k.names.iter().map(|n| n.to_string()).collect(),
        models,
        by,
        parts: (0..n.count)
            .map(|r| n.part(k, Some(r)))
            .collect::<Result<_>>()?,
        new: match k.min == k.max {
            true => None,
            false => Some(n.part(k, None)?),
        },
        changed: n.grids.iter().any(|g| g.table.table.changed),
        tables: n.grids.iter().map(|g| g.table.table.key.clone()).collect(),
    })
}

/// The bases, the mound and where the fielders start.
fn points(v: &Values<'_>) -> Vec<Point> {
    let tables: [(_, &[&str], _); 2] = [
        (
            "base_MoundCoordinates",
            &["Home", "First base", "Second base", "Third base", "Mound"],
            "base",
        ),
        ("fieldingStartingCoords_regular", &[], "fielder"),
    ];
    let mut out = Vec::new();
    for (table, names, what) in tables {
        let Ok(g) = Grid::open(v, table) else {
            continue;
        };
        for (i, row) in g.rows.iter().enumerate() {
            let name = names.get(i).map(|n| n.to_string());
            let name = name.or_else(|| g.table.rows.get(i).cloned());
            if let ([x, z], Some(name)) = (row.as_slice(), name) {
                out.push(Point {
                    name,
                    what,
                    pos: [x.value, flip(z.value)],
                });
            }
        }
    }
    out
}

/// What stands in a park.
pub fn park(game: &Game, layout: &Layout, sid: usize) -> Result<Park> {
    let v = Values::open(game, layout)?;
    let all = match read_all(&v, sid) {
        Ok(a) => a,
        // a demo, a changed game, a folder of another version of the decomp
        Err(e) => {
            return Ok(Park {
                kinds: Vec::new(),
                layouts: Vec::new(),
                points: Vec::new(),
                stamp: String::new(),
                why: Some(format!("{e:#}")),
            })
        }
    };
    let view_only = !game.project() && !game.writable();
    let each = kinds(sid).iter().zip(&all);
    Ok(Park {
        kinds: each
            .map(|(k, n)| kind(k, n, view_only))
            .collect::<Result<_>>()?,
        layouts: match sid {
            6 => TOY_LAYOUTS.to_vec(),
            _ => Vec::new(),
        },
        points: points(&v),
        stamp: stamp(&all),
        why: None,
    })
}

/// A row with some of its values moved, as the f32 the game keeps would be.
fn moved<const N: usize>(row: &Row, by: [(usize, f64); N]) -> Row {
    let mut row = row.clone();
    for (c, by) in by.into_iter().filter(|(_, by)| *by != 0.0) {
        let v = (row[c].value + by) as f32;
        row[c] = v.to_string().parse().unwrap_or(v as f64).into();
    }
    row
}

fn check(k: &KindDef, n: &Now, d: &Draft) -> Result<()> {
    if d.from.is_some_and(|r| r >= n.count) {
        return edit_error("the park has changed since it was opened here");
    }
    let mut all = d.pos.iter().chain(&d.scale).chain([&d.rot]);
    if all.any(|v| !v.is_finite()) {
        return edit_error("a place has to be a number");
    }
    if d.pos.iter().any(|v| v.abs() > FARTHEST) {
        return edit_error(format!(
            "{} can be at most {FARTHEST} away from home plate",
            k.plural
        ));
    }
    if d.scale.iter().any(|v| *v <= 0.0 || *v > 100.0) {
        return edit_error("a size has to be more than 0 and at most 100");
    }
    Ok(())
}

/// One thing's row in each of the kind's own tables, as `d` wants it. Only what the page
/// changed is written, because what it was shown can have been rounded.
fn rows_of(k: &KindDef, n: &Now, d: &Draft, was: &Part) -> Result<Vec<Row>> {
    let mut rows = n.rows(k, d.from);
    let mut put = |t: usize, c: usize, now: f64, was: f64, same: bool| {
        if now != was {
            // the f32 the game keeps, so that what is saved is what is read back
            let v = (if same { now } else { flip(now) }) as f32;
            rows[t][c] = v.to_string().parse().unwrap_or(v as f64).into();
        }
    };
    put(0, n.pos[0], d.pos[0], was.pos[0], true);
    if k.height {
        put(0, n.pos[1], d.pos[1], was.pos[1], k.y_up);
    }
    put(0, n.pos[2], d.pos[2], was.pos[2], false);
    if let Some((t, c, same)) = n.turn {
        put(t, c, d.rot, was.rot, same);
    }
    for (i, c) in n.scale.into_iter().flatten().enumerate() {
        put(0, c, d.scale[i], was.scale[i], true);
    }
    for (f, &(t, c)) in k.fields.iter().zip(&n.fields) {
        let Some(&v) = d.fields.get(f.id).filter(|v| **v != was.fields[f.id]) else {
            continue;
        };
        if !f.options.iter().any(|(o, _)| *o == v) {
            return edit_error(format!("a {} can't be that", k.name.to_lowercase()));
        }
        let list = n.grids[t].table.choose.get(c).copied().flatten();
        let named = list.and_then(|l| {
            let mut all = n.grids[t].table.choices[l].iter();
            all.find(|c| c.value == v)
        });
        rows[t][c] = Cell {
            value: v,
            name: named.map(|c| c.name.clone()),
        };
        // one on the ground is drawn there, whatever its height is
        if k.id == "star-panels" && v == 5.0 {
            rows[0][n.pos[1]] = (-0.02).into();
        }
    }
    Ok(rows)
}

/// All the rows of a kind's tables with `drafts` in them.
fn arrange(k: &KindDef, n: &Now, drafts: &[Draft]) -> Result<Vec<Vec<Row>>> {
    let own = k.tables.len();
    if drafts.len() > k.max {
        return edit_error(k.most);
    }
    if drafts.len() < k.min {
        return edit_error(k.least);
    }
    let mut out: Vec<Vec<Row>> = n.grids.iter().map(|g| g.rows.clone()).collect();
    let mut things: Vec<Vec<Row>> = Vec::new();
    let mut zones: Vec<Row> = Vec::new();
    for (at, d) in drafts.iter().enumerate() {
        check(k, n, d)?;
        let was = n.part(k, d.from)?;
        let mut rows = rows_of(k, n, d, &was)?;
        let (dx, dz) = (d.pos[0] - was.pos[0], flip(d.pos[2] - was.pos[2]));
        match k.with {
            With::Nothing => {}
            With::GroupIsRow => {
                let c = n.grids[0].col("group")?;
                rows[0][c].value = (at + 1).min(9) as f64;
            }
            With::Zone => {
                let c = n.grids[0].col("zone")?;
                let corners = n.corners(k, d.from, &rows[0][c]).iter();
                zones.extend(corners.map(|r| moved(r, [(0, dx), (1, dz)])));
                rows[0][c].value = at as f64;
            }
            With::Post => {
                let right = rows[0][n.grids[0].col("isRightSide")?].value != 0.0;
                if d.pos[0] == 0.0 || (d.pos[0] > 0.0) != right {
                    return edit_error("a Chain Chomp has to stay on its own side of the field");
                }
                let post = &mut out[own + usize::from(!right)];
                for (r, by) in [(0, dx), (2, dz)] {
                    post[r] = moved(&post[r], [(0, by)]);
                }
            }
        }
        things.push(rows);
    }
    if !zones.is_empty() {
        // the areas nobody walks in any more stay as they are
        out[own][..zones.len()].clone_from_slice(&zones);
    }
    for (t, table) in out[..own].iter_mut().enumerate() {
        let size = table.len();
        let mut new: Vec<Row> = things.iter().map(|rows| rows[t].clone()).collect();
        // what ends the list, and the pieces and the shadow behind the garden's blocks
        new.extend(table.drain(..).skip(n.count));
        let blank = |r: &Row| r.iter().all(|c| c.value == 0.0);
        while new.len() > size && new.last().is_some_and(blank) {
            new.pop();
        }
        if new.len() > size {
            return edit_error(k.most);
        }
        new.resize(size, vec![Cell::default(); n.grids[t].cols]);
        *table = new;
    }
    Ok(out)
}

/// The tables that a change of these kinds can reach.
pub fn tables(v: &Values<'_>, sid: usize, only: &BTreeSet<String>) -> Vec<String> {
    let of = kinds(sid).iter().filter(|k| only.contains(k.id));
    of.flat_map(all_tables)
        .filter_map(|t| v.key_of(t))
        .collect()
}

/// Writes a park's things as the page wants them. `was` is the stamp of what it was shown.
/// Nothing is written unless all of it can be.
pub fn save(
    game: &Game,
    layout: &Layout,
    sid: usize,
    was: &str,
    drafts: &BTreeMap<String, Vec<Draft>>,
) -> Result<()> {
    let mut edits = Vec::new();
    {
        let v = Values::open(game, layout)?;
        let all = read_all(&v, sid)?;
        if stamp(&all) != was {
            return edit_error("the park has changed since it was opened here, so reload it first");
        }
        let known = |id: &String| kinds(sid).iter().any(|k| k.id == *id);
        if let Some(id) = drafts.keys().find(|id| !known(id)) {
            return edit_error(format!("this park has no {id}"));
        }
        for (k, n) in kinds(sid).iter().zip(&all) {
            let Some(d) = drafts.get(k.id) else {
                continue;
            };
            for (g, rows) in n.grids.iter().zip(arrange(k, n, d)?) {
                let e = g.edits(&rows)?;
                if e.is_empty() {
                    continue;
                }
                if let Some(why) = &g.table.why_not {
                    return edit_error(why.clone());
                }
                edits.push((g.table.table.key.clone(), e));
            }
        }
    }
    for (key, e) in edits {
        // opened again each time: two tables can be in one source file
        Values::open(game, layout)?.save(&key, &e)?;
    }
    Ok(())
}

/// Puts the game's own back.
pub fn restore(game: &Game, layout: &Layout, sid: usize, only: &BTreeSet<String>) -> Result<()> {
    let all = tables(&Values::open(game, layout)?, sid, only);
    for key in all {
        Values::open(game, layout)?.restore(&key)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with these columns, and rows of zeros after the given ones.
    fn grid(cols: &[&str], rows: &[&[f64]], size: usize) -> Grid {
        let mut values: Vec<Value> = rows.concat().into_iter().map(Value::from).collect();
        values.resize(size * cols.len(), Value::from(0.0));
        Grid::new(Table {
            cols: cols.iter().map(|c| c.to_string()).collect(),
            original: values.clone(),
            values,
            ..Table::default()
        })
        .unwrap()
    }

    fn now(k: &KindDef, grids: Vec<Grid>) -> Now {
        Now::from(k, grids).unwrap()
    }

    fn find(sid: usize, id: &str) -> &'static KindDef {
        kinds(sid).iter().find(|k| k.id == id).unwrap()
    }

    fn draft(n: &Now, k: &KindDef, from: Option<usize>) -> Draft {
        let p = n.part(k, from).unwrap();
        Draft {
            from,
            pos: p.pos,
            rot: p.rot,
            scale: p.scale,
            fields: p.fields,
        }
    }

    fn numbers(rows: &[Row]) -> Vec<Vec<f64>> {
        let row = |r: &Row| r.iter().map(|c| c.value).collect();
        rows.iter().map(row).collect()
    }

    const PLANT: [&str; 6] = ["pos.x", "pos.y", "pos.z", "rotation", "type", "group"];

    fn plants() -> (&'static KindDef, Now) {
        let k = find(3, "plants");
        let rows: [&[f64]; 3] = [
            &[1.5, 0.0, 50.0, 30.0, 0.0, 1.0],
            &[2.0, 0.0, 60.0, 0.0, 0.0, 2.0],
            &[0.0, 0.0, 0.0, 0.0, 2.0, 0.0],
        ];
        (k, now(k, vec![grid(&PLANT, &rows, 11)]))
    }

    #[test]
    fn what_is_not_changed_is_not_written() {
        let (k, n) = plants();
        assert_eq!(n.count, 2);
        let p = n.part(k, Some(0)).unwrap();
        assert_eq!((p.pos, p.rot), ([1.5, 0.0, -50.0], -30.0));
        let same = [draft(&n, k, Some(0)), draft(&n, k, Some(1))];
        let out = arrange(k, &n, &same).unwrap();
        assert!(n.grids[0].edits(&out[0]).unwrap().is_empty());
    }

    #[test]
    fn the_end_of_the_list_moves() {
        let (k, n) = plants();
        // the first one deleted, the other moved, and one added
        let mut other = draft(&n, k, Some(1));
        other.pos = [-4.0, 0.0, -61.25];
        let out = arrange(k, &n, &[other, draft(&n, k, None)]).unwrap();
        let rows = numbers(&out[0]);
        assert_eq!(rows.len(), 11);
        assert_eq!(rows[0], [-4.0, 0.0, 61.25, 0.0, 0.0, 1.0]);
        assert_eq!(rows[1], [1.5, 0.0, 50.0, 30.0, 0.0, 2.0]);
        assert_eq!(rows[2][4], 2.0);
        assert_eq!(rows[3], [0.0; 6]);
        // none at all
        let rows = numbers(&arrange(k, &n, &[]).unwrap()[0]);
        assert_eq!(rows[0][4], 2.0);
        assert_eq!(rows[1], [0.0; 6]);
    }

    #[test]
    fn the_limits_hold() {
        let (k, n) = plants();
        let many = |c: usize| vec![draft(&n, k, None); c];
        assert_eq!(numbers(&arrange(k, &n, &many(10)).unwrap()[0])[10][4], 2.0);
        assert!(arrange(k, &n, &many(11)).is_err());
        let bad = |f: fn(&mut Draft)| {
            let mut d = many(1);
            f(&mut d[0]);
            arrange(k, &n, &d).is_err()
        };
        assert!(bad(|d| d.pos[0] = f64::NAN));
        assert!(bad(|d| d.pos[2] = -501.0));
        assert!(bad(|d| d.scale[1] = 0.0));
        assert!(bad(|d| d.from = Some(2)));
    }

    #[test]
    fn a_klaptrap_takes_its_area_along() {
        let k = find(5, "klaptraps");
        let cols = ["pos.x", "pos.y", "pos.z", "rotY", "type", "zone"];
        let rows: [&[f64]; 3] = [
            &[1.0, 0.0, 50.0, 0.0, 2.0, 0.0],
            &[2.0, 0.0, 60.0, 0.0, 2.0, 1.0],
            &[0.0, 0.0, 0.0, 0.0, 6.0, 0.0],
        ];
        let corners: Vec<[f64; 2]> = (0..12).map(|i| [i as f64, 40.0]).collect();
        let corners: Vec<&[f64]> = corners.iter().map(|c| &c[..]).collect();
        let zones = grid(&["x", "z"], &corners, 12);
        let n = now(k, vec![grid(&cols, &rows, 11), zones]);
        // the first one gone: the second is in its place, with its own area, moved with it
        let mut d = draft(&n, k, Some(1));
        d.pos[0] += 10.0;
        d.pos[2] -= 1.0;
        let out = arrange(k, &n, &[d]).unwrap();
        assert_eq!(numbers(&out[0])[0], [12.0, 0.0, 61.0, 0.0, 2.0, 0.0]);
        let area = numbers(&out[1]);
        assert_eq!(area[0], [14.0, 41.0]);
        assert_eq!(area[3], [17.0, 41.0]);
        assert_eq!(area[4], [4.0, 40.0]);
    }

    #[test]
    fn a_garden_keeps_what_is_behind_its_blocks() {
        let k = find(4, "blocks");
        let cols = ["x", "y", "z", "rotation", "type"];
        let mut rows: Vec<&[f64]> = vec![&[3.0, -9.0, 55.0, 0.0, 3.0]; 16];
        rows.extend([[0.0, 0.0, 0.0, 0.0, 5.0].as_slice(); 9]);
        rows.push(&[0.0, 0.0, 0.0, 0.0, 6.0]);
        let n = now(k, vec![grid(&cols, &rows, 50)]);
        let mut all: Vec<Draft> = (0..16).map(|r| draft(&n, k, Some(r))).collect();
        all.extend(vec![draft(&n, k, None); 4]);
        *all[19].fields.get_mut("type").unwrap() = 2.0;
        let types = |d: &[Draft]| -> Vec<f64> {
            let rows = arrange(k, &n, d).unwrap();
            rows[0].iter().map(|r| r[4].value).collect()
        };
        let t = types(&all);
        assert_eq!(
            (t[19], t[20], t[28], t[29], t[30]),
            (2.0, 5.0, 5.0, 6.0, 0.0)
        );
        let t = types(&all[..1]);
        assert_eq!((t[0], t[1], t[9], t[10], t[11]), (3.0, 5.0, 5.0, 6.0, 0.0));
        *all[0].fields.get_mut("type").unwrap() = 5.0;
        assert!(arrange(k, &n, &all).is_err());
    }
}
