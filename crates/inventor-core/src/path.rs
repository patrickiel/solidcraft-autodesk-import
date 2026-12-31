//! The path of a sweep that is no curve of a 2D sketch, as the curves of a 3D sketch
//! (FORMAT.md, MAPPING.md "Sweep").
use std::f64::consts::PI;

use crate::brep::{Curve, LoneEdge};
use crate::coil::{spline_point, FIT, SPANS};
use crate::geom::{add, cross, dot, mul, sub, V3};
use crate::model::Wire;

/// How far (mm) a curve may start from the end of the one before it.
const NEAR: f64 = 1e-4;

/// The curves of `wire` end to end, and how far (mm) a drawn spline may be from the true curve.
/// `near`: the most that may be.
pub fn curves(wire: &[LoneEdge], near: f64) -> Result<(Vec<Wire>, f64), String> {
    let mut out = Vec::new();
    let mut off = 0.0f64;
    let mut last: Option<V3> = None;
    for edge in wire {
        let (a, b) = edge.ends;
        if last.is_some_and(|l| far(l, a) > NEAR) {
            return Err("its path is not one chain of curves".into());
        }
        last = Some(b);
        match (&edge.curve, edge.range) {
            (Curve::Line { .. }, _) => out.push(Wire::Line { a, b }),
            (
                Curve::Ellipse {
                    centre,
                    normal,
                    major,
                    radius,
                    ratio,
                },
                Some((from, to)),
            ) if *ratio == 1.0 => {
                let across = cross(*normal, *major);
                let at = |t: f64| {
                    let (sin, cos) = t.sin_cos();
                    add(*centre, add(mul(*major, radius * cos), mul(across, radius * sin)))
                };
                // SolidCraft's arc is through three points: half a turn at most
                let parts = ((to - from).abs() / PI - 1e-9).ceil().max(1.0) as usize;
                let normal = if to > from { *normal } else { mul(*normal, -1.0) };
                let step = (to - from) / parts as f64;
                for i in 0..parts {
                    let t = from + step * i as f64;
                    out.push(Wire::Arc {
                        start: if i == 0 { a } else { at(t) },
                        through: at(t + 0.5 * step),
                        end: if i + 1 == parts { b } else { at(t + step) },
                        centre: *centre,
                        normal,
                        radius: *radius,
                    });
                }
            }
            (
                curve @ Curve::Spline {
                    degree: 1..=3,
                    knots,
                    weights: None,
                    tolerance,
                    ..
                },
                Some((from, to)),
            ) => {
                if *tolerance > near {
                    return Err(format!(
                        "a spline of its path is stored only to within {tolerance} mm"
                    ));
                }
                off = off.max(*tolerance);
                // between two knots the spline is one cubic, which four control points give
                let (lo, hi) = (from.min(to), from.max(to));
                let slack = 1e-9 * (hi - lo);
                let mut at = vec![lo];
                at.extend(knots.iter().filter(|&&k| k > lo + slack && k < hi - slack));
                at.push(hi);
                if from > to {
                    at.reverse();
                }
                for span in at.windows(2) {
                    let point = |k: f64| {
                        curve
                            .spline_point(span[0] + k / 3.0 * (span[1] - span[0]))
                            .ok_or("a spline of its path could not be read")
                    };
                    let [p, q, r, s] = [point(0.0)?, point(1.0)?, point(2.0)?, point(3.0)?];
                    let of = |k: [f64; 4]| {
                        std::array::from_fn(|i| {
                            (k[0] * p[i] + k[1] * q[i] + k[2] * r[i] + k[3] * s[i]) / 6.0
                        })
                    };
                    out.push(Wire::Spline {
                        points: vec![p, of([-5.0, 18.0, -9.0, 2.0]), of([2.0, -9.0, 18.0, -5.0]), s],
                    });
                }
            }
            (curve, Some((from, to))) => {
                // an arc of an ellipse, a spline of a higher degree or a rational one
                if let Curve::Spline { tolerance, .. } = curve {
                    if *tolerance > near {
                        return Err(format!(
                            "a spline of its path is stored only to within {tolerance} mm"
                        ));
                    }
                    off = off.max(*tolerance);
                }
                let points = fitted(|t| point_of(curve, from + t * (to - from)))
                    .ok_or("a curve of its path could not be drawn as a cubic spline")?;
                off = off.max(FIT);
                out.push(Wire::Spline { points });
            }
            _ => return Err("a curve of its path has no ends".into()),
        }
    }
    Ok((out, off))
}

fn point_of(curve: &Curve, t: f64) -> Option<V3> {
    match curve {
        Curve::Ellipse {
            centre,
            normal,
            major,
            radius,
            ratio,
        } => {
            let across = mul(cross(*normal, *major), ratio * radius);
            let (sin, cos) = t.sin_cos();
            Some(add(*centre, add(mul(*major, radius * cos), mul(across, sin))))
        }
        curve => curve.spline_point(t),
    }
}

