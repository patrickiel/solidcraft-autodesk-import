//! Where the plates of a folded sheet come to lie when it is unfolded, for a cut made across its
//! bends (FORMAT.md "Extrude", MAPPING.md "Cut across the bends").
use std::collections::{HashMap, VecDeque};
use std::f64::consts::TAU;

use crate::brep::{Curve, Loop, Solid, Surface};
use crate::geom::{self, add, cross, dot, mul, sub, unit, Frame, V2, V3};
use crate::model::{Item, Place, Sketch, SketchPlane};
use crate::placing::{self, Turn};

/// How far (mm) from a plane or line a point still lies on it.
const NEAR: f64 = 1e-4;
/// How far the cosine of two equal directions may be from 1.
const ALONG: f64 = 1e-8;
/// SolidCraft's K factor, where the rule of a sheet names none.
pub const K_FACTOR: f64 = 0.44;

/// A motion: turned, then moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    turn: Turn,
    shift: V3,
}

impl Motion {
    const NONE: Motion = Motion {
        turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        shift: [0.0; 3],
    };

    fn point(&self, p: V3) -> V3 {
        placing::place(&self.turn, self.shift, p)
    }

    fn direction(&self, d: V3) -> V3 {
        placing::place(&self.turn, [0.0; 3], d)
    }

    /// `first`, then this one.
    fn after(&self, first: &Motion) -> Motion {
        let columns = [0, 1, 2].map(|j| {
            let mut e = [0.0; 3];
            e[j] = 1.0;
            self.direction(first.direction(e))
        });
        Motion {
            turn: [0, 1, 2].map(|i| [0, 1, 2].map(|j| columns[j][i])),
            shift: self.point(first.shift),
        }
    }
}

/// A flat side of a plate of the sheet.
struct Side {
    face: usize,
    at: V3,
    /// the way out of the sheet
    out: V3,
}

/// The plates SolidCraft can hold still, and how thick the sheet is (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    planes: Vec<(V3, V3)>,
    pub thick: f64,
}

/// How a sheet is unfolded for a cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfolding {
    /// A point on the plate that stays where it is.
    pub fixed: V3,
    /// How the plate the cut is drawn on moves; none when that is the one that stays.
    pub motion: Option<Motion>,
    /// The way into the sheet from the plane of the sketch, in the folded sheet.
    pub into: V3,
    /// The way out of the sheet at `fixed`.
    pub out: V3,
    /// mm
    pub thick: f64,
}

impl Unfolding {
    /// Whether a direction is the same on the plate that moves.
    pub fn keeps(&self, d: V3) -> bool {
        self.motion
            .as_ref()
            .is_none_or(|m| geom::near(m.direction(d), d, 1e-8))
    }

    /// The plane of the plate that stays, with `fixed` its origin.
    fn plane(&self) -> Option<Frame> {
        let other = if self.out[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let x = unit(cross(self.out, other))?;
        Some(Frame {
            origin: self.fixed,
            x,
            y: cross(self.out, x),
            normal: self.out,
        })
    }

    /// The plane of the plate that stays, mirrored at the plane through `origin`.
    pub fn mirrored(&self, origin: V3, normal: V3) -> Frame {
        let over = |d: V3| sub(d, mul(normal, 2.0 * dot(d, normal)));
        let f = self.plane().unwrap_or(Frame {
            origin: self.fixed,
            x: self.out,
            y: self.out,
            normal: self.out,
        });
        Frame {
            origin: add(origin, over(sub(f.origin, origin))),
            x: over(f.x),
            y: over(f.y),
            normal: over(f.normal),
        }
    }
}

/// The mirror plane (a point and the normal) of the flat sheet that does there what mirroring
/// does in the folded one: `beyond` is the mirrored plane of the plate that stays, `other` how
/// the sheet is unfolded for a sketch in it.
pub fn flat_mirror(one: &Unfolding, beyond: &Frame, other: &Unfolding) -> Option<(V3, V3)> {
    let here = one.plane()?;
    let flat = |p: V3| other.motion.as_ref().map_or(p, |m| m.point(p));
    let pairs = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]
        .map(|[x, y]| (here.world(x, y, 0.0), flat(beyond.world(x, y, 0.0))));
    let far = |&(p, q): &(V3, V3)| dot(sub(q, p), sub(q, p));
    let &(p, q) = pairs.iter().max_by(|a, b| far(a).total_cmp(&far(b)))?;
    let normal = unit(sub(q, p))?;
    let middle = mul(add(p, q), 0.5);
    let mirrors = |&(p, q): &(V3, V3)| {
        let over = sub(p, mul(normal, 2.0 * dot(sub(p, middle), normal)));
        geom::near(over, q, 1e-6)
    };
    (dot(normal, one.out).abs() < 1e-8 && pairs.iter().all(mirrors)).then_some((middle, normal))
}

