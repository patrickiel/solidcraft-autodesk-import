//! Checking a rebuild against the solid stored in the file (docs/inventor/MAPPING.md "Checking a
//! rebuild"). The reference is the stored solid, written as STEP and measured by SolidCraft
//! like the rebuild: [`Measure`] and [`differences`]. Only when the stored solid cannot be
//! carried over is the bounding box of its vertices used ([`bounding_box`], [`compare`]); that
//! check is weak ("bbox only") and never makes a part correct.

use crate::geom::{num, V3};
use crate::model::{FeatureNote, Loss, SolidEffect};

const MARK: &[u8] = b"\x0d\x05point";

/// Prefix of every verdict and note that rests on the bounding box of stored vertices alone.
pub const BBOX_ONLY: &str = "bbox only";

pub use autodesk_core::measure::*;

/// Whether the stored-solid reader's reasons (`inventor_core::reference`) say only that the file
/// holds no solid body: every body was read and none is a solid of the part.
pub fn no_solid(blocked: &[String]) -> bool {
    matches!(blocked, [only] if only == crate::brep::NO_SOLID)
}

/// For a file with no solid body ([`no_solid`]): whether the rebuild `got` has a solid body
/// (one SolidCraft does not report as not closed). The verdict is **no solid** when it has
/// none, and the rebuild differs when it has one: nothing in the file stands for it.
pub fn builds_solid(got: Option<&Measure>) -> bool {
    got.is_some_and(|g| g.closed > 0)
}

/// What the report says when the file holds no solid body and the rebuild builds one.
pub fn solid_where_none(got: &Measure) -> String {
    format!(
        "the history builds {} solid bod{} ({:.4} mm³) where the file holds no solid body",
        got.closed,
        if got.closed == 1 { "y" } else { "ies" },
        got.volume
    )
}

/// What the comparison in SolidCraft gave, as far as the choice between the history and the
/// exact body looks at it ([`given`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// The stored solid cannot be carried over, or SolidCraft does not read it right
    /// ([`unusable`]).
    NoReference,
    /// The file holds no solid body ([`no_solid`]) and the history builds none: nothing is
    /// compared, and nothing is wrong.
    NoSolid,
    /// The file holds no solid body, but the history builds one ([`builds_solid`]): it
    /// differs, and there is no exact body to give in its place.
    SolidWhereNone,
    /// Both were measured: [`verdict`].
    Compared(Verdict),
    /// The history or the stored solid could not be measured at all.
    Failed,
}

/// The design the importer hands the user, and why (docs/inventor/MAPPING.md "What the user gets").
/// The plugin decides with [`given`]; `autodesk2sc --as-plugin` reports the same for the check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    /// The history: it equals the stored solid and no feature that counts was lost
    /// ([`lost_that_count`]).
    HistoryExact,
    /// As [`Given::HistoryExact`], but the history is nothing but bodies brought in whole.
    HistoryImportOnly,
    /// The history: it equals the stored solid within its tolerance and no feature that
    /// counts was lost.
    HistoryWithinTolerance,
    /// The history, unchecked: there is no reference.
    HistoryNoReference,
    /// The history (sketches, parameters, what was converted): the file holds no solid and
    /// the history builds none, so there is nothing to compare.
    HistoryNoSolid,
    /// The history, although it builds a solid where the file holds none: there is no exact
    /// body to give in its place.
    HistorySolidWhereNone,
    /// The history, unchecked: nothing could be measured, and no feature that counts was lost.
    HistoryNotChecked,
    /// The exact body: the history differs from the stored solid.
    ExactBodyDiffers,
    /// The exact body: the history equals the stored solid (or is within its tolerance), but
    /// a feature was lost that changed the solid, or of which that is not known.
    ExactBodyLost,
    /// The exact body: nothing could be measured, and a feature that counts was lost.
    ExactBodyNotChecked,
    /// The exact body, with the history not checked at all: the user asked for the exact
    /// solid only (`selfcheck::unchecked`).
    ExactBodyUnchecked,
}

impl Given {
    /// Whether the user gets the exact body in place of the history (before the plugin's
    /// option `content` set to `history`).
    pub fn exact_body(self) -> bool {
        matches!(
            self,
            Given::ExactBodyDiffers
                | Given::ExactBodyLost
                | Given::ExactBodyNotChecked
                | Given::ExactBodyUnchecked
        )
    }

    /// As written in the check's reports: `history`, `import only`, `history unchecked`
    /// or `exact body`.
    pub fn as_str(self) -> &'static str {
        match self {
            Given::HistoryExact | Given::HistoryWithinTolerance => "history",
            Given::HistoryImportOnly => "import only",
            Given::HistoryNoReference
            | Given::HistoryNoSolid
            | Given::HistorySolidWhereNone
            | Given::HistoryNotChecked => "history unchecked",
            Given::ExactBodyDiffers
            | Given::ExactBodyLost
            | Given::ExactBodyNotChecked
            | Given::ExactBodyUnchecked => "exact body",
        }
    }

    /// The reason, as written in the check's reports.
    pub fn reason(self) -> &'static str {
        match self {
            Given::HistoryExact | Given::HistoryImportOnly => "exact",
            Given::HistoryWithinTolerance => "within tolerance",
            Given::HistoryNoReference => "no reference",
            Given::HistoryNoSolid => "no solid",
            Given::HistorySolidWhereNone => "a solid where the file has none",
            Given::HistoryNotChecked => "not measured, no feature lost",
            Given::ExactBodyDiffers => "differs",
            Given::ExactBodyLost => "a feature lost",
            Given::ExactBodyNotChecked => "not measured, a feature lost",
            Given::ExactBodyUnchecked => "not checked, on request",
        }
    }
}

