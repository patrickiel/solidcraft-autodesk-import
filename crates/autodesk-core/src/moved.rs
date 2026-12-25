//! Faces of a solid moved by a rigid motion, as SolidCraft's Transform Face takes them: one
//! face a step, only the part of the motion that changes it (docs/fusion/MAPPING.md
//! "History", MoveFace; docs/inventor/MAPPING.md "Moved faces").

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use crate::brep::Surface;
use crate::geom::{cross, dot, num};

/// Millimetres in a centimetre, the files' unit.
const MM: f64 = 10.0;

/// How a step that moves faces carries one of them along: lengths in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceMotion {
    /// A point on the face before it, about which it turns.
    pub face: [f64; 3],
    pub axis: [f64; 3],
    /// In radians; 0: it is only shifted.
    pub angle: f64,
    /// The shift behind the turn: of a plane and a cylinder the part of it that changes them.
    pub translate: [f64; 3],
}

/// One step of a move of faces.
#[derive(Debug, Clone, PartialEq)]
pub enum FaceStep {
    Move(FaceMotion),
    /// A chamfer that moved along with its face, made again: a point on each edge, its size, and
    /// the size on SolidCraft's second face where that is another.
    Chamfer {
        edges: Vec<[f64; 3]>,
        distance: f64,
        second: Option<f64>,
    },
}

/// A face to move: the point on it, its surface and the points along each of its borders.
pub type FaceToMove<'a> = ([f64; 3], &'a Surface, &'a [Vec<[f64; 3]>]);

/// The chamfers between a plane and a cylinder that a shift along their axis moves together with
/// their plane: for each such plane (its place in `faces`) those of its
/// cones, and the plane's steps. One face at a time cannot do it: where the shift is longer
/// than the chamfer, the first of the two no longer meets the other. The plane alone, moved
/// into the material past the chamfer, takes it along; at its new place it is made again. Not
/// one of another angle than 45 degrees where the axis is nearer level than upright: which of
/// its two sizes SolidCraft takes first hangs there on where its edge starts (`asked`).
fn moved_chamfers(
    faces: &[FaceToMove],
    shift: [f64; 3],
) -> BTreeMap<usize, (Vec<usize>, Vec<FaceStep>)> {
    const NEAR: f64 = 1e-4;
    let long = |v: [f64; 3]| dot(v, v).sqrt();
    let from = |p: [f64; 3], c: [f64; 3], a: [f64; 3]| dot([0, 1, 2].map(|k| p[k] - c[k]), a);
    // for each plane its cones: which, how deep into the material each reaches, its new edge, its sizes
    let mut cones: BTreeMap<usize, Vec<(usize, [f64; 3], [f64; 3], (f64, Option<f64>))>> =
        BTreeMap::new();
    for (i, (_, surface, borders)) in faces.iter().enumerate() {
        let Surface::Cone {
            centre,
            axis: a,
            major,
            radius,
            ratio,
            sine,
            cosine,
        } = surface
        else {
            continue;
        };
        let along = dot(shift, *a);
        let aside = [0, 1, 2].map(|k| shift[k] - along * a[k]);
        if *ratio != 1.0 || cosine.abs() < 1e-6 || along.abs() < 1e-6 || long(aside) > 1e-6 {
            continue;
        }
        let heights: Vec<f64> = borders
            .iter()
            .flatten()
            .map(|p| from(*p, *centre, *a))
            .collect();
        let (low, high) = heights
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), &x| (l.min(x), h.max(x)));
        if high - low < NEAR || heights.iter().any(|h| h - low > NEAR && high - h > NEAR) {
            continue;
        }
        let plane = faces.iter().enumerate().find_map(|(j, (at, s, _))| {
            let Surface::Plane { normal, .. } = s else {
                return None;
            };
            let height = from(*at, *centre, *a);
            let far = if (height - low).abs() < NEAR {
                high
            } else {
                low
            };
            ((height - low).abs().min((height - high).abs()) < NEAR
                && dot(*normal, *a).abs() > 1.0 - 1e-9)
                .then_some((j, height, far))
        });
        if let Some((j, height, far)) = plane {
            let wide = (radius + far * sine / cosine).abs();
            let edge = [0, 1, 2].map(|k| centre[k] + (height + along) * a[k] + wide * major[k]);
            let depth = a.map(|c| (far - height) * c);
            let (deep, across) = (
                num((far - height).abs()),
                num(((far - height) * sine / cosine).abs()),
            );
            // the plane faces away from the material, the wall square to it
            let sizes = match depth[2] / long(depth) {
                _ if (deep - across).abs() < 1e-6 => (deep, None),
                z if z < -0.7072 => (across, Some(deep)),
                z if z > 0.7072 => (deep, Some(across)),
                _ => continue,
            };
            cones.entry(j).or_default().push((i, depth, edge, sizes));
        }
    }
    let mut found = BTreeMap::new();
    for (j, of) in cones {
        let deepest = of
            .iter()
            .map(|c| c.1)
            .max_by(|x, y| long(*x).total_cmp(&long(*y)))
            .unwrap_or_default();
        // chamfers on both sides of the plane: it cannot go past them all
        if of.iter().any(|c| dot(c.1, deepest) <= 0.0) {
            continue;
        }
        let step = |face: [f64; 3], by: [f64; 3]| {
            FaceStep::Move(FaceMotion {
                face: face.map(num),
                axis: [0.0, 0.0, 1.0],
                angle: 0.0,
                translate: by.map(num),
            })
        };
        let at = faces[j].0;
        let mut steps = Vec::new();
        if dot(shift, deepest) / dot(deepest, deepest) > 1.0 + 1e-3 {
            steps.push(step(at, shift));
        } else {
            let past = deepest.map(|c| 1.25 * c);
            steps.push(step(at, past));
            steps.push(step(
                [0, 1, 2].map(|k| at[k] + past[k]),
                [0, 1, 2].map(|k| shift[k] - past[k]),
            ));
        }
        for (_, _, edge, (size, other)) in &of {
            let same = steps.iter_mut().find_map(|s| match s {
                FaceStep::Chamfer {
                    edges,
                    distance,
                    second,
                } if distance == size && second == other => Some(edges),
                _ => None,
            });
            match same {
                Some(edges) => edges.push(edge.map(num)),
                None => steps.push(FaceStep::Chamfer {
                    edges: vec![edge.map(num)],
                    distance: *size,
                    second: *other,
                }),
            }
        }
        found.insert(j, (of.iter().map(|c| c.0).collect(), steps));
    }
    found
}

