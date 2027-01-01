//! The check of a design document against the solid stored in the part, as the plugin runs it
//! in SolidCraft and `autodesk2sc --as-plugin` models it (docs/inventor/MAPPING.md "Checking a rebuild",
//! "The plugin's loop"): the document is opened and measured, a feature SolidCraft cannot
//! build is left out and named, a fillet it refuses is asked another way and kept only when
//! the body after it is proven equal to the file's (so is one it builds, but not as the file
//! has it), a feature that leaves a body SolidCraft
//! cannot measure is found and left out; what is left undone (the user ended it, a design
//! SolidCraft does not open) is said and never costs the user the design.
//!
//! Nothing here runs SolidCraft: the caller gives a [`Host`] (the plugin: the `evaluate`
//! interface; `autodesk2sc`: `solidcraft-cli`).

use serde_json::{json, Value};

use crate::document;
use crate::drawn;
use crate::model::{Fillet, FilletWay, Loss, Part, SketchPlane, Step};
use crate::oracle::{self, Measure, Tolerance, Verdict};
use crate::Reference;

/// What opens and measures a design document.
pub trait Host {
    /// Opens `document` (`bytes`: the same as compact JSON) in place of the one before.
    fn open(&mut self, document: &Value, bytes: &[u8]) -> Result<(), String>;
    /// What SolidCraft says of the open design with its timeline rolled to just after the
    /// feature with the id `after` (`None`: to the end): `bodies` as the command
    /// `inspect.measure` gives them (a body it cannot measure has an `error` and no volume)
    /// and `timeline` (`id`, `name`, `error`, `warning`, `ms` of each feature), as
    /// `solidcraft-cli eval` prints both. `Err` when the design cannot be opened or measured.
    fn look(&mut self, after: Option<u64>) -> Result<Value, String>;
    /// The same for a body given as STEP text, opened in place of the design before: the
    /// solid stored in the part (`stored`), or the body the file had after a feature.
    fn solid(&mut self, step: &str, stored: bool) -> Result<Value, String>;
    /// The faces of each body with the timeline of the open design rolled to just after the
    /// feature `after`, as `model.faces` gives them.
    fn faces(&mut self, _after: u64) -> Result<Vec<(String, Vec<Value>)>, String> {
        Err("the faces of the design cannot be asked for".into())
    }
    /// Whether the user gave up; the check then ends with what it has.
    fn cancelled(&mut self) -> bool {
        false
    }
}

/// Why a chamfer is left out of which SolidCraft cuts neither side as the file has it.
pub const NEITHER_SIDE: &str =
    "the cut it makes is not the file's, with the first distance on either of the two faces";

/// The most fillets asked of SolidCraft another way in one part.
pub const MAX_WAYS: usize = 8;

/// The time (ms) SolidCraft takes to open and measure a design of `bytes` whose features
/// took `timeline_ms` to build, estimated: measured on 21 parts, the whole took at most
/// twice the features' own time plus a second for each megabyte.
pub fn open_ms(timeline_ms: f64, bytes: usize) -> f64 {
    2.0 * timeline_ms + bytes as f64 / 1000.0
}

/// The time (ms) to open and measure a STEP text of `bytes`, before it is done: up to
/// 3 s for each megabyte were measured.
pub fn solid_open_ms(bytes: usize) -> f64 {
    3.0 * bytes as f64 / 1000.0
}

/// What the check opened.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Spent {
    /// SolidCraft's time for it as estimated from its features' times ([`open_ms`]), ms: what
    /// an assembly takes a part's history to cost when it opens it again.
    pub ms: f64,
    /// Designs opened after the stored solid and the history as it is written.
    pub rounds: usize,
}

/// Why a feature is not in the design although the converter wrote it.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// SolidCraft could not build it: its error.
    Refused(String),
    /// SolidCraft built it without an error, but cannot measure the body it leaves: the
    /// body's error.
    Unmeasured(String),
    /// It is built from a sketch or feature that is left out: that one's name.
    Needs(String),
}

/// A sketch or feature left out of the design.
#[derive(Debug, Clone, PartialEq)]
pub struct LeftOut {
    pub name: String,
    pub sketch: bool,
    pub why: Why,
}

/// The loss item for a feature SolidCraft refuses (code `feature-refused`, dropped).
pub fn refused_loss(name: &str, reason: &str) -> Loss {
    Loss {
        severity: "dropped",
        subject: name.to_string(),
        message: format!(
            "feature {name} is left out: SolidCraft could not build it ({})",
            short(reason)
        ),
        code: "feature-refused",
    }
}

/// The loss item for a feature that leaves a body SolidCraft cannot measure (code
/// `feature-refused`, dropped).
pub fn unmeasured_loss(name: &str, reason: &str) -> Loss {
    Loss {
        severity: "dropped",
        subject: name.to_string(),
        message: format!(
            "feature {name} is left out: SolidCraft built it without an error, but cannot measure the body it leaves ({})",
            short(reason)
        ),
        code: "feature-refused",
    }
}

/// The loss item for a sketch SolidCraft refuses (code `sketch-refused`, dropped).
pub fn refused_sketch_loss(name: &str, reason: &str) -> Loss {
    Loss {
        severity: "dropped",
        subject: name.to_string(),
        message: format!(
            "sketch {name} is left out: SolidCraft refused a part of it ({})",
            short(reason)
        ),
        code: "sketch-refused",
    }
}

/// The loss item for a sketch whose face SolidCraft does not find (code `sketch-face`,
/// degraded): it lies on its own frame instead.
pub fn freed_sketch_loss(name: &str, reason: &str) -> Loss {
    Loss {
        severity: "degraded",
        subject: name.to_string(),
        message: format!(
            "sketch {name} was placed on a face; it is now a free plane at the same position: SolidCraft does not take the point given for the face ({})",
            short(reason)
        ),
        code: "sketch-face",
    }
}

fn short(reason: &str) -> String {
    reason.chars().take(300).collect()
}

impl LeftOut {
    pub fn loss(&self) -> Loss {
        let name = &self.name;
        match (&self.why, self.sketch) {
            (Why::Refused(reason), true) => refused_sketch_loss(name, reason),
            (Why::Refused(reason), false) => refused_loss(name, reason),
            (Why::Unmeasured(reason), _) => unmeasured_loss(name, reason),
            (Why::Needs(other), sketch) => Loss {
                severity: "dropped",
                subject: name.clone(),
                message: format!(
                    "{} {name} is left out: it is built from {other}, which SolidCraft could not build",
                    if sketch { "sketch" } else { "feature" }
                ),
                code: if sketch { "sketch-refused" } else { "feature-refused" },
            },
        }
    }
}

/// What the comparison with the stored solid gave.
#[derive(Debug, Clone, PartialEq)]
pub enum Compared {
    /// The stored solid cannot be carried over (the reader's reasons; the history was not
    /// opened), or SolidCraft does not read it right ([`oracle::unusable`]).
    NoReference(Vec<String>),
    /// The file holds no solid body ([`oracle::no_solid`]): what the history builds.
    NoSolid(Option<Measure>),
    /// The stored solid, the history, the verdict, its differences and its note.
    Solid {
        want: Measure,
        got: Option<Measure>,
        verdict: Verdict,
        differences: Vec<String>,
        note: Option<String>,
    },
    /// The history or the stored solid could not be measured at all: which, and
    /// SolidCraft's error.
    Failed(String),
    /// Nothing was opened or measured, on the user's request ([`unchecked`]).
    Skipped,
}

/// The design the user can be given and what is known of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    /// The part as it is written: fillets asked another way, refused features left out.
    pub part: Part,
    /// Its design document.
    pub document: Value,
    /// The losses of the document's writer and of the helps, to go after the part's own.
    pub losses: Vec<Loss>,
    pub compared: Compared,
    /// The history as it was last measured, and the stored solid as SolidCraft reads it,
    /// when they were.
    pub history: Option<Measure>,
    pub stored: Option<Measure>,
    /// How far the stored solid may be from the true part, mm (`Reference::tolerance`); 0
    /// without one.
    pub tolerance_mm: f64,
    /// How far the stored solid's edges lie off their faces, mm (`oracle::edge_gap`); 0
    /// when it was not compared.
    pub edge_gap_mm: f64,
    /// What was left out because SolidCraft could not build or measure it.
    pub left_out: Vec<LeftOut>,
    /// The fillets asked another way, each proven.
    pub ways: Vec<(String, FilletWay)>,
    /// The sketches written on their own frame and not on a face (name, why): SolidCraft finds
    /// no face at the point they were placed on, or builds another solid with them there.
    pub freed: Vec<(String, String)>,
    /// Features with an error in the design as it was last looked at that are still in
    /// `document` (name, error). Empty unless the design could not be looked at again.
    pub failed: Vec<(String, String)>,
    /// Bodies SolidCraft cannot measure in the design as it was last looked at (name,
    /// error), for which no feature could be blamed.
    pub unmeasured: Vec<(String, String)>,
    /// Whether `document` is the design that was looked at last: false when the helps
    /// ended after features were left out, before the design without them was opened.
    pub looked_at: bool,
    /// Why the helps stopped before they were through, when they did.
    pub stopped: Option<String>,
    pub spent: Spent,
}

impl Checked {
    /// The comparison as the rule looks at it ([`oracle::given`]).
    pub fn checked(&self) -> oracle::Checked {
        match &self.compared {
            Compared::NoReference(_) => oracle::Checked::NoReference,
            Compared::NoSolid(got) if oracle::builds_solid(got.as_ref()) => {
                oracle::Checked::SolidWhereNone
            }
            Compared::NoSolid(_) => oracle::Checked::NoSolid,
            Compared::Solid { verdict, .. } => oracle::Checked::Compared(*verdict),
            Compared::Failed(_) | Compared::Skipped => oracle::Checked::Failed,
        }
    }

    /// Every loss: the part's, the writer's and the helps'.
    pub fn all_losses(&self) -> impl Iterator<Item = &Loss> {
        self.part.losses.iter().chain(&self.losses)
    }

    /// Every lost feature ([`oracle::lost_features`]).
    pub fn lost(&self) -> Vec<String> {
        oracle::lost_features(&self.part.features, self.all_losses())
    }

    /// The lost features that stand in the way of the history ([`oracle::lost_that_count`]).
    pub fn lost_that_count(&self) -> Vec<String> {
        oracle::lost_that_count(&self.part.features, self.all_losses())
    }

    /// Which design the user gets ([`oracle::given`]).
    pub fn given(&self) -> oracle::Given {
        if self.compared == Compared::Skipped {
            return oracle::Given::ExactBodyUnchecked;
        }
        oracle::given(
            self.checked(),
            !self.lost_that_count().is_empty(),
            self.part.import_only(),
        )
    }
}

