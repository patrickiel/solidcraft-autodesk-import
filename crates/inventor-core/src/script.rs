//! Writer 1: the SolidCraft command script that rebuilds the part step by step.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::geom::{vec3, V3};
use crate::model::*;

/// Where an extrude ends or starts: at a point, or in the plane through it across `normal`.
fn end_at(at: V3, normal: Option<V3>) -> Value {
    match normal {
        Some(n) => json!({ "plane": { "origin": at, "normal": n } }),
        None => json!(at),
    }
}

/// The fields that say what shape a hole has, as `solid.hole` and the design document's
/// `hole` object name them alike.
pub(crate) fn hole_form(h: &Hole) -> Vec<(&'static str, &str)> {
    let mut out = Vec::new();
    match &h.form {
        HoleForm::Plain => out.push((
            "type",
            if h.tip_angle.is_some() {
                "drilled"
            } else {
                "simple"
            },
        )),
        HoleForm::Counterbore { diameter, depth } => {
            out.push(("type", "counterbore"));
            out.push(("cb_diameter", diameter));
            out.push(("cb_depth", depth));
        }
        HoleForm::Countersink { diameter, angle } => {
            out.push(("type", "countersink"));
            out.push(("cs_diameter", diameter));
            out.push(("cs_angle", angle));
        }
    }
    if let Some(tip) = &h.tip_angle {
        out.push(("tip_angle", tip));
    }
    out
}

fn command(name: &str, params: Value) -> Value {
    json!({ "command": name, "params": params })
}

/// `solid.split_body` takes its sketch by number only: puts the number the sketch gets when the
/// script runs in the place of its name. Every feature takes one number, in the order made; a
/// component and its occurrence are two, a STEP file is three (WORKING-NOTES.md).
pub fn number_sketches(commands: &mut [Value]) {
    let mut last = 0;
    let mut sketches: HashMap<String, u64> = HashMap::new();
    for c in commands {
        let called = c["command"].as_str().unwrap_or("").to_string();
        last += match called.as_str() {
            "component.create" => 2,
            "file.insert_step" => 3,
            "sheet.manage_rules" => 0,
            "sketch.create" => 1,
            _ => match called.split('.').next() {
                Some("solid" | "construct" | "face" | "edge" | "sheet") => 1,
                _ => 0,
            },
        };
        if called == "sketch.create" {
            if let Some(name) = c["params"]["name"].as_str() {
                sketches.insert(name.to_string(), last);
            }
        } else if called == "solid.split_body" {
            let number = c["params"]["sketch"].as_str().and_then(|s| sketches.get(s));
            if let Some(number) = number {
                c["params"]["sketch"] = json!(number);
            }
        }
    }
}

fn place(p: &Place) -> Value {
    match p {
        Place::Id(id) => json!(id),
        Place::At(at) => json!(at),
    }
}

/// The reference of a body edge through `at` for `sketch.project`, with the body named when
/// it is known: SolidCraft 0.49.1 refuses a point that lies on edges of several bodies
/// without it (MAPPING.md "Projected curves").
fn edge_ref(at: &V3, body: &Option<String>) -> Value {
    match body {
        Some(body) => json!({ "edge": at, "body": body }),
        None => json!({ "edge": at }),
    }
}

fn construction(mut params: Map<String, Value>, on: bool) -> Value {
    if on {
        params.insert("construction".into(), json!(true));
    }
    Value::Object(params)
}

fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

fn pair(name: &str, a: &str, b: &str) -> Value {
    command(
        &format!("sketch.constraint.{name}"),
        json!({ "a": a, "b": b }),
    )
}

fn constraint(c: &Constraint) -> Value {
    let hv = |vertical: bool| if vertical { "vertical" } else { "horizontal" };
    match c {
        Constraint::Coincident { a, b } => pair("coincident", a, b),
        Constraint::Parallel { a, b } => pair("parallel", a, b),
        Constraint::Collinear { a, b } => pair("collinear", a, b),
        Constraint::Fix { p } => command(
            "sketch.constraint.fix",
            json!({ "entities": [p], "fixed": true }),
        ),
        Constraint::Perpendicular { a, b } => pair("perpendicular", a, b),
        Constraint::Equal { a, b } => pair("equal", a, b),
        Constraint::Tangent { a, b } => pair("tangent", a, b),
        Constraint::Concentric { a, b } => pair("concentric", a, b),
        Constraint::LineDirection { line, vertical } => command(
            "sketch.constraint.horizontal_vertical",
            json!({ "line": line, "mode": hv(*vertical) }),
        ),
        Constraint::PointsAligned { a, b, vertical } => command(
            "sketch.constraint.horizontal_vertical",
            json!({ "points": [a, b], "mode": hv(*vertical) }),
        ),
        Constraint::Symmetric { a, b, line } | Constraint::SymmetricCurves { a, b, line, .. } => {
            command(
                "sketch.constraint.symmetry",
                json!({ "a": a, "b": b, "line": line }),
            )
        }
        Constraint::Midpoint { point, line } => command(
            "sketch.constraint.midpoint",
            json!({ "point": point, "line": line }),
        ),
        Constraint::Dimension {
            entities,
            measure,
            parameter,
            ..
        } => {
            let mut params = object(
                json!({ "entities": entities, "value": parameter, "if_redundant": "driven" }),
            );
            if let Some(m) = measure {
                let kind = match m {
                    Measure::Distance => "distance",
                    Measure::Horizontal => "horizontal",
                    Measure::Vertical => "vertical",
                    Measure::Angle => "angle",
                    Measure::Diameter => "diameter",
                    Measure::Radius => "radius",
                    Measure::ArcLength => "arc_length",
                };
                params.insert("type".into(), json!(kind));
            }
            command("sketch.dimension", Value::Object(params))
        }
    }
}

/// The sketch's own frame as a plane for `sketch.create`: where a sketch not placed on a face
/// or an origin plane lies. It is also the plane a design document keeps beside a face pick;
/// SolidCraft does not go by it when the pick finds no face (`selfcheck::check` does).
/// What the commands cannot say of a part that the design file can.
pub fn losses(part: &Part) -> Vec<crate::model::Loss> {
    let mut out: Vec<crate::model::Loss> = Vec::new();
    for step in &part.steps {
        let Step::Sketch(s) = step else { continue };
        let patterns = s.items.iter().filter(|i| matches!(i, Item::Pattern(_))).count();
        if patterns > 0 {
            out.push(crate::model::Loss {
                severity: "degraded",
                subject: s.name.clone(),
                message: format!(
                    "the copies of {patterns} pattern(s) in sketch {} are held where the file places them: they do not follow the pattern",
                    s.name
                ),
                code: "sketch-pattern",
            });
        }
    }
    out
}

pub fn free_plane(s: &Sketch) -> Value {
    let f = &s.frame;
    frame(f.origin, f.x, f.y)
}

/// A plane as it is written (MAPPING.md "Planes that lean"): nine decimals, its axes twelve,
/// but a part of an axis that is 0 or 1 at nine stays that.
pub fn frame(origin: V3, x: V3, y: V3) -> Value {
    let axis = |a: V3| {
        a.map(|v| match crate::geom::num(v) {
            near if near == 0.0 || near.abs() == 1.0 => near,
            near => format!("{v:.12}").parse().unwrap_or(near),
        })
    };
    json!({ "origin": crate::geom::vec3(origin), "x_dir": axis(x), "y_dir": axis(y) })
}

/// `targets` of a join whose profile sketch lies on a face, and of holes at several points
/// of such a sketch. The command joins such a profile to that face's body alone, and a
/// second body the new piece reaches stays a body of its own (the holes are drilled into
/// that body alone); the document's feature names no body and takes every body it reaches,
/// as the part does. `["*"]` says the same in a command (docs/inventor/MAPPING.md, *Extrude*).
/// The points of a sketch that SolidCraft makes one: a coincident constraint between two points
/// of lines, circles and arcs leaves the point of the curve made first, and `solid.hole` knows
/// no other id of it (a point made by `sketch.point` stays, held by a constraint). From each
/// id that is gone to the one that stays.
fn merged_points(s: &Sketch) -> std::collections::HashMap<String, String> {
    let made: std::collections::HashMap<&str, usize> = s
        .items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| match item {
            Item::Line { id, .. } | Item::Circle { id, .. } | Item::Arc { id, .. } => {
                Some((id.as_str(), i))
            }
            _ => None,
        })
        .collect();
    let curve = |id: &str| id.split_once('.').and_then(|(c, _)| made.get(c).copied());
    let mut stays: std::collections::HashMap<String, String> = Default::default();
    for item in &s.items {
        let Item::Constraint(Constraint::Coincident { a, b }) = item else {
            continue;
        };
        let now = |id: &String| stays.get(id).unwrap_or(id).clone();
        let (a, b) = (now(a), now(b));
        let (Some(ia), Some(ib)) = (curve(&a), curve(&b)) else {
            continue;
        };
        if ia == ib {
            continue;
        }
        let (keep, gone) = if ia < ib { (a, b) } else { (b, a) };
        for v in stays.values_mut() {
            if *v == gone {
                *v = keep.clone();
            }
        }
        stays.insert(gone, keep);
    }
    stays
}

fn every_body() -> Value {
    json!(["*"])
}

/// The command that makes a sheet metal rule and takes it.
fn rule(r: &Rule) -> Value {
    let mut params = json!({ "name": r.name, "thickness": r.thickness, "bend_radius": r.radius,
        "corner_relief_shape": "tear", "active": true });
    if let Some(k) = r.k_factor {
        params["k_factor"] = json!(k);
    }
    if let Some([width, depth]) = &r.relief {
        params["relief_width"] = json!(width);
        params["relief_depth"] = json!(depth);
    }
    command("sheet.manage_rules", params)
}

/// The bodies of a step in a part of several bodies (`Part::bodies`; docs/inventor/MAPPING.md
/// "Several bodies"): `body_name`, the name of the body it makes, and `targets`, the bodies
/// it works on (instead of the command's default and of every body).
fn bodies(part: &Part, step: &str, params: &mut Map<String, Value>) {
    let Some(b) = part.bodies.get(step) else {
        return;
    };
    if let Some(name) = &b.makes {
        params.insert("body_name".into(), json!(name));
    }
    if !b.works_on.is_empty() {
        params.insert("targets".into(), json!(b.works_on));
    }
}

/// A 3D sketch: each line, arc and point with a command of its own. SolidCraft ties the ends
/// that meet; the design document has them untied (WORKING-NOTES).
fn sketch_3d(s: &Sketch, out: &mut Vec<Value>) {
    let v = |p: &V3| vec3(*p);
    out.push(command("sketch.create3d", json!({ "name": s.name })));
    for w in &s.wires {
        out.push(match w {
            Wire::Line { a, b } => command("sketch.line3d", json!({ "points": [v(a), v(b)] })),
            Wire::Arc { start, through, end, .. } => command(
                "sketch.arc3d",
                json!({ "start": v(start), "through": v(through), "end": v(end) }),
            ),
            Wire::Spline { points } => {
                let points: Vec<V3> = points.iter().map(v).collect();
                command("sketch.spline3d.control_point", json!({ "points": points }))
            }
            Wire::Point(p) => command("sketch.point3d", json!({ "point": v(p) })),
        });
    }
    out.push(command("sketch.finish", json!({})));
}

