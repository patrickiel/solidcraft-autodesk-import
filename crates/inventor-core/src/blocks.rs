//! Sketch blocks: the curves of each placed block as curves of the sketch it is placed in
//! (FORMAT.md "Sketch blocks").

use std::collections::{BTreeMap, HashMap};

use crate::nodes::{Body, Model, Record, BLOCK, ENTITY_ATTRIBUTE, PLACED_BLOCK};

/// How deep blocks may lie in blocks, and how many entities they may add to a part.
const DEEPEST: usize = 16;
const MOST: usize = 200_000;

/// The entities the placed blocks of a part add to its sketches.
#[derive(Default)]
pub(crate) struct Added {
    /// Their records, numbered from the first free node number on.
    pub records: Vec<Record>,
    /// Sketch -> what it gets.
    pub entities: BTreeMap<u32, Vec<u32>>,
    /// Placed block of a sketch -> its curves.
    pub curves: BTreeMap<u32, Vec<u32>>,
    /// Node by which the constraints of a sketch name an entity of a placed block -> what the
    /// sketch gets for it.
    pub named: HashMap<u32, u32>,
}

type Matrix = [[f64; 3]; 3];

/// One entity of a block: the numbers of the placed blocks it lies in, the outermost first, its
/// own number in the innermost and its node there.
struct Found {
    path: Vec<u32>,
    /// The nodes of those placed blocks.
    placed: Vec<u32>,
    number: Option<u32>,
    node: u32,
    at: Matrix,
}

struct Reader<'m, 'a> {
    model: &'m Model<'a>,
    /// Entity -> its number in its sketch or block.
    numbers: HashMap<u32, u32>,
}

/// The entities of all placed blocks; a block that cannot be carried over whole adds none.
pub(crate) fn added(model: &Model, first: u32) -> Added {
    let mut out = Added::default();
    if model.of_type(&[PLACED_BLOCK]).next().is_none() {
        return out;
    }
    let numbers = model
        .records()
        .filter_map(|r| match r.body {
            Body::EntityAttribute {
                owner,
                entity_number,
                ..
            } => Some((owner, entity_number)),
            _ => None,
        })
        .collect();
    let reader = Reader { model, numbers };
    // sketch -> (path with the number in the innermost block, whether it is a point) -> number in the sketch
    let mut used: HashMap<u32, HashMap<(Vec<u32>, bool), u32>> = HashMap::new();
    for r in model.records() {
        let Body::BlockNumbers { sketch, entries } = &r.body else {
            continue;
        };
        for &(entry, number, point) in entries {
            if let Some(Body::BlockNumber { path }) = model.get(entry).map(|r| &r.body) {
                used.entry(*sketch)
                    .or_default()
                    .insert((path.clone(), point), number);
            }
        }
    }
    let mut drawn: HashMap<(Vec<u32>, u32), u32> = HashMap::new();
    for r in model.records() {
        let Body::Sketch { entities, .. } = &r.body else {
            continue;
        };
        let used = used.get(&r.number);
        for &placed in entities {
            if model.type_of(placed) != Some(PLACED_BLOCK) {
                continue;
            }
            let mut found = Vec::new();
            let next = first + out.records.len() as u32;
            let room = MOST.saturating_sub(out.records.len());
            if reader
                .entities(placed, (&[], &[]), &UNMOVED, &mut found)
                .is_none()
                || found.len() > room
            {
                continue;
            }
            let Some(records) = reader.drawn(r.number, &found, used, next) else {
                continue;
            };
            for (i, f) in found.into_iter().enumerate() {
                drawn.insert((f.placed, f.node), next + i as u32);
            }
            let (all, curves): (Vec<_>, Vec<_>) = records
                .iter()
                .filter(|r| r.sketch().is_some())
                .map(|r| (r.number, !matches!(r.body, Body::Point { .. })))
                .unzip();
            let curves = all.iter().zip(curves).filter(|(_, c)| *c).map(|(&n, _)| n);
            out.curves.insert(placed, curves.collect());
            out.entities.entry(r.number).or_default().extend(all);
            out.records.extend(records);
        }
    }
    for r in model.records() {
        if let Body::BlockEntity { placed, entity } = &r.body {
            if let Some(&n) = drawn.get(&(placed.clone(), *entity)) {
                out.named.insert(r.number, n);
            }
        }
    }
    out
}

const UNMOVED: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// Whether a placement turns, moves and mirrors only.
fn rigid(m: &Matrix) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let ([a, b, _], [c, d, _]) = (m[0], m[1]);
    near(a * a + c * c, 1.0)
        && near(b * b + d * d, 1.0)
        && near(a * b + c * d, 0.0)
        && m[2] == [0.0, 0.0, 1.0]
}

fn mirrored(m: &Matrix) -> bool {
    m[0][0] * m[1][1] < m[0][1] * m[1][0]
}

fn turned(m: &Matrix, p: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|i| m[i][0] * p[0] + m[i][1] * p[1])
}

fn moved(m: &Matrix, p: [f64; 2]) -> [f64; 2] {
    let q = turned(m, p);
    [q[0] + m[0][2], q[1] + m[1][2]]
}