/// The steps that carry the faces `faces`, each as it was before, by the motion `matrix` (rows
/// of four, lengths in cm): the part of it that changes each, the foremost along the motion
/// first; a face the motion leaves where it is is not among them. None: the motion is not rigid.
pub fn face_motions(faces: &[FaceToMove], matrix: &[f64; 16]) -> Option<Vec<FaceStep>> {
    let (axis, angle, shift) = motion(matrix)?;
    let turn =
        |v: [f64; 3]| [0, 1, 2].map(|r| (0..3).map(|k| matrix[4 * r + k] * v[k]).sum::<f64>());
    let less = |v: [f64; 3], n: [f64; 3]| {
        let along = dot(v, n);
        [0, 1, 2].map(|k| v[k] - along * n[k])
    };
    let long = |v: [f64; 3]| dot(v, v).sqrt();
    let turns = |v: [f64; 3]| angle != 0.0 && long(cross(v, turn(v))) > 1e-9;
    let way = |at: [f64; 3]| {
        let to = turn(at);
        [0, 1, 2].map(|k| to[k] + shift[k] - at[k])
    };
    let sum = faces
        .iter()
        .map(|(at, ..)| way(*at))
        .fold([0.0; 3], |a, b| [0, 1, 2].map(|k| a[k] + b[k]));
    let ahead = if long(sum) > 1e-9 {
        sum.map(|c| c / long(sum))
    } else {
        [0.0; 3]
    };
    let mut chamfers = if angle == 0.0 {
        moved_chamfers(faces, shift)
    } else {
        BTreeMap::new()
    };
    let along: BTreeSet<usize> = chamfers
        .values()
        .flat_map(|c| c.0.iter().copied())
        .collect();
    let mut moved: Vec<(f64, Vec<FaceStep>)> = Vec::with_capacity(faces.len());
    for (k, &(at, surface, _)) in faces.iter().enumerate() {
        if along.contains(&k) {
            continue;
        }
        if let Some((_, steps)) = chamfers.remove(&k) {
            moved.push((dot(at, ahead), steps));
            continue;
        }
        let (translate, turned, front) = match surface {
            // a plane is the same plane when it is shifted in itself or turned about its normal
            Surface::Plane { normal, .. } => {
                let to = turn(*normal);
                let along = dot(way(at), to);
                (to.map(|c| along * c), turns(*normal), dot(at, ahead))
            }
            // so is a round cylinder shifted along its axis or turned about it
            Surface::Cone {
                centre,
                axis: a,
                radius,
                ratio,
                sine,
                ..
            } if sine.abs() <= 1e-12 && *ratio == 1.0 => {
                let foot = {
                    let along = dot([0, 1, 2].map(|k| at[k] - centre[k]), *a);
                    [0, 1, 2].map(|k| centre[k] + along * a[k])
                };
                let (whole, turned) = (turns(*a), way(foot));
                (
                    less(if whole { way(at) } else { turned }, turn(*a)),
                    whole,
                    dot(foot, ahead) + radius * long(less(ahead, *a)),
                )
            }
            _ => (way(at), angle != 0.0, dot(at, ahead)),
        };
        if turned || long(translate) > 1e-6 {
            let (axis, angle) = if turned {
                (axis, angle)
            } else {
                ([0.0, 0.0, 1.0], 0.0)
            };
            moved.push((
                front,
                vec![FaceStep::Move(FaceMotion {
                    face: at,
                    axis: axis.map(num),
                    angle,
                    translate: translate.map(num),
                })],
            ));
        }
    }
    moved.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some(moved.into_iter().flat_map(|m| m.1).collect())
}

