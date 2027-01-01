//! The keyways the shaft and hub generators cut, as sketches driven by the generators' own
//! parameters (docs/inventor/FORMAT.md "Shaft keyway, hub keyway", docs/inventor/MAPPING.md
//! "Shaft keyway, hub keyway").

use crate::geom::V2;
use crate::model::{Constraint, Item, Measure, Place};

/// A parameter by its name with its value in mm.
pub type Given<'a> = (&'a str, f64);

pub(crate) fn id(s: &str) -> Place {
    Place::Id(s.to_string())
}

pub(crate) fn line(name: &str, a: Place, b: Place, ends: [V2; 2], construction: bool) -> Item {
    Item::Line {
        id: name.into(),
        a,
        b,
        ends,
        construction,
    }
}

/// An arc run through against the clock.
pub(crate) fn arc(name: &str, center_at: V2, start: (Place, V2), end: (Place, V2)) -> Item {
    Item::Arc {
        id: name.into(),
        center: Place::At(center_at),
        start: start.0,
        end: end.0,
        center_at,
        start_at: start.1,
        end_at: end.1,
        clockwise: false,
        construction: false,
    }
}

pub(crate) fn distance(a: &str, b: &str, parameter: String, value: f64) -> Item {
    Item::Constraint(Constraint::Dimension {
        entities: vec![a.into(), b.into()],
        measure: Some(Measure::Distance),
        parameter,
        value,
    })
}

pub(crate) fn along(line: &str, vertical: bool) -> Item {
    Item::Constraint(Constraint::LineDirection {
        line: line.into(),
        vertical,
    })
}

fn on(a: &str, b: &str) -> Item {
    Item::Constraint(Constraint::Coincident {
        a: a.into(),
        b: b.into(),
    })
}

/// A keyway in a shaft with both ends round, seen from outside.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot<'a> {
    pub width: Given<'a>,
    /// the whole length, with the two round ends
    pub length: Given<'a>,
    /// from the plane it is measured from to its near end
    pub offset: Given<'a>,
}

impl Slot<'_> {
    /// The outline, in a sketch that starts in the plane the offset counts from and whose x
    /// axis runs along the shaft, and a point inside it. `None` for numbers that make none.
    pub fn outline(&self) -> Option<(Vec<Item>, V2)> {
        let (b, gl, x) = (self.width.0, self.length.0, self.offset.0);
        let half = self.width.1 / 2.0;
        let near = self.offset.1 + half;
        let far = self.offset.1 + self.length.1 - half;
        if !(half > 0.0 && near > 1e-6 && far - near > 1e-6) {
            return None;
        }
        let (c1, c2) = ([near, 0.0], [far, 0.0]);
        let (p1, p2) = ([near, half], [near, -half]);
        let (p3, p4) = ([far, -half], [far, half]);
        let aligned = |a: &str, b: &str| {
            Item::Constraint(Constraint::PointsAligned {
                a: a.into(),
                b: b.into(),
                vertical: true,
            })
        };
        let items = vec![
            line("l1", id("origin"), Place::At(c2), [[0.0, 0.0], c2], true),
            arc("a1", c1, (Place::At(p1), p1), (Place::At(p2), p2)),
            Item::Arc {
                id: "a2".into(),
                center: id("l1.end"),
                start: Place::At(p3),
                end: Place::At(p4),
                center_at: c2,
                start_at: p3,
                end_at: p4,
                clockwise: false,
                construction: false,
            },
            line("l2", id("a1.end"), id("a2.start"), [p2, p3], false),
            line("l3", id("a2.end"), id("a1.start"), [p4, p1], false),
            along("l1", false),
            on("a1.center", "l1"),
            distance("origin", "a1.center", format!("{x} + {b} / 2"), near),
            distance("origin", "l1.end", format!("{x} + {gl} - {b} / 2"), far),
            // the arcs say the rest: their ends stand as far from their centres
            aligned("a1.start", "a1.center"),
            aligned("a1.end", "a1.center"),
            aligned("a2.start", "l1.end"),
            aligned("a2.end", "l1.end"),
            along("l2", false),
            distance("a1.start", "a1.end", b.to_string(), 2.0 * half),
        ];
        Some((items, [(near + far) / 2.0, 0.0]))
    }
}

/// A keyway in the bore of a hub, seen along the axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Groove<'a> {
    pub bore: Given<'a>,
    pub width: Given<'a>,
    /// from the bore's wall
    pub depth: Given<'a>,
    /// of the two corners at the floor
    pub corner: Option<Given<'a>>,
}