/// The control points of a cubic spline over even knots that follows the curve `of` (0 to 1)
/// within [`FIT`]: through its points at the knots, with its tangents at both ends.
fn fitted(of: impl Fn(f64) -> Option<V3>) -> Option<Vec<V3>> {
    const STEP: f64 = 1e-5;
    let (first, last) = (of(0.0)?, of(1.0)?);
    let rise = |from: V3, near: V3, next: V3| -> V3 {
        std::array::from_fn(|i| (4.0 * near[i] - 3.0 * from[i] - next[i]) / (2.0 * STEP))
    };
    let start = rise(first, of(STEP)?, of(2.0 * STEP)?);
    let end = rise(last, of(1.0 - STEP)?, of(1.0 - 2.0 * STEP)?);
    let mut spans = 2;
    while spans <= SPANS {
        let n = spans as f64;
        let mut points = vec![[0.0; 3]; spans + 3];
        points[0] = first;
        points[1] = add(first, mul(start, 1.0 / (3.0 * n)));
        points[spans + 1] = add(last, mul(end, 1.0 / (3.0 * n)));
        points[spans + 2] = last;
        // at knot k the spline is a mean of the control points k, k + 1 and k + 2
        let knot = |i: usize| i.saturating_sub(3).min(spans) as f64;
        let mut upper = vec![0.0; spans + 2];
        for k in 1..spans {
            let t = k as f64;
            let (a, b, c, d) = (knot(k + 1), knot(k + 2), knot(k + 4), knot(k + 5));
            let before = (c - t) * (c - t) / ((c - a) * (c - b));
            let after = (t - b) * (t - b) / ((d - b) * (c - b));
            let of_knot = of(t / n)?;
            let from = points[k];
            let main = 1.0 - before - after - before * if k > 1 { upper[k] } else { 0.0 };
            upper[k + 1] = after / main;
            points[k + 1] =
                std::array::from_fn(|i| (of_knot[i] - before * from[i]) / main);
        }
        for k in (1..spans).rev() {
            let next = points[k + 2];
            points[k + 1] = sub(points[k + 1], mul(next, upper[k + 1]));
        }
        let close = (0..4 * spans).all(|k| {
            let t = (k as f64 + 0.5) / 4.0;
            of(t / n).is_some_and(|p| far(p, spline_point(&points, t)) <= FIT)
        });
        if close {
            return Some(points);
        }
        spans *= 2;
        // the last try is the most SolidCraft takes
        if spans > SPANS && spans < 2 * SPANS {
            spans = SPANS;
        }
    }
    None
}

/// Curves that follow each other without a corner as one cubic spline within [`FIT`] of them;
/// `None` when there is a corner or no such spline.
pub fn joined(wires: &[Wire]) -> Option<Wire> {
    const STEP: f64 = 1e-6;
    let rise = |w: &Wire, t: f64| {
        let (a, b) = ((t - STEP).max(0.0), (t + STEP).min(1.0));
        mul(sub(at(w, b), at(w, a)), 1.0 / (b - a))
    };
    // each curve takes the share of the whole at which the speed does not jump at a joint
    let mut ends = vec![0.0, 1.0];
    let mut share = 1.0;
    for pair in wires.windows(2) {
        let (a, b) = (rise(&pair[0], 1.0), rise(&pair[1], 0.0));
        let (long, next) = (dot(a, a).sqrt(), dot(b, b).sqrt());
        if !(long > 1e-9 && next > 1e-9) || dot(a, b) < (1.0 - 1e-8) * long * next {
            return None;
        }
        share *= next / long;
        ends.push(ends[ends.len() - 1] + share);
    }
    let whole = *ends.last()?;
    let points = fitted(|t| {
        let s = t * whole;
        let i = ends.partition_point(|e| *e <= s).clamp(1, wires.len()) - 1;
        Some(at(wires.get(i)?, (s - ends[i]) / (ends[i + 1] - ends[i])))
    })?;
    Some(Wire::Spline { points })
}

