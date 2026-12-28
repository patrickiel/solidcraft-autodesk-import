//! How a `Face Draft` turns a face, told from the face as the file has it before and after the
//! feature (docs/inventor/FORMAT.md "Face Draft", docs/inventor/MAPPING.md "Face Draft").

use crate::brep::Surface;
use crate::geom::{add, cross, dot, mul, sub, unit, V3};

/// How far from one another two directions of length one may be and still count as the same.
const SAME: f64 = 1e-6;
/// The same for two places, mm.
const PLACE: f64 = 1e-5;

/// One face of a draft.
#[derive(Debug, Clone, PartialEq)]
pub struct Turned {
    /// Where the face keeps its place: how far along the pull direction the plane across that
    /// direction lies which it meets in the same line or circle before and after, mm.
    pub height: f64,
    /// The angle of the face's outward normal over a plane across the pull direction, before
    /// and after, radians.
    pub before: f64,
    pub after: f64,
    /// The pull direction laid into the face as it is before.
    pub pull: V3,
}

/// How a face turns from the surface it has `before` to the one it has `after`, each with
/// whether the face looks the way of its surface. `along` is the pull direction, of length
/// one. `None` for a plane across that direction that stays: the plane a draft starts from is
/// picked with its faces.
pub fn turned(
    before: (&Surface, bool),
    after: (&Surface, bool),
    along: V3,
) -> Result<Option<Turned>, &'static str> {
    let over = |normal: V3| dot(normal, along).clamp(-1.0, 1.0).asin();
    let outward = |n: V3, forward: bool| if forward { n } else { mul(n, -1.0) };
    let small = |v: V3| dot(v, v).sqrt() < SAME;
    match (before, after) {
        (
            (&Surface::Plane { origin, normal, .. }, forward),
            (
                &Surface::Plane {
                    origin: to,
                    normal: leaned,
                    ..
                },
                still,
            ),
        ) => {
            let (n, m) = (outward(normal, forward), outward(leaned, still));
            let line = cross(n, m);
            if small(line) {
                return if small(cross(n, along)) && dot(sub(to, origin), n).abs() < PLACE {
                    Ok(None)
                } else {
                    Err("it leaves one of its faces at the angle it had")
                };
            }
            let line = unit(line).ok_or("the line a face turns about could not be worked out")?;
            if dot(line, along).abs() > SAME {
                return Err(
                    "one of its faces turns about a line that is not across the pull direction",
                );
            }
            let pull = sub(along, mul(n, dot(along, n)));
            if small(pull) {
                return Err("one of its faces lies across the pull direction");
            }
            // in the face, across the line, to where the face is afterwards
            let way = cross(line, n);
            let p = add(origin, mul(way, dot(sub(to, origin), m) / dot(way, m)));
            Ok(Some(Turned {
                height: dot(p, along),
                before: over(n),
                after: over(m),
                pull: unit(pull).ok_or("one of its faces lies across the pull direction")?,
            }))
        }
        (
            (
                &Surface::Cone {
                    centre,
                    axis,
                    radius,
                    ratio,
                    sine,
                    ..
                },
                _,
            ),
            (
                &Surface::Cone {
                    centre: to,
                    axis: along_cone,
                    radius: wide,
                    ratio: round,
                    sine: opening,
                    cosine,
                    ..
                },
                still,
            ),
        ) => {
            if sine.abs() > SAME {
                return Err("one of its faces is a cone already, and no file seen shows what a draft makes of one");
            }
            if (ratio - 1.0).abs() > SAME || (round - 1.0).abs() > SAME {
                return Err("one of its faces is not round");
            }
            if opening.abs() < SAME {
                return Err("it leaves one of its faces at the angle it had");
            }
            let beside = sub(to, centre);
            let beside = sub(beside, mul(axis, dot(beside, axis)));
            if !small(cross(axis, along))
                || !small(cross(along_cone, along))
                || dot(beside, beside).sqrt() > PLACE
            {
                return Err("a round face does not keep its axis along the pull direction");
            }
            // how much the radius grows for each mm along the cone's axis
            let slope = opening / cosine;
            let way = dot(along_cone, along);
            let looks = if still == (cosine > 0.0) { 1.0 } else { -1.0 };
            Ok(Some(Turned {
                height: dot(to, along) + (radius - wide) / slope * way,
                before: 0.0,
                after: -slope.atan() * way.signum() * looks,
                pull: along,
            }))
        }
        _ => {
            Err("one of its faces is not a plane that stays one or a cylinder that becomes a cone")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: V3 = [0.0, 0.0, 1.0];

    fn plane(origin: V3, normal: V3) -> Surface {
        Surface::Plane {
            origin,
            normal: unit(normal).unwrap(),
            u: [0.0, 1.0, 0.0],
        }
    }

    fn cone(height: f64, radius: f64, degrees: f64) -> Surface {
        Surface::Cone {
            centre: [3.0, 4.0, height],
            axis: UP,
            major: [1.0, 0.0, 0.0],
            radius,
            ratio: 1.0,
            sine: degrees.to_radians().sin(),
            cosine: degrees.to_radians().cos(),
        }
    }

    fn leaning(degrees: f64) -> V3 {
        [degrees.to_radians().cos(), 0.0, degrees.to_radians().sin()]
    }

    #[test]
    fn a_wall_turns_about_a_line_across_the_pull() {
        let wall = plane([10.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        // 5° toward the pull, about its line at height 14.5; the plane is given elsewhere on it
        let t = 5f64.to_radians().tan();
        let after = plane([10.0 - 5.5 * t, 7.0, 20.0], leaning(5.0));
        let one = turned((&wall, true), (&after, true), UP).unwrap().unwrap();
        assert!((one.height - 14.5).abs() < 1e-9, "{one:?}");
        assert!((one.after.to_degrees() - 5.0).abs() < 1e-9 && one.before.abs() < 1e-12);
        assert_eq!(one.pull, UP);
        // the same wall as the side of a pocket: it looks the other way, and leans the other way
        let one = turned((&wall, false), (&after, false), UP)
            .unwrap()
            .unwrap();
        assert!((one.after.to_degrees() + 5.0).abs() < 1e-9, "{one:?}");
    }

    #[test]
    fn a_wall_that_leans_has_the_pull_laid_into_it() {
        let wall = plane([10.0, 0.0, 2.0], leaning(3.0));
        let after = plane([10.0, 0.0, 2.0], leaning(5.0));
        let one = turned((&wall, true), (&after, true), UP).unwrap().unwrap();
        assert!((one.height - 2.0).abs() < 1e-9, "{one:?}");
        assert!((one.before.to_degrees() - 3.0).abs() < 1e-9);
        assert!((one.after.to_degrees() - 5.0).abs() < 1e-9);
        assert!(dot(one.pull, leaning(3.0)).abs() < 1e-12 && one.pull[2] > 0.99);
    }

    #[test]
    fn a_cylinder_becomes_a_cone() {
        let t = 7f64.to_radians().tan();
        // a boss that gets thinner along the pull, its radius 8 kept at height 19
        let (before, after) = (cone(0.0, 8.0, 0.0), cone(29.0, 8.0 - 10.0 * t, -7.0));
        let one = turned((&before, true), (&after, true), UP)
            .unwrap()
            .unwrap();
        assert!((one.height - 19.0).abs() < 1e-9, "{one:?}");
        assert!((one.after.to_degrees() - 7.0).abs() < 1e-9);
        // a bore that gets wider along the pull leans the same way
        let after = cone(29.0, 8.0 + 10.0 * t, 7.0);
        let one = turned((&before, false), (&after, false), UP)
            .unwrap()
            .unwrap();
        assert!((one.height - 19.0).abs() < 1e-9 && (one.after.to_degrees() - 7.0).abs() < 1e-9);
        // seen from the other end the boss leans the other way
        let after = cone(29.0, 8.0 - 10.0 * t, -7.0);
        let down = [0.0, 0.0, -1.0];
        let one = turned((&before, true), (&after, true), down)
            .unwrap()
            .unwrap();
        assert!((one.height + 19.0).abs() < 1e-9 && (one.after.to_degrees() + 7.0).abs() < 1e-9);
    }

    #[test]
    fn says_what_it_cannot_tell() {
        let wall = plane([10.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        // the plane the faces are drafted from stays
        let floor = plane([0.0; 3], UP);
        assert_eq!(turned((&floor, true), (&floor, true), UP), Ok(None));
        assert!(turned((&wall, true), (&wall, true), UP).is_err());
        // about an upright line, or about a line that is neither
        let turn = |n| turned((&wall, true), (&plane([10.0, 0.0, 0.0], n), true), UP);
        assert!(turn([1.0, 0.1, 0.0]).is_err());
        assert!(turn([1.0, 0.1, 0.1]).is_err());
        assert!(turned((&wall, true), (&cone(0.0, 8.0, 7.0), true), UP).is_err());
        // a cone before, and a cylinder that stays one
        assert!(turned(
            (&cone(0.0, 8.0, 3.0), true),
            (&cone(0.0, 8.0, 7.0), true),
            UP
        )
        .is_err());
        assert!(turned(
            (&cone(0.0, 8.0, 0.0), true),
            (&cone(9.0, 8.0, 0.0), true),
            UP
        )
        .is_err());
    }
}
