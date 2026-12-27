//! The fence of a stadium: where it stands, how high it is and what kind of wall it is.
//!
//! `bend.rs` moves the picture and what a ball hits together. This finds the fence in a park's
//! file and the places where it can be taken hold of, and writes the changed files. An edit
//! always starts from the original file, so moving a fence out and back gives the same bytes,
//! and the original can be compared with what is there now.
//!
//! The two meshes have corners in different places. A place where only one of them has a
//! corner is no handle: the other mesh would stay straight there while the first one bends.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::hash::{Hash, Hasher};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::bend::{direction, Bend, Corner, Move, Ring, P3};
use crate::c3::{invert, xform, Mat4, IDENTITY};
use crate::collision::{self, FOUL};
use crate::edit::edit_error;
use crate::geo::Palette;
use crate::index::Entry;
use crate::park_collision::{self as rules, facing, Park, Warning};
use crate::park_parts::Can;
use crate::rebase::rebuild_container;
use crate::stadiums;
use crate::store::Store;
use crate::surface;

/// The height at which the fence is looked for: a ball that rolls.
const LOW: f64 = 0.5;
/// Corners that are nearer to each other than this move together.
const APART: f64 = 5.0;
/// A corner of the picture is at the corner of the collision up to this far from it.
const SAME: f64 = 1.0;
/// The walls beside and behind home stay: this near, or this far round.
const NEAREST: f64 = 45.0;
const WIDEST: f64 = 62.0;
/// Where the corners of the field start.
const CORNER: f64 = 40.0;
/// As far as the picture may come off the collision when the fence moves by [`TRY`].
const OFF: f64 = 1.0;
const TRY: f64 = 5.0;
/// How high a fence can be.
const LOWEST: f64 = 1.0;
const HIGHEST: f64 = 40.0;
/// How far from home, and by how much of its distance it can move.
const FARTHEST: f64 = 150.0;
const LEAST: f64 = 0.6;
const MOST: f64 = 1.6;

/// What a stretch of fence can be. The first two are what the parks have.
pub const KINDS: [(u16, &str, &str); 4] = [
    (
        rules::WALL,
        "Wall",
        "The ball bounces off, and fielders who can climb do.",
    ),
    (
        rules::UNCLIMBABLE_WALL,
        "Wall no one climbs",
        "The ball bounces off, and no one can climb it.",
    ),
    (
        rules::STRUCTURE,
        "Home run wall",
        "A fly ball that hits it is a home run. No one can climb it.",
    ),
    (
        rules::PIT_WALL,
        "Double wall",
        "A ball that touched the ground first is a double when it hits it. A fly ball is a home \
         run.",
    ),
];

type Triangle = [P3; 3];
/// A triangle, and the directions of its corners.
type Near = (Triangle, [f64; 3]);

fn near(t: Triangle) -> Near {
    (t, t.map(|p| direction(p[0], p[2])))
}

/// A place where the fence can be taken hold of, with the corners that move with it.
#[derive(Debug, Clone)]
struct Handle {
    corners: Vec<usize>,
    /// the corner it is known by
    main: usize,
    /// the numbers of a point at its foot and one at its top
    foot: usize,
    head: Option<usize>,
    free: bool,
}

/// A park's fence as one file has it.
struct Shape {
    /// the collision, and its triangles
    section: Vec<u8>,
    park: Park,
    ring: Ring,
    handles: Vec<Handle>,
    /// for each corner, the handles before and after it and how far between them it is
    mix: Vec<(usize, usize, f64)>,
    /// the triangles near the fence of the collision and of the picture
    solid: Vec<Near>,
    drawn: Vec<Near>,
}

/// How a handle moves, as the page sends it and gets it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Moved {
    pub out: f64,
    pub lift: f64,
}

/// How the fence is to be.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Draft {
    pub stamp: String,
    /// one for each point of [`Fence::points`]
    pub points: Vec<Moved>,
    /// one for each stretch, None where it has no surface to choose
    pub surfaces: Vec<Option<u16>>,
    /// whether the picture goes along with what the ball hits
    pub picture: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Point {
    /// x and z in the page's space, as it was: z points from center field to home
    pub at: [f64; 2],
    pub far: f64,
    pub top: f64,
    #[serde(flatten)]
    pub now: Moved,
    /// The walls near home are held where they are, and some corners of the field.
    pub free: bool,
    pub least: f64,
    pub most: f64,
    /// how high it can be: the corners that move with it can have other heights
    pub lowest: f64,
    pub highest: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stretch {
    /// the points at its ends
    pub from: usize,
    pub to: usize,
    /// how high it is at its lowest, before it was changed
    pub high: f64,
    pub surface: Option<u16>,
    pub was: Option<u16>,
}

/// A corner for the page's preview.
#[derive(Debug, Clone, Serialize)]
pub struct Bent {
    pub angle: f64,
    pub far: f64,
    pub top: f64,
    pub mix: (usize, usize, f64),
}

/// A park's fence, for the page.
#[derive(Debug, Clone, Serialize)]
pub struct Fence {
    pub edit: Can,
    pub stamp: String,
    pub points: Vec<Point>,
    pub stretches: Vec<Stretch>,
    pub corners: Vec<Bent>,
    pub picture: bool,
    /// whether it differs from the original, or from the park that it is a copy of
    pub changed: bool,
    /// the park that this one was replaced with
    pub copy_of: Option<&'static str>,
    /// The corners of the fence that the game has in this place, as directions and distances,
    /// when another one is there: what stands in the park was placed for it.
    pub slot: Option<Vec<[f64; 2]>>,
    /// The files that have this fence, which change together.
    pub files: Vec<u64>,
    /// How many of the park's files have a fence of their own, or none.
    pub others: usize,
    pub kinds: Vec<(u16, &'static str, &'static str)>,
}

/// Something about a draft that the player would notice.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Problem {
    pub text: String,
    /// x and z in the page's space
    pub at: Option<[f64; 2]>,
    /// whether it is about the picture, and not about what the ball does
    pub picture: bool,
}

