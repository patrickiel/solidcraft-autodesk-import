//! Edges whose vertices lie off their curve (docs/inventor/MAPPING.md "Vertices off their curve").
//!
//! A stored solid may hold a vertex a little off the curve of its edge. STEP cannot say so, and
//! SolidCraft may call a body with such an edge in need of repair. The writer mends the two cases
//! in which the file itself says which of the two is the exact one:
//!
//! - the curve is an approximation with a stated tolerance and the vertex lies within it: the
//!   curve is written cut to the edge, with the piece next to the vertex moved there, unless
//!   that takes it further from one of its faces;
//! - the edge is a closed curve and its vertex, which nothing else uses, is only the place where
//!   it begins: the vertex is written on the curve.
//!
//! Every other edge is written as stored: a record that allows a gap between a vertex and a
//! curve says that they do not meet, not which of them is off.

use crate::brep::{Curve, Loop, Solid, Surface};
use crate::geom::{add, cross, dot, mul, sub, V3};
use crate::winding::{spline_between, Spline};
use std::borrow::Cow;
use std::collections::HashMap;

/// How far (mm) a vertex may lie from its curve in what is written: the uncertainty of a file
/// whose edges lie on their faces ([`crate::step::UNCERTAINTY`]).
const ON_CURVE: f64 = crate::step::UNCERTAINTY;
/// The move of a curve's end fades out over a piece at least this many times as long as the
/// move, where the edge has one: its direction there turns by no more than a hundredth.
const FADE: f64 = 100.0;
/// At how many places of an edge its distance from its faces is taken.
const PLACES: usize = 33;

/// What is written elsewhere than stored for an edge and its vertices to meet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moves {
    /// The two ends of the curve.
    Curve,
    /// The vertex.
    Vertex,
}

/// An edge with a vertex further than [`ON_CURVE`] from its curve, both of them no further
/// than the file allows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loose {
    /// Index into [`Solid::edges`].
    pub edge: usize,
    /// The parameters of its curve nearest to its start and its end.
    pub span: (f64, f64),
    /// The larger distance (mm) of the two vertices from there.
    pub off: f64,
    pub moves: Moves,
}

fn length(v: V3) -> f64 {
    dot(v, v).sqrt()
}

/// The place of a curve at the parameter `t`; that of a closed spline goes round.
struct Along<'a> {
    curve: &'a Curve,
    spline: Option<Spline>,
}

impl<'a> Along<'a> {
    fn of(curve: &'a Curve) -> Option<Self> {
        let spline = match curve {
            Curve::Spline { .. } => Some(Spline::of(curve)?),
            _ => None,
        };
        Some(Along { curve, spline })
    }

    fn at(&self, t: f64) -> V3 {
        match (self.curve, &self.spline) {
            (Curve::Line { origin, direction }, _) => add(*origin, mul(*direction, t)),
            (
                Curve::Ellipse {
                    centre,
                    normal,
                    major,
                    radius,
                    ratio,
                },
                _,
            ) => add(
                *centre,
                add(
                    mul(*major, radius * t.cos()),
                    mul(cross(*normal, *major), radius * ratio * t.sin()),
                ),
            ),
            (Curve::Spline { knots, closed, .. }, Some(spline)) => {
                let (first, last) = (knots[0], knots[knots.len() - 1]);
                spline.at(if *closed && !(first..=last).contains(&t) {
                    first + (t - first).rem_euclid(last - first)
                } else {
                    t.clamp(first, last)
                })
            }
            _ => [f64::NAN; 3],
        }
    }

