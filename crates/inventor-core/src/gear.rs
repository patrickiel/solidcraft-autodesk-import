//! The teeth the spur gear generator cuts, as a sketch of the gap between two of them driven
//! by the gear's own parameters (docs/inventor/FORMAT.md "Spur gear", docs/inventor/MAPPING.md
//! "Spur gear").

use crate::geom::{hypot, num, V2};
use crate::model::{Constraint, Item, Measure, Place};
use std::f64::consts::{FRAC_PI_2, PI};

/// The gear's numbers, mm, each with the name of the parameter that gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Teeth<'a> {
    pub count: (&'a str, u32),
    /// diameter of the circle the teeth end on; in an internal gear the smaller one
    pub tip: (&'a str, f64),
    /// diameter of the circle at the bottom of the gaps
    pub root: (&'a str, f64),
}

/// How far past the tip circle the outline of a gap goes, as a part of the tip diameter.
const PAST: f64 = 0.6;
/// The same in an internal gear, where past is towards the axis.
const PAST_INSIDE: f64 = 0.4;

fn at(radius: f64, angle: f64) -> V2 {
    [radius * angle.cos(), radius * angle.sin()]
}

fn sub2(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross2(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The centre of the circle through three points; `None` when they stand on a line.
fn centre(a: V2, b: V2, c: V2) -> Option<V2> {
    let (u, v) = (sub2(b, a), sub2(c, a));
    let d = 2.0 * cross2(u, v);
    let (uu, vv) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    if d.abs() <= 1e-9 * hypot(u[0], u[1]) * hypot(v[0], v[1]) {
        return None;
    }
    Some([
        a[0] + (v[1] * uu - u[1] * vv) / d,
        a[1] + (u[0] * vv - v[0] * uu) / d,
    ])
}

impl Teeth<'_> {
    /// The teeth stand on the inside of a ring.
    pub fn internal(&self) -> bool {
        self.tip.1 < self.root.1
    }

    /// The outline of one gap, in a sketch about the gear's axis whose y axis points at the
    /// middle of a tooth (in an internal gear at the middle of a gap), and a point inside it.
    /// `None` for numbers that make no gap.
    pub fn gap(&self) -> Option<(Vec<Item>, V2)> {
        let (z, count) = self.count;
        let (tip, root) = (self.tip.1 / 2.0, self.root.1 / 2.0);
        // with fewer teeth the outline would not close outside the tip circle
        if count < 5 || !(tip > 0.0 && root > 0.0) || (tip - root).abs() < 1e-6 {
            return None;
        }
        let inside = self.internal();
        let (small, large) = (tip.min(root), tip.max(root));
        let middle = small + (large - small) * 5.0 / 9.0;
        let half = PI / f64::from(count);
        let axis = if inside { FRAC_PI_2 } else { FRAC_PI_2 - half };
        // by their angle from the middle of the gap, in halves of the pitch angle
        let flank = |side: f64| {
            [(tip, 0.75), (middle, 0.5), (root, 0.25)].map(|(r, a)| at(r, axis + side * a * half))
        };
        let (right, left) = (flank(-1.0), flank(1.0));
        let past = self.tip.1 * if inside { PAST_INSIDE } else { PAST };
        let apex = at(past, axis);

        let mut items = Vec::new();
        let id = |s: &str| Place::Id(s.to_string());
        let line = |name: &str, a: Place, b: Place, ends: [V2; 2], construction: bool| Item::Line {
            id: name.into(),
            a,
            b,
            ends,
            construction,
        };
        let arc =
            |name: &str, center: Place, start: Place, end: Place, c: V2, s: V2, e: V2| Item::Arc {
                id: name.into(),
                center,
                start,
                end,
                center_at: c,
                start_at: s,
                end_at: e,
                clockwise: cross2(sub2(s, c), sub2(e, c)) < 0.0,
                construction: false,
            };
        // from the axis: to the middle of the gap, and to where the outline goes through
        let rays = [apex, right[0], right[1], right[2], left[2]];
        for (i, &to) in rays.iter().enumerate() {
            let ends = [[0.0, 0.0], to];
            let name = format!("l{}", i + 1);
            items.push(line(&name, id("origin"), Place::At(to), ends, true));
        }
        let (c1, c3) = (
            centre(right[0], right[1], right[2])?,
            centre(left[0], left[1], left[2])?,
        );
        let o = [0.0, 0.0];
        items.push(arc(
            "a1",
            Place::At(c1),
            id("l2.end"),
            id("l4.end"),
            c1,
            right[0],
            right[2],
        ));
        items.push(arc(
            "a2",
            id("origin"),
            id("l4.end"),
            id("l5.end"),
            o,
            right[2],
            left[2],
        ));
        items.push(arc(
            "a3",
            Place::At(c3),
            Place::At(left[0]),
            id("l5.end"),
            c3,
            left[0],
            left[2],
        ));
        items.push(line(
            "l6",
            id("l1.end"),
            id("l2.end"),
            [apex, right[0]],
            false,
        ));
        items.push(line(
            "l7",
            id("l1.end"),
            id("a3.start"),
            [apex, left[0]],
            false,
        ));
        let up = [0.0, tip];
        if !inside {
            items.push(line("l8", id("origin"), Place::At(up), [o, up], true));
        }
        let mut say = |c: Constraint| items.push(Item::Constraint(c));
        let (a, f) = (self.tip.0, self.root.0);
        let length = |end: &str, parameter: String, value: f64| Constraint::Dimension {
            entities: vec!["origin".into(), end.into()],
            measure: Some(Measure::Distance),
            parameter,
            value,
        };
        let angle = |a: &str, b: &str, degrees: f64| Constraint::Dimension {
            entities: vec![a.into(), b.into()],
            measure: Some(Measure::Angle),
            parameter: format!("{} deg / {z}", num(degrees)),
            value: degrees.to_radians() / f64::from(count),
        };
        // the y axis: the middle of the gap itself, or of the tooth beside it
        say(Constraint::LineDirection {
            line: if inside { "l1" } else { "l8" }.into(),
            vertical: true,
        });
        if !inside {
            say(length("l8.end", format!("{a} / 2"), tip));
            say(angle("l1", "l8", 180.0));
        }
        let factor = if inside { PAST_INSIDE } else { PAST };
        say(length("l1.end", format!("{a} * {}", num(factor)), past));
        say(length("l2.end", format!("{a} / 2"), tip));
        let (small, large) = if inside { (a, f) } else { (f, a) };
        say(length(
            "l3.end",
            format!("({small} * 4 + {large} * 5) / 18"),
            middle,
        ));
        say(length("l4.end", format!("{f} / 2"), root));
        say(angle("l1", "l2", 135.0));
        say(angle("l1", "l3", 90.0));
        say(angle("l1", "l4", 45.0));
        say(angle("l1", "l5", 45.0));
        say(Constraint::Coincident {
            a: "l3.end".into(),
            b: "a1".into(),
        });
        say(Constraint::Symmetric {
            a: "l2.end".into(),
            b: "a3.start".into(),
            line: "l1".into(),
        });
        say(Constraint::Equal {
            a: "a1".into(),
            b: "a3".into(),
        });
        Some((items, at(middle, axis)))
    }

    /// The outline the body is cut to the tip circle with: the ring about it out to `outer`
    /// mm from the axis, or the bore of an internal gear; and a point inside it.
    pub fn to_tip(&self, outer: f64) -> (Vec<Item>, V2) {
        let tip = self.tip.1 / 2.0;
        let circle = |id: &str, radius: f64| Item::Circle {
            id: id.into(),
            center: Place::Id("origin".into()),
            center_at: [0.0, 0.0],
            radius: num(radius),
            construction: false,
        };
        let mut items = vec![
            circle("c1", tip),
            Item::Constraint(Constraint::Dimension {
                entities: vec!["c1".into()],
                measure: Some(Measure::Diameter),
                parameter: self.tip.0.to_string(),
                value: self.tip.1,
            }),
        ];
        if self.internal() {
            return (items, [0.0, 0.0]);
        }
        items.insert(1, circle("c2", outer));
        (items, [(tip + outer) / 2.0, 0.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teeth(count: u32, tip: f64, root: f64) -> Teeth<'static> {
        Teeth {
            count: ("da_z", count),
            tip: ("da_da", tip),
            root: ("da_df", root),
        }
    }

    fn arcs(items: &[Item]) -> Vec<(V2, V2, V2)> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Arc {
                    center_at,
                    start_at,
                    end_at,
                    ..
                } => Some((*center_at, *start_at, *end_at)),
                _ => None,
            })
            .collect()
    }

    fn length(p: V2) -> f64 {
        hypot(p[0], p[1])
    }

    #[test]
    fn a_gap_is_two_arcs_and_the_root_circle() {
        for (count, tip, root) in [(22, 11.52, 9.36), (10, 12.0, 7.5), (80, 39.0, 41.25)] {
            let gear = teeth(count, tip, root);
            let (items, inside) = gear.gap().expect("a gap");
            let arcs = arcs(&items);
            assert_eq!(arcs.len(), 3);
            for (c, s, e) in &arcs {
                assert!((length(sub2(*s, *c)) - length(sub2(*e, *c))).abs() < 1e-9);
            }
            let (_, start, end) = arcs[0];
            assert!((length(start) - tip / 2.0).abs() < 1e-12);
            assert!((length(end) - root / 2.0).abs() < 1e-12);
            // the tooth takes a quarter of the pitch at the tip, the gap a quarter at the root
            let pitch = 2.0 * PI / f64::from(count);
            let wide = |a: V2, b: V2| cross2(a, b).abs().atan2(a[0] * b[0] + a[1] * b[1]);
            assert!((wide(start, arcs[2].1) - 0.75 * pitch).abs() < 1e-12);
            assert!((wide(end, arcs[2].2) - 0.25 * pitch).abs() < 1e-12);
            let (small, large) = (tip.min(root) / 2.0, tip.max(root) / 2.0);
            assert!((length(inside) - (small + (large - small) * 5.0 / 9.0)).abs() < 1e-12);
        }
    }

    #[test]
    fn a_tooth_or_an_inner_gap_stands_at_the_y_axis() {
        let (_, p) = teeth(18, 10.0, 7.75).gap().expect("a gap");
        assert!((p[1].atan2(p[0]) - (FRAC_PI_2 - PI / 18.0)).abs() < 1e-12);
        let (_, p) = teeth(60, 29.0, 31.25).gap().expect("a gap");
        assert!(p[0].abs() < 1e-12 && p[1] > 0.0);
    }

    #[test]
    fn numbers_that_make_no_gap() {
        assert!(teeth(4, 10.0, 7.0).gap().is_none());
        assert!(teeth(20, 10.0, 10.0).gap().is_none());
        assert!(teeth(20, 10.0, 0.0).gap().is_none());
    }
}