impl Groove<'_> {
    /// The circle the bore is cut to where the hub has a smaller one, and a point inside it.
    pub fn circle(&self) -> (Vec<Item>, V2) {
        let circle = Item::Circle {
            id: "c1".into(),
            center: id("origin"),
            center_at: [0.0, 0.0],
            radius: self.bore.1 / 2.0,
            construction: false,
        };
        let diameter = Item::Constraint(Constraint::Dimension {
            entities: vec!["c1".into()],
            measure: Some(Measure::Diameter),
            parameter: self.bore.0.to_string(),
            value: self.bore.1,
        });
        (vec![circle, diameter], [0.0, 0.0])
    }

    /// The outline, in a sketch about the bore's axis whose y axis points at the middle of
    /// the keyway, and a point inside it. It starts at the axis: the bore is empty.
    pub fn outline(&self) -> Option<(Vec<Item>, V2)> {
        let (d, b, t) = (self.bore.0, self.width.0, self.depth.0);
        let half = self.width.1 / 2.0;
        let floor = self.bore.1 / 2.0 + self.depth.1;
        let r = self.corner.map_or(0.0, |c| c.1);
        if !(half > 0.0 && self.depth.1 > 0.0 && 2.0 * half < self.bore.1) {
            return None;
        }
        // the corners leave something of the floor and of the sides
        if self.corner.is_some() && !(r > 0.0 && r < half - 1e-6 && r < self.depth.1) {
            return None;
        }
        let (a, z) = ([-half, 0.0], [half, 0.0]);
        let (right, left) = ([half, floor - r], [-half, floor - r]);
        let (top_right, top_left) = ([half - r, floor], [r - half, floor]);
        let top = [0.0, floor];
        let mut items = vec![
            line("l1", id("origin"), Place::At(top), [[0.0, 0.0], top], true),
            line("l2", Place::At(a), Place::At(z), [a, z], false),
            line("l3", id("l2.end"), Place::At(right), [z, right], false),
        ];
        if self.corner.is_some() {
            let (c1, c2) = ([half - r, floor - r], [r - half, floor - r]);
            items.extend([
                arc(
                    "a1",
                    c1,
                    (id("l3.end"), right),
                    (Place::At(top_right), top_right),
                ),
                arc(
                    "a2",
                    c2,
                    (Place::At(top_left), top_left),
                    (Place::At(left), left),
                ),
                line(
                    "l4",
                    id("a1.end"),
                    id("a2.start"),
                    [top_right, top_left],
                    false,
                ),
                line("l5", id("a2.end"), id("l2.start"), [left, a], false),
            ]);
        } else {
            items.extend([
                line("l4", id("l3.end"), Place::At(left), [right, left], false),
                line("l5", id("l4.end"), id("l2.start"), [left, a], false),
            ]);
        }
        items.extend([
            along("l1", true),
            distance("origin", "l1.end", format!("{d} / 2 + {t}"), floor),
            Item::Constraint(Constraint::Symmetric {
                a: "l2.start".into(),
                b: "l2.end".into(),
                line: "l1".into(),
            }),
            on("origin", "l2"),
            distance("l2.start", "l2.end", b.to_string(), 2.0 * half),
            along("l3", true),
            along("l4", false),
            along("l5", true),
            on("l1.end", "l4"),
        ]);
        if let Some((parameter, value)) = self.corner {
            for (arc, one, two) in [("a1", "l3", "l4"), ("a2", "l4", "l5")] {
                for line in [one, two] {
                    items.push(Item::Constraint(Constraint::Tangent {
                        a: line.into(),
                        b: arc.into(),
                    }));
                }
            }
            items.push(Item::Constraint(Constraint::Dimension {
                entities: vec!["a1".into()],
                measure: Some(Measure::Radius),
                parameter: parameter.to_string(),
                value,
            }));
            items.push(Item::Constraint(Constraint::Equal {
                a: "a1".into(),
                b: "a2".into(),
            }));
        }
        Some((items, [0.0, floor / 2.0]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::hypot;

    /// The outline's pieces as (start, end), in the order of their run.
    fn pieces(items: &[Item]) -> Vec<(V2, V2)> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Line {
                    ends,
                    construction: false,
                    ..
                } => Some((ends[0], ends[1])),
                Item::Arc {
                    start_at,
                    end_at,
                    center_at,
                    ..
                } => {
                    let r = |p: &V2| hypot(p[0] - center_at[0], p[1] - center_at[1]);
                    assert!((r(start_at) - r(end_at)).abs() < 1e-12);
                    Some((*start_at, *end_at))
                }
                _ => None,
            })
            .collect()
    }

    fn closed(items: &[Item]) -> usize {
        let pieces = pieces(items);
        for (_, end) in &pieces {
            let next = pieces.iter().filter(|(start, _)| start == end).count();
            assert_eq!(next, 1, "{end:?}");
        }
        pieces.len()
    }

    fn slot(offset: f64, length: f64) -> Slot<'static> {
        Slot {
            width: ("da_b", 2.0),
            length: ("da_gl", length),
            offset: ("da_X", offset),
        }
    }

    #[test]
    fn a_slot_has_two_round_ends_within_its_length() {
        let (items, inside) = slot(0.9486, 10.0).outline().expect("a slot");
        assert_eq!(closed(&items), 4);
        assert!((inside[0] - 5.9486).abs() < 1e-12);
        let ends: Vec<f64> = pieces(&items).iter().map(|(s, _)| s[0]).collect();
        let near = ends.iter().copied().fold(f64::INFINITY, f64::min);
        let far = ends.iter().copied().fold(0.0, f64::max);
        assert!((near - 1.9486).abs() < 1e-12 && (far - 9.9486).abs() < 1e-12);
        // no longer than wide, or from before the plane
        assert!(slot(1.0, 2.0).outline().is_none());
        assert!(slot(-1.0, 10.0).outline().is_none());
    }

    #[test]
    fn a_groove_ends_its_depth_outside_the_bore() {
        let mut groove = Groove {
            bore: ("da_d", 20.0),
            width: ("da_b", 6.0),
            depth: ("da_t", 1.8),
            corner: None,
        };
        let (items, inside) = groove.outline().expect("a groove");
        assert_eq!(closed(&items), 4);
        assert_eq!(inside, [0.0, 5.9]);
        let (bore, _) = groove.circle();
        assert!(matches!(&bore[0], Item::Circle { radius, .. } if *radius == 10.0));
        assert!(pieces(&items).contains(&([3.0, 11.8], [-3.0, 11.8])));
        groove.corner = Some(("da_RR", 0.16));
        let (items, _) = groove.outline().expect("a groove");
        assert_eq!(closed(&items), 6);
        for corner in [0.0, 1.8, 3.0] {
            groove.corner = Some(("da_RR", corner));
            assert!(groove.outline().is_none(), "{corner}");
        }
        groove.corner = None;
        groove.width.1 = 20.0;
        assert!(groove.outline().is_none());
    }
}