    /// The parameter near `t` of the point nearest to `p`, and how far that is.
    fn nearest(&self, t: f64, p: V3) -> (f64, f64) {
        let far = |t: f64| length(sub(p, self.at(t)));
        let step = match self.curve {
            Curve::Line { origin, direction } => {
                let t = dot(sub(p, *origin), *direction);
                return (t, far(t));
            }
            Curve::Ellipse { .. } => 1e-5,
            Curve::Spline { knots, .. } => 1e-6 * (knots[knots.len() - 1] - knots[0]),
        };
        let within = |t: f64| match self.curve {
            Curve::Spline {
                knots,
                closed: false,
                ..
            } => t.clamp(knots[0], knots[knots.len() - 1]),
            _ => t,
        };
        let mut best = (within(t), far(within(t)));
        for _ in 0..12 {
            let (a, b) = (within(best.0 - step), within(best.0 + step));
            let slope = mul(sub(self.at(b), self.at(a)), 1.0 / (b - a));
            let to = within(best.0 + dot(sub(p, self.at(best.0)), slope) / dot(slope, slope));
            let off = far(to);
            if !(off < best.1) {
                break;
            }
            best = (to, off);
        }
        best
    }
}

/// The edge number `edge` from `ends[0]` to `ends[1]` on `curve`, which it states to run over
/// `span`, when a vertex of it is off the curve and both are within `allowed` of it.
pub(crate) fn loose(
    edge: usize,
    curve: &Curve,
    span: (f64, f64),
    ends: [V3; 2],
    allowed: [f64; 2],
) -> Option<Loose> {
    let along = Along::of(curve)?;
    // most vertices lie where their edge says; the search is for the others only
    let there = |t: f64, p: V3| length(sub(along.at(t), p)) <= ON_CURVE;
    if there(span.0, ends[0]) && there(span.1, ends[1]) {
        return None;
    }
    let (a, b) = (
        along.nearest(span.0, ends[0]),
        along.nearest(span.1, ends[1]),
    );
    let off = a.1.max(b.1);
    let moves = match curve {
        Curve::Spline { tolerance, .. } if off <= *tolerance => Moves::Curve,
        _ => Moves::Vertex,
    };
    (off > ON_CURVE && a.1 <= allowed[0] && b.1 <= allowed[1]).then_some(Loose {
        edge,
        span: (a.0, b.0),
        off,
        moves,
    })
}

/// Keeps of [`Solid::loose`] what is mended, once all edges and faces of the solid are known.
pub(crate) fn settle(solid: &mut Solid) {
    if solid.loose.is_empty() {
        return;
    }
    let mut used = vec![0usize; solid.points.len()];
    for e in &solid.edges {
        used[e.start] += 1;
        used[e.end] += usize::from(e.end != e.start);
    }
    for l in solid.faces.iter().flat_map(|f| &f.loops) {
        if let Loop::Vertex(v) = l {
            used[*v] += 1;
        }
    }
    let mut found = std::mem::take(&mut solid.loose);
    let faces = faces_at(solid, &found);
    found.retain_mut(|l| {
        let e = &solid.edges[l.edge];
        if e.start == e.end && used[e.start] == 1 {
            l.moves = Moves::Vertex;
            return true;
        }
        l.moves == Moves::Curve && moved(solid, l, &faces[&l.edge]).is_some()
    });
    solid.loose = found;
}

/// The surfaces of the faces at each edge of `loose`.
fn faces_at<'a>(solid: &'a Solid, loose: &[Loose]) -> HashMap<usize, Vec<&'a Surface>> {
    let mut at: HashMap<usize, Vec<&Surface>> =
        loose.iter().map(|l| (l.edge, Vec::new())).collect();
    for face in &solid.faces {
        for l in &face.loops {
            let Loop::Edges(uses) = l else { continue };
            for (edge, _) in uses {
                if let Some(faces) = at.get_mut(edge) {
                    faces.push(&solid.surfaces[face.surface]);
                }
            }
        }
    }
    at
}

/// The curve of the edge `loose` with its ends on the vertices, unless that takes it further
/// from one of its `faces`.
fn moved(solid: &Solid, loose: &Loose, faces: &[&Surface]) -> Option<Curve> {
    let edge = &solid.edges[loose.edge];
    let (mut span, mut ends) = (loose.span, [edge.start, edge.end]);
    if !edge.forward {
        (span, ends) = ((span.1, span.0), [ends[1], ends[0]]);
    }
    let old = spline_between(&solid.curves[edge.curve], span.0, span.1)?;
    let new = onto(&old, ends.map(|v| solid.points[v]), edge.start == edge.end)?;
    as_near(&new, &old, faces).then_some(new)
}

