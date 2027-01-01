//! A sketch with its projected body edges drawn where the file has them, for an extrude in
//! whose sketch SolidCraft finds no profile (docs/inventor/MAPPING.md "A profile SolidCraft
//! does not find").

use std::collections::HashMap;

use crate::geom::{cross, unit, Frame};
use crate::model::{
    ArcSource, Constraint, Item, Loss, Part, Place, ProjectionSource, Sketch, SketchPlane, Step,
};

/// Whether `error` is SolidCraft's word for a profile it does not find in the sketch: a point
/// in no region, more points than the sketch has regions, or no region at all.
pub fn no_profile(error: &str) -> bool {
    [
        "unknown profile at",
        "profile points are given, but",
        "has no closed profile",
    ]
    .iter()
    .any(|said| error.contains(said))
}

/// The part with the body edges the sketch of the feature `name` projects drawn and fixed
/// where the file has them, and that sketch's name; `None` when the feature is no extrude or
/// revolve or its sketch projects no edge. The loss stands last.
pub fn for_feature(part: &Part, name: &str) -> Option<(Part, String)> {
    let sketch = part.steps.iter().find_map(|s| match s {
        Step::Extrude(e) if e.name == name => Some(e.sketch.clone()),
        Step::Revolve(r) if r.name == name => Some(r.sketch.clone()),
        _ => None,
    })?;
    Some((in_sketch(part, &sketch)?, sketch))
}

/// The part with the body edges `sketch` projects drawn because SolidCraft finds no profile;
/// `None` when it projects none.
pub fn in_sketch(part: &Part, sketch: &str) -> Option<Part> {
    let why = "SolidCraft finds no closed profile with the edges as it projects them";
    drawn(part, |s| s.name == sketch, why)
}

/// Whether `error` says that a curve of the sketch is not there under its number: SolidCraft
/// projected an edge before it as another kind of curve, which takes no number of a line.
pub fn other_curve(error: &str) -> bool {
    error.contains("unknown sketch point")
}

/// The part with the body edges `sketch` projects drawn because SolidCraft refused a curve
/// that hangs on them; `None` when it projects none.
pub fn for_curves(part: &Part, sketch: &str) -> Option<Part> {
    let why = "SolidCraft projects one of them as another kind of curve";
    drawn(part, |s| s.name == sketch, why)
}

/// Whether `error` is SolidCraft's word for a hole whose centre lies on no face of a body.
pub fn off_every_face(error: &str) -> bool {
    error.contains("is not on a face of a body")
}

/// The part with the hole `name`, which stands at a place of its own, drilled at the point of
/// a sketch made for it: there SolidCraft drills also where the centre has no material around
/// it, as it does for a design document's hole. `None` when there is no such hole.
pub fn hole_at_a_point(part: &Part, name: &str) -> Option<Part> {
    let at = part.steps.iter().position(
        |s| matches!(s, Step::Hole(h) if h.name == name && h.points.is_none()),
    )?;
    let mut part = part.clone();
    let taken = |part: &Part, name: &str| part.steps.iter().any(|s| s.name() == name);
    let mut sketch = format!("{name} centre");
    while taken(&part, &sketch) {
        sketch.push('_');
    }
    let Step::Hole(h) = &mut part.steps[at] else {
        return None;
    };
    let normal = h.direction.map(|d| -d);
    // the axis of the part the hole lies along the least gives the sketch its first direction
    let least = (0..3).min_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))?;
    let mut wish = [0.0; 3];
    wish[least] = 1.0;
    let y = unit(cross(normal, wish))?;
    let frame = Frame {
        origin: h.position,
        x: cross(y, normal),
        y,
        normal,
    };
    h.points = Some((sketch.clone(), vec!["q1".into()]));
    h.single = true;
    part.losses.push(Loss {
        severity: "degraded",
        subject: name.to_string(),
        message: format!(
            "hole {name} is drilled at the point of a sketch made for it, {sketch}: its centre lies on no face of the body, where SolidCraft wants the centre of a hole without a sketch"
        ),
        code: "hole-placement",
    });
    part.steps.insert(
        at,
        Step::Sketch(Sketch {
            name: sketch,
            plane: SketchPlane::Free,
            frame,
            items: vec![Item::Point {
                id: "q1".into(),
                at: [0.0, 0.0],
            }],
            wires: Vec::new(),
            shown: None,
        }),
    );
    Some(part)
}