/// The features of a reply's timeline that have an error: id, name, error.
pub fn failed_features(reply: &Value) -> Vec<(u64, String, String)> {
    let timeline = reply.get("timeline").and_then(Value::as_array);
    timeline
        .into_iter()
        .flatten()
        .filter_map(|f| {
            Some((
                f.get("id")?.as_u64()?,
                f.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                f.get("error")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// The bodies of a reply that SolidCraft could not measure: name, error.
pub fn unmeasured_bodies(reply: &Value) -> Vec<(String, String)> {
    let bodies = reply.get("bodies").and_then(Value::as_array);
    bodies
        .into_iter()
        .flatten()
        .filter_map(|b| {
            Some((
                b.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                b.get("error")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// How SolidCraft's warning begins when no face is at the point a document's sketch is placed
/// on: it then puts the sketch on the nearest flat face that looks the same way, not on the
/// frame the document holds.
const NO_FACE: &str = "no face is at the point the sketch was placed on";

/// The sketches of a reply's timeline that SolidCraft moved to another face: id, warning.
fn moved_sketches(reply: &Value) -> Vec<(u64, String)> {
    let timeline = reply.get("timeline").and_then(Value::as_array);
    timeline
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let warning = f.get("warning")?.as_str()?;
            let said = warning.contains(NO_FACE);
            said.then_some((f.get("id")?.as_u64()?, warning.to_string()))
        })
        .collect()
}

/// `part` with the sketches of `moved` that stand on a face written on their own frame, and
/// their names with SolidCraft's words; `None` when there is none.
fn on_own_frames(part: &Part, moved: &[(u64, String)]) -> Option<(Part, Vec<(String, String)>)> {
    let mut part = part.clone();
    let mut freed = Vec::new();
    for (id, said) in moved {
        let at = usize::try_from(*id).ok().and_then(|id| id.checked_sub(1));
        if let Some(Step::Sketch(s)) = at.and_then(|at| part.steps.get_mut(at)) {
            if matches!(s.plane, SketchPlane::Face(_)) {
                s.plane = SketchPlane::Free;
                freed.push((s.name.clone(), said.clone()));
            }
        }
    }
    (!freed.is_empty()).then_some((part, freed))
}

/// The time the features of a reply's timeline took, ms.
fn timeline_ms(reply: &Value) -> f64 {
    let timeline = reply.get("timeline").and_then(Value::as_array);
    timeline
        .into_iter()
        .flatten()
        .filter_map(|f| f.get("ms").and_then(Value::as_f64))
        .sum()
}

/// The part's document as it is opened.
struct Written {
    part: Part,
    document: Value,
    losses: Vec<Loss>,
    bytes: Vec<u8>,
}

impl Written {
    fn new(part: Part, name: &str) -> Written {
        let written = document::write(&part, name);
        Written::of(part, written)
    }

    /// `written`: the document of `part`.
    fn of(part: Part, written: document::Document) -> Written {
        let bytes = serde_json::to_vec(&written.json).unwrap_or_default();
        Written {
            part,
            document: written.json,
            losses: written.losses,
            bytes,
        }
    }

    /// The id the document gives the step at `at`.
    fn id(at: usize) -> u64 {
        at as u64 + 1
    }

    /// The step with the document id `id`.
    fn step(&self, id: u64) -> Option<&Step> {
        self.part
            .steps
            .get(usize::try_from(id).ok()?.checked_sub(1)?)
    }
}

/// The run of the helps on one part.
struct Run<'a> {
    name: &'a str,
    host: &'a mut dyn Host,
    /// The body the file had just after the step of the feature with that index
    /// (`inventor_core::body_after`).
    after: &'a mut dyn FnMut(u32) -> Result<Reference, Vec<String>>,
    spent: Spent,
    /// The estimated time of the history's design when it was opened last.
    history_ms: f64,
    stopped: Option<String>,
}

impl Run<'_> {
    /// Whether the user has not ended the import; if so, `undone` (what is not done for
    /// it) goes to `stopped`.
    fn goes_on(&mut self, undone: &str) -> bool {
        if !self.host.cancelled() {
            return true;
        }
        self.stopped
            .get_or_insert_with(|| format!("{undone}: the import was cancelled"));
        false
    }

    /// Opens `written` and looks at it rolled to `after`; the cost is booked.
    fn open(&mut self, written: &Written, after: Option<u64>) -> Result<Value, String> {
        self.spent.rounds += 1;
        self.host.open(&written.document, &written.bytes)?;
        let reply = self.host.look(after);
        // a design that cannot be looked at took its time all the same
        let ms = reply.as_ref().map_or(self.history_ms, |r| {
            open_ms(timeline_ms(r), written.bytes.len())
        });
        self.spent.ms += ms;
        if reply.is_ok() && after.is_none() {
            self.history_ms = ms;
        }
        reply
    }

    /// The first emboss whose wall has no name yet, asked for in the open design, which is
    /// `written`: its place and the part with the name, or why there is none.
    fn wall(&mut self, written: &Written) -> Option<(usize, Result<Part, String>)> {
        let (at, wall) = written.part.steps.iter().enumerate().find_map(|(at, s)| match s {
            Step::Emboss(e) if e.wall.named.is_none() => Some((at, &e.wall)),
            _ => None,
        })?;
        self.spent.ms += self.history_ms;
        let named = self.host.faces(at as u64).and_then(|faces| {
            wall.find(&faces)
                .ok_or_else(|| "the cylinder it is wrapped around is not one face".to_string())
        });
        let part = named.map(|named| {
            let mut part = written.part.clone();
            if let Step::Emboss(e) = &mut part.steps[at] {
                e.wall.named = Some(named);
            }
            part
        });
        Some((at, part))
    }

    /// The part with its chamfers of an unsure side looked at in the open design, which is
    /// `written` and builds whole (MAPPING.md "Asked which way round"): those that cut what
    /// the file has are settled, the others turned, or left out when the other face was tried
    /// too. Whether a step is another one, and what was left out; `None` with none unsure.
    fn sides(
        &mut self,
        written: &Written,
        left_out: &[LeftOut],
    ) -> Option<(Part, bool, Vec<LeftOut>)> {
        let unsure = |s: &Step| matches!(s, Step::Chamfer(c) if c.unsure.is_some());
        if !written.part.steps.iter().any(unsure) {
            return None;
        }
        let mut part = written.part.clone();
        let refused: Vec<Loss> = left_out.iter().map(LeftOut::loss).collect();
        if !worth_asking(&part, &refused) {
            return Some((unasked(part), true, Vec::new()));
        }
        let mut out: Vec<(usize, Why)> = Vec::new();
        // SolidCraft's choice holds while the steps before it stay as they are
        let mut same = true;
        for at in 0..part.steps.len() {
            let Step::Chamfer(c) = &mut part.steps[at] else {
                continue;
            };
            let Some(asked) = &mut c.unsure else { continue };
            self.spent.ms += self.history_ms;
            let seen = self.host.faces(Written::id(at)).map(|f| asked.stands(&f));
            match seen {
                Ok(true) if same => {
                    part.settle(at);
                }
                Ok(true) => {}
                Ok(false) if c.turn() => same = false,
                Ok(false) => {
                    out.push((at, Why::Refused(NEITHER_SIDE.into())));
                    same = false;
                }
                Err(e) => {
                    out.push((at, Why::Refused(e)));
                    same = false;
                }
            }
        }
        if out.is_empty() {
            return Some((part, !same, Vec::new()));
        }
        let (part, left) = without(&part, &out);
        Some((part, true, left))
    }

    /// The feature whose step leaves the first body SolidCraft cannot measure, among the
    /// features with a document id below `before` (`None`: all), found by rolling the open
    /// design to one feature and to another, halving the range each time: its id and the
    /// body's error. `None` when the bodies are measured at the end of the range, or are
    /// already unmeasurable before its first feature (a body brought in whole).
    fn unmeasured_at(&mut self, written: &Written, before: Option<u64>) -> Option<(u64, String)> {
        let features: Vec<u64> = (0..written.part.steps.len())
            .filter(|&at| !matches!(written.part.steps[at], Step::Sketch(_) | Step::Import(_)))
            .map(Written::id)
            .filter(|&id| before.map_or(true, |b| id < b))
            .collect();
        let mut reason = None;
        // whether the design rolled to just after the feature `id` holds such a body
        let mut bad = |run: &mut Run<'_>, id: u64| {
            let found = run
                .host
                .look(Some(id))
                .ok()
                .and_then(|r| unmeasured_bodies(&r).into_iter().next());
            let is = found.is_some();
            if let Some((_, error)) = found {
                reason = Some(error);
            }
            is
        };
        let last = *features.last()?;
        if !bad(self, last) {
            return None;
        }
        // after features[good] the bodies are measured (-1: before the first), after features[at] not
        let (mut good, mut at) = (-1_isize, features.len() as isize - 1);
        while at - good > 1 {
            let middle = (good + at) / 2;
            if bad(self, features[middle as usize]) {
                at = middle;
            } else {
                good = middle;
            }
        }
        let found = features[at as usize];
        // a body brought in whole can be the one: then no feature is to blame
        if good < 0 && found > 1 && bad(self, found - 1) {
            return None;
        }
        Some((found, reason.unwrap_or_default()))
    }

    /// For the fillet step at `at` that SolidCraft refuses as the file has it: another way
    /// to ask for it whose body SolidCraft builds and measures equal to the body the file
    /// had just after the fillet's own step, with the part written that way and the look at
    /// its end. `None` when there is none, when it cannot be proven (no single readable
    /// body of that moment in the file) or when the user ended the import.
    fn another_way(&mut self, written: &Written, at: usize) -> Option<(FilletWay, Written, Value)> {
        let Step::Fillet(asked) = &written.part.steps[at] else {
            return None;
        };
        let feature = asked.feature?;
        let fillet = asked.name.clone();
        let mut ways = vec![FilletWay::PickedOnly];
        if splits(&written.part, &written.part.steps[at]).is_some() {
            ways.push(FilletWay::EdgeByEdge);
        }
        let (want, tolerance) = self.files_body(&fillet, feature)?;
        ways.into_iter().find_map(|way| {
            let (other, end) = self.proven(written, &fillet, feature, way, &want, &tolerance)?;
            Some((way, other, end))
        })
    }

    /// The body the file had just after the step of the feature `feature`, which the fillet
    /// `fillet` is of, as SolidCraft measures it. `None` when the file has no single readable
    /// body of that moment or the user ended the import.
    fn files_body(&mut self, fillet: &str, feature: u32) -> Option<(Measure, Tolerance)> {
        if !self.goes_on(&not_asked(fillet)) {
            return None;
        }
        let body = (self.after)(feature).ok()?;
        self.spent.rounds += 1;
        let reply = self.host.solid(&body.step, false);
        self.spent.ms += reply
            .as_ref()
            .map_or(solid_open_ms(body.step.len()), |r| {
                open_ms(timeline_ms(r), body.step.len())
            });
        let want = Measure::from_reply(&reply.ok()?)
            .filter(|m| oracle::unusable(m, body.solids, body.faces).is_empty())?
            .with_pieces(body.pieces);
        Some((want, body.tolerance))
    }

    /// The part with the fillet `fillet` (of the feature `feature`) asked `way`, and the look
    /// at its end, when SolidCraft builds it and the body after that feature equals `want`,
    /// the file's body of that moment. The design stays open.
    fn proven(
        &mut self,
        written: &Written,
        fillet: &str,
        feature: u32,
        way: FilletWay,
        want: &Measure,
        tolerance: &Tolerance,
    ) -> Option<(Written, Value)> {
        if !self.goes_on(&not_asked(fillet)) {
            return None;
        }
        let other = Written::new(written.part.with_fillet_asked(fillet, way)?, self.name);
        // the design up to the last step of the fillet's feature
        let end = Written::id(last_of(&other.part, feature)?);
        let cut = self.open(&other, Some(end)).ok()?;
        let built = failed_features(&cut).iter().all(|(id, _, _)| *id > end);
        if !built || !unmeasured_bodies(&cut).is_empty() || !equal(want, &cut, tolerance) {
            return None;
        }
        let reply = self.host.look(None).ok()?;
        self.history_ms = open_ms(timeline_ms(&reply), other.bytes.len());
        Some((other, reply))
    }

    /// The first fillet of several edges after which the bodies of the open design `written`
    /// are not the file's (looked for by halving), asked as one fillet for each edge, when
    /// the body after its feature is the file's then: its name, the part and the look at its
    /// end.
    fn departing_by_edges(&mut self, written: &Written) -> Option<(String, Written, Value)> {
        let steps = &written.part.steps;
        // each feature with such a fillet once, with the bodies after its last step; all are
        // looked at now, because the file's bodies are opened in place of the design
        let mut looks: Vec<(u32, String, Value)> = Vec::new();
        for fillet in steps.iter().filter_map(|s| splits(&written.part, s)) {
            let Some(feature) = fillet.feature else {
                continue;
            };
            if looks.iter().any(|(f, _, _)| *f == feature) {
                continue;
            }
            let end = Written::id(last_of(&written.part, feature)?);
            if let Ok(reply) = self.host.look(Some(end)) {
                looks.push((feature, fillet.name.clone(), reply));
            }
        }
        let mut open: Vec<usize> = (0..looks.len()).collect();
        let mut departs = None;
        while let Some(&i) = open.get(open.len() / 2) {
            let (feature, name, reply) = &looks[i];
            match self.files_body(name, *feature) {
                None => open.retain(|&j| j != i),
                Some((want, tolerance)) if equal(&want, reply, &tolerance) => {
                    open.retain(|&j| j > i)
                }
                Some(body) => {
                    open.retain(|&j| j < i);
                    departs = Some((*feature, body));
                }
            }
        }
        let (feature, (want, tolerance)) = departs?;
        steps
            .iter()
            .filter_map(|s| splits(&written.part, s))
            .filter(|f| f.feature == Some(feature))
            .find_map(|f| {
                let way = FilletWay::EdgeByEdge;
                let (other, end) =
                    self.proven(written, &f.name, feature, way, &want, &tolerance)?;
                Some((f.name.clone(), other, end))
            })
    }
}

/// What is not done when the user ends the import before a fillet is asked another way.
fn not_asked(fillet: &str) -> String {
    format!("fillet {fillet} was not asked of SolidCraft another way")
}

/// Whether the bodies of `reply` equal `want`, or as far as a body with approximated faces
/// can be shown to be equal.
fn equal(want: &Measure, reply: &Value, tolerance: &Tolerance) -> bool {
    oracle::verdict(want, Measure::from_reply(reply).as_ref(), tolerance).0 != Verdict::Differs
}

/// The place of the last fillet step of the feature with the index `feature`.
fn last_of(part: &Part, feature: u32) -> Option<usize> {
    part.steps
        .iter()
        .rposition(|s| matches!(s, Step::Fillet(f) if f.feature == Some(feature)))
}

/// The fillet `step` is, when it can be asked as one fillet for each edge: it has several
/// edges, and no mirror or pattern repeats it (that names it, and would repeat one edge only).
pub fn splits<'a>(part: &Part, step: &'a Step) -> Option<&'a Fillet> {
    let Step::Fillet(fillet) = step else {
        return None;
    };
    let repeated = || {
        part.steps.iter().any(|s| {
            matches!(s, Step::Mirror(_) | Step::Pattern(_))
                && s.needs().contains(&fillet.name.as_str())
        })
    };
    (fillet.edges.len() > 1 && !repeated()).then_some(fillet)
}

/// Whether `written` is a history SolidCraft builds whole whose bodies (`reply`) are not the
/// stored solid (`want`), although no lost feature counts.
fn whole_but_other(
    written: &Written,
    reply: &Value,
    want: &Measure,
    tolerance: &Tolerance,
    checked: &Checked,
) -> bool {
    let losses = written.part.losses.iter().chain(&written.losses);
    !equal(want, reply, tolerance)
        && checked.left_out.is_empty()
        && failed_features(reply).is_empty()
        && unmeasured_bodies(reply).is_empty()
        && oracle::lost_that_count(&written.part.features, losses).is_empty()
}

/// Such a history with every sketch that stands on a face put on its own frame: a point where
/// no face is can leave SolidCraft building another solid without a word on the sketch. Kept
/// only when the bodies equal the stored solid.
fn off_faces(
    run: &mut Run<'_>,
    written: Written,
    reply: Value,
    want: &Measure,
    tolerance: &Tolerance,
    checked: &mut Checked,
) -> (Written, Value) {
    if !whole_but_other(&written, &reply, want, tolerance, checked) {
        return (written, reply);
    }
    let said = "with its sketches on the faces the history builds another solid";
    let all: Vec<(u64, String)> = (0..written.part.steps.len())
        .map(|at| (Written::id(at), said.to_string()))
        .collect();
    let undone = "the sketches on faces were not tried on their own planes";
    let Some((part, freed)) = on_own_frames(&written.part, &all) else {
        return (written, reply);
    };
    if !run.goes_on(undone) {
        return (written, reply);
    }
    let other = Written::new(part, run.name);
    match run.open(&other, None) {
        Ok(end) if equal(want, &end, tolerance) => {
            checked.freed.extend(freed);
            (other, end)
        }
        _ => (written, reply),
    }
}

/// Such a history with the edges its sketches project drawn where the file has them: the edge
/// SolidCraft finds can be another or a part of the file's, without a word on the sketch. Kept
/// only when the bodies equal the stored solid.
fn edges_drawn(
    run: &mut Run<'_>,
    written: Written,
    reply: Value,
    want: &Measure,
    tolerance: &Tolerance,
    checked: &Checked,
) -> (Written, Value) {
    if !whole_but_other(&written, &reply, want, tolerance, checked) {
        return (written, reply);
    }
    let Some(part) = drawn::everywhere(&written.part) else {
        return (written, reply);
    };
    if !run.goes_on("the projected edges of its sketches were not tried drawn") {
        return (written, reply);
    }
    let other = Written::new(part, run.name);
    match run.open(&other, None) {
        Ok(end) if equal(want, &end, tolerance) => (other, end),
        _ => (written, reply),
    }
}

/// A history SolidCraft builds whole whose bodies are not the stored solid (`want`), although
/// no lost feature counts: its fillets of several edges are asked edge by edge where the
/// bodies depart from the file's, and that is kept only when the bodies at the end equal
/// the stored solid (docs/inventor/MAPPING.md "A fillet that builds another body"). `reply` is
/// the look at `written`, which is the open design.
fn by_edges(
    run: &mut Run<'_>,
    written: Written,
    reply: Value,
    want: &Measure,
    tolerance: &Tolerance,
    checked: &mut Checked,
) -> (Written, Value) {
    if !whole_but_other(&written, &reply, want, tolerance, checked) {
        return (written, reply);
    }
    let mut ways = Vec::new();
    let mut other: Option<(Written, Value)> = None;
    while checked.ways.len() + ways.len() < MAX_WAYS {
        let now = other.as_ref().map_or(&written, |(w, _)| w);
        let Some((name, next, end)) = run.departing_by_edges(now) else {
            break;
        };
        ways.push((name, FilletWay::EdgeByEdge));
        if equal(want, &end, tolerance) {
            checked.ways.extend(ways);
            return (next, end);
        }
        other = Some((next, end));
    }
    (written, reply)
}

/// The part without the steps at `out` and without every step built from one of them or
/// from one left out with them, and what was left out, in the steps' order. `why` gives the
/// reason for each of `out`.
fn without(part: &Part, out: &[(usize, Why)]) -> (Part, Vec<LeftOut>) {
    let mut left: Vec<LeftOut> = Vec::new();
    let mut kept = Vec::new();
    for (at, step) in part.steps.iter().enumerate() {
        let name = step.name();
        let sketch = matches!(step, Step::Sketch(_));
        let why = match out.iter().find(|(o, _)| *o == at) {
            Some((_, why)) => Some(why.clone()),
            None => step
                .needs()
                .into_iter()
                .find(|n| left.iter().any(|l| l.name == *n))
                .map(|n| Why::Needs(n.to_string())),
        };
        match why {
            Some(why) => left.push(LeftOut {
                name: name.to_string(),
                sketch,
                why,
            }),
            None => kept.push(step.clone()),
        }
    }
    let mut part = part.clone();
    part.steps = kept;
    part.forget_walls();
    for l in left.iter().filter(|l| !l.sketch) {
        // the feature of that name is no longer carried over
        let note = part
            .features
            .iter_mut()
            .find(|f| f.name == l.name && f.lost.is_none());
        if let Some(note) = note {
            note.lost = Some(match &l.why {
                Why::Refused(reason) => {
                    format!("SolidCraft could not build it ({})", short(reason))
                }
                Why::Unmeasured(reason) => {
                    format!(
                        "SolidCraft cannot measure the body it leaves ({})",
                        short(reason)
                    )
                }
                Why::Needs(other) => {
                    format!("it is built from {other}, which SolidCraft could not build")
                }
            });
        }
    }
    (part, left)
}

/// The history opened and looked at, then helped: see the module's text. `reply` is the
/// first look at `written`.
fn helped(
    run: &mut Run<'_>,
    mut written: Written,
    mut reply: Value,
    checked: &mut Checked,
) -> (Written, Value) {
    let mut asked: Vec<String> = Vec::new();
    let mut probed = false;
    loop {
        // the name of a wall holds until a step before it is left out or divided
        while let Some((at, found)) = run.wall(&written) {
            let (part, left) = match found {
                Ok(part) => (part, Vec::new()),
                Err(why) => without(&written.part, &[(at, Why::Refused(why))]),
            };
            written = Written::new(part, run.name);
            checked.left_out.extend(left);
            let end = match run.goes_on("the design with a wrapped emboss was not opened again") {
                true => run.open(&written, None),
                false => Err("the import was cancelled".into()),
            };
            match end {
                Ok(again) => reply = again,
                Err(e) => {
                    run.stopped.get_or_insert(format!(
                        "the design with a wrapped emboss could not be measured ({})",
                        short(&e)
                    ));
                    checked.looked_at = false;
                    return (written, reply);
                }
            }
        }
        // a sketch SolidCraft moved to another face goes back first: what follows it may
        // fail for that alone
        let moved = on_own_frames(&written.part, &moved_sketches(&reply));
        if let Some((part, freed)) = moved {
            let other = Written::new(part, run.name);
            checked.freed.extend(freed);
            written = other;
            let undone = "the design with its sketches on their own planes was not opened again";
            if !run.goes_on(undone) {
                checked.looked_at = false;
                break;
            }
            match run.open(&written, None) {
                Ok(again) => {
                    reply = again;
                    continue;
                }
                Err(e) => {
                    run.stopped.get_or_insert(format!("the design with its sketches on their own planes could not be measured ({})", short(&e)));
                    checked.looked_at = false;
                    break;
                }
            }
        }
        let failed = failed_features(&reply);
        let unmeasured = unmeasured_bodies(&reply);
        // The first feature that fails may only be the first to meet a body that an earlier
        // feature left unmeasurable: then that one is to blame (looked for once per part,
        // as in the script route); with no failed feature, the one that leaves such a body
        let first = failed.first().map(|(id, _, _)| *id);
        let culprit = if !unmeasured.is_empty() && (first.is_none() || !probed) {
            probed |= first.is_some();
            run.unmeasured_at(&written, first)
        } else {
            None
        };
        let out: Vec<(usize, Why)> = match (&culprit, failed.is_empty()) {
            (Some((id, error)), _) => vec![(*id as usize - 1, Why::Unmeasured(error.clone()))],
            (None, true) => {
                let Some((part, other, left)) = run.sides(&written, &checked.left_out) else {
                    break;
                };
                written = Written::new(part, run.name);
                checked.left_out.extend(left);
                if !other {
                    break;
                }
                let undone = "the design with a chamfer turned was not opened again";
                let end = match run.goes_on(undone) {
                    true => run.open(&written, None),
                    false => Err("the import was cancelled".into()),
                };
                match end {
                    Ok(again) => {
                        reply = again;
                        continue;
                    }
                    Err(e) => {
                        run.stopped.get_or_insert(format!(
                            "the design with a chamfer turned could not be measured ({})",
                            short(&e)
                        ));
                        checked.looked_at = false;
                        break;
                    }
                }
            }
            (None, false) => failed
                .iter()
                .filter(|(id, _, _)| written.step(*id).is_some())
                .map(|(id, _, error)| (*id as usize - 1, Why::Refused(error.clone())))
                .collect(),
        };
        let Some(&(at, _)) = out.first() else {
            break;
        };
        // a chamfer of an unsure side: the other face may have the room
        let mut part = written.part.clone();
        let turned = match &mut part.steps[at] {
            Step::Chamfer(c) => c.turn(),
            _ => false,
        };
        if turned
            && run.goes_on("a chamfer it refused was not tried on the other face")
        {
            let other = Written::new(part, run.name);
            if let Ok(end) = run.open(&other, None) {
                written = other;
                reply = end;
                continue;
            }
        }
        // a fillet, with nothing left out before it: the body it works on can be the file's
        let name = written.part.steps[at].name().to_string();
        let fillet = matches!(written.part.steps[at], Step::Fillet(_))
            && checked.left_out.is_empty()
            && checked.ways.len() < MAX_WAYS
            && !asked.contains(&name);
        if fillet {
            asked.push(name.clone());
            if let Some((way, other, end)) = run.another_way(&written, at) {
                checked.ways.push((name, way));
                written = other;
                reply = end;
                continue;
            }
        }
        // an extrude in whose sketch SolidCraft finds no profile: the edges the sketch projects
        // are drawn as the file has them, kept when the extrude is built from them
        let mut found = None;
        for (at, why) in &out {
            let name = written.part.steps[*at].name().to_string();
            let Why::Refused(error) = why else { continue };
            if !drawn::no_profile(error) || asked.contains(&name) {
                continue;
            }
            asked.push(name.clone());
            let Some((part, _)) = drawn::for_feature(&written.part, &name) else {
                continue;
            };
            if !run.goes_on("the projected edges of its sketch were not tried drawn") {
                break;
            }
            let other = Written::new(part, run.name);
            if let Ok(end) = run.open(&other, None) {
                if !failed_features(&end).iter().any(|(_, n, _)| *n == name) {
                    found = Some((other, end));
                    break;
                }
            }
        }
        if let Some((other, end)) = found {
            written = other;
            reply = end;
            continue;
        }
        // left out, with what is built from it
        let (part, left) = without(&written.part, &out);
        let other = Written::new(part, run.name);
        checked.left_out.extend(left);
        let undone =
            "the design without the features SolidCraft could not build was not opened again";
        if !run.goes_on(undone) {
            // written it is, whatever it cost: it is the design without what is known to fail
            written = other;
            checked.looked_at = false;
            break;
        }
        match run.open(&other, None) {
            Ok(again) => {
                written = other;
                reply = again;
            }
            Err(e) => {
                // SolidCraft opened the design with the features and not without them:
                // nothing more is known of it
                run.stopped.get_or_insert(format!("the design without the features SolidCraft could not build could not be measured ({})", short(&e)));
                written = other;
                checked.looked_at = false;
                break;
            }
        }
    }
    (written, reply)
}

/// Checks the history of `part` (`document`: its design document, named `name`) against the
/// solid stored in the file (`reference`: `inventor_core::reference`), with the helps, in `host`.
/// `after` gives the body the file had just after the step of the feature with an index
/// (`inventor_core::body_after`).
pub fn check(
    part: Part,
    document: document::Document,
    name: &str,
    reference: &Result<Reference, Vec<String>>,
    host: &mut dyn Host,
    after: &mut dyn FnMut(u32) -> Result<Reference, Vec<String>>,
) -> Checked {
    let mut written = Written::of(part, document);
    if !worth_asking(&written.part, []) {
        let part = unasked(written.part.clone());
        if part.steps.len() < written.part.steps.len() {
            written = Written::new(part, name);
        }
    }
    let written = written;
    let mut checked = Checked {
        part: written.part.clone(),
        document: Value::Null,
        losses: Vec::new(),
        compared: Compared::NoReference(Vec::new()),
        history: None,
        stored: None,
        tolerance_mm: reference.as_ref().map_or(0.0, |r| r.tolerance.mm),
        edge_gap_mm: 0.0,
        left_out: Vec::new(),
        ways: Vec::new(),
        freed: Vec::new(),
        failed: Vec::new(),
        unmeasured: Vec::new(),
        looked_at: true,
        stopped: None,
        spent: Spent::default(),
    };
    let finish = |mut checked: Checked, written: Written, compared: Compared| {
        let (written, left) = unnamed(written, name);
        checked.left_out.extend(left);
        checked.losses = written.losses;
        checked
            .losses
            .extend(checked.left_out.iter().map(LeftOut::loss));
        let freed = checked.freed.iter();
        checked
            .losses
            .extend(freed.map(|(name, said)| freed_sketch_loss(name, said)));
        checked.part = written.part;
        checked.document = written.document;
        checked.compared = compared;
        checked
    };
    // no reference from the reader ends it, but for a file with no solid body: whether the
    // history builds one is measured
    let stored = match reference {
        Err(reasons) if !oracle::no_solid(reasons) => {
            let compared = Compared::NoReference(reasons.clone());
            return finish(checked, written, compared);
        }
        Err(_) => None,
        Ok(r) => Some(r),
    };
    let mut run = Run {
        name,
        host,
        after,
        spent: Spent::default(),
        history_ms: 0.0,
        stopped: None,
    };
    // The stored solid, then the history as it is written. The
    // history is the design that stays open: the helps roll it.
    let want = stored.map(|r| {
        let solid = run.host.solid(&r.step, true);
        run.spent.ms += solid
            .as_ref()
            .map_or(solid_open_ms(r.step.len()), |s| {
                open_ms(timeline_ms(s), r.step.len())
            });
        match solid {
            Err(e) => Err(format!("the stored solid could not be measured: {e}")),
            Ok(s) => Measure::from_reply(&s)
                .ok_or_else(|| "SolidCraft finds no body in the stored solid".to_string()),
        }
    });
    let first = run
        .host
        .open(&written.document, &written.bytes)
        .and_then(|()| run.host.look(None));
    let reply = match first {
        Ok(reply) => reply,
        Err(error) => {
            let compared = match reference {
                Err(reasons) => Compared::NoReference(vec![
                    reasons.join(", "),
                    format!("the history could not be measured: {error}"),
                ]),
                Ok(_) => Compared::Failed(format!("the history could not be measured: {error}")),
            };
            return finish(checked, written, compared);
        }
    };
    run.history_ms = open_ms(timeline_ms(&reply), written.bytes.len());
    run.spent.ms += run.history_ms;
    let (mut written, mut reply) = helped(&mut run, written, reply, &mut checked);
    if let (Some(r), Some(Ok(want))) = (stored, &want) {
        if oracle::unusable(want, r.solids, r.faces).is_empty() {
            let want = want.clone().with_pieces(r.pieces);
            (written, reply) =
                by_edges(&mut run, written, reply, &want, &r.tolerance, &mut checked);
            (written, reply) =
                off_faces(&mut run, written, reply, &want, &r.tolerance, &mut checked);
            (written, reply) =
                edges_drawn(&mut run, written, reply, &want, &r.tolerance, &checked);
        }
    }
    checked.spent = run.spent;
    checked.stopped = run.stopped.take();
    checked.failed = failed_features(&reply)
        .into_iter()
        .filter(|(_, name, _)| written.part.steps.iter().any(|s| s.name() == name))
        .map(|(_, name, error)| (name, error))
        .collect();
    checked.unmeasured = unmeasured_bodies(&reply);
    let got = Measure::from_reply(&reply);
    checked.history = got.clone();
    checked.stored = want.as_ref().and_then(|w| w.as_ref().ok().cloned());
    let compared = match (stored, want) {
        (Some(r), Some(Ok(want))) => {
            let why = oracle::unusable(&want, r.solids, r.faces);
            let want = want.with_pieces(r.pieces);
            let (verdict, differences) = oracle::verdict(&want, got.as_ref(), &r.tolerance);
            // loose surfaces prove no history right, but one that differs from them is wrong
            let refuted = oracle::only_loose(&why) && verdict == oracle::Verdict::Differs;
            if why.is_empty() || refuted {
                // the tolerance the verdict used: with the gap SolidCraft reports on the stored body
                checked.tolerance_mm = oracle::tolerance_mm(&want, &r.tolerance);
                checked.edge_gap_mm = oracle::edge_gap(&want, &r.tolerance);
                let notes: Vec<String> = oracle::note(&want, got.as_ref(), verdict)
                    .into_iter()
                    .chain(oracle::gap_note(&want, got.as_ref(), &r.tolerance))
                    .chain(why)
                    .collect();
                let note = Some(notes.join("; ")).filter(|n| !n.is_empty());
                Compared::Solid {
                    want,
                    got,
                    verdict,
                    differences,
                    note,
                }
            } else {
                Compared::NoReference(why)
            }
        }
        (Some(_), Some(Err(error))) => Compared::Failed(error),
        _ => Compared::NoSolid(got),
    };
    finish(checked, written, compared)
}

/// Whether SolidCraft is worth asking which way round it cuts the unsure chamfers of `part`:
/// not when another lost feature counts, `more` losses beside the part's own, since the
/// history is then not the stored solid either way.
pub fn worth_asking<'a>(part: &'a Part, more: impl IntoIterator<Item = &'a Loss>) -> bool {
    let unsure: Vec<&Loss> = part
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Chamfer(c) => c.unsure.as_ref().map(|u| &u.loss),
            _ => None,
        })
        .collect();
    let others = part.losses.iter().filter(|l| !unsure.contains(l));
    !unsure.is_empty() && oracle::lost_that_count(&part.features, others.chain(more)).is_empty()
}