fn sketch(s: &Sketch, out: &mut Vec<Value>) {
    if !s.wires.is_empty() {
        return sketch_3d(s, out);
    }
    let mut create = object(json!({ "name": s.name }));
    match &s.plane {
        SketchPlane::Origin(name) => {
            create.insert("plane".into(), json!(name));
        }
        SketchPlane::Face(at) => {
            create.insert("plane".into(), json!({ "face": at }));
            create.insert("project_edges".into(), json!(false));
        }
        SketchPlane::Free => {
            create.insert("plane".into(), free_plane(s));
        }
    }
    out.push(command("sketch.create", Value::Object(create)));
    for item in &s.items {
        out.push(match item {
            Item::Line {
                a,
                b,
                construction: c,
                ..
            } => command(
                "sketch.line",
                construction(object(json!({ "points": [place(a), place(b)], "connect": false })), *c),
            ),
            Item::Projection {
                source,
                construction: c,
                body,
                ..
            } => {
                let source = match source {
                    ProjectionSource::Axis(axis) => json!({ "axis": axis }),
                    ProjectionSource::Edge(at) => edge_ref(at, body),
                };
                command(
                    "sketch.project",
                    construction(object(json!({ "refs": [source] })), *c),
                )
            }
            Item::Point { id, at } => command("sketch.point", json!({ "point": at, "id": id, "connect": false })),
            Item::Circle {
                center,
                radius,
                construction: c,
                ..
            } => command(
                "sketch.circle.center",
                construction(
                    object(json!({ "center": place(center), "radius": radius, "connect": false })),
                    *c,
                ),
            ),
            Item::Arc {
                center,
                start,
                end,
                clockwise,
                construction: c,
                ..
            } => {
                let mut params = object(
                    json!({ "center": place(center), "start": place(start), "end": place(end), "connect": false }),
                );
                if *clockwise {
                    params.insert("clockwise".into(), json!(true));
                }
                command("sketch.arc.center_point", construction(params, *c))
            }
            Item::ProjectedArc {
                source,
                construction: c,
                body,
                ..
            } => {
                let source = match source {
                    ArcSource::Sketch { sketch, curve } => json!({ "sketch": sketch, "curve": curve }),
                    ArcSource::Edge(at) => edge_ref(at, body),
                };
                command(
                    "sketch.project",
                    construction(object(json!({ "refs": [source] })), *c),
                )
            }
            Item::ProjectedCircle {
                at,
                construction: c,
                body,
                ..
            } => command(
                "sketch.project",
                construction(object(json!({ "refs": [edge_ref(at, body)] })), *c),
            ),
            Item::Ellipse {
                center_at,
                major_at,
                minor_radius,
                construction: c,
                ..
            } => command(
                "sketch.ellipse",
                construction(
                    object(json!({ "center": center_at, "major": major_at, "minor_radius": minor_radius, "axes": false })),
                    *c,
                ),
            ),
            Item::Spline {
                degree,
                knots,
                weights,
                points,
                construction: c,
                ..
            } => {
                let points: Vec<Value> = points.iter().map(|(p, _)| place(p)).collect();
                let mut params = object(json!({ "points": points, "degree": degree, "knots": knots }));
                if !weights.is_empty() {
                    params.insert("weights".into(), json!(weights));
                }
                command("sketch.spline.control_knots", construction(params, *c))
            }
            Item::Fix { curve } => {
                command("sketch.constraint.fix", json!({ "entities": [curve], "fixed": true }))
            }
            Item::Constraint(c) => constraint(c),
            // SolidCraft's command draws copies of its own: these stay where they are
            Item::Pattern(p) => {
                let copies: Vec<&String> = p.copies.iter().flat_map(|(_, copy)| copy).collect();
                command("sketch.constraint.fix", json!({ "entities": copies, "fixed": true }))
            }
        });
    }
    out.push(command("sketch.finish", json!({})));
}

/// The id SolidCraft gives the part's component in a script: `component.create` is the first
/// command that takes an id (features, components and occurrences share one counter). The
/// component commands read a reference made of digits as an id first, so the part's
/// component is named by its id, not by its name (a part named `3`).
const PART_COMPONENT: u64 = 1;

/// The name under which `file.insert_step` brings in the body `name`, so that the
/// component it makes is the only one of that name and its name cannot be read as an id:
/// `name` itself when it can, else `NAME (import)`. SolidCraft drops white space at the ends
/// of both names and names a component of no name after the file (`1`), so such a name is
/// replaced too.
fn insert_name(name: &str, component: &str, part: &Part) -> String {
    let mut inserted = name.to_string();
    let taken = |n: &str| n == component || part.steps.iter().any(|s| s.name() == n);
    let unsafe_ = |n: &str| n.trim() != n || n.is_empty() || n.bytes().all(|b| b.is_ascii_digit());
    if unsafe_(&inserted) || inserted == component {
        inserted = match name.trim() {
            "" => "(import)".to_string(),
            base => format!("{base} (import)"),
        };
        while taken(&inserted) {
            inserted.push_str(" (import)");
        }
    }
    inserted
}

