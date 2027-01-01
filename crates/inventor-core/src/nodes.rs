//! Decoders for the node types of the design segment (docs/inventor/FORMAT.md sections 3 to 5).
//!
//! Each decoder turns the bytes of one node into a [`Record`]. A decoder that runs past the
//! node's end or meets an unexpected list marker fails; the node then counts as failed.

use std::collections::{BTreeMap, BTreeSet};

use crate::container::{Cursor, RawNode};
use crate::curve::Nurbs;
use crate::layouts::Layout;
use crate::Error;

pub const POINT: &str = "ce52df35";
pub const LINE: &str = "ce52df3a";
pub const CIRCLE: &str = "ce52df3b";
/// An ellipse or a piece of one, a spline through fit points, any other curve as a spline.
pub const ELLIPSE: &str = "4507d460";
pub const FIT_SPLINE: &str = "f9372fd4";
/// Ties a spline (`FIT_SPLINE`) to one of its own fit points or handles.
pub const SPLINE_PART: &str = "7c6d149e";
pub const CURVE: &str = "317b7346";
pub const OFFSET_CURVE: &str = "3e55d947";
pub const SKETCH: &str = "90874d11";
pub const TRANSFORM: &str = "90874d18";
pub const FACE_PLACEMENT: &str = "90874d23";
pub const PARAMETER: &str = "90874d26";
pub const FORMULA_NUMBER: &str = "f8a77a04";
pub const FORMULA_PARAMETER: &str = "f8a77a05";
pub const UNIT: &str = "f8a779fd";
/// A text parameter and the operators of a formula: read by `formula`, not decoded here.
pub const TEXT_PARAMETER: &str = "8367b125";
pub const FORMULA_ADD: &str = "f8a77a06";
pub const FORMULA_SUBTRACT: &str = "f8a77a07";
pub const FORMULA_MULTIPLY: &str = "f8a77a08";
pub const FORMULA_DIVIDE: &str = "f8a77a09";
pub const FORMULA_NEGATE: &str = "f8a77a0c";
pub const FORMULA_GROUP: &str = "f8a77a0d";
/// The arc or circle of a 3D sketch (its points are `WORK_POINT`, its lines `AXIS`): read
/// by `sketch3d`, not decoded here.
pub const ARC_3D: &str = "9e43716a";
/// A line of a 3D sketch that names the point at its middle too (the segments of a route).
pub const LINE_3D_MIDDLE: &str = "c1a45d98";
pub const ENTITY_ATTRIBUTE: &str = "90874d15";
/// A sketch block, one placed in a sketch or a block, and the numbers a sketch gives the
/// entities of its placed blocks.
pub const BLOCK: &str = "86a4aac4";
pub const PLACED_BLOCK: &str = "4cf1124c";
pub const BLOCK_NUMBERS: &str = "dbdd00e3";
pub const BLOCK_NUMBER: &str = "aca8c0a4";
/// An entity of a placed block, as the constraints of the sketch name it, and what holds the
/// entities of a placed block together.
pub const BLOCK_ENTITY: &str = "18a9717e";
pub const BLOCK_HOLD: &str = "f2568dcf";
pub const PROJECTION_LINK: &str = "64de16f3";
pub const LABEL: &str = "2b48a42b";
pub const FEATURE: &str = "90874d91";
pub const MIRROR: &str = "fad9a9b5";
/// Pattern features (FORMAT.md "Patterns").
pub const RECTANGULAR_PATTERN: &str = "20673244";
pub const CIRCULAR_PATTERN: &str = "06977131";
/// A copy at each point of a sketch, and the list of those points.
pub const SKETCH_PATTERN: &str = "a37b053c";
pub const PATTERN_POINTS: &str = "cc90bcda";
/// The points and curves of a sketch a feature made from an iFeature is drawn with.
pub const SKETCH_ITEMS: &str = "4f3dee08";
/// Entries that only hold features and do nothing beside them (FORMAT.md "History"): a derived
/// part, a client feature, Face, Flange, Contour Flange, Unfold, Refold, Direct Edit, an
/// imported file (two kinds) and the holder of its base feature.
pub const HOLDERS: [&str; 11] = [
    "255d7ed7", CLIENT_FEATURE, "c4c14b90", "c3dddc08", "a03874b0", "f3dba9d8", "3902e4d1",
    "1f6d59f6", IMPORTED_FILE, "9c9e3cb3", BASE_HOLDER,
];
/// The part itself; its label lists the history (FORMAT.md "History").
pub const ROOT: &str = "90874d16";
/// The end-of-part marker in the history.
pub const END_OF_PART: &str = "8f41fd24";
pub const FOLDER: &str = "3c7f67aa";
pub const ORIGIN: &str = "2b241309";
pub const BODY: &str = "90874d47";
pub const WORK_POINT: &str = "ce52df3e";
pub const UCS: &str = "4aca204d";
pub const ANNOTATIONS: &str = "b8cb3560";
pub const SKETCH_3D: &str = "3ae9d8da";
pub const DECAL: &str = "7f936baa";
/// The entry of an assembly the part is derived from, and one solid it brought in.
pub const DERIVED_ASSEMBLY: &str = "27ecb60f";
pub const DERIVED_SOLID: &str = "bfb5eb93";
pub const UNNAMED_FOLDER: &str = "26287e96";
/// An entry made by an add-in (FORMAT.md "Client features").
pub const CLIENT_FEATURE: &str = "4ef32ef0";
/// Label classes (the first four bytes of the class id after the name).
pub const CLASS_THREAD: &str = "0619aa28";
pub const CLASS_TAGGING: &str = "e899dbdf";
/// Features that bring in a finished body: from an imported file, from another part.
pub const CLASS_BASE: &str = "2d11a90c";
/// `Combine`.
pub const CLASS_COMBINE: &str = "336723c0";
/// The direct edit `Size`.
pub const CLASS_SIZE: &str = "99316e46";
/// `Face Fillet`.
pub const CLASS_FACE_FILLET: &str = "07939640";
pub const CLASS_FULL_ROUND: &str = "3325ce83";
/// The class of every fillet the Fillet command makes, a full round among them.
pub const CLASS_FILLET: &str = "dc15f7f1";
/// `Rib`.
pub const CLASS_RIB: &str = "e0d168d9";
/// `Thicken`.
pub const CLASS_THICKEN: &str = "ecf48172";
pub const CLASS_DERIVED_BODY: &str = "eecb298e";
/// The class of a stitch, in the feature tree.
pub const CLASS_STITCH: &str = "608ba39e";
/// The history entry of an imported file and the holder of its base feature below it.
pub const IMPORTED_FILE: &str = "fbc6c635";
pub const BASE_HOLDER: &str = "c2ef1cc7";
/// A whole number with a name (a pattern's count), and the node tying it to its parameter.
pub const INT_PARAMETER: &str = "bb1dd5df";
pub const INT_LINK: &str = "17b3e814";
/// A pattern direction taken from an edge.
pub const EDGE_DIRECTION: &str = "a244457b";
/// A pattern direction taken from a chain of curves: the path its copies stand along.
pub const PATTERN_PATH: &str = "a5977baa";
/// The same path with the bound `603428ae`.
pub const PATTERN_PATH_BOUND: &str = "d2d440c0";
pub const PLANE: &str = "ce52df42";
pub const CYLINDER: &str = "528a064a";
pub const FACE_SURFACE: &str = "151280f0";
pub const FACE_ITEM: &str = "509fb5cc";
pub const FACE_ID: &str = "03aa812c";
pub const OPERATION: &str = "729abe28";
pub const EXTENT: &str = "92637d29";
pub const BOOLEAN: &str = "90874d28";
pub const DIRECTION: &str = "ce52df40";
pub const AXIS: &str = "8ef06c89";
pub const REVOLVE_SIDE: &str = "c7a06ac2";
pub const REVOLVE_SETTING: &str = "cefd3973";
pub const COIL_KIND: &str = "4fb10cb8";
pub const PATCH: &str = "22947391";
pub const BOUND: &str = "f9884c43";
/// A text in a sketch and one closed outline of it (FORMAT.md "Text in a sketch").
pub const TEXT: &str = "1fbb3c01";
pub const TEXT_OUTLINE: &str = "19f763cb";
/// The point a text stands at, with the text.
pub const TEXT_POINT: &str = "2510347f";
/// The four lines and four points of a text's frame.
pub const TEXT_FRAME: &str = "7a98ad0e";
/// The kinds of curve in an outline.
const OUTLINE_LINE: u32 = 0x17;
const OUTLINE_SPLINE: u32 = 0x2a;
/// Sweep features (FORMAT.md "Sweep"): the path, the node that ties its loop and sketch to
/// it (laid out as a profile's bound), and three settings.
pub const PATH: &str = "a477243b";
/// The bound of a profile whose curves are open: Inventor closed it at the faces of the solid.
pub const OPEN_BOUND: &str = "d61732c1";
pub const PATH_BOUND: &str = "424eb7d7";
pub const SWEEP_KIND: &str = "a29c84b7";
pub const SWEEP_ORIENTATION: &str = "31f02eed";
pub const SWEEP_SETTING: &str = "5cb011e2";
/// Loft features (FORMAT.md "Loft"): the list of sections (also of rails or of the centre
/// line), one section, the node that ties a section to the patch of its profile, the
/// condition at a section, what the loft follows, and the points mapped by hand.
pub const LOFT_SECTIONS: &str = "312f9e50";
pub const LOFT_SECTION: &str = "4b3150e8";
pub const LOFT_SECTION_PATCH: &str = "4fd0dc2a";
pub const LOFT_CONDITION: &str = "3c6c1c6c";
pub const LOFT_KIND: &str = "e0e3e202";
pub const LOFT_POINT_MAP: &str = "04b1fcf0";
/// What a patch lists for a section of a loft, and a sweep for its path, taken from the body
/// or a 3D sketch.
pub const MODEL_CURVES: &str = "fc203f47";
pub const LOOP: &str = "a3277869";
pub const ENTITY_REFERENCE: &str = "90874d13";
pub const FILLET_SETS: &str = "1b48e9da";
pub const FILLET_SET: &str = "aad64116";
/// The two sides of a face fillet, one side, and a face of a side.
pub const FACE_FILLET_SIDES: &str = "d524c30a";
pub const FACE_FILLET_SIDE: &str = "04d026d2";
pub const FACE_FILLET_FACE: &str = "2801d6c6";
pub const CHAMFER_KIND: &str = "7daa0032";
/// Hole features (FORMAT.md "Hole"): the kind, the list of centre points, the placement of a
/// hole without centre points, the note of a tapped hole, and that of a tapered pipe thread.
pub const HOLE_KIND: &str = "43cd7c11";
pub const HOLE_CENTRES: &str = "936522b1";
pub const HOLE_PLACEMENT: &str = "7256922c";
pub const THREAD_NOTE: &str = "a4087e1f";
pub const PIPE_THREAD_NOTE: &str = "b269acef";
/// Shell features (FORMAT.md "Shell"): the side the wall is put on, the faces that are
/// removed, and the faces with a thickness of their own.
pub const SHELL_SIDE: &str = "b3a169e4";
pub const FACE_COLLECTION: &str = "24bcb2f1";
/// How a feature that moves faces was told where to: freely, along a direction, ...
pub const MOVED_FACES: &str = "ef8279fb";
pub const THICKNESS_SETS: &str = "eff2257a";
/// One of those sets: its faces and their thickness, or the distance a direct edit `Size` moves
/// them by.
pub const FACE_SET: &str = "bf8b8868";
/// What the distance of a direct edit `Size` means (FORMAT.md "Direct edit Size").
pub const SIZE_NOTE: &str = "797737b1";
/// The drawn dimensions of a feature.
pub const NOTES: &str = "d83ef271";
pub const EDGE_COLLECTION: &str = "90874d51";
/// The copies a pattern leaves out (FORMAT.md "Patterns").
pub const LEFT_OUT_COPIES: &str = "8d6ef0be";
/// The bodies a feature works on: the body it makes (operation new body), or the bodies it
/// cuts, joins to or intersects (FORMAT.md "The bodies a feature works on").
pub const BODIES: &str = "0e6870ae";
/// The transforms a feature places whole bodies with, and the nodes that hold what the user
/// typed for one (FORMAT.md "Move body, direct edit").
pub const PLACEMENTS: &str = "0800fe29";
const FREE_DRAG: &str = "90874d21";
const TURN_ABOUT_LINE: &str = "45825754";
const SCALING: &str = "36c24a82";
const DIRECT_TURN: &str = "6480700a";
const DIRECT_MOVE: &str = "7da7f733";
/// A Split (FORMAT.md "Split"): what it does, the kind of its tool, the side a trim removes
/// and the body it works on.
pub const SPLIT_KIND: &str = "b8e19019";
pub const SPLIT_TOOL: &str = "b8e19017";
pub const SPLIT_SIDE: &str = "402a8f9f";
/// The side of its sketch a sheet metal plate lies on.
/// A sheet metal flange (FORMAT.md "Sheet metal flange"): what it is made from, and the nodes
/// that tie a flange to its plate, its bend and its corner.
pub const FLANGE: &str = "6bf0a0aa";
pub const PLATE_SECTION: &str = "fc203f47";
/// The chain of lines and arcs a contour flange follows, among the plate's nodes.
pub const CONTOUR: &str = "0455b440";
/// The chain itself with its section, and how far the first plate of a body is pulled from it.
pub const CONTOUR_CHAIN: &str = "eaa82e7b";
pub const CONTOUR_REACH: &str = "716090b3";
pub const BEND_TIE: &str = "265034e9";
/// The bend of a flange, named by the flange and by the bend feature made with it.
pub const BEND_SHAPE: &str = "a96b5992";
pub const CORNER_TIE: &str = "299b2dce";
/// One set of edges a flange stands on; the node at `CORNER_TIE` lists them.
pub const FLANGE_EDGES: &str = "fa7c9c79";
/// The stretches of its edges a flange with a width of its own runs along, and one of them.
pub const FLANGE_STRETCHES: &str = "53dcdf19";
pub const FLANGE_STRETCH: &str = "8f2822f9";
/// The relief beside a bend's end: of one feature, and the sheet's rule, which has it too.
pub const BEND_RELIEF: &str = "96058864";
pub const SHEET_RULE: &str = "60452313";
/// One of a list of choices.
pub const CHOICE: &str = "2b3e0c72";
/// The line a sheet metal fold bends at.
pub const FOLD_LINES: &str = "833d1b91";
/// Where the bend of a fold lies about its line.
pub const FOLD_POSITION: &str = "06262cc1";
pub const PLATE_SIDE: &str = "5e50b969";
pub const SPLIT_BODY: &str = "d5daaa83";
/// A Sculpt (FORMAT.md "Sculpt"): the list of its surfaces, one of them with its side, and
/// the side.
pub const SCULPT_TOOLS: &str = "5fb25a7e";
pub const SCULPT_TOOL: &str = "20976662";
pub const SCULPT_SIDE: &str = "ee767654";
pub const EDGE_ITEM: &str = "375c6982";
pub const EDGE_ID: &str = "90874d53";
pub const NAME_TABLE: &str = "cce92042";
pub const NAME_ENTRY: &str = "9bb4281c";
/// Laid out like `NAME_ENTRY` (FORMAT.md section 5).
pub const NAME_ENTRY_F4: &str = "f4360d18";
/// An edge named as the place where two named faces meet.
pub const NAME_EDGE_BETWEEN: &str = "bf32e0a6";
/// A face named by the sketch entity that made it; the two types are laid out alike.
pub const NAME_FACE: &str = "56a95f20";
pub const NAME_FACE_06: &str = "0645c2a5";
/// The face a fillet or chamfer left, named by the edge it worked on (two layouts).
pub const NAME_BLEND_FACE: &str = "0bdc96e0";
pub const NAME_BLEND_FACE_8E: &str = "8e5d4198";

pub const COINCIDENT: &str = "90874d94";
pub const PARALLEL: &str = "90874d95";
/// The patterns of a sketch, one link between two copies, and a circular one's total angle.
pub const SKETCH_CIRCULAR: &str = "b5d4dee6";
pub const SKETCH_RECTANGULAR: &str = "72c97d63";
pub const SKETCH_PATTERN_LINK: &str = "fbdb891f";
pub const SKETCH_PATTERN_ANGLE: &str = "bf3b5c84";
pub const COLLINEAR: &str = "5a9a7be0";
pub const PERPENDICULAR: &str = "90874d96";
pub const TANGENT: &str = "90874d97";
pub const HORIZONTAL: &str = "90874d98";
pub const VERTICAL: &str = "90874d99";
pub const EQUAL_LENGTH: &str = "c681c2e0";
pub const EQUAL_RADIUS: &str = "442c7dd0";
pub const CENTER_TIE: &str = "e1108c00";
pub const MIDPOINT: &str = "21e870bf";
pub const OFFSET: &str = "4e4b14bc";
pub const SYMMETRIC: &str = "0ddd7c10";
pub const SAME_X: &str = "64da5250";
pub const SAME_Y: &str = "8f55a3c0";
pub const DISTANCE: &str = "11058558";
pub const ANGLE: &str = "590d0a10";
pub const DIAMETER: &str = "74df96e0";
pub const RADIUS: &str = "671bb700";
pub const HORIZONTAL_DISTANCE: &str = "00acc000";
pub const VERTICAL_DISTANCE: &str = "3683ff40";
pub const ARC_LENGTH: &str = "43c7376d";
pub const FIX: &str = "0f177bb0";