/// The park's section with its models: the one with the most in it. The others are the sky.
fn model_of(st: &Store, e: &Entry) -> Result<usize> {
    let all = st.models(e)?;
    let most = all.iter().max_by_key(|m| m.triangles);
    Ok(most.context("the park has no model")?.section)
}

fn collision_of(st: &Store, e: &Entry) -> Result<Vec<u8>> {
    let info = st.info(e)?;
    let s = info.sections.iter().find(|s| collision::is_table(s.magic));
    let s = s.context("this file has no collision")?;
    let data = st.data(e)?;
    Ok(data[s.offset..(s.offset + s.size).min(data.len())].to_vec())
}

fn section_of(st: &Store, e: &Entry, section: usize) -> Result<Vec<u8>> {
    let info = st.info(e)?;
    let s = info.sections.get(section).context("no such section")?;
    let data = st.data(e)?;
    Ok(data[s.offset..(s.offset + s.size).min(data.len())].to_vec())
}

fn palette_of(st: &Store, e: &Entry, section: usize) -> Result<Palette> {
    Palette::read(&section_of(st, e, section)?)
}

fn far(p: P3) -> f64 {
    p[0].hypot(p[2])
}

/// How far two points are from each other, seen from above.
fn apart(a: P3, b: P3) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Whether a point is over a foot of a fence, which can lean.
fn above(foot: P3, p: P3) -> bool {
    let turn = direction(p[0], p[2]) - direction(foot[0], foot[2]);
    apart(foot, p) < 1.5 && turn.abs() < 0.01
}

fn place(angle: f64, by: f64, high: f64) -> P3 {
    [angle.sin() * by, -high, angle.cos() * by]
}

/// The parts of a park that stand upright and stop a ball.
fn walls(park: &Park) -> Park {
    let upright = |t: &Triangle| facing(t).is_some_and(|n| n[1].abs() < 0.7);
    let solid = [
        rules::WALL,
        rules::STRUCTURE,
        rules::UNCLIMBABLE_WALL,
        rules::PIT_WALL,
        rules::CHOMP,
    ];
    let all = park.triangles.iter();
    let all = all.filter(|(t, tag)| solid.contains(&(tag & !FOUL)) && upright(t));
    Park {
        triangles: all.copied().collect(),
    }
}

/// How high the wall is that is `far` away in a direction: where a ball goes over it.
fn height(walls: &Park, angle: f64, far: Option<f64>) -> f64 {
    let Some(r) = far else { return LOW };
    let mut high = LOW;
    while high < HIGHEST {
        let (from, to) = (place(angle, r - 3.0, high), place(angle, r + 3.0, high));
        if walls.hit(from, to).is_none() {
            break;
        }
        high += 0.1;
    }
    (high * 10.0).round() / 10.0
}

/// The fence's corners: the feet of the first wall in each direction.
fn ring_of(park: &Park) -> Option<Ring> {
    let walls = walls(park);
    let ahead = |angle: f64| {
        let hit = walls.hit(place(angle, 0.0, LOW), place(angle, 200.0, LOW));
        hit.map(|(p, _)| far(p))
    };
    // there is one in every direction
    for i in 0..360 {
        ahead(f64::from(i) / 360.0 * TAU)?;
    }
    let points = || walls.triangles.iter().flat_map(|t| t.0);
    let mut feet: Vec<P3> = points().filter(|p| -p[1] < LOW).collect();
    feet.sort_by(|a, b| {
        let angle = |p: &P3| direction(p[0], p[2]);
        let by_angle = angle(a).total_cmp(&angle(b));
        by_angle.then(far(*a).total_cmp(&far(*b)))
    });
    let mut kept: Vec<P3> = Vec::new();
    let mut corners: Vec<Corner> = Vec::new();
    for p in feet {
        let angle = direction(p[0], p[2]);
        // on either side of it, since a ray can miss a wall right at its edge
        let seen = [-1e-4, 1e-4]
            .iter()
            .filter_map(|d| ahead(angle + d))
            .any(|r| (r - far(p)).abs() < 0.3);
        if !seen || kept.iter().any(|q| apart(*q, p) < 0.15) {
            continue;
        }
        // the lower of the walls on its two sides, and there the height of its own points
        let over = [-0.01, 0.01].map(|d| height(&walls, angle + d, ahead(angle + d)));
        let over = over[0].min(over[1]);
        let tops = points().filter(|q| above(p, *q) && -q[1] > over - 0.15);
        let top = tops.map(|q| -q[1]).reduce(f64::min).unwrap_or(over);
        kept.push(p);
        corners.push(Corner {
            angle,
            far: far(p),
            top,
        });
    }
    (corners.len() >= 3).then_some(Ring { corners })
}

/// The triangles of the picture in the game's space.
fn drawn(st: &Store, e: &Entry) -> Result<Vec<Triangle>> {
    let m = st.model(e, model_of(st, e)?, true, None)?;
    let mut out = Vec::new();
    for mesh in &m.meshes {
        let at = |i: usize| mesh.positions.get(i).map(|p| [p[0], -p[1], -p[2]]);
        for t in mesh.draws.iter().flat_map(|d| &d.tris) {
            if let [Some(a), Some(b), Some(c)] = t.map(|k| at(k.0?)) {
                out.push([a, b, c]);
            }
        }
    }
    Ok(out)
}

