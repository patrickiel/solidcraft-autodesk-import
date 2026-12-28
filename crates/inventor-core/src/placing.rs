//! What the matrix of a feature that moves, turns or scales whole bodies does, and which of
//! the numbers the user typed say so (docs/inventor/FORMAT.md "Move body, direct edit",
//! docs/inventor/MAPPING.md "Move body, direct edit"). Lengths are in mm.

use crate::geom::{add, cross, dot, mul, sub, unit, V3};

/// Rows of a 3x3 matrix.
pub type Turn = [V3; 3];

/// How far two lengths (mm) that say the same may lie apart, and two cells of a matrix.
const SAME: f64 = 1e-6;
const SAME_CELL: f64 = 1e-9;

/// One number of a step: one of the numbers typed for the feature (its place among them),
/// or that number negated, or a plain number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Amount {
    Given(usize),
    Negated(usize),
    Number(f64),
}

fn column(m: &Turn, j: usize) -> V3 {
    [m[0][j], m[1][j], m[2][j]]
}

fn apply(m: &Turn, p: V3) -> V3 {
    [dot(m[0], p), dot(m[1], p), dot(m[2], p)]
}

fn near(a: V3, b: V3) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < SAME)
}

fn alike(a: &Turn, b: &Turn) -> bool {
    (0..3).all(|i| (0..3).all(|j| (a[i][j] - b[i][j]).abs() < SAME_CELL))
}

/// The upper left cells of a stored matrix and its translation (cm there, mm here).
pub fn parts(matrix: &[[f64; 4]; 4]) -> (Turn, V3) {
    let row = |i: usize| [matrix[i][0], matrix[i][1], matrix[i][2]];
    let shift = [matrix[0][3], matrix[1][3], matrix[2][3]];
    ([row(0), row(1), row(2)], mul(shift, 10.0))
}

/// Is it a turn: no mirroring, no scale, no shear?
pub fn is_turn(m: &Turn) -> bool {
    let square = (0..3).all(|i| {
        (0..3).all(|j| {
            let one = if i == j { 1.0 } else { 0.0 };
            (dot(column(m, i), column(m, j)) - one).abs() < SAME_CELL
        })
    });
    square && dot(cross(column(m, 0), column(m, 1)), column(m, 2)) > 0.0
}

/// The turn by `angle` (radians, right-handed) about the unit vector `axis`.
pub fn turn(axis: V3, angle: f64) -> Turn {
    let (sin, cos) = angle.sin_cos();
    let mut rows = [[0.0; 3]; 3];
    for j in 0..3 {
        let mut e = [0.0; 3];
        e[j] = 1.0;
        let along = mul(axis, axis[j] * (1.0 - cos));
        let image = add(add(mul(e, cos), mul(cross(axis, e), sin)), along);
        for i in 0..3 {
            rows[i][j] = image[i];
        }
    }
    rows
}

/// The axis and the angle (radians, above 0) of a turn; none for one that turns nothing.
pub fn axis_and_angle(m: &Turn) -> Option<(V3, f64)> {
    let twice = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
    let sin = dot(twice, twice).sqrt() / 2.0;
    let cos = (m[0][0] + m[1][1] + m[2][2] - 1.0) / 2.0;
    if sin < SAME_CELL && cos > 0.0 {
        return None;
    }
    let angle = sin.atan2(cos);
    if sin > 1e-3 {
        return Some((unit(twice)?, angle));
    }
    // half a turn, or nearly: the turn plus its opposite is twice the axis times itself
    let j = (0..3).max_by(|&a, &b| m[a][a].total_cmp(&m[b][b]))?;
    let mut axis = [0.0; 3];
    for (i, cell) in axis.iter_mut().enumerate() {
        *cell = (m[i][j] + m[j][i]) / 2.0 - if i == j { cos } else { 0.0 };
    }
    let axis = unit(axis)?;
    let axis = if dot(axis, twice) < 0.0 {
        mul(axis, -1.0)
    } else {
        axis
    };
    Some((axis, angle))
}

/// The turn as the typed `angle` about the axis through `origin`: the axis it goes about
/// right-handed. None when the matrix is another turn, or moves the axis.
pub fn turned_by(m: &Turn, shift: V3, origin: V3, axis: V3, angle: f64) -> Option<V3> {
    if !near(add(apply(m, origin), shift), origin) {
        return None;
    }
    [axis, mul(axis, -1.0)]
        .into_iter()
        .find(|&a| alike(&turn(a, angle), m))
}

