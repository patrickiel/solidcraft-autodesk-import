//! The outline of a sketch text an extrude took as its profile, from the faces the extrude
//! made (docs/fusion/FORMAT.md "Extrude", "A sketch text"): the design holds the text and
//! the name of its font, never the outline; its model blobs keep the body the extrude made
//! with a face for each region of the text and one for each curve around it.

use super::*;

/// How far two ends of an outline's curves may lie apart and be one, mm.
const ENDS: f64 = 1e-5;
/// How far off (mm) the file may keep an edge of an outline: seen up to 0.0002.
const NEARLY: f64 = 1e-3;

/// An outline in the plane of its sketch, mm: its curves, each once, and the loops of its
/// regions.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Outline {
    pub curves: Vec<Piece>,
    pub loops: Vec<Loop>,
}

/// How many characters of the texts the selections `selections` name draw something: all but
/// the blank ones. None: a text is not read.
pub(super) fn characters(design: &Design, selections: &[u64]) -> Option<usize> {
    let mut texts = BTreeSet::new();
    for selection in selections {
        let names = design.refs_of(*selection, PLANE_NAME);
        texts.insert(u64::from_le_bytes(design.bytes(*names.first()?).get(21..29)?.try_into().ok()?));
    }
    let drawn = |text: String| text.chars().filter(|c| !c.is_whitespace()).count();
    texts.into_iter().map(|text| string(design.group(text), design.bytes(text)).map(drawn)).sum()
}

/// What a text entity of the class `group` says (FORMAT.md "Extrude", "A sketch text").
/// Behind its attributes stand a colour, the font's name and the height; then, in the class in
/// use, a reference that early ones do not have, the alignment, three flags and the text; in
/// the older class the text's place, three bytes and the text.
fn string(group: &str, d: &[u8]) -> Option<String> {
    let int = |p: usize| Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?));
    let read = |p: usize| {
        let end = p + 4 + 2 * usize::try_from(int(p)?).ok()?;
        let units: Vec<u16> = d.get(p + 4..end)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some((String::from_utf16(&units).ok()?, end))
    };
    let [current, older] = TEXTS;
    let at = if group == current {
        let height = read(fields(d)? + 25)?.1 + 1;
        let alignment = match d.get(height + 8)? {
            0 => height + 9,
            1 => height + 19,
            _ => height + 8,
        };
        (1..=3).contains(&int(alignment)?).then_some(alignment + 7)?
    } else {
        (group == older).then_some(read(fields(d)? + 29)?.1 + 37)?
    };
    Some(read(at)?.0)
}

/// Why no outline is found: what, and the sentence's end.
type Why = (&'static str, String);

/// The faces only the operations `operations` made, each with its blob and the number that says
/// which face of the extrude it is. A face a later feature copied has that one's operation
/// beside the extrude's, one that grew together with a face of another feature that one's name:
/// neither shows the text. One of an extrude to both sides has the one number twice, once for
/// each side's operation.
fn own<'a>(stored: &'a [StoredFace], operations: &'a BTreeSet<u64>) -> impl Iterator<Item = (&'a str, i32, &'a StoredFace)> {
    stored.iter().filter_map(|face| {
        let (blob, _) = face.record.as_ref()?;
        let (kind, _) = face.face.tags.first()?;
        let made = face.face.tags.iter().all(|(k, numbers)| k == kind && !numbers.is_empty() && numbers.iter().all(|n| u64::try_from(*n).is_ok_and(|n| operations.contains(&n))));
        Some((blob.as_ref(), kind.parse().ok().filter(|_| made)?, face))
    })
}

/// Which way along `normal` the extrude with the operations `operations` made its body: the
/// sign of the way from its start faces to its end faces. None: no blob keeps both, or they do
/// not agree.
pub(super) fn way(stored: &[StoredFace], operations: &BTreeSet<u64>, normal: [f64; 3]) -> Option<f64> {
    let mut blobs: BTreeMap<&str, [Vec<f64>; 2]> = BTreeMap::new();
    for (blob, kind, face) in own(stored, operations) {
        let (1 | 2, Some(Surface::Plane { origin, normal: n, .. })) = (kind, &face.face.surface) else { continue };
        if (dot3(*n, normal).abs() - 1.0).abs() < 1e-9 {
            blobs.entry(blob).or_default()[usize::from(kind == 2)].push(dot3(*origin, normal));
        }
    }
    let mut ways = blobs.values().flat_map(|[starts, ends]| starts.iter().flat_map(move |s| ends.iter().map(move |e| e - s)));
    let first = ways.next().filter(|w| w.abs() > 1e-6)?.signum();
    ways.all(|w| w * first > 1e-6).then_some(first)
}

/// The outline of the text the extrude with the operations `operations` took, on `plane`
/// (origin, x, y), from the faces `stored` of the design's model blobs. Every blob that keeps
/// the extrude's body whole must give the same one. Whole is a body whose start faces have a
/// side face at each edge, with nothing missing: the side faces are numbered without a gap, or
/// there is a region at least for each of the text's `characters` (the numbers of a text that
/// was changed have gaps).
pub(super) fn outline(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3], characters: Option<usize>) -> Result<Outline, Why> {
    started_with(stored, operations, plane, characters, true)
}

/// As [`outline`], of texts in the parallel planes `planes`, which one extrude to both sides
/// took: the outline in each. Each start face belongs to the plane it lies nearest to; a blob is
/// whole when all of them together are.
pub(super) fn outlines(stored: &[StoredFace], operations: &BTreeSet<u64>, planes: &[[[f64; 3]; 3]], characters: Option<usize>) -> Result<Vec<Outline>, Why> {
    let normal = cross(planes[0][1], planes[0][2]);
    let nearest = |face: &StoredFace| -> usize {
        let Some(Surface::Plane { origin, .. }) = &face.face.surface else { return 0 };
        let off = |p: &[[f64; 3]; 3]| dot3([0, 1, 2].map(|k| origin[k] - p[0][k]), normal).abs();
        (0..planes.len()).min_by(|a, b| off(&planes[*a]).total_cmp(&off(&planes[*b]))).unwrap_or(0)
    };
    let mut found: Option<Vec<Outline>> = None;
    let mut missing: Why = ("its faces not kept", "whose outline no kept face shows".into());
    for (caps, sides) in started_blobs(stored, operations).values() {
        if caps.is_empty() || sides.is_empty() {
            continue;
        }
        let read = (0..planes.len()).map(|at| {
            let mine: Vec<&StoredFace> = caps.iter().copied().filter(|c| nearest(c) == at).collect();
            outline_of(&mine, planes[at], true, loops)
        });
        let read = match read.collect::<Result<Vec<_>, _>>() {
            Ok(read) => read,
            Err(why) => {
                missing = why;
                continue;
            }
        };
        let regions = read.iter().flat_map(|o| &o.loops).filter(|l| l.outer).count();
        let curves: usize = read.iter().map(|o| o.curves.len()).sum();
        if !each_walled(curves, sides) || read.iter().any(|o| o.curves.is_empty()) || (gaps(sides) && characters.is_none_or(|n| regions < n)) {
            missing = ("its faces not all kept", "whose outline is not whole in the faces kept".into());
            continue;
        }
        match &found {
            Some(one) if !one.iter().zip(&read).all(|(a, b)| same(a, b)) => return Err(("two outlines", "whose outline the kept faces show in two ways".into())),
            Some(_) => {}
            None => found = Some(read),
        }
    }
    found.ok_or(missing)
}

