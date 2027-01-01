//! The neutral model: what a part says, resolved and ordered, before any SolidCraft wording.
//! The converter fills it; each writer turns it into one output format.

use crate::container::Release;
use crate::geom::{Frame, V2, V3};
use crate::moved::FaceMotion;
use crate::nodes::Health;

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub release: Release,
    /// How well the layout of this release is known (`verified`, `untested`, ...).
    pub layout: String,
    pub health: Health,
    pub counts: Counts,
    /// In an order in which each parameter comes after those its expression names.
    pub parameters: Vec<Parameter>,
    /// The parameters that hold a text, in the file's order.
    pub text_parameters: Vec<TextParameter>,
    /// Sketches and features in the order they are built.
    pub steps: Vec<Step>,
    /// Every feature the file has, in its order, carried over or not.
    pub features: Vec<FeatureNote>,
    pub losses: Vec<Loss>,
    /// Bounding box (mm) of the solid stored in the file.
    pub file_bbox: Option<[V3; 2]>,
    /// By the name of a step: the body it makes and the bodies it works on, where the file
    /// says so and it matters (a part whose features name more than one body).
    pub bodies: std::collections::BTreeMap<String, StepBodies>,
    /// The design's metadata from the file properties (`document.metadata`: SolidCraft's
    /// design properties and `com.autodesk.inventor`); empty when there is none.
    pub metadata: serde_json::Map<String, serde_json::Value>,
    /// The properties of the one component the part becomes, from the file properties, as
    /// `component.metadata.set` takes them (`part_number`, `description`, `revision`,
    /// `material`, `properties`: {name: text}); empty when there is none.
    pub component: serde_json::Map<String, serde_json::Value>,
    /// The part's Inventor appearance (`appearance`); none when it was not asked for.
    pub appearance: Option<crate::appearance::Found>,
    /// The part's own work planes, axes and points (`part_work`).
    pub work: crate::part_work::PartWork,
}

/// The bodies of one step in a part of several bodies (MAPPING.md "Several bodies").
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StepBodies {
    /// The name of the body the step makes (a feature that makes a new body).
    pub makes: Option<String>,
    /// The names of the bodies the step cuts, joins to, intersects or drills, when they are
    /// not simply every body it reaches. Each is made by an earlier step with that name.
    pub works_on: Vec<String>,
}

/// Features of the part by kind, carried over or not.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Counts {
    pub extrude: usize,
    pub revolve: usize,
    pub fillet: usize,
    pub chamfer: usize,
    pub mirror: usize,
    pub hole: usize,
    pub pattern: usize,
    /// Features that bring in a finished body (imported or derived).
    pub import: usize,
    pub shell: usize,
    pub sweep: usize,
    pub coil: usize,
    pub loft: usize,
    pub split: usize,
    pub moved: usize,
    pub scaled: usize,
    pub deleted: usize,
    pub moved_faces: usize,
    pub offset_faces: usize,
    pub thicken: usize,
    pub rib: usize,
    pub combine: usize,
    pub sculpt: usize,
    pub draft: usize,
    pub unsupported: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeatureNote {
    pub name: String,
    /// `extrude`, `revolve`, `fillet`, `chamfer`, `mirror`, `hole`, `pattern`, `import`, `shell`, `sweep`, `coil`, `emboss`, `plate`, `spur gear`, `loft`, `other`, or `suppressed`
    /// for a feature the file has switched off (left out; the body is the same without it).
    pub kind: &'static str,
    /// Why it is not carried over; `None` when it is.
    pub lost: Option<String>,
    /// The `index` of its node in the design segment: the number by which the history kept
    /// with the stored solid names the feature. `None` when it could not be read.
    pub index: Option<u32>,
    /// For a feature that is not carried over: what the history kept with the stored solid
    /// says it did to the solids of the part (docs/inventor/MAPPING.md "A lost feature that left the
    /// solid as it was").
    pub solid: Option<SolidEffect>,
}

pub use crate::brep::SolidEffect;

/// Something that is not carried over exactly.
#[derive(Debug, Clone, PartialEq)]
pub struct Loss {
    /// `info`, `degraded` or `dropped`.
    pub severity: &'static str,
    pub subject: String,
    pub message: String,
    pub code: &'static str,
}