/// The way along x, y and z as the three typed numbers. `straight`: they are the ways along
/// x, y and z in that order; otherwise they go along axes of their own, and one stands for a
/// way it alone has the length of.
pub fn moved_by(shift: V3, given: V3, straight: bool) -> [Amount; 3] {
    let mut out = shift.map(Amount::Number);
    for i in 0..3 {
        if straight {
            if (given[i] - shift[i]).abs() < SAME {
                out[i] = Amount::Given(i);
            }
            continue;
        }
        if shift[i].abs() < SAME {
            continue;
        }
        let long = |v: &V3| -> Vec<usize> {
            (0..3)
                .filter(|&j| (v[j].abs() - shift[i].abs()).abs() < SAME)
                .collect()
        };
        if let ([j], [_]) = (&long(&given)[..], &long(&shift)[..]) {
            out[i] = if given[*j] * shift[i] > 0.0 {
                Amount::Given(*j)
            } else {
                Amount::Negated(*j)
            };
        }
    }
    out
}

/// What a stored scale does: the factors along x, y and z about `centre` (mm), which stays
/// where it is. The matrix is that map itself, or (files of about 2026 on) the placement of
/// the centre and the directions times the factors. None when it is neither, or when its
/// factors go along other directions.
pub fn scaled_by(matrix: &[[f64; 4]; 4], centre: V3) -> Option<V3> {
    let (m, shift) = parts(matrix);
    let factors = [0, 1, 2].map(|j| dot(column(&m, j), column(&m, j)).sqrt());
    if factors.iter().any(|&f| f < SAME_CELL) {
        return None;
    }
    let of = |i: usize, j: usize| m[i][j] / factors[j];
    let row = |i: usize| [of(i, 0), of(i, 1), of(i, 2)];
    let directions = [row(0), row(1), row(2)];
    if !is_turn(&directions) {
        return None;
    }
    if near(shift, centre) {
        // the directions, the factors along them, and back
        let cell = |i: usize, j: usize| {
            (0..3)
                .map(|k| directions[i][k] * factors[k] * directions[j][k])
                .sum::<f64>()
        };
        let straight = (0..3).all(|i| (0..3).all(|j| i == j || cell(i, j).abs() < SAME_CELL));
        return straight.then(|| [cell(0, 0), cell(1, 1), cell(2, 2)]);
    }
    let one = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let stays = near(add(apply(&m, centre), shift), centre);
    (stays && alike(&directions, &one)).then_some(factors)
}

/// The factors as the typed numbers: one for all directions (`uniform`), or one for each.
pub fn factors_by(factors: V3, given: V3, uniform: bool) -> Vec<Amount> {
    let same = |a: f64, b: f64| (a - b).abs() < SAME_CELL;
    let one = |i: usize| {
        if same(given[i], factors[i]) {
            Amount::Given(i)
        } else {
            Amount::Number(factors[i])
        }
    };
    if uniform && same(factors[0], factors[1]) && same(factors[0], factors[2]) {
        return vec![one(0)];
    }
    if uniform {
        return factors.map(Amount::Number).to_vec();
    }
    [0, 1, 2].map(one).to_vec()
}

/// Where a point goes: turned, then moved.
pub fn place(m: &Turn, shift: V3, p: V3) -> V3 {
    add(apply(m, p), shift)
}