/// `part` without the chamfers of which SolidCraft was not asked which way round it cuts them
/// and without what is built from them, for a script or document nobody looks at; the losses
/// the converter gave them stay.
pub fn unasked(part: Part) -> Part {
    let steps = part.steps.iter().enumerate();
    let out: Vec<(usize, Why)> = steps
        .filter(|(_, s)| matches!(s, Step::Chamfer(c) if c.unsure.is_some()))
        .map(|(at, _)| (at, Why::Refused("it was not asked".into())))
        .collect();
    if out.is_empty() {
        return part;
    }
    let (mut part, left) = without(&part, &out);
    let needing = left.iter().filter(|l| matches!(l.why, Why::Needs(_)));
    part.losses.extend(needing.map(LeftOut::loss));
    part
}

/// `written` without the embosses whose wall SolidCraft was not asked the name of (the
/// document has them suppressed) and the chamfers it was not asked the side of.
/// For a history given without being opened, or not to its end.
fn unnamed(written: Written, name: &str) -> (Written, Vec<LeftOut>) {
    let steps = written.part.steps.iter().enumerate();
    let out: Vec<(usize, Why)> = steps
        .filter_map(|(at, s)| {
            let why = match s {
                Step::Emboss(e) if e.wall.named.is_none() => {
                    "SolidCraft was not asked for its name of the face it is wrapped around"
                }
                Step::Chamfer(c) if c.unsure.is_some() => {
                    "SolidCraft was not asked which of the two faces it takes first"
                }
                _ => return None,
            };
            Some((at, Why::Refused(why.to_string())))
        })
        .collect();
    if out.is_empty() {
        return (written, Vec::new());
    }
    let (part, left) = without(&written.part, &out);
    (Written::new(part, name), left)
}

