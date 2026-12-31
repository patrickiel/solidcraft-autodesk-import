//! A closed spline surface given another seam where edges of its face cross the stored one
//! (docs/inventor/MAPPING.md "The seam of a closed spline surface").

use std::borrow::Cow;

use crate::brep::{Curve, Face, Loop, Solid, SplineSurface, Surface};
use crate::geom::{near, V3};
use crate::winding::{edge_points, spline_inside};

/// How far past the seam an edge runs at least to cross it, as a part of the way round: less
/// is an edge that ends on the seam or runs along it.
const ACROSS: f64 = 1e-3;
/// How much of the way round the face must leave free for the seam to go there.
const FREE: f64 = 0.02;
/// How far (mm) the two ends of a closed net may be apart to be joined as one row of points.
const JOINED: f64 = 1e-6;
/// How far (mm) an edge may lie off the surface to say where on it the face is.
const OFF: f64 = 1.0;

/// The solid with the seam of a closed spline surface outside of its face, where the face has
/// an edge that runs across it and does not go round: the same surface from another parameter
/// on. A face that goes round has to cross the seam, wherever that is, and stays as it is.
pub fn reseamed(solid: &Solid) -> Cow<'_, Solid> {
    let mut out = Cow::Borrowed(solid);
    for (f, face) in solid.faces.iter().enumerate() {
        let Surface::Spline(net) = &solid.surfaces[face.surface] else {
            continue;
        };
        let direction = match net.closed {
            [true, false] => 0,
            [false, true] => 1,
            _ => continue,
        };
        let Some(at) = free_of(solid, face, net, direction) else {
            continue;
        };
        let Some(turned) = from(net, direction, at) else {
            continue;
        };
        let out = out.to_mut();
        out.surfaces.push(Surface::Spline(turned));
        out.faces[f].surface = out.surfaces.len() - 1;
    }
    out
}

/// The parameter in the middle of what the loops of the face leave free round the surface.
/// `None` where no edge crosses the seam, a loop goes round or hardly anything is free.
fn free_of(solid: &Solid, face: &Face, net: &SplineSurface, d: usize) -> Option<f64> {
    let (first, last) = (*net.knots[d].first()?, *net.knots[d].last()?);
    let round = last - first;
    let grid = net.grid()?;
    let mut crossed = false;
    // what each loop takes, as parts of the way round from the seam
    let mut taken: Vec<[f64; 2]> = Vec::new();
    for l in &face.loops {
        let Loop::Edges(uses) = l else {
            return None;
        };
        let mut before: Option<f64> = None;
        let mut start = 0.0;
        let [mut lo, mut hi] = [f64::INFINITY, f64::NEG_INFINITY];
        for &(e, along) in uses {
            let mut points = edge_points(solid, e)?;
            if !along {
                points.reverse();
            }
            let [mut least, mut most] = [f64::INFINITY, f64::NEG_INFINITY];
            for p in points {
                let (off, uv) = net.nearest(&grid, p);
                if !(off <= OFF) {
                    return None;
                }
                let t = (uv[d] - first) / round;
                // followed from point to point, the shorter way
                let t = before.map_or(t, |b| t + (b - t).round());
                if before.is_none() {
                    start = t;
                }
                before = Some(t);
                least = least.min(t);
                most = most.max(t);
            }
            let seam = (least + ACROSS).ceil();
            crossed |= seam < most - ACROSS;
            lo = lo.min(least);
            hi = hi.max(most);
        }
        if (before? - start).abs() > 0.5 || hi - lo > 1.0 - FREE {
            return None;
        }
        let turns = lo.floor();
        taken.push([lo - turns, hi - turns]);
    }
    if !crossed {
        return None;
    }
    // the widest gap: from the end of one to the next start, the first again a turn later
    taken.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let again = taken[0][0] + 1.0;
    let mut end = taken.iter().map(|t| t[1] - 1.0).fold(0.0, f64::max);
    let mut gap = [0.0; 2];
    for (from, to) in taken.iter().map(|t| (t[0], t[1])).chain([(again, again)]) {
        if from - end > gap[1] - gap[0] {
            gap = [end, from];
        }
        end = end.max(to);
    }
    let width = gap[1] - gap[0];
    if width < FREE {
        return None;
    }
    let middle = (gap[0] + gap[1]) / 2.0;
    let to_parameter = |t: f64| first + (t - t.floor()) * round;
    // a knot near the middle needs no new one
    let knot = net.knots[d].iter().map(|k| (k - first) / round);
    let off = |t: f64| (t - middle - (t - middle).round()).abs();
    let knot = knot.min_by(|a, b| off(*a).total_cmp(&off(*b)))?;
    Some(to_parameter(if off(knot) < width / 4.0 { knot } else { middle }))
}

