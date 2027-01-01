//! What the shaft generator cuts into a section of a shaft, as sketches driven by the
//! generator's own parameters (docs/inventor/FORMAT.md "Cuts of the shaft generator",
//! docs/inventor/MAPPING.md "Cuts of the shaft generator"). Their x axis runs along the shaft
//! from the plane the generator measures from, their y axis away from the shaft's axis.

use crate::geom::V2;
use crate::keyway::{along, id, line};
use crate::model::{Constraint, Item, Measure, Place};

/// Which of the cuts a feature is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// two flats for a wrench
    Flats,
    /// a groove with a flat floor and square sides
    Groove,
    /// a groove with a round floor
    RoundGroove,
    /// flats all round that leave a regular polygon
    Polygon,
    /// a cone at the end of a section
    Cone,
    /// a keyway with two round ends
    Slot,
    /// a hole across the shaft
    Hole,
}

/// A number as the expression that gives it and its value in mm.
pub type Number = (String, f64);

/// Where a cut starts along the shaft. The section reaches from `from` on over `length`; the
/// cut stands `gap` off its near end or, `back`, off its far end, and is `wide` itself.
pub fn start(from: &Number, length: &Number, gap: Option<&Number>, wide: &Number, back: bool) -> Number {
    let (mut text, mut at) = from.clone();
    if back {
        text = format!("{text} + {} - ({})", length.0, wide.0);
        at += length.1 - wide.1;
    }
    if let Some(gap) = gap {
        text = format!("{text} {} {}", if back { '-' } else { '+' }, gap.0);
        at += if back { -gap.1 } else { gap.1 };
    }
    (text, at)
}

/// The point `name` as far from the sketch's origin along one axis as `to` says.
fn off(name: &str, vertical: bool, to: &Number) -> Item {
    Item::Constraint(if to.1.abs() < 1e-9 {
        Constraint::PointsAligned {
            a: "origin".into(),
            b: name.into(),
            vertical: !vertical,
        }
    } else {
        Constraint::Dimension {
            entities: vec!["origin".into(), name.into()],
            measure: Some(if vertical { Measure::Vertical } else { Measure::Horizontal }),
            parameter: to.0.clone(),
            value: to.1,
        }
    })
}

/// What a cut takes away beside the shaft's axis: from `x` on over `wide`, from `low` to `high`
/// off the axis. With a point inside it; `None` for numbers that make none.
pub fn strip(x: &Number, wide: &Number, low: &Number, high: &Number) -> Option<(Vec<Item>, V2)> {
    let (a, b) = (x.1, x.1 + wide.1);
    if !(a > -1e-6 && wide.1 > 1e-6 && low.1 > 1e-6 && high.1 - low.1 > 1e-6) {
        return None;
    }
    let (p, q, r, s) = ([a, low.1], [b, low.1], [b, high.1], [a, high.1]);
    let items = vec![
        line("l1", Place::At(p), Place::At(q), [p, q], false),
        line("l2", id("l1.end"), Place::At(r), [q, r], false),
        line("l3", id("l2.end"), Place::At(s), [r, s], false),
        line("l4", id("l3.end"), id("l1.start"), [s, p], false),
        along("l1", false),
        along("l2", true),
        along("l3", false),
        along("l4", true),
        off("l1.start", false, x),
        crate::keyway::distance("l1.start", "l1.end", wide.0.clone(), wide.1),
        off("l1.start", true, low),
        off("l2.end", true, high),
    ];
    Some((items, [(a + b) / 2.0, (low.1 + high.1) / 2.0]))
}

