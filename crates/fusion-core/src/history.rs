//! The history of a Fusion design as SolidCraft features (docs/fusion/FORMAT.md "The
//! history", docs/fusion/MAPPING.md "History"): the user parameters, the sketches (lines,
//! circles and arcs, fixed), the extrudes of one side, of two or symmetric, by a distance or
//! through all, from their profile's plane or an offset from it, with their taper angles,
//! the fillets of one
//! radius and the chamfers of one distance on straight and circular edges, of a design
//! whose feature list holds nothing else. Whatever is not read by a rule of the docs is a
//! [`Refusal`]: the design then stays its exact solids, and the refusal says why. Whether
//! the history gives the stored solids is not decided here (`selfcheck::history`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use autodesk_core::brep::{Border, Curve as EdgeCurve, LoneEdge, NamedEdge, SplineSurface, Surface, SurfaceGrid, TaggedFace};
use autodesk_core::curve::{Flat, Nurbs};
use autodesk_core::geom::{num, Shape, V2};
use autodesk_core::regions::{self, Loop, Piece};
use serde_json::{json, Value};

use crate::closed::{closed_now, Side};
use crate::structure::{self, Cursor, Loss, Meta, Ref};

const FEATURES: &str = "2F4C1849";
const PARAMETER: &str = "7A6A3D31";
const ITEM: &str = "D91D429C";
const SKETCH_FEATURE: &str = "8DA771B7";
const SKETCH: &str = "44A64366";
const PLACEMENT: &str = "7B6C3C2D";
/// A sketch's own frame, beside its feature's placement.
const SKETCH_FRAME: &str = "F47A46FB";
/// What a base feature and the sketches drawn inside it both refer to.
const BASE_EDIT: &str = "493A89BA";
/// From the component of the object a holder names to the holder's own.
const HOLDER_TRANSFORM: &str = "2DF7DA30";
const LINE: &str = "DCA267ED";
const CIRCLE: &str = "F0130424";
const SPLINE: &str = "D82E012F";
const ELLIPSE: &str = "FF23079A";
const SPLINE_CURVE: &str = "F81C561A";
/// A conic: a spline of degree 2 with weights.
const CONIC: &str = "111A78C2";
/// A spline without the second part [`SPLINE`] has.
const PLAIN_SPLINE: &str = "EE518F9E";
/// A sketch's text, and the older kind of it.
const TEXTS: [&str; 2] = ["E0618268", "F0B1AFA3"];
const EXTRUDE: &str = "DD405BC2";
const REVOLVE: &str = "E3849A15";
const SWEEP: &str = "FCBB1707";
const BOX: &str = "F193B033";
const CYLINDER: &str = "6AA4C36C";
const PROFILE: &str = "2CA5A1CD";
const SELECTION: &str = "4BD53E5A";
const PIECES: &str = "0D57BD2F";
const FACES_PROFILE: &str = "5662F619";
const FILLET: &str = "A07D5F17";
const EDGE_SET: &str = "4A557CE2";
/// The pick of a rule fillet, which keeps copies of the edges its rule `5E1EC0D0` gave.
const RULE_PICK: &str = "DFE2F969";
/// The pick of a full round: a face and the two beside it.
const ROUND_PICK: &str = "A9D2884D";
const CHAMFER: &str = "F757D611";
const HOLE: &str = "1C037A07";
const HOLE_POINT: &str = "69EE2FA7";
const HOLE_PLANE: &str = "F2A7590D";
const THREAD: &str = "584D9526";
const OFFSET_FACES: &str = "D087EFE5";
const COMBINE: &str = "2A94257F";
const BODY_SELECTION: &str = "9716F783";
const MOVE: &str = "64E40C8E";
const SPLIT: &str = "65CA3206";
const REMOVE_BODY: &str = "4A782808";
const SHELL: &str = "E8063467";
const DELETE_FACE: &str = "29EF07D3";
const DRAFT: &str = "F4163A07";
const TRANSFORM: &str = "84E6245F";
const MIRROR: &str = "D1728651";
const MIRROR_DEFINITION: &str = "C444E6AD";
const PATTERN: &str = "AE12AD3F";
const PATTERN_DEFINITION: &str = "EA0E146E";
const PATTERN_INSTANCE: &str = "AD719C1A";
const CIRCULAR: &str = "11F1A5CE";
const CIRCULAR_DEFINITION: &str = "7493A99D";
/// A direction of a pattern: the class of a hole's plane.
const DIRECTION: &str = HOLE_PLANE;
const COUNT_ITEM: &str = "A085449A";
const PLANE_SELECTION: &str = "5A1BF548";
/// A picked point of a sketch, and the copy of it a selection keeps.
const POINT_PICK: &str = "D95DBAC0";
const POINT_COPY: &str = "994C518A";
/// What such a selection picks when it is a line of a sketch.
const SKETCH_PICK: &str = "E2CEFD18";
/// The selection of a sketch text.
const TEXT_SELECTION: &str = "92F9A5F4";
const FRAME: &str = "CC54ECAD";
const PLANE_NAME: &str = "90055C05";
const ORIGIN_PLANE: &str = "8D424E29";
const BASE_FEATURE: &str = "D7015B81";
/// A base feature whose bodies are copies of bodies made elsewhere (FORMAT.md "Derived base
/// features"); the features that make such copies, which its record names as its maker.
const DERIVED: &str = "B1E5B971";
const MIRROR_COMPONENT: &str = "71BBEDD5";
const EXTERNAL_DERIVED: &str = "8ACBA2E5";
const DERIVED_CONTEXT: &str = "428956BD";
/// The feature that puts bodies made elsewhere into a component, as a base feature there.
const PASTE_BODIES: &str = "BA3059E4";
/// A Form, the holder of the copies of its bodies and a T-spline body it holds (FORMAT.md
/// "Form").
const FORM: &str = "6C90740C";
const FORM_EDIT: &str = "E079B079";
/// The PCBExtrude of a copper layer; the one of a soldermask, or of a board's drill holes;
/// a PCBHole.
const PCB_COPPER: &str = "2BB91A84";
const PCB_EXTRUDE: &str = "94B9F77E";
const PCB_HOLE: &str = "3E2187AA";
/// The design's link to its PCB layout.
const PCB_LINK: &str = "369DDC0A";
/// The table of the operations of a component's features.
const OPERATIONS: &str = "5D89B935";
const TSPLINE_BODY: &str = "FA1F0081";
const BODY_RECORD: &str = "D26351F0";
const BODY: &str = "D3937028";
const ITEM_LIST: &str = "3A6D1E62";
const OWNER: &str = "C3423E04";
const COMPONENT: &str = "E03784ED";
const GROUP: &str = "A917FE80";
const TIMELINE: &str = "B65B5682";
/// The state of a timeline item.
const STATE: &str = "6CCF41D5";
/// The messages Fusion shows on an object, and how grave they are.
const MESSAGES: &str = "5FBE538E";
/// The class every feature derives from (FORMAT.md "Features the feature list leaves out").
const FEATURE: &str = "A2052F46";
/// The feature that brings bodies made in another component into a new one, as a base
/// feature there: ComponentFromBodies.
const MOVER: &str = "56225BC7";
/// Timeline entries that leave the solids of the component they stand in as they are
/// (FORMAT.md "Entries that make no geometry"): (class, the code of the loss that says
/// what is not carried over of it; empty: nothing).
const NEUTRAL: [(&str, &str); 35] = [
    ("54F9ACE8", ""),
    ("8EE00B00", "position-snapshots"),
    (GROUP, "timeline-groups"),
    ("D869265F", "work-geometry"),
    ("803DEC43", "work-geometry"),
    ("5F40832C", "work-geometry"),
    ("0EE4A83E", "canvases"),
    ("02E8AA49", "joint-origins"),
    (EXTERNAL_DERIVED, "derive-links"),
    (DERIVED_CONTEXT, "derive-links"),
    // what makes, places again or removes an occurrence: the design holds the occurrences
    // the file has, each where it stands
    (CREATE_COMPONENT, ""),
    ("D57B1A22", ""),
    ("428B5C6E", ""),
    ("2931E994", ""),
    ("66E375EA", ""),
    ("8DBAF917", ""),
    ("D3DC9613", ""),
    ("E8816367", "component-copies"),
    ("85B1FC69", "component-copies"),
    ("EBCDE6CC", "component-copies"),
    ("71BBEDD5", "component-copies"),
    // what holds occurrences to each other: counted for the design ([`joints`])
    (JOINTS[0], ""),
    (JOINTS[1], ""),
    (JOINTS[2], ""),
    (JOINTS[3], ""),
    (JOINTS[4], ""),
    ("1339A425", "decals"),
    // ReparentDecal: takes a body's decals along to another component
    ("221EA5C3", ""),
    // what brings a mesh in and what changes one (FORMAT.md "Mesh bodies"); the mesh bodies
    // themselves are the structure's to name. Convert Mesh `62B85DC3` makes a solid: not here
    ("99F6967E", "meshes"),
    ("548B7CBE", "meshes"),
    ("DDB7BC00", "meshes"),
    ("BE693D4C", "meshes"),
    ("68691143", "meshes"),
    ("CA2AE956", "meshes"),
    ("82824A10", "meshes"),
];
/// The feature that makes an empty component and its occurrence; no feature list holds it.
const CREATE_COMPONENT: &str = "78B9DEFC";
/// Joint, As-built joint, Ground, Motion link and Geometric relationship: they hold occurrences to each other or
/// to the design, and change no body (FORMAT.md "Entries that make no geometry").
const JOINTS: [&str; 5] = ["8DFDD543", "AA8B3D40", "21E03EC1", "29098FE8", "D0F69AAA"];
/// The refusal of a timeline of base features only: its bodies have no history in the
/// file, so the stored solids are all there is to import.
pub const BASE_ONLY: &str = "base-features-only";

/// The refusal of a timeline in which nothing but Forms, and base features beside them,
/// makes bodies: SolidCraft has no feature for a Form, so nothing of it would be rebuilt
/// and the stored solids are all there is to import.
pub const FORMS_ONLY: &str = "forms-only";

/// The refusal of a timeline that is a copper or soldermask layer of an electronics design:
/// the file holds no outline of it, only its solids, so nothing of it would be rebuilt.
pub const LAYERS_ONLY: &str = "pcb-layers-only";

/// Whether the refusal `code` is of a timeline that holds nothing to rebuild ([`BASE_ONLY`],
/// [`FORMS_ONLY`], [`LAYERS_ONLY`]): its component is counted apart, neither a history kept
/// nor one lost.
pub fn nothing_to_rebuild(code: &str) -> bool {
    [BASE_ONLY, FORMS_ONLY, LAYERS_ONLY].contains(&code)
}

/// The code of a design that stores no history: its class table names no feature list, no
/// timeline and no feature class (docs/fusion/FORMAT.md "Designs without a history"). No
/// refusal either: the stored solids are all the file has of its bodies.
pub const NO_HISTORY: &str = "no-history";
/// The refusal of a component whose bodies a feature of another component brought into it.
const MOVED: &str = "bodies-of-another-component";
const CHAMFER_SET: &str = "0D383DB2";
const RECIPE: &str = "7ACC2A03";
/// The copy a selection keeps of a face: a number, no geometry.
const FACE_COPY: &str = "C46D3EEB";
/// Names a `.smb` (the GUID as the file writes it), and its list of what the copies of the
/// component's selections keep there.
const BLOB_MODEL: &str = "40DCC3F41D";
const KEPT_LIST: &str = "E55D0457";
const STRAIGHT_EDGE: &str = "50AEE8B4";
const CIRCULAR_EDGE: &str = "B0B3FA59";
const ELLIPSE_EDGE: &str = "98E8921B";
const SPLINE_EDGE: &str = "2319971D";
/// The lines Fusion draws with a curve or a text to shape it, which are no geometry of the
/// sketch (FORMAT.md "Splines", "Ellipses", "Lines that shape a text or a spline"): the handle
/// of a spline, an axis of an ellipse, a side of a text's box (two kinds), a side of a
/// spline's control polygon.
const HELPER_LINES: [&str; 5] = ["AE42BAB6", "58751243", "16DEFC4D", "EA3B930A", "F279874A"];
/// The feature kinds a refusal names (FORMAT.md "Kinds in the feature lists").
const KINDS: [(&str, &str); 73] = [
    ("54F9ACE8", "component made or placed"),
    ("D7015B81", "BaseFeature"),
    ("8DFDD543", "Joint"),
    ("A07D5F17", "Fillet"),
    ("D57B1A22", "PasteInstance"),
    ("F757D611", "Chamfer"),
    ("428B5C6E", "component inserted from another design"),
    ("8EE00B00", "Position snapshot"),
    ("64E40C8E", "Move"),
    (DELETE_FACE, "DeleteFace"),
    ("D869265F", "WorkPlane"),
    ("2A94257F", "Combine"),
    ("AA8B3D40", "As-built joint"),
    ("66E375EA", "DerivedInstance"),
    ("D087EFE5", "OffsetFaces"),
    ("A917FE80", "timeline group"),
    ("D3DC9613", "RemoveInstance"),
    ("BA3059E4", "PasteBodies"),
    ("AE12AD3F", "RectangularPattern"),
    ("1C037A07", "Hole"),
    ("56225BC7", "ComponentFromBodies"),
    ("4A782808", "RemoveBody"),
    (SPLIT, "Split"),
    ("D1728651", "Mirror"),
    ("584D9526", "Thread"),
    ("21B67709", "MoveFace"),
    ("E3849A15", "Revolve"),
    ("11F1A5CE", "CircularPattern"),
    ("21E03EC1", "Ground"),
    ("71BBEDD5", "MirrorComponent"),
    (DRAFT, "Draft"),
    (SHELL, "Shell"),
    ("FCBB1707", "Sweep"),
    ("99F6967E", "base mesh feature"),
    ("548B7CBE", "Scale of a mesh"),
    ("DDB7BC00", "Modify of a mesh"),
    ("BE693D4C", "MeshReduce"),
    ("68691143", "MeshRepair"),
    ("CA2AE956", "GenerateFaceGroups"),
    ("82824A10", "CopyPasteMeshes"),
    ("62B85DC3", "Convert Mesh"),
    ("02E8AA49", "JointOrigin"),
    ("D45FD6C4", "Scale"),
    ("0EE4A83E", "Canvas"),
    ("C3A9ECCE", "Emboss"),
    ("F193B033", "Box"),
    ("B6678572", "Loft"),
    ("8ACBA2E5", "ExternalDerived"),
    ("6AA4C36C", "Cylinder"),
    ("803DEC43", "WorkAxis"),
    ("5F40832C", "WorkPoint"),
    ("B1E5B971", "DerivedBaseFeature"),
    (DERIVED_CONTEXT, "DerivedContext"),
    ("B0EEF272", "PCB"),
    ("78B9DEFC", "CreateComponent"),
    ("2BB91A84", "PCBExtrude"),
    ("94B9F77E", "PCBExtrude"),
    ("3E2187AA", "PCBHole"),
    ("1339A425", "Decal"),
    ("E8816367", "RectangularComponentPattern"),
    ("85B1FC69", "CircularComponentPattern"),
    ("EBCDE6CC", "PathComponentPattern"),
    ("29098FE8", "MotionLink"),
    ("D0F69AAA", "GeometricRelationship"),
    ("2931E994", "inserted fastener"),
    ("8DBAF917", "component made (8DBAF917)"),
    ("359F7902", "Align"),
    ("8ADB24F3", "Arrange"),
    ("74479086", "MoveBody"),
    ("04CA8901", "Lip"),
    ("E9290048", "SnapFit"),
    ("221EA5C3", "ReparentDecal"),
    (FORM, "Form"),
];
const ATTRIBUTE: &[u8] = b"IntrinsicMetaTypeuint64";
/// File lengths are cm.
const MM: f64 = 10.0;
/// Units SolidCraft reads in an expression as Fusion does (tried on 0.54.1: `2 cm` is 20 mm,
/// `1 in` 25.4 mm, `1 ft` 304.8 mm, `30 deg` 30 degrees).
const UNITS: [&str; 6] = ["mm", "cm", "m", "in", "ft", "deg"];
/// Fusion's units of a length.
const LENGTHS: [&str; 5] = ["mm", "cm", "m", "in", "ft"];
/// Names not given to a parameter. SolidCraft 0.54.1 takes any name, these too, but in an
/// expression they would stand for a unit, a constant or a function.
const RESERVED: [&str; 22] = [
    "mm", "cm", "m", "in", "ft", "deg", "rad", "pi", "e", "sin", "cos", "tan", "asin", "acos",
    "atan", "sqrt", "abs", "min", "max", "floor", "ceil", "round",
];

/// Why a design's history is not written: the design stays its exact solids.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The kind of the reason.
    pub code: &'static str,
    /// What of that kind, short, the same text for the same case in every design (the
    /// feature kinds, the curve's kind); may be empty.
    pub what: String,
    pub message: String,
}

fn refusal(code: &'static str, what: &str, message: String) -> Refusal {
    Refusal {
        code,
        what: what.to_string(),
        message,
    }
}

/// What an extrude has besides its first side's length, as expressions. `distance` of an
/// extrude with a second side is signed: a negative one ends on the other side of the start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sides {
    /// The second side's length, against the direction; empty when it goes through all.
    pub second: Option<String>,
    /// The second side goes through everything in the way.
    pub second_all: bool,
    /// The first side's taper angle, positive when it widens away from the start.
    pub taper: Option<String>,
    /// The second side's; written whenever an extrude of two sides has a taper.
    pub second_taper: Option<String>,
    /// The curved or slanted face the extrude ends on; it has no length then.
    pub onto: Option<FaceEnd>,
    /// A thin extrude's wall; the extrude then has no regions.
    pub thin: Option<Thin>,
}

/// The wall of a thin extrude (docs/fusion/MAPPING.md "History", "A thin extrude"): it stands
/// along curves of the sketch instead of filling the regions they bound.
#[derive(Clone, Debug, PartialEq)]
pub struct Thin {
    /// The curves, by their ids in the written sketch.
    pub curves: Vec<String>,
    /// SolidCraft's name of the side of the curves the wall lies on; none: half to each.
    pub side: Option<&'static str>,
    /// The wall's thickness as an expression.
    pub thickness: String,
}

/// Where an extrude ends on a face (docs/fusion/MAPPING.md "History", "An end on a curved or
/// slanted face"), mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceEnd {
    /// A point of the face, where the extrude meets it.
    pub point: [f64; 3],
    /// How far past the face it goes on, the face moved along its normal.
    pub past: f64,
}

impl Sides {
    fn write(&self, extent: &mut Value) {
        if self.second_all {
            // as SolidCraft saves it: without the length it leaves the second side out
            extent["distance2"] = json!("0");
            extent["through_all2"] = json!(true);
        }
        if let Some(FaceEnd { point, past }) = self.onto {
            // as SolidCraft saves it
            extent["distance"] = json!("0");
            extent["to"] = json!(point);
            if past != 0.0 {
                extent["to_offset"] = json!(format!("{} mm", num(past)));
            }
            // it does not take the two together
            if self.taper.is_none() {
                extent["extend_to_face"] = json!(true);
            }
        }
        for (key, value) in [("distance2", &self.second), ("taper", &self.taper), ("taper2", &self.second_taper)] {
            if let Some(value) = value {
                extent[key] = json!(value);
            }
        }
    }

    fn expressions(&mut self) -> impl Iterator<Item = &mut String> {
        [&mut self.second, &mut self.taper, &mut self.second_taper].into_iter().flatten().chain(self.thin.as_mut().map(|t| &mut t.thickness))
    }
}

/// A feature of the history.
#[derive(Debug, Clone, PartialEq)]
pub enum Feature {
    Sketch {
        name: String,
        /// (origin, x axis, y axis) in mm; none: the origin's XY plane.
        plane: Option<[[f64; 3]; 3]>,
        /// The sketch's tables: points, curves, no constraints.
        sketch: Value,
    },
    Extrude {
        name: String,
        /// The sketch feature, by its place among the features.
        sketch: usize,
        /// One point inside each region of the profile, sketch coordinates in mm.
        points: Vec<V2>,
        /// The length as an expression (a parameter's name or a length); empty with `all`.
        distance: String,
        /// Along the sketch's normal.
        positive: bool,
        operation: &'static str,
        /// To both sides of its start: `Some(true)` when the length is each side's,
        /// `Some(false)` when it is the whole.
        symmetric: Option<bool>,
        /// Through everything in the way instead of a length.
        all: bool,
        /// Where it starts, from the sketch's plane along its normal, as an expression.
        offset: Option<String>,
        /// A point of the plane it starts in instead of the sketch's, the component's
        /// coordinates in mm: the plane is parallel to the sketch's.
        from: Option<[f64; 3]>,
        /// The names of the bodies it makes, when a Combine names one of them; of a join
        /// that took one of those into another, the bodies it acts on, the one it went
        /// into first; else none.
        bodies: Vec<String>,
        /// Its profile is the faces of a body that its sketch holds as projections
        /// ([`face_sketch`]: one or several) instead of regions; `points` is then empty.
        face: bool,
        more: Sides,
    },
    /// A box along the component's axes or a cylinder, SolidCraft's own features.
    Primitive {
        name: String,
        /// The box's corner or the middle of the cylinder's base, in the component's
        /// coordinates: each a number of mm or an expression.
        at: [Value; 3],
        /// The cylinder's axis, a unit vector; none: a box.
        axis: Option<[f64; 3]>,
        /// SolidCraft's keys of its sizes, each with its expression: a negative one runs
        /// against the axis.
        sizes: Vec<(&'static str, String)>,
        operation: &'static str,
        bodies: Vec<String>,
    },
    /// A profile turned about a line of its sketch's plane.
    Revolve {
        name: String,
        /// The sketch feature, by its place among the features.
        sketch: usize,
        /// One point inside each region of the profile, sketch coordinates in mm.
        points: Vec<V2>,
        /// The axis: a point of it in mm and its direction, a unit vector, in the
        /// component's coordinates.
        origin: [f64; 3],
        direction: [f64; 3],
        /// The angle as an expression (a parameter's name or an angle): a positive one
        /// turns to the side the sketch's normal points to.
        angle: String,
        /// The angle is the whole turn, half of it to each side.
        symmetric: bool,
        /// The angle to the other side.
        angle2: Option<String>,
        operation: &'static str,
        /// The names of the bodies it makes, when a later feature names one of them.
        bodies: Vec<String>,
    },
    /// A profile carried along the whole of a path of sketch curves.
    Sweep {
        name: String,
        /// The sketch features of the profile and of the path, by their places among the
        /// features.
        sketches: [usize; 2],
        /// One point inside each region of the profile, sketch coordinates in mm.
        points: Vec<V2>,
        /// The ids the path's curves have in its sketch, in the file's order.
        path: Vec<String>,
        operation: &'static str,
        /// The names of the bodies it makes or acts on, when a later feature names one.
        bodies: Vec<String>,
    },
    /// A Combine: the tools joined to the target or cut from it.
    Combine {
        name: String,
        /// `join`, `cut` or `intersect`.
        operation: &'static str,
        /// The bodies by the names their extrudes give them.
        target: String,
        tools: Vec<String>,
        /// The tools stay as bodies.
        keep: bool,
    },
    Fillet {
        name: String,
        /// One point on each edge, the component's coordinates in mm.
        edges: Vec<[f64; 3]>,
        /// The radius as an expression (a parameter's name or a length).
        radius: String,
        /// The one body its edges are of, by the name its maker gives it, where it is told.
        body: Option<String>,
    },
    /// A chamfer: of one distance on both faces of each edge, of two, or of a distance and
    /// an angle.
    Chamfer {
        name: String,
        /// One point on each edge, the component's coordinates in mm.
        edges: Vec<[f64; 3]>,
        /// The distance as an expression (a parameter's name or a length).
        distance: String,
        /// SolidCraft's key of the second size (`distance2` or `angle`) and the size.
        second: Option<(&'static str, String)>,
        /// The distance is on the face SolidCraft would not take by itself.
        flip: bool,
        /// As a fillet's.
        body: Option<String>,
    },
    /// One hole: a feature of the file with several points is one of these for each.
    Hole {
        name: String,
        /// Where its axis enters, the component's coordinates in mm.
        position: [f64; 3],
        /// Into the material, a unit vector.
        direction: [f64; 3],
        /// The diameter as an expression (a parameter's name or a length).
        diameter: String,
        /// The depth of the full diameter; none: through all.
        depth: Option<String>,
        /// SolidCraft's form: `simple`, `drilled`, `counterbore` or `countersink`.
        form: &'static str,
        /// The form's sizes by SolidCraft's keys (`tip_angle`, `cb_diameter`, `cb_depth`,
        /// `cs_diameter`, `cs_angle`), each an expression.
        sizes: Vec<(&'static str, String)>,
    },
    /// Faces moved along their outward normals: an OffsetFaces, and the cylinder a thread
    /// sets to its size.
    Offset {
        name: String,
        /// A point on each face, the component's coordinates in mm.
        faces: Vec<[f64; 3]>,
        /// An expression, a length; negative: inwards.
        distance: String,
    },
    /// A Shell of one body: walls of one thickness, on one side of its faces.
    Shell {
        name: String,
        /// The body by the name its maker gives it: of a shell that opens no face always, else
        /// where it is told.
        body: Option<String>,
        /// A point on each face it opens, the component's coordinates in mm; empty: a
        /// closed hollow.
        faces: Vec<[f64; 3]>,
        /// An expression, a length.
        thickness: String,
        /// The walls stand outside the body's faces; else inside.
        outside: bool,
        /// The faces that go on smoothly from the picked ones are opened too.
        chain: bool,
    },
    /// Faces taken off one body, the faces around them closing the gap: a DeleteFace.
    Delete {
        name: String,
        /// The body by the name its maker gives it, where it is told.
        body: Option<String>,
        /// A point on each face, the component's coordinates in mm.
        faces: Vec<[f64; 3]>,
    },
    /// Faces of one body turned about the lines they meet a plane in: a Draft.
    Draft {
        name: String,
        /// The body by the name its maker gives it, where it is told.
        body: Option<String>,
        /// A point on each face, the component's coordinates in mm.
        faces: Vec<[f64; 3]>,
        /// An expression, an angle: the faces' outward normals turn by it toward `pull`.
        angle: String,
        /// The plane (origin in mm, x axis, y axis) whose lines in the faces stay.
        neutral: [[f64; 3]; 3],
        /// A unit vector along every face.
        pull: [f64; 3],
    },
    /// A cosmetic thread on one cylindrical face, over the face's whole length: a thread
    /// of the file on several faces is one of these for each.
    Thread {
        name: String,
        /// A point on the face, the component's coordinates in mm.
        face: [f64; 3],
        /// The size as SolidCraft reads it (`M6x1`, `1/4-20 UNC`, `#10-32 UNF`).
        designation: String,
        /// The tolerance class (`6H`, `2A`).
        class: String,
        /// SolidCraft's key of the designation's series (`iso_metric_coarse`, `unc`).
        series: &'static str,
    },
    /// The groove of a modelled thread: the profile of a sketch cut along a right-handed
    /// helix.
    Coil {
        name: String,
        /// The body it makes.
        body: String,
        /// The index of its sketch among the features.
        sketch: usize,
        /// Where the helix's axis starts and its unit direction, the component's
        /// coordinates in mm.
        base: [f64; 3],
        axis: [f64; 3],
        /// mm.
        pitch: f64,
        turns: f64,
    },
    /// One body of a base feature or of a Form, as the feature made it: an import feature
    /// of exactly that solid (docs/fusion/FORMAT.md "Base features", "Form").
    Base {
        name: String,
        /// The base feature's own body object: the model blob lists it. A Form's: the
        /// body object its body record names.
        body: u64,
        /// Of a Form's body: the model blob that keeps it as the Form left it, and its
        /// record there.
        kept: Option<(String, usize)>,
        /// The body as STEP; empty until the caller has read it from the blob
        /// ([`History::base_bodies`], [`History::set_base`]).
        step: String,
        /// The name of the body, when a Move names it; else none.
        named: Option<String>,
    },
    /// A tool of a Combine that no earlier feature of the component made, as the copy the
    /// component's model blob keeps of it: an import feature of exactly that solid, in
    /// front of the Combine (docs/fusion/MAPPING.md "Combine").
    Tool {
        name: String,
        /// The Combine's holder that names it.
        holder: u64,
        /// The blob that keeps the copy, and its record there.
        kept: (String, usize),
        /// The body as STEP, in the coordinates of its own component; empty until the
        /// caller has read it from the blob ([`History::tools`], [`History::set_tool`]).
        step: String,
        /// The body's name here.
        named: String,
    },
    /// A Move of whole bodies by a rigid motion.
    Move {
        name: String,
        /// The bodies by the names their makers give them.
        bodies: Vec<String>,
        /// The motion in the component's coordinates: a turn about `axis` through the
        /// origin by `angle` (radians), then the shift `translate` (mm).
        axis: [f64; 3],
        angle: f64,
        translate: [f64; 3],
    },
    /// A Split of one body into it and new pieces.
    Split {
        name: String,
        /// The body by the name its maker gives it; it keeps the piece SolidCraft leaves the
        /// name ([`Cut`]).
        body: String,
        /// The names of the other pieces, in SolidCraft's order.
        pieces: Vec<String>,
        cut: Cut,
    },
    /// A RemoveBody: one body, by the name its maker gives it, goes.
    Remove { name: String, body: String },
    /// A Mirror about a plane, of whole bodies or of features.
    Mirror {
        name: String,
        /// The features it repeats, by their places among the features; empty: bodies.
        features: Vec<usize>,
        /// The bodies by the names their makers give them.
        bodies: Vec<String>,
        /// The names of the copies, one for each body; empty when each copy joins its
        /// body.
        made: Vec<String>,
        /// The plane in the component's coordinates: a point (mm) and two directions in
        /// it.
        plane: [[f64; 3]; 3],
        /// The origin plane it is, when the file names one.
        origin: Option<&'static str>,
    },
    /// A rectangular pattern of features or of whole bodies: each copy of a body one of its
    /// own.
    Pattern {
        name: String,
        /// The features it repeats, by their places among the features; empty: bodies.
        features: Vec<usize>,
        /// The bodies by the names their makers give them.
        bodies: Vec<String>,
        /// The names of the copies.
        made: Vec<String>,
        first: Along,
        /// The second direction, when it has more than one instance.
        second: Option<Along>,
        /// The instances left out: the steps along each direction from the original.
        skip: Vec<[u32; 2]>,
    },
    /// A circular pattern over a full turn, of features or of whole bodies.
    Circular {
        name: String,
        /// The features it repeats, by their places among the features; empty: bodies.
        features: Vec<usize>,
        /// The bodies by the names their makers give them.
        bodies: Vec<String>,
        /// The names of the copies of bodies.
        made: Vec<String>,
        /// The axis: a point of it in mm and its direction, a unit vector, in the
        /// component's coordinates.
        origin: [f64; 3],
        direction: [f64; 3],
        /// How many, the original counted, and the angle they are spread over: expressions.
        count: String,
        angle: String,
        /// The instances left out, counted from 1, the original.
        skip: Vec<u32>,
    },
}

impl Feature {
    /// Every name of a body it holds: those it gives and those it acts on.
    fn body_names(&mut self) -> Vec<&mut String> {
        match self {
            Feature::Extrude { bodies, .. } | Feature::Revolve { bodies, .. } | Feature::Sweep { bodies, .. } | Feature::Primitive { bodies, .. } | Feature::Move { bodies, .. } => bodies.iter_mut().collect(),
            Feature::Combine { target, tools, .. } => std::iter::once(target).chain(tools).collect(),
            Feature::Fillet { body, .. } | Feature::Chamfer { body, .. } | Feature::Shell { body, .. } | Feature::Delete { body, .. } | Feature::Draft { body, .. } | Feature::Base { named: body, .. } => body.iter_mut().collect(),
            Feature::Mirror { bodies, made, .. } | Feature::Pattern { bodies, made, .. } | Feature::Circular { bodies, made, .. } => bodies.iter_mut().chain(made).collect(),
            Feature::Remove { body, .. } | Feature::Coil { body, .. } | Feature::Tool { named: body, .. } => vec![body],
            Feature::Split { body, pieces, .. } => std::iter::once(body).chain(pieces).collect(),
            Feature::Sketch { .. } | Feature::Hole { .. } | Feature::Offset { .. } | Feature::Thread { .. } => Vec::new(),
        }
    }
}

/// What a [`Feature::Split`] cuts by.
#[derive(Debug, Clone, PartialEq)]
pub enum Cut {
    /// Planes in the component's coordinates, each a point (mm) and two directions in it. The
    /// body keeps the side every normal (x direction × y direction) points to.
    Planes(Vec<[[f64; 3]; 3]>),
    /// Curves of a sketch that join end to end, square to its plane: the sketch by its place
    /// among the features and the curves by their ids. The body keeps the side to the right
    /// of the first one's direction.
    Curves { sketch: usize, curves: Vec<String> },
}

/// One direction of a rectangular pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct Along {
    /// The direction in the component's coordinates, of length 1.
    pub direction: [f64; 3],
    /// How many, the body itself counted: an expression.
    pub count: String,
    /// The step between neighbours, or with `extent` the way from the first to the last
    /// (greater than zero): an expression.
    pub distance: String,
    pub extent: bool,
    /// Whether the instances stand on both sides of the body.
    pub symmetric: bool,
}

/// The history of a design, ready to write.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    /// SolidCraft parameters: `{"name", "expr", "unit"}`.
    pub params: Vec<Value>,
    pub features: Vec<Feature>,
    /// Each parameter's value in the file, as SolidCraft says a value (mm, radians, or the
    /// plain number): the check compares them.
    pub values: Vec<(String, f64)>,
    /// What the history does not carry over (it gives the same solids all the same).
    pub losses: Vec<Loss>,
    /// The user parameters among `params`, by the names the file gives them.
    pub users: Vec<String>,
    /// The timeline entries of the component that make no geometry and are left out, by
    /// kind: (the kind's name, how many).
    pub neutral: Vec<(&'static str, usize)>,
}

impl History {
    pub fn sketches(&self) -> usize {
        let is = |f: &&Feature| matches!(f, Feature::Sketch { .. });
        self.features.iter().filter(is).count()
    }

    /// The bodies of base features the history imports, by their body objects.
    pub fn base_bodies(&self) -> Vec<u64> {
        let body = |f: &Feature| match f {
            Feature::Base { body, .. } => Some(*body),
            _ => None,
        };
        self.features.iter().filter_map(body).collect()
    }

    /// The bodies of Forms among [`History::base_bodies`]: each with the model blob that
    /// keeps it and its record there.
    pub fn kept_bodies(&self) -> Vec<(u64, String, usize)> {
        let body = |f: &Feature| match f {
            Feature::Base { body, kept: Some((blob, record)), .. } => Some((*body, blob.clone(), *record)),
            _ => None,
        };
        self.features.iter().filter_map(body).collect()
    }

    /// The copies its Combines take as tools, by their holders: each with the model blob
    /// that keeps it and its record there.
    pub fn tools(&self) -> Vec<(u64, String, usize)> {
        let tool = |f: &Feature| match f {
            Feature::Tool { holder, kept: (blob, record), .. } => Some((*holder, blob.clone(), *record)),
            _ => None,
        };
        self.features.iter().filter_map(tool).collect()
    }

    /// Gives the tool of the holder `holder` its solid as STEP.
    pub fn set_tool(&mut self, holder: u64, text: String) {
        for f in &mut self.features {
            match f {
                Feature::Tool { holder: h, step, .. } if *h == holder => return *step = text,
                _ => {}
            }
        }
    }

    /// Gives the base feature's or the Form's body `body` its solid as STEP; `None`: the
    /// body is no solid, and its import feature is left out (a loss,
    /// `base-feature-no-solid`, of a Form `form-no-solid`).
    pub fn set_base(&mut self, body: u64, step: Option<String>) {
        let Some(at) = self.features.iter().position(|f| matches!(f, Feature::Base { body: b, .. } if *b == body)) else { return };
        let form = matches!(&self.features[at], Feature::Base { kept: Some(_), .. });
        match step {
            Some(text) => {
                if let Feature::Base { step, .. } = &mut self.features[at] {
                    *step = text;
                }
            }
            None => {
                self.features.remove(at);
                // the features behind it name their sketches, and patterns their features,
                // by place
                for f in &mut self.features {
                    let places = match f {
                        Feature::Extrude { sketch, .. } | Feature::Revolve { sketch, .. } | Feature::Coil { sketch, .. } => std::slice::from_mut(sketch),
                        Feature::Sweep { sketches, .. } => sketches.as_mut_slice(),
                        Feature::Split { cut: Cut::Curves { sketch, .. }, .. } => std::slice::from_mut(sketch),
                        Feature::Circular { features, .. } | Feature::Pattern { features, .. } | Feature::Mirror { features, .. } => features.as_mut_slice(),
                        _ => continue,
                    };
                    for place in places.iter_mut().filter(|p| **p > at) {
                        *place -= 1;
                    }
                }
                let (code, message) = match form {
                    true => ("form-no-solid", "bodies of Forms that are no solid bodies (surfaces) are left out"),
                    false => ("base-feature-no-solid", "bodies of base features that are no solid bodies (surfaces, wires, empty bodies) are left out"),
                };
                match self.losses.iter_mut().find(|l| l.code == code) {
                    Some(l) => l.count += 1,
                    None => self.losses.push(Loss { code, count: 1, message: message.into() }),
                }
                // the Forms whose bodies stand in the history are one fewer
                if form {
                    if let Some(l) = self.losses.iter_mut().find(|l| l.code == "forms") {
                        l.count -= 1;
                    }
                    self.losses.retain(|l| l.code != "forms" || l.count > 0);
                }
            }
        }
    }

    /// Gives each parameter whose name is in `taken` (another component's) a name of its
    /// own, `NAME_2`, in every expression and feature that names it (a loss,
    /// `parameter-renamed`), and adds this history's names to `taken`: a design's
    /// parameters are one list for all its components.
    pub fn distinct(&mut self, taken: &mut BTreeSet<String>) {
        let own: BTreeSet<String> = self.params.iter().filter_map(|p| p["name"].as_str().map(str::to_string)).collect();
        let mut new: HashMap<String, String> = HashMap::new();
        for name in &own {
            let mut given = name.clone();
            let mut n = 1;
            while taken.contains(&given) || (given != *name && own.contains(&given)) {
                n += 1;
                given = format!("{name}_{n}");
            }
            taken.insert(given.clone());
            if given != *name {
                new.insert(name.clone(), given);
            }
        }
        if new.is_empty() {
            return;
        }
        let swapped = |text: &str| {
            let chars: Vec<char> = text.chars().collect();
            let (mut out, mut k) = (String::with_capacity(text.len() + 8), 0);
            while k < chars.len() {
                let start = k;
                if chars[k].is_ascii_digit() || chars[k] == '.' {
                    // a number with its exponent is no name
                    while k < chars.len() && (chars[k].is_ascii_digit() || chars[k] == '.') {
                        k += 1;
                    }
                    let exponent = k + 1 < chars.len()
                        && (chars[k] == 'e' || chars[k] == 'E')
                        && (chars[k + 1].is_ascii_digit() || (matches!(chars[k + 1], '+' | '-') && chars.get(k + 2).is_some_and(char::is_ascii_digit)));
                    if exponent {
                        k += 2;
                        while k < chars.len() && chars[k].is_ascii_digit() {
                            k += 1;
                        }
                    }
                    out.extend(&chars[start..k]);
                } else if chars[k].is_ascii_alphabetic() || chars[k] == '_' {
                    while k < chars.len() && (chars[k].is_ascii_alphanumeric() || chars[k] == '_') {
                        k += 1;
                    }
                    let word: String = chars[start..k].iter().collect();
                    out.push_str(new.get(&word).unwrap_or(&word));
                } else {
                    out.push(chars[k]);
                    k += 1;
                }
            }
            out
        };
        for p in &mut self.params {
            for key in ["name", "expr"] {
                if let Some(text) = p[key].as_str().map(swapped) {
                    p[key] = json!(text);
                }
            }
        }
        for (name, _) in &mut self.values {
            if let Some(given) = new.get(name) {
                *name = given.clone();
            }
        }
        for f in &mut self.features {
            match f {
                Feature::Extrude { distance, offset, more, .. } => {
                    *distance = swapped(distance);
                    for expression in more.expressions() {
                        *expression = swapped(expression);
                    }
                    if let Some(offset) = offset {
                        *offset = swapped(offset);
                    }
                }
                Feature::Revolve { angle, angle2, .. } => {
                    *angle = swapped(angle);
                    if let Some(angle2) = angle2 {
                        *angle2 = swapped(angle2);
                    }
                }
                Feature::Primitive { at, sizes, .. } => {
                    for c in at {
                        if let Some(text) = c.as_str().map(swapped) {
                            *c = json!(text);
                        }
                    }
                    for (_, size) in sizes {
                        *size = swapped(size);
                    }
                }
                // the sizes of a box's outline name their parameters
                Feature::Sketch { sketch, .. } => {
                    for k in sketch["constraints"].as_array_mut().into_iter().flatten() {
                        if let Some(text) = k.get("param").and_then(Value::as_str).map(swapped) {
                            k["param"] = json!(text);
                        }
                    }
                }
                Feature::Fillet { radius, .. } => *radius = swapped(radius),
                Feature::Chamfer { distance, second, .. } => {
                    *distance = swapped(distance);
                    if let Some((_, size)) = second {
                        *size = swapped(size);
                    }
                }
                Feature::Hole { diameter, depth, sizes, .. } => {
                    *diameter = swapped(diameter);
                    if let Some(depth) = depth {
                        *depth = swapped(depth);
                    }
                    for (_, size) in sizes {
                        *size = swapped(size);
                    }
                }
                Feature::Pattern { first, second, .. } => {
                    for along in std::iter::once(first).chain(second) {
                        along.count = swapped(&along.count);
                        along.distance = swapped(&along.distance);
                    }
                }
                Feature::Circular { count, angle, .. } => {
                    *count = swapped(count);
                    *angle = swapped(angle);
                }
                Feature::Offset { distance, .. } => *distance = swapped(distance),
                Feature::Shell { thickness, .. } => *thickness = swapped(thickness),
                Feature::Draft { angle, .. } => *angle = swapped(angle),
                Feature::Sweep { .. } | Feature::Combine { .. } | Feature::Base { .. } | Feature::Tool { .. } | Feature::Move { .. } | Feature::Split { .. } | Feature::Mirror { .. } | Feature::Thread { .. } | Feature::Coil { .. } | Feature::Remove { .. } | Feature::Delete { .. } => {}
            }
        }
        let mut first: Vec<(&String, &String)> = new.iter().collect();
        first.sort();
        self.losses.push(Loss {
            code: "parameter-renamed",
            count: new.len(),
            message: format!("parameters with a name another component's parameter has get a number behind it (the first: {} is {})", first[0].0, first[0].1),
        });
    }

    /// Gives each body whose name is in `taken` (another component's: the designs of one
    /// file number their bodies each for itself) a name of its own, `NAME_2`, in every
    /// feature that names it, and adds this history's names to `taken`: SolidCraft finds a
    /// body by its name among those of every component.
    pub fn distinct_bodies(&mut self, taken: &mut BTreeSet<String>) {
        // the second piece of a cut body is `NAME (1)`, after the body
        let stem = |name: &str| name.split(" (").next().unwrap_or_default().to_string();
        let own: BTreeSet<String> = self.features.iter_mut().flat_map(Feature::body_names).map(|n| stem(n)).filter(|n| !n.is_empty()).collect();
        let mut new: HashMap<String, String> = HashMap::new();
        for name in own {
            let mut given = name.clone();
            let mut n = 1;
            while !taken.insert(given.clone()) {
                n += 1;
                given = format!("{name}_{n}");
            }
            new.insert(name, given);
        }
        for name in self.features.iter_mut().flat_map(Feature::body_names) {
            let old = stem(name);
            if let Some(given) = new.get(&old) {
                *name = format!("{given}{}", &name[old.len()..]);
            }
        }
    }

    /// Of the one history of a file: its fillets and chamfers name no body, nor does the
    /// feature that makes it, when it makes one body only and nothing else names it. No
    /// other body can take their edges, and the body keeps the name SolidCraft gives it.
    pub fn alone(&mut self) {
        let mut makers = 0;
        for f in &mut self.features {
            match f {
                Feature::Extrude { operation, .. } | Feature::Revolve { operation, .. } | Feature::Sweep { operation, .. } | Feature::Primitive { operation, .. } if *operation == "new_body" => makers += 1,
                Feature::Base { .. } => makers += 1,
                Feature::Fillet { .. } | Feature::Chamfer { .. } => {}
                f => {
                    if !f.body_names().is_empty() {
                        return;
                    }
                }
            }
        }
        if makers != 1 {
            return;
        }
        for f in &mut self.features {
            match f {
                Feature::Extrude { bodies, .. } | Feature::Revolve { bodies, .. } | Feature::Sweep { bodies, .. } | Feature::Primitive { bodies, .. } if bodies.len() < 2 => bodies.clear(),
                Feature::Extrude { .. } | Feature::Revolve { .. } | Feature::Sweep { .. } | Feature::Primitive { .. } => return,
                Feature::Fillet { body, .. } | Feature::Chamfer { body, .. } | Feature::Base { named: body, .. } => *body = None,
                _ => {}
            }
        }
    }

    /// The features as the design document holds them, with the ids `first`, `first` + 1,
    /// ... and in the component `component`.
    pub fn written(&self, first: u64, component: u64) -> Vec<Value> {
        let mut out = Vec::with_capacity(self.features.len());
        for (k, feature) in self.features.iter().enumerate() {
            let id = first + k as u64;
            out.push(match feature {
                Feature::Sketch { name, plane, sketch } => json!({
                    "type": "sketch", "id": id, "name": name,
                    "plane": match plane {
                        None => json!({ "type": "origin", "name": "XY" }),
                        Some([o, x, y]) => json!({ "type": "custom", "plane": { "origin": o, "x_dir": x, "y_dir": y } }),
                    },
                    "sketch": sketch, "component": component,
                }),
                Feature::Extrude { name, sketch, points, distance, positive, operation, symmetric, all, offset, from, bodies, face, more } => {
                    let direction = match (symmetric, positive) {
                        (Some(_), _) => "symmetric",
                        (None, true) => "positive",
                        (None, false) => "negative",
                    };
                    let convention = if *symmetric == Some(true) { "legacy_per_side" } else { "total_distance" };
                    let mut extent = json!({ "distance": distance, "convention": convention, "direction": direction });
                    if *all {
                        // as SolidCraft saves an extrude through all
                        extent["distance"] = json!("0");
                        extent["through_all"] = json!(true);
                    }
                    if let Some(offset) = offset {
                        extent["start_offset"] = json!(offset);
                    }
                    if let Some(from) = from {
                        extent["from"] = json!(from);
                    }
                    more.write(&mut extent);
                    let mut feature = json!({
                        "type": "extrude", "id": id, "name": name, "sketch": first + *sketch as u64,
                        "profiles": if *face { json!({ "type": "linked_faces", "links": face_links(self.features.get(*sketch)) }) } else { json!({ "type": "points", "points": points }) },
                        "extent": extent, "operation": operation, "component": component,
                    });
                    if let Some(thin) = &more.thin {
                        // as SolidCraft saves it
                        feature["profiles"] = json!({ "type": "all" });
                        feature["thin"] = json!({ "curves": thin.curves, "thickness": thin.thickness, "whole_curves": true });
                        if let Some(side) = thin.side {
                            feature["thin"]["side"] = json!(side);
                        }
                    }
                    // SolidCraft names its bodies itself unless a Combine has to find them
                    if !bodies.is_empty() {
                        feature[if *operation == "new_body" { "body_names" } else { "participants" }] = json!(bodies);
                    }
                    feature
                }
                // the axis as a line in the component's coordinates, the angle counted the
                // way SolidCraft's sketch turns
                Feature::Revolve { name, sketch, points, origin, direction, angle, symmetric, angle2, operation, bodies } => {
                    let mut feature = json!({
                        "type": "revolve", "id": id, "name": name, "sketch": first + *sketch as u64,
                        "profiles": { "type": "points", "points": points },
                        "axis": { "type": "line", "origin": origin, "dir": direction },
                        "angle": angle, "convention": "sketch_normal", "operation": operation, "component": component,
                    });
                    if *symmetric {
                        feature["symmetric"] = json!(true);
                    }
                    if let Some(angle2) = angle2 {
                        feature["angle2"] = json!(angle2);
                    }
                    if !bodies.is_empty() {
                        feature["body_names"] = json!(bodies);
                    }
                    feature
                }
                // the whole path, the profile square to it: SolidCraft's defaults
                Feature::Sweep { name, sketches, points, path, operation, bodies } => {
                    let mut feature = json!({
                        "type": "sweep", "id": id, "name": name, "sketch": first + sketches[0] as u64,
                        "profiles": { "type": "points", "points": points },
                        "path_sketch": first + sketches[1] as u64, "path": path,
                        "operation": operation, "component": component,
                    });
                    if !bodies.is_empty() {
                        feature[if *operation == "new_body" { "body_names" } else { "participants" }] = json!(bodies);
                    }
                    feature
                }
                Feature::Primitive { name, at, axis, sizes, operation, bodies } => {
                    let mut feature = match axis {
                        Some(axis) => json!({ "type": "cylinder", "base": at, "axis": axis }),
                        None => json!({ "type": "box", "corner": at }),
                    };
                    for (key, value) in [("id", json!(id)), ("name", json!(name)), ("operation", json!(operation)), ("component", json!(component))] {
                        feature[key] = value;
                    }
                    for (key, size) in sizes {
                        feature[*key] = json!(size);
                    }
                    if !bodies.is_empty() {
                        feature["body_names"] = json!(bodies);
                    }
                    feature
                }
                Feature::Combine { name, operation, target, tools, keep } => json!({
                    "type": "combine", "id": id, "name": name, "operation": operation, "target": target,
                    "tools": tools, "keep_tools": keep, "component": component,
                }),
                // the id makes the file's name the only one of the design
                Feature::Base { name, step, named, .. } => {
                    let file = format!("{} {id}.step", autodesk_core::design::file_stem(name));
                    let mut feature = autodesk_core::design::import_feature(id, name, &file, step.clone(), component);
                    if let Some(named) = named {
                        feature["body_names"] = json!([named]);
                    }
                    feature
                }
                Feature::Tool { name, step, named, .. } => {
                    let file = format!("{} {id}.step", autodesk_core::design::file_stem(name));
                    let mut feature = autodesk_core::design::import_feature(id, name, &file, step.clone(), component);
                    feature["body_names"] = json!([named]);
                    feature
                }
                // as SolidCraft saves a move: lengths and the angle as text with their units
                Feature::Move { name, bodies, axis, angle, translate } => json!({
                    "type": "move", "id": id, "name": name, "bodies": bodies,
                    "origin": ["0 mm", "0 mm", "0 mm"], "rotate_axis": axis, "angle": format!("{angle} rad"),
                    "translate": translate.map(|t| format!("{t} mm")), "component": component,
                }),
                // as SolidCraft saves a split: the plane, or an origin plane that is not
                // looked at beside several planes or a sketch's curves
                Feature::Split { name, body, pieces, cut } => {
                    let custom = |p: &[[f64; 3]; 3]| json!({ "type": "custom", "plane": { "origin": p[0], "x_dir": p[1], "y_dir": p[2] } });
                    let mut feature = json!({
                        "type": "split", "id": id, "name": name, "body": body, "body_names": pieces,
                        "plane": { "type": "origin", "name": "XY" }, "component": component,
                    });
                    match cut {
                        Cut::Planes(planes) => match &planes[..] {
                            [plane] => feature["plane"] = custom(plane),
                            _ => feature["plane_trim"] = json!({ "planes": planes.iter().map(custom).collect::<Vec<_>>() }),
                        },
                        Cut::Curves { sketch, curves } => {
                            feature["sketch"] = json!(first + *sketch as u64);
                            feature["line"] = json!(curves[0]);
                            feature["whole_curves"] = json!(true);
                            if curves.len() > 1 {
                                feature["curves"] = json!(curves[1..]);
                            }
                        }
                    }
                    feature
                }
                Feature::Remove { name, body } => json!({ "type": "remove", "id": id, "name": name, "bodies": [body], "component": component }),
                // as SolidCraft saves a mirror of bodies: the copies named, or joined
                Feature::Mirror { name, features, bodies, made, plane, origin } => {
                    let plane = match origin {
                        Some(name) => json!({ "type": "origin", "name": name }),
                        None => json!({ "type": "custom", "plane": { "origin": plane[0], "x_dir": plane[1], "y_dir": plane[2] } }),
                    };
                    let features: Vec<u64> = features.iter().map(|k| first + *k as u64).collect();
                    let mut feature = json!({
                        "type": "mirror", "id": id, "name": name, "features": features, "bodies": bodies, "plane": plane, "component": component,
                    });
                    if !features.is_empty() {
                        // the steps are replayed: a cut cuts, a join joins, a new body is one
                    } else if made.is_empty() {
                        feature["combine"] = json!(true);
                    } else {
                        feature["body_names"] = json!(made);
                    }
                    feature
                }
                // as SolidCraft saves a pattern of bodies: the copies named, body by body
                Feature::Pattern { name, features, bodies, made, first: one, second, skip } => {
                    let features: Vec<u64> = features.iter().map(|k| first + *k as u64).collect();
                    let mut pattern = json!({ "type": "rectangular" });
                    for (k, along) in std::iter::once(one).chain(second).enumerate() {
                        let key = |what: &str| format!("{what}{}", k + 1);
                        pattern[key("dir")] = json!(along.direction);
                        pattern[key("count")] = json!(along.count);
                        if along.extent {
                            pattern[key("distance")] = json!("count_extent");
                            pattern[key("extent")] = json!(along.distance);
                            // the document needs the spacing all the same
                            pattern[key("spacing")] = json!(format!("({}) / (({}) - 1)", along.distance, along.count));
                        } else {
                            pattern[key("spacing")] = json!(along.distance);
                        }
                        if along.symmetric {
                            pattern[if k == 0 { "alignment" } else { "alignment2" }] = json!("center");
                        }
                    }
                    if !skip.is_empty() {
                        pattern["skip"] = json!(skip.iter().map(|[i, j]| [[0, *i, *j]]).collect::<Vec<_>>());
                    }
                    let mut feature = json!({
                        "type": "pattern", "id": id, "name": name, "features": features, "bodies": bodies,
                        "pattern": pattern, "component": component,
                    });
                    if !made.is_empty() {
                        feature["body_names"] = json!(made);
                    }
                    feature
                }
                // as SolidCraft saves a circular pattern; a left-out instance is the
                // placement so many steps behind the original
                Feature::Circular { name, features, bodies, made, origin, direction, count, angle, skip } => {
                    let features: Vec<u64> = features.iter().map(|k| first + *k as u64).collect();
                    let mut pattern = json!({ "type": "circular", "origin": origin, "axis": direction, "count": count, "angle": angle });
                    if !skip.is_empty() {
                        pattern["skip"] = json!(skip.iter().map(|key| [[0, key - 1, 0]]).collect::<Vec<_>>());
                    }
                    let mut feature = json!({
                        "type": "pattern", "id": id, "name": name, "features": features, "bodies": bodies,
                        "pattern": pattern, "component": component,
                    });
                    if !made.is_empty() {
                        // by body and instance, a left-out one's name empty
                        feature["body_names"] = json!(made);
                    }
                    feature
                }
                // the edges that go on smoothly from the named ones are rounded too (the default)
                Feature::Fillet { name, edges, radius, body } => {
                    let mut feature = json!({
                        "type": "fillet", "id": id, "name": name, "edges": edges, "radius": radius, "component": component,
                    });
                    if let Some(body) = body {
                        feature["body"] = json!(body);
                    }
                    feature
                }
                Feature::Chamfer { name, edges, distance, second, flip, body } => {
                    let mut feature = json!({
                        "type": "chamfer", "id": id, "name": name, "edges": edges, "distance": distance, "component": component,
                    });
                    if let Some((key, size)) = second {
                        feature[*key] = json!(size);
                    }
                    if *flip {
                        feature["flip"] = json!(true);
                    }
                    if let Some(body) = body {
                        feature["body"] = json!(body);
                    }
                    feature
                }
                Feature::Hole { name, position, direction, diameter, depth, form, sizes } => {
                    let mut hole = json!({ "type": form });
                    for (key, size) in sizes {
                        hole[*key] = json!(size);
                    }
                    let mut feature = json!({
                        "type": "hole", "id": id, "name": name, "position": position, "direction": direction,
                        "diameter": diameter, "hole": hole, "component": component,
                    });
                    // without a depth SolidCraft drills through all
                    if let Some(depth) = depth {
                        feature["depth"] = json!(depth);
                    }
                    // Fusion counts them from the point, also where it lies above the face;
                    // SolidCraft from the face, if it is not told
                    if depth.is_some() || *form == "counterbore" {
                        feature["measure_from"] = json!("position");
                    }
                    feature
                }
                Feature::Offset { name, faces, distance } => json!({
                    "type": "offset_face", "id": id, "name": name, "faces": faces, "distance": distance, "component": component,
                }),
                Feature::Shell { name, body, faces, thickness, outside, chain } => {
                    let mut feature = json!({ "type": "shell", "id": id, "name": name, "faces": faces, "thickness": thickness, "component": component });
                    if let Some(body) = body {
                        feature["body"] = json!(body);
                    }
                    if *outside {
                        feature["direction"] = json!("outside");
                    }
                    if *chain {
                        feature["tangent_chain"] = json!(true);
                    }
                    feature
                }
                // `grow` as SolidCraft's command has it: what lost its place goes too
                Feature::Delete { name, body, faces } => {
                    let mut feature = json!({ "type": "delete_face", "id": id, "name": name, "faces": faces, "grow": true, "component": component });
                    if let Some(body) = body {
                        feature["body"] = json!(body);
                    }
                    feature
                }
                // the pull is written: the plane's normal is not along a face that leans
                Feature::Draft { name, body, faces, angle, neutral, pull } => {
                    let mut feature = json!({
                        "type": "draft", "id": id, "name": name, "faces": faces, "angle": angle,
                        "neutral": { "type": "custom", "plane": { "origin": neutral[0], "x_dir": neutral[1], "y_dir": neutral[2] } }, "pull": pull, "component": component,
                    });
                    if let Some(body) = body {
                        feature["body"] = json!(body);
                    }
                    feature
                }
                // as SolidCraft saves a cosmetic thread: without an extent it runs over the
                // whole face
                Feature::Thread { name, face, designation, class, series } => json!({
                    "type": "thread", "id": id, "name": name, "face": face, "designation": designation, "series": series, "class": class,
                    "continuous_flanks": true, "cone_tip": true, "component": component,
                }),
                Feature::Coil { name, body, sketch, base, axis, pitch, turns } => json!({
                    "type": "coil", "id": id, "name": name, "sketch": first + *sketch as u64, "base": base, "axis": axis,
                    "pitch": pitch.to_string(), "turns": turns.to_string(), "section": "circular", "operation": "new_body", "body_names": [body], "component": component,
                }),
            });
        }
        out
    }
}

/// The objects of a design's streams.
struct Design<'a> {
    version: u32,
    objects: HashMap<u64, &'a [u8]>,
    /// The first group of each object's class GUID and the class version.
    class: HashMap<u64, (&'a str, u32)>,
    /// The first group of the GUID of each class's base class.
    base: HashMap<&'a str, &'a str>,
    /// The objects a reference can name: all but the root 0. No reference to it is known, and a
    /// flag, a count or the end of an id reads as one (`01` and eight zeros).
    ids: BTreeSet<u64>,
}

impl<'a> Design<'a> {
    fn new(meta: &'a Meta, bulk: &'a [u8]) -> Result<Self, String> {
        let objects = structure::objects(meta, bulk)?;
        let mut class = HashMap::with_capacity(objects.len());
        let mut base = HashMap::with_capacity(meta.classes.len());
        for c in &meta.classes {
            let group = c.guid.split('-').next().unwrap_or_default();
            base.insert(group, c.base.split('-').next().unwrap_or_default());
            for id in &c.objects {
                class.insert(*id, (group, c.version));
            }
        }
        let ids = objects.keys().copied().filter(|id| *id != 0).collect();
        Ok(Design {
            version: meta.version,
            objects,
            class,
            base,
            ids,
        })
    }

    fn group(&self, id: u64) -> &'a str {
        self.class.get(&id).map_or("", |c| c.0)
    }

    /// Whether the class table names anything of a history: the feature list, the timeline
    /// or a feature class.
    fn stores_history(&self) -> bool {
        self.base.keys().any(|group| [FEATURES, TIMELINE].contains(group) || self.derives(*group))
    }

    /// Whether the object `id` is of a class that derives from the feature's.
    fn is_feature(&self, id: u64) -> bool {
        self.derives(self.group(id))
    }

    /// Whether the class `group` is the feature's or derives from it.
    fn derives(&self, mut group: &'a str) -> bool {
        for _ in 0..16 {
            match self.base.get(group) {
                _ if group == FEATURE => return true,
                Some(base) => group = base,
                None => return false,
            }
        }
        false
    }

    fn class_version(&self, id: u64) -> u32 {
        self.class.get(&id).map_or(0, |c| c.1)
    }

    fn bytes(&self, id: u64) -> &'a [u8] {
        self.objects.get(&id).copied().unwrap_or_default()
    }

    /// The objects of exactly the class `group`, by id.
    fn of(&self, group: &str) -> Vec<u64> {
        let mut out: Vec<u64> = self.class.iter().filter(|(_, c)| c.0 == group).map(|(id, _)| *id).collect();
        out.retain(|id| self.objects.contains_key(id));
        out.sort_unstable();
        out
    }

    /// The objects `id` holds a reference to, each once, in order.
    fn refs(&self, id: u64) -> Vec<u64> {
        let mut seen = BTreeSet::new();
        let found = structure::references_at(self.bytes(id), &self.ids, self.version);
        found.into_iter().map(|(to, _)| to).filter(|to| seen.insert(*to)).collect()
    }

    fn refs_of(&self, id: u64, group: &str) -> Vec<u64> {
        self.refs(id).into_iter().filter(|r| self.group(*r) == group).collect()
    }

    fn reference(&self, c: &mut Cursor) -> Option<Ref> {
        structure::reference(c, self.version)
    }

    fn owner(&self, id: u64) -> Option<u64> {
        structure::last_reference(self.bytes(id), self.version)?.id()
    }
}

fn find(d: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let d = d.get(from..)?;
    d.windows(what.len()).position(|w| w == what).map(|p| p + from)
}

fn rfind(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).rposition(|w| w == what)
}

fn f64s<const N: usize>(c: &mut Cursor) -> Option<[f64; N]> {
    let mut out = [0.0; N];
    for v in &mut out {
        *v = c.f64()?;
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The features in order: the one list that holds any; none when every list is empty (the
/// features are then those the timeline alone holds, [`unlisted`]). A design whose class
/// table names nothing of a history is [`NO_HISTORY`].
fn feature_list(design: &Design) -> Result<Vec<u64>, Refusal> {
    if !design.stores_history() {
        return Err(refusal(NO_HISTORY, "", "the Fusion design stores no feature history: its bodies are the exact solids".into()));
    }
    let lists = design.of(FEATURES);
    for &id in &lists {
        let d = design.bytes(id);
        let read = || -> Option<Vec<u64>> {
            let (_, p) = structure::header(d, id)?;
            let mut c = Cursor { d, p };
            c.take(2)?;
            design.reference(&mut c)?;
            // an entry is a reference of 11 bytes or a null of one, which is no feature
            let n = c.count(1)?;
            let entries: Option<Vec<Ref>> = (0..n).map(|_| design.reference(&mut c)).collect();
            Some(entries?.into_iter().filter_map(Ref::id).collect())
        };
        match read() {
            None => return Err(refusal("feature-list", "", format!("the feature list (object {id}) is not read"))),
            Some(list) if list.is_empty() => {}
            Some(list) => return Ok(list),
        }
    }
    match lists.is_empty() {
        true => Err(refusal("no-features", "", "the design has no feature list".into())),
        false => Ok(Vec::new()),
    }
}

/// (the kind's name, its number, the user's name) of the feature `d`: the last text of
/// letters that a number and a text follow.
fn feature_name(d: &[u8]) -> Option<(String, u64, String)> {
    let mut best = None;
    for p in 19..d.len().saturating_sub(16) {
        let mut c = Cursor { d, p };
        let n = u32::from_le_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize;
        if !(3..=40).contains(&n) {
            continue;
        }
        let Some(text) = c.s16() else { continue };
        // a pattern's kind is `R-Pattern`
        if !text.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-') {
            continue;
        }
        let (Some(number), Some(user)) = (c.u64(), c.s16()) else {
            continue;
        };
        if number < 100000 {
            best = Some((text, number, user));
        }
    }
    best
}

/// The name a feature gets: the user's, else the kind's name with its number.
fn named(d: &[u8], kind: &str, place: usize) -> String {
    match feature_name(d) {
        Some((_, _, user)) if !user.trim().is_empty() => user,
        Some((kind, number, _)) => format!("{kind}{number}"),
        None => format!("{kind}{}", place + 1),
    }
}

/// A parameter as its object says it.
#[derive(Debug, Clone, PartialEq)]
struct Parameter {
    name: String,
    expression: String,
    /// cm, or radians.
    value: f64,
    unit: String,
    role: String,
    /// The parameter item it belongs to; none: a user parameter.
    item: Option<u64>,
}

/// (bytes in front of the comment, bytes behind the expression, one more text) by the
/// class version.
fn parameter_layout(version: u32) -> Option<(usize, usize, bool)> {
    Some(match version {
        5 => (3, 5, false),
        6 => (7, 5, false),
        7 => (8, 9, true),
        8 => (8, 10, true),
        9 => (12, 10, true),
        10 => (12, 11, true),
        _ => return None,
    })
}

fn parameter(design: &Design, id: u64) -> Option<Parameter> {
    let d = design.bytes(id);
    let (lead, mid, extra) = parameter_layout(design.class_version(id))?;
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    c.take(lead)?;
    c.s16()?;
    c.u32()?;
    let item = design.reference(&mut c)?.id();
    let expression = c.s16()?;
    c.take(mid)?;
    let role = c.s16()?;
    if extra {
        c.s16()?;
    }
    let unit = c.s16()?;
    let name = c.s16()?;
    let value = c.f64()?;
    c.take(1)?;
    design.reference(&mut c)?;
    (c.p == d.len() && !name.is_empty() && value.is_finite()).then_some(Parameter {
        name,
        expression,
        value,
        unit,
        role,
        item,
    })
}

/// A sketch curve in mm, run as the file runs it.
#[derive(Debug, Clone, PartialEq)]
struct Curve {
    object: u64,
    primary: Option<u64>,
    secondary: Option<u64>,
    piece: Piece,
    /// A whole ellipse: its centre, the end of its longer half-axis, its shorter one.
    ellipse: Option<(V2, V2, f64)>,
    /// A piece of an ellipse, written as a spline.
    elliptic: bool,
    /// How far above the sketch's plane it runs, mm: 0 in it.
    height: f64,
}

/// Why a curve is not among those of its sketch.
#[derive(Debug, Clone, PartialEq)]
enum Unread {
    /// It is read, and runs in no plane parallel to the sketch's.
    Tilted,
    Because(String),
}

impl From<String> for Unread {
    fn from(why: String) -> Unread {
        Unread::Because(why)
    }
}

fn attribute(d: &[u8], name: &[u8]) -> Option<u64> {
    let p = find(d, name, 0)?;
    let p = find(d, ATTRIBUTE, p)? + ATTRIBUTE.len();
    Some(u64::from_le_bytes(d.get(p..p + 8)?.try_into().ok()?))
}

/// Where an entity's fields start: behind its last attribute.
fn fields(d: &[u8]) -> Option<usize> {
    Some(rfind(d, ATTRIBUTE)? + ATTRIBUTE.len() + 8)
}

/// How far a length may be from zero and count as zero, in cm.
const FLAT: f64 = 1e-9;

/// The height, cm, at which points of these heights run parallel to the sketch's plane;
/// none: they do not. Within [`FLAT`] of the plane it is 0.
fn level_of(mut z: impl Iterator<Item = f64>) -> Option<f64> {
    let first = z.next()?;
    let (low, high) = z.fold((first, first), |(a, b), v| (a.min(v), b.max(v)));
    if low.abs() <= FLAT && high.abs() <= FLAT {
        return Some(0.0);
    }
    (high - low <= FLAT).then_some(first)
}

/// The spline a sketch's spline entity holds (FORMAT.md "Splines", "Conics"), in cm, and its
/// height ([`level_of`]).
fn spline(design: &Design, id: u64, c: &mut Cursor) -> Option<(Nurbs, Option<f64>)> {
    if design.group(id) == CONIC {
        // its rho, the reference to its parameter where it has one, `01 00`
        let rho = c.f64()?;
        let at = c.p;
        let fits = |named: bool| {
            let mut t = Cursor { d: c.d, p: at };
            (!named || design.reference(&mut t).is_some()) && t.take(2) == Some(&[1, 0]) && t.u32() == Some(2) && t.f64() == Some(1e-9)
        };
        let named = [false, true].into_iter().find(|n| fits(*n))?;
        if named {
            design.reference(c)?;
        }
        let (curve, height) = spline_numbers(c)?;
        return (rho > 0.0 && rho < 1.0 && curve.weights.len() != 1).then_some((curve, height));
    }
    if design.group(id) != PLAIN_SPLINE {
        // a number, then the head of the entity's second part: an object head with its own id
        c.take(8)?;
        let head = c.take(19)?;
        if head[..4] != [3, 0, 0, 0] || head[7..15] != id.to_le_bytes() || head[15..] != [0; 4] {
            return None;
        }
    }
    design.reference(c)?;
    if c.u32()? != 0 {
        return None;
    }
    c.f64()?;
    // one byte, or four more in front of it: the one after which the curve's object comes
    let at = c.p;
    let mut found = None;
    for lead in [4, 0] {
        let mut t = Cursor { d: c.d, p: at };
        let fits = t.take(lead + 1).is_some()
            && design.reference(&mut t).and_then(Ref::id).is_some_and(|o| design.group(o) == SPLINE_CURVE)
            && (0..2).all(|_| design.reference(&mut t).is_some())
            && t.take(2).is_some()
            && t.u32().is_some()
            && t.f64() == Some(1e-9);
        if fits {
            found = Some(t.p - 14);
            break;
        }
    }
    c.p = found?;
    spline_numbers(c)
}

/// A spline's numbers, from the two bytes in front of its degree on, and its height
/// ([`level_of`]).
fn spline_numbers(c: &mut Cursor) -> Option<(Nurbs, Option<f64>)> {
    c.take(2)?;
    let degree = c.u32()? as usize;
    c.f64()?;
    // each list: its count, the room it was given, the size of a number
    let list = |c: &mut Cursor, width: usize| -> Option<Vec<f64>> {
        let (n, room, size) = (c.u32()? as usize, c.u32()? as usize, c.u32()?);
        if room < n || size != 8 || n.checked_mul(8 * width)? > c.d.len() - c.p {
            return None;
        }
        (0..n * width).map(|_| c.f64()).collect()
    };
    let (knots, weights, points) = (list(c, 1)?, list(c, 1)?, list(c, 3)?);
    let height = level_of(points.chunks_exact(3).map(|p| p[2]));
    Some((
        Nurbs {
            degree,
            knots,
            weights: if weights.iter().all(|&w| w == 1.0) { Vec::new() } else { weights },
            points: points.chunks_exact(3).map(|p| [p[0], p[1]]).collect(),
        },
        height,
    ))
}

/// A curve of a sketch: `Ok(None)` when it has no length.
fn curve(design: &Design, id: u64) -> Result<Option<Curve>, Unread> {
    let d = design.bytes(id);
    let unread = || format!("object {id} is not read");
    let mut c = Cursor { d, p: fields(d).ok_or_else(unread)? };
    let mut ellipse = None;
    let height;
    let piece = if [SPLINE, CONIC, PLAIN_SPLINE].contains(&design.group(id)) {
        let (curve, at) = spline(design, id, &mut c).ok_or_else(|| format!("the spline {id} is not read"))?;
        height = at.ok_or(Unread::Tilted)?;
        if let Some(why) = curve.refused() {
            return Err(format!("a sketch holds {why} (object {id})").into());
        }
        Piece::whole(&Rc::new(Flat::new(curve.moved(|p| [p[0] * MM, p[1] * MM]))))
    } else if design.group(id) == ELLIPSE {
        // centre, the direction of the first half-axis, of the second, the two half-axes,
        // the angles it runs between
        let v: [f64; 13] = f64s(&mut c).ok_or_else(unread)?;
        design.reference(&mut c).ok_or_else(unread)?;
        if v[5].abs() > FLAT || v[8].abs() > FLAT {
            return Err(Unread::Tilted);
        }
        height = level_of([v[2]].into_iter()).ok_or(Unread::Tilted)?;
        let (m, n, a, b) = ([v[3], v[4]], [v[6], v[7]], v[9] * MM, v[10] * MM);
        let turn = m[0] * n[1] - m[1] * n[0];
        let sweep = v[12] - v[11];
        let fits = (m[0].hypot(m[1]) - 1.0).abs() <= 1e-6
            && (turn.abs() - 1.0).abs() <= 1e-6
            && a.is_finite()
            && b.is_finite()
            && a > 1e-7
            && b > 1e-7
            && sweep > 0.0
            && sweep <= TAU + 1e-9;
        if !fits {
            return Err(format!("the ellipse {id} is not read").into());
        }
        let centre = [v[0] * MM, v[1] * MM];
        if sweep >= TAU - 1e-9 {
            ellipse = Some(match a >= b {
                true => (centre, [centre[0] + a * m[0], centre[1] + a * m[1]], b),
                false => (centre, [centre[0] + b * n[0], centre[1] + b * n[1]], a),
            });
        }
        // the spline runs counter-clockwise in the sketch: the ellipse does when its second
        // half-axis is the first turned to the left
        let from = if turn > 0.0 { v[11] } else { -v[12] };
        let flat = Rc::new(Flat::new(Nurbs::ellipse(centre, m, a, b, from, sweep.min(TAU))));
        match turn > 0.0 {
            true => Piece::whole(&flat),
            false => Piece::whole(&flat).reversed(),
        }
    } else if design.group(id) == LINE {
        let v: [f64; 6] = f64s(&mut c).ok_or_else(unread)?;
        c.take(if design.class_version(id) >= 2 { 48 } else { 24 }).ok_or_else(unread)?;
        for _ in 0..2 {
            design.reference(&mut c).ok_or_else(unread)?;
        }
        height = level_of([v[2], v[2] + v[5]].into_iter()).ok_or(Unread::Tilted)?;
        let a = [v[0] * MM, v[1] * MM];
        Piece::Line(a, [a[0] + v[3] * MM, a[1] + v[4] * MM])
    } else {
        let v: [f64; 12] = f64s(&mut c).ok_or_else(unread)?;
        design.reference(&mut c).ok_or_else(unread)?;
        let flat = v[3].abs() <= FLAT && v[4].abs() <= FLAT && v[8].abs() <= FLAT;
        let unit = ((v[5].abs() - 1.0).abs() <= FLAT) && ((v[6] * v[6] + v[7] * v[7]).sqrt() - 1.0).abs() <= 1e-6;
        if !flat || !unit {
            return Err(Unread::Tilted);
        }
        height = level_of([v[2]].into_iter()).ok_or(Unread::Tilted)?;
        let mut sweep = v[11] - v[10];
        if sweep <= 0.0 {
            sweep += TAU;
        }
        if !(sweep > 0.0 && sweep <= TAU + 1e-9) {
            return Err(format!("the angles of the arc {id} are not read").into());
        }
        // counter-clockwise about its normal: clockwise in the sketch when that is -z
        let turn = v[5].signum();
        Piece::Arc {
            c: [v[0] * MM, v[1] * MM],
            r: v[9] * MM,
            from: v[7].atan2(v[6]) + turn * v[10],
            sweep: turn * sweep.min(TAU),
        }
    };
    let long = match piece {
        Piece::Line(a, b) => (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-7,
        Piece::Arc { r, sweep, .. } => r > 1e-7 && r * sweep.abs() > 1e-7,
        Piece::Free { ref c, from, to } => c.length(from.min(to), from.max(to)) > 1e-7,
    };
    Ok(long.then(|| Curve {
        object: id,
        primary: attribute(d, b"crv_primary_id"),
        secondary: attribute(d, b"crv_secondary_id"),
        piece,
        elliptic: design.group(id) == ELLIPSE && ellipse.is_none(),
        ellipse,
        height: height * MM,
    }))
}

fn full(piece: &Piece) -> bool {
    matches!(piece, Piece::Arc { sweep, .. } if sweep.abs() >= TAU - 1e-9)
}

fn shape(piece: &Piece) -> Shape {
    match *piece {
        Piece::Line(a, b) => Shape::Segment(a, b),
        Piece::Arc { c, r, .. } if full(piece) => Shape::Circle(c, r),
        Piece::Arc { c, r, from, sweep } if sweep > 0.0 => Shape::Arc(c, r, from, from + sweep),
        Piece::Arc { c, r, from, sweep } => Shape::Arc(c, r, from + sweep, from),
        Piece::Free { ref c, .. } => Shape::Free(c.clone()),
    }
}

/// The end `end` of the line from `start`, where the line meets a whole circle of the sketch it
/// runs along when the file has the end a hair inside that circle: SolidCraft loses the circle's
/// region then (docs/fusion/MAPPING.md "History", the sketch). What is cut off lies on the
/// circle within that hair. An end another curve shares stays.
fn on_circle(curves: &[Curve], line: usize, start: V2, end: V2) -> V2 {
    const HAIR: f64 = 1e-5;
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let along = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let met = curves.iter().find_map(|curve| {
        let Piece::Arc { c, r, .. } = curve.piece else { return None };
        let from = [end[0] - c[0], end[1] - c[1]];
        let depth = r - from[0].hypot(from[1]);
        if !full(&curve.piece) || !(1e-7..=HAIR).contains(&depth) {
            return None;
        }
        let b = from[0] * along[0] + from[1] * along[1];
        let back = b + (b * b + depth * (r + from[0].hypot(from[1]))).sqrt();
        // along the circle, not across it
        (back > 10.0 * depth && back < length).then(|| [end[0] - along[0] * back, end[1] - along[1] * back])
    });
    let ends = |p: &Piece| !full(p) && [0.0, 1.0].iter().any(|&t| near(p.at(t), end, HAIR));
    match met {
        Some(p) if !curves.iter().enumerate().any(|(k, c)| k != line && ends(&c.piece)) => p,
        _ => end,
    }
}

/// The sketch's tables for the curves: every point fixed where the file has it, but for
/// [`on_circle`].
fn tables(curves: &[Curve]) -> Value {
    let mut points = vec![json!({ "id": "origin", "pos": [0.0, 0.0], "fixed": true })];
    let mut at: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    at.insert((0, 0), 0);
    let mut point = |p: V2| -> usize {
        let key = ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64);
        *at.entry(key).or_insert_with(|| {
            points.push(json!({ "id": format!("p{}", points.len()), "pos": [num(p[0]), num(p[1])], "fixed": true }));
            points.len() - 1
        })
    };
    let mut written = Vec::new();
    let (mut lines, mut circles, mut arcs, mut ellipses, mut splines) = (0, 0, 0, 0, 0);
    for (k, curve) in curves.iter().enumerate() {
        let piece = &curve.piece;
        written.push(match *piece {
            Piece::Line(a, b) => {
                lines += 1;
                let (a, b) = (on_circle(curves, k, b, a), on_circle(curves, k, a, b));
                json!({ "type": "line", "a": point(a), "b": point(b), "id": format!("l{lines}"), "construction": false })
            }
            Piece::Arc { c, r, .. } if full(piece) => {
                circles += 1;
                json!({ "type": "circle", "c": point(c), "r": num(r), "id": format!("c{circles}"), "construction": false })
            }
            Piece::Arc { c, sweep, .. } => {
                arcs += 1;
                let (start, end) = (point(piece.at(0.0)), point(piece.at(1.0)));
                // stored counter-clockwise; `reversed` keeps start and end as drawn
                match sweep > 0.0 {
                    true => json!({ "type": "arc", "c": point(c), "a": start, "b": end, "id": format!("a{arcs}"), "construction": false }),
                    false => json!({ "type": "arc", "c": point(c), "a": end, "b": start, "reversed": true, "id": format!("a{arcs}"), "construction": false }),
                }
            }
            Piece::Free { ref c, .. } => match curve.ellipse {
                Some((centre, major, minor)) => {
                    ellipses += 1;
                    json!({ "type": "ellipse", "c": point(centre), "m": point(major), "r": num(minor), "id": format!("e{ellipses}"), "construction": false })
                }
                // a spline as stored; a piece of an ellipse as the same curve, a spline
                None => {
                    splines += 1;
                    let pts: Vec<usize> = c.curve.points.iter().map(|&p| point(p)).collect();
                    let mut nurbs = json!({ "knots": c.curve.knots });
                    if !c.curve.weights.is_empty() {
                        nurbs["weights"] = json!(c.curve.weights);
                    }
                    json!({ "type": "spline", "control": true, "degree": c.curve.degree, "nurbs": nurbs, "pts": pts, "id": format!("s{splines}"), "construction": false })
                }
            },
        });
    }
    json!({ "points": points, "curves": written, "constraints": [] })
}

/// The 16 numbers, by rows, of the placement matrix the object `id` holds.
fn matrix(design: &Design, id: u64) -> Option<[f64; 16]> {
    let d = design.bytes(id);
    (19..(d.len() + 1).saturating_sub(128).min(90)).find_map(|p| {
        let m = f64s::<16>(&mut Cursor { d, p })?;
        let column = |a: usize, b: usize| (0..3).map(|k| m[4 * k + a] * m[4 * k + b]).sum::<f64>();
        // some are written from numbers of single precision (4.4e-8 off)
        let orthonormal = (0..3).all(|a| (0..3).all(|b| (column(a, b) - f64::from(a == b)).abs() < 1e-7));
        (m[12..] == [0.0, 0.0, 0.0, 1.0] && orthonormal).then_some(m)
    })
}

/// Where the plane of the placement `id` of a box or a cylinder lies in the feature's own
/// component, by rows: the placement's matrix (none stored: the identity) is in the
/// coordinates of the component whose face or plane it names, and the transform it refers to
/// takes them to the feature's (docs/fusion/FORMAT.md "Box and Cylinder"). None without a
/// transform that is read.
fn placement(design: &Design, id: u64) -> Option<[f64; 16]> {
    Some(product(&transform(design, id)?, &matrix(design, id).unwrap_or(IDENTITY)))
}

const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The transform of the holder (or the placement) `holder`: from the coordinates of the component of the
/// object it names to those of its own component, as the two stood when its feature was
/// made (docs/fusion/FORMAT.md "Which sketch", "The holder's transform"). None: the file
/// holds none, or it is not read.
fn transform(design: &Design, holder: u64) -> Option<[f64; 16]> {
    let [id] = design.refs_of(holder, HOLDER_TRANSFORM)[..] else { return None };
    match matrix(design, id) {
        None if design.bytes(id).len() < 19 + 128 => Some(IDENTITY),
        m => m,
    }
}

fn alike(a: &[f64; 16], b: &[f64; 16]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1e-7)
}

/// First `b`, then `a`.
fn product(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[4 * k + i % 4]).sum())
}

/// The vector `v` turned by `m`.
fn turned(m: &[f64; 16], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| dot([m[4 * i], m[4 * i + 1], m[4 * i + 2]], v))
}

/// The point `p` (cm) moved by `m`.
fn carried(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    let v = turned(m, p);
    [0, 1, 2].map(|i| v[i] + m[4 * i + 3])
}

/// The sketches the extrudes and revolves of `list` take from a component that stood
/// elsewhere, with the transform their holders name. The refusal: one sketch by two.
fn carried_sketches(design: &Design, list: &[u64]) -> Result<HashMap<u64, [f64; 16]>, Refusal> {
    let mut seen: HashMap<u64, [f64; 16]> = HashMap::new();
    for &f in list.iter().filter(|f| [EXTRUDE, REVOLVE].contains(&design.group(**f))) {
        for holder in design.refs_of(f, PROFILE) {
            let Some(m) = transform(design, holder) else { continue };
            for sketch in design.refs_of(holder, SELECTION).into_iter().filter_map(|s| selection_sketch(design.bytes(s))) {
                if !alike(seen.entry(sketch).or_insert(m), &m) {
                    return Err(refusal("profile-sketch", "sketch of another component, by two transforms", format!("the component takes the sketch {sketch} of another component from two places")));
                }
            }
        }
    }
    seen.retain(|_, m| !alike(m, &IDENTITY));
    Ok(seen)
}

/// The frame of the sketch `sketch`: where it stands in its component, whatever placement
/// its feature names (docs/fusion/FORMAT.md "A sketch stands on its frame"). None: not read.
fn sketch_frame(design: &Design, sketch: u64) -> Option<[f64; 16]> {
    let [id] = design.refs_of(sketch, SKETCH_FRAME)[..] else { return None };
    match matrix(design, id) {
        // the identity, in an object too short for a matrix
        None if design.bytes(id).len() < 19 + 128 => Some(IDENTITY),
        m => m,
    }
}

/// The base feature, or derived feature, the sketch `sketch`, which no sketch feature names,
/// was drawn inside or came with
/// (docs/fusion/FORMAT.md "A sketch drawn inside a base feature"): the one of `bases` that
/// refers to the same `493A89BA`.
fn drawn_inside(design: &Design, bases: &[(u64, u64)], sketch: u64) -> Option<(u64, u64)> {
    let [edit] = design.refs_of(sketch, BASE_EDIT)[..] else { return None };
    let mut held = bases.iter().filter(|b| design.refs_of(b.1, BASE_EDIT).contains(&edit));
    held.next().copied().filter(|_| held.next().is_none())
}

/// A sketch as read: its feature, its sketch object, its plane and its curves.
struct Sketch {
    place: usize,
    /// A point of its plane, mm.
    origin: [f64; 3],
    normal: [f64; 3],
    curves: Vec<Curve>,
    /// The ids (first, second) of the curves of the file's sketch that are not among `curves`:
    /// they run at another height, or in no plane parallel to its plane.
    away: Vec<(u64, u64)>,
    /// The same sketch's curves at other heights, each height a sketch of its own.
    others: Vec<Sketch>,
}

impl Sketch {
    fn holds(&self, primary: u64) -> bool {
        self.curves.iter().any(|c| c.primary == Some(primary))
    }

    /// The one of its heights at which a curve of the profile stands that the pieces objects
    /// `pieces` hold; itself when none does. Whether all of them stand there [`profile`] asks.
    fn at_height_of(&self, design: &Design, pieces: &[u64]) -> &Sketch {
        if self.others.is_empty() {
            return self;
        }
        let entries: Vec<_> = pieces.iter().filter_map(|q| outlines(design, *q)).flatten().flatten().collect();
        self.holding(&entries.iter().flat_map(|l| &l.1).collect::<Vec<_>>())
    }

    fn holding(&self, records: &[&Record]) -> &Sketch {
        let named = |s: &&Sketch| records.iter().any(|r| s.holds(r.primary) && !s.is_away(r));
        std::iter::once(self).chain(&self.others).find(named).unwrap_or(self)
    }

    /// Whether the record's curve is one of the file's sketch that is not among its own.
    fn is_away(&self, r: &Record) -> bool {
        self.away.iter().any(|a| a.0 == r.primary && (a.1 == r.secondary || !self.holds(r.primary)))
    }
}

/// The curves of a sketch by their height above its plane, mm: those in it first, then the
/// others from the lowest up. Heights nearer than [`FLAT`] are one.
fn by_height(curves: Vec<Curve>) -> Vec<(f64, Vec<Curve>)> {
    let mut out: Vec<(f64, Vec<Curve>)> = Vec::new();
    for c in curves {
        match out.iter_mut().find(|h| (h.0 - c.height).abs() <= FLAT * MM) {
            Some(h) => h.1.push(c),
            None => out.push((c.height, vec![c])),
        }
    }
    out.sort_by(|a, b| (a.0 != 0.0).cmp(&(b.0 != 0.0)).then(a.0.total_cmp(&b.0)));
    out
}

/// The placement moved `height` mm along its z axis; none is the identity.
fn lifted(m: Option<[f64; 16]>, height: f64) -> Option<[f64; 16]> {
    if height == 0.0 {
        return m;
    }
    let mut m = m.unwrap_or(IDENTITY);
    for k in [3, 7, 11] {
        m[k] += m[k - 1] * height / MM;
    }
    Some(m)
}

/// A record of a profile's loop.
struct Record {
    primary: u64,
    secondary: u64,
    along: bool,
    piece: usize,
    pieces: usize,
}

/// The loops of an outline or a region: (outer, records).
fn loops_at(c: &mut Cursor) -> Option<Vec<(bool, Vec<Record>)>> {
    let n = c.count(5)?;
    let mut loops = Vec::with_capacity(n);
    for _ in 0..n {
        let k = c.count(40)?;
        let mut records = Vec::with_capacity(k);
        for _ in 0..k {
            let kind = c.u32()?;
            let (primary, secondary) = (c.u64()?, c.u64()?);
            let (sense, piece, pieces, zero) = (c.u32()?, c.u32()?, c.u32()?, c.u64()?);
            if kind >= 16 || zero != 0 || sense > 1 || piece < 1 || piece > pieces {
                return None;
            }
            records.push(Record {
                primary,
                secondary,
                along: sense == 1,
                piece: piece as usize,
                pieces: pieces as usize,
            });
        }
        let outer = c.u8()?;
        if outer > 1 {
            return None;
        }
        loops.push((outer == 1, records));
    }
    Some(loops)
}

/// The outlines of a pieces object, one for each entry.
fn outlines(design: &Design, id: u64) -> Option<Vec<Vec<(bool, Vec<Record>)>>> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    design.reference(&mut c)?;
    let n = c.count(8)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(loops_at(&mut c)?);
        for _ in 0..c.count(4)? {
            loops_at(&mut c)?;
        }
    }
    (d.len() - c.p == 19).then_some(out)
}

/// The object id of the sketch a selection names: the number that ends its text of digits
/// and `_` (`1_198`).
fn selection_sketch(d: &[u8]) -> Option<u64> {
    for p in 19..d.len().saturating_sub(6) {
        let n = u32::from_le_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize;
        if !(1..=40).contains(&n) {
            continue;
        }
        let Some(text) = (Cursor { d, p }).s16() else { continue };
        if text.chars().all(|c| c.is_ascii_digit() || c == '_') {
            if let Some(Ok(id)) = text.rsplit('_').next().map(str::parse) {
                return Some(id);
            }
        }
    }
    None
}

fn near(a: V2, b: V2, tol: f64) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= tol
}

/// The most whole curves of a sketch that stand in for what a loop of a profile no longer
/// names ([`mended`]).
const MEND_CURVES: usize = 12;

/// Why a loop with records of curves its sketch no longer holds is not written.
fn stale(what: &str, gone: u64, why: &str) -> Refusal {
    refusal("profile-curve", what, format!("the profile names the curve {gone}, which its sketch no longer holds{why}"))
}

/// The curves that stand in for the records `stale` of a loop (indices into `records`;
/// `curves` holds the curves of the others), when each of those records is a whole curve
/// and the pieces left are cut by each other alone: whole curves the loop does not name,
/// end to end from where the pieces left stop to where the next start, as many as there are
/// such records, each run as a record says. `None` when the loop is not of that kind or no
/// curves close it so (FORMAT.md "A profile whose curves the sketch no longer holds").
fn bridges(records: &[Record], curves: &[Option<usize>], stale_at: &[usize], sketch: &Sketch, tol: f64) -> Result<Option<Vec<usize>>, Refusal> {
    let gone = records[stale_at[0]].primary;
    if stale_at.iter().any(|&s| records[s].pieces != 1) {
        return Ok(None);
    }
    // the pieces that are left, cut by each other alone
    let named: BTreeSet<usize> = curves.iter().flatten().copied().collect();
    let mut left: Vec<Piece> = Vec::new();
    for (r, k) in records.iter().zip(curves) {
        let Some(k) = *k else { continue };
        let others: Vec<Piece> = named.iter().filter(|&&o| o != k).map(|&o| sketch.curves[o].piece.clone()).collect();
        let parts = sketch.curves[k].piece.parts(&others, tol);
        if parts.len() != r.pieces {
            return Ok(None);
        }
        let part = &parts[r.piece - 1];
        let part = if r.along { part.clone() } else { part.reversed() };
        let same = |q: &Piece| near(q.at(0.0), part.at(0.0), tol) && near(q.at(1.0), part.at(1.0), tol) && near(q.at(0.5), part.at(0.5), tol);
        if !left.iter().any(same) {
            left.push(part);
        }
    }
    // chained to paths: (start, end)
    let mut paths: Vec<(V2, V2)> = Vec::new();
    while !left.is_empty() {
        let first = left.remove(0);
        let (mut start, mut end) = (first.at(0.0), first.at(1.0));
        loop {
            if let Some(n) = left.iter().position(|q| near(q.at(0.0), end, tol)) {
                end = left.remove(n).at(1.0);
            } else if let Some(n) = left.iter().position(|q| near(q.at(1.0), start, tol)) {
                start = left.remove(n).at(0.0);
            } else {
                break;
            }
        }
        if near(start, end, tol) {
            return Ok(None);
        }
        paths.push((start, end));
    }
    // whole open curves the loop does not name: (curve, start, end)
    let free: Vec<(usize, V2, V2)> = (0..sketch.curves.len())
        .filter(|k| !named.contains(k))
        .map(|k| (k, sketch.curves[k].piece.at(0.0), sketch.curves[k].piece.at(1.0)))
        .filter(|(_, a, b)| !near(*a, *b, tol))
        .collect();
    // every way round: from the end of path 0 over curves to the start of a path not yet
    // passed, and so on back to the start of path 0, with all the curves spent
    struct Search<'a> {
        paths: &'a [(V2, V2)],
        free: &'a [(usize, V2, V2)],
        tol: f64,
        passed: Vec<bool>,
        used: Vec<(usize, bool)>,
        found: Vec<Vec<(usize, bool)>>,
        steps: usize,
    }
    impl Search<'_> {
        fn go(&mut self, at: V2, spend: usize) {
            self.steps += 1;
            if self.steps > 200_000 || self.found.len() > 1 {
                return;
            }
            if spend == 0 && self.passed.iter().all(|p| *p) && near(at, self.paths[0].0, self.tol) {
                let mut way: Vec<(usize, bool)> = self.used.iter().copied().filter(|u| u.0 != usize::MAX).collect();
                way.sort();
                if !self.found.contains(&way) {
                    self.found.push(way);
                }
                return;
            }
            // on to a path that starts here
            for n in 1..self.paths.len() {
                if !self.passed[n] && near(at, self.paths[n].0, self.tol) {
                    self.passed[n] = true;
                    self.used.push((usize::MAX, true));
                    self.go(self.paths[n].1, spend);
                    self.used.pop();
                    self.passed[n] = false;
                }
            }
            if spend == 0 {
                return;
            }
            for &(k, a, b) in self.free {
                if self.used.iter().any(|u| u.0 == k) {
                    continue;
                }
                for (from, to, along) in [(a, b, true), (b, a, false)] {
                    if near(at, from, self.tol) {
                        self.used.push((k, along));
                        self.go(to, spend - 1);
                        self.used.pop();
                    }
                }
            }
        }
    }
    let mut search = Search {
        paths: &paths,
        free: &free,
        tol,
        passed: vec![false; paths.len()],
        used: Vec::new(),
        found: Vec::new(),
        steps: 0,
    };
    search.passed[0] = true;
    search.go(paths[0].1, stale_at.len());
    if search.steps > 200_000 {
        return Err(stale("too many ways", gone, "; the ways to close its loop are too many to try"));
    }
    let mut way: Vec<(usize, bool)> = match &search.found[..] {
        [one] => one.clone(),
        [] => return Ok(None),
        _ => return Err(stale("loop closed in several ways", gone, ", and the sketch's curves close its loop in several ways")),
    };
    // each record its curve: one run as the record says
    let mut out = Vec::with_capacity(stale_at.len());
    for &s in stale_at {
        let Some(n) = way.iter().position(|u| u.1 == records[s].along) else {
            return Err(stale("loop closed the other way round", gone, ", and the curves that close its loop do not run as its records say"));
        };
        out.push(way.remove(n).0);
    }
    Ok(Some(out))
}

/// The loop of records of which some name curves the sketch no longer holds (`found`: the
/// curve of each record that names one): the loop the others close alone, else the one loop
/// that whole curves of the sketch which the loop does not name close in the place of
/// those records (FORMAT.md "A profile whose curves the sketch no longer holds").
fn stale_loop(records: &[Record], found: &[Option<usize>], sketch: &Sketch, tol: f64) -> Result<Vec<Piece>, Refusal> {
    let at: Vec<usize> = (0..records.len()).filter(|&n| found[n].is_none()).collect();
    let gone = records[at[0]].primary;
    if at.len() == records.len() {
        return Err(stale("no curve of a loop left", gone, ", and the sketch holds no curve of that loop any more"));
    }
    let kept: Vec<&Record> = records.iter().zip(found).filter(|(_, k)| k.is_some()).map(|(r, _)| r).collect();
    let curves: Vec<usize> = found.iter().flatten().copied().collect();
    if let Ok(pieces) = chain_of(&kept, &curves, sketch, tol) {
        return Ok(pieces);
    }
    let not_closed = || stale("loop not closed by whole curves", gone, ", and no whole curves of the sketch close its loop in its place");
    let ins = bridges(records, found, &at, sketch, tol)?.ok_or_else(not_closed)?;
    let mut ins = ins.into_iter();
    let with: Vec<usize> = found.iter().map(|k| k.unwrap_or_else(|| ins.next().expect("one for each"))).collect();
    chain_of(&records.iter().collect::<Vec<_>>(), &with, sketch, tol).map_err(|_| not_closed())
}

/// The loop of the records, its pieces end to end.
fn chained(records: &[Record], outer: bool, newest: u64, sketch: &Sketch, tol: f64) -> Result<Vec<Piece>, Refusal> {
    let mut found: Vec<Option<usize>> = Vec::with_capacity(records.len());
    for r in records {
        let mut hits: Vec<usize> = (0..sketch.curves.len()).filter(|&k| sketch.curves[k].primary == Some(r.primary)).collect();
        if hits.len() > 1 {
            hits.retain(|&k| sketch.curves[k].secondary.unwrap_or(0) == r.secondary);
        }
        match hits[..] {
            [one] => found.push(Some(one)),
            [] => found.push(None),
            _ => return Err(refusal("profile-curve", "several curves of one id", format!("the profile names the curve {}, which several curves of its sketch are", r.primary))),
        }
    }
    let strict = match found.iter().any(Option::is_none) {
        true => stale_loop(records, &found, sketch, tol),
        false => chain_of(&records.iter().collect::<Vec<_>>(), &found.iter().flatten().copied().collect::<Vec<_>>(), sketch, tol),
    };
    match strict {
        Ok(pieces) => Ok(pieces),
        Err(why) => mended(records, &found, sketch, tol, why).or_else(|why| {
            // a hole of which no curve is left is the caller's
            if !outer && found.iter().all(Option::is_none) {
                return Err(why);
            }
            let sides: Vec<Side> = records.iter().zip(&found).map(|(r, k)| Side { curve: *k, along: r.along, piece: r.piece, pieces: r.pieces }).collect();
            // a curve that kept the id of one that is gone, and got another second one, is new too
            let new = |k: usize| {
                sketch.curves[k].primary.is_some_and(|id| id > newest || records.iter().zip(&found).any(|(r, f)| f.is_none() && r.primary == id))
            };
            let curves: Vec<Piece> = sketch.curves.iter().map(|c| c.piece.clone()).collect();
            closed_now(&sides, outer, &new, &curves, tol).ok_or(why)
        }),
    }
}

/// The loop of records that do not fit the sketch as it is now (`why`: a curve gone, a cut
/// count that differs, pieces that do not chain), when the sketch closes it in one way
/// alone: every record left gives one piece of its curve, the piece it says where the
/// count of its cuts is the record's and any piece of the curve where not, and the fewest
/// whole curves of the sketch that the loop does not name close what is left open; a
/// record of a gone curve gives nothing. Else `why` (FORMAT.md "A profile whose curves the
/// sketch no longer holds").
fn mended(records: &[Record], found: &[Option<usize>], sketch: &Sketch, tol: f64, why: Refusal) -> Result<Vec<Piece>, Refusal> {
    let named: BTreeSet<usize> = found.iter().flatten().copied().collect();
    let gone = records.iter().zip(found).find(|(_, k)| k.is_none()).map(|(r, _)| r.primary);
    // the pieces each record left may stand for
    let mut choices: Vec<Vec<Piece>> = Vec::new();
    for (r, k) in records.iter().zip(found) {
        let Some(k) = *k else { continue };
        let others: Vec<Piece> = named.iter().filter(|&&o| o != k).map(|&o| sketch.curves[o].piece.clone()).collect();
        let parts = sketch.curves[k].piece.parts(&others, tol);
        let turn = |p: &Piece| if r.along { p.clone() } else { p.reversed() };
        let mine: Vec<Piece> = match parts.len() == r.pieces {
            true => vec![turn(&parts[r.piece - 1])],
            false => parts.iter().map(turn).collect(),
        };
        // curves lying on each other give a record each: one of them
        let same = |c: &Vec<Piece>| c.len() == 1 && mine.len() == 1 && lie_together(&c[0], &mine[0], tol);
        if !choices.iter().any(same) {
            choices.push(mine);
        }
    }
    if choices.is_empty() {
        return Err(why);
    }
    // whole open curves the loop does not name
    let free: Vec<(usize, Piece)> = (0..sketch.curves.len())
        .filter(|k| !named.contains(k))
        .map(|k| (k, sketch.curves[k].piece.clone()))
        .filter(|(_, p)| !near(p.at(0.0), p.at(1.0), tol))
        .collect();
    struct Search<'a> {
        choices: &'a [Vec<Piece>],
        free: &'a [(usize, Piece)],
        tol: f64,
        start: V2,
        taken: Vec<bool>,
        lent: Vec<bool>,
        way: Vec<Piece>,
        /// What a way is told by (the pieces of the records, the curves lent), and the way.
        ways: Vec<(Vec<(usize, usize)>, Vec<Piece>)>,
        mark: Vec<(usize, usize)>,
        steps: usize,
    }
    impl Search<'_> {
        fn go(&mut self, at: V2, spend: usize) {
            self.steps += 1;
            if self.steps > 200_000 || self.ways.len() > 1 {
                return;
            }
            if near(at, self.start, self.tol) {
                // back at the start: the loop, or a part of one
                if spend == 0 && self.taken.iter().all(|t| *t) {
                    let mut mark = self.mark.clone();
                    mark.sort();
                    if !self.ways.iter().any(|w| w.0 == mark) {
                        self.ways.push((mark, self.way.clone()));
                    }
                }
                return;
            }
            for n in 0..self.choices.len() {
                if self.taken[n] {
                    continue;
                }
                for m in 0..self.choices[n].len() {
                    let piece = &self.choices[n][m];
                    if near(piece.at(0.0), at, self.tol) {
                        let end = piece.at(1.0);
                        self.taken[n] = true;
                        self.way.push(piece.clone());
                        self.mark.push((n, m));
                        self.go(end, spend);
                        self.mark.pop();
                        self.way.pop();
                        self.taken[n] = false;
                    }
                }
            }
            if spend == 0 {
                return;
            }
            for f in 0..self.free.len() {
                if self.lent[f] {
                    continue;
                }
                for piece in [self.free[f].1.clone(), self.free[f].1.reversed()] {
                    if near(piece.at(0.0), at, self.tol) {
                        let end = piece.at(1.0);
                        self.lent[f] = true;
                        self.way.push(piece);
                        self.mark.push((usize::MAX, self.free[f].0));
                        self.go(end, spend - 1);
                        self.mark.pop();
                        self.way.pop();
                        self.lent[f] = false;
                    }
                }
            }
        }
    }
    for spend in 0..=free.len().min(MEND_CURVES) {
        let mut search = Search {
            choices: &choices,
            free: &free,
            tol,
            start: [0.0; 2],
            taken: vec![false; choices.len()],
            lent: vec![false; free.len()],
            way: Vec::new(),
            ways: Vec::new(),
            mark: Vec::new(),
            steps: 0,
        };
        search.taken[0] = true;
        for m in 0..choices[0].len() {
            let piece = choices[0][m].clone();
            if near(piece.at(0.0), piece.at(1.0), tol) {
                continue;
            }
            search.start = piece.at(0.0);
            search.way = vec![piece.clone()];
            search.mark = vec![(0, m)];
            search.go(piece.at(1.0), spend);
        }
        if search.steps > 200_000 {
            return Err(match gone {
                Some(gone) => stale("too many ways", gone, "; the ways to close its loop are too many to try"),
                None => why,
            });
        }
        match search.ways.len() {
            0 => continue,
            1 => return Ok(search.ways.remove(0).1),
            _ => {
                return Err(match gone {
                    Some(gone) => stale("loop closed in several ways", gone, ", and the sketch's curves close its loop in several ways"),
                    None => why,
                })
            }
        }
    }
    Err(why)
}

/// Whether two pieces are the same place, run either way; two full circles start anywhere.
fn lie_together(q: &Piece, part: &Piece, tol: f64) -> bool {
    if let (Piece::Arc { c: a, r, sweep, .. }, Piece::Arc { c: b, r: s, sweep: t, .. }) = (q, part) {
        if [sweep, t].iter().all(|x| x.abs() > TAU - 1e-9) {
            return near(*a, *b, tol) && (r - s).abs() <= tol;
        }
    }
    let ends = (near(q.at(0.0), part.at(0.0), tol) && near(q.at(1.0), part.at(1.0), tol))
        || (near(q.at(0.0), part.at(1.0), tol) && near(q.at(1.0), part.at(0.0), tol));
    ends && near(q.at(0.5), part.at(0.5), tol)
}

/// The loop of the records, each a piece of its curve of `curves`, end to end.
fn chain_of(records: &[&Record], curves: &[usize], sketch: &Sketch, tol: f64) -> Result<Vec<Piece>, Refusal> {
    let named: BTreeSet<usize> = curves.iter().copied().collect();
    let mut pieces: Vec<Piece> = Vec::with_capacity(records.len());
    for (r, &k) in records.iter().zip(curves) {
        let others: Vec<Piece> = named.iter().filter(|&&o| o != k).map(|&o| sketch.curves[o].piece.clone()).collect();
        let parts = sketch.curves[k].piece.parts(&others, tol);
        if parts.len() != r.pieces {
            return Err(refusal("profile-pieces", "", format!(
                "the curve {} is cut into {} pieces by the curves of its loop, the profile says {}",
                r.primary, parts.len(), r.pieces
            )));
        }
        let part = &parts[r.piece - 1];
        let part = if r.along { part.clone() } else { part.reversed() };
        // curves lying on each other give a record each: one of them
        if !pieces.iter().any(|q| lie_together(q, &part, tol)) {
            pieces.push(part);
        }
    }
    let open = || refusal("profile-open", "", "a loop of the profile does not chain to a closed loop".into());
    let mut left = pieces;
    let mut out = vec![left.remove(0)];
    while !left.is_empty() {
        let end = out[out.len() - 1].at(1.0);
        let next = left.iter().position(|q| near(q.at(0.0), end, tol)).ok_or_else(open)?;
        out.push(left.remove(next));
    }
    match near(out[out.len() - 1].at(1.0), out[0].at(0.0), tol) {
        true => Ok(out),
        false => Err(open()),
    }
}

/// The heights, mm, between which the tool `bars` cuts the drill holes of a board that lies
/// between the heights `board`: upright bars of one length that reach past it on both sides
/// (one that ends in the board's faces could be the finished holes' walls), apart from each
/// other, one about each of `pads` (cm). Or why it is not understood.
fn through(bars: &[Bar], pads: &[V2], board: [f64; 2]) -> Result<[f64; 2], &'static str> {
    let Some(first) = bars.first() else { return Err("has pads and the file keeps no tool of it") };
    let heights = |b: &Bar| [b.ends[0][2].min(b.ends[1][2]), b.ends[0][2].max(b.ends[1][2])];
    let [low, high] = heights(first);
    let upright = |b: &Bar| {
        let ([p, q], [from, to]) = (b.ends, heights(b));
        (0..2).all(|k| (p[k] - q[k]).abs() < 1e-6) && (from - low).abs() < 1e-6 && (to - high).abs() < 1e-6
    };
    if !bars.iter().all(upright) {
        return Err("has holes that are not all along the board's normal and equally long");
    }
    let at = |b: &Bar| [b.ends[0][0], b.ends[0][1]];
    let apart = |p: V2, q: V2| (p[0] - q[0]).hypot(p[1] - q[1]);
    if !pads.iter().all(|p| bars.iter().any(|b| apart(at(b), p.map(|v| v * MM)) < 1e-4)) {
        return Err("has a pad where its tool has no hole");
    }
    if bars.iter().enumerate().any(|(k, a)| bars[..k].iter().any(|b| between(a.axes(), b.axes()) < a.radius + b.radius + 1e-6)) {
        return Err("has holes that touch each other");
    }
    if low > board[0] - 1.0 || high < board[1] + 1.0 {
        return Err("has a tool that does not reach past the board");
    }
    Ok([low, high])
}

/// How far the segments `a` and `b` are from each other, 0 when they cross.
fn between(a: [V2; 2], b: [V2; 2]) -> f64 {
    let turn = |p: V2, q: V2, r: V2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let split = |s: [V2; 2], t: [V2; 2]| turn(s[0], s[1], t[0]) * turn(s[0], s[1], t[1]) < 0.0;
    if split(a, b) && split(b, a) {
        return 0.0;
    }
    let to = |p: V2, [q, r]: [V2; 2]| {
        let v = [r[0] - q[0], r[1] - q[1]];
        let long = v[0] * v[0] + v[1] * v[1];
        let t = if long > 0.0 { (((p[0] - q[0]) * v[0] + (p[1] - q[1]) * v[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
        (p[0] - q[0] - t * v[0]).hypot(p[1] - q[1] - t * v[1])
    };
    [to(a[0], b), to(a[1], b), to(b[0], a), to(b[1], a)].into_iter().fold(f64::INFINITY, f64::min)
}

/// The outline of the upright hole `bar` in the xy plane, drawn for the feature `f`: a
/// circle, or a slot's two half circles and two lines.
fn hole_outline(f: u64, bar: &Bar) -> Vec<Curve> {
    let r = bar.radius;
    let pieces = if bar.is_round() {
        vec![Piece::Arc { c: [bar.ends[0][0], bar.ends[0][1]], r, from: 0.0, sweep: TAU }]
    } else {
        let [back, front] = bar.axes();
        let along = bar.run[1].atan2(bar.run[0]);
        let across = [-along.sin() * r, along.cos() * r];
        let [left, right] = [1.0, -1.0].map(|s| [back, front].map(|c| [c[0] + s * across[0], c[1] + s * across[1]]));
        vec![
            Piece::Arc { c: front, r, from: along - PI / 2.0, sweep: PI },
            Piece::Line(left[1], left[0]),
            Piece::Arc { c: back, r, from: along + PI / 2.0, sweep: PI },
            Piece::Line(right[0], right[1]),
        ]
    };
    pieces.into_iter().map(|piece| Curve { object: f, primary: None, secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 }).collect()
}

/// Whether the base feature's own body `own` is the timeline's body `object`: one object, or
/// each names the other.
fn stands_for(design: &Design, own: u64, object: u64) -> bool {
    own == object || design.refs_of(own, BODY).contains(&object) && design.refs_of(object, BODY).contains(&own)
}

/// Names the import feature whose body the body record of the object `object` stands for: the
/// record names the timeline's body, the import feature is of the base feature's own body, and
/// each of the two names the other (a Form's body is one object). Whether there is one.
fn name_imported(features: &mut [Feature], design: &Design, object: u64, name: String) -> bool {
    for feature in features {
        if let Feature::Base { body, named, .. } = feature {
            if stands_for(design, *body, object) {
                *named = Some(name);
                return true;
            }
        }
    }
    false
}

/// The loops of the profile the pieces object `pieces` holds.
fn profile_loops(design: &Design, pieces: u64, sketch: &Sketch) -> Result<Vec<Loop>, Refusal> {
    let entries = outlines(design, pieces)
        .ok_or_else(|| refusal("profile-pieces", "", format!("the profile's pieces (object {pieces}) are not read")))?;
    // the ids of a sketch's curves grow with time: the youngest curve the profile knows
    let newest = entries.iter().flatten().flat_map(|l| &l.1).map(|r| r.primary).max().unwrap_or(0);
    entry_loops(&entries, newest, sketch)
}

/// The loops of the entries `entries` of a pieces object whose youngest curve is `newest`.
fn entry_loops(entries: &[Vec<(bool, Vec<Record>)>], newest: u64, sketch: &Sketch) -> Result<Vec<Loop>, Refusal> {
    let size = sketch.curves.iter().flat_map(|c| [c.piece.at(0.0), c.piece.at(0.5)]).flatten().fold(1.0, |m: f64, v| m.max(v.abs()));
    let tol = 1e-6 * size;
    let mut loops: Vec<Loop> = Vec::new();
    for (outer, records) in entries.iter().flatten() {
        if records.is_empty() {
            return Err(refusal("profile-open", "", "a loop of the profile holds no curve".into()));
        }
        if let Some(r) = records.iter().find(|r| sketch.is_away(r)) {
            return Err(refusal("sketch-3d", "profile of curves in no plane parallel to its sketch's", format!("the profile names the curve {}, which does not run in one plane parallel to its sketch's with the others", r.primary)));
        }
        let pieces = match chained(records, *outer, newest, sketch, tol) {
            Ok(p) => p,
            // a hole of which the sketch holds no curve any more is no hole any more
            Err(e) if !*outer && e.code == "profile-curve" && e.what == "no curve of a loop left" => continue,
            Err(e) => return Err(e),
        };
        // an outline can hold the same loop twice: once
        let same = |l: &Loop| {
            l.pieces.len() == pieces.len()
                && pieces.iter().all(|p| l.pieces.iter().any(|q| near(p.at(0.5), q.at(0.5), tol) && near(p.at(0.0), q.at(0.0), tol)))
        };
        if !loops.iter().any(same) {
            loops.push(Loop { pieces, outer: *outer });
        }
    }
    if loops.is_empty() {
        return Err(refusal("profile-open", "", "the profile holds no loop".into()));
    }
    Ok(loops)
}

/// One point inside each region of the profile the pieces object `pieces` holds.
fn profile(design: &Design, pieces: u64, sketch: &Sketch) -> Result<Vec<V2>, Refusal> {
    let loops = profile_loops(design, pieces, sketch)?;
    let shapes: Vec<Shape> = sketch.curves.iter().map(|c| shape(&c.piece)).collect();
    match regions::picks_and_slivers(&shapes, &loops) {
        Ok((points, 0)) if !points.is_empty() => Ok(points.into_iter().map(|p| [num(p[0]), num(p[1])]).collect()),
        Ok(_) => Err(refusal("profile-regions", "", "a region of the profile is too thin to be told from its neighbours".into())),
        Err(why) => Err(refusal("profile-regions", "", format!("the profile's regions are not found: {why}"))),
    }
}

/// The records `made` of the bodies a new-body extrude keeps a list of, in the order SolidCraft
/// gives the bodies their names: by the first of the points `points` that lies in each. The
/// points are those of the pieces object `pieces` ([`profile`]), each entry one body.
fn told_apart(design: &Design, made: &[u64], pieces: u64, sketch: &Sketch, points: &[V2]) -> Option<Vec<u64>> {
    let entries = outlines(design, pieces).filter(|e| e.len() == made.len())?;
    let newest = entries.iter().flatten().flat_map(|l| &l.1).map(|r| r.primary).max()?;
    let shapes: Vec<Shape> = sketch.curves.iter().map(|c| shape(&c.piece)).collect();
    // the entry each point lies in
    let mut within: Vec<Option<usize>> = vec![None; points.len()];
    for (k, entry) in entries.iter().enumerate() {
        let loops = entry_loops(std::slice::from_ref(entry), newest, sketch).ok()?;
        for p in regions::picks(&shapes, &loops).ok()? {
            let at = points.iter().position(|q| near(*q, p, 1e-6))?;
            if within[at].replace(k).is_some() {
                return None;
            }
        }
    }
    let mut order: Vec<usize> = Vec::with_capacity(made.len());
    for k in within {
        let k = k?;
        if !order.contains(&k) {
            order.push(k);
        }
    }
    let of = entries_of(made);
    (order.len() == made.len()).then(|| order.iter().filter_map(|e| of.iter().position(|o| o == e).map(|k| made[k])).collect())
}

/// Which entry of its profile each of the bodies `made` is, the list an extrude keeps of the
/// bodies it made, where each entry made one (docs/fusion/FORMAT.md "Which record is which
/// lump"). Records made in one go have ids evenly apart; what an edit added stands behind
/// them as a run of its own.
fn entries_of(made: &[u64]) -> Vec<usize> {
    // every second one, then the others from the back
    let dealt = |l: Vec<usize>| l.iter().step_by(2).chain(l.iter().skip(1).step_by(2).rev()).copied().collect::<Vec<_>>();
    let rising = made.windows(2).all(|w| w[0] < w[1]);
    let step = made.windows(2).map(|w| w[1].abs_diff(w[0])).min().unwrap_or(0);
    let mut out = Vec::with_capacity(made.len());
    let mut from = 0;
    for k in 1..=made.len() {
        if k == made.len() || rising && made[k] - made[k - 1] != step {
            out.extend(dealt(dealt((from..k).rev().collect())).into_iter().rev());
            from = k;
        }
    }
    out
}

/// Whether two planes, each an origin and a unit normal, are one and look the same way.
fn one_plane(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> bool {
    let from = [0, 1, 2].map(|k| b.0[k] - a.0[k]);
    dot(a.1, b.1) >= 1.0 - 1e-9 && dot(from, a.1).abs() <= 1e-6
}

/// Why the sketch `object` a profile names is not among those read: (what, the sentence's end).
fn sketch_missing(design: &Design, shared: &Shared, component: u64, object: u64) -> (&'static str, &'static str) {
    match shared.homes.get(&object) {
        _ if design.group(object).is_empty() => ("sketch not in the file", "the file does not hold"),
        _ if design.group(object) != SKETCH => ("no sketch object", "is no sketch"),
        None if design.refs_of(object, SKETCH_FEATURE).is_empty() => ("sketch without a feature", "has no sketch feature and is of no base feature that is found"),
        None => ("sketch whose feature is not in the timeline", "has a feature the timeline does not hold"),
        Some((c, _)) if *c == component => ("sketch behind it in the timeline", "stands behind it in the timeline"),
        // one that stands before it is in the component's list ([`lent`])
        Some(_) => ("sketch of another component, not before it in the timeline", "is another component's and does not stand before it in the timeline"),
    }
}

/// A revolve's header (FORMAT.md "Revolve"): what stands in front of its bodies.
struct RevolveHeader {
    /// 4 a new body, 1 join, 2 cut, 3 intersect.
    operation: u32,
    /// The bytes behind the operation: five, four in class version 1.
    settings: Vec<u8>,
    /// The items of the second side's angle and of the first side's.
    against: Option<u64>,
    along: Option<u64>,
    /// The holder of the axis.
    axis: Option<u64>,
    /// One of the two references that are null in every revolve seen is set.
    other: bool,
    /// The holders of the profile.
    profiles: Vec<u64>,
    /// The bodies it takes in and acts on; none when the lists are not read.
    acts: Option<Acts>,
}

/// What an extrude or a revolve does to bodies (docs/fusion/FORMAT.md "The bodies an
/// extrude or a revolve acts on").
struct Acts {
    /// The records of the bodies it makes, in the order of the list.
    made: Vec<u64>,
    /// The records of the bodies it took in whole.
    used: Vec<u64>,
    /// The holders of the selections of every body it acts on.
    holders: Vec<u64>,
}

/// The lists of bodies of an extrude or a revolve, the cursor behind the list of its
/// profile's holders: the last two of the lists in front of the GUID.
fn acts(design: &Design, c: &mut Cursor) -> Option<Acts> {
    let mut lists: Vec<Vec<Option<u64>>> = Vec::new();
    loop {
        let at = c.d.get(c.p..c.p + 22)?;
        if at[..4] == 36u32.to_le_bytes() && at[4] > 1 && at[5] == 0 && at[20] == b'-' {
            break;
        }
        if lists.len() == 4 {
            return None;
        }
        let n = c.count(1)?;
        lists.push((0..n).map(|_| Some(design.reference(c)?.id())).collect::<Option<_>>()?);
    }
    c.s16()?;
    if c.take(3)? != [0, 0, 0] || lists.len() < 3 {
        return None;
    }
    let all = |l: &[Option<u64>], group: &str| l.iter().all(|r| r.is_some_and(|r| design.group(r) == group));
    let [made, used, holder] = &lists[lists.len() - 3..] else { return None };
    let known = all(made, BODY_RECORD) && all(used, BODY_RECORD) && all(holder, PROFILE);
    let ids = |l: &[Option<u64>]| l.iter().flatten().copied().collect();
    (known && lists[..lists.len() - 3].iter().all(|l| l.is_empty())).then(|| Acts { made: ids(made), used: ids(used), holders: ids(holder) })
}

fn revolve_header(design: &Design, id: u64) -> Option<RevolveHeader> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 => properties(&mut c)?,
        _ => return None,
    }
    let (operation, two) = (c.u32()?, c.u32()?);
    if two != 2 {
        return None;
    }
    let settings = c
        .take(match design.class_version(id) {
            1 => 4,
            2 => 5,
            _ => return None,
        })?
        .to_vec();
    let against = design.reference(&mut c)?.id();
    let along = design.reference(&mut c)?.id();
    let axis = design.reference(&mut c)?.id();
    let first = design.reference(&mut c)?.id();
    design.reference(&mut c)?;
    let second = design.reference(&mut c)?.id();
    let n = c.count(11)?;
    let profiles: Vec<u64> = (0..n).map(|_| design.reference(&mut c)?.id()).collect::<Option<_>>()?;
    let holders = axis.iter().chain(&profiles).all(|h| design.group(*h) == PROFILE);
    let items = against.iter().chain(&along).all(|i| design.group(*i) == ITEM);
    let acts = acts(design, &mut c);
    (holders && items).then_some(RevolveHeader { operation, settings, against, along, axis, other: first.is_some() || second.is_some(), profiles, acts })
}

/// The record of a Sweep (docs/fusion/FORMAT.md "Sweep").
struct SweepHeader {
    /// 4 a new body, 1 join, 2 cut.
    operation: u32,
    /// The three bytes behind the operation: `01 00 00` in nearly all.
    flags: [u8; 3],
    /// The three bytes in front of the vector: `01 01 01` in all that make a solid.
    solid: [u8; 3],
    /// The items of the distances against and along the path, each a share of it.
    against: Option<u64>,
    along: Option<u64>,
    /// The items of the two distances along a guide rail, of the taper and of the twist.
    others: [Option<u64>; 4],
    /// The holders of a guide surface, of the path and of a guide rail.
    surface: Option<u64>,
    path: Option<u64>,
    rail: Option<u64>,
    /// 2 the profile square to the path, 3 with a guide rail, 5 with a guide surface; 1
    /// is not proved.
    kind: u32,
    /// The holders of the profile.
    profiles: Vec<u64>,
    /// The bodies it takes in and acts on; none when the lists are not read.
    acts: Option<Acts>,
}

fn sweep_header(design: &Design, id: u64) -> Option<SweepHeader> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 => properties(&mut c)?,
        _ => return None,
    }
    let operation = c.u32()?;
    let first = c.u8()?;
    // class version 6 has a number here, 0 to 3, that says nothing about the body
    match design.class_version(id) {
        5 => {}
        6 => {
            c.u32()?;
        }
        _ => return None,
    }
    let flags = [first, c.u8()?, c.u8()?];
    let solid: [u8; 3] = c.take(3)?.try_into().ok()?;
    let _normal: [f64; 3] = f64s(&mut c)?;
    let mut next = || Some(design.reference(&mut c)?.id());
    let (against, against_rail, along, along_rail) = (next()?, next()?, next()?, next()?);
    let (surface, path, rail) = (next()?, next()?, next()?);
    next()?;
    let (taper, twist) = (next()?, next()?);
    let kind = c.u32()?;
    let n = c.count(11)?;
    let profiles: Vec<u64> = (0..n).map(|_| design.reference(&mut c)?.id()).collect::<Option<_>>()?;
    let holders = surface.iter().chain(&path).chain(&rail).chain(&profiles).all(|h| design.group(*h) == PROFILE);
    let others = [against_rail, along_rail, taper, twist];
    let items = against.iter().chain(&along).chain(others.iter().flatten()).all(|i| design.group(*i) == ITEM);
    let acts = acts(design, &mut c);
    (holders && items).then_some(SweepHeader { operation, flags, solid, against, along, others, surface, path, rail, kind, profiles, acts })
}

/// The ids the curves of a written sketch have in its tables, in their order.
fn curve_ids(sketch: &Feature) -> Vec<String> {
    let Feature::Sketch { sketch, .. } = sketch else { return Vec::new() };
    let curves = sketch["curves"].as_array().map_or(&[][..], Vec::as_slice);
    curves.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect()
}

/// The points where a path of the curves `curves` ends: where one curve ends and no
/// other. None: a closed path.
fn open_ends(curves: &[&Curve]) -> Vec<V2> {
    let ends: Vec<(usize, V2)> = curves.iter().enumerate().filter(|(_, c)| !full(&c.piece)).flat_map(|(k, c)| [(k, c.piece.at(0.0)), (k, c.piece.at(1.0))]).collect();
    let alone = |&(k, p): &(usize, V2)| !ends.iter().any(|&(other, q)| other != k && near(p, q, 1e-6));
    let closed = |k: usize| near(curves[k].piece.at(0.0), curves[k].piece.at(1.0), 1e-6);
    ends.iter().filter(|e| alone(e) && !closed(e.0)).map(|e| e.1).collect()
}

/// The curves of sketches the holder `holder` lists as a sweep's path (FORMAT.md "Sweep",
/// "The path"), in the file's order: of each its sketch object and its number there. The
/// refusal is (what, the sentence's end).
fn path_picks(design: &Design, holder: u64) -> Result<Vec<(u64, u64)>, (&'static str, &'static str)> {
    let unread = ("path not read", "has a path that is not read");
    let list = held(design, holder).filter(|l| !l.is_empty()).ok_or(unread)?;
    let mut out = Vec::with_capacity(list.len());
    for selection in list {
        match design.group(selection) {
            PLANE_SELECTION => {}
            FACES_PROFILE => return Err(("edges of a body", "runs along edges of a body")),
            _ => return Err(unread),
        }
        let (picked, _) = line_selection(design, selection).ok_or(unread)?;
        let d = design.bytes(picked);
        if design.group(picked) != SKETCH_PICK || !matches!(d.len(), 45 | 49) {
            return Err(("no sketch curve", "has a path that is no curve of a sketch"));
        }
        // the sketch and the curve's number: the last two fields
        let mut c = Cursor { d, p: d.len() - 16 };
        out.push((c.u64().ok_or(unread)?, c.u64().ok_or(unread)?));
    }
    Ok(out)
}

/// What a design's model blobs keep besides faces, under (the blob, the number of the
/// record), mm.
#[derive(Debug, Default)]
struct KeptAlone {
    /// The edges that bound no face.
    edges: HashMap<(String, usize), LoneEdge>,
    vertices: HashMap<(String, usize), [f64; 3]>,
}

/// Whether the holder `holder` lists edges of a body as a sweep's path.
fn path_of_edges(design: &Design, holder: u64) -> bool {
    held(design, holder).is_some_and(|l| !l.is_empty() && l.iter().all(|s| design.group(*s) == FACES_PROFILE))
}

/// The edge of a body the holder `holder` lists as a sweep's path, as the component's
/// model blob keeps it (FORMAT.md "Sweep", "Edges of a body"): the selection's one copy has
/// a number, the blob's list has that number at the place of the edge's record. The
/// refusal is (what, the sentence's end).
fn path_edge<'a>(design: &Design, shared: &'a Shared, component: u64, holder: u64) -> Result<&'a LoneEdge, (&'static str, &'static str)> {
    let unread = ("edge of a body not read", "runs along an edge of a body that is not read");
    let [selection] = held(design, holder).ok_or(unread)?[..] else {
        return Err(("several edges of a body", "runs along several edges of a body"));
    };
    let copy = match selection_copies(design, selection, true).ok_or(unread)?[..] {
        [] => return Err(("edge of a body not stored", "runs along an edge of a body the file keeps no copy of")),
        [copy] => copy,
        _ => return Err(("edge of a body in several pieces", "runs along an edge of a body that is kept in several pieces")),
    };
    let d = design.bytes(copy);
    let mut c = Cursor { d, p: structure::header(d, copy).ok_or(unread)?.1 };
    if design.group(copy) != FACE_COPY || c.take(2) != Some(&[0, 0]) {
        return Err(unread);
    }
    let number = c.u64().ok_or(unread)?;
    let (blob, record) = shared.kept.get_or_init(|| kept_records(design)).get(&(component, number)).ok_or(unread)?;
    shared.lone.get_or_init(|| (shared.alone)()).edges.get(&(blob.clone(), *record)).ok_or(unread)
}

/// The part of the edge `edge` a sweep runs whose profile's sketch lies in the plane
/// through `origin` with the normal `normal` (mm) and that goes the shares `against` and
/// `along` of its path: the plane (origin, x, y) of the edge's circle and the arc there
/// (its radius, the angle it starts at, the angle it turns by). Only the one form a stored
/// solid proves is taken (FORMAT.md "Sweep", "The distances"): an open arc of a circle
/// that the profile's plane crosses once, in its middle, and the same share to both
/// sides, each of the half on its side. The refusal is (code, what, the sentence's end).
fn edge_run(edge: &LoneEdge, origin: [f64; 3], normal: [f64; 3], against: f64, along: f64) -> Result<([[f64; 3]; 3], f64, f64, f64), (&'static str, &'static str, &'static str)> {
    let (EdgeCurve::Ellipse { centre, normal: axis, major, radius, ratio }, Some((from, to))) = (&edge.curve, edge.range) else {
        return Err(("sweep-path", "an edge of a body that is no arc of a circle", "runs along an edge of a body that is no arc of a circle"));
    };
    if (ratio - 1.0).abs() > 1e-12 || *radius < 1e-6 {
        return Err(("sweep-path", "an edge of a body that is no arc of a circle", "runs along an edge of a body that is no arc of a circle"));
    }
    // an edge that runs against its curve is the same arc
    let (from, turn) = (from.min(to), (to - from).abs());
    if !(turn > 1e-9 && turn < TAU - 1e-9) {
        return Err(("sweep-extent", "along a closed edge of a body", "runs along a closed edge of a body, which is not read yet"));
    }
    // where the circle meets the profile's plane: a cos t + b sin t + c = 0
    let minor = cross(*axis, *major);
    let (a, b) = (radius * dot(*major, normal), radius * dot(minor, normal));
    let c = dot([0, 1, 2].map(|k| centre[k] - origin[k]), normal);
    let long = a.hypot(b);
    let apart = ("sweep-extent", "along an edge of a body the profile is not on", "runs along an edge of a body that does not cross its profile's plane once");
    if long < 1e-9 || c.abs() > long - 1e-9 {
        return Err(apart);
    }
    let (mid, off) = (b.atan2(a), (-c / long).acos());
    // each crossing as an angle from the arc's start, within one turn
    let crossings: Vec<f64> = [mid + off, mid - off].iter().map(|t| (t - from).rem_euclid(TAU)).filter(|t| *t <= turn + 1e-9 || *t >= TAU - 1e-9).collect();
    let [at] = crossings[..] else { return Err(apart) };
    if (at - turn / 2.0).abs() > 1e-6 {
        return Err(("sweep-extent", "along an edge of a body from a profile not in its middle", "runs along an edge of a body from a profile that is not in its middle, which is not read yet"));
    }
    if (against - along).abs() > 1e-9 || !(against > 1e-9 && against <= 1.0 + 1e-9) {
        return Err(("sweep-extent", "along an edge of a body, two shares", "runs two different shares of an edge of a body, which is not read yet"));
    }
    let half = turn / 2.0;
    Ok(([*centre, *major, minor], *radius, from + half * (1.0 - against), half * (against + along)))
}

/// How far a sweep runs, from the shares of its path it goes against and along it: the
/// whole path when one is 1 and the other 0 on an open path that has an end in the
/// profile's plane (`at_end`), the one form the stored solids prove (FORMAT.md "Sweep",
/// "The distances"). The refusal's what.
fn whole_path(against: f64, along: f64, closed: bool, at_end: bool) -> Result<(), &'static str> {
    let is = |v: f64, to: f64| (v - to).abs() <= 1e-9;
    match () {
        _ if is(against, 1.0) && is(along, 1.0) => Err("both ways"),
        _ if !(is(against, 1.0) && is(along, 0.0) || is(against, 0.0) && is(along, 1.0)) => Err("a part of the path"),
        _ if closed => Err("a closed path"),
        _ if at_end => Ok(()),
        _ => Err("one way from a profile that is at no end of the path"),
    }
}

/// The record of a Box or a Cylinder (docs/fusion/FORMAT.md "Box and Cylinder").
struct PrimitiveRecord {
    /// 4 a new body, 1 join, 2 cut.
    operation: u32,
    /// A box's items: its three lengths, then its two offsets; a cylinder's: its diameter
    /// and its height.
    items: Vec<Option<u64>>,
    /// The placement of the plane it was drawn on; none: its own place is the component's.
    placement: Option<u64>,
    /// Its own place on that plane, by rows; none stored: the identity.
    matrix: Option<[f64; 16]>,
    /// The bodies it takes in and acts on; none when the lists are not read.
    acts: Option<Acts>,
}

fn primitive_record(design: &Design, id: u64) -> Option<PrimitiveRecord> {
    if design.class_version(id) != 0 {
        return None;
    }
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 => properties(&mut c)?,
        _ => return None,
    }
    if c.u8()? != 1 {
        return None;
    }
    let operation = c.u32()?;
    if c.u8()? != 1 {
        return None;
    }
    // what it is drawn by, its sizes, its plane and a box's offsets on it
    design.reference(&mut c)?;
    let is_box = design.group(id) == BOX;
    let mut items = Vec::with_capacity(5);
    for _ in 0..if is_box { 3 } else { 2 } {
        items.push(design.reference(&mut c)?.id());
    }
    let placement = design.reference(&mut c)?.id();
    if is_box {
        for _ in 0..2 {
            items.push(design.reference(&mut c)?.id());
        }
    }
    let matrix = match c.u8()? {
        0 => Some(f64s::<16>(&mut c)?),
        1 => None,
        _ => return None,
    };
    let placed = placement.is_none_or(|p| design.group(p) == PLACEMENT);
    let acts = acts(design, &mut c);
    (placed && items.iter().flatten().all(|i| design.group(*i) == ITEM)).then_some(PrimitiveRecord { operation, items, placement, matrix, acts })
}

/// The frame a box or a cylinder stands in: the plane it stands on (`plane`, [`placement`])
/// by its own place `own` on it, both by rows. Its origin in mm and its three axes; none when they are no
/// right-handed unit axes.
fn primitive_frame(plane: &[f64; 16], own: &[f64; 16]) -> Option<([f64; 3], [[f64; 3]; 3])> {
    let at = |row: usize, column: usize| (0..4).map(|k| plane[4 * row + k] * own[4 * k + column]).sum::<f64>();
    let axes = [0, 1, 2].map(|column| [0, 1, 2].map(|row| at(row, column)));
    let unit = (0..3).all(|a| (0..3).all(|b| (dot(axes[a], axes[b]) - f64::from(a == b)).abs() < 1e-9));
    let right = dot(cross(axes[0], axes[1]), axes[2]) > 0.0;
    (unit && right && own[12..] == [0.0, 0.0, 0.0, 1.0]).then(|| ([0, 1, 2].map(|row| at(row, 3) * MM), axes))
}

/// The component's axis each of the axes `axes` runs along, and whether against it; none
/// when one is parallel to none of them.
fn along_axes(axes: &[[f64; 3]; 3]) -> Option<[(usize, bool); 3]> {
    let mut out = [(0, false); 3];
    for (axis, o) in axes.iter().zip(&mut out) {
        let k = (0..3).find(|k| (axis[*k].abs() - 1.0).abs() < 1e-9)?;
        if (0..3).any(|j| j != k && axis[j].abs() > 1e-9) {
            return None;
        }
        *o = (k, axis[k] < 0.0);
    }
    Some(out)
}

/// A box or a cylinder of the history whose sizes are still to be written.
struct Standing<'p> {
    /// Its place among the features, and whether the sketch in front of it is its outline.
    place: usize,
    outline: bool,
    /// Its lengths (a box's three, or a cylinder's diameter and height).
    sizes: Vec<&'p Parameter>,
    /// A box's offsets by the axis of its frame.
    offsets: Vec<(usize, &'p Parameter)>,
    /// The component's axes its own run along.
    along: [(usize, bool); 3],
}

/// The outline of a box that stands turned: a rectangle from the fixed origin whose two
/// lengths (mm) follow the parameters named with them.
fn box_outline(sizes: [(f64, Option<&str>); 2]) -> Value {
    let [x, y] = [num(sizes[0].0), num(sizes[1].0)];
    let mut points = vec![json!({ "id": "origin", "pos": [0.0, 0.0], "fixed": true })];
    for (k, pos) in [[x, 0.0], [x, y], [0.0, y]].into_iter().enumerate() {
        points.push(json!({ "id": format!("p{}", k + 1), "pos": pos, "fixed": false }));
    }
    let curves: Vec<Value> = (0..4).map(|a| json!({ "type": "line", "a": a, "b": (a + 1) % 4, "id": format!("l{}", a + 1), "construction": false })).collect();
    let mut constraints: Vec<Value> =
        (0..4).map(|l| json!({ "type": if l % 2 == 0 { "horizontal" } else { "vertical" }, "l": l, "id": format!("k{}", l + 1) })).collect();
    for (l, (value, param)) in [x, y].into_iter().zip(sizes.map(|s| s.1)).enumerate() {
        let mut length = json!({ "type": "length", "l": l, "value": value, "id": format!("k{}", l + 5) });
        if let Some(param) = param {
            length["param"] = json!(param);
        }
        constraints.push(length);
    }
    json!({ "points": points, "curves": curves, "constraints": constraints })
}

/// How far a revolve turns (docs/fusion/MAPPING.md "History", "Revolve").
#[derive(Debug, Clone, Copy, PartialEq)]
enum Turn {
    /// By AlongAngle.
    One,
    /// By AlongAngle to each side of the sketch.
    Symmetric,
    /// By AlongAngle to one side, by AgainstAngle to the other.
    Two,
}

/// What the settings of a revolve make of its AlongAngle and its AgainstAngle (radians).
/// The refusal is (code, what, the sentence's end).
fn turn(settings: &[u8], along: f64, against: Option<f64>) -> Result<Turn, (&'static str, &'static str, &'static str)> {
    let full = |a: f64| (a - TAU).abs() <= 1e-9;
    let unknown = ("revolve-kind", "a setting not known", "has a setting that is not understood");
    let sides = match settings {
        [0, 1, 1, 0, 0] | [1, 1, 1, 0, 0] | [0, 0, 1, 0, 0] | [0, 1, 0, 0] => Turn::One,
        [0, 1, 1, 1, 0] => Turn::Symmetric,
        [0, 1, 1, 0, 1] => Turn::Two,
        [_, _, 0, _, _] | [_, 0, _, _] => return Err(("revolve-kind", "a surface body", "has the setting of a surface body")),
        _ => return Err(unknown),
    };
    let no_angle = ("revolve-extent", "no angle", "has no angle or more than a full turn");
    if along.abs() < 1e-9 || along.abs() > TAU + 1e-9 {
        return Err(no_angle);
    }
    match (sides, against) {
        (Turn::One, None) => {
            // seen in full turns only: what these settings do to an angle is not known
            if (settings[0] == 1 || settings.len() == 5 && settings[1] == 0) && !full(along.abs()) {
                return Err(unknown);
            }
            Ok(Turn::One)
        }
        (Turn::One, Some(_)) => Err(("revolve-extent", "a second angle its settings do not name", "has an angle to the second side that its settings do not name")),
        (_, None) => Err(("revolve-extent", "angle not read", "has no angle to the second side")),
        (_, Some(against)) if along < 0.0 || against < 0.0 => Err(("revolve-extent", "a negative angle with a second side", "has a negative angle and turns to both sides")),
        (Turn::Symmetric, Some(against)) if (along - against).abs() > 1e-9 => {
            Err(("revolve-extent", "symmetric, two angles", "is symmetric and has two different angles"))
        }
        // a full turn to each side is one full turn
        (Turn::Symmetric, _) if full(along) => Ok(Turn::One),
        (_, Some(against)) if against < 1e-9 => Err(no_angle),
        (_, Some(against)) if along + against > TAU + 1e-9 => Err(("revolve-extent", "more than a full turn", "turns to both sides by more than a full turn")),
        (sides, _) => Ok(sides),
    }
}

/// What the selection `id` of class `5A1BF548` picks and its copy of that line (FORMAT.md
/// "Revolve", "The axis"): a line of a sketch, which may be without a copy, or an axis.
fn line_selection(design: &Design, id: u64) -> Option<(u64, Option<u64>)> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    let picked = design.reference(&mut c)?.id()?;
    if c.u32()? != 1 {
        return None;
    }
    c.s16()?;
    c.s16()?;
    let (two, flag, copies) = (c.u32()?, c.u32()?, c.u32()?);
    if two != 2 || flag > 1 {
        return None;
    }
    match copies {
        0 => Some((picked, None)),
        1 => Some((picked, Some(design.reference(&mut c)?.id()?))),
        _ => None,
    }
}

/// The line of a sketch the pick `id` of class `E2CEFD18` names, through the sketch's frame:
/// its start and its vector, cm, in the coordinates of the sketch's component.
fn picked_line(design: &Design, id: u64) -> Option<([f64; 3], [f64; 3])> {
    let d = design.bytes(id);
    if design.group(id) != SKETCH_PICK || !matches!(d.len(), 45 | 49) {
        return None;
    }
    // the sketch and the line's number: the last two fields
    let mut c = Cursor { d, p: d.len() - 16 };
    let (sketch, number) = (c.u64()?, c.u64()?);
    let named = |l: &u64| attribute(design.bytes(*l), b"crv_primary_id") == Some(number) && design.owner(*l) == Some(sketch);
    let lines: Vec<u64> = design.of(LINE).into_iter().filter(named).collect();
    let [line] = lines[..] else { return None };
    let Ok(Some(Curve { piece: Piece::Line(a, b), .. })) = curve(design, line) else { return None };
    let frame = sketch_frame(design, sketch)?;
    let start = carried(&frame, [a[0] / MM, a[1] / MM, 0.0]);
    Some((start, turned(&frame, [(b[0] - a[0]) / MM, (b[1] - a[1]) / MM, 0.0])))
}

/// The line the holder `holder` names alone as a revolve's axis: a point of it (its start
/// where it has one) and its vector, cm, in the coordinates of the component it was picked
/// in. `stored` gives the tagged faces of the design's model blobs, asked for when it is
/// the axis of a face. The refusal is (what, the sentence's end).
fn axis_line<'a>(design: &Design, holder: u64, stored: &dyn Fn() -> &'a [StoredFace]) -> Result<([f64; 3], [f64; 3]), (&'static str, &'static str)> {
    let unread = ("axis not read", "has an axis that is not read");
    let list = held(design, holder).ok_or(unread)?;
    let [selection] = list[..] else { return Err(unread) };
    let copy = match design.group(selection) {
        PLANE_SELECTION => match line_selection(design, selection).ok_or(unread)? {
            (_, Some(copy)) => copy,
            (picked, None) => return picked_line(design, picked).ok_or(("sketch line not found", "turns about a sketch line that is not found")),
        },
        FACES_PROFILE => {
            // a face is told by its tags: its copies hold no geometry, however many there are
            if let [recipe] = design.refs_of(selection, RECIPE)[..] {
                if let Some(tags) = recipe_whole_face(design, recipe) {
                    return tagged_axis(stored(), &tags);
                }
            }
            selection_copy(design, selection, true).ok_or(unread)?
        }
        _ => return Err(unread),
    };
    match design.group(copy) {
        STRAIGHT_EDGE => {}
        "C46D3EEB" => return Err(("the axis of a face: face not read", "turns about the axis of a face whose tags are not read")),
        _ => return Err(("no straight line", "has an axis that is no straight line")),
    }
    let e = design.bytes(copy);
    let read = || {
        let (_, p) = structure::header(e, copy)?;
        let mut c = Cursor { d: e, p };
        if c.take(2)? != [0, 0] {
            return None;
        }
        let v: [f64; 6] = f64s(&mut c)?;
        if e.get(c.p) == Some(&0) {
            // an edge or an axis: what it is a copy of, when the file says it
            if c.take(4)? != [0, 0, 0, 1] {
                return None;
            }
            design.reference(&mut c)?;
        } else {
            // a line of a sketch: its two ends, the sketch's placement unless the byte
            // says it has none, and its points
            design.reference(&mut c)?;
            if c.u8()? != 0 {
                return None;
            }
            design.reference(&mut c)?;
            match c.u8()? {
                0 => {
                    c.take(128)?;
                }
                1 => {}
                _ => return None,
            }
            design.reference(&mut c)?;
        }
        (c.p == e.len()).then_some(([v[0], v[1], v[2]], [v[3], v[4], v[5]]))
    };
    read().ok_or(unread)
}

/// An extrude's header (FORMAT.md "Extrude"): what stands in front of its profile.
struct ExtrudeHeader {
    /// 4 a new body, 1 join, 2 cut, 3 not proved.
    operation: u32,
    /// 1 one side, 2 two sides, 3 symmetric.
    sides: u32,
    /// Where it starts: 0 its profile's plane, 1 an offset from it, 2 an object.
    start: u32,
    direction: [f64; 3],
    /// An extent that is no distance runs against `direction`.
    against_direction: bool,
    /// The items of the start offset, the second side's distance and the first side's.
    offset: Option<u64>,
    against: Option<u64>,
    along: Option<u64>,
    taper: Option<u64>,
    /// The first side's extent: 1 a distance, 2 to an object, 4 all.
    extent: u32,
    /// The holders of the object it starts from and of those its first and its second side
    /// go to.
    start_object: Option<u64>,
    to_object: Option<u64>,
    second_object: Option<u64>,
    /// The item of the first side's offset from its object; `None`: not read.
    to_offset: Option<Option<u64>>,
    /// A symmetric extrude's measure: 1 the distance is the whole length, 2 each side's;
    /// none when the fields behind the extent are not read.
    measure: Option<u32>,
    /// The second side's extent, as the first's; `None`: not read.
    second_extent: Option<u32>,
    /// The item of the second side's offset from its object.
    second_offset: Option<u64>,
    /// The item of the second side's taper angle: the first's again when symmetric.
    second_taper: Option<u64>,
    /// The bodies it takes in and acts on; none when the lists are not read.
    acts: Option<Acts>,
    /// A thin extrude's wall: where it lies by the curves (0, 1 or 2 seen) and the items of
    /// its thickness and of a second one. None: not thin, or the fields are not read.
    thin: Option<(u8, Option<u64>, Option<u64>)>,
}

/// Steps over the named values an extrude's header begins with (FORMAT.md "Extrude", "The
/// named values"): the colour and the name a circuit board's extrude gives its body, and
/// what it is. None of them changes the solid. A value of a type not seen is not stepped
/// over: its length is not known.
fn properties(c: &mut Cursor) -> Option<()> {
    for _ in 0..c.count(8)? {
        c.s8()?;
        match c.s8()?.as_str() {
            "IntrinsicMetaTypebool" => {
                c.u8()?;
            }
            "IntrinsicMetaTypeIString" => {
                c.s16()?;
            }
            // a colour: four f32, then the appearance it is shown with
            "EA46307F-1FD6-4B11-9C97-353B74F5E413" => {
                c.take(16)?;
                if (c.u8()?, c.u32()?, c.u8()?) != (0, 1, 0) {
                    return None;
                }
                for _ in 0..4 {
                    c.s16()?;
                }
                c.take(4)?;
            }
            _ => return None,
        }
    }
    Some(())
}

fn extrude_header(design: &Design, id: u64) -> Option<ExtrudeHeader> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 => properties(&mut c)?,
        _ => return None,
    }
    // the object it starts from, when it starts from one
    let start_object = design.reference(&mut c)?.id();
    c.take(match design.class_version(id) {
        5 => 0,
        6 | 7 => 1,
        8 => 2,
        _ => return None,
    })?;
    let (operation, sides, kind) = (c.u32()?, c.u32()?, c.u32()?);
    if !(1..=4).contains(&operation) || !(1..=3).contains(&sides) || kind > 2 {
        return None;
    }
    let against_direction = match c.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    c.u8()?;
    let start = c.u32()?;
    let direction: [f64; 3] = f64s(&mut c)?;
    if start > 2 || (direction.iter().map(|x| x * x).sum::<f64>() - 1.0).abs() > 1e-9 {
        return None;
    }
    let item = |c: &mut Cursor| -> Option<Option<u64>> {
        let to = design.reference(c)?.id();
        to.is_none_or(|to| design.group(to) == ITEM).then_some(to)
    };
    let (offset, against, along) = (item(&mut c)?, item(&mut c)?, item(&mut c)?);
    design.reference(&mut c)?;
    // the object the second side goes to
    let second_object = design.reference(&mut c)?.id();
    let taper = item(&mut c)?;
    // the object the first side goes to
    let to_object = design.reference(&mut c)?.id();
    let extent = c.u32()?;
    if ![1, 2, 4].contains(&extent) {
        return None;
    }
    let (mut to_offset, mut second_extent, mut second_offset, mut second_taper) = (None, None, None, None);
    let measure = (|| {
        // the first side's offset from its object, 8 bytes, the second side's extent
        to_offset = Some(item(&mut c)?);
        c.take(8)?;
        second_extent = Some(c.u32()?);
        // whether the second side is turned, its offset from its object, 4 bytes
        if c.u8()? > 1 {
            return None;
        }
        second_offset = item(&mut c)?;
        c.take(4)?;
        second_taper = item(&mut c)?;
        c.u8()?;
        c.u32()
    })();
    let mut thin = None;
    let acts = measure.and_then(|_| {
        if design.class_version(id) >= 7 {
            // whether it is thin and where its wall lies, 3 bytes, the items of the wall's
            // thickness, 4 bytes
            match (c.u8()?, c.u8()?) {
                (1, wall) => {
                    c.take(3)?;
                    thin = Some((wall, item(&mut c)?, item(&mut c)?));
                    c.take(4)?;
                }
                _ => {
                    c.take(9)?;
                }
            }
        }
        // the holders of the profile, then the bodies
        for _ in 0..c.count(1)? {
            design.reference(&mut c)?;
        }
        acts(design, &mut c)
    });
    Some(ExtrudeHeader { operation, sides, start, direction, against_direction, offset, against, along, taper, extent, measure, second_extent, second_offset, second_taper, start_object, to_object, second_object, to_offset, acts, thin })
}

/// What an extrude has besides a first side's length: whether it has a second side, whether
/// that goes through all, and the parameters of both by the name of their place.
#[derive(Default)]
struct MoreSides<'a> {
    two: bool,
    second_all: bool,
    /// One of its angles is not 0.
    tapered: bool,
    values: Vec<(&'static str, &'a Parameter)>,
}

/// The side an extrude with no face at its end runs to, by its sign: a distance's own, without
/// one the header's byte P; `two` sides keep their signs. The header's direction has no say
/// (docs/fusion/FORMAT.md "An extrude runs along its sketch's normal").
fn side(h: &ExtrudeHeader, two: bool, distance: Option<f64>) -> f64 {
    match distance {
        _ if two => 1.0,
        Some(d) => d,
        None if h.against_direction => -1.0,
        None => 1.0,
    }
}

/// The second side and the taper angles of the extrude with the header `h`
/// (docs/fusion/MAPPING.md "History", "Two sides" and "Taper angles"), or why not: the
/// refusal's code, its detail and what the extrude "has" or "is". `at` gives the parameter
/// of an item by its role.
fn more_sides<'a>(h: &ExtrudeHeader, at: impl Fn(Option<u64>, &str) -> Result<Option<&'a Parameter>, Refusal>, me: impl Fn(&str) -> String) -> Result<MoreSides<'a>, Refusal> {
    let no = |code: &'static str, what: &str, why: &str| Err(refusal(code, what, me(why)));
    let flat = |p: &Option<&Parameter>| p.is_none_or(|p| p.value.abs() <= 1e-12);
    let taper = at(h.taper, "TaperAngle")?;
    let mut out = MoreSides { two: h.sides == 2, ..MoreSides::default() };
    if !out.two {
        if h.sides == 3 && h.second_taper.is_some() && h.second_taper != h.taper {
            return no("extrude-taper", "symmetric, two angles", "is symmetric and has a taper angle for each side");
        }
        out.values.extend(taper.filter(|_| !flat(&taper)).map(|t| ("taper", t)));
        return Ok(out);
    }
    let Some(second_extent) = h.second_extent.filter(|e| [1, 2, 4].contains(e) && h.measure.is_some()) else {
        return no("extrude-sides", "two sides: second side not read", "is of two sides and its second side is not read");
    };
    out.second_all = second_extent == 4;
    let first = at(h.along, "AlongDistance")?;
    let second = at(h.against, "AgainstDistance")?;
    let Some(second_taper) = at(h.second_taper, "Side2TaperAngle")? else {
        return no("extrude-extent", "parameters", "is of two sides and has no second taper angle");
    };
    if second.is_some() != (second_extent == 1) {
        return no("extrude-extent", "parameters", "has other parameters than its second side's extent asks for");
    }
    // an extent without a distance that runs the other way: which of the two sides is meant
    // is not proved, and all the same when both go through all. An end at an object is where
    // the object is, whatever the byte says
    if (h.extent == 2 && out.second_all) || (h.extent == 4 && second_extent == 2) {
        return no("extrude-sides", "two sides, to an object and through all", "is of two sides, one to an object and one through all");
    }
    if h.against_direction && h.extent != 2 && !(h.extent == 4 && out.second_all) {
        return no("extrude-sides", "two sides, turned", "is of two sides and turned against its direction");
    }
    let tapered = !flat(&taper) || !flat(&Some(second_taper));
    out.tapered = tapered;
    if let (Some(a), Some(b)) = (first, second) {
        if (a.value + b.value).abs() * MM < 1e-7 {
            return no("extrude-extent", "no length", "has two sides that end in one plane");
        }
        // SolidCraft has no taper there
        if tapered && a.value * b.value < 0.0 {
            return no("extrude-taper", "two sides that end on one side of the start", "has a taper angle and two sides that end on one side of its start");
        }
    }
    // nor on a second side through all
    if tapered && out.second_all {
        return no("extrude-taper", "second side through all", "has a taper angle and a second side through all");
    }
    out.values.extend(first.map(|p| ("distance", p)));
    out.values.extend(second.map(|p| ("distance2", p)));
    if tapered {
        out.values.extend(taper.map(|p| ("taper", p)));
        out.values.push(("taper2", second_taper));
    }
    Ok(out)
}

/// The tags of the face the recipe `id` names (docs/fusion/FORMAT.md "The face a selection
/// names"): its first entry, when the recipe is a face's and laid out as read.
fn recipe_face(design: &Design, id: u64) -> Option<Vec<(String, Vec<i32>)>> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    recipe_tags(d, p)
}

/// The tags of the face the recipe `id` of a Mirror's plane names: a recipe
/// `face_recipe_data` of one entry, the face's tags (docs/fusion/FORMAT.md "Mirror").
fn recipe_whole_face(design: &Design, id: u64) -> Option<Vec<(String, Vec<i32>)>> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    whole_face_tags(d, p)
}

fn whole_face_tags(d: &[u8], p: usize) -> Option<Vec<(String, Vec<i32>)>> {
    let (entries, name) = recipe_entries(d, p)?;
    let [entry] = &entries[..] else { return None };
    (name == "face_recipe_data" && !entry.is_empty()).then(|| entry.clone())
}

fn recipe_tags(d: &[u8], p: usize) -> Option<Vec<(String, Vec<i32>)>> {
    let (entries, name) = recipe_entries(d, p)?;
    entries.into_iter().next().filter(|f| name == "bounded_face_recipe_data" && !f.is_empty())
}

/// Whether the recipe `id` is not one that is read and names something else than a face, as a
/// vertex's does.
fn is_face_recipe(design: &Design, id: u64) -> bool {
    let d = design.bytes(id);
    structure::header(d, id).and_then(|(_, p)| recipe_entries(d, p)).is_none_or(|(_, name)| name == "bounded_face_recipe_data")
}

/// The tags of a face, each a text and its ids.
type Tags = Vec<(String, Vec<i32>)>;

/// The entries of the recipe whose content starts at `p` of `d`, and its name.
fn recipe_entries(d: &[u8], p: usize) -> Option<(Vec<Tags>, String)> {
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    c.take(8)?;
    let count = c.count(4)?;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let mut entry = Vec::new();
        for _ in 0..c.count(16)? {
            let text = c.s8()?;
            if text.is_empty() || !text.bytes().all(|b| b.is_ascii_graphic()) {
                return None;
            }
            c.u32()?;
            let numbers = c.count(4)?;
            let numbers = (0..numbers).map(|_| c.u32().map(|n| n as i32)).collect::<Option<Vec<i32>>>()?;
            if c.u32()? != 0 {
                return None;
            }
            entry.push((text, numbers));
        }
        entries.push(entry);
    }
    // a second list: entries whose tags have no text
    for _ in 0..c.count(4)? {
        for _ in 0..c.count(16)? {
            if c.u32()? != 0 || c.u32()? != 0 {
                return None;
            }
            let ids = c.count(4)?;
            c.take(4 * ids)?;
            if c.u32()? != 0 {
                return None;
            }
        }
    }
    let name = c.s8()?.to_string();
    Some((entries, name))
}

/// The plane of the stored faces that carry exactly the tags `tags`, as (a point in mm, the
/// unit normal), or (what, the sentence's end) when they do not give one plane.
fn tagged_plane(faces: &[StoredFace], tags: &[(String, Vec<i32>)]) -> Result<([f64; 3], [f64; 3]), (&'static str, &'static str)> {
    let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
    let mut found: Option<([f64; 3], [f64; 3])> = None;
    for face in faces.iter().filter(|f| same(&f.face.tags)) {
        let Some(Surface::Plane { origin, normal, .. }) = &face.face.surface else {
            return Err(("face not planar", "names a face that is not planar"));
        };
        match found {
            None => found = Some((*origin, *normal)),
            Some((o, n)) => {
                let off = dot([origin[0] - o[0], origin[1] - o[1], origin[2] - o[2]], n);
                if (dot(n, *normal).abs() - 1.0).abs() > 1e-9 || off.abs() > 1e-6 {
                    return Err(("face stored in several places", "names a face the design stores in several places"));
                }
            }
        }
    }
    found.ok_or(("face not stored", "names a face the design stores no copy of"))
}

/// The axis of the stored cylinders that carry exactly the tags `tags`, as (a point in cm,
/// the unit direction), or (what, the sentence's end) when they do not give one line.
fn tagged_axis(faces: &[StoredFace], tags: &[(String, Vec<i32>)]) -> Result<([f64; 3], [f64; 3]), (&'static str, &'static str)> {
    let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
    let mut found: Option<([f64; 3], [f64; 3])> = None;
    for face in faces.iter().filter(|f| same(&f.face.tags)) {
        let (centre, axis) = match &face.face.surface {
            Some(Surface::Cone { centre, axis, ratio, sine, .. }) if *sine == 0.0 && *ratio == 1.0 => (*centre, *axis),
            _ => return Err(("the axis of a face: no cylinder", "turns about the axis of a face that is no cylinder")),
        };
        match found {
            None => found = Some((centre, axis)),
            Some((o, a)) => {
                let off = cross([centre[0] - o[0], centre[1] - o[1], centre[2] - o[2]], a);
                if (dot(a, axis).abs() - 1.0).abs() > 1e-9 || dot(off, off).sqrt() > 1e-6 {
                    return Err(("the axis of a face: stored in several places", "turns about the axis of a face the design stores in several places"));
                }
            }
        }
    }
    let (centre, axis) = found.ok_or(("the axis of a face: face not stored", "turns about the axis of a face the design stores no copy of"))?;
    Ok((centre.map(|c| c / MM), axis))
}

/// A face of the design's model blobs that carries tags.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredFace {
    pub face: TaggedFace,
    /// The outward normal is the surface's (or its opposite).
    pub forward: bool,
    /// The edges around it when they bound no other face of the blob: a body of this one
    /// face, the copy kept of a face that was picked. None for a face of a larger body and
    /// where the edges are not told.
    pub alone: Option<Vec<NamedEdge>>,
    /// The edges around a cylinder, whatever else they bound: where along its axis the
    /// face lies. None for other faces and where the edges are not told.
    pub around: Option<Vec<NamedEdge>>,
    /// Of a face that stands alone, the middle of each edge it ends at, mm (no seam, no tip of
    /// a cone). None where one of them does not read.
    pub borders: Option<Vec<[f64; 3]>>,
    /// Of the same edges, the points along each from end to end, mm, in the direction the
    /// face's loop runs: seen against its outward normal the face is on their left.
    pub outline: Option<Vec<Vec<[f64; 3]>>>,
    /// Its blob, and the number of its record there.
    pub record: Option<(Rc<str>, usize)>,
}

/// The edges around a face, and the points along each where they are told.
type Edges<'a> = (&'a [NamedEdge], Option<&'a [Vec<[f64; 3]>]>);

impl StoredFace {
    /// The edges of a face that stands alone.
    fn edges(&self) -> Edges<'_> {
        (self.alone.as_deref().unwrap_or_default(), self.outline.as_deref())
    }
}

/// The tables of the sketch of an extrude of faces: nothing but a link for each face, `j1`,
/// `j2`, ..., that projects the planar face at that point of `at` (the component's
/// coordinates, mm). SolidCraft finds each face by its point, whatever the body's name, and
/// draws its outline when it builds the sketch (docs/WORKING-NOTES.md "An extrude of a
/// face").
fn face_sketch(at: &[[f64; 3]]) -> Value {
    let link = |(k, at): (usize, &[f64; 3])| json!({ "id": format!("j{}", k + 1), "kind": "project", "source": { "type": "face", "at": at, "body": "" } });
    json!({
        "points": [{ "id": "origin", "pos": [0.0, 0.0], "fixed": true }], "curves": [], "constraints": [],
        "links": at.iter().enumerate().map(link).collect::<Vec<_>>(),
    })
}

/// The ids of the links of the sketch `sketch` of an extrude of faces ([`face_sketch`]).
fn face_links(sketch: Option<&Feature>) -> Vec<Value> {
    match sketch {
        Some(Feature::Sketch { sketch, .. }) => sketch["links"].as_array().into_iter().flatten().map(|l| l["id"].clone()).collect(),
        _ => Vec::new(),
    }
}

/// A plane (origin, x axis, y axis) through `at` whose normal x × y is the unit vector `normal`.
fn face_plane(at: [f64; 3], normal: [f64; 3]) -> [[f64; 3]; 3] {
    let least = (0..3).min_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs())).unwrap_or(0);
    let mut axis = [0.0; 3];
    axis[least] = 1.0;
    let x = cross(normal, axis);
    let long = dot(x, x).sqrt();
    let x = x.map(|c| c / long);
    [at, x, cross(normal, x)]
}

/// A face picked as a profile: (a point inside it, its outward unit normal), mm.
type Picked = ([f64; 3], [f64; 3]);

/// The face the selection `selection` of a profile names: the one its copy's number leads
/// to, else the one planar copy the design keeps alone under its tags (docs/fusion/FORMAT.md
/// "A profile of faces"); else (what, the sentence's end).
fn picked_face(design: &Design, shared: &Shared, component: u64, selection: u64) -> Result<Picked, (&'static str, &'static str)> {
    let [recipe] = design.refs_of(selection, RECIPE)[..] else {
        return Err(("face not read", "is a face whose recipe is not found"));
    };
    let Some(tags) = recipe_face(design, recipe) else {
        return Err(("face not read", "is a face whose recipe is not read"));
    };
    let tags = [tags];
    match copies_of(design, shared, component, &[selection], &tags).as_deref() {
        Some([face]) => face_point(face),
        _ => kept_face(shared.stored.get_or_init(|| (shared.faces)()), &tags[0]),
    }
}

/// The faces the selections `selections` of one profile name: a point inside each and the
/// outward normal they share, when all lie in one plane, facing one way. Each is the face its
/// copy's number leads to; where that is not told for all, the design has to keep for each set
/// of tags as many planar copies alone as selections name it (which is whose does not matter
/// then) (docs/fusion/FORMAT.md "A profile of faces", "Several faces"); else (what, the
/// sentence's end).
fn picked_faces(design: &Design, shared: &Shared, component: u64, selections: &[u64]) -> Result<(Vec<[f64; 3]>, [f64; 3]), (&'static str, &'static str)> {
    let mut picks = Vec::with_capacity(selections.len());
    for s in selections {
        let [recipe] = design.refs_of(*s, RECIPE)[..] else {
            return Err(("several faces: face not read", "is several faces, one with a recipe that is not found"));
        };
        picks.push(recipe_face(design, recipe).ok_or(("several faces: face not read", "is several faces, one with a recipe that is not read"))?);
    }
    match copies_of(design, shared, component, selections, &picks) {
        Some(copies) if copies.len() == selections.len() => faces_plane(&each_once(copies)),
        _ => kept_faces(shared.stored.get_or_init(|| (shared.faces)()), &picks),
    }
}

/// The faces `faces` without those that are another of them kept twice: the same middles of
/// the same edges.
fn each_once<'a>(faces: impl IntoIterator<Item = &'a StoredFace>) -> Vec<&'a StoredFace> {
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    let twice = |a: &StoredFace, b: &StoredFace| match (&a.borders, &b.borders) {
        (Some(a), Some(b)) => !a.is_empty() && a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(p, q))),
        _ => false,
    };
    let mut kept: Vec<&StoredFace> = Vec::new();
    for face in faces {
        if !kept.iter().any(|k| twice(k, face)) {
            kept.push(face);
        }
    }
    kept
}

/// As [`picked_faces`], of the stored faces `faces` by the tags `picks` of each selection.
fn kept_faces(faces: &[StoredFace], picks: &[Vec<(String, Vec<i32>)>]) -> Result<(Vec<[f64; 3]>, [f64; 3]), (&'static str, &'static str)> {
    let same = |a: &[(String, Vec<i32>)], b: &[(String, Vec<i32>)]| a.len() == b.len() && a.iter().all(|t| b.contains(t));
    let mut all: Vec<&StoredFace> = Vec::new();
    for (k, tags) in picks.iter().enumerate() {
        if picks[..k].iter().any(|p| same(p, tags)) {
            continue;
        }
        let stored: Vec<&StoredFace> = faces.iter().filter(|f| same(&f.face.tags, tags)).collect();
        if stored.is_empty() {
            return Err(("several faces: face not stored", "is several faces, one of which the design stores no copy of"));
        }
        let kept = each_once(stored.into_iter().filter(|f| f.alone.is_some()));
        match kept.len().cmp(&picks.iter().filter(|p| same(p, tags)).count()) {
            _ if kept.is_empty() => return Err(("several faces: no copy of a face alone", "is several faces, one of which the design keeps no copy of as it was picked")),
            std::cmp::Ordering::Less => return Err(("several faces: fewer copies than faces", "is several faces of one name the design keeps fewer copies of")),
            std::cmp::Ordering::Greater => return Err(("several faces: several copies of a face", "is several faces, one of which the design keeps several copies of")),
            std::cmp::Ordering::Equal => {}
        }
        all.extend(kept);
    }
    faces_plane(&all)
}

/// A point inside each of the faces `faces` of one profile and the outward normal they share.
fn faces_plane(faces: &[&StoredFace]) -> Result<(Vec<[f64; 3]>, [f64; 3]), (&'static str, &'static str)> {
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut plane: Option<Picked> = None;
    for face in faces {
        let (point, outward) = face_point(face).map_err(|(what, _)| match what {
            "face not planar" => ("several faces: face not planar", "is several faces, one of them not planar"),
            "face without edges" => ("several faces: face without edges", "is several faces, one without edges"),
            "face with an edge not read" => ("several faces: face with an edge not read", "is several faces, one with an edge that is not read"),
            "face with an edge off its plane" => ("several faces: face with an edge off its plane", "is several faces, one with an edge off its plane"),
            "face with a spline edge" => ("several faces: face with a spline edge", "is several faces, one with a spline edge"),
            _ => ("several faces: no point found inside a face", "is several faces, one with an outline no point is found well inside of"),
        })?;
        match plane {
            None => plane = Some((point, outward)),
            Some((o, n)) => {
                let off = dot([point[0] - o[0], point[1] - o[1], point[2] - o[2]], n);
                if dot(n, outward) < 1.0 - 1e-9 || off.abs() > 1e-6 {
                    return Err(("several faces: in several planes", "is several faces that do not lie in one plane and face one way"));
                }
            }
        }
        points.push(point);
    }
    let normal = plane.ok_or(("several faces: face not stored", "is several faces, none of which is stored"))?.1;
    Ok((points, normal))
}

/// What the model blobs keep for the copies of the design's selections: under (the
/// component, a copy's number) the blob and the number of the record there.
type Kept = HashMap<(u64, u64), (String, usize)>;

/// What the lists of the design's model blobs say of its copies (docs/fusion/FORMAT.md "A
/// face picked for a fillet or a chamfer").
fn kept_records(design: &Design) -> Kept {
    let mut out = HashMap::new();
    for blob in design.of(BLOB_MODEL) {
        let Some((name, _, container)) = structure::blob_object(design.bytes(blob), blob, true, design.version) else { continue };
        let component = container.id().and_then(|c| design.owner(c));
        let (Some(component), [list]) = (component, &design.refs_of(blob, KEPT_LIST)[..]) else { continue };
        for (k, number) in kept_numbers(design, *list).into_iter().flatten().enumerate() {
            out.insert((component, number), (name.clone(), k + 1));
        }
    }
    out
}

/// The numbers the list `id` of a model blob holds, in the order of the blob's first records.
fn kept_numbers(design: &Design, id: u64) -> Option<Vec<u64>> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.take(2)? != [0, 0] {
        return None;
    }
    let n = c.count(16)?;
    c.take(8 * (n + 1))?;
    if c.take(2)? != [0, 0] || c.u32()? as usize != n {
        return None;
    }
    let out = (0..n).map(|_| c.u64()).collect();
    if c.p == d.len() { out } else { None }
}

/// The numbers of the copies the selection `id` keeps of the face it names; None when it
/// keeps none or something else.
fn face_copies(design: &Design, id: u64) -> Option<Vec<u64>> {
    let copies = selection_copies(design, id, false).filter(|c| !c.is_empty())?;
    copies.into_iter().map(|c| copy_number(design, c)).collect()
}

/// The number of the copy `id` of a face or a body.
fn copy_number(design: &Design, id: u64) -> Option<u64> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    (design.group(id) == FACE_COPY && c.take(2)? == [0, 0]).then(|| c.u64())?
}

/// The copy the model blob of the component `component` keeps of the one body the holder
/// `holder` of a Combine names: the blob and the record (docs/fusion/FORMAT.md "Combine").
fn kept_tool(design: &Design, kept: &Kept, component: u64, holder: u64) -> Option<(String, usize)> {
    let [selection] = listed(design, holder)?[..] else { return None };
    let [copy] = design.refs_of(selection, FACE_COPY)[..] else { return None };
    let number = copy_number(design, copy)?;
    kept.get(&(component, number)).cloned()
}

/// The faces the copies with the numbers `numbers` of a selection keep, whatever their tags:
/// a later step may have given the face others. None when one leads to no face of `faces`.
fn numbered_faces<'a>(faces: &'a [StoredFace], kept: &Kept, component: u64, numbers: &[u64]) -> Option<Vec<&'a StoredFace>> {
    let face = |number: &u64| {
        let (blob, record) = kept.get(&(component, *number))?;
        faces.iter().find(|f| f.record.as_ref().is_some_and(|(b, r)| r == record && **b == **blob))
    };
    numbers.iter().map(face).collect()
}

/// The faces the copies of a holder's selections keep, each as it was when it was picked:
/// `numbers` are each selection's, `picks` the tags its recipe names, `kept` as of
/// [`kept_records`]. None when a copy leads to no face of `faces` that stands alone and has a
/// tag of its pick.
fn kept_copies<'a>(faces: &'a [StoredFace], kept: &Kept, component: u64, numbers: &[Vec<u64>], picks: &[Tags]) -> Option<Vec<&'a StoredFace>> {
    let mut out = Vec::with_capacity(numbers.len());
    for (numbers, tags) in numbers.iter().zip(picks) {
        for face in numbered_faces(faces, kept, component, numbers)? {
            if face.alone.is_none() || !face.face.tags.iter().any(|t| tags.contains(t)) {
                return None;
            }
            out.push(face);
        }
    }
    Some(out)
}

/// As [`kept_copies`], of the selections `list` of a feature of the component `component`.
fn copies_of<'a>(design: &Design, shared: &'a Shared, component: u64, list: &[u64], picks: &[Tags]) -> Option<Vec<&'a StoredFace>> {
    let numbers: Vec<Vec<u64>> = list.iter().map(|s| face_copies(design, *s)).collect::<Option<_>>()?;
    kept_copies(shared.stored.get_or_init(|| (shared.faces)()), shared.kept.get_or_init(|| kept_records(design)), component, &numbers, picks)
}

/// The borders of the faces `copies`, each edge once.
fn kept_borders(copies: &[&StoredFace]) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    let mut points: Vec<[f64; 3]> = Vec::new();
    for face in copies {
        let borders = face.borders.as_ref().ok_or(("face with an edge not read", "a face with an edge that is not read"))?;
        if borders.is_empty() {
            return Err(("face without edges", "a face without edges"));
        }
        for p in borders {
            if !points.iter().any(|q| near(p, q)) {
                points.push(p.map(num));
            }
        }
    }
    Ok(points)
}

/// The edges of the faces the object `holder` of a fillet's or a chamfer's set lists, a point
/// on each, as the copies of the faces have them.
fn face_points(design: &Design, shared: &Shared, component: u64, only: Option<&BTreeSet<u64>>, holder: u64) -> Result<Vec<[f64; 3]>, (&'static str, String)> {
    let list = held(design, holder).filter(|l| !l.is_empty()).ok_or_else(|| ("list not read", format!("has a list of faces (object {holder}) that is not read")))?;
    let list: Vec<u64> = list.into_iter().filter(|s| counts(design, only, *s)).collect();
    let mut picks = Vec::with_capacity(list.len());
    for &s in &list {
        let tags = match design.refs_of(s, RECIPE)[..] {
            [recipe] if design.group(s) == FACES_PROFILE => recipe_face(design, recipe),
            _ => None,
        };
        picks.push(tags.ok_or_else(|| ("face not read", format!("names a face (object {s}) whose recipe is not read")))?);
    }
    // the face each copy keeps; only where one is not found, the faces the tags find
    let found = match copies_of(design, shared, component, &list, &picks) {
        Some(copies) => kept_borders(&copies),
        None => borders_of(shared.stored.get_or_init(|| (shared.faces)()), &picks),
    };
    found.map_err(|(what, why)| (what, format!("names {why}")))
}

/// The borders of the faces picked by their tags, of the copies kept alone among `faces`. As
/// many copies are wanted as picks name the same tags: which is whose does not matter then.
fn borders_of(faces: &[StoredFace], picks: &[Vec<(String, Vec<i32>)>]) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let same = |a: &[(String, Vec<i32>)], b: &[(String, Vec<i32>)]| a.len() == b.len() && a.iter().all(|t| b.contains(t));
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    let mut points: Vec<[f64; 3]> = Vec::new();
    for (k, tags) in picks.iter().enumerate() {
        if picks[..k].iter().any(|p| same(p, tags)) {
            continue;
        }
        let stored: Vec<&StoredFace> = faces.iter().filter(|f| same(&f.face.tags, tags)).collect();
        if stored.is_empty() {
            return Err(("face not stored", "a face the design stores no copy of"));
        }
        let mut copies: Vec<&[[f64; 3]]> = Vec::new();
        for face in stored.iter().filter(|f| f.alone.is_some()) {
            let borders = face.borders.as_deref().ok_or(("face with an edge not read", "a face with an edge that is not read"))?;
            if borders.is_empty() {
                return Err(("face without edges", "a face without edges"));
            }
            // the same face kept twice
            if !copies.iter().any(|c| c.len() == borders.len() && borders.iter().all(|p| c.iter().any(|q| near(p, q)))) {
                copies.push(borders);
            }
        }
        match copies.len().cmp(&picks.iter().filter(|p| same(p, tags)).count()) {
            _ if copies.is_empty() => return Err(("no copy of the face alone", "a face the design keeps no copy of as it was picked")),
            std::cmp::Ordering::Less => return Err(("fewer copies than picks", "faces of one name the design keeps fewer copies of")),
            std::cmp::Ordering::Greater => return Err(("several copies of the face", "a face the design keeps several copies of")),
            std::cmp::Ordering::Equal => {}
        }
        for p in copies.into_iter().flatten() {
            if !points.iter().any(|q| near(p, q)) {
                points.push(p.map(num));
            }
        }
    }
    Ok(points)
}

/// The points of a fillet's or a chamfer's set: on the edges `edges` lists, then on those of the
/// faces `faces` lists, each edge once; with `only` those of the bodies of these records alone. A
/// refusal says whether it is the faces'.
fn set_points(design: &Design, shared: &Shared, component: u64, only: Option<&BTreeSet<u64>>, edges: Option<u64>, faces: Option<u64>) -> Result<Vec<[f64; 3]>, (bool, &'static str, String)> {
    let mut points = match edges {
        Some(holder) => edge_points(design, only, holder).map_err(|(what, why)| (what == "edge not stored", what, why))?,
        None => Vec::new(),
    };
    if let Some(holder) = faces {
        for p in face_points(design, shared, component, only, holder).map_err(|(what, why)| (true, what, why))? {
            if !points.iter().any(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-5)) {
                points.push(p);
            }
        }
    }
    Ok(points)
}

/// An OffsetFaces' record (docs/fusion/FORMAT.md "OffsetFaces"): the item of its distance
/// and the holder of the selections of its faces.
fn offset_record(design: &Design, id: u64) -> Option<(u64, u64)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let item = design.reference(&mut c)?.id().filter(|i| design.group(*i) == ITEM)?;
    if c.u32()? != 1 {
        return None;
    }
    let holder = design.reference(&mut c)?.id().filter(|h| design.group(*h) == PROFILE)?;
    Some((item, holder))
}

/// What a Shell's record says (docs/fusion/FORMAT.md "Shell").
#[derive(Debug, PartialEq)]
struct ShellRecord {
    /// Whether the faces that go on smoothly from the picked ones are opened too.
    chain: bool,
    /// The items of its thicknesses, inside and outside: at least one.
    inside: Option<u64>,
    outside: Option<u64>,
    /// The holder of the selections of its faces or bodies.
    holder: u64,
}

/// The record of the Shell `id`, of the class versions 2 and 3.
fn shell_record(design: &Design, id: u64) -> Option<ShellRecord> {
    let mut c = Cursor { d: design.bytes(id), p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let chain = match c.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    match design.class_version(id) {
        2 => {}
        // zero in every file: what else it can say is not known
        3 if c.u8()? == 0 => {}
        _ => return None,
    }
    let mut item = || match design.reference(&mut c)? {
        Ref::Null => Some(None),
        r => r.id().filter(|i| design.group(*i) == ITEM).map(Some),
    };
    let (inside, outside) = (item()?, item()?);
    if inside.is_none() && outside.is_none() {
        return None;
    }
    // two or three empty lists, then the one of the holder
    for _ in 0..4 {
        match c.u32()? {
            0 => {}
            1 => {
                let holder = design.reference(&mut c)?.id().filter(|h| design.group(*h) == PROFILE)?;
                return Some(ShellRecord { chain, inside, outside, holder });
            }
            _ => return None,
        }
    }
    None
}

/// A DeleteFace's record (docs/fusion/FORMAT.md "DeleteFace"): the body records it made and
/// the holder of the selections of its faces, when it has one.
fn delete_face_record(design: &Design, id: u64) -> Option<(Vec<u64>, Option<u64>)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    // lists up to the GUID: an empty one, the records of the bodies it made, an empty one or
    // none, its holder
    let mut lists: Vec<Vec<Option<u64>>> = Vec::new();
    loop {
        let at = d.get(c.p..c.p + 22)?;
        if at[..4] == 36u32.to_le_bytes() && at[4] > 1 && at[5] == 0 && at[20] == b'-' {
            c.s16()?;
            break;
        }
        let n = c.count(1)?;
        lists.push((0..n).map(|_| Some(design.reference(&mut c)?.id())).collect::<Option<Vec<_>>>()?);
        if lists.len() > 4 {
            return None;
        }
    }
    let (made, holder) = match &lists[..] {
        [first, made, holder] if first.is_empty() => (made, holder),
        [first, made, none, holder] if first.is_empty() && none.is_empty() => (made, holder),
        _ => return None,
    };
    let made = made.iter().map(|r| r.filter(|r| design.group(*r) == BODY_RECORD)).collect::<Option<Vec<u64>>>()?;
    let holder = match holder[..] {
        [] => None,
        [holder] => Some(holder.filter(|h| design.group(*h) == PROFILE)?),
        _ => return None,
    };
    (c.take(3)? == [0, 0, 0]).then_some((made, holder))
}

/// A Draft's record (docs/fusion/FORMAT.md "Draft").
#[derive(Debug, PartialEq)]
struct DraftRecord {
    /// The angle counts against the plane's normal.
    flip: bool,
    /// 1: one angle; 3 with a second one.
    sides: u32,
    /// The item of the angle.
    angle: u64,
    /// The holders of the plane and of the faces.
    plane: u64,
    faces: u64,
}

fn draft_record(design: &Design, id: u64) -> Option<DraftRecord> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let late = match design.class_version(id) {
        2 => false,
        5 if c.u32()? == 3 && c.u32()? == 1 => true,
        _ => return None,
    };
    let flip = match c.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    // 1 in all but one: what it says is not known
    if c.u8()? > 1 {
        return None;
    }
    let sides = c.u32()?;
    let refers = |c: &mut Cursor, group: &str| design.reference(c)?.id().filter(|i| design.group(*i) == group);
    let (angle, _second) = (refers(&mut c, ITEM)?, refers(&mut c, ITEM)?);
    // two numbers that are not understood
    c.take(16)?;
    if c.take(if late { 2 } else { 1 })?.iter().any(|b| *b != 0) {
        return None;
    }
    let plane = refers(&mut c, PROFILE)?;
    if late && c.u8()? != 0 {
        return None;
    }
    if c.u32()? != 1 {
        return None;
    }
    let faces = refers(&mut c, PROFILE)?;
    c.s16()?;
    (c.take(3)? == [0, 0, 0]).then_some(DraftRecord { flip, sides, angle, plane, faces })
}

/// The plane the holder `holder` of a Draft of the component `component` names: a point in
/// it (mm) and its unit normal, of a face the outward one (docs/fusion/MAPPING.md "History",
/// Draft); else (what, the sentence's end).
fn draft_plane(design: &Design, shared: &Shared, component: u64, holder: u64) -> Result<([f64; 3], [f64; 3]), (String, String)> {
    let selections = listed(design, holder);
    let face = match selections.as_deref() {
        Some([s]) if design.group(*s) == FACES_PROFILE => Some(*s),
        Some([s]) if design.group(*s) == PLANE_SELECTION => None,
        _ => return Err(("plane not read".into(), "has a plane that is not read".into())),
    };
    let told = |(what, why): (&str, &str)| (format!("plane: {what}"), format!("turns its faces about a plane and {why}"));
    let stored = shared.stored.get_or_init(|| (shared.faces)());
    // the copy kept of a face when it was picked has its outward side
    let copies = face.and_then(|s| face_copies(design, s)).and_then(|numbers| numbered_faces(stored, shared.kept.get_or_init(|| kept_records(design)), component, &numbers));
    if let Some(copied) = copies.as_deref().and_then(copied_plane) {
        let HeldPlane { point, normal, .. } = copied.map_err(told)?;
        // a face of another component: where that stood when the feature was made
        return Ok(match transform(design, holder).filter(|t| !alike(t, &IDENTITY)) {
            Some(t) => (carried(&t, point.map(|c| c / MM)).map(|c| c * MM), turned(&t, normal)),
            None => (point, normal),
        });
    }
    let HeldPlane { point, normal, outward } = selected_plane(design, shared, Some(component), Some(holder), selections, recipe_whole_face).map_err(told)?;
    // without a copy: the faces that carry its tags, whose surface may look into the body
    let inward = match face.filter(|_| !outward).and_then(|s| design.refs_of(s, RECIPE).first().and_then(|r| recipe_whole_face(design, *r))) {
        Some(tags) => {
            let (_, surface) = tagged_plane(stored, &tags).map_err(told)?;
            let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
            let mut inward = stored.iter().filter(|f| same(&f.face.tags)).filter_map(|f| match &f.face.surface {
                Some(Surface::Plane { normal, .. }) => Some((dot(*normal, surface) > 0.0) != f.forward),
                _ => None,
            });
            let first = inward.next().unwrap_or(false);
            if inward.any(|side| side != first) {
                return Err(told(("face stored with either side outward", "names a face the design stores with either side outward")));
            }
            first
        }
        None => false,
    };
    Ok((point, if inward { normal.map(|c| -c) } else { normal }))
}

/// The direction SolidCraft's draft turns the face `face` toward when Fusion's turns it about
/// the line it meets a plane of the unit normal `m` in (docs/fusion/MAPPING.md "History",
/// Draft): of a plane `m` laid into it, of a round cylinder or cone along `m` that. None for
/// a face that does not pass through `at` (mm); else (what, the sentence's end).
fn draft_pull(face: &StoredFace, at: [f64; 3], m: [f64; 3]) -> Option<Result<[f64; 3], (&'static str, &'static str)>> {
    match face.face.surface.as_ref() {
        Some(Surface::Plane { normal, .. }) => {
            normal_at(face, at)?;
            let along = dot(m, *normal);
            let p = [0, 1, 2].map(|k| m[k] - along * normal[k]);
            let long = dot(p, p).sqrt();
            Some(if long < 1e-6 { Err(("face along the plane", "turns a face that lies along its plane")) } else { Ok(p.map(|c| c / long)) })
        }
        Some(Surface::Cone { axis, ratio, .. }) if (ratio - 1.0).abs() < 1e-12 => {
            normal_at(face, at)?;
            Some(if dot(*axis, m).abs() < 1.0 - 1e-9 { Err(("axis not along the plane's normal", "turns a cylinder or a cone whose axis is not along its plane's normal")) } else { Ok(m) })
        }
        _ => Some(Err(("face neither plane, cylinder nor cone", "turns a face that is neither a plane, a round cylinder nor a round cone"))),
    }
}

/// The faces the selections `list` of a Draft of the component `component` name, about a
/// plane of the unit normal `m`: (a point on each as it was when it was picked, mm, the
/// direction it is turned toward); else (what, the sentence's end).
fn drafted(design: &Design, shared: &Shared, component: u64, list: &[u64], m: [f64; 3]) -> Result<Vec<([f64; 3], [f64; 3])>, (&'static str, &'static str)> {
    let points = selected_faces_by(design, shared, component, list, deleted_point)?;
    // the faces the points were taken on
    let picks: Vec<Tags> = list.iter().filter_map(|s| design.refs_of(*s, RECIPE).first().and_then(|r| recipe_face(design, *r))).collect();
    let stored = shared.stored.get_or_init(|| (shared.faces)());
    let same = |a: &[(String, Vec<i32>)], b: &[(String, Vec<i32>)]| a.len() == b.len() && a.iter().all(|t| b.contains(t));
    let faces: Vec<&StoredFace> = match copies_of(design, shared, component, list, &picks) {
        Some(copies) => copies,
        None => stored.iter().filter(|f| f.alone.is_some() && picks.iter().any(|p| same(p, &f.face.tags))).collect(),
    };
    pulls(&faces, &points, m)
}

/// As [`drafted`], of the points `points` on the faces `faces`.
fn pulls(faces: &[&StoredFace], points: &[[f64; 3]], m: [f64; 3]) -> Result<Vec<([f64; 3], [f64; 3])>, (&'static str, &'static str)> {
    let mut out = Vec::with_capacity(points.len());
    for &at in points {
        let mut pull: Option<[f64; 3]> = None;
        for found in faces.iter().filter_map(|f| draft_pull(f, at, m)) {
            let found = found?;
            match pull {
                None => pull = Some(found),
                Some(p) if dot(p, found) > 1.0 - 1e-9 => {}
                Some(_) => return Err(("face told two ways", "turns a face whose point lies on two of its faces")),
            }
        }
        out.push((at, pull.ok_or(("face not found again", "turns a face its point is not found on again"))?));
    }
    Ok(out)
}

/// The faces the holder `holder` of an OffsetFaces lists, a point on each as it was when it
/// was picked; else (what, the sentence's end).
fn offset_faces(design: &Design, shared: &Shared, component: u64, holder: u64) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let list = held(design, holder).filter(|l| !l.is_empty()).ok_or(("face not read", "has a list of faces that is not read"))?;
    selected_faces(design, shared, component, &list)
}

/// As [`offset_faces`], of the selections `list` of a feature of the component `component`:
/// the face each selection's copy keeps ([`kept_copies`]); only where one is not found, those
/// the tags find ([`offset_points`]).
fn selected_faces(design: &Design, shared: &Shared, component: u64, list: &[u64]) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    selected_faces_by(design, shared, component, list, point_on)
}

/// The rule that gives a point inside a face that stands alone, or (what, the sentence's end).
type PointOn = fn(&StoredFace) -> Result<[f64; 3], (&'static str, &'static str)>;

/// As [`selected_faces`], the points by the rule `point`.
fn selected_faces_by(design: &Design, shared: &Shared, component: u64, list: &[u64], point: PointOn) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let mut picks = Vec::with_capacity(list.len());
    for &s in list {
        let tags = match design.refs_of(s, RECIPE)[..] {
            [recipe] if design.group(s) == FACES_PROFILE => recipe_face(design, recipe),
            _ => None,
        };
        picks.push(tags.ok_or(("face not read", "names a face whose recipe is not read"))?);
    }
    match copies_of(design, shared, component, list, &picks) {
        Some(copies) => kept_points_by(&copies, point),
        None => offset_points_by(shared.stored.get_or_init(|| (shared.faces)()), &picks, point),
    }
}

/// A point on each of the faces `copies`, each point once.
#[cfg(test)]
fn kept_points(copies: &[&StoredFace]) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    kept_points_by(copies, point_on)
}

/// As [`kept_points`], the points by the rule `point_on`.
fn kept_points_by(copies: &[&StoredFace], point_on: PointOn) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    let mut points: Vec<[f64; 3]> = Vec::new();
    for face in copies {
        let point = point_on(face)?;
        if !points.iter().any(|q| near(q, &point)) {
            points.push(point.map(num));
        }
    }
    Ok(points)
}

/// A point inside the face `face` that stands alone, mm: of a plane or a cylinder.
fn point_on(face: &StoredFace) -> Result<[f64; 3], (&'static str, &'static str)> {
    match &face.face.surface {
        Some(Surface::Plane { origin, normal, u }) => inside_face(*origin, *normal, *u, face.edges()).map_err(|(what, _)| match what {
            "face without edges" => ("face without edges", "names a face without edges"),
            "face with an edge not read" => ("face with an edge not read", "names a face with an edge that is not read"),
            "face with an edge off its plane" => ("face with an edge off its plane", "names a face with an edge off its plane"),
            "face with a spline edge" => ("face with a spline edge", "names a face with a spline edge"),
            _ => ("no point found inside the face", "names a face with an outline no point is found well inside of"),
        }),
        Some(Surface::Cone { sine, ratio, .. }) if sine.abs() <= 1e-12 && *ratio == 1.0 => cylinder_point(face),
        _ => Err(("face neither plane nor cylinder", "names a face that is neither a plane nor a cylinder")),
    }
}

/// A point on each face picked by its tags `picks`, of the copies kept alone among `faces`:
/// planes and cylinders. As many copies are wanted as picks name the same tags: which is
/// whose does not matter then, as all are moved.
#[cfg(test)]
fn offset_points(faces: &[StoredFace], picks: &[Vec<(String, Vec<i32>)>]) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    offset_points_by(faces, picks, point_on)
}

/// As [`offset_points`], the points by the rule `point_on`.
fn offset_points_by(faces: &[StoredFace], picks: &[Vec<(String, Vec<i32>)>], point_on: PointOn) -> Result<Vec<[f64; 3]>, (&'static str, &'static str)> {
    let same = |a: &[(String, Vec<i32>)], b: &[(String, Vec<i32>)]| a.len() == b.len() && a.iter().all(|t| b.contains(t));
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    // the same face kept twice is one copy: the same middles of the same edges
    let twice = |a: &StoredFace, b: &StoredFace| match (&a.borders, &b.borders) {
        (Some(a), Some(b)) => !a.is_empty() && a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(p, q))),
        _ => false,
    };
    let mut points: Vec<[f64; 3]> = Vec::new();
    for (k, tags) in picks.iter().enumerate() {
        if picks[..k].iter().any(|p| same(p, tags)) {
            continue;
        }
        let stored: Vec<&StoredFace> = faces.iter().filter(|f| same(&f.face.tags, tags)).collect();
        if stored.is_empty() {
            return Err(("face not stored", "names a face the design stores no copy of"));
        }
        let mut kept: Vec<&StoredFace> = Vec::new();
        for face in stored.into_iter().filter(|f| f.alone.is_some()) {
            if !kept.iter().any(|k| twice(k, face)) {
                kept.push(face);
            }
        }
        match kept.len().cmp(&picks.iter().filter(|p| same(p, tags)).count()) {
            _ if kept.is_empty() => return Err(("no copy of the face alone", "names a face the design keeps no copy of as it was picked")),
            std::cmp::Ordering::Less => return Err(("fewer copies than faces", "names faces of one name the design keeps fewer copies of")),
            // the face at several times, all in one plane: a point inside every copy is on it
            std::cmp::Ordering::Greater if coplanar(&kept) && picks.iter().filter(|p| same(p, tags)).count() == 1 => {
                let outlines: Vec<Edges> = kept.iter().map(|f| f.edges()).collect();
                let Some(Surface::Plane { origin, normal, u }) = &kept[0].face.surface else { unreachable!("coplanar") };
                let point = inside_every(*origin, *normal, *u, &outlines).map_err(|_| ("several copies of the face", "names a face the design keeps several copies of, without a point told in all of them"))?;
                if !points.iter().any(|q| near(q, &point)) {
                    points.push(point.map(num));
                }
                continue;
            }
            std::cmp::Ordering::Greater => return Err(("several copies of the face", "names a face the design keeps several copies of")),
            std::cmp::Ordering::Equal => {}
        }
        for face in kept {
            let point = point_on(face)?;
            if !points.iter().any(|q| near(q, &point)) {
                points.push(point.map(num));
            }
        }
    }
    Ok(points)
}

/// Whether the faces `faces` lie in one plane with their outward normals to one side.
fn coplanar(faces: &[&StoredFace]) -> bool {
    let plane = |f: &StoredFace| match &f.face.surface {
        Some(Surface::Plane { origin, normal, .. }) => Some((*origin, if f.forward { *normal } else { normal.map(|c| -c) })),
        _ => None,
    };
    let Some((at, up)) = faces.first().and_then(|f| plane(f)) else { return false };
    faces.iter().all(|f| plane(f).is_some_and(|(o, n)| dot(n, up) > 1.0 - 1e-9 && dot([o[0] - at[0], o[1] - at[1], o[2] - at[2]], up).abs() < 1e-6))
}

/// A point inside the cylindrical face `face` that stands alone, mm: of a whole band between
/// two circles about its axis half way along, away from its seam; of a patch between two
/// arcs about the axis and two lines along it half way between the arcs' middles. Every
/// other outline is refused: where such a face lies between its edges is not told.
fn cylinder_point(face: &StoredFace) -> Result<[f64; 3], (&'static str, &'static str)> {
    const NO: (&str, &str) = ("cylinder of another outline", "names a cylinder that is neither a whole band nor a patch between two arcs and two lines");
    let Some(Surface::Cone { centre, axis, major, radius, .. }) = &face.face.surface else {
        return Err(NO);
    };
    let (Some(edges), Some(borders)) = (&face.alone, &face.borders) else {
        return Err(("face with an edge not read", "names a face with an edge that is not read"));
    };
    let add = |a: [f64; 3], b: [f64; 3], k: f64| [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]];
    let long = |v: [f64; 3]| dot(v, v).sqrt();
    let across = |v: [f64; 3]| add(v, *axis, -dot(v, *axis));
    let height = |p: [f64; 3]| dot(add(p, *centre, -1.0), *axis);
    let mut seam: Option<[f64; 3]> = None;
    let (mut lines, mut whole) = (0, true);
    let mut heights: Vec<f64> = Vec::new();
    for edge in edges {
        match &edge.curve {
            Some(EdgeCurve::Ellipse { centre: at, normal, radius: own, ratio, .. })
                if *ratio == 1.0 && (own - radius).abs() < 1e-6 && (dot(*normal, *axis).abs() - 1.0).abs() < 1e-9 && long(across(add(*at, *centre, -1.0))) < 1e-6 =>
            {
                whole &= edge.ends.is_none_or(|(a, b)| long(add(a, b, -1.0)) < 1e-6);
                heights.push(height(*at));
            }
            Some(EdgeCurve::Line { origin, direction }) if (dot(*direction, *axis).abs() - 1.0).abs() < 1e-9 => {
                lines += 1;
                seam = Some(across(add(*origin, *centre, -1.0)));
            }
            _ => return Err(NO),
        }
    }
    let [low, high] = heights[..] else { return Err(NO) };
    let (low, high) = (low.min(high), low.max(high));
    if !(high - low > 1e-6) {
        return Err(NO);
    }
    let out = if whole && lines <= 1 && borders.len() == 2 {
        seam.map_or(across(*major), |s| s.map(|c| -c))
    } else if !whole && lines == 2 && borders.len() == 4 {
        // the arcs' middles stand at the two ends, the lines' between them
        let ends: Vec<[f64; 3]> = borders.iter().copied().filter(|p| (height(*p) - low).abs() < 1e-6 || (height(*p) - high).abs() < 1e-6).collect();
        let [a, b] = ends[..] else { return Err(NO) };
        let (a, b) = (across(add(a, *centre, -1.0)), across(add(b, *centre, -1.0)));
        if long(add(a, b, -1.0)) > 1e-6 || (long(a) - radius).abs() > 1e-6 {
            return Err(NO);
        }
        a
    } else {
        return Err(NO);
    };
    if long(out) < 1e-9 {
        return Err(NO);
    }
    Ok(add(add(*centre, *axis, (low + high) / 2.0), out, radius / long(out)))
}

/// A point inside the face `face` a DeleteFace takes, mm: as [`point_on`], and by
/// [`curved_point`] of a cylinder of another outline, a round cone, a torus, a sphere and a
/// spline surface.
fn deleted_point(face: &StoredFace) -> Result<[f64; 3], (&'static str, &'static str)> {
    match &face.face.surface {
        Some(Surface::Plane { .. }) => point_on(face),
        Some(Surface::Cone { sine, ratio, .. }) if sine.abs() <= 1e-12 && *ratio == 1.0 => match cylinder_point(face) {
            Err(("cylinder of another outline", _)) => curved_point(face),
            found => found,
        },
        Some(Surface::Cone { .. } | Surface::Torus { .. } | Surface::Sphere { .. } | Surface::Spline(_)) => curved_point(face),
        None => Err(("face on a surface not read", "names a face on a surface that is not read")),
    }
}

/// A surface made by turning a line or a circle about an axis, with the two numbers that
/// name a point on it: the angle about the axis from `e1` towards `e2`, and the height along
/// the axis (cylinder, cone) or the angle about the tube's centre line (torus) or above the
/// equator (sphere).
struct Turned {
    centre: [f64; 3],
    axis: [f64; 3],
    e1: [f64; 3],
    e2: [f64; 3],
    form: TurnedForm,
}

enum TurnedForm {
    /// The radius at the centre, and how much it grows with the height; the two numbers of
    /// its normal.
    Cone { radius: f64, slope: f64, sine: f64, cosine: f64 },
    Torus { major: f64, minor: f64, outward: bool },
    Sphere { radius: f64, outward: bool },
}

impl Turned {
    /// Of a round cylinder or cone, a torus that does not cut itself and a sphere.
    fn of(surface: &Surface) -> Option<Turned> {
        let long = |v: [f64; 3]| dot(v, v).sqrt();
        let frame = |centre: [f64; 3], axis: [f64; 3], u: [f64; 3], form: TurnedForm| {
            let axis = axis.map(|c| c / long(axis));
            let across = dot(u, axis);
            let e1 = [0, 1, 2].map(|k| u[k] - across * axis[k]);
            (long(e1) > 1e-9 && long(axis).is_finite()).then(|| {
                let e1 = e1.map(|c| c / long(e1));
                Turned { centre, axis, e1, e2: cross(axis, e1), form }
            })
        };
        match *surface {
            Surface::Cone { centre, axis, major, radius, ratio, sine, cosine } if ratio == 1.0 && radius > 1e-9 && cosine.abs() > 1e-9 => {
                frame(centre, axis, major, TurnedForm::Cone { radius, slope: sine / cosine, sine, cosine })
            }
            Surface::Torus { centre, axis, u, major, minor, outward } if minor > 1e-9 && major > minor + 1e-9 => frame(centre, axis, u, TurnedForm::Torus { major, minor, outward }),
            Surface::Sphere { centre, pole, u, radius, outward } if radius > 1e-9 => frame(centre, pole, u, TurnedForm::Sphere { radius, outward }),
            _ => None,
        }
    }

    /// Whether the second number comes round as the first does.
    fn ring(&self) -> bool {
        matches!(self.form, TurnedForm::Torus { .. })
    }

    /// The direction away from the axis at the angle `angle`, and the one the angle grows in.
    fn out(&self, angle: f64) -> ([f64; 3], [f64; 3]) {
        let (s, c) = angle.sin_cos();
        ([0, 1, 2].map(|k| c * self.e1[k] + s * self.e2[k]), [0, 1, 2].map(|k| c * self.e2[k] - s * self.e1[k]))
    }

    /// How far from the axis the point `q` lies, and how far along it from the centre.
    fn place(&self, q: [f64; 2]) -> (f64, f64) {
        match self.form {
            TurnedForm::Cone { radius, slope, .. } => (radius + q[1] * slope, q[1]),
            TurnedForm::Torus { major, minor, .. } => (major + minor * q[1].cos(), minor * q[1].sin()),
            TurnedForm::Sphere { radius, .. } => (radius * q[1].cos(), radius * q[1].sin()),
        }
    }

    /// The point the numbers `q` name.
    fn at(&self, q: [f64; 2]) -> [f64; 3] {
        let ((out, _), (far, high)) = (self.out(q[0]), self.place(q));
        [0, 1, 2].map(|k| self.centre[k] + far * out[k] + high * self.axis[k])
    }

    /// The numbers of the point `p`, when it lies on the surface away from a tip or a pole.
    fn numbers(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        let v = [0, 1, 2].map(|k| p[k] - self.centre[k]);
        let (x, y, high) = (dot(v, self.e1), dot(v, self.e2), dot(v, self.axis));
        let far = x.hypot(y);
        let q = [y.atan2(x), match self.form {
            TurnedForm::Cone { .. } => high,
            TurnedForm::Torus { major, .. } => high.atan2(far - major),
            TurnedForm::Sphere { .. } => high.atan2(far),
        }];
        let back = self.at(q);
        // an edge two curved faces meet in lies as near as it was fitted
        (far > 1e-6 && (0..3).all(|k| (back[k] - p[k]).abs() < 1e-2)).then_some(q)
    }

    /// The surface's normal at `q`, and the direction in it the second number grows in with
    /// the length it has for one unit of that number.
    fn normal(&self, q: [f64; 2]) -> ([f64; 3], [f64; 3]) {
        let (out, _) = self.out(q[0]);
        let mix = |a: f64, b: f64| [0, 1, 2].map(|k| a * out[k] + b * self.axis[k]);
        match self.form {
            TurnedForm::Cone { slope, sine, cosine, .. } => (mix(cosine, -sine), mix(slope, 1.0)),
            TurnedForm::Torus { minor, outward, .. } | TurnedForm::Sphere { radius: minor, outward } => {
                let (s, c) = q[1].sin_cos();
                let side = if outward { 1.0 } else { -1.0 };
                (mix(side * c, side * s), mix(-minor * s, minor * c))
            }
        }
    }

    /// The step of the numbers at `q` that moves a point by `v`, a direction in the surface.
    fn step(&self, q: [f64; 2], v: [f64; 3]) -> Option<[f64; 2]> {
        let ((_, round), (far, _), (_, up)) = (self.out(q[0]), self.place(q), self.normal(q));
        (far > 1e-9).then(|| [dot(v, round) / far, dot(v, up) / dot(up, up)])
    }

    /// How far the ray from `q` by the steps `d` runs before a tip or a pole ends it.
    fn end(&self, q: [f64; 2], d: [f64; 2]) -> f64 {
        let to = |at: f64| if (at - q[1]) * d[1] > 0.0 { (at - q[1]) / d[1] } else { f64::INFINITY };
        match self.form {
            TurnedForm::Cone { radius, slope, .. } if slope != 0.0 => to(-radius / slope),
            TurnedForm::Sphere { .. } => to(PI / 2.0).min(to(-PI / 2.0)),
            _ => f64::INFINITY,
        }
    }
}

/// A curved surface with the two numbers that name a point on it: [`Turned`]'s, or the
/// parameters of a spline surface.
enum Chart<'a> {
    Turned(Turned),
    Spline(&'a SplineSurface, Box<SurfaceGrid>),
}

impl<'a> Chart<'a> {
    fn of(surface: &'a Surface) -> Option<Chart<'a>> {
        match surface {
            Surface::Spline(net) => Some(Chart::Spline(net, Box::new(net.grid()?))),
            _ => Turned::of(surface).map(Chart::Turned),
        }
    }

    /// The first and the last value of the parameter `d` of the spline surface `net`.
    fn range(net: &SplineSurface, d: usize) -> [f64; 2] {
        [net.knots[d][0], net.knots[d][net.knots[d].len() - 1]]
    }

    /// After how much each number comes round to the same point.
    fn rounds(&self) -> [Option<f64>; 2] {
        match self {
            Chart::Turned(turned) => [Some(TAU), turned.ring().then_some(TAU)],
            Chart::Spline(net, _) => [0, 1].map(|d| net.closed[d].then(|| Chart::range(net, d)).map(|[low, high]| high - low)),
        }
    }

    /// The point the numbers `q` name on a spline surface, and how it moves with each.
    fn spline(net: &SplineSurface, grid: &SurfaceGrid, mut q: [f64; 2]) -> [[f64; 3]; 3] {
        for d in (0..2).filter(|d| net.closed[*d]) {
            let [low, high] = Chart::range(net, d);
            q[d] = low + (q[d] - low).rem_euclid(high - low);
        }
        net.point(grid, q[0], q[1])
    }

    fn at(&self, q: [f64; 2]) -> [f64; 3] {
        match self {
            Chart::Turned(turned) => turned.at(q),
            Chart::Spline(net, grid) => Chart::spline(net, grid, q)[0],
        }
    }

    fn numbers(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        match self {
            Chart::Turned(turned) => turned.numbers(p),
            Chart::Spline(net, grid) => {
                let (off, q) = net.nearest(grid, p);
                (off < 1e-2).then_some(q)
            }
        }
    }

    /// The surface's unit normal at `q`; none where a spline surface runs together.
    fn normal(&self, q: [f64; 2]) -> Option<[f64; 3]> {
        match self {
            Chart::Turned(turned) => Some(turned.normal(q).0),
            Chart::Spline(net, grid) => {
                let [_, along, across] = Chart::spline(net, grid, q);
                let n = cross(along, across);
                let long = dot(n, n).sqrt() * if net.forward { 1.0 } else { -1.0 };
                (long.abs() > 1e-12).then(|| n.map(|c| c / long))
            }
        }
    }

    fn step(&self, q: [f64; 2], v: [f64; 3]) -> Option<[f64; 2]> {
        match self {
            Chart::Turned(turned) => turned.step(q, v),
            Chart::Spline(net, grid) => {
                let [_, along, across] = Chart::spline(net, grid, q);
                let (a, b, c) = (dot(along, along), dot(along, across), dot(across, across));
                let (x, y, size) = (dot(along, v), dot(across, v), a * c - b * b);
                (size > 1e-12 * a * c && size > 0.0).then(|| [(x * c - y * b) / size, (y * a - x * b) / size])
            }
        }
    }

    /// How far the ray from `q` by the steps `d` runs before the surface ends.
    fn end(&self, q: [f64; 2], d: [f64; 2]) -> f64 {
        match self {
            Chart::Turned(turned) => turned.end(q, d),
            Chart::Spline(net, _) => (0..2)
                .filter(|k| !net.closed[*k])
                .flat_map(|k| Chart::range(net, k).map(|at| if (at - q[k]) * d[k] > 0.0 { (at - q[k]) / d[k] } else { f64::INFINITY }))
                .fold(f64::INFINITY, f64::min),
        }
    }

    /// The number along which a line from a point of a face to the surface's end crosses the
    /// face's borders an odd number of times, and the way from `q` that ends.
    fn open(&self, q: [f64; 2]) -> Option<(usize, f64)> {
        match self {
            Chart::Turned(Turned { form: TurnedForm::Cone { radius, slope, .. }, .. }) => Some((1, if *slope == 0.0 || q[1] > -radius / slope { 1.0 } else { -1.0 })),
            Chart::Turned(_) => None,
            Chart::Spline(net, _) => [1, 0].into_iter().find(|d| !net.closed[*d]).map(|d| (d, 1.0)),
        }
    }
}

/// A point inside the face `face` that stands alone on a round cylinder or cone, a torus that
/// does not cut itself, a sphere or a spline surface, mm. Its borders are the lines through the points along
/// them, in the surface's two numbers; they run as the face's loops do, the face on their
/// left seen against its outward normal. From the middle of a border a ray goes into the
/// face at right angles to it, up to the first border it meets, a tip, a pole, the end of
/// the spline surface, or once round; the point is half way, of the borders tried the one
/// farthest from every border. On a cylinder, a cone and a spline surface that is open one
/// way a second ray from that point along the axis or that way must cross the borders an odd
/// number of times. Else (what, the sentence's end).
fn curved_point(face: &StoredFace) -> Result<[f64; 3], (&'static str, &'static str)> {
    const NO: (&str, &str) = ("no point found on the face", "names a face no point is found well inside of");
    let Some(chart) = face.face.surface.as_ref().and_then(Chart::of) else {
        return Err(("face on a surface of another form", "names a face on an elliptical cone or a torus that cuts itself"));
    };
    let (Some(middles), Some(outline)) = (&face.borders, &face.outline) else {
        return Err(("face with an edge not read", "names a face with an edge that is not read"));
    };
    if middles.is_empty() {
        return Err(("face without edges", "names a face without edges"));
    }
    let far = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    // each border with its middle among its points, and where
    let mut paths: Vec<(Vec<[f64; 3]>, usize)> = Vec::new();
    for (middle, path) in middles.iter().zip(outline) {
        if path.len() < 2 {
            return Err(NO);
        }
        let mut path = path.clone();
        let nearest = (0..path.len()).min_by(|a, b| far(path[*a], *middle).total_cmp(&far(path[*b], *middle))).unwrap_or(0);
        let at = if far(path[nearest], *middle) < 1e-9 && nearest > 0 && nearest + 1 < path.len() {
            nearest
        } else {
            // between the two of its neighbours it lies nearer to
            let before = nearest > 0 && (nearest + 1 == path.len() || far(path[nearest - 1], *middle) < far(path[nearest + 1], *middle));
            let at = if before { nearest } else { nearest + 1 };
            path.insert(at, *middle);
            at
        };
        paths.push((path, at));
    }
    // the borders in the surface's numbers, each without a jump
    let round = chart.rounds();
    let mut lines: Vec<Vec<[f64; 2]>> = Vec::new();
    for (path, _) in &paths {
        let mut line: Vec<[f64; 2]> = Vec::with_capacity(path.len());
        for p in path {
            let mut q = chart.numbers(*p).ok_or(NO)?;
            if let Some(last) = line.last() {
                for k in 0..2 {
                    q[k] += round[k].map_or(0.0, |r| ((last[k] - q[k]) / r).round() * r);
                }
            }
            line.push(q);
        }
        lines.push(line);
    }
    let [firsts, seconds] = round.map(|r| r.map_or(vec![0.0], |r| (-3..=3).map(|k| f64::from(k) * r).collect::<Vec<f64>>()));
    let rounds: Vec<[f64; 2]> = firsts.iter().flat_map(|a| seconds.iter().map(move |b| [*a, *b])).collect();
    // how far along the ray from `from` by `d` each border is met, but for the two pieces at `own`
    let met = |from: [f64; 2], d: [f64; 2], own: Option<(usize, usize)>| {
        let mut found: Vec<f64> = Vec::new();
        for (k, line) in lines.iter().enumerate() {
            for (j, piece) in line.windows(2).enumerate() {
                for round in &rounds {
                    if *round == [0.0; 2] && own.is_some_and(|(e, at)| e == k && (j + 1 == at || j == at)) {
                        continue;
                    }
                    let a = [piece[0][0] + round[0] - from[0], piece[0][1] + round[1] - from[1]];
                    let along = [piece[1][0] - piece[0][0], piece[1][1] - piece[0][1]];
                    let size = d[0] * along[1] - d[1] * along[0];
                    if size.abs() < 1e-15 {
                        continue;
                    }
                    let (t, s) = ((a[0] * along[1] - a[1] * along[0]) / size, (a[0] * d[1] - a[1] * d[0]) / size);
                    if t > 1e-9 && (0.0..1.0).contains(&s) {
                        found.push(t);
                    }
                }
            }
        }
        found
    };
    let mut best: Option<(f64, [f64; 3])> = None;
    for (k, (path, at)) in paths.iter().enumerate().take(16) {
        let (from, here) = (lines[k][*at], path[*at]);
        let Some(normal) = chart.normal(from) else { continue };
        let normal = if face.forward { normal } else { normal.map(|c| -c) };
        let (a, b) = (path[*at - 1], path[*at + 1]);
        let into = cross(normal, [0, 1, 2].map(|k| b[k] - a[k]));
        let long = dot(into, into).sqrt();
        if !(long > 1e-9) {
            continue;
        }
        let Some(d) = chart.step(from, into.map(|c| c / long)) else { continue };
        let once = (0..2).filter(|k| d[*k].abs() > 1e-12).filter_map(|k| Some(round[k]? / d[k].abs())).fold(f64::INFINITY, f64::min);
        let end = met(from, d, Some((k, *at))).into_iter().fold(chart.end(from, d).min(once), f64::min);
        if !end.is_finite() {
            continue;
        }
        let q = [from[0] + d[0] * end / 2.0, from[1] + d[1] * end / 2.0];
        let point = chart.at(q);
        // an odd number of borders between it and the surface's end
        if let Some((up, way)) = chart.open(q) {
            let side = 1 - up;
            let crossed = lines.iter().flat_map(|l| l.windows(2)).flat_map(|piece| rounds.iter().map(move |r| (piece[0][side] + r[side], piece[0][up], piece[1][side] + r[side], piece[1][up])));
            let above = crossed.filter(|(a, ha, b, hb)| (*a <= q[side]) != (*b <= q[side]) && (ha + (hb - ha) * (q[side] - a) / (b - a) - q[up]) * way > 0.0).count();
            if above % 2 == 0 {
                continue;
            }
        }
        let clear = paths.iter().flat_map(|(path, _)| path).map(|p| far(*p, point)).fold(f64::INFINITY, f64::min);
        if clear > 1e-3 && best.is_none_or(|(most, _)| clear > most) && far(here, point) > 1e-3 {
            best = Some((clear, point));
        }
    }
    best.map(|(_, point)| point).ok_or(NO)
}

/// As [`picked_face`], of the stored faces `faces` by the tags `tags`.
fn kept_face(faces: &[StoredFace], tags: &[(String, Vec<i32>)]) -> Result<Picked, (&'static str, &'static str)> {
    let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
    let stored: Vec<&StoredFace> = faces.iter().filter(|f| same(&f.face.tags)).collect();
    if stored.is_empty() {
        return Err(("face not stored", "is a face the design stores no copy of"));
    }
    let kept: Vec<&StoredFace> = stored.iter().copied().filter(|f| f.alone.is_some()).collect();
    let [face] = kept[..] else {
        return Err(if kept.is_empty() {
            ("no copy of the face alone", "is a face the design keeps no copy of as it was picked")
        } else {
            ("several copies of the face", "is a face the design keeps several copies of")
        });
    };
    face_point(face)
}

/// A point inside the stored face `face`, a plane that stands alone, and its outward normal.
fn face_point(face: &StoredFace) -> Result<Picked, (&'static str, &'static str)> {
    let Some(Surface::Plane { origin, normal, u }) = &face.face.surface else {
        return Err(("face not planar", "is a face that is not planar"));
    };
    let point = inside_face(*origin, *normal, *u, face.edges())?;
    Ok((point, if face.forward { *normal } else { normal.map(|c| -c) }))
}

/// How far from its face's plane a point of an edge may lie, mm.
const OFF_PLANE: f64 = 1e-3;

/// A point well inside the planar face the edges `edges` bound, or (what, the sentence's end) when
/// none is told. Where the edges are given with the points along them, those are the outline.
/// Else which of the two arcs between its ends an edge on a circle or an ellipse is, is not
/// told: a point outside the whole curve is inside or outside the face whichever it is, so only
/// such points are taken.
fn inside_face(origin: [f64; 3], normal: [f64; 3], u: [f64; 3], edges: Edges) -> Result<[f64; 3], (&'static str, &'static str)> {
    inside_every(origin, normal, u, &[edges])
}

/// As [`inside_face`], a point inside every one of the outlines `outlines` in that plane.
fn inside_every(origin: [f64; 3], normal: [f64; 3], u: [f64; 3], outlines: &[Edges]) -> Result<[f64; 3], (&'static str, &'static str)> {
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    // the plane's own direction is not a unit vector in every blob
    let v = cross(normal, u);
    let long = dot(v, v).sqrt();
    if !(long > 1e-12) {
        return Err(("face with an edge off its plane", "is a face whose plane is not read"));
    }
    let v = v.map(|c| c / long);
    let u = cross(v, normal);
    let from = |p: [f64; 3], o: [f64; 3]| [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
    let flat = |p: [f64; 3]| -> V2 { [dot(from(p, origin), u), dot(from(p, origin), v)] };
    // the edges of a kept face lie up to some tenths of a micrometre off its plane
    // (docs/fusion/FORMAT.md "A profile of faces", "Edges off the plane")
    let off = |p: [f64; 3]| dot(from(p, origin), normal).abs() > OFF_PLANE;
    // the outline as straight pieces, and the whole curves of its arcs: (centre, major
    // direction, half-axes)
    let mut pieces: Vec<[V2; 2]> = Vec::new();
    let mut rounds: Vec<(V2, V2, f64, f64)> = Vec::new();
    // the outline each piece belongs to
    let mut whose: Vec<usize> = Vec::new();
    for (k, path) in outlines.iter().enumerate().flat_map(|(k, o)| o.1.into_iter().flatten().map(move |p| (k, p))) {
        if path.iter().any(|p| off(*p)) {
            return Err(("face with an edge off its plane", "is a face with an edge off its plane"));
        }
        pieces.extend(path.windows(2).map(|p| [flat(p[0]), flat(p[1])]));
        whose.resize(pieces.len(), k);
    }
    for (k, edge) in outlines.iter().enumerate().filter(|(_, o)| o.1.is_none()).flat_map(|(k, o)| o.0.iter().map(move |e| (k, e))) {
        let (Some(curve), Some((a, b))) = (&edge.curve, edge.ends) else {
            return Err(("face with an edge not read", "is a face with an edge that is not read"));
        };
        if off(a) || off(b) {
            return Err(("face with an edge off its plane", "is a face with an edge off its plane"));
        }
        match curve {
            EdgeCurve::Line { .. } => pieces.push([flat(a), flat(b)]),
            EdgeCurve::Ellipse { centre, normal: axis, major, radius, ratio } => {
                if (dot(*axis, normal).abs() - 1.0).abs() > 1e-9 || off(*centre) || !(*radius > 1e-9 && *ratio > 1e-9) {
                    return Err(("face with an edge off its plane", "is a face with an edge off its plane"));
                }
                let minor = cross(*axis, *major);
                let angle = |p: [f64; 3]| (dot(from(p, *centre), minor) / ratio).atan2(dot(from(p, *centre), *major));
                let whole = from(a, b).iter().all(|c| c.abs() < 1e-7);
                let start = angle(a);
                let sweep = if whole { TAU } else { (angle(b) - start).rem_euclid(TAU) };
                let steps = ((sweep / TAU * 256.0).ceil() as usize).max(8);
                let at = |k: usize| {
                    let t = start + sweep * k as f64 / steps as f64;
                    flat([0, 1, 2].map(|i| centre[i] + radius * (t.cos() * major[i] + t.sin() * ratio * minor[i])))
                };
                pieces.extend((0..steps).map(|k| [at(k), at(k + 1)]));
                if !whole {
                    let (c, m) = (flat(*centre), flat([0, 1, 2].map(|i| centre[i] + major[i])));
                    rounds.push((c, [m[0] - c[0], m[1] - c[1]], *radius, radius * ratio));
                }
            }
            EdgeCurve::Spline { .. } => return Err(("face with a spline edge", "is a face with a spline edge")),
        }
        whose.resize(pieces.len(), k);
    }
    if outlines.iter().any(|o| o.0.is_empty()) || pieces.is_empty() {
        return Err(("face without edges", "is a face without edges"));
    }
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in pieces.iter().flatten() {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let size = (high[0] - low[0]).hypot(high[1] - low[1]);
    let clear = |p: V2| pieces.iter().map(|[a, b]| piece_distance(*a, *b, p)).fold(f64::MAX, f64::min);
    let inside = |p: V2| {
        let within = |(c, m, a, b): &(V2, V2, f64, f64)| {
            let d = [p[0] - c[0], p[1] - c[1]];
            let (x, y) = (d[0] * m[0] + d[1] * m[1], d[1] * m[0] - d[0] * m[1]);
            (x / a).powi(2) + (y / b).powi(2) < 1.0 + 1e-3
        };
        let crossed = |[a, b]: &&[V2; 2]| (a[1] > p[1]) != (b[1] > p[1]) && a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p[0];
        let odd = |k: usize| pieces.iter().zip(&whose).filter(|(piece, own)| **own == k && crossed(piece)).count() % 2 == 1;
        !rounds.iter().any(within) && (0..outlines.len()).all(odd)
    };
    // a grid over its box, and points beside the middle of each piece
    const GRID: usize = 40;
    let grid = (0..GRID * GRID).map(|k| {
        let at = |k: usize, i: usize| low[i] + (high[i] - low[i]) * (k as f64 + 0.37 + 0.2 * i as f64) / GRID as f64;
        [at(k % GRID, 0), at(k / GRID, 1)]
    });
    let beside = pieces.iter().flat_map(|[a, b]| {
        let (m, d) = ([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], [b[0] - a[0], b[1] - a[1]]);
        [0.3, -0.3, 0.05, -0.05].map(move |h| [m[0] - d[1] * h, m[1] + d[0] * h])
    });
    let best = grid.chain(beside).filter(|p| inside(*p)).map(|p| (clear(p), p)).fold(None, |best: Option<(f64, V2)>, x| match best {
        Some(b) if b.0 >= x.0 => Some(b),
        _ => Some(x),
    });
    // well inside: two thousandths of the face's size away from its outline; in a long narrow
    // face no point is, and one near the middle of its width is taken
    let narrow = (high[0] - low[0]).min(high[1] - low[1]);
    match best {
        Some((room, p)) if room > size * 2e-3 || room > narrow * 0.45 && room > size * 2e-4 => Ok([0, 1, 2].map(|i| origin[i] + p[0] * u[i] + p[1] * v[i])),
        _ => Err(("no point found inside the face", "is a face no point is found well inside of")),
    }
}

/// How far the point `p` is from the straight piece from `a` to `b`.
fn piece_distance(a: V2, b: V2, p: V2) -> f64 {
    let (d, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 { ((w[0] * d[0] + w[1] * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    (w[0] - t * d[0]).hypot(w[1] - t * d[1])
}

/// The plane of a face a feature names: a point in it (mm) and its unit normal, the face's
/// outward one when `outward`.
#[derive(Debug, Clone, Copy)]
struct HeldPlane {
    point: [f64; 3],
    normal: [f64; 3],
    outward: bool,
}

impl HeldPlane {
    /// Where the plane lies along the unit normal `normal` of a sketch at `origin` it is
    /// parallel to, and where the place at `past` from it along its own normal does, mm.
    fn along(&self, origin: [f64; 3], normal: [f64; 3], past: f64) -> (f64, f64) {
        let at = dot([0, 1, 2].map(|k| self.point[k] - origin[k]), normal);
        (at, at + past * dot(self.normal, normal).signum())
    }
}

/// What an extrude starts from or goes to.
#[derive(Debug, Clone, Copy)]
enum Goal {
    Plane(HeldPlane),
    /// A point, mm: the plane through it parallel to the extrude's sketch.
    Point([f64; 3]),
}

impl Goal {
    /// Its plane, for a sketch with the normal `normal`. An offset from a point counts `way`
    /// along that normal, 1 or -1.
    fn plane(self, normal: [f64; 3], way: f64) -> HeldPlane {
        match self {
            Goal::Plane(plane) => plane,
            Goal::Point(point) => HeldPlane { point, normal: normal.map(|c| c * way), outward: true },
        }
    }

    /// Whether an offset from it has a side that is known.
    fn outward(self) -> bool {
        matches!(self, Goal::Point(_) | Goal::Plane(HeldPlane { outward: true, .. }))
    }
}

/// How far an extrude that starts at `start` runs to its `end` at `face` (`face`, `end`:
/// [`HeldPlane::along`]), with its sign, or why it has no length.
fn reach(start: f64, (face, end): (f64, f64)) -> Result<f64, &'static str> {
    if (face - start).abs() < 1e-7 {
        return Err("goes to the face it starts in");
    }
    if (end - start).abs() < 1e-7 || (end > start) != (face > start) {
        return Err("ends at an offset from its face that leaves it no length");
    }
    Ok(end - start)
}

/// The lengths of an extrude's sides to objects as they are written and whether they are two
/// (docs/fusion/MAPPING.md "History", "Two sides"): a side that ends where it starts leaves
/// the other as the only one when `single` allows it; `None` when none is left.
fn sides_with_length(first: Option<f64>, second: Option<f64>, single: bool) -> Option<(Option<f64>, Option<f64>, bool)> {
    match (first, second) {
        (Some(a), Some(b)) if single && (a == 0.0) != (b == 0.0) => Some((Some(if a == 0.0 { -b } else { a }), None, false)),
        (Some(0.0), _) | (_, Some(0.0)) => None,
        _ => Some((first, second, true)),
    }
}

/// The one face, plane or point the object `holder` of an extrude of the component `component`
/// lists (docs/fusion/MAPPING.md "History", "The face an extrude starts from or goes to").
fn held_goal(design: &Design, shared: &Shared, component: u64, holder: Option<u64>) -> Result<Goal, (&'static str, &'static str)> {
    let selections = holder.and_then(|h| held(design, h));
    if let Some([selection]) = selections.as_deref() {
        if let Some(point) = picked_point(design, *selection).or_else(|| picked_vertex(design, shared, component, *selection)) {
            // a point of another component: where that stood when the feature was made
            return Ok(Goal::Point(match holder.and_then(|h| transform(design, h)) {
                Some(t) => carried(&t, point.map(|c| c / MM)).map(|c| c * MM),
                None => point,
            }));
        }
    }
    selected_plane(design, shared, Some(component), holder, selections, recipe_face).map(Goal::Plane)
}

/// The one face the object `holder` of an extrude lists, for an extrude that starts at
/// `from` and runs along `way`: a point where it meets the face, mm, and the face's outward
/// normal there where it is told; else (what, the sentence's end). SolidCraft ends an extrude
/// given a point of a face on the face itself, at the place the point is.
fn face_end(design: &Design, shared: &Shared, component: u64, holder: Option<u64>, from: [f64; 3], way: [f64; 3]) -> Result<([f64; 3], Option<[f64; 3]>), (&'static str, &'static str)> {
    let faces = holder.and_then(|h| held(design, h)).ok_or(("object not read", "names an object that is not read"))?;
    let [selection] = faces[..] else { return Err(("several faces", "names several faces")) };
    let tags = match design.refs_of(selection, RECIPE)[..] {
        [recipe] if design.group(selection) == FACES_PROFILE => recipe_face(design, recipe),
        _ => None,
    }
    .ok_or(("face not read", "names a face whose recipe is not read"))?;
    // the copies kept of the picked face, else those in the bodies
    let copies = copies_of(design, shared, component, &[selection], std::slice::from_ref(&tags)).unwrap_or_else(|| {
        let same = |f: &&StoredFace| f.face.tags.len() == tags.len() && f.face.tags.iter().all(|t| tags.contains(t));
        let mut found: Vec<&StoredFace> = shared.stored.get_or_init(|| (shared.faces)()).iter().filter(same).collect();
        found.sort_by_key(|f| f.alone.is_none());
        found
    });
    // a face of another component: where that stood when the feature was made
    let stood = holder.and_then(|h| transform(design, h)).filter(|t| !alike(t, &IDENTITY));
    let (from, way) = match &stood {
        Some(t) => {
            let back = |v: [f64; 3]| [0, 1, 2].map(|k| t[k] * v[0] + t[4 + k] * v[1] + t[8 + k] * v[2]);
            (back([0, 1, 2].map(|k| from[k] - t[4 * k + 3] * MM)), back(way))
        }
        None => (from, way),
    };
    let mut found: Vec<(&StoredFace, [f64; 3])> = Vec::new();
    let mut why = ("face not stored", "names a face the design stores no copy of");
    for face in copies {
        match end_point(face, from, way) {
            Ok(point) => found.push((face, point)),
            Err(no) => why = no,
        }
    }
    let &(face, point) = found.first().ok_or(why)?;
    if !found.iter().all(|(_, p)| on_surface(face.face.surface.as_ref(), *p)) {
        return Err(("face stored in several places", "names a face the design stores in several places"));
    }
    // the outward normal, of a surface `normal_at` does not take from its chart
    let normal = normal_at(face, point).or_else(|| {
        let chart = Chart::of(face.face.surface.as_ref()?)?;
        let normal = chart.normal(chart.numbers(point)?)?;
        Some(if face.forward { normal } else { normal.map(|c| -c) })
    });
    if normal.is_some_and(|n| dot(n, way).abs() < 1e-6) {
        return Err(("face along the extrude", "names a face that runs along it at the point taken"));
    }
    Ok(match &stood {
        Some(t) => (carried(t, point.map(|c| c / MM)).map(|c| num(c * MM)), normal.map(|n| turned(t, n))),
        None => (point.map(num), normal),
    })
}

/// A point of the face `face` where an extrude from `from` along `way` meets it, mm: of a
/// whole cylinder, which it can meet twice, half way along it on the side toward `from` when
/// it lies ahead as a whole, else on the far side; else any point inside the face.
fn end_point(face: &StoredFace, from: [f64; 3], way: [f64; 3]) -> Result<[f64; 3], (&'static str, &'static str)> {
    if let Some(Bar { ends: [a, b], radius, .. }) = whole_band(face) {
        let long = |v: [f64; 3]| dot(v, v).sqrt();
        let middle = [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0);
        let axis = [0, 1, 2].map(|k| b[k] - a[k]);
        let share = dot(way, axis) / dot(axis, axis).max(1e-12);
        let across = [0, 1, 2].map(|k| way[k] - share * axis[k]);
        let ahead = across.map(|c| c / long(across));
        if long(across) > 1e-9 {
            let before = dot([0, 1, 2].map(|k| middle[k] - from[k]), ahead) >= radius;
            return Ok([0, 1, 2].map(|k| middle[k] + ahead[k] * if before { -radius } else { radius }));
        }
    }
    deleted_point(face)
}

/// Whether `p` (mm) lies on `surface`, a plane or one [`Chart`] reads.
fn on_surface(surface: Option<&Surface>, p: [f64; 3]) -> bool {
    match surface {
        Some(Surface::Plane { origin, normal, .. }) => dot([0, 1, 2].map(|k| p[k] - origin[k]), *normal).abs() < 1e-5,
        Some(surface) => Chart::of(surface).is_some_and(|t| t.numbers(p).is_some_and(|q| t.at(q).iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-5))),
        None => false,
    }
}

/// The point of a sketch the selection `selection` names, in the component's own coordinates,
/// mm (docs/fusion/FORMAT.md "The point a selection names").
fn picked_point(design: &Design, selection: u64) -> Option<[f64; 3]> {
    if design.group(selection) != PLANE_SELECTION || design.refs_of(selection, POINT_PICK).len() != 1 {
        return None;
    }
    let [copy] = design.refs_of(selection, POINT_COPY)[..] else { return None };
    let d = design.bytes(copy);
    copied_point(d, structure::header(d, copy)?.1)
}

/// The point the copy whose content starts at `p` of `d` holds, mm.
fn copied_point(d: &[u8], p: usize) -> Option<[f64; 3]> {
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    let point = f64s::<3>(&mut c)?;
    point.iter().all(|x| x.is_finite()).then(|| point.map(|x| x * MM))
}

/// The vertex of a body the selection `selection` names, as the component's model blob keeps
/// it, mm.
fn picked_vertex(design: &Design, shared: &Shared, component: u64, selection: u64) -> Option<[f64; 3]> {
    if design.group(selection) != FACES_PROFILE {
        return None;
    }
    let [recipe] = design.refs_of(selection, RECIPE)[..] else { return None };
    // a recipe that is not read may be a vertex's
    let d = design.bytes(recipe);
    if recipe_entries(d, structure::header(d, recipe)?.1).is_some_and(|(_, name)| name != "vertex_recipe_data") {
        return None;
    }
    let [number] = face_copies(design, selection)?[..] else { return None };
    let kept = shared.kept.get_or_init(|| kept_records(design)).get(&(component, number))?;
    shared.lone.get_or_init(|| (shared.alone)()).vertices.get(kept).copied()
}

/// The plane of the copies `copies` of one face, when they are planes and one; None for no copy.
fn copied_plane(copies: &[&StoredFace]) -> Option<Result<HeldPlane, (&'static str, &'static str)>> {
    let mut found: Option<HeldPlane> = None;
    for face in copies {
        let Some(Surface::Plane { origin, normal, .. }) = &face.face.surface else {
            return Some(Err(("face not planar", "names a face that is not planar")));
        };
        let normal = if face.forward { *normal } else { normal.map(|c| -c) };
        match found {
            None => found = Some(HeldPlane { point: *origin, normal, outward: true }),
            Some(HeldPlane { point: o, normal: n, .. }) => {
                let off = dot([origin[0] - o[0], origin[1] - o[1], origin[2] - o[2]], n);
                if dot(n, normal) < 1.0 - 1e-9 || off.abs() > 1e-6 {
                    return Some(Err(("face stored in several places", "names a face the design stores in several places")));
                }
            }
        }
    }
    found.map(Ok)
}

/// The plane of the one face among `selections`, those of the object `holder`, whose
/// recipe `tags_of` reads: of the copy kept when it was picked, for an extrude of
/// the component `component`; else of the faces that carry its tags. An extrude may name a
/// plane instead.
fn selected_plane(design: &Design, shared: &Shared, component: Option<u64>, holder: Option<u64>, selections: Option<Vec<u64>>, tags_of: fn(&Design, u64) -> Option<Vec<(String, Vec<i32>)>>) -> Result<HeldPlane, (&'static str, &'static str)> {
    let Some(selections) = selections else {
        return Err(("object not read", "names an object that is not read"));
    };
    let [selection] = selections[..] else {
        return Err(("not one object", "names no object or several"));
    };
    let found = match design.group(selection) {
        FACES_PROFILE => {
            let [recipe] = design.refs_of(selection, RECIPE)[..] else {
                return Err(("face not read", "names an object whose recipe is not found"));
            };
            // the face as it was picked says itself where it lies, its recipe only that it is one
            let numbers = component.and_then(|c| Some((c, face_copies(design, selection)?)));
            let copied = numbers.filter(|_| is_face_recipe(design, recipe)).and_then(|(c, numbers)| {
                numbered_faces(shared.stored.get_or_init(|| (shared.faces)()), shared.kept.get_or_init(|| kept_records(design)), c, &numbers)
            });
            match copied.as_deref().and_then(copied_plane) {
                Some(plane) => plane?,
                None => {
                    let Some(tags) = tags_of(design, recipe) else {
                        return Err(("face not read", "names an object whose recipe is not read or is no face's"));
                    };
                    let (point, normal) = tagged_plane(shared.stored.get_or_init(|| (shared.faces)()), &tags)?;
                    HeldPlane { point, normal, outward: false }
                }
            }
        }
        BODY_SELECTION => return Err(("a body", "names a body")),
        // an origin plane or a construction plane, as a Mirror's
        PLANE_SELECTION if component.is_some() => {
            let ([point, u, v], _) = selection_plane(design, selection).ok_or(("selection without a plane", "names an object that is no face and no plane"))?;
            HeldPlane { point, normal: cross(u, v), outward: false }
        }
        _ => return Err(("selection of another class", "names an object by a selection that is not read")),
    };
    let HeldPlane { point, normal, outward } = found;
    // a face of another component: where that stood when the feature was made
    match holder.and_then(|h| transform(design, h)).filter(|t| !alike(t, &IDENTITY)) {
        Some(t) => Ok(HeldPlane { point: carried(&t, point.map(|c| c / MM)).map(|c| c * MM), normal: turned(&t, normal), outward }),
        None => Ok(HeldPlane { point, normal, outward }),
    }
}

/// A Combine's header (docs/fusion/FORMAT.md "Combine").
#[derive(Debug, PartialEq)]
struct CombineRecord {
    /// 0 join, 1 cut, 2 by elimination intersect (not proved).
    operation: u32,
    keep: bool,
    /// The result goes into a component of its own.
    component: bool,
    /// It names bodies of other components: the list in front holds something, or the
    /// GUID is set.
    foreign: bool,
    /// One holder for each tool, and the target's.
    tools: Vec<u64>,
    target: u64,
}

fn combine_record(design: &Design, id: u64) -> Option<CombineRecord> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let list = |c: &mut Cursor| -> Option<Vec<Option<u64>>> {
        let n = c.count(1)?;
        (0..n).map(|_| Some(design.reference(c)?.id())).collect()
    };
    let operation = c.u32()?;
    let removed = list(&mut c)?;
    let (keep, component) = (c.u8()?, c.u8()?);
    if operation > 2 || keep > 1 || component > 1 {
        return None;
    }
    for _ in 0..c.count(9)? {
        design.reference(&mut c)?;
        c.take(8)?;
    }
    // lists up to the GUID: the tools' holders, body records, the target's holder
    let mut lists = Vec::new();
    let guid = loop {
        let at = d.get(c.p..c.p + 22)?;
        if at[..4] == 36u32.to_le_bytes() && at[4] > 1 && at[5] == 0 && at[20] == b'-' {
            break c.s16()?;
        }
        lists.push(list(&mut c)?);
        if lists.len() > 8 {
            return None;
        }
    };
    if c.take(3)? != [0, 0, 0] || lists.len() < 3 {
        return None;
    }
    let holders = |l: &[Option<u64>]| l.iter().map(|h| h.filter(|h| design.group(*h) == PROFILE)).collect::<Option<Vec<u64>>>();
    let tools = holders(&lists[0]).filter(|l| !l.is_empty())?;
    let target = holders(&lists[lists.len() - 1]).filter(|l| l.len() == 1)?[0];
    let foreign = !removed.is_empty() || guid.chars().any(|c| c != '0' && c != '-');
    Some(CombineRecord { operation, keep: keep == 1, component: component == 1, foreign, tools, target })
}

/// A body record's body, the feature that made it, and whether its first byte says the
/// body is gone (used up or removed later).
fn body_record(design: &Design, id: u64) -> Option<(u64, u64, bool)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: 19 };
    if c.take(2)? != [0, 0] {
        return None;
    }
    // its GUID, as wide text or as bytes
    if *d.get(c.p + 5)? == 0 {
        c.s16()?;
    } else {
        c.s8()?;
    }
    let gone = c.take(2)?[0] == 1;
    let body = design.reference(&mut c)?.id().filter(|b| design.group(*b) == BODY)?;
    Some((body, design.reference(&mut c)?.id()?, gone))
}

/// A Move's record (docs/fusion/FORMAT.md "Move").
#[derive(Debug, PartialEq)]
struct MoveRecord {
    /// How the motion was given: 0 by distances, 1 by an angle about an axis, 2 from a
    /// point to a point, 5 freely.
    kind: u32,
    /// The motion, rows of four, lengths in cm; none: the object stores none.
    matrix: Option<[f64; 16]>,
    /// The holder of the selections of its bodies.
    holder: u64,
    /// The parameter items that place it.
    parameters: usize,
}

fn move_record(design: &Design, id: u64) -> Option<MoveRecord> {
    let [transform] = design.refs_of(id, TRANSFORM)[..] else { return None };
    let [holder] = design.refs_of(id, PROFILE)[..] else { return None };
    // the motion ends seven bytes in front of the transform's reference to the Move; the
    // byte in front of it says 1 when there is none
    let d = design.bytes(transform);
    let mut mark = vec![0, 0, 1, 0, 0, 0, 0, 1];
    mark.extend(id.to_le_bytes());
    let end = find(d, &mark, structure::header(d, transform)?.1)?;
    let (kind_at, matrix) = if *d.get(end.checked_sub(1)?)? == 1 {
        (end.checked_sub(5)?, None)
    } else {
        let at = end.checked_sub(129)?;
        if d[at] != 0 {
            return None;
        }
        let mut c = Cursor { d, p: at + 1 };
        (at.checked_sub(4)?, Some(f64s::<16>(&mut c)?))
    };
    let kind = Cursor { d, p: kind_at }.u32()?;
    if !matches!(kind, 0 | 1 | 2 | 5) {
        return None;
    }
    let parameters = design.refs_of(transform, ITEM).len();
    Some(MoveRecord { kind, matrix, holder, parameters })
}

/// A Mirror's record (docs/fusion/FORMAT.md "Mirror").
#[derive(Debug, PartialEq)]
struct MirrorRecord {
    /// Whether each copy joins the body it is of; else each is a new body.
    join: bool,
    /// The body records of the copies.
    made: Vec<u64>,
    /// The holder of the selections of what it mirrors, and the holder of its plane.
    objects: u64,
    plane: u64,
    /// What it mirrors: 2 bodies, 1 features, 0 faces.
    kind: u32,
}

fn mirror_record(design: &Design, id: u64) -> Option<MirrorRecord> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    // attributes: none seen
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let definition = design.reference(&mut c)?.id().filter(|r| design.group(*r) == MIRROR_DEFINITION)?;
    design.reference(&mut c)?.id().filter(|r| design.group(*r) == "8DB90DAE")?;
    // the body records, in the newest layout behind a u32 0: the layout is the one
    // whose list ends at eight zero bytes and the GUID of zeros
    let list = |skip: usize| {
        let mut c = Cursor { d, p: c.p };
        if c.take(skip)?.iter().any(|b| *b != 0) {
            return None;
        }
        let mut made = Vec::new();
        for _ in 0..c.count(11)? {
            made.push(design.reference(&mut c)?.id().filter(|r| design.group(*r) == BODY_RECORD)?);
        }
        (c.take(8)? == [0; 8] && c.s16()?.len() == 36).then_some(made)
    };
    let made = list(0).or_else(|| list(4))?;
    // the definition: two bytes, then (not in the oldest layout) the join flag and the
    // parameter item or none, then the plane's holder; its last holder is the objects'
    let d = design.bytes(definition);
    let mut c = Cursor { d, p: structure::header(d, definition)?.1 };
    if c.take(2)? != [0; 2] {
        return None;
    }
    let holder = |c: &mut Cursor| design.reference(c).and_then(Ref::id).filter(|r| design.group(*r) == PROFILE);
    let mut old = Cursor { d, p: c.p };
    let (join, plane) = match holder(&mut old) {
        Some(plane) => {
            c.p = old.p;
            (false, plane)
        }
        None => {
            let join = match c.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            if design.reference(&mut c)?.id().is_some_and(|r| design.group(r) != ITEM) {
                return None;
            }
            (join, holder(&mut c)?)
        }
    };
    let holders = design.refs_of(definition, PROFILE);
    let [first, objects] = holders[..] else { return None };
    if first != plane || design.refs_of(definition, MIRROR) != [id] {
        return None;
    }
    // the kind: the u32 in front of the bytes 1, 1, 0, 0, 0, 2 that every definition
    // has, or in front of the four bytes ff that the later layouts put between them
    let mut at = find(d, &[1, 1, 0, 0, 0, 2], c.p)?;
    if d.get(at.checked_sub(4)?..at)? == [0xff; 4] {
        at -= 4;
    }
    let kind = Cursor { d, p: at.checked_sub(4)? }.u32()?;
    if kind > 2 {
        return None;
    }
    Some(MirrorRecord { join, made, objects, plane, kind })
}

/// A rectangular pattern's record (docs/fusion/FORMAT.md "RectangularPattern").
#[derive(Debug, PartialEq)]
struct PatternRecord {
    /// The body records of the copies.
    made: Vec<u64>,
    /// The parameter items of the two counts and of the two distances.
    counts: [u64; 2],
    distances: [u64; 2],
    /// The second direction as the pattern runs it; zeros when it has one row.
    vector: [f64; 3],
    /// Whether the instances stand on both sides, for each direction.
    symmetric: [bool; 2],
    /// The direction objects; the second none when the pattern names one direction.
    directions: (u64, Option<u64>),
    /// What it patterns: 2 bodies, 1 features, 0 faces.
    kind: u32,
    /// The u32 in front of the kind: 2 in most, not understood.
    option: u32,
    /// Whether a distance is the way from the first instance to the last; else the step
    /// between neighbours.
    extent: bool,
    /// The holder of the selections of what it patterns; none in a few.
    objects: Option<u64>,
    /// The keys of the instances left out.
    suppressed: Vec<u32>,
}

/// The start of a pattern's record, the same in both kinds: its definition, of the class
/// `group`, and the body records of the copies.
fn pattern_head(design: &Design, id: u64, group: &str) -> Option<(u64, Vec<u64>)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    // attributes: none seen
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    let definition = design.reference(&mut c)?.id().filter(|r| design.group(*r) == group)?;
    design.reference(&mut c)?.id().filter(|r| design.group(*r) == "8DB90DAE")?;
    // the body records as a Mirror's: in the newest layout behind a u32 0
    let list = |skip: usize| {
        let mut c = Cursor { d, p: c.p };
        if c.take(skip)?.iter().any(|b| *b != 0) {
            return None;
        }
        let mut made = Vec::new();
        for _ in 0..c.count(11)? {
            made.push(design.reference(&mut c)?.id().filter(|r| design.group(*r) == BODY_RECORD)?);
        }
        (c.take(8)? == [0; 8] && c.s16()?.len() == 36).then_some(made)
    };
    Some((definition, list(0).or_else(|| list(4))?))
}

fn pattern_record(design: &Design, id: u64) -> Option<PatternRecord> {
    let (definition, made) = pattern_head(design, id, PATTERN_DEFINITION)?;
    // nothing in the definition says how many zero bytes its newest layouts have behind
    // the body records: the layout is the one that ends where the object ends
    let late = match design.class_version(definition) {
        2 => false,
        3 => true,
        _ => return None,
    };
    let gaps: &[usize] = if late { &[4, 8] } else { &[0] };
    gaps.iter().find_map(|gap| pattern_definition(design, id, definition, late, *gap, &made))
}

fn pattern_definition(design: &Design, id: u64, definition: u64, late: bool, gap: usize, made: &[u64]) -> Option<PatternRecord> {
    let d = design.bytes(definition);
    let mut c = Cursor { d, p: structure::header(d, definition)?.1 };
    let of = |c: &mut Cursor, group: &str| design.reference(c)?.id().filter(|r| design.group(*r) == group);
    // none, or one of the class
    let may = |c: &mut Cursor, group: &str| match design.reference(c)?.id() {
        Some(r) if design.group(r) == group => Some(Some(r)),
        Some(_) => None,
        None => Some(None),
    };
    let flag = |c: &mut Cursor| match c.u8()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    if c.u8()? != 1 || c.u32()? != 2 {
        return None;
    }
    let count1 = of(&mut c, COUNT_ITEM)?;
    if c.u32()? != 0 {
        return None;
    }
    let count2 = of(&mut c, COUNT_ITEM)?;
    if c.take(5)? != [0; 5] || late && (c.u32()? != 0 || c.u32()? != u32::MAX) {
        return None;
    }
    let vector = f64s::<3>(&mut c)?;
    let distances = [of(&mut c, ITEM)?, of(&mut c, ITEM)?];
    let symmetric = [flag(&mut c)?, flag(&mut c)?];
    if of(&mut c, COUNT_ITEM)? != count2 {
        return None;
    }
    let directions = (of(&mut c, DIRECTION)?, may(&mut c, DIRECTION)?);
    // the bodies a pattern of features or faces changes
    for _ in 0..c.count(11)? {
        of(&mut c, BODY_RECORD)?;
    }
    if c.take(gap)?.iter().any(|b| *b != 0) {
        return None;
    }
    let (option, kind) = (c.u32()?, c.u32()?);
    if option > 2 || kind > 2 || late && c.u32()? != u32::MAX {
        return None;
    }
    let extent = flag(&mut c)?;
    // the instances: a key, a u32 and an id each; then their objects
    for _ in 0..c.count(16)? {
        c.take(16)?;
    }
    for _ in 0..c.count(11)? {
        of(&mut c, PATTERN_INSTANCE)?;
    }
    if of(&mut c, COUNT_ITEM)? != count1 || design.reference(&mut c)?.id()? != id {
        return None;
    }
    let objects = may(&mut c, PROFILE)?;
    let mut suppressed = Vec::new();
    for _ in 0..c.count(4)? {
        suppressed.push(c.u32()?);
    }
    (c.p == d.len()).then(|| PatternRecord { made: made.to_vec(), counts: [count1, count2], distances, vector, symmetric, directions, kind, option, extent, objects, suppressed })
}

/// The place (i, j) of a rectangular pattern's instance by its key, both counted from 0
/// (docs/fusion/FORMAT.md "RectangularPattern"). None: 0, which no instance has.
fn instance(key: u32) -> Option<[u32; 2]> {
    let key = u64::from(key);
    let mut s = 0u64;
    while (s + 1) * (s + 2) / 2 < key {
        s += 1;
    }
    let j = ((s + 1) * (s + 2) / 2).checked_sub(key).filter(|j| *j <= s)?;
    Some([(s - j) as u32, j as u32])
}

/// What a pattern or a Mirror of features needs to find those it repeats.
struct Repeated<'k> {
    /// The component's features and the place of the pattern or Mirror among them.
    list: &'k [u64],
    place: usize,
    /// Where the written features of each one begin, the pattern's own last.
    starts: &'k [(u64, usize)],
    /// Whether the reading goes on past a refusal.
    past: bool,
}

impl Repeated<'_> {
    /// The places among the written `features` of those that stand for the `held` ones, their
    /// sketches left aside. A Mirror or pattern among them stands for its copies, not for what it
    /// copied, in Fusion as in SolidCraft (docs/fusion/FORMAT.md "Mirror", "A Mirror or pattern
    /// of a Mirror or pattern"). Else (what, the sentence's end).
    fn places(&self, design: &Design, held: &[u64], features: &[Feature]) -> Result<Vec<usize>, (&'static str, String)> {
        let mut out = Vec::new();
        for &g in held {
            let kind = KINDS.iter().find(|k| k.0 == design.group(g)).map_or("a feature that is not read", |k| k.1);
            if !matches!(design.group(g), EXTRUDE | REVOLVE | BOX | CYLINDER | FILLET | CHAMFER | HOLE | MIRROR | PATTERN | CIRCULAR) {
                return Err((kind, format!("repeats the feature {g} ({kind}), which SolidCraft does not take in a mirror or pattern")));
            }
            let Some(k) = self.starts.iter().position(|s| s.0 == g).filter(|k| k + 1 < self.starts.len()) else {
                if self.past && self.list[..self.place].contains(&g) {
                    // reading on past a refusal: the feature was stepped over
                    continue;
                }
                return Err(("of another component", "repeats a feature that is not one before it in its component".into()));
            };
            let own = self.starts[k].1..self.starts[k + 1].1;
            let of_bodies = |at: usize| matches!(&features[at], Feature::Mirror { bodies, .. } | Feature::Pattern { bodies, .. } | Feature::Circular { bodies, .. } if !bodies.is_empty());
            if own.clone().any(of_bodies) {
                return Err(("copies of whole bodies", format!("repeats the feature {g} ({kind}), which copies whole bodies: what its copies are is not proved")));
            }
            out.extend(own.filter(|at| !matches!(features[*at], Feature::Sketch { .. })));
        }
        out.sort_unstable();
        Ok(out)
    }
}

/// The transform a pattern's direction object names: its numbers are in the coordinates of
/// the component of the edge or axis (docs/fusion/FORMAT.md "RectangularPattern"). None: one is
/// named that is not read.
fn direction_transform(design: &Design, id: u64) -> Option<[f64; 16]> {
    if design.refs_of(id, HOLDER_TRANSFORM).is_empty() { Some(IDENTITY) } else { transform(design, id) }
}

/// The direction a pattern's direction object holds, of length 1, in the coordinates of the
/// pattern's component: that of the edge or axis it was taken from, in either sense.
fn pattern_direction(design: &Design, id: u64) -> Option<[f64; 3]> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    c.take(2)?;
    // 8 a piece of a line (a point, the way to its end), 16 a line (a point, a direction)
    if !matches!(c.u32()?, 8 | 16) {
        return None;
    }
    let [_, _, _, x, y, z] = f64s::<6>(&mut c)?;
    let [x, y, z] = turned(&direction_transform(design, id)?, [x, y, z]);
    let length = (x * x + y * y + z * z).sqrt();
    (length > 1e-9).then(|| [x / length, y / length, z / length])
}

/// A circular pattern's record and its definition (docs/fusion/FORMAT.md "CircularPattern").
#[derive(Debug, PartialEq)]
struct CircularRecord {
    /// The body records of the copies.
    made: Vec<u64>,
    /// The parameter items of the count and of the angle.
    count: u64,
    angle: u64,
    axis: u64,
    /// What it patterns: 2 bodies, 1 features, 0 faces.
    kind: u32,
    /// The u32 in front of the kind, not understood.
    option: u32,
    /// The keys of its instances but the first.
    keys: Vec<u32>,
    /// The holder of the selections of what it patterns; none in one.
    objects: Option<u64>,
    /// The keys of the instances left out.
    suppressed: Vec<u32>,
}

fn circular_record(design: &Design, id: u64) -> Option<CircularRecord> {
    let (definition, made) = pattern_head(design, id, CIRCULAR_DEFINITION)?;
    if design.class_version(definition) != 0 {
        return None;
    }
    // as a rectangular pattern's: the layout is the one that ends where the object ends
    [(0, false), (4, true), (8, true)].iter().find_map(|(gap, late)| circular_definition(design, id, definition, *gap, *late, &made))
}

fn circular_definition(design: &Design, id: u64, definition: u64, gap: usize, late: bool, made: &[u64]) -> Option<CircularRecord> {
    let d = design.bytes(definition);
    let mut c = Cursor { d, p: structure::header(d, definition)?.1 };
    let of = |c: &mut Cursor, group: &str| design.reference(c)?.id().filter(|r| design.group(*r) == group);
    if c.take(3)? != [0; 3] {
        return None;
    }
    let angle = of(&mut c, ITEM)?;
    let axis = of(&mut c, DIRECTION)?;
    // the bodies a pattern of features changes; a null one was seen
    for _ in 0..c.count(1)? {
        if design.reference(&mut c)?.id().is_some_and(|r| design.group(r) != BODY_RECORD) {
            return None;
        }
    }
    if c.take(gap)?.iter().any(|b| *b != 0) {
        return None;
    }
    let (option, kind) = (c.u32()?, c.u32()?);
    // a byte that is 1 in every sample
    if option > 2 || kind > 2 || late && c.u32()? != u32::MAX || c.u8()? != 1 {
        return None;
    }
    // the instances: a key, a u32 and an id each; then their objects
    let mut keys = Vec::new();
    for _ in 0..c.count(16)? {
        keys.push(c.u32()?);
        c.take(12)?;
    }
    for _ in 0..c.count(11)? {
        of(&mut c, PATTERN_INSTANCE)?;
    }
    let count = of(&mut c, COUNT_ITEM)?;
    if design.reference(&mut c)?.id()? != id {
        return None;
    }
    let objects = match design.reference(&mut c)?.id() {
        Some(r) if design.group(r) != PROFILE => return None,
        r => r,
    };
    let mut suppressed = Vec::new();
    for _ in 0..c.count(4)? {
        suppressed.push(c.u32()?);
    }
    (c.p == d.len()).then(|| CircularRecord { made: made.to_vec(), count, angle, axis, kind, option, keys, objects, suppressed })
}

/// The line a circular pattern turns about, from its axis object: a point in cm and a unit
/// vector.
fn circular_axis(design: &Design, id: u64) -> Option<([f64; 3], [f64; 3])> {
    let direction = pattern_direction(design, id)?;
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    c.take(2 + 4)?;
    let point = carried(&direction_transform(design, id)?, f64s::<3>(&mut c)?);
    point.iter().chain(&direction).all(|x| x.is_finite()).then_some((point, direction))
}

/// The instances a circular pattern of `n` leaves out. Its instances have the keys 2, 3, ...
/// (1 is what is patterned); keys past the count stay from a time when it was larger and stand
/// for nothing. None when the keys are others or too few.
fn left_out(keys: &[u32], suppressed: &[u32], n: u32) -> Option<Vec<u32>> {
    let known = keys.iter().copied().eq((2..).take(keys.len())) && keys.len() + 1 >= n as usize && suppressed.iter().all(|k| keys.contains(k));
    known.then(|| suppressed.iter().copied().filter(|k| *k <= n).collect())
}

/// The features a pattern's holder names, each selection one; `None` when a selection is of
/// another class or names no feature.
fn held_features(design: &Design, holder: u64) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    for selection in listed(design, holder)? {
        let feature = held_feature(design, selection).filter(|f| !out.contains(f))?;
        out.push(feature);
    }
    Some(out)
}

/// The feature a selection of a pattern's holder names.
fn held_feature(design: &Design, selection: u64) -> Option<u64> {
    let [name] = design.refs_of(selection, PLANE_NAME)[..] else { return None };
    if design.group(selection) != PLANE_SELECTION {
        return None;
    }
    // the name object holds the feature's object id
    let d = design.bytes(name);
    let feature = Cursor { d, p: structure::header(d, name)?.1 + 2 }.u64()?;
    design.is_feature(feature).then_some(feature)
}

/// The plane the one selection of a Mirror's plane holder names: a point (mm) and two
/// directions in it, and the origin plane it is when the selection names one.
fn mirror_plane(design: &Design, holder: u64) -> Option<([[f64; 3]; 3], Option<&'static str>)> {
    let [selection] = listed(design, holder)?[..] else { return None };
    selection_plane(design, selection)
}

/// The plane the selection `selection` names, as [`mirror_plane`] gives it.
fn selection_plane(design: &Design, selection: u64) -> Option<([[f64; 3]; 3], Option<&'static str>)> {
    if design.group(selection) != PLANE_SELECTION {
        return None;
    }
    let [frame] = design.refs_of(selection, FRAME)[..] else { return None };
    let d = design.bytes(frame);
    let mut c = Cursor { d, p: structure::header(d, frame)?.1 };
    if c.take(3)? != [0; 3] {
        return None;
    }
    let [o, u, v] = [f64s::<3>(&mut c)?, f64s::<3>(&mut c)?, f64s::<3>(&mut c)?];
    if (dot(u, u) - 1.0).abs() > 1e-9 || (dot(v, v) - 1.0).abs() > 1e-9 || dot(u, v).abs() > 1e-9 || o.iter().any(|x| !x.is_finite()) {
        return None;
    }
    // an origin plane: the selection's name object holds the plane's object id
    let named = design.refs_of(selection, PLANE_NAME);
    let object = named.first().and_then(|n| {
        let d = design.bytes(*n);
        Cursor { d, p: structure::header(d, *n)?.1 + 2 }.u64()
    });
    let n = cross(u, v);
    let origin = object.filter(|p| design.group(*p) == ORIGIN_PLANE && dot(o, n).abs() < 1e-9).and_then(|_| {
        let axis = (0..3).find(|k| (n[*k].abs() - 1.0).abs() < 1e-9)?;
        Some(["YZ", "XZ", "XY"][axis])
    });
    Some(([o.map(|x| x * MM), u, v], origin))
}

/// A Split's record (docs/fusion/FORMAT.md "Split").
#[derive(Debug, PartialEq)]
struct SplitRecord {
    /// The holders of its tools.
    tools: Vec<u64>,
    /// The body records of the pieces it made.
    made: Vec<u64>,
    /// The holders of the bodies it split.
    bodies: Vec<u64>,
}

fn split_record(design: &Design, id: u64) -> Option<SplitRecord> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    // probably whether the tool is extended: a plane has no end
    if c.u8()? > 1 || c.u32()? != 1 {
        return None;
    }
    design.reference(&mut c)?;
    c.take(8)?;
    // lists up to the GUID: the tools' holders, an empty one or none, the pieces' records, an
    // empty one, the holders of the bodies split
    let mut lists: Vec<Vec<Option<u64>>> = Vec::new();
    loop {
        let at = d.get(c.p..c.p + 22)?;
        if at[..4] == 36u32.to_le_bytes() && at[4] > 1 && at[5] == 0 && at[20] == b'-' {
            c.s16()?;
            break;
        }
        let n = c.count(1)?;
        lists.push((0..n).map(|_| Some(design.reference(&mut c)?.id())).collect::<Option<Vec<_>>>()?);
        if lists.len() > 5 {
            return None;
        }
    }
    let (tools, made, bodies) = match &lists[..] {
        [tools, made, none, bodies] if none.is_empty() => (tools, made, bodies),
        [tools, first, made, none, bodies] if first.is_empty() && none.is_empty() => (tools, made, bodies),
        _ => return None,
    };
    let all = |list: &[Option<u64>], group: &str| list.iter().map(|r| r.filter(|r| design.group(*r) == group)).collect::<Option<Vec<u64>>>();
    let record = SplitRecord { tools: all(tools, PROFILE)?, made: all(made, BODY_RECORD)?, bodies: all(bodies, PROFILE)? };
    (c.take(3)? == [0, 0, 0] && !record.tools.is_empty()).then_some(record)
}

/// The body records the holders `holders` of a Split name, each selection one; `None` when
/// one is not read.
fn split_bodies(design: &Design, holders: &[u64]) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    for holder in holders {
        for selection in selections(design, *holder)? {
            match design.refs_of(selection, BODY_RECORD)[..] {
                [record] => out.push(record),
                _ => return None,
            }
        }
    }
    Some(out)
}

/// What a Split does (docs/fusion/FORMAT.md "Split").
#[derive(Debug, PartialEq)]
struct SplitParts {
    /// The records of the bodies it cuts.
    bodies: Vec<u64>,
    /// The records of the pieces it made: of several bodies one each, in their order.
    made: Vec<u64>,
    by: SplitBy,
}

#[derive(Debug, PartialEq)]
enum SplitBy {
    /// Planes as [`Cut::Planes`] has them, and whether the side the body keeps, or which
    /// piece has which record, is taken without a proof.
    Planes(Vec<[[f64; 3]; 3]>, bool),
    /// Curves of a sketch: the sketch object and the curves' numbers, in the file's order.
    Curves(u64, Vec<u64>),
}

/// What the Split `id` gives; else (what, the sentence's end). `faces`: the design's stored
/// faces.
fn split_parts<'f>(design: &Design, id: u64, faces: impl Fn() -> &'f [StoredFace]) -> Result<SplitParts, (&'static str, &'static str)> {
    let s = split_record(design, id).ok_or(("record not read", "has a record that is not read"))?;
    let bodies = split_bodies(design, &s.bodies).unwrap_or_default();
    if bodies.is_empty() {
        return Err(("body not found", "names no body that is found"));
    }
    if s.made.is_empty() {
        return Err(("no piece", "made no new body"));
    }
    if s.made.iter().any(|piece| body_record(design, *piece).is_none_or(|b| b.1 != id)) {
        return Err(("record not read", "names a new body that is not its own"));
    }
    let mut tools: Vec<(u64, u64)> = Vec::new();
    for holder in &s.tools {
        let selections = listed(design, *holder).filter(|l| !l.is_empty());
        tools.extend(selections.ok_or(("plane not read", "cuts by something that is not read"))?.into_iter().map(|s| (*holder, s)));
    }
    let curve = |s: u64| design.group(s) == PLANE_SELECTION && design.refs_of(s, PLANE_NAME).is_empty() && design.refs_of(s, FRAME).is_empty();
    let by = match tools.iter().filter(|t| curve(t.1)).count() {
        0 => {
            let planes = tools.iter().map(|(holder, s)| split_plane(design, &faces, *holder, *s)).collect::<Result<Vec<_>, _>>()?;
            // one after the other they part a body into one piece more than they are
            let apart = bodies.len() > 1 || s.made.len() <= planes.len();
            SplitBy::Planes(planes, !apart)
        }
        n if n == tools.len() => split_curves(design, &tools)?,
        _ => return Err(("several tools", "cuts by sketch curves and by planes or faces")),
    };
    if bodies.len() > 1 && (bodies.len() != s.made.len() || matches!(&by, SplitBy::Planes(p, _) if p.len() > 1)) {
        return Err(("several bodies", "cuts several bodies into pieces that are not told apart"));
    }
    Ok(SplitParts { bodies, made: s.made, by })
}

/// The plane the selection `selection` of the holder `holder` of a Split's tool names,
/// **turned round**: Fusion leaves the body split on the side against the plane's u × v, or
/// against the face's outward normal, and SolidCraft on the side the normal points to
/// (docs/fusion/MAPPING.md "Split"). Both are in the coordinates of the component that has
/// them, and the holder's transform takes them to the Split's. Else (what, the sentence's end).
fn split_plane<'f>(design: &Design, faces: impl FnOnce() -> &'f [StoredFace], holder: u64, selection: u64) -> Result<[[f64; 3]; 3], (&'static str, &'static str)> {
    // how the plane's or the face's component stood to the Split's when the Split was made
    let moved = || transform(design, holder).ok_or(("transform not read", "cuts by a plane or a face whose place in the component is not read"));
    match design.group(selection) {
        BODY_SELECTION => Err(("tool is a body", "cuts by a body, which SolidCraft's split does not take")),
        PLANE_SELECTION => {
            let ([o, u, v], _) = selection_plane(design, selection).ok_or(("plane not read", "cuts by a plane that is not read"))?;
            let t = moved()?;
            Ok([carried(&t, o.map(|c| c / MM)).map(|c| c * MM), turned(&t, v), turned(&t, u)])
        }
        FACES_PROFILE => {
            let [recipe] = design.refs_of(selection, RECIPE)[..] else {
                return Err(("face not read", "cuts by a face whose recipe is not found"));
            };
            let tags = recipe_whole_face(design, recipe).ok_or(("face not read", "cuts by a face whose recipe is not read"))?;
            let (point, outward) = kept_plane(faces(), &tags)?;
            let t = moved()?;
            Ok(face_plane(carried(&t, point.map(|c| c / MM)).map(|c| c * MM), turned(&t, outward).map(|c| -c)))
        }
        _ => Err(("plane not read", "cuts by a selection of a class that is not read")),
    }
}

/// The planes the lines `lines` of a Split stand for, each its start (mm), its direction and
/// its sketch's normal; none: they are not parallel ([`split_curves`]).
fn split_lines(lines: &[[[f64; 3]; 3]]) -> Option<SplitBy> {
    let [o, along, normal] = lines[0];
    let parallel = |l: &[[f64; 3]; 3]| (dot(l[1], along).abs() - 1.0).abs() < 1e-9 && (dot(l[2], normal) - 1.0).abs() < 1e-9;
    let aside = |l: &[[f64; 3]; 3]| dot([0, 1, 2].map(|k| l[0][k] - o[k]), cross(normal, along)).abs();
    if !lines.iter().all(parallel) {
        return None;
    }
    Some(match lines.len() {
        1 => SplitBy::Planes(vec![[o, normal, along]], false),
        _ if lines.iter().all(|l| aside(l) < 1e-6) => SplitBy::Planes(vec![[o, along, normal]], true),
        _ => SplitBy::Planes(lines.iter().map(|[o, along, normal]| [*o, *normal, *along]).collect(), true),
    })
}

/// What the sketch curves `tools` (each its holder and its selection) of a Split cut by:
/// one line, or lines one behind the other, the plane through them square to their sketch;
/// parallel lines a plane each; else the curves. A line alone leaves the body split on its
/// left as seen against the sketch's normal, the first of several on its right; of parallel
/// ones each is taken as alone.
fn split_curves(design: &Design, tools: &[(u64, u64)]) -> Result<SplitBy, (&'static str, &'static str)> {
    let unread = ("sketch curve not read", "cuts by a sketch curve that is not read");
    let mut lines: Vec<Option<[[f64; 3]; 3]>> = Vec::new();
    let mut picks: Vec<(u64, u64)> = Vec::new();
    let mut stood = true;
    for (holder, selection) in tools {
        let (picked, _) = line_selection(design, *selection).ok_or(unread)?;
        let d = design.bytes(picked);
        if design.group(picked) != SKETCH_PICK || !matches!(d.len(), 45 | 49) {
            return Err(unread);
        }
        // the sketch and the curve's number: the last two fields
        let mut c = Cursor { d, p: d.len() - 16 };
        let pick = (c.u64().ok_or(unread)?, c.u64().ok_or(unread)?);
        if picks.contains(&pick) {
            return Err(unread);
        }
        picks.push(pick);
        let t = transform(design, *holder).ok_or(("transform not read", "cuts by a sketch curve whose place in the component is not read"))?;
        stood &= alike(&t, &IDENTITY);
        // its start (mm), its direction, the sketch's normal
        lines.push(picked_line(design, picked).zip(sketch_frame(design, pick.0)).and_then(|((start, along), frame)| {
            let long = dot(along, along).sqrt();
            let normal = turned(&frame, [0.0, 0.0, 1.0]);
            (long > 1e-9).then(|| [carried(&t, start).map(|c| c * MM), turned(&t, along.map(|c| c / long)), turned(&t, normal)])
        }));
    }
    if let Some(by) = lines.into_iter().collect::<Option<Vec<_>>>().and_then(|l| split_lines(&l)) {
        return Ok(by);
    }
    if !stood {
        return Err(("sketch of a component that stood elsewhere", "cuts by curves of a sketch of a component that stood elsewhere"));
    }
    if picks.iter().any(|p| p.0 != picks[0].0) {
        return Err(("curves of several sketches", "cuts by curves of several sketches"));
    }
    Ok(SplitBy::Curves(picks[0].0, picks.into_iter().map(|p| p.1).collect()))
}

/// The single curves a thin extrude's holders `holders` name (FORMAT.md "Extrude", "A thin
/// extrude"): their sketch and, of each holder, the numbers of its curves in the file's order.
fn thin_curves(design: &Design, holders: &[u64]) -> Result<(u64, Vec<Vec<u64>>), (&'static str, &'static str)> {
    let unread = ("sketch curve not read", "names a sketch curve that is not read");
    let mut sketch = None;
    let mut chains: Vec<Vec<u64>> = Vec::new();
    for holder in holders {
        let mut chain = Vec::new();
        for selection in design.refs_of(*holder, PLANE_SELECTION) {
            let (picked, _) = line_selection(design, selection).ok_or(unread)?;
            let d = design.bytes(picked);
            if design.group(picked) != SKETCH_PICK || !matches!(d.len(), 45 | 49) {
                return Err(unread);
            }
            // the sketch and the curve's number: the last two fields
            let mut c = Cursor { d, p: d.len() - 16 };
            let (of, number) = (c.u64().ok_or(unread)?, c.u64().ok_or(unread)?);
            if *sketch.get_or_insert(of) != of {
                return Err(("curves of several sketches", "its curves are of several sketches"));
            }
            if chains.iter().flatten().chain(&chain).any(|n| *n == number) {
                return Err(unread);
            }
            chain.push(number);
        }
        // the holder of the bodies it acts on
        if chain.is_empty() {
            continue;
        }
        if !transform(design, *holder).is_some_and(|t| alike(&t, &IDENTITY)) {
            return Err(("sketch of a component that stood elsewhere", "its curves are of a sketch of a component that stood elsewhere"));
        }
        chains.push(chain);
    }
    sketch.map(|s| (s, chains)).ok_or(("not of single sketch curves", "its profile is not single sketch curves"))
}

/// Of the curves `run` a Split cuts by, in the file's order: the one SolidCraft is given
/// first, and whether it then leaves the name on the side Fusion does not
/// (docs/fusion/MAPPING.md "Split"). SolidCraft keeps the right of the first one's direction,
/// arcs always counterclockwise. Fusion keeps the inside of a closed run, the left of a curve
/// alone and the right of the first of several. `None`: they do not join end to end into one run.
fn split_side(run: &[&Curve]) -> Option<(usize, bool)> {
    if let [one] = run {
        if one.ellipse.is_some() || full(&one.piece) {
            return Some((0, true));
        }
    } else if run.iter().any(|c| c.ellipse.is_some() || full(&c.piece)) {
        return None;
    }
    let points = |c: &&Curve| {
        let mut out: Vec<V2> = (0..=64).map(|k| c.piece.at(f64::from(k) / 64.0)).collect();
        if matches!(c.piece, Piece::Arc { sweep, .. } if sweep < 0.0) {
            out.reverse();
        }
        out
    };
    let traces: Vec<Vec<V2>> = run.iter().map(points).collect();
    // from the first on, at either end: which way round each is run through
    let mut along: Vec<Option<bool>> = vec![None; run.len()];
    let mut way = traces.first()?.clone();
    along[0] = Some(true);
    while let Some((k, at_end, forward)) = (0..run.len()).filter(|k| along[*k].is_none()).find_map(|k| {
        let (a, b) = (traces[k][0], traces[k][64]);
        let (tail, head) = (way[0], way[way.len() - 1]);
        let tried = [(a, head, true, true), (b, head, true, false), (b, tail, false, true), (a, tail, false, false)];
        tried.into_iter().find(|t| near(t.0, t.1, 1e-6)).map(|t| (k, t.2, t.3))
    }) {
        along[k] = Some(forward);
        let mut next = traces[k].clone();
        if !forward {
            next.reverse();
        }
        way = if at_end { [way, next].concat() } else { [next, way].concat() };
    }
    let along: Vec<bool> = along.into_iter().collect::<Option<_>>()?;
    if !near(way[0], way[way.len() - 1], 1e-6) {
        return Some((0, run.len() == 1));
    }
    let twice: f64 = way.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum();
    // the inside is to the right of the curves that run clockwise
    let clockwise = along.iter().position(|forward| *forward == (twice < 0.0));
    Some(clockwise.map_or((0, true), |k| (k, false)))
}

/// Gives the pieces of the Split at `at` their names the other way round: SolidCraft leaves
/// the body's name on the side of its first new piece, so every feature up to the Split calls
/// the body by that piece's name, and the last of the Split's new pieces has the body's.
/// False: a name made from the body's stands in the way.
fn names_exchanged(features: &mut [Feature], at: usize) -> bool {
    let Feature::Split { body, pieces, .. } = &features[at] else { return false };
    let (body, piece) = (body.clone(), pieces[0].clone());
    let derived = format!("{body} (");
    if features[..=at].iter_mut().flat_map(Feature::body_names).any(|n| n.starts_with(&derived)) {
        return false;
    }
    for name in features[..at].iter_mut().flat_map(Feature::body_names).filter(|n| **n == body) {
        name.clone_from(&piece);
    }
    if let Feature::Split { body: cut, pieces, .. } = &mut features[at] {
        *cut = piece;
        pieces.remove(0);
        pieces.push(body);
    }
    true
}

/// The plane of the copies kept alone of the face with exactly the tags `tags`, as (a point
/// in mm, the outward unit normal); else (what, the sentence's end). Only a copy kept alone
/// is the face as it was picked: the face a cut left in a body may have its tags and look the
/// other way.
fn kept_plane(faces: &[StoredFace], tags: &[(String, Vec<i32>)]) -> Result<([f64; 3], [f64; 3]), (&'static str, &'static str)> {
    let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
    let mut found: Option<([f64; 3], [f64; 3])> = None;
    for face in faces.iter().filter(|f| f.alone.is_some() && same(&f.face.tags)) {
        let Some(Surface::Plane { origin, normal, .. }) = &face.face.surface else {
            return Err(("face not planar", "cuts by a face that is not planar"));
        };
        let outward = if face.forward { *normal } else { normal.map(|c| -c) };
        match found {
            None => found = Some((*origin, outward)),
            Some((o, n)) => {
                let off = dot([origin[0] - o[0], origin[1] - o[1], origin[2] - o[2]], n);
                if (dot(n, outward) - 1.0).abs() > 1e-9 || off.abs() > 1e-6 {
                    return Err(("several copies of the face", "cuts by a face the design keeps several copies of, in different places"));
                }
            }
        }
    }
    found.ok_or(("face not stored", "cuts by a face the design keeps no copy of as it was picked"))
}

/// A Mirror's plane: the one its selection names ([`mirror_plane`]), or that of the planar
/// face it names, as the design stores the face ([`held_goal`]); else what is refused.
fn mirror_about(design: &Design, shared: &Shared, holder: u64) -> Result<([[f64; 3]; 3], Option<&'static str>), (String, String)> {
    if let Some(plane) = mirror_plane(design, holder) {
        return Ok(plane);
    }
    let selections = listed(design, holder).filter(|s| s.len() == 1 && design.group(s[0]) == FACES_PROFILE);
    if selections.is_none() {
        return Err(("plane not read".into(), "has a plane that is not read".into()));
    }
    let HeldPlane { point, normal: n, .. } = selected_plane(design, shared, None, Some(holder), selections, recipe_whole_face).map_err(|(what, why)| (format!("about a face: {what}"), format!("mirrors about a face and {why}")))?;
    Ok((face_plane(point, n), None))
}

/// A rigid motion `m` (rows of four, lengths in cm) as SolidCraft's move has it: the axis
/// and the angle (radians) of its turn about the origin and the shift behind it in mm;
/// `None` when it is no rigid motion.
fn motion(m: &[f64; 16]) -> Option<([f64; 3], f64, [f64; 3])> {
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
    Some((axis.map(|x| x / length), std::f64::consts::PI, translate))
}

/// Whether the body object `d` is a base feature's own body (its tag, in front of the
/// object's fields: docs/fusion/FORMAT.md "Base features").
fn own_body(d: &[u8]) -> bool {
    find(&d[..d.len().min(160)], b"BASEFEAT_PM_BODY_REF", 0).is_some()
}

/// The one body record the holder of a Combine's body names.
fn held_body(design: &Design, holder: u64) -> Option<u64> {
    let [selection] = selections(design, holder)?[..] else { return None };
    let records = design.refs_of(selection, BODY_RECORD);
    (records.len() == 1).then(|| records[0])
}

/// Whether Fusion could not compute the feature `f`: its message object says so
/// (docs/fusion/FORMAT.md "A feature's message"). Such a feature left every body as it was.
fn failed(design: &Design, f: u64) -> bool {
    ![SKETCH_FEATURE, SKETCH].contains(&design.group(f)) && !is_imported(design.group(f)) && in_error(design, f)
}

/// Whether a message object of `id` says that something could not be computed.
fn in_error(design: &Design, id: u64) -> bool {
    const ERROR: u32 = 3;
    design.refs_of(id, MESSAGES).iter().any(|m| messages(design, *m).is_some_and(|(of, level)| of > 0 && level == ERROR))
}

/// Whether the selection `id` says that Fusion lost the body it names.
fn lost(design: &Design, id: u64) -> bool {
    in_error(design, id) && design.refs_of(id, FACE_COPY).is_empty()
}

/// The message object `id`: how many messages it lists and its level.
fn messages(design: &Design, id: u64) -> Option<(usize, u32)> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.take(6)? != [0, 1, 0, 0, 0, 0] {
        return None;
    }
    let n = c.count(1)?;
    for _ in 0..n {
        design.reference(&mut c)?;
    }
    if n == 0 {
        return Some((0, 0));
    }
    Some((n, c.u32()?))
}

/// The one body record a RemoveBody names (docs/fusion/FORMAT.md "RemoveBody").
fn removed_body(design: &Design, f: u64) -> Option<u64> {
    let [holder] = design.refs_of(f, PROFILE)[..] else { return None };
    held_body(design, holder)
}

/// Whether `f` is a RemoveBody that took away a body of a base feature among `list`: the
/// other bodies of the base feature are as they are stored.
fn removes_base_body(design: &Design, list: &[u64], f: u64) -> bool {
    if design.group(f) != REMOVE_BODY || design.class_version(f) != 0 {
        return false;
    }
    let body = removed_body(design, f).and_then(|r| body_record(design, r));
    body.is_some_and(|(_, maker, gone)| gone && list.contains(&maker) && is_base(design.group(maker)))
}

/// The body records the selections of a Move's holder name, each selection one and
/// nothing but it; `None` when the holder is not read or a selection names anything else.
fn held_bodies(design: &Design, holder: u64) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    for selection in selections(design, holder)? {
        // beside the record: its recipe, its state, and the feature and item list it is of
        let known = |r: &u64| matches!(design.group(*r), RECIPE | MESSAGES | STATE | ITEM_LIST) || design.is_feature(*r);
        let named: Vec<u64> = design.refs(selection).into_iter().filter(|r| !known(r)).collect();
        match named[..] {
            [record] if design.group(record) == BODY_RECORD && !out.contains(&record) => out.push(record),
            _ => return None,
        }
    }
    Some(out)
}

/// What the features before one say of the bodies it names.
struct Known<'k> {
    /// The features of the component before it.
    before: &'k [u64],
    /// The bodies Combines used up and RemoveBodies removed.
    gone: &'k BTreeSet<u64>,
    /// Where the features that make bodies stand in the history.
    makers: &'k HashMap<u64, usize>,
    /// The body records each feature made.
    records: &'k HashMap<u64, Vec<u64>>,
    /// The bodies Mirrors and Splits made, and those patterns made.
    mirrored: &'k BTreeSet<u64>,
    patterned: &'k BTreeSet<u64>,
    /// The joins that took bodies in whole.
    taken: &'k [Taken],
    /// The extrudes whose several bodies are told apart.
    told: &'k BTreeSet<u64>,
}

impl Known<'_> {
    /// The names of the bodies `held` a pattern copies or a Split cuts, which their makers
    /// among `features` give them from then on; an error: what stands in the way and why.
    fn named(&self, design: &Design, held: &[u64], features: &mut [Feature]) -> Result<Vec<String>, (String, String)> {
        let body = |record: u64| format!("Body {record}");
        let no = |what: &str, why: &str| (what.to_string(), why.to_string());
        let mut bodies = Vec::with_capacity(held.len());
        for &record in held {
            let Some((object, maker, _)) = body_record(design, record) else {
                return Err(no("body not found", "names a body whose record is not read"));
            };
            if self.gone.contains(&record) {
                return Err(no("body used up", "names a body an earlier Combine used up or a RemoveBody removed"));
            }
            if !self.before.contains(&maker) {
                return Err(no("bodies of another component", "names a body no earlier feature of its component made"));
            }
            if is_imported(design.group(maker)) {
                if !name_imported(features, design, object, body(record)) {
                    return Err(no("body of a base feature not found", "names a body of a base feature that is not one of its own bodies"));
                }
            } else if self.makers.contains_key(&maker) || self.patterned.contains(&record) {
                let made = self.records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                // of several bodies not told apart: right only when the feature takes them all
                let taken = if self.makers.contains_key(&maker) { self.taken } else { &[] };
                if !self.told.contains(&maker) && one_of_several(made, taken, record, held) {
                    let what = if self.patterned.contains(&record) { "one of a pattern's several bodies" } else { "one of an extrude's several bodies" };
                    return Err(no(what, &format!("names {what}, which are not told apart")));
                }
                if let Some(&at) = self.makers.get(&maker) {
                    name_made(features, at, made, self.taken);
                }
            } else if !self.mirrored.contains(&record) {
                let kind = KINDS.iter().find(|k| k.0 == design.group(maker)).map_or("a feature that is not read", |k| k.1);
                return Err(no(&format!("body made by {kind}"), &format!("names a body made by {kind}, which gives its bodies no name here")));
            }
            bodies.push(body(record));
        }
        Ok(bodies)
    }

    /// The names of the bodies the join or cut `f` acts on, the one that stays first, where
    /// its component has another body at that step (docs/fusion/MAPPING.md "Bodies of a join
    /// or cut"); empty: it names none, for there is no other or its lists leave a doubt.
    /// `several`: it is written as several features.
    fn acted(&self, design: &Design, f: u64, several: bool, features: &mut [Feature]) -> Vec<String> {
        let Some((operation @ (1 | 2), Some(acts))) = sweep(design, f) else { return Vec::new() };
        let mut held: Vec<u64> = Vec::new();
        for holder in &acts.holders {
            for selection in selections(design, *holder).unwrap_or_default() {
                let [record] = design.refs_of(selection, BODY_RECORD)[..] else { return Vec::new() };
                if !held.contains(&record) {
                    held.push(record);
                }
            }
        }
        if operation == 1 {
            // which of several features takes a body in is not known
            let stays = held.iter().filter(|r| !acts.used.contains(r)).count();
            if stays != 1 || several && !acts.used.is_empty() || !acts.used.iter().all(|r| held.contains(r)) {
                return Vec::new();
            }
            held.sort_by_key(|r| acts.used.contains(r));
        }
        let there = |r: &u64| !self.gone.contains(r) && !self.taken.iter().any(|t| t.used.contains(r));
        let mut others = self.before.iter().filter_map(|m| self.records.get(m)).flatten().filter(|r| there(r) && !held.contains(r));
        if held.is_empty() || others.next().is_none() || held.iter().any(|r| self.parted(design, *r)) {
            return Vec::new();
        }
        self.named(design, &held, features).unwrap_or_default()
    }

    /// Whether an earlier cut parted the body `record`: it names that body and made one
    /// itself, the other piece. Which piece SolidCraft leaves the name is not told.
    fn parted(&self, design: &Design, record: u64) -> bool {
        self.before.iter().filter(|f| self.records.get(f).is_some_and(|made| !made.is_empty())).any(|f| {
            let Some((2, acts)) = sweep(design, *f) else { return false };
            let holders = acts.map(|a| a.holders).unwrap_or_default();
            holders.iter().flat_map(|h| selections(design, *h).unwrap_or_default()).any(|s| design.refs_of(s, BODY_RECORD).contains(&record))
        })
    }

    /// The name of the one body the selections of `holders`, edges and faces a fillet or a
    /// chamfer names, are of; none when they do not all name the same one body record, when
    /// the body can have no name here, or when a join took bodies in whole and it is not
    /// told which name the joined one has.
    fn edged(&self, design: &Design, only: Option<&BTreeSet<u64>>, holders: [Option<u64>; 2], features: &mut [Feature]) -> Option<String> {
        let mut one = None;
        for holder in holders.into_iter().flatten() {
            for s in held(design, holder)?.into_iter().filter(|s| counts(design, only, *s)) {
                let [record] = design.refs_of(s, BODY_RECORD)[..] else { return None };
                if *one.get_or_insert(record) != record {
                    return None;
                }
            }
        }
        let record = one?;
        let made = self.records.get(&body_record(design, record)?.1).map(Vec::as_slice).unwrap_or_default();
        let settled = made_one(made, self.taken).is_some_and(|t| t.into == record);
        let merged = self.before.iter().any(|f| matches!(sweep(design, *f), Some((1, Some(acts))) if !acts.used.is_empty()));
        if merged && !settled {
            return None;
        }
        self.named(design, &[record], features).ok()?.pop()
    }
}

/// A join that took bodies in whole (docs/fusion/FORMAT.md "The bodies an extrude or a
/// revolve acts on").
struct Taken {
    /// The record of the body it went into.
    into: u64,
    /// The records of the bodies it took in.
    used: Vec<u64>,
    /// Its extrude, by its place among the features.
    at: usize,
}

impl Taken {
    /// It joined bodies of `made`, the bodies one feature made, and no other.
    fn among(&self, made: &[u64]) -> bool {
        made.contains(&self.into) && self.used.iter().all(|r| made.contains(r))
    }
}

/// The join that made the bodies of `made`, the bodies one feature made, one: it went into
/// one of them and took in every other, and no body else.
fn made_one<'t>(made: &[u64], taken: &'t [Taken]) -> Option<&'t Taken> {
    taken.iter().find(|t| t.among(made) && made.iter().all(|r| *r == t.into || t.used.contains(r)))
}

/// The records of `made`, the bodies one feature made, that are still bodies apart: all of
/// them, or the one a join took every other into. Which record is which lump is not read
/// (docs/fusion/FORMAT.md "Extrude"); bodies joined into one no longer need it. A join of
/// some of them does: it would name bodies that are not told apart.
fn apart(made: &[u64], taken: &[Taken]) -> Vec<u64> {
    made_one(made, taken).map_or(made.to_vec(), |t| vec![t.into])
}

/// Whether a feature that names `record` among the records `held` names one of the several
/// bodies its maker made (`made`) and not all of them: then it is not known which body
/// that is. Not so for the one body a join made of them all.
fn one_of_several(made: &[u64], taken: &[Taken], record: u64, held: &[u64]) -> bool {
    let lumps = apart(made, taken);
    made.len() > 1 && lumps[..] != [record] && !(lumps.len() > 1 && lumps.iter().all(|r| held.contains(r)))
}

/// Gives the bodies the feature at `at` made (`made`: their records) their names, and the
/// join that made them one the names of the bodies it acts on, the one it went into
/// first: SolidCraft leaves that one its name (docs/fusion/MAPPING.md "Bodies of a join
/// or cut").
fn name_made(features: &mut [Feature], at: usize, made: &[u64], taken: &[Taken]) {
    let body = |record: &u64| format!("Body {record}");
    if let Some(Feature::Extrude { bodies, .. } | Feature::Revolve { bodies, .. } | Feature::Sweep { bodies, .. } | Feature::Primitive { bodies, .. }) = features.get_mut(at) {
        *bodies = made.iter().map(body).collect();
    }
    if let Some(t) = made_one(made, taken) {
        if let Some(Feature::Extrude { bodies, .. }) = features.get_mut(t.at) {
            *bodies = std::iter::once(&t.into).chain(&t.used).map(body).collect();
        }
    }
}

/// The record of the body a joining extrude went into and the records of the bodies it
/// took in whole (docs/fusion/FORMAT.md "The bodies an extrude or a revolve acts
/// on": the participant that is not in list 2, and list 2), when it names exactly one
/// such body, every selection one record, and every body it took in says it is gone.
fn took_in(design: &Design, f: u64) -> Option<(u64, Vec<u64>)> {
    let Some((1, Some(acts))) = sweep(design, f) else { return None };
    if acts.used.is_empty() {
        return None;
    }
    let mut left = None;
    let mut named = Vec::new();
    for holder in &acts.holders {
        for selection in selections(design, *holder)? {
            let [record] = design.refs_of(selection, BODY_RECORD)[..] else { return None };
            named.push(record);
            if !acts.used.contains(&record) && left.replace(record).is_some_and(|l| l != record) {
                return None;
            }
        }
    }
    let gone = |r: &u64| named.contains(r) && body_record(design, *r).is_some_and(|b| b.2);
    acts.used.iter().all(gone).then_some((left?, acts.used))
}

/// The body selections a holder lists.
fn selections(design: &Design, holder: u64) -> Option<Vec<u64>> {
    listed(design, holder).filter(|l| l.iter().all(|s| design.group(*s) == BODY_SELECTION))
}

/// The selections a holder lists, of whatever class.
fn listed(design: &Design, holder: u64) -> Option<Vec<u64>> {
    let d = design.bytes(holder);
    let mut c = Cursor { d, p: structure::header(d, holder)?.1 };
    if c.u8()? != 0 {
        return None;
    }
    // in front of the list the holder's attributes: a name, a type, a number
    match c.u8()? {
        0 => {}
        1 => {
            for _ in 0..c.count(16)? {
                c.s8()?;
                if c.s8()? != "IntrinsicMetaTypeuint64" {
                    return None;
                }
                c.take(8)?;
            }
        }
        _ => return None,
    }
    let mut out = Vec::new();
    for _ in 0..c.count(11)? {
        out.push(design.reference(&mut c)?.id()?);
    }
    Some(out)
}

/// The expression `text` as SolidCraft reads it, when it is made of numbers with the units
/// it knows, the parameters `names`, `+ - * /` and brackets only; with the names it uses.
fn expression(text: &str, names: &BTreeSet<&str>) -> Option<(String, Vec<String>)> {
    let chars: Vec<char> = text.chars().collect();
    let (mut k, mut used, mut after_value, mut any, mut after_number) = (0, Vec::new(), false, false, false);
    while k < chars.len() {
        let c = chars[k];
        if c == ' ' {
            k += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = k;
            while k < chars.len() && (chars[k].is_ascii_digit() || chars[k] == '.') {
                k += 1;
            }
            let number: String = chars[start..k].iter().collect();
            if after_value || number.parse::<f64>().is_err() || number.starts_with('.') || number.ends_with('.') {
                return None;
            }
            (after_value, any, after_number) = (true, true, true);
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = k;
            while k < chars.len() && (chars[k].is_ascii_alphanumeric() || chars[k] == '_') {
                k += 1;
            }
            let word: String = chars[start..k].iter().collect();
            if std::mem::take(&mut after_number) && UNITS.contains(&word.as_str()) {
                continue;
            }
            if after_value || !names.contains(word.as_str()) {
                return None;
            }
            used.push(word);
            (after_value, any) = (true, true);
        } else if "+-*/(".contains(c) {
            (after_value, after_number) = (false, false);
            k += 1;
        } else if c == ')' {
            after_number = false;
            k += 1;
        } else {
            return None;
        }
    }
    any.then(|| (text.trim().to_string(), used))
}

/// A parameter's value as an expression in SolidCraft's units, and its unit there.
fn value_of(p: &Parameter) -> (String, &'static str, f64) {
    match p.unit.as_str() {
        "deg" | "rad" => (format!("{} deg", num(p.value.to_degrees())), "deg", p.value),
        "" => (format!("{}", num(p.value)), "", p.value),
        _ => (format!("{} mm", num(p.value * MM)), "mm", p.value * MM),
    }
}

/// A unit whose values are carried over: a length, an angle or none.
fn known_unit(unit: &str) -> bool {
    unit.is_empty() || unit == "deg" || unit == "rad" || LENGTHS.contains(&unit)
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !RESERVED.contains(&name)
}

/// The SolidCraft parameters for `wanted` (user parameters, then those of the features),
/// each before those that name it; what is not kept as typed is a loss.
fn parameters(wanted: &[&Parameter], losses: &mut Vec<Loss>) -> (Vec<Value>, Vec<(String, f64)>) {
    let mut lose = |code: &'static str, message: String| match losses.iter_mut().find(|l| l.code == code) {
        Some(l) => l.count += 1,
        None => losses.push(Loss { code, count: 1, message }),
    };
    let mut kept: Vec<&Parameter> = Vec::new();
    for p in wanted {
        if p.unit == "Text" {
            lose("parameter-text", format!("text parameters are not imported (the first: {})", p.name));
        } else if !known_unit(&p.unit) {
            lose("parameter-unit", format!("parameters of a unit that is neither a length nor an angle are not imported (the first: {} in {})", p.name, p.unit));
        } else if !valid_name(&p.name) || kept.iter().any(|k| k.name == p.name) {
            lose("parameter-name", format!("parameters whose name SolidCraft does not take, or that another parameter has, are not imported (the first: {})", p.name));
        } else {
            kept.push(p);
        }
    }
    let names: BTreeSet<&str> = kept.iter().map(|p| p.name.as_str()).collect();
    let mut rows: Vec<(&Parameter, Option<(String, Vec<String>)>)> =
        kept.iter().map(|p| (*p, expression(&p.expression, &names).filter(|(_, used)| !used.contains(&p.name)))).collect();
    let mut out = Vec::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut values = Vec::new();
    while !rows.is_empty() {
        // the first whose names are all written; none: one of a circle, by its value
        let ready = rows.iter().position(|(_, e)| e.as_ref().is_none_or(|(_, used)| used.iter().all(|u| done.contains(u))));
        let (p, typed) = rows.remove(ready.unwrap_or(0));
        let (value, unit, measure) = value_of(p);
        values.push((p.name.clone(), measure));
        let expr = match typed.filter(|_| ready.is_some()) {
            Some((text, _)) => text,
            None => {
                lose("parameter-value", format!("parameters whose expression SolidCraft does not read get their value (the first: {} = {}, now {value})", p.name, p.expression));
                value
            }
        };
        out.push(json!({ "name": p.name, "expr": expr, "unit": unit }));
        done.insert(p.name.clone());
    }
    (out, values)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The edge sets of the fillet `id`, in order; none of a rule fillet that has its radius itself.
fn fillet_sets(design: &Design, id: u64) -> Option<Vec<u64>> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    match c.take(2)? {
        [0, 0] => {}
        [0, 1] => {
            if c.u32()? != 0 {
                return None;
            }
        }
        _ => return None,
    }
    let n = c.count(11)?;
    (0..n).map(|_| design.reference(&mut c)?.id().filter(|s| design.group(*s) == EDGE_SET)).collect()
}

/// The item of the radius and the holder of the edges of a rule fillet without an edge set
/// (FORMAT.md "Fillet").
fn rule_fillet(design: &Design, id: u64) -> Option<(u64, u64)> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    match c.take(2)? {
        [0, 0] => {}
        [0, 1] if c.u32()? == 0 => {}
        _ => return None,
    }
    if c.u32()? != 0 || c.u32()? != 1 || c.take(2)? != [1, 1] {
        return None;
    }
    let item = design.reference(&mut c)?.id().filter(|i| design.group(*i) == ITEM)?;
    c.take(8)?;
    if c.u32()? != 1 {
        return None;
    }
    let holder = design.reference(&mut c)?.id()?;
    holds(design, holder, RULE_PICK).then_some((item, holder))
}

/// The holder of the edges of the edge set `id` of a rule fillet (FORMAT.md "Fillet").
fn rule_set(design: &Design, id: u64) -> Option<u64> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    let (one, length) = match design.class_version(id) {
        9 => (6, 29),
        10 => (8, 33),
        _ => return None,
    };
    if c.take(length)?.iter().enumerate().any(|(k, b)| *b != u8::from(k == one)) {
        return None;
    }
    let holder = design.reference(&mut c)?.id()?;
    holds(design, holder, RULE_PICK).then_some(holder)
}

/// Whether the object `holder` lists one selection, of the class `class`.
fn holds(design: &Design, holder: u64, class: &str) -> bool {
    design.group(holder) == PROFILE && held(design, holder).is_some_and(|l| matches!(l[..], [one] if design.group(one) == class))
}

/// The full round the edge set `id` is: the holder of its pick, its radius and a point on each
/// of the two edges between the face it takes away and those beside it (mm). None when it is no
/// full round. The refusal is (what, the sentence's end).
#[allow(clippy::type_complexity)]
fn full_round(design: &Design, shared: &Shared, component: u64, id: u64) -> Option<Result<(u64, f64, Vec<[f64; 3]>), (&'static str, &'static str)>> {
    let [holder] = design.refs_of(id, PROFILE)[..] else { return None };
    if !holds(design, holder, ROUND_PICK) {
        return None;
    }
    let pick = held(design, holder)?[0];
    let stored = shared.stored.get_or_init(|| (shared.faces)());
    let faces = face_copies(design, pick).and_then(|n| numbered_faces(stored, shared.kept.get_or_init(|| kept_records(design)), component, &n));
    let Some([middle, a, b]) = faces.as_deref() else {
        return Some(Err(("full round, faces not found", "is a full round whose three faces are not found")));
    };
    let round = round_between(middle, [a, b]).ok_or(("full round of other faces", "is a full round between faces that are not flat, or whose edges are not two parallel lines"));
    Some(round.map(|(radius, points)| (holder, radius, points)))
}

/// The radius of the round that touches the face `middle` and the two `sides` it meets in
/// parallel straight edges, and the middles of these edges (mm). With it both edges' rounds are
/// one cylinder. Each face is a copy kept alone.
fn round_between(middle: &StoredFace, sides: [&StoredFace; 2]) -> Option<(f64, Vec<[f64; 3]>)> {
    let flat = |f: &StoredFace| matches!(f.face.surface, Some(Surface::Plane { .. }));
    if !flat(middle) || !sides.iter().all(|s| flat(s)) {
        return None;
    }
    let less = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let unit = |v: [f64; 3]| {
        let long = dot(v, v).sqrt();
        (long > 1e-7).then(|| v.map(|c| c / long))
    };
    // the one straight edge of the middle face that is one of the side's too: a point, its direction
    let edge = |side: &StoredFace| {
        let theirs = side.borders.as_ref()?;
        let mut found = None;
        for e in middle.alone.as_ref()? {
            let (Some(EdgeCurve::Line { .. }), Some((p, q))) = (&e.curve, e.ends) else { continue };
            let at = [0, 1, 2].map(|k| (p[k] + q[k]) / 2.0);
            if theirs.iter().any(|b| dot(less(*b, at), less(*b, at)).sqrt() < 1e-5) && found.replace((at, unit(less(q, p))?)).is_some() {
                return None;
            }
        }
        found
    };
    let (one, two) = (edge(sides[0])?, edge(sides[1])?);
    if dot(one.1, two.1).abs() < 1.0 - 1e-12 {
        return None;
    }
    let square = |v: [f64; 3]| less(v, one.1.map(|c| c * dot(v, one.1)));
    let across = square(less(two.0, one.0));
    let width = dot(across, across).sqrt();
    let across = unit(across)?;
    // from an edge into its side face, square to the edge
    let into = |side: &StoredFace, at: [f64; 3]| {
        let Some(Surface::Plane { normal, .. }) = &side.face.surface else { return None };
        let v = unit(cross(*normal, one.1))?;
        let ways: Vec<f64> = side.alone.as_ref()?.iter().filter_map(|e| e.ends).flat_map(|(p, q)| [p, q]).map(|p| dot(less(p, at), v)).filter(|d| d.abs() > 1e-6).collect();
        match (ways.iter().any(|d| *d > 0.0), ways.iter().any(|d| *d < 0.0)) {
            (true, false) => Some(v),
            (false, true) => Some(v.map(|c| -c)),
            _ => None,
        }
    };
    let (u, v) = (into(sides[0], one.0)?, into(sides[1], two.0)?);
    // on one side of the middle face
    let above = cross(one.1, across);
    if dot(u, above) * dot(v, above) <= 1e-9 {
        return None;
    }
    let half = |cosine: f64| ((1.0 + cosine) / (1.0 - cosine)).sqrt();
    let radius = width / (half(dot(u, across)) + half(-dot(v, across)));
    (radius.is_finite() && radius > 1e-7).then(|| (radius, vec![one.0.map(num), two.0.map(num)]))
}

/// The bytes in front of an edge set's reference to its edges by the class version:
/// (how many, where the 1 stands, where the tangent chain is said; none: nowhere).
fn edge_set_lead(version: u32) -> Option<(usize, usize, Option<usize>)> {
    Some(match version {
        3 => (6, 3, None),
        4 | 6 | 7 => (7, 3, None),
        9 => (8, 3, Some(5)),
        10 => (10, 4, Some(7)),
        _ => return None,
    })
}

/// Whether the bytes `lead` in front of the edges of an edge set of class version `version` say 0
/// for the tangent chain; None when they are not the layout's.
fn tangent_chain_of(lead: &[u8], version: u32) -> Option<bool> {
    let (length, one, chain) = edge_set_lead(version)?;
    let plain = lead.len() == length && (0..length).all(|k| lead[k] == u8::from(k == one) || (Some(k) == chain && lead[k] == 1));
    plain.then(|| chain.is_some_and(|k| lead[k] == 0))
}

/// The objects that list the edges and the faces of the edge set `id`, when the set is of one
/// radius (`roles`: those of its parameters), and whether its tangent chain byte is 0, which is
/// not understood (docs/fusion/FORMAT.md "Fillet"). The refusal is (code, what, the sentence's end).
fn edge_set(design: &Design, id: u64, roles: &[&str]) -> Result<(Option<u64>, Option<u64>, bool), (&'static str, &'static str, String)> {
    let kind = |what: &'static str| Err(("fillet-kind", what, format!("is not of one radius ({what})")));
    if roles.iter().any(|r| r.contains("Start") || r.contains("End") || r.contains("Mid")) {
        return kind("variable radius");
    }
    if roles.contains(&"ChordLen") {
        return kind("chord length");
    }
    if roles.is_empty() {
        return kind("no radius");
    }
    let known = roles.iter().all(|r| *r == "Radius" || *r == "TangencyWeight") && roles.iter().filter(|r| **r == "Radius").count() == 1;
    if !known || roles.len() > 2 {
        return kind("other parameters");
    }
    let unread = || ("fillet-set", "", format!("has an edge set (object {id}) of a layout that is not read"));
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id).ok_or_else(unread)?;
    let version = design.class_version(id);
    let mut c = Cursor { d, p };
    let lead = edge_set_lead(version).and_then(|l| c.take(l.0)).ok_or_else(unread)?;
    let no_chain = tangent_chain_of(lead, version).ok_or_else(unread)?;
    let edges = design.reference(&mut c).ok_or_else(unread)?.id();
    if edges.is_some_and(|h| design.group(h) != PROFILE) {
        return Err(("fillet-selection", "another object", "has an edge set that names something else where its edges stand".into()));
    }
    // the faces stand behind zeros; nothing but them may be named beside the edges
    let mut faces = None;
    let all = design.refs_of(id, PROFILE);
    if all.len() != usize::from(edges.is_some()) {
        let zeros = if version == 10 { 19 } else { 17 };
        faces = c.take(zeros).filter(|z| z.iter().all(|b| *b == 0)).and_then(|_| design.reference(&mut c)?.id());
        if faces.is_none() || all != edges.into_iter().chain(faces).collect::<Vec<u64>>() {
            return Err(("fillet-selection", "another object", "has an edge set with another object in front of its faces".into()));
        }
    }
    if edges.is_none() && faces.is_none() {
        return Err(("fillet-selection", "no edges", "has an edge set that names neither edges nor faces where the layout has them".into()));
    }
    Ok((edges, faces, no_chain))
}

/// The one copy of the edge or face the selection `id` names; `marked`: its third lead byte
/// may be 1, as in the selections a hole measures from.
fn selection_copy(design: &Design, id: u64, marked: bool) -> Option<u64> {
    match selection_copies(design, id, marked)?[..] {
        [copy] => Some(copy),
        _ => None,
    }
}

/// The copies the selection `id` keeps of what it names: one for each piece an edge lies
/// in, none when it was not stored.
fn selection_copies(design: &Design, id: u64, marked: bool) -> Option<Vec<u64>> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    let (lead, names) = match (design.group(id), design.class_version(id)) {
        (RULE_PICK, 0) => (2, "5E1EC0D0"),
        (ROUND_PICK, 0) => (2, "128CC0A6"),
        (RULE_PICK | ROUND_PICK, _) => return None,
        (_, 2) => (3, RECIPE),
        (_, 3) => (4, RECIPE),
        _ => return None,
    };
    let lead = c.take(lead)?;
    if lead.iter().enumerate().any(|(k, b)| *b != 0 && !(marked && k == 2 && *b == 1)) {
        return None;
    }
    design.reference(&mut c)?.id().filter(|r| design.group(*r) == names)?;
    if c.u32()? != 1 {
        return None;
    }
    c.s16()?;
    c.s16()?;
    if c.u32()? != 2 {
        return None;
    }
    c.u32()?;
    let copies = c.count(9)?;
    (0..copies).map(|_| design.reference(&mut c)?.id()).collect()
}

/// A point in the middle of the edge whose copy `copy` the selection `id` keeps, mm: of a
/// straight edge or of an arc of a circle. A copy can be longer than its layout: what is
/// behind it belongs to nothing. The refusal is (what, the sentence's end).
fn edge_point(design: &Design, id: u64, copy: u64) -> Result<[f64; 3], (&'static str, String)> {
    edge_middle(design, id, copy).map(|(at, _)| at.map(num))
}

/// As [`edge_point`], not rounded, with the edge's direction there (unit).
fn edge_middle(design: &Design, id: u64, copy: u64) -> Result<([f64; 3], [f64; 3]), (&'static str, String)> {
    let unread = |what: &'static str| (what, format!("names an edge (object {id}) that is not read: {what}"));
    let e = design.bytes(copy);
    let start = structure::header(e, copy).map(|h| h.1 + 2).filter(|s| e.len() >= *s).ok_or_else(|| unread("copy without header"))?;
    let tail = |n: usize| e.len() >= start + 8 * n + 5 && e[start - 2..start] == [0, 0];
    let mut c = Cursor { d: e, p: start };
    match design.group(copy) {
        STRAIGHT_EDGE if tail(6) => {
            let v: [f64; 6] = f64s(&mut c).ok_or_else(|| unread("line"))?;
            let long = dot([v[3], v[4], v[5]], [v[3], v[4], v[5]]).sqrt();
            if long * MM < 1e-7 {
                return Err(unread("line without length"));
            }
            Ok(([0, 1, 2].map(|k| (v[k] + v[k + 3] / 2.0) * MM), [3, 4, 5].map(|k| v[k] / long)))
        }
        CIRCULAR_EDGE if tail(12) => {
            let v: [f64; 12] = f64s(&mut c).ok_or_else(|| unread("circle"))?;
            let (centre, normal, x, r) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]], v[9]);
            let unit = |a: [f64; 3]| (dot(a, a) - 1.0).abs() < 1e-9;
            let sweep = v[11] - v[10];
            if !unit(normal) || !unit(x) || dot(normal, x).abs() > 1e-9 || r * MM < 1e-7 || !(sweep > 0.0 && sweep <= TAU + 1e-9) {
                return Err(unread("circle whose numbers are not a circle's"));
            }
            let y = cross(normal, x);
            let (sin, cos) = ((v[10] + v[11]) / 2.0).sin_cos();
            Ok(([0, 1, 2].map(|k| (centre[k] + r * (cos * x[k] + sin * y[k])) * MM), [0, 1, 2].map(|k| cos * y[k] - sin * x[k])))
        }
        ELLIPSE_EDGE if tail(13) => {
            let v: [f64; 13] = f64s(&mut c).ok_or_else(|| unread("ellipse edge"))?;
            let (centre, x, y, a, b) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]], v[9], v[10]);
            let unit = |a: [f64; 3]| (dot(a, a) - 1.0).abs() < 1e-9;
            let sweep = v[12] - v[11];
            if !unit(x) || !unit(y) || dot(x, y).abs() > 1e-9 || a.min(b) * MM < 1e-7 || !(sweep > 0.0 && sweep <= TAU + 1e-9) {
                return Err(unread("ellipse edge"));
            }
            let (sin, cos) = ((v[11] + v[12]) / 2.0).sin_cos();
            let along = [0, 1, 2].map(|k| b * cos * y[k] - a * sin * x[k]);
            let long = dot(along, along).sqrt();
            Ok(([0, 1, 2].map(|k| (centre[k] + a * cos * x[k] + b * sin * y[k]) * MM), along.map(|v| v / long)))
        }
        SPLINE_EDGE => spline_edge_middle(&mut c).ok_or_else(|| unread("spline edge")),
        STRAIGHT_EDGE | CIRCULAR_EDGE => Err(unread("edge copy of another length")),
        ELLIPSE_EDGE => Err(unread("ellipse edge")),
        FACE_COPY => Err(unread("face")),
        _ => Err(unread("neither a line nor a circle")),
    }
}

/// The middle of a spline edge whose copy's numbers start at `c` (docs/fusion/FORMAT.md
/// "Fillet"), mm, and its direction there: the spline at the middle of the edge's start and
/// end parameter. None when the lists do not fit or the curve stands still there.
fn spline_edge_middle(c: &mut Cursor) -> Option<([f64; 3], [f64; 3])> {
    c.p -= 2;
    if c.take(4)? != [0, 0, 0, 0] {
        return None;
    }
    let degree = c.u32()? as usize;
    c.f64()?;
    let list = |c: &mut Cursor, width: usize| -> Option<Vec<f64>> {
        let (n, room, size) = (c.u32()? as usize, c.u32()? as usize, c.u32()?);
        if room < n || size != 8 || n.checked_mul(8 * width)? > c.d.len() - c.p {
            return None;
        }
        let list: Vec<f64> = (0..n * width).map(|_| c.f64()).collect::<Option<_>>()?;
        list.iter().all(|v| v.is_finite()).then_some(list)
    };
    let (knots, weights, points) = (list(c, 1)?, list(c, 1)?, list(c, 3)?);
    c.f64()?;
    if c.take(2)? != [1, 1] {
        return None;
    }
    let (start, end) = (c.f64()?, c.f64()?);
    if c.take(5)? != [0, 0, 0, 1, 0] {
        return None;
    }
    let n = points.len() / 3;
    let fits = (1..=9).contains(&degree)
        && n > degree
        && knots.len() == n + degree + 1
        && knots.windows(2).all(|k| k[0] <= k[1])
        && (weights.is_empty() || (weights.len() == n && weights.iter().all(|w| *w > 0.0)))
        && start < end
        && knots[degree] - 1e-9 <= start
        && end <= knots[n] + 1e-9;
    if !fits {
        return None;
    }
    let (low, high) = (start.max(knots[degree]), end.min(knots[n]));
    let at = |t: f64| spline_point(degree, &knots, &weights, &points, t.clamp(low, high));
    let (middle, step) = ((low + high) / 2.0, (high - low) * 1e-4);
    let (here, before, after) = (at(middle), at(middle - step), at(middle + step));
    let along = [0, 1, 2].map(|k| after[k] - before[k]);
    let long = dot(along, along).sqrt();
    (long * MM > 1e-9).then(|| (here.map(|v| v * MM), along.map(|v| v / long)))
}

/// The point at `t` of the spline of `degree` with `knots`, `weights` (none: not rational)
/// and control `points` (three numbers each), by de Boor's steps; `t` within the knots.
fn spline_point(degree: usize, knots: &[f64], weights: &[f64], points: &[f64], t: f64) -> [f64; 3] {
    let n = points.len() / 3;
    // the span that holds t: the last one that starts at or before it
    let span = (degree..n).rev().find(|k| knots[*k] <= t).unwrap_or(degree);
    let mut d: Vec<[f64; 4]> = (span - degree..=span)
        .map(|j| {
            let w = weights.get(j).copied().unwrap_or(1.0);
            [points[3 * j] * w, points[3 * j + 1] * w, points[3 * j + 2] * w, w]
        })
        .collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let (a, b) = (knots[j + span - degree], knots[j + 1 + span - r]);
            let s = if b > a { (t - a) / (b - a) } else { 0.0 };
            d[j] = [0, 1, 2, 3].map(|k| (1.0 - s) * d[j - 1][k] + s * d[j][k]);
        }
    }
    [0, 1, 2].map(|k| d[degree][k] / d[degree][3])
}

/// The selections the object `holder` lists.
fn held(design: &Design, holder: u64) -> Option<Vec<u64>> {
    let d = design.bytes(holder);
    let (_, p) = structure::header(d, holder)?;
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    let n = c.count(11)?;
    (0..n).map(|_| design.reference(&mut c)?.id()).collect()
}

/// The edges the object `holder` lists, a point on each (on each piece of one that lies in
/// several).
fn edge_points(design: &Design, only: Option<&BTreeSet<u64>>, holder: u64) -> Result<Vec<[f64; 3]>, (&'static str, String)> {
    let list = held(design, holder).filter(|l| !l.is_empty()).ok_or_else(|| ("list not read", format!("has a list of edges (object {holder}) that is not read")))?;
    if let Some(other) = list.iter().find(|s| !matches!(design.group(**s), FACES_PROFILE | RULE_PICK)) {
        return Err(("not an edge", format!("names something that is no edge (object {other})")));
    }
    let mut points = Vec::with_capacity(list.len());
    for s in list.into_iter().filter(|s| counts(design, only, *s)) {
        let copies = selection_copies(design, s, false).ok_or_else(|| ("selection of another layout", format!("names an edge (object {s}) that is not read: selection of another layout")))?;
        if copies.is_empty() {
            return Err(("edge not stored", format!("names an edge (object {s}) the design stores no copy of")));
        }
        for copy in copies {
            points.push(edge_point(design, s, copy)?);
        }
    }
    Ok(points)
}

/// One set of a chamfer: its kind (1 equal distance, 2 two distances, 3 distance and
/// angle), the items of its parameters and what it names.
#[derive(Debug, PartialEq)]
struct ChamferSet {
    kind: u32,
    distance: Option<u64>,
    /// The item of the second distance.
    second: Option<u64>,
    angle: Option<u64>,
    /// The byte in front of the parameters is 1, as in some sets of kind 3: the distance is on
    /// the other face than the one to the left of the edge.
    marked: bool,
    /// The byte in front of that one, where the layout has it.
    lead: Option<u8>,
    /// The holder of its edges.
    edges: Option<u64>,
    /// The holder of the faces picked.
    faces: Option<u64>,
    /// A third holder beside them, not understood.
    others: bool,
}

/// The chamfer `id`: the byte B of its header and its sets, in order (FORMAT.md "Chamfer").
/// Class version 0 holds its one set itself, versions 2 and 3 name sets `0D383DB2`.
fn chamfer_sets(design: &Design, id: u64) -> Option<(u8, Vec<ChamferSet>)> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    match c.take(2)? {
        [0, 0] => {}
        [0, 1] => {
            if c.u32()? != 0 {
                return None;
            }
        }
        _ => return None,
    }
    let holder = |c: &mut Cursor| -> Option<Option<u64>> {
        let r = design.reference(c)?.id();
        r.is_none_or(|h| design.group(h) == PROFILE).then_some(r)
    };
    let item = |c: &mut Cursor| -> Option<Option<u64>> { Some(design.reference(c)?.id()) };
    let version = design.class_version(id);
    let (chain, mut sets) = match version {
        0 => {
            let (kind, chain) = (c.u32()?, c.u8()?);
            let (distance, second, angle) = (item(&mut c)?, item(&mut c)?, item(&mut c)?);
            (chain, vec![ChamferSet { kind, distance, second, angle, marked: false, lead: None, edges: None, faces: None, others: false }])
        }
        2 | 3 => {
            if c.u32()? != 1 || (version == 3 && c.u8()? != 0) {
                return None;
            }
            let chain = c.u8()?;
            let picks = c.count(10)?;
            c.take(10 * picks)?;
            let n = c.count(9)?;
            let mut sets = Vec::with_capacity(n);
            for _ in 0..n {
                let set = design.reference(&mut c)?.id().filter(|s| design.group(*s) == CHAMFER_SET)?;
                sets.push(chamfer_set(design, set, &holder, &item)?);
            }
            (chain, sets)
        }
        _ => return None,
    };
    let n = c.count(9)?;
    let holders: Option<Vec<Option<u64>>> = (0..n).map(|_| holder(&mut c)).collect();
    let holders = holders?;
    if c.s16()?.chars().count() != 36 {
        return None;
    }
    if version == 0 {
        match holders[..] {
            [Some(h)] => sets[0].edges = Some(h),
            _ => return None,
        }
    }
    (!sets.is_empty()).then_some((chain, sets))
}

/// The set `id` of a chamfer of class version 2 or 3.
fn chamfer_set(
    design: &Design,
    id: u64,
    holder: &dyn Fn(&mut Cursor) -> Option<Option<u64>>,
    item: &dyn Fn(&mut Cursor) -> Option<Option<u64>>,
) -> Option<ChamferSet> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.take(2)? != [0, 0] {
        return None;
    }
    let lead = match design.class_version(id) {
        0 => None,
        2 => Some(c.u8()?),
        _ => return None,
    };
    let marked = match c.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let (angle, distance, second) = (item(&mut c)?, item(&mut c)?, item(&mut c)?);
    let kind = c.u32()?;
    let (edges, faces, third) = (holder(&mut c)?, holder(&mut c)?, holder(&mut c)?);
    c.u32()?;
    Some(ChamferSet {
        kind,
        distance,
        second,
        angle,
        marked,
        lead,
        edges,
        faces,
        others: third.is_some(),
    })
}

/// The second size of a chamfer, mm or radians.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Second {
    Distance(f64),
    Angle(f64),
}

/// The outward unit normal at the point `at` (mm) of a planar, round cylindrical or round
/// conical face that passes through it.
fn normal_at(face: &StoredFace, at: [f64; 3]) -> Option<[f64; 3]> {
    let from = |o: &[f64; 3]| [at[0] - o[0], at[1] - o[1], at[2] - o[2]];
    let normal = match face.face.surface.as_ref()? {
        Surface::Plane { origin, normal, .. } => (dot(from(origin), *normal).abs() < 1e-4).then_some(*normal)?,
        Surface::Cone { centre, axis, radius, ratio, sine, cosine, .. } if cosine.abs() > 1e-9 && (ratio - 1.0).abs() < 1e-12 => {
            let d = from(centre);
            let high = dot(d, *axis);
            let out = [0, 1, 2].map(|k| d[k] - high * axis[k]);
            let long = dot(out, out).sqrt();
            ((long - radius - high * sine / cosine).abs() < 1e-4 && long > 1e-7).then(|| [0, 1, 2].map(|k| out[k] / long * cosine - axis[k] * sine))?
        }
        _ => return None,
    };
    Some(if face.forward { normal } else { normal.map(|c| -c) })
}

/// The normals at the point `at` (mm) of those of `faces` that hold an edge there along `along`,
/// each direction once: the outward one of a face of a larger body where there is one, and
/// whether the copies agree on it.
fn edge_normals<'a>(faces: impl Iterator<Item = &'a StoredFace>, at: [f64; 3], along: [f64; 3]) -> Vec<([f64; 3], bool)> {
    // (a normal, how many copies have it and its opposite: alone, on larger bodies)
    let mut found: Vec<([f64; 3], [[usize; 2]; 2])> = Vec::new();
    for face in faces {
        let Some(n) = normal_at(face, at).filter(|n| dot(*n, along).abs() < 1e-6) else { continue };
        let k = found.iter().position(|(m, _)| dot(*m, n).abs() > 1.0 - 1e-9).unwrap_or_else(|| {
            found.push((n, [[0; 2]; 2]));
            found.len() - 1
        });
        let opposite = dot(found[k].0, n) < 0.0;
        found[k].1[usize::from(face.alone.is_none())][usize::from(opposite)] += 1;
    }
    let told = |(n, [alone, larger]): ([f64; 3], [[usize; 2]; 2])| {
        let [same, opposite] = if larger == [0, 0] { alone } else { larger };
        (if same > 0 { n } else { n.map(|c| -c) }, same == 0 || opposite == 0)
    };
    found.into_iter().map(told).collect()
}

/// The directions in the two faces with the outward normals `n` at right angles to their edge,
/// away from it where the body's corner points outwards, back into it at an inner corner; None
/// where the faces run on smoothly.
fn into_faces(n: [[f64; 3]; 2]) -> Option<[[f64; 3]; 2]> {
    let cosine = dot(n[0], n[1]);
    let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
    (sine >= 1e-6).then(|| [0, 1].map(|f: usize| [0, 1, 2].map(|k| (cosine * n[f][k] - n[1 - f][k]) / sine)))
}

/// The ways a chamfer with the distance `first` lies on the edge along `along` through `at`,
/// between the faces with the outward normals `n`, for which its own face is among `stored`: the
/// face that takes `first`, and whether the corner points outwards. Its face is a plane along a
/// straight edge and a round cone along a circle.
fn chamfer_ways(at: [f64; 3], along: [f64; 3], n: [[f64; 3]; 2], first: f64, second: Second, stored: &[&StoredFace]) -> Vec<(usize, bool)> {
    let Some(into) = into_faces(n) else { return Vec::new() };
    let between = dot(into[0], into[1]).clamp(-1.0, 1.0).acos();
    let holds = |f: usize, outer: bool| {
        let other = match second {
            Second::Distance(d) => d,
            Second::Angle(a) => {
                let third = std::f64::consts::PI - between - a;
                if third < 1e-9 {
                    return false;
                }
                first * a.sin() / third.sin()
            }
        };
        let side = if outer { 1.0 } else { -1.0 };
        let a = [0, 1, 2].map(|k| at[k] + side * first * into[f][k]);
        let b = [0, 1, 2].map(|k| at[k] + side * other * into[1 - f][k]);
        let v = [0, 1, 2].map(|k| b[k] - a[k]);
        let long = dot(v, v).sqrt();
        // the straight line from one end to the other lies on the face, square to the edge
        stored.iter().any(|s| match (normal_at(s, a), normal_at(s, b)) {
            (Some(p), Some(q)) => dot(p, q) > 1.0 - 1e-9 && dot(p, v).abs() < 1e-6 * long && dot(p, along).abs() < 1e-6,
            _ => false,
        })
    };
    [(0, true), (0, false), (1, true), (1, false)].into_iter().filter(|(f, outer)| holds(*f, *outer)).collect()
}

/// The normals `n` of the two faces at an edge with the signs the chamfer's own face among
/// `stored` gives them: its outward normal lies between theirs, at an outer and at an inner
/// corner. For an edge where bodies touch, or one kept as it was; None where no face or
/// several with other signs fit.
fn signed_normals(at: [f64; 3], along: [f64; 3], n: [[f64; 3]; 2], first: f64, second: Second, stored: &[&StoredFace]) -> Option<[[f64; 3]; 2]> {
    let turned = |v: [f64; 3], back: bool| if back { v.map(|c| -c) } else { v };
    let cosine = |n: [[f64; 3]; 2]| dot(n[0], n[1]);
    let fits = [[false, false], [false, true], [true, false], [true, true]].map(|t| [turned(n[0], t[0]), turned(n[1], t[1])]).into_iter().filter(|n| {
        let between: Vec<&StoredFace> = stored
            .iter()
            .copied()
            .filter(|s| s.alone.is_none())
            .filter(|s| {
                [0, 1].iter().any(|f| {
                    // a point of the chamfer's face, on the face `f`, on one side of the edge or the other
                    into_faces(*n).is_some_and(|into| {
                        [first, -first].iter().any(|d| {
                            normal_at(s, [0, 1, 2].map(|k| at[k] + d * into[*f][k])).is_some_and(|m| {
                                let (a, b) = (dot(m, n[0]), dot(m, n[1]));
                                a > b * cosine(*n) + 1e-6 && b > a * cosine(*n) + 1e-6
                            })
                        })
                    })
                })
            })
            .collect();
        !chamfer_ways(at, along, *n, first, second, &between).is_empty()
    });
    match fits.collect::<Vec<_>>()[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// Which of the two faces with the outward normals `n` a chamfer's first distance is on: the
/// one to the left of the edge as it runs along `along`, seen from outside, the other one in a
/// `marked` set (FORMAT.md "Chamfer"), whether the corner points outwards, and whether the chamfer's own face shows both.
/// Where that face is stored it has to agree; None where it does not. Where it is not stored, the
/// corner is taken to point outwards: the solid built from it is compared.
fn first_face(at: [f64; 3], along: [f64; 3], n: [[f64; 3]; 2], first: f64, second: Second, marked: bool, stored: &[&StoredFace]) -> Option<(usize, bool, bool)> {
    let into = into_faces(n)?;
    let left = |outer: bool| usize::from(((dot(into[0], cross(n[0], along)) > 0.0) != outer) != marked);
    let ways = chamfer_ways(at, along, n, first, second, stored);
    match [true, false].map(|outer| ways.contains(&(left(outer), outer))) {
        [true, false] => Some((left(true), true, true)),
        [false, true] => Some((left(false), false, true)),
        _ => ways.is_empty().then(|| (left(true), true, false)),
    }
}

/// How SolidCraft is asked for a chamfer whose first distance is on the face it belongs to:
/// as the file has it, with `flip`, or with the two sizes in each other's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Plain,
    Flipped,
    Swapped,
}

/// How a chamfer is asked for whose first distance is on the face `f` of the two with the outward
/// normals `n`. SolidCraft's own first face is the one whose outward normal has the larger z;
/// with equal z `flip` does nothing and it is the face whose boundary runs downwards along the
/// edge (docs/WORKING-NOTES.md). None for a level edge between such faces.
fn asked(n: [[f64; 3]; 2], f: usize, outer: bool) -> Option<Asked> {
    let higher = n[f][2] - n[1 - f][2];
    if higher.abs() >= 1e-6 {
        return Some(if higher > 0.0 { Asked::Plain } else { Asked::Flipped });
    }
    let down = cross(into_faces(n)?[f], n[f])[2] * if outer { -1.0 } else { 1.0 };
    (down.abs() >= 1e-6).then_some(if down > 0.0 { Asked::Plain } else { Asked::Swapped })
}

/// The unit direction, from its start to its end, of the edge around a face kept alone among `faces` that has
/// its middle at `at` (mm), and whether it is straight; None when none or several run there, or
/// it is neither a line nor a circle.
fn border_along(faces: &[StoredFace], at: [f64; 3]) -> Option<([f64; 3], bool)> {
    let from = |o: &[f64; 3]| [at[0] - o[0], at[1] - o[1], at[2] - o[2]];
    let zero = |v: [f64; 3]| dot(v, v).sqrt() < 1e-5;
    let along = |e: &NamedEdge| match (&e.curve, e.ends) {
        (Some(EdgeCurve::Line { direction, .. }), Some((a, b))) => zero(from(&[0, 1, 2].map(|k| (a[k] + b[k]) / 2.0))).then_some((if dot(*direction, [0, 1, 2].map(|k| b[k] - a[k])) < 0.0 { direction.map(|c| -c) } else { *direction }, true)),
        (Some(EdgeCurve::Ellipse { centre, normal, radius, ratio, .. }), _) if (ratio - 1.0).abs() < 1e-12 => {
            let d = from(centre);
            (dot(d, *normal).abs() < 1e-5 && (dot(d, d).sqrt() - radius).abs() < 1e-5).then(|| (cross(*normal, d), false))
        }
        _ => None,
    };
    let kept = faces.iter().filter(|f| f.borders.as_ref().is_some_and(|b| b.iter().any(|p| zero(from(p)))));
    let mut found: Option<([f64; 3], bool)> = None;
    for (v, straight) in kept.flat_map(|f| f.alone.iter().flatten()).filter_map(along) {
        let long = dot(v, v).sqrt();
        let v = v.map(|c| c / long);
        match found {
            None => found = Some((v, straight)),
            Some((w, s)) if s == straight && dot(v, w).abs() > 1.0 - 1e-9 => {}
            _ => return None,
        }
    }
    found.filter(|(v, _)| v.iter().all(|c| c.is_finite()))
}

/// A point on each edge of a chamfer and how it is asked for there.
type AskedEdges = Vec<([f64; 3], Asked)>;

/// How a chamfer with the distance `first` (mm) and `second` is asked for on each of the edges the
/// object `holder` lists and of those with their middles at `borders`, the edges of its picked
/// faces, and whether the stored faces show it for all of them; None when it is the same on
/// either face. The refusal is (what, the sentence's end).
fn chamfer_asked(design: &Design, shared: &Shared, holder: Option<u64>, borders: &[[f64; 3]], first: f64, second: Second, marked: bool) -> Result<Option<(AskedEdges, bool)>, (&'static str, &'static str)> {
    if matches!(second, Second::Distance(d) if (d - first).abs() < 1e-9) {
        return Ok(None);
    }
    let not_found = ("face of the first distance not found", "has two sizes, and which face takes the first is not found");
    let stored = shared.stored.get_or_init(|| (shared.faces)());
    // a body with a history behind it is newest there: the copy among the others can be older
    let bodies = shared.bodies.get_or_init(|| (shared.body_faces)());
    let all: Vec<&StoredFace> = stored.iter().chain(bodies).collect();
    let same = |a: &Tags, b: &Tags| a.len() == b.len() && a.iter().all(|t| b.contains(t));
    // each edge: where, along what, the outward normals of its two faces where they are told
    let mut edges = Vec::new();
    let pair = |at, along, named: Option<&[Tags]>| {
        let mut untold = None;
        for named in [named, None].into_iter().skip(usize::from(named.is_none())) {
            for faces in [stored, bodies] {
                let ours = faces.iter().filter(|f| named.is_none_or(|n| n.iter().any(|t| same(&f.face.tags, t))));
                match edge_normals(ours, at, along)[..] {
                    [a, b] if a.1 && b.1 => return Some(([a.0, b.0], true)),
                    [a, b] => untold = untold.or(Some(([a.0, b.0], false))),
                    _ => {}
                }
            }
        }
        untold
    };
    let listed = match holder {
        Some(h) => held(design, h).ok_or(not_found)?,
        None => Vec::new(),
    };
    for s in listed {
        let named = match design.refs_of(s, RECIPE)[..] {
            [recipe] => {
                let d = design.bytes(recipe);
                structure::header(d, recipe).and_then(|(_, p)| recipe_entries(d, p)).map(|r| r.0).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        for copy in selection_copies(design, s, false).ok_or(not_found)? {
            let (at, along) = edge_middle(design, s, copy).map_err(|_| not_found)?;
            edges.push((at, along, pair(at, along, Some(&named))));
        }
    }
    for &at in borders {
        let along = border_along(stored, at).ok_or(not_found)?.0;
        edges.push((at, along, pair(at, along, None)));
    }
    let half = std::f64::consts::FRAC_PI_4;
    let even = matches!(second, Second::Angle(a) if (a - half).abs() < 1e-9);
    if even && edges.iter().all(|e| e.2.is_some_and(|(n, _)| dot(n[0], n[1]).abs() < 1e-9)) {
        return Ok(None);
    }
    let (mut found, mut shown) = (Vec::with_capacity(edges.len()), true);
    for (at, along, pair) in edges {
        let side = |n| Some((n, first_face(at, along, n, first, second, marked, &all)?));
        let Some((n, (f, outer, seen))) = pair.and_then(|(n, told)| {
            let told = told.then_some(n).and_then(side);
            told.or_else(|| signed_normals(at, along, n, first, second, &all).and_then(side))
        }) else {
            found.push((at, None));
            continue;
        };
        shown &= seen;
        let way = asked(n, f, outer)
            // an angle in the other face's place is a distance only where the faces are square
            .filter(|w| *w != Asked::Swapped || matches!(second, Second::Distance(_)) || dot(n[0], n[1]).abs() < 1e-9)
            .ok_or(("faces of equal height", "has two sizes on faces of which SolidCraft cannot be told the first"))?;
        found.push((at, Some(way)));
    }
    // an edge of which it is not told is as the others are, where these are alike: the solid is compared
    let told = found.iter().filter_map(|e| e.1).collect::<Vec<Asked>>();
    let all = told.len() == found.len();
    let way = match told.first() {
        Some(&way) if all || told.iter().all(|w| *w == way) => way,
        // at 45 degrees it matters only where the two faces are not square
        _ if even => Asked::Plain,
        _ => return Err(not_found),
    };
    Ok(Some((found.into_iter().map(|(at, w)| (at, w.unwrap_or(way))).collect(), shown && all)))
}

/// The component each of `objects` (features, parameter items) stands in, by the item list
/// its last reference names (FORMAT.md "Which component a feature belongs to"); none for a
/// timeline group, which holds no such reference.
/// A hole as its object says it (FORMAT.md "Hole"), class versions 3 to 7.
#[derive(Debug, PartialEq)]
struct HoleRecord {
    /// 0 simple, 1 clearance, 2 tapped; none: the hole does not say it (class versions 3 and
    /// 4, or a number that was never set).
    tap: Option<u32>,
    /// The fourth is 0 in class version 3, which has three.
    flags: [u8; 4],
    /// 0 simple, 1 counterbore, 2 countersink.
    shape: u32,
    /// It runs along its plane's normal, not against it.
    along: bool,
    /// 0 at points, 1 at a point with a second reference, 2 at distances from edges.
    placement: u32,
    /// The items of the counterbore's depth and diameter, of the countersink's angle and
    /// diameter.
    counterbore: [Option<u64>; 2],
    countersink: [Option<u64>; 2],
    points: Vec<u64>,
    plane: Option<u64>,
    depth: Option<u64>,
    diameter: Option<u64>,
    second: Option<u64>,
    distances: [Option<u64>; 2],
    edges: [Option<u64>; 2],
    thread: Option<u64>,
    tip: Option<u64>,
}

/// A thread (docs/fusion/FORMAT.md "Thread"); lengths in cm.
#[derive(Debug, Clone, PartialEq)]
struct ThreadRecord {
    /// On a shaft (classes `6g`, `3A`), not in a bore.
    external: bool,
    /// The entries of the list behind `external` (class version 4 and later; not understood).
    entries: usize,
    class: String,
    designation: String,
    /// Over the whole length of its faces.
    full: bool,
    major: f64,
    minor: f64,
    /// Cut into the solid, not cosmetic.
    modelled: bool,
    pitch: f64,
    /// The pitch diameter.
    middle: f64,
    /// The tapped hole it belongs to.
    hole: Option<u64>,
    /// A part of the length is at the end its face's axis points to, not at the start.
    far: bool,
    /// The items of its length and its offset.
    items: [Option<u64>; 2],
    /// The holders of its faces: each lists one selection of a face.
    faces: Vec<u64>,
}

/// The fields of the thread `id`, of class version 2 to 5.
fn thread_record(design: &Design, id: u64) -> Option<ThreadRecord> {
    let version = design.class_version(id);
    if !(2..=5).contains(&version) {
        return None;
    }
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 if c.u32()? == 0 => {}
        _ => return None,
    }
    if c.f64()? != 60.0 {
        return None;
    }
    let external = c.u8()?;
    let entries = if version >= 4 {
        let n = c.count(16)?;
        c.take(16 * n)?;
        n
    } else {
        0
    };
    let class = c.s16()?;
    let mut designation = c.s16()?;
    if version == 5 {
        designation = c.s16()?;
    }
    c.s16()?;
    c.s16()?;
    let (full, number) = (c.u8()?, c.u32()?);
    let (major, minor, modelled, pitch, middle) = (c.f64()?, c.f64()?, c.u8()?, c.f64()?, c.f64()?);
    let next = |c: &mut Cursor| -> Option<Option<u64>> { Some(design.reference(c)?.id()) };
    let (hole, items) = (next(&mut c)?, [next(&mut c)?, next(&mut c)?]);
    if c.u8()? != 1 || c.take(40)?.iter().any(|b| *b != 0) {
        return None;
    }
    let n = c.count(11)?;
    let faces: Vec<u64> = (0..n).map(|_| next(&mut c)?).collect::<Option<_>>()?;
    let is = |object: Option<u64>, group: &str| object.is_none_or(|o| design.group(o) == group);
    let right = external <= 1
        && full <= 1
        && modelled <= 1
        && (1..=2).contains(&number)
        && [major, minor, pitch, middle].iter().all(|v| v.is_finite() && *v > 0.0)
        && minor < middle
        && middle < major
        && is(hole, HOLE)
        && items.iter().all(|i| is(*i, ITEM))
        && !faces.is_empty()
        && faces.iter().all(|f| design.group(*f) == PROFILE);
    right.then_some(ThreadRecord { external: external == 1, entries, class, designation, full: full == 1, major, minor, modelled: modelled == 1, pitch, middle, hole, far: number == 1, items, faces })
}

/// The pitches of the ISO metric coarse series (ISO 261), by diameter, mm: every other
/// pitch of a diameter is of the fine series.
const METRIC_COARSE: [(f64, f64); 40] = [
    (1.0, 0.25), (1.1, 0.25), (1.2, 0.25), (1.4, 0.3), (1.6, 0.35), (1.8, 0.35), (2.0, 0.4), (2.2, 0.45), (2.5, 0.45), (3.0, 0.5),
    (3.5, 0.6), (4.0, 0.7), (4.5, 0.75), (5.0, 0.8), (6.0, 1.0), (7.0, 1.0), (8.0, 1.25), (9.0, 1.25), (10.0, 1.5), (11.0, 1.5),
    (12.0, 1.75), (14.0, 2.0), (16.0, 2.0), (18.0, 2.5), (20.0, 2.5), (22.0, 2.5), (24.0, 3.0), (27.0, 3.0), (30.0, 3.5), (33.0, 3.5),
    (36.0, 4.0), (39.0, 4.0), (42.0, 4.5), (45.0, 4.5), (48.0, 5.0), (52.0, 5.0), (56.0, 5.5), (60.0, 5.5), (64.0, 6.0), (68.0, 6.0),
];

/// The designation `text` of a thread as SolidCraft reads it and SolidCraft's key of its
/// series, when it is of a form SolidCraft was seen to take: `M6x1`, `3/8-16 UNC`, and a
/// numbered size (`10-32 UNF`) with the `#` SolidCraft wants in front.
fn thread_designation(text: &str) -> Option<(String, &'static str)> {
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let number = |t: &str| (!t.starts_with('.') && !t.ends_with('.') && t.split('.').count() <= 2 && t.split('.').all(digits)).then(|| t.parse::<f64>().ok())?;
    if let Some((size, pitch)) = text.strip_prefix('M').and_then(|t| t.split_once('x')) {
        let own = (number(size)?, number(pitch)?);
        return Some((text.to_string(), if METRIC_COARSE.contains(&own) { "iso_metric_coarse" } else { "iso_metric_fine" }));
    }
    let (size, series) = text.split_once(' ')?;
    let (size, turns) = size.split_once('-')?;
    let series = [("UNC", "unc"), ("UNF", "unf"), ("UNEF", "unef")].iter().find(|s| s.0 == series)?.1;
    if !digits(turns) {
        return None;
    }
    match size.split_once('/') {
        Some((a, b)) => (digits(a) && digits(b)).then(|| (text.to_string(), series)),
        None => digits(size).then(|| (format!("#{text}"), series)),
    }
}

/// A face of a cosmetic thread: the point (mm) on it once it has the thread's size, and
/// where the file keeps the face as it was before with another radius, a point on that
/// face and how far along its outward normal the thread moved it.
#[derive(Debug, Clone, PartialEq)]
struct ThreadFace {
    before: Option<([f64; 3], f64)>,
    at: [f64; 3],
    turn: Option<ThreadTurn>,
    /// The body records its selection names.
    bodies: Vec<u64>,
}

/// Where the groove of a modelled thread runs: as the first stored copy of its face lies.
/// None where another copy's axis or reference direction is another.
#[derive(Debug, Clone, PartialEq)]
struct ThreadTurn {
    /// The end of the face the axis points away from, on the axis, mm.
    start: [f64; 3],
    axis: [f64; 3],
    /// Across the axis, a quarter turn ahead of the surface's reference direction.
    ahead: [f64; 3],
    /// The face's length, mm.
    length: f64,
}

/// The face of a cosmetic thread among the stored faces `faces`, by its tags `tags`: a
/// cylinder that has the thread's radius `radius` (mm; `inner`: of a bore) in every copy
/// the file keeps of it, or that radius in some and one other in the rest, the face before
/// the thread. Every copy is a whole band on one axis: circles about it at both ends and
/// nothing else but a seam. The points lie half way along what the copies share. Else
/// what stands in the way.
fn thread_face(faces: &[StoredFace], tags: &[(String, Vec<i32>)], radius: f64, inner: bool) -> Result<ThreadFace, &'static str> {
    let same = |own: &[(String, Vec<i32>)]| own.len() == tags.len() && tags.iter().all(|t| own.contains(t));
    let add = |a: [f64; 3], b: [f64; 3], k: f64| [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]];
    let long = |v: [f64; 3]| dot(v, v).sqrt();
    // the first copy's axis (a point, the unit direction) and a direction across it
    let mut frame: Option<([f64; 3], [f64; 3], [f64; 3])> = None;
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    // where the copies of the thread's own size lie: at a chamfer the size moves the end
    let mut set = (f64::INFINITY, f64::NEG_INFINITY);
    let mut other: Option<f64> = None;
    let mut reference: Option<[f64; 3]> = None;
    let mut agree = true;
    for face in faces.iter().filter(|f| same(&f.face.tags)) {
        let Some(Surface::Cone { centre, axis, major, radius: r, ratio, sine, .. }) = &face.face.surface else {
            return Err("face no cylinder");
        };
        if sine.abs() > 1e-12 || *ratio != 1.0 {
            return Err("face no cylinder");
        }
        let Some(edges) = &face.around else {
            return Err("face without edges");
        };
        // the part of `v` across the axis
        let across = |v: [f64; 3]| add(v, *axis, -dot(v, *axis));
        let (base, along) = match frame {
            Some((base, along, _)) => {
                if (dot(along, *axis).abs() - 1.0).abs() > 1e-9 || long(across(add(*centre, base, -1.0))) > 1e-6 {
                    return Err("face stored in several places");
                }
                (base, along)
            }
            None => (*centre, *axis),
        };
        match reference {
            Some(first) => agree &= dot(along, *axis) > 0.0 && long(add(*major, first, -1.0)) < 1e-6,
            None => reference = Some(*major),
        }
        let mut seam: Option<[f64; 3]> = None;
        let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
        for edge in edges {
            match &edge.curve {
                Some(EdgeCurve::Ellipse { centre: at, normal, radius: own, ratio, .. })
                    if *ratio == 1.0
                        && (own - r).abs() < 1e-6
                        && (dot(*normal, *axis).abs() - 1.0).abs() < 1e-9
                        && long(across(add(*at, *centre, -1.0))) < 1e-6
                        && edge.ends.is_none_or(|(a, b)| long(add(a, b, -1.0)) < 1e-6) =>
                {
                    let h = dot(add(*at, base, -1.0), along);
                    (from, to) = (from.min(h), to.max(h));
                }
                Some(EdgeCurve::Line { origin, direction }) if (dot(*direction, *axis).abs() - 1.0).abs() < 1e-9 => {
                    seam = Some(across(add(*origin, *centre, -1.0)));
                }
                _ => return Err("face no whole cylinder"),
            }
        }
        (low, high) = (low.max(from), high.min(to));
        if (r - radius).abs() <= 1e-3 {
            set = (set.0.min(from), set.1.max(to));
        }
        if frame.is_none() {
            // away from the seam
            let out = seam.map_or(across(*major), |s| s.map(|c| -c));
            if long(out) < 1e-9 {
                return Err("face no whole cylinder");
            }
            frame = Some((base, along, out.map(|c| c / long(out))));
        }
        if (r - radius).abs() > 1e-3 {
            match other {
                Some(o) if (o - r).abs() > 1e-6 => return Err("face of several other diameters"),
                _ => other = Some(*r),
            }
        }
    }
    let Some((base, along, out)) = frame else {
        return Err("face not stored");
    };
    if !(high - low > 1e-6) {
        return Err("face no whole cylinder");
    }
    let on = |r: f64| add(add(base, along, (low + high) / 2.0), out, r);
    // a bore's outward normal points to its axis
    let before = other.map(|r| (on(r), if inner { r - radius } else { radius - r }));
    if set.0 > set.1 {
        // no copy has the thread's size: the ends of the others, moved along the cones there
        let end = |h: f64| other.map_or(h, |r| cone_end(faces, base, along, (h, r), radius));
        set = (end(low), end(high));
    }
    let turn = reference.filter(|_| agree && set.1 - set.0 > 1e-6).map(|major| ThreadTurn { start: add(base, along, set.0), axis: along, ahead: cross(along, major), length: set.1 - set.0 });
    Ok(ThreadFace { before, at: on(radius), turn, bodies: Vec::new() })
}

/// Where the end `at` (height along the axis through `base`, radius) of a cylinder is once the
/// cylinder has the radius `radius`: a stored cone between two circles about the axis, one
/// of them that end, is a chamfer the end moves along. Without one it stays.
fn cone_end(faces: &[StoredFace], base: [f64; 3], along: [f64; 3], at: (f64, f64), radius: f64) -> f64 {
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
    for face in faces {
        if !matches!(&face.face.surface, Some(Surface::Cone { sine, .. }) if sine.abs() > 1e-9) {
            continue;
        }
        let circles: Vec<(f64, f64)> = face.around.iter().flatten().filter_map(|edge| match &edge.curve {
            Some(EdgeCurve::Ellipse { centre, normal, radius: own, ratio, .. }) if *ratio == 1.0 && (dot(*normal, along).abs() - 1.0).abs() < 1e-9 => {
                let off = [0, 1, 2].map(|k| centre[k] - base[k]);
                let h = dot(off, along);
                let aside = [0, 1, 2].map(|k| off[k] - h * along[k]);
                (dot(aside, aside).sqrt() < 1e-6).then_some((h, *own))
            }
            _ => None,
        }).collect();
        if !circles.iter().any(|c| near(*c, at)) {
            continue;
        }
        if let Some(far) = circles.iter().find(|c| (c.1 - at.1).abs() > 1e-6) {
            return at.0 + (far.0 - at.0) * (radius - at.1) / (far.1 - at.1);
        }
    }
    at.0
}

/// The groove of the modelled thread `t` along `turn` (docs/fusion/FORMAT.md "Thread"): the
/// plane of its sketch (origin, x away from the axis, y along it), the sketch and the
/// turns. The profile is half a pitch wide at the pitch diameter, its flanks 30 degrees to
/// each side; it starts a pitch before the face, ends a pitch behind `length` and reaches out of
/// the material by a twentieth of the pitch.
fn thread_groove(t: &ThreadRecord, turn: &ThreadTurn, length: f64) -> ([[f64; 3]; 3], Value, f64) {
    let [minor, major, middle] = [t.minor, t.major, t.middle].map(|d| d * MM / 2.0);
    let pitch = t.pitch * MM;
    let half = |r: f64| pitch / 4.0 + (r - middle) * (PI / 6.0).tan() * if t.external { 1.0 } else { -1.0 };
    let (low, high) = if t.external { (minor, major + pitch / 20.0) } else { (minor - pitch / 20.0, major) };
    let mut points = vec![json!({ "id": "origin", "pos": [0.0, 0.0], "fixed": true })];
    for (k, (r, h)) in [(low, -half(low)), (high, -half(high)), (high, half(high)), (low, half(low))].into_iter().enumerate() {
        points.push(json!({ "id": format!("p{}", k + 1), "pos": [r, h - pitch], "fixed": false }));
    }
    let curves: Vec<Value> = (0..4).map(|k| json!({ "type": "line", "a": k + 1, "b": (k + 1) % 4 + 1, "id": format!("l{}", k + 1), "construction": false })).collect();
    let out = thread_out(t, turn);
    ([turn.start, out, turn.axis].map(|v| v.map(num)), json!({ "points": points, "curves": curves, "constraints": [] }), length / pitch + 2.0)
}

/// Where the groove of the modelled thread `t` is at the start of its face, away from the
/// axis.
fn thread_out(t: &ThreadRecord, turn: &ThreadTurn) -> [f64; 3] {
    if t.external { turn.ahead.map(|c| -c) } else { turn.ahead }
}

/// The ring around the modelled thread `t`, between whose ends its groove lies: the plane
/// of its sketch, `from` behind the start of the face, the sketch and a point of its profile.
fn thread_ring(t: &ThreadRecord, turn: &ThreadTurn, from: f64) -> ([[f64; 3]; 3], Value, V2) {
    let past = t.pitch * MM / 10.0;
    let (inner, outer) = (t.minor * MM / 2.0 - past, t.major * MM / 2.0 + past);
    let out = thread_out(t, turn);
    let circle = |r: f64, id: &str| json!({ "type": "circle", "c": 0, "r": num(r), "id": id, "construction": false });
    let sketch = json!({ "points": [{ "id": "origin", "pos": [0.0, 0.0], "fixed": true }], "curves": [circle(inner, "c1"), circle(outer, "c2")], "constraints": [] });
    ([[0, 1, 2].map(|k| turn.start[k] + from * turn.axis[k]), out, cross(turn.axis, out)].map(|v| v.map(num)), sketch, [num((inner + outer) / 2.0), 0.0])
}

/// The designation and series SolidCraft has for the cosmetic thread `t`, when it can be
/// written as SolidCraft's thread over whole faces. Else what stands in the way.
fn thread_of(t: &ThreadRecord) -> Result<(String, &'static str), &'static str> {
    if !t.full {
        return Err("not over the whole length");
    }
    if t.entries != 0 {
        return Err("a list that is not understood");
    }
    thread_designation(&t.designation).ok_or("a designation SolidCraft does not take")
}

/// The faces of the cosmetic thread `t`: whole cylinders, each set to the thread's size
/// over its whole length, also where the thread covers a part of it. Else what stands in
/// the way.
fn thread_faces(design: &Design, shared: &Shared, only: Option<&BTreeSet<u64>>, t: &ThreadRecord) -> Result<Vec<ThreadFace>, &'static str> {
    let radius = if t.external { t.major } else { t.minor } * MM / 2.0;
    let mut out = Vec::new();
    for holder in &t.faces {
        let Some([selection]) = listed(design, *holder).as_deref().map(|s| <[u64; 1]>::try_from(s).ok()).unwrap_or(None) else {
            return Err("face not read");
        };
        if !counts(design, only, selection) {
            continue;
        }
        if design.group(selection) != FACES_PROFILE {
            return Err("face not read");
        }
        let [recipe] = design.refs_of(selection, RECIPE)[..] else {
            return Err("face not read");
        };
        let Some(tags) = recipe_face(design, recipe) else {
            return Err("face not read");
        };
        let face = thread_face(shared.stored.get_or_init(|| (shared.faces)()), &tags, radius, !t.external)?;
        out.push(ThreadFace { bodies: design.refs_of(selection, BODY_RECORD), ..face });
    }
    Ok(out)
}

/// The diameter (cm) of a tapped hole's bore: the minor diameter of its thread, not the
/// hole's own parameter (docs/fusion/FORMAT.md "Hole"). None: the hole is not tapped.
/// `thread` is the class version of the thread the hole names and the thread, where it reads.
fn tapped_bore(tap: Option<u32>, thread: Option<(u32, Option<&ThreadRecord>)>) -> Result<Option<f64>, (String, &'static str)> {
    match thread {
        None if tap != Some(2) => Ok(None),
        None => Err(("no thread".into(), "is tapped and names no thread")),
        Some((version, None)) => Err((format!("thread of class version {version}"), "has a thread whose layout is not read")),
        Some((_, Some(t))) if t.external || !t.minor.is_finite() || t.minor <= 1e-8 => Err(("thread of a shaft".into(), "has a thread that is none of a bore")),
        Some((_, Some(t))) => Ok(Some(t.minor)),
    }
}

fn hole_record(design: &Design, id: u64) -> Option<HoleRecord> {
    let version = design.class_version(id);
    (3..=7).contains(&version).then(|| hole_fields(design, id, version))?
}

/// The fields of a hole of the class version `version`, 3 to 7.
fn hole_fields(design: &Design, id: u64, version: u32) -> Option<HoleRecord> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.u8()? != 0 {
        return None;
    }
    match c.u8()? {
        0 => {}
        1 => {
            for _ in 0..c.count(16)? {
                c.s8()?;
                if c.s8()? != "IntrinsicMetaTypedouble" {
                    return None;
                }
                c.f64()?;
            }
        }
        _ => return None,
    }
    let tap = if version >= 5 { Some(c.u32()?).filter(|t| *t <= 2) } else { None };
    let mut flags = [0; 4];
    let own = if version >= 4 { 4 } else { 3 };
    flags[..own].copy_from_slice(c.take(own)?);
    c.u32()?;
    for _ in 0..if version >= 4 { 4 } else { 0 } {
        c.s16()?;
    }
    let (shape, along, placement) = (c.u32()?, c.u8()?, c.u32()?);
    if shape > 2 || along > 1 || placement > 2 {
        return None;
    }
    for _ in 0..c.count(19)? {
        design.reference(&mut c)?.id()?;
        c.take(8)?;
    }
    let next = |c: &mut Cursor| -> Option<Option<u64>> { Some(design.reference(c)?.id()) };
    let counterbore = [next(&mut c)?, next(&mut c)?];
    let countersink = [next(&mut c)?, next(&mut c)?];
    let n = c.count(11)?;
    let points: Vec<u64> = (0..n).map(|_| next(&mut c)?).collect::<Option<_>>()?;
    let (plane, depth, diameter) = (next(&mut c)?, next(&mut c)?, next(&mut c)?);
    next(&mut c)?;
    let second = next(&mut c)?;
    let distances = [next(&mut c)?, next(&mut c)?];
    let edges = [next(&mut c)?, next(&mut c)?];
    let thread = if version >= 4 { next(&mut c)? } else { None };
    let tip = next(&mut c)?;
    let is = |object: Option<u64>, group: &str| object.is_none_or(|o| design.group(o) == group);
    let items = [counterbore[0], counterbore[1], countersink[0], countersink[1], depth, diameter, distances[0], distances[1], tip];
    let right = !points.is_empty()
        && points.iter().all(|t| design.group(*t) == HOLE_POINT)
        && items.iter().all(|i| is(*i, ITEM))
        && is(plane, HOLE_PLANE)
        && is(second, HOLE_POINT)
        && edges.iter().all(|e| is(*e, PROFILE));
    right.then_some(HoleRecord { tap, flags, shape, along: along == 1, placement, counterbore, countersink, points, plane, depth, diameter, second, distances, edges, thread, tip })
}

/// A hole's point (cm) and the number behind it: 17 and 6 a point on a face, 10 a sketch
/// point.
fn hole_point(design: &Design, id: u64) -> Option<([f64; 3], u32)> {
    hole_point_fields(design, id, design.class_version(id))
}

/// [`hole_point`] of the class version `version`, 0 to 3.
fn hole_point_fields(design: &Design, id: u64, version: u32) -> Option<([f64; 3], u32)> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let before = match version {
        0 => 18,
        1 => 19,
        2 | 3 => 23,
        _ => return None,
    };
    let mut c = Cursor { d, p: p + before };
    let point: [f64; 3] = f64s(&mut c)?;
    let number = c.u32()?;
    point.iter().all(|v| v.is_finite()).then_some((point, number))
}

/// How deep the countersink of the diameter `wide` and the full angle `angle` goes until it
/// is as wide as its hole, `diameter`.
fn cone_depth(wide: f64, diameter: f64, angle: f64) -> f64 {
    (wide - diameter) / 2.0 / (angle / 2.0).tan()
}

/// The point (cm) in front of a hole's normal: where a PCBHole starts, on the board's face.
fn hole_place(design: &Design, id: u64) -> Option<[f64; 3]> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p: p + 6 };
    let at: [f64; 3] = f64s(&mut c)?;
    at.iter().all(|v| v.is_finite()).then_some(at)
}

/// The normal of a hole's plane, a unit vector.
fn hole_normal(design: &Design, id: u64) -> Option<[f64; 3]> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p: p + 2 };
    if c.u32()? != 8 {
        return None;
    }
    let v: [f64; 6] = f64s(&mut c)?;
    let normal = [v[3], v[4], v[5]];
    ((dot(normal, normal) - 1.0).abs() < 1e-9).then_some(normal)
}

/// The pads' centres in the record of a board's PCBExtrude, cm in the component's xy plane;
/// a via's hole is not among them. Before them: whether it makes the holes' plating
/// (docs/fusion/FORMAT.md "PCBExtrude and PCBHole").
fn pad_centres(design: &Design, f: u64) -> Option<(bool, Vec<V2>)> {
    if design.class_version(f) != 4 {
        return None;
    }
    let d = design.bytes(f);
    let mut c = Cursor { d, p: structure::header(d, f)?.1 };
    if c.take(2)? != [0, 1] {
        return None;
    }
    properties(&mut c)?;
    // the id of the body it makes, empty for the drill holes
    c.s16()?;
    if c.u8()? != 0 {
        return None;
    }
    design.reference(&mut c)?;
    let plating = match c.u32()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    // a pad: u32 0, its centre, 20 zero bytes
    let pads: Option<Vec<V2>> = (0..c.count(40)?)
        .map(|_| {
            if c.u32()? != 0 {
                return None;
            }
            let at: V2 = f64s(&mut c)?;
            (c.take(20)? == [0; 20]).then_some(at)
        })
        .collect();
    Some((plating, pads?))
}

/// The thickness, mm, of the copper the PCBExtrude `f` plates a board's holes with, as the
/// design's link to its PCB layout has it: behind the board's outline sketch and in front of
/// the reference to `f` (docs/fusion/FORMAT.md "PCBExtrude and PCBHole").
fn copper_thickness(design: &Design, f: u64) -> Option<f64> {
    let mut links = design.of(PCB_LINK).into_iter().filter_map(|link| {
        let d = design.bytes(link);
        let (_, at) = structure::references_at(d, &design.ids, design.version).into_iter().find(|r| r.0 == f)?;
        let mut c = Cursor { d, p: at.checked_sub(12)? };
        let [copper] = f64s(&mut c)?;
        let sketch = design.refs_of(link, SKETCH_FEATURE);
        (c.u32()? == 3000 && sketch.len() == 1 && copper > 1e-5 && copper < 0.1).then_some(copper * MM)
    });
    links.next().filter(|_| links.next().is_none())
}

/// The numbers of the operations of the feature `f`, as the faces it made or changed have
/// them in their tags (docs/fusion/FORMAT.md "The operations of a face"). None when a table
/// is not read as that says.
fn operations(design: &Design, f: u64) -> Option<BTreeSet<u64>> {
    Some(operation_pairs(design)?.into_iter().filter(|(_, feature)| *feature == f).map(|(number, _)| number).collect())
}

/// Each operation's number with a feature it belongs to, over the design's tables.
fn operation_pairs(design: &Design) -> Option<BTreeSet<(u64, u64)>> {
    let mut out = BTreeSet::new();
    for table in design.of(OPERATIONS) {
        let d = design.bytes(table);
        let mut c = Cursor { d, p: structure::header(d, table)?.1 };
        if c.take(2)? != [0, 0] {
            return None;
        }
        if design.class_version(table) >= 1 {
            for _ in 0..c.count(12)? {
                let feature = c.u64()?;
                for _ in 0..c.count(8)? {
                    out.insert((c.u64()?, feature));
                }
            }
        }
        for _ in 0..c.count(16)? {
            out.insert((c.u64()?, c.u64()?));
        }
    }
    Some(out)
}

/// The features that made the faces the holder of a pattern or a Mirror lists, a feature it
/// names itself among them: for each face the last of `list` that an operation in its tags
/// belongs to, a negative one (a face only trimmed) aside. Else what stands in the way.
fn face_makers(design: &Design, list: &[u64], holder: u64) -> Result<Vec<u64>, &'static str> {
    let pairs = operation_pairs(design).ok_or("a table of operations that is not read")?;
    let mut out = Vec::new();
    for selection in listed(design, holder).filter(|l| !l.is_empty()).ok_or("a list of faces that is not read")? {
        let maker = if design.group(selection) == PLANE_SELECTION {
            held_feature(design, selection)
        } else {
            let tags = match design.refs_of(selection, RECIPE)[..] {
                [recipe] if design.group(selection) == FACES_PROFILE => recipe_face(design, recipe).or_else(|| recipe_whole_face(design, recipe)),
                _ => None,
            };
            let tags = tags.ok_or("a face whose recipe is not read")?;
            let numbers = tags.iter().flat_map(|t| &t.1).filter_map(|n| u64::try_from(*n).ok());
            let place = numbers.flat_map(|n| pairs.range((n, 0)..=(n, u64::MAX))).filter_map(|(_, f)| list.iter().position(|g| g == f)).max();
            place.map(|at| list[at])
        };
        let maker = maker.ok_or("a face no feature before it made")?;
        if !out.contains(&maker) {
            out.push(maker);
        }
    }
    Ok(out)
}

/// A round bar: the middles of its two ends, mm, and its radius. Or the tool of a slot: the
/// bars about two axes and what lies between them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bar {
    ends: [[f64; 3]; 2],
    radius: f64,
    /// From the middle of an upright slot to the axis of one of its round ends; zero for a bar.
    run: V2,
}

impl Bar {
    /// The axes of the two round ends of an upright one, the same one twice for a bar.
    fn axes(&self) -> [V2; 2] {
        let [x, y, _] = self.ends[0];
        [[x - self.run[0], y - self.run[1]], [x + self.run[0], y + self.run[1]]]
    }

    fn is_round(&self) -> bool {
        self.run == [0.0; 2]
    }
}

/// The bar whose round side is the face `face`: a whole cylinder, its material inside.
fn bar(face: &StoredFace) -> Option<Bar> {
    let Some(Surface::Cone { cosine, .. }) = face.face.surface else { return None };
    if face.forward != (cosine > 0.0) {
        return None;
    }
    whole_band(face)
}

/// Whether `face` is the wall of a hole of the radius `radius` that starts at `from`, flat and
/// round, and runs along `way` (unit) to an end that is not flat and lies past `depth`; all mm
/// (docs/fusion/FORMAT.md "Hole").
fn runs_past(face: &StoredFace, from: [f64; 3], way: [f64; 3], radius: f64, depth: f64) -> bool {
    let Some(Surface::Cone { axis, radius: own, ratio, sine, .. }) = face.face.surface else { return false };
    if sine.abs() > 1e-12 || (ratio - 1.0).abs() > 1e-12 || (own - radius).abs() > 1e-5 || dot(axis, way).abs() < 1.0 - 1e-9 {
        return false;
    }
    let Some([a, b]) = face.around.as_deref() else { return false };
    let starts = |e: &NamedEdge| matches!(e.curve, Some(EdgeCurve::Ellipse { centre, ratio, .. }) if (ratio - 1.0).abs() < 1e-12 && (0..3).all(|k| (centre[k] - from[k]).abs() < 1e-4));
    let ends = |e: &NamedEdge| match &e.curve {
        Some(curve @ EdgeCurve::Spline { knots, .. }) => knots.iter().filter_map(|t| curve.spline_point(*t)).any(|p| dot([0, 1, 2].map(|k| p[k] - from[k]), way) > depth + 1e-3),
        _ => false,
    };
    starts(a) && ends(b) || starts(b) && ends(a)
}

/// As [`bar`], wherever its material is.
fn whole_band(face: &StoredFace) -> Option<Bar> {
    let Some(Surface::Cone { radius, ratio, sine, .. }) = face.face.surface else { return None };
    if sine.abs() > 1e-12 || (ratio - 1.0).abs() > 1e-12 || radius <= 0.0 {
        return None;
    }
    let [a, b] = &face.around.as_deref()?[..] else { return None };
    let end = |e: &NamedEdge| match e.curve {
        Some(EdgeCurve::Ellipse { centre, radius: r, ratio, .. }) => {
            // an edge that ends where it began: the whole circle
            let whole = e.ends.is_none_or(|(from, to)| (0..3).all(|k| (from[k] - to[k]).abs() < 1e-6));
            (whole && (ratio - 1.0).abs() < 1e-12 && (r.abs() - radius).abs() < 1e-6).then_some(centre)
        }
        _ => None,
    };
    Some(Bar { ends: [end(a)?, end(b)?], radius, run: [0.0; 2] })
}

/// One round end of a slot's tool: the middles of its two ends, the lower one first, its
/// radius, and from its axis to one of the two edges where its half cylinder stops.
struct RoundEnd {
    ends: [[f64; 3]; 2],
    radius: f64,
    side: [f64; 3],
}

/// The round end of a slot's tool whose round side is the face `face`: half a cylinder, its
/// material inside.
fn round_end(face: &StoredFace) -> Option<RoundEnd> {
    let Some(Surface::Cone { radius, ratio, sine, cosine, .. }) = face.face.surface else { return None };
    if face.forward != (cosine > 0.0) || sine.abs() > 1e-12 || (ratio - 1.0).abs() > 1e-12 || radius <= 0.0 {
        return None;
    }
    let edges = face.around.as_deref().filter(|e| e.len() == 4)?;
    let mut arcs = Vec::new();
    for edge in edges {
        match edge.curve {
            Some(EdgeCurve::Line { .. }) => {}
            Some(EdgeCurve::Ellipse { centre, radius: r, ratio, .. }) if (ratio - 1.0).abs() < 1e-12 && (r.abs() - radius).abs() < 1e-6 => {
                let (from, to) = edge.ends?;
                // half a circle: its ends stand across from each other
                (0..3).all(|k| (from[k] + to[k] - 2.0 * centre[k]).abs() < 1e-6).then_some(())?;
                arcs.push((centre, [0, 1, 2].map(|k| from[k] - centre[k])));
            }
            _ => return None,
        }
    }
    let [mut a, mut b] = arcs[..] else { return None };
    if a.0[2] > b.0[2] {
        std::mem::swap(&mut a, &mut b);
    }
    Some(RoundEnd { ends: [a.0, b.0], radius, side: a.1 })
}

/// The slots whose tools have the round ends `ends`, in pairs: across from each other, as
/// large and as high. The slots do not overlap, so the first end along any line and the next
/// one on it make a slot. None: one is left over.
fn slots(mut ends: Vec<RoundEnd>) -> Option<Vec<Bar>> {
    let place = |e: &RoundEnd| [0, 1].map(|k| (e.ends[0][k] * 1e5).round() as i64);
    ends.sort_by_key(|e| std::cmp::Reverse(place(e)));
    let mut out = Vec::new();
    while let Some(first) = ends.pop() {
        let to = |e: &RoundEnd| [0, 1, 2].map(|k| e.ends[0][k] - first.ends[0][k]);
        let faces = |e: &RoundEnd| {
            let v = to(e);
            let level = v[2].abs() < 1e-6 && (0..3).all(|k| (e.ends[1][k] - first.ends[1][k] - v[k]).abs() < 1e-6);
            level && (e.radius - first.radius).abs() < 1e-6 && [first.side, e.side].iter().all(|s| dot(v, *s).abs() < 1e-6 * first.radius.max(1.0))
        };
        let far = |e: &RoundEnd| to(e)[0].hypot(to(e)[1]);
        let next = (0..ends.len()).filter(|k| faces(&ends[*k])).min_by(|a, b| far(&ends[*a]).total_cmp(&far(&ends[*b])))?;
        let v = to(&ends.remove(next));
        if v[0].hypot(v[1]) < 1e-6 {
            return None;
        }
        out.push(Bar { ends: first.ends.map(|p| [p[0] + v[0] / 2.0, p[1] + v[1] / 2.0, p[2]]), radius: first.radius, run: [v[0] / 2.0, v[1] / 2.0] });
    }
    Some(out)
}

/// The tool the PCBExtrude or PCBHole `f` of a board cut with: the model blob keeps it, apart
/// from the finished board, as one bar for each hole, a slot's among them. Empty: it keeps
/// none. Every face of it is a bar's side or one of its two flat ends, or one of the two round
/// ends, two sides and two flat ends of a slot, or it is not understood.
fn drill_tool(design: &Design, faces: &[StoredFace], component: u64, f: u64) -> Result<Vec<Bar>, &'static str> {
    let Some(numbers) = operations(design, f) else { return Err("has operations that are not read") };
    let mut blobs: BTreeSet<String> = BTreeSet::new();
    for blob in design.of(BLOB_MODEL) {
        let Some((name, _, container)) = structure::blob_object(design.bytes(blob), blob, true, design.version) else { continue };
        if container.id().and_then(|c| design.owner(c)) == Some(component) {
            blobs.insert(name);
        }
    }
    let made = |s: &&StoredFace| {
        s.record.as_ref().is_some_and(|(blob, _)| blobs.contains(&**blob))
            && s.face.tags.iter().flat_map(|t| &t.1).any(|n| u64::try_from(*n).is_ok_and(|n| numbers.contains(&n)))
    };
    let (mut bars, mut halves, mut flat) = (Vec::new(), Vec::new(), 0);
    for face in faces.iter().filter(made) {
        match (&face.face.surface, bar(face)) {
            (Some(Surface::Plane { .. }), _) => flat += 1,
            (_, Some(bar)) => bars.push(bar),
            _ => halves.push(round_end(face).ok_or("has a tool that is not round holes and slots alone")?),
        }
    }
    let slots = slots(halves).ok_or("has a tool that is not round holes and slots alone")?;
    if flat != 2 * bars.len() + 4 * slots.len() {
        return Err("has a tool that is not round holes and slots alone");
    }
    bars.extend(slots);
    Ok(bars)
}

/// The straight edge the holder `holder` names alone: its start and its vector, cm.
fn straight_edge(design: &Design, holder: u64) -> Option<([f64; 3], [f64; 3])> {
    let list = held(design, holder)?;
    let [selection] = list[..] else { return None };
    let copy = selection_copy(design, selection, true).filter(|c| design.group(*c) == STRAIGHT_EDGE)?;
    let e = design.bytes(copy);
    let (_, p) = structure::header(e, copy)?;
    if e.len() != p + 2 + 48 + 5 {
        return None;
    }
    let v: [f64; 6] = f64s(&mut Cursor { d: e, p: p + 2 })?;
    Some(([v[0], v[1], v[2]], [v[3], v[4], v[5]]))
}

/// Whether `near`, a hole's stored point (cm) in its plane across `normal`, already stands
/// `distance` from what the holder `holder` names alone: a straight edge along the plane or
/// a planar face across it.
fn stands_off(design: &Design, shared: &Shared, near: [f64; 3], normal: [f64; 3], holder: u64, distance: f64) -> bool {
    let (from, across) = match straight_edge(design, holder) {
        Some((start, v)) => {
            let length = dot(v, v).sqrt();
            if length < 1e-9 {
                return false;
            }
            (start, cross(normal, v).map(|c| c / length))
        }
        None => match selected_plane(design, shared, None, Some(holder), held(design, holder), recipe_whole_face) {
            Ok(HeldPlane { point, normal, .. }) => (point.map(|c| c / MM), normal),
            Err(_) => return false,
        },
    };
    is_off(near, normal, from, across, distance)
}

/// A point in the plane of the sketch `sketch` far from every part, 10 m along its x.
fn aside(sketch: &Feature) -> Option<[f64; 3]> {
    let Feature::Sketch { plane, .. } = sketch else { return None };
    let [o, x, _] = plane.unwrap_or([[0.0; 3], [1.0, 0.0, 0.0], [0.0; 3]]);
    Some([0, 1, 2].map(|k| o[k] + 1e4 * x[k]))
}

/// Whether `near` is `distance` along `across` from `from`, to either side; false when
/// `across` is no unit vector in the plane across `normal`: an edge that does not run along
/// the plane, a face that does not stand across it.
fn is_off(near: [f64; 3], normal: [f64; 3], from: [f64; 3], across: [f64; 3], distance: f64) -> bool {
    let off = dot([0, 1, 2].map(|k| near[k] - from[k]), across);
    (dot(across, across) - 1.0).abs() < 1e-9 && dot(across, normal).abs() < 1e-7 && (off.abs() - distance.abs()).abs() < 1e-6
}

/// Whether `second` lies on the line through `first` along the unit vector `normal`.
fn on_axis(first: [f64; 3], second: [f64; 3], normal: [f64; 3]) -> bool {
    let away = [0, 1, 2].map(|k| second[k] - first[k]);
    let along = dot(away, normal);
    (0..3).all(|k| (away[k] - along * normal[k]).abs() < 1e-7)
}

/// The point in the plane through `near` across `normal` that stands `distances[k]` from
/// the line `edges[k]` (start, vector; in that plane) for both k: of the four such points
/// the one nearest to `near`, the place the hole was first put at (FORMAT.md "Hole").
/// None when the lines do not lie in the plane, run alike, or two points are as near.
fn from_edges(near: [f64; 3], normal: [f64; 3], edges: [([f64; 3], [f64; 3]); 2], distances: [f64; 2]) -> Option<[f64; 3]> {
    let mut across = [[0.0; 3]; 2];
    for (k, (_, v)) in edges.iter().enumerate() {
        let length = dot(*v, *v).sqrt();
        if length < 1e-9 || dot(*v, normal).abs() > 1e-7 * length {
            return None;
        }
        let w = cross(normal, *v);
        across[k] = w.map(|c| c / length);
    }
    // P = near + a u + b v in the plane: two equations across the lines
    let det = dot(cross(across[0], across[1]), normal);
    if det.abs() < 1e-6 {
        return None;
    }
    let mut found: Vec<(f64, [f64; 3])> = Vec::new();
    for signs in [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]] {
        // across[k] . (P - near) = r[k]
        let r = [0, 1].map(|k| {
            let from = [0, 1, 2].map(|i| edges[k].0[i] - near[i]);
            dot(across[k], from) + signs[k] * distances[k]
        });
        // P - near = (r0 (w1 x n) + r1 (n x w0)) / det
        let (a, b) = (cross(across[1], normal), cross(normal, across[0]));
        let point = [0, 1, 2].map(|i| near[i] + (r[0] * a[i] + r[1] * b[i]) / det);
        let away = [0, 1, 2].map(|i| point[i] - near[i]);
        found.push((dot(away, away).sqrt(), point));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    (found[1].0 - found[0].0 > 1e-6).then_some(found[0].1)
}

fn components_of(design: &Design, objects: &[u64]) -> Vec<Option<u64>> {
    let mut of_list: HashMap<u64, u64> = HashMap::new();
    for owner in design.of(OWNER) {
        let component = design.owner(owner).filter(|c| design.group(*c) == COMPONENT);
        if let (Some(component), Some(&items)) = (component, design.refs_of(owner, ITEM_LIST).last()) {
            of_list.insert(items, component);
        }
    }
    objects.iter().map(|&f| design.owner(f).and_then(|l| of_list.get(&l).copied())).collect()
}

/// The features of each component, in the timeline's order: (component, its features, the
/// entries of [`NEUTRAL`] that stand with them, counted by their place in that table).
type Split = Vec<(u64, Vec<u64>, [usize; NEUTRAL.len()])>;

fn split(design: &Design, list: &[u64]) -> Result<Split, Refusal> {
    let components = components_of(design, list);
    let mut out: Split = Vec::new();
    for (k, &f) in list.iter().enumerate() {
        let group = design.group(f);
        // a group counts for the component of the first entry behind it that has one
        let component = match group == GROUP {
            true => components[k..].iter().flatten().next().copied(),
            false => components[k],
        };
        let Some(component) = component else {
            if group == GROUP {
                continue;
            }
            let kind = KINDS.iter().find(|k| k.0 == group).map_or(group, |k| k.1);
            return Err(refusal("feature-component", kind, format!("the component of the feature {f} ({kind}) is not read")));
        };
        let at = match out.iter().position(|x| x.0 == component) {
            Some(at) => at,
            None => {
                out.push((component, Vec::new(), [0; NEUTRAL.len()]));
                out.len() - 1
            }
        };
        match NEUTRAL.iter().position(|n| n.0 == group) {
            Some(n) => out[at].2[n] += 1,
            None => out[at].1.push(f),
        }
    }
    Ok(out)
}

/// Gives each component that holds no feature of the feature list `list` that makes or
/// changes a body the features of its item list that only the timeline holds, in the
/// timeline's order (FORMAT.md "Features the feature list leaves out"). One that holds
/// RemoveBodies there and nothing else has both, as the timeline orders them: what made the
/// removed bodies is left out of the list. A component with listed features gets those the
/// list leaves out at their place among them (FORMAT.md "One command, one feature in each
/// component"): a copy of a listed feature where that one stands in the list, any other
/// where the timeline has it. Returns the
/// components whose bodies such a base feature holds because a feature of the list
/// brought them from another component, with that feature.
fn unlisted(design: &Design, list: &[u64], parts: &mut Split) -> HashMap<u64, u64> {
    let mut listed: BTreeSet<u64> = list.iter().copied().collect();
    let mut seen = BTreeSet::new();
    let mut items: Vec<u64> = Vec::new();
    let timelines: Vec<Vec<u64>> = design.of(TIMELINE).iter().map(|&t| structure::timeline_items(design.bytes(t), t, design.version).unwrap_or_default()).collect();
    let mut timeline: HashMap<u64, usize> = HashMap::new();
    for (k, f) in timelines.iter().flatten().enumerate() {
        timeline.entry(*f).or_insert(k);
    }
    for part in parts.iter_mut().filter(|p| p.1.iter().all(|f| design.group(*f) == REMOVE_BODY && timeline.contains_key(f))) {
        for f in std::mem::take(&mut part.1) {
            listed.remove(&f);
        }
    }
    for all in timelines {
        items.extend(all.into_iter().filter(|i| !listed.contains(i) && design.is_feature(*i) && seen.insert(*i)));
    }
    let full: BTreeSet<u64> = parts.iter().filter(|p| !p.1.is_empty()).map(|p| p.0).collect();
    let mut bases: HashMap<u64, u64> = HashMap::new();
    let mut beside: Vec<(u64, u64)> = Vec::new();
    for (&f, component) in items.iter().zip(components_of(design, &items)) {
        let Some(component) = component else { continue };
        if full.contains(&component) {
            beside.push((component, f));
            continue;
        }
        let at = match parts.iter().position(|x| x.0 == component) {
            Some(at) => at,
            None => {
                parts.push((component, Vec::new(), [0; NEUTRAL.len()]));
                parts.len() - 1
            }
        };
        let group = design.group(f);
        match NEUTRAL.iter().position(|n| n.0 == group) {
            Some(n) => parts[at].2[n] += 1,
            None => parts[at].1.push(f),
        }
        if group == BASE_FEATURE {
            bases.insert(f, component);
        }
    }
    let mut moved = HashMap::new();
    for &f in list.iter().filter(|f| design.group(**f) == MOVER) {
        for component in design.refs_of(f, BASE_FEATURE).iter().filter_map(|b| bases.get(b)) {
            moved.entry(*component).or_insert(f);
        }
    }
    put_beside(design, list, &timeline, &beside, parts);
    moved
}

/// Puts the features `beside` (component, feature; as the timeline orders them), which the
/// feature list `list` leaves out, among the listed ones of their components. The entries of
/// [`NEUTRAL`] and suppressed features change no body and are passed over.
fn put_beside(design: &Design, list: &[u64], timeline: &HashMap<u64, usize>, beside: &[(u64, u64)], parts: &mut Split) {
    let originals = commands(design, list);
    // where each feature stands in the list; one put in counts with the one it stands behind
    let mut stands: HashMap<u64, usize> = list.iter().enumerate().map(|(k, f)| (*f, k)).collect();
    let states: BTreeSet<u64> = design.of(STATE).into_iter().collect();
    for &(component, f) in beside {
        let neutral = NEUTRAL.iter().any(|n| n.0 == design.group(f));
        if neutral || structure::suppressed(design.bytes(f), &states, design.version) {
            continue;
        }
        let Some(own) = parts.iter_mut().find(|p| p.0 == component).map(|p| &mut p.1) else { continue };
        let original = command(design.bytes(f)).and_then(|c| originals.get(&(design.group(f), c)));
        // a RemoveBody can stand in front of what made its body
        let maker = Some(f).filter(|f| design.group(*f) == REMOVE_BODY).and_then(|f| removed_body(design, f)).and_then(|r| body_record(design, r)).map(|b| b.1);
        let at = match original.map(|o| stands[o]) {
            Some(place) => own.iter().take_while(|g| stands[g] <= place).count(),
            None => own.iter().rposition(|g| timeline.get(g).is_some_and(|k| *k < timeline[&f]) || Some(*g) == maker).map_or(0, |k| k + 1),
        };
        let place = original.or(at.checked_sub(1).map(|k| &own[k])).map_or(0, |g| stands[g]);
        stands.insert(f, place);
        own.insert(at, f);
    }
}

/// The GUID of the command that made the feature `d`, which every feature the command made
/// has (FORMAT.md "One command, one feature in each component"): the text of 36 characters
/// in front of three bytes 0 and the list of the feature's parts. None: zeros, the command
/// made one feature.
fn command(d: &[u8]) -> Option<&[u8]> {
    const TEXT: usize = 4 + 2 * 36;
    let text = |p: usize| {
        d[p..p + 4] == [36, 0, 0, 0]
            && d[p + 4..p + TEXT].chunks(2).all(|c| c[1] == 0 && (c[0].is_ascii_hexdigit() || c[0] == b'-'))
            && matches!(d[p + TEXT..p + TEXT + 8], [0, 0, 0, _, 0, 0, 0, 1])
    };
    let p = (19..d.len().saturating_sub(TEXT + 7)).find(|p| text(*p))?;
    let guid = &d[p + 4..p + TEXT];
    guid.iter().any(|c| !matches!(c, 0 | b'0' | b'-')).then_some(guid)
}

/// The features of the feature list `list` by their class and the command that made them.
fn commands<'a>(design: &'a Design, list: &[u64]) -> HashMap<(&'a str, &'a [u8]), u64> {
    let mut out = HashMap::new();
    for &f in list {
        if let Some(c) = command(design.bytes(f)) {
            out.entry((design.group(f), c)).or_insert(f);
        }
    }
    out
}

/// The body records of the bodies the ComponentFromBodies `mover` took out of its
/// component: those the selections of its holder name (docs/fusion/FORMAT.md
/// "ComponentFromBodies").
fn moved_records(design: &Design, mover: u64) -> Vec<u64> {
    let mut out = Vec::new();
    for holder in design.refs_of(mover, PROFILE) {
        for selection in design.refs_of(holder, BODY_SELECTION) {
            for record in design.refs_of(selection, BODY_RECORD) {
                if !out.contains(&record) {
                    out.push(record);
                }
            }
        }
    }
    out
}

/// What a feature does with bodies, by the body records it names (docs/fusion/FORMAT.md "The
/// features of a moved body").
#[derive(Debug, Default, PartialEq)]
struct Change {
    /// The bodies it changes.
    changed: Vec<u64>,
    /// The bodies it needs beside them: a Combine's tools, those a join takes in whole, those
    /// a Mirror or a pattern copies, those a Split cuts.
    needs: Vec<u64>,
    /// Those that are no bodies of their own behind it.
    used: Vec<u64>,
    /// The features a Mirror or a pattern repeats.
    repeats: Vec<u64>,
}

/// What each feature of a design's feature list does with bodies.
struct Changes {
    /// The feature list, with the features it leaves out that act beside listed ones
    /// ([`whole_list`]).
    list: Vec<u64>,
    place: HashMap<u64, usize>,
    components: Vec<Option<u64>>,
    /// Beside `list`.
    of: Vec<Change>,
    /// The body records each feature made.
    made: HashMap<u64, Vec<u64>>,
    /// The base features ComponentFromBodies filled, with the feature.
    filled: HashMap<u64, u64>,
}

/// The feature list `list` with the features [`put_beside`] put among those of the components
/// `parts`, each behind the one it stands behind there. Not the RemoveBodies and the base
/// features: those belong to a feature that moves the body.
fn whole_list(design: &Design, list: &[u64], parts: &Split) -> Vec<u64> {
    let listed: BTreeSet<u64> = list.iter().copied().collect();
    let mut out = list.to_vec();
    for (_, own, _) in parts.iter().filter(|p| p.1.iter().any(|f| listed.contains(f))) {
        let mut last = None;
        for &f in own {
            let at = out.iter().position(|g| *g == f);
            if at.is_none() && design.group(f) != REMOVE_BODY && !is_base(design.group(f)) {
                // a copy stands behind its original, which may be behind the one in front of it
                let original = command(design.bytes(f)).and_then(|c| out.iter().position(|g| design.group(*g) == design.group(f) && command(design.bytes(*g)) == Some(c)));
                let behind = last.max(original).map_or(0, |k| k + 1);
                out.insert(behind, f);
                last = Some(behind);
            } else {
                last = last.max(at);
            }
        }
    }
    out
}

fn changes(design: &Design, parts: &Split) -> Result<Changes, Refusal> {
    let list = whole_list(design, &feature_list(design)?, parts);
    let mut made: HashMap<u64, Vec<u64>> = HashMap::new();
    for r in design.of(BODY_RECORD) {
        if let Some((_, maker, _)) = body_record(design, r) {
            made.entry(maker).or_default().push(r);
        }
    }
    let of_kind = |group: &'static str| list.iter().copied().filter(move |f| design.group(*f) == group);
    Ok(Changes {
        place: list.iter().enumerate().map(|(k, f)| (*f, k)).collect(),
        components: components_of(design, &list),
        of: list.iter().map(|f| change(design, *f)).collect(),
        made,
        filled: of_kind(MOVER).flat_map(|m| design.refs_of(m, BASE_FEATURE).into_iter().map(move |b| (b, m))).collect(),
        list,
    })
}

/// What the feature `f` does with bodies. One whose record is not read, or of a kind that is
/// not, changes every body it names, itself or by an edge or a face; the kinds that name a
/// body and leave it as it is are left out.
fn change(design: &Design, f: u64) -> Change {
    let group = design.group(f);
    if [SKETCH_FEATURE, MOVER, PASTE_BODIES].contains(&group) || is_base(group) || NEUTRAL.iter().any(|n| n.0 == group) {
        return Change::default();
    }
    let sets = design.refs(f).into_iter().filter(|s| [EDGE_SET, CHAMFER_SET].contains(&design.group(*s)));
    let holders: BTreeSet<u64> = std::iter::once(f).chain(sets).flat_map(|o| design.refs_of(o, PROFILE)).collect();
    let named = |holders: &[u64], kinds: &[&str]| -> Vec<u64> {
        let selections = holders.iter().flat_map(|h| design.refs(*h)).filter(|s| kinds.contains(&design.group(*s)));
        selections.flat_map(|s| design.refs_of(s, BODY_RECORD)).collect::<BTreeSet<u64>>().into_iter().collect()
    };
    let holders: Vec<u64> = holders.into_iter().collect();
    let bodies = |holders: &[u64]| named(holders, &[BODY_SELECTION]);
    let copies = |kind: u32, objects: u64, join: bool| match kind {
        1 => held_features(design, objects).map(|repeats| Change { repeats, ..Change::default() }),
        2 if join => Some(Change { changed: bodies(&[objects]), ..Change::default() }),
        2 => Some(Change { needs: bodies(&[objects]), ..Change::default() }),
        _ => None,
    };
    let read = match group {
        EXTRUDE | REVOLVE | SWEEP | BOX | CYLINDER => match sweep(design, f) {
            Some((4, _)) => Some(Change::default()),
            Some((_, Some(acts))) => Some(Change { changed: bodies(&acts.holders), needs: acts.used.clone(), used: acts.used, repeats: Vec::new() }),
            _ => Some(Change { changed: bodies(&holders), ..Change::default() }),
        },
        COMBINE => combine_record(design, f).map(|c| {
            let needs = bodies(&c.tools);
            Change { changed: bodies(&[c.target]), used: if c.keep { Vec::new() } else { needs.clone() }, needs, repeats: Vec::new() }
        }),
        REMOVE_BODY => removed_body(design, f).map(|r| Change { changed: vec![r], used: vec![r], ..Change::default() }),
        MIRROR => mirror_record(design, f).and_then(|m| copies(m.kind, m.objects, m.join)),
        PATTERN => pattern_record(design, f).and_then(|p| copies(p.kind, p.objects?, false)),
        CIRCULAR => circular_record(design, f).and_then(|p| copies(p.kind, p.objects?, false)),
        // it changes the bodies it cuts, and its pieces need them
        SPLIT => split_record(design, f).and_then(|s| split_bodies(design, &s.bodies)).map(|cut| Change { changed: cut.clone(), needs: cut, ..Change::default() }),
        _ => None,
    };
    read.unwrap_or_else(|| Change { changed: named(&holders, &[BODY_SELECTION, FACES_PROFILE]), ..Change::default() })
}

/// The features a component has in place of the base feature that holds a body brought from
/// another component.
#[derive(Debug, PartialEq)]
struct Brought {
    /// The features, the component's own behind them.
    list: Vec<u64>,
    /// Those of other components, each with its own.
    theirs: HashMap<u64, u64>,
    /// The body records those act on here: of a feature on several bodies the others count
    /// for nothing.
    records: BTreeSet<u64>,
    /// The records of the bodies those leave beside the one brought: they are removed behind
    /// them.
    beside: Vec<u64>,
}

/// The features that give a component the body the ComponentFromBodies `mover` brought it,
/// `own` being the component's own: every feature in front of the mover that made the body,
/// changed it or did so with a body that went into it, in the order of the feature list,
/// each sketch in front of the first that needs it, and behind them the component's
/// features without the base feature that holds the body (docs/fusion/MAPPING.md "History",
/// "A body moved into a new component"). `homes`: the component of each sketch and its
/// feature.
fn brought(design: &Design, changes: &Changes, homes: &HashMap<u64, (u64, u64)>, mover: u64, own: &[u64]) -> Result<Brought, Refusal> {
    let kind_of = |f: u64| match design.group(f) {
        EXTRUDE => "Extrude",
        REVOLVE => "Revolve",
        HOLE => "Hole",
        COMBINE => "Combine",
        group => KINDS.iter().find(|k| k.0 == group).map_or(group, |k| k.1),
    };
    let no = |what: &str, why: &str| {
        let kind = kind_of(mover);
        refusal(MOVED, &format!("{kind}: {what}"), format!("the component's bodies were made in another component and brought here by {kind}: {why}"))
    };
    let third = || no("body made in a third component", "the body, or one that went into it, was not made in the component it was taken from");
    let made_by = |f: u64| no(&format!("body made by {}", kind_of(f)), &format!("the body, or one that went into it, was made by {}, which gives it no history here", kind_of(f)));
    let taken_by = |mover: u64| match moved_records(design, mover)[..] {
        [record] => Ok(record),
        [] => Err(no("body not found", "the record of the body it brought is not found")),
        _ => Err(no("several bodies", "it brought several bodies, which are not told apart")),
    };
    let component = |place: usize| changes.components[place];
    let end = *changes.place.get(&mover).ok_or_else(third)?;
    let body = taken_by(mover)?;
    // the bodies, each with the place up to which it is one of the chain's, and the components
    // they were made in
    let mut records: BTreeMap<u64, usize> = BTreeMap::new();
    let mut from: BTreeSet<Option<u64>> = [component(end)].into();
    let mut gone: BTreeSet<u64> = BTreeSet::new();
    let mut members: BTreeSet<usize> = BTreeSet::new();
    // the base features that hold bodies of the chain, each with its component
    let mut bases: BTreeMap<u64, u64> = BTreeMap::new();
    let mut next = vec![(body, end)];
    loop {
        while let Some((record, until)) = next.pop() {
            if records.get(&record).is_some_and(|u| *u >= until) {
                continue;
            }
            records.insert(record, until);
            let maker = body_record(design, record).map(|r| r.1).ok_or_else(|| no("body not found", "the record of a body is not read"))?;
            if let Some(&earlier) = changes.filled.get(&maker) {
                // an earlier ComponentFromBodies brought it: on in the component it was in
                let place = changes.place.get(&earlier).copied().filter(|p| *p < until).ok_or_else(third)?;
                from.insert(component(place));
                let before = taken_by(earlier)?;
                gone.insert(before);
                if before == body {
                    return Err(third());
                }
                next.push((before, place));
                continue;
            }
            if is_base(design.group(maker)) {
                if changes.place.get(&maker).is_some_and(|p| *p >= until) {
                    return Err(third());
                }
                let home = components_of(design, &[maker]).first().copied().flatten().ok_or_else(third)?;
                bases.insert(maker, home);
                continue;
            }
            let copy = matches!(design.group(maker), MIRROR | PATTERN | CIRCULAR);
            let piece = design.group(maker) == SPLIT;
            if !copy && !piece && !matches!(design.group(maker), EXTRUDE | REVOLVE | BOX | CYLINDER) {
                return Err(made_by(maker));
            }
            let place = changes.place.get(&maker).copied().filter(|p| *p < until).ok_or_else(third)?;
            if (copy || piece) && changes.of[place].needs.is_empty() {
                return Err(made_by(maker));
            }
            let of = &changes.of[place].changed;
            if !piece && !of.is_empty() && !of.contains(&record) {
                return Err(no("a piece of another body", &format!("the body, or one that went into it, was made by {}, which changed another body with it", kind_of(maker))));
            }
            members.insert(place);
            next.extend(changes.of[place].needs.iter().map(|r| (*r, place)));
        }
        // the next feature that changes one of the bodies, or repeats one that does
        let acts = |place: usize, at: usize| changes.of[place].changed.iter().any(|r| records.get(r).is_some_and(|until| at < *until));
        let found = (0..end).find(|&p| {
            let repeated = |g: &u64| changes.place.get(g).is_some_and(|k| members.contains(k) && acts(*k, p));
            !members.contains(&p) && (acts(p, p) || changes.of[p].repeats.iter().any(repeated))
        });
        let Some(place) = found else { break };
        members.insert(place);
        next.extend(changes.of[place].needs.iter().map(|r| (*r, place)));
    }
    if members.is_empty() && !bases.is_empty() {
        // nothing changed the imported body: the component's own base feature holds it
        return Ok(Brought { list: own.to_vec(), theirs: HashMap::new(), records: BTreeSet::new(), beside: Vec::new() });
    }
    if members.iter().map(|p| component(*p)).chain(bases.values().map(|c| Some(*c))).any(|c| !from.contains(&c)) {
        return Err(no("a feature of another component", "a feature of another component than the one it was taken from made or changed the body"));
    }
    // the other bodies the features make and none of them takes in: the component does not
    // have them
    gone.extend(members.iter().flat_map(|p| &changes.of[*p].used));
    let made = members.iter().filter_map(|p| changes.made.get(&changes.list[*p])).flatten();
    let beside: BTreeSet<u64> = made.chain(records.keys()).copied().filter(|r| *r != body && !gone.contains(r)).collect();
    if let Some((_, own, _)) = body_record(design, body).filter(|r| design.group(r.1) == REVOLVE) {
        if beside.iter().any(|r| body_record(design, *r).is_some_and(|r| r.1 == own)) {
            return Err(no("one of a revolve's several bodies", "the body is one of the several a revolve made, which are not told apart"));
        }
    }
    let mut list: Vec<u64> = bases.keys().copied().collect();
    let mut theirs: HashMap<u64, u64> = bases.into_iter().collect();
    for &place in &members {
        let f = changes.list[place];
        let (Some(home), true) = (component(place), theirs.get(&f).is_none()) else { return Err(third()) };
        if [EXTRUDE, REVOLVE].contains(&design.group(f)) {
            for selection in design.refs_of(f, PROFILE).into_iter().flat_map(|p| design.refs_of(p, SELECTION)) {
                let sketch = selection_sketch(design.bytes(selection)).and_then(|s| homes.get(&s));
                let Some(&(at, feature)) = sketch.filter(|s| s.0 == home && design.group(s.1) == SKETCH_FEATURE) else { continue };
                if changes.place.get(&feature).is_some_and(|p| *p < place) && theirs.insert(feature, at).is_none() {
                    list.push(feature);
                }
            }
        }
        theirs.insert(f, home);
        list.push(f);
    }
    let held = design.refs_of(mover, BASE_FEATURE);
    list.extend(own.iter().copied().filter(|f| !held.contains(f)));
    Ok(Brought { list, theirs, records: records.into_keys().collect(), beside: beside.into_iter().collect() })
}

/// Whether the selection `s` counts where only the bodies `only` do: one that names no body
/// record does.
fn counts(design: &Design, only: Option<&BTreeSet<u64>>, s: u64) -> bool {
    only.is_none_or(|only| {
        let records = design.refs_of(s, BODY_RECORD);
        records.is_empty() || records.iter().any(|r| only.contains(r))
    })
}

/// The features `list` of the component `component` with, in front of each extrude or
/// revolve whose profile is of a sketch of another component that stands before it in the
/// first of the orders `order` that holds both, that sketch's feature, once (docs/fusion/MAPPING.md "History", "A sketch of
/// another component"); a sketch drawn inside a base feature, of any component, is put in
/// the same way, as the sketch object itself. And how many of each of the two were put in.
fn lent(design: &Design, homes: &HashMap<u64, (u64, u64)>, order: &[HashMap<u64, usize>], component: u64, list: &[u64]) -> (Vec<u64>, (usize, usize)) {
    let before = |a: u64, b: u64| order.iter().find_map(|o| Some(o.get(&a)? < o.get(&b)?)) == Some(true);
    let mut out: Vec<u64> = Vec::with_capacity(list.len());
    let mut count = (0, 0);
    for &f in list {
        if [EXTRUDE, REVOLVE].contains(&design.group(f)) {
            for profile in design.refs_of(f, PROFILE) {
                for selection in design.refs_of(profile, SELECTION) {
                    let Some(sketch) = selection_sketch(design.bytes(selection)) else { continue };
                    let Some(&(home, feature)) = homes.get(&sketch) else { continue };
                    if is_base(design.group(feature)) {
                        if before(feature, f) && !out.contains(&sketch) {
                            out.push(sketch);
                            count.1 += 1;
                        }
                        continue;
                    }
                    if home == component {
                        continue;
                    }
                    if before(feature, f) && !out.contains(&feature) && !list.contains(&feature) {
                        out.push(feature);
                        count.0 += 1;
                    }
                }
            }
        }
        out.push(f);
    }
    (out, count)
}

/// The features of each component of the design: those of the feature list ([`split`])
/// and, for a component that has none there, those only the timeline holds ([`unlisted`]);
/// a PasteBodies is the base feature it makes, a ComponentFromBodies the RemoveBody it makes
/// in the component the body left.
fn parts_of(design: &Design) -> Result<(Split, HashMap<u64, u64>), Refusal> {
    let list = feature_list(design)?;
    let mut parts = split(design, &list)?;
    let moved = unlisted(design, &list, &mut parts);
    for part in &mut parts {
        let own = part.1.clone();
        part.1.retain(|f| design.group(*f) != MOVER || !removed_by(design, *f).is_some_and(|r| own.contains(&r)));
    }
    if parts.iter().any(|p| p.1.iter().any(|f| design.group(*f) == PASTE_BODIES)) {
        let mut made: HashMap<u64, usize> = HashMap::new();
        for r in design.of(BODY_RECORD) {
            if let Some((_, maker, _)) = body_record(design, r) {
                *made.entry(maker).or_default() += 1;
            }
        }
        for part in &mut parts {
            let own = std::mem::take(&mut part.1);
            let stays = |k: usize| !own.get(k + 1).is_some_and(|next| pasted_as(design, own[k], &made) == Some(*next));
            part.1 = own.iter().enumerate().filter(|(k, _)| stays(*k)).map(|(_, f)| *f).collect();
        }
    }
    Ok((parts, moved))
}

/// The RemoveBody by which the one body the ComponentFromBodies `mover` takes leaves its
/// component (docs/fusion/FORMAT.md "ComponentFromBodies").
fn removed_by(design: &Design, mover: u64) -> Option<u64> {
    let removes: BTreeSet<u64> = design.refs_of(mover, REMOVE_BODY).into_iter().collect();
    let ([record], Some(&remove), 1) = (&moved_records(design, mover)[..], removes.first(), removes.len()) else { return None };
    (removed_body(design, remove) == Some(*record)).then_some(remove)
}

/// The base feature that holds the bodies the PasteBodies `f` puts into its component
/// (docs/fusion/FORMAT.md "PasteBodies"); none when `f` is another feature, or when the base
/// feature does not hold one body for each body taken. `made`: how many body records name
/// each feature as their maker.
fn pasted_as(design: &Design, f: u64, made: &HashMap<u64, usize>) -> Option<u64> {
    if design.group(f) != PASTE_BODIES {
        return None;
    }
    let distinct = |group| design.refs_of(f, group).into_iter().collect::<BTreeSet<u64>>();
    let base = distinct(BASE_FEATURE);
    let base = *base.first().filter(|_| base.len() == 1)?;
    let taken = distinct(PROFILE).len();
    let own = design.refs_of(base, BODY).into_iter().filter(|b| own_body(design.bytes(*b))).collect::<BTreeSet<u64>>().len();
    (taken > 0 && own == taken && made.get(&base) == Some(&taken)).then_some(base)
}

/// What the components of a design share.
struct Shared<'a> {
    /// The tagged faces of the design's model blobs, read when a feature names a face.
    faces: &'a dyn Fn() -> Vec<StoredFace>,
    stored: std::cell::OnceCell<Vec<StoredFace>>,
    /// The tagged faces of the bodies stored with a history (`.smbh`), asked for by a chamfer
    /// of two sizes.
    body_faces: &'a dyn Fn() -> Vec<StoredFace>,
    bodies: std::cell::OnceCell<Vec<StoredFace>>,
    /// What the model blobs keep for the copies, read when a feature names a face.
    kept: std::cell::OnceCell<Kept>,
    /// What the model blobs keep besides faces, asked for by a sweep along an edge and by an
    /// extrude from or to a vertex.
    alone: &'a dyn Fn() -> KeptAlone,
    lone: std::cell::OnceCell<KeptAlone>,
    all: Vec<Parameter>,
    /// Parameter objects of a layout that is not read.
    unread_parameters: usize,
    /// The component of each parameter item.
    item_components: HashMap<u64, u64>,
    /// The sketch of each sketch feature; none: not found.
    sketch_of: HashMap<u64, Option<u64>>,
    /// How many sketch features name a sketch.
    times: HashMap<u64, usize>,
    /// The component of each sketch a sketch feature of the timeline names, and that
    /// feature.
    homes: HashMap<u64, (u64, u64)>,
    /// Where each feature stands: in the feature list, and in the timeline, which holds
    /// those the list leaves out.
    order: [HashMap<u64, usize>; 2],
    curves: HashMap<u64, Vec<Curve>>,
    unread_curves: HashMap<u64, String>,
    degenerate: HashMap<u64, usize>,
    helpers: HashMap<u64, usize>,
    /// The texts of each sketch.
    texts: HashMap<u64, usize>,
    /// The ids (first, second) of the curves of each sketch that run in no plane parallel to
    /// its own.
    tilted: HashMap<u64, Vec<(u64, u64)>>,
    /// A curve that names no sketch: it may be any component's.
    orphan: Option<Refusal>,
}

/// The names in the expression `text`.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_'))
        .collect()
}

/// The history of each component of the design whose streams are `meta_stream` and `bulk`
/// that has an entry in the timeline, or why it is not written; the components in the
/// order of their first entry. An error: nothing of the design's history is read.
pub fn read(meta_stream: &[u8], bulk: &[u8]) -> Result<Vec<(u64, Result<History, Refusal>)>, Refusal> {
    read_with(meta_stream, bulk, &Vec::new)
}

/// As [`read`]; `faces` gives the tagged faces of the design's model blobs (`.smb`), asked
/// for once when a feature names a face.
pub fn read_with(meta_stream: &[u8], bulk: &[u8], faces: &dyn Fn() -> Vec<StoredFace>) -> Result<Vec<(u64, Result<History, Refusal>)>, Refusal> {
    read_past(meta_stream, bulk, faces, &Vec::new, &KeptAlone::default, None)
}

/// [`read_with`]; `blockers` is given, for each component, everything that stands in the
/// way of its history ([`blockers`]). What is read and refused is the same with or without.
fn read_past(meta_stream: &[u8], bulk: &[u8], faces: &dyn Fn() -> Vec<StoredFace>, body_faces: &dyn Fn() -> Vec<StoredFace>, alone: &dyn Fn() -> KeptAlone, mut blockers: Option<&mut Vec<(u64, Vec<Blocker>)>>) -> Result<Histories, Refusal> {
    let unread = |why: String| refusal("streams", "", why);
    let meta = structure::meta(meta_stream).map_err(unread)?;
    let design = Design::new(&meta, bulk).map_err(unread)?;
    let (parts, moved) = parts_of(&design)?;
    // the parameters, each with the component of its item; a user parameter has none
    let mut all: Vec<Parameter> = Vec::new();
    let mut unread_parameters = 0;
    for id in design.of(PARAMETER) {
        match parameter(&design, id) {
            Some(p) => all.push(p),
            None => unread_parameters += 1,
        }
    }
    let items: Vec<u64> = all.iter().filter_map(|p| p.item).collect();
    let item_components: HashMap<u64, u64> = items.iter().copied().zip(components_of(&design, &items)).filter_map(|(i, c)| Some((i, c?))).collect();
    // the sketch of each sketch feature, and the curves of those sketches
    let mut sketch_of: HashMap<u64, Option<u64>> = HashMap::new();
    let mut times: HashMap<u64, usize> = HashMap::new();
    let mut homes: HashMap<u64, (u64, u64)> = HashMap::new();
    for (component, f) in parts.iter().flat_map(|p| p.1.iter().map(|f| (p.0, *f))).filter(|x| design.group(x.1) == SKETCH_FEATURE) {
        let sketch = match design.refs_of(f, SKETCH)[..] {
            [sketch] => Some(sketch),
            _ => None,
        };
        sketch_of.insert(f, sketch);
        if let Some(sketch) = sketch {
            *times.entry(sketch).or_default() += 1;
            homes.insert(sketch, (component, f));
        }
    }
    // the sketches drawn inside a base feature: each stands in a list as its own feature ([`lent`]);
    // a derived one that brought a sketch and no body is in no feature list
    let mut bases: Vec<(u64, u64)> = parts.iter().flat_map(|p| p.1.iter().map(|f| (p.0, *f))).filter(|x| is_base(design.group(x.1))).collect();
    let listed: BTreeSet<u64> = bases.iter().map(|b| b.1).collect();
    bases.extend(design.of(DERIVED).into_iter().filter(|f| !listed.contains(f)).filter_map(|f| Some((design.owner(f)?, f))));
    for sketch in design.of(SKETCH) {
        if homes.contains_key(&sketch) || !design.refs_of(sketch, SKETCH_FEATURE).is_empty() || sketch_frame(&design, sketch).is_none() {
            continue;
        }
        if let Some(base) = drawn_inside(&design, &bases, sketch) {
            sketch_of.insert(sketch, Some(sketch));
            times.insert(sketch, 1);
            homes.insert(sketch, base);
        }
    }
    let timeline = design.of(TIMELINE).into_iter().flat_map(|t| structure::timeline_items(design.bytes(t), t, design.version).unwrap_or_default());
    let order = [feature_list(&design)?.into_iter().enumerate().map(|(k, f)| (f, k)).collect(), timeline.enumerate().map(|(k, f)| (f, k)).collect()];
    let mut shared = Shared {
        faces,
        stored: std::cell::OnceCell::new(),
        body_faces,
        bodies: std::cell::OnceCell::new(),
        kept: std::cell::OnceCell::new(),
        alone,
        lone: std::cell::OnceCell::new(),
        all,
        unread_parameters,
        item_components,
        sketch_of,
        times,
        homes,
        order,
        curves: HashMap::new(),
        unread_curves: HashMap::new(),
        degenerate: HashMap::new(),
        helpers: HashMap::new(),
        texts: HashMap::new(),
        tilted: HashMap::new(),
        orphan: None,
    };
    for group in [LINE, CIRCLE, SPLINE, ELLIPSE, CONIC, PLAIN_SPLINE] {
        for id in design.of(group) {
            let Some(sketch) = design.owner(id).filter(|s| design.group(*s) == SKETCH) else {
                shared.orphan.get_or_insert(refusal("sketch-curve", "curve without its sketch", format!("the sketch of the curve {id} is not found")));
                continue;
            };
            if !shared.times.contains_key(&sketch) {
                continue;
            }
            match curve(&design, id) {
                Ok(Some(c)) => shared.curves.entry(sketch).or_default().push(c),
                Ok(None) => *shared.degenerate.entry(sketch).or_default() += 1,
                Err(Unread::Tilted) => {
                    let ids = [&b"crv_primary_id"[..], b"crv_secondary_id"].map(|name| attribute(design.bytes(id), name).unwrap_or(0));
                    shared.tilted.entry(sketch).or_default().push((ids[0], ids[1]));
                }
                Err(Unread::Because(why)) => {
                    shared.unread_curves.entry(sketch).or_insert(why);
                }
            }
        }
    }
    for group in HELPER_LINES {
        for id in design.of(group) {
            match design.owner(id) {
                Some(sketch) if design.group(sketch) == SKETCH => *shared.helpers.entry(sketch).or_default() += 1,
                _ => {
                    shared.orphan.get_or_insert(refusal("sketch-curve", "curve without its sketch", format!("the sketch of the line {id} is not found")));
                }
            }
        }
    }
    for sketch in TEXTS.into_iter().flat_map(|group| design.of(group)).filter_map(|id| design.owner(id)) {
        *shared.texts.entry(sketch).or_default() += 1;
    }
    let mut out: Vec<(u64, Result<History, Refusal>)> = Vec::with_capacity(parts.len());
    let changes: std::cell::OnceCell<Result<Changes, Refusal>> = std::cell::OnceCell::new();
    let pastes: BTreeSet<u64> = design.of(PASTE_BODIES).into_iter().flat_map(|p| design.refs_of(p, BASE_FEATURE)).collect();
    let one = |part: &(u64, Vec<u64>, [usize; NEUTRAL.len()]), rest: Option<&BTreeSet<&str>>| {
        let (component, features, neutral) = part;
        let borrowed = |mut history: History, list: &[u64], (count, inside): (usize, usize)| {
            let copies = list.iter().filter(|f| pastes.contains(f)).flat_map(|f| design.refs_of(*f, BODY)).filter(|b| own_body(design.bytes(*b))).collect::<BTreeSet<u64>>().len();
            if copies > 0 {
                history.losses.push(Loss {
                    code: "pasted-bodies",
                    count: copies,
                    message: "a pasted body stands here as the solid that was pasted: it no longer follows the body it was copied from".into(),
                });
            }
            if inside > 0 {
                history.losses.push(Loss {
                    code: "sketches-of-base-features",
                    count: inside,
                    message: "a sketch drawn inside a base feature, or derived from another design, that an extrude or a revolve takes its profile from stands here as a sketch of its own: in Fusion it belongs to that feature".into(),
                });
            }
            if count > 0 {
                history.losses.push(Loss {
                    code: "sketches-of-other-components",
                    count,
                    message: "a sketch of another component that an extrude or a revolve of this one takes its profile from stands here as a copy: in Fusion it is the other component's".into(),
                });
            }
            history
        };
        let Some(&mover) = moved.get(component) else {
            let (list, count) = lent(&design, &shared.homes, &shared.order, *component, features);
            return component_history(&design, &shared, *component, &list, neutral, rest, None, None).map(|h| borrowed(h, &list, count));
        };
        let all = changes.get_or_init(|| self::changes(&design, &parts)).as_ref().map_err(Refusal::clone)?;
        let from = brought(&design, all, &shared.homes, mover, features)?;
        let (list, count) = lent(&design, &shared.homes, &shared.order, *component, &from.list);
        let mut history = component_history(&design, &shared, *component, &list, neutral, rest, Some(&from), None)?;
        if !from.theirs.is_empty() {
            history.losses.push(Loss {
                code: "features-of-parent",
                count: from.theirs.len(),
                message: "the features that made and changed a body before it was moved into this component stand here, their sketches with them: in Fusion they are features of the component the body was taken from".into(),
            });
        }
        Ok(borrowed(history, &list, count))
    };
    for part in &parts {
        out.push((part.0, one(part, None)));
        if let (Some(all), Some((_, Err(first)))) = (blockers.as_deref_mut(), out.last()) {
            let from = moved.get(&part.0).and_then(|mover| brought(&design, changes.get()?.as_ref().ok()?, &shared.homes, *mover, &part.1).ok());
            let list = match moved.contains_key(&part.0) {
                true => from.as_ref().map(|b| b.list.clone()),
                false => Some(part.1.clone()),
            };
            let list = list.map(|l| lent(&design, &shared.homes, &shared.order, part.0, &l).0);
            all.push((part.0, every(&design, &shared, part.0, list.as_deref(), &part.2, from.as_ref(), first)));
        }
    }
    // what belongs to no component goes with the first history: the user parameters that no
    // feature's parameter names, the parameters that are not read
    let users = shared.all.iter().filter(|p| p.item.is_none());
    let given: BTreeSet<&str> = out.iter().filter_map(|x| x.1.as_ref().ok()).flat_map(|h| h.users.iter().map(String::as_str)).collect();
    let rest: BTreeSet<&str> = users.map(|p| p.name.as_str()).filter(|n| !given.contains(n)).collect();
    if !rest.is_empty() || shared.unread_parameters > 0 {
        if let Some(first) = out.iter().position(|x| x.1.is_ok()) {
            let again = one(&parts[first], Some(&rest));
            if again.is_ok() {
                out[first].1 = again;
            }
        }
    }
    Ok(out)
}

/// Whether features of the class `group` are read: a sketch, an extrude, a box, a cylinder, a fillet, a chamfer,
/// a hole, a Combine, a Move, a Split, a Mirror, a rectangular or circular pattern, a thread, an
/// OffsetFaces, a Shell, a DeleteFace, a RemoveBody, a base feature, a Form, or the drill holes of a board of
/// a PCB layout.
fn is_read(group: &str) -> bool {
    [SKETCH_FEATURE, SKETCH, EXTRUDE, REVOLVE, SWEEP, BOX, CYLINDER, FILLET, CHAMFER, HOLE, COMBINE, BASE_FEATURE, DERIVED, MOVE, SPLIT, MIRROR, PATTERN, CIRCULAR, THREAD, OFFSET_FACES, REMOVE_BODY, SHELL, DELETE_FACE, DRAFT, FORM, PCB_EXTRUDE, PCB_HOLE].contains(&group)
}

/// Whether the class `group` is a base feature's: a plain one or a derived one.
fn is_base(group: &str) -> bool {
    group == BASE_FEATURE || group == DERIVED
}

/// Whether a feature of the class `group` stands in a history as import features of its
/// bodies: a base feature or a Form.
fn is_imported(group: &str) -> bool {
    is_base(group) || group == FORM
}

/// Whether `f` is the PCBExtrude of a copper or soldermask layer: one that names no extrude,
/// as a board's does (docs/fusion/FORMAT.md "PCBExtrude and PCBHole").
fn is_layer(design: &Design, f: u64) -> bool {
    match design.group(f) {
        PCB_COPPER => true,
        PCB_EXTRUDE => design.refs_of(f, EXTRUDE).is_empty(),
        _ => false,
    }
}

/// What of a Form is read (docs/fusion/FORMAT.md "Form").
#[derive(Debug, PartialEq)]
struct FormRecord {
    /// Its edit: the holder of the copies of its bodies.
    edit: u64,
    /// The T-spline bodies it holds.
    bodies: Vec<u64>,
    /// The body records of the bodies it made, as many.
    records: Vec<u64>,
}

fn form_record(design: &Design, f: u64) -> Option<FormRecord> {
    let d = design.bytes(f);
    let start = structure::header(d, f)?.1;
    let one = |c: &mut Cursor, group: &str| design.reference(c)?.id().filter(|o| design.group(*o) == group);
    // the head's flags are not decoded: 3, 7 or 11 bytes of 0 and 1
    let (edit, mut c) = [3, 7, 11].into_iter().find_map(|head| {
        let mut c = Cursor { d, p: start };
        c.take(head).filter(|flags| flags.iter().all(|b| *b <= 1))?;
        Some((one(&mut c, FORM_EDIT)?, c))
    })?;
    let mut bodies = Vec::new();
    for _ in 0..c.count(20)? {
        bodies.push(one(&mut c, TSPLINE_BODY)?);
        c.u64()?;
        design.reference(&mut c)?;
    }
    if c.u8()? != 0 {
        return None;
    }
    design.reference(&mut c)?;
    // later releases write four zero bytes in front of the list: it is where the text of 36
    // characters follows its end
    let records = [0, 4].into_iter().find_map(|zeros| {
        let mut c = Cursor { d, p: c.p };
        c.take(zeros).filter(|z| z.iter().all(|b| *b == 0))?;
        let records = (0..c.count(11)?).map(|_| one(&mut c, BODY_RECORD)).collect::<Option<Vec<u64>>>()?;
        (c.take(8)? == [0; 8] && c.u32()? == 36).then_some(records)
    })?;
    (records.len() == bodies.len()).then_some(FormRecord { edit, bodies, records })
}

/// The numbers of the copies the edit `edit` of the Form `f` keeps of its bodies
/// (docs/fusion/FORMAT.md "Form").
fn form_copies(design: &Design, edit: u64, f: u64) -> Option<Vec<u64>> {
    let d = design.bytes(edit);
    let mut c = Cursor { d, p: structure::header(d, edit)?.1 };
    if c.take(2)? != [0, 0] || design.reference(&mut c)?.id() != Some(f) {
        return None;
    }
    let number = |copy: u64| {
        let d = design.bytes(copy);
        let mut c = Cursor { d, p: structure::header(d, copy)?.1 };
        (design.group(copy) == FACE_COPY && c.take(2)? == [0, 0]).then(|| c.u64())?
    };
    (0..c.count(11)?).map(|_| number(design.reference(&mut c)?.id()?)).collect()
}

/// What of a derived base feature is read (docs/fusion/FORMAT.md "Derived base features").
#[derive(Debug, PartialEq)]
struct Derived {
    /// The body objects of its bodies: each body's own one and the timeline's.
    bodies: Vec<u64>,
    /// The feature that made it, when the record names one of this design.
    maker: Option<u64>,
}

impl Derived {
    /// What the bodies are copies of, by the maker's kind.
    fn source(&self, design: &Design) -> &'static str {
        match self.maker.map(|m| design.group(m)) {
            Some(MIRROR_COMPONENT) => "mirrored copies of another component's bodies",
            Some(EXTERNAL_DERIVED | DERIVED_CONTEXT) => "copies of bodies of another design",
            Some(_) => "copies made by a feature that is not read",
            None => "copies whose source the file does not name",
        }
    }
}

/// The record of the derived base feature `id`: header; a byte, 1 with bodies (u32 count,
/// then for each body object a reference and u32 0) or 0 with none; u32 1, `00`; the
/// reference to its maker, or none.
fn derived_record(design: &Design, id: u64) -> Option<Derived> {
    let mut c = Cursor { d: design.bytes(id), p: 19 };
    let mut bodies = Vec::new();
    match c.u8()? {
        0 => {}
        1 => {
            for _ in 0..c.count(13)? {
                bodies.push(design.reference(&mut c)?.id()?);
                if c.u32()? != 0 {
                    return None;
                }
            }
        }
        _ => return None,
    }
    if c.u32()? != 1 || c.u8()? != 0 {
        return None;
    }
    let maker = match design.reference(&mut c)? {
        Ref::Here(maker) => Some(maker),
        _ => None,
    };
    Some(Derived { bodies, maker })
}

/// Reading a component on past its refusals ([`blockers`]): what is stepped over, and where
/// the reading stands when it is refused again.
#[derive(Default)]
struct Past {
    /// The features already refused. Those of a kind that is not read are stepped over too.
    skip: BTreeSet<u64>,
    /// How many of the checks of the sketches' curves are stepped over, in their order.
    sketches: usize,
    /// The check of the sketches' curves asked last.
    check: std::cell::Cell<usize>,
    /// The feature being read; none: the reading is not at the features yet.
    at: std::cell::Cell<Option<u64>>,
}

/// One of the things that stand in the way of a component's history ([`blockers`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Blocker {
    /// What a refusal would say of it: its code and what of that kind.
    pub code: &'static str,
    pub what: String,
    /// The features of the component it is said of (0: of the component, its sketches' curves
    /// or its design).
    pub features: usize,
    /// It may only follow from another blocker of the component: a profile of a sketch
    /// whose curves are not read, a body made by a feature that is itself not read.
    pub follows: bool,
    /// What the first refusal of this kind says.
    pub message: String,
}

/// Everything that stands in the way of the history of the component `component`, whose
/// refusal is `first`: each kind that is not read alone (`feature-kind` with one kind),
/// each check of its sketches' curves, and the first reason of each of its features, found
/// by reading the component again with the features refused so far stepped over. A feature
/// has only its first reason here, and what depends on a feature stepped over (the bodies a
/// Combine used up) is read without it. `list`: its features; none: they are not had.
fn every(design: &Design, shared: &Shared, component: u64, list: Option<&[u64]>, neutral: &[usize; NEUTRAL.len()], brought: Option<&Brought>, first: &Refusal) -> Vec<Blocker> {
    let one = |r: &Refusal, follows: bool| Blocker { code: r.code, what: r.what.clone(), features: 0, follows, message: r.message.clone() };
    let Some(list) = list.filter(|_| !nothing_to_rebuild(first.code) && !["no-features", NO_HISTORY].contains(&first.code)) else {
        return vec![one(first, false)];
    };
    let kind_of = |f: u64| KINDS.iter().find(|k| k.0 == design.group(f)).map_or(design.group(f), |k| k.1);
    // as a refusal names the kind of the feature that made a body
    let maker_of = |f: u64| KINDS.iter().find(|k| k.0 == design.group(f)).map_or("a feature that is not read", |k| k.1);
    let mut out: Vec<Blocker> = Vec::new();
    let mut add = |b: Blocker, feature: bool| match out.iter_mut().find(|o| o.code == b.code && o.what == b.what) {
        Some(o) => {
            o.features += usize::from(feature);
            o.follows &= b.follows;
        }
        None => out.push(Blocker { features: usize::from(feature), ..b }),
    };
    for &f in list.iter().filter(|f| !is_read(design.group(**f)) && !failed(design, **f)) {
        let kind = if kind_of(f).is_empty() { "an object of no class" } else { kind_of(f) };
        add(Blocker { code: "feature-kind", what: kind.to_string(), features: 0, follows: false, message: String::new() }, true);
    }
    let mut past = Past::default();
    let mut sketches = false;
    loop {
        past.at.set(None);
        let Err(r) = component_history(design, shared, component, list, neutral, None, brought, Some(&past)) else { break };
        match past.at.get() {
            // a check of the sketches' curves
            None if r.code != "no-extrude" => {
                past.sketches = past.check.get() + 1;
                sketches = true;
                add(one(&r, false), false);
            }
            Some(f) if r.code != "no-extrude" && !past.skip.contains(&f) => {
                // a body of a feature that was not read on its part, or a profile of
                // curves that were not
                let maker = r.what.strip_prefix("body made by ");
                let unread = maker.is_some_and(|kind| list.iter().any(|&o| maker_of(o) == kind && (past.skip.contains(&o) || !is_read(design.group(o)))));
                let profile = sketches && ["profile-curve", "profile-pieces", "profile-open", "profile-regions"].contains(&r.code);
                add(one(&r, unread || profile), true);
                past.skip.insert(f);
            }
            _ => {
                add(one(&r, false), false);
                break;
            }
        }
    }
    out
}

/// The refusal of the features `list` of a component when each brings its bodies in whole
/// (a base feature, a Form) or takes a base feature's body away, so that no feature of it
/// would be rebuilt: [`BASE_ONLY`], or [`FORMS_ONLY`] when a Form is among them; and
/// [`LAYERS_ONLY`] when they are a copper or soldermask layer's, with its PCBHoles
/// (docs/fusion/MAPPING.md "History").
fn nothing_rebuilt(design: &Design, list: &[u64]) -> Option<Refusal> {
    let layer = |f: &u64| is_layer(design, *f);
    if list.iter().any(layer) && list.iter().all(|f| layer(f) || design.group(*f) == PCB_HOLE) {
        return Some(refusal(LAYERS_ONLY, "", "the timeline holds a copper or soldermask layer of a PCB layout only: the file stores the layer's solids and no outline, so the bodies are the stored solids and the layer cannot be edited".into()));
    }
    if !list.iter().all(|&f| is_imported(design.group(f)) || removes_base_body(design, list, f)) {
        return None;
    }
    // of derived ones: what their bodies are copies of
    let mut from: Vec<&str> = Vec::new();
    for &f in list.iter().filter(|f| design.group(**f) == DERIVED) {
        let source = derived_record(design, f).map_or("copies whose record is not read", |d| d.source(design));
        if !from.contains(&source) {
            from.push(source);
        }
    }
    let derived = if from.is_empty() { String::new() } else { format!("derived: {}", from.join(", ")) };
    let form = "SolidCraft has no feature for a Form (a T-spline), so the bodies are the stored solids and a Form's shape cannot be edited";
    let (forms, bases) = (list.iter().any(|f| design.group(*f) == FORM), list.iter().any(|f| is_base(design.group(*f))));
    Some(match (forms, bases, from.is_empty()) {
        (true, false, _) => refusal(FORMS_ONLY, "", format!("the timeline holds Forms only: {form}")),
        (true, true, _) => refusal(FORMS_ONLY, &derived, format!("the timeline holds Forms and base features only: {form}")),
        (false, _, true) => refusal(BASE_ONLY, "", "the timeline holds base features only: Fusion keeps their bodies without history, and the stored solids are those bodies".into()),
        (false, _, false) => refusal(BASE_ONLY, &derived, "the timeline holds derived base features only: Fusion keeps their bodies as copies without history, and the stored solids are those bodies".into()),
    })
}

/// The history of the component `component`, whose features in the timeline's order are
/// `list` (the entries of [`NEUTRAL`] taken out: `neutral` counts them), or why it is not
/// written. `rest`: the user parameters it holds although none of its parameters names
/// them, and it says what of the design's parameters is not read. `brought`: the features of other components among them.
#[allow(clippy::too_many_arguments)]
fn component_history(design: &Design, shared: &Shared, component: u64, list: &[u64], neutral: &[usize; NEUTRAL.len()], rest: Option<&BTreeSet<&str>>, brought: Option<&Brought>, past: Option<&Past>) -> Result<History, Refusal> {
    let carried_here = carried_sketches(design, list);
    if list.is_empty() {
        return Err(refusal("no-features", "of the component", "the timeline holds no feature of the component that makes or changes a body".into()));
    }
    if let Some(r) = nothing_rebuilt(design, list) {
        return Err(r);
    }
    // every feature of a kind that is read
    let mut others: Vec<String> = Vec::new();
    let mut errors: BTreeSet<u64> = list.iter().copied().filter(|f| failed(design, *f)).collect();
    for &f in list.iter().filter(|f| !errors.contains(f)) {
        let group = design.group(f);
        if !is_read(group) {
            let kind = KINDS.iter().find(|k| k.0 == group).map_or(group, |k| k.1);
            let kind = if kind.is_empty() { "an object of no class" } else { kind };
            if !others.iter().any(|o| o == kind) {
                others.push(kind.to_string());
            }
        }
    }
    if !others.is_empty() && past.is_none() {
        others.sort();
        let what = others.join(", ");
        return Err(refusal("feature-kind", &what, format!("the timeline holds features that are not read yet: {what}")));
    }
    let all = &shared.all;
    let by_item: HashMap<u64, &Parameter> = all.iter().filter_map(|p| Some((p.item?, p))).collect();
    // its sketches and their curves
    let mut used: BTreeSet<u64> = BTreeSet::new();
    // asked in this order; reading on past a refusal steps over those already given
    let asked = |check: usize| past.is_none_or(|p| {
        p.check.set(check);
        check >= p.sketches
    });
    let carried_here = match carried_here {
        Err(why) if past.is_none() => return Err(why),
        read => read.unwrap_or_default(),
    };
    for &f in list.iter().filter(|f| [SKETCH_FEATURE, SKETCH].contains(&design.group(**f))) {
        match shared.sketch_of.get(&f).copied().flatten() {
            Some(sketch) if shared.times.get(&sketch) == Some(&1) || !asked(0) => used.insert(sketch),
            Some(_) => return Err(refusal("sketch-not-found", "", "two sketch features name one sketch".into())),
            None if !asked(0) => false,
            None => return Err(refusal("sketch-not-found", "", format!("the sketch of the sketch feature {f} is not found"))),
        };
    }
    if let Some(r) = shared.orphan.as_ref().filter(|_| asked(1)) {
        return Err(r.clone());
    }
    if let Some(why) = used.iter().find_map(|s| shared.unread_curves.get(s)).filter(|_| asked(2)) {
        let what = match why.contains("SolidCraft") {
            true => "spline SolidCraft's sketch does not take",
            false => "curve not read",
        };
        return Err(refusal("sketch-curve", what, why.clone()));
    }
    let degenerate: usize = used.iter().filter_map(|s| shared.degenerate.get(s)).sum();
    let helpers: usize = used.iter().filter_map(|s| shared.helpers.get(s)).sum();
    let texts: usize = used.iter().filter_map(|s| shared.texts.get(s)).sum();
    let tilted: usize = used.iter().filter_map(|s| shared.tilted.get(s)).map(Vec::len).sum();
    let curves = || used.iter().filter_map(|s| shared.curves.get(s)).flatten();
    let elliptic = curves().filter(|c| c.elliptic).count();
    let conics = curves().filter(|c| design.group(c.object) == CONIC).count();
    let raised = curves().filter(|c| c.height != 0.0).count();
    // feature by feature
    let mut out = History::default();
    let mut sketches: HashMap<u64, Sketch> = HashMap::new();
    let mut wanted: Vec<&Parameter> = Vec::new();
    let mut distances: Vec<(usize, &Parameter)> = Vec::new();
    let mut side_values: Vec<(usize, &'static str, &Parameter)> = Vec::new();
    let mut offsets: Vec<(usize, &Parameter)> = Vec::new();
    // (the OffsetFaces, its distance)
    let mut face_moves: Vec<(usize, &Parameter)> = Vec::new();
    // (the Shell, its thickness)
    let mut walls: Vec<(usize, &Parameter)> = Vec::new();
    // (the draft, its angle, whether it counts against the plane's normal)
    let mut tilts: Vec<(usize, &Parameter, bool)> = Vec::new();
    // (the revolve, its angle, its angle to the other side)
    let mut angles: Vec<(usize, &Parameter, Option<&Parameter>)> = Vec::new();
    // the boxes and cylinders, and the offsets of boxes that are a plain zero
    let mut primitives: Vec<Standing> = Vec::new();
    let mut zero_offsets = 0;
    // the extrudes that start from a face and those that go to one
    let (mut from_faces, mut to_faces) = (0, 0);
    // the extrudes whose profile is of several sketches
    let mut of_several = 0;
    let mut beside_sketches = 0;
    let (mut chains, mut by_faces, mut either_face, mut assumed) = (0, 0, 0, 0);
    let (mut rounds, mut rules) = (0, 0);
    // (the chamfer, SolidCraft's key of its second size, its parameter)
    let mut second_sizes: Vec<(usize, &'static str, &Parameter)> = Vec::new();
    // chamfers with their two sizes in each other's place
    let mut swapped: Vec<usize> = Vec::new();
    // (the feature, SolidCraft's key of a hole's size, its parameter)
    let mut hole_sizes: Vec<(usize, &'static str, &Parameter)> = Vec::new();
    // the cosmetic threads written, and those left out
    let (mut threads, mut threads_left) = (0, 0);
    let mut thread_left: Option<String> = None;
    let mut tapped_holes = 0;
    let mut holes_past = 0;
    let mut grooves = 0;
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut unique = |name: String| -> String {
        let mut own = name.clone();
        let mut k = 2;
        while !names.insert(own.clone()) {
            own = format!("{name} ({k})");
            k += 1;
        }
        own
    };
    // the body records each feature made, when a feature that names bodies has to find them
    let mut records: HashMap<u64, Vec<u64>> = HashMap::new();
    if brought.is_some_and(|b| !b.beside.is_empty())
        || list.iter().any(|f| matches!(design.group(*f), COMBINE | MOVE | SPLIT | MIRROR | PATTERN | CIRCULAR | REMOVE_BODY | SHELL | DELETE_FACE | DRAFT | THREAD | FILLET | CHAMFER))
        || list.iter().filter(|f| matches!(sweep(design, **f), Some((4, _)))).count() > 1
    {
        for r in design.of(BODY_RECORD) {
            if let Some((_, maker, _)) = body_record(design, r) {
                records.entry(maker).or_default().push(r);
            }
        }
    }
    // the extrudes that made a new body: where they stand in the history
    let mut makers: HashMap<u64, usize> = HashMap::new();
    // the bodies a Combine used up or a RemoveBody removed
    let mut gone: BTreeSet<u64> = BTreeSet::new();
    // the second piece of each body a Combine cut in two, by the name SolidCraft gives it
    let mut pieces: HashMap<u64, String> = HashMap::new();
    // the joins that took bodies in whole
    let mut taken: Vec<Taken> = Vec::new();
    // the extrudes whose several bodies are told apart: their records stand in the order
    // SolidCraft gives the names
    let mut told: BTreeSet<u64> = BTreeSet::new();
    // the base features that hold no body
    let mut empty_bases = 0;
    // the Forms whose bodies are import features, and those that hold no body
    let (mut forms, mut empty_forms) = (0, 0);
    let mut derived = 0;
    let mut tools_brought = 0;
    // the bodies Mirrors and Splits made: each has its name from its Mirror or Split
    let mut mirrored: BTreeSet<u64> = BTreeSet::new();
    let mut splits = 0;
    // the Splits whose kept side or whose pieces' order is not proved, and the places of those
    // SolidCraft leaves the other piece the name of
    let mut split_sides = 0;
    let mut exchanges: Vec<usize> = Vec::new();
    // the pieces Splits cut off base features' bodies, and off such pieces
    let mut base_pieces: BTreeSet<u64> = BTreeSet::new();
    // the Mirrors about a plane that is no origin plane
    let mut mirrors_fixed = 0;
    let mut faces_repeated = 0;
    // the patterns of one instance, left out
    let mut of_one: Vec<String> = Vec::new();
    // the bodies patterns made: each has its name from its pattern, and which copy is
    // which is not read
    let mut patterned: BTreeSet<u64> = BTreeSet::new();
    let mut patterns = 0;
    // (the feature, whether its second direction, the count, the distance, whether the
    // distance is written without its sign)
    let mut pattern_values: Vec<(usize, bool, &Parameter, &Parameter, bool)> = Vec::new();
    let mut circulars = 0;
    // the drill holes of a board
    let mut holes_in_openings = 0;
    // the profiles of the extrudes that add material, each with its sketch's place: what a
    // PCBHole can find
    let mut outlines_made: Vec<(usize, Vec<Loop>)> = Vec::new();
    let pcb_holes = list.iter().any(|f| design.group(*f) == PCB_HOLE);
    let (mut drills, mut plated) = (0, 0);
    // the drill holes of each board: where the board's extrude stands, its holes, the height of
    // its sketch and whether it rises from there
    let mut drilled: HashMap<u64, (usize, Vec<Bar>, f64, bool)> = HashMap::new();
    // (the feature, its count, its angle)
    let mut circular_values: Vec<(usize, &Parameter, &Parameter)> = Vec::new();
    // where each feature of the file starts in the history
    let mut starts: Vec<(u64, usize)> = Vec::new();
    // the Moves that parameters place, and those parameters
    let (mut moves_by_parameters, mut move_parameters) = (0, 0);
    let mut sweep_parameters = 0;
    let mut sweep_edges = 0;
    // the bodies the features of other components leave beside the one they were brought for
    let beside = brought.map(|b| (b.theirs.len(), &b.beside[..])).filter(|b| !b.1.is_empty());
    macro_rules! remove_beside {
        ($place:expr) => {
            for record in beside.iter().filter(|b| b.0 == $place).flat_map(|b| b.1) {
                let known = Known { before: &list[..$place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                let no = |(what, _): (String, String)| refusal(MOVED, &format!("ComponentFromBodies: another body beside it: {what}"), "the features that made the body before it was moved into this component leave another body beside it, which has no name here to remove it by".into());
                let bodies = match pieces.get(record) {
                    Some(piece) => vec![piece.clone()],
                    None => known.named(design, &[*record], &mut out.features).map_err(no)?,
                };
                gone.insert(*record);
                out.features.extend(bodies.into_iter().map(|body| Feature::Remove { name: unique("Remove".into()), body }));
            }
        };
    }
    for (place, &f) in list.iter().enumerate() {
        if let Some(p) = past {
            if p.skip.contains(&f) || !is_read(design.group(f)) {
                continue;
            }
            p.at.set(Some(f));
        }
        remove_beside!(place);
        starts.push((f, out.features.len()));
        if errors.contains(&f) {
            continue;
        }
        // the component the feature is of, and the bodies it counts for here
        let (home, only) = match brought.and_then(|b| Some((*b.theirs.get(&f)?, &b.records))) {
            Some((home, records)) => (home, Some(records)),
            None => (component, None),
        };
        let d = design.bytes(f);
        if is_base(design.group(f)) {
            // its own bodies, as it made them: the model blob keeps each. A derived base
            // feature names the bodies it copies too: its own are those of its list
            let held = match design.group(f) == DERIVED {
                true => match derived_record(design, f) {
                    Some(record) => {
                        derived += 1;
                        record.bodies
                    }
                    None => return Err(refusal("derived-base-feature", "record not read", format!("the derived base feature {} (object {f}) has a record that is not read", named(d, "DerivedBaseFeature", place)))),
                },
                false => design.refs_of(f, BODY),
            };
            let mut own: Vec<u64> = held.into_iter().filter(|b| own_body(design.bytes(*b))).collect();
            if let Some(records) = only {
                // brought along for the bodies of the chain only
                let objects: Vec<u64> = records.iter().filter_map(|r| body_record(design, *r)).filter(|b| b.1 == f).map(|b| b.0).collect();
                own.retain(|b| objects.iter().any(|o| stands_for(design, *b, *o)));
                if own.len() != objects.len() {
                    return Err(refusal(MOVED, "ComponentFromBodies: imported body not found", format!("the body the base feature (object {f}) of another component holds is not found")));
                }
            }
            let name = named(d, if design.group(f) == DERIVED { "DerivedBaseFeature" } else { "BaseFeature" }, place);
            if own.is_empty() {
                if design.of(BODY_RECORD).into_iter().any(|r| body_record(design, r).is_some_and(|b| b.1 == f)) {
                    let what = format!("the base feature {name} (object {f}) made bodies and its own bodies are not found");
                    return Err(refusal("base-feature-body", "own bodies not found", what));
                }
                empty_bases += 1;
            }
            for body in own {
                out.features.push(Feature::Base { name: unique(name.clone()), body, kept: None, step: String::new(), named: None });
            }
            continue;
        }
        if design.group(f) == FORM {
            let name = named(d, "Form", place);
            let no = |what: &str, why: &str| refusal("form", what, format!("the Form {name} (object {f}) {why}"));
            let Some(form) = form_record(design, f) else {
                return Err(no("record not read", "has a record that is not read"));
            };
            let Some(numbers) = form_copies(design, form.edit, f).filter(|n| n.len() == form.bodies.len()) else {
                return Err(no("record not read", "has an edit whose record is not read"));
            };
            let ([record], [number]) = (&form.records[..], &numbers[..]) else {
                if form.records.is_empty() {
                    if design.of(BODY_RECORD).into_iter().any(|r| body_record(design, r).is_some_and(|b| b.1 == f)) {
                        return Err(no("body not found", "made bodies and names none"));
                    }
                    empty_forms += 1;
                    continue;
                }
                return Err(no("several bodies", "made several bodies: which of the bodies the file keeps is which is not read"));
            };
            let Some((body, _, _)) = body_record(design, *record).filter(|b| b.1 == f) else {
                return Err(no("body not found", "made a body whose record is not read"));
            };
            let Some(kept) = shared.kept.get_or_init(|| kept_records(design)).get(&(home, *number)) else {
                return Err(no("body not kept", "made a body the component's model blob keeps no record of"));
            };
            out.features.push(Feature::Base { name: unique(name.clone()), body, kept: Some(kept.clone()), step: String::new(), named: None });
            forms += 1;
            continue;
        }
        if design.group(f) == COMBINE {
            let me = |what: &str| format!("the Combine {} (object {f}) {what}", named(d, "Combine", place));
            let Some(c) = combine_record(design, f).filter(|_| design.class_version(f) == 1) else {
                return Err(refusal("combine-kind", "header not read", me("has a header that is not read")));
            };
            let operation = match c.operation {
                0 => "join",
                1 => "cut",
                _ => return Err(refusal("combine-kind", "intersect", me("has the operation 2, whose meaning is not proved"))),
            };
            if c.component {
                return Err(refusal("combine-component", "new component", me("puts its result into a new component")));
            }
            let body = |record: u64| format!("Body {record}");
            let mut used = Vec::with_capacity(c.tools.len() + 1);
            // the tools that stand as their copies: their names here
            let mut foreign: Vec<String> = Vec::new();
            // without its target Fusion left the Combine undone
            if held_body(design, c.target).is_none() && listed(design, c.target).is_some_and(|s| s.iter().any(|s| lost(design, *s))) {
                errors.insert(f);
                continue;
            }
            for holder in std::iter::once(c.target).chain(c.tools.iter().copied()) {
                let known = held_body(design, holder).and_then(|record| Some((record, body_record(design, record)?)));
                let here = |maker: u64, record: u64| list[..place].contains(&maker) && !gone.contains(&record);
                let Some((record, (object, maker, _))) = known.filter(|(record, b)| holder == c.target || here(b.1, *record)) else {
                    if holder == c.target {
                        return Err(refusal("combine-body", "body not found", me("changes a body that is not found")));
                    }
                    // what this component did not make, or no longer has: the copy its blob keeps
                    let Some(kept) = kept_tool(design, shared.kept.get_or_init(|| kept_records(design)), home, holder) else {
                        return Err(refusal("combine-body", "body not found", me("names a body that is not found, and no copy of it")));
                    };
                    let Some((axis, angle, translate)) = transform(design, holder).as_ref().and_then(motion) else {
                        return Err(refusal("combine-component", "tool not placed by a rigid motion", me("names a body of another component whose place here is not read")));
                    };
                    let named = format!("Tool {holder}");
                    let name = unique(format!("{} (tool)", self::named(d, "Combine", place)));
                    out.features.push(Feature::Tool { name: name.clone(), holder, kept, step: String::new(), named: named.clone() });
                    if angle != 0.0 || translate != [0.0; 3] {
                        out.features.push(Feature::Move { name: unique(format!("{name} place")), bodies: vec![named.clone()], axis, angle, translate });
                    }
                    foreign.push(named);
                    tools_brought += 1;
                    continue;
                };
                if !list[..place].contains(&maker) {
                    let other = matches!(components_of(design, &[f, maker])[..], [Some(here), Some(there)] if here != there);
                    return Err(match other {
                        true => refusal("combine-component", "target of another component", me("changes a body of another component")),
                        false => refusal("combine-component", "body made by no earlier feature", me("names a body no earlier feature of its component made")),
                    });
                }
                if used.iter().any(|u: &(u64, u64)| u.0 == record) || gone.contains(&record) {
                    return Err(refusal("combine-body", "body used twice", me("names a body twice, or one an earlier Combine used up or a RemoveBody removed")));
                }
                if is_imported(design.group(maker)) {
                    if !name_imported(&mut out.features, design, object, format!("Body {record}")) {
                        return Err(refusal("combine-body", "body of a base feature not found", me("names a body of a base feature that is not one of its own bodies")));
                    }
                } else if !makers.contains_key(&maker) && !mirrored.contains(&record) && !patterned.contains(&record) {
                    let kind = KINDS.iter().find(|k| k.0 == design.group(maker)).map_or("a feature that is not read", |k| k.1);
                    return Err(refusal("combine-body", &format!("body made by {kind}"), me(&format!("names a body made by {kind}, which gives its bodies no name here"))));
                }
                used.push((record, maker));
            }
            if c.foreign && foreign.is_empty() {
                return Err(refusal("combine-component", "bodies of another component", me("names bodies of another component that are not found")));
            }
            for &(record, maker) in used.iter().filter(|u| !mirrored.contains(&u.0) && !is_imported(design.group(u.1))) {
                let made = records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                // of several bodies not told apart: right only when a join takes them all
                let lumps = if makers.contains_key(&maker) { apart(made, &taken) } else { made.to_vec() };
                let all = lumps.len() > 1 && lumps.iter().all(|r| used.iter().any(|u| u.0 == *r));
                if !told.contains(&maker) && made.len() > 1 && lumps[..] != [record] && !(operation == "join" && !c.keep && all) {
                    let what = if patterned.contains(&record) { "one of a pattern's several bodies" } else { "one of an extrude's several bodies" };
                    return Err(refusal("combine-body", what, me(&format!("names {what}, which are not told apart"))));
                }
                if let Some(&at) = makers.get(&maker) {
                    name_made(&mut out.features, at, made, &taken);
                }
            }
            if !c.keep {
                gone.extend(used[1..].iter().map(|u| u.0));
            }
            // the target cut in two: one piece stays the target, the other is the Combine's
            if let (Some([piece]), "cut") = (records.get(&f).map(Vec::as_slice), operation) {
                pieces.insert(*piece, format!("{} (1)", body(used[0].0)));
            }
            // kept are the component's own tools: a copy goes
            let keep = c.keep && used.len() > 1;
            out.features.push(Feature::Combine {
                name: unique(named(d, "Combine", place)),
                operation,
                target: body(used[0].0),
                tools: used[1..].iter().map(|u| body(u.0)).chain(foreign.iter().cloned()).collect(),
                keep,
            });
            if keep {
                out.features.extend(foreign.into_iter().map(|body| Feature::Remove { name: unique("Remove".into()), body }));
            }
            continue;
        }
        if design.group(f) == MOVE {
            let me = |what: &str| format!("the Move {} (object {f}) {what}", named(d, "Move", place));
            let Some(m) = move_record(design, f).filter(|_| design.class_version(f) == 0) else {
                return Err(refusal("move-kind", "record not read", me("has a record that is not read")));
            };
            let Some((axis, angle, translate)) = m.matrix.as_ref().and_then(motion) else {
                let what = if m.matrix.is_some() { "not a rigid motion" } else { "no motion stored" };
                return Err(refusal("move-kind", what, me(&format!("has {what}"))));
            };
            let ours = |held: Vec<u64>| held.into_iter().filter(|r| only.is_none_or(|o| o.contains(r))).collect::<Vec<u64>>();
            let Some(held) = held_bodies(design, m.holder).map(ours).filter(|h| !h.is_empty()) else {
                return Err(refusal("move-kind", "of other than whole bodies", me("names something that is not a whole body (sketch objects, faces, or a body that is not found)")));
            };
            let body = |record: u64| format!("Body {record}");
            let mut bodies = Vec::with_capacity(held.len());
            for &record in &held {
                let Some((object, maker, _)) = body_record(design, record) else {
                    return Err(refusal("move-body", "body not found", me("names a body whose record is not read")));
                };
                if gone.contains(&record) {
                    return Err(refusal("move-body", "body used up", me("names a body an earlier Combine used up or a RemoveBody removed")));
                }
                if !list[..place].contains(&maker) {
                    return Err(refusal("move-body", "bodies of another component", me("names a body no earlier feature of its component made")));
                }
                if is_imported(design.group(maker)) {
                    if !name_imported(&mut out.features, design, object, body(record)) {
                        return Err(refusal("move-body", "body of a base feature not found", me("names a body of a base feature that is not one of its own bodies")));
                    }
                } else if let Some(&at) = makers.get(&maker) {
                    let made = records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                    // of several bodies not told apart: right only when the Move takes them all
                    if !told.contains(&maker) && one_of_several(made, &taken, record, &held) {
                        return Err(refusal("move-body", "one of an extrude's several bodies", me("names one of the several bodies an extrude made, which are not told apart")));
                    }
                    name_made(&mut out.features, at, made, &taken);
                } else if patterned.contains(&record) {
                    let made = records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                    if made.len() > 1 && !made.iter().all(|r| held.contains(r)) {
                        return Err(refusal("move-body", "one of a pattern's several bodies", me("names one of the several bodies a pattern made, which are not told apart")));
                    }
                } else if !mirrored.contains(&record) {
                    let kind = KINDS.iter().find(|k| k.0 == design.group(maker)).map_or("a feature that is not read", |k| k.1);
                    return Err(refusal("move-body", &format!("body made by {kind}"), me(&format!("names a body made by {kind}, which gives its bodies no name here"))));
                }
                bodies.push(body(record));
            }
            moves_by_parameters += usize::from(m.parameters > 0);
            move_parameters += m.parameters;
            out.features.push(Feature::Move { name: unique(named(d, "Move", place)), bodies, axis, angle, translate });
            continue;
        }
        if design.group(f) == SPLIT {
            let me = |what: &str| format!("the Split {} (object {f}) {what}", named(d, "Split", place));
            if design.class_version(f) != 0 {
                return Err(refusal("split", "record not read", me("has a record that is not read")));
            }
            let faces = || shared.stored.get_or_init(|| (shared.faces)()).as_slice();
            let parts = split_parts(design, f, faces).map_err(|(what, why)| refusal("split", what, me(why)))?;
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.named(design, &parts.bodies, &mut out.features).map_err(|(what, why)| refusal("split", &what, me(&why)))?;
            let mut exchanged = false;
            let cut = match parts.by {
                SplitBy::Planes(planes, assumed) => {
                    splits += 1;
                    split_sides += usize::from(assumed);
                    Cut::Planes(planes)
                }
                SplitBy::Curves(object, numbers) => {
                    let Some(sketch) = sketches.get(&object) else {
                        let (what, why) = sketch_missing(design, shared, component, object);
                        return Err(refusal("split", what, me(&format!("cuts by curves of the sketch {object}, which {why}"))));
                    };
                    let unread = || refusal("split", "sketch curve not read", me("cuts by a sketch curve that is not found in one plane of its sketch"));
                    let sketch = std::iter::once(sketch).chain(&sketch.others).find(|s| numbers.iter().all(|n| s.holds(*n))).ok_or_else(unread)?;
                    let ids = curve_ids(&out.features[sketch.place]);
                    let mut at: Vec<usize> = Vec::with_capacity(numbers.len());
                    for number in &numbers {
                        let named: Vec<usize> = (0..sketch.curves.len()).filter(|k| sketch.curves[*k].primary == Some(*number)).collect();
                        match named[..] {
                            [k] if ids.len() == sketch.curves.len() => at.push(k),
                            _ => return Err(unread()),
                        }
                    }
                    let run: Vec<&Curve> = at.iter().map(|k| &sketch.curves[*k]).collect();
                    let (first, other) = split_side(&run).ok_or_else(|| refusal("split", "sketch curves not joined", me("cuts by sketch curves that do not join end to end, which SolidCraft's split does not take")))?;
                    // proved for a closed run alone, with one piece outside it
                    split_sides += usize::from(!open_ends(&run).is_empty() || parts.made.len() > parts.bodies.len());
                    at.swap(0, first);
                    exchanged = other;
                    Cut::Curves { sketch: sketch.place, curves: at.iter().map(|k| ids[*k].clone()).collect() }
                }
            };
            for piece in &parts.made {
                let base = |record: &u64| base_pieces.contains(record) || body_record(design, *record).is_some_and(|b| is_base(design.group(b.1)));
                if parts.bodies.iter().any(base) {
                    base_pieces.insert(*piece);
                }
                mirrored.insert(*piece);
            }
            // of several bodies each is cut by a feature of its own, into it and one piece
            let one_body = bodies.len() == 1;
            for (k, body) in bodies.into_iter().enumerate() {
                let made = if one_body { &parts.made[..] } else { &parts.made[k..=k] };
                if exchanged {
                    exchanges.push(out.features.len());
                }
                out.features.push(Feature::Split { name: unique(named(d, "Split", place)), body, pieces: made.iter().map(|p| format!("Body {p}")).collect(), cut: cut.clone() });
            }
            continue;
        }
        if design.group(f) == REMOVE_BODY {
            let me = |what: &str| format!("the RemoveBody {} (object {f}) {what}", named(d, "RemoveBody", place));
            let Some(record) = removed_body(design, f).filter(|_| design.class_version(f) == 0) else {
                return Err(refusal("remove-body", "body not found", me("names a body that is not found")));
            };
            if !body_record(design, record).is_some_and(|b| b.2) {
                return Err(refusal("remove-body", "body still there", me("names a body the file says is still there")));
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = match pieces.get(&record) {
                Some(piece) if !gone.contains(&record) => vec![piece.clone()],
                _ => known.named(design, &[record], &mut out.features).map_err(|(what, why)| refusal("remove-body", &what, me(&why)))?,
            };
            gone.insert(record);
            out.features.extend(bodies.into_iter().map(|body| Feature::Remove { name: unique(named(d, "RemoveBody", place)), body }));
            continue;
        }
        if design.group(f) == MIRROR {
            let me = |what: &str| format!("the Mirror {} (object {f}) {what}", named(d, "Mirror", place));
            let Some(m) = mirror_record(design, f).filter(|_| design.class_version(f) == 0) else {
                return Err(refusal("mirror-kind", "record not read", me("has a record that is not read")));
            };
            let classes: BTreeSet<&str> = listed(design, m.objects).unwrap_or_default().iter().map(|s| design.group(*s)).collect();
            let of_faces = m.kind == 0 && classes.iter().all(|c| matches!(*c, FACES_PROFILE | PLANE_SELECTION));
            if m.kind == 1 || of_faces {
                let no = |code: &'static str, what: &str, why: &str| Err(refusal(code, what, me(why)));
                let held = if of_faces {
                    faces_repeated += 1;
                    match face_makers(design, &list[..place], m.objects) {
                        Ok(makers) => makers,
                        Err(why) => return no("mirror-kind", "of faces", &format!("is a Mirror of faces and has {why}")),
                    }
                } else {
                    let Some(held) = held_features(design, m.objects).filter(|h| !h.is_empty()) else {
                        return no("mirror-feature", "feature not found", "names a feature that is not found");
                    };
                    held
                };
                let repeated = Repeated { list, place, starts: &starts, past: past.is_some() };
                let features = repeated.places(design, &held, &out.features).map_err(|(what, why)| refusal("mirror-feature", what, me(&why)))?;
                let (plane, origin) = mirror_about(design, shared, m.plane).map_err(|(what, why)| refusal("mirror-plane", &what, me(&why)))?;
                mirrors_fixed += usize::from(origin.is_none());
                // the bodies its copies of new-body steps are get no name: a later feature
                // that names one is refused
                out.features.push(Feature::Mirror { name: unique(named(d, "Mirror", place)), features, bodies: Vec::new(), made: Vec::new(), plane, origin });
                continue;
            }
            let whole = m.kind == 2 && classes.iter().all(|c| *c == BODY_SELECTION);
            let ours = |held: Vec<u64>| held.into_iter().filter(|r| !m.join || only.is_none_or(|o| o.contains(r))).collect::<Vec<u64>>();
            let Some(held) = held_bodies(design, m.objects).map(ours).filter(|h| whole && !h.is_empty()) else {
                let what = match classes.iter().next() {
                    Some(&FACES_PROFILE) if classes.len() == 1 => "of faces",
                    Some(&BODY_SELECTION) if whole => "of a body that is not found",
                    _ => "of selections that are not read",
                };
                return Err(refusal("mirror-kind", what, me(&format!("is a Mirror {what}: only a Mirror of whole bodies is written"))));
            };
            let (plane, origin) = mirror_about(design, shared, m.plane).map_err(|(what, why)| refusal("mirror-plane", &what, me(&why)))?;
            if !m.join && m.made.len() != held.len() || m.join && !m.made.is_empty() {
                let what = "another number of bodies made than mirrored";
                return Err(refusal("mirror-body", what, me(&format!("made {} bodies from {}", m.made.len(), held.len()))));
            }
            let body = |record: u64| format!("Body {record}");
            let mut bodies = Vec::with_capacity(held.len());
            for &record in &held {
                let Some((object, maker, _)) = body_record(design, record) else {
                    return Err(refusal("mirror-body", "body not found", me("names a body whose record is not read")));
                };
                if gone.contains(&record) {
                    return Err(refusal("mirror-body", "body used up", me("names a body an earlier Combine used up or a RemoveBody removed")));
                }
                if !list[..place].contains(&maker) {
                    return Err(refusal("mirror-body", "bodies of another component", me("names a body no earlier feature of its component made")));
                }
                if is_imported(design.group(maker)) {
                    if !name_imported(&mut out.features, design, object, body(record)) {
                        return Err(refusal("mirror-body", "body of a base feature not found", me("names a body of a base feature that is not one of its own bodies")));
                    }
                } else if let Some(&at) = makers.get(&maker) {
                    let made = records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                    // of several bodies not told apart: right only when the Mirror takes them all
                    if !told.contains(&maker) && one_of_several(made, &taken, record, &held) {
                        return Err(refusal("mirror-body", "one of an extrude's several bodies", me("names one of the several bodies an extrude made, which are not told apart")));
                    }
                    name_made(&mut out.features, at, made, &taken);
                } else if patterned.contains(&record) {
                    let made = records.get(&maker).map(Vec::as_slice).unwrap_or_default();
                    if made.len() > 1 && !made.iter().all(|r| held.contains(r)) {
                        return Err(refusal("mirror-body", "one of a pattern's several bodies", me("names one of the several bodies a pattern made, which are not told apart")));
                    }
                } else if !mirrored.contains(&record) {
                    let kind = KINDS.iter().find(|k| k.0 == design.group(maker)).map_or("a feature that is not read", |k| k.1);
                    return Err(refusal("mirror-body", &format!("body made by {kind}"), me(&format!("names a body made by {kind}, which gives its bodies no name here"))));
                }
                bodies.push(body(record));
            }
            mirrored.extend(m.made.iter().copied());
            mirrors_fixed += usize::from(origin.is_none());
            let made = m.made.iter().map(|r| body(*r)).collect();
            out.features.push(Feature::Mirror { name: unique(named(d, "Mirror", place)), features: Vec::new(), bodies, made, plane, origin });
            continue;
        }
        if design.group(f) == PATTERN {
            let me = |what: &str| format!("the pattern {} (object {f}) {what}", named(d, "R-Pattern", place));
            let Some(p) = pattern_record(design, f).filter(|_| design.class_version(f) == 0) else {
                return Err(refusal("pattern-kind", "record not read", me("has a record that is not read")));
            };
            let classes: BTreeSet<&str> = p.objects.and_then(|o| listed(design, o)).unwrap_or_default().iter().map(|s| design.group(*s)).collect();
            let whole = p.kind == 2 && classes.iter().all(|c| *c == BODY_SELECTION);
            let mut features = Vec::new();
            let mut held = Vec::new();
            let of_faces = p.kind == 0 && classes.iter().all(|c| matches!(*c, FACES_PROFILE | PLANE_SELECTION));
            if p.kind == 1 || of_faces {
                let repeats = if of_faces {
                    faces_repeated += 1;
                    p.objects.ok_or("no list of faces").and_then(|o| face_makers(design, &list[..place], o)).map_err(|why| refusal("pattern-kind", "of faces", me(&format!("is a pattern of faces and has {why}"))))?
                } else {
                    let Some(repeats) = p.objects.and_then(|o| held_features(design, o)).filter(|h| !h.is_empty()) else {
                        return Err(refusal("pattern-feature", "feature not found", me("names a feature that is not found")));
                    };
                    repeats
                };
                let repeated = Repeated { list, place, starts: &starts, past: past.is_some() };
                features = repeated.places(design, &repeats, &out.features).map_err(|(what, why)| refusal("pattern-feature", what, me(&why)))?;
            } else if let Some(bodies) = p.objects.and_then(|o| held_bodies(design, o)).filter(|h| whole && !h.is_empty()) {
                held = bodies;
            } else {
                let what = match classes.iter().next() {
                    Some(&FACES_PROFILE) if classes.len() == 1 => "of faces",
                    Some(&BODY_SELECTION) if whole => "of a body that is not found",
                    _ => "of selections that are not read",
                };
                return Err(refusal("pattern-kind", what, me(&format!("is a pattern {what}: only a pattern of features or of whole bodies is written"))));
            }
            // the count and the distance of each direction, by their parameters
            let mut along: Vec<(Along, &Parameter, &Parameter, bool)> = Vec::new();
            let mut instances = 1;
            let mut counts = [1u32; 2];
            for k in 0..2 {
                let (Some(&count), Some(&distance)) = (by_item.get(&p.counts[k]), by_item.get(&p.distances[k])) else {
                    return Err(refusal("pattern-kind", "parameters not read", me("has a count or a distance whose parameter is not read")));
                };
                let n = count.value.round();
                if !count.unit.is_empty() || (count.value - n).abs() > 1e-9 || !(1.0..=1e6).contains(&n) {
                    return Err(refusal("pattern-kind", "count not read", me(&format!("has the count {} {}", count.value, count.unit))));
                }
                if !wanted.iter().any(|w| std::ptr::eq(*w, count)) {
                    wanted.push(count);
                }
                if !wanted.iter().any(|w| std::ptr::eq(*w, distance)) {
                    wanted.push(distance);
                }
                if n < 2.0 {
                    // a direction of one instance: its distance moves nothing
                    continue;
                }
                instances *= n as usize;
                counts[k] = n as u32;
                if p.symmetric[k] && n as usize % 2 == 0 {
                    return Err(refusal("pattern-kind", "symmetric with an even count", me("stands on both sides of its bodies with an even count: where the instance without a partner stands is not proved")));
                }
                if p.symmetric[k] && p.extent {
                    return Err(refusal("pattern-kind", "symmetric with an extent", me("stands on both sides of its bodies over an extent: what the extent spans there is not proved")));
                }
                if distance.value.abs() * MM <= 1e-7 {
                    return Err(refusal("pattern-kind", "no distance", me("has no distance")));
                }
                let read = |object: u64| pattern_direction(design, object).ok_or_else(|| refusal("pattern-direction", "direction not read", me("has a direction that is not read")));
                let first = read(p.directions.0)?;
                let direction = if k == 0 {
                    first
                } else {
                    // the second direction is the definition's vector; a direction object
                    // that is not along it has its geometry in other coordinates, and so
                    // may the first
                    let v = p.vector;
                    let length = dot(v, v).sqrt();
                    if length < 1e-9 {
                        return Err(refusal("pattern-direction", "no second direction", me("has no second direction though it has two rows")));
                    }
                    let v = v.map(|x| x / length);
                    match p.directions.1 {
                        Some(object) if dot(read(object)?, v).abs() < 1.0 - 1e-6 => {
                            return Err(refusal("pattern-direction", "second direction not along its object", me("runs its second direction another way than the edge or axis it names has it: those are in other coordinates")));
                        }
                        None if dot(first, v).abs() > 1e-6 => {
                            return Err(refusal("pattern-direction", "second direction not across the first", me("names one direction and runs its second not across it")));
                        }
                        _ => v,
                    }
                };
                // an extent is greater than zero in SolidCraft: its sign turns the direction
                let turned = p.extent && distance.value < 0.0;
                let direction = if turned { direction.map(|x| -x) } else { direction };
                along.push((Along { direction: direction.map(num), count: String::new(), distance: String::new(), extent: p.extent, symmetric: p.symmetric[k] }, count, distance, turned));
            }
            if along.is_empty() {
                // it makes no copy: left out, and named
                if !p.made.is_empty() {
                    return Err(refusal("pattern-kind", "of one instance", me("has one instance and made bodies")));
                }
                of_one.push(named(d, "R-Pattern", place));
                continue;
            }
            let Some(left) = p.suppressed.iter().map(|key| instance(*key)).collect::<Option<Vec<_>>>() else {
                return Err(refusal("pattern-kind", "instances left out", me("leaves an instance out whose key is not read")));
            };
            // keys past the counts stay from a time when they were larger
            let mut skip: Vec<[u32; 2]> = left.into_iter().filter(|at| at[0] < counts[0] && at[1] < counts[1]).collect();
            if !skip.is_empty() && p.symmetric.iter().any(|s| *s) {
                return Err(refusal("pattern-kind", "instances left out on both sides", me("leaves instances out and stands on both sides of what it repeats: which they are is not proved")));
            }
            if counts[0] == 1 {
                // the second direction is written as the only one
                skip.iter_mut().for_each(|at| at.swap(0, 1));
                counts.swap(0, 1);
            }
            skip.sort_unstable();
            skip.dedup();
            if skip.contains(&[0, 0]) || skip.len() + 1 >= instances {
                return Err(refusal("pattern-kind", "no copy left", me("leaves out every copy, or what it repeats")));
            }
            let copies = instances - 1 - skip.len();
            if !held.is_empty() && p.made.len() != held.len() * copies {
                let what = "another number of bodies made than copies";
                return Err(refusal("pattern-body", what, me(&format!("made {} bodies from {} in {instances} instances, {} left out", p.made.len(), held.len(), skip.len()))));
            }
            let mut bodies = Vec::new();
            let mut made = Vec::new();
            if !held.is_empty() {
                let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                bodies = known.named(design, &held, &mut out.features).map_err(|(what, why)| refusal("pattern-body", &what, me(&why)))?;
                // the names as the records stand, body by body, a left-out copy's empty
                let mut records = p.made.iter();
                for _ in &bodies {
                    for at in (0..counts[0]).flat_map(|i| (0..counts[1]).map(move |j| [i, j])).skip(1) {
                        made.push(if skip.contains(&at) { String::new() } else { records.next().map_or(String::new(), |r| format!("Body {r}")) });
                    }
                }
                patterned.extend(p.made.iter().copied());
            }
            patterns += 1;
            let mut along = along.into_iter();
            let mut next = |second: bool| {
                along.next().map(|(a, count, distance, turned)| {
                    pattern_values.push((out.features.len(), second, count, distance, turned));
                    a
                })
            };
            let (Some(first), second) = (next(false), next(true)) else { continue };
            out.features.push(Feature::Pattern { name: unique(named(d, "R-Pattern", place)), features, bodies, made, first, second, skip });
            continue;
        }
        if design.group(f) == CIRCULAR {
            let me = |what: &str| format!("the circular pattern {} (object {f}) {what}", named(d, "C-Pattern", place));
            let no = |code: &'static str, what: &str, why: &str| Err(refusal(code, what, me(why)));
            let Some(p) = circular_record(design, f).filter(|_| design.class_version(f) == 0) else {
                return no("circular-kind", "record not read", "has a record that is not read");
            };
            let (Some(&count), Some(&angle)) = (by_item.get(&p.count), by_item.get(&p.angle)) else {
                return no("circular-kind", "parameters not read", "has a count or an angle whose parameter is not read");
            };
            let n = count.value.round();
            if !count.unit.is_empty() || (count.value - n).abs() > 1e-9 || !(2.0..=1e6).contains(&n) {
                return no("circular-kind", "count not read", &format!("has the count {} {}", count.value, count.unit));
            }
            let n = n as u32;
            let Some(skip) = left_out(&p.keys, &p.suppressed, n) else {
                return no("circular-kind", "count and instances differ", &format!("holds {} instances for its count {n}", p.keys.len() + 1));
            };
            let copies = n as usize - 1 - skip.len();
            if (angle.value.abs() - TAU).abs() > 1e-9 {
                return no("circular-kind", "part of a turn", "does not go all the way round: how it spreads its instances over an angle is not proved");
            }
            let Some((origin, direction)) = circular_axis(design, p.axis) else {
                return no("circular-axis", "axis not read", "has an axis that is not read");
            };
            let classes: BTreeSet<&str> = p.objects.and_then(|o| listed(design, o)).unwrap_or_default().iter().map(|s| design.group(*s)).collect();
            let mut features = Vec::new();
            let mut bodies = Vec::new();
            match p.kind {
                0 | 1 => {
                    let held = if p.kind == 0 {
                        faces_repeated += 1;
                        match p.objects.ok_or("no list of faces").and_then(|o| face_makers(design, &list[..place], o)) {
                            Ok(makers) => makers,
                            Err(why) => return no("circular-kind", "of faces", &format!("is a pattern of faces and has {why}")),
                        }
                    } else {
                        let Some(held) = p.objects.and_then(|o| held_features(design, o)).filter(|h| !h.is_empty()) else {
                            return no("circular-feature", "feature not found", "names a feature that is not found");
                        };
                        held
                    };
                    let repeated = Repeated { list, place, starts: &starts, past: past.is_some() };
                    features = repeated.places(design, &held, &out.features).map_err(|(what, why)| refusal("circular-feature", what, me(&why)))?;
                }
                2 if classes.iter().all(|c| *c == BODY_SELECTION) => {
                    let Some(held) = p.objects.and_then(|o| held_bodies(design, o)).filter(|h| !h.is_empty()) else {
                        return no("circular-body", "body not found", "names a body that is not found");
                    };
                    if p.made.len() != held.len() * copies {
                        return no("circular-body", "another number of bodies made than copies", &format!("made {} bodies from {} in {n} instances, {} left out", p.made.len(), held.len(), skip.len()));
                    }
                    let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                    bodies = known.named(design, &held, &mut out.features).map_err(|(what, why)| refusal("circular-body", &what, me(&why)))?;
                }
                _ => return no("circular-kind", "of selections that are not read", "names something that is not read"),
            }
            for p in [count, angle] {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            // the names as the records stand, body by body and instance by instance; a later
            // feature still takes them all or none, as a rectangular pattern's
            let mut made = Vec::new();
            if !bodies.is_empty() {
                let mut records = p.made.iter();
                for _ in &bodies {
                    made.extend((2..=n).map(|key| match skip.contains(&key) {
                        true => String::new(),
                        false => records.next().map_or(String::new(), |r| format!("Body {r}")),
                    }));
                }
                patterned.extend(p.made.iter().copied());
            }
            circulars += 1;
            circular_values.push((out.features.len(), count, angle));
            out.features.push(Feature::Circular {
                name: unique(named(d, "C-Pattern", place)),
                features,
                bodies,
                made,
                origin: origin.map(|x| num(x * MM)),
                direction: direction.map(num),
                count: String::new(),
                angle: String::new(),
                skip,
            });
            continue;
        }
        if [SKETCH_FEATURE, SKETCH].contains(&design.group(f)) {
            let Some(object) = shared.sketch_of.get(&f).copied().flatten() else { continue };
            let mut own = shared.curves.get(&object).cloned().unwrap_or_default();
            own.sort_by_key(|c| c.object);
            let moved = carried_here.get(&object);
            let inside = (f == object).then(|| shared.homes.get(&object)).flatten();
            let Some(frame) = sketch_frame(design, object) else {
                return Err(refusal("sketch-frame", "", format!("the frame of the sketch {object} is not read")));
            };
            let m = match moved {
                Some(t) => Some(product(t, &frame)),
                None => (frame != IDENTITY).then_some(frame),
            };
            let tilted = shared.tilted.get(&object).cloned().unwrap_or_default();
            let ids = |c: &Curve| (c.primary.unwrap_or(0), c.secondary.unwrap_or(0));
            let all: Vec<(f64, (u64, u64))> = own.iter().map(|c| (c.height, ids(c))).collect();
            let mut levels = by_height(own);
            if levels.is_empty() {
                levels.push((0.0, Vec::new()));
            }
            // the curves of each height a sketch of their own, on the parallel plane there
            let mut read: Vec<Sketch> = Vec::with_capacity(levels.len());
            for (height, own) in levels {
                let plane = lifted(m, height).map(|m| [[m[3] * MM, m[7] * MM, m[11] * MM], [m[0], m[4], m[8]], [m[1], m[5], m[9]]]);
                let normal = plane.map_or([0.0, 0.0, 1.0], |p| cross(p[1], p[2]));
                out.features.push(Feature::Sketch {
                    name: unique(match inside {
                        Some(&(_, base)) => format!("{} sketch", named(design.bytes(base), "Base Feature", place)),
                        None => named(d, "Sketch", place),
                    }),
                    plane: plane.map(|p| p.map(|v| v.map(num))),
                    sketch: tables(&own),
                });
                let elsewhere = all.iter().filter(|a| (a.0 - height).abs() > FLAT * MM).map(|a| a.1);
                read.push(Sketch {
                    place: out.features.len() - 1,
                    origin: plane.map_or([0.0; 3], |p| p[0]),
                    normal,
                    curves: own,
                    away: elsewhere.chain(tilted.iter().copied()).collect(),
                    others: Vec::new(),
                });
            }
            let mut first = read.remove(0);
            first.others = read;
            sketches.insert(object, first);
            continue;
        }
        if design.group(f) == FILLET {
            let me = |what: &str| format!("the fillet {} (object {f}) {what}", named(d, "Fillet", place));
            let Some(sets) = fillet_sets(&design, f) else {
                return Err(refusal("fillet-header", "", me("has a header that is not read")));
            };
            // each set with its items and, of a rule fillet, the holder of its edges
            let sets: Vec<(u64, Vec<u64>, Option<u64>)> = match rule_fillet(&design, f) {
                Some((item, holder)) => vec![(f, vec![item], Some(holder))],
                None if sets.is_empty() => return Err(refusal("fillet-header", "", me("has a header that is not read"))),
                None => sets.into_iter().map(|s| (s, design.refs_of(s, ITEM), rule_set(&design, s))).collect(),
            };
            for (set, items, rule) in sets {
                let own: Vec<&Parameter> = items.iter().filter_map(|r| by_item.get(r).copied()).collect();
                if own.len() != items.len() {
                    return Err(refusal("fillet-set", "", me("has parameters that are not read")));
                }
                let roles: Vec<&str> = own.iter().map(|p| p.role.as_str()).collect();
                if let Some(round) = roles.is_empty().then(|| full_round(&design, shared, home, set)).flatten() {
                    let (holder, radius, edges) = round.map_err(|(what, why)| refusal("fillet-kind", what, me(why)))?;
                    if held(&design, holder).is_some_and(|l| l.iter().any(|s| !counts(&design, only, *s))) {
                        continue;
                    }
                    rounds += 1;
                    let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                    let body = known.edged(&design, only, [Some(holder), None], &mut out.features);
                    out.features.push(Feature::Fillet { name: unique(named(d, "Fillet", place)), edges, radius: format!("{} mm", num(radius)), body });
                    continue;
                }
                let (picked, faces, no_chain) = match (rule, &roles[..]) {
                    (Some(holder), ["Radius" | "radius"]) => (Some(holder), None, false),
                    _ => edge_set(&design, set, &roles).map_err(|(code, what, why)| refusal(code, what, me(&why)))?,
                };
                rules += usize::from(rule.is_some());
                let radius = own.iter().copied().find(|p| matches!(p.role.as_str(), "Radius" | "radius"));
                let Some(radius) = radius.filter(|p| p.value * MM > 1e-7) else {
                    return Err(refusal("fillet-kind", "no radius", me("has no radius")));
                };
                if own.iter().any(|p| p.role == "TangencyWeight" && (p.value - 1.0).abs() > 1e-12) {
                    return Err(refusal("fillet-kind", "tangency weight", me("has a tangency weight that is not 1")));
                }
                let edges = set_points(&design, shared, home, only, picked, faces).map_err(|(selection, what, why)| refusal(if selection { "fillet-selection" } else { "fillet-edge" }, what, me(&why)))?;
                // a set of other bodies' edges alone
                if edges.is_empty() && only.is_some() {
                    continue;
                }
                by_faces += usize::from(faces.is_some());
                if !wanted.iter().any(|p| std::ptr::eq(*p, radius)) {
                    wanted.push(radius);
                }
                chains += usize::from(no_chain);
                distances.push((out.features.len(), radius));
                let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                let body = known.edged(&design, only, [picked, faces], &mut out.features);
                out.features.push(Feature::Fillet { name: unique(named(d, "Fillet", place)), edges, radius: String::new(), body });
            }
            continue;
        }
        if design.group(f) == CHAMFER {
            let me = |what: &str| format!("the chamfer {} (object {f}) {what}", named(d, "Chamfer", place));
            let Some((chain, sets)) = chamfer_sets(&design, f) else {
                return Err(refusal("chamfer-header", "", me("has a header or a set that is not read")));
            };
            for set in sets {
                let sizes = match (set.kind, set.second, set.angle) {
                    (1, None, None) if !set.marked => None,
                    (2, Some(second), None) if !set.marked => Some(("distance2", second)),
                    (3, None, Some(angle)) => Some(("angle", angle)),
                    _ => return Err(refusal("chamfer-kind", "other parameters", me("has other parameters than its kind has"))),
                };
                let parameter = |item: u64, roles: &[&str]| match by_item.get(&item).copied() {
                    None => Err(refusal("chamfer-set", "", me("has a size whose parameter is not read"))),
                    Some(p) if !roles.contains(&p.role.as_str()) => Err(refusal("chamfer-set", "", me(&format!("has the parameter {} where another of its sizes stands", p.role)))),
                    Some(p) => Ok(p),
                };
                let Some(distance) = set.distance else {
                    return Err(refusal("chamfer-set", "", me("has no distance")));
                };
                let distance = parameter(distance, &["Distance", "Distance 1", "leftDistance"])?;
                let second = match sizes {
                    Some((key, item)) => Some((key, parameter(item, if key == "angle" { &["Rotate Angle", "rotateAngle"] } else { &["Distance 2", "rightDistance"] })?)),
                    None => None,
                };
                if distance.value * MM <= 1e-7 || second.is_some_and(|(_, p)| p.value * MM <= 1e-7) {
                    return Err(refusal("chamfer-kind", "no distance", me("has no distance")));
                }
                if set.others {
                    return Err(refusal("chamfer-selection", "another object", me("has a set with a third selection")));
                }
                if set.edges.is_none() && set.faces.is_none() {
                    return Err(refusal("chamfer-selection", "no edges", me("names neither edges nor faces where the layout has them")));
                }
                if chain > 1 || set.lead.is_some_and(|l| l > 1) {
                    let what = if chain > 1 { "chamfer" } else { "set" };
                    return Err(refusal("chamfer-chain", what, me(&format!("has neither a 0 nor a 1 where the tangent chain of a {what} is said"))));
                }
                chains += usize::from(chain == 0 || set.lead == Some(0));
                let edges = set_points(&design, shared, home, only, set.edges, set.faces).map_err(|(selection, what, why)| refusal(if selection { "chamfer-selection" } else { "chamfer-edge" }, what, me(&why)))?;
                // a set of other bodies' edges alone
                if edges.is_empty() && only.is_some() {
                    continue;
                }
                by_faces += usize::from(set.faces.is_some());
                // the edges by how SolidCraft is asked for them: a feature for each way
                let mut groups: Vec<(Asked, Vec<[f64; 3]>)> = Vec::new();
                match second {
                    None => groups.push((Asked::Plain, edges)),
                    Some((key, p)) => {
                        let size = if key == "angle" { Second::Angle(p.value) } else { Second::Distance(p.value * MM) };
                        let found = set
                            .faces
                            .map_or(Ok(Vec::new()), |faces| face_points(&design, shared, home, only, faces))
                            .map_err(|(what, why)| refusal("chamfer-selection", what, me(&why)))
                            .and_then(|borders| chamfer_asked(&design, shared, set.edges, &borders, distance.value * MM, size, set.marked).map_err(|(what, why)| refusal("chamfer-kind", what, me(why))))?;
                        either_face += usize::from(found.is_none());
                        assumed += usize::from(found.as_ref().is_some_and(|f| !f.1));
                        for edge in edges {
                            let way = found.iter().flat_map(|f| &f.0).find(|(at, _)| (0..3).all(|k| (at[k] - edge[k]).abs() < 1e-5)).map_or(Asked::Plain, |e| e.1);
                            match groups.iter_mut().find(|g| g.0 == way) {
                                Some(g) => g.1.push(edge),
                                None => groups.push((way, vec![edge])),
                            }
                        }
                    }
                }
                for p in std::iter::once(distance).chain(second.map(|x| x.1)) {
                    if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                        wanted.push(p);
                    }
                }
                for (way, edges) in groups {
                    let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                    let body = known.edged(&design, only, [set.edges, set.faces], &mut out.features);
                    distances.push((out.features.len(), distance));
                    second_sizes.extend(second.map(|(key, p)| (out.features.len(), key, p)));
                    if way == Asked::Swapped {
                        swapped.push(out.features.len());
                    }
                    out.features.push(Feature::Chamfer { name: unique(named(d, "Chamfer", place)), edges, distance: String::new(), second: None, flip: way == Asked::Flipped, body });
                }
            }
            continue;
        }
        if design.group(f) == OFFSET_FACES {
            let me = |what: &str| format!("the face offset {} (object {f}) {what}", named(d, "OffsetFaces", place));
            let Some((item, holder)) = offset_record(&design, f) else {
                return Err(refusal("offset-faces", "record not read", me("has a record that is not read")));
            };
            let Some(distance) = by_item.get(&item).copied().filter(|p| p.role == "distance" && p.value.is_finite() && LENGTHS.contains(&p.unit.as_str())) else {
                return Err(refusal("offset-faces", "record not read", me("has a distance whose parameter is not read")));
            };
            let faces = offset_faces(&design, shared, home, holder).map_err(|(what, why)| refusal("offset-faces", what, me(why)))?;
            if !wanted.iter().any(|p| std::ptr::eq(*p, distance)) {
                wanted.push(distance);
            }
            face_moves.push((out.features.len(), distance));
            out.features.push(Feature::Offset { name: unique(named(d, "OffsetFaces", place)), faces, distance: String::new() });
            continue;
        }
        if design.group(f) == SHELL {
            let me = |what: &str| format!("the shell {} (object {f}) {what}", named(d, "Shell", place));
            let Some(shell) = shell_record(&design, f) else {
                return Err(refusal("shell", "record not read", me("has a record that is not read")));
            };
            let (item, role, outside) = match (shell.inside, shell.outside) {
                (Some(item), None) => (item, "innerThickness", false),
                (None, Some(item)) => (item, "outerThickness", true),
                _ => return Err(refusal("shell", "walls on both sides", me("has walls on both sides of its faces"))),
            };
            let Some(thickness) = by_item.get(&item).copied().filter(|p| p.role == role && p.value.is_finite() && p.value > 0.0 && LENGTHS.contains(&p.unit.as_str())) else {
                return Err(refusal("shell", "record not read", me("has a thickness whose parameter is not read")));
            };
            let before = list;
            let Some(list) = held(&design, shell.holder).filter(|l| !l.is_empty()) else {
                return Err(refusal("shell", "face not read", me("has a list of faces that is not read")));
            };
            let known = Known { before: &before[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            // a shell of one body for each body it names
            let mut parts: Vec<(Option<String>, Vec<[f64; 3]>)> = Vec::new();
            if list.iter().all(|s| design.group(*s) == BODY_SELECTION) {
                let Some(bodies) = held_bodies(&design, shell.holder) else {
                    return Err(refusal("shell", "body not found", me("names a body that is not found")));
                };
                let names = known.named(&design, &bodies, &mut out.features).map_err(|(what, why)| refusal("shell", &what, me(&why)))?;
                parts.extend(names.into_iter().map(|body| (Some(body), Vec::new())));
            } else {
                let mut by_body: Vec<(Vec<u64>, Vec<u64>)> = Vec::new();
                for &s in &list {
                    let body = design.refs_of(s, BODY_RECORD);
                    match by_body.iter_mut().find(|b| b.0 == body) {
                        Some(b) => b.1.push(s),
                        None => by_body.push((body, vec![s])),
                    }
                }
                for (body, faces) in by_body {
                    let points = selected_faces(&design, shared, home, &faces).map_err(|(what, why)| refusal("shell", what, me(why)))?;
                    // the body is named where it can be: a point alone may lie on a body of
                    // another component too
                    let name = known.named(&design, &body, &mut out.features).ok().filter(|names| names.len() == 1).and_then(|mut names| names.pop());
                    parts.push((name, points));
                }
            }
            if !wanted.iter().any(|p| std::ptr::eq(*p, thickness)) {
                wanted.push(thickness);
            }
            for (body, faces) in parts {
                walls.push((out.features.len(), thickness));
                out.features.push(Feature::Shell { name: unique(named(d, "Shell", place)), body, faces, thickness: String::new(), outside, chain: shell.chain });
            }
            continue;
        }
        if design.group(f) == DELETE_FACE {
            let me = |what: &str| format!("the face deletion {} (object {f}) {what}", named(d, "DeleteFace", place));
            let Some((made, holder)) = delete_face_record(&design, f) else {
                return Err(refusal("delete-face", "record not read", me("has a record that is not read")));
            };
            // faces that parted lumps: which body is which is not read
            if !made.is_empty() {
                return Err(refusal("delete-face", "makes bodies", me("made new bodies")));
            }
            let Some(holder) = holder else {
                return Err(refusal("delete-face", "no holder", me("names no faces")));
            };
            let Some(faces) = held(&design, holder).filter(|l| !l.is_empty()) else {
                return Err(refusal("delete-face", "face not read", me("has a list of faces that is not read")));
            };
            // one deletion for each body it takes faces off
            let mut by_body: Vec<(Vec<u64>, Vec<u64>)> = Vec::new();
            for &s in &faces {
                let body = design.refs_of(s, BODY_RECORD);
                match by_body.iter_mut().find(|b| b.0 == body) {
                    Some(b) => b.1.push(s),
                    None => by_body.push((body, vec![s])),
                }
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let mut parts: Vec<(Option<String>, Vec<[f64; 3]>)> = Vec::new();
            for (body, faces) in by_body {
                let points = selected_faces_by(&design, shared, home, &faces, deleted_point).map_err(|(what, why)| refusal("delete-face", what, me(why)))?;
                // the body is named where it can be: a point alone may lie on a body of
                // another component too. Without a name SolidCraft takes the body its first
                // point lies on
                let name = known.named(&design, &body, &mut out.features).ok().filter(|names| names.len() == 1).and_then(|mut names| names.pop());
                parts.push((name, points));
            }
            for (body, faces) in parts {
                out.features.push(Feature::Delete { name: unique(named(d, "DeleteFace", place)), body, faces });
            }
            continue;
        }
        if design.group(f) == DRAFT {
            let me = |what: &str| format!("the draft {} (object {f}) {what}", named(d, "Draft", place));
            let Some(draft) = draft_record(&design, f) else {
                return Err(refusal("draft", "record not read", me("has a record that is not read")));
            };
            match draft.sides {
                1 => {}
                // a second angle, presumably the other side's: not proved on a solid
                3 => return Err(refusal("draft", "two angles", me("turns its faces by two angles"))),
                _ => return Err(refusal("draft", "record not read", me("has a setting of its sides that is not read"))),
            }
            let turns = |p: &&Parameter| matches!(p.role.as_str(), "Angle1" | "Draft") && matches!(p.unit.as_str(), "deg" | "rad") && p.value != 0.0 && p.value.abs() < PI / 2.0;
            let Some(angle) = by_item.get(&draft.angle).copied().filter(turns) else {
                return Err(refusal("draft", "record not read", me("has an angle whose parameter is not read")));
            };
            let (at, m) = draft_plane(&design, shared, home, draft.plane).map_err(|(what, why)| refusal("draft", &what, me(&why)))?;
            let Some(faces) = held(&design, draft.faces).filter(|l| !l.is_empty()) else {
                return Err(refusal("draft", "face not read", me("has a list of faces that is not read")));
            };
            let mut by_body: Vec<(Vec<u64>, Vec<u64>)> = Vec::new();
            for &s in &faces {
                let body = design.refs_of(s, BODY_RECORD);
                match by_body.iter_mut().find(|b| b.0 == body) {
                    Some(b) => b.1.push(s),
                    None => by_body.push((body, vec![s])),
                }
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            // one draft for each body, and of its faces for each direction they turn toward:
            // SolidCraft's has one pull, which lies along every face
            let mut parts: Vec<(Option<String>, [f64; 3], Vec<[f64; 3]>)> = Vec::new();
            for (body, faces) in by_body {
                let turned = drafted(&design, shared, home, &faces, m).map_err(|(what, why)| refusal("draft", what, me(why)))?;
                let name = known.named(&design, &body, &mut out.features).ok().filter(|names| names.len() == 1).and_then(|mut names| names.pop());
                let first = parts.len();
                for (point, pull) in turned {
                    match parts[first..].iter_mut().find(|p| dot(p.1, pull) > 1.0 - 1e-9) {
                        Some(p) => p.2.push(point),
                        None => parts.push((name.clone(), pull, vec![point])),
                    }
                }
            }
            if !wanted.iter().any(|p| std::ptr::eq(*p, angle)) {
                wanted.push(angle);
            }
            for (body, pull, faces) in parts {
                tilts.push((out.features.len(), angle, draft.flip));
                out.features.push(Feature::Draft { name: unique(named(d, "Draft", place)), body, faces, angle: String::new(), neutral: face_plane(at, m), pull: pull.map(num) });
            }
            continue;
        }
        if design.group(f) == THREAD {
            let me = |what: &str| format!("the thread {} (object {f}) {what}", named(d, "Thread", place));
            let Some(t) = thread_record(&design, f) else {
                return Err(refusal("thread-layout", &format!("class version {}", design.class_version(f)), me("has a layout that is not read")));
            };
            if t.modelled {
                // the face is set to the thread's size and the groove cut along it
                // (docs/fusion/MAPPING.md "Thread")
                let no = |what: &str| refusal("thread-modelled", what, me(&format!("is modelled, and its groove is not carried over ({what})")));
                let size = |k: usize, role: &str| t.items[k].and_then(|i| by_item.get(&i)).filter(|p| p.role == role && p.value.is_finite()).map(|p| p.value * MM);
                let covered = match (t.full, size(0, "ThreadLength"), size(1, "ThreadOffset")) {
                    (true, ..) => None,
                    (false, Some(length), Some(offset)) if length > 1e-6 && offset.abs() < 1e-9 => Some(length),
                    (false, Some(_), Some(_)) => return Err(no("not from the end of its face")),
                    _ => return Err(no("length not read")),
                };
                let name = named(d, "Thread", place);
                let turned = thread_faces(&design, shared, only, &t).map_err(no)?;
                let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                for ThreadFace { bodies, before, turn, .. } in turned {
                    let body = known.named(&design, &bodies, &mut out.features).map_err(|(what, _)| no(&what))?;
                    let [body] = &body[..] else { return Err(no("body not found")) };
                    let Some(turn) = turn else { return Err(no("face stored in several ways")) };
                    if let Some((face, distance)) = before {
                        out.features.push(Feature::Offset { name: unique(format!("{name} (size)")), faces: vec![face], distance: format!("{} mm", num(distance)) });
                    }
                    let length = covered.map_or(turn.length, |l| l.min(turn.length));
                    let from = if t.far { turn.length - length } else { 0.0 };
                    let (plane, sketch, turns) = thread_groove(&t, &turn, from + length);
                    let groove = unique(format!("{name} groove"));
                    out.features.push(Feature::Sketch { name: unique(format!("{name} (section)")), plane: Some(plane), sketch });
                    let sketch = out.features.len() - 1;
                    out.features.push(Feature::Coil { name: groove.clone(), body: groove.clone(), sketch, base: turn.start.map(num), axis: turn.axis.map(num), pitch: num(t.pitch * MM), turns });
                    let (plane, sketch, point) = thread_ring(&t, &turn, from);
                    let ring = unique(format!("{name} length"));
                    out.features.push(Feature::Sketch { name: unique(format!("{name} (ring)")), plane: Some(plane), sketch });
                    let sketch = out.features.len() - 1;
                    out.features.push(Feature::Extrude {
                        name: ring.clone(),
                        sketch,
                        points: vec![point],
                        distance: format!("{} mm", num(length)),
                        positive: true,
                        operation: "new_body",
                        symmetric: None,
                        all: false,
                        offset: None,
                        from: None,
                        bodies: vec![ring.clone()],
                        face: false,
                        more: Sides::default(),
                    });
                    out.features.push(Feature::Combine { name: unique(format!("{name} (ends)")), operation: "intersect", target: groove.clone(), tools: vec![ring], keep: false });
                    out.features.push(Feature::Combine { name: unique(name.clone()), operation: "cut", target: body.clone(), tools: vec![groove], keep: false });
                    grooves += 1;
                }
                continue;
            }
            // a cosmetic thread sets its faces to its size and cuts nothing: a face offset,
            // and behind it SolidCraft's own thread where it reads; else that is left out
            let name = named(d, "Thread", place);
            let (faces, own) = match thread_faces(&design, shared, only, &t) {
                Ok(faces) => (faces, thread_of(&t)),
                Err(why) => (Vec::new(), Err(why)),
            };
            for ThreadFace { before, at, .. } in faces {
                if let Some((face, distance)) = before {
                    out.features.push(Feature::Offset { name: unique(format!("{name} (size)")), faces: vec![face], distance: format!("{} mm", num(distance)) });
                }
                if let Ok((designation, series)) = &own {
                    out.features.push(Feature::Thread { name: unique(name.clone()), face: at, designation: designation.clone(), class: t.class.clone(), series });
                }
            }
            match own {
                Ok(_) => threads += 1,
                Err(why) => {
                    threads_left += 1;
                    thread_left.get_or_insert_with(|| format!("{name}: {why}"));
                }
            }
            continue;
        }
        if design.group(f) == PCB_EXTRUDE {
            // the drill holes of a board (docs/fusion/MAPPING.md "The drill holes of a board")
            let no = |what: &str, why: &str| refusal("pcb-drills", what, format!("the PCBExtrude {} (object {f}) {why}", named(d, "PCBExtrude", place)));
            let [board] = design.refs_of(f, EXTRUDE)[..] else {
                return Err(refusal("feature-kind", "PCBExtrude", "the timeline holds a copper or soldermask layer of a PCB layout beside other features".into()));
            };
            let Some((plating, pads)) = pad_centres(design, f) else { return Err(no("record not read", "has a record that is not read")) };
            let bodies = design.refs_of(f, BODY_RECORD).len();
            if bodies > 0 || plating && !pads.is_empty() {
                // a ring in each hole the board's other PCBExtrude drilled, from face to face
                let no = |why: &str| no("plating", why);
                if !plating || bodies != 1 || !pads.is_empty() {
                    return Err(no("makes a body or names points in a way that is not understood"));
                }
                let Some((k, bars, floor, up)) = drilled.get(&board) else { return Err(no("plates holes no PCBExtrude in front of it drilled")) };
                let Some(copper) = copper_thickness(design, f) else { return Err(no("plates holes with copper whose thickness is not read")) };
                if bars.is_empty() || bars.iter().any(|b| b.radius < copper + 1e-3) {
                    return Err(no("plates holes that are not wider than its copper"));
                }
                // a point in the middle of the ring's wall, beside the hole's middle
                let in_wall = |b: &Bar, copper: f64| {
                    let (away, along) = (b.radius - copper / 2.0, b.run[1].atan2(b.run[0]));
                    [b.ends[0][0] - along.sin() * away, b.ends[0][1] + along.cos() * away]
                };
                let inner = |b: &Bar| Bar { radius: b.radius - copper, ..*b };
                let circles: Vec<Curve> = bars.iter().flat_map(|b| [hole_outline(f, b), hole_outline(f, &inner(b))]).flatten().collect();
                let (_, distance) = distances.iter().find(|d| d.0 == *k).copied().ok_or_else(|| no("plates a board that is not one extrude"))?;
                let name = unique(named(d, "PCBExtrude", place));
                out.features.push(Feature::Sketch {
                    name: unique(format!("{name} (plating)")),
                    plane: (floor.abs() > 1e-9).then(|| [[0.0, 0.0, num(*floor)], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
                    sketch: tables(&circles),
                });
                plated += bars.len();
                // as thick as the board, whatever its parameter becomes
                distances.push((out.features.len(), distance));
                out.features.push(Feature::Extrude {
                    name,
                    sketch: out.features.len() - 1,
                    points: bars.iter().map(|b| in_wall(b, copper).map(num)).collect(),
                    distance: String::new(),
                    positive: *up,
                    operation: "new_body",
                    symmetric: None,
                    all: false,
                    offset: None,
                    from: None,
                    bodies: Vec::new(),
                    face: false,
                    more: Sides::default(),
                });
                continue;
            }
            let faces = shared.stored.get_or_init(|| (shared.faces)()).as_slice();
            let bars = drill_tool(design, faces, home, f).map_err(|why| no("tool", why))?;
            if bars.is_empty() && pads.is_empty() {
                // a board with no hole of the layout
                continue;
            }
            let maker = makers.get(&board).copied();
            let thick = maker.and_then(|k| match &out.features[k] {
                Feature::Extrude { sketch, positive, symmetric: None, all: false, offset: None, from: None, .. } => {
                    let (_, distance) = distances.iter().find(|d| d.0 == k)?;
                    let Feature::Sketch { plane, .. } = &out.features[*sketch] else { return None };
                    let (origin, normal) = plane.map_or(([0.0; 3], [0.0, 0.0, 1.0]), |p| (p[0], cross(p[1], p[2])));
                    let end = origin[2] + distance.value.abs() * MM * if *positive { normal[2] } else { -normal[2] };
                    ((normal[2].abs() - 1.0).abs() < 1e-9).then_some((k, [origin[2].min(end), origin[2].max(end)], origin[2], end > origin[2]))
                }
                _ => None,
            });
            let Some((k, thick, floor, up)) = thick else { return Err(no("board", "cuts a board whose extrude is not one from its sketch by a distance")) };
            let [low, high] = through(&bars, &pads, thick).map_err(|why| no("tool", why))?;
            let circles: Vec<Curve> = bars.iter().flat_map(|b| hole_outline(f, b)).collect();
            let middle = (low + high) / 2.0;
            let name = unique(named(d, "PCBExtrude", place));
            out.features.push(Feature::Sketch {
                name: unique(format!("{name} (drill holes)")),
                plane: (middle.abs() > 1e-9).then(|| [[0.0, 0.0, num(middle)], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
                sketch: tables(&circles),
            });
            drills += bars.len();
            drilled.insert(board, (k, bars.clone(), floor, up));
            out.features.push(Feature::Extrude {
                name,
                sketch: out.features.len() - 1,
                points: bars.iter().map(|b| [b.ends[0][0], b.ends[0][1]].map(num)).collect(),
                distance: format!("{} mm", num(high - low)),
                positive: true,
                operation: "cut",
                symmetric: Some(false),
                all: false,
                offset: None,
                from: None,
                bodies: Vec::new(),
                face: false,
                more: Sides::default(),
            });
            continue;
        }
        if design.group(f) == PCB_HOLE {
            // its own record says where it is and how large, the tool it cut with that this is so
            let no = |what: &str, why: &str| refusal("pcb-hole", what, format!("the PCBHole {} (object {f}) {why}", named(d, "PCBHole", place)));
            let [plane] = design.refs_of(f, HOLE_PLANE)[..] else { return Err(no("record not read", "does not name one place")) };
            let (Some(at), Some(normal)) = (hole_place(design, plane), hole_normal(design, plane)) else {
                return Err(no("record not read", "has a place that is not read"));
            };
            let items = design.refs_of(f, ITEM);
            let size = |role: &str| {
                let mut own = items.iter().filter_map(|i| by_item.get(i).copied()).filter(|p| p.role == role && p.value.is_finite() && p.value > 1e-8);
                own.next().filter(|_| own.next().is_none())
            };
            let (Some(diameter), Some(depth)) = (size("HoleDiameter"), size("HoleDepth")) else {
                return Err(no("record not read", "has a diameter or a depth that is not read"));
            };
            let faces = shared.stored.get_or_init(|| (shared.faces)()).as_slice();
            let bars = drill_tool(design, faces, home, f).map_err(|why| no("tool", why))?;
            let Some(bar) = bars.first().filter(|b| bars.len() == 1 && b.is_round()) else { return Err(no("tool", "has not one round hole as its tool")) };
            let ends = [at.map(|v| v * MM), [0, 1, 2].map(|k| (at[k] - normal[k] * depth.value) * MM)];
            let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-4);
            let same = near(ends[0], bar.ends[0]) && near(ends[1], bar.ends[1]) || near(ends[0], bar.ends[1]) && near(ends[1], bar.ends[0]);
            if !same || (bar.radius * 2.0 - diameter.value * MM).abs() > 1e-4 {
                return Err(no("tool", "has a tool that is not the hole its sizes give"));
            }
            // the board's outline has the opening already: Fusion's hole removed nothing, and
            // SolidCraft refuses such a hole
            let opening = outlines_made.iter().all(|(k, loops)| {
                let Feature::Sketch { plane, .. } = &out.features[*k] else { return false };
                let (o, x, y) = plane.map_or(([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), |p| (p[0], p[1], p[2]));
                let from = [0, 1, 2].map(|k| ends[0][k] - o[k]);
                dot(cross(x, y), normal).abs() > 1.0 - 1e-9 && regions::clear_of(loops, [dot(from, x), dot(from, y)], bar.radius, 1e-5)
            });
            if opening && !outlines_made.is_empty() {
                holes_in_openings += 1;
                continue;
            }
            for p in [diameter, depth] {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
                hole_sizes.push((out.features.len(), if std::ptr::eq(p, depth) { "depth" } else { "diameter" }, p));
            }
            out.features.push(Feature::Hole {
                name: unique(named(d, "PCBHole", place)),
                position: ends[0].map(num),
                direction: normal.map(|c| num(-c)),
                diameter: String::new(),
                depth: None,
                form: "simple",
                sizes: Vec::new(),
            });
            continue;
        }
        if design.group(f) == HOLE {
            let me = |what: &str| format!("the hole {} (object {f}) {what}", named(d, "Hole", place));
            let Some(h) = hole_record(&design, f) else {
                return Err(refusal("hole-layout", &format!("class version {}", design.class_version(f)), me("has a layout that is not read")));
            };
            let thread = h.thread.map(|id| (design.class_version(id), Some(id).filter(|&id| design.group(id) == THREAD).and_then(|id| thread_record(design, id))));
            let tapped = tapped_bore(h.tap, thread.as_ref().map(|(v, t)| (*v, t.as_ref()))).map_err(|(what, why)| refusal("hole-tapped", &what, me(why)))?;
            // proved only where the stored point has its distances from the edges already
            let set = h.flags[..2] == [1, 1];
            let not_known = || refusal("hole-kind", "a setting not known", me("has a setting that is not understood"));
            if !set && h.placement != 2 {
                return Err(not_known());
            }
            let size = |item: Option<u64>, role: &str| by_item.get(&item?).copied().filter(|p| p.role == role && p.value.is_finite() && p.value > 1e-8);
            let Some(diameter) = size(h.diameter, "HoleDiameter") else {
                return Err(refusal("hole-size", "diameter", me("has a diameter that is not read")));
            };
            let depth = match h.depth {
                None => None,
                Some(item) => match size(Some(item), "HoleDepth") {
                    Some(depth) => Some(depth),
                    None => return Err(refusal("hole-extent", "depth not read", me("has a depth that is not read"))),
                },
            };
            let Some(tip) = size(h.tip, "TipAngle") else {
                return Err(refusal("hole-size", "tip angle", me("has a tip angle that is not read")));
            };
            let mut sizes: Vec<(&'static str, &Parameter)> = Vec::new();
            let form = match h.shape {
                0 => "simple",
                1 => match (size(h.counterbore[1], "CBDiameter"), size(h.counterbore[0], "CBDepth")) {
                    (Some(wide), Some(deep)) => {
                        sizes.extend([("cb_diameter", wide), ("cb_depth", deep)]);
                        "counterbore"
                    }
                    _ => return Err(refusal("hole-size", "counterbore", me("has a counterbore whose sizes are not read"))),
                },
                _ => match (size(h.countersink[1], "CSDiameter"), size(h.countersink[0], "CSAngle")) {
                    (Some(wide), Some(angle)) if angle.value < PI - 1e-9 => {
                        sizes.extend([("cs_diameter", wide), ("cs_angle", angle)]);
                        "countersink"
                    }
                    _ => return Err(refusal("hole-size", "countersink", me("has a countersink whose sizes are not read"))),
                },
            };
            // the wall the file keeps of it runs past its depth: it goes through all
            let past = depth.is_some_and(|depth| {
                let way = h.plane.and_then(|plane| hole_normal(design, plane)).map(|n| if h.along { n } else { n.map(|c| -c) });
                let radius = tapped.unwrap_or(diameter.value) * MM / 2.0;
                way.is_some_and(|way| {
                    h.points.iter().all(|t| {
                        let from = hole_point(design, *t).map(|(p, _)| p.map(|c| c * MM));
                        from.is_some_and(|from| shared.stored.get_or_init(|| (shared.faces)()).iter().any(|face| runs_past(face, from, way, radius, depth.value * MM)))
                    })
                })
            });
            if past {
                holes_past += 1;
            }
            let depth = depth.filter(|_| !past);
            // a hole shallower than its countersink is the whole cone, with a flat end
            let cone = match (depth, &sizes[..]) {
                (Some(depth), [("cs_diameter", wide), (_, angle)]) => Some(cone_depth(wide.value, tapped.unwrap_or(diameter.value), angle.value)).filter(|cone| depth.value < cone - 1e-7),
                _ => None,
            };
            let depth = if cone.is_some() { None } else { depth };
            // a drill point below 180 degrees ends a hole that has a depth
            let pointed = depth.is_some() && tip.value < PI - 1e-9;
            if pointed {
                sizes.push(("tip_angle", tip));
            }
            let form = if pointed && form == "simple" { "drilled" } else { form };
            let Some(normal) = h.plane.and_then(|plane| hole_normal(&design, plane)) else {
                return Err(refusal("hole-position", "plane not read", me("has a plane that is not read")));
            };
            let mut points: Vec<[f64; 3]> = Vec::new();
            for &t in &h.points {
                match hole_point(&design, t) {
                    Some((point, 6 | 10 | 17)) => points.push(point),
                    Some((_, number)) => return Err(refusal("hole-position", "point of another kind", me(&format!("stands at a point of a kind that is not understood ({number})")))),
                    None => return Err(refusal("hole-position", "point not read", me("has a point that is not read"))),
                }
            }
            match h.placement {
                0 => {}
                1 => {
                    // the second reference says no other place, but where along the axis at most
                    let same = h.second.is_none_or(|t| hole_point(&design, t).is_some_and(|(second, _)| on_axis(points[0], second, normal)));
                    if points.len() != 1 || !same {
                        return Err(refusal("hole-position", "second reference", me("is placed by a second reference that is not its point")));
                    }
                }
                _ => {
                    let distance = |k: usize| by_item.get(&h.distances[k]?).copied().filter(|p| p.role == ["RefDim1", "RefDim2"][k] && p.value.is_finite());
                    let named = [0, 1].map(|k| h.edges[k].is_some() || h.distances[k].is_some());
                    let stands = |k: usize| matches!((h.edges[k], distance(k)), (Some(holder), Some(d)) if stands_off(&design, shared, points[0], normal, holder, d.value));
                    if points.len() != 1 || !named[0] || !(stands(0) && (!named[1] || stands(1))) {
                        if !set {
                            return Err(not_known());
                        }
                        let edge = |k: usize| h.edges[k].and_then(|holder| straight_edge(&design, holder));
                        let (Some(e0), Some(e1), Some(d0), Some(d1), 1) = (edge(0), edge(1), distance(0), distance(1), points.len()) else {
                            return Err(refusal("hole-position", "distances from edges", me("is placed by distances from edges that are not two straight edges with a distance each")));
                        };
                        let Some(point) = from_edges(points[0], normal, [e0, e1], [d0.value, d1.value]) else {
                            return Err(refusal("hole-position", "distances from edges", me("is placed by distances from two edges that give no one place")));
                        };
                        points[0] = point;
                    }
                }
            }
            for p in Some(diameter).filter(|_| tapped.is_none()).into_iter().chain(depth).chain(sizes.iter().map(|s| s.1)) {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            for point in points {
                let at = out.features.len();
                if tapped.is_none() {
                    hole_sizes.push((at, "diameter", diameter));
                }
                hole_sizes.extend(depth.map(|p| (at, "depth", p)));
                hole_sizes.extend(sizes.iter().map(|(key, p)| (at, *key, *p)));
                out.features.push(Feature::Hole {
                    name: unique(named(d, "Hole", place)),
                    position: point.map(|c| num(c * MM)),
                    direction: normal.map(|c| num(if h.along { c } else { -c })),
                    diameter: tapped.map_or(String::new(), |minor| format!("{} mm", num(minor * MM))),
                    depth: cone.map(|cone| format!("{} mm", num(cone * MM))),
                    form,
                    sizes: Vec::new(),
                });
            }
            // its thread is a feature of the timeline too, and written there
            if tapped.is_some() {
                tapped_holes += 1;
                if !h.thread.is_some_and(|t| list.contains(&t)) {
                    threads_left += 1;
                    thread_left.get_or_insert_with(|| format!("{}: the thread is not in the timeline", named(d, "Hole", place)));
                }
            }
            continue;
        }
        if matches!(design.group(f), BOX | CYLINDER) {
            let is_box = design.group(f) == BOX;
            let (kind, word, own) = if is_box { ("Box", "box", "box-record") } else { ("Cylinder", "cylinder", "cylinder-record") };
            let me = |what: &str| format!("the {word} {} (object {f}) {what}", named(d, kind, place));
            let Some(record) = primitive_record(design, f) else {
                return Err(refusal(own, &format!("class version {}", design.class_version(f)), me("has a record that is not read")));
            };
            let operation = match record.operation {
                4 => "new_body",
                1 => "join",
                2 => "cut",
                _ => return Err(refusal("primitive-operation", word, me("has an operation whose meaning is not proved"))),
            };
            // without a plane it was drawn on (Fusion Electronics makes such), its own place is
            // in the component's coordinates
            let Some(plane) = record.placement.map_or(Some(IDENTITY), |on| placement(design, on)) else {
                return Err(refusal("primitive-place", "no transform", me("stands on a plane whose component is not told")));
            };
            let Some((at, axes)) = primitive_frame(&plane, &record.matrix.unwrap_or(IDENTITY)) else {
                return Err(refusal("primitive-place", "no right-handed frame", me("stands in a frame that is not read")));
            };
            let roles: &[&str] = if is_box { &["DistanceX", "DistanceY", "DistanceZ", "OffsetDistanceX", "OffsetDistanceY"] } else { &["Diameter", "Height"] };
            let mut sizes: Vec<&Parameter> = Vec::with_capacity(roles.len());
            for (item, role) in record.items.iter().zip(roles) {
                match item.and_then(|i| by_item.get(&i).copied()).filter(|p| p.role == *role && p.value.is_finite()) {
                    Some(p) => sizes.push(p),
                    None => return Err(refusal("primitive-size", &format!("{role} not read"), me(&format!("has no parameter {role} that is read")))),
                }
            }
            let shifts = sizes.split_off(if is_box { 3 } else { 2 });
            // the last size runs along the plane's normal, a negative one against it
            for (k, p) in sizes.iter().enumerate() {
                if p.value.abs() * MM < 1e-7 {
                    return Err(refusal("primitive-size", &format!("{} is zero", p.role), me(&format!("has a {} of zero", p.role))));
                }
                if p.value < 0.0 && k + 1 < sizes.len() {
                    return Err(refusal("primitive-size", &format!("{} is negative", p.role), me(&format!("has a negative {}, whose side is not proved", p.role))));
                }
            }
            // an offset of a plain zero is the corner itself
            let follows = |p: &Parameter| words(&p.expression).iter().any(|w| all.iter().any(|u| u.item.is_none() && u.name == *w));
            let offsets: Vec<(usize, &Parameter)> = shifts.iter().copied().enumerate().filter(|(_, p)| p.value.abs() > 1e-12 || follows(p)).collect();
            zero_offsets += shifts.len() - offsets.len();
            let along = if is_box { along_axes(&axes) } else { Some([(0, false); 3]) };
            if along.is_none() && !offsets.is_empty() {
                return Err(refusal("primitive-place", "a turned box with offsets", me("is turned against the component's axes and has offsets")));
            }
            for p in sizes.iter().copied().chain(offsets.iter().map(|o| o.1)) {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            let name = unique(named(d, kind, place));
            if along.is_none() {
                out.features.push(Feature::Sketch { name: unique(format!("{name} (base)")), plane: Some([at.map(num), axes[0].map(num), axes[1].map(num)]), sketch: Value::Null });
            }
            let standing = out.features.len();
            if operation == "new_body" {
                makers.insert(f, standing);
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.acted(design, f, false, &mut out.features);
            primitives.push(Standing { place: standing, outline: along.is_none(), offsets, along: along.unwrap_or_default(), sizes });
            out.features.push(match along {
                None => Feature::Extrude {
                    name, sketch: standing - 1, points: Vec::new(), distance: String::new(), positive: true, operation,
                    symmetric: None, all: false, offset: None, from: None, face: false, bodies, more: Sides::default(),
                },
                Some(_) => Feature::Primitive { name, at: at.map(|c| json!(num(c))), axis: (!is_box).then(|| axes[2].map(num)), sizes: Vec::new(), operation, bodies },
            });
            continue;
        }
        if design.group(f) == REVOLVE {
            let me = |what: &str| format!("the revolve {} (object {f}) {what}", named(d, "Revolve", place));
            let Some(header) = revolve_header(&design, f) else {
                return Err(refusal("revolve-header", &format!("class version {}", design.class_version(f)), me("has a header that is not read")));
            };
            let operation = match header.operation {
                4 => "new_body",
                1 => "join",
                2 => "cut",
                3 => "intersect",
                _ => return Err(refusal("revolve-operation", "", me("has an operation that is not known"))),
            };
            if header.other {
                return Err(refusal("revolve-extent", "to an object", me("has an extent that is not an angle")));
            }
            let angle_of = |item: Option<u64>, role: &str| item.and_then(|item| by_item.get(&item).copied()).filter(|p| p.role == role && p.value.is_finite());
            let not_read = || refusal("revolve-extent", "angle not read", me("has an angle that is not read"));
            let angle = angle_of(header.along, "AlongAngle").ok_or_else(not_read)?;
            let against = angle_of(header.against, "AgainstAngle");
            if header.against.is_some() && against.is_none() {
                return Err(not_read());
            }
            let turn = turn(&header.settings, angle.value, against.map(|p| p.value)).map_err(|(code, what, why)| refusal(code, what, me(why)))?;
            // the second side's angle, where it says more than the first's
            let against = against.filter(|_| turn == Turn::Two);
            let Some(axis) = header.axis else {
                return Err(refusal("revolve-axis", "no axis", me("has no axis")));
            };
            let (mut start, mut vector) = axis_line(design, axis, &|| shared.stored.get_or_init(|| (shared.faces)()).as_slice()).map_err(|(what, why)| refusal("revolve-axis", what, me(why)))?;
            if let Some(t) = transform(design, axis) {
                (start, vector) = (carried(&t, start), turned(&t, vector));
            }
            let length = dot(vector, vector).sqrt();
            if length * MM < 1e-7 {
                return Err(refusal("revolve-axis", "axis without length", me("has an axis without length")));
            }
            let direction = vector.map(|c| c / length);
            // its profile: holder -> selection -> pieces, of one sketch earlier in the list
            let mut found: Vec<(u64, u64)> = Vec::new();
            for s in header.profiles.iter().flat_map(|p| design.refs_of(*p, SELECTION)) {
                let Some(sketch) = selection_sketch(design.bytes(s)) else {
                    return Err(refusal("profile-sketch", "sketch not named", me("has a profile whose sketch is not named")));
                };
                found.extend(design.refs_of(s, PIECES).into_iter().map(|q| (sketch, q)));
            }
            let Some(&(object, _)) = found.first() else {
                let held = |group: &str| header.profiles.iter().any(|h| !design.refs_of(*h, group).is_empty());
                return Err(if held(FACES_PROFILE) {
                    refusal("profile-faces", "a revolve's", me("has a face as its profile"))
                } else if held(PLANE_SELECTION) {
                    refusal("profile-sketch", "single sketch curves", me("has single sketch curves as its profile, which bound no region"))
                } else {
                    refusal("profile-sketch", "no profile", me("has no profile of sketch curves"))
                });
            };
            if found.iter().any(|x| x.0 != object) {
                return Err(refusal("profile-sketch", "of several sketches", me("has a profile of several sketches")));
            }
            let Some(sketch) = sketches.get(&object) else {
                let (what, why) = sketch_missing(design, shared, component, object);
                return Err(refusal("profile-sketch", what, me(&format!("has a profile of the sketch {object}, which {why}"))));
            };
            // SolidCraft takes an axis in the sketch's plane
            let from = [0, 1, 2].map(|k| start[k] * MM - sketch.origin[k]);
            if dot(direction, sketch.normal).abs() > 1e-7 || dot(from, sketch.normal).abs() > 1e-6 {
                return Err(refusal("revolve-axis", "not in the sketch's plane", me("has an axis that does not lie in its sketch's plane")));
            }
            let mut points: Vec<V2> = Vec::new();
            for (_, q) in &found {
                let named = |mut r: Refusal| {
                    r.message = me(&format!("has a profile that is not read: {}", r.message));
                    r
                };
                for p in profile(&design, *q, sketch).map_err(named)? {
                    if !points.iter().any(|o| near(*o, p, 1e-6)) {
                        points.push(p);
                    }
                }
            }
            for p in std::iter::once(angle).chain(against) {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            angles.push((out.features.len(), angle, against));
            if operation == "new_body" {
                makers.insert(f, out.features.len());
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.acted(design, f, false, &mut out.features);
            out.features.push(Feature::Revolve {
                name: unique(named(d, "Revolve", place)),
                sketch: sketch.place,
                points,
                origin: start.map(|c| num(c * MM)),
                direction: direction.map(num),
                angle: String::new(),
                symmetric: turn == Turn::Symmetric,
                angle2: None,
                operation,
                bodies,
            });
            continue;
        }
        if design.group(f) == SWEEP {
            let me = |what: &str| format!("the sweep {} (object {f}) {what}", named(d, "Sweep", place));
            let Some(header) = sweep_header(&design, f) else {
                return Err(refusal("sweep-header", &format!("class version {}", design.class_version(f)), me("has a header that is not read")));
            };
            let operation = match header.operation {
                4 => "new_body",
                1 => "join",
                // a cut: no stored solid has shown one yet
                2 => return Err(refusal("sweep-operation", "cut", me("cuts, which is not read yet"))),
                _ => return Err(refusal("sweep-operation", "", me("has an operation that is not known"))),
            };
            match (header.surface, header.rail, header.kind) {
                (Some(_), ..) | (.., 5) => return Err(refusal("sweep-guide", "guide surface", me("follows a guide surface"))),
                (_, Some(_), _) | (.., 3) => return Err(refusal("sweep-guide", "guide rail", me("follows a guide rail"))),
                (.., 2) => {}
                (.., 1) => return Err(refusal("sweep-kind", "parallel to itself", me("holds its profile parallel to itself, which is not read yet"))),
                (.., kind) => return Err(refusal("sweep-kind", &format!("kind {kind}"), me("is of a kind that is not read"))),
            }
            let bytes = |b: [u8; 3]| format!("{:02x} {:02x} {:02x}", b[0], b[1], b[2]);
            match header.solid {
                [1, 1, 1] => {}
                [0, 1, 1] => return Err(refusal("sweep-surface", "", me("makes a surface"))),
                b => return Err(refusal("sweep-flags", &bytes(b), me("has flags that are not read"))),
            }
            match header.flags {
                [1, 0, 0] => {}
                [0, 0, 0] => return Err(refusal("sweep-orientation", "", me("holds its profile in a way that is not read"))),
                b => return Err(refusal("sweep-flags", &bytes(b), me("has flags that are not read"))),
            }
            // its numbers: none may turn or narrow the profile, and it runs the whole path
            let value = |item: Option<u64>, role: &str| match item {
                None => Ok(None),
                Some(item) => by_item.get(&item).copied().filter(|p| p.role == role && p.value.is_finite()).map(|p| Some(p.value)).ok_or(()),
            };
            for (item, role, code, what) in [(header.others[2], "TaperAngle", "sweep-taper", "has a taper angle"), (header.others[3], "TwistAngle", "sweep-twist", "has a twist angle")] {
                match value(item, role) {
                    Ok(None) => {}
                    Ok(Some(v)) if v.abs() <= 1e-9 => {}
                    Ok(Some(_)) => return Err(refusal(code, "", me(what))),
                    Err(()) => return Err(refusal(code, "not read", me(&format!("{what} that is not read")))),
                }
            }
            let (Ok(Some(against)), Ok(Some(along))) = (value(header.against, "AgainstDistance"), value(header.along, "AlongDistance")) else {
                return Err(refusal("sweep-extent", "distances not read", me("has distances along its path that are not read")));
            };
            sweep_parameters += header.against.iter().chain(&header.along).chain(header.others.iter().flatten()).filter(|i| by_item.contains_key(i)).count();
            // its profile: holder -> selection -> pieces, of one sketch earlier in the list
            let mut found: Vec<(u64, u64)> = Vec::new();
            for s in header.profiles.iter().flat_map(|p| design.refs_of(*p, SELECTION)) {
                let Some(sketch) = selection_sketch(design.bytes(s)) else {
                    return Err(refusal("profile-sketch", "sketch not named", me("has a profile whose sketch is not named")));
                };
                found.extend(design.refs_of(s, PIECES).into_iter().map(|q| (sketch, q)));
            }
            let Some(&(object, _)) = found.first() else {
                let held = |group: &str| header.profiles.iter().any(|h| !design.refs_of(*h, group).is_empty());
                return Err(if held(FACES_PROFILE) {
                    refusal("profile-faces", "a sweep's", me("has a face as its profile"))
                } else if held(PLANE_SELECTION) {
                    refusal("profile-sketch", "single sketch curves", me("has single sketch curves as its profile, which bound no region"))
                } else {
                    refusal("profile-sketch", "no profile", me("has no profile of sketch curves"))
                });
            };
            if found.iter().any(|x| x.0 != object) {
                return Err(refusal("profile-sketch", "of several sketches", me("has a profile of several sketches")));
            }
            let Some(path) = header.path else {
                return Err(refusal("sweep-path", "no path", me("has no path")));
            };
            // a sketch a holder takes from a component that stood elsewhere is not placed for a sweep
            if header.profiles.iter().chain([&path]).any(|h| transform(design, *h).is_some_and(|t| !alike(&t, &IDENTITY))) {
                return Err(refusal("profile-sketch", "a sweep's, of a component that stood elsewhere", me("has a profile or a path of a component that stood elsewhere")));
            }
            let Some(sketch) = sketches.get(&object) else {
                let (what, why) = sketch_missing(design, shared, component, object);
                return Err(refusal("profile-sketch", what, me(&format!("has a profile of the sketch {object}, which {why}"))));
            };
            let pieces: Vec<u64> = found.iter().map(|x| x.1).collect();
            let sketch = sketch.at_height_of(design, &pieces);
            let mut points: Vec<V2> = Vec::new();
            for q in &pieces {
                let named = |mut r: Refusal| {
                    r.message = me(&format!("has a profile that is not read: {}", r.message));
                    r
                };
                for p in profile(&design, *q, sketch).map_err(named)? {
                    if !points.iter().any(|o| near(*o, p, 1e-6)) {
                        points.push(p);
                    }
                }
            }
            // its path: a part of one edge of a body, drawn as an arc in a sketch of its own
            if path_of_edges(design, path) {
                let edge = path_edge(design, shared, component, path).map_err(|(what, why)| refusal("sweep-path", what, me(why)))?;
                let ([centre, x, y], radius, from, turn) = edge_run(edge, sketch.origin, sketch.normal, against, along).map_err(|(code, what, why)| refusal(code, what, me(why)))?;
                let name = unique(named(d, "Sweep", place));
                let arc = Curve { object: 0, primary: None, secondary: None, piece: Piece::Arc { c: [0.0, 0.0], r: radius, from, sweep: turn }, ellipse: None, elliptic: false, height: 0.0 };
                out.features.push(Feature::Sketch { name: unique(format!("{name} (path)")), plane: Some([centre, x, y].map(|v| v.map(num))), sketch: tables(&[arc]) });
                let drawn = out.features.len() - 1;
                let ids = curve_ids(&out.features[drawn]);
                sweep_edges += 1;
                if operation == "new_body" {
                    makers.insert(f, out.features.len());
                }
                let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
                let bodies = known.acted(design, f, false, &mut out.features);
                out.features.push(Feature::Sweep { name, sketches: [sketch.place, drawn], points, path: ids, operation, bodies });
                continue;
            }
            // its path: curves of one sketch, each named once
            let picks = path_picks(design, path).map_err(|(what, why)| refusal("sweep-path", what, me(why)))?;
            let along_sketch = picks[0].0;
            if picks.iter().any(|x| x.0 != along_sketch) {
                return Err(refusal("sweep-path", "of several sketches", me("has a path of several sketches")));
            }
            let Some(path_sketch) = sketches.get(&along_sketch) else {
                let (what, why) = sketch_missing(design, shared, component, along_sketch);
                return Err(refusal("sweep-path", what, me(&format!("has a path of the sketch {along_sketch}, which {why}"))));
            };
            let levels: Vec<&Sketch> = std::iter::once(path_sketch).chain(&path_sketch.others).collect();
            let Some(path_sketch) = levels.iter().copied().find(|s| picks.iter().all(|x| s.holds(x.1))) else {
                let what = if levels.iter().any(|s| picks.iter().any(|x| s.holds(x.1))) { "at several heights of its sketch" } else { "curve not in its sketch's plane" };
                return Err(refusal("sweep-path", what, me("has a path that does not lie in one plane parallel to its sketch's")));
            };
            let ids = curve_ids(&out.features[path_sketch.place]);
            if ids.len() != path_sketch.curves.len() {
                return Err(refusal("sweep-path", "sketch not as written", me("has a path whose sketch is not the one written")));
            }
            let mut places: Vec<usize> = Vec::with_capacity(picks.len());
            for (_, number) in &picks {
                let mut named = path_sketch.curves.iter().enumerate().filter(|(_, c)| c.primary == Some(*number));
                match (named.next(), named.next()) {
                    (Some((k, _)), None) if !places.contains(&k) => places.push(k),
                    _ => return Err(refusal("sweep-path", "curve named twice", me("has a path with a curve that is not told from another"))),
                }
            }
            let run: Vec<&Curve> = places.iter().map(|k| &path_sketch.curves[*k]).collect();
            let ends = open_ends(&run);
            let spot = |p: V2| match &out.features[path_sketch.place] {
                Feature::Sketch { plane: Some([o, x, y]), .. } => [0, 1, 2].map(|k| o[k] + x[k] * p[0] + y[k] * p[1]),
                _ => [p[0], p[1], 0.0],
            };
            let at_end = ends.iter().any(|p| dot([0, 1, 2].map(|k| spot(*p)[k] - sketch.origin[k]), sketch.normal).abs() <= 1e-6);
            whole_path(against, along, ends.is_empty(), at_end).map_err(|what| refusal("sweep-extent", what, me("runs its path in a way that is not read")))?;
            if operation == "new_body" {
                makers.insert(f, out.features.len());
            }
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.acted(design, f, false, &mut out.features);
            out.features.push(Feature::Sweep {
                name: unique(named(d, "Sweep", place)),
                sketches: [sketch.place, path_sketch.place],
                points,
                path: places.into_iter().map(|k| ids[k].clone()).collect(),
                operation,
                bodies,
            });
            continue;
        }
        let me = |what: &str| format!("the extrude {} (object {f}) {what}", named(d, "Extrude", place));
        let Some(header) = extrude_header(&design, f) else {
            return Err(refusal("extrude-header", "", me("has a header that is not read")));
        };
        let direction = header.direction;
        let operation = match header.operation {
            4 => "new_body",
            1 => "join",
            2 => "cut",
            _ => return Err(refusal("extrude-operation", "", me("has the operation 3, whose meaning is not proved"))),
        };
        // the planes of the faces it starts from and goes to
        let from = match header.start {
            2 => Some(held_goal(design, shared, component, header.start_object).map_err(|(what, why)| refusal("extrude-start", &format!("from an object: {what}"), me(&format!("starts from an object and {why}"))))?),
            _ => None,
        };
        let no_end = |(what, why): (&str, &str)| refusal("extrude-extent", &format!("to an object: {what}"), me(&format!("goes to an object and {why}")));
        let goes = |object: Option<u64>| held_goal(design, shared, component, object).map_err(no_end);
        // the only side may end on a face that is not flat
        let (to, curved) = match header.extent {
            2 => match held_goal(design, shared, component, header.to_object) {
                Err(("face not planar", _)) if header.sides == 1 => (None, true),
                found => (Some(found.map_err(no_end)?), false),
            },
            _ => (None, false),
        };
        let second_to = if header.sides == 2 && header.second_extent == Some(2) { Some(goes(header.second_object)?) } else { None };
        if header.sides == 3 && to.is_some() {
            return Err(refusal("extrude-sides", "symmetric to an object", me("is symmetric and goes to an object")));
        }
        // how far from the faces it goes to it ends, along their outward normals, mm
        let beside = |goal: Option<Goal>, item: Option<Option<u64>>, role: &str| match (goal, item) {
            (None, _) | (_, Some(None)) => Ok(0.0),
            (Some(goal), item) => match item.flatten().and_then(|i| by_item.get(&i)).filter(|p| p.role == role) {
                Some(p) if goal.outward() || p.value.abs() * MM < 1e-7 => Ok(p.value * MM),
                Some(_) => Err(refusal("extrude-extent", "to an object: with an offset, face not kept as picked", me("ends at an offset from a face the design keeps no copy of as it was picked"))),
                None => Err(refusal("extrude-extent", "to an object: offset not read", me("goes to an object and its offset from it is not read"))),
            },
        };
        let past = beside(to, header.to_offset, "Side1Offset")?;
        let second_past = beside(second_to, header.measure.map(|_| header.second_offset), "Side2Offset")?;
        // a face in another of its holders than those of its start and its extents is its profile
        let ends = [header.start_object, header.to_object, header.second_object];
        let holders: Vec<u64> = design.refs_of(f, PROFILE).into_iter().filter(|h| !ends.contains(&Some(*h))).collect();
        let picked: Vec<u64> = holders.iter().flat_map(|h| design.refs_of(*h, FACES_PROFILE)).collect();
        // each parameter where the header names its item, with the role of that place
        let at = |item: Option<u64>, role: &str| match item {
            None => Ok(None),
            Some(item) => match by_item.get(&item).copied().filter(|p| p.role == role) {
                Some(p) => Ok(Some(p)),
                None => Err(refusal("extrude-extent", "parameters", me(&format!("has no parameter {role} that is read where its header names one")))),
            },
        };
        let offset = at(header.offset, "ProfileOffset")?;
        let distance = at(header.along, "AlongDistance")?;
        let taper = at(header.taper, "TaperAngle")?;
        let all = header.extent == 4;
        let second = match header.sides {
            2 => header.against,
            // a symmetric one names its distance a second time or leaves that place empty
            3 if !all => header.against.and(header.along),
            _ => None,
        };
        if offset.is_some() != (header.start == 1 || header.start == 2) || distance.is_some() != (header.extent == 1) || (header.against_direction && header.sides != 2 && !((all || to.is_some() || curved) && header.sides == 1)) || header.against != second || taper.is_none() {
            return Err(refusal("extrude-extent", "parameters", me("has other parameters than its start and its extent ask for")));
        }
        // a thin extrude: a wall along single curves of one sketch
        let wall = match header.thin {
            None => None,
            Some(thin) => {
                let no = |what: &str, why: &str| refusal("extrude-thin", what, me(&format!("is thin and {why}")));
                if !picked.is_empty() || holders.iter().any(|h| !design.refs_of(*h, SELECTION).is_empty() || !design.refs_of(*h, TEXT_SELECTION).is_empty()) {
                    return Err(no("not of single sketch curves", "its profile is not single sketch curves"));
                }
                let (sketch, chains) = thin_curves(design, &holders).map_err(|(what, why)| no(what, why))?;
                let side = match thin.0 {
                    0 => Some("inside"),
                    1 => None,
                    2 => Some("outside"),
                    _ => return Err(no("wall place not read", "the place of its wall by its curves is not read")),
                };
                let Some(thickness) = at(thin.1, "Side1WallThickness")?.filter(|t| t.value * MM > 1e-7) else {
                    return Err(no("no thickness", "has no thickness"));
                };
                if thin.2.is_some() {
                    return Err(no("two thicknesses", "has two thicknesses"));
                }
                Some((sketch, chains, side, thickness))
            }
        };
        let more = more_sides(&header, at, me)?;
        if wall.is_some() && more.values.iter().any(|v| v.0.starts_with("taper")) {
            return Err(refusal("extrude-thin", "with a taper angle", me("is thin and has a taper angle")));
        }
        // a start at an offset from a face: along the face's outward normal
        let (offset, from_past) = match (offset, from) {
            (Some(o), Some(goal)) if !goal.outward() && o.value.abs() * MM > 1e-7 => return Err(refusal("extrude-start", "from an object: with an offset, face not kept as picked", me("starts at an offset from a face the design keeps no copy of as it was picked"))),
            (o, Some(_)) => (None, o.map_or(0.0, |o| o.value * MM)),
            (o, None) => (o, 0.0),
        };
        if !more.two && distance.is_some_and(|d| d.value.abs() * MM < 1e-7) {
            return Err(refusal("extrude-extent", "no length", me("has no length")));
        }
        let symmetric = match (header.sides, all, header.measure) {
            (3, true, _) => Some(false),
            (3, false, Some(1)) => Some(false),
            (3, false, Some(2)) => Some(true),
            (3, false, _) => return Err(refusal("extrude-sides", "symmetric", me("is symmetric and does not say whether its distance is the whole length or each side's"))),
            _ => None,
        };
        // a profile that is a face (docs/fusion/MAPPING.md "History", "An extrude of a face")
        let (mut plain, mut beside): (Option<(Vec<[f64; 3]>, [f64; 3])>, Option<(Vec<[f64; 3]>, [f64; 3])>) = (None, None);
        if !picked.is_empty() {
            let no = |what: &str, why: &str| refusal("profile-faces", what, me(&format!("has a profile that {why}")));
            if holders.iter().any(|h| !design.refs_of(*h, TEXT_SELECTION).is_empty()) {
                return Err(no("faces and a sketch text", "is faces and a sketch text"));
            }
            if holders.iter().any(|h| !design.refs_of(*h, PLANE_SELECTION).is_empty()) {
                return Err(no("faces and single sketch curves", "is faces and single sketch curves"));
            }
            let (points, normal) = match picked[..] {
                [selection] => picked_face(design, shared, component, selection).map(|(point, normal)| (vec![point], normal)),
                _ => picked_faces(design, shared, component, &picked),
            }
            .map_err(|(what, why)| no(what, why))?;
            // faces beside regions of a sketch: extruded as those are, in front of them (below)
            if holders.iter().any(|h| !design.refs_of(*h, SELECTION).is_empty()) {
                if !["join", "cut"].contains(&operation) {
                    return Err(no("faces and sketch curves, neither a join nor a cut", "is faces and sketch curves and is neither a join nor a cut"));
                }
                beside = Some((points, normal));
            } else {
                plain = Some((points, normal));
            }
        }
        if let Some((points, normal)) = plain {
            let no = |what: &str, why: &str| refusal("profile-faces", what, me(&format!("has a profile that {why}")));
            // by a distance along the outward normal, whatever the header's direction is
            let along = if all { dot(direction, normal) } else { 1.0 };
            if (along.abs() - 1.0).abs() > 1e-9 {
                return Err(no("not along the face's normal", "is a face and does not run along its normal"));
            }
            // an end on a face that is not flat is a sketch profile's only
            if curved {
                return Err(no_end(("face not planar", "names a face that is not planar")));
            }
            // a face or point it starts from or goes to: where its plane lies along the profile's
            // outward normal, as along a sketch's
            let level = |goal: Option<Goal>, past: f64, way: f64, code: &'static str, what: &str| match goal.map(|g| g.plane(normal, way)) {
                None => Ok(None),
                Some(HeldPlane { normal: n, .. }) if (dot(n, normal).abs() - 1.0).abs() > 1e-9 => Err(refusal(code, &format!("{what} an object: face not parallel to the profile"), me("starts from or goes to a face that is not parallel to the face that is its profile"))),
                Some(plane) => Ok(Some(plane.along(points[0], normal, past))),
            };
            let from = level(from, from_past, 1.0, "extrude-start", "from")?.map(|l| l.1);
            let start = from.or(offset.map(|o| o.value * MM)).unwrap_or(0.0);
            let end_at = |goal: Option<Goal>, past: f64, way: f64| -> Result<Option<f64>, Refusal> {
                let Some(end) = level(goal, past, way, "extrude-extent", "to")? else { return Ok(None) };
                // one of two sides may end where it starts
                if more.two && [end.0, end.1].iter().all(|e| (e - start).abs() < 1e-7) {
                    return Ok(Some(0.0));
                }
                reach(start, end).map(Some).map_err(|why| refusal("extrude-extent", "no length", me(why)))
            };
            let length = end_at(to, past, 1.0)?;
            let second_length = end_at(second_to, second_past, -1.0)?.map(|l| -l);
            let Some((length, second_length, two)) = sides_with_length(length, second_length, more.two && !more.tapered) else {
                return Err(refusal("extrude-extent", "no length", me("goes to the face it starts in")));
            };
            let two = two && more.two;
            if two && (length.is_some() || second_length.is_some()) {
                let value = |key: &str| more.values.iter().find(|v| v.0 == key).map(|v| v.1.value * MM);
                if let (Some(a), Some(b)) = (length.or(value("distance")), second_length.or(value("distance2"))) {
                    if (a + b).abs() < 1e-7 {
                        return Err(refusal("extrude-extent", "no length", me("has two sides that end in one plane")));
                    }
                    if more.tapered && a * b < 0.0 {
                        return Err(refusal("extrude-taper", "two sides that end on one side of the start", me("has a taper angle and two sides that end on one side of its start")));
                    }
                }
            }
            from_faces += usize::from(from.is_some());
            to_faces += usize::from(length.is_some() || second_length.is_some());
            for p in distance.into_iter().chain(offset).chain(more.values.iter().map(|v| v.1)) {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            let name = unique(named(d, "Extrude", place));
            out.features.push(Feature::Sketch { name: unique(format!("{name} (face)")), plane: Some(face_plane(points[0], normal).map(|v| v.map(num))), sketch: face_sketch(&points.iter().map(|p| p.map(num)).collect::<Vec<_>>()) });
            if let Some(distance) = distance.filter(|_| !more.two) {
                distances.push((out.features.len(), distance));
            }
            side_values.extend(more.values.iter().map(|(key, p)| (out.features.len(), *key, *p)));
            if let Some(offset) = offset {
                offsets.push((out.features.len(), offset));
            }
            if operation == "new_body" {
                makers.insert(f, out.features.len());
            }
            if let Some((into, used)) = took_in(design, f).filter(|_| operation == "join") {
                taken.push(Taken { into, used, at: out.features.len() });
            }
            // a start at a face: the plane through a point where no body is (as from a sketch)
            let point = aside(&out.features[out.features.len() - 1]).unwrap_or(points[0]);
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.acted(design, f, false, &mut out.features);
            out.features.push(Feature::Extrude {
                bodies,
                name,
                sketch: out.features.len() - 1,
                face: true,
                points: Vec::new(),
                distance: length.map_or(String::new(), |l| format!("{} mm", num(if two { l } else { l.abs() }))),
                from: from.map(|t| [0, 1, 2].map(|k| num(point[k] + t * normal[k]))),
                // along the outward normal; the face's place says the side of an extent to one
                positive: length.filter(|_| !two).unwrap_or(along * side(&header, two, distance.map(|d| d.value))) > 0.0,
                operation,
                symmetric,
                all,
                offset: None,
                more: Sides { second: second_length.map(|l| format!("{} mm", num(l))), second_all: more.second_all, ..Sides::default() },
            });
            continue;
        }
        // its profile: profile -> selection -> pieces, of one sketch earlier in the list
        let mut found: Vec<(u64, u64)> = Vec::new();
        for p in design.refs_of(f, PROFILE) {
            for s in design.refs_of(p, SELECTION) {
                let sketch = selection_sketch(design.bytes(s));
                for q in design.refs_of(s, PIECES) {
                    match sketch {
                        Some(sketch) => found.push((sketch, q)),
                        None => return Err(refusal("profile-sketch", "sketch not named", me("has a profile whose sketch is not named"))),
                    }
                }
            }
        }
        let Some(object) = wall.as_ref().map(|w| w.0).or(found.first().map(|x| x.0)) else {
            // what its holders name instead (FORMAT.md "Extrude", "Profiles that are no regions")
            let held = |group: &str| design.refs_of(f, PROFILE).iter().any(|h| !ends.contains(&Some(*h)) && !design.refs_of(*h, group).is_empty());
            return Err(if held(TEXT_SELECTION) {
                refusal("profile-sketch", "a sketch text", me("has a sketch text as its profile"))
            } else if held(PLANE_SELECTION) {
                refusal("profile-sketch", "single sketch curves", me("has single sketch curves as its profile, which bound no region"))
            } else {
                refusal("profile-sketch", "no profile", me("has no profile of sketch curves"))
            });
        };
        if holders.iter().any(|h| !design.refs_of(*h, TEXT_SELECTION).is_empty()) {
            return Err(refusal("profile-sketch", "a sketch text", me("has a sketch text beside sketch curves as its profile")));
        }
        // of several sketches: one extrude for each. What is cut or joined by them one after
        // the other is what they cut or join together
        let mut of: Vec<u64> = vec![object];
        of.extend(found.iter().map(|x| x.0).filter(|s| *s != object));
        let mut met = BTreeSet::new();
        of.retain(|s| met.insert(*s));
        if of.len() > 1 && !["join", "cut"].contains(&operation) {
            return Err(refusal("profile-sketch", "of several sketches, neither a join nor a cut", me("has a profile of several sketches and is neither a join nor a cut")));
        }
        let several = of.len() > 1 || beside.is_some();
        of_several += usize::from(of.len() > 1);
        beside_sketches += usize::from(beside.is_some());
        let mut first: Option<([f64; 3], [f64; 3])> = None;
        for object in of {
            let Some(sketch) = sketches.get(&object) else {
                let (what, why) = sketch_missing(design, shared, component, object);
                return Err(refusal("profile-sketch", what, me(&format!("has a profile of the sketch {object}, which {why}"))));
            };
            // at the height its curves have: there it starts
            let picked: Vec<u64> = found.iter().filter(|x| x.0 == object).map(|x| x.1).collect();
            let sketch = match &wall {
                // at the height all its curves have
                Some((_, chains, ..)) => std::iter::once(sketch).chain(&sketch.others).find(|s| chains.iter().flatten().all(|n| s.holds(*n))).unwrap_or(sketch),
                None => sketch.at_height_of(design, &picked),
            };
            let plane = (sketch.origin, sketch.normal);
            if !one_plane(*first.get_or_insert(plane), plane) {
                return Err(refusal("profile-sketch", "of several sketches, not in one plane", me("has a profile of several sketches that do not lie in one plane")));
            }
            let thin = match &wall {
                None => None,
                Some((_, chains, side, thickness)) => {
                    let ids = curve_ids(&out.features[sketch.place]);
                    let mut curves: Vec<String> = Vec::new();
                    for number in chains.iter().flatten() {
                        let named: Vec<usize> = (0..sketch.curves.len()).filter(|k| sketch.curves[*k].primary == Some(*number)).collect();
                        match named[..] {
                            [k] if ids.len() == sketch.curves.len() => curves.push(ids[k].clone()),
                            _ => return Err(refusal("extrude-thin", "sketch curve not read", me("is thin along a sketch curve that is not found in one plane of its sketch"))),
                        }
                    }
                    side_values.push((out.features.len(), "thickness", *thickness));
                    if !wanted.iter().any(|w| std::ptr::eq(*w, *thickness)) {
                        wanted.push(*thickness);
                    }
                    Some(Thin { curves, side: *side, thickness: String::new() })
                }
            };
            // the faces beside its regions: a sketch in this one's plane that projects them, and
            // an extrude of it in front that runs as this sketch's does
            let faces_at = match beside.take() {
                None => None,
                Some((at, outward)) => {
                    if (dot(outward, sketch.normal).abs() - 1.0).abs() > 1e-9 || dot([0, 1, 2].map(|k| at[0][k] - sketch.origin[k]), sketch.normal).abs() > 1e-6 {
                        return Err(refusal("profile-faces", "faces and sketch curves: not in one plane", me("has a profile of faces and sketch curves that do not lie in one plane")));
                    }
                    let name = unique(format!("{} (face)", named(d, "Extrude", place)));
                    out.features.push(Feature::Sketch { name, plane: Some(face_plane(at[0], sketch.normal).map(|v| v.map(num))), sketch: face_sketch(&at.iter().map(|p| p.map(num)).collect::<Vec<_>>()) });
                    out.features.push(Feature::Sketch { name: String::new(), plane: None, sketch: Value::Null });
                    Some(out.features.len() - 1)
                }
            };
            let mut points: Vec<V2> = Vec::new();
            for (_, q) in found.iter().filter(|x| x.0 == object) {
                let named = |mut r: Refusal| {
                    r.message = me(&format!("has a profile that is not read: {}", r.message));
                    r
                };
                for p in profile(&design, *q, sketch).map_err(named)? {
                    if !points.iter().any(|o| near(*o, p, 1e-6)) {
                        points.push(p);
                    }
                }
            }
            if let (4, Some(acts), [(_, q)]) = (header.operation, &header.acts, &found[..]) {
                let made = records.get(&f).filter(|r| r.len() > 1 && r.len() == acts.made.len() && r.iter().all(|r| acts.made.contains(r)));
                if let Some(ordered) = made.and_then(|_| told_apart(design, &acts.made, *q, sketch, &points)) {
                    records.insert(f, ordered);
                    told.insert(f);
                }
            }
            if pcb_holes && operation != "cut" {
                let loops: Result<Vec<_>, _> = picked.iter().map(|q| profile_loops(design, *q, sketch)).collect();
                outlines_made.push((sketch.place, loops?.concat()));
            }
            for p in distance.into_iter().chain(offset).chain(more.values.iter().map(|v| v.1)) {
                if !wanted.iter().any(|w| std::ptr::eq(*w, p)) {
                    wanted.push(p);
                }
            }
            if let Some(distance) = distance.filter(|_| !more.two) {
                distances.push((out.features.len(), distance));
            }
            side_values.extend(more.values.iter().map(|(key, p)| (out.features.len(), *key, *p)));
            if let Some(offset) = offset {
                offsets.push((out.features.len(), offset));
            }
            if operation == "new_body" {
                makers.insert(f, out.features.len());
            }
            // a face or point it starts from or goes to: where its plane lies along the sketch's
            // normal, and the place at the offset `past` from it, along the face's outward normal
            // or `way` along the sketch's
            let level = |goal: Option<Goal>, past: f64, way: f64, code: &'static str, what: &str| match goal.map(|g| g.plane(sketch.normal, way)) {
                None => Ok(None),
                Some(HeldPlane { normal: n, .. }) if (dot(n, sketch.normal).abs() - 1.0).abs() > 1e-9 => Err(refusal(code, &format!("{what} an object: face not parallel to the sketch"), me("starts from or goes to a face that is not parallel to its sketch"))),
                Some(plane) => Ok(Some(plane.along(sketch.origin, sketch.normal, past))),
            };
            let from = level(from, from_past, 1.0, "extrude-start", "from")?.map(|l| l.1);
            let start = from.or(offset.map(|o| o.value * MM)).unwrap_or(0.0);
            // the face itself where it is not flat or not parallel to the sketch
            let slanted = matches!(to, Some(Goal::Plane(HeldPlane { normal: n, outward: true, .. })) if header.sides == 1 && (dot(n, sketch.normal).abs() - 1.0).abs() > 1e-9);
            let to = to.filter(|_| !slanted);
            let onto = if curved || slanted {
                let way = sketch.normal.map(|c| c * side(&header, false, None));
                let (point, normal) = face_end(design, shared, component, header.to_object, [0, 1, 2].map(|k| sketch.origin[k] + start * sketch.normal[k]), way).map_err(no_end)?;
                // the offset counts along the face's outward normal
                let past = match header.to_offset {
                    Some(None) => 0.0,
                    item => {
                        let offset = item.flatten().and_then(|i| by_item.get(&i)).filter(|p| p.role == "Side1Offset").ok_or_else(|| no_end(("offset not read", "its offset from it is not read")))?.value * MM;
                        match normal.map(|n| dot(n, way)).filter(|c| c.abs() > 1e-6) {
                            _ if offset.abs() < 1e-7 => 0.0,
                            Some(c) => offset * c.signum(),
                            None => return Err(no_end(("with an offset, side of the face not told", "ends at an offset from a face whose outer side is not told"))),
                        }
                    }
                };
                Some(FaceEnd { point, past })
            } else {
                None
            };
            // the way along the normal from its start to its end at a face
            let end_at = |goal: Option<Goal>, past: f64, way: f64| -> Result<Option<f64>, Refusal> {
                let Some(end) = level(goal, past, way, "extrude-extent", "to")? else { return Ok(None) };
                // one of two sides may end where it starts
                if more.two && [end.0, end.1].iter().all(|e| (e - start).abs() < 1e-7) {
                    return Ok(Some(0.0));
                }
                reach(start, end).map(Some).map_err(|why| refusal("extrude-extent", "no length", me(why)))
            };
            let length = end_at(to, past, 1.0)?;
            // the second side counts against the normal
            let second_length = end_at(second_to, second_past, -1.0)?.map(|l| -l);
            let Some((length, second_length, two)) = sides_with_length(length, second_length, more.two && !more.tapered) else {
                return Err(refusal("extrude-extent", "no length", me("goes to the face it starts in")));
            };
            let two = two && more.two;
            if two && (length.is_some() || second_length.is_some()) {
                let value = |key: &str| more.values.iter().find(|v| v.0 == key).map(|v| v.1.value * MM);
                if let (Some(a), Some(b)) = (length.or(value("distance")), second_length.or(value("distance2"))) {
                    if (a + b).abs() < 1e-7 {
                        return Err(refusal("extrude-extent", "no length", me("has two sides that end in one plane")));
                    }
                    if more.tapered && a * b < 0.0 {
                        return Err(refusal("extrude-taper", "two sides that end on one side of the start", me("has a taper angle and two sides that end on one side of its start")));
                    }
                }
            }
            from_faces += usize::from(from.is_some());
            to_faces += usize::from(length.is_some() || second_length.is_some() || onto.is_some());
            // of several sketches it is several joins here: which of them takes a body in is
            // not known, so none can name the bodies
            if let Some((into, used)) = took_in(design, f).filter(|_| operation == "join" && !several) {
                taken.push(Taken { into, used, at: out.features.len() });
            }
            // a face starts the extrude in the plane through a point; where any body's face lies
            // SolidCraft takes that face's plane, so the point stands where no body is
            let point = aside(&out.features[sketch.place]).unwrap_or(sketch.origin);
            let known = Known { before: &list[..place], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &patterned, taken: &taken, told: &told };
            let bodies = known.acted(design, f, several, &mut out.features);
            out.features.push(Feature::Extrude {
                bodies,
                name: unique(named(d, "Extrude", place)),
                sketch: sketch.place,
                points,
                // of two sides with its sign, else the side is the direction's
                distance: length.map_or(String::new(), |l| format!("{} mm", num(if two { l } else { l.abs() }))),
                from: from.map(|t| [0, 1, 2].map(|k| num(point[k] + t * sketch.normal[k]))),
                // along the sketch's normal; the face's place says the side of an extent to one
                positive: length.filter(|_| !two).unwrap_or(side(&header, two, distance.map(|d| d.value))) > 0.0,
                operation,
                symmetric,
                all,
                offset: None,
                face: false,
                more: Sides { second: second_length.map(|l| format!("{} mm", num(l))), second_all: more.second_all, onto, thin, ..Sides::default() },
            });
            if let Some(at) = faces_at {
                // the same extent, of the faces: its values are written where the sketch's are
                let last = out.features.len() - 1;
                let mut of_faces = out.features[last].clone();
                if let Feature::Extrude { name, sketch, points, face, .. } = &mut of_faces {
                    (*name, *sketch, *face) = (unique(named(d, "Extrude", place)), at - 1, true);
                    points.clear();
                }
                out.features[at] = of_faces;
                let also: Vec<_> = distances.iter().filter(|x| x.0 == last).map(|x| (at, x.1)).collect();
                distances.extend(also);
                let also: Vec<_> = side_values.iter().filter(|x| x.0 == last).map(|x| (at, x.1, x.2)).collect();
                side_values.extend(also);
                let also: Vec<_> = offsets.iter().filter(|x| x.0 == last).map(|x| (at, x.1)).collect();
                offsets.extend(also);
            }
        }
    }
    remove_beside!(list.len());
    // reading on past a refusal: the feature stepped over may be the extrude
    let stepped = past.is_some_and(|p| !p.skip.is_empty() || !others.is_empty());
    if !stepped && !out.features.iter().any(|f| matches!(f, Feature::Extrude { .. } | Feature::Revolve { .. } | Feature::Sweep { .. } | Feature::Primitive { .. } | Feature::Base { .. })) {
        return Err(refusal("no-extrude", "", "the timeline holds no extrude".into()));
    }
    // in front the user parameters its parameters name, and those these name
    let mut users: Vec<&Parameter> = Vec::new();
    let mut ask: Vec<&Parameter> = wanted.clone();
    while let Some(p) = ask.pop() {
        for word in words(&p.expression) {
            if let Some(user) = all.iter().find(|u| u.item.is_none() && u.name == word).filter(|u| !users.iter().any(|x| std::ptr::eq(*x, *u))) {
                users.push(user);
                ask.push(user);
            }
        }
    }
    let user = |p: &Parameter| p.item.is_none() && (users.iter().any(|x| std::ptr::eq(*x, p)) || rest.is_some_and(|r| r.contains(p.name.as_str())));
    let features = wanted.len();
    let mut wanted: Vec<&Parameter> = all.iter().filter(|p| user(p)).chain(wanted).collect();
    wanted.dedup_by(|a, b| std::ptr::eq(*a, *b));
    out.users = wanted[..wanted.len() - features].iter().map(|p| p.name.clone()).collect();
    let (params, values) = parameters(&wanted, &mut out.losses);
    let written: BTreeSet<&str> = values.iter().map(|v| v.0.as_str()).collect();
    out.params = params;
    for (k, p) in distances {
        // an extrude's side says the sign: the length is the distance without it
        let length = match (written.contains(p.name.as_str()), p.value < 0.0) {
            (true, false) => p.name.clone(),
            (true, true) => format!("-{}", p.name),
            (false, _) => format!("{} mm", num(p.value.abs() * MM)),
        };
        match &mut out.features[k] {
            Feature::Extrude { distance, .. } => *distance = length,
            Feature::Fillet { radius, .. } => *radius = length,
            Feature::Chamfer { distance, .. } => *distance = length,
            Feature::Sketch { .. } | Feature::Revolve { .. } | Feature::Sweep { .. } | Feature::Primitive { .. } | Feature::Hole { .. } | Feature::Combine { .. } | Feature::Base { .. } | Feature::Tool { .. } | Feature::Move { .. } | Feature::Split { .. } | Feature::Mirror { .. } | Feature::Pattern { .. } | Feature::Circular { .. } | Feature::Offset { .. } | Feature::Shell { .. } | Feature::Thread { .. } | Feature::Coil { .. } | Feature::Remove { .. } | Feature::Delete { .. } | Feature::Draft { .. } => {}
        }
    }
    // with its sign: both programs count along the outward normal
    for (k, p) in face_moves {
        if let Feature::Offset { distance, .. } = &mut out.features[k] {
            *distance = if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        }
    }
    for (k, p) in walls {
        if let Feature::Shell { thickness, .. } = &mut out.features[k] {
            *thickness = if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        }
    }
    // SolidCraft turns a face's outward normal toward the pull, as Fusion toward the plane's
    for (k, p, flip) in tilts {
        if let Feature::Draft { angle, .. } = &mut out.features[k] {
            *angle = match (written.contains(p.name.as_str()), flip) {
                (true, false) => p.name.clone(),
                (true, true) => format!("-{}", p.name),
                (false, _) => format!("{} deg", num(p.value.to_degrees() * if flip { -1.0 } else { 1.0 })),
            };
        }
    }
    for (k, key, p) in side_values {
        let Feature::Extrude { distance, more, .. } = &mut out.features[k] else { continue };
        let value = if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        match key {
            "distance" => *distance = value,
            "distance2" => more.second = Some(value),
            "taper" => more.taper = Some(value),
            "thickness" => {
                if let Some(thin) = &mut more.thin {
                    thin.thickness = value;
                }
            }
            _ => more.second_taper = Some(value),
        }
    }
    for (k, along, against) in angles {
        // the file's angle is positive to the side the sketch's normal points to, as SolidCraft's
        let value = |p: &Parameter| if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        if let Feature::Revolve { angle, symmetric, angle2, .. } = &mut out.features[k] {
            // the file's symmetric angle is the one to each side, SolidCraft's the whole turn
            *angle = if *symmetric { format!("2 * ({})", value(along)) } else { value(along) };
            *angle2 = against.map(value);
        }
    }
    let (outlines, standing) = (primitives.iter().filter(|s| s.outline).count(), primitives.len());
    for s in primitives {
        let name = |p: &Parameter| written.contains(p.name.as_str()).then(|| p.name.clone());
        let size = |p: &Parameter, against: bool| match (name(p), against) {
            (Some(n), false) => n,
            (Some(n), true) => format!("-{n}"),
            (None, _) => format!("{} mm", num(p.value * MM * if against { -1.0 } else { 1.0 })),
        };
        if s.outline {
            let [x, y, z] = s.sizes[..] else { continue };
            let names = [name(x), name(y)];
            let length = size(z, z.value < 0.0);
            let (before, behind) = out.features.split_at_mut(s.place);
            if let (Some(Feature::Sketch { sketch, .. }), Some(Feature::Extrude { points, distance, positive, .. })) = (before.last_mut(), behind.first_mut()) {
                *sketch = box_outline([(x.value * MM, names[0].as_deref()), (y.value * MM, names[1].as_deref())]);
                *points = vec![[num(x.value * MM / 2.0), num(y.value * MM / 2.0)]];
                (*distance, *positive) = (length, z.value > 0.0);
            }
            continue;
        }
        let Feature::Primitive { at, axis, sizes, .. } = &mut out.features[s.place] else { continue };
        if axis.is_some() {
            let [diameter, height] = s.sizes[..] else { continue };
            *sizes = vec![("radius", format!("({}) / 2", size(diameter, false))), ("height", size(height, false))];
            continue;
        }
        for (p, (k, against)) in s.sizes.iter().zip(s.along) {
            sizes.push((["length", "width", "height"][k], size(p, against)));
        }
        for (axis, p) in s.offsets {
            let (k, against) = s.along[axis];
            let corner = at[k].as_f64().unwrap_or_default();
            at[k] = match name(p) {
                Some(n) => json!(format!("{corner} mm {} {n}", if against { "-" } else { "+" })),
                None => json!(num(corner + p.value * MM * if against { -1.0 } else { 1.0 })),
            };
        }
    }
    for (k, second, count, distance, turned) in pattern_values {
        let Feature::Pattern { first, second: other, .. } = &mut out.features[k] else { continue };
        let Some(along) = (if second { other.as_mut() } else { Some(first) }) else { continue };
        let named = |p: &Parameter| written.contains(p.name.as_str());
        along.count = if named(count) { count.name.clone() } else { value_of(count).0 };
        along.distance = match (named(distance), turned) {
            (true, false) => distance.name.clone(),
            (true, true) => format!("-{}", distance.name),
            (false, _) => format!("{} mm", num(distance.value * MM * if turned { -1.0 } else { 1.0 })),
        };
    }
    for (k, n, turn) in circular_values {
        let Feature::Circular { count, angle, .. } = &mut out.features[k] else { continue };
        let size = |p: &Parameter| if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        (*count, *angle) = (size(n), size(turn));
    }
    for (k, key, p) in hole_sizes {
        let size = if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 };
        if let Feature::Hole { diameter, depth, sizes, .. } = &mut out.features[k] {
            match key {
                "diameter" => *diameter = size,
                "depth" => *depth = Some(size),
                _ => sizes.push((key, size)),
            }
        }
    }
    for (k, key, p) in second_sizes {
        if let Feature::Chamfer { second, .. } = &mut out.features[k] {
            *second = Some((key, if written.contains(p.name.as_str()) { p.name.clone() } else { value_of(p).0 }));
        }
    }
    for k in swapped {
        if let Feature::Chamfer { distance, second: Some((key, size)), .. } = &mut out.features[k] {
            // between square faces the angle's side is the distance's times its tangent
            let other = if *key == "angle" { format!("{distance} * tan({size})") } else { size.clone() };
            (*key, *size) = ("distance2", std::mem::replace(distance, other));
        }
    }
    for (k, p) in offsets {
        let start = if written.contains(p.name.as_str()) { p.name.clone() } else { format!("{} mm", num(p.value * MM)) };
        if let Feature::Extrude { offset, .. } = &mut out.features[k] {
            *offset = Some(start);
        }
    }
    for at in exchanges {
        if !names_exchanged(&mut out.features, at) {
            split_sides += 1;
        }
    }
    let sketches = out.sketches();
    let own = all.iter().filter(|p| p.item.is_some_and(|i| shared.item_components.get(&i) == Some(&component))).count();
    let unread_parameters = if rest.is_some() { shared.unread_parameters } else { 0 };
    let revolves = out.features.iter().filter(|f| matches!(f, Feature::Revolve { .. })).count();
    let sweeps = out.features.iter().filter(|f| matches!(f, Feature::Sweep { .. })).count();
    let mut lose = |code: &'static str, count: usize, message: &str| {
        if count > 0 {
            out.losses.push(Loss { code, count, message: message.to_string() });
        }
    };
    lose("base-feature-empty", empty_bases, "base features that hold no body are left out");
    lose("forms", forms, "a Form's body is the solid the file keeps of it, as an import feature: the T-spline it was modelled as is not carried over, so its shape cannot be edited");
    lose("features-failed", errors.len(), "features Fusion itself could not compute (it shows them with an error) changed nothing in the design and are left out");
    lose("form-empty", empty_forms, "Forms that hold no body are left out");
    lose("combine-tools", tools_brought, "a body a Combine joins or cuts with that comes from another component or that Fusion only kept a copy of stands here as its exact solid: it no longer follows what made it");
    lose("derived-base-features", derived, "a derived base feature is the body the file stores for it: it no longer follows the component or the design it was derived from");
    lose("extrude-of-several-sketches", of_several, "an extrude whose profile is of several sketches stands here as one extrude for each sketch");
    lose("extrude-of-faces-and-sketch", beside_sketches, "an extrude whose profile is faces of a body and regions of a sketch stands here as one extrude of the faces and one of the sketch");
    lose("extrude-from-face", from_faces, "an extrude from a face starts where the file has that start, in the face's plane or at its offset from it: it no longer follows the face, nor the offset's parameter");
    lose("revolve-axis-fixed", revolves, "a revolve turns about its axis as a line where the file has it: it no longer follows the sketch line, the axis, the edge or the face it was picked as");
    lose("sweep-along-edge", sweep_edges, "a sweep along an edge of a body runs along an arc drawn where the file has that edge, as far as the file's distances say: it no longer follows the body");
    lose("sweep-fixed", sweeps, "a sweep runs the whole of its path with its profile square to it, as the file has it: its distances along the path, its taper and its twist are no longer parameters");
    lose("edges-of-faces", by_faces, "a fillet or a chamfer of a picked face is on that face's edges as the file has them: it no longer follows the face");
    lose("full-round-fixed", rounds, "a full round is a fillet of the two edges beside the face it takes away, with the radius that touches both sides: the radius no longer follows the faces");
    lose("rule-fillet-edges", rules, "a rule fillet is on the edges its rule found in the file: a new edge the rule would take is not rounded");
    lose("chamfer-either-face", either_face, "a chamfer of two equal distances, or of 45 degrees between faces at right angles, is the same whichever face its distance is on: the file does not show which one, so another size may come out on the other face");
    lose("chamfer-face-assumed", assumed, "the first of a chamfer's two sizes is on the face to the left of its edge, as in every chamfer whose own face is stored; no stored face shows it for this one");
    lose("tangent-chain-default", chains, "a fillet or a chamfer whose tangent chain the file marks in a way that is not understood has SolidCraft's default, on");
    lose("pcb-holes-empty", holes_in_openings, "a PCBHole stands in an opening the board's outline already has and is left out: it removed nothing");
    lose("pcb-plating", plated, "the plating of a board's holes is drawn as two plain circles for each hole: the drill hole and one smaller by the copper's thickness the design keeps");
    lose("pcb-drills", drills, "the drill holes of a board come from its PCB layout, which is not in the file: they are one cut of circles, each with the place and the size of the hole the file keeps, as plain numbers");
    lose("primitive-fixed", standing, "a box or a cylinder stands where the file has it: it no longer follows the plane, the face or the point it was placed on");
    lose("extrude-to-face", to_faces, "an extrude to a face has the length it has in the file: it no longer follows the face, nor the parameter of its offset from it");
    lose("sketch-fixed", sketches - outlines, "the constraints, dimensions and free points of sketches are not read: each sketch holds its curves fixed where the file has them");
    lose("move-fixed", moves_by_parameters, "a Move by distances or by an angle moves its bodies as far as the file says: it no longer follows its parameters");
    lose("split-fixed", splits, "a Split by planes, faces or straight sketch lines cuts along planes as the file has them: it no longer follows the plane, the face or the line");
    lose("split-sides-assumed", split_sides, "which piece of a Split keeps the body's name, or the order of its new pieces, follows the rule seen in other files: nothing in this one shows it");
    lose("faces-repeated", faces_repeated, "a pattern or a Mirror of faces repeats the features that made the faces: it no longer names the faces themselves");
    lose("pattern-of-one", of_one.len(), &format!("a pattern of one instance makes no copy and is left out ({})", of_one.join(", ")));
    lose("mirror-fixed", mirrors_fixed, "a Mirror about a construction plane or a face mirrors about that plane as the file has it: it no longer follows the plane or the face");
    lose("thread-fixed", threads, "a cosmetic thread is right-handed (where the file keeps a thread's hand is not known), and a face it set to its size is moved as far as the file has it: it no longer follows the thread's size");
    lose("threads-left-out", threads_left, &format!("cosmetic threads that are not over the whole length of whole cylinders, or of a size SolidCraft does not read, are left out, the size they give their faces kept where it is read (the first: {})", thread_left.unwrap_or_default()));
    lose("thread-groove", grooves, "a modelled thread is its groove cut out along its axis, right-handed and with the sizes the file has: it carries no designation and no longer follows the thread's size or length");
    lose("hole-tapped-fixed", tapped_holes, "a tapped hole is drilled to its thread's minor diameter as the file has it: it no longer follows the hole's own diameter or the thread's size");
    lose("hole-through", holes_past, "a hole whose wall the file has longer than the hole's depth goes through all: it no longer follows its depth");
    lose("pattern-fixed", patterns, "a pattern runs along its directions as the file has them: it no longer follows the edges or axes they were taken from");
    lose("circular-pattern-fixed", circulars, "a circular pattern turns about its axis as the file has it: it no longer follows the axis, edge or face it was taken from");
    lose("parameters-of-sketches", own.saturating_sub(features + move_parameters + zero_offsets + sweep_parameters), "the parameters of sketch dimensions and the taper angles of 0 degrees are not imported: nothing in the design would follow them");
    lose("parameters-unread", unread_parameters, "parameter objects of a layout that is not read");
    lose("sketch-curves-without-length", degenerate, "sketch curves without a length are left out");
    lose("sketch-helper-lines", helpers, "the handles and control polygons of splines, the axis lines of ellipses and the boxes of texts are left out: they shape a curve or a text and are no geometry of the sketch");
    lose("sketch-texts", texts, "the texts of sketches are not imported; no feature of the component is made of one");
    lose("sketch-curves-off-plane", tilted, "sketch curves that run in no plane parallel to their sketch's are left out; no profile names one");
    lose("sketch-heights", raised, "sketch curves above or below their sketch's plane stand in a sketch of their own, on the parallel plane at their height");
    lose("sketch-conics", conics, "a conic is drawn as the same curve, a spline with weights: SolidCraft's sketch has no conic");
    lose("sketch-ellipse-pieces", elliptic, "a piece of an ellipse is drawn as the same curve, a spline: SolidCraft's sketch has no ellipse with ends");
    for (n, (group, code)) in NEUTRAL.iter().enumerate().filter(|(n, _)| neutral[*n] > 0) {
        let kind = KINDS.iter().find(|k| k.0 == *group).map_or(*group, |k| k.1);
        out.neutral.push((kind, neutral[n]));
        let message = match *code {
            "position-snapshots" => "the timeline's position snapshots are not imported: every occurrence stands where the file places it now",
            "timeline-groups" => "the timeline's groups are not imported: their features come in the timeline's order, not grouped",
            "work-geometry" => "the timeline's work planes, axes and points are not imported: a sketch made on one stands on its own plane, where the file has it",
            "canvases" => "the timeline's canvases (pictures on a plane) are not imported",
            "joint-origins" => "the timeline's joint origins are not imported",
            "component-copies" => "the timeline's patterns and mirrors of components are not imported: each copy they made is placed where the file has it, and no longer follows them",
            "decals" => "the timeline's decals (pictures on a face) are not imported",
            "meshes" => "the timeline's meshes and the features that change them are not imported: no feature that is read is made of one",
            "derive-links" => "the timeline's Derive features are not imported: the bodies they brought stay, without the link to the design they come from",
            _ => continue,
        };
        match out.losses.iter_mut().find(|l| l.code == *code) {
            Some(l) => l.count += neutral[n],
            None => out.losses.push(Loss { code, count: neutral[n], message: message.to_string() }),
        }
    }
    Ok(out)
}

/// By component, the body objects its base features, Forms and PCB layers hold in the timeline of the
/// design in the archive `data` and no RemoveBody removed, by their body records
/// (docs/fusion/FORMAT.md "Base features", "Form", "PCBExtrude and PCBHole");
/// `None` when the design is not read.
pub fn base_bodies(data: &[u8]) -> Option<HashMap<u64, BTreeSet<u64>>> {
    let (_, meta, bulk) = structure::streams(data).ok()?;
    let meta = structure::meta(&meta).ok()?;
    let design = Design::new(&meta, &bulk).ok()?;
    let removed = removed(&meta, &bulk);
    let mut out: HashMap<u64, BTreeSet<u64>> = HashMap::new();
    for (component, features, _) in parts_of(&design).ok()?.0 {
        let bases = features.iter().filter(|&&f| is_imported(design.group(f)) || is_layer(&design, f));
        out.insert(component, bases.flat_map(|&f| design.refs_of(f, BODY_RECORD)).flat_map(|r| design.refs_of(r, BODY)).filter(|b| !removed.contains(b)).collect());
    }
    Some(out)
}

/// The body objects the features of the design's feature list used up, when the body's
/// record says it is gone: the tools of each Combine that does not keep them
/// (docs/fusion/FORMAT.md "Combine") and what [`taken_in`] gives. The blob still stores such
/// a body as it last was.
pub(crate) fn used_up(meta: &Meta, bulk: &[u8]) -> BTreeSet<u64> {
    let Ok(design) = Design::new(meta, bulk) else { return BTreeSet::new() };
    let Ok(list) = feature_list(&design) else { return BTreeSet::new() };
    let mut out = parts_of(&design).map(|(parts, _)| taken_in(&design, &list, &parts)).unwrap_or_default();
    for &f in list.iter().filter(|f| design.group(**f) == COMBINE) {
        let Some(c) = combine_record(&design, f).filter(|c| !c.keep) else { continue };
        let records = c.tools.iter().filter_map(|h| held_body(&design, *h));
        out.extend(records.filter_map(|r| body_record(&design, r)).filter(|b| b.2).map(|b| b.0));
    }
    out
}

/// Every body object a joining extrude or revolve of the design's feature list took in
/// whole, when the body's record says it is gone: those [`used_up`] holds and those it
/// keeps because the body each went into may have changed since.
pub(crate) fn joined(meta: &Meta, bulk: &[u8]) -> BTreeSet<u64> {
    let Ok(design) = Design::new(meta, bulk) else { return BTreeSet::new() };
    taken_whole(&design, &feature_list(&design).unwrap_or_default())
}

/// [`joined`] of the features `list`.
fn taken_whole(design: &Design, list: &[u64]) -> BTreeSet<u64> {
    let used = list.iter().filter_map(|&f| match sweep(design, f) {
        Some((1, Some(acts))) => Some(acts.used),
        _ => None,
    });
    used.flatten().filter_map(|r| body_record(design, r)).filter(|b| b.2).map(|b| b.0).collect()
}

/// The operation of an extrude, a revolve, a sweep, a box or a cylinder, and its bodies.
fn sweep(design: &Design, f: u64) -> Option<(u32, Option<Acts>)> {
    match design.group(f) {
        EXTRUDE => extrude_header(design, f).map(|h| (h.operation, h.acts)),
        REVOLVE => revolve_header(design, f).map(|h| (h.operation, h.acts)),
        SWEEP => sweep_header(design, f).map(|h| (h.operation, h.acts)),
        BOX | CYLINDER => primitive_record(design, f).map(|h| (h.operation, h.acts)),
        _ => None,
    }
}

/// The body objects the joining extrudes and revolves of the features `list` took in whole,
/// where the one body each went into still stands and holds it as it was
/// (docs/fusion/MAPPING.md "Bodies of a join or cut"): all made in one component, and
/// nothing behind the join that could take material from that body or move it. `parts`:
/// the features of each component ([`parts_of`]).
fn taken_in(design: &Design, list: &[u64], parts: &Split) -> BTreeSet<u64> {
    let mut out = BTreeSet::new();
    let sweep = |f: u64| sweep(design, f);
    // the body records a feature names, itself or by its selections of bodies
    let named = |f: u64| -> Vec<u64> {
        let held = design.refs_of(f, PROFILE).into_iter().filter_map(|h| selections(design, h)).flatten();
        let held = held.flat_map(|s| design.refs_of(s, BODY_RECORD));
        held.chain(design.refs_of(f, BODY_RECORD)).collect()
    };
    for (_, features, _) in parts {
        // from the last join back: the body a join went into may go into a later one
        for (k, &f) in features.iter().enumerate().rev() {
            let Some((1, Some(acts))) = sweep(f) else { continue };
            if acts.used.is_empty() {
                continue;
            }
            let acted: Option<Vec<Vec<u64>>> = acts.holders.iter().map(|h| selections(design, *h)).collect();
            let acted = acted.unwrap_or_default().into_iter().flatten().flat_map(|s| design.refs_of(s, BODY_RECORD));
            let left: BTreeSet<u64> = acted.filter(|r| !acts.used.contains(r)).collect();
            let [left] = left.into_iter().collect::<Vec<_>>()[..] else { continue };
            let Some((body, maker, gone)) = body_record(design, left) else { continue };
            if !features.contains(&maker) || gone && !out.contains(&body) {
                continue;
            }
            let adds = |g: u64| matches!(sweep(g), Some((1 | 4, _)));
            let whole = features[k + 1..].iter().all(|&g| match design.group(g) {
                SKETCH_FEATURE => true,
                REMOVE_BODY => removed_body(design, g).is_some_and(|r| r != left),
                // a cut of other bodies, when it names the bodies it cuts
                EXTRUDE | REVOLVE | BOX | CYLINDER => adds(g) || matches!(sweep(g), Some((2, Some(a))) if !a.holders.is_empty()) && {
                    let cut = named(g);
                    !cut.is_empty() && !cut.contains(&left)
                },
                _ => false,
            });
            // nor a feature of another component
            let place = list.iter().position(|&g| g == f);
            let others = list.iter().skip(place.map_or(0, |p| p + 1)).filter(|g| !features.contains(g));
            if whole && others.into_iter().all(|&g| adds(g) || !named(g).contains(&left)) {
                let records = acts.used.iter().filter_map(|r| body_record(design, *r));
                out.extend(records.filter(|b| b.2 && features.contains(&b.1)).map(|b| b.0));
            }
        }
    }
    out
}

/// How many entries of the design's feature list hold occurrences to each other or to the
/// design ([`JOINTS`]).
pub(crate) fn joints(meta: &Meta, bulk: &[u8]) -> usize {
    let Ok(design) = Design::new(meta, bulk) else { return 0 };
    let list = feature_list(&design).unwrap_or_default();
    list.iter().filter(|f| JOINTS.contains(&design.group(**f))).count()
}

/// The body objects the ComponentFromBodies features of the design's feature list took out
/// of their components, when the body's record says it is gone (docs/fusion/FORMAT.md
/// "ComponentFromBodies"). The blob of the component they were taken from still stores
/// such a body; the new component stores its own.
pub(crate) fn moved_out(meta: &Meta, bulk: &[u8]) -> BTreeSet<u64> {
    let mut out = BTreeSet::new();
    let Ok(design) = Design::new(meta, bulk) else { return out };
    let Ok(list) = feature_list(&design) else { return out };
    for &f in list.iter().filter(|f| design.group(**f) == MOVER) {
        let records = moved_records(&design, f).into_iter();
        out.extend(records.filter_map(|r| body_record(&design, r)).filter(|b| b.2).map(|b| b.0));
    }
    out
}

/// The body objects the RemoveBody features of the design's feature list or of its timeline
/// alone (a paste that cut the body makes one there) removed, when the body's record says it
/// is gone (docs/fusion/FORMAT.md "RemoveBody"). The blob still stores such a body as it
/// last was.
pub(crate) fn removed(meta: &Meta, bulk: &[u8]) -> BTreeSet<u64> {
    let Ok(design) = Design::new(meta, bulk) else { return BTreeSet::new() };
    let mut list: BTreeSet<u64> = feature_list(&design).unwrap_or_default().into_iter().collect();
    let states: BTreeSet<u64> = design.of(STATE).into_iter().collect();
    let items = design.of(TIMELINE).into_iter().flat_map(|t| structure::timeline_items(design.bytes(t), t, design.version).unwrap_or_default());
    list.extend(items.filter(|f| design.group(*f) == REMOVE_BODY && !structure::suppressed(design.bytes(*f), &states, design.version)));
    let records = list.iter().filter(|f| design.group(**f) == REMOVE_BODY).filter_map(|&f| removed_body(&design, f));
    records.filter_map(|r| body_record(&design, r)).filter(|b| b.2).map(|b| b.0).collect()
}

/// For each component of the design in the archive `data` whose history [`of_design`]
/// refuses, everything of the reading that stands in its way ([`every`]), not its first
/// refusal alone; an error: the refusal of the whole design. For measuring what reading
/// one more thing would free (`autodesk2sc --history-blockers`): the import asks
/// [`of_design`] and is the same with or without this.
pub fn blockers(data: &[u8]) -> Result<Vec<(u64, Vec<Blocker>)>, Refusal> {
    let (_, meta, bulk) = structure::streams(data).map_err(|e| refusal("streams", "", e.to_string()))?;
    let mut out = Vec::new();
    read_past(&meta, &bulk, &|| stored_faces(data, false), &|| stored_faces(data, true), &|| stored_alone(data), Some(&mut out))?;
    Ok(out)
}

/// Each component's history, or why it is not written.
pub type Histories = Vec<(u64, Result<History, Refusal>)>;

/// The histories of the design in the archive `data` (a `.f3d`), by component ([`read`]).
pub fn of_design(data: &[u8]) -> Result<Histories, Refusal> {
    let (_, meta, bulk) = structure::streams(data).map_err(|e| refusal("streams", "", e.to_string()))?;
    read_past(&meta, &bulk, &|| stored_faces(data, false), &|| stored_faces(data, true), &|| stored_alone(data), None)
}

/// The tagged faces of the model blobs (`.smb`) of the design in the archive `data`, as far
/// as they read: beside the bodies, these blobs keep a copy of each face a feature names. With
/// `history` those of the bodies stored with a history (`.smbh`) instead.
fn stored_faces(data: &[u8], history: bool) -> Vec<StoredFace> {
    let mut out = Vec::new();
    for member in crate::blob_members(data).unwrap_or_default().iter().filter(|m| m.history == history) {
        let Ok(blob) = member.read(data) else { continue };
        if let Ok((parsed, stream)) = crate::parsed(&blob) {
            let (records, tagged): (Vec<usize>, Vec<TaggedFace>) = autodesk_core::brep::tagged_faces(&parsed, &stream).into_iter().unzip();
            let faces = with_edges(tagged, &autodesk_core::brep::named(&parsed, &stream), &|edges| along_loops(autodesk_core::brep::borders(&parsed, &stream, edges.iter().copied()), &autodesk_core::brep::border_senses(&parsed, &stream, edges.iter().copied())));
            let name: Rc<str> = member.name.as_str().into();
            out.extend(faces.into_iter().zip(records).map(|(f, r)| StoredFace { record: Some((name.clone(), r)), ..f }));
        }
    }
    out
}

/// The borders `borders` with the points along each in the direction its face's loop runs:
/// turned round where `against` says the loop runs against the edge. A border whose sense is
/// not told is left out, as one that does not read.
fn along_loops(borders: HashMap<usize, Border>, against: &HashMap<usize, bool>) -> HashMap<usize, Border> {
    let turned = |(edge, border): (usize, Border)| match border {
        Border::Inner => Some((edge, Border::Inner)),
        Border::At(middle, mut path) => {
            if *against.get(&edge)? {
                path.reverse();
            }
            Some((edge, Border::At(middle, path)))
        }
    };
    borders.into_iter().filter_map(turned).collect()
}

/// What the model blobs (`.smb`) of the design in the archive `data` keep besides faces, as
/// far as it reads.
fn stored_alone(data: &[u8]) -> KeptAlone {
    let mut out = KeptAlone::default();
    for member in crate::blob_members(data).unwrap_or_default().iter().filter(|m| !m.history) {
        let Ok(blob) = member.read(data) else { continue };
        if let Ok((parsed, stream)) = crate::parsed(&blob) {
            let named = |record: usize| (member.name.clone(), record);
            out.edges.extend(autodesk_core::brep::lone_edges(&parsed, &stream).into_iter().map(|(record, edge)| (named(record), edge)));
            out.vertices.extend(autodesk_core::brep::vertices(&parsed, &stream).into_iter().map(|(record, point)| (named(record), point)));
        }
    }
    out
}

/// The tagged faces of a blob with their edges: `all` holds every face of the blob in the
/// same order, the tagged ones under the name of the tag records. Where the two lists do
/// not agree face by face, no face gets edges. `borders` reads edges of a face that stands alone.
fn with_edges(tagged: Vec<TaggedFace>, all: &autodesk_core::brep::Named, borders: &dyn Fn(&[usize]) -> HashMap<usize, Border>) -> Vec<StoredFace> {
    let mut uses: HashMap<usize, usize> = HashMap::new();
    for e in all.faces.iter().flat_map(|f| &f.edges) {
        *uses.entry(*e).or_default() += 1;
    }
    let same: Vec<_> = all.faces.iter().filter(|f| f.names.iter().any(|n| n.0 == "generic_tag_attrib_def")).collect();
    let agree = same.len() == tagged.len() && same.iter().zip(&tagged).all(|(a, b)| a.surface == b.surface);
    let stored = |(k, face): (usize, TaggedFace)| {
        let found = same.get(k).filter(|_| agree);
        let alone = found.filter(|f| !f.edges.is_empty() && f.edges.iter().all(|e| uses[e] == 1));
        let edges = |f: &&autodesk_core::brep::NamedFace| -> Vec<NamedEdge> { f.edges.iter().map(|e| all.edges[e].clone()).collect() };
        let around = found.filter(|f| !f.edges.is_empty() && matches!(face.surface, Some(Surface::Cone { .. }))).map(edges);
        let borders = alone.and_then(|f| {
            let read = borders(&f.edges);
            let at = |e: &usize| match read.get(e)? {
                Border::Inner => Some(None),
                Border::At(p, path) => Some(Some((*p, path.clone()))),
            };
            f.edges.iter().map(at).collect::<Option<Vec<_>>>().map(|b| b.into_iter().flatten().unzip::<_, _, Vec<_>, Vec<_>>())
        });
        let (borders, outline) = borders.unzip();
        StoredFace { face, forward: found.is_none_or(|f| f.forward), alone: alone.map(|f| edges(f)), around, borders, outline, record: None }
    };
    tagged.into_iter().enumerate().map(stored).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parameter(name: &str, expression: &str, value: f64, unit: &str) -> Parameter {
        Parameter { name: name.into(), expression: expression.into(), value, unit: unit.into(), role: String::new(), item: None }
    }

    #[test]
    fn an_expression_is_kept_when_it_is_numbers_units_names_and_arithmetic() {
        let names: BTreeSet<&str> = ["width", "d1"].into();
        let kept = |text: &str| expression(text, &names).map(|e| e.1);
        assert_eq!(kept("20 mm"), Some(vec![]));
        assert_eq!(kept("2.5 in + 1 cm"), Some(vec![]));
        assert_eq!(kept("( width - 2 * d1 ) / 2"), Some(vec!["width".to_string(), "d1".to_string()]));
        assert_eq!(kept("-d1"), Some(vec!["d1".to_string()]));
        // a name that is not a parameter written, a function, a unit SolidCraft may read
        // another way, two values in a row, no value
        for text in ["height / 2", "sqrt(d1)", "5 mil", "2 3", "d1 mm", "1e3 mm", "3.", "", "d1 ^ 2", "mm"] {
            assert_eq!(kept(text), None, "{text}");
        }
    }

    #[test]
    fn a_parameter_name_another_component_has_gets_a_name_of_its_own() {
        let mut h = History {
            params: vec![
                json!({ "name": "d1", "expr": "2.5 mm", "unit": "mm" }),
                json!({ "name": "d11", "expr": "( d1 + d1_2 ) / 2 - 1 mm", "unit": "mm" }),
                json!({ "name": "d1_2", "expr": "d1 * 2", "unit": "mm" }),
            ],
            values: vec![("d1".into(), 2.5), ("d11".into(), 2.75), ("d1_2".into(), 5.0)],
            features: vec![Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![], distance: "-d1".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() }],
            losses: Vec::new(),
            ..History::default()
        };
        let mut taken: BTreeSet<String> = ["d1".to_string(), "width".to_string()].into();
        h.distinct(&mut taken);
        // d1 is taken, and so is d1_2 by this history itself
        assert_eq!(h.params, vec![
            json!({ "name": "d1_3", "expr": "2.5 mm", "unit": "mm" }),
            json!({ "name": "d11", "expr": "( d1_3 + d1_2 ) / 2 - 1 mm", "unit": "mm" }),
            json!({ "name": "d1_2", "expr": "d1_3 * 2", "unit": "mm" }),
        ]);
        assert_eq!(h.values[0].0, "d1_3");
        assert!(matches!(&h.features[0], Feature::Extrude { distance, .. } if distance == "-d1_3"));
        assert_eq!((h.losses[0].code, h.losses[0].count), ("parameter-renamed", 1));
        let all: Vec<&str> = taken.iter().map(String::as_str).collect();
        assert_eq!(all, ["d1", "d11", "d1_2", "d1_3", "width"]);
        // nothing taken: nothing changes
        let before = h.clone();
        h.distinct(&mut BTreeSet::new());
        assert_eq!(h, before);
    }

    /// The entries of [`NEUTRAL`] by their classes, as [`Split`] counts them.
    fn counted(of: &[(&str, usize)]) -> [usize; NEUTRAL.len()] {
        NEUTRAL.map(|(group, _)| of.iter().filter(|x| x.0 == group).map(|x| x.1).sum())
    }

    #[test]
    fn what_changes_bodies_or_is_not_decided_is_not_passed_over() {
        // Align, ComponentFromBodies, PasteBodies, RemoveBody, Move, Convert Mesh; Arrange, PCB
        for group in ["359F7902", MOVER, "BA3059E4", "4A782808", "64E40C8E", "62B85DC3", "8ADB24F3", "B0EEF272"] {
            assert!(NEUTRAL.iter().all(|n| n.0 != group), "{group}");
        }
        // every entry is there once and has a name
        for (k, (group, _)) in NEUTRAL.iter().enumerate() {
            assert!(NEUTRAL[..k].iter().all(|n| n.0 != *group) && KINDS.iter().any(|n| n.0 == *group), "{group}");
        }
    }

    #[test]
    fn joints_and_made_occurrences_are_counted_for_the_component_that_lists_them() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ends = |list: u64| [vec![0, 0], plain(list, v)].concat();
        let owner = |list: u64, component: u64| [vec![0, 0], plain(list, v), plain(component, v)].concat();
        let features = [61u64, 62, 63, 64, 65, 66];
        let mut listed = [vec![0, 0], plain(41, v), (features.len() as u32).to_le_bytes().to_vec()].concat();
        features.iter().for_each(|&f| listed.extend(plain(f, v)));
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, "8DFDD543", "21E03EC1", "D57B1A22", "E8816367", FEATURES].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let objects = [
            object(0, 1, vec![0, 0]),
            object(0, 2, vec![0, 0]),
            object(1, 31, vec![0, 0]),
            object(1, 32, vec![0, 0]),
            object(2, 41, owner(31, 1)),
            object(2, 42, owner(32, 2)),
            object(3, 61, ends(31)),
            object(4, 62, ends(31)),
            object(4, 63, ends(32)),
            object(5, 64, ends(31)),
            object(6, 65, ends(31)),
            object(7, 66, ends(31)),
            object(8, 90, listed),
        ];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!(
            split(&design, &features).unwrap(),
            vec![
                (1, vec![61], counted(&[("8DFDD543", 1), ("21E03EC1", 1), ("D57B1A22", 1), ("E8816367", 1)])),
                (2, vec![], counted(&[("8DFDD543", 1)])),
            ]
        );
        assert_eq!(joints(&meta, &bulk), 3);
    }

    #[test]
    fn the_features_go_to_their_components_and_the_entries_without_geometry_are_counted() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ends = |list: u64| [vec![0, 0], plain(list, v)].concat();
        let owner = |list: u64, component: u64| [vec![0, 0], plain(list, v), plain(component, v)].concat();
        let classes = [COMPONENT, ITEM_LIST, OWNER, "DD405BC2", "54F9ACE8", GROUP, "D869265F", "8DA771B7", "8EE00B00"].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let objects = [
            object(0, 1, vec![0, 0]),
            object(0, 2, vec![0, 0]),
            object(1, 31, vec![0, 0]),
            object(1, 32, vec![0, 0]),
            object(2, 41, owner(31, 1)),
            object(2, 42, owner(32, 2)),
            object(3, 61, ends(31)),
            object(3, 67, vec![0, 0]),
            object(4, 62, ends(31)),
            object(5, 63, vec![0, 0]),
            object(5, 68, vec![0, 0]),
            object(6, 64, ends(32)),
            object(7, 65, ends(32)),
            object(8, 66, ends(31)),
        ];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        // an extrude and the making of a component in the first, a group that starts with
        // the second's work plane, its sketch, a position snapshot of the first, a group
        // with nothing behind it
        assert_eq!(
            split(&design, &[61, 62, 63, 64, 65, 66, 68]).unwrap(),
            vec![(1, vec![61], counted(&[("54F9ACE8", 1), ("8EE00B00", 1)])), (2, vec![65], counted(&[(GROUP, 1), ("D869265F", 1)]))]
        );
        // a feature that names no item list: no component is given the others
        assert_eq!(split(&design, &[61, 67]).unwrap_err().code, "feature-component");
    }

    #[test]
    fn a_component_without_listed_features_gets_those_the_timeline_alone_holds() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ends = |list: u64| [vec![0, 0], plain(list, v)].concat();
        let owner = |list: u64, component: u64| [vec![0, 0], plain(list, v), plain(component, v)].concat();
        let mut timeline = [vec![0, 0], plain(41, v), vec![1], 9u32.to_le_bytes().to_vec()].concat();
        [71, 99, 80, 72, 74, 76, 78, 77, 61].iter().for_each(|&i| timeline.extend(plain(i, v)));
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, SKETCH_FEATURE, BASE_FEATURE, MOVER, "0EE4A83E", TIMELINE, "D91D429C", REMOVE_BODY].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let objects = [
            object(0, 1, vec![0, 0]),
            object(0, 3, vec![0, 0]),
            object(0, 4, vec![0, 0]),
            object(0, 5, vec![0, 0]),
            object(1, 31, vec![0, 0]),
            object(1, 33, vec![0, 0]),
            object(1, 34, vec![0, 0]),
            object(1, 35, vec![0, 0]),
            object(2, 45, owner(35, 5)),
            object(5, 78, ends(35)),
            object(10, 77, ends(35)),
            object(2, 41, owner(31, 1)),
            object(2, 43, owner(33, 3)),
            object(2, 44, owner(34, 4)),
            object(3, 61, ends(31)),
            object(3, 72, ends(33)),
            object(3, 76, ends(31)),
            object(4, 71, ends(33)),
            object(5, 74, ends(34)),
            object(6, 75, [vec![0, 0], plain(74, v), plain(31, v)].concat()),
            object(7, 80, ends(33)),
            object(8, 90, timeline),
            object(9, 99, ends(33)),
        ];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let mut design = Design::new(&meta, &bulk).unwrap();
        for group in [EXTRUDE, SKETCH_FEATURE, BASE_FEATURE, MOVER, "0EE4A83E", REMOVE_BODY] {
            design.base.insert(group, FEATURE);
        }
        // the list holds an extrude of the first component and the feature that made the
        // third of a body; the timeline alone a sketch, a canvas and an extrude of the
        // second, a parameter item (no feature), the third's base feature and an extrude
        // of the first, which goes where the timeline has it, in front of the listed one; the fourth
        // has a RemoveBody in the list, and the base feature in front of it in the timeline alone
        let list = [61, 75, 77];
        let mut parts = split(&design, &list).unwrap();
        let moved = unlisted(&design, &list, &mut parts);
        assert_eq!(
            parts,
            vec![(1, vec![76, 61, 75], counted(&[])), (5, vec![78, 77], counted(&[])), (3, vec![71, 72], counted(&[("0EE4A83E", 1)])), (4, vec![74], counted(&[]))]
        );
        assert_eq!(moved, HashMap::from([(4, 75)]));
    }

    /// Two components: the first holds the features 61 to 64, the second 71 to 76. `texts`:
    /// the command of a feature; `effect`: the last two bytes in front of its state.
    fn beside(list: &[u64], timeline: &[u64], texts: &[(u64, &str)], effect: &[(u64, [u8; 2])]) -> (Vec<Vec<u64>>, Vec<u64>) {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, FILLET, REMOVE_BODY, "221EA5C3", TIMELINE, STATE, FEATURES, PROFILE, BODY_SELECTION, BODY_RECORD, BODY].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let feature = |c: usize, id: u64, items: u64| {
            let text = texts.iter().find(|t| t.0 == id).map_or("00000000-0000-0000-0000-000000000000", |t| t.1);
            let flags = effect.iter().find(|e| e.0 == id).map_or([0, 0], |e| e.1);
            let parts = [vec![0; 3], 1u32.to_le_bytes().to_vec(), plain(id, v)].concat();
            object(c, id, [vec![0, 0], s16(text), parts, if id == 75 { plain(81, v) } else { vec![] }, vec![1], flags.to_vec(), plain(50, v), plain(items, v)].concat())
        };
        let items = |ids: &[u64]| [(ids.len() as u32).to_le_bytes().to_vec(), ids.iter().flat_map(|i| plain(*i, v)).collect()].concat();
        let objects = [
            object(0, 1, vec![0, 0]),
            object(0, 2, vec![0, 0]),
            object(1, 31, vec![0, 0]),
            object(1, 32, vec![0, 0]),
            object(2, 41, [vec![0, 0], plain(31, v), plain(1, v)].concat()),
            object(2, 42, [vec![0, 0], plain(32, v), plain(2, v)].concat()),
            feature(3, 61, 31),
            feature(3, 62, 31),
            feature(4, 63, 31),
            feature(3, 71, 32),
            feature(3, 72, 32),
            feature(4, 73, 32),
            feature(4, 74, 32),
            feature(5, 75, 32),
            feature(6, 76, 32),
            object(7, 90, [vec![0, 0], plain(41, v), vec![1], items(timeline)].concat()),
            object(8, 50, vec![0, 0]),
            object(9, 91, [vec![0, 0, 0], items(list)].concat()),
            // what the RemoveBody 75 takes away: a body of the fillet 73
            object(10, 81, [vec![0, 0], items(&[82])].concat()),
            object(11, 82, [vec![0, 0], plain(83, v)].concat()),
            object(12, 83, [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![1, 1], plain(84, v), plain(73, v)].concat()),
            object(13, 84, vec![0, 0]),
        ];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let mut design = Design::new(&meta, &bulk).unwrap();
        for group in [EXTRUDE, FILLET, REMOVE_BODY, "221EA5C3"] {
            design.base.insert(group, FEATURE);
        }
        let (parts, _) = parts_of(&design).unwrap();
        (parts.iter().map(|p| p.1.clone()).collect(), whole_list(&design, &feature_list(&design).unwrap(), &parts))
    }

    #[test]
    fn a_feature_the_list_leaves_out_stands_among_the_listed_ones_of_its_component() {
        const ONE: &str = "bdb31af5-13b1-4d94-aa4b-b0c05248885c";
        const TWO: &str = "c7816482-7ed9-49da-a3e9-ff1a8fdbf8f6";
        // the copy 72 of the listed 62: behind 71 and in front of 73, by 62's place in the list
        // although the timeline has it first
        let (parts, whole) = beside(&[61, 71, 62, 73], &[72, 61, 71, 62, 73], &[(62, ONE), (72, ONE)], &[]);
        assert_eq!((parts, whole), (vec![vec![61, 62], vec![71, 72, 73]], vec![61, 71, 62, 72, 73]));
        // one with another command, one of the same command and another class: no copies, the
        // timeline says where they stand; a RemoveBody, which the moved bodies do not follow,
        // stands behind what made its body although the timeline has it in front
        let (parts, whole) = beside(&[61, 71, 62, 73], &[61, 71, 74, 62, 75, 73, 72], &[(62, ONE), (74, ONE), (72, TWO)], &[]);
        assert_eq!((parts, whole), (vec![vec![61, 62], vec![71, 74, 73, 75, 72]], vec![61, 71, 74, 62, 73, 72]));
        // one with no effect, a suppressed one and a ReparentDecal change no body
        let (parts, whole) = beside(&[61, 71, 73], &[61, 71, 72, 74, 76, 73], &[], &[(72, [1, 0]), (74, [0, 1])]);
        assert_eq!((parts, whole), (vec![vec![61], vec![71, 73]], vec![61, 71, 73]));
    }

    #[test]
    fn a_paste_is_the_base_feature_behind_it_when_that_holds_one_body_for_each_taken() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, PASTE_BODIES, BASE_FEATURE, TIMELINE, STATE, FEATURES, PROFILE, BODY_RECORD, BODY].map(class);
        // the paste 62 takes the bodies of `holders`; its base feature 63 holds the own bodies `own`
        let read = |holders: &[u64], own: &[u64]| {
            let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
            let refs = |ids: &[u64]| ids.iter().flat_map(|i| plain(*i, v)).collect::<Vec<u8>>();
            let feature = |c: usize, id: u64, held: Vec<u8>| {
                let parts = [vec![0; 3], 1u32.to_le_bytes().to_vec(), plain(id, v)].concat();
                object(c, id, [vec![0, 0], s16("00000000-0000-0000-0000-000000000000"), parts, held, vec![1, 0, 0], refs(&[50, 31])].concat())
            };
            let items = |ids: &[u64]| [(ids.len() as u32).to_le_bytes().to_vec(), refs(ids)].concat();
            let own_body = |id: u64| object(11, id, [vec![0, 0], b"BASEFEAT_PM_BODY_REF".to_vec()].concat());
            let objects = [
                object(0, 1, vec![0, 0]),
                object(1, 31, vec![0, 0]),
                object(2, 41, [vec![0, 0], refs(&[31, 1])].concat()),
                feature(3, 61, vec![]),
                feature(4, 62, refs(&[holders, &[63]].concat())),
                feature(5, 63, refs(own)),
                object(6, 90, [vec![0, 0], plain(41, v), vec![1], items(&[61, 62, 63])].concat()),
                object(7, 50, vec![0, 0]),
                object(8, 91, [vec![0, 0, 0], items(&[61, 62])].concat()),
                object(9, 81, vec![0, 0]),
                object(9, 82, vec![0, 0]),
                object(10, 83, [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![0, 1], refs(&[84, 63])].concat()),
                object(11, 84, vec![0, 0]),
                own_body(85),
                own_body(86),
            ];
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let mut design = Design::new(&meta, &bulk).unwrap();
            for group in [EXTRUDE, PASTE_BODIES, BASE_FEATURE] {
                design.base.insert(group, FEATURE);
            }
            parts_of(&design).unwrap().0.into_iter().map(|p| p.1).collect::<Vec<_>>()
        };
        assert_eq!(read(&[81], &[85]), vec![vec![61, 63]]);
        // an own body too many, a body record too few: the paste stays, a kind that is not read
        assert_eq!(read(&[81], &[85, 86]), vec![vec![61, 62, 63]]);
        assert_eq!(read(&[81, 82], &[85, 86]), vec![vec![61, 62, 63]]);
    }

    #[test]
    fn a_body_moved_into_a_new_component_leaves_its_own_by_the_remove_body() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, MOVER, REMOVE_BODY, TIMELINE, STATE, FEATURES, PROFILE, BODY_SELECTION, BODY_RECORD, BODY].map(class);
        // the mover 62 takes the body of the holder 81, its RemoveBody 63 that of `removed`
        let read = |removed: u64| {
            let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
            let refs = |ids: &[u64]| ids.iter().flat_map(|i| plain(*i, v)).collect::<Vec<u8>>();
            let feature = |c: usize, id: u64, held: &[u64]| {
                let parts = [vec![0; 3], 1u32.to_le_bytes().to_vec(), plain(id, v)].concat();
                object(c, id, [vec![0, 0], s16("00000000-0000-0000-0000-000000000000"), parts, refs(held), vec![1, 0, 0], refs(&[50, 31])].concat())
            };
            let items = |ids: &[u64]| [(ids.len() as u32).to_le_bytes().to_vec(), refs(ids)].concat();
            let holder = |id: u64| object(9, id, [vec![0, 0], items(&[id + 10])].concat());
            let selection = |id: u64| object(10, id, [vec![0, 0], refs(&[id + 10])].concat());
            let record = |id: u64| object(11, id, [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![1, 1], refs(&[id + 10, 61])].concat());
            let objects = [
                object(0, 1, vec![0, 0]),
                object(1, 31, vec![0, 0]),
                object(2, 41, [vec![0, 0], refs(&[31, 1])].concat()),
                feature(3, 61, &[]),
                feature(4, 62, &[81, 63]),
                feature(5, 63, &[removed]),
                object(6, 70, [vec![0, 0], plain(41, v), vec![1], items(&[61, 62, 63])].concat()),
                object(7, 50, vec![0, 0]),
                object(8, 71, [vec![0, 0, 0], items(&[61, 62])].concat()),
                holder(81),
                holder(82),
                selection(91),
                selection(92),
                record(101),
                record(102),
                object(12, 111, vec![0, 0]),
                object(12, 112, vec![0, 0]),
            ];
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let mut design = Design::new(&meta, &bulk).unwrap();
            for group in [EXTRUDE, MOVER, REMOVE_BODY] {
                design.base.insert(group, FEATURE);
            }
            parts_of(&design).unwrap().0.into_iter().map(|p| p.1).collect::<Vec<_>>()
        };
        assert_eq!(read(81), vec![vec![61, 63]]);
        // a RemoveBody of another body does not say how the moved one left
        assert_eq!(read(82), vec![vec![61, 62, 63]]);
    }

    #[test]
    fn the_command_of_a_feature_is_the_guid_in_front_of_its_parts() {
        use crate::structure::tests::{plain, s16};
        let guid = "bdb31af5-13b1-4d94-aa4b-b0c05248885c";
        let parts = [vec![0; 3], 7u32.to_le_bytes().to_vec(), plain(5, 8)].concat();
        let with = |text: &str, behind: &[u8]| [vec![0; 30], s16(text), behind.to_vec()].concat();
        let found = with(guid, &parts);
        assert_eq!(command(&found).map(|c| c.iter().filter(|b| **b != 0).map(|b| *b as char).collect::<String>()).as_deref(), Some(guid));
        assert_eq!(command(&with("00000000-0000-0000-0000-000000000000", &parts)), None);
        // another GUID text of the record, and a record cut short
        assert_eq!(command(&with(guid, &[1; 12])), None);
        assert_eq!(command(&found[..100]), None);
    }

    #[test]
    fn a_design_without_the_classes_of_a_history_stores_none_and_an_empty_list_ends_nothing() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ends = |list: u64| [vec![0, 0], plain(list, v)].concat();
        let classes = [COMPONENT, ITEM_LIST, OWNER, FEATURES, TIMELINE, EXTRUDE, "44A64366"].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        // a component and a sketch object, nothing of a history: no refusal, its own outcome
        let (meta, bulk) = streams(v, &[object(0, 1, vec![0, 0]), object(6, 5, vec![0, 0])], &[]);
        let no = read(&meta, &bulk).unwrap_err();
        assert_eq!((no.code, no.what.as_str()), (NO_HISTORY, ""));
        // the classes of a history without a feature list is another thing
        let (meta, bulk) = streams(v, &[object(0, 1, vec![0, 0]), object(4, 90, vec![0, 0])], &[]);
        assert_eq!(read(&meta, &bulk).unwrap_err().code, "no-features");
        // a feature list with no entry: the features are those the timeline alone holds
        let list = [vec![0, 0], plain(41, v), 0u32.to_le_bytes().to_vec()].concat();
        let timeline = [vec![0, 0], plain(41, v), vec![1], 1u32.to_le_bytes().to_vec(), plain(72, v)].concat();
        let objects = [
            object(0, 1, vec![0, 0]),
            object(1, 31, vec![0, 0]),
            object(2, 41, [vec![0, 0], plain(31, v), plain(1, v)].concat()),
            object(3, 50, list),
            object(4, 90, timeline),
            object(5, 72, ends(31)),
        ];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let mut design = Design::new(&meta, &bulk).unwrap();
        design.base.insert(EXTRUDE, FEATURE);
        assert_eq!(feature_list(&design).unwrap(), Vec::<u64>::new());
        let (parts, moved) = parts_of(&design).unwrap();
        assert_eq!((parts, moved.len()), (vec![(1, vec![72], counted(&[]))], 0));
    }

    #[test]
    fn a_null_entry_of_the_feature_list_is_no_feature_and_a_count_the_bytes_cannot_hold_is_refused() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [COMPONENT, OWNER, FEATURES].map(class);
        let listed = |count: u32, entries: &[Option<u64>]| {
            let entries: Vec<u8> = entries.iter().flat_map(|e| e.map_or(vec![0], |id| plain(id, v))).collect();
            let list = [vec![0, 0], plain(41, v), count.to_le_bytes().to_vec(), entries].concat();
            let objects = [(classes[0].as_str(), 1, "", vec![0, 0]), (classes[1].as_str(), 41, "", vec![0, 0]), (classes[2].as_str(), 50, "", list)];
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            feature_list(&design).map_err(|no| no.code)
        };
        // a reference is 11 bytes, a null one: nulls between and at the end, as issue 16's
        // design ends its list of 818 (three nulls, 30 bytes fewer than 818 references)
        assert_eq!(plain(72, v).len(), 11);
        assert_eq!(listed(6, &[Some(72), None, Some(73), Some(74), None, None]), Ok(vec![72, 73, 74]));
        assert_eq!(listed(3, &[Some(72), Some(73), Some(74)]), Ok(vec![72, 73, 74]));
        // nothing but nulls is a list without features, as an empty one
        assert_eq!(listed(2, &[None, None]), Ok(vec![]));
        // more entries than there are bytes, or than there are entries: not read
        assert_eq!(listed(40, &[Some(72), None, Some(73)]), Err("feature-list"));
        assert_eq!(listed(4, &[Some(72), None, Some(73)]), Err("feature-list"));
        assert_eq!(listed(2, &[Some(72)]), Err("feature-list"));
    }

    #[test]
    fn parameters_come_in_mm_and_degrees_each_before_those_that_name_it() {
        let all = [
            parameter("half", "width / 2", 1.0, "mm"),
            parameter("width", "20 mm", 2.0, "mm"),
            parameter("angle", "pi / 4", std::f64::consts::FRAC_PI_4, "deg"),
            parameter("count", "3", 3.0, ""),
            parameter("note", "'text'", 0.0, "Text"),
            parameter("mm", "1 mm", 0.1, "mm"),
            parameter("width", "1 mm", 0.1, "mm"),
            parameter("face", "2 mm * 2 mm", 0.04, "mm^2"),
        ];
        let wanted: Vec<&Parameter> = all.iter().collect();
        let mut losses = Vec::new();
        let (params, values) = parameters(&wanted, &mut losses);
        assert_eq!(params, vec![
            json!({ "name": "width", "expr": "20 mm", "unit": "mm" }),
            json!({ "name": "half", "expr": "width / 2", "unit": "mm" }),
            json!({ "name": "angle", "expr": "45 deg", "unit": "deg" }),
            json!({ "name": "count", "expr": "3", "unit": "" }),
        ]);
        let quarter = std::f64::consts::FRAC_PI_4;
        assert_eq!(values, vec![("width".to_string(), 20.0), ("half".to_string(), 10.0), ("angle".to_string(), quarter), ("count".to_string(), 3.0)]);
        let lost: Vec<(&str, usize)> = losses.iter().map(|l| (l.code, l.count)).collect();
        assert_eq!(lost, vec![("parameter-text", 1), ("parameter-name", 2), ("parameter-unit", 1), ("parameter-value", 1)]);
    }

    #[test]
    fn a_fillet_is_written_with_a_point_on_each_edge_and_follows_a_renamed_radius() {
        let mut h = History {
            params: vec![json!({ "name": "d6", "expr": "14 mm", "unit": "mm" })],
            values: vec![("d6".into(), 14.0)],
            features: vec![Feature::Fillet { name: "Fillet1".into(), edges: vec![[230.0, 115.0, 90.0], [0.0, 115.0, 0.0]], radius: "d6".into(), body: None }],
            losses: Vec::new(),
            ..History::default()
        };
        h.distinct(&mut ["d6".to_string()].into());
        assert_eq!(h.written(7, 2), vec![json!({ "type": "fillet", "id": 7, "name": "Fillet1", "component": 2,
            "edges": [[230.0, 115.0, 90.0], [0.0, 115.0, 0.0]], "radius": "d6_2" })]);
    }

    #[test]
    fn a_chamfer_is_written_with_a_point_on_each_edge_and_its_distance() {
        let h = History {
            features: vec![Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[4.0, 0.0, 0.0], [4.0, 0.0, 320.0]], distance: "d4".into(), second: None, flip: false, body: None }],
            ..History::default()
        };
        assert_eq!(h.written(5, 2), vec![json!({ "type": "chamfer", "id": 5, "name": "Chamfer1", "component": 2,
            "edges": [[4.0, 0.0, 0.0], [4.0, 0.0, 320.0]], "distance": "d4" })]);
    }

    /// The record of a PCBExtrude of class version 4: its values, the id of its body, the
    /// object it starts from, what it makes and the pads.
    fn pcb_extrude(id: &str, kind: u32, pads: &[[f64; 2]], gap: u8) -> Option<(bool, Vec<V2>)> {
        use crate::structure::tests::{s16, s8, streams};
        let mut d = vec![0, 1];
        d.extend(1u32.to_le_bytes());
        for text in ["UserDefinedBodyName", "IntrinsicMetaTypeIString"] {
            d.extend(s8(text));
        }
        d.extend(s16("CopperHoles"));
        d.extend(s16(id));
        d.extend([0, 0]);
        d.extend(kind.to_le_bytes());
        d.extend((pads.len() as u32).to_le_bytes());
        for p in pads {
            d.extend([0; 4]);
            d.extend(p.iter().flat_map(|v| v.to_le_bytes()));
            d.extend([gap; 20]);
        }
        let class = format!("{PCB_EXTRUDE}-0000-0000-0000-000000000000");
        let (meta, bulk) = streams(8, &[(class.as_str(), 30, "", d)], &[]);
        let mut meta = structure::meta(&meta).unwrap();
        for c in &mut meta.classes {
            c.version = 4;
        }
        pad_centres(&Design::new(&meta, &bulk).unwrap(), 30)
    }

    #[test]
    fn a_boards_pads_are_read_and_whether_the_extrude_is_the_plating() {
        let pads = [[0.381, 0.762], [2.032, 0.635]];
        assert_eq!(pcb_extrude("", 0, &pads, 0), Some((false, pads.to_vec())));
        assert_eq!(pcb_extrude("85b82952-83c2", 1, &[], 0), Some((true, vec![])));
        // another kind, bytes where none are known: not read
        assert_eq!(pcb_extrude("", 2, &pads, 0), None);
        assert_eq!(pcb_extrude("", 0, &pads, 1), None);
    }

    #[test]
    fn the_drill_holes_of_a_board_are_bars_through_it_one_for_each_pad() {
        let bar = |x: f64, z: [f64; 2]| Bar { ends: z.map(|z| [x, 0.0, z]), radius: 0.5, run: [0.0; 2] };
        let (long, board, pad) = ([200.0, -200.0], [0.0, 1.57], [[0.5, 0.0]]);
        // a via beside the pad's hole
        assert_eq!(through(&[bar(5.0, long), bar(9.0, long)], &pad, board), Ok([-200.0, 200.0]));
        for (bars, why) in [
            (vec![], "no tool"),
            (vec![bar(9.0, long)], "a pad where"),
            (vec![bar(5.0, long), bar(5.9, long)], "touch"),
            (vec![bar(5.0, long), bar(9.0, [100.0, -200.0])], "equally long"),
            (vec![Bar { ends: [[5.0, 0.0, 200.0], [6.0, 0.0, -200.0]], radius: 0.5, run: [0.0; 2] }], "along the board's normal"),
            // the walls of the finished holes
            (vec![bar(5.0, board)], "reach past the board"),
        ] {
            assert!(through(&bars, &pad, board).unwrap_err().contains(why), "{why}");
        }
    }

    /// The face of a slot's round end about (`x`, `y`), 2 mm across, between the heights
    /// -200 and 200: half a cylinder, which stops at `side` from its axis and across from it.
    fn half_cylinder(x: f64, y: f64, side: V2) -> StoredFace {
        let arc = |z: f64| NamedEdge {
            curve: Some(EdgeCurve::Ellipse { centre: [x, y, z], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 1.0, ratio: 1.0 }),
            ends: Some(([x + side[0], y + side[1], z], [x - side[0], y - side[1], z])),
        };
        let line = NamedEdge { curve: Some(EdgeCurve::Line { origin: [x + side[0], y + side[1], 0.0], direction: [0.0, 0.0, 1.0] }), ends: None };
        StoredFace {
            record: None,
            face: TaggedFace {
                tags: Vec::new(),
                surface: Some(Surface::Cone { centre: [x, y, 0.0], axis: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 1.0, ratio: 1.0, sine: 0.0, cosine: 1.0 }),
            },
            forward: true,
            alone: None,
            around: Some(vec![arc(200.0), line.clone(), arc(-200.0), line]),
            borders: None,
            outline: None,
        }
    }

    #[test]
    fn two_round_ends_across_from_each_other_make_a_slot() {
        let end = |x: f64, y: f64, side: V2| round_end(&half_cylinder(x, y, side)).unwrap();
        let slot = |x: f64, y: f64, run: V2| Bar { ends: [[x, y, -200.0], [x, y, 200.0]], radius: 1.0, run };
        // two slots on one line, closer to each other than their own ends are; one across them
        let up = [0.0, 1.0];
        let ends = vec![end(9.0, 0.0, up), end(0.0, 0.0, up), end(14.0, 0.0, up), end(5.0, 0.0, up), end(0.0, 9.0, [-1.0, 0.0]), end(0.0, 5.0, [1.0, 0.0])];
        assert_eq!(slots(ends), Some(vec![slot(2.5, 0.0, [2.5, 0.0]), slot(0.0, 7.0, [0.0, 2.0]), slot(11.5, 0.0, [2.5, 0.0])]));
        assert_eq!(slots(Vec::new()), Some(Vec::new()));
        // one left over; two that do not face each other
        assert_eq!(slots(vec![end(0.0, 0.0, up)]), None);
        assert_eq!(slots(vec![end(0.0, 0.0, up), end(5.0, 1.0, up)]), None);
        // a hollow one, and less than half a cylinder
        assert!(round_end(&StoredFace { forward: false, ..half_cylinder(0.0, 0.0, up) }).is_none());
        let mut short = half_cylinder(0.0, 0.0, up);
        for edge in short.around.as_mut().unwrap() {
            edge.ends = edge.ends.map(|(from, _)| (from, [1.0, 0.0, from[2]]));
        }
        assert!(round_end(&short).is_none());
    }

    #[test]
    fn a_slots_outline_is_two_half_circles_and_two_lines() {
        let slot = |x: f64, run: V2| Bar { ends: [[x, 7.0, -200.0], [x, 7.0, 200.0]], radius: 1.0, run };
        let outline = hole_outline(9, &slot(0.0, [0.0, 2.0]));
        assert_eq!(outline.len(), 4);
        // closed, each piece from where the one before it ended
        for (k, curve) in outline.iter().enumerate() {
            let (end, next) = (curve.piece.at(1.0), outline[(k + 1) % 4].piece.at(0.0));
            assert!((0..2).all(|i| (end[i] - next[i]).abs() < 1e-12), "{k}: {end:?} {next:?}");
        }
        let top = outline[0].piece.at(0.5);
        assert!(top[0].abs() < 1e-12 && (top[1] - 10.0).abs() < 1e-12, "{top:?}");
        assert_eq!(hole_outline(9, &slot(0.0, [0.0; 2])).len(), 1);
        // slots side by side, end to end and crossing
        assert_eq!(between(slot(0.0, [0.0, 2.0]).axes(), slot(3.0, [0.0, 2.0]).axes()), 3.0);
        assert_eq!(between(slot(0.0, [2.0, 0.0]).axes(), slot(6.0, [2.0, 0.0]).axes()), 2.0);
        assert_eq!(between(slot(0.0, [2.0, 0.0]).axes(), slot(0.0, [0.0, 2.0]).axes()), 0.0);
        let pad = [[0.0, 0.7]];
        assert!(through(&[slot(0.0, [0.0, 2.0]), slot(2.5, [0.0, 2.0])], &pad, [0.0, 1.5]).is_ok());
        assert!(through(&[slot(0.0, [2.0, 0.0]), slot(5.5, [2.0, 0.0])], &pad, [0.0, 1.5]).unwrap_err().contains("touch"));
    }

    #[test]
    fn the_plating_is_as_thick_as_the_link_to_the_layout_says() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [PCB_LINK, SKETCH_FEATURE, PCB_EXTRUDE].map(class);
        // the board's thickness, its outline sketch, the copper, 3000, the plating
        let link = |copper: f64, unit: u32, plating: u64| {
            [vec![0, 0], 0.15f64.to_le_bytes().to_vec(), plain(50, v), copper.to_le_bytes().to_vec(), unit.to_le_bytes().to_vec(), plain(plating, v)].concat()
        };
        let read = |links: &[Vec<u8>]| {
            let mut objects: Vec<_> = links.iter().zip(10..).map(|(l, id)| (classes[0].as_str(), id, "", l.clone())).collect();
            objects.extend([(classes[1].as_str(), 50, "", vec![0, 0]), (classes[2].as_str(), 60, "", vec![0, 0]), (classes[2].as_str(), 61, "", vec![0, 0])]);
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            copper_thickness(&Design::new(&meta, &bulk).unwrap(), 60)
        };
        assert!((read(&[link(0.0035, 3000, 60)]).unwrap() - 0.035).abs() < 1e-12);
        // no copper, another number behind it, the link of another plating, two links
        assert_eq!(read(&[link(0.0, 3000, 60)]), None);
        assert_eq!(read(&[link(0.0035, 3001, 60)]), None);
        assert_eq!(read(&[link(0.0035, 3000, 61)]), None);
        assert_eq!(read(&[link(0.0035, 3000, 60), link(0.0035, 3000, 60)]), None);
    }

    #[test]
    fn a_hole_is_written_with_its_place_its_direction_and_its_form() {
        let hole = |depth: Option<&str>, form, sizes| Feature::Hole {
            name: "Hole1".into(),
            position: [250.0, -9.09, -683.01],
            direction: [-1.0, 0.0, 0.0],
            diameter: "d9".into(),
            depth: depth.map(String::from),
            form,
            sizes,
        };
        let mut h = History {
            params: vec![json!({ "name": "d9", "expr": "200 mm", "unit": "mm" }), json!({ "name": "d10", "expr": "300 mm", "unit": "mm" })],
            values: vec![("d9".into(), 200.0), ("d10".into(), 300.0)],
            features: vec![
                hole(Some("d8"), "drilled", vec![("tip_angle", "118 deg".to_string())]),
                hole(None, "counterbore", vec![("cb_diameter", "d10".to_string()), ("cb_depth", "3 mm".to_string())]),
            ],
            ..History::default()
        };
        h.distinct(&mut ["d9".to_string(), "d10".to_string()].into());
        assert_eq!(h.written(4, 2), vec![
            json!({ "type": "hole", "id": 4, "name": "Hole1", "component": 2, "position": [250.0, -9.09, -683.01],
                "direction": [-1.0, 0.0, 0.0], "diameter": "d9_2", "depth": "d8", "measure_from": "position", "hole": { "type": "drilled", "tip_angle": "118 deg" } }),
            // no depth: through all
            json!({ "type": "hole", "id": 5, "name": "Hole1", "component": 2, "position": [250.0, -9.09, -683.01],
                "direction": [-1.0, 0.0, 0.0], "diameter": "d9_2", "measure_from": "position", "hole": { "type": "counterbore", "cb_diameter": "d10_2", "cb_depth": "3 mm" } }),
        ]);
    }

    /// Hole 607 of `Design 8 v1.f3d`: the place is the one with the two distances from the
    /// two edges, not the stored point.
    #[test]
    fn a_hole_at_distances_from_two_edges_stands_at_the_nearest_of_the_four_places() {
        let near = [25.0, 0.0, -68.301];
        let normal = [1.0, 0.0, 0.0];
        let along_z = ([25.0, -20.0, -93.301], [0.0, 0.0, 50.0]);
        let along_y = ([25.0, -20.0, -43.301], [0.0, 40.0, 0.0]);
        let at = from_edges(near, normal, [along_z, along_y], [19.091, 25.0]).unwrap();
        assert!((at[0] - 25.0).abs() < 1e-9 && (at[1] + 0.909).abs() < 1e-9 && (at[2] + 68.301).abs() < 1e-9, "{at:?}");
        // edges that run alike, an edge off the plane, two places as near: no place
        assert_eq!(from_edges(near, normal, [along_z, along_z], [19.091, 25.0]), None);
        assert_eq!(from_edges(near, normal, [([25.0, 0.0, 0.0], [1.0, 0.0, 1.0]), along_y], [19.091, 25.0]), None);
        assert_eq!(from_edges([25.0, -20.0, -68.301], normal, [along_z, along_y], [19.091, 25.0]), None);
    }

    /// A hole's fields as class versions 5 to 7 write them up to the tip angle: the
    /// saved depth when `saved`, the tap kind, shape and placement, one point.
    /// A thread of class version 2 on the faces of the holders 12 and 13.
    fn thread_streams(external: bool, modelled: bool, full: bool, designation: &str) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let mut thread = vec![0, 1];
        thread.extend(0u32.to_le_bytes());
        thread.extend(60f64.to_le_bytes());
        thread.push(external as u8);
        for text in [if external { "6g" } else { "6H" }, designation, "6.0", "ISO Metric profile"] {
            thread.extend(s16(text));
        }
        thread.push(full as u8);
        thread.extend(2u32.to_le_bytes());
        [0.6147f64, 0.5035].iter().for_each(|v| thread.extend(v.to_le_bytes()));
        thread.push(modelled as u8);
        [0.1f64, 0.5425].iter().for_each(|v| thread.extend(v.to_le_bytes()));
        // no hole, the two items
        thread.push(0);
        thread.extend(plain(20, version));
        thread.extend(plain(21, version));
        thread.push(1);
        thread.extend([0; 40]);
        thread.extend(2u32.to_le_bytes());
        thread.extend(plain(12, version));
        thread.extend(plain(13, version));
        thread.extend(s16("00000000-0000-0000-0000-000000000000"));
        streams(
            version,
            &[
                ("584D9526-0000-0000-0000-000000000000", 10, "", thread),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", vec![0, 0]),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 20, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 21, "", vec![0, 0]),
            ],
            &[],
        )
    }

    #[test]
    fn a_thread_gives_its_size_its_kind_and_its_faces() {
        let (meta, bulk) = thread_streams(false, false, true, "M6x1");
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let t = thread_record(&design, 10).unwrap();
        assert_eq!((t.external, t.entries, t.class.as_str(), t.designation.as_str()), (false, 0, "6H", "M6x1"));
        assert_eq!((t.full, t.modelled, t.far, t.hole, &t.faces), (true, false, false, None, &vec![12, 13]));
        assert_eq!((t.major, t.minor, t.pitch), (0.6147, 0.5035, 0.1));

        let (meta, bulk) = thread_streams(true, true, false, "M6x1");
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let t = thread_record(&design, 10).unwrap();
        assert_eq!((t.external, t.full, t.modelled, t.class.as_str()), (true, false, true, "6g"));
    }

    #[test]
    fn a_thread_of_a_part_of_its_length_is_left_out_and_keeps_its_faces() {
        let read = |full: bool, designation: &str| {
            let (meta, bulk) = thread_streams(false, false, full, designation);
            let meta = structure::meta(&meta).unwrap();
            thread_record(&Design::new(&meta, &bulk).unwrap(), 10).unwrap()
        };
        assert_eq!(thread_of(&read(true, "M6x1")), Ok(("M6x1".to_string(), "iso_metric_coarse")));
        // the faces are named all the same: they are set to the size over their whole length
        let part = read(false, "M6x1");
        assert_eq!((thread_of(&part), &part.faces), (Err("not over the whole length"), &vec![12, 13]));
        assert_eq!(thread_of(&read(true, "1/2-14 NPT")), Err("a designation SolidCraft does not take"));
        assert_eq!(thread_of(&ThreadRecord { entries: 1, ..read(true, "M6x1") }), Err("a list that is not understood"));
    }

    #[test]
    fn a_thread_designation_is_written_only_in_a_form_solidcraft_takes() {
        let read = |text: &str| thread_designation(text).unwrap();
        assert_eq!(read("M6x1"), ("M6x1".to_string(), "iso_metric_coarse"));
        assert_eq!(read("M2.5x0.45"), ("M2.5x0.45".to_string(), "iso_metric_coarse"));
        assert_eq!(read("M10x1"), ("M10x1".to_string(), "iso_metric_fine"));
        assert_eq!(read("M76x6"), ("M76x6".to_string(), "iso_metric_fine"));
        assert_eq!(read("3/8-16 UNC"), ("3/8-16 UNC".to_string(), "unc"));
        // a numbered size wants its sign
        assert_eq!(read("10-32 UNF"), ("#10-32 UNF".to_string(), "unf"));
        for other in ["", "M6", "Mx1", "M6x", "M6.x1", "Tr 20x4", "1/2-14 NPT", "1 1/2-6 UNC", "3/8-16", "G 1/4"] {
            assert_eq!(thread_designation(other), None, "{other}");
        }
    }

    #[test]
    fn a_thread_goes_on_a_whole_cylinder_of_its_size() {
        let tag = |t: &str| vec![(t.to_string(), vec![7])];
        let placed = |faces: &[StoredFace], tags: &[(String, Vec<i32>)], radius, inner| thread_face(faces, tags, radius, inner).map(|f| (f.before, f.at));
        let circle = |z: f64, radius: f64| NamedEdge {
            curve: Some(EdgeCurve::Ellipse { centre: [10.0, 20.0, z], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius, ratio: 1.0 }),
            ends: None,
        };
        let seam = NamedEdge {
            curve: Some(EdgeCurve::Line { origin: [12.5, 20.0, 0.0], direction: [0.0, 0.0, 1.0] }),
            ends: Some(([12.5, 20.0, 2.0], [12.5, 20.0, 8.0])),
        };
        let arc = NamedEdge { ends: Some(([12.5, 20.0, 8.0], [7.5, 20.0, 8.0])), ..circle(8.0, 2.5) };
        let band = |t: &str, x: f64, radius: f64, around: Option<Vec<NamedEdge>>| StoredFace {
            record: None,
            face: TaggedFace {
                tags: tag(t),
                surface: Some(Surface::Cone { centre: [x, 20.0, 0.0], axis: [0.0, 0.0, 1.0], major: [0.0, 1.0, 0.0], radius, ratio: 1.0, sine: 0.0, cosine: -1.0 }),
            },
            forward: true,
            alone: None,
            around,
            borders: None, outline: None,
        };
        let cylinder = |t: &str, around: Option<Vec<NamedEdge>>| band(t, 10.0, 2.5, around);
        let moved = NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [11.0, 20.0, 2.0], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 2.5, ratio: 1.0 }), ends: None };
        let plane = StoredFace {
            record: None,
            face: TaggedFace { tags: tag("p"), surface: Some(Surface::Plane { origin: [0.0; 3], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) },
            forward: true,
            alone: None,
            around: None,
            borders: None, outline: None,
        };
        let faces = vec![
            cylinder("a", Some(vec![circle(2.0, 2.5), circle(8.0, 2.5)])),
            // the same face in a second blob
            cylinder("a", Some(vec![circle(8.0, 2.5), circle(2.0, 2.5)])),
            cylinder("b", Some(vec![circle(2.0, 2.5), seam, circle(8.0, 2.5)])),
            cylinder("c", Some(vec![circle(2.0, 2.5), arc])),
            cylinder("d", None),
            cylinder("e", Some(vec![circle(2.0, 2.5), circle(8.0, 2.5)])),
            cylinder("e", Some(vec![circle(2.0, 2.5), circle(6.0, 2.5)])),
            cylinder("f", Some(vec![circle(2.0, 2.5), circle(8.0, 2.5)])),
            band("f", 11.0, 2.5, Some(vec![moved.clone(), moved])),
            cylinder("g", Some(vec![circle(2.0, 2.5), circle(8.0, 2.5)])),
            band("g", 10.0, 3.0, Some(vec![circle(2.0, 3.0), circle(8.0, 3.0)])),
            plane,
        ];
        // half way along, on the cylinder
        assert_eq!(placed(&faces, &tag("a"), 2.5, true), Ok((None, [10.0, 22.5, 5.0])));
        // away from the seam
        assert_eq!(placed(&faces, &tag("b"), 2.5, true), Ok((None, [7.5, 20.0, 5.0])));
        // a face the file keeps with another radius was set to the thread's: a bore gets
        // narrower along its outward normal, a shaft thinner against it
        assert_eq!(placed(&faces, &tag("a"), 2.0, true), Ok((Some(([10.0, 22.5, 5.0], 0.5)), [10.0, 22.0, 5.0])));
        assert_eq!(placed(&faces, &tag("a"), 2.0, false), Ok((Some(([10.0, 22.5, 5.0], -0.5)), [10.0, 22.0, 5.0])));
        // copies of two lengths: half way along what they share
        assert_eq!(placed(&faces, &tag("e"), 2.5, true), Ok((None, [10.0, 22.5, 4.0])));
        assert_eq!(placed(&faces, &tag("f"), 2.5, true), Err("face stored in several places"));
        assert_eq!(placed(&faces, &tag("g"), 2.0, true), Err("face of several other diameters"));
        assert_eq!(placed(&faces, &tag("c"), 2.5, true), Err("face no whole cylinder"));
        assert_eq!(placed(&faces, &tag("d"), 2.5, true), Err("face without edges"));
        assert_eq!(placed(&faces, &tag("p"), 2.5, true), Err("face no cylinder"));
        assert_eq!(placed(&faces, &tag("x"), 2.5, true), Err("face not stored"));

        let h = History {
            features: vec![Feature::Offset { name: "Thread1 (size)".into(), faces: vec![[10.0, 22.5, 5.0]], distance: "0.5 mm".into() }],
            ..History::default()
        };
        assert_eq!(h.written(7, 2)[0], json!({ "type": "offset_face", "id": 7, "name": "Thread1 (size)", "faces": [[10.0, 22.5, 5.0]], "distance": "0.5 mm", "component": 2 }));
        let h = History {
            features: vec![Feature::Thread { name: "Thread1".into(), face: [10.0, 22.5, 5.0], designation: "M6x1".into(), class: "6H".into(), series: "iso_metric_coarse" }],
            ..History::default()
        };
        assert_eq!(h.written(7, 2)[0], json!({
            "type": "thread", "id": 7, "name": "Thread1", "face": [10.0, 22.5, 5.0], "designation": "M6x1", "series": "iso_metric_coarse", "class": "6H",
            "continuous_flanks": true, "cone_tip": true, "component": 2,
        }));
        // where a groove runs: from the end the axis points away from, a quarter turn ahead
        // of the reference direction
        let turn = thread_face(&faces, &tag("a"), 2.5, true).unwrap().turn.unwrap();
        assert_eq!((turn.axis, turn.length), ([0.0, 0.0, 1.0], 6.0));
        assert_eq!((turn.start, turn.ahead), ([10.0, 20.0, 2.0], [-1.0, 0.0, 0.0]));
    }

    #[test]
    fn the_end_of_a_threads_face_moves_along_the_chamfer_beside_it() {
        let circle = |z: f64, radius: f64| NamedEdge {
            curve: Some(EdgeCurve::Ellipse { centre: [1.0, 2.0, z], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius, ratio: 1.0 }),
            ends: None,
        };
        let cone = StoredFace {
            record: None,
            borders: None,
            outline: None,
            face: TaggedFace {
                tags: Vec::new(),
                surface: Some(Surface::Cone { centre: [1.0, 2.0, 7.7], axis: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 1.5, ratio: 1.0, sine: -0.5f64.sqrt(), cosine: 0.5f64.sqrt() }),
            },
            forward: true,
            alone: None,
            around: Some(vec![circle(7.7, 1.5), circle(8.0, 1.2)]),
        };
        let end = |h: f64, base: [f64; 3]| cone_end(std::slice::from_ref(&cone), base, [0.0, 0.0, 1.0], (h, 1.5), 1.4635);
        assert!((end(7.7, [1.0, 2.0, 0.0]) - 7.7365).abs() < 1e-9);
        // the other end has no chamfer, and a cone on another axis is none of this face's
        assert_eq!((end(0.0, [1.0, 2.0, 0.0]), end(7.7, [0.0; 3])), (0.0, 7.7));
    }

    #[test]
    fn a_modelled_threads_groove_is_half_a_pitch_wide_at_the_pitch_diameter() {
        let (meta, bulk) = thread_streams(true, true, false, "M6x1");
        let meta = structure::meta(&meta).unwrap();
        let t = ThreadRecord { major: 0.6, minor: 0.5, middle: 0.55, pitch: 0.1, ..thread_record(&Design::new(&meta, &bulk).unwrap(), 10).unwrap() };
        let turn = ThreadTurn { start: [0.0, 0.0, 5.0], axis: [0.0, 0.0, 1.0], ahead: [1.0, 0.0, 0.0], length: 10.0 };
        let corners = |sketch: &Value| -> Vec<V2> { sketch["points"].as_array().unwrap()[1..].iter().map(|p| [0, 1].map(|k| p["pos"][k].as_f64().unwrap())).collect() };
        for external in [true, false] {
            let t = ThreadRecord { external, ..t.clone() };
            let ([origin, out, up], sketch, turns) = thread_groove(&t, &turn, 8.0);
            assert_eq!((origin, out, up), (turn.start, [if external { -1.0 } else { 1.0 }, 0.0, 0.0], turn.axis));
            assert!((turns - 10.0).abs() < 1e-9);
            let p = corners(&sketch);
            // the width where the flank p1 p2 passes the pitch radius, one pitch below the face
            let k = (2.75 - p[0][0]) / (p[1][0] - p[0][0]);
            let low = p[0][1] + k * (p[1][1] - p[0][1]);
            assert!((low + 1.25).abs() < 1e-9, "{low}");
            assert!((p[3][1] + p[0][1] + 2.0).abs() < 1e-9);
            // wider towards the open side, from the minor to the major diameter and past it
            let wide = [p[3][1] - p[0][1], p[2][1] - p[1][1]];
            assert_eq!(wide[1] > wide[0], external);
            assert!((p[0][0] - if external { 2.5 } else { 2.45 }).abs() < 1e-9 && (p[1][0] - if external { 3.05 } else { 3.0 }).abs() < 1e-9);
            let (plane, ring, inside) = thread_ring(&t, &turn, 2.0);
            assert_eq!(plane[0], [0.0, 0.0, 7.0]);
            // the profile is on the plane whose normal is the axis: it goes along the face
            assert_eq!(cross(plane[1], plane[2]), turn.axis);
            assert_eq!([0, 1].map(|k| ring["curves"][k]["r"].as_f64().unwrap()), [2.4, 3.1]);
            assert!(inside[0] > 2.4 && inside[0] < 3.1);
        }
    }

    /// A hole's fields as the class version `class` writes them, 3 to 7, with a point of class
    /// version 3.
    fn hole_streams_of(class: u32, saved: bool, tap: u32, shape: u32, placement: u32, depth: Option<u64>) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, s8, streams};
        let version = 8;
        let slot = |id: Option<u64>| id.map_or(vec![0], |id| plain(id, version));
        let mut hole = vec![0, saved as u8];
        if saved {
            hole.extend(1u32.to_le_bytes());
            hole.extend(s8("SavedHoleDepthInNonDistanceExtentsCase"));
            hole.extend(s8("IntrinsicMetaTypedouble"));
            hole.extend(1.2f64.to_le_bytes());
        }
        if class >= 5 {
            hole.extend(tap.to_le_bytes());
        }
        hole.extend(&[1, 1, 0, 0][..if class >= 4 { 4 } else { 3 }]);
        hole.extend(1u32.to_le_bytes());
        (0..if class >= 4 { 4 } else { 0 }).for_each(|_| hole.extend(s16("")));
        hole.extend(shape.to_le_bytes());
        hole.push((class == 4) as u8);
        hole.extend(placement.to_le_bytes());
        hole.extend(0u32.to_le_bytes());
        // counterbore depth and diameter, countersink angle and diameter
        for item in [(shape == 1).then_some(20), (shape == 1).then_some(21), (shape == 2).then_some(22), (shape == 2).then_some(23)] {
            hole.extend(slot(item));
        }
        hole.extend(1u32.to_le_bytes());
        hole.extend(plain(30, version));
        // plane, depth, diameter, bodies, second point, two distances, two edges, thread, tip
        for item in [Some(31), depth, Some(25), None, (placement == 1).then_some(30), None, None, None, None] {
            hole.extend(slot(item));
        }
        if class >= 4 {
            hole.extend(slot(None));
        }
        hole.extend(slot(Some(26)));
        let mut point = vec![0; 23];
        [1.0f64, 2.0, 0.6].iter().for_each(|v| point.extend(v.to_le_bytes()));
        point.extend(17u32.to_le_bytes());
        let mut plane = vec![0, 0];
        plane.extend(8u32.to_le_bytes());
        [0.0f64, 0.0, 0.0, 0.0, 0.0, 1.0].iter().for_each(|v| plane.extend(v.to_le_bytes()));
        let item = |id| ("D91D429C-0000-0000-0000-000000000000", id, "", vec![0, 0]);
        streams(
            version,
            &[
                ("1C037A07-0000-0000-0000-000000000000", 10, "", hole),
                item(20), item(21), item(22), item(23), item(24), item(25), item(26),
                ("69EE2FA7-0000-0000-0000-000000000000", 30, "", point),
                ("F2A7590D-0000-0000-0000-000000000000", 31, "", plane),
            ],
            &[],
        )
    }

    fn hole_streams(saved: bool, tap: u32, shape: u32, placement: u32, depth: Option<u64>) -> (Vec<u8>, Vec<u8>) {
        hole_streams_of(7, saved, tap, shape, placement, depth)
    }

    /// Hole 616 of `Chip Hook.f3d` and its thread 663 (`1/4-20 UNC`, `1B`).
    #[test]
    fn a_tapped_hole_is_as_wide_as_its_threads_minor_diameter() {
        let thread = ThreadRecord {
            external: false,
            entries: 0,
            class: "1B".into(),
            designation: "1/4-20 UNC".into(),
            full: true,
            major: 0.635,
            minor: 0.51181,
            modelled: false,
            pitch: 0.127,
            middle: 0.55245,
            far: false, hole: Some(616),
            items: [None, None],
            faces: vec![1],
        };
        assert_eq!(tapped_bore(Some(2), Some((5, Some(&thread)))), Ok(Some(0.51181)));
        // a tap kind that was never set: the thread says it
        assert_eq!(tapped_bore(None, Some((3, Some(&thread)))), Ok(Some(0.51181)));
        // a modelled thread cuts its groove behind the hole
        assert_eq!(tapped_bore(Some(2), Some((5, Some(&ThreadRecord { modelled: true, ..thread.clone() })))), Ok(Some(0.51181)));
        // a simple hole, a clearance hole, an older class version without a thread
        for tap in [Some(0), Some(1), None] {
            assert_eq!(tapped_bore(tap, None), Ok(None));
        }
        let refused = |tap: Option<u32>, thread: Option<(u32, Option<&ThreadRecord>)>| tapped_bore(tap, thread).unwrap_err().0;
        assert_eq!(refused(Some(2), None), "no thread");
        assert_eq!(refused(Some(2), Some((0, None))), "thread of class version 0");
        for (other, what) in [
            (ThreadRecord { external: true, ..thread.clone() }, "thread of a shaft"),
            (ThreadRecord { minor: f64::NAN, ..thread.clone() }, "thread of a shaft"),
        ] {
            assert_eq!(refused(Some(2), Some((5, Some(&other)))), what);
        }
    }

    #[test]
    fn a_hole_gives_its_kind_its_items_its_points_and_its_plane() {
        let (meta, bulk) = hole_streams(false, 0, 1, 1, Some(24));
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let h = hole_fields(&design, 10, 7).unwrap();
        assert_eq!((h.tap, h.flags, h.shape, h.along, h.placement), (Some(0), [1, 1, 0, 0], 1, false, 1));
        assert_eq!((h.counterbore, h.countersink), ([Some(20), Some(21)], [None, None]));
        assert_eq!((h.points, h.plane, h.depth, h.diameter, h.second), (vec![30], Some(31), Some(24), Some(25), Some(30)));
        assert_eq!((h.distances, h.edges, h.thread, h.tip), ([None, None], [None, None], None, Some(26)));
        assert_eq!(hole_point(&design, 30), Some(([1.0, 2.0, 0.6], 17)));
        assert_eq!(hole_normal(&design, 31), Some([0.0, 0.0, 1.0]));
        // the builder's classes are of version 2: such a hole is not read
        assert!(hole_record(&design, 10).is_none());

        // without a depth the saved depth stands before the tap kind
        let (meta, bulk) = hole_streams(true, 2, 2, 0, None);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let h = hole_fields(&design, 10, 7).unwrap();
        assert_eq!((h.tap, h.shape, h.placement, h.depth, h.second), (Some(2), 2, 0, None, None));
        assert_eq!((h.counterbore, h.countersink), ([None, None], [Some(22), Some(23)]));
    }

    #[test]
    fn a_hole_of_an_older_class_version_is_read_without_what_it_does_not_hold() {
        for class in [3, 4, 5] {
            // 275: a tap kind that was never set
            let (meta, bulk) = hole_streams_of(class, false, 275, 1, 1, Some(24));
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            let h = hole_fields(&design, 10, class).unwrap();
            assert_eq!((h.tap, h.flags, h.shape, h.along, h.placement), (None, [1, 1, 0, 0], 1, class == 4, 1), "{class}");
            assert_eq!((h.points, h.plane, h.depth, h.diameter, h.second, h.thread, h.tip), (vec![30], Some(31), Some(24), Some(25), Some(30), None, Some(26)));
            // as another class version nothing of it is where it should be
            assert!(hole_fields(&design, 10, if class == 3 { 4 } else { 3 }).is_none(), "{class}");
        }
    }

    #[test]
    fn a_stored_point_is_a_holes_place_when_it_has_the_distance_already() {
        let (near, normal) = ([5.0, 2.0, 1.0], [0.0, 0.0, 1.0]);
        // from a line or a face at x = 2, also above the hole's plane, from either side
        assert!(is_off(near, normal, [2.0, 0.0, 1.0], [1.0, 0.0, 0.0], 3.0));
        assert!(is_off(near, normal, [2.0, 9.0, 4.0], [-1.0, 0.0, 0.0], 3.0));
        assert!(!is_off(near, normal, [2.0, 0.0, 1.0], [1.0, 0.0, 0.0], 2.9));
        // a face that leans over the plane
        assert!(!is_off([3.0, 0.0, 0.0], normal, [0.0; 3], [0.6, 0.0, 0.8], 1.8));
    }

    #[test]
    fn a_holes_second_point_may_lie_along_its_axis_only() {
        let (first, normal) = ([5.0, 2.0, 1.0], [0.0, 0.0, 1.0]);
        assert!(on_axis(first, first, normal) && on_axis(first, [5.0, 2.0, -20.5], normal));
        assert!(!on_axis(first, [5.0, 2.02, 1.0], normal));
    }

    /// Hole 377774 of `OneRing_v2.f3d`: 6 mm, 60 degrees, on a hole of 1 mm.
    #[test]
    fn a_countersink_ends_where_it_is_as_wide_as_its_hole() {
        assert!((cone_depth(0.6, 0.1, PI / 3.0) - 0.433_012_701_892_219_3).abs() < 1e-12);
    }

    #[test]
    fn a_holes_point_stands_where_its_class_version_has_it() {
        use crate::structure::tests::streams;
        for (version, before) in [(0, 18), (1, 19), (2, 23), (3, 23)] {
            let mut point = vec![0; before];
            [1.0f64, 2.0, 0.6].iter().for_each(|v| point.extend(v.to_le_bytes()));
            point.extend(6u32.to_le_bytes());
            let (meta, bulk) = streams(8, &[("69EE2FA7-0000-0000-0000-000000000000", 30, "", point)], &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            assert_eq!(hole_point_fields(&design, 30, version), Some(([1.0, 2.0, 0.6], 6)), "{version}");
            assert_eq!(hole_point_fields(&design, 30, 4), None);
        }
    }

    /// A chamfer of class version 2 with the byte B and one set, and that set: the lead
    /// byte, the kind, the byte behind the lead, the slots of its angle, distance and second
    /// distance, the three slots of its holders.
    fn chamfer_streams(b: u8, lead: u8, kind: u32, marked: u8, slots: [Option<u64>; 3], holders: [Option<u64>; 3]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let slot = |id: Option<u64>| id.map_or(vec![0], |id| plain(id, version));
        let mut chamfer = vec![0, 0];
        chamfer.extend(1u32.to_le_bytes());
        chamfer.push(b);
        chamfer.extend(2u32.to_le_bytes());
        for pick in [1u64, 2] {
            chamfer.extend(pick.to_le_bytes());
            chamfer.extend(1u16.to_le_bytes());
        }
        chamfer.extend(1u32.to_le_bytes());
        chamfer.extend(plain(11, version));
        chamfer.extend(1u32.to_le_bytes());
        chamfer.extend(plain(12, version));
        chamfer.extend(s16("00000000-0000-0000-0000-000000000000"));
        let mut set = vec![0, 0, lead, marked];
        slots.iter().for_each(|s| set.extend(slot(*s)));
        set.extend(kind.to_le_bytes());
        holders.iter().for_each(|h| set.extend(slot(*h)));
        set.extend(1u32.to_le_bytes());
        set.extend([1, 0, 0]);
        streams(
            version,
            &[
                ("F757D611-0000-0000-0000-000000000000", 10, "", chamfer),
                ("0D383DB2-0000-0000-0000-000000000000", 11, "", set),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", vec![0, 0]),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 20, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 21, "", vec![0, 0]),
            ],
            &[],
        )
    }

    #[test]
    fn a_chamfer_gives_its_sets_with_kind_distance_and_edges() {
        let read = |b, lead, kind, marked, slots, holders| {
            let (meta, bulk) = chamfer_streams(b, lead, kind, marked, slots, holders);
            let meta = structure::meta(&meta).unwrap();
            chamfer_sets(&Design::new(&meta, &bulk).unwrap(), 10)
        };
        let set = |lead, edges, faces: Option<u64>| ChamferSet { kind: 1, distance: Some(20), second: None, angle: None, marked: false, lead: Some(lead), edges, faces, others: false };
        let one = [None, Some(20), None];
        // equal distance on edges
        assert_eq!(read(1, 1, 1, 0, one, [Some(12), None, None]), Some((1, vec![set(1, Some(12), None)])));
        // the two bytes whose 0 is not understood come out as they are
        assert_eq!(read(0, 0, 1, 0, one, [Some(12), None, None]), Some((0, vec![set(0, Some(12), None)])));
        // two distances; distance and angle, with the byte that is 1 in some
        assert_eq!(read(1, 1, 2, 0, [None, Some(20), Some(21)], [Some(12), None, None]), Some((1, vec![ChamferSet { kind: 2, second: Some(21), ..set(1, Some(12), None) }])));
        for marked in [0, 1] {
            let angle = ChamferSet { kind: 3, angle: Some(21), marked: marked == 1, ..set(1, Some(12), None) };
            assert_eq!(read(1, 1, 3, marked, [Some(21), Some(20), None], [Some(12), None, None]), Some((1, vec![angle])));
        }
        assert_eq!(read(1, 1, 3, 2, [Some(21), Some(20), None], [Some(12), None, None]), None);
        // faces: alone, and beside edges
        assert_eq!(read(1, 1, 1, 0, one, [None, Some(13), None]), Some((1, vec![set(1, None, Some(13))])));
        assert_eq!(read(1, 1, 1, 0, one, [Some(12), Some(13), None]), Some((1, vec![set(1, Some(12), Some(13))])));
        // a slot that names something that is no holder: not read
        assert_eq!(read(1, 1, 1, 0, one, [Some(20), None, None]), None);
    }

    #[test]
    fn the_first_distance_is_on_the_face_to_the_left_of_the_edge() {
        let plane = |origin: [f64; 3], normal: [f64; 3]| StoredFace {
            record: None,
            face: TaggedFace { tags: vec![("9".into(), vec![301])], surface: Some(Surface::Plane { origin, normal, u: [0.0, 1.0, 0.0] }) },
            forward: true,
            alone: None,
            around: None,
            borders: None, outline: None,
        };
        // the edge along y through the origin between a top (z) and a side (x); the chamfer
        // goes from (-a, 0) on the top to (0, -b) on the side
        let cut = |a: f64, b: f64| {
            let long = a.hypot(b);
            plane([-a, 5.0, 0.0], [b / long, 0.0, a / long])
        };
        let (top, side) = ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let (on, back) = ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]);
        let first = |along, second, stored: &[&StoredFace]| first_face([0.0; 3], along, [top, side], 2.0, second, false, stored);
        let one = Second::Distance(1.0);
        // seen from outside the top is on the left of an edge that runs along y, the side of
        // one that runs back; the chamfer's own face shows it, or is not stored
        assert_eq!(first(on, one, &[&cut(2.0, 1.0)]), Some((0, true, true)));
        assert_eq!(first(back, one, &[&cut(1.0, 2.0)]), Some((1, true, true)));
        assert_eq!(first(on, one, &[&cut(3.0, 1.0)]), Some((0, true, false)));
        assert_eq!(first(back, one, &[]), Some((1, true, false)));
        // a stored face that says otherwise; both, of which one fits
        assert_eq!(first(on, one, &[&cut(1.0, 2.0)]), None);
        assert_eq!(first(on, one, &[&cut(1.0, 2.0), &cut(2.0, 1.0)]), Some((0, true, true)));
        // the angle is the one at the face with the distance
        let turn = 60f64.to_radians();
        assert_eq!(first(on, Second::Angle(turn), &[&cut(2.0, 2.0 * turn.tan())]), Some((0, true, true)));
        assert_eq!(first(back, Second::Angle(turn), &[&cut(2.0 * turn.tan(), 2.0)]), Some((1, true, true)));
        // an inner corner, where the chamfer fills: the faces lie on the other sides of the edge
        let fill = |a: f64, b: f64| {
            let long = a.hypot(b);
            plane([a, 0.0, 0.0], [b / long, 0.0, a / long])
        };
        assert_eq!(first(back, one, &[&fill(2.0, 1.0)]), Some((0, false, true)));
        assert_eq!(first(on, one, &[&fill(1.0, 2.0)]), Some((1, false, true)));
        // faces that run on smoothly have no corner
        assert_eq!(first_face([0.0; 3], on, [top, top], 2.0, one, false, &[]), None);
        // a round edge: a cone from 2 mm inwards on the end of a rod of 5 mm to 1 mm down its wall
        let cone = |radius: f64, sine: f64, cosine: f64| StoredFace {
            face: TaggedFace { tags: vec![], surface: Some(Surface::Cone { centre: [0.0; 3], axis: top, major: side, radius, ratio: 1.0, sine, cosine }) },
            ..plane([0.0; 3], top)
        };
        let long = 5f64.sqrt();
        let (bevel, at) = (cone(3.0, -2.0 / long, 1.0 / long), [5.0, 0.0, 0.0]);
        assert_eq!(normal_at(&bevel, [3.0, 0.0, 0.0]), Some([1.0 / long, 0.0, 2.0 / long]));
        assert_eq!(first_face(at, on, [top, side], 2.0, one, false, &[&bevel]), Some((0, true, true)));
        assert_eq!(first_face(at, back, [top, side], 2.0, one, false, &[&bevel]), None);
        // a set with the byte X of 1 has the first distance on the other face
        assert_eq!(first_face([0.0; 3], back, [top, side], 2.0, one, true, &[&cut(2.0, 1.0)]), Some((0, true, true)));
        assert_eq!(first_face([0.0; 3], on, [top, side], 2.0, one, true, &[&cut(2.0, 1.0)]), None);
        assert_eq!(first_face([0.0; 3], on, [top, side], 2.0, one, true, &[]), Some((1, true, false)));
        // normals of which the sign is not told get the ones the chamfer's face lies between
        for told in [[top, side], [[0.0, 0.0, -1.0], side], [top, [-1.0, 0.0, 0.0]]] {
            assert_eq!(signed_normals([0.0; 3], on, told, 2.0, one, &[&cut(2.0, 1.0)]), Some([top, side]));
        }
        assert_eq!(signed_normals([0.0; 3], on, [top, side], 2.0, one, &[]), None);
        // SolidCraft's own first face is the higher one, the other needs `flip`
        assert_eq!([0, 1].map(|f| asked([top, side], f, true)), [Some(Asked::Plain), Some(Asked::Flipped)]);
        // of two upright faces it is the one whose boundary runs downwards, the other takes the
        // sizes in each other's place; a level edge between such faces is not told
        assert_eq!([0, 1].map(|f| asked([side, on], f, true)), [Some(Asked::Swapped), Some(Asked::Plain)]);
        assert_eq!([0, 1].map(|f| asked([side, on], f, false)), [Some(Asked::Plain), Some(Asked::Swapped)]);
        let tilted = [0.8, 0.0, 0.6];
        assert_eq!(asked([tilted, [-0.8, 0.0, 0.6]], 0, true), None);
        // the normals at the edge, a cylinder's too
        assert_eq!(normal_at(&cut(2.0, 1.0), [0.0; 3]), None);
        assert_eq!(normal_at(&plane([3.0, 0.0, 0.0], top), [0.0; 3]), Some(top));
        let round = StoredFace {
            face: TaggedFace { tags: vec![], surface: Some(Surface::Cone { centre: [0.0, 0.0, -3.0], axis: top, major: side, radius: 2.0, ratio: 1.0, sine: 0.0, cosine: 1.0 }) },
            ..plane([0.0; 3], top)
        };
        assert_eq!(normal_at(&round, [0.0, 2.0, 0.0]), Some([0.0, 1.0, 0.0]));
        assert_eq!(normal_at(&round, [0.0, 2.1, 0.0]), None);
        // the faces at an edge, each once; a body's face says which side is out, not its copy
        let y = [0.0, 1.0, 0.0];
        let other = StoredFace { forward: false, ..plane([0.0; 3], top) };
        let copy = StoredFace { alone: Some(vec![]), ..other.clone() };
        let faces = [copy, plane([4.0, 0.0, 0.0], top), plane([0.0; 3], side), plane([1.0, 0.0, 0.0], side), plane([0.0; 3], y)];
        let down = top.map(|c: f64| -c);
        assert_eq!(edge_normals(faces.iter(), [0.0; 3], y), [(top, true), (side, true)]);
        assert_eq!(edge_normals(faces[..1].iter(), [0.0; 3], y), [(down, true)]);
        assert!(!edge_normals([faces[1].clone(), other].iter(), [0.0; 3], y)[0].1);
        // the edges of a face kept alone: a line and a circle by their middles; not another
        // point, a curve of another kind, nor a face whose edges are not told
        let ends = |m: [f64; 3]| Some(([m[0], m[1] - 1.0, m[2]], [m[0], m[1] + 1.0, m[2]]));
        let line = NamedEdge { curve: Some(EdgeCurve::Line { origin: [0.0; 3], direction: y }), ends: ends([0.0; 3]) };
        let circle = |ratio: f64| NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [9.0, 0.0, 0.0], normal: top, major: side, radius: 3.0, ratio }), ends: None };
        let kept = |e: NamedEdge, at: [f64; 3]| StoredFace { alone: Some(vec![e]), borders: Some(vec![at]), ..plane([0.0; 3], top) };
        assert_eq!(border_along(&[kept(line.clone(), [0.0; 3])], [0.0; 3]), Some((y, true)));
        assert_eq!(border_along(&[kept(NamedEdge { ends: line.ends.map(|(a, b)| (b, a)), ..line.clone() }, [0.0; 3])], [0.0; 3]), Some((back, true)));
        assert_eq!(border_along(&[kept(line.clone(), [0.0; 3])], [0.0, 0.5, 0.0]), None);
        assert_eq!(border_along(&[kept(circle(1.0), [12.0, 0.0, 0.0])], [12.0, 0.0, 0.0]), Some((y, false)));
        assert_eq!(border_along(&[kept(circle(0.5), [12.0, 0.0, 0.0])], [12.0, 0.0, 0.0]), None);
        assert_eq!(border_along(&[StoredFace { borders: None, ..kept(line.clone(), [0.0; 3]) }], [0.0; 3]), None);
        let across = NamedEdge { curve: Some(EdgeCurve::Line { origin: [0.0; 3], direction: side }), ends: Some(([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0])) };
        assert_eq!(border_along(&[kept(line, [0.0; 3]), kept(across, [0.0; 3])], [0.0; 3]), None);
    }

    /// A holder (10) of one selection (11) that keeps the copies `copies`, each (class, the
    /// f64s, bytes behind its layout).
    fn edge_streams(copies: &[(&str, &[f64], usize)]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let mut holder = vec![0, 0];
        holder.extend(1u32.to_le_bytes());
        holder.extend(plain(11, version));
        let mut selection = vec![0, 0, 0];
        selection.extend(plain(12, version));
        selection.extend(1u32.to_le_bytes());
        (0..2).for_each(|_| selection.extend(s16("00000000-0000-0000-0000-000000000000")));
        for n in [2, 0, copies.len() as u32] {
            selection.extend(n.to_le_bytes());
        }
        (0..copies.len()).for_each(|k| selection.extend(plain(20 + k as u64, version)));
        let classes: Vec<String> = copies.iter().map(|c| format!("{}-0000-0000-0000-000000000000", c.0)).collect();
        let mut objects = vec![
            ("2CA5A1CD-0000-0000-0000-000000000000", 10, "", holder),
            ("5662F619-0000-0000-0000-000000000000", 11, "", selection),
            ("7ACC2A03-0000-0000-0000-000000000000", 12, "", vec![0, 0]),
        ];
        for (k, (_, numbers, more)) in copies.iter().enumerate() {
            let mut copy = vec![0, 0];
            numbers.iter().for_each(|v| copy.extend(v.to_le_bytes()));
            copy.extend([0, 0, 0, 1, 0]);
            copy.extend(vec![7; *more]);
            objects.push((classes[k].as_str(), 20 + k as u64, "", copy));
        }
        streams(version, &objects, &[])
    }

    #[test]
    fn an_edge_gives_a_point_for_each_copy_whatever_its_length() {
        let read = |copies: &[(&str, &[f64], usize)]| {
            let (meta, bulk) = edge_streams(copies);
            let meta = structure::meta(&meta).unwrap();
            edge_points(&Design::new(&meta, &bulk).unwrap(), None, 10).map_err(|e| e.0)
        };
        let line: &[f64] = &[1.0, 0.0, 0.0, 0.0, 2.0, 0.0];
        let half: &[f64] = &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.5, 0.0, std::f64::consts::PI];
        assert_eq!(read(&[(STRAIGHT_EDGE, line, 0)]), Ok(vec![[10.0, 10.0, 0.0]]));
        assert_eq!(read(&[(STRAIGHT_EDGE, line, 20)]), Ok(vec![[10.0, 10.0, 0.0]]));
        assert_eq!(read(&[(CIRCULAR_EDGE, half, 2000), (STRAIGHT_EDGE, line, 0)]), Ok(vec![[0.0, 5.0, 10.0], [10.0, 10.0, 0.0]]));
        assert_eq!(read(&[(STRAIGHT_EDGE, &line[..5], 0)]), Err("edge copy of another length"));
        // a pick that is stored nowhere
        assert_eq!(read(&[]), Err("edge not stored"));
    }

    /// A spline edge's copy behind its head: of
    /// `degree`, with `knots`, `weights` and control `points`, from `start` to `end`.
    fn spline_copy(degree: u32, knots: &[f64], weights: &[f64], points: &[[f64; 3]], start: f64, end: f64) -> Vec<u8> {
        let mut d = vec![0, 0, 0, 0];
        d.extend(degree.to_le_bytes());
        d.extend(1e-9f64.to_le_bytes());
        let flat: Vec<f64> = points.iter().flatten().copied().collect();
        for (count, list) in [(knots.len(), knots), (weights.len(), weights), (points.len(), &flat[..])] {
            [count as u32, count as u32, 8].iter().for_each(|n| d.extend(n.to_le_bytes()));
            list.iter().for_each(|v| d.extend(v.to_le_bytes()));
        }
        d.extend(1e-12f64.to_le_bytes());
        d.extend([1, 1]);
        d.extend(start.to_le_bytes());
        d.extend(end.to_le_bytes());
        d.extend([0, 0, 0, 1, 0]);
        d
    }

    #[test]
    fn an_ellipse_edge_gives_the_point_at_its_middle_angle() {
        let read = |numbers: &[f64]| {
            let (meta, bulk) = edge_streams(&[(ELLIPSE_EDGE, numbers, 0)]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            edge_middle(&design, 11, 20).map_err(|e| e.0)
        };
        // centre, the two axes (the second is no normal), the two radii, from 0 to a quarter turn
        let quarter = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0, 0.0, PI / 2.0];
        let (at, along) = read(&quarter).unwrap();
        let h = 0.5f64.sqrt();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        assert!(near(at, [10.0, 20.0 * h, 10.0 * h]), "{at:?}");
        let long = (4.0 * h * h + h * h).sqrt();
        assert!(near(along, [0.0, -2.0 * h / long, h / long]), "{along:?}");
        // a whole ellipse: the point opposite its start, on no other edge
        let whole = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 1.0, 0.0, TAU];
        assert!(near(read(&whole).unwrap().0, [-20.0, 0.0, 0.0]));
        // axes that are not at right angles, a radius of 0, no sweep
        let mut skew = quarter;
        skew[6..9].copy_from_slice(&[0.0, 1.0, 0.0]);
        assert_eq!(read(&skew).map(|_| ()), Err("ellipse edge"));
        let mut thin = quarter;
        thin[10] = 0.0;
        assert_eq!(read(&thin).map(|_| ()), Err("ellipse edge"));
        let mut none = quarter;
        none[12] = 0.0;
        assert_eq!(read(&none).map(|_| ()), Err("ellipse edge"));
        assert_eq!(read(&quarter[..12]).map(|_| ()), Err("ellipse edge"));
    }

    #[test]
    fn a_spline_edge_gives_the_point_at_its_middle_parameter() {
        let middle = |d: &[u8]| spline_edge_middle(&mut Cursor { d, p: 2 });
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
        // a parabola by three points: at 1/2 it is a quarter of the ends and half the middle
        let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let points = [[0.0, 0.0, 1.0], [1.0, 2.0, 1.0], [2.0, 0.0, 1.0]];
        let (at, along) = middle(&spline_copy(2, &knots, &[], &points, 0.0, 1.0)).unwrap();
        assert!(near(at, [10.0, 10.0, 10.0]), "{at:?}");
        assert!(near(along, [1.0, 0.0, 0.0]), "{along:?}");
        // the edge is the part between its parameters: its middle is at 1/4
        let (at, _) = middle(&spline_copy(2, &knots, &[], &points, 0.0, 0.5)).unwrap();
        assert!(near(at, [5.0, 7.5, 10.0]), "{at:?}");
        // rational: a quarter circle of radius 1 about the origin
        let h = 0.5f64.sqrt();
        let arc = [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
        let (at, along) = middle(&spline_copy(2, &knots, &[1.0, h, 1.0], &arc, 0.0, 1.0)).unwrap();
        assert!(near(at, [10.0 * h, 10.0 * h, 0.0]), "{at:?}");
        assert!(near(along, [-h, h, 0.0]), "{along:?}");
        // several spans with inner knots: a straight spline keeps its points on the line
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0, 2.0];
        let line: Vec<[f64; 3]> = [0.0, 1.0, 3.0, 5.0, 6.0].iter().map(|x| [*x / 3.0, 0.0, 0.0]).collect();
        let (at, _) = middle(&spline_copy(3, &knots, &[], &line, 0.0, 2.0)).unwrap();
        assert!(near(at, [10.0, 0.0, 0.0]), "{at:?}");
        let (at, _) = middle(&spline_copy(3, &knots, &[], &line, 1.0, 2.0)).unwrap();
        assert!(near(at, [15.0, 0.0, 0.0]), "{at:?}");
        // lists that do not fit: knots, weights, a range outside the knots, a still curve
        assert!(middle(&spline_copy(3, &knots[1..], &[], &line, 0.0, 2.0)).is_none());
        assert!(middle(&spline_copy(3, &knots, &[1.0], &line, 0.0, 2.0)).is_none());
        assert!(middle(&spline_copy(3, &knots, &[], &line, 0.0, 2.5)).is_none());
        assert!(middle(&spline_copy(3, &knots, &[], &line, 1.0, 1.0)).is_none());
        assert!(middle(&spline_copy(3, &knots, &[], &[[1.0; 3]; 5], 0.0, 2.0)).is_none());
    }

    #[test]
    fn a_chain_byte_of_0_comes_out_beside_the_edges() {
        assert_eq!(tangent_chain_of(&[0, 0, 0, 1, 0, 1, 0, 0], 9), Some(false));
        assert_eq!(tangent_chain_of(&[0, 0, 0, 1, 0, 0, 0, 0], 9), Some(true));
        assert_eq!(tangent_chain_of(&[0, 0, 0, 1, 0, 2, 0, 0], 9), None);
        assert_eq!(tangent_chain_of(&[0, 0, 0, 0, 0, 1, 0, 0], 9), None);
        // a layout that says nothing of the chain
        assert_eq!(tangent_chain_of(&[0, 0, 0, 1, 0, 0, 0], 7), Some(false));
    }

    #[test]
    fn an_edge_set_is_read_by_its_class_version_only() {
        assert_eq!(edge_set_lead(3), Some((6, 3, None)));
        assert_eq!(edge_set_lead(7), Some((7, 3, None)));
        assert_eq!(edge_set_lead(9), Some((8, 3, Some(5))));
        assert_eq!(edge_set_lead(10), Some((10, 4, Some(7))));
        for other in [0, 1, 2, 5, 8, 11] {
            assert_eq!(edge_set_lead(other), None);
        }
    }

    #[test]
    fn a_full_round_has_the_radius_that_touches_the_three_faces() {
        // a bar along y, its middle face 10 wide at z = 0, the sides leaning outwards by `lean`
        let quad = |c: [[f64; 3]; 4]| {
            let (u, v) = ([0, 1, 2].map(|k| c[1][k] - c[0][k]), [0, 1, 2].map(|k| c[2][k] - c[1][k]));
            let n = cross(u, v);
            let long = dot(n, n).sqrt();
            let edge = |k: usize| NamedEdge { curve: Some(EdgeCurve::Line { origin: c[k], direction: [0.0, 1.0, 0.0] }), ends: Some((c[k], c[(k + 1) % 4])) };
            StoredFace {
                record: None,
                face: TaggedFace { tags: vec![], surface: Some(Surface::Plane { origin: c[0], normal: n.map(|x| x / long), u: [0.0, 1.0, 0.0] }) },
                forward: true,
                alone: Some((0..4).map(edge).collect()),
                around: None,
                borders: Some((0..4).map(|k| [0, 1, 2].map(|i| (c[k][i] + c[(k + 1) % 4][i]) / 2.0)).collect()),
                outline: None,
            }
        };
        let side = |x: f64, lean: f64| quad([[x, 0.0, 0.0], [x, 40.0, 0.0], [x + lean, 40.0, -20.0], [x + lean, 0.0, -20.0]]);
        let middle = quad([[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 40.0, 0.0], [0.0, 40.0, 0.0]]);
        let near = |a: Option<(f64, Vec<[f64; 3]>)>, radius: f64| {
            let (found, points) = a.unwrap();
            assert!((found - radius).abs() < 1e-9, "{found}");
            assert_eq!(points, [[0.0, 20.0, 0.0], [10.0, 20.0, 0.0]]);
        };
        near(round_between(&middle, [&side(0.0, 0.0), &side(10.0, 0.0)]), 5.0);
        // sides at 135 degrees to it: each edge's tangent length is r * tan(22.5)
        near(round_between(&middle, [&side(0.0, -20.0), &side(10.0, 20.0)]), 5.0 / (std::f64::consts::PI / 8.0).tan());
        near(round_between(&middle, [&side(0.0, 0.0), &side(10.0, 20.0)]), 10.0 / (1.0 + (std::f64::consts::PI / 8.0).tan()));
        // a side that does not meet the face, one that is above it, the same side twice
        assert_eq!(round_between(&middle, [&side(0.0, 0.0), &side(11.0, 0.0)]), None);
        let above = quad([[10.0, 0.0, 0.0], [10.0, 40.0, 0.0], [10.0, 40.0, 20.0], [10.0, 0.0, 20.0]]);
        assert_eq!(round_between(&middle, [&side(0.0, 0.0), &above]), None);
        assert_eq!(round_between(&middle, [&side(0.0, 0.0), &side(0.0, 0.0)]), None);
    }

    #[test]
    fn a_rule_fillet_names_its_radius_and_the_edges_its_rule_gave() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let list = |id: u64| [vec![0, 0], 1u32.to_le_bytes().to_vec(), plain(id, v)].concat();
        // without a set: the item and the holder stand in the fillet
        let mut own = vec![0, 0];
        own.extend(0u32.to_le_bytes());
        own.extend(1u32.to_le_bytes());
        own.extend([1, 1]);
        own.extend(plain(20, v));
        own.extend([2u32, 3, 1].iter().flat_map(|n| n.to_le_bytes()));
        own.extend(plain(12, v));
        let set = |length: usize, one: usize, holder: u64| [(0..length).map(|k| u8::from(k == one)).collect(), plain(holder, v)].concat();
        let objects = [
            (FILLET, 10, own.clone()),
            (FILLET, 11, [own[..10].to_vec(), vec![1, 0], own[12..].to_vec()].concat()),
            (PROFILE, 12, list(14)),
            (PROFILE, 13, list(15)),
            (RULE_PICK, 14, vec![0, 0]),
            (FACES_PROFILE, 15, vec![0, 0]),
            (ITEM, 20, vec![0, 0]),
            (EDGE_SET, 30, set(29, 6, 12)),
            (EDGE_SET, 31, set(29, 5, 12)),
            (EDGE_SET, 32, set(29, 6, 13)),
            (EDGE_SET, 33, set(33, 8, 12)),
        ];
        let classes: Vec<String> = objects.iter().map(|o| format!("{}-0000-0000-0000-000000000000", o.0)).collect();
        let objects: Vec<_> = classes.iter().zip(objects).map(|(c, o)| (c.as_str(), o.1, "", o.2)).collect();
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let mut design = Design::new(&meta, &bulk).unwrap();
        for (id, version) in [(30, 9), (31, 9), (32, 9), (33, 10)] {
            design.class.get_mut(&id).unwrap().1 = version;
        }
        assert_eq!(fillet_sets(&design, 10), Some(vec![]));
        assert_eq!(rule_fillet(&design, 10), Some((20, 12)));
        assert_eq!(rule_fillet(&design, 11), None);
        assert_eq!([30, 31, 32, 33].map(|s| rule_set(&design, s)), [Some(12), None, None, Some(12)]);
    }

    #[test]
    fn the_features_are_written_with_their_ids_in_the_component() {
        let h = History {
            features: vec![
                Feature::Sketch { name: "Sketch1".into(), plane: Some([[0.0, 0.0, 5.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]), sketch: json!({ "points": [] }) },
                Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: false, operation: "cut", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() },
            ],
            ..History::default()
        };
        let written = h.written(10, 3);
        assert_eq!(written[0], json!({ "type": "sketch", "id": 10, "name": "Sketch1", "component": 3, "sketch": { "points": [] },
            "plane": { "type": "custom", "plane": { "origin": [0.0, 0.0, 5.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, -1.0] } } }));
        assert_eq!(written[1], json!({ "type": "extrude", "id": 11, "name": "Extrude1", "sketch": 10, "component": 3, "operation": "cut",
            "profiles": { "type": "points", "points": [[1.0, 2.0]] },
            "extent": { "distance": "5 mm", "convention": "total_distance", "direction": "negative" } }));
        assert_eq!(h.sketches(), 1);
    }

    #[test]
    fn a_base_features_body_is_an_import_feature_at_its_place_and_no_solid_is_left_out() {
        let base = |name: &str, body| Feature::Base { name: name.into(), body, kept: None, step: String::new(), named: None };
        let mut h = History {
            features: vec![
                base("Base: 1", 7),
                base("Base: 1 (2)", 8),
                Feature::Sketch { name: "Sketch1".into(), plane: None, sketch: json!({ "points": [] }) },
                Feature::Extrude { name: "Extrude1".into(), sketch: 2, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "join", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() },
            ],
            ..History::default()
        };
        assert_eq!(h.base_bodies(), [7, 8]);
        // the first body is a surface, the second a solid
        h.set_base(7, None);
        h.set_base(8, Some("STEP".into()));
        assert_eq!(h.base_bodies(), [8]);
        assert_eq!((h.losses[0].code, h.losses[0].count), ("base-feature-no-solid", 1));
        let written = h.written(10, 3);
        assert_eq!(written[0], json!({ "type": "import", "id": 10, "name": "Base: 1 (2)", "file": "Base_ 1 (2) 10.step", "step": "STEP", "component": 3 }));
        // the extrude still names its sketch
        assert_eq!((&written[1]["type"], &written[2]["sketch"]), (&json!("sketch"), &json!(11)));
    }

    #[test]
    fn a_forms_body_is_an_import_feature_of_the_record_its_blob_keeps() {
        let form = |name: &str, body, record| Feature::Base { name: name.into(), body, kept: Some(("a.smb".into(), record)), step: String::new(), named: None };
        let lost = |count| Loss { code: "forms", count, message: String::new() };
        let mut h = History { features: vec![form("Form1", 7, 2), form("Form2", 8, 1)], losses: vec![lost(2)], ..History::default() };
        assert_eq!(h.kept_bodies(), [(7, "a.smb".to_string(), 2), (8, "a.smb".to_string(), 1)]);
        // the first body is a surface: left out by its own name, and one Form fewer stands
        h.set_base(7, None);
        h.set_base(8, Some("STEP".into()));
        assert_eq!(h.losses.iter().map(|l| (l.code, l.count)).collect::<Vec<_>>(), [("forms", 1), ("form-no-solid", 1)]);
        assert_eq!(h.written(10, 3), [json!({ "type": "import", "id": 10, "name": "Form2", "file": "Form2 10.step", "step": "STEP", "component": 3 })]);
        // the only one a surface: no Form stands in the history
        let mut h = History { features: vec![form("Form1", 7, 2)], losses: vec![lost(1)], ..History::default() };
        h.set_base(7, None);
        assert_eq!(h.losses.iter().map(|l| (l.code, l.count)).collect::<Vec<_>>(), [("form-no-solid", 1)]);
    }

    #[test]
    fn a_form_names_its_edit_its_bodies_and_their_records() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        // the Form 30 with its edit 40, the T-spline bodies 41 and 42, their records 51 and
        // 52, and the copies 61 (number 7) and 62 (number 9) of the edit
        let later = |zeros: usize, bodies: &[(u64, bool)], records: &[u64]| {
            let mut d = [&[0, 0, 0][..], &plain(40, v), &(bodies.len() as u32).to_le_bytes()].concat();
            for &(body, shown) in bodies {
                d.extend([plain(body, v), 301u64.to_le_bytes().to_vec(), if shown { plain(45, v) } else { vec![0] }].concat());
            }
            d.extend([vec![0], plain(46, v), vec![0; zeros], (records.len() as u32).to_le_bytes().to_vec()].concat());
            records.iter().for_each(|r| d.extend(plain(*r, v)));
            d.extend([&[0; 8][..], &[36, 0, 0, 0]].concat());
            d
        };
        let form = |head: &[u8], bodies: &[(u64, bool)], records: &[u64]| [head, &later(0, bodies, records)[3..]].concat();
        let read = |form: Vec<u8>, of: u64, copies: &[u64]| {
            let edit = [vec![0, 0], plain(of, v), (copies.len() as u32).to_le_bytes().to_vec(), copies.iter().flat_map(|c| plain(*c, v)).collect(), vec![0x5e, 0, 0, 0]].concat();
            let copy = |number: u64| [&[0, 0][..], &number.to_le_bytes(), &[0; 8]].concat();
            let objects = [
                (FORM, 30, form),
                (FORM_EDIT, 40, edit),
                (TSPLINE_BODY, 41, vec![0]),
                (TSPLINE_BODY, 42, vec![0]),
                ("B7F34D7B", 45, vec![0]),
                ("493A89BA", 46, vec![0]),
                (BODY_RECORD, 51, vec![0]),
                (BODY_RECORD, 52, vec![0]),
                (FACE_COPY, 61, copy(7)),
                (FACE_COPY, 62, copy(9)),
            ];
            let classes: Vec<String> = objects.iter().map(|o| format!("{}-0000-0000-0000-000000000000", o.0)).collect();
            let objects: Vec<_> = classes.iter().zip(objects).map(|(c, o)| (c.as_str(), o.1, "", o.2)).collect();
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            form_record(&design, 30).map(|r| (r.bodies.clone(), r.records.clone(), form_copies(&design, r.edit, 30)))
        };
        // each head seen, one body
        for head in [&[0, 0, 0][..], &[0, 1, 0, 0, 0, 0, 0], &[0; 7], &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0]] {
            assert_eq!(read(form(head, &[(41, true)], &[51]), 30, &[61]), Some((vec![41], vec![51], Some(vec![7]))), "{head:?}");
        }
        // several bodies, one without its second object; an empty Form
        assert_eq!(read(form(&[0; 3], &[(41, false), (42, true)], &[51, 52]), 30, &[62, 61]), Some((vec![41, 42], vec![51, 52], Some(vec![9, 7]))));
        assert_eq!(read(form(&[0; 3], &[], &[]), 30, &[]), Some((vec![], vec![], Some(vec![]))));
        // the four zero bytes of later releases, also in an empty Form; two or eight are none
        assert_eq!(read(later(4, &[(41, true)], &[51]), 30, &[61]), Some((vec![41], vec![51], Some(vec![7]))));
        assert_eq!(read(later(4, &[], &[]), 30, &[]), Some((vec![], vec![], Some(vec![]))));
        assert_eq!(read(later(2, &[(41, true)], &[51]), 30, &[61]), None);
        assert_eq!(read(later(8, &[], &[]), 30, &[]), None);
        // another head, bodies and records not as many, another object in a body's place:
        // not read
        assert_eq!(read(form(&[0, 2, 0], &[(41, true)], &[51]), 30, &[61]), None);
        assert_eq!(read(form(&[0; 5], &[(41, true)], &[51]), 30, &[61]), None);
        assert_eq!(read(form(&[0; 3], &[(41, true), (42, true)], &[51]), 30, &[61]), None);
        assert_eq!(read(form(&[0; 3], &[(46, true)], &[51]), 30, &[61]), None);
        // an edit of another Form, a copy that is none: its numbers are not read
        assert_eq!(read(form(&[0; 3], &[(41, true)], &[51]), 31, &[61]), Some((vec![41], vec![51], None)));
        assert_eq!(read(form(&[0; 3], &[(41, true)], &[51]), 30, &[51]), Some((vec![41], vec![51], None)));
    }

    /// What [`nothing_rebuilt`] says of the features `list` of one component, by their
    /// classes: the refusal's code and message.
    fn rebuilt_of(list: &[&str]) -> Option<(&'static str, String)> {
        use crate::structure::tests::streams;
        let classes: Vec<String> = list.iter().map(|g| format!("{g}-0000-0000-0000-000000000000")).collect();
        let objects: Vec<_> = classes.iter().enumerate().map(|(i, c)| (c.as_str(), 30 + i as u64, "", vec![0, 0])).collect();
        let (meta, bulk) = streams(8, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let ids: Vec<u64> = (0..list.len() as u64).map(|i| 30 + i).collect();
        nothing_rebuilt(&design, &ids).map(|r| (r.code, r.message))
    }

    #[test]
    fn a_timeline_in_which_only_forms_make_bodies_is_no_history() {
        // Forms alone, and beside base features: nothing would be rebuilt, and the refusal
        // says that a Form's shape cannot be edited
        for (list, said) in [(&[FORM][..], "the timeline holds Forms only: "), (&[FORM, FORM], "the timeline holds Forms only: "), (&[BASE_FEATURE, FORM], "the timeline holds Forms and base features only: "), (&[FORM, DERIVED], "the timeline holds Forms and base features only: ")] {
            let (code, message) = rebuilt_of(list).unwrap();
            assert_eq!(code, FORMS_ONLY, "{list:?}");
            assert!(message.starts_with(said) && message.ends_with("a Form's shape cannot be edited"), "{message}");
            assert!(nothing_to_rebuild(code));
        }
        // base features without a Form keep their own reason
        assert_eq!(rebuilt_of(&[BASE_FEATURE]).unwrap().0, BASE_ONLY);
    }

    #[test]
    fn a_layer_of_a_pcb_layout_is_no_history() {
        // copper, copper with none, soldermask with its holes
        for list in [&[PCB_COPPER][..], &[PCB_EXTRUDE], &[PCB_EXTRUDE, PCB_HOLE, PCB_HOLE]] {
            let (code, message) = rebuilt_of(list).unwrap();
            assert_eq!(code, LAYERS_ONLY, "{list:?}");
            assert!(message.ends_with("the layer cannot be edited"), "{message}");
            assert!(nothing_to_rebuild(code));
        }
        // anything beside it that makes or changes a body, or no layer at all
        for list in [&[PCB_EXTRUDE, EXTRUDE][..], &[PCB_COPPER, BASE_FEATURE], &[PCB_COPPER, FORM], &[PCB_COPPER, "BF77AE1A"], &[PCB_HOLE]] {
            assert_eq!(rebuilt_of(list), None, "{list:?}");
        }
    }

    #[test]
    fn a_form_beside_a_feature_that_is_rebuilt_stays_in_the_history() {
        // one feature that SolidCraft builds, or one that is not read: the timeline is read
        // on, the Form its import feature or the other feature its refusal
        for other in [EXTRUDE, BOX, MOVE, SKETCH_FEATURE, COMBINE, REMOVE_BODY, "BF77AE1A"] {
            assert_eq!(rebuilt_of(&[FORM, other]), None, "{other}");
            assert_eq!(rebuilt_of(&[other, BASE_FEATURE, FORM]), None, "{other}");
        }
    }

    #[test]
    fn an_extrude_is_written_with_the_extent_solidcraft_has_for_it() {
        let extent = |symmetric, all, offset: Option<&str>| {
            let h = History {
                features: vec![Feature::Extrude {
                    name: "Extrude1".into(), sketch: 0, points: vec![], distance: if all { String::new() } else { "d1".into() },
                    positive: false, operation: "cut", symmetric, all, offset: offset.map(String::from), from: None, face: false, bodies: vec![], more: Sides::default(),
                }],
                ..History::default()
            };
            h.written(1, 1)[0]["extent"].clone()
        };
        // symmetric: the whole length, or each side's
        assert_eq!(extent(Some(false), false, None), json!({ "distance": "d1", "convention": "total_distance", "direction": "symmetric" }));
        assert_eq!(extent(Some(true), false, None), json!({ "distance": "d1", "convention": "legacy_per_side", "direction": "symmetric" }));
        // through all, on its side or on both
        assert_eq!(extent(None, true, None), json!({ "distance": "0", "through_all": true, "convention": "total_distance", "direction": "negative" }));
        assert_eq!(extent(Some(false), true, None), json!({ "distance": "0", "through_all": true, "convention": "total_distance", "direction": "symmetric" }));
        // a start offset, along the sketch's normal
        assert_eq!(extent(None, false, Some("d2")), json!({ "distance": "d1", "start_offset": "d2", "convention": "total_distance", "direction": "negative" }));
        // on a curved or slanted face, past it, and with a taper, which takes no extended face
        let onto = |past, taper: Option<&str>| {
            let more = Sides { onto: Some(FaceEnd { point: [0.0, 15.1, 6.65], past }), taper: taper.map(String::from), ..Sides::default() };
            let mut extent = json!({ "distance": "d1" });
            more.write(&mut extent);
            extent
        };
        assert_eq!(onto(0.0, None), json!({ "distance": "0", "to": [0.0, 15.1, 6.65], "extend_to_face": true }));
        assert_eq!(onto(-0.5, None), json!({ "distance": "0", "to": [0.0, 15.1, 6.65], "to_offset": "-0.5 mm", "extend_to_face": true }));
        assert_eq!(onto(0.0, Some("2 deg")).get("extend_to_face"), None);
    }

    /// MAPPING.md "DeleteFace": the point on a spline surface.
    #[test]
    fn a_point_on_a_spline_surface_lies_half_way_across_its_face() {
        let net = |degree: [usize; 2], knots: [Vec<f64>; 2], multiplicities, count, points, closed| Surface::Spline(SplineSurface {
            degree, knots, multiplicities, count, points, weights: None, closed, forward: true, tolerance: 0.0, search: [0, 0],
        });
        // an arch over 20 mm, 5 mm high, 30 mm long
        let points = [[0.0, 0.0], [10.0, 10.0], [20.0, 0.0]].iter().flat_map(|[x, z]| [[*x, 0.0, *z], [*x, 30.0, *z]]).collect();
        let arch = net([2, 1], [vec![0.0, 1.0], vec![0.0, 1.0]], [vec![3, 3], vec![2, 2]], [3, 2], points, [false; 2]);
        let over = |y: f64, back: bool| (0..=16).map(|k| f64::from(if back { 16 - k } else { k }) / 16.0).map(|u| [20.0 * u, y, 20.0 * u * (1.0 - u)]).collect::<Vec<[f64; 3]>>();
        let along = |x: f64, back: bool| [0.0, 15.0, 30.0].map(|y| [x, if back { 30.0 - y } else { y }, 0.0]).to_vec();
        let whole = vec![over(0.0, false), along(20.0, false), over(30.0, true), along(0.0, true)];
        assert!(close(deleted_point(&turned_face(arch.clone(), true, whole.clone())), [10.0, 15.0, 5.0]));
        // the borders the other way round: the face would be the rest of the surface
        let other = whole.iter().map(|path| path.iter().rev().copied().collect()).collect();
        assert_eq!(deleted_point(&turned_face(arch.clone(), true, other)).unwrap_err().0, "no point found on the face");
        assert!(on_surface(Some(&arch), [10.0, 7.0, 5.0]) && !on_surface(Some(&arch), [10.0, 7.0, 6.0]));
        // a square tube, which comes round to its start
        let corners = [[10.0, 10.0], [-10.0, 10.0], [-10.0, -10.0], [10.0, -10.0], [10.0, 10.0]];
        let points = corners.iter().flat_map(|[x, y]| [[*x, *y, 0.0], [*x, *y, 10.0]]).collect();
        let tube = net([1, 1], [vec![0.0, 1.0, 2.0, 3.0, 4.0], vec![0.0, 1.0]], [vec![2, 1, 1, 1, 2], vec![2, 2]], [5, 2], points, [true, false]);
        let round = |z: f64, back: bool| {
            let mut path = [[0.0, 10.0], [-10.0, 10.0], [-10.0, 0.0], [-10.0, -10.0], [0.0, -10.0], [10.0, -10.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]].map(|[x, y]| [x, y, z]).to_vec();
            if back {
                path.reverse();
            }
            path
        };
        assert!(close(deleted_point(&turned_face(tube, true, vec![round(0.0, false), round(10.0, true)])), [0.0, -10.0, 5.0]));
    }

    /// MAPPING.md "History", "An end on a curved or slanted face".
    #[test]
    fn an_extrude_meets_a_whole_cylinder_on_the_side_it_comes_to() {
        let circle = |z: f64| NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [0.0, 0.0, z], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 15.0, ratio: 1.0 }), ends: None };
        let surface = Surface::Cone { centre: [0.0; 3], axis: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 15.0, ratio: 1.0, sine: 0.0, cosine: 1.0 };
        let mut face = turned_face(surface.clone(), true, vec![ring(15.0, 0.0, false), ring(15.0, 10.0, true)]);
        face.around = Some(vec![circle(0.0), circle(10.0)]);
        let end = |from, way| end_point(&face, from, way);
        // from inside, the side it runs to
        assert!(close(end([0.0, 0.0, 3.0], [0.0, 1.0, 0.0]), [0.0, 15.0, 5.0]));
        assert!(close(end([0.0, 4.0, 3.0], [0.0, -1.0, 0.0]), [0.0, -15.0, 5.0]));
        // from outside, the near side, also where it runs at an angle to the axis
        assert!(close(end([40.0, 0.0, 3.0], [-1.0, 0.0, 0.0]), [15.0, 0.0, 5.0]));
        assert!(close(end([-40.0, 0.0, 3.0], [0.8, 0.0, 0.6]), [-15.0, 0.0, 5.0]));
        // both lie on the surface, a point off it does not
        assert!(on_surface(Some(&surface), [0.0, 15.0, 5.0]) && on_surface(Some(&surface), [15.0, 0.0, 20.0]));
        assert!(!on_surface(Some(&surface), [0.0, 14.0, 5.0]) && !on_surface(None, [0.0; 3]));
        let plane = Surface::Plane { origin: [0.0, 0.0, 2.0], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] };
        assert!(on_surface(Some(&plane), [7.0, 8.0, 2.0]) && !on_surface(Some(&plane), [7.0, 8.0, 2.1]));
    }

    /// A revolve 10 of class version 2 (item of the angle 40, of the second angle 41 when
    /// `against`; axis holder 12; profile holder 13). The holders 12, 14, 15 and 16 name
    /// the selections 22, 24, 25 and 26: a sketch's line with a copy 50 that holds the
    /// sketch's placement, one with a copy 51 without it, an axis 52, and a face (its recipe
    /// 31, two copies). The holders 18 and 19 name the selections 28 and 29 without a copy, of
    /// the lines 109 and 110 of the sketch 80, which has two lines 110 and the frame 83.
    fn revolve_streams(operation: u32, settings: [u8; 5], against: bool, to: bool) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let null = || vec![0u8];
        let mut revolve = vec![0, 0];
        revolve.extend(operation.to_le_bytes());
        revolve.extend(2u32.to_le_bytes());
        revolve.extend(settings);
        revolve.extend(if against { plain(41, version) } else { null() });
        revolve.extend(plain(40, version));
        revolve.extend(plain(12, version));
        revolve.extend(if to { plain(16, version) } else { null() });
        revolve.extend(plain(60, version));
        revolve.extend(null());
        revolve.extend(1u32.to_le_bytes());
        revolve.extend(plain(13, version));
        revolve.extend([0; 12]);
        let holder = |selection: u64| [vec![0, 0], 1u32.to_le_bytes().to_vec(), plain(selection, version)].concat();
        let selection = |copy: u64| {
            let mut out = vec![0, 0];
            out.extend(plain(30, version));
            out.extend(1u32.to_le_bytes());
            out.extend(s16("$"));
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            for v in [2u32, 0, 1] {
                out.extend(v.to_le_bytes());
            }
            out.extend(plain(copy, version));
            out
        };
        let line = |v: [f64; 6]| {
            let mut out = vec![0, 0];
            v.iter().for_each(|x| out.extend(x.to_le_bytes()));
            out
        };
        let of_sketch = |v: [f64; 6], placed: bool| {
            let mut out = line(v);
            out.extend(plain(70, version));
            out.push(0);
            out.extend(plain(71, version));
            out.push(!placed as u8);
            if placed {
                out.extend([0; 128]);
            }
            out.extend(plain(72, version));
            out
        };
        let of_axis = |v: [f64; 6]| [line(v), vec![0, 0, 0, 1], plain(73, version)].concat();
        let without_copy = |pick: u64| {
            let mut out = vec![0, 0];
            out.extend(plain(pick, version));
            out.extend(1u32.to_le_bytes());
            out.extend(s16("$"));
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            for v in [2u32, 0, 0] {
                out.extend(v.to_le_bytes());
            }
            out.extend([0; 12]);
            out
        };
        // a pick of 45 bytes, 19 of them its header
        let pick = |number: u64| [vec![0; 10], 80u64.to_le_bytes().to_vec(), number.to_le_bytes().to_vec()].concat();
        let of_face = {
            let mut out = vec![0, 0, 0];
            out.extend(plain(31, version));
            out.extend(1u32.to_le_bytes());
            (0..2).for_each(|_| out.extend(s16("00000000-0000-0000-0000-000000000000")));
            [2u32, 0, 2].iter().for_each(|n| out.extend(n.to_le_bytes()));
            out.extend(plain(53, version));
            out.extend(plain(54, version));
            out
        };
        // a line of the sketch 80: from (3, 8) cm by (0, -2)
        let sketch_line = |number: u64| {
            let mut out = entity(number);
            [3.0f64, 8.0, 0.0, 0.0, -2.0, 0.0].iter().for_each(|x| out.extend(x.to_le_bytes()));
            out.extend([0; 48]);
            (0..3).for_each(|_| out.extend(plain(80, version)));
            out
        };
        // its x and y are the component's y and z, its origin at x = 1 cm
        let mut frame = vec![0; 3];
        [0.0f64, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0].iter().for_each(|x| frame.extend(x.to_le_bytes()));
        streams(
            version,
            &[
                ("E3849A15-0000-0000-0000-000000000000", 10, "", revolve),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", holder(22)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", holder(23)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", holder(24)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 15, "", holder(25)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 16, "", holder(26)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 17, "", [vec![0, 0], 2u32.to_le_bytes().to_vec(), plain(22, version), plain(24, version)].concat()),
                ("2CA5A1CD-0000-0000-0000-000000000000", 18, "", holder(28)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 19, "", holder(29)),
                ("5A1BF548-0000-0000-0000-000000000000", 22, "", selection(50)),
                ("5A1BF548-0000-0000-0000-000000000000", 24, "", selection(51)),
                ("5A1BF548-0000-0000-0000-000000000000", 25, "", selection(52)),
                ("5A1BF548-0000-0000-0000-000000000000", 28, "", without_copy(38)),
                ("5A1BF548-0000-0000-0000-000000000000", 29, "", without_copy(39)),
                ("5662F619-0000-0000-0000-000000000000", 26, "", of_face),
                ("7ACC2A03-0000-0000-0000-000000000000", 31, "", recipe(&[&[("6", &[331])]], "face_recipe_data")),
                ("E2CEFD18-0000-0000-0000-000000000000", 30, "", vec![0, 0]),
                ("E2CEFD18-0000-0000-0000-000000000000", 38, "", pick(109)),
                ("E2CEFD18-0000-0000-0000-000000000000", 39, "", pick(110)),
                ("D91D429C-0000-0000-0000-000000000000", 40, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 41, "", vec![0, 0]),
                ("50AEE8B4-0000-0000-0000-000000000000", 50, "", of_sketch([0.0, 0.0, 0.0, 0.0, 0.0, 5.0], true)),
                ("50AEE8B4-0000-0000-0000-000000000000", 51, "", of_sketch([1.0, 2.0, 3.0, 0.0, 2.2, 0.0], false)),
                ("50AEE8B4-0000-0000-0000-000000000000", 52, "", of_axis([0.0, 0.0, 0.175, 0.0, 0.0, 2.075])),
                ("C46D3EEB-0000-0000-0000-000000000000", 53, "", vec![0, 0]),
                ("C46D3EEB-0000-0000-0000-000000000000", 54, "", vec![0, 0]),
                ("44A64366-0000-0000-0000-000000000000", 80, "", [vec![0, 0], plain(83, version)].concat()),
                ("DCA267ED-0000-0000-0000-000000000000", 81, "", sketch_line(109)),
                ("DCA267ED-0000-0000-0000-000000000000", 82, "", sketch_line(110)),
                ("DCA267ED-0000-0000-0000-000000000000", 84, "", sketch_line(110)),
                ("F47A46FB-0000-0000-0000-000000000000", 83, "", frame),
                ("63D2920D-0000-0000-0000-000000000000", 60, "", vec![0, 0]),
            ],
            &[],
        )
    }

    #[test]
    fn a_revolve_gives_its_operation_its_settings_its_angles_its_axis_and_its_profile() {
        let read = |operation, settings, against, to| {
            let (meta, bulk) = revolve_streams(operation, settings, against, to);
            let meta = structure::meta(&meta).unwrap();
            revolve_header(&Design::new(&meta, &bulk).unwrap(), 10).map(|h| (h.operation, h.settings, h.against, h.along, h.axis, h.other, h.profiles))
        };
        assert_eq!(read(4, [0, 1, 1, 0, 0], false, false), Some((4, vec![0, 1, 1, 0, 0], None, Some(40), Some(12), false, vec![13])));
        // a second angle, and the settings as they stand
        assert_eq!(read(2, [0, 1, 1, 0, 1], true, false), Some((2, vec![0, 1, 1, 0, 1], Some(41), Some(40), Some(12), false, vec![13])));
        // a reference that is null in every revolve seen
        assert_eq!(read(1, [1, 1, 1, 0, 0], false, true).map(|h| h.5), Some(true));
        // what is no revolve is not read
        let (meta, bulk) = revolve_streams(4, [0, 1, 1, 0, 0], false, false);
        let meta = structure::meta(&meta).unwrap();
        assert!(revolve_header(&Design::new(&meta, &bulk).unwrap(), 12).is_none());
    }

    #[test]
    fn the_axis_of_a_revolve_is_the_one_line_its_holder_names() {
        let (meta, bulk) = revolve_streams(4, [0, 1, 1, 0, 0], false, false);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let cylinder = |tag: i32, centre: [f64; 3], axis: [f64; 3], sine: f64| StoredFace {
            face: TaggedFace {
                tags: vec![("6".into(), vec![tag])],
                surface: Some(Surface::Cone { centre, axis, major: [1.0, 0.0, 0.0], radius: 2.0, ratio: 1.0, sine, cosine: (1.0 - sine * sine).sqrt() }),
            },
            forward: true,
            alone: None,
            around: None,
            borders: None, outline: None,
            record: None,
        };
        let z = [0.0, 0.0, 1.0];
        let line = |holder: u64, faces: &[StoredFace]| axis_line(&design, holder, &|| faces);
        // a line of a sketch, with the sketch's placement and without; an axis
        assert_eq!(line(12, &[]), Ok(([0.0, 0.0, 0.0], [0.0, 0.0, 5.0])));
        assert_eq!(line(14, &[]), Ok(([1.0, 2.0, 3.0], [0.0, 2.2, 0.0])));
        assert_eq!(line(15, &[]), Ok(([0.0, 0.0, 0.175], [0.0, 0.0, 2.075])));
        // a line of a sketch without a copy: through the sketch's frame; two of one number
        assert_eq!(line(18, &[]), Ok(([1.0, 3.0, 8.0], [0.0, 0.0, -2.0])));
        assert_eq!(line(19, &[]).unwrap_err().0, "sketch line not found");
        // the axis of a face: of the cylinders with its tags, wherever on one line they lie
        let other = cylinder(332, [0.0; 3], z, 0.0);
        let one = [other.clone(), cylinder(331, [10.0, 20.0, 5.0], z, 0.0), cylinder(331, [10.0, 20.0, 40.0], [0.0, 0.0, -1.0], 0.0)];
        assert_eq!(line(16, &one), Ok(([1.0, 2.0, 0.5], z)));
        let refused = |faces: &[StoredFace]| line(16, faces).unwrap_err().0;
        assert_eq!(refused(&[other]), "the axis of a face: face not stored");
        assert_eq!(refused(&[cylinder(331, [0.0; 3], z, 0.5)]), "the axis of a face: no cylinder");
        assert_eq!(refused(&[one[1].clone(), cylinder(331, [10.0, 21.0, 5.0], z, 0.0)]), "the axis of a face: stored in several places");
        assert_eq!(refused(&[one[1].clone(), cylinder(331, [10.0, 20.0, 5.0], [0.0, 1.0, 0.0], 0.0)]), "the axis of a face: stored in several places");
        // two selections, or what names no line, are not read
        assert_eq!(line(17, &[]).unwrap_err().0, "axis not read");
        assert_eq!(line(13, &[]).unwrap_err().0, "axis not read");
    }

    #[test]
    fn a_revolve_turns_to_one_side_to_both_alike_or_by_an_angle_to_each() {
        let deg = |a: f64| a.to_radians();
        let read = |settings: &[u8], along: f64, against: Option<f64>| turn(settings, deg(along), against.map(deg));
        let why = |settings: &[u8], along: f64, against: Option<f64>| read(settings, along, against).unwrap_err().1;
        let (one, symmetric, two) = ([0, 1, 1, 0, 0], [0, 1, 1, 1, 0], [0, 1, 1, 0, 1]);
        assert_eq!(read(&one, -235.0, None), Ok(Turn::One));
        assert_eq!(read(&[0, 1, 0, 0], 30.0, None), Ok(Turn::One));
        // settings seen in full turns only
        for full in [[1, 1, 1, 0, 0], [0, 0, 1, 0, 0]] {
            assert_eq!(read(&full, 360.0, None), Ok(Turn::One));
            assert_eq!(why(&full, 90.0, None), "a setting not known");
        }
        assert_eq!(read(&symmetric, 30.0, Some(30.0)), Ok(Turn::Symmetric));
        assert_eq!(read(&symmetric, 180.0, Some(180.0)), Ok(Turn::Symmetric));
        assert_eq!(read(&symmetric, 360.0, Some(360.0)), Ok(Turn::One));
        assert_eq!(why(&symmetric, 200.0, Some(200.0)), "more than a full turn");
        assert_eq!(why(&symmetric, 30.0, Some(20.0)), "symmetric, two angles");
        assert_eq!(why(&symmetric, 30.0, None), "angle not read");
        assert_eq!(read(&two, 90.0, Some(30.0)), Ok(Turn::Two));
        assert_eq!(read(&two, 300.0, Some(60.0)), Ok(Turn::Two));
        assert_eq!(why(&two, 300.0, Some(61.0)), "more than a full turn");
        assert_eq!(why(&two, 90.0, Some(-30.0)), "a negative angle with a second side");
        assert_eq!(why(&two, 90.0, Some(0.0)), "no angle");
        assert_eq!(why(&one, 0.0, None), "no angle");
        assert_eq!(why(&one, 361.0, None), "no angle");
        // a second angle no setting names; a surface body; settings never seen
        assert_eq!(why(&one, 90.0, Some(30.0)), "a second angle its settings do not name");
        assert_eq!(why(&[0, 1, 0, 0, 0], 360.0, None), "a surface body");
        assert_eq!(why(&[0, 0, 1, 0], 360.0, None), "a surface body");
        assert_eq!(why(&[0, 1, 1, 1, 1], 30.0, Some(30.0)), "a setting not known");
        assert_eq!(why(&[0, 1, 0, 1], 30.0, Some(30.0)), "a setting not known");
    }

    /// A Box 10 (or a Cylinder) with the operation `operation`, the items 40 to 44, the
    /// placement 60 and its own place `own`; it takes in the body 32.
    fn primitive_streams(is_box: bool, operation: u32, own: Option<[f64; 16]>) -> (Meta, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let mut d = vec![0, 1, 0, 0, 0, 0, 1];
        d.extend(operation.to_le_bytes());
        d.push(1);
        let refs: &[u64] = if is_box { &[70, 40, 41, 42, 60, 43, 44] } else { &[70, 40, 41, 60] };
        refs.iter().for_each(|r| d.extend(plain(*r, v)));
        d.push(own.is_none() as u8);
        own.iter().flatten().for_each(|x| d.extend(x.to_le_bytes()));
        for list in [&[][..], &[32], &[14]] {
            d.extend((list.len() as u32).to_le_bytes());
            list.iter().for_each(|r| d.extend(plain(*r, v)));
        }
        d.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
        d.extend([0; 12]);
        let empty = || vec![0, 0];
        let mut objects = vec![(if is_box { BOX } else { CYLINDER }, 10, d), (PROFILE, 14, empty()), (BODY_RECORD, 32, empty()), (PLACEMENT, 60, empty()), ("CAA90BED", 70, empty())];
        objects.extend((40..45).map(|id| (ITEM, id, empty())));
        let named: Vec<(String, u64, Vec<u8>)> = objects.into_iter().map(|(c, id, d)| (format!("{c}-0000-0000-0000-000000000000"), id, d)).collect();
        let (meta, bulk) = streams(v, &named.iter().map(|(c, id, d)| (c.as_str(), *id, "", d.clone())).collect::<Vec<_>>(), &[]);
        let mut meta = structure::meta(&meta).unwrap();
        meta.classes.iter_mut().for_each(|c| c.version = 0);
        (meta, bulk)
    }

    #[test]
    fn a_box_and_a_cylinder_give_their_operation_their_items_their_place_and_their_bodies() {
        let own = [1.0, 0.0, 0.0, 3.5, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        for (is_box, items) in [(true, &[40, 41, 42, 43, 44][..]), (false, &[40, 41])] {
            for own in [Some(own), None] {
                let (mut meta, bulk) = primitive_streams(is_box, 1, own);
                {
                    let design = Design::new(&meta, &bulk).unwrap();
                    let r = primitive_record(&design, 10).unwrap();
                    assert_eq!((r.operation, r.placement, r.matrix), (1, Some(60), own));
                    assert_eq!(r.items, items.iter().map(|i| Some(*i)).collect::<Vec<_>>());
                    let acts = r.acts.unwrap();
                    assert_eq!((acts.used, acts.holders), (vec![32], vec![14]));
                    assert!(matches!(super::sweep(&design, 10), Some((1, Some(a))) if a.used == [32]));
                }
                // another class version is not read
                meta.classes.iter_mut().for_each(|c| c.version = 1);
                assert!(primitive_record(&Design::new(&meta, &bulk).unwrap(), 10).is_none());
            }
        }
    }

    #[test]
    fn a_shape_stands_in_its_planes_placement_by_its_own_place() {
        // the plane's x, y and z are the component's y, z and x, its origin at x = 1 cm
        let plane = [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        // moved by (2, 3) on it and turned half round its normal
        let own = [-1.0, 0.0, 0.0, 2.0, 0.0, -1.0, 0.0, 3.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let (at, axes) = primitive_frame(&plane, &own).unwrap();
        assert_eq!(at, [10.0, 20.0, 30.0]);
        assert_eq!(axes, [[0.0, -1.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]]);
        assert_eq!(along_axes(&axes), Some([(1, true), (2, true), (0, false)]));
        // drawn on no plane, its own place is the component's
        assert_eq!(primitive_frame(&IDENTITY, &own).unwrap(), ([20.0, 30.0, 0.0], [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]]));
        // turned by another angle it lies along no axes; a mirrored or a scaled place is none
        let (c, s) = (0.8, 0.6);
        let turned = [c, -s, 0.0, 0.0, s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        assert_eq!(along_axes(&primitive_frame(&plane, &turned).unwrap().1), None);
        for (k, value) in [(0, 1.0), (10, 2.0)] {
            let mut wrong = own;
            wrong[k] = value;
            assert!(primitive_frame(&plane, &wrong).is_none());
        }
    }

    #[test]
    fn a_shape_on_another_components_plane_is_carried_by_its_placements_transform() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let id = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let (placed, moved) = (id(PLACEMENT), id(HOLDER_TRANSFORM));
        let held = |m: &[f64], refs: &[u64]| {
            let mut d = vec![0; 22];
            m.iter().for_each(|x| d.extend(x.to_le_bytes()));
            refs.iter().for_each(|r| d.extend(plain(*r, v)));
            d
        };
        // the plane lies 1 cm along x and faces it; its component stands a quarter turn
        // about z and 5 cm along y from the shape's
        let plane = [0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let turn = [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 5.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let (meta, bulk) = streams(
            v,
            &[
                (&placed, 60, "", held(&plane, &[80])),
                (&placed, 61, "", held(&plane, &[81])),
                (&placed, 62, "", held(&[], &[80])),
                (&placed, 63, "", held(&plane, &[])),
                (&moved, 80, "", held(&turn, &[])),
                (&moved, 81, "", vec![0; 5]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        // first the plane's place, then the turn: its origin at y = 6 cm, its normal along y
        let (at, axes) = primitive_frame(&placement(&design, 60).unwrap(), &IDENTITY).unwrap();
        assert_eq!((at, axes), ([0.0, 60.0, 0.0], [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]]));
        // the same component's plane, a plane at the origin, and a placement that names none
        assert_eq!([61, 62, 63].map(|p| placement(&design, p)), [Some(plane), Some(turn), None]);
    }

    #[test]
    fn a_box_and_a_cylinder_are_written_with_their_parameters() {
        let mut h = History {
            features: vec![
                Feature::Primitive { name: "Box1".into(), at: [json!("12.0 mm - d4"), json!(0.0), json!(3.0)], axis: None, sizes: vec![("length", "-d1".into()), ("width", "d2".into()), ("height", "5 mm".into())], operation: "new_body", bodies: vec!["Body 34".into()] },
                Feature::Primitive { name: "Cylinder1".into(), at: [json!(1.0), json!(2.0), json!(3.0)], axis: Some([0.0, 0.0, 1.0]), sizes: vec![("radius", "(d1) / 2".into()), ("height", "d2".into())], operation: "cut", bodies: vec![] },
                Feature::Sketch { name: "Box2 (base)".into(), plane: None, sketch: box_outline([(20.0, Some("d1")), (10.0, None)]) },
            ],
            params: ["d1", "d4"].map(|n| json!({ "name": n, "expr": "20 mm", "unit": "mm" })).to_vec(),
            ..History::default()
        };
        let written = h.written(4, 2);
        assert_eq!(written[0], json!({
            "type": "box", "id": 4, "name": "Box1", "corner": ["12.0 mm - d4", 0.0, 3.0], "length": "-d1", "width": "d2", "height": "5 mm",
            "operation": "new_body", "component": 2, "body_names": ["Body 34"],
        }));
        assert_eq!(written[1], json!({
            "type": "cylinder", "id": 5, "name": "Cylinder1", "base": [1.0, 2.0, 3.0], "axis": [0.0, 0.0, 1.0], "radius": "(d1) / 2", "height": "d2",
            "operation": "cut", "component": 2,
        }));
        let lengths = |v: &Value| v["sketch"]["constraints"].as_array().unwrap()[4..].to_vec();
        assert_eq!(written[2]["sketch"]["points"][2]["pos"], json!([20.0, 10.0]));
        assert_eq!(lengths(&written[2]), [json!({ "type": "length", "l": 0, "value": 20.0, "id": "k5", "param": "d1" }), json!({ "type": "length", "l": 1, "value": 10.0, "id": "k6" })]);
        // a parameter that gets a name of its own has it in all of them
        h.distinct(&mut ["d1".to_string(), "d4".to_string()].into());
        let written = h.written(4, 2);
        assert_eq!((&written[0]["corner"][0], &written[0]["length"]), (&json!("12.0 mm - d4_2"), &json!("-d1_2")));
        assert_eq!(written[1]["radius"], json!("(d1_2) / 2"));
        assert_eq!(lengths(&written[2])[0]["param"], json!("d1_2"));
    }

    #[test]
    fn a_revolve_is_written_about_a_line_with_its_angle_as_the_file_has_it() {
        let revolve = |operation, bodies: Vec<String>| Feature::Revolve {
            name: "Revolve1".into(), sketch: 0, points: vec![[1.0, 2.0]], origin: [100.0, 0.0, 125.0], direction: [-1.0, 0.0, 0.0], angle: "d26".into(), symmetric: false, angle2: None, operation, bodies,
        };
        let h = History { features: vec![revolve("new_body", vec!["Body 34".into()]), revolve("cut", vec![])], ..History::default() };
        let written = h.written(4, 2);
        assert_eq!(
            written[0],
            json!({
                "type": "revolve", "id": 4, "name": "Revolve1", "sketch": 4, "profiles": { "type": "points", "points": [[1.0, 2.0]] },
                "axis": { "type": "line", "origin": [100.0, 0.0, 125.0], "dir": [-1.0, 0.0, 0.0] },
                "angle": "d26", "convention": "sketch_normal", "operation": "new_body", "component": 2, "body_names": ["Body 34"],
            })
        );
        assert_eq!(written[1]["operation"], json!("cut"));
        assert_eq!(written[1].get("body_names"), None);
    }

    #[test]
    fn a_revolve_to_both_sides_is_written_with_both_and_follows_renamed_angles() {
        let revolve = |angle: &str, symmetric: bool, angle2: Option<&str>, operation| Feature::Revolve {
            name: "Revolve1".into(), sketch: 0, points: vec![[1.0, 2.0]], origin: [0.0; 3], direction: [0.0, 1.0, 0.0],
            angle: angle.into(), symmetric, angle2: angle2.map(String::from), operation, bodies: vec![],
        };
        let mut h = History {
            features: vec![revolve("2 * (d1)", true, None, "join"), revolve("d1", false, Some("d2"), "intersect")],
            params: ["d1", "d2"].map(|n| json!({ "name": n, "expr": "20 deg", "unit": "deg" })).to_vec(),
            ..History::default()
        };
        let written = h.written(4, 2);
        assert_eq!((&written[0]["angle"], &written[0]["symmetric"], written[0].get("angle2")), (&json!("2 * (d1)"), &json!(true), None));
        assert_eq!((&written[1]["angle"], &written[1]["angle2"], written[1].get("symmetric")), (&json!("d1"), &json!("d2"), None));
        assert_eq!(written[1]["operation"], json!("intersect"));
        h.distinct(&mut ["d1".to_string(), "d2".to_string()].into());
        let written = h.written(4, 2);
        assert_eq!(written[0]["angle"], json!("2 * (d1_2)"));
        assert_eq!((&written[1]["angle"], &written[1]["angle2"]), (&json!("d1_2"), &json!("d2_2")));
    }

    #[test]
    fn the_second_side_and_the_tapers_of_an_extrude_are_written_and_renamed() {
        let extrude = |more| Feature::Extrude {
            name: "Extrude1".into(), sketch: 0, points: vec![], distance: "d1".into(), positive: true, operation: "new_body",
            symmetric: None, all: false, offset: None, from: None, face: false, bodies: vec![], more,
        };
        let mut h = History {
            params: ["d1", "d2", "d3", "d4"].map(|n| json!({ "name": n, "expr": "1" })).to_vec(),
            features: vec![
                extrude(Sides { second: Some("d2".into()), taper: Some("d3".into()), second_taper: Some("d4".into()), ..Sides::default() }),
                extrude(Sides { second_all: true, ..Sides::default() }),
                extrude(Sides { taper: Some("d3".into()), ..Sides::default() }),
            ],
            ..History::default()
        };
        h.distinct(&mut ["d2", "d4"].map(String::from).into());
        let extent = |k: usize| h.written(1, 1)[k]["extent"].clone();
        assert_eq!(extent(0), json!({ "distance": "d1", "distance2": "d2_2", "taper": "d3", "taper2": "d4_2", "convention": "total_distance", "direction": "positive" }));
        assert_eq!(extent(1), json!({ "distance": "d1", "distance2": "0", "through_all2": true, "convention": "total_distance", "direction": "positive" }));
        assert_eq!(extent(2), json!({ "distance": "d1", "taper": "d3", "convention": "total_distance", "direction": "positive" }));
    }

    #[test]
    fn the_header_of_an_extrude_names_the_second_side_and_its_taper() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let null = || vec![0u8];
        let words = |x: &[u32]| x.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let up: Vec<u8> = [0.0f64, 0.0, 1.0].iter().flat_map(|x| x.to_le_bytes()).collect();
        // two sides: 41 against, 40 along, 42 and 43 the tapers; to 10 cm and through all or,
        // with the offset 44, to an object
        let header = |second: u32, offset: Vec<u8>, wall: Vec<u8>| {
            let extrude = [
                vec![0; 5], words(&[4, 2, 1]), vec![0, 1], words(&[0]), up.clone(), null(), plain(41, v), plain(40, v), null(), null(), plain(42, v), null(),
                words(&[1]), null(), vec![0; 8], words(&[second]), vec![0], offset, vec![0; 4], plain(43, v), vec![0], words(&[0]), wall, vec![0; 4],
            ].concat();
            let item = |id| ("D91D429C-0000-0000-0000-000000000000", id, "", vec![0, 0]);
            let class = format!("{EXTRUDE}-0000-0000-0000-000000000000");
            let (meta, bulk) = streams(v, &[(&class, 10, "", extrude), item(40), item(41), item(42), item(43), item(44)], &[]);
            let mut meta = structure::meta(&meta).unwrap();
            meta.classes.iter_mut().filter(|c| c.guid.starts_with(EXTRUDE)).for_each(|c| c.version = 8);
            extrude_header(&Design::new(&meta, &bulk).unwrap(), 10).unwrap()
        };
        let h = header(4, null(), vec![0; 11]);
        assert_eq!((h.sides, h.extent, h.along, h.against, h.taper), (2, 1, Some(40), Some(41), Some(42)));
        assert_eq!((h.second_extent, h.second_taper, h.measure), (Some(4), Some(43), Some(0)));
        assert_eq!((h.second_offset, h.thin), (None, None));
        let h = header(2, plain(44, v), vec![0; 11]);
        assert_eq!((h.second_extent, h.second_offset, h.second_taper), (Some(2), Some(44), Some(43)));
        // thin, the wall to the side 2 of its curves, the thickness the item 44
        let h = header(4, null(), [vec![1, 2, 0, 0, 0], plain(44, v), null(), vec![0; 4]].concat());
        assert_eq!((h.thin, h.second_extent, h.second_taper), (Some((2, Some(44), None)), Some(4), Some(43)));
    }

    #[test]
    fn a_thin_extrude_is_written_with_its_wall_and_no_regions() {
        let extrude = |side| Feature::Extrude {
            name: "Extrude1".into(), sketch: 0, points: vec![], distance: "d1".into(), positive: true, operation: "cut",
            symmetric: None, all: false, offset: None, from: None, face: false, bodies: vec![],
            more: Sides { thin: Some(Thin { curves: vec!["l1".into(), "a1".into()], side, thickness: "d2".into() }), ..Sides::default() },
        };
        let mut h = History {
            params: ["d1", "d2"].map(|n| json!({ "name": n, "expr": "1" })).to_vec(),
            features: vec![extrude(None), extrude(Some("inside"))],
            ..History::default()
        };
        h.distinct(&mut ["d2"].map(String::from).into());
        let written = h.written(1, 1);
        assert_eq!(written[0]["profiles"], json!({ "type": "all" }));
        assert_eq!(written[0]["thin"], json!({ "curves": ["l1", "a1"], "thickness": "d2_2", "whole_curves": true }));
        assert_eq!(written[1]["thin"], json!({ "curves": ["l1", "a1"], "thickness": "d2_2", "whole_curves": true, "side": "inside" }));
    }

    #[test]
    fn an_extrude_runs_along_its_sketchs_normal_whatever_its_header_says() {
        let header = |direction, against_direction| ExtrudeHeader {
            operation: 4, sides: 1, start: 0, direction, against_direction, offset: None, along: Some(1), against: None, taper: Some(3), extent: 1,
            start_object: None, to_object: None, second_object: None, to_offset: Some(None), measure: Some(1), second_extent: None, second_offset: None, second_taper: None, acts: None, thin: None,
        };
        for direction in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.6, 0.0, 0.8]] {
            assert_eq!(side(&header(direction, false), false, Some(1.5)), 1.5);
            assert_eq!(side(&header(direction, false), false, Some(-1.5)), -1.5);
            // through all: the byte P
            assert_eq!(side(&header(direction, false), false, None), 1.0);
            assert_eq!(side(&header(direction, true), false, None), -1.0);
            // two sides keep their signs
            assert_eq!(side(&header(direction, false), true, Some(-1.5)), 1.0);
        }
    }

    #[test]
    fn the_sides_of_an_extrude_are_taken_from_its_header_or_refused_by_name() {
        let parameter = |role: &str, value: f64| Parameter { name: role.into(), expression: String::new(), value, unit: "mm".into(), role: role.into(), item: None };
        // the items: 1 AlongDistance, 2 AgainstDistance, 3 TaperAngle, 4 Side2TaperAngle
        let ask = |sides: u32, ends: (u32, u32), turned: bool, values: [f64; 4]| {
            let own = ["AlongDistance", "AgainstDistance", "TaperAngle", "Side2TaperAngle"];
            let all: Vec<Parameter> = own.iter().zip(values).map(|(r, v)| parameter(r, v)).collect();
            let h = ExtrudeHeader {
                operation: 4, sides, start: 0, direction: [0.0, 0.0, 1.0], against_direction: turned, offset: None,
                along: (ends.0 == 1).then_some(1), against: (sides == 2 && ends.1 == 1).then_some(2), taper: Some(3), extent: ends.0,
                start_object: None, to_object: None, second_object: None, to_offset: Some(None), measure: Some(1),
                second_extent: Some(ends.1), second_offset: None, second_taper: match sides { 2 => Some(4), 3 => Some(3), _ => None }, acts: None, thin: None,
            };
            let at = |item: Option<u64>, role: &str| Ok(item.map(|i| &all[i as usize - 1]).inspect(|p| assert_eq!(p.role, role)));
            more_sides(&h, at, |what| what.to_string())
                .map(|m| (m.two, m.second_all, m.values.iter().map(|v| v.0).collect::<Vec<_>>()))
                .map_err(|r| (r.code, r.what))
        };
        // an angle of 0 is left out; with two sides both angles are written or none
        assert_eq!(ask(1, (1, 0), false, [1.0, 0.0, 0.0, 0.0]), Ok((false, false, vec![])));
        assert_eq!(ask(1, (1, 0), false, [1.0, 0.0, -0.1, 0.0]), Ok((false, false, vec!["taper"])));
        assert_eq!(ask(3, (1, 0), false, [1.0, 0.0, -0.1, 0.0]), Ok((false, false, vec!["taper"])));
        assert_eq!(ask(2, (1, 1), false, [1.0, -0.5, 0.0, 0.0]), Ok((true, false, vec!["distance", "distance2"])));
        assert_eq!(ask(2, (1, 1), false, [-1.0, -0.5, 0.0, 0.1]), Ok((true, false, vec!["distance", "distance2", "taper", "taper2"])));
        assert_eq!(ask(2, (1, 4), false, [1.0, 0.0, 0.0, 0.0]), Ok((true, true, vec!["distance"])));
        assert_eq!(ask(2, (4, 4), true, [0.0; 4]), Ok((true, true, vec![])));
        // an end at an object has no distance, and the byte P says nothing of it
        assert_eq!(ask(2, (2, 2), true, [0.0; 4]), Ok((true, false, vec![])));
        assert_eq!(ask(2, (2, 1), true, [0.0, 1.0, 0.0, 0.0]), Ok((true, false, vec!["distance2"])));
        assert_eq!(ask(2, (1, 2), false, [1.0, 0.0, 0.0, 0.0]), Ok((true, false, vec!["distance"])));
        let refused = |code, what: &str| Err((code, what.to_string()));
        assert_eq!(ask(2, (2, 4), false, [0.0; 4]), refused("extrude-sides", "two sides, to an object and through all"));
        assert_eq!(ask(2, (4, 2), false, [0.0; 4]), refused("extrude-sides", "two sides, to an object and through all"));
        assert_eq!(ask(2, (1, 1), false, [1.0, -1.0, 0.0, 0.0]), refused("extrude-extent", "no length"));
        assert_eq!(ask(2, (1, 1), false, [1.0, -0.5, 0.1, 0.0]), refused("extrude-taper", "two sides that end on one side of the start"));
        assert_eq!(ask(2, (1, 4), false, [1.0, 0.0, 0.1, 0.0]), refused("extrude-taper", "second side through all"));
        assert_eq!(ask(2, (4, 1), true, [0.0, 1.0, 0.0, 0.0]), refused("extrude-sides", "two sides, turned"));
        assert_eq!(ask(2, (1, 3), false, [1.0, 0.0, 0.0, 0.0]), refused("extrude-sides", "two sides: second side not read"));
    }

    #[test]
    fn an_extrude_of_a_face_is_written_as_a_sketch_that_projects_it() {
        // a plane through the point whose normal is the face's, whichever axis it is along
        for normal in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -0.6, 0.8]] {
            let [at, x, y] = face_plane([1.0, 2.0, 3.0], normal);
            assert_eq!(at, [1.0, 2.0, 3.0]);
            let n = cross(x, y);
            assert!((0..3).all(|k| (n[k] - normal[k]).abs() < 1e-12) && (dot(x, x) - 1.0).abs() < 1e-12 && dot(x, y).abs() < 1e-12, "{normal:?}");
        }
        let h = History {
            features: vec![
                Feature::Sketch { name: "Extrude2 (face)".into(), plane: Some(face_plane([4.0, 3.0, 5.0], [0.0, 0.0, 1.0])), sketch: face_sketch(&[[4.0, 3.0, 5.0]]) },
                Feature::Extrude {
                    name: "Extrude2".into(), sketch: 0, points: vec![], distance: "d3".into(), positive: true, operation: "join",
                    symmetric: None, all: false, offset: None, from: None, face: true, bodies: vec![], more: Sides::default(),
                },
            ],
            ..History::default()
        };
        let written = h.written(7, 2);
        assert_eq!(written[0]["plane"], json!({ "type": "custom", "plane": { "origin": [4.0, 3.0, 5.0], "x_dir": [0.0, 1.0, 0.0], "y_dir": [-1.0, 0.0, 0.0] } }));
        assert_eq!(written[0]["sketch"]["links"], json!([{ "id": "j1", "kind": "project", "source": { "type": "face", "at": [4.0, 3.0, 5.0], "body": "" } }]));
        assert_eq!(written[0]["sketch"]["curves"], json!([]));
        assert_eq!(written[1], json!({
            "type": "extrude", "id": 8, "name": "Extrude2", "sketch": 7, "profiles": { "type": "linked_faces", "links": ["j1"] },
            "extent": { "distance": "d3", "convention": "total_distance", "direction": "positive" }, "operation": "join", "component": 2,
        }));
        // several faces: a link for each in the one sketch, all of them the profile
        let h = History {
            features: vec![
                Feature::Sketch { name: "Extrude3 (face)".into(), plane: Some(face_plane([4.0, 3.0, 5.0], [0.0, 0.0, 1.0])), sketch: face_sketch(&[[4.0, 3.0, 5.0], [9.0, 3.0, 5.0]]) },
                Feature::Extrude {
                    name: "Extrude3".into(), sketch: 0, points: vec![], distance: "d3".into(), positive: false, operation: "cut",
                    symmetric: None, all: false, offset: None, from: None, face: true, bodies: vec![], more: Sides::default(),
                },
            ],
            ..History::default()
        };
        let written = h.written(7, 2);
        assert_eq!(written[0]["sketch"]["links"], json!([
            { "id": "j1", "kind": "project", "source": { "type": "face", "at": [4.0, 3.0, 5.0], "body": "" } },
            { "id": "j2", "kind": "project", "source": { "type": "face", "at": [9.0, 3.0, 5.0], "body": "" } },
        ]));
        assert_eq!(written[1]["profiles"], json!({ "type": "linked_faces", "links": ["j1", "j2"] }));
    }

    #[test]
    fn the_named_values_of_an_extrude_are_stepped_over_by_their_types() {
        let s8 = |t: &str| [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat();
        let s16 = |t: &str| [(t.len() as u32).to_le_bytes().to_vec(), t.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
        let value = |name: &str, kind: &str, bytes: Vec<u8>| [s8(name), s8(kind), bytes].concat();
        let colour = [vec![0; 16], vec![0, 1, 0, 0, 0, 0], s16("BA5EE55E-9982-449B-9D66-9F036540E140"), s16(""), s16("PrismOpaque"), s16(""), 1f32.to_le_bytes().to_vec()].concat();
        let list = |values: &[Vec<u8>]| [(values.len() as u32).to_le_bytes().to_vec(), values.concat(), vec![7]].concat();
        let end = |d: &[u8]| {
            let mut c = Cursor { d, p: 0 };
            properties(&mut c).map(|()| d.len() - c.p)
        };
        // none; a circuit board's three: what it is, its colour, its body's name
        assert_eq!(end(&list(&[])), Some(1));
        let board = [value("PCBBoardExtrude", "IntrinsicMetaTypebool", vec![1]), value("SpecifiedColor", "EA46307F-1FD6-4B11-9C97-353B74F5E413", colour), value("UserDefinedBodyName", "IntrinsicMetaTypeIString", s16("Board"))];
        assert_eq!(end(&list(&board)), Some(1));
        // a type not seen has no known length
        assert_eq!(end(&list(&[value("Other", "IntrinsicMetaTypedouble", vec![0; 8])])), None);
    }

    #[test]
    fn an_offset_follows_its_parameter_when_it_is_renamed() {
        let mut h = History {
            params: vec![json!({ "name": "d1", "expr": "2.5 mm", "unit": "mm" })],
            values: vec![("d1".into(), 2.5)],
            features: vec![Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![], distance: "4 mm".into(), positive: true, operation: "join", symmetric: None, all: false, offset: Some("d1".into()), from: None, bodies: vec![], face: false, more: Sides::default() }],
            losses: Vec::new(),
            ..History::default()
        };
        h.distinct(&mut ["d1".to_string()].into());
        assert!(matches!(&h.features[0], Feature::Extrude { offset: Some(offset), from: None, .. } if offset == "d1_2"));
    }

    #[test]
    fn streams_that_are_not_a_design_are_refused_by_name() {
        assert_eq!(read(b"", b"").unwrap_err().code, "streams");
        assert_eq!(of_design(b"not a zip").unwrap_err().code, "streams");
    }

    /// A Combine 10 with the tools' holders 12 and 13 and the target's 14; each holder names
    /// a selection (22 to 24) of one body record (32 to 34: bodies 42 to 44, made by 50);
    /// `foreign`: the list in front holds an entry and the GUID is set.
    fn combine_streams(operation: u32, keep: bool, component: bool, foreign: bool, gone: bool) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, s8, streams};
        let version = 8;
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, version)));
            out
        };
        let mut combine = vec![0, 0];
        combine.extend(operation.to_le_bytes());
        combine.extend(if foreign { list(&[50]) } else { list(&[]) });
        combine.extend([keep as u8, component as u8]);
        combine.extend(1u32.to_le_bytes());
        combine.push(0);
        combine.extend(312u64.to_le_bytes());
        for l in [&[12u64, 13][..], &[], &[33], &[14]] {
            combine.extend(list(l));
        }
        combine.extend(s16(if foreign { "0a000000-0000-0000-0000-000000000001" } else { "00000000-0000-0000-0000-000000000000" }));
        combine.extend([0, 0, 0]);
        // a holder with an attribute in front of its list
        let holder = |selection: u64| {
            let mut out = vec![0, 1];
            out.extend(1u32.to_le_bytes());
            out.extend(s8("DcFeatureOperationIdFlag"));
            out.extend(s8("IntrinsicMetaTypeuint64"));
            out.extend(312u64.to_le_bytes());
            out.extend(list(&[selection]));
            out
        };
        let record = |body: u64, gone: bool| {
            let mut out = vec![0, 0];
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            out.extend([gone as u8, 1]);
            out.extend(plain(body, version));
            out.extend(plain(50, version));
            out
        };
        let selection = |record: u64| [vec![0, 0], plain(record, version)].concat();
        streams(
            version,
            &[
                ("2A94257F-0000-0000-0000-000000000000", 10, "", combine),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", holder(22)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", holder(23)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", holder(24)),
                ("9716F783-0000-0000-0000-000000000000", 22, "", selection(32)),
                ("9716F783-0000-0000-0000-000000000000", 23, "", selection(33)),
                ("9716F783-0000-0000-0000-000000000000", 24, "", selection(34)),
                ("D26351F0-0000-0000-0000-000000000000", 32, "", record(42, gone)),
                ("D26351F0-0000-0000-0000-000000000000", 33, "", record(43, gone)),
                ("D26351F0-0000-0000-0000-000000000000", 34, "", record(44, false)),
                ("D3937028-0000-0000-0000-000000000000", 42, "", vec![0, 0]),
                ("D3937028-0000-0000-0000-000000000000", 43, "", vec![0, 0]),
                ("D3937028-0000-0000-0000-000000000000", 44, "", vec![0, 0]),
                ("DD405BC2-0000-0000-0000-000000000000", 50, "", vec![0, 0]),
                ("2F4C1849-0000-0000-0000-000000000000", 60, "", [vec![0, 0, 0], list(&[50, 10])].concat()),
            ],
            &[],
        )
    }

    /// A ComponentFromBodies 75 of the component 1 (item list 31) whose holder 12 names,
    /// through the selection 22, the body record 32 (body 42, made by `maker`); it refers
    /// to the base feature 74 of the component 4 (item list 34), which has an extrude 77
    /// behind it. 61 is an extrude of the component 1, 62 a base feature of it.
    fn mover_streams(gone: bool, maker: u64) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ends = |list: u64| [vec![0, 0], plain(list, v)].concat();
        let mut record = vec![0, 0];
        record.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
        record.extend([gone as u8, 1]);
        record.extend(plain(42, v));
        record.extend(plain(maker, v));
        let mut list = vec![0, 0, 0];
        list.extend(3u32.to_le_bytes());
        [61, 62, 75].iter().for_each(|&f| list.extend(plain(f, v)));
        let classes = [COMPONENT, ITEM_LIST, OWNER, EXTRUDE, BASE_FEATURE, MOVER, PROFILE, BODY_SELECTION, BODY_RECORD, BODY, "2F4C1849"].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        streams(
            v,
            &[
                object(0, 1, vec![0, 0]),
                object(0, 4, vec![0, 0]),
                object(1, 31, vec![0, 0]),
                object(1, 34, vec![0, 0]),
                object(2, 41, [vec![0, 0], plain(31, v), plain(1, v)].concat()),
                object(2, 44, [vec![0, 0], plain(34, v), plain(4, v)].concat()),
                object(3, 61, ends(31)),
                object(4, 62, ends(31)),
                object(5, 75, [vec![0, 0], plain(12, v), plain(74, v), plain(31, v)].concat()),
                object(6, 12, [vec![0, 0], plain(22, v)].concat()),
                object(7, 22, [vec![0, 0], plain(32, v)].concat()),
                object(8, 32, record),
                object(9, 42, vec![0, 0]),
                object(4, 74, ends(34)),
                object(3, 77, ends(34)),
                object(10, 60, list),
            ],
            &[],
        )
    }

    #[test]
    fn a_derived_base_feature_gives_its_body_objects_and_its_maker() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [DERIVED, MIRROR_COMPONENT, EXTERNAL_DERIVED, EXTRUDE].map(class);
        let record = |bodies: &[u64], zero: u32, maker: Option<u64>| {
            let mut r = vec![!bodies.is_empty() as u8];
            if !bodies.is_empty() {
                r.extend((bodies.len() as u32).to_le_bytes());
                bodies.iter().for_each(|&b| r.extend([plain(b, v), zero.to_le_bytes().to_vec()].concat()));
            }
            r.extend(1u32.to_le_bytes());
            r.push(0);
            r.extend(maker.map_or(vec![0], |m| plain(m, v)));
            r.extend([0; 12]);
            r
        };
        let (meta, bulk) = streams(
            v,
            &[
                (classes[0].as_str(), 10, "", record(&[21, 22, 31, 32], 0, Some(50))),
                (classes[0].as_str(), 11, "", record(&[], 0, Some(51))),
                (classes[0].as_str(), 12, "", record(&[23, 33], 0, None)),
                (classes[0].as_str(), 13, "", record(&[24, 34], 0, Some(52))),
                (classes[0].as_str(), 14, "", record(&[25, 35], 7, Some(50))),
                (classes[0].as_str(), 15, "", vec![2, 0, 0, 0, 0, 0, 0, 0]),
                (classes[1].as_str(), 50, "", vec![0, 0]),
                (classes[2].as_str(), 51, "", vec![0, 0]),
                (classes[3].as_str(), 52, "", vec![0, 0]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let read = |id| derived_record(&design, id);
        assert_eq!(read(10), Some(Derived { bodies: vec![21, 22, 31, 32], maker: Some(50) }));
        assert_eq!(read(10).unwrap().source(&design), "mirrored copies of another component's bodies");
        // one without bodies has its maker right behind the byte
        assert_eq!(read(11), Some(Derived { bodies: vec![], maker: Some(51) }));
        assert_eq!(read(11).unwrap().source(&design), "copies of bodies of another design");
        assert_eq!(read(12), Some(Derived { bodies: vec![23, 33], maker: None }));
        assert_eq!(read(12).unwrap().source(&design), "copies whose source the file does not name");
        assert_eq!(read(13).unwrap().source(&design), "copies made by a feature that is not read");
        // another layout is not guessed at
        assert_eq!(read(14), None);
        assert_eq!(read(15), None);
    }

    #[test]
    fn the_end_of_an_id_is_no_reference_to_the_root() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let guid = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        // the selection's own id again behind the record it names, as every selection has it:
        // 411 is 9B 01 and six zeros
        let again = [&411u64.to_le_bytes()[..], &[0; 8]].concat();
        let selection = [vec![0, 0], plain(390, v), again].concat();
        let (root, own, record) = (guid("23FD63FB"), guid(BODY_SELECTION), guid(BODY_RECORD));
        let objects = [(root.as_str(), 0, "", vec![0, 0]), (own.as_str(), 411, "", selection), (record.as_str(), 390, "", vec![0, 0])];
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        assert_eq!(Design::new(&meta, &bulk).unwrap().refs(411), [390]);
    }

    #[test]
    fn a_body_moved_into_a_new_component_is_not_one_of_the_component_it_left() {
        let gone = |gone| {
            let (meta, bulk) = mover_streams(gone, 61);
            moved_out(&structure::meta(&meta).unwrap(), &bulk).into_iter().collect::<Vec<u64>>()
        };
        assert_eq!(gone(true), [42]);
        // a body whose record does not say that it is gone stays
        assert_eq!(gone(false), [0u64; 0]);
    }

    /// What [`brought`] gives the component 4 (item list 34; its features 74, the base feature,
    /// and 77) for the ComponentFromBodies 75. `list`: the feature list, each with its class,
    /// the item list it is of and the objects it names; `records`: body record, maker; the
    /// holder 1rr names the record rr by a selection of the body, 2rr by one of an edge, the
    /// edge set 3rr has the holder 2rr. The sketch 70 is of the feature 60 of the component 1,
    /// and the holder 90 names it as a profile.
    fn chain(list: &[(&str, u64, u64, &[u64])], records: &[(u64, u64)]) -> Result<Brought, String> {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let refs = |ids: &[u64]| ids.iter().fold(vec![0, 0], |mut d, &i| {
            d.extend(plain(i, v));
            d
        });
        let mut objects: Vec<(&str, u64, Vec<u8>)> = Vec::new();
        for (component, items) in [(1, 31), (3, 33), (4, 34)] {
            objects.extend([(COMPONENT, component, vec![0, 0]), (ITEM_LIST, items, vec![0, 0]), (OWNER, items + 10, refs(&[items, component]))]);
        }
        for (group, f, items, named) in list {
            objects.push((group, *f, refs(&[named, &[*items][..]].concat())));
        }
        for &(record, maker) in records {
            let own = [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![1, 1], plain(49, v), plain(maker, v)].concat();
            objects.extend([
                (BODY_RECORD, record, own),
                (BODY_SELECTION, 400 + record, refs(&[record])),
                (FACES_PROFILE, 500 + record, refs(&[record])),
                (PROFILE, 100 + record, refs(&[400 + record])),
                (PROFILE, 200 + record, refs(&[500 + record])),
                (EDGE_SET, 300 + record, refs(&[200 + record])),
            ]);
        }
        let ids: Vec<u8> = list.iter().flat_map(|f| plain(f.1, v)).collect();
        objects.extend([
            (BODY, 49, vec![0, 0]),
            (PROFILE, 90, refs(&[91])),
            (SELECTION, 91, [vec![0; 24], s16("1_70")].concat()),
            (BASE_FEATURE, 73, refs(&[33])),
            (BASE_FEATURE, 74, refs(&[34])),
            (EXTRUDE, 77, refs(&[34])),
            (FEATURES, 99, [vec![0, 0, 0], (list.len() as u32).to_le_bytes().to_vec(), ids].concat()),
        ]);
        let classes: Vec<String> = objects.iter().map(|o| format!("{}-0000-0000-0000-000000000000", o.0)).collect();
        let objects: Vec<_> = classes.iter().zip(objects).map(|(c, o)| (c.as_str(), o.1, "", o.2)).collect();
        let (meta, bulk) = streams(v, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let homes: HashMap<u64, (u64, u64)> = [(70, (1, 60))].into();
        brought(&design, &changes(&design, &Vec::new()).unwrap(), &homes, 75, &[74, 77]).map_err(|r| r.what)
    }

    #[test]
    fn a_moved_body_takes_every_feature_that_acts_on_it_along() {
        const MOVED_IT: (&str, u64, u64, &[u64]) = (MOVER, 75, 31, &[120, 74]);
        let lists = |list: &[(&str, u64, u64, &[u64])], records: &[(u64, u64)]| chain(list, records).map(|b| b.list);
        // the extrude alone, its sketch in front of it, in place of the base feature; what
        // changes another body or stands behind the mover is not of it, a sketch on the body
        // changes nothing
        let sketch = (SKETCH_FEATURE, 60, 31, &[120][..]);
        let one = chain(
            &[sketch, (EXTRUDE, 61, 31, &[90]), (EXTRUDE, 62, 31, &[]), (EXTRUDE, 63, 31, &[121]), (SKETCH_FEATURE, 64, 31, &[220]), MOVED_IT, (EXTRUDE, 65, 31, &[120])],
            &[(20, 61), (21, 62)],
        )
        .unwrap();
        assert_eq!((one.list, one.records), (vec![60, 61, 77], [20].into()));
        assert_eq!(one.theirs, [(60, 1), (61, 1)].into());
        // a cut and a fillet behind it, in their order; the fillet's other body does not count
        let several: [(&str, u64, u64, &[u64]); 6] = [sketch, (EXTRUDE, 61, 31, &[90]), (EXTRUDE, 62, 31, &[]), (FILLET, 63, 31, &[321, 320]), (EXTRUDE, 64, 31, &[90, 120]), MOVED_IT];
        let all = chain(&several, &[(20, 61), (21, 62)]).unwrap();
        assert_eq!((all.list, all.records), (vec![60, 61, 63, 64, 77], [20].into()));
        // a kind that is not read comes along: the history is refused by its name
        assert_eq!(lists(&[(EXTRUDE, 61, 31, &[]), ("29EF07D3", 62, 31, &[220]), MOVED_IT], &[(20, 61)]), Ok(vec![61, 62, 77]));
        // through a third component, what each did to the body
        let through: [(&str, u64, u64, &[u64]); 5] = [(EXTRUDE, 61, 33, &[]), (FILLET, 62, 33, &[320]), (MOVER, 71, 33, &[120, 73]), (FILLET, 63, 31, &[321]), (MOVER, 75, 31, &[121, 74])];
        let third = chain(&through, &[(20, 61), (21, 73)]).unwrap();
        assert_eq!((third.list, third.theirs), (vec![61, 62, 63, 77], [(61, 3), (62, 3), (63, 1)].into()));
    }

    #[test]
    fn a_moved_body_that_was_imported_takes_the_base_feature_along() {
        const MOVED_IT: (&str, u64, u64, &[u64]) = (MOVER, 75, 31, &[120, 74]);
        let import = (BASE_FEATURE, 62, 31, &[][..]);
        // changed before it moved: the base feature that holds it in front, of two bodies one
        let changed = chain(&[import, (FILLET, 63, 31, &[320]), MOVED_IT], &[(20, 62), (21, 62)]).unwrap();
        assert_eq!((changed.list, changed.theirs, changed.records), (vec![62, 63, 77], [(62, 1), (63, 1)].into(), [20].into()));
        // moved as it was: the component's own base feature holds that solid
        let alone = chain(&[import, MOVED_IT, (FILLET, 63, 31, &[320])], &[(20, 62)]).unwrap();
        assert_eq!((alone.list, alone.theirs.len()), (vec![74, 77], 0));
    }

    #[test]
    fn the_list_of_the_bodies_an_extrude_made_says_which_entry_of_the_profile_each_is() {
        let of = |ids: &[u64]| entries_of(ids);
        let even = |n: u64| (0..n).map(|k| 1681 + 5 * k).collect::<Vec<_>>();
        assert_eq!(of(&even(2)), [0, 1]);
        assert_eq!(of(&even(3)), [0, 1, 2]);
        assert_eq!(of(&even(4)), [1, 2, 0, 3]);
        assert_eq!(of(&even(5)), [2, 1, 3, 0, 4]);
        assert_eq!(of(&even(10)), [7, 3, 0, 4, 8, 6, 2, 1, 5, 9]);
        assert_eq!(of(&even(13)), [10, 6, 2, 1, 5, 9, 11, 7, 3, 0, 4, 8, 12]);
        // what an edit added is a run of its own: `Air_Quality_Sensor_Assembly` 18822,
        // `CNC-Router v34` 34926
        assert_eq!(of(&[18875, 18880, 18885, 18890, 18911]), [1, 2, 0, 3, 4]);
        assert_eq!(of(&[34968, 34973, 34978, 34983, 93583, 93588, 93593, 93598]), [1, 2, 0, 3, 5, 6, 4, 7]);
        // ids that do not rise are one run: `DIY_Electronics_Cabinet_v68` 143947
        assert_eq!(of(&[147088, 295945, 146786, 155778, 146164, 144001, 299844]), of(&even(7)));
    }

    #[test]
    fn an_extrudes_several_bodies_are_named_in_the_order_of_the_first_point_in_each() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let class = "0D57BD2F-0000-0000-0000-000000000000";
        // four squares 10 mm wide beside each other, 20 mm apart; the lines of the k-th are
        // 10 k + 1 to 10 k + 4
        let corners = |k: usize| [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]].map(|q: V2| [q[0] + 20.0 * k as f64, q[1]]);
        let drawn: Vec<(u64, V2, V2)> = (0..4).flat_map(|k| (0..4).map(move |i| (10 * k as u64 + i as u64 + 1, corners(k)[i], corners(k)[(i + 1) % 4]))).collect();
        let sketch = lines(&drawn);
        let pieces = |squares: &[usize]| {
            let mut d = [vec![0, 0], plain(41, v), (squares.len() as u32).to_le_bytes().to_vec()].concat();
            for k in squares {
                d.extend([1u32, 4].map(u32::to_le_bytes).concat());
                for i in 1..5 {
                    d.extend(1u32.to_le_bytes());
                    d.extend([10 * *k as u64 + i, 0].map(u64::to_le_bytes).concat());
                    d.extend([1u32, 1, 1].map(u32::to_le_bytes).concat());
                    d.extend([0; 8]);
                }
                d.push(1);
                d.extend(0u32.to_le_bytes());
            }
            d.extend([0; 19]);
            d
        };
        let told = |squares: &[usize], made: &[u64], points: &[usize]| {
            let objects = [(class, 41, "", vec![0, 0]), (class, 50, "", pieces(squares))];
            let (meta, bulk) = streams(v, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            let all = profile(&design, 50, &sketch).unwrap();
            assert_eq!(all.len(), squares.len());
            let points: Vec<V2> = points.iter().map(|k| *all.iter().find(|p| (p[0] / 20.0) as usize == *k).unwrap()).collect();
            told_apart(&design, made, 50, &sketch, &points)
        };
        // of four the list holds the entries 1, 2, 0, 3: here the squares 1, 0, 2, 3
        let made = [105, 110, 115, 120];
        assert_eq!(told(&[2, 1, 0, 3], &made, &[0, 1, 2, 3]), Some(vec![110, 105, 115, 120]));
        assert_eq!(told(&[2, 1, 0, 3], &made, &[3, 2, 1, 0]), Some(vec![120, 115, 105, 110]));
        // fewer entries than bodies, an entry without a point
        assert_eq!(told(&[2, 1, 0], &made, &[0, 1, 2]), None);
        assert_eq!(told(&[2, 1, 0, 3], &made, &[0, 1, 2]), None);
    }

    #[test]
    fn a_moved_body_whose_features_are_not_all_had_is_refused_by_name() {
        const MOVED_IT: (&str, u64, u64, &[u64]) = (MOVER, 75, 31, &[120, 74]);
        let refused = |list: &[(&str, u64, u64, &[u64])], records: &[(u64, u64)]| chain(list, records).unwrap_err();
        let extrude = (EXTRUDE, 61, 31, &[][..]);
        assert_eq!(refused(&[(BASE_FEATURE, 62, 33, &[]), (FILLET, 63, 31, &[320]), MOVED_IT], &[(20, 62)]), "ComponentFromBodies: a feature of another component");
        assert_eq!(refused(&[MOVED_IT, (BASE_FEATURE, 62, 31, &[])], &[(20, 62)]), "ComponentFromBodies: body made in a third component");
        assert_eq!(refused(&[MOVED_IT, extrude], &[(20, 61)]), "ComponentFromBodies: body made in a third component");
        assert_eq!(refused(&[(EXTRUDE, 61, 33, &[]), MOVED_IT], &[(20, 61)]), "ComponentFromBodies: a feature of another component");
        assert_eq!(refused(&[extrude, (FILLET, 62, 33, &[320]), MOVED_IT], &[(20, 61)]), "ComponentFromBodies: a feature of another component");
        assert_eq!(refused(&[extrude, (MOVER, 75, 31, &[120, 121, 74])], &[(20, 61), (21, 61)]), "ComponentFromBodies: several bodies");
        assert_eq!(refused(&[(REVOLVE, 61, 31, &[]), MOVED_IT], &[(20, 61), (21, 61)]), "ComponentFromBodies: one of a revolve's several bodies");
        // the other body of an extrude stands beside it: whether it can be named is told later
        assert_eq!(chain(&[extrude, MOVED_IT], &[(20, 61), (21, 61)]).unwrap().beside, [21]);
        // of the two pieces of a cut the second goes, then the first
        assert_eq!(refused(&[extrude, (EXTRUDE, 62, 31, &[120]), (MOVER, 75, 31, &[121, 74])], &[(20, 61), (21, 62)]), "ComponentFromBodies: a piece of another body");
    }

    #[test]
    fn a_body_left_beside_a_moved_one_is_named_to_be_removed() {
        const MOVED_IT: (&str, u64, u64, &[u64]) = (MOVER, 75, 31, &[120, 74]);
        // the second extrude cuts the first one's body and leaves a second piece of it
        let brought = chain(&[(EXTRUDE, 61, 31, &[]), (EXTRUDE, 62, 31, &[120]), MOVED_IT], &[(20, 61), (21, 62)]).unwrap();
        assert_eq!((brought.list, brought.beside), (vec![61, 62, 77], vec![21]));
        // a body of a feature that does not come along is not there to be removed
        let alone = chain(&[(EXTRUDE, 61, 31, &[]), (EXTRUDE, 62, 31, &[]), MOVED_IT], &[(20, 61), (21, 62)]).unwrap();
        assert_eq!((alone.list, alone.beside), (vec![61, 77], vec![]));
    }

    #[test]
    fn a_sketch_of_another_component_stands_in_front_of_the_extrude_that_uses_it() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [EXTRUDE, PROFILE, SELECTION, SKETCH_FEATURE].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let names = |ids: &[u64]| ids.iter().fold(vec![0, 0], |mut d, &i| {
            d.extend(plain(i, v));
            d
        });
        let selection = |sketch: u64| [vec![0; 24], s16(&format!("1_{sketch}"))].concat();
        // the extrudes 61, 62 and 63 with a profile of the sketches 70, 71 and of both
        let (meta, bulk) = streams(
            v,
            &[
                object(0, 61, names(&[11])),
                object(0, 62, names(&[12])),
                object(0, 63, names(&[11, 12])),
                object(1, 11, names(&[21])),
                object(1, 12, names(&[22])),
                object(2, 21, selection(70)),
                object(2, 22, selection(71)),
                object(3, 80, vec![0, 0]),
                object(3, 81, vec![0, 0]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        // the sketch 70 is of the feature 80 of the component 1, the sketch 71 of 81 of 4
        let homes: HashMap<u64, (u64, u64)> = [(70, (1, 80)), (71, (4, 81))].into();
        let order = |list: &[u64]| [list.iter().enumerate().map(|(i, &f)| (f, i)).collect::<HashMap<u64, usize>>()];
        let all = order(&[80, 61, 81, 62, 63]);
        // the other component's sketch, before the extrude; once for two extrudes
        assert_eq!(lent(&design, &homes, &all, 4, &[61]), (vec![80, 61], (1, 0)));
        assert_eq!(lent(&design, &homes, &all, 4, &[61, 81, 62, 63]), (vec![80, 61, 81, 62, 63], (1, 0)));
        assert_eq!(lent(&design, &homes, &all, 1, &[80, 61, 62, 63]), (vec![80, 61, 81, 62, 63], (1, 0)));
        // the component's own sketch is not lent, nor one that does not stand before the
        // extrude in the feature list
        assert_eq!(lent(&design, &homes, &all, 1, &[61]), (vec![61], (0, 0)));
        assert_eq!(lent(&design, &homes, &order(&[61, 80]), 4, &[61]), (vec![61], (0, 0)));
        // what the list leaves out stands where the timeline has it
        assert_eq!(lent(&design, &homes, &order(&[80]), 4, &[61]), (vec![61], (0, 0)));
        let both = |list: &[u64], timeline: &[u64]| [order(list), order(timeline)].concat();
        assert_eq!(lent(&design, &homes, &both(&[80], &[80, 61]), 4, &[61]), (vec![80, 61], (1, 0)));
        assert_eq!(lent(&design, &homes, &both(&[80], &[61, 80]), 4, &[61]), (vec![61], (0, 0)));
    }

    #[test]
    fn a_sketch_drawn_inside_a_base_feature_stands_in_front_of_the_extrude_that_uses_it() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let classes = [EXTRUDE, PROFILE, SELECTION, SKETCH, BASE_FEATURE, BASE_EDIT, SKETCH_FRAME].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        let refs = |ids: &[u64]| ids.iter().fold(vec![0, 0], |mut d, &i| {
            d.extend(plain(i, v));
            d
        });
        // the sketch's plane is y = 0.5 cm, its normal the design's y
        let turned = [-1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let frame = turned.iter().fold(vec![0; 22], |mut d, x: &f64| {
            d.extend(x.to_le_bytes());
            d
        });
        let (meta, bulk) = streams(
            v,
            &[
                object(0, 61, refs(&[11])),
                object(0, 62, refs(&[11])),
                object(1, 11, refs(&[21])),
                object(2, 21, [vec![0; 24], s16("1_70")].concat()),
                object(3, 70, refs(&[50, 40])),
                object(3, 71, refs(&[51])),
                object(3, 72, refs(&[52, 41])),
                object(4, 80, refs(&[50])),
                object(4, 81, refs(&[52])),
                object(4, 82, refs(&[52])),
                object(5, 50, vec![0, 0]),
                object(5, 51, vec![0, 0]),
                object(5, 52, vec![0, 0]),
                object(6, 40, frame),
                object(6, 41, vec![0; 5]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        // the one base feature that refers to the sketch's 493A89BA; not one of none or of two
        let bases = [(1, 80), (1, 81), (1, 82)];
        assert_eq!([70, 71, 72].map(|s| drawn_inside(&design, &bases, s)), [Some((1, 80)), None, None]);
        assert_eq!([70, 71, 72].map(|s| sketch_frame(&design, s)), [Some(turned), None, Some(IDENTITY)]);
        // the sketch itself, once, behind its base feature and in front of its first extrude, in
        // the base feature's component as in another
        let homes: HashMap<u64, (u64, u64)> = [(70, (1, 80))].into();
        let order = |list: &[u64]| [list.iter().enumerate().map(|(i, &f)| (f, i)).collect::<HashMap<u64, usize>>()];
        assert_eq!(lent(&design, &homes, &order(&[80, 61, 62]), 1, &[80, 61, 62]), (vec![80, 70, 61, 62], (0, 1)));
        assert_eq!(lent(&design, &homes, &order(&[80, 61, 62]), 4, &[61, 62]), (vec![70, 61, 62], (0, 1)));
        // a base feature behind the extrude
        assert_eq!(lent(&design, &homes, &order(&[61, 80]), 1, &[61, 80]), (vec![61, 80], (0, 0)));
    }

    #[test]
    fn sketches_of_one_plane_look_the_same_way() {
        let z = [0.0, 0.0, 1.0];
        let a = ([0.0, 0.0, 5.0], z);
        assert!(one_plane(a, ([12.0, -3.0, 5.0], z)));
        assert!(!one_plane(a, ([0.0, 0.0, 5.1], z)));
        assert!(!one_plane(a, ([0.0, 0.0, 5.0], [0.0, 0.0, -1.0])));
        assert!(!one_plane(a, ([0.0, 0.0, 5.0], [0.0, 0.1, 0.995])));
    }

    #[test]
    fn the_tools_a_combine_used_up_are_told_by_their_records() {
        let gone = |keep, gone| {
            let (meta, bulk) = combine_streams(0, keep, false, false, gone);
            used_up(&structure::meta(&meta).unwrap(), &bulk).into_iter().collect::<Vec<u64>>()
        };
        // the tools' bodies, not the target's
        assert_eq!(gone(false, true), [42, 43]);
        // kept tools stay, and so does a tool whose record does not say that it is gone
        assert_eq!(gone(true, true), [0u64; 0]);
        assert_eq!(gone(false, false), [0u64; 0]);
    }

    /// The feature list 60 of the extrude 50 and the RemoveBody 10, whose holder 12 names,
    /// through the selection 22, the body records `records` (32: body 42, 33: body 43, both
    /// made by 50); a second RemoveBody 11 of the record 33 is in no feature list.
    fn remove_streams(records: &[u64], gone: bool) -> (Vec<u8>, Vec<u8>) {
        remove_streams_in(records, gone, &[])
    }

    /// The same with a timeline 70 of the features `timeline`.
    fn remove_streams_in(records: &[u64], gone: bool, timeline: &[u64]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, v)));
            out
        };
        // the holder twice and its selection, as the file has them
        let remove = |holder: u64, selection: u64| [vec![0, 0], plain(holder, v), list(&[holder, selection])].concat();
        let holder = |selection: u64| [vec![0, 0], list(&[selection])].concat();
        let selection = |records: &[u64]| [vec![0, 0], records.iter().flat_map(|r| plain(*r, v)).collect()].concat();
        let record = |body: u64, gone: bool| [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![gone as u8, 1], plain(body, v), plain(50, v)].concat();
        let classes = [REMOVE_BODY, PROFILE, BODY_SELECTION, BODY_RECORD, BODY, EXTRUDE, "2F4C1849", TIMELINE].map(class);
        let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
        streams(
            v,
            &[
                object(0, 10, remove(12, 22)),
                object(0, 11, remove(13, 23)),
                object(1, 12, holder(22)),
                object(1, 13, holder(23)),
                object(2, 22, selection(records)),
                object(2, 23, selection(&[33])),
                object(3, 32, record(42, gone)),
                object(3, 33, record(43, true)),
                object(4, 42, vec![0, 0]),
                object(4, 43, vec![0, 0]),
                object(5, 50, vec![0, 0]),
                object(6, 60, [vec![0, 0, 0], list(&[50, 10])].concat()),
                object(7, 70, [vec![0, 0], plain(60, v), vec![1], list(timeline)].concat()),
            ],
            &[],
        )
    }

    #[test]
    fn a_remove_body_names_one_body_and_its_record_says_it_is_gone() {
        let read = |records: &[u64], gone| {
            let (meta, bulk) = remove_streams(records, gone);
            let meta = structure::meta(&meta).unwrap();
            let bodies = removed(&meta, &bulk).into_iter().collect::<Vec<u64>>();
            (removed_body(&Design::new(&meta, &bulk).unwrap(), 10), bodies)
        };
        // the one of the feature list, not the other, which nothing holds
        assert_eq!(read(&[32], true), (Some(32), vec![42]));
        // one that the timeline alone holds, as a paste that cut the body makes it
        let (meta, bulk) = remove_streams_in(&[32], true, &[50, 11, 10]);
        let meta = structure::meta(&meta).unwrap();
        assert_eq!(removed(&meta, &bulk).into_iter().collect::<Vec<u64>>(), [42, 43]);
        // a body whose record does not say that it is gone stays
        assert_eq!(read(&[32], false), (Some(32), vec![]));
        // no record, or two: not guessed at
        assert_eq!(read(&[], true), (None, vec![]));
        assert_eq!(read(&[32, 33], true), (None, vec![]));
    }

    #[test]
    fn a_remove_body_of_a_base_features_body_is_told_from_one_of_another_features() {
        let read_as = |version, maker: &'static str, list: &[u64], gone| {
            let (meta, bulk) = remove_streams(&[32], gone);
            let meta = structure::meta(&meta).unwrap();
            let mut design = Design::new(&meta, &bulk).unwrap();
            design.class.get_mut(&50).unwrap().0 = maker;
            design.class.get_mut(&10).unwrap().1 = version;
            removes_base_body(&design, list, 10)
        };
        let read = |maker, list: &[u64], gone| read_as(0, maker, list, gone);
        assert!(!read_as(1, BASE_FEATURE, &[50, 10], true));
        assert!(read(BASE_FEATURE, &[50, 10], true));
        assert!(read(DERIVED, &[50, 10], true));
        assert!(!read(EXTRUDE, &[50, 10], true));
        assert!(!read(BASE_FEATURE, &[10], true));
        assert!(!read(BASE_FEATURE, &[50, 10], false));
    }

    #[test]
    fn a_body_that_is_removed_has_its_name_from_the_feature_that_made_it() {
        let (meta, bulk) = remove_streams(&[32], true);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let extrude = || Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() };
        let (makers, none) = (HashMap::from([(50, 0)]), BTreeSet::new());
        let named_with = |made: &[u64], gone: &BTreeSet<u64>, before: &[u64], taken: &[Taken]| {
            let records = HashMap::from([(50, made.to_vec())]);
            let join = Feature::Extrude { name: "Extrude2".into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "join", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() };
            let mut h = History { features: std::iter::once(extrude()).chain((!taken.is_empty()).then_some(join)).collect(), ..History::default() };
            let known = Known { before, gone, makers: &makers, records: &records, mirrored: &none, patterned: &none, taken, told: &none };
            let bodies = known.named(&design, &[32], &mut h.features).map_err(|e| e.0)?;
            h.features.extend(bodies.into_iter().map(|body| Feature::Remove { name: "RemoveBody1".into(), body }));
            Ok::<_, String>(h.written(4, 2))
        };
        let named = |made: &[u64], gone: &BTreeSet<u64>, before: &[u64]| named_with(made, gone, before, &[]);
        let written = named(&[32], &none, &[50]).unwrap();
        assert_eq!(written[0]["body_names"], json!(["Body 32"]));
        assert_eq!(written[1], json!({ "type": "remove", "id": 5, "name": "RemoveBody1", "bodies": ["Body 32"], "component": 2 }));
        // one of two bodies of one extrude, a body already gone, one of another component
        assert_eq!(named(&[32, 33], &none, &[50]).unwrap_err(), "one of an extrude's several bodies");
        assert_eq!(named(&[32], &BTreeSet::from([32]), &[50]).unwrap_err(), "body used up");
        assert_eq!(named(&[32], &none, &[]).unwrap_err(), "bodies of another component");
        // the one body a join made of all the bodies of one extrude; one the join took in
        let written = named_with(&[32, 33], &none, &[50], &[Taken { into: 32, used: vec![33], at: 1 }]).unwrap();
        assert_eq!(written[1]["participants"], json!(["Body 32", "Body 33"]));
        assert_eq!(written[2]["bodies"], json!(["Body 32"]));
        assert_eq!(named_with(&[32, 33], &none, &[50], &[Taken { into: 33, used: vec![32], at: 1 }]).unwrap_err(), "one of an extrude's several bodies");
    }

    #[test]
    fn a_fillet_names_the_one_body_its_edges_are_of() {
        let edged = |records: &[u64], holders: [Option<u64>; 2], made: &[u64], gone: &[u64]| {
            let (meta, bulk) = remove_streams(records, false);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            let (makers, none, gone) = (HashMap::from([(50, 0)]), BTreeSet::new(), gone.iter().copied().collect());
            let records = HashMap::from([(50, made.to_vec())]);
            let mut features = vec![Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() }];
            let known = Known { before: &[50], gone: &gone, makers: &makers, records: &records, mirrored: &none, patterned: &none, taken: &[], told: &none };
            let body = known.edged(&design, None, holders, &mut features);
            (body, features[0].body_names().into_iter().map(|n| n.clone()).collect::<Vec<_>>())
        };
        let one = (Some("Body 32".to_string()), vec!["Body 32".to_string()]);
        assert_eq!(edged(&[32], [Some(12), None], &[32], &[]), one);
        assert_eq!(edged(&[32], [None, Some(12)], &[32], &[]), one);
        // edges of two bodies, a selection of two records or of none, a body that is gone, one
        // of the two bodies of one extrude, no selection: no name, and none for the maker
        let none = (None, Vec::new());
        assert_eq!(edged(&[32], [Some(12), Some(13)], &[32], &[]), none);
        assert_eq!(edged(&[32, 33], [Some(12), None], &[32], &[]), none);
        assert_eq!(edged(&[], [Some(12), None], &[32], &[]), none);
        assert_eq!(edged(&[32], [Some(12), None], &[32], &[32]), none);
        assert_eq!(edged(&[32], [Some(12), None], &[32, 33], &[]), none);
        assert_eq!(edged(&[32], [None, None], &[32], &[]), none);
    }

    #[test]
    fn an_extrude_from_a_face_starts_at_a_point_where_no_body_is() {
        let sketch = |plane| Feature::Sketch { name: "Sketch1".into(), plane, sketch: json!({}) };
        assert_eq!(aside(&sketch(None)), Some([1e4, 0.0, 0.0]));
        assert_eq!(aside(&sketch(Some([[0.0, 10.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]))), Some([-1e4, 10.0, 0.0]));
    }

    #[test]
    fn bodies_of_two_histories_have_names_of_their_own_and_one_alone_has_none() {
        let extrude = |bodies: &[&str]| Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies: bodies.iter().map(|b| b.to_string()).collect(), face: false, more: Sides::default() };
        let fillet = |body: &str| Feature::Fillet { name: "Fillet1".into(), edges: vec![[0.0; 3]], radius: "1 mm".into(), body: Some(body.into()) };
        let chamfer = |body: &str| Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[0.0; 3]], distance: "1 mm".into(), second: None, flip: false, body: Some(body.into()) };
        let history = |features| History { features, ..History::default() };
        let one = history(vec![extrude(&["Body 3"]), fillet("Body 3"), chamfer("Body 3")]);
        let written = one.written(1, 2);
        assert_eq!((&written[0]["body_names"], &written[1]["body"], &written[2]["body"]), (&json!(["Body 3"]), &json!("Body 3"), &json!("Body 3")));

        let mut taken = BTreeSet::new();
        let mut first = one.clone();
        first.distinct_bodies(&mut taken);
        assert_eq!(first, one);
        // another design's bodies of the same numbers, the second piece of a cut one with it
        let mut second = history(vec![extrude(&["Body 3"]), extrude(&["Body 4"]), fillet("Body 3"), Feature::Remove { name: "RemoveBody1".into(), body: "Body 3 (1)".into() }]);
        second.distinct_bodies(&mut taken);
        assert_eq!(second, history(vec![extrude(&["Body 3_2"]), extrude(&["Body 4"]), fillet("Body 3_2"), Feature::Remove { name: "RemoveBody1".into(), body: "Body 3_2 (1)".into() }]));

        // one body in the whole file: SolidCraft's own name
        let mut alone = one.clone();
        alone.alone();
        let written = alone.written(1, 2);
        assert_eq!((written[0].get("body_names"), written[1].get("body"), written[2].get("body")), (None, None, None));
        // two bodies, or a body another feature names: as they are
        for kept in [history(vec![extrude(&["Body 3"]), extrude(&[]), fillet("Body 3")]), history(vec![extrude(&["Body 3"]), fillet("Body 3"), Feature::Remove { name: "RemoveBody1".into(), body: "Body 3".into() }])] {
            let mut alone = kept.clone();
            alone.alone();
            assert_eq!(alone, kept);
        }
    }

    #[test]
    fn a_shell_says_its_sides_its_chain_and_its_holder() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let null = || vec![0u8];
        let read = |version: u32, lead: &[u8], inside: Vec<u8>, outside: Vec<u8>, lists: &[u32], holder: u64| {
            let mut fields = [lead.to_vec(), inside, outside].concat();
            lists.iter().for_each(|n| fields.extend(n.to_le_bytes()));
            fields.extend(plain(holder, v));
            let classes = [SHELL, ITEM, PROFILE].map(|g| format!("{g}-0000-0000-0000-000000000000"));
            let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
            let (meta, bulk) = streams(v, &[object(0, 10, fields), object(1, 20, vec![0, 0]), object(1, 21, vec![0, 0]), object(2, 30, vec![0, 0])], &[]);
            let meta = structure::meta(&meta).unwrap();
            let mut design = Design::new(&meta, &bulk).unwrap();
            design.class.get_mut(&10).unwrap().1 = version;
            shell_record(&design, 10)
        };
        let item = |id: u64| plain(id, v);
        let shell = |chain, inside, outside| Some(ShellRecord { chain, inside, outside, holder: 30 });
        assert_eq!(read(3, &[0, 0, 1, 0], item(20), null(), &[0, 0, 0, 1], 30), shell(true, Some(20), None));
        assert_eq!(read(2, &[0, 1, 0, 0, 0, 0, 0], null(), item(21), &[0, 0, 1], 30), shell(false, None, Some(21)));
        assert_eq!(read(3, &[0, 0, 1, 0], item(20), item(21), &[0, 0, 0, 1], 30), shell(true, Some(20), Some(21)));
        // no thickness, a thickness or a holder of another class, a byte or a count not seen, another version
        assert_eq!(read(3, &[0, 0, 1, 0], null(), null(), &[0, 0, 0, 1], 30), None);
        assert_eq!(read(3, &[0, 0, 1, 0], item(30), null(), &[0, 0, 0, 1], 30), None);
        assert_eq!(read(3, &[0, 0, 1, 0], item(20), null(), &[0, 0, 0, 1], 20), None);
        assert_eq!(read(3, &[0, 0, 2, 0], item(20), null(), &[0, 0, 0, 1], 30), None);
        assert_eq!(read(3, &[0, 0, 1, 1], item(20), null(), &[0, 0, 0, 1], 30), None);
        assert_eq!(read(3, &[0, 0, 1, 0], item(20), null(), &[0, 0, 0, 2], 30), None);
        assert_eq!(read(4, &[0, 0, 1, 0], item(20), null(), &[0, 0, 0, 1], 30), None);
    }

    #[test]
    fn a_shell_is_written_with_its_faces_or_its_body() {
        let shell = |body: Option<&str>, faces: Vec<[f64; 3]>, outside, chain| {
            let h = History {
                features: vec![Feature::Shell { name: "Shell1".into(), body: body.map(Into::into), faces, thickness: "d3".into(), outside, chain }],
                ..History::default()
            };
            h.written(7, 2)[0].clone()
        };
        assert_eq!(
            shell(None, vec![[1.0, 2.0, 3.0]], false, true),
            json!({ "type": "shell", "id": 7, "name": "Shell1", "faces": [[1.0, 2.0, 3.0]], "thickness": "d3", "component": 2, "tangent_chain": true })
        );
        assert_eq!(
            shell(Some("Body1"), vec![], true, false),
            json!({ "type": "shell", "id": 7, "name": "Shell1", "faces": [], "thickness": "d3", "component": 2, "body": "Body1", "direction": "outside" })
        );
    }

    #[test]
    fn a_face_kept_at_several_times_is_a_point_inside_every_copy() {
        let tag = vec![("1".to_string(), vec![301])];
        // a rectangle from (x, 0) to (x + w, 2) in the plane z = `z`
        let copy = |x: f64, w: f64, z: f64, forward: bool| {
            let corners = [[x, 0.0, z], [x + w, 0.0, z], [x + w, 2.0, z], [x, 2.0, z]];
            let edges: Vec<NamedEdge> = (0..4).map(|k| NamedEdge { curve: Some(EdgeCurve::Line { origin: corners[k], direction: [1.0, 0.0, 0.0] }), ends: Some((corners[k], corners[(k + 1) % 4])) }).collect();
            StoredFace {
                record: None,
                face: TaggedFace { tags: tag.clone(), surface: Some(Surface::Plane { origin: [x, 0.0, z], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) },
                forward,
                borders: Some((0..4).map(|k| [0, 1, 2].map(|i| (corners[k][i] + corners[(k + 1) % 4][i]) / 2.0)).collect()), outline: None,
                alone: Some(edges),
                around: None,
            }
        };
        let of = |faces: &[StoredFace], picks: usize| offset_points(faces, &vec![tag.clone(); picks]);
        let points = of(&[copy(0.0, 10.0, 5.0, true), copy(8.0, 10.0, 5.0, true)], 1).unwrap();
        assert!(points.len() == 1 && points[0][0] > 8.0 && points[0][0] < 10.0 && points[0][2] == 5.0, "{points:?}");
        // no point in both, another plane, the other side, two picks of three copies
        for faces in [vec![copy(0.0, 10.0, 5.0, true), copy(12.0, 10.0, 5.0, true)], vec![copy(0.0, 10.0, 5.0, true), copy(8.0, 10.0, 6.0, true)], vec![copy(0.0, 10.0, 5.0, true), copy(8.0, 10.0, 5.0, false)]] {
            assert_eq!(of(&faces, 1).unwrap_err().0, "several copies of the face");
        }
        assert_eq!(of(&[copy(0.0, 10.0, 5.0, true), copy(8.0, 10.0, 5.0, true), copy(9.0, 10.0, 5.0, true)], 2).unwrap_err().0, "several copies of the face");
    }

    /// An extrude (class version 8) or a revolve: the profile holder 13 and behind it
    /// `lists`, the GUID and three bytes; `cut` bytes are missing at its end.
    fn sweep(revolve: bool, operation: u32, lists: &[&[u64]], cut: usize) -> Vec<u8> {
        use crate::structure::tests::{plain, s16};
        let v = 8;
        let list = |ids: &[u64]| ids.iter().fold((ids.len() as u32).to_le_bytes().to_vec(), |mut d, &i| {
            d.extend(plain(i, v));
            d
        });
        let mut f = vec![0, 0];
        if revolve {
            f.extend([operation.to_le_bytes(), 2u32.to_le_bytes()].concat());
            f.extend([0, 1, 1, 0, 0]);
            f.extend([vec![0], plain(40, v), plain(12, v), vec![0], plain(60, v), vec![0]].concat());
        } else {
            f.extend([0, 0, 0]);
            f.extend([operation, 1, 0].iter().flat_map(|x| x.to_le_bytes()));
            f.extend([0, 0]);
            f.extend(0u32.to_le_bytes());
            f.extend([0.0f64, 0.0, 1.0].iter().flat_map(|x| x.to_le_bytes()));
            f.extend([0; 7]);
            f.extend(1u32.to_le_bytes());
            f.extend([0; 1 + 18 + 1 + 1 + 4 + 11]);
        }
        f.extend(list(&[13]));
        lists.iter().for_each(|l| f.extend(list(l)));
        f.extend(s16("00000000-0000-0000-0000-000000000000"));
        f.extend([0, 0, 0]);
        f.truncate(f.len() - cut);
        f
    }

    /// What [`taken_in`] gives for the feature 10 and the features behind it (class, id,
    /// fields), those of `own` in its component with the bodies. The body records 32 (body
    /// 42) and 33 (body 43) are gone when `gone` holds them; the selections of the holder
    /// 14 name both, those of 15 the 33, those of 16 the 34 (body 44).
    fn joined(kind: &str, join: Vec<u8>, later: &[(&str, u64, Vec<u8>)], own: &[u64], gone: &[u64]) -> BTreeSet<u64> {
        both(kind, join, later, own, gone).0
    }

    /// `Iteration 1.f3z`, `1st stage planet carrier`: Extrude4 cuts the hub out of the body
    /// and Extrude5, cutting the ring, names the body both came from.
    #[test]
    fn a_body_an_earlier_cut_parted_has_no_name_for_a_later_one() {
        let parted = |operation, made: &[u64], before: &[u64], record| {
            let (meta, bulk) = sweeps(EXTRUDE, sweep(false, operation, &[&[], &[], &[15]], 0), &[], &[]);
            let design = Design::new(&meta, &bulk).unwrap();
            let (none, makers) = (BTreeSet::new(), HashMap::new());
            let records = HashMap::from([(10, made.to_vec())]);
            Known { before, gone: &none, makers: &makers, records: &records, mirrored: &none, patterned: &none, taken: &[], told: &none }.parted(&design, record)
        };
        // the cut names 33 and made 34
        assert!(parted(2, &[34], &[10], 33));
        // a body it does not name, a cut that made none, a join, a cut that comes later
        assert!(!parted(2, &[34], &[10], 32));
        assert!(!parted(2, &[], &[10], 33));
        assert!(!parted(1, &[34], &[10], 33));
        assert!(!parted(2, &[34], &[], 33));
    }

    /// The same, and what [`taken_whole`] gives.
    fn both(kind: &str, join: Vec<u8>, later: &[(&str, u64, Vec<u8>)], own: &[u64], gone: &[u64]) -> (BTreeSet<u64>, BTreeSet<u64>) {
        let (meta, bulk) = sweeps(kind, join, later, gone);
        let features: Vec<u64> = [10].into_iter().chain(later.iter().map(|l| l.1)).collect();
        let (mine, others) = features.iter().partition(|f| **f == 10 || own.contains(f));
        let none = [0; NEUTRAL.len()];
        let design = Design::new(&meta, &bulk).unwrap();
        (taken_in(&design, &features, &vec![(1, mine, none), (2, others, none)]), taken_whole(&design, &features))
    }

    /// The streams [`joined`] reads.
    fn sweeps(kind: &str, join: Vec<u8>, later: &[(&str, u64, Vec<u8>)], gone: &[u64]) -> (structure::Meta, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let list = |ids: &[u64]| ids.iter().fold([vec![0, 0], (ids.len() as u32).to_le_bytes().to_vec()].concat(), |mut d, &i| {
            d.extend(plain(i, v));
            d
        });
        let record = |id: u64| [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![gone.contains(&id) as u8, 1], plain(id + 10, v), plain(10, v)].concat();
        let mut objects = vec![(kind, 10, join)];
        objects.extend(later.iter().cloned());
        objects.extend([12, 13].map(|id| (PROFILE, id, vec![0, 0])));
        objects.extend([(14, vec![22, 23]), (15, vec![23]), (16, vec![24])].map(|(id, l)| (PROFILE, id, list(&l))));
        objects.extend([22, 23, 24].map(|id| (BODY_SELECTION, id, [vec![0, 0], plain(id + 10, v)].concat())));
        objects.extend([32, 33, 34].map(|id| (BODY_RECORD, id, record(id))));
        objects.extend([42, 43, 44].map(|id| (BODY, id, vec![0, 0])));
        objects.push((ITEM, 40, vec![0, 0]));
        let named: Vec<(String, u64, Vec<u8>)> = objects.into_iter().map(|(c, id, d)| (format!("{c}-0000-0000-0000-000000000000"), id, d)).collect();
        let (meta, bulk) = streams(v, &named.iter().map(|(c, id, d)| (c.as_str(), *id, "", d.clone())).collect::<Vec<_>>(), &[]);
        let mut meta = structure::meta(&meta).unwrap();
        meta.classes.iter_mut().filter(|c| c.guid.starts_with(EXTRUDE)).for_each(|c| c.version = 8);
        (meta, bulk)
    }

    #[test]
    fn the_bodies_a_join_took_in_whole_are_told_by_its_second_list_and_their_records() {
        for revolve in [false, true] {
            let kind = if revolve { REVOLVE } else { EXTRUDE };
            let read = |operation, lists: &[&[u64]], gone: &[u64], cut| joined(kind, sweep(revolve, operation, lists, cut), &[], &[], gone);
            // with three lists and with four; not the survivor 33, though the holder names it
            assert_eq!(read(1, &[&[], &[32], &[14]], &[32], 0), [42].into(), "{revolve}");
            assert_eq!(read(1, &[&[], &[], &[32], &[14]], &[32], 0), [42].into(), "{revolve}");
            let none = |operation, lists: &[&[u64]], gone: &[u64], cut| {
                assert_eq!(read(operation, lists, gone, cut), BTreeSet::new(), "{revolve} {operation} {lists:?} {gone:?} {cut}");
            };
            // a record that does not say that its body is gone
            none(1, &[&[], &[32], &[14]], &[], 0);
            // a survivor that is gone, none, and one the holder does not tell
            none(1, &[&[], &[32], &[14]], &[32, 33], 0);
            none(1, &[&[], &[32, 33], &[14]], &[32, 33], 0);
            none(1, &[&[], &[32], &[]], &[32], 0);
            // a body the feature made, a cut, a list that names something else
            none(1, &[&[32], &[], &[14]], &[32], 0);
            none(2, &[&[], &[32], &[14]], &[32], 0);
            none(1, &[&[], &[32, 42], &[14]], &[32], 0);
            // lists that are cut off, too few, too many or not laid out as read
            for cut in 1..140 {
                none(1, &[&[], &[32], &[14]], &[32], cut);
            }
            none(1, &[&[32], &[14]], &[32], 0);
            none(1, &[&[], &[], &[], &[32], &[14]], &[32], 0);
            none(1, &[&[33], &[], &[32], &[14]], &[32], 0);
        }
    }

    #[test]
    fn a_cut_or_a_join_names_its_bodies_where_there_are_others() {
        let acted = |operation, lists: &[&[u64]], gone: &[u64], several| {
            let (meta, bulk) = sweeps(EXTRUDE, vec![0, 0], &[(EXTRUDE, 11, sweep(false, operation, lists, 0))], &[]);
            let design = Design::new(&meta, &bulk).unwrap();
            // three bodies of one feature that gives each its name
            let records = HashMap::from([(10, vec![32, 33, 34])]);
            let (makers, mirrored) = (HashMap::new(), BTreeSet::from([32, 33, 34]));
            let gone: BTreeSet<u64> = gone.iter().copied().collect();
            let known = Known { before: &[10], gone: &gone, makers: &makers, records: &records, mirrored: &mirrored, patterned: &BTreeSet::new(), taken: &[], told: &BTreeSet::new() };
            known.acted(&design, 11, several, &mut []).join(", ")
        };
        for several in [false, true] {
            assert_eq!(acted(2, &[&[], &[], &[15]], &[], several), "Body 33");
            assert_eq!(acted(2, &[&[], &[], &[14]], &[], several), "Body 32, Body 33");
            assert_eq!(acted(1, &[&[], &[], &[16]], &[], several), "Body 34");
        }
        // a join: the body that stays first; of several sketches, which one takes the other
        // in is not known
        assert_eq!(acted(1, &[&[], &[32], &[14]], &[], false), "Body 33, Body 32");
        assert_eq!(acted(1, &[&[], &[32], &[14]], &[], true), "");
        // two that stay, one taken in that is not named, all taken in
        assert_eq!(acted(1, &[&[], &[], &[14]], &[], false), "");
        assert_eq!(acted(1, &[&[], &[34], &[15]], &[], false), "");
        assert_eq!(acted(1, &[&[], &[32, 33], &[14]], &[], false), "");
        // every body there is, a body that is gone, no holder, a new body, an intersect
        assert_eq!(acted(2, &[&[], &[], &[14]], &[34], false), "");
        assert_eq!(acted(2, &[&[], &[], &[15]], &[33], false), "");
        assert_eq!(acted(2, &[&[], &[], &[]], &[], false), "");
        assert_eq!(acted(4, &[&[34], &[], &[]], &[], false), "");
        assert_eq!(acted(3, &[&[], &[], &[15]], &[], false), "");
    }

    #[test]
    fn a_body_a_join_took_in_stays_when_the_body_it_went_into_may_have_changed_since() {
        let join = || sweep(false, 1, &[&[], &[32], &[14]], 0);
        let after = |later: &[(&str, u64, Vec<u8>)], own: &[u64]| joined(EXTRUDE, join(), later, own, &[32]);
        let out: BTreeSet<u64> = [42].into();
        let extrude = |operation, holder: u64| (EXTRUDE, 11, sweep(false, operation, &[&[], &[], &[holder]], 0));
        // sketches, joins, new bodies and a cut of another body leave it whole
        assert_eq!(after(&[(SKETCH_FEATURE, 11, vec![0, 0])], &[11]), out);
        assert_eq!(after(&[extrude(1, 15)], &[11]), out);
        assert_eq!(after(&[(EXTRUDE, 11, sweep(false, 4, &[&[34], &[], &[]], 0))], &[11]), out);
        assert_eq!(after(&[extrude(2, 16)], &[11]), out);
        // a cut of it: the body stays, and is told to be named; not one that is not gone
        let (later, own) = ([extrude(2, 15)], [11]);
        assert_eq!(both(EXTRUDE, join(), &later, &own, &[32]), (BTreeSet::new(), out.clone()));
        assert_eq!(both(EXTRUDE, join(), &later, &own, &[]).1, BTreeSet::new());
        assert_eq!(both(EXTRUDE, sweep(false, 2, &[&[], &[32], &[14]], 0), &later, &own, &[32]).1, BTreeSet::new());
        // a cut of it, in whatever component, and one that does not tell what it cuts
        assert!(after(&[extrude(2, 15)], &[11]).is_empty());
        assert!(after(&[extrude(2, 15)], &[]).is_empty());
        assert!(after(&[(EXTRUDE, 11, sweep(false, 2, &[&[], &[], &[]], 0))], &[11]).is_empty());
        // a feature that names edges or faces, not bodies: in its component, not in another
        assert!(after(&[(FILLET, 11, vec![0, 0])], &[11]).is_empty());
        assert_eq!(after(&[(FILLET, 11, vec![0, 0])], &[]), out);
        // a RemoveBody of another body, and one of it
        let remove = |holder: u64| (REMOVE_BODY, 11, [vec![0, 0], crate::structure::tests::plain(holder, 8)].concat());
        assert_eq!(after(&[remove(16)], &[11]), out);
        assert!(after(&[remove(15)], &[11]).is_empty());
        // the body it went into, taken in whole by a later join into 44, and that one cut
        let later = (EXTRUDE, 11, sweep(false, 1, &[&[], &[33], &[15, 16]], 0));
        assert_eq!(joined(EXTRUDE, join(), std::slice::from_ref(&later), &[11], &[32, 33]), [42, 43].into());
        let cut = (EXTRUDE, 9, sweep(false, 2, &[&[], &[], &[16]], 0));
        assert!(joined(EXTRUDE, join(), &[later, cut], &[9, 11], &[32, 33]).is_empty());
    }

    #[test]
    fn a_combine_gives_its_operation_its_options_and_its_bodies() {
        let read = |operation, keep, component, foreign| {
            let (meta, bulk) = combine_streams(operation, keep, component, foreign, true);
            let meta = structure::meta(&meta).unwrap();
            combine_record(&Design::new(&meta, &bulk).unwrap(), 10)
        };
        let record = |operation, keep, component, foreign| Some(CombineRecord { operation, keep, component, foreign, tools: vec![12, 13], target: 14 });
        assert_eq!(read(0, false, false, false), record(0, false, false, false));
        assert_eq!(read(1, true, false, false), record(1, true, false, false));
        assert_eq!(read(2, false, true, false), record(2, false, true, false));
        assert_eq!(read(0, false, false, true), record(0, false, false, true));
        // an operation that is not known: not read
        assert_eq!(read(3, false, false, false), None);
        // a holder names one selection of one body record, which names its body and its maker
        let (meta, bulk) = combine_streams(0, false, false, false, true);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!(held_body(&design, 12), Some(32));
        assert_eq!(held_body(&design, 14), Some(34));
        assert_eq!(body_record(&design, 32), Some((42, 50, true)));
        assert_eq!(body_record(&design, 34), Some((44, 50, false)));
        // what is no holder of a body, and what is no body record
        assert_eq!(held_body(&design, 22), None);
        assert_eq!(body_record(&design, 42), None);
    }

    #[test]
    fn a_body_record_names_the_import_feature_of_the_same_body() {
        use crate::structure::tests::{plain, streams};
        // 41 and 51 are the timeline's bodies of the own bodies 40 and 50, each naming the
        // other; 61 names 40, which does not name it
        let class = format!("{BODY}-0000-0000-0000-000000000000");
        let objects: Vec<_> = [(40, 41), (41, 40), (50, 51), (51, 50), (61, 40)].map(|(id, to)| (class.as_str(), id, "", [vec![0, 0], plain(to, 8)].concat())).into();
        let (meta, bulk) = streams(8, &objects, &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let base = |body| Feature::Base { name: "Base".into(), body, kept: None, step: String::new(), named: None };
        let named = |object: u64| {
            let mut features = vec![base(40), base(50)];
            let found = name_imported(&mut features, &design, object, "Body 7".into());
            let names = features.iter().map(|f| matches!(f, Feature::Base { named: Some(n), .. } if n == "Body 7")).collect::<Vec<_>>();
            (found, names)
        };
        assert_eq!(named(41), (true, vec![true, false]));
        assert_eq!(named(51), (true, vec![false, true]));
        // a Form's body is one object
        assert_eq!(named(50), (true, vec![false, true]));
        assert_eq!(named(61), (false, vec![false, false]));
    }

    #[test]
    fn a_combine_and_the_names_of_its_bodies_are_written() {
        let extrude = |name: &str, bodies: Vec<String>| Feature::Extrude { name: name.into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies, face: false, more: Sides::default() };
        let h = History {
            features: vec![
                extrude("Extrude1", vec!["Body 34".into()]),
                extrude("Extrude2", vec![]),
                Feature::Combine { name: "Combine1".into(), operation: "cut", target: "Body 34".into(), tools: vec!["Body 32".into(), "Body 33".into()], keep: true },
            ],
            ..History::default()
        };
        let written = h.written(4, 2);
        assert_eq!(written[0]["body_names"], json!(["Body 34"]));
        // an extrude no Combine names leaves the names to SolidCraft
        assert_eq!(written[1].get("body_names"), None);
        assert_eq!(written[2], json!({ "type": "combine", "id": 6, "name": "Combine1", "operation": "cut", "target": "Body 34", "tools": ["Body 32", "Body 33"], "keep_tools": true, "component": 2 }));
    }

    #[test]
    fn a_tool_that_stands_as_its_copy_is_an_import_feature_in_front_of_its_combine() {
        let tool = |holder, named: &str| Feature::Tool { name: "Combine1 (tool)".into(), holder, kept: ("BREP.b.smb".into(), 3), step: String::new(), named: named.into() };
        let mut h = History {
            features: vec![
                tool(12, "Tool 12"),
                Feature::Combine { name: "Combine1".into(), operation: "cut", target: "Body 34".into(), tools: vec!["Tool 12".into()], keep: false },
                tool(13, "Tool 13"),
            ],
            ..History::default()
        };
        assert_eq!(h.tools(), [(12, "BREP.b.smb".to_string(), 3), (13, "BREP.b.smb".to_string(), 3)]);
        h.set_tool(12, "ISO".into());
        let written = h.written(4, 2);
        assert_eq!((&written[0]["type"], &written[0]["step"], &written[0]["body_names"]), (&json!("import"), &json!("ISO"), &json!(["Tool 12"])));
        assert_eq!((&written[2]["step"], &written[2]["body_names"]), (&json!(""), &json!(["Tool 13"])));
        assert_eq!(written[1]["tools"], json!(["Tool 12"]));
    }

    #[test]
    fn a_combines_tool_is_the_record_its_copys_number_stands_at() {
        use crate::structure::tests::{blob, container, plain, streams};
        let version = 8;
        let list = |ids: &[u64]| [(ids.len() as u32).to_le_bytes().to_vec(), ids.iter().flat_map(|id| plain(*id, version)).collect()].concat();
        let copy = |number: u64| [&[0, 0], &number.to_le_bytes()[..], &plain(20, version)].concat();
        let mut numbers = vec![0, 0];
        numbers.extend(2u32.to_le_bytes());
        (0..=2u64).for_each(|k| numbers.extend((7 << 40 | k).to_le_bytes()));
        numbers.extend([0, 0]);
        numbers.extend(2u32.to_le_bytes());
        [90u64, 80].iter().for_each(|id| numbers.extend(id.to_le_bytes()));
        let (meta, bulk) = streams(
            version,
            &[
                ("CD57BC48-50EC-47DC-975A-FB6DEA72F4DA", 31, "", container(41, 20, version)),
                ("40DCC3F41D-E94F-B3B1-3E95-9B6ABE572C", 41, "", blob("BREP.b.smb", &[(0, 52)], 31, version)),
                ("E55D0457-0000-0000-0000-000000000000", 900, "", numbers),
                // three holders, each of one selection: of a copy the blob keeps, of one it
                // does not, and of none
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", [vec![0, 0], list(&[22])].concat()),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", [vec![0, 0], list(&[23])].concat()),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", [vec![0, 0], list(&[24])].concat()),
                ("2CA5A1CD-0000-0000-0000-000000000000", 15, "", [vec![0, 0], list(&[22, 23])].concat()),
                ("5A1BF548-0000-0000-0000-000000000000", 22, "", [vec![0, 0], plain(60, version)].concat()),
                ("9716F783-0000-0000-0000-000000000000", 23, "", [vec![0, 0], plain(61, version)].concat()),
                ("9716F783-0000-0000-0000-000000000000", 24, "", vec![0, 0]),
                ("C46D3EEB-0000-0000-0000-000000000000", 60, "", copy(80)),
                ("C46D3EEB-0000-0000-0000-000000000000", 61, "", copy(70)),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let of = |component, holder| kept_tool(&design, &kept_records(&design), component, holder);
        assert_eq!(of(20, 12), Some(("BREP.b.smb".to_string(), 2)));
        assert_eq!((of(20, 13), of(20, 14), of(20, 15)), (None, None, None));
        // a number is one of its component only
        assert_eq!(of(21, 12), None);
    }

    #[test]
    fn a_feature_with_a_message_of_the_level_error_failed() {
        use crate::structure::tests::{plain, streams};
        let version = 8;
        let message = |refs: &[u64], level: u32| {
            let mut out = vec![0, 1, 0, 0, 0, 0];
            out.extend((refs.len() as u32).to_le_bytes());
            refs.iter().for_each(|id| out.extend(plain(*id, version)));
            if !refs.is_empty() {
                out.extend(level.to_le_bytes());
            }
            out
        };
        let feature = |message: u64| [vec![0, 0], plain(message, version)].concat();
        let (meta, bulk) = streams(
            version,
            &[
                ("DD405BC2-0000-0000-0000-000000000000", 10, "", feature(20)),
                ("DD405BC2-0000-0000-0000-000000000000", 11, "", feature(21)),
                ("DD405BC2-0000-0000-0000-000000000000", 12, "", feature(22)),
                ("DD405BC2-0000-0000-0000-000000000000", 13, "", feature(23)),
                ("5FBE538E-0000-0000-0000-000000000000", 20, "", message(&[], 0)),
                ("5FBE538E-0000-0000-0000-000000000000", 21, "", message(&[30], 2)),
                ("5FBE538E-0000-0000-0000-000000000000", 22, "", message(&[30], 3)),
                ("5FBE538E-0000-0000-0000-000000000000", 23, "", message(&[30, 31], 3)),
                ("1ABFB679-0000-0000-0000-000000000000", 30, "", vec![0, 0]),
                ("1ABFB679-0000-0000-0000-000000000000", 31, "", vec![0, 0]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!([20, 21, 22, 23].map(|id| messages(&design, id)), [Some((0, 0)), Some((1, 2)), Some((1, 3)), Some((2, 3))]);
        assert_eq!([10, 11, 12, 13].map(|id| in_error(&design, id)), [false, false, true, true]);
    }

    #[test]
    fn a_hole_whose_wall_is_longer_than_its_depth_goes_through() {
        // a drill of 5 mm radius from (0, -10, 0) along y into a shaft of 10 mm radius about z:
        // its wall ends on the far side between y = 8.66 and y = 10
        let circle = NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [0.0, -10.0, 0.0], normal: [0.0, 1.0, 0.0], major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 1.0 }), ends: None };
        let far = |y: [f64; 3]| NamedEdge {
            curve: Some(EdgeCurve::Spline { degree: 1, knots: vec![0.0, 1.0, 2.0], multiplicities: vec![2, 1, 2], points: vec![[5.0, y[0], 0.0], [0.0, y[1], 5.0], [5.0, y[2], 0.0]], weights: None, closed: true, tolerance: 0.0 }),
            ends: None,
        };
        let wall = |edges: Vec<NamedEdge>| StoredFace {
            record: None,
            borders: None,
            outline: None,
            face: TaggedFace {
                tags: Vec::new(),
                surface: Some(Surface::Cone { centre: [0.0; 3], axis: [0.0, 1.0, 0.0], major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 1.0, sine: 0.0, cosine: 1.0 }),
            },
            forward: false,
            alone: None,
            around: Some(edges),
        };
        let face = wall(vec![far([8.66, 10.0, 8.66]), circle.clone()]);
        let past = |face: &StoredFace, depth| runs_past(face, [0.0, -10.0, 0.0], [0.0, 1.0, 0.0], 5.0, depth);
        assert!(past(&face, 16.0));
        // the depth ends in the far side: through too; behind it the depth says what it did
        assert!(past(&face, 19.0));
        assert!(!past(&face, 25.0));
        // of another size, from another point, the other way
        assert!(!runs_past(&face, [0.0, -10.0, 0.0], [0.0, 1.0, 0.0], 4.0, 16.0));
        assert!(!runs_past(&face, [0.0, -9.0, 0.0], [0.0, 1.0, 0.0], 5.0, 16.0));
        assert!(!runs_past(&face, [0.0, -10.0, 0.0], [0.0, -1.0, 0.0], 5.0, 16.0));
        // a flat end says nothing: another hole on the axis may have made it
        let flat = NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [0.0, 10.0, 0.0], normal: [0.0, 1.0, 0.0], major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 1.0 }), ends: None };
        assert!(!past(&wall(vec![circle, flat]), 16.0));
    }

    /// A Split 10 by the objects `tools` select (each its class, its id and what it refers
    /// to) of the bodies whose records are `cut`; it made the records `made`. The records 34
    /// and 36 are of the extrude 50, 35 and 37 of the Split. The plane's frame 26 lies at
    /// x = 1 cm with u = y and v = z; 29 is the name of the plane, 30 the recipe of the face
    /// with the tag 4. `long`: the layout with one empty list more. The tool's holder 12 has
    /// the identity as its transform 13.
    fn split_streams(tools: &[(&str, &[u64])], cut: &[u64], made: &[u64], long: bool, tail: [u8; 3]) -> (Vec<u8>, Vec<u8>) {
        split_streams_moved(tools, cut, made, long, tail, Some(&[]))
    }

    /// The same with the numbers `moved` in the tool holder's transform (none: the
    /// identity), or without a transform.
    fn split_streams_moved(tools: &[(&str, &[u64])], cut: &[u64], made: &[u64], long: bool, tail: [u8; 3], moved: Option<&[f64]>) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, version)));
            out
        };
        let mut split = vec![0, 1, 0, 0, 0, 0, 1];
        split.extend(1u32.to_le_bytes());
        split.extend(plain(16, version));
        split.extend([0; 8]);
        split.extend(list(&[12]));
        if long {
            split.extend(list(&[]));
        }
        split.extend(list(made));
        split.extend(list(&[]));
        split.extend(if cut.is_empty() { list(&[]) } else { list(&[14]) });
        split.extend(s16("00000000-0000-0000-0000-000000000000"));
        split.extend(tail);
        let mut frame = vec![0, 0, 0];
        for v in [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            frame.extend(f64::to_le_bytes(v));
        }
        frame.push(1);
        let record = |body: u64, maker: u64| {
            let mut out = vec![0, 0];
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            out.extend([0, 1]);
            out.extend(plain(body, version));
            out.extend(plain(maker, version));
            out
        };
        let refers = |ids: &[u64]| {
            let mut out = vec![0, 0];
            ids.iter().for_each(|id| out.extend(plain(*id, version)));
            out
        };
        let class = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let ids = |from: u64, n: usize| (from..from + n as u64).collect::<Vec<u64>>();
        let mut objects = vec![
            (class(SPLIT), 10, split),
            (class("2E3AC990"), 16, vec![0, 0]),
            (class(PROFILE), 12, [vec![0, 0], list(&ids(60, tools.len())), moved.map_or(vec![], |_| plain(13, version))].concat()),
            (class(PROFILE), 14, [vec![0, 0], list(&ids(20, cut.len()))].concat()),
            (class(FRAME), 26, frame),
            (class(PLANE_NAME), 29, vec![0, 0]),
            (class(RECIPE), 30, recipe(&[&[("4", &[301])]], "face_recipe_data")),
            (class("E2CEFD18"), 31, vec![0, 0]),
            (class(BODY_RECORD), 34, record(44, 50)),
            (class(BODY_RECORD), 35, record(45, 10)),
            (class(BODY_RECORD), 36, record(46, 50)),
            (class(BODY_RECORD), 37, record(47, 10)),
            (class(BODY), 44, vec![0, 0]),
            (class(BODY), 45, vec![0, 0]),
            (class(BODY), 46, vec![0, 0]),
            (class(BODY), 47, vec![0, 0]),
            (class("DD405BC2"), 50, vec![0, 0]),
        ];
        if let Some(m) = moved {
            let mut d = vec![0; 5];
            m.iter().for_each(|x| d.extend(x.to_le_bytes()));
            objects.push((class(HOLDER_TRANSFORM), 13, d));
        }
        // the objects of one class stand together
        let mut selections: Vec<(String, u64, Vec<u8>)> = tools.iter().zip(60..).map(|((group, to), id)| (class(group), id, refers(to))).collect();
        selections.extend(cut.iter().zip(20..).map(|(record, id)| (class(BODY_SELECTION), id, refers(&[*record]))));
        selections.sort_by(|a, b| a.0.cmp(&b.0));
        objects.extend(selections);
        let objects: Vec<(&str, u64, &str, Vec<u8>)> = objects.iter().map(|(class, id, fields)| (class.as_str(), *id, "", fields.clone())).collect();
        streams(version, &objects, &[])
    }

    const BY_PLANE: (&str, &[u64]) = (PLANE_SELECTION, &[29, 26]);
    const BY_FACE: (&str, &[u64]) = (FACES_PROFILE, &[30]);

    #[test]
    fn a_split_is_read_by_its_lists() {
        let read = |cut: &[u64], made: &[u64], long, tail| {
            let (meta, bulk) = split_streams(&[BY_PLANE], cut, made, long, tail);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            split_record(&design, 10)
        };
        let record = |made: &[u64], bodies: &[u64]| SplitRecord { tools: vec![12], made: made.to_vec(), bodies: bodies.to_vec() };
        for long in [false, true] {
            assert_eq!(read(&[34], &[35], long, [0; 3]), Some(record(&[35], &[14])));
            assert_eq!(read(&[34], &[35, 37], long, [0; 3]), Some(record(&[35, 37], &[14])));
            assert_eq!(read(&[], &[35], long, [0; 3]), Some(record(&[35], &[])));
        }
        // other bytes behind the GUID, and a made body that is no body record
        assert_eq!(read(&[34], &[35], false, [0, 1, 0]), None);
        assert_eq!(read(&[34], &[44], false, [0; 3]), None);
    }

    #[test]
    fn a_split_gives_its_body_its_piece_and_its_plane_turned_round() {
        let plane = |tag: &str, z: f64, normal: [f64; 3], forward: bool, alone: bool| StoredFace {
            face: TaggedFace { tags: vec![(tag.to_string(), vec![301])], surface: Some(Surface::Plane { origin: [0.0, 0.0, z], normal, u: [1.0, 0.0, 0.0] }) },
            forward,
            alone: alone.then(Vec::new),
            around: None,
            borders: None, outline: None,
            record: None,
        };
        let up = [0.0, 0.0, 1.0];
        let sideways = [plane("4", 5.0, [1.0, 0.0, 0.0], true, true)];
        let parts = |tools: &[(&str, &[u64])], cut: &[u64], made: &[u64], faces: &[StoredFace]| {
            let (meta, bulk) = split_streams(tools, cut, made, false, [0; 3]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            split_parts(&design, 10, || faces)
        };
        // of a Split of one body into two by one plane: the body, the piece and the plane
        let read = |tools: &[(&str, &[u64])], cut: &[u64], made: &[u64], faces: &[StoredFace]| {
            parts(tools, cut, made, faces).map(|p| match p.by {
                SplitBy::Planes(planes, false) if planes.len() == 1 => (p.bodies[0], p.made[0], planes[0]),
                other => panic!("{other:?}"),
            })
        };
        let normal = |p: [[f64; 3]; 3]| cross(p[1], p[2]);
        // a plane: u × v is +x, the plane written looks to -x, in mm
        let (body, piece, p) = read(&[BY_PLANE], &[34], &[35], &[]).unwrap();
        assert_eq!((body, piece, p[0]), (34, 35, [10.0, 0.0, 0.0]));
        assert_eq!(normal(p), [-1.0, 0.0, 0.0]);
        // a face: against the outward normal of its copy kept alone, not of the face in a body
        let faces = [plane("4", 5.0, up, false, true), plane("4", 7.0, up, true, false)];
        let (_, _, p) = read(&[BY_FACE], &[34], &[35], &faces).unwrap();
        assert_eq!((p[0], normal(p)), ([0.0, 0.0, 5.0], up));
        let faces = [plane("4", 5.0, up, true, true), plane("4", 5.0, [0.0, 0.0, -1.0], false, true)];
        assert_eq!(normal(read(&[BY_FACE], &[34], &[35], &faces).unwrap().2), [0.0, 0.0, -1.0]);

        // the plane and the face of a component that stood elsewhere: a quarter turn about z,
        // then 2 cm along y
        let t = [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let read_moved = |tool: (&str, &[u64]), moved: Option<&[f64]>| {
            let (meta, bulk) = split_streams_moved(&[tool], &[34], &[35], false, [0; 3], moved);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            split_parts(&design, 10, || &sideways).map(|p| match p.by {
                SplitBy::Planes(planes, false) => (p.bodies, p.made, planes[0]),
                other => panic!("{other:?}"),
            })
        };
        let (_, _, p) = read_moved(BY_PLANE, Some(&t)).unwrap();
        assert_eq!((p[0], normal(p)), ([0.0, 30.0, 0.0], [0.0, -1.0, 0.0]));
        let (_, _, p) = read_moved(BY_FACE, Some(&t)).unwrap();
        assert_eq!((p[0], normal(p)), ([0.0, 20.0, 5.0], [0.0, -1.0, 0.0]));
        // none, and one that is no rigid transform
        let mut wide = t;
        wide[0] = 1.0;
        for moved in [None, Some(&wide[..])] {
            assert_eq!(read_moved(BY_PLANE, moved).unwrap_err().0, "transform not read");
            assert_eq!(read_moved(BY_FACE, moved).unwrap_err().0, "transform not read");
        }

        let refused = |tools: &[(&str, &[u64])], cut: &[u64], made: &[u64], faces: &[StoredFace]| parts(tools, cut, made, faces).unwrap_err().0;
        assert_eq!(refused(&[BY_PLANE], &[], &[35], &[]), "body not found");
        assert_eq!(refused(&[BY_PLANE], &[34, 36], &[35], &[]), "several bodies");
        assert_eq!(refused(&[BY_PLANE, BY_PLANE], &[34, 36], &[35, 37], &[]), "several bodies");
        assert_eq!(refused(&[BY_PLANE], &[34], &[], &[]), "no piece");
        assert_eq!(refused(&[BY_PLANE], &[34], &[36], &[]), "record not read");
        assert_eq!(refused(&[], &[34], &[35], &[]), "plane not read");
        assert_eq!(refused(&[(PLANE_SELECTION, &[31])], &[34], &[35], &[]), "sketch curve not read");
        assert_eq!(refused(&[BY_PLANE, (PLANE_SELECTION, &[31])], &[34], &[35], &[]), "several tools");
        assert_eq!(refused(&[(PLANE_SELECTION, &[29])], &[34], &[35], &[]), "plane not read");
        assert_eq!(refused(&[(BODY_SELECTION, &[36])], &[34], &[35], &[]), "tool is a body");
        assert_eq!(refused(&[(FACES_PROFILE, &[])], &[34], &[35], &[]), "face not read");

        // a plane and a face, in the file's order; which piece is which is proved while they
        // are no more than the tools
        let faces = [plane("4", 5.0, up, true, true)];
        let two = |made: &[u64]| parts(&[BY_PLANE, BY_FACE], &[34], made, &faces).unwrap().by;
        let SplitBy::Planes(planes, false) = two(&[35, 37]) else { panic!() };
        assert_eq!(planes.iter().map(|p| normal(*p)).collect::<Vec<_>>(), [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]);
        assert!(matches!(&parts(&[BY_PLANE], &[34], &[35, 37], &[]).unwrap().by, SplitBy::Planes(p, true) if p.len() == 1));
        // two bodies, a piece of each
        let both = parts(&[BY_PLANE], &[34, 36], &[35, 37], &[]).unwrap();
        assert_eq!((both.bodies, both.made), (vec![34, 36], vec![35, 37]));
        assert!(matches!(both.by, SplitBy::Planes(_, false)));

        // no copy kept alone; two that look opposite ways; one that is no plane
        assert_eq!(refused(&[BY_FACE], &[34], &[35], &[plane("4", 5.0, up, true, false), plane("5", 5.0, up, true, true)]), "face not stored");
        assert_eq!(refused(&[BY_FACE], &[34], &[35], &[plane("4", 5.0, up, true, true), plane("4", 5.0, up, false, true)]), "several copies of the face");
        let round = StoredFace { face: TaggedFace { tags: vec![("4".to_string(), vec![301])], surface: None }, ..plane("4", 5.0, up, true, true) };
        assert_eq!(refused(&[BY_FACE], &[34], &[35], &[round]), "face not planar");
    }

    #[test]
    fn a_split_names_its_body_and_every_later_feature_finds_the_piece() {
        let (meta, bulk) = split_streams(&[BY_PLANE], &[34], &[35], false, [0; 3]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let (none, makers) = (BTreeSet::new(), HashMap::new());
        let named = |record: u64, before: &[u64], gone: &BTreeSet<u64>, mirrored: &BTreeSet<u64>, makers: &HashMap<u64, usize>, records: &HashMap<u64, Vec<u64>>| {
            Known { before, gone, makers, records, mirrored, patterned: &BTreeSet::new(), taken: &[], told: &BTreeSet::new() }.named(&design, &[record], &mut []).map_err(|e| e.0)
        };
        let records = HashMap::from([(50, vec![34, 36]), (10, vec![35])]);
        let pieces = BTreeSet::from([35]);
        assert_eq!(named(35, &[50, 10], &none, &pieces, &makers, &records), Ok(vec!["Body 35".to_string()]));
        assert_eq!(named(35, &[50, 10], &none, &none, &makers, &records), Err("body made by Split".to_string()));
        assert_eq!(named(35, &[50, 10], &pieces, &pieces, &makers, &records), Err("body used up".to_string()));
        assert_eq!(named(35, &[50], &none, &pieces, &makers, &records), Err("bodies of another component".to_string()));
        // one of two bodies of an extrude
        assert_eq!(named(34, &[50], &none, &none, &HashMap::from([(50, 0)]), &records), Err("one of an extrude's several bodies".to_string()));

        let plane = [[10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        let h = History { features: vec![Feature::Split { name: "Split1".into(), body: "Body 34".into(), pieces: vec!["Body 35".into()], cut: Cut::Planes(vec![plane]) }], ..History::default() };
        assert_eq!(
            h.written(4, 2)[0],
            json!({
                "type": "split", "id": 4, "name": "Split1", "body": "Body 34", "body_names": ["Body 35"],
                "plane": { "type": "custom", "plane": { "origin": [10.0, 0.0, 0.0], "x_dir": [0.0, 0.0, 1.0], "y_dir": [0.0, 1.0, 0.0] } }, "component": 2,
            })
        );
    }

    #[test]
    fn a_split_by_several_planes_or_by_curves_is_written_with_all_of_them() {
        let plane = [[10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        let split = |cut| Feature::Split { name: "Split1".into(), body: "Body 34".into(), pieces: vec!["Body 35".into(), "Body 37".into()], cut };
        let written = |cut| History { features: vec![split(cut)], ..History::default() }.written(4, 2)[0].clone();
        let planes = written(Cut::Planes(vec![plane, plane]));
        assert_eq!(planes["body_names"], json!(["Body 35", "Body 37"]));
        assert_eq!(planes["plane"], json!({ "type": "origin", "name": "XY" }));
        let custom = json!({ "type": "custom", "plane": { "origin": [10.0, 0.0, 0.0], "x_dir": [0.0, 0.0, 1.0], "y_dir": [0.0, 1.0, 0.0] } });
        assert_eq!(planes["plane_trim"], json!({ "planes": [custom, custom] }));
        let curves = written(Cut::Curves { sketch: 3, curves: vec!["l2".into(), "l1".into(), "a1".into()] });
        assert_eq!((&curves["sketch"], &curves["line"], &curves["curves"]), (&json!(7), &json!("l2"), &json!(["l1", "a1"])));
        let one = written(Cut::Curves { sketch: 3, curves: vec!["c1".into()] });
        assert_eq!((&one["line"], one.get("curves"), one.get("plane_trim")), (&json!("c1"), None, None));
    }

    #[test]
    fn a_split_by_straight_lines_cuts_by_planes() {
        let up = [0.0, 0.0, 1.0];
        let line = |x: f64, y: f64, along: [f64; 3]| [[x, y, 0.0], along, up];
        let kept = |lines: &[[[f64; 3]; 3]]| match split_lines(lines) {
            Some(SplitBy::Planes(planes, assumed)) => Some((planes.iter().map(|p| cross(p[1], p[2])).collect::<Vec<_>>(), assumed)),
            _ => None,
        };
        let (left, right) = ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]);
        let (east, west) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        // alone its left; one behind the other the first one's right; side by side each its left
        assert_eq!(kept(&[line(3.0, 2.0, east)]), Some((vec![left], false)));
        assert_eq!(kept(&[line(3.0, 2.0, east), line(3.0, 2.0, west)]), Some((vec![right], true)));
        assert_eq!(kept(&[line(3.0, 2.0, east), line(3.0, 4.0, west)]), Some((vec![left, right], true)));
        assert_eq!(kept(&[line(3.0, 2.0, east), line(3.0, 2.0, up)]), None);
    }

    #[test]
    fn a_split_by_curves_keeps_the_side_fusion_keeps() {
        let curve = |piece| Curve { object: 0, primary: None, secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 };
        let line = |a: V2, b: V2| curve(Piece::Line(a, b));
        let arc = |c: V2, r: f64, from: f64, sweep: f64| curve(Piece::Arc { c, r, from, sweep });
        let side = |run: &[Curve]| split_side(&run.iter().collect::<Vec<_>>());
        // open: alone the left, of several the right of the first, whichever way the others run
        assert_eq!(side(&[arc([0.0, 0.0], 1.0, 0.0, 1.0)]), Some((0, true)));
        let bent = [line([0.0, 0.0], [1.0, 0.0]), line([1.0, 1.0], [1.0, 0.0]), line([0.0, 0.0], [0.0, 1.0])];
        assert_eq!(side(&bent), Some((0, false)));
        // closed: the inside, so a line that runs clockwise first, else the other name
        assert_eq!(side(&[arc([0.0, 0.0], 1.0, 0.0, TAU)]), Some((0, true)));
        let square = |last: Curve| [line([0.0, 0.0], [1.0, 0.0]), line([1.0, 0.0], [1.0, 1.0]), line([1.0, 1.0], [0.0, 1.0]), last];
        assert_eq!(side(&square(line([0.0, 1.0], [0.0, 0.0]))), Some((0, true)));
        assert_eq!(side(&square(line([0.0, 0.0], [0.0, 1.0]))), Some((3, false)));
        // an arc counts counterclockwise however it is drawn
        let halves = [arc([0.0, 0.0], 1.0, 0.0, TAU / 2.0), arc([0.0, 0.0], 1.0, 0.0, -TAU / 2.0)];
        assert_eq!(side(&halves), Some((0, true)));
        // two apart
        assert_eq!(side(&[line([0.0, 0.0], [1.0, 0.0]), line([0.0, 1.0], [1.0, 1.0])]), None);
        assert_eq!(side(&[arc([0.0, 0.0], 1.0, 0.0, TAU), line([0.0, 0.0], [1.0, 0.0])]), None);
    }

    #[test]
    fn a_split_that_leaves_the_name_outside_exchanges_the_names_before_it() {
        let cut = || Cut::Curves { sketch: 0, curves: vec!["c1".into()] };
        let split = |body: &str, pieces: &[&str]| Feature::Split { name: "Split1".into(), body: body.into(), pieces: pieces.iter().map(|p| p.to_string()).collect(), cut: cut() };
        let remove = |body: &str| Feature::Remove { name: "Remove1".into(), body: body.into() };
        let moved = |body: &str| Feature::Move { name: "Move1".into(), bodies: vec![body.into(), "Body 3".into()], axis: [0.0, 0.0, 1.0], angle: 0.0, translate: [1.0, 0.0, 0.0] };
        let mut features = vec![moved("Body 1"), split("Body 1", &["Body 2", "Body 4"]), split("Body 1", &["Body 5"]), remove("Body 1")];
        assert!(names_exchanged(&mut features, 1) && names_exchanged(&mut features, 2));
        assert_eq!(features, [moved("Body 2"), split("Body 2", &["Body 4", "Body 5"]), split("Body 5", &["Body 1"]), remove("Body 1")]);
        // a Combine that cut the body in two gave a piece a name made from the body's
        let mut features = vec![moved("Body 1 (1)"), split("Body 1", &["Body 2"])];
        assert!(!names_exchanged(&mut features, 1));
        assert_eq!(features[1], split("Body 1", &["Body 2"]));
    }

    #[test]
    fn bodies_a_join_took_into_one_of_their_own_are_no_longer_apart() {
        let extrude = |name: &str, operation| Feature::Extrude { name: name.into(), sketch: 0, points: vec![[1.0, 2.0]], distance: "5 mm".into(), positive: true, operation, symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: Sides::default() };
        // an extrude made the bodies 32 and 33, or 32, 33 and 34; a join took 33 into 32
        let made = [32, 33, 34];
        let taken = [Taken { into: 32, used: vec![33], at: 1 }];
        assert_eq!(apart(&made[..2], &taken), [32]);
        // a join of some of them would name bodies that are not told apart
        assert_eq!(apart(&made, &taken), made);
        // a join into a body of another feature, or of a body of another feature, tells nothing
        assert_eq!(apart(&made[..2], &[Taken { into: 40, used: vec![33], at: 1 }]), made[..2]);
        assert_eq!(apart(&made[..2], &[Taken { into: 32, used: vec![33, 40], at: 1 }]), made[..2]);
        // a join took 32 and 33 into 34
        let taken = [Taken { into: 40, used: vec![41], at: 1 }, Taken { into: 34, used: vec![32, 33], at: 2 }];
        assert_eq!(apart(&made, &taken), [34]);
        // the body that is left is no longer one of several; one that was taken in, and one
        // of several with no such join, are
        assert!(!one_of_several(&made, &taken, 34, &[34]));
        assert!(one_of_several(&made, &taken, 32, &[32]));
        assert!(one_of_several(&made, &taken, 32, &[32, 34]));
        assert!(one_of_several(&made, &[], 34, &[34]));
        assert!(!one_of_several(&made, &[], 34, &[32, 33, 34]));
        assert!(!one_of_several(&made[..1], &[], 32, &[]));
        let mut h = History { features: vec![extrude("Extrude1", "new_body"), extrude("Extrude2", "join"), extrude("Extrude3", "join"), extrude("Extrude4", "join")], ..History::default() };
        name_made(&mut h.features, 0, &made, &taken);
        let written = h.written(4, 2);
        assert_eq!(written[0]["body_names"], json!(["Body 32", "Body 33", "Body 34"]));
        assert_eq!(written[0].get("participants"), None);
        // the body a join went into is the first it names: the one SolidCraft leaves its name
        assert_eq!(written[2]["participants"], json!(["Body 34", "Body 32", "Body 33"]));
        assert_eq!(written[2].get("body_names"), None);
        // a join of other bodies names none
        assert_eq!(written[1].get("participants"), None);
        assert_eq!(written[3].get("participants"), None);
    }

    /// Issue 18 (`tests/fixtures/fusion/Plant Platform.f3d`): Extrude1 makes two bodies,
    /// Extrude2 joins one into the other with a piece between them, and a circular pattern
    /// and a Combine name the one that is left.
    #[test]
    fn a_pattern_of_the_body_a_join_made_of_an_extrudes_two_is_read() {
        let path = format!("{}/../../tests/fixtures/fusion/Plant Platform.f3d", env!("CARGO_MANIFEST_DIR"));
        let data = std::fs::read(path).unwrap();
        let histories = of_design(&data).unwrap();
        let [(_, Ok(history))] = &histories[..] else { panic!("one component with a history: {histories:?}") };
        let written = history.written(10, 2);
        let said = |key: &str| written.iter().map(|f| f[key].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>();
        assert_eq!(said("name"), ["Sketch1", "Extrude1", "Extrude2", "Sketch2", "Extrude4", "Chamfer1", "C-Pattern1", "Combine1"]);
        assert_eq!(said("operation"), ["", "new_body", "join", "", "cut", "", "", "join"]);
        // the profile's first point is right of x = 0, where 1189 is
        assert_eq!(written[1]["body_names"], json!(["Body 1189", "Body 978"]));
        // the join names the body it went into first: it keeps that name
        assert_eq!(written[2]["participants"], json!(["Body 978", "Body 1189"]));
        assert_eq!(written[4].get("participants"), None);
        assert_eq!(written[5]["edges"].as_array().map(Vec::len), Some(20));
        assert_eq!(written[6]["bodies"], json!(["Body 978"]));
        assert_eq!(written[6]["body_names"].as_array().map(Vec::len), Some(10));
        assert_eq!(written[7]["target"], json!("Body 1429"));
        let tools = written[7]["tools"].as_array().unwrap();
        assert!(tools.len() == 10 && tools.contains(&json!("Body 978")) && !tools.contains(&json!("Body 1189")), "{tools:?}");
    }

    /// A Mirror 10 with its definition 11 and its result map 15: the plane's holder 12
    /// names the selection 22 with the frame 26 of the origin plane 28 (YZ) or of the
    /// work plane 29; the objects' holder 14 names the selection 24 of the body record 34
    /// (body 44, made by the extrude 50); the copy is the record 35.
    fn mirror_streams(join: bool, kind: u32, origin: bool, old: bool) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, version)));
            out
        };
        let mut mirror = vec![0, 1, 0, 0, 0, 0];
        mirror.extend(plain(11, version));
        mirror.extend(plain(15, version));
        if kind == 2 && !old {
            mirror.extend([0; 4]); // the newest layout
        }
        mirror.extend(if join { list(&[]) } else { list(&[35]) });
        mirror.extend([0; 8]);
        mirror.extend(s16("00000000-0000-0000-0000-000000000000"));
        let mut definition = vec![0, 0];
        if !old {
            definition.extend([join as u8, 0]);
        }
        definition.extend(plain(12, version));
        definition.extend(list(&[]));
        for v in [0u32, 2, kind, u32::MAX] {
            definition.extend(v.to_le_bytes());
        }
        definition.extend([1, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0]);
        definition.extend(plain(10, version));
        definition.extend(plain(14, version));
        definition.extend([0; 4]);
        let holder = |selection: u64| [vec![0, 0], list(&[selection])].concat();
        let mut frame = vec![0, 0, 0];
        for v in [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            frame.extend(f64::to_le_bytes(v));
        }
        frame.push(1);
        let record = |body: u64, maker: u64| {
            let mut out = vec![0, 0];
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            out.extend([0, 1]);
            out.extend(plain(body, version));
            out.extend(plain(maker, version));
            out
        };
        let plane: u64 = if origin { 28 } else { 29 };
        streams(
            version,
            &[
                ("D1728651-0000-0000-0000-000000000000", 10, "", mirror),
                ("C444E6AD-0000-0000-0000-000000000000", 11, "", definition),
                ("8DB90DAE-0000-0000-0000-000000000000", 15, "", vec![0, 0]),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", holder(22)),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", holder(24)),
                ("5A1BF548-0000-0000-0000-000000000000", 22, "", [vec![0, 0], plain(27, version), plain(26, version)].concat()),
                ("CC54ECAD-0000-0000-0000-000000000000", 26, "", frame),
                ("90055C05-0000-0000-0000-000000000000", 27, "", [vec![0, 0], plane.to_le_bytes().to_vec()].concat()),
                ("8D424E29-0000-0000-0000-000000000000", 28, "", vec![0, 0]),
                ("D869265F-0000-0000-0000-000000000000", 29, "", vec![0, 0]),
                ("9716F783-0000-0000-0000-000000000000", 24, "", [vec![0, 0], plain(34, version)].concat()),
                ("D26351F0-0000-0000-0000-000000000000", 34, "", record(44, 50)),
                ("D26351F0-0000-0000-0000-000000000000", 35, "", record(45, 10)),
                ("D3937028-0000-0000-0000-000000000000", 44, "", vec![0, 0]),
                ("D3937028-0000-0000-0000-000000000000", 45, "", vec![0, 0]),
                ("DD405BC2-0000-0000-0000-000000000000", 50, "", vec![0, 0]),
            ],
            &[],
        )
    }

    #[test]
    fn a_mirror_gives_its_bodies_its_plane_and_whether_the_copies_join() {
        let read = |join, kind, origin, old| {
            let (meta, bulk) = mirror_streams(join, kind, origin, old);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            let m = mirror_record(&design, 10)?;
            Some((held_bodies(&design, m.objects), mirror_plane(&design, m.plane), m))
        };
        let record = |join, made: &[u64], kind| MirrorRecord { join, made: made.to_vec(), objects: 14, plane: 12, kind };
        // new bodies about the origin plane YZ, lengths in mm
        let yz = [[0.0; 3], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(read(false, 2, true, false), Some((Some(vec![34]), Some((yz, Some("YZ"))), record(false, &[35], 2))));
        // joined: no body made; a construction plane is no origin plane
        assert_eq!(read(true, 2, false, false), Some((Some(vec![34]), Some((yz, None)), record(true, &[], 2))));
        // the oldest layout has no byte for join; a mirror of features says so
        assert_eq!(read(false, 1, true, true).map(|r| r.2), Some(record(false, &[35], 1)));
        // a kind that is not known: not read
        assert_eq!(read(false, 3, true, false), None);
    }

    #[test]
    fn a_mirror_of_bodies_is_written_with_its_copies_named_or_joined() {
        let plane = [[10.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mirror = |made: Vec<String>, origin| Feature::Mirror { name: "Mirror1".into(), features: Vec::new(), bodies: vec!["Body 34".into()], made, plane, origin };
        let h = History { features: vec![mirror(vec!["Body 35".into()], None), mirror(vec![], Some("YZ"))], ..History::default() };
        let written = h.written(4, 2);
        assert_eq!(
            written[0],
            json!({ "type": "mirror", "id": 4, "name": "Mirror1", "features": [], "bodies": ["Body 34"], "body_names": ["Body 35"], "plane": { "type": "custom", "plane": { "origin": [10.0, 0.0, 0.0], "x_dir": [0.0, 1.0, 0.0], "y_dir": [0.0, 0.0, 1.0] } }, "component": 2 })
        );
        assert_eq!(
            written[1],
            json!({ "type": "mirror", "id": 5, "name": "Mirror1", "features": [], "bodies": ["Body 34"], "combine": true, "plane": { "type": "origin", "name": "YZ" }, "component": 2 })
        );
    }

    #[test]
    fn a_mirror_of_features_is_written_with_their_ids() {
        let plane = [[0.0, 0.0, 5.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mirror = |origin| Feature::Mirror { name: "Mirror1".into(), features: vec![1, 3], bodies: vec![], made: vec![], plane, origin };
        let h = History { features: vec![mirror(Some("XZ")), mirror(None)], ..History::default() };
        let written = h.written(10, 2);
        // neither joined nor named: the steps are replayed as they are
        assert_eq!(
            written[0],
            json!({ "type": "mirror", "id": 10, "name": "Mirror1", "features": [11, 13], "bodies": [], "plane": { "type": "origin", "name": "XZ" }, "component": 2 })
        );
        assert_eq!(written[1]["plane"], json!({ "type": "custom", "plane": { "origin": [0.0, 0.0, 5.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0] } }));
        assert_eq!(written[1]["features"], json!([11, 13]));
    }

    /// A pattern 10 with its definition 11 (of the class version `version`, with `gap`
    /// zero bytes behind its body records) and its result map 15: the counts' items 61
    /// and 62, the distances' 63 and 64, the directions 71 (a piece of a line along -x)
    /// and 72 (a line along y, or none); the holder 14 names the selection 24 of the body
    /// record 34; the copies are the records 35 and 36.
    fn pattern_streams(version: u32, gap: usize, second: bool, kind: u32, suppressed: &[u32]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let stream = 8;
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, stream)));
            out
        };
        let mut pattern = vec![0, 1, 0, 0, 0, 0];
        pattern.extend(plain(11, stream));
        pattern.extend(plain(15, stream));
        pattern.extend(list(&[35, 36]));
        pattern.extend([0; 8]);
        pattern.extend(s16("00000000-0000-0000-0000-000000000000"));
        let mut definition = vec![1, 2, 0, 0, 0];
        definition.extend(plain(61, stream));
        definition.extend([0; 4]);
        definition.extend(plain(62, stream));
        definition.extend([0; 5]);
        if version >= 3 {
            definition.extend([0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]);
        }
        for v in if second { [0.0, 2.0, 0.0] } else { [0.0; 3] } {
            definition.extend(f64::to_le_bytes(v));
        }
        definition.extend(plain(63, stream));
        definition.extend(plain(64, stream));
        definition.extend([1, 0]); // on both sides along the first direction
        definition.extend(plain(62, stream));
        definition.extend(plain(71, stream));
        definition.extend(if second { plain(72, stream) } else { vec![0] });
        definition.extend(list(&[]));
        definition.extend(vec![0; gap]);
        for v in [2u32, kind] {
            definition.extend(v.to_le_bytes());
        }
        if version >= 3 {
            definition.extend([0xff; 4]);
        }
        definition.push(1); // the distances are extents
        definition.extend(1u32.to_le_bytes());
        definition.extend([3u32.to_le_bytes().to_vec(), vec![0; 4], 900u64.to_le_bytes().to_vec()].concat());
        definition.extend(list(&[81]));
        definition.extend(plain(61, stream));
        definition.extend(plain(10, stream));
        definition.extend(plain(14, stream));
        definition.extend((suppressed.len() as u32).to_le_bytes());
        suppressed.iter().for_each(|k| definition.extend(k.to_le_bytes()));
        let direction = |kind: u32, v: [f64; 3]| {
            let mut out = vec![0; 2];
            out.extend(kind.to_le_bytes());
            for x in [1.0, 2.0, 3.0].into_iter().chain(v) {
                out.extend(f64::to_le_bytes(x));
            }
            out.extend([0; 16]);
            out.extend(8u32.to_le_bytes());
            out
        };
        let record = |body: u64, maker: u64| {
            let mut out = vec![0, 0];
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            out.extend([0, 1]);
            out.extend(plain(body, stream));
            out.extend(plain(maker, stream));
            out
        };
        let (meta, bulk) = streams(
            stream,
            &[
                ("AE12AD3F-0000-0000-0000-000000000000", 10, "", pattern),
                ("EA0E146E-0000-0000-0000-000000000000", 11, "", definition),
                ("8DB90DAE-0000-0000-0000-000000000000", 15, "", vec![0, 0]),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", [vec![0, 0], list(&[24])].concat()),
                ("9716F783-0000-0000-0000-000000000000", 24, "", [vec![0, 0], plain(34, stream)].concat()),
                ("A085449A-0000-0000-0000-000000000000", 61, "", vec![0, 0]),
                ("A085449A-0000-0000-0000-000000000000", 62, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 63, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 64, "", vec![0, 0]),
                ("F2A7590D-0000-0000-0000-000000000000", 71, "", direction(8, [-4.0, 0.0, 0.0])),
                ("F2A7590D-0000-0000-0000-000000000000", 72, "", direction(16, [0.0, 1.0, 0.0])),
                ("AD719C1A-0000-0000-0000-000000000000", 81, "", vec![0, 0]),
                ("D26351F0-0000-0000-0000-000000000000", 34, "", record(44, 50)),
                ("D26351F0-0000-0000-0000-000000000000", 35, "", record(45, 10)),
                ("D26351F0-0000-0000-0000-000000000000", 36, "", record(46, 10)),
                ("D3937028-0000-0000-0000-000000000000", 44, "", vec![0, 0]),
                ("D3937028-0000-0000-0000-000000000000", 45, "", vec![0, 0]),
                ("D3937028-0000-0000-0000-000000000000", 46, "", vec![0, 0]),
                ("DD405BC2-0000-0000-0000-000000000000", 50, "", vec![0, 0]),
            ],
            &[],
        );
        (meta, bulk)
    }

    #[test]
    fn a_pattern_gives_its_counts_distances_directions_and_what_it_copies() {
        let read = |version: u32, gap, second, kind, suppressed: &[u32]| {
            let (meta, bulk) = pattern_streams(version, gap, second, kind, suppressed);
            let mut meta = structure::meta(&meta).unwrap();
            meta.classes.iter_mut().filter(|c| c.guid.starts_with(PATTERN_DEFINITION)).for_each(|c| c.version = version);
            let design = Design::new(&meta, &bulk).unwrap();
            let p = pattern_record(&design, 10)?;
            let directions = (pattern_direction(&design, p.directions.0), p.directions.1.map(|d| pattern_direction(&design, d)));
            Some((p.objects.and_then(|o| held_bodies(&design, o)), directions, p))
        };
        let record = |second: bool, kind, suppressed: &[u32]| PatternRecord {
            made: vec![35, 36],
            counts: [61, 62],
            distances: [63, 64],
            vector: if second { [0.0, 2.0, 0.0] } else { [0.0; 3] },
            symmetric: [true, false],
            directions: (71, second.then_some(72)),
            kind,
            option: 2,
            extent: true,
            objects: Some(14),
            suppressed: suppressed.to_vec(),
        };
        let x = Some([-1.0, 0.0, 0.0]);
        // the oldest layout, one direction named: the direction of length 1
        assert_eq!(read(2, 0, false, 2, &[]), Some((Some(vec![34]), (x, None), record(false, 2, &[]))));
        // the later layouts, with four zero bytes behind the body records or eight
        let two = (x, Some(Some([0.0, 1.0, 0.0])));
        assert_eq!(read(3, 4, true, 2, &[]), Some((Some(vec![34]), two, record(true, 2, &[]))));
        assert_eq!(read(3, 8, true, 1, &[2, 5]), Some((Some(vec![34]), two, record(true, 1, &[2, 5]))));
        // a layout that does not end where the object ends, a kind that is not known
        assert_eq!(read(3, 6, true, 2, &[]), None);
        assert_eq!(read(2, 0, true, 3, &[]), None);
    }

    #[test]
    fn a_pattern_of_bodies_is_written_with_its_copies_named() {
        let along = |direction, count: &str, distance: &str, extent, symmetric| Along { direction, count: count.into(), distance: distance.into(), extent, symmetric };
        let pattern = |second| Feature::Pattern {
            name: "R-Pattern1".into(),
            features: Vec::new(),
            bodies: vec!["Body 34".into()],
            made: vec!["Body 35".into(), "Body 36".into()],
            first: along([1.0, 0.0, 0.0], "n", "pitch", false, true),
            second,
            skip: Vec::new(),
        };
        let h = History { features: vec![pattern(None), pattern(Some(along([0.0, 0.0, -1.0], "2", "25 mm", true, false)))], ..History::default() };
        let written = h.written(4, 2);
        assert_eq!(
            written[0],
            json!({
                "type": "pattern", "id": 4, "name": "R-Pattern1", "features": [], "bodies": ["Body 34"], "body_names": ["Body 35", "Body 36"],
                "pattern": { "type": "rectangular", "dir1": [1.0, 0.0, 0.0], "count1": "n", "spacing1": "pitch", "alignment": "center" }, "component": 2
            })
        );
        assert_eq!(
            written[1]["pattern"],
            json!({
                "type": "rectangular", "dir1": [1.0, 0.0, 0.0], "count1": "n", "spacing1": "pitch", "alignment": "center",
                "dir2": [0.0, 0.0, -1.0], "count2": "2", "distance2": "count_extent", "extent2": "25 mm",
                "spacing2": "(25 mm) / ((2) - 1)"
            })
        );
    }

    #[test]
    fn a_pattern_of_features_names_those_it_repeats_without_their_sketches() {
        use crate::structure::tests::streams;
        let id = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let (cut, bent, mirror) = (id(EXTRUDE), id(THREAD), id(MIRROR));
        let (meta, bulk) = streams(8, &[(&cut, 50, "", vec![0, 0]), (&cut, 51, "", vec![0, 0]), (&bent, 52, "", vec![0, 0]), (&mirror, 53, "", vec![0, 0])], &[]);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let sketch = || Feature::Sketch { name: "Sketch1".into(), plane: None, sketch: json!({}) };
        let along = Along { direction: [0.0, 1.0, 0.0], count: "3".into(), distance: "5 mm".into(), extent: false, symmetric: false };
        let gone = || Feature::Remove { name: "Remove1".into(), body: "Body 1".into() };
        // 50 is written as two features with a sketch between them, 51 as one; the pattern
        // is the fifth
        let mut features = vec![gone(), sketch(), gone(), gone()];
        let (list, starts) = ([50, 51, 52, 60], [(50, 0), (51, 3), (52, 4), (60, 4)]);
        let find = |past, held: &[u64], features: &[Feature]| Repeated { list: &list, place: 3, starts: &starts, past }.places(&design, held, features).map_err(|e| e.0);
        assert_eq!(find(false, &[51, 50], &features), Ok(vec![0, 2, 3]));
        assert_eq!(find(false, &[52], &features), Err("Thread"));
        // a Mirror of features is repeated as any feature, one of whole bodies is not
        let mirrored = |of: Vec<usize>, bodies: Vec<String>| Feature::Mirror { name: "Mirror1".into(), features: of, bodies, made: Vec::new(), plane: [[0.0; 3]; 3], origin: Some("YZ") };
        let nested = |mirror| Repeated { list: &[50, 53, 60], place: 2, starts: &[(50, 0), (53, 1), (60, 2)], past: false }.places(&design, &[53, 50], &[gone(), mirror]).map_err(|e| e.0);
        assert_eq!(nested(mirrored(vec![0], Vec::new())), Ok(vec![0, 1]));
        assert_eq!(nested(mirrored(Vec::new(), vec!["Body 1".into()])), Err("copies of whole bodies"));
        // one not before it, and one stepped over
        let early = |past| Repeated { list: &list, place: 3, starts: &starts[1..], past }.places(&design, &[50], &features).map_err(|e| e.0);
        assert_eq!([early(false), early(true)], [Err("of another component"), Ok(vec![])]);

        features.push(Feature::Pattern { name: "R-Pattern1".into(), features: vec![0, 2, 3], bodies: Vec::new(), made: Vec::new(), first: along, second: None, skip: vec![[1, 0]] });
        let h = History { features, ..History::default() };
        assert_eq!(
            h.written(4, 2)[4],
            json!({
                "type": "pattern", "id": 8, "name": "R-Pattern1", "features": [4, 6, 7], "bodies": [],
                "pattern": { "type": "rectangular", "dir1": [0.0, 1.0, 0.0], "count1": "3", "spacing1": "5 mm", "skip": [[[0, 1, 0]]] }, "component": 2
            })
        );
        // the keys run along the diagonals: 1 the original, 3 and 2 one step on, 6, 5, 4 two
        assert_eq!([1, 3, 2, 6, 5, 4, 7, 0].map(instance), [Some([0, 0]), Some([1, 0]), Some([0, 1]), Some([2, 0]), Some([1, 1]), Some([0, 2]), Some([0, 3]), None]);
    }

    #[test]
    fn a_pattern_of_faces_repeats_the_features_that_made_them() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let id = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let (holder, face, by_name, tags, name) = (id(PROFILE), id(FACES_PROFILE), id(PLANE_SELECTION), id(RECIPE), id(PLANE_NAME));
        let (cut, bent, table) = (id(EXTRUDE), id(FILLET), id(OPERATIONS));
        let refs = |ids: &[u64]| ids.iter().fold(vec![0, 0], |out, i| [out, plain(*i, v)].concat());
        let list = |ids: &[u64]| [vec![0, 0], (ids.len() as u32).to_le_bytes().to_vec(), refs(ids)[2..].to_vec()].concat();
        let pairs = |of: &[(u64, u64)]| {
            let mut d = vec![0, 0];
            d.extend((of.len() as u32).to_le_bytes());
            of.iter().for_each(|(n, f)| d.extend([n.to_le_bytes(), f.to_le_bytes()].concat()));
            d.extend([0; 15]);
            d
        };
        let (meta, bulk) = streams(
            v,
            &[
                (&holder, 10, "", list(&[20, 21, 22])),
                (&holder, 11, "", list(&[20, 23])),
                (&holder, 12, "", list(&[24])),
                (&holder, 13, "", list(&[25])),
                (&face, 20, "", refs(&[30])),
                (&face, 21, "", refs(&[31])),
                (&face, 22, "", refs(&[32])),
                (&by_name, 23, "", refs(&[40])),
                (&face, 24, "", refs(&[33])),
                (&face, 25, "", refs(&[])),
                (&tags, 30, "", recipe(&[&[("5", &[301])]], "bounded_face_recipe_data")),
                // made by one cut and carried on by the next, named as a whole face
                (&tags, 31, "", recipe(&[&[("18", &[301]), ("9", &[302])]], "face_recipe_data")),
                (&tags, 32, "", recipe(&[&[("2", &[302, -303])]], "bounded_face_recipe_data")),
                // only trimmed by the fillet, made by nothing the table has
                (&tags, 33, "", recipe(&[&[("1", &[299, -303])]], "bounded_face_recipe_data")),
                (&name, 40, "", [vec![0, 0], 52u64.to_le_bytes().to_vec()].concat()),
                (&cut, 50, "", vec![0, 0]),
                (&cut, 51, "", vec![0, 0]),
                (&bent, 52, "", vec![0, 0]),
                (&table, 60, "", pairs(&[(301, 50), (302, 51), (303, 52)])),
            ],
            &[],
        );
        let mut meta = structure::meta(&meta).unwrap();
        meta.classes.iter_mut().filter(|c| c.guid.starts_with(OPERATIONS)).for_each(|c| c.version = 0);
        meta.classes.iter_mut().filter(|c| c.guid.starts_with(EXTRUDE) || c.guid.starts_with(FILLET)).for_each(|c| c.base = format!("{FEATURE}-0000-0000-0000-000000000000"));
        let design = Design::new(&meta, &bulk).unwrap();
        let list = [50, 51, 52];
        assert_eq!(face_makers(&design, &list, 10), Ok(vec![50, 51]));
        assert_eq!(face_makers(&design, &list, 11), Ok(vec![50, 52]));
        assert_eq!(face_makers(&design, &list, 12), Err("a face no feature before it made"));
        assert_eq!(face_makers(&design, &list, 13), Err("a face whose recipe is not read"));
        // only what stands before the pattern
        assert_eq!(face_makers(&design, &[51], 11), Err("a face no feature before it made"));
        assert_eq!(operations(&design, 51), Some(BTreeSet::from([302])));
    }

    #[test]
    fn a_patterns_direction_is_turned_from_the_component_of_its_axis() {
        use crate::structure::tests::{plain, streams};
        let v = 8;
        let id = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let (line, moved) = (id("F2A7590D"), id(HOLDER_TRANSFORM));
        let axis = |refs: &[u64]| {
            let mut d = vec![0; 2];
            d.extend(16u32.to_le_bytes());
            [1.0, 2.0, 3.0, 2.0, 0.0, 0.0].into_iter().for_each(|x| d.extend(f64::to_le_bytes(x)));
            refs.iter().for_each(|r| d.extend(plain(*r, v)));
            d
        };
        // a quarter turn about z and 5 cm along y
        let turn = [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 5.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let matrix = |d: usize| turn.iter().take(d).fold(vec![0; 22], |mut out, x: &f64| [std::mem::take(&mut out), x.to_le_bytes().to_vec()].concat());
        let (meta, bulk) = streams(
            v,
            &[
                (&line, 70, "", axis(&[80])),
                (&line, 71, "", axis(&[81])),
                (&line, 72, "", axis(&[])),
                (&line, 73, "", axis(&[80, 81])),
                (&moved, 80, "", matrix(16)),
                (&moved, 81, "", vec![0; 5]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!(pattern_direction(&design, 70), Some([0.0, 1.0, 0.0]));
        assert_eq!(circular_axis(&design, 70), Some(([-2.0, 6.0, 3.0], [0.0, 1.0, 0.0])));
        // the same component's, and an object that names no transform
        assert_eq!([71, 72].map(|o| circular_axis(&design, o)), [Some(([1.0, 2.0, 3.0], [1.0, 0.0, 0.0])); 2]);
        // a transform that is not read is no direction
        assert_eq!(pattern_direction(&design, 73), None);
    }

    /// A circular pattern 10 with its definition 11 (laid out with `gap` zero bytes behind
    /// its body records): its count's item 61, its angle's 63, the axis 71 (a piece of a
    /// line along -x); the holder 14 names the selection 24 of the body record 34, or with
    /// the kind 1 the selection 25 of the extrude 50.
    fn circular_streams(gap: usize, kind: u32, suppressed: &[u32]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let stream = 8;
        let list = |ids: &[u64]| {
            let mut out = (ids.len() as u32).to_le_bytes().to_vec();
            ids.iter().for_each(|id| out.extend(plain(*id, stream)));
            out
        };
        let mut pattern = vec![0, 0];
        pattern.extend(plain(11, stream));
        pattern.extend(plain(15, stream));
        pattern.extend(list(&[35, 36]));
        pattern.extend([0; 8]);
        pattern.extend(s16("00000000-0000-0000-0000-000000000000"));
        let mut definition = vec![0; 3];
        definition.extend(plain(63, stream));
        definition.extend(plain(71, stream));
        definition.extend(list(&[34]));
        definition.extend(vec![0; gap]);
        definition.extend(2u32.to_le_bytes());
        definition.extend(kind.to_le_bytes());
        if gap > 0 {
            definition.extend([0xff; 4]);
        }
        definition.push(1);
        definition.extend(3u32.to_le_bytes());
        for key in 2u32..5 {
            definition.extend([key.to_le_bytes().to_vec(), vec![0; 4], 900u64.to_le_bytes().to_vec()].concat());
        }
        definition.extend(list(&[81, 81]));
        definition.extend(plain(61, stream));
        definition.extend(plain(10, stream));
        definition.extend(plain(14, stream));
        definition.extend((suppressed.len() as u32).to_le_bytes());
        suppressed.iter().for_each(|k| definition.extend(k.to_le_bytes()));
        let mut axis = vec![0, 0, 8, 0, 0, 0];
        [1.0, 2.0, 3.0, -4.0, 0.0, 0.0].iter().for_each(|x| axis.extend(f64::to_le_bytes(*x)));
        let record = [vec![0, 0], s16("16807969-3cff-4d1e-9174-7c3197499133"), vec![0, 1], plain(44, stream), plain(50, stream)].concat();
        let selection = if kind == 1 { 25 } else { 24 };
        streams(
            stream,
            &[
                ("11F1A5CE-0000-0000-0000-000000000000", 10, "", pattern),
                ("7493A99D-0000-0000-0000-000000000000", 11, "", definition),
                ("8DB90DAE-0000-0000-0000-000000000000", 15, "", vec![0, 0]),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", [vec![0, 0], list(&[selection])].concat()),
                ("9716F783-0000-0000-0000-000000000000", 24, "", [vec![0, 0], plain(34, stream)].concat()),
                ("5A1BF548-0000-0000-0000-000000000000", 25, "", [vec![0, 0], plain(26, stream)].concat()),
                ("90055C05-0000-0000-0000-000000000000", 26, "", [vec![0, 0], 50u64.to_le_bytes().to_vec()].concat()),
                ("A085449A-0000-0000-0000-000000000000", 61, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 63, "", vec![0, 0]),
                ("F2A7590D-0000-0000-0000-000000000000", 71, "", axis),
                ("AD719C1A-0000-0000-0000-000000000000", 81, "", vec![0, 0]),
                ("D26351F0-0000-0000-0000-000000000000", 34, "", record.clone()),
                ("D26351F0-0000-0000-0000-000000000000", 35, "", record.clone()),
                ("D26351F0-0000-0000-0000-000000000000", 36, "", record),
                ("D3937028-0000-0000-0000-000000000000", 44, "", vec![0, 0]),
                ("DD405BC2-0000-0000-0000-000000000000", 50, "", vec![0, 0]),
            ],
            &[],
        )
    }

    #[test]
    fn a_circular_pattern_gives_its_count_angle_axis_and_what_it_copies() {
        let read = |gap, kind, suppressed: &[u32]| {
            let (meta, bulk) = circular_streams(gap, kind, suppressed);
            let mut meta = structure::meta(&meta).unwrap();
            meta.classes.iter_mut().filter(|c| c.guid.starts_with(CIRCULAR_DEFINITION)).for_each(|c| c.version = 0);
            meta.classes.iter_mut().filter(|c| c.guid.starts_with(EXTRUDE)).for_each(|c| c.base = format!("{FEATURE}-0000-0000-0000-000000000000"));
            let design = Design::new(&meta, &bulk).unwrap();
            let p = circular_record(&design, 10)?;
            assert_eq!(circular_axis(&design, p.axis), Some(([1.0, 2.0, 3.0], [-1.0, 0.0, 0.0])));
            let objects = p.objects?;
            Some((held_bodies(&design, objects), held_features(&design, objects), p))
        };
        let record = |kind, suppressed: &[u32]| CircularRecord {
            made: vec![35, 36],
            count: 61,
            angle: 63,
            axis: 71,
            kind,
            option: 2,
            keys: vec![2, 3, 4],
            objects: Some(14),
            suppressed: suppressed.to_vec(),
        };
        // the oldest layout, and the later ones with four zero bytes or eight
        assert_eq!(read(0, 2, &[]), Some((Some(vec![34]), None, record(2, &[]))));
        assert_eq!(read(4, 2, &[3]), Some((Some(vec![34]), None, record(2, &[3]))));
        assert_eq!(read(8, 1, &[]), Some((None, Some(vec![50]), record(1, &[]))));
        // a layout that does not end where the object ends, a kind that is not known
        assert_eq!(read(6, 2, &[]), None);
        assert_eq!(read(0, 3, &[]), None);
        // the keys of a larger count stay behind; too few or others are not read
        assert_eq!(left_out(&[2, 3, 4], &[3], 4), Some(vec![3]));
        assert_eq!(left_out(&[2, 3, 4, 5], &[3, 5], 4), Some(vec![3]));
        assert_eq!(left_out(&[2, 3], &[], 4), None);
        assert_eq!(left_out(&[3, 4, 5], &[], 4), None);
    }

    #[test]
    fn a_circular_pattern_is_written_with_its_features_or_its_bodies() {
        let pattern = |features: &[usize], bodies: &[&str], made: &[&str], skip: &[u32]| Feature::Circular {
            name: "C-Pattern1".into(),
            features: features.to_vec(),
            bodies: bodies.iter().map(|b| b.to_string()).collect(),
            made: made.iter().map(|b| b.to_string()).collect(),
            origin: [10.0, 0.0, 0.0],
            direction: [0.0, 0.0, 1.0],
            count: "n".into(),
            angle: "360 deg".into(),
            skip: skip.to_vec(),
        };
        let base = |body| Feature::Base { name: "BaseFeature1".into(), body, kept: None, step: String::new(), named: None };
        let mut h = History { features: vec![base(7), base(8), pattern(&[1], &[], &[], &[]), pattern(&[], &["Body 34"], &["Body 35", "", "Body 36"], &[3])], ..History::default() };
        let written = h.written(4, 2);
        assert_eq!(
            written[2],
            json!({
                "type": "pattern", "id": 6, "name": "C-Pattern1", "features": [5], "bodies": [],
                "pattern": { "type": "circular", "origin": [10.0, 0.0, 0.0], "axis": [0.0, 0.0, 1.0], "count": "n", "angle": "360 deg" }, "component": 2
            })
        );
        assert_eq!(written[3]["bodies"], json!(["Body 34"]));
        assert_eq!(written[3]["body_names"], json!(["Body 35", "", "Body 36"]));
        // the third instance is the second placement behind the original
        assert_eq!(written[3]["pattern"]["skip"], json!([[[0, 2, 0]]]));
        // a feature left out in front moves the places behind it
        h.set_base(7, None);
        assert_eq!(h.written(4, 2)[1]["features"], json!([4]));
    }

    #[test]
    fn a_motion_is_an_axis_an_angle_and_a_translation() {
        let close = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        // a translation, cm to mm
        let (_, angle, t) = motion(&[1.0, 0.0, 0.0, 3.7, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -2.1, 0.0, 0.0, 0.0, 1.0]).unwrap();
        assert!(angle == 0.0 && close(t, [37.0, 0.0, -21.0]));
        // a quarter turn about Z: x goes to y
        let (axis, angle, _) = motion(&[0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]).unwrap();
        assert!(close(axis, [0.0, 0.0, 1.0]) && (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        // a half turn about X
        let (axis, angle, _) = motion(&[1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0]).unwrap();
        assert!(close(axis, [1.0, 0.0, 0.0]) && (angle - std::f64::consts::PI).abs() < 1e-12);
        // a mirror and a scale are no motion
        assert_eq!(motion(&[-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]), None);
        assert_eq!(motion(&[2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0]), None);
    }

    #[test]
    fn a_move_is_written_about_the_origin() {
        let h = History {
            features: vec![Feature::Move { name: "Move1".into(), bodies: vec!["Body 34".into()], axis: [0.0, 0.0, 1.0], angle: 0.5, translate: [37.0, 0.0, -21.0] }],
            ..History::default()
        };
        assert_eq!(
            h.written(4, 2)[0],
            json!({ "type": "move", "id": 4, "name": "Move1", "bodies": ["Body 34"], "origin": ["0 mm", "0 mm", "0 mm"], "rotate_axis": [0.0, 0.0, 1.0], "angle": "0.5 rad", "translate": ["37 mm", "0 mm", "-21 mm"], "component": 2 })
        );
    }

    /// A recipe's bytes behind its header: entries of tags, then the name.
    fn recipe(entries: &[&[(&str, &[i32])]], name: &str) -> Vec<u8> {
        let mut d = vec![0, 0];
        d.extend(1u32.to_le_bytes());
        d.extend(3u32.to_le_bytes());
        d.extend((entries.len() as u32).to_le_bytes());
        for entry in entries {
            d.extend((entry.len() as u32).to_le_bytes());
            for (text, ids) in *entry {
                d.extend((text.len() as u32).to_le_bytes());
                d.extend(text.bytes());
                d.extend(0u32.to_le_bytes());
                d.extend((ids.len() as u32).to_le_bytes());
                for id in *ids {
                    d.extend(id.to_le_bytes());
                }
                d.extend(0u32.to_le_bytes());
            }
        }
        d.extend(0u32.to_le_bytes());
        d.extend((name.len() as u32).to_le_bytes());
        d.extend(name.bytes());
        d.extend([0; 8]);
        d
    }

    #[test]
    fn a_recipe_gives_the_tags_of_its_first_entry() {
        let d = recipe(&[&[("2", &[305]), ("14", &[305, -7])], &[("4", &[305])]], "bounded_face_recipe_data");
        assert_eq!(recipe_tags(&d, 0), Some(vec![("2".to_string(), vec![305]), ("14".to_string(), vec![305, -7])]));
        // an edge's recipe, one without an entry and one cut short are no face's
        assert_eq!(recipe_tags(&recipe(&[&[("2", &[305])]], "edge_recipe_data"), 0), None);
        assert_eq!(recipe_tags(&recipe(&[], "bounded_face_recipe_data"), 0), None);
        // a Mirror's plane: a recipe of another name with the face's tags in its one entry
        let whole = |entries: &[&[(&str, &[i32])]], name| whole_face_tags(&recipe(entries, name), 0);
        assert_eq!(whole(&[&[("6", &[331]), ("6", &[332])]], "face_recipe_data"), Some(vec![("6".to_string(), vec![331]), ("6".to_string(), vec![332])]));
        assert_eq!(whole(&[&[("6", &[331])], &[("1", &[301])]], "face_recipe_data"), None);
        assert_eq!(whole(&[&[("6", &[331])]], "bounded_face_recipe_data"), None);
        assert_eq!(whole(&[], "face_recipe_data"), None);
        assert_eq!(recipe_tags(&d[..d.len() - 20], 0), None);
    }

    #[test]
    fn an_offset_from_a_face_counts_along_its_outward_normal() {
        let plane = |z, up| HeldPlane { point: [7.0, 8.0, z], normal: [0.0, 0.0, up], outward: true };
        let along = |z, up, past| plane(z, up).along([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], past);
        // Extrude11 of `BF12 Riser`: from the face at -30 that faces down, offset -1
        assert_eq!(along(-30.0, -1.0, -1.0), (-30.0, -29.0));
        // `ba_pulley_align_Tool.f3d` 2493: up to a face that faces the extrude, offset 0.1
        assert_eq!(reach(7.5, along(14.5, -1.0, 0.1)), Ok(14.5 - 0.1 - 7.5));
        // `Soft Jaw.f3d` 494: up to a face that faces away
        assert_eq!(reach(0.0, along(25.0, 1.0, -12.0)), Ok(13.0));
        // against the normal
        assert_eq!(reach(0.0, along(-7.0, 1.0, 1.5)), Ok(-5.5));
        assert!(reach(2.0, along(2.0, 1.0, 1.0)).is_err());
        assert!(reach(0.0, along(2.0, 1.0, -2.0)).is_err() && reach(0.0, along(2.0, 1.0, -3.0)).is_err());
    }

    /// FORMAT.md "Extrude", "An object that is a point".
    #[test]
    fn an_offset_from_a_point_counts_along_the_sketchs_normal() {
        let along = |x, way, past| Goal::Point([x, 4.0, 5.0]).plane([1.0, 0.0, 0.0], way).along([0.0; 3], [1.0, 0.0, 0.0], past);
        // `Pivot Arm` Extrude1: its sides to the points at -21 and 21, both with 1
        assert_eq!((reach(0.0, along(-21.0, 1.0, 1.0)), reach(0.0, along(21.0, -1.0, 1.0))), (Ok(-20.0), Ok(20.0)));
        // Extrude12, which runs against the normal
        assert_eq!(reach(0.0, along(-19.0, 1.0, -2.0)), Ok(-21.0));
        assert!(Goal::Point([0.0; 3]).outward());
        // a plane keeps its own normal
        let plane = HeldPlane { point: [0.0; 3], normal: [0.0, 0.0, -1.0], outward: false };
        assert_eq!(Goal::Plane(plane).plane([1.0, 0.0, 0.0], 1.0).normal, plane.normal);
        assert!(!Goal::Plane(plane).outward());
    }

    /// `XRollers` of `PrintNC V4 Metalcutter V4.0.39-B1.f3d`, Extrude2: its first side ends in
    /// the sketch's plane.
    #[test]
    fn a_side_that_ends_where_it_starts_leaves_the_other() {
        assert_eq!(sides_with_length(Some(0.0), Some(4.0), true), Some((Some(-4.0), None, false)));
        assert_eq!(sides_with_length(Some(-3.0), Some(0.0), true), Some((Some(-3.0), None, false)));
        assert_eq!(sides_with_length(Some(3.0), Some(4.0), true), Some((Some(3.0), Some(4.0), true)));
        assert_eq!(sides_with_length(Some(3.0), None, true), Some((Some(3.0), None, true)));
        // tapered, both, or the other side by a distance
        assert!([(Some(0.0), Some(4.0), false), (Some(0.0), Some(0.0), true), (Some(0.0), None, true)].iter().all(|s| sides_with_length(s.0, s.1, s.2).is_none()));
    }

    /// FORMAT.md "The point a selection names": the copy of a sketch's point.
    #[test]
    fn the_point_a_selection_keeps_is_read() {
        let mut d = vec![7, 7, 7, 0, 0];
        for x in [-1.5f64, 0.0, 2.25] {
            d.extend(x.to_le_bytes());
        }
        assert_eq!(copied_point(&d, 3), Some([-15.0, 0.0, 22.5]));
        assert_eq!(copied_point(&d[..d.len() - 1], 3), None);
        assert_eq!(copied_point(&d, 2), None);
    }

    #[test]
    fn the_plane_of_a_picked_face_is_its_copys_whatever_the_tags() {
        let face = |origin: [f64; 3], forward, record| StoredFace {
            face: TaggedFace { surface: Surface::Plane { origin, normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }.into(), tags: vec![("2".into(), vec![-452])] },
            forward, alone: Some(vec![]), around: None, borders: None, outline: None, record: Some(("a.smb".into(), record)),
        };
        let faces = [face([0.0, 0.0, 6.0], false, 1), face([1.0, 0.0, 6.0], false, 2), face([0.0, 0.0, 9.0], true, 3)];
        let kept: Kept = (1..=3).map(|n| ((5, 10 + n as u64), ("a.smb".to_string(), n))).collect();
        let of = |numbers: &[u64]| copied_plane(&numbered_faces(&faces, &kept, 5, numbers).unwrap());
        let plane = of(&[11]).unwrap().unwrap();
        assert_eq!((plane.point, plane.normal, plane.outward), ([0.0, 0.0, 6.0], [0.0, 0.0, -1.0], true));
        assert!(of(&[11, 12]).unwrap().is_ok());
        assert_eq!(of(&[11, 13]).unwrap().unwrap_err().0, "face stored in several places");
        assert!(numbered_faces(&faces, &kept, 5, &[14]).is_none() && numbered_faces(&faces, &kept, 6, &[11]).is_none());
        assert!(of(&[]).is_none());
    }

    #[test]
    fn the_face_of_a_tag_set_is_one_plane_or_none() {
        let tag = |t: &str, id: i32| (t.to_string(), vec![id]);
        let stored = |face: TaggedFace| StoredFace { face, forward: true, alone: None, around: None, borders: None, outline: None, record: None };
        let plane = |z: f64, tags: Vec<(String, Vec<i32>)>| stored(TaggedFace { tags, surface: Some(Surface::Plane { origin: [1.0, 2.0, z], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) });
        let faces = vec![
            plane(15.0, vec![tag("2", 305)]),
            // the same face in another stored body: the other way up, at another point
            stored(TaggedFace { tags: vec![tag("2", 305)], surface: Some(Surface::Plane { origin: [7.0, 0.0, 15.0], normal: [0.0, 0.0, -1.0], u: [1.0, 0.0, 0.0] }) }),
            // a face with one tag more is another face
            plane(3.0, vec![tag("2", 305), tag("4", 305)]),
            plane(4.0, vec![tag("5", 1)]),
            plane(5.0, vec![tag("5", 1)]),
            stored(TaggedFace { tags: vec![tag("6", 1)], surface: None }),
        ];
        assert_eq!(tagged_plane(&faces, &[tag("2", 305)]), Ok(([1.0, 2.0, 15.0], [0.0, 0.0, 1.0])));
        assert_eq!(tagged_plane(&faces, &[tag("4", 305), tag("2", 305)]).map(|p| p.0[2]), Ok(3.0));
        assert_eq!(tagged_plane(&faces, &[tag("5", 1)]).unwrap_err().0, "face stored in several places");
        assert_eq!(tagged_plane(&faces, &[tag("6", 1)]).unwrap_err().0, "face not planar");
        assert_eq!(tagged_plane(&faces, &[tag("9", 1)]).unwrap_err().0, "face not stored");
    }

    #[test]
    fn a_recipe_with_a_second_list_gives_its_first_entry() {
        let name = "bounded_face_recipe_data";
        let mut d = recipe(&[&[("3", &[318]), ("3", &[319])], &[("1", &[318])]], name);
        // in place of the count 0: one item of one tag without a text, the id 320
        let at = d.len() - 8 - name.len() - 8;
        let list: Vec<u8> = [1u32, 1, 0, 0, 1, 320, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
        d.splice(at..at + 4, list);
        assert_eq!(recipe_tags(&d, 0), Some(vec![("3".to_string(), vec![318]), ("3".to_string(), vec![319])]));
        // a tag with a text there is not this layout
        d[at + 8] = 1;
        assert_eq!(recipe_tags(&d, 0), None);
    }

    /// The edges of a planar face in the plane z = 5: straight ones and arcs by their ends,
    /// a whole circle where the ends are one point.
    fn outline(lines: &[[f64; 4]], rounds: &[([f64; 2], f64, [f64; 4])]) -> Vec<NamedEdge> {
        let p = |x: f64, y: f64| [x, y, 5.0];
        let line = |l: &[f64; 4]| NamedEdge { curve: Some(EdgeCurve::Line { origin: p(l[0], l[1]), direction: [1.0, 0.0, 0.0] }), ends: Some((p(l[0], l[1]), p(l[2], l[3]))) };
        let round = |(c, radius, e): &([f64; 2], f64, [f64; 4])| NamedEdge {
            curve: Some(EdgeCurve::Ellipse { centre: p(c[0], c[1]), normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: *radius, ratio: 1.0 }),
            ends: Some((p(e[0], e[1]), p(e[2], e[3]))),
        };
        lines.iter().map(line).chain(rounds.iter().map(round)).collect()
    }

    #[test]
    fn a_point_inside_a_face_is_found_from_its_edges() {
        let inside = |edges: &[NamedEdge]| inside_face([0.0, 0.0, 5.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], (edges, None));
        let frame = [[0.0, 0.0, 10.0, 0.0], [10.0, 0.0, 10.0, 4.0], [10.0, 4.0, 0.0, 4.0], [0.0, 4.0, 0.0, 0.0]];
        // a rectangle with a round hole: in the rectangle, in its plane, not in the hole
        let p = inside(&outline(&frame, &[([5.0, 2.0], 1.5, [6.5, 2.0, 6.5, 2.0])])).unwrap();
        assert!(p[0] > 0.1 && p[0] < 9.9 && p[1] > 0.1 && p[1] < 3.9 && p[2] == 5.0, "{p:?}");
        assert!((p[0] - 5.0).hypot(p[1] - 2.0) > 1.6, "{p:?}");
        // a slot: its arcs are given by their ends alone, either way round; the point lies
        // between the two circles
        for ends in [[[0.0, 0.0, 0.0, 4.0], [10.0, 4.0, 10.0, 0.0]], [[0.0, 4.0, 0.0, 0.0], [10.0, 0.0, 10.0, 4.0]]] {
            let p = inside(&outline(&[frame[0], frame[2]], &[([0.0, 2.0], 2.0, ends[0]), ([10.0, 2.0], 2.0, ends[1])])).unwrap();
            assert!(p[0] > 2.0 && p[0] < 8.0 && p[1] > 0.1 && p[1] < 3.9, "{p:?}");
        }
        // a circle cut by a chord: every point of it is inside the arc's circle
        assert_eq!(inside(&outline(&[[0.0, -3.0, 0.0, 3.0]], &[([0.0, 0.0], 3.0, [0.0, -3.0, 0.0, 3.0])])), Err(("no point found inside the face", "is a face no point is found well inside of")));
        // with the points along its edges told: the half disc on the arc's side
        let half = outline(&[[0.0, -3.0, 0.0, 3.0]], &[([0.0, 0.0], 3.0, [0.0, -3.0, 0.0, 3.0])]);
        for side in [1.0, -1.0] {
            let arc = (0..=64).map(|k| (f64::from(k) / 64.0 - 0.5) * std::f64::consts::PI).map(|t| [side * 3.0 * t.cos(), 3.0 * t.sin(), 5.0]).collect();
            let paths = [vec![[0.0, -3.0, 5.0], [0.0, 3.0, 5.0]], arc];
            let p = inside_face([0.0, 0.0, 5.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], (&half, Some(&paths))).unwrap();
            assert!(p[0] * side > 0.5 && p[0].hypot(p[1]) < 2.5, "{p:?}");
        }
        // an edge that is not read, and one off the plane
        let mut edges = outline(&frame, &[]);
        edges[0].curve = None;
        assert_eq!(inside(&edges), Err(("face with an edge not read", "is a face with an edge that is not read")));
        let mut edges = outline(&frame, &[]);
        edges[1].ends = Some(([10.0, 0.0, 5.0], [10.0, 4.0, 6.0]));
        assert_eq!(inside(&edges), Err(("face with an edge off its plane", "is a face with an edge off its plane")));
        // the points along an edge some tenths of a micrometre off the plane are the face's;
        // two micrometres off they are not
        for (off, taken) in [(4e-4, true), (2e-3, false)] {
            let edges = outline(&frame, &[]);
            let paths: Vec<Vec<[f64; 3]>> = frame.iter().map(|e| vec![[e[0], e[1], 5.0], [e[2], e[3], 5.0 + off]]).collect();
            let found = inside_face([0.0, 0.0, 5.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], (&edges, Some(&paths)));
            match taken {
                true => assert!(found.is_ok_and(|p| p[0] > 0.1 && p[0] < 9.9 && p[1] > 0.1 && p[1] < 3.9 && p[2] == 5.0), "{found:?}"),
                false => assert_eq!(found, Err(("face with an edge off its plane", "is a face with an edge off its plane"))),
            }
        }
        // a long narrow face: no point is two thousandths of its size from its outline, and
        // one near the middle of its width is taken
        let strip = [[0.0, 0.0, 380.0, 0.0], [380.0, 0.0, 380.0, 1.5], [380.0, 1.5, 0.0, 1.5], [0.0, 1.5, 0.0, 0.0]];
        let p = inside(&outline(&strip, &[])).unwrap();
        assert!(p[0] > 1.0 && p[0] < 379.0 && (p[1] - 0.75).abs() < 0.08, "{p:?}");
        assert_eq!(inside(&[]), Err(("face without edges", "is a face without edges")));
    }

    #[test]
    fn a_model_blobs_list_says_which_record_keeps_a_copy() {
        use crate::structure::tests::{blob, container, plain, streams};
        let version = 8;
        let list = |ids: &[u64], again: u32| {
            let n = (ids.len() as u32).to_le_bytes();
            let mut out = [&[0, 0], &n[..]].concat();
            (0..=ids.len() as u64).for_each(|k| out.extend((7 << 40 | k).to_le_bytes()));
            out.extend([0, 0]);
            out.extend(again.to_le_bytes());
            ids.iter().for_each(|id| out.extend(id.to_le_bytes()));
            out
        };
        let read = |list: Vec<u8>| {
            let (meta, bulk) = streams(
                version,
                &[
                    ("CD57BC48-50EC-47DC-975A-FB6DEA72F4DA", 31, "", container(41, 20, version)),
                    ("40DCC3F41D-E94F-B3B1-3E95-9B6ABE572C", 41, "", blob("BREP.b.smb", &[(0, 52)], 31, version)),
                    ("E55D0457-0000-0000-0000-000000000000", 900, "", list),
                    ("C46D3EEB-0000-0000-0000-000000000000", 60, "", [&[0, 0], &80u64.to_le_bytes()[..], &plain(20, version)].concat()),
                ],
                &[],
            );
            let meta = structure::meta(&meta).unwrap();
            kept_records(&Design::new(&meta, &bulk).unwrap())
        };
        let at = |k: usize| ("BREP.b.smb".to_string(), k);
        assert_eq!(read(list(&[90, 80, 70], 3)), [((20, 90), at(1)), ((20, 80), at(2)), ((20, 70), at(3))].into());
        // another count behind, bytes left over: nothing is taken from it
        assert_eq!(read(list(&[90, 80, 70], 2)), Kept::new());
        assert_eq!(read([list(&[90, 80], 2), vec![0]].concat()), Kept::new());
    }

    #[test]
    fn a_picked_face_is_the_one_its_copy_keeps() {
        let tag = |t: &str| vec![(t.to_string(), vec![7])];
        let (p, q, r) = ([1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]);
        let face = |t: &str, blob: &str, record: usize, borders: Option<Vec<[f64; 3]>>| StoredFace {
            face: TaggedFace { tags: tag(t), surface: None },
            forward: true,
            alone: Some(Vec::new()),
            around: None,
            borders, outline: None,
            record: Some((blob.into(), record)),
        };
        // the same tags three times, once in the blob of another component
        let faces = [
            face("a", "x.smb", 1, Some(vec![p])),
            face("a", "y.smb", 2, Some(vec![r])),
            face("a", "x.smb", 2, Some(vec![p, q])),
            face("b", "x.smb", 3, None),
            face("b", "x.smb", 4, Some(vec![])),
            StoredFace { alone: None, ..face("a", "x.smb", 5, Some(vec![r])) },
        ];
        let kept: Kept = [(3, 90, "x.smb", 1), (3, 80, "x.smb", 2), (3, 70, "x.smb", 3), (3, 60, "x.smb", 4), (3, 50, "x.smb", 5), (3, 40, "x.smb", 6), (4, 80, "y.smb", 2)]
            .map(|(component, number, blob, record)| ((component, number), (blob.to_string(), record)))
            .into();
        let of = |component: u64, numbers: &[&[u64]], picks: &[&str]| {
            let numbers: Vec<Vec<u64>> = numbers.iter().map(|n| n.to_vec()).collect();
            kept_copies(&faces, &kept, component, &numbers, &picks.iter().map(|t| tag(t)).collect::<Vec<_>>()).map(|c| kept_borders(&c).map_err(|e| e.0))
        };
        assert_eq!(of(3, &[&[80]], &["a"]), Some(Ok(vec![p, q])));
        assert_eq!(of(4, &[&[80]], &["a"]), Some(Ok(vec![r])));
        // two picks of the same tags, and one pick of a face in two pieces: each edge once
        assert_eq!(of(3, &[&[90], &[80]], &["a", "a"]), Some(Ok(vec![p, q])));
        assert_eq!(of(3, &[&[90, 80]], &["a"]), Some(Ok(vec![p, q])));
        // a face with another name than the pick's, one of a larger body, a record that is no
        // tagged face, a number no list has: not told this way
        assert_eq!(of(3, &[&[80]], &["b"]), None);
        assert_eq!(of(3, &[&[50]], &["a"]), None);
        assert_eq!(of(3, &[&[40]], &["a"]), None);
        assert_eq!(of(3, &[&[80], &[10]], &["a", "a"]), None);
        assert_eq!(of(3, &[&[70]], &["b"]), Some(Err("face with an edge not read")));
        assert_eq!(of(3, &[&[60]], &["b"]), Some(Err("face without edges")));
    }

    #[test]
    fn the_edges_of_picked_faces_are_those_of_as_many_copies() {
        let tag = |t: &str| vec![(t.to_string(), vec![7])];
        let face = |t: &str, alone: bool, borders: Option<Vec<[f64; 3]>>| StoredFace {
            record: None,
            face: TaggedFace { tags: tag(t), surface: None },
            forward: true,
            alone: alone.then(Vec::new),
            around: None,
            borders, outline: None,
        };
        let (p, q, r) = ([1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]);
        let faces = [
            face("a", true, Some(vec![p, q])),
            // on a larger body, and the same copy a second time
            face("a", false, None),
            face("a", true, Some(vec![q, p])),
            face("b", true, Some(vec![q, r])),
            face("c", true, Some(vec![p])),
            face("c", true, Some(vec![r])),
            face("d", false, None),
            face("e", true, None),
            face("f", true, Some(vec![])),
        ];
        let of = |picks: &[&str]| borders_of(&faces, &picks.iter().map(|t| tag(t)).collect::<Vec<_>>()).map_err(|e| e.0);
        assert_eq!(of(&["a"]), Ok(vec![p, q]));
        // an edge between two faces picked once
        assert_eq!(of(&["a", "b"]), Ok(vec![p, q, r]));
        // two copies told apart by nothing here: only both picked together
        assert_eq!(of(&["c"]), Err("several copies of the face"));
        assert_eq!(of(&["c", "c"]), Ok(vec![p, r]));
        assert_eq!(of(&["b", "b"]), Err("fewer copies than picks"));
        assert_eq!(of(&["d"]), Err("no copy of the face alone"));
        assert_eq!(of(&["e"]), Err("face with an edge not read"));
        assert_eq!(of(&["f"]), Err("face without edges"));
        assert_eq!(of(&["x"]), Err("face not stored"));
    }

    #[test]
    fn a_picked_face_is_the_one_copy_kept_alone() {
        let tag = |t: &str, id: i32| (t.to_string(), vec![id]);
        let frame = outline(&[[0.0, 0.0, 10.0, 0.0], [10.0, 0.0, 10.0, 4.0], [10.0, 4.0, 0.0, 4.0], [0.0, 4.0, 0.0, 0.0]], &[]);
        let plane = |t: &str, forward: bool, alone: bool| StoredFace {
            record: None,
            face: TaggedFace { tags: vec![tag(t, 301)], surface: Some(Surface::Plane { origin: [0.0, 0.0, 5.0], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) },
            forward,
            alone: alone.then(|| frame.clone()),
            around: None,
            borders: None, outline: None,
        };
        let cone = StoredFace { face: TaggedFace { tags: vec![tag("7", 301)], surface: None }, forward: true, alone: Some(frame.clone()), around: None, borders: None, outline: None, record: None };
        let faces = vec![plane("4", false, true), plane("4", true, false), plane("5", true, false), plane("6", true, true), plane("6", true, true), cone];
        // the copy alone, not the face of the later body: its outward normal
        let (point, normal) = kept_face(&faces, &[tag("4", 301)]).unwrap();
        assert_eq!(normal, [0.0, 0.0, -1.0]);
        assert!(point[0] > 0.0 && point[0] < 10.0 && point[1] > 0.0 && point[1] < 4.0 && point[2] == 5.0);
        assert_eq!(kept_face(&faces, &[tag("5", 301)]).unwrap_err().0, "no copy of the face alone");
        assert_eq!(kept_face(&faces, &[tag("6", 301)]).unwrap_err().0, "several copies of the face");
        assert_eq!(kept_face(&faces, &[tag("7", 301)]).unwrap_err().0, "face not planar");
        assert_eq!(kept_face(&faces, &[tag("9", 301)]).unwrap_err().0, "face not stored");
    }

    #[test]
    fn the_faces_of_a_face_offset_are_points_on_planes_and_simple_cylinders() {
        let tag = |t: &str| vec![(t.to_string(), vec![301])];
        // a square of side 2 at (x, 0) in the plane z = 5
        let square = |t: &str, x: f64, alone: bool| {
            let p = |dx: f64, dy: f64| [x + dx, dy, 5.0];
            let corners = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
            let edges: Vec<NamedEdge> = (0..4).map(|k| NamedEdge { curve: Some(EdgeCurve::Line { origin: corners[k], direction: [1.0, 0.0, 0.0] }), ends: Some((corners[k], corners[(k + 1) % 4])) }).collect();
            let middles = (0..4).map(|k| [0, 1, 2].map(|i| (corners[k][i] + corners[(k + 1) % 4][i]) / 2.0)).collect();
            StoredFace {
                record: None,
                face: TaggedFace { tags: tag(t), surface: Some(Surface::Plane { origin: [x, 0.0, 5.0], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) },
                forward: true,
                alone: alone.then_some(edges),
                around: None,
                borders: alone.then_some(middles), outline: None,
            }
        };
        // a cylinder of radius 3 about z through (x, 0), from z = 0 to 4
        let surface = |x: f64, sine: f64| Some(Surface::Cone { centre: [x, 0.0, 0.0], axis: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 3.0, ratio: 1.0, sine, cosine: 1.0 });
        let circle = |x: f64, z: f64, ends: Option<([f64; 3], [f64; 3])>| NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [x, 0.0, z], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 3.0, ratio: 1.0 }), ends };
        let line = |at: [f64; 3]| NamedEdge { curve: Some(EdgeCurve::Line { origin: at, direction: [0.0, 0.0, 1.0] }), ends: Some((at, [at[0], at[1], 4.0])) };
        let cylinder = |t: &str, x: f64, sine: f64, edges: Vec<NamedEdge>, borders: Vec<[f64; 3]>| StoredFace {
            record: None,
            face: TaggedFace { tags: tag(t), surface: surface(x, sine) },
            forward: true,
            alone: Some(edges),
            around: None,
            borders: Some(borders), outline: None,
        };
        // a whole band with its seam at +x, and a quarter between +x and +y
        let band = |t: &str, x: f64, sine: f64| cylinder(t, x, sine, vec![circle(x, 0.0, None), circle(x, 4.0, None), line([x + 3.0, 0.0, 0.0])], vec![[x - 3.0, 0.0, 0.0], [x - 3.0, 0.0, 4.0]]);
        let h = 0.5f64.sqrt() * 3.0;
        let quarter = |t: &str, x: f64, more: Option<NamedEdge>| {
            let (a, b) = ([x + 3.0, 0.0, 0.0], [x, 3.0, 0.0]);
            let top = |p: [f64; 3]| [p[0], p[1], 4.0];
            let mut edges = vec![circle(x, 0.0, Some((a, b))), line(b), circle(x, 4.0, Some((top(a), top(b)))), line(a)];
            edges.extend(more);
            cylinder(t, x, 0.0, edges, vec![[x + h, h, 0.0], [x, 3.0, 2.0], [x + h, h, 4.0], [x + 3.0, 0.0, 2.0]])
        };
        let faces = vec![
            square("p", 0.0, true), square("p", 0.0, true), square("p", 0.0, false),
            square("q", 10.0, true), square("q", 20.0, true),
            band("b", 30.0, 0.0),
            quarter("c", 40.0, None),
            band("k", 50.0, 0.1),
            quarter("o", 60.0, Some(circle(60.0, 2.0, None))),
            square("n", 70.0, false),
        ];
        let points = offset_points(&faces, &[tag("p"), tag("q"), tag("b"), tag("q"), tag("c")]).unwrap();
        assert_eq!(points.len(), 5);
        assert!(points[..3].iter().all(|p| p[2] == 5.0 && p[1] > 0.0 && p[1] < 2.0 && p[0] % 10.0 > 0.0 && p[0] % 10.0 < 2.0), "{points:?}");
        assert_eq!(points[3], [27.0, 0.0, 2.0]);
        assert!((points[4][0] - (40.0 + h)).abs() < 1e-6 && (points[4][1] - h).abs() < 1e-6 && points[4][2] == 2.0, "{points:?}");
        let refused = |picks: &[Vec<(String, Vec<i32>)>]| offset_points(&faces, picks).unwrap_err().0;
        assert_eq!(refused(&[tag("q")]), "several copies of the face");
        assert_eq!(refused(&[tag("b"), tag("b")]), "fewer copies than faces");
        assert_eq!(refused(&[tag("k")]), "face neither plane nor cylinder");
        assert_eq!(refused(&[tag("o")]), "cylinder of another outline");
        assert_eq!(refused(&[tag("n")]), "no copy of the face alone");
        assert_eq!(refused(&[tag("x")]), "face not stored");
        // the number of a pick's copy tells which of the copies it is: the one at x = 20
        let faces: Vec<StoredFace> = faces.into_iter().enumerate().map(|(k, f)| StoredFace { record: Some(("x.smb".into(), k)), ..f }).collect();
        let kept: Kept = (0..faces.len()).map(|k| ((3, 100 + k as u64), ("x.smb".to_string(), k))).collect();
        let picked = |numbers: &[u64], picks: &[Vec<(String, Vec<i32>)>]| {
            let numbers: Vec<Vec<u64>> = numbers.iter().map(|n| vec![*n]).collect();
            kept_copies(&faces, &kept, 3, &numbers, picks).map(|c| kept_points(&c).map_err(|e| e.0))
        };
        let one = picked(&[104], &[tag("q")]).unwrap().unwrap();
        assert!(one.len() == 1 && one[0][0] > 20.0 && one[0][0] < 22.0 && one[0][2] == 5.0, "{one:?}");
        assert_eq!(picked(&[105, 106], &[tag("b"), tag("c")]), Some(Ok(points[3..].to_vec())));
        // one face kept twice, picked twice: one point
        assert_eq!(picked(&[100, 101], &[tag("p"), tag("p")]), Some(Ok(points[..1].to_vec())));
        // the face of a larger body, one of other tags: the tags decide
        assert_eq!(picked(&[102], &[tag("p")]), None);
        assert_eq!(picked(&[104], &[tag("p")]), None);
        assert_eq!(picked(&[107], &[tag("k")]), Some(Err("face neither plane nor cylinder")));
        assert_eq!(picked(&[108], &[tag("o")]), Some(Err("cylinder of another outline")));
        let h = History {
            features: vec![Feature::Offset { name: "OffsetFaces1".into(), faces: points[3..].to_vec(), distance: "-d3".into() }],
            ..History::default()
        };
        assert_eq!(h.written(7, 2)[0], json!({ "type": "offset_face", "id": 7, "name": "OffsetFaces1", "faces": [points[3], points[4]], "distance": "-d3", "component": 2 }));
    }

    #[test]
    fn several_picked_faces_are_as_many_copies_in_one_plane() {
        let tag = |t: &str, id: i32| vec![(t.to_string(), vec![id])];
        // a square of side 2 at (x, 0) in the plane z = `z`, its outward normal up or down
        let square = |t: &str, x: f64, z: f64, forward: bool, alone: bool| {
            let p = |dx: f64, dy: f64| [x + dx, dy, z];
            let corners = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
            let edges: Vec<NamedEdge> = (0..4).map(|k| NamedEdge { curve: Some(EdgeCurve::Line { origin: corners[k], direction: [1.0, 0.0, 0.0] }), ends: Some((corners[k], corners[(k + 1) % 4])) }).collect();
            let middles = (0..4).map(|k| [0, 1, 2].map(|i| (corners[k][i] + corners[(k + 1) % 4][i]) / 2.0)).collect();
            StoredFace {
                record: None,
                face: TaggedFace { tags: tag(t, 301), surface: Some(Surface::Plane { origin: [x, 0.0, z], normal: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0] }) },
                forward,
                alone: alone.then_some(edges),
                around: None,
                borders: alone.then_some(middles), outline: None,
            }
        };
        let faces = vec![
            // two faces of one name, each kept twice, and the face of a later body
            square("2", 0.0, 5.0, true, true), square("2", 10.0, 5.0, true, true), square("2", 10.0, 5.0, true, true), square("2", 0.0, 5.0, true, true),
            square("2", 0.0, 7.0, true, false),
            square("3", 20.0, 5.0, true, true),
            square("4", 30.0, 6.0, true, true),
            square("5", 40.0, 5.0, false, true),
            square("6", 50.0, 5.0, true, false),
            // three faces of one name
            square("7", 60.0, 5.0, true, true), square("7", 70.0, 5.0, true, true), square("7", 80.0, 5.0, true, true),
        ];
        // two selections of one name and one of another: three faces, whichever is whose
        let (points, normal) = kept_faces(&faces, &[tag("2", 301), tag("3", 301), tag("2", 301)]).unwrap();
        assert_eq!(normal, [0.0, 0.0, 1.0]);
        let mut starts: Vec<f64> = points.iter().map(|p| (p[0] / 10.0).floor() * 10.0).collect();
        starts.sort_by(f64::total_cmp);
        assert_eq!(starts, [0.0, 10.0, 20.0]);
        assert!(points.iter().all(|p| p[2] == 5.0 && p[1] > 0.0 && p[1] < 2.0 && p[0] % 10.0 > 0.0 && p[0] % 10.0 < 2.0), "{points:?}");
        let refused = |picks: &[Vec<(String, Vec<i32>)>]| kept_faces(&faces, picks).unwrap_err().0;
        // more copies than selections, or fewer: which face is meant is not told
        assert_eq!(refused(&[tag("7", 301), tag("7", 301)]), "several faces: several copies of a face");
        assert_eq!(refused(&[tag("3", 301), tag("3", 301)]), "several faces: fewer copies than faces");
        // faces in two planes, or facing two ways, are not one sketch's
        assert_eq!(refused(&[tag("3", 301), tag("4", 301)]), "several faces: in several planes");
        assert_eq!(refused(&[tag("3", 301), tag("5", 301)]), "several faces: in several planes");
        assert_eq!(refused(&[tag("3", 301), tag("6", 301)]), "several faces: no copy of a face alone");
        assert_eq!(refused(&[tag("3", 301), tag("9", 301)]), "several faces: face not stored");
    }

    /// A sketch entity's bytes up to its fields: the two curve ids as attributes.
    fn entity(primary: u64) -> Vec<u8> {
        use crate::structure::tests::s8;
        let mut d = vec![0, 0];
        for (name, value) in [("crv_primary_id", primary), ("crv_secondary_id", 0)] {
            d.extend(s8(name));
            d.extend(s8("IntrinsicMetaTypeuint64"));
            d.extend(value.to_le_bytes());
        }
        d
    }

    /// A design of one spline entity (object 10, of the stream's short form when `short`)
    /// and one ellipse (object 20) with the numbers given.
    fn curve_streams(short: bool, room: u32, points: &[[f64; 3]], knots: &[f64], weights: &[f64], ellipse: [f64; 13]) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, streams};
        let version = 8;
        let mut spline = entity(103);
        spline.extend([0xff; 8]);
        spline.extend([3, 0, 0, 0, b'2', b'5', b'6']);
        spline.extend(10u64.to_le_bytes());
        spline.extend(0u32.to_le_bytes());
        spline.extend(plain(11, version));
        spline.extend(0u32.to_le_bytes());
        spline.extend(0f64.to_le_bytes());
        spline.extend(if short { vec![1] } else { vec![0, 0, 0, 0, 1] });
        for id in [12, 13, 14] {
            spline.extend(plain(id, version));
        }
        spline.extend([1, 0]);
        spline.extend(3u32.to_le_bytes());
        spline.extend(1e-9f64.to_le_bytes());
        for (list, width) in [(knots.to_vec(), 1), (weights.to_vec(), 1), (points.concat(), 3)] {
            let n = (list.len() / width) as u32;
            spline.extend(n.to_le_bytes());
            spline.extend((n + room).to_le_bytes());
            spline.extend(8u32.to_le_bytes());
            list.iter().for_each(|v| spline.extend(v.to_le_bytes()));
        }
        spline.extend([0; 40]);
        let mut e = entity(105);
        ellipse.iter().for_each(|v| e.extend(v.to_le_bytes()));
        e.extend(plain(13, version));
        streams(
            version,
            &[
                ("D82E012F-0000-0000-0000-000000000000", 10, "", spline),
                ("2243F105-0000-0000-0000-000000000000", 11, "", vec![0, 0]),
                ("F81C561A-0000-0000-0000-000000000000", 12, "", vec![0, 0]),
                ("C2CEDAE7-0000-0000-0000-000000000000", 13, "", vec![0, 0]),
                ("C2CEDAE7-0000-0000-0000-000000000000", 14, "", vec![0, 0]),
                ("FF23079A-0000-0000-0000-000000000000", 20, "", e),
            ],
            &[],
        )
    }

    #[test]
    fn a_sketch_of_another_component_is_carried_by_its_holders_transform() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        // a quarter turn about x and 2 cm along z
        let t = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0];
        let id = |group: &str| format!("{group}-0000-0000-0000-000000000000");
        let refs = |ids: &[u64]| ids.iter().fold(vec![0, 0], |mut d, i| {
            d.extend(plain(*i, v));
            d
        });
        let held = |m: &[f64]| m.iter().fold(vec![0; 22], |mut d, x| {
            d.extend(x.to_le_bytes());
            d
        });
        let groups = [EXTRUDE, PROFILE, SELECTION, HOLDER_TRANSFORM, REVOLVE].map(id);
        let object = |g: usize, i: u64, d: Vec<u8>| (groups[g].as_str(), i, "", d);
        let selection = [vec![0; 24], s16("1_70")].concat();
        let (meta, bulk) = streams(
            v,
            &[
                object(0, 61, refs(&[11])),
                object(4, 62, refs(&[12])),
                object(0, 63, refs(&[13])),
                object(0, 64, refs(&[14])),
                object(1, 11, refs(&[21, 31])),
                object(1, 12, refs(&[21, 32])),
                object(1, 13, refs(&[21, 33])),
                object(1, 14, refs(&[21])),
                object(2, 21, selection),
                object(3, 31, held(&t)),
                object(3, 32, held(&t)),
                object(3, 33, vec![0; 5]),
            ],
            &[],
        );
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!([11, 13, 14].map(|h| transform(&design, h)), [Some(t), Some(IDENTITY), None]);
        // an extrude's and a revolve's; one whose holder has none says nothing
        assert_eq!(carried_sketches(&design, &[61, 62, 64]).unwrap(), [(70, t)].into());
        // where the two components stood alike nothing is carried
        assert!(carried_sketches(&design, &[63, 64]).unwrap().is_empty());
        let two = carried_sketches(&design, &[61, 63]).unwrap_err();
        assert_eq!((two.code, two.what.as_str()), ("profile-sketch", "sketch of another component, by two transforms"));
        // the frame first, then the transform
        let frame = [1.0, 0.0, 0.0, 3.0, 0.0, 1.0, 0.0, 4.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0, 0.0, 1.0];
        assert_eq!(product(&t, &frame), [1.0, 0.0, 0.0, 3.0, 0.0, 0.0, 1.0, 5.0, 0.0, -1.0, 0.0, -2.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!((carried(&t, [3.0, 4.0, 5.0]), turned(&t, [0.0, 0.0, 1.0])), ([3.0, 5.0, -2.0], [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_sketch_stands_on_its_frame_whatever_its_feature_places() {
        use crate::structure::tests::{plain, streams};
        let version = 8;
        let turned = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        // an object of a matrix after its head, or of none
        let held = |m: Option<[f64; 16]>| {
            let mut d = vec![0; 22];
            m.iter().flatten().for_each(|v| d.extend(v.to_le_bytes()));
            d
        };
        let frame = |placed: Option<[f64; 16]>, frames: &[Vec<u8>]| {
            let refs = |ids: &[u64]| ids.iter().flat_map(|id| plain(*id, version)).collect::<Vec<u8>>();
            let ids: Vec<u64> = (40..40 + frames.len() as u64).collect();
            let mut objects = vec![
                ("8DA771B7-0000-0000-0000-000000000000", 10, "", refs(&[20, 30])),
                ("44A64366-0000-0000-0000-000000000000", 20, "", refs(&ids)),
                ("7B6C3C2D-0000-0000-0000-000000000000", 30, "", held(placed)),
            ];
            objects.extend(ids.iter().zip(frames).map(|(id, f)| ("F47A46FB-0000-0000-0000-000000000000", *id, "", f.clone())));
            let (meta, bulk) = streams(version, &objects, &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            assert_eq!(matrix(&design, 30), placed);
            sketch_frame(&design, 20)
        };
        assert_eq!(frame(Some(turned), &[held(Some(turned))]), Some(turned));
        // the placement another; the identity is stored as no matrix
        assert_eq!(frame(None, &[held(Some(turned))]), Some(turned));
        assert_eq!(frame(Some(turned), &[held(None)]), Some(IDENTITY));
        // written from numbers of single precision
        let mut single = turned;
        single[0] = 1.0 + 4.4e-8;
        assert_eq!(frame(None, &[held(Some(single))]), Some(single));
        // a matrix that is no frame is not read; no frame, or two
        let mut bent = turned;
        bent[0] = 2.0;
        assert_eq!(frame(None, &[held(Some(bent))]), None);
        assert_eq!(frame(None, &[]), None);
        assert_eq!(frame(None, &[held(Some(turned)), held(Some(turned))]), None);
    }

    #[test]
    fn a_line_along_a_circle_ends_where_it_meets_it_not_a_hair_inside() {
        let curve = |piece| Curve { object: 1, primary: None, secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 };
        let line = |a, b| curve(Piece::Line(a, b));
        let circle = || curve(Piece::Arc { c: [0.0, 0.0], r: 3.5, from: 0.0, sweep: TAU });
        let start = |curves: &[Curve]| {
            let written = tables(curves);
            let at = written["curves"][1]["a"].as_u64().unwrap() as usize;
            [0, 1].map(|k| written["points"][at]["pos"][k].as_f64().unwrap())
        };
        // Arm steering right of `Full Kit Rev2 Assembly.f3z`: 3.3e-6 mm inside
        let (a, b) = ([0.003119752, 3.499995285], [59.0, 3.5]);
        let p = start(&[circle(), line(a, b)]);
        assert!((p[0].hypot(p[1]) - 3.5).abs() < 2e-9 && (p[0] - a[0] - 0.002625).abs() < 1e-5, "{p:?}");
        // the other way round it is the line's other end
        let written = tables(&[circle(), line(b, a)]);
        assert_eq!(written["points"][written["curves"][1]["b"].as_u64().unwrap() as usize]["pos"], json!(p));
        // an end that another line shares, one deeper inside, one on the circle, a line across it
        assert_eq!(start(&[circle(), line(a, b), line(a, [0.0, 0.0])]), a);
        assert_eq!(start(&[circle(), line([0.0, 3.4999], b)]), [0.0, 3.4999]);
        assert_eq!(start(&[circle(), line([0.0, 3.5], b)]), [0.0, 3.5]);
        assert_eq!(start(&[circle(), line([0.0, 3.499997], [0.0, 20.0])]), [0.0, 3.499997]);
    }

    const WHOLE: [f64; 13] = [1.0, 2.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.6, 0.35, 0.0, TAU];
    const POINTS: [[f64; 3]; 5] = [[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [2.0, -1.0, 0.0], [3.0, 1.0, 0.0], [4.0, 0.0, 0.0]];
    const KNOTS: [f64; 9] = [0.0, 0.0, 0.0, 0.0, 0.4, 0.9, 0.9, 0.9, 0.9];

    #[test]
    fn a_spline_is_read_as_stored_in_both_forms_of_its_head() {
        for (short, room, weights) in [(false, 0, vec![]), (true, 7, vec![1.0; 5])] {
            let (meta, bulk) = curve_streams(short, room, &POINTS, &KNOTS, &weights, WHOLE);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            let c = curve(&design, 10).unwrap().unwrap();
            assert_eq!((c.object, c.primary, c.secondary, c.ellipse, c.elliptic), (10, Some(103), Some(0), None, false));
            let Piece::Free { c: ref flat, .. } = c.piece else { panic!("no spline") };
            assert_eq!((flat.curve.degree, &flat.curve.knots[..], flat.curve.weights.len()), (3, &KNOTS[..], 0));
            // cm in the file, mm in the sketch
            assert_eq!(flat.curve.points, vec![[0.0, 0.0], [10.0, 20.0], [20.0, -10.0], [30.0, 10.0], [40.0, 0.0]]);
            let written = tables(&[c]);
            let s = &written["curves"][0];
            assert_eq!((s["type"].as_str(), s["control"].as_bool(), s["degree"].as_u64()), (Some("spline"), Some(true), Some(3)));
            assert_eq!(s["nurbs"], json!({ "knots": KNOTS }));
            assert_eq!(s["pts"], json!([0, 1, 2, 3, 4]));
            assert_eq!(written["points"][1], json!({ "id": "p1", "pos": [10.0, 20.0], "fixed": true }));
        }
    }

    #[test]
    fn a_spline_that_is_not_taken_exactly_is_refused_by_what_fails() {
        let read = |points: &[[f64; 3]], knots: &[f64], weights: &[f64]| {
            let (meta, bulk) = curve_streams(false, 0, points, knots, weights, WHOLE);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            curve(&design, 10).map(|c| c.is_some())
        };
        let read = |points: &[[f64; 3]], knots: &[f64], weights: &[f64]| {
            read(points, knots, weights).map_err(|e| match e {
                Unread::Tilted => "tilted".to_string(),
                Unread::Because(why) => why,
            })
        };
        let mut bent = POINTS;
        bent[2][2] = 0.5;
        assert_eq!(read(&bent, &KNOTS, &[]).unwrap_err(), "tilted");
        // a spline of degree 3 with weights, one whose knots do not start with degree + 1 equal ones
        assert!(read(&POINTS, &KNOTS, &[1.0, 2.0, 1.0, 1.0, 1.0]).unwrap_err().contains("SolidCraft"));
        assert!(read(&POINTS, &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8], &[]).unwrap_err().contains("SolidCraft"));
        // fewer knots than points and degree ask for
        assert!(read(&POINTS, &KNOTS[..8], &[]).unwrap_err().contains("do not fit together"));
        let all_in_one_place = [[1.0, 1.0, 0.0]; 5];
        assert_eq!(read(&all_in_one_place, &KNOTS, &[]), Ok(false));
    }

    #[test]
    fn a_conic_and_a_plain_spline_are_read_from_their_own_heads() {
        use crate::structure::tests::{plain, streams};
        let numbers = |points: &[[f64; 3]], weights: &[f64]| {
            let mut d = vec![1, 0];
            d.extend(2u32.to_le_bytes());
            d.extend(1e-9f64.to_le_bytes());
            for (list, width) in [(vec![0.0, 0.0, 0.0, 2.0, 2.0, 2.0], 1), (weights.to_vec(), 1), (points.concat(), 3)] {
                let n = (list.len() / width) as u32;
                for v in [n, n, 8] {
                    d.extend(v.to_le_bytes());
                }
                list.iter().for_each(|v: &f64| d.extend(v.to_le_bytes()));
            }
            d.extend([0; 40]);
            d
        };
        let at = |z: [f64; 3]| [[0.0, 0.0, z[0]], [1.0, 2.0, z[1]], [2.0, 0.0, z[2]]];
        let build = |rho: f64, named: bool, z: [f64; 3]| {
            let mut conic = entity(103);
            conic.extend(rho.to_le_bytes());
            if named {
                conic.extend(plain(11, 8));
            }
            conic.extend(numbers(&at(z), &[1.0, 3.0, 1.0]));
            let mut spline = entity(104);
            spline.extend(plain(12, 8));
            spline.extend([0; 16]);
            spline.push(1);
            for id in [13, 14, 14] {
                spline.extend(plain(id, 8));
            }
            spline.extend(numbers(&at(z), &[]));
            streams(
                8,
                &[
                    ("111A78C2-0000-0000-0000-000000000000", 10, "", conic),
                    ("D91D429C-0000-0000-0000-000000000000", 11, "", vec![0, 0]),
                    ("2243F105-0000-0000-0000-000000000000", 12, "", vec![0, 0]),
                    ("F81C561A-0000-0000-0000-000000000000", 13, "", vec![0, 0]),
                    ("C2CEDAE7-0000-0000-0000-000000000000", 14, "", vec![0, 0]),
                    ("EE518F9E-0000-0000-0000-000000000000", 20, "", spline),
                ],
                &[],
            )
        };
        let read = |id: u64, rho: f64, named: bool, z: [f64; 3]| {
            let (meta, bulk) = build(rho, named, z);
            let meta = structure::meta(&meta).unwrap();
            curve(&Design::new(&meta, &bulk).unwrap(), id)
        };
        for named in [false, true] {
            let c = read(10, 0.75, named, [0.0; 3]).unwrap().unwrap();
            assert_eq!((c.primary, c.height), (Some(103), 0.0));
            // a conic of rho 0.75: its middle lies three quarters of the way to the middle point
            let middle = c.piece.at(0.5);
            assert!((middle[0] - 10.0).abs() < 1e-9 && (middle[1] - 15.0).abs() < 1e-9, "{middle:?}");
            assert_eq!(tables(&[c])["curves"][0]["nurbs"], json!({ "knots": [0.0, 0.0, 0.0, 2.0, 2.0, 2.0], "weights": [1.0, 3.0, 1.0] }));
        }
        assert!(matches!(read(10, 1.5, true, [0.0; 3]), Err(Unread::Because(_))));
        let c = read(20, 0.75, true, [0.5; 3]).unwrap().unwrap();
        assert_eq!((c.primary, c.height), (Some(104), 5.0));
        assert_eq!(read(20, 0.75, true, [0.5, 0.5, 0.6]), Err(Unread::Tilted));
    }

    #[test]
    fn curves_above_the_plane_stand_in_a_sketch_of_their_height() {
        assert_eq!(level_of([1e-10, -1e-10].into_iter()), Some(0.0));
        assert_eq!(level_of([-4.2, -4.2].into_iter()), Some(-4.2));
        // 3e-9 cm is not in the plane: no tolerance beyond the plane's own
        assert_eq!(level_of([3e-9, 3e-9].into_iter()), Some(3e-9));
        assert_eq!(level_of([0.0, 3e-9].into_iter()), None);
        let raised = |id: u64, height: f64| Curve { height, ..lines(&[(id, [0.0, 0.0], [10.0, 0.0])]).curves.remove(0) };
        let levels = by_height(vec![raised(1, 5.0), raised(2, 0.0), raised(3, -42.0), raised(4, 5.0)]);
        let ids: Vec<(f64, Vec<u64>)> = levels.iter().map(|l| (l.0, l.1.iter().filter_map(|c| c.primary).collect())).collect();
        assert_eq!(ids, vec![(0.0, vec![2]), (-42.0, vec![3]), (5.0, vec![1, 4])]);
        // along the placement's z axis, here -y; the file's lengths are cm
        let mut m = IDENTITY;
        (m[5], m[6], m[7], m[9], m[10]) = (0.0, -1.0, -3.0, 1.0, 0.0);
        let up = lifted(Some(m), -42.0).unwrap();
        assert!((up[7] - 1.2).abs() < 1e-12 && up[3] == 0.0 && up[11] == 0.0);
        assert_eq!(lifted(None, 0.0), None);
        // a profile is looked for at the height that holds its curves, and one that names a
        // curve elsewhere says so
        let mut low = lines(&[(3, [0.0, 0.0], [10.0, 0.0])]);
        low.away = vec![(2, 0), (9, 0)];
        let mut sketch = lines(&[(2, [0.0, 0.0], [10.0, 0.0])]);
        sketch.away = vec![(3, 0), (9, 0)];
        sketch.others = vec![low];
        let (two, three, tilted, gone) = (record(2, true, 1, 1), record(3, true, 1, 1), record(9, true, 1, 1), record(7, true, 1, 1));
        assert!(sketch.holding(&[&gone, &three]).holds(3));
        assert!(sketch.holding(&[&gone, &two]).holds(2) && sketch.holding(&[&tilted]).holds(2));
        assert!(sketch.is_away(&three) && sketch.is_away(&tilted));
        assert!(!sketch.is_away(&two) && !sketch.is_away(&gone));
        assert!(sketch.others[0].is_away(&two) && !sketch.others[0].is_away(&three));
    }

    #[test]
    fn a_whole_ellipse_is_an_ellipse_and_a_piece_of_one_the_same_curve_as_a_spline() {
        let read = |numbers: [f64; 13]| {
            let (meta, bulk) = curve_streams(false, 0, &POINTS, &KNOTS, &[], numbers);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            curve(&design, 20)
        };
        // centre (10, 20) mm, the longer half-axis 6 mm along +y, the shorter 3.5 mm
        let c = read(WHOLE).unwrap().unwrap();
        assert_eq!((c.primary, c.elliptic), (Some(105), false));
        let (centre, major, minor) = c.ellipse.unwrap();
        assert!((centre[0] - 10.0).abs() < 1e-12 && (centre[1] - 20.0).abs() < 1e-12);
        assert!((major[0] - 10.0).abs() < 1e-12 && (major[1] - 26.0).abs() < 1e-12 && (minor - 3.5).abs() < 1e-12);
        let written = tables(&[c]);
        assert_eq!(written["curves"][0], json!({ "type": "ellipse", "c": 1, "m": 2, "r": 3.5, "id": "e1", "construction": false }));
        // the first half-axis the shorter one: the longer is the second
        let mut tall = WHOLE;
        (tall[9], tall[10]) = (0.35, 0.6);
        let (_, major, minor) = read(tall).unwrap().unwrap().ellipse.unwrap();
        assert!((major[0] - 4.0).abs() < 1e-12 && (major[1] - 20.0).abs() < 1e-12 && (minor - 3.5).abs() < 1e-12);
        // a piece from angle 0 to a quarter turn: from the end of the first half-axis to
        // the end of the second, as a spline of degree 2 with weights
        let mut quarter = WHOLE;
        quarter[12] = TAU / 4.0;
        let c = read(quarter).unwrap().unwrap();
        assert!(c.ellipse.is_none() && c.elliptic);
        let (a, b) = (c.piece.at(0.0), c.piece.at(1.0));
        assert!((a[0] - 10.0).abs() < 1e-9 && (a[1] - 26.0).abs() < 1e-9, "{a:?}");
        assert!((b[0] - 6.5).abs() < 1e-9 && (b[1] - 20.0).abs() < 1e-9, "{b:?}");
        let written = tables(&[c]);
        let s = &written["curves"][0];
        assert_eq!((s["type"].as_str(), s["degree"].as_u64()), (Some("spline"), Some(2)));
        assert!(s["nurbs"]["weights"].as_array().is_some_and(|w| !w.is_empty()));
        // the second half-axis to the right of the first: the piece still runs from its
        // start angle to its end angle
        let mut turned = quarter;
        (turned[6], turned[7]) = (1.0, 0.0);
        let c = read(turned).unwrap().unwrap();
        let (a, b) = (c.piece.at(0.0), c.piece.at(1.0));
        assert!((a[0] - 10.0).abs() < 1e-9 && (a[1] - 26.0).abs() < 1e-9, "{a:?}");
        assert!((b[0] - 13.5).abs() < 1e-9 && (b[1] - 20.0).abs() < 1e-9, "{b:?}");
        // out of the plane, axes that are not square, no radius
        let mut tilted = WHOLE;
        (tilted[4], tilted[5]) = (0.0, 1.0);
        assert_eq!(read(tilted).unwrap_err(), Unread::Tilted);
        let mut raised = WHOLE;
        raised[2] = -0.25;
        assert_eq!(read(raised).unwrap().unwrap().height, -2.5);
        let mut skew = WHOLE;
        (skew[6], skew[7]) = (-0.8, 0.6);
        assert_eq!(read(skew).unwrap_err(), Unread::Because("the ellipse 20 is not read".into()));
        let mut none = WHOLE;
        none[10] = 0.0;
        assert_eq!(read(none).unwrap_err(), Unread::Because("the ellipse 20 is not read".into()));
    }

    /// A sketch of lines: (id, from, to), mm.
    fn lines(lines: &[(u64, V2, V2)]) -> Sketch {
        let curves = lines.iter().map(|&(id, a, b)| Curve { object: 100 + id, primary: Some(id), secondary: None, piece: Piece::Line(a, b), ellipse: None, elliptic: false, height: 0.0 });
        Sketch { place: 0, origin: [0.0; 3], normal: [0.0, 0.0, 1.0], curves: curves.collect(), away: Vec::new(), others: Vec::new() }
    }

    fn record(primary: u64, along: bool, piece: usize, pieces: usize) -> Record {
        Record { primary, secondary: 0, along, piece, pieces }
    }

    /// The outline of the records, the profile naming no other curve.
    fn loop_of(records: &[Record], sketch: &Sketch) -> Result<Vec<Piece>, Refusal> {
        let newest = records.iter().map(|r| r.primary).max().unwrap_or(0);
        chained(records, true, newest, sketch, 1e-6)
    }

    const SQUARE: [(u64, V2, V2); 4] = [(1, [0.0, 0.0], [10.0, 0.0]), (2, [10.0, 0.0], [10.0, 10.0]), (3, [10.0, 10.0], [0.0, 10.0]), (4, [0.0, 10.0], [0.0, 0.0])];

    #[test]
    fn a_loop_with_curves_the_sketch_no_longer_holds_is_the_loop_the_others_close() {
        let sketch = lines(&SQUARE);
        let what = |sketch: &Sketch, records: &[Record]| {
            let refused = loop_of(records, sketch).unwrap_err();
            assert_eq!(refused.code, "profile-curve");
            refused.what
        };
        // a record of a curve that is gone beside a loop that closes: the loop
        let records = [record(1, true, 1, 1), record(2, true, 1, 1), record(9, false, 2, 3), record(3, true, 1, 1), record(4, true, 1, 1)];
        let pieces = loop_of(&records, &sketch).unwrap();
        assert_eq!(pieces.len(), 4);
        assert!(near(pieces[0].at(1.0), pieces[1].at(0.0), 1e-6) && near(pieces[3].at(1.0), pieces[0].at(0.0), 1e-6));
        // the curves that are gone were sides of the loop: the whole curves that close it
        let two = [record(1, true, 1, 1), record(7, true, 1, 1), record(3, true, 1, 1), record(9, true, 1, 1)];
        let pieces = loop_of(&two, &sketch).unwrap();
        assert_eq!(pieces.len(), 4);
        assert!(pieces.iter().any(|p| near(p.at(0.5), [10.0, 5.0], 1e-6)) && pieces.iter().any(|p| near(p.at(0.5), [0.0, 5.0], 1e-6)));
        let three = [record(1, true, 1, 1), record(2, true, 1, 1), record(3, true, 1, 1), record(9, true, 1, 1)];
        assert_eq!(loop_of(&three, &sketch).unwrap().len(), 4);
        // none closes it; two do, each another loop; the one that does runs against its
        // record: the loop all the same
        assert_eq!(what(&lines(&SQUARE[..3]), &three), "loop not closed by whole curves");
        let mut bowed = lines(&SQUARE);
        let piece = Piece::Arc { c: [0.0, 5.0], r: 5.0, from: std::f64::consts::FRAC_PI_2, sweep: std::f64::consts::PI };
        bowed.curves.push(Curve { object: 200, primary: Some(5), secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 });
        assert_eq!(what(&bowed, &three), "loop closed in several ways");
        let against = [record(1, true, 1, 1), record(2, true, 1, 1), record(3, true, 1, 1), record(9, false, 1, 1)];
        assert_eq!(loop_of(&against, &sketch).unwrap().len(), 4);
        // a curve that is gone and was cut, or cut another: nothing stands in for it
        let crossed = lines(&[(1, [0.0, 0.0], [10.0, 0.0]), (2, [10.0, 0.0], [10.0, 15.0]), (3, [15.0, 10.0], [-5.0, 10.0]), (4, [0.0, 15.0], [0.0, 0.0])]);
        let was_cut = [record(1, true, 1, 1), record(2, true, 1, 2), record(8, true, 2, 3), record(4, true, 2, 2)];
        assert_eq!(what(&crossed, &was_cut), "loop not closed by whole curves");
        // the curves left close a loop, but are not cut as their records say: that loop
        let cut = [record(1, true, 1, 2), record(2, true, 1, 1), record(3, true, 1, 1), record(4, true, 1, 1), record(9, true, 1, 1)];
        assert_eq!(loop_of(&cut, &sketch).unwrap().len(), 4);
        // no curve of the loop is left
        assert_eq!(what(&sketch, &[record(6, true, 1, 1), record(7, true, 1, 1)]), "no curve of a loop left");
        // every curve there: as before
        assert_eq!(loop_of(&[record(1, true, 1, 1), record(2, true, 1, 1), record(3, true, 1, 1), record(4, true, 1, 1)], &sketch).unwrap().len(), 4);
        assert_eq!(loop_of(&three[..3], &lines(&SQUARE[..3])).unwrap_err().code, "profile-open");
    }

    #[test]
    fn a_loop_the_sketch_was_changed_under_is_the_one_loop_its_curves_close() {
        let ends = |pieces: &[Piece]| pieces.iter().enumerate().all(|(n, p)| near(p.at(1.0), pieces[(n + 1) % pieces.len()].at(0.0), 1e-6));
        // corners cut off after the profile was made: the lines it names no longer meet,
        // the two new lines it does not name close them
        const CUT: [(u64, V2, V2); 7] = [
            (1, [1.0, 0.0], [9.0, 0.0]),
            (2, [10.0, 1.0], [10.0, 10.0]),
            (3, [10.0, 10.0], [0.0, 10.0]),
            (4, [0.0, 10.0], [0.0, 1.0]),
            (5, [9.0, 0.0], [10.0, 1.0]),
            (6, [0.0, 1.0], [1.0, 0.0]),
            (7, [20.0, 0.0], [30.0, 0.0]),
        ];
        let cut = lines(&CUT);
        let four = [record(1, true, 1, 1), record(2, true, 1, 1), record(3, true, 1, 1), record(4, true, 1, 1)];
        let pieces = loop_of(&four, &cut).unwrap();
        assert!(pieces.len() == 6 && ends(&pieces));
        // without one of the new lines nothing closes it: refused as before
        let mut open = lines(&CUT);
        open.curves.remove(5);
        assert_eq!(loop_of(&four, &open).unwrap_err().code, "profile-open");
        // a side that was one line is three now: the fewest curves that close the loop
        let stepped = lines(&[
            (1, [0.0, 0.0], [10.0, 0.0]),
            (2, [10.0, 0.0], [10.0, 10.0]),
            (3, [10.0, 10.0], [0.0, 10.0]),
            (5, [0.0, 10.0], [0.0, 6.0]),
            (6, [0.0, 6.0], [0.0, 4.0]),
            (7, [0.0, 4.0], [0.0, 0.0]),
        ]);
        let gone = [record(1, true, 1, 1), record(2, true, 1, 1), record(3, true, 1, 1), record(4, true, 1, 1)];
        let pieces = loop_of(&gone, &stepped).unwrap();
        assert!(pieces.len() == 6 && ends(&pieces));
        // a record that says two pieces of a curve nothing cuts any more: the whole curve
        let said = [record(1, true, 1, 1), record(2, true, 2, 2), record(3, true, 1, 1), record(4, true, 1, 1)];
        let pieces = loop_of(&said, &lines(&SQUARE)).unwrap();
        assert!(pieces.len() == 4 && ends(&pieces));
        // a record that says a whole curve which is cut in two now: the part that closes
        let longer = lines(&[(1, [0.0, 0.0], [10.0, 0.0]), (2, [10.0, -5.0], [10.0, 10.0]), (3, [10.0, 10.0], [0.0, 10.0]), (4, [0.0, 10.0], [0.0, 0.0])]);
        let pieces = loop_of(&four, &longer).unwrap();
        assert!(pieces.len() == 4 && ends(&pieces) && pieces.iter().any(|p| near(p.at(0.0), [10.0, 0.0], 1e-6) && near(p.at(1.0), [10.0, 10.0], 1e-6)));
        // two ways of as few curves: refused as before
        let mut two = lines(&CUT);
        two.curves.push(Curve { object: 300, primary: Some(8), secondary: None, piece: Piece::Arc { c: [0.0, 0.0], r: 1.0, from: 0.0, sweep: std::f64::consts::FRAC_PI_2 }, ellipse: None, elliptic: false, height: 0.0 });
        assert_eq!(loop_of(&four, &two).unwrap_err().code, "profile-open");
    }

    #[test]
    fn a_face_deletion_says_the_bodies_it_made_and_its_holder() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let read = |lead: &[u8], lists: &[&[u64]], tail: [u8; 3]| {
            let mut fields = lead.to_vec();
            for list in lists {
                fields.extend((list.len() as u32).to_le_bytes());
                list.iter().for_each(|id| fields.extend(plain(*id, v)));
            }
            fields.extend(s16("0f3ad1c4-7f0e-4d0c-9f1c-2b8a5c6d7e8f"));
            fields.extend(tail);
            let classes = [DELETE_FACE, PROFILE, BODY_RECORD].map(|g| format!("{g}-0000-0000-0000-000000000000"));
            let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
            let (meta, bulk) = streams(v, &[object(0, 10, fields), object(1, 30, vec![0, 0]), object(2, 40, vec![0, 0])], &[]);
            let meta = structure::meta(&meta).unwrap();
            let design = Design::new(&meta, &bulk).unwrap();
            delete_face_record(&design, 10)
        };
        // three lists or four, the second byte 0 or 1 with a zero behind it
        assert_eq!(read(&[0, 0], &[&[], &[], &[30]], [0; 3]), Some((vec![], Some(30))));
        assert_eq!(read(&[0, 1, 0, 0, 0, 0], &[&[], &[], &[], &[30]], [0; 3]), Some((vec![], Some(30))));
        assert_eq!(read(&[0, 0], &[&[], &[40], &[], &[30]], [0; 3]), Some((vec![40], Some(30))));
        assert_eq!(read(&[0, 0], &[&[], &[], &[]], [0; 3]), Some((vec![], None)));
        // a first byte or a number not seen, a first or a third list that is not empty, a
        // holder or a body of another class, two holders, other bytes behind the GUID
        assert_eq!(read(&[1, 0], &[&[], &[], &[30]], [0; 3]), None);
        assert_eq!(read(&[0, 1, 1, 0, 0, 0], &[&[], &[], &[30]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[40], &[], &[30]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[], &[], &[40], &[30]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[], &[], &[40]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[], &[30], &[30]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[], &[], &[30, 30]], [0; 3]), None);
        assert_eq!(read(&[0, 0], &[&[], &[], &[30]], [0, 1, 0]), None);
        assert_eq!(read(&[0, 0], &[&[], &[30]], [0; 3]), None);
    }

    #[test]
    fn a_face_deletion_is_written_with_its_faces_and_its_body() {
        let written = |body: Option<&str>| {
            let h = History { features: vec![Feature::Delete { name: "DeleteFace1".into(), body: body.map(Into::into), faces: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]] }], ..History::default() };
            h.written(7, 2)[0].clone()
        };
        assert_eq!(written(None), json!({ "type": "delete_face", "id": 7, "name": "DeleteFace1", "faces": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], "grow": true, "component": 2 }));
        assert_eq!(written(Some("Body1")), json!({ "type": "delete_face", "id": 7, "name": "DeleteFace1", "faces": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], "grow": true, "component": 2, "body": "Body1" }));
    }

    #[test]
    fn a_draft_says_its_flip_its_sides_its_angle_and_its_holders() {
        use crate::structure::tests::{plain, s16, streams};
        let v = 8;
        let read = |version: u32, lead: &[u8], said: [u8; 2], sides: u32, items: [u64; 2], holders: [u64; 2], tail: [u8; 3]| {
            let late = version == 5;
            let mut fields = lead.to_vec();
            if late {
                fields.extend([3u32.to_le_bytes(), 1u32.to_le_bytes()].concat());
            }
            fields.extend(said);
            fields.extend(sides.to_le_bytes());
            items.iter().for_each(|id| fields.extend(plain(*id, v)));
            fields.extend([0.25f64.to_le_bytes(), 0.5f64.to_le_bytes()].concat());
            fields.extend(vec![0; if late { 2 } else { 1 }]);
            fields.extend(plain(holders[0], v));
            fields.extend(vec![0; usize::from(late)]);
            fields.extend(1u32.to_le_bytes());
            fields.extend(plain(holders[1], v));
            fields.extend(s16("0f3ad1c4-7f0e-4d0c-9f1c-2b8a5c6d7e8f"));
            fields.extend(tail);
            let classes = [DRAFT, ITEM, PROFILE].map(|g| format!("{g}-0000-0000-0000-000000000000"));
            let object = |c: usize, id: u64, fields: Vec<u8>| (classes[c].as_str(), id, "", fields);
            let (meta, bulk) = streams(v, &[object(0, 10, fields), object(1, 20, vec![0, 0]), object(1, 21, vec![0, 0]), object(2, 30, vec![0, 0]), object(2, 31, vec![0, 0])], &[]);
            let meta = structure::meta(&meta).unwrap();
            let mut design = Design::new(&meta, &bulk).unwrap();
            design.class.get_mut(&10).unwrap().1 = version;
            draft_record(&design, 10)
        };
        let draft = |flip, sides| Some(DraftRecord { flip, sides, angle: 20, plane: 30, faces: 31 });
        // the two versions, the second byte 0 or 1 with a zero behind it, the flip, two sides
        assert_eq!(read(2, &[0, 0], [0, 1], 1, [20, 21], [30, 31], [0; 3]), draft(false, 1));
        assert_eq!(read(5, &[0, 1, 0, 0, 0, 0], [1, 1], 1, [20, 21], [30, 31], [0; 3]), draft(true, 1));
        assert_eq!(read(5, &[0, 0], [0, 0], 3, [20, 21], [30, 31], [0; 3]), draft(false, 3));
        // another version, a first byte, a flip or a byte behind it not seen, an angle or a
        // holder of another class, other bytes behind the GUID
        assert_eq!(read(3, &[0, 0], [0, 1], 1, [20, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(2, &[1, 0], [0, 1], 1, [20, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(2, &[0, 1, 1, 0, 0, 0], [0, 1], 1, [20, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(2, &[0, 0], [2, 1], 1, [20, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(2, &[0, 0], [0, 2], 1, [20, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(5, &[0, 0], [0, 1], 1, [30, 21], [30, 31], [0; 3]), None);
        assert_eq!(read(5, &[0, 0], [0, 1], 1, [20, 31], [30, 31], [0; 3]), None);
        assert_eq!(read(5, &[0, 0], [0, 1], 1, [20, 21], [20, 31], [0; 3]), None);
        assert_eq!(read(5, &[0, 0], [0, 1], 1, [20, 21], [30, 21], [0; 3]), None);
        assert_eq!(read(2, &[0, 0], [0, 1], 1, [20, 21], [30, 31], [0, 0, 1]), None);
    }

    #[test]
    fn a_drafted_face_is_turned_toward_the_planes_normal_laid_into_it() {
        let up = [0.0, 0.0, 1.0];
        let wall = |normal: [f64; 3], forward| turned_face(Surface::Plane { origin: [5.0, 0.0, 0.0], normal, u: [0.0, 1.0, 0.0] }, forward, vec![]);
        let round = |axis: [f64; 3], ratio: f64, sine: f64| turned_face(Surface::Cone { centre: [0.0; 3], axis, major: [1.0, 0.0, 0.0], radius: 5.0, ratio, sine, cosine: (1.0 - sine * sine).sqrt() }, true, vec![]);
        let one = |face: &StoredFace, at: [f64; 3], m: [f64; 3]| pulls(&[face], &[at], m).map(|found| found[0]);
        let near = |found: Result<([f64; 3], [f64; 3]), (&'static str, &'static str)>, at: [f64; 3], pull: [f64; 3]| found.is_ok_and(|(a, p)| a == at && (0..3).all(|k| (p[k] - pull[k]).abs() < 1e-9));
        // a wall that stands on the plane: the plane's normal, whichever side of the wall is
        // outward and whichever way the normal looks
        for forward in [true, false] {
            assert!(near(one(&wall([1.0, 0.0, 0.0], forward), [5.0, 2.0, 3.0], up), [5.0, 2.0, 3.0], up));
            assert!(near(one(&wall([1.0, 0.0, 0.0], forward), [5.0, 2.0, 3.0], [0.0, 0.0, -1.0]), [5.0, 2.0, 3.0], [0.0, 0.0, -1.0]));
        }
        // a wall that leans: the normal laid into it
        let (s, c) = 0.2f64.sin_cos();
        assert!(near(one(&wall([c, 0.0, s], true), [5.0, 2.0, 0.0], up), [5.0, 2.0, 0.0], [-s, 0.0, c]));
        // a face along the plane has no such direction
        assert_eq!(one(&wall(up, true), [5.0, 2.0, 0.0], up).unwrap_err().0, "face along the plane");
        // a round cylinder or cone along the normal: the normal; across it, or oval: refused
        assert!(near(one(&round(up, 1.0, 0.0), [5.0, 0.0, 2.0], [0.0, 0.0, -1.0]), [5.0, 0.0, 2.0], [0.0, 0.0, -1.0]));
        assert!(near(one(&round(up, 1.0, 0.6), [5.0, 0.0, 0.0], up), [5.0, 0.0, 0.0], up));
        assert_eq!(one(&round(up, 1.0, 0.0), [5.0, 0.0, 2.0], [0.0, 1.0, 0.0]).unwrap_err().0, "axis not along the plane's normal");
        assert_eq!(one(&round(up, 0.5, 0.0), [5.0, 0.0, 2.0], up).unwrap_err().0, "face neither plane, cylinder nor cone");
        // a point on no face, and one on two faces that are turned two ways
        assert_eq!(one(&wall([1.0, 0.0, 0.0], true), [4.0, 2.0, 3.0], up).unwrap_err().0, "face not found again");
        let (upright, leaning) = (wall([1.0, 0.0, 0.0], true), wall([c, 0.0, s], true));
        assert_eq!(pulls(&[&upright, &leaning], &[[5.0, 2.0, 0.0]], up).unwrap_err().0, "face told two ways");
        assert!(pulls(&[&upright, &upright], &[[5.0, 2.0, 0.0], [5.0, -1.0, 4.0]], up).is_ok_and(|found| found.len() == 2));
    }

    #[test]
    fn a_draft_is_written_with_its_faces_its_angle_its_plane_and_its_pull() {
        let written = |body: Option<&str>| {
            let neutral = [[0.0, 0.0, 2.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
            let h = History { features: vec![Feature::Draft { name: "Draft1".into(), body: body.map(Into::into), faces: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], angle: "-d7".into(), neutral, pull: [0.0, 0.0, 1.0] }], ..History::default() };
            h.written(7, 2)[0].clone()
        };
        let plane = json!({ "type": "custom", "plane": { "origin": [0.0, 0.0, 2.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0] } });
        assert_eq!(written(None), json!({ "type": "draft", "id": 7, "name": "Draft1", "faces": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], "angle": "-d7", "neutral": plane, "pull": [0.0, 0.0, 1.0], "component": 2 }));
        assert_eq!(written(Some("Body1")), json!({ "type": "draft", "id": 7, "name": "Draft1", "faces": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], "angle": "-d7", "neutral": plane, "pull": [0.0, 0.0, 1.0], "component": 2, "body": "Body1" }));
    }

    /// A face that stands alone on `surface`, its borders `borders` each with its points in
    /// the direction of its loop and its middle half way along them.
    fn turned_face(surface: Surface, forward: bool, borders: Vec<Vec<[f64; 3]>>) -> StoredFace {
        let middles = borders.iter().map(|path| path[path.len() / 2]).collect();
        StoredFace { face: TaggedFace { tags: vec![], surface: Some(surface) }, forward, alone: Some(vec![]), around: None, borders: Some(middles), outline: Some(borders), record: None }
    }

    /// The circle of radius `radius` about the z axis at the height `z`, from the angle 0
    /// counter-clockwise seen from above, or clockwise.
    fn ring(radius: f64, z: f64, clockwise: bool) -> Vec<[f64; 3]> {
        let side = if clockwise { -1.0 } else { 1.0 };
        (0..=64).map(|k| f64::from(k) * TAU / 64.0).map(|a| [radius * a.cos(), side * radius * a.sin(), z]).collect()
    }

    fn close(found: Result<[f64; 3], (&'static str, &'static str)>, wanted: [f64; 3]) -> bool {
        found.is_ok_and(|p| (0..3).all(|k| (p[k] - wanted[k]).abs() < 1e-9))
    }

    #[test]
    fn a_point_on_a_torus_lies_on_the_side_its_loops_have_on_their_left() {
        let torus = |outward| Surface::Torus { centre: [0.0; 3], axis: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0], major: 10.0, minor: 2.0, outward };
        let root = 2f64.sqrt();
        // the quarter of the tube between its outer equator and its top, seen from outside
        let quarter = turned_face(torus(true), true, vec![ring(12.0, 0.0, false), ring(10.0, 2.0, true)]);
        assert!(close(curved_point(&quarter), [-(10.0 + root), 0.0, root]));
        assert!(close(deleted_point(&quarter), [-(10.0 + root), 0.0, root]));
        // the loops the other way round: the three quarters beside it
        let rest = turned_face(torus(true), true, vec![ring(12.0, 0.0, true), ring(10.0, 2.0, false)]);
        assert!(close(curved_point(&rest), [-(10.0 - root), 0.0, -root]));
        // and so with the normal to the other side, by the surface or by the face
        for (outward, forward) in [(false, true), (true, false)] {
            let inner = turned_face(torus(outward), forward, vec![ring(12.0, 0.0, false), ring(10.0, 2.0, true)]);
            assert!(close(curved_point(&inner), [-(10.0 - root), 0.0, -root]));
        }
        assert!(close(curved_point(&turned_face(torus(false), false, vec![ring(12.0, 0.0, false), ring(10.0, 2.0, true)])), [-(10.0 + root), 0.0, root]));
        // a torus that cuts itself, a border that is not read, no border
        let apple = Surface::Torus { centre: [0.0; 3], axis: [0.0, 0.0, 1.0], u: [1.0, 0.0, 0.0], major: 1.0, minor: 2.0, outward: true };
        assert_eq!(curved_point(&turned_face(apple, true, vec![ring(3.0, 0.0, false)])).unwrap_err().0, "face on a surface of another form");
        assert_eq!(curved_point(&StoredFace { borders: None, outline: None, ..quarter.clone() }).unwrap_err().0, "face with an edge not read");
        assert_eq!(curved_point(&turned_face(torus(true), true, vec![])).unwrap_err().0, "face without edges");
        // a border off the surface
        assert_eq!(curved_point(&turned_face(torus(true), true, vec![ring(12.0, 0.0, false), ring(10.0, 2.5, true)])).unwrap_err().0, "no point found on the face");
    }

    #[test]
    fn a_point_on_a_cylinder_a_cone_and_a_sphere_of_any_outline() {
        let up = [0.0, 0.0, 1.0];
        let cylinder = Surface::Cone { centre: [0.0; 3], axis: up, major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 1.0, sine: 0.0, cosine: 1.0 };
        // half a turn between z = 0 and z = 10: two arcs and two lines, counter-clockwise seen from outside
        let arc = |z: f64, back: bool| -> Vec<[f64; 3]> {
            let mut points: Vec<[f64; 3]> = (0..=32).map(|k| f64::from(k) * PI / 32.0).map(|a| [5.0 * a.cos(), 5.0 * a.sin(), z]).collect();
            if back {
                points.reverse();
            }
            points
        };
        let half = |turned: bool| {
            let mut borders = vec![arc(0.0, false), vec![[-5.0, 0.0, 0.0], [-5.0, 0.0, 10.0]], arc(10.0, true), vec![[5.0, 0.0, 10.0], [5.0, 0.0, 0.0]]];
            if turned {
                borders.iter_mut().for_each(|b| b.reverse());
            }
            let mut face = turned_face(cylinder.clone(), true, borders);
            face.borders = Some(vec![[0.0, 5.0, 0.0], [-5.0, 0.0, 5.0], [0.0, 5.0, 10.0], [5.0, 0.0, 5.0]]);
            face
        };
        assert!(close(curved_point(&half(false)), [0.0, 5.0, 5.0]));
        // loops that say the face is the rest of the cylinder: no point there has an odd
        // number of borders above it
        assert_eq!(curved_point(&half(true)).unwrap_err().0, "no point found on the face");
        // a cone with its tip at z = 10 above its base circle: half way up
        let root = 5f64.sqrt();
        let cone = Surface::Cone { centre: [0.0; 3], axis: up, major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 1.0, sine: -1.0 / root, cosine: 2.0 / root };
        assert!(close(curved_point(&turned_face(cone.clone(), true, vec![ring(5.0, 0.0, false)])), [-2.5, 0.0, 5.0]));
        assert!(close(deleted_point(&turned_face(cone.clone(), true, vec![ring(5.0, 0.0, false)])), [-2.5, 0.0, 5.0]));
        assert_eq!(curved_point(&turned_face(cone, true, vec![ring(5.0, 0.0, true)])).unwrap_err().0, "no point found on the face");
        let oval = Surface::Cone { centre: [0.0; 3], axis: up, major: [1.0, 0.0, 0.0], radius: 5.0, ratio: 0.5, sine: 0.0, cosine: 1.0 };
        assert_eq!(deleted_point(&turned_face(oval, true, vec![ring(5.0, 0.0, false)])).unwrap_err().0, "face on a surface of another form");
        // a sphere cut at 30 degrees above its equator: the cap up to the pole, or the rest
        let sphere = Surface::Sphere { centre: [0.0; 3], pole: up, u: [1.0, 0.0, 0.0], radius: 5.0, outward: true };
        let (far, high) = (5.0 * (PI / 6.0).cos(), 2.5);
        assert!(close(curved_point(&turned_face(sphere.clone(), true, vec![ring(far, high, false)])), [-2.5, 0.0, far]));
        assert!(close(curved_point(&turned_face(sphere, true, vec![ring(far, high, true)])), [-far, 0.0, -2.5]));
        // a face without a surface
        let mut bare = half(false);
        bare.face.surface = None;
        assert_eq!(deleted_point(&bare).unwrap_err().0, "face on a surface not read");
    }

    #[test]
    fn the_points_along_a_border_run_as_its_loop_does() {
        let path = vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        let borders = || HashMap::from([(1, Border::At(path[1], path.clone())), (2, Border::At(path[1], path.clone())), (3, Border::Inner), (4, Border::At(path[1], path.clone()))]);
        let found = along_loops(borders(), &HashMap::from([(1, false), (2, true)]));
        let back: Vec<[f64; 3]> = path.iter().rev().copied().collect();
        // with the edge, against it, an edge inside the face, a sense that is not told
        assert_eq!(found, HashMap::from([(1, Border::At(path[1], path.clone())), (2, Border::At(path[1], back)), (3, Border::Inner)]));
    }

    /// A sweep 10 of the class version `class` (its items 40 to 45; the holder 12 of its
    /// path, 13 of its profile, 14 of a guide rail when `rail`). The holder 12 lists the
    /// selections 22 and 23, of the curves 109 and 107 of the sketch 80; the holder 15 a
    /// selection 26 of an edge, 16 a selection 24 whose pick is none of a sketch.
    fn sweep_streams(class: u32, operation: u32, flags: [u8; 3], kind: u32, rail: bool) -> (Vec<u8>, Vec<u8>) {
        use crate::structure::tests::{plain, s16, streams};
        let version = 8;
        let null = || vec![0u8];
        let mut sweep = vec![0, 1];
        sweep.extend(0u32.to_le_bytes());
        sweep.extend(operation.to_le_bytes());
        sweep.push(flags[0]);
        if class == 6 {
            sweep.extend(3u32.to_le_bytes());
        }
        sweep.extend(&flags[1..]);
        sweep.extend([1, 1, 1]);
        [0.0f64, 0.0, 1.0].iter().for_each(|x| sweep.extend(x.to_le_bytes()));
        (40..44).for_each(|item| sweep.extend(plain(item, version)));
        sweep.extend(null());
        sweep.extend(plain(12, version));
        sweep.extend(if rail { plain(14, version) } else { null() });
        sweep.extend(plain(60, version));
        (44..46).for_each(|item| sweep.extend(plain(item, version)));
        sweep.extend(kind.to_le_bytes());
        sweep.extend(1u32.to_le_bytes());
        sweep.extend(plain(13, version));
        sweep.extend([0; 12]);
        let holder = |selections: &[u64]| {
            let mut out = vec![0, 0];
            out.extend((selections.len() as u32).to_le_bytes());
            selections.iter().for_each(|s| out.extend(plain(*s, version)));
            out
        };
        let selection = |pick: u64| {
            let mut out = vec![0, 0];
            out.extend(plain(pick, version));
            out.extend(1u32.to_le_bytes());
            out.extend(s16("$"));
            out.extend(s16("16807969-3cff-4d1e-9174-7c3197499133"));
            for v in [2u32, 0, 1] {
                out.extend(v.to_le_bytes());
            }
            out.extend(plain(50, version));
            out
        };
        // a pick of 45 bytes, 19 of them its header
        let pick = |number: u64| [vec![0; 10], 80u64.to_le_bytes().to_vec(), number.to_le_bytes().to_vec()].concat();
        let (meta, bulk) = streams(
            version,
            &[
                ("FCBB1707-0000-0000-0000-000000000000", 10, "", sweep),
                ("2CA5A1CD-0000-0000-0000-000000000000", 12, "", holder(&[22, 23])),
                ("2CA5A1CD-0000-0000-0000-000000000000", 13, "", holder(&[])),
                ("2CA5A1CD-0000-0000-0000-000000000000", 14, "", holder(&[])),
                ("2CA5A1CD-0000-0000-0000-000000000000", 15, "", holder(&[22, 26])),
                ("2CA5A1CD-0000-0000-0000-000000000000", 16, "", holder(&[24])),
                ("5A1BF548-0000-0000-0000-000000000000", 22, "", selection(38)),
                ("5A1BF548-0000-0000-0000-000000000000", 23, "", selection(39)),
                ("5A1BF548-0000-0000-0000-000000000000", 24, "", selection(37)),
                ("5662F619-0000-0000-0000-000000000000", 26, "", vec![0, 0]),
                ("E2CEFD18-0000-0000-0000-000000000000", 37, "", vec![0, 0]),
                ("E2CEFD18-0000-0000-0000-000000000000", 38, "", pick(109)),
                ("E2CEFD18-0000-0000-0000-000000000000", 39, "", pick(107)),
                ("D91D429C-0000-0000-0000-000000000000", 40, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 41, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 42, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 43, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 44, "", vec![0, 0]),
                ("D91D429C-0000-0000-0000-000000000000", 45, "", vec![0, 0]),
                ("50AEE8B4-0000-0000-0000-000000000000", 50, "", vec![0, 0]),
                ("B3E4AB56-0000-0000-0000-000000000000", 60, "", vec![0, 0]),
            ],
            &[],
        );
        // the class table's version of the sweep's class: behind its GUID and an empty name
        let mut meta = meta;
        let name = b"fcbb1707-0000-0000-0000-000000000000";
        let at = meta.windows(name.len()).position(|w| w == name).unwrap() + name.len() + 4;
        meta[at..at + 4].copy_from_slice(&class.to_le_bytes());
        (meta, bulk)
    }

    #[test]
    fn a_sweep_gives_its_operation_its_flags_its_items_its_path_and_its_profile() {
        let read = |class, operation, flags, kind, rail| {
            let (meta, bulk) = sweep_streams(class, operation, flags, kind, rail);
            let meta = structure::meta(&meta).unwrap();
            sweep_header(&Design::new(&meta, &bulk).unwrap(), 10).map(|h| (h.operation, h.flags, h.solid, [h.against, h.along], h.others, [h.surface, h.path, h.rail], h.kind, h.profiles))
        };
        let items = [Some(41), Some(43), Some(44), Some(45)];
        assert_eq!(read(5, 4, [1, 0, 0], 2, false), Some((4, [1, 0, 0], [1, 1, 1], [Some(40), Some(42)], items, [None, Some(12), None], 2, vec![13])));
        // class version 6 holds one number more, between the flags
        assert_eq!(read(6, 2, [0, 0, 0], 1, false), Some((2, [0, 0, 0], [1, 1, 1], [Some(40), Some(42)], items, [None, Some(12), None], 1, vec![13])));
        // a guide rail, and the kind that goes with it
        assert_eq!(read(6, 1, [1, 0, 0], 3, true).map(|h| (h.5, h.6)), Some(([None, Some(12), Some(14)], 3)));
        // another class version is not read, nor what is no sweep
        assert_eq!(read(7, 4, [1, 0, 0], 2, false), None);
        let (meta, bulk) = sweep_streams(5, 4, [1, 0, 0], 2, false);
        let meta = structure::meta(&meta).unwrap();
        assert!(sweep_header(&Design::new(&meta, &bulk).unwrap(), 12).is_none());
    }

    #[test]
    fn a_path_is_the_curves_its_holder_lists_in_the_files_order() {
        let (meta, bulk) = sweep_streams(5, 4, [1, 0, 0], 2, false);
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        assert_eq!(path_picks(&design, 12), Ok(vec![(80, 109), (80, 107)]));
        // edges of a body, a pick that is no curve of a sketch, an empty list
        assert_eq!(path_picks(&design, 15).map_err(|e| e.0), Err("edges of a body"));
        assert_eq!(path_picks(&design, 16).map_err(|e| e.0), Err("no sketch curve"));
        assert_eq!(path_picks(&design, 13).map_err(|e| e.0), Err("path not read"));
    }

    #[test]
    fn a_sweep_runs_its_whole_path_or_is_refused() {
        // one way, the whole of an open path the profile is at an end of
        assert_eq!(whole_path(1.0, 0.0, false, true), Ok(()));
        assert_eq!(whole_path(0.0, 1.0, false, true), Ok(()));
        assert_eq!(whole_path(0.0, 1.0, false, false), Err("one way from a profile that is at no end of the path"));
        // the forms no stored solid has shown yet
        assert_eq!(whole_path(1.0, 1.0, false, true), Err("both ways"));
        assert_eq!(whole_path(0.0, 1.0, true, false), Err("a closed path"));
        // a part of the path, whatever the path
        assert_eq!(whole_path(0.0, 0.5, true, true), Err("a part of the path"));
        assert_eq!(whole_path(0.75, 0.75, true, true), Err("a part of the path"));
        assert_eq!(whole_path(0.0, 1.03, false, true), Err("a part of the path"));
        assert_eq!(whole_path(0.0, 0.0, true, true), Err("a part of the path"));
    }

    #[test]
    fn a_path_ends_where_one_curve_ends_and_no_other() {
        let curve = |piece| Curve { object: 1, primary: None, secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 };
        let line = |a, b| curve(Piece::Line(a, b));
        let quarter = curve(Piece::Arc { c: [10.0, 5.0], r: 5.0, from: -std::f64::consts::FRAC_PI_2, sweep: std::f64::consts::FRAC_PI_2 });
        let (a, b, c) = (line([0.0, 0.0], [10.0, 0.0]), quarter, line([15.0, 20.0], [15.0, 5.0]));
        // a line, an arc and a line, in any order and whichever way each runs
        let ends = open_ends(&[&c, &a, &b]);
        assert_eq!(ends.len(), 2);
        assert!(ends.iter().any(|p| near(*p, [0.0, 0.0], 1e-9)) && ends.iter().any(|p| near(*p, [15.0, 20.0], 1e-9)));
        // a closed path has none: four lines, a circle
        let square = [line([0.0, 0.0], [4.0, 0.0]), line([4.0, 0.0], [4.0, 4.0]), line([0.0, 4.0], [4.0, 4.0]), line([0.0, 4.0], [0.0, 0.0])];
        assert!(open_ends(&square.iter().collect::<Vec<_>>()).is_empty());
        let circle = curve(Piece::Arc { c: [0.0, 0.0], r: 3.0, from: 0.0, sweep: TAU });
        assert!(open_ends(&[&circle]).is_empty());
    }

    #[test]
    fn a_paths_curves_have_the_ids_of_the_written_sketch() {
        let curve = |piece| Curve { object: 1, primary: None, secondary: None, piece, ellipse: None, elliptic: false, height: 0.0 };
        let arc = |sweep| curve(Piece::Arc { c: [0.0, 0.0], r: 2.0, from: 0.0, sweep });
        let curves = [curve(Piece::Line([0.0, 0.0], [2.0, 0.0])), arc(1.0), arc(TAU), curve(Piece::Line([2.0, 0.0], [2.0, 5.0])), arc(-2.0)];
        let sketch = Feature::Sketch { name: "Sketch1".into(), plane: None, sketch: tables(&curves) };
        assert_eq!(curve_ids(&sketch), ["l1", "a1", "c1", "l2", "a2"]);
    }

    #[test]
    fn a_sweep_is_written_with_its_two_sketches_and_its_path() {
        let sweep = |operation, bodies: Vec<String>| Feature::Sweep {
            name: "Sweep1".into(), sketches: [1, 0], points: vec![[1.0, 2.0]], path: vec!["l2".into(), "a1".into()], operation, bodies,
        };
        let h = History { features: vec![sweep("new_body", vec!["Body 3".into()]), sweep("join", vec!["Body 3".into()]), sweep("join", vec![])], ..History::default() };
        let written = h.written(4, 2);
        assert_eq!(
            written[0],
            json!({
                "type": "sweep", "id": 4, "name": "Sweep1", "sketch": 5, "profiles": { "type": "points", "points": [[1.0, 2.0]] },
                "path_sketch": 4, "path": ["l2", "a1"], "operation": "new_body", "component": 2, "body_names": ["Body 3"],
            })
        );
        // the bodies a join acts on
        assert_eq!((&written[1]["participants"], written[1].get("body_names")), (&json!(["Body 3"]), None));
        assert_eq!(written[2].get("participants"), None);
    }

    /// `tests/fixtures/fusion/Plant Platform.f3d`: its model blob keeps edges that bound no
    /// face among its first records; each is read with its ends.
    #[test]
    fn the_edges_a_model_blob_keeps_alone_are_read() {
        let path = format!("{}/../../tests/fixtures/fusion/Plant Platform.f3d", env!("CARGO_MANIFEST_DIR"));
        let KeptAlone { edges, vertices } = stored_alone(&std::fs::read(path).unwrap());
        // the vertices are had by their own records, an edge's ends among them
        assert!(edges.values().all(|e| [e.ends.0, e.ends.1].iter().all(|end| vertices.values().any(|v| v == end))));
        assert!(vertices.keys().all(|k| !edges.contains_key(k)));
        let mut records: Vec<usize> = edges.keys().map(|k| k.1).collect();
        records.sort();
        assert_eq!(records, vec![17, 18, 19, 20, 21, 22]);
        for edge in edges.values() {
            let (a, b) = edge.ends;
            let long = dot([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| b[k] - a[k])).sqrt();
            match (&edge.curve, edge.range) {
                // a line through both ends
                (EdgeCurve::Line { origin, direction }, None) => {
                    let off = cross([0, 1, 2].map(|k| a[k] - origin[k]), *direction);
                    assert!(dot(off, off).sqrt() < 1e-6 && (dot([0, 1, 2].map(|k| b[k] - a[k]), *direction).abs() - long).abs() < 1e-6);
                }
                (_, range) => assert!(range.is_some_and(|(from, to)| from != to) && long > 0.0),
            }
        }
    }

    /// The path of `8-2 Sample File.f3d` (FORMAT.md "Sweep", "Edges of a body"): an arc of
    /// 50 mm about the Y axis, the profile's plane x = 0 through its middle, 0.75 each way.
    #[test]
    fn a_sweep_along_an_edge_runs_the_same_share_of_each_half_of_its_arc() {
        let circle = |ratio: f64| EdgeCurve::Ellipse { centre: [0.0, -12.5, 0.0], normal: [0.0, -1.0, 0.0], major: [1.0, 0.0, 0.0], radius: 50.0, ratio };
        let start = 0.304692654;
        let arc = |from: f64, to: f64| LoneEdge { curve: circle(1.0), range: Some((from, to)), ends: ([0.0; 3], [0.0; 3]) };
        let edge = arc(start, PI - start);
        let x = [1.0, 0.0, 0.0];
        let (plane, radius, from, turn) = edge_run(&edge, [0.0; 3], x, 0.75, 0.75).unwrap();
        assert_eq!((plane, radius), ([[0.0, -12.5, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], 50.0));
        // the stored solid ends the swept body 0.949577755 to each side of the profile
        assert!((from - (PI / 2.0 - 0.949577755)).abs() < 1e-9 && (turn - 2.0 * 0.949577755).abs() < 1e-9, "{from} {turn}");
        // the same arc when the edge runs against its curve, and the whole of it
        assert_eq!(edge_run(&arc(PI - start, start), [0.0; 3], x, 0.75, 0.75).ok(), Some((plane, radius, from, turn)));
        let (.., from, turn) = edge_run(&edge, [0.0; 3], x, 1.0, 1.0).unwrap();
        assert!((from - start).abs() < 1e-12 && (turn - (PI - 2.0 * start)).abs() < 1e-12);
        let what = |edge: &LoneEdge, origin: [f64; 3], against: f64, along: f64| edge_run(edge, origin, x, against, along).err().map(|e| (e.0, e.1));
        assert_eq!(what(&edge, [0.0; 3], 0.75, 0.5), Some(("sweep-extent", "along an edge of a body, two shares")));
        assert_eq!(what(&edge, [0.0; 3], 0.0, 0.0), Some(("sweep-extent", "along an edge of a body, two shares")));
        assert_eq!(what(&edge, [10.0, 0.0, 0.0], 0.75, 0.75), Some(("sweep-extent", "along an edge of a body from a profile not in its middle")));
        assert_eq!(what(&edge, [60.0, 0.0, 0.0], 0.75, 0.75), Some(("sweep-extent", "along an edge of a body the profile is not on")));
        // the plane meets the circle twice within the arc
        assert_eq!(what(&arc(-2.0, 2.0), [40.0, 0.0, 0.0], 0.75, 0.75), Some(("sweep-extent", "along an edge of a body the profile is not on")));
        assert_eq!(what(&arc(0.0, TAU), [0.0; 3], 0.75, 0.75), Some(("sweep-extent", "along a closed edge of a body")));
        let line = LoneEdge { curve: EdgeCurve::Line { origin: [0.0; 3], direction: x }, range: None, ends: ([0.0; 3], x) };
        assert_eq!(what(&line, [0.0; 3], 0.75, 0.75), Some(("sweep-path", "an edge of a body that is no arc of a circle")));
        let ellipse = LoneEdge { curve: circle(0.5), ..edge.clone() };
        assert_eq!(what(&ellipse, [0.0; 3], 0.75, 0.75), Some(("sweep-path", "an edge of a body that is no arc of a circle")));
    }
}
