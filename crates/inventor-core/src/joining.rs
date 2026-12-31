//! The bend that joins two plates drawn apart, as a profile across it (docs/inventor/FORMAT.md
//! "Sheet metal contour flange", docs/inventor/MAPPING.md "Bend that joins two plates").

use crate::brep::{Curve, Loop, Solid, Surface};
use crate::geom::{add, cross, dot, mul, sub, unit, V2, V3};
use crate::model::{Item, Place};

/// How near two places are the same, mm.
const NEAR: f64 = 1e-4;

/// The end of a plate at a bend.
#[derive(Debug, Clone, PartialEq)]
struct End {
    /// from the bend's axis square to the plate, to the plate's outer side
    out: V3,
    /// the direction of the edge the plate ends with
    axis: V3,
    /// a point of the edge, from the bend's centre
    at: V3,
    /// where the edge runs along the axis, from the bend's centre
    span: [f64; 2],
}

/// The bend and what of the plates has to go for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    pub origin: V3,
    pub x: V3,
    pub y: V3,
    /// the axis of the bend; the profiles are pulled along it
    pub normal: V3,
    pub length: f64,
    /// the outline of the bend with what the plates lack to reach it, and a point inside
    pub bend: (Vec<Item>, V2),
    /// the parts of the plates past the bend's start, each with a point inside
    pub past: Vec<(Vec<Item>, V2)>,
    /// the corner the bend stands in, from its axis to where the outer sides meet; none when
    /// `past` says it all, or they meet too far away
    pub corner: Option<(Vec<Item>, V2)>,
    /// the world box of the corner over the bend's width
    pub corner_box: [V3; 2],
    /// of an S between two parallel plates: from where to where it runs along `y`, and the
    /// outer sides of the two plates along `x`
    pub run: Option<[[f64; 2]; 2]>,
    /// the outer radius
    pub outer: f64,
}

/// A profile across the bend with a point inside, and from where to where it is pulled along it.
pub type Pulled = ((Vec<Item>, V2), [f64; 2]);

impl Joint {
    /// The flat faces square to `way`: whether they look that way, and where they reach along
    /// `x`, `y` and `normal`.
    fn faces(&self, solids: &[Solid], way: V3) -> Vec<(bool, [[f64; 2]; 3])> {
        let mut out = Vec::new();
        for s in solids {
            for f in &s.faces {
                let Surface::Plane { normal, .. } = s.surfaces[f.surface] else {
                    continue;
                };
                let lean = dot(normal, way) * if f.forward { 1.0 } else { -1.0 };
                if lean.abs() < 1.0 - 1e-9 {
                    continue;
                }
                let mut range = [[f64::MAX, f64::MIN]; 3];
                let edges = f.loops.iter().filter_map(|l| match l {
                    Loop::Edges(edges) => Some(edges),
                    _ => None,
                });
                for e in edges.flatten() {
                    for p in [s.edges[e.0].start, s.edges[e.0].end] {
                        let v = sub(s.points[p], self.origin);
                        for (r, way) in range.iter_mut().zip([self.x, self.y, self.normal]) {
                            *r = [r[0].min(dot(v, way)), r[1].max(dot(v, way))];
                        }
                    }
                }
                out.push((lean > 0.0, range));
            }
        }
        out
    }

    /// What goes of the plates and other bends beside this one, as the solid stored after it
    /// shows it.
    pub fn reliefs(&self, before: &[Solid], after: &[Solid]) -> Vec<Pulled> {
        let mut found = self.slots(before, after);
        found.extend(self.strips(before, after));
        found
    }