/// How far a triangle's sharpest corner is from the side across from it, at the narrowest.
fn narrow(t: &Triangle) -> f64 {
    let side = |a: P3, b: P3| {
        let d: P3 = std::array::from_fn(|i| a[i] - b[i]);
        d[0].hypot(d[1]).hypot(d[2])
    };
    let [a, b, c] = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
    let half = (a + b + c) / 2.0;
    let area = (half * (half - a) * (half - b) * (half - c))
        .max(0.0)
        .sqrt();
    2.0 * area / a.max(b).max(c).max(1e-9)
}

/// How far along a path it goes through triangles, from either side.
fn crossings(all: &[Triangle], from: P3, to: P3) -> Vec<f64> {
    let sub = |a: P3, b: P3| -> P3 { std::array::from_fn(|i| a[i] - b[i]) };
    let cross = |a: P3, b: P3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let way = sub(to, from);
    let mut out = Vec::new();
    for t in all {
        let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
        let h = cross(way, e2);
        let d = dot(e1, h);
        if d.abs() < 1e-12 {
            continue;
        }
        let s = sub(from, t[0]);
        let q = cross(s, e1);
        let (u, v, k) = (dot(s, h) / d, dot(way, q) / d, dot(e2, q) / d);
        if u >= -1e-6 && v >= -1e-6 && u + v <= 1.0 + 1e-6 && (0.0..=1.0).contains(&k) {
            out.push(k);
        }
    }
    out
}

/// A bend for the points of a file.
fn mover<'a>(b: &'a Bend) -> impl Fn([f32; 3]) -> Option<[f32; 3]> + 'a {
    |p| Some(b.point(p.map(f64::from))?.map(|v| v as f32))
}

impl Shape {
    /// The fence with nothing to hold it by.
    fn plain(section: Vec<u8>) -> Result<Shape> {
        let park = Park::read(&section)?;
        Ok(Shape {
            ring: ring_of(&park).context("this park has no fence all around the field")?,
            section,
            park,
            handles: Vec::new(),
            mix: Vec::new(),
            solid: Vec::new(),
            drawn: Vec::new(),
        })
    }

    fn read(st: &Store, e: &Entry) -> Result<Shape> {
        let mut s = Shape::plain(collision_of(st, e)?)?;
        let within = |t: &Triangle, by: f64| t.iter().any(|p| s.past(*p).abs() < by);
        let solid = s.park.triangles.iter().map(|t| t.0);
        let solid = solid.filter(|t| within(t, 8.0)).map(near).collect();
        let drawn = drawn(st, e)?.into_iter();
        let drawn = drawn.filter(|t| within(t, 25.0)).map(near).collect();
        (s.solid, s.drawn) = (solid, drawn);
        s.take_hold()?;
        s.keep_what_follows();
        Ok(s)
    }

    /// How far behind the fence a point is.
    fn past(&self, p: P3) -> f64 {
        far(p) - self.ring.far(direction(p[0], p[2]))
    }

    fn at(&self, corner: usize) -> P3 {
        let c = self.ring.corners[corner];
        place(c.angle, c.far, 0.0)
    }

    fn angle(&self, handle: usize) -> f64 {
        self.ring.corners[self.handles[handle].main].angle
    }

    /// Finds the handles: groups of corners where the picture has a corner too.
    fn take_hold(&mut self) -> Result<()> {
        let points = collision::points(&self.section)?;
        let points: Vec<P3> = points.into_iter().map(|p| p.map(f64::from)).collect();
        let n = self.ring.corners.len();
        let step: Vec<f64> = (0..n)
            .map(|i| apart(self.at(i), self.at((i + 1) % n)))
            .collect();
        let seen: Vec<P3> = self.drawn.iter().flat_map(|t| t.0).collect();
        let widest = (0..n).max_by(|a, b| step[*a].total_cmp(&step[*b]));
        let start = widest.unwrap_or(0) + 1;
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for k in 0..n {
            let i = (start + k) % n;
            match groups.last_mut() {
                Some(g) if step[(i + n - 1) % n] < APART => g.push(i),
                _ => groups.push(vec![i]),
            }
        }
        for corners in groups {
            let find = |i: usize, high: f64| {
                let at = self.at(i);
                let ok = |p: &P3| above(at, *p) && (-p[1] - high).abs() < 0.02;
                points.iter().position(ok)
            };
            // the nearest to a corner of the picture whose height can be read back
            let best = corners.iter().filter_map(|&i| {
                let at = self.at(i);
                // at any height of the wall, since there can be a door in it
                let of = |p: &&P3| (-1.5..=self.ring.corners[i].top + 0.5).contains(&-p[1]);
                let near = seen.iter().filter(of).map(|p| apart(*p, at));
                let near = near.fold(f64::MAX, f64::min);
                let foot = points
                    .iter()
                    .position(|p| apart(*p, at) < 0.01 && -p[1] < LOW)?;
                let head = find(i, self.ring.corners[i].top)?;
                (near <= SAME).then_some((near, i, foot, head))
            });
            let best = best.min_by(|a, b| a.0.total_cmp(&b.0));
            let c = &self.ring.corners;
            let held = corners.iter().any(|&i| c[i].far < NEAREST);
            let round = corners
                .iter()
                .any(|&i| c[i].angle.to_degrees().abs() > WIDEST);
            match best {
                Some((_, main, foot, head)) if !held && !round => self.handles.push(Handle {
                    corners,
                    main,
                    foot,
                    head: Some(head),
                    free: true,
                }),
                _ if held => self.handles.push(Handle {
                    main: corners[0],
                    corners,
                    foot: 0,
                    head: None,
                    free: false,
                }),
                _ => {}
            }
        }
        ensure!(self.handles.len() > 1, "there is nowhere to move the fence");
        let ring = &self.ring;
        self.handles.sort_by(|a, b| {
            let angle = |h: &Handle| ring.corners[h.main].angle;
            angle(a).total_cmp(&angle(b))
        });
        self.share_out();
        Ok(())
    }