/// The spline `cut` with its two ends on `ends`, the piece next to each moved in proportion, so
/// that no point moves by more than an end does.
fn onto(cut: &Curve, ends: [V3; 2], whole: bool) -> Option<Curve> {
    let line = Spline::of(cut)?;
    let mut cut = cut.clone();
    let Curve::Spline {
        degree,
        knots,
        multiplicities,
        points,
        closed,
        ..
    } = &mut cut
    else {
        return None;
    };
    let full: Vec<f64> = knots
        .iter()
        .zip(&*multiplicities)
        .flat_map(|(k, m)| std::iter::repeat_n(*k, *m))
        .collect();
    let (degree, n) = (*degree, points.len());
    if n < 2 || degree == 0 || full.len() != n + degree + 1 {
        return None;
    }
    let (first, last) = (full[degree], full[n]);
    let (a, b) = (sub(ends[0], points[0]), sub(ends[1], points[n - 1]));
    // the knots where the two moves have faded out
    let faded = |k: f64, end: f64, by: V3| {
        k != end && length(sub(line.at(k), line.at(end))) >= FADE * length(by)
    };
    let mut inner = knots.iter().copied();
    let after = inner.find(|k| faded(*k, first, a)).unwrap_or(last);
    let mut inner = knots.iter().rev().copied();
    let before = inner.find(|k| faded(*k, last, b)).unwrap_or(first);
    for (i, p) in points.iter_mut().enumerate() {
        let g = full[i + 1..=i + degree].iter().sum::<f64>() / degree as f64;
        let near = |end: f64, faded: f64| (1.0 - (g - end) / (faded - end)).max(0.0);
        *p = add(
            *p,
            add(mul(a, near(first, after)), mul(b, near(last, before))),
        );
    }
    (points[0], points[n - 1]) = (ends[0], ends[1]);
    *closed |= whole;
    points
        .iter()
        .flatten()
        .all(|x| x.is_finite())
        .then_some(cut)
}

/// Whether the spline `new` lies on the whole as near to each of `faces` as `old`, the same edge
/// as stored: the mean of the distances at [`PLACES`] places, on the surfaces given by numbers.
fn as_near(new: &Curve, old: &Curve, faces: &[&Surface]) -> bool {
    let places = |curve: &Curve| {
        let Curve::Spline { knots, .. } = curve else {
            return None;
        };
        let (line, first, last) = (Spline::of(curve)?, *knots.first()?, *knots.last()?);
        let at = |i: usize| line.at(first + (last - first) * i as f64 / (PLACES - 1) as f64);
        Some((0..PLACES).map(at).collect::<Vec<V3>>())
    };
    let (Some(new), Some(old)) = (places(new), places(old)) else {
        return false;
    };
    let off = |places: &[V3], face: &Surface| {
        places.iter().filter_map(|p| face.distance(*p)).sum::<f64>() / PLACES as f64
    };
    faces
        .iter()
        .all(|f| off(&new, f) <= off(&old, f).max(ON_CURVE))
}