/// As [`outline`], to be laid over the sketch's own curves and not drawn: its numbers may have
/// gaps, and an edge may be a spline that SolidCraft's sketch does not take or one the file
/// keeps only nearly. An edge cut in two has two side faces of one number, and a blob may hold
/// the body twice: counted as for [`profile`].
pub(super) fn traced(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3]) -> Option<Outline> {
    match started_with(stored, operations, plane, Some(0), false) {
        Ok(outline) => Some(outline),
        Err(("its faces not all kept", _)) => shown(stored, operations, plane, false),
        Err(_) => None,
    }
}

fn started_with(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3], characters: Option<usize>, drawn: bool) -> Result<Outline, Why> {
    let blobs = started_blobs(stored, operations);
    agreed(blobs.values().map(|(caps, sides)| (caps, sides.as_slice(), gaps(sides))), plane, characters, drawn)
}

/// Of each blob the start faces the operations `operations` made and the numbers of their side
/// faces.
fn started_blobs<'a>(stored: &'a [StoredFace], operations: &'a BTreeSet<u64>) -> BTreeMap<&'a str, (Vec<&'a StoredFace>, Vec<i32>)> {
    let mut blobs: BTreeMap<&str, (Vec<&StoredFace>, Vec<i32>)> = BTreeMap::new();
    for (blob, kind, face) in own(stored, operations) {
        let (caps, sides) = blobs.entry(blob).or_default();
        match kind {
            1 => caps.push(face),
            2 => {}
            _ => sides.push(kind),
        }
    }
    for (_, sides) in blobs.values_mut() {
        sides.sort_unstable();
    }
    blobs
}

/// Whether the numbers `sides` of an extrude's side faces, which start at 3, have gaps.
fn gaps(sides: &[i32]) -> bool {
    sides.last().is_none_or(|n| *n as usize != numbers(sides) + 2)
}

/// How many numbers there are in `sides`, sorted.
fn numbers(sides: &[i32]) -> usize {
    sides.chunk_by(|a, b| a == b).count()
}

/// Whether `curves` edges are one for each side face `sides`: for each number (a blob may hold
/// the body twice), or for each face (an edge cut in two has two of one number).
fn each_walled(curves: usize, sides: &[i32]) -> bool {
    curves == sides.len() || curves == numbers(sides)
}

/// The plane the extrude with the operations `operations` started in (a point and its unit
/// normal, the way it ran), from the flat faces it made: with `middle` the one half way to its
/// end. None: no blob keeps both, or they do not agree.
pub(super) fn started(stored: &[StoredFace], operations: &BTreeSet<u64>, middle: bool) -> Option<([f64; 3], [f64; 3])> {
    let flat = |wanted: i32| {
        own(stored, operations).filter(move |o| o.1 == wanted).map(|(_, _, face)| match &face.face.surface {
            Some(Surface::Plane { origin, normal, .. }) => Some((*origin, *normal)),
            _ => None,
        })
    };
    let (at, normal) = flat(1).next()??;
    let normal = normal.map(|c| c * way(stored, operations, normal).unwrap_or(0.0));
    let height = |wanted: i32| {
        let mut heights = flat(wanted).map(|p| p.filter(|p| (dot3(p.1, normal).abs() - 1.0).abs() < 1e-9).map(|p| dot3(p.0, normal)));
        let first = heights.next()??;
        heights.all(|h| h.is_some_and(|h| (h - first).abs() < 1e-6)).then_some(first)
    };
    let start = height(1)?;
    let half = if middle { (height(2)? - start) / 2.0 } else { 0.0 };
    Some(([0, 1, 2].map(|k| at[k] + half * normal[k]), normal))
}

/// The outline of the profile the extrude with the operations `operations` took, on `plane`, from
/// its start faces: in every blob that keeps a side face for each edge of them, the same one.
/// A blob that holds the body twice, whole and cut, shows it in one of its start faces.
pub(super) fn profile(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3]) -> Option<Outline> {
    shown(stored, operations, plane, true)
}

/// [`profile`], to be `drawn` or only laid over the sketch's curves. Where the start faces of a
/// blob show no outline, or more than one, those count that end at the extrude's own side faces
/// all round: a join takes from a start face what lies on the body it joins.
fn shown(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3], drawn: bool) -> Option<Outline> {
    let mut blobs: BTreeMap<&str, Kept> = BTreeMap::new();
    for (blob, _, face) in own(stored, operations).filter(|o| o.1 == 1) {
        blobs.entry(blob).or_default().caps.push(face);
    }
    // a side face of a symmetric extrude has a tag for each half, one that lies on another
    // feature's face that one's too
    for face in stored {
        let Some(kept) = face.record.as_ref().and_then(|r| blobs.get_mut(r.0.as_ref() as &str)) else { continue };
        let made = |numbers: &[i32]| !numbers.is_empty() && numbers.iter().all(|n| u64::try_from(*n).is_ok_and(|n| operations.contains(&n)));
        let numbers: BTreeSet<i32> = face.face.tags.iter().filter(|t| made(&t.1)).filter_map(|t| t.0.parse().ok()).filter(|n| *n > 2).collect();
        if let Some(Surface::Plane { origin, normal, .. }) = face.face.surface.as_ref().filter(|_| !numbers.is_empty()) {
            kept.planes.push((*origin, *normal));
        }
        kept.walls.extend(numbers);
    }
    let one = |walled: bool| {
        let mut found: Option<Outline> = None;
        for kept in blobs.values() {
            for read in kept.outlines(plane, drawn, walled) {
                match &found {
                    Some(one) if !same(one, &read) => return None,
                    Some(_) => {}
                    None => found = Some(read),
                }
            }
        }
        found
    };
    one(false).or_else(|| one(true)).or_else(|| {
        // later features can take a side face away whole: the one start face left shows the
        // outline all the same where each of its edges lies in a side face of the extrude's
        // own and there are as many as the highest number asks for
        let mut found: Option<Outline> = None;
        for kept in blobs.values().filter(|_| !drawn) {
            let [cap] = kept.caps[..] else { return None };
            let read = outline_of(&[cap], plane, drawn, loops).ok()?;
            let asked = *kept.walls.iter().max()? as usize - 2;
            let straight = read.curves.iter().all(|c| matches!(c, Piece::Line(..)));
            if !straight || read.curves.len() < asked || !kept.around(cap) || found.as_ref().is_some_and(|one| !same(one, &read)) {
                return None;
            }
            found = Some(read);
        }
        found
    })
}