    /// Says how much each corner moves with the handles on its two sides.
    fn share_out(&mut self) {
        let n = self.ring.corners.len();
        let count = self.handles.len();
        self.mix = vec![(0, 0, 0.0); n];
        for h in 0..count {
            let next = (h + 1) % count;
            for &i in &self.handles[h].corners {
                self.mix[i] = (h, h, 0.0);
            }
            let mut i = self.handles[h].corners[self.handles[h].corners.len() - 1];
            let last = self.handles[next].corners[0];
            let mut all = 0.0;
            let mut way = Vec::new();
            while i != last && way.len() <= n {
                let j = (i + 1) % n;
                all += apart(self.at(i), self.at(j));
                way.push((j, all));
                i = j;
            }
            way.pop();
            for (i, d) in way {
                self.mix[i] = (h, next, d / all);
            }
        }
    }

    /// How each corner moves when the handles move so.
    fn moves(&self, by: &[Moved]) -> Vec<Move> {
        let one = |h: usize| by.get(h).copied().unwrap_or_default();
        let of = |&(a, b, t): &(usize, usize, f64)| {
            let (a, b) = (one(a), one(b));
            Move {
                out: a.out + (b.out - a.out) * t,
                lift: a.lift + (b.lift - a.lift) * t,
            }
        };
        self.mix.iter().map(of).collect()
    }

    /// Directions along a stretch, from one handle to another.
    fn between(&self, from: usize, to: usize, count: usize) -> impl Iterator<Item = f64> {
        let a = self.angle(from);
        let wide = (self.angle(to) - a).rem_euclid(TAU);
        (0..count).map(move |k| {
            let v = a + wide * (k as f64 + 0.5) / count as f64;
            if v > TAU / 2.0 {
                v - TAU
            } else {
                v
            }
        })
    }

    /// How much further the picture is off the wall than before, at worst, and where.
    fn off(&self, moves: &[Move], angles: impl Iterator<Item = f64>) -> (f64, P3) {
        let bend = Bend {
            ring: &self.ring,
            by: moves,
        };
        let now = self.ring.moved(moves);
        let mut worst = (0.0, [0.0; 3]);
        for angle in angles {
            let about = |all: &[Near]| -> Vec<Triangle> {
                let here = |v: f64| {
                    let turn = (v - angle).abs();
                    !(0.6..=TAU - 0.6).contains(&turn)
                };
                let all = all.iter().filter(|t| t.1.iter().any(|v| here(*v)));
                all.map(|t| t.0).collect()
            };
            let (solid, seen) = (about(&self.solid), about(&self.drawn));
            // the picture's nearest surface to the wall, on a line at the height of a ball
            let gap = |solid: &[Triangle], seen: &[Triangle], r: f64| {
                let (from, to) = (place(angle, r - 4.0, 0.9), place(angle, r + 8.0, 0.9));
                let wall = crossings(solid, from, to).into_iter().reduce(f64::min)? * 12.0;
                let all = crossings(seen, from, to).into_iter();
                all.map(|v| (v * 12.0 - wall).abs()).reduce(f64::min)
            };
            let Some(was) = gap(&solid, &seen, self.ring.far(angle)) else {
                continue;
            };
            let bent = |all: &[Triangle]| -> Vec<Triangle> {
                let one = |t: &Triangle| t.map(|p| bend.point(p).unwrap_or(p));
                all.iter().map(one).collect()
            };
            let r = now.far(angle);
            let is = gap(&bent(&solid), &bent(&seen), r).unwrap_or(9.0);
            if is - was > worst.0 {
                worst = (is - was, place(angle, r, 0.0));
            }
        }
        worst
    }

    /// Gives up the handles where the picture doesn't follow.
    fn keep_what_follows(&mut self) {
        loop {
            let n = self.handles.len();
            let mut worst = (OFF, None);
            for h in (0..n).filter(|&h| self.handles[h].free) {
                for out in [TRY, -TRY] {
                    let mut by = vec![Moved::default(); n];
                    by[h].out = out;
                    let before = self.between((h + n - 1) % n, h, 8);
                    let angles = before.chain(self.between(h, (h + 1) % n, 8));
                    let off = self.off(&self.moves(&by), angles).0;
                    if off > worst.0 {
                        worst = (off, Some(h));
                    }
                }
            }
            let Some(h) = worst.1 else { return };
            // Near the lines it holds the fence where it is. In center field the fence goes along
            // with the handles on the two sides.
            if self.angle(h).to_degrees().abs() > CORNER {
                self.handles[h].free = false;
            } else {
                self.handles.remove(h);
                self.share_out();
            }
        }
    }

    /// Pairs of handles with a fence between them that can move.
    fn stretches(&self) -> Vec<(usize, usize)> {
        let n = self.handles.len();
        let free = |h: usize| self.handles[h].free;
        let pairs = (0..n).map(|h| (h, (h + 1) % n));
        pairs.filter(|&(a, b)| free(a) && free(b)).collect()
    }