/// `solid` with the edges of [`Solid::loose`] and their vertices meeting, or as it is where it
/// has none.
pub fn on_vertices(solid: &Solid) -> Cow<'_, Solid> {
    if solid.loose.is_empty() {
        return Cow::Borrowed(solid);
    }
    let faces = faces_at(solid, &solid.loose);
    let mut out = solid.clone();
    for loose in &solid.loose {
        let edge = &solid.edges[loose.edge];
        let curve = &solid.curves[edge.curve];
        match loose.moves {
            Moves::Vertex => {
                if let Some(along) = Along::of(curve) {
                    out.points[edge.start] = along.at(loose.span.0);
                }
            }
            Moves::Curve => {
                if let Some(new) = moved(solid, loose, &faces[&loose.edge]) {
                    out.curves.push(new);
                    out.edges[loose.edge].curve = out.curves.len() - 1;
                }
            }
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::{Edge, Face};
    use std::f64::consts::TAU;

    const CIRCLE: Curve = Curve::Ellipse {
        centre: [0.0, 0.0, 5.0],
        normal: [0.0, 0.0, 1.0],
        major: [1.0, 0.0, 0.0],
        radius: 10.0,
        ratio: 1.0,
    };

    /// y = x² over 0..4 as a quadratic spline, by hand: its control points are (0, 0),
    /// (2, 0), (4, 16).
    fn parabola(tolerance: f64) -> Curve {
        Curve::Spline {
            degree: 2,
            knots: vec![0.0, 4.0],
            multiplicities: vec![3, 3],
            points: vec![[0.0; 3], [2.0, 0.0, 0.0], [4.0, 16.0, 0.0]],
            weights: None,
            closed: false,
            tolerance,
        }
    }

    fn solid(curve: Curve, points: Vec<V3>, forward: bool, span: (f64, f64)) -> Solid {
        let end = points.len() - 1;
        let ends = [points[0], points[end]];
        let loose = loose(0, &curve, span, ends, [1e-3; 2]);
        let mut solid = Solid {
            points,
            curves: vec![curve],
            edges: vec![Edge {
                start: 0,
                end,
                curve: 0,
                forward,
            }],
            loose: loose.into_iter().collect(),
            ..Solid::default()
        };
        settle(&mut solid);
        solid
    }

    fn at(solid: &Solid, t: f64) -> V3 {
        let curve = &solid.curves[solid.edges[0].curve];
        Along::of(curve).unwrap().at(t)
    }

    fn close(a: V3, b: V3, within: f64) -> bool {
        length(sub(a, b)) <= within
    }

    #[test]
    fn a_vertex_on_its_curve_or_further_off_than_allowed_leaves_the_edge() {
        let on = [[1.0, 1.0, 0.0], [3.0, 9.0, 0.000009]];
        assert_eq!(loose(0, &parabola(0.0), (1.0, 3.0), on, [1.0; 2]), None);
        let off = [[1.0, 1.0, 0.0], [3.0, 9.0, 0.0005]];
        let allowed = |a| loose(0, &parabola(0.0), (1.0, 3.0), off, [0.0, a]);
        assert_eq!(allowed(0.0004), None);
        assert!((allowed(0.0006).unwrap().off - 0.0005).abs() < 1e-9);
        // off along the curve only: the edge ends elsewhere on it, nothing to move
        let along = [[1.0, 1.0, 0.0], [3.001, 9.006001, 0.0]];
        assert_eq!(loose(0, &parabola(0.0), (1.0, 3.0), along, [1.0; 2]), None);
        let none = solid(parabola(0.0), on.to_vec(), true, (1.0, 3.0));
        assert!(matches!(on_vertices(&none), Cow::Borrowed(_)));
    }

    #[test]
    fn a_gap_only_a_record_allows_is_written_as_stored() {
        // the records allow 0.001 mm in both, the approximation 0.0005 mm in the second only
        let ends = vec![[1.0, 1.0, 0.0004], [3.0, 9.0, 0.0]];
        for (tolerance, moved) in [(0.0, 0.0), (0.0005, 0.0004)] {
            let stored = solid(parabola(tolerance), ends.clone(), true, (1.0, 3.0));
            assert!((stored.ends_moved() - moved).abs() < 1e-9);
        }
        let line = Curve::Line {
            origin: [0.0; 3],
            direction: [1.0, 0.0, 0.0],
        };
        let ends = vec![[2.0, 0.0003, 0.0], [6.0, 0.0, 0.0]];
        assert_eq!(solid(line, ends, true, (2.0, 6.0)).loose, []);
    }

    #[test]
    fn a_spline_is_cut_to_its_edge_and_ends_on_the_vertices() {
        for forward in [true, false] {
            let mut ends = vec![[1.0, 1.0, 0.0004], [3.0, 9.0, -0.0002]];
            let mut span = (1.0, 3.0);
            if !forward {
                ends.reverse();
                span = (3.0, 1.0);
            }
            let stored = solid(parabola(0.001), ends, forward, span);
            assert!((stored.ends_moved() - 0.0004).abs() < 1e-9);
            let out = on_vertices(&stored);
            assert!(close(at(&out, 1.0), [1.0, 1.0, 0.0004], 1e-12));
            assert!(close(at(&out, 3.0), [3.0, 9.0, -0.0002], 1e-12));
            // one piece only: half way both by half, (0.0004 - 0.0002) / 2
            assert!(close(at(&out, 2.0), [2.0, 4.0, 0.0001], 1e-9));
        }
    }

    #[test]
    fn only_the_piece_next_to_the_vertex_moves() {
        // a straight line of ten pieces of 1 mm, its end 0.0004 mm off
        let straight = Curve::Spline {
            degree: 1,
            knots: (0..=10).map(f64::from).collect(),
            multiplicities: [vec![2], vec![1; 9], vec![2]].concat(),
            points: (0..=10).map(|x| [f64::from(x), 0.0, 0.0]).collect(),
            weights: None,
            closed: false,
            tolerance: 0.001,
        };
        let ends = vec![[0.0; 3], [10.0, 0.0004, 0.0]];
        let out = on_vertices(&solid(straight, ends, true, (0.0, 10.0))).into_owned();
        assert!(close(at(&out, 10.0), [10.0, 0.0004, 0.0], 1e-12));
        assert!(close(at(&out, 9.5), [9.5, 0.0002, 0.0], 1e-12));
        assert!(close(at(&out, 9.0), [9.0, 0.0, 0.0], 1e-12));
        assert!(close(at(&out, 3.0), [3.0, 0.0, 0.0], 1e-12));
    }

    #[test]
    fn a_curve_is_not_taken_further_from_its_faces() {
        // the parabola lies in z = 0, the vertices 0.0004 mm above: the face's plane decides
        let ends = vec![[1.0, 1.0, 0.0004], [3.0, 9.0, 0.0004]];
        for (z, moved) in [(0.0, 0.0), (0.0004, 0.0004)] {
            let mut stored = solid(parabola(0.001), ends.clone(), true, (1.0, 3.0));
            assert_eq!(stored.loose.len(), 1);
            stored.surfaces.push(Surface::Plane {
                origin: [0.0, 0.0, z],
                normal: [0.0, 0.0, 1.0],
                u: [1.0, 0.0, 0.0],
            });
            stored.faces.push(Face {
                surface: 0,
                forward: true,
                loops: vec![Loop::Edges(vec![(0, true)])],
                blends: Vec::new(),
                made: Vec::new(),
                matched: Vec::new(),
            });
            settle(&mut stored);
            assert!((stored.ends_moved() - moved).abs() < 1e-9);
        }
    }

    #[test]
    fn the_vertex_of_a_whole_circle_is_put_on_it_unless_another_edge_ends_there() {
        let stored = solid(CIRCLE, vec![[10.0, 0.0, 5.0005]], true, (0.0, TAU));
        assert!((stored.ends_moved() - 0.0005).abs() < 1e-9);
        let out = on_vertices(&stored);
        assert_eq!(out.curves[out.edges[0].curve], CIRCLE);
        assert!(close(out.points[0], [10.0, 0.0, 5.0], 1e-9));
        let mut shared = stored.clone();
        shared.points.push([10.0, 0.0, 9.0]);
        shared.curves.push(Curve::Line {
            origin: [10.0, 0.0, 0.0],
            direction: [0.0, 0.0, 1.0],
        });
        shared.edges.push(Edge {
            start: 0,
            end: 1,
            curve: 1,
            forward: true,
        });
        settle(&mut shared);
        assert_eq!(shared.loose, []);
    }
}
