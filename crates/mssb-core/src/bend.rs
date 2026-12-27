//! Moves and raises a park's fence by bending the space around it.
//!
//! What a ball hits and what is drawn are two meshes, with corners in different places. So no
//! triangle of one stands for one of the other. Instead, one function says where each point
//! goes, and it is applied to both. A corner that several triangles share stays shared, so no
//! gap opens between them.
//!
//! Every park has one fence all around home that is met once in each direction. Its corners are
//! the [`Ring`]. A point's direction from home never changes: it moves straight in or out and up
//! or down, by how the fence moves in its direction and how far from the fence it is. The foul
//! lines and poles stay in their direction too.
//!
//! The page has the same function for its preview (`fence.ts`).

/// A point in the game's space: y points down, and z from home to center field.
pub type P3 = [f64; 3];

/// The ground in front of the fence stretches from this share of the way.
const FRONT: f64 = 0.7;
/// What is behind the fence moves along up to this far behind it, and less and less from there.
const KEEP: f64 = 3.0;
const BEHIND: f64 = 60.0;
/// What is raised with the fence: as far in front of it and behind it, and then less and less.
const LIFTED: f64 = 3.0;
const LIFT_FRONT: f64 = 3.0;
const LIFT_BEHIND: f64 = 8.0;
/// What is lower than this stays when the fence is raised: a drawn fence often starts a little
/// above the ground. No fence gets lower than this.
const FOOT: f64 = 0.9;

/// The fence seen from above, in the order of the directions from home.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ring {
    pub corners: Vec<Corner>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Corner {
    /// The direction from home: 0 is center field, and right field is positive.
    pub angle: f64,
    /// how far from home
    pub far: f64,
    /// how high the lowest wall that ends here is
    pub top: f64,
}

pub fn direction(x: f64, z: f64) -> f64 {
    x.atan2(z)
}

/// How far the line between two corners is from home in a direction.
fn line(a: f64, ra: f64, b: f64, rb: f64, angle: f64) -> f64 {
    let below = ra * (angle - a).sin() + rb * (b - angle).sin();
    if below.abs() < 1e-9 {
        return ra;
    }
    ra * rb * (b - a).sin() / below
}

impl Ring {
    /// The corners before and after a direction, and how far between them it is.
    fn place(&self, angle: f64) -> (usize, usize, f64) {
        let n = self.corners.len();
        let after = self.corners.partition_point(|c| c.angle <= angle);
        let (i, j) = ((after + n - 1) % n, after % n);
        let turn = std::f64::consts::TAU;
        let wide = (self.corners[j].angle - self.corners[i].angle).rem_euclid(turn);
        let at = (angle - self.corners[i].angle).rem_euclid(turn);
        (i, j, if wide > 1e-9 { at / wide } else { 0.0 })
    }

    /// How far from home the fence is in a direction.
    pub fn far(&self, angle: f64) -> f64 {
        let (i, j, _) = self.place(angle);
        let (a, b) = (self.corners[i], self.corners[j]);
        line(a.angle, a.far, b.angle, b.far, angle)
    }

    /// The fence after its corners moved.
    pub fn moved(&self, by: &[Move]) -> Ring {
        let corners = self.corners.iter().zip(by).map(|(c, m)| Corner {
            far: c.far + m.out,
            top: c.top + m.lift,
            ..*c
        });
        Ring {
            corners: corners.collect(),
        }
    }
}

/// How a corner moves: away from home, and up.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Move {
    pub out: f64,
    pub lift: f64,
}

/// A fence and how each of its corners moves.
#[derive(Debug, Clone, Copy)]
pub struct Bend<'a> {
    pub ring: &'a Ring,
    pub by: &'a [Move],
}