/// The command list for `solidcraft-cli run`; `name` is the part's (its file name without
/// `.ipt`), the name of the component it becomes.
pub fn write(part: &Part, name: &str) -> Vec<Value> {
    let mut out = Vec::new();
    // the file properties first (MAPPING.md "File properties"): the design carries them
    // whatever a later command does
    if !part.metadata.is_empty() {
        out.push(command(
            "document.metadata.set",
            json!({ "values": part.metadata }),
        ));
    }
    for p in &part.parameters {
        let mut params = object(json!({ "name": p.name, "expression": p.expression }));
        // a number without a unit, or a formula that comes to one: said, or SolidCraft would
        // take a bare number for a length
        if p.plain() {
            params.insert("unit".into(), json!(""));
        }
        out.push(command("parameters.add", Value::Object(params)));
    }
    // a text between quotes of a kind it does not hold: SolidCraft takes one pair off and
    // keeps the rest as it is, spaces at the ends too (the converter leaves out a text with
    // both kinds)
    for t in &part.text_parameters {
        let quote = if t.text.contains('"') { '\'' } else { '"' };
        out.push(command(
            "parameters.add",
            json!({ "name": t.name, "expression": format!("{quote}{}{quote}", t.text), "unit": "text" }),
        ));
    }
    // the part as one component with its properties (MAPPING.md "Output"), as the document
    // writes it: the parameters stay the design's, everything after goes into the component
    let name = crate::document::component_name(name).0;
    out.push(command("component.create", json!({ "name": name })));
    if !part.component.is_empty() {
        let mut params = object(json!({ "component": PART_COMPONENT }));
        params.extend(part.component.clone());
        out.push(command("component.metadata.set", Value::Object(params)));
    }
    // the sketches placed on a face of the body
    let mut on_face: Vec<&str> = Vec::new();
    for step in &part.steps {
        match step {
            Step::Sketch(s) => {
                if matches!(s.plane, SketchPlane::Face(_)) {
                    on_face.push(&s.name);
                }
                sketch(s, &mut out)
            }
            Step::Extrude(e) => {
                let profiles: Vec<Value> =
                    e.profiles.iter().map(|p| json!({ "point": p })).collect();
                let operation = match e.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let mut params = object(
                    json!({ "sketch": e.sketch, "profiles": profiles, "exact_regions": true, "name": e.name, "operation": operation }),
                );
                match e.direction {
                    Direction::Positive => {}
                    Direction::Negative => {
                        params.insert("direction".into(), json!("negative"));
                    }
                    Direction::Symmetric => {
                        params.insert("direction".into(), json!("symmetric"));
                    }
                }
                match (&e.distance, &e.to) {
                    (Some(d), _) => params.insert("distance".into(), json!(d)),
                    (None, Some(p)) => params.insert("to".into(), end_at(*p, e.tilted.to)),
                    (None, None) => params.insert("through_all".into(), json!(true)),
                };
                if e.extend {
                    params.insert("extend_to_face".into(), json!(true));
                }
                if let Some(d) = &e.distance2 {
                    params.insert("distance2".into(), json!(d));
                }
                if let Some(p) = &e.from {
                    params.insert("from".into(), end_at(*p, e.tilted.from));
                }
                if let Some(t) = &e.taper {
                    params.insert("taper".into(), json!(t));
                }
                // SolidCraft measures how far through all goes on the bodies `targets` names, and
                // finds none called "*": the join is refused
                let through_all = e.distance.is_none() && e.to.is_none();
                if e.operation == Operation::Join
                    && !through_all
                    && on_face.contains(&e.sketch.as_str())
                {
                    params.insert("targets".into(), every_body());
                }
                bodies(part, &e.name, &mut params);
                out.push(command("solid.extrude", Value::Object(params)));
            }
            Step::Revolve(r) => {
                let profiles: Vec<Value> =
                    r.profiles.iter().map(|p| json!({ "point": p })).collect();
                let operation = match r.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let axis = match &r.axis {
                    RevolveAxis::SketchLine(id) => json!(id),
                    RevolveAxis::World(name) => json!(name),
                    RevolveAxis::Free { origin, direction } => {
                        json!({ "origin": vec3(*origin), "dir": vec3(*direction) })
                    }
                };
                let mut params = object(
                    json!({ "sketch": r.sketch, "profiles": profiles, "exact_regions": true, "name": r.name, "operation": operation, "axis": axis }),
                );
                if let Some(angle) = &r.angle {
                    match r.direction {
                        Direction::Positive => params.insert("angle".into(), json!(angle)),
                        Direction::Negative => {
                            params.insert("angle".into(), json!(format!("-{angle}")))
                        }
                        Direction::Symmetric => {
                            params.insert("angle".into(), json!(angle));
                            params.insert("direction".into(), json!("symmetric"))
                        }
                    };
                }
                if r.operation == Operation::Join && on_face.contains(&r.sketch.as_str()) {
                    params.insert("targets".into(), every_body());
                }
                bodies(part, &r.name, &mut params);
                out.push(command("solid.revolve", Value::Object(params)));
            }
            // the program that runs the script writes the STEP text to that file first.
            // file.insert_step puts the body into a component of its own, where a later join
            // does not reach it: the import is moved to the part's component and the empty
            // one removed, which leaves what the document's import feature gives. It is
            // brought in under a name of its own when its name could name another component
            // (MAPPING.md "The part is one component") and renamed back at the end
            Step::Import(i) => {
                let inserted = insert_name(&i.name, &name, part);
                out.push(command(
                    "file.insert_step",
                    json!({ "path": i.file, "name": inserted }),
                ));
                out.push(command(
                    "component.move_features",
                    json!({ "features": [inserted], "component": PART_COMPONENT }),
                ));
                out.push(command(
                    "component.delete",
                    json!({ "component": inserted }),
                ));
                if inserted != i.name {
                    out.push(command(
                        "timeline.rename",
                        json!({ "feature": inserted, "name": i.name }),
                    ));
                }
            }
            Step::Fillet(f) => {
                // `turn` mitre: a new `solid.fillet` on 0.49.1 is `auto` without it, a design
                // document's fillet without it is mitre. `overflow` keep_edges, as Inventor
                // ends a round wider than a face: a new `solid.fillet` on 0.62.0 has it
                // without the word, a design document's fillet rolls past (MAPPING.md "Fillet")
                let mut params = json!({ "edges": f.edges, "radius": f.radius, "name": f.name, "turn": "mitre", "overflow": "keep_edges" });
                if !f.tangent_chain {
                    params["tangent_chain"] = json!(false);
                }
                out.push(command("solid.fillet", params));
            }
            Step::Emboss(e) => {
                let profiles: Vec<Value> =
                    e.profiles.iter().map(|p| json!({ "point": p })).collect();
                let mode = if e.sunk { "deboss" } else { "emboss" };
                out.push(command(
                    "solid.emboss",
                    json!({ "sketch": e.sketch, "profiles": profiles, "depth": e.depth, "mode": mode, "face": vec3(e.wall.at), "name": e.name }),
                ));
            }
            Step::Coil(c) => {
                let profiles: Vec<Value> =
                    c.profiles.iter().map(|p| json!({ "point": p })).collect();
                let operation = match c.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let axis = match &c.axis {
                    RevolveAxis::SketchLine(id) => json!({ "type": "sketch_line", "curve": id }),
                    RevolveAxis::World(name) => json!(name),
                    RevolveAxis::Free { origin, direction } => {
                        json!({ "origin": vec3(*origin), "dir": vec3(*direction) })
                    }
                };
                let mut params = object(
                    json!({ "sketch": c.sketch, "profiles": profiles, "name": c.name, "operation": operation, "axis": axis }),
                );
                for (key, value) in [("pitch", &c.pitch), ("height", &c.height), ("turns", &c.turns)] {
                    if let Some(value) = value {
                        params.insert(key.into(), json!(value));
                    }
                }
                for (key, value) in [("reversed", c.reversed), ("clockwise", c.left_hand)] {
                    if value {
                        params.insert(key.into(), json!(true));
                    }
                }
                if c.operation == Operation::Join && on_face.contains(&c.sketch.as_str()) {
                    params.insert("targets".into(), every_body());
                }
                bodies(part, &c.name, &mut params);
                out.push(command("solid.coil", Value::Object(params)));
            }
            Step::Sweep(s) => {
                let profiles: Vec<Value> =
                    s.profiles.iter().map(|p| json!({ "point": p })).collect();
                let operation = match s.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let mut params = object(
                    json!({ "sketch": s.sketch, "profiles": profiles, "exact_regions": true, "path_sketch": s.path_sketch, "path": s.path, "name": s.name, "operation": operation }),
                );
                if s.operation == Operation::Join && on_face.contains(&s.sketch.as_str()) {
                    params.insert("targets".into(), every_body());
                }
                if let Some(d) = s.upright {
                    params.insert("orientation".into(), json!(vec3(d)));
                }
                bodies(part, &s.name, &mut params);
                out.push(command("solid.sweep", Value::Object(params)));
            }
            Step::Loft(l) => {
                let sections: Vec<Value> = l
                    .sections
                    .iter()
                    .map(|s| {
                        let profiles: Vec<Value> =
                            s.profiles.iter().map(|p| json!({ "point": p })).collect();
                        json!({ "sketch": s.sketch, "profiles": profiles })
                    })
                    .collect();
                let operation = match l.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let mut params =
                    object(json!({ "sections": sections, "name": l.name, "operation": operation }));
                if l.operation == Operation::Join
                    && l.sections
                        .iter()
                        .any(|s| on_face.contains(&s.sketch.as_str()))
                {
                    params.insert("targets".into(), every_body());
                }
                bodies(part, &l.name, &mut params);
                out.push(command("solid.loft", Value::Object(params)));
            }
            Step::Split(s) => {
                let mut params = json!({ "body": s.body, "body_name": s.piece, "name": s.name });
                match &s.along {
                    Some(Along::Curves {
                        sketch,
                        curves,
                        keeps,
                    }) => {
                        params["sketch"] = json!(sketch);
                        params["curves"] = json!(curves);
                        params["keep_name_at"] = json!(keeps);
                    }
                    Some(Along::Surface { surface, keeps }) => {
                        params["tool_body_features"] = json!([surface]);
                        params["tool_sheet"] = json!("body");
                        params["keep_name_at"] = json!(keeps);
                    }
                    None => {
                        params["plane"] = json!({ "origin": s.origin, "normal": s.normal });
                        if let Some(keeps) = s.keeps {
                            params["keep_name_at"] = json!(keeps);
                        }
                    }
                }
                out.push(command("solid.split_body", params));
            }
            Step::Remove(r) => {
                out.push(command(
                    "solid.remove",
                    json!({ "bodies": r.bodies, "name": r.name }),
                ));
            }
            Step::Move(s) => {
                let mut params =
                    json!({ "bodies": s.bodies, "translate": s.translate, "name": s.name });
                if let Some((origin, axis, angle)) = &s.turn {
                    params["origin"] = json!(origin);
                    params["axis"] = json!(axis);
                    params["angle"] = json!(angle);
                }
                out.push(command("solid.move", params));
            }
            Step::DeleteFaces(s) => {
                let mut params = json!({ "faces": s.faces, "name": s.name });
                if let Some(body) = &s.body {
                    params["body"] = json!(body);
                }
                out.push(command("face.delete", params));
            }
            Step::Combine(s) => out.push(command(
                "solid.combine",
                json!({ "target": s.target, "tools": s.tools, "operation": s.does(),
                        "keep_tools": s.keep_tools, "name": s.name }),
            )),
            Step::Draft(s) => out.push(command(
                "solid.draft",
                json!({ "faces": s.faces, "body": s.body, "angle": s.angle,
                        "neutral": { "origin": s.origin, "normal": s.normal },
                        "pull": s.pull, "name": s.name }),
            )),
            Step::Sheet(s) => {
                out.push(rule(&s.rule));
                let mut params = object(json!({ "body": s.body, "rule": s.rule.name, "name": s.name }));
                if let Some(face) = s.face {
                    params.insert("face".into(), json!(vec3(face)));
                }
                out.push(command("sheet.recognize", Value::Object(params)));
            }
            Step::Flange(s) => {
                let mut params = object(json!({ "type": "edge", "edges": s.edges.iter().map(|&p| json!({ "point": vec3(p) })).collect::<Vec<_>>(),
                    "body": s.body, "height": s.height, "angle": s.angle, "radius": s.radius,
                    "position": s.position, "height_from": s.height_from, "name": s.name }));
                for (key, by) in ["start_setback", "end_setback"].iter().zip(s.setback) {
                    if by > 0.0 {
                        params.insert(key.to_string(), json!(format!("{} mm", autodesk_core::geom::num(by))));
                    }
                }
                if let Some(relief) = s.relief {
                    params.insert("bend_relief_shape".into(), json!(relief));
                }
                out.push(command("sheet.flange", Value::Object(params)));
            }
            Step::Contour(s) => {
                out.push(rule(&s.rule));
                let mut params = object(json!({ "type": "contour", "sketch": s.sketch, "curves": s.curves,
                    "distance": s.distance, "orientation": s.orientation, "name": s.name }));
                for (key, on) in [("reverse", s.reverse), ("symmetric", s.symmetric)] {
                    if on {
                        params.insert(key.into(), json!(true));
                    }
                }
                bodies(part, &s.name, &mut params);
                out.push(command("sheet.flange", Value::Object(params)));
            }
            Step::Unfold(s) => {
                let mut params = json!({ "body": s.body, "name": s.name });
                let mut called = "sheet.refold";
                if let Some(at) = s.fixed {
                    params["fixed"] = json!(vec3(at));
                    called = "sheet.unfold";
                }
                out.push(command(called, params));
            }
            Step::Fold(s) => {
                let mut params = object(json!({ "body": s.body, "angle": s.angle, "radius": s.radius,
                    "position": s.position, "stays": s.stays, "flip": s.flip, "name": s.name }));
                match &s.line {
                    Some((sketch, curve)) => {
                        params.insert("sketch".into(), json!(sketch));
                        params.insert("curve".into(), json!(curve));
                    }
                    None => {
                        params.insert("points".into(), json!(s.ends.map(vec3)));
                    }
                }
                out.push(command("sheet.fold", Value::Object(params)));
            }
            Step::CopyFaces(s) => out.push(command(
                "surface.offset",
                json!({ "faces": s.faces, "distance": "0", "body_name": s.name, "name": s.name }),
            )),
            Step::Rib(s) => {
                let mut params = object(json!({ "sketch": s.sketch, "curves": s.curves,
                                                "thickness": s.thickness, "name": s.name }));
                if s.normal {
                    params.insert("direction".into(), json!("normal"));
                }
                if s.extend {
                    params.insert("extend".into(), json!(true));
                }
                if let Some(draft) = &s.draft {
                    params.insert("draft".into(), json!(draft));
                }
                out.push(command("solid.rib", Value::Object(params)));
            }
            Step::Thicken(s) => {
                let operation = match s.operation {
                    Operation::New => "new",
                    Operation::Cut => "cut",
                    Operation::Join => "join",
                    Operation::Intersect => "intersect",
                };
                let mut params = object(json!({ "bodies": [s.faces], "thickness": s.thickness,
                                                "operation": operation, "name": s.name }));
                bodies(part, &s.name, &mut params);
                out.push(command("surface.thicken", Value::Object(params)));
            }
            Step::OffsetFaces(s) => out.push(command(
                "solid.offset_face",
                json!({ "faces": s.faces, "body": s.body, "distance": s.distance, "name": s.name }),
            )),
            Step::MoveFace(s) => {
                let mut params = json!({ "face": s.moved.face, "body": s.body,
                                         "translate": s.moved.translate, "name": s.name });
                if s.moved.angle != 0.0 {
                    params["origin"] = json!(s.moved.face);
                    params["axis"] = json!(s.moved.axis);
                    params["angle"] = json!(format!("{} rad", s.moved.angle));
                }
                out.push(command("solid.transform_face", params));
            }
            Step::Scale(s) => {
                let mut params =
                    json!({ "bodies": s.bodies, "origin": s.origin, "name": s.name });
                match &s.factors[..] {
                    [one] => params["factor"] = json!(one),
                    each => params["factors"] = json!(each),
                }
                out.push(command("solid.scale", params));
            }
            Step::Shell(s) => {
                let mut params = Map::new();
                params.insert("faces".into(), json!(s.faces));
                params.insert("thickness".into(), json!(s.thickness));
                if s.outside {
                    params.insert("direction".into(), json!("outside"));
                }
                params.insert("name".into(), json!(s.name));
                out.push(command("solid.shell", Value::Object(params)));
            }
            Step::Chamfer(c) => out.push(chamfer(c)),
            Step::Mirror(m) => {
                let plane = match &m.plane {
                    MirrorPlane::Origin(name) => json!(name),
                    MirrorPlane::Free { origin, normal } => {
                        json!({ "origin": origin, "normal": normal })
                    }
                };
                let mut params = json!({ "plane": plane, "name": m.name });
                match &m.solids {
                    None => params["features"] = json!(m.features),
                    Some(solids) => {
                        params["bodies"] = json!(solids.bodies);
                        if solids.join {
                            params["combine"] = json!(true);
                        }
                    }
                }
                if let Some(body) = part.bodies.get(&m.name).and_then(|b| b.makes.as_ref()) {
                    params["body_name"] = json!(body);
                }
                out.push(command("solid.mirror", params));
            }
            Step::Hole(h) => {
                let mut params = Map::new();
                match &h.points {
                    Some((sketch, ids)) => {
                        params.insert("sketch".into(), json!(sketch));
                        let one = part.steps.iter().find_map(|s| match s {
                            Step::Sketch(s) if &s.name == sketch => Some(merged_points(s)),
                            _ => None,
                        });
                        let ids: Vec<&String> = ids
                            .iter()
                            .map(|id| one.as_ref().and_then(|m| m.get(id)).unwrap_or(id))
                            .collect();
                        params.insert("points".into(), json!(ids));
                        if h.single {
                            params.insert("single".into(), json!(true));
                            params.insert("direction".into(), json!(h.direction));
                        } else if on_face.contains(&sketch.as_str()) {
                            // as a join: holes at several points of a sketch on a face are
                            // drilled into that face's body alone (a single hole is not)
                            params.insert("targets".into(), every_body());
                        }
                    }
                    None => {
                        params.insert("position".into(), json!(h.position));
                        params.insert("direction".into(), json!(h.direction));
                    }
                }
                params.insert("diameter".into(), json!(h.diameter));
                match &h.end {
                    HoleEnd::Through => {}
                    HoleEnd::Depth(d) => {
                        params.insert("depth".into(), json!(d));
                    }
                    HoleEnd::To(p) => {
                        params.insert("to".into(), json!(p));
                    }
                }
                for (key, value) in hole_form(h) {
                    params.insert(key.into(), json!(value));
                }
                if h.from_plane {
                    params.insert("measure_from".into(), json!("position"));
                }
                params.insert("name".into(), json!(h.name));
                bodies(part, &h.name, &mut params);
                out.push(command("solid.hole", Value::Object(params)));
            }
            Step::Pattern(p) => {
                let mut params = Map::new();
                match &p.solids {
                    None => {
                        params.insert("features".into(), json!(p.features));
                    }
                    Some(solids) => {
                        params.insert("bodies".into(), json!(solids.bodies));
                        if solids.join {
                            params.insert("join".into(), json!(true));
                        }
                    }
                }
                let id = match &p.kind {
                    PatternKind::Rectangular { first, second } => {
                        params.insert("dir1".into(), json!(first.direction));
                        params.insert("count1".into(), json!(first.count));
                        params.insert("spacing1".into(), json!(first.spacing));
                        if let Some(row) = second {
                            params.insert("dir2".into(), json!(row.direction));
                            params.insert("count2".into(), json!(row.count));
                            params.insert("spacing2".into(), json!(row.spacing));
                            if row.centred {
                                params.insert("alignment2".into(), json!("center"));
                            }
                        }
                        if first.centred {
                            params.insert("alignment".into(), json!("center"));
                        }
                        "solid.pattern.rectangular"
                    }
                    PatternKind::Path {
                        sketch,
                        path,
                        count,
                        spacing,
                        turned,
                    } => {
                        params.insert("path_sketch".into(), json!(sketch));
                        params.insert("path".into(), json!(path));
                        params.insert("count".into(), json!(count));
                        params.insert("spacing".into(), json!(spacing));
                        // without it SolidCraft looks for the original's place on the path
                        params.insert("start".into(), json!("0 mm"));
                        if *turned {
                            params.insert("orientation".into(), json!("path"));
                        }
                        "solid.pattern.path"
                    }
                    PatternKind::Circular {
                        origin,
                        direction,
                        count,
                        angle,
                        reversed,
                        centred,
                    } => {
                        params.insert("axis".into(), json!({ "origin": origin, "dir": direction }));
                        params.insert("count".into(), json!(count));
                        if let Some(a) = angle {
                            params.insert("angle".into(), json!(a));
                        }
                        if *reversed {
                            params.insert("reversed".into(), json!(true));
                        }
                        if *centred {
                            params.insert("alignment".into(), json!("center"));
                        }
                        "solid.pattern.circular"
                    }
                };
                if !p.skip.is_empty() {
                    let skip: Vec<u32> = p.skip.iter().map(|c| c.number).collect();
                    params.insert("skip".into(), json!(skip));
                }
                params.insert("name".into(), json!(p.name));
                out.push(command(id, Value::Object(params)));
            }
        }
    }
    out.extend(work_commands(part, &name));
    out
}

