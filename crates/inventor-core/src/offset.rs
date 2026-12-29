//! The curve at a constant distance from an ellipse or a spline of a sketch (Inventor's
//! *Offset*). It is no spline itself: it is drawn as a cubic one that keeps the distance.
use crate::curve::{Flat, Nurbs};

/// How far (cm) the drawn spline may lie from the true curve: the first with few enough pieces.
const OFF: [f64; 3] = [1e-7, 1e-6, 1e-5];
/// Pieces at most: each adds three control points, and a spline of 500 is the most drawn.
const PIECES: usize = 160;

/// The curve beside `source`, `by` to the left of the way its parameter rises (cm; negative:
/// to the right), and how far (cm) it may lie from the true one. None where it would turn back
/// on itself, or needs too many pieces.
pub fn beside(source: &Nurbs, by: f64) -> Option<(Nurbs, f64)> {
    OFF.iter()
        .find_map(|&off| Some((within(source, by, off)?, off)))
}

fn within(source: &Nurbs, by: f64, most: f64) -> Option<Nurbs> {
    if source.refused().is_some() || !by.is_finite() {
        return None;
    }
    let flat = Flat::new(source.clone());
    let (lo, hi) = flat.range();
    let mut knots: Vec<f64> = source
        .knots
        .iter()
        .copied()
        .filter(|k| (lo..=hi).contains(k))
        .collect();
    knots.dedup();
    let mut todo: Vec<(f64, f64)> = knots.windows(2).map(|w| (w[0], w[1])).rev().collect();
    let mut out = Nurbs {
        degree: 3,
        knots: vec![lo; 4],
        weights: Vec::new(),
        points: Vec::new(),
    };
    while let Some((a, b)) = todo.pop() {
        // a hair inside the piece: at a knot the derivative is that of one side only
        let hair = 1e-9 * (b - a);
        let place = |t: f64, inside: f64| {
            let (_, d, _) = flat.derivatives(inside);
            let speed = d[0].hypot(d[1]);
            let bend = 1.0 - by * flat.curvature(inside);
            let p = flat.at(t);
            (speed > 1e-12 && bend > 1e-6).then(|| {
                (
                    [p[0] - by * d[1] / speed, p[1] + by * d[0] / speed],
                    [d[0] * bend, d[1] * bend],
                )
            })
        };
        let ((p, u), (q, v)) = (place(a, a + hair)?, place(b, b - hair)?);
        let third = (b - a) / 3.0;
        let c = [
            p,
            [p[0] + third * u[0], p[1] + third * u[1]],
            [q[0] - third * v[0], q[1] - third * v[1]],
            q,
        ];
        let off = [0.2, 0.35, 0.5, 0.65, 0.8].iter().any(|&s: &f64| {
            let r = 1.0 - s;
            let w = [r * r * r, 3.0 * r * r * s, 3.0 * r * s * s, s * s * s];
            let at = [0, 1].map(|k| (0..4).map(|i| w[i] * c[i][k]).sum::<f64>());
            (flat.nearest(at, a, b).1 - by.abs()).abs() > most
        });
        if off {
            let mid = 0.5 * (a + b);
            todo.push((mid, b));
            todo.push((a, mid));
            if todo.len() + out.points.len() / 3 > PIECES {
                return None;
            }
            continue;
        }
        match out.points.last() {
            None => out.points.push(p),
            // a corner of the source: the curve beside it has a gap or an overlap there
            Some(l) if (l[0] - p[0]).hypot(l[1] - p[1]) > most => return None,
            _ => {}
        }
        out.points.extend(&c[1..]);
        out.knots.extend([b; 3]);
    }
    out.knots.push(hi);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::hypot;

    #[test]
    fn a_quarter_circle_gives_the_circle_beside_it() {
        // counter-clockwise, radius 3: the left is towards the centre
        let arc = Nurbs::ellipse([1.0, 2.0], [1.0, 0.0], 3.0, 3.0, 0.0, 1.5);
        for (by, radius) in [(1.0, 2.0), (-1.0, 4.0)] {
            let (curve, off) = beside(&arc, by).unwrap();
            assert!(curve.refused().is_none() && off == OFF[0]);
            let (lo, hi) = curve.range();
            for k in 0..=20 {
                let p = curve.at(lo + (hi - lo) * k as f64 / 20.0);
                assert!((hypot(p[0] - 1.0, p[1] - 2.0) - radius).abs() < 1e-6);
            }
        }
        assert!(beside(&arc, 3.5).is_none(), "past the centre it turns back");
    }

    #[test]
    fn a_corner_is_refused() {
        let bent = Nurbs {
            degree: 1,
            knots: vec![0.0, 0.0, 1.0, 2.0, 2.0],
            weights: vec![],
            points: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        };
        assert!(beside(&bent, 0.1).is_none());
    }
}