/// The surface from `at` once round to `at`: the part from there to the stored end and the
/// part from the stored start to there, joined where the stored seam was.
fn from(net: &SplineSurface, d: usize, at: f64) -> Option<SplineSurface> {
    let (first, last) = (*net.knots[d].first()?, *net.knots[d].last()?);
    if !(first < at && at < last) {
        return None;
    }
    let count = net.count;
    let index = |along: usize, row: usize| match d {
        0 => along * count[1] + row,
        _ => row * count[1] + along,
    };
    let mut rows: Vec<(Vec<V3>, Option<Vec<f64>>)> = Vec::new();
    let mut shape = None;
    for row in 0..count[1 - d] {
        let line: Vec<usize> = (0..count[d]).map(|i| index(i, row)).collect();
        let curve = Curve::Spline {
            degree: net.degree[d],
            knots: net.knots[d].clone(),
            multiplicities: net.multiplicities[d].clone(),
            points: line.iter().map(|&i| net.points[i]).collect(),
            weights: net
                .weights
                .as_ref()
                .map(|w| line.iter().map(|&i| w[i]).collect()),
            closed: true,
            tolerance: net.tolerance,
        };
        let parts = [
            spline_inside(&curve, at, last)?,
            spline_inside(&curve, first, at)?,
        ];
        let [Curve::Spline {
            knots: k1,
            multiplicities: m1,
            mut points,
            weights: w1,
            ..
        }, Curve::Spline {
            knots: k2,
            multiplicities: m2,
            points: p2,
            weights: w2,
            ..
        }] = parts
        else {
            return None;
        };
        if !near(*points.last()?, *p2.first()?, JOINED) {
            return None;
        }
        points.extend_from_slice(&p2[1..]);
        let weights = match (w1, w2) {
            (Some(mut w), Some(v)) => {
                if (w.last()? - v.first()?).abs() > 1e-9 * v.first()?.abs() {
                    return None;
                }
                w.extend_from_slice(&v[1..]);
                Some(w)
            }
            _ => None,
        };
        if shape.is_none() {
            let (mut knots, mut multiplicities) = (k1, m1);
            *multiplicities.last_mut()? = net.degree[d];
            knots.extend(k2[1..].iter().map(|k| k + (last - first)));
            multiplicities.extend_from_slice(&m2[1..]);
            shape = Some((knots, multiplicities));
        }
        rows.push((points, weights));
    }
    let (knots, multiplicities) = shape?;
    let along = rows[0].0.len();
    let mut out = net.clone();
    out.knots[d] = knots;
    out.multiplicities[d] = multiplicities;
    out.count[d] = along;
    // back into the order of the net: the second direction runs first
    let order: Vec<(usize, usize)> = match d {
        0 => (0..along)
            .flat_map(|i| (0..rows.len()).map(move |r| (r, i)))
            .collect(),
        _ => (0..rows.len())
            .flat_map(|r| (0..along).map(move |i| (r, i)))
            .collect(),
    };
    out.points = order.iter().map(|&(r, i)| rows[r].0[i]).collect();
    if net.weights.is_some() {
        out.weights = Some(
            order
                .iter()
                .map(|&(r, i)| rows[r].1.as_ref().map(|w| w[i]))
                .collect::<Option<_>>()?,
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::Edge;
    use crate::geom::{dot, sub};

    /// A tube wall of radius 10 from z = 0 to 10 as a rational net, its seam at angle 0; the
    /// way round is the net's direction `d`.
    fn wall(d: usize) -> SplineSurface {
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let ring = [
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
            [-1.0, 1.0],
            [-1.0, 0.0],
            [-1.0, -1.0],
            [0.0, -1.0],
            [1.0, -1.0],
            [1.0, 0.0],
        ];
        let at = |i: usize, z: f64| {
            let weight = if i % 2 == 1 { half } else { 1.0 };
            ([10.0 * ring[i][0], 10.0 * ring[i][1], z], weight)
        };
        let across = (vec![0.0, 1.0], vec![2, 2], 1, 2);
        let round = (vec![0.0, 1.0, 2.0, 3.0, 4.0], vec![3, 2, 2, 2, 3], 2, 9);
        let (net, [a, b]): (Vec<_>, _) = match d {
            0 => (
                (0..9).flat_map(|i| [at(i, 0.0), at(i, 10.0)]).collect(),
                [round, across],
            ),
            _ => (
                [0.0, 10.0]
                    .iter()
                    .flat_map(|&z| (0..9).map(move |i| at(i, z)))
                    .collect(),
                [across, round],
            ),
        };
        SplineSurface {
            degree: [a.2, b.2],
            knots: [a.0, b.0],
            multiplicities: [a.1, b.1],
            count: [a.3, b.3],
            points: net.iter().map(|q| q.0).collect(),
            weights: Some(net.iter().map(|q| q.1).collect()),
            closed: [d == 0, d == 1],
            forward: true,
            tolerance: 0.0,
            search: [0, 0],
        }
    }

    /// The part of the wall between two angles (degrees) and the heights 2 and 8.
    fn patch(d: usize, from: f64, to: f64) -> Solid {
        let on = |a: f64, z: f64| {
            let a = a.to_radians();
            [10.0 * a.cos(), 10.0 * a.sin(), z]
        };
        let arc = |z: f64| Curve::Ellipse {
            centre: [0.0, 0.0, z],
            normal: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 10.0,
            ratio: 1.0,
        };
        let line = |a: f64| Curve::Line {
            origin: on(a, 0.0),
            direction: [0.0, 0.0, 1.0],
        };
        let edge = |start, end, curve| Edge {
            start,
            end,
            curve,
            forward: true,
        };
        Solid {
            points: vec![on(from, 2.0), on(to, 2.0), on(from, 8.0), on(to, 8.0)],
            curves: vec![arc(2.0), line(to), arc(8.0), line(from)],
            edges: vec![edge(0, 1, 0), edge(1, 3, 1), edge(2, 3, 2), edge(0, 2, 3)],
            surfaces: vec![Surface::Spline(wall(d))],
            faces: vec![Face {
                surface: 0,
                forward: true,
                loops: vec![Loop::Edges(vec![
                    (0, true),
                    (1, true),
                    (2, false),
                    (3, false),
                ])],
                blends: Vec::new(),
                made: Vec::new(),
                matched: Vec::new(),
            }],
            ..Solid::default()
        }
    }

    /// Edges across the seam: the same surface with its seam on the other side.
    #[test]
    fn a_seam_that_edges_cross_goes_to_the_other_side() {
        for d in 0..2 {
            let solid = patch(d, -60.0, 50.0);
            let out = reseamed(&solid);
            let Surface::Spline(net) = &out.surfaces[out.faces[0].surface] else {
                panic!()
            };
            let ends = [net.knots[d][0], net.knots[d][net.knots[d].len() - 1]];
            assert_eq!(ends, [2.0, 6.0], "the knot at 180 degrees");
            let (old, new) = (wall(d), net.grid().unwrap());
            let stored = old.grid().unwrap();
            for i in 0..=40 {
                let t = 2.0 + 0.1 * i as f64;
                let uv = |t: f64| if d == 0 { [t, 0.3] } else { [0.3, t] };
                let was = uv(if t > 4.0 { t - 4.0 } else { t });
                let p = net.point(&new, uv(t)[0], uv(t)[1])[0];
                let q = old.point(&stored, was[0], was[1])[0];
                let off = sub(p, q);
                assert!(dot(off, off).sqrt() < 1e-12, "{t}: {p:?} {q:?}");
            }
            // the solid given is as it was, and nothing crosses the new seam
            assert_eq!(solid.surfaces.len(), 1);
            assert!(matches!(reseamed(&out), Cow::Borrowed(_)));
        }
    }

    /// A face beside the seam, one that ends on it and one with hardly a gap stay as stored.
    #[test]
    fn a_seam_no_edge_crosses_stays() {
        for (from, to) in [(20.0, 130.0), (0.0, 90.0), (-90.0, 0.0), (-178.0, 178.0)] {
            assert!(
                matches!(reseamed(&patch(1, from, to)), Cow::Borrowed(_)),
                "{from} {to}"
            );
        }
    }
}