/// What a unit with a single factor of this type measures (values are stored in cm and radians
/// whatever the unit).
pub fn unit_kind(factor_type: &str) -> Option<&'static str> {
    match factor_type {
        "624120bc" | "f8a779f5" | "f8a779f6" => Some("length"),
        "5c30cdf0" | "5c30cdf6" => Some("angle"),
        "5f9d0022" | "5f9d0023" => Some("number"),
        _ => None,
    }
}

/// As [`unit_kind`] for the unit of a number inside a formula, where `5f9d0023` is the
/// factor of a number without a unit (`2 ul`; FORMAT.md "Formulas").
pub fn formula_unit_kind(factor_type: &str) -> Option<&'static str> {
    match factor_type {
        "5f9d0023" => Some("number"),
        other => unit_kind(other),
    }
}

/// How many entity references follow the header of a plain constraint.
pub fn constraint_arity(type_id: &str) -> Option<usize> {
    match type_id {
        COINCIDENT | PARALLEL | COLLINEAR | PERPENDICULAR | EQUAL_LENGTH | EQUAL_RADIUS
        | CENTER_TIE | MIDPOINT | TANGENT | SAME_X | SAME_Y => Some(2),
        SYMMETRIC => Some(3),
        HORIZONTAL | VERTICAL | FIX => Some(1),
        OFFSET => Some(4),
        _ => None,
    }
}

pub fn is_dimension(type_id: &str) -> bool {
    matches!(
        type_id,
        DISTANCE
            | ANGLE
            | DIAMETER
            | RADIUS
            | ARC_LENGTH
            | HORIZONTAL_DISTANCE
            | VERTICAL_DISTANCE
    )
}

/// The path of a pattern (cm): its curves end to end, and the point on it the original stands
/// at. The copies follow the curves in their order, or against it when `reversed` holds.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternPath {
    pub reversed: u32,
    pub curves: Vec<PathCurve>,
    pub start: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathCurve {
    /// `vector` runs from the start to the end.
    Line { start: [f64; 3], vector: [f64; 3] },
    /// The angles in `range` are counted from `x` about `axis`.
    Arc {
        centre: [f64; 3],
        axis: [f64; 3],
        x: [f64; 3],
        radius: f64,
        range: (f64, f64),
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// A type without a decoder.
    Undecoded,
    Unit {
        over: Vec<u32>,
        under: Vec<u32>,
    },
    Parameter {
        name: String,
        unit: u32,
        formula: u32,
        value: f64,
    },
    FormulaNumber,
    FormulaParameter {
        operand: u32,
    },
    Sketch {
        entities: Vec<u32>,
        transform: u32,
    },
    Transform {
        matrix: [[f64; 4]; 4],
    },
    FacePlacement {
        transform: u32,
    },
    Point {
        sketch: u32,
        x: f64,
        y: f64,
        reference: bool,
    },
    Line {
        sketch: u32,
        points: Vec<u32>,
        construction: bool,
        reference: bool,
    },
    /// A circle (`closed`) or an arc, which runs counter-clockwise from the first to the second of `ends`.
    Circle {
        sketch: u32,
        ends: Vec<u32>,
        center: u32,
        radius: f64,
        closed: bool,
        construction: bool,
        reference: bool,
    },
    /// An ellipse (`closed`) or a piece of one between the first two of `points`. A point of
    /// it: centre + radii[0] cos t · direction + radii[1] sin t · (direction turned a quarter
    /// to the left).
    Ellipse {
        sketch: u32,
        points: Vec<u32>,
        center: u32,
        direction: [f64; 2],
        radii: [f64; 2],
        closed: bool,
        construction: bool,
        reference: bool,
    },
    /// A spline (`FIT_SPLINE`, `CURVE`). `curve` is `None` when the node holds no geometry:
    /// it is then kept in the sketch's curve store under `stored`.
    Spline {
        sketch: u32,
        points: Vec<u32>,
        curve: Option<Nurbs>,
        /// the part of the curve's parameters that is the curve
        range: [f64; 2],
        stored: u32,
        construction: bool,
        reference: bool,
    },
    /// The curve at the signed `distance` (cm) from the ellipse or spline `source`, or the
    /// piece of it between the first two of `points`.
    Offset {
        sketch: u32,
        points: Vec<u32>,
        source: u32,
        distance: f64,
        construction: bool,
        reference: bool,
    },
    EntityAttribute {
        owner: u32,
        entity_number: u32,
        /// It numbers a point; points and curves are numbered apart.
        point: bool,
    },
    /// A sketch block: what is drawn in it.
    Block {
        entities: Vec<u32>,
    },
    /// The sketch block `block`, placed: `matrix` takes its points (cm) to where they are.
    PlacedBlock {
        block: u32,
        matrix: [[f64; 3]; 3],
    },
    /// `entries`: a `BLOCK_NUMBER`, the number the sketch gives that entity and whether it is
    /// a point.
    BlockNumbers {
        sketch: u32,
        entries: Vec<(u32, u32, bool)>,
    },
    /// The numbers of the placed blocks an entity is in, the outermost first, then its own
    /// number in the innermost.
    BlockNumber {
        path: Vec<u32>,
    },
    /// The entity `entity` of a block, in the placed blocks `placed`, the outermost first.
    BlockEntity {
        placed: Vec<u32>,
        entity: u32,
    },
    ProjectionLink {
        curve: u32,
        edge_item: u32,
    },
    Label {
        owner: u32,
        name: String,
        /// Where the owner stands in the history (rising along it).
        position: u32,
        /// The entries shown below the owner in the browser, in order.
        children: Vec<u32>,
        /// The first four bytes of the class id after the name, as hex; zeros when there is none.
        class: String,
    },
    Feature {
        properties: Vec<u32>,
    },
    /// A solid of an assembly the part is derived from: the body of the part it went into.
    DerivedSolid {
        body: u32,
    },
    /// A mirror: the features it copies and its plane. `tail`: the references after the byte
    /// that follows the six after the features, as in a pattern (read when it lists no feature).
    Mirror {
        features: Vec<u32>,
        plane: u32,
        tail: Vec<u32>,
    },
    /// A rectangular or circular pattern: the features it repeats, the six references after
    /// them and the references after the byte that follows those.
    Pattern {
        features: Vec<u32>,
        head: Vec<u32>,
        tail: Vec<u32>,
    },
    IntParameter {
        value: u32,
    },
    IntLink {
        parameter: u32,
        int: u32,
    },
    /// A direction along an edge: `vector` runs along the edge, `reversed` is the boolean
    /// that turns the direction round.
    EdgeDirection {
        reversed: u32,
        vector: [f64; 3],
    },
    Plane {
        origin: [f64; 3],
        dir_u: [f64; 3],
        dir_v: [f64; 3],
    },
    Enum {
        value: u32,
    },
    Boolean {
        value: bool,
    },
    Direction {
        along: [f64; 3],
    },
    /// A line in the part: a point on it (cm) and its direction (any length).
    Axis {
        origin: [f64; 3],
        direction: [f64; 3],
    },
    /// `paths`: what it lists, the path of a Bend Part.
    Patch {
        paths: Vec<u32>,
    },
    /// `loops`: the loops of a profile (`LOOP`), and the outlines of texts in it
    /// (`TEXT_OUTLINE`); `texts`: those texts.
    Bound {
        loops: Vec<u32>,
        texts: Vec<u32>,
        sketch: u32,
        patch: u32,
    },
    /// The words of a text in a sketch, with the marks of their font.
    Text {
        words: String,
    },
    /// One closed outline of a text: its curves end to end, in the part (cm).
    TextOutline {
        curves: Vec<OutlineCurve>,
        sketch: u32,
    },
    Loop {
        items: Vec<u32>,
        /// An outer loop (the outline of a region); otherwise a hole.
        outer: bool,
    },
    EntityReference {
        entity: u32,
        start: u32,
        end: u32,
        /// The loop runs along the curve in the curve's own direction.
        forward: bool,
        sketch: u32,
    },
    FilletSets {
        sets: Vec<u32>,
    },
    FilletSet {
        edges: u32,
        radius: u32,
    },
    /// The two sides of a face fillet, or of a full round with the faces `between` them that
    /// it replaces (0 for a face fillet): [`Body::FaceFilletSide`]s.
    FaceFilletSides {
        sides: [u32; 2],
        between: u32,
    },
    /// The faces of one side of a face fillet: [`Body::FaceFilletFace`]s.
    FaceFilletSide {
        faces: Vec<u32>,
    },
    /// A face of a side: its face item.
    FaceFilletFace {
        item: u32,
    },
    EdgeCollection {
        items: Vec<u32>,
    },
    /// The points and curves of the sketch of a feature made from an iFeature.
    SketchItems {
        items: Vec<u32>,
    },
    /// The points of a sketch at which a pattern puts its copies.
    PatternPoints {
        points: Vec<u32>,
    },
    /// The faces a shell removes: face items.
    FaceCollection {
        items: Vec<u32>,
    },
    /// The sets of faces to which a shell gives a thickness of their own.
    ThicknessSets {
        sets: Vec<u32>,
    },
    /// Faces and the parameter that is theirs.
    FaceSet {
        faces: u32,
        parameter: u32,
    },
    /// The drawn dimensions of a feature.
    Notes {
        items: Vec<u32>,
    },
    /// What the number typed for a direct edit `Size` is.
    SizeNote {
        /// 0 a distance outward, 3 the new diameter; no other seen.
        measure: u8,
        parameter: u32,
        /// The first two points of the drawing, cm: those of a radius are the centre and the
        /// middle of the arc.
        points: Option<[[f64; 3]; 2]>,
    },
    /// The bodies a feature works on: body nodes.
    Bodies {
        bodies: Vec<u32>,
    },
    /// The surfaces a Sculpt works with, each a [`Body::SculptTool`].
    SculptTools {
        tools: Vec<u32>,
    },
    /// One of them: its body node (or its work plane) and the node of its side.
    SculptTool {
        surface: u32,
        side: u32,
    },
    /// The sections of a loft, in order (also its rails, or its centre line).
    LoftSections {
        sections: Vec<u32>,
    },
    /// One section of a loft: its condition (an enumeration), and the parameters of the
    /// weight and the angle that go with it.
    LoftSection {
        condition: u32,
        weight: u32,
        angle: u32,
    },
    /// Ties a section of a loft to the patch that holds its profile.
    LoftSectionPatch {
        section: u32,
        patch: u32,
    },
    /// The sets of edges of a sheet metal flange.
    FlangeSets {
        sets: Vec<u32>,
    },
    /// A contour flange: its inner bend radius.
    Contour {
        radius: u32,
    },
    /// The chain of a contour flange: its bound, the section the plate starts with and the side
    /// of the chain its thickness lies on.
    ContourChain {
        thickness: u32,
        bound: u32,
        section: u32,
        side: u32,
    },
    /// How far a contour flange goes from its sketch, whether against the sketch's normal, and
    /// whether half of it each way.
    ContourReach {
        bound: u32,
        distance: u32,
        turned: u32,
        symmetric: u32,
    },
    /// The lines `8ef06c89` a sheet metal fold bends at.
    FoldLines {
        lines: Vec<u32>,
    },
    /// The stretches a flange runs along.
    FlangeStretches {
        stretches: Vec<u32>,
    },
    /// One stretch: the item of its edge and its two ends (cm).
    FlangeStretch {
        edge: u32,
        ends: [[f64; 3]; 2],
    },
    /// The relief beside a bend's end: parameters, and which kind (a `Choice`: 0 the rule's,
    /// 1 straight, 2 round, 3 torn).
    BendRelief {
        width: u32,
        depth: u32,
        shape: u32,
    },
    /// The number of the choice.
    Choice(u32),
    /// One set: its edges are the items of `edges`.
    FlangeSet {
        edges: u32,
    },
    /// What a sheet metal flange is made from (FORMAT.md "Sheet metal flange").
    Flange {
        height: u32,
        angle: u32,
        thickness: u32,
        edge: u32,
        /// The nodes between the edge and the corners: the plane is the last that is one.
        planes: Vec<u32>,
        /// The corners of the flat part's outline, sketch points on the plane.
        corners: Vec<u32>,
        radius: u32,
        /// Where the bend starts: 1 the inner corner on the edge, 2 the outer one, 3 the bend
        /// itself, 4 the bend's outside touching it.
        position: u32,
        /// Where the height is measured from: 1 the inner corner, 2 the outer one.
        datum: u32,
        /// The node the plate of the flange starts with.
        section: u32,
    },
    /// The copies a pattern does not make: (place along direction 2, place along direction
    /// 1), from 1; a circular pattern has (place, 1).
    LeftOutCopies {
        copies: Vec<(u32, u32)>,
    },
    /// The sketch points a hole feature drills at.
    HoleCentres {
        points: Vec<u32>,
    },
    /// The thread of a tapped hole: the hole feature, the designation (`M4x0.7`) and
    /// whether it is a tapered pipe thread (`1/4 - 18 NPT`), whose cone is in the solid.
    ThreadNote {
        owner: u32,
        designation: String,
        tapered: bool,
    },
    EdgeItem {
        ids: Vec<u32>,
    },
    EdgeId {
        key: u32,
    },
    /// The faces an extrude ends at: `index` values of face ids.
    FaceItem {
        ids: Vec<u32>,
    },
    /// A face id: the name table (node number) and key of the face.
    FaceId {
        table: u32,
        key: u32,
    },
    NameTable {
        entries: Vec<(u32, u32)>,
    },
    NameEntry {
        makers: Vec<(u32, u32)>,
        entity: u32,
        kind: u32,
    },
    /// An edge where two faces meet: for each face (name table node, key).
    NameEdgeBetween {
        faces: Vec<(u32, u32)>,
    },
    /// A face made from a sketch entity.
    NameFace {
        makers: Vec<(u32, u32)>,
        entity: u32,
        kind: u32,
    },
    /// The face a fillet or chamfer left where the edges with these keys were.
    NameBlendFace {
        makers: Vec<(u32, u32)>,
        keys: Vec<u32>,
    },
    /// A constraint or dimension. `parameter` is the header field with its top bit cleared;
    /// it is a node reference only when `parameter_is_ref`.
    Constraint {
        parameter: u32,
        parameter_is_ref: bool,
        items: Vec<u32>,
    },
    SketchPattern(SketchPattern),
    /// The spline that has the fit point or handle a `SPLINE_PART` names.
    SplinePart {
        spline: u32,
    },
    /// What a link of a sketch pattern (its pattern) or the angle dimension of one (the
    /// parameter) belongs to.
    SketchPatternPart {
        of: u32,
    },
}

/// A pattern drawn in a sketch (FORMAT.md "Patterns in a sketch").
#[derive(Debug, Clone, PartialEq)]
pub struct SketchPattern {
    pub sketch: u32,
    pub circular: bool,
    /// (entity, the copy it belongs to); the entity is 0 when it is gone.
    pub members: Vec<(u32, u32)>,
    /// The copies in order, the originals first; `per_row` of them stand along the first
    /// direction before the second takes its next step.
    pub groups: Vec<u32>,
    pub per_row: u32,
    /// The centre of a circular one.
    pub around: u32,
    pub lines: [u32; 2],
    pub senses: [i32; 2],
    /// Parameters: the total angle; the two spacings.
    pub values: [u32; 2],
    pub steps: [u32; 2],
    pub counts: [u32; 2],
}

/// A curve of a text's outline, in the part (cm).
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineCurve {
    Line([f64; 3], [f64; 3]),
    /// A B-spline without weights, all of it.
    Spline {
        degree: usize,
        knots: Vec<f64>,
        points: Vec<[f64; 3]>,
    },
}

/// A decoded node.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub number: u32,
    pub type_id: String,
    /// The index field of header A, for types that start with it.
    pub index: Option<u32>,
    pub body: Body,
}

impl Record {
    /// The sketch a sketch entity, profile bound or entity reference belongs to.
    pub fn sketch(&self) -> Option<u32> {
        match self.body {
            Body::Point { sketch, .. }
            | Body::Line { sketch, .. }
            | Body::Circle { sketch, .. }
            | Body::Ellipse { sketch, .. }
            | Body::Spline { sketch, .. }
            | Body::Offset { sketch, .. }
            | Body::Bound { sketch, .. }
            | Body::TextOutline { sketch, .. }
            | Body::EntityReference { sketch, .. } => Some(sketch),
            _ => None,
        }
    }
}

