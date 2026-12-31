//! The path of a coil whose ends run out flat, as the curves of a 3D sketch.
//! Docs: FORMAT.md "Coil", MAPPING.md "Coil".

use crate::geom::{add, cross, dot, mul, sub, V3};
use crate::model::Wire;
use std::f64::consts::{PI, TAU};

/// How far the drawn path may lie off the true one, mm (a wire's own radius does not count).
pub(crate) const FIT: f64 = 1e-4;

/// The most knot spans one curve gets: SolidCraft takes 500 control points, three more than spans.
pub(crate) const SPANS: usize = 480;

/// How an end runs out, in radians: flat for `flat`, and between that and the climb `transition`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct End {
    pub transition: f64,
    pub flat: f64,
}

/// A coil about the line through `origin` along the unit vector `up`, the way it grows; mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Path {
    /// The middle of the profile.
    pub from: V3,
    pub origin: V3,
    pub up: V3,
    pub right_hand: bool,
    /// The climb of a full turn between the ends.
    pub pitch: f64,
    /// The turns without those of the ends.
    pub turns: f64,
    pub start: End,
    pub end: End,
}

/// The turns a coil of this pitch and height has besides those of its ends: a transition
/// climbs half as much as the same angle between the ends.
pub fn turns_of(pitch: f64, height: f64, start: End, end: End) -> f64 {
    height / pitch - (start.transition + end.transition) / (2.0 * TAU)
}

/// The height of a coil of this pitch and these turns.
pub fn height_of(pitch: f64, turns: f64, start: End, end: End) -> f64 {
    pitch * (turns + (start.transition + end.transition) / (2.0 * TAU))
}

/// One piece of the climb: over `angle`, from the height `low`, its slope (mm per radian)
/// going from `from` to `to` along 3u² − 2u³.
struct Climb {
    angle: f64,
    low: f64,
    from: f64,
    to: f64,
}

impl Climb {
    /// The height, its first and its second derivative at `t`.
    fn at(&self, t: f64) -> [f64; 3] {
        let (u, more) = (t / self.angle, self.to - self.from);
        [
            self.low + self.from * t + more * self.angle * u.powi(3) * (1.0 - 0.5 * u),
            self.from + more * u * u * (3.0 - 2.0 * u),
            more * 6.0 * u * (1.0 - u) / self.angle,
        ]
    }
}

impl Path {
    /// The curves, end to end from the profile on; `None` when the profile sits on the axis
    /// or there is nothing between the ends.
    pub fn wires(&self) -> Option<Vec<Wire>> {
        let out = sub(self.from, self.origin);
        let foot = add(self.origin, mul(self.up, dot(out, self.up)));
        let x = sub(self.from, foot);
        let radius = dot(x, x).sqrt();
        let numbers = [
            self.pitch, self.turns, self.start.flat, self.start.transition, self.end.flat, self.end.transition,
        ];
        if radius < 1e-6 || self.turns < 1e-9 || numbers.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return None;
        }
        let y = mul(cross(self.up, x), if self.right_hand { 1.0 } else { -1.0 });
        let normal = mul(self.up, if self.right_hand { 1.0 } else { -1.0 });
        let round = |a: f64| add(mul(x, a.cos()), mul(y, a.sin()));
        let point = |a: f64, z: f64| add(add(foot, mul(self.up, z)), round(a));

        let slope = self.pitch / TAU;
        let mut wires = Vec::new();
        let (mut angle, mut low) = (0.0, 0.0);
        for (long, from, to) in [
            (self.start.flat, 0.0, 0.0),
            (self.start.transition, 0.0, slope),
            (self.turns * TAU, slope, slope),
            (self.end.transition, slope, 0.0),
            (self.end.flat, 0.0, 0.0),
        ] {
            if long < 1e-9 {
                continue;
            }
            if from == 0.0 && to == 0.0 {
                // half a turn at most, so that three points say which arc it is
                let n = (long / PI - 1e-9).ceil().max(1.0);
                for i in 0..n as usize {
                    let at = |k: f64| point(angle + long * (i as f64 + k) / n, low);
                    wires.push(Wire::Arc {
                        start: at(0.0),
                        through: at(0.5),
                        end: at(1.0),
                        centre: add(foot, mul(self.up, low)),
                        normal,
                        radius,
                    });
                }
            } else {
                let climb = Climb { angle: long, low, from, to };
                let widest = (72.0 * FIT / radius).powf(0.25).min(0.5);
                let spans = (long / widest).ceil().max(2.0) as usize;
                let h = long / spans as f64;
                // the B-spline over even knots t whose control points are these goes through
                // the circle at each knot, and follows any cubic height
                let wider = 3.0 / (2.0 + h.cos());
                let inner = |i: usize| {
                    let t = h * i as f64;
                    let [z, _, bend] = climb.at(t);
                    let c = add(foot, mul(self.up, z - h * h / 6.0 * bend));
                    add(c, mul(round(angle + t), wider))
                };
                let end = |t: f64, step: f64| {
                    let [z, rise, _] = climb.at(t);
                    let on = point(angle + t, z);
                    let way = add(round(angle + t + 0.5 * PI), mul(self.up, rise));
                    (on, add(on, mul(way, step / 3.0)))
                };
                let pieces = spans.div_ceil(SPANS);
                for k in 0..pieces {
                    let (first, last) = (k * spans / pieces, (k + 1) * spans / pieces);
                    let ((a, a1), (z, z1)) =
                        (end(h * first as f64, h), end(h * last as f64, -h));
                    let mut points = vec![a, a1];
                    points.extend((first + 1..last).map(inner));
                    points.extend([z1, z]);
                    wires.push(Wire::Spline { points });
                }
                low = climb.at(long)[0];
            }
            angle += long;
        }
        Some(wires)
    }
}