    /// The wall's own triangles in each stretch, by their numbers.
    fn faces(&self, stretches: &[(f64, f64)]) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); stretches.len()];
        for (n, (t, tag)) in self.park.triangles.iter().enumerate() {
            let kind = tag & !FOUL;
            if !(kind == rules::WALL || kind == rules::UNCLIMBABLE_WALL)
                || t.iter().filter(|p| self.past(**p).abs() < SAME).count() < 2
                || facing(t).is_none_or(|n| n[1].abs() > 0.7)
            {
                continue;
            }
            let mid = |i: usize| t.iter().map(|p| p[i]).sum::<f64>();
            let angle = direction(mid(0), mid(2));
            let within =
                |(a, b): &(f64, f64)| (angle - a).rem_euclid(TAU) < (b - a).rem_euclid(TAU);
            if let Some(s) = stretches.iter().position(within) {
                out[s].push(n);
            }
        }
        out
    }

    /// The directions in which the stretches start and end.
    fn ends(&self) -> Vec<(f64, f64)> {
        let all = self.stretches().into_iter();
        all.map(|(a, b)| (self.angle(a), self.angle(b))).collect()
    }
}

/// The picture of a park, for moving.
struct Drawing {
    section: usize,
    palette: Palette,
    /// where each part stands, and the way back
    worlds: Vec<(Mat4, Mat4)>,
}

impl Drawing {
    fn read(st: &Store, e: &Entry) -> Result<Drawing> {
        let section = model_of(st, e)?;
        let palette = palette_of(st, e, section)?;
        let bones = st.actor_for(e, section)?.unwrap_or_default();
        let world = |i: usize| {
            let mut all = bones.iter();
            let b = all.find(|b| b.geo.is_some_and(|g| usize::from(g) == i));
            b.and_then(|b| b.world).unwrap_or(IDENTITY)
        };
        let worlds = (0..palette.objects.len()).map(world);
        Ok(Drawing {
            section,
            worlds: worlds.map(|w| (w, invert(&w))).collect(),
            palette,
        })
    }

    /// The same picture with its points moved.
    fn bent(&self, bend: &Bend) -> Result<Palette> {
        let mut out = self.palette.clone();
        if bend.is_nothing() {
            return Ok(out);
        }
        for (o, (world, back)) in out.objects.iter_mut().zip(&self.worlds) {
            let new = surface::moved(&o.positions, |p| {
                let to = bend.point(xform(world, p.map(f64::from), 1.0))?;
                Some(xform(back, to, 1.0).map(|v| v as f32))
            })?;
            if new == o.positions {
                continue;
            }
            let (was, now) = (surface::points(&o.positions)?, surface::points(&new)?);
            for axis in 0..3 {
                let edge = |all: &[[f32; 3]], f: fn(f32, f32) -> f32| {
                    all.iter().map(|p| p[axis]).reduce(f).unwrap_or(0.0)
                };
                // as much further out as the points went, and never further in
                let [lo, hi] = [2 * axis, 2 * axis + 1];
                o.bounds[lo] += (edge(&now, f32::min) - edge(&was, f32::min)).min(0.0);
                o.bounds[hi] += (edge(&now, f32::max) - edge(&was, f32::max)).max(0.0);
            }
            o.positions = new;
        }
        Ok(out)
    }
}

fn same_points(a: &Palette, b: &Palette) -> bool {
    let mut both = a.objects.iter().zip(&b.objects);
    a.objects.len() == b.objects.len() && both.all(|(a, b)| a.positions == b.positions)
}

/// Whether two collisions have the same triangles, whatever their surfaces.
fn same_triangles(a: &[u8], b: &[u8]) -> bool {
    let bits = |s: &[u8]| {
        let all = collision::points(s).unwrap_or_default();
        let all = all.into_iter().flatten().map(f32::to_bits);
        all.collect::<Vec<_>>()
    };
    a.len() == b.len() && bits(a) == bits(b)
}

/// In steps of a centimeter, which is as fine as the page has it.
fn rounded(v: f64) -> f64 {
    // no -0
    (v * 100.0).round() / 100.0 + 0.0
}

/// A park's fence in all of its files.
struct Now {
    shape: Shape,
    /// The file before any edit, which the shape is of. It is another park's when this one was
    /// replaced with a copy. None when the collision is of neither, and the shape is of the file
    /// as it is now.
    original: Option<Entry>,
    /// the park that this is a copy of
    copy_of: Option<usize>,
    by: Vec<Moved>,
    picture: bool,
    /// the collision as it is
    section: Vec<u8>,
    files: Vec<u64>,
    others: usize,
}

/// How the handles stand now, read from the points at their feet and tops. None when the
/// collision isn't the shape's with only the fence moved.
fn read_back(s: &Shape, section: &[u8]) -> Result<Option<Vec<Moved>>> {
    let (was, now) = (collision::points(&s.section)?, collision::points(section)?);
    if was.len() != now.len() {
        return Ok(None);
    }
    let one = |all: &[[f32; 3]], i: usize| all[i].map(f64::from);
    // A point at a top can stand a little beside its corner, and goes up by a little less than
    // the fence there. So the moves are found by trying, and by correcting what is off.
    let mut by = vec![Moved::default(); s.handles.len()];
    for _ in 0..40 {
        let moves = s.moves(&by);
        let bend = Bend {
            ring: &s.ring,
            by: &moves,
        };
        let off = |i: usize| {
            let p = one(&was, i);
            let (to, is) = (bend.point(p).unwrap_or(p), one(&now, i));
            Moved {
                out: far(is) - far(to),
                lift: to[1] - is[1],
            }
        };
        let wrong = s.handles.iter().map(|h| {
            let head = h.head?;
            Some((off(h.foot).out, off(head).lift))
        });
        let wrong: Vec<_> = wrong.collect();
        for (m, (out, lift)) in by.iter_mut().zip(wrong).filter_map(|(m, w)| Some((m, w?))) {
            m.out += out;
            m.lift += lift;
        }
    }
    for m in &mut by {
        (m.out, m.lift) = (rounded(m.out), rounded(m.lift));
    }
    let bend = Bend {
        ring: &s.ring,
        by: &s.moves(&by),
    };
    let bent = collision::edited(&s.section, mover(&bend), |_, tag| tag)?;
    Ok(same_triangles(&bent, section).then_some(by))
}