impl Reader<'_, '_> {
    /// All points and curves of the placed block `placed`, those of the blocks in it too.
    fn entities(
        &self,
        placed: u32,
        within: (&[u32], &[u32]),
        at: &Matrix,
        out: &mut Vec<Found>,
    ) -> Option<()> {
        let m = self.model;
        let Body::PlacedBlock { block, matrix } = &m.get(placed)?.body else {
            return None;
        };
        if !rigid(matrix) || within.0.len() >= DEEPEST {
            return None;
        }
        let at = times(at, matrix);
        let (mut path, mut nodes) = (within.0.to_vec(), within.1.to_vec());
        nodes.push(placed);
        path.push(*self.numbers.get(&placed)?);
        let Body::Block { entities } = &m.get_as(*block, BLOCK)?.body else {
            return None;
        };
        for &node in entities {
            if m.type_of(node) == Some(PLACED_BLOCK) {
                self.entities(node, (&path, &nodes), &at, out)?;
            } else if m.get(node).is_some_and(|r| r.sketch().is_some()) {
                out.push(Found {
                    path: path.clone(),
                    placed: nodes.clone(),
                    number: self.numbers.get(&node).copied(),
                    node,
                    at,
                });
            } else if self.numbers.contains_key(&node) {
                return None; // geometry that is not read
            }
            if out.len() > MOST {
                return None;
            }
        }
        Some(())
    }

    /// The records of `found` as entities of `sketch`, numbered from `next` on, each with its
    /// number in the sketch where `used` gives it one.
    fn drawn(
        &self,
        sketch: u32,
        found: &[Found],
        used: Option<&HashMap<(Vec<u32>, bool), u32>>,
        next: u32,
    ) -> Option<Vec<Record>> {
        let new: HashMap<(&[u32], u32), u32> = found
            .iter()
            .enumerate()
            .map(|(i, f)| ((f.path.as_slice(), f.node), next + i as u32))
            .collect();
        let mut out = Vec::with_capacity(found.len());
        let mut attributes = Vec::new();
        for f in found {
            let to = |n: u32| match n {
                0 => Some(0),
                n => new.get(&(f.path.as_slice(), n)).copied(),
            };
            let all = |l: &[u32]| l.iter().map(|&n| to(n)).collect::<Option<Vec<_>>>();
            // an arc runs counter-clockwise from its first end: mirrored, from its second
            let ends = |l: &[u32]| {
                let mut ends = all(l)?;
                if mirrored(&f.at) {
                    ends.reverse();
                }
                Some(ends)
            };
            let number = f.number.and_then(|n| {
                let mut key = f.path.clone();
                key.push(n);
                used?.get(&(key, matches!(self.model.get(f.node)?.body, Body::Point { .. }))).copied()
            });
            // a curve a profile may name is no construction curve
            let aside = |construction: bool, reference: bool| {
                number.is_none() && (construction || reference)
            };
            let record = self.model.get(f.node)?;
            let body = match &record.body {
                Body::Point { x, y, .. } => {
                    let [x, y] = moved(&f.at, [*x, *y]);
                    Body::Point {
                        sketch,
                        x,
                        y,
                        reference: false,
                    }
                }
                Body::Line {
                    points,
                    construction,
                    reference,
                    ..
                } => Body::Line {
                    sketch,
                    // further points only lie on it
                    points: all(points.get(..2)?)?,
                    construction: aside(*construction, *reference),
                    reference: false,
                },
                Body::Circle {
                    ends: of,
                    center,
                    radius,
                    closed,
                    construction,
                    reference,
                    ..
                } => Body::Circle {
                    sketch,
                    ends: ends(of)?,
                    center: to(*center)?,
                    radius: *radius,
                    closed: *closed,
                    construction: aside(*construction, *reference),
                    reference: false,
                },
                Body::Ellipse {
                    points,
                    center,
                    direction,
                    radii,
                    closed,
                    construction,
                    reference,
                    ..
                } => Body::Ellipse {
                    sketch,
                    points: ends(points.get(..2)?)?,
                    center: to(*center)?,
                    direction: turned(&f.at, *direction),
                    radii: *radii,
                    closed: *closed,
                    construction: aside(*construction, *reference),
                    reference: false,
                },
                Body::Spline {
                    points,
                    curve: Some(curve),
                    range,
                    stored,
                    construction,
                    reference,
                    ..
                } => Body::Spline {
                    sketch,
                    points: all(points)?,
                    curve: Some(curve.moved(|p| moved(&f.at, p))),
                    range: *range,
                    stored: *stored,
                    construction: aside(*construction, *reference),
                    reference: false,
                },
                _ => return None,
            };
            let node = next + out.len() as u32;
            let point = matches!(body, Body::Point { .. });
            out.push(Record {
                number: node,
                type_id: record.type_id.clone(),
                index: None,
                body,
            });
            attributes.extend(number.map(|n| (node, n, point)));
        }
        for (owner, entity_number, point) in attributes {
            out.push(Record {
                number: next + out.len() as u32,
                type_id: ENTITY_ATTRIBUTE.into(),
                index: None,
                body: Body::EntityAttribute {
                    owner,
                    entity_number,
                    point,
                },
            });
        }
        Some(out)
    }
}