    /// The slots at the ends of a bend narrower than its plate: the wall each leaves on the
    /// plate, up to the bend.
    fn slots(&self, before: &[Solid], after: &[Solid]) -> Vec<Pulled> {
        let old = self.faces(before, self.normal);
        // from the bend's axis to the nearest place of the wall
        let gap = |r: [f64; 2]| r[0].max(-r[1]).max(0.0);
        let mut found = Vec::new();
        for (up, [x, y, z]) in self.faces(after, self.normal) {
            let wide = if up { -z[0] } else { z[0] - self.length };
            let near = |a: [f64; 2], b: [f64; 2]| a[0] < b[1] - NEAR && b[0] < a[1] - NEAR;
            let was = |o: &(bool, [[f64; 2]; 3])| {
                o.0 == up && (o.1[2][0] - z[0]).abs() < NEAR && near(o.1[0], x) && near(o.1[1], y)
            };
            if wide > NEAR
                && wide < self.outer
                && gap(x).hypot(gap(y)) < self.outer + NEAR
                && !old.iter().any(was)
            {
                let along = if up { [z[0], 0.0] } else { [self.length, z[0]] };
                found.push((rectangle(x, y), along));
            }
        }
        found
    }

    /// What goes of another bend beside an S, over the whole run of it. The solid stored after
    /// the bend shows it by the flat wall left where that other bend starts.
    fn strips(&self, before: &[Solid], after: &[Solid]) -> Vec<Pulled> {
        let Some([run, [low, high]]) = self.run else {
            return Vec::new();
        };
        let near = |a: f64, b: f64| (a - b).abs() < NEAR;
        let old = self.faces(before, self.x);
        let mut found = Vec::new();
        for (up, [x, y, z]) in self.faces(after, self.x) {
            let below = z[1] < NEAR;
            let beside = below || z[0] > self.length - NEAR;
            let was = |(_, [ox, oy, _]): &(bool, [[f64; 2]; 3])| {
                near(ox[0], x[0]) && oy[0] < y[1] - NEAR && oy[1] > y[0] + NEAR
            };
            let to = if up { high } else { low };
            if !near(y[0], run[0])
                || !near(y[1], run[1])
                || !beside
                || near(to, x[0])
                || (to > x[0]) != up
                || old.iter().any(was)
            {
                continue;
            }
            let along = if below { [z[0], 0.0] } else { [self.length, z[1]] };
            found.push((rectangle([x[0], to], run), along));
        }
        found
    }
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> (Vec<Item>, V2) {
    let c = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    (polygon(&c), mul2(add2(c[0], c[2]), 0.5))
}

/// The ends of the plates of the thickness `thick` that run across the plane square to them
/// through `centre`.
fn ends(before: &[Solid], centre: V3, thick: f64) -> Vec<End> {
    let mut found: Vec<End> = Vec::new();
    for s in before {
        let straight: Vec<[V3; 2]> = s
            .edges
            .iter()
            .filter(|e| matches!(s.curves.get(e.curve), Some(Curve::Line { .. })))
            .map(|e| [sub(s.points[e.start], centre), sub(s.points[e.end], centre)])
            .collect();
        for &[a, b] in &straight {
            let Some(axis) = unit(sub(b, a)) else {
                continue;
            };
            let across = |p: V3| sub(p, mul(axis, dot(p, axis)));
            let span = [dot(a, axis), dot(b, axis)];
            if span[0] > -NEAR || span[1] < NEAR {
                continue;
            }
            for &[c, d] in &straight {
                let v = sub(c, a);
                let same = |v: V3| {
                    let l = dot(v, v).sqrt();
                    (l - thick).abs() < NEAR && dot(v, axis).abs() < NEAR
                };
                // the other side's edge can run the other way
                let v = if same(v) && same(sub(d, b)) {
                    v
                } else if same(sub(d, a)) && same(sub(c, b)) {
                    sub(d, a)
                } else {
                    continue;
                };
                let out = mul(v, 1.0 / thick);
                found.push(End {
                    out,
                    axis,
                    at: across(a),
                    span,
                });
            }
        }
    }
    found
}

/// The plates as they are built here, before the bend.
#[derive(Debug, Default)]
pub struct Drawn {
    /// the straight edges of what adds material
    pub edges: Vec<[V3; 2]>,
    /// the flat walls of the cuts, each as its two long edges
    pub walls: Vec<[[V3; 2]; 2]>,
}

/// The direction in which the plate with the end `e` runs into the bend to the end `other`.
fn way(e: &End, other: &End) -> V3 {
    // against the other plate's outer side: the bend turns towards that plate
    unit(sub(other.out, mul(e.out, dot(e.out, other.out)))).unwrap_or(e.out)
}

/// How far the plate with the end `end` runs on past the bend's start as it was drawn (below 0:
/// how far it ends before it), or up to the first cut across it. The file keeps the plates already cut back or drawn out to the bend.
fn drawn_past(drawn: &Drawn, centre: V3, end: &End, way: V3, thick: f64) -> Option<f64> {
    // where an edge as long as the bend runs, and how high over the bend's axis
    let run = |&[p, q]: &[V3; 2]| {
        let (p, q) = (sub(p, centre), sub(q, centre));
        let past = [dot(p, way), dot(q, way)];
        let up = [dot(p, end.out), dot(q, end.out)];
        let along = [dot(p, end.axis), dot(q, end.axis)];
        ((up[0] - up[1]).abs() < NEAR
            && (past[0] - past[1]).abs() < NEAR
            && along[0].min(along[1]) < end.span[0] + NEAR
            && along[0].max(along[1]) > end.span[1] - NEAR)
            .then_some((past[0], up[0]))
    };
    let inner = dot(end.at, end.out);
    let runs: Vec<(f64, f64)> = drawn.edges.iter().filter_map(run).collect();
    let at = |height: f64| {
        let on = move |r: &&(f64, f64)| (r.1 - height).abs() < NEAR;
        runs.iter().filter(on).map(|r| r.0)
    };
    // the plate ends with an edge on each side; the other plate has none on one of the two
    let mut ends: Vec<f64> = at(inner)
        .filter(|a| at(inner + thick).any(|b| (a - b).abs() < NEAR))
        .collect();
    ends.sort_by(f64::total_cmp);
    ends.dedup_by(|a, b| (*a - *b).abs() < NEAR);
    if ends.iter().any(|a| a.abs() < NEAR) {
        return Some(0.0);
    }
    // an odd number of ends beyond the bend's start: the plate is there
    let beyond = ends.partition_point(|&a| a < 0.0);
    if (ends.len() - beyond).is_multiple_of(2) {
        return beyond.checked_sub(1).map(|i| ends[i]);
    }
    let cuts = drawn.walls.iter().filter_map(|[low, high]| {
        let ((a, low), (b, high)) = (run(low)?, run(high)?);
        let through = low.min(high) < inner + NEAR && low.max(high) > inner + thick - NEAR;
        (through && (a - b).abs() < NEAR && a > -NEAR).then_some(a.max(0.0))
    });
    cuts.chain([ends[beyond]]).min_by(f64::total_cmp)
}

/// The joint about `centre`, whose arc has its middle in the direction of `middle`, of the plates
/// the file keeps before the bend (`before`), as they are built here (`drawn`).
pub fn joint(
    before: &[Solid],
    drawn: &Drawn,
    [centre, middle]: [V3; 2],
    radius: f64,
    thick: f64,
) -> Result<Joint, String> {
    let towards = unit(sub(middle, centre)).ok_or("its arc could not be read")?;
    let all = ends(before, centre, thick);
    // a bend of this radius about this centre can start from these
    let ends: Vec<&End> = all
        .iter()
        .filter(|e| (dot(e.at, e.out) - radius).abs() < NEAR)
        .collect();
    let mut best: Option<(f64, End, End, [f64; 2])> = None;
    for (i, a) in ends.iter().enumerate() {
        for &b in &ends[i + 1..] {
            if dot(a.axis, b.axis).abs() < 1.0 - 1e-9 {
                continue;
            }
            let Some(half) = unit(add(a.out, b.out)) else {
                continue;
            };
            let turn = dot(a.out, b.out);
            if dot(half, towards) < 1.0 - 1e-6 || turn > 1.0 - 1e-6 {
                continue;
            }
            // how far each plate runs on past the bend's start
            let past = [dot(a.at, way(a, b)), dot(b.at, way(b, a))];
            let size = past[0].abs() + past[1].abs();
            if best.as_ref().is_none_or(|b| size < b.0 - NEAR) {
                best = Some((size, (*a).clone(), b.clone(), past));
            }
        }
    }
    let Some((_, a, b, past)) = best else {
        if let Some(joint) = offset(drawn, &all, &ends, [centre, towards], radius, thick) {
            return Ok(joint);
        }
        return Err("the ends of the two plates it joins were not found".into());
    };
    let ends_at = [
        drawn_past(drawn, centre, &a, way(&a, &b), thick),
        drawn_past(drawn, centre, &b, way(&b, &a), thick),
    ];
    // of a plate whose drawn end was not found nothing but the corner is known to go
    let corner_only = (0..2).any(|i| ends_at[i].is_none() && past[i] < NEAR);
    let past = [0, 1].map(|i| {
        let by = ends_at[i].unwrap_or(past[i]);
        if corner_only {
            by.min(0.0)
        } else {
            by
        }
    });
    let other = if dot(a.axis, b.axis) > 0.0 {
        b.span
    } else {
        [-b.span[1], -b.span[0]]
    };
    // the bend is as wide as what the plates share; each span holds the arc's own plane
    let shared = common(a.span, other);
    // the profile's plane, with the bend running against the clock from the first plate
    let (a, b, past, span) = if dot(cross(a.out, b.out), a.axis) > 0.0 {
        (a.clone(), b, past, shared)
    } else {
        let axis_way = dot(a.axis, b.axis) > 0.0;
        let shared = if axis_way { shared } else { [-shared[1], -shared[0]] };
        (b, a, [past[1], past[0]], shared)
    };
    let normal = unit(cross(a.out, b.out)).ok_or("its two plates are parallel")?;
    let from = if dot(normal, a.axis) > 0.0 {
        span[0]
    } else {
        -span[1]
    };
    let (x, y) = (a.out, cross(normal, a.out));
    let flat = |v: V3| [dot(v, x), dot(v, y)];
    let along = |p: V2, way: V2, by: f64| [p[0] + way[0] * by, p[1] + way[1] * by];
    let (n1, n2) = (flat(a.out), flat(b.out));
    // out of each plate into the bend
    let ways = [[-n1[1], n1[0]], [n2[1], -n2[0]]];
    let zero = [0.0, 0.0];
    let at = |n: V2, r: f64| along(zero, n, r);
    let outer = radius + thick;

    let mut past_items = Vec::new();
    for (n, way, by) in [(n1, ways[0], past[0]), (n2, ways[1], past[1])] {
        if by > NEAR {
            let c = [
                at(n, radius),
                at(n, outer),
                along(at(n, outer), way, by),
                along(at(n, radius), way, by),
            ];
            past_items.push((polygon(&c), mul2(add2(c[0], c[2]), 0.5)));
        }
    }
    let arc = |name: &str, r: f64| Item::Arc {
        id: name.into(),
        center: Place::At(zero),
        start: Place::At(at(n1, r)),
        end: Place::At(at(n2, r)),
        center_at: zero,
        start_at: at(n1, r),
        end_at: at(n2, r),
        clockwise: false,
        construction: false,
    };
    let mut items = vec![arc("a1", radius), arc("a2", outer)];
    let mut chain = |points: &[V2]| {
        for w in points.windows(2) {
            let id = format!("l{}", items.len() - 1);
            items.push(line(&id, w[0], w[1]));
        }
    };
    for (n, way, by) in [(n1, ways[0], past[0]), (n2, ways[1], past[1])] {
        let (inner, outer) = (at(n, radius), at(n, outer));
        if by < -NEAR {
            chain(&[inner, along(inner, way, by), along(outer, way, by), outer]);
        } else {
            chain(&[inner, outer]);
        }
    }
    let half = flat(towards);
    let origin = add(centre, mul(normal, from));
    let length = span[1] - span[0];
    let tip = outer / dot(towards, a.out);
    let corners = [zero, at(n1, outer), at(half, tip), at(n2, outer)];
    let mut corner_box = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for c in corners {
        for h in [0.0, length] {
            let p = add(add(origin, mul(normal, h)), add(mul(x, c[0]), mul(y, c[1])));
            for i in 0..3 {
                corner_box[0][i] = corner_box[0][i].min(p[i]);
                corner_box[1][i] = corner_box[1][i].max(p[i]);
            }
        }
    }
    let inside = at(half, radius + thick / 2.0);
    Ok(Joint {
        origin,
        x,
        y,
        normal,
        length,
        bend: (items, inside),
        past: past_items,
        corner: (corner_only && tip < 10.0 * outer).then(|| (polygon(&corners), inside)),
        corner_box,
        run: None,
        outer,
    })
}

/// The joint of two parallel plates that lie apart: two bends the opposite way round, with the
/// straight piece between them that touches both. The file gives the centre of one bend and the
/// side of it the other plate is on. None when no such plates are there.
fn offset(
    drawn: &Drawn,
    all: &[End],
    ends: &[&End],
    [centre, towards]: [V3; 2],
    radius: f64,
    thick: f64,
) -> Option<Joint> {
    let reach = 2.0 * radius + thick;
    let mut best: Option<(f64, V3, &End, &End, V3)> = None;
    for &b in ends {
        // out of the plate at the known centre into the bend
        let Some(way) = unit(sub(towards, mul(b.out, dot(b.out, towards)))) else {
            continue;
        };
        if dot(b.at, way).abs() > NEAR || dot(b.axis, way).abs() > 1e-6 {
            continue;
        }
        for a in all {
            if dot(a.out, b.out) > -1.0 + 1e-9 || dot(a.axis, b.axis).abs() < 1.0 - 1e-9 {
                continue;
            }
            let other = sub(a.at, mul(a.out, radius));
            let far = dot(other, way);
            if far > NEAR
                && dot(other, other).sqrt() > reach - NEAR
                && best.as_ref().is_none_or(|b| far < b.0 - NEAR)
            {
                best = Some((far, other, a, b, way));
            }
        }
    }
    let (far, other, a, b, way) = best?;
    let span = if dot(a.axis, b.axis) > 0.0 {
        b.span
    } else {
        [-b.span[1], -b.span[0]]
    };
    let span = common(a.span, span);
    // seen from the other centre: x to its plate's outer side, y out of that plate
    let (x, y) = (a.out, mul(way, -1.0));
    let normal = cross(x, y);
    let from = if dot(normal, a.axis) > 0.0 {
        span[0]
    } else {
        -span[1]
    };
    let d = [-dot(other, x), far];
    // the straight piece runs `radius` from one centre and `radius` + `thick` from the other
    let turn = d[1].atan2(d[0]) - (reach / d[0].hypot(d[1])).min(1.0).acos();
    if turn < 1e-6 {
        return None;
    }
    let n = [turn.cos(), turn.sin()];
    let outer = radius + thick;
    let one = |n: V2, r: f64| mul2(n, r);
    let two = |n: V2, r: f64| add2(d, mul2(n, -r));
    let flat = [1.0, 0.0];
    let mut items = Vec::new();
    for (centre, at) in [([0.0, 0.0], &one as &dyn Fn(V2, f64) -> V2), (d, &two)] {
        for r in [radius, outer] {
            items.push(Item::Arc {
                id: format!("a{}", items.len() + 1),
                center: Place::At(centre),
                start: Place::At(at(flat, r)),
                end: Place::At(at(n, r)),
                center_at: centre,
                start_at: at(flat, r),
                end_at: at(n, r),
                clockwise: false,
                construction: false,
            });
        }
    }
    let mut chain = |points: &[V2]| {
        for w in points.windows(2) {
            let id = format!("l{}", items.len() - 3);
            items.push(line(&id, w[0], w[1]));
        }
    };
    let gap = sub2(two(n, outer), one(n, radius));
    if gap[0].hypot(gap[1]) > NEAR {
        chain(&[one(n, radius), two(n, outer)]);
        chain(&[one(n, outer), two(n, radius)]);
    }
    let mut past = Vec::new();
    let plates = [
        (add(centre, other), a, y, [one(flat, radius), one(flat, outer)], 1.0),
        (centre, b, way, [two(flat, radius), two(flat, outer)], -1.0),
    ];
    for (centre, end, way, [inner, outer], sign) in plates {
        let end = End {
            at: mul(end.out, radius),
            ..end.clone()
        };
        let by = drawn_past(drawn, centre, &end, way, thick).unwrap_or(0.0);
        let on = |p: V2| add2(p, [0.0, sign * by]);
        if by < -NEAR {
            chain(&[inner, on(inner), on(outer), outer]);
        } else {
            chain(&[inner, outer]);
        }
        if by > NEAR {
            let c = [inner, outer, on(outer), on(inner)];
            past.push((polygon(&c), mul2(add2(c[0], c[2]), 0.5)));
        }
    }
    let middle = turn / 2.0;
    Some(Joint {
        origin: add(add(centre, other), mul(normal, from)),
        x,
        y,
        normal,
        length: span[1] - span[0],
        bend: (
            items,
            one([middle.cos(), middle.sin()], radius + thick / 2.0),
        ),
        past,
        corner: None,
        corner_box: [[0.0; 3]; 2],
        run: Some([[0.0, far], [outer.min(d[0] - outer), outer.max(d[0] - outer)]]),
        outer,
    })
}

/// What two stretches along one line share.
fn common(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0].max(b[0]), a[1].min(b[1])]
}