/// The part's own work planes, axes and points as construction geometry fixed where the
/// file has them, under the names the document gives them, and those the file hides hidden
/// (MAPPING.md "Work planes, axes and points"). The last commands of the script.
fn work_commands(part: &Part, name: &str) -> Vec<Value> {
    use crate::assembly_features::WorkGeometry as G;
    let point = |p: [f64; 3]| json!({ "type": "point", "p": p });
    let far = crate::assembly_design::AXIS_SECOND_POINT_MM;
    let along = |p: [f64; 3], d: [f64; 3]| point([p[0] + far * d[0], p[1] + far * d[1], p[2] + far * d[2]]);
    let mut out = Vec::new();
    let mut hidden = Vec::new();
    for (k, given) in crate::document::work_names(part, name) {
        let Ok(work) = &part.work.items[k].work else { continue };
        out.push(match work.geometry {
            G::Plane { origin, x_dir, y_dir } => command(
                "construct.plane.three_points",
                json!({ "a": point(origin), "b": along(origin, x_dir), "c": along(origin, y_dir), "name": given }),
            ),
            G::Axis { point: p, direction } => command(
                "construct.axis.two_points",
                json!({ "a": point(p), "b": along(p, direction), "name": given }),
            ),
            G::Point(p) => command(
                "construct.point",
                json!({ "refs": [point(p)], "with": { "name": given } }),
            ),
        });
        if !work.shown {
            hidden.push(given);
        }
    }
    if !hidden.is_empty() {
        out.push(command("browser.visibility", json!({ "visible": false, "items": hidden })));
    }
    out
}

/// The command that makes the chamfer.
pub fn chamfer(c: &Chamfer) -> Value {
    let mut params = Map::new();
    params.insert("edges".into(), json!(c.edges));
    params.insert("distance".into(), json!(c.distance));
    if let Some(d) = &c.distance2 {
        params.insert("distance2".into(), json!(d));
    }
    if let Some(a) = &c.angle {
        params.insert("angle".into(), json!(a));
    }
    if c.flip {
        params.insert("flip".into(), json!(true));
    }
    if !c.tangent_chain {
        params.insert("tangent_chain".into(), json!(false));
    }
    params.insert("name".into(), json!(c.name));
    command("solid.chamfer", Value::Object(params))
}

#[cfg(test)]
mod tests {
    use crate::model::{Part, Step};
    use serde_json::json;

    /// Copies on both sides of the original, and copies left out: in the command by their
    /// number, in the document by their steps along the directions.
    #[test]
    fn a_plane_that_leans_keeps_twelve_decimals() {
        let (at, up) = ([0.123_456_789_123_4, -1e-14, 0.0], [0.0, 0.999_999_999_9, 1e-11]);
        let p = super::frame(at, [0.615_661_475_326_4, 0.0, -0.788_010_753_606_7], up);
        assert_eq!(p["x_dir"], json!([0.615_661_475_326, 0.0, -0.788_010_753_607]));
        assert_eq!(p["y_dir"], json!([0.0, 1.0, 0.0]));
        assert_eq!(p["origin"], json!([0.123_456_789, 0.0, 0.0]));
    }