/// What a cone takes from the end of a section: a triangle with its square corner at `end` and
/// `high`, its other corners at `x` and at `low`.
pub fn wedge(x: &Number, end: &Number, low: &Number, high: &Number) -> Option<(Vec<Item>, V2)> {
    let sound = x.1 > -1e-6 && end.1 > -1e-6 && (x.1 - end.1).abs() > 1e-6;
    if !(sound && low.1 > 1e-6 && high.1 - low.1 > 1e-6) {
        return None;
    }
    let (p, q, r) = ([x.1, high.1], [end.1, high.1], [end.1, low.1]);
    let items = vec![
        line("l1", Place::At(p), Place::At(q), [p, q], false),
        line("l2", id("l1.end"), Place::At(r), [q, r], false),
        line("l3", id("l2.end"), id("l1.start"), [r, p], false),
        along("l1", false),
        along("l2", true),
        off("l1.start", false, x),
        off("l1.end", false, end),
        off("l1.start", true, high),
        off("l2.end", true, low),
    ];
    let inside = [(p[0] + 2.0 * q[0]) / 3.0, (2.0 * high.1 + low.1) / 3.0];
    Some((items, inside))
}

/// A circle at `x` along the shaft and `high` off its axis.
pub fn round(x: &Number, high: &Number, diameter: &Number) -> Option<(Vec<Item>, V2)> {
    if !(x.1 > -1e-6 && diameter.1 > 1e-6) {
        return None;
    }
    let centre = [x.1, high.1];
    let items = vec![
        Item::Circle {
            id: "c1".into(),
            center: Place::At(centre),
            center_at: centre,
            radius: diameter.1 / 2.0,
            construction: false,
        },
        off("c1.center", false, x),
        off("c1.center", true, high),
        Item::Constraint(Constraint::Dimension {
            entities: vec!["c1".into()],
            measure: Some(Measure::Diameter),
            parameter: diameter.0.clone(),
            value: diameter.1,
        }),
    ];
    Some((items, centre))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(text: &str, value: f64) -> Number {
        (text.into(), value)
    }

    /// The ring groove of `Fan Shaft1.ipt`, which counts from the far end of its section.
    #[test]
    fn a_cut_counts_from_either_end_of_its_section() {
        let (from, length, gap, wide) = (n("a", 27.94), n("l", 39.37), n("x", 1.905), n("m", 2.0));
        let far = start(&from, &length, Some(&gap), &wide, true);
        assert_eq!(far.0, "a + l - (m) - x");
        assert!((far.1 - 63.405).abs() < 1e-9);
        let near = start(&from, &length, Some(&gap), &wide, false);
        assert_eq!(near.0, "a + x");
        assert!((near.1 - 29.845).abs() < 1e-9);
        assert_eq!(start(&from, &length, None, &length, true).1, 27.94);
    }

    #[test]
    fn a_strip_has_four_sides() {
        let (items, inside) =
            strip(&n("x", 0.0), &n("w", 4.0), &n("lo", 7.0), &n("hi", 20.0)).unwrap();
        assert_eq!(inside, [2.0, 13.5]);
        let lines = items.iter().filter(|i| matches!(i, Item::Line { .. })).count();
        assert_eq!(lines, 4);
        // what stands at the origin has no dimension of 0
        assert!(items.contains(&Item::Constraint(Constraint::PointsAligned {
            a: "origin".into(),
            b: "l1.start".into(),
            vertical: true,
        })));
        assert!(strip(&n("x", 0.0), &n("w", 0.0), &n("lo", 7.0), &n("hi", 20.0)).is_none());
        assert!(strip(&n("x", 0.0), &n("w", 4.0), &n("lo", 7.0), &n("hi", 6.0)).is_none());
        assert!(strip(&n("x", -1.0), &n("w", 4.0), &n("lo", 7.0), &n("hi", 20.0)).is_none());
    }

    #[test]
    fn a_wedge_lies_at_its_end() {
        let (_, inside) =
            wedge(&n("x", 13.0), &n("e", 13.5), &n("lo", 0.9), &n("hi", 1.6)).unwrap();
        // above the slanted side
        assert!(inside[1] > 1.6 - 0.7 * (inside[0] - 13.0) / 0.5 && inside[1] < 1.6);
        assert!(wedge(&n("x", 13.0), &n("e", 13.5), &n("lo", 0.0), &n("hi", 1.6)).is_none());
    }
}
