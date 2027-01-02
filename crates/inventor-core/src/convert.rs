//! From the decoded design segment to the neutral model (docs/inventor/MAPPING.md).
//!
//! Lengths arrive in cm and leave in mm; angles arrive in radians.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use autodesk_core::names::RESERVED_NAMES;
use crate::brep::{self, Around, Curve, Face, FaceName, GivenEdge, IdEdge, LoneEdge, Solid, Surface};
use crate::curve::{Flat, Nurbs};
use crate::drill::{self, Bodies, Start};
use crate::drawn as redraw;
use crate::geom::{
    self, add, cross, dot, hypot, mul, near, num, sub, text, vec3, Frame, Shape, EPS, V2, V3,
};
use crate::gear::Teeth;
use crate::chained;
use crate::joining;
use crate::keyway;
use crate::rim;
use crate::kinds;
use crate::lean;
use crate::model::*;
use crate::moved::{face_motions, FaceStep, FaceToMove};
use crate::nodes::{self as n, Body, Model, Placed, Record};
use crate::placing::{self, Amount};
use crate::regions::{self, Piece};
use crate::sculpt::{self, Tool};
use crate::shaft::{self, Form};
use std::f64::consts::{PI, TAU};

/// Why a feature or sketch cannot be converted, in words fit for the loss report.
type Reason = String;
type R<T> = Result<T, Reason>;

/// name, sketch x, sketch y as SolidCraft defines its origin planes
const ORIGIN_PLANES: [(&str, V3, V3); 3] = [
    ("XY", [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ("XZ", [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
    ("YZ", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
];

/// The axes SolidCraft gives a sketch on a face with this outward normal.
fn face_axes(normal: [i64; 3]) -> Option<(V3, V3)> {
    Some(match normal {
        [0, 0, 1] => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        [0, 0, -1] => ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        [1, 0, 0] => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        [-1, 0, 0] => ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        [0, 1, 0] => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        [0, -1, 0] => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        _ => return None,
    })
}

/// The one row or grid that the places `steps` make together with the original at (0, 0), which
/// is its first corner: the step along each direction and how many stand along it, the original
/// included. None when they are no such grid, or there is no copy.
fn grid_of(steps: &[V2]) -> Option<Vec<(V2, u32)>> {
    const NEAR: f64 = 1e-4;
    let close = |a: V2, b: V2| hypot(a[0] - b[0], a[1] - b[1]) < NEAR;
    let mut places: Vec<V2> = vec![[0.0, 0.0]];
    for &s in steps {
        if !places.iter().any(|&p| close(p, s)) {
            places.push(s);
        }
    }
    let mut by_length = places[1..].to_vec();
    by_length.sort_by(|a, b| hypot(a[0], a[1]).total_cmp(&hypot(b[0], b[1])));
    let first = *by_length.first()?;
    let long = hypot(first[0], first[1]);
    let off = |p: V2| (first[0] * p[1] - first[1] * p[0]).abs() / long;
    let second = by_length.iter().copied().find(|&p| off(p) > NEAR);
    let mut rows = Vec::new();
    for step in [Some(first), second].into_iter().flatten() {
        // the last place on the line of this step says how many stand along it
        // (each is sought from the one before it, so that rounding does not add up)
        let mut count = 2u32;
        let mut last = step;
        while let Some(&at) = places
            .iter()
            .find(|&&p| close(p, mul2(last, f64::from(count) / f64::from(count - 1))))
        {
            last = at;
            count += 1;
        }
        // the farthest place gives the step with the least rounding
        rows.push((mul2(last, 1.0 / f64::from(count - 1)), count));
    }
    let along = |i: usize| rows.get(i).copied().unwrap_or(([0.0, 0.0], 1));
    let ((a, m), (b, n)) = (along(0), along(1));
    let whole = places.len() == (m as usize).checked_mul(n as usize)?
        && (0..m).all(|i| {
            (0..n).all(|j| {
                let (i, j) = (f64::from(i), f64::from(j));
                let at = [i * a[0] + j * b[0], i * a[1] + j * b[1]];
                places.iter().any(|&p| close(p, at))
            })
        });
    whole.then_some(rows)
}

fn mul2(v: V2, by: f64) -> V2 {
    [v[0] * by, v[1] * by]
}

/// The length of a vector.
fn long(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V3) -> R<V3> {
    geom::unit(a).ok_or_else(|| "a direction of length zero".to_string())
}

/// Where a line lies on a sheet.
struct SheetSide {
    /// The way out of the face it lies on.
    out: V3,
    /// Whether that face is on the sheet's front.
    front: bool,
    /// mm
    thick: f64,
    /// A corner of the front that stays where it is, and the way out of it there.
    known: Option<(V3, V3)>,
    /// A point inside the face.
    point: Option<V3>,
    /// The corners of the bodies after the feature.
    after: Vec<V3>,
}

/// The way out of the solid at a flat face.
fn flat_side(s: &Solid, f: &brep::Face) -> Option<V3> {
    match s.surfaces[f.surface] {
        Surface::Plane { normal, .. } => Some(if f.forward { normal } else { mul(normal, -1.0) }),
        _ => None,
    }
}

/// The way out of the solid at the point `at` of a flat or round face.
fn way_out(s: &Solid, f: &brep::Face, at: V3) -> Option<V3> {
    match s.surfaces[f.surface] {
        Surface::Cone { centre, axis, sine, cosine, .. } if sine.abs() < 1e-9 => {
            let d = sub(at, centre);
            let d = unit(sub(d, mul(axis, dot(d, axis)))).ok()?;
            Some(if f.forward == (cosine > 0.0) { d } else { mul(d, -1.0) })
        }
        _ => flat_side(s, f),
    }
}

/// The edges of a face.
fn edges_of(f: &brep::Face) -> impl Iterator<Item = usize> + '_ {
    f.loops.iter().flat_map(|l| match l {
        brep::Loop::Edges(edges) => edges.as_slice(),
        _ => &[],
    }).map(|e| e.0)
}

/// The corners of a face.
fn corners_of(s: &Solid, f: &brep::Face) -> Vec<V3> {
    edges_of(f).flat_map(|e| [s.points[s.edges[e].start], s.points[s.edges[e].end]]).collect()
}

/// Whether the line parts the flat face: corners of it lie on both sides.
fn crosses(s: &Solid, f: &brep::Face, start: V3, along: V3) -> bool {
    let Some(out) = flat_side(s, f) else {
        return false;
    };
    let aside = cross(out, along);
    let off = |p: &V3| dot(sub(*p, start), aside);
    let points = corners_of(s, f);
    points.iter().any(|p| off(p) > 1e-4) && points.iter().any(|p| off(p) < -1e-4)
}

/// The faces that go on smoothly from the face `from`: that side of a sheet.
fn smoothly_joined(s: &Solid, from: usize) -> HashSet<usize> {
    let mut seen = HashSet::from([from]);
    let mut next = vec![from];
    while let Some(i) = next.pop() {
        for e in edges_of(&s.faces[i]) {
            let at = s.inner[e][1];
            let Some(out) = way_out(s, &s.faces[i], at) else {
                continue;
            };
            for (j, f) in s.faces.iter().enumerate() {
                if !seen.contains(&j)
                    && edges_of(f).any(|x| x == e)
                    && way_out(s, f, at).is_some_and(|o| dot(o, out) > 1.0 - 1e-6)
                {
                    seen.insert(j);
                    next.push(j);
                }
            }
        }
    }
    seen
}

/// Whether the edge through `at` runs along `along` when the sheet's face on the side `out`
/// is walked round with the face on the left.
fn along_the_sheet(solids: &[Solid], at: V3, along: V3, out: V3) -> Option<bool> {
    solids.iter().find_map(|s| {
        s.faces.iter().find_map(|f| {
            let Surface::Plane { normal, .. } = s.surfaces[f.surface] else {
                return None;
            };
            let normal = if f.forward { normal } else { mul(normal, -1.0) };
            if dot(normal, out) < 1.0 - 1e-6 {
                return None;
            }
            f.loops.iter().find_map(|l| {
                let brep::Loop::Edges(edges) = l else {
                    return None;
                };
                edges.iter().find_map(|&(e, forward)| {
                    let (a, b) = (s.points[s.edges[e].start], s.points[s.edges[e].end]);
                    let runs = unit(sub(b, a)).ok()?;
                    let off = sub(at, mul(add(a, b), 0.5));
                    (long(off) < 1e-4 && dot(runs, along).abs() > 1.0 - 1e-6)
                        .then(|| (dot(runs, along) > 0.0) == forward)
                })
            })
        })
    })
}

/// How much longer the edge of the sheet that ends in `end`, going on towards `onwards`, was
/// before a bend took its end: up to where the sheet's outer sides on both sides of the bend
/// meet. 0 when no bend starts there.
fn taken_by_a_bend(solids: &[Solid], end: V3, onwards: V3, thick: f64) -> f64 {
    let arc = |s: &Solid, e: &brep::Edge| match s.curves[e.curve] {
        Curve::Ellipse { centre, normal, radius, ratio, .. } if (ratio - 1.0).abs() < 1e-9 => {
            Some((centre, normal, radius))
        }
        _ => None,
    };
    let near = |a: V3, b: V3| long(sub(a, b)) < 1e-4;
    let taken = solids.iter().find_map(|s| {
        s.edges.iter().find_map(|e| {
            let (centre, normal, radius) = arc(s, e)?;
            let (a, b) = (s.points[e.start], s.points[e.end]);
            let far = if near(a, end) {
                b
            } else if near(b, end) {
                a
            } else {
                return None;
            };
            let smooth = dot(sub(end, centre), onwards).abs() < 1e-4 && dot(normal, onwards).abs() < 1e-6;
            let chord = sub(far, end);
            if !smooth || dot(chord, onwards) < 1e-6 || long(chord) >= 2.0 * radius {
                return None;
            }
            // the bend's outer side: this one, or the one the sheet's thickness outside it
            let outside = s.edges.iter().filter_map(|o| arc(s, o)).any(|(c, n, r)| {
                let off = sub(c, centre);
                (r - radius - thick).abs() < 1e-4
                    && dot(n, normal).abs() > 1.0 - 1e-6
                    && long(sub(off, mul(normal, dot(off, normal)))) < 1e-4
            });
            let outer = if outside { radius + thick } else { radius };
            Some(outer * (long(chord) / (2.0 * radius)).asin().tan())
        })
    });
    taken.unwrap_or(0.0)
}

/// The angle (radians) at which a whole circle is picked: away from angle 0, where SolidCraft
/// puts the seam of a round face, whose straight edge is as near to a point there as the
/// circle is.
const CIRCLE_PICK: f64 = 2.0;

/// The point at `CIRCLE_PICK` on a circle of the stored solid.
fn on_circle(centre: V3, normal: V3, major: V3, radius: f64) -> V3 {
    let (u, v) = (major, cross(normal, major));
    add(
        centre,
        add(
            mul(u, radius * CIRCLE_PICK.cos()),
            mul(v, radius * CIRCLE_PICK.sin()),
        ),
    )
}

/// The most curves and points a 3D sketch is carried over with: a command script draws each
/// with one command, and SolidCraft takes longer for each the more there are (WORKING-NOTES).
const SKETCH3D_MOST: usize = 1000;

/// A name SolidCraft takes for the parameter `name` that none in `taken` has (MAPPING.md
/// "Parameters"); it is taken then.
fn renamed(name: &str, taken: &mut HashSet<String>) -> String {
    let mut base: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if !base.starts_with(|c: char| c.is_ascii_alphabetic()) || RESERVED_NAMES.contains(&base.as_str())
    {
        base = format!("p_{base}");
    }
    let mut new = base.clone();
    let mut k = 1;
    while taken.contains(&new.to_lowercase()) {
        k += 1;
        new = format!("{base}_{k}");
    }
    taken.insert(new.to_lowercase());
    new
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !RESERVED_NAMES.contains(&name)
}

/// What is known about one sketch while and after it is converted.
#[derive(Default)]
struct SketchState {
    number: u32,
    entities: Vec<u32>,
    transform: u32,
    name: String,
    frame: Option<Frame>,
    /// entity node number -> SolidCraft id
    ids: HashMap<u32, String>,
    /// id -> shape in stored mm, for curves that can bound regions, in the order they were made
    shapes: Vec<(String, Shape)>,
    emitted: bool,
    failed: bool,
    /// Frame of the SolidCraft sketch when it differs from the stored one (on a face)
    out: Option<Frame>,
    /// SolidCraft's sketch normal points against the stored one
    flip: bool,
    /// stored x runs along SolidCraft's y (`None`: along neither)
    swap: Option<bool>,
    /// entity node number -> the ellipse or spline that was made for it, in stored mm
    free: HashMap<u32, Rc<Flat>>,
    /// ids of the origin axes projected into the sketch
    axis_ids: HashSet<String>,
    /// Projected lines drawn further than their own two points (`reach`).
    reached: HashSet<String>,
    /// outline of a text (its node number) -> its curves end to end, in stored mm
    outlines: HashMap<u32, Vec<Piece>>,
    /// The loops of the profile, in stored mm, where the sketch was made of them alone.
    given: Vec<regions::Loop>,
}

impl SketchState {
    fn frame(&self) -> Frame {
        self.frame.expect("a sketch state always has its frame")
    }

    /// A stored 2D position (cm) as the SolidCraft sketch sees it, in mm.
    fn at(&self, x: f64, y: f64) -> V2 {
        match &self.out {
            None => [num(x * 10.0), num(y * 10.0)],
            Some(out) => {
                let p = out.local(self.frame().world(x * 10.0, y * 10.0, 0.0));
                [num(p[0]), num(p[1])]
            }
        }
    }

    fn set_shape(&mut self, id: &str, shape: Shape) {
        match self.shapes.iter_mut().find(|(i, _)| i == id) {
            Some(s) => s.1 = shape,
            None => self.shapes.push((id.to_string(), shape)),
        }
    }
}

/// A piece of a sweep's path: a curve of a 2D sketch with that sketch's frame, or one of a 3D
/// sketch.
enum PathPiece {
    Flat(Piece, Frame),
    Wire(Wire),
}

impl PathPiece {
    /// Its point (mm, in the part), `t` from 0 at its start to 1 at its end.
    fn at(&self, t: f64) -> V3 {
        match self {
            PathPiece::Flat(piece, frame) => {
                let p = piece.at(t);
                frame.world(p[0], p[1], 0.0)
            }
            PathPiece::Wire(wire) => crate::path::at(wire, t),
        }
    }

    fn line(&self) -> bool {
        matches!(
            self,
            PathPiece::Flat(Piece::Line(..), _) | PathPiece::Wire(Wire::Line { .. })
        )
    }

    /// In how many steps to follow it.
    fn steps(&self) -> usize {
        match self {
            PathPiece::Flat(Piece::Line(..), _) | PathPiece::Wire(Wire::Line { .. }) => 1,
            PathPiece::Flat(Piece::Arc { sweep, .. }, _) => {
                (sweep.abs() / TAU * 64.0).ceil().max(1.0) as usize
            }
            PathPiece::Flat(Piece::Free { c, .. }, _) => c.samples(),
            PathPiece::Wire(Wire::Spline { points }) => (8 * points.len()).max(32),
            PathPiece::Wire(_) => 32,
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Extrude,
    Revolve,
    Coil,
    /// a profile sunk into a face or raised from it
    Emboss,
    /// a profile of sheet metal, as thick as the sheet
    Plate,
    /// a sheet bent at a line drawn on it
    Fold,
    BendPart,
    /// The bend that joins two plates drawn apart.
    JoiningBend,
    Unfold,
    Refold,
    Fillet,
    Chamfer,
    Mirror,
    Hole,
    Pattern,
    /// brings in a finished body
    Body,
    Shell,
    Sweep,
    Loft,
    /// trims a solid at a plane or divides it in two there
    Split,
    /// the teeth the spur gear generator cuts
    SpurGear,
    /// what the generators of keyways in shafts and in hubs cut
    ShaftKeyway,
    HubKeyway,
    /// a side flange of a belt pulley, by its generator
    PulleyFlange,
    /// The tooth of a synchronous belt (`iSBeltToothT`).
    BeltTooth,
    /// A cut of the shaft generator.
    ShaftCut(shaft::Form),
    /// The round pocket of an add-in for aluminium profiles (`IPS40SeriesCutout`).
    ProfileCutout,
    /// whole bodies turned and moved
    Move,
    /// whole bodies scaled
    Scale,
    /// faces taken off a body
    DeleteFaces,
    MoveFaces,
    OffsetFaces,
    Thicken,
    Rib,
    /// bodies joined, cut or intersected
    Combine,
    /// what lies on one side of a surface taken off a body
    Sculpt,
    /// faces of a body turned to lean
    Draft,
}

/// A feature that made it into the model.
struct Built {
    name: String,
    kind: Kind,
    sketch: u32,
    frame: Option<Frame>,
    /// range along the sketch normal, mm from the sketch plane
    low: f64,
    high: f64,
    /// +1 extruded along the normal, -1 against it
    sign: i32,
    operation: Option<Operation>,
    /// loops as polygons in stored sketch mm
    outer: Vec<Vec<V2>>,
    holes: Vec<Vec<V2>>,
    /// world box of what it sweeps
    bbox: Option<[V3; 2]>,
    order: usize,
    /// curve entity number -> (start point number, end point number)
    pieces: HashMap<u32, (u32, u32)>,
    /// names of the further SolidCraft features it became (a hole drilled point by point)
    more: Vec<String>,
    /// regions of its sketch too thin to tell whether they belong to its profile
    slivers: usize,
    /// one point inside each region of its profile, in stored sketch mm
    picks: Vec<V2>,
    /// `low` and `high` are where its caps are (not an estimate of the body's extent)
    exact_range: bool,
    /// an extrude with a length of its own on each side of its sketch plane
    two_sided: bool,
}

impl Built {
    fn new(name: &str, kind: Kind) -> Self {
        Built {
            name: name.to_string(),
            kind,
            sketch: 0,
            frame: None,
            low: 0.0,
            high: 0.0,
            sign: 1,
            operation: None,
            outer: Vec::new(),
            holes: Vec::new(),
            bbox: None,
            order: 0,
            pieces: HashMap::new(),
            more: Vec::new(),
            slivers: 0,
            picks: Vec::new(),
            exact_range: false,
            two_sided: false,
        }
    }
}

struct Line<'a> {
    number: u32,
    points: &'a [u32],
    construction: bool,
    reference: bool,
}

struct Circle<'a> {
    number: u32,
    ends: &'a [u32],
    center: u32,
    radius: f64,
    closed: bool,
    construction: bool,
    reference: bool,
}

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
    reference: bool,
}

/// How far (mm) a spline the file keeps in place of a sketch curve may lie from that curve and
/// still be drawn: the tolerance of an approximated face of the stored solid.
const NEAR_SPLINE: f64 = 0.01;

/// An ellipse or spline of a sketch as it is drawn: in stored cm.
struct FreeCurve<'a> {
    /// its sketch points: the ends first, then points on it
    points: &'a [u32],
    /// a whole ellipse: centre node, centre, end of the longer half-axis, the shorter one
    ellipse: Option<(u32, V2, V2, f64)>,
    curve: Nurbs,
    /// what it is called in a loss item
    what: &'static str,
    /// what is not kept of it although it is drawn exactly
    note: Option<String>,
    /// The mm it can be off the true curve: the file keeps only a spline near that one.
    near: f64,
    construction: bool,
    projected: bool,
}

enum Geo {
    P(V2),
    L(V2, V2),
    C(V2, f64),
}

#[derive(PartialEq)]
enum Held {
    Yes,
    No,
    Centre,
}

pub(crate) struct Output {
    pub features: Vec<FeatureNote>,
    /// The places in `features` of those whose place in the history is not known (a node
    /// that could not be read, a feature the browser does not list).
    pub unlisted: Vec<usize>,
    /// A feature that makes a surface is not carried over.
    pub surface_lost: bool,
    pub parameters: Vec<Parameter>,
    pub text_parameters: Vec<TextParameter>,
    pub steps: Vec<Step>,
    pub losses: Vec<Loss>,
    pub counts: Counts,
    /// See `Part::bodies`.
    pub bodies: std::collections::BTreeMap<String, crate::model::StepBodies>,
}

pub(crate) struct Converter<'a> {
    m: &'a Model<'a>,
    out: Output,
    /// Whether the features of the part name more than one body (FORMAT.md "The bodies a
    /// feature works on"); only then are bodies named in the output.
    several_bodies: bool,
    /// Body node -> the name of the body in the output, for the bodies a step that is
    /// carried over has made and no later step has joined to another.
    body_names: HashMap<u32, String>,
    /// Edges of the file's bodies that the ones built here do not have, because the faces on
    /// their two sides are one there: where a contour flange starts at the sheet.
    seams: Vec<[V3; 2]>,
    /// Every name given to a body so far.
    body_names_used: HashSet<String>,
    /// The names of the bodies here that are together one body of the part, which a step made
    /// in several pieces.
    body_pieces: HashMap<u32, Vec<String>>,
    /// The body nodes that the features so far (carried over or not) name or bring in.
    bodies_seen: HashSet<u32>,
    /// The body nodes that a step has made under a name (in `body_names` or not).
    bodies_made: HashSet<u32>,
    /// Body node -> the last feature that worked on it under its name, not yet asked whether
    /// its step left the body in more pieces (asked only when a later feature names the body).
    worked_on: HashMap<u32, u32>,
    /// The body nodes that a split which is carried over works on, or that a pattern repeats
    /// whole: these get a name also in a part whose features name one body (MAPPING.md
    /// "Split", "Patterns").
    split_bodies: HashSet<u32>,
    /// The `index` of each split that left the solid as it was in the file (the history
    /// kept with the stored solid proves it): it is not carried over.
    inert: &'a HashSet<u32>,
    /// The features lost in a conversion before this one that left every solid as it was
    /// (their `index`), and why they were lost: they stay out.
    idle: HashMap<u32, String>,
    labels: HashMap<u32, String>,
    /// owner -> (class of its label, the entries below it in the browser)
    tree: HashMap<u32, (String, Vec<u32>)>,
    /// (is an edge id, index) -> node number
    by_index: HashMap<(bool, u32), u32>,
    /// index of a face id -> (its name table node number, its key)
    face_ids: HashMap<u32, (u32, u32)>,
    /// (sketch number, whether it is a point, entity number) -> entity node number
    attributes: HashMap<(u32, bool, u32), u32>,
    has_attribute: HashSet<u32>,
    /// name table: key -> entry node number
    names: HashMap<u32, u32>,
    /// (name table node number, key) -> entry node number
    table_names: HashMap<(u32, u32), u32>,
    /// curve node number -> edge item node number
    links: HashMap<u32, u32>,
    /// transforms of sketches placed on a face
    on_face: HashSet<u32>,
    /// sketch -> the wall it is wrapped around, for the wrapped embosses of the history
    wraps: HashMap<u32, Wrap>,
    sketches: Vec<SketchState>,
    sketch_slot: HashMap<u32, usize>,
    /// feature node number -> what it built, in the order built
    built: Vec<(u32, Built)>,
    /// feature node number -> the names of the features it became
    made: HashMap<u32, Vec<String>>,
    /// The face ids (their `index`) of pieces of a body that a feature took away whole.
    faces_gone: HashSet<u32>,
    /// The names of the faces that were left of such a piece as an open surface, where no face
    /// of the piece that stays has them.
    faces_left: Vec<FaceName>,
    /// running bounding box of the body
    body: Option<[V3; 2]>,
    /// a feature that shapes the body was lost
    unfaithful: bool,
    /// The body counts as the one the file had only by the proof that a lost feature left it so.
    on_proof: bool,
    angle_params: HashSet<u32>,
    /// parameter node number -> emitted name
    param_names: HashMap<u32, String>,
    /// Put in front of every parameter's name (a part inside an assembly: a SolidCraft design
    /// has one list of parameters for all its parts); empty: none.
    param_prefix: &'a str,
    /// curve nodes that some profile loop uses
    profile_curves: HashSet<u32>,
    /// The points between which the loops run along a curve, by the curve's node.
    profile_ends: HashMap<u32, Vec<u32>>,
    /// sketch -> the outlines of its texts that a profile names
    outlines: HashMap<u32, Vec<u32>>,
    /// the texts those outlines belong to
    outlined: HashSet<u32>,
    /// The store of sketch curves, split into its records when a curve is first asked of it.
    curve_store: std::cell::OnceCell<Result<crate::brep::Parsed, String>>,
    /// sketches being converted right now
    emitting: HashSet<u32>,
    /// the final body stored in the file, when it can be read
    solid: Option<&'a Solid>,
    /// the surface bodies a Sculpt works with, each with the Sculpt's name
    sculpt_tools: HashMap<u32, String>,
    /// the solid body the design knows by this `index`, as it was when it came into the part,
    /// or just before the first of the features with these `index`es changed the model
    as_made: &'a dyn Fn(u32, Option<&[u32]>) -> Result<Solid, String>,
    /// the bodies as they were just before the shell feature with this `index`
    before_shell: &'a dyn Fn(u32) -> Result<Vec<Solid>, String>,
    /// the surface body the design knows by this `index`, and whether it is closed
    surface_made: &'a dyn Fn(u32) -> Result<(Solid, bool), String>,
    /// the `index` of every surface body stored in the file
    surfaces: &'a [u32],
    /// a surface body as it is now
    surface_now: &'a dyn Fn(u32) -> Result<Solid, String>,
    before_deleted: &'a dyn Fn(&[u32]) -> Result<Vec<Solid>, String>,
    /// the edges that carried an edge id just before the fillet or chamfer with this `index`
    given_edges: &'a dyn Fn(u32) -> Result<Vec<GivenEdge>, String>,
    /// the edges that carried an edge id just before the feature with this `index` changed
    /// the body (without one: in the final body)
    edges_then: &'a dyn Fn(Option<u32>) -> Result<Vec<IdEdge>, String>,
    /// the bodies just before and just after the step of the feature with this `index`
    around: &'a dyn Fn(u32) -> Result<Around, String>,
    /// what `edges_then` answered, by the feature asked for
    then: RefCell<HashMap<Option<u32>, Rc<Result<Vec<IdEdge>, String>>>>,
    /// what `around` answered last, with the `index` asked for
    around_last: RefCell<Option<(u32, Rc<Result<Around, String>>)>>,
    /// whether the feature being converted is a hole
    drilling: bool,
    /// the feature being converted (node number); none once all are done
    current: Option<u32>,
    /// the cylinders of the holes written so far, but for countersunk ones and those with a
    /// drill point: a point on the axis, the way the hole runs and the radius (mm)
    hole_walls: Vec<(V3, V3, f64)>,
    /// a point on each face that a shell carried over so far has removed
    opened: Vec<V3>,
    /// `index` of each body that was brought in → the feature that did it
    brought: HashMap<u32, String>,
    /// entry node number → why it was set aside as leaving the body as it is ([`Self::aside`],
    /// [`Self::group`]): a mirror or pattern of it has nothing of it to repeat
    set_aside: HashMap<u32, String>,
    /// The nodes that tie the flanges carried over so far to their bends and corners, each
    /// with the flange's name.
    flange_ties: HashMap<u32, String>,
    /// The bodies that are sheet metal already.
    /// The bodies that are sheets, each with a corner of its front and the way out of it
    /// there, when they are known.
    sheets: HashMap<u32, Option<(V3, V3)>>,
    /// Those of them whose inner face keeps its length in a bend (Bend Part).
    inner_length: HashSet<u32>,
    /// The feature each sheet was made with, and whether that is the solid after it (or before).
    sheet_from: HashMap<u32, (u32, bool)>,
    /// A point on the front of each sheet whose front had to be told, and the way out there.
    fronts: HashMap<u32, (V3, V3)>,
    /// The sheets that lie unfolded by a feature of their own.
    flat: HashSet<u32>,
    /// The cuts made across the bends and what repeats them: the cut, its sheet and the plane
    /// it is drawn in.
    across: HashMap<String, (u32, u32, Frame)>,
    /// The 3D sketches that are carried over, in the order of the history: they go after
    /// every other step (MAPPING.md "3D sketches").
    sketches_3d: Vec<Sketch>,
    /// (sketch name, point): edge projections SolidCraft refused at an earlier try
    avoid: &'a [(String, V3)],
    /// the fillets (by the name of their command) to ask of SolidCraft another way
    fillet_ways: &'a [(String, FilletWay)],
    /// sketch points that are the centre of a hole
    hole_points: HashSet<u32>,
    /// sketch name -> the circles drawn into it for holes made as cuts (centre, radius; mm)
    hole_cuts: HashMap<String, Vec<(V2, f64)>>,
    /// hole feature node number -> designation of its thread, whether that is tapered
    threads: HashMap<u32, (String, bool)>,
}

/// The round wall a sketch is wrapped around.
#[derive(Clone, Copy)]
struct Wrap {
    centre: V3,
    axis: V3,
    radius: f64,
    /// From the axis to the side of the wall the sketch is on.
    side: V3,
    /// The place of the sketch with its plane on the wall, when the file has it off the wall.
    onto: Option<Frame>,
}

impl Wrap {
    /// The wall as the sketch with `frame` meets it.
    fn of(centre: V3, axis: V3, radius: f64, frame: &Frame) -> R<Wrap> {
        let off = dot(sub(frame.origin, centre), frame.normal);
        if dot(axis, frame.normal).abs() > 1e-9 {
            return Err("its sketch is not along the cylinder it is wrapped around".into());
        }
        if off.abs() < radius - 1e-6 {
            return Err("its sketch lies inside the cylinder it is wrapped around, so its side \
                        is not known"
                .into());
        }
        let step = off.signum() * radius - off;
        let onto = (step.abs() > 1e-6)
            .then(|| Frame { origin: add(frame.origin, mul(frame.normal, step)), ..*frame });
        Ok(Wrap { centre, axis, radius, side: mul(frame.normal, off.signum()), onto })
    }

    /// `frame` turned half round, when a circle drawn in it at `centre` (mm, in the part)
    /// makes this wall and SolidCraft would put the seam of the wall, which lies where the
    /// sketch's x points, on the side of the profile.
    fn turned(&self, frame: &Frame, centre: V3, radius: f64) -> Option<Frame> {
        let off = sub(centre, self.centre);
        let away = sub(off, mul(self.axis, dot(off, self.axis) / dot(self.axis, self.axis)));
        let makes = dot(self.axis, frame.x).abs() < 1e-9
            && dot(self.axis, frame.y).abs() < 1e-9
            && (radius - self.radius).abs() < 1e-6
            && dot(away, away).sqrt() < 1e-6;
        (makes && dot(frame.x, self.side) > 1e-9)
            .then(|| Frame { x: mul(frame.x, -1.0), y: mul(frame.y, -1.0), ..*frame })
    }
}

/// The middle of a coil's profile (mm, in the part), as wide across the axis and along it on
/// either side; `None` when the axis (through `origin` along `up`) is not in its plane.
fn middle_of_profile(outer: &[Vec<V2>], frame: &Frame, origin: V3, up: V3) -> Option<V3> {
    let off = dot(sub(origin, frame.origin), frame.normal);
    if dot(up, frame.normal).abs() > 1e-9 || off.abs() > 1e-4 {
        return None;
    }
    let across = cross(up, frame.normal);
    let mut span = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for p in outer.iter().flatten() {
        let w = sub(frame.world(p[0], p[1], 0.0), origin);
        for (s, d) in span.iter_mut().zip([across, up]) {
            let v = dot(w, d);
            *s = [s[0].min(v), s[1].max(v)];
        }
    }
    let [a, u] = span.map(|s| 0.5 * (s[0] + s[1]));
    (a.is_finite() && u.is_finite()).then(|| add(origin, add(mul(across, a), mul(up, u))))
}

/// Where a copy of a pattern or a mirror has a point of the original.
type Copied = Box<dyn Fn(V3) -> V3>;

/// The path of a pattern as its copies follow it from the original (mm, in the part).
struct PatternWay {
    edges: Vec<LoneEdge>,
    /// Where it sets out to.
    tangent: V3,
    length: f64,
    closed: bool,
}

impl PatternWay {
    fn new(path: &n::PatternPath, reversed: bool) -> R<PatternWay> {
        let ten = |p: V3| mul(p, 10.0);
        let mut edges: Vec<LoneEdge> = Vec::new();
        for curve in &path.curves {
            edges.push(match *curve {
                n::PathCurve::Line { start, vector } => LoneEdge {
                    curve: Curve::Line {
                        origin: ten(start),
                        direction: unit(vector)?,
                    },
                    range: None,
                    ends: (ten(start), ten(add(start, vector))),
                },
                n::PathCurve::Arc {
                    centre,
                    axis,
                    x,
                    radius,
                    range,
                } => {
                    let y = cross(axis, x);
                    let at = |t: f64| {
                        let r = add(mul(x, radius * t.cos()), mul(y, radius * t.sin()));
                        ten(add(centre, r))
                    };
                    LoneEdge {
                        curve: Curve::Ellipse {
                            centre: ten(centre),
                            normal: axis,
                            major: x,
                            radius: 10.0 * radius,
                            ratio: 1.0,
                        },
                        range: Some(range),
                        ends: (at(range.0), at(range.1)),
                    }
                }
            });
        }
        if reversed {
            edges = edges.iter().rev().map(turned_round).collect();
        }
        let strange = "its path is not one chain of curves from where its copies start";
        if edges.windows(2).any(|p| !near(p[0].ends.1, p[1].ends.0, NEAR_PATH)) {
            return Err(strange.into());
        }
        let closed = match (edges.first(), edges.last()) {
            (Some(a), Some(z)) => near(z.ends.1, a.ends.0, NEAR_PATH),
            _ => return Err(strange.into()),
        };
        // from the start point on: on a closed path that may be in the middle of a line
        let start = ten(path.start);
        if !near(edges[0].ends.0, start, NEAR_PATH) {
            let on = edges.iter().enumerate().find_map(|(i, e)| Some((i, cut_at(e, start)?)));
            let (at, (mut rest, first)) = on.filter(|_| closed).ok_or(strange)?;
            edges.rotate_left(at);
            edges[0] = first;
            rest.ends.1 = start;
            if !near(rest.ends.0, start, NEAR_PATH) {
                edges.push(rest);
            }
        }
        let tangent = station(&edges, 0.0).1;
        Ok(PatternWay {
            tangent,
            length: edges.iter().map(length_of).sum(),
            closed,
            edges,
        })
    }

    /// Whether it leaves the straight line it starts with before `distance`.
    fn bends_before(&self, distance: f64) -> bool {
        match self.edges.as_slice() {
            [one] => !matches!(one.curve, Curve::Line { .. }),
            [first, ..] => {
                !matches!(first.curve, Curve::Line { .. })
                    || distance > length_of(first) + NEAR_PATH
            }
            [] => false,
        }
    }

    /// Where the pattern takes a point of the original `distance` along the path.
    fn carried(&self, distance: f64, turned: bool) -> Copied {
        let ((p, s), (q, t)) = (station(&self.edges, 0.0), station(&self.edges, distance));
        let axis = cross(s, t);
        let sine = dot(axis, axis).sqrt();
        // half a turn about the normal of the path's plane
        let axis = match (geom::unit(axis), crate::closed::plane_of_a_path(&self.edges)) {
            (Some(a), _) => a,
            (None, Some(frame)) => frame.normal,
            (None, None) => [0.0; 3],
        };
        let cosine = dot(s, t);
        Box::new(move |x| {
            let r = sub(x, p);
            if !turned {
                return add(q, r);
            }
            let along = mul(axis, dot(r, axis));
            let (u, v) = (sub(r, along), cross(axis, r));
            add(q, add(along, add(mul(u, cosine), mul(v, sine))))
        })
    }

    /// It drawn as the sketch `name`, and the ids of its curves in their order.
    fn sketch(&self, name: &str) -> R<(Sketch, Vec<String>)> {
        let frame = crate::closed::plane_of_a_path(&self.edges)
            .ok_or("its path does not lie in one plane")?;
        let made = crate::closed::curves(&self.edges, &frame, |_| {
            Err("its path has a spline".to_string())
        })?;
        let ids = made.pieces.into_iter().map(|(id, _)| id).collect();
        let sketch = Sketch {
            name: name.to_string(),
            plane: SketchPlane::Free,
            frame,
            items: made.items,
            wires: Vec::new(),
            shown: Some(false),
        };
        Ok((sketch, ids))
    }
}

/// How far apart (mm) two curves of a pattern's path may meet.
const NEAR_PATH: f64 = 1e-4;

/// The two parts of a line or an arc that holds `p` between its ends.
fn cut_at(e: &LoneEdge, p: V3) -> Option<(LoneEdge, LoneEdge)> {
    let (mut before, mut after) = (e.clone(), e.clone());
    (before.ends.1, after.ends.0) = (p, p);
    match e.curve {
        Curve::Line { .. } => {
            let (a, z) = e.ends;
            let way = sub(z, a);
            let t = dot(sub(p, a), way) / dot(way, way);
            ((0.0..1.0).contains(&t) && near(add(a, mul(way, t)), p, NEAR_PATH))
                .then_some((before, after))
        }
        Curve::Ellipse { centre, normal, major, radius, ratio } if ratio == 1.0 => {
            let (from, to) = e.range?;
            let r = sub(p, centre);
            let (x, y) = (dot(r, major), dot(r, cross(normal, major)));
            let on = add(centre, mul(add(mul(major, x), mul(cross(normal, major), y)),
                radius / hypot(x, y)));
            // the turn of its angle that is the first from the arc's lower end on
            let low = from.min(to);
            let t = low + (y.atan2(x) - low).rem_euclid(std::f64::consts::TAU);
            (before.range, after.range) = (Some((from, t)), Some((t, to)));
            (t < from.max(to) && near(on, p, NEAR_PATH)).then_some((before, after))
        }
        _ => None,
    }
}

fn turned_round(e: &LoneEdge) -> LoneEdge {
    let mut e = e.clone();
    e.ends = (e.ends.1, e.ends.0);
    e.range = e.range.map(|(a, z)| (z, a));
    if let Curve::Line { direction, .. } = &mut e.curve {
        *direction = mul(*direction, -1.0);
    }
    e
}

fn length_of(e: &LoneEdge) -> f64 {
    match (&e.curve, e.range) {
        (Curve::Ellipse { radius, .. }, Some((a, z))) => radius * (z - a).abs(),
        _ => {
            let d = sub(e.ends.1, e.ends.0);
            dot(d, d).sqrt()
        }
    }
}

/// The point `distance` (mm) along `edges` and the way they run there; past the end on along
/// the last one.
fn station(edges: &[LoneEdge], mut distance: f64) -> (V3, V3) {
    for (i, e) in edges.iter().enumerate() {
        let long = length_of(e);
        if distance > long && i + 1 < edges.len() {
            distance -= long;
            continue;
        }
        if let (
            Curve::Ellipse {
                centre,
                normal,
                major,
                radius,
                ..
            },
            Some((a, z)),
        ) = (&e.curve, e.range)
        {
            let sign = (z - a).signum();
            let t = a + sign * distance / radius;
            let y = cross(*normal, *major);
            let out = add(mul(*major, t.cos()), mul(y, t.sin()));
            return (add(*centre, mul(out, *radius)), mul(cross(*normal, out), sign));
        }
        let way = sub(e.ends.1, e.ends.0);
        let way = mul(way, 1.0 / long.max(f64::MIN_POSITIVE));
        return (add(e.ends.0, mul(way, distance)), way);
    }
    ([0.0; 3], [0.0; 3])
}

/// Points of the region of the cut `b` with the point `pick` in it: that one first, then one
/// just inside each corner of its outline, then a grid over it.
fn points_of_region(b: &Built, pick: V2) -> Vec<V2> {
    let inside = |p: V2| {
        b.outer.iter().any(|l| crate::geom::inside(l, p))
            && !b.holes.iter().any(|l| crate::geom::inside(l, p))
    };
    let size = |l: &[V2]| {
        l.iter().fold([[f64::MAX; 2], [f64::MIN; 2]], |[lo, hi], p| {
            [[0, 1].map(|i| lo[i].min(p[i])), [0, 1].map(|i| hi[i].max(p[i]))]
        })
    };
    let area = |l: &[V2]| {
        let [lo, hi] = size(l);
        (hi[0] - lo[0]) * (hi[1] - lo[1])
    };
    // the smallest loop around the point is its region's
    let around = b.outer.iter().filter(|l| crate::geom::inside(l, pick));
    let Some(outer) = around.min_by(|a, b| area(a).total_cmp(&area(b))) else {
        return Vec::new();
    };
    let [lo, hi] = size(outer);
    const GRID: usize = 16;
    let grid = (0..GRID * GRID)
        .map(|k| [k % GRID, k / GRID].map(|n| (n as f64 + 0.5) / GRID as f64))
        .map(|t| [0, 1].map(|i| lo[i] + t[i] * (hi[i] - lo[i])));
    let corners = outer
        .iter()
        .map(|v| [0, 1].map(|i| v[i] + 0.01 * (pick[i] - v[i])));
    std::iter::once(pick)
        .chain(corners)
        .chain(grid)
        .filter(|&p| crate::geom::inside(outer, p) && inside(p))
        .collect()
}

/// Whether the region of the cut `b` with the `points` meets none of `bodies` (as they were
/// before the cut), asked along its depth at each. A line that grazes a face the region ends
/// at tells nothing; the first has to run in the air.
fn cuts_air(bodies: &Bodies, b: &Built, points: &[V2]) -> bool {
    let Some(frame) = &b.frame else { return false };
    let deep = b.high - b.low;
    !points.is_empty()
        && points.iter().enumerate().all(|(k, p)| {
            match bodies.start(frame.world(p[0], p[1], b.low), frame.normal, 1e-3) {
                Start::Air { enters: None, .. } => true,
                Start::Air { enters: Some(d), .. } => d > deep - 1e-3,
                Start::Hidden(_) => k > 0,
                _ => false,
            }
        })
}

/// The `kind` of the name of a face that a curve of the profile swept.
const SWEPT: u32 = 20;

/// The area inside a polygon.
fn polygon_area(poly: &[V2]) -> f64 {
    let next = poly.iter().cycle().skip(1);
    let twice: f64 = poly.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
    twice.abs() / 2.0
}

/// The pieces a stored solid is in for SolidCraft. The file keeps pieces that meet at a point
/// or along an edge only in one shell (`22.10.2025-31.ipt` `Wyciągnięcie proste1`: three posts,
/// each on the rim of a hole of its own width); SolidCraft makes each a body of its own. Faces
/// hang together over an edge that two of them share and no other does.
fn loose_pieces(solid: &Solid) -> usize {
    use crate::brep::Loop;
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..solid.faces.len()).collect();
    let mut pieces = 0;
    for shell in &solid.solids {
        let mut on: HashMap<usize, Vec<usize>> = HashMap::new();
        for &f in shell {
            for l in &solid.faces[f].loops {
                if let Loop::Edges(edges) = l {
                    for &(e, _) in edges {
                        on.entry(e).or_default().push(f);
                    }
                }
            }
        }
        for faces in on.values() {
            if let [a, b] = faces[..] {
                let (a, b) = (root(&mut of, a), root(&mut of, b));
                of[a] = b;
            }
        }
        let roots: HashSet<usize> = shell.iter().map(|&f| root(&mut of, f)).collect();
        pieces += roots.len();
    }
    pieces
}

/// Which outer loops of a profile are holes: those whose nearest loop around them is an outline
/// (an outer loop that is no hole itself), where `walled` says that they left walls.
fn holes_among(outer: &[Vec<V2>], holes: &[Vec<V2>], walled: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..outer.len()).collect();
    order.sort_by(|&a, &b| polygon_area(&outer[b]).total_cmp(&polygon_area(&outer[a])));
    let mut found: Vec<usize> = Vec::new();
    for (n, &i) in order.iter().enumerate() {
        let within = |other: &[V2]| {
            polygon_area(other) > polygon_area(&outer[i])
                && outer[i].iter().all(|&p| in_polygon(other, p))
        };
        // the larger ones are decided already
        let outlines = order[..n].iter().map(|&o| (&outer[o], !found.contains(&o)));
        let nearest = outlines
            .chain(holes.iter().map(|h| (h, false)))
            .filter(|(o, _)| within(o))
            .min_by(|a, b| polygon_area(a.0).total_cmp(&polygon_area(b.0)));
        if nearest.is_some_and(|(_, outline)| outline) && walled(i) {
            found.push(i);
        }
    }
    found
}

/// Whether a point lies inside a polygon.
fn in_polygon(poly: &[V2], p: V2) -> bool {
    let next = poly.iter().cycle().skip(1);
    let crossed = poly.iter().zip(next).filter(|(a, b)| {
        (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
    });
    crossed.count() % 2 == 1
}

/// A loop of a profile as a polygon, when its pieces join.
fn polygon(pieces: &[Piece]) -> R<Vec<V2>> {
    let mut poly: Vec<V2> = Vec::new();
    let size = pieces
        .iter()
        .flat_map(|p| [p.at(0.0), p.at(0.5)])
        .fold(0.0f64, |s, p| s.max(p[0].abs()).max(p[1].abs()));
    for (i, piece) in pieces.iter().enumerate() {
        let (from, to) = (piece.at(0.0), pieces[(i + 1) % pieces.len()].at(0.0));
        let end = piece.at(1.0);
        if hypot(end[0] - to[0], end[1] - to[1]) > 1e-6 * size.max(1.0) {
            return Err("a loop of its profile is not closed".into());
        }
        let steps = match piece {
            Piece::Line(..) => 1,
            Piece::Arc { sweep, .. } => (sweep.abs() / TAU * 64.0).ceil().max(1.0) as usize,
            Piece::Free { c, from, to } => {
                let (lo, hi) = c.range();
                ((c.samples() as f64 * (to - from).abs() / (hi - lo)).ceil() as usize).max(8)
            }
        };
        for k in 0..steps {
            let xy = if k == 0 {
                from
            } else {
                piece.at(k as f64 / steps as f64)
            };
            if poly
                .last()
                .is_none_or(|l| hypot(l[0] - xy[0], l[1] - xy[1]) > 1e-9)
            {
                poly.push(xy);
            }
        }
    }
    if poly.len() < 3 {
        return Err("a loop of its profile is not closed".into());
    }
    Ok(poly)
}

/// The words of a text without the marks of its font (`\\F1;`).
fn plain_words(words: &str) -> String {
    let mut out = String::new();
    let mut rest = words;
    while let Some(at) = rest.find("\\F") {
        out.push_str(&rest[..at]);
        let mark = &rest[at + 2..];
        let digits = mark.chars().take_while(char::is_ascii_digit).count();
        rest = match mark[digits..].strip_prefix(';') {
            Some(after) if digits > 0 => after,
            _ => {
                out.push_str("\\F");
                mark
            }
        };
    }
    out.push_str(rest);
    out
}

/// The plane an extrude starts or ends in, at a slant to its sketch.
struct Slant {
    /// Where the line through the first point of the profile meets it (part mm).
    at: V3,
    normal: V3,
    /// Its height above the sketch plane at each point of the profile's outline.
    heights: Vec<f64>,
    what: String,
    /// What the extrude no longer follows.
    kind: &'static str,
}

impl Slant {
    fn reach(&self) -> (f64, f64) {
        (self.heights.iter()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), &h| {
            (a.min(h), z.max(h))
        })
    }
}

/// Where the walls an extrude made in its own step of the stored solid's history end.
enum StepEnd {
    /// In one plane parallel to the sketch, this far along its normal (mm).
    Flat(f64),
    /// On one face of the body as it was before the step that is no such plane: a point of
    /// that face under the profile, the range of the walls along the sketch normal, and
    /// whether they run along the normal and whether the face was taken past its edges.
    Face(V3, (f64, f64), bool, bool),
}

/// An edge found by its name: a point on it and, when a sketch circle or arc made it, that
/// curve in the part.
struct Named {
    at: V3,
    /// of a straight edge: its two ends, as the feature made it
    line: Option<(V3, V3)>,
    round: Option<Round>,
}

struct Round {
    centre: V3,
    normal: V3,
    radius: f64,
    /// of an arc: its two ends and the point half-way along
    ends: Option<(V3, V3, V3)>,
}

/// A projected curve as its sketch stores it, in mm.
#[derive(Clone, Copy)]
enum Stored {
    Line(V2, V2),
    Circle(V2, f64),
    /// centre, radius, the two ends and the point half-way along
    Arc(V2, f64, V2, V2, V2),
}

/// What the history kept with the stored solid says about the edge of a projected curve
/// (MAPPING.md "Projected curves").
enum Then {
    /// a point on the edge, which projects onto the curve as the sketch stores it, and
    /// whether the edge is straight
    At(V3, bool),
    /// the edge is known and gives another curve, or SolidCraft refused it
    Differs(String),
    /// the history does not say which edge it was
    Unknown(String),
}

/// What the history kept with the stored solid says about the edges of one edge item
/// (MAPPING.md "Edges", rule 0).
struct Given {
    /// A point on each edge the item stood for just before the feature, where the feature
    /// worked on it.
    points: Vec<V3>,
    /// How many of its edges the feature left as they were.
    kept: usize,
    /// Why there is no point, when the history does not answer.
    why: Option<String>,
}

/// Whether the polygons form one piece: each can be reached from the first through polygons
/// that touch or overlap (a corner of one in or on the other). No polygon is no piece.
fn connected(polygons: &[Vec<V2>]) -> bool {
    // a point of `a` inside `b`, or two points of `a` apart on the edge of `b`: pieces that meet
    // at one point only (a tangent, a corner) are bodies of their own in SolidCraft, though the
    // file keeps them as one (`22.10.2025-01.ipt` `Wyciągnięcie proste1`: four)
    let touch = |a: &[V2], b: &[V2]| {
        let [x0, y0, x1, y1] = geom::bbox(b);
        let tol = 1e-6 * (x1 - x0).abs().max((y1 - y0).abs()).max(1.0);
        let on: Vec<V2> = a
            .iter()
            .copied()
            .filter(|&p| geom::edge_distance(b, p) <= tol)
            .collect();
        a.iter()
            .any(|&p| geom::inside(b, p) && geom::edge_distance(b, p) > tol)
            || on.iter().any(|p| {
                on.iter()
                    .any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > 1e3 * tol)
            })
    };
    if polygons.is_empty() {
        return false;
    }
    let mut reached = vec![false; polygons.len()];
    reached[0] = true;
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        for j in 0..polygons.len() {
            if !reached[j]
                && (touch(&polygons[i], &polygons[j]) || touch(&polygons[j], &polygons[i]))
            {
                reached[j] = true;
                todo.push(j);
            }
        }
    }
    reached.iter().all(|&r| r)
}

/// One entry of the history.
enum Entry {
    /// A feature that shapes the body.
    Feature(u32),
    /// An entry that leaves the body as it is, and why.
    Aside(u32, &'static str),
    /// An add-in's folder around sketches and work features: it leaves the body as it is.
    Group(u32),
    /// A 3D sketch: it leaves the body as it is.
    Sketch3d(u32),
    /// An entry of a kind that is not known; it may shape the body.
    Unknown(u32),
}

impl Entry {
    fn number(&self) -> u32 {
        match *self {
            Entry::Feature(n)
            | Entry::Aside(n, _)
            | Entry::Group(n)
            | Entry::Sketch3d(n)
            | Entry::Unknown(n) => n,
        }
    }
}

/// Why a suppressed feature is set aside (its loss has the code `suppressed`).
/// The loss for a source `other` of the mirror or pattern `name` (`code` `mirror-source` or
/// `pattern-source`) that is not carried over. `no_geometry`: why it leaves the body as it is
/// (`Converter::no_geometry`); then nothing of it is missing from the body and the loss is
/// `degraded`. Without it the source is a lost feature and the loss is `dropped`, which
/// `oracle::lost_features` counts (MAPPING.md *Mirror*).
fn source_left_out(name: &str, other: &str, no_geometry: Option<&str>, code: &'static str) -> Loss {
    let verb = if code == "mirror-source" {
        "mirror"
    } else {
        "repeat"
    };
    let (severity, message) = match no_geometry {
        Some(why) => ("degraded", format!(
            "{name} does not {verb} {other}, which is not carried over and leaves the body as it is ({why}); there is nothing of it to {verb}"
        )),
        None => ("dropped", format!("{name} does not {verb} {other}, which is not carried over")),
    };
    Loss {
        severity,
        subject: name.to_string(),
        message,
        code,
    }
}

const SUPPRESSED: &str =
    "it is switched off in the file (suppressed), so it is not part of the body";

/// The line a revolve or a coil turns about.
struct Turning {
    axis: RevolveAxis,
    /// The file's: a point (mm) and the unit direction.
    origin: V3,
    dir: V3,
    /// `axis` runs the way of `dir`.
    same_way: bool,
    tol: f64,
}

/// How far a point is from the line through `origin` along the unit vector `dir`.
fn away(p: V3, origin: V3, dir: V3) -> f64 {
    let d = sub(p, origin);
    let across = sub(d, mul(dir, dot(d, dir)));
    dot(across, across).sqrt()
}

/// The eight corners of a box.
fn corners(b: &[V3; 2]) -> Vec<V3> {
    (0..8)
        .map(|i| [b[i & 1][0], b[(i >> 1) & 1][1], b[(i >> 2) & 1][2]])
        .collect()
}

/// A loop of a profile by the pieces of curves it runs along, the same whichever way round
/// it runs: of each entity reference the curve, its two points and, for a piece that is not
/// a whole circle, on which side of them it lies (FORMAT.md "Loops").
fn loop_key(refs: impl Iterator<Item = (u32, u32, u32, bool)>) -> Vec<(u32, u32, u32, bool)> {
    let mut key: Vec<_> = refs
        .map(|(entity, start, end, forward)| {
            (
                entity,
                start.min(end),
                start.max(end),
                start != end && (forward != (start > end)),
            )
        })
        .collect();
    key.sort_unstable();
    key
}

fn pair(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// The place in an extrude's list of properties of the setting "Cut Across Bend" (a boolean; only
/// the longer list of a sheet metal cut reaches this far).
const CUT_ACROSS_BENDS: usize = 31;
/// The same setting in the shorter list older releases write for sheet metal.
const OLD_CUT_ACROSS_BENDS: usize = 16;
const OLD_SHEET_LIST: usize = 20;

impl<'a> Converter<'a> {
    /// From now on every parameter is named with `prefix` in front (letters, digits and `_`,
    /// starting with a letter: `document::parameter_prefix`), in its own place and wherever
    /// it is used.
    /// These features (their `index`) stay lost, for the reason given: SolidCraft may refuse to
    /// build what changed nothing in the file.
    pub(crate) fn with_idle(mut self, idle: HashMap<u32, String>) -> Self {
        self.idle = idle;
        self
    }

    pub(crate) fn with_parameter_prefix(mut self, prefix: &'a str) -> Self {
        self.param_prefix = prefix;
        self
    }

    /// The `index` of every surface body stored in the file, and what reads one as it is now.
    pub(crate) fn with_surfaces(
        mut self,
        surfaces: &'a [u32],
        now: &'a dyn Fn(u32) -> Result<Solid, String>,
    ) -> Self {
        self.surfaces = surfaces;
        self.surface_now = now;
        self
    }

    pub(crate) fn new(
        m: &'a Model<'a>,
        solid: Option<&'a Solid>,
        as_made: &'a dyn Fn(u32, Option<&[u32]>) -> Result<Solid, String>,
        before_shell: &'a dyn Fn(u32) -> Result<Vec<Solid>, String>,
        surface_made: &'a dyn Fn(u32) -> Result<(Solid, bool), String>,
        before_deleted: &'a dyn Fn(&[u32]) -> Result<Vec<Solid>, String>,
        given_edges: &'a dyn Fn(u32) -> Result<Vec<GivenEdge>, String>,
        edges_then: &'a dyn Fn(Option<u32>) -> Result<Vec<IdEdge>, String>,
        around: &'a dyn Fn(u32) -> Result<Around, String>,
        avoid: &'a [(String, V3)],
        fillet_ways: &'a [(String, FilletWay)],
        inert: &'a HashSet<u32>,
    ) -> Self {
        let mut c = Converter {
            m,
            out: Output {
                features: Vec::new(),
                unlisted: Vec::new(),
                surface_lost: false,
                parameters: Vec::new(),
                text_parameters: Vec::new(),
                steps: Vec::new(),
                losses: Vec::new(),
                counts: Counts::default(),
                bodies: Default::default(),
            },
            sketches_3d: Vec::new(),
            several_bodies: false,
            body_names: HashMap::new(),
            seams: Vec::new(),
            body_names_used: HashSet::new(),
            body_pieces: HashMap::new(),
            flange_ties: HashMap::new(),
            sheets: HashMap::new(),
            inner_length: HashSet::new(),
            sheet_from: HashMap::new(),
            fronts: HashMap::new(),
            flat: HashSet::new(),
            across: HashMap::new(),
            bodies_seen: HashSet::new(),
            bodies_made: HashSet::new(),
            worked_on: HashMap::new(),
            split_bodies: HashSet::new(),
            sculpt_tools: HashMap::new(),
            inert,
            idle: HashMap::new(),
            labels: HashMap::new(),
            tree: HashMap::new(),
            by_index: HashMap::new(),
            face_ids: HashMap::new(),
            attributes: HashMap::new(),
            has_attribute: HashSet::new(),
            names: HashMap::new(),
            table_names: HashMap::new(),
            links: HashMap::new(),
            on_face: HashSet::new(),
            wraps: HashMap::new(),
            sketches: Vec::new(),
            sketch_slot: HashMap::new(),
            built: Vec::new(),
            made: HashMap::new(),
            faces_gone: HashSet::new(),
            faces_left: Vec::new(),
            body: None,
            unfaithful: false,
            on_proof: false,
            angle_params: HashSet::new(),
            param_names: HashMap::new(),
            param_prefix: "",
            profile_curves: HashSet::new(),
            profile_ends: HashMap::new(),
            outlines: HashMap::new(),
            outlined: HashSet::new(),
            curve_store: std::cell::OnceCell::new(),
            emitting: HashSet::new(),
            solid,
            as_made,
            before_shell,
            surface_made,
            surfaces: &[],
            surface_now: &|_| Err("the surface it uses is not stored in the file".into()),
            before_deleted,
            given_edges,
            edges_then,
            around,
            then: RefCell::new(HashMap::new()),
            around_last: RefCell::new(None),
            drilling: false,
            current: None,
            hole_walls: Vec::new(),
            opened: Vec::new(),
            brought: HashMap::new(),
            set_aside: HashMap::new(),
            avoid,
            fillet_ways,
            hole_points: HashSet::new(),
            hole_cuts: HashMap::new(),
            threads: HashMap::new(),
        };
        c.index();
        for r in m.of_type(&[n::ENTITY_REFERENCE]) {
            if let Body::EntityReference {
                entity,
                sketch,
                start,
                end,
                ..
            } = r.body
            {
                if let Some(node) = c.sketch_curve(sketch, entity) {
                    c.profile_curves.insert(node);
                    let ends = [start, end].map(|e| c.sketch_point(sketch, e));
                    let ends = ends.into_iter().flatten().filter(|&p| p != 0);
                    c.profile_ends.entry(node).or_default().extend(ends);
                }
            }
        }
        for r in m.of_type(&[n::BOUND]) {
            let Body::Bound {
                loops,
                texts,
                sketch,
                ..
            } = &r.body
            else {
                continue;
            };
            for &l in loops {
                let of_sketch = c.outlines.entry(*sketch).or_default();
                if m.type_of(l) == Some(n::TEXT_OUTLINE) && !of_sketch.contains(&l) {
                    of_sketch.push(l);
                }
            }
            c.outlined.extend(texts);
        }
        c
    }

    // bookkeeping -------------------------------------------------------------------------------
    fn lose(&mut self, severity: &'static str, subject: &str, message: String, code: &'static str) {
        self.out.losses.push(Loss {
            severity,
            subject: subject.to_string(),
            message,
            code,
        });
    }

    fn index(&mut self) {
        let m = self.m;
        for r in m.records() {
            if r.body == Body::Undecoded {
                continue;
            }
            if let (Some(idx), Body::FaceId { table, key }) = (r.index, &r.body) {
                self.face_ids.entry(idx).or_insert((*table, *key));
            }
            if let Some(idx) = r.index {
                if matches!(r.type_id.as_str(), n::EDGE_ID | n::FEATURE | n::MIRROR) {
                    self.by_index
                        .entry((r.type_id == n::EDGE_ID, idx))
                        .or_insert(r.number);
                }
            }
            match &r.body {
                Body::Label {
                    owner,
                    name,
                    class,
                    children,
                    ..
                } => {
                    if !name.is_empty() {
                        self.labels.entry(*owner).or_insert_with(|| name.clone());
                    }
                    self.tree
                        .entry(*owner)
                        .or_insert_with(|| (class.clone(), children.clone()));
                }
                Body::EntityAttribute {
                    owner,
                    entity_number,
                    point,
                } => {
                    self.has_attribute.insert(*owner);
                    if let Some(sk) = self.sketch_of(*owner) {
                        if sk != 0 {
                            self.attributes
                                .entry((sk, *point, *entity_number))
                                .or_insert(*owner);
                        }
                    }
                }
                Body::NameTable { entries } => {
                    for &(k, v) in entries {
                        self.names.entry(k).or_insert(v);
                        self.table_names.insert((r.number, k), v);
                    }
                }
                Body::ProjectionLink { curve, edge_item } => {
                    self.links.entry(*curve).or_insert(*edge_item);
                }
                Body::FacePlacement { transform } => {
                    self.on_face.insert(*transform);
                }
                Body::HoleCentres { points } => self.hole_points.extend(points),
                Body::ThreadNote {
                    owner,
                    designation,
                    tapered,
                } => {
                    self.threads
                        .entry(*owner)
                        .or_insert_with(|| (designation.clone(), *tapered));
                }
                _ => {}
            }
        }
    }

    fn sketch_of(&self, number: u32) -> Option<u32> {
        let m = self.m;
        if let Some(r) = m.get(number) {
            return r.sketch();
        }
        if m.failed.contains_key(&number) {
            return None;
        }
        let t = m.type_of(number)?;
        if Model::known_type(t) {
            return None;
        }
        m.sketch_by_header(number)
            .filter(|&s| m.type_of(s) == Some(n::SKETCH))
    }

    fn name_of(&self, number: u32, fallback: &str) -> String {
        match self.labels.get(&number) {
            Some(name) => name.clone(),
            None => format!("{fallback}{number}"),
        }
    }

    // records -----------------------------------------------------------------------------------
    fn point(&self, number: u32) -> Option<Point> {
        match self.m.get(number)?.body {
            Body::Point {
                x, y, reference, ..
            } => Some(Point { x, y, reference }),
            _ => None,
        }
    }

    fn line(&self, number: u32) -> Option<Line<'a>> {
        match &self.m.get(number)?.body {
            Body::Line {
                points,
                construction,
                reference,
                ..
            } => Some(Line {
                number,
                points,
                construction: *construction,
                reference: *reference,
            }),
            _ => None,
        }
    }

    fn circle(&self, number: u32) -> Option<Circle<'a>> {
        match &self.m.get(number)?.body {
            Body::Circle {
                ends,
                center,
                radius,
                closed,
                construction,
                reference,
                ..
            } => Some(Circle {
                number,
                ends,
                center: *center,
                radius: *radius,
                closed: *closed,
                construction: *construction,
                reference: *reference,
            }),
            _ => None,
        }
    }

    /// The ellipse or spline in the node, as SolidCraft can be given it; `None` when the node
    /// is neither, the reason when it cannot be drawn as the same curve.
    /// The curve `id` of the store of sketch curves as it lies in the sketch with `frame`
    /// (cm): the store keeps it in the part's space, a spline, and what the sketch shows is
    /// that curve seen along the sketch's normal.
    fn curve_of_store(&self, id: u32, frame: Option<Frame>, drawn: bool) -> R<(Nurbs, f64)> {
        let unread = "its shape is not in the sketch but in the part's store of curves";
        let (parsed, node) = self.store_of_curves().map_err(|why| format!("{unread}, {why}"))?;
        let Some(frame) = frame else {
            return Err(format!(
                "{unread}, and where the sketch lies in the part is not known"
            ));
        };
        let curve = crate::brep::stored_curve(parsed, node, id as i32).map_err(|b| {
            format!(
                "{unread}, as a curve that is not read ({})",
                b.reasons.join("; ")
            )
        })?;
        Self::flat_spline(curve, frame, drawn).map_err(|why| format!("{unread}, {why}"))
    }

    /// The store of sketch curves, split into its records, and its bytes.
    fn store_of_curves(&self) -> R<(&crate::brep::Parsed, &'a [u8])> {
        let Some(node) = self.m.bytes_of(crate::brep::SOLID_NODE) else {
            return Err("which the file does not have".into());
        };
        let parsed = self
            .curve_store
            .get_or_init(|| crate::brep::Parsed::of(node).map_err(|b| b.reasons.join("; ")));
        match parsed {
            Ok(parsed) => Ok((parsed, node)),
            Err(why) => Err(format!("which could not be read ({why})")),
        }
    }

    /// The spline `curve` of the part (mm) in the sketch with `frame` (cm), and how far (mm) it
    /// may be from the true one; `drawn`: it must lie in the sketch's plane.
    fn flat_spline(curve: Curve, frame: Frame, drawn: bool) -> R<(Nurbs, f64)> {
        let Curve::Spline {
            degree,
            knots,
            multiplicities,
            points,
            weights,
            tolerance,
            ..
        } = curve
        else {
            return Err("and is not a spline there".into());
        };
        if tolerance > NEAR_SPLINE {
            return Err(format!(
                "where only a spline near the true curve is kept (within {} mm), not the curve itself",
                num(tolerance)
            ));
        }
        let local: Vec<V3> = points.iter().map(|p| frame.local(*p)).collect();
        let size = local.iter().flatten().fold(1e-3f64, |s, v| s.max(v.abs()));
        let level = (1e-7 * size).max(tolerance);
        if drawn && local.iter().any(|p| p[2].abs() > level) {
            return Err("and does not lie in the sketch's plane there".into());
        }
        let curve = Nurbs {
            degree,
            knots: knots
                .iter()
                .zip(&multiplicities)
                .flat_map(|(k, m)| std::iter::repeat(*k).take(*m))
                .collect(),
            weights: weights.unwrap_or_default(),
            points: local.iter().map(|p| [p[0] / 10.0, p[1] / 10.0]).collect(),
        };
        Ok((curve, tolerance))
    }

    /// The piece of a spline between the two `ends` of its node, which lie on it within `off`
    /// (cm); none when they do not. Of a closed spline it is the piece that runs from the first
    /// end to the second the way its parameter rises, all of it when the two are one point, and
    /// none when that piece runs across the place where the spline starts.
    fn piece_between(curve: &Nurbs, ends: [V2; 2], off: f64) -> Option<Nurbs> {
        let flat = Flat::new(curve.clone());
        let (lo, hi) = flat.range();
        let place = |p: V2| {
            let (t, d) = flat.nearest(p, lo, hi);
            (d <= off).then_some(t)
        };
        let (a, b) = (place(ends[0])?, place(ends[1])?);
        if curve.refused().is_some() {
            return None;
        }
        if flat.closed() && ends[0] == ends[1] {
            return Some(curve.clone());
        }
        let (from, to) = match flat.closed() {
            true => (a, b),
            false => (a.min(b), a.max(b)),
        };
        if to - from <= 1e-9 * (hi - lo) {
            return None;
        }
        Some(curve.part(from, to))
    }

    /// The piece of an ellipse of the node `number`, longer at both ends: by a quarter turn, or
    /// by half of what is missing to the whole.
    fn longer_ellipse(&self, number: u32) -> Option<Nurbs> {
        let Body::Ellipse {
            points,
            center,
            direction: d,
            radii: [a, b],
            closed: false,
            ..
        } = &self.m.get(number)?.body
        else {
            return None;
        };
        let c = self.point(*center)?;
        let angle = |k: usize| {
            let p = self.point(*points.get(k)?)?;
            let (x, y) = (p.x - c.x, p.y - c.y);
            Some(((y * d[0] - x * d[1]) / b).atan2((x * d[0] + y * d[1]) / a))
        };
        let (from, to) = (angle(0)?, angle(1)?);
        let sweep = (to - from).rem_euclid(TAU);
        let more = (0.5 * (TAU - sweep)).min(0.25 * TAU);
        Some(Nurbs::ellipse([c.x, c.y], *d, *a, *b, from - more, sweep + 2.0 * more))
    }

    fn free_curve(&self, number: u32, frame: Option<Frame>) -> Option<R<FreeCurve<'a>>> {
        let projected = self.links.contains_key(&number);
        match &self.m.get(number)?.body {
            Body::Ellipse {
                points,
                center,
                direction,
                radii,
                closed,
                construction,
                reference,
                ..
            } => {
                let (d, [a, b]) = (*direction, *radii);
                let read = || -> R<FreeCurve<'a>> {
                    let c = self.point(*center).ok_or("its centre could not be read")?;
                    if !(a > 1e-9 && b > 1e-9 && a.is_finite() && b.is_finite())
                        || (hypot(d[0], d[1]) - 1.0).abs() > 1e-9
                    {
                        return Err("its axes could not be read".into());
                    }
                    let centre = [c.x, c.y];
                    let common = |curve: Nurbs, ellipse, what, note: Option<&str>| FreeCurve {
                        points,
                        ellipse,
                        curve,
                        what,
                        note: note.map(str::to_string),
                        near: 0.0,
                        construction: *construction,
                        projected: projected || *reference,
                    };
                    if *closed {
                        let (major, minor) = if a >= b {
                            ([c.x + a * d[0], c.y + a * d[1]], b)
                        } else {
                            ([c.x - b * d[1], c.y + b * d[0]], a)
                        };
                        let curve = Nurbs::ellipse(centre, d, a, b, 0.0, TAU);
                        return Ok(common(
                            curve,
                            Some((*center, centre, major, minor)),
                            "an ellipse",
                            None,
                        ));
                    }
                    // a piece: counter-clockwise from its first end to its second
                    let mut angles = [0.0; 2];
                    for (k, angle) in angles.iter_mut().enumerate() {
                        let p = points
                            .get(k)
                            .and_then(|&p| self.point(p))
                            .ok_or("its end points could not be read")?;
                        let (u, v) = (
                            ((p.x - c.x) * d[0] + (p.y - c.y) * d[1]) / a,
                            (-(p.x - c.x) * d[1] + (p.y - c.y) * d[0]) / b,
                        );
                        if (hypot(u, v) - 1.0).abs() > 1e-6 {
                            return Err("its end points do not lie on it".into());
                        }
                        *angle = v.atan2(u);
                    }
                    let sweep = (angles[1] - angles[0]).rem_euclid(TAU);
                    if points.len() < 2 || points[0] == points[1] || sweep < 1e-9 {
                        return Err("its end points could not be read".into());
                    }
                    Ok(common(
                        Nurbs::ellipse(centre, d, a, b, angles[0], sweep),
                        None,
                        "a piece of an ellipse",
                        Some("it is drawn as the same curve, a spline; SolidCraft's sketch has no ellipse with ends, so its centre and axes are not kept"),
                    ))
                };
                Some(
                    read().map_err(|why| {
                        format!("an ellipse in sketch {{}} is not carried over: {why}")
                    }),
                )
            }
            Body::Spline {
                points,
                curve,
                range,
                stored,
                construction,
                reference,
                ..
            } => {
                let fit = self.m.type_of(number) == Some(n::FIT_SPLINE);
                let read = || -> R<FreeCurve<'a>> {
                    let piece = "only a piece of the stored spline is the curve, and its ends do not say which";
                    let end = |k: usize| {
                        let p = self.point(*points.get(k)?)?;
                        Some([p.x, p.y])
                    };
                    let ends = end(0).zip(end(1));
                    let far = |a: V2, b: V2| hypot(a[0] - b[0], a[1] - b[1]);
                    let size_of = |c: &Nurbs| {
                        c.points.iter().flatten().fold(1e-3f64, |s, v| s.max(v.abs()))
                    };
                    let (curve, near) = match curve {
                        Some(curve) => {
                            let (lo, hi) = curve.range();
                            if (range[0] - lo).abs() > 1e-12 * (hi - lo)
                                || (range[1] - hi).abs() > 1e-12 * (hi - lo)
                            {
                                return Err(piece.into());
                            }
                            (curve.clone(), 0.0)
                        }
                        None => {
                            let (mut c, near) =
                                self.curve_of_store(*stored, frame, !(projected || *reference))?;
                            let (a, b) = ends.ok_or(piece)?;
                            // it is the whole spline when the spline ends where the node's ends are
                            let off = (1e-6 * size_of(&c)).max(near / 10.0).max(1e-6);
                            let whole = |c: &Nurbs, a, b| {
                                far(c.points[0], a) <= off && far(c.points[c.points.len() - 1], b) <= off
                            };
                            if !whole(&c, a, b) && !whole(&c, b, a) {
                                c = Self::piece_between(&c, [a, b], off).ok_or(piece)?;
                            }
                            let last = c.points.len() - 1;
                            if whole(&c, a, b) || whole(&c, b, a) {
                                // the curves that go on from it do so at the node's own ends
                                let (first, end) = if whole(&c, a, b) { (a, b) } else { (b, a) };
                                c.points[0] = first;
                                c.points[last] = end;
                            }
                            (c, near)
                        }
                    };
                    if let Some(why) = curve.refused() {
                        return Err(format!("it is {why}"));
                    }
                    Ok(FreeCurve {
                        points,
                        ellipse: None,
                        curve,
                        what: "a spline",
                        note: if near > 0.0 {
                            Some(format!("the file keeps only a spline near the true curve, within {} mm, and that one is drawn", num(near)))
                        } else {
                            fit.then(|| "it is drawn as the same curve by its control points; its fit points and their handles are not kept".to_string())
                        },
                        near,
                        construction: *construction,
                        projected: projected || *reference,
                    })
                };
                Some(
                    read().map_err(|why| {
                        format!("a spline in sketch {{}} is not carried over: {why}")
                    }),
                )
            }
            Body::Offset {
                points,
                source,
                distance,
                construction,
                reference,
                ..
            } => {
                let read = || -> R<FreeCurve<'a>> {
                    let known = matches!(
                        self.m.type_of(*source),
                        Some(n::ELLIPSE | n::FIT_SPLINE | n::CURVE)
                    );
                    let from = known
                        .then(|| self.free_curve(*source, frame))
                        .flatten()
                        .ok_or("the curve it is offset from could not be read")??;
                    let (mut curve, mut off) = crate::offset::beside(&from.curve, *distance)
                        .ok_or("it turns back on itself or has a corner")?;
                    let end = |k: usize| {
                        let p = self.point(*points.get(k)?)?;
                        Some([p.x, p.y])
                    };
                    if let Some((a, b)) = end(0).zip(end(1)) {
                        let ends = [a, b];
                        // a trimmed offset can go on past the ends of a piece of an ellipse
                        let longer = || {
                            let whole = self.longer_ellipse(*source)?;
                            let (curve, off) = crate::offset::beside(&whole, *distance)?;
                            Some((Self::piece_between(&curve, ends, off.max(1e-6))?, off))
                        };
                        (curve, off) = Self::piece_between(&curve, ends, off.max(1e-6))
                            .map(|c| (c, off))
                            .or_else(longer)
                            .ok_or("its end points do not say which piece of it is meant")?;
                        let last = curve.points.len() - 1;
                        let far = |a: V2, b: V2| hypot(a[0] - b[0], a[1] - b[1]);
                        let turned = far(curve.points[0], ends[0]) > far(curve.points[0], ends[1]);
                        curve.points[0] = ends[turned as usize];
                        curve.points[last] = ends[1 - turned as usize];
                    }
                    if let Some(why) = curve.refused() {
                        return Err(format!("it is {why}"));
                    }
                    Ok(FreeCurve {
                        points,
                        ellipse: None,
                        curve,
                        what: "an offset curve",
                        note: Some(format!(
                            "it is drawn as a spline that keeps the distance within {} mm; the \
                             distance and the curve it was offset from are not kept",
                            num(10.0 * off)
                        )),
                        near: 0.0,
                        construction: *construction,
                        projected: projected || *reference,
                    })
                };
                Some(read().map_err(|why| {
                    format!("an offset curve in sketch {{}} is not carried over: {why}")
                }))
            }
            _ => None,
        }
    }

    fn ends_of(&self, ln: &Line) -> Option<(Point, Point)> {
        Some((
            self.point(*ln.points.first()?)?,
            self.point(*ln.points.get(1)?)?,
        ))
    }

    /// The points a projected line without a source edge is drawn between: its own ends, or
    /// further out where a profile runs along it. The projection of an axis has no end in
    /// Inventor; the two points the file stores for it can lie anywhere on it (FORMAT.md, *The projection of an axis has no ends*).
    fn reach(&self, ln: &Line) -> (u32, u32) {
        let own = (ln.points[0], ln.points[1]);
        let (Some((p, q)), Some(used)) = (self.ends_of(ln), self.profile_ends.get(&ln.number))
        else {
            return own;
        };
        let d = [q.x - p.x, q.y - p.y];
        let length = hypot(d[0], d[1]);
        if length < 1e-9 {
            return own;
        }
        let (mut low, mut high) = ((0.0, own.0), (length, own.1));
        for &number in used {
            let Some(at) = self.point(number) else {
                continue;
            };
            let v = [at.x - p.x, at.y - p.y];
            let along = (v[0] * d[0] + v[1] * d[1]) / length;
            let off = (v[0] * d[1] - v[1] * d[0]) / length;
            if off.abs() > 1e-6 {
                continue;
            }
            if along < low.0 - 1e-6 {
                low = (along, number);
            }
            if along > high.0 + 1e-6 {
                high = (along, number);
            }
        }
        (low.1, high.1)
    }

    // parameters --------------------------------------------------------------------------------
    fn parameters(&mut self) {
        let m = self.m;
        for r in m.of_type(&[n::ANGLE]) {
            if let Body::Constraint {
                parameter,
                parameter_is_ref: true,
                ..
            } = r.body
            {
                self.angle_params.insert(parameter);
            }
        }
        for f in m.of_type(&[n::FEATURE]) {
            if let Body::Feature { properties } = &f.body {
                if self.kind_of(f) == Some(Kind::Extrude) && properties.len() > 5 {
                    self.angle_params.insert(properties[5]);
                }
                if self.kind_of(f) == Some(Kind::Revolve) {
                    self.angle_params.insert(properties[4]);
                }
            }
        }
        struct P<'p> {
            number: u32,
            name: &'p str,
            unit: u32,
            formula: u32,
            value: f64,
        }
        let params: Vec<P> = m
            .of_type(&[n::PARAMETER])
            .filter_map(|r| match &r.body {
                Body::Parameter {
                    name,
                    unit,
                    formula,
                    value,
                } => Some(P {
                    number: r.number,
                    name,
                    unit: *unit,
                    formula: *formula,
                    value: *value,
                }),
                _ => None,
            })
            .collect();
        let mut safe: HashMap<&str, String> = HashMap::new();
        let mut taken: HashSet<String> = HashSet::new();
        for p in &params {
            if !p.name.is_empty() && !safe.contains_key(p.name) && valid_name(p.name) {
                safe.insert(p.name, p.name.to_string());
                taken.insert(p.name.to_lowercase());
            }
        }
        for p in &params {
            if !p.name.is_empty() && !safe.contains_key(p.name) {
                let new = renamed(p.name, &mut taken);
                self.lose(
                    "degraded",
                    p.name,
                    format!("parameter {} is renamed to {new}", p.name),
                    "param-name",
                );
                safe.insert(p.name, new);
            }
        }
        self.text_parameters(&mut taken);
        // inside an assembly every name gets the part's prefix: the names stay apart as they were
        if !self.param_prefix.is_empty() {
            for name in safe.values_mut() {
                *name = format!("{}{name}", self.param_prefix);
            }
        }
        // name -> the parameter that stands for it
        let mut first: HashMap<&str, usize> = HashMap::new();
        for (i, p) in params.iter().enumerate() {
            if !p.name.is_empty() {
                first.entry(p.name).or_insert(i);
                self.param_names.insert(p.number, safe[p.name].clone());
            }
        }
        // a name held twice with two values: the later one counts when what refers to the first
        // has the value of the later (FORMAT.md "Parameters held twice")
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(1.0);
        let later: HashMap<&str, usize> = params
            .iter()
            .enumerate()
            .filter(|(i, p)| first.get(p.name).is_some_and(|f| f != i))
            .map(|(i, p)| (p.name, i))
            .collect();
        let mut of_later = 0;
        let mut of_first = 0;
        for p in params.iter().filter(|p| !later.contains_key(p.name)) {
            let Some(Body::FormulaParameter { operand }) = m.get(p.formula).map(|f| &f.body) else {
                continue;
            };
            let Some(old) = params.iter().find(|q| q.number == *operand) else {
                continue;
            };
            let Some(new) = later.get(old.name).map(|&i| &params[i]) else {
                continue;
            };
            if !near(old.value, new.value) {
                of_later += usize::from(near(p.value, new.value));
                of_first += usize::from(!near(p.value, new.value));
            }
        }
        if of_later > 0 && of_first == 0 {
            first.extend(later);
        }
        let angle_names: HashSet<&str> = params
            .iter()
            .filter(|p| !p.name.is_empty() && self.angle_params.contains(&p.number))
            .map(|p| p.name)
            .collect();

        struct Walk<'w, 'p> {
            params: &'w [P<'p>],
            first: &'w HashMap<&'p str, usize>,
            safe: &'w HashMap<&'p str, String>,
            angle_names: &'w HashSet<&'p str>,
            done: HashSet<&'p str>,
            active: HashSet<&'p str>,
        }
        fn quantity_of(c: &Converter, w: &Walk, p: &P) -> Quantity {
            if w.angle_names.contains(p.name) {
                Quantity::Angle
            } else {
                match c.unit_kind(p.unit) {
                    Some("angle") => Quantity::Angle,
                    Some("number") => Quantity::Number,
                    _ => Quantity::Length,
                }
            }
        }
        /// The formula of parameter `i`, which is of sums, differences, products and
        /// quotients, in SolidCraft's words; `None` unless every part of it can be said and
        /// SolidCraft comes to the value the file has for the parameter (MAPPING.md
        /// "Parameters"). The parameters it names are emitted first.
        fn formula_of<'p>(
            c: &mut Converter,
            w: &mut Walk<'_, 'p>,
            i: usize,
            quantity: Quantity,
        ) -> Option<String> {
            use crate::formula::{self, Formula, Written};
            let m = c.m;
            let p = &w.params[i];
            let tree = formula::read(m, p.formula)?;
            let mut named: Vec<(u32, usize)> = Vec::new();
            for node in tree.parameters() {
                let name = match m.get_as(node, n::PARAMETER).map(|r| &r.body) {
                    Some(Body::Parameter { name, .. })
                        if !name.is_empty() && name != p.name && !w.active.contains(name.as_str()) =>
                    {
                        name.as_str()
                    }
                    _ => return None,
                };
                named.push((node, *w.first.get(name)?));
            }
            for &(_, at) in &named {
                put(c, w, at);
            }
            // (powers of length, of angle) and the value as SolidCraft has it
            let powers = |q: Quantity| match q {
                Quantity::Length => (1, 0),
                Quantity::Angle => (0, 1),
                Quantity::Number => (0, 0),
            };
            let said = |q: Quantity, v: f64| match q {
                Quantity::Length => v * 10.0,
                Quantity::Angle => v.to_degrees(),
                Quantity::Number => v,
            };
            // a number as short as the other values are written when that is the same number
            let number = |v: f64| {
                let short = text(v);
                match short.parse::<f64>() {
                    Ok(r) if (r - v).abs() <= 1e-12 * v.abs().max(1.0) => (r, short),
                    _ => (v, formula::exact(v)),
                }
            };
            let mut leaf = |f: &Formula| match f {
                Formula::Number { value, unit } => {
                    let kind = match &m.get_as(*unit, n::UNIT)?.body {
                        Body::Unit { over, under } if under.is_empty() && over.len() == 1 => {
                            n::formula_unit_kind(m.type_of(over[0])?)?
                        }
                        _ => return None,
                    };
                    let (q, unit) = match kind {
                        "length" => (Quantity::Length, " mm"),
                        "angle" => (Quantity::Angle, " deg"),
                        _ => (Quantity::Number, ""),
                    };
                    let (v, digits) = number(said(q, *value));
                    let (length, angle) = powers(q);
                    Some(Written::leaf(v, length, angle, format!("{digits}{unit}")))
                }
                Formula::Parameter(node) => {
                    let q = &w.params[named.iter().find(|(n, _)| n == node)?.1];
                    let quantity = quantity_of(c, w, q);
                    let (length, angle) = powers(quantity);
                    Some(Written::leaf(
                        said(quantity, q.value),
                        length,
                        angle,
                        w.safe[q.name].clone(),
                    ))
                }
                _ => None,
            };
            let written = formula::write(&tree, &mut leaf)?;
            let want = said(quantity, p.value);
            (powers(quantity) == (written.length, written.angle)
                && (written.value - want).abs() <= 1e-9 * want.abs().max(1.0))
            .then_some(written.text)
        }
        fn put<'p>(c: &mut Converter, w: &mut Walk<'_, 'p>, i: usize) {
            let p = &w.params[i];
            if w.done.contains(p.name) || w.active.contains(p.name) {
                return;
            }
            w.active.insert(p.name);
            let m = c.m;
            let quantity = quantity_of(c, w, p);
            let value = match quantity {
                Quantity::Angle => format!("{} deg", text(p.value.to_degrees())),
                Quantity::Length => format!("{} mm", text(p.value * 10.0)),
                Quantity::Number => text(p.value),
            };
            let mut expression = value.clone();
            let mut literal = true;
            let ftype = if p.formula != 0 {
                m.type_of(p.formula)
            } else {
                None
            };
            let formula = if p.formula != 0 {
                m.get(p.formula)
            } else {
                None
            };
            match (ftype, formula.map(|f| &f.body)) {
                (Some(n::FORMULA_PARAMETER), Some(Body::FormulaParameter { operand })) => {
                    let target = match m.get_as(*operand, n::PARAMETER).map(|r| &r.body) {
                        Some(Body::Parameter { name, .. }) if !name.is_empty() && name != p.name && !w.active.contains(name.as_str()) => Some(name.as_str()),
                        _ => None,
                    };
                    match target.and_then(|t| w.first.get_key_value(t)) {
                        Some((_, &at)) if quantity_of(c, w, &w.params[at]) != quantity => c.lose(
                            "degraded",
                            p.name,
                            format!("parameter {} refers to a parameter of another unit; its value {value} is kept", p.name),
                            "param-formula",
                        ),
                        Some((&name, &at)) => {
                            put(c, w, at);
                            expression = w.safe[name].clone();
                            literal = false;
                        }
                        None => c.lose(
                            "degraded",
                            p.name,
                            format!("parameter {} refers to a parameter that was not found; its value {value} is kept", p.name),
                            "param-formula",
                        ),
                    }
                }
                (Some(n::FORMULA_NUMBER), Some(_)) => {}
                _ if p.formula != 0 => match formula_of(c, w, i, quantity) {
                    Some(formula) => {
                        expression = formula;
                        literal = false;
                    }
                    None => c.lose("degraded", p.name, format!("the formula of parameter {} is not carried over; its value {value} is kept", p.name), "param-formula"),
                },
                _ => {}
            }
            c.out.parameters.push(Parameter {
                name: w.safe[p.name].clone(),
                expression,
                quantity,
                literal,
            });
            w.active.remove(p.name);
            w.done.insert(p.name);
        }
        let mut walk = Walk {
            params: &params,
            first: &first,
            safe: &safe,
            angle_names: &angle_names,
            done: HashSet::new(),
            active: HashSet::new(),
        };
        for (i, p) in params.iter().enumerate() {
            if !p.name.is_empty() && first[p.name] == i {
                put(self, &mut walk, i);
            }
        }
    }

    /// The parameters that hold a text (MAPPING.md "Parameters"); `taken` are the names the
    /// other parameters have.
    fn text_parameters(&mut self, taken: &mut HashSet<String>) {
        let m = self.m;
        let nodes: Vec<u32> = m.numbers_of(n::TEXT_PARAMETER).collect();
        for node in nodes {
            let Some((name, text)) = crate::formula::text_parameter(m, node) else {
                self.lose(
                    "dropped",
                    "Text parameter",
                    "a text parameter could not be read and is not carried over".into(),
                    "param-text",
                );
                continue;
            };
            // a command says a text between quotes of one kind
            if name.is_empty() || (text.contains('"') && text.contains('\'')) {
                let why = if name.is_empty() {
                    "it has no name"
                } else {
                    "it holds both kinds of quotation marks"
                };
                self.lose(
                    "dropped",
                    &name,
                    format!("the text parameter {name} with the text {text:?} is not carried over: {why}"),
                    "param-text",
                );
                continue;
            }
            let new = if valid_name(&name) && taken.insert(name.to_lowercase()) {
                name.clone()
            } else {
                let new = renamed(&name, taken);
                self.lose(
                    "degraded",
                    &name,
                    format!("parameter {name} is renamed to {new}"),
                    "param-name",
                );
                new
            };
            self.out.text_parameters.push(TextParameter {
                name: format!("{}{new}", self.param_prefix),
                text,
            });
        }
    }

    /// `length`, `angle` or `number` when the parameter's unit node says so.
    fn unit_kind(&self, unit: u32) -> Option<&'static str> {
        match &self.m.get_as(unit, n::UNIT)?.body {
            Body::Unit { over, under } if under.is_empty() && over.len() == 1 => {
                n::unit_kind(self.m.type_of(over[0])?)
            }
            _ => None,
        }
    }

    /// The emitted name of a parameter node.
    fn parameter(&self, number: u32) -> Option<&str> {
        self.param_names.get(&number).map(String::as_str)
    }

    fn parameter_value(&self, number: u32) -> Option<f64> {
        match self.m.get_as(number, n::PARAMETER)?.body {
            Body::Parameter { value, .. } => Some(value),
            _ => None,
        }
    }

    // sketches ----------------------------------------------------------------------------------
    fn sketch_slot(&mut self, number: u32) -> R<usize> {
        if let Some(&slot) = self.sketch_slot.get(&number) {
            return Ok(slot);
        }
        let Some(Body::Sketch {
            entities,
            transform,
        }) = self.m.get_as(number, n::SKETCH).map(|r| &r.body)
        else {
            return Err("its sketch could not be read".into());
        };
        let Some(Body::Transform { matrix: t }) =
            self.m.get_as(*transform, n::TRANSFORM).map(|r| &r.body)
        else {
            return Err("the placement of its sketch could not be read".into());
        };
        let col = |j: usize| [t[0][j], t[1][j], t[2][j]];
        let frame = Frame {
            origin: mul(col(3), 10.0),
            x: unit(col(0))?,
            y: unit(col(1))?,
            normal: unit(col(2))?,
        };
        let state = SketchState {
            number,
            entities: entities.clone(),
            transform: *transform,
            name: self.name_of(number, "Sketch"),
            frame: Some(frame),
            swap: Some(false),
            ..Default::default()
        };
        self.sketches.push(state);
        self.sketch_slot.insert(number, self.sketches.len() - 1);
        Ok(self.sketches.len() - 1)
    }

    /// The slot of a sketch, converting the sketch first if that has not happened.
    fn need_sketch(&mut self, number: u32) -> R<usize> {
        let slot = self.sketch_slot(number)?;
        if self.sketches[slot].failed {
            return Err(format!(
                "its sketch {} was not carried over",
                self.sketches[slot].name
            ));
        }
        if self.emitting.contains(&number) {
            return Err("its sketch depends on itself".into());
        }
        if !self.sketches[slot].emitted {
            let (mark, lost) = (self.out.steps.len(), self.out.losses.len());
            let mut st = std::mem::take(&mut self.sketches[slot]);
            st.emitted = true;
            self.emitting.insert(number);
            let result = self.emit_sketch(&mut st);
            self.emitting.remove(&number);
            let name = st.name.clone();
            if result.is_err() {
                st.failed = true;
                st.ids.clear();
                st.shapes.clear();
            }
            self.sketches[slot] = st;
            if let Err(reason) = result {
                self.out.steps.truncate(mark);
                self.out.losses.truncate(lost);
                // sketches it had made on the way for their curves went with it
                let kept: HashSet<&str> = self
                    .out
                    .steps
                    .iter()
                    .filter_map(|s| match s {
                        Step::Sketch(s) => Some(s.name.as_str()),
                        _ => None,
                    })
                    .collect();
                for other in self
                    .sketches
                    .iter_mut()
                    .filter(|o| o.emitted && !o.failed && !kept.contains(o.name.as_str()))
                {
                    other.emitted = false;
                    other.ids.clear();
                    other.shapes.clear();
                }
                self.lose(
                    "dropped",
                    &name,
                    format!("sketch {name} could not be converted ({reason})"),
                    "sketch-error",
                );
                return Err(format!("its sketch {name} was not carried over"));
            }
        }
        Ok(slot)
    }

    /// (point on a body face in the sketch plane, SolidCraft's frame there)
    fn face_pick(&self, st: &SketchState) -> Option<(V3, Frame)> {
        let f = st.frame();
        if self.unfaithful {
            // the body is no longer the one the file had: a pick could land anywhere
            return None;
        }
        let mut order: Vec<&Built> = self.built.iter().map(|(_, b)| b).collect();
        order.sort_by_key(|b| b.order);
        for b in order {
            if b.kind != Kind::Extrude
                || !matches!(b.operation, Some(Operation::New | Operation::Join))
                || b.outer.is_empty()
            {
                continue;
            }
            let Some(bf) = b.frame else { continue };
            if (dot(bf.normal, f.normal).abs() - 1.0).abs() > 1e-9 {
                continue;
            }
            for (h, outward) in [(b.high, bf.normal), (b.low, mul(bf.normal, -1.0))] {
                if dot(sub(bf.world(0.0, 0.0, h), f.origin), f.normal).abs() > 1e-6 {
                    continue;
                }
                if b.operation == Some(Operation::Join) && h.abs() < 1e-9 {
                    continue; // where a join starts it usually sits on the body: no face there
                }
                // a shell has removed this cap: what is left of it is the rim of the wall
                if self.opened.iter().any(|&w| {
                    let l = bf.local(w);
                    (l[2] - h).abs() <= 1e-6 && geom::inside(&b.outer[0], [l[0], l[1]])
                }) {
                    continue;
                }
                let key = [
                    outward[0].round_ties_even(),
                    outward[1].round_ties_even(),
                    outward[2].round_ties_even(),
                ];
                let Some((ax, ay)) = face_axes([key[0] as i64, key[1] as i64, key[2] as i64])
                else {
                    continue;
                };
                if !near(key, outward, 1e-9) {
                    continue;
                }
                // the front of a sheet has axes of its own there, those of its flat pattern
                let mut fronts = self.fronts.values().chain(self.sheets.values().flatten());
                if fronts.any(|(_, out)| dot(*out, outward) > -1.0 + 1e-6) {
                    continue;
                }
                let later: Vec<[V3; 2]> = self
                    .built
                    .iter()
                    .filter(|(_, o)| o.order > b.order)
                    .filter_map(|(_, o)| o.bbox)
                    .collect();
                let rounds = self.rounds();
                let free = |p: V2| {
                    let w = bf.world(p[0], p[1], h);
                    !later.iter().any(|[lo, hi]| {
                        (0..3).all(|i| lo[i] - 1e-6 <= w[i] && w[i] <= hi[i] + 1e-6)
                    }) && !rounds
                        .iter()
                        .any(|&(solid, face)| crate::blend::in_round(solid, face, w))
                };
                // SolidCraft refuses a pick closer to another face than a thousandth of the body's size
                let size = self
                    .body
                    .map_or(0.0, |[lo, hi]| dot(sub(hi, lo), sub(hi, lo)).sqrt());
                let Some(p) = geom::interior_point(&b.outer[0], &b.holes, &free, 3e-3 * size)
                else {
                    continue;
                };
                let o = mul(outward, dot(f.origin, outward)); // the part origin dropped onto the face plane
                return Some((
                    bf.world(p[0], p[1], h),
                    Frame {
                        origin: o,
                        x: ax,
                        y: ay,
                        normal: outward,
                    },
                ));
            }
        }
        None
    }

    /// The faces of the final body that the fillets carried over so far left: where they
    /// are, the faces beside them are gone (MAPPING.md "Sketch on a face").
    fn rounds(&self) -> Vec<(&'a Solid, &'a crate::brep::Face)> {
        let Some(solid) = self.solid else {
            return Vec::new();
        };
        let fillets: HashSet<u32> = self
            .built
            .iter()
            .filter(|(_, b)| b.kind == Kind::Fillet)
            .filter_map(|(f, _)| self.m.get(*f)?.index)
            .collect();
        solid
            .faces
            .iter()
            .filter(|f| {
                f.blends
                    .iter()
                    .any(|(feature, _)| fillets.contains(feature))
            })
            .map(|f| (solid, f))
            .collect()
    }

    fn items(&mut self) -> &mut Vec<Item> {
        match self.out.steps.last_mut() {
            Some(Step::Sketch(s)) => &mut s.items,
            _ => unreachable!("sketch items are made while their sketch is the last step"),
        }
    }

    fn emit_sketch(&mut self, st: &mut SketchState) -> R<()> {
        let m = self.m;
        let f = st.frame();
        let mut plane = None;
        let mut normal = cross(f.x, f.y);
        if near(f.origin, [0.0; 3], EPS) {
            for (name, px, py) in ORIGIN_PLANES {
                if near(f.x, px, EPS) && near(f.y, py, EPS) {
                    plane = Some(SketchPlane::Origin(name));
                }
            }
        }
        let mut frame = f;
        if let Some(out) = self.for_a_wrap(st) {
            plane = Some(SketchPlane::Free);
            st.out = Some(out);
            frame = out;
        }
        if plane.is_none() && self.on_face.contains(&st.transform) {
            match self.face_pick(st) {
                Some((at, out)) => {
                    plane = Some(SketchPlane::Face(vec3(at)));
                    normal = out.normal;
                    let ex = [dot(f.x, out.x), dot(f.x, out.y)];
                    st.swap = if (ex[0].abs() - 1.0).abs() < 1e-9 {
                        Some(false)
                    } else if (ex[1].abs() - 1.0).abs() < 1e-9 {
                        Some(true)
                    } else {
                        None
                    };
                    let same = near(out.origin, f.origin, 1e-6) && near(out.x, f.x, EPS) && near(out.y, f.y, EPS);
                    st.out = (!same).then_some(out);
                    frame = out;
                }
                None => self.lose(
                    "degraded",
                    &st.name,
                    format!("sketch {} was placed on a face; it is now a free plane at the same position", st.name),
                    "sketch-face",
                ),
            }
        }
        st.flip = dot(normal, f.normal) < 0.0;
        let turned = st.out.is_some_and(|out| {
            dot(f.x, out.x) * dot(f.y, out.y) - dot(f.x, out.y) * dot(f.y, out.x) < 0.0
        });

        let mut entities: Vec<u32> = Vec::new();
        for &e in &st.entities {
            if e != 0 && !entities.contains(&e) {
                entities.push(e);
            }
        }
        let lines: Vec<Line> = entities.iter().filter_map(|&e| self.line(e)).collect();
        let all_circles: Vec<Circle> = entities.iter().filter_map(|&e| self.circle(e)).collect();

        // Projected curves in the same place of the sketch: SolidCraft projects into a place
        // once, so each later one (key) is the first one (value). `bound`: the first ones that
        // bound a profile, themselves or through a later one.
        let mut twins: HashMap<u32, u32> = HashMap::new();
        let mut bound: HashSet<u32> = HashSet::new();
        {
            let is_projected =
                |number: u32, reference: bool| reference || self.links.contains_key(&number);
            let mut placed: Vec<(u32, Stored)> = Vec::new();
            let stored = lines
                .iter()
                .filter(|ln| {
                    // a line without a link that lies on an origin axis is that axis, unless
                    // it bounds a profile
                    is_projected(ln.number, ln.reference)
                        && (self.links.contains_key(&ln.number)
                            || self.profile_curves.contains(&ln.number)
                            || self.on_axis(st, ln).is_none())
                })
                .filter_map(|ln| Some((ln.number, self.stored_line(ln)?)))
                .chain(
                    all_circles
                        .iter()
                        .filter(|c| is_projected(c.number, c.reference))
                        .filter_map(|c| Some((c.number, self.stored_curve(c)?))),
                );
            for (number, stored) in stored {
                let first = match placed
                    .iter()
                    .find(|(_, other)| Self::same_place(other, &stored))
                {
                    Some(&(first, _)) => {
                        twins.insert(number, first);
                        first
                    }
                    None => {
                        placed.push((number, stored));
                        number
                    }
                };
                if self.profile_curves.contains(&number) {
                    bound.insert(first);
                }
            }
        }

        // projected arcs: the sketches they come from are made first
        // projected curves that are drawn instead, with the reason
        let mut drawn: HashMap<u32, String> = HashMap::new();
        let mut borrowed: Vec<(usize, ArcSource)> = Vec::new();
        for (i, c) in all_circles.iter().enumerate() {
            if c.closed
                || !(c.reference || self.links.contains_key(&c.number))
                || twins.contains_key(&c.number)
            {
                continue;
            }
            let found = self.arc_source(st, c).and_then(|(sketch, node)| {
                let slot = self.need_sketch(sketch).ok()?;
                Some(ArcSource::Sketch {
                    sketch: self.sketches[slot].name.clone(),
                    curve: self.sketches[slot].ids.get(&node)?.clone(),
                })
            });
            let found = match found {
                Some(source) => Ok(source),
                None => self
                    .stored_curve(c)
                    .ok_or_else(|| "its end points could not be read".to_string())
                    .and_then(|stored| self.source(st, c.number, &stored))
                    .map(|at| ArcSource::Edge(vec3(at))),
            };
            match found {
                Ok(source) => borrowed.push((i, source)),
                Err(why) => {
                    drawn.insert(c.number, why);
                }
            }
        }
        self.out.steps.push(Step::Sketch(Sketch {
            name: st.name.clone(),
            plane: plane.unwrap_or(SketchPlane::Free),
            frame,
            items: Vec::new(),
            wires: Vec::new(),
            shown: self.m.sketch_shown(st.number),
        }));
        let mut arcs = 0;
        // projected points made so far: SolidCraft numbers them `p1`, `p2`, ... through the sketch
        let mut linked = 0;
        for (i, source) in borrowed {
            let c = &all_circles[i];
            let read = match c.ends {
                [a, b, ..] => self
                    .point(*a)
                    .zip(self.point(*b))
                    .zip(self.point(c.center))
                    .map(|((pa, pb), pc)| (*a, *b, pa, pb, pc)),
                _ => None,
            };
            let (a, b, pa, pb, pc) =
                read.ok_or_else(|| "a projected arc without end points".to_string())?;
            arcs += 1;
            let id = format!("a{arcs}");
            // one that no profile uses is only there to be referred to: it must not cut regions
            let construction = !bound.contains(&c.number);
            // SolidCraft runs a projected arc counter-clockwise in the sketch it lands in
            let ((start, ps), (end, pe)) = if turned {
                ((b, pb), (a, pa))
            } else {
                ((a, pa), (b, pb))
            };
            let body = match source {
                ArcSource::Edge(_) => self.edge_body(c.number),
                ArcSource::Sketch { .. } => None,
            };
            self.items().push(Item::ProjectedArc {
                id: id.clone(),
                source,
                center_at: st.at(pc.x, pc.y),
                start_at: st.at(ps.x, ps.y),
                end_at: st.at(pe.x, pe.y),
                construction,
                body,
            });
            st.ids.insert(c.number, id.clone());
            for point in [c.center, start, end] {
                linked += 1;
                st.ids.entry(point).or_insert_with(|| format!("p{linked}"));
            }
            if !construction {
                let from = (pa.y - pc.y).atan2(pa.x - pc.x);
                let mut to = (pb.y - pc.y).atan2(pb.x - pc.x);
                if to <= from {
                    to += 2.0 * std::f64::consts::PI;
                }
                st.set_shape(
                    &id,
                    Shape::Arc([pc.x * 10.0, pc.y * 10.0], c.radius * 10.0, from, to),
                );
            }
        }
        let (mut constraints, mut others) = (Vec::new(), Vec::new());
        for &e in &entities {
            let t = m.type_of(e).unwrap_or("");
            if matches!(
                t,
                n::POINT | n::LINE | n::CIRCLE | n::ELLIPSE | n::FIT_SPLINE | n::CURVE | n::OFFSET_CURVE
            ) {
                if m.get(e).is_none() {
                    others.push(e);
                }
            } else if n::constraint_arity(t).is_some()
                || n::is_dimension(t)
                || !self.has_attribute.contains(&e)
            {
                constraints.push(e);
            } else {
                others.push(e);
            }
        }
        let point = |c: &Self, e: u32| {
            c.point(e)
                .ok_or_else(|| "a point of a curve could not be read".to_string())
        };
        let place = |c: &Self, st: &SketchState, e: u32| -> R<(Place, V2)> {
            let p = c.point(e);
            match st.ids.get(&e) {
                Some(id) => Ok((
                    Place::Id(id.clone()),
                    p.map_or([0.0, 0.0], |p| st.at(p.x, p.y)),
                )),
                None => {
                    let p = p.ok_or_else(|| "a point of a curve could not be read".to_string())?;
                    Ok((Place::At(st.at(p.x, p.y)), st.at(p.x, p.y)))
                }
            }
        };

        // 1. lines
        let mut count = 0;
        let mut axes: Vec<(&'static str, String)> = Vec::new();
        let axis_of: HashMap<u32, Option<&'static str>> = lines
            .iter()
            .filter(|ln| ln.reference && !self.links.contains_key(&ln.number))
            // SolidCraft's projected axis is a short line about the origin: a line on an axis
            // that bounds a profile is drawn with its own ends instead
            .filter(|ln| !self.profile_curves.contains(&ln.number))
            .map(|ln| (ln.number, self.on_axis(st, ln)))
            .collect();
        for ln in &lines {
            if ln.reference || self.links.contains_key(&ln.number) {
                let axis = axis_of.get(&ln.number).copied().flatten();
                if let Some(axis) = axis {
                    if let Some((_, id)) = axes.iter().find(|(a, _)| *a == axis) {
                        // an axis can be projected once: further pieces are that line
                        st.ids.insert(ln.number, id.clone());
                        continue;
                    }
                }
                if let Some(&first) = twins.get(&ln.number) {
                    self.twin(st, "edge", ln.number, first, &[], &[]);
                    continue;
                }
                let found = match (axis, self.stored_line(ln)) {
                    (Some(_), _) => Err(String::new()),
                    (None, Some(stored)) => self.source(st, ln.number, &stored),
                    (None, None) => Err("its end points could not be read".into()),
                };
                let source = match (axis, found) {
                    (Some(axis), _) => Some(ProjectionSource::Axis(axis)),
                    (None, Ok(at)) => Some(ProjectionSource::Edge(vec3(at))),
                    (None, Err(why)) => {
                        drawn.insert(ln.number, why);
                        None
                    }
                };
                if let Some(source) = source {
                    // one that no profile uses is only there to be referred to: it must not cut regions
                    let construction = axis.is_some()
                        || !(self.profile_curves.contains(&ln.number)
                            || bound.contains(&ln.number));
                    let (pa, pb) = self
                        .ends_of(ln)
                        .ok_or_else(|| "a projected line without end points".to_string())?;
                    let ends = [st.at(pa.x, pa.y), st.at(pb.x, pb.y)];
                    // of an edge seen end on SolidCraft makes one point and no line
                    let point = axis.is_none() && !redraw::has_length(&ends);
                    let id = if point {
                        linked += 1;
                        format!("p{linked}")
                    } else {
                        count += 1;
                        linked += 2;
                        format!("l{count}")
                    };
                    let body = match source {
                        ProjectionSource::Edge(_) => self.edge_body(ln.number),
                        ProjectionSource::Axis(_) => None,
                    };
                    self.items().push(Item::Projection {
                        id: id.clone(),
                        source,
                        ends,
                        construction,
                        body,
                    });
                    st.ids.insert(ln.number, id.clone());
                    if point {
                        for &p in ln.points.iter().take(2) {
                            st.ids.entry(p).or_insert_with(|| id.clone());
                        }
                        continue;
                    }
                    if let Some(axis) = axis {
                        axes.push((axis, id.clone()));
                        st.axis_ids.insert(id.clone());
                    }
                    if !construction {
                        st.set_shape(&id, self.segment(pa, pb));
                    }
                    continue;
                }
            }
            // a projected line whose source is not known is drawn where the file has it
            let stand_in = drawn.remove(&ln.number);
            let as_construction = match stand_in {
                Some(_) => !bound.contains(&ln.number),
                None => ln.construction && !self.bounds_all_the_same(st, ln.number),
            };
            if ln.points.len() < 2 {
                return Err("a line without end points".into());
            }
            let (a, b) = match stand_in {
                Some(_) if !self.links.contains_key(&ln.number) => self.reach(ln),
                _ => (ln.points[0], ln.points[1]),
            };
            let (pa, pb) = (point(self, a)?, point(self, b)?);
            if a == b || !redraw::has_length(&[st.at(pa.x, pa.y), st.at(pb.x, pb.y)]) {
                self.lose(
                    "dropped",
                    &st.name,
                    format!(
                        "a line of length zero in sketch {} is not carried over",
                        st.name
                    ),
                    "sketch-entity",
                );
                continue;
            }
            let ((place_a, at_a), (place_b, at_b)) = (place(self, st, a)?, place(self, st, b)?);
            count += 1;
            let id = format!("l{count}");
            self.items().push(Item::Line {
                id: id.clone(),
                a: place_a,
                b: place_b,
                ends: [at_a, at_b],
                construction: as_construction,
            });
            if let Some(why) = stand_in {
                self.stands_in(st, "edge", &id, why);
            }
            st.ids.insert(ln.number, id.clone());
            if (a, b) != (ln.points[0], ln.points[1]) {
                st.reached.insert(id.clone());
            }
            if !as_construction {
                st.set_shape(&id, self.segment(pa, pb));
            }
            st.ids.entry(a).or_insert_with(|| format!("{id}.start"));
            st.ids.entry(b).or_insert_with(|| format!("{id}.end"));
        }

        // 2. free points that constraints or dimensions use
        // points that get their id from the circle or arc they belong to
        let centres: HashSet<u32> = all_circles
            .iter()
            .flat_map(|c| {
                std::iter::once(c.center)
                    .chain(c.ends.iter().take(if c.closed { 0 } else { 2 }).copied())
            })
            .chain(
                entities
                    .iter()
                    .filter_map(|&e| match self.free_curve(e, None) {
                        Some(Ok(FreeCurve {
                            ellipse: Some((centre, ..)),
                            ..
                        })) => Some(centre),
                        _ => None,
                    }),
            )
            .collect();
        let mut used = Vec::new();
        for &e in &constraints {
            if let Some(Body::Constraint { items, .. }) = m.get(e).map(|r| &r.body) {
                used.extend(items.iter().copied().filter(|&i| self.point(i).is_some()));
            }
        }
        // and the centres of holes
        used.extend(
            entities
                .iter()
                .copied()
                .filter(|e| self.hole_points.contains(e) && self.point(*e).is_some()),
        );
        // and a pattern's points, all of them when one is used
        for r in m.of_type(&[n::SKETCH_CIRCULAR, n::SKETCH_RECTANGULAR]) {
            let Body::SketchPattern(p) = &r.body else {
                continue;
            };
            let points = || {
                let members = p.members.iter().map(|x| x.0);
                members.filter(|&e| e != 0 && self.point(e).is_some())
            };
            if p.sketch != st.number {
                continue;
            }
            // (the centre may also be a circle)
            if p.circular && self.point(p.around).is_some() {
                used.push(p.around);
            }
            if points()
                .any(|e| used.contains(&e) && !st.ids.contains_key(&e) && !centres.contains(&e))
            {
                used.extend(points());
            }
        }
        for e in used {
            if st.ids.contains_key(&e) || centres.contains(&e) {
                continue;
            }
            let p = point(self, e)?;
            if p.reference && p.x.abs() < 1e-9 && p.y.abs() < 1e-9 && st.out.is_none() {
                st.ids.insert(e, "origin".into());
                continue;
            }
            let id = format!("q{e}");
            self.items().push(Item::Point {
                id: id.clone(),
                at: st.at(p.x, p.y),
            });
            st.ids.insert(e, id);
        }

        // 3. circles
        let mut lines = count;
        let mut count = 0;
        for c in all_circles.iter().filter(|c| c.closed) {
            let mut stand_in = None;
            if let Some(&first) = twins.get(&c.number) {
                let of_first = self.circle(first).map_or(0, |o| o.center);
                self.twin(st, "circle", c.number, first, &[c.center], &[of_first]);
                continue;
            }
            if c.reference || self.links.contains_key(&c.number) {
                let found = self
                    .stored_curve(c)
                    .ok_or_else(|| "its centre could not be read".to_string())
                    .and_then(|stored| self.source(st, c.number, &stored));
                match found {
                    Ok(at) => {
                        let centre = point(self, c.center)?;
                        let construction = !bound.contains(&c.number);
                        count += 1;
                        linked += 1;
                        let id = format!("c{count}");
                        let body = self.edge_body(c.number);
                        self.items().push(Item::ProjectedCircle {
                            id: id.clone(),
                            at: vec3(at),
                            center_at: st.at(centre.x, centre.y),
                            radius: num(c.radius * 10.0),
                            construction,
                            body,
                        });
                        st.ids.insert(c.number, id.clone());
                        st.ids
                            .entry(c.center)
                            .or_insert_with(|| format!("p{linked}"));
                        if !construction {
                            st.set_shape(
                                &id,
                                Shape::Circle([centre.x * 10.0, centre.y * 10.0], c.radius * 10.0),
                            );
                        }
                        continue;
                    }
                    Err(why) => stand_in = Some(why),
                }
            }
            let as_construction = match stand_in {
                Some(_) => !bound.contains(&c.number),
                None => c.construction && !self.bounds_all_the_same(st, c.number),
            };
            let (center, center_at) = place(self, st, c.center)?;
            count += 1;
            let id = format!("c{count}");
            self.items().push(Item::Circle {
                id: id.clone(),
                center,
                center_at,
                radius: num(c.radius * 10.0),
                construction: as_construction,
            });
            if let Some(why) = stand_in {
                self.stands_in(st, "circle", &id, why);
            }
            st.ids.insert(c.number, id.clone());
            if !as_construction {
                let centre = point(self, c.center)?;
                st.set_shape(
                    &id,
                    Shape::Circle([centre.x * 10.0, centre.y * 10.0], c.radius * 10.0),
                );
            }
            st.ids
                .entry(c.center)
                .or_insert_with(|| format!("{id}.center"));
        }

        // 4. arcs: stored counter-clockwise from the first end point to the second
        let mut count = arcs;
        for c in all_circles.iter().filter(|c| !c.closed) {
            if st.ids.contains_key(&c.number) {
                continue; // a projection, made above
            }
            if let Some(&first) = twins.get(&c.number) {
                let mine: Vec<u32> = std::iter::once(c.center)
                    .chain(c.ends.iter().take(2).copied())
                    .collect();
                let theirs: Vec<u32> = self.circle(first).map_or(Vec::new(), |o| {
                    std::iter::once(o.center)
                        .chain(o.ends.iter().take(2).copied())
                        .collect()
                });
                self.twin(st, "arc", c.number, first, &mine, &theirs);
                continue;
            }
            // a projected arc whose source is not known is drawn where the file has it
            let stand_in = drawn.remove(&c.number);
            let as_construction = match stand_in {
                Some(_) => !bound.contains(&c.number),
                None => c.construction && !self.bounds_all_the_same(st, c.number),
            };
            let read = match c.ends {
                [a, b, ..] if *a != 0 && *b != 0 && a != b => self
                    .point(*a)
                    .zip(self.point(*b))
                    .zip(self.point(c.center))
                    .map(|((pa, pb), pc)| (*a, *b, pa, pb, pc)),
                _ => None,
            };
            let radius = c.radius;
            let on = |p: Point, pc: Point| {
                (hypot(p.x - pc.x, p.y - pc.y) - radius).abs() <= 1e-6 * radius.max(1.0)
            };
            let Some((a, b, pa, pb, pc)) = read.filter(|&(_, _, pa, pb, pc)| {
                radius > 1e-9 && on(pa, pc) && on(pb, pc) && hypot(pa.x - pb.x, pa.y - pb.y) > 1e-9
            }) else {
                self.lose(
                    "dropped",
                    &st.name,
                    format!(
                        "an arc in sketch {} has no readable end points and is not carried over",
                        st.name
                    ),
                    "sketch-entity",
                );
                continue;
            };
            let (center, center_at) = place(self, st, c.center)?;
            let ((start, start_at), (end, end_at)) = (place(self, st, a)?, place(self, st, b)?);
            count += 1;
            let id = format!("a{count}");
            self.items().push(Item::Arc {
                id: id.clone(),
                center,
                start,
                end,
                center_at,
                start_at,
                end_at,
                clockwise: turned,
                construction: as_construction,
            });
            if let Some(why) = stand_in {
                self.stands_in(st, "arc", &id, why);
            }
            st.ids.insert(c.number, id.clone());
            if !as_construction {
                let from = (pa.y - pc.y).atan2(pa.x - pc.x);
                let mut to = (pb.y - pc.y).atan2(pb.x - pc.x);
                if to <= from {
                    to += 2.0 * std::f64::consts::PI;
                }
                st.set_shape(
                    &id,
                    Shape::Arc([pc.x * 10.0, pc.y * 10.0], radius * 10.0, from, to),
                );
            }
            st.ids
                .entry(c.center)
                .or_insert_with(|| format!("{id}.center"));
            st.ids.entry(a).or_insert_with(|| format!("{id}.start"));
            st.ids.entry(b).or_insert_with(|| format!("{id}.end"));
        }

        // 4b. ellipses and splines: exactly the stored curve, or a loss
        let (mut ellipses, mut splines) = (0, 0);
        for &e in &entities {
            let free = match self.free_curve(e, st.frame) {
                None => continue,
                Some(Ok(free)) => free,
                Some(Err(why)) => {
                    self.lose(
                        "dropped",
                        &st.name,
                        why.replace("{}", &st.name),
                        "sketch-entity",
                    );
                    continue;
                }
            };
            // one projected from the model is drawn where the file has it
            let construction = if free.projected {
                !self.profile_curves.contains(&e)
            } else {
                free.construction && !self.bounds_all_the_same(st, e)
            };
            let id = match free.ellipse {
                Some((centre, at, major, minor)) => {
                    ellipses += 1;
                    let id = format!("e{ellipses}");
                    self.items().push(Item::Ellipse {
                        id: id.clone(),
                        center_at: st.at(at[0], at[1]),
                        major_at: st.at(major[0], major[1]),
                        minor_radius: num(minor * 10.0),
                        construction,
                    });
                    st.ids
                        .entry(centre)
                        .or_insert_with(|| format!("p{}", linked + 1));
                    linked += 2;
                    id
                }
                None => {
                    splines += 1;
                    let id = format!("s{splines}");
                    // a control point where a point of the curve lies is that point
                    let size = free
                        .curve
                        .points
                        .iter()
                        .flatten()
                        .fold(1e-3f64, |s, v| s.max(v.abs()));
                    let mut taken: Vec<u32> = Vec::new();
                    let mut points = Vec::new();
                    for c in &free.curve.points {
                        let at = st.at(c[0], c[1]);
                        let node = free.points.iter().copied().find(|&p| {
                            p != 0
                                && !taken.contains(&p)
                                && self
                                    .point(p)
                                    .is_some_and(|q| hypot(q.x - c[0], q.y - c[1]) <= 1e-8 * size)
                        });
                        let known = node.and_then(|p| st.ids.get(&p).cloned());
                        taken.extend(node);
                        points.push(match known {
                            Some(known) => (Place::Id(known), at),
                            None => {
                                linked += 1;
                                if let Some(p) = node {
                                    st.ids.insert(p, format!("p{linked}"));
                                }
                                (Place::At(at), at)
                            }
                        });
                    }
                    self.items().push(Item::Spline {
                        id: id.clone(),
                        degree: free.curve.degree,
                        knots: free.curve.knots.clone(),
                        weights: free.curve.weights.clone(),
                        points,
                        construction,
                    });
                    id
                }
            };
            if free.projected {
                let what = free.what.split_once(' ').map_or(free.what, |w| w.1);
                self.stands_in(
                    st,
                    what,
                    &id,
                    match free.near > 0.0 {
                        true => format!(
                            "the file keeps only a spline near the true curve, within {} mm, and \
                             SolidCraft is not asked to project an edge that gives a spline",
                            num(free.near)
                        ),
                        false => "SolidCraft is not asked to project an edge that gives an ellipse \
                                  or a spline"
                            .into(),
                    },
                );
            } else if let Some(note) = free.note {
                self.lose(
                    "degraded",
                    &st.name,
                    format!(
                        "{} in sketch {} is kept, but not as it was drawn: {note}",
                        free.what, st.name
                    ),
                    "sketch-entity",
                );
            }
            st.ids.insert(e, id.clone());
            let flat = Rc::new(Flat::new(free.curve.moved(|p| [p[0] * 10.0, p[1] * 10.0])));
            st.free.insert(e, flat.clone());
            if !construction {
                st.set_shape(&id, Shape::Free(flat));
            }
        }

        // the outlines of texts that a profile names (MAPPING.md "Texts in sketches")
        for outline in self.outlines.get(&st.number).cloned().unwrap_or_default() {
            let counters = [&mut lines, &mut splines, &mut linked];
            if let Err(why) = self.text_outline(st, outline, counters) {
                self.lose(
                    "dropped",
                    &st.name,
                    format!(
                        "an outline of a text in sketch {} is not carried over: {why}",
                        st.name
                    ),
                    "sketch-text",
                );
            }
        }

        // 5. anything else that is geometry
        for e in others {
            let t = m.type_of(e).unwrap_or("?");
            if let Some(curves) = m.block_curves(e) {
                for id in curves.iter().filter_map(|c| st.ids.get(c)) {
                    let curve = id.clone();
                    self.items().push(Item::Fix { curve });
                }
                let block = self.labels.get(&e).cloned().unwrap_or_default();
                self.lose(
                    "degraded",
                    &st.name,
                    format!(
                        "the sketch block {block} in sketch {} is drawn as single curves, held \
                         where the file places them: they do not follow the block",
                        st.name
                    ),
                    "sketch-block",
                );
                continue;
            }
            self.lose(
                "dropped",
                &st.name,
                format!(
                    "a sketch entity of type {t} in sketch {} is not carried over",
                    st.name
                ),
                "sketch-entity",
            );
        }

        // 6. constraints and dimensions
        let mut offsets = Vec::new();
        let mut distances: HashMap<(u32, u32), (String, f64)> = HashMap::new();
        let blocks_drawn = entities
            .iter()
            .all(|&e| m.type_of(e) != Some(n::PLACED_BLOCK) || m.block_curves(e).is_some());
        let texts = constraints.iter().any(|&e| m.type_of(e) == Some(n::TEXT));
        let patterns = self.sketch_patterns(st);
        for e in constraints {
            let t = m.type_of(e).unwrap_or("?");
            if let Some(Body::Text { words }) = m.get(e).map(|r| &r.body) {
                self.text_said(st, e, words);
                continue;
            }
            // a block that is drawn is held where it is
            if [n::BLOCK_ENTITY, n::BLOCK_HOLD].contains(&t) && blocks_drawn {
                continue;
            }
            // what places a text goes with its words, which are named above
            if texts && [n::TEXT_POINT, n::TEXT_FRAME].contains(&t) {
                continue;
            }
            // the note of the spline says already that its fit points and handles are not kept
            if matches!(m.get(e).map(|r| &r.body), Some(Body::SplinePart { spline }) if m.type_of(*spline) == Some(n::FIT_SPLINE))
            {
                continue;
            }
            if matches!(m.get(e).map(|r| &r.body), Some(Body::SketchPatternPart { of }) if patterns.said.contains(of))
                || patterns.said.contains(&e)
            {
                continue;
            }
            if n::constraint_arity(t).is_none() && !n::is_dimension(t) {
                self.lose(
                    "dropped",
                    &st.name,
                    format!(
                        "a constraint of type {t} in sketch {} is not carried over",
                        st.name
                    ),
                    "constraint-kind",
                );
                continue;
            }
            let Some(Body::Constraint {
                parameter,
                parameter_is_ref,
                items,
            }) = m.get(e).map(|r| &r.body)
            else {
                self.lose(
                    "dropped",
                    &st.name,
                    format!(
                        "a constraint of type {t} in sketch {} could not be read",
                        st.name
                    ),
                    "constraint-kind",
                );
                continue;
            };
            if t == n::OFFSET {
                offsets.push(items);
                continue;
            }
            // the field names a parameter only when its top bit is set
            let parameter = if *parameter_is_ref { *parameter } else { 0 };
            self.constraint(st, t, parameter, items, &mut distances);
        }
        for items in offsets {
            self.offset(st, items, &distances);
        }
        for p in patterns.patterns {
            self.items().push(Item::Pattern(p));
        }
        Ok(())
    }

    /// The patterns drawn in the sketch (MAPPING.md "Patterns in a sketch").
    fn sketch_patterns(&self, st: &SketchState) -> crate::sketch_pattern::Found {
        let m = self.m;
        let parameter =
            |r: u32| (self.parameter(r).map(String::from), self.parameter_value(r));
        let count = |r: u32| match m.get_as(r, n::INT_PARAMETER).map(|x| &x.body) {
            Some(Body::IntParameter { value }) => {
                let linked = m.of_type(&[n::INT_LINK]).find_map(|l| match l.body {
                    Body::IntLink { parameter, int } if int == r => Some(parameter),
                    _ => None,
                });
                let whole = is_the_count(linked.and_then(|p| self.parameter_value(p)), *value);
                let name = linked.and_then(|p| self.parameter(p)).filter(|name| {
                    whole
                        && self
                            .out
                            .parameters
                            .iter()
                            .any(|p| p.name == *name && p.plain())
                });
                (name.map(String::from), Some(*value))
            }
            _ => (None, None),
        };
        let said = crate::sketch_pattern::Said {
            parameter: &parameter,
            count: &count,
        };
        crate::sketch_pattern::read(m, st.number, &st.ids, &said)
    }

    /// The drawn arc of another sketch that lies exactly where this projected arc does:
    /// (sketch node, arc node). `None` unless there is exactly one.
    fn arc_source(&mut self, st: &SketchState, c: &Circle) -> Option<(u32, u32)> {
        let m = self.m;
        let world = |frame: &Frame, p: Point| frame.world(p.x * 10.0, p.y * 10.0, 0.0);
        let key = |s: &Self, frame: &Frame, c: &Circle| match c.ends {
            [a, b, ..] => Some((
                world(frame, s.point(c.center)?),
                world(frame, s.point(*a)?),
                world(frame, s.point(*b)?),
            )),
            _ => None,
        };
        let frame = st.frame();
        let (centre, a, b) = key(self, &frame, c)?;
        let tol = 1e-6 * (c.radius * 10.0).max(1.0);
        let mut found = Vec::new();
        let sketches: Vec<(u32, &'a [u32])> = m
            .of_type(&[n::SKETCH])
            .filter_map(|r| match &r.body {
                Body::Sketch { entities, .. } if r.number != st.number => {
                    Some((r.number, entities.as_slice()))
                }
                _ => None,
            })
            .collect();
        for (number, entities) in sketches {
            if self.emitting.contains(&number) {
                continue;
            }
            let Ok(slot) = self.sketch_slot(number) else {
                continue;
            };
            let Some(other) = self.sketches[slot].frame else {
                continue;
            };
            if dot(other.normal, frame.normal).abs() < 1.0 - 1e-9 {
                continue;
            }
            for &e in entities {
                let Some(o) = self.circle(e).filter(|o| {
                    !o.closed && !o.reference && (o.radius - c.radius).abs() * 10.0 <= tol
                }) else {
                    continue;
                };
                let Some((oc, oa, ob)) = key(self, &other, &o) else {
                    continue;
                };
                // both run counter-clockwise in their own sketch: seen from behind, the same arc
                // has its ends the other way round, and the same order is the rest of the circle
                let same_side = dot(other.normal, frame.normal) > 0.0;
                let ends = if same_side { (oa, ob) } else { (ob, oa) };
                if near(oc, centre, tol)
                    && near(ends.0, a, tol)
                    && near(ends.1, b, tol)
                    && !found.contains(&(number, e))
                {
                    found.push((number, e));
                }
            }
        }
        match found[..] {
            [one] => Some(one),
            _ => None,
        }
    }

    /// A projected curve that is drawn instead: it is fixed where the file has it, and reported.
    fn stands_in(&mut self, st: &SketchState, what: &str, id: &str, why: String) {
        self.items().push(Item::Fix {
            curve: id.to_string(),
        });
        self.lose(
            "degraded",
            &st.name,
            format!(
                "a projected {what} in sketch {} is drawn where the file has it and no longer follows the model ({why})",
                st.name
            ),
            "projection",
        );
    }

    /// Whether a profile runs along the construction curve `number`. In the file it bounds the
    /// profile, in SolidCraft a construction curve never does: it is written as an ordinary one.
    fn bounds_all_the_same(&mut self, st: &SketchState, number: u32) -> bool {
        let bounds = self.profile_curves.contains(&number);
        if bounds {
            self.lose(
                "degraded",
                &st.name,
                format!(
                    "a construction curve in sketch {} is an ordinary curve here, since a profile runs along it",
                    st.name
                ),
                "construction",
            );
        }
        bounds
    }

    fn stored_line(&self, ln: &Line) -> Option<Stored> {
        let (a, b) = self.ends_of(ln)?;
        Some(Stored::Line(
            [a.x * 10.0, a.y * 10.0],
            [b.x * 10.0, b.y * 10.0],
        ))
    }

    fn stored_curve(&self, c: &Circle) -> Option<Stored> {
        let pc = self.point(c.center)?;
        let (centre, radius) = ([pc.x * 10.0, pc.y * 10.0], c.radius * 10.0);
        if c.closed {
            return Some(Stored::Circle(centre, radius));
        }
        let (pa, pb) = match c.ends {
            [a, b, ..] => (self.point(*a)?, self.point(*b)?),
            _ => return None,
        };
        // counter-clockwise from the first end to the second
        let from = (pa.y - pc.y).atan2(pa.x - pc.x);
        let mut to = (pb.y - pc.y).atan2(pb.x - pc.x);
        if to <= from {
            to += 2.0 * std::f64::consts::PI;
        }
        let half = (from + to) / 2.0;
        Some(Stored::Arc(
            centre,
            radius,
            [pa.x * 10.0, pa.y * 10.0],
            [pb.x * 10.0, pb.y * 10.0],
            [
                centre[0] + radius * half.cos(),
                centre[1] + radius * half.sin(),
            ],
        ))
    }

    /// A projected curve in the place of an earlier one of its sketch (node `first`) is that
    /// curve; its points are the earlier one's points in the same places.
    fn twin(
        &mut self,
        st: &mut SketchState,
        what: &str,
        number: u32,
        first: u32,
        points: &[u32],
        first_points: &[u32],
    ) {
        let Some(id) = st.ids.get(&first).cloned() else {
            self.lose(
                "dropped",
                &st.name,
                format!(
                    "a projected {what} in sketch {} is not carried over (the curve in the same place was not carried over)",
                    st.name
                ),
                "projection",
            );
            return;
        };
        st.ids.insert(number, id);
        for &p in points {
            let Some(at) = self.point(p) else { continue };
            let same = first_points.iter().find(|&&q| {
                self.point(q)
                    .is_some_and(|o| hypot(o.x - at.x, o.y - at.y) < 1e-7)
            });
            if let Some(id) = same.and_then(|q| st.ids.get(q)).cloned() {
                st.ids.entry(p).or_insert(id);
            }
        }
        self.lose(
            "degraded",
            &st.name,
            format!(
                "a projected {what} in sketch {} lies where another projected curve of the sketch is; that one stands for both",
                st.name
            ),
            "projection",
        );
    }

    /// A point on the body edge a projected curve (node `number`) comes from, or why it is
    /// not known: the edge its link names, when that edge projects onto the curve as the
    /// sketch stores it, else an edge of the stored solid that does (MAPPING.md "Projected
    /// curves").
    fn source(&self, st: &SketchState, number: u32, stored: &Stored) -> Result<V3, String> {
        let at = self.source_in_file(st, number, stored)?;
        let on = |[a, b]: &[V3; 2]| {
            let (all, v) = (sub(*b, *a), sub(at, *a));
            let t = dot(v, all) / dot(all, all).max(f64::MIN_POSITIVE);
            (-1e-6..=1.0 + 1e-6).contains(&t) && long(sub(v, mul(all, t))) < 1e-4
        };
        if self.seams.iter().any(on) {
            return Err("its edge parts two faces of the file's sheet that SolidCraft makes one".into());
        }
        Ok(at)
    }

    /// [`Self::source`], for the body as the file has it.
    fn source_in_file(
        &self,
        st: &SketchState,
        number: u32,
        stored: &Stored,
    ) -> Result<V3, String> {
        let Some(item) = self.links.get(&number).copied().filter(|&i| i != 0) else {
            return Err("it has no link to an edge of the model".into());
        };
        if self.unfaithful {
            // SolidCraft takes the nearest edge, whatever it is: without the body the file
            // had, a point says nothing
            return Err(
                "an earlier feature was lost, so the body is not the one the file had".into(),
            );
        }
        let name = match self.edge_named(item) {
            Ok(named) if !self.agrees(st, stored, &named) => {
                Err("its source edge was not found where the sketch has it".to_string())
            }
            Ok(named) if self.avoided(st, named.at) => {
                Err("SolidCraft does not find the edge its name gives".to_string())
            }
            Ok(named) => Ok(named.at),
            Err((_, why)) => Err(why),
        };
        // the edge the file's body had there says more than the name: the name gives the
        // edge as its feature made it
        let then = match self.edge_then(st, item, stored, name.as_ref().ok().copied()) {
            // SolidCraft divides a round edge where its own faces have their seams, the file
            // where its faces have theirs: the edge SolidCraft has there can be shorter or
            // longer. A round edge is taken only where the name gives a point for the curve
            // or the final body has an edge for it, and then at that point: what SolidCraft
            // makes of it there is known from the parts that were measured with it.
            Then::At(_, false) => match (&name, self.source_edge(st, stored)) {
                (Ok(named), _) => return Ok(*named),
                (Err(_), Ok(last)) => return Ok(last),
                (Err(_), Err(_)) => Then::Differs(
                    "the edge its id stands on is a round one that neither its name nor the \
                     final body confirms, and SolidCraft can divide a round edge at another \
                     place than the file"
                        .into(),
                ),
            },
            Then::At(at, _) => return Ok(at),
            then => then,
        };
        let name = match name {
            Ok(at) if self.edge_changed(st, stored, at) => {
                "the edge its name gives is cut or gone in the file's body at the sketch's place"
                    .to_string()
            }
            Ok(at) => return Ok(at),
            Err(why) => why,
        };
        match then {
            Then::At(at, _) => Ok(at),
            Then::Differs(then) => Err(format!("{name}; {then}")),
            // the last look, at the final body, is a guess: not after a loss
            Then::Unknown(then) if self.on_proof => {
                Err(format!("{name}; {then}; and an earlier feature was lost"))
            }
            Then::Unknown(then) => self
                .source_edge(st, stored)
                .map_err(|shape| format!("{name}; {then}; {shape}")),
        }
    }

    /// Whether the straight edge that a name gives at `at` is no longer what the sketch
    /// stores as `stored`: the file's body at the sketch's place is known, and of its edges
    /// through `at` none is round and none projects onto the line with its two ends. SolidCraft
    /// would draw what is left of the edge, or the edge next to it.
    fn edge_changed(&self, st: &SketchState, stored: &Stored, at: V3) -> bool {
        let index = self.current.and_then(|c| self.m.get(c)?.index);
        let (Stored::Line(..), Some(index)) = (stored, index) else {
            return false;
        };
        let around = self.around_of(index);
        let Ok(around) = &*around else { return false };
        if !around.left_out.is_empty() || around.before.is_empty() {
            return false;
        }
        let f = st.frame();
        let tol = 1e-5 * Self::size_of(stored).max(1.0);
        !around.before.iter().any(|solid| {
            solid.edges.iter().any(|e| {
                let (Some(&s), Some(&t), Some(curve)) = (
                    solid.points.get(e.start),
                    solid.points.get(e.end),
                    solid.curves.get(e.curve),
                ) else {
                    return true;
                };
                crate::brep::distance_from_curve(curve, at) <= tol
                    && (!matches!(curve, Curve::Line { .. })
                        || Self::projects(&f, stored, s, t, curve, true, tol).is_some())
            })
        })
    }

    /// The name of the body whose edge the projected curve (node `number`) comes from, in a
    /// part whose features name several bodies: the features that made the edge or the two
    /// faces it is named after (FORMAT.md "Edges that a sketch projects") must all name one
    /// and the same body, and that body must have a name here (MAPPING.md "Projected
    /// curves", the body of the edge). `None` when it is not known.
    fn edge_body(&self, number: u32) -> Option<String> {
        if !self.several_bodies {
            return None;
        }
        let item = self.links.get(&number).copied().filter(|&i| i != 0)?;
        let makers = self.edge_makers(item)?;
        let mut found: Option<String> = None;
        for maker in makers {
            let feature = *self.by_index.get(&(false, maker))?;
            let Some(Body::Feature { properties }) = self.m.get(feature).map(|r| &r.body) else {
                return None;
            };
            let bodies = self.bodies_named(properties)?;
            let [body] = bodies[..] else { return None };
            let name = self.body_names.get(&body)?;
            match &found {
                Some(other) if other != name => return None,
                _ => found = Some(name.clone()),
            }
        }
        found
    }

    /// The features that made the edge `item` names, or the two faces it is named after
    /// (their numbers among the features).
    fn edge_makers(&self, item: u32) -> Option<Vec<u32>> {
        let mut makers: Vec<u32> = Vec::new();
        let makers_of = |entry: u32| match self.m.get(entry).map(|r| &r.body) {
            Some(Body::NameEntry { makers, .. })
            | Some(Body::NameFace { makers, .. })
            | Some(Body::NameBlendFace { makers, .. })
                if !makers.is_empty() =>
            {
                Some(makers.iter().map(|m| m.0).collect::<Vec<_>>())
            }
            _ => None,
        };
        let keys = self.edge_keys(item);
        if keys.is_empty() {
            return None;
        }
        for key in keys {
            let entry = *self.names.get(&key)?;
            match self.m.get(entry).map(|r| &r.body) {
                Some(Body::NameEdgeBetween { faces }) if !faces.is_empty() => {
                    for face in faces {
                        makers.extend(makers_of(*self.table_names.get(face)?)?);
                    }
                }
                _ => makers.extend(makers_of(entry)?),
            }
        }
        Some(makers)
    }

    /// The bodies just before and just after the step of the feature with this `index`.
    fn around_of(&self, index: u32) -> Rc<Result<Around, String>> {
        let mut last = self.around_last.borrow_mut();
        match &*last {
            Some((of, around)) if *of == index => around.clone(),
            _ => {
                let around = Rc::new((self.around)(index));
                *last = Some((index, around.clone()));
                around
            }
        }
    }

    /// The bodies the file had just before the hole being converted, when its history
    /// tells them all: an edge of the final body that none of them has is one the hole or
    /// a later feature makes (a hole's faces carry no name that would say so).
    fn before_hole(&self) -> Option<Rc<Result<Around, String>>> {
        if !self.drilling {
            return None;
        }
        let index = self.m.get(self.current?).and_then(|r| r.index)?;
        let around = self.around_of(index);
        match &*around {
            Ok(a) if a.left_out.is_empty() && !a.before.is_empty() => Some(around),
            _ => None,
        }
    }

    /// Whether the feature being converted made the round wall of `radius` about the axis
    /// through `at` along the unit vector `dir`, for a feature that has no step in the history
    /// kept with the stored solid: the final body has the wall, and the bodies after the last
    /// feature before it that has a step do not. A body that could not be read there does not
    /// matter: the wall is one of the final body in any case.
    fn made_wall(&self, at: V3, dir: V3, radius: f64) -> bool {
        let wall = |solid: &Solid| {
            solid
                .faces
                .iter()
                .any(|f| match solid.surfaces.get(f.surface) {
                    Some(Surface::Cone {
                        centre,
                        axis,
                        radius: r,
                        ratio,
                        sine,
                        ..
                    }) => {
                        let off = cross(sub(*centre, at), dir);
                        *sine == 0.0
                            && (ratio - 1.0).abs() < 1e-9
                            && (r - radius).abs() < 1e-3
                            && dot(off, off).sqrt() < 1e-3
                            && unit(*axis).is_ok_and(|a| dot(a, dir).abs() > 1.0 - 1e-9)
                    }
                    _ => false,
                })
        };
        if !self.solid.is_some_and(wall) {
            return false;
        }
        let before = self.built.iter().rev().find_map(|(number, _)| {
            let around = self.around_of(self.m.get(*number)?.index?);
            around.is_ok().then_some(around)
        });
        before.is_some_and(|around| match &*around {
            Ok(a) => !a.after.is_empty() && !a.after.iter().any(wall),
            Err(_) => false,
        })
    }

    /// Whether one of `solids` has an edge through `p`: on its curve, and no farther from
    /// its middle than its ends are unless it is closed.
    fn has_edge_at(solids: &[Solid], p: V3, tol: f64) -> bool {
        solids.iter().any(|solid| {
            solid.edges.iter().zip(&solid.inner).any(|(e, inner)| {
                let (Some(&s), Some(&t), Some(curve)) = (
                    solid.points.get(e.start),
                    solid.points.get(e.end),
                    solid.curves.get(e.curve),
                ) else {
                    return false;
                };
                if crate::brep::distance_from_curve(curve, p) > tol {
                    return false;
                }
                let far = |q: V3| dot(sub(q, inner[1]), sub(q, inner[1])).sqrt();
                near(s, t, tol) || far(p) <= far(s).max(far(t)) + tol
            })
        })
    }

    /// The edges that carried an edge id in the file's body at the place of the sketches
    /// being written: just before the feature being converted, or at the end.
    fn edges_now(&self) -> Rc<Result<Vec<IdEdge>, String>> {
        let index = match self.current {
            Some(feature) => match self.m.get(feature).and_then(|r| r.index) {
                Some(index) => Some(index),
                None => return Rc::new(Err("the feature could not be read".into())),
            },
            None => None,
        };
        self.then
            .borrow_mut()
            .entry(index)
            .or_insert_with(|| Rc::new((self.edges_then)(index)))
            .clone()
    }

    /// A point on the edge that the edge item of a projected curve stood for when the sketch
    /// was made, read from the history kept with the stored solid (MAPPING.md "Projected
    /// curves", by the edge itself). `named` is the point the name of the edge gives: it is
    /// kept when it lies on the same edge.
    fn edge_then(&self, st: &SketchState, item: u32, stored: &Stored, named: Option<V3>) -> Then {
        let Some(Body::EdgeItem { ids }) = self.m.get_as(item, n::EDGE_ITEM).map(|r| &r.body)
        else {
            return Then::Unknown("the edge its link names could not be read".into());
        };
        if ids.is_empty() {
            return Then::Unknown("its link names no edge id".into());
        }
        let edges = self.edges_now();
        let edges = match &*edges {
            Ok(edges) => edges,
            Err(why) => {
                return Then::Unknown(format!(
                    "the body at the sketch's place cannot be read back from the file ({why})"
                ))
            }
        };
        let f = st.frame();
        let tol = 1e-5 * Self::size_of(stored).max(1.0);
        let mut there = false;
        for &id in ids {
            let key = self
                .by_index
                .get(&(true, id))
                .and_then(|&e| match self.m.get(e)?.body {
                    Body::EdgeId { key } => Some(key),
                    _ => None,
                });
            for edge in edges.iter().filter(|e| e.id == id && Some(e.key) == key) {
                there = true;
                let at = Self::projects(
                    &f,
                    stored,
                    edge.start,
                    edge.end,
                    &edge.curve,
                    edge.forward,
                    tol,
                );
                if let Some(at) = at {
                    let whole = near(edge.start, edge.end, tol);
                    let at = match named {
                        Some(p)
                            if near(p, at, 1e-6)
                                || (whole
                                    && crate::brep::distance_from_curve(&edge.curve, p)
                                        <= 1e-6) =>
                        {
                            p
                        }
                        _ => at,
                    };
                    return if self.avoided(st, at) {
                        Then::Differs("SolidCraft does not find the edge its id stands on".into())
                    } else {
                        Then::At(at, matches!(edge.curve, Curve::Line { .. }))
                    };
                }
            }
        }
        if there {
            Then::Differs(
                "the edge its id stands on in the file's body at the sketch's place does not \
                 project onto it"
                    .into(),
            )
        } else {
            Then::Unknown(
                "no edge of the file's body at the sketch's place stands for its edge id".into(),
            )
        }
    }

    /// A point on the edge from `s` to `t` along `curve` when the edge projects along the
    /// normal of the sketch frame `f` onto a curve exactly as the sketch stores it: the
    /// middle of a straight edge or an arc, the pick point of a whole circle.
    fn projects(
        f: &Frame,
        stored: &Stored,
        s: V3,
        t: V3,
        curve: &Curve,
        forward: bool,
        tol: f64,
    ) -> Option<V3> {
        let flat = |p: V3| {
            let l = f.local(p);
            [l[0], l[1]]
        };
        let same = |p: V2, q: V2| hypot(p[0] - q[0], p[1] - q[1]) <= tol;
        let whole = near(s, t, tol);
        match (stored, curve) {
            (Stored::Line(a, b), Curve::Line { .. }) => {
                let (p, q) = (flat(s), flat(t));
                ((same(p, *a) && same(q, *b)) || (same(p, *b) && same(q, *a)))
                    .then(|| mul(add(s, t), 0.5))
            }
            (
                stored,
                Curve::Ellipse {
                    centre,
                    normal,
                    major,
                    radius,
                    ratio,
                },
            ) if (ratio - 1.0).abs() < 1e-9 => {
                let along = dot(*normal, f.normal);
                let facing = (along.abs() - 1.0).abs() < 1e-9;
                match stored {
                    // a whole circle seen from its side is a line across it
                    Stored::Line(a, b) if whole && along.abs() < 1e-9 => {
                        let d = mul(cross(f.normal, *normal), *radius);
                        let (p, q) = (flat(add(*centre, d)), flat(sub(*centre, d)));
                        ((same(p, *a) && same(q, *b)) || (same(p, *b) && same(q, *a)))
                            .then(|| on_circle(*centre, *normal, *major, *radius))
                    }
                    Stored::Circle(c, r) if whole && facing => ((radius - r).abs() <= tol
                        && same(flat(*centre), *c))
                    .then(|| on_circle(*centre, *normal, *major, *radius)),
                    Stored::Arc(c, r, a, b, half) if !whole && facing => {
                        let (u, v) = (*major, cross(*normal, *major));
                        let angle = |p: V3| dot(sub(p, *centre), v).atan2(dot(sub(p, *centre), u));
                        let (from, mut to) = if forward {
                            (angle(s), angle(t))
                        } else {
                            (angle(t), angle(s))
                        };
                        if to <= from {
                            to += 2.0 * std::f64::consts::PI;
                        }
                        let m = (from + to) / 2.0;
                        let middle = add(
                            *centre,
                            add(mul(u, radius * m.cos()), mul(v, radius * m.sin())),
                        );
                        let (p, q) = (flat(s), flat(t));
                        ((radius - r).abs() <= tol
                            && same(flat(*centre), *c)
                            && ((same(p, *a) && same(q, *b)) || (same(p, *b) && same(q, *a)))
                            && same(flat(middle), *half))
                        .then_some(middle)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Did SolidCraft refuse to project the edge at this point into the sketch at an earlier try?
    fn avoided(&self, st: &SketchState, at: V3) -> bool {
        self.avoid
            .iter()
            .any(|(sketch, p)| *sketch == st.name && near(*p, at, 1e-6))
    }

    /// The size of a projected curve, for tolerances.
    fn size_of(stored: &Stored) -> f64 {
        match stored {
            Stored::Line(a, b) => hypot(b[0] - a[0], b[1] - a[1]),
            Stored::Circle(_, r) | Stored::Arc(_, r, ..) => *r,
        }
    }

    /// Do two projected curves lie in the same place of their sketch?
    fn same_place(a: &Stored, b: &Stored) -> bool {
        let tol = 1e-6 * Self::size_of(a).max(1.0);
        let same = |p: &V2, q: &V2| hypot(p[0] - q[0], p[1] - q[1]) <= tol;
        match (a, b) {
            (Stored::Line(a1, b1), Stored::Line(a2, b2)) => {
                (same(a1, a2) && same(b1, b2)) || (same(a1, b2) && same(b1, a2))
            }
            (Stored::Circle(c1, r1), Stored::Circle(c2, r2)) => {
                same(c1, c2) && (r1 - r2).abs() <= tol
            }
            (Stored::Arc(c1, r1, a1, b1, h1), Stored::Arc(c2, r2, a2, b2, h2)) => {
                same(c1, c2)
                    && (r1 - r2).abs() <= tol
                    && same(h1, h2)
                    && ((same(a1, a2) && same(b1, b2)) || (same(a1, b2) && same(b1, a2)))
            }
            _ => false,
        }
    }

    /// Does the edge found by a name project onto the curve as the sketch stores it?
    fn agrees(&self, st: &SketchState, stored: &Stored, named: &Named) -> bool {
        let f = st.frame();
        let flat = |p: V3| {
            let l = f.local(p);
            [l[0], l[1]]
        };
        let tol = 1e-4 * Self::size_of(stored).max(1.0);
        let same = |p: V2, q: V2| hypot(p[0] - q[0], p[1] - q[1]) <= tol;
        match (stored, &named.round) {
            // The edge as the feature made it projects onto the line. The edge may be shorter
            // by now, as the stored line then is: a point of it on the line will do, if it
            // runs along the line.
            (Stored::Line(a, b), None) => named.line.is_some_and(|(p, q)| {
                let (p, q) = (flat(p), flat(q));
                let whole = (same(p, *a) && same(q, *b)) || (same(p, *b) && same(q, *a));
                let d = [b[0] - a[0], b[1] - a[1]];
                let v = [q[0] - p[0], q[1] - p[1]];
                let (lv, ld) = (hypot(v[0], v[1]), hypot(d[0], d[1]));
                whole
                    || (geom::edge_distance(&[*a, *b], flat(named.at)) <= tol
                        && lv > 1e-6
                        && (v[0] * d[1] - v[1] * d[0]).abs() <= 1e-6 * lv * ld)
            }),
            // a whole circle seen from its side is a line across it
            (Stored::Line(a, b), Some(r)) => {
                r.ends.is_none()
                    && dot(r.normal, f.normal).abs() < 1e-9
                    && (hypot(b[0] - a[0], b[1] - a[1]) - 2.0 * r.radius).abs() <= tol
                    && same(flat(r.centre), [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
            }
            (Stored::Circle(c, radius), Some(r)) => {
                r.ends.is_none()
                    && (dot(r.normal, f.normal).abs() - 1.0).abs() < 1e-9
                    && (r.radius - radius).abs() <= tol
                    && same(flat(r.centre), *c)
            }
            (Stored::Arc(c, radius, a, b, half), Some(r)) => r.ends.is_some_and(|(p, q, m)| {
                (dot(r.normal, f.normal).abs() - 1.0).abs() < 1e-9
                    && (r.radius - radius).abs() <= tol
                    && same(flat(r.centre), *c)
                    && ((same(flat(p), *a) && same(flat(q), *b))
                        || (same(flat(p), *b) && same(flat(q), *a)))
                    && same(flat(m), *half)
            }),
            _ => false,
        }
    }

    /// A point on the edge of the body that projects onto a curve of the sketch exactly as
    /// the sketch stores it (MAPPING.md "Projected curves", by shape), or why there is none.
    fn source_edge(&self, st: &SketchState, stored: &Stored) -> Result<V3, String> {
        let Some(solid) = self.solid else {
            return Err("the solid stored in the file cannot be read".into());
        };
        let Some([lo, hi]) = self.body else {
            return Err("there is no body yet".into());
        };
        let f = st.frame();
        let flat = |p: V3| {
            let l = f.local(p);
            ([l[0], l[1]], l[2])
        };
        let tol = 1e-5 * Self::size_of(stored).max(1.0);
        let mut best: Option<(f64, V3)> = None;
        // the faces beside every edge
        let mut beside: Vec<Vec<usize>> = vec![Vec::new(); solid.edges.len()];
        for (k, face) in solid.faces.iter().enumerate() {
            for l in &face.loops {
                if let crate::brep::Loop::Edges(edges) = l {
                    for &(e, _) in edges {
                        if let Some(list) = beside.get_mut(e) {
                            list.push(k);
                        }
                    }
                }
            }
        }
        let mut later = false;
        let before = self.before_hole();
        for (i, e) in solid.edges.iter().enumerate() {
            let (Some(&s), Some(&t)) = (solid.points.get(e.start), solid.points.get(e.end)) else {
                continue;
            };
            let at = solid
                .curves
                .get(e.curve)
                .and_then(|curve| Self::projects(&f, stored, s, t, curve, e.forward, tol));
            let Some(at) = at.filter(|&at| !self.avoided(st, at)) else {
                continue;
            };
            // an edge beside a face that a feature not built yet makes is not there yet:
            // SolidCraft would take whatever edge is nearest to the point
            if beside.get(i).is_some_and(|faces| {
                faces
                    .iter()
                    .filter_map(|&k| solid.faces.get(k))
                    .any(|face| self.not_made_yet(face))
            }) {
                later = true;
                continue;
            }
            // a hole's faces have no such name: the body just before the hole says it
            if let Some(Ok(around)) = before.as_deref() {
                if !Self::has_edge_at(&around.before, at, tol) {
                    later = true;
                    continue;
                }
            }
            // the body so far must reach there
            let reach = 1e-3 + 1e-6 * dot(sub(hi, lo), sub(hi, lo)).sqrt();
            if (0..3).any(|k| at[k] < lo[k] - reach || at[k] > hi[k] + reach) {
                continue;
            }
            let height = flat(at).1.abs();
            if best.is_none_or(|(h, _)| height < h - 1e-9) {
                best = Some((height, at));
            }
        }
        best.map(|(_, at)| at).ok_or_else(|| {
            if later {
                "the edges of the stored solid that project onto it lie beside faces that later features make".to_string()
            } else {
                "no edge of the stored solid projects onto it".to_string()
            }
        })
    }

    /// Whether the name of a face of the stored solid says that a feature which is not
    /// built yet made it (or copied it, or cut or rounded an edge into it): the feature
    /// being converted, a later one, or one that is not carried over. A face without such a
    /// name (a hole, a revolve, a shell wall) says nothing.
    fn not_made_yet(&self, face: &crate::brep::Face) -> bool {
        face.made
            .iter()
            .flat_map(|name| name.makers.iter().map(|maker| maker.0))
            .chain(face.blends.iter().map(|blend| blend.0))
            .any(|index| {
                self.by_index
                    .get(&(false, index))
                    .is_some_and(|feature| !self.made.contains_key(feature))
            })
    }

    fn segment(&self, a: Point, b: Point) -> Shape {
        Shape::Segment([a.x * 10.0, a.y * 10.0], [b.x * 10.0, b.y * 10.0])
    }

    /// `X`, `Y` or `Z` when a reference line without a source edge lies where that origin axis
    /// projects into the sketch.
    fn on_axis(&self, st: &SketchState, ln: &Line) -> Option<&'static str> {
        let (p, q) = self.ends_of(ln)?;
        let frame = st.frame();
        let (a, b) = (
            frame.world(p.x * 10.0, p.y * 10.0, 0.0),
            frame.world(q.x * 10.0, q.y * 10.0, 0.0),
        );
        let d = sub(b, a);
        let length = dot(d, d).sqrt();
        if length < 1e-9 {
            return None;
        }
        for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
            let mut axis = [0.0; 3];
            axis[k] = 1.0;
            if dot(axis, frame.normal).abs() > 1e-9
                || (dot(d, axis).abs() / length - 1.0).abs() > 1e-9
            {
                continue;
            }
            let off = sub(a, mul(axis, dot(a, axis))); // from the axis to the line
            let off = sub(off, mul(frame.normal, dot(off, frame.normal)));
            if dot(off, off).sqrt() < 1e-6 {
                return Some(name);
            }
        }
        None
    }

    fn push_constraint(&mut self, c: Constraint) {
        // the file can hold the same symmetry twice; SolidCraft refuses the second
        let (a, b, line) = match &c {
            Constraint::Symmetric { a, b, line }
            | Constraint::SymmetricCurves { a, b, line, .. } => (a, b, line),
            _ => return self.items().push(Item::Constraint(c)),
        };
        let again = |i: &Item| match i {
            Item::Constraint(
                Constraint::Symmetric {
                    a: a2,
                    b: b2,
                    line: l2,
                }
                | Constraint::SymmetricCurves {
                    a: a2,
                    b: b2,
                    line: l2,
                    ..
                },
            ) => l2 == line && ((a2 == a && b2 == b) || (a2 == b && b2 == a)),
            _ => false,
        };
        if self.items().iter().any(again) {
            return;
        }
        self.items().push(Item::Constraint(c));
    }

    fn constraint(
        &mut self,
        st: &SketchState,
        t: &str,
        parameter: u32,
        items: &[u32],
        distances: &mut HashMap<(u32, u32), (String, f64)>,
    ) {
        let m = self.m;
        // a horizontal or vertical distance between two points: a distance dimension that says
        // what it measures
        let (t, upright) = match t {
            n::HORIZONTAL_DISTANCE => (n::DISTANCE, Some(false)),
            n::VERTICAL_DISTANCE => (n::DISTANCE, Some(true)),
            _ => (t, None),
        };
        let mut ids: Vec<Option<String>> = items.iter().map(|e| st.ids.get(e).cloned()).collect();
        let mut kinds: Vec<&str> = items.iter().map(|&e| m.type_of(e).unwrap_or("")).collect();
        let label = match t {
            n::COINCIDENT => "coincident",
            n::PARALLEL => "parallel",
            n::COLLINEAR => "collinear",
            n::PERPENDICULAR => "perpendicular",
            n::EQUAL_LENGTH | n::EQUAL_RADIUS => "equal",
            n::CENTER_TIE => "concentric",
            n::HORIZONTAL => "horizontal",
            n::VERTICAL => "vertical",
            n::MIDPOINT => "midpoint",
            n::TANGENT => "tangent",
            n::SYMMETRIC => "symmetry",
            n::SAME_X | n::SAME_Y => "point alignment",
            n::DISTANCE => "distance",
            n::ANGLE => "angle",
            n::DIAMETER => "diameter",
            n::ARC_LENGTH => "arc length",
            n::FIX => "fix",
            _ => "radius",
        };
        let dimension = n::is_dimension(t);
        let pname = if dimension {
            self.parameter(parameter).map(String::from)
        } else {
            None
        };
        let what = match &pname {
            Some(p) => format!("dimension {p}"),
            None => format!(
                "a {label} {}",
                if dimension { "dimension" } else { "constraint" }
            ),
        };
        let name = st.name.as_str();
        let lost_ref = |c: &mut Self| {
            c.lose(
                "dropped",
                name,
                format!("{what} in sketch {name} refers to geometry that is not carried over"),
                "constraint-ref",
            )
        };

        // things that need nothing
        if t == n::COINCIDENT && items.len() == 2 {
            for (a, b) in [(0, 1), (1, 0)] {
                if self
                    .line(items[a])
                    .is_some_and(|ln| ln.points.iter().take(2).any(|&p| p == items[b]))
                {
                    return;
                }
            }
            // an end point of an arc lies on it by construction
            for (a, b) in [(0, 1), (1, 0)] {
                if self
                    .circle(items[a])
                    .is_some_and(|c| !c.closed && c.ends.iter().take(2).any(|&p| p == items[b]))
                    && ids[a].is_some()
                {
                    return;
                }
            }
            if ids[0].is_some() && ids[0] == ids[1] {
                return;
            }
        }
        if matches!(t, n::SAME_X | n::SAME_Y)
            && items.len() == 2
            && ids[0].is_some()
            && ids[0] == ids[1]
        {
            return;
        }
        if t == n::CENTER_TIE {
            // a circle or arc and its centre point, or two of them around one centre
            let centres: Vec<Option<u32>> = items
                .iter()
                .map(|&e| {
                    self.circle(e)
                        .map(|c| c.center)
                        .or_else(|| self.point(e).map(|_| e))
                })
                .collect();
            if let [Some(ca), Some(cb)] = centres[..] {
                if ca == cb {
                    return;
                }
                if let (Some(a), Some(b), Some(pa), Some(pb)) = (
                    st.ids.get(&ca),
                    st.ids.get(&cb),
                    self.point(ca),
                    self.point(cb),
                ) {
                    if hypot(pa.x - pb.x, pa.y - pb.y) <= 1e-7 {
                        if let ([Some(curve_a), Some(curve_b)], true) =
                            (&ids[..], items.iter().all(|&e| self.circle(e).is_some()))
                        {
                            self.push_constraint(Constraint::Concentric {
                                a: curve_a.clone(),
                                b: curve_b.clone(),
                            });
                            return;
                        }
                        if a != b {
                            self.push_constraint(Constraint::Coincident {
                                a: a.clone(),
                                b: b.clone(),
                            });
                        }
                        return;
                    }
                }
            }
            ids = vec![None];
        }
        if ids.is_empty() || ids.iter().any(Option::is_none) {
            lost_ref(self);
            return;
        }
        let mut ids: Vec<String> = ids.into_iter().flatten().collect();
        let Some(pname) = pname.or((!dimension).then(String::new)) else {
            self.lose(
                "dropped",
                name,
                format!("a {label} dimension in sketch {name} has no parameter"),
                "constraint-ref",
            );
            return;
        };
        let letter = |k: &str| match k {
            n::POINT => 'p',
            n::LINE => 'l',
            n::CIRCLE => 'c',
            _ => '?',
        };
        let mut shape: String = kinds.iter().map(|k| letter(k)).collect();
        let mut items: Vec<u32> = items.to_vec();
        if t == n::MIDPOINT && shape == "pl" {
            ids.reverse();
            kinds.reverse();
            items.reverse();
            shape = "lp".into();
        }
        let accepts: &[&str] = match t {
            n::COINCIDENT => &["pp", "pl", "lp", "pc", "cp"],
            n::PARALLEL | n::COLLINEAR | n::PERPENDICULAR | n::EQUAL_LENGTH | n::ANGLE => &["ll"],
            n::EQUAL_RADIUS => &["cc"],
            n::HORIZONTAL | n::VERTICAL => &["l"],
            n::FIX => &["p"],
            n::MIDPOINT => &["lp"],
            n::DISTANCE => &["pp", "pl", "lp", "ll"],
            n::DIAMETER | n::RADIUS | n::ARC_LENGTH => &["c"],
            n::TANGENT => &["lc", "cl", "cc"],
            n::SYMMETRIC => &["ppl", "lll", "ccl"],
            n::SAME_X | n::SAME_Y => &["pp"],
            _ => &[],
        };
        if t == n::FIX && shape != "p" {
            self.lose(
                "dropped",
                name,
                format!("{what} on a curve of sketch {name} is not carried over: SolidCraft would hold the curve's ends and size too"),
                "constraint-kind",
            );
            return;
        }
        if !accepts.contains(&shape.as_str()) {
            self.lose(
                "dropped",
                name,
                format!("{what} in sketch {name} joins entities in a way that is not carried over"),
                "constraint-kind",
            );
            return;
        }
        let stored = if dimension {
            self.parameter_value(parameter)
        } else {
            None
        };
        match self.holds(t, &shape, &items, stored) {
            Held::Centre => {
                // a point "on" a circle that sits at its centre: the two centres coincide
                let k = shape.find('c').unwrap_or(0);
                match self.circle(items[k]).and_then(|c| st.ids.get(&c.center)) {
                    None => lost_ref(self),
                    Some(centre) if *centre != ids[1 - k] => {
                        self.push_constraint(Constraint::Coincident {
                            a: ids[1 - k].clone(),
                            b: centre.clone(),
                        })
                    }
                    Some(_) => {}
                }
                return;
            }
            Held::No => {
                self.lose(
                    "dropped",
                    name,
                    format!("{what} in sketch {name} does not agree with the stored geometry and is not carried over"),
                    "constraint-mismatch",
                );
                return;
            }
            Held::Yes => {}
        }
        let value = stored.unwrap_or(0.0);
        let two = |ids: &[String]| (ids[0].clone(), ids[1].clone());
        match t {
            n::COINCIDENT => {
                let (a, b) = two(&ids);
                // a line drawn up to that very point has it as its end
                if b.strip_prefix(&a).is_some_and(|end| end.starts_with('.')) {
                    return;
                }
                self.push_constraint(Constraint::Coincident { a, b });
            }
            n::HORIZONTAL | n::VERTICAL => {
                let Some(swap) = st.swap else {
                    self.lose(
                        "dropped",
                        name,
                        format!("a {label} constraint in sketch {name} is not carried over"),
                        "constraint-kind",
                    );
                    return;
                };
                self.push_constraint(Constraint::LineDirection {
                    line: ids[0].clone(),
                    vertical: (t == n::VERTICAL) != swap,
                });
            }
            n::PARALLEL => {
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::Parallel { a, b });
            }
            // the sketch's origin stands still anyway
            n::FIX => {
                if ids[0] != "origin" {
                    self.push_constraint(Constraint::Fix { p: ids.remove(0) })
                }
            }
            n::COLLINEAR => {
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::Collinear { a, b });
            }
            n::PERPENDICULAR => {
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::Perpendicular { a, b });
            }
            n::EQUAL_LENGTH | n::EQUAL_RADIUS => {
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::Equal { a, b });
            }
            n::MIDPOINT => {
                // SolidCraft's projected origin axis is one line of fixed length about the
                // origin's foot, not the file's piece of the axis: a point anywhere else is
                // only on the line
                if st.axis_ids.contains(&ids[0]) || st.reached.contains(&ids[0]) {
                    let foot = st.frame().local([0.0; 3]);
                    let away = self
                        .point(items[1])
                        .is_some_and(|p| hypot(p.x * 10.0 - foot[0], p.y * 10.0 - foot[1]) > 1e-6);
                    if away || st.reached.contains(&ids[0]) {
                        self.lose(
                            "degraded",
                            name,
                            format!(
                                "a midpoint constraint in sketch {name} on a piece of the projected \
                                 axis {} becomes a point on that axis: the axis is drawn as one \
                                 line of another length, and the piece's middle is elsewhere",
                                ids[0]
                            ),
                            "constraint-kind",
                        );
                        self.push_constraint(Constraint::Coincident {
                            a: ids[1].clone(),
                            b: ids[0].clone(),
                        });
                        return;
                    }
                }
                self.push_constraint(Constraint::Midpoint {
                    point: ids[1].clone(),
                    line: ids[0].clone(),
                })
            }
            n::TANGENT => {
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::Tangent { a, b });
            }
            n::SAME_X | n::SAME_Y => {
                let Some(swap) = st.swap else {
                    self.lose(
                        "dropped",
                        name,
                        format!("a {label} constraint in sketch {name} is not carried over"),
                        "constraint-kind",
                    );
                    return;
                };
                let (a, b) = two(&ids);
                self.push_constraint(Constraint::PointsAligned {
                    a,
                    b,
                    vertical: (t == n::SAME_X) != swap,
                });
            }
            n::SYMMETRIC => {
                // SolidCraft mirrors points: lines go by their ends, circles and arcs by their centres
                let pairs: Option<Vec<(u32, u32)>> = match shape.as_str() {
                    "ppl" => Some(vec![(items[0], items[1])]),
                    "ccl" => self
                        .circle(items[0])
                        .zip(self.circle(items[1]))
                        .map(|(a, b)| vec![(a.center, b.center)]),
                    _ => self
                        .line(items[0])
                        .zip(self.line(items[1]))
                        .and_then(|(a, b)| match (a.points, b.points) {
                            ([a0, a1, ..], [b0, b1, ..]) => {
                                let same = self.mirrored(*a0, *b0, items[2]);
                                Some(if same {
                                    vec![(*a0, *b0), (*a1, *b1)]
                                } else {
                                    vec![(*a0, *b1), (*a1, *b0)]
                                })
                            }
                            _ => None,
                        }),
                };
                let Some(pairs) = pairs else {
                    return lost_ref(self);
                };
                if !pairs.iter().all(|&(a, b)| self.mirrored(a, b, items[2])) {
                    self.lose(
                        "dropped",
                        name,
                        format!("{what} in sketch {name} does not agree with the stored geometry and is not carried over"),
                        "constraint-mismatch",
                    );
                    return;
                }
                let named: Option<Vec<(String, String)>> = pairs
                    .iter()
                    .map(|(a, b)| Some((st.ids.get(a)?.clone(), st.ids.get(b)?.clone())))
                    .collect();
                let Some(named) = named else {
                    return lost_ref(self);
                };
                let named: Vec<(String, String)> =
                    named.into_iter().filter(|(a, b)| a != b).collect();
                if shape == "ppl" {
                    for (a, b) in named {
                        self.push_constraint(Constraint::Symmetric {
                            a,
                            b,
                            line: ids[2].clone(),
                        });
                    }
                } else if !named.is_empty() {
                    self.push_constraint(Constraint::SymmetricCurves {
                        a: ids[0].clone(),
                        b: ids[1].clone(),
                        line: ids[2].clone(),
                        points: named,
                    });
                }
                if shape == "ccl" {
                    let (a, b) = two(&ids);
                    self.push_constraint(Constraint::Equal { a, b });
                }
            }
            n::DISTANCE => {
                let mut measure = None;
                if shape == "pp" {
                    let (Some(a), Some(b)) = (self.point(items[0]), self.point(items[1])) else {
                        return;
                    };
                    let size = value.abs();
                    let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
                    let tol = 1e-6 * size.max(1.0);
                    let across = (dx - size).abs() <= tol && upright != Some(true);
                    let along = (dy - size).abs() <= tol && upright != Some(false);
                    let straight = (hypot(dx, dy) - size).abs() <= tol;
                    measure = Some(if straight && (upright.is_none() || st.swap.is_none()) {
                        Measure::Distance
                    } else if across && st.swap.is_some() {
                        if st.swap == Some(true) {
                            Measure::Vertical
                        } else {
                            Measure::Horizontal
                        }
                    } else if along && st.swap.is_some() {
                        if st.swap == Some(true) {
                            Measure::Horizontal
                        } else {
                            Measure::Vertical
                        }
                    } else {
                        self.lose(
                            "dropped",
                            name,
                            format!("dimension {pname} in sketch {name} does not agree with the stored geometry and is not carried over"),
                            "constraint-mismatch",
                        );
                        return;
                    });
                }
                let entities = self.apart(st, items[0], items[1]);
                distances.insert(pair(items[0], items[1]), (pname.clone(), value * 10.0));
                self.push_constraint(Constraint::Dimension {
                    entities,
                    measure,
                    parameter: pname,
                    value: value * 10.0,
                });
            }
            n::ANGLE => self.push_constraint(Constraint::Dimension {
                entities: ids,
                measure: Some(Measure::Angle),
                parameter: pname,
                value,
            }),
            _ => {
                let measure = match t {
                    n::DIAMETER => Measure::Diameter,
                    n::ARC_LENGTH => Measure::ArcLength,
                    _ => Measure::Radius,
                };
                self.push_constraint(Constraint::Dimension {
                    entities: ids,
                    measure: Some(measure),
                    parameter: pname,
                    value: value * 10.0,
                });
            }
        }
    }

    /// Does the stored geometry satisfy this constraint as it is about to be made? One that does
    /// not was misread (or means something else) and would only fight the others.
    fn holds(&self, t: &str, shape: &str, items: &[u32], value: Option<f64>) -> Held {
        let mut geo = Vec::new();
        for (&e, k) in items.iter().zip(shape.chars()) {
            match k {
                'p' => match self.point(e) {
                    Some(p) => geo.push(Geo::P([p.x, p.y])),
                    None => return Held::No,
                },
                'l' => match self.line(e).and_then(|ln| self.ends_of(&ln)) {
                    Some((a, b)) => geo.push(Geo::L([a.x, a.y], [b.x, b.y])),
                    None => return Held::No,
                },
                _ => match self
                    .circle(e)
                    .and_then(|c| Some((self.point(c.center)?, c.radius)))
                {
                    Some((cp, r)) => geo.push(Geo::C([cp.x, cp.y], r)),
                    None => return Held::No,
                },
            }
        }
        let size = geo
            .iter()
            .flat_map(|g| match g {
                Geo::P(p) | Geo::L(p, _) | Geo::C(p, _) => [p[0].abs(), p[1].abs()],
            })
            .fold(1e-3, f64::max);
        let tol = 1e-5 * size;
        let direction = |a: V2, b: V2| {
            let ln = hypot(b[0] - a[0], b[1] - a[1]);
            (ln > 1e-12).then(|| [(b[0] - a[0]) / ln, (b[1] - a[1]) / ln])
        };
        let off = |pt: V2, a: V2, b: V2| match direction(a, b) {
            None => hypot(pt[0] - a[0], pt[1] - a[1]),
            Some(d) => ((pt[0] - a[0]) * d[1] - (pt[1] - a[1]) * d[0]).abs(),
        };
        // cosine and sine of the angle between two lines
        let between = |g1: &Geo, g2: &Geo| match (g1, g2) {
            (Geo::L(a1, b1), Geo::L(a2, b2)) => {
                let (d1, d2) = (direction(*a1, *b1)?, direction(*a2, *b2)?);
                Some((d1[0] * d2[0] + d1[1] * d2[1], d1[0] * d2[1] - d1[1] * d2[0]))
            }
            _ => None,
        };
        let yes = |b: bool| if b { Held::Yes } else { Held::No };
        let find = |k: char| shape.find(k).and_then(|i| geo.get(i));
        let point_line = || match (find('p'), find('l')) {
            (Some(Geo::P(pt)), Some(Geo::L(a, b))) => Some(off(*pt, *a, *b)),
            _ => None,
        };
        match t {
            n::COINCIDENT => {
                if let [Geo::P(a), Geo::P(b)] = geo[..] {
                    return yes(hypot(a[0] - b[0], a[1] - b[1]) <= tol);
                }
                if let Some(d) = point_line() {
                    return yes(d <= tol);
                }
                match (find('p'), find('c')) {
                    (Some(Geo::P(pt)), Some(Geo::C(centre, radius))) => {
                        let d = hypot(pt[0] - centre[0], pt[1] - centre[1]);
                        if (d - radius).abs() <= tol {
                            Held::Yes
                        } else if d <= tol {
                            Held::Centre
                        } else {
                            Held::No
                        }
                    }
                    _ => Held::No,
                }
            }
            n::PARALLEL | n::PERPENDICULAR => {
                yes(between(&geo[0], &geo[1]).is_some_and(|(cos, sin)| {
                    (if t == n::PARALLEL { sin } else { cos }).abs() <= 1e-6
                }))
            }
            n::COLLINEAR => match geo[..] {
                [Geo::L(a1, b1), Geo::L(a2, b2)] => {
                    yes([a2, b2].iter().all(|&p| off(p, a1, b1) <= tol)
                        && [a1, b1].iter().all(|&p| off(p, a2, b2) <= tol))
                }
                _ => Held::No,
            },
            n::EQUAL_LENGTH => match geo[..] {
                [Geo::L(a1, b1), Geo::L(a2, b2)] => yes((hypot(b1[0] - a1[0], b1[1] - a1[1])
                    - hypot(b2[0] - a2[0], b2[1] - a2[1]))
                .abs()
                    <= tol),
                _ => Held::No,
            },
            n::EQUAL_RADIUS => match geo[..] {
                [Geo::C(_, r1), Geo::C(_, r2)] => yes((r1 - r2).abs() <= tol),
                _ => Held::No,
            },
            n::FIX => Held::Yes,
            n::HORIZONTAL | n::VERTICAL => match geo[..] {
                [Geo::L(a, b)] => yes(direction(a, b)
                    .is_some_and(|d| (if t == n::HORIZONTAL { d[1] } else { d[0] }).abs() <= 1e-6)),
                _ => Held::No,
            },
            n::MIDPOINT => match geo[..] {
                [Geo::L(a, b), Geo::P(pt)] => {
                    yes(hypot((a[0] + b[0]) / 2.0 - pt[0], (a[1] + b[1]) / 2.0 - pt[1]) <= tol)
                }
                _ => Held::No,
            },
            n::TANGENT => match geo[..] {
                [Geo::L(a, b), Geo::C(c, r)] | [Geo::C(c, r), Geo::L(a, b)] => {
                    yes((off(c, a, b) - r).abs() <= tol)
                }
                [Geo::C(c1, r1), Geo::C(c2, r2)] => {
                    let d = hypot(c1[0] - c2[0], c1[1] - c2[1]);
                    yes((d - (r1 + r2)).abs() <= tol || (d - (r1 - r2).abs()).abs() <= tol)
                }
                _ => Held::No,
            },
            n::SAME_X | n::SAME_Y => match geo[..] {
                [Geo::P(a), Geo::P(b)] => yes((if t == n::SAME_X {
                    a[0] - b[0]
                } else {
                    a[1] - b[1]
                })
                .abs()
                    <= tol),
                _ => Held::No,
            },
            // checked pair by pair where it is made
            n::SYMMETRIC => Held::Yes,
            _ => {
                let Some(value) = value else { return Held::No };
                let vtol = 1e-5 * size.max(value.abs());
                match (t, &geo[..]) {
                    (n::DISTANCE, [Geo::P(_), Geo::P(_)]) => Held::Yes, // the caller finds out which way it measures
                    (n::DISTANCE, [Geo::L(a1, _), Geo::L(a2, b2)]) => yes(between(
                        &geo[0], &geo[1],
                    )
                    .is_some_and(|(_, sin)| sin.abs() <= 1e-6)
                        && (off(*a1, *a2, *b2) - value.abs()).abs() <= vtol),
                    (n::DISTANCE, _) => {
                        yes(point_line().is_some_and(|d| (d - value.abs()).abs() <= vtol))
                    }
                    (n::ANGLE, _) => match between(&geo[0], &geo[1]) {
                        None => Held::No,
                        Some((cos, sin)) => {
                            let angle = sin.abs().atan2(cos);
                            yes((angle - value.abs())
                                .abs()
                                .min((std::f64::consts::PI - angle - value.abs()).abs())
                                <= 1e-5)
                        }
                    },
                    (n::DIAMETER, [Geo::C(_, r)]) => yes((2.0 * r - value.abs()).abs() <= vtol),
                    (n::RADIUS, [Geo::C(_, r)]) => yes((r - value.abs()).abs() <= vtol),
                    (n::ARC_LENGTH, [Geo::C(c, r)]) => {
                        let ends = self.circle(items[0]).filter(|c| !c.closed).and_then(|c| {
                            Some((self.point(*c.ends.first()?)?, self.point(*c.ends.get(1)?)?))
                        });
                        yes(ends.is_some_and(|(a, b)| {
                            let turn = |p: Point| (p.y - c[1]).atan2(p.x - c[0]);
                            let sweep = (turn(b) - turn(a)).rem_euclid(std::f64::consts::TAU);
                            (sweep * r - value.abs()).abs() <= vtol
                        }))
                    }
                    _ => Held::No,
                }
            }
        }
    }

    /// Is point `b` the mirror image of point `a` about the line?
    fn mirrored(&self, a: u32, b: u32, line: u32) -> bool {
        let (Some(a), Some(b), Some((p, q))) = (
            self.point(a),
            self.point(b),
            self.line(line).and_then(|ln| self.ends_of(&ln)),
        ) else {
            return false;
        };
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let len2 = dx * dx + dy * dy;
        if len2 < 1e-18 {
            return false;
        }
        let along = ((a.x - p.x) * dx + (a.y - p.y) * dy) / len2;
        let foot = [p.x + along * dx, p.y + along * dy];
        let image = [2.0 * foot[0] - a.x, 2.0 * foot[1] - a.y];
        let size = [a.x, a.y, b.x, b.y]
            .iter()
            .fold(1e-3_f64, |m, v| m.max(v.abs()));
        hypot(image[0] - b.x, image[1] - b.y) <= 1e-5 * size
    }

    /// The two entities of a distance dimension. Between two lines SolidCraft measures a distance
    /// only while they are parallel, so one line is replaced by one of its end points.
    fn apart(&self, st: &SketchState, a: u32, b: u32) -> Vec<String> {
        let (ia, ib) = (st.ids[&a].clone(), st.ids[&b].clone());
        if let (Some(la), Some(lb)) = (self.line(a), self.line(b)) {
            for (line, other) in [(la, &ib), (lb, &ia)] {
                let end = line.points.first().and_then(|p| st.ids.get(p));
                if let Some(end) = end {
                    if !(line.reference || self.links.contains_key(&line.number)) {
                        return vec![end.clone(), other.clone()];
                    }
                }
            }
        }
        vec![ia, ib]
    }

    fn offset(
        &mut self,
        st: &SketchState,
        items: &[u32],
        distances: &HashMap<(u32, u32), (String, f64)>,
    ) {
        let m = self.m;
        let pairs: Vec<(u32, u32)> = (0..items.len().saturating_sub(1))
            .step_by(2)
            .map(|i| (items[i], items[i + 1]))
            .collect();
        let driver = pairs.iter().find_map(|&(a, b)| distances.get(&pair(a, b)));
        for &(a, b) in &pairs {
            let (Some(ia), Some(ib), Some(n::LINE), Some(n::LINE)) =
                (st.ids.get(&a), st.ids.get(&b), m.type_of(a), m.type_of(b))
            else {
                self.lose(
                    "dropped",
                    &st.name,
                    format!("an offset constraint in sketch {} refers to geometry that is not carried over", st.name),
                    "constraint-ref",
                );
                continue;
            };
            self.push_constraint(Constraint::Parallel {
                a: ia.clone(),
                b: ib.clone(),
            });
            if let Some((name, value)) = driver {
                if !distances.contains_key(&pair(a, b)) {
                    let entities = self.apart(st, a, b);
                    self.push_constraint(Constraint::Dimension {
                        entities,
                        measure: None,
                        parameter: name.clone(),
                        value: *value,
                    });
                }
            }
        }
    }

    // edges -------------------------------------------------------------------------------------
    /// A point (mm) and the normal of the extrude cap that a face item names. Docs: FORMAT.md
    /// "Extrude" (extent 7), MAPPING.md "Extrude".
    fn cap_of(&self, item: &Body) -> R<(V3, V3, String)> {
        let m = self.m;
        let unread = || "the face it ends at could not be read".to_string();
        let Body::FaceItem { ids } = item else {
            return Err(unread());
        };
        let [idx] = ids[..] else {
            return Err("it ends at several faces, which is not carried over".into());
        };
        let name = self.face_ids.get(&idx).ok_or_else(unread)?;
        let entry = self.table_names.get(name).copied().filter(|&e| e != 0);
        let Some(Body::NameFace {
            makers,
            entity,
            kind,
        }) = entry
            .and_then(|e| m.get_as(e, n::NAME_FACE))
            .map(|r| &r.body)
        else {
            return Err(format!(
                "it ends at a face named by an entry of type {}, which is not read yet",
                entry.and_then(|e| m.type_of(e)).unwrap_or("unknown")
            ));
        };
        if makers.len() != 1 || *entity != 0 || !matches!(kind, 4 | 12) {
            return Err(
                "it ends at a face that is not a cap of an extrude, which is not read yet".into(),
            );
        }
        let feature = self.by_index.get(&(false, makers[0].0)).copied();
        let Some(b) = feature
            .and_then(|f| self.built(f))
            .filter(|b| b.kind == Kind::Extrude && b.exact_range)
        else {
            return Err(format!(
                "it ends at a cap of {}, which is not carried over with a known length",
                feature.map_or("an unknown feature".to_string(), |f| self
                    .name_of(f, "a feature"))
            ));
        };
        let Some(frame) = b.frame else {
            return Err(unread());
        };
        if b.low < -1e-9 && b.high > 1e-9 {
            return Err(format!(
                "it ends at a cap of {}, which reaches to both sides of its sketch; which cap is meant is not known",
                b.name
            ));
        }
        let (far, start) = if b.sign > 0 {
            (b.high, b.low)
        } else {
            (b.low, b.high)
        };
        let h = if *kind == 12 { far } else { start };
        Ok((frame.world(0.0, 0.0, h), frame.normal, b.name.clone()))
    }

    /// Where the plane an extrude starts or ends at (`verb`) lies along the normal of `frame`
    /// (mm from the sketch plane), what it is, and what it no longer follows: a work plane at
    /// `plane`, the plane of a face at `surface`, or a face named at `face`. Docs: FORMAT.md
    /// "Extrude" (extents 6 and 7), MAPPING.md "Extrude".
    fn extent_plane(
        &self,
        properties: &[u32],
        plane: usize,
        surface: usize,
        face: Option<usize>,
        frame: &Frame,
        verb: &str,
    ) -> R<(f64, String, &'static str)> {
        let (point, across, what, kind) =
            self.named_plane(properties, plane, surface, face, verb)?;
        if dot(across, frame.normal).abs() < 1.0 - 1e-9 {
            return Err(format!(
                "it {verb} at {what}, which is not parallel to its sketch; that is not carried over yet"
            ));
        }
        Ok((dot(sub(point, frame.origin), frame.normal), what, kind))
    }

    /// The plane of `extent_plane`, whichever way it lies: a point (part mm), its normal, what
    /// it is and what an extrude no longer follows.
    fn named_plane(
        &self,
        properties: &[u32],
        plane: usize,
        surface: usize,
        face: Option<usize>,
        verb: &str,
    ) -> R<(V3, V3, String, &'static str)> {
        let (point, across, what, kind) = if let Some(r) = self.prop(properties, plane, n::PLANE) {
            let Body::Plane {
                origin,
                dir_u,
                dir_v,
            } = &r.body
            else {
                return Err(format!("the plane it {verb} at could not be read"));
            };
            (
                mul(*origin, 10.0),
                geom::unit(cross(*dir_u, *dir_v)),
                self.name_of(r.number, "a work plane"),
                "the plane",
            )
        } else if let Some(r) = self.prop(properties, surface, n::FACE_SURFACE) {
            let Body::Plane {
                origin,
                dir_u,
                dir_v,
            } = &r.body
            else {
                return Err(format!(
                    "it {verb} at a face that is not a plane, which is not read yet"
                ));
            };
            (
                mul(*origin, 10.0),
                geom::unit(cross(*dir_u, *dir_v)),
                "a face".to_string(),
                "that face",
            )
        } else if let Some(r) = face.and_then(|i| self.prop(properties, i, n::FACE_ITEM)) {
            let (point, normal, maker) = self.cap_of(&r.body)?;
            (
                point,
                Some(normal),
                format!("a cap of {maker}"),
                "that face",
            )
        } else {
            return Err(format!("the plane or face it {verb} at could not be read"));
        };
        let across = across.ok_or_else(|| format!("the plane it {verb} at could not be read"))?;
        Ok((point, across, what, kind))
    }

    /// The end or the start of an extrude in a plane at a slant to its sketch, seen from the
    /// profile `b`. Docs: MAPPING.md "Extrude" (extents 6, 7 and 12).
    fn slant(
        &self,
        named: (V3, V3, String, &'static str),
        frame: &Frame,
        b: &Built,
        verb: &str,
    ) -> R<Slant> {
        let (point, normal, what, kind) = named;
        let along = dot(normal, frame.normal);
        if along.abs() < 1e-6 {
            return Err(format!(
                "it {verb} at {what}, which lies along the way it goes"
            ));
        }
        let height =
            |p: V2| dot(sub(point, frame.world(p[0], p[1], 0.0)), normal) / along;
        let pick = b.picks.first().ok_or("its profile has no region")?;
        Ok(Slant {
            at: frame.world(pick[0], pick[1], height(*pick)),
            normal,
            heights: b.outer.iter().flatten().map(|&p| height(p)).collect(),
            what,
            kind,
        })
    }

    /// Whether the material an extrude made reaches the height `end` over its whole profile:
    /// just before that plane no corner of the profile lies in the air of the file's body
    /// after the step. A join through all that Inventor trims to the outside of the body
    /// (`TARM13.ipt` `Extrusion33`) does not.
    fn filled(&self, number: u32, frame: &Frame, b: &Built, end: f64) -> bool {
        let Some(index) = self.m.get(number).and_then(|r| r.index) else {
            return false;
        };
        let around = self.around_of(index);
        let Ok(around) = around.as_ref().as_ref() else {
            return false;
        };
        let bodies = Bodies::of(&around.after);
        let at = end - 1e-3 * end.signum();
        b.outer.iter().all(|outer| {
            let Some(pick) = b.picks.iter().find(|&&p| crate::geom::inside(outer, p)) else {
                return false;
            };
            outer.iter().all(|v| {
                let p = [0, 1].map(|i| v[i] + 0.01 * (pick[i] - v[i]));
                !crate::geom::inside(outer, p)
                    || !matches!(
                        bodies.start(frame.world(p[0], p[1], at), frame.normal, 1e-3),
                        Start::Air { .. }
                    )
            })
        })
    }

    /// How far along the normal of `frame` the walls reach that the extrude `number` made in
    /// its own step of the stored solid's history, on the side `towards` (+1 along the normal,
    /// -1 against it): a plane there is behind every face they end on. Where they end on
    /// curved edges a little further, for what lies between the points asked. Docs: MAPPING.md
    /// "Extrude" (extent 4).
    fn step_past(&self, number: u32, frame: &Frame, towards: i32) -> Option<f64> {
        let index = self.m.get(number)?.index?;
        let around = self.around_of(index);
        let around = around.as_ref().as_ref().ok()?;
        if !around.left_out.is_empty() || towards == 0 {
            return None;
        }
        let side = f64::from(towards.signum());
        let h = |p: V3| side * dot(sub(p, frame.origin), frame.normal);
        let (mut far, mut more) = (0.0f64, 0.0f64);
        for s in &around.after {
            for f in &s.faces {
                let wall = f.made.iter().any(|n| {
                    n.makers.len() == 1 && n.makers[0].0 == index && n.kind & 16 != 0
                });
                if !wall {
                    continue;
                }
                for l in &f.loops {
                    let crate::brep::Loop::Edges(es) = l else {
                        continue;
                    };
                    for &(e, _) in es {
                        let points = crate::winding::edge_points(s, e)?;
                        let heights = points.iter().map(|&p| h(p));
                        let (lo, hi) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| {
                            (r.0.min(v), r.1.max(v))
                        });
                        far = far.max(hi);
                        let curved =
                            !matches!(s.curves[s.edges[e].curve], crate::brep::Curve::Line { .. });
                        if curved && hi - lo > 1e-6 {
                            let long: f64 = points
                                .windows(2)
                                .map(|w| dot(sub(w[1], w[0]), sub(w[1], w[0])).sqrt())
                                .sum();
                            more = more.max(hi + 2e-3 * long);
                        }
                    }
                }
            }
        }
        let far = far.max(more);
        (far > 1e-6).then_some(side * far)
    }

    /// The bodies just before and just after the feature at `number`, which has no step of its
    /// own in the stored solid's history: as the step of the feature before it left them, and
    /// as the step of the next one (at the end the stored solid) found them. Features between
    /// that have no step either are part of the change.
    fn between(&self, number: u32) -> Option<(Vec<Solid>, Vec<Solid>)> {
        let (history, listed) = self.history();
        let order: Vec<u32> = history[..listed].iter().map(Entry::number).collect();
        let place = order.iter().position(|&n| n == number)?;
        let step = |n: &u32| (self.around)(self.m.get(*n)?.index?).ok();
        let earlier = order[..place].iter().rev().find_map(step)?;
        let later = order[place + 1..].iter().find_map(step);
        if !earlier.left_out.is_empty() {
            return None;
        }
        let after = match later {
            Some(around) if around.left_out.is_empty() => around.before,
            Some(_) => return None,
            None => vec![self.solid?.clone()],
        };
        Some((earlier.after, after))
    }

    /// Where the extrude `number` ends when it left no face of its own, so that the stored
    /// solid's history names no step for it (a join that fills a hole flush, a cut that takes a
    /// lid away): how far along the normal of `frame`, on the side `towards`, the material goes
    /// that lies in the body before the next feature's step and not in the one after the
    /// feature before it (a cut: the other way round), on lines through the profile. Docs:
    /// FORMAT.md "The history behind the model", MAPPING.md "Extrude" (extent 4).
    fn unnamed_end(&self, number: u32, frame: &Frame, b: &Built, cut: bool) -> Option<f64> {
        let index = self.m.get(number)?.index?;
        if self.around_of(index).is_ok() || b.sign == 0 {
            return None;
        }
        let (had, has) = self.between(number)?;
        let (had, has) = (Bodies::of(&had), Bodies::of(&has));
        let side = f64::from(b.sign.signum());
        let along = geom::mul(frame.normal, side);
        // the highest and the lowest end, and up to where a plane behind the ends changes nothing
        let (mut far, mut near, mut free) = (0.0f64, f64::INFINITY, f64::INFINITY);
        for outer in &b.outer {
            let Some(pick) = b.picks.iter().find(|&&p| crate::geom::inside(outer, p)) else {
                continue;
            };
            let beside = outer
                .iter()
                .map(|v| [0, 1].map(|i| v[i] + 0.05 * (pick[i] - v[i])));
            for p in std::iter::once(*pick).chain(beside) {
                if !crate::geom::inside(outer, p) {
                    continue;
                }
                let at = frame.world(p[0], p[1], 0.0);
                let (Some(had), Some(has)) = (had.material(at, along), has.material(at, along))
                else {
                    continue;
                };
                let (less, more) = if cut { (&has, &had) } else { (&had, &has) };
                // what `more` has beyond `less`: its highest end
                let end = more
                    .iter()
                    .filter_map(|&(from, to)| {
                        let mut top = to;
                        for r in less.iter().rev() {
                            if r.1 >= top - 1e-6 && r.0 < top {
                                top = r.0;
                            }
                        }
                        (top > from + 1e-6 && top > 1e-6).then_some(top)
                    })
                    .fold(0.0, f64::max);
                if end == 0.0 {
                    continue;
                }
                (far, near) = (far.max(end), near.min(end));
                free = free.min(if cut {
                    let next = has.iter().map(|r| r.0).filter(|&h| h > end - 1e-6);
                    next.fold(f64::INFINITY, f64::min)
                } else {
                    has.iter().find(|r| r.1 >= end - 1e-6).map_or(end, |r| r.1)
                });
            }
        }
        // on a face that is not across the lines: a little further, for what lies between them
        if far - near > 1e-5 && free > far {
            far += (0.5 * (free - far)).min(far - near);
        }
        (far > 1e-6).then_some(side * far)
    }

    /// Where the walls that the extrude `number` made in its own step of the stored solid's
    /// history end, on the side away from the sketch plane (`towards`: +1 along the normal
    /// of `frame`, -1 against it, 0: the end further from the sketch plane). `flip`: the
    /// SolidCraft sketch looks against that normal. `picks`: a point inside each region of
    /// its profile (frame mm). Docs: FORMAT.md "What an extrude's step
    /// shows", MAPPING.md "Extrude" (extent 4).
    fn step_end(
        &self,
        number: u32,
        frame: &Frame,
        flip: bool,
        towards: i32,
        picks: &[V2],
    ) -> R<StepEnd> {
        use crate::brep::{Face, Loop};
        const NEAR: f64 = 1e-5;
        let index = self
            .m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = (self.around)(index).map_err(|why| {
            format!("the body around its step cannot be read from the file ({why})")
        })?;
        if !around.left_out.is_empty() {
            return Err(format!(
                "a body around its step cannot be read from the file ({})",
                around.left_out.join(", ")
            ));
        }
        let h = |p: V3| dot(sub(p, frame.origin), frame.normal);
        let wall = |f: &Face| {
            f.made
                .iter()
                .any(|n| n.makers.len() == 1 && n.makers[0].0 == index && n.kind & 16 != 0)
        };
        let on_edge = |s: &Solid, e: usize| -> [V3; 5] {
            let i = s.inner[e];
            [
                s.points[s.edges[e].start],
                i[0],
                i[1],
                i[2],
                s.points[s.edges[e].end],
            ]
        };
        // the walls: how far each reaches, and their edges
        let mut reach: Vec<(f64, f64)> = Vec::new();
        let mut wall_edges: Vec<HashSet<usize>> = Vec::new();
        for s in &around.after {
            let mut edges = HashSet::new();
            for f in s.faces.iter().filter(|f| wall(f)) {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for l in &f.loops {
                    if let Loop::Edges(es) = l {
                        for &(e, _) in es {
                            edges.insert(e);
                            for p in on_edge(s, e) {
                                lo = lo.min(h(p));
                                hi = hi.max(h(p));
                            }
                        }
                    }
                }
                if lo <= hi {
                    reach.push((lo, hi));
                }
            }
            wall_edges.push(edges);
        }
        if reach.is_empty() {
            return Err("its step in the file made no wall".into());
        }
        let lo = reach.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
        let hi = reach.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);
        let up = match towards {
            0 => hi.abs() >= lo.abs(),
            t => t > 0,
        };
        let (far, start) = if up { (hi, lo) } else { (lo, hi) };
        if (far - start).abs() < NEAR {
            return Err("its step in the file made no wall".into());
        }
        // the edges a wall begins at: it runs on from there towards its far end
        let mut begins: Vec<HashSet<usize>> = Vec::new();
        for s in &around.after {
            let mut edges = HashSet::new();
            for f in s.faces.iter().filter(|f| wall(f)) {
                for l in &f.loops {
                    let Loop::Edges(es) = l else { continue };
                    for &(e, forward) in es {
                        // the face lies on the left of its edge seen against its outward normal
                        let on = on_edge(s, e);
                        let away = (1..4).all(|i| {
                            let t = geom::unit(sub(on[i + 1], on[i - 1]));
                            let n = crate::blend::nearest(&s.surfaces[f.surface], on[i]);
                            t.zip(n).is_some_and(|(t, (_, n))| {
                                let side = dot(geom::cross(n, t), frame.normal);
                                (if f.forward == forward { side } else { -side })
                                    * (far - start).signum()
                                    > 1e-6
                            })
                        });
                        if away {
                            edges.insert(e);
                        }
                    }
                }
            }
            begins.push(edges);
        }
        // the faces beside the walls at their far ends
        let along = |s: &Surface| match s {
            Surface::Plane { normal, .. } => {
                geom::unit(*normal).is_some_and(|n| dot(n, frame.normal).abs() < 1e-9)
            }
            Surface::Cone { axis, sine, .. } => {
                *sine == 0.0
                    && geom::unit(*axis).is_some_and(|a| dot(a, frame.normal).abs() > 1.0 - 1e-9)
            }
            _ => false,
        };
        // (surface, points of the edges shared with walls)
        let mut ends: Vec<(&Surface, Vec<V3>)> = Vec::new();
        for ((s, edges), begins) in around.after.iter().zip(&wall_edges).zip(&begins) {
            for f in s.faces.iter().filter(|f| !wall(f)) {
                let surface = &s.surfaces[f.surface];
                let mut points = Vec::new();
                for l in &f.loops {
                    let Loop::Edges(es) = l else { continue };
                    for &(e, _) in es {
                        let on = on_edge(s, e);
                        if !edges.contains(&e)
                            || begins.contains(&e)
                            || on.iter().all(|&p| (h(p) - start).abs() < NEAR)
                        {
                            continue;
                        }
                        points.extend(on);
                    }
                }
                if !points.is_empty() && !along(surface) {
                    ends.push((surface, points));
                }
            }
        }
        if ends.is_empty() {
            return Err("its walls end on no face in the file".into());
        }
        let level = |s: &Surface| match s {
            Surface::Plane { origin, normal, .. } => geom::unit(*normal)
                .filter(|n| dot(*n, frame.normal).abs() > 1.0 - 1e-9)
                .map(|_| h(*origin)),
            _ => None,
        };
        if ends.iter().all(|e| level(e.0).is_some()) {
            let flat = ends
                .iter()
                .all(|e| level(e.0).is_some_and(|l| (l - far).abs() < NEAR))
                && reach
                    .iter()
                    .all(|r| ((if up { r.1 } else { r.0 }) - far).abs() < NEAR);
            return if flat {
                Ok(StepEnd::Flat(far))
            } else {
                Err("its walls end at several heights in the file".into())
            };
        }
        // one face that is no such plane: every far end lies on its surface
        let off = |s: &Surface, p: V3| {
            crate::blend::nearest(s, p).map(|(foot, normal)| dot(sub(p, foot), normal))
        };
        let surface = ends[0].0;
        let one = ends.len() == 1
            || ends.iter().all(|e| {
                std::mem::discriminant(e.0) == std::mem::discriminant(surface)
                    && e.1
                        .iter()
                        .all(|&p| off(surface, p).is_some_and(|d| d.abs() < 1e-6))
            });
        if !one {
            return Err(format!("its walls end on {} faces of the body", ends.len()));
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the face it ends on cannot be picked on the body"
                    .into(),
            );
        }
        // a point of that face under the profile: where the line through a point of the
        // profile along the sketch normal meets the surface, nearest to the far ends
        let heights: Vec<f64> = ends
            .iter()
            .flat_map(|e| e.1.iter().map(|&p| h(p)))
            .collect();
        let (a, z) = heights
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), &v| {
                (a.min(v), z.max(v))
            });
        let middle = (a + z) / 2.0;
        let Some(pick) = picks.first() else {
            return Err("its profile has no region".into());
        };
        // a surface whose nearest point is worked out: it is for the points on it
        if !ends[0].1.iter().any(|&p| off(surface, p).is_some()) {
            return Err(
                "its walls end on a face of a kind for which the place SolidCraft would end it at cannot be worked out"
                    .into(),
            );
        }
        // every place where that line meets the surface, as far as the bodies reach
        let (mut from, mut to) = (lo.min(0.0), hi.max(0.0));
        for p in around.after.iter().flat_map(|s| s.reach()) {
            from = from.min(h(p));
            to = to.max(h(p));
        }
        let margin = 1.0 + 0.01 * (to - from);
        const STEPS: usize = 1024;
        // through the region's own point; that can be the axis of the face, where no point of
        // it is the nearest: then halfway to where the walls end
        let mut at = vec![*pick];
        at.extend(ends[0].1.iter().map(|&p| {
            let q = frame.local(p);
            [(pick[0] + q[0]) / 2.0, (pick[1] + q[1]) / 2.0]
        }));
        let mut met = None;
        for pick in at {
            let line = |t: f64| frame.world(pick[0], pick[1], t);
            let t_of = |i: usize| from - margin + (to - from + 2.0 * margin) * i as f64 / STEPS as f64;
            let mut roots: Vec<f64> = Vec::new();
            for i in 0..STEPS {
                let (mut t0, mut t1) = (t_of(i), t_of(i + 1));
                // no nearest point: beyond the tip of a cone, on an axis; the line does not
                // meet the surface there
                let (Some(d0), Some(d1)) = (off(surface, line(t0)), off(surface, line(t1))) else {
                    continue;
                };
                if d0 == 0.0 {
                    roots.push(t0);
                } else if d1 != 0.0 && (d0 < 0.0) != (d1 < 0.0) {
                    let rising = d0 < 0.0;
                    for _ in 0..80 {
                        let t = (t0 + t1) / 2.0;
                        match off(surface, line(t)) {
                            Some(d) if (d < 0.0) == rising => t0 = t,
                            Some(_) => t1 = t,
                            None => break,
                        }
                    }
                    let t = (t0 + t1) / 2.0;
                    if off(surface, line(t)).is_some_and(|d| d.abs() < 1e-7) {
                        roots.push(t);
                    }
                }
            }
            if let Some(&best) = roots
                .iter()
                .min_by(|x, y| (*x - middle).abs().total_cmp(&(*y - middle).abs()))
            {
                met = Some((line(best), best, roots));
                break;
            }
        }
        let Some((at, best, roots)) = met else {
            return Err(
                "the face its walls end on does not lie under the first region of its profile"
                    .into(),
            );
        };
        // SolidCraft ends a To Object extrude at the first place of the face along the
        // sketch's own normal, and looks the other way only when there is none; `direction`
        // and the side of the point do not count (MAPPING.md "Extrude")
        let own = if flip { -1.0 } else { 1.0 };
        let ahead = |t: f64, side: f64| t * side > NEAR;
        let side = if up { 1.0 } else { -1.0 };
        let first = roots
            .iter()
            .copied()
            .filter(|&t| ahead(t, side))
            .min_by(|x, y| x.abs().total_cmp(&y.abs()));
        if first != Some(best) || (side != own && roots.iter().any(|&t| ahead(t, own))) {
            return Err(
                "its walls end on a face that the extrude meets more than once, and SolidCraft would end it at another place"
                    .into(),
            );
        }
        // the face was there before the step: only then can it be picked
        let same = |other: &Surface| {
            // an edge between two curved faces is stored near them only: the same surface is
            // the same whatever its points say
            other == surface
                || std::mem::discriminant(other) == std::mem::discriminant(surface)
                && match (other, surface) {
                    (Surface::Plane { normal: m, .. }, Surface::Plane { normal: n, .. }) => {
                        matches!((geom::unit(*m), geom::unit(*n)), (Some(m), Some(n)) if dot(m, n).abs() > 1.0 - 1e-9)
                            && off(other, at).is_some_and(|d| d.abs() < 1e-6)
                    }
                    _ => ends
                        .iter()
                        .flat_map(|e| e.1.iter())
                        .chain([&at])
                        .all(|&p| off(other, p).is_some_and(|d| d.abs() < 1e-6)),
                }
        };
        let before = around
            .before
            .iter()
            .any(|s| s.faces.iter().any(|f| same(&s.surfaces[f.surface])));
        if !before {
            return Err("the face its walls end on is not a face of the body before it".into());
        }
        // a region that lies over a cone and reaches past its rim: the cone is wider after
        // the step than before it. SolidCraft takes the face on for a region wholly
        // beside it without being asked
        let over = around.before.iter().any(|s| {
            s.faces
                .iter()
                .filter(|f| same(&s.surfaces[f.surface]))
                .any(|f| {
                    // its outline in the sketch
                    let sides: Vec<(V2, V2)> = f
                        .loops
                        .iter()
                        .filter_map(|l| match l {
                            Loop::Edges(es) => Some(es),
                            _ => None,
                        })
                        .flatten()
                        .flat_map(|&(e, _)| {
                            let on = on_edge(s, e).map(|p| {
                                let q = frame.local(p);
                                [q[0], q[1]]
                            });
                            (0..4).map(move |i| (on[i], on[i + 1]))
                        })
                        .collect();
                    picks.iter().any(|p| {
                        let crossed = sides.iter().filter(|(a, b)| {
                            (a[1] > p[1]) != (b[1] > p[1])
                                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                        });
                        crossed.count() % 2 == 1
                    })
                })
        });
        let past = match surface {
            Surface::Cone {
                centre, axis, sine, ..
            } if *sine != 0.0 && over => {
                let rim = |solids: &[Solid]| {
                    let mut out = 0.0f64;
                    for s in solids {
                        for f in s.faces.iter().filter(|f| same(&s.surfaces[f.surface])) {
                            for l in &f.loops {
                                let Loop::Edges(es) = l else { continue };
                                for p in es.iter().flat_map(|&(e, _)| on_edge(s, e)) {
                                    let c = geom::cross(sub(p, *centre), *axis);
                                    out = out.max(dot(c, c).sqrt());
                                }
                            }
                        }
                    }
                    out
                };
                rim(&around.after) > rim(&around.before) + 1e-3
            }
            _ => false,
        };
        Ok(StepEnd::Face(at, (lo, hi), up, past))
    }

    /// A sketch x (frame mm) beside everything the body can reach: a point there in a plane
    /// parallel to the sketch lies on no face, so SolidCraft takes the plane through it.
    fn beside(&self, frame: &Frame, b: &Built) -> f64 {
        let mut corners = self.body_corners();
        if let Some(bb) = self.solid.and_then(|s| s.vertex_box()) {
            for i in 0..8 {
                corners.push([bb[i & 1][0], bb[(i >> 1) & 1][1], bb[i >> 2][2]]);
            }
        }
        let xs: Vec<f64> = corners
            .iter()
            .map(|&c| frame.local(c)[0])
            .chain(b.outer.iter().flatten().map(|p| p[0]))
            .collect();
        let (x_lo, x_hi) = xs
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), &x| {
                (a.min(x), z.max(x))
            });
        x_hi + 0.25 * (x_hi - x_lo) + 10.0
    }

    fn built(&self, feature: u32) -> Option<&Built> {
        self.built
            .iter()
            .find(|(f, _)| *f == feature)
            .map(|(_, b)| b)
    }

    /// Why a source of a mirror or a pattern that is not carried over makes no geometry of
    /// the body (MAPPING.md *Mirror*): an entry set aside as leaving the body as it is (a
    /// suppressed feature, a cosmetic thread, ...) or a work feature. `None` for a feature
    /// that is lost: that loss stands.
    fn no_geometry(&self, source: u32) -> Option<String> {
        if let Some(why) = self.set_aside.get(&source) {
            return Some(why.clone());
        }
        if self.m.get(source).is_some_and(|r| self.makes_a_surface(r)) {
            return Some("it makes a surface and no solid".into());
        }
        matches!(
            self.m.type_of(source),
            Some(n::PLANE | n::AXIS | n::WORK_POINT | n::UCS)
        )
        .then(|| "it is a work feature and makes no geometry".to_string())
    }

    /// A world point on the edge, or (loss code, reason).
    fn edge_point(&self, item: u32) -> Result<V3, (&'static str, String)> {
        self.edge_named(item).map(|named| named.at)
    }

    /// The edge an edge item names, or (loss code, reason).
    fn edge_named(&self, item: u32) -> Result<Named, (&'static str, String)> {
        let m = self.m;
        let Some(Body::EdgeItem { ids }) = m.get_as(item, n::EDGE_ITEM).map(|r| &r.body) else {
            return Err(("edge-name", "the edge could not be read".into()));
        };
        let mut why = ("edge-name", "the edge has no name".to_string());
        for &idx in ids {
            let Some(Body::EdgeId { key }) = self
                .by_index
                .get(&(true, idx))
                .and_then(|&e| m.get(e))
                .map(|r| &r.body)
            else {
                continue;
            };
            let entry_no = self.names.get(key).copied().filter(|&e| e != 0);
            let Some(Body::NameEntry {
                makers,
                entity,
                kind,
            }) = entry_no.and_then(|e| m.get(e)).map(|r| &r.body)
            else {
                why.1 = match entry_no.and_then(|e| m.type_of(e)) {
                    Some(n::NAME_EDGE_BETWEEN) => {
                        "the edge is named as the place where two faces meet".into()
                    }
                    Some(t) if !matches!(t, n::NAME_ENTRY | n::NAME_ENTRY_F4) => format!(
                        "the edge is named by an entry of type {t}, which is not understood"
                    ),
                    _ => "the name of the edge could not be read".into(),
                };
                continue;
            };
            let feature = makers
                .first()
                .and_then(|mk| self.by_index.get(&(false, mk.0)))
                .copied();
            let Some(b) = feature
                .and_then(|f| self.built(f))
                .filter(|b| b.kind == Kind::Extrude)
            else {
                why.1 = format!(
                    "the edge was made by {}, which is not carried over",
                    feature.map_or("an unknown feature".to_string(), |f| self
                        .name_of(f, "feature "))
                );
                continue;
            };
            let Some(frame) = b.frame else { continue };
            let node = if *kind == 18 {
                self.sketch_point(b.sketch, *entity)
            } else {
                self.sketch_curve(b.sketch, *entity)
            };
            if *kind == 18 {
                let Some(p) = node.and_then(|e| self.point(e)) else {
                    why.1 = "the sketch point that made the edge was not found".into();
                    continue;
                };
                return Ok(Named {
                    at: frame.world(p.x * 10.0, p.y * 10.0, (b.low + b.high) / 2.0),
                    line: Some((
                        frame.world(p.x * 10.0, p.y * 10.0, b.low),
                        frame.world(p.x * 10.0, p.y * 10.0, b.high),
                    )),
                    round: None,
                });
            }
            if matches!(*kind, 10 | 2 | 4106) {
                let (far, start) = if b.sign > 0 {
                    (b.high, b.low)
                } else {
                    (b.low, b.high)
                };
                let h = match *kind {
                    // the end of the second side (FORMAT.md "Extrude", "A second side")
                    4106 if b.two_sided => start,
                    4106 => b.low,
                    10 => far,
                    _ if b.two_sided => {
                        why.1 = format!(
                            "the edge is named as lying where {} starts, which has two sides",
                            b.name
                        );
                        continue;
                    }
                    _ => start,
                };
                if let Some(c) = node.and_then(|e| self.circle(e)) {
                    let at = |p: V2| frame.world(p[0], p[1], h);
                    let round = match self.stored_curve(&c) {
                        Some(Stored::Circle(centre, radius)) => Some((
                            at([
                                centre[0] + radius * CIRCLE_PICK.cos(),
                                centre[1] + radius * CIRCLE_PICK.sin(),
                            ]),
                            Round {
                                centre: at(centre),
                                normal: frame.normal,
                                radius,
                                ends: None,
                            },
                        )),
                        Some(Stored::Arc(centre, radius, p, q, half)) => Some((
                            at(half),
                            Round {
                                centre: at(centre),
                                normal: frame.normal,
                                radius,
                                ends: Some((at(p), at(q), at(half))),
                            },
                        )),
                        _ => None,
                    };
                    let Some((at, round)) = round else {
                        why.1 = "the sketch circle that made the edge could not be read".into();
                        continue;
                    };
                    return Ok(Named {
                        at,
                        line: None,
                        round: Some(round),
                    });
                }
                let Some(ln) = node.and_then(|e| self.line(e)) else {
                    why.1 = "the sketch line that made the edge was not found".into();
                    continue;
                };
                let ends = b
                    .pieces
                    .get(entity)
                    .copied()
                    .or_else(|| Some((*ln.points.first()?, *ln.points.get(1)?)));
                let Some((p, q)) = ends.and_then(|(p, q)| Some((self.point(p)?, self.point(q)?)))
                else {
                    why.1 = "the sketch line that made the edge has no end points".into();
                    continue;
                };
                return Ok(Named {
                    at: frame.world((p.x + q.x) * 5.0, (p.y + q.y) * 5.0, h),
                    line: Some((
                        frame.world(p.x * 10.0, p.y * 10.0, h),
                        frame.world(q.x * 10.0, q.y * 10.0, h),
                    )),
                    round: None,
                });
            }
            why = (
                "edge-kind",
                format!("an edge of kind {kind} of {} cannot be located yet", b.name),
            );
        }
        Err(why)
    }

    // features ----------------------------------------------------------------------------------
    /// The history of the part in its order (FORMAT.md "History"): the entries below the part
    /// in the browser, each after the features it holds.
    /// Whether a folder without a name holds nothing but folders like itself.
    fn hollow(&self, folder: u32, depth: usize) -> bool {
        depth < 16
            && self.tree.get(&folder).is_none_or(|(_, kids)| {
                kids.iter().all(|&k| {
                    self.m.type_of(k) == Some(n::UNNAMED_FOLDER) && self.hollow(k, depth + 1)
                })
            })
    }

    /// The entries, and how many of them the browser lists: those after them are features
    /// the history does not list, in node order.
    fn history(&self) -> (Vec<Entry>, usize) {
        const FEATURES: [&str; 5] = [
            n::FEATURE,
            n::MIRROR,
            n::RECTANGULAR_PATTERN,
            n::CIRCULAR_PATTERN,
            n::SKETCH_PATTERN,
        ];
        let m = self.m;
        let is_feature = |k: u32| m.type_of(k).is_some_and(|t| FEATURES.contains(&t));
        let roots: Vec<&Vec<u32>> = m
            .records()
            .filter(|r| r.type_id == n::ROOT)
            .filter_map(|r| self.tree.get(&r.number).map(|(_, kids)| kids))
            .collect();
        let mut out = Vec::new();
        let mut seen: HashSet<u32> = HashSet::new();
        if let Some(top) = roots.first() {
            let mut ended = false;
            for &k in top.iter() {
                if m.type_of(k) == Some(n::END_OF_PART) {
                    ended = true;
                    continue;
                }
                // what an entry holds comes before it: a feature that used up other features
                let mut stack = vec![(k, false)];
                while let Some((e, opened)) = stack.pop() {
                    let held = self.tree.get(&e).map(|(_, kids)| kids.as_slice());
                    let held = held.unwrap_or(&[]);
                    if !opened {
                        if !seen.insert(e) {
                            continue;
                        }
                        stack.push((e, true));
                        for &h in held.iter().rev() {
                            let holder = matches!(m.type_of(h), Some(n::BASE_HOLDER))
                                && m.type_of(e) == Some(n::IMPORTED_FILE);
                            if (is_feature(h) || holder) && !top.contains(&h) && !seen.contains(&h)
                            {
                                stack.push((h, false));
                            }
                        }
                        continue;
                    }
                    let kind = m.type_of(e).unwrap_or("");
                    let class = self.tree.get(&e).map(|(c, _)| c.as_str()).unwrap_or("");
                    let holds = held.iter().any(|&h| is_feature(h));
                    out.push(if is_feature(e) {
                        if ended {
                            Entry::Aside(e, "it stands below the end-of-part marker")
                        } else if m.switched_off(e) {
                            Entry::Aside(e, SUPPRESSED)
                        } else if class == n::CLASS_THREAD {
                            Entry::Aside(
                                e,
                                "a thread is only drawn on its face, the body stays as it is",
                            )
                        } else if class == n::CLASS_TAGGING {
                            Entry::Aside(e, "it marks the faces of a derived body and makes none")
                        } else {
                            Entry::Feature(e)
                        }
                    } else {
                        match kind {
                            // folders and what a feature is made from, not entries of their own;
                            // work features and annotations: see MAPPING.md "History"
                            n::FOLDER
                            | n::ORIGIN
                            | n::BODY
                            | n::SKETCH
                            | n::PLANE
                            | n::AXIS
                            | n::WORK_POINT
                            | n::UCS
                            | n::ANNOTATIONS => continue,
                            n::SKETCH_3D => Entry::Sketch3d(e),
                            n::DECAL => Entry::Aside(e, "a decal does not change the body"),
                            // empty, or holding only folders like itself: nothing to lose
                            n::UNNAMED_FOLDER if self.hollow(e, 0) => continue,
                            n::UNNAMED_FOLDER => {
                                Entry::Aside(e, "it is a folder of a kind that is not known")
                            }
                            // an add-in's entry without a feature: MAPPING.md "History"
                            n::CLIENT_FEATURE
                                if !held.is_empty()
                                    && held.iter().all(|&h| {
                                        matches!(
                                            m.type_of(h),
                                            Some(n::SKETCH | n::PLANE | n::AXIS | n::WORK_POINT)
                                        )
                                    }) =>
                            {
                                Entry::Group(e)
                            }
                            // its features are entries themselves
                            _ if holds && n::HOLDERS.contains(&kind) => continue,
                            // it may work on the features it holds: a step of its own
                            _ if holds => {
                                if ended {
                                    Entry::Aside(e, "it stands below the end-of-part marker")
                                } else if m.switched_off(e) {
                                    Entry::Aside(e, SUPPRESSED)
                                } else {
                                    Entry::Unknown(e)
                                }
                            }
                            // an imported file: the base feature in its holder is the entry
                            n::IMPORTED_FILE
                                if !held.is_empty()
                                    && held.iter().all(|&h| {
                                        m.type_of(h) == Some(n::BASE_HOLDER)
                                            && self.tree.get(&h).is_some_and(|(_, kids)| {
                                                kids.iter().any(|&k| is_feature(k))
                                            })
                                    }) =>
                            {
                                continue
                            }
                            _ => Entry::Unknown(e),
                        }
                    });
                }
            }
        }
        // what the history does not list (no part node, or a second model such as a flat
        // pattern): in node order, as features of the body
        let listed = out.len();
        for r in m
            .records()
            .filter(|r| FEATURES.contains(&r.type_id.as_str()))
        {
            if seen.insert(r.number) {
                out.push(Entry::Feature(r.number));
            }
        }
        (out, listed)
    }

    /// A history entry that is not built: one that leaves the body as it is.
    fn aside(&mut self, number: u32, why: &str) {
        let name = self.name_of(number, "Entry");
        self.set_aside.insert(number, why.to_string());
        self.lose(
            "degraded",
            &name,
            format!("{name} is not carried over: {why}"),
            if why == SUPPRESSED {
                "suppressed"
            } else {
                "feature-aside"
            },
        );
    }

    /// A 3D sketch (MAPPING.md "3D sketches"): its lines, arcs and free points become a 3D
    /// sketch after every other step, what else it holds is named. It leaves the body as it
    /// is either way.
    fn sketch_3d(&mut self, number: u32) {
        const ASIDE: &str = "a 3D sketch does not change the body";
        let name = self.name_of(number, "Entry");
        self.set_aside.insert(number, ASIDE.to_string());
        let read = crate::sketch3d::read(self.m, number);
        let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut holds = Vec::new();
        let mut unread = Vec::new();
        if let Some(r) = &read {
            let of = |f: fn(&Wire) -> bool| r.wires.iter().filter(|w| f(w)).count();
            for (n, one, many) in [
                (of(|w| matches!(w, Wire::Line { .. })), "line", "lines"),
                (of(|w| matches!(w, Wire::Arc { .. })), "arc", "arcs"),
                (of(|w| matches!(w, Wire::Point(_))), "point", "points"),
            ] {
                if n > 0 {
                    holds.push(count(n, one, many));
                }
            }
            unread = r.unread.iter().map(|(what, n)| format!("{n} × {what}")).collect();
        }
        // why the sketch is not carried over at all
        let why = match &read {
            None => Some("it could not be read".to_string()),
            Some(r) if r.wires.is_empty() && unread.is_empty() => Some("it is empty".to_string()),
            Some(r) if r.wires.is_empty() => Some(format!(
                "it holds only what is not read ({})",
                unread.join(", ")
            )),
            Some(r) if r.wires.len() > SKETCH3D_MOST => Some(format!(
                "it holds {}, more than the {SKETCH3D_MOST} curves and points a 3D sketch is given",
                holds.join(", ")
            )),
            // a second entry of its name: the features find their sketches by name
            Some(_) if self.labels.values().filter(|l| **l == name).count() > 1 => {
                Some(format!("another entry is named {name} too (it holds {})", holds.join(", ")))
            }
            Some(_) => None,
        };
        if let Some(why) = why {
            self.lose(
                "degraded",
                &name,
                format!("{name} is not carried over: {ASIDE}, and {why}"),
                "feature-aside",
            );
            return;
        }
        let r = read.expect("read above");
        let mut message = format!(
            "{name} is carried over as a 3D sketch with {}, each where the file has it; nothing holds them there",
            match holds.as_slice() {
                [most @ .., last] if !most.is_empty() => format!("{} and {last}", most.join(", ")),
                _ => holds.join(", "),
            }
        );
        if r.constraints > 0 {
            message.push_str(&format!(
                "; its {} not carried over",
                count(
                    r.constraints,
                    "constraint or dimension is",
                    "constraints and dimensions are"
                )
            ));
        }
        if !unread.is_empty() {
            message.push_str(&format!("; not carried over: {}", unread.join(", ")));
        }
        self.lose("degraded", &name, message, "sketch3d");
        self.sketches_3d.push(Sketch {
            name,
            plane: SketchPlane::Origin("XY"),
            frame: Frame {
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
            },
            items: Vec::new(),
            wires: r.wires,
            shown: self.m.sketch_shown(number),
        });
    }

    /// A client feature that holds sketches and work features and no feature (`Driven Length`
    /// of a frame member): the add-in's folder is not carried over, and the loss says where
    /// what it held went.
    fn group(&mut self, number: u32) {
        let m = self.m;
        let name = self.name_of(number, "Entry");
        let held = self
            .tree
            .get(&number)
            .map(|(_, kids)| kids.clone())
            .unwrap_or_default();
        let list = |names: &[String]| match names {
            [] => String::new(),
            [one] => one.clone(),
            [first @ .., last] => format!("{} and {last}", first.join(", ")),
        };
        let names = |of: &dyn Fn(u32) -> bool| -> Vec<String> {
            let kept = held.iter().filter(|&&h| of(h));
            kept.map(|&h| self.name_of(h, "Entry")).collect()
        };
        let is_sketch = |h: u32| m.type_of(h) == Some(n::SKETCH);
        let (all, sketches, work) = (
            names(&|_| true),
            names(&is_sketch),
            names(&|h| !is_sketch(h)),
        );
        // the parameters of the dimensions in its sketches
        let mut measured: Vec<String> = Vec::new();
        for &h in held.iter().filter(|&&h| is_sketch(h)) {
            let Some(Body::Sketch { entities, .. }) = m.get(h).map(|r| &r.body) else {
                continue;
            };
            for &e in entities {
                let parameter = match m.get(e).map(|r| &r.body) {
                    Some(Body::Constraint {
                        parameter,
                        parameter_is_ref: true,
                        ..
                    }) => *parameter,
                    _ => continue,
                };
                if let Some(Body::Parameter { name, .. }) = m.get(parameter).map(|r| &r.body) {
                    if !name.is_empty() && !measured.contains(name) {
                        measured.push(name.clone());
                    }
                }
            }
        }
        self.set_aside.insert(
            number,
            "it is a folder of an add-in and makes no geometry".into(),
        );
        let mut message = format!(
            "{name} is not carried over: it is a folder that an add-in made around {}, and it \
             makes no geometry",
            list(&all)
        );
        if !sketches.is_empty() {
            message.push_str(&format!(
                "; {} {} carried over as {} of {} own",
                list(&sketches),
                if sketches.len() == 1 { "is" } else { "are" },
                if sketches.len() == 1 {
                    "a sketch"
                } else {
                    "sketches"
                },
                if sketches.len() == 1 { "its" } else { "their" },
            ));
        }
        if !measured.is_empty() {
            message.push_str(&format!(
                "; the dimension{} {} in {} keep{} the value {} had",
                if measured.len() == 1 { "" } else { "s" },
                list(&measured),
                if sketches.len() == 1 { "it" } else { "them" },
                if measured.len() == 1 { "s" } else { "" },
                if measured.len() == 1 { "it" } else { "they" },
            ));
        }
        if !work.is_empty() && self.param_prefix.is_empty() {
            // (MAPPING.md "Work planes, axes and points")
            message.push_str(&format!(
                "; {} {} construction geometry fixed in place, where {} a work plane, axis or point",
                list(&work),
                if work.len() == 1 { "is" } else { "are" },
                if work.len() == 1 { "it is" } else { "they are" },
            ));
        } else if !work.is_empty() {
            message.push_str(&format!(
                "; {} {} not carried over",
                list(&work),
                if work.len() == 1 { "is" } else { "are" },
            ));
        }
        self.lose("degraded", &name, message, "feature-aside");
    }

    /// The kind of an entry that is not carried over, in words.
    fn kind_in_words(&self, number: u32) -> String {
        let class = self.tree.get(&number).map_or("", |(c, _)| c.as_str());
        let properties: Vec<&str> = match self.m.get(number).map(|r| &r.body) {
            Some(Body::Feature { properties }) => properties
                .iter()
                .map(|&p| self.m.type_of(p).unwrap_or(""))
                .collect(),
            _ => Vec::new(),
        };
        kinds::name(class, self.m.type_of(number).unwrap_or(""), &properties)
    }

    /// What a feature is, or `None` for a kind that is not carried over.
    fn kind_of(&self, f: &Record) -> Option<Kind> {
        let properties = match &f.body {
            Body::Mirror { .. } => return Some(Kind::Mirror),
            Body::Pattern { .. } => return Some(Kind::Pattern),
            Body::Feature { properties } => properties,
            _ => return None,
        };
        let at = |i: usize| {
            properties
                .get(i)
                .filter(|&&p| p != 0)
                .and_then(|&p| self.m.type_of(p))
        };
        let class = self.tree.get(&f.number).map(|(c, _)| c.as_str());
        if matches!(class, Some(n::CLASS_BASE | n::CLASS_DERIVED_BODY))
            && at(0) == Some(n::BODY)
            && at(1) == Some(n::BODY)
        {
            return Some(Kind::Body);
        }
        // a stitch that made a solid of its surfaces (one that left every solid as it was
        // only made a surface body)
        if class == Some(n::CLASS_STITCH)
            && self.one_body(properties, 1).is_some()
            && !self.m.index_of(f.number).is_some_and(|i| self.inert.contains(&i))
        {
            return Some(Kind::Body);
        }
        if class.is_some_and(kinds::is_spur_gear) {
            return Some(Kind::SpurGear);
        }
        if class.is_some_and(kinds::is_shaft_keyway) {
            return Some(Kind::ShaftKeyway);
        }
        if class.is_some_and(kinds::is_hub_keyway) {
            return Some(Kind::HubKeyway);
        }
        if class.is_some_and(kinds::is_pulley_flange) {
            return Some(Kind::PulleyFlange);
        }
        if class.is_some_and(kinds::is_belt_tooth) {
            return Some(Kind::BeltTooth);
        }
        if let Some(form) = class.and_then(kinds::shaft_cut) {
            return Some(Kind::ShaftCut(form));
        }
        if class.is_some_and(kinds::is_profile_cutout) {
            return Some(Kind::ProfileCutout);
        }
        if class.is_some_and(kinds::is_fold) {
            return Some(Kind::Fold);
        }
        if class.is_some_and(kinds::is_bend_part) {
            return Some(Kind::BendPart);
        }
        if class.is_some_and(kinds::is_bend_or_corner) && self.joining_arc(properties).is_some() {
            return Some(Kind::JoiningBend);
        }
        if let Some(open) = class.and_then(kinds::unfolds) {
            return Some(if open { Kind::Unfold } else { Kind::Refold });
        }
        if class.is_some_and(kinds::is_plate) {
            return Some(Kind::Plate);
        }
        if at(0) == Some(n::BODIES) && at(1) == Some(n::PLACEMENTS) {
            return Some(if class.is_some_and(kinds::is_scale) {
                Kind::Scale
            } else {
                Kind::Move
            });
        }
        if at(0) == Some(n::LOFT_SECTIONS) && at(1) == Some(n::OPERATION) {
            Some(Kind::Loft)
        } else if at(0) == Some(n::PATCH)
            && matches!(at(1), Some(n::PATH | n::MODEL_CURVES))
            && at(2) == Some(n::OPERATION)
            && at(4) == Some(n::EXTENT)
        {
            Some(Kind::Sweep)
        } else if at(0) == Some(n::OPERATION)
            && at(1) == Some(n::PATCH)
            && at(2) == Some(n::DIRECTION)
            && at(6) == Some(n::EXTENT)
        {
            Some(Kind::Extrude)
        } else if at(0) == Some(n::OPERATION)
            && at(1) == Some(n::PATCH)
            && at(2) == Some(n::DIRECTION)
            && at(5) == Some(n::PARAMETER)
            && at(6) == Some(n::PARAMETER)
            && at(13) == Some(n::TEXT)
        {
            Some(Kind::Emboss)
        } else if at(0) == Some(n::OPERATION)
            && at(1) == Some(n::PATCH)
            && at(2) == Some(n::AXIS)
            && at(3) == Some(n::EXTENT)
            && at(5) == Some(n::REVOLVE_SIDE)
        {
            Some(Kind::Revolve)
        } else if at(0) == Some(n::OPERATION)
            && at(1) == Some(n::PATCH)
            && at(2) == Some(n::AXIS)
            && at(5) == Some(n::COIL_KIND)
        {
            Some(Kind::Coil)
        } else if at(0) == Some(n::FILLET_SETS)
            || class.is_some_and(|c| {
                [n::CLASS_FACE_FILLET, n::CLASS_FULL_ROUND, n::CLASS_FILLET].contains(&c)
            })
                && at(10) == Some(n::FACE_FILLET_SIDES)
        {
            Some(Kind::Fillet)
        } else if at(0) == Some(n::EDGE_COLLECTION) && at(4) == Some(n::CHAMFER_KIND) {
            Some(Kind::Chamfer)
        } else if at(0) == Some(n::HOLE_KIND)
            && at(8) == Some(n::TRANSFORM)
            && at(9) == Some(n::EXTENT)
            && at(16) == Some(n::DIRECTION)
        {
            Some(Kind::Hole)
        } else if at(0) == Some(n::SHELL_SIDE)
            && at(1) == Some(n::FACE_COLLECTION)
            && at(3) == Some(n::PARAMETER)
        {
            Some(Kind::Shell)
        } else if at(0) == Some(n::FACE_COLLECTION)
            && at(1) == Some(n::BOOLEAN)
            && at(2) == Some(n::BOOLEAN)
            && at(3) == Some(n::SPLIT_BODY)
            && properties.len() == 4
        {
            Some(Kind::DeleteFaces)
        } else if at(0) == Some(n::FACE_COLLECTION)
            && at(1) == Some(n::MOVED_FACES)
            && at(8) == Some(n::SPLIT_BODY)
            && at(12) == Some(n::TRANSFORM)
        {
            Some(Kind::MoveFaces)
        } else if class == Some(n::CLASS_SIZE) && at(0) == Some(n::THICKNESS_SETS) {
            Some(Kind::OffsetFaces)
        } else if class == Some(n::CLASS_THICKEN) && properties.len() == 18 {
            Some(Kind::Thicken)
        } else if class == Some(n::CLASS_RIB) && at(0) == Some(n::PATCH) && at(1) == Some(n::PATCH) {
            Some(Kind::Rib)
        } else if class == Some(n::CLASS_COMBINE) && at(0) == Some(n::SPLIT_BODY) {
            Some(Kind::Combine)
        } else if at(0) == Some(n::SCULPT_TOOLS)
            && at(1) == Some(n::BOOLEAN)
            && at(2) == Some(n::SPLIT_BODY)
        {
            Some(Kind::Sculpt)
        } else if at(0) == Some(n::DIRECTION)
            && at(1) == Some(n::FACE_COLLECTION)
            && at(3) == Some(n::PARAMETER)
            && at(4) == Some(n::SPLIT_BODY)
            && at(5) == Some(n::NOTES)
        {
            // by its properties: older and converted files store it without a class
            Some(Kind::Draft)
        } else if at(0) == Some(n::SPLIT_KIND)
            && at(3) == Some(n::SPLIT_TOOL)
            && at(6) == Some(n::SPLIT_SIDE)
            && at(7) == Some(n::SPLIT_BODY)
        {
            // one that divides faces changes no solid and is not carried over
            match self.prop(properties, 0, n::SPLIT_KIND).map(|r| &r.body) {
                Some(Body::Enum { value: 1 | 3 }) => Some(Kind::Split),
                _ => None,
            }
        } else {
            None
        }
    }

    /// Whether the history kept with the stored solid proves that this entry left every solid
    /// of the part as it was: when it is lost, the body is still the one the file had. Not so
    /// what brings in a body of another part: its own edges are missing then.
    fn left_the_solids(&self, number: u32) -> bool {
        if self.kind_in_words(number) == "derived solid" {
            return false;
        }
        let index = self.m.index_of(number);
        index.is_some_and(|i| self.inert.contains(&i) || self.idle.contains_key(&i))
    }

    /// Notes what a lost entry means for the body the later ones work on.
    fn lost_entry(&mut self, number: u32) {
        if self.left_the_solids(number) {
            self.on_proof = true;
        } else {
            self.unfaithful = true;
        }
    }

    fn features(&mut self) {
        let m = self.m;
        for &number in m.failed.keys() {
            let feature = matches!(
                m.type_of(number),
                Some(
                    n::FEATURE
                        | n::MIRROR
                        | n::RECTANGULAR_PATTERN
                        | n::CIRCULAR_PATTERN
                        | n::SKETCH_PATTERN
                )
            );
            if feature {
                self.out.counts.unsupported += 1;
                self.unfaithful = true;
                let name = self.name_of(number, "Feature");
                self.out.unlisted.push(self.out.features.len());
                self.out.features.push(FeatureNote {
                    name: name.clone(),
                    kind: "other",
                    lost: Some("it could not be read".into()),
                    index: m.index_of(number),
                    solid: None,
                });
                self.lose(
                    "dropped",
                    &name,
                    format!("feature {name} could not be read and is not carried over"),
                    "feature-kind",
                );
            }
        }
        self.several_bodies = {
            let named: HashSet<u32> = m
                .records()
                .filter_map(|r| match &r.body {
                    Body::Feature { properties } => {
                        let mut bodies = self.bodies_named(properties).unwrap_or_default();
                        // (a body brought in whole stands beside those the features name)
                        if self.kind_of(r) == Some(Kind::Body) {
                            bodies.extend(
                                self.body_brought(properties)
                                    .filter(|&b| m.type_of(b) == Some(n::BODY)),
                            );
                        }
                        Some(bodies)
                    }
                    Body::DerivedSolid { body } => Some(vec![*body]),
                    _ => None,
                })
                .flatten()
                .collect();
            named.len() > 1
        };
        self.split_bodies = m
            .records()
            .filter(|r| self.kind_of(r) == Some(Kind::Split))
            .filter(|r| !r.index.is_some_and(|i| self.inert.contains(&i)))
            .filter_map(|r| match &r.body {
                Body::Feature { properties } if self.splits_solid(properties) => {
                    self.split_body(properties)
                }
                _ => None,
            })
            .collect();
        // a pattern or mirror of a whole solid names it too, and so does a feature that moves or scales it
        // or moves, offsets or drafts faces of it, or combines it with others
        for r in m.records() {
            let named = match &r.body {
                Body::Pattern { features, tail, .. } | Body::Mirror { features, tail, .. }
                    if features.is_empty() =>
                {
                    tail
                }
                Body::Feature { properties }
                    if matches!(
                        self.kind_of(r),
                        Some(Kind::Move | Kind::Scale | Kind::OffsetFaces | Kind::Thicken | Kind::Rib | Kind::Fold | Kind::BendPart)
                    ) =>
                {
                    properties
                }
                Body::Feature { properties } if self.kind_of(r) == Some(Kind::MoveFaces) => {
                    self.split_bodies.extend(self.one_body(properties, 8));
                    continue;
                }
                Body::Feature { properties }
                    if self.kind_of(r) == Some(Kind::Extrude) && self.across_bends(properties) =>
                {
                    properties
                }
                Body::Feature { properties }
                    if self.kind_of(r) == Some(Kind::Plate)
                        && self.flange_of(properties).is_some() =>
                {
                    properties
                }
                Body::Feature { properties } if self.kind_of(r) == Some(Kind::Draft) => {
                    self.split_bodies.extend(self.one_body(properties, 4));
                    continue;
                }
                Body::Feature { properties }
                    if self.kind_of(r) == Some(Kind::DeleteFaces)
                        && matches!(
                            self.prop(properties, 1, n::BOOLEAN).map(|r| &r.body),
                            Some(Body::Boolean { value: false })
                        ) =>
                {
                    self.split_bodies.extend(self.one_body(properties, 3));
                    continue;
                }
                Body::Feature { properties } if self.kind_of(r) == Some(Kind::Sculpt) => {
                    self.split_bodies.extend(self.one_body(properties, 2));
                    let name = self.name_of(r.number, "Feature");
                    for (surface, _) in self.sculpted_with(properties).unwrap_or_default() {
                        self.sculpt_tools.entry(surface).or_insert_with(|| name.clone());
                    }
                    continue;
                }
                Body::Feature { properties } if self.kind_of(r) == Some(Kind::Combine) => {
                    self.split_bodies.extend(self.one_body(properties, 0));
                    properties
                }
                _ => continue,
            };
            let named = self.bodies_named(named).unwrap_or_default();
            self.split_bodies.extend(named);
        }
        let (history, listed) = self.history();
        let order: Vec<u32> = history.iter().map(Entry::number).collect();
        self.find_wraps(&order);
        for (place, entry) in history.into_iter().enumerate() {
            if place >= listed {
                self.out.unlisted.push(self.out.features.len());
            }
            // the bodies this entry is the first to name
            let unseen = match entry {
                Entry::Feature(n)
                | Entry::Aside(n, _)
                | Entry::Group(n)
                | Entry::Sketch3d(n)
                | Entry::Unknown(n) => self.see_bodies(n),
            };
            let number = match entry {
                Entry::Feature(number) => number,
                Entry::Aside(number, why) => {
                    self.aside(number, why);
                    continue;
                }
                Entry::Group(number) => {
                    self.group(number);
                    continue;
                }
                Entry::Sketch3d(number) => {
                    self.sketch_3d(number);
                    continue;
                }
                Entry::Unknown(number) => {
                    let name = self.name_of(number, "Entry");
                    let kind = self.kind_in_words(number);
                    if m.type_of(number) == Some(n::DERIVED_ASSEMBLY) {
                        self.derived_assembly(number, &order[place + 1..], &name);
                        continue;
                    }
                    self.out.counts.unsupported += 1;
                    self.lose(
                        "dropped",
                        &name,
                        format!("{name} is of a kind that is not carried over ({kind})"),
                        "feature-kind",
                    );
                    self.out.features.push(FeatureNote {
                        name,
                        kind: "other",
                        lost: Some(format!("its kind ({kind}) is not carried over")),
                        index: m.index_of(number),
                        solid: None,
                    });
                    self.lost_entry(number);
                    continue;
                }
            };
            // a node that could not be read was reported above
            let Some(f) = m.records().find(|r| r.number == number) else {
                continue;
            };
            let name = self.name_of(f.number, "Feature");
            if let Some(flange) = self.made_with_a_flange(f) {
                self.set_aside.insert(f.number, "a flange makes it".to_string());
                self.lose(
                    "degraded",
                    &name,
                    format!("{name} is no step of its own: the flange {flange} makes it"),
                    "feature-aside",
                );
                continue;
            }
            let Some(kind) = self.kind_of(f) else {
                // a surface changes no solid; what is done with it is the Sculpt's
                if let Some(user) = self.brings_a_tool(f) {
                    self.aside(f.number, &format!("it brings in the surface that {user} uses"));
                    continue;
                }
                let kind = self.kind_in_words(f.number);
                self.out.counts.unsupported += 1;
                self.lose(
                    "dropped",
                    &name,
                    format!("feature {name} is of a kind that is not carried over ({kind})"),
                    "feature-kind",
                );
                self.out.features.push(FeatureNote {
                    name,
                    kind: "other",
                    lost: Some(format!("its kind ({kind}) is not carried over")),
                    index: m.index_of(f.number),
                    solid: None,
                });
                self.lost_entry(f.number);
                continue;
            };
            if kind == Kind::Body {
                // a second feature on a body that is in the part already changes nothing
                let index = match &f.body {
                    Body::Feature { properties } => {
                        self.body_brought(properties).and_then(|body| m.index_of(body))
                    }
                    _ => None,
                };
                if let Some(first) = index.and_then(|i| self.brought.get(&i)) {
                    let why = format!(
                        "it stands for a body that {first} has brought in already, and \
                         changes nothing in it"
                    );
                    self.aside(f.number, &why);
                    continue;
                }
            }
            let kind_name = match kind {
                Kind::Extrude => "extrude",
                Kind::Revolve => "revolve",
                Kind::Coil => "coil",
                Kind::Emboss => "emboss",
                Kind::Plate => "plate",
                Kind::Fold => "fold",
                Kind::BendPart => "bend part",
                Kind::JoiningBend => "bend",
                Kind::Unfold => "unfold",
                Kind::Refold => "refold",
                Kind::Fillet => "fillet",
                Kind::Chamfer => "chamfer",
                Kind::Mirror => "mirror",
                Kind::Hole => "hole",
                Kind::Pattern => "pattern",
                Kind::Body => "import",
                Kind::Shell => "shell",
                Kind::Sweep => "sweep",
                Kind::Loft => "loft",
                Kind::Split => "split",
                Kind::SpurGear => "spur gear",
                Kind::ShaftKeyway => "shaft keyway",
                Kind::HubKeyway => "hub keyway",
                Kind::PulleyFlange => "pulley flange",
                Kind::ProfileCutout => "profile cutout",
                Kind::BeltTooth => "belt tooth",
                Kind::ShaftCut(_) => "cut of the shaft generator",
                Kind::Move => "move",
                Kind::Scale => "scale",
                Kind::DeleteFaces => "delete face",
                Kind::MoveFaces => "move face",
                Kind::OffsetFaces => "direct edit, size",
                Kind::Thicken => "thicken",
                Kind::Rib => "rib",
                Kind::Combine => "combine",
                Kind::Sculpt => "sculpt",
                Kind::Draft => "face draft",
            };
            self.out.features.push(FeatureNote {
                name: name.clone(),
                kind: kind_name,
                lost: None,
                index: m.index_of(f.number),
                solid: None,
            });
            let (mark, lost) = (self.out.steps.len(), self.out.losses.len());
            let named_before = self.body_names.clone();
            self.current = Some(f.number);
            self.drilling = matches!(kind, Kind::Hole);
            let mut result = match (kind, &f.body) {
                (Kind::Extrude, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.profiled(f.number, properties, &name, Kind::Extrude)
                }
                (Kind::Revolve, Body::Feature { properties }) => {
                    self.out.counts.revolve += 1;
                    self.profiled(f.number, properties, &name, Kind::Revolve)
                }
                (Kind::Emboss, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.profiled(f.number, properties, &name, Kind::Emboss)
                }
                (Kind::Plate, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.profiled(f.number, properties, &name, Kind::Plate)
                }
                (Kind::Fold, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.fold(f.number, properties, &name)
                }
                (Kind::BendPart, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.bend_part(f.number, properties, &name)
                }
                (Kind::JoiningBend, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.joining_bend(f.number, properties, &name)
                }
                (Kind::Unfold, Body::Feature { properties }) => {
                    self.unfold_all(f.number, properties, &name)
                }
                (Kind::Refold, Body::Feature { properties }) => {
                    self.refold_all(f.number, properties, &name)
                }
                (Kind::Coil, Body::Feature { properties }) => {
                    self.out.counts.coil += 1;
                    self.profiled(f.number, properties, &name, Kind::Coil)
                }
                (Kind::Fillet, Body::Feature { properties }) => {
                    self.out.counts.fillet += 1;
                    self.fillet(f.number, properties, &name)
                }
                (Kind::Chamfer, Body::Feature { properties }) => {
                    self.out.counts.chamfer += 1;
                    self.chamfer(f.number, properties, &name)
                }
                (Kind::Hole, Body::Feature { properties }) => {
                    self.out.counts.hole += 1;
                    self.hole(f.number, properties, &name)
                }
                (Kind::Body, Body::Feature { properties }) => {
                    self.out.counts.import += 1;
                    self.brought_in(f.number, properties, &name)
                }
                (Kind::Shell, Body::Feature { properties }) => {
                    self.out.counts.shell += 1;
                    self.shell(f.number, properties, &name)
                }
                (Kind::Sweep, Body::Feature { properties }) => {
                    self.out.counts.sweep += 1;
                    self.sweep(f.number, properties, &name)
                }
                (Kind::Loft, Body::Feature { properties }) => {
                    self.out.counts.loft += 1;
                    self.loft(f.number, properties, &name)
                }
                (Kind::Split, Body::Feature { properties }) => {
                    self.out.counts.split += 1;
                    self.split(f.number, properties, &name)
                }
                (Kind::SpurGear, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.spur_gear(f.number, properties, &name)
                }
                (kind @ (Kind::ShaftKeyway | Kind::HubKeyway), Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.keyway(f.number, properties, &name, kind)
                }
                (Kind::BeltTooth, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.belt_tooth(f.number, properties, &name)
                }
                (Kind::ShaftCut(form), Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.shaft_cut(f.number, properties, &name, form)
                }
                (Kind::ProfileCutout, Body::Feature { properties }) => {
                    self.out.counts.extrude += 1;
                    self.profile_cutout(f.number, properties, &name)
                }
                (Kind::PulleyFlange, Body::Feature { properties }) => {
                    self.out.counts.revolve += 1;
                    self.pulley_flange(f.number, properties, &name)
                }
                (Kind::Move, Body::Feature { properties }) => {
                    self.out.counts.moved += 1;
                    self.place_bodies(f.number, properties, &name, Kind::Move)
                }
                (Kind::Scale, Body::Feature { properties }) => {
                    self.out.counts.scaled += 1;
                    self.place_bodies(f.number, properties, &name, Kind::Scale)
                }
                (Kind::DeleteFaces, Body::Feature { properties }) => {
                    self.out.counts.deleted += 1;
                    self.delete_faces(f.number, properties, &name)
                }
                (Kind::MoveFaces, Body::Feature { properties }) => {
                    self.out.counts.moved_faces += 1;
                    self.move_faces(f.number, properties, &name)
                }
                (Kind::OffsetFaces, Body::Feature { properties }) => {
                    self.out.counts.offset_faces += 1;
                    self.offset_faces(f.number, properties, &name, None)
                }
                (Kind::Thicken, Body::Feature { properties }) => {
                    self.out.counts.thicken += 1;
                    self.thicken(f.number, properties, &name)
                }
                (Kind::Rib, Body::Feature { properties }) => {
                    self.out.counts.rib += 1;
                    self.rib(f.number, properties, &name)
                }
                (Kind::Draft, Body::Feature { properties }) => {
                    self.out.counts.draft += 1;
                    self.draft_faces(f.number, properties, &name)
                }
                (Kind::Combine, Body::Feature { properties }) => {
                    self.out.counts.combine += 1;
                    self.combine(f.number, properties, &name)
                }
                (Kind::Sculpt, Body::Feature { properties }) => {
                    self.out.counts.sculpt += 1;
                    self.sculpt(f.number, properties, &name)
                }
                (
                    _,
                    Body::Mirror {
                        features,
                        plane,
                        tail,
                    },
                ) => {
                    self.out.counts.mirror += 1;
                    self.mirror(f.number, features, *plane, tail, &name)
                }
                (
                    _,
                    Body::Pattern {
                        features,
                        head,
                        tail,
                    },
                ) => {
                    self.out.counts.pattern += 1;
                    if f.type_id == n::SKETCH_PATTERN {
                        self.sketch_pattern(f.number, features, head, tail, &name)
                    } else {
                        let circular = f.type_id == n::CIRCULAR_PATTERN;
                        self.pattern(f.number, circular, features, head, tail, &name)
                    }
                }
                _ => Ok(()),
            };
            if result.is_ok() && matches!(f.body, Body::Mirror { .. } | Body::Pattern { .. }) {
                result = self.repeat_unfolded(mark, &name);
            }
            // tried all the same: its sketches are placed where the feature stands
            if let (Ok(()), Some(why)) = (&result, f.index.and_then(|i| self.idle.get(&i))) {
                result = Err(why.clone());
                self.worked_on.retain(|_, by| *by != f.number);
            }
            if result.is_ok() {
                let names = self.out.steps[mark..]
                    .iter()
                    .filter_map(|s| match s {
                        Step::Sketch(_) => None,
                        Step::Extrude(x) => Some(x.name.clone()),
                        Step::Revolve(x) => Some(x.name.clone()),
                        Step::Coil(x) => Some(x.name.clone()),
                        Step::Fillet(x) => Some(x.name.clone()),
                        Step::Chamfer(x) => Some(x.name.clone()),
                        Step::Mirror(x) => Some(x.name.clone()),
                        Step::Hole(x) => Some(x.name.clone()),
                        Step::Pattern(x) => Some(x.name.clone()),
                        Step::Import(x) => Some(x.name.clone()),
                        Step::Shell(x) => Some(x.name.clone()),
                        Step::Sweep(x) => Some(x.name.clone()),
                        Step::Loft(x) => Some(x.name.clone()),
                        Step::Split(x) => Some(x.name.clone()),
                        Step::Remove(x) => Some(x.name.clone()),
                        Step::Move(x) => Some(x.name.clone()),
                        Step::Scale(x) => Some(x.name.clone()),
                        Step::DeleteFaces(x) => Some(x.name.clone()),
                        Step::MoveFace(x) => Some(x.name.clone()),
                        Step::OffsetFaces(x) => Some(x.name.clone()),
                        Step::CopyFaces(x) => Some(x.name.clone()),
                        Step::Thicken(x) => Some(x.name.clone()),
                        Step::Rib(x) => Some(x.name.clone()),
                        Step::Combine(x) => Some(x.name.clone()),
                        Step::Draft(x) => Some(x.name.clone()),
                        Step::Sheet(_) | Step::Unfold(_) => None,
                        Step::Flange(x) => Some(x.name.clone()),
                        Step::Fold(x) => Some(x.name.clone()),
                        Step::Emboss(x) => Some(x.name.clone()),
                        Step::Contour(x) => Some(x.name.clone()),
                    })
                    .collect();
                self.made.insert(f.number, names);
                if let Body::Feature { properties } = &f.body {
                    if kind == Kind::Body {
                        self.name_brought(properties, &name);
                    }
                    self.bodies_of(f.number, properties, mark, &name, &unseen);
                }
            }
            if let Err(reason) = result {
                // roll the feature back, but keep sketches that were made on its behalf
                let keep = self.out.steps[mark..]
                    .iter()
                    .take_while(|s| matches!(s, Step::Sketch(_)))
                    .count();
                self.out.steps.truncate(mark + keep);
                let kept: Vec<Loss> = self.out.losses[lost..]
                    .iter()
                    .filter(|l| {
                        keep > 0
                            && !matches!(
                                l.code,
                                "edge-name"
                                    | "edge-kind"
                                    | "mirror-source"
                                    | "pattern-source"
                                    | "extrude-extent"
                            )
                    })
                    .cloned()
                    .collect();
                self.out.losses.truncate(lost);
                self.out.losses.extend(kept);
                self.built.retain(|(number, _)| *number != f.number);
                self.names_back(&named_before);
                // a surface leaves the body as it was, and so does what the file's own history
                // proves to have changed no solid
                if self.makes_a_surface(f) {
                    self.out.surface_lost = true;
                } else {
                    self.lost_entry(f.number);
                }
                if let Some(note) = self.out.features.last_mut() {
                    note.lost = Some(reason.clone());
                }
                self.lose(
                    "dropped",
                    &name,
                    format!("feature {name} is not carried over: {reason}"),
                    "feature-error",
                );
            }
        }
        self.current = None;
        self.drilling = false;
    }

    /// The bodies have the names of `before` again, for a feature that is taken back: a mirror
    /// that puts its image in the place of a solid gave the body the image's name. A body named
    /// since keeps its name.
    fn names_back(&mut self, before: &HashMap<u32, String>) {
        for (body, name) in before {
            self.body_names.insert(*body, name.clone());
        }
    }

    /// The body nodes a feature names in its list of bodies (the first such list among its
    /// properties), when it has one that can be read.
    fn bodies_named(&self, properties: &[u32]) -> Option<Vec<u32>> {
        properties
            .iter()
            .find_map(|&p| match &self.m.get_as(p, n::BODIES)?.body {
                Body::Bodies { bodies } => Some(
                    bodies
                        .iter()
                        .copied()
                        .filter(|&b| self.m.type_of(b) == Some(n::BODY))
                        .collect(),
                ),
                _ => None,
            })
            .or_else(|| Some(vec![self.plate_body(properties).or_else(|| self.fold_body(properties))?]))
    }

    /// Marks the bodies the feature at `number` names in its list, and the body nodes among
    /// its properties (a body it brings in), as seen; gives those of its list that no
    /// feature before it named or brought in.
    fn see_bodies(&mut self, number: u32) -> Vec<u32> {
        let Some(Body::Feature { properties }) = self.m.get(number).map(|r| &r.body) else {
            return Vec::new();
        };
        let named = self.bodies_named(properties).unwrap_or_default();
        let unseen: Vec<u32> = named
            .iter()
            .copied()
            .filter(|b| !self.bodies_seen.contains(b))
            .collect();
        self.bodies_seen.extend(named);
        let brought = properties
            .iter()
            .copied()
            .filter(|&p| p != 0 && self.m.type_of(p) == Some(n::BODY));
        self.bodies_seen.extend(brought);
        unseen
    }

    /// In a part whose features name more than one body: the body the feature's steps
    /// (those from `mark` on) make, or the bodies they work on, as the feature's list of
    /// bodies says (MAPPING.md "Several bodies"). A feature that makes a new body gives it
    /// its name. A join that names a body no feature before it named (`unseen`) makes that
    /// body: it becomes a new body. A cut, join, intersect or hole names the bodies it works
    /// on when a step before it made each of them under a name; else it works on every body
    /// it reaches, which is said (`feature-bodies`).
    fn bodies_of(
        &mut self,
        number: u32,
        properties: &[u32],
        mark: usize,
        name: &str,
        unseen: &[u32],
    ) {
        if self.joined_all(number) && self.as_join(number, mark) {
            return;
        }
        if !self.several_bodies {
            self.name_for_split(number, properties, mark);
            return;
        }
        let Some(named) = self.bodies_named(properties) else {
            return;
        };
        if named.is_empty() {
            return;
        }
        // (step name, its operation; a hole cuts)
        let operations = |steps: &[Step]| -> Vec<(String, Operation)> {
            steps
                .iter()
                .filter_map(|s| match s {
                    Step::Extrude(x) => Some((x.name.clone(), x.operation)),
                    Step::Revolve(x) => Some((x.name.clone(), x.operation)),
                    Step::Coil(x) => Some((x.name.clone(), x.operation)),
                    Step::Sweep(x) => Some((x.name.clone(), x.operation)),
                    Step::Loft(x) => Some((x.name.clone(), x.operation)),
                    Step::Thicken(x) => Some((x.name.clone(), x.operation)),
                    Step::Contour(x) => Some((x.name.clone(), Operation::New)),
                    Step::Hole(x) => Some((x.name.clone(), Operation::Cut)),
                    _ => None,
                })
                .collect()
        };
        // a profile of several regions can make a body in several pieces; SolidCraft makes
        // each piece a body of its own (`NAME`, `NAME (2)`, ...), and how many is not known
        // (the outer loops of the file's profile that overlap or share a stretch of edge are
        // one piece, whatever regions of the sketch they are made of)
        let one_loop = self
            .built
            .iter()
            .rev()
            .find(|(n, _)| *n == number)
            .is_some_and(|(_, b)| connected(&b.outer));
        let one_piece = one_loop
            || self.out.steps[mark..].iter().all(|s| match s {
                Step::Extrude(x) => x.profiles.len() == 1,
                Step::Revolve(x) => x.profiles.len() == 1,
                Step::Coil(_) => true,
                Step::Sweep(x) => x.profiles.len() == 1,
                _ => true,
            });
        let mut steps = operations(&self.out.steps[mark..]);
        if steps.is_empty() {
            return;
        }
        if let ([(_, Operation::Join)], [body]) = (&steps[..], &named[..]) {
            if unseen.contains(body) {
                self.as_new_body(number, mark);
                steps = operations(&self.out.steps[mark..]);
            }
        }
        if steps.iter().any(|(_, o)| *o == Operation::New) {
            // one step that makes the one body the feature names
            if let ([(step, _)], [body]) = (&steps[..], &named[..]) {
                if !self.body_names.contains_key(body) && !self.bodies_made.contains(body) {
                    self.bodies_made.insert(*body);
                    let wanted = match self.labels.get(body) {
                        Some(label) if !label.trim().is_empty() => label.clone(),
                        _ => format!("Solid{}", self.body_names_used.len() + 1),
                    };
                    let mut given = wanted.clone();
                    let mut k = 2;
                    while !self.body_names_used.insert(given.clone()) {
                        given = format!("{wanted} ({k})");
                        k += 1;
                    }
                    if one_piece {
                        self.body_names.insert(*body, given.clone());
                    } else if let Some(pieces) = self.pieces_added(number).filter(|&n| n > 1) {
                        // the names SolidCraft gives them
                        let all: Vec<String> = std::iter::once(given.clone())
                            .chain((2..=pieces).map(|k| format!("{given} ({k})")))
                            .collect();
                        if all[1..].iter().all(|n| !self.body_names_used.contains(n)) {
                            self.body_names_used.extend(all[1..].iter().cloned());
                            self.body_pieces.insert(*body, all);
                        }
                    }
                    self.out.bodies.entry(step.clone()).or_default().makes = Some(given);
                }
            }
            return;
        }
        // copies of a cut can leave the part's only body in loose pieces, of which the name
        // stands for one: a join right after them takes them all, as there is no other body
        let copied = self.out.steps[..mark]
            .iter()
            .rev()
            .find(|s| !matches!(s, Step::Sketch(_)))
            .is_some_and(|s| matches!(s, Step::Pattern(_) | Step::Mirror(_)));
        let only = matches!(named[..], [body] if self.bodies_seen.iter().all(|&b| b == body));
        let joins = steps.iter().all(|(_, o)| *o == Operation::Join);
        if copied && only && joins {
            self.worked_on.extend(named.iter().map(|&b| (b, number)));
            return;
        }
        if let [body] = named[..] {
            let joins = steps.iter().all(|(_, o)| *o == Operation::Join);
            if let Some(pieces) = self.pieces_of(body, number, joins) {
                for (step, _) in &steps {
                    self.out.bodies.entry(step.clone()).or_default().works_on = pieces.clone();
                }
                return;
            }
        }
        match self.names_known(&named) {
            Some(names) => {
                for (step, _) in &steps {
                    self.out.bodies.entry(step.clone()).or_default().works_on = names.clone();
                }
                // a join that makes one body of several leaves it the name of the first it names
                // here, whichever of them a later feature names; a cut leaves each its own
                if named.len() > 1 && !steps.iter().all(|(_, o)| *o == Operation::Cut) {
                    let one = joins && self.made_one(number, named.len());
                    for b in &named {
                        if one {
                            self.body_names.insert(*b, names[0].clone());
                        } else {
                            self.body_names.remove(b);
                        }
                    }
                } else {
                    self.worked_on.extend(named.iter().map(|&b| (b, number)));
                }
            }
            None if joins && steps.len() == 1 && one_piece && self.touched_nothing(number) => {
                self.as_new_body(number, mark);
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} touches in the part none of the bodies there are and adds a \
                         piece to one that has no name here; it now makes a body of its own"
                    ),
                    "feature-bodies",
                );
            }
            None => self.lose(
                "degraded",
                name,
                format!(
                    "{name} works in the part on {} alone; that is not carried over (a body it \
                     names is not made by a feature that gives it a name here, may be in \
                     several pieces, or was joined from several): it works on every body it \
                     reaches",
                    if named.len() == 1 {
                        "one of the bodies".to_string()
                    } else {
                        format!("{} of the bodies", named.len())
                    }
                ),
                "feature-bodies",
            ),
        }
    }

    /// Makes the steps written from `mark` on make bodies of their own.
    fn as_new_body(&mut self, number: u32, mark: usize) {
        for s in &mut self.out.steps[mark..] {
            match s {
                Step::Extrude(x) => x.operation = Operation::New,
                Step::Revolve(x) => x.operation = Operation::New,
                Step::Coil(x) => x.operation = Operation::New,
                Step::Sweep(x) => x.operation = Operation::New,
                Step::Loft(x) => x.operation = Operation::New,
                Step::Thicken(x) => x.operation = Operation::New,
                _ => {}
            }
        }
        if let Some((_, b)) = self.built.iter_mut().rev().find(|(n, _)| *n == number) {
            b.operation = Some(Operation::New);
        }
    }

    /// Makes the one step written from `mark` on, which makes a new body, a join with every
    /// body it touches; `false` when there is no such step.
    fn as_join(&mut self, number: u32, mark: usize) -> bool {
        let mut made: Vec<&mut Operation> = self.out.steps[mark..]
            .iter_mut()
            .filter_map(|step| match step {
                Step::Extrude(x) => Some(&mut x.operation),
                Step::Revolve(x) => Some(&mut x.operation),
                Step::Coil(x) => Some(&mut x.operation),
                Step::Sweep(x) => Some(&mut x.operation),
                Step::Loft(x) => Some(&mut x.operation),
                _ => None,
            })
            .collect();
        let [operation] = &mut made[..] else {
            return false;
        };
        if **operation != Operation::New {
            return false;
        }
        **operation = Operation::Join;
        if let Some((_, b)) = self.built.iter_mut().rev().find(|(n, _)| *n == number) {
            b.operation = Some(Operation::Join);
        }
        true
    }

    /// Whether the step of the feature at `number` left one piece of the several there were,
    /// as the stored solid's history shows: a new body would have added to them.
    fn joined_all(&self, number: u32) -> bool {
        let Some(index) = self.m.get(number).and_then(|r| r.index) else {
            return false;
        };
        let pieces = |solids: &[Solid]| solids.iter().map(loose_pieces).sum::<usize>();
        (self.around)(index).is_ok_and(|a| {
            a.left_out.is_empty() && pieces(&a.before) > 1 && pieces(&a.after) == 1
        })
    }

    /// Whether the join at `number`, whose profile is one piece, touched none of the bodies
    /// there were: the stored solid's history then has one piece more after its step.
    fn touched_nothing(&self, number: u32) -> bool {
        let Some(index) = self.m.get(number).and_then(|r| r.index) else {
            return false;
        };
        let pieces = |solids: &[Solid]| solids.iter().map(loose_pieces).sum::<usize>();
        (self.around)(index).is_ok_and(|a| {
            a.left_out.is_empty()
                && !a.before.is_empty()
                && pieces(&a.after) == pieces(&a.before) + 1
        })
    }

    /// The names here of the pieces of `body`, which was made in several, for the feature at
    /// `number` that works on it: known while the stored solid's history shows a body in that
    /// many pieces before the feature's step. A step that changes how many there are ends it;
    /// a join that makes one piece of them leaves the first name for all of it, as SolidCraft
    /// keeps the name of the first body a join names.
    fn pieces_of(&mut self, body: u32, number: u32, joins: bool) -> Option<Vec<String>> {
        let pieces = self.body_pieces.remove(&body)?;
        let index = self.m.get(number)?.index?;
        let around = (self.around)(index).ok()?;
        let count =
            |solids: &[Solid], n: usize| solids.iter().filter(|s| s.solids.len() == n).count();
        let (before, after) = (
            count(&around.before, pieces.len()),
            count(&around.after, pieces.len()),
        );
        if before == 0 {
            return None;
        }
        if after == before {
            self.body_pieces.insert(body, pieces.clone());
        } else if joins
            && after + 1 == before
            && count(&around.after, 1) == count(&around.before, 1) + 1
        {
            self.body_names.insert(body, pieces[0].clone());
            self.worked_on.insert(body, number);
        }
        Some(pieces)
    }

    /// Whether the step of the join at `number` made one body in one piece of `n` bodies, as
    /// the stored solid's history shows.
    fn made_one(&self, number: u32, n: usize) -> bool {
        let Some(index) = self.m.get(number).and_then(|r| r.index) else {
            return false;
        };
        let pieces = |solids: &[Solid]| solids.iter().map(loose_pieces).sum::<usize>();
        (self.around)(index).is_ok_and(|a| {
            a.left_out.is_empty() && pieces(&a.after) + n == pieces(&a.before) + 1
        })
    }

    /// The names of `bodies` here; none when one of them has none that stands for all of it.
    fn names_known(&mut self, bodies: &[u32]) -> Option<Vec<String>> {
        // a cut that divided a body, or a join or copy whose piece did not touch it, left it in
        // pieces that SolidCraft makes bodies of their own: the name then stands for one only
        for b in bodies {
            if let Some(step) = self.worked_on.remove(b) {
                if self.pieces_added(step).is_some_and(|n| n > 0) {
                    self.body_names.remove(b);
                }
            }
        }
        bodies
            .iter()
            .map(|b| self.body_names.get(b).cloned())
            .collect()
    }

    /// A mirror or pattern (`name`) that copies a step making a new body together with steps
    /// limited to named bodies: SolidCraft makes the copy of the new piece a body of its own,
    /// and the copies of the limited steps leave it alone (`Lifting frame.ipt` `Mirror1`: two
    /// bodies where the file has one). Those steps then work on every body they reach, as
    /// without the names, which is said (`feature-bodies`).
    fn copies_named(&mut self, number: u32, name: &str, sources: &[String]) {
        let elsewhere = self.copied_elsewhere(number, sources);
        let new = |s: &Step| match s {
            Step::Extrude(x) => sources.contains(&x.name) && x.operation == Operation::New,
            Step::Revolve(x) => sources.contains(&x.name) && x.operation == Operation::New,
            Step::Coil(x) => sources.contains(&x.name) && x.operation == Operation::New,
            Step::Sweep(x) => sources.contains(&x.name) && x.operation == Operation::New,
            Step::Loft(x) => sources.contains(&x.name) && x.operation == Operation::New,
            Step::Contour(x) => sources.contains(&x.name),
            _ => false,
        };
        if !self.out.steps.iter().any(new) && !elsewhere {
            return;
        }
        for source in sources {
            let Some(b) = self.out.bodies.get_mut(source) else {
                continue;
            };
            if b.works_on.is_empty() {
                continue;
            }
            b.works_on.clear();
            self.lose(
                "degraded",
                source,
                format!(
                    "{source} works in the part on some of the bodies alone; that is not carried \
                     over because {name} copies it {}: it works on every body it reaches",
                    if elsewhere {
                        "onto another body"
                    } else {
                        "together with a new body"
                    }
                ),
                "feature-bodies",
            );
        }
    }

    /// Whether the mirror or pattern at `number` changed only bodies that none of its
    /// `sources` changed, as the steps of the stored solid's history show.
    fn copied_elsewhere(&self, number: u32, sources: &[String]) -> bool {
        let mut limited = self
            .built
            .iter()
            .filter(|(_, b)| sources.contains(&b.name))
            .filter(|(_, b)| self.out.bodies.get(&b.name).is_some_and(|b| !b.works_on.is_empty()))
            .peekable();
        if limited.peek().is_none() {
            return false;
        }
        let changed = |number: u32| -> Option<(usize, HashSet<usize>)> {
            let (before, after) = match (self.around)(self.m.get(number)?.index?) {
                Ok(a) if a.left_out.is_empty() => (a.before, a.after),
                Ok(_) => return None,
                Err(_) => self.between(number)?,
            };
            if before.len() != after.len() {
                return None;
            }
            let other = (0..after.len()).filter(|&i| before[i].faces.len() != after[i].faces.len());
            Some((after.len(), other.collect()))
        };
        let Some((n, copies)) = changed(number).filter(|(n, c)| *n > 1 && !c.is_empty()) else {
            return false;
        };
        limited.all(|(source, _)| {
            changed(*source)
                .is_some_and(|(m, own)| m == n && !own.is_empty() && own.is_disjoint(&copies))
        })
    }

    /// A mirror or pattern that copies the step making the only body there is so far: in the
    /// file the copies are pieces of that body, joined where they touch it; SolidCraft replays
    /// a `new` step as a new body for each copy. The step is then written as a join, which
    /// makes the body while there is none and whose copies join it (MAPPING.md "Mirror", *The
    /// copy of the step that makes the body*). Not when another step made, brought in or
    /// divided a body since: a copy could then join that one too.
    fn copies_join(&mut self, sources: &[String]) {
        fn operation(s: &Step) -> Option<(&String, Operation)> {
            match s {
                Step::Extrude(x) => Some((&x.name, x.operation)),
                Step::Revolve(x) => Some((&x.name, x.operation)),
                Step::Coil(x) => Some((&x.name, x.operation)),
                Step::Sweep(x) => Some((&x.name, x.operation)),
                Step::Loft(x) => Some((&x.name, x.operation)),
                Step::Thicken(x) => Some((&x.name, x.operation)),
                _ => None,
            }
        }
        // the steps that add or make a body, or leave one in pieces
        let mut solids = self.out.steps.iter().enumerate().filter(|(_, s)| {
            matches!(s, Step::Import(_) | Step::Split(_))
                || operation(s).is_some_and(|(_, o)| matches!(o, Operation::New | Operation::Join))
        });
        let Some((first, step)) = solids.next() else {
            return;
        };
        if !operation(step).is_some_and(|(name, o)| o == Operation::New && sources.contains(name)) {
            return;
        }
        if solids.any(|(_, s)| !operation(s).is_some_and(|(_, o)| o == Operation::Join)) {
            return;
        }
        match &mut self.out.steps[first] {
            Step::Extrude(x) => x.operation = Operation::Join,
            Step::Revolve(x) => x.operation = Operation::Join,
            Step::Coil(x) => x.operation = Operation::Join,
            Step::Sweep(x) => x.operation = Operation::Join,
            Step::Loft(x) => x.operation = Operation::Join,
            _ => {}
        }
    }

    /// How many more pieces the bodies are in just after the step of the feature at `number`
    /// than just before it, as the history kept with the stored solid shows (0 when not more);
    /// none when that cannot be read.
    fn pieces_added(&self, number: u32) -> Option<usize> {
        let index = self.m.get(number).and_then(|r| r.index)?;
        let pieces = |solids: &[Solid]| solids.iter().map(loose_pieces).sum::<usize>();
        match (self.around)(index) {
            Ok(a) if a.left_out.is_empty() => {
                Some((pieces(&a.after) + self.used_up(number)).saturating_sub(pieces(&a.before)))
            }
            _ => None,
        }
    }

    /// How many bodies the feature at `number` takes away: the tools of a Combine that does
    /// not keep them.
    fn used_up(&self, number: u32) -> usize {
        let Some(r) = self.m.get(number) else {
            return 0;
        };
        match &r.body {
            Body::Feature { properties } if self.kind_of(r) == Some(Kind::Combine) => {
                match self.prop(properties, 3, n::BOOLEAN).map(|r| &r.body) {
                    Some(Body::Boolean { value: true }) => 0,
                    _ => self.bodies_named(properties).map_or(0, |b| b.len()),
                }
            }
            _ => 0,
        }
    }

    /// The bodies that the list of bodies `0e6870ae` at the place `i` names.
    fn bodies_at(&self, properties: &[u32], i: usize) -> Vec<u32> {
        match self.prop(properties, i, n::BODIES).map(|r| &r.body) {
            Some(Body::Bodies { bodies }) => bodies.clone(),
            _ => Vec::new(),
        }
    }

    /// Is this a split of a solid at a plane or along curves of a sketch, one that trims it or
    /// divides it into two bodies (FORMAT.md "Split": kind 1 or 3, tool 1 or 2)?
    fn splits_solid(&self, properties: &[u32]) -> bool {
        let value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        matches!(value(0, n::SPLIT_KIND), Some(1 | 3))
            && matches!(value(3, n::SPLIT_TOOL), Some(1 | 2))
    }

    /// The body a split works on (FORMAT.md "Split", property 7).
    fn split_body(&self, properties: &[u32]) -> Option<u32> {
        self.one_body(properties, 7)
    }

    /// The one body that the list of bodies at the place `i` names.
    fn one_body(&self, properties: &[u32], i: usize) -> Option<u32> {
        match &self.prop(properties, i, n::SPLIT_BODY)?.body {
            Body::Bodies { bodies } => match bodies[..] {
                [one] if self.m.type_of(one) == Some(n::BODY) => Some(one),
                _ => None,
            },
            _ => None,
        }
    }

    /// The node of the body a feature brings in whole: property 1, for a stitch the one body
    /// of the list there.
    fn body_brought(&self, properties: &[u32]) -> Option<u32> {
        self.one_body(properties, 1)
            .or_else(|| properties.get(1).copied())
    }

    /// A body that the feature `name` brought in whole, when a split that is carried over
    /// works on it: SolidCraft has it under the feature's name (MAPPING.md "Split").
    fn name_brought(&mut self, properties: &[u32], name: &str) {
        let Some(body) = self.body_brought(properties) else {
            return;
        };
        if self.split_bodies.contains(&body) {
            self.name_body(body, name);
        }
    }

    /// The body that the import `name` makes has the import's name.
    fn name_body(&mut self, body: u32, name: &str) {
        if !self.bodies_made.insert(body) {
            return;
        }
        if self.body_names_used.insert(name.to_string()) {
            self.body_names.insert(body, name.to_string());
            self.out.bodies.entry(name.to_string()).or_default().makes = Some(name.to_string());
        }
    }

    /// In a part whose features name one body: when a split that is carried over works on
    /// that body, the step (from `mark` on) that makes it gives it its name, the label of
    /// the body node (MAPPING.md "Split"). Only a body made in one piece is then known by
    /// that name (`body_names`), as in a part of several bodies.
    fn name_for_split(&mut self, number: u32, properties: &[u32], mark: usize) {
        if self.split_bodies.is_empty() {
            return;
        }
        let made: Vec<(String, bool)> = self.out.steps[mark..]
            .iter()
            .filter_map(|s| match s {
                Step::Extrude(x) if x.operation == Operation::New => {
                    Some((x.name.clone(), x.profiles.len() == 1))
                }
                Step::Revolve(x) if x.operation == Operation::New => {
                    Some((x.name.clone(), x.profiles.len() == 1))
                }
                Step::Sweep(x) if x.operation == Operation::New => {
                    Some((x.name.clone(), x.profiles.len() == 1))
                }
                Step::Loft(x) if x.operation == Operation::New => Some((x.name.clone(), true)),
                Step::Thicken(x) if x.operation == Operation::New => Some((x.name.clone(), true)),
                Step::Coil(x) if x.operation == Operation::New => Some((x.name.clone(), true)),
                Step::Contour(x) => Some((x.name.clone(), true)),
                _ => None,
            })
            .collect();
        let [(step, one_profile)] = &made[..] else {
            return;
        };
        // the body the feature names; where its list cannot be read, the first body made
        // is the one body of the part
        let body = match self.bodies_named(properties).as_deref() {
            Some([one]) => *one,
            Some(_) => return,
            None if self.bodies_made.is_empty() && self.split_bodies.len() == 1 => {
                match self.split_bodies.iter().next() {
                    Some(&one) => one,
                    None => return,
                }
            }
            None => return,
        };
        if !self.split_bodies.contains(&body) || !self.bodies_made.insert(body) {
            return;
        }
        let wanted = match self.labels.get(&body) {
            Some(label) if !label.trim().is_empty() => label.clone(),
            _ => "Solid1".to_string(),
        };
        if !self.body_names_used.insert(wanted.clone()) {
            return;
        }
        let one_loop = self
            .built
            .iter()
            .rev()
            .find(|(n, _)| *n == number)
            .is_some_and(|(_, b)| connected(&b.outer));
        if one_loop || *one_profile {
            self.body_names.insert(body, wanted.clone());
        }
        self.out.bodies.entry(step.clone()).or_default().makes = Some(wanted);
    }

    /// A split that trims a solid at a plane: what lies on one side of the plane is cut off
    /// and removed (FORMAT.md "Split", MAPPING.md "Split"). Every other split that changes a
    /// solid is lost by name, with the kind it is of.
    fn split(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        let two = match value(0, n::SPLIT_KIND) {
            Some(1) => false,
            Some(3) => true,
            _ => return Err("what it does could not be read".into()),
        };
        let does = if two {
            "divides a solid into two bodies"
        } else {
            "trims a solid"
        };
        if self
            .m
            .index_of(number)
            .is_some_and(|i| self.inert.contains(&i))
        {
            return Err(format!(
                "it {does}, and in the file its tool cut nothing off the solid"
            ));
        }
        let curves = value(3, n::SPLIT_TOOL) == Some(1);
        match value(3, n::SPLIT_TOOL) {
            Some(1 | 2) => {}
            Some(3) => {
                return Err(format!(
                    "it {does} at a surface body, and surfaces are not carried over"
                ))
            }
            _ => {
                return Err(format!(
                    "it {does} with a tool of a kind that is not understood"
                ))
            }
        }
        let (origin, normal) = if curves {
            ([0.0; 3], [0.0, 0.0, 1.0])
        } else {
            let Some(Body::Plane {
                origin,
                dir_u,
                dir_v,
            }) = self.prop(properties, 5, n::PLANE).map(|r| &r.body)
            else {
                return Err("the plane it splits at could not be read".into());
            };
            (mul(*origin, 10.0), unit(cross(*dir_u, *dir_v))?)
        };
        // of two bodies the first is the one on the side the normal points to
        let made = match two {
            false => None,
            true => match self.bodies_at(properties, 9)[..] {
                [first, second] => Some((first, second)),
                _ => return Err("the two bodies it makes could not be read".into()),
            },
        };
        let front = match self.prop(properties, 6, n::SPLIT_SIDE).map(|r| &r.body) {
            _ if two => true,
            Some(Body::Boolean { value }) => *value,
            _ => return Err("the side it removes could not be read".into()),
        };
        let Some(on) = self.split_body(properties) else {
            return Err("the body it works on could not be read".into());
        };
        if self.body.is_none() {
            return Err("there is no body to split yet".into());
        }
        let Some(body) = self.body_names.get(&on).cloned() else {
            return Err(
                "the body it works on has no name here that SolidCraft knows it by: the \
                        feature that made it is not carried over or made it in several pieces, or \
                        it was joined from several bodies"
                    .into(),
            );
        };
        let along = match curves {
            true => Some(self.split_curves(number, properties, made)?),
            false => None,
        };
        if let Some((first, second)) = made {
            let wanted = match self.labels.get(&second) {
                Some(label) if !label.trim().is_empty() => label.clone(),
                _ => format!("{body} ({name})"),
            };
            let mut piece = wanted.clone();
            let mut k = 2;
            while !self.body_names_used.insert(piece.clone()) {
                piece = format!("{wanted} ({k})");
                k += 1;
            }
            // each piece is known by its name from here on, the divided body no more
            self.body_names.remove(&on);
            self.body_names.insert(first, body.clone());
            self.body_names.insert(second, piece.clone());
            self.bodies_made.extend([first, second]);
            let keeps = match along {
                Some(_) => None,
                None => self.split_keeps(number, made, origin, normal).map(vec3),
            };
            self.out.steps.push(Step::Split(Split {
                name: name.to_string(),
                body,
                origin: vec3(origin),
                normal: vec3(normal),
                piece,
                along,
                keeps,
            }));
            self.built.push((number, Built::new(name, Kind::Split)));
            return Ok(());
        }
        // the piece on the side the normal points to keeps the body's name: the side that stays
        let keep = if front { normal } else { mul(normal, -1.0) };
        let piece = format!("{name} (removed)");
        let remove = format!("{name}_2");
        let keeps = match along {
            Some(_) => None,
            None => self.split_keeps(number, None, origin, keep).map(vec3),
        };
        self.out.steps.push(Step::Split(Split {
            name: name.to_string(),
            body,
            origin: vec3(origin),
            normal: vec3(keep),
            piece: piece.clone(),
            along,
            keeps,
        }));
        self.out.steps.push(Step::Remove(Remove {
            name: remove.clone(),
            bodies: vec![piece],
            split: name.to_string(),
        }));
        let mut built = Built::new(name, Kind::Split);
        built.more.push(remove);
        self.built.push((number, built));
        Ok(())
    }

    /// The corners of the piece of a split that keeps the body's name, and those of the other
    /// piece where the file has it, as the stored solid's own history has them (mm). `made`:
    /// the two bodies it makes; none for a trim, where the corners are those of the solid
    /// before it that the solid after it still has. The third: whether the corners are known
    /// to be of the body the split cuts: a trim's are those of the one solid after it that has
    /// a corner the solids before it lack; with none or several such solids they are those of
    /// all of them, known only when the part has one solid.
    fn split_corners(&self, number: u32, made: Option<(u32, u32)>) -> R<(Vec<V3>, Vec<V3>, bool)> {
        let index = |n: u32| self.m.index_of(n).ok_or("it could not be read");
        match made {
            Some((first, second)) => {
                let points = |body: u32| -> R<Vec<V3>> { Ok((self.as_made)(index(body)?, None)?.points) };
                Ok((points(first)?, points(second)?, true))
            }
            None => {
                let around = (self.around)(index(number)?)?;
                let before: Vec<V3> = around.before.iter().flat_map(|s| s.points.clone()).collect();
                let there = |p: &V3| before.iter().any(|q| near(*p, *q, 1e-5));
                let cut: Vec<&Solid> = around.after.iter().filter(|s| !s.points.iter().all(there)).collect();
                let known = cut.len() == 1 || around.after.len() == 1;
                let of: Vec<&Solid> = if cut.is_empty() { around.after.iter().collect() } else { cut };
                let stays = of.iter().flat_map(|s| s.points.iter().copied()).filter(there).collect();
                Ok((stays, Vec::new(), known))
            }
        }
    }

    /// A corner of the piece that keeps the body's name at a split by a plane, the one
    /// farthest from the plane on the side `normal` points to (MAPPING.md "Split"); none when
    /// the stored solid's history does not give one of the body the split cuts.
    fn split_keeps(&self, number: u32, made: Option<(u32, u32)>, origin: V3, normal: V3) -> Option<V3> {
        let (stays, other, known) = self.split_corners(number, made).ok()?;
        stays
            .into_iter()
            .filter(|_| known)
            .filter(|p| !other.iter().any(|q| near(*p, *q, 1e-5)))
            .map(|p| (dot(sub(p, origin), normal), p))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _)| *d > 1e-3)
            .map(|(_, p)| p)
    }

    /// The curves of a sketch a split divides its body along, and a point on the piece that
    /// keeps the body's name (MAPPING.md "Split"): a corner that stays, the one farthest from
    /// the curves and from the tangents they go on along. `made`: the two bodies it makes; none
    /// for a trim, where the corner is one of the solid before it and of the solid after it.
    fn split_curves(
        &mut self,
        number: u32,
        properties: &[u32],
        made: Option<(u32, u32)>,
    ) -> R<Along> {
        let path = match self.prop(properties, 4, n::PATCH).map(|r| &r.body) {
            Some(Body::Patch { paths }) if paths.len() == 1 => paths[0],
            _ => return Err("the curves it splits along could not be read".into()),
        };
        let bound = self.m.records().find_map(|r| match &r.body {
            Body::Bound {
                loops,
                sketch,
                patch,
                ..
            } if r.type_id == n::PATH_BOUND && *patch == path && loops.len() == 1 => {
                Some((*sketch, loops[0]))
            }
            _ => None,
        });
        let (sketch, chain) = bound.ok_or("the curves it splits along were not found")?;
        let Some(Body::Loop { items, .. }) = self.m.get_as(chain, n::LOOP).map(|r| &r.body) else {
            return Err("the curves it splits along could not be read".into());
        };
        let slot = self.need_sketch(sketch)?;
        let ps = &self.sketches[slot];
        let (pieces, _) = self.profile_loop(ps, items, &mut HashMap::new(), "chain")?;
        let curves = self.whole_curves(ps, items, &pieces, "chain")?;
        let frame = ps.frame();

        let (stays, other, _) = self.split_corners(number, made)?;
        let drawn: Vec<V2> = pieces
            .iter()
            .flat_map(|p| (0..=16).map(|k| p.at(f64::from(k) / 16.0)))
            .collect();
        let off = |p: &V3| {
            let q = frame.local(*p);
            split_distance(&drawn, [q[0], q[1]])
        };
        let keeps = stays
            .into_iter()
            .filter(|p| !other.iter().any(|q| near(*p, *q, 1e-5)))
            .map(|p| (off(&p), p))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _)| *d > 1e-3)
            .ok_or("which side of its curves stays could not be told")?
            .1;
        Ok(Along::Curves {
            sketch: self.sketches[slot].name.clone(),
            curves,
            keeps: vec3(keeps),
        })
    }

    /// A feature that brings in a finished body (from an imported file, or derived from
    /// another part): the body as it was when it came in becomes an import of its own
    /// (MAPPING.md "Imported and derived bodies").
    fn brought_in(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let index = self
            .body_brought(properties)
            .and_then(|body| self.m.index_of(body))
            .ok_or("its body could not be read")?;
        let stitched = self.one_body(properties, 1);
        if let Some(body) = stitched {
            // (see_bodies does not mark this one: the list it stands in is another)
            if !self.bodies_seen.insert(body) {
                return Err("it closes a body that is in the part already".into());
            }
        }
        let solid = (self.as_made)(index, None)?;
        let step = crate::step::write(&solid, name);
        if stitched.is_some() {
            stitch_can_be_checked(step.len())?;
        }
        self.brought.insert(index, name.to_string());
        if let (true, [_], Some(body)) = (
            self.several_bodies,
            &solid.solids[..],
            self.body_brought(properties),
        ) {
            self.name_body(body, name);
        }
        let k = self.out.counts.import;
        self.out.steps.push(Step::Import(Import {
            name: name.to_string(),
            file: format!("imported/{k}.step"),
            step,
        }));
        for p in solid.reach() {
            self.grow(p);
        }
        self.lose(
            "degraded",
            name,
            if stitched.is_some() {
                format!(
                    "{name} stitches surfaces to a solid; it is carried over as that finished \
                     solid, as the file stores it, without the surfaces"
                )
            } else {
                format!(
                    "{name} brings in a finished body; it is carried over as that body, as the \
                     file stores it, without the link to where it came from"
                )
            },
            "body-import",
        );
        self.built.push((number, Built::new(name, Kind::Body)));
        Ok(())
    }

    /// An assembly the part is derived from (MAPPING.md "Imported and derived bodies"): each
    /// body its solids went into, as it was before the first of the features `later` in the
    /// history. The bodies that are no stored solid (surfaces) are counted in the loss.
    fn derived_assembly(&mut self, number: u32, later: &[u32], name: &str) {
        let m = self.m;
        // the solids stand below the parts and sub-assemblies they are from
        let (mut bodies, mut seen) = (Vec::new(), HashSet::from([number]));
        let mut open = vec![number];
        while let Some(e) = open.pop() {
            if let Some(Body::DerivedSolid { body }) = m.get(e).map(|r| &r.body) {
                if !bodies.contains(body) {
                    bodies.push(*body);
                }
            }
            let below = self.tree.get(&e).map_or(&[][..], |(_, kids)| kids);
            open.extend(below.iter().rev().filter(|&&k| seen.insert(k)));
        }
        // a derived surface comes in with the assembly
        let later: Vec<u32> = later
            .iter()
            .filter(|&&f| self.kind_in_words(f) != kinds::DERIVED_SURFACE)
            .filter_map(|&f| m.index_of(f))
            .collect();
        let mut solids: Vec<(u32, Solid)> = Vec::new();
        let mut without = Err("the solids it brought in could not be read".to_string());
        for &body in &bodies {
            let one = match m.index_of(body) {
                _ if self.bodies_seen.contains(&body) => {
                    Err("it adds to a body that features before it made".into())
                }
                Some(index) => (self.as_made)(index, Some(&later)),
                None => Err("its body could not be read".into()),
            };
            match one {
                Ok(solid) => solids.push((body, solid)),
                Err(reason) => without = Err(reason),
            }
        }
        let left_out = bodies.len() - solids.len();
        let solids: R<Vec<(u32, Solid)>> = match solids.is_empty() {
            true => without,
            false => Ok(solids),
        };
        let index = m.index_of(number);
        let lost = match solids {
            Ok(solids) => {
                let mut names = Vec::new();
                for (k, (body, solid)) in solids.into_iter().enumerate() {
                    let step = match k {
                        0 => name.to_string(),
                        _ => format!("{name}_{}", k + 1),
                    };
                    self.out.counts.import += 1;
                    self.out.steps.push(Step::Import(Import {
                        name: step.clone(),
                        file: format!("imported/{}.step", self.out.counts.import),
                        step: crate::step::write(&solid, &step),
                    }));
                    for p in solid.reach() {
                        self.grow(p);
                    }
                    if self.several_bodies || self.split_bodies.contains(&body) {
                        self.name_body(body, &step);
                    }
                    names.push(step);
                }
                self.bodies_seen.extend(&bodies);
                self.made.insert(number, names);
                self.built.push((number, Built::new(name, Kind::Body)));
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} brings in the parts of an assembly; they are carried over as \
                         the finished bodies the file stores, without the link to the assembly{}",
                        match left_out {
                            0 => String::new(),
                            n => format!(
                                "; {n} of the bodies it names are no solids the file stores"
                            ),
                        }
                    ),
                    "body-import",
                );
                None
            }
            Err(reason) => {
                self.out.counts.unsupported += 1;
                self.unfaithful = true;
                self.lose(
                    "dropped",
                    name,
                    format!("derived assembly {name} is not carried over: {reason}"),
                    "feature-error",
                );
                Some(reason)
            }
        };
        self.out.features.push(FeatureNote {
            name: name.to_string(),
            kind: if lost.is_none() { "import" } else { "other" },
            lost,
            index,
            solid: None,
        });
    }

    /// A shell (MAPPING.md "Shell"): the body hollowed out to a wall, open where the faces
    /// it names were. Those faces are picked on the body the file had just before the shell.
    fn shell(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let outside = match self.prop(properties, 0, n::SHELL_SIDE).map(|r| &r.body) {
            Some(Body::Enum { value: 0 }) => false,
            Some(Body::Enum { value: 1 }) => true,
            Some(Body::Enum { value }) => {
                return Err(format!(
                    "the side its wall is put on (kind {value}) is not understood"
                ))
            }
            _ => return Err("the side its wall is put on could not be read".into()),
        };
        let wall = properties.get(3).copied().unwrap_or(0);
        let (Some(thickness), Some(value)) = (
            self.parameter(wall).map(String::from),
            self.parameter_value(wall),
        ) else {
            return Err("it has no thickness parameter".into());
        };
        if value.is_nan() || value <= 0.0 {
            return Err(format!("its thickness {thickness} is not above 0"));
        }
        if properties.get(2).is_some_and(|&p| p != 0) {
            match self.prop(properties, 2, n::THICKNESS_SETS).map(|r| &r.body) {
                Some(Body::ThicknessSets { sets }) if sets.is_empty() => {}
                Some(Body::ThicknessSets { sets }) => {
                    return Err(format!(
                        "{} of its sets of faces have a thickness of their own, and \
                         SolidCraft's shell has one thickness for all faces",
                        sets.len()
                    ))
                }
                _ => return Err("its faces with a thickness of their own could not be read".into()),
            }
        }
        let Some(Body::FaceCollection { items }) = self
            .prop(properties, 1, n::FACE_COLLECTION)
            .map(|r| &r.body)
        else {
            return Err("the faces it removes could not be read".into());
        };
        if self.body.is_none() {
            return Err("there is no body to hollow out yet".into());
        }
        let mut faces: Vec<V3> = Vec::new();
        if !items.is_empty() {
            if self.unfaithful {
                return Err(
                    "an earlier feature is not carried over, so the faces it removes \
                            cannot be picked on the body"
                        .into(),
                );
            }
            let index = m
                .get(number)
                .and_then(|r| r.index)
                .ok_or("it could not be read")?;
            let bodies = (self.before_shell)(index).map_err(|why| {
                format!("the body it hollows out cannot be read from the file ({why})")
            })?;
            faces = self.removed_faces(&self.face_ids(items, "removes")?, &bodies)?;
        }
        if outside {
            // the wall stands on the outside: the body grows by it on every side at most
            if let Some([low, high]) = self.body {
                let t = value * 10.0;
                self.grow([low[0] - t, low[1] - t, low[2] - t]);
                self.grow([high[0] + t, high[1] + t, high[2] + t]);
            }
        }
        self.opened.extend(faces.iter().copied());
        self.out.steps.push(Step::Shell(Shell {
            name: name.to_string(),
            faces,
            thickness,
            outside,
        }));
        self.built.push((number, Built::new(name, Kind::Shell)));
        Ok(())
    }

    /// The face ids of the items of a face collection; `does` is what the feature does to them.
    fn face_ids(&self, items: &[u32], does: &str) -> R<Vec<u32>> {
        let mut all = Vec::new();
        for &item in items {
            match self.m.get_as(item, n::FACE_ITEM).map(|r| &r.body) {
                Some(Body::FaceItem { ids }) if !ids.is_empty() => all.extend(ids),
                Some(Body::FaceItem { .. }) => {
                    return Err(format!("a face it {does} has lost its name in the file"))
                }
                _ => return Err(format!("a face it {does} could not be read")),
            }
        }
        Ok(all)
    }

    /// A point on each of the faces with these ids, on the bodies the file had just before the
    /// feature that removes them.
    fn removed_faces(&self, ids: &[u32], bodies: &[Solid]) -> R<Vec<V3>> {
        let found = named_faces(ids, bodies, "removes")?;
        Ok(found.into_iter().map(|(_, _, p)| p).collect())
    }

    /// Faces of a body moved or turned in their place, the faces beside them drawn along: Move
    /// Face, and the direct edits Move and Rotate of faces (MAPPING.md "Moved faces"). The
    /// stored motion says where each goes; SolidCraft moves one face at a time.
    fn move_faces(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let Some(Body::FaceCollection { items }) = self
            .prop(properties, 0, n::FACE_COLLECTION)
            .map(|r| &r.body)
        else {
            return Err("the faces it moves could not be read".into());
        };
        let Some(Body::Transform { matrix }) =
            self.prop(properties, 12, n::TRANSFORM).map(|r| &r.body)
        else {
            return Err("the matrix it moves the faces by could not be read".into());
        };
        let mut matrix = *matrix;
        // the parameters typed for the shift
        let (mut by, mut straight) = ([0; 3], false);
        if properties.get(2).is_some_and(|&p| p != 0) {
            // along a direction by a distance: the matrix is that of no motion
            let along = self.prop(properties, 2, n::DIRECTION).map(|r| &r.body);
            let against = self.prop(properties, 4, n::BOOLEAN).map(|r| &r.body);
            let distance = properties.get(3).and_then(|&p| self.parameter_value(p));
            let (
                Some(Body::Direction { along }),
                Some(Body::Boolean { value: against }),
                Some(distance),
            ) = (along, against, distance)
            else {
                return Err(
                    "the direction and the distance it moves the faces by could not be read"
                        .into(),
                );
            };
            let (turned, shift) = placing::parts(&matrix);
            if placing::axis_and_angle(&turned).is_some() || shift.iter().any(|v| num(*v) != 0.0) {
                return Err("it moves the faces by a distance and by a matrix as well".into());
            }
            let way = if *against { -distance } else { distance };
            for (row, along) in matrix.iter_mut().zip(along) {
                row[3] = way * along;
            }
            by[0] = properties[3];
        } else {
            match m.placed_by(properties[12]) {
                Some(Placed::Move { by: typed }) => by = typed,
                Some(Placed::Drag { by: typed }) => (by, straight) = (typed, true),
                _ => {}
            }
        }
        if self.body.is_none() {
            return Err("there is no body to move faces of yet".into());
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it moves cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let ids = self.face_ids(items, "moves")?;
        if ids.is_empty() {
            return Err("it names no face".into());
        }
        let index = m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around).as_ref().map_err(|why| {
            format!("the body it moves faces of cannot be read from the file ({why})")
        })?;
        let found = named_faces(&ids, &around.before, "moves")?;
        let on = self
            .one_body(properties, 8)
            .ok_or("the body it moves faces of could not be read")?;
        let body = match self.names_known(&[on]).as_deref() {
            Some([body]) => body.clone(),
            _ => {
                return Err(
                    "the body it moves faces of has no name here that SolidCraft knows it by: \
                     the feature that made it is not carried over or made it in several \
                     pieces, or it was joined from several bodies"
                        .into(),
                )
            }
        };
        let borders: Vec<_> = found
            .iter()
            .map(|(solid, face, _)| crate::pick::borders(solid, face))
            .collect();
        let faces: Vec<FaceToMove> = found
            .iter()
            .zip(&borders)
            .map(|((solid, face, p), b)| (*p, &solid.surfaces[face.surface], &b[..]))
            .collect();
        let flat = std::array::from_fn(|i| matrix[i / 4][i % 4]);
        let steps = face_motions(&faces, &flat)
            .ok_or("its matrix mirrors or distorts the faces")?;
        if steps.is_empty() {
            return Err("it leaves each of its faces where it is".into());
        }
        let given = by.map(|p: u32| self.parameter_value(p).unwrap_or(f64::NAN) * 10.0);
        let several = steps.len() > 1;
        let (mut linked, mut chamfered) = (true, false);
        let mut names = Vec::new();
        for (k, step) in steps.into_iter().enumerate() {
            let name = if several {
                format!("{name} ({})", k + 1)
            } else {
                name.to_string()
            };
            names.push(name.clone());
            self.out.steps.push(match step {
                FaceStep::Move(moved) => {
                    let amounts = placing::moved_by(moved.translate, given, straight);
                    linked &= moved.angle == 0.0;
                    let translate = amounts.map(|a| {
                        let (text, typed) = self.typed(a, &by, " mm");
                        linked &= typed || matches!(a, Amount::Number(v) if num(v) == 0.0);
                        text
                    });
                    Step::MoveFace(MoveFace {
                        name,
                        body: body.clone(),
                        moved,
                        translate,
                    })
                }
                FaceStep::Chamfer {
                    edges,
                    distance,
                    second,
                } => {
                    chamfered = true;
                    Step::Chamfer(Chamfer {
                        name,
                        edges,
                        distance: format!("{} mm", text(distance)),
                        distance2: second.map(|v| format!("{} mm", text(v))),
                        angle: None,
                        flip: false,
                        tangent_chain: true,
                        unsure: None,
                    })
                }
            });
        }
        // where they were there is no face any more
        self.opened.extend(found.iter().map(|(_, _, p)| *p));
        for p in around.after.iter().flat_map(|solid| &solid.points) {
            self.grow(*p);
        }
        let mut names = names.into_iter();
        let mut built = Built::new(&names.next().unwrap_or_default(), Kind::MoveFaces);
        built.more.extend(names);
        self.built.push((number, built));
        if chamfered {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} takes a chamfer along with its face: here the face is moved past \
                     the chamfer, which removes it, and to its place, and the chamfer is made \
                     there again"
                ),
                "chamfers-made-again",
            );
        } else if several {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} moves several faces at once: here it is one feature for each face \
                     it changes"
                ),
                "faces-one-by-one",
            );
        }
        if !linked {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} places the faces where the file does, by numbers: the parameters \
                     typed for it do not change them here"
                ),
                "placement-numbers",
            );
        }
        Ok(())
    }

    /// `Combine`: bodies joined to the first, cut from it or intersected with it (FORMAT.md
    /// "Combine", MAPPING.md "Combine").
    fn combine(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let operation = match self.prop(properties, 2, n::OPERATION).map(|r| &r.body) {
            Some(Body::Enum { value: 2 }) => Operation::Cut,
            Some(Body::Enum { value: 3 }) => Operation::Join,
            Some(Body::Enum { value: 4 }) => Operation::Intersect,
            _ => return Err("what it does with the bodies could not be read".into()),
        };
        let keep_tools = match self.prop(properties, 3, n::BOOLEAN).map(|r| &r.body) {
            Some(&Body::Boolean { value }) => value,
            _ => return Err("whether it keeps the bodies it uses could not be read".into()),
        };
        let unread = "the bodies it combines could not be read";
        let target = self.one_body(properties, 0).ok_or(unread)?;
        let tools = self
            .bodies_named(properties)
            .filter(|t| !t.is_empty() && !t.contains(&target))
            .ok_or(unread)?;
        // a tool in several pieces is that many bodies here, all joined or cut
        let mut names = self.names_known(&[target]);
        for tool in &tools {
            let known = self.names_known(&[*tool]).or_else(|| match operation {
                Operation::Join | Operation::Cut => self.pieces_of(*tool, number, false),
                _ => None,
            });
            names = names.zip(known).map(|(n, k)| [n, k].concat());
        }
        let Some(names) = names else {
            return Err(
                "a body it combines has no name here that SolidCraft knows it by: the feature \
                 that made it is not carried over or made it in several pieces, or it was \
                 joined from several bodies"
                    .into(),
            );
        };
        if !keep_tools {
            for tool in &tools {
                self.body_names.remove(tool);
                self.body_pieces.remove(tool);
            }
        }
        // what a join leaves is one body, also in pieces apart
        if operation != Operation::Join {
            self.worked_on.insert(target, number);
        }
        self.out.steps.push(Step::Combine(Combine {
            name: name.to_string(),
            target: names[0].clone(),
            tools: names[1..].to_vec(),
            operation,
            keep_tools,
        }));
        self.built.push((number, Built::new(name, Kind::Combine)));
        Ok(())
    }

    /// The surfaces a Sculpt works with, each with the number of its side.
    fn sculpted_with(&self, properties: &[u32]) -> Option<Vec<(u32, u32)>> {
        let Body::SculptTools { tools } = &self.prop(properties, 0, n::SCULPT_TOOLS)?.body else {
            return None;
        };
        tools
            .iter()
            .map(|&tool| match self.m.get_as(tool, n::SCULPT_TOOL)?.body {
                Body::SculptTool { surface, side } => {
                    match self.m.get_as(side, n::SCULPT_SIDE)?.body {
                        Body::Enum { value } => Some((surface, value)),
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect()
    }

    /// The Sculpt that uses the surface which the feature `f`, a `Surface`, brings in.
    fn brings_a_tool(&self, f: &Record) -> Option<String> {
        let (class, _) = self.tree.get(&f.number)?;
        match &f.body {
            Body::Feature { properties } if kinds::is_surface(class) => {
                self.sculpt_tools.get(properties.get(1)?).cloned()
            }
            _ => None,
        }
    }

    /// `Sculpt` with one surface: a closed one is brought in as a body and cut from the solid
    /// or intersected with it, at a plane the solid is trimmed (FORMAT.md "Sculpt", MAPPING.md
    /// "Sculpt").
    fn sculpt(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        if m.index_of(number).is_some_and(|i| self.inert.contains(&i)) {
            return Err("in the file its surface took nothing off the solid".into());
        }
        match self.prop(properties, 1, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value: false }) => {}
            Some(Body::Boolean { value: true }) => {
                return Err("it does something else than taking off what lies on one side of \
                            its surface"
                    .into())
            }
            _ => return Err("what it does could not be read".into()),
        }
        let tools = self
            .sculpted_with(properties)
            .ok_or("the surfaces it uses could not be read")?;
        let [(surface, side)] = tools[..] else {
            return Err(format!(
                "it uses {} surfaces together; only one with a single surface is carried over",
                tools.len()
            ));
        };
        let keeps_behind = match side {
            1 => true,
            2 => false,
            _ => return Err(format!("the side it takes off (kind {side}) is not understood")),
        };
        if m.type_of(surface) != Some(n::BODY) {
            return Err("it works with a work plane or a surface of a kind that is not read".into());
        }
        let index = m
            .index_of(surface)
            .ok_or("the surface it uses could not be read")?;
        let on = self
            .one_body(properties, 2)
            .ok_or("the body it works on could not be read")?;
        if self.body.is_none() {
            return Err("there is no body to sculpt yet".into());
        }
        let (solid, closed) = (self.surface_made)(index)?;
        let mut tool = sculpt::tool(&solid, closed)?;
        if tool == Tool::Open {
            // as it is now, cut to the size it has, not as it came in
            let now = (self.surface_now)(index).unwrap_or(solid.clone());
            if pieces(&now) > 1 {
                return Err("the surface it uses is in several pieces".into());
            }
            let keeps = self
                .solid
                .and_then(|end| sculpt::stays(&now, end, keeps_behind))
                .ok_or("which piece stays at the surface it uses could not be told")?;
            tool = Tool::Cuts {
                surface: Box::new(now),
                keeps,
            };
        }
        let Some(target) = self.names_known(&[on]).and_then(|mut n| n.pop()) else {
            return Err(
                "the body it works on has no name here that SolidCraft knows it by: the \
                 feature that made it is not carried over or made it in several pieces, or it \
                 was joined from several bodies"
                    .into(),
            );
        };
        self.worked_on.insert(on, number);
        let mut built = Built::new(name, Kind::Sculpt);
        match tool {
            Tool::Plane { origin, front } => {
                let piece = format!("{name} (removed)");
                let remove = format!("{name}_2");
                let normal = if keeps_behind { mul(front, -1.0) } else { front };
                let keeps = self.split_keeps(number, None, origin, normal).map(vec3);
                self.out.steps.push(Step::Split(Split {
                    name: name.to_string(),
                    body: target,
                    origin: vec3(origin),
                    normal: vec3(normal),
                    piece: piece.clone(),
                    along: None,
                    keeps,
                }));
                self.out.steps.push(Step::Remove(Remove {
                    name: remove.clone(),
                    bodies: vec![piece],
                    split: name.to_string(),
                }));
                built.more.push(remove);
            }
            Tool::Open => return Err("the surface it uses is open".into()),
            Tool::Cuts { surface, keeps } => {
                let mut tool = format!("{name} (tool)");
                while !self.body_names_used.insert(tool.clone()) {
                    tool.push_str(" (tool)");
                }
                let piece = format!("{name} (removed)");
                let remove = format!("{name}_2");
                // (counted first, as every import is: the number is the name of its file)
                self.out.counts.import += 1;
                let k = self.out.counts.import;
                self.out.steps.push(Step::Import(Import {
                    name: tool.clone(),
                    file: format!("imported/{k}.step"),
                    step: crate::step::write_open(&surface, &tool),
                }));
                self.out.steps.push(Step::Split(Split {
                    name: name.to_string(),
                    body: target,
                    origin: [0.0; 3],
                    normal: [0.0, 0.0, 1.0],
                    piece: piece.clone(),
                    along: Some(Along::Surface {
                        surface: tool.clone(),
                        keeps: vec3(keeps),
                    }),
                    keeps: None,
                }));
                self.out.steps.push(Step::Remove(Remove {
                    name: remove.clone(),
                    bodies: vec![piece, tool.clone()],
                    split: name.to_string(),
                }));
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} works with a finished surface; it is carried over as that \
                         surface ({tool}), as the file stores it"
                    ),
                    "body-import",
                );
                built.more.extend([remove, tool]);
            }
            Tool::Closed => {
                let mut tool = format!("{name} (tool)");
                while !self.body_names_used.insert(tool.clone()) {
                    tool.push_str(" (tool)");
                }
                // (counted first, as every import is: the number is the name of its file)
                self.out.counts.import += 1;
                let k = self.out.counts.import;
                self.out.steps.push(Step::Import(Import {
                    name: tool.clone(),
                    file: format!("imported/{k}.step"),
                    step: crate::step::write(&solid, &tool),
                }));
                self.out.bodies.entry(tool.clone()).or_default().makes = Some(tool.clone());
                self.out.steps.push(Step::Combine(Combine {
                    name: name.to_string(),
                    target,
                    tools: vec![tool.clone()],
                    operation: if keeps_behind {
                        Operation::Intersect
                    } else {
                        Operation::Cut
                    },
                    keep_tools: false,
                }));
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} works with a finished surface; it is carried over as that \
                         closed body ({tool}), as the file stores it"
                    ),
                    "body-import",
                );
                built.more.push(tool);
            }
        }
        self.built.push((number, built));
        Ok(())
    }

    /// `Face Draft`: faces turned until they lean by the typed angle against the pull direction,
    /// each about the line it keeps (FORMAT.md "Face Draft", MAPPING.md "Face Draft").
    fn draft_faces(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let along = match self.prop(properties, 0, n::DIRECTION).map(|r| &r.body) {
            Some(Body::Direction { along }) => unit(*along)?,
            _ => return Err("its pull direction could not be read".into()),
        };
        let Some(Body::FaceCollection { items }) = self
            .prop(properties, 1, n::FACE_COLLECTION)
            .map(|r| &r.body)
        else {
            return Err("the faces it drafts could not be read".into());
        };
        let parameter = properties[3];
        let value = self
            .parameter_value(parameter)
            .ok_or("its angle could not be read")?;
        if self.body.is_none() {
            return Err("there is no body to draft faces of yet".into());
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it drafts cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let ids = self.face_ids(items, "drafts")?;
        let index = self
            .m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around).as_ref().map_err(|why| {
            format!("the body it drafts faces of cannot be read from the file ({why})")
        })?;
        let on = self
            .one_body(properties, 4)
            .ok_or("the body it drafts faces of could not be read")?;
        let body = match self.names_known(&[on]).as_deref() {
            Some([body]) => body.clone(),
            _ => {
                return Err(
                    "the body it drafts faces of has no name here that SolidCraft knows it by: \
                     the feature that made it is not carried over or made it in several \
                     pieces, or it was joined from several bodies"
                        .into(),
                )
            }
        };
        // the faces that turn alike, each with a point as it was before
        let mut groups: Vec<(lean::Turned, Vec<V3>)> = Vec::new();
        for id in ids {
            let before = named_faces(&[id], &around.before, "drafts")?;
            let after: Vec<(&Surface, bool)> = around
                .after
                .iter()
                .flat_map(|solid| {
                    let named = move |f: &&Face| f.matched.iter().any(|&(face_id, _)| face_id == id);
                    solid
                        .faces
                        .iter()
                        .filter(named)
                        .map(move |f| (&solid.surfaces[f.surface], f.forward))
                })
                .collect();
            let (Some(&(solid, face, point)), [leaned]) = (before.first(), &after[..]) else {
                return Err(format!(
                    "a face it drafts is {} faces of the bodies the file has after it",
                    after.len()
                ));
            };
            let was = (&solid.surfaces[face.surface], face.forward);
            let Some(one) = lean::turned(was, *leaned, along)? else {
                continue;
            };
            if (one.after - value).abs() > 1e-6 {
                return Err(format!(
                    "one of its faces leans by {} deg after it in the file and not by the \
                     {} deg typed",
                    text(one.after.to_degrees()),
                    text(value.to_degrees())
                ));
            }
            let alike = |other: &lean::Turned| {
                (other.height - one.height).abs() < 1e-6
                    && (other.before - one.before).abs() < 1e-6
                    && near(other.pull, one.pull, 1e-6)
            };
            match groups.iter_mut().find(|(other, _)| alike(other)) {
                Some((_, points)) if points.contains(&point) => {}
                Some((_, points)) => points.push(point),
                None => groups.push((one, vec![point])),
            }
        }
        if groups.is_empty() {
            return Err("it names no face that turns".into());
        }
        let typed = match self.parameter(parameter) {
            Some(p) => p.to_string(),
            None => format!("{} deg", text(value.to_degrees())),
        };
        let several = groups.len() > 1;
        let mut names = Vec::new();
        for (k, (one, faces)) in groups.into_iter().enumerate() {
            let name = if several {
                format!("{name} ({})", k + 1)
            } else {
                name.to_string()
            };
            names.push(name.clone());
            // where they were there is no face any more
            self.opened.extend(faces.iter().copied());
            let leant = num(one.before.to_degrees());
            self.out.steps.push(Step::Draft(Draft {
                name,
                body: body.clone(),
                faces,
                // the angle is the one the faces have in the end
                angle: match leant {
                    0.0 => typed.clone(),
                    l if l > 0.0 => format!("{typed} - {} deg", text(l)),
                    l => format!("{typed} + {} deg", text(-l)),
                },
                origin: vec3(mul(along, one.height)),
                normal: vec3(along),
                pull: vec3(one.pull),
            }));
        }
        for p in around.after.iter().flat_map(|solid| &solid.points) {
            self.grow(*p);
        }
        let mut names = names.into_iter();
        let mut built = Built::new(&names.next().unwrap_or_default(), Kind::Draft);
        built.more.extend(names);
        self.built.push((number, built));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} turns its faces about the edges they keep: here about a plane that \
                 stands where those edges are in the file, so an earlier feature that moves the \
                 edges does not move it"
            ),
            "draft-plane-numbers",
        );
        Ok(())
    }

    /// Faces of a solid given a thickness, joined to it, cut from it or made a body of their
    /// own (FORMAT.md "Thicken", MAPPING.md the same): a copy of the faces is thickened, then
    /// taken away.
    fn thicken(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let unread = "the faces it thickens could not be read";
        let flag = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(&Body::Boolean { value }) => Ok(value),
            _ => Err("its settings could not be read".to_string()),
        };
        let inward = flag(2)?;
        let whole = flag(7)? || properties.first() == Some(&0);
        if flag(3)? || flag(4)? {
            return Err("the side it thickens to is one no file seen explains".into());
        }
        let operation = match self.prop(properties, 1, n::OPERATION).map(|r| &r.body) {
            Some(Body::Enum { value: 1 }) => Operation::New,
            Some(Body::Enum { value: 2 }) => Operation::Cut,
            Some(Body::Enum { value: 3 }) => Operation::Join,
            _ => return Err("what it does with the solid is not understood".into()),
        };
        if whole {
            // the body it names, by its own thickness: there is no set of faces
            let index = properties
                .get(5)
                .filter(|&&body| m.type_of(body) == Some(n::BODY))
                .and_then(|&body| m.index_of(body))
                .ok_or("the surface it thickens could not be read")?;
            let parameter = properties.get(6).copied().unwrap_or(0);
            let surface = (self.surface_now)(index)?;
            return self.thicken_surface(number, name, surface, parameter, inward, operation);
        }
        // the faces themselves move, the ones beside them drawn along
        if flag(16)? {
            if operation != Operation::Join {
                return Err("what it does with the solid is not understood".into());
            }
            return self.offset_faces(number, properties, name, Some(inward));
        }
        let sets = match self.prop(properties, 0, n::THICKNESS_SETS).map(|r| &r.body) {
            Some(Body::ThicknessSets { sets }) => sets,
            _ => return Err(unread.into()),
        };
        let [set] = sets[..] else {
            return Err(format!("it has {} sets of faces, and one is read", sets.len()));
        };
        let Some(&Body::FaceSet { faces, parameter }) =
            m.get_as(set, n::FACE_SET).map(|r| &r.body)
        else {
            return Err(unread.into());
        };
        let Some(Body::FaceCollection { items }) =
            m.get_as(faces, n::FACE_COLLECTION).map(|r| &r.body)
        else {
            return Err(unread.into());
        };
        self.parameter_value(parameter)
            .filter(|v| *v > 0.0)
            .ok_or("its thickness could not be read")?;
        let ids = self.face_ids(items, "thickens")?;
        if ids.is_empty() {
            return Err("it names no face".into());
        }
        let index = m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = self.around_of(index);
        // the body it names, when that is a surface; else faces no solid had just before it
        let on_surface = properties
            .get(5)
            .and_then(|&body| m.index_of(body))
            .filter(|index| self.surfaces.contains(index));
        let on_solids = (*around)
            .as_ref()
            .is_ok_and(|around| named_faces(&ids, &around.before, "thickens").is_ok());
        if on_surface.is_some() || !on_solids {
            if let Some(surface) = self.surface_with(&ids, on_surface)? {
                return self.thicken_surface(number, name, surface, parameter, inward, operation);
            }
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it thickens cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let around = (*around).as_ref().map_err(|why| {
            format!("the body it thickens faces of cannot be read from the file ({why})")
        })?;
        if around.before.is_empty() {
            return Err("it thickens a surface the file does not store with those faces".into());
        }
        let found = named_faces(&ids, &around.before, "thickens")?;
        let faces: Vec<V3> = found.iter().map(|(_, _, p)| *p).collect();
        let thickness = self.typed(Amount::Given(0), &[parameter], " mm").0;
        for p in around.after.iter().flat_map(|solid| &solid.points) {
            self.grow(*p);
        }
        // where they were there is no face any more, unless the thickness is a body of its own
        if operation != Operation::New {
            self.opened.extend(faces.iter().copied());
        }
        let (copied, removed) = (format!("{name}_faces"), format!("{name}_done"));
        self.out.steps.push(Step::CopyFaces(CopyFaces {
            name: copied.clone(),
            faces,
        }));
        self.out.steps.push(Step::Thicken(Thicken {
            name: name.to_string(),
            faces: copied.clone(),
            thickness: if inward {
                format!("-({thickness})")
            } else {
                thickness
            },
            operation,
        }));
        self.out.steps.push(Step::Remove(Remove {
            name: removed.clone(),
            bodies: vec![copied.clone()],
            split: copied.clone(),
        }));
        let mut built = Built::new(name, Kind::Thicken);
        built.operation = Some(operation);
        self.built.push((number, built));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is one feature in the file; here it is three steps: the faces are copied \
                 as a surface ({copied}), the surface is thickened, and the copy is taken away \
                 ({removed})"
            ),
            "thicken-by-copy",
        );
        Ok(())
    }

    /// The faces with these ids on a surface body of the file, the one `named` or whichever has
    /// the first of them: that surface, with no other face. `None`: no surface body has them.
    fn surface_with(&self, ids: &[u32], named: Option<u32>) -> R<Option<Solid>> {
        let has = |f: &Face, id: u32| f.matched.iter().any(|&(face_id, _)| face_id == id);
        let all = named.map_or_else(|| self.surfaces.to_vec(), |index| vec![index]);
        for index in all {
            let Ok(mut surface) = (self.surface_now)(index) else {
                continue;
            };
            if !surface.faces.iter().any(|f| has(f, ids[0])) {
                continue;
            }
            if let Some(id) = ids.iter().find(|&&id| !surface.faces.iter().any(|f| has(f, id))) {
                return Err(format!(
                    "the faces it thickens are not all on one surface (face {id})"
                ));
            }
            let keep: Vec<usize> = (0..surface.faces.len())
                .filter(|&i| ids.iter().any(|&id| has(&surface.faces[i], id)))
                .collect();
            if keep.len() < surface.faces.len() {
                surface.solids = vec![(0..keep.len()).collect()];
                surface.voids = vec![Vec::new()];
                surface.faces = keep.iter().map(|&i| surface.faces[i].clone()).collect();
            }
            if pieces(&surface) > 1 {
                return Err("the faces it thickens do not hang together".into());
            }
            return Ok(Some(surface));
        }
        Ok(None)
    }

    /// A surface given a thickness (MAPPING.md "Thicken"): the surface comes in as the file
    /// stores it, is thickened and taken away.
    fn thicken_surface(
        &mut self,
        number: u32,
        name: &str,
        surface: Solid,
        parameter: u32,
        inward: bool,
        operation: Operation,
    ) -> R<()> {
        self.parameter_value(parameter)
            .filter(|v| *v > 0.0)
            .ok_or("its thickness could not be read")?;
        if self.body.is_none() && operation == Operation::Cut {
            return Err("there is no body for it to cut".into());
        }
        let thickness = self.typed(Amount::Given(0), &[parameter], " mm").0;
        let removed = format!("{name}_done");
        let mut tool = format!("{name}_faces");
        while !self.body_names_used.insert(tool.clone()) {
            tool.push_str(" (surface)");
        }
        for p in surface.reach() {
            self.grow(p);
        }
        // (counted first, as every import is: the number is the name of its file)
        self.out.counts.import += 1;
        let k = self.out.counts.import;
        self.out.steps.push(Step::Import(Import {
            name: tool.clone(),
            file: format!("imported/{k}.step"),
            step: crate::step::write_open(&surface, &tool),
        }));
        self.out.steps.push(Step::Thicken(Thicken {
            name: name.to_string(),
            faces: tool.clone(),
            thickness: if inward {
                format!("-({thickness})")
            } else {
                thickness
            },
            operation,
        }));
        self.out.steps.push(Step::Remove(Remove {
            name: removed.clone(),
            bodies: vec![tool.clone()],
            split: tool.clone(),
        }));
        let mut built = Built::new(name, Kind::Thicken);
        built.operation = Some(operation);
        self.built.push((number, built));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} thickens a surface; the surface is carried over finished ({tool}), as \
                 the file stores it, without the features that made it, and taken away again \
                 after the step ({removed})"
            ),
            "body-import",
        );
        Ok(())
    }

    /// A rib or a web: a wall between open curves of a sketch and the solid (FORMAT.md "Rib",
    /// MAPPING.md the same).
    fn rib(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let flag = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(&Body::Boolean { value }) => Ok(value),
            _ => Err("its settings could not be read".to_string()),
        };
        let kind = match self.prop(properties, 4, n::EXTENT).map(|r| &r.body) {
            Some(Body::Enum { value }) => *value,
            _ => return Err("its settings could not be read".into()),
        };
        // 1: on one side of the sketch, 2: half on each side, 4: along the sketch's normal
        let (against, normal, extend) = (flag(2)?, flag(5)?, flag(10)?);
        if !matches!((kind, normal), (1 | 2, false) | (4, true)) || flag(12)? {
            return Err("the way it grows is one no file seen explains".into());
        }
        let size = properties.get(if normal { 6 } else { 3 }).copied().unwrap_or(0);
        let thick = self.parameter_value(size).unwrap_or(0.0) * 10.0;
        if thick <= 0.0 {
            return Err("its thickness is not above 0".into());
        }
        let thickness = self.typed(Amount::Given(0), &[size], " mm").0;
        let slant = properties.get(11).copied().unwrap_or(0);
        let draft = match self.parameter_value(slant) {
            Some(v) if v != 0.0 => Some(self.typed(Amount::Given(0), &[slant], " rad").0),
            None if slant != 0 => return Err("its draft could not be read".into()),
            _ => None,
        };
        if draft.is_some() && !normal {
            return Err("it has a draft across its sketch, which no file seen explains".into());
        }
        let patch = properties.get(1).copied().unwrap_or(0);
        let (sketch, loops) = m
            .open_curves(patch)
            .ok_or("the curves it is drawn with were not found")?;
        let [one] = loops[..] else {
            return Err(format!(
                "it is drawn with {} separate lines of curves, and SolidCraft's rib takes one",
                loops.len()
            ));
        };
        let Some(Body::Loop { items, .. }) = m.get_as(one, n::LOOP).map(|r| &r.body) else {
            return Err("the curves it is drawn with could not be read".into());
        };
        let slot = self.need_sketch(sketch)?;
        let ps = &self.sketches[slot];
        let (pieces, _) = self.profile_loop(ps, items, &mut HashMap::new(), "chain")?;
        let frame = ps.frame();
        let along = match self.prop(properties, 7, n::DIRECTION).map(|r| &r.body) {
            Some(Body::Direction { along }) => *along,
            _ => return Err("its direction could not be read".into()),
        };
        if dot(along, frame.normal).abs() < 1.0 - 1e-9 {
            return Err("its direction is not that of its sketch".into());
        }
        let (source, curves) = if kind == 1 {
            // SolidCraft's wall lies half on each side of its sketch
            let (items, curves) = crate::closed::chain(&pieces)
                .ok_or("it lies on one side of curves that are not lines and arcs")?;
            let by = if against { -thick } else { thick } / 2.0;
            let origin = [0, 1, 2].map(|k| frame.origin[k] + along[k] * by);
            let source = format!("{name}_middle");
            let step = Step::Sketch(Sketch {
                name: source.clone(),
                plane: SketchPlane::Free,
                frame: Frame { origin, normal: cross(frame.x, frame.y), ..frame },
                items,
                wires: Vec::new(),
                shown: Some(false),
            });
            let drawn = ps.name.clone();
            self.out.steps.push(step);
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} lies on one side of its sketch {drawn}, and SolidCraft's rib half on \
                     each side; its curves are drawn again as fixed curves in sketch {source}, in \
                     the middle of the wall, which follows neither {drawn} nor the thickness"
                ),
                "rib-one-side",
            );
            (source, curves)
        } else {
            (ps.name.clone(), self.whole_curves(ps, items, &pieces, "chain")?)
        };
        if let Some(index) = m.get(number).and_then(|r| r.index) {
            if let Ok(around) = &*self.around_of(index) {
                for p in around.after.iter().flat_map(|solid| &solid.points) {
                    self.grow(*p);
                }
            }
        }
        self.out.steps.push(Step::Rib(Rib {
            name: name.to_string(),
            sketch: source,
            curves,
            thickness,
            normal,
            extend,
            draft,
        }));
        let mut built = Built::new(name, Kind::Rib);
        built.operation = Some(Operation::Join);
        self.built.push((number, built));
        Ok(())
    }

    /// The direct edit `Size`: faces moved along their normals by a distance, or a cylinder
    /// given a new diameter (FORMAT.md "Direct edit Size", MAPPING.md "Size").
    /// `thickened`: it is a thicken that moves faces instead, and whether inward.
    fn offset_faces(
        &mut self,
        number: u32,
        properties: &[u32],
        name: &str,
        thickened: Option<bool>,
    ) -> R<()> {
        let m = self.m;
        let unread = "the faces it moves could not be read";
        let sets = match self.prop(properties, 0, n::THICKNESS_SETS).map(|r| &r.body) {
            Some(Body::ThicknessSets { sets }) => sets,
            _ => return Err(unread.into()),
        };
        let [set] = sets[..] else {
            return Err(format!(
                "it has {} sets of faces with a size of their own, and no file seen shows how \
                 they are told apart",
                sets.len()
            ));
        };
        let Some(&Body::FaceSet { faces, parameter }) =
            m.get_as(set, n::FACE_SET).map(|r| &r.body)
        else {
            return Err(unread.into());
        };
        let Some(Body::FaceCollection { items }) =
            m.get_as(faces, n::FACE_COLLECTION).map(|r| &r.body)
        else {
            return Err(unread.into());
        };
        let notes = match self.prop(properties, 9, n::NOTES).map(|r| &r.body) {
            Some(Body::Notes { items }) => &items[..],
            _ => &[],
        };
        let measure = notes.iter().find_map(|&p| match m.get(p).map(|r| &r.body) {
            Some(&Body::SizeNote {
                measure,
                parameter: of,
                ..
            }) if of == parameter => Some(measure),
            _ => None,
        });
        let value = self
            .parameter_value(parameter)
            .ok_or("its size could not be read")?
            * 10.0;
        if self.body.is_none() {
            return Err("there is no body to size faces of yet".into());
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it moves cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let ids = self.face_ids(items, "moves")?;
        if ids.is_empty() {
            return Err("it names no face".into());
        }
        let index = m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around).as_ref().map_err(|why| {
            format!("the body it moves faces of cannot be read from the file ({why})")
        })?;
        let found = named_faces(&ids, &around.before, "moves")?;
        let named = self.bodies_named(properties).unwrap_or_default();
        let body = match self.names_known(&named).as_deref() {
            Some([body]) => body.clone(),
            _ => {
                return Err(
                    "the body it moves faces of has no name here that SolidCraft knows it by: \
                     the feature that made it is not carried over or made it in several \
                     pieces, or it was joined from several bodies"
                        .into(),
                )
            }
        };
        let measure = match thickened {
            Some(_) => Some(0),
            None => measure,
        };
        let distance = match measure {
            Some(0) if thickened == Some(true) => {
                format!("-({})", self.typed(Amount::Given(0), &[parameter], " mm").0)
            }
            Some(0) => self.typed(Amount::Given(0), &[parameter], " mm").0,
            Some(3) => {
                let mut radii = found.iter().map(|(solid, face, _)| outward_radius(solid, face));
                let first = radii.next().flatten();
                let radius = first
                    .filter(|_| radii.all(|r| r == first))
                    .ok_or("it sets the diameter of faces that are not cylinders of one radius")?;
                to_diameter(
                    radius,
                    &self.typed(Amount::Given(0), &[parameter], " mm").0,
                )
            }
            Some(other) => {
                return Err(format!(
                    "its number {} mm is of a kind ({other}) no file seen explains",
                    text(value)
                ))
            }
            None => return Err("what its number measures could not be read".into()),
        };
        let faces: Vec<V3> = found.iter().map(|(_, _, p)| *p).collect();
        // where they were there is no face any more
        self.opened.extend(faces.iter().copied());
        for p in around.after.iter().flat_map(|solid| &solid.points) {
            self.grow(*p);
        }
        self.out.steps.push(Step::OffsetFaces(OffsetFaces {
            name: name.to_string(),
            body,
            faces,
            distance,
        }));
        self.built
            .push((number, Built::new(name, Kind::OffsetFaces)));
        if measure == Some(3) {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} sets a diameter: here the face is moved from the radius it has in the \
                     file to the one typed, so an earlier feature that changes the first changes \
                     the result too"
                ),
                "diameter-by-offset",
            );
        }
        Ok(())
    }

    /// Faces taken off a body, the gap closed by the faces beside it (MAPPING.md "Delete
    /// face"). They are picked on the body the file had just before.
    fn delete_faces(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let Some(Body::FaceCollection { items }) = self
            .prop(properties, 0, n::FACE_COLLECTION)
            .map(|r| &r.body)
        else {
            return Err("the faces it removes could not be read".into());
        };
        let says = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Ok(*value),
            _ => Err("what it does with the gap could not be read".to_string()),
        };
        let (heal, pieces) = (says(1)?, says(2)?);
        if !heal {
            return self.take_piece(number, properties, items, pieces, name);
        }
        if pieces {
            return Err(
                "it takes separate pieces off a body whole; that is not carried over yet".into(),
            );
        }
        if self.body.is_none() {
            return Err("there is no body to take faces off yet".into());
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it removes cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let ids = self.face_ids(items, "removes")?;
        if ids.is_empty() {
            return Err("it names no face".into());
        }
        let bodies = (self.before_deleted)(&ids).map_err(|why| {
            format!("the body it takes faces off cannot be read from the file ({why})")
        })?;
        let faces = self.removed_faces(&ids, &bodies)?;
        let body = self
            .one_body(properties, 3)
            .and_then(|on| self.body_names.get(&on).cloned());
        self.opened.extend(faces.iter().copied());
        self.out.steps.push(Step::DeleteFaces(DeleteFaces {
            name: name.to_string(),
            faces,
            body,
        }));
        self.built
            .push((number, Built::new(name, Kind::DeleteFaces)));
        Ok(())
    }

    /// Faces taken off a body with the gap left open, where that takes one of the two separate
    /// pieces of the body away: whole (`whole`: a named face stands for its piece), or as a
    /// surface, which is not carried over (MAPPING.md "Delete face", *A piece of a body*).
    /// SolidCraft has the pieces as bodies of their own: the larger keeps the body's name `B`,
    /// the other is `B (1)`.
    fn take_piece(
        &mut self,
        number: u32,
        properties: &[u32],
        items: &[u32],
        whole: bool,
        name: &str,
    ) -> R<()> {
        const OPEN: &str = "it leaves the gap open, which makes a surface of the solid, and \
                            surfaces are not carried over";
        let ids = self.face_ids(items, "removes")?;
        if ids.is_empty() {
            return Err("it names no face".into());
        }
        let left = |id: &u32| {
            let entry = self
                .face_ids
                .get(id)
                .and_then(|name| self.table_names.get(name))
                .and_then(|&e| self.m.get(e));
            match entry.map(|r| &r.body) {
                Some(Body::NameFace {
                    makers,
                    entity,
                    kind,
                }) => self.faces_left.iter().any(|f| same_name(f, makers, *entity, *kind)),
                _ => false,
            }
        };
        if ids.iter().all(|id| self.faces_gone.contains(id) || left(id)) {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} takes faces off a surface left of a piece of the body; here an earlier \
                     feature has taken that piece away whole, so nothing is left for it to do"
                ),
                "piece-taken-whole",
            );
            return Ok(());
        }
        let refused = |why: &str| match whole {
            true => format!("it takes separate pieces off a body whole, and {why}"),
            false => OPEN.to_string(),
        };
        if self.body.is_none() {
            return Err(refused("there is no body yet"));
        }
        if self.unfaithful {
            return Err(refused("an earlier feature is not carried over"));
        }
        // which piece has which name is SolidCraft's to say: only the stored solid tells
        // whether the right one went
        if self.solid.is_none() {
            return Err(refused("no stored solid can tell whether the right one went"));
        }
        let bodies = (self.before_deleted)(&ids)
            .map_err(|why| refused(&format!("the body cannot be read from the file ({why})")))?;
        let named = |s: &Solid, f: usize| s.faces[f].matched.iter().any(|m| ids.contains(&m.0));
        // the pieces of the body the faces are on: the faces of each, its hollows' too
        let mut on = bodies.iter().filter_map(|s| {
            let pieces: Vec<Vec<usize>> = s
                .solids
                .iter()
                .zip(&s.voids)
                .map(|(outer, voids)| outer.iter().chain(voids.iter().flatten()).copied().collect())
                .collect();
            pieces.iter().flatten().any(|&f| named(s, f)).then_some((s, pieces))
        });
        let (Some((solid, pieces)), None) = (on.next(), on.next()) else {
            return Err(refused("its faces are not on one body"));
        };
        let [a, b] = &pieces[..] else {
            return Err(refused("the body is not in two pieces"));
        };
        let taken = match [a, b].map(|p| p.iter().any(|&f| named(solid, f))) {
            [true, false] => 0,
            [false, true] => 1,
            _ => return Err(refused("both pieces of the body are named")),
        };
        let size = |piece: &[usize]| {
            let mut corners = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
            let edges = piece.iter().flat_map(|&f| &solid.faces[f].loops).flat_map(|l| match l {
                brep::Loop::Edges(uses) => &uses[..],
                _ => &[],
            });
            for p in edges.flat_map(|&(e, _)| solid.inner[e]) {
                for i in 0..3 {
                    corners[0][i] = corners[0][i].min(p[i]);
                    corners[1][i] = corners[1][i].max(p[i]);
                }
            }
            (0..3).map(|i| corners[1][i] - corners[0][i]).product::<f64>()
        };
        let sizes = [size(a), size(b)];
        let larger = usize::from(sizes[1] > sizes[0]);
        // told by the boxes round them, so only where one is clearly the larger
        if !(sizes[larger] > 2.0 * sizes[1 - larger]) {
            return Err(refused("which of the two pieces is the larger is not clear"));
        }
        let of = self.one_body(properties, 3);
        let Some((of, body)) = of.and_then(|of| Some((of, self.body_names.get(&of)?.clone())))
        else {
            return Err(refused("the body has no name here that SolidCraft knows it by"));
        };
        let Some(last) = self.built.last().map(|(_, b)| b.name.clone()) else {
            return Err(refused("nothing has built the body yet"));
        };
        let piece = &pieces[taken];
        let open = !whole && !piece.iter().all(|&f| named(solid, f));
        let gone: Vec<u32> = piece
            .iter()
            .flat_map(|&f| solid.faces[f].matched.iter().map(|m| m.0))
            .collect();
        let names = |f: usize| &solid.faces[f].made;
        let of_other = |name: &FaceName| {
            let mut others = pieces[1 - taken].iter();
            others.any(|&f| names(f).contains(name))
        };
        let over: Vec<FaceName> = piece
            .iter()
            .filter(|&&f| !named(solid, f))
            .flat_map(|&f| names(f))
            .filter(|name| !of_other(name))
            .cloned()
            .collect();
        self.faces_gone.extend(gone);
        self.faces_left.extend(over);
        let small = format!("{body} (1)");
        let (goes, stays) = if taken == larger { (body, small) } else { (small, body) };
        // what is left is in one piece
        self.worked_on.remove(&of);
        self.body_names.insert(of, stays);
        self.out.steps.push(Step::Remove(Remove {
            name: name.to_string(),
            bodies: vec![goes],
            split: last,
        }));
        self.built
            .push((number, Built::new(name, Kind::DeleteFaces)));
        if open {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} makes an open surface of a piece of the body; surfaces are not \
                     carried over, so here the piece is taken away whole"
                ),
                "piece-taken-whole",
            );
        }
        Ok(())
    }

    /// A sweep: a profile of one sketch carried along a path drawn in another.
    /// Docs: FORMAT.md "Sweep", MAPPING.md "Sweep".
    fn sweep(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let enum_value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        let shown = |v: Option<u32>| v.map_or("missing".to_string(), |v| v.to_string());
        if enum_value(2, n::OPERATION) == Some(5) {
            return Err("it makes a surface, and surfaces are not carried over".into());
        }
        let rail = properties.get(11).is_some_and(|&p| p != 0);
        match enum_value(8, n::SWEEP_KIND) {
            Some(0) if !rail => {}
            Some(1) | Some(0) => {
                return Err(
                    "its profile follows a guide rail beside the path, which is not carried over"
                        .into(),
                )
            }
            other => return Err(format!("its kind of sweep ({}) is not known", shown(other))),
        }
        // 0: the profile turns with the path. 1 (presumably: it keeps its direction) was
        // seen on straight paths only, where the two are the same
        let turns = match enum_value(9, n::SWEEP_ORIENTATION) {
            Some(0) => true,
            Some(1) => false,
            other => {
                return Err(format!(
                    "how its profile is held along the path (setting {}) is not known",
                    shown(other)
                ))
            }
        };
        let setting = enum_value(10, n::SWEEP_SETTING);
        if setting != Some(0) {
            return Err(format!(
                "one of its settings ({}) has a value whose meaning is not known",
                shown(setting)
            ));
        }
        let taper = properties.get(3).copied().unwrap_or(0);
        if self.parameter_value(taper).unwrap_or(0.0).abs() > 1e-12 {
            return Err("it has a taper angle, which is not carried over".into());
        }

        // the profile and the path: each a bound that names its sketch and its loops
        let of = |owner: Option<&u32>, t: &'static str| -> Vec<(u32, &'a [u32])> {
            let owner = owner.copied().unwrap_or(0);
            m.records()
                .filter_map(|r| match &r.body {
                    Body::Bound {
                        loops,
                        sketch,
                        patch,
                        ..
                    } if r.type_id == t && *patch == owner && owner != 0 => {
                        Some((*sketch, loops.as_slice()))
                    }
                    _ => None,
                })
                .collect()
        };
        let bounds = of(properties.first(), n::BOUND);
        let Some(&(sketch, _)) = bounds.first() else {
            return Err("its profile was not found".into());
        };
        let of_model = properties
            .get(1)
            .copied()
            .filter(|&p| m.type_of(p) == Some(n::MODEL_CURVES));
        let slot;
        let path_name;
        let ids: Vec<String>;
        let pieces: Vec<PathPiece>;
        // the sketch of a path of the model, and how far (mm) its splines may be off
        let mut drawn = None;
        if let Some(path) = of_model {
            path_name = format!("{name}_path");
            let (mut sketch_of_path, mut curves, mut off) =
                self.path_of_the_model(path, &path_name)?;
            slot = self.need_sketch(sketch)?;
            // SolidCraft puts the curves of a 3D sketch end to end from the end nearest the
            // profile and goes the wrong way when that stands farther along: one curve then
            let profile = self.sketches[slot].frame();
            let stands = |p: V3| profile.local(p)[2].abs() <= 1e-3;
            let ends = [curves.first().map(|c| c.1.at(0.0)), curves.last().map(|c| c.1.at(1.0))];
            if sketch_of_path.wires.len() > 1 && !ends.into_iter().flatten().any(stands) {
                if let Some(wire) = crate::path::joined(&sketch_of_path.wires) {
                    curves = vec![("w1".to_string(), PathPiece::Wire(wire.clone()))];
                    sketch_of_path.wires = vec![wire];
                    off += crate::coil::FIT;
                }
            }
            (ids, pieces) = curves.into_iter().unzip();
            drawn = Some((sketch_of_path, off));
        } else {
            let path = of(properties.get(1), n::PATH_BOUND);
            let (path_sketch, path_loop) = match path.as_slice() {
                [(sketch, [one])] => (*sketch, *one),
                [] => return Err("its path was not found".into()),
                _ => return Err("its path is not one chain of curves in one sketch".into()),
            };
            if m.type_of(path_sketch) != Some(n::SKETCH) {
                return Err("its path is not drawn in a 2D sketch".into());
            }
            if path_sketch == sketch {
                return Err("its path is drawn in the sketch of its profile".into());
            }
            let Some(Body::Loop { items, .. }) = m.get_as(path_loop, n::LOOP).map(|r| &r.body)
            else {
                return Err("its path could not be read".into());
            };
            let path_slot = self.need_sketch(path_sketch)?;
            slot = self.need_sketch(sketch)?;

            // the path: every piece must be a whole curve that the SolidCraft sketch has
            let ps = &self.sketches[path_slot];
            let frame = ps.frame();
            path_name = ps.name.clone();
            let (flat, _) = self.profile_loop(ps, items, &mut HashMap::new(), "path")?;
            ids = self.whole_curves(ps, items, &flat, "path")?;
            pieces = flat.into_iter().map(|p| PathPiece::Flat(p, frame)).collect();
        }

        // the path in the part: points along it, end to end
        let mut along: Vec<V3> = Vec::new();
        for piece in &pieces {
            let steps = piece.steps();
            along.extend((0..=steps).map(|k| piece.at(k as f64 / steps as f64)));
        }

        // a straight path only moves the profile: it cannot turn
        let straight = match (along.first(), along.last()) {
            (Some(&a), Some(&z)) => geom::unit(sub(z, a)).is_some_and(|d| {
                let length = dot(sub(z, a), d);
                pieces.iter().all(PathPiece::line)
                    && along.iter().all(|&p| {
                        let off = sub(sub(p, a), mul(d, dot(sub(p, a), d)));
                        dot(off, off).sqrt() <= 1e-9 * length
                    })
            }),
            _ => false,
        };
        if !turns && !straight {
            return Err(
                "its profile is not turned with the path (presumably it keeps its direction), \
                 which was not seen on a path with a bend and is not carried over"
                    .into(),
            );
        }
        let st = std::mem::take(&mut self.sketches[slot]);
        let result = self.sweep_on(
            &st, number, properties, name, &bounds, &along, &pieces, straight,
        );
        self.sketches[slot] = st;
        result?;
        let profiles = match self.built.last() {
            Some((n, b)) if *n == number => b
                .picks
                .iter()
                .map(|p| self.sketches[slot].at(p[0] / 10.0, p[1] / 10.0))
                .collect(),
            _ => Vec::new(),
        };
        let operation = self
            .built
            .last()
            .and_then(|(_, b)| b.operation)
            .unwrap_or(Operation::New);
        if let Some((sketch, off)) = drawn {
            self.lose(
                "degraded",
                name,
                format!(
                    "the path of {name} is taken from the model (edges of the body, or curves of \
                     a 3D sketch); it is drawn as the {}sketch {path_name}, which does not \
                     follow the model{}",
                    if sketch.wires.is_empty() { "" } else { "3D " },
                    match off > 0.0 {
                        true => format!(" (its splines are within {} mm of the true curves)", num(off)),
                        false => String::new(),
                    }
                ),
                "sweep-path",
            );
            self.out.steps.push(Step::Sketch(sketch));
        }
        self.out.steps.push(Step::Sweep(Sweep {
            name: name.to_string(),
            sketch: self.sketches[slot].name.clone(),
            profiles,
            operation,
            path_sketch: path_name,
            path: ids,
            upright: None,
        }));
        Ok(())
    }

    /// The path `node` of a sweep that is no curve of a 2D sketch: the curves the store of
    /// sketch curves keeps of it, in a sketch `name` of their own, each with its id, and how far
    /// (mm) its splines may be off (FORMAT.md, MAPPING.md "Sweep"). A path that lies in a plane
    /// is a 2D sketch: SolidCraft puts the curves of a 3D sketch end to end only from an end of
    /// the path, so it refuses one whose profile stands farther along.
    fn path_of_the_model(
        &self,
        node: u32,
        name: &str,
    ) -> R<(Sketch, Vec<(String, PathPiece)>, f64)> {
        let what = "its path is taken from the model";
        let id = self
            .m
            .path_of_the_model(node)
            .ok_or_else(|| format!("{what}, and the node of its curves could not be read"))?;
        let (parsed, store) = self.store_of_curves().map_err(|why| {
            format!("{what}; its curves are in the part's store of curves, {why}")
        })?;
        let wires = crate::brep::wires(parsed, store, id)
            .ok_or_else(|| format!("{what}, and its curves could not be read"))?;
        let [wire] = wires.as_slice() else {
            return Err(format!("{what}, and it is not one chain of curves"));
        };
        if let Some(frame) = crate::closed::plane_of_a_path(wire) {
            let made = crate::closed::curves(wire, &frame, |curve| {
                Self::flat_spline(curve, frame, true)
            });
            if let Ok(made) = made {
                let sketch = Sketch {
                    name: name.to_string(),
                    plane: SketchPlane::Free,
                    frame,
                    items: made.items,
                    wires: Vec::new(),
                    shown: Some(false),
                };
                let pieces = made.pieces.into_iter();
                let pieces = pieces.map(|(id, p)| (id, PathPiece::Flat(p, frame)));
                return Ok((sketch, pieces.collect(), made.off));
            }
        }
        let (wires, off) =
            crate::path::curves(wire, NEAR_SPLINE).map_err(|why| format!("{what}; {why}"))?;
        if wires.len() > SKETCH3D_MOST {
            return Err(format!(
                "{what}; it is {} curves, more than the {SKETCH3D_MOST} a 3D sketch is given",
                wires.len()
            ));
        }
        let pieces = wires.iter().cloned().map(PathPiece::Wire);
        let ids = (1..=wires.len()).map(|i| format!("w{i}"));
        let pieces = ids.zip(pieces).collect();
        Ok((Sketch::drawn_3d(name.to_string(), wires), pieces, off))
    }

    /// The profile of a sweep in its sketch `st`, and where the path (points `along` it, in
    /// the part) meets the plane of that sketch.
    #[allow(clippy::too_many_arguments)]
    fn sweep_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
        along: &[V3],
        pieces: &[PathPiece],
        straight: bool,
    ) -> R<()> {
        let frame = st.frame();
        let mut b = Built::new(name, Kind::Sweep);
        b.sketch = st.number;
        b.frame = Some(frame);
        self.profiles(st, bounds, &mut b)?;
        if b.slivers > 0 {
            self.lose(
                "degraded",
                name,
                format!(
                    "{} of the regions of sketch {} too thin to place a point in left out of the profile of {name}; whether the file has them in it is not known",
                    b.slivers, st.name
                ),
                "profile-sliver",
            );
        }
        let operation = self.operation(properties, 2)?;
        b.operation = Some(operation);

        // where the path goes through the plane of the profile
        let height = |p: V3| frame.local(p)[2];
        let size = along
            .iter()
            .flat_map(|p| p.iter().map(|v| v.abs()))
            .fold(1.0, f64::max);
        let tol = 1e-7 * size;
        let mut crossings: Vec<(usize, f64)> = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            let n = piece.steps().max(64);
            // a piece that lies in the plane goes through it nowhere
            if (0..=n).all(|k| height(piece.at(k as f64 / n as f64)).abs() <= tol) {
                continue;
            }
            let mut last = height(piece.at(0.0));
            if last.abs() <= tol {
                crossings.push((i, 0.0));
            }
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let h = height(piece.at(t));
                if h.abs() <= tol {
                    crossings.push((i, t));
                } else if last.abs() > tol && (h > 0.0) != (last > 0.0) {
                    let (mut lo, mut hi) = ((k - 1) as f64 / n as f64, t);
                    for _ in 0..60 {
                        let mid = 0.5 * (lo + hi);
                        if (height(piece.at(mid)) > 0.0) == (last > 0.0) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    crossings.push((i, 0.5 * (lo + hi)));
                }
                last = h;
            }
        }
        let world = |i: usize, t: f64| pieces[i].at(t);
        // (the place, the sine of the angle between the path there and the plane's normal)
        let mut places: Vec<(V3, f64)> = Vec::new();
        let closed = along
            .first()
            .zip(along.last())
            .is_some_and(|(a, z)| near(*a, *z, 1e3 * tol));
        for &(i, t) in &crossings {
            let at = world(i, t);
            if places.iter().any(|(p, ..)| near(*p, at, 1e3 * tol)) {
                continue;
            }
            let (t0, t1) = ((t - 1e-4).max(0.0), (t + 1e-4).min(1.0));
            let tangent = geom::unit(sub(world(i, t1), world(i, t0))).unwrap_or([0.0; 3]);
            let slant = cross(tangent, frame.normal);
            places.push((at, dot(slant, slant).sqrt()));
        }
        let outline: Vec<V3> = b
            .outer
            .iter()
            .flatten()
            .map(|p| frame.world(p[0], p[1], 0.0))
            .collect();
        let inside = |at: V3| {
            let l = frame.local(at);
            b.outer.iter().any(|poly| geom::inside(poly, [l[0], l[1]]))
        };
        // the place the profile is carried from: where the path goes through its outline,
        // else the place nearest to it
        let near_profile = |at: V3| {
            outline
                .iter()
                .map(|p| dot(sub(*p, at), sub(*p, at)))
                .fold(f64::INFINITY, f64::min)
        };
        places.sort_by(|a, b| {
            (!inside(a.0), near_profile(a.0))
                .partial_cmp(&(!inside(b.0), near_profile(b.0)))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if places.is_empty() && !closed && !pieces.is_empty() {
            // the path stops short of the plane: the end nearer to it stands for the place
            let ends: [(usize, f64); 2] = [(0, 0.0), (pieces.len() - 1, 1.0)];
            let (i, t) = if height(pieces[0].at(0.0)).abs()
                <= height(pieces[pieces.len() - 1].at(1.0)).abs()
            {
                ends[0]
            } else {
                ends[1]
            };
            let (t0, t1) = ((t - 1e-4).max(0.0), (t + 1e-4).min(1.0));
            let tangent = geom::unit(sub(world(i, t1), world(i, t0))).unwrap_or([0.0; 3]);
            let slant = cross(tangent, frame.normal);
            places.push((world(i, t), dot(slant, slant).sqrt()));
        }
        if !straight {
            match places.first() {
                None => {
                    return Err(format!(
                        "its path does not go through the plane of its profile (sketch {}), and \
                         from where the profile is then carried is not understood",
                        st.name
                    ))
                }
                Some(&(_, slant)) if slant > 1e-3 => {
                    return Err(format!(
                        "its path leaves the plane of its profile (sketch {}) at a slant ({} deg \
                         off the right angle), and how the profile is then carried is not understood",
                        st.name,
                        text(slant.asin().to_degrees())
                    ))
                }
                Some(_) => {}
            }
        }

        // the box of what it sweeps: the path, widened by how far the profile reaches from it
        let from = places.first().map(|(at, ..)| *at).or_else(|| {
            along.iter().copied().min_by(|p, q| {
                frame.local(*p)[2]
                    .abs()
                    .total_cmp(&frame.local(*q)[2].abs())
            })
        });
        let reach = from.map_or(0.0, |from| {
            outline
                .iter()
                .map(|p| dot(sub(*p, from), sub(*p, from)).sqrt())
                .fold(0.0, f64::max)
        });
        let mut bbox = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for p in along.iter().chain(&outline) {
            for i in 0..3 {
                bbox[0][i] = bbox[0][i].min(p[i] - reach);
                bbox[1][i] = bbox[1][i].max(p[i] + reach);
            }
        }
        b.bbox = Some(bbox);
        b.order = self.built.len() + 1;
        self.built.push((number, b));
        if matches!(operation, Operation::New | Operation::Join) {
            for c in corners(&bbox) {
                self.grow(c);
            }
        }
        Ok(())
    }

    /// A loft: a body through the profiles of several sketches, in their order.
    /// Docs: FORMAT.md "Loft", MAPPING.md "Loft".
    fn loft(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let enum_value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        if enum_value(1, n::OPERATION) == Some(5) {
            return Err("it makes a surface, and surfaces are not carried over".into());
        }
        let Some(Body::LoftSections { sections }) =
            self.prop(properties, 0, n::LOFT_SECTIONS).map(|r| &r.body)
        else {
            return Err("its sections could not be read".into());
        };
        let given = |i: usize| properties.get(i).is_some_and(|&p| p != 0);
        // what SolidCraft's loft cannot be told, each named
        let mut not: Vec<String> = Vec::new();
        match enum_value(10, n::LOFT_KIND) {
            Some(0) if given(7) => not.push("it follows guide rails".into()),
            Some(0) => {}
            Some(1) => not.push("it follows a centre line".into()),
            Some(2) => not.push(
                "the areas of its sections are set along a centre line (an area loft)".into(),
            ),
            other => not.push(format!(
                "what it follows (setting {}) is not known",
                other.map_or("missing".to_string(), |v| v.to_string())
            )),
        }
        if given(8) {
            not.push(
                "the points at which its sections are joined are set by hand (point mapping)"
                    .into(),
            );
        }
        match self.prop(properties, 9, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value: false }) => {}
            Some(Body::Boolean { value: true }) => {
                not.push("it is a closed loop (its last section is joined to its first)".into())
            }
            _ => not.push("whether it is a closed loop could not be read".into()),
        }
        // the sections: each the profile of a 2D sketch, with no condition
        let mut patches: Vec<(u32, Option<u32>)> = Vec::new();
        let (mut points, mut conditions) = (0, Vec::new());
        for (place, &section) in sections.iter().enumerate() {
            let Some(Body::LoftSection {
                condition, weight, ..
            }) = m.get_as(section, n::LOFT_SECTION).map(|r| &r.body)
            else {
                return Err(format!("its section {} could not be read", place + 1));
            };
            match m.get_as(*condition, n::LOFT_CONDITION).map(|r| &r.body) {
                Some(Body::Enum { value: 0 }) => {}
                Some(Body::Enum { value }) => conditions.push(format!(
                    "section {} has condition {value} with the weight {}",
                    place + 1,
                    text(self.parameter_value(*weight).unwrap_or(0.0))
                )),
                _ => {
                    return Err(format!(
                        "the condition of its section {} could not be read",
                        place + 1
                    ))
                }
            }
            let patch = m.records().find_map(|r| match &r.body {
                Body::LoftSectionPatch { section: s, patch } if *s == section => Some(*patch),
                _ => None,
            });
            let Some(patch) = patch else {
                points += 1;
                continue;
            };
            let drawn = m.of_type(&[n::BOUND]).any(|r| match &r.body {
                Body::Bound {
                    sketch, patch: p, ..
                } => *p == patch && m.type_of(*sketch) == Some(n::SKETCH),
                _ => false,
            });
            patches.push((patch, (!drawn).then_some(section)));
        }
        if points > 0 {
            not.push(format!(
                "{} a point",
                if points == 1 {
                    "one of its sections is".to_string()
                } else {
                    format!("{points} of its sections are")
                }
            ));
        }
        if !conditions.is_empty() {
            not.push(format!(
                "its faces leave a section in a given direction ({}; 0 would be free)",
                conditions.join(", ")
            ));
        }
        if !not.is_empty() {
            return Err(format!(
                "{}, which SolidCraft's loft does not have",
                not.join("; ")
            ));
        }
        if patches.len() < 2 {
            return Err("it has fewer than two sections".into());
        }
        let operation = self.operation(properties, 1)?;

        let mut out: Vec<LoftSection> = Vec::new();
        let mut first: Option<Built> = None;
        let mut bbox = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        let mut holes: Option<usize> = None;
        let mut outlines: Vec<Vec<bool>> = Vec::new();
        let mut drawn: Vec<(Step, usize, f64)> = Vec::new();
        for (place, &(patch, model)) in patches.iter().enumerate() {
            let bounds: Vec<(u32, &[u32])> = m
                .of_type(&[n::BOUND])
                .filter_map(|r| match &r.body {
                    Body::Bound {
                        loops,
                        sketch,
                        patch: p,
                        ..
                    } if *p == patch => Some((*sketch, loops.as_slice())),
                    _ => None,
                })
                .collect();
            let (slot, st) = match (model, bounds.first()) {
                (Some(section), _) => {
                    let (st, sketch, off) = self.section_of_the_model(section, name, place + 1)?;
                    drawn.push((sketch, place + 1, off));
                    (None, st)
                }
                (None, Some(&(sketch, _))) => {
                    let slot = self.need_sketch(sketch)?;
                    (Some(slot), std::mem::take(&mut self.sketches[slot]))
                }
                (None, None) => {
                    return Err(format!(
                        "the profile of its section {} was not found",
                        place + 1
                    ))
                }
            };
            let mut b = Built::new(name, Kind::Loft);
            b.sketch = st.number;
            let frame = st.frame();
            b.frame = Some(frame);
            let profiles = self.profiles(&st, &bounds, &mut b);
            // the pieces of its outline, round or straight; pieces of one circle are one
            let mut round: Vec<bool> = Vec::new();
            let mut outer: Vec<Vec<Piece>> = st.given.iter().map(|l| l.pieces.clone()).collect();
            for &l in bounds.iter().flat_map(|(_, loops)| *loops) {
                if let Some(Body::Loop { items, outer: true }) =
                    m.get_as(l, n::LOOP).map(|r| &r.body)
                {
                    let read = self.profile_loop(&st, items, &mut HashMap::new(), "profile");
                    outer.extend(read.ok().map(|(pieces, _)| pieces));
                }
            }
            for pieces in &outer {
                let mut last: Option<(V2, f64)> = None;
                for piece in pieces {
                    let circle = match piece {
                        Piece::Arc { c, r, .. } => Some((*c, *r)),
                        Piece::Line(..) => None,
                        // (a spline or an ellipse: round, and never one piece with its neighbour)
                        Piece::Free { .. } => Some(([f64::NAN; 2], f64::NAN)),
                    };
                    let same = |a: (V2, f64), b: (V2, f64)| {
                        hypot(a.0[0] - b.0[0], a.0[1] - b.0[1]) <= 1e-7 * a.1.max(1.0)
                            && (a.1 - b.1).abs() <= 1e-7 * a.1.max(1.0)
                    };
                    if !matches!((circle, last), (Some(a), Some(b)) if same(a, b)) {
                        round.push(circle.is_some());
                    }
                    last = circle;
                }
                // the outline is closed: its last piece may go on in its first
                if round.len() > 1 {
                    if let (Some(Piece::Arc { c, r, .. }), Some(b)) = (pieces.first(), last) {
                        let a = (*c, *r);
                        if hypot(a.0[0] - b.0[0], a.0[1] - b.0[1]) <= 1e-7 * a.1.max(1.0)
                            && (a.1 - b.1).abs() <= 1e-7 * a.1.max(1.0)
                        {
                            round.pop();
                        }
                    }
                }
            }
            outlines.push(round);
            let sketch_name = st.name.clone();
            if let Some(slot) = slot {
                self.sketches[slot] = st;
            }
            let profiles = profiles.map_err(|why| format!("{why} (section {})", place + 1))?;
            if b.slivers > 0 {
                return Err(format!(
                    "{} of the regions of sketch {sketch_name} are too thin to tell whether they belong to its section {}",
                    b.slivers,
                    place + 1
                ));
            }
            if out.iter().any(|s| s.sketch == sketch_name) {
                return Err(format!(
                    "two of its sections are drawn in one sketch ({sketch_name})"
                ));
            }
            if b.outer.len() != 1 {
                return Err(format!(
                    "its section {} is not one outline (it has {} in sketch {sketch_name})",
                    place + 1,
                    b.outer.len()
                ));
            }
            if *holes.get_or_insert(b.holes.len()) != b.holes.len() {
                return Err("its sections do not have the same number of holes".into());
            }
            for p in b.outer.iter().flatten() {
                let w = frame.world(p[0], p[1], 0.0);
                for i in 0..3 {
                    bbox[0][i] = bbox[0][i].min(w[i]);
                    bbox[1][i] = bbox[1][i].max(w[i]);
                }
            }
            out.push(LoftSection {
                sketch: sketch_name,
                profiles,
            });
            first.get_or_insert(b);
        }
        // SolidCraft's loft joins the points of two pieces by the curves' own parameters,
        // Inventor's by the length along them: the same for two lines and for two arcs of one
        // angle, not for a line and an arc (MAPPING.md "Loft")
        for (k, pair) in outlines.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            let alike = if a.len() == b.len() {
                let n = a.len();
                (0..n).any(|turn| {
                    (0..n).all(|i| a[i] == b[(i + turn) % n])
                        || (0..n).all(|i| a[i] == b[(n + turn - i) % n])
                })
            } else {
                !a.iter().chain(b).any(|round| *round)
            };
            if !alike {
                return Err(format!(
                    "between its sections {} and {} a straight piece of one outline faces a round \
                     piece of the other (the outlines have {} and {} pieces): SolidCraft's loft \
                     joins the points of such pieces otherwise than Inventor's, and the body \
                     would not be the file's",
                    k + 1,
                    k + 2,
                    a.len(),
                    b.len()
                ));
            }
        }
        let Some(mut b) = first else {
            return Err("it has no sections".into());
        };
        b.operation = Some(operation);
        b.bbox = Some(bbox);
        b.order = self.built.len() + 1;
        self.built.push((number, b));
        if matches!(operation, Operation::New | Operation::Join) {
            for c in corners(&bbox) {
                self.grow(c);
            }
        }
        for (sketch, place, off) in drawn {
            let Step::Sketch(Sketch { name: own, .. }) = &sketch else {
                continue;
            };
            let message = format!(
                "section {place} of {name} is taken from the model (a face or edges of the body, \
                 or curves of a 3D sketch); its outline is drawn as fixed curves in sketch {own}, \
                 which does not follow the model{}",
                match off > 0.0 {
                    true => format!(" (its splines are within {} mm of the true curves)", num(off)),
                    false => String::new(),
                }
            );
            self.out.steps.push(sketch);
            self.lose("degraded", name, message, "loft-section");
        }
        self.out.steps.push(Step::Loft(Loft {
            name: name.to_string(),
            sections: out,
            operation,
        }));
        Ok(())
    }

    /// The section number `place` of the loft `name`, taken from the model: the outline the
    /// store of sketch curves keeps of it, in a sketch of its own, and how far (mm) its splines
    /// may be off (FORMAT.md, MAPPING.md "Loft").
    fn section_of_the_model(
        &self,
        section: u32,
        name: &str,
        place: usize,
    ) -> R<(SketchState, Step, f64)> {
        let what = format!("its section {place} is taken from the model");
        let id = self
            .m
            .section_outline(section)
            .ok_or_else(|| format!("{what}, and the node of its outline could not be read"))?;
        let (parsed, node) = self.store_of_curves().map_err(|why| {
            format!("{what}; its outline is in the part's store of curves, {why}")
        })?;
        let wires = crate::brep::wires(parsed, node, id)
            .ok_or_else(|| format!("{what}, and its outline could not be read"))?;
        let [wire] = wires.as_slice() else {
            return Err(format!("{what}, and its outline is not one loop"));
        };
        let frame = crate::closed::plane(wire)
            .ok_or_else(|| format!("{what}, and its outline spans no plane"))?;
        let made = crate::closed::outline(wire, &frame, |curve| {
            Self::flat_spline(curve, frame, true)
        })
        .map_err(|why| format!("{what}; {why}"))?;
        let mut st = SketchState {
            name: format!("{name}_section{place}"),
            frame: Some(frame),
            emitted: true,
            ..SketchState::default()
        };
        for (id, piece) in &made.pieces {
            st.set_shape(id, crate::closed::shape(piece));
        }
        let pieces = made.pieces.into_iter().map(|(_, piece)| piece).collect();
        st.given = vec![regions::Loop { pieces, outer: true }];
        let sketch = Step::Sketch(Sketch {
            name: st.name.clone(),
            plane: SketchPlane::Free,
            frame,
            items: made.items,
            wires: Vec::new(),
            shown: Some(false),
        });
        Ok((st, sketch, made.off))
    }

    fn prop(&self, properties: &[u32], i: usize, type_id: &str) -> Option<&'a Record> {
        let number = *properties.get(i)?;
        if number == 0 {
            return None;
        }
        self.m.get_as(number, type_id)
    }

    /// Writes one closed outline of a text as the lines and splines it is stored as, end to
    /// end. `counters`: the lines, splines and points made so far.
    fn text_outline(
        &mut self,
        st: &mut SketchState,
        outline: u32,
        counters: [&mut usize; 3],
    ) -> R<()> {
        let Some(Body::TextOutline { curves, .. }) =
            self.m.get_as(outline, n::TEXT_OUTLINE).map(|r| &r.body)
        else {
            return Err("it could not be read".into());
        };
        let [lines, splines, linked] = counters;
        let frame = st.frame();
        // a point of the part (cm) in the stored sketch (cm)
        let flat = |p: &V3| -> R<V2> {
            let [x, y, z] = frame.local(p.map(|v| v * 10.0));
            if z.abs() > 1e-5 {
                return Err(format!("it lies {} mm off the sketch plane", num(z.abs())));
            }
            Ok([x / 10.0, y / 10.0])
        };
        let mut made: Vec<(Vec<V2>, Option<(usize, &[f64])>)> = Vec::new();
        for curve in curves {
            made.push(match curve {
                n::OutlineCurve::Line(a, b) => (vec![flat(a)?, flat(b)?], None),
                n::OutlineCurve::Spline {
                    degree,
                    knots,
                    points,
                } => (
                    points.iter().map(flat).collect::<R<_>>()?,
                    Some((*degree, knots)),
                ),
            });
        }
        // a curve without length joins nothing
        let long = |p: &[V2]| {
            p.iter()
                .any(|q| hypot(q[0] - p[0][0], q[1] - p[0][1]) > 1e-9)
        };
        made.retain(|(p, _)| p.len() > 1 && long(p));
        let count = made.len();
        for (i, (points, _)) in made.iter().enumerate() {
            let (end, next) = (points[points.len() - 1], made[(i + 1) % count].0[0]);
            if hypot(end[0] - next[0], end[1] - next[1]) > 1e-7 {
                return Err("it is not closed".into());
            }
        }
        if made.is_empty() {
            return Err("it has no curves".into());
        }
        let mm = |p: V2| [p[0] * 10.0, p[1] * 10.0];
        let mut pieces = Vec::new();
        let mut ends: [Option<String>; 2] = [None, None];
        for (i, (points, spline)) in made.iter().enumerate() {
            let (first, last) = (points[0], points[points.len() - 1]);
            let place = |known: Option<&String>, p: V2| match known {
                Some(id) => Place::Id(id.clone()),
                None => Place::At(st.at(p[0], p[1])),
            };
            let from = place(ends[1].as_ref(), first);
            let closing = if i + 1 == count && i > 0 {
                ends[0].as_ref()
            } else {
                None
            };
            let to = place(closing, last);
            let (id, start, end) = match spline {
                None => {
                    *lines += 1;
                    let id = format!("l{lines}");
                    let item = Item::Line {
                        id: id.clone(),
                        a: from,
                        b: to,
                        ends: [st.at(first[0], first[1]), st.at(last[0], last[1])],
                        construction: false,
                    };
                    self.items().push(item);
                    let shape = Shape::Segment(mm(first), mm(last));
                    st.set_shape(&id, shape);
                    pieces.push(Piece::Line(mm(first), mm(last)));
                    let ends = [format!("{id}.start"), format!("{id}.end")];
                    let [start, end] = ends;
                    (id, start, end)
                }
                Some((degree, knots)) => {
                    *splines += 1;
                    let id = format!("s{splines}");
                    let mut named = Vec::new();
                    let placed = points
                        .iter()
                        .enumerate()
                        .map(|(k, p)| {
                            let at = st.at(p[0], p[1]);
                            let place = match k {
                                0 => from.clone(),
                                _ if k + 1 == points.len() => to.clone(),
                                _ => Place::At(at),
                            };
                            named.push(match &place {
                                Place::Id(known) => known.clone(),
                                Place::At(_) => {
                                    *linked += 1;
                                    format!("p{linked}")
                                }
                            });
                            (place, at)
                        })
                        .collect();
                    let item = Item::Spline {
                        id: id.clone(),
                        degree: *degree,
                        knots: knots.to_vec(),
                        weights: Vec::new(),
                        points: placed,
                        construction: false,
                    };
                    self.items().push(item);
                    let curve = Nurbs {
                        degree: *degree,
                        knots: knots.to_vec(),
                        weights: Vec::new(),
                        points: points.iter().map(|&p| mm(p)).collect(),
                    };
                    let curve = Rc::new(Flat::new(curve));
                    st.set_shape(&id, Shape::Free(curve.clone()));
                    pieces.push(Piece::whole(&curve));
                    let last = named.pop().unwrap_or_default();
                    (id, named.swap_remove(0), last)
                }
            };
            st.ids.entry(outline).or_insert(id);
            if i == 0 {
                ends[0] = Some(start);
            }
            ends[1] = Some(end);
        }
        st.outlines.insert(outline, pieces);
        Ok(())
    }

    /// Says what became of a text in a sketch: its outlines, when a profile names them.
    fn text_said(&mut self, st: &SketchState, text: u32, words: &str) {
        let words = plain_words(words);
        let (severity, became) = if self.outlined.contains(&text) {
            (
                "degraded",
                "is kept as its outlines (lines and splines); its words, font and frame can no longer be edited",
            )
        } else {
            ("dropped", "is not carried over; no feature uses it")
        };
        self.lose(
            severity,
            &st.name,
            format!("the text \"{words}\" in sketch {} {became}", st.name),
            "sketch-text",
        );
    }

    /// An extrude, a revolve or a coil: finds the sketch of its profile and converts it on that.
    fn profiled(&mut self, number: u32, properties: &[u32], name: &str, kind: Kind) -> R<()> {
        let m = self.m;
        // a plate names curves of the model; a node of its own ties them to the patch
        let tied = |section: u32| {
            m.of_type(&[n::LOFT_SECTION_PATCH])
                .find_map(|r| match r.body {
                    Body::LoftSectionPatch { section: s, patch } if s == section => Some(patch),
                    _ => None,
                })
        };
        if kind == Kind::Plate && properties.first().and_then(|&p| tied(p)).is_none() {
            if self.m.type_of(properties[4]) == Some(n::CONTOUR) {
                return self.contour_flange(number, properties, name);
            }
            return self.flange(number, properties, name);
        }
        let patch = properties
            .iter()
            .copied()
            .find(|&p| p != 0 && m.type_of(p) == Some(n::PATCH))
            .or_else(|| (kind == Kind::Plate).then(|| tied(properties[0]))?)
            .unwrap_or(0);
        let bounds: Vec<(u32, &[u32])> = m
            .of_type(&[n::BOUND])
            .filter_map(|r| match &r.body {
                Body::Bound {
                    loops,
                    sketch,
                    patch: p,
                    ..
                } if *p == patch => Some((*sketch, loops.as_slice())),
                _ => None,
            })
            .collect();
        let Some(&(sketch, _)) = bounds.first() else {
            if let (Some((sketch, id)), Kind::Extrude | Kind::Revolve) =
                (m.closed_from_open(patch), kind)
            {
                return self.closed_at_the_solid(number, properties, name, kind, sketch, id);
            }
            return Err("its profile was not found".into());
        };
        let slot = self.need_sketch(sketch)?;
        let st = std::mem::take(&mut self.sketches[slot]);
        let result = match kind {
            Kind::Revolve => self.revolve_on(&st, number, properties, name, &bounds),
            Kind::Coil => self.coil_on(&st, number, properties, name, &bounds),
            Kind::Emboss => self.emboss_on(&st, number, properties, name, &bounds),
            Kind::Plate => self.plate_on(&st, number, properties, name, &bounds),
            _ => self.extrude_on(&st, number, properties, name, &bounds),
        };
        self.sketches[slot] = st;
        result
    }

    /// An extrude or a revolve of the open curves of the sketch number `drawn`, which Inventor
    /// closed at the faces of the solid: the closed outline is the body `id` of the store of
    /// sketch curves, drawn into a sketch of its own (FORMAT.md, MAPPING.md "Profiles closed
    /// at the solid").
    fn closed_at_the_solid(
        &mut self,
        number: u32,
        properties: &[u32],
        name: &str,
        kind: Kind,
        drawn: u32,
        id: i32,
    ) -> R<()> {
        let slot = self.need_sketch(drawn)?;
        let (source, frame) = (self.sketches[slot].name.clone(), self.sketches[slot].frame());
        let what = "its profile is open in the sketch and closed at the faces of the solid";
        let (parsed, node) = self
            .store_of_curves()
            .map_err(|why| format!("{what}; its outline is in the part's store of curves, {why}"))?;
        let wires = crate::brep::wires(parsed, node, id)
            .ok_or_else(|| format!("{what}; its outline could not be read"))?;
        let [wire] = wires.as_slice() else {
            return Err(format!("{what}; its outline is not one loop"));
        };
        let normal = cross(frame.x, frame.y);
        let mut st = SketchState {
            number: drawn,
            name: format!("{name}_profile"),
            frame: Some(frame),
            flip: dot(normal, frame.normal) < 0.0,
            emitted: true,
            ..SketchState::default()
        };
        let made = crate::closed::outline(wire, &frame, |curve| {
            Self::flat_spline(curve, frame, true)
        })
        .map_err(|why| format!("{what}; {why}"))?;
        for (id, piece) in &made.pieces {
            st.set_shape(id, crate::closed::shape(piece));
        }
        let pieces = made.pieces.into_iter().map(|(_, piece)| piece).collect();
        st.given = vec![regions::Loop { pieces, outer: true }];
        let sketch = Step::Sketch(Sketch {
            name: st.name.clone(),
            plane: SketchPlane::Free,
            frame: Frame { normal, ..frame },
            items: made.items,
            wires: Vec::new(),
            shown: Some(false),
        });
        let at = self.out.steps.len();
        self.out.steps.push(sketch);
        let result = match kind {
            Kind::Revolve => self.revolve_on(&st, number, properties, name, &[]),
            _ => self.extrude_on(&st, number, properties, name, &[]),
        };
        if result.is_err() {
            self.out.steps.truncate(at);
            return result;
        }
        self.lose(
            "degraded",
            name,
            format!(
                "the profile of {name} is open in sketch {source} and closed at the faces of the \
                 solid; its closed outline is drawn as fixed curves in sketch {}, which does not \
                 follow {source} or the solid{}",
                st.name,
                match made.off > 0.0 {
                    true => format!(" (its splines are within {} mm of the true curves)", num(made.off)),
                    false => String::new(),
                }
            ),
            "open-profile",
        );
        Ok(())
    }

    /// A sheet metal plate: its profile, as thick as the sheet (FORMAT.md "Sheet metal
    /// plate", MAPPING.md "Sheet metal plate").
    fn plate_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
    ) -> R<()> {
        if (9..15).any(|i| properties.get(i).is_some_and(|&p| p != 0)) {
            return Err("a bend joins it to the plate before it, which is not carried over".into());
        }
        // 2: half of the sheet on each side
        let side = match properties.get(2).and_then(|&p| self.m.get(p)).map(|r| &r.body) {
            Some(Body::Boolean { value }) => *value as u32,
            Some(Body::Enum { value }) if *value <= 2 => *value,
            _ => return Err("the side of its sketch it lies on is not understood".into()),
        };
        // up to 2010 or so the node ends before the operation: a plate that names what it
        // meets joins it
        let operation = match properties.len() > 16 {
            true => self.operation(properties, 16)?,
            false if properties.get(4).is_some_and(|&p| p != 0) => Operation::Join,
            false => Operation::New,
        };
        let sheet = properties.get(3).copied().unwrap_or(0);
        let distance = self.parameter(sheet).map(str::to_string);
        let distance = distance.ok_or("its thickness has no parameter")?;
        let d = self.parameter_value(sheet).unwrap_or(0.0) * 10.0;
        if d <= 0.0 {
            return Err("its thickness is not above 0".into());
        }
        let frame = st.frame();
        let along = match self.prop(properties, 1, n::DIRECTION).map(|r| &r.body) {
            Some(Body::Direction { along }) => dot(*along, frame.normal),
            _ => 0.0,
        };
        if along.abs() < 1.0 - 1e-9 {
            return Err("its direction is not that of its sketch".into());
        }
        let mut b = Built::new(name, Kind::Extrude);
        b.sketch = st.number;
        b.frame = Some(frame);
        let profiles = self.profiles(st, bounds, &mut b)?;
        b.operation = Some(operation);
        b.sign = if side == 1 { -1 } else { 1 } * along.signum() as i32;
        let direction = if side == 2 {
            Direction::Symmetric
        } else if (b.sign < 0) != st.flip {
            Direction::Negative
        } else {
            Direction::Positive
        };
        b.exact_range = true;
        (b.low, b.high) = match side {
            2 => (-d / 2.0, d / 2.0),
            _ if b.sign < 0 => (-d, 0.0),
            _ => (0.0, d),
        };
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch: st.name.clone(),
            profiles,
            operation,
            direction,
            distance: Some(distance),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        self.keep_extrude(number, b, &frame, operation);
        Ok(())
    }

    /// What the plate of a flange is made from; `None` for a plate drawn in a sketch.
    fn flange_of(&self, properties: &[u32]) -> Option<&'a Body> {
        let section = properties.first().copied().filter(|&p| p != 0)?;
        self.m.of_type(&[n::FLANGE]).map(|r| &r.body).find(
            |b| matches!(b, Body::Flange { section: s, .. } if *s == section),
        )
    }

    /// The two ends (mm) of the stretch a flange with a width of its own runs along
    /// (FORMAT.md "Sheet metal flange"); none: its outline has the width.
    fn flange_stretch(&self, properties: &[u32]) -> R<Option<[V3; 2]>> {
        let list = properties
            .iter()
            .find_map(|&p| match &self.m.get_as(p, n::FLANGE_STRETCHES)?.body {
                Body::FlangeStretches { stretches } => Some(stretches.as_slice()),
                _ => None,
            });
        match list {
            None | Some([]) => Ok(None),
            Some([one]) => match self.m.get_as(*one, n::FLANGE_STRETCH).map(|r| &r.body) {
                Some(Body::FlangeStretch { ends, .. }) => Ok(Some(ends.map(|p| mul(p, 10.0)))),
                _ => Err("how wide it is could not be read".into()),
            },
            Some(_) => Err("it runs along a part of its edges, which is not carried over".into()),
        }
    }

    /// The edges a flange stands on, one item for each.
    fn flange_edges(&self, properties: &[u32]) -> Vec<u32> {
        let sets = properties
            .iter()
            .find_map(|&p| match &self.m.get_as(p, n::CORNER_TIE)?.body {
                Body::FlangeSets { sets } => Some(sets.as_slice()),
                _ => None,
            });
        let mut out = Vec::new();
        for &set in sets.unwrap_or_default() {
            let edges = match self.m.get_as(set, n::FLANGE_EDGES).map(|r| &r.body) {
                Some(Body::FlangeSet { edges }) => *edges,
                _ => continue,
            };
            if let Some(Body::EdgeCollection { items }) =
                self.m.get_as(edges, n::EDGE_COLLECTION).map(|r| &r.body)
            {
                out.extend(items);
            }
        }
        out
    }

    /// A contour flange that makes a sheet of its own: a chain of lines and arcs given a
    /// thickness and pulled along the sketch's normal (FORMAT.md "Sheet metal contour flange",
    /// MAPPING.md "Sheet metal contour flange").
    fn contour_flange(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let section = properties[0];
        let chain = m.of_type(&[n::CONTOUR_CHAIN]).find_map(|r| match r.body {
            Body::ContourChain { thickness, bound, section: s, side } if s == section => {
                Some((thickness, bound, side))
            }
            _ => None,
        });
        let Some((thickness, bound, side)) = chain else {
            return Err("it is a contour flange whose chain was not found".into());
        };
        let reach = m.of_type(&[n::CONTOUR_REACH]).find_map(|r| match r.body {
            Body::ContourReach { bound: b, distance, turned, symmetric } if b == bound => {
                Some((distance, turned, symmetric))
            }
            _ => None,
        });
        let Some(Body::Contour { radius }) = m.get_as(properties[4], n::CONTOUR).map(|r| &r.body)
        else {
            return Err("its bend radius was not found".into());
        };
        let truth = |p: u32| match m.get_as(p, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Ok(*value),
            _ => Err("a setting of it could not be read".to_string()),
        };
        let side = match m.get_as(side, n::PLATE_SIDE).map(|r| &r.body) {
            Some(Body::Enum { value }) if *value <= 2 => *value,
            _ => return Err("the side of its chain it lies on is not understood".into()),
        };
        let above = |p: u32, what: &str| match (self.parameter(p), self.parameter_value(p)) {
            (Some(text), Some(v)) if v > 0.0 => Ok((text.to_string(), v * 10.0)),
            _ => Err(format!("its {what} is not above 0")),
        };
        let (thickness, thick) = above(thickness, "thickness")?;
        let (radius, bent) = above(*radius, "bend radius")?;
        let given = match reach {
            Some((distance, turned, symmetric)) => {
                let (distance, far) = above(distance, "distance")?;
                Some((distance, far, truth(turned)?, truth(symmetric)?))
            }
            None => None,
        };

        let Some(Body::Bound { loops, sketch, .. }) = m.get_as(bound, n::PATH_BOUND).map(|r| &r.body)
        else {
            return Err("its chain could not be read".into());
        };
        let (&[one], sketch) = (loops.as_slice(), *sketch) else {
            return Err("its chain is not one chain of curves in one sketch".into());
        };
        if m.type_of(sketch) != Some(n::SKETCH) {
            return Err("its chain is not drawn in a 2D sketch".into());
        }
        let Some(Body::Loop { items, .. }) = m.get_as(one, n::LOOP).map(|r| &r.body) else {
            return Err("its chain could not be read".into());
        };
        let slot = self.need_sketch(sketch)?;
        let ps = &self.sketches[slot];
        let (pieces, _) = self.profile_loop(ps, items, &mut HashMap::new(), "chain")?;
        if pieces.iter().any(|p| matches!(p, Piece::Free { .. })) {
            return Err("its chain has a curve that is neither a line nor an arc".into());
        }
        let frame = ps.frame();
        let (distance, far, turned, symmetric) = match given {
            Some(given) => given,
            None => {
                let ([low, high], joined) = self.contour_width(number, &frame)?;
                let far = high - low;
                if joined {
                    let side = match side {
                        0 => chained::Side::Right,
                        1 => chained::Side::Left,
                        _ => chained::Side::Centre,
                    };
                    let section = chained::section(&pieces, bent, thick, side)?;
                    return self.joined_contour(number, name, section, frame, [low, high]);
                }
                // the width as the file says it, when it does so in one of its parameters
                let distance = properties
                    .get(3)
                    .filter(|&&p| self.parameter_value(p).is_some_and(|v| (v * 10.0 - far).abs() < 1e-4))
                    .and_then(|&p| self.parameter(p).map(str::to_string))
                    .unwrap_or_else(|| format!("{} mm", num(far)));
                if (low + high).abs() < 1e-4 {
                    (distance, far, false, true)
                } else if low.abs() < 1e-4 || high.abs() < 1e-4 {
                    (distance, far, high.abs() < 1e-4, false)
                } else {
                    return Err("it starts away from its sketch".into());
                }
            }
        };
        let curves = self.whole_curves(ps, items, &pieces, "chain")?;
        // SolidCraft walks along the curves in the order given, along one alone as it is drawn;
        // its sides are seen against its own normal
        let mut other = ps.flip;
        if let ([id], [piece]) = (&curves[..], &pieces[..]) {
            let drawn = ps.shapes.iter().find(|(i, _)| i == id).map(|(_, s)| s);
            other ^= match (drawn, piece) {
                (Some(Shape::Segment(a, _)), Piece::Line(p, q)) => {
                    let to = |v: &V2| hypot(a[0] - v[0], a[1] - v[1]);
                    to(q) < to(p)
                }
                (Some(Shape::Arc(..)), Piece::Arc { sweep, .. }) if !ps.flip => *sweep < 0.0,
                _ => return Err("the direction of its one curve is not sure".into()),
            };
        }
        let orientation = match (side, other) {
            (2, _) => "center",
            (0, false) | (1, true) => "side1",
            _ => "side2",
        };
        let step = Contour {
            name: name.to_string(),
            sketch: ps.name.clone(),
            curves,
            distance: if symmetric { format!("({distance}) / 2") } else { distance },
            orientation,
            reverse: !symmetric && turned != ps.flip,
            symmetric,
            rule: Rule {
                name: format!("{}{name}", self.param_prefix),
                thickness,
                radius,
                k_factor: None,
                relief: None,
            },
        };
        let ends = match (symmetric, turned) {
            (true, _) => [-far / 2.0, far / 2.0],
            (false, true) => [-far, 0.0],
            (false, false) => [0.0, far],
        };
        let mut grown: Vec<V3> = Vec::new();
        for piece in &pieces {
            for k in 0..=8 {
                let p = piece.at(k as f64 / 8.0);
                for d in [[-thick, 0.0], [thick, 0.0], [0.0, -thick], [0.0, thick]] {
                    grown.extend(ends.map(|h| frame.world(p[0] + d[0], p[1] + d[1], h)));
                }
            }
        }
        self.out.steps.push(Step::Contour(step));
        for p in grown {
            self.grow(p);
        }
        if let Some([body]) = self.bodies_named(properties).as_deref() {
            self.sheets.insert(*body, None);
            self.sheet_from.insert(*body, (number, true));
        }
        self.lose_k_factor(name, name);
        self.tie_bends(properties, name);
        let mut built = Built::new(name, Kind::Plate);
        built.operation = Some(Operation::New);
        self.built.push((number, built));
        Ok(())
    }

    /// From where to where along the normal of its sketch a contour flange without a distance of
    /// its own goes, as the solid stored after its step shows it, and whether there was a sheet
    /// before it (FORMAT.md "Sheet metal contour flange").
    fn contour_width(&self, number: u32, frame: &Frame) -> R<([f64; 2], bool)> {
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the sheet with it cannot be read from the file ({why})"))?;
        let old: Vec<V3> = around.before.iter().flat_map(|s| s.points.iter().copied()).collect();
        let mut range = [f64::INFINITY, f64::NEG_INFINITY];
        for p in around.after.iter().flat_map(|s| &s.points) {
            if old.iter().all(|q| long(sub(*p, *q)) > 1e-4) {
                let h = dot(sub(*p, frame.origin), frame.normal);
                range = [range[0].min(h), range[1].max(h)];
            }
        }
        if range[1] - range[0] < 1e-4 {
            return Err("how wide it is could not be read from the solid stored after it".into());
        }
        Ok((range, !old.is_empty()))
    }

    /// A contour flange that starts at an edge of the sheet: its section pulled over its width
    /// and joined to the sheet.
    fn joined_contour(
        &mut self,
        number: u32,
        name: &str,
        section: chained::Section,
        frame: Frame,
        [low, high]: [f64; 2],
    ) -> R<()> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so the sheet it is joined to is \
                        not the one the file had"
                .into());
        }
        let normal = cross(frame.x, frame.y);
        let start = if dot(normal, frame.normal) > 0.0 { low } else { high };
        let plane = Frame {
            origin: frame.world(0.0, 0.0, start),
            x: frame.x,
            y: frame.y,
            normal,
        };
        let sketch = format!("{name}_sketch");
        self.out.steps.push(Step::Sketch(Sketch {
            name: sketch.clone(),
            plane: SketchPlane::Free,
            frame: plane,
            items: section.items,
            wires: Vec::new(),
            shown: Some(false),
        }));
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch,
            profiles: vec![section.inside],
            operation: Operation::Join,
            direction: Direction::Positive,
            distance: Some(format!("{} mm", num(high - low))),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        for p in &section.outline {
            for h in [low, high] {
                self.grow(frame.world(p[0], p[1], h));
            }
        }
        // an end as wide as the sheet lies flush with it on both sides
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        if let Ok(around) = &*self.around_of(index) {
            let is_there = |p: V3| {
                let mut old = around.before.iter().flat_map(|s| &s.points);
                old.any(|q| long(sub(*q, p)) < 1e-4)
            };
            for [p, q] in section.ends {
                let at = |p: V2, h: f64| frame.world(p[0], p[1], h);
                let sides = [low, high].map(|h| [at(p, h), at(q, h)]);
                if sides.iter().flatten().all(|&p| is_there(p)) {
                    self.seams.extend(sides);
                }
            }
        }
        let mut b = Built::new(name, Kind::Plate);
        b.frame = Some(frame);
        b.outer = vec![section.outline];
        (b.low, b.high) = (low, high);
        b.exact_range = true;
        b.operation = Some(Operation::Join);
        self.built.push((number, b));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is carried over as an extrude of its section: it does not follow the \
                 curves of its sketch, the sheet's thickness, its bend radius or the edge it \
                 starts at"
            ),
            "contour-as-extrude",
        );
        Ok(())
    }

    /// The curves of the sketch `ps` that the chain `items`, its `pieces`, runs along, each of
    /// them whole. `what`: the chain's name in a loss.
    fn whole_curves(
        &self,
        ps: &SketchState,
        items: &[u32],
        pieces: &[Piece],
        what: &str,
    ) -> R<Vec<String>> {
        let mut ids: Vec<String> = Vec::new();
        for (&item, piece) in items.iter().zip(pieces) {
            let node = match self.m.get_as(item, n::ENTITY_REFERENCE).map(|r| &r.body) {
                Some(Body::EntityReference { entity, .. }) => {
                    self.sketch_curve(ps.number, *entity)
                }
                _ => None,
            };
            let Some(id) = node.and_then(|node| ps.ids.get(&node)) else {
                return Err(format!(
                    "a curve of its {what} was not found in sketch {}",
                    ps.name
                ));
            };
            let whole = ps
                .shapes
                .iter()
                .find(|(i, _)| i == id)
                .is_some_and(|(_, shape)| {
                    let near2 = |a: V2, b: V2, size: f64| {
                        hypot(a[0] - b[0], a[1] - b[1]) <= 1e-7 * size.max(1.0)
                    };
                    match (shape.clone(), piece.clone()) {
                        (Shape::Free(c), Piece::Free { from, to, .. }) => {
                            let (lo, hi) = c.range();
                            (from.min(to) - lo).abs() <= 1e-9 * (hi - lo)
                                && (from.max(to) - hi).abs() <= 1e-9 * (hi - lo)
                        }
                        (Shape::Segment(a, b), Piece::Line(p, q)) => {
                            let size = hypot(a[0] - b[0], a[1] - b[1]);
                            (near2(a, p, size) && near2(b, q, size))
                                || (near2(a, q, size) && near2(b, p, size))
                        }
                        (Shape::Circle(..), Piece::Arc { sweep, .. }) => {
                            (sweep.abs() - TAU).abs() < 1e-9
                        }
                        (Shape::Arc(_, _, from, to), Piece::Arc { sweep, .. }) => {
                            (sweep.abs() - (to - from)).abs() < 1e-7
                        }
                        _ => false,
                    }
                });
            if !whole {
                return Err(format!(
                    "its {what} runs along only a piece of a curve of sketch {}, and a \
                     {what} is given as whole curves",
                    ps.name
                ));
            }
            if ids.contains(id) {
                return Err(format!(
                    "its {what} runs along a curve of sketch {} more than once",
                    ps.name
                ));
            }
            ids.push(id.clone());
        }
        if ids.is_empty() {
            return Err(format!("its {what} is empty"));
        }
        Ok(ids)
    }

    /// The body a sheet metal plate names without a list, as older releases do.
    fn plate_body(&self, properties: &[u32]) -> Option<u32> {
        let first = *properties.first()?;
        if self.m.type_of(first) != Some(n::PLATE_SECTION) {
            return None;
        }
        properties
            .iter()
            .copied()
            .find(|&p| p != 0 && self.m.type_of(p) == Some(n::BODY))
    }

    /// The body a fold bends.
    fn fold_body(&self, properties: &[u32]) -> Option<u32> {
        if self.prop(properties, 0, n::PATCH).is_some() {
            return self.one_body(properties, 8);
        }
        self.prop(properties, 0, n::FOLD_POSITION)?;
        let named = *properties.get(7)?;
        if self.m.type_of(named) == Some(n::BODY) {
            return Some(named);
        }
        self.one_body(properties, 7)
    }

    /// The flange carried over whose bend or corner `f` is.
    fn made_with_a_flange(&self, f: &Record) -> Option<String> {
        let (class, _) = self.tree.get(&f.number)?;
        if !kinds::is_bend_or_corner(class) {
            return None;
        }
        let Body::Feature { properties } = &f.body else {
            return None;
        };
        properties
            .iter()
            .find_map(|p| self.flange_ties.get(p))
            .cloned()
    }

    /// The outline of a flange's flat part, a rectangle (mm).
    fn flange_outline(&self, planes: &[u32], corners: &[u32]) -> R<[V3; 4]> {
        let frame = planes
            .iter()
            .rev()
            .find_map(|&p| match self.m.get_as(p, n::PLANE)?.body {
                Body::Plane { origin, dir_u, dir_v } => Some((origin, dir_u, dir_v)),
                _ => None,
            })
            .ok_or("the plane of its outline could not be read")?;
        let outline: Vec<V3> = corners
            .iter()
            .filter_map(|&c| self.point(c))
            .map(|p| {
                let at = add(frame.0, add(mul(frame.1, p.x), mul(frame.2, p.y)));
                mul(at, 10.0)
            })
            .collect();
        <[V3; 4]>::try_from(outline)
            .ok()
            .filter(|_| corners.len() == 4)
            .ok_or_else(|| "its outline is not a rectangle".into())
    }

    /// A straight edge a flange stands on, as it was before it (`edges`), and its direction.
    fn flange_edge(&self, edges: &[IdEdge], item: u32) -> R<(IdEdge, V3)> {
        let Some(Body::EdgeItem { ids }) = self.m.get_as(item, n::EDGE_ITEM).map(|r| &r.body)
        else {
            return Err("an edge it stands on could not be read".into());
        };
        let on: Vec<&IdEdge> = edges.iter().filter(|e| ids.contains(&e.id)).collect();
        let [on] = on[..] else {
            return Err("an edge it stands on was not found in the body before it".into());
        };
        let along = unit(sub(on.end, on.start))
            .ok()
            .filter(|_| matches!(on.curve, Curve::Line { .. }))
            .ok_or("an edge it stands on is not straight")?;
        Ok((on.clone(), along))
    }

    /// A flat piece with four corners, pulled along `out` by `thick` (mm, and as an expression).
    fn slab(
        &mut self,
        number: u32,
        name: &str,
        corners: [V3; 4],
        out: V3,
        (thick, expression): (f64, &str),
        operation: Operation,
    ) -> R<()> {
        let x = unit(sub(corners[1], corners[0]))?;
        let frame = Frame { origin: corners[0], x, y: cross(out, x), normal: out };
        let flat = corners.map(|p| {
            let v = sub(p, corners[0]);
            [dot(v, frame.x), dot(v, frame.y)]
        });
        let inside = [0, 1].map(|i| flat.iter().map(|p| p[i]).sum::<f64>() / 4.0);
        let sketch = format!("{name}_sketch");
        self.out.steps.push(Step::Sketch(Sketch {
            name: sketch.clone(),
            plane: SketchPlane::Free,
            frame: frame.clone(),
            items: joining::polygon(&flat),
            wires: Vec::new(),
            shown: Some(false),
        }));
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch,
            profiles: vec![inside],
            operation,
            direction: Direction::Positive,
            distance: Some(expression.to_string()),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        if operation != Operation::Cut {
            for p in corners {
                self.grow(p);
                self.grow(add(p, mul(out, thick)));
            }
        }
        let mut b = Built::new(name, Kind::Plate);
        b.frame = Some(frame);
        b.outer = vec![flat.to_vec()];
        (b.low, b.high) = (0.0, thick);
        b.exact_range = true;
        b.operation = Some(operation);
        self.built.push((number, b));
        Ok(())
    }

    /// A flange that is not turned: a plate beside the sheet, one thickness off it, that a bend
    /// of its own joins to it later (FORMAT.md "Sheet metal flange", MAPPING.md the same).
    fn level_flange(
        &mut self,
        number: u32,
        name: &str,
        thickness: u32,
        edge: u32,
        planes: &[u32],
        corners: &[u32],
    ) -> R<()> {
        let thick = self.parameter_value(thickness).unwrap_or(0.0) * 10.0;
        let expression = self.parameter(thickness).map(str::to_string);
        let expression = expression.filter(|_| thick > 0.0).ok_or("its thickness is not above 0")?;
        let outline = self.flange_outline(planes, corners)?;
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let edges = (self.edges_then)(Some(index)).map_err(|why| {
            format!("the edge it stands on cannot be read from the file ({why})")
        })?;
        let (on, along) = self.flange_edge(&edges, edge)?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the sheet at it cannot be read from the file ({why})"))?;
        let there = |solids: &[Solid], p: V3| {
            solids.iter().flat_map(|s| &s.points).any(|q| long(sub(*q, p)) < 1e-4)
        };
        // the side of its outline the plate lies on
        let square = unit(cross(sub(outline[1], outline[0]), sub(outline[2], outline[1])))
            .map_err(|_| "its outline is not a rectangle".to_string())?;
        let out = [square, mul(square, -1.0)];
        let out: Vec<V3> = out
            .into_iter()
            .filter(|&n| outline.iter().all(|&p| there(&around.after, add(p, mul(n, thick)))))
            .collect();
        let ([out], true) = (&out[..], outline.iter().all(|&p| there(&around.after, p))) else {
            return Err("the side of its outline it lies on was not found".into());
        };
        // the sheet's end, which the file already keeps cut back to where the bend starts
        let middle = mul(outline.iter().fold([0.0; 3], |a, &p| add(a, p)), 0.25);
        let away = sub(middle, on.start);
        let away = sub(away, mul(along, dot(away, along)));
        let way = unit(sub(away, mul(*out, dot(away, *out))))
            .map_err(|_| "its outline has no height".to_string())?;
        let ends = |s: &Solid| -> Vec<Vec<V3>> {
            let end = |f: &brep::Face| flat_side(s, f).is_some_and(|n| dot(n, way) > 1.0 - 1e-9);
            s.faces.iter().filter(|f| end(f)).map(|f| corners_of(s, f)).collect()
        };
        let within = |p: &V3, by: f64| {
            let range = outline.iter().map(|q| dot(*q, along));
            let (low, high) = range.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
            (low - by..=high + by).contains(&dot(*p, along))
        };
        let behind = |p: &V3| dot(sub(on.start, *p), way);
        let beside = |p: &V3| dot(sub(*p, on.start), *out);
        let end: Vec<Vec<V3>> = around
            .after
            .iter()
            .flat_map(ends)
            .filter(|face| {
                face.iter().all(|p| {
                    within(p, 1e-4)
                        && behind(p) > 1e-4
                        && beside(p) < 1e-4
                        && beside(p) > -thick - 1e-4
                })
            })
            .collect();
        let [end] = &end[..] else {
            return Err("the sheet's end beside it was not found".into());
        };
        // its two corners on the side away from the plate, one thickness below the other two
        let mut foot: Vec<V3> = Vec::new();
        for p in end.iter().filter(|p| (beside(p) + thick).abs() < 1e-4) {
            if !foot.iter().any(|q| long(sub(*q, *p)) < 1e-4) {
                foot.push(*p);
            }
        }
        let [a, b] = foot[..] else {
            return Err("the sheet's end beside it is not a rectangle".into());
        };
        let back = mul(way, behind(&a));
        let past = [a, b, add(b, back), add(a, back)];
        let trim = format!("{name}_trim");
        self.slab(number, &trim, past, *out, (thick, &expression), Operation::Cut)?;
        self.slab(number, name, outline, *out, (thick, &expression), Operation::Join)?;
        // the plate stands for the feature, the cut goes with it
        let last = self.built.len() - 1;
        self.built[last].1.more.push(trim);
        self.built.swap(last - 1, last);
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is carried over as an extrude of its outline: it does not follow its \
                 height or the edge it stands on"
            ),
            "flange-as-extrude",
        );
        Ok(())
    }

    /// A flange on an edge of the sheet, with its bend (FORMAT.md "Sheet metal flange",
    /// MAPPING.md "Sheet metal flange").
    fn flange(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let Some(Body::Flange {
            height,
            angle,
            thickness,
            edge,
            planes,
            corners,
            radius,
            position,
            datum,
            ..
        }) = self.flange_of(properties)
        else {
            return Err("it is a flange whose definition was not found".into());
        };
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the edge it stands on cannot be \
                 picked on the body"
                    .into(),
            );
        }
        if (*position, *datum) == (0, 0) && self.parameter_value(*angle) == Some(0.0) {
            return self.level_flange(number, name, *thickness, *edge, planes, corners);
        }
        let position = match position {
            1 => "material_outside",
            2 => "inside",
            3 => "outside",
            4 => "tangent",
            _ => return Err("where its bend starts is not understood".into()),
        };
        let height_from = match datum {
            1 => "inner",
            2 => "outer",
            3 => "tangent",
            _ => return Err("where its height is measured from is not understood".into()),
        };
        let expression = |p: u32, what: &str| {
            let text = self.parameter(p).map(str::to_string);
            text.ok_or_else(|| format!("its {what} has no parameter"))
        };
        let turned = self.parameter_value(*angle).ok_or("its angle has no value")?;
        if turned.abs() < 1e-6 || turned.abs() > PI + 1e-6 {
            return Err("its angle is not one SolidCraft bends".into());
        }
        let named = expression(*angle, "angle")?;
        let angle = if turned < 0.0 { format!("-({named})") } else { named };
        let thick = self.parameter_value(*thickness).unwrap_or(0.0) * 10.0;
        if thick <= 0.0 {
            return Err("its thickness is not above 0".into());
        }
        let (height, thickness) = (expression(*height, "height")?, expression(*thickness, "thickness")?);
        if self.parameter_value(*radius).is_some_and(|r| r <= 0.0) {
            return Err("its bend radius is 0, which SolidCraft does not bend".into());
        }
        let radius = expression(*radius, "bend radius")?;
        let outline = self.flange_outline(planes, corners)?;
        // the edges it stands on, as they were before the flange: the one the outline is
        // drawn on, then the others
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let edges = (self.edges_then)(Some(index)).map_err(|why| {
            format!("the edge it stands on cannot be read from the file ({why})")
        })?;
        let straight = |item: u32| self.flange_edge(&edges, item);
        let (on, along) = straight(*edge)?;
        let away = |p: V3| {
            let p = sub(p, on.start);
            sub(p, mul(along, dot(p, along)))
        };
        // from the side of the outline at the edge to the one away from it
        let mut by_distance: Vec<V3> = outline.to_vec();
        by_distance.sort_by(|a, b| long(away(*a)).total_cmp(&long(away(*b))));
        let up = unit(sub(away(by_distance[3]), away(by_distance[0])))
            .map_err(|_| "its outline has no height".to_string())?;
        // the sheet's thickness at the edge says on which side of it the edge lies
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the body before it cannot be read from the file ({why})"))?;
        let is_there = |p: V3| {
            let mut points = around.before.iter().flat_map(|s| &s.points);
            points.any(|q| long(sub(*q, p)) < 1e-4)
        };
        let mut rises: Vec<V3> = Vec::new();
        for q in around.before.iter().flat_map(|s| &s.points) {
            let v = sub(*q, on.start);
            if (long(v) - thick).abs() > 1e-4
                || dot(v, along).abs() > 1e-4
                || !is_there(add(on.end, v))
            {
                continue;
            }
            let v = mul(v, 1.0 / thick);
            let lean = dot(v, up);
            if (lean.abs() - turned.abs().sin()).abs() < 1e-4 {
                rises.push(mul(v, lean.signum()));
            }
        }
        let [rise] = rises[..] else {
            return Err("the side of the sheet it rises to was not found".into());
        };
        // each edge as SolidCraft takes it: the one on the side the flange rises to
        let place = |on: &IdEdge, rise: V3| {
            let up = mul(rise, thick);
            let middle = mul(add(on.start, on.end), 0.5);
            if is_there(add(on.start, up)) && is_there(add(on.end, up)) {
                Some((add(middle, up), false))
            } else if is_there(sub(on.start, up)) && is_there(sub(on.end, up)) {
                Some((middle, true))
            } else {
                None
            }
        };
        let unknown_side = || "the side of the sheet it rises to was not found".to_string();
        let (first, on_the_side) = place(&on, rise).ok_or_else(unknown_side)?;
        let mut at = vec![first];
        for item in self.flange_edges(properties).into_iter().filter(|i| i != edge) {
            let (other, along) = straight(item)?;
            // two records may name the one edge
            if long(sub(other.start, on.start)) < 1e-4 && long(sub(other.end, on.end)) < 1e-4 {
                continue;
            }
            // the file's edges are all on the same side of the sheet, also where a part of it
            // lies another way
            let mut through: Vec<V3> = Vec::new();
            for q in around.before.iter().flat_map(|s| &s.points) {
                let v = sub(*q, other.start);
                if (long(v) - thick).abs() < 1e-4
                    && dot(v, along).abs() < 1e-4
                    && is_there(add(other.end, v))
                    && !through.iter().any(|w| long(sub(*w, v)) < 1e-4)
                {
                    through.push(v);
                }
            }
            let middle = mul(add(other.start, other.end), 0.5);
            at.push(match through[..] {
                [_] if on_the_side => middle,
                [through] => add(middle, through),
                _ => place(&other, rise).ok_or_else(unknown_side)?.0,
            });
        }
        // where along the edge it runs
        let length = long(sub(on.end, on.start));
        let stretch = self.flange_stretch(properties)?.map(Vec::from);
        let wide = stretch.as_deref().unwrap_or(&outline);
        let spans: Vec<f64> = wide.iter().map(|&p| dot(sub(p, on.start), along)).collect();
        let from = spans.iter().copied().fold(f64::INFINITY, f64::min);
        let to = spans.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut setback = [from, length - to];
        if to - from < 1e-4 || setback.iter().all(|s| s.abs() < 1e-4) {
            setback = [0.0; 2];
        } else if setback.iter().any(|&s| s < -1e-4) {
            return Err("it runs on past the edge it stands on, which is not carried over".into());
        } else if at.len() > 1 {
            return Err("it runs along a part of its edges, which is not carried over".into());
        } else {
            // SolidCraft measures from where the edge ended before a bend took its end
            let inside = |s: &Step| !matches!(s, Step::Flange(f) if f.position != "inside");
            if self.out.steps.iter().all(inside) {
                let ends = [(on.start, mul(along, -1.0)), (on.end, along)];
                for (s, (end, on_from)) in setback.iter_mut().zip(ends) {
                    if *s > 1e-4 {
                        *s += taken_by_a_bend(&around.before, end, on_from, thick);
                    }
                }
            }
        }
        let mut setback = setback.map(|s| if s < 1e-4 { 0.0 } else { s });
        let grown: Vec<V3> = around.after.iter().flat_map(|s| s.points.iter().copied()).collect();
        let body = match self.bodies_named(properties).as_deref() {
            Some([one]) => *one,
            _ => return Err("its body could not be read".into()),
        };
        let called = match self.names_known(&[body]).as_deref() {
            Some([one]) => one.clone(),
            _ => return Err("the body it stands on is not known by a name".into()),
        };
        self.make_sheet(number, body, &called, name, thickness, &radius, None, None)?;
        if setback[0] != setback[1] {
            // SolidCraft goes round the front of the sheet, whichever side the edge is given on
            let front = match self.front_of(body, &called) {
                Some(front) => around
                    .before
                    .iter()
                    .find_map(|s| crate::unfold::front_at(s, front, thick, at[0]))
                    .ok_or("the front of the sheet at its edge was not found")?,
                None => rise,
            };
            let on_it = match dot(front, rise) > 0.0 {
                true => at[0],
                false => sub(at[0], mul(rise, thick)),
            };
            if !along_the_sheet(&around.before, on_it, along, front)
                .ok_or("the face of the sheet at its edge was not found")?
            {
                setback.reverse();
            }
        }
        let relief = match setback == [0.0; 2] {
            true => None,
            false => self.bend_relief(properties, thick, &called),
        };
        self.out.steps.push(Step::Flange(Flange {
            name: name.to_string(),
            body: called,
            edges: at,
            height,
            angle,
            radius,
            position,
            height_from,
            setback,
            relief,
        }));
        for p in grown {
            self.grow(p);
        }
        self.tie_bends(properties, name);
        self.built.push((number, Built::new(name, Kind::Plate)));
        Ok(())
    }

    /// The kind of relief a flange has beside an end that stops short of its edge; none: a
    /// straight one. How large it is only the sheet's rule can say in SolidCraft: it gets the
    /// size of the first flange that differs from SolidCraft's own.
    fn bend_relief(&mut self, properties: &[u32], thick: f64, called: &str) -> Option<&'static str> {
        let own = properties.iter().find_map(|&p| self.m.get_as(p, n::BEND_RELIEF))?;
        let Body::BendRelief { width, depth, shape } = own.body else {
            return None;
        };
        let choice = |shape: u32| match self.m.get_as(shape, n::CHOICE)?.body {
            Body::Choice(number) => Some(number),
            _ => None,
        };
        let kind = choice(shape).filter(|&k| k != 0).or_else(|| {
            match self.m.of_type(&[n::SHEET_RULE]).next()?.body {
                Body::BendRelief { shape, .. } => choice(shape),
                _ => None,
            }
        });
        let of = |p: u32| Some((self.parameter_value(p)? * 10.0, self.parameter(p)?.to_string()));
        if let (Some((wide, width)), Some((deep, depth))) = (of(width), of(depth)) {
            if (wide - thick).abs() > 1e-6 || (deep - thick / 2.0).abs() > 1e-6 {
                let rule = self.out.steps.iter_mut().find_map(|s| match s {
                    Step::Sheet(s) if s.body == called => Some(&mut s.rule),
                    Step::Contour(s) => Some(&mut s.rule),
                    _ => None,
                });
                if let Some(rule) = rule {
                    rule.relief.get_or_insert([width, depth]);
                }
            }
        }
        match kind {
            Some(2) => Some("obround"),
            Some(3) => Some("tear"),
            _ => None,
        }
    }

    /// A point on the front of a sheet and the way out of it there. A sheet recognized without
    /// a face gets one here, so that its front is told. None for a sheet made as one.
    fn front_of(&mut self, body: u32, called: &str) -> Option<(V3, V3)> {
        if let Some(Some(known)) = self.sheets.get(&body) {
            return Some(*known);
        }
        if let Some(front) = self.fronts.get(&body) {
            return Some(*front);
        }
        let &(maker, after) = self.sheet_from.get(&body)?;
        let around = self.around_of(self.m.index_of(maker)?);
        let around = (*around).as_ref().ok().filter(|_| !after)?;
        let [solid] = &around.before[..] else {
            return None;
        };
        let front = crate::unfold::largest_side(solid)?;
        let sheet = self.out.steps.iter_mut().find_map(|s| match s {
            Step::Sheet(s) if s.body == called && s.face.is_none() => Some(s),
            _ => None,
        })?;
        sheet.face = Some(front.0);
        self.fronts.insert(body, front);
        Some(front)
    }

    /// Makes the body a sheet with a rule of its own, before the first feature that bends it.
    fn make_sheet(
        &mut self,
        number: u32,
        body: u32,
        called: &str,
        name: &str,
        thickness: String,
        radius: &str,
        face: Option<V3>,
        k_factor: Option<&'static str>,
    ) -> R<()> {
        if self.sheets.contains_key(&body) {
            // one sheet has one K factor
            return if self.inner_length.contains(&body) == k_factor.is_some() {
                Ok(())
            } else {
                Err("the sheet it bends keeps its length elsewhere in an earlier bend".into())
            };
        }
        self.sheets.insert(body, None);
        self.sheet_from.insert(body, (number, false));
        if k_factor.is_some() {
            self.inner_length.insert(body);
        } else {
            self.lose_k_factor(name, called);
        }
        self.out.steps.push(Step::Sheet(Sheet {
            name: format!("{called} (sheet metal)"),
            body: called.to_string(),
            face,
            rule: Rule {
                name: format!("{}{called}", self.param_prefix),
                thickness,
                radius: radius.to_string(),
                k_factor,
                relief: None,
            },
        }));
        Ok(())
    }

    fn lose_k_factor(&mut self, name: &str, called: &str) {
        self.lose(
            "degraded",
            name,
            format!(
                "the K factor of the sheet {called} is not read from the file: SolidCraft's \
                 own, 0.44, stands for it, which counts for the flat pattern only"
            ),
            "sheet-k-factor",
        );
    }

    /// Keeps what the bends and corners made with the flange `name` name it by.
    fn tie_bends(&mut self, properties: &[u32], name: &str) {
        for &p in properties {
            if matches!(self.m.type_of(p), Some(
                    n::PLATE_SECTION
                        | n::BEND_TIE
                        | n::CORNER_TIE
                        | n::CONTOUR
                        | n::BEND_SHAPE
                )) {
                self.flange_ties.insert(p, name.to_string());
            }
        }
    }

    /// The side of a sheet the line `[start, end]`, drawn in a sketch with the normal `normal`,
    /// lies on, in the body before the feature `number`. `left`: the part on the side of
    /// outwards × line is the one that stays. `thick` (mm): the sheet's thickness, when known.
    fn side_of_sheet(
        &self,
        number: u32,
        body: u32,
        [start, end]: [V3; 2],
        normal: V3,
        left: bool,
        thick: Option<f64>,
    ) -> R<SheetSide> {
        // the side of the sheet the line lies on
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the body before it cannot be read from the file ({why})"))?;
        let along = unit(sub(end, start))?;
        let mut on: Vec<(&Solid, usize, V3)> = Vec::new();
        for s in &around.before {
            for (i, f) in s.faces.iter().enumerate() {
                let Some(out) = flat_side(s, f) else {
                    continue;
                };
                if dot(out, normal).abs() > 1.0 - 1e-9
                    && corners_of(s, f).iter().all(|&p| dot(sub(p, start), normal).abs() < 1e-4)
                    && crosses(s, f, start, along)
                {
                    on.push((s, i, out));
                }
            }
        }
        let [(solid, face, out)] = on[..] else {
            return Err("the side of the sheet its line lies on was not found".into());
        };
        // SolidCraft counts left, right and up from the sheet's front, the side of the first line
        let front = match self.sheets.get(&body) {
            None => true,
            Some(None) => return Err("which side of the sheet is its front is not known".into()),
            Some(&Some((corner, way))) => {
                let from = solid.faces.iter().position(|f| {
                    flat_side(solid, f).is_some_and(|out| dot(out, way) > 1.0 - 1e-6)
                        && corners_of(solid, f).iter().any(|&p| near(p, corner, 1e-4))
                });
                let from = from.ok_or("the front of the sheet was not found again")?;
                smoothly_joined(solid, from).contains(&face)
            }
        };
        let thick = match thick {
            Some(thick) => thick,
            // the nearest flat face behind it
            None => solid
                .faces
                .iter()
                .filter_map(|f| {
                    let way = flat_side(solid, f)?;
                    let deep = dot(sub(start, *corners_of(solid, f).first()?), out);
                    (dot(way, out) < -1.0 + 1e-9 && deep > 1e-6).then_some(deep)
                })
                .min_by(f64::total_cmp)
                .ok_or("the body it bends is not a plate of one thickness")?,
        };
        let surface = if front { out } else { mul(out, -1.0) };
        // a corner of the front that stays where it is, to know the front by at the next fold
        let staying = mul(cross(out, along), if left { 1.0 } else { -1.0 });
        let far = |p: &V3| dot(sub(*p, start), staying);
        let corner = corners_of(solid, &solid.faces[face]).into_iter().max_by(|a, b| far(a).total_cmp(&far(b)));
        let known = corner.map(|p| {
            (if front { p } else { sub(p, mul(out, thick)) }, surface)
        });
        Ok(SheetSide {
            out,
            front,
            thick,
            known,
            point: crate::pick::face_point(solid, &solid.faces[face]),
            after: around.after.iter().flat_map(|s| s.points.iter().copied()).collect(),
        })
    }

    /// The centre and the middle of the arc drawn for the radius of a bend that joins two
    /// plates, cm. The bend made with a flange has no such drawing.
    fn joining_arc(&self, properties: &[u32]) -> Option<[V3; 2]> {
        let radius = *properties.get(1)?;
        let Some(Body::Notes { items }) = self.prop(properties, 6, n::NOTES).map(|r| &r.body) else {
            return None;
        };
        items.iter().find_map(|&p| match self.m.get(p).map(|r| &r.body) {
            Some(&Body::SizeNote { parameter, points, .. }) if parameter == radius => points,
            _ => None,
        })
    }

    /// The straight edges and the walls of the extrudes built so far, as they were drawn.
    fn drawn(&self) -> joining::Drawn {
        let mut out = joining::Drawn::default();
        for (_, b) in &self.built {
            let Some(frame) = &b.frame else { continue };
            for points in &b.outer {
                let next = points.iter().cycle().skip(1);
                for (p, q) in points.iter().zip(next) {
                    let at = |p: &V2, h: f64| frame.world(p[0], p[1], h);
                    let [low, high] = [b.low, b.high].map(|h| [at(p, h), at(q, h)]);
                    match b.operation {
                        Some(Operation::New | Operation::Join) => {
                            out.edges.extend([low, high, [low[0], high[0]]]);
                        }
                        Some(Operation::Cut) => out.walls.push([low, high]),
                        _ => {}
                    }
                }
            }
        }
        out
    }

    /// The bend that joins two plates drawn apart (FORMAT.md "Sheet metal bend that joins two
    /// plates", MAPPING.md the same): the plates cut back to it, then its section pulled along
    /// its axis.
    fn joining_bend(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so the plates it joins cannot \
                        be told"
                .into());
        }
        let [centre, middle] = self.joining_arc(properties).ok_or("its arc could not be read")?;
        let size = |i: usize| {
            properties
                .get(i)
                .and_then(|&p| self.parameter_value(p))
                .map(|v| v * 10.0)
                .filter(|&v| v > 1e-6)
        };
        let radius = size(1).ok_or("its bend radius is not above 0")?;
        let thick = size(2).ok_or("its thickness is not above 0")?;
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the plates before it cannot be read from the file ({why})"))?;
        let joint = joining::joint(
            &around.before,
            &self.drawn(),
            [mul(centre, 10.0), mul(middle, 10.0)],
            radius,
            thick,
        )?;
        let reliefs = joint.reliefs(&around.before, &around.after);
        let after: Vec<V3> = around.after.iter().flat_map(|s| s.points.iter().copied()).collect();
        let frame = Frame {
            origin: joint.origin,
            x: joint.x,
            y: joint.y,
            normal: joint.normal,
        };
        // the file keeps the plates already cut back; the ones built here reach into the corner
        let [lo, hi] = joint.corner_box;
        let reached = self.built.iter().filter_map(|(_, b)| b.bbox).any(|[from, to]| {
            (0..3).all(|i| from[i].max(lo[i]) + 1e-4 < to[i].min(hi[i]))
        });
        let mut cuts = joint.past;
        if reached {
            cuts.extend(joint.corner);
        }
        let mut b = Built::new(name, Kind::JoiningBend);
        let whole = [0.0, joint.length];
        let mut pull = |own: &str,
                        (items, inside): (Vec<Item>, V2),
                        [from, to]: [f64; 2],
                        operation: Operation| {
            let sketch = format!("{own}_sketch");
            self.out.steps.push(Step::Sketch(Sketch {
                name: sketch.clone(),
                plane: SketchPlane::Free,
                frame: Frame {
                    origin: add(frame.origin, mul(frame.normal, from)),
                    ..frame.clone()
                },
                items,
                wires: Vec::new(),
                shown: Some(false),
            }));
            self.out.steps.push(Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name: own.to_string(),
                sketch,
                profiles: vec![inside],
                operation,
                direction: Direction::Positive,
                distance: Some(format!("{} mm", num(to - from))),
                distance2: None,
                to: None,
                from: None,
                taper: None,
            }));
        };
        let cuts = cuts.into_iter().map(|c| (c, whole)).chain(reliefs);
        for (i, (cut, range)) in cuts.enumerate() {
            let own = format!("{name}_trim{}", i + 1);
            pull(&own, cut, range, Operation::Cut);
            b.more.push(own);
        }
        pull(name, joint.bend, whole, Operation::Join);
        for p in after {
            self.grow(p);
        }
        b.operation = Some(Operation::Join);
        self.built.push((number, b));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is carried over as an extrude of the bend's section: it does not follow \
                 the sheet's thickness, its radius or the two plates"
            ),
            "bend-as-extrude",
        );
        Ok(())
    }

    /// A plate bent at a line drawn in a sketch on it (FORMAT.md "Bend part", MAPPING.md
    /// "Bend part").
    fn bend_part(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so the face its line lies on \
                        cannot be told"
                .into());
        }
        let says = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Ok(*value),
            _ => Err("its settings could not be read".to_string()),
        };
        if says(4)? || !says(7)? {
            return Err("its settings are not understood".into());
        }
        let (left, both) = (says(5)?, says(6)?);
        let path = match self.prop(properties, 0, n::PATCH).map(|r| &r.body) {
            Some(Body::Patch { paths }) if paths.len() == 1 => paths[0],
            _ => return Err("the line it bends at could not be read".into()),
        };
        let bound = self.m.records().find_map(|r| match &r.body {
            Body::Bound { loops, sketch, patch, .. }
                if r.type_id == n::PATH_BOUND && *patch == path && loops.len() == 1 =>
            {
                Some((*sketch, loops[0]))
            }
            _ => None,
        });
        let (sketch, chain) = bound.ok_or("the line it bends at was not found in a sketch")?;
        let entity = match self.m.get_as(chain, n::LOOP).map(|r| &r.body) {
            Some(Body::Loop { items, .. }) => match items[..] {
                [one] => match self.m.get_as(one, n::ENTITY_REFERENCE).map(|r| &r.body) {
                    Some(Body::EntityReference { entity, .. }) => {
                        self.sketch_curve(sketch, *entity)
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let entity = entity.ok_or("the line it bends at was not found in a sketch")?;
        let slot = self.need_sketch(sketch)?;
        let frame = self.sketches[slot].frame();
        let ends = self.line(entity).and_then(|ln| self.ends_of(&ln));
        let (p, q) = ends.ok_or("it does not bend at a line")?;
        let start = frame.world(p.x * 10.0, p.y * 10.0, 0.0);
        let end = frame.world(q.x * 10.0, q.y * 10.0, 0.0);

        // two of the radius, the angle and the arc's length are given
        let given = |i: usize| {
            let p = properties.get(i).copied().unwrap_or(0);
            Some((self.parameter(p)?.to_string(), self.parameter_value(p)?))
        };
        let (radius, bend, angle, turned) = match (given(1), given(2), given(3)) {
            (Some((r, bend)), Some((a, turned)), None) => (r, bend * 10.0, a, turned),
            (None, Some((a, turned)), Some((arc, long))) if turned > 1e-6 => {
                (format!("({arc}) / (({a}) / 1 rad)"), long * 10.0 / turned, a, turned)
            }
            _ => return Err("its size is not given by its angle".into()),
        };
        if bend <= 1e-9 || turned < 1e-6 || turned > PI + 1e-6 {
            return Err("its radius or angle is not one SolidCraft bends".into());
        }
        let body = self.fold_body(properties).ok_or("its body could not be read")?;
        let side = self.side_of_sheet(number, body, [start, end], frame.normal, left, None)?;
        if dot(side.out, frame.normal) < 0.0 {
            return Err("its sketch is not on the inner face of the bend".into());
        }
        let called = match self.names_known(&[body]).as_deref() {
            Some([one]) => one.clone(),
            _ => return Err("the body it bends is not known by a name".into()),
        };
        let st = &self.sketches[slot];
        let line = st.ids.get(&entity).map(|id| (st.name.clone(), id.clone()));
        let thickness = format!("{} mm", num(side.thick));
        self.make_sheet(number, body, &called, name, thickness, &radius, side.point, Some("0"))?;
        self.out.steps.push(Step::Fold(Fold {
            name: name.to_string(),
            body: called.clone(),
            line,
            ends: [start, end],
            angle: angle.clone(),
            radius,
            position: if both { "centerline" } else { "start" },
            stays: if left == side.front { "left" } else { "right" },
            flip: !side.front,
        }));
        let mut known = side.known;
        if both {
            // both sides turn by half the angle about the line: SolidCraft keeps one still, so
            // the whole body turns back
            let along = unit(sub(end, start))?;
            let staying = mul(cross(side.out, along), if left { 1.0 } else { -1.0 });
            let half = bend * turned / 2.0;
            let origin = add(start, add(mul(staying, half), mul(side.out, bend)));
            let axis = cross(staying, side.out);
            let shift = mul(staying, -half);
            let m = placing::turn(axis, turned / 2.0);
            let still = placing::place(&m, [0.0; 3], origin);
            let whole = add(sub(origin, still), shift);
            known = known.map(|(p, way)| {
                (placing::place(&m, whole, p), placing::place(&m, [0.0; 3], way))
            });
            self.out.steps.push(Step::Move(Move {
                name: format!("{name}_both_sides"),
                bodies: vec![called],
                turn: Some((origin, axis, format!("({angle}) / 2"))),
                translate: shift.map(|v| format!("{} mm", num(v))),
            }));
        }
        self.sheets.insert(body, known);
        for p in side.after {
            self.grow(p);
        }
        self.built.push((number, Built::new(name, Kind::BendPart)));
        Ok(())
    }

    /// The sheet bent at a line drawn on it (FORMAT.md "Sheet metal fold", MAPPING.md
    /// "Sheet metal fold").
    fn fold(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so the side of the sheet its line \
                        lies on cannot be told"
                .into());
        }
        let says = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Ok(*value),
            _ => Err("its settings could not be read".to_string()),
        };
        let place = self.prop(properties, 0, n::FOLD_POSITION).map(|r| &r.body);
        let position = match place {
            Some(Body::Enum { value: 0 }) => "centerline",
            Some(Body::Enum { value: 1 }) => "start",
            _ => return Err("where its bend lies about the line is not understood".into()),
        };
        if says(8)? || !says(12)? {
            return Err("its settings are not understood".into());
        }
        let (toward, left) = (says(1)?, says(2)?);
        let line = match self.prop(properties, 5, n::FOLD_LINES).map(|r| &r.body) {
            Some(Body::FoldLines { lines }) => match lines[..] {
                [one] => one,
                _ => return Err("it bends at more than one line".into()),
            },
            _ => return Err("the line it bends at could not be read".into()),
        };
        let Some(Body::Axis { origin, direction }) = self.m.get_as(line, n::AXIS).map(|r| &r.body)
        else {
            return Err("the line it bends at could not be read".into());
        };
        let start = mul(*origin, 10.0);
        let end = add(start, mul(*direction, 10.0));
        let expression = |i: usize, what: &str| {
            let p = properties.get(i).copied().unwrap_or(0);
            match (self.parameter(p), self.parameter_value(p)) {
                (Some(text), Some(value)) => Ok((text.to_string(), value)),
                _ => Err(format!("its {what} could not be read")),
            }
        };
        let (angle, turned) = expression(3, "angle")?;
        if turned < 1e-6 || turned > PI + 1e-6 {
            return Err("its angle is not one SolidCraft bends".into());
        }
        let (radius, bend) = expression(4, "bend radius")?;
        if bend <= 0.0 {
            return Err("its bend radius is 0, which SolidCraft does not bend".into());
        }
        let (thickness, thick) = expression(10, "thickness")?;
        if thick <= 0.0 {
            return Err("its thickness is not above 0".into());
        }
        // the sketch the line is drawn in, and the line there
        let sketches: Vec<u32> = self.m.of_type(&[n::SKETCH]).map(|r| r.number).collect();
        let drawn = sketches.into_iter().find_map(|sketch| {
            let slot = self.sketch_slot(sketch).ok()?;
            let (frame, entities) = (self.sketches[slot].frame(), self.sketches[slot].entities.clone());
            entities.into_iter().find_map(|e| {
                let ln = self.line(e)?;
                let (p, q) = self.ends_of(&ln)?;
                let p = frame.world(p.x * 10.0, p.y * 10.0, 0.0);
                let q = frame.world(q.x * 10.0, q.y * 10.0, 0.0);
                let same = near(p, start, 1e-5) && near(q, end, 1e-5);
                let sure = !ln.reference && !self.links.contains_key(&e);
                (same || (near(q, start, 1e-5) && near(p, end, 1e-5)))
                    .then_some((sketch, e, same, sure, frame.normal))
            })
        });
        let (sketch, entity, same, sure, normal) =
            drawn.ok_or("the line it bends at was not found in a sketch")?;
        let body = self.fold_body(properties).ok_or("its body could not be read")?;
        let side = self.side_of_sheet(number, body, [start, end], normal, left, Some(thick * 10.0))?;
        let front = side.front;
        let slot = self.need_sketch(sketch)?;
        let st = &self.sketches[slot];
        let id = st.ids.get(&entity).filter(|_| sure);
        let drawn = id.map(|id| (st.name.clone(), id.clone()));
        // written the way it is drawn, else the way the file has it
        let turned_round = drawn.is_some() && !same;
        let ends = if turned_round { [end, start] } else { [start, end] };
        let stays = if (left == front) != turned_round { "left" } else { "right" };
        let called = match self.names_known(&[body]).as_deref() {
            Some([one]) => one.clone(),
            _ => return Err("the body it bends is not known by a name".into()),
        };
        self.make_sheet(number, body, &called, name, thickness, &radius, side.point, None)?;
        self.sheets.insert(body, side.known);
        self.out.steps.push(Step::Fold(Fold {
            name: name.to_string(),
            body: called,
            line: drawn,
            ends,
            angle,
            radius,
            position,
            stays,
            flip: toward != front,
        }));
        for p in side.after {
            self.grow(p);
        }
        self.built.push((number, Built::new(name, Kind::Fold)));
        Ok(())
    }

    /// An Emboss: on a flat face a cut or a join of the profile by its depth, around a round
    /// one SolidCraft's own
    /// (FORMAT.md "Emboss", MAPPING.md "Emboss").
    fn emboss_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
    ) -> R<()> {
        let flag = |i: usize| {
            matches!(
                self.prop(properties, i, n::BOOLEAN).map(|r| &r.body),
                Some(Body::Boolean { value: true })
            )
        };
        let wrapped = flag(8);
        if flag(4) || flag(7) {
            return Err("it has a form that is not understood".into());
        }
        let taper = properties.get(6).copied().unwrap_or(0);
        if self.parameter_value(taper).unwrap_or(0.0).abs() > 1e-12 {
            return Err("it has a taper, which is not understood".into());
        }
        let frame = st.frame();
        let mut b = Built::new(name, Kind::Extrude);
        b.sketch = st.number;
        b.frame = Some(frame);
        let profiles = self.profiles(st, bounds, &mut b)?;
        let operation = self.operation(properties, 0)?;
        b.operation = Some(operation);
        let depth = properties.get(5).copied().unwrap_or(0);
        let Some(distance) = self.parameter(depth).map(str::to_string) else {
            return Err("its depth has no parameter".into());
        };
        let d = self.parameter_value(depth).unwrap_or(0.0) * 10.0;
        if d <= 0.0 {
            return Err("its depth is not above 0".into());
        }
        if wrapped {
            let sunk = match operation {
                Operation::Cut => true,
                Operation::Join => false,
                _ => return Err("it neither cuts nor joins".into()),
            };
            let wall = self.wrapped_wall(st, number, properties, &profiles)?;
            self.out.steps.push(Step::Emboss(Emboss {
                name: name.to_string(),
                sketch: st.name.clone(),
                profiles,
                depth: distance,
                sunk,
                wall,
            }));
            self.built.push((number, Built::new(name, Kind::Emboss)));
            return Ok(());
        }
        // a cut goes against the direction, a join along it, whichever way round the
        // direction was picked
        let along = match self.prop(properties, 2, n::DIRECTION).map(|r| &r.body) {
            Some(Body::Direction { along }) => dot(*along, frame.normal),
            _ => 0.0,
        };
        if along.abs() < 1.0 - 1e-9 {
            return Err("its direction is not that of its sketch".into());
        }
        b.sign = match operation {
            Operation::Cut => -1,
            Operation::Join => 1,
            _ => return Err("it neither cuts nor joins".into()),
        } * along.signum() as i32;
        let direction = if (b.sign < 0) != st.flip {
            Direction::Negative
        } else {
            Direction::Positive
        };
        b.exact_range = true;
        (b.low, b.high) = if b.sign < 0 { (-d, 0.0) } else { (0.0, d) };
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch: st.name.clone(),
            profiles,
            operation,
            direction,
            distance: Some(distance),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        self.keep_extrude(number, b, &frame, operation);
        Ok(())
    }

    /// The walls the wrapped embosses of the history lie on, by their sketches.
    fn find_wraps(&mut self, order: &[u32]) {
        for &number in order {
            let Some(Record { body: Body::Feature { properties }, .. }) = self.m.get(number) else {
                continue;
            };
            let wrapped = self.m.get(number).and_then(|r| self.kind_of(r)) == Some(Kind::Emboss)
                && matches!(
                    self.prop(properties, 8, n::BOOLEAN).map(|r| &r.body),
                    Some(Body::Boolean { value: true })
                );
            if !wrapped {
                continue;
            }
            let bounds = |r: &Record| match &r.body {
                Body::Bound { sketch, patch, .. } => Some((*sketch, *patch)),
                _ => None,
            };
            let all: Vec<(u32, u32)> =
                self.m.of_type(&[n::BOUND]).filter_map(bounds).collect();
            let Some(&(sketch, patch)) = all.iter().find(|(_, p)| *p == properties[1]) else {
                continue;
            };
            let Ok(slot) = self.sketch_slot(sketch) else { continue };
            let frame = self.sketches[slot].frame();
            let Ok(mut wrap) = self.wall_around(number, properties, &frame) else { continue };
            // a sketch that something else uses too stays where it is
            if all.iter().any(|&(s, p)| s == sketch && p != patch) {
                wrap.onto = None;
            }
            self.wraps.insert(sketch, wrap);
        }
    }

    /// Where a sketch goes for the sake of a wrapped emboss (MAPPING.md "Emboss"), when that
    /// is not where the file has it: its own sketch onto the wall, the sketch of the circle
    /// that makes the wall half round.
    fn for_a_wrap(&self, st: &SketchState) -> Option<Frame> {
        if let Some(wrap) = self.wraps.get(&st.number) {
            return wrap.onto;
        }
        if self.wraps.is_empty() || self.on_face.contains(&st.transform) {
            return None;
        }
        let f = st.frame();
        let circles = st.entities.iter().filter_map(|&e| self.circle(e));
        let made: Vec<(V3, f64)> = circles
            .filter(|c| c.closed && !c.construction)
            .filter_map(|c| {
                let p = self.point(c.center)?;
                Some((f.world(p.x * 10.0, p.y * 10.0, 0.0), c.radius * 10.0))
            })
            .collect();
        self.wraps.values().find_map(|w| made.iter().find_map(|&(at, r)| w.turned(&f, at, r)))
    }

    /// The cylinder a wrapped emboss lies on: all the pieces its face is divided into in the
    /// file lie on the same one.
    fn wall_around(&self, number: u32, properties: &[u32], frame: &Frame) -> R<Wrap> {
        let Some(Body::FaceCollection { items }) =
            self.prop(properties, 9, n::FACE_COLLECTION).map(|r| &r.body)
        else {
            return Err("the face it is wrapped around could not be read".into());
        };
        let index = self.m.get(number).and_then(|r| r.index).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around).as_ref().map_err(|why| {
            format!("the body it is wrapped around cannot be read from the file ({why})")
        })?;
        let mut wall: Option<(V3, V3, f64)> = None;
        for id in self.face_ids(items, "is wrapped around")? {
            let faces = around.before.iter().flat_map(|solid| {
                let named = move |f: &&Face| f.matched.iter().any(|&(face, _)| face == id);
                solid.faces.iter().filter(named).map(move |f| &solid.surfaces[f.surface])
            });
            let mut any = false;
            for surface in faces {
                any = true;
                let (centre, axis, radius) = match *surface {
                    Surface::Cone { centre, axis, radius, ratio, sine, .. }
                        if sine.abs() < 1e-9 && (ratio - 1.0).abs() < 1e-9 =>
                    {
                        (centre, unit(axis)?, radius)
                    }
                    _ => return Err("it is wrapped around a face that is not a cylinder".into()),
                };
                let same = wall.is_none_or(|(c, a, r)| {
                    let off = cross(sub(centre, c), a);
                    let lean = cross(axis, a);
                    (radius - r).abs() < 1e-6
                        && dot(lean, lean).sqrt() < 1e-9
                        && dot(off, off).sqrt() < 1e-6
                });
                if !same {
                    return Err("it is wrapped around several faces".into());
                }
                wall.get_or_insert((centre, axis, radius));
            }
            if !any {
                return Err("a face it is wrapped around is not on the bodies the file had \
                            before it"
                    .into());
            }
        }
        let (centre, axis, radius) = wall.ok_or("the face it is wrapped around could not be read")?;
        Wrap::of(centre, axis, radius, frame)
    }

    /// The wall of a wrapped emboss whose sketch is made, with a point of it at the height of
    /// the first of the `profiles`. The plane of the sketch has to touch it: SolidCraft wraps only
    /// then, and projects onto the wall otherwise.
    fn wrapped_wall(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        profiles: &[V2],
    ) -> R<Wall> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so the face it is wrapped \
                        around cannot be picked on the body"
                .into());
        }
        let stored = st.frame();
        let wrap = self.wall_around(number, properties, &stored)?;
        let frame = st.out.unwrap_or(stored);
        let off = dot(sub(frame.origin, wrap.centre), wrap.side);
        if (off - wrap.radius).abs() > 1e-6 {
            return Err("its sketch does not touch the cylinder it is wrapped around and is \
                        used by another feature too, so it cannot be moved onto it"
                .into());
        }
        let first = profiles.first().ok_or("its profile was not found")?;
        let along = dot(sub(frame.world(first[0], first[1], 0.0), wrap.centre), wrap.axis);
        let at = std::array::from_fn(|i| {
            wrap.centre[i] + along * wrap.axis[i] + wrap.radius * wrap.side[i]
        });
        if wrap.onto.is_some() {
            self.lose(
                "degraded",
                &st.name,
                format!(
                    "sketch {} lies {} mm off the wall it is wrapped around in the file; it is \
                     moved onto the wall, because SolidCraft wraps only a sketch that touches it",
                    st.name,
                    num(dot(sub(stored.origin, frame.origin), wrap.side)),
                ),
                "sketch-onto-wall",
            );
        }
        Ok(Wall { at, centre: wrap.centre, axis: wrap.axis, radius: wrap.radius, named: None })
    }

    /// Whether an extrude is a cut made in the unfolded sheet ("Cut Across Bend").
    fn across_bends(&self, properties: &[u32]) -> bool {
        let at = match properties.len() {
            OLD_SHEET_LIST => OLD_CUT_ACROSS_BENDS,
            _ => CUT_ACROSS_BENDS,
        };
        let set = self.prop(properties, at, n::BOOLEAN);
        matches!(set.map(|r| &r.body), Some(Body::Boolean { value: true }))
    }

    /// All bends of a sheet unfolded (FORMAT.md "Unfold and refold", MAPPING.md the same). SolidCraft
    /// unfolds every bend and holds only some plates still, so the flat sheet the file stores
    /// has to be flat all over and lie in such a plate.
    fn unfold_all(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so its plates cannot be told".into());
        }
        let body = self.one_body(properties, 0).ok_or("the sheet it unfolds could not be read")?;
        if self.flat.contains(&body) {
            return Err("its sheet is unfolded in part already".into());
        }
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the flat sheet cannot be read from the file ({why})"))?;
        let [flat] = &around.after[..] else {
            return Err("the part has more than one body there".into());
        };
        let plane = crate::unfold::flat_plane(flat)
            .ok_or("it leaves some bends as they are, and SolidCraft unfolds them all")?;
        let (called, unfolding) = self.unfolded_for(number, name, body, &plane)?;
        if unfolding.motion.is_some() {
            return Err("the plate it holds still is one SolidCraft cannot hold".into());
        }
        self.out.steps.push(Step::Unfold(Unfold {
            name: name.to_string(),
            body: called,
            fixed: Some(unfolding.fixed),
        }));
        self.flat.insert(body);
        self.built.push((number, Built::new(name, Kind::Unfold)));
        for &p in &flat.points {
            self.grow(p);
        }
        Ok(())
    }

    /// The sheet folded back at every bend an earlier feature unfolded.
    fn refold_all(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let body = self.one_body(properties, 0).ok_or("the sheet it folds could not be read")?;
        if !self.flat.contains(&body) {
            return Err("its sheet was not unfolded here".into());
        }
        let index = self.m.index_of(number).ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = (*around)
            .as_ref()
            .map_err(|why| format!("the folded sheet cannot be read from the file ({why})"))?;
        let called = match self.names_known(&[body]).as_deref() {
            Some([one]) => one.clone(),
            _ => return Err("the body it folds is not known by a name".into()),
        };
        self.out.steps.push(Step::Unfold(Unfold {
            name: name.to_string(),
            body: called,
            fixed: None,
        }));
        self.flat.remove(&body);
        self.built.push((number, Built::new(name, Kind::Refold)));
        for &p in around.after.iter().flat_map(|s| &s.points) {
            self.grow(p);
        }
        Ok(())
    }

    /// The sheet a cut across its bends is made in, its name, and how it is unfolded.
    fn unfolded_cut(
        &mut self,
        number: u32,
        name: &str,
        properties: &[u32],
        frame: &Frame,
    ) -> R<(u32, String, crate::unfold::Unfolding)> {
        if self.unfaithful {
            return Err("an earlier feature is not carried over, so its plates cannot be told".into());
        }
        let named = self.bodies_named(properties).unwrap_or_default();
        let body = match named[..] {
            [one] => one,
            _ => match self.sheets.keys().copied().collect::<Vec<_>>()[..] {
                [one] => one,
                _ => return Err("the sheet it cuts could not be read".into()),
            },
        };
        let (called, unfolding) = self.unfolded_for(number, name, body, frame)?;
        Ok((body, called, unfolding))
    }

    /// The name of a sheet and how it is unfolded with a plate for the feature `number`: the
    /// plate in the plane of `frame`.
    fn unfolded_for(
        &mut self,
        number: u32,
        name: &str,
        body: u32,
        frame: &Frame,
    ) -> R<(String, crate::unfold::Unfolding)> {
        let called = match self.names_known(&[body]).as_deref() {
            Some([one]) => one.clone(),
            _ => return Err("the body it cuts is not known by a name".into()),
        };
        let solid = |feature: u32, after: bool| -> R<Solid> {
            let index = self.m.index_of(feature).ok_or("the sheet could not be read")?;
            let around = self.around_of(index);
            let around = (*around)
                .as_ref()
                .map_err(|why| format!("the sheet cannot be read from the file ({why})"))?;
            match if after { &around.after[..] } else { &around.before[..] } {
                [one] => Ok(one.clone()),
                _ => Err("the part has more than one body there".into()),
            }
        };
        // plates and the bends between them are a plain body until SolidCraft makes it a sheet
        let (maker, after) = self.sheet_from.get(&body).copied().unwrap_or((number, false));
        let held = crate::unfold::held(&solid(maker, after)?)
            .ok_or("the plate that can be held still was not found")?;
        let k_factor = match self.inner_length.contains(&body) {
            true => 0.0,
            false => crate::unfold::K_FACTOR,
        };
        let unfolding = crate::unfold::unfolding(&solid(number, false)?, &held, k_factor, frame)?;
        if !self.sheet_from.contains_key(&body) {
            let thickness = format!("{} mm", num(held.thick));
            let radius = thickness.clone();
            self.make_sheet(number, body, &called, name, thickness, &radius, None, None)?;
            self.front_of(body, &called);
        }
        Ok((called, unfolding))
    }

    /// A pattern or mirror that repeats a cut made across the bends does so in the unfolded
    /// sheet too. `mark`: the first step of the feature `name`.
    fn repeat_unfolded(&mut self, mark: usize, name: &str) -> R<()> {
        let mut at = mark;
        while at < self.out.steps.len() {
            let (features, called) = match &self.out.steps[at] {
                Step::Mirror(s) => (s.features.clone(), s.name.clone()),
                Step::Pattern(s) => (s.features.clone(), s.name.clone()),
                _ => {
                    at += 1;
                    continue;
                }
            };
            let Some(&(cut, sheet, frame)) = features.iter().find_map(|f| self.across.get(f)) else {
                at += 1;
                continue;
            };
            let why = |why: String| {
                format!("it repeats a cut across the bends, in the unfolded sheet, and {why}")
            };
            let (body, unfolding) = self.unfolded_for(cut, name, sheet, &frame).map_err(why)?;
            // the others are repeated as they are, so they have to be on the plate that stays
            for (_, b) in self.built.iter().filter(|(_, b)| features.contains(&b.name)) {
                let stays = b.frame.as_ref().is_none_or(|f| {
                    let off = dot(sub(f.origin, unfolding.fixed), unfolding.out);
                    dot(f.normal, unfolding.out).abs() > 1.0 - 1e-8 && off.abs() < unfolding.thick + 1e-4
                });
                if !stays && !self.across.contains_key(&b.name) {
                    return Err(why(format!("{} is on a plate that moves", b.name)));
                }
            }
            let mut flat = None;
            match &self.out.steps[at] {
                Step::Pattern(s) => {
                    let ways: Vec<V3> = match &s.kind {
                        PatternKind::Rectangular { first, second } => {
                            std::iter::once(first).chain(second).map(|r| r.direction).collect()
                        }
                        PatternKind::Circular { .. } | PatternKind::Path { .. } => {
                            return Err(why("its copies are turned about an axis".into()))
                        }
                    };
                    if !ways.iter().all(|&d| unfolding.keeps(d)) {
                        return Err(why("its copies do not go along the bends".into()));
                    }
                }
                Step::Mirror(s) => {
                    let (origin, normal) = match s.plane {
                        MirrorPlane::Origin("XY") => ([0.0; 3], [0.0, 0.0, 1.0]),
                        MirrorPlane::Origin("XZ") => ([0.0; 3], [0.0, 1.0, 0.0]),
                        MirrorPlane::Origin(_) => ([0.0; 3], [1.0, 0.0, 0.0]),
                        MirrorPlane::Free { origin, normal } => (origin, unit(normal)?),
                    };
                    let beyond = unfolding.mirrored(origin, normal);
                    let (_, other) = self.unfolded_for(cut, name, sheet, &beyond).map_err(why)?;
                    let plane = crate::unfold::flat_mirror(&unfolding, &beyond, &other)
                        .ok_or_else(|| why("its mirror plane is none there".into()))?;
                    flat = Some(plane);
                }
                _ => {}
            }
            if let (Some((origin, normal)), Step::Mirror(s)) = (flat, &mut self.out.steps[at]) {
                s.plane = MirrorPlane::Free {
                    origin: vec3(origin),
                    normal: vec3(normal),
                };
            }
            let step = |ending: &str, fixed: Option<V3>| {
                Step::Unfold(Unfold {
                    name: format!("{called}_{ending}"),
                    body: body.clone(),
                    fixed,
                })
            };
            self.out.steps.insert(at, step("unfold", Some(unfolding.fixed)));
            self.out.steps.insert(at + 2, step("refold", None));
            self.lose(
                "degraded",
                name,
                format!(
                    "{called} repeats a cut across the bends; here it is three steps: the sheet is \
                     unfolded ({called}_unfold), the cut repeated, and the sheet folded back \
                     ({called}_refold){}",
                    match flat {
                        Some(_) => "; its mirror plane is the one of the flat sheet",
                        None => "",
                    }
                ),
                "cut-across-bends",
            );
            self.across.insert(called, (cut, sheet, frame));
            at += 3;
        }
        Ok(())
    }

    /// Unfolds the sheet for the cut `name`; the name of the sketch it is cut with there.
    fn unfold(
        &mut self,
        name: &str,
        body: &str,
        unfolding: &crate::unfold::Unfolding,
        sketch: String,
    ) -> R<String> {
        let mut used = sketch.clone();
        let mut how = String::new();
        let mut moved = None;
        if let Some(motion) = &unfolding.motion {
            let drawn = self.out.steps.iter().rev().find_map(|s| match s {
                Step::Sketch(s) if s.name == sketch => Some(s),
                _ => None,
            });
            let drawn = drawn.ok_or("its sketch was not made")?;
            used = format!("{name}_unfolded");
            let (copy, fixed) = crate::unfold::moved_sketch(drawn, motion, used.clone());
            how = format!(
                "; its sketch is on a plate that moves, so the cut has a copy of it, {used}, where \
                 the plate then lies{}",
                if fixed { ", of fixed curves" } else { "" }
            );
            moved = Some(copy);
        }
        self.out.steps.push(Step::Unfold(Unfold {
            name: format!("{name}_unfold"),
            body: body.to_string(),
            fixed: Some(unfolding.fixed),
        }));
        self.out.steps.extend(moved.map(Step::Sketch));
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is one cut across the bends in the file; here it is three steps: the sheet \
                 is unfolded ({name}_unfold), cut, and folded back ({name}_refold){how}"
            ),
            "cut-across-bends",
        );
        Ok(used)
    }

    fn extrude_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
    ) -> R<()> {
        let frame = st.frame();
        let mut b = Built::new(name, Kind::Extrude);
        b.sketch = st.number;
        b.frame = Some(frame);
        let profiles = self.profiles(st, bounds, &mut b)?;
        if b.slivers > 0 {
            self.lose(
                "degraded",
                name,
                format!(
                    "{} of the regions of sketch {} too thin to place a point in left out of the profile of {name}; whether the file has them in it is not known",
                    b.slivers, st.name
                ),
                "profile-sliver",
            );
        }
        let operation = self.operation(properties, 0)?;
        // in a sheet that lies unfolded already there is no bend to cut across
        let unfolded = match self.across_bends(properties) && self.flat.is_empty() {
            true => Some(self.unfolded_cut(number, name, properties, &frame).map_err(|why| {
                format!("it is cut across the bends, in the unfolded sheet, and {why}")
            })?),
            false => None,
        };
        b.operation = Some(operation);

        let enum_value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        let flag = |i: usize| {
            matches!(
                self.prop(properties, i, n::BOOLEAN).map(|r| &r.body),
                Some(Body::Boolean { value: true })
            )
        };
        let symmetric = flag(7);
        b.sign = if flag(3) { -1 } else { 1 };
        let extent = enum_value(6, n::EXTENT);
        if let Some((.., unfolding)) = &unfolded {
            if operation != Operation::Cut || extent != Some(1) || symmetric {
                return Err("it is made across the bends in a way that is not understood".into());
            }
            // the side the sheet lies on, not the one the file names
            b.sign = if dot(unfolding.into, frame.normal) < 0.0 { -1 } else { 1 };
        }
        let direction = if symmetric {
            Direction::Symmetric
        } else if (b.sign < 0) != st.flip {
            Direction::Negative
        } else {
            Direction::Positive
        };

        let mut distance = None;
        let mut pname = None;
        let mut pname2 = None;
        let mut distance2 = None;
        let mut extent_loss = None;
        let mut to: Option<V3> = None;
        // the face at `to` is taken past its edges
        let mut extend = false;
        let taper_no = properties.get(5).copied().unwrap_or(0);
        let tapered =
            taper_no != 0 && self.parameter_value(taper_no).unwrap_or(0.0).abs() > 1e-12;
        let mut from: Option<V3> = None;
        let mut tilted = crate::model::Tilted::default();
        let mut starts: Option<Slant> = None;
        let mut range: Option<(f64, f64)> = None;
        let mut direction = direction;
        // the range of the walls where the end is a face picked on the body
        let mut measured: Option<(f64, f64)> = None;
        if matches!(extent, Some(1 | 2 | 12)) {
            // 12: the distance counts from a plane or face, not from the sketch plane
            // (FORMAT.md "Extrude")
            let start = if extent == Some(12) {
                if symmetric {
                    return Err(
                        "it is symmetric and starts at a plane, which is not understood".into(),
                    );
                }
                match self.extent_plane(properties, 8, 17, None, &frame, "starts") {
                    Ok(plane) => Some(plane),
                    Err(_) => {
                        let named = self.named_plane(properties, 8, 17, None, "starts")?;
                        starts = Some(self.slant(named, &frame, &b, "starts")?);
                        None
                    }
                }
            } else {
                None
            };
            let pnum = properties.get(4).copied().unwrap_or(0);
            let Some(p) = self.parameter(pnum) else {
                return Err("its distance has no parameter".into());
            };
            pname = Some(p.to_string());
            distance = Some(self.parameter_value(pnum).unwrap_or(0.0).abs() * 10.0);
            // a second extent: the other side of the sketch plane has a length of its own
            // (FORMAT.md "Extrude", "A second side")
            if let Some(second) = enum_value(29, n::EXTENT) {
                let pnum2 = properties.get(27).copied().unwrap_or(0);
                let value2 = self.parameter_value(pnum2).map(|v| v * 10.0);
                let (Some(p2), Some(d2)) = (self.parameter(pnum2), value2) else {
                    return Err("the distance on its second side has no parameter".into());
                };
                if second != 1 || symmetric {
                    return Err(format!(
                        "the extent of its second side (kind {second}) is not supported"
                    ));
                }
                let tapered = |i: usize| {
                    let t = properties.get(i).copied().unwrap_or(0);
                    t != 0 && self.parameter_value(t).unwrap_or(0.0).abs() > 1e-12
                };
                if tapered(5) || tapered(28) {
                    return Err(
                        "it has a taper and a length of its own on each side, which is not understood"
                            .into(),
                    );
                }
                if d2 <= 0.0 || distance.unwrap_or(0.0) <= 0.0 {
                    return Err("one of the distances of its two sides is not above 0".into());
                }
                pname2 = Some(p2.to_string());
                distance2 = Some(d2);
            }
            if let Some(s) = &starts {
                let (d, d2) = (distance.unwrap_or(0.0), distance2.unwrap_or(0.0));
                if d <= 0.0 {
                    return Err("its distance is not above 0".into());
                }
                let (lo, hi) = s.reach();
                measured = Some(if b.sign < 0 {
                    (lo - d, hi + d2)
                } else {
                    (lo - d2, hi + d)
                });
                from = Some(vec3(s.at));
                tilted.from = Some(vec3(s.normal));
                extent_loss = Some(format!(
                    "{name} starts at {}, at a slant to sketch {}, and goes its distance from there; the start is given as a fixed plane and no longer follows {}",
                    s.what, st.name, s.kind
                ));
            }
            if let Some((at, what, kind)) = start {
                let d = distance.unwrap_or(0.0);
                if d <= 0.0 {
                    return Err("its distance is not above 0".into());
                }
                let Some(pick) = b.picks.first() else {
                    return Err("its profile has no region".into());
                };
                let d2 = distance2.unwrap_or(0.0);
                range = Some(if b.sign < 0 {
                    (at - d, at + d2)
                } else {
                    (at - d2, at + d)
                });
                from = Some(vec3(frame.world(self.beside(&frame, &b), pick[1], at)));
                extent_loss = Some(format!(
                    "{name} starts at {what} ({} mm from sketch {}) and goes its distance from there; the start is given as the plane through a fixed point and no longer follows {kind}",
                    num(at),
                    st.name
                ));
            }
        } else if matches!(extent, Some(6 | 7)) {
            // 7: up to a plane; 6: from one plane to another (FORMAT.md "Extrude")
            if symmetric {
                return Err("it is symmetric and ends at a plane, which is not understood".into());
            }
            let mut on_face = None;
            let mut slant = false;
            let from_plane = if extent == Some(6) {
                match self.extent_plane(properties, 8, 17, None, &frame, "starts") {
                    Ok(plane) => Some(plane),
                    Err(_) => {
                        slant = true;
                        None
                    }
                }
            } else {
                None
            };
            let (to_at, to_what, to_kind) = match self.extent_plane(
                properties,
                11,
                18,
                Some(12),
                &frame,
                "ends",
            ) {
                // the plane stored for the face can be an old one, on the other side of the
                // sketch than the walls the extrude made: they decide
                Ok(plane) => match self.step_end(number, &frame, st.flip, 0, &b.picks) {
                    Ok(StepEnd::Flat(h)) if extent == Some(7) && h * plane.0 < -1e-6 => (
                        h,
                        "a face on the other side of the sketch than the plane stored for it, where its walls end in the file".to_string(),
                        "that face",
                    ),
                    _ => plane,
                },
                // the face is not read from the feature: where its walls end in the
                // file's body (FORMAT.md "What an extrude's step shows")
                Err(why) if extent == Some(6) && tapered => return Err(why),
                Err(_) if extent == Some(6) => {
                    slant = true;
                    (0.0, String::new(), "")
                }
                Err(why) => {
                    match self.step_end(number, &frame, st.flip, 0, &b.picks) {
                            Ok(StepEnd::Flat(h)) => (
                                h,
                                "a face that is not read from the feature, where its walls end in the file".to_string(),
                                "that face",
                            ),
                            Ok(StepEnd::Face(at, walls, up, past)) => {
                                on_face = Some((at, walls, up));
                                // a flat face the feature names: its plane, also where the
                                // profile reaches past the face
                                extend = past
                                    || !tapered
                                        && self
                                            .named_plane(properties, 11, 18, Some(12), "ends")
                                            .is_ok();
                                (0.0, String::new(), "")
                            }
                            // a plane at a slant: SolidCraft ends in it too
                            Err(_)
                                if !tapered && self
                                    .named_plane(properties, 11, 18, Some(12), "ends")
                                    .is_ok() =>
                            {
                                slant = true;
                                (0.0, String::new(), "")
                            }
                            Err(step) => return Err(format!("{why} ({step})")),
                        }
                }
            };
            if slant {
                let start = if extent == Some(6) {
                    let named = self.named_plane(properties, 8, 17, None, "starts")?;
                    Some(self.slant(named, &frame, &b, "starts")?)
                } else {
                    None
                };
                let named = self.named_plane(properties, 11, 18, Some(12), "ends")?;
                let end = self.slant(named, &frame, &b, "ends")?;
                let gaps: Vec<f64> = match &start {
                    Some(s) => (end.heights.iter().zip(&s.heights)).map(|(e, s)| e - s).collect(),
                    None => end.heights.clone(),
                };
                let up = gaps.iter().sum::<f64>() > 0.0;
                if gaps.iter().any(|&g| g.abs() > 1e-5 && (g > 0.0) != up) {
                    return Err(format!(
                        "it ends at {}, which crosses the plane it starts in inside its profile",
                        end.what
                    ));
                }
                b.sign = if up { 1 } else { -1 };
                direction = if (b.sign < 0) != st.flip {
                    Direction::Negative
                } else {
                    Direction::Positive
                };
                let (lo, hi) = end.reach();
                let (low, high) = start.as_ref().map_or((0.0, 0.0), Slant::reach);
                measured = Some((lo.min(low), hi.max(high)));
                to = Some(vec3(end.at));
                tilted.to = Some(vec3(end.normal));
                if let Some(s) = &start {
                    from = Some(vec3(s.at));
                    tilted.from = Some(vec3(s.normal));
                }
                extent_loss = Some(match &start {
                    None => format!(
                        "{name} ends at {}, at a slant to sketch {}; it is given as a fixed plane and no longer follows {}",
                        end.what, st.name, end.kind
                    ),
                    Some(s) => format!(
                        "{name} runs from {} to {}, at a slant to sketch {}; both are given as fixed planes and no longer follow {} and {}",
                        s.what, end.what, st.name, s.kind, end.kind
                    ),
                });
            } else if let Some((at, walls, up)) = on_face {
                b.sign = if up { 1 } else { -1 };
                direction = if (b.sign < 0) != st.flip {
                    Direction::Negative
                } else {
                    Direction::Positive
                };
                measured = Some(walls);
                to = Some(vec3(at));
                extent_loss = Some(format!(
                    "{name} ends at a face that is not read from the feature; it now ends at the face its walls end on in the file"
                ));
            } else {
                let from_at = from_plane.as_ref().map_or(0.0, |p| p.0);
                if (to_at - from_at).abs() < 1e-6 {
                    return Err(format!(
                        "it ends at {to_what}, which is the plane it starts in"
                    ));
                }
                let Some(pick) = b.picks.first() else {
                    return Err("its profile has no region".into());
                };
                b.sign = if to_at < from_at { -1 } else { 1 };
                direction = if (b.sign < 0) != st.flip {
                    Direction::Negative
                } else {
                    Direction::Positive
                };
                range = Some((from_at.min(to_at), from_at.max(to_at)));
                // points of the planes beside everything the body can reach, so that SolidCraft
                // takes the plane through each and no face that happens to lie there
                let beside = self.beside(&frame, &b);
                to = Some(vec3(frame.world(beside, pick[1], to_at)));
                from = from_plane
                    .as_ref()
                    .map(|p| vec3(frame.world(beside, pick[1], p.0)));
                extent_loss = Some(match &from_plane {
                    None => format!(
                        "{name} ends at {to_what} ({} mm from sketch {}); it is given as the plane through a fixed point and no longer follows {to_kind}",
                        num(to_at.abs()),
                        st.name
                    ),
                    Some((_, from_what, from_kind)) => format!(
                        "{name} runs from {from_what} to {to_what} ({} and {} mm from sketch {}); both are given as planes through fixed points and no longer follow {from_kind} and {to_kind}",
                        num(from_at),
                        num(to_at),
                        st.name
                    ),
                });
            }
        } else {
            let kind = extent.map_or("unknown".to_string(), |v| v.to_string());
            // 4: up to the next face of the body. SolidCraft has no such extent; where the
            // walls end in the file's body says what it came to (FORMAT.md "What an
            // extrude's step shows", MAPPING.md "Extrude")
            let mut why_not = None;
            if extent == Some(4) {
                let end = if symmetric {
                    Err("it is symmetric".to_string())
                } else {
                    self.step_end(number, &frame, st.flip, b.sign, &b.picks)
                };
                match (end, b.picks.first()) {
                    (Ok(StepEnd::Flat(h)), Some(pick)) if h.abs() > 1e-6 => {
                        b.sign = if h < 0.0 { -1 } else { 1 };
                        direction = if (b.sign < 0) != st.flip {
                            Direction::Negative
                        } else {
                            Direction::Positive
                        };
                        range = Some((h.min(0.0), h.max(0.0)));
                        to = Some(vec3(frame.world(self.beside(&frame, &b), pick[1], h)));
                        extent_loss = Some(format!(
                            "{name} ends at the next face of the body ({} mm from sketch {}); it is given as the plane through a fixed point and no longer follows the body",
                            num(h.abs()),
                            st.name
                        ));
                    }
                    (Ok(StepEnd::Face(at, walls, _, past)), _) => {
                        extend = past;
                        measured = Some(walls);
                        to = Some(vec3(at));
                        extent_loss = Some(format!(
                            "{name} ends at the next face of the body; it now ends at the face that is next in the file, also when another comes to lie before it"
                        ));
                    }
                    (Ok(StepEnd::Flat(_)), _) => {
                        why_not = Some("its walls end in its sketch plane in the file".to_string())
                    }
                    (Err(why), pick) => {
                        let mut reached = "its walls reach";
                        let past = if symmetric {
                            None
                        } else {
                            self.step_past(number, &frame, b.sign).or_else(|| {
                                reached = "the material it changed reaches";
                                let cut = matches!(operation, Operation::Cut);
                                self.unnamed_end(number, &frame, &b, cut)
                            })
                        };
                        match (past, pick) {
                            (Some(h), Some(pick)) => {
                                direction = if (b.sign < 0) != st.flip {
                                    Direction::Negative
                                } else {
                                    Direction::Positive
                                };
                                range = Some((h.min(0.0), h.max(0.0)));
                                to =
                                    Some(vec3(frame.world(self.beside(&frame, &b), pick[1], h)));
                                extent_loss = Some(format!(
                                    "{name} ends at the next face of the body, and where that is cannot be given to SolidCraft ({why}); it now ends in a plane at the farthest place {reached} in the file, {} mm from sketch {}, and no longer follows the body",
                                    num(h.abs()),
                                    st.name
                                ));
                            }
                            _ => why_not = Some(why),
                        }
                    }
                }
            }
            // 5: through all. Material goes no further than the walls the file shows, where
            // SolidCraft goes on to the end of the body (MAPPING.md "Extrude")
            if extent == Some(5)
                && self.body.is_some()
                && matches!(operation, Operation::New | Operation::Join)
            {
                let (low, high) = self.body_range(&frame);
                let up = self.step_past(number, &frame, 1);
                let down = self.step_past(number, &frame, -1);
                let ends = if symmetric {
                    (down.zip(up))
                        .filter(|(d, u)| d - low > 1e-3 || high - u > 1e-3 || (d + u).abs() > 1e-3)
                } else if b.sign < 0 {
                    down.filter(|d| d - low > 1e-3).map(|d| (0.0, d))
                } else {
                    up.filter(|u| high - u > 1e-3).map(|u| (0.0, u))
                };
                let ends = ends.filter(|&(start, end)| {
                    self.filled(number, &frame, &b, end) && (!symmetric || self.filled(number, &frame, &b, start))
                });
                if let (Some((start, end)), Some(pick)) = (ends, b.picks.first()) {
                    let beside = self.beside(&frame, &b);
                    if symmetric {
                        b.sign = 1;
                        from = Some(vec3(frame.world(beside, pick[1], start)));
                    }
                    direction = if (b.sign < 0) != st.flip {
                        Direction::Negative
                    } else {
                        Direction::Positive
                    };
                    range = Some((start.min(end), start.max(end)));
                    to = Some(vec3(frame.world(beside, pick[1], end)));
                    extent_loss = Some(format!(
                        "{name} goes through all of the body, and SolidCraft would add material past the last face it meets; it now ends in {} where its walls end in the file ({} mm from sketch {}) and no longer follows the body",
                        if symmetric { "two planes" } else { "a plane" },
                        if symmetric {
                            format!("{} and {}", num(start), num(end))
                        } else {
                            num(end.abs()).to_string()
                        },
                        st.name
                    ));
                }
            }
            if to.is_none() {
                if self.body.is_none() {
                    return Err(if extent == Some(5) {
                        "it goes through all of a body, and there is none".into()
                    } else {
                        format!("its extent (kind {kind}) is not supported")
                    });
                }
                if let Some(why) = why_not {
                    // a stand-in. Later picks are still taken from the final body: where through
                    // all happens to equal the file's extent the part rebuilds exact (socket
                    // screws), and where it does not the check says so
                    extent_loss = Some(format!(
                        "{name} ends at the next face of the body, and where that is cannot be given to SolidCraft ({why}); it now goes through all"
                    ));
                } else if extent != Some(5) {
                    return Err(format!("its extent (kind {kind}) is not supported"));
                }
            }
        }
        if let Some(message) = extent_loss {
            self.lose("degraded", name, message, "extrude-extent");
        }
        let taper = match self.parameter(taper_no) {
            Some(p)
                if taper_no != 0 && self.parameter_value(taper_no).unwrap_or(0.0).abs() > 1e-12 =>
            {
                Some(p.to_string())
            }
            _ => None,
        };

        // the range it covers along the sketch normal
        b.exact_range = (distance.is_some() || range.is_some()) && measured.is_none();
        b.two_sided = distance2.is_some();
        (b.low, b.high) = match distance {
            _ if range.is_some() => range.unwrap_or_default(),
            _ if measured.is_some() => measured.unwrap_or_default(),
            Some(d) if distance2.is_some() => {
                let d2 = distance2.unwrap_or(0.0);
                if b.sign < 0 {
                    (-d, d2)
                } else {
                    (-d2, d)
                }
            }
            Some(d) if symmetric => (-d / 2.0, d / 2.0),
            Some(d) if b.sign < 0 => (-d, 0.0),
            Some(d) => (0.0, d),
            None => {
                let (lo, hi) = self.body_range(&frame);
                if symmetric {
                    (lo.min(0.0), hi.max(0.0))
                } else if b.sign < 0 {
                    (lo.min(0.0), 0.0)
                } else {
                    (0.0, hi.max(0.0))
                }
            }
        };
        let mut sketch = st.name.clone();
        if let Some((_, body, unfolding)) = &unfolded {
            sketch = self.unfold(name, body, unfolding, sketch)?;
        }
        self.out.steps.push(Step::Extrude(Extrude {
            extend: extend && !tapered,
            tilted,
            name: name.to_string(),
            sketch,
            profiles,
            operation,
            direction,
            distance: pname,
            distance2: pname2,
            to,
            from,
            taper,
        }));
        if let Some((sheet, body, _)) = unfolded {
            self.across.insert(name.to_string(), (number, sheet, frame));
            self.out.steps.push(Step::Unfold(Unfold {
                name: format!("{name}_refold"),
                body,
                fixed: None,
            }));
        }
        self.keep_extrude(number, b, &frame, operation);
        Ok(())
    }

    /// Notes what an extrude built, and what the solid may reach with it.
    fn keep_extrude(&mut self, number: u32, mut b: Built, frame: &Frame, operation: Operation) {
        b.order = self.built.len() + 1;
        let corners: Vec<V3> = b
            .outer
            .iter()
            .flatten()
            .flat_map(|p| {
                [
                    frame.world(p[0], p[1], b.low),
                    frame.world(p[0], p[1], b.high),
                ]
            })
            .collect();
        let mut bbox = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for c in &corners {
            for i in 0..3 {
                bbox[0][i] = bbox[0][i].min(c[i]);
                bbox[1][i] = bbox[1][i].max(c[i]);
            }
        }
        b.bbox = Some(bbox);
        self.built.push((number, b));
        if matches!(operation, Operation::New | Operation::Join) {
            for c in corners {
                self.grow(c);
            }
        }
    }

    /// Docs: FORMAT.md "Revolve", MAPPING.md "Revolve".
    fn revolve_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
    ) -> R<()> {
        let frame = st.frame();
        let mut b = Built::new(name, Kind::Revolve);
        b.sketch = st.number;
        b.frame = Some(frame);
        let profiles = self.profiles(st, bounds, &mut b)?;
        if b.slivers > 0 {
            self.lose(
                "degraded",
                name,
                format!(
                    "{} of the regions of sketch {} too thin to place a point in left out of the profile of {name}; whether the file has them in it is not known",
                    b.slivers, st.name
                ),
                "profile-sliver",
            );
        }
        let operation = self.operation(properties, 0)?;
        b.operation = Some(operation);

        let Turning { axis, origin, dir, tol, .. } = self.turning_axis(st, properties, &b)?;
        let off = |p: V3| away(p, origin, dir);

        let enum_value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        // property 9 says how an open profile was closed, and 10 goes with it: the closed outline
        // has both in it. What another value of 12, or of the two without that outline, means is
        // not known
        let closed = !st.given.is_empty();
        let flag = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Some(*value),
            _ => None,
        };
        let odd = [
            (9, !closed && enum_value(9, n::REVOLVE_SETTING) != Some(0)),
            (10, !closed && flag(10) != Some(true)),
            (12, flag(12) != Some(false)),
        ];
        if let Some((i, _)) = odd.iter().find(|(_, off)| *off) {
            return Err(format!(
                "it has a setting (property {i}) with a value that is not understood"
            ));
        }
        let extent = enum_value(3, n::EXTENT);
        let (angle, direction) = match extent {
            Some(3) => (None, Direction::Positive),
            Some(1) => {
                let pnum = properties.get(4).copied().unwrap_or(0);
                let Some(p) = self.parameter(pnum) else {
                    return Err("its angle has no parameter".into());
                };
                let side = enum_value(5, n::REVOLVE_SIDE);
                let direction = match side {
                    Some(2 | 3) => Direction::Symmetric,
                    Some(side @ (0 | 1)) => {
                        // side 0 turns right-handed about the stored axis direction, side 1
                        // the other way; SolidCraft counts from the sketch normal
                        let c = geom::interior_point(&b.outer[0], &b.holes, &|_| true, 0.0)
                            .unwrap_or(b.outer[0][0]);
                        let d = sub(frame.world(c[0], c[1], 0.0), origin);
                        let radial = sub(d, mul(dir, dot(d, dir)));
                        let lift = dot(cross(dir, radial), frame.normal);
                        if lift.abs() <= tol {
                            return Err("its profile lies on its axis".into());
                        }
                        if ((side == 0) == (lift > 0.0)) != st.flip {
                            Direction::Positive
                        } else {
                            Direction::Negative
                        }
                    }
                    _ => {
                        return Err(format!(
                            "the side its angle turns to (kind {}) is not known",
                            side.map_or("missing".to_string(), |v| v.to_string())
                        ))
                    }
                };
                (Some(p.to_string()), direction)
            }
            _ => {
                return Err(format!(
                    "its extent (kind {}) is not supported",
                    extent.map_or("unknown".to_string(), |v| v.to_string())
                ))
            }
        };

        self.out.steps.push(Step::Revolve(Revolve {
            name: name.to_string(),
            sketch: st.name.clone(),
            profiles,
            operation,
            axis,
            angle,
            direction,
        }));
        // the box of the full turn (a part of a turn stays inside it)
        b.order = self.built.len() + 1;
        let mut bbox = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        let mut corners = Vec::new();
        for p in b.outer.iter().flatten() {
            let w = frame.world(p[0], p[1], 0.0);
            let centre = add(origin, mul(dir, dot(sub(w, origin), dir)));
            let r = off(w);
            let reach: V3 = [0, 1, 2].map(|i| r * (1.0 - dir[i] * dir[i]).max(0.0).sqrt());
            corners.push(sub(centre, reach));
            corners.push(add(centre, reach));
        }
        for c in &corners {
            for i in 0..3 {
                bbox[0][i] = bbox[0][i].min(c[i]);
                bbox[1][i] = bbox[1][i].max(c[i]);
            }
        }
        b.bbox = Some(bbox);
        self.built.push((number, b));
        if matches!(operation, Operation::New | Operation::Join) {
            for c in corners {
                self.grow(c);
            }
        }
        Ok(())
    }

    /// The axis of a revolve or a coil (property 2): a line in the part, which for a revolve
    /// must lie in the plane of the profile's sketch. Docs: FORMAT.md "Revolve", MAPPING.md "Revolve".
    fn turning_axis(&self, st: &SketchState, properties: &[u32], b: &Built) -> R<Turning> {
        let frame = st.frame();
        let Some(Body::Axis { origin, direction }) =
            self.prop(properties, 2, n::AXIS).map(|r| &r.body)
        else {
            return Err("its axis could not be read".into());
        };
        let origin = mul(*origin, 10.0);
        let Some(dir) = geom::unit(*direction) else {
            return Err("its axis has no direction".into());
        };
        let off = |p: V3| away(p, origin, dir);
        let size = b
            .outer
            .iter()
            .flatten()
            .map(|p| off(frame.world(p[0], p[1], 0.0)))
            .fold(1.0, f64::max);
        let tol = 1e-9 * size;
        let in_plane =
            frame.local(origin)[2].abs() <= tol && dot(dir, frame.normal).abs() <= 1e-9;
        if !in_plane && b.kind != Kind::Coil {
            return Err(format!(
                "its axis does not lie in the plane of sketch {}",
                st.name
            ));
        }
        // a line of the sketch on the axis; the drawn one the axis was taken from first
        let mut on_axis: Vec<(u8, &String, bool)> = Vec::new();
        for &e in &st.entities {
            let (Some(id), Some(ln)) = (st.ids.get(&e), self.line(e)) else {
                continue;
            };
            let Some((p, q)) = self.ends_of(&ln) else {
                continue;
            };
            let p = frame.world(p.x * 10.0, p.y * 10.0, 0.0);
            let q = frame.world(q.x * 10.0, q.y * 10.0, 0.0);
            if off(p) > tol || off(q) > tol || near(p, q, 1e3 * tol) {
                continue;
            }
            let end = add(origin, mul(*direction, 10.0));
            let source = (near(p, origin, tol) && near(q, end, tol))
                || (near(q, origin, tol) && near(p, end, tol));
            let projected = ln.reference || self.links.contains_key(&e);
            // SolidCraft decides which way a projected line runs, and a coil climbs along it
            if projected && b.kind == Kind::Coil {
                continue;
            }
            on_axis.push((
                if projected { 2 } else { !source as u8 },
                id,
                dot(sub(q, p), dir) > 0.0,
            ));
        }
        on_axis.sort_by_key(|(rank, ..)| *rank);
        let world = [
            ("X", [1.0, 0.0, 0.0]),
            ("Y", [0.0, 1.0, 0.0]),
            ("Z", [0.0, 0.0, 1.0]),
        ]
        .into_iter()
        .find(|(_, a)| {
            (dot(dir, *a).abs() - 1.0).abs() < 1e-12 && near(origin, mul(*a, dot(origin, *a)), tol)
        });
        let (axis, same_way) = match (on_axis.first(), world) {
            (Some((_, id, same)), _) => (RevolveAxis::SketchLine((*id).clone()), *same),
            (None, Some((name, a))) => (RevolveAxis::World(name), dot(dir, a) > 0.0),
            (None, None) => (
                RevolveAxis::Free {
                    origin,
                    direction: dir,
                },
                true,
            ),
        };
        Ok(Turning {
            axis,
            origin,
            dir,
            same_way,
            tol,
        })
    }

    /// Docs: FORMAT.md "Coil", MAPPING.md "Coil".
    fn coil_on(
        &mut self,
        st: &SketchState,
        number: u32,
        properties: &[u32],
        name: &str,
        bounds: &[(u32, &[u32])],
    ) -> R<()> {
        let frame = st.frame();
        let flag = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Some(*value),
            _ => None,
        };
        let (Some(against), Some(right), Some(flat), Some(flat_end)) = (
            flag(3, n::BOOLEAN),
            flag(4, n::SPLIT_SIDE),
            flag(10, n::BOOLEAN),
            flag(13, n::BOOLEAN),
        ) else {
            return Err("one of its settings could not be read".into());
        };
        // how each end runs out: only where it is not as steep as the rest
        let mut ends = [crate::coil::End::default(); 2];
        for (end, on, i) in [(0, flat, 11), (1, flat_end, 14)] {
            if !on {
                continue;
            }
            let angle = |i: usize| self.parameter_value(properties.get(i).copied().unwrap_or(0));
            let (Some(transition), Some(flat)) = (angle(i), angle(i + 1)) else {
                return Err("how its ends run out could not be read".into());
            };
            if transition < 0.0 || flat < 0.0 || (transition < 1e-9 && flat > 1e-9) {
                return Err("how its ends run out flat is not known".into());
            }
            ends[end] = crate::coil::End { transition, flat };
        }
        let runs_out = ends.iter().any(|e| e.transition > 1e-9);
        if (flat || flat_end) && ends[0].transition < 1e-9 {
            return Err(
                "it runs out flat at an end but not where it starts, and how its profile is \
                 carried from there is not known"
                    .into(),
            );
        }
        let kind = match self.prop(properties, 5, n::COIL_KIND).map(|r| &r.body) {
            Some(Body::Enum { value }) => *value,
            _ => return Err("how its size is given could not be read".into()),
        };
        let mut unlinked = None;
        let mut size = |i: usize, what: &str, quantity: Quantity| {
            let number = properties.get(i).copied().unwrap_or(0);
            let (Some(p), Some(v)) = (self.parameter(number), self.parameter_value(number)) else {
                return Err(format!("its {what} has no parameter"));
            };
            if v <= 0.0 {
                return Err(format!("its {what} is zero or negative"));
            }
            let of_it = |q: &Parameter| q.name == p && q.quantity == quantity;
            if self.out.parameters.iter().any(of_it) {
                Ok((p.to_string(), v))
            } else if quantity == Quantity::Number {
                unlinked = Some(p.to_string());
                Ok((format!("{v}"), v))
            } else {
                Err(format!("the parameter of its {what} has another unit"))
            }
        };
        use crate::coil;
        use Quantity::{Length, Number};
        // lengths in cm; `each` and `round`: the pitch and the turns between the ends
        let (pitch, height, turns, climb, each, round) = match kind {
            0 => {
                let (pitch, turns) = (
                    size(6, "pitch", Length)?,
                    size(8, "number of turns", Number)?,
                );
                let climb = coil::height_of(pitch.1, turns.1, ends[0], ends[1]);
                (Some(pitch.0), None, Some(turns.0), climb, pitch.1, turns.1)
            }
            1 => {
                let (height, turns) = (
                    size(7, "height", Length)?,
                    size(8, "number of turns", Number)?,
                );
                let pitch = height.1 / coil::height_of(1.0, turns.1, ends[0], ends[1]);
                (None, Some(height.0), Some(turns.0), height.1, pitch, turns.1)
            }
            2 => {
                let (pitch, height) = (size(6, "pitch", Length)?, size(7, "height", Length)?);
                let turns = coil::turns_of(pitch.1, height.1, ends[0], ends[1]);
                (Some(pitch.0), Some(height.0), None, height.1, pitch.1, turns)
            }
            3 => return Err("it is a flat spiral, which SolidCraft's coil is not".into()),
            _ => return Err(format!("how its size is given (kind {kind}) is not known")),
        };
        if self
            .parameter_value(properties.get(9).copied().unwrap_or(0))
            .is_none_or(|v| v.abs() > 1e-12)
        {
            return Err("it has a taper, which SolidCraft's coil has not".into());
        }
        let mut b = Built::new(name, Kind::Coil);
        b.sketch = st.number;
        b.frame = Some(frame);
        let profiles = self.profiles(st, bounds, &mut b)?;
        if !b.holes.is_empty() && !runs_out {
            return Err("its profile has a hole, which SolidCraft's coil does not take".into());
        }
        let operation = self.operation(properties, 0)?;
        // one coil for each region: SolidCraft's takes one
        if profiles.is_empty()
            || (profiles.len() > 1 && operation == Operation::Intersect && !runs_out)
        {
            return Err(format!(
                "its profile has {} regions, and SolidCraft's coil takes one",
                profiles.len()
            ));
        }
        b.operation = Some(operation);
        let Turning {
            axis,
            origin,
            dir,
            same_way,
            ..
        } = self.turning_axis(st, properties, &b)?;
        if runs_out {
            let up = if against { mul(dir, -1.0) } else { dir };
            let from = middle_of_profile(&b.outer, &frame, origin, up).ok_or(
                "it runs out flat at an end, and its axis is not in the plane of its profile",
            )?;
            let path = coil::Path {
                from,
                origin,
                up,
                right_hand: right,
                pitch: 10.0 * each,
                turns: round,
                start: ends[0],
                end: ends[1],
            };
            let wires = path
                .wires()
                .filter(|w| w.len() <= SKETCH3D_MOST)
                .ok_or("it runs out flat at an end, and its numbers give no path")?;
            let path_sketch = format!("{name}_path");
            self.out.steps.push(Step::Sketch(Sketch::drawn_3d(
                path_sketch.clone(),
                wires.clone(),
            )));
            self.out.steps.push(Step::Sweep(Sweep {
                name: name.to_string(),
                sketch: st.name.clone(),
                profiles,
                operation,
                path_sketch,
                path: (1..=wires.len()).map(|i| format!("w{i}")).collect(),
                upright: Some(up),
            }));
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} runs out flat at its ends, which SolidCraft's coil does not: it is \
                     written as a sweep along a drawn path and no longer follows the parameters \
                     of its pitch, height and turns"
                ),
                "coil-as-sweep",
            );
        } else {
            b.more = (2..=profiles.len())
                .map(|i| format!("{name}_{i}"))
                .collect();
            let names = std::iter::once(name.to_string()).chain(b.more.iter().cloned());
            self.out
                .steps
                .extend(names.zip(profiles).map(|(name, profile)| {
                    Step::Coil(Coil {
                        name,
                        sketch: st.name.clone(),
                        profiles: vec![profile],
                        operation,
                        axis: axis.clone(),
                        base: origin,
                        along: if same_way { dir } else { mul(dir, -1.0) },
                        pitch: pitch.clone(),
                        height: height.clone(),
                        turns: turns.clone(),
                        reversed: against == same_way,
                        left_hand: !right,
                    })
                }));
            if let Some(parameter) = unlinked {
                self.lose(
                    "degraded",
                    name,
                    format!("the number of turns of {name} is written as a number; it no longer follows parameter {parameter}"),
                    "coil-turns",
                );
            }
        }
        // the box of a full turn, at both ends
        b.order = self.built.len() + 1;
        let climb = mul(dir, if against { -10.0 * climb } else { 10.0 * climb });
        let mut bbox = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for p in b.outer.iter().flatten() {
            let w = frame.world(p[0], p[1], 0.0);
            let centre = add(origin, mul(dir, dot(sub(w, origin), dir)));
            let r = away(w, origin, dir);
            let reach: V3 = [0, 1, 2].map(|i| r * (1.0 - dir[i] * dir[i]).max(0.0).sqrt());
            for c in [centre, add(centre, climb)] {
                for i in 0..3 {
                    bbox[0][i] = bbox[0][i].min(c[i] - reach[i]);
                    bbox[1][i] = bbox[1][i].max(c[i] + reach[i]);
                }
            }
        }
        b.bbox = Some(bbox);
        self.built.push((number, b));
        if matches!(operation, Operation::New | Operation::Join) {
            for c in corners(&bbox) {
                self.grow(c);
            }
        }
        Ok(())
    }

    /// The profile as one point inside each region of the sketch that belongs to it (in the
    /// SolidCraft sketch); fills `b.outer` and `b.holes`. Docs: MAPPING.md "Profiles".
    fn profiles(&self, st: &SketchState, bounds: &[(u32, &[u32])], b: &mut Built) -> R<Vec<V2>> {
        let m = self.m;
        let mut loops = Vec::new();
        for l in &st.given {
            b.outer.push(polygon(&l.pieces)?);
            loops.push(l.clone());
        }
        // each loop by the pieces of curves it runs along, whichever way round
        let mut seen: Vec<(Vec<(u32, u32, u32, bool)>, bool)> = Vec::new();
        for &(sketch, items) in bounds {
            if sketch != st.number {
                return Err("its profile spans several sketches".into());
            }
            for &l in items {
                if m.type_of(l) == Some(n::TEXT_OUTLINE) {
                    continue;
                }
                let Some(Body::Loop { items, outer }) = m.get_as(l, n::LOOP).map(|r| &r.body)
                else {
                    return Err("a loop of its profile could not be read".into());
                };
                let key = loop_key(items.iter().filter_map(|&i| {
                    match m.get(i).map(|r| &r.body) {
                        Some(Body::EntityReference { entity, start, end, forward, .. }) => {
                            Some((*entity, *start, *end, *forward))
                        }
                        _ => None,
                    }
                }));
                seen.push((key, *outer));
            }
        }
        // the outlines of a text turn one way round, those of the holes in them the other
        let outlines: HashMap<u32, f64> = bounds
            .iter()
            .flat_map(|(_, items)| items.iter())
            .filter_map(|l| Some((*l, regions::loop_area(st.outlines.get(l)?))))
            .collect();
        let way: f64 = outlines.values().sum();
        // the outer loops drawn in the sketch: the place in `loops` and the curves of each
        let mut outlines_of: Vec<(usize, Vec<u32>)> = Vec::new();
        let mut at = 0;
        for &(_, items) in bounds {
            for &l in items {
                if m.type_of(l) == Some(n::TEXT_OUTLINE) {
                    let Some(area) = outlines.get(&l) else {
                        return Err(format!(
                            "its profile is a text in sketch {} that is not carried over",
                            st.name
                        ));
                    };
                    let pieces = st.outlines[&l].clone();
                    let (outer, poly) = (area * way > 0.0, polygon(&pieces)?);
                    if outer {
                        b.outer.push(poly);
                    } else {
                        b.holes.push(poly);
                    }
                    loops.push(regions::Loop { pieces, outer });
                    continue;
                }
                let Some(Body::Loop { items, outer }) = m.get_as(l, n::LOOP).map(|r| &r.body)
                else {
                    return Err("a loop of its profile could not be read".into());
                };
                let (key, _) = &seen[at];
                at += 1;
                // a hole whose curve is also the outline of an area of the profile takes
                // nothing away: the area in it is chosen too (FORMAT.md "Loops")
                if !*outer && !key.is_empty() && seen.iter().any(|(k, o)| *o && k == key) {
                    continue;
                }
                let (pieces, poly) = self.profile_loop(st, items, &mut b.pieces, "profile")?;
                if *outer {
                    outlines_of.push((loops.len(), key.iter().map(|k| k.0).collect()));
                    b.outer.push(poly);
                } else {
                    b.holes.push(poly);
                }
                loops.push(regions::Loop {
                    pieces,
                    outer: *outer,
                });
            }
        }
        if loops.is_empty() {
            return Err("its profile is empty".into());
        }
        if b.outer.is_empty() {
            return Err("its profile has no outer loop".into());
        }
        let used: Vec<u32> = seen.iter().flat_map(|(k, _)| k.iter().map(|c| c.0)).collect();
        self.outlines_that_are_holes(&outlines_of, &used, &mut loops, b);
        let curves: Vec<Shape> = st.shapes.iter().map(|(_, shape)| shape.clone()).collect();
        let (picks, slivers) = regions::picks_and_slivers(&curves, &loops)
            .map_err(|why| format!("{why} (sketch {})", st.name))?;
        b.slivers = slivers;
        b.picks = picks.clone();
        Ok(picks
            .into_iter()
            .map(|p| st.at(p[0] / 10.0, p[1] / 10.0))
            .collect())
    }

    /// Turns an outer loop that lies inside another one into a hole when every curve of it
    /// left a wall in the feature's own step: were the area in it part of the profile, the
    /// walls would lie inside the material and not be there. `outlines` are the places in
    /// `loops` and the curves of `b.outer`, `used` the curves of all loops of the profile.
    /// Docs: FORMAT.md "Loops".
    fn outlines_that_are_holes(
        &self,
        outlines: &[(usize, Vec<u32>)],
        used: &[u32],
        loops: &mut [regions::Loop],
        b: &mut Built,
    ) {
        if outlines.len() < 2 || outlines.len() != b.outer.len() {
            return;
        }
        // nothing to ask the stored history for
        if holes_among(&b.outer, &b.holes, |_| true).is_empty() {
            return;
        }
        let Some(index) = self.current.and_then(|f| self.m.index_of(f)) else {
            return;
        };
        let around = self.around_of(index);
        let Ok(around) = &*around else {
            return;
        };
        let walls: HashSet<u32> = around
            .after
            .iter()
            .flat_map(|s| s.faces.iter().flat_map(|f| &f.made))
            .filter(|name| name.kind == SWEPT && matches!(name.makers[..], [(i, _)] if i == index))
            .map(|name| name.entity)
            .collect();
        // a curve another loop runs along too can owe its wall to that one
        let alone = |curve: &u32| used.iter().filter(|&u| u == curve).count() == 1;
        let walled = |i: usize| {
            let curves = &outlines[i].1;
            !curves.is_empty() && curves.iter().all(|c| walls.contains(c) && alone(c))
        };
        let mut holes = holes_among(&b.outer, &b.holes, walled);
        holes.sort_unstable();
        for i in holes.into_iter().rev() {
            loops[outlines[i].0].outer = false;
            let hole = b.outer.remove(i);
            b.holes.push(hole);
        }
    }

    /// Refuses a fillet or chamfer of a surface's edges (`edges`: what names them): one of
    /// them was made by a feature that makes a surface, and the history kept with the
    /// stored solid proves that the fillet left the solid as it was.
    fn works_on_the_solid(&self, number: u32, edges: &[u32]) -> R<()> {
        let index = self.m.index_of(number);
        if !index.is_some_and(|i| self.inert.contains(&i)) {
            return Ok(());
        }
        let of_a_surface = |maker: &u32| {
            let feature = self.by_index.get(&(false, *maker));
            feature
                .and_then(|&f| self.m.get(f))
                .is_some_and(|f| self.makes_a_surface(f))
        };
        let on_a_surface = edges
            .iter()
            .filter_map(|&item| self.edge_makers(item))
            .any(|makers| makers.iter().any(of_a_surface));
        if on_a_surface {
            return Err("in the file it works on a surface and on no edge of the solid".into());
        }
        Ok(())
    }

    /// Whether a feature made of a profile makes a surface and no solid (operation 5).
    fn makes_a_surface(&self, f: &Record) -> bool {
        let Body::Feature { properties } = &f.body else {
            return false;
        };
        properties.iter().any(|&p| {
            matches!(
                self.m.get_as(p, n::OPERATION).map(|r| &r.body),
                Some(Body::Enum { value: 5 })
            )
        })
    }

    /// The operation of an extrude or revolve (property 0) or of a sweep (2); a cut or
    /// intersect needs a body.
    fn operation(&self, properties: &[u32], at: usize) -> R<Operation> {
        let op = match self.prop(properties, at, n::OPERATION).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        let operation = match op {
            Some(1) => Operation::New,
            Some(2) => Operation::Cut,
            Some(3) => Operation::Join,
            Some(4) => Operation::Intersect,
            _ => {
                return Err(format!(
                    "its operation ({}) is not known",
                    op.map_or("missing".to_string(), |v| v.to_string())
                ))
            }
        };
        if matches!(operation, Operation::Cut | Operation::Intersect) && self.body.is_none() {
            let verb = if operation == Operation::Cut {
                "cut"
            } else {
                "intersect"
            };
            return Err(format!(
                "there is no body for it to {verb}, because earlier features were not carried over"
            ));
        }
        Ok(operation)
    }

    /// Is the entity a line whose two ends are one place? The sketch is given without it.
    fn has_no_length(&self, node: u32) -> bool {
        let ends = self.line(node).and_then(|ln| {
            let (&a, &b) = (ln.points.first()?, ln.points.get(1)?);
            Some((self.point(a)?, self.point(b)?))
        });
        ends.is_some_and(|(a, b)| hypot(a.x - b.x, a.y - b.y) < 1e-9)
    }

    /// The curve a sketch numbers `entity`. Its points are numbered apart: one that has the
    /// number is given only when no curve has it.
    fn sketch_curve(&self, sketch: u32, entity: u32) -> Option<u32> {
        let of = |point| self.attributes.get(&(sketch, point, entity)).copied();
        of(false).or_else(|| of(true))
    }

    /// The point a sketch numbers `entity`, as [`Self::sketch_curve`] gives a curve.
    fn sketch_point(&self, sketch: u32, entity: u32) -> Option<u32> {
        let of = |point| self.attributes.get(&(sketch, point, entity)).copied();
        of(true).or_else(|| of(false))
    }

    /// One loop of a profile (`what`), or the chain of curves of a path: its pieces end to end
    /// and, of a profile, as a polygon (both in stored sketch mm). `lines` gets the end
    /// points of its lines.
    fn profile_loop(
        &self,
        st: &SketchState,
        items: &[u32],
        lines: &mut HashMap<u32, (u32, u32)>,
        what: &str,
    ) -> R<(Vec<Piece>, Vec<V2>)> {
        let m = self.m;
        let open = matches!(what, "path" | "chain");
        let mut pieces: Vec<Piece> = Vec::new();
        for &item in items {
            let Some(Body::EntityReference {
                entity,
                start,
                end,
                forward,
                ..
            }) = m.get_as(item, n::ENTITY_REFERENCE).map(|r| &r.body)
            else {
                return Err(format!("a part of its {what} could not be read"));
            };
            let Some(node) = self.sketch_curve(st.number, *entity) else {
                return Err(format!(
                    "a curve of its {what} was not found in sketch {}",
                    st.name
                ));
            };
            // a line whose two ends are one place adds nothing to the way round
            if !st.ids.contains_key(&node) && self.has_no_length(node) {
                continue;
            }
            // SolidCraft knows the regions of the curves it was given: the curve must be one
            if !st.ids.contains_key(&node) {
                let t = m.type_of(node).unwrap_or("?");
                if self.circle(node).is_some_and(|c| !c.closed && !c.reference) {
                    return Err(format!(
                        "its {what} uses an arc of sketch {} that is not carried over",
                        st.name
                    ));
                }
                if matches!(t, n::LINE | n::CIRCLE) {
                    return Err(format!(
                        "its {what} uses a projected curve of sketch {} that is not carried over",
                        st.name
                    ));
                }
                return Err(format!(
                    "its {what} uses a sketch curve of type {t}, which is not carried over"
                ));
            }
            // the piece of the curve the loop runs along: between two points of the sketch
            let found = |e: u32| {
                self.sketch_point(st.number, e)
                    .filter(|&p| p != 0)
            };
            let mut ends = found(*start).zip(found(*end));
            let mut pts = ends.and_then(|(p, q)| Some((self.point(p)?, self.point(q)?)));
            let mm = |p: Point| [p.x * 10.0, p.y * 10.0];
            if let Some(flat) = st.free.get(&node) {
                let (lo, hi) = flat.range();
                let whole = |forward: bool| {
                    let piece = Piece::whole(flat);
                    if forward {
                        piece
                    } else {
                        piece.reversed()
                    }
                };
                let Some((p, q)) = pts else {
                    pieces.push(whole(*forward));
                    continue;
                };
                let size = (flat.bbox[2] - flat.bbox[0]).max(flat.bbox[3] - flat.bbox[1]);
                let on = |p: Point| {
                    let (t, d) = flat.nearest(mm(p), lo, hi);
                    (d <= 1e-6 * size).then_some(t)
                };
                let (Some(mut from), Some(mut to)) = (on(p), on(q)) else {
                    return Err(format!(
                        "a point of its {what} does not lie on the curve it is said to end"
                    ));
                };
                let piece = |from: f64, to: f64| Piece::Free {
                    c: flat.clone(),
                    from,
                    to,
                };
                if !flat.closed() {
                    if (to - from).abs() <= 1e-12 * (hi - lo) {
                        return Err(format!("a piece of a curve of its {what} has no length"));
                    }
                    pieces.push(piece(from, to));
                    continue;
                }
                // around a closed curve: forward is the way its parameter rises
                let seam = 1e-9 * (hi - lo);
                if hypot(p.x - q.x, p.y - q.y) * 10.0 <= 1e-9 * size {
                    if (from - lo).abs() <= seam || (from - hi).abs() <= seam {
                        pieces.push(whole(*forward));
                    } else if open {
                        return Err(format!("its {what} runs around a closed curve from a point that is not where the curve starts"));
                    } else if *forward {
                        pieces.extend([piece(from, hi), piece(lo, from)]);
                    } else {
                        pieces.extend([piece(from, lo), piece(hi, from)]);
                    }
                    continue;
                }
                if *forward {
                    if (from - hi).abs() <= seam {
                        from = lo;
                    }
                    if (to - lo).abs() <= seam {
                        to = hi;
                    }
                } else {
                    if (from - lo).abs() <= seam {
                        from = hi;
                    }
                    if (to - hi).abs() <= seam {
                        to = lo;
                    }
                }
                if (to > from) == *forward {
                    pieces.push(piece(from, to));
                } else if open {
                    return Err(format!("its {what} runs across the point where a closed curve starts"));
                } else if *forward {
                    pieces.extend([piece(from, hi), piece(lo, to)]);
                } else {
                    pieces.extend([piece(from, lo), piece(hi, to)]);
                }
                continue;
            }
            if let Some(circle) = self.circle(node) {
                let c = self
                    .point(circle.center)
                    .ok_or_else(|| format!("a circle of its {what} has no centre"))?;
                let (c, r) = (mm(c), circle.radius * 10.0);
                if pts.is_none() && !circle.closed {
                    // the whole arc, which runs counter-clockwise from its first end
                    pts = match circle.ends {
                        [a, b, ..] => self.point(*a).zip(self.point(*b)),
                        _ => None,
                    };
                    if !*forward {
                        pts = pts.map(|(p, q)| (q, p));
                    }
                    if pts.is_none() {
                        return Err(format!("an arc of its {what} has no end points"));
                    }
                }
                let turn = if *forward { TAU } else { -TAU };
                pieces.push(match pts.map(|(p, q)| (mm(p), mm(q))) {
                    Some((p, q)) if hypot(p[0] - q[0], p[1] - q[1]) > 1e-9 * r => {
                        let from = (p[1] - c[1]).atan2(p[0] - c[0]);
                        let to = (q[1] - c[1]).atan2(q[0] - c[0]);
                        let sweep = if *forward {
                            (to - from).rem_euclid(TAU)
                        } else {
                            -(from - to).rem_euclid(TAU)
                        };
                        Piece::Arc { c, r, from, sweep }
                    }
                    // once around, from a point on it or from anywhere
                    Some((p, _)) => Piece::Arc {
                        c,
                        r,
                        from: (p[1] - c[1]).atan2(p[0] - c[0]),
                        sweep: turn,
                    },
                    None => Piece::Arc {
                        c,
                        r,
                        from: 0.0,
                        sweep: turn,
                    },
                });
                continue;
            }
            if pts.is_none() {
                ends = self
                    .line(node)
                    .and_then(|ln| Some((*ln.points.first()?, *ln.points.get(1)?)));
                if !*forward {
                    ends = ends.map(|(p, q)| (q, p));
                }
                pts = ends.and_then(|(p, q)| Some((self.point(p)?, self.point(q)?)));
            }
            let (Some(ends), Some((p, q))) = (ends, pts) else {
                return Err(format!("a line of its {what} has no end points"));
            };
            lines.entry(*entity).or_insert(ends);
            pieces.push(Piece::Line(mm(p), mm(q)));
        }
        if open {
            return Ok((pieces, Vec::new()));
        }
        let poly = polygon(&pieces)?;
        Ok((pieces, poly))
    }

    fn grow(&mut self, p: V3) {
        match &mut self.body {
            None => self.body = Some([p, p]),
            Some([lo, hi]) => {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
        }
    }

    fn body_corners(&self) -> Vec<V3> {
        let Some(b) = self.body else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(8);
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    out.push([b[i][0], b[j][1], b[k][2]]);
                }
            }
        }
        out
    }

    /// How far the body reaches along the normal of `frame`, in mm from its plane.
    fn body_range(&self, frame: &Frame) -> (f64, f64) {
        let hs: Vec<f64> = self
            .body_corners()
            .into_iter()
            .map(|c| frame.local(c)[2])
            .collect();
        if hs.is_empty() {
            return (0.0, 0.0);
        }
        (
            hs.iter().copied().fold(f64::INFINITY, f64::min),
            hs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    }

    /// A face fillet between two sides of a body: the edges that a face of the one side
    /// shares with a face of the other on the file's body just before the feature, rounded
    /// with its radius (MAPPING.md "Face fillet"). A full round names the faces between its
    /// sides too: the edges they share with either side, rounded with the radius of the round
    /// the file has there, so that nothing is left of them (MAPPING.md "Full round").
    fn face_fillet(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let Some(Body::FaceFilletSides { sides, between }) = self
            .prop(properties, 10, n::FACE_FILLET_SIDES)
            .map(|r| &r.body)
        else {
            return Err("the two sides it runs between could not be read".into());
        };
        let radius = properties
            .get(12)
            .and_then(|&p| self.parameter(p))
            .map(String::from);
        let full = *between != 0;
        if full == radius.is_some() {
            return Err(if full {
                "it has a face between its sides and a radius too".into()
            } else {
                "it has no radius parameter".into()
            });
        }
        let mut ids: Vec<Vec<u32>> = Vec::new();
        for &side in sides.iter().chain(full.then_some(between)) {
            let faces = match self.m.get_as(side, n::FACE_FILLET_SIDE).map(|r| &r.body) {
                Some(Body::FaceFilletSide { faces }) if !faces.is_empty() => faces,
                _ => return Err("the faces of one of its sides could not be read".into()),
            };
            let mut items = Vec::new();
            for &face in faces {
                match self.m.get_as(face, n::FACE_FILLET_FACE).map(|r| &r.body) {
                    Some(Body::FaceFilletFace { item }) => items.push(*item),
                    _ => return Err("a face of one of its sides could not be read".into()),
                }
            }
            ids.push(self.face_ids(&items, "runs along")?);
        }
        if self.body.is_none() {
            return Err("there is no body to round yet".into());
        }
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the faces it runs along cannot be \
                 picked on the body"
                    .into(),
            );
        }
        let feature = self
            .m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = (self.around)(feature).map_err(|why| {
            format!("the body it rounds cannot be read from the file ({why})")
        })?;
        for id in ids.iter().flatten() {
            let there = |f: &Face| f.matched.iter().any(|m| m.0 == *id);
            if !around.before.iter().flat_map(|s| &s.faces).any(there) {
                return Err("a face it runs along is not on the body the file had before it".into());
            }
        }
        let mut edges: Vec<V3> = Vec::new();
        for solid in &around.before {
            let of = |side: &[u32]| -> HashSet<usize> {
                solid
                    .faces
                    .iter()
                    .filter(|f| f.matched.iter().any(|m| side.contains(&m.0)))
                    .flat_map(|f| &f.loops)
                    .filter_map(|l| match l {
                        brep::Loop::Edges(edges) => Some(edges.iter().map(|e| e.0)),
                        brep::Loop::Vertex(_) => None,
                    })
                    .flatten()
                    .collect()
            };
            let [one, two] = [of(&ids[0]), of(&ids[1])];
            let mut shared: Vec<usize> = match ids.get(2) {
                Some(middle) => {
                    let middle = of(middle);
                    let [a, b] = [&one, &two].map(|side| middle.intersection(side).copied());
                    let (a, b): (Vec<_>, Vec<_>) = (a.collect(), b.collect());
                    if a.is_empty() != b.is_empty() {
                        return Err(
                            "the face it replaces meets only one of its two sides in an edge"
                                .into(),
                        );
                    }
                    // two faces can go by one name (the two ends of a slot): the face it
                    // replaced is the one whose edges the step took away
                    let stays = |e: &usize| {
                        let at = solid.inner[*e][1];
                        let mut points = around.after.iter().flat_map(|s| &s.inner);
                        points.any(|inner| (0..3).all(|i| (inner[1][i] - at[i]).abs() < 1e-6))
                    };
                    a.into_iter().chain(b).filter(|e| !stays(e)).collect()
                }
                None => one.intersection(&two).copied().collect(),
            };
            shared.sort_unstable();
            edges.extend(shared.iter().map(|&e| solid.inner[e][1]));
        }
        if edges.is_empty() {
            return Err(
                "its two sides share no edge, and SolidCraft rounds only faces that meet in one"
                    .into(),
            );
        }
        // every edge the round runs on along is named, because SolidCraft's own chain can
        // reach further than the file's
        let (chain, pieces) = self.chain_of(Some(feature), &edges, &[]);
        edges.extend(pieces);
        while chain {
            let next: Vec<V3> = around
                .before
                .iter()
                .flat_map(|solid| crate::blend::runs_on(solid, &edges))
                .filter(|p| !edges.contains(p))
                .collect();
            if next.is_empty() {
                break;
            }
            edges.extend(next);
        }
        let radius = match radius {
            Some(radius) => radius,
            None => {
                let size = round_of(&around.before, &around.after)?;
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "a full round in Inventor; here both edges of the face it replaces are \
                         rounded by {} mm, the radius of the round in the file, which does not \
                         follow when the width between its sides changes",
                        text(size)
                    ),
                    "full-round",
                );
                format!("{} mm", text(size))
            }
        };
        let fillet = Fillet {
            name: name.to_string(),
            edges: edges.into_iter().map(vec3).collect(),
            radius,
            tangent_chain: false,
            feature: Some(feature),
        };
        let way = self.fillet_ways.iter().find(|(n, _)| n == name).map(|w| w.1);
        match way.and_then(|way| fillet.asked(way)) {
            Some((each, said)) => {
                self.lose("degraded", name, said, "fillet-way");
                self.out.steps.extend(each.into_iter().map(Step::Fillet));
            }
            None => self.out.steps.push(Step::Fillet(fillet)),
        }
        self.built.push((number, Built::new(name, Kind::Fillet)));
        Ok(())
    }

    fn fillet(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        if self.prop(properties, 10, n::FACE_FILLET_SIDES).is_some() {
            return self.face_fillet(number, properties, name);
        }
        let Some(Body::FilletSets { sets }) =
            self.prop(properties, 0, n::FILLET_SETS).map(|r| &r.body)
        else {
            return Err("its edge sets could not be read".into());
        };
        let mut made = 0;
        let mut first_reason: Option<String> = None;
        let before = self.edges_before(number);
        // what names its edges, their keys, and those located without a name
        let mut named: Vec<u32> = Vec::new();
        let mut listed: HashSet<u32> = HashSet::new();
        // the edges of all its sets on the file's body before it
        let mut listed_at: Vec<V3> = Vec::new();
        for &sn in sets {
            if let Some(Body::FilletSet { edges, .. }) =
                m.get_as(sn, n::FILLET_SET).map(|r| &r.body)
            {
                if let Some(Body::EdgeCollection { items }) =
                    m.get_as(*edges, n::EDGE_COLLECTION).map(|r| &r.body)
                {
                    named.extend(items);
                    listed.extend(items.iter().flat_map(|&item| self.edge_keys(item)));
                    for &item in items {
                        listed_at.extend(self.given(&before, item).points);
                    }
                }
            }
        }
        self.works_on_the_solid(number, &named)?;
        if let [set] = sets[..] {
            if let Some(Body::FilletSet { edges: 0, radius }) =
                m.get_as(set, n::FILLET_SET).map(|r| &r.body)
            {
                return self.fillet_all(number, *radius, name);
            }
        }
        for &sn in sets {
            let set = match m.get_as(sn, n::FILLET_SET).map(|r| &r.body) {
                Some(Body::FilletSet { edges, radius }) => Some((*edges, *radius)),
                _ => None,
            };
            let items = set.and_then(|(edges, _)| {
                match m.get_as(edges, n::EDGE_COLLECTION).map(|r| &r.body) {
                    Some(Body::EdgeCollection { items }) => Some(items),
                    _ => None,
                }
            });
            let (Some((_, radius)), Some(items)) = (set, items) else {
                self.lose(
                    "dropped",
                    name,
                    format!("an edge set of {name} could not be read"),
                    "edge-name",
                );
                continue;
            };
            let Some(radius) = self.parameter(radius).map(String::from) else {
                self.lose(
                    "dropped",
                    name,
                    format!("an edge set of {name} has no radius parameter"),
                    "edge-name",
                );
                continue;
            };
            let mut edges: Vec<V3> = Vec::new();
            // the edges as the file's body before the feature has them, while every edge of
            // the set is one of those
            let mut on_body: Option<Vec<V3>> = Some(Vec::new());
            let mut unnamed = 0;
            for &item in items {
                let r = set.map_or(0, |(_, r)| r);
                if matches!(m.get_as(item, n::EDGE_ITEM).map(|r| &r.body), Some(Body::EdgeItem { ids }) if ids.is_empty())
                {
                    unnamed += 1;
                    on_body = None;
                    continue;
                }
                let given = self.given(&before, item);
                if given.kept > 0 {
                    let why = "the file's own body still has the edge after the feature";
                    first_reason.get_or_insert_with(|| why.into());
                    self.lose(
                        "dropped",
                        name,
                        format!("an edge of {name} (radius {radius}) is not rounded: {why}"),
                        "edge-name",
                    );
                }
                if given.kept > 0 || !given.points.is_empty() {
                    for p in given.points {
                        if let Some(points) = on_body.as_mut() {
                            points.push(p);
                        }
                        if !edges.contains(&vec3(p)) {
                            edges.push(vec3(p));
                        }
                    }
                    continue;
                }
                on_body = None;
                let left = self.rounded(number, item, r).or_else(|why| {
                    match self.rounded_between(number, item, r) {
                        Ok(p) => Ok(p),
                        Err(None) => Err(why),
                        Err(Some(between)) if between == why => Err(why),
                        Err(Some(between)) => Err(format!("{between}; and {why}")),
                    }
                });
                match left.or_else(|why| {
                    self.edge_point(item)
                        .map_err(|(code, named)| (code, format!("{named}; and {why}")))
                }) {
                    Err((code, why)) => {
                        let why = match given.why {
                            Some(history) => format!("{why}; and {history}"),
                            None => why,
                        };
                        first_reason.get_or_insert_with(|| why.clone());
                        self.lose(
                            "dropped",
                            name,
                            format!("an edge of {name} (radius {radius}) is not rounded: {why}"),
                            code,
                        )
                    }
                    Ok(p) => {
                        if !edges.contains(&vec3(p)) {
                            edges.push(vec3(p));
                        }
                    }
                }
            }
            if unnamed > 0 {
                let found = self.rounded_unnamed(number, set.map_or(0, |(_, r)| r), &listed);
                for &(key, p) in &found {
                    listed.insert(key);
                    if !edges.contains(&vec3(p)) {
                        edges.push(vec3(p));
                    }
                }
                let (severity, how) = if found.is_empty() {
                    first_reason.get_or_insert_with(|| "its edges have lost their names".into());
                    ("dropped", "they are not rounded".to_string())
                } else {
                    (
                        "degraded",
                        format!(
                            "the {} other edges whose rounds the final body has are rounded in their place",
                            found.len()
                        ),
                    )
                };
                self.lose(
                    severity,
                    name,
                    format!(
                        "{unnamed} edges of {name} (radius {radius}) have lost their names in the file: {how}"
                    ),
                    "edge-name",
                );
            }
            if !edges.is_empty() {
                let feature = self.m.get(number).and_then(|r| r.index);
                let tangent_chain = match on_body.filter(|points| !points.is_empty()) {
                    Some(points) => {
                        let others: Vec<V3> = listed_at
                            .iter()
                            .copied()
                            .filter(|p| !points.contains(p))
                            .collect();
                        let (chain, pieces) = self.chain_of(feature, &points, &others);
                        for piece in pieces {
                            if !edges.contains(&vec3(piece)) {
                                edges.push(vec3(piece));
                            }
                        }
                        chain
                    }
                    None => true,
                };
                made += 1;
                let name = if made == 1 {
                    name.to_string()
                } else {
                    format!("{name}_{made}")
                };
                // asked another way, because SolidCraft refused it as the file has it
                let way = self
                    .fillet_ways
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|&(_, way)| way);
                let fillet = Fillet {
                    name: name.clone(),
                    edges,
                    radius: radius.clone(),
                    tangent_chain,
                    feature,
                };
                match way.and_then(|way| fillet.asked(way)) {
                    Some((each, said)) => {
                        self.lose("degraded", &name, said, "fillet-way");
                        self.out.steps.extend(each.into_iter().map(Step::Fillet));
                    }
                    None => self.out.steps.push(Step::Fillet(fillet)),
                }
            }
        }
        if made == 0 {
            return Err(match first_reason {
                Some(why) => format!("none of its edges could be located ({why})"),
                None => "none of its edges could be located".into(),
            });
        }
        self.built.push((number, Built::new(name, Kind::Fillet)));
        Ok(())
    }

    /// A fillet that names no edge: it rounds all inner edges of the body, or all outer ones,
    /// whichever the stored solid's history shows (docs/inventor/MAPPING.md "Fillet").
    fn fillet_all(&mut self, number: u32, radius: u32, name: &str) -> R<()> {
        let radius =
            self.parameter(radius).map(String::from).ok_or("its edge set has no radius parameter")?;
        let feature = self.m.get(number).and_then(|r| r.index);
        let (edges, inner) = self
            .all_rounded(feature)
            .ok_or("it names no edge, and the stored history does not show which it rounds")?;
        let which = if inner { "inner" } else { "outer" };
        self.lose(
            "degraded",
            name,
            format!(
                "{name} rounds all {which} edges of the body; they are listed here one by one \
                 ({}), and an edge that is new after a change is not rounded",
                edges.len()
            ),
            "fillet-way",
        );
        self.out.steps.push(Step::Fillet(Fillet {
            name: name.to_string(),
            edges: edges.into_iter().map(vec3).collect(),
            radius,
            tangent_chain: false,
            feature,
        }));
        self.built.push((number, Built::new(name, Kind::Fillet)));
        Ok(())
    }

    /// The edges of the one kind (inner: `true`) that the step of `feature` rounded whole:
    /// none of them is left after it, and it made one round face for each.
    fn all_rounded(&self, feature: Option<u32>) -> Option<(Vec<V3>, bool)> {
        let index = feature?;
        let around = (self.around)(index).ok().filter(|a| a.left_out.is_empty())?;
        let made = around
            .after
            .iter()
            .flat_map(|a| &a.faces)
            .filter(|f| f.blends.iter().any(|b| b.0 == index))
            .count();
        let same = |a: V3, b: V3| (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-9);
        let left = |p: V3| {
            around.after.iter().any(|a| a.inner.iter().any(|m| same(m[1], p)))
        };
        [true, false].into_iter().find_map(|inner| {
            let edges: Vec<V3> = around
                .before
                .iter()
                .flat_map(|solid| crate::blend::all_edges(solid, inner))
                .collect();
            (made > 0 && edges.len() == made && !edges.iter().any(|&p| left(p)))
                .then_some((edges, inner))
        })
    }

    /// Whether SolidCraft's tangent chain is left on for a fillet set whose edges are all
    /// edges of the file's body before the feature (their middles: `points`), and the points
    /// to pick besides when it is not (MAPPING.md "Fillet", where the chain would round
    /// more). `others`: the edges of the feature's other sets.
    fn chain_of(&self, feature: Option<u32>, points: &[V3], others: &[V3]) -> (bool, Vec<V3>) {
        let Some((index, around)) =
            feature.and_then(|index| Some((index, (self.around)(index).ok()?)))
        else {
            return (true, Vec::new());
        };
        let same = |a: V3, b: V3| (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-9);
        let mut pieces: Vec<V3> = Vec::new();
        for &at in points {
            for solid in &around.before {
                for piece in crate::blend::pieces(solid, &around.after, at) {
                    if !points.contains(&piece) && !pieces.contains(&piece) {
                        pieces.push(piece);
                    }
                }
            }
        }
        let all: Vec<V3> = points.iter().chain(&pieces).copied().collect();
        // the step made a round face for each edge it names and no more (it rounded no
        // edge besides); the edge one of them
        // runs on into is gone all the same (the round took its place), and one further
        // along is in the body after the step as it was, or that edge itself is and the chain
        // would take it
        let made = around
            .after
            .iter()
            .flat_map(|a| &a.faces)
            .filter(|f| f.blends.iter().any(|b| b.0 == index))
            .count();
        let left = made <= all.len() + others.len()
            && around.before.iter().any(|solid| {
                let mut reached = all.clone();
                loop {
                    let first = reached.len() == all.len();
                    let next = crate::blend::runs_on(solid, &reached);
                    if next.is_empty() {
                        return false;
                    }
                    let kept = |p: &V3| {
                        around
                            .after
                            .iter()
                            .any(|a| a.inner.iter().any(|m| same(m[1], *p)))
                    };
                    if next.iter().any(kept) {
                        return !first
                            || next.iter().any(|p| {
                                kept(p) && crate::blend::rounds_on(solid, &reached, *p)
                            });
                    }
                    reached.extend(next);
                }
            });
        if left {
            (false, pieces)
        } else {
            (true, Vec::new())
        }
    }

    /// The edges that carried an edge id in the file's body just before the fillet or chamfer
    /// `feature` (MAPPING.md "Edges", rule 0); `None` when an earlier feature was lost, so
    /// that the body built here is not that body.
    fn edges_before(&self, feature: u32) -> Option<Result<Vec<GivenEdge>, String>> {
        if self.unfaithful {
            return None;
        }
        Some(match self.m.get(feature).and_then(|r| r.index) {
            Some(index) => (self.given_edges)(index),
            None => Err("the feature could not be read".into()),
        })
    }

    /// The edges of the edge item `item` among those of [`Converter::edges_before`].
    fn given(&self, before: &Option<Result<Vec<GivenEdge>, String>>, item: u32) -> Given {
        let mut out = Given {
            points: Vec::new(),
            kept: 0,
            why: None,
        };
        let edges = match before {
            None => return out,
            Some(Err(why)) => {
                out.why = Some(format!(
                    "the body before the feature cannot be read back from the file ({why})"
                ));
                return out;
            }
            Some(Ok(edges)) => edges,
        };
        let Some(Body::EdgeItem { ids }) = self.m.get_as(item, n::EDGE_ITEM).map(|r| &r.body)
        else {
            return out;
        };
        for &id in ids {
            let key = self
                .by_index
                .get(&(true, id))
                .and_then(|&e| match self.m.get(e)?.body {
                    Body::EdgeId { key } => Some(key),
                    _ => None,
                });
            for edge in edges.iter().filter(|e| e.id == id && Some(e.key) == key) {
                if !edge.worked {
                    out.kept += 1;
                } else if !out.points.contains(&edge.at) {
                    out.points.push(edge.at);
                }
            }
        }
        if out.points.is_empty() && out.kept == 0 {
            out.why =
                Some("no edge of the file's body before the feature stands for its edge id".into());
        }
        out
    }

    /// The name table keys of the edge an edge item stands for.
    fn edge_keys(&self, item: u32) -> Vec<u32> {
        let Some(Body::EdgeItem { ids }) = self.m.get_as(item, n::EDGE_ITEM).map(|r| &r.body)
        else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|&idx| {
                let e = *self.by_index.get(&(true, idx))?;
                match self.m.get(e)?.body {
                    Body::EdgeId { key } => Some(key),
                    _ => None,
                }
            })
            .collect()
    }

    /// The stored solid, when the faces a fillet or chamfer left in it tell where its edges
    /// were on the body built so far; else why not.
    fn final_body(&self) -> Result<&'a Solid, String> {
        if self.unfaithful {
            return Err(
                "an earlier feature is not carried over, so the body is not the one \
                        the file had"
                    .into(),
            );
        }
        self.solid
            .ok_or_else(|| "the final body stored in the file cannot be read".to_string())
    }

    /// A point on the edge `item` of the fillet `feature`, from the round it left in the final
    /// body (MAPPING.md "Edges").
    fn rounded(&self, feature: u32, item: u32, radius: u32) -> Result<V3, String> {
        let solid = self.final_body()?;
        let index = self.m.get(feature).and_then(|r| r.index);
        let radius = self.parameter_value(radius).map(|r| r * 10.0);
        let (Some(index), Some(radius)) = (index, radius) else {
            return Err("the fillet could not be read".into());
        };
        let mut why = "the edge has no name".to_string();
        for key in self.edge_keys(item) {
            match crate::blend::rounded_edge(solid, index, key, radius) {
                Ok(p) => return Ok(p),
                Err(e) => why = e,
            }
        }
        Err(why)
    }

    /// A point on the edge `item` of the fillet `feature`, when its name says between which
    /// two faces it ran and the round it left in the final body lies against both
    /// (MAPPING.md "Edges").
    ///
    /// The error is `None` when the rule does not apply (the body is not the file's, or the
    /// edge is not named so), else what it stopped at.
    fn rounded_between(&self, feature: u32, item: u32, radius: u32) -> Result<V3, Option<String>> {
        let solid = self.final_body().map_err(|_| None)?;
        let index = self.m.get(feature).and_then(|r| r.index);
        let radius = self.parameter_value(radius).map(|r| r * 10.0);
        let (Some(index), Some(radius)) = (index, radius) else {
            return Err(None);
        };
        let mut why = None;
        for key in self.edge_keys(item) {
            match self.between_named(solid, index, key, radius) {
                Ok(p) => return Ok(p),
                Err(None) => {}
                Err(e) => why = e,
            }
        }
        Err(why)
    }

    /// The same for the edge with name table key `key` of the fillet with index `index`.
    fn between_named(
        &self,
        solid: &Solid,
        index: u32,
        key: u32,
        radius: f64,
    ) -> Result<V3, Option<String>> {
        let Some(Body::NameEdgeBetween { faces }) = self
            .names
            .get(&key)
            .and_then(|&e| self.m.get(e))
            .map(|r| &r.body)
        else {
            return Err(None);
        };
        let [first, second] = faces[..] else {
            return Err(None);
        };
        let (a, b) = (self.named_surfaces(first), self.named_surfaces(second));
        let mut why = None;
        for (name, found) in [(first, &a), (second, &b)] {
            if found.is_empty() {
                why = Some(format!("where {} lay is not known", self.face_called(name)));
            }
        }
        for sa in &a {
            for sb in &b {
                match crate::blend::rounded_between(solid, index, key, radius, sa, sb) {
                    Ok(p) => return Ok(p),
                    Err(e) => why = Some(e),
                }
            }
        }
        Err(why)
    }

    /// Points on the edges that the fillet `feature` rounded with the radius parameter
    /// `radius` although none of its edge items names them: `unnamed` items of the file
    /// have lost their names (MAPPING.md "Fillet"). The final body names the round of every
    /// edge; those whose key is not in `listed` are located by the round.
    fn rounded_unnamed(&self, feature: u32, radius: u32, listed: &HashSet<u32>) -> Vec<(u32, V3)> {
        let Ok(solid) = self.final_body() else {
            return Vec::new();
        };
        let index = self.m.get(feature).and_then(|r| r.index);
        let radius = self.parameter_value(radius).map(|r| r * 10.0);
        let (Some(index), Some(radius)) = (index, radius) else {
            return Vec::new();
        };
        let mut keys: Vec<u32> = solid
            .faces
            .iter()
            .flat_map(|f| f.blends.iter())
            .filter(|(f, key)| *f == index && !listed.contains(key))
            .map(|&(_, key)| key)
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys.into_iter()
            .filter_map(|key| {
                crate::blend::rounded_edge(solid, index, key, radius)
                    .ok()
                    .or_else(|| self.between_named(solid, index, key, radius).ok())
                    .map(|p| (key, p))
            })
            .collect()
    }

    /// A face of the name table in words, for a loss message.
    fn face_called(&self, name: (u32, u32)) -> String {
        let entry = self.table_names.get(&name).copied();
        let by = |makers: &[(u32, u32)]| {
            makers
                .iter()
                .map(|mk| match self.by_index.get(&(false, mk.0)) {
                    Some(&f) => self.name_of(f, "feature "),
                    None => "a feature that is not carried over".to_string(),
                })
                .collect::<Vec<_>>()
                .join(" of ")
        };
        match entry.and_then(|e| self.m.get(e)).map(|r| &r.body) {
            Some(Body::NameFace { makers, kind, .. }) => {
                format!("a face of {} (kind {kind})", by(makers))
            }
            Some(Body::NameBlendFace { makers, .. }) => format!("a face left by {}", by(makers)),
            _ => match entry.and_then(|e| self.m.type_of(e)) {
                Some(t) => format!("a face named by an entry of type {t}"),
                None => "a face without a name".to_string(),
            },
        }
    }

    /// The surfaces a face with the name (name table, key) may lie on: the surface of the
    /// faces of the final body with that name, and for a face an extrude made the surface
    /// its sketch gives. The caller checks them against the body.
    fn named_surfaces(&self, name: (u32, u32)) -> Vec<Surface> {
        let mut out: Vec<Surface> = Vec::new();
        let Some(entry) = self.table_names.get(&name).and_then(|&e| self.m.get(e)) else {
            return out;
        };
        let Some(solid) = self.solid else { return out };
        let mut keep = |s: Surface| {
            if !out.contains(&s) {
                out.push(s);
            }
        };
        match &entry.body {
            Body::NameBlendFace { makers, keys } => {
                let (&[(feature, _)], &[key]) = (&makers[..], &keys[..]) else {
                    return out;
                };
                for f in solid
                    .faces
                    .iter()
                    .filter(|f| f.blends.contains(&(feature, key)))
                {
                    keep(solid.surfaces[f.surface].clone());
                }
            }
            Body::NameFace {
                makers,
                entity,
                kind,
            } => {
                let same = |name: &FaceName| same_name(name, makers, *entity, *kind);
                for f in solid.faces.iter().filter(|f| f.made.iter().any(same)) {
                    keep(solid.surfaces[f.surface].clone());
                }
                match makers[..] {
                    [(feature, _)] => {
                        if let Some(s) = self.extruded_surface(feature, *entity, *kind) {
                            keep(s);
                        }
                    }
                    // the copy a mirror made
                    [(mirror, 2), (feature, _)] => {
                        let s = self.extruded_surface(feature, *entity, *kind);
                        if let Some(s) = s.and_then(|s| self.mirror_image(mirror, s)) {
                            keep(s);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        out
    }

    /// A plane or cylinder as the mirror with index `mirror` copies it.
    fn mirror_image(&self, mirror: u32, surface: Surface) -> Option<Surface> {
        let f = *self.by_index.get(&(false, mirror))?;
        self.built(f).filter(|b| b.kind == Kind::Mirror)?;
        let Body::Mirror { plane, .. } = &self.m.get_as(f, n::MIRROR)?.body else {
            return None;
        };
        let Body::Plane {
            origin,
            dir_u,
            dir_v,
        } = &self.m.get_as(*plane, n::PLANE)?.body
        else {
            return None;
        };
        let normal = geom::unit(cross(*dir_u, *dir_v))?;
        let origin = mul(*origin, 10.0);
        let vector = |v: V3| sub(v, mul(normal, 2.0 * dot(v, normal)));
        let point = |p: V3| sub(p, mul(normal, 2.0 * dot(sub(p, origin), normal)));
        match surface {
            Surface::Plane {
                origin: o,
                normal: n,
                u,
            } => Some(Surface::Plane {
                origin: point(o),
                normal: vector(n),
                u: vector(u),
            }),
            Surface::Cone {
                centre,
                axis,
                major,
                radius,
                ratio,
                sine,
                cosine,
            } => Some(Surface::Cone {
                centre: point(centre),
                axis: vector(axis),
                major: vector(major),
                radius,
                ratio,
                sine,
                cosine,
            }),
            _ => None,
        }
    }

    /// The surface of the face that the extrude with index `feature` made from the sketch
    /// entity `entity` (FORMAT.md section 5, face kinds): the plane a line sweeps, the
    /// cylinder a circle or arc sweeps, the plane of a cap.
    fn extruded_surface(&self, feature: u32, entity: u32, kind: u32) -> Option<Surface> {
        let b = self
            .by_index
            .get(&(false, feature))
            .and_then(|&f| self.built(f))
            .filter(|b| b.kind == Kind::Extrude)?;
        let frame = b.frame?;
        let cap = |h: f64| Surface::Plane {
            origin: frame.world(0.0, 0.0, h),
            normal: frame.normal,
            u: frame.x,
        };
        let (far, start) = if b.sign > 0 {
            (b.high, b.low)
        } else {
            (b.low, b.high)
        };
        match kind {
            12 if entity == 0 => Some(cap(far)),
            // two sides: the far end of the second side; no cap in the sketch plane
            4108 if entity == 0 && b.two_sided => Some(cap(start)),
            4 if entity == 0 && b.two_sided => None,
            4 if entity == 0 => Some(cap(start)),
            4108 if entity == 0 => Some(cap(b.low)),
            20 | 4116 => {
                let node = self.sketch_curve(b.sketch, entity)?;
                if let Some(c) = self.circle(node) {
                    let centre = self.point(c.center)?;
                    let radius = c.radius * 10.0;
                    return (radius > 0.0).then(|| Surface::Cone {
                        centre: frame.world(centre.x * 10.0, centre.y * 10.0, 0.0),
                        axis: frame.normal,
                        major: mul(frame.x, radius),
                        radius,
                        ratio: 1.0,
                        sine: 0.0,
                        cosine: 1.0,
                    });
                }
                let ln = self.line(node)?;
                let (p, q) = self.ends_of(&ln)?;
                let origin = frame.world(p.x * 10.0, p.y * 10.0, 0.0);
                let along = sub(frame.world(q.x * 10.0, q.y * 10.0, 0.0), origin);
                let normal = geom::unit(cross(along, frame.normal))?;
                Some(Surface::Plane {
                    origin,
                    normal,
                    u: frame.normal,
                })
            }
            _ => None,
        }
    }

    /// Whether the first of the two faces of `cut` (on `solid`) looks upwards more than the
    /// second at the place where SolidCraft compares them, when that place is known
    /// (MAPPING.md "Chamfer"): the edge runs all the way round between a flat face and a
    /// circular cylinder, SolidCraft compares at the middle of its own edge, and that lies
    /// across the axis from the seam of the cylinder it built.
    fn first_up_across_seam(&self, solid: &Solid, cut: &crate::blend::Between) -> Option<bool> {
        use crate::blend::{outward, LEAD};
        if !cut.whole {
            return None;
        }
        let [a, b] = cut.faces;
        let surface = |face: usize| &solid.surfaces[solid.faces[face].surface];
        let (round, flat, round_first) = match (surface(a), surface(b)) {
            (Surface::Cone { .. }, Surface::Plane { .. }) => (a, b, true),
            (Surface::Plane { .. }, Surface::Cone { .. }) => (b, a, false),
            _ => return None,
        };
        let Surface::Cone {
            centre,
            axis,
            radius,
            ratio,
            sine,
            ..
        } = surface(round)
        else {
            return None;
        };
        if *sine != 0.0 || (ratio - 1.0).abs() > 1e-12 {
            return None;
        }
        let axis = geom::unit(*axis)?;
        let radius = radius.abs();
        let flat_out = outward(solid, flat, cut.at)?;
        let slack = 1e-6 * (1.0 + radius);
        let on_axis = |p: V3| {
            let d = sub(p, *centre);
            let off = sub(d, mul(axis, dot(d, axis)));
            dot(off, off).sqrt() <= slack
        };
        // for each cylinder SolidCraft built there: whether the round face looks up more
        let mut round_up: Vec<bool> = Vec::new();
        // an extruded sketch circle: the edge starts where the circle does, on the sketch's x
        let extruded: Vec<&str> = self
            .out
            .steps
            .iter()
            .filter_map(|s| match s {
                Step::Extrude(x) => Some(x.sketch.as_str()),
                _ => None,
            })
            .collect();
        for step in &self.out.steps {
            let Step::Sketch(sketch) = step else { continue };
            let f = &sketch.frame;
            if !extruded.contains(&sketch.name.as_str()) || dot(f.normal, axis).abs() < 1.0 - 1e-9 {
                continue;
            }
            for item in &sketch.items {
                let Item::Circle {
                    center_at,
                    radius: r,
                    construction: false,
                    ..
                } = item
                else {
                    continue;
                };
                let middle = f.world(center_at[0], center_at[1], 0.0);
                if (r - radius).abs() > slack || !on_axis(middle) {
                    continue;
                }
                let across = sub(*centre, mul(f.x, radius));
                let lead = outward(solid, round, across)?[2] - flat_out[2];
                if lead.abs() <= LEAD {
                    return None;
                }
                round_up.push(lead > 0.0);
            }
        }
        // the wall of a hole drilled level, ending in a face across it: the seam is in its
        // upper half, so the wall looks upwards where the two are compared and the face not
        for &(at, direction, r) in &self.hole_walls {
            if direction[2].abs() > 1e-9
                || dot(direction, axis).abs() < 1.0 - 1e-9
                || (r - radius).abs() > slack
                || !on_axis(at)
            {
                continue;
            }
            let side = geom::unit(cross(axis, [0.0, 0.0, 1.0]))?;
            let wall = outward(solid, round, add(*centre, mul(side, radius)))?;
            if dot(flat_out, axis).abs() < 1.0 - 1e-9 || dot(wall, side) >= 0.0 {
                return None;
            }
            round_up.push(true);
        }
        let up = *round_up.first()?;
        round_up
            .iter()
            .all(|&x| x == up)
            .then_some(up == round_first)
    }

    /// Whether the first of the two faces beside the edge `cut` (on `solid`) is the one
    /// SolidCraft takes as the first of a chamfer: the one that looks upwards more where it
    /// compares them (MAPPING.md "Chamfer"). Else why that cannot be told.
    fn taken_first(&self, solid: &Solid, cut: &crate::blend::Between) -> Result<bool, String> {
        cut.first_looks_up_more()
            .or_else(|| self.first_up_across_seam(solid, cut))
            .ok_or_else(|| {
                format!(
                    "which of its two faces SolidCraft takes first cannot be told ({})",
                    match cut.lead {
                        Some((low, high)) if high - low <= 1e-6 => "both look upwards alike",
                        Some(_) =>
                            "which of them looks upwards more changes along the edge, and \
                             where SolidCraft compares them is not known",
                        None => "how its faces look upwards is not worked out",
                    }
                )
            })
    }

    /// For the edge with its middle at `at` on the bodies the file had before a chamfer:
    /// whether SolidCraft must be told to take the other face, so that the first distance
    /// lies on the face the chamfer names (one of the face ids `named`; FORMAT.md
    /// "Chamfer"). The error is `None` when the named face is not found beside the edge, else
    /// why SolidCraft's choice cannot be told, with the points `ask` gives to look for on the
    /// cut SolidCraft makes.
    fn flip_for_named(
        &self,
        before: &[Solid],
        named: &[u32],
        at: V3,
        ask: impl Fn(&Solid, &crate::blend::Between) -> Option<[V3; 6]>,
    ) -> Result<bool, Option<(String, Option<[V3; 6]>)>> {
        let (solid, edge) = before
            .iter()
            .find_map(|s| crate::blend::edge_at(s, at).map(|e| (s, e)))
            .ok_or(None)?;
        let is_named = |face: usize| {
            solid.faces[face]
                .matched
                .iter()
                .any(|(id, _)| named.contains(id))
        };
        let edge = match (is_named(edge.faces[0]), is_named(edge.faces[1])) {
            (true, false) => edge,
            (false, true) => edge.turned(),
            _ => return Err(None),
        };
        self.taken_first(solid, &edge)
            .map(|first| !first)
            .map_err(|why| Some((why, ask(solid, &edge))))
    }

    fn chamfer(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let Some(Body::EdgeCollection { items }) = self
            .prop(properties, 0, n::EDGE_COLLECTION)
            .map(|r| &r.body)
        else {
            return Err("its edges could not be read".into());
        };
        self.works_on_the_solid(number, items)?;
        let kind = match self.prop(properties, 4, n::CHAMFER_KIND).map(|r| &r.body) {
            Some(Body::Enum { value }) if *value <= 2 => *value,
            Some(Body::Enum { value }) => {
                return Err(format!("its kind ({value}) is not understood"))
            }
            _ => return Err("its kind could not be read".into()),
        };
        let setting = |i: usize| match self.prop(properties, i, n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Some(*value),
            _ => None,
        };
        // off: only the picked edges are cut, not those that run on smoothly from them
        let tangent_chain = setting(5).ok_or("it has a setting (5) that could not be read")?;
        if setting(6) != Some(true) {
            return Err("it has a setting (6) that is not understood".into());
        }
        let parameter = |i: usize| {
            let p = *properties.get(i)?;
            Some((self.parameter(p)?.to_string(), self.parameter_value(p)?))
        };
        let Some((distance, d)) = parameter(2) else {
            return Err("it has no distance parameter".into());
        };
        let d = d * 10.0;
        // (name, value) of the second distance or the angle
        let (mut distance2, angle) = match kind {
            0 => (None, None),
            1 => (
                None,
                Some(parameter(10).ok_or("it has no angle parameter")?),
            ),
            _ => (
                Some(parameter(3).ok_or("it has no second distance parameter")?),
                None,
            ),
        };
        if self.unfaithful {
            self.final_body()?;
        }
        let solid = self.final_body();
        let before = self.edges_before(number);
        let Some(index) = m.get(number).and_then(|r| r.index) else {
            return Err("it could not be read".into());
        };
        // the bodies as the chamfer's own step left them: they have every face it cut, also
        // those that later features took away or cut back
        let (earlier, after): (Vec<Solid>, Vec<Solid>) = if self.unfaithful {
            Default::default()
        } else {
            (self.around)(index)
                .map(|a| (a.before, a.after))
                .unwrap_or_default()
        };
        // the face the feature names: the one its first distance lies on
        let mut named: Vec<u32> = Vec::new();
        if let Some(Body::FaceCollection { items }) = self
            .prop(properties, 1, n::FACE_COLLECTION)
            .map(|r| &r.body)
        {
            for &item in items {
                if let Some(Body::FaceItem { ids }) = m.get_as(item, n::FACE_ITEM).map(|r| &r.body)
                {
                    named.extend(ids.iter().copied());
                }
            }
        }
        let fits = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()));
        // the file can say one distance of a cut that stands at the two (FORMAT.md "Chamfer")
        let mut kind = kind;
        if let (0, Some((second, v))) = (kind, parameter(3)) {
            let at_both = |c: &crate::blend::Cut| {
                let [a, b] = [c.faces[0].distance, c.faces[1].distance];
                let v = v * 10.0;
                !fits(d, v) && (fits(a, d) && fits(b, v) || fits(a, v) && fits(b, d))
            };
            let two = items.iter().any(|&item| {
                self.edge_keys(item).iter().any(|&key| {
                    after
                        .iter()
                        .filter_map(|s| crate::blend::cut_edge(s, index, key).ok())
                        .any(|cuts| cuts.iter().any(at_both))
                })
            });
            if two {
                (kind, distance2) = (2, Some((second, v)));
            }
        }
        // two distances that are one: no face needs to be the first
        let alike = kind == 2 && distance2.as_ref().is_some_and(|(_, v)| fits(d, v * 10.0));
        // where the cut must meet the two faces, when only the parameters say it
        let other = match (&distance2, &angle) {
            (Some((_, v)), _) => Some(crate::blend::Second::Distance(v * 10.0)),
            (None, Some((_, v))) => Some(crate::blend::Second::Angle(*v)),
            (None, None) => None,
        };
        let expected = |solid: &Solid, edge: &crate::blend::Between| {
            crate::blend::touches(solid, edge, d, other?)
        };
        // edges by whether the first face is the one that looks upwards less
        let mut edges: [Vec<V3>; 2] = [Vec::new(), Vec::new()];
        // edges of which only SolidCraft can say it, each with its cut and why
        let mut unsure: Vec<(V3, [V3; 6], String)> = Vec::new();
        let mut lost: Vec<(&'static str, String)> = Vec::new();
        for &item in items {
            let mut given = self.given(&before, item);
            // the pieces of the edge that its id does not stand on are cut with it
            for at in given.points.clone() {
                for solid in &earlier {
                    for piece in crate::blend::pieces(solid, &after, at) {
                        if !given.points.contains(&piece) {
                            given.points.push(piece);
                        }
                    }
                }
            }
            if given.kept > 0 {
                lost.push((
                    "edge-name",
                    "the file's own body still has the edge after the feature".into(),
                ));
                if given.points.is_empty() {
                    continue;
                }
            }
            // the cut the chamfer left: on the body just after the feature, else the final one
            let keys = self.edge_keys(item);
            let measured = after.iter().chain(solid.iter().copied()).find_map(|s| {
                keys.iter()
                    .find_map(|&key| crate::blend::cut_edge(s, index, key).ok())
                    .map(|cuts| (s, cuts))
            });
            let found = match measured {
                Some(found) => Ok(found),
                None => Err(match &solid {
                    Err(why) => why.clone(),
                    Ok(s) => keys
                        .last()
                        .and_then(|&key| crate::blend::cut_edge(s, index, key).err())
                        .unwrap_or_else(|| "the edge has no name".to_string()),
                }),
            };
            // which of the two faces has the stored distance: the first face
            let first = |x: &crate::blend::CutSide, y: &crate::blend::CutSide| match kind {
                0 => fits(x.distance, d) && fits(y.distance, d),
                1 => {
                    fits(x.distance, d)
                        && angle
                            .as_ref()
                            .is_some_and(|(_, v)| (x.angle - v).abs() < 1e-6)
                }
                _ => {
                    fits(x.distance, d)
                        && distance2
                            .as_ref()
                            .is_some_and(|(_, v)| fits(y.distance, v * 10.0))
                }
            };
            // a cut that is not the one the parameters give lies on another face: the chamfer
            // took a face of its edge away, or a face is not flat there
            // so does one whose two faces do not meet at the edge the history gives: it took
            // both faces of its edge away, and the faces behind them have the distances the
            // other way round
            let behind = |body: &Solid, cuts: &[crate::blend::Cut]| {
                let on = |face: usize, p: V3| {
                    crate::blend::nearest(&body.surfaces[body.faces[face].surface], p)
                        .is_none_or(|(at, _)| dot(sub(at, p), sub(at, p)).sqrt() < 1e-3)
                };
                let met = |p: V3| cuts.iter().any(|c| c.faces.iter().all(|f| on(f.face, p)));
                kind != 0
                    && !alike
                    && !given.points.iter().any(|&p| met(p))
                    && given.points.iter().any(|&p| {
                        !matches!(
                            self.flip_for_named(&earlier, &named, p, &expected),
                            Err(None)
                        )
                    })
            };
            let found = found.and_then(|(body, cuts)| {
                let fitting = cuts.iter().any(|c| {
                    first(&c.faces[0], &c.faces[1]) || first(&c.faces[1], &c.faces[0])
                }) && !behind(body, &cuts);
                if fitting || cuts.is_empty() || given.points.is_empty() {
                    Ok((body, cuts))
                } else {
                    Err("the cut in the file's body is not what its parameters give".to_string())
                }
            });
            let (body, cuts) = match found {
                Ok(found) => found,
                // equal distances on both faces: the edge is all the command needs
                Err(_) if (kind == 0 || alike) && !given.points.is_empty() => {
                    for p in given.points {
                        let p = vec3(p);
                        if !edges[0].contains(&p) && !edges[1].contains(&p) {
                            edges[0].push(p);
                        }
                    }
                    continue;
                }
                // the cut cannot be measured: the face the feature names is the first
                Err(why) if !given.points.is_empty() => {
                    for p in given.points {
                        match self.flip_for_named(&earlier, &named, p, &expected) {
                            Ok(flip) => {
                                let p = vec3(p);
                                if !edges[0].contains(&p) && !edges[1].contains(&p) {
                                    edges[flip as usize].push(p);
                                }
                            }
                            Err(Some((taken, Some(touches)))) => {
                                let p = vec3(p);
                                if unsure.iter().all(|(q, _, _)| *q != p) {
                                    unsure.push((p, touches, taken));
                                }
                            }
                            Err(Some((taken, None))) => lost.push(("edge-kind", taken)),
                            Err(None) => lost.push((
                                "edge-kind",
                                format!(
                                    "which of its two faces has the first distance cannot \
                                     be told ({why}; and the face the feature names for it \
                                     is not found beside the edge on the body before it)"
                                ),
                            )),
                        }
                    }
                    continue;
                }
                Err(why) => {
                    lost.push((
                        "edge-name",
                        match given.why {
                            Some(history) => format!("{why}; and {history}"),
                            None => why,
                        },
                    ));
                    continue;
                }
            };
            // the pair of faces whose cut is the one the parameters give
            let Some(cut) = cuts
                .iter()
                .find(|c| first(&c.faces[0], &c.faces[1]) || first(&c.faces[1], &c.faces[0]))
                .or(cuts.first())
            else {
                continue;
            };
            let [a, b] = cut.faces;
            let mut ask = None;
            let flip = match (first(&a, &b), first(&b, &a)) {
                (false, false) => {
                    lost.push((
                        "edge-kind",
                        format!(
                            "the cut in the file's body ({} and {} mm along its faces, at {} \
                             and {} deg to them) is not what its parameters give",
                            text(num(a.distance)),
                            text(num(b.distance)),
                            text(num(a.angle.to_degrees())),
                            text(num(b.angle.to_degrees()))
                        ),
                    ));
                    continue;
                }
                // either face may be the first: the cut is the same
                (true, true) => false,
                // SolidCraft takes the face that looks upwards more as the first
                (a_first, _) => match self.taken_first(body, &cut.between()) {
                    Ok(a_taken) => a_first != a_taken,
                    Err(why) => {
                        ask = Some(why);
                        false
                    }
                },
            };
            // the edge itself where the history has it, else where the cut says it was
            let at = if given.points.is_empty() {
                vec![cut.at]
            } else {
                given.points
            };
            for p in at {
                let p = vec3(p);
                if edges[0].contains(&p)
                    || edges[1].contains(&p)
                    || unsure.iter().any(|(q, _, _)| *q == p)
                {
                    continue;
                }
                match &ask {
                    None => edges[flip as usize].push(p),
                    Some(why) => unsure.push((p, cut.touches, why.clone())),
                }
            }
        }
        let first_reason = lost.first().map(|(_, why)| why.clone());
        for (code, why) in lost {
            self.lose(
                "dropped",
                name,
                format!("an edge of {name} is not cut: {why}"),
                code,
            );
        }
        let mut names: Vec<String> = Vec::new();
        let groups = edges
            .into_iter()
            .enumerate()
            .map(|(flip, edges)| (flip == 1, edges, None));
        let asked = unsure.into_iter().map(|(p, touches, why)| {
            let loss = Loss {
                severity: "dropped",
                subject: name.to_string(),
                message: format!("an edge of {name} is not cut: {why}"),
                code: "edge-kind",
            };
            let unsure = Unsure {
                touches,
                loss,
                turns: 0,
            };
            (false, vec![p], Some(unsure))
        });
        for (flip, edges, unsure) in groups.chain(asked).collect::<Vec<_>>() {
            if edges.is_empty() {
                continue;
            }
            if let Some(unsure) = &unsure {
                self.out.losses.push(unsure.loss.clone());
            }
            let name = if names.is_empty() {
                name.to_string()
            } else {
                format!("{name}_{}", names.len() + 1)
            };
            names.push(name.clone());
            self.out.steps.push(Step::Chamfer(Chamfer {
                name,
                edges,
                distance: distance.clone(),
                distance2: distance2.as_ref().map(|(n, _)| n.clone()),
                angle: angle.as_ref().map(|(n, _)| n.clone()),
                flip,
                tangent_chain,
                unsure,
            }));
        }
        if names.is_empty() {
            return Err(match first_reason {
                Some(why) => format!("none of its edges could be located ({why})"),
                None => "none of its edges could be located".into(),
            });
        }
        self.built.push((number, Built::new(name, Kind::Chamfer)));
        Ok(())
    }

    /// What a pattern or mirror without a list of features repeats: the bodies it names whole, when its
    /// flag says so (FORMAT.md "Patterns", *A pattern of whole solids*).
    fn pattern_solids(&mut self, tail: &[u32]) -> R<PatternSolids> {
        let flag = |i: usize| match self.m.get_as(tail[i], n::BOOLEAN).map(|r| &r.body) {
            Some(Body::Boolean { value }) => Some(*value),
            _ => None,
        };
        let list = tail
            .iter()
            .position(|&r| self.m.type_of(r) == Some(n::BODIES));
        let whole = list.is_some_and(|k| (0..k).any(|i| flag(i) == Some(true)));
        let named = self.bodies_named(tail).unwrap_or_default();
        let (Some(k), true, false) = (list, whole, named.is_empty()) else {
            return Err("it repeats no feature, and no solid it names".into());
        };
        let own = (k + 1 < tail.len()).then(|| flag(k + 1)).flatten();
        let Some(own) = own else {
            return Err("whether its copies join the solid it repeats is not stored".into());
        };
        let Some(bodies) = self.names_known(&named) else {
            return Err(
                "it repeats a whole solid that is in several pieces here, or that no feature \
                 carried over makes"
                    .into(),
            );
        };
        Ok(PatternSolids { bodies, join: !own })
    }

    /// `features` with the features of an entry that only holds some (a Flange: its plate and
    /// its bend) in its place, in their order.
    fn members(&self, features: &[u32]) -> Vec<u32> {
        let made = |h: u32| {
            let body = self.m.get(h).map(|r| &r.body);
            matches!(
                body,
                Some(Body::Feature { .. } | Body::Pattern { .. } | Body::Mirror { .. })
            )
        };
        let mut out = Vec::new();
        for &f in features {
            let holder = self.m.type_of(f).is_some_and(|t| n::HOLDERS.contains(&t));
            let held: Vec<u32> = match self.tree.get(&f) {
                Some((_, held)) if holder => held.iter().copied().filter(|&h| made(h)).collect(),
                _ => Vec::new(),
            };
            if held.is_empty() {
                out.push(f);
            }
            out.extend(held);
        }
        out
    }

    /// The steps a pattern repeats; a source that makes no geometry is named and left out.
    fn pattern_sources(&mut self, features: &[u32], name: &str) -> R<Vec<String>> {
        let mut sources = Vec::new();
        let mut aside = Vec::new();
        for f in self.members(features) {
            match self.made.get(&f) {
                Some(names) if !names.is_empty() => sources.extend(names.iter().cloned()),
                // a source that makes no geometry leaves nothing to repeat (MAPPING.md *Mirror*)
                _ if self.no_geometry(f).is_some() => aside.push(f),
                _ => {
                    let other = self.name_of(f, "feature ");
                    return Err(format!("it repeats {other}, which is not carried over"));
                }
            }
        }
        if sources.is_empty() {
            let other = self.name_of(features.first().copied().unwrap_or(0), "feature ");
            return Err(format!("it repeats {other}, which is not carried over"));
        }
        for f in aside {
            let (other, why) = (self.name_of(f, "feature "), self.no_geometry(f));
            self.out.losses.push(source_left_out(
                name,
                &other,
                why.as_deref(),
                "pattern-source",
            ));
        }
        Ok(sources)
    }

    /// The parts of the cuts `features` that remove nothing where they stand, when the last body
    /// has material where one of their `copies` would have cut: in the file the pattern or
    /// mirror made no copy of them (FORMAT.md "Patterns"). A hole of several that drills air is taken from `sources`; a
    /// region of an extrude in the air is taken from its profile. Never the last one: a source
    /// with no part that cuts stays as it is.
    fn sources_that_cut(
        &mut self,
        features: &[u32],
        sources: &mut Vec<String>,
        name: &str,
        copies: &[Copied],
    ) {
        let Some(last) = self.solid.map(|s| Bodies::of(std::slice::from_ref(s))) else {
            return;
        };
        // whether the last body has material where a copy would have cut from `at` along `dir`,
        // no farther than `deep`
        let uncut = |at: V3, dir: V3, deep: f64| {
            copies.iter().any(|to| {
                let there = to(at);
                match last.start(there, sub(to(add(at, dir)), there), 1e-3) {
                    Start::Inside | Start::Face => true,
                    Start::Air { enters: Some(d), .. } => d < deep - 1e-3,
                    _ => false,
                }
            })
        };
        for &f in features {
            let Some(index) = self.m.get(f).and_then(|r| r.index) else {
                continue;
            };
            let Some(b) = self.built(f) else { continue };
            if b.operation != Some(Operation::Cut) && b.kind != Kind::Hole {
                continue;
            }
            let names: Vec<String> = [&b.name].into_iter().chain(&b.more).cloned().collect();
            if names.len() < 2 && b.picks.len() < 2 {
                continue;
            }
            let around = self.around_of(index);
            let Ok(around) = around.as_ref().as_ref() else {
                continue;
            };
            if !around.left_out.is_empty() || around.before.is_empty() {
                continue;
            }
            let bodies = Bodies::of(&around.before);
            if names.len() > 1 {
                let air: Vec<String> = self
                    .out
                    .steps
                    .iter()
                    .filter_map(|s| match s {
                        Step::Hole(h) if names.contains(&h.name) => {
                            let start = bodies.start(h.position, h.direction, 1e-3);
                            let nothing = Start::Air { enters: None, beside: false };
                            let wide = match &h.form {
                                HoleForm::Plain => &h.diameter,
                                HoleForm::Counterbore { diameter, .. }
                                | HoleForm::Countersink { diameter, .. } => diameter,
                            };
                            let mut all = self.m.records().map(|r| r.number);
                            let d = all.find(|&r| self.parameter(r) == Some(wide.as_str()))?;
                            let d = self.parameter_value(d)? * 10.0;
                            (start == nothing
                                && uncut(h.position, h.direction, 0.0)
                                && bodies.start(h.position, h.direction, d / 2.0) == nothing)
                                .then(|| h.name.clone())
                        }
                        _ => None,
                    })
                    .collect();
                if air.is_empty() || !sources.iter().any(|s| !air.contains(s)) {
                    continue;
                }
                sources.retain(|s| !air.contains(s));
                self.lose(
                    "info",
                    name,
                    format!(
                        "of the holes, {} drill(s) no material, and the file makes no copy of \
                         that: {name} does not repeat it",
                        air.join(", ")
                    ),
                    "pattern-idle",
                );
                continue;
            }
            let Some(b) = self.built(f) else { continue };
            let Some(frame) = &b.frame else { continue };
            let deep = b.high - b.low;
            let idle = b.picks.iter().map(|&p| {
                let points = points_of_region(b, p);
                cuts_air(&bodies, b, &points)
                    && points
                        .iter()
                        .any(|p| uncut(frame.world(p[0], p[1], b.low), frame.normal, deep))
            });
            let idle: Vec<bool> = idle.collect();
            let of = b.name.clone();
            let count = idle.iter().filter(|&&i| i).count();
            if count == 0 || count == idle.len() {
                continue;
            }
            let step = self.out.steps.iter_mut().find_map(|s| match s {
                Step::Extrude(x)
                    if x.name == of && x.taper.is_none() && x.profiles.len() == idle.len() =>
                {
                    Some(x)
                }
                _ => None,
            });
            let Some(step) = step else { continue };
            let mut keep = idle.iter().map(|i| !i);
            step.profiles.retain(|_| keep.next().unwrap_or(true));
            self.lose(
                "degraded",
                &of,
                format!(
                    "{count} region(s) of the profile of {of} cut nothing, and the file makes no \
                     copy of them in {name}; they are left out of the profile, as SolidCraft would \
                     copy them"
                ),
                "pattern-idle",
            );
        }
    }

    /// A sketch driven pattern (FORMAT.md "Patterns", *A copy at each point of a sketch*;
    /// MAPPING.md "Patterns"): its points as the rows of a rectangular pattern.
    fn sketch_pattern(
        &mut self,
        number: u32,
        features: &[u32],
        head: &[u32],
        tail: &[u32],
        name: &str,
    ) -> R<()> {
        let m = self.m;
        if features.is_empty() {
            return Err("it repeats no feature".into());
        }
        let left_out = head.iter().any(|&r| {
            matches!(m.get_as(r, n::LEFT_OUT_COPIES).map(|x| &x.body),
                Some(Body::LeftOutCopies { copies }) if !copies.is_empty())
        });
        if left_out {
            return Err("it leaves out some of its copies, and which ones is not known".into());
        }
        let set = |r: &&u32| {
            matches!(
                m.get_as(**r, n::BOOLEAN).map(|x| &x.body),
                Some(Body::Boolean { value: true })
            )
        };
        if tail.iter().any(|r| set(&r)) {
            return Err("it has a setting that is not understood".into());
        }
        let points = tail.iter().enumerate().find_map(|(at, &r)| {
            match &m.get_as(r, n::PATTERN_POINTS)?.body {
                Body::PatternPoints { points } if !points.is_empty() => Some((at, points)),
                _ => None,
            }
        });
        let Some((at, points)) = points else {
            return Err("the points of its sketch could not be read".into());
        };
        let mut sketch = 0;
        let mut places = Vec::new();
        for &p in points {
            let Some(Body::Point { sketch: of, x, y, .. }) = m.get_as(p, n::POINT).map(|r| &r.body)
            else {
                return Err("a point of its sketch could not be read".into());
            };
            if sketch != 0 && sketch != *of {
                return Err("its points stand in several sketches".into());
            }
            sketch = *of;
            places.push([10.0 * x, 10.0 * y]);
        }
        let Some(Body::Sketch { transform, .. }) = m.get_as(sketch, n::SKETCH).map(|r| &r.body)
        else {
            return Err("its sketch could not be read".into());
        };
        let Some(Body::Transform { matrix: t }) =
            m.get_as(*transform, n::TRANSFORM).map(|r| &r.body)
        else {
            return Err("the placement of its sketch could not be read".into());
        };
        let col = |j: usize| [t[0][j], t[1][j], t[2][j]];
        let (x, y) = (unit(col(0))?, unit(col(1))?);
        // where the original stands: the base point, or the first point when none is stored
        // (it stands right before the points; a count further up can look like its number)
        let base = at.checked_sub(1).map(|i| tail[i]);
        let origin = match base.filter(|&r| m.type_of(r) == Some(n::WORK_POINT)) {
            Some(base) => {
                let Some(base) = m.work_point(base) else {
                    return Err("its base point could not be read".into());
                };
                let from = mul(sub(base, col(3)), 10.0);
                if dot(from, cross(x, y)).abs() > 1e-4 {
                    return Err("its base point stands off the plane of its sketch".into());
                }
                [dot(from, x), dot(from, y)]
            }
            None => places[0],
        };
        let steps: Vec<V2> = places
            .iter()
            .map(|p| [p[0] - origin[0], p[1] - origin[1]])
            .collect();
        let Some(rows) = grid_of(&steps) else {
            return Err("its points do not make one row or grid that starts at the original".into());
        };
        let along = |v: V2| add(mul(x, v[0]), mul(y, v[1]));
        // with faces named, Inventor turns each copy to the face it stands on; only copies that
        // stay in the plane of the original's sketch stand on its face
        let on_faces = tail.iter().any(|&r| {
            matches!(m.get_as(r, n::FACE_COLLECTION).map(|x| &x.body),
                Some(Body::FaceCollection { items }) if !items.is_empty())
        });
        if on_faces {
            for built in features.iter().filter_map(|&f| self.built(f)) {
                let Some(frame) = &built.frame else {
                    return Err(format!(
                        "its copies turn to the faces they stand on, and how {} stands on its \
                         own is not known",
                        built.name
                    ));
                };
                let leaves = |s: &V2| dot(along(*s), frame.normal).abs() > 1e-4;
                if steps.iter().any(leaves) {
                    return Err("some of its copies stand on another face than the original and \
                                are turned to it, and no pattern of SolidCraft does that"
                        .into());
                }
            }
        }
        let mut sources = self.pattern_sources(features, name)?;
        let copied: Vec<Copied> = steps
            .iter()
            .map(|&s| (along(s), hypot(s[0], s[1])))
            .filter(|&(_, far)| far > 1e-6)
            .map(|(o, _)| Box::new(move |p| add(p, o)) as Copied)
            .collect();
        self.sources_that_cut(features, &mut sources, name, &copied);
        let mut offsets = vec![[0.0; 3]];
        let mut made = Vec::new();
        for (step, count) in rows {
            let far = mul(along(step), f64::from(count - 1));
            offsets.extend(offsets.clone().iter().map(|&o| add(o, far)));
            made.push(PatternRow {
                direction: vec3(unit(along(step))?),
                count: count.to_string(),
                spacing: format!("{} mm", text(hypot(step[0], step[1]))),
                centred: false,
            });
        }
        let reach: Vec<V3> = features
            .iter()
            .filter_map(|&f| self.built(f).and_then(|b| b.bbox))
            .flat_map(|b| corners(&b))
            .flat_map(|c| offsets.iter().map(move |&o| add(c, o)).collect::<Vec<_>>())
            .collect();
        let mut made = made.into_iter();
        let Some(first) = made.next() else {
            return Err("it makes no copy".into());
        };
        let second = made.next();
        self.copies_join(&sources);
        self.copies_named(number, name, &sources);
        self.out.steps.push(Step::Pattern(Pattern {
            name: name.to_string(),
            features: sources,
            solids: None,
            kind: PatternKind::Rectangular { first, second },
            skip: Vec::new(),
        }));
        self.built.push((number, Built::new(name, Kind::Pattern)));
        let of = self.name_of(sketch, "its sketch ");
        self.lose(
            "degraded",
            name,
            format!(
                "{name} is written as a rectangular pattern: its copies stand where the points \
                 of sketch {of} have them, and no longer follow those points"
            ),
            "pattern-points",
        );
        for p in reach {
            self.grow(p);
        }
        Ok(())
    }

    /// A rectangular or circular pattern (FORMAT.md "Patterns", MAPPING.md "Patterns").
    fn pattern(
        &mut self,
        number: u32,
        circular: bool,
        features: &[u32],
        head: &[u32],
        tail: &[u32],
        name: &str,
    ) -> R<()> {
        let m = self.m;
        let solids = if features.is_empty() {
            Some(self.pattern_solids(tail)?)
        } else {
            None
        };
        let mut sources = match solids {
            Some(_) => Vec::new(),
            None => self.pattern_sources(features, name)?,
        };
        // copies the pattern leaves out: (place along direction 2, along direction 1) from 1
        let left_out = head
            .iter()
            .find_map(|&r| match &m.get_as(r, n::LEFT_OUT_COPIES)?.body {
                Body::LeftOutCopies { copies } if !copies.is_empty() => Some(copies.clone()),
                _ => None,
            })
            .unwrap_or_default();
        // a flag: `None` when the reference is empty
        let flag = |r: u32| match m.get_as(r, n::BOOLEAN).map(|x| &x.body) {
            Some(Body::Boolean { value }) => Ok(Some(*value)),
            None if r == 0 => Ok(None),
            _ => Err("one of its settings could not be read".to_string()),
        };
        // a count: the number, and the name of its parameter when that is a plain number;
        // else the number itself, and the name of the parameter it no longer follows
        let count = |r: u32| -> R<(u32, String, Option<String>)> {
            let Some(Body::IntParameter { value }) = m.get_as(r, n::INT_PARAMETER).map(|x| &x.body)
            else {
                return Err("its count could not be read".into());
            };
            let linked = m
                .of_type(&[n::INT_LINK])
                .find_map(|l| match l.body {
                    Body::IntLink { parameter, int } if int == r => Some(parameter),
                    _ => None,
                });
            let whole = is_the_count(linked.and_then(|p| self.parameter_value(p)), *value);
            let linked = linked.and_then(|p| self.parameter(p));
            let plain = linked.filter(|name| {
                whole
                    && self
                        .out
                        .parameters
                        .iter()
                        .any(|p| p.name == *name && p.plain())
            });
            Ok(match (plain, linked) {
                (Some(name), _) => (*value, name.to_string(), None),
                (None, other) => (*value, value.to_string(), other.map(String::from)),
            })
        };
        let mut unlinked: Vec<String> = Vec::new();
        // the directions left out because their count is 1 and they have no spacing
        let mut single: Vec<usize> = Vec::new();
        let measure = |r: u32, quantity: Quantity, what: &str| -> R<(f64, String)> {
            let (Some(value), Some(name)) = (self.parameter_value(r), self.parameter(r)) else {
                return Err(format!("its {what} has no parameter"));
            };
            if !self
                .out
                .parameters
                .iter()
                .any(|p| p.name == name && p.quantity == quantity)
            {
                return Err(format!("the parameter of its {what} has another unit"));
            }
            Ok((value, name.to_string()))
        };
        let type_at = |i: usize| tail.get(i).and_then(|&r| m.type_of(r));
        // the corners of what it repeats
        let repeated: Vec<V3> = if solids.is_some() {
            self.body_corners()
        } else {
            features
                .iter()
                .filter_map(|&f| self.built(f).and_then(|b| b.bbox))
                .flat_map(|b| corners(&b))
                .collect()
        };
        let mut reach: Vec<V3> = Vec::new();
        let mut copied: Vec<Copied> = Vec::new();
        // how many places the pattern has along each direction, and whether its left-out
        // copies can be counted off along them
        let mut places = [1, 1];
        let mut counted = true;
        let kind = if circular {
            let Some(k) = (0..tail.len()).find(|&i| {
                type_at(i) == Some(n::INT_PARAMETER)
                    && type_at(i + 1) == Some(n::PARAMETER)
                    && type_at(i + 2) == Some(n::AXIS)
            }) else {
                return Err("its count, angle and axis were not found".into());
            };
            let (copies, count, loose) = count(tail[k])?;
            unlinked.extend(loose);
            let (signed, angle) = measure(tail[k + 1], Quantity::Angle, "angle")?;
            let Some(Body::Axis { origin, direction }) = m.get(tail[k + 2]).map(|r| &r.body) else {
                return Err("its axis could not be read".into());
            };
            let (origin, direction) = (mul(*origin, 10.0), unit(*direction)?);
            let Some(incremental) = flag(head.get(3).copied().unwrap_or(0))? else {
                return Err("whether its angle is the whole angle is not stored".into());
            };
            let mut flags = tail[k + 4..].iter().map(|&r| flag(r));
            let reversed = flags.next().transpose()?.flatten().unwrap_or(false);
            let centred = flags.next().transpose()?.flatten().unwrap_or(false);
            for other in flags {
                if other? == Some(true) {
                    return Err("it has a setting that is not understood".into());
                }
            }
            if copies < 1 || signed == 0.0 {
                return Err(format!(
                    "its count {copies} or angle {signed} is not positive"
                ));
            }
            // a negative angle turns the other way, in the file and in SolidCraft
            let value = signed.abs();
            // the turn from one copy to the next, and the angle SolidCraft is given
            let whole = (value - TAU).abs() < 1e-9;
            let (step, angle) = if incremental {
                let total = value * (f64::from(copies) - 1.0);
                if (value * f64::from(copies) - TAU).abs() < 1e-9 {
                    (value, None)
                } else if total < TAU - 1e-9 {
                    (value, Some(format!("{angle} * ({count} - 1)")))
                } else {
                    return Err("its copies go round more than once".into());
                }
            } else if whole {
                (TAU / f64::from(copies), Some(angle))
            } else if value < TAU {
                (value / (f64::from(copies) - 1.0).max(1.0), Some(angle))
            } else {
                return Err(format!("its angle {value} is more than a full turn"));
            };
            let part = !(whole && !incremental) && angle.is_some();
            // on both sides of a full turn the copies stand where they do on one
            counted = !centred;
            let (reversed, centred) = (reversed && part, centred && part);
            places[0] = copies;
            let sign = if reversed != (signed < 0.0) {
                -1.0
            } else {
                1.0
            };
            for i in 1..copies.min(720) {
                let t = sign * step * place(i, centred);
                copied.push(Box::new(move |p| {
                    let r = sub(p, origin);
                    let along = mul(direction, dot(r, direction));
                    let (u, v) = (sub(r, along), cross(direction, sub(r, along)));
                    add(origin, add(along, add(mul(u, t.cos()), mul(v, t.sin()))))
                }));
            }
            for &corner in &repeated {
                reach.extend(copied.iter().map(|to| to(corner)));
            }
            PatternKind::Circular {
                origin: vec3(origin),
                direction: vec3(direction),
                count,
                angle,
                reversed,
                centred,
            }
        } else {
            let Some(k) = (0..tail.len()).find(|&i| {
                type_at(i) == Some(n::INT_PARAMETER)
                    && (type_at(i + 2) == Some(n::PARAMETER)
                        || matches!(
                            type_at(i + 4),
                            Some(n::PATTERN_PATH | n::PATTERN_PATH_BOUND)
                        ))
            }) else {
                return Err("its counts and spacings were not found".into());
            };
            if tail.len() < k + 6 {
                return Err("it is shorter than a pattern".into());
            }
            let mut rows = Vec::new();
            // the pattern along a path with bends
            let mut bent = None;
            let mut offsets = vec![[0.0; 3]];
            let mut all = vec![[0.0; 3]];
            for d in 0..2 {
                if tail[k + d] == 0 {
                    counted &= d == 1;
                    continue;
                }
                let (copies, count, loose) = count(tail[k + d])?;
                unlinked.extend(loose);
                let at = tail[k + 4 + d];
                let path = match m.pattern_path(at) {
                    Some(path) => {
                        let reversed = flag(path.reversed)? == Some(true);
                        Some(PatternWay::new(&path, reversed)?)
                    }
                    None => None,
                };
                // the copies share out the whole path: the pattern has no spacing then
                let whole = flag(tail.get(k + 8 + d).copied().unwrap_or(0))? == Some(true);
                let (value, spacing) = match (&path, whole) {
                    (Some(path), true) => {
                        (path.length / 10.0, format!("{} mm", num(path.length)))
                    }
                    _ => measure(tail[k + 2 + d], Quantity::Length, "spacing")?,
                };
                // a row of one copies nothing, and SolidCraft takes none without a spacing
                if copies == 1 && value <= 0.0 {
                    counted &= d == 1;
                    single.push(d + 1);
                    continue;
                }
                let vector = match m.get(at).map(|r| &r.body) {
                    _ if path.is_some() => path.as_ref().map_or([0.0; 3], |p| p.tangent),
                    Some(Body::EdgeDirection { reversed, vector }) => match flag(*reversed)? {
                        Some(true) => mul(*vector, -1.0),
                        _ => *vector,
                    },
                    _ => match m.direction(at) {
                        Some(vector) => vector,
                        None => {
                            return Err(format!(
                                "its direction is of a kind that is not read ({})",
                                m.type_of(at).unwrap_or("none")
                            ))
                        }
                    },
                };
                // a negative spacing runs the other way
                let (value, spacing, vector) = if value < 0.0 {
                    (-value, format!("-{spacing}"), mul(vector, -1.0))
                } else {
                    (value, spacing, vector)
                };
                let direction = unit(vector)?;
                let mut flags = (0..)
                    .map_while(|j| tail.get(k + 6 + 2 * j + d))
                    .map(|&r| flag(r));
                let extent = flags.next().transpose()?.flatten().unwrap_or(false);
                let mut centred = false;
                let mut turned = false;
                for (j, other) in flags.enumerate() {
                    match (j, other? == Some(true)) {
                        (0, _) if path.is_some() => {}
                        (1, set) if path.is_some() => turned = set,
                        (2, set) => centred = set,
                        (_, true) => return Err("it has a setting that is not understood".into()),
                        _ => {}
                    }
                }
                if copies < 1 || value <= 0.0 {
                    return Err(format!(
                        "its count {copies} or spacing {value} is not positive"
                    ));
                }
                // the parameter is the whole length of the row: divide it among the gaps
                let around = whole && path.as_ref().is_some_and(|p| p.closed);
                let (step, spacing) = if around {
                    (value / f64::from(copies), format!("{spacing} / ({count})"))
                } else if (extent || whole) && copies > 1 {
                    (
                        value / (f64::from(copies) - 1.0),
                        format!("{spacing} / ({count} - 1)"),
                    )
                } else {
                    (value, spacing)
                };
                places[d] = copies;
                counted &= !centred;
                let last = 10.0 * step * place(copies - 1, centred);
                if let Some(path) = path.filter(|p| p.bends_before(last)) {
                    if d > 0 || tail[k + 1] != 0 || centred {
                        return Err("it has a path with bends beside another direction, or \
                                    copies on both sides along it"
                            .into());
                    }
                    let mark = format!("{name}_path");
                    let (sketch, ids) = path.sketch(&mark)?;
                    for i in 1..copies.min(720) {
                        let to = path.carried(10.0 * step * f64::from(i), turned);
                        reach.extend(repeated.iter().map(|&p| to(p)));
                        copied.push(to);
                    }
                    bent = Some((
                        sketch,
                        PatternKind::Path {
                            sketch: mark,
                            path: ids,
                            count,
                            spacing,
                            turned,
                        },
                    ));
                    break;
                }
                // the outermost copies: the last, and with copies on both sides the one before it
                let far = |i: u32| mul(direction, 10.0 * step * place(i, centred));
                let ends = [far(copies - 1), far(copies.saturating_sub(2))];
                all = all
                    .iter()
                    .flat_map(|&o| (0..copies.min(720)).map(move |i| add(o, far(i))))
                    .collect();
                offsets = offsets
                    .iter()
                    .flat_map(|&o| [o, add(o, ends[0]), add(o, ends[1])])
                    .collect();
                rows.push(PatternRow {
                    direction: vec3(direction),
                    count,
                    spacing,
                    centred,
                });
            }
            for &corner in &repeated {
                reach.extend(offsets.iter().map(|&o| add(corner, o)));
            }
            for o in all.into_iter().skip(1).take(720) {
                copied.push(Box::new(move |p| add(p, o)));
            }
            let mut rows = rows.into_iter();
            match (bent, rows.next()) {
                (Some((sketch, kind)), _) => {
                    self.lose(
                        "degraded",
                        name,
                        format!(
                            "the path of {name} is drawn as the sketch {}, where it stands in \
                             the part, and does not follow the sketch it comes from",
                            sketch.name
                        ),
                        "pattern-path",
                    );
                    self.out.steps.push(Step::Sketch(sketch));
                    kind
                }
                (None, Some(first)) => PatternKind::Rectangular {
                    first,
                    second: rows.next(),
                },
                (None, None) => return Err("it has no direction".into()),
            }
        };
        let skip: Option<Vec<LeftOut>> = left_out
            .iter()
            .map(|&(second, first)| {
                let (first, second) = if circular { (second, first) } else { (first, second) };
                let inside = (1..=places[0]).contains(&first) && (1..=places[1]).contains(&second);
                (counted && inside && (first, second) != (1, 1)).then(|| LeftOut {
                    number: (first - 1) * places[1] + second,
                    steps: [first - 1, second - 1],
                })
            })
            .collect();
        if skip.is_none() {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} leaves out {} of its copies in the part, and which ones is not \
                     known; it is written with all of them, so the body has more of them than \
                     the part",
                    left_out.len()
                ),
                "pattern-skipped",
            );
        }
        // a place left out has material for that reason alone
        if left_out.is_empty() {
            self.sources_that_cut(features, &mut sources, name, &copied);
        }
        self.copies_join(&sources);
        self.copies_named(number, name, &sources);
        if solids.as_ref().is_some_and(|s| s.join) {
            let joined = self.bodies_named(tail).unwrap_or_default();
            self.worked_on.extend(joined.iter().map(|&b| (b, number)));
        }
        self.out.steps.push(Step::Pattern(Pattern {
            name: name.to_string(),
            features: sources,
            solids,
            kind,
            skip: skip.unwrap_or_default(),
        }));
        self.built.push((number, Built::new(name, Kind::Pattern)));
        for d in single {
            self.lose(
                "degraded",
                name,
                format!(
                    "direction {d} of {name} has a count of 1 and no spacing, so it copies nothing; \
                     it is left out, and the pattern no longer follows its count and spacing"
                ),
                "pattern-count",
            );
        }
        for parameter in unlinked {
            self.lose(
                "degraded",
                name,
                format!("a count of {name} is written as a number; it no longer follows parameter {parameter}"),
                "pattern-count",
            );
        }
        for p in reach {
            self.grow(p);
        }
        Ok(())
    }

    /// A generator's parameter by its own name, which stands behind a prefix (`iFeature1:1:`):
    /// the name it has here, and its value.
    fn generated(&self, properties: &[u32], own: &str) -> R<(String, f64)> {
        properties
            .iter()
            .find_map(|&p| match &self.m.get_as(p, n::PARAMETER)?.body {
                Body::Parameter { name, value, .. } if name.rsplit(':').next() == Some(own) => {
                    Some((self.parameter(p)?.to_string(), *value))
                }
                _ => None,
            })
            .ok_or_else(|| format!("its parameter {own} could not be read"))
    }

    /// The planes among a feature's properties: origin (cm) and the two directions.
    fn planes_of(&self, properties: &[u32]) -> Vec<(V3, V3, V3)> {
        properties
            .iter()
            .filter_map(|&p| match self.m.get_as(p, n::PLANE)?.body {
                Body::Plane {
                    origin,
                    dir_u,
                    dir_v,
                } => Some((origin, dir_u, dir_v)),
                _ => None,
            })
            .collect()
    }

    /// A typed number of a step as an expression: the parameter by its name, or the number
    /// with its unit. Says also whether a parameter stands there.
    fn typed(&self, amount: Amount, nodes: &[u32], unit: &str) -> (String, bool) {
        let name = |i: usize| nodes.get(i).and_then(|&p| self.parameter(p));
        let number = |v: f64| (format!("{}{unit}", text(v)), false);
        let value = |i: usize| {
            let value = nodes.get(i).and_then(|&p| self.parameter_value(p));
            value.unwrap_or(0.0) * if unit == " mm" { 10.0 } else { 1.0 }
        };
        match amount {
            Amount::Number(v) => number(v),
            Amount::Given(i) => match name(i) {
                Some(p) => (p.to_string(), true),
                None => number(value(i)),
            },
            Amount::Negated(i) => match name(i) {
                Some(p) => (format!("-{p}"), true),
                None => number(-value(i)),
            },
        }
    }

    /// A feature that moves, turns or scales whole bodies: Move Body, and the direct edits
    /// Move, Rotate and Scale of bodies. The stored matrix says what it does; the numbers the
    /// user typed stand for it where they say the same (FORMAT.md, MAPPING.md "Move body,
    /// direct edit").
    fn place_bodies(&mut self, number: u32, properties: &[u32], name: &str, kind: Kind) -> R<()> {
        let m = self.m;
        let list = properties.get(1).and_then(|&p| m.placements(p));
        let transform = match list.as_deref() {
            Some([one]) => *one,
            Some([]) | None => return Err("how it places the bodies could not be read".into()),
            Some(_) => {
                return Err("it places the bodies several times over, which is not carried over yet"
                    .into())
            }
        };
        let Some(Body::Transform { matrix }) =
            m.get_as(transform, n::TRANSFORM).map(|r| &r.body)
        else {
            return Err("the matrix it places the bodies by could not be read".into());
        };
        let named = self.bodies_named(properties).unwrap_or_default();
        if named.is_empty() {
            return Err("the bodies it works on could not be read".into());
        }
        let Some(bodies) = self.names_known(&named) else {
            return Err(
                "a body it works on has no name here that SolidCraft knows it by: the feature \
                 that made it is not carried over or made it in several pieces, or it was \
                 joined from several bodies"
                    .into(),
            );
        };
        let placed = m.placed_by(transform);
        let values = |nodes: &[u32; 3]| {
            let value = |p: u32| self.parameter_value(p).unwrap_or(f64::NAN);
            nodes.map(value)
        };
        let point = |p: u32| m.work_point(p).map(|p| mul(p, 10.0));
        let corners = self.body_corners();
        // whether every number of the step that the user typed is a parameter there
        let mut linked = true;

        let (step, moved): (Step, Vec<V3>) = if kind == Kind::Scale {
            let Some(Placed::Scale {
                point: centre,
                factors,
                uniform,
            }) = placed
            else {
                return Err("the numbers it scales by could not be read".into());
            };
            let centre = point(centre).ok_or("the point it scales about could not be read")?;
            let uniform = match m.get_as(uniform, n::BOOLEAN).map(|r| &r.body) {
                Some(Body::Boolean { value }) => *value,
                _ => return Err("the numbers it scales by could not be read".into()),
            };
            let by = placing::scaled_by(matrix, centre).ok_or(
                "it does not scale along the part's own directions about its point, which is \
                 not carried over",
            )?;
            let amounts = placing::factors_by(by, values(&factors), uniform);
            let mut texts = Vec::new();
            for a in amounts {
                let (text, given) = self.typed(a, &factors, "");
                linked &= given;
                texts.push(text);
            }
            let moved = corners.iter().map(|&p| placing::scale(by, centre, p));
            (
                Step::Scale(Scale {
                    name: name.to_string(),
                    bodies,
                    origin: vec3(centre),
                    factors: texts,
                }),
                moved.collect(),
            )
        } else {
            let (turned, shift) = placing::parts(matrix);
            if !placing::is_turn(&turned) {
                return Err("its matrix mirrors or distorts the bodies".into());
            }
            let mut turn = None;
            let mut rest = shift;
            if let Some((axis, angle)) = placing::axis_and_angle(&turned) {
                // about the axis it names, by the angle typed
                let given = match placed {
                    Some(Placed::Turn {
                        angle,
                        axis,
                        point: through,
                    }) => (|| {
                        let Body::Axis { origin, direction } = &m.get_as(axis, n::AXIS)?.body
                        else {
                            return None;
                        };
                        let through = match through {
                            Some(p) => point(p)?,
                            None => mul(*origin, 10.0),
                        };
                        let by = self.parameter_value(angle)?;
                        let axis = geom::unit(*direction)?;
                        let axis = placing::turned_by(&turned, shift, through, axis, by)?;
                        Some((vec3(through), axis, self.parameter(angle)?.to_string()))
                    })(),
                    _ => None,
                };
                if given.is_some() {
                    rest = [0.0; 3];
                } else {
                    linked = false;
                }
                let plain = format!("{} deg", text(angle.to_degrees()));
                turn = Some(given.unwrap_or(([0.0; 3], axis, plain)));
            }
            let (by, amounts) = match (&turn, placed) {
                (None, Some(Placed::Drag { by })) => {
                    let given = values(&by).map(|v| v * 10.0);
                    (by, placing::moved_by(rest, given, true))
                }
                (None, Some(Placed::Move { by })) => {
                    let given = values(&by).map(|v| v * 10.0);
                    (by, placing::moved_by(rest, given, false))
                }
                _ => ([0; 3], rest.map(Amount::Number)),
            };
            let translate = amounts.map(|a| {
                let (text, given) = self.typed(a, &by, " mm");
                linked &= given || matches!(a, Amount::Number(v) if num(v) == 0.0);
                text
            });
            let moved = corners.iter().map(|&p| placing::place(&turned, shift, p));
            (
                Step::Move(Move {
                    name: name.to_string(),
                    bodies,
                    turn,
                    translate,
                }),
                moved.collect(),
            )
        };
        for p in moved {
            self.grow(p);
        }
        self.out.steps.push(step);
        self.built.push((number, Built::new(name, kind)));
        if !linked {
            self.lose(
                "degraded",
                name,
                format!(
                    "{name} places the bodies where the file does, by numbers: the parameters \
                     typed for it do not change them here"
                ),
                "placement-numbers",
            );
        }
        Ok(())
    }

    /// The teeth of the spur gear generator: the body is cut down to the tip circle where it
    /// reaches past it, then one gap between two teeth is cut and repeated about the axis.
    /// Docs: FORMAT.md "Spur gear", MAPPING.md "Spur gear".
    fn spur_gear(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let given = |own: &str| self.generated(properties, own);
        if given("da_straighttooth")?.1 < 0.5 {
            return Err("its teeth are helical, which are not carried over yet".into());
        }
        let (count, teeth) = given("da_z")?;
        if !(1.0..=10_000.0).contains(&teeth) || teeth.fract() != 0.0 {
            return Err(format!("its number of teeth {teeth} is not a whole number"));
        }
        let (tip, root, width) = (given("da_da")?, given("da_df")?, given("da_b")?);
        let teeth = Teeth {
            count: (&count, teeth as u32),
            tip: (&tip.0, tip.1 * 10.0),
            root: (&root.0, root.1 * 10.0),
        };
        let (point, axis, blank) = properties
            .iter()
            .find_map(|&p| m.cylinder(p))
            .ok_or("the cylinder it stands on could not be read")?;
        let (origin, x, y) = *self
            .planes_of(properties)
            .first()
            .ok_or("the plane its teeth start at could not be read")?;
        let (axis, x, y) = (unit(axis)?, unit(x)?, unit(y)?);
        let normal = cross(x, y);
        if (dot(normal, axis).abs() - 1.0).abs() > 1e-9 {
            return Err("the plane its teeth start at does not stand across its axis".into());
        }
        // the plane need not start on the axis
        let along = dot(sub(origin, point), axis);
        let frame = Frame {
            origin: mul(add(point, mul(axis, along)), 10.0),
            x,
            y,
            normal,
        };
        let (gap, inside) = teeth
            .gap()
            .ok_or("its numbers do not give the gap between two teeth")?;

        // the teeth run from the plane against its normal
        let mut cut = |own: &str, items: Vec<Item>, inside: V2| {
            let sketch = format!("{own}_sketch");
            self.out.steps.push(Step::Sketch(Sketch {
                name: sketch.clone(),
                plane: SketchPlane::Free,
                frame,
                items,
                wires: Vec::new(),
                shown: Some(false),
            }));
            self.out.steps.push(Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name: own.to_string(),
                sketch,
                profiles: vec![inside],
                operation: Operation::Cut,
                direction: Direction::Negative,
                distance: Some(width.0.clone()),
                distance2: None,
                to: None,
                from: None,
                taper: None,
            }));
        };
        let mut b = Built::new(name, Kind::SpurGear);
        // a shaft thicker than the gear is turned down first, a ring bored out
        let reach = blank * 10.0;
        if teeth.internal() || reach > tip.1 * 5.0 + 1e-6 {
            let own = format!("{name}_tip");
            let (items, inside) = teeth.to_tip(reach * 1.1);
            cut(&own, items, inside);
            b.more.push(own);
        }
        cut(name, gap, inside);
        let all = format!("{name}_teeth");
        self.out.steps.push(Step::Pattern(Pattern {
            name: all.clone(),
            features: vec![name.to_string()],
            solids: None,
            kind: PatternKind::Circular {
                origin: vec3(frame.origin),
                direction: vec3(normal),
                count: count.clone(),
                angle: None,
                reversed: false,
                centred: false,
            },
            skip: Vec::new(),
        }));
        b.more.push(all);
        b.operation = Some(Operation::Cut);
        self.built.push((number, b));
        Ok(())
    }

    /// The keyways a generator cuts in a shaft or in a hub's bore
    /// (docs/inventor/MAPPING.md "Shaft keyway, hub keyway").
    fn keyway(&mut self, number: u32, properties: &[u32], name: &str, kind: Kind) -> R<()> {
        let m = self.m;
        let given = |own: &str| -> R<(String, f64)> {
            let (parameter, value) = self.generated(properties, own)?;
            Ok((parameter, value * 10.0))
        };
        let shaft = kind == Kind::ShaftKeyway;
        let (diameter, width, depth) = (given("da_d")?, given("da_b")?, given("da_t")?);
        let (count, copies) = self.generated(properties, "da_N")?;
        if !(1.0..=1000.0).contains(&copies) || copies.fract() != 0.0 {
            return Err(format!("its number of keyways {copies} is not a whole number"));
        }
        // the angle is the whole one, or the step from one keyway to the next
        let apart = self.generated(properties, "da_angle")?.1;
        let round = |angle: f64| (angle - TAU).abs() < 1e-6;
        if copies > 1.0 && !round(apart) && !round(apart * copies) {
            return Err(format!(
                "its {copies} keyways do not stand evenly around the axis, which is not carried over yet"
            ));
        }
        let turned = self.generated(properties, "da_a")?.1;
        let corner = given("da_RR").ok().filter(|r| r.1 > 1e-6);

        let on_axis = if shaft {
            properties.iter().find_map(|&p| m.cylinder(p)).map(|c| c.0)
        } else {
            properties.iter().find_map(|&p| m.work_point(p))
        }
        .ok_or("the axis it stands about could not be read")?;
        let planes = self.planes_of(properties);
        let (Some(&start), Some(&reference)) = (planes.first(), planes.get(1)) else {
            return Err("the planes it is placed by could not be read".into());
        };
        let normal = unit(cross(start.1, start.2))?;
        let first = cross(normal, unit(cross(reference.1, reference.2))?);
        if (dot(first, first) - 1.0).abs() > 1e-9 {
            return Err("the plane its angle counts from does not stand along the axis".into());
        }
        // the angle counts down about the start plane's normal
        let (sin, cos) = turned.sin_cos();
        let out = sub(mul(first, cos), mul(cross(normal, first), sin));
        // the start plane need not begin on the axis
        let along = dot(sub(start.0, on_axis), normal);
        let centre = mul(add(on_axis, mul(normal, along)), 10.0);

        let mut bore = None;
        let (frame, items, inside, extent) = if shaft {
            for own in ["da_X1", "da_X2"] {
                if (given(own)?.1 - width.1 / 2.0).abs() > 1e-6 {
                    return Err("its ends are not round, which is not carried over yet".into());
                }
            }
            let (length, offset) = (given("da_gl")?, given("da_X")?);
            let (items, inside) = keyway::Slot {
                width: (&width.0, width.1),
                length: (&length.0, length.1),
                offset: (&offset.0, offset.1),
            }
            .outline()
            .ok_or("its numbers do not give a slot")?;
            // on the shaft's wall, along the shaft away from the start plane
            let x = mul(normal, -1.0);
            let frame = Frame {
                origin: add(centre, mul(out, diameter.1 / 2.0)),
                x,
                y: cross(out, x),
                normal: out,
            };
            let floor = (corner.as_ref()).map(|_| {
                let along = add(mul(x, inside[0]), mul(frame.y, width.1 / 2.0));
                add(add(frame.origin, along), mul(out, -depth.1))
            });
            (frame, items, inside, (depth.0.clone(), Some(depth.0.clone()), floor))
        } else {
            let &end = planes.get(2).ok_or("the plane it ends at could not be read")?;
            let across = unit(cross(end.1, end.2))?;
            let length = dot(sub(start.0, end.0), normal) * 10.0;
            if (dot(across, normal).abs() - 1.0).abs() > 1e-9 || length < 1e-6 {
                return Err("the plane it ends at does not lie behind the one it starts at".into());
            }
            let groove = keyway::Groove {
                bore: (&diameter.0, diameter.1),
                width: (&width.0, width.1),
                depth: (&depth.0, depth.1),
                corner: corner.as_ref().map(|c| (c.0.as_str(), c.1)),
            };
            let (items, inside) = groove
                .outline()
                .ok_or("its numbers do not give a keyway")?;
            if self.made_wall(centre, normal, diameter.1 / 2.0) {
                bore = Some(groove.circle());
            }
            let frame = Frame {
                origin: centre,
                x: cross(out, normal),
                y: out,
                normal,
            };
            (frame, items, inside, (format!("{} mm", num(length)), None, None))
        };
        let (distance, distance2, floor) = extent;
        if floor.is_some() && copies > 1.0 {
            return Err("its several keyways have round corners at the floor, which are not carried over yet".into());
        }
        let mut b = Built::new(name, kind);
        let mut cut = |own: &str, frame, items, inside, distance, distance2| {
            let sketch = format!("{own}_sketch");
            self.out.steps.push(Step::Sketch(Sketch {
                name: sketch.clone(),
                plane: SketchPlane::Free,
                frame,
                items,
                wires: Vec::new(),
                shown: Some(false),
            }));
            self.out.steps.push(Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name: own.to_string(),
                sketch,
                profiles: vec![inside],
                operation: Operation::Cut,
                direction: Direction::Negative,
                distance: Some(distance),
                distance2,
                to: None,
                from: None,
                taper: None,
            }));
        };
        if let Some((items, inside)) = bore {
            let own = format!("{name}_bore");
            cut(&own, frame.clone(), items, inside, distance.clone(), None);
            b.more.push(own);
        }
        cut(name, frame, items, inside, distance, distance2);
        if let (Some(at), Some((radius, _))) = (floor, corner) {
            let own = format!("{name}_floor");
            self.out.steps.push(Step::Fillet(Fillet {
                name: own.clone(),
                edges: vec![vec3(at)],
                radius,
                tangent_chain: true,
                feature: None,
            }));
            b.more.push(own);
        }
        if copies > 1.0 {
            let own = format!("{name}_all");
            self.out.steps.push(Step::Pattern(Pattern {
                name: own.clone(),
                features: vec![name.to_string()],
                solids: None,
                kind: PatternKind::Circular {
                    origin: vec3(centre),
                    direction: vec3(normal),
                    count,
                    angle: None,
                    reversed: false,
                    centred: false,
                },
                skip: Vec::new(),
            }));
            b.more.push(own);
        }
        b.operation = Some(Operation::Cut);
        self.built.push((number, b));
        Ok(())
    }

    /// What the shaft generator cuts into a section of its shaft
    /// (docs/inventor/MAPPING.md "Cuts of the shaft generator").
    fn shaft_cut(&mut self, number: u32, properties: &[u32], name: &str, form: Form) -> R<()> {
        let mm = |own: &str| -> R<shaft::Number> {
            let (parameter, value) = self.generated(properties, own)?;
            Ok((parameter, value * 10.0))
        };
        let bare = |own: &str| Ok::<_, String>(self.generated(properties, own)?.1);
        let angle = match form {
            Form::Flats | Form::Slot | Form::Hole => bare("DA_ANG")?,
            Form::Polygon => bare("DA_A")?,
            _ => 0.0,
        };
        if angle.abs() > 1e-9 {
            return Err("it is turned about the shaft, which is not carried over yet".into());
        }
        if form == Form::Slot && bare("DA_N")? != 1.0 {
            return Err("it has several keyways, which are not carried over yet".into());
        }
        let back = match form {
            Form::Polygon => false,
            _ => match bare("DA_DIRECTION")? {
                d if d == 0.0 => false,
                d if d == 1.0 => true,
                _ => return Err("the end it counts from could not be read".into()),
            },
        };
        let (from, length) = (mm("DA_DIST")?, mm("DA_LEN")?);
        let diameter = mm(if form == Form::Polygon { "DA_Dout" } else { "DA_DIAM" })?;
        let gap = match form {
            Form::Polygon | Form::Cone => None,
            _ => Some(mm("DA_DIST_X")?),
        };
        let &(at, u, v) =
            (self.planes_of(properties).first()).ok_or("the plane it is placed by could not be read")?;
        if let Some(point) = properties.iter().find_map(|&p| self.m.work_point(p)) {
            if (0..3).any(|k| (point[k] - at[k]).abs() > 1e-6) {
                return Err("the point it is placed by does not lie in its plane's origin".into());
            }
        }
        // the plane stands square to the shaft
        let (x, out) = (unit(cross(u, v))?, unit(u)?);
        let normal = cross(x, out);
        let centre = mul(at, 10.0);
        let sketched = |wide: &shaft::Number| shaft::start(&from, &length, gap.as_ref(), wide, back);
        let half = (format!("{} / 2", diameter.0), diameter.1 / 2.0);
        // the cut reaches past the shaft's wall
        let past = diameter.clone();
        let none = "its numbers do not give a cut";
        let (mut frame, mut turns, mut copies) = (
            Frame { origin: centre, x, y: out, normal },
            false,
            None,
        );
        let mut through = diameter.0.clone();
        let (items, inside) = match form {
            Form::Flats => {
                let (long, wide) = (mm("DA_L")?, mm("DA_W")?);
                // the flats lie along the plane, one on either side of it
                frame = Frame { y: normal, normal: cross(x, normal), ..frame };
                copies = Some("2".to_string());
                let low = (format!("{} / 2", wide.0), wide.1 / 2.0);
                shaft::strip(&sketched(&long), &long, &low, &past)
            }
            Form::Polygon => {
                let (count, sides) = self.generated(properties, "DA_N")?;
                if !(3.0..=1000.0).contains(&sides) || sides.fract() != 0.0 {
                    return Err(format!("its number of sides {sides} is not a whole number"));
                }
                let low = (
                    format!("{} * cos(180 deg / {count})", half.0),
                    half.1 * (PI / sides).cos(),
                );
                copies = Some(count);
                shaft::strip(&from, &length, &low, &past)
            }
            Form::Groove => {
                let (wide, floor) = (mm("DA_M")?, mm("DA_D1")?);
                turns = true;
                let low = (format!("{} / 2", floor.0), floor.1 / 2.0);
                shaft::strip(&sketched(&wide), &wide, &low, &past)
            }
            Form::RoundGroove => {
                let (radius, depth) = (mm("DA_R")?, mm("DA_H")?);
                turns = true;
                let high = (
                    format!("{} - {} + {}", half.0, depth.0, radius.0),
                    half.1 - depth.1 + radius.1,
                );
                if high.1 - radius.1 < 1e-6 {
                    return Err(none.into());
                }
                let round = (format!("2 * {}", radius.0), 2.0 * radius.1);
                shaft::round(&sketched(&("0 mm".into(), 0.0)), &high, &round)
            }
            Form::Cone => {
                let (long, (lean, angle)) = (mm("DA_Z1")?, self.generated(properties, "DA_A")?);
                turns = true;
                let end = shaft::start(&from, &length, None, &("0 mm".into(), 0.0), back);
                let sign = if back { -1.0 } else { 1.0 };
                let near = (
                    format!("{} {} {}", end.0, if back { '-' } else { '+' }, long.0),
                    end.1 + sign * long.1,
                );
                let low = (
                    format!("{} - {} / tan({lean})", half.0, long.0),
                    half.1 - long.1 / angle.tan(),
                );
                shaft::wedge(&near, &end, &low, &half)
            }
            Form::Slot => {
                let (long, wide, depth) = (mm("DA_L")?, mm("DA_B")?, mm("DA_T")?);
                let offset = sketched(&long);
                frame = Frame {
                    origin: add(centre, mul(out, half.1)),
                    x,
                    y: cross(out, x),
                    normal: out,
                };
                through = depth.0;
                keyway::Slot {
                    width: (&wide.0, wide.1),
                    length: (&long.0, long.1),
                    offset: (&offset.0, offset.1),
                }
                .outline()
            }
            Form::Hole => {
                let wide = mm("DA_D")?;
                frame = Frame { y: cross(out, x), normal: out, ..frame };
                through = format!("2 * {}", diameter.0);
                let zero = ("0 mm".to_string(), 0.0);
                shaft::round(&sketched(&zero), &zero, &wide)
            }
        }
        .ok_or(none)?;
        let sketch = format!("{name}_sketch");
        self.out.steps.push(Step::Sketch(Sketch {
            name: sketch.clone(),
            plane: SketchPlane::Free,
            frame,
            items,
            wires: Vec::new(),
            shown: Some(false),
        }));
        let (name, profiles) = (name.to_string(), vec![inside]);
        let slot = form == Form::Slot;
        self.out.steps.push(if turns {
            Step::Revolve(Revolve {
                name: name.clone(),
                sketch,
                profiles,
                operation: Operation::Cut,
                axis: RevolveAxis::Free { origin: vec3(centre), direction: x },
                angle: None,
                direction: Direction::Positive,
            })
        } else {
            Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name: name.clone(),
                sketch,
                profiles,
                operation: Operation::Cut,
                direction: if slot { Direction::Negative } else { Direction::Symmetric },
                distance2: slot.then(|| through.clone()),
                distance: Some(through),
                to: None,
                from: None,
                taper: None,
            })
        });
        let mut b = Built::new(&name, Kind::ShaftCut(form));
        if let Some(count) = copies {
            let own = format!("{name}_all");
            self.out.steps.push(Step::Pattern(Pattern {
                name: own.clone(),
                features: vec![name],
                solids: None,
                kind: PatternKind::Circular {
                    origin: vec3(centre),
                    direction: vec3(x),
                    count,
                    angle: None,
                    reversed: false,
                    centred: false,
                },
                skip: Vec::new(),
            }));
            b.more.push(own);
        }
        b.operation = Some(Operation::Cut);
        self.built.push((number, b));
        Ok(())
    }

    /// The tooth of a synchronous belt, `iSBeltToothT`: the outline of its sketch drawn out by
    /// the belt's width to both sides, and the two edges of its tip rounded
    /// (docs/inventor/MAPPING.md "Belt tooth").
    fn belt_tooth(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let (width, across) = self.generated(properties, "da_B")?;
        let (radius, round) = self.generated(properties, "da_ra")?;
        let height = self.generated(properties, "da_Ht")?.1 + self.generated(properties, "da_a")?.1;
        let (d, height) = (across * 10.0, height * 10.0);
        if d <= 0.0 {
            return Err("its width is not above 0".into());
        }
        let items = properties
            .iter()
            .find_map(|&p| match &m.get_as(p, n::SKETCH_ITEMS)?.body {
                Body::SketchItems { items } => Some(items.as_slice()),
                _ => None,
            })
            .ok_or("the curves of its sketch could not be read")?;
        let sides: Vec<(u32, u32)> = items
            .iter()
            .filter_map(|&i| match m.get(i)?.body {
                Body::Line { sketch, construction: false, .. } => Some((i, sketch)),
                _ => None,
            })
            .collect();
        let [(_, sketch), _, _, _] = sides[..] else {
            return Err("its sketch does not hold four lines".into());
        };
        let slot = self.need_sketch(sketch)?;
        let st = &self.sketches[slot];
        let mut left = Vec::new();
        for (side, _) in &sides {
            let shape = st.ids.get(side).and_then(|id| st.shapes.iter().find(|s| s.0 == *id));
            let Some((_, Shape::Segment(a, b))) = shape else {
                return Err("a line of its sketch was not carried over".into());
            };
            left.push((*a, *b));
        }
        let near = |a: V2, b: V2| hypot(a[0] - b[0], a[1] - b[1]) < 1e-6;
        let (start, mut end) = left.remove(0);
        let mut corners = vec![start];
        while let Some(i) = left.iter().position(|s| near(s.0, end) || near(s.1, end)) {
            let (a, b) = left.remove(i);
            corners.push(end);
            end = if near(a, end) { b } else { a };
        }
        if !left.is_empty() || !near(end, start) {
            return Err("the lines of its sketch do not close".into());
        }
        let tip: Vec<V2> =
            corners.iter().copied().filter(|c| (c[1].abs() - height).abs() < 1e-6).collect();
        if tip.len() != 2 {
            return Err("the tip of the tooth was not found in its sketch".into());
        }
        let next = corners.iter().cycle().skip(1);
        let pieces = corners.iter().zip(next).map(|(a, b)| Piece::Line(*a, *b)).collect();
        let (frame, drawn) = (st.frame(), st.name.clone());
        let mut b = Built::new(name, Kind::Extrude);
        b.sketch = sketch;
        b.frame = Some(frame);
        let mut st = std::mem::take(&mut self.sketches[slot]);
        let given = std::mem::replace(&mut st.given, vec![regions::Loop { pieces, outer: true }]);
        let profiles = self.profiles(&st, &[], &mut b);
        st.given = given;
        self.sketches[slot] = st;
        let profiles = profiles?;
        b.operation = Some(Operation::Join);
        b.exact_range = true;
        (b.low, b.high) = (-d / 2.0, d / 2.0);
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch: drawn,
            profiles,
            operation: Operation::Join,
            direction: Direction::Symmetric,
            distance: Some(width),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        if round > 1e-6 {
            let rounded = format!("{name}_round");
            self.out.steps.push(Step::Fillet(Fillet {
                name: rounded.clone(),
                edges: tip.iter().map(|c| frame.world(c[0], c[1], 0.0)).collect(),
                radius,
                tangent_chain: false,
                feature: None,
            }));
            b.more.push(rounded);
        }
        self.keep_extrude(number, b, &frame, Operation::Join);
        Ok(())
    }

    /// The round pocket of the feature `IPS40SeriesCutout`: the full circle of its sketch, cut
    /// against the sketch's normal (docs/inventor/MAPPING.md "Profile cutout").
    fn profile_cutout(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let (distance, depth) = self.generated(properties, "CutoutDepth")?;
        let d = depth * 10.0;
        if d <= 0.0 {
            return Err("its depth is not above 0".into());
        }
        let items = properties
            .iter()
            .find_map(|&p| match &m.get_as(p, n::SKETCH_ITEMS)?.body {
                Body::SketchItems { items } => Some(items.as_slice()),
                _ => None,
            })
            .ok_or("the curves of its sketch could not be read")?;
        let mut circles = items.iter().filter_map(|&i| match m.get(i)?.body {
            Body::Circle { sketch, closed: true, construction: false, .. } => Some((i, sketch)),
            _ => None,
        });
        let (Some((circle, sketch)), None) = (circles.next(), circles.next()) else {
            return Err("its sketch does not hold one full circle".into());
        };
        let slot = self.need_sketch(sketch)?;
        let st = &self.sketches[slot];
        let shape = st.ids.get(&circle).and_then(|id| st.shapes.iter().find(|s| s.0 == *id));
        let Some((_, Shape::Circle(c, r))) = shape else {
            return Err("the circle of its sketch was not carried over".into());
        };
        let pieces = vec![Piece::Arc { c: *c, r: *r, from: 0.0, sweep: TAU }];
        let (frame, flip, drawn) = (st.frame(), st.flip, st.name.clone());
        let mut b = Built::new(name, Kind::Extrude);
        b.sketch = sketch;
        b.frame = Some(frame);
        let mut st = std::mem::take(&mut self.sketches[slot]);
        let given = std::mem::replace(&mut st.given, vec![regions::Loop { pieces, outer: true }]);
        let profiles = self.profiles(&st, &[], &mut b);
        st.given = given;
        self.sketches[slot] = st;
        let profiles = profiles?;
        b.operation = Some(Operation::Cut);
        b.sign = -1;
        b.exact_range = true;
        (b.low, b.high) = (-d, 0.0);
        self.out.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: name.to_string(),
            sketch: drawn,
            profiles,
            operation: Operation::Cut,
            direction: if flip { Direction::Positive } else { Direction::Negative },
            distance: Some(distance),
            distance2: None,
            to: None,
            from: None,
            taper: None,
        }));
        self.keep_extrude(number, b, &frame, Operation::Cut);
        Ok(())
    }

    /// A flange the generator of belt pulleys puts on a side of the pulley
    /// (docs/inventor/MAPPING.md "Pulley flange").
    fn pulley_flange(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let given = |own: &str| -> R<(String, f64)> {
            let (parameter, value) = self.generated(properties, own)?;
            Ok((parameter, value * 10.0))
        };
        let (width, height, base) = (given("da_wf")?, given("da_hf")?, given("da_D0")?);
        let lean = self.generated(properties, "da_BendAng")?;
        let Some((origin, direction)) = properties.iter().find_map(|&p| {
            match self.m.get_as(p, n::AXIS)?.body {
                Body::Axis { origin, direction } => Some((origin, direction)),
                _ => None,
            }
        }) else {
            return Err("its axis could not be read".into());
        };
        let planes = self.planes_of(properties);
        let &(at, u, v) = planes.first().ok_or("the side it stands on could not be read")?;
        let (normal, axis) = (unit(cross(u, v))?, unit(direction)?);
        if (dot(normal, axis).abs() - 1.0).abs() > 1e-9 {
            return Err("the side it stands on is not square to its axis".into());
        }
        let centre = mul(add(origin, mul(normal, dot(sub(at, origin), normal))), 10.0);
        let (items, inside) = rim::Rim {
            width: (&width.0, width.1),
            height: (&height.0, height.1),
            base: (&base.0, base.1),
            lean: (&lean.0, lean.1),
        }
        .outline()
        .ok_or("its numbers do not give a flange")?;
        let x = unit(u)?;
        let sketch = format!("{name}_sketch");
        self.out.steps.push(Step::Sketch(Sketch {
            name: sketch.clone(),
            plane: SketchPlane::Free,
            frame: Frame {
                origin: centre,
                x,
                y: normal,
                normal: cross(x, normal),
            },
            items,
            wires: Vec::new(),
            shown: Some(false),
        }));
        self.out.steps.push(Step::Revolve(Revolve {
            name: name.to_string(),
            sketch,
            profiles: vec![inside],
            operation: Operation::Join,
            axis: RevolveAxis::Free {
                origin: vec3(centre),
                direction: normal,
            },
            angle: None,
            direction: Direction::Positive,
        }));
        let mut b = Built::new(name, Kind::PulleyFlange);
        b.operation = Some(Operation::Join);
        self.built.push((number, b));
        Ok(())
    }

    fn mirror(
        &mut self,
        number: u32,
        features: &[u32],
        plane: u32,
        tail: &[u32],
        name: &str,
    ) -> R<()> {
        // the flag before the list of bodies: the image takes the place of the solid
        let replaces = tail
            .iter()
            .position(|&r| self.m.type_of(r) == Some(n::BODIES))
            .and_then(|k| tail[..k].get(1))
            .and_then(|&r| self.m.get_as(r, n::BOOLEAN))
            .is_some_and(|r| matches!(r.body, Body::Boolean { value: true }));
        let mut solids = None;
        if features.is_empty() {
            let mut whole = self.pattern_solids(tail)?;
            if replaces {
                whole.join = false;
            }
            solids = Some(whole);
        }
        let mut sources = Vec::new();
        for f in self.members(features) {
            match self.built(f).map(|b| b.name.clone()) {
                None => {
                    let other = self.name_of(f, "feature ");
                    let why = self.no_geometry(f);
                    self.out.losses.push(source_left_out(
                        name,
                        &other,
                        why.as_deref(),
                        "mirror-source",
                    ));
                }
                Some(source) => {
                    sources.push(source);
                    sources.extend(self.built(f).map(|b| b.more.clone()).unwrap_or_default());
                }
            }
        }
        if sources.is_empty() && solids.is_none() {
            return Err("none of the features it mirrors is carried over".into());
        }
        let Some(Body::Plane {
            origin,
            dir_u,
            dir_v,
        }) = self.m.get_as(plane, n::PLANE).map(|r| &r.body)
        else {
            return Err("its mirror plane could not be read".into());
        };
        let normal = unit(cross(*dir_u, *dir_v))?;
        let origin = mul(*origin, 10.0);
        let image: Copied =
            Box::new(move |p| sub(p, mul(normal, 2.0 * dot(sub(p, origin), normal))));
        self.sources_that_cut(features, &mut sources, name, &[image]);
        let mut named = None;
        if dot(origin, normal).abs() < 1e-9 {
            for (key, axis) in [
                ("XY", [0.0, 0.0, 1.0]),
                ("XZ", [0.0, 1.0, 0.0]),
                ("YZ", [1.0, 0.0, 0.0]),
            ] {
                if (dot(normal, axis).abs() - 1.0).abs() < 1e-9 {
                    named = Some(MirrorPlane::Origin(key));
                }
            }
        }
        let plane = named.unwrap_or(MirrorPlane::Free {
            origin: vec3(origin),
            normal: vec3(normal),
        });
        self.copies_join(&sources);
        self.copies_named(number, name, &sources);
        let mut built = Built::new(name, Kind::Mirror);
        let named = self.bodies_named(tail).unwrap_or_default();
        match solids {
            // the image in the place of each solid: a mirror of it under a name of its own,
            // then the solid taken out
            Some(whole) if replaces => {
                for (k, (body, node)) in whole.bodies.into_iter().zip(named).enumerate() {
                    let mirror = match k {
                        0 => name.to_string(),
                        _ => format!("{name}_{}", 2 * k + 1),
                    };
                    let remove = format!("{name}_{}", 2 * k + 2);
                    let mut image = format!("{body} (mirrored)");
                    while !self.body_names_used.insert(image.clone()) {
                        image.push_str(" (mirrored)");
                    }
                    self.out.bodies.entry(mirror.clone()).or_default().makes = Some(image.clone());
                    self.body_names.insert(node, image);
                    self.out.steps.push(Step::Mirror(Mirror {
                        name: mirror.clone(),
                        features: Vec::new(),
                        solids: Some(PatternSolids {
                            bodies: vec![body.clone()],
                            join: false,
                        }),
                        plane: plane.clone(),
                    }));
                    self.out.steps.push(Step::Remove(Remove {
                        name: remove.clone(),
                        bodies: vec![body],
                        split: mirror.clone(),
                    }));
                    if k > 0 {
                        built.more.push(mirror);
                    }
                    built.more.push(remove);
                }
            }
            _ => {
                if solids.as_ref().is_some_and(|s| s.join) {
                    self.worked_on.extend(named.iter().map(|&b| (b, number)));
                }
                self.out.steps.push(Step::Mirror(Mirror {
                    name: name.to_string(),
                    features: sources,
                    solids,
                    plane,
                }));
            }
        }
        self.built.push((number, built));
        // the body now reaches as far on the other side
        for corner in self.body_corners() {
            self.grow(sub(
                corner,
                mul(normal, 2.0 * dot(sub(corner, origin), normal)),
            ));
        }
        Ok(())
    }

    /// Where a hole drills: the normal of its plane, its centres (mm) and, when they are sketch
    /// points, the sketch's name and their ids. Converts that sketch if needed.
    #[allow(clippy::type_complexity)]
    fn hole_centres(
        &mut self,
        properties: &[u32],
    ) -> R<(
        V3,
        Vec<V3>,
        Option<(String, Vec<String>)>,
        Option<(usize, Vec<V2>)>,
    )> {
        let m = self.m;
        let at = |i: usize| properties.get(i).copied().unwrap_or(0);
        // the centres: sketch points, or the origin of the hole's own frame
        let Some(Body::Transform { matrix: t }) =
            self.prop(properties, 8, n::TRANSFORM).map(|r| &r.body)
        else {
            return Err("its placement could not be read".into());
        };
        let col = |j: usize| [t[0][j], t[1][j], t[2][j]];
        let mut normal = unit(col(2))?;
        let mut centres: Vec<V3> = vec![mul(col(3), 10.0)];
        let mut points = None;
        let mut flats = None;
        if at(7) != 0 {
            let Some(Body::HoleCentres { points: list }) =
                self.prop(properties, 7, n::HOLE_CENTRES).map(|r| &r.body)
            else {
                return Err("its centre points could not be read".into());
            };
            let mut sketch = 0;
            for &p in list {
                match m.get(p).map(|r| &r.body) {
                    Some(Body::Point { sketch: s, .. }) if sketch == 0 || sketch == *s => {
                        sketch = *s
                    }
                    _ => return Err("one of its centres is not a point of its sketch".into()),
                }
            }
            if list.is_empty() {
                return Err("it has no centre point".into());
            }
            let slot = self.need_sketch(sketch)?;
            let st = &self.sketches[slot];
            let frame = st.frame();
            normal = frame.normal;
            centres.clear();
            let mut ids = Vec::new();
            let mut seen = Vec::new();
            for &p in list {
                let (Some(id), Some(at)) = (st.ids.get(&p), self.point(p)) else {
                    return Err(format!(
                        "one of its centre points was not carried over with sketch {}",
                        st.name
                    ));
                };
                if !ids.contains(id) {
                    ids.push(id.clone());
                    centres.push(frame.world(at.x * 10.0, at.y * 10.0, 0.0));
                    seen.push(st.at(at.x, at.y));
                }
            }
            points = Some((st.name.clone(), ids));
            flats = Some((slot, seen));
        } else if let Some(Body::FoldLines { lines }) =
            self.prop(properties, 25, n::FOLD_LINES).map(|r| &r.body)
        {
            // points of the part, not of a flat sketch
            centres = lines
                .iter()
                .map(|&p| m.work_point(p).map(|p| mul(p, 10.0)))
                .collect::<Option<Vec<_>>>()
                .filter(|c| !c.is_empty())
                .ok_or("its centre points could not be read")?;
        } else if m.type_of(at(21)) != Some(n::HOLE_PLACEMENT) {
            return Err("it has neither centre points nor a placement".into());
        }
        Ok((normal, centres, points, flats))
    }

    /// What lies behind the plane of a hole at each of its `centres`, on the bodies the file
    /// had just before the hole feature `number` ([`crate::drill`]); `None` when that is not
    /// known: an earlier feature was lost (the body built here is not the file's) or the
    /// bodies before the hole cannot be read from the history kept with the stored solid.
    fn hole_starts(
        &self,
        number: u32,
        centres: &[V3],
        direction: V3,
        radius: f64,
    ) -> Option<Vec<Start>> {
        if self.unfaithful {
            return None;
        }
        let index = self.m.get(number).and_then(|r| r.index)?;
        let around = self.around_of(index);
        let around = around.as_ref().as_ref().ok()?;
        if !around.left_out.is_empty() || around.before.is_empty() {
            return None;
        }
        let bodies = Bodies::of(&around.before);
        Some(
            centres
                .iter()
                .map(|&c| bodies.start(c, direction, radius))
                .collect(),
        )
    }

    /// The flat face that the hole `number` ends at, named by the face item `item`, on the
    /// body the file had before it: a point of its plane (mm) and its normal. `None` when the
    /// face is not flat, not found there, or stands for faces in several planes. Docs:
    /// FORMAT.md "Hole" (extent 7) and "Faces that a feature refers to".
    fn hole_end_plane(&self, number: u32, item: u32) -> Option<(V3, V3)> {
        let ids = match self.m.get_as(item, n::FACE_ITEM).map(|r| &r.body) {
            Some(Body::FaceItem { ids }) => ids,
            _ => return None,
        };
        let around = self.around_of(self.m.get(number)?.index?);
        let around = around.as_ref().as_ref().ok()?;
        let mut plane: Option<(V3, V3)> = None;
        for solid in &around.before {
            for face in &solid.faces {
                if !face.matched.iter().any(|(id, _)| ids.contains(id)) {
                    continue;
                }
                let Some(Surface::Plane { origin, normal, .. }) = solid.surfaces.get(face.surface)
                else {
                    return None;
                };
                let normal = geom::unit(*normal)?;
                let (o, n) = *plane.get_or_insert((*origin, normal));
                if dot(n, normal).abs() < 1.0 - 1e-9 || dot(sub(*origin, o), n).abs() > 1e-5 {
                    return None;
                }
            }
        }
        plane
    }

    /// How far from its plane (mm) the hole `number` ends that goes up to a face which does
    /// not lie across it: the walls it left in its own step of the stored solid's history
    /// end on that face, and the hole ends a little behind the last of them, in the air
    /// before the body goes on. Docs: MAPPING.md "Hole".
    fn hole_past(&self, number: u32, centres: &[V3], direction: V3, radius: f64) -> R<f64> {
        let index = self
            .m
            .get(number)
            .and_then(|r| r.index)
            .ok_or("it could not be read")?;
        let around = self.around_of(index);
        let around = around
            .as_ref()
            .as_ref()
            .map_err(|why| format!("the body after it cannot be read from the file ({why})"))?;
        let after = Bodies::of(&around.after);
        let mut end = f64::NEG_INFINITY;
        let mut room = f64::INFINITY;
        for &centre in centres {
            let wall = drill::wall_end(&around.after, centre, direction, radius)
                .ok_or("its step in the file made no wall up to the face it ends at")?;
            let free = after
                .room(add(centre, mul(direction, wall)), direction, radius)
                .map_err(|why| format!("it ends at a face that does not lie across it, and {why}"))?;
            end = end.max(wall);
            room = room.min(wall + free / 2.0);
        }
        if room <= end {
            return Err("it ends at faces that do not lie across it, at different depths".into());
        }
        // the walls are asked at a few points of their edges: up to a tenth of the radius
        // short of where they end
        Ok((end + radius / 5.0).min(room))
    }

    /// For each of the `centres` whether the body has the drill point of the hole there before
    /// the hole is made ([`drill::drill_point`]); `false` where that is not told.
    fn drill_points(
        &self,
        number: u32,
        centres: &[V3],
        direction: V3,
        deep: f64,
        bore: f64,
        angle: f64,
    ) -> Vec<bool> {
        let told = || {
            let around = self.around_of(self.m.get(number)?.index?);
            let around = around.as_ref().as_ref().ok()?;
            let long = bore / (angle / 2.0).tan();
            Some(
                centres
                    .iter()
                    .map(|&c| {
                        let end = add(c, mul(direction, deep));
                        drill::drill_point(&around.before, end, direction, bore, long)
                    })
                    .collect(),
            )
        };
        told().unwrap_or_else(|| vec![false; centres.len()])
    }

    /// How far (mm) the hole `number`, whose start is extended, goes along `back` from its
    /// plane: to the first place where its circle meets no material, which its step in the
    /// file shows: past the wall it left there, or 0 where it left none and there is air.
    /// `None` when nothing of the body follows behind that place or it is not told: then
    /// through all is the same, or the best there is. Docs: FORMAT.md "Hole" (extended start).
    fn hole_back(&self, number: u32, centres: &[V3], back: V3, radius: f64) -> Option<f64> {
        let around = self.around_of(self.m.get(number)?.index?);
        let around = around.as_ref().as_ref().ok()?;
        if !around.left_out.is_empty() || around.after.is_empty() {
            return None;
        }
        let after = Bodies::of(&around.after);
        let (mut end, mut room) = (0.0f64, f64::INFINITY);
        for &centre in centres {
            let wall = drill::wall_end(&around.after, centre, back, radius).unwrap_or(0.0);
            let free = after
                .room(add(centre, mul(back, wall)), back, radius)
                .ok()?;
            end = end.max(wall);
            room = room.min(wall + free / 2.0);
        }
        if room.is_infinite() || room <= end {
            return None;
        }
        Some(if end > 0.0 {
            (end + radius / 5.0).min(room)
        } else {
            0.0
        })
    }

    /// The circles of a hole made as cuts, about its centres: drawn into its sketch when
    /// that holds no curve that bounds a region (a circle would divide the regions an
    /// earlier feature picked), otherwise into a sketch of the hole's own in the same
    /// plane, named `own`, the centres fixed there. Not when the new circles touch those of
    /// another centre or the circles of an earlier hole in the same sketch. `rings` are
    /// the diameter parameters with their radii (mm), each wider than the one before.
    /// Returns the name of the sketch that has the circles.
    fn hole_circles(
        &mut self,
        slot: usize,
        ids: &[String],
        flats: &[V2],
        rings: &[(&str, f64)],
        own: &str,
    ) -> Option<String> {
        let st = &self.sketches[slot];
        if rings.windows(2).any(|w| w[1].1 < w[0].1 + 1e-6) {
            return None;
        }
        let radius = rings.last()?.1;
        let shared = st.shapes.is_empty();
        let name = if shared {
            st.name.clone()
        } else {
            own.to_string()
        };
        let apart =
            |a: V2, ra: f64, b: V2, rb: f64| (a[0] - b[0]).hypot(a[1] - b[1]) > ra + rb + 1e-6;
        let earlier = self.hole_cuts.get(&name).cloned().unwrap_or_default();
        for (i, &c) in flats.iter().enumerate() {
            if earlier.iter().any(|&(o, r)| !apart(c, radius, o, r))
                || flats[..i].iter().any(|&o| !apart(c, radius, o, radius))
            {
                return None;
            }
        }
        if !shared {
            let frame = self.out.steps.iter().find_map(|s| match s {
                Step::Sketch(s) if s.name == st.name => Some(s.frame),
                _ => None,
            })?;
            self.out.steps.push(Step::Sketch(Sketch {
                name: name.clone(),
                plane: SketchPlane::Free,
                frame,
                items: Vec::new(),
                wires: Vec::new(),
                shown: Some(false),
            }));
        }
        let items = self.out.steps.iter_mut().find_map(|s| match s {
            Step::Sketch(s) if s.name == name => Some(&mut s.items),
            _ => None,
        })?;
        let mut count = items
            .iter()
            .filter(|i| matches!(i, Item::Circle { .. } | Item::ProjectedCircle { .. }))
            .count();
        for (ring, &(diameter, radius)) in rings.iter().enumerate() {
            for (k, (id, &at)) in ids.iter().zip(flats).enumerate() {
                count += 1;
                let circle = format!("c{count}");
                items.push(Item::Circle {
                    id: circle.clone(),
                    center: match (shared, ring) {
                        (true, _) => Place::Id(id.clone()),
                        (false, 0) => Place::At(at),
                        // about the centre of this centre's first circle
                        (false, _) => Place::Id(format!("c{}.center", k + 1)),
                    },
                    center_at: at,
                    radius: num(radius),
                    construction: false,
                });
                items.push(Item::Constraint(Constraint::Dimension {
                    entities: vec![circle],
                    measure: Some(Measure::Diameter),
                    parameter: diameter.to_string(),
                    value: radius * 2.0,
                }));
            }
        }
        self.hole_cuts
            .entry(name.clone())
            .or_default()
            .extend(flats.iter().map(|&c| (c, radius)));
        Some(name)
    }

    /// Names the thread of a tapped hole, which stays a plain bore.
    fn lose_thread(&mut self, number: u32, name: &str) {
        match self.threads.get(&number).cloned() {
            Some((thread, false)) => self.lose(
                "degraded",
                name,
                format!(
                    "the thread {thread} of {name} is not carried over; the hole keeps its \
                     drilled diameter"
                ),
                "hole-thread",
            ),
            Some((thread, true)) => self.lose(
                "degraded",
                name,
                format!(
                    "the tapered thread {thread} of {name} is not carried over: the hole keeps \
                     its drilled diameter, and the cone the file cuts for the thread stays in \
                     the body"
                ),
                "hole-taper",
            ),
            None => {}
        }
    }

    /// Docs: FORMAT.md "Hole", MAPPING.md "Hole".
    fn hole(&mut self, number: u32, properties: &[u32], name: &str) -> R<()> {
        let m = self.m;
        let placed = self.hole_centres(properties)?;
        let at = |i: usize| properties.get(i).copied().unwrap_or(0);
        let enum_value = |i: usize, t: &str| match self.prop(properties, i, t).map(|r| &r.body) {
            Some(Body::Enum { value }) => Some(*value),
            _ => None,
        };
        let flag = |i: usize| {
            matches!(
                self.prop(properties, i, n::BOOLEAN).map(|r| &r.body),
                Some(Body::Boolean { value: true })
            )
        };
        let parameter = |i: usize, what: &str| {
            self.parameter(at(i))
                .map(String::from)
                .ok_or_else(|| format!("its {what} has no parameter"))
        };
        let value = |i: usize| self.parameter_value(at(i)).unwrap_or(0.0);

        // drilled both ways from its plane
        let both = flag(26);
        let extended = flag(27) || both;
        let diameter = parameter(1, "diameter")?;
        if value(1) <= 0.0 {
            return Err("its diameter is not positive".into());
        }
        let kind = enum_value(0, n::HOLE_KIND);
        let form = match kind {
            Some(0) => HoleForm::Plain,
            Some(1) => HoleForm::Countersink {
                diameter: parameter(3, "countersink diameter")?,
                angle: parameter(5, "countersink angle")?,
            },
            Some(2 | 3) => HoleForm::Counterbore {
                diameter: parameter(3, "counterbore diameter")?,
                depth: parameter(4, "counterbore depth")?,
            },
            other => {
                return Err(format!(
                    "its kind ({}) is not understood",
                    other.map_or("unknown".to_string(), |v| v.to_string())
                ))
            }
        };

        let (normal, centres, points, flats) = placed;
        let along = flag(17);
        let mut direction = if along { normal } else { mul(normal, -1.0) };
        if both && (kind != Some(0) || enum_value(9, n::EXTENT) != Some(5)) {
            return Err(
                "it runs both ways from its plane, which is understood only for a plain hole \
                 through all"
                    .into(),
            );
        }
        let extends = if both {
            "runs both ways"
        } else {
            "extends its start back"
        };
        // the radius of the hole and of its counterbore, mm
        let (bore, wide) = (value(1) * 5.0, value(3) * 5.0);
        // a spotface is a counterbore whose hole is as deep as stated below its floor
        let spotface = kind == Some(3);
        // how deep a blind hole is, mm
        let deep = (value(2) + if spotface { value(4) } else { 0.0 }) * 10.0;
        let tip_value = value(6);
        let start = centres[0];

        let blind = |i: usize| {
            let tip = value(i);
            (tip > 1e-9 && tip < std::f64::consts::PI - 1e-9).then(|| parameter(i, "drill point"))
        };
        // it ends at a face that does not lie across it: behind that face, in the air
        let mut past = false;
        let (end, tip_angle) = match enum_value(9, n::EXTENT) {
            Some(5) => (HoleEnd::Through, None),
            Some(1) => {
                if value(2) <= 0.0 {
                    return Err("its depth is not positive".into());
                }
                let mut depth = parameter(2, "depth")?;
                if spotface {
                    depth = format!("{depth} + {}", parameter(4, "spotface depth")?);
                }
                (HoleEnd::Depth(depth), blind(6).transpose()?)
            }
            Some(7) => {
                let (point, across) = match self.prop(properties, 13, n::PLANE).map(|r| &r.body) {
                    Some(Body::Plane {
                        origin,
                        dir_u,
                        dir_v,
                    }) => (mul(*origin, 10.0), Some(unit(cross(*dir_u, *dir_v))?)),
                    _ if m.type_of(at(14)) == Some(n::FACE_ITEM) => {
                        match self.hole_end_plane(number, at(14)) {
                            Some((point, normal)) => (point, Some(normal)),
                            None => (start, None),
                        }
                    }
                    _ => return Err("the plane it ends at could not be read".into()),
                };
                let depth = dot(sub(point, start), direction);
                let to = if across.is_some_and(|n| dot(n, direction).abs() > 1.0 - 1e-9)
                    && depth.abs() > 1e-6
                {
                    // the hole runs to where it ends, whatever its flag says
                    direction = mul(direction, depth.signum());
                    add(start, mul(direction, depth.abs()))
                } else {
                    past = true;
                    let deep = match self.hole_past(number, &centres, direction, bore) {
                        Ok(deep) => deep,
                        Err(why) => {
                            let back = mul(direction, -1.0);
                            let deep = self.hole_past(number, &centres, back, bore).map_err(|_| why)?;
                            direction = back;
                            deep
                        }
                    };
                    add(start, mul(direction, deep))
                };
                let tip = if past { None } else { blind(6).transpose()? };
                (HoleEnd::To(vec3(to)), tip)
            }
            other => {
                return Err(format!(
                    "its extent (kind {}) is not supported",
                    other.map_or("unknown".to_string(), |v| v.to_string())
                ))
            }
        };

        // where the body lies along the hole, from the plane it starts in
        let reach: Vec<f64> = self
            .body_corners()
            .into_iter()
            .map(|c| dot(sub(c, start), direction))
            .collect();
        if reach.is_empty() {
            return Err("there is no body to drill".into());
        }
        let near_end = reach.iter().copied().fold(f64::INFINITY, f64::min);
        let far_end = reach.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // all of the body lies before the plane: only what an extended start takes is cut
        let behind = far_end < 1e-6;
        if behind && !extended {
            return Err("it runs away from the body".into());
        }
        // Inventor drills from the plane of the centres, SolidCraft from where the axis
        // enters the body: another hole when a centre is in the air (MAPPING.md "Hole")
        let plain = form == HoleForm::Plain && tip_angle.is_none();
        let widest = if form == HoleForm::Plain { bore } else { bore.max(wide) };
        // what lies before the plane and goes with the hole when its start is extended
        let back = extended
            && near_end < -1e-6
            && self
                .hole_starts(number, &centres, mul(direction, -1.0), widest)
                .is_none_or(|starts| {
                    starts.iter().any(|s| {
                        !matches!(
                            s,
                            Start::Air {
                                enters: None,
                                beside: false
                            }
                        )
                    })
                });
        // an extended start stops at the first free place; both ways goes through all
        let stop = if back && !both {
            self.hole_back(number, &centres, mul(direction, -1.0), widest)
        } else {
            None
        };
        let back = back && stop != Some(0.0);
        let mut starts = match &points {
            // within its widest cylinder: what stands beside a counterbore counts too
            Some(_) if form != HoleForm::Plain => {
                self.hole_starts(number, &centres, direction, bore.max(wide))
            }
            Some(_) => self.hole_starts(number, &centres, direction, bore),
            None => None,
        };
        if back {
            // the material before the plane is gone when the hole is drilled
            for s in starts.iter_mut().flatten() {
                if *s == Start::Inside {
                    *s = Start::Face;
                }
            }
        }
        let off = near_end > 1e-6 && end != HoleEnd::Through;
        // a centre in the material: SolidCraft's hole drills what lies behind the plane too
        let inside = starts
            .as_ref()
            .is_some_and(|starts| starts.iter().any(|s| matches!(s, Start::Inside)));
        // how far above the body the first centre that is drilled otherwise lies
        let other = starts.as_ref().and_then(|starts| {
            starts.iter().find_map(|s| match *s {
                Start::Air {
                    enters: Some(gap),
                    beside,
                } if !plain || beside || matches!(end, HoleEnd::Depth(_)) => Some(gap),
                Start::Hidden(gap) => Some(gap),
                _ => None,
            })
        });
        // only what hides the material says so: SolidCraft's hole may be the same one
        let untold = other.is_some()
            && !starts.as_ref().is_some_and(|starts| {
                starts.iter().any(|s| match *s {
                    Start::Air {
                        enters: Some(_),
                        beside,
                    } => !plain || beside || matches!(end, HoleEnd::Depth(_)),
                    _ => false,
                })
            });
        // the cut that takes out what lies before the plane: the widest circle of the hole,
        // the other way, through all
        let backwards = |name: String, sketch: &str, at: &[V2], flip: bool, ring: bool| {
            Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name,
                sketch: sketch.to_string(),
                profiles: at
                    .iter()
                    .flat_map(|&c| {
                        std::iter::once(c).chain(ring.then(|| [c[0] + (bore + wide) / 2.0, c[1]]))
                    })
                    .collect(),
                operation: Operation::Cut,
                direction: if along != flip {
                    Direction::Negative
                } else {
                    Direction::Positive
                },
                distance: stop.map(text),
                distance2: None,
                to: None,
                from: None,
                taper: None,
            })
        };
        let mut from_plane = false;
        if off || inside || other.is_some() {
            let above = match other {
                _ if inside => "inside the material".to_string(),
                Some(gap) if gap > 1e-6 => format!("{} mm above the body", text(gap)),
                Some(_) => "beside the body".to_string(),
                None => "off the body".to_string(),
            };
            // a hole that counts its depths from the plane is the file's when every axis
            // enters the body by a face with nothing beside it above; a countersink is
            // made at that face all the same (WORKING-NOTES.md "Where `solid.hole` starts")
            let as_hole = !matches!(form, HoleForm::Countersink { .. })
                && starts.as_ref().is_some_and(|starts| {
                    starts.iter().all(|s| {
                        matches!(
                            s,
                            Start::Face
                                | Start::Air {
                                    enters: Some(_),
                                    beside: false
                                }
                        )
                    })
                });
            let mut rings = vec![(diameter.as_str(), bore)];
            if let HoleForm::Counterbore { diameter, .. } = &form {
                rings.push((diameter.as_str(), wide));
            }
            let cut = match (&points, &flats, &end) {
                _ if as_hole && !plain => None,
                _ if matches!(form, HoleForm::Countersink { .. }) => None,
                (Some((sketch, ids)), Some((slot, at)), HoleEnd::Through | HoleEnd::Depth(_)) => {
                    self.hole_circles(*slot, ids, at, &rings, &format!("{name}_sketch"))
                        .map(|drawn| {
                            (drawn != *sketch, drawn, at.clone(), self.sketches[*slot].flip)
                        })
                }
                _ => None,
            };
            if let Some((own, sketch, at, flip)) = cut {
                let step = |name: String, profiles: Vec<V2>, distance, from, taper| {
                    Step::Extrude(Extrude {
                        extend: false,
                        tilted: Default::default(),
                        name,
                        sketch: sketch.clone(),
                        profiles,
                        operation: Operation::Cut,
                        direction: if along != flip {
                            Direction::Positive
                        } else {
                            Direction::Negative
                        },
                        distance,
                        distance2: None,
                        to: None,
                        from,
                        taper,
                    })
                };
                let depth = match &end {
                    HoleEnd::Depth(depth) => Some(depth.clone()),
                    _ => None,
                };
                let mut b = Built::new(name, Kind::Hole);
                let mut steps = vec![step(name.to_string(), at.clone(), depth, None, None)];
                if let HoleForm::Counterbore { depth, .. } = &form {
                    // the disc of the bore and the ring about it
                    let profiles = at
                        .iter()
                        .flat_map(|&c| [c, [c[0] + (bore + wide) / 2.0, c[1]]])
                        .collect();
                    b.more.push(format!("{name}_{}", steps.len() + 1));
                    steps.push(step(
                        b.more[b.more.len() - 1].clone(),
                        profiles,
                        Some(depth.clone()),
                        None,
                        None,
                    ));
                }
                let mut tips = at.clone();
                if tip_angle.is_some() {
                    // a drill point the body has already is not cut: SolidCraft would take
                    // its volume away a second time
                    let there = self.drill_points(number, &centres, direction, deep, bore, tip_value);
                    let mut there = there.iter();
                    tips.retain(|_| !there.next().is_some_and(|t| *t));
                }
                let there = at.len() - tips.len();
                if let (Some(tip), false) = (&tip_angle, tips.is_empty()) {
                    // the drill point: a cut that narrows to nothing from where the bore ends
                    b.more.push(format!("{name}_{}", steps.len() + 1));
                    steps.push(step(
                        b.more[b.more.len() - 1].clone(),
                        tips.clone(),
                        Some(format!("{diameter} / 2 / tan({tip} / 2)")),
                        Some(vec3(add(start, mul(direction, deep)))),
                        Some(format!("-{tip} / 2")),
                    ));
                }
                if back {
                    b.more.push(format!("{name}_{}", steps.len() + 1));
                    steps.push(backwards(
                        b.more[b.more.len() - 1].clone(),
                        &sketch,
                        &at,
                        flip,
                        rings.len() > 1,
                    ));
                }
                self.out.steps.extend(steps);
                let what = match (b.more.len(), tip_angle.as_ref().filter(|_| !tips.is_empty())) {
                    (0, _) => "a cut of circles of its diameter".to_string(),
                    (n, None) => format!("{} cuts of circles of its diameters", n + 1),
                    (n, Some(_)) => format!(
                        "{} cuts of circles of its diameters, the one of its drill point \
                         from a fixed place",
                        n + 1
                    ),
                };
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} is drilled from the plane of its sketch, which lies {above} at \
                         a centre; SolidCraft's hole starts where it enters the body, so \
                         {name} is {what} {}: the same body, not a hole feature",
                        if own {
                            "in a sketch of its own in that plane, its centres fixed there"
                        } else {
                            "in that sketch"
                        }
                    ),
                    "hole-as-cut",
                );
                if there > 0 {
                    self.lose(
                        "degraded",
                        name,
                        format!(
                            "the drill point of {name} is not cut at {there} of its {} centres: \
                             the body has it there already, from an earlier feature",
                            at.len()
                        ),
                        "hole-as-cut",
                    );
                }
                self.lose_thread(number, name);
                self.built.push((number, b));
                return Ok(());
            }
            if as_hole {
                from_plane = true;
            } else if off {
                return Err(
                    "it starts off the body: SolidCraft measures a hole's depth from the \
                     body's surface, Inventor from the plane of the hole"
                        .into(),
                );
            } else if inside {
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} is drilled one way from the plane of its sketch, which lies \
                         inside the material at a centre; SolidCraft's hole starts where it \
                         enters the body, so it drills what lies behind that plane too and \
                         the body is not the file's"
                    ),
                    "hole-start",
                );
            } else if !untold {
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} is drilled from the plane of its sketch, which lies {above} at a \
                         centre; SolidCraft's hole starts where it enters the body: its depths \
                         count from there and what stands beside it above that face stays, so the \
                         body is not the file's"
                    ),
                    "hole-start",
                );
            }
        }

        // the cylinders SolidCraft will make, for a chamfer on their rims; not those of a
        // countersunk hole or one with a drill point, which SolidCraft builds another way
        let radii = match form {
            HoleForm::Plain if tip_angle.is_none() => vec![bore],
            HoleForm::Counterbore { .. } if tip_angle.is_none() => vec![bore, wide],
            _ => Vec::new(),
        };
        for &centre in &centres {
            for &radius in &radii {
                self.hole_walls.push((centre, direction, radius));
            }
        }
        let make = |name: String, points: Option<(String, Vec<String>)>, single: bool, at: V3| {
            Step::Hole(Hole {
                name,
                points,
                single,
                position: vec3(at),
                direction: vec3(direction),
                diameter: diameter.clone(),
                end: end.clone(),
                tip_angle: tip_angle.clone(),
                form: form.clone(),
                from_plane,
            })
        };
        // an axis that never enters material: SolidCraft drills a hole of several points
        // against the sketch's normal there, whatever lies that way
        let hollow = starts.as_ref().is_some_and(|starts| {
            starts
                .iter()
                .any(|s| matches!(s, Start::Air { enters: None, .. }))
        });
        let mut b = Built::new(name, Kind::Hole);
        if behind && !back {
            return Err("it runs away from the body".into());
        }
        // a hole placed by other geometry has no sketch to cut from, and SolidCraft wants its
        // position on a face: a plain one through all starts where its axis enters the body
        let mut outside = start;
        if back
            && points.is_none()
            && centres.len() == 1
            && plain
            && end == HoleEnd::Through
            && !behind
        {
            let far = add(start, mul(direction, near_end - 10.0));
            match self.hole_starts(number, &[far], direction, bore).as_deref() {
                Some(
                    [Start::Air {
                        enters: Some(gap),
                        beside: false,
                    }],
                ) => outside = add(far, mul(direction, *gap)),
                _ => {
                    return Err(format!(
                        "it {extends} through the material in front of its plane, it was placed \
                         by other geometry of the part, and where its axis enters the body is \
                         not told"
                    ))
                }
            }
        } else if back {
            let (Some((_, ids)), Some((slot, at))) = (&points, &flats) else {
                return Err(format!(
                    "it {extends} through the material in front of its plane, and it was placed \
                     by other geometry of the part"
                ));
            };
            let ring = match &form {
                HoleForm::Plain => (diameter.as_str(), bore),
                HoleForm::Countersink { diameter, .. }
                | HoleForm::Counterbore { diameter, .. } => (diameter.as_str(), widest),
            };
            let flip = self.sketches[*slot].flip;
            let Some(sketch) =
                self.hole_circles(*slot, ids, at, &[ring], &format!("{name}_sketch"))
            else {
                return Err(format!(
                    "it {extends} through the material in front of its plane, and the circles \
                     about its centres touch"
                ));
            };
            if behind {
                self.out
                    .steps
                    .push(backwards(name.to_string(), &sketch, at, flip, false));
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "all of the body lies before the plane of {name}, which {extends}: \
                         {name} is a cut of circles of its widest diameter from that plane, the \
                         same body, not a hole feature"
                    ),
                    "hole-as-cut",
                );
                self.built.push((number, b));
                return Ok(());
            }
            let own = format!("{name}_start");
            self.out
                .steps
                .push(backwards(own.clone(), &sketch, at, flip, false));
            b.more.push(own);
        }
        match points {
            None => {
                self.lose(
                    "degraded",
                    name,
                    format!(
                        "{name} was placed by other geometry of the part (distances from edges, \
                         a round edge or a point); it is now fixed where it was"
                    ),
                    "hole-placement",
                );
                self.out
                    .steps
                    .push(make(name.to_string(), None, false, outside));
                for (i, &at) in centres.iter().enumerate().skip(1) {
                    let part = format!("{name}_{}", i + 1);
                    b.more.push(part.clone());
                    self.out.steps.push(make(part, None, false, at));
                }
            }
            Some((sketch, ids)) if ids.len() == 1 => {
                self.out
                    .steps
                    .push(make(name.to_string(), Some((sketch, ids)), true, start));
            }
            // all of the body lies in front of the plane: SolidCraft drills every point into it
            Some(points) if near_end > -1e-6 && !hollow => {
                self.out
                    .steps
                    .push(make(name.to_string(), Some(points), false, start));
            }
            // material on both sides: one hole for each point, each with its direction
            Some((sketch, ids)) => {
                for (i, (id, at)) in ids.into_iter().zip(centres).enumerate() {
                    let part = if i == 0 {
                        name.to_string()
                    } else {
                        format!("{name}_{}", i + 1)
                    };
                    if i > 0 {
                        b.more.push(part.clone());
                    }
                    self.out
                        .steps
                        .push(make(part, Some((sketch.clone(), vec![id])), true, at));
                }
            }
        }
        if matches!(end, HoleEnd::To(_)) {
            self.lose(
                "degraded",
                name,
                if past {
                    format!(
                        "{name} ends at a face of the part that does not lie across it; it now \
                         ends flat at a fixed place just behind that face, the same body"
                    )
                } else {
                    format!(
                        "{name} ends at a plane of the part; it now ends at a fixed point of \
                         that plane"
                    )
                },
                "hole-extent",
            );
        }
        self.lose_thread(number, name);
        self.built.push((number, b));
        Ok(())
    }

    // driver ------------------------------------------------------------------------------------
    pub(crate) fn run(mut self) -> Output {
        self.parameters();
        self.features();
        let sketches: Vec<u32> = self.m.of_type(&[n::SKETCH]).map(|r| r.number).collect();
        for number in sketches {
            let _ = self.need_sketch(number);
        }
        let late = std::mem::take(&mut self.sketches_3d);
        self.out.steps.extend(late.into_iter().map(Step::Sketch));
        self.out
    }
}

/// How many steps from the original the copy `i` of a pattern stands (0 the original): one
/// after the other, or by turns on both sides of it, the first on the side of the direction.
fn place(i: u32, centred: bool) -> f64 {
    match (centred, i % 2) {
        (false, _) => f64::from(i),
        (true, 1) => f64::from(i.div_ceil(2)),
        _ => -f64::from(i / 2),
    }
}

/// Whether a parameter's value is the count tied to it: Inventor rounds, a parameter of 7.9
/// makes 8 copies, and SolidCraft takes a whole number only.
fn is_the_count(parameter: Option<f64>, count: u32) -> bool {
    parameter.is_some_and(|v| (v - f64::from(count)).abs() <= 1e-9)
}

/// The radius of a round cylinder's face, below 0 when the face looks at the axis (a bore).
fn outward_radius(solid: &Solid, face: &Face) -> Option<f64> {
    match solid.surfaces[face.surface] {
        crate::brep::Surface::Cone {
            radius,
            ratio,
            sine,
            cosine,
            ..
        } if sine == 0.0 && ratio == 1.0 => {
            let outward = face.forward == (cosine > 0.0);
            Some(if outward { radius } else { -radius })
        }
        _ => None,
    }
}

/// How far outward a cylinder's face of that `outward_radius` goes to have this diameter.
fn to_diameter(radius: f64, diameter: &str) -> String {
    // a bore's face looks at its axis: outward is the smaller radius
    if radius < 0.0 {
        format!("{} mm - {diameter} / 2", text(-radius))
    } else {
        format!("{diameter} / 2 - {} mm", text(radius))
    }
}

/// Whether a face of the stored solid has the name an entry of the name table gives.
fn same_name(name: &FaceName, makers: &[(u32, u32)], entity: u32, kind: u32) -> bool {
    name.entity == entity
        && name.kind == kind
        && name.makers.len() == makers.len()
        && name
            .makers
            .iter()
            .zip(makers)
            .all(|(x, y)| x.0 == y.0 && x.1 == y.1 as i32)
}

/// The faces with these ids on `bodies`, those the file had just before the feature that
/// `does` something to them, each once and with a point that picks it.
fn named_faces<'b>(
    ids: &[u32],
    bodies: &'b [Solid],
    does: &str,
) -> R<Vec<(&'b Solid, &'b Face, V3)>> {
    let mut faces: Vec<(&Solid, &Face, V3)> = Vec::new();
    for &id in ids {
        let found: Vec<(&Solid, &Face)> = bodies
            .iter()
            .flat_map(|solid| {
                solid
                    .faces
                    .iter()
                    .filter(|f| f.matched.iter().any(|&(face_id, _)| face_id == id))
                    .map(move |f| (solid, f))
            })
            .collect();
        let (solid, face) = match found[..] {
            [one] => one,
            [] => {
                return Err(format!(
                    "a face it {does} is not on the bodies the file had before it"
                ))
            }
            _ => {
                return Err(format!(
                    "a face it {does} stands for {} faces of the body the file had before it",
                    found.len()
                ))
            }
        };
        let p = crate::pick::face_point(solid, face).ok_or_else(|| {
            format!("no point is worked out that picks one of the faces it {does}")
        })?;
        if !faces.iter().any(|f| f.2 == vec3(p)) {
            faces.push((solid, face, vec3(p)));
        }
    }
    Ok(faces)
}

/// How many pieces the faces of a body make that share no edge.
fn pieces(body: &Solid) -> usize {
    let mut of: Vec<usize> = (0..body.faces.len()).collect();
    fn root(of: &[usize], mut i: usize) -> usize {
        while of[i] != i {
            i = of[i];
        }
        i
    }
    let mut first: HashMap<usize, usize> = HashMap::new();
    for (i, face) in body.faces.iter().enumerate() {
        for l in &face.loops {
            if let brep::Loop::Edges(uses) = l {
                for &(edge, _) in uses {
                    let j = *first.entry(edge).or_insert(i);
                    let (a, b) = (root(&of, i), root(&of, j));
                    of[a] = b;
                }
            }
        }
    }
    (0..of.len()).filter(|&i| of[i] == i).count()
}

/// How far `p` lies from the chain of points `drawn` and from the lines its two ends go on along.
fn split_distance(drawn: &[V2], p: V2) -> f64 {
    let to = |a: V2, b: V2, on: bool| {
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let long = d[0] * d[0] + d[1] * d[1];
        if long < 1e-18 {
            return f64::INFINITY;
        }
        let t = ((q[0] * d[0] + q[1] * d[1]) / long).max(0.0);
        let t = if on { t } else { t.min(1.0) };
        hypot(q[0] - t * d[0], q[1] - t * d[1])
    };
    let mut off = f64::INFINITY;
    for w in drawn.windows(2) {
        off = off.min(to(w[0], w[1], false));
    }
    if let [first, second, ..] = drawn {
        off = off.min(to(*second, *first, true));
    }
    if let [.., before, last] = drawn {
        off = off.min(to(*before, *last, true));
    }
    off
}

/// Whether SolidCraft opens a design that holds a stitched solid of `bytes` of STEP text: one
/// it does not open cannot be compared with the stored solid.
fn stitch_can_be_checked(bytes: usize) -> R<()> {
    use autodesk_core::design::OPEN_LIMIT_BYTES as LIMIT;
    if bytes <= LIMIT {
        return Ok(());
    }
    Err(format!(
        "the solid it makes is {} MB of STEP text; SolidCraft opens designs up to {} MB, so its history could not be checked",
        bytes >> 20,
        LIMIT >> 20
    ))
}

/// The radius of the round a step left: of the faces whose surface no face had `before` it
/// (they carry no name of a kind that is read), one for all its cylinders and tori.
fn round_of(before: &[Solid], after: &[Solid]) -> R<f64> {
    let mut size: Option<f64> = None;
    for solid in after {
        for face in &solid.faces {
            let surface = &solid.surfaces[face.surface];
            if before.iter().any(|s| s.surfaces.contains(surface)) {
                continue;
            }
            let radius = match surface {
                brep::Surface::Cone {
                    radius,
                    ratio,
                    sine,
                    ..
                } if *sine == 0.0 && (*ratio - 1.0).abs() < 1e-9 => *radius,
                brep::Surface::Torus { minor, .. } => *minor,
                _ => return Err("the round the file has is not of one radius".into()),
            };
            match size {
                Some(r) if (r - radius).abs() > 1e-6 => {
                    return Err("the round the file has is not of one radius".into())
                }
                _ => size = Some(radius),
            }
        }
    }
    size.ok_or_else(|| "the round the file has could not be found".into())
}

#[cfg(test)]
mod tests {
    /// A sketch off the wall goes onto it on its own side; one that touches it stays; one
    /// inside the cylinder names no side.
    #[test]
    fn a_wrapped_sketch_goes_onto_its_wall() {
        let frame = |x: f64| Frame {
            origin: [x, 4.0, 5.0],
            x: [0.0, 0.0, -1.0],
            y: [0.0, 1.0, 0.0],
            normal: [1.0, 0.0, 0.0],
        };
        let of = |x: f64| Wrap::of([0.0; 3], [0.0, 0.0, 1.0], 3.0, &frame(x));
        let off = of(10.0).ok().unwrap();
        assert_eq!(off.onto.unwrap().origin, [3.0, 4.0, 5.0]);
        assert_eq!(off.side, [1.0, 0.0, 0.0]);
        assert_eq!(of(-10.0).ok().unwrap().onto.unwrap().origin, [-3.0, 4.0, 5.0]);
        assert!(of(3.0).ok().unwrap().onto.is_none());
        assert!(of(2.0).is_err());
    }

    /// The sketch of the circle that makes the wall is turned only when its x points to the
    /// side of the profile, and only for that wall.
    #[test]
    fn the_seam_of_a_wall_goes_to_the_other_side() {
        let wrap = Wrap {
            centre: [0.0; 3],
            axis: [0.0, 0.0, 1.0],
            radius: 3.0,
            side: [1.0, 0.0, 0.0],
            onto: None,
        };
        let base = Frame {
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        };
        let out = wrap.turned(&base, [0.0, 0.0, 7.0], 3.0).unwrap();
        assert_eq!((out.x, out.y, out.normal), ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], base.normal));
        assert!(wrap.turned(&out, [0.0; 3], 3.0).is_none());
        assert!(wrap.turned(&base, [0.0; 3], 2.0).is_none());
        assert!(wrap.turned(&base, [1.0, 0.0, 0.0], 3.0).is_none());
    }

    #[test]
    fn a_stitched_solid_too_large_to_open_is_lost() {
        assert!(super::stitch_can_be_checked(256 << 20).is_ok());
        let e = super::stitch_can_be_checked(273 << 20).unwrap_err();
        assert!(e.starts_with("the solid it makes is 273 MB") && e.contains("up to 256 MB"), "{e}");
    }

    #[test]
    fn a_split_goes_on_along_its_end_tangents() {
        let off = |p| super::split_distance(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], p);
        // beside a piece, behind the start, past the end, and on the inner side of the corner
        assert_eq!(off([0.5, 0.25]), 0.25);
        assert_eq!(off([-9.0, 0.5]), 0.5);
        assert_eq!(off([1.5, 40.0]), 0.5);
        assert_eq!(off([3.0, 0.0]), 2.0);
    }

    use super::*;

    /// A belt round two wheels of radius 1 cm, 4 cm apart, that starts in the middle of a line.
    #[test]
    fn a_pattern_follows_its_path_from_its_start_point() {
        let arc = |x: f64, from: f64| n::PathCurve::Arc {
            centre: [x, 0.0, 0.0],
            axis: [0.0, 0.0, 1.0],
            x: [1.0, 0.0, 0.0],
            radius: 1.0,
            range: (from, from + PI),
        };
        let line = |x: f64, y: f64, v: f64| n::PathCurve::Line {
            start: [x, y, 0.0],
            vector: [v, 0.0, 0.0],
        };
        let path = n::PatternPath {
            reversed: 0,
            curves: vec![
                arc(4.0, -PI / 2.0),
                line(4.0, 1.0, -4.0),
                arc(0.0, PI / 2.0),
                line(0.0, -1.0, 4.0),
            ],
            start: [2.0, -1.0, 0.0],
        };
        let belt = PatternWay::new(&path, false).unwrap();
        assert!(belt.closed && !belt.bends_before(20.0) && belt.bends_before(20.1));
        assert!((belt.length - (80.0 + TAU * 10.0)).abs() < 1e-9);
        let half = belt.carried(belt.length / 2.0, true);
        assert!(near(half([20.0, -13.0, 5.0]), [20.0, 13.0, 5.0], 1e-9));
        let quarter = belt.carried(20.0 + 5.0 * PI, true);
        assert!(near(quarter([20.0, -13.0, 0.0]), [53.0, 0.0, 0.0], 1e-9));
        let moved = belt.carried(belt.length / 2.0, false);
        assert!(near(moved([20.0, -13.0, 5.0]), [20.0, 7.0, 5.0], 1e-9));
        assert_eq!(belt.sketch("path").unwrap().1, ["l1", "a1", "l2", "a2", "l3"]);

        let back = PatternWay::new(&path, true).unwrap();
        assert!(near(back.tangent, [-1.0, 0.0, 0.0], 1e-12));
        let quarter = back.carried(20.0 + 5.0 * PI, true);
        assert!(near(quarter([20.0, -13.0, 0.0]), [-13.0, 0.0, 0.0], 1e-9));
    }

    /// A closed path may start in the middle of an arc, whichever way it runs.
    #[test]
    fn an_arc_is_cut_where_its_path_starts() {
        let arc = |from: f64, to: f64| {
            let at = |t: f64| [3.0 * t.cos(), 3.0 * t.sin(), 0.0];
            LoneEdge {
                curve: Curve::Ellipse {
                    centre: [0.0; 3],
                    normal: [0.0, 0.0, 1.0],
                    major: [1.0, 0.0, 0.0],
                    radius: 3.0,
                    ratio: 1.0,
                },
                range: Some((from, to)),
                ends: (at(from), at(to)),
            }
        };
        let p = [0.0, -3.0, 0.0];
        // it runs over the angle where a turn begins again
        for (from, to, middle) in [(PI, 1.9 * PI, 1.5 * PI), (-0.1 * PI, -PI, -0.5 * PI)] {
            let (before, after) = cut_at(&arc(from, to), p).unwrap();
            let ((a, b), (c, d)) = (before.range.unwrap(), after.range.unwrap());
            assert_eq!((a, d), (from, to));
            assert!((b - middle).abs() < 1e-12 && (c - middle).abs() < 1e-12);
            assert!(near(before.ends.1, p, 1e-12) && near(after.ends.0, p, 1e-12));
        }
        assert!(cut_at(&arc(0.0, PI), p).is_none());
        assert!(cut_at(&arc(PI, 2.0 * PI), [0.0, -3.1, 0.0]).is_none());
    }

    #[test]
    fn a_region_beside_the_body_cuts_air() {
        // a block 20 x 20 x 7, from x = 10 on only 3 high
        let bodies = Bodies::of(&[crate::drill::tests::stepped()]);
        let mut b = Built::new("Cut", Kind::Extrude);
        b.frame = Some(Frame {
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        });
        let square = |x: f64, y: f64| {
            vec![[x, y], [x + 4.0, y], [x + 4.0, y + 4.0], [x, y + 4.0]]
        };
        b.outer = vec![square(20.0, 5.0), square(14.0, 5.0), square(18.0, 12.0)];
        let air = |b: &Built, pick| cuts_air(&bodies, b, &points_of_region(b, pick));
        (b.low, b.high) = (-1.0, 9.0);
        assert!(air(&b, [22.0, 7.0]), "against the side face");
        assert!(!air(&b, [16.0, 7.0]), "through the block");
        assert!(!air(&b, [21.0, 14.0]), "half over the side");
        // over the low half of the block it cuts nothing until it reaches 3
        (b.low, b.high) = (3.5, 9.0);
        assert!(air(&b, [16.0, 7.0]));
    }

    #[test]
    fn a_loop_is_the_same_whichever_way_round_it_runs() {
        // a circle by itself: as a hole against its direction, as an outline along it
        assert_eq!(loop_key([(5, 0, 0, false)].into_iter()), loop_key([(5, 0, 0, true)].into_iter()));
        // three lines, and the same three the other way round
        let one = [(1, 10, 11, true), (2, 11, 12, true), (3, 12, 10, false)];
        let other = [(3, 10, 12, true), (2, 12, 11, false), (1, 11, 10, false)];
        assert_eq!(loop_key(one.into_iter()), loop_key(other.into_iter()));
        // the two ways along an arc between the same points are two loops
        assert_ne!(loop_key([(7, 1, 2, true)].into_iter()), loop_key([(7, 1, 2, false)].into_iter()));
        assert_ne!(loop_key([(5, 0, 0, true)].into_iter()), loop_key([(6, 0, 0, true)].into_iter()));
    }

    #[test]
    fn the_words_of_a_text_lose_only_the_marks_of_their_font() {
        for (words, plain) in [
            ("\\F1;472-7111", "472-7111"),
            ("\\F29;JOB# \\F1;F-6802", "JOB# F-6802"),
            ("C:\\Files \\F", "C:\\Files \\F"),
            ("", ""),
        ] {
            assert_eq!(plain_words(words), plain);
        }
    }

    #[test]
    fn a_loop_whose_pieces_do_not_join_is_no_polygon() {
        let corners = [[0.0, 0.0], [4.0, 0.0], [0.0, 3.0]];
        let mut pieces: Vec<Piece> =
            (0..3).map(|i| Piece::Line(corners[i], corners[(i + 1) % 3])).collect();
        assert_eq!(polygon(&pieces), Ok(corners.to_vec()));
        pieces.pop();
        assert_eq!(polygon(&pieces), Err("a loop of its profile is not closed".into()));
    }

    #[test]
    fn names_solidcraft_keeps_for_itself_are_not_parameter_names() {
        for name in ["pi", "PI", "sin", "mm", "in", "log10", "le", "g"] {
            assert!(!valid_name(name), "{name}");
        }
        for name in ["Pi", "e", "Width", "d0", "MM", "p_pi"] {
            assert!(valid_name(name), "{name}");
        }
    }

    /// What is lost of a part whose history is one entry of a type that holds a feature.
    fn lost_of_a_holder(kind: &str) -> Vec<(&'static str, String, String)> {
        use crate::formula::tests::{nodes, B};
        let l = crate::layouts::Layout::for_year(2016);
        let label = |owner: u32, name: &str, children: &[u32]| {
            let b = B::default().zeros(14 + l.content_pad).r(owner).zeros(12);
            b.list(2, children).text(name).zeros(4)
        };
        let raw = nodes(vec![
            (n::ROOT, B::head(&l)),
            (n::LABEL, label(1, "", &[3])),
            (kind, B::head(&l).zeros(20)),
            (n::LABEL, label(3, "Holder1", &[5])),
            (n::FEATURE, B::head(&l).u32(0).list(2, &[])),
            (n::LABEL, label(5, "Inner1", &[])),
        ]);
        let m = Model::new(&raw, &l);
        let none = || Err(String::new());
        let out = Converter::new(
            &m,
            None,
            &|_, _| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &[],
            &[],
            &Default::default(),
        )
        .run();
        let lost = out.losses.into_iter();
        lost.map(|l| (l.code, l.subject, l.message)).collect()
    }

    /// A mirror proven to leave the solids as they were is taken back after it named its image:
    /// the features after it work on the solid that is there.
    #[test]
    fn a_feature_taken_back_leaves_the_bodies_their_names() {
        use crate::formula::tests::{nodes, B};
        let l = crate::layouts::Layout::for_year(2016);
        let raw = nodes(vec![(n::ROOT, B::head(&l))]);
        let m = Model::new(&raw, &l);
        let none = || Err(String::new());
        let check = |mut c: Converter| {
            c.body_names.insert(7, "Solid1".into());
            let before = c.body_names.clone();
            c.body_names.insert(7, "Solid1 (mirrored)".into());
            c.body_names.insert(8, "Solid2".into());
            c.names_back(&before);
            assert_eq!(c.body_names[&7], "Solid1");
            assert_eq!(c.body_names[&8], "Solid2");
        };
        check(Converter::new(
            &m,
            None,
            &|_, _| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &[],
            &[],
            &Default::default(),
        ));
    }

    #[test]
    fn an_entry_that_holds_features_is_named_unless_it_only_holds_them() {
        let names = |kind: &str| -> Vec<String> {
            lost_of_a_holder(kind).into_iter().map(|l| l.1).collect()
        };
        for kind in n::HOLDERS {
            assert!(!names(kind).contains(&"Holder1".to_string()), "{kind}");
            assert!(names(kind).contains(&"Inner1".to_string()), "{kind}");
        }
        let lost = lost_of_a_holder("0badf00d");
        let named = lost.iter().find(|l| l.1 == "Holder1");
        assert!(named.is_some_and(|l| l.0 == "feature-kind"), "{lost:?}");
        assert!(lost.iter().any(|l| l.1 == "Inner1"), "{lost:?}");
    }

    #[test]
    fn places_that_make_a_grid_are_its_rows() {
        let rows = |steps: &[V2]| grid_of(steps);
        assert_eq!(rows(&[[0.0, 0.0]]), None);
        assert_eq!(
            rows(&[[0.0, 0.0], [0.0, 10.0], [0.0, 5.0]]),
            Some(vec![([0.0, 5.0], 3)])
        );
        // two rows of three, the original in a corner and not named among the places
        let six = [[0.0, 5.0], [0.0, 10.0], [-8.0, 0.0], [-8.0, 5.0], [-8.0, 10.0]];
        assert_eq!(
            rows(&six),
            Some(vec![([0.0, 5.0], 3), ([-8.0, 0.0], 2)])
        );
        // a place missing, one between two others, the original in the middle
        assert_eq!(rows(&six[..4]), None);
        assert_eq!(rows(&[[0.0, 5.0], [0.0, 12.0]]), None);
        assert_eq!(rows(&[[0.0, 5.0], [0.0, -5.0]]), None);
    }

    #[test]
    fn a_pattern_that_cannot_be_read_is_named() {
        for kind in [n::RECTANGULAR_PATTERN, n::CIRCULAR_PATTERN, n::SKETCH_PATTERN, n::MIRROR] {
            let lost = lost_of_a_holder(kind);
            let named = lost.iter().find(|l| l.1 == "Holder1");
            assert!(named.is_some_and(|l| l.0 == "feature-kind"), "{kind}: {lost:?}");
        }
    }

    #[test]
    fn a_cut_across_the_bends_is_told_by_its_setting() {
        use crate::formula::tests::{nodes, B};
        let l = crate::layouts::Layout::for_year(2023);
        let raw = nodes(vec![
            (n::BOOLEAN, B::head(&l).zeros(20).u8(0)),
            (n::BOOLEAN, B::head(&l).zeros(20).u8(1)),
        ]);
        let m = Model::new(&raw, &l);
        let none = || Err(String::new());
        let told = |long: usize, at: usize, node: u32| {
            let mut p = vec![0; long];
            p[at] = node;
            Converter::new(
                &m,
                None,
                &|_, _| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &[],
                &[],
                &Default::default(),
            )
            .across_bends(&p)
        };
        assert!(told(34, 31, 2));
        assert!(!told(34, 31, 1));
        assert!(!told(34, 30, 2), "another setting");
        assert!(told(20, 16, 2), "the list of older releases");
        assert!(!told(20, 16, 1));
        assert!(!told(34, 16, 2), "another setting in the longer list");
    }

    /// A lost entry leaves the body unknown to what comes after it, unless the history proves
    /// that it left the solids as they were.
    #[test]
    fn a_lost_entry_proven_to_leave_the_solids_keeps_the_body_known() {
        use crate::formula::tests::{nodes, B};
        let l = crate::layouts::Layout::for_year(2016);
        let label = |owner: u32, name: &str, children: &[u32]| {
            let b = B::default().zeros(14 + l.content_pad).r(owner).zeros(12);
            b.list(2, children).text(name).zeros(4)
        };
        let raw = nodes(vec![
            (n::ROOT, B::head(&l)),
            (n::LABEL, label(1, "", &[3])),
            ("0badf00d", B::head(&l)),
            (n::LABEL, label(3, "Surface1", &[])),
        ]);
        let m = Model::new(&raw, &l);
        let none = || Err(String::new());
        let after = |mut c: Converter| {
            c.features();
            assert_eq!(c.out.losses.len(), 1);
            c.unfaithful
        };
        let unknown_after = |inert: &HashSet<u32>, idle: HashMap<u32, String>| {
            after(Converter::new(
                &m,
                None,
                &|_, _| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &|_| none().map(|()| unreachable!()),
                &[],
                &[],
                inert,
            )
            .with_idle(idle))
        };
        assert!(unknown_after(&HashSet::new(), HashMap::new()));
        let index = m.index_of(3).unwrap();
        assert!(!unknown_after(&HashSet::from([index]), HashMap::new()));
        let idle = HashMap::from([(index, "why".to_string())]);
        assert!(!unknown_after(&HashSet::new(), idle));
    }

    /// Faces of one shell that share no edge, or one that four faces meet at, are pieces apart.
    #[test]
    fn a_shell_of_faces_apart_is_several_pieces() {
        use crate::brep::Loop;
        let face = |edges: &[usize]| Face {
            surface: 0,
            forward: true,
            loops: vec![Loop::Edges(edges.iter().map(|&e| (e, true)).collect())],
            blends: Vec::new(),
            made: Vec::new(),
            matched: Vec::new(),
        };
        let of = |faces: Vec<Face>| Solid {
            solids: vec![(0..faces.len()).collect()],
            faces,
            ..Default::default()
        };
        let (a, b) = (face(&[0, 1]), face(&[2, 3]));
        assert_eq!(loose_pieces(&of(vec![a.clone(), a.clone()])), 1);
        assert_eq!(loose_pieces(&of(vec![a.clone(), a.clone(), b.clone(), b])), 2);
        let (c, d) = (face(&[0, 1, 4]), face(&[2, 3, 4]));
        assert_eq!(loose_pieces(&of(vec![c.clone(), c, d.clone(), d])), 2);
        assert_eq!(loose_pieces(&of(vec![a, face(&[0, 2]), face(&[2, 1])])), 1);
    }

    /// An outline inside an outline is a hole when it left walls, one inside that hole is
    /// material again, and one that lies in a hole of the file stays an outline.
    #[test]
    fn an_outline_that_left_walls_inside_another_is_a_hole() {
        let square = |x: f64, half: f64| {
            vec![[x - half, -half], [x + half, -half], [x + half, half], [x - half, half]]
        };
        let outer = [square(0.0, 1.0), square(0.0, 5.0), square(0.0, 3.0), square(20.0, 1.0)];
        assert_eq!(holes_among(&outer, &[], |_| true), [2]);
        assert_eq!(holes_among(&outer, &[], |i| i == 0), [0]);
        assert!(holes_among(&outer, &[], |_| false).is_empty());
        assert!(holes_among(&outer[..2], &[square(0.0, 2.0)], |_| true).is_empty());
    }

    /// A count that is only a reference to a parameter written as a length keeps its number: the
    /// reference would hand the length on. One to another count stays a reference.
    #[test]
    fn a_reference_to_a_parameter_of_another_unit_keeps_the_value() {
        use crate::formula::tests::{nodes, B};
        let l = crate::layouts::Layout::for_year(2016);
        let unit = |factor: u32| B::default().zeros(6).list(3, &[factor]).list(3, &[]);
        let parameter = |name: &str, unit: u32, formula: u32, value: f64| {
            let b = B::head(&l).text(name).zeros(4).r(unit).r(formula);
            b.f64(value).f64(value)
        };
        let refers = |to: u32| B::default().zeros(6).u32(99).r(to);
        let raw = nodes(vec![
            (n::UNIT, unit(3)),
            (n::UNIT, unit(4)),
            ("624120bc", B::default()),
            ("5f9d0022", B::default()),
            (n::PARAMETER, parameter("fd_n", 1, 0, 10.0)),
            (n::PARAMETER, parameter("turns", 2, 9, 10.0)),
            (n::PARAMETER, parameter("teeth", 2, 0, 3.0)),
            (n::PARAMETER, parameter("copies", 2, 10, 3.0)),
            (n::FORMULA_PARAMETER, refers(5)),
            (n::FORMULA_PARAMETER, refers(7)),
        ]);
        let m = Model::new(&raw, &l);
        let none = || Err(String::new());
        let out = Converter::new(
            &m,
            None,
            &|_, _| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &|_| none().map(|()| unreachable!()),
            &[],
            &[],
            &Default::default(),
        )
        .run();
        let said = |name: &str| {
            let p = out.parameters.iter().find(|p| p.name == name).unwrap();
            p.expression.as_str()
        };
        assert_eq!(
            [said("fd_n"), said("turns"), said("teeth"), said("copies")],
            ["100 mm", "10", "3", "teeth"]
        );
        let lost: Vec<_> = out.losses.iter().map(|l| (l.code, &l.subject)).collect();
        assert_eq!(lost, [("param-formula", &"turns".to_string())]);
    }

    #[test]
    fn a_count_follows_only_a_parameter_of_its_value() {
        assert!(super::is_the_count(Some(8.0), 8));
        assert!(!super::is_the_count(Some(7.9), 8));
        assert!(!super::is_the_count(None, 8));
    }

    #[test]
    fn a_diameter_is_reached_by_an_offset() {
        // gt2-20t-6-5.ipt Size3: a bore of radius 4 becomes one of diameter 5
        assert_eq!(super::to_diameter(-4.0, "d17"), "4 mm - d17 / 2");
        assert_eq!(super::to_diameter(4.0, "12 mm"), "12 mm / 2 - 4 mm");
    }

    #[test]
    fn outer_loops_that_touch_are_one_piece() {
        let square = |x: f64| vec![[x, 0.0], [x + 10.0, 0.0], [x + 10.0, 10.0], [x, 10.0]];
        assert!(super::connected(&[square(0.0)]));
        // sharing an edge, overlapping
        assert!(super::connected(&[square(0.0), square(10.0)]));
        assert!(super::connected(&[square(0.0), square(5.0), square(12.0)]));
        // apart, or meeting at a corner only: SolidCraft makes two bodies of them
        assert!(!super::connected(&[square(0.0), square(10.5)]));
        let corner = vec![[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]];
        assert!(!super::connected(&[square(0.0), corner]));
        assert!(!super::connected(&[]));
    }

    #[test]
    fn a_source_that_makes_no_geometry_is_no_lost_feature() {
        let lost = source_left_out("Mirror1", "Extrusion3", None, "mirror-source");
        assert_eq!((lost.severity, lost.code), ("dropped", "mirror-source"));
        assert_eq!(
            lost.message,
            "Mirror1 does not mirror Extrusion3, which is not carried over"
        );
        let aside = source_left_out(
            "Mirror2",
            "Work Plane1",
            Some("it is a work feature and makes no geometry"),
            "mirror-source",
        );
        assert_eq!(
            (aside.severity, aside.subject.as_str()),
            ("degraded", "Mirror2")
        );
        assert!(
            aside.message.contains("Work Plane1") && aside.message.contains("it is a work feature"),
            "{}",
            aside.message
        );
        let pattern = source_left_out(
            "Rectangular Pattern3",
            "Thread1",
            Some(SUPPRESSED),
            "pattern-source",
        );
        assert_eq!(
            (pattern.severity, pattern.code),
            ("degraded", "pattern-source")
        );
        assert!(
            pattern.message.contains("does not repeat Thread1"),
            "{}",
            pattern.message
        );
        // the copies of a pattern on both sides go by turns, the first along the direction
        let places = |centred| (0..5).map(|i| place(i, centred)).collect::<Vec<_>>();
        assert_eq!(places(false), [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(places(true), [0.0, 1.0, -1.0, 2.0, -2.0]);
        // the plugin's rule: only the lost source makes the mirror a lost feature
        let none: [FeatureNote; 0] = [];
        assert_eq!(
            crate::oracle::lost_features(&none, [&lost, &aside, &pattern]),
            ["Mirror1"]
        );
        assert!(crate::oracle::lost_that_count(&none, [&aside, &pattern]).is_empty());
    }

    #[test]
    fn a_full_round_has_the_radius_of_the_faces_its_step_left() {
        let torus = |minor: f64| brep::Surface::Torus {
            centre: [0.0; 3],
            axis: [0.0, 0.0, 1.0],
            u: [1.0, 0.0, 0.0],
            major: 9.5,
            minor,
            outward: true,
        };
        let solid = |sizes: &[f64]| Solid {
            surfaces: sizes.iter().map(|&r| torus(r)).collect(),
            faces: (0..sizes.len())
                .map(|surface| Face {
                    surface,
                    forward: true,
                    loops: Vec::new(),
                    blends: Vec::new(),
                    made: Vec::new(),
                    matched: Vec::new(),
                })
                .collect(),
            ..Solid::default()
        };
        // the round of 3 mm was there before the step
        assert_eq!(round_of(&[solid(&[3.0])], &[solid(&[3.0, 0.5])]), Ok(0.5));
        assert!(round_of(&[solid(&[3.0])], &[solid(&[3.0, 0.5, 0.7])]).is_err());
        assert!(round_of(&[solid(&[3.0])], &[solid(&[3.0])]).is_err());
    }
}
