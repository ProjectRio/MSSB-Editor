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

mod dugouts;
mod fielders;
mod kinds;
use kinds::{
    AimDef, At, Ends, FieldDef, How, KindDef, Model, RuleDef, RulesDef, Way, With, KINDS, LOOK,
    RULES, TOY_LAYOUTS,
};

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
    pub fn yes() -> Can {
        Can {
            ok: true,
            ..Can::default()
        }
    }

    pub fn no(why: impl Into<String>, needs: Option<&'static str>) -> Can {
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

/// A number that can be typed. Its value is one of a part's `fields`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Number {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// Where one throws or flies. Its `id` is the field of the first direction, seen from above in
/// degrees with the clock from straight out, and `id.spread` how much further the last one is.
#[derive(Debug, Clone, Serialize)]
pub struct Aim {
    pub id: String,
    pub label: String,
    pub least: f64,
    pub reach: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rule {
    #[serde(flatten)]
    pub number: Number,
    pub value: f64,
    /// The values it can have, when it is one of a few.
    pub options: Vec<(f64, &'static str)>,
    /// Its value is a colour: red, green and blue in one number.
    pub colour: bool,
}

/// Numbers that hold for all of a kind, or for the park.
#[derive(Debug, Clone, Serialize)]
pub struct Rules {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    /// What the park's own are under in the list.
    pub item: &'static str,
    pub help: String,
    /// What of it only a change to the code reaches.
    pub code: String,
    pub edit: Can,
    pub rules: Vec<Rule>,
    pub changed: bool,
    pub tables: Vec<String>,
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
    pub pos: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub plural: String,
    pub help: String,
    pub layout: Option<String>,
    /// Which of the park's situations it is for.
    pub situation: Option<&'static str>,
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
    pub numbers: Vec<Number>,
    pub aims: Vec<Aim>,
    /// What each row is called, when they aren't alike.
    pub names: Vec<String>,
    /// The models one is drawn with, of day and night. `by` says what the number before them is.
    pub models: Vec<(f64, Vec<u32>)>,
    pub by: By,
    /// The rows that can't be moved, and why.
    pub held: Vec<(usize, String)>,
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
    pub rules: Vec<Rules>,
    /// Sets a park has more than one of: the id a kind or field gives as its layout, and a name.
    pub layouts: Vec<(&'static str, &'static str)>,
    /// When the fielders stand where: ids that kinds give, and names.
    pub situations: Vec<(&'static str, &'static str)>,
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
    /// The corners of the area it walks in. None: the area moves along with it.
    #[serde(default)]
    pub area: Option<Vec<[f64; 2]>>,
}

/// What the page wants changed: the things of each kind, and rules by their set.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Drafts {
    #[serde(default)]
    pub kinds: BTreeMap<String, Vec<Draft>>,
    #[serde(default)]
    pub rules: BTreeMap<String, BTreeMap<String, f64>>,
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

/// The f32 the game keeps, so that what is saved is what is read back.
fn kept(v: f64) -> f64 {
    let v = v as f32;
    v.to_string().parse().unwrap_or(v as f64)
}

/// The two numbers of an aim as the page has them.
fn aim_shown(way: Way, start: f64, spread: f64) -> [f64; 2] {
    let first = match way {
        Way::Fireball => 90.0 - start - spread,
        Way::Sandstorm => start + spread.min(0.0),
        Way::Plant => 180.0 - start - spread,
    };
    [first.rem_euclid(360.0), spread.abs()]
}

/// And as the game has them.
fn aim_kept(way: Way, first: f64, spread: f64) -> [f64; 2] {
    match way {
        Way::Fireball => {
            let spread = spread.round();
            [(90.0 - first.round() - spread).rem_euclid(360.0), spread]
        }
        Way::Sandstorm => [kept(first), kept(spread)],
        Way::Plant => [
            kept((180.0 - first - spread).rem_euclid(360.0)),
            kept(spread),
        ],
    }
}

/// A rule's numbers in the table as the one number that the page has.
fn shown(how: How, raw: &[f64]) -> f64 {
    let v = raw[0];
    match how {
        How::Plain | How::Choice(_) => v,
        How::Colour => raw.iter().fold(0.0, |all, v| all * 256.0 + v),
        How::Times(by, _) => tenths(v * by),
        How::From => tenths((v / 4096.0 * 360.0 + 180.0).rem_euclid(360.0)),
        How::Height => tenths(v / 4096.0 * 360.0 - 90.0),
    }
}

fn tenths(v: f64) -> f64 {
    (v * 10.0).round() / 10.0 + 0.0
}

/// And the other way.
fn raw(how: How, v: f64, whole: bool) -> Vec<f64> {
    match how {
        How::Plain | How::Choice(_) if whole => vec![v.round()],
        How::Plain | How::Choice(_) => vec![kept(v)],
        How::Colour => {
            let v = v.round();
            let part = |at: f64| (v / at).floor().rem_euclid(256.0);
            vec![part(65536.0), part(256.0), part(1.0)]
        }
        How::Times(by, true) => vec![(v / by).round()],
        How::Times(by, false) => vec![kept(v / by)],
        How::From => vec![((v - 180.0) / 360.0 * 4096.0).round().rem_euclid(4096.0)],
        How::Height => vec![((v + 90.0) / 360.0 * 4096.0).round()],
    }
}

fn spread_of(a: &AimDef) -> String {
    format!("{}.spread", a.id)
}

/// Whether a place is outside a Klaptrap's area, as the game finds it. The corners go left to
/// right on one side, then left to right on the other.
fn outside(corners: &[[f64; 2]], at: [f64; 2]) -> bool {
    let sides = [(1, 3, -1.0), (0, 2, 1.0), (0, 1, -1.0), (2, 3, 1.0)];
    sides.iter().any(|&(a, b, sign)| {
        let (a, b) = (corners[a], corners[b]);
        let edge = [b[0] - a[0], b[1] - a[1]];
        let to = [at[0] - a[0], at[1] - a[1]];
        (edge[1] * to[0] - edge[0] * to[1]) * sign < -1e-3
    })
}

/// A kind's tables as they are now.
struct Now {
    grids: Vec<Grid>,
    pos: [usize; 3],
    turn: Option<(usize, usize, bool)>,
    scale: Option<[usize; 3]>,
    fields: Vec<(usize, usize)>,
    numbers: Vec<usize>,
    aims: Vec<[usize; 2]>,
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
            numbers: k
                .numbers
                .iter()
                .map(|x| main.col(x.col))
                .collect::<Result<_>>()?,
            aims: k
                .aims
                .iter()
                .map(|a| Ok([main.col(a.start)?, main.col(a.spread)?]))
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
        let mut fields: BTreeMap<_, _> = fields
            .map(|(f, &(t, c))| (f.id.to_string(), rows[t][c].value))
            .collect();
        for (x, &c) in k.numbers.iter().zip(&self.numbers) {
            fields.insert(x.id.into(), rows[0][c].value);
        }
        for (a, cols) in k.aims.iter().zip(&self.aims) {
            let [start, spread] = cols.map(|c| rows[0][c].value);
            let [first, spread] = aim_shown(a.way, start, spread);
            fields.insert(a.id.into(), first);
            fields.insert(spread_of(a), spread);
        }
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

/// The rules of a park: its own and those of its kinds, and what every park has.
fn rules(sid: usize) -> impl Iterator<Item = &'static RulesDef> {
    let own = RULES.get(sid).copied().unwrap_or(&[]);
    own.iter().chain(&LOOK)
}

/// How many numbers of the table a rule is.
fn width(r: &RuleDef) -> usize {
    match r.how {
        How::Colour => 3,
        _ => 1,
    }
}

/// Rules with the tables they are in.
struct NowRules {
    def: &'static RulesDef,
    grids: Vec<Grid>,
    sid: usize,
}

impl NowRules {
    fn read(v: &Values<'_>, def: &'static RulesDef, sid: usize) -> Result<NowRules> {
        let mut names: Vec<&str> = def.rules.iter().map(|r| r.table).collect();
        names.dedup();
        let grids: Result<Vec<Grid>> = names.iter().map(|n| Grid::open(v, n)).collect();
        NowRules::from(def, grids?, sid)
    }

    fn from(def: &'static RulesDef, grids: Vec<Grid>, sid: usize) -> Result<NowRules> {
        let now = NowRules { def, grids, sid };
        for r in def.rules {
            let (g, all) = now.cells(r);
            if all.is_empty()
                || all
                    .iter()
                    .any(|i| *i + width(r) > now.grids[g].table.values.len())
            {
                return Err(anyhow!("{} has no {}", r.table, r.label));
            }
        }
        Ok(now)
    }

    /// The table of a rule, and which of its values the rule is.
    fn cells(&self, r: &RuleDef) -> (usize, Vec<usize>) {
        let is = |g: &Grid| g.table.table.name == r.table;
        let g = self.grids.iter().position(is).unwrap_or(0);
        let len = self.grids[g].table.values.len();
        let all = match r.at {
            At::One(n) => vec![n],
            At::Park(col, cols) => (self.sid * cols + col..len)
                .step_by(cols * KINDS.len())
                .collect(),
            At::Match(col, cols) => vec![self.sid * cols + col],
        };
        (g, all)
    }

    /// The numbers of a rule in the table. The page has them as one.
    fn raw(&self, r: &RuleDef, original: bool) -> Vec<f64> {
        let (g, all) = self.cells(r);
        let g = &self.grids[g];
        let rows = if original { &g.original } else { &g.rows };
        let cells = all[0]..all[0] + width(r);
        cells.map(|i| rows[i / g.cols][i % g.cols].value).collect()
    }

    fn value(&self, r: &RuleDef) -> f64 {
        shown(r.how, &self.raw(r, false))
    }

    fn changed(&self) -> bool {
        self.def.rules.iter().any(|r| {
            let (g, all) = self.cells(r);
            let g = &self.grids[g];
            let differs = |i: usize| {
                let (r, c) = (i / g.cols, i % g.cols);
                g.rows[r][c].value != g.original[r][c].value
            };
            all.into_iter().flat_map(|i| i..i + width(r)).any(differs)
        })
    }

    /// The edits that give each rule the numbers `f` has for it, table by table. None leaves it.
    fn edits(&self, f: impl Fn(&RuleDef) -> Option<Vec<f64>>) -> Result<Vec<Edit>> {
        let mut rows: Vec<Vec<Row>> = self.grids.iter().map(|g| g.rows.clone()).collect();
        for r in self.def.rules {
            let Some(v) = f(r) else { continue };
            let (g, all) = self.cells(r);
            for (i, v) in all.iter().flat_map(|i| (*i..).zip(&v)) {
                let cols = self.grids[g].cols;
                rows[g][i / cols][i % cols] = (*v).into();
            }
        }
        let each = self.grids.iter().zip(&rows);
        each.filter_map(|(g, rows)| edit_of(g, rows).transpose())
            .collect()
    }

    fn wanted(&self, d: &BTreeMap<String, f64>) -> Result<Vec<Edit>> {
        for (id, v) in d {
            let Some(r) = self.def.rules.iter().find(|r| r.id == id) else {
                return edit_error(format!("{} has no {id}", self.def.name));
            };
            if let How::Choice(all) = r.how {
                if !all.iter().any(|(o, _)| o == v) {
                    return edit_error(format!("{} can't be that", self.def.name));
                }
            }
            if !(r.min..=r.max).contains(v) {
                return edit_error(format!(
                    "{}: {} has to be from {} to {}",
                    self.def.name, r.label, r.min, r.max
                ));
            }
        }
        // only what the page changed, because what it was shown can have been rounded
        self.edits(|r| {
            let v = *d.get(r.id).filter(|v| **v != self.value(r))?;
            Some(raw(r.how, v, r.step == 1.0))
        })
    }

    fn show(&self, view_only: bool) -> Rules {
        let rule = |r: &RuleDef| Rule {
            number: Number {
                id: r.id.into(),
                label: r.label.into(),
                unit: r.unit.into(),
                min: r.min,
                max: r.max,
                step: r.step,
            },
            value: self.value(r),
            options: match r.how {
                How::Choice(all) => all.to_vec(),
                _ => Vec::new(),
            },
            colour: matches!(r.how, How::Colour),
        };
        Rules {
            id: self.def.id.into(),
            name: self.def.name.into(),
            kind: self.def.kind.map(Into::into),
            item: self.def.item,
            help: self.def.help.into(),
            code: self.def.code.into(),
            edit: can_edit(&self.grids, view_only),
            rules: self.def.rules.iter().map(rule).collect(),
            changed: self.changed(),
            tables: self
                .grids
                .iter()
                .map(|g| g.table.table.key.clone())
                .collect(),
        }
    }
}

/// A table's key and what to write into it.
type Edit = (String, BTreeMap<usize, Change>);

/// None when the table holds `rows` already.
fn edit_of(g: &Grid, rows: &[Row]) -> Result<Option<Edit>> {
    let e = g.edits(rows)?;
    if e.is_empty() {
        return Ok(None);
    }
    if let Some(why) = &g.table.why_not {
        return edit_error(why.clone());
    }
    Ok(Some((g.table.table.key.clone(), e)))
}

/// The rules of a park that this game has the tables of.
fn read_rules(v: &Values<'_>, sid: usize) -> Vec<NowRules> {
    let all = rules(sid);
    all.filter_map(|d| NowRules::read(v, d, sid).ok()).collect()
}

fn stamp(
    all: &[Now],
    rules: &[NowRules],
    fielders: &Option<fielders::Now>,
    dugouts: &Option<dugouts::Now>,
) -> String {
    let mut b = Vec::new();
    for (n, r) in rules
        .iter()
        .flat_map(|n| n.def.rules.iter().map(move |r| (n, r)))
    {
        for v in n.raw(r, false) {
            b.extend(v.to_bits().to_be_bytes());
        }
    }
    for g in all.iter().flat_map(|n| &n.grids) {
        for c in g.rows.iter().flatten() {
            b.extend(c.value.to_bits().to_be_bytes());
        }
    }
    let fielders = fielders.iter().flat_map(|f| f.values());
    for v in fielders.chain(dugouts.iter().flat_map(|d| d.values())) {
        b.extend(v.to_bits().to_be_bytes());
    }
    sha1_hex(&b)
}

fn read_all(v: &Values<'_>, sid: usize) -> Result<Vec<Now>> {
    kinds(sid).iter().map(|k| Now::read(v, k)).collect()
}

fn can_edit(grids: &[Grid], view_only: bool) -> Can {
    match grids.iter().find_map(|g| g.table.why_not.clone()) {
        _ if view_only => Can::no(
            "A disc image can only be looked at. Extract the game to change it.",
            Some("folder"),
        ),
        Some(why) => Can::no(why, None),
        None => Can::yes(),
    }
}

fn kind(k: &KindDef, n: &Now, view_only: bool) -> Result<Kind> {
    let edit = can_edit(&n.grids, view_only);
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
        situation: None,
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
        numbers: k
            .numbers
            .iter()
            .map(|x| Number {
                id: x.id.into(),
                label: x.label.into(),
                unit: x.unit.into(),
                min: x.min,
                max: x.max,
                step: x.step,
            })
            .collect(),
        aims: k
            .aims
            .iter()
            .map(|a| Aim {
                id: a.id.into(),
                label: a.label.into(),
                least: a.least,
                reach: a.reach,
            })
            .collect(),
        names: k.names.iter().map(|n| n.to_string()).collect(),
        models,
        by,
        held: Vec::new(),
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

/// The bases and the mound.
fn points(v: &Values<'_>) -> Vec<Point> {
    const NAMES: [&str; 5] = ["Home", "First base", "Second base", "Third base", "Mound"];
    let Ok(g) = Grid::open(v, "base_MoundCoordinates") else {
        return Vec::new();
    };
    let named = NAMES.iter().zip(&g.rows);
    named
        .filter_map(|(name, row)| match row.as_slice() {
            [x, z] => Some(Point {
                name: name.to_string(),
                pos: [x.value, flip(z.value)],
            }),
            _ => None,
        })
        .collect()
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
                rules: Vec::new(),
                layouts: Vec::new(),
                situations: Vec::new(),
                points: Vec::new(),
                stamp: String::new(),
                why: Some(format!("{e:#}")),
            })
        }
    };
    let view_only = !game.project() && !game.writable();
    let each = kinds(sid).iter().zip(&all);
    let rules = read_rules(&v, sid);
    let fielders = fielders::Now::read(&v);
    let dugouts = dugouts::Now::read(&v, sid);
    let mut kinds: Vec<Kind> = each
        .map(|(k, n)| kind(k, n, view_only))
        .collect::<Result<_>>()?;
    kinds.extend(dugouts.iter().map(|d| d.kind(view_only)));
    kinds.extend(fielders.iter().flat_map(|f| f.kinds(view_only)));
    Ok(Park {
        kinds,
        rules: rules.iter().map(|r| r.show(view_only)).collect(),
        layouts: match sid {
            6 => TOY_LAYOUTS.to_vec(),
            _ => Vec::new(),
        },
        situations: match fielders {
            Some(_) => fielders::SITUATIONS.to_vec(),
            None => Vec::new(),
        },
        points: points(&v),
        stamp: stamp(&all, &rules, &fielders, &dugouts),
        why: None,
    })
}