/// Which design the user gets: the history only when it was compared with the stored solid,
/// equals it (or is within its tolerance) and no feature was `lost` that counts
/// ([`lost_that_count`]: one that changed a solid of the part, or of which the stored
/// history does not prove that it did not); unchecked when there is nothing to compare with,
/// or when nothing could be measured and no such feature was lost; otherwise the exact body.
/// `import_only`: `Part::import_only`.
pub fn given(checked: Checked, lost: bool, import_only: bool) -> Given {
    match checked {
        Checked::NoReference => Given::HistoryNoReference,
        Checked::NoSolid => Given::HistoryNoSolid,
        Checked::SolidWhereNone => Given::HistorySolidWhereNone,
        Checked::Compared(Verdict::Exact) if !lost && import_only => Given::HistoryImportOnly,
        Checked::Compared(Verdict::Exact) if !lost => Given::HistoryExact,
        Checked::Compared(Verdict::WithinTolerance) if !lost => Given::HistoryWithinTolerance,
        Checked::Compared(Verdict::Differs) => Given::ExactBodyDiffers,
        Checked::Compared(_) => Given::ExactBodyLost,
        Checked::Failed if !lost => Given::HistoryNotChecked,
        Checked::Failed => Given::ExactBodyNotChecked,
    }
}

/// Every feature that is lost: those noted as not carried over, and the subject of every
/// `dropped` loss with a code `feature…` or `mirror-source`. Which of them stand in the way
/// of the history: [`lost_that_count`].
pub fn lost_features<'a>(
    features: &[FeatureNote],
    losses: impl IntoIterator<Item = &'a Loss>,
) -> Vec<String> {
    lost(features, losses, false)
}

/// The lost features that count for [`given`]: those of [`lost_features`] without the
/// features of which the history kept with the stored solid proves that they left every
/// solid of the part as it was (`FeatureNote::solid`, [`SolidEffect::unchanged`]: no step, no
/// part solid changed, or faces divided only). A feature that changed a solid counts, also
/// when a later one undid it; so does one of which the history does not say, and one that
/// SolidCraft refused or that lost a source (it is in the design, not as the file has it).
pub fn lost_that_count<'a>(
    features: &[FeatureNote],
    losses: impl IntoIterator<Item = &'a Loss>,
) -> Vec<String> {
    lost(features, losses, true)
}

fn lost<'a>(
    features: &[FeatureNote],
    losses: impl IntoIterator<Item = &'a Loss>,
    counting: bool,
) -> Vec<String> {
    // every lost feature of that name is proven to have left the solid as it was
    let proven = |name: &str| {
        let mut noted = features
            .iter()
            .filter(|f| f.lost.is_some() && f.name == name)
            .peekable();
        counting
            && noted.peek().is_some()
            && noted.all(|f| f.solid.as_ref().is_some_and(SolidEffect::unchanged))
    };
    let mut names: Vec<String> = Vec::new();
    for f in features.iter().filter(|f| f.lost.is_some()) {
        if !proven(&f.name) && !names.contains(&f.name) {
            names.push(f.name.clone());
        }
    }
    for l in losses {
        let on_feature = l.code.starts_with("feature") || l.code == "mirror-source";
        // the loss that says a proven feature is not carried over
        let own = matches!(l.code, "feature-kind" | "feature-error") && proven(&l.subject);
        if l.severity == "dropped" && on_feature && !own && !names.contains(&l.subject) {
            names.push(l.subject.clone());
        }
    }
    names
}

/// x, y, z (cm) of the vertex record whose fields start at `pos`.
fn vertex_after(data: &[u8], pos: usize) -> Option<V3> {
    let end = (pos + 40).min(data.len());
    // walk the tagged fields in front of the position
    let mut p = Some(pos);
    while let Some(q) = p {
        if q >= end {
            break;
        }
        match data[q] {
            0x13 | 0x14 => break,
            0x0c | 0x04 => p = Some(q + 5),
            _ => p = None,
        }
    }
    // unknown field in front: plain search
    let p = match p {
        Some(q) if q < end => q,
        _ => (pos..end).find(|&q| matches!(data[q], 0x13 | 0x14))?,
    };
    let bytes = data.get(p + 1..p + 25)?;
    let mut xyz = [0.0; 3];
    for (i, c) in bytes.as_chunks::<8>().0.iter().enumerate() {
        xyz[i] = f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
    }
    xyz.iter()
        .all(|v| v.is_finite() && v.abs() < 1e6)
        .then_some(xyz)
}

/// All vertex positions (mm) found in the inflated solid segment.
pub fn vertices(brep: &[u8]) -> Vec<V3> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos + MARK.len() <= brep.len() {
        if brep[pos..].starts_with(MARK) {
            pos += MARK.len();
            if let Some(v) = vertex_after(brep, pos) {
                out.push([v[0] * 10.0, v[1] * 10.0, v[2] * 10.0]);
            }
        } else {
            // on to the next byte that can start the mark (the segment is tens of MB)
            let rest = &brep[pos + 1..];
            pos += 1 + rest
                .iter()
                .position(|&b| b == MARK[0])
                .unwrap_or(rest.len());
        }
    }
    out
}

/// `[min, max]` in mm, or `None` when the segment has no vertices.
pub fn bounding_box(brep: &[u8]) -> Option<[V3; 2]> {
    let pts = vertices(brep);
    if pts.is_empty() {
        return None;
    }
    let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in &pts {
        for i in 0..3 {
            b[0][i] = b[0][i].min(p[i]);
            b[1][i] = b[1][i].max(p[i]);
        }
    }
    Some([b[0].map(num_keep_sign), b[1].map(num_keep_sign)])
}

fn num_keep_sign(v: f64) -> f64 {
    num(v)
}

