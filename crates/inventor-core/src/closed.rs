//! The outline of a profile that is open in its sketch and that Inventor closed at the faces of
//! the solid, as the curves of a sketch (FORMAT.md, MAPPING.md "Profiles closed at the solid").
use std::f64::consts::TAU;
use std::rc::Rc;

use crate::brep::{Curve, LoneEdge};
use crate::curve::{Flat, Nurbs};
use crate::geom::{cross, dot, mul, sub, unit, Frame, Shape, V2, V3};
use crate::model::{Item, Place};
use crate::regions::Piece;

/// How far (mm) an end may lie off the sketch's plane or from the end of the next curve.
const NEAR: f64 = 1e-4;

pub struct Outline {
    pub items: Vec<Item>,
    /// each curve's id and its piece in the direction of the loop, mm
    pub pieces: Vec<(String, Piece)>,
    /// how far (mm) a drawn spline may be from the true curve
    pub off: f64,
}

/// The whole curve of a piece of the outline.
pub fn shape(piece: &Piece) -> Shape {
    match piece {
        Piece::Line(a, b) => Shape::Segment(*a, *b),
        Piece::Arc { c, r, sweep, .. } if sweep.abs() >= TAU - 1e-9 => Shape::Circle(*c, *r),
        Piece::Arc { c, r, from, sweep } => {
            let start = if *sweep < 0.0 { from + sweep } else { *from };
            Shape::Arc(*c, *r, start, start + sweep.abs())
        }
        Piece::Free { c, .. } => Shape::Free(c.clone()),
    }
}

/// The plane a closed outline lies in, its origin the point of the plane nearest the part's.
pub fn plane(wire: &[LoneEdge]) -> Option<Frame> {
    let from = wire.first()?.ends.0;
    let mut normal = None;
    let mut widest = 1e-9;
    let mut at: Vec<V3> = Vec::new();
    for edge in wire {
        match &edge.curve {
            Curve::Ellipse { normal: n, .. } => normal = Some(*n),
            Curve::Spline { points, .. } => at.extend(points),
            Curve::Line { .. } => at.extend([edge.ends.0, edge.ends.1]),
        }
    }
    if normal.is_none() {
        // the two points that span the plane best with the first
        let far = at.iter().map(|&p| sub(p, from));
        let far = far.max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)))?;
        for &p in &at {
            let n = cross(far, sub(p, from));
            if dot(n, n) > widest {
                widest = dot(n, n);
                normal = unit(n);
            }
        }
    }
    let mut normal = unit(normal?)?;
    // the side on which its largest part is positive, so that a plane of the part's own
    // axes is drawn as SolidCraft draws them
    let most = (0..3).max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))?;
    if normal[most] < 0.0 {
        normal = mul(normal, -1.0);
    }
    let along = if most == 0 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = unit(sub(along, mul(normal, dot(along, normal))))?;
    Some(Frame {
        origin: mul(normal, dot(from, normal)),
        x,
        y: cross(normal, x),
        normal,
    })
}

/// The plane of a chain of curves that need not span one: a straight one lies in any.
pub fn plane_of_a_path(wire: &[LoneEdge]) -> Option<Frame> {
    if let Some(frame) = plane(wire) {
        return Some(frame);
    }
    let edge = wire.first()?;
    if !wire.iter().all(|e| matches!(e.curve, Curve::Line { .. })) {
        return None;
    }
    let along = unit(sub(edge.ends.1, edge.ends.0))?;
    let least = (0..3).min_by(|&a, &b| along[a].abs().total_cmp(&along[b].abs()))?;
    let mut to = [0.0; 3];
    to[least] = 1.0;
    let normal = unit(sub(to, mul(along, along[least])))?;
    Some(Frame {
        origin: mul(normal, dot(edge.ends.0, normal)),
        x: along,
        y: cross(normal, along),
        normal,
    })
}

/// The curves of the closed `wire`, as [`curves`] gives them.
pub fn outline(
    wire: &[LoneEdge],
    frame: &Frame,
    flat: impl Fn(Curve) -> Result<(Nurbs, f64), String>,
) -> Result<Outline, String> {
    let out = curves(wire, frame, flat)?;
    let (Some((_, last)), Some((_, first))) = (out.pieces.last(), out.pieces.first()) else {
        return Ok(out);
    };
    match apart(last, first) {
        true => Err("its outline is not closed".into()),
        false => Ok(out),
    }
}