/// What [`check`] gives when nothing is opened or measured, because the user asked for the
/// exact solid only (import option `content` = `exact`): the exact body when there is a
/// reference, without one the history as it is written (there is nothing else to give).
pub fn unchecked(
    part: Part,
    document: document::Document,
    name: &str,
    reference: &Result<Reference, Vec<String>>,
) -> Checked {
    let (written, left_out) = unnamed(Written::of(part, document), name);
    let compared = match reference {
        Err(reasons) if oracle::no_solid(reasons) => Compared::NoSolid(None),
        Err(reasons) => Compared::NoReference(reasons.clone()),
        Ok(_) => Compared::Skipped,
    };
    Checked {
        losses: written.losses.into_iter().chain(left_out.iter().map(LeftOut::loss)).collect(),
        part: written.part,
        document: written.document,
        compared,
        history: None,
        stored: None,
        tolerance_mm: reference.as_ref().map_or(0.0, |r| r.tolerance.mm),
        edge_gap_mm: 0.0,
        left_out,
        ways: Vec::new(),
        freed: Vec::new(),
        failed: Vec::new(),
        unmeasured: Vec::new(),
        looked_at: false,
        stopped: None,
        spent: Spent::default(),
    }
}

/// The report item that says the helps stopped early (code `check-stopped`, info), when
/// they did.
pub fn stopped_loss(checked: &Checked) -> Option<Loss> {
    let why = checked.stopped.as_ref()?;
    let message = format!(
        "The check of the rebuilt history was not finished: {why}"
    );
    Some(Loss {
        severity: "info",
        subject: "feature history".into(),
        message,
        code: "check-stopped",
    })
}

