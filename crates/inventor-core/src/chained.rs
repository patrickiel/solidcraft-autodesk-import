//! The section of a contour flange: its chain of lines and arcs given a thickness
//! (docs/inventor/MAPPING.md "Sheet metal contour flange").

use crate::geom::V2;
use crate::model::{Item, Place};
use crate::regions::Piece;
use std::f64::consts::{PI, TAU};

/// How near two places are the same, mm.
const NEAR: f64 = 1e-6;

/// Where the thickness lies, seen in the direction the chain runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Right,
    Left,
    Centre,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub items: Vec<Item>,
    /// a point inside
    pub inside: V2,
    /// the outline as a polygon, its arcs in chords
    pub outline: Vec<V2>,
    /// its two ends, each from the right side of the chain to the left
    pub ends: [[V2; 2]; 2],
}

fn along(p: V2, way: V2, by: f64) -> V2 {
    [p[0] + way[0] * by, p[1] + way[1] * by]
}

fn left(way: V2) -> V2 {
    [-way[1], way[0]]
}

fn dist(a: V2, b: V2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The direction in which `piece` runs at its start or its end.
fn way(piece: &Piece, end: bool) -> V2 {
    match *piece {
        Piece::Arc { from, sweep, .. } => {
            let a = if end { from + sweep } else { from };
            let s = sweep.signum();
            [-a.sin() * s, a.cos() * s]
        }
        _ => {
            let (a, b) = (piece.at(0.0), piece.at(1.0));
            let l = dist(a, b).max(f64::MIN_POSITIVE);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        }
    }
}

/// The chain with a bend at each corner between two lines: `radius` is the bend's inner one,
/// `reach` how far the thickness goes to the right and to the left of the chain.
fn rounded(pieces: &[Piece], radius: f64, reach: [f64; 2]) -> Result<Vec<Piece>, String> {
    let mut out: Vec<Piece> = vec![pieces[0].clone()];
    for next in &pieces[1..] {
        let last = out.last_mut().ok_or("its chain is empty")?;
        if dist(last.at(1.0), next.at(0.0)) > 1e-4 {
            return Err("the curves of its chain do not meet".into());
        }
        let (u, v) = (way(last, true), way(next, false));
        let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        if turn.abs() < 1e-5 {
            out.push(next.clone());
            continue;
        }
        let (&mut Piece::Line(a, corner), &Piece::Line(_, b)) = (&mut *last, next) else {
            return Err("its chain has a corner at an arc".into());
        };
        if turn.abs() > PI - 1e-5 {
            return Err("its chain runs back on itself".into());
        }
        // the thickness on the inner side of the turn is what the chain is away from the
        // bend's inner side
        let r = radius + reach[usize::from(turn > 0.0)];
        let cut = r * (turn.abs() / 2.0).tan();
        if cut > dist(a, corner) + NEAR || cut > dist(corner, b) + NEAR {
            return Err("a side of its chain is too short for the bends at its corners".into());
        }
        let (p, q) = (along(corner, u, -cut), along(corner, v, cut));
        let c = along(p, left(u), r * turn.signum());
        *last = Piece::Line(a, p);
        if dist(a, p) < NEAR {
            out.pop();
        }
        out.push(Piece::Arc {
            c,
            r,
            from: (p[1] - c[1]).atan2(p[0] - c[0]),
            sweep: turn,
        });
        if dist(q, b) > NEAR {
            out.push(Piece::Line(q, b));
        }
    }
    Ok(out)
}

/// `piece` moved to its left by `by`.
fn beside(piece: &Piece, by: f64) -> Result<Piece, String> {
    match *piece {
        Piece::Line(a, b) => {
            let n = left(way(piece, false));
            Ok(Piece::Line(along(a, n, by), along(b, n, by)))
        }
        Piece::Arc { c, r, from, sweep } => {
            let r = r - by * sweep.signum();
            if r < NEAR {
                return Err("an arc of its chain is too tight for its thickness".into());
            }
            Ok(Piece::Arc { c, r, from, sweep })
        }
        Piece::Free { .. } => Err("its chain has a curve that is neither a line nor an arc".into()),
    }
}

fn item(id: String, piece: &Piece) -> Item {
    let (a, b) = (piece.at(0.0), piece.at(1.0));
    match *piece {
        Piece::Arc { c, sweep, .. } => Item::Arc {
            id,
            center: Place::At(c),
            start: Place::At(a),
            end: Place::At(b),
            center_at: c,
            start_at: a,
            end_at: b,
            clockwise: sweep < 0.0,
            construction: false,
        },
        _ => Item::Line {
            id,
            a: Place::At(a),
            b: Place::At(b),
            ends: [a, b],
            construction: false,
        },
    }
}

/// The section of the sheet that the chain `pieces` makes.
pub fn section(pieces: &[Piece], radius: f64, thick: f64, side: Side) -> Result<Section, String> {
    if pieces.is_empty() {
        return Err("its chain is empty".into());
    }
    if let [Piece::Arc { sweep, .. }] = pieces {
        if sweep.abs() > TAU - 1e-6 {
            return Err("its chain is closed".into());
        }
    }
    let reach = match side {
        Side::Right => [thick, 0.0],
        Side::Left => [0.0, thick],
        Side::Centre => [thick / 2.0; 2],
    };
    let chain = rounded(pieces, radius, reach)?;
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    for by in [-reach[0], reach[1]] {
        rows.push(
            chain
                .iter()
                .map(|p| beside(p, by))
                .collect::<Result<_, _>>()?,
        );
    }
    let mut items = Vec::new();
    for (row, pieces) in ["r", "l"].iter().zip(&rows) {
        for (i, p) in pieces.iter().enumerate() {
            items.push(item(format!("{row}{}", i + 1), p));
        }
    }
    let first = Piece::Line(rows[0][0].at(0.0), rows[1][0].at(0.0));
    let n = chain.len() - 1;
    let last = Piece::Line(rows[0][n].at(1.0), rows[1][n].at(1.0));
    items.push(item("e1".into(), &first));
    items.push(item("e2".into(), &last));
    let points = |row: &[Piece]| -> Vec<V2> {
        let mut out = vec![row[0].at(0.0)];
        for p in row {
            let steps = if matches!(p, Piece::Arc { .. }) {
                16
            } else {
                1
            };
            out.extend((1..=steps).map(|k| p.at(k as f64 / steps as f64)));
        }
        out
    };
    let mut outline = points(&rows[0]);
    outline.extend(points(&rows[1]).into_iter().rev());
    let (a, b) = (rows[0][0].at(0.5), rows[1][0].at(0.5));
    Ok(Section {
        items,
        inside: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
        outline,
        ends: [first, last].map(|e| [e.at(0.0), e.at(1.0)]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[V2]) -> f64 {
        let next = p.iter().cycle().skip(1);
        let twice: f64 = p
            .iter()
            .zip(next)
            .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
            .sum();
        (twice / 2.0).abs()
    }

    #[test]
    fn a_corner_is_bent_on_either_side() {
        let chain = [
            Piece::Line([0.0, 0.0], [10.0, 0.0]),
            Piece::Line([10.0, 0.0], [10.0, 10.0]),
        ];
        // the thickness inside the turn: the chain is the outer side of the bend
        let inner = section(&chain, 2.0, 1.0, Side::Left).unwrap();
        // two flat parts 7 long and a quarter ring from 2 to 3
        assert!((area(&inner.outline) - (14.0 + PI * 5.0 / 4.0)).abs() < 0.02);
        assert_eq!(inner.items.len(), 8);
        assert_eq!(inner.inside, [3.5, 0.5]);
        // outside: the chain is the inner side
        let outer = section(&chain, 2.0, 1.0, Side::Right).unwrap();
        assert!((area(&outer.outline) - (16.0 + PI * 5.0 / 4.0)).abs() < 0.02);
        let centre = section(&chain, 2.0, 1.0, Side::Centre).unwrap();
        assert!((area(&centre.outline) - (15.0 + PI * 5.0 / 4.0)).abs() < 0.02);
    }

    #[test]
    fn a_chain_with_tangent_arcs_stays_as_drawn() {
        let chain = [
            Piece::Line([0.0, 0.0], [10.0, 0.0]),
            Piece::Arc {
                c: [10.0, 5.0],
                r: 5.0,
                from: -PI / 2.0,
                sweep: PI / 2.0,
            },
        ];
        let s = section(&chain, 2.0, 1.0, Side::Left).unwrap();
        assert_eq!(s.items.len(), 6);
        assert!((area(&s.outline) - (10.0 + PI * 9.0 / 4.0)).abs() < 0.02);
    }

    #[test]
    fn what_cannot_be_bent_is_refused() {
        let short = [
            Piece::Line([0.0, 0.0], [1.0, 0.0]),
            Piece::Line([1.0, 0.0], [1.0, 9.0]),
        ];
        assert!(section(&short, 2.0, 1.0, Side::Left).is_err());
        let tight = [Piece::Arc {
            c: [0.0, 0.0],
            r: 0.5,
            from: 0.0,
            sweep: 1.0,
        }];
        assert!(section(&tight, 2.0, 1.0, Side::Left).is_err());
    }
}
