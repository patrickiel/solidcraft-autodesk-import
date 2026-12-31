//! Where the axis of a hole meets the bodies the file had just before the hole
//! (docs/inventor/MAPPING.md "Hole", "Where a hole starts").
//!
//! Inventor drills from the plane of the hole's centre; SolidCraft's hole starts where its
//! axis enters the body. The two are the same hole when there is material right behind the
//! plane at the centre, on a face. Told from the faces the axis passes through (flat ones and
//! those on round cylinders and cones): each is a way into the material or out of it. Lengths
//! are mm.

use crate::brep::{Loop, Solid, Surface};
use crate::geom::{add, cross, dot, mul, sub, unit, V3};
use crate::winding::edge_points;

/// Two heights along the axis, or a point and an edge, closer than this are the same.
pub const ON: f64 = 1e-6;
/// A direction counts as along a plane (or along an axis) within this.
const ALONG: f64 = 1e-9;
/// How far the chords that stand for an arc run from it, as a share of its radius (a point
/// every 5 degrees: 1 - cos 2.5° is 0.00095).
const SAG: f64 = 1e-3;
/// A face lies across the axis when its normal there is along the axis within this (as
/// 1 - cosine: a thousandth of a radian).
const LEVEL: f64 = 5e-7;
/// How far from the centre, along the axis, the material is asked for when the faces at the
/// centre itself do not tell.
const NEAR: f64 = 1e-4;
const OTHER: &str =
    "its axis passes a face of the body that is neither flat nor on a round cylinder or cone";

/// What lies at the centre of a hole, just behind the plane it is drilled from.
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// The centre lies on a face of a body, the material behind it.
    Face,
    /// The centre lies inside a body: the plane runs through the material there.
    Inside,
    /// Air. `enters`: how far behind the plane the axis enters a body, `None` when it never
    /// does. `beside`: a body reaches into the cylinder of the hole between the plane and
    /// there (anywhere behind the plane when the axis never enters) with another face than
    /// the one the axis enters by, or that face is round and does not lie across the axis.
    Air { enters: Option<f64>, beside: bool },
    /// Air, and the first thing the axis meets this far behind the plane hides the material
    /// (an edge with no material told behind it, a face it touches, runs in or along, a
    /// face that is not followed): whether and where it enters is not told.
    Hidden(f64),
    /// Not told: why.
    Unknown(&'static str),
}

enum Shape {
    Plane {
        origin: V3,
        outward: V3,
    },
    /// A round cylinder (`slope` 0) or cone: at the height h above `centre` along `axis` the
    /// radius is `radius` + h · `slope`. The normal of the surface is `cosine` times the
    /// direction away from the axis less `sine` times the axis; the face looks that way when
    /// `forward`.
    Cone {
        centre: V3,
        axis: V3,
        radius: f64,
        slope: f64,
        sine: f64,
        cosine: f64,
        forward: bool,
    },
    Sphere {
        centre: V3,
        radius: f64,
    },
    /// The tube of radius `minor` about the circle of radius `major` about `axis`.
    Torus {
        centre: V3,
        axis: V3,
        major: f64,
        minor: f64,
    },
    /// A cylinder with an elliptical section: half axes `radius` along `major` and
    /// `radius` · `ratio` across it.
    Oval {
        centre: V3,
        axis: V3,
        major: V3,
        radius: f64,
        ratio: f64,
    },
    Other,
}

struct FaceData {
    shape: Shape,
    /// The loops as closed lines of chords.
    loops: Vec<Vec<V3>>,
    low: V3,
    high: V3,
    /// How far the chords may run from the edges.
    band: f64,
    /// An edge could not be followed on its curve: the chords are rough.
    rough: bool,
}

/// The faces of the bodies before a hole, ready to be asked about each centre.
pub struct Bodies {
    faces: Vec<FaceData>,
}

enum Where {
    Inside,
    Outside,
    OnEdge,
}