/// The points a cubic spline over even knots with these control points is shown by.
pub fn spline_points(points: &[V3]) -> Vec<V3> {
    const STEPS: usize = 8;
    let Some(spans) = points.len().checked_sub(3).filter(|n| *n > 0) else {
        return points.to_vec();
    };
    (0..=spans * STEPS)
        .map(|k| spline_point(points, k as f64 / STEPS as f64))
        .collect()
}

/// The point at `t` of that spline of four control points or more, its knots 0, 1, 2, ...
pub fn spline_point(points: &[V3], t: f64) -> V3 {
    let spans = points.len() - 3;
    let knot = |i: usize| i.saturating_sub(3).min(spans) as f64;
    let span = (t.max(0.0) as usize).min(spans - 1);
    let mut d: [V3; 4] = [0, 1, 2, 3].map(|j| points[span + j]);
    for r in 1..=3 {
        for j in (r..=3).rev() {
            let (a, b) = (knot(span + j), knot(span + j + 4 - r));
            let share = (t - a) / (b - a);
            d[j] = add(mul(d[j - 1], 1.0 - share), mul(d[j], share));
        }
    }
    d[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quarter() -> End {
        End { transition: 0.5 * PI, flat: 0.5 * PI }
    }

    /// `Cartridge Mounting Base Spring.ipt`: 5 turns, 9.2 mm high, a quarter turn flat and a
    /// quarter turn of transition at each end.
    fn spring() -> Path {
        let ends = quarter();
        Path {
            from: [4.0, 0.0, 0.0],
            origin: [0.0; 3],
            up: [0.0, 0.0, 1.0],
            right_hand: true,
            pitch: 9.2 / 5.25,
            turns: 5.0,
            start: ends,
            end: ends,
        }
    }

    #[test]
    fn the_ends_take_turns_of_their_own_and_half_the_climb_of_their_transitions() {
        let (a, b) = (quarter(), End::default());
        assert!((turns_of(0.7, 6.6, a, b) - 9.303571).abs() < 1e-6); // Cartridge Retainer Spring
        assert!((height_of(1.9, 28.0, a, b) - 53.4375).abs() < 1e-9); // spr-naciagowa
    }

    #[test]
    fn the_path_is_drawn_end_to_end_and_stays_on_the_coil() {
        for right_hand in [true, false] {
            let path = Path { right_hand, ..spring() };
            let wires = path.wires().unwrap();
            let shown: Vec<Vec<V3>> = wires
                .iter()
                .map(|w| match w {
                    Wire::Spline { points } => spline_points(points),
                    _ => crate::sketch3d::arc_points(w),
                })
                .collect();
            assert_eq!(shown.len(), 5);
            for pair in shown.windows(2) {
                assert!(crate::geom::near(*pair[0].last().unwrap(), pair[1][0], 1e-9));
            }
            for p in shown.iter().flatten() {
                assert!((p[0].hypot(p[1]) - 4.0).abs() < 2.0 * FIT, "{p:?}");
            }
            // six turns in all, so it ends above its start
            let end = *shown[4].last().unwrap();
            assert!(crate::geom::near(end, [4.0, 0.0, 9.2], 1e-9), "{end:?}");
            // the height the file's own solid has at 180 and 540 degrees (0.219, 1.971 mm)
            assert!((shown[2][0][2] - 9.2 / 5.25 / 8.0).abs() < 1e-9);
            // the way round: the first quarter turn ends on +y for a right hand
            assert!((shown[0].last().unwrap()[1] - if right_hand { 4.0 } else { -4.0 }).abs() < 1e-9);
        }
    }

    #[test]
    fn a_long_coil_is_drawn_in_pieces() {
        let wires = Path { turns: 28.0, ..spring() }.wires().unwrap();
        let mut last: Option<V3> = None;
        for w in &wires {
            let shown = match w {
                Wire::Spline { points } => {
                    assert!(points.len() <= 500);
                    spline_points(points)
                }
                _ => crate::sketch3d::arc_points(w),
            };
            assert!(last.is_none_or(|l| crate::geom::near(l, shown[0], 1e-9)));
            assert!(shown.iter().all(|p| (p[0].hypot(p[1]) - 4.0).abs() < 2.0 * FIT));
            last = shown.last().copied();
        }
        assert_eq!(wires.len(), 6);
    }

    #[test]
    fn a_profile_on_the_axis_has_no_path() {
        assert_eq!(Path { from: [0.0, 0.0, 3.0], ..spring() }.wires(), None);
    }
}