/// What is said of the faces that are not in the exact solid because they lie inside its
/// material.
pub const INSIDE: &str = "inside the material of the solid or have no area: they bound nothing, and the solid is the same without them";

/// The report item for an exact solid that lacks the `walls` faces the file stores inside its
/// material (code `faces-inside-solid`, info), when there are any.
pub fn inside_loss(walls: usize) -> Option<Loss> {
    (walls > 0).then(|| Loss {
        severity: "info",
        subject: "stored solid".into(),
        message: format!("Faces the file stores with the solid are not in it ({walls}). They lie {INSIDE}"),
        code: "faces-inside-solid",
    })
}

/// The facts of a check as JSON, for `NAME.plugin.json` and the plugin's report.
pub fn facts(checked: &Checked) -> Value {
    let named = |list: &[(String, String)]| -> Vec<Value> {
        list.iter()
            .map(|(name, error)| json!({ "name": name, "error": short(error.lines().next().unwrap_or("")) }))
            .collect()
    };
    let left: Vec<Value> = checked
        .left_out
        .iter()
        .map(|l| {
            let (why, text) = match &l.why {
                Why::Refused(e) => ("refused", e),
                Why::Unmeasured(e) => ("unmeasured body", e),
                Why::Needs(n) => ("needs", n),
            };
            json!({ "name": l.name, "why": why, "error": short(text.lines().next().unwrap_or("")) })
        })
        .collect();
    let ways: Vec<Value> = checked
        .ways
        .iter()
        .map(|(name, way)| {
            json!({ "name": name, "way": match way {
                FilletWay::PickedOnly => "picked edges only",
                FilletWay::EdgeByEdge => "one fillet for each edge",
            } })
        })
        .collect();
    json!({
        "left_out": left,
        "fillet_ways": ways,
        "freed_sketches": named(&checked.freed),
        "failed_features": named(&checked.failed),
        "unmeasured_bodies": named(&checked.unmeasured),
        "looked_at": checked.looked_at,
        "stopped": checked.stopped,
        "designs_opened": checked.spent.rounds,
        "estimated_ms": checked.spent.ms.round(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Fillet, FilletWay, Part, Step};
    use crate::oracle::Tolerance;

    /// Faces inside the material are named with their number, and only when there are any.
    #[test]
    fn faces_inside_the_solid_are_named() {
        assert!(inside_loss(0).is_none());
        let loss = inside_loss(6).unwrap();
        assert_eq!((loss.code, loss.severity), ("faces-inside-solid", "info"));
        assert!(loss.message.contains("(6)"), "{}", loss.message);
    }

    /// SolidCraft, played: `says` answers a look at the open design (the design, the feature
    /// id it is rolled to), `bodies` the look at a STEP text.
    struct Stub<F: FnMut(&Value, Option<u64>) -> Result<Value, String>> {
        says: F,
        open: Value,
        opened: usize,
        faces: Vec<Value>,
    }

    impl<F: FnMut(&Value, Option<u64>) -> Result<Value, String>> Host for Stub<F> {
        fn open(&mut self, document: &Value, bytes: &[u8]) -> Result<(), String> {
            assert_eq!(serde_json::from_slice::<Value>(bytes).unwrap(), *document);
            self.open = document.clone();
            self.opened += 1;
            Ok(())
        }
        fn look(&mut self, after: Option<u64>) -> Result<Value, String> {
            (self.says)(&self.open, after)
        }
        fn faces(&mut self, after: u64) -> Result<Vec<(String, Vec<Value>)>, String> {
            let mut faces = self.faces.clone();
            let features = self.open["features"].as_array().unwrap();
            let at = features.iter().find(|f| f["id"] == after);
            // a chamfer's cut: the size asked for first is the one along x
            if let Some(c) = at.filter(|f| f["type"] == "chamfer") {
                let (x, y) = match (c["flip"] == true, c["distance"] == "2 mm") {
                    (false, _) => (2.0, 1.0),
                    (true, true) => (1.0, 2.0),
                    (true, false) => (4.0, 4.0),
                };
                let long = f64::hypot(x, y);
                faces.push(json!({ "point": [x, 0.0, 0.0],
                    "plane_normal": [y / long, x / long, 0.0] }));
            }
            Ok(vec![("Body1".to_string(), faces)])
        }
        fn solid(&mut self, step: &str, _: bool) -> Result<Value, String> {
            self.open = Value::Null;
            Ok(json!({ "bodies": [body(step.len() as f64)] }))
        }
    }

    /// A body of the volume `v`.
    fn body(v: f64) -> Value {
        json!({ "name": "Body1", "volume_mm3": v, "area_mm2": 6.0 * v, "faces": 6, "closed": true,
                "bbox": { "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, v] }, "center_of_mass": [0.5, 0.5, v / 2.0] })
    }

    /// The stored solid, or the body after a feature: its STEP text is as long as its volume.
    fn stored(volume: usize) -> Reference {
        Reference {
            step: "x".repeat(volume),
            solids: 1,
            faces: 6,
            pieces: 1,
            walls: 0,
            tolerance: Tolerance::default(),
        }
    }

    /// The features of the design `d` up to the id `after`, as a timeline; `error` gives the
    /// error of a feature.
    fn timeline(
        d: &Value,
        after: Option<u64>,
        error: impl Fn(&Value) -> Option<&'static str>,
    ) -> Vec<Value> {
        let features = d["features"].as_array().unwrap().iter();
        features
            .filter(|f| after.map_or(true, |a| f["id"].as_u64().unwrap() <= a))
            .map(|f| {
                let mut t =
                    json!({ "id": f["id"], "name": f["name"], "type": f["type"], "ms": 10.0 });
                if let Some(e) = error(f) {
                    t["error"] = json!(e);
                }
                t
            })
            .collect()
    }

    fn built(timeline: &[Value], name: &str) -> bool {
        timeline
            .iter()
            .any(|t| t["name"] == name && t.get("error").is_none())
    }

    fn sample(feature: Option<u32>, edges: usize) -> Part {
        let mut part = crate::model::tests::sample();
        for step in &mut part.steps {
            if let Step::Fillet(f) = step {
                f.feature = feature;
                f.edges = (0..edges).map(|i| [i as f64, 0.0, 2.5]).collect();
            }
        }
        part
    }

    fn run<F: FnMut(&Value, Option<u64>) -> Result<Value, String>>(
        part: Part,
        says: F,
        after: Result<usize, Vec<String>>,
    ) -> (Checked, usize) {
        let mut host = Stub {
            says,
            open: Value::Null,
            opened: 0,
            faces: vec![round("F1:side:l1", 3.0), round("F2:side:l4", 5.0)],
        };
        let document = document::write(&part, "plate");
        let mut after = |_: u32| after.clone().map(stored);
        let checked = check(
            part,
            document,
            "plate",
            &Ok(stored(100)),
            &mut host,
            &mut after,
        );
        (checked, host.opened)
    }

    /// A face of `model.faces`: a cylinder about z.
    fn round(name: &str, radius: f64) -> Value {
        json!({ "name": name, "cylinder":
            { "origin": [0.0, 0.0, 7.0], "axis": [0.0, 0.0, -1.0], "radius": radius } })
    }

    /// The sample with its fillet replaced by an emboss around a cylinder of `radius`.
    fn wrapped(radius: f64) -> Part {
        let mut part = sample(None, 1);
        let sketch = part.steps.iter().find_map(|s| match s {
            Step::Sketch(s) => Some(s.name.clone()),
            _ => None,
        });
        for step in &mut part.steps {
            if let Step::Fillet(f) = step {
                *step = Step::Emboss(crate::model::Emboss {
                    name: f.name.clone(),
                    sketch: sketch.clone().unwrap(),
                    profiles: vec![[1.0, 1.0]],
                    depth: "1 mm".to_string(),
                    sunk: true,
                    wall: crate::model::Wall {
                        at: [radius, 0.0, 2.0],
                        centre: [0.0; 3],
                        axis: [0.0, 0.0, 1.0],
                        radius,
                        named: None,
                    },
                });
            }
        }
        part
    }

    fn embosses(document: &Value) -> Vec<Value> {
        let features = document["features"].as_array().unwrap().iter();
        features.filter(|f| f["type"] == "emboss").cloned().collect()
    }

    /// The document asks for the wall by SolidCraft's name: the check asks for it before it
    /// measures the history.
    #[test]
    fn the_wall_of_an_emboss_is_named_by_solidcraft() {
        let says = |d: &Value, after: Option<u64>| {
            let sunk = embosses(d).iter().any(|f| f["suppressed"] != true);
            let volume = if sunk { 100.0 } else { 104.0 };
            Ok(json!({ "bodies": [body(volume)], "timeline": timeline(d, after, |_| None) }))
        };
        let (checked, opened) = run(wrapped(5.0), says, Ok(100));
        assert_eq!(opened, 2);
        assert!(checked.left_out.is_empty());
        assert_eq!(checked.given(), oracle::Given::HistoryExact);
        let emboss = &embosses(&checked.document)[0];
        assert_eq!(emboss["face_names"], json!(["F2:side:l4"]));
        assert_eq!(emboss["face"], json!({ "body": "Body1", "at": [5.0, 0.0, 2.0] }));
        assert!(emboss.get("suppressed").is_none());
    }

    /// Without the name it is left out and named, never given flat or suppressed.
    #[test]
    fn an_emboss_whose_wall_is_not_found_is_left_out() {
        let says = |d: &Value, after: Option<u64>| {
            Ok(json!({ "bodies": [body(104.0)], "timeline": timeline(d, after, |_| None) }))
        };
        let (checked, _) = run(wrapped(4.0), says, Ok(100));
        assert_eq!(checked.left_out.len(), 1);
        assert!(embosses(&checked.document).is_empty());
        assert!(checked.losses.iter().any(|l| l.code == "feature-refused"));

        let part = wrapped(5.0);
        let document = document::write(&part, "plate");
        let checked = unchecked(part, document, "plate", &Ok(stored(100)));
        assert_eq!(checked.left_out.len(), 1);
        assert!(embosses(&checked.document).is_empty());
        assert!(checked.losses.iter().any(|l| l.code == "feature-refused"));
    }

    /// The sample with its fillet replaced by a chamfer of which it is not known which face
    /// SolidCraft takes first; in the file it cuts `x` along x and `y` along y.
    fn unsure(x: f64, y: f64) -> Part {
        let mut part = sample(None, 1);
        let loss = Loss {
            severity: "dropped",
            subject: "Chamfer1".into(),
            message: "an edge of Chamfer1 is not cut: it cannot be told".into(),
            code: "edge-kind",
        };
        for step in &mut part.steps {
            if let Step::Fillet(f) = step {
                *step = Step::Chamfer(crate::model::Chamfer {
                    name: f.name.clone(),
                    edges: f.edges.clone(),
                    distance: "2 mm".into(),
                    distance2: Some("1 mm".into()),
                    angle: None,
                    flip: false,
                    tangent_chain: true,
                    unsure: Some(crate::model::Unsure {
                        touches: std::array::from_fn(|i| match i {
                            0..=2 => [x, 0.0, i as f64],
                            _ => [0.0, y, i as f64],
                        }),
                        loss: loss.clone(),
                        turns: 0,
                    }),
                });
            }
        }
        part.losses.push(loss);
        part
    }

    /// The cut SolidCraft makes is looked at: as the file has it, turned once, turned by the
    /// sizes, or never the file's.
    #[test]
    fn a_chamfer_of_an_unsure_side_is_looked_at() {
        let says = |d: &Value, after: Option<u64>| {
            Ok(json!({ "bodies": [body(100.0)], "timeline": timeline(d, after, |_| None) }))
        };
        let chamfer = |d: &Value| {
            let features = d["features"].as_array().unwrap();
            features.iter().find(|f| f["type"] == "chamfer").cloned()
        };
        let count = |c: &Checked, code: &str| {
            let all = c.part.losses.iter().chain(&c.losses);
            all.filter(|l| l.code == code).count()
        };
        for (x, y, opened, flip) in [(2.0, 1.0, 1, false), (1.0, 2.0, 2, true), (4.0, 4.0, 3, true)]
        {
            let (checked, times) = run(unsure(x, y), says, Ok(100));
            let made = chamfer(&checked.document).expect("kept");
            assert_eq!(made["flip"] == true, flip);
            assert_eq!(made["distance"] == "1 mm", x == 4.0);
            assert_eq!(times, opened);
            assert_eq!((count(&checked, "chamfer-side"), count(&checked, "edge-kind")), (1, 0));
            assert!(checked.left_out.is_empty());
        }
        let (checked, _) = run(unsure(7.0, 1.0), says, Ok(100));
        assert_eq!(checked.left_out.len(), 1);
        assert_eq!((count(&checked, "chamfer-side"), count(&checked, "edge-kind")), (0, 1));
        assert!(chamfer(&checked.document).is_none());
    }

    /// Refused on the one face, a chamfer of an unsure side is tried on the other; nobody
    /// asked, it is left out.
    #[test]
    fn a_refused_chamfer_of_an_unsure_side_is_turned() {
        let says = |d: &Value, after: Option<u64>| {
            let timeline = timeline(d, after, |f| {
                (f["type"] == "chamfer" && f["flip"] != true).then_some("larger than the faces")
            });
            Ok(json!({ "bodies": [body(100.0)], "timeline": timeline }))
        };
        let (checked, _) = run(unsure(1.0, 2.0), says, Ok(100));
        assert!(checked.left_out.is_empty());
        let turned = |l: &Loss| l.code == "chamfer-side";
        assert!(checked.part.losses.iter().any(turned));

        let part = unsure(1.0, 2.0);
        let has = |p: &Part| p.steps.iter().any(|s| matches!(s, Step::Chamfer(_)));
        let alone = unasked(part.clone());
        assert!(!has(&alone));
        assert_eq!(alone.losses, part.losses);
        let document = document::write(&part, "plate");
        let checked = unchecked(part, document, "plate", &Ok(stored(100)));
        assert_eq!(checked.left_out.len(), 1);
    }

    /// The plate is 100 mm³ and the fillet takes 4 off; SolidCraft refuses the fillet.
    fn refuses_the_fillet(d: &Value, after: Option<u64>) -> Result<Value, String> {
        let timeline = timeline(d, after, |f| {
            (f["type"] == "fillet").then_some("no edge at the point\nmore")
        });
        Ok(json!({ "bodies": [body(100.0)], "timeline": timeline }))
    }

    /// The check asks for a fillet another way on the part it has; the converter does the
    /// same when it is told the way (`import_with`, the script route). Both must give the
    /// same part, but for the place of the loss in the list.
    #[test]
    fn a_fillet_asked_another_way_is_the_converters() {
        let path = format!(
            "{}/../../tests/fixtures/bar.ipt",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read(path).unwrap();
        let part = crate::import(&data, None).unwrap();
        let fillets: Vec<&Fillet> = part
            .steps
            .iter()
            .filter_map(|s| match s {
                Step::Fillet(f) => Some(f),
                _ => None,
            })
            .collect();
        assert!(!fillets.is_empty());
        let mut split = 0;
        for fillet in fillets {
            for way in [FilletWay::PickedOnly, FilletWay::EdgeByEdge] {
                let Some(mut here) = part.with_fillet_asked(&fillet.name, way) else {
                    assert!(way == FilletWay::EdgeByEdge && fillet.edges.len() < 2);
                    continue;
                };
                split += usize::from(way == FilletWay::EdgeByEdge);
                let mut there =
                    crate::import_with(&data, None, &[], &[(fillet.name.clone(), way)]).unwrap();
                assert_eq!(here.steps, there.steps, "{} {way:?}", fillet.name);
                let key = |l: &Loss| (l.subject.clone(), l.code, l.message.clone());
                here.losses.sort_by_key(key);
                there.losses.sort_by_key(key);
                assert_eq!(here, there, "{} {way:?}", fillet.name);
            }
        }
        assert!(split > 0, "the fixture has a fillet of more than one edge");
    }

    #[test]
    fn a_refused_feature_is_left_out_and_named() {
        let (checked, opened) = run(
            sample(None, 1),
            refuses_the_fillet,
            Err(vec![]));
        assert_eq!(opened, 2, "the history, and the history without the fillet");
        assert_eq!(
            checked.left_out,
            [LeftOut {
                name: "Fillet1".into(),
                sketch: false,
                why: Why::Refused("no edge at the point\nmore".into())
            }]
        );
        let features = checked.document["features"].as_array().unwrap();
        assert!(features.iter().all(|f| f["type"] != "fillet"));
        assert!(checked.part.steps.iter().all(|s| s.name() != "Fillet1"));
        let loss = checked.losses.last().unwrap();
        assert_eq!(
            (loss.code, loss.severity, loss.subject.as_str()),
            ("feature-refused", "dropped", "Fillet1")
        );
        assert_eq!(loss.message, "feature Fillet1 is left out: SolidCraft could not build it (no edge at the point\nmore)");
        assert!(checked
            .part
            .features
            .iter()
            .any(|f| f.name == "Fillet1" && f.lost.is_some()));
        // the design that is handed out holds no failed feature, and the lost one is named
        assert!(checked.failed.is_empty() && checked.looked_at && checked.stopped.is_none());
        assert_eq!(checked.lost_that_count(), ["Fillet1"]);
        assert!(matches!(
            &checked.compared,
            Compared::Solid {
                verdict: Verdict::Exact,
                ..
            }
        ));
        assert_eq!(checked.given(), oracle::Given::ExactBodyLost);
        assert_eq!(
            facts(&checked)["left_out"][0],
            json!({ "name": "Fillet1", "why": "refused", "error": "no edge at the point" })
        );
    }

    /// SolidCraft finds no face at the sketch's point and moves the sketch, with a warning
    /// alone; on its own frame it stays where the file has it.
    #[test]
    fn a_sketch_moved_to_another_face_is_put_on_its_own_frame() {
        let mut part = sample(None, 1);
        let on_face = |s: &mut Step| match s {
            Step::Sketch(s) => {
                s.plane = SketchPlane::Face([1.0, 2.0, 3.0]);
                Some(s.name.clone())
            }
            _ => None,
        };
        let name = part.steps.iter_mut().find_map(on_face).unwrap();
        let says = |d: &Value, after: Option<u64>| {
            let mut timeline = timeline(d, after, |_| None);
            let features = d["features"].as_array().unwrap();
            let mut moved = false;
            for (f, t) in features.iter().zip(&mut timeline) {
                if f["plane"]["type"] == "face" {
                    t["warning"] = json!("no face is at the point the sketch was placed on, [1, 2, 3]; the sketch is on the plane of the nearest flat face facing the same way: check it");
                    moved = true;
                }
            }
            let volume = if moved { 90.0 } else { 100.0 };
            Ok(json!({ "bodies": [body(volume)], "timeline": timeline }))
        };
        let (checked, opened) = run(part, says, Ok(100));
        assert_eq!(checked.given(), oracle::Given::HistoryExact);
        assert_eq!(opened, 2);
        assert!(checked.lost().is_empty() && checked.left_out.is_empty());
        let plane = checked.document["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name.as_str())
            .map(|f| f["plane"]["type"].clone());
        assert_eq!(plane, Some(json!("custom")));
        let losses: Vec<_> = checked.losses.iter().filter(|l| l.code == "sketch-face").collect();
        assert_eq!(losses.len(), 1);
        assert_eq!(losses[0].subject, name);
    }

    /// The same without the warning: the history is another solid, and on their own frames
    /// the sketches build the file's.
    #[test]
    fn sketches_go_off_their_faces_only_for_the_files_solid() {
        let mut part = sample(None, 1);
        for step in &mut part.steps {
            if let Step::Sketch(s) = step {
                s.plane = SketchPlane::Face([1.0, 2.0, 3.0]);
            }
        }
        for (off, kept) in [(100.0, true), (95.0, false)] {
            let says = |d: &Value, after: Option<u64>| {
                let mut features = d["features"].as_array().unwrap().iter();
                let on = features.any(|f| f["plane"]["type"] == "face");
                let volume = if on { 90.0 } else { off };
                let timeline = timeline(d, after, |_| None);
                Ok(json!({ "bodies": [body(volume)], "timeline": timeline }))
            };
            let (checked, _) = run(part.clone(), says, Ok(100));
            assert_eq!(checked.given() == oracle::Given::HistoryExact, kept);
            assert_eq!(!checked.freed.is_empty(), kept);
            assert_eq!(checked.losses.iter().any(|l| l.code == "sketch-face"), kept);
        }
    }

    /// A sketch that projects a round body edge: the plate, with such a circle in its sketch.
    fn projects_an_edge() -> Part {
        let mut part = sample(None, 1);
        for step in &mut part.steps {
            if let Step::Sketch(s) = step {
                s.items.push(crate::model::Item::ProjectedCircle {
                    id: "c1".into(),
                    at: [11.0, 10.0, 0.0],
                    center_at: [10.0, 10.0],
                    radius: 1.0,
                    construction: false,
                    body: None,
                });
            }
        }
        part
    }

    fn drawn_in(d: &Value) -> bool {
        // a projected curve is a link to its edge
        let mut features = d["features"].as_array().unwrap().iter();
        !features.any(|f| {
            let links = f["sketch"]["links"].as_array();
            links.is_some_and(|l| l.iter().any(|l| l["source"]["type"] == "edge"))
        })
    }

    /// The extrude is refused while its sketch projects the edge; drawn, it is built. Where it
    /// is refused all the same it is left out and the edge stays projected.
    #[test]
    fn an_edge_is_drawn_when_the_profile_is_not_found() {
        let point = "unknown profile at [1, 2]";
        let count = "2 profile points are given, but Sketch1 has 1 profiles";
        let none = "Sketch1 has no closed profiles";
        for (helps, error) in [(true, point), (true, count), (true, none), (false, point)] {
            let says = |d: &Value, after: Option<u64>| {
                let refused = !(helps && drawn_in(d));
                let timeline = timeline(d, after, |f| {
                    (refused && f["type"] == "extrude").then_some(error)
                });
                Ok(json!({ "bodies": [body(100.0)], "timeline": timeline }))
            };
            let (checked, _) = run(projects_an_edge(), says, Ok(100));
            assert_eq!(checked.given() == oracle::Given::HistoryExact, helps);
            assert_eq!(checked.left_out.is_empty(), helps);
            assert_eq!(drawn_in(&checked.document), helps);
            let named = checked.all_losses().filter(|l| l.code == "projection");
            assert_eq!(named.count(), usize::from(helps));
        }
    }

    /// Nothing is refused and the history is another solid: the edges are drawn only when
    /// that builds the file's.
    #[test]
    fn edges_are_drawn_only_for_the_files_solid() {
        for (drawn, kept) in [(100.0, true), (95.0, false)] {
            let says = |d: &Value, after: Option<u64>| {
                let volume = if drawn_in(d) { drawn } else { 90.0 };
                let timeline = timeline(d, after, |_| None);
                Ok(json!({ "bodies": [body(volume)], "timeline": timeline }))
            };
            let (checked, _) = run(projects_an_edge(), says, Ok(100));
            assert_eq!(checked.given() == oracle::Given::HistoryExact, kept);
            assert_eq!(checked.all_losses().any(|l| l.code == "projection"), kept);
        }
    }

    #[test]
    fn what_is_built_from_a_refused_sketch_goes_with_it() {
        let says = |d: &Value, after: Option<u64>| {
            let timeline = timeline(d, after, |f| match f["type"].as_str() {
                Some("sketch") => Some("invalid value"),
                Some("extrude") => Some("no profile"),
                Some("fillet") => Some("no body"),
                _ => None,
            });
            Ok(json!({ "bodies": [], "timeline": timeline }))
        };
        let (checked, opened) = run(sample(None, 1), says, Err(vec![]));
        assert_eq!(opened, 2);
        let left: Vec<(&str, &Why)> = checked
            .left_out
            .iter()
            .map(|l| (l.name.as_str(), &l.why))
            .collect();
        assert_eq!(
            left,
            [
                ("Sketch1", &Why::Refused("invalid value".into())),
                ("Extrusion1", &Why::Refused("no profile".into())),
                ("Fillet1", &Why::Refused("no body".into()))
            ]
        );
        let codes: Vec<&str> = checked.losses.iter().map(|l| l.code).collect();
        assert_eq!(
            codes,
            ["sketch-refused", "feature-refused", "feature-refused"]
        );
        assert!(checked.document["features"].as_array().unwrap().is_empty());
        // without the sketch alone, the extrusion would go too
        let (_, left) = without(&sample(None, 1), &[(0, Why::Refused("x".into()))]);
        assert_eq!(
            left[1],
            LeftOut {
                name: "Extrusion1".into(),
                sketch: false,
                why: Why::Needs("Sketch1".into())
            }
        );
        assert_eq!(left.len(), 2);
    }

    /// SolidCraft refuses the fillet as the file has it and builds it from the picked edges
    /// alone, taking `off` from the plate.
    fn builds_the_picked(off: f64) -> impl FnMut(&Value, Option<u64>) -> Result<Value, String> {
        move |d, after| {
            let timeline = timeline(d, after, |f| {
                (f["type"] == "fillet" && f.get("tangent_chain").is_none())
                    .then_some("the chain cannot be rounded")
            });
            let volume = if built(&timeline, "Fillet1") {
                100.0 - off
            } else {
                100.0
            };
            Ok(json!({ "bodies": [body(volume)], "timeline": timeline }))
        }
    }

    #[test]
    fn a_fillet_asked_another_way_is_kept_when_its_body_is_the_files() {
        // the file's body after the fillet is 96 mm³, and so is the final solid
        let part = sample(Some(7), 2);
        let mut host = Stub {
            says: builds_the_picked(4.0),
            open: Value::Null,
            opened: 0,
            faces: Vec::new(),
        };
        let document = document::write(&part, "plate");
        let mut asked = Vec::new();
        let mut after = |feature: u32| {
            asked.push(feature);
            Ok(stored(96))
        };
        let checked = check(
            part,
            document,
            "plate",
            &Ok(stored(96)),
            &mut host,
            &mut after);
        assert_eq!(asked, [7]);
        assert_eq!(
            checked.ways,
            [("Fillet1".to_string(), FilletWay::PickedOnly)]
        );
        assert!(checked.left_out.is_empty() && checked.failed.is_empty());
        assert!(matches!(
            &checked.part.steps[2],
            Step::Fillet(Fillet {
                tangent_chain: false,
                ..
            })
        ));
        assert_eq!(
            checked.document["features"][2]["tangent_chain"],
            json!(false)
        );
        assert!(checked
            .part
            .losses
            .iter()
            .any(|l| l.code == "fillet-way" && l.severity == "degraded"));
        assert!(matches!(
            &checked.compared,
            Compared::Solid {
                verdict: Verdict::Exact,
                ..
            }
        ));
        assert_eq!(checked.given(), oracle::Given::HistoryExact);
        assert_eq!(
            host.opened, 2,
            "the history, and the history with the fillet asked the other way"
        );
    }

    #[test]
    fn a_fillet_way_that_is_not_proven_is_not_kept() {
        // SolidCraft builds a fillet from the picked edges, but not the file's: 90, not 96
        let (checked, opened) = run(
            sample(Some(7), 2),
            builds_the_picked(10.0),
            Ok(96));
        assert!(checked.ways.is_empty());
        assert_eq!(checked.left_out.len(), 1);
        assert_eq!(
            checked.left_out[0].why,
            Why::Refused("the chain cannot be rounded".into())
        );
        // picked only, edge by edge (refused: no tangent_chain key), then without the fillet
        assert_eq!(opened, 4);
        assert!(checked.part.losses.iter().all(|l| l.code != "fillet-way"));
        // nor when the file has no readable body of that moment
        let (checked, opened) = run(
            sample(Some(7), 2),
            builds_the_picked(4.0),
            Err(vec!["no".into()]));
        assert!(checked.ways.is_empty() && checked.left_out.len() == 1);
        assert_eq!(opened, 2);
        // nor a fillet of which the file's feature is not known
        let (checked, _) = run(
            sample(None, 2),
            builds_the_picked(4.0),
            Ok(96));
        assert!(checked.ways.is_empty() && checked.left_out.len() == 1);
    }

    /// The plate with a fillet of two edges that SolidCraft builds: `one` mm³ is left when
    /// both edges are in one fillet, 96 mm³ when each has its own.
    fn builds_two_ways(one: f64) -> impl FnMut(&Value, Option<u64>) -> Result<Value, String> {
        move |d, after| {
            let timeline = timeline(d, after, |_| None);
            let volume = match (built(&timeline, "Fillet1 edge 2"), built(&timeline, "Fillet1")) {
                (true, _) => 96.0,
                (_, true) => one,
                _ => 100.0,
            };
            Ok(json!({ "bodies": [body(volume)], "timeline": timeline }))
        }
    }

    /// The check of that plate: `solid` mm³ is the stored solid, `after` the file's body after
    /// the fillet. With it, how many designs were opened and how often the file's body was asked.
    fn check_two_ways(part: Part, one: f64, solid: usize, after: usize) -> (Checked, usize, usize) {
        let mut host = Stub {
            says: builds_two_ways(one),
            open: Value::Null,
            opened: 0,
            faces: Vec::new(),
        };
        let document = document::write(&part, "plate");
        let mut asked = 0;
        let mut body_after = |_: u32| {
            asked += 1;
            Ok(stored(after))
        };
        let checked = check(
            part,
            document,
            "plate",
            &Ok(stored(solid)),
            &mut host,
            &mut body_after,
        );
        (checked, host.opened, asked)
    }

    #[test]
    fn a_fillet_that_builds_another_body_is_asked_edge_by_edge() {
        let (checked, opened, asked) = check_two_ways(sample(Some(7), 2), 90.0, 96, 96);
        assert_eq!((opened, asked), (2, 1));
        assert_eq!(
            checked.ways,
            [("Fillet1".to_string(), FilletWay::EdgeByEdge)]
        );
        assert_eq!(checked.given(), oracle::Given::HistoryExact);
        let names = |d: &Value| -> Vec<String> {
            let features = d["features"].as_array().unwrap().iter();
            features
                .filter(|f| f["type"] == "fillet")
                .map(|f| f["name"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(names(&checked.document), ["Fillet1", "Fillet1 edge 2"]);
        assert!(checked.part.losses.iter().any(|l| l.code == "fillet-way"));
    }

    #[test]
    fn edge_by_edge_never_changes_a_history_it_does_not_make_right() {
        let part = sample(Some(7), 2);
        let as_written = document::write(&part, "plate").json;
        // right already: nothing more is opened, the file's history is not asked
        let (checked, opened, asked) = check_two_ways(part.clone(), 96.0, 96, 96);
        assert_eq!((opened, asked), (1, 0));
        assert_eq!(checked.given(), oracle::Given::HistoryExact);
        assert_eq!(checked.document, as_written);
        // as (stored solid, file's body after the fillet, designs opened): edge by edge is
        // not the file's body after the fillet; it is, but the solid at the end is another;
        // the fillet as one is the file's, the bodies part ways elsewhere
        for (solid, after, opens) in [(80, 80, 2), (80, 96, 2), (80, 90, 1)] {
            let (checked, opened, _) = check_two_ways(part.clone(), 90.0, solid, after);
            assert_eq!(opened, opens, "{solid} {after}");
            assert!(checked.ways.is_empty());
            assert_eq!(checked.document, as_written);
            assert_eq!(checked.history.as_ref().unwrap().volume, 90.0);
            assert!(checked.part.losses.iter().all(|l| l.code != "fillet-way"));
            assert_eq!(checked.given(), oracle::Given::ExactBodyDiffers);
        }
        // a fillet of one edge has no other way
        let (checked, opened, asked) = check_two_ways(sample(Some(7), 1), 90.0, 96, 96);
        assert_eq!((opened, asked), (1, 0));
        assert!(checked.ways.is_empty());
        // nor has a part with a lost feature that counts: it gets the exact body anyway
        let mut lossy = part;
        lossy.losses.push(refused_loss("Shell1", "no"));
        let (checked, opened, asked) = check_two_ways(lossy, 90.0, 96, 96);
        assert_eq!((opened, asked), (1, 0));
        assert_eq!(checked.given(), oracle::Given::ExactBodyDiffers);
    }

    /// A host whose user has ended the import.
    struct Ended<H: Host>(H);

    impl<H: Host> Host for Ended<H> {
        fn open(&mut self, document: &Value, bytes: &[u8]) -> Result<(), String> {
            self.0.open(document, bytes)
        }
        fn look(&mut self, after: Option<u64>) -> Result<Value, String> {
            self.0.look(after)
        }
        fn solid(&mut self, step: &str, stored: bool) -> Result<Value, String> {
            self.0.solid(step, stored)
        }
        fn cancelled(&mut self) -> bool {
            true
        }
    }

    #[test]
    fn a_cancelled_import_ends_the_helps_with_a_design() {
        let part = sample(Some(7), 2);
        let mut host = Ended(Stub {
            says: builds_the_picked(4.0),
            open: Value::Null,
            opened: 0,
            faces: Vec::new(),
        });
        let document = document::write(&part, "plate");
        let mut after = |_: u32| Ok(stored(96));
        let checked = check(part, document, "plate", &Ok(stored(100)), &mut host, &mut after);
        assert_eq!(host.0.opened, 1, "the history alone");
        assert!(checked.ways.is_empty());
        // what is known to fail is left out and named all the same, and said not to be looked at
        assert_eq!(checked.left_out.len(), 1);
        assert!(checked.document["features"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["type"] != "fillet"));
        assert!(checked.failed.is_empty() && !checked.looked_at);
        assert!(checked.losses.iter().any(|l| l.code == "feature-refused"));
        let item = stopped_loss(&checked).unwrap();
        assert_eq!((item.code, item.severity), ("check-stopped", "info"));
        assert!(
            item.message
                .contains("fillet Fillet1 was not asked of SolidCraft another way: the import was cancelled"),
            "{}",
            item.message
        );
        assert_eq!(checked.given(), oracle::Given::ExactBodyLost);
    }

    #[test]
    fn the_feature_that_leaves_an_unmeasurable_body_is_left_out() {
        // no feature fails, but after Extrusion1 the body cannot be measured
        let says = |d: &Value, after: Option<u64>| {
            let timeline = timeline(d, after, |_| None);
            let bodies = if built(&timeline, "Extrusion1") {
                json!([{ "name": "Body1", "error": "the body has no volume" }])
            } else if timeline.iter().any(|t| t["type"] == "fillet") {
                json!([body(100.0)])
            } else {
                json!([])
            };
            Ok(json!({ "bodies": bodies, "timeline": timeline }))
        };
        let (checked, _) = run(sample(None, 1), says, Err(vec![]));
        assert_eq!(
            checked.left_out[0],
            LeftOut {
                name: "Extrusion1".into(),
                sketch: false,
                why: Why::Unmeasured("the body has no volume".into())
            }
        );
        assert!(checked.losses.iter().any(|l| l.message.starts_with("feature Extrusion1 is left out: SolidCraft built it without an error, but cannot measure the body it leaves (")));
        assert!(checked.unmeasured.is_empty());
    }

    #[test]
    fn no_reference_and_a_history_that_cannot_be_opened_end_with_the_design() {
        let part = sample(None, 1);
        let mut host = Stub {
            says: |_: &Value, _| Err("no".to_string()),
            open: Value::Null,
            opened: 0,
            faces: Vec::new(),
        };
        let mut after = |_: u32| Err(vec![]);
        let document = || document::write(&part, "plate");
        let blocked = Err(vec!["a face is not read".to_string()]);
        let checked = check(
            part.clone(),
            document(),
            "plate",
            &blocked,
            &mut host,
            &mut after);
        assert_eq!((host.opened, &checked.document), (0, &document().json));
        assert_eq!(checked.given(), oracle::Given::HistoryNoReference);
        let checked = check(
            part.clone(),
            document(),
            "plate",
            &Ok(stored(100)),
            &mut host,
            &mut after);
        assert_eq!(
            checked.compared,
            Compared::Failed("the history could not be measured: no".into())
        );
        assert_eq!(checked.document, document().json);
    }

    /// SolidCraft that reads the stored solid as loose surfaces and builds `built` mm³.
    struct Stitches {
        built: f64,
    }

    impl Host for Stitches {
        fn open(&mut self, _: &Value, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn look(&mut self, _: Option<u64>) -> Result<Value, String> {
            Ok(json!({ "bodies": [body(self.built)], "timeline": [] }))
        }
        fn solid(&mut self, step: &str, _: bool) -> Result<Value, String> {
            Ok(
                json!({ "bodies": [body(step.len() as f64)], "timeline": [{ "id": 1, "name": "Solid1",
                "type": "import", "warning": "solid #1: imported as surfaces: a face" }] }),
            )
        }
    }

    #[test]
    fn a_history_that_differs_from_the_stitched_surfaces_gives_the_exact_body() {
        let part = sample(None, 1);
        let given = |built: f64| {
            let document = document::write(&part, "plate");
            check(
                part.clone(),
                document,
                "plate",
                &Ok(stored(100)),
                &mut Stitches { built },
                &mut |_: u32| Err(vec![]),
            )
        };
        let wrong = given(99.0);
        assert_eq!(wrong.given(), oracle::Given::ExactBodyDiffers);
        let Compared::Solid { note, .. } = &wrong.compared else {
            panic!("{:?}", wrong.compared)
        };
        assert!(note.as_ref().unwrap().contains("loose surfaces"));
        // equal numbers prove nothing: the history is given, unchecked
        assert_eq!(given(100.0).given(), oracle::Given::HistoryNoReference);
    }
}
