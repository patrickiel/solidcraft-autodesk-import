//! The patterns drawn in a sketch (`docs/inventor/FORMAT.md` "Patterns in a sketch"): which
//! curves and points are the originals, which are the copies, and what sets them apart.

use std::collections::{HashMap, HashSet};

use crate::model::{SketchPattern, SketchPatternKind};
use crate::nodes::{self as n, Body, Model};

/// How far a copy may lie from its place (cm, as the file counts).
const NEAR: f64 = 1e-5;

type P = [f64; 2];

/// A curve or a point as its kind, the points that place it and its radius.
struct Placed {
    kind: u8,
    points: Vec<P>,
    radius: f64,
}

/// What the converter knows of a parameter: its name in the design and its value; of a count
/// the number itself, and a name only when the parameter is that whole number.
pub struct Said<'a> {
    pub parameter: &'a dyn Fn(u32) -> (Option<String>, Option<f64>),
    pub count: &'a dyn Fn(u32) -> (Option<String>, Option<u32>),
}

/// The patterns of one sketch, and the nodes that only say that these patterns hold.
#[derive(Default)]
pub struct Found {
    pub patterns: Vec<SketchPattern>,
    pub said: HashSet<u32>,
}

fn point(m: &Model, e: u32) -> Option<P> {
    match m.get(e)?.body {
        Body::Point { x, y, .. } => Some([x, y]),
        _ => None,
    }
}

fn placed(m: &Model, e: u32) -> Option<Placed> {
    let at = |list: &[u32]| list.iter().map(|&p| point(m, p)).collect::<Option<Vec<P>>>();
    Some(match &m.get(e)?.body {
        Body::Point { x, y, .. } => Placed {
            kind: 0,
            points: vec![[*x, *y]],
            radius: 0.0,
        },
        Body::Line { points, .. } => Placed {
            kind: 1,
            points: at(points.get(..2)?)?,
            radius: 0.0,
        },
        Body::Circle {
            ends,
            center,
            radius,
            closed,
            ..
        } => Placed {
            kind: if *closed { 2 } else { 3 },
            points: match closed {
                true => vec![point(m, *center)?],
                false => at(&[*center, *ends.first()?, *ends.get(1)?])?,
            },
            radius: *radius,
        },
        _ => return None,
    })
}