/// The part with the body edges of every sketch drawn because the history builds another
/// solid; `None` when no sketch projects one.
pub fn everywhere(part: &Part) -> Option<Part> {
    let why = "with the edges as SolidCraft projects them the history builds another solid";
    drawn(part, |_| true, why)
}

fn drawn(part: &Part, which: impl Fn(&Sketch) -> bool, why: &str) -> Option<Part> {
    let mut part = part.clone();
    let before = part.losses.len();
    // the new names of the points, by sketch: a hole stands on points of a sketch before it
    let mut renamed: HashMap<String, HashMap<String, String>> = HashMap::new();
    for step in &mut part.steps {
        if let Step::Hole(h) = step {
            if let Some((sketch, points)) = &mut h.points {
                if let Some(names) = renamed.get(sketch) {
                    points.iter_mut().for_each(|p| new_name(p, names));
                }
            }
        }
        let Step::Sketch(s) = step else { continue };
        if !which(s) {
            continue;
        }
        let (drawn, names) = draw(s);
        renamed.insert(s.name.clone(), names);
        if drawn > 0 {
            part.losses.push(Loss {
                severity: "degraded",
                subject: s.name.clone(),
                message: format!(
                    "the {drawn} projected edge(s) in sketch {} are drawn where the file has them and no longer follow the model ({why})",
                    s.name
                ),
                code: "projection",
            });
        }
    }
    (part.losses.len() > before).then_some(part)
}

/// Draws the projected edges of `sketch`; gives their number and the points' new names. The
/// curves keep their ids.
/// SolidCraft numbers the points of projections, ellipses and splines `p1`, `p2`, ... through
/// the sketch: those of a drawn curve get its own names, the others move up.
fn draw(sketch: &mut Sketch) -> (usize, HashMap<String, String>) {
    let (mut old, mut new, mut drawn) = (0, 0, 0);
    let mut names: HashMap<String, String> = HashMap::new();
    let mut items = Vec::with_capacity(sketch.items.len());
    for mut item in std::mem::take(&mut sketch.items) {
        rename(&mut item, &names);
        let own: &[&str] = match &item {
            Item::Projection {
                source: ProjectionSource::Edge(_),
                ends,
                ..
            } if has_length(ends) => &["start", "end"],
            Item::ProjectedArc {
                source: ArcSource::Edge(_),
                ..
            } => &["center", "start", "end"],
            Item::ProjectedCircle { .. } => &["center"],
            _ => &[],
        };
        let numbered = match &item {
            Item::Projection { .. } if item.is_edge_on() => 1,
            Item::Projection { .. } | Item::Ellipse { .. } => 2,
            Item::ProjectedArc { .. } => 3,
            Item::ProjectedCircle { .. } => 1,
            Item::Spline { points, .. } => points
                .iter()
                .filter(|(p, _)| matches!(p, Place::At(_)))
                .count(),
            _ => 0,
        };
        for k in 0..numbered {
            old += 1;
            let name = match (own.get(k), curve_id(&item)) {
                (Some(end), Some(id)) => format!("{id}.{end}"),
                _ => {
                    new += 1;
                    format!("p{new}")
                }
            };
            names.insert(format!("p{old}"), name);
        }
        let item = match item {
            Item::Projection {
                id,
                source: ProjectionSource::Edge(_),
                ends,
                construction,
                ..
            } if has_length(&ends) => Item::Line {
                id,
                a: Place::At(ends[0]),
                b: Place::At(ends[1]),
                ends,
                construction,
            },
            Item::ProjectedArc {
                id,
                source: ArcSource::Edge(_),
                center_at,
                start_at,
                end_at,
                construction,
                ..
            } => Item::Arc {
                id,
                center: Place::At(center_at),
                start: Place::At(start_at),
                end: Place::At(end_at),
                center_at,
                start_at,
                end_at,
                clockwise: false,
                construction,
            },
            Item::ProjectedCircle {
                id,
                center_at,
                radius,
                construction,
                ..
            } => Item::Circle {
                id,
                center: Place::At(center_at),
                center_at,
                radius,
                construction,
            },
            mut other => {
                // an edge seen end on goes by the name of its point
                if other.is_edge_on() {
                    if let Item::Projection { id, .. } = &mut other {
                        new_name(id, &names);
                    }
                }
                items.push(other);
                continue;
            }
        };
        let curve = curve_id(&item).unwrap_or_default().to_string();
        items.push(item);
        items.push(Item::Fix { curve });
        drawn += 1;
    }
    sketch.items = items;
    (drawn, names)
}