fn sides(solid: &Solid) -> Vec<Side> {
    let flat = |(face, f): (usize, &crate::brep::Face)| match solid.surfaces[f.surface] {
        Surface::Plane { origin, normal, .. } => Some(Side {
            face,
            at: origin,
            out: if f.forward { normal } else { mul(normal, -1.0) },
        }),
        _ => None,
    };
    solid.faces.iter().enumerate().filter_map(flat).collect()
}

/// The corners of a loop, with points on the way along its curved edges.
fn corners(solid: &Solid, ring: &Loop) -> Vec<V3> {
    let Loop::Edges(edges) = ring else {
        return Vec::new();
    };
    let mut all = Vec::new();
    for &(e, forward) in edges {
        let edge = &solid.edges[e];
        all.push(solid.points[if forward { edge.start } else { edge.end }]);
        if !matches!(solid.curves[edge.curve], Curve::Line { .. }) {
            let mut inner = solid.inner[e];
            if !forward {
                inner.reverse();
            }
            all.extend(inner);
        }
    }
    all
}

fn area(ring: &[V3]) -> f64 {
    let Some(&first) = ring.first() else {
        return 0.0;
    };
    let sum = ring.windows(2).fold([0.0; 3], |sum, w| {
        add(sum, cross(sub(w[0], first), sub(w[1], first)))
    });
    dot(sum, sum).sqrt() / 2.0
}

fn area_of(solid: &Solid, side: &Side) -> f64 {
    let rings = &solid.faces[side.face].loops;
    let areas = rings.iter().map(|l| area(&corners(solid, l)));
    areas.fold(0.0, f64::max)
}

/// The other side of the plate: how far it is.
fn depth(side: &Side, all: &[Side]) -> Option<f64> {
    all.iter()
        .filter(|o| dot(o.out, side.out) < -1.0 + ALONG)
        .map(|o| dot(sub(side.at, o.at), side.out))
        .filter(|&d| d > NEAR)
        .min_by(f64::total_cmp)
}

/// The plates of the sheet as `solid` has them when SolidCraft makes it a sheet.
pub fn held(solid: &Solid) -> Option<Held> {
    let all = sides(solid);
    let largest = all
        .iter()
        .max_by(|a, b| area_of(solid, a).total_cmp(&area_of(solid, b)))?;
    let thick = depth(largest, &all)?;
    let planes = all
        .iter()
        .filter(|s| depth(s, &all).is_some_and(|d| (d - thick).abs() < NEAR))
        .map(|s| (s.at, s.out))
        .collect();
    Some(Held { planes, thick })
}

/// The plane of a sheet that is flat all over: every flat side of its thickness lies along the
/// largest one. None when a bend is left in it.
pub fn flat_plane(solid: &Solid) -> Option<Frame> {
    let all = sides(solid);
    let largest = all
        .iter()
        .max_by(|a, b| area_of(solid, a).total_cmp(&area_of(solid, b)))?;
    let thick = depth(largest, &all)?;
    let along = |s: &Side| {
        let level = dot(sub(s.at, largest.at), largest.out);
        dot(s.out, largest.out).abs() > 1.0 - ALONG
            && (level.abs() < NEAR || (level + thick).abs() < NEAR)
    };
    let edge = |s: &Side| dot(s.out, largest.out).abs() < ALONG;
    if !all.iter().all(|s| along(s) || edge(s)) {
        return None;
    }
    let x = unit(cross(
        largest.out,
        if largest.out[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        },
    ))?;
    Some(Frame {
        origin: largest.at,
        x,
        y: cross(largest.out, x),
        normal: largest.out,
    })
}