impl Loss {
    /// One line that says what this kind of loss is, the same for every item of its code.
    pub fn title(&self) -> &'static str {
        match self.code {
            "param-name" => "Parameter renamed",
            "appearance" => "Inventor appearance as the colour",
            "appearance-unknown" => "Inventor appearance without a colour",
            "param-formula" => "Parameter formula replaced by its value",
            "param-text" => "Text parameter not carried over",
            "sketch3d" => "3D sketch carried over without its constraints",
            "sweep-path" => "Path of a sweep drawn, no longer following the model",
            "sketch-face" => "Sketch detached from its face",
            "sketch-entity" => "Sketch geometry not carried over",
            "sketch-error" => "Sketch not carried over",
            "projection" => "Projected geometry not carried over",
            "constraint-kind" => "Sketch constraint not carried over",
            "constraint-ref" => "Sketch constraint lost its geometry",
            "constraint-mismatch" => "Sketch constraint disagrees with the geometry",
            "constraint-refused" => "Sketch constraint refused by SolidCraft",
            "sketch-refused" => "Sketch refused by SolidCraft",
            "feature-refused" => "Feature refused by SolidCraft",
            "fillet-way" => "Fillet asked of SolidCraft another way",
            "full-round" => "Full round as a fillet of the size the file's round has",
            "chamfer-side" => "Chamfer turned as SolidCraft was seen to cut it",
            "feature-kind" => "Feature kind not carried over",
            "body-import" => "Body brought in whole, without its source",
            "profile-sliver" => "Thin region left out of a profile",
            "construction" => "Construction curve drawn as an ordinary one, since a profile uses it",
            "pattern-points" => "Pattern no longer follows the points of its sketch",
            "pattern-count" => "Pattern count no longer follows its parameter",
            "sketch-onto-wall" => "Sketch moved onto the wall it is wrapped around",
            "coil-as-sweep" => "Coil with flat ends carried over as a sweep along a drawn path",
            "coil-turns" => "A coil's number of turns no longer follows its parameter",
            "bend-as-extrude" => "Bend between two plates carried over as an extrude",
            "contour-as-extrude" => "Contour flange on a sheet carried over as an extrude",
            "flange-as-extrude" => "Flange that is not turned carried over as an extrude",
            "sheet-k-factor" => "Sheet metal rule without a K factor",
            "feature-aside" => "Entry without effect on the body not carried over",
            "feature-error" => "Feature not carried over",
            "features-unreadable" => "History that cannot be read",
            "feature-departs" => "Feature builds another body than in the file",
            "feature-bodies" => "Feature works on every body it reaches",
            "pattern-skipped" => "Pattern makes copies the part leaves out",
            "extrude-extent" => "Extrusion extent replaced",
            "edge-name" | "edge-kind" => "Edge not found",
            "mirror-source" => "Mirror source not carried over",
            "pattern-source" => "Pattern source set aside",
            "suppressed" => "Suppressed feature left out",
            "hole-thread" => "Thread of a hole not carried over",
            "hole-taper" => "Tapered thread of a hole not cut",
            "hole-placement" => "Hole detached from the geometry that placed it",
            "hole-extent" => "Hole detached from the plane it ends at",
            "hole-as-cut" => "Hole made as a cut",
            "placement-numbers" => "Move or scale carried over as numbers",
            "hole-start" => "Hole starts on the body, not in its plane",
            "faces-inside-solid" => "Faces inside the solid left out",
            "exact-body" => "Exact body instead of the feature history",
            "history-exact" => "Feature history equals the stored solid",
            "history-kept" => "Feature history kept although it does not match",
            "features-left-out" => "Features left out that did not change the solid",
            "history-import-only" => "Body brought in whole, no feature rebuilt",
            "history-unchecked" => "Feature history not checked against the stored solid",
            "no-solid" => "No solid body in the part",
            "property-type" => "File property of a kind that is not carried over",
            "property-text" => "File property text not read exactly",
            "property-too-large" => "File property too large for the design",
            "property-not-mapped" => "File property kept under its Inventor name only",
            "properties-unreadable" => "File properties that cannot be read",
            "properties-not-imported" => "File properties not imported",
            "property-not-found" => "iProperty not found for a mapped field",
            "mapping-file-used" => "iProperties mapped by the mapping file",
            "mapping-file-invalid" => "Mapping file not used",
            "component-name" => "Component named otherwise",
            "occurrence-suppressed" => "Suppressed occurrence not placed",
            "occurrence-mirrored" => "Mirrored occurrence not placed",
            "occurrence-no-placement" => "Occurrence without a placement",
            "occurrence-no-document" => "Occurrence without a document",
            "occurrence-unknown" => "Occurrence of an unknown document",
            "occurrence-other-document" => "Occurrence of another kind of document",
            "occurrence-pattern" => "Pattern of occurrences placed as plain occurrences",
            "occurrence-grounded-presumed" => "Occurrence grounded by a presumed flag",
            "part-no-solid" => "Part without a stored solid that can be carried over",
            "part-solid-refused" => "Part whose solid SolidCraft does not import",
            "part-as-surfaces" => "Part whose solid SolidCraft brings in as surfaces",
            "assembly-unchecked" => "Design not opened in SolidCraft before it was handed over",
            "assembly-checked" => "Design opened in SolidCraft before it was handed over",
            "assembly-empty" => "No part placed",
            "files-unread" => "Files SolidCraft did not give the plugin",
            "part-not-found" => "File not found",
            "part-not-reachable" => "File not reachable",
            "part-ambiguous" => "File of an ambiguous name",
            "document-inside" => "Document kept inside the assembly",
            "assembly-unread" => "Sub-assembly not read",
            "assembly-cycle" => "Sub-assembly that contains itself",
            "assembly-parts-as-solids" => "Parts placed as their stored solids",
            "design-over-open-limit" => "Design larger than SolidCraft opens by default",
            "assembly-part-histories" => "Parts with their feature history",
            "part-history-kept" => "Feature history kept although it does not match",
            "part-history-items" => "Items of the parts' own histories",
            "part-history-differs" => "Part as its stored solid: the history does not match",
            "part-history-lost-features" => "Part as its stored solid: a feature was lost",
            "part-history-combined" => {
                "Part as its stored solid: the history fails beside the other parts"
            }
            "part-history-unchecked" => {
                "Part as its stored solid: the history could not be checked"
            }
            "part-history-bodies" => "Part as its stored solid: its features name bodies",
            "part-history-unread" => "Part as its stored solid: the history could not be read",
            "part-history-none" => "Part whose history is a body brought in whole",
            "part-history-cancelled" => "Part as its stored solid: the import was ended",
            "assembly-constraints" => "Constraints and joints of the assembly",
            "assembly-constraint-not-imported" => "Assembly constraint not imported",
            "assembly-constraints-nested" => {
                "Constraints and joints inside sub-assemblies not imported"
            }
            "assembly-constraint-not-satisfied" => {
                "Assembly constraint that does not hold in the file"
            }
            "assembly-constraint-suppressed" => "Suppressed assembly constraint",
            "assembly-constraint-refused" => "Assembly constraint SolidCraft does not make",
            "assembly-joint-limits" => "Joint written without its limits",
            "assembly-joint-value" => {
                "Joint written where its parts stand, not at its stored value"
            }
            "assembly-features" => "Features of the assembly that cannot be read",
            "assembly-feature-not-imported" => "Assembly feature not imported",
            "assembly-feature-as-solid" => "Assembly feature placed as the solid it made",
            "assembly-weld-as-solid" => "Weld placed as part of the weldment's bead solid",
            "weld-beads-not-placed" => "Weld beads of a weldment not placed",
            "assembly-reference-geometry" => "Work geometry and sketches of the assembly",
            "assembly-work-geometry" => {
                "Work geometry of the assembly as fixed construction geometry"
            }
            "part-work-geometry" => "Work geometry of the part as fixed construction geometry",
            "part-work-geometry-unread" => "Work geometry of the part that cannot be read",
            "part-work-geometry-left-out" => "Work geometry of a part inside an assembly",
            "part-ucs" => "User coordinate systems of the part",
            "sketches-hidden" => "Sketches hidden or shown as in Inventor",
            "assembly-properties" => "Assembly properties not imported",
            _ => "Not carried over",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Length,
    Angle,
    Number,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    /// A value with its unit (`240 mm`, `33 deg`, `2`) or the name of another parameter.
    pub expression: String,
    pub quantity: Quantity,
    /// The expression is the parameter's own value, not a reference.
    pub literal: bool,
}

/// A parameter whose value is a text, not a number.
#[derive(Debug, Clone, PartialEq)]
pub struct TextParameter {
    pub name: String,
    pub text: String,
}

impl Parameter {
    /// Whether SolidCraft has it as a number without a unit. The name of another parameter
    /// is written only when that one is a plain number too (MAPPING.md "Parameters").
    pub fn plain(&self) -> bool {
        self.quantity == Quantity::Number
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Sketch(Sketch),
    Extrude(Extrude),
    Revolve(Revolve),
    Coil(Coil),
    Emboss(Emboss),
    Fillet(Fillet),
    Chamfer(Chamfer),
    Mirror(Mirror),
    Hole(Hole),
    Pattern(Pattern),
    Import(Import),
    Shell(Shell),
    Sweep(Sweep),
    Loft(Loft),
    Split(Split),
    Remove(Remove),
    Move(Move),
    Scale(Scale),
    DeleteFaces(DeleteFaces),
    MoveFace(MoveFace),
    OffsetFaces(OffsetFaces),
    CopyFaces(CopyFaces),
    Thicken(Thicken),
    Rib(Rib),
    Combine(Combine),
    Draft(Draft),
    Sheet(Sheet),
    Flange(Flange),
    Fold(Fold),
    Unfold(Unfold),
    Contour(Contour),
}

/// A finished body that a feature brings into the part (an imported file, a body derived
/// from another part), as it was when it came in.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub name: String,
    /// Where the command script reads the body from, relative to the script: the program
    /// that runs the script writes `step` there first.
    pub file: String,
    /// The body as STEP text.
    pub step: String,
}

impl Chamfer {
    /// Gives the first distance to the other face when the side is unsure: with `flip`, then
    /// with the two sizes in each other's place, since `flip` changes nothing where both faces
    /// stand upright (for an angle as it is between faces square to each other). Whether there
    /// was another way to give.
    pub fn turn(&mut self) -> bool {
        let Some(unsure) = &mut self.unsure else {
            return false;
        };
        unsure.turns += 1;
        match (unsure.turns, &mut self.distance2, &mut self.angle) {
            (1, _, _) => self.flip = !self.flip,
            (2, Some(second), _) => std::mem::swap(&mut self.distance, second),
            (2, None, Some(angle)) => {
                self.distance = format!("({}) * tan({angle})", self.distance);
                *angle = format!("90 deg - ({angle})");
            }
            _ => return false,
        }
        true
    }
}

impl Part {
    /// SolidCraft cuts the chamfer step at `at` as the file has it: nothing is unsure of it
    /// any more. Gives the loss that no longer holds and the one in its place.
    pub fn settle(&mut self, at: usize) -> Option<(Loss, Loss)> {
        let Some(Step::Chamfer(c)) = self.steps.get_mut(at) else {
            return None;
        };
        let gone = c.unsure.take()?.loss;
        let said = Loss {
            severity: "degraded",
            subject: gone.subject.clone(),
            message: format!(
                "which face of the edge has the first distance of {} was found by looking at what SolidCraft cuts: both faces look upwards alike where it compares them, so a change of the features before it can turn the cut the other way round",
                c.name
            ),
            code: "chamfer-side",
        };
        if let Some(i) = self.losses.iter().position(|l| *l == gone) {
            self.losses.remove(i);
        }
        self.losses.push(said.clone());
        Some((gone, said))
    }

    /// Drops SolidCraft's names of the walls: they hold the ids of the steps before them.
    pub fn forget_walls(&mut self) {
        for step in &mut self.steps {
            if let Step::Emboss(e) = step {
                e.wall.named = None;
            }
        }
    }