fn new_name(point: &mut String, names: &HashMap<String, String>) {
    if let Some(name) = names.get(point.as_str()) {
        *point = name.clone();
    }
}

/// Whether SolidCraft draws a line with these ends (in mm): it refuses one shorter than a
/// millionth of a millimetre, and with it the whole sketch. An edge seen end on is one place.
pub(crate) fn has_length(ends: &[[f64; 2]; 2]) -> bool {
    let [a, b] = ends;
    (a[0] - b[0]).hypot(a[1] - b[1]) >= 1e-6
}

fn curve_id(item: &Item) -> Option<&str> {
    match item {
        Item::Line { id, .. }
        | Item::Projection { id, .. }
        | Item::Circle { id, .. }
        | Item::Arc { id, .. }
        | Item::ProjectedArc { id, .. }
        | Item::ProjectedCircle { id, .. } => Some(id),
        _ => None,
    }
}

/// The points `item` names, by their new names.
fn rename(item: &mut Item, names: &HashMap<String, String>) {
    let id = |s: &mut String| new_name(s, names);
    let place = |p: &mut Place| {
        if let Place::Id(s) = p {
            id(s);
        }
    };
    match item {
        Item::Line { a, b, .. } => [a, b].into_iter().for_each(place),
        Item::Circle { center, .. } => place(center),
        Item::Arc {
            center, start, end, ..
        } => [center, start, end].into_iter().for_each(place),
        Item::Spline { points, .. } => points.iter_mut().for_each(|(p, _)| place(p)),
        Item::Constraint(c) => match c {
            Constraint::Coincident { a, b }
            | Constraint::PointsAligned { a, b, .. }
            | Constraint::Parallel { a, b }
            | Constraint::Collinear { a, b }
            | Constraint::Perpendicular { a, b }
            | Constraint::Equal { a, b }
            | Constraint::Tangent { a, b }
            | Constraint::Concentric { a, b }
            | Constraint::Symmetric { a, b, .. } => [a, b].into_iter().for_each(id),
            Constraint::SymmetricCurves { points, .. } => points.iter_mut().for_each(|(a, b)| {
                id(a);
                id(b);
            }),
            Constraint::Midpoint { point, .. } | Constraint::Fix { p: point } => id(point),
            Constraint::Dimension { entities, .. } => entities.iter_mut().for_each(id),
            Constraint::LineDirection { .. } => {}
        },
        Item::Projection { .. }
        | Item::ProjectedArc { .. }
        | Item::ProjectedCircle { .. }
        | Item::Point { .. }
        | Item::Ellipse { .. }
        | Item::Fix { .. } => {}
        Item::Pattern(p) => p
            .seeds
            .iter_mut()
            .chain(p.copies.iter_mut().flat_map(|(_, copy)| copy))
            .for_each(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_seen_end_on_stays_projected() {
        for (end, drawn) in [([5.0, 5.0], false), ([5.0, 6.0], true)] {
            let mut part = crate::model::tests::sample();
            let Step::Sketch(s) = &mut part.steps[0] else {
                panic!("the sample starts with a sketch")
            };
            s.items = vec![Item::Projection {
                id: "l1".into(),
                source: ProjectionSource::Edge([5.0, 5.0, 0.0]),
                ends: [[5.0, 5.0], end],
                construction: false,
                body: None,
            }];
            assert_eq!(everywhere(&part).is_some(), drawn);
        }
    }

    #[test]
    fn drawn_edges_keep_their_ids_and_the_points_after_them_move_up() {
        let circle = Item::ProjectedCircle {
            id: "c1".into(),
            at: [1.0, 0.0, 0.0],
            center_at: [0.0, 0.0],
            radius: 1.0,
            construction: false,
            body: None,
        };
        let axis = Item::Projection {
            id: "l1".into(),
            source: ProjectionSource::Axis("X"),
            ends: [[-100.0, 0.0], [100.0, 0.0]],
            construction: true,
            body: None,
        };
        let on = |a: &str, b: &str| {
            Item::Constraint(Constraint::Coincident {
                a: a.into(),
                b: b.into(),
            })
        };
        let mut part = crate::model::tests::sample();
        let name = match &mut part.steps[0] {
            Step::Sketch(s) => {
                s.items = vec![circle, axis.clone(), on("p1", "p3")];
                s.name.clone()
            }
            _ => panic!("the sample starts with a sketch"),
        };
        part.steps.push(Step::Hole(crate::model::Hole {
            name: "Hole1".into(),
            points: Some((name.clone(), vec!["p1".into(), "p3".into(), "q1".into()])),
            single: false,
            position: [0.0; 3],
            direction: [0.0, 0.0, -1.0],
            diameter: "d1".into(),
            end: crate::model::HoleEnd::Through,
            tip_angle: None,
            form: crate::model::HoleForm::Plain,
            from_plane: false,
        }));
        let losses = part.losses.len();
        let out = in_sketch(&part, &name).unwrap();
        assert_eq!(out.losses.len(), losses + 1);
        let Step::Sketch(s) = &out.steps[0] else {
            panic!("the sketch stays")
        };
        let drawn = Item::Circle {
            id: "c1".into(),
            center: Place::At([0.0, 0.0]),
            center_at: [0.0, 0.0],
            radius: 1.0,
            construction: false,
        };
        let fix = Item::Fix { curve: "c1".into() };
        assert_eq!(s.items, vec![drawn, fix, axis, on("c1.center", "p2")]);
        let Some(Step::Hole(h)) = out.steps.last() else {
            panic!("the hole stays")
        };
        let points = ["c1.center", "p2", "q1"].map(String::from).to_vec();
        assert_eq!(h.points, Some((name.clone(), points)));
        // nothing left to draw
        assert_eq!(in_sketch(&out, &name), None);
        assert_eq!(everywhere(&out), None);
    }

    #[test]
    fn an_edge_seen_end_on_is_one_point() {
        let edge = |id: &str, ends| Item::Projection {
            id: id.into(),
            source: ProjectionSource::Edge([1.0, 2.0, 3.0]),
            ends,
            construction: true,
            body: None,
        };
        let mut sketch = match &crate::model::tests::sample().steps[0] {
            Step::Sketch(s) => s.clone(),
            _ => panic!("the sample starts with a sketch"),
        };
        let place = [[5.0, 5.0], [5.0, 5.0]];
        sketch.items = vec![edge("l1", [[0.0, 0.0], [4.0, 0.0]]), edge("p3", place)];
        let (number, names) = draw(&mut sketch);
        assert_eq!(number, 1);
        assert_eq!(names["p3"], "p1");
        assert_eq!(sketch.items.last(), Some(&edge("p1", place)));
        // a millionth of a millimetre is what SolidCraft draws a line with
        assert!(!has_length(&[[0.0, 0.0], [5e-8, 0.0]]));
        assert!(has_length(&[[0.0, 0.0], [2e-6, 0.0]]));
    }

    #[test]
    fn a_hole_off_every_face_stands_on_a_sketch_of_its_own() {
        let mut part = crate::model::tests::sample();
        part.steps.push(Step::Hole(crate::model::Hole {
            name: "Hole1".into(),
            points: None,
            single: false,
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            diameter: "d1".into(),
            end: crate::model::HoleEnd::Through,
            tip_angle: None,
            form: crate::model::HoleForm::Plain,
            from_plane: false,
        }));
        let out = hole_at_a_point(&part, "Hole1").unwrap();
        let [.., Step::Sketch(s), Step::Hole(h)] = &out.steps[..] else {
            panic!("a sketch and the hole")
        };
        assert_eq!(s.frame.origin, [1.0, 2.0, 3.0]);
        assert_eq!(cross(s.frame.x, s.frame.y), [0.0, 0.0, 1.0]);
        assert_eq!(h.points, Some(("Hole1 centre".into(), vec!["q1".into()])));
        assert!(h.single);
        assert_eq!(out.losses.last().unwrap().code, "hole-placement");
        // once
        assert_eq!(hole_at_a_point(&out, "Hole1"), None);
    }
}