/// A point well inside the largest flat side of a sheet and the way out of it there.
pub fn largest_side(solid: &Solid) -> Option<(V3, V3)> {
    let all = sides(solid);
    let largest = all
        .iter()
        .max_by(|a, b| area_of(solid, a).total_cmp(&area_of(solid, b)))?;
    Some((inside(solid, largest)?, largest.out))
}

/// The way out of the front of a sheet at the plate with an edge whose middle is `at`, on
/// either side of the plate. `front`: a point on the front of one plate and the way out there.
pub fn front_at(solid: &Solid, front: (V3, V3), thick: f64, at: V3) -> Option<V3> {
    let all = sides(solid);
    let mut seen: Vec<bool> = all
        .iter()
        .map(|s| dot(s.out, front.1) > 1.0 - ALONG && dot(sub(front.0, s.at), s.out).abs() < NEAR)
        .collect();
    let mut waiting: VecDeque<usize> = (0..all.len()).filter(|&i| seen[i]).collect();
    while let Some(i) = waiting.pop_front() {
        let side = &all[i];
        let holds = solid.faces[side.face].loops.iter().any(|l| match l {
            Loop::Edges(edges) => edges.iter().any(|&(e, _)| {
                let edge = &solid.edges[e];
                let middle = mul(add(solid.points[edge.start], solid.points[edge.end]), 0.5);
                geom::near(middle, at, NEAR)
                    || geom::near(sub(middle, mul(side.out, thick)), at, NEAR)
            }),
            Loop::Vertex(_) => false,
        });
        if holds {
            return Some(side.out);
        }
        for (to, _) in next(solid, &all, side, thick, K_FACTOR) {
            if !seen[to] {
                seen[to] = true;
                waiting.push_back(to);
            }
        }
    }
    None
}

/// How far the flat plate beyond a bend by `angle` lies from the one before it. `radius` is the
/// bend's inner one.
fn allowance(angle: f64, radius: f64, thick: f64, k_factor: f64) -> f64 {
    angle * (radius + k_factor * thick)
}

/// The plates next to the plate `from` across one bend, each with the motion that brings it into
/// the plane of `from`.
fn next(
    solid: &Solid,
    all: &[Side],
    from: &Side,
    thick: f64,
    k_factor: f64,
) -> Vec<(usize, Motion)> {
    let on = |face: usize| {
        let rings = solid.faces[face].loops.iter();
        rings.flat_map(|l| match l {
            Loop::Edges(edges) => edges.iter().map(|&(e, _)| e).collect(),
            Loop::Vertex(_) => Vec::new(),
        })
    };
    let mut found = Vec::new();
    for (bend, f) in solid.faces.iter().enumerate() {
        let Surface::Cone {
            centre,
            axis,
            radius,
            ratio,
            sine,
            ..
        } = solid.surfaces[f.surface]
        else {
            continue;
        };
        let Some(axis) = unit(axis).filter(|_| sine.abs() < 1e-9 && (ratio - 1.0).abs() < 1e-9)
        else {
            continue;
        };
        // the way from the axis to a point
        let arm = |p: V3| {
            let d = sub(p, centre);
            sub(d, mul(axis, dot(d, axis)))
        };
        // where the bend meets a plate that runs on from it
        let meets = |side: &Side| {
            let shared: Vec<usize> = on(side.face)
                .filter(|e| on(bend).any(|o| o == *e))
                .collect();
            shared.into_iter().find_map(|e| {
                let edge = &solid.edges[e];
                let (a, b) = (arm(solid.points[edge.start]), arm(solid.points[edge.end]));
                let smooth = dot(a, side.out).abs() > radius * (1.0 - 1e-6);
                let along = matches!(solid.curves[edge.curve], Curve::Line { .. });
                (along && smooth && geom::near(a, b, NEAR)).then_some(a)
            })
        };
        let Some(start) = meets(from) else {
            continue;
        };
        let across = cross(axis, mul(start, 1.0 / radius));
        // the bend goes on to the side its points lie on
        let far = on(bend)
            .flat_map(|e| {
                [
                    solid.points[solid.edges[e].start],
                    solid.points[solid.edges[e].end],
                    solid.inner[e][1],
                ]
            })
            .map(|p| dot(arm(p), across))
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        let side_on = far.signum();
        let onwards = mul(across, side_on);
        for (i, to) in all.iter().enumerate().filter(|(_, s)| s.face != from.face) {
            let Some(end) = meets(to) else {
                continue;
            };
            let mut angle = dot(end, onwards).atan2(dot(end, start) / radius);
            if angle < -1e-6 {
                angle += TAU;
            }
            if angle < 1e-6 {
                continue;
            }
            // the outer side turns away from the axis
            let outer = dot(start, from.out) > 0.0;
            let inner = if outer { radius - thick } else { radius };
            if inner < -NEAR {
                continue;
            }
            let turn = placing::turn(axis, -side_on * angle);
            let on_the_axis = sub(centre, placing::place(&turn, [0.0; 3], centre));
            let off = mul(onwards, allowance(angle, inner.max(0.0), thick, k_factor));
            let shift = add(on_the_axis, off);
            found.push((i, Motion { turn, shift }));
        }
    }
    found
}