fn err<T>(message: String) -> Result<T, Error> {
    Err(Error::Format(message))
}

struct Reader<'a> {
    c: Cursor<'a>,
    layout: &'a Layout,
    index: Option<u32>,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], layout: &'a Layout) -> Self {
        Reader {
            c: Cursor::new(data),
            layout,
            index: None,
        }
    }

    fn skip(&mut self, n: usize) -> Result<(), Error> {
        self.c.skip(n)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        self.c.u32()
    }

    fn f64(&mut self) -> Result<f64, Error> {
        self.c.f64()
    }

    fn reference(&mut self) -> Result<u32, Error> {
        Ok(self.c.u32()? & 0x7FFF_FFFF)
    }

    /// Fails unless the node has been read to its end.
    fn done(&self) -> Result<(), Error> {
        if self.c.pos == self.c.data.len() {
            Ok(())
        } else {
            err(format!(
                "{} bytes left over",
                self.c.data.len() - self.c.pos
            ))
        }
    }

    fn list_count(&mut self, kind: u16) -> Result<usize, Error> {
        let k = self.c.u16()?;
        self.c.u16()?;
        let n = self.c.u32()? as usize;
        if k != kind {
            return err(format!("list of kind {k} where kind {kind} was expected"));
        }
        if n > self.c.data.len() {
            return err(format!(
                "list of {n} items in a node of {} bytes",
                self.c.data.len()
            ));
        }
        if n > 0 {
            self.skip(match k {
                2 | 6 => 8,
                3 | 8 => 4,
                _ => return err(format!("list of unknown kind {k}")),
            })?;
        }
        Ok(n)
    }

    fn refs(&mut self, kind: u16) -> Result<Vec<u32>, Error> {
        let n = self.list_count(kind)?;
        (0..n).map(|_| self.reference()).collect()
    }

    /// What follows the points of an ellipse or spline (FORMAT.md "Sketch").
    fn after_curve_points(&mut self) -> Result<(), Error> {
        if !self.layout.curve_tail {
            return Ok(());
        }
        if !self.layout.curve_counted {
            return self.refs(2).map(|_| ());
        }
        let lists = self.u32()?;
        self.u32()?;
        match lists {
            0 => Ok(()),
            1 => {
                self.refs(2)?;
                self.refs(2).map(|_| ())
            }
            n => err(format!("{n} pairs of lists after the points of a curve")),
        }
    }

    /// An array: count, room, size of an item (8), then the numbers.
    fn numbers(&mut self, per_item: usize) -> Result<Vec<f64>, Error> {
        let (count, room, size) = (self.u32()? as usize, self.u32()? as usize, self.u32()?);
        if size != 8 || room < count || count * per_item * 8 > self.c.data.len() {
            return err(format!(
                "an array of {count} items of {size} bytes with room for {room}"
            ));
        }
        (0..count * per_item).map(|_| self.f64()).collect()
    }

    fn three(&mut self) -> Result<[f64; 3], Error> {
        Ok([self.f64()?, self.f64()?, self.f64()?])
    }

    /// One curve of a text's outline (FORMAT.md "Text in a sketch").
    fn outline_curve(&mut self) -> Result<OutlineCurve, Error> {
        match self.u32()? {
            OUTLINE_LINE => {
                let (a, along) = (self.three()?, self.three()?);
                Ok(OutlineCurve::Line(a, [0, 1, 2].map(|i| a[i] + along[i])))
            }
            OUTLINE_SPLINE => {
                self.skip(8)?;
                let degree = self.u32()? as usize;
                self.f64()?;
                let (knots, weights) = (self.numbers(1)?, self.numbers(1)?);
                let points: Vec<[f64; 3]> = self
                    .numbers(3)?
                    .chunks(3)
                    .map(|p| [p[0], p[1], p[2]])
                    .collect();
                self.f64()?;
                self.skip(8)?;
                let range = [Some(self.f64()?), Some(self.f64()?)];
                if !weights.is_empty() || range != [knots.first().copied(), knots.last().copied()] {
                    return err("a spline in the outline of a text that is not understood".into());
                }
                Ok(OutlineCurve::Spline {
                    degree,
                    knots,
                    points,
                })
            }
            kind => err(format!("a curve of kind {kind} in the outline of a text")),
        }
    }

    /// A spline as a curve node stores it: the curve and the range of its parameters in use.
    fn nurbs(&mut self) -> Result<(Nurbs, [f64; 2]), Error> {
        let degree = self.u32()? as usize;
        self.f64()?;
        let knots = self.numbers(1)?;
        let weights = self.numbers(1)?;
        let points = self.numbers(2)?.chunks(2).map(|p| [p[0], p[1]]).collect();
        self.f64()?;
        self.skip(8)?;
        let range = [self.f64()?, self.f64()?];
        Ok((
            Nurbs {
                degree,
                knots,
                weights,
                points,
            },
            range,
        ))
    }

    /// A reader positioned `distance` bytes before the end of the node.
    fn at_end(&self, distance: usize) -> Result<Reader<'a>, Error> {
        let len = self.c.data.len();
        if distance > len {
            return err(format!("node of {len} bytes is shorter than {distance}"));
        }
        Ok(Reader::new(&self.c.data[len - distance..], self.layout))
    }

    fn head_a(&mut self) -> Result<(), Error> {
        self.skip(6)?;
        self.reference()?; // first attribute
        self.u32()?; // flags
        self.skip(self.layout.content_pad)?;
        self.reference()?; // parent
        self.index = Some(self.u32()?);
        Ok(())
    }

    fn head_b(&mut self) -> Result<(), Error> {
        self.head_a()?;
        self.skip(self.layout.header_pad)
    }

    /// The u32 after the name of a parameter; before 2011 its offset word stands there.
    fn after_name(&mut self) -> Result<(), Error> {
        self.skip(if self.layout.offset_words { 0 } else { 4 })
    }

    /// Header B and the entity flags: (construction, reference).
    fn head_bf(&mut self) -> Result<(bool, bool), Error> {
        self.head_b()?;
        let flags = self.u32()?;
        Ok((flags & 0x0008_0000 != 0, flags & 0x40 != 0))
    }

    fn head_as(&mut self) -> Result<(), Error> {
        self.head_a()?;
        self.u32().map(|_| ())
    }

    /// The constraint header: (parameter field without its top bit, whether the top bit was set).
    fn head_constraint(&mut self) -> Result<(u32, bool), Error> {
        self.head_a()?;
        self.u32()?;
        self.reference()?;
        if self.layout.constraint_lists {
            for _ in 0..self.list_count(6)? {
                self.reference()?;
                self.f64()?;
            }
            for _ in 0..self.list_count(6)? {
                self.reference()?;
                self.reference()?;
            }
        }
        let raw = self.u32()?;
        Ok((raw & 0x7FFF_FFFF, raw & 0x8000_0000 != 0))
    }
}

fn three(v: &[f64]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}