    #[test]
    fn a_pattern_on_both_sides_that_leaves_copies_out() {
        use crate::model::{LeftOut, Pattern, PatternKind, PatternRow, Step};
        let row = |x: f64, count: &str, centred| PatternRow {
            direction: [x, 1.0 - x, 0.0],
            count: count.into(),
            spacing: "d1".into(),
            centred,
        };
        let mut part = crate::document::tests::with_texts_and_3d_sketch();
        let kind = PatternKind::Rectangular {
            first: row(1.0, "4", false),
            second: Some(row(0.0, "3", true)),
        };
        let skip = vec![LeftOut { number: 5, steps: [1, 1] }];
        let name = "Pattern1".to_string();
        part.steps.push(Step::Pattern(Pattern { name, features: vec![], solids: None, kind, skip }));
        let script = super::write(&part, "plate");
        let made = script.iter().find(|c| c["command"] == "solid.pattern.rectangular");
        let params = &made.unwrap()["params"];
        assert_eq!(params["skip"], json!([5]));
        assert_eq!(params["alignment2"], json!("center"));
        assert!(params.get("alignment").is_none());
        let text = crate::document::write(&part, "plate").json.to_string();
        assert!(text.contains(r#""skip":[[[0,1,1]]]"#), "{text}");
        assert!(text.contains(r#""alignment2":"center""#));
    }

    /// A pattern of a whole solid names the body in place of features; its copies join it, or
    /// are bodies of their own.
    #[test]
    fn a_pattern_of_a_whole_solid_names_the_body() {
        use crate::model::{Pattern, PatternKind, PatternSolids, Step};
        for join in [true, false] {
            let mut part = crate::document::tests::with_texts_and_3d_sketch();
            part.steps.push(Step::Pattern(Pattern {
                name: "Pattern1".into(),
                features: vec![],
                solids: Some(PatternSolids { bodies: vec!["Solid1".into()], join }),
                kind: PatternKind::Circular {
                    origin: [0.0; 3],
                    direction: [0.0, 0.0, 1.0],
                    count: "3".into(),
                    angle: None,
                    reversed: false,
                    centred: false,
                },
                skip: vec![],
            }));
            let script = super::write(&part, "plate");
            let made = script.iter().find(|c| c["command"] == "solid.pattern.circular");
            let params = &made.unwrap()["params"];
            assert_eq!(params["bodies"], json!(["Solid1"]));
            assert!(params.get("features").is_none());
            assert_eq!(params.get("join"), join.then_some(&json!(true)));
            let text = crate::document::write(&part, "plate").json.to_string();
            assert!(text.contains(r#""bodies":["Solid1"]"#), "{text}");
            assert!(text.contains(r#""features":[]"#), "{text}");
            assert_eq!(text.contains(r#""join":true"#), join, "{text}");
        }
    }

    /// A mirror of a whole solid names the body: its image joins it, or is a body of its own
    /// with the name the part gives it.
    #[test]
    fn a_mirror_of_a_whole_solid_names_the_body() {
        use crate::model::{Mirror, MirrorPlane, PatternSolids, Step};
        for join in [true, false] {
            let mut part = crate::document::tests::with_texts_and_3d_sketch();
            part.steps.push(Step::Mirror(Mirror {
                name: "Mirror1".into(),
                features: vec![],
                solids: Some(PatternSolids { bodies: vec!["Solid1".into()], join }),
                plane: MirrorPlane::Origin("YZ"),
            }));
            if !join {
                let image = part.bodies.entry("Mirror1".into()).or_default();
                image.makes = Some("Solid1 (mirrored)".into());
            }
            let script = super::write(&part, "plate");
            let made = script.iter().find(|c| c["command"] == "solid.mirror");
            let params = &made.unwrap()["params"];
            assert_eq!(params["bodies"], json!(["Solid1"]));
            assert!(params.get("features").is_none());
            assert_eq!(params.get("combine"), join.then_some(&json!(true)));
            let name = json!("Solid1 (mirrored)");
            assert_eq!(params.get("body_name"), (!join).then_some(&name));
            let text = crate::document::write(&part, "plate").json.to_string();
            assert!(text.contains(r#""bodies":["Solid1"]"#), "{text}");
            assert_eq!(text.contains(r#""combine":true"#), join, "{text}");
            assert_eq!(text.contains(r#""body_names":["Solid1 (mirrored)"]"#), !join, "{text}");
        }
    }

    /// A text goes between quotes of a kind it does not hold; a formula that comes to a
    /// plain number says so; a 3D sketch is drawn curve by curve.
    #[test]
    fn text_parameters_and_a_3d_sketch_are_commands() {
        let part = crate::document::tests::with_texts_and_3d_sketch();
        let script = super::write(&part, "plate");
        let added = |name: &str| {
            let found = script
                .iter()
                .find(|c| c["command"] == "parameters.add" && c["params"]["name"] == name);
            found.unwrap()["params"].clone()
        };
        assert_eq!(added("JOBNUM"), json!({ "name": "JOBNUM", "expression": "\"F-6802\"", "unit": "text" }));
        assert_eq!(added("NOTE"), json!({ "name": "NOTE", "expression": "' 5\" pipe '", "unit": "text" }));
        assert_eq!(added("EMPTY"), json!({ "name": "EMPTY", "expression": "\"\"", "unit": "text" }));
        assert_eq!(added("half"), json!({ "name": "half", "expression": "3 / 2", "unit": "" }));
        let at = script.iter().position(|c| c["command"] == "sketch.create3d").unwrap();
        assert_eq!(
            script[at..],
            [
                json!({ "command": "sketch.create3d", "params": { "name": "LOGO" } }),
                json!({ "command": "sketch.line3d", "params": { "points": [[0.0, 0.0, 1.5], [10.0, 20.0, 30.0]] } }),
                json!({ "command": "sketch.point3d", "params": { "point": [1.0, 2.0, 3.0] } }),
                json!({ "command": "sketch.arc3d", "params": { "start": [8.0, 10.0, 5.0], "through": [10.0, 8.0, 5.0], "end": [12.0, 10.0, 5.0] } }),
                json!({ "command": "sketch.finish", "params": {} }),
            ]
        );
    }

    /// A body brought in whole is read from a file and ends in the part's component.
    #[test]
    fn a_body_brought_in_is_inserted_and_moved_to_the_part() {
        let mut part = crate::model::tests::sample();
        part.parameters.clear();
        part.steps = vec![crate::model::Step::Import(crate::model::Import {
            name: "Base1".into(),
            file: "imported/1.step".into(),
            step: "ISO-10303-21;".into(),
        })];
        assert!(part.import_only());
        assert_eq!(
            json!(super::write(&part, "p")),
            json!([
                { "command": "component.create", "params": { "name": "p" } },
                { "command": "file.insert_step", "params": { "path": "imported/1.step", "name": "Base1" } },
                { "command": "component.move_features", "params": { "features": ["Base1"], "component": 1 } },
                { "command": "component.delete", "params": { "component": "Base1" } },
            ])
        );
        // one of the part's own name, or of its name with white space at the ends
        let renamed = |inserted: &str| {
            json!([
                { "command": "file.insert_step", "params": { "path": "imported/1.step", "name": inserted } },
                { "command": "component.move_features", "params": { "features": [inserted], "component": 1 } },
                { "command": "component.delete", "params": { "component": inserted } },
                { "command": "timeline.rename", "params": { "feature": inserted, "name": "Base1" } },
            ])
        };
        assert_eq!(
            json!(super::write(&part, "Base1")[1..]),
            renamed("Base1 (import)")
        );
        assert_eq!(
            json!(super::write(&part, " Base1 ")[1..]),
            renamed("Base1 (import)")
        );
        assert_eq!(super::write(&part, " Base1 ")[0]["params"]["name"], "Base1");
    }

    /// The component commands read a name of digits as an id first (`component.delete
    /// {component: "1"}` deleted the part's component, id 1, in `Jack.ipt`; `3.ipt` moved its
    /// import into the import's own component, id 3): the part's component is named by its id,
    /// and an import whose name could be read as an id, has white space at its ends or is
    /// empty is brought in under another name and renamed back at the end.
    #[test]
    fn component_references_cannot_be_read_as_another_one() {
        let mut part = crate::model::tests::sample();
        part.parameters.clear();
        let import = |name: &str| {
            crate::model::Step::Import(crate::model::Import {
                name: name.into(),
                file: "imported/1.step".into(),
                step: "ISO-10303-21;".into(),
            })
        };
        part.steps = vec![import("1"), import("2 "), import("")];
        part.component = json!({ "part_number": "3" }).as_object().unwrap().clone();
        let script = super::write(&part, "3");
        assert_eq!(
            script[0],
            json!({ "command": "component.create", "params": { "name": "3" } })
        );
        assert_eq!(
            script[1],
            json!({ "command": "component.metadata.set", "params": { "component": 1, "part_number": "3" } })
        );
        let inserted: Vec<&str> = script
            .iter()
            .filter(|c| c["command"] == "file.insert_step")
            .map(|c| c["params"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(inserted, ["1 (import)", "2 (import)", "(import)"]);
        let renamed: Vec<(&str, &str)> = script
            .iter()
            .filter(|c| c["command"] == "timeline.rename")
            .map(|c| {
                (
                    c["params"]["feature"].as_str().unwrap(),
                    c["params"]["name"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            renamed,
            [("1 (import)", "1"), ("2 (import)", "2 "), ("(import)", "")]
        );
        assert!(script
            .iter()
            .filter(|c| c["command"] == "component.move_features")
            .all(|c| c["params"]["component"] == 1));
        // a stand-in name taken by another feature or by the part takes one more suffix
        part.steps = vec![import("7"), import("7 (import)")];
        let inserted: Vec<String> = super::write(&part, "x")
            .iter()
            .filter(|c| c["command"] == "file.insert_step")
            .map(|c| c["params"]["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(inserted, ["7 (import) (import)", "7 (import)"]);
    }

    #[test]
    fn a_merged_point_is_named_by_the_curve_made_first() {
        use crate::model::{Constraint, Item, Place, Sketch, Step};
        let line = |id: &str, to: [f64; 2]| Item::Line {
            id: id.into(),
            a: Place::At([0.0, 0.0]),
            b: Place::At(to),
            ends: [[0.0, 0.0], to],
            construction: true,
        };
        let circle = |id: &str, at: [f64; 2]| Item::Circle {
            id: id.into(),
            center: Place::At(at),
            center_at: at,
            radius: 1.0,
            construction: false,
        };
        let join = |a: &str, b: &str| {
            Item::Constraint(Constraint::Coincident {
                a: a.into(),
                b: b.into(),
            })
        };
        let part = crate::model::tests::sample();
        let Some(Step::Sketch(first)) = part.steps.first().cloned() else {
            unreachable!()
        };
        let sketch = Sketch {
            name: "S".into(),
            items: vec![
                circle("c1", [5.0, 0.0]),
                line("l1", [5.0, 0.0]),
                line("l2", [0.0, 7.0]),
                circle("c2", [0.0, 7.0]),
                Item::Point {
                    id: "q9".into(),
                    at: [0.0, 7.0],
                },
                join("l1.end", "c1.center"),
                join("c2.center", "l2.end"),
                join("q9", "c2.center"),
            ],
            ..first
        };
        let stays = super::merged_points(&sketch);
        assert_eq!(stays.get("l1.end").map(String::as_str), Some("c1.center"));
        assert_eq!(stays.get("c2.center").map(String::as_str), Some("l2.end"));
        // a point of its own is held by a constraint and stays
        assert_eq!(stays.len(), 2);
    }

    #[test]
    fn writes_the_commands_of_a_small_part() {
        let script = super::write(&crate::model::tests::sample(), "p");
        let names: Vec<&str> = script
            .iter()
            .map(|c| c["command"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "parameters.add",
                "parameters.add",
                "parameters.add",
                "parameters.add",
                "component.create",
                "sketch.create",
                "sketch.line",
                "sketch.line",
                "sketch.line",
                "sketch.line",
                "sketch.arc.center_point",
                "sketch.constraint.horizontal_vertical",
                "sketch.constraint.tangent",
                "sketch.dimension",
                "sketch.finish",
                "solid.extrude",
                "solid.fillet",
            ]
        );
        // a plain number says so; a length does not need to
        assert_eq!(
            script[0]["params"],
            json!({ "name": "width", "expression": "40 mm" })
        );
        assert_eq!(
            script[3]["params"],
            json!({ "name": "count", "expression": "3", "unit": "" })
        );
        // the part as one component, after the parameters
        assert_eq!(script[4]["params"], json!({ "name": "p" }));
        assert_eq!(
            script[5]["params"],
            json!({ "name": "Sketch1", "plane": "XY" })
        );
        // a corner another line made is named, not placed again
        assert_eq!(
            script[7]["params"],
            json!({ "points": ["l1.end", [40.0, 15.0]], "connect": false })
        );
        assert_eq!(
            script[10]["params"],
            json!({ "center": [35.0, 15.0], "start": "l2.end", "end": "l3.start", "connect": false })
        );
        assert_eq!(
            script[13]["params"],
            json!({ "entities": ["l1.start", "l1.end"], "value": "width", "if_redundant": "driven", "type": "horizontal" })
        );
        assert_eq!(
            script[15]["params"],
            json!({ "sketch": "Sketch1", "profiles": [{ "point": [20.0, 10.0] }], "exact_regions": true, "name": "Extrusion1", "operation": "new", "distance": "depth" })
        );
        assert_eq!(
            script[16]["params"],
            json!({ "edges": [[0.0, 0.0, 2.5]], "radius": "thick", "name": "Fillet1", "turn": "mitre", "overflow": "keep_edges" })
        );
    }

    #[test]
    fn writes_curves_projected_from_edges_and_stand_ins() {
        use crate::model::{Sketch, SketchPlane, Step};
        let mut part = crate::model::tests::sample();
        let frame = match &part.steps[0] {
            Step::Sketch(s) => s.frame,
            _ => unreachable!(),
        };
        part.steps.clear();
        part.parameters.clear();
        part.steps.push(Step::Sketch(Sketch {
            name: "Sketch2".into(),
            plane: SketchPlane::Free,
            frame,
            items: crate::document::tests::projected_from_edges(),
            wires: Vec::new(),
            shown: None,
        }));
        let script = super::write(&part, "p");
        assert_eq!(
            script[2..6],
            [
                json!({ "command": "sketch.project", "params": { "refs": [{ "edge": [37.0, 27.0, 10.0] }], "construction": true } }),
                json!({ "command": "sketch.line", "params": { "points": [[0.0, 5.0], [40.0, 5.0]], "connect": false, "construction": true } }),
                json!({ "command": "sketch.constraint.fix", "params": { "entities": ["l1"], "fixed": true } }),
                json!({ "command": "sketch.project", "params": { "refs": [{ "edge": [20.0, 15.0, 10.0], "body": "Solid2" }] } }),
            ]
        );
    }

    #[test]
    fn writes_a_revolve() {
        use crate::model::tests::revolved;
        use crate::model::{Direction, RevolveAxis};
        let last = |part| super::write(&part, "p").pop().unwrap();
        // a full turn about a sketch line has no angle
        let full = last(revolved(
            RevolveAxis::SketchLine("l5".into()),
            None,
            Direction::Positive,
        ));
        assert_eq!(full["command"], "solid.revolve");
        assert_eq!(
            full["params"],
            json!({ "sketch": "Sketch1", "profiles": [{ "point": [5.0, 2.0] }], "exact_regions": true, "name": "Revolution1",
                    "operation": "new", "axis": "l5" })
        );
        // against the sketch normal: a negative angle
        let back = last(revolved(
            RevolveAxis::World("Z"),
            Some("d3"),
            Direction::Negative,
        ));
        assert_eq!(back["params"]["axis"], "Z");
        assert_eq!(back["params"]["angle"], "-d3");
        assert!(back["params"].get("direction").is_none());
        let both = last(revolved(
            RevolveAxis::Free {
                origin: [1.0, 2.0, 0.0],
                direction: [0.0, 1.0, 0.0],
            },
            Some("d3"),
            Direction::Symmetric,
        ));
        assert_eq!(
            both["params"]["axis"],
            json!({ "origin": [1.0, 2.0, 0.0], "dir": [0.0, 1.0, 0.0] })
        );
        assert_eq!(both["params"]["angle"], "d3");
        assert_eq!(both["params"]["direction"], "symmetric");
    }

    #[test]
    fn writes_a_fillet_of_the_picked_edges_only() {
        use crate::model::{Fillet, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Fillet(Fillet {
            name: "Fillet2".into(),
            edges: vec![[1.0, 2.0, 3.0]],
            radius: "d5".into(),
            tangent_chain: false,
            feature: Some(7),
        }));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.fillet");
        assert_eq!(
            last["params"],
            json!({ "edges": [[1.0, 2.0, 3.0]], "radius": "d5", "name": "Fillet2", "turn": "mitre",
                "overflow": "keep_edges", "tangent_chain": false })
        );
    }

    #[test]
    fn writes_a_chamfer() {
        use crate::model::{Chamfer, Step};
        let mut part = crate::model::tests::sample();
        let mut chamfer = Chamfer {
            name: "Chamfer1".into(),
            edges: vec![[1.0, 2.0, 3.0]],
            distance: "d5".into(),
            distance2: None,
            angle: None,
            flip: false,
            tangent_chain: true,
            unsure: None,
        };
        part.steps.push(Step::Chamfer(chamfer.clone()));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.chamfer");
        assert_eq!(
            last["params"],
            json!({ "edges": [[1.0, 2.0, 3.0]], "distance": "d5", "name": "Chamfer1" })
        );
        chamfer.angle = Some("d7".into());
        chamfer.flip = true;
        chamfer.tangent_chain = false;
        part.steps.push(Step::Chamfer(chamfer));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "edges": [[1.0, 2.0, 3.0]], "distance": "d5", "angle": "d7", "flip": true,
                    "tangent_chain": false, "name": "Chamfer1" })
        );
    }

    #[test]
    fn writes_a_sheet_that_keeps_its_inner_length() {
        let mut part = crate::model::tests::folded();
        let rule = |part: &Part| {
            let steps = super::write(part, "p");
            steps.iter().find(|c| c["command"] == "sheet.manage_rules").unwrap()["params"].clone()
        };
        assert!(rule(&part).get("k_factor").is_none());
        let sheet = part.steps.iter_mut().find_map(|s| match s {
            Step::Sheet(sheet) => Some(sheet),
            _ => None,
        });
        let sheet = sheet.unwrap();
        assert_eq!(sheet.rule.written()["k_factor"], "0.44");
        sheet.rule.k_factor = Some("0");
        assert_eq!(sheet.rule.written()["k_factor"], "0");
        assert_eq!(rule(&part)["k_factor"], "0");
    }

    #[test]
    fn writes_a_contour_flange() {
        let steps = super::write(&crate::model::tests::contoured(), "p");
        let [.., rule, flange] = &steps[..] else { panic!() };
        assert_eq!(rule["params"]["thickness"], "Thickness");
        assert_eq!(
            (&flange["command"], &flange["params"]),
            (
                &json!("sheet.flange"),
                &json!({ "type": "contour", "sketch": "Sketch1", "curves": ["l1", "l2"],
                         "distance": "d7", "orientation": "side2", "reverse": true, "name": "Plate1" })
            )
        );
    }

    #[test]
    fn writes_a_fold() {
        let mut part = crate::model::tests::folded();
        let params = |part: &Part| super::write(part, "p").last().unwrap()["params"].clone();
        let common = json!({ "body": "Solid1", "angle": "d8", "radius": "d9", "position": "centerline",
                             "stays": "right", "flip": true, "name": "Fold1" });
        let mut drawn = common.clone();
        drawn["sketch"] = json!("Sketch1");
        drawn["curve"] = json!("l1");
        assert_eq!(params(&part), drawn);
        let Some(Step::Fold(fold)) = part.steps.last_mut() else {
            panic!("a fold")
        };
        fold.line = None;
        let mut free = common;
        free["points"] = json!([[1.0, 2.0, 3.0], [1.0, 9.0, 3.0]]);
        assert_eq!(params(&part), free);
    }

    #[test]
    fn writes_the_steps_of_a_cut_across_a_bend() {
        let steps = super::write(&crate::model::tests::unfolded(), "p");
        let [.., unfold, refold] = &steps[..] else {
            panic!("two commands")
        };
        let flat = json!({ "body": "Solid1", "name": "Cut1_unfold", "fixed": [1.0, 2.0, 3.0] });
        assert_eq!(unfold, &json!({ "command": "sheet.unfold", "params": flat }));
        let back = json!({ "body": "Solid1", "name": "Cut1_refold" });
        assert_eq!(refold, &json!({ "command": "sheet.refold", "params": back }));
    }

    #[test]
    fn writes_a_flange() {
        let part = crate::model::tests::flanged();
        let steps = super::write(&part, "p");
        let [.., rule, sheet, flange] = &steps[..] else {
            panic!("three commands")
        };
        assert_eq!(rule["command"], "sheet.manage_rules");
        assert_eq!(
            rule["params"],
            json!({ "name": "Solid1", "thickness": "Thickness", "bend_radius": "d9",
                    "corner_relief_shape": "tear", "active": true })
        );
        assert_eq!(sheet["command"], "sheet.recognize");
        assert_eq!(sheet["params"]["body"], "Solid1");
        assert_eq!(flange["command"], "sheet.flange");
        assert_eq!(
            flange["params"],
            json!({ "type": "edge", "edges": [{ "point": [1.0, 2.0, 3.0] }], "body": "Solid1",
                    "height": "d7", "angle": "d8", "radius": "d9", "position": "inside",
                    "height_from": "outer", "end_setback": "2.5 mm", "bend_relief_shape": "obround", "name": "Plate2" })
        );
    }

    #[test]
    fn writes_a_coil() {
        let write = |size, reversed, left| {
            let part = crate::model::tests::coiled(size, reversed, left);
            super::write(&part, "p").pop().unwrap()
        };
        let last = write([None, Some("h"), Some("t")], false, false);
        assert_eq!(last["command"], "solid.coil");
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch1", "profiles": [{ "point": [5.0, 2.0] }], "name": "Coil1", "operation": "new",
                    "axis": { "type": "sketch_line", "curve": "l1" }, "height": "h", "turns": "t" })
        );
        let last = write([Some("p"), None, Some("t")], true, true);
        assert_eq!(last["params"]["pitch"], "p");
        assert_eq!(last["params"]["height"], json!(null));
        assert_eq!(last["params"]["reversed"], true);
        assert_eq!(last["params"]["clockwise"], true);
    }

    #[test]
    fn writes_a_sweep() {
        use crate::model::{Operation, Step, Sweep};
        let mut part = crate::model::tests::sample();
        let sweep = Sweep {
            name: "Sweep1".into(),
            sketch: "Sketch7".into(),
            profiles: vec![[0.0, 710.0]],
            operation: Operation::Join,
            path_sketch: "Sketch6".into(),
            path: vec!["l3".into(), "a3".into()],
            upright: None,
        };
        let turned = Sweep { upright: Some([0.0, 0.0, 1.0]), ..sweep.clone() };
        part.steps.push(Step::Sweep(turned));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["params"]["orientation"], json!([0.0, 0.0, 1.0]));
        part.steps.pop();
        part.steps.push(Step::Sweep(sweep));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.sweep");
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch7", "profiles": [{ "point": [0.0, 710.0] }], "exact_regions": true,
                    "path_sketch": "Sketch6", "path": ["l3", "a3"], "name": "Sweep1", "operation": "join" })
        );
    }

    #[test]
    fn writes_a_loft() {
        use crate::model::{Loft, LoftSection, Operation, Step};
        let mut part = crate::model::tests::sample();
        let section = |sketch: &str, at: [f64; 2]| LoftSection {
            sketch: sketch.into(),
            profiles: vec![at],
        };
        part.steps.push(Step::Loft(Loft {
            name: "Loft1".into(),
            sections: vec![
                section("Sketch2", [0.0, 1.5]),
                section("Sketch3", [2.0, 0.0]),
            ],
            operation: Operation::Cut,
        }));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.loft");
        assert_eq!(
            last["params"],
            json!({ "sections": [{ "sketch": "Sketch2", "profiles": [{ "point": [0.0, 1.5] }] },
                                 { "sketch": "Sketch3", "profiles": [{ "point": [2.0, 0.0] }] }],
                    "name": "Loft1", "operation": "cut" })
        );
    }

    #[test]
    fn writes_an_extrude_with_two_sides() {
        use crate::model::{Direction, Extrude, Operation, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: "axle".into(),
            sketch: "Sketch1".into(),
            profiles: vec![[1.0, 2.0]],
            operation: Operation::Join,
            direction: Direction::Negative,
            distance: Some("d7".into()),
            distance2: Some("d8".into()),
            to: None,
            from: None,
            taper: None,
        }));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch1", "profiles": [{ "point": [1.0, 2.0] }], "exact_regions": true,
                    "name": "axle", "operation": "join", "direction": "negative",
                    "distance": "d7", "distance2": "d8" })
        );
    }

    /// A join from a sketch on a face names every body, as the document's feature means it.
    #[test]
    fn a_join_from_a_sketch_on_a_face_joins_every_body_it_reaches() {
        use crate::model::{
            Direction, Extrude, Hole, HoleEnd, HoleForm, Operation, Sketch, SketchPlane, Step,
        };
        let mut part = crate::model::tests::sample();
        let frame = match &part.steps[0] {
            Step::Sketch(s) => s.frame,
            _ => unreachable!(),
        };
        part.steps.push(Step::Sketch(Sketch {
            name: "Sketch2".into(),
            plane: SketchPlane::Face([1.0, 2.0, 3.0]),
            frame,
            items: Vec::new(),
            wires: Vec::new(),
            shown: None,
        }));
        let extrude = |sketch: &str, operation| {
            Step::Extrude(Extrude {
                extend: false,
                tilted: Default::default(),
                name: "boss".into(),
                sketch: sketch.into(),
                profiles: vec![[1.0, 2.0]],
                operation,
                direction: Direction::Positive,
                distance: Some("d7".into()),
                distance2: None,
                to: None,
                from: None,
                taper: None,
            })
        };
        let last = |part: &crate::model::Part| super::write(part, "p").pop().unwrap();
        part.steps.push(extrude("Sketch2", Operation::Join));
        assert_eq!(last(&part)["params"]["targets"], json!(["*"]));
        // in a part of several bodies the file's own bodies come first
        part.bodies.insert(
            "boss".into(),
            crate::model::StepBodies {
                makes: None,
                works_on: vec!["Solid2".into()],
            },
        );
        assert_eq!(last(&part)["params"]["targets"], json!(["Solid2"]));
        part.bodies.insert(
            "boss".into(),
            crate::model::StepBodies {
                makes: Some("Solid3".into()),
                works_on: Vec::new(),
            },
        );
        assert_eq!(last(&part)["params"]["body_name"], json!("Solid3"));
        assert_eq!(last(&part)["params"]["targets"], json!(["*"]));
        part.bodies.clear();
        // not a cut, and not a join from a sketch on a plane
        // through all, SolidCraft finds no body called "*" to measure
        let mut through = extrude("Sketch2", Operation::Join);
        if let Step::Extrude(e) = &mut through {
            e.distance = None;
        }
        part.steps.push(through);
        assert_eq!(last(&part)["params"]["through_all"], json!(true));
        assert!(last(&part)["params"].get("targets").is_none());
        part.steps.push(extrude("Sketch2", Operation::Cut));
        assert!(last(&part)["params"].get("targets").is_none());
        part.steps.push(extrude("Sketch1", Operation::Join));
        assert!(last(&part)["params"].get("targets").is_none());
        // holes at several points of the sketch on the face, but not a single hole
        let mut hole = Hole {
            name: "Hole1".into(),
            points: Some(("Sketch2".into(), vec!["q7".into(), "q8".into()])),
            single: false,
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            diameter: "d5".into(),
            end: HoleEnd::Through,
            tip_angle: None,
            form: HoleForm::Plain,
            from_plane: false,
        };
        part.steps.push(Step::Hole(hole.clone()));
        assert_eq!(last(&part)["params"]["targets"], json!(["*"]));
        hole.single = true;
        part.steps.push(Step::Hole(hole));
        assert!(last(&part)["params"].get("targets").is_none());
    }

    #[test]
    fn writes_an_extrude_a_distance_from_a_plane() {
        use crate::model::{Direction, Extrude, Operation, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Extrude(Extrude {
            extend: false,
            tilted: Default::default(),
            name: "rib".into(),
            sketch: "Sketch1".into(),
            profiles: vec![[1.0, 2.0]],
            operation: Operation::Cut,
            direction: Direction::Positive,
            distance: Some("d7".into()),
            distance2: None,
            to: None,
            from: Some([90.0, 2.0, -20.0]),
            taper: None,
        }));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch1", "profiles": [{ "point": [1.0, 2.0] }], "exact_regions": true,
                    "name": "rib", "operation": "cut", "distance": "d7", "from": [90.0, 2.0, -20.0] })
        );
    }

    #[test]
    fn writes_a_draft() {
        use crate::model::{Draft, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Draft(Draft {
            name: "FaceDraft1".into(),
            body: "Solid1".into(),
            faces: vec![[1.0, 2.0, 3.0]],
            angle: "d5".into(),
            origin: [0.0, 0.0, 5.0],
            normal: [0.0, 0.0, 1.0],
            pull: [0.0, 0.0, 1.0],
        }));
        assert_eq!(
            super::write(&part, "p").last(),
            Some(&json!({ "command": "solid.draft", "params": {
                "faces": [[1.0, 2.0, 3.0]], "body": "Solid1", "angle": "d5",
                "neutral": { "origin": [0.0, 0.0, 5.0], "normal": [0.0, 0.0, 1.0] },
                "pull": [0.0, 0.0, 1.0], "name": "FaceDraft1" } }))
        );
    }

    #[test]
    fn writes_a_combine() {
        use crate::model::{Combine, Operation, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Combine(Combine {
            name: "Combine1".into(),
            target: "Solid1".into(),
            tools: vec!["Solid2".into(), "Solid3".into()],
            operation: Operation::Join,
            keep_tools: false,
        }));
        assert_eq!(
            super::write(&part, "p").last(),
            Some(&json!({ "command": "solid.combine", "params": {
                "target": "Solid1", "tools": ["Solid2", "Solid3"], "operation": "join",
                "keep_tools": false, "name": "Combine1" } }))
        );
    }

    /// The copy of the faces is the body the thicken names (MAPPING.md "Thicken").
    #[test]
    fn writes_a_rib() {
        let mut part = crate::model::tests::sample();
        part.steps.push(crate::model::Step::Rib(crate::model::Rib {
            name: "Rib1".into(),
            sketch: "Sketch1".into(),
            curves: vec!["l1".into(), "a2".into()],
            thickness: "d9".into(),
            normal: true,
            extend: true,
            draft: Some("d10".into()),
        }));
        assert_eq!(part.steps.last().unwrap().needs(), ["Sketch1"]);
        assert_eq!(
            super::write(&part, "p").pop().unwrap(),
            json!({ "command": "solid.rib", "params": { "sketch": "Sketch1", "curves": ["l1", "a2"],
                    "thickness": "d9", "name": "Rib1", "direction": "normal", "extend": true,
                    "draft": "d10" } })
        );
    }

    #[test]
    fn writes_a_thicken() {
        use crate::model::{Operation, Step};
        let mut part = crate::model::tests::sample();
        for step in [
            Step::CopyFaces(crate::model::CopyFaces {
                name: "Thicken1_faces".into(),
                faces: vec![[1.0, 2.0, 3.0]],
            }),
            Step::Thicken(crate::model::Thicken {
                name: "Thicken1".into(),
                faces: "Thicken1_faces".into(),
                thickness: "-(d9)".into(),
                operation: Operation::Cut,
            }),
        ] {
            part.steps.push(step);
        }
        assert_eq!(part.steps.last().unwrap().needs(), ["Thicken1_faces"]);
        part.bodies.insert(
            "Thicken1".into(),
            crate::model::StepBodies {
                makes: None,
                works_on: vec!["Solid1".into()],
            },
        );
        let mut commands = super::write(&part, "p");
        let (thicken, copy) = (commands.pop().unwrap(), commands.pop().unwrap());
        assert_eq!(
            copy,
            json!({ "command": "surface.offset", "params": { "faces": [[1.0, 2.0, 3.0]],
                    "distance": "0", "body_name": "Thicken1_faces", "name": "Thicken1_faces" } })
        );
        assert_eq!(
            thicken,
            json!({ "command": "surface.thicken", "params": { "bodies": ["Thicken1_faces"],
                    "thickness": "-(d9)", "operation": "cut", "name": "Thicken1",
                    "targets": ["Solid1"] } })
        );
    }

    #[test]
    fn writes_offset_faces() {
        use crate::model::{OffsetFaces, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::OffsetFaces(OffsetFaces {
            name: "Size1".into(),
            body: "Solid1".into(),
            faces: vec![[1.0, 2.0, 3.0]],
            distance: "d17".into(),
        }));
        assert_eq!(
            super::write(&part, "p").last(),
            Some(&json!({ "command": "solid.offset_face", "params": {
                "faces": [[1.0, 2.0, 3.0]], "body": "Solid1", "distance": "d17",
                "name": "Size1" } }))
        );
    }

    #[test]
    fn writes_moved_faces() {
        use crate::model::{MoveFace, Step};
        use crate::moved::FaceMotion;
        let mut part = crate::model::tests::sample();
        let moved = |angle: f64, translate: [f64; 3]| FaceMotion {
            face: [1.0, 2.0, 3.0],
            axis: [0.0, 0.0, 1.0],
            angle,
            translate,
        };
        for (name, moved, translate) in [
            ("Move1", moved(0.0, [0.0, 0.0, -2.0]), ["0 mm", "0 mm", "-d3"]),
            ("Rotate1", moved(0.5, [0.0, 0.0, 0.0]), ["0 mm", "0 mm", "0 mm"]),
        ] {
            part.steps.push(Step::MoveFace(MoveFace {
                name: name.into(),
                body: "Solid1".into(),
                moved,
                translate: translate.map(String::from),
            }));
        }
        let commands = super::write(&part, "p");
        assert_eq!(
            commands[commands.len() - 2..],
            [
                json!({ "command": "solid.transform_face", "params": {
                        "face": [1.0, 2.0, 3.0], "body": "Solid1",
                        "translate": [0.0, 0.0, -2.0], "name": "Move1" } }),
                json!({ "command": "solid.transform_face", "params": {
                        "face": [1.0, 2.0, 3.0], "body": "Solid1",
                        "translate": [0.0, 0.0, 0.0], "name": "Rotate1",
                        "origin": [1.0, 2.0, 3.0], "axis": [0.0, 0.0, 1.0],
                        "angle": "0.5 rad" } }),
            ]
        );
    }

    #[test]
    fn writes_moves_and_scales_of_bodies() {
        use crate::model::{DeleteFaces, Move, Scale, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Move(Move {
            name: "Move Body1".into(),
            bodies: vec!["Solid1".into()],
            turn: None,
            translate: ["d1".into(), "-d2".into(), "0 mm".into()],
        }));
        part.steps.push(Step::Move(Move {
            name: "Move Body2".into(),
            bodies: vec!["Solid1".into()],
            turn: Some(([-10.0, 0.0, 0.5], [0.0, 1.0, 0.0], "d4".into())),
            translate: ["0 mm".into(), "0 mm".into(), "0 mm".into()],
        }));
        for (name, factors) in [("Scale1", vec!["d5"]), ("Scale2", vec!["1", "d6", "d7"])] {
            part.steps.push(Step::Scale(Scale {
                name: name.into(),
                bodies: vec!["Solid1".into()],
                origin: [0.0, 0.0, -2.0],
                factors: factors.into_iter().map(String::from).collect(),
            }));
        }
        for (name, body) in [("Delete Face1", None), ("Delete Face2", Some("Solid1"))] {
            part.steps.push(Step::DeleteFaces(DeleteFaces {
                name: name.into(),
                faces: vec![[1.0, 2.0, 3.0]],
                body: body.map(String::from),
            }));
        }
        let commands = super::write(&part, "p");
        let last: Vec<_> = commands[commands.len() - 6..].iter().collect();
        assert_eq!(
            last,
            [
                &json!({ "command": "solid.move", "params": { "bodies": ["Solid1"],
                         "translate": ["d1", "-d2", "0 mm"], "name": "Move Body1" } }),
                &json!({ "command": "solid.move", "params": { "bodies": ["Solid1"],
                         "translate": ["0 mm", "0 mm", "0 mm"], "origin": [-10.0, 0.0, 0.5],
                         "axis": [0.0, 1.0, 0.0], "angle": "d4", "name": "Move Body2" } }),
                &json!({ "command": "solid.scale", "params": { "bodies": ["Solid1"],
                         "origin": [0.0, 0.0, -2.0], "factor": "d5", "name": "Scale1" } }),
                &json!({ "command": "solid.scale", "params": { "bodies": ["Solid1"],
                         "origin": [0.0, 0.0, -2.0], "factors": ["1", "d6", "d7"],
                         "name": "Scale2" } }),
                &json!({ "command": "face.delete", "params": { "faces": [[1.0, 2.0, 3.0]],
                         "name": "Delete Face1" } }),
                &json!({ "command": "face.delete", "params": { "faces": [[1.0, 2.0, 3.0]],
                         "name": "Delete Face2", "body": "Solid1" } }),
            ]
        );
    }

    #[test]
    fn writes_a_split_that_trims() {
        use crate::model::{Remove, Split, Step};
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Split(Split {
            name: "Split1".into(),
            body: "Solid1".into(),
            origin: [0.0, 0.0, 5.0],
            normal: [0.0, 0.0, -1.0],
            piece: "Split1 (removed)".into(),
            along: None,
            keeps: Some([1.0, 2.0, 0.0]),
        }));
        part.steps.push(Step::Remove(Remove {
            name: "Split1_2".into(),
            bodies: vec!["Split1 (removed)".into()],
            split: "Split1".into(),
        }));
        // the remove is built from the split: left out with it
        assert_eq!(part.steps.last().unwrap().needs(), ["Split1"]);
        let mut commands = super::write(&part, "p");
        let (remove, split) = (commands.pop().unwrap(), commands.pop().unwrap());
        // the piece on the side the normal points to keeps the body's name, by a corner of
        // it (a command's split gives the name to the largest piece); the other one gets the
        // name the remove takes
        assert_eq!(
            split,
            json!({ "command": "solid.split_body", "params": { "body": "Solid1",
                    "plane": { "origin": [0.0, 0.0, 5.0], "normal": [0.0, 0.0, -1.0] },
                    "keep_name_at": [1.0, 2.0, 0.0],
                    "body_name": "Split1 (removed)", "name": "Split1" } })
        );
        assert_eq!(
            remove,
            json!({ "command": "solid.remove", "params": { "bodies": ["Split1 (removed)"], "name": "Split1_2" } })
        );
    }

    #[test]
    fn writes_a_shell() {
        use crate::model::{Shell, Step};
        let mut part = crate::model::tests::sample();
        let mut shell = Shell {
            name: "Shell1".into(),
            faces: vec![[1.0, 2.0, 3.0], [1.0, 2.0, 0.0]],
            thickness: "d5".into(),
            outside: false,
        };
        part.steps.push(Step::Shell(shell.clone()));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.shell");
        assert_eq!(
            last["params"],
            json!({ "faces": [[1.0, 2.0, 3.0], [1.0, 2.0, 0.0]], "thickness": "d5", "name": "Shell1" })
        );
        // a closed hollow with the wall on the outside
        shell.faces.clear();
        shell.outside = true;
        part.steps.push(Step::Shell(shell));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "faces": [], "thickness": "d5", "direction": "outside", "name": "Shell1" })
        );
    }

    #[test]
    fn writes_holes() {
        use crate::model::{Hole, HoleEnd, HoleForm, Step};
        let mut part = crate::model::tests::sample();
        let mut hole = Hole {
            name: "Hole1".into(),
            points: Some(("Sketch2".into(), vec!["q7".into()])),
            single: true,
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            diameter: "d5".into(),
            end: HoleEnd::Depth("d6".into()),
            tip_angle: Some("d7".into()),
            form: HoleForm::Plain,
            from_plane: false,
        };
        part.steps.push(Step::Hole(hole.clone()));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["command"], "solid.hole");
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch2", "points": ["q7"], "single": true,
                    "direction": [0.0, 0.0, -1.0], "diameter": "d5", "depth": "d6",
                    "type": "drilled", "tip_angle": "d7", "name": "Hole1" })
        );
        // several centres: no direction, SolidCraft drills into the material
        hole.points = Some(("Sketch2".into(), vec!["q7".into(), "q8".into()]));
        hole.single = false;
        hole.end = HoleEnd::Through;
        hole.tip_angle = None;
        hole.form = HoleForm::Countersink {
            diameter: "d8".into(),
            angle: "d9".into(),
        };
        part.steps.push(Step::Hole(hole.clone()));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "sketch": "Sketch2", "points": ["q7", "q8"], "diameter": "d5",
                    "type": "countersink", "cs_diameter": "d8", "cs_angle": "d9", "name": "Hole1" })
        );
        // no sketch: a fixed position, here ending at a plane
        hole.points = None;
        hole.end = HoleEnd::To([1.0, 2.0, -4.0]);
        hole.form = HoleForm::Plain;
        part.steps.push(Step::Hole(hole.clone()));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(
            last["params"],
            json!({ "position": [1.0, 2.0, 3.0], "direction": [0.0, 0.0, -1.0], "diameter": "d5",
                    "to": [1.0, 2.0, -4.0], "type": "simple", "name": "Hole1" })
        );
        // its depths from the plane of the centres, not from the face it enters by
        hole.from_plane = true;
        part.steps.push(Step::Hole(hole));
        let last = super::write(&part, "p").pop().unwrap();
        assert_eq!(last["params"]["measure_from"], "position");
    }

    /// `Hole2` of the fixture: one centre (the centre of an arc of `Sketch9`), through all,
    /// against the sketch normal.
    #[test]
    fn the_hole_of_the_bar_fixture() {
        let path = format!(
            "{}/../../tests/fixtures/bar.ipt",
            env!("CARGO_MANIFEST_DIR")
        );
        let part = crate::import(&std::fs::read(path).unwrap(), None).unwrap();
        assert_eq!(part.counts.hole, 1);
        let script = super::write(&part, "p");
        let holes: Vec<_> = script
            .iter()
            .filter(|c| c["command"] == "solid.hole")
            .collect();
        assert_eq!(holes.len(), 1);
        assert_eq!(
            holes[0]["params"],
            json!({ "sketch": "Sketch9", "points": ["a2.center"], "single": true,
                    "direction": [0.0, 0.0, -1.0], "diameter": "d209", "type": "simple",
                    "name": "Hole2" })
        );
    }

    /// The work planes, axes and points are the script's last commands, under the names the
    /// document gives them, and one command hides those the file hides.
    #[test]
    fn work_geometry_is_constructed_last() {
        let part = crate::document::tests::with_work();
        let plain = super::write(&crate::model::tests::sample(), "plate");
        let script = super::write(&part, "plate");
        assert_eq!(script[..plain.len()], plain[..]);
        let taken = part.steps[0].name().to_string();
        let p = |p: [f64; 3]| json!({ "type": "point", "p": p });
        assert_eq!(
            script[plain.len()..],
            [
                json!({ "command": "construct.plane.three_points", "params": { "a": p([0.0, 0.0, 5.0]), "b": p([100.0, 0.0, 5.0]), "c": p([0.0, 100.0, 5.0]), "name": "Work Plane1" } }),
                json!({ "command": "construct.axis.two_points", "params": { "a": p([1.0, 2.0, 3.0]), "b": p([1.0, 2.0, 103.0]), "name": format!("{taken} (2)") } }),
                json!({ "command": "construct.point", "params": { "refs": [p([4.0, 5.0, 6.0])], "with": { "name": "XY (2)" } } }),
                json!({ "command": "browser.visibility", "params": { "visible": false, "items": ["Work Plane1", "XY (2)"] } }),
            ]
        );
        let mut inside = part.clone();
        inside.work = inside.work.counted();
        assert_eq!(super::write(&inside, "plate"), plain);
    }

    #[test]
    fn numbers_the_sketch_of_a_split() {
        let named = |command: &str, name: &str| json!({ "command": command, "params": { "name": name } });
        let split = json!({ "command": "solid.split_body", "params": { "sketch": "Sketch2" } });
        let mut commands = vec![
            named("parameters.add", "d0"),
            named("component.create", "p"),
            named("file.insert_step", "Base"),
            named("component.delete", "Base"),
            named("sketch.create", "Sketch1"),
            json!({ "command": "sketch.line", "params": {} }),
            named("solid.extrude", "Extrusion1"),
            named("sketch.create", "Sketch2"),
            split,
        ];
        let mut fewer = commands.clone();
        fewer.remove(6);
        super::number_sketches(&mut commands);
        assert_eq!(commands[8]["params"]["sketch"], 8);
        // a script with a step left out is numbered anew
        super::number_sketches(&mut fewer);
        assert_eq!(fewer[7]["params"]["sketch"], 7);
    }
}