impl FaceData {
    /// Where the point `q` of the face's plane lies: by the crossings of a ray with the loops.
    fn classify(&self, q: V3, outward: V3) -> Where {
        let seed = if outward[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let Some(u) = unit(cross(outward, seed)) else {
            return Where::OnEdge;
        };
        let v = cross(outward, u);
        let flat = |p: V3| {
            let d = sub(p, q);
            [dot(d, u), dot(d, v)]
        };
        let mut inside = false;
        let mut nearest = f64::INFINITY;
        for l in &self.loops {
            for i in 0..l.len() {
                let ([x1, y1], [x2, y2]) = (flat(l[i]), flat(l[(i + 1) % l.len()]));
                if (y1 > 0.0) != (y2 > 0.0) && 0.0 < x1 + (0.0 - y1) * (x2 - x1) / (y2 - y1) {
                    inside = !inside;
                }
                let (dx, dy) = (x2 - x1, y2 - y1);
                let length = dx * dx + dy * dy;
                let s = if length > 0.0 {
                    (-(x1 * dx + y1 * dy) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                nearest = nearest.min((x1 + s * dx).hypot(y1 + s * dy));
            }
        }
        if nearest <= self.band {
            Where::OnEdge
        } else if inside {
            Where::Inside
        } else {
            Where::Outside
        }
    }

    /// Where the point `p` of the face's cylinder or cone (about `axis` through `centre`;
    /// `away`: from the axis to `p`) lies: by the crossings of the loops with the line of the
    /// surface from `p` on along the axis.
    fn on_round(&self, p: V3, centre: V3, axis: V3, away: V3) -> Where {
        let side = cross(axis, away);
        // the angle round the axis from `p`, and the height above it
        let place = |q: V3| {
            let v = sub(q, centre);
            (dot(v, side).atan2(dot(v, away)), dot(sub(q, p), axis))
        };
        let mut inside = false;
        let mut nearest = f64::INFINITY;
        for l in &self.loops {
            for i in 0..l.len() {
                let (q1, q2) = (l[i], l[(i + 1) % l.len()]);
                let ((a1, h1), (a2, h2)) = (place(q1), place(q2));
                if (a1 > 0.0) != (a2 > 0.0)
                    && (a1 - a2).abs() < std::f64::consts::PI
                    && h1 + (h2 - h1) * a1 / (a1 - a2) > 0.0
                {
                    inside = !inside;
                }
                let (e, w) = (sub(q2, q1), sub(p, q1));
                let length = dot(e, e);
                let s = if length > 0.0 {
                    (dot(w, e) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let gap = sub(w, mul(e, s));
                nearest = nearest.min(dot(gap, gap).sqrt());
            }
        }
        if nearest <= self.band {
            Where::OnEdge
        } else if inside {
            Where::Inside
        } else {
            Where::Outside
        }
    }

    /// Whether a face on a round cylinder reaches with its inside (no edge) nearer than
    /// `radius` to the line through `c` along `d` at a height from `low` to `high` along it:
    /// asked of points of the cylinder near that line.
    fn bulges_in(&self, c: V3, d: V3, radius: f64, low: f64, high: f64) -> bool {
        let Shape::Cone {
            centre,
            axis,
            radius: round,
            slope,
            ..
        } = self.shape
        else {
            return false;
        };
        if slope != 0.0 || self.rough {
            return false;
        }
        let inside = |p: V3| {
            let v = sub(p, c);
            let h = dot(v, d);
            let off = sub(v, mul(d, h));
            if h < low || h > high || dot(off, off) >= radius * radius {
                return false;
            }
            let w = sub(p, centre);
            match unit(sub(w, mul(axis, dot(w, axis)))) {
                Some(away) => matches!(self.on_round(p, centre, axis, away), Where::Inside),
                None => false,
            }
        };
        let along = dot(axis, d);
        if along.abs() > 1.0 - ALONG {
            let w = sub(centre, c);
            // side by side: the line of the cylinder nearest to the axis, at some heights
            let off = sub(w, mul(d, dot(w, d)));
            let Some(to) = unit(off) else {
                return false;
            };
            let near = add(add(c, off), mul(to, -round));
            let (from, until) = (
                dot(sub(self.low, c), d)
                    .min(dot(sub(self.high, c), d))
                    .max(low),
                dot(sub(self.low, c), d)
                    .max(dot(sub(self.high, c), d))
                    .min(high),
            );
            if until < from || !until.is_finite() || !from.is_finite() {
                return false;
            }
            return (0..=8)
                .any(|i| inside(add(near, mul(d, from + (until - from) * i as f64 / 8.0))));
        }
        if !self.in_reach(c, d, radius) {
            return false;
        }
        // on each line of the cylinder, a step of 5 degrees apart, the point nearest to the
        // axis
        let Some(u) = unit(cross(axis, d)) else {
            return false;
        };
        let v = cross(axis, u);
        let k = 1.0 - along * along;
        (0..72).any(|i| {
            let a = i as f64 * std::f64::consts::TAU / 72.0;
            let from = add(centre, mul(add(mul(u, a.cos()), mul(v, a.sin())), round));
            let w = sub(from, c);
            inside(add(from, mul(axis, (dot(w, d) * along - dot(w, axis)) / k)))
        })
    }

    /// Whether the line through `c` along `d` passes the box around the face's edges, made
    /// larger by `more`.
    fn in_reach(&self, c: V3, d: V3, more: f64) -> bool {
        self.span(c, d, more).is_some()
    }

    /// The heights along `d` from `c` between which the face's edges lie.
    fn heights(&self, c: V3, d: V3) -> (f64, f64) {
        self.loops
            .iter()
            .flatten()
            .map(|p| dot(sub(*p, c), d))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), h| {
                (lo.min(h), hi.max(h))
            })
    }

    /// Whether the line through `c` along `d` runs parallel to the elliptical cylinder the face
    /// lies on and off it: it then meets the face nowhere.
    fn beside_oval(&self, c: V3, d: V3) -> bool {
        let Shape::Oval {
            centre,
            axis,
            major,
            radius,
            ratio,
        } = self.shape
        else {
            return false;
        };
        if dot(axis, d).abs() <= 1.0 - ALONG {
            return false;
        }
        let w = sub(c, centre);
        let (a, b) = (radius, radius * ratio);
        let (x, y) = (dot(w, major), dot(w, cross(axis, major)));
        let value = (x / a).powi(2) + (y / b).powi(2) - 1.0;
        let slope = 2.0 * (x / (a * a)).hypot(y / (b * b));
        // near the ellipse the distance to it is value / slope; inside, near its middle, the
        // slope goes to 0 and the line is far from it
        value.abs() > 2.0 * slope * ON.max(self.band)
    }

    /// The heights between which the line through `c` along `d` passes the box around the
    /// face's edges, made larger by `more`.
    fn span(&self, c: V3, d: V3, more: f64) -> Option<(f64, f64)> {
        let (mut from, mut to) = (f64::NEG_INFINITY, f64::INFINITY);
        for i in 0..3 {
            let (lo, hi) = (self.low[i] - more, self.high[i] + more);
            if d[i].abs() < 1e-12 {
                if c[i] < lo || c[i] > hi {
                    return None;
                }
            } else {
                let (a, b) = ((lo - c[i]) / d[i], (hi - c[i]) / d[i]);
                from = from.max(a.min(b));
                to = to.min(a.max(b));
            }
        }
        (from <= to).then_some((from, to))
    }
}

/// What a line meets at a height.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    /// A face it passes through, into the material or out of it; `level`: the face is flat or
    /// lies across the line there.
    Through { into: bool, level: bool },
    /// An edge of a face; `level`: as for a face it passes through.
    Edge { level: bool },
    /// Something that hides where the material is: why.
    Hidden(&'static str),
    /// The whole surface of a sphere or a torus a face lies on: the face may be there.
    Surface,
}

struct Event {
    from: f64,
    to: f64,
    meets: Meets,
}

impl Event {
    /// At the same height: out of a body before into the next.
    fn order(&self) -> u8 {
        match self.meets {
            Meets::Through { into: false, .. } => 0,
            Meets::Through { into: true, .. } => 1,
            Meets::Edge { .. } | Meets::Hidden(_) | Meets::Surface => 2,
        }
    }

    /// Why it hides where the material is, if it does.
    fn hides(&self) -> Option<&'static str> {
        match self.meets {
            Meets::Through { .. } => None,
            Meets::Edge { .. } => Some("its axis passes through an edge of the body"),
            Meets::Hidden(why) => Some(why),
            Meets::Surface => Some(OTHER),
        }
    }
}

impl Bodies {
    pub fn of(solids: &[Solid]) -> Bodies {
        let mut faces = Vec::new();
        for solid in solids {
            for face in &solid.faces {
                let Some(surface) = solid.surfaces.get(face.surface) else {
                    continue;
                };
                let mut data = FaceData {
                    shape: Shape::Other,
                    loops: Vec::new(),
                    low: [f64::INFINITY; 3],
                    high: [f64::NEG_INFINITY; 3],
                    band: ON,
                    rough: false,
                };
                for l in &face.loops {
                    let uses = match l {
                        Loop::Edges(uses) => uses,
                        Loop::Vertex(v) => {
                            if let Some(p) = solid.points.get(*v) {
                                data.loops.push(vec![*p]);
                            }
                            continue;
                        }
                    };
                    let mut line: Vec<V3> = Vec::new();
                    for &(e, along) in uses {
                        let Some(edge) = solid.edges.get(e) else {
                            data.rough = true;
                            continue;
                        };
                        let mut points = match edge_points(solid, e) {
                            Some(points) => points,
                            None => {
                                data.rough = true;
                                let inner = solid.inner.get(e).copied().unwrap_or([[0.0; 3]; 3]);
                                match (solid.points.get(edge.start), solid.points.get(edge.end)) {
                                    (Some(a), Some(b)) if solid.inner.get(e).is_some() => {
                                        vec![*a, inner[0], inner[1], inner[2], *b]
                                    }
                                    _ => Vec::new(),
                                }
                            }
                        };
                        match solid.curves.get(edge.curve) {
                            Some(crate::brep::Curve::Line { .. }) => {}
                            Some(crate::brep::Curve::Ellipse { radius, ratio, .. }) => {
                                data.band = data.band.max(radius.abs() * ratio.max(1.0) * SAG);
                            }
                            _ => {
                                let longest = points
                                    .windows(2)
                                    .map(|w| dot(sub(w[1], w[0]), sub(w[1], w[0])).sqrt())
                                    .fold(0.0, f64::max);
                                data.band = data.band.max(longest * 0.1);
                            }
                        }
                        if !along {
                            points.reverse();
                        }
                        // the end of one edge is the start of the next
                        points.pop();
                        line.extend(points);
                    }
                    data.loops.push(line);
                }
                for p in data.loops.iter().flatten() {
                    for i in 0..3 {
                        data.low[i] = data.low[i].min(p[i]);
                        data.high[i] = data.high[i].max(p[i]);
                    }
                }
                let grow = |data: &mut FaceData, by: f64| {
                    for i in 0..3 {
                        data.low[i] -= by;
                        data.high[i] += by;
                    }
                };
                match surface {
                    Surface::Plane { origin, normal, .. } => {
                        if let Some(n) = unit(*normal) {
                            data.shape = Shape::Plane {
                                origin: *origin,
                                outward: if face.forward { n } else { mul(n, -1.0) },
                            };
                        }
                    }
                    Surface::Cone {
                        centre,
                        axis,
                        radius,
                        ratio,
                        sine,
                        cosine,
                        ..
                    } if (ratio - 1.0).abs() < 1e-12 && cosine.abs() > 1e-9 && *radius > 0.0 => {
                        if let Some(axis) = unit(*axis) {
                            data.shape = Shape::Cone {
                                centre: *centre,
                                axis,
                                radius: *radius,
                                slope: sine / cosine,
                                sine: *sine,
                                cosine: *cosine,
                                forward: face.forward,
                            };
                        }
                    }
                    Surface::Cone {
                        centre,
                        axis,
                        major,
                        radius,
                        ratio,
                        sine,
                        ..
                    } if sine.abs() < 1e-12 && *radius > 0.0 && *ratio > 0.0 => {
                        if let (Some(axis), Some(major)) = (unit(*axis), unit(*major)) {
                            data.shape = Shape::Oval {
                                centre: *centre,
                                axis,
                                major,
                                radius: *radius,
                                ratio: *ratio,
                            };
                        }
                    }
                    Surface::Cone { .. } => {}
                    // faces that can reach beyond the box of their edges
                    Surface::Sphere { centre, radius, .. } => {
                        grow(&mut data, radius.abs());
                        data.shape = Shape::Sphere {
                            centre: *centre,
                            radius: radius.abs(),
                        };
                    }
                    Surface::Torus {
                        centre,
                        axis,
                        major,
                        minor,
                        ..
                    } => {
                        grow(&mut data, minor.abs());
                        if let Some(axis) = unit(*axis) {
                            data.shape = Shape::Torus {
                                centre: *centre,
                                axis,
                                major: major.abs(),
                                minor: minor.abs(),
                            };
                        }
                    }
                    Surface::Spline(net) => {
                        for p in &net.points {
                            for i in 0..3 {
                                data.low[i] = data.low[i].min(p[i]);
                                data.high[i] = data.high[i].max(p[i]);
                            }
                        }
                    }
                }
                faces.push(data);
            }
        }
        Bodies { faces }
    }

    /// The heights along `d` (unit) from `c` between which the line through `c` runs in the
    /// material, from the lowest up. `None` when something on the line hides where that is.
    pub fn material(&self, c: V3, d: V3) -> Option<Vec<(f64, f64)>> {
        let mut events = self.trace(c, d);
        events.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.order().cmp(&b.order())));
        let mut runs = Vec::new();
        let mut since = None;
        for e in events {
            match (e.meets, since) {
                (Meets::Through { into: true, .. }, None) => since = Some(e.from),
                (Meets::Through { into: false, .. }, Some(from)) => {
                    runs.push((from, e.from));
                    since = None;
                }
                _ => return None,
            }
        }
        since.is_none().then_some(runs)
    }