fn decode(type_id: &str, r: &mut Reader) -> Result<Option<Body>, Error> {
    let lp = r.layout.content_pad;
    Ok(Some(match type_id {
        UNIT => {
            r.skip(6)?;
            let mut lists = Vec::new();
            for _ in 0..2 {
                lists.push(r.refs(3)?);
            }
            let under = lists.pop().unwrap_or_default();
            Body::Unit {
                over: lists.pop().unwrap_or_default(),
                under,
            }
        }
        PARAMETER => {
            r.head_b()?;
            let name = r.c.text16()?;
            r.after_name()?;
            let unit = r.reference()?;
            let formula = r.reference()?;
            r.f64()?;
            Body::Parameter {
                name,
                unit,
                formula,
                value: r.f64()?,
            }
        }
        FORMULA_NUMBER => {
            r.skip(6)?;
            r.reference()?;
            r.f64()?;
            r.c.u16()?;
            Body::FormulaNumber
        }
        FORMULA_PARAMETER => {
            r.skip(6)?;
            r.reference()?;
            Body::FormulaParameter {
                operand: r.reference()?,
            }
        }
        SKETCH => {
            r.head_as()?;
            r.u32()?;
            let entities = r.refs(8)?;
            let transform = r.reference()?;
            r.reference()?;
            Body::Sketch {
                entities,
                transform,
            }
        }
        TRANSFORM => {
            r.head_b()?;
            let (m1, m2) = (r.c.u16()?, r.c.u16()?);
            let mut matrix = [[0.0; 4]; 4];
            for j in 0..16 {
                let (a, b) = (m1 >> j & 1, m2 >> j & 1);
                matrix[j / 4][j % 4] = match (a, b) {
                    (1, 0) => 1.0,
                    (0, 0) => r.f64()?,
                    (1, _) => -1.0,
                    _ => 0.0,
                };
            }
            Body::Transform { matrix }
        }
        FACE_PLACEMENT => {
            r.head_as()?;
            r.reference()?;
            Body::FacePlacement {
                transform: r.reference()?,
            }
        }
        POINT => {
            let (_, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let (x, y) = (r.f64()?, r.f64()?);
            r.refs(2)?;
            r.refs(2)?;
            Body::Point {
                sketch,
                x,
                y,
                reference,
            }
        }
        LINE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            Body::Line {
                sketch,
                points: r.refs(2)?,
                construction,
                reference,
            }
        }
        CIRCLE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let ends = r.refs(2)?.into_iter().take(2).filter(|&n| n != 0).collect();
            let mut e = r.at_end(13)?;
            let center = e.reference()?;
            let radius = e.f64()?;
            Body::Circle {
                sketch,
                ends,
                center,
                radius,
                closed: e.c.u8()? == 1,
                construction,
                reference,
            }
        }
        ELLIPSE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let points = r.refs(2)?;
            r.after_curve_points()?;
            let center = r.reference()?;
            let direction = [r.f64()?, r.f64()?];
            let radii = [r.f64()?, r.f64()?];
            let closed = r.c.u8()? == 1;
            r.done()?;
            Body::Ellipse {
                sketch,
                points,
                center,
                direction,
                radii,
                closed,
                construction,
                reference,
            }
        }
        FIT_SPLINE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let points = r.refs(2)?;
            r.after_curve_points()?;
            // the handles at its two ends, the order of its points along it
            for _ in 0..2 {
                r.reference()?;
                r.skip(10)?;
            }
            for _ in 0..r.list_count(2)? {
                r.u32()?;
            }
            r.skip(8)?;
            // the curve as it is; what follows (the curve once more, as it was fitted, and
            // the directions at its ends) is not read
            let (curve, range) = r.nurbs()?;
            Body::Spline {
                sketch,
                points,
                curve: Some(curve),
                range,
                stored: 0,
                construction,
                reference,
            }
        }
        CURVE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let points = r.refs(2)?;
            r.after_curve_points()?;
            let kind = r.u32()?;
            r.skip(if r.layout.curve_tail { 4 } else { 1 })?;
            let stored = r.u32()?;
            let (curve, range) = if kind & 1 == 0 {
                let (curve, range) = r.nurbs()?;
                r.numbers(1)?;
                (Some(curve), range)
            } else {
                (None, [0.0; 2])
            };
            r.done()?;
            Body::Spline {
                sketch,
                points,
                curve,
                range,
                stored,
                construction,
                reference,
            }
        }
        OFFSET_CURVE => {
            let (construction, reference) = r.head_bf()?;
            let sketch = r.reference()?;
            let points = r.refs(2)?;
            r.after_curve_points()?;
            let source = r.reference()?;
            let distance = r.f64()?;
            r.done()?;
            Body::Offset {
                sketch,
                points,
                source,
                distance,
                construction,
                reference,
            }
        }
        ENTITY_ATTRIBUTE => {
            r.skip(14 + lp)?;
            let owner = r.reference()?;
            Body::EntityAttribute {
                owner,
                entity_number: r.at_end(8)?.u32()?,
                point: r.at_end(4)?.u32()? == 1,
            }
        }
        BLOCK => {
            r.head_as()?;
            r.u32()?;
            Body::Block { entities: r.refs(8)? }
        }
        PLACED_BLOCK => {
            r.head_bf()?;
            r.reference()?;
            let block = r.reference()?;
            r.reference()?;
            let (m1, m2) = (r.c.u16()?, r.c.u16()?);
            let mut matrix = [[0.0; 3]; 3];
            for j in 0..9 {
                matrix[j / 3][j % 3] = match (m1 >> j & 1, m2 >> j & 1) {
                    (1, 0) => 1.0,
                    (0, 0) => r.f64()?,
                    (1, _) => -1.0,
                    _ => 0.0,
                };
            }
            Body::PlacedBlock { block, matrix }
        }
        BLOCK_ENTITY => {
            r.head_bf()?;
            r.reference()?;
            Body::BlockEntity {
                placed: r.refs(2)?,
                entity: r.reference()?,
            }
        }
        BLOCK_NUMBERS => {
            r.skip(14)?;
            let sketch = r.reference()?;
            let count = r.u32()?;
            let mut entries = Vec::new();
            for _ in 0..count {
                let entry = r.reference()?;
                r.skip(4)?;
                entries.push((entry, r.u32()?, r.u32()? == 1));
            }
            Body::BlockNumbers { sketch, entries }
        }
        BLOCK_NUMBER => {
            r.skip(14)?;
            let number = r.u32()?;
            r.skip(4)?;
            let count = r.u32()?;
            let mut path = Vec::new();
            for _ in 0..count {
                path.push(r.u32()?);
            }
            path.push(number);
            Body::BlockNumber { path }
        }
        PROJECTION_LINK => {
            r.head_a()?;
            r.skip(4)?;
            let curve = r.reference()?;
            r.reference()?;
            Body::ProjectionLink {
                curve,
                edge_item: r.reference()?,
            }
        }
        LABEL => {
            r.skip(14 + lp)?;
            let owner = r.reference()?;
            r.skip(8)?;
            let position = r.u32()?;
            let children = r.refs(2)?;
            let name = r.c.text16()?;
            let class = match r.c.take(4) {
                Ok(b) => b.iter().map(|x| format!("{x:02x}")).collect(),
                Err(_) => "00000000".to_string(),
            };
            Body::Label {
                owner,
                name,
                position,
                children,
                class,
            }
        }
        FEATURE => {
            r.head_as()?;
            r.u32()?;
            Body::Feature {
                properties: r.refs(2)?,
            }
        }
        DERIVED_SOLID => {
            r.head_as()?;
            r.u32()?;
            Body::DerivedSolid {
                body: r.refs(2)?.last().copied().unwrap_or(0),
            }
        }
        MIRROR => {
            r.head_as()?;
            r.u32()?;
            r.refs(2)?;
            r.u32()?;
            let features = r.refs(2)?;
            let plane = r.at_end(4)?.reference()?;
            let mut tail = Vec::new();
            if features.is_empty() {
                let head = 6 + usize::from(r.layout.pattern_body);
                if (0..head).all(|_| r.reference().is_ok()) && r.skip(1).is_ok() {
                    while let Ok(x) = r.reference() {
                        tail.push(x);
                    }
                }
            }
            Body::Mirror {
                features,
                plane,
                tail,
            }
        }
        RECTANGULAR_PATTERN | CIRCULAR_PATTERN | SKETCH_PATTERN => {
            r.head_as()?;
            r.u32()?;
            r.refs(2)?;
            r.u32()?;
            let features = r.refs(2)?;
            let mut head = (0..2)
                .map(|_| r.reference())
                .collect::<Result<Vec<_>, _>>()?;
            if r.layout.pattern_body {
                r.reference()?;
            }
            for _ in 2..6 {
                head.push(r.reference()?);
            }
            r.skip(1)?;
            let mut tail = Vec::new();
            while let Ok(x) = r.reference() {
                tail.push(x);
            }
            Body::Pattern {
                features,
                head,
                tail,
            }
        }
        INT_PARAMETER => {
            r.head_b()?;
            r.c.text16()?;
            r.after_name()?;
            Body::IntParameter { value: r.u32()? }
        }
        INT_LINK => {
            r.head_a()?;
            r.u32()?;
            Body::IntLink {
                parameter: r.reference()?,
                int: r.reference()?,
            }
        }
        EDGE_DIRECTION => {
            r.head_as()?;
            let reversed = r.reference()?;
            let mut e = r.at_end(57)?;
            let v = (0..3).map(|_| e.f64()).collect::<Result<Vec<_>, _>>()?;
            Body::EdgeDirection {
                reversed,
                vector: three(&v),
            }
        }
        PLANE => {
            let mut e = r.at_end(72)?;
            let v = (0..9).map(|_| e.f64()).collect::<Result<Vec<_>, _>>()?;
            Body::Plane {
                origin: three(&v[0..3]),
                dir_u: three(&v[3..6]),
                dir_v: three(&v[6..9]),
            }
        }
        // the surface of a face an extrude ends at: a plane when tagged 1, 25 (FORMAT.md
        // "Extrude"); other surfaces are not read
        FACE_SURFACE => {
            let mut e = r.at_end(81)?;
            if e.c.u8()? != 1 || e.c.u32()? != 25 {
                return Ok(Some(Body::Undecoded));
            }
            let mut e = r.at_end(72)?;
            let v = (0..9).map(|_| e.f64()).collect::<Result<Vec<_>, _>>()?;
            Body::Plane {
                origin: three(&v[0..3]),
                dir_u: three(&v[3..6]),
                dir_v: three(&v[6..9]),
            }
        }
        OPERATION | EXTENT | REVOLVE_SIDE | REVOLVE_SETTING | CHAMFER_KIND | HOLE_KIND
        | SHELL_SIDE | SWEEP_KIND | SWEEP_ORIENTATION | SWEEP_SETTING | SPLIT_KIND | SPLIT_TOOL
        | LOFT_CONDITION | LOFT_KIND | COIL_KIND | SCULPT_SIDE | PLATE_SIDE
        | FOLD_POSITION => {
            r.head_b()?;
            r.c.u16()?;
            Body::Enum {
                value: r.c.u16()? as u32,
            }
        }
        BOOLEAN | SPLIT_SIDE => Body::Boolean {
            value: r.at_end(1)?.c.u8()? != 0,
        },
        DIRECTION => {
            let mut e = r.at_end(24)?;
            let v = (0..3).map(|_| e.f64()).collect::<Result<Vec<_>, _>>()?;
            Body::Direction { along: three(&v) }
        }
        AXIS => {
            let mut e = r.at_end(49)?;
            let v = (0..6).map(|_| e.f64()).collect::<Result<Vec<_>, _>>()?;
            Body::Axis {
                origin: three(&v[0..3]),
                direction: three(&v[3..6]),
            }
        }
        PATCH => Body::Patch {
            paths: r.head_b().and_then(|_| r.refs(2)).unwrap_or_default(),
        },
        BOUND | PATH_BOUND => {
            r.head_as()?;
            let mut loops = r.refs(2)?;
            let mut texts = Vec::new();
            if type_id == BOUND {
                loops.extend(r.refs(2)?);
                texts = r.refs(2)?;
            }
            let named = r.layout.bound_sketch;
            let mut e = r.at_end(if named { 8 } else { 4 })?;
            Body::Bound {
                loops,
                texts,
                // where the bound does not name it, `Model::new` takes it from the loops
                sketch: if named { e.reference()? } else { 0 },
                patch: e.reference()?,
            }
        }
        TEXT => {
            r.head_b()?;
            r.skip(r.layout.text_words)?;
            Body::Text {
                words: r.c.text16()?,
            }
        }
        TEXT_OUTLINE => {
            // the outline's place in the text comes before the number of its curves
            r.skip(18 + lp)?;
            let n = r.u32()? as usize;
            if n > r.c.data.len() {
                return err(format!("an outline of {n} curves"));
            }
            Body::TextOutline {
                curves: (0..n)
                    .map(|_| r.outline_curve())
                    .collect::<Result<_, _>>()?,
                sketch: r.reference()?,
            }
        }
        LOOP => {
            r.skip(10)?;
            let outer = r.u32()? & 0x8 != 0;
            r.skip(lp)?;
            Body::Loop {
                items: r.refs(2)?,
                outer,
            }
        }
        ENTITY_REFERENCE => {
            r.skip(18 + lp)?;
            let entity = r.u32()?;
            r.skip(8)?;
            let start = r.u32()?;
            r.skip(8)?;
            let end = r.u32()?;
            r.skip(4)?;
            let forward = r.c.u8()? == 1;
            Body::EntityReference {
                entity,
                start,
                end,
                forward,
                sketch: r.reference()?,
            }
        }
        FILLET_SETS => {
            r.head_b()?;
            Body::FilletSets { sets: r.refs(2)? }
        }
        FILLET_SET => {
            r.head_b()?;
            Body::FilletSet {
                edges: r.reference()?,
                radius: r.reference()?,
            }
        }
        FACE_FILLET_SIDES => {
            r.head_b()?;
            let first = r.reference()?;
            let between = r.reference()?;
            let second = r.reference()?;
            match r.done() {
                Ok(()) => Body::FaceFilletSides {
                    sides: [first, second],
                    between,
                },
                _ => Body::Undecoded,
            }
        }
        FACE_FILLET_SIDE => {
            r.head_b()?;
            match r.refs(2) {
                Ok(faces) => Body::FaceFilletSide { faces },
                Err(_) => Body::Undecoded,
            }
        }
        FACE_FILLET_FACE => {
            r.head_b()?;
            Body::FaceFilletFace {
                item: r.reference()?,
            }
        }
        EDGE_COLLECTION => {
            r.head_b()?;
            Body::EdgeCollection { items: r.refs(2)? }
        }
        HOLE_CENTRES => {
            r.head_b()?;
            Body::HoleCentres { points: r.refs(2)? }
        }
        // a chamfer has one too (the face of its first distance): one that is laid out
        // differently is left undecoded, not counted as failed
        FACE_COLLECTION => {
            r.head_b()?;
            match r.refs(2) {
                Ok(items) => Body::FaceCollection { items },
                Err(_) => Body::Undecoded,
            }
        }
        THICKNESS_SETS => {
            r.head_b()?;
            Body::ThicknessSets { sets: r.refs(2)? }
        }
        FACE_SET => {
            r.head_b()?;
            let (faces, parameter) = (r.reference()?, r.reference()?);
            match r.done() {
                Ok(()) => Body::FaceSet { faces, parameter },
                Err(_) => Body::Undecoded,
            }
        }
        SKETCH_ITEMS => {
            r.head_b()?;
            match r.refs(2) {
                Ok(items) => Body::SketchItems { items },
                Err(_) => Body::Undecoded,
            }
        }
        PATTERN_POINTS => {
            r.head_b()?;
            match r.refs(2) {
                Ok(points) => Body::PatternPoints { points },
                Err(_) => Body::Undecoded,
            }
        }
        NOTES => {
            r.head_b()?;
            match r.refs(2) {
                Ok(items) => Body::Notes { items },
                Err(_) => Body::Undecoded,
            }
        }
        // points of the drawn dimension, and at the end what it measures
        SIZE_NOTE => {
            let mut e = r.at_end(5)?;
            let at = |i: usize| -> Option<f64> {
                let from = 22 + 8 * i;
                let bytes = r.c.data.get(from..from + 8)?;
                let v = f64::from_le_bytes(bytes.try_into().ok()?);
                (v.abs() < 1e6).then_some(v)
            };
            let point = |i: usize| Some([at(i)?, at(i + 1)?, at(i + 2)?]);
            Body::SizeNote {
                measure: e.c.u8()?,
                parameter: e.reference()?,
                points: point(0).zip(point(3)).map(|(a, b)| [a, b]),
            }
        }
        LEFT_OUT_COPIES => {
            r.head_a()?;
            // before the list: no u32 0xFFFFFFFF (files up to 2018), one (2019) or two (2022)
            let mut kind = r.c.u16()?;
            let mut empty = 0;
            while (kind, r.c.u16()?) == (0xFFFF, 0xFFFF) && empty < 4 {
                kind = r.c.u16()?;
                empty += 1;
            }
            let n = r.c.u32()? as usize;
            if kind != 4 || n > r.c.data.len() {
                Body::Undecoded
            } else {
                if n > 0 {
                    r.skip(8)?;
                }
                let mut copies = Vec::with_capacity(n);
                for _ in 0..n {
                    copies.push((r.c.u32()?, r.c.u32()?));
                }
                Body::LeftOutCopies { copies }
            }
        }
        LOFT_SECTIONS => {
            r.head_b()?;
            let sections = r.refs(2)?;
            r.done()?;
            Body::LoftSections { sections }
        }
        LOFT_SECTION => {
            r.head_b()?;
            r.reference()?;
            r.skip(1)?;
            let condition = r.reference()?;
            let weight = r.reference()?;
            let angle = r.reference()?;
            // u32 0, an empty list of kind 7, a u32, a boolean (none on a rail)
            r.skip(20)?;
            r.done()?;
            Body::LoftSection {
                condition,
                weight,
                angle,
            }
        }
        CORNER_TIE => {
            r.head_b()?;
            Body::FlangeSets { sets: r.refs(2)? }
        }
        CONTOUR => Body::Contour { radius: r.at_end(28)?.reference()? },
        CONTOUR_CHAIN => {
            r.head_as()?;
            let [thickness, bound, section] = [r.reference()?, r.reference()?, r.reference()?];
            // a boolean, the direction, the sheet it is joined to, the bend radius
            r.skip(16)?;
            Body::ContourChain { thickness, bound, section, side: r.reference()? }
        }
        CONTOUR_REACH => {
            let mut e = r.at_end(16)?;
            Body::ContourReach {
                bound: e.reference()?,
                distance: e.reference()?,
                turned: e.reference()?,
                symmetric: e.reference()?,
            }
        }
        FOLD_LINES => {
            r.head_b()?;
            Body::FoldLines { lines: r.refs(2)? }
        }
        FLANGE_STRETCHES => {
            r.head_b()?;
            Body::FlangeStretches { stretches: r.refs(2)? }
        }
        FLANGE_STRETCH => {
            r.head_b()?;
            let edge = r.reference()?;
            let mut point = || Ok::<_, Error>([r.f64()?, r.f64()?, r.f64()?]);
            Body::FlangeStretch { edge, ends: [point()?, point()?] }
        }
        BEND_RELIEF => {
            r.head_b()?;
            r.skip(4)?; // a boolean
            Body::BendRelief { width: r.reference()?, depth: r.reference()?, shape: r.reference()? }
        }
        SHEET_RULE => {
            r.head_as()?;
            r.skip(8)?; // the thickness and the bend radius
            let shape = r.reference()?;
            Body::BendRelief { shape, width: r.reference()?, depth: r.reference()? }
        }
        CHOICE => Body::Choice(r.at_end(4)?.u32()? >> 16),
        FLANGE_EDGES => {
            r.head_b()?;
            Body::FlangeSet {
                edges: r.reference()?,
            }
        }
        FLANGE => {
            r.head_as()?;
            let [height, angle, thickness] = [r.reference()?, r.reference()?, r.reference()?];
            r.reference()?;
            // the width of a bend relief
            r.reference()?;
            let edge = r.reference()?;
            // the body stands here in older files; the list of the corners ends the nodes
            let mut planes = Vec::new();
            let corners = loop {
                let word = r.u32()?;
                if word == 0x3000_0002 {
                    let n = r.u32()? as usize;
                    r.skip(8)?;
                    if n > 64 {
                        return err(format!("{n} corners"));
                    }
                    break (0..n).map(|_| r.reference()).collect::<Result<_, _>>()?;
                }
                if planes.len() == 8 {
                    return err("the corners of the flange were not found".to_string());
                }
                planes.push(word & 0x7FFF_FFFF);
            };
            r.reference()?;
            let radius = r.reference()?;
            r.reference()?;
            let (position, datum) = (r.u32()?, r.u32()?);
            r.skip(1)?;
            r.reference()?;
            r.reference()?;
            let section = r.reference()?;
            Body::Flange {
                height,
                angle,
                thickness,
                edge,
                planes,
                corners,
                radius,
                position,
                datum,
                section,
            }
        }
        LOFT_SECTION_PATCH => {
            r.head_a()?;
            r.skip(4)?;
            let section = r.reference()?;
            let patch = r.reference()?;
            r.done()?;
            Body::LoftSectionPatch { section, patch }
        }
        SPLIT_BODY => {
            r.head_b()?;
            match r.refs(2) {
                Ok(bodies) => Body::Bodies { bodies },
                Err(_) => Body::Undecoded,
            }
        }
        SCULPT_TOOLS => {
            r.head_b()?;
            match r.refs(2) {
                Ok(tools) => Body::SculptTools { tools },
                Err(_) => Body::Undecoded,
            }
        }
        SCULPT_TOOL => {
            let mut e = r.at_end(8)?;
            Body::SculptTool {
                surface: e.reference()?,
                side: e.reference()?,
            }
        }
        BODIES => {
            r.head_b()?;
            match r.refs(2) {
                Ok(bodies) => Body::Bodies { bodies },
                Err(_) => Body::Undecoded,
            }
        }
        THREAD_NOTE => {
            r.skip(14 + lp)?;
            let owner = r.reference()?;
            r.skip(8)?;
            r.c.text16()?;
            Body::ThreadNote {
                owner,
                designation: r.c.text16()?,
                tapered: false,
            }
        }
        PIPE_THREAD_NOTE => {
            r.skip(14 + lp)?;
            let owner = r.reference()?;
            r.skip(8)?;
            // the size, the pitch, the standard
            for _ in 0..3 {
                r.c.text16()?;
            }
            r.skip(20)?;
            Body::ThreadNote {
                owner,
                designation: r.c.text16()?,
                tapered: true,
            }
        }
        EDGE_ITEM => {
            r.head_b()?;
            let n = r.list_count(2)?;
            Body::EdgeItem {
                ids: (0..n).map(|_| r.u32()).collect::<Result<_, _>>()?,
            }
        }
        EDGE_ID => {
            r.head_a()?;
            Body::EdgeId {
                key: r.at_end(r.layout.edge_key)?.reference()?,
            }
        }
        FACE_ITEM => {
            r.head_b()?;
            let n = r.list_count(2)?;
            Body::FaceItem {
                ids: (0..n).map(|_| r.u32()).collect::<Result<_, _>>()?,
            }
        }
        // from the end: reference; n × (reference table, u32 key); u32 n; (reference table,
        // u32 key of the face) (FORMAT.md "Extrude")
        FACE_ID => {
            r.head_a()?;
            let data = r.c.data;
            let len = data.len();
            let u = |k: usize| u32::from_le_bytes([data[k], data[k + 1], data[k + 2], data[k + 3]]);
            let mut found = Vec::new();
            let mut n = 0;
            while 16 + 8 * n <= len {
                let q = len - 8 - 8 * n;
                if u(q) as usize == n {
                    let refs: Vec<u32> = std::iter::once(u(q - 8))
                        .chain((0..n).map(|i| u(q + 4 + 8 * i)))
                        .collect();
                    if refs
                        .iter()
                        .all(|r| r & 0x8000_0000 != 0 && r & 0x7FFF_FFFF == refs[0] & 0x7FFF_FFFF)
                    {
                        found.push((u(q - 8) & 0x7FFF_FFFF, u(q - 4)));
                    }
                }
                n += 1;
            }
            match found[..] {
                [(table, key)] => Body::FaceId { table, key },
                _ => Body::Undecoded,
            }
        }
        NAME_TABLE => {
            r.skip(6)?;
            r.reference()?;
            r.u32()?;
            let n = r.u32()?;
            let mut entries: Vec<(u32, u32)> = Vec::new();
            for _ in 0..n {
                let key = r.u32()?;
                let value = r.reference()?;
                match entries.iter_mut().find(|(k, _)| *k == key) {
                    Some(e) => e.1 = value,
                    None => entries.push((key, value)),
                }
            }
            Body::NameTable { entries }
        }
        NAME_ENTRY | NAME_ENTRY_F4 => {
            r.skip(6)?;
            r.u32()?;
            r.refs(2)?;
            r.skip(28)?;
            r.skip(17)?;
            let n = r.list_count(2)?;
            let makers = (0..n)
                .map(|_| Ok((r.u32()?, r.u32()?)))
                .collect::<Result<Vec<_>, Error>>()?;
            for _ in 0..r.u32()? {
                r.skip(9)?;
            }
            let n = r.list_count(2)?;
            r.skip(n.saturating_mul(8))?;
            r.skip(12)?;
            Body::NameEntry {
                makers,
                entity: r.u32()?,
                kind: r.u32()?,
            }
        }
        NAME_EDGE_BETWEEN => {
            r.skip(6)?;
            r.u32()?;
            r.refs(2)?;
            r.skip(28)?;
            r.skip(17)?;
            let n = r.list_count(2)?;
            r.skip(n.saturating_mul(8))?;
            for _ in 0..r.u32()? {
                r.skip(9)?;
            }
            let n = r.u32()?;
            if n > 16 {
                return err(format!("an edge between {n} faces"));
            }
            let faces = (0..n)
                .map(|_| Ok((r.reference()?, r.u32()?)))
                .collect::<Result<Vec<_>, Error>>()?;
            r.done()?;
            Body::NameEdgeBetween { faces }
        }
        NAME_FACE | NAME_FACE_06 | NAME_BLEND_FACE | NAME_BLEND_FACE_8E => {
            r.skip(6)?;
            r.u32()?;
            r.refs(2)?;
            r.skip(28)?;
            let n = r.list_count(2)?;
            let makers = (0..n)
                .map(|_| Ok((r.u32()?, r.u32()?)))
                .collect::<Result<Vec<_>, Error>>()?;
            let steps = r.u32()? as usize;
            if steps > 64 {
                return err(format!("a face name with {steps} steps"));
            }
            r.skip(steps * 8)?;
            match type_id {
                NAME_FACE | NAME_FACE_06 => {
                    r.u32()?;
                    Body::NameFace {
                        makers,
                        entity: r.u32()?,
                        kind: r.u32()?,
                    }
                }
                NAME_BLEND_FACE => {
                    let key = r.u32()?;
                    r.done()?;
                    Body::NameBlendFace {
                        makers,
                        keys: vec![key],
                    }
                }
                _ => {
                    // how many edges were blended as one, then their keys
                    let along = r.c.u8()?;
                    let n = r.u32()?;
                    if n > 64 {
                        return err(format!("a blend face of {n} edges"));
                    }
                    let keys = (0..n).map(|_| r.u32()).collect::<Result<Vec<_>, Error>>()?;
                    Body::NameBlendFace {
                        makers,
                        keys: if along == 1 { keys } else { Vec::new() },
                    }
                }
            }
        }
        DISTANCE | ANGLE => {
            let (parameter, parameter_is_ref) = r.head_constraint()?;
            r.u32()?;
            Body::Constraint {
                parameter,
                parameter_is_ref,
                items: vec![r.reference()?, r.reference()?],
            }
        }
        SPLINE_PART => Body::SplinePart {
            spline: r.at_end(8)?.reference()?,
        },
        SKETCH_PATTERN_LINK => Body::SketchPatternPart {
            of: r.at_end(4)?.reference()?,
        },
        SKETCH_PATTERN_ANGLE => Body::SketchPatternPart {
            of: r.at_end(39)?.reference()?,
        },
        SKETCH_CIRCULAR | SKETCH_RECTANGULAR => {
            let circular = type_id == SKETCH_CIRCULAR;
            r.head_as()?;
            let n = r.list_count(6)?;
            let members = (0..n)
                .map(|_| Ok((r.reference()?, r.reference()?)))
                .collect::<Result<_, Error>>()?;
            let sketch = r.reference()?;
            r.refs(2)?;
            r.skip(3)?;
            let rows = if circular { 1 } else { r.u32()? };
            let per_row = r.u32()?;
            let total = rows as usize * per_row as usize;
            if total > r.c.data.len() {
                return err(format!("a sketch pattern of {total} copies"));
            }
            let groups = (0..total).map(|_| r.reference()).collect::<Result<_, _>>()?;
            let mut p = SketchPattern {
                sketch,
                circular,
                members,
                groups,
                per_row,
                around: 0,
                lines: [0; 2],
                senses: [1; 2],
                values: [0; 2],
                steps: [0; 2],
                counts: [0; 2],
            };
            let ways = if circular { 1 } else { 2 };
            if circular {
                p.around = r.reference()?;
            } else {
                p.lines = [r.reference()?, r.reference()?];
            }
            for sense in &mut p.senses[..ways] {
                *sense = r.u32()? as i32;
            }
            for value in &mut p.values[..ways] {
                *value = r.reference()?;
            }
            for step in &mut p.steps[..ways] {
                *step = r.reference()?;
            }
            // (a flag for each direction between, of 1 byte or 8, that repeats its sense)
            let mut end = r.at_end(12 * ways)?;
            for count in &mut p.counts[..ways] {
                *count = end.reference()?;
            }
            Body::SketchPattern(p)
        }
        HORIZONTAL_DISTANCE | VERTICAL_DISTANCE => {
            // the header's parameter field is not a reference here; the parameter follows the points
            r.head_constraint()?;
            let items = vec![r.reference()?, r.reference()?];
            Body::Constraint {
                parameter: r.reference()?,
                parameter_is_ref: true,
                items,
            }
        }
        DIAMETER | RADIUS | ARC_LENGTH => {
            let (parameter, parameter_is_ref) = r.head_constraint()?;
            Body::Constraint {
                parameter,
                parameter_is_ref,
                items: vec![r.at_end(20)?.reference()?],
            }
        }
        _ => match constraint_arity(type_id) {
            Some(count) => {
                let (parameter, parameter_is_ref) = r.head_constraint()?;
                Body::Constraint {
                    parameter,
                    parameter_is_ref,
                    items: (0..count)
                        .map(|_| r.reference())
                        .collect::<Result<_, _>>()?,
                }
            }
            None => return Ok(None),
        },
    }))
}

