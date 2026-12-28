//! The planar faces of a solid held as STEP text, for a point SolidCraft can pick on one of them.
//!
//! A changed solid (`assembly_design::ChangedSolid`) is kept as the STEP text the design imports,
//! without the names of the part's faces: a constraint's planar side finds its face there by the
//! plane it lies on (docs/inventor/MAPPING.md "Assemblies: the changed solid placed").

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::brep::{Curve, Named, NamedEdge, NamedFace, Surface};
use crate::constraints::{angle, inside_plane_face, ANGLE, LENGTH};
use crate::geom::{add, cross, dot, mul, sub, unit, V3};

/// The entities of a STEP text by number: the type and what stands in its brackets.
struct Entities<'a>(HashMap<usize, (&'a str, &'a str)>);

impl<'a> Entities<'a> {
    fn read(text: &'a str) -> Self {
        let mut all = HashMap::new();
        for entity in text.split(';') {
            let Some((number, rest)) = entity
                .trim()
                .strip_prefix('#')
                .and_then(|e| e.split_once('='))
            else {
                continue;
            };
            if let (Ok(n), Some((kind, args))) = (number.trim().parse(), rest.split_once('(')) {
                all.insert(n, (kind.trim(), args));
            }
        }
        Entities(all)
    }

    /// What stands in the brackets of `n`, when it is of one of these types.
    fn args(&self, n: usize, kinds: &[&str]) -> Option<&'a str> {
        let (kind, args) = self.0.get(&n)?;
        kinds.contains(kind).then_some(*args)
    }

    /// The entities `n` names, in order.
    fn refs(&self, n: usize, kinds: &[&str]) -> Option<Vec<usize>> {
        Some(refs(self.args(n, kinds)?))
    }

    fn triple(&self, n: usize, kind: &str) -> Option<V3> {
        let args = self.args(n, &[kind])?;
        let list = &args[args.rfind('(')? + 1..];
        let mut v = list[..list.find(')')?]
            .split(',')
            .map(|x| x.trim().parse::<f64>());
        Some([v.next()?.ok()?, v.next()?.ok()?, v.next()?.ok()?])
    }

    /// The origin and the z direction of a placement.
    fn axis(&self, n: usize) -> Option<(V3, V3)> {
        let r = self.refs(n, &["AXIS2_PLACEMENT_3D"])?;
        let z = self.triple(*r.get(1)?, "DIRECTION")?;
        Some((self.triple(*r.first()?, "CARTESIAN_POINT")?, unit(z)?))
    }

    fn vertex(&self, n: usize) -> Option<V3> {
        let r = self.refs(n, &["VERTEX_POINT"])?;
        self.triple(*r.first()?, "CARTESIAN_POINT")
    }

    /// A straight line or a circle; another curve is `None`, and a face with one gives no point.
    fn curve(&self, n: usize) -> Option<Curve> {
        let n = match self.refs(n, &["SURFACE_CURVE", "SEAM_CURVE"]) {
            Some(r) => *r.first()?,
            None => n,
        };
        if let Some(r) = self.refs(n, &["LINE"]) {
            let vector = self.refs(*r.get(1)?, &["VECTOR"])?;
            return Some(Curve::Line {
                origin: self.triple(*r.first()?, "CARTESIAN_POINT")?,
                direction: unit(self.triple(*vector.first()?, "DIRECTION")?)?,
            });
        }
        let args = self.args(n, &["CIRCLE"])?;
        let (centre, normal) = self.axis(*refs(args).first()?)?;
        let radius = args.rsplit(',').next()?.trim_end_matches(')').trim();
        Some(Curve::Ellipse {
            centre,
            normal,
            major: normal,
            radius: radius.parse().ok()?,
            ratio: 1.0,
        })
    }

    /// The edge, a part of a circle as the straight pieces [`pieces`] gives.
    fn edge(&self, n: usize) -> Option<Vec<NamedEdge>> {
        let args = self.args(n, &["EDGE_CURVE"])?;
        let r = refs(args);
        let (a, b) = (self.vertex(*r.first()?)?, self.vertex(*r.get(1)?)?);
        let curve = self.curve(*r.get(2)?);
        if let Some(Curve::Ellipse { centre, normal, .. }) = &curve {
            if length(sub(a, b)) > LENGTH {
                return Some(pieces(a, b, *centre, *normal, same_sense(args)));
            }
        }
        let ends = Some((a, b));
        Some(vec![NamedEdge { ends, curve }])
    }
}

