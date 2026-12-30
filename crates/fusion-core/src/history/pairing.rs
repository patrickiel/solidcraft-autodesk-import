//! The connectors that pair the two sections of a loft as Fusion pairs them, where one is a
//! circle and the other an outline of several pieces that meet tangent: by the way around
//! both outlines (docs/fusion/FORMAT.md "Loft", "A circle and an outline of several pieces").

use super::*;

/// How many points of each piece of an outline are paired at most.
const EACH: usize = 6;
/// The most connectors SolidCraft takes.
const MOST: usize = 64;

/// A piece of an outline as the outline runs along it: a whole curve of the written sketch.
#[derive(Debug, Clone, PartialEq)]
struct Side {
    /// The curve's id.
    id: String,
    run: Piece,
    /// Whether it runs as the curve is drawn.
    along: bool,
}

/// The one outline of a loft's section, on the plane (origin, x, y) of its sketch.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Around {
    plane: [[f64; 3]; 3],
    sides: Vec<Side>,
}

/// A loft of two sections with the connectors that pair them by the way around them.
#[derive(Debug, Clone, PartialEq)]
pub struct Paired {
    /// The loft's name.
    pub(super) loft: String,
    pub(super) connectors: Vec<Vec<(String, f64)>>,
    /// The sections that are faces, by their sketches' names, with their outline drawn: a
    /// connector names a curve.
    pub(super) drawn: Vec<Outlined>,
}

fn long(piece: &Piece) -> f64 {
    match piece {
        Piece::Line(a, b) => (a[0] - b[0]).hypot(a[1] - b[1]),
        Piece::Arc { r, sweep, .. } => r * sweep.abs(),
        Piece::Free { .. } => 0.0,
    }
}

/// The unit direction of a line or an arc at its start or its end.
fn heading(piece: &Piece, end: bool) -> V2 {
    match *piece {
        Piece::Arc { from, sweep, .. } => {
            let at = if end { from + sweep } else { from };
            [-at.sin() * sweep.signum(), at.cos() * sweep.signum()]
        }
        _ => {
            let (a, b, l) = (piece.at(0.0), piece.at(1.0), long(piece));
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        }
    }
}

impl Side {
    /// The place `t` of its way as SolidCraft says it: along a line from its first point, along
    /// an arc counter-clockwise, on a circle from the sketch's x axis.
    fn place(&self, t: f64) -> f64 {
        let at = match self.run {
            Piece::Arc { from, sweep, .. } if full(&self.run) => ((from + t * sweep) / TAU).rem_euclid(1.0),
            Piece::Arc { sweep, .. } if sweep < 0.0 => 1.0 - t,
            Piece::Line(..) if !self.along => 1.0 - t,
            _ => t,
        };
        num((at * 1e9).round() / 1e9)
    }

    /// The place of its way nearest to `p`, and how far off it is.
    fn nearest(&self, p: V2) -> (f64, f64) {
        let ends = [0.0, 1.0];
        let within = match self.run {
            Piece::Line(a, b) => ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / long(&self.run).powi(2),
            Piece::Arc { c, from, sweep, .. } => (((p[1] - c[1]).atan2(p[0] - c[0]) - from) * sweep.signum()).rem_euclid(TAU) / sweep.abs(),
            Piece::Free { .. } => 0.0,
        };
        let off = |t: f64| {
            let q = self.run.at(t);
            (t, (p[0] - q[0]).hypot(p[1] - q[1]))
        };
        ends.into_iter().chain((0.0..=1.0).contains(&within).then_some(within)).map(off).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.0, f64::MAX))
    }
}

impl Around {
    /// The outline of the loops `loops` in the sketch of the curves `curves`, whose ids are
    /// `ids`. None: several loops, a spline, a part of a curve, or a corner.
    pub fn of(plane: [[f64; 3]; 3], curves: &[Curve], ids: &[String], loops: &[Loop]) -> Option<Around> {
        let [one] = loops else { return None };
        let side = |run: &Piece| {
            let found = curves.iter().position(|c| {
                let whole = (long(&c.piece) - long(run)).abs() < 1e-5 && c.piece.distance(run.at(0.5)) < 1e-5;
                whole && (full(run) || [0.0, 1.0].iter().all(|t| [0.0, 1.0].iter().any(|u| near(run.at(*t), c.piece.at(*u), 1e-5))))
            })?;
            Some(Side { id: ids.get(found)?.clone(), run: run.clone(), along: near(run.at(0.0), curves[found].piece.at(0.0), 1e-5) })
        };
        let sides = one.pieces.iter().map(side).collect::<Option<Vec<_>>>()?;
        if sides.iter().any(|s| long(&s.run) < 1e-6) {
            return None;
        }
        let smooth = (0..sides.len()).all(|k| {
            let (a, b) = (heading(&sides[k].run, true), heading(&sides[(k + 1) % sides.len()].run, false));
            a[0] * b[0] + a[1] * b[1] > 1.0 - 1e-6
        });
        smooth.then_some(Around { plane, sides })
    }