/// Health of the decoding: how much of the design segment was understood.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Health {
    pub nodes: usize,
    pub decoded: usize,
    pub failed: usize,
    pub failed_types: Vec<String>,
    pub unnamed_types: usize,
}

/// What was typed for the placement of whole bodies, by node number (FORMAT.md "Move body,
/// direct edit"): parameters, an axis, a work point, a boolean.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placed {
    /// The ways along x, y and z.
    Drag { by: [u32; 3] },
    /// The angle about an axis, which goes through `point` where one is named.
    Turn {
        angle: u32,
        axis: u32,
        point: Option<u32>,
    },
    /// The ways along three axes of their own.
    Move { by: [u32; 3] },
    /// The factors about a point; `uniform`: the first holds for all directions.
    Scale {
        point: u32,
        factors: [u32; 3],
        uniform: u32,
    },
}

/// All nodes of the design segment, decoded where a layout is known.
pub struct Model<'a> {
    pub layout: &'a Layout,
    raw: &'a [RawNode],
    records: Vec<Option<Record>>,
    /// node number -> message
    pub failed: BTreeMap<u32, String>,
    unnamed: BTreeSet<String>,
    /// Placed block of a sketch -> its curves, as curves of that sketch.
    block_curves: BTreeMap<u32, Vec<u32>>,
}