/// A point well inside a flat side.
fn inside(solid: &Solid, side: &Side) -> Option<V3> {
    let x = unit(cross(
        side.out,
        if side.out[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        },
    ))?;
    let frame = Frame {
        origin: side.at,
        x,
        y: cross(side.out, x),
        normal: side.out,
    };
    let mut rings: Vec<Vec<V3>> = solid.faces[side.face]
        .loops
        .iter()
        .map(|l| corners(solid, l))
        .collect();
    rings.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let flat = |ring: &Vec<V3>| -> Vec<V2> {
        ring.iter()
            .map(|&p| frame.local(p))
            .map(|p| [p[0], p[1]])
            .collect()
    };
    let (outer, holes) = rings.split_first()?;
    let holes: Vec<Vec<V2>> = holes.iter().map(flat).collect();
    let p = geom::interior_point(&flat(outer), &holes, &|_| true, 0.0)?;
    Some(frame.world(p[0], p[1], 0.0))
}

/// How the sheet `solid` is unfolded for a cut drawn in the plane of `sketch`.
pub fn unfolding(
    solid: &Solid,
    held: &Held,
    k_factor: f64,
    sketch: &Frame,
) -> Result<Unfolding, String> {
    let all = sides(solid);
    let same = |side: &Side, at: V3, out: V3| {
        dot(side.out, out) > 1.0 - ALONG && dot(sub(at, side.at), side.out).abs() < NEAR
    };
    let drawn = |s: &Side| {
        dot(s.out, sketch.normal).abs() > 1.0 - ALONG
            && dot(sub(sketch.origin, s.at), s.out).abs() < NEAR
            && depth(s, &all).is_some_and(|d| (d - held.thick).abs() < NEAR)
    };
    if !all.iter().any(drawn) {
        return Err("its sketch does not lie on a plate of the sheet".into());
    }
    let still = |s: &Side| held.planes.iter().any(|&(at, out)| same(s, at, out));
    // from the plates that can stay, the largest first, outwards over the bends
    let mut ways: Vec<Option<(usize, Motion)>> = vec![None; all.len()];
    let mut roots: Vec<usize> = (0..all.len()).filter(|&i| still(&all[i])).collect();
    roots.sort_by(|&a, &b| area_of(solid, &all[b]).total_cmp(&area_of(solid, &all[a])));
    let mut waiting: VecDeque<usize> = roots.into();
    for &i in &waiting {
        ways[i] = Some((i, Motion::NONE));
    }
    while let Some(i) = waiting.pop_front() {
        let Some((root, motion)) = ways[i] else {
            continue;
        };
        for (to, step) in next(solid, &all, &all[i], held.thick, k_factor) {
            if ways[to].is_none() {
                ways[to] = Some((root, motion.after(&step)));
                waiting.push_back(to);
            }
        }
    }
    let mut on: Vec<(usize, usize, Motion)> = Vec::new();
    for (i, side) in all.iter().enumerate().filter(|(_, s)| drawn(s)) {
        if let Some((root, motion)) = ways[i] {
            on.push((i, root, motion));
            if dot(side.out, all[on[0].0].out) < 0.0 {
                return Err("two plates of the sheet lie on both sides of its sketch".into());
            }
        }
    }
    on.sort_by(|a, b| area_of(solid, &all[b.0]).total_cmp(&area_of(solid, &all[a.0])));
    let &(i, root, motion) = on
        .first()
        .ok_or("the bends from its plate to the one that can be held still were not found")?;
    let apart = |other: &Motion| {
        let p = sketch.origin;
        let moved = |m: &Motion| {
            [p, add(p, mul(sketch.x, 10.0)), add(p, mul(sketch.y, 10.0))].map(|q| m.point(q))
        };
        moved(other)
            .iter()
            .zip(moved(&motion))
            .any(|(a, b)| !geom::near(*a, b, NEAR))
    };
    if on.iter().any(|(_, _, other)| apart(other)) {
        return Err(
            "several plates of the sheet lie in its sketch and unfold to different places".into(),
        );
    }
    let fixed = inside(solid, &all[root]).ok_or("no point of the plate that stays was found")?;
    Ok(Unfolding {
        fixed,
        motion: (motion != Motion::NONE).then_some(motion),
        into: mul(all[i].out, -1.0),
        out: all[root].out,
        thick: held.thick,
    })
}

