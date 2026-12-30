//! What SolidCraft measures of a design or of a stored solid's STEP ([`Measure`]), whether its
//! reading of that STEP can be the reference ([`unusable`]) and how far the stored solid may be
//! from the true shape ([`Tolerance`]), and the one rule by which a rebuild equals it
//! ([`verdict`]). The same for every system: the reference is the solid stored in the file
//! (CLAUDE.md).

use serde_json::{json, Value};

use crate::brep::{Solid, SplineSurface, Surface};
use crate::geom::{cross, dot, V3};

/// What SolidCraft measures of a design or STEP file, all bodies together.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub bodies: usize,
    pub volume: f64,
    pub area: f64,
    pub faces: u64,
    /// The faces its kernel holds (`kernel.faces`); `None` when a body does not say. `faces`
    /// counts neighbouring faces on one surface (the halves of a hole) as one.
    pub kernel_faces: Option<u64>,
    /// The shells its kernel holds (`kernel.shells`): one per separate piece and one per void,
    /// so splitting pieces into bodies leaves the total as it is; `None` when a body does not say.
    pub shells: Option<u64>,
    /// For the stored solid: its separate pieces as the reader counts them
    /// (`Reference::pieces`, set with [`Measure::with_pieces`]); SolidCraft's reply does not
    /// say, so `None` from [`Measure::from_reply`].
    pub pieces: Option<usize>,
    pub min: V3,
    pub max: V3,
    /// Centre of mass of all bodies; `None` when they have no volume.
    pub com: Option<V3>,
    /// Bodies SolidCraft reports as not closed or skipped as open.
    pub open: usize,
    /// The bodies it lists that it does not report as not closed: the solid bodies.
    pub closed: usize,
    /// The bodies' notes and the reply's warnings.
    pub notes: Vec<String>,
}