    /// The bodies the steps bring in whole, in their order.
    pub fn imports(&self) -> impl Iterator<Item = &Import> {
        self.steps.iter().filter_map(|s| match s {
            Step::Import(i) => Some(i),
            _ => None,
        })
    }

    /// Whether the body comes from imports alone: no feature that makes or shapes a body is
    /// rebuilt. Such a part equals its stored solid without any history being checked.
    pub fn import_only(&self) -> bool {
        self.imports().next().is_some()
            && self
                .steps
                .iter()
                .all(|s| matches!(s, Step::Import(_) | Step::Sketch(_)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SketchPlane {
    /// An origin plane: `XY`, `XZ` or `YZ`.
    Origin(&'static str),
    /// The body face through this point.
    Face(V3),
    /// A free plane given by the sketch frame.
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sketch {
    pub name: String,
    pub plane: SketchPlane,
    /// Origin and axes of the sketch coordinates used by its items, in the part.
    pub frame: Frame,
    pub items: Vec<Item>,
    /// The curves and points of a 3D sketch, in the part (mm). A sketch with any is a 3D
    /// sketch: it rests on the XY plane and has no items.
    pub wires: Vec<Wire>,
    /// Whether the file shows the sketch (`layouts::SKETCH_SHOWN`); none for a sketch the
    /// file does not hold as one.
    pub shown: Option<bool>,
}

impl Sketch {
    /// A hidden 3D sketch the import draws itself.
    pub fn drawn_3d(name: String, wires: Vec<Wire>) -> Sketch {
        Sketch {
            name,
            plane: SketchPlane::Origin("XY"),
            frame: Frame {
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
            },
            items: Vec::new(),
            wires,
            shown: Some(false),
        }
    }
}

/// A curve or a point of a 3D sketch, in the part (mm).
#[derive(Debug, Clone, PartialEq)]
pub enum Wire {
    Line { a: V3, b: V3 },
    /// From `start` through `through` to `end`, counter-clockwise about `normal`.
    Arc {
        start: V3,
        through: V3,
        end: V3,
        centre: V3,
        normal: V3,
        radius: f64,
    },
    Point(V3),
    /// A cubic spline by its control points, over even knots; it starts and ends at the outer two.
    Spline { points: Vec<V3> },
}

/// A position in a sketch: an existing point by its id, or coordinates for a new one.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Id(String),
    At(V2),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectionSource {
    /// An origin axis: `X`, `Y` or `Z`.
    Axis(&'static str),
    /// The body edge through this point.
    Edge(V3),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArcSource {
    /// The arc `curve` of the earlier sketch `sketch`.
    Sketch { sketch: String, curve: String },
    /// The body edge through this point.
    Edge(V3),
}

/// A pattern in a sketch. `seeds` and the entities of each copy are ids in the same order: the
/// curves, then single points; a copy says its place along the two directions.
#[derive(Debug, Clone, PartialEq)]
pub struct SketchPattern {
    pub kind: SketchPatternKind,
    pub seeds: Vec<String>,
    pub copies: Vec<([u32; 2], Vec<String>)>,
    /// SolidCraft's name of a number of the pattern, and the parameter that gives it.
    pub expressions: Vec<(&'static str, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SketchPatternKind {
    /// `angle` is that of the whole pattern, in degrees.
    Circular {
        center: String,
        count: u32,
        angle: f64,
    },
    /// Along `line`; `second` is the count, the spacing and the line of the other direction.
    Rectangular {
        count: u32,
        spacing: f64,
        line: String,
        second: Option<(u32, f64, String)>,
    },
}

/// The parts of a sketch in the order they are made. Curves get the ids `l1`, `l2`, ... (lines,
/// projections), `c1`, ... (circles) and `a1`, ... (arcs); their points `l1.start`, `l1.end`,
/// `c1.center`, `a1.start`, `a1.end`, `a1.center`. Positions (`*_at`, `ends`) are always given,
/// also where a `Place` names an existing point.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Curves and points drawn above that are the copies of others drawn above.
    Pattern(SketchPattern),
    Line {
        id: String,
        a: Place,
        b: Place,
        ends: [V2; 2],
        construction: bool,
    },
    Projection {
        id: String,
        source: ProjectionSource,
        ends: [V2; 2],
        construction: bool,
        /// The body whose edge it is, when the part has several and the file says which.
        body: Option<String>,
    },
    Point {
        id: String,
        at: V2,
    },
    Circle {
        id: String,
        center: Place,
        center_at: V2,
        radius: f64,
        construction: bool,
    },
    /// From `start` to `end` around `center`, counter-clockwise unless `clockwise`.
    Arc {
        id: String,
        center: Place,
        start: Place,
        end: Place,
        center_at: V2,
        start_at: V2,
        end_at: V2,
        clockwise: bool,
        construction: bool,
    },
    /// An arc of an earlier sketch or of a body edge projected into this one, counter-clockwise
    /// from `start_at` to `end_at`. Its points get the ids SolidCraft gives projected points:
    /// `p1`, `p2`, ... through the sketch, here centre, start, end.
    ProjectedArc {
        id: String,
        source: ArcSource,
        center_at: V2,
        start_at: V2,
        end_at: V2,
        construction: bool,
        /// The body whose edge it is, when the part has several and the file says which.
        body: Option<String>,
    },
    /// A circular body edge projected into this sketch as a whole circle; `at` is a point on
    /// the edge. Its centre gets the next projected point id (`p<n>`).
    ProjectedCircle {
        id: String,
        at: V3,
        center_at: V2,
        radius: f64,
        construction: bool,
        /// The body whose edge it is, when the part has several and the file says which.
        body: Option<String>,
    },
    /// A whole ellipse: centre, the end of one half-axis and the other half-axis' length.
    /// Its points get the next two ids `p<n>` (centre, end of the half-axis); id `e<n>`.
    Ellipse {
        id: String,
        center_at: V2,
        major_at: V2,
        minor_radius: f64,
        construction: bool,
    },
    /// Exactly this B-spline: `points.len() + degree + 1` knots, the first and the last
    /// `degree + 1` equal; `weights` (one per point, with degree 2 only) or none. A point
    /// given by position gets the next id `p<n>`; id `s<n>`.
    Spline {
        id: String,
        degree: usize,
        knots: Vec<f64>,
        weights: Vec<f64>,
        points: Vec<(Place, V2)>,
        construction: bool,
    },
    /// The curve `curve`, made just before, stays where it is (`sketch.constraint.fix`): it
    /// stands for a projected curve whose source could not be named.
    Fix {
        curve: String,
    },
    Constraint(Constraint),
}

impl Item {
    /// Whether it is a projected edge that the sketch sees end on: SolidCraft makes one point
    /// of it, named like the points of projections (`p1`, ...), and no line.
    pub(crate) fn is_edge_on(&self) -> bool {
        matches!(self, Item::Projection { source: ProjectionSource::Edge(_), ends, .. }
            if !crate::drawn::has_length(ends))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Distance,
    Horizontal,
    Vertical,
    Angle,
    Diameter,
    Radius,
    ArcLength,
}

/// Constraints name points and curves by id.
#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    /// Two points, or a point and a curve it lies on.
    Coincident {
        a: String,
        b: String,
    },
    /// A line along the sketch's x (`vertical` false) or y axis.
    LineDirection {
        line: String,
        vertical: bool,
    },
    /// Two points on one line along the sketch's x (`vertical` false) or y axis.
    PointsAligned {
        a: String,
        b: String,
        vertical: bool,
    },
    Parallel {
        a: String,
        b: String,
    },
    /// The point stays where it is.
    Fix {
        p: String,
    },
    /// Two lines on one line.
    Collinear {
        a: String,
        b: String,
    },
    Perpendicular {
        a: String,
        b: String,
    },
    Equal {
        a: String,
        b: String,
    },
    Tangent {
        a: String,
        b: String,
    },
    Concentric {
        a: String,
        b: String,
    },
    /// Two points mirrored about a line.
    Symmetric {
        a: String,
        b: String,
        line: String,
    },
    /// Two lines, circles or arcs mirrored about a line; `points` are the pairs of their
    /// points that mirror onto each other (line ends, centres).
    SymmetricCurves {
        a: String,
        b: String,
        line: String,
        points: Vec<(String, String)>,
    },
    Midpoint {
        point: String,
        line: String,
    },
    /// A dimension driven by a parameter. `measure` is `None` where the entities leave no
    /// choice (point to line, line to line). `value` is what the parameter comes to, in mm or
    /// radians. It becomes a driven (reference) dimension where it would over-constrain.
    Dimension {
        entities: Vec<String>,
        measure: Option<Measure>,
        parameter: String,
        value: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    New,
    Cut,
    Join,
    Intersect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Positive,
    Negative,
    Symmetric,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Extrude {
    pub name: String,
    /// Name of the sketch.
    pub sketch: String,
    /// The profile: one point (in the sketch, mm) inside each region of the sketch that
    /// belongs to it.
    pub profiles: Vec<V2>,
    pub operation: Operation,
    pub direction: Direction,
    /// The parameter that gives the distance (the whole distance when symmetric); `None`
    /// when it goes through all or to `to`.
    pub distance: Option<String>,
    /// The parameter that gives the distance on the other side of the sketch plane, for an
    /// extrude with a length of its own on each side (SolidCraft's Two Sides).
    pub distance2: Option<String>,
    /// A point (part mm) of the plane the extrude ends in, or a point on the face of the body
    /// it ends on (SolidCraft's To Object); then `distance` is `None` and it does not go
    /// through all.
    pub to: Option<V3>,
    /// The face at `to` is taken past its edges, for a profile that reaches beyond it.
    pub extend: bool,
    /// A point (part mm) of the plane the extrude starts in instead of the sketch plane
    /// (SolidCraft's From Object), with `to` or with `distance` (which then counts from that
    /// plane, `distance2` the other way).
    pub from: Option<V3>,
    pub tilted: Tilted,
    pub taper: Option<String>,
}

/// The normals of the planes an extrude ends in (through `to`) and starts in (through `from`),
/// where such a plane is not parallel to the sketch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tilted {
    pub to: Option<V3>,
    pub from: Option<V3>,
}

/// The line a revolve turns about.
#[derive(Debug, Clone, PartialEq)]
pub enum RevolveAxis {
    /// The id of a line of the profile's sketch.
    SketchLine(String),
    /// `X`, `Y` or `Z`: an origin axis.
    World(&'static str),
    /// Any other line in the part (mm, unit direction).
    Free { origin: V3, direction: V3 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Revolve {
    pub name: String,
    /// Name of the sketch.
    pub sketch: String,
    /// The profile: one point (in the sketch, mm) inside each region of the sketch that
    /// belongs to it.
    pub profiles: Vec<V2>,
    pub operation: Operation,
    pub axis: RevolveAxis,
    /// The parameter that gives the angle (the whole angle when symmetric); `None` for a
    /// full turn.
    pub angle: Option<String>,
    /// Positive: the profile turns off the sketch plane to the side of the sketch normal.
    pub direction: Direction,
}

/// A profile that turns about an axis and climbs along it, its ends in the plane it was
/// drawn in turned with it. Two of `pitch`, `height` and `turns` are given.
#[derive(Debug, Clone, PartialEq)]
pub struct Coil {
    pub name: String,
    /// Name of the sketch.
    pub sketch: String,
    /// The profile: one point (in the sketch, mm) inside the one region it has.
    pub profiles: Vec<V2>,
    pub operation: Operation,
    pub axis: RevolveAxis,
    /// The line `axis` stands for: a point (mm) and its unit direction.
    pub base: V3,
    pub along: V3,
    /// The parameters of the climb of one turn, of the climb from the first end's middle to the
    /// last end's, and of the number of turns.
    pub pitch: Option<String>,
    pub height: Option<String>,
    pub turns: Option<String>,
    /// It climbs against `along`. The hand stays.
    pub reversed: bool,
    pub left_hand: bool,
}

impl Coil {
    /// The pitch and the number of turns, as SolidCraft keeps a coil.
    pub fn pitch_and_turns(&self) -> (String, String) {
        let part = |a: &Option<String>, by: &Option<String>| match (a, &self.height, by) {
            (Some(a), _, _) => a.clone(),
            (None, Some(height), Some(by)) => format!("({height}) / ({by})"),
            _ => String::new(),
        };
        (part(&self.pitch, &self.turns), part(&self.turns, &self.pitch))
    }
}

/// A profile carried along a path.
#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    pub name: String,
    /// Name of the profile's sketch.
    pub sketch: String,
    /// The profile: one point (in the sketch, mm) inside each region of the sketch that
    /// belongs to it.
    pub profiles: Vec<V2>,
    pub operation: Operation,
    /// Name of the sketch the path is drawn in.
    pub path_sketch: String,
    /// The ids of the path's curves in that sketch, end to end; each is used whole.
    pub path: Vec<String>,
    /// The direction that fixes how the profile turns about the path (the axis of a coil);
    /// `None`: SolidCraft's own rule.
    pub upright: Option<V3>,
}

/// A body through the profiles of several sketches, in their order.
#[derive(Debug, Clone, PartialEq)]
pub struct Loft {
    pub name: String,
    pub sections: Vec<LoftSection>,
    pub operation: Operation,
}

/// One section of a loft.
#[derive(Debug, Clone, PartialEq)]
pub struct LoftSection {
    /// Name of the section's sketch.
    pub sketch: String,
    /// The profile: one point (in the sketch, mm) inside each region of the sketch that
    /// belongs to it.
    pub profiles: Vec<V2>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fillet {
    pub name: String,
    /// A point on each edge.
    pub edges: Vec<V3>,
    /// The parameter that gives the radius.
    pub radius: String,
    /// Whether the edges that run on smoothly from a picked edge are rounded with it
    /// (SolidCraft's own rule when nothing is said); `false`: exactly the picked edges.
    pub tangent_chain: bool,
    /// The `index` of the feature in the file: the stored solid's history has the body as it
    /// was just after the step of the feature with that index.
    pub feature: Option<u32>,
}

/// Another way to ask SolidCraft for a fillet it refuses, or builds otherwise than the file
/// has it (docs/inventor/MAPPING.md "A fillet SolidCraft refuses, asked for another way"). It is
/// used only where the body after it was measured equal to the file's body after the fillet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilletWay {
    /// Exactly the edges the file names, without the edges that run on smoothly from them.
    PickedOnly,
    /// One fillet for each edge, in the file's order.
    EdgeByEdge,
}

impl Fillet {
    /// The fillet asked `way`: the fillets to build in its place, and the loss that says so
    /// (code `fillet-way`, degraded). `None` when the way asks nothing else than the fillet
    /// itself (one fillet for each edge of a fillet with one edge).
    pub fn asked(&self, way: FilletWay) -> Option<(Vec<Fillet>, String)> {
        let name = &self.name;
        match way {
            FilletWay::EdgeByEdge if self.edges.len() > 1 => {
                let each = self.edges.iter().enumerate().map(|(i, &edge)| Fillet {
                    name: if i == 0 {
                        name.clone()
                    } else {
                        format!("{name} edge {}", i + 1)
                    },
                    edges: vec![edge],
                    radius: self.radius.clone(),
                    tangent_chain: true,
                    feature: self.feature,
                });
                let said = format!(
                    "{name} is built as {} fillets, one for each edge in the file's order: SolidCraft does not build the file's body from them as one; the body after them was measured equal to the file's body after the fillet",
                    self.edges.len()
                );
                Some((each.collect(), said))
            }
            FilletWay::EdgeByEdge => None,
            FilletWay::PickedOnly => {
                let said = format!(
                    "{name} rounds exactly the edges the file names and not those that run on smoothly from them: SolidCraft could not build it with them; the body after it was measured equal to the file's body after the fillet"
                );
                Some((
                    vec![Fillet {
                        tangent_chain: false,
                        ..self.clone()
                    }],
                    said,
                ))
            }
        }
    }
}

impl Part {
    /// The part with the fillet step named `fillet` asked `way` ([`Fillet::asked`]), as the
    /// converter writes it when it is told the way (`import_with`), without reading the file
    /// again; the loss stands last. `None` when there is no such step or the way asks
    /// nothing else.
    pub fn with_fillet_asked(&self, fillet: &str, way: FilletWay) -> Option<Part> {
        let at = self
            .steps
            .iter()
            .position(|s| matches!(s, Step::Fillet(f) if f.name == fillet))?;
        let Step::Fillet(asked) = &self.steps[at] else {
            return None;
        };
        let (each, said) = asked.asked(way)?;
        let mut part = self.clone();
        part.steps
            .splice(at..=at, each.into_iter().map(Step::Fillet));
        part.losses.push(Loss {
            severity: "degraded",
            subject: fillet.to_string(),
            message: said,
            code: "fillet-way",
        });
        part.forget_walls();
        Some(part)
    }
}

impl Step {
    /// The name of the sketch or feature.
    pub fn name(&self) -> &str {
        match self {
            Step::Sketch(s) => &s.name,
            Step::Extrude(s) => &s.name,
            Step::Revolve(s) => &s.name,
            Step::Coil(s) => &s.name,
            Step::Emboss(s) => &s.name,
            Step::Fillet(s) => &s.name,
            Step::Chamfer(s) => &s.name,
            Step::Mirror(s) => &s.name,
            Step::Hole(s) => &s.name,
            Step::Pattern(s) => &s.name,
            Step::Import(s) => &s.name,
            Step::Shell(s) => &s.name,
            Step::Sweep(s) => &s.name,
            Step::Loft(s) => &s.name,
            Step::Split(s) => &s.name,
            Step::Remove(s) => &s.name,
            Step::Move(s) => &s.name,
            Step::Scale(s) => &s.name,
            Step::DeleteFaces(s) => &s.name,
            Step::MoveFace(s) => &s.name,
            Step::OffsetFaces(s) => &s.name,
            Step::CopyFaces(s) => &s.name,
            Step::Thicken(s) => &s.name,
            Step::Rib(s) => &s.name,
            Step::Combine(s) => &s.name,
            Step::Draft(s) => &s.name,
            Step::Sheet(s) => &s.name,
            Step::Flange(s) => &s.name,
            Step::Fold(s) => &s.name,
            Step::Unfold(s) => &s.name,
            Step::Contour(s) => &s.name,
        }
    }

    /// The sketches and features this one is built from, by name: the sketches of a
    /// profile, a path or hole centres, the features a mirror or pattern repeats.
    pub fn needs(&self) -> Vec<&str> {
        match self {
            Step::Extrude(s) => vec![&s.sketch],
            Step::Revolve(s) => vec![&s.sketch],
            Step::Coil(s) => vec![&s.sketch],
            Step::Sweep(s) => vec![&s.sketch, &s.path_sketch],
            Step::Loft(s) => s
                .sections
                .iter()
                .map(|section| section.sketch.as_str())
                .collect(),
            Step::Hole(s) => s.points.iter().map(|(sketch, _)| sketch.as_str()).collect(),
            Step::Mirror(s) => s.features.iter().map(String::as_str).collect(),
            Step::Pattern(s) => s.features.iter().map(String::as_str).collect(),
            Step::Remove(s) => vec![&s.split],
            Step::Thicken(s) => vec![&s.faces],
            Step::Rib(s) => vec![&s.sketch],
            Step::Sketch(_)
            | Step::Fillet(_)
            | Step::Chamfer(_)
            | Step::Import(_)
            | Step::Shell(_)
            | Step::Move(_)
            | Step::Scale(_)
            | Step::DeleteFaces(_)
            | Step::MoveFace(_)
            | Step::OffsetFaces(_)
            | Step::CopyFaces(_)
            | Step::Combine(_)
            | Step::Draft(_)
            | Step::Sheet(_)
            | Step::Flange(_)
            | Step::Fold(_)
            | Step::Unfold(_) => Vec::new(),
            Step::Split(s) => match &s.along {
                Some(Along::Curves { sketch, .. }) => vec![sketch],
                Some(Along::Surface { surface, .. }) => vec![surface],
                None => Vec::new(),
            },
            Step::Contour(s) => vec![&s.sketch],
            Step::Emboss(s) => vec![&s.sketch],
        }
    }
}

/// A body divided in two at a plane (MAPPING.md "Split").
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    pub name: String,
    /// The name of the body that is divided. The piece on the side `normal` points to keeps it.
    pub body: String,
    /// A point of the plane (mm) and its normal (a unit vector).
    pub origin: V3,
    pub normal: V3,
    /// The name of the piece on the other side.
    pub piece: String,
    /// What it is divided along in place of the plane.
    pub along: Option<Along>,
    /// At a plane: a corner (mm) of the piece on the side `normal` points to, where the stored
    /// solid's history gives one. The command takes it, since a split made by a command gives
    /// the name to its largest piece; a split of a written document goes by the normal.
    pub keeps: Option<V3>,
}

/// What divides a body when it is no plane; `keeps` is a point (mm) on the piece that keeps
/// the body's name.
#[derive(Debug, Clone, PartialEq)]
pub enum Along {
    /// The curves of a sketch, end to end, swept along the sketch's normal.
    Curves {
        sketch: String,
        curves: Vec<String>,
        keeps: V3,
    },
    /// The whole surface body that the import of this name brings in.
    Surface { surface: String, keeps: V3 },
}

/// A copy of faces of a body as a surface body of the same name (MAPPING.md "Thicken").
#[derive(Debug, Clone, PartialEq)]
pub struct CopyFaces {
    pub name: String,
    /// A point on each face.
    pub faces: Vec<V3>,
}

/// A surface given a thickness (MAPPING.md "Thicken").
#[derive(Debug, Clone, PartialEq)]
pub struct Thicken {
    pub name: String,
    /// The name of the surface body, which is that of the step that copies the faces.
    pub faces: String,
    /// An expression; negative against the normals of the faces.
    pub thickness: String,
    pub operation: Operation,
}

/// A wall grown from open curves to the solid (MAPPING.md "Rib").
#[derive(Debug, Clone, PartialEq)]
pub struct Rib {
    pub name: String,
    pub sketch: String,
    /// The ids of the curves in their sketch, in the order of the chain.
    pub curves: Vec<String>,
    /// An expression; half of it on each side.
    pub thickness: String,
    /// Along the sketch's normal, the thickness across the curves; otherwise in the sketch's
    /// plane, the thickness across that.
    pub normal: bool,
    /// The open ends run on to the solid.
    pub extend: bool,
    pub draft: Option<String>,
}

/// Bodies taken out of the part: the piece a split that trims a solid cuts off, the surface a
/// thicken was made from, or the solid a mirror puts its image in the place of.
#[derive(Debug, Clone, PartialEq)]
pub struct Remove {
    pub name: String,
    /// The names of the bodies.
    pub bodies: Vec<String>,
    /// The name of the step that made them, or of the mirror that copied them.
    pub split: String,
}

/// Whole bodies turned about an axis, then moved (MAPPING.md "Move body, direct edit").
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub name: String,
    /// The names of the bodies.
    pub bodies: Vec<String>,
    /// A point of the axis (mm), its direction (right-handed) and the angle; none: only moved.
    pub turn: Option<(V3, V3, String)>,
    /// The ways along x, y and z.
    pub translate: [String; 3],
}

/// Bodies joined to one, cut from it or intersected with it (MAPPING.md "Combine").
#[derive(Debug, Clone, PartialEq)]
pub struct Combine {
    pub name: String,
    /// The name of the body that stays.
    pub target: String,
    /// The names of the others.
    pub tools: Vec<String>,
    pub operation: Operation,
    /// Do the others stay as well?
    pub keep_tools: bool,
}

impl Combine {
    pub fn does(&self) -> &'static str {
        match self.operation {
            Operation::New | Operation::Join => "join",
            Operation::Cut => "cut",
            Operation::Intersect => "intersect",
        }
    }
}

/// Faces of a body turned about the lines they meet a plane in (MAPPING.md "Face Draft").
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// A point on each face.
    pub faces: Vec<V3>,
    /// How far each face's outward normal turns toward `pull`, an expression.
    pub angle: String,
    /// The plane whose lines on the faces stay: a point and its normal.
    pub origin: V3,
    pub normal: V3,
    /// Along every one of the faces.
    pub pull: V3,
}

/// A body that becomes sheet metal, so that flanges can stand on it (MAPPING.md "Sheet metal
/// flange"). The body stays as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// A point on the side of the sheet that is its front; none: SolidCraft takes the larger.
    pub face: Option<V3>,
    pub rule: Rule,
}

/// A sheet metal rule, one of its own for each sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub name: String,
    /// Expressions.
    pub thickness: String,
    /// The inner radius of a bend.
    pub radius: String,
    /// Where the sheet keeps its length in a bend, 0 its inner face; none: SolidCraft's own.
    pub k_factor: Option<&'static str>,
    /// How wide the relief beside a bend's end is and how deep; none: SolidCraft's own, as
    /// wide as the sheet is thick and half as deep.
    pub relief: Option<[String; 2]>,
}

/// A sheet along a chain of lines and arcs, bent at its corners (MAPPING.md "Sheet metal
/// contour flange").
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    pub name: String,
    pub sketch: String,
    /// The ids of the curves in their sketch, in the order of the chain.
    pub curves: Vec<String>,
    /// An expression; each way when `symmetric`.
    pub distance: String,
    /// The side of the chain the thickness lies on: `side1` its right, seen against the
    /// sketch's normal, `side2` its left, `center` half on each.
    pub orientation: &'static str,
    /// Against the sketch's normal.
    pub reverse: bool,
    pub symmetric: bool,
    pub rule: Rule,
}

impl Rule {
    /// The rule as the design document's table holds it. A bend and a corner get no relief
    /// but the gap; the K factor, SolidCraft's own, counts for flat patterns alone.
    pub fn written(&self) -> serde_json::Value {
        let [width, depth] = self
            .relief
            .clone()
            .unwrap_or([self.thickness.clone(), format!("({}) * 0.5", self.thickness)]);
        serde_json::json!({
            "name": self.name, "thickness": self.thickness, "k_factor": self.k_factor.unwrap_or("0.44"), "bend_radius": self.radius,
            "relief_width": width, "relief_depth": depth,
            "corner_relief": format!("({}) * 4", self.thickness), "corner_relief_shape": "tear",
            "hem_gap": "0.01 mm", "gap": self.thickness,
        })
    }
}

/// A sheet metal flange on edges of the sheet, with its bends (MAPPING.md "Sheet metal flange").
#[derive(Debug, Clone, PartialEq)]
pub struct Flange {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// A point on each edge, on the side of the sheet the flange rises to.
    pub edges: Vec<V3>,
    /// Expressions.
    pub height: String,
    pub angle: String,
    pub radius: String,
    /// `inside`, `outside`, `material_outside` or `tangent`.
    pub position: &'static str,
    /// `outer` or `inner`.
    pub height_from: &'static str,
    /// How far the flange stops short of the edge's start and end (mm); 0: not at all.
    pub setback: [f64; 2],
    /// `obround` or `tear`: the relief beside an end that stops short; none: a straight one.
    pub relief: Option<&'static str>,
}

/// Profiles raised or sunk on the round wall their sketch touches (MAPPING.md "Emboss").
#[derive(Debug, Clone, PartialEq)]
pub struct Emboss {
    pub name: String,
    pub sketch: String,
    pub profiles: Vec<V2>,
    pub depth: String,
    pub sunk: bool,
    pub wall: Wall,
}

/// The round wall of an [`Emboss`].
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    /// The point where the plane of the sketch touches it: SolidCraft wraps on that side.
    pub at: V3,
    pub centre: V3,
    pub axis: V3,
    pub radius: f64,
    /// The body it is on and SolidCraft's own name for it, which a document asks for; known
    /// once SolidCraft was asked (`selfcheck`), and only while no step before it changes.
    pub named: Option<(String, String)>,
}

impl Wall {
    /// Whether `face`, as `model.faces` gives it, is a piece of this cylinder.
    fn is(&self, face: &serde_json::Value) -> bool {
        let v3 = |v: &serde_json::Value| -> Option<V3> {
            Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?])
        };
        let round = &face["cylinder"];
        let (Some(origin), Some(axis), Some(radius)) =
            (v3(&round["origin"]), v3(&round["axis"]), round["radius"].as_f64())
        else {
            return false;
        };
        let across = |v: V3| {
            let along: f64 = (0..3).map(|i| v[i] * self.axis[i]).sum();
            (0..3).map(|i| (v[i] - along * self.axis[i]).powi(2)).sum::<f64>().sqrt()
        };
        let off = std::array::from_fn(|i| origin[i] - self.centre[i]);
        (radius - self.radius).abs() < 1e-6 && across(axis) < 1e-9 && across(off) < 1e-6
    }

    /// Finds the wall among the `faces` of each body; `None` when none or several fit. Of
    /// several pieces of the cylinder it is the one at the height of `at`.
    pub fn find(&self, faces: &[(String, Vec<serde_json::Value>)]) -> Option<(String, String)> {
        let fit: Vec<(&String, &serde_json::Value)> = faces
            .iter()
            .flat_map(|(body, faces)| faces.iter().filter(|f| self.is(f)).map(move |f| (body, f)))
            .collect();
        let mut found = fit.iter().filter(|(_, f)| fit.len() == 1 || self.reaches(f));
        let (body, face) = found.next().filter(|_| found.next().is_none())?;
        Some(((*body).clone(), face["name"].as_str()?.to_string()))
    }

    /// Whether a piece of the cylinder, by its area and its middle, is as long at least that
    /// it holds the height of `at` (a groove divides the wall in two).
    fn reaches(&self, face: &serde_json::Value) -> bool {
        let Some(area) = face["area"].as_f64() else { return false };
        let middle: Option<Vec<f64>> =
            (0..3).map(|i| face["centroid"].get(i)?.as_f64()).collect();
        let Some(middle) = middle else { return false };
        let off: f64 = (0..3).map(|i| (middle[i] - self.at[i]) * self.axis[i]).sum();
        off.abs() < area / (4.0 * std::f64::consts::PI * self.radius)
    }
}

/// A sheet unfolded, or folded back (MAPPING.md "Cut across the bends").
#[derive(Debug, Clone, PartialEq)]
pub struct Unfold {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// A point on the plate that stays where it is; none: the sheet is folded back.
    pub fixed: Option<V3>,
}

/// A sheet bent at a line drawn on it (MAPPING.md "Sheet metal fold").
#[derive(Debug, Clone, PartialEq)]
pub struct Fold {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// The drawn line: its sketch and its id there; none when its direction there is not sure.
    pub line: Option<(String, String)>,
    /// The ends of the line.
    pub ends: [V3; 2],
    /// Expressions.
    pub angle: String,
    pub radius: String,
    /// `centerline`, `start` or `end`: what of the bend lies at the line.
    pub position: &'static str,
    /// `left` or `right` of the line, seen from the side of the sheet it lies on.
    pub stays: &'static str,
    /// Whether the other side turns away from the side the line lies on.
    pub flip: bool,
}

/// Faces of a body moved along their own normals (MAPPING.md "Size").
#[derive(Debug, Clone, PartialEq)]
pub struct OffsetFaces {
    pub name: String,
    /// The name of the body.
    pub body: String,
    /// A point on each face.
    pub faces: Vec<V3>,
    /// How far outward, an expression.
    pub distance: String,
}

/// One face of a body moved or turned, the faces beside it drawn along (MAPPING.md "Moved
/// faces").
#[derive(Debug, Clone, PartialEq)]
pub struct MoveFace {
    pub name: String,
    /// The name of the body.
    pub body: String,
    pub moved: FaceMotion,
    /// The shift along x, y and z as expressions, the parameters the user typed where they say it.
    pub translate: [String; 3],
}

/// Faces taken off a body, the gap closed by the faces beside it (MAPPING.md "Delete face").
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteFaces {
    pub name: String,
    /// A point (mm) on each face.
    pub faces: Vec<V3>,
    /// The name of the body, when it has one here.
    pub body: Option<String>,
}

/// Whole bodies scaled about a point that stays where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Scale {
    pub name: String,
    /// The names of the bodies.
    pub bodies: Vec<String>,
    pub origin: V3,
    /// One factor for all directions, or one each along x, y and z.
    pub factors: Vec<String>,
}

/// A body hollowed out to a wall.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    pub name: String,
    /// A point on each face that is removed; none: the body stays closed around a hollow.
    pub faces: Vec<V3>,
    /// The parameter that gives the wall's thickness.
    pub thickness: String,
    /// The wall is put on the outside of the body's faces, not on the inside.
    pub outside: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chamfer {
    pub name: String,
    /// A point on each edge.
    pub edges: Vec<V3>,
    /// The parameter that gives how far the cut reaches along the first face (along both when
    /// nothing else is given).
    pub distance: String,
    /// The parameter for the second face, or
    pub distance2: Option<String>,
    /// the parameter for the angle between the first face and the cut.
    pub angle: Option<String>,
    /// The first face is the one of the two that looks upwards less.
    pub flip: bool,
    /// The cut runs on along the edges that go on smoothly from the picked ones; off, only
    /// the picked edges are cut.
    pub tangent_chain: bool,
    /// Which face SolidCraft takes first is not known: `flip` is a guess until the face it
    /// cuts was looked at.
    pub unsure: Option<Unsure>,
}

/// What tells whether a [`Chamfer`] of one edge has its first distance on the right face
/// (MAPPING.md "Asked which way round").
#[derive(Debug, Clone, PartialEq)]
pub struct Unsure {
    /// Points on the cut the file stores, where it meets the two faces beside it.
    pub touches: [V3; 6],
    /// The loss that holds until SolidCraft was asked.
    pub loss: Loss,
    /// How many other ways [`Chamfer::turn`] gave already.
    pub turns: u8,
}

impl Unsure {
    /// Whether the cut the file stores is one of `faces`, as `model.faces` gives them: a flat
    /// face or a cone through all its points.
    pub fn stands(&self, faces: &[(String, Vec<serde_json::Value>)]) -> bool {
        let v3 = |v: &serde_json::Value| -> Option<V3> {
            Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?])
        };
        let dot = |a: V3, b: V3| -> f64 { (0..3).map(|i| a[i] * b[i]).sum() };
        let from = |p: V3, o: V3| -> V3 { std::array::from_fn(|i| p[i] - o[i]) };
        // how far `p` is from the face's surface
        let off = |face: &serde_json::Value, p: V3| -> Option<f64> {
            if let Some(normal) = v3(&face["plane_normal"]) {
                return Some(dot(from(p, v3(&face["point"])?), normal).abs());
            }
            let cone = &face["cone"];
            let (apex, axis) = (v3(&cone["apex"])?, v3(&cone["axis"])?);
            let half = cone["half_angle_deg"].as_f64()?.to_radians();
            let d = from(p, apex);
            let along = dot(d, axis);
            let out = (dot(d, d) - along * along).max(0.0).sqrt();
            Some((out * half.cos() - along.abs() * half.sin()).abs())
        };
        faces.iter().flat_map(|(_, faces)| faces).any(|face| {
            self.touches
                .iter()
                .all(|&p| off(face, p).is_some_and(|d| d < 1e-5))
        })
    }
}