/// The sketch where the unfolded sheet has its plate. One that takes curves from the body or
/// the origin axes is drawn as fixed curves, since those are elsewhere there.
pub fn moved_sketch(sketch: &Sketch, motion: &Motion, name: String) -> (Sketch, bool) {
    let frame = Frame {
        origin: motion.point(sketch.frame.origin),
        x: motion.direction(sketch.frame.x),
        y: motion.direction(sketch.frame.y),
        normal: motion.direction(sketch.frame.normal),
    };
    let taken = |i: &Item| {
        matches!(
            i,
            Item::Projection { .. } | Item::ProjectedArc { .. } | Item::ProjectedCircle { .. }
        )
    };
    let fixed = sketch.items.iter().any(taken);
    let items = match fixed {
        true => {
            // SolidCraft counts the curves of each kind on its own
            let mut counts: HashMap<String, u32> = HashMap::new();
            let mut number = |id: &str| {
                let kind = id.trim_end_matches(|c: char| c.is_ascii_digit());
                let count = counts.entry(kind.to_string()).or_default();
                *count += 1;
                format!("{kind}{count}")
            };
            let drawn = |i| drawn_fixed(i, &mut number);
            sketch.items.iter().filter_map(drawn).flatten().collect()
        }
        false => sketch.items.clone(),
    };
    let moved = Sketch {
        name,
        plane: SketchPlane::Free,
        frame,
        items,
        wires: Vec::new(),
        shown: Some(false),
    };
    (moved, fixed)
}