/// Whether two files have the same fence.
fn same_ring(a: &Ring, b: &Ring) -> bool {
    (-60..=60).all(|i| {
        let angle = f64::from(i).to_radians();
        (a.far(angle) - b.far(angle)).abs() < 0.5
    })
}

impl Now {
    fn read(st: &Store, sid: usize) -> Result<Now> {
        // the one for matches is the first
        let files = &stadiums::detail(st, sid)?.files;
        let id = files.first().context("this park has no file")?.entry;
        let e = st.get(&id.to_string())?;
        let section = collision_of(st, e)?;
        // its own original, then those of the parks it can be a copy of
        let from_original = |park: usize| -> Result<Option<(Shape, Vec<Moved>, Entry)>> {
            let files = &stadiums::detail(st, park)?.files;
            let id = files.first().context("this park has no file")?.entry;
            let was = st.as_it_was(st.get(&id.to_string())?)?;
            if collision_of(st, &was)?.len() != section.len() {
                return Ok(None);
            }
            let s = Shape::read(st, &was)?;
            Ok(read_back(&s, &section)?.map(|by| (s, by, was)))
        };
        let parks = std::iter::once(sid).chain((0..stadiums::NAMES.len()).filter(|p| *p != sid));
        let mut found = parks.filter_map(|p| Some((p, from_original(p).ok().flatten()?)));
        let (shape, by, original, copy_of) = match found.next() {
            Some((p, (s, by, was))) => (s, by, Some(was), (p != sid).then_some(p)),
            None => {
                let s = Shape::read(st, e)?;
                let by = vec![Moved::default(); s.handles.len()];
                (s, by, None, None)
            }
        };
        let was = original.as_ref().unwrap_or(e);
        let moves = shape.moves(&by);
        let bend = Bend {
            ring: &shape.ring,
            by: &moves,
        };
        // the picture was left where it was
        let still = !bend.is_nothing()
            && same_points(
                &palette_of(st, e, model_of(st, e)?)?,
                &palette_of(st, was, model_of(st, was)?)?,
            );
        let mut same = vec![id];
        let own = original.is_some() && copy_of.is_none();
        for f in files[1..].iter().filter(|_| own) {
            let e = st.get(&f.entry.to_string())?;
            let own = collision_of(st, e)?;
            let was = collision_of(st, &st.as_it_was(e)?)?;
            let ring = Park::read(&was).ok().and_then(|p| ring_of(&p));
            // one that was changed in another way stays out of this
            if ring.is_some_and(|r| same_ring(&r, &shape.ring))
                && same_triangles(&collision::edited(&was, mover(&bend), |_, t| t)?, &own)
            {
                same.push(f.entry);
            }
        }
        Ok(Now {
            others: files.len() - same.len(),
            shape,
            original,
            copy_of,
            by,
            picture: !still,
            section,
            files: same,
        })
    }

    /// Whether it is this park's own fence, moved or not.
    fn own(&self) -> bool {
        self.original.is_some() && self.copy_of.is_none()
    }

    fn stamp(&self) -> String {
        let mut h = DefaultHasher::new();
        (&self.section, self.picture, &self.files).hash(&mut h);
        format!("{:016x}", h.finish())
    }

    /// What each stretch is: the surface that most of its triangles have.
    fn surfaces(&self, section: &[u8]) -> Result<Vec<Option<u16>>> {
        let (_, tags, _) = collision::triangles(section)?;
        let most = |f: &Vec<usize>| {
            let mut count: HashMap<u16, usize> = HashMap::new();
            for &n in f {
                *count.entry(tags.get(n)? & !FOUL).or_default() += 1;
            }
            let most = count.into_iter().max_by_key(|c| (c.1, c.0));
            most.map(|c| c.0)
        };
        let faces = self.shape.faces(&self.shape.ends());
        Ok(faces.iter().map(most).collect())
    }

    /// The draft's moves, when it can be done.
    fn check(&self, d: &Draft) -> Result<Vec<Moved>> {
        if d.stamp != self.stamp() {
            return edit_error("The fence changed in the meantime. Cancel, and try again.");
        }
        let s = &self.shape;
        ensure!(
            d.points.len() == s.handles.len() && d.surfaces.len() == s.stretches().len(),
            "the fence has other points"
        );
        for (h, m) in s.handles.iter().zip(&d.points) {
            if !h.free && *m != Moved::default() {
                return edit_error("The fence can't be moved there.");
            }
            for &i in h.corners.iter().filter(|_| h.free) {
                let c = s.ring.corners[i];
                let (least, most) = reach(c.far);
                // the corners beside the one it is known by are a little nearer or further
                if !(least - 3.0..=most + 3.0).contains(&(c.far + m.out)) {
                    return edit_error(format!(
                        "The fence can stand {least:.0} to {most:.0} m from home there."
                    ));
                }
                if !(LOWEST - 0.01..=HIGHEST + 0.01).contains(&(c.top + m.lift)) {
                    return edit_error(format!(
                        "A fence can be {LOWEST:.0} to {HIGHEST:.0} m high."
                    ));
                }
            }
        }
        let known = |s: &u16| KINDS.iter().any(|k| k.0 == *s);
        ensure!(
            d.surfaces.iter().flatten().all(known),
            "no such kind of wall"
        );
        let one = |m: &Moved| Moved {
            out: rounded(m.out),
            lift: rounded(m.lift),
        };
        Ok(d.points.iter().map(one).collect())
    }
}