/// The flag at the end of an entity's brackets.
fn same_sense(args: &str) -> bool {
    args.trim_end().trim_end_matches(')').ends_with(".T.")
}

fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// The arc about `centre` from `a` to `b`, turning about `normal` (`forward`) or against it, as
/// straight pieces no more than 0.01 mm off it (at most 512).
fn pieces(a: V3, b: V3, centre: V3, normal: V3, forward: bool) -> Vec<NamedEdge> {
    let normal = mul(normal, if forward { 1.0 } else { -1.0 });
    let (x, end) = (sub(a, centre), sub(b, centre));
    let y = cross(normal, x);
    let turn = dot(end, y).atan2(dot(end, x)).rem_euclid(TAU);
    let step = 2.0 * (1.0 - 0.01 / length(x).max(0.02)).acos();
    let count = (turn / step).ceil().clamp(1.0, 512.0) as usize;
    let at = |i: usize| match i {
        0 => a,
        i if i == count => b,
        i => {
            let t = turn * i as f64 / count as f64;
            add(centre, add(mul(x, t.cos()), mul(y, t.sin())))
        }
    };
    (0..count)
        .map(|i| NamedEdge {
            curve: unit(sub(at(i + 1), at(i))).map(|direction| Curve::Line {
                origin: at(i),
                direction,
            }),
            ends: Some((at(i), at(i + 1))),
        })
        .collect()
}

fn refs(args: &str) -> Vec<usize> {
    args.split('#')
        .skip(1)
        .filter_map(|p| {
            let end = p.find(|c: char| !c.is_ascii_digit()).unwrap_or(p.len());
            p[..end].parse().ok()
        })
        .collect()
}