/// A curve that can bound a profile, drawn by its positions and fixed.
fn drawn_fixed(item: &Item, number: &mut dyn FnMut(&str) -> String) -> Option<[Item; 2]> {
    let (id, curve) = match item {
        Item::Line {
            id,
            ends,
            construction: false,
            ..
        }
        | Item::Projection {
            id,
            ends,
            construction: false,
            ..
        } => {
            let id = number(id);
            let line = Item::Line {
                id: id.clone(),
                a: Place::At(ends[0]),
                b: Place::At(ends[1]),
                ends: *ends,
                construction: false,
            };
            (id, line)
        }
        Item::Circle {
            id,
            center_at,
            radius,
            construction: false,
            ..
        }
        | Item::ProjectedCircle {
            id,
            center_at,
            radius,
            construction: false,
            ..
        } => {
            let id = number(id);
            let circle = Item::Circle {
                id: id.clone(),
                center: Place::At(*center_at),
                center_at: *center_at,
                radius: *radius,
                construction: false,
            };
            (id, circle)
        }
        Item::Arc {
            id,
            center_at,
            start_at,
            end_at,
            construction: false,
            ..
        }
        | Item::ProjectedArc {
            id,
            center_at,
            start_at,
            end_at,
            construction: false,
            ..
        } => {
            let id = number(id);
            let arc = Item::Arc {
                id: id.clone(),
                center: Place::At(*center_at),
                start: Place::At(*start_at),
                end: Place::At(*end_at),
                center_at: *center_at,
                start_at: *start_at,
                end_at: *end_at,
                clockwise: matches!(
                    item,
                    Item::Arc {
                        clockwise: true,
                        ..
                    }
                ),
                construction: false,
            };
            (id, arc)
        }
        Item::Ellipse {
            id,
            construction: false,
            ..
        } => {
            let id = number(id);
            let mut ellipse = item.clone();
            if let Item::Ellipse { id: called, .. } = &mut ellipse {
                called.clone_from(&id);
            }
            (id, ellipse)
        }
        Item::Spline {
            id,
            degree,
            knots,
            weights,
            points,
            construction: false,
        } => {
            let id = number(id);
            let spline = Item::Spline {
                id: id.clone(),
                degree: *degree,
                knots: knots.clone(),
                weights: weights.clone(),
                points: points.iter().map(|(_, at)| (Place::At(*at), *at)).collect(),
                construction: false,
            };
            (id, spline)
        }
        _ => return None,
    };
    Some([curve, Item::Fix { curve: id }])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame = Frame {
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        normal: [0.0, 0.0, 1.0],
    };

    /// A quarter turn about z that brings the plate at x = 0 beside the one at y = 0.
    fn quarter(off: f64) -> Motion {
        Motion {
            turn: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            shift: [off, 0.0, 0.0],
        }
    }

    fn unfolded(motion: Option<Motion>) -> Unfolding {
        Unfolding {
            fixed: [10.0, 0.0, 4.0],
            motion,
            into: [0.0, 1.0, 0.0],
            out: [0.0, -1.0, 0.0],
            thick: 2.0,
        }
    }

    #[test]
    fn a_mirror_plane_between_two_plates_goes_to_the_middle_of_the_bend() {
        let here = unfolded(None);
        let beyond = here.mirrored([0.0; 3], unit([1.0, -1.0, 0.0]).unwrap());
        assert!(geom::near(beyond.origin, [0.0, 10.0, 4.0], 1e-12));
        assert!(geom::near(beyond.normal, [-1.0, 0.0, 0.0], 1e-12));
        let (at, normal) = flat_mirror(&here, &beyond, &unfolded(Some(quarter(-3.0)))).unwrap();
        assert!((at[0] + 1.5).abs() < 1e-9, "{at:?}");
        assert!((normal[0].abs() - 1.0).abs() < 1e-9, "{normal:?}");
        // a plate that is not unfolded is no mirror image in the flat sheet
        assert_eq!(flat_mirror(&here, &beyond, &unfolded(None)), None);
    }

    #[test]
    fn a_pattern_along_the_bend_keeps_its_direction() {
        let moved = unfolded(Some(quarter(0.0)));
        assert!(moved.keeps([0.0, 0.0, 1.0]) && !moved.keeps([0.0, 1.0, 0.0]));
        assert!(unfolded(None).keeps([0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_sketch_with_projected_curves_is_drawn_again_and_its_curves_counted_anew() {
        let line = |id: &str, y: f64, construction| Item::Line {
            id: id.into(),
            a: Place::At([0.0, y]),
            b: Place::At([5.0, y]),
            ends: [[0.0, y], [5.0, y]],
            construction,
        };
        let circle = Item::ProjectedCircle {
            id: "c1".into(),
            at: [0.0; 3],
            center_at: [1.0, 1.0],
            radius: 2.0,
            construction: false,
            body: None,
        };
        let sketch = Sketch {
            name: "Sketch1".into(),
            plane: SketchPlane::Free,
            frame: FRAME,
            items: vec![line("l1", 0.0, true), line("l2", 1.0, false), circle],
            wires: Vec::new(),
            shown: None,
        };
        let (moved, copied) = moved_sketch(&sketch, &quarter(7.0), "Cut_unfolded".into());
        assert!(copied);
        assert_eq!(
            (moved.frame.origin, moved.frame.x),
            ([7.0, 0.0, 0.0], [0.0, 1.0, 0.0])
        );
        let fixed: Vec<&str> = moved
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Fix { curve } => Some(curve.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!((moved.items.len(), fixed), (4, vec!["l1", "c1"]));
        assert!(matches!(&moved.items[0], Item::Line { id, .. } if id == "l1"));
    }
}