impl Bend<'_> {
    pub fn is_nothing(&self) -> bool {
        self.by.iter().all(|m| *m == Move::default())
    }

    /// Where a point goes, or None when it stays.
    pub fn point(&self, p: P3) -> Option<P3> {
        let far = p[0].hypot(p[2]);
        let angle = direction(p[0], p[2]);
        let (i, j, t) = self.ring.place(angle);
        let (a, b) = (self.ring.corners[i], self.ring.corners[j]);
        let (ma, mb) = (self.by[i], self.by[j]);
        if far < 1e-6 || (ma == Move::default() && mb == Move::default()) {
            return None;
        }
        let was = line(a.angle, a.far, b.angle, b.far, angle);
        let now = line(a.angle, a.far + ma.out, b.angle, b.far + mb.out, angle);
        let out = now - was;
        let fade = |past: f64, over: f64| (1.0 - past / over).clamp(0.0, 1.0);
        let share = if far <= was {
            let start = (FRONT * was).min(0.8 * now);
            ((far - start) / (was - start)).clamp(0.0, 1.0)
        } else {
            fade(far - was - KEEP, BEHIND.max(2.0 * out.abs()))
        };
        let lift = ma.lift + (mb.lift - ma.lift) * t;
        // a little below the top counts as the top, where two corners aren't quite as high
        let top = a.top + (b.top - a.top) * t - 0.05;
        let foot = FOOT.min(top / 2.0);
        let raised = if far <= was {
            fade(was - far - LIFTED, LIFT_FRONT)
        } else {
            fade(far - was - LIFTED, LIFT_BEHIND)
        };
        let up = lift * ((-p[1] - foot) / (top - foot)).clamp(0.0, 1.0) * raised;
        if share * out == 0.0 && up == 0.0 {
            return None;
        }
        let k = (far + share * out) / far;
        Some([p[0] * k, p[1] - up, p[2] * k])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fence with corners every 30 degrees, 90 from home and 4 high.
    fn ring() -> Ring {
        let corner = |i: i32| Corner {
            angle: f64::from(i * 30).to_radians(),
            far: 90.0,
            top: 4.0,
        };
        Ring {
            corners: (-5..=6).map(corner).collect(),
        }
    }

    fn at(angle: f64, far: f64, up: f64) -> P3 {
        let a = angle.to_radians();
        [a.sin() * far, -up, a.cos() * far]
    }

    fn near(a: P3, b: P3) {
        let off = (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max);
        assert!(off < 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn a_straight_wall_stays_straight() {
        let r = ring();
        let mut by = vec![Move::default(); 12];
        by[5].out = 12.0; // center field
        let b = Bend { ring: &r, by: &by };
        let (one, two) = (at(0.0, 102.0, 0.0), at(30.0, 90.0, 0.0));
        near(b.point(at(0.0, 90.0, 0.0)).unwrap(), one);
        assert_eq!(b.point(at(60.0, 90.0, 0.0)), None);
        for angle in [4.0, 15.0, 26.0f64] {
            let p = b.point(at(angle, r.far(angle.to_radians()), 0.0)).unwrap();
            // on the line between the two corners, in the direction it was
            let cross = (two[0] - one[0]) * (p[2] - one[2]) - (two[2] - one[2]) * (p[0] - one[0]);
            assert!(cross.abs() < 1e-6, "{cross}");
            assert!((direction(p[0], p[2]) - angle.to_radians()).abs() < 1e-9);
        }
    }

    #[test]
    fn nothing_changes_its_order() {
        let r = ring();
        for out in [-36.0, -15.0, 15.0, 54.0] {
            let by = vec![Move { out, lift: 0.0 }; 12];
            let b = Bend { ring: &r, by: &by };
            let mut last = 0.0;
            for far in 1..400 {
                let p = at(0.0, f64::from(far), 0.0);
                let z = b.point(p).unwrap_or(p)[2];
                assert!(z > last, "{out} {far}: {z} after {last}");
                last = z;
            }
        }
        // the infield stays where it is
        let by = vec![
            Move {
                out: -15.0,
                lift: 0.0
            };
            12
        ];
        assert_eq!(Bend { ring: &r, by: &by }.point(at(0.0, 59.0, 0.0)), None);
    }

    #[test]
    fn only_the_fence_is_raised() {
        let r = ring();
        let by = vec![
            Move {
                out: 0.0,
                lift: 10.0
            };
            12
        ];
        let b = Bend { ring: &r, by: &by };
        near(b.point(at(0.0, 90.0, 4.0)).unwrap(), at(0.0, 90.0, 14.0));
        // a sign on top of it goes up as it is
        near(b.point(at(0.0, 90.5, 6.0)).unwrap(), at(0.0, 90.5, 16.0));
        for still in [(90.0, 0.0), (90.0, -3.0), (80.0, 5.0), (102.0, 9.0)] {
            assert_eq!(b.point(at(0.0, still.0, still.1)), None, "{still:?}");
        }
    }

    #[test]
    fn a_moved_fence_can_be_moved_on() {
        let r = ring();
        let step = |out| vec![Move { out, lift: 1.0 }; 12];
        let (one, two) = (step(5.0), step(-2.0));
        let half = r.moved(&one);
        let p = Bend { ring: &r, by: &one }.point(at(3.0, r.far(0.05), 4.0));
        let p = Bend {
            ring: &half,
            by: &two,
        }
        .point(p.unwrap())
        .unwrap();
        assert!((p[1] + 6.0).abs() < 1e-6);
        assert_eq!(half.corners[0].far, 95.0);
    }
}