/// Whether the second piece starts elsewhere than the first ends.
fn apart(p: &Piece, q: &Piece) -> bool {
    let (p, q) = (p.at(1.0), q.at(0.0));
    (p[0] - q[0]).hypot(p[1] - q[1]) > NEAR
}

/// The curves of `wire` (mm, in the part), end to end, in the sketch with `frame`, each fixed
/// where it is. `flat`: a spline of the part in that sketch (cm) and how far (mm) it may be off.
pub fn curves(
    wire: &[LoneEdge],
    frame: &Frame,
    flat: impl Fn(Curve) -> Result<(Nurbs, f64), String>,
) -> Result<Outline, String> {
    let local = |p: V3| -> Result<V2, String> {
        let p = frame.local(p);
        match p[2].abs() <= NEAR {
            true => Ok([p[0], p[1]]),
            false => Err("its outline does not lie in the plane of the sketch".into()),
        }
    };
    let mut out = Outline {
        items: Vec::new(),
        pieces: Vec::new(),
        off: 0.0,
    };
    let mut made = [0; 4];
    let mut id = |kind: usize| {
        made[kind] += 1;
        format!("{}{}", ["l", "a", "c", "s"][kind], made[kind])
    };
    for edge in wire {
        let (a, b) = (local(edge.ends.0)?, local(edge.ends.1)?);
        let whole = edge.ends.0 == edge.ends.1;
        let (id, item, piece) = match (&edge.curve, edge.range) {
            (Curve::Line { .. }, _) => {
                let id = id(0);
                let item = Item::Line {
                    id: id.clone(),
                    a: Place::At(a),
                    b: Place::At(b),
                    ends: [a, b],
                    construction: false,
                };
                (id, item, Piece::Line(a, b))
            }
            (
                Curve::Ellipse {
                    centre,
                    normal,
                    radius,
                    ratio,
                    ..
                },
                Some((from, to)),
            ) if *ratio == 1.0 && dot(*normal, frame.normal).abs() > 1.0 - 1e-9 => {
                let c = local(*centre)?;
                // the circle's own angle rises about its normal
                let turn = (to - from).clamp(-TAU, TAU);
                let across = crate::geom::cross(frame.x, frame.y);
                let sweep = if dot(*normal, across) > 0.0 {
                    turn
                } else {
                    -turn
                };
                let start = (a[1] - c[1]).atan2(a[0] - c[0]);
                let piece = Piece::Arc {
                    c,
                    r: *radius,
                    from: start,
                    sweep,
                };
                if whole {
                    let id = id(2);
                    let item = Item::Circle {
                        id: id.clone(),
                        center: Place::At(c),
                        center_at: c,
                        radius: *radius,
                        construction: false,
                    };
                    (id, item, piece)
                } else {
                    let id = id(1);
                    let item = Item::Arc {
                        id: id.clone(),
                        center: Place::At(c),
                        start: Place::At(a),
                        end: Place::At(b),
                        center_at: c,
                        start_at: a,
                        end_at: b,
                        clockwise: sweep < 0.0,
                        construction: false,
                    };
                    (id, item, piece)
                }
            }
            (Curve::Spline { .. }, Some((from, to))) => {
                let (curve, off) = flat(edge.curve.clone())
                    .map_err(|why| format!("a curve of its outline is not carried over, {why}"))?;
                out.off = out.off.max(off);
                let (lo, hi) = (from.min(to), from.max(to));
                let whole = Flat::new(curve.clone()).range();
                let slack = 1e-9 * (whole.1 - whole.0);
                if curve.refused().is_some() || lo < whole.0 - slack || hi > whole.1 + slack {
                    return Err("a spline of its outline cannot be drawn as the file has it".into());
                }
                let mut curve = match hi - lo < whole.1 - whole.0 - slack {
                    true => curve.part(lo.max(whole.0), hi.min(whole.1)),
                    false => curve,
                };
                for p in &mut curve.points {
                    *p = [p[0] * 10.0, p[1] * 10.0];
                }
                let id = id(3);
                let item = Item::Spline {
                    id: id.clone(),
                    degree: curve.degree,
                    knots: curve.knots.clone(),
                    weights: curve.weights.clone(),
                    points: curve.points.iter().map(|&p| (Place::At(p), p)).collect(),
                    construction: false,
                };
                let c = Rc::new(Flat::new(curve));
                let (lo, hi) = c.range();
                let (from, to) = if from <= to { (lo, hi) } else { (hi, lo) };
                (id, item, Piece::Free { c, from, to })
            }
            _ => return Err("a curve of its outline is of a kind that is not carried over".into()),
        };
        out.items.push(item);
        out.items.push(Item::Fix { curve: id.clone() });
        out.pieces.push((id, piece));
    }
    if out.pieces.windows(2).any(|w| apart(&w[0].1, &w[1].1)) {
        return Err("its outline is not closed".into());
    }
    Ok(out)
}