    /// What the line through `c` along `d` (unit) meets, each with its heights along the line.
    fn trace(&self, c: V3, d: V3) -> Vec<Event> {
        let mut events: Vec<Event> = Vec::new();
        let mut through = |t: f64, into: bool, level: bool| {
            events.push(Event {
                from: t,
                to: t,
                meets: Meets::Through { into, level },
            })
        };
        let mut blind: Vec<Event> = Vec::new();
        let mut hidden = |from: f64, to: f64, why: &'static str| {
            blind.push(Event {
                from,
                to,
                meets: Meets::Hidden(why),
            })
        };
        let mut edges: Vec<Event> = Vec::new();
        let mut edge = |t: f64, level: bool| {
            edges.push(Event {
                from: t,
                to: t,
                meets: Meets::Edge { level },
            })
        };
        const ROUND: &str = "its axis runs along a round face of the body";
        let mut maybe: Vec<Event> = Vec::new();
        let mut surface = |from: f64, to: f64| {
            maybe.push(Event {
                from,
                to,
                meets: Meets::Surface,
            })
        };
        for f in &self.faces {
            if f.loops.is_empty() {
                continue;
            }
            match f.shape {
                Shape::Plane { origin, outward } if !f.rough => {
                    let across = dot(outward, d);
                    if across.abs() < ALONG {
                        // the axis runs along the plane: beside the face, or in it
                        if dot(sub(c, origin), outward).abs() > ON {
                            continue;
                        }
                        let side = cross(outward, d);
                        let sides = f
                            .loops
                            .iter()
                            .flatten()
                            .map(|p| dot(sub(*p, c), side))
                            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                                (lo.min(s), hi.max(s))
                            });
                        if sides.0 <= f.band && sides.1 >= -f.band {
                            let (from, to) = f.heights(c, d);
                            hidden(from, to, "its axis runs in a face of the body");
                        }
                        continue;
                    }
                    let t = dot(sub(origin, c), outward) / across;
                    match f.classify(add(c, mul(d, t)), outward) {
                        // a flat face that rises beside the axis is no other than itself
                        Where::Inside => through(t, across < 0.0, true),
                        Where::Outside => {}
                        Where::OnEdge => edge(t, true),
                    }
                }
                Shape::Cone {
                    centre,
                    axis,
                    radius,
                    slope,
                    sine,
                    cosine,
                    forward,
                } if !f.rough => {
                    if !f.in_reach(c, d, ON) {
                        continue;
                    }
                    // |wp + t dp|² = (radius + slope (wa + t da))²
                    let w = sub(c, centre);
                    let (wa, da) = (dot(w, axis), dot(d, axis));
                    let (wp, dp) = (sub(w, mul(axis, wa)), sub(d, mul(axis, da)));
                    let r0 = radius + slope * wa;
                    let qa = dot(dp, dp) - slope * slope * da * da;
                    let qb = dot(wp, dp) - slope * r0 * da;
                    let qc = dot(wp, wp) - r0 * r0;
                    if qa.abs() < ALONG {
                        // along the cylinder's axis, or along a line of the cone
                        if slope == 0.0 && qc.abs() > 2.0 * radius * ON.max(f.band) {
                            continue;
                        }
                        let (from, to) = f.heights(c, d);
                        hidden(from, to, ROUND);
                        continue;
                    }
                    let disc = qb * qb - qa * qc;
                    if disc.abs() <= (qa * 2.0 * radius * ON).abs() {
                        // it touches the surface: on the face or beside it
                        let t = -qb / qa;
                        let p = add(c, mul(d, t));
                        let v = sub(p, centre);
                        let on = match unit(sub(v, mul(axis, dot(v, axis)))) {
                            Some(away) if radius + slope * dot(v, axis) > ON => {
                                !matches!(f.on_round(p, centre, axis, away), Where::Outside)
                            }
                            _ => true,
                        };
                        if on {
                            hidden(t, t, ROUND);
                        }
                        continue;
                    }
                    if disc < 0.0 {
                        continue;
                    }
                    for sign in [-1.0, 1.0] {
                        let t = (-qb + sign * disc.sqrt()) / qa;
                        let p = add(c, mul(d, t));
                        let v = sub(p, centre);
                        let h = dot(v, axis);
                        let off = sub(v, mul(axis, h));
                        // the other half of a double cone, or its tip
                        if radius + slope * h <= ON {
                            if (radius + slope * h).abs() <= ON && f.in_reach(p, d, ON) {
                                hidden(t, t, ROUND);
                            }
                            continue;
                        }
                        let Some(away) = unit(off) else {
                            hidden(t, t, ROUND);
                            continue;
                        };
                        let normal = sub(mul(away, cosine), mul(axis, sine));
                        let outward = if forward { normal } else { mul(normal, -1.0) };
                        let across = dot(outward, d);
                        match f.on_round(p, centre, axis, away) {
                            Where::Outside => continue,
                            Where::OnEdge => {
                                edge(t, across.abs() > 1.0 - LEVEL);
                                continue;
                            }
                            Where::Inside => {}
                        }
                        if across.abs() < 1e-6 {
                            hidden(t, t, ROUND);
                            continue;
                        }
                        through(t, across < 0.0, across.abs() > 1.0 - LEVEL);
                    }
                }
                // a sphere or a torus: the face is not followed, but the axis can meet it
                // only where it meets the whole surface
                Shape::Sphere { centre, radius } => {
                    let Some((from, to)) = f.span(c, d, ON) else {
                        continue;
                    };
                    let w = sub(c, centre);
                    let (qb, qc) = (dot(w, d), dot(w, w) - radius * radius);
                    let disc = qb * qb - qc;
                    if disc < -2.0 * radius * ON {
                        continue;
                    }
                    let root = disc.max(0.0).sqrt();
                    for t in [-qb - root, -qb + root] {
                        if t >= from - ON && t <= to + ON {
                            surface(t, t);
                        }
                    }
                }
                Shape::Torus {
                    centre,
                    axis,
                    major,
                    minor,
                } => {
                    let Some((from, to)) = f.span(c, d, ON) else {
                        continue;
                    };
                    if !(to - from).is_finite() {
                        hidden(from, to, OTHER);
                        continue;
                    }
                    // how far outside the tube the point at the height t is
                    let off = |t: f64| {
                        let v = sub(add(c, mul(d, t)), centre);
                        let h = dot(v, axis);
                        let rho = dot(sub(v, mul(axis, h)), sub(v, mul(axis, h))).sqrt();
                        (rho - major).hypot(h) - minor
                    };
                    let steps = (((to - from) / (minor / 8.0)).ceil() as usize).clamp(16, 4096);
                    let at = |i: usize| from + (to - from) * i as f64 / steps as f64;
                    // a pass through the tube shorter than a step dips no deeper than this
                    let bend = if major - minor > ON { minor.min(major - minor) } else { minor };
                    let dip = (1e-3 * minor).max(((to - from) / steps as f64).powi(2) / (4.0 * bend));
                    let mut last = off(at(0));
                    for i in 0..=steps {
                        let now = off(at(i));
                        if now.abs() <= dip || (now > 0.0) != (last > 0.0) {
                            surface(at(i.saturating_sub(1)), at(i));
                        }
                        last = now;
                    }
                }
                _ if f.beside_oval(c, d) => {}
                _ => {
                    if let Some((from, to)) = f.span(c, d, ON) {
                        hidden(from, to, OTHER);
                    }
                }
            }
        }
        events.extend(blind);
        events.extend(edges);
        events.extend(maybe);
        events
    }

    /// What lies at `centre` just behind the plane through it across `direction` (unit), the
    /// way a hole of `radius` is drilled.
    pub fn start(&self, centre: V3, direction: V3, radius: f64) -> Start {
        let (c, d) = (centre, direction);
        let mut events = self.trace(c, d);
        // out of one body and into the next at the same height: out first
        events.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.order().cmp(&b.order())));
        // what hides the faces at the centre itself
        let hidden = events
            .iter()
            .filter(|e| e.from <= ON && e.to >= -ON)
            .find_map(|e| e.hides());
        // the faces the axis passes through at the centre
        let here: Vec<bool> = events
            .iter()
            .filter_map(|e| match e.meets {
                Meets::Through { into, .. } if e.from.abs() <= ON => Some(into),
                _ => None,
            })
            .collect();
        // material just behind the plane, and just before it
        let (behind, before) = match (hidden, here.first(), here.last()) {
            (None, Some(_), Some(&last)) => (Some(last), Some(false)),
            (None, ..) => {
                let both = self.material_at(c, d);
                (both, both)
            }
            (Some(_), ..) => (
                self.material_at(add(c, mul(d, NEAR)), d),
                self.material_at(sub(c, mul(d, NEAR)), mul(d, -1.0)),
            ),
        };
        let not_told = hidden.unwrap_or("the faces its axis passes do not tell where the material is");
        match (behind, before) {
            (Some(true), Some(false)) => return Start::Face,
            (Some(true), Some(true)) => return Start::Inside,
            (Some(false), _) => {}
            _ => return Start::Unknown(not_told),
        }
        // in the air: what the axis meets first behind the plane
        let reach = radius - 10.0 * ON;
        let beside = |until: f64| {
            reach > 0.0
                && self.faces.iter().any(|f| {
                    f.loops.iter().any(|l| {
                        (0..l.len()).any(|i| {
                            in_cylinder(l[i], l[(i + 1) % l.len()], c, d, reach, -ON, until)
                        })
                    }) || f.bulges_in(c, d, reach, -ON, until)
                })
        };
        let behind = events.iter().filter(|e| e.to > ON).collect::<Vec<_>>();
        for (i, e) in behind.iter().enumerate() {
            let e = *e;
            let hidden = Start::Hidden(e.from.max(0.0));
            match e.meets {
                Meets::Through { into: true, level } => {
                    return Start::Air {
                        enters: Some(e.from),
                        beside: !level || beside(e.from - ON),
                    }
                }
                Meets::Through { into: false, .. } => return Start::Unknown(not_told),
                // an edge: a way in when there is material right behind it and every face
                // that meets there is passed at that edge
                Meets::Edge { .. } => {
                    let level = behind[i..]
                        .iter()
                        .take_while(|o| o.from - e.from <= ON)
                        .all(|o| matches!(o.meets, Meets::Edge { level: true }));
                    match self.material_at(add(c, mul(d, e.from + NEAR)), d) {
                        Some(true) => {
                            return Start::Air {
                                enters: Some(e.from),
                                beside: !level || beside(e.from - ON),
                            }
                        }
                        // it touches the body there: what stands beside it is not followed
                        _ => return hidden,
                    }
                }
                // a face the axis runs in or along, or one that is not followed: whether
                // and where the axis enters there is not told, and it counts as beside
                Meets::Hidden(_) => return hidden,
                // the face may not be there: then the air goes on behind it
                Meets::Surface => {
                    if self.material_at(add(c, mul(d, e.to + NEAR)), d) != Some(false) {
                        return hidden;
                    }
                }
            }
        }
        Start::Air {
            enters: None,
            beside: beside(f64::INFINITY),
        }
    }

    /// How much air lies behind `at` along `direction` (unit) for a hole of `radius` whose
    /// walls end there, on a face that does not lie across it: asked just behind that point,
    /// on the axis and near the wall on four sides (the axis may run along an edge or a face
    /// there), infinite when nothing follows. An error says why it is not told, or that the
    /// body goes on right there.
    pub fn room(&self, at: V3, direction: V3, radius: f64) -> Result<f64, String> {
        // how far behind the walls the air is asked for, and the least room that counts
        const BEHIND: f64 = 1e-3;
        const LEAST: f64 = 1e-2;
        let least = (0..3).min_by(|&a, &b| direction[a].abs().total_cmp(&direction[b].abs()));
        let mut wish = [0.0; 3];
        wish[least.unwrap_or(0)] = 1.0;
        let u = unit(cross(direction, wish)).ok_or("its direction is not known")?;
        let v = cross(direction, u);
        let behind = add(at, mul(direction, BEHIND));
        let side = 0.9 * radius;
        let mut room: Option<f64> = None;
        let mut why = "its axis runs along a face of the body there";
        for by in [
            [0.0; 3],
            mul(u, side),
            mul(u, -side),
            mul(v, side),
            mul(v, -side),
        ] {
            let free = match self.start(add(behind, by), direction, radius - side) {
                Start::Air { enters: None, .. } => f64::INFINITY,
                Start::Air {
                    enters: Some(gap), ..
                }
                | Start::Hidden(gap) => gap,
                Start::Face | Start::Inside => {
                    return Err("the body goes on right behind that face".into())
                }
                Start::Unknown(reason) => {
                    why = reason;
                    continue;
                }
            };
            // a face it runs in or touches there tells nothing
            if free > LEAST {
                room = Some(room.map_or(free, |r| r.min(free)));
            }
        }
        room.ok_or_else(|| format!("what lies behind that face is not told: {why}"))
    }

    /// Whether the point `p` lies in the material of a body: by the faces a ray from it
    /// passes through, along `first`, against it or along another direction, the first of
    /// them that meets nothing that hides the answer. `None` when `p` lies on a face or an
    /// edge, or every ray is hidden.
    fn material_at(&self, p: V3, first: V3) -> Option<bool> {
        let skew = |x: f64, y: f64, z: f64| unit([x, y, z]).unwrap_or(first);
        let rays = [
            first,
            mul(first, -1.0),
            skew(0.36, 0.48, 0.8),
            skew(-0.48, 0.8, 0.36),
            skew(0.8, -0.36, -0.48),
            skew(-0.6, -0.64, 0.48),
            skew(0.28, -0.96, 0.1),
            skew(-0.9, 0.3, -0.31),
        ];
        'rays: for d in rays {
            let mut hits: Vec<(f64, bool)> = Vec::new();
            for e in self.trace(p, d) {
                match e.meets {
                    Meets::Edge { .. } | Meets::Hidden(_) | Meets::Surface if e.to >= -ON => {
                        continue 'rays
                    }
                    Meets::Edge { .. } | Meets::Hidden(_) | Meets::Surface => {}
                    // on a face: no ray tells
                    Meets::Through { .. } if e.from.abs() <= ON => return None,
                    Meets::Through { into, .. } if e.from > 0.0 => hits.push((e.from, into)),
                    Meets::Through { .. } => {}
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if hits.windows(2).all(|w| w[0].1 != w[1].1) && hits.last().is_none_or(|h| !h.1) {
                return Some(hits.first().is_some_and(|h| !h.1));
            }
        }
        // every ray passes a face somewhere that is not followed: what each meets first tells
        // as much when that is a face it goes through, if no two rays contradict each other
        let mut said = None;
        for d in rays {
            let mut ahead = self.trace(p, d);
            ahead.retain(|e| e.to >= -ON);
            ahead.sort_by(|a, b| a.from.total_cmp(&b.from));
            let Some(Event {
                meets: Meets::Through { into, .. },
                from,
                ..
            }) = ahead.first()
            else {
                continue;
            };
            if *from <= ON || ahead.get(1).is_some_and(|e| e.from <= from + ON) {
                continue;
            }
            if said == Some(*into) {
                return None;
            }
            said = Some(!into);
        }
        said
    }
}