fn sub2(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn add2(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn mul2(a: V2, k: f64) -> V2 {
    [a[0] * k, a[1] * k]
}

fn line(id: &str, a: V2, b: V2) -> Item {
    Item::Line {
        id: id.into(),
        a: Place::At(a),
        b: Place::At(b),
        ends: [a, b],
        construction: false,
    }
}

pub(crate) fn polygon(corners: &[V2]) -> Vec<Item> {
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next).enumerate();
    sides
        .map(|(i, (&a, &b))| line(&format!("l{}", i + 1), a, b))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::{Edge, Face};

    /// A box of straight edges.
    fn block(lo: V3, hi: V3) -> Solid {
        let mut s = Solid::default();
        for i in 0..8 {
            s.points
                .push([0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] }));
        }
        for i in 0..8usize {
            for k in (0..3).filter(|k| i >> k & 1 == 0) {
                let (a, b) = (s.points[i], s.points[i | 1 << k]);
                let direction = unit(sub(b, a)).unwrap();
                s.edges.push(Edge {
                    start: i,
                    end: i | 1 << k,
                    curve: s.curves.len(),
                    forward: true,
                });
                s.curves.push(Curve::Line {
                    origin: a,
                    direction,
                });
            }
        }
        // the two sides square to x
        for (far, normal) in [(0, [-1.0, 0.0, 0.0]), (1, [1.0, 0.0, 0.0])] {
            let edges = (0..s.edges.len())
                .filter(|&e| s.edges[e].start & 1 == far && s.edges[e].end & 1 == far)
                .map(|e| (e, true))
                .collect();
            s.faces.push(Face {
                surface: s.surfaces.len(),
                forward: true,
                loops: vec![Loop::Edges(edges)],
                blends: Vec::new(),
                made: Vec::new(),
                matched: Vec::new(),
            });
            s.surfaces.push(Surface::Plane {
                origin: s.points[far],
                normal,
                u: [0.0, 1.0, 0.0],
            });
        }
        s
    }

    fn drawn(blocks: &[Solid]) -> Drawn {
        let edges = |s: &Solid| {
            s.edges
                .iter()
                .map(|e| [s.points[e.start], s.points[e.end]])
                .collect::<Vec<_>>()
        };
        Drawn {
            edges: blocks.iter().flat_map(edges).collect(),
            walls: Vec::new(),
        }
    }

    /// The numbers of `Swing Arm - Right.ipt`: a floor and a wall of 1 mm, inner radius 1 mm.
    const ARC: [V3; 2] = [[6.8, 2.0, 2.0], [6.8, 2.707_106_781, 1.292_893_219]];

    fn swing_arm(wall_from: f64, floor_to: f64) -> Joint {
        let stored = [
            block([4.8, -9.0, 0.0], [8.8, 2.0, 1.0]),
            block([4.8, 3.0, 2.0], [8.8, 4.0, 7.0]),
        ];
        let built = [
            block([4.8, -9.0, 0.0], [8.8, floor_to, 1.0]),
            block([4.8, 3.0, wall_from], [8.8, 4.0, 7.0]),
        ];
        joint(&stored, &drawn(&built), ARC, 1.0, 1.0).unwrap()
    }

    #[test]
    fn plates_that_run_past_the_bend_are_cut_back() {
        let j = swing_arm(0.0, 3.0);
        assert!((j.length - 4.0).abs() < 1e-9);
        assert_eq!(j.past.len(), 2);
        assert_eq!(j.bend.0.len(), 4);
        assert!(j.corner.is_none());
        assert_eq!(
            j.corner_box.map(|p| p.map(|v| (v * 1e6).round() / 1e6)),
            [[4.8, 2.0, 0.0], [8.8, 4.0, 2.0]]
        );
    }

    #[test]
    fn plates_that_end_short_of_the_bend_are_drawn_out_to_it() {
        let j = swing_arm(2.5, 1.5);
        assert!(j.past.is_empty());
        assert_eq!(j.bend.0.len(), 8);
    }

    /// `Bend3` of `Motherboard Support.ipt`: two plates of 0.5 mm, 3 mm apart, inner radius 0.5.
    #[test]
    fn two_parallel_plates_are_joined_by_two_bends_and_a_straight_piece() {
        let stored = [
            block([-190.0, -3.5, 87.8], [-163.0, -3.0, 93.8]),
            block([-159.0, -6.0, 87.8], [-137.0, -5.5, 93.8]),
        ];
        let arc = [
            [-159.0, -5.0, 90.8],
            [-159.0 - 0.5 * 0.5f64.sin(), -5.0 - 0.5 * 0.5f64.cos(), 90.8],
        ];
        let j = joint(&stored, &drawn(&stored), arc, 0.5, 0.5).unwrap();
        assert!((j.length - 6.0).abs() < 1e-9);
        assert!(j.past.is_empty());
        // four arcs, two lines between them, an end at each plate
        assert_eq!(j.bend.0.len(), 8);
        let Item::Arc { end_at, .. } = &j.bend.0[1] else {
            panic!("no arc")
        };
        let end = add(j.origin, add(mul(j.x, end_at[0]), mul(j.y, end_at[1])));
        // the file: -162.421, -3.185
        assert!((end[0] + 162.421).abs() < 1e-3, "{end:?}");
        assert!((end[1] + 3.185).abs() < 1e-3, "{end:?}");
    }

    #[test]
    fn the_bend_is_as_wide_as_what_two_plates_share() {
        let stored = [
            block([4.8, -9.0, 0.0], [8.8, 2.0, 1.0]),
            block([4.0, 3.0, 2.0], [8.8, 4.0, 7.0]),
        ];
        let j = joint(&stored, &Drawn::default(), ARC, 1.0, 1.0).unwrap();
        assert!((j.length - 4.0).abs() < 1e-9);
        let along = [j.origin[0], j.origin[0] + j.normal[0] * j.length];
        assert!((along[0].min(along[1]) - 4.8).abs() < 1e-9);
    }

    /// `Bend3` of `Sheet Metal Reference.ipt` leaves a wall 0.01 mm past its end, along what
    /// stays of the plate.
    #[test]
    fn a_slot_beside_the_bend_is_read_from_its_new_wall() {
        let stored = [
            block([4.8, -9.0, 0.0], [8.8, 2.0, 1.0]),
            block([4.0, 3.0, 2.0], [8.8, 4.0, 7.0]),
        ];
        let j = joint(&stored, &Drawn::default(), ARC, 1.0, 1.0).unwrap();
        // the wall 0.01 mm beside the bend's lower end, then one farther from it than the slot
        let slot = [block([4.0, 3.0, 2.0], [4.79, 4.0, 7.0])];
        let found = j.reliefs(&stored, &slot);
        assert_eq!(found.len(), 1);
        assert!((found[0].1[1] - found[0].1[0]).abs() - 0.01 < 1e-9);
        assert!(j.reliefs(&stored, &stored).is_empty());
        let far = [block([4.0, 13.0, 12.0], [4.79, 14.0, 17.0])];
        assert!(j.reliefs(&stored, &far).is_empty());
    }
}