/// Lines and arcs that follow each other as curves of a sketch, each fixed where it is;
/// `None` when one of them is neither.
pub fn chain(pieces: &[Piece]) -> Option<(Vec<Item>, Vec<String>)> {
    let (mut items, mut ids) = (Vec::new(), Vec::new());
    for (k, piece) in pieces.iter().enumerate() {
        let (a, b) = (piece.at(0.0), piece.at(1.0));
        let id;
        items.push(match piece {
            Piece::Line(..) => {
                id = format!("l{}", k + 1);
                Item::Line {
                    id: id.clone(),
                    a: Place::At(a),
                    b: Place::At(b),
                    ends: [a, b],
                    construction: false,
                }
            }
            Piece::Arc { c, sweep, .. } if sweep.abs() < TAU - 1e-9 => {
                id = format!("a{}", k + 1);
                Item::Arc {
                    id: id.clone(),
                    center: Place::At(*c),
                    start: Place::At(a),
                    end: Place::At(b),
                    center_at: *c,
                    start_at: a,
                    end_at: b,
                    clockwise: *sweep < 0.0,
                    construction: false,
                }
            }
            _ => return None,
        });
        items.push(Item::Fix { curve: id.clone() });
        ids.push(id);
    }
    Some((items, ids))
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

    fn line(a: V3, b: V3) -> LoneEdge {
        let curve = Curve::Line {
            origin: a,
            direction: crate::geom::sub(b, a),
        };
        LoneEdge {
            curve,
            range: None,
            ends: (a, b),
        }
    }

    /// The half circle of radius 1 over y = 0, from x = 1 to x = -1.
    fn arch(normal: V3, range: (f64, f64)) -> LoneEdge {
        LoneEdge {
            curve: Curve::Ellipse {
                centre: [0.0; 3],
                normal,
                major: [1.0, 0.0, 0.0],
                radius: 1.0,
                ratio: 1.0,
            },
            range: Some(range),
            ends: ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]),
        }
    }

    fn none(_: Curve) -> Result<(Nurbs, f64), String> {
        Err("no spline".into())
    }

    #[test]
    fn an_arc_bulges_the_way_its_circle_runs() {
        let base = line([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        for (normal, range, high) in [
            ([0.0, 0.0, 1.0], (0.0, TAU / 2.0), 1.0),
            ([0.0, 0.0, -1.0], (0.0, TAU / 2.0), -1.0),
            ([0.0, 0.0, 1.0], (0.0, -TAU / 2.0), -1.0),
        ] {
            let made = outline(&[arch(normal, range), base.clone()], &FRAME, none).unwrap();
            assert_eq!(made.items.len(), 4);
            assert!((made.pieces[0].1.at(0.5)[1] - high).abs() < 1e-9);
        }
    }

    #[test]
    fn finds_the_plane_of_an_outline() {
        let at = [[1.0, 5.0, 2.0], [3.0, 5.0, 2.0], [3.0, 5.0, 7.0]];
        let wire = [line(at[0], at[1]), line(at[1], at[2]), line(at[2], at[0])];
        let frame = plane(&wire).unwrap();
        assert_eq!(frame.normal, [0.0, 1.0, 0.0]);
        assert_eq!(frame.origin, [0.0, 5.0, 0.0]);
        assert!(outline(&wire, &frame, none).is_ok());
        assert!(plane(&wire[..1]).is_none());
    }

    #[test]
    fn an_outline_must_close_in_the_plane() {
        let a = line([0.0; 3], [1.0, 0.0, 0.0]);
        let b = line([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let up = line([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        assert!(outline(&[a.clone(), b.clone()], &FRAME, none).is_err());
        assert!(outline(&[a.clone(), b.clone(), up], &FRAME, none).is_err());
        let c = line([0.0, 1.0, 0.0], [0.0; 3]);
        assert!(outline(&[a, b, c], &FRAME, none).is_ok());
    }
}