/// How near and how far a corner can stand.
fn reach(far: f64) -> (f64, f64) {
    (LEAST * far, (MOST * far).min(FARTHEST))
}

/// A park's fence, for the page.
pub fn fence(st: &Store, sid: usize) -> Result<Fence> {
    let now = Now::read(st, sid)?;
    let s = &now.shape;
    let view_only = !st.game.project() && !st.game.writable();
    let (surfaces, was) = (now.surfaces(&now.section)?, now.surfaces(&s.section)?);
    let walls = walls(&s.park);
    let point = |(h, m): (&Handle, &Moved)| {
        let c = s.ring.corners[h.main];
        let (least, most) = reach(c.far);
        let edge = |f: fn(f64, f64) -> f64| {
            let tops = h.corners.iter().map(|&i| s.ring.corners[i].top);
            tops.reduce(f).unwrap_or(c.top)
        };
        Point {
            at: [c.angle.sin() * c.far, -c.angle.cos() * c.far],
            far: c.far,
            top: c.top,
            now: *m,
            free: h.free,
            least,
            most,
            lowest: c.top + LOWEST - edge(f64::min),
            highest: c.top + HIGHEST - edge(f64::max),
        }
    };
    let each = s.stretches().into_iter().zip(surfaces.iter().zip(&was));
    let stretches = each.map(|((from, to), (surface, was))| Stretch {
        from,
        to,
        high: s
            .between(from, to, 5)
            .map(|a| height(&walls, a, Some(s.ring.far(a))))
            .fold(HIGHEST, f64::min),
        surface: *surface,
        was: *was,
    });
    let corners = s.ring.corners.iter().zip(&s.mix).map(|(c, m)| Bent {
        angle: c.angle,
        far: c.far,
        top: c.top,
        mix: *m,
    });
    let moved = now.by.iter().any(|m| *m != Moved::default());
    let slot = match now.own() {
        true => None,
        false => {
            let e = st.as_it_was(st.get(&now.files[0].to_string())?)?;
            let ring = ring_of(&Park::read(&collision_of(st, &e)?)?);
            ring.map(|r| r.corners.iter().map(|c| [c.angle, c.far]).collect())
        }
    };
    Ok(Fence {
        edit: match view_only {
            true => Can::no(
                "A disc image can only be looked at. Extract the game to change it.",
                Some("folder"),
            ),
            false => Can::yes(),
        },
        stamp: now.stamp(),
        points: s.handles.iter().zip(&now.by).map(point).collect(),
        stretches: stretches.collect(),
        corners: corners.collect(),
        picture: now.picture,
        changed: now.original.is_some() && (moved || surfaces != was),
        copy_of: now.copy_of.map(|p| stadiums::NAMES[p]),
        slot,
        others: now.others,
        files: now.files.clone(),
        kinds: KINDS.to_vec(),
    })
}

/// The files of a park with its fence as `d` has it. Only the ones that change, and None for one
/// that is the original file again.
pub fn made(st: &Store, sid: usize, d: &Draft) -> Result<Vec<(u64, Option<Vec<u8>>)>> {
    let now = Now::read(st, sid)?;
    let s = &now.shape;
    let (was, new) = (s.moves(&now.by), s.moves(&now.check(d)?));
    let bend = |by| Bend { ring: &s.ring, by };
    let (before, after) = (bend(&was), bend(&new));
    let (surfaces, first) = (now.surfaces(&now.section)?, now.surfaces(&s.section)?);
    let mut out = Vec::new();
    for &id in &now.files {
        let e = st.get(&id.to_string())?;
        let base = match (&now.original, now.copy_of) {
            (Some(was), Some(_)) => was.clone(),
            (Some(_), None) => st.as_it_was(e)?,
            (None, _) => e.clone(),
        };
        let info = st.info(e)?;
        let mut changed = HashMap::new();

        let old = collision_of(st, e)?;
        let own = Shape::plain(collision_of(st, &base)?)?;
        let mut tags = collision::triangles(&old)?.1;
        let picks = surfaces.iter().zip(&first).zip(&d.surfaces);
        for (faces, ((is, was), want)) in own.faces(&s.ends()).iter().zip(picks) {
            let Some(want) = want.filter(|w| Some(*w) != *is) else {
                continue;
            };
            for &n in faces {
                tags[n] = match Some(want) == *was {
                    true => own.park.triangles[n].1,
                    false => want | (tags[n] & FOUL),
                };
            }
        }
        let section = collision::edited(&own.section, mover(&after), |n, _| tags[n])?;
        if section != old {
            let at = info.sections.iter().find(|s| collision::is_table(s.magic));
            changed.insert(at.context("no collision")?.index, section);
        }

        let mut is = Drawing::read(st, e)?;
        let first = Drawing::read(st, &base)?;
        let ours = same_points(&is.palette, &first.palette)
            || same_points(&is.palette, &first.bent(&before)?);
        let first_points = first.palette.clone();
        let bent = match (ours, d.picture) {
            (true, true) => Some(first.bent(&after)?),
            (true, false) => Some(first.palette),
            // a model that someone put in goes along from where it is
            (false, true) => {
                let step = was.iter().zip(&new).map(|(a, b)| Move {
                    out: b.out - a.out,
                    lift: b.lift - a.lift,
                });
                Some(is.bent(&Bend {
                    ring: &s.ring.moved(&was),
                    by: &step.collect::<Vec<_>>(),
                })?)
            }
            (false, false) => None,
        };
        if let Some(bent) = bent.filter(|b| !same_points(b, &is.palette)) {
            let same = same_points(&bent, &first_points);
            for (o, b) in is.palette.objects.iter_mut().zip(bent.objects) {
                o.positions = b.positions;
                o.bounds = b.bounds;
            }
            // the original's own bytes, when it is that again
            let bytes = match same && now.own() {
                true => section_of(st, &base, is.section)?,
                false => is.palette.write()?,
            };
            changed.insert(is.section, bytes);
        }
        if !changed.is_empty() {
            let data = rebuild_container(&st.data(e)?, &info.sections, &changed)?;
            // the rebuilt file can have padding after its last section
            let first = st.data(&base)?;
            let rest = data.strip_prefix(first.as_slice());
            let original = now.own() && rest.is_some_and(|r| r.iter().all(|b| *b == 0));
            out.push((id, (!original).then_some(data)));
        }
    }
    Ok(out)
}