/// The points a curve of the sketch rests on.
fn rests_on(m: &Model, e: u32) -> Vec<u32> {
    match m.get(e).map(|r| &r.body) {
        Some(Body::Line { points, .. }) => points.clone(),
        Some(Body::Circle { ends, center, .. }) => {
            ends.iter().copied().chain([*center]).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether `copy` is `seed` moved by `to`; a line may run the other way.
fn same(seed: &Placed, copy: &Placed, to: &dyn Fn(P) -> P) -> bool {
    let near = |a: &P, b: &P| {
        let a = to(*a);
        (a[0] - b[0]).hypot(a[1] - b[1]) <= NEAR
    };
    let along = |back: bool| {
        seed.points.iter().enumerate().all(|(i, p)| {
            let j = if back { copy.points.len() - 1 - i } else { i };
            near(p, &copy.points[j])
        })
    };
    seed.kind == copy.kind
        && seed.points.len() == copy.points.len()
        && (seed.radius - copy.radius).abs() <= NEAR
        && (along(false) || (seed.kind == 1 && along(true)))
}

/// The patterns of the sketch `sketch` whose every copy stands in the file where the pattern
/// puts it. `ids` names what the sketch draws. A pattern that is not whole (a copy taken away,
/// a curve of another kind, one that is not drawn) is not among them.
pub fn read(m: &Model, sketch: u32, ids: &HashMap<u32, String>, said: &Said) -> Found {
    let mut found = Found::default();
    for r in m.of_type(&[n::SKETCH_CIRCULAR, n::SKETCH_RECTANGULAR]) {
        let Body::SketchPattern(p) = &r.body else {
            continue;
        };
        if p.sketch != sketch {
            continue;
        }
        if let Some(pattern) = one(m, p, ids, said) {
            found.patterns.push(pattern);
            found.said.insert(r.number);
            found.said.extend(p.steps.iter().filter(|&&s| s != 0));
            if p.circular {
                found.said.insert(p.values[0]);
            }
        }
    }
    found
}

fn one(
    m: &Model,
    p: &n::SketchPattern,
    ids: &HashMap<u32, String>,
    said: &Said,
) -> Option<SketchPattern> {
    let (total, first) = (p.groups.len(), *p.groups.first()?);
    // SolidCraft's most copies of one pattern
    if !(2..=500).contains(&total) {
        return None;
    }
    let mut groups: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(entity, group) in &p.members {
        if entity != 0 {
            groups.entry(group).or_default().push(entity);
        }
    }
    // the curves of a copy; its points that no curve of it rests on, when they are drawn
    let members = |group: u32| {
        let all = groups.get(&group)?;
        let curves: Vec<u32> = all.iter().copied().filter(|&e| point(m, e).is_none()).collect();
        let resting: HashSet<u32> = curves.iter().flat_map(|&c| rests_on(m, c)).collect();
        let points = all
            .iter()
            .copied()
            .filter(|e| point(m, *e).is_some() && !resting.contains(e) && ids.contains_key(e));
        let points: Vec<u32> = points.collect();
        Some((curves, points))
    };
    let (curves, mut points) = members(first)?;
    // a point beside the curves that not every copy has is no part of the pattern
    let whole = |points: &[u32]| {
        let mut all = p.groups.iter().map(|&g| members(g).map(|x| x.1.len()));
        all.all(|n| n == Some(points.len()))
    };
    let with_points = curves.is_empty() || whole(&points);
    if !with_points {
        points.clear();
    }
    if curves.is_empty() && points.is_empty() {
        return None;
    }
    let drawn = |e: &u32| ids.get(e).cloned();
    let mut expressions = Vec::new();
    let mut value = |key: &'static str, parameter: u32| {
        let (name, value) = (said.parameter)(parameter);
        expressions.extend(name.map(|name| (key, name)));
        value
    };
    let counted = |i: usize, key: &'static str| {
        let (name, count) = (said.count)(p.counts[i]);
        (name.map(|name| (key, name)), count.unwrap_or(0))
    };
    type Move = Box<dyn Fn(u32) -> Box<dyn Fn(P) -> P>>;
    let (kind, per_row, to): (SketchPatternKind, u32, Move) = if p.circular {
        let center = p.around;
        // a circle stands for its centre
        let center = match m.get(center).map(|r| &r.body) {
            Some(Body::Circle { center, .. }) => *center,
            _ => center,
        };
        let c = point(m, center)?;
        let angle = value("angle", p.values[0])?;
        let (name, count) = counted(0, "count");
        if count as usize != total || angle.abs() <= 1e-9 || angle.abs() > std::f64::consts::TAU + 1e-9 {
            return None;
        }
        expressions.extend(name);
        let full = (angle.abs() - std::f64::consts::TAU).abs() < 1e-9;
        let step = angle / f64::from(if full { count } else { count - 1 }) * f64::from(p.senses[0]);
        (
            SketchPatternKind::Circular {
                center: drawn(&center)?,
                count,
                angle: if full { 360.0f64.copysign(angle) } else { angle.to_degrees() },
            },
            count,
            Box::new(move |k| {
                let (s, co) = (step * f64::from(k)).sin_cos();
                Box::new(move |q: P| {
                    let d = [q[0] - c[0], q[1] - c[1]];
                    [c[0] + d[0] * co - d[1] * s, c[1] + d[0] * s + d[1] * co]
                })
            }),
        )
    } else {
        let (name1, count1) = counted(0, "count");
        let (name2, count2) = counted(1, "count2");
        if (count1 as usize).checked_mul(count2 as usize)? != total || p.per_row != count1 {
            return None;
        }
        let along = |line: u32| {
            let l = placed(m, line).filter(|l| l.kind == 1)?;
            let v = [l.points[1][0] - l.points[0][0], l.points[1][1] - l.points[0][1]];
            let length = v[0].hypot(v[1]);
            (length > 1e-9).then(|| [v[0] / length, v[1] / length])
        };
        let mut way = |i: usize, key: &'static str, count: u32| -> Option<Option<(String, P, f64)>> {
            if count == 1 {
                return Some(None);
            }
            let spacing = value(key, p.values[i])?;
            let d = along(p.lines[i])?;
            let s = spacing * f64::from(p.senses[i]);
            Some(Some((drawn(&p.lines[i])?, [d[0] * s, d[1] * s], spacing * 10.0)))
        };
        let one = way(0, "spacing", count1)?;
        let two = way(1, "spacing2", count2)?;
        // one direction that is the file's second is SolidCraft's first
        let turned = one.is_none();
        let (first, second, names, counts) = match turned {
            false => (one?, two, (name1, name2), (count1, count2)),
            true => (two?, None, (name2.map(|(_, n)| ("count", n)), None), (count2, 1)),
        };
        if turned {
            for (key, _) in &mut expressions {
                *key = "spacing";
            }
        }
        expressions.extend(names.0);
        if second.is_some() {
            expressions.extend(names.1);
        }
        let (a, b) = (first.1, second.as_ref().map_or([0.0; 2], |s| s.1));
        let per_row = counts.0;
        (
            SketchPatternKind::Rectangular {
                count: counts.0,
                spacing: first.2,
                line: first.0,
                second: second.map(|(line, _, spacing)| (counts.1, spacing, line)),
            },
            per_row,
            Box::new(move |k| {
                let (i, j) = (f64::from(k % per_row), f64::from(k / per_row));
                let v = [a[0] * i + b[0] * j, a[1] * i + b[1] * j];
                Box::new(move |q: P| [q[0] + v[0], q[1] + v[1]])
            }),
        )
    };
    let seeds: Vec<(u32, Placed)> = curves
        .iter()
        .chain(&points)
        .map(|&e| Some((e, placed(m, e)?)))
        .collect::<Option<_>>()?;
    let mut copies = Vec::new();
    for (k, group) in p.groups.iter().enumerate().skip(1) {
        let (others, mut spots) = members(*group)?;
        if !with_points {
            spots.clear();
        }
        if others.len() != curves.len() || spots.len() != points.len() {
            return None;
        }
        let mut left: Vec<(u32, Placed)> = others
            .iter()
            .chain(&spots)
            .map(|&e| Some((e, placed(m, e)?)))
            .collect::<Option<_>>()?;
        let moved = to(k as u32);
        let mut copy = Vec::new();
        for (_, seed) in &seeds {
            let i = left.iter().position(|(_, c)| same(seed, c, &*moved))?;
            copy.push(drawn(&left.swap_remove(i).0)?);
        }
        copies.push(([k as u32 % per_row, k as u32 / per_row], copy));
    }
    Some(SketchPattern {
        kind,
        seeds: seeds.iter().map(|(e, _)| drawn(e)).collect::<Option<_>>()?,
        copies,
        expressions,
    })
}
