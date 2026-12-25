//! The second try with a stored solid (docs/inventor/MAPPING.md "Vertices off their curve").
//!
//! A stored solid is written as the file has it, and a body SolidCraft reads clean stays so.
//! Of one that it says needs repair, the text with the edges ended on their vertices
//! ([`crate::ends`]) is opened too: it takes the place of the first when SolidCraft reads it
//! clean and as the same body. The checks of all systems ask here.

use crate::brep::Solid;
use crate::measure::{self, Limits, Measure, Tolerance, ABS};

/// What SolidCraft warns of an imported solid that its own check fails.
pub const NEEDS_REPAIR: &str = "needs repair before it can be modelled";

/// The code of the remark on a body that is the mended one ([`Mended::remark`]).
pub const CODE: &str = "ends-moved";

/// Whether SolidCraft says so in one of its `notes`.
pub fn needs_repair<S: AsRef<str>>(notes: &[S]) -> bool {
    notes.iter().any(|n| n.as_ref().contains(NEEDS_REPAIR))
}

/// A stored solid with its edges and their vertices meeting.
#[derive(Debug, Clone, PartialEq)]
pub struct Mended {
    /// The solid as STEP.
    pub step: String,
    /// Its tolerance, with how far an edge or a vertex was moved.
    pub tolerance: Tolerance,
    /// How many edges it is, and the furthest move (mm).
    pub edges: usize,
    pub moved_mm: f64,
}

impl Mended {
    /// `solid` mended, as STEP with the product name `name`; `None` when it has no such edge.
    pub fn of(solid: &Solid, name: &str) -> Option<Box<Mended>> {
        if solid.loose.is_empty() {
            return None;
        }
        let mended = crate::ends::on_vertices(solid);
        let moved_mm = solid.ends_moved();
        let mut tolerance = Tolerance::of(&mended);
        tolerance.mm = tolerance.mm.max(moved_mm);
        let mut step = crate::step::write(&mended, name);
        step.shrink_to_fit();
        Some(Box::new(Mended {
            step,
            tolerance,
            edges: solid.loose.len(),
            moved_mm,
        }))
    }

    /// Whether the mended solid takes the place of the stored one: SolidCraft says of that one
    /// that it needs repair (`first`) and not of the mended one (`again`), reads all of it
    /// (`solids`, `faces`: as written) and gives it the same volume, area, box and centre of
    /// mass within the limits of an exact match, the box within the move, and no larger gap
    /// between its edges and faces than that.
    pub fn stands(&self, first: &Measure, again: &Measure, solids: usize, faces: usize) -> bool {
        let limits = Limits::exact(first);
        let limits = Limits {
            bbox: ABS.max(self.moved_mm),
            ..limits
        };
        needs_repair(&first.notes)
            && !needs_repair(&again.notes)
            && measure::unusable(again, solids, faces).is_empty()
            && measure::reported_gap(again) <= measure::reported_gap(first).max(self.moved_mm)
            && again.bodies == first.bodies
            && measure::differences_within(first, Some(again), &limits).is_empty()
    }

    /// The words for the reports on a body that is the mended one.
    pub fn remark(&self) -> String {
        remark(self.edges, self.moved_mm)
    }
}

/// [`Mended::remark`] for `edges` edges in all, moved by at most `moved_mm`.
pub fn remark(edges: usize, moved_mm: f64) -> String {
    let (edges, are) = match edges {
        1 => ("1 edge".to_string(), "is"),
        n => (format!("{n} edges"), "are"),
    };
    let up = rounded_up(moved_mm);
    format!(
        "the file stores {edges} whose curve misses a vertex, and SolidCraft says that the solid \
         needs repair: {edges} {are} written with the two meeting, moved by at most {up:.1e} mm, \
         within what the file allows for them. SolidCraft reads the solid without that remark and \
         with the same volume, area and bounding box"
    )
}

/// The same for the bodies of a design, moved by at most `moved_mm`.
pub fn remark_on_bodies(moved_mm: f64) -> String {
    let up = rounded_up(moved_mm);
    format!(
        "bodies that SolidCraft says need repair, because the file stores edges whose curve \
         misses a vertex, are written with the two meeting, moved by at most {up:.1e} mm, within \
         what the file allows for them; SolidCraft reads them without that remark"
    )
}

/// A length to two digits, rounded up.
fn rounded_up(mm: f64) -> f64 {
    let digit = 10f64.powf(mm.log10().floor() - 1.0);
    (mm / digit).ceil() * digit
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn measured(volume: f64, area: f64, high: f64, warning: Option<&str>) -> Measure {
        Measure::from_reply(&json!({
            "bodies": [{ "volume_mm3": volume, "area_mm2": area, "faces": 6, "kernel": { "faces": 6, "shells": 1 },
                         "bbox": { "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, high] },
                         "center_of_mass": [0.5, 0.5, 0.5] }],
            "timeline": [{ "warning": warning }],
        }))
        .unwrap()
    }

    #[test]
    fn a_mended_solid_stands_only_for_the_same_body_read_clean() {
        let mended = Mended {
            step: String::new(),
            tolerance: Tolerance::default(),
            edges: 2,
            moved_mm: 0.002,
        };
        let repair = Some("solid #5: needs repair before it can be modelled: 1 failed test");
        let first = measured(1.0, 6.0, 1.0, repair);
        let stands = |again: &Measure| mended.stands(&first, again, 1, 6);
        assert!(stands(&measured(1.0, 6.0, 1.0, None)));
        // the box may be off by the move
        assert!(stands(&measured(1.0, 6.0, 1.0015, None)));
        assert!(!stands(&measured(1.0, 6.0, 1.0025, None)));
        assert!(!stands(&measured(1.0, 6.0, 1.0, repair)));
        assert!(!stands(&measured(1.0001, 6.0, 1.0, None)));
        assert!(!stands(&measured(1.0, 6.001, 1.0, None)));
        assert!(!stands(&measured(
            1.0,
            6.0,
            1.0,
            Some("solid #5: 1 faces turned over")
        )));
        let gap = |mm: &str| {
            let said = format!("solid #5: 1 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to {mm} mm)");
            measured(1.0, 6.0, 1.0, Some(&said))
        };
        assert!(stands(&gap("1.5e-3")));
        assert!(!stands(&gap("2.5e-3")));
        assert!(!mended.stands(&first, &measured(1.0, 6.0, 1.0, None), 1, 7));
        // a body read clean as stored is not touched
        let clean = measured(1.0, 6.0, 1.0, None);
        assert!(!mended.stands(&clean, &clean, 1, 6));
    }

    #[test]
    fn the_remark_says_how_many_edges_moved_and_how_far() {
        assert!(remark(1, 4.632e-4)
            .contains("1 edge is written with the two meeting, moved by at most 4.7e-4 mm"));
        assert!(remark(3, 0.002)
            .contains("3 edges are written with the two meeting, moved by at most 2.0e-3 mm"));
    }
}
