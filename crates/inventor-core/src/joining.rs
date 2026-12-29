//! The bend that joins two plates drawn apart, as a profile across it (docs/inventor/FORMAT.md
//! "Sheet metal contour flange", docs/inventor/MAPPING.md "Bend that joins two plates").

use crate::brep::{Curve, Solid};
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
}

/// The ends of plates of the thickness `thick` that a bend of the inner radius `radius` about
/// `centre` can start from.
fn ends(before: &[Solid], centre: V3, radius: f64, thick: f64) -> Vec<End> {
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
                let end = End {
                    out,
                    axis,
                    at: across(a),
                    span,
                };
                if (dot(end.at, out) - radius).abs() < NEAR {
                    found.push(end);
                }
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
        (through && (a - b).abs() < NEAR && a > NEAR).then_some(a)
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
    let ends = ends(before, centre, radius, thick);
    let mut best: Option<(f64, End, End, [f64; 2])> = None;
    for (i, a) in ends.iter().enumerate() {
        for b in &ends[i + 1..] {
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
                best = Some((size, a.clone(), b.clone(), past));
            }
        }
    }
    let Some((_, a, b, past)) = best else {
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
    if (a.span[0] - other[0]).abs() > NEAR || (a.span[1] - other[1]).abs() > NEAR {
        return Err("the two plates it joins are not equally wide at the bend".into());
    }
    // the profile's plane, with the bend running against the clock from the first plate
    let (a, b, past, span) = if dot(cross(a.out, b.out), a.axis) > 0.0 {
        (a.clone(), b, past, a.span)
    } else {
        (b, a, [past[1], past[0]], other)
    };
    let normal = unit(cross(a.out, b.out)).ok_or("its two plates are parallel")?;
    let from = if dot(normal, a.axis) > 0.0 {
        a.span[0]
    } else {
        -a.span[1]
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
    })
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

fn polygon(corners: &[V2]) -> Vec<Item> {
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next).enumerate();
    sides
        .map(|(i, (&a, &b))| line(&format!("l{}", i + 1), a, b))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::Edge;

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

    #[test]
    fn plates_of_two_widths_are_refused() {
        let stored = [
            block([4.8, -9.0, 0.0], [8.8, 2.0, 1.0]),
            block([4.0, 3.0, 2.0], [8.8, 4.0, 7.0]),
        ];
        let why = joint(&stored, &Drawn::default(), ARC, 1.0, 1.0).unwrap_err();
        assert!(why.contains("equally wide"), "{why}");
    }
}