/// How far behind `centre` along `direction` (unit) the walls of a hole of `radius` about
/// that axis end in the `solids`: the farthest of their edges, each asked at its ends and
/// three points between. `None` when there is no such wall, or none behind the centre.
pub fn wall_end(solids: &[Solid], centre: V3, direction: V3, radius: f64) -> Option<f64> {
    const SAME: f64 = 1e-5;
    let mut end = 0.0f64;
    for s in solids {
        for f in &s.faces {
            let Some(Surface::Cone {
                centre: at,
                axis,
                radius: wall,
                sine,
                ..
            }) = s.surfaces.get(f.surface)
            else {
                continue;
            };
            let off = sub(*at, centre);
            let off = sub(off, mul(direction, dot(off, direction)));
            if *sine != 0.0
                || !unit(*axis).is_some_and(|a| dot(a, direction).abs() > 1.0 - ALONG)
                || dot(off, off).sqrt() > SAME
                || (wall.abs() - radius).abs() > SAME
            {
                continue;
            }
            for l in &f.loops {
                let Loop::Edges(edges) = l else { continue };
                for &(e, _) in edges {
                    let ends = [s.points[s.edges[e].start], s.points[s.edges[e].end]];
                    for p in ends.iter().chain(&s.inner[e]) {
                        end = end.max(dot(sub(*p, centre), direction));
                    }
                }
            }
        }
    }
    (end > SAME).then_some(end)
}