/// The shape of a hole at its start.
#[derive(Debug, Clone, PartialEq)]
pub enum HoleForm {
    Plain,
    /// Parameters: diameter and depth of the wider cylinder at the start.
    Counterbore {
        diameter: String,
        depth: String,
    },
    /// Parameters: diameter of the cone at the start and its full angle.
    Countersink {
        diameter: String,
        angle: String,
    },
}

/// Where a hole ends.
#[derive(Debug, Clone, PartialEq)]
pub enum HoleEnd {
    Through,
    /// The parameter that gives the depth of the full-diameter cylinder.
    Depth(String),
    /// A point (mm): the hole ends in the plane through it across its axis.
    To(V3),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    pub name: String,
    /// Name of the sketch and the ids of the points in it that are the centres; `None` for a
    /// hole at `position` alone.
    pub points: Option<(String, Vec<String>)>,
    /// One sketch point, drilled along `direction` whatever lies around it. Otherwise the
    /// holes at sketch points run into the material beside the sketch plane.
    pub single: bool,
    /// The (first) centre and the way the hole runs, in the part (mm, unit vector).
    pub position: V3,
    pub direction: V3,
    /// The parameter that gives the diameter.
    pub diameter: String,
    pub end: HoleEnd,
    /// The parameter that gives the full angle of the drill point; `None` for a flat bottom.
    pub tip_angle: Option<String>,
    pub form: HoleForm,
    /// The depths count from the centre in the sketch plane, which may lie above the body
    /// (SolidCraft's `measure_from: "position"`); otherwise from the face the hole enters by.
    pub from_plane: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MirrorPlane {
    Origin(&'static str),
    Free { origin: V3, normal: V3 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mirror {
    pub name: String,
    /// Names of the mirrored features; empty when it mirrors whole bodies.
    pub features: Vec<String>,
    /// The bodies it mirrors whole.
    pub solids: Option<PatternSolids>,
    pub plane: MirrorPlane,
}

/// One direction of a rectangular pattern: the copies stand `spacing` apart along `direction`.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternRow {
    /// A unit vector in the part.
    pub direction: V3,
    /// How many there are along it, the original included: a parameter name or a number.
    pub count: String,
    /// The distance from one to the next: an expression of parameters.
    pub spacing: String,
    /// The copies stand on both sides of the original; with an even count the side of
    /// `direction` has one more.
    pub centred: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Rectangular {
        first: PatternRow,
        second: Option<PatternRow>,
    },
    /// Copies turned about the line through `origin` (mm) along `direction` (a unit vector),
    /// by the right-hand rule, or the other way when `reversed`.
    Circular {
        origin: V3,
        direction: V3,
        count: String,
        /// The angle from the first to the last; `None` for a full turn shared out evenly.
        angle: Option<String>,
        reversed: bool,
        /// The copies stand on both sides of the original, as in a [`PatternRow`].
        centred: bool,
    },
    /// Copies along the curves `path` of the sketch `sketch`, the original at the first one's
    /// start.
    Path {
        sketch: String,
        path: Vec<String>,
        count: String,
        /// From one copy to the next, along the path.
        spacing: String,
        /// The copies turn with the path.
        turned: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub name: String,
    /// Names of the repeated features; empty when it repeats whole bodies.
    pub features: Vec<String>,
    /// The bodies it repeats whole.
    pub solids: Option<PatternSolids>,
    pub kind: PatternKind,
    /// The copies it does not make.
    pub skip: Vec<LeftOut>,
}

/// What a pattern or mirror of whole bodies repeats.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternSolids {
    /// The bodies' names.
    pub bodies: Vec<String>,
    /// The copies join the body where they touch it; else each is a body of its own.
    pub join: bool,
}

/// A copy a pattern leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    /// Its number, 1 the original, the second direction counted before the first.
    pub number: u32,
    /// How many steps it stands from the original along each direction.
    pub steps: [u32; 2],
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn line(id: &str, a: Place, b: Place, ends: [V2; 2]) -> Item {
        Item::Line {
            id: id.into(),
            a,
            b,
            ends,
            construction: false,
        }
    }

    fn id(s: &str) -> Place {
        Place::Id(s.into())
    }

    /// A hand-made part: a 40 x 20 plate with one rounded corner, 5 thick, and a rounded edge.
    pub(crate) fn sample() -> Part {
        let frame = Frame {
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        };
        let items = vec![
            line(
                "l1",
                Place::At([0.0, 0.0]),
                Place::At([40.0, 0.0]),
                [[0.0, 0.0], [40.0, 0.0]],
            ),
            line(
                "l2",
                id("l1.end"),
                Place::At([40.0, 15.0]),
                [[40.0, 0.0], [40.0, 15.0]],
            ),
            line(
                "l3",
                Place::At([35.0, 20.0]),
                Place::At([0.0, 20.0]),
                [[35.0, 20.0], [0.0, 20.0]],
            ),
            line(
                "l4",
                id("l3.end"),
                id("l1.start"),
                [[0.0, 20.0], [0.0, 0.0]],
            ),
            Item::Arc {
                id: "a1".into(),
                center: Place::At([35.0, 15.0]),
                start: id("l2.end"),
                end: id("l3.start"),
                center_at: [35.0, 15.0],
                start_at: [40.0, 15.0],
                end_at: [35.0, 20.0],
                clockwise: false,
                construction: false,
            },
            Item::Constraint(Constraint::LineDirection {
                line: "l1".into(),
                vertical: false,
            }),
            Item::Constraint(Constraint::Tangent {
                a: "l2".into(),
                b: "a1".into(),
            }),
            Item::Constraint(Constraint::Dimension {
                entities: vec!["l1.start".into(), "l1.end".into()],
                measure: Some(Measure::Horizontal),
                parameter: "width".into(),
                value: 40.0,
            }),
        ];
        Part {
            release: Release {
                major: 28,
                year: 2024,
                schema: 0,
            },
            layout: "verified".into(),
            health: Health::default(),
            counts: Counts {
                extrude: 1,
                fillet: 1,
                ..Counts::default()
            },
            parameters: vec![
                Parameter {
                    name: "width".into(),
                    expression: "40 mm".into(),
                    quantity: Quantity::Length,
                    literal: true,
                },
                Parameter {
                    name: "thick".into(),
                    expression: "5 mm".into(),
                    quantity: Quantity::Length,
                    literal: true,
                },
                Parameter {
                    name: "depth".into(),
                    expression: "thick".into(),
                    quantity: Quantity::Length,
                    literal: false,
                },
                Parameter {
                    name: "count".into(),
                    expression: "3".into(),
                    quantity: Quantity::Number,
                    literal: true,
                },
            ],
            text_parameters: Vec::new(),
            steps: vec![
                Step::Sketch(Sketch {
                    name: "Sketch1".into(),
                    plane: SketchPlane::Origin("XY"),
                    frame,
                    items,
                    wires: Vec::new(),
                    shown: None,
                }),
                Step::Extrude(Extrude {
                    extend: false,
                    tilted: Default::default(),
                    name: "Extrusion1".into(),
                    sketch: "Sketch1".into(),
                    profiles: vec![[20.0, 10.0]],
                    operation: Operation::New,
                    direction: Direction::Positive,
                    distance: Some("depth".into()),
                    distance2: None,
                    to: None,
                    from: None,
                    taper: None,
                }),
                Step::Fillet(Fillet {
                    name: "Fillet1".into(),
                    edges: vec![[0.0, 0.0, 2.5]],
                    radius: "thick".into(),
                    tangent_chain: true,
                    feature: None,
                }),
            ],
            features: vec![
                FeatureNote {
                    name: "Extrusion1".into(),
                    kind: "extrude",
                    lost: None,
                    index: None,
                    solid: None,
                },
                FeatureNote {
                    name: "Fillet1".into(),
                    kind: "fillet",
                    lost: None,
                    index: None,
                    solid: None,
                },
            ],
            losses: Vec::new(),
            file_bbox: None,
            bodies: Default::default(),
            metadata: Default::default(),
            component: Default::default(),
            appearance: None,
            work: Default::default(),
        }
    }

    fn rule() -> Rule {
        Rule {
            name: "Solid1".into(),
            thickness: "Thickness".into(),
            radius: "d9".into(),
            k_factor: None,
            relief: None,
        }
    }

    /// The sample part with a contour flange along two curves of `Sketch1` in place of its
    /// solid features.
    pub(crate) fn contoured() -> Part {
        let mut part = sample();
        part.steps.retain(|s| matches!(s, Step::Sketch(_)));
        part.steps.push(Step::Contour(Contour {
            name: "Plate1".into(),
            sketch: "Sketch1".into(),
            curves: vec!["l1".into(), "l2".into()],
            distance: "d7".into(),
            orientation: "side2",
            reverse: true,
            symmetric: false,
            rule: rule(),
        }));
        part
    }

    /// The sheet of [`flanged`], unfolded and folded back.
    pub(crate) fn unfolded() -> Part {
        let mut part = flanged();
        for (name, fixed) in [("Cut1_unfold", Some([1.0, 2.0, 3.0])), ("Cut1_refold", None)] {
            part.steps.push(Step::Unfold(Unfold {
                name: name.into(),
                body: "Solid1".into(),
                fixed,
            }));
        }
        part
    }

    /// The sample part with a flange on its body.
    pub(crate) fn flanged() -> Part {
        let mut part = sample();
        part.steps.push(Step::Sheet(Sheet {
            name: "Solid1 (sheet metal)".into(),
            face: None,
            body: "Solid1".into(),
            rule: rule(),
        }));
        part.steps.push(Step::Flange(Flange {
            name: "Plate2".into(),
            body: "Solid1".into(),
            edges: vec![[1.0, 2.0, 3.0]],
            height: "d7".into(),
            angle: "d8".into(),
            radius: "d9".into(),
            position: "inside",
            height_from: "outer",
            setback: [0.0, 2.5],
            relief: Some("obround"),
        }));
        part
    }

    /// The sample part with its body folded at the line `l1` of `Sketch1`.
    pub(crate) fn folded() -> Part {
        let mut part = flanged();
        part.steps.pop();
        if let Some(Step::Sheet(sheet)) = part.steps.last_mut() {
            sheet.face = Some([4.0, 5.0, 3.0]);
        }
        part.steps.push(Step::Fold(Fold {
            name: "Fold1".into(),
            body: "Solid1".into(),
            line: Some(("Sketch1".into(), "l1".into())),
            ends: [[1.0, 2.0, 3.0], [1.0, 9.0, 3.0]],
            angle: "d8".into(),
            radius: "d9".into(),
            position: "centerline",
            stays: "right",
            flip: true,
        }));
        part
    }

    /// The sample part with a coil of `Sketch1` in place of its solid features.
    pub(crate) fn coiled(size: [Option<&str>; 3], reversed: bool, left_hand: bool) -> Part {
        let mut part = sample();
        part.steps.retain(|s| matches!(s, Step::Sketch(_)));
        let [pitch, height, turns] = size.map(|s| s.map(str::to_string));
        part.steps.push(Step::Coil(Coil {
            name: "Coil1".into(),
            sketch: "Sketch1".into(),
            profiles: vec![[5.0, 2.0]],
            operation: Operation::New,
            axis: RevolveAxis::SketchLine("l1".into()),
            base: [0.0, 0.0, 0.0],
            along: [0.0, 1.0, 0.0],
            pitch,
            height,
            turns,
            reversed,
            left_hand,
        }));
        part
    }

    /// The sample part with a revolve of `Sketch1` in place of its solid features.
    pub(crate) fn revolved(axis: RevolveAxis, angle: Option<&str>, direction: Direction) -> Part {
        let mut part = sample();
        part.steps.retain(|s| matches!(s, Step::Sketch(_)));
        part.steps.push(Step::Revolve(Revolve {
            name: "Revolution1".into(),
            sketch: "Sketch1".into(),
            profiles: vec![[5.0, 2.0]],
            operation: Operation::New,
            axis,
            angle: angle.map(str::to_string),
            direction,
        }));
        part
    }

    /// A groove divides a wall in two: the piece that holds the height of the point is taken,
    /// and none when the point lies in the groove.
    #[test]
    fn the_piece_of_a_wall_at_its_height_is_found() {
        let piece = |name: &str, from: f64, to: f64| {
            serde_json::json!({
                "name": name,
                "area": 2.0 * std::f64::consts::PI * 5.0 * (to - from),
                "centroid": [0.0, 0.0, (from + to) / 2.0],
                "cylinder": { "origin": [0.0, 0.0, 0.0], "axis": [0.0, 0.0, 1.0], "radius": 5.0 },
            })
        };
        let faces =
            [("Body1".to_string(), vec![piece("low", 0.0, 10.0), piece("high", 12.0, 30.0)])];
        let found = |z: f64| {
            let wall = Wall {
                at: [5.0, 0.0, z],
                centre: [0.0; 3],
                axis: [0.0, 0.0, 1.0],
                radius: 5.0,
                named: None,
            };
            wall.find(&faces).map(|(_, face)| face)
        };
        assert_eq!(found(4.0).as_deref(), Some("low"));
        assert_eq!(found(20.0).as_deref(), Some("high"));
        assert_eq!(found(11.0), None);
    }
}