/// What one blob keeps of an extrude: its start faces, the number of each side face, and the
/// planes of the flat ones (a point and the normal).
#[derive(Default)]
struct Kept<'a> {
    caps: Vec<&'a StoredFace>,
    walls: Vec<i32>,
    planes: Vec<([f64; 3], [f64; 3])>,
}

impl Kept<'_> {
    /// The outlines the start faces show, all together or else each alone, that have an edge for
    /// each side face. With `walled` only of the faces each of whose straight edges lies in a
    /// side face.
    fn outlines(&self, plane: [[f64; 3]; 3], drawn: bool, walled: bool) -> Vec<Outline> {
        let numbers = self.walls.iter().collect::<BTreeSet<_>>().len();
        let whole = |caps: &[&StoredFace]| outline_of(caps, plane, drawn, loops).ok().filter(|o| numbers > 0 && [self.walls.len(), numbers].contains(&o.curves.len()));
        let caps: Vec<&StoredFace> = self.caps.iter().filter(|cap| !walled || self.around(cap)).copied().collect();
        match whole(&caps) {
            Some(all) => vec![all],
            None => {
                // a body kept at several times: one of them has its share of all the side
                // faces, and more of them than numbers where an edge was cut in two. That
                // share tells the whole face from one that lost edges and has as many as
                // there are numbers by chance.
                let share = Some(self.walls.len()).filter(|n| caps.len() > 1 && n % caps.len() == 0).map(|n| n / caps.len()).filter(|n| *n > numbers);
                let one = |cap: &&StoredFace| outline_of(&[*cap], plane, drawn, loops).ok().filter(|o| share == Some(o.curves.len()) && self.around(cap));
                let shared: Vec<Outline> = caps.iter().filter_map(one).collect();
                if shared.is_empty() { caps.iter().filter_map(|cap| whole(&[*cap])).collect() } else { shared }
            }
        }
    }

    fn around(&self, cap: &StoredFace) -> bool {
        let on = |p: [f64; 3], (at, normal): &([f64; 3], [f64; 3])| dot3([0, 1, 2].map(|k| p[k] - at[k]), *normal).abs() <= ENDS;
        cap.around.as_deref().or(cap.alone.as_deref()).is_some_and(|edges| {
            edges.iter().all(|e| match (&e.curve, e.ends) {
                (Some(EdgeCurve::Line { .. }), Some((a, b))) => self.planes.iter().any(|wall| on(a, wall) && on(b, wall)),
                _ => true,
            })
        })
    }
}

/// The outline of the text the Emboss with the operations `operations` took, on `plane`, from
/// the floors it sank (or the tops it raised) in the bodies stored: flat faces along the plane
/// whose one tag names two of its operations, with a side face, whose tag names one, at each
/// edge. As [`outline`], but the side faces' numbers run on through the whole body: only the
/// text's `characters` say that none is missing.
pub(super) fn embossed(stored: &[StoredFace], operations: &BTreeSet<u64>, plane: [[f64; 3]; 3], characters: Option<usize>) -> Result<Outline, Why> {
    let normal = cross(plane[1], plane[2]);
    let mut blobs: BTreeMap<&str, (Vec<&StoredFace>, Vec<i32>)> = BTreeMap::new();
    for face in stored {
        let (Some((blob, _)), [(kind, numbers)]) = (&face.record, &face.face.tags[..]) else { continue };
        let along = matches!(face.face.surface, Some(Surface::Plane { normal: n, .. }) if (dot3(n, normal).abs() - 1.0).abs() < 1e-9);
        let own = numbers.iter().filter(|n| **n > 0).map(|n| operations.contains(&u64::from(n.unsigned_abs()))).collect::<Vec<_>>();
        let (caps, sides) = blobs.entry(blob.as_ref()).or_default();
        match (&own[..], along) {
            ([true, true], true) => caps.push(face),
            ([true], false) => sides.extend(kind.parse::<i32>()),
            _ => {}
        }
    }
    for (_, sides) in blobs.values_mut() {
        sides.sort_unstable();
    }
    agreed(blobs.values().map(|(caps, sides)| (caps, sides.as_slice(), !in_one_run(sides))), plane, characters, true)
}

/// Whether the numbers `sides` follow one on another.
fn in_one_run(sides: &[i32]) -> bool {
    matches!((sides.first(), sides.last()), (Some(a), Some(b)) if usize::try_from(b - a).is_ok_and(|n| n + 1 == numbers(sides)))
}