/// Whether the `solids` already have the whole drill point of a hole hollowed out: a round cone
/// that narrows from a full circle of `radius` about `end` to its tip `long` further along
/// `direction` (unit), with its material outside.
pub fn drill_point(solids: &[Solid], end: V3, direction: V3, radius: f64, long: f64) -> bool {
    const SAME: f64 = 1e-5;
    let near = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt() <= SAME;
    let tip = add(end, mul(direction, long));
    solids.iter().any(|s| {
        s.faces.iter().any(|f| {
            let Some(Surface::Cone {
                axis,
                ratio,
                sine,
                cosine,
                ..
            }) = s.surfaces.get(f.surface)
            else {
                return false;
            };
            if *sine == 0.0
                || (ratio - 1.0).abs() > 1e-12
                || f.forward != (*cosine < 0.0)
                || !unit(*axis).is_some_and(|a| dot(a, direction).abs() > 1.0 - ALONG)
            {
                return false;
            }
            let at_tip = f.loops.iter().any(|l| match l {
                Loop::Vertex(v) => s.points.get(*v).is_some_and(|p| near(*p, tip)),
                Loop::Edges(uses) => uses
                    .iter()
                    .filter_map(|(e, _)| s.edges.get(*e))
                    .any(|e| near(s.points[e.start], tip) || near(s.points[e.end], tip)),
            });
            // the full circle it starts with, as the one edge of a loop
            at_tip
                && f.loops.iter().any(|l| {
                    let Loop::Edges(uses) = l else { return false };
                    uses.iter().filter_map(|(e, _)| s.edges.get(*e)).any(|e| {
                        e.start == e.end
                            && matches!(s.curves.get(e.curve),
                                Some(crate::brep::Curve::Ellipse { centre, radius: r, ratio, .. })
                                    if near(*centre, end)
                                        && (r - radius).abs() <= SAME
                                        && (ratio - 1.0).abs() < 1e-12)
                    })
                })
        })
    })
}