/// Where a point goes when it is scaled about `centre`.
pub fn scale(factors: V3, centre: V3, p: V3) -> V3 {
    let d = sub(p, centre);
    add(
        centre,
        [d[0] * factors[0], d[1] * factors[1], d[2] * factors[2]],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    const ONE: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn placed(m: Turn, shift_cm: V3) -> [[f64; 4]; 4] {
        let row = |i: usize| [m[i][0], m[i][1], m[i][2], shift_cm[i]];
        [row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]]
    }

    fn scaled(m: Turn, factors: V3) -> Turn {
        m.map(|row| [0, 1, 2].map(|j| row[j] * factors[j]))
    }

    #[test]
    fn a_turn_is_told_from_a_mirror_and_a_scale() {
        assert!(is_turn(&turn([0.0, 0.6, 0.8], 0.7)));
        assert!(!is_turn(&scaled(ONE, [1.0, 1.0, -1.0])));
        assert!(!is_turn(&scaled(ONE, [2.0, 2.0, 2.0])));
        // right-handed: x goes to y about z
        assert!(near(
            apply(&turn([0.0, 0.0, 1.0], FRAC_PI_2), [1.0, 0.0, 0.0]),
            [0.0, 1.0, 0.0]
        ));
    }

    #[test]
    fn a_turn_gives_its_axis_and_angle() {
        assert_eq!(axis_and_angle(&ONE), None);
        let pi = std::f64::consts::PI;
        for angle in [0.01, FRAC_PI_2, 3.0, pi - 1e-5, pi] {
            for axis in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [-0.48, 0.6, 0.64]] {
                let m = turn(axis, angle);
                let (a, by) = axis_and_angle(&m).unwrap();
                assert!((by - angle).abs() < 1e-9, "{by} {angle}");
                // half a turn is the same about the opposite axis
                assert!(near(a, axis) || angle == pi && near(mul(a, -1.0), axis));
                assert!(alike(&turn(a, by), &m));
            }
        }
    }

    #[test]
    fn a_typed_angle_goes_about_the_axis_or_its_opposite() {
        let (origin, axis) = ([-10.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let m = turn(axis, FRAC_PI_2);
        let stays = [0.0; 3];
        assert_eq!(turned_by(&m, stays, origin, axis, FRAC_PI_2), Some(axis));
        let other = turned_by(&m, stays, origin, axis, -FRAC_PI_2).unwrap();
        assert!(near(other, [-1.0, 0.0, 0.0]));
        // another angle, and a matrix that takes the axis elsewhere
        assert_eq!(turned_by(&m, stays, origin, axis, 1.0), None);
        assert_eq!(
            turned_by(&m, [0.0, 1.0, 0.0], origin, axis, FRAC_PI_2),
            None
        );
    }

    #[test]
    fn a_move_takes_the_typed_numbers_that_say_it() {
        use Amount::{Given, Negated, Number};
        let straight = moved_by([1.0, 2.0, 0.0], [1.0, 2.5, 0.0], true);
        assert_eq!(straight, [Given(0), Number(2.0), Given(2)]);
        // `NEMA_17_39mm.ipt`: 61 mm along an axis that goes down
        let down = moved_by([0.0, 0.0, -61.0], [0.0, 0.0, 61.0], false);
        assert_eq!(down, [Number(0.0), Number(0.0), Negated(2)]);
        // `Atlair.ipt`: the third number goes along x
        let turned = moved_by([-12.7, 0.0, 0.0], [0.0, 0.0, -12.7], false);
        assert_eq!(turned, [Given(2), Number(0.0), Number(0.0)]);
        // two of one length: which is which is not known
        let twice = moved_by([5.0, 5.0, 0.0], [5.0, 5.0, 0.0], false);
        assert_eq!(twice, [Number(5.0), Number(5.0), Number(0.0)]);
    }

    #[test]
    fn a_scale_is_read_in_both_forms() {
        let near_to = |found: Option<V3>, factors: V3| near(found.unwrap(), factors);
        // the map itself: 3 times about x 10 mm
        let map = placed(scaled(ONE, [3.0; 3]), [-2.0, 0.0, 0.0]);
        assert!(near_to(scaled_by(&map, [10.0, 0.0, 0.0]), [3.0; 3]));
        assert_eq!(scaled_by(&map, [9.0, 0.0, 0.0]), None);
        // the centre (`wheel.ipt`: 1.25 about z -2 mm), with directions of its own
        let quarter = turn([0.0, 0.0, 1.0], FRAC_PI_2);
        let at = [0.0, 0.0, -0.2];
        let centre = [0.0, 0.0, -2.0];
        let even = placed(scaled(turn([0.6, 0.0, 0.8], 0.3), [1.25; 3]), at);
        assert!(near_to(scaled_by(&even, centre), [1.25; 3]));
        let uneven = placed(scaled(quarter, [2.0, 3.0, 4.0]), at);
        assert!(near_to(scaled_by(&uneven, centre), [3.0, 2.0, 4.0]));
        // uneven along other directions than the part's, and a mirror
        let aslant = turn([0.0, 0.0, 1.0], 0.3);
        assert_eq!(
            scaled_by(&placed(scaled(aslant, [2.0, 3.0, 4.0]), at), centre),
            None
        );
        assert_eq!(
            scaled_by(&placed(scaled(ONE, [-2.0, 2.0, 2.0]), at), centre),
            None
        );
    }
}