/// A draft with the fence as it was in the original game.
pub fn original(st: &Store, sid: usize) -> Result<Draft> {
    let now = Now::read(st, sid)?;
    if now.original.is_none() {
        return edit_error(
            "This park's walls and ground were replaced. Restore its file to get the original \
             fence back.",
        );
    }
    Ok(Draft {
        stamp: now.stamp(),
        points: vec![Moved::default(); now.by.len()],
        surfaces: now.surfaces(&now.shape.section)?,
        picture: true,
    })
}

/// What a player would notice about a draft.
pub fn problems(st: &Store, sid: usize, d: &Draft) -> Result<Vec<Problem>> {
    let now = Now::read(st, sid)?;
    let s = &now.shape;
    let by = now.check(d)?;
    let new = s.moves(&by);
    let bend = Bend {
        ring: &s.ring,
        by: &new,
    };
    let page = |p: P3| Some([p[0], -p[2]]);
    let mut out = Vec::new();
    let mut tell = |text: String, at: Option<[f64; 2]>, picture| {
        out.push(Problem { text, at, picture });
    };

    let bent = collision::edited(&s.section, mover(&bend), |_, tag| tag)?;
    let mut park = Park::read(&bent)?;
    for (faces, want) in s.faces(&s.ends()).iter().zip(&d.surfaces) {
        for (&n, want) in faces.iter().zip(want.iter().cycle()) {
            let tag = &mut park.triangles[n].1;
            *tag = want | (*tag & FOUL);
        }
    }
    let before = s.park.warnings().into_iter().map(|w| (w.kind, w));
    let before: HashMap<&str, Warning> = before.collect();
    for w in park.warnings() {
        let worse = |b: &Warning| w.bad > b.bad + 1e-6;
        if before.get(w.kind).is_none_or(worse) {
            tell(w.text, w.at.map(|[x, z]| [x, -z]), false);
        }
    }

    // a triangle that was turned over
    let turned = |a: &Triangle, b: &Triangle| match (facing(a), facing(b)) {
        // one that is thin or stands upright turns without anything to notice
        (Some(x), Some(y)) if narrow(a) > 0.5 && narrow(b) > 0.5 => {
            x[0] * y[0] + x[1] * y[1] + x[2] * y[2] < -0.3
        }
        _ => false,
    };
    let mut both = s.park.triangles.iter().zip(&park.triangles);
    if let Some((_, (t, _))) = both.find(|(a, b)| turned(&a.0, &b.0)) {
        tell(
            "The fence is bent so far that the park folds over beside it. The ball may go \
             through there"
                .into(),
            page(t[0]),
            false,
        );
    }

    // ground that was there and isn't any more, and more than a crack
    let around = [[0.0, 0.0], [0.4, 0.0], [-0.4, 0.0], [0.0, 0.4], [0.0, -0.4]];
    let ground = |p: &Park, at: P3, all: bool| {
        let on = |d: &[f64; 2]| p.below(at[0] + d[0], at[2] + d[1], 100.0, -50.0).is_some();
        match all {
            true => around.iter().all(on),
            false => around.iter().any(on),
        }
    };
    let gap = (-75..=75).find_map(|i| {
        let angle = f64::from(i).to_radians() + 0.004;
        (-20..=20).find_map(|step| {
            let at = place(angle, s.ring.far(angle) + f64::from(step), 0.0);
            let to = bend.point(at)?;
            (ground(&s.park, at, true) && !ground(&park, to, false)).then_some(to)
        })
    });
    if let Some(at) = gap {
        tell(
            "There is a gap in the ground beside the fence. The ball falls through there".into(),
            page(at),
            false,
        );
    }

    for (a, b) in s.stretches() {
        let still = |h: usize| by[h] == Moved::default();
        if !d.picture || (still(a) && still(b)) {
            continue;
        }
        let (off, at) = s.off(&new, s.between(a, b, 12));
        if off > OFF {
            let text = format!(
                "The fence that is seen is up to {off:.1} m from the one that the ball hits here"
            );
            tell(text, page(at), true);
        }
    }
    Ok(out)
}