fn triple(v: Option<&Value>) -> Option<V3> {
    let a = v?.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

impl Measure {
    /// From the reply of `solidcraft-cli eval` or of the command `inspect.measure`
    /// (`bodies[]` with `volume_mm3`, `area_mm2`, `faces`, `bbox` and `center_of_mass`).
    /// `None` when there is no body.
    pub fn from_reply(reply: &Value) -> Option<Measure> {
        let bodies = reply.get("bodies")?.as_array()?;
        let mut m = Measure {
            bodies: 0,
            volume: 0.0,
            area: 0.0,
            faces: 0,
            kernel_faces: Some(0),
            shells: Some(0),
            pieces: None,
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            com: None,
            open: reply
                .pointer("/total/open_bodies_skipped")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            closed: 0,
            notes: Vec::new(),
        };
        let texts = |v: Option<&Value>| -> Vec<String> {
            v.and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|n| n.as_str().map_or_else(|| n.to_string(), str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        m.notes.extend(texts(reply.get("warnings")));
        // what the import of a STEP file says ("N faces turned over") stands on its feature
        for step in reply
            .get("timeline")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            m.notes.extend(
                step.get("warning")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
        }
        let mut moment = [0.0; 3];
        for b in bodies {
            let volume = b.get("volume_mm3").and_then(Value::as_f64).unwrap_or(0.0);
            m.bodies += 1;
            if b.get("closed") == Some(&Value::Bool(false)) {
                m.open += 1;
            } else {
                m.closed += 1;
            }
            m.notes.extend(texts(b.get("notes")));
            m.volume += volume;
            m.area += b.get("area_mm2").and_then(Value::as_f64).unwrap_or(0.0);
            m.faces += b.get("faces").and_then(Value::as_u64).unwrap_or(0);
            m.kernel_faces = match (
                m.kernel_faces,
                b.pointer("/kernel/faces").and_then(Value::as_u64),
            ) {
                (Some(sum), Some(n)) => Some(sum + n),
                _ => None,
            };
            m.shells = match (
                m.shells,
                b.pointer("/kernel/shells").and_then(Value::as_u64),
            ) {
                (Some(sum), Some(n)) => Some(sum + n),
                _ => None,
            };
            if let (Some(lo), Some(hi)) = (
                triple(b.pointer("/bbox/min")),
                triple(b.pointer("/bbox/max")),
            ) {
                for i in 0..3 {
                    m.min[i] = m.min[i].min(lo[i]);
                    m.max[i] = m.max[i].max(hi[i]);
                }
            }
            if let Some(c) = triple(b.get("center_of_mass")) {
                for i in 0..3 {
                    moment[i] += c[i] * volume;
                }
            }
        }
        if m.bodies == 0 {
            return None;
        }
        if m.volume != 0.0 {
            m.com = Some(moment.map(|v| v / m.volume));
        }
        Some(m)
    }

    /// The stored solid's measure with the number of its pieces (`Reference::pieces`).
    pub fn with_pieces(mut self, pieces: usize) -> Measure {
        self.pieces = Some(pieces);
        self
    }

    pub fn bbox(&self) -> [V3; 2] {
        [self.min, self.max]
    }

    pub fn to_json(&self) -> Value {
        json!({ "bodies": self.bodies, "volume": self.volume, "area": self.area, "faces": self.faces,
                "min": self.min, "max": self.max, "com": self.com })
    }
}

/// What SolidCraft says of a solid it could not read as one: opened alone, such a STEP file
/// gives no body; as an import feature of a design its faces are stitched, and SMLib's check
/// of the stitch, which can fail the feature, ends after SolidCraft has answered
/// (docs/WORKING-NOTES.md "Reading our STEP"). So what is measured of it is no proof.
const AS_SURFACES: &str = "imported as surfaces";

/// The reason [`unusable`] gives for such a solid.
const LOOSE: &str = "SolidCraft reads the stored solid as loose surfaces";

/// Whether the stitched faces are all that stands against the reference (`why`:
/// [`unusable`]'s reasons): the body is closed, with every solid and face. That proves no
/// history right, but a history that differs from it is wrong.
pub fn only_loose(why: &[String]) -> bool {
    matches!(why, [one] if one == LOOSE)
}

/// Why SolidCraft's reading of the stored solid's STEP (`stored`, measured) cannot be the
/// reference although the STEP is written: an open body, loose surfaces in the solid's place,
/// another number of bodies or fewer faces than were written (`solids`, `faces`), or faces
/// turned over. Empty when it can.
/// The faces counted are the kernel's when SolidCraft gives them: its own count takes
/// neighbouring faces on one surface as one face, so it is smaller for a body that is whole.
pub fn unusable(stored: &Measure, solids: usize, faces: usize) -> Vec<String> {
    let mut why = Vec::new();
    if stored.open > 0 {
        why.push("SolidCraft reads the stored solid as an open body".to_string());
    }
    if stored.notes.iter().any(|n| n.contains(AS_SURFACES)) {
        why.push(LOOSE.to_string());
    }
    // the reasons are the same words for every part, so they can be counted
    if stored.bodies != solids {
        why.push("SolidCraft reads another number of bodies than stored".to_string());
    }
    // more faces is fine: SolidCraft may split a closed face at its seam
    if (stored.kernel_faces.unwrap_or(0).max(stored.faces) as usize) < faces {
        why.push("SolidCraft leaves faces of the stored solid out".to_string());
    }
    if stored.notes.iter().any(|n| n.contains("turned over")) {
        why.push("SolidCraft turns faces of the stored solid over".to_string());
    }
    why
}

/// How far the stored solid may be from the true part, from what the stored data say
/// (docs/inventor/MAPPING.md "Approximated faces"). All 0 when the stored solid is exact.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tolerance {
    /// The largest fit tolerance of a face and gap of a tolerant vertex or edge (mm).
    pub mm: f64,
    /// Σ over the approximated spline surfaces of fit tolerance × area of the whole net (mm³):
    /// at least the volume between those faces and the true ones, since a face is a part of
    /// its net.
    pub approximated_mm3: f64,
    /// The largest gap of a tolerant vertex or edge (mm).
    pub gap_mm: f64,
    /// How far the stored edges lie off their faces where that is written into the STEP as
    /// its uncertainty (`step::uncertainty` above `step::UNCERTAINTY`; mm), else 0. SolidCraft
    /// names only the edges further off than that ([`reported_gap`]), so the comparison takes
    /// the larger of the two ([`edge_gap`]).
    pub edge_off_mm: f64,
}

/// Area of a whole spline net (mm²), by 3-point Gauss rules on every knot span; 0 when the
/// net does not fit its knots.
pub fn net_area(net: &SplineSurface) -> f64 {
    // (the knots alone: a grid of the net's points, built to be thrown away, was a quarter
    // of the work on a body with a thread)
    let Some(grid) = net.knots_alone() else {
        return 0.0;
    };
    // the knot range of each direction: from the knot after the first `degree` to the one
    // before the last `degree` (counted with multiplicity)
    let spans = [0, 1].map(|d| {
        let full: Vec<f64> = net.knots[d]
            .iter()
            .zip(&net.multiplicities[d])
            .flat_map(|(k, m)| std::iter::repeat(*k).take(*m))
            .collect();
        let (lo, hi) = (full[net.degree[d]], full[net.count[d]]);
        net.knots[d]
            .windows(2)
            .map(|w| (w[0].max(lo), w[1].min(hi)))
            .filter(|(a, b)| b > a)
            .collect::<Vec<_>>()
    });
    const X: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
    const W: [f64; 3] = [5.0 / 9.0, 8.0 / 9.0, 5.0 / 9.0];
    let mut area = 0.0;
    for &(u0, u1) in &spans[0] {
        for &(v0, v1) in &spans[1] {
            let (hu, hv) = ((u1 - u0) / 2.0, (v1 - v0) / 2.0);
            for (xu, wu) in X.iter().zip(W) {
                for (xv, wv) in X.iter().zip(W) {
                    let [_, du, dv] = net.point(&grid, u0 + hu * (1.0 + xu), v0 + hv * (1.0 + xv));
                    let n = cross(du, dv);
                    area += wu * wv * hu * hv * dot(n, n).sqrt();
                }
            }
        }
    }
    if area.is_finite() {
        area
    } else {
        0.0
    }
}

impl Tolerance {
    /// What `solid` allows: its tolerances and the area of its approximated nets.
    pub fn of(solid: &Solid) -> Tolerance {
        let mut seen = Vec::new();
        let mut approximated = 0.0;
        for face in &solid.faces {
            if let Surface::Spline(net) = &solid.surfaces[face.surface] {
                if net.tolerance > 0.0 && !seen.contains(&face.surface) {
                    seen.push(face.surface);
                    approximated += net.tolerance * net_area(net);
                }
            }
        }
        Tolerance {
            mm: solid.surface_tolerance().max(solid.gap),
            approximated_mm3: approximated,
            gap_mm: solid.gap,
            edge_off_mm: Some(crate::step::uncertainty(solid))
                .filter(|u| *u > crate::step::UNCERTAINTY)
                .unwrap_or(0.0),
        }
    }
}

/// What SolidCraft says when it reads a STEP body whose edges lie off their faces (the
/// approximate intersection curves of a stored solid), as a warning of the import feature:
/// "solid #139: 4 edges lie off their faces' surfaces by more than 0.00001 mm: their
/// tolerances are the gaps they have (up to 1.417e-3 mm)" (0.45.0), "... surfaces (up to 2.234e-3
/// mm, the edge from (8.339, -10.396, 1.405) to (...)): their tolerances cover the gaps" (0.72.1;
/// docs/inventor/MAPPING.md "The gap SolidCraft finds").
pub const EDGE_GAP: &str = "edges lie off their faces' surfaces";

/// The largest gap (mm) between edges and faces SolidCraft reports in the notes of the stored
/// solid's measure ([`EDGE_GAP`], the "up to" of each); 0 when it reports none.
pub fn reported_gap(want: &Measure) -> f64 {
    want.notes
        .iter()
        .flat_map(|n| n.split("; "))
        .filter(|n| n.contains(EDGE_GAP))
        .filter_map(|n| {
            let (_, rest) = n.split_once("(up to ")?;
            let (number, _) = rest.split_once(" mm")?;
            number.trim().parse::<f64>().ok()
        })
        .filter(|g| g.is_finite() && *g > 0.0)
        .fold(0.0, f64::max)
}

/// The gap (mm) between the stored body's edges and their faces that the comparison widens the
/// area by: what SolidCraft reports on `want` ([`reported_gap`]: the edges further off than the
/// STEP's uncertainty) or the uncertainty written ([`Tolerance::edge_off_mm`]), the larger.
pub fn edge_gap(want: &Measure, tolerance: &Tolerance) -> f64 {
    reported_gap(want).max(tolerance.edge_off_mm)
}

/// The tolerance (mm) the comparison with the stored solid `want` uses, for the reports: the
/// reader's, or the gap between `want`'s edges and faces ([`edge_gap`]) when that is larger.
pub fn tolerance_mm(want: &Measure, tolerance: &Tolerance) -> f64 {
    tolerance.mm.max(edge_gap(want, tolerance))
}

/// Relative tolerance for volume and area.
pub const REL: f64 = 1e-5;
/// Tolerance (mm) for the bounding box and the centre of mass.
pub const ABS: f64 = 1e-3;

/// How far each number of a rebuild may be from the stored solid's (absolute: mm³, mm², mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub volume: f64,
    pub area: f64,
    pub bbox: f64,
    pub com: f64,
}

impl Limits {
    /// The limits of an exact match: volume and area [`REL`] relative (at least [`REL`]
    /// absolute), bounding box and centre of mass [`ABS`] mm.
    pub fn exact(want: &Measure) -> Limits {
        Limits {
            volume: REL * want.volume.abs().max(1.0),
            area: REL * want.area.abs().max(1.0),
            bbox: ABS,
            com: ABS,
        }
    }

    /// The limits widened for a stored solid that may be off the true part
    /// (docs/inventor/MAPPING.md "Approximated faces"). The volume between the stored and the true faces
    /// is at most S = min(t·A, approximated + gap·A) (t the largest tolerance, A the area of
    /// the body); for a uniform offset of a convex body the relative change of area stays
    /// below that of the volume (ball 2/3, cylinder 1/2, slab 0), so area gets the same
    /// relative limit S/V; that material lies within the box diagonal D of the centre, so the
    /// centre of mass moves by at most S·D/V; the box by t. Never tighter than
    /// [`Limits::exact`]; with t = 0 these are the exact limits.
    /// The gap SolidCraft reports between the stored body's edges and faces widens the area
    /// only ([`Limits::with_edge_gap`]).
    pub fn widened(want: &Measure, tolerance: &Tolerance) -> Limits {
        let exact = Limits::exact(want);
        let t = tolerance.mm.max(0.0);
        if t == 0.0 {
            return exact;
        }
        let a = want.area.abs();
        let shell =
            (t * a).min(tolerance.approximated_mm3.max(0.0) + tolerance.gap_mm.max(0.0) * a);
        let rel = if want.volume.abs() > 0.0 {
            shell / want.volume.abs()
        } else {
            0.0
        };
        let d: f64 = (0..3)
            .map(|i| (want.max[i] - want.min[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let com = if d.is_finite() { rel * d } else { 0.0 };
        Limits {
            volume: exact.volume.max(shell),
            area: exact.area.max(rel * a),
            bbox: exact.bbox.max(t),
            com: exact.com.max(com),
        }
    }
}

impl Limits {
    /// The limits with the area widened by the gap `gap` (mm) SolidCraft reports between the
    /// stored body's edges and their faces ([`reported_gap`]): its faces are exact surfaces
    /// trimmed by edges up to `gap` off them, so what SolidCraft measures of their area is off,
    /// the material they bound is not (the parts that show it have volume, bounding box and
    /// centre of mass equal, docs/inventor/MAPPING.md "The gap SolidCraft finds"). The area gets the
    /// relative limit the reader's gaps give it in [`Limits::widened`], gap·A/V; volume, box
    /// and centre of mass stay as they are.
    pub fn with_edge_gap(self, want: &Measure, gap: f64) -> Limits {
        if !(gap > 0.0) || want.volume.abs() == 0.0 {
            return self;
        }
        let a = want.area.abs();
        Limits {
            area: self.area.max(gap * a / want.volume.abs() * a),
            ..self
        }
    }
}

/// The result of comparing a rebuild with the stored solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Equal within [`Limits::exact`].
    Exact,
    /// Not exact, but equal within the limits widened by the stored solid's tolerance: the
    /// stored solid is an approximation and the rebuild agrees with it as far as that goes.
    WithinTolerance,
    Differs,
}

impl Verdict {
    /// As written in the reports: `exact`, `within tolerance`, `differs`.
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Exact => "exact",
            Verdict::WithinTolerance => "within tolerance",
            Verdict::Differs => "differs",
        }
    }
}

/// Compares the rebuild `got` with the stored solid `want`, which may be off the true part by
/// `tolerance` (`Reference::tolerance`; all 0 when exact).
/// The differences are those beyond the exact limits for [`Verdict::WithinTolerance`] (what
/// needed the wider limits) and beyond the widened limits for [`Verdict::Differs`].
/// A rebuild with fewer bodies than the stored solid counts as equal when everything else is
/// (owner's decision, 2026-11-20): a join that touches nothing gives one SolidCraft body in
/// several pieces, the STEP one body per piece. So does one with more bodies when the stored
/// solid's pieces account for them (owner's decision, 2026-11-21): a stored body whose pieces
/// touch only along an edge or at a point is one body in the STEP, the rebuild a body per
/// piece ([`in_stored_pieces`]). [`note`] says so in the report.
/// The area limit is widened besides by the gap SolidCraft reports between the stored body's
/// edges and faces ([`Limits::with_edge_gap`]); [`gap_note`] says when that gap made the
/// verdict.
pub fn verdict(
    want: &Measure,
    got: Option<&Measure>,
    tolerance: &Tolerance,
) -> (Verdict, Vec<String>) {
    verdict_within(want, got, tolerance, edge_gap(want, tolerance))
}

/// What the report says beside a verdict within tolerance that only the gap SolidCraft
/// reports between the stored body's edges and faces made one (with the reader's
/// `tolerance` alone it differs); `None` otherwise.
pub fn gap_note(want: &Measure, got: Option<&Measure>, tolerance: &Tolerance) -> Option<String> {
    let gap = edge_gap(want, tolerance);
    (verdict(want, got, tolerance).0 == Verdict::WithinTolerance && verdict_within(want, got, tolerance, 0.0).0 == Verdict::Differs).then(|| {
        format!("the area is compared within the gap of up to {gap} mm between the stored body's edges and their faces (its intersection curves are approximations)")
    })
}

fn verdict_within(
    want: &Measure,
    got: Option<&Measure>,
    tolerance: &Tolerance,
    gap: f64,
) -> (Verdict, Vec<String>) {
    let strict = differences(want, got);
    if strict.is_empty() {
        return (Verdict::Exact, strict);
    }
    if tolerance.mm <= 0.0 && !(gap > 0.0) {
        return (Verdict::Differs, strict);
    }
    let reader = (tolerance.mm > 0.0)
        .then(|| differences_within(want, got, &Limits::widened(want, tolerance)));
    // the gap explains an area that is off and nothing else: it widens the exact limits of
    // the area only, never on top of the reader's tolerance
    let gapped = || {
        gap > 0.0
            && differences_within(want, got, &Limits::exact(want).with_edge_gap(want, gap))
                .is_empty()
    };
    let wide = match reader {
        Some(wide) if wide.is_empty() => wide,
        _ if gapped() => Vec::new(),
        Some(wide) => wide,
        None => strict.clone(),
    };
    if wide.is_empty() {
        // what needed the wider limits; a body count in pieces did not ([`note`])
        let count = got.map(|g| bodies_line(want, g));
        let strict = strict
            .into_iter()
            .filter(|d| Some(d) != count.as_ref())
            .collect();
        (Verdict::WithinTolerance, strict)
    } else {
        (Verdict::Differs, wide)
    }
}

/// Whether `got` may be the stored solid's bodies in fewer bodies of several pieces: fewer
/// bodies, and the same number of kernel shells (pieces and voids) when both sides give it.
/// SolidCraft does not tell the pieces of a body apart from its voids, so this is no proof on
/// its own: [`differences_within`] takes it only when every other number is equal.
fn in_pieces(want: &Measure, got: &Measure) -> bool {
    got.bodies < want.bodies
        && match (want.shells, got.shells) {
            (Some(w), Some(g)) => w == g,
            _ => true,
        }
}

/// Whether `got` may be the stored solid's bodies with each of their pieces a body of its own:
/// more bodies, no more than the stored solid has pieces ([`Measure::pieces`], from the
/// reader; without it this is never taken), and one kernel shell more for each piece beyond
/// the first of a stored body (pieces and voids) when both sides give the shells. As
/// [`in_pieces`], [`differences_within`] takes it only when every other number is equal.
fn in_stored_pieces(want: &Measure, got: &Measure) -> bool {
    let Some(pieces) = want.pieces else {
        return false;
    };
    got.bodies > want.bodies
        && got.bodies <= pieces
        && match (want.shells, got.shells) {
            (Some(w), Some(g)) => g as usize + want.bodies == w as usize + pieces,
            _ => true,
        }
}

/// What the report says beside a verdict that is not [`Verdict::Differs`] although the body
/// counts differ: "bodies 1, stored solid has 2: one body in several pieces", or for more
/// bodies than stored "bodies 2, stored solid has 1: one stored body in several pieces".
pub fn note(want: &Measure, got: Option<&Measure>, verdict: Verdict) -> Option<String> {
    let got = got?;
    (verdict != Verdict::Differs && got.bodies != want.bodies).then(|| {
        let which = if got.bodies > want.bodies {
            "one stored body"
        } else {
            "one body"
        };
        format!("{}: {which} in several pieces", bodies_line(want, got))
    })
}

/// How the rebuild `got` differs from the stored solid `want`: body count, volume and area
/// (relative [`REL`]), bounding box and centre of mass ([`ABS`] mm). Empty when it is exact.
pub fn differences(want: &Measure, got: Option<&Measure>) -> Vec<String> {
    differences_within(want, got, &Limits::exact(want))
}

/// Like [`differences`] with the given limits. The body count must be equal, except that fewer
/// bodies of the same shells ([`in_pieces`]), or more bodies that the stored solid's pieces
/// account for ([`in_stored_pieces`]), are no difference when nothing else differs.
pub fn differences_within(want: &Measure, got: Option<&Measure>, limits: &Limits) -> Vec<String> {
    let Some(got) = got else {
        return vec!["no body was built".into()];
    };
    let mut d = Vec::new();
    for (name, w, g, limit) in [
        ("volume", want.volume, got.volume, limits.volume),
        ("area", want.area, got.area, limits.area),
    ] {
        if (w - g).abs() > limit {
            let rel = if w != 0.0 {
                format!("{:+.4}%", 100.0 * (g - w) / w)
            } else {
                format!("{g:.4} instead of 0")
            };
            d.push(format!("{name} {rel}"));
        }
    }
    let far = |a: &V3, b: &V3| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max);
    let off = far(&want.min, &got.min).max(far(&want.max, &got.max));
    if off > limits.bbox {
        d.push(format!("bounding box off by {off:.4} mm"));
    }
    match (&want.com, &got.com) {
        (Some(a), Some(b)) if far(a, b) > limits.com => {
            d.push(format!("centre of mass off by {:.4} mm", far(a, b)))
        }
        _ => {}
    }
    if want.bodies != got.bodies
        && !(d.is_empty() && (in_pieces(want, got) || in_stored_pieces(want, got)))
    {
        d.insert(0, bodies_line(want, got));
    }
    d
}

fn bodies_line(want: &Measure, got: &Measure) -> String {
    format!("bodies {}, stored solid has {}", got.bodies, want.bodies)
}