/// The weak fallback when the stored solid cannot be carried over: how a rebuilt bounding box
/// relates to the box of the stored vertices: `match`, `contains` (the rebuild reaches at least
/// as far), `inside` (the rebuild is smaller), `differs` or `unknown`. Shown as
/// `bbox only: <result>` ([`bbox_only`]); never a reason to call a part correct.
pub fn bbox_only(file: Option<&[V3; 2]>, built: Option<&[V3; 2]>) -> String {
    format!("{BBOX_ONLY}: {}", compare(file, built, ABS))
}

/// See [`bbox_only`].
pub fn compare(file: Option<&[V3; 2]>, built: Option<&[V3; 2]>, tol: f64) -> &'static str {
    let (Some([alo, ahi]), Some([blo, bhi])) = (file, built) else {
        return "unknown";
    };
    if (0..3).all(|i| (alo[i] - blo[i]).abs() <= tol && (ahi[i] - bhi[i]).abs() <= tol) {
        "match"
    } else if (0..3).all(|i| blo[i] <= alo[i] + tol && bhi[i] >= ahi[i] - tol) {
        "contains"
    } else if (0..3).all(|i| blo[i] >= alo[i] - tol && bhi[i] <= ahi[i] + tol) {
        "inside"
    } else {
        "differs"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::SplineSurface;
    use serde_json::{json, Value};

    #[test]
    fn what_the_user_is_given() {
        use Checked::*;
        let (exact, near, off) = (
            Compared(Verdict::Exact),
            Compared(Verdict::WithinTolerance),
            Compared(Verdict::Differs),
        );
        // the history only when it was compared, is equal and nothing was lost
        assert_eq!(given(exact, false, false), Given::HistoryExact);
        assert_eq!(given(near, false, false), Given::HistoryWithinTolerance);
        assert_eq!(given(exact, false, true), Given::HistoryImportOnly);
        assert_eq!(given(near, false, true), Given::HistoryWithinTolerance);
        // equal with a feature lost: the exact body, and that is the reason
        assert_eq!(given(exact, true, false), Given::ExactBodyLost);
        assert_eq!(given(exact, true, true), Given::ExactBodyLost);
        assert_eq!(given(near, true, false), Given::ExactBodyLost);
        // a difference is the reason whether or not a feature was lost
        assert_eq!(given(off, false, false), Given::ExactBodyDiffers);
        assert_eq!(given(off, true, true), Given::ExactBodyDiffers);
        // nothing to compare with: the history, never the exact body
        assert_eq!(given(NoReference, false, false), Given::HistoryNoReference);
        assert_eq!(given(NoReference, true, false), Given::HistoryNoReference);
        // no solid in the file: the history whatever it builds, never the exact body (there is none)
        for lost in [false, true] {
            assert_eq!(given(NoSolid, lost, false), Given::HistoryNoSolid);
            assert_eq!(
                given(SolidWhereNone, lost, false),
                Given::HistorySolidWhereNone
            );
        }
        assert_eq!(
            (
                Given::HistoryNoSolid.as_str(),
                Given::HistoryNoSolid.reason()
            ),
            ("history unchecked", "no solid")
        );
        assert!(!Given::HistorySolidWhereNone.exact_body());
        // nothing measured: the conservative rule
        assert_eq!(given(Failed, false, false), Given::HistoryNotChecked);
        assert_eq!(given(Failed, true, false), Given::ExactBodyNotChecked);
        for g in [
            Given::ExactBodyDiffers,
            Given::ExactBodyLost,
            Given::ExactBodyNotChecked,
        ] {
            assert!(g.exact_body());
            assert_eq!(g.as_str(), "exact body");
        }
        for g in [
            Given::HistoryExact,
            Given::HistoryImportOnly,
            Given::HistoryWithinTolerance,
            Given::HistoryNoReference,
            Given::HistoryNotChecked,
        ] {
            assert!(!g.exact_body());
        }
        assert_eq!(Given::HistoryExact.as_str(), "history");
        assert_eq!(Given::HistoryImportOnly.as_str(), "import only");
        assert_eq!(Given::HistoryNoReference.as_str(), "history unchecked");
        assert_eq!(Given::ExactBodyLost.reason(), "a feature lost");
    }

    #[test]
    fn lost_features_that_left_the_solid_do_not_count() {
        let note = |name: &str, solid: Option<SolidEffect>| FeatureNote {
            name: name.into(),
            kind: "other",
            lost: Some("its kind is not carried over".into()),
            index: Some(7),
            solid,
        };
        let loss = |severity, subject: &str, code| Loss {
            severity,
            subject: subject.into(),
            message: String::new(),
            code,
        };
        let features = [
            FeatureNote {
                name: "Extrusion1".into(),
                kind: "extrude",
                lost: None,
                index: Some(1),
                solid: None,
            },
            note("Split1", Some(SolidEffect::FacesDivided)),
            note("ExtrusionSrf1", Some(SolidEffect::NoSolidChanged)),
            note("Srf1::Derived", Some(SolidEffect::NoStep)),
            note(
                "Extrusion7",
                Some(SolidEffect::Changed(
                    "a step that is or may be its own changed the shape of a solid of the part"
                        .into(),
                )),
            ),
            note(
                "Sculpt1",
                Some(SolidEffect::NotKnown(
                    "the file keeps no history of its solid".into(),
                )),
            ),
            note("Loft1", None),
        ];
        let own: Vec<Loss> = features[1..]
            .iter()
            .map(|f| loss("dropped", &f.name, "feature-kind"))
            .collect();
        // all are lost; only those that changed the solid, or may have, count
        assert_eq!(
            lost_features(&features, &own),
            [
                "Split1",
                "ExtrusionSrf1",
                "Srf1::Derived",
                "Extrusion7",
                "Sculpt1",
                "Loft1"
            ]
        );
        assert_eq!(
            lost_that_count(&features, &own),
            ["Extrusion7", "Sculpt1", "Loft1"]
        );
        assert!(lost_that_count(&features[..4], &own[..3]).is_empty());
        // the rule itself: a proven feature alone leaves the history, with the others it does not
        let exact = Checked::Compared(Verdict::Exact);
        assert_eq!(
            given(
                exact,
                !lost_that_count(&features[..4], &own[..3]).is_empty(),
                false
            ),
            Given::HistoryExact
        );
        assert_eq!(
            given(
                Checked::Failed,
                !lost_that_count(&features[..4], &own[..3]).is_empty(),
                false
            ),
            Given::HistoryNotChecked
        );
        assert_eq!(
            given(exact, !lost_that_count(&features, &own).is_empty(), false),
            Given::ExactBodyLost
        );
        // a feature of the same name that is not proven counts, and so the name
        let twice = [
            features[1].clone(),
            note("Split1", Some(SolidEffect::Changed(String::new()))),
        ];
        assert_eq!(lost_that_count(&twice, &own[..1]), ["Split1"]);
        // what SolidCraft refused or what lost a source counts whatever the name's note says
        let more = [
            loss("dropped", "Split1", "feature-refused"),
            loss("dropped", "Mirror1", "mirror-source"),
        ];
        assert_eq!(
            lost_that_count(&features[..2], own[..1].iter().chain(&more)),
            ["Split1", "Mirror1"]
        );
        assert_eq!(SolidEffect::FacesDivided.as_str(), "unchanged");
        assert_eq!(SolidEffect::Changed(String::new()).as_str(), "changed");
        assert_eq!(SolidEffect::NotKnown(String::new()).finding(), "not known");
    }

    #[test]
    fn features_that_count_as_lost() {
        let note = |name: &str, lost: Option<&str>| FeatureNote {
            name: name.into(),
            kind: "extrude",
            lost: lost.map(str::to_string),
            index: None,
            solid: None,
        };
        let loss = |severity, subject: &str, code| Loss {
            severity,
            subject: subject.into(),
            message: String::new(),
            code,
        };
        let features = [
            note("Extrusion1", None),
            note("Loft1", Some("not converted")),
        ];
        let losses = [
            loss("dropped", "Loft1", "feature-unsupported"), // named once
            loss("dropped", "Fillet2", "feature-refused"),
            loss("dropped", "Mirror1", "mirror-source"),
            loss("degraded", "Extrusion1", "feature-extent"), // degraded: not lost
            loss("dropped", "Sketch3", "constraint-refused"), // not a feature
        ];
        assert_eq!(
            lost_features(&features, &losses),
            ["Loft1", "Fillet2", "Mirror1"]
        );
        // without a note on what the feature did to the solid every one of them counts
        assert_eq!(
            lost_that_count(&features, &losses),
            ["Loft1", "Fillet2", "Mirror1"]
        );
        assert!(lost_features(&features[..1], &losses[3..]).is_empty());
    }

    fn vertex(fields: &[u8], xyz: [f64; 3]) -> Vec<u8> {
        let mut v = MARK.to_vec();
        v.extend_from_slice(fields);
        v.push(0x13);
        for c in xyz {
            v.extend_from_slice(&c.to_le_bytes());
        }
        v
    }

    #[test]
    fn box_of_vertices() {
        let mut data = b"junk".to_vec();
        data.extend(vertex(&[], [0.0, 1.0, -2.0]));
        data.extend(vertex(
            &[0x0c, 1, 0, 0, 0, 0x04, 2, 0, 0, 0],
            [3.0, 0.5, 0.0],
        ));
        data.extend(vertex(&[0x55, 0x66], [-1.0, 0.0, 0.25]));
        assert_eq!(vertices(&data).len(), 3);
        assert_eq!(
            bounding_box(&data),
            Some([[-10.0, 0.0, -20.0], [30.0, 10.0, 2.5]])
        );
        assert_eq!(bounding_box(b"nothing here"), None);
    }

    #[test]
    fn comparing() {
        let a = [[0.0, 0.0, 0.0], [10.0, 10.0, 10.0]];
        assert_eq!(
            compare(
                Some(&a),
                Some(&[[0.0, 0.0, 0.0002], [10.0, 10.0, 10.0]]),
                1e-3
            ),
            "match"
        );
        assert_eq!(
            compare(
                Some(&a),
                Some(&[[-1.0, 0.0, 0.0], [10.0, 10.0, 10.0]]),
                1e-3
            ),
            "contains"
        );
        assert_eq!(
            compare(Some(&a), Some(&[[1.0, 0.0, 0.0], [10.0, 10.0, 10.0]]), 1e-3),
            "inside"
        );
        assert_eq!(
            compare(Some(&a), Some(&[[1.0, 0.0, 0.0], [11.0, 10.0, 10.0]]), 1e-3),
            "differs"
        );
        assert_eq!(compare(Some(&a), None, 1e-3), "unknown");
        assert_eq!(bbox_only(Some(&a), Some(&a)), "bbox only: match");
    }

    fn reply(volume: f64, com_x: f64) -> Value {
        json!({ "bodies": [
            { "volume_mm3": volume, "area_mm2": 600.0, "faces": 6, "center_of_mass": [com_x, 5.0, 5.0],
              "bbox": { "min": [0.0, 0.0, 0.0], "max": [10.0, 10.0, 10.0] } },
            { "volume_mm3": volume, "area_mm2": 600.0, "faces": 6, "center_of_mass": [com_x + 20.0, 5.0, 5.0],
              "bbox": { "min": [20.0, 0.0, 0.0], "max": [30.0, 10.0, 10.0] } }
        ] })
    }

    fn cube(volume: f64, area: f64, shift: f64, com_x: f64) -> Measure {
        Measure::from_reply(&json!({ "bodies": [
            { "volume_mm3": volume, "area_mm2": area, "faces": 6, "center_of_mass": [com_x, 5.0, 5.0],
              "bbox": { "min": [shift, 0.0, 0.0], "max": [10.0, 10.0, 10.0] } }
        ] }))
        .unwrap()
    }

    /// t mm everywhere: the bound t·A of the whole body applies
    fn everywhere(t: f64) -> Tolerance {
        Tolerance {
            mm: t,
            approximated_mm3: f64::INFINITY,
            ..Tolerance::default()
        }
    }

    #[test]
    fn area_of_a_net() {
        // a flat net 10 × 20 of degree 1 in u and 2 in v (the middle row on the line)
        let net = SplineSurface {
            degree: [1, 2],
            knots: [vec![0.0, 1.0], vec![0.0, 0.5, 1.0]],
            multiplicities: [vec![2, 2], vec![3, 1, 3]],
            count: [2, 4],
            points: vec![
                [0.0, 0.0, 0.0],
                [0.0, 5.0, 0.0],
                [0.0, 15.0, 0.0],
                [0.0, 20.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 5.0, 0.0],
                [10.0, 15.0, 0.0],
                [10.0, 20.0, 0.0],
            ],
            weights: None,
            closed: [false, false],
            forward: true,
            tolerance: 0.01,
            search: [0; 2],
        };
        assert!((net_area(&net) - 200.0).abs() < 1e-9, "{}", net_area(&net));
    }

    #[test]
    fn widened_limits() {
        let want = cube(1000.0, 600.0, 0.0, 5.0);
        assert_eq!(
            Limits::widened(&want, &Tolerance::default()),
            Limits::exact(&want)
        );
        let l = Limits::widened(&want, &everywhere(0.01));
        // t·A = 6 mm³; t·A/V = 0.006 of the area; t·A·D/V with D = 10·√3; box ± t
        assert!((l.volume - 6.0).abs() < 1e-12);
        assert!((l.area - 3.6).abs() < 1e-12);
        assert!((l.com - 0.006 * 300f64.sqrt()).abs() < 1e-12);
        assert!((l.bbox - 0.01).abs() < 1e-12);
        // a tiny tolerance never makes the limits tighter than exact
        let tiny = Limits::widened(&want, &everywhere(1e-9));
        assert_eq!((tiny.volume, tiny.bbox, tiny.com), (0.01, ABS, ABS));
        // one approximated net of 50 mm² at 0.01 mm: 0.5 mm³ instead of t·A = 6
        let one = Tolerance {
            mm: 0.01,
            approximated_mm3: 0.5,
            ..Tolerance::default()
        };
        let l = Limits::widened(&want, &one);
        assert!((l.volume - 0.5).abs() < 1e-12);
        assert!((l.area - 0.3).abs() < 1e-12);
        // gaps count over the whole area, but never above t·A
        let gaps = Tolerance {
            mm: 0.01,
            approximated_mm3: 0.5,
            gap_mm: 0.002,
            ..Tolerance::default()
        };
        assert!((Limits::widened(&want, &gaps).volume - 1.7).abs() < 1e-12);
        let wide_gaps = Tolerance {
            gap_mm: 0.01,
            ..gaps
        };
        assert!((Limits::widened(&want, &wide_gaps).volume - 6.0).abs() < 1e-12);
    }

    #[test]
    fn verdicts() {
        let want = cube(1000.0, 600.0, 0.0, 5.0);
        // exact stays exact with or without a tolerance
        let close = cube(1000.001, 600.0, 0.0, 5.0002);
        assert_eq!(
            verdict(&want, Some(&close), &Tolerance::default()),
            (Verdict::Exact, vec![])
        );
        assert_eq!(
            verdict(&want, Some(&close), &everywhere(0.1)),
            (Verdict::Exact, vec![])
        );
        // off by more than 1e-5 but within the tolerance: named, never exact
        let near = cube(1004.0, 602.0, 0.005, 5.05);
        let (v, d) = verdict(&want, Some(&near), &everywhere(0.01));
        assert_eq!(v, Verdict::WithinTolerance);
        assert_eq!(
            d,
            [
                "volume +0.4000%",
                "area +0.3333%",
                "bounding box off by 0.0050 mm",
                "centre of mass off by 0.0500 mm"
            ]
        );
        // t = 0 behaves as before
        assert_eq!(
            verdict(&want, Some(&near), &Tolerance::default()),
            (Verdict::Differs, d)
        );
        // beyond the widened limits: only what is still off is named
        let far = cube(1010.0, 601.0, 0.0, 5.0);
        assert_eq!(
            verdict(&want, Some(&far), &everywhere(0.01)),
            (Verdict::Differs, vec!["volume +1.0000%".to_string()])
        );
        // the body count is never widened
        let two = Measure::from_reply(&reply(500.0, 5.0)).unwrap();
        assert_eq!(
            verdict(&want, Some(&two), &everywhere(0.5)).0,
            Verdict::Differs
        );
        assert_eq!(
            verdict(&want, None, &everywhere(0.5)),
            (Verdict::Differs, vec!["no body was built".to_string()])
        );
        assert_eq!(Verdict::WithinTolerance.as_str(), "within tolerance");
    }

    /// The stored solid's measure with the warning SolidCraft gives on its import feature.
    fn with_warning(volume: f64, area: f64, warning: &str) -> Measure {
        Measure::from_reply(&json!({ "bodies": [
            { "volume_mm3": volume, "area_mm2": area, "faces": 6, "center_of_mass": [5.0, 5.0, 5.0],
              "bbox": { "min": [0.0, 0.0, 0.0], "max": [10.0, 10.0, 10.0] } }
        ], "timeline": [{ "id": 3, "name": "part", "warning": warning }] }))
        .unwrap()
    }

    #[test]
    fn the_gap_solidcraft_reports_widens_the_limits() {
        let said = "solid #139: 1 seam edges added to faces that wind around their surface; solid #139: 4 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 1.417e-3 mm)";
        let want = with_warning(1000.0, 600.0, said);
        assert_eq!(reported_gap(&want), 1.417e-3);
        // the largest of several solids, and a list cut short
        let two = with_warning(1000.0, 600.0, "solid #2: 3 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 2e-4 mm); solid #9: 8 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 5.829e-3 mm) (+1 more)");
        assert_eq!(reported_gap(&two), 5.829e-3);
        // the words of 0.72.1, with where the edge furthest off is
        let where_ = with_warning(1000.0, 600.0, "solid #2: 3 edges lie off their faces' surfaces (up to 2e-4 mm, the edge from (1.000, 2.000, 3.000) to (4.000, 5.000, 6.000)): their tolerances cover the gaps; solid #9: 97 edges lie off their faces' surfaces (up to 5.955e-2 mm, the edge from (0.000, -38.868, 4.265) to (-0.000, 38.868, 1.265)): their tolerances cover the gaps; 70 of them by 3.33e-3 mm or more, too far for a part accurate to 0.00001 mm: in the program that made the file, rebuild the faces there so that they meet, then export it again");
        assert_eq!(reported_gap(&where_), 5.955e-2);
        assert_eq!(reported_gap(&cube(1000.0, 600.0, 0.0, 5.0)), 0.0);
        assert_eq!(
            reported_gap(&with_warning(1000.0, 600.0, "2 faces turned over")),
            0.0
        );
        // the area only, by g·A/V of it = 0.51 mm²; the rest stays exact
        let l = Limits::exact(&want).with_edge_gap(&want, 1.417e-3);
        assert!((l.area - 1.417e-3 * 0.36 * 1000.0).abs() < 1e-9, "{l:?}");
        assert_eq!(
            (l.volume, l.bbox, l.com),
            (Limits::exact(&want).volume, ABS, ABS)
        );
        assert_eq!(
            Limits::exact(&want).with_edge_gap(&want, 0.0),
            Limits::exact(&want)
        );
        assert_eq!(tolerance_mm(&want, &Tolerance::default()), 1.417e-3);
        assert_eq!(tolerance_mm(&want, &everywhere(0.01)), 0.01);
        // area 3.3e-5 off: within tolerance, never exact, and said to come from the gap
        let area_off = cube(1000.0, 600.02, 0.0, 5.0);
        let (v, d) = verdict(&want, Some(&area_off), &Tolerance::default());
        assert_eq!(
            (v, d),
            (Verdict::WithinTolerance, vec!["area +0.0033%".to_string()])
        );
        let note = gap_note(&want, Some(&area_off), &Tolerance::default()).unwrap();
        assert_eq!(note, "the area is compared within the gap of up to 0.001417 mm between the stored body's edges and their faces (its intersection curves are approximations)");
        // a volume off is not widened by the gap: it differs
        let volume_off = cube(1000.5, 600.02, 0.0, 5.0);
        assert_eq!(
            verdict(&want, Some(&volume_off), &Tolerance::default()).0,
            Verdict::Differs
        );
        // nor is the gap added to the reader's tolerance: a volume within that and an area
        // within the gap alone is no match
        let both = cube(1000.5, 600.5, 0.0, 5.0);
        let reader = Tolerance {
            mm: 0.01,
            approximated_mm3: 0.6,
            ..Tolerance::default()
        };
        assert_eq!(
            verdict(&want, Some(&cube(1000.5, 600.0, 0.0, 5.0)), &reader).0,
            Verdict::WithinTolerance
        );
        assert_eq!(
            verdict(&want, Some(&both), &reader),
            (Verdict::Differs, vec!["area +0.0833%".to_string()])
        );
        // without the warning it differs, and there is nothing to say
        let plain = cube(1000.0, 600.0, 0.0, 5.0);
        assert_eq!(
            verdict(&plain, Some(&area_off), &Tolerance::default()).0,
            Verdict::Differs
        );
        assert_eq!(
            gap_note(&plain, Some(&area_off), &Tolerance::default()),
            None
        );
        // exact stays exact, and beyond the gap's limit it differs
        assert_eq!(
            verdict(&want, Some(&plain), &Tolerance::default()).0,
            Verdict::Exact
        );
        assert_eq!(gap_note(&want, Some(&plain), &Tolerance::default()), None);
        let far = cube(1000.0, 601.0, 0.0, 5.0);
        assert_eq!(
            verdict(&want, Some(&far), &Tolerance::default()),
            (Verdict::Differs, vec!["area +0.1667%".to_string()])
        );
        // the gap needed when the reader's own tolerance is not enough
        let small = Tolerance {
            mm: 1e-5,
            gap_mm: 1e-5,
            ..Tolerance::default()
        };
        assert!(gap_note(&want, Some(&area_off), &small).is_some());
    }

    /// A STEP written with the edges' distance as its uncertainty is read without the warning
    /// (SolidCraft names only the edges further off): the comparison takes the gap written.
    #[test]
    fn the_uncertainty_written_widens_the_limits_as_the_reported_gap_does() {
        let plain = cube(1000.0, 600.0, 0.0, 5.0);
        let area_off = cube(1000.0, 600.02, 0.0, 5.0);
        let written = Tolerance {
            edge_off_mm: 1.5e-3,
            ..Tolerance::default()
        };
        assert_eq!(edge_gap(&plain, &written), 1.5e-3);
        assert_eq!(tolerance_mm(&plain, &written), 1.5e-3);
        assert_eq!(
            verdict(&plain, Some(&area_off), &written),
            (Verdict::WithinTolerance, vec!["area +0.0033%".to_string()])
        );
        assert!(gap_note(&plain, Some(&area_off), &written)
            .unwrap()
            .contains("up to 0.0015 mm"));
        // the area only: a volume off still differs, and exact stays exact
        assert_eq!(
            verdict(&plain, Some(&cube(1000.5, 600.02, 0.0, 5.0)), &written).0,
            Verdict::Differs
        );
        assert_eq!(verdict(&plain, Some(&plain), &written).0, Verdict::Exact);
        // the larger of the two when SolidCraft still names edges further off
        let said = "solid #1: 2 edges lie off their faces' surfaces by more than 0.0015 mm: their tolerances are the gaps they have (up to 2.1e-3 mm)";
        assert_eq!(
            edge_gap(&with_warning(1000.0, 600.0, said), &written),
            2.1e-3
        );
        assert_eq!(
            edge_gap(
                &with_warning(1000.0, 600.0, said),
                &Tolerance {
                    edge_off_mm: 4e-3,
                    ..written
                }
            ),
            4e-3
        );
    }

    /// The two cubes of [`reply`] as SolidCraft gives them after a join that touches nothing:
    /// one body of two shells.
    fn in_one_body(volume: f64, area: f64) -> Measure {
        Measure::from_reply(&json!({ "bodies": [
            { "volume_mm3": 2.0 * volume, "area_mm2": area, "faces": 12, "center_of_mass": [15.0, 5.0, 5.0],
              "kernel": { "faces": 12, "shells": 2 },
              "bbox": { "min": [0.0, 0.0, 0.0], "max": [30.0, 10.0, 10.0] } }
        ] }))
        .unwrap()
    }

    #[test]
    fn bodies_in_pieces() {
        let mut want = Measure::from_reply(&reply(1000.0, 5.0)).unwrap();
        want.shells = Some(2);
        // fewer bodies, all else equal: exact, with the note
        let one = in_one_body(1000.0, 1200.0);
        assert_eq!(one.shells, Some(2));
        let (v, d) = verdict(&want, Some(&one), &Tolerance::default());
        assert_eq!((v, d), (Verdict::Exact, vec![]));
        assert_eq!(
            note(&want, Some(&one), v).as_deref(),
            Some("bodies 1, stored solid has 2: one body in several pieces")
        );
        // within tolerance: the body count is not among what needed the wider limits
        let near = in_one_body(1002.0, 1200.0);
        let (v, d) = verdict(&want, Some(&near), &everywhere(0.01));
        assert_eq!(
            (v, d),
            (
                Verdict::WithinTolerance,
                vec!["volume +0.2000%".to_string()]
            )
        );
        assert!(note(&want, Some(&near), v).is_some());
        // fewer bodies but the area differs: the body count is named too
        let off = in_one_body(1000.0, 1300.0);
        let (v, d) = verdict(&want, Some(&off), &Tolerance::default());
        assert_eq!(v, Verdict::Differs);
        assert_eq!(d, ["bodies 1, stored solid has 2", "area +8.3333%"]);
        assert_eq!(note(&want, Some(&off), v), None);
        // one shell only: not the stored bodies in pieces (a void would be one shell more)
        let mut single = one.clone();
        single.shells = Some(1);
        assert_eq!(
            verdict(&want, Some(&single), &Tolerance::default()).1,
            ["bodies 1, stored solid has 2"]
        );
        // more bodies than stored, and the stored solid's pieces are not known: a difference
        let (v, d) = verdict(&one, Some(&want), &Tolerance::default());
        assert_eq!(
            (v, d),
            (
                Verdict::Differs,
                vec!["bodies 2, stored solid has 1".to_string()]
            )
        );
        assert_eq!(note(&one, Some(&want), v), None);
        // equal counts: no note
        assert_eq!(note(&want, Some(&want), Verdict::Exact), None);
    }

    #[test]
    fn a_file_with_no_solid_body() {
        assert!(no_solid(&[crate::brep::NO_SOLID.to_string()]));
        // another reason, or another beside it: no reference
        assert!(!no_solid(&["solid body is not in the stream".to_string()]));
        assert!(!no_solid(&[
            crate::brep::NO_SOLID.to_string(),
            "malformed body".to_string()
        ]));
        assert!(!no_solid(&[]));
        // nothing built, or only bodies that are not closed: no solid
        assert!(!builds_solid(None));
        let sheet = Measure::from_reply(&json!({ "bodies": [{ "volume_mm3": 0.0, "area_mm2": 50.0, "faces": 1, "closed": false }] })).unwrap();
        assert_eq!((sheet.bodies, sheet.closed), (1, 0));
        assert!(!builds_solid(Some(&sheet)));
        // a solid: it differs, and the report says what was built
        let one = cube(1000.0, 600.0, 0.0, 5.0);
        assert!(builds_solid(Some(&one)));
        assert_eq!(
            solid_where_none(&one),
            "the history builds 1 solid body (1000.0000 mm³) where the file holds no solid body"
        );
    }

    #[test]
    fn a_stored_body_in_several_pieces() {
        // the stored solid: one body of one shell whose two pieces touch only along an edge;
        // the rebuild: a body of one shell for each piece
        let mut stored = in_one_body(1000.0, 1200.0);
        stored.shells = Some(1);
        let built = Measure::from_reply(&reply(1000.0, 5.0)).unwrap();
        let built = Measure {
            shells: Some(2),
            ..built
        };
        assert_eq!(stored.pieces, None);
        // without the reader's count of pieces it stays a difference
        assert_eq!(
            verdict(&stored, Some(&built), &Tolerance::default()).0,
            Verdict::Differs
        );
        let two = stored.clone().with_pieces(2);
        let (v, d) = verdict(&two, Some(&built), &Tolerance::default());
        assert_eq!((v, d), (Verdict::Exact, vec![]));
        assert_eq!(
            note(&two, Some(&built), v).as_deref(),
            Some("bodies 2, stored solid has 1: one stored body in several pieces")
        );
        // within tolerance: the body count is not among what needed the wider limits
        let near = Measure {
            volume: 2004.0,
            ..built.clone()
        };
        let (v, d) = verdict(&two, Some(&near), &everywhere(0.01));
        assert_eq!(
            (v, d),
            (
                Verdict::WithinTolerance,
                vec!["volume +0.2000%".to_string()]
            )
        );
        // one piece only: not proven
        assert_eq!(
            verdict(
                &stored.clone().with_pieces(1),
                Some(&built),
                &Tolerance::default()
            )
            .0,
            Verdict::Differs
        );
        // more bodies than pieces
        let three = Measure {
            bodies: 3,
            shells: Some(3),
            ..built.clone()
        };
        assert_eq!(
            verdict(&two, Some(&three), &Tolerance::default()).1,
            ["bodies 3, stored solid has 1"]
        );
        // the shells do not add up (a void more, or fewer)
        let odd = Measure {
            shells: Some(3),
            ..built.clone()
        };
        assert_eq!(
            verdict(&two, Some(&odd), &Tolerance::default()).0,
            Verdict::Differs
        );
        // anything else off: the body count is named too
        let off = Measure {
            area: 1300.0,
            ..built.clone()
        };
        let (v, d) = verdict(&two, Some(&off), &Tolerance::default());
        assert_eq!(
            (v, d),
            (
                Verdict::Differs,
                vec![
                    "bodies 2, stored solid has 1".to_string(),
                    "area +8.3333%".to_string()
                ]
            )
        );
        assert_eq!(note(&two, Some(&off), v), None);
    }

    #[test]
    fn measuring_and_differences() {
        let want = Measure::from_reply(&reply(1000.0, 5.0)).unwrap();
        assert_eq!(want.bodies, 2);
        assert_eq!(want.volume, 2000.0);
        assert_eq!(want.faces, 12);
        assert_eq!(want.bbox(), [[0.0, 0.0, 0.0], [30.0, 10.0, 10.0]]);
        assert_eq!(want.com, Some([15.0, 5.0, 5.0]));
        assert!(differences(&want, Some(&want)).is_empty());
        let close = Measure::from_reply(&reply(1000.001, 5.0002)).unwrap();
        assert!(differences(&want, Some(&close)).is_empty());
        let off = Measure::from_reply(&reply(1010.0, 5.5)).unwrap();
        assert_eq!(
            differences(&want, Some(&off)),
            ["volume +1.0000%", "centre of mass off by 0.5000 mm"]
        );
        assert_eq!(differences(&want, None), ["no body was built"]);
        assert_eq!(Measure::from_reply(&json!({ "bodies": [] })), None);
        assert!(unusable(&want, 2, 12).is_empty());
        assert_eq!(want.kernel_faces, None);
        // a hole stored as two half cylinders: 8 faces written, SolidCraft counts 7 and its
        // kernel 8; one face less in the kernel is a face left out
        let halves = |kernel: u64| {
            Measure::from_reply(&json!({ "bodies": [{ "volume_mm3": 900.0, "faces": 7,
                "closed": true, "kernel": { "faces": kernel } }] }))
            .unwrap()
        };
        assert_eq!(halves(8).kernel_faces, Some(8));
        assert!(unusable(&halves(8), 1, 8).is_empty());
        assert_eq!(
            unusable(&halves(7), 1, 8),
            ["SolidCraft leaves faces of the stored solid out"]
        );
        // the import's remark stands on the feature, not on the body
        let turned = Measure::from_reply(&json!({ "bodies": [{ "volume_mm3": 31.6, "faces": 6,
            "closed": true, "kernel": { "faces": 6 } }], "timeline": [{ "type": "BaseFeature",
            "warning": "solid #143: 1 faces turned over: their loops disagree with their same_sense" }] }))
        .unwrap();
        assert_eq!(
            unusable(&turned, 1, 6),
            ["SolidCraft turns faces of the stored solid over"]
        );
        // a closed body with the right numbers, stitched from the loose faces of a solid that
        // SolidCraft did not read: opened alone it gives no body, and the stitch can fail later
        let stitched = Measure::from_reply(&json!({ "bodies": [{ "volume_mm3": 1053484.936,
            "faces": 30, "closed": true, "kernel": { "faces": 30 } }], "timeline": [{
            "type": "BaseFeature", "warning": "solid #8203: imported as surfaces: the seams of \
             faces on closed surfaces were not completed" }] }))
        .unwrap();
        assert_eq!(
            unusable(&stitched, 1, 30),
            ["SolidCraft reads the stored solid as loose surfaces"]
        );
        let open = Measure::from_reply(
            &json!({ "bodies": [{ "volume_mm3": 0.0, "faces": 27, "closed": false,
            "notes": ["2 faces turned over"] }], "total": { "open_bodies_skipped": 1 } }),
        )
        .unwrap();
        assert_eq!(open.open, 2);
        assert_eq!(
            unusable(&open, 1, 29),
            [
                "SolidCraft reads the stored solid as an open body",
                "SolidCraft leaves faces of the stored solid out",
                "SolidCraft turns faces of the stored solid over"
            ]
        );
    }
}