fn far(a: V3, b: V3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// The point of a curve made by [`curves`], `t` from 0 at its start to 1 at its end.
pub fn at(wire: &Wire, t: f64) -> V3 {
    match wire {
        Wire::Line { a, b } => add(*a, mul(sub(*b, *a), t)),
        Wire::Arc {
            start,
            end,
            centre,
            normal,
            ..
        } => {
            let x = sub(*start, *centre);
            let y = cross(*normal, x);
            let e = sub(*end, *centre);
            let turn = dot(e, y).atan2(dot(e, x));
            // half a turn at most, and at just that the sign may be the other
            let turn = if turn < 0.0 { turn + 2.0 * PI } else { turn };
            let (sin, cos) = (t * turn).sin_cos();
            add(*centre, add(mul(x, cos), mul(y, sin)))
        }
        Wire::Spline { points } => {
            spline_point(points, t * (points.len() - 3) as f64)
        }
        Wire::Point(p) => *p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn an_arc_of_an_ellipse_and_a_helix_are_followed() {
        let helix = |t: f64| {
            let (sin, cos) = (40.0 * t).sin_cos();
            Some([5.0 * cos, 5.0 * sin, 9.0 * t])
        };
        let ellipse = Curve::Ellipse {
            centre: [1.0, 2.0, 3.0],
            normal: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 13.0,
            ratio: 0.4,
        };
        let arc = |t: f64| point_of(&ellipse, 0.2 + 1.9 * t);
        for of in [&helix as &dyn Fn(f64) -> Option<V3>, &arc] {
            let points = fitted(of).unwrap();
            let wire = Wire::Spline { points };
            for k in 0..=1000 {
                let t = k as f64 / 1000.0;
                assert!(far(at(&wire, t), of(t).unwrap()) < 1.1 * FIT, "{t}");
            }
        }
    }

    #[test]
    fn a_path_without_corners_is_joined_to_one_spline() {
        // `pifhose.1202420070353.ipt`, about: short lines on both ends of a bent cubic
        let bend = |last: V3| {
            vec![
                Wire::Line { a: [0.0, 0.0, -0.1], b: [0.0; 3] },
                Wire::Spline {
                    points: vec![[0.0; 3], [0.0, 0.0, 60.0], [20.0, 9.0, 120.0], [20.0, 9.0, 180.0]],
                },
                Wire::Line { a: [20.0, 9.0, 180.0], b: last },
            ]
        };
        let wires = bend([20.0, 9.0, 180.1]);
        let one = joined(&wires).unwrap();
        assert!(far(at(&one, 0.0), [0.0, 0.0, -0.1]) < 1e-9);
        assert!(far(at(&one, 1.0), [20.0, 9.0, 180.1]) < 1e-9);
        for k in 0..=50 {
            let p = at(&wires[1], k as f64 / 50.0);
            let near = (0..=20000).map(|j| far(at(&one, j as f64 / 20000.0), p));
            assert!(near.fold(f64::MAX, f64::min) < 0.006, "{p:?}");
        }
        assert_eq!(joined(&bend([21.0, 9.0, 180.1])), None);
    }

    #[test]
    fn a_path_is_drawn_as_lines_arcs_and_cubics() {
        let line = LoneEdge {
            curve: Curve::Line {
                origin: [0.0; 3],
                direction: [0.0, 0.0, 1.0],
            },
            range: None,
            ends: ([0.0, 0.0, -5.0], [0.0; 3]),
        };
        // three quarters of a turn, run against the circle's own sense
        let arc = LoneEdge {
            curve: Curve::Ellipse {
                centre: [2.0, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                major: [-1.0, 0.0, 0.0],
                radius: 2.0,
                ratio: 1.0,
            },
            range: Some((0.0, -3.0 * FRAC_PI_2)),
            ends: ([0.0; 3], [2.0, 0.0, 2.0]),
        };
        let mut arc = arc;
        let whole = |t: f64| {
            let (sin, cos) = t.sin_cos();
            // normal × major = [0, 0, 1]
            [2.0 - 2.0 * cos, 0.0, 2.0 * sin]
        };
        arc.ends.1 = whole(-3.0 * FRAC_PI_2);
        // the cubic x = t³ over 0..2 with a knot at 1, from 2 back to 0.5
        let end = arc.ends.1;
        let cubic = Curve::Spline {
            degree: 3,
            knots: vec![0.0, 1.0, 2.0],
            multiplicities: vec![4, 1, 4],
            points: vec![0.0, 0.0, 0.0, 4.0, 8.0]
                .into_iter()
                .map(|x| [x, end[1], end[2]])
                .collect(),
            weights: None,
            closed: false,
            tolerance: 0.0,
        };
        let spline = LoneEdge {
            range: Some((2.0, 0.5)),
            ends: (
                cubic.spline_point(2.0).unwrap(),
                cubic.spline_point(0.5).unwrap(),
            ),
            curve: cubic.clone(),
        };
        let (made, off) = curves(&[line.clone(), arc.clone()], 0.01).unwrap();
        assert_eq!((made.len(), off), (3, 0.0));
        for (k, wire) in made[1..].iter().enumerate() {
            for i in 0..=4 {
                let t = i as f64 / 4.0;
                let want = whole(-0.75 * FRAC_PI_2 * 2.0 * (k as f64 + t));
                assert!(far(at(wire, t), want) < 1e-9, "{k} {t}");
            }
        }
        let (made, _) = curves(std::slice::from_ref(&spline), 0.01).unwrap();
        assert_eq!(made.len(), 2);
        assert!(far(at(&made[0], 0.5), cubic.spline_point(1.5).unwrap()) < 1e-9);
        assert!(far(at(&made[1], 0.5), cubic.spline_point(0.75).unwrap()) < 1e-9);
        assert!(curves(&[line, spline], 0.01).unwrap_err().contains("one chain"));
    }
}