/// Whether a point of the chord from `p0` to `p1` lies nearer than `radius` to the line
/// through `c` along `d` at a height from `low` to `high` along it.
fn in_cylinder(p0: V3, p1: V3, c: V3, d: V3, radius: f64, low: f64, high: f64) -> bool {
    let (a, b) = (sub(p0, c), sub(p1, p0));
    let (ha, hb) = (dot(a, d), dot(b, d));
    let (ar, br) = (sub(a, mul(d, ha)), sub(b, mul(d, hb)));
    let (mut from, mut to) = (0.0f64, 1.0f64);
    // |ar + s br|² < radius²
    let (qa, qb, qc) = (dot(br, br), dot(ar, br), dot(ar, ar) - radius * radius);
    if qa < 1e-24 {
        if qc >= 0.0 {
            return false;
        }
    } else {
        let disc = qb * qb - qa * qc;
        if disc <= 0.0 {
            return false;
        }
        let root = disc.sqrt();
        from = from.max((-qb - root) / qa);
        to = to.min((-qb + root) / qa);
    }
    // low <= ha + s hb <= high
    if hb.abs() < 1e-12 {
        if ha < low || ha > high {
            return false;
        }
    } else {
        let (x, y) = ((low - ha) / hb, (high - ha) / hb);
        from = from.max(x.min(y));
        to = to.min(x.max(y));
    }
    from <= to
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::brep::{Curve, Edge, Face};
    use std::collections::HashMap;

    /// A body of flat faces: each a ring of corners, counter-clockwise seen from outside.
    fn flat(points: &[V3], rings: &[&[usize]]) -> Solid {
        let mut s = Solid {
            points: points.to_vec(),
            ..Default::default()
        };
        let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
        for ring in rings {
            let mut uses = Vec::new();
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let key = (a.min(b), a.max(b));
                let e = *edges.entry(key).or_insert_with(|| {
                    let (from, to) = (s.points[key.0], s.points[key.1]);
                    s.curves.push(Curve::Line {
                        origin: from,
                        direction: unit(sub(to, from)).unwrap(),
                    });
                    s.edges.push(Edge {
                        start: key.0,
                        end: key.1,
                        curve: s.curves.len() - 1,
                        forward: true,
                    });
                    let at = |k: f64| add(from, mul(sub(to, from), k));
                    s.inner.push([at(0.25), at(0.5), at(0.75)]);
                    s.edges.len() - 1
                });
                uses.push((e, a == key.0));
            }
            let (p, q, r) = (points[ring[0]], points[ring[1]], points[ring[2]]);
            s.surfaces.push(Surface::Plane {
                origin: p,
                normal: unit(cross(sub(q, p), sub(r, q))).unwrap(),
                u: unit(sub(q, p)).unwrap(),
            });
            s.faces.push(Face {
                surface: s.surfaces.len() - 1,
                forward: true,
                loops: vec![Loop::Edges(uses)],
                blends: Vec::new(),
                made: Vec::new(),
                matched: Vec::new(),
            });
        }
        s.solids.push((0..s.faces.len()).collect());
        s
    }

    /// A block 20 x 20 x 7 whose half from x = 10 on is lowered to z = 3.
    pub(crate) fn stepped() -> Solid {
        let mut points = Vec::new();
        for y in [0.0, 20.0] {
            points.extend([
                [0.0, y, 0.0],
                [20.0, y, 0.0],
                [20.0, y, 3.0],
                [10.0, y, 3.0],
                [10.0, y, 7.0],
                [0.0, y, 7.0],
            ]);
        }
        flat(
            &points,
            &[
                &[0, 1, 2, 3, 4, 5],
                &[11, 10, 9, 8, 7, 6],
                &[0, 6, 7, 1],
                &[1, 7, 8, 2],
                &[2, 8, 9, 3],
                &[3, 9, 10, 4],
                &[4, 10, 11, 5],
                &[5, 11, 6, 0],
            ],
        )
    }

    #[test]
    fn the_air_behind_the_face_a_hole_ends_at() {
        let body = Bodies::of(&[stepped()]);
        let (down, right) = ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
        // over the low half: 4 of air, or none when the hole reaches over the step
        let free = body.room([15.0, 10.0, 7.0], down, 2.0).unwrap();
        assert!((free - 4.0).abs() < 2e-3, "{free}");
        assert_eq!(
            body.room([11.0, 10.0, 7.0], down, 2.0),
            Err("the body goes on right behind that face".into())
        );
        // through the upright face from inside: nothing follows
        assert_eq!(
            body.room([10.0, 10.0, 5.0], right, 1.0),
            Ok(f64::INFINITY)
        );
        // it leaves by the upright face with its lower half in the material
        assert!(body.room([10.0, 10.0, 3.0], right, 1.0).is_err());
    }

    #[test]
    fn the_walls_of_a_hole_end_at_their_farthest_edge() {
        let mut s = stepped();
        s.surfaces.push(Surface::Cone {
            centre: [5.0, 10.0, 2.0],
            axis: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 2.0,
            ratio: 1.0,
            sine: 0.0,
            cosine: 1.0,
        });
        // its edges: those of the block's left side, 0 to 7 high
        let loops = s.faces[7].loops.clone();
        s.faces.push(Face {
            surface: s.surfaces.len() - 1,
            forward: false,
            loops,
            blends: Vec::new(),
            made: Vec::new(),
            matched: Vec::new(),
        });
        let (top, down) = ([5.0, 10.0, 7.0], [0.0, 0.0, -1.0]);
        let solids = [s];
        assert_eq!(wall_end(&solids, top, down, 2.0), Some(7.0));
        // another radius, another axis, or walls before the plane only
        assert_eq!(wall_end(&solids, top, down, 2.1), None);
        assert_eq!(wall_end(&solids, [5.0, 11.0, 7.0], down, 2.0), None);
        assert_eq!(wall_end(&solids, top, [0.0, 0.0, 1.0], 2.0), None);
    }

    #[test]
    fn a_centre_on_a_face_or_in_the_body_has_material_behind_the_plane() {
        let body = Bodies::of(&[stepped()]);
        let down = [0.0, 0.0, -1.0];
        // on the tall half's top, also where the hole reaches over the step
        assert_eq!(body.start([5.0, 10.0, 7.0], down, 2.0), Start::Face);
        assert_eq!(body.start([9.0, 10.0, 7.0], down, 2.0), Start::Face);
        // a plane through the material
        assert_eq!(body.start([5.0, 10.0, 4.0], down, 2.0), Start::Inside);
        // from below, upwards
        assert_eq!(
            body.start([15.0, 10.0, 0.0], [0.0, 0.0, 1.0], 2.0),
            Start::Face
        );
    }

    #[test]
    fn a_centre_over_a_lower_step_is_in_the_air() {
        let body = Bodies::of(&[stepped()]);
        let down = [0.0, 0.0, -1.0];
        assert_eq!(
            body.start([15.0, 10.0, 7.0], down, 2.0),
            Start::Air {
                enters: Some(4.0),
                beside: false
            }
        );
        // the tall half reaches into the hole's cylinder
        assert_eq!(
            body.start([11.0, 10.0, 7.0], down, 2.0),
            Start::Air {
                enters: Some(4.0),
                beside: true
            }
        );
        // beside the body: the axis never enters it
        assert_eq!(
            body.start([21.0, 10.0, 7.0], down, 2.0),
            Start::Air {
                enters: None,
                beside: true
            }
        );
        assert_eq!(
            body.start([25.0, 10.0, 7.0], down, 2.0),
            Start::Air {
                enters: None,
                beside: false
            }
        );
        // drilled away from the body
        assert_eq!(
            body.start([5.0, 10.0, 7.0], [0.0, 0.0, 1.0], 2.0),
            Start::Air {
                enters: None,
                beside: false
            }
        );
    }

    /// A round bar of radius 10 along x, from x = 0 to 60.
    fn bar() -> Solid {
        let mut s = Solid::default();
        let x = [1.0, 0.0, 0.0];
        let mut rims = Vec::new();
        for (at, out) in [(0.0, -1.0), (60.0, 1.0)] {
            s.points.push([at, 0.0, 10.0]);
            s.curves.push(Curve::Ellipse {
                centre: [at, 0.0, 0.0],
                normal: x,
                major: [0.0, 0.0, 1.0],
                radius: 10.0,
                ratio: 1.0,
            });
            let v = s.points.len() - 1;
            s.edges.push(Edge {
                start: v,
                end: v,
                curve: s.curves.len() - 1,
                forward: true,
            });
            s.inner
                .push([[at, -10.0, 0.0], [at, 0.0, -10.0], [at, 10.0, 0.0]]);
            let e = s.edges.len() - 1;
            rims.push(e);
            s.surfaces.push(Surface::Plane {
                origin: [at, 0.0, 0.0],
                normal: [out, 0.0, 0.0],
                u: [0.0, 1.0, 0.0],
            });
            s.faces.push(Face {
                surface: s.surfaces.len() - 1,
                forward: true,
                loops: vec![Loop::Edges(vec![(e, out > 0.0)])],
                blends: Vec::new(),
                made: Vec::new(),
                matched: Vec::new(),
            });
        }
        s.surfaces.push(Surface::Cone {
            centre: [0.0; 3],
            axis: x,
            major: [0.0, 0.0, 1.0],
            radius: 10.0,
            ratio: 1.0,
            sine: 0.0,
            cosine: 1.0,
        });
        s.faces.push(Face {
            surface: s.surfaces.len() - 1,
            forward: true,
            loops: vec![
                Loop::Edges(vec![(rims[0], true)]),
                Loop::Edges(vec![(rims[1], false)]),
            ],
            blends: Vec::new(),
            made: Vec::new(),
            matched: Vec::new(),
        });
        s.solids.push(vec![0, 1, 2]);
        s
    }

    #[test]
    fn a_round_face_is_a_way_in_and_beside_its_top_line_rises_beside_the_axis() {
        let body = Bodies::of(&[bar()]);
        let down = [0.0, 0.0, -1.0];
        // the plane touches the bar at the centre
        assert_eq!(body.start([30.0, 0.0, 10.0], down, 2.0), Start::Face);
        // the plane through the bar's axis
        assert_eq!(body.start([30.0, 0.0, 0.0], down, 2.0), Start::Inside);
        // above the top line: the face falls away on both sides
        let Start::Air { enters, beside } = body.start([30.0, 0.0, 14.0], down, 2.0) else {
            panic!("not in the air");
        };
        assert!((enters.unwrap() - 4.0).abs() < 1e-9 && !beside);
        // beside the top line
        let Start::Air { enters, beside } = body.start([30.0, 6.0, 14.0], down, 2.0) else {
            panic!("not in the air");
        };
        assert!((enters.unwrap() - 6.0).abs() < 1e-9 && beside);
        // along the bar, beside it: never in; along it, in its wall: it enters where the
        // wall begins, with the bar beside it
        assert_eq!(
            body.start([-5.0, 0.0, 12.0], [1.0, 0.0, 0.0], 1.0),
            Start::Air {
                enters: None,
                beside: false
            }
        );
        assert_eq!(
            body.start([-5.0, 0.0, 10.0], [1.0, 0.0, 0.0], 1.0),
            Start::Hidden(5.0)
        );
    }

    #[test]
    fn what_hides_the_material_far_from_the_centre_does_not_hide_the_start() {
        let body = Bodies::of(&[stepped()]);
        let down = [0.0, 0.0, -1.0];
        // the axis of the step's wall, the plane below the body: the hole runs away from it
        assert_eq!(
            body.start([10.0, 10.0, -3.0], down, 2.0),
            Start::Air {
                enters: None,
                beside: false
            }
        );
        // the same axis from above the body: the edge is the first thing it meets
        assert_eq!(
            body.start([10.0, 10.0, 12.0], down, 2.0),
            Start::Hidden(5.0)
        );
    }

    #[test]
    fn the_inside_of_a_round_face_beside_the_axis_counts() {
        // the bar lies beside the axis of a hole that enters a plate below it
        let mut plate_points = Vec::new();
        for z in [-20.0, -12.0] {
            plate_points.extend([
                [0.0, -30.0, z],
                [60.0, -30.0, z],
                [60.0, 30.0, z],
                [0.0, 30.0, z],
            ]);
        }
        let plate = flat(
            &plate_points,
            &[
                &[3, 2, 1, 0],
                &[4, 5, 6, 7],
                &[0, 1, 5, 4],
                &[1, 2, 6, 5],
                &[2, 3, 7, 6],
                &[3, 0, 4, 7],
            ],
        );
        let body = Bodies::of(&[bar(), plate]);
        let down = [0.0, 0.0, -1.0];
        // 11 beside the bar's axis: the bar (radius 10) reaches into a hole of radius 2
        let Start::Air { enters, beside } = body.start([30.0, 11.0, 14.0], down, 2.0) else {
            panic!("not in the air");
        };
        assert!((enters.unwrap() - 26.0).abs() < 1e-9 && beside);
        // 13 beside it: it does not
        assert_eq!(
            body.start([30.0, 13.0, 14.0], down, 2.0),
            Start::Air {
                enters: Some(26.0),
                beside: false
            }
        );
    }

    #[test]
    fn a_drill_point_the_body_has_already() {
        // the cone from a circle of radius 2 at z 5 down to its tip at z 3, material outside
        let mut s = Solid {
            points: vec![[2.0, 0.0, 5.0], [0.0, 0.0, 3.0]],
            ..Solid::default()
        };
        s.curves.push(Curve::Ellipse {
            centre: [0.0, 0.0, 5.0],
            normal: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 2.0,
            ratio: 1.0,
        });
        s.edges.push(Edge {
            start: 0,
            end: 0,
            curve: 0,
            forward: true,
        });
        let half = std::f64::consts::FRAC_1_SQRT_2;
        s.surfaces.push(Surface::Cone {
            centre: [0.0, 0.0, 5.0],
            axis: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 2.0,
            ratio: 1.0,
            sine: half,
            cosine: half,
        });
        s.faces.push(Face {
            surface: 0,
            forward: false,
            loops: vec![Loop::Edges(vec![(0, true)]), Loop::Vertex(1)],
            blends: Vec::new(),
            made: Vec::new(),
            matched: Vec::new(),
        });
        let (end, down) = ([0.0, 0.0, 5.0], [0.0, 0.0, -1.0]);
        let there = |s: &Solid, r, long| drill_point(std::slice::from_ref(s), end, down, r, long);
        assert!(there(&s, 2.0, 2.0));
        // another angle, another diameter, another end
        assert!(!there(&s, 2.0, 1.5));
        assert!(!there(&s, 1.5, 2.0));
        assert!(!drill_point(&[s.clone()], [0.0, 0.0, 5.5], down, 2.0, 2.5));
        // the same cone as the outside of a body is no hole
        s.faces[0].forward = true;
        assert!(!there(&s, 2.0, 2.0));
    }

    #[test]
    fn an_axis_along_an_elliptical_cylinder_passes_beside_it() {
        // the bar flattened to half its width: half axes 10 (z) and 5 (y)
        let mut s = bar();
        for c in &mut s.curves {
            if let Curve::Ellipse { ratio, .. } = c {
                *ratio = 0.5;
            }
        }
        for f in &mut s.surfaces {
            if let Surface::Cone { ratio, .. } = f {
                *ratio = 0.5;
            }
        }
        let body = Bodies::of(&[s]);
        let along = [1.0, 0.0, 0.0];
        assert_eq!(body.start([0.0, 0.0, 7.0], along, 1.0), Start::Face);
        assert_eq!(body.material_at([-5.0, 0.0, 7.0], along), Some(false));
        // beside the body, within the box of its edges only when it is round
        assert_eq!(body.material_at([30.0, 7.0, 0.0], along), Some(false));
        // on the surface itself the face is not followed
        assert_eq!(body.material_at([30.0, 5.0, 0.0], along), None);
    }

    #[test]
    fn a_centre_on_an_edge_is_not_told() {
        let body = Bodies::of(&[stepped()]);
        let down = [0.0, 0.0, -1.0];
        assert!(matches!(
            body.start([10.0, 10.0, 7.0], down, 2.0),
            Start::Unknown(_)
        ));
        assert!(matches!(
            body.start([0.0, 10.0, 7.0], down, 2.0),
            Start::Unknown(_)
        ));
    }
}