    fn round(&self) -> bool {
        matches!(&self.sides[..], [one] if full(&one.run))
    }

    fn length(&self) -> f64 {
        self.sides.iter().map(|s| long(&s.run)).sum()
    }

    /// The vector its area is, by the sense it runs in.
    fn area(&self) -> [f64; 3] {
        let points: Vec<V2> = self.sides.iter().flat_map(|s| (0..8).map(|k| s.run.at(f64::from(k) / 8.0))).collect();
        let twice: f64 = (0..points.len()).map(|k| (points[k], points[(k + 1) % points.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
        cross(self.plane[1], self.plane[2]).map(|c| c * twice)
    }

    fn turned(&self) -> Around {
        let back = |s: &Side| Side { run: s.run.reversed(), along: !s.along, ..s.clone() };
        Around { sides: self.sides.iter().rev().map(back).collect(), ..self.clone() }
    }

    /// The side and the place on it after the way `s` from its start.
    fn after(&self, s: f64) -> (String, f64) {
        let mut left = s.rem_euclid(self.length());
        for side in &self.sides {
            let l = long(&side.run);
            if left < l {
                return (side.id.clone(), side.place(left / l));
            }
            left -= l;
        }
        (self.sides[0].id.clone(), self.sides[0].place(0.0))
    }

    /// The way from its start to its point nearest to `at` (the component's coordinates, mm).
    fn way_to(&self, at: [f64; 3]) -> f64 {
        let v = [0, 1, 2].map(|k| at[k] - self.plane[0][k]);
        let p = [dot(v, self.plane[1]), dot(v, self.plane[2])];
        let (mut before, mut best) = (0.0, (0.0, f64::MAX));
        for side in &self.sides {
            let (t, off) = side.nearest(p);
            if off < best.1 - 1e-9 {
                best = (before + t * long(&side.run), off);
            }
            before += long(&side.run);
        }
        best.0
    }
}

/// The connectors of a loft from `first` to `last`: from the point the last outline starts at
/// and the nearest one of the first, the same share of the way around each. None where neither
/// or both are circles.
pub(super) fn connectors(first: &Around, last: &Around) -> Option<Vec<Vec<(String, f64)>>> {
    if first.round() == last.round() {
        return None;
    }
    let first = if dot(first.area(), last.area()) < 0.0 { first.turned() } else { first.clone() };
    let start = last.sides[0].run.at(0.0);
    let start = [0, 1, 2].map(|k| last.plane[0][k] + start[0] * last.plane[1][k] + start[1] * last.plane[2][k]);
    let ahead = first.way_to(start) / first.length();
    let (many, shift) = if first.round() { (last, 0.0) } else { (&first, ahead) };
    let each = (MOST / many.sides.len()).min(EACH);
    if each == 0 {
        return None;
    }
    let mut out = Vec::new();
    let mut before = 0.0;
    for side in &many.sides {
        for k in 0..each {
            let share = (before + long(&side.run) * k as f64 / each as f64) / many.length();
            // the share of the last outline's way
            let share = share - shift;
            let own = (side.id.clone(), side.place(k as f64 / each as f64));
            out.push(match first.round() {
                true => vec![first.after((share + ahead) * first.length()), own],
                false => vec![own, last.after(share * last.length())],
            });
        }
        before += long(&side.run);
    }
    Some(out)
}

#[cfg(test)]
impl Paired {
    pub fn of(loft: &str, connectors: Vec<Vec<(String, f64)>>, drawn: Vec<Outlined>) -> Self {
        Paired { loft: loft.into(), connectors, drawn }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The outline of the pieces `run`, each a curve of the sketch, on the plane at height `z`.
    fn around(run: &[Piece], z: f64, y: [f64; 3]) -> Option<Around> {
        let curve = |piece: &Piece| Curve { object: 0, primary: None, secondary: None, piece: piece.clone(), ellipse: None, elliptic: false, height: 0.0, construction: false };
        let curves: Vec<Curve> = run.iter().map(curve).collect();
        Around::of([[0.0, 0.0, z], [1.0, 0.0, 0.0], y], &curves, &ids_of(&tables(&curves)), &[Loop { pieces: run.to_vec(), outer: true }])
    }

    /// Two half circles of radius 1 with lines of length `PI` between them.
    fn slot() -> Vec<Piece> {
        let h = PI / 2.0;
        vec![
            Piece::Line([-h, -1.0], [h, -1.0]),
            Piece::Arc { c: [h, 0.0], r: 1.0, from: -h, sweep: PI },
            Piece::Line([h, 1.0], [-h, 1.0]),
            Piece::Arc { c: [-h, 0.0], r: 1.0, from: h, sweep: PI },
        ]
    }

    /// `z_chain_guide.f3d`, Loft1: the same share of the way around each outline.
    #[test]
    fn a_circle_and_an_outline_of_several_pieces_are_paired_by_the_way_around_them() {
        let up = [0.0, 1.0, 0.0];
        let circle = [Piece::Arc { c: [0.0, 0.0], r: 5.0, from: PI, sweep: TAU }];
        let (slot, round) = (around(&slot(), 0.0, up).unwrap(), around(&circle, 9.0, up).unwrap());
        let made = connectors(&slot, &round).unwrap();
        assert_eq!(made.len(), 4 * EACH);
        let at = |k: usize| (made[k][0].0.as_str(), made[k][0].1, made[k][1].0.as_str(), (made[k][1].1 * 1e6).round() / 1e6);
        // the circle starts at (-5, 0): the middle of the slot's last arc stands opposite
        assert_eq!([at(0), at(EACH / 2), at(EACH), at(3 * EACH + EACH / 2)], [("l1", 0.0, "c1", 0.625), ("l1", 0.5, "c1", 0.75), ("a1", 0.0, "c1", 0.875), ("a2", 0.5, "c1", 0.5)]);

        // from the circle, seen from the other side: the same pairs, the circle's place first
        let mirrored = around(&circle, 9.0, [0.0, -1.0, 0.0]).unwrap();
        let turned = connectors(&mirrored, &slot).unwrap();
        assert_eq!((turned[EACH / 2][0].0.as_str(), turned[EACH / 2][1].clone()), ("c1", ("l1".to_string(), 0.5)));
        // the circle starts nearest to the slot's start, at atan(1 / (PI / 2)) from the x axis
        let start = 0.5 - (2.0 / PI).atan() / TAU;
        assert!((turned[EACH / 2][0].1 - (start - 0.125)).abs() < 1e-6, "{:?}", turned[EACH / 2]);

        // two circles, two outlines of several pieces, an outline with a corner, one with a hole
        assert_eq!((connectors(&round, &round), connectors(&slot, &slot)), (None, None));
        let corner = [Piece::Line([0.0, 0.0], [2.0, 0.0]), Piece::Line([2.0, 0.0], [0.0, 2.0]), Piece::Line([0.0, 2.0], [0.0, 0.0])];
        assert_eq!(around(&corner, 0.0, up), None);
        assert_eq!(Around::of([[0.0; 3], [1.0, 0.0, 0.0], up], &[], &[], &[Loop { pieces: vec![], outer: true }, Loop { pieces: vec![], outer: false }]), None);
    }

    #[test]
    fn a_paired_loft_has_its_face_drawn_and_its_connectors() {
        let link = Feature::Sketch { name: "Loft1 (face)".into(), plane: None, sketch: json!({ "links": [] }) };
        let loft = Feature::Loft { name: "Loft1".into(), sketches: vec![1, 0], points: vec![vec![[1.0, 2.0]], vec![]], connectors: vec![], operation: "cut", bodies: vec![] };
        let mut h = History { features: vec![link, loft], ..History::default() };
        assert_eq!(h.lofts_paired(), None);
        let pair = vec![vec![("l1".to_string(), 0.5), ("c1".to_string(), 0.25)]];
        h.paired = vec![Paired::of("Loft1", pair.clone(), vec![Outlined::of("Loft1 (face)", json!({ "curves": [] }), vec![[3.0, 4.0]])])];
        let got = h.lofts_paired().unwrap();
        assert!(matches!(&got.features[0], Feature::Sketch { sketch, .. } if *sketch == json!({ "curves": [] })));
        assert!(matches!(&got.features[1], Feature::Loft { points, connectors, .. } if *points == [vec![[1.0, 2.0]], vec![[3.0, 4.0]]] && *connectors == pair));
        assert_eq!(got.losses.iter().map(|l| (l.code, l.count)).collect::<Vec<_>>(), [("loft-pairing", 1)]);
    }
}