/// A rigid motion `m` (rows of four, lengths in cm) as SolidCraft's move has it: the axis
/// and the angle (radians) of its turn about the origin and the shift behind it in mm;
/// `None` when it is no rigid motion.
pub fn motion(m: &[f64; 16]) -> Option<([f64; 3], f64, [f64; 3])> {
    let r = [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]];
    for i in 0..3 {
        for j in 0..3 {
            if (dot(r[i], r[j]) - f64::from(u8::from(i == j))).abs() > 1e-9 {
                return None;
            }
        }
    }
    if (dot(cross(r[0], r[1]), r[2]) - 1.0).abs() > 1e-9 || m[12..] != [0.0, 0.0, 0.0, 1.0] {
        return None;
    }
    let translate = [m[3] * MM, m[7] * MM, m[11] * MM];
    // twice the axis times the sine, and twice the cosine
    let v = [r[2][1] - r[1][2], r[0][2] - r[2][0], r[1][0] - r[0][1]];
    let (sine, cosine) = (dot(v, v).sqrt(), r[0][0] + r[1][1] + r[2][2] - 1.0);
    let angle = sine.atan2(cosine);
    if sine > 1e-6 {
        return Some((v.map(|x| x / sine), angle, translate));
    }
    if cosine > 0.0 {
        return Some(([0.0, 0.0, 1.0], 0.0, translate));
    }
    // a half turn: the axis from the symmetric part, by its largest entry
    let k = (0..3).max_by(|a, b| r[*a][*a].total_cmp(&r[*b][*b]))?;
    let mut axis = [0.0; 3];
    axis[k] = ((r[k][k] + 1.0) / 2.0).max(0.0).sqrt();
    for j in (0..3).filter(|j| *j != k) {
        axis[j] = (r[k][j] + r[j][k]) / (4.0 * axis[k]);
    }
    let length = dot(axis, axis).sqrt();
    Some((axis.map(|x| x / length), PI, translate))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    /// The circle of radius `radius` about the z axis at the height `z`, from the angle 0
    /// counter-clockwise seen from above, or clockwise.
    fn ring(radius: f64, z: f64, clockwise: bool) -> Vec<[f64; 3]> {
        let side = if clockwise { -1.0 } else { 1.0 };
        (0..=64)
            .map(|k| f64::from(k) * TAU / 64.0)
            .map(|a| [radius * a.cos(), side * radius * a.sin(), z])
            .collect()
    }

    #[test]
    fn a_motion_is_an_axis_an_angle_and_a_translation() {
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        // a translation, cm to mm
        let (_, angle, t) = motion(&[
            1.0, 0.0, 0.0, 3.7, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -2.1, 0.0, 0.0, 0.0, 1.0,
        ])
        .unwrap();
        assert!(angle == 0.0 && close(t, [37.0, 0.0, -21.0]));
        // a quarter turn about Z: x goes to y
        let (axis, angle, _) = motion(&[
            0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ])
        .unwrap();
        assert!(
            close(axis, [0.0, 0.0, 1.0]) && (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-12
        );
        // a half turn about X
        let (axis, angle, _) = motion(&[
            1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ])
        .unwrap();
        assert!(close(axis, [1.0, 0.0, 0.0]) && (angle - std::f64::consts::PI).abs() < 1e-12);
        // a mirror and a scale are no motion
        assert_eq!(
            motion(&[
                -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0
            ]),
            None
        );
        assert_eq!(
            motion(&[
                2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0
            ]),
            None
        );
    }

    fn motion_of(step: &FaceStep) -> &FaceMotion {
        match step {
            FaceStep::Move(m) => m,
            FaceStep::Chamfer { .. } => panic!("a chamfer"),
        }
    }

    #[test]
    fn a_chamfer_that_moves_with_its_face_is_taken_off_and_made_again() {
        // the end of a bolt of radius 2 at z = 10, its chamfer of 0.5 from z = 9.5
        let end = Surface::Plane {
            origin: [0.0, 0.0, 10.0],
            normal: [0.0, 0.0, 1.0],
            u: [1.0, 0.0, 0.0],
        };
        let slope = |sine: f64| Surface::Cone {
            centre: [0.0, 0.0, 9.5],
            axis: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 2.0,
            ratio: 1.0,
            sine: -sine,
            cosine: (1.0 - sine * sine).sqrt(),
        };
        let (cone, steep) = (slope(0.5f64.sqrt()), slope(0.5));
        let borders = [ring(2.0, 9.5, false), ring(1.5, 10.0, true)];
        let faces = |cone| -> [FaceToMove; 2] {
            [
                ([1.75, 0.0, 9.75], cone, &borders),
                ([0.1, 0.0, 10.0], &end, &[]),
            ]
        };
        let up = |z: f64| {
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z, 0.0, 0.0, 0.0, 1.0,
            ]
        };
        let go = |z: f64, by: f64| {
            FaceStep::Move(FaceMotion {
                face: [0.1, 0.0, z],
                axis: [0.0, 0.0, 1.0],
                angle: 0.0,
                translate: [0.0, 0.0, by],
            })
        };
        let chamfer = |z: f64| FaceStep::Chamfer {
            edges: vec![[2.0, 0.0, z]],
            distance: 0.5,
            second: None,
        };
        // shorter by more than the chamfer: the end goes past it by itself
        assert_eq!(
            face_motions(&faces(&cone), &up(-0.4)).unwrap(),
            [go(10.0, -4.0), chamfer(6.0)]
        );
        // longer, or shorter by less: past it first
        assert_eq!(
            face_motions(&faces(&cone), &up(0.7)).unwrap(),
            [go(10.0, -0.625), go(9.375, 7.625), chamfer(17.0)]
        );
        assert_eq!(
            face_motions(&faces(&cone), &up(-0.03)).unwrap(),
            [go(10.0, -0.625), go(9.375, 0.325), chamfer(9.7)]
        );
        // of another angle: the size on the end first where that looks up, the depth where it looks down
        let across = num(0.5 * 0.5 / 0.75f64.sqrt());
        assert_eq!(
            face_motions(&faces(&steep), &up(-0.4)).unwrap()[1],
            FaceStep::Chamfer {
                edges: vec![[2.0, 0.0, 6.0]],
                distance: across,
                second: Some(0.5)
            }
        );
        let over = |s: &Surface| match s {
            Surface::Plane { u, .. } => Surface::Plane {
                origin: [0.0, 0.0, -10.0],
                normal: [0.0, 0.0, -1.0],
                u: *u,
            },
            Surface::Cone {
                major,
                sine,
                cosine,
                ..
            } => Surface::Cone {
                centre: [0.0, 0.0, -9.5],
                axis: [0.0, 0.0, -1.0],
                major: *major,
                radius: 2.0,
                ratio: 1.0,
                sine: *sine,
                cosine: *cosine,
            },
            _ => unreachable!(),
        };
        let (low, below, rings) = (
            over(&end),
            over(&steep),
            [ring(2.0, -9.5, false), ring(1.5, -10.0, true)],
        );
        let upside = face_motions(
            &[
                ([1.75, 0.0, -9.75], &below, &rings),
                ([0.1, 0.0, -10.0], &low, &[]),
            ],
            &up(0.4),
        )
        .unwrap();
        assert_eq!(
            upside[1],
            FaceStep::Chamfer {
                edges: vec![[2.0, 0.0, -6.0]],
                distance: 0.5,
                second: Some(across)
            }
        );
        // sideways: the cone by itself
        let aside = [
            1.0, 0.0, 0.0, 0.4, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        assert_eq!(
            face_motions(&faces(&cone), &aside)
                .unwrap()
                .iter()
                .map(|m| motion_of(m).face[0])
                .collect::<Vec<_>>(),
            [1.75]
        );
    }

    #[test]
    fn a_moved_face_goes_as_far_as_the_motion_changes_it_the_foremost_first() {
        let plane = |normal| Surface::Plane {
            origin: [0.0; 3],
            normal,
            u: [0.0; 3],
        };
        let round = |centre, sine: f64| Surface::Cone {
            centre,
            axis: [0.0, 0.0, 1.0],
            major: [1.0, 0.0, 0.0],
            radius: 2.0,
            ratio: 1.0,
            sine,
            cosine: (1.0 - sine * sine).sqrt(),
        };
        let shift = |x: f64, y: f64, z: f64| {
            [
                1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z, 0.0, 0.0, 0.0, 1.0,
            ]
        };
        let still = |face, translate| {
            FaceStep::Move(FaceMotion {
                face,
                axis: [0.0, 0.0, 1.0],
                angle: 0.0,
                translate,
            })
        };
        let (x, y, back) = (
            plane([1.0, 0.0, 0.0]),
            plane([0.0, 1.0, 0.0]),
            plane([-1.0, 0.0, 0.0]),
        );
        // a plane by the part along its normal, cm to mm; one shifted in itself is left out
        let found = face_motions(
            &[([5.0, 1.0, 1.0], &x, &[]), ([1.0, 9.0, 1.0], &y, &[])],
            &shift(0.3, 0.0, 0.2),
        )
        .unwrap();
        assert_eq!(found, [still([5.0, 1.0, 1.0], [3.0, 0.0, 0.0])]);
        // the two walls of a slot: the one ahead goes first, whichever is listed first
        let walls: [FaceToMove; 2] = [([1.0, 0.0, 0.0], &x, &[]), ([4.0, 0.0, 0.0], &back, &[])];
        let order = |by: f64| {
            face_motions(&walls, &shift(by, 0.0, 0.0))
                .unwrap()
                .iter()
                .map(|m| motion_of(m).face[0])
                .collect::<Vec<_>>()
        };
        assert_eq!((order(0.5), order(-0.5)), (vec![4.0, 1.0], vec![1.0, 4.0]));
        // a hole goes sideways, not along its axis; a cone goes both ways
        let (hole, cone) = (round([0.0; 3], 0.0), round([0.0; 3], 0.5));
        assert_eq!(
            face_motions(&[([2.0, 0.0, 5.0], &hole, &[])], &shift(0.1, 0.0, 0.4)).unwrap(),
            [still([2.0, 0.0, 5.0], [1.0, 0.0, 0.0])]
        );
        assert_eq!(
            face_motions(&[([2.0, 0.0, 5.0], &hole, &[])], &shift(0.0, 0.0, 0.4)).unwrap(),
            []
        );
        assert_eq!(
            face_motions(&[([2.0, 0.0, 5.0], &cone, &[])], &shift(0.0, 0.0, 0.4)).unwrap(),
            [still([2.0, 0.0, 5.0], [0.0, 0.0, 4.0])]
        );
        // a quarter turn about Z: the plane square to the axis stays; the other one turns about
        // its point and goes on along its new normal; the hole goes where its axis goes
        let quarter = [
            0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        let top = plane([0.0, 0.0, 1.0]);
        let away = round([10.0, 0.0, 0.0], 0.0);
        let found = face_motions(
            &[
                ([3.0, 3.0, 7.0], &top, &[]),
                ([5.0, 1.0, 0.0], &x, &[]),
                ([12.0, 0.0, 5.0], &away, &[]),
            ],
            &quarter,
        )
        .unwrap();
        let by = |at: f64| {
            found
                .iter()
                .map(motion_of)
                .find(|m| m.face[0] == at)
                .unwrap()
        };
        assert_eq!(found.len(), 2);
        assert!((by(5.0).angle - PI / 2.0).abs() < 1e-12 && by(5.0).axis == [0.0, 0.0, 1.0]);
        assert_eq!(by(5.0).translate, [0.0, 4.0, 0.0]);
        assert_eq!(
            (by(12.0).angle, by(12.0).translate),
            (0.0, [-10.0, 10.0, 0.0])
        );
        // a mirror is no motion
        assert_eq!(
            face_motions(
                &walls,
                &[-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
            ),
            None
        );
    }
}
