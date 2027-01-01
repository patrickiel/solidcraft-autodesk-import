//! The flange the pulley generator puts on a side of a belt pulley, as a sketch driven by the
//! generator's own parameters (docs/inventor/FORMAT.md "Pulley flange",
//! docs/inventor/MAPPING.md "Pulley flange").

use crate::geom::V2;
use crate::keyway::{along, arc, distance, id, line, Given};
use crate::model::{Constraint, Item, Measure, Place};

/// Half of the section of a flange through the axis: a disc as thick as `width` whose rim
/// leans away from the belt by `lean`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rim<'a> {
    pub width: Given<'a>,
    /// how far the rim stands over `base`
    pub height: Given<'a>,
    /// diameter of the flat part
    pub base: Given<'a>,
    /// name and radians
    pub lean: (&'a str, f64),
}

impl Rim<'_> {
    /// The outline, in a sketch that starts where the axis meets the pulley's side, x away from
    /// the axis and y away from the pulley, and a point inside it. `None` for numbers that make
    /// none.
    pub fn outline(&self) -> Option<(Vec<Item>, V2)> {
        let (w, r) = (self.width.1, self.base.1 / 2.0);
        let out = r + self.height.1;
        let (sin, cos) = self.lean.1.sin_cos();
        // where the bend ends and the straight rim starts
        let bent = [r + w * sin, w - w * cos];
        let sound = w > 1e-6 && r > 1e-6 && (0.0..1.5).contains(&self.lean.1);
        if !sound || out - bent[0] < 1e-6 {
            return None;
        }
        let o = [0.0, 0.0];
        let top = [0.0, w];
        let reach = format!("{} / 2 + {}", self.base.0, self.height.0);
        let inside = [r / 2.0, w / 2.0];
        if self.lean.1 < 1e-9 {
            let (a, b) = ([out, 0.0], [out, w]);
            return Some((
                vec![
                    line("l1", id("origin"), Place::At(a), [o, a], false),
                    line("l2", id("l1.end"), Place::At(b), [a, b], false),
                    line("l3", id("l2.end"), Place::At(top), [b, top], false),
                    line("l4", id("l3.end"), id("origin"), [top, o], false),
                    along("l1", false),
                    along("l2", true),
                    along("l3", false),
                    along("l4", true),
                    distance("origin", "l1.end", reach, out),
                    distance("origin", "l3.end", self.width.0.to_string(), w),
                ],
                inside,
            ));
        }
        let flat = [r, 0.0];
        let edge = [out, bent[1] + (out - bent[0]) * sin / cos];
        let back = [edge[0] - w * sin, edge[1] + w * cos];
        // the bend turns about the corner on the other side
        let corner = [r, w];
        let mut bend = arc(
            "a1",
            corner,
            (id("l1.end"), flat),
            (id("l2.start"), bent),
        );
        if let Item::Arc { center, .. } = &mut bend {
            *center = id("l4.end");
        }
        let dimension = |entities: [&str; 2], measure, parameter: String, value| {
            Item::Constraint(Constraint::Dimension {
                entities: entities.map(String::from).to_vec(),
                measure: Some(measure),
                parameter,
                value,
            })
        };
        let tangent = |line: &str| {
            Item::Constraint(Constraint::Tangent {
                a: line.into(),
                b: "a1".into(),
            })
        };
        let square = |a: &str, b: &str| {
            Item::Constraint(Constraint::Perpendicular {
                a: a.into(),
                b: b.into(),
            })
        };
        let items = vec![
            line("l1", id("origin"), Place::At(flat), [o, flat], false),
            line("l2", Place::At(bent), Place::At(edge), [bent, edge], false),
            line("l3", id("l2.end"), Place::At(back), [edge, back], false),
            line("l4", id("l3.end"), Place::At(corner), [back, corner], false),
            line("l5", id("l4.end"), Place::At(top), [corner, top], false),
            line("l6", id("l5.end"), id("origin"), [top, o], false),
            bend,
            along("l1", false),
            along("l5", false),
            along("l6", true),
            tangent("l1"),
            tangent("l2"),
            square("l2", "l3"),
            square("l3", "l4"),
            distance("origin", "l1.end", format!("{} / 2", self.base.0), r),
            distance("origin", "l5.end", self.width.0.to_string(), w),
            dimension(["origin", "l2.end"], Measure::Horizontal, reach, out),
            dimension(
                ["l1", "l2"],
                Measure::Angle,
                self.lean.0.to_string(),
                self.lean.1,
            ),
        ];
        Some((items, inside))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rim(height: f64, lean: f64) -> Rim<'static> {
        Rim {
            width: ("wf", 1.0),
            height: ("hf", height),
            base: ("D0", 75.394372684),
            lean: ("ang", lean.to_radians()),
        }
    }

    fn corners(items: &[Item]) -> Vec<V2> {
        let of = |i: &Item| match i {
            Item::Line { ends, .. } => Some(ends[1]),
            _ => None,
        };
        items.iter().filter_map(of).collect()
    }

    /// The corners `Synchrone Riemenscheibe12.ipt` stores, its side at 5.75 mm.
    #[test]
    fn a_rim_leans_about_the_corner_behind_it() {
        let (items, _) = rim(1.2, 10.0).outline().expect("a rim");
        let stored = [[38.8972, 0.1962], [38.7235, 1.181], [37.6972, 1.0]];
        for (found, stored) in corners(&items)[1..4].iter().zip(stored) {
            assert!((0..2).all(|i| (found[i] - stored[i]).abs() < 1e-4), "{found:?}");
        }
    }

    #[test]
    fn a_rim_without_a_lean_is_a_disc() {
        let (items, _) = rim(3.0, 0.0).outline().expect("a disc");
        assert_eq!(corners(&items).len(), 4);
        // no higher than its bend
        assert!(rim(0.1, 10.0).outline().is_none());
        assert!(rim(1.2, 90.0).outline().is_none());
    }
}