/// A row with some of its values moved, as the f32 the game keeps would be.
fn moved<const N: usize>(row: &Row, by: [(usize, f64); N]) -> Row {
    let mut row = row.clone();
    for (c, by) in by.into_iter().filter(|(_, by)| *by != 0.0) {
        row[c] = kept(row[c].value + by).into();
    }
    row
}

/// The order of four corners that the game can use. None when they bend inwards.
fn in_order(c: &[[f64; 2]]) -> Option<[usize; 4]> {
    let all = (0..256).map(|n| [n % 4, n / 4 % 4, n / 16 % 4, n / 64]);
    let mut all: Vec<[usize; 4]> = all.filter(|o| (0..4).all(|i| o.contains(&i))).collect();
    // the one that leaves the most of them where they are
    all.sort_by_key(|o| (0..4).filter(|&i| o[i] != i).count());
    all.into_iter().find(|o| {
        let c = o.map(|i| c[i]);
        !c.iter().any(|p| outside(&c, *p))
    })
}

/// The rows of a Klaptrap's corners, with the area the page wants.
fn reshaped(corners: &[Row], was: &Part, d: &Draft, area: &[[f64; 2]]) -> Result<Vec<Row>> {
    let far = |c: &[f64; 2]| c.iter().any(|v| !v.is_finite() || v.abs() > FARTHEST);
    if area.len() != corners.len() || area.iter().any(far) {
        return edit_error("a Klaptrap's area has four corners on the field");
    }
    let mut area = area.to_vec();
    if area != was.area {
        // in whatever order the page has them: the game needs its own
        let game: Vec<[f64; 2]> = area.iter().map(|c| [c[0], flip(c[1])]).collect();
        let Some(order) = in_order(&game) else {
            return edit_error("a Klaptrap's area can't bend inwards, so move a corner out");
        };
        let game = order.map(|i| game[i]);
        area = order.map(|i| area[i]).to_vec();
        if outside(&game, [d.pos[0], flip(d.pos[2])]) {
            return edit_error("a Klaptrap has to stand inside its area");
        }
    }
    let each = corners.iter().zip(&area).zip(&was.area);
    Ok(each
        .map(|((row, now), was)| {
            let mut row = row.clone();
            if now[0] != was[0] {
                row[0] = kept(now[0]).into();
            }
            if now[1] != was[1] {
                row[1] = kept(flip(now[1])).into();
            }
            row
        })
        .collect())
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
            rows[t][c] = kept(if same { now } else { flip(now) }).into();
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
    let range = |id: &str, min: f64, max: f64| -> Result<f64> {
        let v = d.fields.get(id).copied().unwrap_or(was.fields[id]);
        if (min..=max).contains(&v) || v == was.fields[id] {
            return Ok(v);
        }
        edit_error(format!(
            "{}: a number has to be from {min} to {max}",
            k.name
        ))
    };
    for (x, &c) in k.numbers.iter().zip(&n.numbers) {
        let v = range(x.id, x.min, x.max)?;
        if v != was.fields[x.id] {
            rows[0][c] = kept(v).into();
        }
    }
    for (a, &[start, spread]) in k.aims.iter().zip(&n.aims) {
        let id = spread_of(a);
        let now = [range(a.id, -3600.0, 3600.0)?, range(&id, a.least, 360.0)?];
        if now != [was.fields[a.id], was.fields[&id]] {
            let [s, w] = aim_kept(a.way, now[0], now[1]);
            rows[0][start] = s.into();
            rows[0][spread] = w.into();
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
                let corners = n.corners(k, d.from, &rows[0][c]);
                match &d.area {
                    None => zones.extend(corners.iter().map(|r| moved(r, [(0, dx), (1, dz)]))),
                    Some(area) => zones.extend(reshaped(corners, &was, d, area)?),
                }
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

/// The rules that go with these ids: their own, and those of the kinds.
fn goes_with(r: &RulesDef, only: &BTreeSet<String>) -> bool {
    only.contains(r.id) || r.kind.is_some_and(|k| only.contains(k))
}

/// The tables that a change of these kinds and rules can reach.
pub fn tables(v: &Values<'_>, sid: usize, only: &BTreeSet<String>) -> Vec<String> {
    let of = kinds(sid).iter().filter(|k| only.contains(k.id));
    let rules = rules(sid)
        .filter(|r| goes_with(r, only))
        .flat_map(|r| r.rules.iter().map(|r| r.table));
    let mut out: Vec<String> = Vec::new();
    for key in of
        .flat_map(all_tables)
        .chain(rules)
        .filter_map(|t| v.key_of(t))
    {
        if !out.contains(&key) {
            out.push(key);
        }
    }
    if only.contains(dugouts::ID) {
        out.extend(v.key_of(dugouts::TABLE));
    }
    if let Some(f) = fielders::Now::read(v) {
        out.extend(f.tables(only));
        out.sort();
        out.dedup();
    }
    out
}

fn write(game: &Game, layout: &Layout, edits: Vec<Edit>) -> Result<()> {
    for (key, e) in edits {
        // opened again each time: two tables can be in one source file
        Values::open(game, layout)?.save(&key, &e)?;
    }
    Ok(())
}

/// Writes a park's things and rules as the page wants them. `was` is the stamp of what it was
/// shown. Nothing is written unless all of it can be.
pub fn save(game: &Game, layout: &Layout, sid: usize, was: &str, drafts: &Drafts) -> Result<()> {
    let mut edits = Vec::new();
    {
        let v = Values::open(game, layout)?;
        let all = read_all(&v, sid)?;
        let rules = read_rules(&v, sid);
        let fielders = fielders::Now::read(&v);
        let dugouts = dugouts::Now::read(&v, sid);
        if stamp(&all, &rules, &fielders, &dugouts) != was {
            return edit_error("the park has changed since it was opened here, so reload it first");
        }
        let kind = |id: &String| kinds(sid).iter().any(|k| k.id == *id);
        let rule = |id: &String| rules.iter().any(|r| r.def.id == *id);
        let mut others: BTreeMap<&String, &Vec<Draft>> =
            drafts.kinds.iter().filter(|(id, _)| !kind(id)).collect();
        if let Some(f) = &fielders {
            for (id, d) in &drafts.kinds {
                if let Some(e) = f.wanted(id, d)? {
                    edits.extend(e);
                    others.remove(id);
                }
            }
        }
        if let (Some(n), Some(d)) = (&dugouts, drafts.kinds.get(dugouts::ID)) {
            edits.extend(n.wanted(d)?);
            others.retain(|id, _| *id != dugouts::ID);
        }
        let mut unknown = others.keys().copied();
        let mut unruly = drafts.rules.keys().filter(|id| !rule(id));
        if let Some(id) = unknown.next().or_else(|| unruly.next()) {
            return edit_error(format!("this park has no {id}"));
        }
        for (k, n) in kinds(sid).iter().zip(&all) {
            let Some(d) = drafts.kinds.get(k.id) else {
                continue;
            };
            for (g, rows) in n.grids.iter().zip(arrange(k, n, d)?) {
                edits.extend(edit_of(g, &rows)?);
            }
        }
        for r in &rules {
            if let Some(d) = drafts.rules.get(r.def.id) {
                edits.extend(r.wanted(d)?);
            }
        }
    }
    write(game, layout, edits)
}

/// Puts the game's own back: these kinds with the rules about them, and these rules. A table of
/// rules can hold those of every park, so only this park's go back.
pub fn restore(game: &Game, layout: &Layout, sid: usize, only: &BTreeSet<String>) -> Result<()> {
    let mut edits = Vec::new();
    let mut whole = Vec::new();
    {
        let v = Values::open(game, layout)?;
        for r in read_rules(&v, sid) {
            if goes_with(r.def, only) {
                for (key, e) in r.edits(|x| Some(r.raw(x, true)))? {
                    edits.push((key, e));
                }
            }
        }
        if let Some(f) = fielders::Now::read(&v) {
            edits.extend(f.originals(only)?);
        }
        if only.contains(dugouts::ID) {
            if let Some(d) = dugouts::Now::read(&v, sid) {
                edits.extend(d.originals()?);
            }
        }
        for k in kinds(sid).iter().filter(|k| only.contains(k.id)) {
            whole.extend(all_tables(k).filter_map(|t| v.key_of(t)));
        }
    }
    for key in whole {
        Values::open(game, layout)?.restore(&key)?;
    }
    write(game, layout, edits)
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
            area: None,
        }
    }

    fn numbers(rows: &[Row]) -> Vec<Vec<f64>> {
        let row = |r: &Row| r.iter().map(|c| c.value).collect();
        rows.iter().map(row).collect()
    }

    const PLANT: [&str; 8] = [
        "pos.x",
        "pos.y",
        "pos.z",
        "rotation",
        "type",
        "group",
        "spitAngleBase",
        "spitAngleRange",
    ];

    fn plants() -> (&'static KindDef, Now) {
        let k = find(3, "plants");
        let rows: [&[f64]; 3] = [
            &[1.5, 0.0, 50.0, 30.0, 0.0, 1.0, 315.0, 180.0],
            &[2.0, 0.0, 60.0, 0.0, 0.0, 2.0, 0.0, 360.0],
            &[0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0],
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
        assert_eq!(rows[0], [-4.0, 0.0, 61.25, 0.0, 0.0, 1.0, 0.0, 360.0]);
        assert_eq!(rows[1], [1.5, 0.0, 50.0, 30.0, 0.0, 2.0, 315.0, 180.0]);
        assert_eq!(rows[2][4], 2.0);
        assert_eq!(rows[3], [0.0; 8]);
        // none at all
        let rows = numbers(&arrange(k, &n, &[]).unwrap()[0]);
        assert_eq!(rows[0][4], 2.0);
        assert_eq!(rows[1], [0.0; 8]);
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
    fn an_area_can_be_reshaped() {
        let k = find(5, "klaptraps");
        let cols = ["pos.x", "pos.y", "pos.z", "rotY", "type", "zone"];
        let rows: [&[f64]; 2] = [
            &[0.0, 0.0, 65.0, 0.0, 2.0, 0.0],
            &[0.0, 0.0, 0.0, 0.0, 6.0, 0.0],
        ];
        let corners: [&[f64]; 4] = [&[-10.0, 70.0], &[-10.0, 60.0], &[10.0, 70.0], &[10.0, 60.0]];
        let zones = grid(&["x", "z"], &corners, 12);
        let n = now(k, vec![grid(&cols, &rows, 11), zones]);
        let with = |area: [[f64; 2]; 4]| {
            let mut d = draft(&n, k, Some(0));
            d.area = Some(area.to_vec());
            arrange(k, &n, &[d]).map(|out| numbers(&out[1])[..4].to_vec())
        };
        let was = n.part(k, Some(0)).unwrap().area;
        assert_eq!(was[0], [-10.0, -70.0]);
        let out = with([[-20.5, -75.0], was[1], was[2], was[3]]).unwrap();
        assert_eq!(out[0], [-20.5, 75.0]);
        assert_eq!(out[1], [-10.0, 60.0]);
        // crossed: put in order
        let out = with([was[1], was[0], was[2], [10.0, -59.0]]).unwrap();
        assert_eq!(
            out,
            [[-10.0, 70.0], [-10.0, 60.0], [10.0, 70.0], [10.0, 59.0]]
        );
        // bent inwards, and without the Klaptrap
        assert!(with([[5.0, -64.0], was[1], was[2], was[3]]).is_err());
        assert!(with([[-10.0, -64.0], was[1], [10.0, -64.0], was[3]]).is_err());
    }

    #[test]
    fn directions_go_with_the_clock_from_straight_out() {
        // from the right of the field to straight out, against the clock
        assert_eq!(aim_shown(Way::Fireball, 0.0, 90.0), [0.0, 90.0]);
        // turned the other way around
        assert_eq!(aim_shown(Way::Sandstorm, 60.0, -45.0), [15.0, 45.0]);
        assert_eq!(aim_shown(Way::Sandstorm, -60.0, 45.0), [300.0, 45.0]);
        // from home plate to the right
        assert_eq!(aim_shown(Way::Plant, 0.0, 90.0), [90.0, 90.0]);
        assert_eq!(aim_shown(Way::Plant, 0.0, 360.0), [180.0, 360.0]);
        for way in [Way::Fireball, Way::Sandstorm, Way::Plant] {
            for (first, spread) in [(0.0, 1.0), (45.0, 90.0), (300.0, 180.0), (359.0, 360.0)] {
                let [a, b] = aim_kept(way, first, spread);
                assert_eq!(aim_shown(way, a, b), [first, spread]);
            }
        }
    }

    #[test]
    fn an_aim_is_written_when_it_changes() {
        let (k, n) = plants();
        let mut d = draft(&n, k, Some(0));
        assert_eq!((d.fields["aim"], d.fields["aim.spread"]), (45.0, 180.0));
        d.fields.insert("aim.spread".into(), 90.0);
        let rows = numbers(&arrange(k, &n, &[d.clone()]).unwrap()[0]);
        assert_eq!(rows[0][6..], [45.0, 90.0]);
        d.fields.insert("aim.spread".into(), 0.0);
        assert!(arrange(k, &n, &[d]).is_err());
    }

    #[test]
    fn a_rule_is_only_this_parks() {
        // two sets of a value for each park, as in the European version
        let cells: Vec<[f64; 1]> = (0..14).map(|i| [i as f64]).collect();
        let cells: Vec<&[f64]> = cells.iter().map(|c| &c[..]).collect();
        let mut g = grid(&["Value"], &cells, 14);
        g.table.table.name = "stadiumWallHitSpeedKept".into();
        static WALL: [RuleDef; 1] = [RuleDef {
            id: "wall",
            label: "Off a wall",
            table: "stadiumWallHitSpeedKept",
            at: At::Park(0, 1),
            unit: "",
            min: 0.0,
            max: 20.0,
            step: 0.1,
            how: How::Plain,
        }];
        static DEF: RulesDef = RulesDef {
            id: "bounce",
            name: "Ball bounce",
            kind: None,
            item: "",
            help: "",
            code: "",
            rules: &WALL,
        };
        let now = NowRules::from(&DEF, vec![g], 2).unwrap();
        let d = |v: f64| BTreeMap::from([("wall".to_string(), v)]);
        assert!(now.wanted(&d(2.0)).unwrap().is_empty());
        let e = now.wanted(&d(0.5)).unwrap();
        assert_eq!(e[0].1.keys().copied().collect::<Vec<_>>(), [2, 9]);
        assert!(now.wanted(&d(21.0)).is_err());
        assert!(now.wanted(&BTreeMap::from([("roof".into(), 1.0)])).is_err());
    }

    #[test]
    fn the_page_has_its_own_numbers() {
        // the main light of Mario Stadium: from behind home plate on the right, and high
        assert_eq!(shown(How::From, &[3719.0]), 146.9);
        assert_eq!(shown(How::Height, &[1775.0]), 66.0);
        assert_eq!(shown(How::Colour, &[255.0, 128.0, 1.0]), 0xFF8001 as f64);
        let raw = |how, v| raw(how, v, false);
        assert_eq!(raw(How::From, 146.9), [3719.0]);
        assert_eq!(raw(How::From, -213.1), [3719.0]);
        assert_eq!(raw(How::Height, 66.0), [1775.0]);
        assert_eq!(raw(How::Colour, 0xFF8001 as f64), [255.0, 128.0, 1.0]);
        assert_eq!(raw(How::Times(-1.0, false), 250.0), [-250.0]);
        assert_eq!(raw(How::Times(100.0 / 255.0, true), 50.2), [128.0]);
        for v in 0..4096 {
            let v = f64::from(v);
            let back = |how| super::raw(how, shown(how, &[v]), false)[0];
            assert!((back(How::From) - v).abs() <= 1.0 && (back(How::Height) - v).abs() <= 1.0);
        }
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