/// The planar faces of `step` with the edges around them; a face that does not read is not
/// there.
pub fn planar_faces(step: &str) -> Named {
    let all = Entities::read(step);
    let mut named = Named::default();
    let mut numbers: Vec<usize> = all.0.keys().copied().collect();
    numbers.sort_unstable();
    for n in numbers {
        let Some(args) = all.args(n, &["ADVANCED_FACE"]) else {
            continue;
        };
        let face = || {
            let mut bounds = refs(args);
            let plane = all.refs(bounds.pop()?, &["PLANE"])?;
            let (origin, normal) = all.axis(*plane.first()?)?;
            let mut edges = Vec::new();
            for b in bounds {
                let l = all.refs(b, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
                for o in all.refs(*l.first()?, &["EDGE_LOOP"])? {
                    let e = *all.refs(o, &["ORIENTED_EDGE"])?.first()?;
                    edges.extend(all.edge(e)?);
                }
            }
            Some((origin, normal, same_sense(args), edges))
        };
        if let Some((origin, normal, forward, edges)) = face() {
            let first = named.edges.len();
            named.faces.push(NamedFace {
                names: Vec::new(),
                surface: Some(Surface::Plane {
                    origin,
                    normal,
                    u: normal,
                }),
                forward,
                edges: (first..first + edges.len()).collect(),
            });
            named
                .edges
                .extend(edges.into_iter().enumerate().map(|(i, e)| (first + i, e)));
        }
    }
    named
}

/// A point inside a face of `faces` that lies on the plane through `at` and looks along
/// `normal`: `at` itself when it is inside one, else the nearest that is found.
pub fn point_on(faces: &Named, at: V3, normal: V3) -> Option<V3> {
    let far = |p: V3| dot(sub(p, at), sub(p, at));
    (0..faces.faces.len())
        .filter_map(|f| {
            let face = &faces.faces[f];
            let Some(Surface::Plane {
                origin, normal: n, ..
            }) = face.surface
            else {
                return None;
            };
            let out = mul(n, if face.forward { 1.0 } else { -1.0 });
            if angle(out, normal) > ANGLE || dot(sub(origin, at), normal).abs() > LENGTH {
                return None;
            }
            inside_plane_face(faces, f, at, normal, &|_| None).ok()
        })
        .min_by(|a, b| far(*a).total_cmp(&far(*b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square plate of 40 in the plane z = 15 with a round pocket (radius 6, 5 deep) at its
    /// middle: the plate's top face and the pocket's floor, as STEP writes them (an edge's curve
    /// alone or in a SURFACE_CURVE, a plane that looks the other way with the face reversed).
    fn plate() -> String {
        let mut text = String::from("ISO-10303-21;\nDATA;\n#1=DIRECTION('',(0.,0.,1.));\n#2=DIRECTION('',(1.,0.,0.));\n#3=DIRECTION('',(0.,0.,-1.));\n");
        let corners = [(-20, -20), (20, -20), (20, 20), (-20, 20)];
        for (i, (x, y)) in corners.iter().enumerate() {
            let (p, q) = (10 + i, 20 + i);
            text += &format!(
                "#{p}=CARTESIAN_POINT('',({x}.,{y}.,15.));\n#{q}=VERTEX_POINT('',#{p});\n"
            );
        }
        for i in 0..4 {
            let (line, edge, on) = (30 + i, 40 + i, 50 + i);
            let (a, b) = (20 + i, 20 + (i + 1) % 4);
            // the direction is not looked at by the search for a point
            text += &format!("#{line}=LINE('',#{},#60);\n#{edge}=EDGE_CURVE('',#{a},#{b},#{line},.T.);\n#{on}=ORIENTED_EDGE('',*,*,#{edge},.T.);\n", 10 + i);
        }
        text += "#60=VECTOR('',#2,1.);\n#61=EDGE_LOOP('',(#50,#51,#52,#53));\n#62=FACE_OUTER_BOUND('',#61,.T.);\n";
        for (at, z) in [(70, 15), (80, 10)] {
            let n = |k: usize| at + k;
            text += &format!("#{}=CARTESIAN_POINT('',(0.,0.,{z}.));\n#{}=AXIS2_PLACEMENT_3D('',#{},#1,#2);\n#{}=CIRCLE('',#{},6.);\n#{}=SURFACE_CURVE('',#{},(#999),.CURVE_3D.);\n#{}=CARTESIAN_POINT('',(6.,0.,{z}.));\n#{}=VERTEX_POINT('',#{});\n#{}=EDGE_CURVE('',#{},#{},#{},.T.);\n#{}=ORIENTED_EDGE('',*,*,#{},.T.);\n#{}=EDGE_LOOP('',(#{}));\n", n(0), n(1), n(0), n(2), n(1), n(3), n(2), n(4), n(5), n(4), n(6), n(5), n(5), n(3), n(7), n(6), n(8), n(7));
        }
        text += "#90=FACE_BOUND('',#78,.T.);\n#91=AXIS2_PLACEMENT_3D('',#70,#3,#2);\n#92=PLANE('',#91);\n#93=ADVANCED_FACE('',(#62,#90),#92,.F.);\n";
        text += "#94=FACE_OUTER_BOUND('',#88,.T.);\n#95=PLANE('',#81);\n#96=ADVANCED_FACE('',(#94),#95,.T.);\nENDSEC;\n";
        text
    }

    #[test]
    fn an_arc_is_followed_the_way_its_edge_runs() {
        let up = [0.0, 0.0, 1.0];
        let (a, b) = ([10.0, 0.0, 0.0], [0.0, 10.0, 0.0]);
        for (forward, longest) in [(true, 0.25), (false, 0.75)] {
            let all = pieces(a, b, [0.0; 3], up, forward);
            let long: f64 = all
                .iter()
                .filter_map(|e| e.ends.map(|(p, q)| length(sub(p, q))))
                .sum();
            assert!((long / (10.0 * TAU) - longest).abs() < 1e-3, "{long}");
            assert_eq!(all.first().and_then(|e| e.ends).map(|e| e.0), Some(a));
            assert_eq!(all.last().and_then(|e| e.ends).map(|e| e.1), Some(b));
        }
    }

    #[test]
    fn a_pick_where_the_face_is_cut_away_moves_into_the_face_and_another_stays() {
        let faces = planar_faces(&plate());
        assert_eq!(faces.faces.len(), 2);
        let up = [0.0, 0.0, 1.0];
        // inside the face: the point itself; in the pocket: a point of the face around it
        assert_eq!(
            point_on(&faces, [12.0, 3.0, 15.0], up),
            Some([12.0, 3.0, 15.0])
        );
        let p = point_on(&faces, [1.0, 2.0, 15.0], up).expect("the face is there");
        assert!(
            (p[2] - 15.0).abs() < 1e-9 && p[0].hypot(p[1]) > 6.0,
            "{p:?}"
        );
        assert!(p[0].abs() < 20.0 && p[1].abs() < 20.0, "{p:?}");
        // the pocket's floor is found on its own plane
        assert_eq!(
            point_on(&faces, [1.0, 2.0, 10.0], up),
            Some([1.0, 2.0, 10.0])
        );
        // no face on the plane, or one that looks the other way: nothing
        assert_eq!(point_on(&faces, [1.0, 2.0, 14.0], up), None);
        assert_eq!(point_on(&faces, [12.0, 3.0, 15.0], [0.0, 0.0, -1.0]), None);
    }
}