impl<'a> Model<'a> {
    /// The bytes of the first node of the type `type_id`, decoded or not.
    pub fn bytes_of(&self, type_id: &str) -> Option<&'a [u8]> {
        self.raw
            .iter()
            .find(|n| n.type_id == type_id)
            .map(|n| n.data.as_slice())
    }

    /// The sketch of the open curves that the profile `patch` was closed from, and the
    /// identifier of the body in the store of sketch curves that is the closed outline
    /// (FORMAT.md "Profiles closed at the solid").
    pub fn closed_from_open(&self, patch: u32) -> Option<(u32, i32)> {
        let reader = |number: u32, type_id: &str| {
            let node = self.raw.get((number as usize).checked_sub(1)?)?;
            (node.type_id == type_id).then(|| Reader::new(&node.data, self.layout))
        };
        let bound = |r: &mut Reader| -> Result<(u32, [u32; 2]), Error> {
            r.head_as()?;
            for _ in 0..3 {
                r.refs(2)?;
            }
            r.skip(8)?;
            Ok((r.reference()?, [r.reference()?, r.reference()?]))
        };
        let (sketch, _) = self
            .raw
            .iter()
            .filter(|n| n.type_id == OPEN_BOUND)
            .filter_map(|n| bound(&mut Reader::new(&n.data, self.layout)).ok())
            .find(|(_, patches)| patch != 0 && patches[1] == patch)?;
        let Body::Patch { paths } = &self.get_as(patch, PATCH)?.body else {
            return None;
        };
        let &[path] = paths.as_slice() else {
            return None;
        };
        let mut r = reader(path, PATH)?;
        r.head_b().ok()?;
        let body = r.reference().ok()?;
        let node = reader(body, crate::brep::BODY_NODE)?;
        let (_, _, id) = crate::layouts::body_descriptor(node.c.data)?;
        (self.type_of(sketch) == Some(SKETCH)).then_some((sketch, id))
    }

    /// The body of curves that is the outline of a loft's section (FORMAT.md "Loft").
    pub fn section_outline(&self, section: u32) -> Option<i32> {
        self.body_of_curves(section, LOFT_SECTION)
    }

    /// The body of curves that is the path of a sweep drawn in no 2D sketch (FORMAT.md
    /// "Sweep").
    pub fn path_of_the_model(&self, path: u32) -> Option<i32> {
        self.body_of_curves(path, MODEL_CURVES)
    }

    fn body_of_curves(&self, node: u32, type_id: &str) -> Option<i32> {
        let reader = |number: u32, type_id: &str| {
            let node = self.raw.get((number as usize).checked_sub(1)?)?;
            (node.type_id == type_id).then(|| Reader::new(&node.data, self.layout))
        };
        let mut r = reader(node, type_id)?;
        r.head_b().ok()?;
        let node = reader(r.reference().ok()?, crate::brep::BODY_NODE)?;
        Some(crate::layouts::body_descriptor(node.c.data)?.2)
    }

    /// The sketch and the loops of the open curves a rib is drawn with; `patch`: its profile of
    /// the curves as drawn (FORMAT.md "Rib").
    pub fn open_curves(&self, patch: u32) -> Option<(u32, Vec<u32>)> {
        let bound = |r: &mut Reader| -> Result<(u32, u32, Vec<u32>), Error> {
            r.head_as()?;
            let mut loops = Vec::new();
            for _ in 0..3 {
                loops.extend(r.refs(2)?);
            }
            r.skip(8)?;
            Ok((r.reference()?, r.reference()?, loops))
        };
        let (sketch, _, mut loops) = self
            .raw
            .iter()
            .filter(|n| n.type_id == OPEN_BOUND)
            .filter_map(|n| bound(&mut Reader::new(&n.data, self.layout)).ok())
            .find(|(_, drawn, _)| patch != 0 && *drawn == patch)?;
        loops.retain(|&l| self.type_of(l) == Some(LOOP));
        (self.type_of(sketch) == Some(SKETCH)).then_some((sketch, loops))
    }

    pub fn new(raw: &'a [RawNode], layout: &'a Layout) -> Self {
        let mut records = Vec::with_capacity(raw.len());
        let mut failed = BTreeMap::new();
        let mut unnamed = BTreeSet::new();
        for n in raw {
            let mut r = Reader::new(&n.data, layout);
            records.push(match decode(&n.type_id, &mut r) {
                Ok(Some(body)) => Some(Record {
                    number: n.number,
                    type_id: n.type_id.clone(),
                    index: r.index,
                    body,
                }),
                Ok(None) => {
                    unnamed.insert(n.type_id.clone());
                    Some(Record {
                        number: n.number,
                        type_id: n.type_id.clone(),
                        index: None,
                        body: Body::Undecoded,
                    })
                }
                Err(Error::Format(e)) => {
                    failed.insert(n.number, format!("{}: {e}", n.type_id));
                    None
                }
            });
        }
        let mut model = Model {
            layout,
            raw,
            records,
            failed,
            unnamed,
            block_curves: BTreeMap::new(),
        };
        if !layout.bound_sketch {
            model.sketches_of_bounds();
        }
        model.draw_blocks();
        model
    }

    /// Adds the entities of the placed sketch blocks to the sketches they are placed in, under
    /// node numbers after the file's own.
    fn draw_blocks(&mut self) {
        let added = crate::blocks::added(self, self.raw.len() as u32 + 1);
        for (sketch, new) in added.entities {
            if let Some(Some(Record { body: Body::Sketch { entities, .. }, .. })) =
                self.records.get_mut(sketch as usize - 1)
            {
                entities.extend(new);
            }
        }
        for r in self.records.iter_mut().flatten() {
            if let Body::Constraint { items, .. } = &mut r.body {
                for item in items {
                    *item = *added.named.get(item).unwrap_or(item);
                }
            }
        }
        self.block_curves = added.curves;
        self.records.extend(added.records.into_iter().map(Some));
    }

    /// The curves of the sketch that a sketch block placed in it stands for; none when they are
    /// not carried over.
    pub fn block_curves(&self, placed: u32) -> Option<&[u32]> {
        self.block_curves.get(&placed).map(Vec::as_slice)
    }

    /// The sketch of each bound that does not name it: the one its loops' pieces are in, when
    /// they all name the same.
    fn sketches_of_bounds(&mut self) {
        for i in 0..self.records.len() {
            let Some(Body::Bound { loops, .. }) = self.records[i].as_ref().map(|r| &r.body) else {
                continue;
            };
            let mut named = loops
                .iter()
                .filter_map(|&l| match self.get(l).map(|r| &r.body) {
                    Some(Body::Loop { items, .. }) => Some(items),
                    _ => None,
                })
                .flatten()
                .filter_map(|&item| self.get(item)?.sketch());
            let first = named.next();
            let one = named.all(|s| Some(s) == first);
            if let (Some(found), true, Some(Body::Bound { sketch, .. })) =
                (first, one, self.records[i].as_mut().map(|r| &mut r.body))
            {
                *sketch = found;
            }
        }
    }

    /// The decoded record with that node number, or `None`.
    pub fn get(&self, number: u32) -> Option<&Record> {
        let r = self
            .records
            .get((number as usize).checked_sub(1)?)?
            .as_ref()?;
        (r.body != Body::Undecoded).then_some(r)
    }

    /// The decoded record with that node number when it is of the given type.
    pub fn get_as(&self, number: u32, type_id: &str) -> Option<&Record> {
        self.get(number).filter(|r| r.type_id == type_id)
    }

    pub fn type_of(&self, number: u32) -> Option<&'a str> {
        let i = (number as usize).checked_sub(1)?;
        match self.raw.get(i) {
            Some(n) => Some(n.type_id.as_str()),
            // an entity of a placed sketch block
            None => {
                let id = self.records.get(i)?.as_ref()?.type_id.as_str();
                [POINT, LINE, CIRCLE, ELLIPSE, FIT_SPLINE, CURVE, ENTITY_ATTRIBUTE]
                    .into_iter()
                    .find(|&t| t == id)
            }
        }
    }

    /// Whether a feature node is switched off: bit 0x4 of the flags of its header A
    /// (FORMAT.md "Features that are not in the body").
    pub fn switched_off(&self, number: u32) -> bool {
        (number as usize)
            .checked_sub(1)
            .and_then(|i| self.raw.get(i))
            .and_then(|n| n.data.get(10))
            .is_some_and(|flags| flags & 0x04 != 0)
    }

    /// Whether the file shows a sketch (2D or 3D): bit [`layouts::SKETCH_SHOWN`] of the flags
    /// of its header A (FORMAT.md "Sketch", "Shown or hidden"). None when the node is not there.
    pub fn sketch_shown(&self, number: u32) -> Option<bool> {
        let data = &self.raw.get((number as usize).checked_sub(1)?)?.data;
        let flags = u32::from_le_bytes(data.get(10..14)?.try_into().ok()?);
        Some(flags & crate::layouts::SKETCH_SHOWN != 0)
    }

    /// The numbers of the nodes of a type, decoded or not, in node order.
    pub fn numbers_of<'s>(&'s self, type_id: &'s str) -> impl Iterator<Item = u32> + 's {
        self.raw
            .iter()
            .filter(move |n| n.type_id == type_id)
            .map(|n| n.number)
    }

    /// The bytes of a node as they lie in the file, decoded or not.
    pub fn bytes(&self, number: u32) -> Option<&'a [u8]> {
        Some(self.raw.get((number as usize).checked_sub(1)?)?.data.as_slice())
    }

    /// The `index` (header A) of a node that has no decoder, such as a body node.
    pub fn index_of(&self, number: u32) -> Option<u32> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        let at = self.layout.head_a() - 4;
        Some(u32::from_le_bytes(n.data.get(at..at + 4)?.try_into().ok()?))
    }

    /// The vector of a direction node (`ce52df40`).
    pub fn direction(&self, number: u32) -> Option<[f64; 3]> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        if n.type_id != DIRECTION {
            return None;
        }
        let mut r = Reader::new(&n.data, self.layout).at_end(24).ok()?;
        let v = (0..3)
            .map(|_| r.f64())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some(three(&v))
    }

    /// The path a pattern's copies stand along (`a5977baa`).
    pub fn pattern_path(&self, number: u32) -> Option<PatternPath> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        if n.type_id != PATTERN_PATH && n.type_id != PATTERN_PATH_BOUND {
            return None;
        }
        // the header is four bytes longer in newer releases: the one that ends at the node's end
        [4, 8].into_iter().find_map(|more| {
            let mut r = Reader::new(&n.data, self.layout);
            r.skip(self.layout.head_a() + more).ok()?;
            self.pattern_path_at(&mut r).ok().flatten()
        })
    }

    fn pattern_path_at(&self, r: &mut Reader) -> Result<Option<PatternPath>, Error> {
        let reversed = r.reference()?;
        r.reference()?; // the work point it starts at
        let count = r.u32()?;
        let mut curves = Vec::new();
        for _ in 0..count {
            r.skip(2)?;
            let numbers = match r.u32()? {
                0x17 => 6,
                0x0b => 12,
                _ => return Ok(None),
            };
            let v = (0..numbers).map(|_| r.f64()).collect::<Result<Vec<_>, _>>()?;
            curves.push(match numbers {
                6 => PathCurve::Line {
                    start: three(&v),
                    vector: three(&v[3..]),
                },
                _ => PathCurve::Arc {
                    centre: three(&v),
                    axis: three(&v[3..]),
                    x: three(&v[6..]),
                    radius: v[9],
                    range: (v[10], v[11]),
                },
            });
        }
        let start = (0..3).map(|_| r.f64()).collect::<Result<Vec<_>, _>>()?;
        r.skip(1)?;
        r.reference()?; // the bound of the path in its sketch
        Ok((r.skip(1).is_err() && !curves.is_empty()).then(|| PatternPath {
            reversed,
            curves,
            start: three(&start),
        }))
    }

    /// The work point (`ce52df3e`) a feature is placed by, one that no sketch curve names: its
    /// position (cm).
    pub fn work_point(&self, number: u32) -> Option<[f64; 3]> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        if n.type_id != WORK_POINT {
            return None;
        }
        // before the two empty lists it ends with
        let mut r = Reader::new(&n.data, self.layout).at_end(24 + 16).ok()?;
        let v = (0..3)
            .map(|_| r.f64())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        for _ in 0..2 {
            if r.list_count(2).ok()? != 0 {
                return None;
            }
        }
        Some(three(&v))
    }

    /// The transforms in a feature's list of placements.
    pub fn placements(&self, number: u32) -> Option<Vec<u32>> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        if n.type_id != PLACEMENTS {
            return None;
        }
        let mut r = Reader::new(&n.data, self.layout);
        r.head_b().ok()?;
        r.refs(2).ok()
    }

    /// What was typed for `transform`: the node of a placement that names it. Its fields
    /// stand at the same distance from its end in every release.
    pub fn placed_by(&self, transform: u32) -> Option<Placed> {
        self.raw.iter().find_map(|n| {
            // the transform and the other references, by their distance from the end
            let (at, others): (usize, &[usize]) = match n.type_id.as_str() {
                FREE_DRAG => (16, &[12, 8, 4]),
                TURN_ABOUT_LINE => (13, &[9, 5]),
                SCALING => (4, &[32, 20, 16, 12, 8]),
                DIRECT_TURN => (8, &[29, 25, 17]),
                DIRECT_MOVE => (4, &[34, 30, 26]),
                _ => return None,
            };
            let from_end = |distance: usize| {
                let mut r = Reader::new(&n.data, self.layout).at_end(distance).ok()?;
                r.reference().ok()
            };
            if from_end(at)? != transform {
                return None;
            }
            let v = others
                .iter()
                .map(|&d| from_end(d))
                .collect::<Option<Vec<u32>>>()?;
            Some(match n.type_id.as_str() {
                FREE_DRAG => Placed::Drag {
                    by: [v[0], v[1], v[2]],
                },
                TURN_ABOUT_LINE => Placed::Turn {
                    angle: v[0],
                    axis: v[1],
                    point: None,
                },
                SCALING => Placed::Scale {
                    point: v[0],
                    factors: [v[1], v[2], v[3]],
                    uniform: v[4],
                },
                DIRECT_TURN => Placed::Turn {
                    angle: v[2],
                    axis: v[1],
                    point: Some(v[0]),
                },
                _ => Placed::Move {
                    by: [v[0], v[1], v[2]],
                },
            })
        })
    }

    /// The cylinder (`528a064a`) a generated gear stands on: a point of its axis, its axis
    /// and its radius (cm).
    pub fn cylinder(&self, number: u32) -> Option<([f64; 3], [f64; 3], f64)> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        if n.type_id != CYLINDER {
            return None;
        }
        let mut r = Reader::new(&n.data, self.layout).at_end(136).ok()?;
        let v = (0..8)
            .map(|_| r.f64())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some((three(&v[..3]), three(&v[5..]), v[3]))
    }

    /// Every record, decoded or not, in node order.
    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.records.iter().flatten()
    }

    /// The decoded records of the given types, in node order.
    pub fn of_type<'s>(&'s self, types: &'s [&str]) -> impl Iterator<Item = &'s Record> + 's {
        self.records()
            .filter(move |r| r.body != Body::Undecoded && types.contains(&r.type_id.as_str()))
    }

    /// Whether a type has a decoder.
    pub fn known_type(type_id: &str) -> bool {
        const KNOWN: [&str; 105] = [
            BEND_RELIEF,
            SHEET_RULE,
            CHOICE,
            BLOCK_ENTITY,
            BLOCK,
            PLACED_BLOCK,
            BLOCK_NUMBERS,
            BLOCK_NUMBER,
            FLANGE_STRETCHES,
            FLANGE_STRETCH,
            CONTOUR,
            CONTOUR_CHAIN,
            CONTOUR_REACH,
            FOLD_LINES,
            FOLD_POSITION,
            CORNER_TIE,
            FLANGE_EDGES,
            FLANGE,
            ELLIPSE,
            FIT_SPLINE,
            CURVE,
            OFFSET_CURVE,
            LOFT_SECTIONS,
            LOFT_SECTION,
            LOFT_SECTION_PATCH,
            LOFT_CONDITION,
            LOFT_KIND,
            SPLIT_KIND,
            SPLIT_TOOL,
            SPLIT_SIDE,
            PLATE_SIDE,
            SPLIT_BODY,
            SCULPT_TOOLS,
            SCULPT_TOOL,
            SCULPT_SIDE,
            LEFT_OUT_COPIES,
            BODIES,
            PATH_BOUND,
            SWEEP_KIND,
            SWEEP_ORIENTATION,
            SWEEP_SETTING,
            SHELL_SIDE,
            FACE_COLLECTION,
            THICKNESS_SETS,
            FACE_SET,
            SIZE_NOTE,
            NOTES,
            RECTANGULAR_PATTERN,
            CIRCULAR_PATTERN,
            SKETCH_PATTERN,
            PATTERN_POINTS,
            SKETCH_ITEMS,
            INT_PARAMETER,
            INT_LINK,
            EDGE_DIRECTION,
            CHAMFER_KIND,
            UNIT,
            PARAMETER,
            FORMULA_NUMBER,
            FORMULA_PARAMETER,
            SKETCH,
            TRANSFORM,
            FACE_PLACEMENT,
            POINT,
            LINE,
            CIRCLE,
            ENTITY_ATTRIBUTE,
            PROJECTION_LINK,
            LABEL,
            FEATURE,
            MIRROR,
            PLANE,
            FACE_SURFACE,
            FACE_ITEM,
            FACE_ID,
            OPERATION,
            EXTENT,
            BOOLEAN,
            DIRECTION,
            AXIS,
            REVOLVE_SIDE,
            REVOLVE_SETTING,
            COIL_KIND,
            PATCH,
            BOUND,
            TEXT,
            TEXT_OUTLINE,
            LOOP,
            ENTITY_REFERENCE,
            FILLET_SETS,
            FILLET_SET,
            FACE_FILLET_SIDES,
            FACE_FILLET_SIDE,
            FACE_FILLET_FACE,
            EDGE_COLLECTION,
            EDGE_ITEM,
            EDGE_ID,
            NAME_TABLE,
            NAME_ENTRY,
            NAME_ENTRY_F4,
            NAME_EDGE_BETWEEN,
            NAME_FACE,
            NAME_FACE_06,
            NAME_BLEND_FACE,
            NAME_BLEND_FACE_8E,
        ];
        KNOWN.contains(&type_id) || is_dimension(type_id) || constraint_arity(type_id).is_some()
    }

    /// The sketch of a sketch curve of a type that has no decoder, read from the shared header.
    pub fn sketch_by_header(&self, number: u32) -> Option<u32> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        let mut r = Reader::new(&n.data, self.layout);
        r.head_bf().ok()?;
        r.reference().ok()
    }

    /// The entity references of a constraint of a type without a decoder, read after the
    /// constraint header: `count` references, or `None` when the node is too short.
    pub fn constraint_refs(
        &self,
        number: u32,
        skip: usize,
        count: usize,
    ) -> Option<(u32, bool, Vec<u32>)> {
        let n = self.raw.get((number as usize).checked_sub(1)?)?;
        let mut r = Reader::new(&n.data, self.layout);
        let (parameter, is_ref) = r.head_constraint().ok()?;
        r.skip(skip).ok()?;
        let items = (0..count)
            .map(|_| r.reference())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some((parameter, is_ref, items))
    }

    pub fn health(&self) -> Health {
        let undecoded = self.records().filter(|r| r.body == Body::Undecoded).count();
        let failed_types: BTreeSet<&str> = self
            .failed
            .keys()
            .filter_map(|&k| self.type_of(k))
            .collect();
        Health {
            nodes: self.raw.len(),
            decoded: self.raw.len() - self.failed.len() - undecoded,
            failed: self.failed.len(),
            failed_types: failed_types.into_iter().map(String::from).collect(),
            unnamed_types: self.unnamed.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::RawNode;
    use crate::layouts::Layout;

    fn node(type_id: &str, hex: &str) -> RawNode {
        let data = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        RawNode {
            number: 1,
            type_id: type_id.into(),
            data,
        }
    }

    /// What the sketch of `IPS40SeriesCutout1` of `M178-1004.ipt` holds.
    #[test]
    fn reads_the_items_of_an_ifeatures_sketch() {
        let raw = node(
            SKETCH_ITEMS,
            "00000000ce0100000000000000000300008064000000020000300d0000000d000000000000004f00\
             00804e000080360000804d000080320000804c0000804b0000803b00008049000080470000804200\
             00804000008031000080",
        );
        let layout = Layout::for_year(2016);
        let mut r = Reader::new(&raw.data, &layout);
        let Some(Body::SketchItems { items }) = decode(SKETCH_ITEMS, &mut r).unwrap() else {
            panic!("the list was not read");
        };
        assert_eq!(items, [79, 78, 54, 77, 50, 76, 75, 59, 73, 71, 66, 64, 49]);
    }

    /// Nodes of `conrod-brg.ipt` (2008), without the words that state their own offset.
    #[test]
    fn reads_nodes_with_offset_words() {
        let raw: Vec<RawNode> = [
            (
                PARAMETER,
                "000000002f000600000000000000000203001200000004000080160000001e00000022000000\
                 26000000020000006400300032000000b4000000b50000003333333333b310403333333333b3\
                 10400000ffff",
            ),
            (
                FORMULA_NUMBER,
                "000000003a0006000000fc0000000e0000003333333333b310400200",
            ),
            (
                POINT,
                "00000000210006000000b10000800002030012000000040000800f0000001e00000022000000\
                 26000000400000002e0000002800008036000000000000000000000000000000000000000200\
                 0030000000000200003000000000",
            ),
            // of `wrist_pin.ipt` and `ring-oill.ipt`
            (
                EDGE_ID,
                "000000007400060000008a0000800002000012000000040000802c0000001e000000ffffffff\
                 260000002a00000001050700008006000000020000000e000000020000001600000008000030\
                 0100000000000000190000000800003000000000600000003a000080000000002dac26ae33cd\
                 d311b58900902707c6f20300000001",
            ),
            (
                CIRCULAR_PATTERN,
                "00000000cd02060000000c0100800062000012000000040000803b0100001e00000001000000\
                 260000002a0000000300000002000030000000003a0000000000000042000000020000300100\
                 000001000000000000000c000080e9000080040100800700008002010080f6000080ea000080\
                 f70000800100000000000000000000000083000000f2000080f4000080ed000080ec000080f5\
                 00008000000000",
            ),
        ]
        .iter()
        .zip(1..)
        .map(|((type_id, hex), number)| {
            let hex: String = hex.split_whitespace().collect();
            let mut n = node(type_id, &hex);
            n.number = number;
            n.data = crate::layouts::without_offset_words(type_id, &n.data);
            n
        })
        .collect();
        let sizes: Vec<_> = raw.iter().map(|n| n.data.len()).collect();
        assert_eq!(sizes[..3], [58, 20, 62]);
        let layout = Layout::for_year(2008);
        assert!(layout.offset_words && !Layout::for_year(2011).offset_words);
        let model = Model::new(&raw, &layout);
        assert!(model.failed.is_empty(), "{:?}", model.failed);
        let body = |number| &model.get(number).unwrap().body;
        assert!(matches!(body(1), Body::Parameter { name, formula: 181, value, .. }
            if name == "d0" && *value == 4.175));
        assert!(matches!(body(2), Body::FormulaNumber));
        assert!(matches!(body(3), Body::Point { sketch: 40, x: 0.0, y: 0.0, reference: true }));
        assert!(matches!(body(4), Body::EdgeId { key: 3 }));
        assert!(matches!(body(5), Body::Pattern { features, head, tail }
            if features[..] == [12]
                && head[..] == [233, 260, 258, 246, 234, 247]
                && tail[..] == [0, 0, 0, 242, 244, 237, 236, 245, 0]));
    }

    /// Solids of a derived assembly, of `AV6_M.ipt` and `X95_corner_cube.ipt`: the body is the
    /// last reference, alone or after two others.
    #[test]
    fn reads_the_body_of_a_derived_solid() {
        let read = |year, hex: &str| {
            let n = node(DERIVED_SOLID, &hex.replace(' ', ""));
            let layout = Layout::for_year(year);
            let mut r = Reader::new(&n.data, &layout);
            decode(DERIVED_SOLID, &mut r).unwrap()
        };
        assert!(matches!(
            read(
                2019,
                "00000000490035000080006200000300008015000000fd0800000000000002000030010000000100\
                 00000000000009000080000000000500000031003100360037003000"
            ),
            Some(Body::DerivedSolid { body: 9 })
        ));
        assert!(matches!(
            read(
                2012,
                "000000005f005d00008000620000030000801f0000004200000000000000020000300300000003000000\
                 000000001c0000802300008009000080000000000e000000300030003000310031003400"
            ),
            Some(Body::DerivedSolid { body: 9 })
        ));
    }

    /// A number that is its own offset by chance stays: the 50 before the entities of the
    /// sketch of `Extrusion20` in `Pneumatics_Festo_13026684.ipt` (2009).
    #[test]
    fn keeps_a_number_that_is_its_own_offset() {
        let mut node = vec![0u8; 56];
        for at in [6usize, 18, 30, 38, 42, 46, 50] {
            node[at..at + 4].copy_from_slice(&(at as u32).to_le_bytes());
        }
        let left = |type_id| crate::layouts::without_offset_words(type_id, &node).len();
        assert_eq!((left(SKETCH), left(BOOLEAN)), (56 - 24, 56 - 28));
    }

    /// The nodes of sketch curves, put together here field by field (FORMAT.md "Ellipses and
    /// splines"): header BF, sketch, points, the curve tail of the release, then the curve.
    fn curve_node(type_id: &str, year: u32, tail: &[u8]) -> RawNode {
        let l = Layout::for_year(year);
        let mut d = vec![0u8; 6];
        let word = |d: &mut Vec<u8>, v: u32| d.extend(v.to_le_bytes());
        word(&mut d, 0x8000_0009); // first attribute
        word(&mut d, 0x0002_0200);
        d.extend(vec![0; l.content_pad]);
        word(&mut d, 0x8000_0003);
        word(&mut d, 7); // index
        d.extend(vec![0xff; l.header_pad]);
        word(&mut d, 0x0008_0040); // construction, reference
        word(&mut d, 0x8000_0020); // sketch
        d.extend([2, 0, 0, 0x30]);
        word(&mut d, 2);
        d.extend([0u8; 8]);
        word(&mut d, 0x8000_0021);
        word(&mut d, 0x8000_0022);
        if !l.curve_tail {
            // up to 2012 the shape follows the points
        } else if l.curve_counted {
            word(&mut d, 1);
            word(&mut d, 0);
            d.extend([2, 0, 0, 0x30, 0, 0, 0, 0]);
            d.extend([2, 0, 0, 0x30, 1, 0, 0, 0]);
            d.extend([0u8; 8]);
            word(&mut d, 0x8000_0030);
        } else {
            d.extend([2, 0, 0, 0x30, 0, 0, 0, 0]);
        }
        d.extend(tail);
        RawNode {
            number: 1,
            type_id: type_id.into(),
            data: d,
        }
    }

    fn numbers(count: u32, values: &[f64]) -> Vec<u8> {
        let mut d = Vec::new();
        for v in [count, count + 1, 8] {
            d.extend(v.to_le_bytes());
        }
        d.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        d
    }

    fn spline_block() -> Vec<u8> {
        let mut d = 2u32.to_le_bytes().to_vec();
        d.extend(1e-9f64.to_le_bytes());
        d.extend(numbers(6, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]));
        d.extend(numbers(3, &[1.0, 0.5, 1.0]));
        d.extend(numbers(3, &[0.0, 0.0, 1.0, 2.0, 3.0, 0.0]));
        d.extend(1e-12f64.to_le_bytes());
        d.extend([1, 0, 0, 0, 1, 0, 0, 0]);
        d.extend([0.0f64, 1.0].iter().flat_map(|v| v.to_le_bytes()));
        d
    }

    #[test]
    fn reads_ellipses_and_splines() {
        let curve = Nurbs {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            weights: vec![1.0, 0.5, 1.0],
            points: vec![[0.0, 0.0], [1.0, 2.0], [3.0, 0.0]],
        };
        for year in [2016, 2019, 2020, 2022, 2024] {
            let layout = Layout::for_year(year);
            // an ellipse: centre, direction, the two half-axes, closed
            let mut tail = 0x8000_0023u32.to_le_bytes().to_vec();
            tail.extend([0.6f64, 0.8, 4.0, 2.5].iter().flat_map(|v| v.to_le_bytes()));
            tail.push(0);
            let raw = [curve_node(ELLIPSE, year, &tail)];
            let m = Model::new(&raw, &layout);
            let want = Body::Ellipse {
                sketch: 0x20,
                points: vec![0x21, 0x22],
                center: 0x23,
                direction: [0.6, 0.8],
                radii: [4.0, 2.5],
                closed: false,
                construction: true,
                reference: true,
            };
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&want),
                "{year}: {:?}",
                m.failed
            );
            assert_eq!(m.get(1).and_then(|r| r.index), Some(7));

            // a spline with fit points: two handles, the order of its points, 8 bytes, the curve
            let mut tail = vec![0u8; 28];
            tail.extend([2, 0, 0, 0x30, 2, 0, 0, 0]);
            tail.extend([0u8; 8]);
            tail.extend([0, 0, 0, 0, 1, 0, 0, 0]);
            tail.extend([0u8; 8]);
            tail.extend(spline_block());
            tail.extend([9u8; 40]); // what follows the curve is not read
            let raw = [curve_node(FIT_SPLINE, year, &tail)];
            let m = Model::new(&raw, &layout);
            let spline = |curve: Option<Nurbs>, stored: u32| Body::Spline {
                sketch: 0x20,
                points: vec![0x21, 0x22],
                range: if curve.is_some() {
                    [0.0, 1.0]
                } else {
                    [0.0; 2]
                },
                curve,
                stored,
                construction: true,
                reference: true,
            };
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&spline(Some(curve.clone()), 0)),
                "{year}: {:?}",
                m.failed
            );

            // any other curve: in the node (kind 4), or in the store under a number (kind 5)
            let mut tail = [4u32, 0, 0]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<u8>>();
            tail.extend(spline_block());
            tail.extend(numbers(0, &[]));
            let raw = [curve_node(CURVE, year, &tail)];
            let m = Model::new(&raw, &layout);
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&spline(Some(curve.clone()), 0)),
                "{year}: {:?}",
                m.failed
            );
            let tail: Vec<u8> = [5u32, 0, 0x850]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            let raw = [curve_node(CURVE, year, &tail)];
            let m = Model::new(&raw, &layout);
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&spline(None, 0x850)),
                "{year}: {:?}",
                m.failed
            );
        }
    }

    /// `Shelf.ipt` #108 and the pattern of `Alu Angle 1x1x3.ipt`: a circular pattern of a line with
    /// its ends, and three points in a row.
    #[test]
    fn reads_the_patterns_of_a_sketch() {
        let nodes = [
            node(SKETCH_CIRCULAR, concat!(
                "000000005bb4000000000002000003000080a20b0000ffffffff06000030080000000000000000000000",
                "59000080730000805a00008073000080600000807300008061000080730000806d000080740000806e00",
                "0080740000806f0000807400008070000080740000801600008002000030000000000100010200000073",
                "0000807400008019000080010000006a0000806b0000800068000080fc8e7065959ef63f",
            )),
            node(SKETCH_RECTANGULAR, concat!(
                "0700000037ad00000000000200000300008016ee0000ffffffff0600003003000000100000001000000",
                "0f6020080f8020080fa020080fb0200809b010080f7020080950100800200003000000000000001010000",
                "0003000000f7020080f8020080fb020080e602008000000000ffffffff01000000ef020080f3020080f4",
                "020080000000000100ed020080f102008052b81e85eb51f43f52b81e85eb510440",
            )),
        ];
        let layout = Layout::for_year(2017);
        let m = Model::new(&nodes[..1], &layout);
        let Some(Body::SketchPattern(p)) = m.get(1).map(|r| &r.body) else {
            panic!("{:?}", m.failed);
        };
        assert!(p.circular && p.sketch == 22 && p.members.len() == 8);
        assert_eq!((p.members[0], p.around), ((0x59, 0x73), 0x19));
        assert_eq!((&p.groups[..], p.per_row), (&[0x73, 0x74][..], 2));
        assert_eq!((p.senses[0], p.values[0], p.steps[0], p.counts[0]), (1, 0x6a, 0x6b, 0x68));
        let m = Model::new(&nodes[1..], &layout);
        let Some(Body::SketchPattern(p)) = m.get(1).map(|r| &r.body) else {
            panic!("{:?}", m.failed);
        };
        assert!(!p.circular && p.sketch == 0x195);
        assert_eq!((&p.groups[..], p.per_row), (&[0x2f7, 0x2f8, 0x2fb][..], 3));
        assert_eq!((p.lines, p.senses), ([0x2e6, 0], [-1, 1]));
        assert_eq!((p.values, p.steps), ([0x2ef, 0x2f3], [0x2f4, 0]));
        assert_eq!(p.counts, [0x2ed, 0x2f1]);
    }

    /// The bytes of `M178-1001.ipt` (2017, 2022) and `Motherboard PCB.ipt` (2019), FORMAT.md
    /// "Patterns".
    #[test]
    fn reads_the_copies_a_pattern_leaves_out() {
        let cases = [
            (2017, "00000000e7020000000000020000030000809c0000000400003002000000000000000000000002000000020000000300000002000000", vec![(2, 2), (3, 2)]),
            (2019, "00000000199e00000000000200000300008089210000ffffffff040000300100000000000000000000000100000003000000", vec![(1, 3)]),
            (2022, "00000000e7020000000000020000030000809c000000ffffffffffffffff0400003002000000000000000000000002000000020000000300000002000000", vec![(2, 2), (3, 2)]),
            (2017, "00000000e7020000000000020000030000809c0000000400003000000000", vec![]),
        ];
        for (year, hex, copies) in cases {
            let (raw, layout) = ([node(LEFT_OUT_COPIES, hex)], Layout::for_year(year));
            let m = Model::new(&raw, &layout);
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&Body::LeftOutCopies { copies }),
                "{year}"
            );
        }
    }

    /// `Arm - effector hinge.ipt` (2016), the list of `Extrusion8`; `FlagPunch_Source.ipt`
    /// (2019), `1604946903179.ipt` (2021) and `5P.00.01.01-IB-VTP-Rudder-Split.ipt` (2024):
    /// from 2019 the header pad lies before the list (FORMAT.md "The bodies a feature works
    /// on").
    #[test]
    fn reads_the_bodies_a_feature_works_on() {
        let cases = [
            (2016, "00000000ac16000000000000000003000080b90000000200003001000000010000000000000042020080", vec![578]),
            (2019, "00000000110900000000000000004102008008000000ffffffff020000300100000001000000000000009b020080", vec![667]),
            (2021, "00000000a2050000000000000000030000805a000000ffffffffc6090000020000300100000001000000000000000a000080", vec![10]),
            (2024, "00000000b93b0000000002000000000000000300008092010000fffffffff30a0000020000300200000002000000100000007a0000807b000080", vec![122, 123]),
        ];
        for (year, hex, bodies) in cases {
            let (raw, layout) = ([node(BODIES, hex)], Layout::for_year(year));
            let m = Model::new(&raw, &layout);
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&Body::Bodies { bodies }),
                "{year}"
            );
        }
    }
    /// The direct edits `Size2` (an offset) and `Size3` (a diameter) of `gt2-20t-6-5.ipt`.
    #[test]
    fn reads_what_a_size_measures() {
        let body = |type_id: &str, hex: &str| {
            let (raw, layout) = ([node(type_id, hex)], Layout::for_year(2015));
            Model::new(&raw, &layout).get(1).map(|r| r.body.clone())
        };
        let set = "000000009115000000000000000003000080c4000000ad000080ac000080";
        assert_eq!(
            body(FACE_SET, set),
            Some(Body::FaceSet {
                faces: 173,
                parameter: 172
            })
        );
        let notes =
            "00000000a015000000000000000003000080d000000002000030010000000100000000000000\
             6f020080";
        assert_eq!(
            body(NOTES, notes),
            Some(Body::Notes { items: vec![623] })
        );
        for (hex, measure, parameter) in [
            ("333333333333eb3f008f000080", 0, 143),
            ("303333333333fb3f03ac000080", 3, 172),
        ] {
            assert_eq!(
                body(SIZE_NOTE, hex),
                Some(Body::SizeNote { measure, parameter, points: None })
            );
        }
        // the radius of the bend that joins two plates, `Swing Arm - Right.ipt`
        let bend = "00000000dcd702000030020000000200000000000010c4f5285c8fc2e53f989999999999c93f\
                    9a9999999999c93fc4f5285c8fc2e53f8ea54ce15253d13f15e899708d8cc03f14826375c4f5\
                    285c8fc2e53f989999999999c93f9a9999999999c93f0275010080";
        let Some(Body::SizeNote { measure: 2, parameter: 373, points: Some([centre, middle]) }) =
            body(SIZE_NOTE, bend)
        else {
            panic!("not read");
        };
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        let half = 0.1 * std::f64::consts::FRAC_1_SQRT_2;
        assert!(near(centre, [0.68, 0.2, 0.2]));
        assert!(near(middle, [0.68, 0.2 + half, 0.2 - half]));
    }

    /// The list of sections, one section and the node that ties it to its patch, from
    /// `Talon for encoder.ipt` (2019) and `Wednsday02-09-2026.ipt` (2026): FORMAT.md "Loft".
    #[test]
    fn reads_the_sections_of_a_loft() {
        let cases = [
            (
                2019,
                "000000000a03000000000000000003000080c2000000ffffffff02000030020000000200000000000000bc000080c6000080",
                "000000001803600400800042002103000080c9000000ffffffff6104008000ba000080bd000080be00008000000000070000300000000001000000bb000080",
                "000000003303000000000002000003000080cc000000ffffffffbc000080b7000080",
                (vec![188, 198], (186, 189, 190), (188, 183)),
            ),
            (
                2026,
                "00000000fa000000000000000000000000000300008048000000ffffffffbd0b0000020000300200000002000000100000005700008061000080",
                "000000000801980000800042002100000000030000804f000000ffffffffbd0b000099000080005500008058000080590000800000000007000030000000000100000056000080",
                "0000000023010000000000020000000000000300008052000000ffffffff5700008052000080",
                (vec![87, 97], (85, 88, 89), (87, 82)),
            ),
        ];
        for (year, list, section, tie, (sections, (condition, weight, angle), (of, patch))) in cases
        {
            let layout = Layout::for_year(year);
            let raw = [node(LOFT_SECTIONS, list)];
            assert_eq!(
                Model::new(&raw, &layout).get(1).map(|r| &r.body),
                Some(&Body::LoftSections { sections }),
                "{year}"
            );
            let raw = [node(LOFT_SECTION, section)];
            assert_eq!(
                Model::new(&raw, &layout).get(1).map(|r| &r.body),
                Some(&Body::LoftSection {
                    condition,
                    weight,
                    angle
                }),
                "{year}"
            );
            let raw = [node(LOFT_SECTION_PATCH, tie)];
            assert_eq!(
                Model::new(&raw, &layout).get(1).map(|r| &r.body),
                Some(&Body::LoftSectionPatch { section: of, patch }),
                "{year}"
            );
        }
    }

    /// The texts of `472-2001.ipt` (2012), `472-7111 Back Plate, Molded Bumper.ipt` (2016),
    /// `472-7317 Lower Flange.ipt` (2019), `LOCK GUIDE.ipt` (2023) and
    /// `Adaptator-Monday-21-09-2026.ipt` (2026), cut off after their words: FORMAT.md "Text in
    /// a sketch".
    #[test]
    fn reads_the_words_of_a_text() {
        let cases = [
            (2012, "000000000d130000000000020200030000805b01000000000000000000000000000000000000000000000000000000000000000000000000000005000000010000000000803f000080bf000080bf000080bf0007000000440065006600610075006c007400"),
            (2016, "000000003d03000000000002020003000080b300000000000000000000000000000000000000000000000000000000000000000000000000000005000000010000000000803f000080bf000080bf000080bf0000000000a4703d0ad7a3b03f07000000440065006600610075006c007400"),
            (2019, "0000000084180000000000020200030000809e010000ffffffff00000000000000000000000000000000000000000000000000000000000000000000000005000000010000000000803f000080bf000080bf000080bf0000000000a4703d0ad7a3b03f07000000440065006600610075006c007400"),
            (2023, "000000003e130000000000020204030000805e010000ffffffff920a000000000000000000000000000000000000000000000000000000000000000000000000000005000000010000000000803f000080bf000080bf000080bf0000000000a4703d0ad7a3b03f07000000440065006600610075006c007400"),
            (2026, "000000008414000000000002020c000000000300008087030000ffffffffbd0b000000000000000000000000000000000000000000000000000000000000000000000000000005000000010000000000803f000080bf000080bf000080bf00000000000000000000000000000000000000000000a4703d0ad7a3b03f07000000440065006600610075006c007400"),
        ];
        for (year, hex) in cases {
            let (raw, layout) = ([node(TEXT, hex)], Layout::for_year(year));
            let words = "Default".to_string();
            assert_eq!(
                Model::new(&raw, &layout).get(1).map(|r| &r.body),
                Some(&Body::Text { words }),
                "{year}"
            );
        }
    }

    /// The note of the tapered pipe thread of `AVT-32-32_End Cap.ipt` (2014), up to its
    /// designation.
    #[test]
    fn reads_the_note_of_a_tapered_thread() {
        let raw = [node(PIPE_THREAD_NOTE, "000000008902000000000000000010000080b40000804e0100800300000031002f0034001400000035002e003500350035003500350035003500350035003500350035003500360045002d0030003200030000004e005000540000000000f60000000000000000000000000000000c00000031002f00340020002d0020003100380020004e0050005400")];
        let layout = Layout::for_year(2014);
        let m = Model::new(&raw, &layout);
        let Some(Body::ThreadNote { designation, tapered, .. }) = m.get(1).map(|r| &r.body) else {
            panic!("no note: {:?}", m.failed);
        };
        assert_eq!((designation.as_str(), *tapered), ("1/4 - 18 NPT", true));
    }

    /// A triangle of `472-7111 Back Plate, Molded Bumper.ipt` (2016) and of
    /// `conecter plate.ipt` (2021), and the first with its first line replaced by a spline.
    #[test]
    fn reads_the_outlines_of_a_text() {
        let cases = [
            (2016, 142, "0000000046030000000000000000010000000300000017000000b2078691a3a7e6bfa146e1cfb0c1e83f7c14ae47e17ac43f000000000000000068d400ce5f7abe3f000000000000000017000000b2078691a3a7e6bf2e61a1c9fc90ec3f7c14ae47e17ac43fb0f7f3d4cf3dbabf68d400ce5f7abebf000000000000000017000000a886248c5defe9bfa146e1cfb0c1e83f7c14ae47e17ac43fb0f7f3d4cf3dba3f000000000000000000000000000000008e000080747b078a2f39ebbf621e1ad7a25ae43f7c14ae47e17ac43f"),
            (2021, 350, "000000000f2a000000000000000002000000030000001700000050c79c560d49dd3f7b14ae47e17a1e40e5619d7ec5f3e73f20fadde1775ec23f0000000000000000404260d89f27a8bf1700000030e2c5a3243ce33f7b14ae47e17a1e40c15d17814b71e63f20fadde1775ec2bf0000000000000000505e95d83f07a8bf1700000050c79c560d49dd3f7b14ae47e17a1e40dc078e83d7f0e43f0000000000000000000000000000000048d07ad86f17b83f5e010080e8e361a40adde23f7b14ae47e17a1e4030ebb32927cbd43f"),
        ];
        for (year, of, hex) in cases {
            let (raw, layout) = ([node(TEXT_OUTLINE, hex)], Layout::for_year(year));
            let m = Model::new(&raw, &layout);
            let Some(Body::TextOutline { curves, sketch }) = m.get(1).map(|r| &r.body) else {
                panic!("{year}");
            };
            assert_eq!((curves.len(), *sketch), (3, of), "{year}");
            // each line starts where the one before it ends
            for (i, curve) in curves.iter().enumerate() {
                let OutlineCurve::Line(_, end) = curve else {
                    panic!("{year}");
                };
                let OutlineCurve::Line(next, _) = &curves[(i + 1) % 3] else {
                    panic!("{year}");
                };
                assert!((0..3).all(|k| (end[k] - next[k]).abs() < 1e-9), "{year}");
            }
        }
        let mut raw = node(TEXT_OUTLINE, cases[0].2);
        let mut spline = [0x2au32, 0, 0, 2].map(u32::to_le_bytes).concat();
        spline.extend(1e-9f64.to_le_bytes());
        spline.extend(numbers(6, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]));
        spline.extend(numbers(0, &[]));
        spline.extend(numbers(3, &[1.0, 2.0, 3.0, 4.0, 5.0, 3.0, 7.0, 8.0, 3.0]));
        spline.extend(1e-12f64.to_le_bytes());
        spline.extend([1u32, 1].map(u32::to_le_bytes).concat());
        spline.extend([0.0f64, 1.0].map(f64::to_le_bytes).concat());
        raw.data.splice(22..74, spline);
        let (raw, layout) = ([raw], Layout::for_year(2016));
        let m = Model::new(&raw, &layout);
        let Some(Body::TextOutline { curves, .. }) = m.get(1).map(|r| &r.body) else {
            panic!("a spline");
        };
        assert_eq!(
            curves[0],
            OutlineCurve::Spline {
                degree: 2,
                knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                points: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 3.0], [7.0, 8.0, 3.0]],
            }
        );
    }

    /// Sketches of releases 2011 and 2012 (FORMAT.md "Release-dependent sizes"): a constraint
    /// without its two lists, a curve without its tail, and in 2011 a bound without its sketch.
    #[test]
    fn the_surfaces_of_a_sculpt() {
        // Switch Mold_Cover_EP Group2_EP2.ipt (2016) and CE-7.1.1_MB_SA-S-AP.ipt (2026): the
        // later release has a longer header, the end is the same
        let old = |id: &str, n: &str| format!("02000000{id}520000000000{n}00030000807c100000");
        let new = |id: &str, n: &str| {
            format!("00000000{id}730000000000{n}0000000000030000807b0a0000ffffffffbd0b0000")
        };
        let read = |year: u32, kind: &str, data: String| {
            let raw = [node(kind, &data)];
            let layout = Layout::for_year(year);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{year} {kind}: {:?}", m.failed);
            let body = m.records().next().unwrap().body.clone();
            body
        };
        let list = "02000030010000000100000000000000";
        let heads: [(u32, &dyn Fn(&str, &str) -> String, &str, u32); 2] =
            [(2016, &old, "12010080", 0x112), (2026, &new, "f4030080", 0x3f4)];
        for (year, head, count, first) in heads {
            assert_eq!(
                read(year, SCULPT_TOOLS, format!("{}{list}{count}", head("49", "0000"))),
                Body::SculptTools { tools: vec![first] }
            );
            assert_eq!(
                read(year, SCULPT_SIDE, format!("{}02000200", head("4b", "0202"))),
                Body::Enum { value: 2 }
            );
            assert_eq!(
                read(year, SCULPT_TOOL, format!("{}0e010080{count}", head("4c", "0200"))),
                Body::SculptTool { surface: 0x10e, side: first }
            );
        }
    }

    /// `ClaseZzzzzipt.ipt`: a plate half on each side of its sketch.
    #[test]
    fn the_side_of_a_sheet_metal_plate() {
        let data = "00000000d50300000000000202000000000003000080a5000000ffffffffbd0b000002000200";
        let raw = [node(PLATE_SIDE, data)];
        let layout = Layout::for_year(2026);
        let m = Model::new(&raw, &layout);
        assert!(m.failed.is_empty(), "{:?}", m.failed);
        assert_eq!(m.get(1).map(|r| &r.body), Some(&Body::Enum { value: 2 }));
        assert!(crate::kinds::is_plate("c65f5855"));
        assert!(!crate::kinds::is_plate("f258f74c"));
    }

    /// `elid.ipt`, Sketch1: a point and an arc that both have the number 52.
    #[test]
    fn points_and_curves_are_numbered_apart() {
        for (data, owner, point) in [
            ("00000000ba0000000000000000005000008000000000fb020080000000003400000001000000", 80, true),
            ("00000000f60e0000000000000000e8000080000000006f030080000000003400000002000000", 232, false),
        ] {
            let raw = [node(ENTITY_ATTRIBUTE, data)];
            let layout = Layout::for_year(2017);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{:?}", m.failed);
            assert_eq!(
                m.get(1).map(|r| &r.body),
                Some(&Body::EntityAttribute { owner, entity_number: 52, point })
            );
        }
    }

    /// `CE-8.2.2-01-001.ipt`: a flange on three edges, 90 degrees, bent inside the edges.
    #[test]
    fn a_sheet_metal_flange() {
        let read = |kind: &str, data: &str| {
            let raw = [node(kind, data)];
            let layout = Layout::for_year(2026);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{:?}", m.failed);
            m.get(1).map(|r| r.body.clone()).unwrap()
        };
        let flange = "00000000a50c00000000000200000000000003000080d0000000bd0b00009a0000809b0000805e000080\
                      990000807a00008092000080a40000800000000002000030040000000400000010000000a9000080\
                      aa000080ab000080ac000080940000809c0000809f000080020000000200000001bf000080bb0000\
                      80ba000080000000000000000098000080a200008000000000";
        assert_eq!(
            read(FLANGE, flange),
            Body::Flange {
                height: 154,
                angle: 155,
                thickness: 94,
                edge: 146,
                planes: vec![164, 0],
                corners: vec![169, 170, 171, 172],
                radius: 156,
                position: 2,
                datum: 2,
                section: 186,
            }
        );
        let sets = "00000000cf0c00000000000000000000000003000080ef000000ffffffffbd0b0000020000300100\
                    00000100000010000000c7000080";
        assert_eq!(read(CORNER_TIE, sets), Body::FlangeSets { sets: vec![199] });
        let set = "00000000e30c00000000000000000000000003000080f7000000ffffffffbd0b0000c1000080";
        assert_eq!(read(FLANGE_EDGES, set), Body::FlangeSet { edges: 193 });
        // `CE-3.1.2.ipt`, Plate4: 30 mm short of each end of an edge of 299 mm
        let list = "00000000391900000000000000000000000003000080fd010000ffffffffbd0b0000020000300100\
                    00000100000010000000bb010080";
        assert_eq!(read(FLANGE_STRETCHES, list), Body::FlangeStretches { stretches: vec![443] });
        let one = "00000000311900000000000200000000000003000080fa010000ffffffffbd0b0000810100800000\
                   0000000000009a9999999999a93f6666666666e63a4000000000000000009a9999999999a93fffff\
                   ffffffff0740";
        let Body::FlangeStretch { edge: 385, ends } = read(FLANGE_STRETCH, one) else {
            panic!("no stretch");
        };
        assert!((ends[0][2] - 26.9).abs() < 1e-9 && (ends[1][2] - 3.0).abs() < 1e-9, "{ends:?}");
        // `Alu C 1x2x1x2 Cut.ipt`: the relief of a flange; `DimpleComplex_Inch.ipt`: a sheet's rule
        let relief = "000000005d07000000000002000000000000030000809d000000ffffffff920a0000940000808b00\
                      00808e000080950000809100008037000080";
        assert_eq!(read(BEND_RELIEF, relief), Body::BendRelief { width: 139, depth: 142, shape: 149 });
        let rule = "000000001a000000000000000000000000000100008002000080000000001f000080200000802600\
                    0080220000802400008029000080270000802a00";
        assert_eq!(read(SHEET_RULE, rule), Body::BendRelief { width: 34, depth: 36, shape: 38 });
        let round = "0000000065000000000000020200030000801300000030010200";
        assert_eq!(read(CHOICE, round), Body::Choice(2));
        assert!(crate::kinds::is_bend_or_corner("f258f74c"));
        assert!(!crate::kinds::is_bend_or_corner("c65f5855"));
    }

    /// `CDROM Bracket 02.ipt` and `XY Motor Holder.ipt`: the chain of a contour flange, its
    /// bend radius, how far it goes.
    #[test]
    fn a_sheet_metal_contour_flange() {
        let read = |kind: &str, data: &str| {
            let raw = [node(kind, data)];
            let layout = Layout::for_year(2020);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{:?}", m.failed);
            m.get(1).map(|r| r.body.clone()).unwrap()
        };
        let chain = "00000000060d000000000002000003000080f6010000ffffffff1d0000804a0000806200008064000080\
                     3400008000000000000000009001008091010080ac010080";
        assert_eq!(
            read(CONTOUR_CHAIN, chain),
            Body::ContourChain { thickness: 29, bound: 74, section: 98, side: 400 }
        );
        let older = "00000000190d000000000002000003000080fe0100006b0000801d000080680000804f0000806e000080\
                     650000806900008027000080560000806c0000800101016f00008000";
        assert_eq!(read(CONTOUR, older), Body::Contour { radius: 101 });
        let newer = "000000008504000000000002000003000080d2000000ffffffff930000805f0000808e00008085000080\
                     f9010080880000808f000080680000806e000080900000800101019100008000";
        assert_eq!(read(CONTOUR, newer), Body::Contour { radius: 136 });
        let reach = "000000006204000000000002000003000080be000000040000000300000000000000000000008600008085\
                     0000805f000080000000008400008000000000000000005b000080800000808100008082000080";
        assert_eq!(
            read(CONTOUR_REACH, reach),
            Body::ContourReach { bound: 91, distance: 128, turned: 129, symmetric: 130 }
        );
    }

    /// `New frame.ipt` (2020) and `V5 Shooter Frame Side Connector P1.ipt` (2014): the line a
    /// fold bends at, and that it is the middle of the bend; `RT 01.01.02.ipt`: its start.
    #[test]
    fn a_sheet_metal_fold() {
        let read = |year: u32, kind: &str, data: &str| {
            let raw = [node(kind, data)];
            let layout = Layout::for_year(year);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{:?}", m.failed);
            m.get(1).map(|r| r.body.clone()).unwrap()
        };
        let lines = "000000001c2900000000000000000300008088020000ffffffff02000030010000000100000000000000\
                     69010080";
        assert_eq!(read(2020, FOLD_LINES, lines), Body::FoldLines { lines: vec![361] });
        let lines = "00000000df1d000000000000000003000080b501000002000030010000000100000000000000c5000080";
        assert_eq!(read(2014, FOLD_LINES, lines), Body::FoldLines { lines: vec![197] });
        let middle = "000000006229000000000002020003000080a6020000ffffffff05000000";
        assert_eq!(read(2020, FOLD_POSITION, middle), Body::Enum { value: 0 });
        let start = "00000000095b000000000002020003000080ce010000ffffffff05000100";
        assert_eq!(read(2020, FOLD_POSITION, start), Body::Enum { value: 1 });
        assert!(crate::kinds::is_fold("e8ff374c"));
        // `back.ipt` (2015): the path a Bend Part bends at
        let lines = "00000000c602000000000000000003000080b00000000200003001000000010000000000000086000080";
        assert_eq!(read(2015, PATCH, lines), Body::Patch { paths: vec![134] });
        assert!(crate::kinds::is_bend_part("07bf96d3"));
    }

    #[test]
    fn the_sketches_of_releases_before_2013() {
        const HEAD: &str = "000000002e0000000000084200000300008014000000";
        let constraint = format!("{HEAD}ffffffff1f00008000000000180000801b000080");
        let list = |item: u32| format!("020000300100000001000000000000000{item}000080");
        let bound = |end: &str| {
            let empty = "0200003000000000";
            format!("{HEAD}3b000000{}{empty}{empty}{end}", list(3))
        };
        let looped = format!("00000000c80000000000180000000{}0000000000", &list(4)[1..]);
        let piece = |sketch: u32| {
            format!("00000000c900{}05000000{}010{sketch}000080", "00".repeat(12), "00".repeat(28))
        };
        let mut arc = [0x25u32, 0].map(u32::to_le_bytes).concat();
        arc.truncate(5);
        arc.extend(0x325u32.to_le_bytes());
        let read = |year: u32, end: &str, pieces: [u32; 2]| {
            let mut raw = vec![
                node(COINCIDENT, &constraint),
                node(BOUND, &bound(end)),
                node(LOOP, &looped.replace("01000000010000000000000004000080",
                    "0200000002000000000000000400008005000080")),
                node(ENTITY_REFERENCE, &piece(pieces[0])),
                node(ENTITY_REFERENCE, &piece(pieces[1])),
                curve_node(CURVE, year, &arc),
            ];
            for (i, n) in raw.iter_mut().enumerate() {
                n.number = i as u32 + 1;
            }
            let layout = Layout::for_year(year);
            let m = Model::new(&raw, &layout);
            assert!(m.failed.is_empty(), "{year}: {:?}", m.failed);
            assert_eq!(
                m.get(1).map(|r| r.body.clone()),
                Some(Body::Constraint {
                    parameter: 0,
                    parameter_is_ref: false,
                    items: vec![0x18, 0x1b],
                })
            );
            let Some(Body::Spline { stored, points, .. }) = m.get(6).map(|r| &r.body) else {
                panic!("{year}: no curve");
            };
            assert_eq!((*stored, points.len()), (0x325, 2), "{year}");
            match m.get(2).map(|r| &r.body) {
                Some(Body::Bound { sketch, patch, .. }) => (*sketch, *patch),
                other => panic!("{year}: {other:?}"),
            }
        };
        let numbers = "0200000002000000";
        assert_eq!(read(2011, &format!("{numbers}28000080"), [7, 7]), (7, 0x28));
        // pieces of two sketches: no sketch is told
        assert_eq!(read(2011, &format!("{numbers}28000080"), [7, 8]), (0, 0x28));
        // from 2012 the bound names it
        assert_eq!(read(2012, &format!("{numbers}1600008028000080"), [7, 7]), (0x16, 0x28));
    }

    /// The list of placements and what was typed for one: a turn of Move Body
    /// (`PiTFT 2.8in capacitive.ipt`), a free drag (`05-Safety-Pin.ipt`), a scale of either
    /// length (`wheel.ipt`, `Arduino Uno.ipt`), a direct move (`NEMA_17_39mm.ipt`) and a
    /// direct turn (`Owis - 46.095.51KN - 2 Inch Flip.ipt`).
    #[test]
    fn reads_what_was_typed_for_a_placement() {
        let with = |year: u32, type_id: &str, hex: &str, read: &dyn Fn(&Model)| {
            let raw = [node(type_id, hex)];
            read(&Model::new(&raw, &Layout::for_year(year)));
        };
        with(
            2026,
            PLACEMENTS,
            "000000003b000000000000000000000000000300008017000000ffffffffbd0b0000020000300100\
             0000010000001000000022000080",
            &|m| assert_eq!(m.placements(1), Some(vec![34])),
        );
        with(
            2019,
            PLACEMENTS,
            "00000000480500000000000000000300008053000000ffffffff0200003001000000010000000000\
             00002b000080",
            &|m| assert_eq!(m.placements(1), Some(vec![43])),
        );
        with(
            2026,
            TURN_ABOUT_LINE,
            "000000006500000000000002000000000000030000801d000000ffffffff00000000220000802300\
             00802400008001",
            &|m| {
                let turn = Placed::Turn {
                    angle: 35,
                    axis: 36,
                    point: None,
                };
                assert_eq!(m.placed_by(34), Some(turn));
                // what was typed for another placement
                assert_eq!(m.placed_by(35), None);
            },
        );
        with(
            2023,
            FREE_DRAG,
            "000000009a0000000000000200000300008033000000ffffffff0000000037000080380000803900\
             00803a000080",
            &|m| {
                let drag = Placed::Drag { by: [56, 57, 58] };
                assert_eq!(m.placed_by(55), Some(drag));
            },
        );
        with(
            2026,
            SCALING,
            "00000000bb03000000000002300000000000030000805300000000000000580000805a0000800000\
             00005c0000805d0000805e0000805f00008067000080",
            &|m| {
                let scale = Placed::Scale {
                    point: 88,
                    factors: [92, 93, 94],
                    uniform: 95,
                };
                assert_eq!(m.placed_by(103), Some(scale));
            },
        );
        with(
            2019,
            SCALING,
            "000000005b0000000000000230000300008012000000ffffffff2500008027000080000000001b00\
             00801c0000801d0000801e0000802b000080",
            &|m| {
                let scale = Placed::Scale {
                    point: 37,
                    factors: [27, 28, 29],
                    uniform: 30,
                };
                assert_eq!(m.placed_by(43), Some(scale));
            },
        );
        with(
            2015,
            DIRECT_MOVE,
            "000000003a0100000000000230000300008014000000ffffffff1e00008020000080000000002200\
             008023000080240000800000000000000000000000000000000000012c000080",
            &|m| {
                let by = [34, 35, 36];
                assert_eq!(m.placed_by(44), Some(Placed::Move { by }));
            },
        );
        with(
            2020,
            DIRECT_TURN,
            "00000000d3040000000000023000030000808b000000ffffffff7d0000807f000080000000008100\
             00800000000002b100008000000000",
            &|m| {
                let turn = Placed::Turn {
                    angle: 129,
                    axis: 127,
                    point: Some(125),
                };
                assert_eq!(m.placed_by(177), Some(turn));
            },
        );
    }
}