/// The one outline the bodies `blobs` show: of each its caps, the count of its side faces, and
/// whether one of these may be missing.
fn agreed<'a>(blobs: impl Iterator<Item = (&'a Vec<&'a StoredFace>, &'a [i32], bool)>, plane: [[f64; 3]; 3], characters: Option<usize>, drawn: bool) -> Result<Outline, Why> {
    let mut found: Option<Outline> = None;
    let mut missing: Why = ("its faces not kept", "whose outline no kept face shows".into());
    for (caps, sides, gap) in blobs {
        if caps.is_empty() || sides.is_empty() {
            continue;
        }
        let read = match outline_of(caps, plane, drawn, loops) {
            Ok(read) => read,
            Err(why) => {
                missing = why;
                continue;
            }
        };
        if !each_walled(read.curves.len(), sides) || (gap && characters.is_none_or(|n| read.loops.iter().filter(|l| l.outer).count() < n)) {
            missing = ("its faces not all kept", "whose outline is not whole in the faces kept".into());
            continue;
        }
        match &found {
            Some(one) if !same(one, &read) => return Err(("two outlines", "whose outline the kept faces show in two ways".into())),
            Some(_) => {}
            None => found = Some(read),
        }
    }
    found.ok_or(missing)
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The outline of an extrude's start faces `caps`, each face once. A face whose loops touch is
/// refused.
#[cfg(test)]
fn of_caps(caps: &[&StoredFace], plane: [[f64; 3]; 3]) -> Result<Outline, Why> {
    outline_of(caps, plane, true, loops)
}

/// The outline the faces `faces` in one plane show, picked as a profile, each face once: their
/// loops may touch at a corner; and whether the outer loop of one of them does.
pub(super) fn of_faces(faces: &[&StoredFace], plane: [[f64; 3]; 3]) -> Result<(Outline, bool), Why> {
    let mut touched = false;
    let read = outline_of(faces, plane, true, |pieces| {
        let loops = touching_loops(pieces)?;
        let corners = |l: &Loop| l.pieces.iter().map(|p| p.at(0.0)).collect::<Vec<_>>();
        let outer: Vec<V2> = loops.iter().filter(|l| l.outer).flat_map(corners).collect();
        touched |= loops.iter().filter(|l| !l.outer).flat_map(corners).any(|p| outer.iter().any(|q| near(p, *q, ENDS)));
        Ok(loops)
    })?;
    Ok((read, touched))
}

fn outline_of(caps: &[&StoredFace], [origin, x, y]: [[f64; 3]; 3], drawn: bool, mut loops: impl FnMut(&[Piece]) -> Result<Vec<Loop>, Why>) -> Result<Outline, Why> {
    let normal = cross(x, y);
    let mut height: Option<f64> = None;
    let mut out = Outline { curves: Vec::new(), loops: Vec::new() };
    let mut seen: Vec<Vec<V2>> = Vec::new();
    for cap in caps {
        let Some(Surface::Plane { origin: at, normal: n, .. }) = &cap.face.surface else {
            return Err(("a start that is not flat", "whose faces do not start in a plane".into()));
        };
        let above = dot3([0, 1, 2].map(|k| at[k] - origin[k]), normal);
        if (dot3(*n, normal).abs() - 1.0).abs() > 1e-9 || (*height.get_or_insert(above) - above).abs() > 1e-6 {
            return Err(("a start beside the sketch's plane", "whose faces do not start in one plane along its sketch".into()));
        }
        let flat = |p: [f64; 3]| -> V2 {
            let v = [0, 1, 2].map(|k| p[k] - origin[k]);
            [dot3(v, x), dot3(v, y)]
        };
        let edges = cap.around.as_deref().or(cap.alone.as_deref()).filter(|e| !e.is_empty()).ok_or(("edges not read", "whose faces have edges that are not read".to_string()))?;
        let along = |k: usize| cap.outline.as_ref().or(cap.courses.as_ref()).filter(|o| o.len() == edges.len()).map(|o| o[k].as_slice());
        let pieces = edges.iter().enumerate().map(|(k, e)| piece(e, along(k), &flat, drawn)).collect::<Result<Vec<_>, _>>()?;
        // a copy of a face seen is that face
        let mut corners: Vec<V2> = pieces.iter().map(|p| p.at(0.5)).collect();
        corners.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        if seen.iter().any(|s| s.len() == corners.len() && s.iter().all(|p| corners.iter().any(|q| near(*p, *q, ENDS)))) {
            continue;
        }
        seen.push(corners);
        out.loops.extend(loops(&pieces)?);
        out.curves.extend(pieces);
    }
    Ok(out)
}

/// The curve of an edge between its ends, in the sketch's plane. `along`: points along it from
/// end to end; an arc needs one between its ends to tell which way round it runs.
fn piece(edge: &NamedEdge, along: Option<&[[f64; 3]]>, flat: &dyn Fn([f64; 3]) -> V2, drawn: bool) -> Result<Piece, Why> {
    let no = |why: &str| Err(("edges not read", format!("whose faces have {why}")));
    let (Some(curve), Some((a, b))) = (&edge.curve, edge.ends) else { return no("edges that are not read") };
    let (a, b) = (flat(a), flat(b));
    match curve {
        EdgeCurve::Line { .. } => Ok(Piece::Line(a, b)),
        EdgeCurve::Ellipse { centre, radius, ratio, .. } if (ratio - 1.0).abs() < 1e-9 && near(a, b, ENDS) => {
            let c = flat(*centre);
            Ok(Piece::Arc { c, r: *radius, from: (a[1] - c[1]).atan2(a[0] - c[0]), sweep: TAU })
        }
        EdgeCurve::Ellipse { centre, radius, ratio, .. } if (ratio - 1.0).abs() < 1e-9 => {
            let Some([_, between @ .., _]) = along.filter(|p| p.len() > 2) else { return no("an arc as an edge whose way round is not told") };
            let c = flat(*centre);
            let angle = |p: V2| (p[1] - c[1]).atan2(p[0] - c[0]);
            let from = angle(a);
            let (to, middle) = ((angle(b) - from).rem_euclid(TAU), (angle(flat(between[between.len() / 2])) - from).rem_euclid(TAU));
            Ok(Piece::Arc { c, r: *radius, from, sweep: if middle < to { to } else { to - TAU } })
        }
        EdgeCurve::Ellipse { .. } => no("an arc of an ellipse as an edge"),
        EdgeCurve::Spline { degree, knots, multiplicities, points, weights, tolerance, .. } => {
            if drawn && *tolerance > NEARLY {
                return no(&format!("an edge that is kept only to {tolerance:.6} mm"));
            }
            let knots = knots.iter().zip(multiplicities).flat_map(|(k, n)| std::iter::repeat_n(*k, *n)).collect();
            // equal weights are none
            let weights = weights.clone().filter(|all| all.iter().any(|w| (w - all[0]).abs() > 1e-12 * all[0].abs()) || all.len() != points.len() || all[0] <= 0.0).unwrap_or_default();
            let curve = Nurbs { degree: *degree, knots, weights, points: points.iter().map(|p| flat(*p)).collect() };
            // a rational one can be laid over a curve whatever its degree
            let sound = !drawn && curve.weights.len() == curve.points.len() && curve.weights.iter().all(|w| *w > 0.0);
            let asked = if sound { Nurbs { weights: Vec::new(), ..curve.clone() }.refused() } else { curve.refused() };
            if let Some(why) = asked {
                return no(&format!("a spline as an edge that SolidCraft's sketch does not take: {why}"));
            }
            let (first, last) = curve.range();
            let (p, q) = (curve.at(first), curve.at(last));
            let whole = near(p, a, ENDS) && near(q, b, ENDS) || near(p, b, ENDS) && near(q, a, ENDS);
            let flat = Flat::new(curve);
            if whole {
                return Ok(Piece::whole(&Rc::new(flat)));
            }
            // of a closed one the ends leave two parts
            if near(p, q, ENDS) {
                return no("an edge that is a part of a closed spline");
            }
            let [(s, off), (t, away)] = [a, b].map(|end| flat.nearest(end, first, last));
            if off.max(away) > ENDS || (s - t).abs() <= 1e-9 * (last - first) {
                return no("a part of a spline as an edge whose ends are not on it");
            }
            Ok(Piece::whole(&Rc::new(Flat::new(flat.curve.part(s.min(t), s.max(t))))))
        }
    }
}

/// The closed loops the pieces around one region make end to end, the largest its outer one.
fn loops(pieces: &[Piece]) -> Result<Vec<Loop>, Why> {
    let open = || ("an outline that does not close", "whose outline does not close or touches itself".to_string());
    let ends: Vec<[V2; 2]> = pieces.iter().map(|p| [p.at(0.0), p.at(1.0)]).collect();
    let mut left: Vec<usize> = (0..pieces.len()).collect();
    let mut out: Vec<Vec<Piece>> = Vec::new();
    while let Some(first) = left.pop() {
        let (start, mut at) = (ends[first][0], ends[first][1]);
        let mut round = vec![pieces[first].clone()];
        while !near(at, start, ENDS) {
            let next: Vec<usize> = (0..left.len()).filter(|k| ends[left[*k]].iter().any(|e| near(*e, at, ENDS))).collect();
            let [k] = next[..] else { return Err(open()) };
            let k = left.remove(k);
            let forward = near(ends[k][0], at, ENDS);
            round.push(if forward { pieces[k].clone() } else { pieces[k].reversed() });
            at = ends[k][usize::from(forward)];
        }
        if left.iter().any(|k| ends[*k].iter().any(|e| near(*e, start, ENDS))) {
            return Err(open());
        }
        out.push(round);
    }
    Ok(told_outer(out))
}

/// As [`loops`], where loops may touch at a corner. Around one region they touch in no ring (it
/// would part the region), so a walk that comes back to a corner it passed has closed one loop,
/// whichever way it went on there.
fn touching_loops(pieces: &[Piece]) -> Result<Vec<Loop>, Why> {
    let mut left: Vec<Piece> = pieces.to_vec();
    let mut out: Vec<Vec<Piece>> = Vec::new();
    while let Some(first) = left.pop() {
        let mut walk = vec![first];
        while let Some(at) = walk.last().map(|p| p.at(1.0)) {
            if let Some(k) = walk.iter().position(|p| near(p.at(0.0), at, ENDS)) {
                out.push(walk.split_off(k));
                continue;
            }
            let next = left.iter().position(|p| [0.0, 1.0].iter().any(|t| near(p.at(*t), at, ENDS)));
            let Some(k) = next else { return Err(("an outline that does not close", "whose outline does not close".into())) };
            let piece = left.remove(k);
            walk.push(if near(piece.at(0.0), at, ENDS) { piece } else { piece.reversed() });
        }
    }
    Ok(told_outer(out))
}

/// The loops `out` around one region, the largest its outer one.
fn told_outer(out: Vec<Vec<Piece>>) -> Vec<Loop> {
    let area = |l: &[Piece]| regions::loop_area(l).abs();
    let outer = (0..out.len()).max_by(|a, b| area(&out[*a]).total_cmp(&area(&out[*b])));
    out.into_iter().enumerate().map(|(k, pieces)| Loop { pieces, outer: Some(k) == outer }).collect()
}

/// Whether two outlines have the same curves, in whatever order.
fn same(a: &Outline, b: &Outline) -> bool {
    let middles = |o: &Outline| o.curves.iter().map(|p| p.at(0.5)).collect::<Vec<_>>();
    let (a, b) = (middles(a), middles(b));
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(*p, *q, ENDS)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANE: [[f64; 3]; 3] = [[10.0, 0.0, 5.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

    /// A tagged face of the blob `blob`.
    fn tagged(blob: &str, tags: &[(&str, &[i32])], surface: Option<Surface>, around: Option<Vec<NamedEdge>>) -> StoredFace {
        let tags = tags.iter().map(|(kind, numbers)| (kind.to_string(), numbers.to_vec())).collect();
        StoredFace { face: TaggedFace { tags, surface }, forward: true, alone: None, around, borders: None, outline: None, courses: None, record: Some((blob.into(), 0)) }
    }

    /// The start face of the operation 7 within the polygons `loops`, whose points are in
    /// `PLANE`, `lift` above it.
    fn cap(blob: &str, tags: &[(&str, &[i32])], loops: &[&[V2]], lift: f64) -> StoredFace {
        let at = |p: V2| [p[0] + 10.0, p[1], 5.0 + lift];
        let line = |a: V2, b: V2| NamedEdge { curve: Some(EdgeCurve::Line { origin: at(a), direction: [b[0] - a[0], b[1] - a[1], 0.0] }), ends: Some((at(a), at(b))) };
        let edges = loops.iter().flat_map(|l| (0..l.len()).map(|k| line(l[k], l[(k + 1) % l.len()]))).collect();
        tagged(blob, tags, Some(Surface::Plane { origin: [0.0, 0.0, 5.0 + lift], normal: [0.0, 0.0, -1.0], u: [1.0, 0.0, 0.0] }), Some(edges))
    }

    fn sides(blob: &str, numbers: impl IntoIterator<Item = i32>) -> Vec<StoredFace> {
        numbers.into_iter().map(|n| tagged(blob, &[(&n.to_string(), &[7])], None, None)).collect()
    }

    fn square(x: f64, size: f64) -> [V2; 4] {
        [[x, 0.0], [x + size, 0.0], [x + size, size], [x, size]]
    }

    const OWN: &[(&str, &[i32])] = &[("1", &[7])];

    fn read(faces: &[StoredFace], characters: Option<usize>) -> Result<Outline, &'static str> {
        outline(faces, &[7, 8].into(), PLANE, characters).map_err(|why| why.0)
    }

    #[test]
    fn the_start_faces_of_an_extruded_text_are_its_outline() {
        // an o, whose hole is a loop of its own, and an l
        let hole: Vec<V2> = square(0.0, 1.0).iter().map(|p| [p[0] + 1.0, p[1] + 1.0]).collect();
        let mut faces = vec![cap("a", OWN, &[&square(0.0, 3.0), &hole], 0.0), cap("a", OWN, &[&square(5.0, 2.0)], 0.0)];
        faces.extend(sides("a", 3..15));
        faces.push(cap("a", &[("2", &[7])], &[&square(0.0, 3.0)], 4.0));
        let text = read(&faces, Some(2)).unwrap();
        assert_eq!(text.curves.len(), 12);
        assert_eq!(text.curves[0], Piece::Line([0.0, 0.0], [3.0, 0.0]));
        assert_eq!(text.loops.iter().map(|l| (l.pieces.len(), l.outer)).filter(|l| l.1).count(), 2);
        assert_eq!(text.loops.len(), 3);
        // the hole is no region: three characters need three
        faces.retain(|f| f.face.tags[0].0 != "14");
        faces.extend(sides("a", [20]));
        assert_eq!(read(&faces, Some(3)), Err("its faces not all kept"));
        // a text changed since has gaps in its numbers, with a region for each character
        assert_eq!(read(&faces, Some(2)).unwrap().curves.len(), 12);
        assert_eq!(read(&faces, None), Err("its faces not all kept"));
    }

    #[test]
    fn a_face_whose_hole_touches_its_outer_loop_has_both_loops() {
        // a frame of 10 mm: a sliver in its left side touches the outer loop at one corner and
        // the hole at the opposite one
        let outer: &[V2] = &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 8.0]];
        let sliver: &[V2] = &[[0.0, 8.0], [2.0, 8.0], [2.0, 7.0], [0.5, 7.0]];
        let hole: &[V2] = &[[2.0, 7.0], [2.0, 2.0], [8.0, 2.0], [8.0, 7.0]];
        let faces = |loops: &[&[V2]]| of_faces(&[&cap("a", OWN, loops, 0.0)], PLANE).map(|(o, touched)| (o.loops.iter().map(|l| (l.pieces.len(), l.outer)).collect::<BTreeSet<_>>(), touched)).map_err(|w| w.0);
        assert_eq!(faces(&[outer, sliver, hole]), Ok(([(5, true), (4, false)].into(), true)));
        // two holes that touch each other and not the outer loop
        assert_eq!(faces(&[&square(-1.0, 20.0), sliver, hole]), Ok(([(4, true), (4, false)].into(), false)));
        // a text's outline stays one whose loops are apart
        assert_eq!(of_caps(&[&cap("a", OWN, &[outer, sliver, hole], 0.0)], PLANE).map_err(|w| w.0), Err("an outline that does not close"));
        let open = cap("a", OWN, &[outer], 0.0);
        let open = StoredFace { around: open.around.map(|e| e[1..].to_vec()), ..open };
        assert_eq!(of_faces(&[&open], PLANE).map_err(|w| w.0), Err("an outline that does not close"));
    }

    #[test]
    fn the_way_of_an_extruded_text_runs_from_its_start_faces_to_its_end_faces() {
        let end = |blob: &str, lift: f64| cap(blob, &[("2", &[7])], &[&square(0.0, 3.0)], lift);
        let way = |faces: &[StoredFace], z: f64| way(faces, &[7, 8].into(), [0.0, 0.0, z]);
        let mut faces = vec![cap("a", OWN, &[&square(0.0, 3.0)], 2.0), end("a", 1.6), end("a", 1.6)];
        assert_eq!(way(&faces, 1.0), Some(-1.0));
        assert_eq!(way(&faces, -1.0), Some(1.0));
        // the end of another feature's body, and one in another blob
        faces.push(cap("a", &[("2", &[7, 40])], &[&square(0.0, 3.0)], 9.0));
        faces.push(end("b", 9.0));
        assert_eq!(way(&faces, 1.0), Some(-1.0));
        assert_eq!(way(&faces[..1], 1.0), None);
        faces.push(end("a", 3.0));
        assert_eq!(way(&faces, 1.0), None);
    }

    #[test]
    fn a_profile_is_read_from_the_faces_its_extrude_made() {
        let made: BTreeSet<u64> = [7, 8].into();
        let cap = |blob: &str, kind: &str, x: f64, lift: f64| cap(blob, &[(kind, &[7])], &[&square(x, 3.0)], lift);
        let mut faces = vec![cap("a", "1", 0.0, 0.0), cap("a", "2", 0.0, 4.0)];
        faces.extend(sides("a", 3..7));
        // from the start faces to the end faces, whichever way their planes are written
        assert_eq!(started(&faces, &made, false), Some(([0.0, 0.0, 5.0], [0.0, 0.0, 1.0])));
        assert_eq!(started(&faces, &made, true), Some(([0.0, 0.0, 7.0], [0.0, 0.0, 1.0])));
        assert_eq!(profile(&faces, &made, PLANE).unwrap().curves.len(), 4);
        // a wall in two pieces has its number twice
        faces.extend(sides("a", [6]));
        assert_eq!(profile(&faces, &made, PLANE).unwrap().curves.len(), 4);
        // a blob whose side faces are not all kept says nothing
        faces.push(cap("b", "1", 9.0, 0.0));
        faces.extend(sides("b", 3..5));
        assert_eq!(profile(&faces, &made, PLANE).unwrap().curves.len(), 4);
        // two whole ones that differ: neither
        faces.extend(sides("b", 5..7));
        assert!(profile(&faces, &made, PLANE).is_none());
        // a symmetric extrude's walls have a tag for each half
        let halves = |n: i32| tagged("a", &[(&n.to_string(), &[7]), (&n.to_string(), &[8])], None, None);
        let mut faces = vec![cap("a", "1", 0.0, 0.0)];
        faces.extend((3..7).map(halves));
        assert_eq!(profile(&faces, &made, PLANE).unwrap().curves.len(), 4);
        // the body whole and, beside it, with a corner cut off
        let cut = [[0.0, 0.0], [3.0, 0.0], [3.0, 2.0], [2.0, 3.0], [0.0, 3.0]];
        faces.push(super::tests::cap("a", OWN, &[&cut], 0.0));
        faces.extend(sides("a", 3..7));
        assert_eq!(profile(&faces, &made, PLANE).unwrap().curves.len(), 4);
        // start faces at two heights, and no end face
        assert!(started(&[cap("a", "1", 0.0, 0.0), cap("a", "2", 0.0, 4.0), cap("a", "1", 0.0, 1.0)], &made, false).is_none());
        assert!(started(&faces[..1], &made, false).is_none());
        assert!(profile(&faces[..1], &made, PLANE).is_none());
    }

    #[test]
    fn the_start_faces_whose_edges_are_the_extrudes_own_walls_are_its_profile() {
        let made: BTreeSet<u64> = [7].into();
        // the walls of a square: planes across the sketch's
        let walls = |blob: &str, x: f64| {
            let planes = [([x, 0.0], [0.0, -1.0]), ([x + 3.0, 0.0], [1.0, 0.0]), ([x, 3.0], [0.0, 1.0]), ([x, 0.0], [-1.0, 0.0])];
            planes.into_iter().zip(3..).map(|((at, n), k): ((V2, V2), i32)| tagged(blob, &[(&k.to_string(), &[7])], Some(Surface::Plane { origin: [at[0] + 10.0, at[1], 5.0], normal: [n[0], n[1], 0.0], u: [0.0, 0.0, 1.0] }), None)).collect::<Vec<_>>()
        };
        // a join took a corner of its second copy, which ends there at the joined body
        let cut = [[0.0, 0.0], [3.0, 0.0], [3.0, 2.0], [0.0, 2.0]];
        let mut faces = vec![cap("a", OWN, &[&square(0.0, 3.0)], 0.0), cap("a", OWN, &[&cut], 0.0)];
        faces.extend(walls("a", 0.0));
        let read = profile(&faces, &made, PLANE).unwrap();
        assert_eq!((read.curves.len(), &read.curves[1]), (4, &Piece::Line([3.0, 0.0], [3.0, 3.0])));
        assert_eq!(traced(&faces, &made, PLANE).map(|o| o.curves.len()), Some(4));
        // another blob shows another one: neither
        faces.push(cap("b", OWN, &[&square(6.0, 3.0)], 0.0));
        faces.extend(walls("b", 6.0));
        assert!(profile(&faces, &made, PLANE).is_none());
        // one edge cut in two has two walls of one number
        let split = [[0.0, 0.0], [1.0, 0.0], [3.0, 0.0], [3.0, 3.0], [0.0, 3.0]];
        let mut faces = vec![cap("a", OWN, &[&split], 0.0)];
        faces.extend(sides("a", [3, 3, 4, 5, 6]));
        assert_eq!(traced(&faces, &made, PLANE).map(|o| o.curves.len()), Some(5));
        // a body kept at two times: the start face that lost an edge has as many as there are
        // numbers, the whole one its share of all the side faces
        let mut faces = vec![cap("a", OWN, &[&cut], 0.0), cap("a", OWN, &[&split], 0.0)];
        for twice in 0..2 {
            faces.extend(walls("a", 0.0));
            faces.push(faces[2 + 5 * twice].clone());
        }
        assert_eq!(traced(&faces, &made, PLANE).map(|o| o.curves.len()), Some(5));
        // a later feature took one side face away, its plane goes on in another one: the start
        // face alone, not where an edge lies in none or a higher number tells of more edges
        let notched = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [2.0, 1.0], [2.0, 0.0], [3.0, 0.0], [3.0, 3.0], [0.0, 3.0]];
        let mut faces = vec![cap("a", OWN, &[&notched], 0.0)];
        let wall = |k: i32, at: V2, n: V2| tagged("a", &[(&k.to_string(), &[7])], Some(Surface::Plane { origin: [at[0] + 10.0, at[1], 5.0], normal: [n[0], n[1], 0.0], u: [0.0, 0.0, 1.0] }), None);
        faces.extend([wall(3, [0.0, 0.0], [0.0, -1.0]), wall(4, [1.0, 0.0], [1.0, 0.0]), wall(5, [1.0, 1.0], [0.0, -1.0]), wall(6, [2.0, 0.0], [-1.0, 0.0])]);
        faces.extend([wall(8, [3.0, 0.0], [1.0, 0.0]), wall(9, [0.0, 3.0], [0.0, 1.0]), wall(10, [0.0, 0.0], [-1.0, 0.0])]);
        assert_eq!(traced(&faces, &made, PLANE).map(|o| o.curves.len()), Some(8));
        assert!(profile(&faces, &made, PLANE).is_none());
        let gone = faces.remove(3);
        assert!(traced(&faces, &made, PLANE).is_none());
        faces.extend([gone, wall(12, [9.0, 0.0], [1.0, 0.0]), wall(13, [9.0, 9.0], [1.0, 0.0])]);
        assert!(traced(&faces, &made, PLANE).is_none());
    }

    #[test]
    fn faces_a_later_feature_made_or_changed_are_no_outline() {
        let mut faces = vec![cap("a", OWN, &[&square(0.0, 3.0)], 0.0)];
        faces.extend(sides("a", 3..7));
        // a copy by the operation 40, and a face grown together with one of another feature
        faces.push(cap("a", &[("1", &[7, 40])], &[&square(20.0, 3.0)], 0.0));
        faces.push(cap("a", &[("1", &[7]), ("1", &[31])], &[&square(0.0, 30.0)], 0.0));
        assert_eq!(read(&faces, Some(1)).unwrap().curves.len(), 4);
        // a corner cut off since: an edge without its side face
        let cut = [[0.0, 0.0], [3.0, 0.0], [3.0, 2.0], [2.0, 3.0], [0.0, 3.0]];
        faces[0] = cap("a", OWN, &[&cut], 0.0);
        assert_eq!(read(&faces, Some(1)), Err("its faces not all kept"));
        // another blob keeps the whole body
        faces.push(cap("b", OWN, &[&square(0.0, 3.0)], 0.0));
        faces.extend(sides("b", 3..7));
        assert_eq!(read(&faces, Some(1)).unwrap().curves.len(), 4);
        // a third one in another place: which of them the sketch holds is not told
        faces.push(cap("c", OWN, &[&square(1.0, 3.0)], 0.0));
        faces.extend(sides("c", 3..7));
        assert_eq!(read(&faces, Some(1)), Err("two outlines"));
        assert_eq!(read(&faces[1..2], Some(1)), Err("its faces not kept"));
    }

    #[test]
    fn an_embossed_text_is_read_from_the_floors_it_sank() {
        let read = |stored: &[StoredFace], characters: Option<usize>| embossed(stored, &[7, 8, 9].into(), PLANE, characters).map_err(|why| why.0);
        let floor = |loops: &[&[V2]]| cap("a", &[("431", &[7, -9, 8])], loops, -1.0);
        let walls = |n: i32| (0..n).map(|k| tagged("a", &[(&(488 + k).to_string(), &[7, -9])], None, None));
        // the face around the text names one of its operations too, but lies along the plane
        let start = cap("a", &[("431", &[7, -9])], &[&square(-5.0, 20.0)], 0.0);
        let mut faces = vec![floor(&[&square(0.0, 3.0), &square(1.0, 1.0)]), start];
        faces.extend(walls(8));
        let got = read(&faces, Some(1)).unwrap();
        assert_eq!((got.curves.len(), got.loops.len()), (8, 2));
        // the numbers of the walls follow one on another: letters that touch are one region
        assert_eq!(read(&faces, Some(2)).unwrap().curves.len(), 8);
        // with a gap in them only the characters say it is whole
        faces.pop();
        faces.push(tagged("a", &[("499", &[7, -9])], None, None));
        assert_eq!(read(&faces, Some(1)).unwrap().curves.len(), 8);
        assert_eq!(read(&faces, Some(2)), Err("its faces not all kept"));
        assert_eq!(read(&faces, None), Err("its faces not all kept"));
        faces.pop();
        assert_eq!(read(&faces, Some(1)), Err("its faces not all kept"));
        assert_eq!(read(&faces[1..], Some(1)), Err("its faces not kept"));
    }

    #[test]
    fn texts_in_parallel_planes_under_one_symmetric_extrude_are_an_outline_each() {
        let far = [[10.0, 0.0, 25.0], PLANE[1], PLANE[2]];
        let read = |faces: &[StoredFace], characters| outlines(faces, &[7, 8].into(), &[PLANE, far], characters).map_err(|why| why.0);
        let half = |n: i32| tagged("a", &[(&n.to_string(), &[7]), (&n.to_string(), &[8])], None, None);
        // both start faces lie half the length beside their planes; an edge of the second is cut
        // in two, which gives two walls of one number
        let split = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let mut faces = vec![cap("a", OWN, &[&split], 20.2), cap("a", OWN, &[&square(0.0, 3.0)], 0.2), cap("a", &[("2", &[8])], &[&square(0.0, 3.0)], -0.2)];
        faces.extend([3, 4, 5, 6, 7, 7, 8, 9, 10].map(half));
        let got = read(&faces, Some(3)).unwrap();
        assert_eq!(got.iter().map(|o| o.curves.len()).collect::<Vec<_>>(), [4, 5]);
        assert_eq!(got[0].curves[0], Piece::Line([0.0, 0.0], [3.0, 0.0]));
        // a wall gone, and with it an edge without its side face
        let wall = faces.pop().unwrap();
        assert_eq!(read(&faces, Some(2)), Err("its faces not all kept"));
        // no start face near one of the planes
        faces.push(wall);
        assert!(read(&faces[1..], Some(2)).is_err());
        // a wall that names another feature's number too is none of the extrude's own
        let other = tagged("a", &[("3", &[7]), ("3", &[40])], None, None);
        assert_eq!(own(&[other], &[7, 8].into()).count(), 0);
    }

    #[test]
    fn a_text_is_refused_where_its_outline_is_not_plain() {
        let whole = |cap: StoredFace| -> Vec<StoredFace> { std::iter::once(cap).chain(sides("a", 3..11)).collect() };
        // two loops that touch at a point
        let touching = [[3.0, 3.0], [4.0, 3.0], [4.0, 4.0], [3.0, 4.0]];
        assert_eq!(read(&whole(cap("a", OWN, &[&square(0.0, 3.0), &touching], 0.0)), Some(1)), Err("an outline that does not close"));
        let mut two = whole(cap("a", OWN, &[&square(0.0, 3.0)], 0.0));
        two.push(cap("a", OWN, &[&square(5.0, 3.0)], 1.0));
        assert_eq!(read(&two, Some(2)), Err("a start beside the sketch's plane"));
        let mut unread = cap("a", OWN, &[&square(0.0, 3.0)], 0.0);
        unread.around = None;
        assert_eq!(read(&whole(unread), Some(1)), Err("edges not read"));
    }

    #[test]
    fn an_arc_runs_through_the_point_between_its_ends() {
        let flat = |p: [f64; 3]| -> V2 { [p[0], p[1]] };
        let arc = |a: [f64; 3], b: [f64; 3]| NamedEdge { curve: Some(EdgeCurve::Ellipse { centre: [0.0; 3], normal: [0.0, 0.0, 1.0], major: [1.0, 0.0, 0.0], radius: 2.0, ratio: 1.0 }), ends: Some((a, b)) };
        let (a, b, top, under) = ([2.0, 0.0, 0.0], [-2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, -2.0, 0.0]);
        let sweep = |ends: ([f64; 3], [f64; 3]), along: &[[f64; 3]]| match piece(&arc(ends.0, ends.1), Some(along), &flat, true) {
            Ok(Piece::Arc { sweep, .. }) => sweep / PI,
            other => panic!("{other:?}"),
        };
        assert!((sweep((a, b), &[a, top, b]) - 1.0).abs() < 1e-12);
        assert!((sweep((a, b), &[a, under, b]) + 1.0).abs() < 1e-12);
        assert!((sweep((a, top), &[a, under, b, top]) + 1.5).abs() < 1e-12);
        // the points run either way
        assert!((sweep((a, top), &[top, b, under, a]) + 1.5).abs() < 1e-12);
        assert!((sweep((a, a), &[]) - 2.0).abs() < 1e-12);
        assert_eq!(piece(&arc(a, b), None, &flat, true).unwrap_err().0, "edges not read");
        assert_eq!(piece(&arc(a, b), Some(&[a, b]), &flat, true).unwrap_err().0, "edges not read");
    }

    #[test]
    fn a_spline_is_an_edge_where_it_is_whole_and_near_enough() {
        let flat = |p: [f64; 3]| -> V2 { [p[0], p[1]] };
        let (a, b) = ([0.0; 3], [4.0, 0.0, 0.0]);
        let spline = |to: [f64; 3], tolerance: f64| NamedEdge {
            curve: Some(EdgeCurve::Spline { degree: 2, knots: vec![0.0, 1.0], multiplicities: vec![3, 3], points: vec![a, [2.0, 3.0, 0.0], b], weights: None, closed: false, tolerance }),
            ends: Some((to, a)),
        };
        let read = |to: [f64; 3], tolerance: f64| piece(&spline(to, tolerance), None, &flat, true).map_err(|why| why.1);
        assert!(matches!(read(b, 0.0), Ok(Piece::Free { .. })));
        assert!(matches!(read(b, 2.1e-4), Ok(Piece::Free { .. })));
        assert_eq!(read(b, 0.02).unwrap_err(), "whose faces have an edge that is kept only to 0.020000 mm");
        // half of it, from its top to its start
        let Ok(Piece::Free { c, from, to }) = read([2.0, 1.5, 0.0], 0.0) else { panic!("no part") };
        assert!(near(c.at(from), [0.0, 0.0], 1e-9) && near(c.at(to), [2.0, 1.5], 1e-9));
        assert_eq!(read([2.0, 1.0, 0.0], 0.0).unwrap_err(), "whose faces have a part of a spline as an edge whose ends are not on it");
        // to be laid over a curve: kept nearly, or rational of a degree the sketch does not take
        let laid = |edge: &NamedEdge, drawn: bool| piece(edge, None, &flat, drawn).map_err(|why| why.0);
        assert!(laid(&spline(b, 0.02), false).is_ok());
        let rational = |weights: Vec<f64>| NamedEdge {
            curve: Some(EdgeCurve::Spline { degree: 5, knots: vec![0.0, 1.0], multiplicities: vec![6, 6], points: (0..6).map(|k| [f64::from(k) * 0.8, f64::from(k * (5 - k)), 0.0]).collect(), weights: Some(weights), closed: false, tolerance: 0.0 }),
            ends: Some((a, b)),
        };
        let sound = rational(vec![1.0, 0.9, 0.8, 0.8, 0.9, 1.0]);
        assert_eq!(laid(&sound, true).unwrap_err(), "edges not read");
        assert!(matches!(laid(&sound, false), Ok(Piece::Free { .. })));
        for bad in [vec![1.0, 0.9, 0.0, 0.8, 0.9, 1.0], vec![1.0, 1.0], vec![0.0; 6]] {
            assert_eq!(laid(&rational(bad), false).unwrap_err(), "edges not read");
        }
        // equal weights are none, so it is drawn
        for w in [1.0, 0.7] {
            assert!(matches!(laid(&rational(vec![w; 6]), true), Ok(Piece::Free { .. })));
        }
    }

    /// A text entity: an attribute, `lead` bytes, the font, `between` and the text.
    fn entity(lead: usize, between: &[u8], text: &str) -> Vec<u8> {
        let words = |s: &str| [(s.encode_utf16().count() as u32).to_le_bytes().to_vec(), s.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
        [&[1, 2, 3][..], ATTRIBUTE, &[0; 8], &vec![0; lead], &words("Arial"), between, &words(text), &[1, 0, 0, 0]].concat()
    }

    #[test]
    fn the_text_of_an_entity_is_read_in_each_of_its_forms() {
        let height = 0.5f64.to_le_bytes();
        let named = [&[0][..], &height, &[1], &90u64.to_le_bytes(), &[0, 0], &[3, 0, 0, 0], &[0; 3]].concat();
        let bare = [&[0][..], &height, &[0], &[1, 0, 0, 0], &[0, 1, 0]].concat();
        let early = [&[0][..], &height, &[3, 0, 0, 0], &[0; 3]].concat();
        for between in [named, bare, early] {
            assert_eq!(string(TEXTS[0], &entity(25, &between, "#6\n 6.5")).as_deref(), Some("#6\n 6.5"));
        }
        let older = [&height[..], &[0; 2], &[7; 24], &[1, 0, 0]].concat();
        assert_eq!(string(TEXTS[1], &entity(29, &older, "V2")).as_deref(), Some("V2"));
        assert_eq!(string(TEXTS[0], &entity(25, &[9; 16], "V2")), None);
        assert_eq!(string("00000000", &entity(25, &older, "V2")), None);
        assert_eq!(string(TEXTS[0], &[]), None);
    }
}
