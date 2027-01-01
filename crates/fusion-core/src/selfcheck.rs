//! The plugin's route for a Fusion file (docs/fusion/MAPPING.md "The plugin's loop"), the
//! same code in `autodesk2sc FILE.f3d --as-plugin`: the file is read
//! ([`crate::import::read_file`]), SolidCraft is asked once for every body whether
//! it reads it as it was written ([`check`]: the bodies staged together in designs of their
//! own, each under a name of its own), a body it does not confirm is left out and named,
//! and the design and the loss report are written ([`import`]).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use autodesk_core::design;
use autodesk_core::measure::{self, Measure, Tolerance, Verdict, ABS, REL};
use autodesk_core::step;
use serde_json::{json, Value};

use crate::history::{sheet_rules, Feature, History};
use crate::import::{self, Read};
use crate::{status_colors, Error};

/// What a list command gives of each body of a design, by the body's name.
pub type Listed = Vec<(String, Vec<Value>)>;

/// What [`Host::stepped`] came to.
pub enum Stepped {
    /// SolidCraft says something of the first `silent` features (what it says of them), or
    /// refuses one.
    NotSilent(Result<Value, String>),
    /// These stand without a word: the answer to the design, of its refusals the first alone.
    Silent(Result<Value, String>),
}

/// The way through a staged design whose marker is behind its first feature. `roll` moves the
/// marker (`None`: to the end) and gives what `document.inspect` then says of the timeline;
/// `look` gives the answer at the end; `refused` makes the answer of a timeline with a refusal.
/// `Err`: SolidCraft answered one of these with a failure.
pub fn steps<H>(
    host: &mut H,
    features: usize,
    silent: usize,
    roll: impl Fn(&mut H, Option<usize>) -> Result<Value, String>,
    look: impl FnOnce(&mut H, Value) -> Result<Value, String>,
    refused: impl Fn(Value) -> Result<Value, String>,
) -> Result<Stepped, String> {
    for k in 1..=features {
        let reply = roll(host, (k < features).then_some(k))?;
        let failed = first_refusal(&reply).is_some();
        let says = |reply: &Value| {
            let mut reply = reply.clone();
            all_words(&mut reply);
            !refusals(&Ok(reply)).is_empty()
        };
        if k <= silent && (failed || k == silent && says(&reply)) {
            return Ok(Stepped::NotSilent(if failed { refused(reply) } else { Ok(reply) }));
        }
        if failed {
            return Ok(Stepped::Silent(refused(reply)));
        }
        if k == features {
            return Ok(Stepped::Silent(look(host, reply)));
        }
    }
    Err("the design has no feature".into())
}

/// The way through a staged design whose marker is behind the first of the features at `places`:
/// `roll` moves the marker behind a feature and gives what `document.inspect` then says. The
/// answer after each of `places`, to the first that SolidCraft does not refuse.
pub fn tries(places: &[usize], mut roll: impl FnMut(usize) -> Result<Value, String>) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for &k in places {
        let mut reply = roll(k + 1)?;
        let stands = !fails(&reply["timeline"][k]);
        all_words(&mut reply);
        out.push(reply);
        if stands {
            break;
        }
    }
    Ok(out)
}

/// Whether SolidCraft refuses the feature `f` of a timeline.
fn fails(f: &Value) -> bool {
    f["error"].as_str().is_some_and(|e| !e.is_empty())
}

/// Designs SolidCraft refused, by the hash of their text: whether every refusal is in the answer
/// ([`Host::look`]) or the first alone ([`Host::stepped`]), and the answer; with the numbers of
/// first features it said nothing of ([`Stepped::Silent`]).
pub type Refused = BTreeMap<u64, (bool, Result<Value, String>, Vec<usize>)>;

/// SolidCraft as the check asks it (the plugin: the host's `evaluate`; the command line:
/// `solidcraft-cli`).
pub trait Host {
    /// Opens the design that `design` writes and gives `{"timeline": [...], "parameters": [...], "bodies":
    /// [...], "repair": [...]}`: the features of `document.inspect {"bodies": false}` with
    /// [`all_words`] and what that puts under `repair`, and the bodies of `inspect.measure`.
    /// `Err` when SolidCraft gives no answer.
    fn look(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Value, String>;

    /// [`Host::look`] at a design of `features` features written with its marker behind the first:
    /// the others are built one after another ([`steps`]), and SolidCraft stops at the first it
    /// refuses, or after the first `silent` when it says something of one of these. `None`: the
    /// host does not step.
    fn stepped(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, _features: usize, _silent: usize) -> Option<Stepped> {
        None
    }

    /// The answers after each of the features at `places` of a design written with its marker
    /// behind the first of them, to the first that is not refused ([`tries`]): one opening for
    /// all. `None`: the host does not step.
    fn tried(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, _places: &[usize]) -> Option<Vec<Value>> {
        None
    }

    /// [`Host::edges`] after the feature `after` (its id) of a design last asked by
    /// [`Host::stepped`], written as it was there. `None`: it is not open any more.
    fn edges_after(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, _after: u64) -> Option<Listed> {
        None
    }

    /// What this host keeps of the designs SolidCraft refused, for the same one asked again.
    fn refused(&mut self) -> Option<&mut Refused> {
        None
    }

    /// The names under `repair` of the design opened last, asked once more; `None` when the host
    /// says all there is to say in [`Host::look`].
    fn repair_now(&mut self) -> Option<Value> {
        None
    }

    /// The edges of each body of the design that `design` writes, by the body's name, as
    /// `model.edges` gives them.
    fn edges(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
        Err("the host lists no edges".into())
    }

    /// The faces of each body of the design that `design` writes, by the body's name, as
    /// `model.faces` gives them.
    fn faces(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
        Err("the host lists no faces".into())
    }

    /// The faces and the edges of each body ([`Host::faces`], [`Host::edges`]) after each of the
    /// features `after` (their ids) of the design `design` writes, which is built once for all.
    /// `None`: the host does not roll a design, or one of the answers failed.
    fn rolled(&mut self, _design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, _after: &[u64]) -> Option<Vec<(Listed, Listed)>> {
        None
    }

    fn cancelled(&mut self) -> bool {
        false
    }
}

/// What SolidCraft's heal of an imported solid says of the faces it took away
/// (docs/WORKING-NOTES.md "SolidCraft 0.62.0 against 0.61.0"): a number stands before it.
const SLIVERS_HEALED: &str = " sliver faces between coincident edges removed";

/// What goes before it in the same note: only the heal's own words count.
const HEALED: &str = "healed SMLib's check failures";

/// Its refusal of a cut or join on a body that fails its check before the feature.
const FAILS_ALREADY: &str = "the first operand already fails it";

/// How many faces SolidCraft says its heal removed from the solids of a measure, as
/// slivers between coincident edges (`notes`: the import features' warnings).
fn slivers_healed(notes: &[String]) -> usize {
    let mut sum = 0;
    for part in notes.iter().flat_map(|n| n.split("; ")).filter(|p| p.contains(HEALED)) {
        for (at, _) in part.match_indices(SLIVERS_HEALED) {
            let digits = part[..at].bytes().rev().take_while(u8::is_ascii_digit).count();
            sum += part[at - digits..at].parse::<usize>().unwrap_or(0);
        }
    }
    sum
}

/// `measure::unusable` for a Fusion body, the same whether SolidCraft's heal of the solid
/// was done when it answered or not: SolidCraft checks and heals an imported solid beside
/// what is asked next, so one STEP text is measured as written (in the plugin, mostly) or
/// healed (on the command line), and the heal takes sliver faces between coincident edges
/// away without moving the solid. The faces it says it removed count as read; a body short
/// of more faces than that, or of faces no heal names, is not the reference as before.
pub fn unusable(measured: &Measure, solids: usize, faces: usize) -> Vec<String> {
    measure::unusable(measured, solids, faces.saturating_sub(slivers_healed(&measured.notes)))
}

/// Whether SolidCraft reads a body as it was written (`reply`: its measure of the body's
/// STEP alone, with the import feature's warning in `timeline`): what the check of the
/// opened design compares of each of its bodies (the report's `alone`), or why not
/// ([`unusable`], and a body it gives no volume for).
pub fn confirmed(reply: &Value, solids: usize, faces: usize) -> Result<Value, String> {
    let Some(measured) = Measure::from_reply(reply) else {
        return Err("SolidCraft finds no body in the stored solid".into());
    };
    let why = unusable(&measured, solids, faces);
    if !why.is_empty() {
        return Err(why.join("; "));
    }
    let mut bodies = Vec::new();
    for b in reply["bodies"].as_array().into_iter().flatten() {
        if !b["volume_mm3"].is_number() {
            let error = b["error"]
                .as_str()
                .unwrap_or("not closed or not consistently oriented");
            return Err(format!(
                "SolidCraft measures no volume of the stored solid: {error}"
            ));
        }
        bodies.push(json!({
            "name": b["name"], "volume": b["volume_mm3"], "area": b["area_mm2"],
            "center": b["center_of_mass"],
            "bbox": match b["bbox"].is_object() {
                true => json!([b["bbox"]["min"], b["bbox"]["max"]]),
                false => Value::Null,
            },
            "error": b["error"],
        }));
    }
    Ok(json!({ "bodies": bodies }))
}

/// How many bodies are staged in one design for a look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Batch {
    /// The most bytes of STEP text staged in one design, and the most bodies (SolidCraft's
    /// answer for them is held whole: about 700 bytes a body, several times that parsed).
    pub bytes: usize,
    pub bodies: usize,
}

impl Batch {
    /// The plugin's, and so `--as-plugin`'s: well below what SolidCraft opens as one design
    /// (`design::OPEN_LIMIT_BYTES`).
    pub const DESIGN: Batch = Batch {
        bytes: 32 << 20,
        bodies: 500,
    };
}

/// Bodies whose design, staged alone, may fail before SolidCraft has answered once: then
/// it is taken not to answer at all.
const ALONE_BEFORE_AN_ANSWER: usize = 2;

/// How the check ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// SolidCraft looked at every body that is handed over.
    Checked,
    /// No body was read: nothing to look at.
    NothingToCheck,
    /// SolidCraft was not asked or gave no answer (why): the bodies are handed over as
    /// they were read, and the report's first item says so.
    Unchecked(String),
}

/// What [`check`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub outcome: Outcome,
    /// Designs staged, those SolidCraft did not answer included.
    pub staged: usize,
    pub bytes_staged: usize,
    pub confirmed: usize,
    pub not_confirmed: usize,
}

/// The name a body has in the design staged for the check: SolidCraft names an imported
/// body after the STEP's product, and numbers equal names, so each is staged under a name
/// no other has and found by it.
fn token(body: usize) -> String {
    format!("body-{body}")
}

/// `text` inside a JSON string.
fn escaped(out: &mut dyn Write, text: &str) -> std::io::Result<()> {
    let bytes = text.as_bytes();
    let mut from = 0;
    for (at, &b) in bytes.iter().enumerate() {
        if b >= 0x20 && b != b'"' && b != b'\\' {
            continue;
        }
        out.write_all(&bytes[from..at])?;
        match b {
            b'"' => out.write_all(b"\\\"")?,
            b'\\' => out.write_all(b"\\\\")?,
            b'\n' => out.write_all(b"\\n")?,
            b'\r' => out.write_all(b"\\r")?,
            b'\t' => out.write_all(b"\\t")?,
            _ => write!(out, "\\u{b:04x}")?,
        }
        from = at + 1;
    }
    out.write_all(&bytes[from..])
}

/// The design staged for a look: nothing but the bodies `batch` of `read`, each an import
/// feature of the design itself under its [`token`]. Written through, no text is copied.
fn staged(out: &mut dyn Write, read: &Read, batch: &[usize]) -> std::io::Result<()> {
    write!(
        out,
        r#"{{"format":"{}","name":"check","units":"mm","params":[],"features":["#,
        design::FORMAT
    )?;
    for (n, &k) in batch.iter().enumerate() {
        let body = &read.bodies[k];
        let name = token(k);
        let renamed = step::renamed(&body.step, &body.name, &name);
        // (a text that is not the writer's is staged as it is: its body is then not found
        // under the name and is not confirmed)
        let (head, rest) = renamed
            .as_ref()
            .map_or(("", body.step.as_str()), |(head, rest)| (head.as_str(), *rest));
        if n > 0 {
            out.write_all(b",")?;
        }
        write!(
            out,
            r#"{{"type":"import","id":{},"name":"{name}","file":"{name}.step","step":""#,
            k + 1
        )?;
        escaped(out, head)?;
        escaped(out, rest)?;
        out.write_all(b"\"}")?;
    }
    out.write_all(b"]}")
}

/// What SolidCraft's answer `reply` says of the body `k`: its measure alone, or why it is
/// not confirmed.
fn answer(reply: &Value, read: &Read, k: usize) -> Result<Value, String> {
    let name = token(k);
    let body = &read.bodies[k];
    let features = reply["timeline"].as_array().into_iter().flatten();
    let Some(feature) = features.into_iter().find(|f| f["name"] == name.as_str()) else {
        return Err("SolidCraft's answer does not name the body".into());
    };
    if let Some(error) = feature["error"].as_str() {
        return Err(format!(
            "SolidCraft cannot measure the stored solid: {error}"
        ));
    }
    // a body of several pieces comes as NAME, NAME (2), ...
    let numbered = format!("{name} (");
    let bodies: Vec<Value> = reply["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| {
            b["name"]
                .as_str()
                .is_some_and(|n| n == name || n.starts_with(&numbered))
        })
        .cloned()
        .collect();
    let mut alone = confirmed(&json!({ "bodies": bodies, "timeline": [feature] }), body.solids, body.faces)?;
    named_as_design(&mut alone, &name, &body.name);
    Ok(alone)
}

/// Gives the bodies of `alone` ([`confirmed`]) the names the design gives them: SolidCraft
/// named them `asked`, `asked (2)`, ... after what it was asked with (the product a staged
/// body is told by, or the file a body's STEP was measured from: a STEP file opened alone
/// whose product has a name an exporting translator makes up, `Open CASCADE STEP translator
/// 6.8 1.1.1`, gives a body named after the file, and an import feature of a design one named
/// as the product), and the design names them `name`, `name (2)`, ... The check of the opened
/// design finds a body by this name.
pub fn named_as_design(alone: &mut Value, asked: &str, name: &str) {
    let numbered = format!("{asked} (");
    for b in alone["bodies"].as_array_mut().into_iter().flatten() {
        let own = match b["name"].as_str() {
            Some(n) if n == asked || n.starts_with(&numbered) => n.replacen(asked, name, 1),
            _ => continue,
        };
        b["name"] = json!(own);
    }
}

/// Has SolidCraft look at every body of `read` that is not left out, the smallest first,
/// several staged together (`batch`). A body it does not read as written is left out
/// ([`Read::leave_out`]), and so is one whose design it does not open while it opens
/// others. `host` none (`off`: why), no answer at all or a check the user ended: nothing
/// more is left out and the outcome says that the bodies are unchecked.
pub fn check(
    read: &mut Read,
    host: Option<&mut dyn Host>,
    off: &str,
    batch: &Batch,
) -> Checked {
    let mut out = Checked {
        outcome: Outcome::Checked,
        staged: 0,
        bytes_staged: 0,
        confirmed: 0,
        not_confirmed: 0,
    };
    let mut todo: Vec<usize> = (0..read.bodies.len())
        .filter(|&k| read.bodies[k].left_out.is_none())
        .collect();
    if todo.is_empty() {
        out.outcome = Outcome::NothingToCheck;
        return out;
    }
    let Some(host) = host else {
        out.outcome = Outcome::Unchecked(off.to_string());
        return out;
    };
    todo.sort_by_key(|&k| read.bodies[k].step.len());
    todo.reverse();
    // looks answered and failed; the designs to stage again in halves
    let (mut answered, mut failed) = (0usize, 0usize);
    let mut again: Vec<Vec<usize>> = Vec::new();
    // bodies whose design SolidCraft did not open when staged alone, and why
    let mut alone_failed: Vec<(usize, String)> = Vec::new();
    let mut last_error = String::new();
    let mut cancelled = false;
    loop {
        if host.cancelled() {
            cancelled = true;
            break;
        }
        let staging = match again.pop() {
            Some(staging) => staging,
            None => {
                let mut staging = Vec::new();
                let mut bytes = 0;
                while let Some(&k) = todo.last() {
                    let more = read.bodies[k].step.len();
                    if !staging.is_empty()
                        && (bytes + more > batch.bytes || staging.len() >= batch.bodies)
                    {
                        break;
                    }
                    bytes += more;
                    staging.push(k);
                    todo.pop();
                }
                staging
            }
        };
        if staging.is_empty() {
            break;
        }
        let bytes: usize = staging.iter().map(|&k| read.bodies[k].step.len()).sum();
        out.staged += 1;
        out.bytes_staged += bytes;
        let looked = host.look(&mut |w| staged(w, read, &staging));
        match looked {
            Ok(reply) => {
                answered += 1;
                for &k in &staging {
                    match answer(&reply, read, k) {
                        Ok(alone) => {
                            read.bodies[k].alone = Some(alone);
                            out.confirmed += 1;
                        }
                        Err(why) => {
                            read.leave_out(k, &why);
                            read.bodies[k].step = String::new();
                            out.not_confirmed += 1;
                        }
                    }
                }
            }
            Err(why) => {
                failed += 1;
                last_error = why.clone();
                match staging.len() {
                    1 => {
                        alone_failed.push((staging[0], why));
                        if answered == 0 && alone_failed.len() >= ALONE_BEFORE_AN_ANSWER {
                            break;
                        }
                    }
                    // before the first answer: its smallest body alone, to learn whether
                    // SolidCraft answers at all
                    n if answered == 0 => {
                        again.push(staging[1..n].to_vec());
                        again.push(staging[..1].to_vec());
                    }
                    n => {
                        again.push(staging[n / 2..].to_vec());
                        again.push(staging[..n / 2].to_vec());
                    }
                }
            }
        }
    }
    if answered == 0 && failed > 0 {
        // SolidCraft answers nothing: no body is known to be read otherwise
        out.outcome = Outcome::Unchecked(last_error);
        return out;
    }
    for (k, why) in alone_failed {
        read.leave_out(
            k,
            &format!("SolidCraft cannot measure the stored solid: {why}"),
        );
        read.bodies[k].step = String::new();
        out.not_confirmed += 1;
    }
    if cancelled {
        out.outcome = Outcome::Unchecked("the check was cancelled".into());
    }
    out
}

/// Whom the route asks.
pub struct Route<'a> {
    pub host: Option<&'a mut dyn Host>,
    /// Why there is no host.
    pub off: &'a str,
    /// Told how far the import is (0 to 1) and what it does; `false`: cancelled.
    pub progress: &'a mut dyn FnMut(f32, &str) -> bool,
    /// The import option `status_colors`: each component coloured by how its solids came in.
    pub colors: bool,
    /// The import option `content` = `history`: a history that was read is given although
    /// it differs from the stored solids or could not be checked.
    pub keep_history: bool,
}

/// What [`import`] gives.
pub struct Given {
    /// The design document.
    pub json: Value,
    /// The import's report ([`import::Imported::report`]) with `check`.
    pub report: Value,
    /// The loss report the user sees: `summary`, `items`, `details`.
    pub told: Value,
    pub checked: Checked,
}

/// Imports the Fusion file `data` as the plugin does: its exact solids, each confirmed by
/// SolidCraft, or its feature history when that gives exactly those solids ([`history`]). `name`: the file's name without its extension.
pub fn import(data: Vec<u8>, name: &str, route: Route) -> Result<Given, Error> {
    let Route {
        mut host,
        off,
        progress,
        colors,
        keep_history,
    } = route;
    if !progress(0.05, "Reading the design") {
        return Err(Error::Cancelled);
    }
    let mut blobs = |done: usize, of: usize| {
        progress(
            0.05 + 0.5 * done as f32 / of.max(1) as f32,
            "Reading the solids",
        )
    };
    let mut read = import::read_file(data, name, &mut blobs)?;
    if !progress(0.6, "Checking the solids") {
        return Err(Error::Cancelled);
    }
    let first: Option<&mut dyn Host> = match host.as_mut() {
        Some(h) => Some(&mut **h),
        None => None,
    };
    let checked = check(&mut read, first, off, &Batch::DESIGN);
    if !progress(0.9, "Writing the design") {
        return Err(Error::Cancelled);
    }
    let import::Imported { mut json, mut report, components, histories } = read.write();
    report["check"] = match &checked.outcome {
        Outcome::Checked => json!({ "outcome": "bodies confirmed" }),
        Outcome::NothingToCheck => json!({ "outcome": "nothing to check" }),
        Outcome::Unchecked(why) => json!({ "outcome": "not checked", "why": why }),
    };
    report["check"]["designs_staged"] = json!(checked.staged);
    report["check"]["bytes_staged"] = json!(checked.bytes_staged);
    if !progress(0.92, "Checking the history") {
        return Err(Error::Cancelled);
    }
    let Historied { report: about, document, left_out } = history(histories, &json, host, keep_history);
    report["history"] = about;
    import::settle(&mut report, &mut json, &left_out);
    if let Some(document) = document {
        json = document;
    }
    let mut told = told(&report, &checked);
    if colors {
        let looks = status_colors::looks(&components, checked.outcome == Outcome::Checked, &report["history"]);
        status_colors::apply(&mut json, &looks);
        // the legend after the items that say what the design holds
        if let Some(items) = told["items"].as_array_mut() {
            let at = items.iter().rposition(|i| i["code"] == "exact-solids" || i["code"] == "history-checked" || i["code"] == "history-within-tolerance").map_or(0, |k| k + 1);
            items.insert(at, status_colors::item(&looks));
        }
    }
    Ok(Given {
        json,
        report,
        told,
        checked,
    })
}

/// What [`history`] gives.
pub struct Historied {
    /// The report's `history`: `outcome` (`history`: every component with solid bodies
    /// holds its feature history; `partly`: some do; `solids`: none), `checked`, why it is
    /// not all history (`reason`, `what`, `message`: of the first component that is not),
    /// what the histories hold in all (`features`, `sketches`, `extrudes`, `params`, `loss`,
    /// `built`: the bodies SolidCraft measured of them, `stored`, `within_tolerance`: the
    /// stored ones they give only within their solid's tolerance), `components` (each
    /// component with solid bodies: the same of it alone), `components_history`,
    /// `components_solids`, and `timelines_without_solid` (the components without a solid
    /// body whose timeline holds features: not imported).
    pub report: Value,
    /// The design with the histories, when a component holds one.
    pub document: Option<Value>,
    /// The import features of the design of exact solids whose bodies the timeline joined
    /// into another body and the checked history of their component does not build: they
    /// are not in `document`, and [`import::settle`] takes them out of the rest.
    pub left_out: BTreeSet<u64>,
}

/// What differs between the stored body `want` (a report's `alone` body) and the built
/// body `got` (a body of `inspect.measure`) by the fixed limits of `measure::Limits::exact`
/// (volume and area relative, bounding box and centre of mass in mm); empty: the same.
fn differs(want: &Value, got: &Value) -> Vec<&'static str> {
    let mut out = Vec::new();
    let relative = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() <= REL * a.abs().max(1.0),
        _ => false,
    };
    let near = |a: &Value, b: &Value| {
        let (a, b) = (a.as_array(), b.as_array());
        a.zip(b).is_some_and(|(a, b)| {
            a.len() == 3
                && b.len() == 3
                && a.iter().zip(b).all(|(x, y)| matches!((x.as_f64(), y.as_f64()), (Some(x), Some(y)) if (x - y).abs() <= ABS))
        })
    };
    if !relative(&want["volume"], &got["volume_mm3"]) {
        out.push("volume");
    }
    if !relative(&want["area"], &got["area_mm2"]) {
        out.push("area");
    }
    if !(near(&want["bbox"][0], &got["bbox"]["min"]) && near(&want["bbox"][1], &got["bbox"]["max"])) {
        out.push("bounding box");
    }
    if !near(&want["center"], &got["center_of_mass"]) {
        out.push("centre of mass");
    }
    out
}

/// How far the solid of the stored body `want` may be from the true shape: what
/// [`import::with_tolerance`] gave the body of a solid with approximated faces.
fn tolerance(want: &Value) -> Tolerance {
    let n = |key: &str| want["tolerance"][key].as_f64().unwrap_or(0.0);
    Tolerance { mm: n("mm"), approximated_mm3: n("approximated_mm3"), gap_mm: n("gap_mm"), edge_off_mm: 0.0 }
}

/// Whether the built body `got` equals the stored body `want` as far as the stored solid is
/// true, by the rule every system has ([`measure::verdict`]): only for a solid that holds
/// approximated faces, the others have the fixed limits of [`differs`] alone.
fn within(want: &Value, got: &Value) -> bool {
    let tolerance = tolerance(want);
    if !(tolerance.mm > 0.0) {
        return false;
    }
    let stored = json!({ "volume_mm3": want["volume"], "area_mm2": want["area"], "center_of_mass": want["center"],
                         "bbox": { "min": want["bbox"][0], "max": want["bbox"][1] } });
    let one = |body: &Value| Measure::from_reply(&json!({ "bodies": [body] }));
    let (Some(want), Some(got)) = (one(&stored), one(got)) else {
        return false;
    };
    measure::verdict(&want, Some(&got), &tolerance).0 != Verdict::Differs
}

/// Whether the history of the component `about` (a report's `components[]`) gives a stored
/// solid only within that solid's tolerance.
fn near(about: &Value) -> bool {
    about["within_tolerance"].as_u64().unwrap_or(0) > 0
}

/// Compares the stored bodies with the built ones, each stored body against one built body
/// of its own: those the history gives only [`within`] their solid's tolerance (none: it
/// gives exactly the stored solids), or what differs.
fn compared<'a>(want: &[&'a Value], got: &[Value]) -> Result<Vec<&'a Value>, Vec<&'static str>> {
    if want.len() != got.len() {
        return Err(vec!["body count"]);
    }
    let mut free: Vec<&Value> = got.iter().collect();
    // the exact ones first: a body is never held against one that is another's
    let mut near: Vec<&Value> = Vec::new();
    for w in want {
        match free.iter().position(|g| differs(w, g).is_empty()) {
            Some(k) => {
                free.swap_remove(k);
            }
            None => near.push(w),
        }
    }
    let mut worst: Vec<&'static str> = Vec::new();
    for w in &near {
        match free.iter().position(|g| within(w, g)) {
            Some(k) => {
                free.swap_remove(k);
            }
            None => {
                // what its nearest body differs in
                let nearest = free.iter().map(|g| differs(w, g)).min_by_key(Vec::len).unwrap_or_default();
                for n in nearest {
                    if !worst.contains(&n) {
                        worst.push(n);
                    }
                }
            }
        }
    }
    if worst.is_empty() {
        return Ok(near);
    }
    worst.sort_by_key(|n| ["volume", "area", "bounding box", "centre of mass"].iter().position(|x| x == n));
    Err(worst)
}

/// The solid bodies of an opened design, and of the surface bodies beside them the number
/// and the faces: a surface has no volume to compare, and is no solid of the file.
fn solids_apart(reply: &Value) -> (Vec<Value>, [usize; 2]) {
    let bodies = reply["bodies"].as_array().map(Vec::as_slice).unwrap_or_default();
    let (surfaces, solids): (Vec<Value>, Vec<Value>) = bodies.iter().cloned().partition(|b| b["closed"] == false);
    (solids, [surfaces.len(), surfaces.iter().filter_map(|b| b["faces"].as_u64()).sum::<u64>() as usize])
}

/// Whether the surface bodies of an opened design are those its histories hold, by number and
/// faces (SolidCraft may cut a closed face in several).
fn same_surfaces(held: [usize; 2], got: [usize; 2]) -> bool {
    got[0] == held[0] && got[1] >= held[1]
}

/// The highest id a design document holds (the STEP texts are not searched).
fn highest(v: &Value) -> u64 {
    match v {
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| match k.as_str() {
                "id" => v.as_u64().unwrap_or(0),
                "step" => 0,
                _ => highest(v),
            })
            .max()
            .unwrap_or(0),
        Value::Array(a) => a.iter().map(highest).max().unwrap_or(0),
        _ => 0,
    }
}

/// A design of the one component `name` that holds the history `h` and nothing else: what
/// SolidCraft builds of it is the component's bodies in its own space.
fn alone_document(name: &str, h: &History) -> Value {
    let written = design::write(design::Tree {
        components: vec![design::Component { name: name.to_string(), solids: Vec::new() }],
        occurrences: Vec::new(),
    });
    let mut json = written.json;
    let component = written.component_ids.first().copied().flatten().unwrap_or(1);
    json["features"] = Value::Array(h.written(highest(&json) + 1, component));
    json["params"] = Value::Array(h.params.clone());
    if let Some(sheet) = sheet_rules([h]) {
        json["sheet"] = sheet;
    }
    json
}

/// Whether the import feature `f` is of a component that holds none of the histories `kept`.
fn of_another(f: &Value, kept: &[(u64, &History)]) -> bool {
    !kept.iter().any(|(c, _)| f["component"].as_u64() == Some(*c))
}

/// Whether the exact solids of the components that hold none of the histories `kept`, each
/// measured before, are more than one design of the check holds (`most`).
fn many_others(solids: &Value, kept: &[(u64, &History)], most: &Batch) -> bool {
    let others = solids["features"].as_array().into_iter().flatten().filter(|f| f["type"] == "import" && of_another(f, kept));
    let (bodies, bytes) = others.fold((0, 0), |(n, bytes), f| (n + 1, bytes + f["step"].as_str().map_or(0, str::len)));
    bodies > most.bodies || bytes > most.bytes
}

/// Whether no feature of the histories `kept` names a face, an edge or a body: none can
/// meet a body of another component.
fn names_nothing(kept: &[(u64, &History)]) -> bool {
    let nothing = |f: &Feature| match f {
        Feature::Sketch { .. } | Feature::Revolve { .. } | Feature::Sweep { .. } | Feature::Pipe { .. } | Feature::Sheet { .. } | Feature::Loft { .. } | Feature::Surface { .. } | Feature::Base { .. } => true,
        Feature::Extrude { from, face, .. } => from.is_none() && !face,
        _ => false,
    };
    kept.iter().all(|(_, h)| h.features.iter().all(nothing))
}

/// Whether the histories `kept` are opened in the design without the exact solids of the
/// other components and that opening is the last: SolidCraft keeps memory of every design it
/// was given until the import ends (docs/WORKING-NOTES.md), and those solids, each measured
/// before, are more than one design of the check holds. Only where they cannot tell
/// anything: they come behind the histories, and no feature of these names a face, an edge
/// or a body, so none can meet one. With such a feature the histories are opened without
/// those solids until they stand among themselves, and then the design whole
/// ([`history_within`]).
fn alone_in_place(solids: &Value, kept: &[(u64, &History)], most: &Batch) -> bool {
    many_others(solids, kept, most) && names_nothing(kept)
}

/// The design `solids` (the document of exact solids) with each history of `kept` (the
/// component's id and its history) in place of that component's import features, and their
/// parameters. The histories stand in front of the import features of the other components:
/// SolidCraft finds the edge a fillet or chamfer names by a point among the bodies of every
/// component, each in its own space, so a solid imported before would take the pick
/// (`RCM_f360_archive.f3z`: a fillet of `Motor Mounts` rounded a terminal block instead).
/// `others`: with those import features, as the design is handed over; else without them,
/// every component and occurrence still there ([`alone_in_place`]).
fn history_document(solids: &Value, kept: &[(u64, &History)], others: bool) -> Option<Value> {
    let features = solids["features"].as_array()?;
    let mut next = highest(solids) + 1;
    let mut out = serde_json::Map::new();
    for (key, value) in solids.as_object()? {
        match key.as_str() {
            "features" => {
                let stays = |f: &&Value| f["type"] != "import" || (others && of_another(f, kept));
                let mut all: Vec<Value> = Vec::new();
                for (component, h) in kept {
                    all.extend(h.written(next, *component));
                    next += h.count() as u64;
                }
                all.extend(features.iter().filter(stays).cloned());
                out.insert(key.clone(), Value::Array(all));
            }
            "params" => {
                let params = kept.iter().flat_map(|(_, h)| h.params.iter().cloned()).collect();
                out.insert(key.clone(), Value::Array(params));
            }
            _ => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    if let Some(sheet) = sheet_rules(kept.iter().map(|(_, h)| *h)) {
        out.insert("sheet".into(), sheet);
    }
    Some(Value::Object(out))
}

/// Which feature of the timeline of `reply`, among its first `features`, SolidCraft did
/// not build, and whether it is a body's import ([`said`]).
fn failed_at(reply: &Value, features: usize) -> Vec<(usize, bool)> {
    let timeline = reply["timeline"].as_array().into_iter().flatten().take(features).enumerate();
    timeline.filter(|(_, f)| said(f).is_some()).map(|(at, f)| (at, f["type"] == "BaseFeature")).collect()
}

/// What SolidCraft says when it closes the faces of a STEP body that wind around their
/// surface, as a warning of the import feature: it comes with every closed net and changes
/// nothing (docs/WORKING-NOTES.md "Reading our STEP").
const SEAM_EDGES: &str = "seam edges added to faces that wind around their surface";

/// What SolidCraft says when it splits an edge at the pole of a face: a vertex more.
const POLE: &str = "edges split where they pass through a face's pole";

/// What SolidCraft says when it carries a spline surface on to where its face's edges end, a
/// little past the net's last knot: the same surface, a longer piece of it.
const PATCHES: &str = " spline patches continued past their knot range to their faces' trims";

/// Whether `part` goes on with the remark on edges off their faces ([`measure::EDGE_GAP`]):
/// "3 of them by 3.33e-3 mm or more, too far for a part accurate to 0.00001 mm: in the program
/// that made the file, rebuild ..." says how many lie furthest off, and nothing done to the solid.
fn too_far(part: &str) -> bool {
    let number = |n: &str| n.parse::<f64>().is_ok();
    let Some((count, rest)) = part.split_once(" of them by ") else { return false };
    let Some((gap, rest)) = rest.split_once(" mm or more, too far for a part accurate to ") else { return false };
    let accurate = rest.strip_suffix(" mm: in the program that made the file, rebuild the faces there so that they meet, then export it again");
    count.parse::<u32>().is_ok() && number(gap) && accurate.is_some_and(number)
}

/// The end of a warning that holds three remarks of more: "(+N more)".
fn cut_short(warning: &str) -> Option<(&str, usize)> {
    let (words, more) = warning.strip_suffix(" more)")?.rsplit_once(" (+")?;
    Some((words, more.parse().ok()?))
}

/// Puts beside each import feature's warning that is cut short ("(+N more)") all its remarks, as
/// `words`: `inspected`, the reply of `document.inspect`, lists each remark whole in `defects`,
/// body after body (docs/WORKING-NOTES.md "Reading our STEP"). Where the remarks of one body,
/// all of them, do not begin with the very words of the warning and are not as many as it
/// counts, nothing is put there and the warning stays cut short.
///
/// Puts the names of the bodies of the design that need repair under `repair`: a body a later
/// feature used up is not among them.
pub fn all_words(inspected: &mut Value) {
    let defects = inspected["defects"].take();
    let repair = defects.as_array().into_iter().flatten().filter(|d| d["kind"] == "needs_repair").map(|d| json!({ "body": d["body"], "detail": d["detail"] })).collect();
    inspected["repair"] = Value::Array(repair);
    let remarks: Vec<(&Value, &str)> = defects.as_array().into_iter().flatten().map(|d| (&d["body"], d["detail"].as_str().unwrap_or_default())).collect();
    let bodies: Vec<Vec<&str>> = remarks.chunk_by(|a, b| a.0 == b.0).map(|of| of.iter().map(|r| r.1).collect()).collect();
    for f in inspected["timeline"].as_array_mut().into_iter().flatten().filter(|f| f["type"] == "BaseFeature") {
        let Some((shown, more)) = f["warning"].as_str().and_then(cut_short) else { continue };
        let mut whole: Vec<String> = bodies.iter().filter(|b| b.len() > more && b[..b.len() - more].join("; ") == shown).map(|b| b.join("; ")).collect();
        whole.dedup();
        if let [words] = &whole[..] {
            f["words"] = json!(words);
        }
    }
}

/// Whether what SolidCraft says of an imported solid leaves it the solid that was written, fit to
/// be built on: seams and vertices added to its faces, edges off their faces, spline patches
/// carried on to their trims, a finer tolerance, a heal ([`healed`]), and faces of no width left
/// out ([`no_width`]). Every other word speaks against it, and so does a
/// warning cut short. `failing`: a heal may leave tests of SMLib's check failing, and trim edges
/// ([`needs_repair`]).
fn solid_stands(words: &str, failing: bool) -> bool {
    let mut remarks: Vec<Vec<&str>> = Vec::new();
    for part in outside_brackets(words) {
        match remarks.last_mut() {
            // the words of a heal go on behind a "; " of their own
            Some(last) if !part.starts_with("solid ") && last[0].contains(HEALED) => last.push(part),
            // so does what is said of the edges furthest off, once
            Some(last) if last.len() == 1 && last[0].contains(measure::EDGE_GAP) && too_far(part) => last.push(part),
            _ => remarks.push(vec![part]),
        }
    }
    // (a name with a bracket of its own can hide where a remark ends)
    cut_short(words).is_none()
        && !remarks.iter().flatten().any(|w| w.contains("; solid "))
        && remarks.iter().all(|r| match r[0].split_once(": ") {
            Some((_, first)) if first.starts_with(HEALED) => healed(first, &r[1..], failing),
            Some((solid, first)) if collapsed(first).is_some() => {
                // which faces they are is said by the remark on their width, of the same solid
                let of = |r: &Vec<&str>| r[0].split_once(": ").filter(|(s, _)| *s == solid).and_then(|(_, w)| no_width(w));
                collapsed(first) <= remarks.iter().find_map(of)
            }
            Some((_, first)) if no_width(first).is_some() => true,
            _ => r[0].contains(SEAM_EDGES) || r[0].contains(measure::EDGE_GAP) || r[0].ends_with(POLE) || r[0].ends_with(PATCHES) || (r[0].contains(": the file states a tolerance of ") && r[0].contains(": read at ")),
        })
}

/// How many faces SolidCraft leaves out of an imported solid because the two edges they lie between
/// are no further apart than 0.00001 mm, a hundredth of what the bodies are compared to: the
/// solid closes without them (docs/fusion/MAPPING.md "History", condition 3).
fn no_width(words: &str) -> Option<u32> {
    let (count, words) = words.split_once(" faces between two edges that lie within ")?;
    let (width, words) = words.split_once(" mm of each other left out, the two edges made one")?;
    (width.parse::<f64>().ok()? <= ABS / 100.0 && (words.is_empty() || words.starts_with(" ("))).then(|| count.parse().ok()).flatten()
}

/// How many faces SolidCraft says it does not import because their edges became one.
fn collapsed(words: &str) -> Option<u32> {
    let (which, words) = words.split_once(" not imported: its coincident boundary edges were collapsed within tolerance")?;
    if !(words.is_empty() || words.starts_with(" (faces #")) {
        return None;
    }
    match which.strip_prefix("face #") {
        Some(face) => face.parse::<u64>().ok().map(|_| 1),
        None => which.strip_suffix(" faces")?.parse().ok(),
    }
}

/// `words` parted at each "; " that stands in no brackets.
fn outside_brackets(words: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut from) = (Vec::new(), 0usize, 0);
    for (at, c) in words.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 && words[at..].starts_with("; ") => {
                parts.push(&words[from..at]);
                from = at + 2;
            }
            _ => {}
        }
    }
    parts.push(&words[from..]);
    parts
}

/// Whether SolidCraft's heal of an imported solid, in its words `first` and `rest`, leaves the
/// solid as it was and SMLib's check without a failure: tolerances made tighter, curve pieces
/// of no length cut out, each with nothing moved by more than the bodies are compared to and
/// no tolerance raised, or faces split at their seam or their seam turned clear of other edges.
/// A heal that takes faces away, trims
/// edges or leaves a test failing does not; with `failing` the last two do, the trims with no
/// gap wider than the bodies are compared to.
fn healed(first: &str, rest: &[&str], failing: bool) -> bool {
    let left = |n: &str| n == "0" || (failing && n.parse::<u32>().is_ok());
    let counted = |w: &str, what: &str| w.strip_suffix(what).is_some_and(|n| n.parse::<u32>().is_ok());
    let tightened = |w: &str| {
        let n = w.strip_prefix("tolerances tightened on ").and_then(|w| w.strip_suffix(" vertices"));
        n.and_then(|w| w.split_once(" edges and ")).is_some_and(|(e, v)| [e, v].iter().all(|n| n.parse::<u32>().is_ok()))
    };
    let stays = |step: &str| -> Option<bool> {
        let (what, how) = step.strip_suffix(')')?.split_once(" (")?;
        let mut what = what.split(", ");
        if how.strip_prefix("check fails ").and_then(|w| w.split_once(" tests now, was ")).is_some_and(|(n, _)| left(n)) {
            return what.all(|w| counted(w, " faces split at seam") || counted(w, " seams moved")).then_some(true);
        }
        if let Some(gap) = how.strip_prefix("max trim gap ").and_then(|w| w.strip_suffix(" mm; no tolerance raised")).filter(|_| failing) {
            return (gap.parse::<f64>().ok()? <= ABS && what.all(|w| counted(w, " edge curves trimmed"))).then_some(false);
        }
        let moved: f64 = how.strip_prefix("nothing moved more than ")?.strip_suffix(" mm; no tolerance raised")?.parse().ok()?;
        (moved <= ABS && what.all(|w| tightened(w) || counted(w, " curve pieces of no length cut out"))).then_some(false)
    };
    let Some(first) = first.strip_prefix(HEALED).and_then(|w| w.strip_prefix(": ")) else {
        return false;
    };
    let mut steps: Vec<&str> = std::iter::once(first).chain(rest.iter().copied()).collect();
    // the heal ends with what the check says now, in words of its own or with its last step
    let clean = steps.last().and_then(|w| w.strip_prefix("SMLib's check fails ")?.split_once(" tests, was ")).is_some_and(|(n, _)| left(n));
    if clean {
        steps.pop();
    }
    let stay: Option<Vec<bool>> = steps.into_iter().map(stays).collect();
    stay.is_some_and(|s| !s.is_empty() && (clean || s.last() == Some(&true)))
}

/// What SolidCraft says of a solid whose check has a test that fails, behind the solid's name.
const NEEDS_REPAIR: &str = ": needs repair before it can be modelled: SMLib's check fails it: ";

/// The last remark of `words`, that the solid needs repair, when that is all they say against
/// it: every test of the check that fails is named, and what stands before leaves the solid as
/// it was written ([`solid_stands`]). Faces left out, turned over or read as surfaces do not,
/// nor does a remark behind this one or a warning cut short.
fn needs_repair(words: &str) -> Option<&str> {
    let (head, tests) = words.split_once(NEEDS_REPAIR)?;
    let at = head.rfind("; solid ").map_or(0, |at| at + 2);
    let (count, tests) = tests.split_once(" failed test")?;
    let (_, tests) = tests.split_once(": ")?;
    let whole = head[at..].starts_with("solid ")
        && count.parse::<u32>().is_ok()
        && cut_short(words).is_none()
        && !tests.contains("; solid ")
        && tests.split("; ").all(|t| t.starts_with("Sm") && t.contains("::Test #"));
    (whole && (at == 0 || solid_stands(&head[..at - 2], true))).then(|| &words[at..])
}

/// All SolidCraft says of the feature `f`: its warning, whole where it was cut short.
fn all_said(f: &Value) -> Option<&str> {
    [&f["words"], &f["warning"]].into_iter().find_map(|v| v.as_str().filter(|s| !s.is_empty()))
}

/// The base features among the first `features` of the timeline of `reply` whose solid needs
/// repair ([`needs_repair`]), each with its place there and the remark.
fn in_need(reply: &Value, features: usize) -> Vec<(usize, String)> {
    let timeline = reply["timeline"].as_array().into_iter().flatten().take(features).enumerate();
    timeline.filter(|(_, f)| f["type"] == "BaseFeature" && said(f).is_none()).filter_map(|(at, f)| Some((at, format!("{}: {}", f["name"].as_str().unwrap_or_default(), needs_repair(all_said(f)?)?)))).collect()
}

/// The solid bodies of an opened design that SolidCraft says need repair, each with that remark as
/// its `repair`; `None`: it was not asked.
fn needing(reply: &Value) -> Option<Vec<Value>> {
    let said = reply["repair"].as_array()?;
    let of = |mut b: Value| {
        b["repair"] = said.iter().find(|r| r["body"] == b["name"])?["detail"].clone();
        Some(b)
    };
    Some(solids_apart(reply).0.into_iter().filter_map(of).collect())
}

/// How often [`needing_in_time`] asks SolidCraft again, at most.
const ASKED_AGAIN: usize = 200_000;

/// The solids of the design that `document` holds that SolidCraft says need repair, as soon as they
/// make `enough`. SolidCraft checks an imported solid beside what is asked next and says nothing of
/// it until it is through, so the first time it reads one it is asked again and again
/// (docs/WORKING-NOTES.md "An imported solid is checked").
fn needing_in_time(document: &Value, host: &mut dyn Host, enough: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let Ok(mut reply) = asked(host, document) else { return Vec::new() };
    let mut needy = needing(&reply).unwrap_or_default();
    for _ in 0..ASKED_AGAIN {
        if enough(&needy) || host.cancelled() {
            break;
        }
        let Some(names) = host.repair_now() else { break };
        if names != reply["repair"] {
            reply["repair"] = names;
            needy = needing(&reply).unwrap_or_default();
        }
    }
    needy
}

/// Whether each built body of `needy`, which SolidCraft says need repair, is a stored solid of
/// `want` of its own that needs it too: one of `stored`, the solids opened without a history. What
/// SolidCraft says of an imported solid it says word for word of every piece a later feature made of
/// it, so one such piece stands for all with the same words.
fn no_sounder(needy: &[Value], want: &[Value], stored: &[Value]) -> bool {
    let same = |w: &Value, b: &Value| differs(w, b).is_empty() || within(w, b);
    let mut stored: Vec<&Value> = stored.iter().collect();
    let mut free: Vec<&Value> = want.iter().filter(|w| stored.iter().position(|b| same(w, b)).map(|k| stored.swap_remove(k)).is_some()).collect();
    let (alike, other): (Vec<&Value>, Vec<&Value>) = needy.iter().partition(|b| free.iter().position(|w| same(w, b)).map(|k| free.swap_remove(k)).is_some());
    other.iter().all(|b| b["repair"].is_string() && alike.iter().any(|a| a["repair"] == b["repair"]))
}

/// What is said of the base features `of` of a history that stands though their solids need repair.
fn repair_loss(of: &[(usize, String)]) -> Value {
    let words: Vec<&str> = of.iter().map(|(_, words)| words.as_str()).collect();
    json!({ "code": "base-needs-repair", "count": of.len(),
            "message": format!("SolidCraft says that the solids of base features need repair before they can be modelled. The history gives the solids the file stores, and where SolidCraft says it of a body of the history, it says it of the exact solid of that body too, or of another piece of the same base feature; a feature added to such a body can fail ({})", words.join(", ")) })
}

/// The message on a history whose base feature's solid `words` needs repair where the exact
/// solid is not known to.
fn repair_refused(words: &str) -> String {
    let (name, words) = words.split_once(": ").unwrap_or(("", words));
    format!("SolidCraft does not build the feature {name} of the history ({words}); it does not say so of the exact solids of the component")
}

/// What SolidCraft warns of a feature, note by note.
fn notes(warning: &str) -> Vec<String> {
    // the advice behind the words has a "; " of its own
    let warning = warning.replace("the cut removes no material; check where its profile lies, the direction and the distance", "the cut removes no material");
    let mut out: Vec<String> = Vec::new();
    for note in warning.split("; ") {
        // the points of the edges a note counts, a "; " between them, are the note's own
        match out.last_mut().filter(|_| note.starts_with("a point on ") || note.starts_with('(')) {
            Some(last) => *last = format!("{last}; {note}"),
            None => out.push(note.to_string()),
        }
    }
    out
}

/// What SolidCraft warns of a cut, a hole or cut copies that meet no material: the feature
/// stands and its bodies are as they were, which Fusion takes without a word
/// (docs/fusion/MAPPING.md "Cuts that remove nothing").
fn removes_nothing(note: &str) -> bool {
    note.ends_with(" remove no material") || note.ends_with(" removes no material")
}

/// What SolidCraft warns of a pattern whose source is a pattern or mirror alone: it repeats the
/// copies and not what they are copies of. Fusion's does the same (docs/fusion/FORMAT.md
/// "A Mirror or pattern of a Mirror or pattern").
fn copies_alone(note: &str) -> bool {
    note.starts_with("copies only the copies `")
}

/// What SolidCraft warns of a join with a piece that does not touch its body: the body stands in
/// pieces until a later feature joins them (docs/fusion/MAPPING.md "Pieces a later feature
/// joins"). Where none does, the bodies are not those of the file.
fn pieces_apart(note: &str) -> bool {
    note.starts_with("the joined piece doesn't touch `") && note.contains(" separate pieces")
}

/// What SolidCraft warns of a cut that lies inside a body whole: the hollow it makes is in the
/// solid the file stores too, or the volumes differ.
fn hollows(note: &str) -> bool {
    note.starts_with("the cut leaves a closed cavity inside `")
}

/// What SolidCraft warns of a cut that takes whole bodies away, as pieces an earlier cut parted
/// off: Fusion does so without a word (docs/fusion/MAPPING.md "Cuts that take a whole body").
fn takes_whole(note: &str) -> bool {
    note.starts_with("the cut removes all of `")
}

/// What SolidCraft warns of an extrude whose taper brings its profile to nothing before the
/// distance asked for: the solid ends there, in Fusion too and without a word
/// (docs/fusion/MAPPING.md "Tapers that close early").
fn closes_early(note: &str) -> bool {
    let after = note.strip_prefix("the taper closes the profile ").and_then(|n| n.split_once(" mm from the start, short of the "));
    after.is_some_and(|(at, asked)| at.parse::<f64>().is_ok() && asked.strip_suffix(" mm asked for").is_some_and(|d| d.parse::<f64>().is_ok()))
}

/// What SolidCraft warns of a pattern of faces whose picked faces alone do not close: it repeats
/// the rest of their pocket or boss too (docs/fusion/MAPPING.md "RectangularPattern").
fn closes_the_rest(note: &str) -> bool {
    let after = note.strip_prefix("also copied ").map_or("", |n| n.trim_start_matches(|c: char| c.is_ascii_digit()));
    [" more face of ", " more faces of "].iter().any(|w| after.starts_with(w)) && after.ends_with(" which the picked faces need to close")
}

/// What SolidCraft warns of a fillet or chamfer that names an edge its two faces already run
/// smoothly over: it leaves that edge as it is and rounds the others, as Fusion does when a
/// picked face has such an edge (docs/fusion/MAPPING.md "Edges with nothing to blend").
fn smooth_already(note: &str) -> bool {
    let after = note.trim_start_matches(|c: char| c.is_ascii_digit());
    after.len() < note.len() && [" edge skipped: ", " edges skipped: "].iter().any(|w| after.strip_prefix(w).is_some_and(|why| why.contains("faces meet tangentially, so there is nothing to blend")))
}

/// What SolidCraft warns of a fillet or chamfer asked for without its tangent chain: it built the
/// picked edges and leaves sharp what they run on into, as Fusion does where its chain is off
/// (docs/fusion/MAPPING.md "A fillet or chamfer asked for another way").
fn chain_left_sharp(note: &str) -> bool {
    let on = note.split_once(" into smoothly ").map_or("", |(_, on)| on);
    note.starts_with(|c: char| c.is_ascii_digit()) && ["is", "are"].iter().any(|n| {
        let on = on.strip_prefix(n).and_then(|on| on.strip_prefix(" still sharp because tangent_chain: false "));
        on.is_some_and(|on| on.starts_with("rounds only the picked edge") || on.starts_with("chamfers only the picked edge"))
    })
}

/// The features of the timeline of `reply` that SolidCraft built with a note `such` holds for,
/// each with its words.
fn noted(reply: &Value, such: fn(&str) -> bool) -> Vec<String> {
    let of = |f: &Value| {
        let words = notes(f["warning"].as_str()?).into_iter().find(|n| such(n))?;
        said(f).is_none().then(|| format!("{}: {words}", f["name"].as_str().unwrap_or_default()))
    };
    reply["timeline"].as_array().into_iter().flatten().filter_map(of).collect()
}

/// The base features of the timeline of `reply` whose solids SolidCraft closed without faces of no
/// width ([`no_width`]), each with its words.
fn thin_faces(reply: &Value) -> Vec<String> {
    let of = |f: &Value| {
        let words = outside_brackets(f["warning"].as_str()?).into_iter().find(|w| w.split_once(": ").is_some_and(|(_, w)| no_width(w).is_some()))?;
        (f["type"] == "BaseFeature").then(|| format!("{}: {words}", f["name"].as_str().unwrap_or_default()))
    };
    reply["timeline"].as_array().into_iter().flatten().filter_map(of).collect()
}

/// What SolidCraft says against the feature `f` of a timeline: its error, or its warning.
/// That it removes nothing, repeats the copies of its source alone, joins a piece apart from
/// its body, leaves a closed cavity, takes a whole body away, repeats faces beside the picked
/// ones, leaves an edge that is smooth already, or leaves sharp what the picked edges run on
/// into, is not against it: the bodies are compared.
/// The warning of an import feature (a base feature of a history) is its solid's, not the
/// history's, while everything it says leaves the solid as it was written ([`solid_stands`],
/// all of its remarks: [`all_words`]), or say of it that it needs repair ([`needs_repair`]:
/// whether the history stands so is decided with its bodies); faces turned over, left out or
/// read as surfaces and words not known stay the feature's failure. The bodies are compared all
/// the same.
fn said(f: &Value) -> Option<&str> {
    fn text(v: &Value) -> Option<&str> {
        v.as_str().filter(|s| !s.is_empty())
    }
    if let Some(error) = text(&f["error"]) {
        return Some(error);
    }
    let warning = all_said(f)?;
    let solid = f["type"] == "BaseFeature" && (solid_stands(warning, false) || needs_repair(warning).is_some());
    let meant = notes(warning).iter().all(|n| removes_nothing(n) || copies_alone(n) || pieces_apart(n) || hollows(n) || takes_whole(n) || closes_the_rest(n) || closes_early(n) || smooth_already(n) || chain_left_sharp(n));
    (!solid && !meant).then_some(warning)
}

/// The message on a feature of the timeline that SolidCraft does not build ([`said`]).
fn feature_not_built(f: &Value) -> Option<String> {
    Some(format!("SolidCraft does not build the feature {} of the history ({})", f["name"].as_str().unwrap_or_default(), said(f)?))
}

/// What SolidCraft said of a history it opened, when it does not stand as built: a feature
/// with an error or a warning ([`said`]), a parameter kept as typed without the file's value.
/// `features`: how many features, the first of the timeline, are the history's (the import
/// features behind them say of a solid what they say in the design of exact solids, and
/// their bodies are compared).
fn not_built(reply: &Value, values: &[(String, f64)], features: usize) -> Option<(&'static str, String)> {
    if let Some(why) = reply["timeline"].as_array().into_iter().flatten().take(features).find_map(feature_not_built) {
        return Some(("history-rebuild", why));
    }
    let said = |name: &str| reply["parameters"].as_array().into_iter().flatten().find(|p| p["name"] == name).and_then(|p| p["value"].as_f64());
    let off = values.iter().find(|(name, value)| !said(name).is_some_and(|v| (v - value).abs() <= 1e-9 * value.abs().max(1.0)));
    off.map(|(name, value)| {
        let got = said(name).map_or("no value".to_string(), |v| v.to_string());
        ("history-parameter", format!("the parameter {name} is {value} in the file and SolidCraft gives it {got}"))
    })
}

/// Whether SolidCraft's refusal `why` of a design begins with a feature of the history `h`
/// ("Fillet4: invalid input: ...").
fn names_a_feature(h: &History, why: &str) -> bool {
    h.written(1, 1).iter().any(|f| f["name"].as_str().is_some_and(|n| why.strip_prefix(n).is_some_and(|rest| rest.starts_with(": "))))
}

/// What SolidCraft says against the features of a design, each with its name: a refusal of the
/// design (the command line), or its timeline (the plugin).
fn refusals(reply: &Result<Value, String>) -> String {
    match reply {
        Err(why) => why.clone(),
        Ok(reply) => {
            let of = |f: &Value| said(f).map(|said| format!("{}: {said}", f["name"].as_str().unwrap_or_default()));
            reply["timeline"].as_array().into_iter().flatten().filter_map(of).collect::<Vec<_>>().join("; ")
        }
    }
}

/// More features that move faces than this, and the design is asked first up to the first of
/// them: SolidCraft tries each of them after the first is refused, each at the same cost.
const MANY_MOVED_FACES: usize = 16;

/// The design `document` of one history up to its first moved face, when it has many
/// ([`MANY_MOVED_FACES`]): what SolidCraft refuses of it, it refuses of the whole one, whose
/// first features are the same.
fn up_to_a_moved_face(document: &Value) -> Option<Value> {
    let features = document["features"].as_array()?;
    let moves = |f: &&Value| f["type"] == "transform_face";
    if features.iter().filter(moves).count() <= MANY_MOVED_FACES {
        return None;
    }
    let mut first = document.clone();
    first["features"].as_array_mut()?.truncate(features.iter().position(|f| moves(&f))? + 1);
    Some(first)
}

/// The design `document` of one history up to its second coil, without it, when it has two: joined
/// to a body or cut from it, a thread's coil costs SolidCraft more than all the rest of a part (over
/// 7 GB for one ball screw), and what is refused before it is refused of the whole history.
fn up_to_a_second_coil(document: &Value) -> Option<Value> {
    let features = document["features"].as_array()?;
    let second = features.iter().enumerate().filter(|(_, f)| f["type"] == "coil").nth(1)?.0;
    let mut first = document.clone();
    first["features"].as_array_mut()?.truncate(second);
    Some(first)
}

/// The history `h` with the moved faces that SolidCraft did not find on their body (`why`,
/// [`refusals`]) on the other piece of that body: a cut that parted it left the name `NAME` with
/// one piece, SolidCraft calls the other `NAME (1)`, and which is which was not told
/// ([`pieces_told`] tells the pieces a later feature names).
/// None: no moved face was missed so, or the first refusal is of something else: the features
/// up to it would be the same ones, and it would be refused again.
fn on_the_other_piece(h: &History, why: &str) -> Option<History> {
    let misses = |w: &str, name: &str| w.strip_prefix(name).is_some_and(|w| w.starts_with(": invalid input: no face at "));
    let missed = |name: &str| why.split("; ").any(|w| misses(w, name));
    if !h.features.iter().any(|f| matches!(f, Feature::MoveFace { name, .. } if misses(why, name))) {
        return None;
    }
    let mut other = h.clone();
    let mut found = false;
    for f in &mut other.features {
        if let Feature::MoveFace { name, body, .. } = f {
            if missed(name) {
                body.push_str(" (1)");
                found = true;
            }
        }
    }
    found.then_some(other)
}

/// The first feature `why` ([`refusals`]) is against, when it is a fillet or chamfer of `h`.
fn blend_refused<'a>(h: &'a History, why: &str) -> Option<&'a str> {
    let begins = |name: &str| why.strip_prefix(name).is_some_and(|w| w.starts_with(": ") || w.starts_with(" edge "));
    h.features.iter().find_map(|f| match f {
        Feature::Fillet { name, .. } | Feature::Chamfer { name, .. } if begins(name) => Some(name.as_str()),
        _ => None,
    })
}

/// The design of the history `h` up to its fillet or chamfer `blend`: up to its first piece, or
/// up to its last one (`whole`).
fn up_to_a_blend(name: &str, h: &History, blend: &str, whole: bool) -> Value {
    let mut document = alone_document(name, h);
    let end = end_of_a_blend(&document, blend, whole);
    if let Some(features) = document["features"].as_array_mut() {
        features.truncate(end);
    }
    document
}

/// How many features of `document` there are up to `blend`: up to its first piece, or up to its
/// last one (`whole`).
fn end_of_a_blend(document: &Value, blend: &str, whole: bool) -> usize {
    let piece = format!("{blend} edge ");
    let features = document["features"].as_array().map_or(&[][..], Vec::as_slice);
    let end = features.iter().rposition(|f| f["name"].as_str().is_some_and(|n| n == blend || whole && n.starts_with(&piece)));
    end.map_or(features.len(), |k| k + 1)
}

/// The history `h` with every piece of the bodies its cuts parted under its own name
/// (docs/fusion/MAPPING.md "The pieces of a cut"): SolidCraft gives the names in an order of its
/// own, so the design is built up to each cut, and its pieces are held against those the file
/// keeps from that step. `Err`: they do not say which piece is which.
fn pieces_told(name: &str, h: History, host: &mut Option<&mut dyn Host>) -> Result<History, crate::history::Refusal> {
    let mut h = h;
    for k in 0..h.parted.len() {
        let no = |what: &str, why: &str| crate::history::Refusal { code: "cut-pieces", what: what.into(), message: format!("a later feature names a piece of a body a cut parted, and which piece that is does not show: {why}") };
        let host = host.as_deref_mut().ok_or_else(|| no("not asked", "SolidCraft was not asked"))?;
        let pieces = h.parted[k].pieces.clone();
        let end = h.place_of(&h.parted[k]).ok_or_else(|| no("not asked", "the cut is not in the history"))? + 1;
        let mut built = alone_document(name, &h);
        let mut stored = built.clone();
        if let Some(features) = built["features"].as_array_mut() {
            features.truncate(end);
        }
        let component = stored["features"][0]["component"].clone();
        let first = highest(&stored) + 1;
        let import = |(k, p): (usize, &crate::history::PartedBody)| {
            let mut feature = design::import_feature(first + k as u64, &p.name, &format!("{}.step", p.name), p.step.clone(), component.clone());
            feature["body_names"] = json!([p.name]);
            feature
        };
        stored["features"] = pieces.iter().enumerate().map(import).collect();
        // the file's pieces are only measured: a remark on one, such as that it needs repair, does not matter
        let mut look = |document: &Value, remarks: bool| {
            let reply = asked(&mut *host, document);
            let why = if remarks || reply.is_err() { refusals(&reply) } else { String::new() };
            if why.is_empty() { reply.map(|r| solids_apart(&r).0) } else { Err(why) }
        };
        let stored = look(&stored, false).map_err(|why| no("piece not read", &format!("SolidCraft does not read the pieces the file keeps ({why})")))?;
        let built = look(&built, true).map_err(|why| no("cut not built", &format!("SolidCraft does not build the history up to the cut ({why})")))?;
        let mut told = BTreeMap::new();
        for p in &pieces {
            let find = |of: &[Value], name: &str| of.iter().find(|b| b["name"] == name).cloned();
            let given = find(&built, &p.name).ok_or_else(|| no("not told apart", "SolidCraft parts the body otherwise"))?;
            let own: Vec<&str> = stored.iter().filter(|s| same_piece(s, &given)).filter_map(|s| s["name"].as_str()).collect();
            let [own] = own[..] else {
                return Err(no("not told apart", "the pieces SolidCraft builds are not those the file keeps from that step, or are the same"));
            };
            told.insert(p.name.clone(), own.to_string());
        }
        if told.values().collect::<BTreeSet<_>>().len() != pieces.len() {
            return Err(no("not told apart", "two pieces SolidCraft builds are the same one of the file"));
        }
        if told.iter().any(|(a, b)| a != b) {
            h = h.with_pieces_told(k, &told).ok_or_else(|| no("not told apart", "a name made of the body's stands in front of the cut"))?;
        }
    }
    Ok(h)
}

/// Whether the measured bodies `a` and `b` are the same piece of a parted body: near enough to
/// tell it from the others. The solids at the history's end are compared by [`compared`].
fn same_piece(a: &Value, b: &Value) -> bool {
    let n = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let near = |key: &str| (n(&a[key]) - n(&b[key])).abs() <= 1e-3 * n(&a[key]).abs();
    let corner = |end: &str| (0..3).all(|k| (n(&a["bbox"][end][k]) - n(&b["bbox"][end][k])).abs() <= 0.01);
    near("volume_mm3") && near("area_mm2") && corner("min") && corner("max")
}

/// SolidCraft's answer to `document`. One it refused before is not opened again: the ways to ask
/// for a refused blend come to the same design more than once.
fn asked(host: &mut dyn Host, document: &Value) -> Result<Value, String> {
    let key = key_of(document);
    if let Some((_, kept, _)) = host.refused().and_then(|r| r.get(&key)).filter(|(whole, ..)| *whole) {
        return kept.clone();
    }
    let reply = host.look(&mut |out| serde_json::to_writer(out, document).map_err(std::io::Error::other));
    keep_refused(host, key, true, &reply);
    reply
}

/// The hash of `document`'s text.
fn key_of(document: &Value) -> u64 {
    use std::hash::Hasher;
    struct Hashed(std::collections::hash_map::DefaultHasher);
    impl Write for Hashed {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.write(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut hashed = Hashed(Default::default());
    let _ = serde_json::to_writer(&mut hashed, document);
    hashed.0.finish()
}

fn keep_refused(host: &mut dyn Host, key: u64, whole: bool, reply: &Result<Value, String>) {
    if reply.as_ref().map_or(true, |r| first_refusal(r).is_some()) {
        if let Some(refused) = host.refused() {
            let kept = refused.entry(key).or_insert_with(|| (whole, reply.clone(), Vec::new()));
            if whole && !kept.0 {
                (kept.0, kept.1) = (true, reply.clone());
            }
        }
    }
}

/// The first feature that failed in the design SolidCraft opened (`reply`: `document.inspect`),
/// as "NAME: reason".
pub fn first_refusal(reply: &Value) -> Option<String> {
    reply["timeline"].as_array().into_iter().flatten().find_map(|f| {
        let error = f["error"].as_str().filter(|e| !e.is_empty())?;
        Some(format!("{}: {error}", f["name"].as_str().unwrap_or_default()))
    })
}

/// SolidCraft's answer to `document`, asked no further than the first feature it refuses: to go on
/// it tries every later one too, and finds out for each how large it could be, which is most of
/// the time a refused history takes. What the ways to ask again need is the first refusal.
fn asked_to_a_refusal(host: &mut dyn Host, document: &Value) -> Result<Value, String> {
    match in_steps(host, document, 0) {
        Some(Stepped::Silent(reply) | Stepped::NotSilent(reply)) => reply,
        None => asked(host, document),
    }
}

/// `document` built step by step ([`Host::stepped`]), when the host does that.
fn in_steps(host: &mut dyn Host, document: &Value, silent: usize) -> Option<Stepped> {
    let features = document["features"].as_array().map_or(0, Vec::len);
    if features <= 2 {
        return None;
    }
    let key = key_of(document);
    if let Some((_, kept, stood)) = host.refused().and_then(|r| r.get(&key)) {
        if silent == 0 || stood.contains(&silent) {
            return Some(Stepped::Silent(kept.clone()));
        }
        // refused among the first `silent`; what else it says of them is asked for
        let first = kept.as_ref().map_or_else(|why| Some(why.clone()), first_refusal);
        let names = document["features"].as_array().into_iter().flatten().filter_map(|f| f["name"].as_str());
        let at: Vec<usize> = names.enumerate().filter(|(_, n)| first.as_ref().is_some_and(|why| why.starts_with(&format!("{n}: ")))).map(|(k, _)| k).collect();
        if matches!(at[..], [k] if k < silent) {
            return Some(Stepped::NotSilent(kept.clone()));
        }
    }
    if leaves_a_body_unnamed(document) {
        return None;
    }
    let marked = marked(document);
    let stepped = host.stepped(&mut |out| serde_json::to_writer(out, &marked).map_err(std::io::Error::other), features, silent)?;
    let (Stepped::Silent(reply) | Stepped::NotSilent(reply)) = &stepped;
    keep_refused(host, key, false, reply);
    if let (Stepped::Silent(_), Some((.., stood))) = (&stepped, host.refused().and_then(|r| r.get_mut(&key))) {
        stood.push(silent);
    }
    Some(stepped)
}

/// `document` with its marker behind its first feature, as [`Host::stepped`] takes it.
fn marked(document: &Value) -> Value {
    let mut marked = document.clone();
    marked["marker"] = json!(1);
    marked
}

/// Whether a feature of `document` makes a body and does not say its name. SolidCraft builds such a
/// design whole as it opens it, wherever its marker is, to name its bodies: steps save nothing.
fn leaves_a_body_unnamed(document: &Value) -> bool {
    let unnamed = |f: &Value| f["operation"] == "new_body" && f["body_names"].as_array().is_none_or(Vec::is_empty);
    document["features"].as_array().is_some_and(|features| features.iter().any(unnamed))
}

/// Whether `why` starts with the last feature of `document`, so that nothing after it is refused.
fn of_the_last_feature(document: &Value, why: &str) -> bool {
    let last = document["features"].as_array().and_then(|f| f.last()).and_then(|f| f["name"].as_str());
    last.is_some_and(|name| why.strip_prefix(name).is_some_and(|rest| rest.starts_with(": ")))
}

/// The SplitFace of `h` that `why` ([`refusals`]) is first against, when SolidCraft finds its tool
/// beside the faces it picks: every feature before it stands, so it divides nothing.
fn split_of_nothing<'a>(h: &'a History, why: &str) -> Option<&'a str> {
    let words = why.split("; ").next()?;
    h.features.iter().find_map(|f| match f {
        Feature::SplitFace { name, .. } if words.strip_prefix(name.as_str()) == Some(": invalid input: the tool does not cross the selected faces") => Some(name.as_str()),
        _ => None,
    })
}

/// The DeleteFace of `h` that `why` ([`refusals`]) is first against, and the number of the flat
/// face it names, when SolidCraft does not close the gap beside a curved face.
fn deletion_refused<'a>(h: &'a History, why: &str) -> Option<(&'a str, u64)> {
    let words = why.split("; ").next()?;
    h.features.iter().find_map(|f| {
        let Feature::Delete { name, .. } = f else { return None };
        let rest = words.strip_prefix(name.as_str())?.strip_prefix(": invalid input: Delete Face: face ")?;
        let (number, rest) = rest.split_once(' ')?;
        let flat = rest.starts_with("(a plane), borders face ") && rest.contains("requires planar neighbours");
        Some((name.as_str(), number.parse().ok().filter(|_| flat)?))
    })
}

/// More flat faces than this beside a picked one, and none is asked for with it: each way
/// opens the design up to the DeleteFace once.
const FACES_BESIDE: usize = 4;

/// The flat faces that share an edge with the face `number` of a body and hold none of the
/// points `picks`, a point on each: `faces` and `edges` as SolidCraft lists them, an edge named by the two
/// faces it lies between.
fn flat_beside(number: u64, faces: &[Value], edges: &[Value], picks: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let named = |name: &str| {
        let mut of = faces.iter().filter(|f| f["name"] == name);
        of.next().filter(|_| of.next().is_none())
    };
    let Some(face) = faces.iter().find(|f| f["index"] == number).and_then(|f| f["name"].as_str()) else { return Vec::new() };
    let vector = |v: &Value| serde_json::from_value::<[f64; 3]>(v.clone()).ok();
    let mut out: Vec<[f64; 3]> = Vec::new();
    for (a, b) in edges.iter().filter_map(|e| e["name"].as_str()?.split_once('|')) {
        let other = if a == face { b } else if b == face { a } else { continue };
        let Some(f) = named(other).filter(|_| other != face) else { continue };
        let (Some(n), Some(at)) = (vector(&f["plane_normal"]), vector(&f["point"])) else { continue };
        let picked = picks.iter().any(|p| (0..3).map(|k| n[k] * (p[k] - at[k])).sum::<f64>().abs() < 1e-3);
        if !picked && !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

/// The history `h` with its DeleteFace `deletion` taking a flat face beside the picked flat face
/// `number` too, or all of them, whichever SolidCraft builds first: Fusion takes with a picked
/// face the rest of a notch that loses its place (docs/fusion/MAPPING.md "DeleteFace").
fn deleting_beside(name: &str, h: &History, deletion: &str, number: u64, host: &mut dyn Host) -> Option<History> {
    let (body, picks) = h.deletion(deletion)?;
    let mut before = up_to_a_blend(name, h, deletion, false);
    before["features"].as_array_mut()?.pop();
    let mut write = |out: &mut dyn Write| serde_json::to_writer(out, &before).map_err(std::io::Error::other);
    // the face's number counts in its body
    let of = |mut all: Vec<(String, Vec<Value>)>| match body {
        Some(body) => all.into_iter().find(|b| b.0 == body).map(|b| b.1),
        None => all.pop().filter(|_| all.is_empty()).map(|b| b.1),
    };
    let faces = of(host.faces(&mut write).ok()?)?;
    let edges = of(host.edges(&mut write).ok()?)?;
    let beside = flat_beside(number, &faces, &edges, picks);
    if beside.len() > FACES_BESIDE {
        return None;
    }
    let mut ways: Vec<&[[f64; 3]]> = beside.chunks(1).collect();
    if beside.len() > 1 {
        ways.push(&beside);
    }
    ways.into_iter().map(|more| h.deleting_more(deletion, more)).find(|h| asked(host, &up_to_a_blend(name, h, deletion, false)).is_ok_and(|r| refusals(&Ok(r)).is_empty()))
}

/// The history `h` with the edge sets at `sets` of its fillet `first` as one feature, when SolidCraft
/// builds it so: with the edges their tangent chains run on into named too, else with the
/// picked ones alone. Three openings up to that feature at most.
fn sets_as_one(name: &str, h: &History, first: &str, sets: std::ops::Range<usize>, ways: &mut Ways, host: &mut dyn Host) -> Option<History> {
    let mut before = up_to_a_blend(name, h, first, false);
    if let Some(features) = before["features"].as_array_mut() {
        features.pop();
    }
    // the refused design is mostly open still, and what is before the fillet stands in it
    let last = before["features"].as_array().and_then(|f| f.last()).and_then(|f| f["id"].as_u64());
    let open = last.and_then(|id| {
        let refused = marked(&ways.refused);
        host.edges_after(&mut |out| serde_json::to_writer(out, &refused).map_err(std::io::Error::other), id)
    });
    let edges = open.unwrap_or_else(|| host.edges(&mut |out| serde_json::to_writer(out, &before).map_err(std::io::Error::other)).unwrap_or_default());
    let picked = h.sets_as_one(sets.clone(), &[]);
    let chained = Some(h.sets_as_one(sets, &edges)).filter(|c| *c != picked);
    chained.into_iter().chain([picked]).find(|h| ways.builds(host, &up_to_a_blend(name, h, first, false)))
}

/// The ways to ask again for a blend SolidCraft refuses. Most differ from the refused design in
/// that one feature only, and SolidCraft builds everything before it again for each. A refused
/// feature leaves the model as it was, so these are put one behind the other into one design and
/// built in turn to the first that stands (docs/fusion/MAPPING.md "History"). Only what they say
/// there is used, never the design.
struct Ways {
    /// The refused design, and the place of the refused feature in it.
    refused: Value,
    place: Option<usize>,
    /// What gives the other ways, in the order they are asked in ([`other_ways`]).
    others: Box<dyn Fn() -> Vec<Value>>,
    /// How many ways were asked for: the first is mostly the one, and is asked alone.
    asked: usize,
    /// What a feature came to in place of the refused one ([`Ways::feature`]): whether it stands
    /// with not a word said against the design so far. A refused one is kept with the host.
    stands: BTreeMap<u64, bool>,
}

/// As many ways are tried ahead at most behind one that has to be asked alone, which may be the
/// one that builds.
const TRIED_AHEAD: usize = 4;

impl Ways {
    /// `why`: the refusal of `refused`.
    fn new(refused: Value, why: &str, others: Box<dyn Fn() -> Vec<Value>>) -> Ways {
        let place = refused["features"].as_array().and_then(|features| features.iter().position(|f| f["name"].as_str().is_some_and(|n| why.strip_prefix(n).is_some_and(|w| w.starts_with(": ")))));
        let place = place.filter(|_| !leaves_a_body_unnamed(&refused));
        Ways { refused, place, others, asked: 0, stands: BTreeMap::new() }
    }

    /// The feature `document` has in place of the refused one, without its id, and the hash of all
    /// it is built from. `None`: the two designs differ before it, or not in it.
    fn feature(&self, document: &Value) -> Option<(u64, Value)> {
        let place = self.place?;
        let (own, refused) = (document["features"].as_array()?, self.refused["features"].as_array()?);
        let mut feature = own.get(place)?.clone();
        let rest = |d: &Value| d.as_object().map(|o| o.iter().filter(|(k, _)| *k != "features").map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>());
        if own[..place] != refused[..place] || feature == refused[place] || rest(document) != rest(&self.refused) {
            return None;
        }
        feature.as_object_mut()?.remove("id");
        let mut all = document.clone();
        all["features"].as_array_mut()?.truncate(place);
        all["features"].as_array_mut()?.push(feature.clone());
        Some((key_of(&all), feature))
    }

    /// Whether SolidCraft refuses the feature `document` has in place of the refused one: known,
    /// or tried now with those of the ways still to come. `None`: `document` has to be asked.
    fn refuses(&mut self, host: &mut dyn Host, document: &Value) -> Option<bool> {
        let (key, feature) = self.feature(document)?;
        if host.refused()?.contains_key(&key) {
            return Some(true);
        }
        if self.stands.contains_key(&key) {
            return Some(false);
        }
        self.asked += 1;
        // where the second was the one before (the same blend after other features), it is again
        let second = key_of(&json!([self.refused["name"], self.refused["features"][self.place?]["name"], "its second way stands"]));
        if self.asked <= 1 + usize::from(host.refused()?.contains_key(&second)) {
            return None;
        }
        let mut tried = vec![(key, feature)];
        let mut ahead = None;
        let others: Vec<Option<(u64, Value)>> = (self.others)().iter().map(|d| self.feature(d)).collect();
        let from = others.iter().position(|o| o.as_ref().is_some_and(|o| o.0 == key)).map_or(0, |k| k + 1);
        for other in others.into_iter().skip(from) {
            let Some((key, feature)) = other else {
                ahead = ahead.or(Some(0));
                continue;
            };
            if tried.iter().any(|t| t.0 == key) || self.stands.contains_key(&key) || host.refused()?.contains_key(&key) {
                continue;
            }
            if let Some(n) = ahead.as_mut() {
                *n += 1;
                if *n > TRIED_AHEAD {
                    break;
                }
            }
            tried.push((key, feature));
        }
        if tried.len() < 2 {
            return None;
        }
        self.try_all(host, &tried)?;
        if host.refused()?.contains_key(&key) {
            return Some(true);
        }
        // it stands, and is built once more with what follows it
        if self.asked == 2 && document["features"].as_array().map(Vec::len) > self.place.map(|p| p + 1) {
            host.refused()?.insert(second, (true, Err(String::new()), Vec::new()));
        }
        self.stands.contains_key(&key).then_some(false)
    }

    /// Builds the features `tried` one after another in place of the refused one, to the first
    /// that stands, and keeps what each came to.
    fn try_all(&mut self, host: &mut dyn Host, tried: &[(u64, Value)]) -> Option<()> {
        let place = self.place?;
        let mut document = self.refused.clone();
        let first = highest(&document) + 1;
        let features = document["features"].as_array_mut()?;
        features.truncate(place);
        for (k, (_, feature)) in tried.iter().enumerate() {
            let mut feature = feature.clone();
            feature["id"] = json!(first + k as u64);
            feature["name"] = json!(format!("way {}", k + 1));
            features.push(feature);
        }
        document["marker"] = json!(place + 1);
        let places: Vec<usize> = (place..place + tried.len()).collect();
        let replies = host.tried(&mut |out| serde_json::to_writer(out, &document).map_err(std::io::Error::other), &places)?;
        for (k, (mut reply, (key, _))) in replies.into_iter().zip(tried).enumerate() {
            let timeline = reply["timeline"].as_array_mut()?;
            // what stands before them stood in the refused design
            if timeline.len() <= place + k || timeline[..place].iter().any(fails) {
                return None;
            }
            if fails(&timeline[place + k]) {
                host.refused()?.insert(*key, (true, Err("refused among other ways".into()), Vec::new()));
            } else {
                timeline.drain(place..place + k);
                self.stands.insert(*key, refusals(&Ok(reply)).is_empty());
            }
        }
        Some(())
    }

    /// Keeps that SolidCraft refused the feature `document` has in place of the refused one, when
    /// `reply`, its answer to it, says so.
    fn heard(&self, host: &mut dyn Host, document: &Value, reply: &Result<Value, String>) {
        let why = reply.as_ref().map_or_else(|why| Some(why.clone()), first_refusal);
        let (Some(why), Some((key, _)), Some(place)) = (why, self.feature(document), self.place) else { return };
        let own = document["features"][place]["name"].as_str();
        if let (true, Some(refused)) = (own.is_some_and(|n| why.strip_prefix(n).is_some_and(|w| w.starts_with(": "))), host.refused()) {
            refused.insert(key, (true, Err(why), Vec::new()));
        }
    }

    /// Whether SolidCraft builds `document`, a design up to the refused feature or beyond it,
    /// without a word against it.
    fn builds(&mut self, host: &mut dyn Host, document: &Value) -> bool {
        match self.refuses(host, document) {
            Some(true) => return false,
            // it was built just so
            Some(false) if document["features"].as_array().map(Vec::len) == self.place.map(|p| p + 1) => {
                if let Some(silent) = self.feature(document).and_then(|(key, _)| self.stands.get(&key)) {
                    return *silent;
                }
            }
            _ => {}
        }
        let reply = asked(host, document);
        self.heard(host, document, &reply);
        reply.is_ok_and(|r| refusals(&Ok(r)).is_empty())
    }
}

/// Those of the points `picks` that lie on a hollow edge between two flat faces: `faces` and
/// `edges` as SolidCraft lists them of the body.
fn hollow_edges(faces: &[Value], edges: &[Value], picks: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let vector = |v: &Value| serde_json::from_value::<[f64; 3]>(v.clone()).ok();
    let plane = |name: &str| {
        let mut of = faces.iter().filter(|f| f["name"] == name);
        let face = of.next().filter(|_| of.next().is_none())?;
        Some((vector(&face["plane_normal"])?, vector(&face["point"])?))
    };
    let hollow = |pick: &[f64; 3]| {
        let edge = edges.iter().find(|e| vector(&e["mid"]).is_some_and(|m| (0..3).all(|k| (m[k] - pick[k]).abs() < 1e-3)))?;
        let (a, b) = edge["name"].as_str()?.split_once('|')?;
        let ((normal, _), (_, point)) = (plane(a)?, plane(b)?);
        Some((0..3).map(|k| normal[k] * (point[k] - pick[k])).sum::<f64>() > 1e-6)
    };
    picks.iter().filter(|p| hollow(p) == Some(true)).copied().collect()
}

/// The history `h` with the edge sets of one radius of its fillets as one feature each, their
/// hollow edges rounded before the others by one of their own (docs/fusion/MAPPING.md
/// "Fillet"): with the tangent chains of the edges spelt out, and with the picked edges alone.
/// Empty: no fillet has both kinds of edges in such sets.
fn hollow_first(name: &str, h: &History, host: &mut dyn Host) -> Vec<History> {
    let (mut chained, mut picked) = (h.clone(), h.clone());
    let mut found = false;
    let runs = h.sets_of_one_radius();
    // the design is built once for all of them: up to each alone, a long history takes minutes
    let whole = alone_document(name, h);
    let features = whole["features"].as_array().map_or(&[][..], Vec::as_slice);
    let before = |first: &String| features.iter().rposition(|f| f["name"] == **first)?.checked_sub(1).and_then(|k| features[k]["id"].as_u64());
    let after: Option<Vec<u64>> = runs.iter().map(|(first, _)| before(first)).collect();
    let rolled = after.filter(|a| a.len() > 1).and_then(|a| host.rolled(&mut |out| serde_json::to_writer(out, &whole).map_err(std::io::Error::other), &a));
    let mut rolled = rolled.filter(|r| r.len() == runs.len()).map(Vec::into_iter);
    for (first, sets) in runs {
        let mut before = up_to_a_blend(name, h, &first, false);
        if let Some(features) = before["features"].as_array_mut() {
            features.pop();
        }
        let mut write = |out: &mut dyn Write| serde_json::to_writer(out, &before).map_err(std::io::Error::other);
        let listed = match &mut rolled {
            Some(each) => each.next(),
            None => match host.faces(&mut write) {
                Ok(faces) => host.edges(&mut write).ok().map(|edges| (faces, edges)),
                // the bodies before every later fillet hold the refused feature too
                Err(why) if names_a_feature(h, &why) => break,
                Err(_) => None,
            },
        };
        let Some((faces, edges)) = listed else { continue };
        let picks = h.fillet_picks(sets.clone());
        let hollow: Vec<[f64; 3]> = edges.iter().flat_map(|(body, edges)| faces.iter().filter(move |f| f.0 == *body).flat_map(|f| hollow_edges(&f.1, edges, &picks)).collect::<Vec<_>>()).collect();
        let Some(alone) = picked.sets_as_one(sets.clone(), &[]).hollow_first(&first, &hollow) else { continue };
        picked = alone;
        chained = chained.sets_as_one(sets.clone(), &edges).hollow_first(&first, &hollow).unwrap_or(chained);
        found = true;
    }
    let mut out = if found { vec![chained, picked] } else { Vec::new() };
    out.dedup();
    out.iter_mut().for_each(History::tell_turns);
    out
}

/// The middles of the edges round the one flat face of a body that all the points `picks` lie on
/// and that has one of them on an edge: `faces` and `edges` as SolidCraft lists them.
/// `None`: there is no such face, or not one alone.
fn borders_of_one(faces: &[Value], edges: &[Value], picks: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
    let vector = |v: &Value| serde_json::from_value::<[f64; 3]>(v.clone()).ok();
    let mut found = faces.iter().filter_map(|f| {
        let (normal, at, name) = (vector(&f["plane_normal"])?, vector(&f["point"])?, f["name"].as_str()?);
        if faces.iter().filter(|g| g["name"] == name).count() > 1 || picks.iter().any(|p| (0..3).map(|k| normal[k] * (p[k] - at[k])).sum::<f64>().abs() > 1e-3) {
            return None;
        }
        let round = edges.iter().filter(|e| e["name"].as_str().and_then(|n| n.split_once('|')).is_some_and(|(a, b)| a == name || b == name));
        let round: Vec<[f64; 3]> = round.map(|e| vector(&e["mid"])).collect::<Option<_>>()?;
        let met = round.iter().any(|m| picks.iter().any(|p| (0..3).all(|k| (m[k] - p[k]).abs() < 1e-3)));
        met.then_some(round)
    });
    found.next().filter(|_| found.next().is_none())
}

/// The history `h` with its fillets and chamfers of a picked face round the edges the face has in
/// the body as built, where these are others than the file's copy of the face has
/// (docs/fusion/MAPPING.md "A picked face"). `None`: there is none.
fn bordered_as_built(name: &str, h: &History, host: &mut dyn Host) -> Option<History> {
    let mut out = h.clone();
    let blends = h.features.iter().filter_map(|f| match f {
        Feature::Fillet { name, .. } | Feature::Chamfer { name, .. } if h.bordered.contains(name) => Some(name.as_str()),
        _ => None,
    });
    for blend in blends {
        let Some((body, picks)) = out.blend(blend) else { continue };
        let mut before = up_to_a_blend(name, &out, blend, false);
        if let Some(features) = before["features"].as_array_mut() {
            features.pop();
        }
        let mut write = |out: &mut dyn Write| serde_json::to_writer(out, &before).map_err(std::io::Error::other);
        let (Ok(faces), Ok(edges)) = (host.faces(&mut write), host.edges(&mut write)) else { continue };
        let of = |b: &&(String, Vec<Value>)| body.is_none_or(|n| n == b.0);
        let mut round = faces.iter().filter(of).filter_map(|(b, faces)| borders_of_one(faces, &edges.iter().find(|e| e.0 == *b)?.1, picks));
        let Some(now) = round.next().filter(|_| round.next().is_none()) else { continue };
        let near = |p: &[f64; 3], all: &[[f64; 3]]| all.iter().any(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-3));
        if !(now.len() == picks.len() && now.iter().all(|p| near(p, picks))) {
            out = out.bordering(blend, now);
        }
    }
    (out != *h).then_some(out)
}

/// The history `h` with the two sizes of its chamfers in each other's place on the edges between
/// faces of equal height that run downwards in the body as built: SolidCraft takes the other face
/// first there (docs/fusion/MAPPING.md "Which face SolidCraft takes first"). `None`: there is none.
fn first_faces_as_built(name: &str, h: &History, host: &mut dyn Host) -> Option<History> {
    let vector = |v: &Value| serde_json::from_value::<[f64; 3]>(v.clone()).ok();
    let mut out = h.clone();
    for f in &h.features {
        let Feature::Chamfer { name: chamfer, body, .. } = f else { continue };
        let Some(level) = h.level_faces.get(chamfer) else { continue };
        let mut before = up_to_a_blend(name, &out, chamfer, false);
        if let Some(features) = before["features"].as_array_mut() {
            features.pop();
        }
        let Ok(edges) = host.edges(&mut |out: &mut dyn Write| serde_json::to_writer(out, &before).map_err(std::io::Error::other)) else { continue };
        let of = |b: &&(String, Vec<Value>)| body.as_ref().is_none_or(|n| *n == b.0);
        let down = |at: &&[f64; 3]| {
            let mut there = edges.iter().filter(of).flat_map(|b| &b.1).filter(|e| vector(&e["mid"]).is_some_and(|m| (0..3).all(|k| (m[k] - at[k]).abs() < 1e-3)));
            let ends = there.next().filter(|_| there.next().is_none()).and_then(|e| Some((vector(&e["start"])?, vector(&e["end"])?)));
            ends.is_some_and(|(start, end)| end[2] < start[2] - 1e-6)
        };
        let down: Vec<[f64; 3]> = level.iter().filter(down).copied().collect();
        if !down.is_empty() {
            out = out.with_sizes_exchanged(chamfer, &down);
        }
    }
    out.level_faces.clear();
    (out.features != h.features || out.exchanged != h.exchanged).then_some(out)
}

/// The history `h` with each fillet, chamfer and DeleteFace SolidCraft refuses (`why`) asked for
/// another way, and SolidCraft's answer to it: for each in turn the first way it builds, asked up to that
/// feature. A SplitFace that divides nothing is left out ([`split_of_nothing`]), a DeleteFace is
/// asked for with the flat faces beside it ([`deleting_beside`]), a fillet of several edge sets is asked for as one feature first. None: one is
/// refused in every way, or something else is refused. The ways round the same edges by the
/// same size or take faces off, and the bodies are compared all the same.
fn asked_another_way(name: &str, h: &History, why: &str, host: &mut dyn Host) -> Option<(History, Value)> {
    let mut h = h.clone();
    let mut why = why.to_string();
    loop {
        let nothing = split_of_nothing(&h, &why).map(|split| h.without_split(split));
        let deletion = deletion_refused(&h, &why).map(|(d, number)| (d.to_string(), number));
        if nothing.is_some() || deletion.is_some() {
            h = match (nothing, deletion) {
                (Some(without), _) => without?,
                (None, deletion) => deletion.and_then(|(d, number)| deleting_beside(name, &h, &d, number, host))?,
            };
            let reply = asked_to_a_refusal(host, &alone_document(name, &h));
            why = refusals(&reply);
            if let (true, Ok(reply)) = (why.is_empty(), reply) {
                h.tell_turns();
                return Some((h, reply));
            }
            continue;
        }
        let blend = blend_refused(&h, &why)?.to_string();
        let sets = h.fillet_sets(&blend);
        if sets.as_ref().is_some_and(|(first, _)| h.as_one.contains_key(first)) {
            return None;
        }
        let tried = h.turns.get(&blend).copied();
        let (of, refused, component) = (h.clone(), blend.clone(), name.to_string());
        let mut ways = Ways::new(alone_document(name, &h), &why, Box::new(move || other_ways(&component, &of, &refused, tried)));
        let one = sets.and_then(|(first, sets)| sets_as_one(name, &h, &first, sets, &mut ways, host));
        // one of a history asked for without any chain ([`History::picked_alone`]) has its
        // other way left
        if one.is_none() && tried.is_some_and(|t| t != crate::history::AnotherWay::Picked || !h.turns_of(&blend).contains(&crate::history::AnotherWay::Each) || h.left_sharp(&blend)) {
            return None;
        }
        // of many edges the first alone is asked for first: each one refused costs as much as all
        let builds = |h: &History, ways: &mut Ways, host: &mut dyn Host| {
            let single = h.count() > h.features.len();
            [false, true].iter().filter(|whole| **whole || single).all(|whole| ways.builds(host, &up_to_a_blend(name, h, &blend, *whole)))
        };
        // a way that is taken when it builds: the history is asked for with it in the same steps
        let mut told = None;
        let mut goes_on = |h: &History, ways: &mut Ways, host: &mut dyn Host| {
            let document = alone_document(name, h);
            if ways.refuses(host, &document) == Some(true) {
                return false;
            }
            match in_steps(host, &document, end_of_a_blend(&document, &blend, true)) {
                Some(Stepped::Silent(reply)) => {
                    told = Some(reply);
                    true
                }
                Some(Stepped::NotSilent(reply)) => {
                    ways.heard(host, &document, &reply);
                    false
                }
                None => builds(h, ways, host),
            }
        };
        h = match one {
            Some(one) => one,
            None => {
                // a chamfer's flat corner is given up before anything else is; a turn the mitre
                // builds with is asked for with the flat corner too
                let mitred = h.corners_mitred(Some(&blend));
                let plain = mitred.as_ref().unwrap_or(&h);
                if mitred.is_some() && goes_on(plain, &mut ways, host) {
                    plain.clone()
                } else if let Some((turn, turned)) = plain.turns_of(&blend).into_iter().filter(|t| Some(*t) != tried).map(|t| (t, plain.asked_again(&blend, t))).find(|(_, h)| if mitred.is_some() { builds(h, &mut ways, host) } else { goes_on(h, &mut ways, host) }) {
                    let flat = h.asked_again(&blend, turn);
                    if mitred.is_some() && !matches!(turn, crate::history::AnotherWay::Each) && goes_on(&flat, &mut ways, host) { flat } else { turned }
                } else {
                    let every = h.corners_mitred(None);
                    match every.as_ref().unwrap_or(&h).sets_asked_again(&blend).filter(|h| goes_on(h, &mut ways, host)) {
                        Some(sets) => sets,
                        // the edges it rounds alone, when it refuses others alone
                        None => {
                            let refused: Vec<usize> = (0..plain.edges_of_blend(&blend)).filter(|k| plain.with_edges(&blend, |e| e == *k).is_some_and(|h| !builds(&h, &mut ways, host))).collect();
                            plain.with_edges(&blend, |e| !refused.contains(&e)).filter(|h| goes_on(h, &mut ways, host))?
                        }
                    }
                }
            }
        };
        let reply = told.unwrap_or_else(|| asked_to_a_refusal(host, &alone_document(name, &h)));
        why = refusals(&reply);
        if let (true, Ok(reply)) = (why.is_empty(), reply) {
            h.tell_turns();
            return Some((h, reply));
        }
    }
}

/// The designs [`asked_another_way`] asks for in place of the refused `blend` of `h`, in its
/// order, as far as they do not hang on an answer: `tried` is the way it was asked for.
fn other_ways(name: &str, h: &History, blend: &str, tried: Option<crate::history::AnotherWay>) -> Vec<Value> {
    let mitred = h.corners_mitred(Some(blend));
    let every = h.corners_mitred(None);
    let plain = mitred.as_ref().unwrap_or(h);
    let turned = plain.turns_of(blend).into_iter().filter(|t| Some(*t) != tried).map(|t| plain.asked_again(blend, t));
    let sets = every.as_ref().unwrap_or(h).sets_asked_again(blend);
    let alone = (0..plain.edges_of_blend(blend)).filter_map(|k| plain.with_edges(blend, |e| e == k));
    mitred.iter().cloned().chain(turned).chain(sets).chain(alone).map(|h| alone_document(name, &h)).collect()
}

/// Whether a history SolidCraft refuses (`about`) comes to the refused feature with another body
/// without the tangent chains (`alone`, [`History::picked_alone`]): SolidCraft warns there of a
/// blend that leaves edges sharp its chain would have taken. One opening, up to that feature.
fn chains_before(name: &str, alone: &History, about: &Value, host: &mut dyn Host) -> bool {
    let mut document = alone_document(name, alone);
    let (Some(why), Some(features)) = (about["message"].as_str(), document["features"].as_array_mut()) else { return false };
    let refused = |f: &Value| f["name"].as_str().is_some_and(|n| [format!("({n}: "), format!("({n} edge "), format!("the feature {n} of the history")].iter().any(|w| why.contains(w)));
    let Some(end) = features.iter().position(refused) else { return false };
    features.truncate(end);
    if !features.iter().any(|f| f["tangent_chain"] == false) {
        return false;
    }
    asked(host, &document).is_ok_and(|reply| !noted(&reply, chain_left_sharp).is_empty())
}

/// The bodies of one component and where the design has it.
type Placed<'a> = (&'a [Value], &'a [([[f64; 3]; 3], [f64; 3])]);

/// What of the bodies `got` of an opened design is not as its components have it.
struct Unplaced<'a> {
    /// The components, by their place in `built` and then in `stored`, with a body that is
    /// not among `got` where a placement has it.
    astray: Vec<usize>,
    /// Those bodies: the volume, and the centre of mass where the placement has it.
    missing: Vec<(Option<f64>, Vec<f64>)>,
    /// The bodies of `got` that are none of theirs.
    left: Vec<&'a Value>,
}

/// Holds the bodies `got` of the opened design against the bodies of its components, each
/// where a placement of its component has it: `built` those SolidCraft built of each history
/// alone, `stored` the solids of the other components as SolidCraft measured each alone (a
/// report's `alone` bodies). One body of its own for each, with the volume, the area and the
/// centre of mass moved by the placement.
fn unplaced<'a>(built: &[Placed], stored: &[Placed], got: &'a [Value]) -> Unplaced<'a> {
    let mut left: Vec<&Value> = got.iter().collect();
    let (mut astray, mut missing) = (Vec::new(), Vec::new());
    let all = built.iter().map(|b| (b, ["volume_mm3", "area_mm2", "center_of_mass"])).chain(stored.iter().map(|s| (s, ["volume", "area", "center"])));
    for (k, ((bodies, placements), [volume, area, center])) in all.enumerate() {
        for (r, t) in placements.iter() {
            for b in bodies.iter() {
                let c: Vec<f64> = b[center].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
                let at: Vec<f64> = match c.len() {
                    3 => (0..3).map(|i| (0..3).map(|x| r[i][x] * c[x]).sum::<f64>() + t[i]).collect(),
                    _ => Vec::new(),
                };
                match left.iter().position(|g| stands(g, b[volume].as_f64(), &at) && same_area(g, b[area].as_f64())) {
                    Some(k) => {
                        left.swap_remove(k);
                    }
                    None => {
                        astray.push(k);
                        missing.push((b[volume].as_f64(), at));
                    }
                }
            }
        }
    }
    astray.dedup();
    Unplaced { astray, missing, left }
}

fn relative(want: Option<f64>, got: &Value) -> bool {
    matches!((want, got.as_f64()), (Some(a), Some(b)) if (a - b).abs() <= REL * a.abs().max(1.0))
}

fn same_area(got: &Value, area: Option<f64>) -> bool {
    relative(area, &got["area_mm2"])
}

/// Whether the body `got` of an opened design has this volume and its centre of mass here.
fn stands(got: &Value, volume: Option<f64>, at: &[f64]) -> bool {
    let center = center_of(got);
    relative(volume, &got["volume_mm3"]) && center.len() == 3 && at.len() == 3 && center.iter().zip(at).all(|(a, b)| (a - b).abs() <= ABS)
}

fn center_of(got: &Value) -> Vec<f64> {
    got["center_of_mass"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect()
}

/// Whether each body of `missing` ([`Unplaced`]) is there after all, a body of its own among
/// `left`: with its volume in its place, and the same body, area too, as one of `again`, the
/// bodies of [`solids_document`] opened, which stand where the design has them.
fn as_measured_again(missing: &[(Option<f64>, Vec<f64>)], left: &[&Value], again: &[Value]) -> bool {
    let mut left = left.to_vec();
    let mut again: Vec<&Value> = again.iter().collect();
    missing.iter().all(|(volume, at)| {
        let found = left.iter().enumerate().filter(|(_, g)| stands(g, *volume, at)).find_map(|(k, g)| {
            let same = |a: &&Value| stands(g, a["volume_mm3"].as_f64(), &center_of(a)) && same_area(g, a["area_mm2"].as_f64());
            Some((k, again.iter().position(same)?))
        });
        if let Some((k, a)) = found {
            left.swap_remove(k);
            again.swap_remove(a);
        }
        found.is_some()
    })
}

/// The design `solids` (the document of exact solids) with the import features of the
/// components `of` alone, each placed as in the design and with the very STEP text: no
/// history is in it, so its bodies are the stored solids whatever a history does.
fn solids_document(solids: &Value, of: &BTreeSet<u64>) -> Value {
    let features = solids["features"].as_array().into_iter().flatten();
    let theirs = features.filter(|f| f["type"] == "import" && f["component"].as_u64().is_some_and(|c| of.contains(&c))).cloned().collect();
    let rest = solids.as_object().into_iter().flatten().filter(|(key, _)| *key != "features").map(|(key, value)| (key.clone(), value.clone()));
    let mut out: serde_json::Map<String, Value> = rest.collect();
    out.insert("features".into(), theirs);
    Value::Object(out)
}

/// The stored solids of the `component` of the design `solids` alone, in its own space as
/// [`alone_document`] has its history.
fn stored_document(name: &str, solids: &Value, component: u64) -> Value {
    let mut json = alone_document(name, &History::default());
    let own = json["components"][0]["id"].clone();
    let first = highest(&json) + 1;
    let theirs = solids["features"].as_array().into_iter().flatten().filter(|f| f["type"] == "import" && f["component"].as_u64() == Some(component));
    json["features"] = theirs.zip(first..).map(|(f, id)| {
        let mut f = f.clone();
        (f["component"], f["id"]) = (own.clone(), json!(id));
        f
    }).collect();
    json
}

/// Stored solids SolidCraft measured a second time: of which components, and the bodies.
#[derive(Default)]
struct Again {
    of: BTreeSet<u64>,
    bodies: Vec<Value>,
}

/// Whether the bodies `got` of the opened design, which hold every body of the histories
/// (`built`), are those and the solids of the other components (`stored`, of the components
/// `holding`), each where the design has it and nothing else. `more`: the design holds
/// bodies that were not measured alone, so bodies may be left.
///
/// SolidCraft heals an imported solid beside what is asked, so the check can have measured a
/// solid as written that the design holds healed, its area another by more than the limit
/// (docs/WORKING-NOTES.md). The solids of the components with a body not found are therefore
/// measured again (`look`: without any history, a component once in an import), and a body
/// that is not the one stands when it is the other, by the same limits, the area alone
/// another than before.
fn others_stand(got: &[Value], built: &[Placed], stored: &[Placed], holding: &[u64], more: bool, look: &mut dyn FnMut(&BTreeSet<u64>) -> Option<Vec<Value>>, again: &mut Again) -> bool {
    let Unplaced { astray, missing, left } = unplaced(built, stored, got);
    // a body more or fewer is no matter of the measure
    let whole = more || left.len() == missing.len();
    if whole && !missing.is_empty() {
        let of: BTreeSet<u64> = astray.iter().filter_map(|k| holding.get(k.checked_sub(built.len())?).copied()).filter(|c| !again.of.contains(c)).collect();
        if !of.is_empty() {
            again.bodies.extend(look(&of).unwrap_or_default());
            again.of.extend(of);
        }
    }
    whole && as_measured_again(&missing, &left, &again.bodies)
}

/// Whether the feature names an edge, a face or a body. An edge or a face is a point, and
/// SolidCraft finds it among the bodies of every component, each in its own space: in the
/// design it may be on a body of another component that stands at the same numbers.
fn names_geometry(f: &Feature) -> bool {
    match f {
        Feature::Sketch { .. } | Feature::Revolve { .. } | Feature::Sweep { .. } | Feature::Pipe { .. } | Feature::Sheet { .. } | Feature::Loft { .. } | Feature::Surface { .. } | Feature::Base { .. } | Feature::Primitive { .. } => false,
        Feature::Extrude { from, face, .. } => from.is_some() || *face,
        _ => true,
    }
}

/// A component of [`history`] with what was decided for it.
struct Decided {
    component: u64,
    about: Value,
    /// Its history, while the component is to hold it.
    history: Option<History>,
    /// What SolidCraft built of the history alone; `None`: it was not asked or did not answer.
    built: Option<Vec<Value>>,
    /// Its solids in the design as SolidCraft measured each alone; `None`: not every one.
    stored: Option<Vec<Value>>,
    placements: Vec<([[f64; 3]; 3], [f64; 3])>,
    /// The import features of its bodies that the timeline joined into another and the
    /// history rightly does not build; empty when it builds every stored body.
    without: Vec<u64>,
    /// Those are all it has: its history ends without a solid, for its one body was moved into
    /// another component. It is held when that one's history, with the same features, is.
    emptied: bool,
    /// Its cuts that removed nothing, as "NAME: remark".
    idle: Vec<String>,
    /// Whether it stands with a base feature whose solid needs repair ([`no_sounder`]).
    repair: bool,
}

/// The outcome of a component of a design that stores no history.
pub(crate) const NONE: &str = "no-history";

/// Whether the outcome is of a component that has no history to hold: of base features only,
/// or of a design that stores none. Counted apart, never as solids in place of a history.
fn apart(outcome: &Value) -> bool {
    outcome == "base" || outcome == NONE
}

impl Decided {
    fn refuse(&mut self, checked: bool, code: &str, what: &str, message: String, keep: bool) {
        self.about["checked"] = json!(checked);
        self.about["reason"] = json!(code);
        self.about["what"] = json!(what);
        self.about["message"] = json!(message);
        if !keep {
            self.history = None;
        }
        // not proved after all: the component's solids all stay
        if !std::mem::take(&mut self.without).is_empty() {
            self.about["stored"] = json!(self.stored.as_ref().map_or(0, Vec::len));
            self.about["used_up"] = json!(0);
        }
        self.about["outcome"] = json!(if self.history.is_some() { "history" } else { "solids" });
    }
}

/// Takes the history from each component that ends without a solid ([`Decided::emptied`]) and is
/// not proved: a history without a solid is compared with nothing, so only a component whose
/// history holds the same features (`lenders`: by component, those its features are from) and
/// gives what the file stores shows that they are right.
fn refuse_unproved(all: &mut [Decided], lenders: &BTreeMap<u64, Vec<u64>>, keep: bool) {
    let holds = |d: &&Decided| d.history.is_some() && d.about["reason"].is_null() && !d.emptied;
    let proved: BTreeSet<u64> = all.iter().filter(holds).filter_map(|d| lenders.get(&d.component)).flatten().copied().collect();
    for d in all.iter_mut().filter(|d| d.emptied && d.about["reason"].is_null() && !proved.contains(&d.component)) {
        d.refuse(true, "history-differs", "body count", "the history gives no solid, and no component that holds a body moved out of it shows that its features give what the file stores".into(), keep);
    }
}

/// Decides for one component whether it holds `candidate.history`: when that was read, all
/// its stored bodies are in the design and measured, and the history alone, opened by
/// `host`, gives exactly those bodies, or exactly those that the timeline did not join into
/// another body (all of those; when that leaves none, [`Decided::emptied`];
/// docs/fusion/MAPPING.md "Bodies of a join or cut").
///
/// A history that gives other solids, or a face of which SolidCraft draws no outline, is asked
/// once more with the faces its extrudes take drawn as they were picked
/// ([`History::with_picked_faces`]): the body's face can have changed since. One that gives
/// other solids is asked before that with the tangent chains off that the file marks with 0.
/// One refused, or that gives other solids, is asked with the edge sets of its fillets in the
/// file's order; one that gives other solids then with the hollow edges of sets of one radius
/// first ([`hollow_first`]), then, one refused too when that changes what comes before the refusal ([`chains_before`]), with every tangent chain off ([`History::picked_alone`]), then with the edges its picked faces have in the body as built
/// ([`bordered_as_built`]). Before these ways, one refused or that gives other solids is asked
/// with the solids it starts from saying how far their edges are off, when SolidCraft refuses to change one as it is
/// ([`History::with_raised_bases`]), and with its patterns of faces repeating the faces themselves ([`History::faces_repeated`]). One that gives other solids and has cuts through all that remove nothing is
/// asked first with these cuts to the other side ([`History::cuts_turned`]), one with a loft between a circle and an outline of several
/// pieces with the two paired as Fusion pairs them ([`History::lofts_paired`]). Last, one refused or
/// that gives other solids is asked with the new pieces of its Splits named in another order
/// ([`History::pieces_renamed`]).
///
/// Before all of them, one that gives other solids, or a refused chamfer, is asked with the sizes
/// of its chamfers on the faces SolidCraft takes first in the body as built
/// ([`first_faces_as_built`]), and goes on as that history.
///
/// One that fails in all these ways goes through them again with its chamfers' other corner
/// ([`History::corners_mitred`], [`History::corners_cut`]), when SolidCraft's answer to it is
/// another so.
///
/// `solids`: the design's document of exact solids, for a history with a base feature whose
/// solid needs repair.
fn decide(candidate: import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>, keep: bool) -> Decided {
    let mut candidate = candidate;
    candidate.history = candidate.history.and_then(|h| pieces_told(&candidate.name, h, host));
    let ways = candidate.history.as_ref().map_or([None, None], |h| [h.corners_mitred(None), h.corners_cut()]);
    let others: Vec<import::Candidate> = ways.into_iter().flatten().map(|h| import::Candidate { history: Ok(h), ..candidate.clone() }).collect();
    // what SolidCraft refuses up to the first of them has nothing to do with a corner before it
    let mut up_to_first = Vec::new();
    if let Ok(h) = &candidate.history {
        for f in h.written(1, 1) {
            let name = f["name"].as_str().unwrap_or_default().to_string();
            let cornered = h.flat_corners.contains(&name) || h.untold_corners.contains(&name);
            up_to_first.push(name);
            if cornered {
                break;
            }
        }
    }
    let names = |message: &Value, name: &str| message.as_str().is_some_and(|m| m.contains(&format!("({name}: ")) || m.contains(&format!("({name} edge ")));
    let mut out = decide_with_its_corners(candidate, solids, host, keep);
    for other in others {
        let refused = out.about["reason"] == "history-rebuild";
        if out.about["reason"] != "history-differs" && (!refused || up_to_first.iter().any(|name| names(&out.about["message"], name))) {
            break;
        }
        let as_read = decide_as_read(other.clone(), solids, host, false);
        if as_read.about["reason"].is_null() {
            return as_read;
        }
        if as_read.about["message"] == out.about["message"] && as_read.built == out.built {
            continue;
        }
        let second = decide_with_its_corners(other, solids, host, keep);
        // of two that fail the one SolidCraft builds is the one to report, and to keep
        if second.about["reason"].is_null() || (out.about["reason"] == "history-rebuild" && second.about["reason"] == "history-differs") {
            out = second;
        }
    }
    out
}

/// [`decide`] for the corners the history's chamfers have.
fn decide_with_its_corners(candidate: import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>, keep: bool) -> Decided {
    let drawn = candidate.history.as_ref().ok().and_then(History::with_picked_faces);
    let unchained = candidate.history.as_ref().ok().and_then(History::without_chains).map(|mut h| {
        h.tell_turns();
        import::Candidate { history: Ok(h), ..candidate.clone() }
    });
    let filed = candidate.history.as_ref().ok().and_then(History::sets_as_filed).map(|h| import::Candidate { history: Ok(h), ..candidate.clone() });
    let rounded = candidate.history.as_ref().is_ok_and(|h| !h.one_radius.is_empty()).then(|| candidate.clone());
    let alone = candidate.history.as_ref().ok().and_then(History::picked_alone).map(|mut h| {
        h.tell_turns();
        import::Candidate { history: Ok(h), ..candidate.clone() }
    });
    let faced = candidate.history.as_ref().ok().and_then(History::faces_repeated).map(|h| import::Candidate { history: Ok(h), ..candidate.clone() });
    let bordered = candidate.history.as_ref().is_ok_and(|h| !h.bordered.is_empty()).then(|| candidate.clone());
    let again = drawn.map(|h| import::Candidate { history: Ok(h), ..candidate.clone() });
    let renamed = candidate.history.as_ref().is_ok_and(|h| h.pieces_renamed().next().is_some()).then(|| candidate.clone());
    let doubled = candidate.history.as_ref().is_ok_and(|h| !h.doubled().is_empty()).then(|| candidate.clone());
    let paired = candidate.history.as_ref().ok().and_then(History::lofts_paired).map(|h| import::Candidate { history: Ok(h), ..candidate.clone() });
    let turnable = candidate.history.as_ref().is_ok_and(History::has_one_way_cut).then(|| candidate.clone());
    let raised = candidate.history.as_ref().ok().and_then(History::with_raised_bases).map(|h| import::Candidate { history: Ok(h), ..candidate.clone() });
    let levelled = candidate.history.as_ref().is_ok_and(|h| !h.level_faces.is_empty()).then(|| candidate.clone());
    let out = decide_as_read(candidate, solids, host, keep);
    if let Some(levelled) = levelled {
        let refused = |h: &History| out.about["reason"] == "history-rebuild" && h.level_faces.keys().any(|n| out.about["message"].as_str().is_some_and(|m| m.contains(&format!("({n}: "))));
        let now = match (&levelled.history, host.as_deref_mut()) {
            (Ok(h), Some(host)) if out.about["reason"] == "history-differs" || refused(h) => first_faces_as_built(&levelled.name, h, host),
            _ => None,
        };
        if let Some(h) = now {
            return decide_with_its_corners(import::Candidate { history: Ok(h), ..levelled }, solids, host, keep);
        }
    }
    // SolidCraft reads the solid a feature changes with gaps it does not cut or join
    if let Some(raised) = raised.filter(|_| out.about["message"].as_str().is_some_and(|m| m.contains(FAILS_ALREADY))) {
        let second = decide_with_its_corners(raised, solids, host, false);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(turnable) = turnable.filter(|_| out.about["reason"] == "history-differs") {
        if let Some(turned) = turnable.history.as_ref().ok().and_then(|h| h.cuts_turned(&out.idle)) {
            let second = decide_a_way(import::Candidate { history: Ok(turned), ..turnable }, solids, host);
            if second.about["outcome"] == "history" {
                return second;
            }
        }
    }
    if let Some(paired) = paired.filter(|_| out.about["reason"] == "history-differs") {
        let second = decide_a_way(paired, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(faced) = faced.filter(|_| out.about["reason"] == "history-differs" || out.about["reason"] == "history-rebuild") {
        let second = decide_a_way(faced, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(unchained) = unchained.filter(|_| out.about["reason"] == "history-differs") {
        let second = decide_a_way(unchained, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(filed) = filed.filter(|_| out.about["reason"] == "history-differs" || out.about["reason"] == "history-rebuild") {
        let second = decide_a_way(filed, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(rounded) = rounded.filter(|_| out.about["reason"] == "history-differs") {
        let ways = match (&rounded.history, host.as_deref_mut()) {
            (Ok(h), Some(host)) => hollow_first(&rounded.name, h, host),
            _ => Vec::new(),
        };
        for h in ways {
            let second = decide_a_way(import::Candidate { history: Ok(h), ..rounded.clone() }, solids, host);
            if second.about["outcome"] == "history" {
                return second;
            }
        }
    }
    let alone = alone.filter(|a| match (&a.history, host.as_deref_mut()) {
        (Ok(h), Some(host)) if out.about["reason"] == "history-rebuild" => chains_before(&a.name, h, &out.about, host),
        _ => out.about["reason"] == "history-differs",
    });
    if let Some(alone) = alone {
        let second = decide_a_way(alone, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(bordered) = bordered.filter(|_| out.about["reason"] == "history-differs") {
        let now = match (&bordered.history, host.as_deref_mut()) {
            (Ok(h), Some(host)) => bordered_as_built(&bordered.name, h, host),
            _ => None,
        };
        if let Some(h) = now {
            let second = decide_a_way(import::Candidate { history: Ok(h), ..bordered }, solids, host);
            if second.about["outcome"] == "history" {
                return second;
            }
        }
    }
    if let Some(again) = again.filter(|_| out.about["reason"] == "history-differs" || no_outline(&out.about)) {
        let second = decide_a_way(again, solids, host);
        if second.about["outcome"] == "history" {
            return second;
        }
    }
    if let Some(renamed) = renamed.filter(|_| out.about["reason"] == "history-differs" || out.about["reason"] == "history-rebuild") {
        for h in renamed.history.as_ref().map(History::pieces_renamed).into_iter().flatten() {
            let second = decide_a_way(import::Candidate { history: Ok(h), ..renamed.clone() }, solids, host);
            if second.about["outcome"] == "history" {
                return second;
            }
        }
    }
    if let Some(doubled) = doubled.filter(|_| out.about["reason"] == "history-differs" || out.about["reason"] == "history-rebuild") {
        if let Some(second) = doubled_drawn(&doubled, solids, host) {
            return second;
        }
    }
    out
}

/// The history `candidate` with the outlines of extrudes drawn whose sketch has a curve twice
/// ([`History::with_drawn_profiles`]), when it gives the stored solids so: of all of them, and
/// then of no more than it takes.
fn doubled_drawn(candidate: &import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>) -> Option<Decided> {
    let h = candidate.history.as_ref().ok()?;
    let mut ask = |extrudes: &[String]| {
        let one = import::Candidate { history: Ok(h.with_drawn_profiles(extrudes)?), ..candidate.clone() };
        Some(decide_a_way(one, solids, host)).filter(|d| d.about["outcome"] == "history")
    };
    let mut drawn = h.doubled();
    let mut best = ask(&drawn)?;
    for extrude in h.doubled() {
        let fewer: Vec<String> = drawn.iter().filter(|e| **e != extrude).cloned().collect();
        if let Some(d) = ask(&fewer) {
            (best, drawn) = (d, fewer);
        }
    }
    Some(best)
}

/// Whether SolidCraft refused the history `about` for a linked face it finds no outline of
/// (docs/WORKING-NOTES.md "An extrude of a face"): the command line's design does not open
/// for the extrude, the plugin's opens with the failure on the sketch of the face.
fn no_outline(about: &Value) -> bool {
    about["reason"] == "history-rebuild" && about["message"].as_str().is_some_and(|m| m.contains(" (face) has no closed profiles") || m.contains(" (face) of the history (projected face"))
}

/// What the history `h` does not carry over, as its report names it.
fn losses(h: &History) -> Value {
    h.losses.iter().map(|l| json!({ "code": l.code, "count": l.count, "message": l.message })).collect()
}

/// [`decide`] for the history as it stands.
fn decide_as_read(candidate: import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>, keep: bool) -> Decided {
    decide_as_told(candidate, solids, host, keep, true)
}

/// [`decide_as_read`] for a way whose answer counts only when it gives the stored solids: of a
/// refused one the first refusal is said alone.
fn decide_a_way(candidate: import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>) -> Decided {
    decide_as_told(candidate, solids, host, false, false)
}

/// [`decide_as_read`]; `all`: of a refused history every refusal is said.
fn decide_as_told(candidate: import::Candidate, solids: &Value, host: &mut Option<&mut dyn Host>, keep: bool, all: bool) -> Decided {
    let import::Candidate { component, design, name, history, left_out, stored, joined, placements, .. } = candidate;
    let mut out = Decided {
        component,
        about: json!({ "name": name, "component": component, "outcome": "solids", "checked": false }),
        history: None,
        built: None,
        stored: stored.clone(),
        placements,
        without: Vec::new(),
        emptied: false,
        idle: Vec::new(),
        repair: false,
    };
    let h = match history {
        Ok(h) => h,
        Err(r) => {
            out.refuse(false, r.code, &r.what, r.message, false);
            // bodies without history, bodies of Forms or of a PCB layer: the solids are all there is to import
            if crate::history::nothing_to_rebuild(r.code) {
                out.about["outcome"] = json!("base");
            }
            // a design that stores no history: nothing to import, and nothing refused
            if r.code == crate::history::NO_HISTORY {
                out.about["outcome"] = json!(NONE);
                out.about["design"] = json!(design);
            }
            return out;
        }
    };
    if left_out {
        out.refuse(false, "solids-left-out", "", "stored solids of the component are not carried over: there is nothing to check the history against".into(), false);
        return out;
    }
    let Some(want) = stored else {
        out.refuse(false, "solids-not-checked", "", "SolidCraft did not measure the stored solids: there is nothing to check the history against".into(), false);
        return out;
    };
    if want.is_empty() {
        out.refuse(false, "no-solid", "", "the component stores no solid body: there is nothing to check the history against".into(), false);
        return out;
    }
    let extrudes = h.features.iter().filter(|f| matches!(f, Feature::Extrude { .. })).count();
    let revolves = h.features.iter().filter(|f| matches!(f, Feature::Revolve { .. } | Feature::Surface { sheet: crate::history::Sheet::Revolve { .. }, .. })).count();
    let sweeps = h.features.iter().filter(|f| matches!(f, Feature::Sweep { .. })).count();
    let pipes = h.features.iter().filter(|f| matches!(f, Feature::Pipe { .. })).count();
    let lofts = h.features.iter().filter(|f| matches!(f, Feature::Loft { .. })).count();
    let primitives = h.features.iter().filter(|f| matches!(f, Feature::Primitive { .. })).count();
    let fillets = h.features.iter().filter(|f| matches!(f, Feature::Fillet { .. })).count();
    let chamfers = h.features.iter().filter(|f| matches!(f, Feature::Chamfer { .. })).count();
    let holes = h.features.iter().filter(|f| matches!(f, Feature::Hole { .. })).count();
    let combines = h.features.iter().filter(|f| matches!(f, Feature::Combine { .. })).count();
    let thickens = h.features.iter().filter(|f| matches!(f, Feature::Thicken { .. })).count();
    let patches = h.features.iter().filter(|f| matches!(f, Feature::Patch { .. })).count();
    let stitches = h.features.iter().filter(|f| matches!(f, Feature::Stitch { .. })).count();
    for (key, value) in [("patches", patches), ("stitches", stitches), ("thickens", thickens), ("features", h.features.len()), ("sketches", h.sketches()), ("extrudes", extrudes), ("revolves", revolves), ("sweeps", sweeps), ("pipes", pipes), ("lofts", lofts), ("primitives", primitives), ("fillets", fillets), ("chamfers", chamfers), ("holes", holes), ("combines", combines), ("params", h.params.len())] {
        out.about[key] = json!(value);
    }
    let [surfaces, _] = h.surfaces();
    out.about["surfaces"] = json!(surfaces);
    out.about["surfaces_placed"] = json!(surfaces * out.placements.len());
    out.about["loss"] = losses(&h);
    out.about["left_out"] = h.neutral.iter().map(|(kind, n)| json!({ "kind": kind, "count": n })).collect();
    out.about["stored"] = json!(want.len());
    let mut document = alone_document(&name, &h);
    let values = h.values.clone();
    out.history = Some(h);
    let Some(host) = host.as_mut() else {
        out.refuse(false, "history-not-checked", "", "SolidCraft could not be asked whether the history gives the stored solids".into(), keep);
        return out;
    };
    let first = [up_to_a_moved_face(&document), up_to_a_second_coil(&document)].into_iter().flatten().map(|first| asked(&mut **host, &first)).find(|reply| {
        // refused there, and not for a moved face to be looked for on the other piece
        let why = refusals(reply);
        out.history.as_ref().is_some_and(|h| !why.is_empty() && names_a_feature(h, &why) && on_the_other_piece(h, &why).is_none())
    });
    // the faces missed on one piece of a body are looked for together: every refusal counts
    let moves = out.history.as_ref().is_some_and(|h| h.features.iter().any(|f| matches!(f, Feature::MoveFace { .. })));
    let steps = first.is_none() && !moves;
    let mut reply = first.unwrap_or_else(|| if steps { asked_to_a_refusal(&mut **host, &document) } else { asked(&mut **host, &document) });
    if let Some(other) = out.history.as_ref().and_then(|h| on_the_other_piece(h, &refusals(&reply))) {
        document = alone_document(&name, &other);
        let again = asked(&mut **host, &document);
        if again.as_ref().is_ok_and(|a| not_built(a, &values, usize::MAX).is_none()) {
            (reply, out.history) = (again, Some(other));
        }
    }
    if let Some((other, again)) = out.history.as_ref().and_then(|h| asked_another_way(&name, h, &refusals(&reply), &mut **host)) {
        out.about["loss"] = losses(&other);
        (reply, out.history) = (Ok(again), Some(other));
    } else if all && steps && reply.as_ref().is_err_and(|why| !of_the_last_feature(&document, why)) {
        // it is reported as it stands: with everything SolidCraft refuses of it
        reply = asked(&mut **host, &document);
    }
    let reply = match reply {
        Ok(reply) => reply,
        Err(why) => {
            // the command line's answer to a design with a feature SolidCraft refuses: its
            // name and the reason, where the plugin's timeline says it of the feature
            if out.history.as_ref().is_some_and(|h| names_a_feature(h, &why)) {
                out.refuse(true, "history-rebuild", "", format!("SolidCraft does not build the history ({why})"), keep);
            } else {
                out.refuse(false, "history-not-checked", "", format!("SolidCraft did not open the history ({why})"), keep);
            }
            return out;
        }
    };
    if let Some((code, why)) = not_built(&reply, &values, usize::MAX) {
        out.refuse(true, code, "", why, keep);
        return out;
    }
    let (built, surfaces) = solids_apart(&reply);
    let held = out.history.as_ref().map_or([0; 2], History::surfaces);
    if !same_surfaces(held, surfaces) {
        let said = |[n, faces]: [usize; 2]| format!("{} of {}", counted(n as u64, "surface body"), counted(faces as u64, "face"));
        out.refuse(true, "history-differs", "surface bodies", format!("the history gives {}, and it holds {} of the file", said(surfaces), said(held)), keep);
        return out;
    }
    let mut same = compared(&want.iter().collect::<Vec<&Value>>(), &built);
    if same.is_err() && !joined.is_empty() {
        let rest: Vec<&Value> = want.iter().enumerate().filter(|(k, _)| !joined.iter().any(|j| j.1.contains(k))).map(|(_, b)| b).collect();
        let left = compared(&rest, &built);
        if left.is_ok() {
            same = left;
            out.emptied = rest.is_empty();
            out.about["stored"] = json!(rest.len());
            out.about["used_up"] = json!(joined.len());
            out.without = joined.iter().map(|j| j.0).collect();
        }
    }
    // a base feature's solid that needs repair: the history stands with it when its bodies
    // need none, or are stored solids of which SolidCraft says it too
    let need = in_need(&reply, usize::MAX);
    if let (false, true) = (need.is_empty(), same.is_ok()) {
        let needy = needing(&reply).unwrap_or_else(|| built.clone());
        let mut stands = || {
            let alike = |stored: &[Value]| no_sounder(&needy, &want, stored);
            alike(&needing_in_time(&stored_document(&name, solids, component), &mut **host, alike))
        };
        if !needy.is_empty() && !stands() {
            out.refuse(true, "history-rebuild", "", repair_refused(&need[0].1), keep);
            return out;
        }
        out.repair = true;
        if let Some(loss) = out.about["loss"].as_array_mut() {
            loss.push(repair_loss(&need));
        }
    }
    let thin = thin_faces(&reply);
    if let (false, Some(loss)) = (thin.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "faces-of-no-width", "count": thin.len(),
                          "message": format!("SolidCraft leaves faces of no width out of the solids of base features and closes the solids without them; the history gives the solids the file stores ({})", thin.join(", ")) }));
    }
    let idle = noted(&reply, removes_nothing);
    if let (false, Some(loss)) = (idle.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "cuts-without-effect", "count": idle.len(),
                          "message": format!("cuts, holes or cut copies meet no material, in the file as here: they stand in the history, and SolidCraft marks them with a warning ({})", idle.join(", ")) }));
    }
    out.idle = idle;
    let apart = noted(&reply, pieces_apart);
    if let (false, Some(loss)) = (apart.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "joined-later", "count": apart.len(),
                          "message": format!("joins have a piece that touches the body only by a later feature, in the file as here: SolidCraft marks them with a warning ({})", apart.join(", ")) }));
    }
    let hollow = noted(&reply, hollows);
    if let (false, Some(loss)) = (hollow.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "closed-cavities", "count": hollow.len(),
                          "message": format!("cuts leave a closed cavity inside a body, in the file as here: SolidCraft marks them with a warning ({})", hollow.join(", ")) }));
    }
    let whole = noted(&reply, takes_whole);
    if let (false, Some(loss)) = (whole.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "bodies-cut-away", "count": whole.len(),
                          "message": format!("cuts take whole bodies away, in the file as here: SolidCraft marks them with a warning ({})", whole.join(", ")) }));
    }
    let early = noted(&reply, closes_early);
    if let (false, Some(loss)) = (early.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "taper-closes-early", "count": early.len(),
                          "message": format!("tapered extrudes end where their taper closes the profile, before the distance asked for, in the file as here: SolidCraft marks them with a warning ({})", early.join(", ")) }));
    }
    let more = noted(&reply, closes_the_rest);
    if let (false, Some(loss)) = (more.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "pattern-faces-more", "count": more.len(),
                          "message": format!("patterns of faces repeat faces beside the ones the file picks, those that close the same pocket or boss: SolidCraft marks them with a warning ({})", more.join(", ")) }));
    }
    let sharp = noted(&reply, chain_left_sharp);
    if let (false, Some(loss)) = (sharp.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "chain-left-sharp", "count": sharp.len(),
                          "message": format!("fillets or chamfers without their tangent chain leave the edges sharp that the picked ones run on into, as in the file: SolidCraft marks the features with a warning ({})", sharp.join(", ")) }));
    }
    let smooth = noted(&reply, smooth_already);
    if let (false, Some(loss)) = (smooth.is_empty(), out.about["loss"].as_array_mut()) {
        loss.push(json!({ "code": "smooth-edges-skipped", "count": smooth.len(),
                          "message": format!("fillets or chamfers name edges whose faces already meet smoothly: SolidCraft skips these edges and marks the features with a warning ({})", smooth.join(", ")) }));
    }
    out.about["built"] = json!(built.len());
    out.built = Some(built);
    out.about["checked"] = json!(true);
    out.about["outcome"] = json!("history");
    match same {
        Ok(near) if near.is_empty() => {}
        Ok(near) => {
            out.about["within_tolerance"] = json!(near.len());
            out.about["tolerance_mm"] = json!(near.iter().map(|b| tolerance(b).mm).fold(0.0, f64::max));
        }
        Err(differ) => {
            let what = differ.join(", ");
            out.refuse(true, "history-differs", &what, format!("the history does not give the solids the file stores: {what} not the same"), keep);
        }
    }
    out
}

/// The components of `all` with a base feature of which SolidCraft says in the design with the
/// histories (`reply`) that its solid needs repair, and did not say it of the history alone, by
/// the same rule: those that stand are told so in their report, the others are given back, each
/// with why its history gives way.
fn repairs_in_design(all: &mut [Decided], reply: &Value, solids: &Value, host: &mut dyn Host) -> Vec<(usize, String)> {
    let (mut unsound, mut from) = (Vec::new(), 0);
    let need = in_need(reply, usize::MAX);
    for (k, d) in all.iter_mut().enumerate() {
        let end = from + d.history.as_ref().map_or(0, History::count);
        let own: Vec<(usize, String)> = need.iter().filter(|(at, _)| (from..end).contains(at)).cloned().collect();
        from = end;
        if own.is_empty() || d.repair {
            continue;
        }
        // the placed bodies in need, as the history alone has them: by volume and area
        let there = needing(reply);
        let alike = |a: &Value, b: &Value| ["volume_mm3", "area_mm2"].iter().all(|n| matches!((a[n].as_f64(), b[n].as_f64()), (Some(a), Some(b)) if (a - b).abs() <= REL * a.abs().max(1.0)));
        let built = d.built.iter().flatten();
        let of = |b: &Value| {
            let mut b = b.clone();
            if let Some(there) = &there {
                b["repair"] = there.iter().find(|n| alike(&b, n))?["repair"].clone();
            }
            Some(b)
        };
        let needy: Vec<Value> = built.filter_map(of).collect();
        let mut stands = || {
            let document = stored_document(d.about["name"].as_str().unwrap_or_default(), solids, d.component);
            let alike = |stored: &[Value]| no_sounder(&needy, d.stored.as_deref().unwrap_or_default(), stored);
            alike(&needing_in_time(&document, host, alike))
        };
        if !needy.is_empty() && !stands() {
            unsound.push((k, repair_refused(&own[0].1)));
            continue;
        }
        d.repair = true;
        if let Some(loss) = d.about["loss"].as_array_mut() {
            loss.push(repair_loss(&own));
        }
    }
    unsound
}

/// Decides, component by component, whether the design holds feature histories: a
/// component with solid bodies holds its history when [`decide`] says so (`histories`: the
/// components of the design `solids`, its document of exact solids), the others keep their
/// exact solids. The design with the histories, as it is handed over, is then opened once
/// more: each built body must stand where the file places its component and each solid of
/// the other components must be as it was measured alone, or every component keeps its
/// solids. Solids of the other components that are too many to open again for nothing
/// ([`alone_in_place`]) are left out of that opening; too many and histories that may meet
/// them: left out until the histories stand among themselves, then the design whole.
/// `keep` (the option `content` = `history`): a history that was read is given although it
/// differs or is not checked.
pub fn history(histories: Vec<import::Candidate>, solids: &Value, host: Option<&mut dyn Host>, keep: bool) -> Historied {
    history_within(histories, solids, host, keep, &Batch::DESIGN)
}

/// [`history`] with `most` as what one staged design holds.
fn history_within(histories: Vec<import::Candidate>, solids: &Value, mut host: Option<&mut dyn Host>, keep: bool, most: &Batch) -> Historied {
    let no = |code: &str, what: &str, message: String| Historied {
        report: json!({ "outcome": "solids", "checked": false, "reason": code, "what": what, "message": message,
                        "components": [], "components_history": 0, "components_solids": 0 }),
        document: None,
        left_out: BTreeSet::new(),
    };
    // the design's own refusal, for a design without a solid body
    let own = histories.first().and_then(|c| c.history.as_ref().err().cloned());
    let read = !histories.is_empty();
    // components without a solid body hold no history; their timelines are named
    let mut idle: Vec<String> = Vec::new();
    let mut all: Vec<Decided> = Vec::new();
    let alone = histories.len() == 1;
    let mut lenders: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    // the user parameters the histories came with: one that gives way takes its own along
    let users: BTreeSet<String> = histories.iter().filter_map(|c| c.history.as_ref().ok()).flat_map(|h| h.users.iter().cloned()).collect();
    for mut candidate in histories {
        if alone {
            if let Ok(h) = &mut candidate.history {
                h.alone();
            }
        }
        if candidate.bodies == 0 && !candidate.left_out {
            if !matches!(&candidate.history, Err(r) if r.code == "no-features" || r.code == crate::history::NO_HISTORY) {
                idle.push(candidate.name);
            }
            continue;
        }
        lenders.insert(candidate.component, std::mem::take(&mut candidate.lenders));
        all.push(decide(candidate, solids, &mut host, keep));
    }
    refuse_unproved(&mut all, &lenders, keep);
    if all.is_empty() {
        return match (own, read) {
            (Some(r), _) => no(r.code, &r.what, r.message),
            (None, true) => no("no-solid", "", "the design stores no solid body: there is nothing to check the history against".into()),
            (None, false) => no("history-not-read", "", "the design's history was not read".into()),
        };
    }
    // one list of parameters for the design: a name a component before has is told apart
    let (mut taken, mut bodies, mut rules) = (BTreeSet::new(), BTreeSet::new(), Vec::new());
    for d in &mut all {
        if let Some(h) = &mut d.history {
            let before = h.losses.len();
            h.distinct(&mut taken);
            h.distinct_bodies(&mut bodies);
            h.distinct_rules(&mut rules);
            for l in &h.losses[before..] {
                if let Some(loss) = d.about["loss"].as_array_mut() {
                    loss.push(json!({ "code": l.code, "count": l.count, "message": l.message }));
                }
            }
        }
    }
    fn kept(all: &[Decided]) -> Vec<(u64, &History)> {
        all.iter().filter_map(|d| Some((d.component, d.history.as_ref()?))).collect()
    }
    let write = |all: &[Decided], others: bool| {
        let kept = kept(all);
        match kept.is_empty() {
            true => None,
            false => history_document(solids, &kept, others),
        }
    };
    // the design as it will be, with the solids of the other components: every built body
    // where its component is placed, and every solid as it was measured alone
    let mut whole: Option<(bool, &'static str, &str, String)> = None;
    // a feature SolidCraft builds alone and not in the design costs its own component the
    // history, not the others: the design is asked again without it
    let mut again: Vec<(Vec<usize>, &'static str, &'static str, String)> = Vec::new();
    // the histories stood among themselves, without the many solids of the other
    // components: from then on the design is opened whole
    let mut among = false;
    // the components written before the others once, because their bodies were not as built
    // alone behind them; and the order of the report
    let mut moved: BTreeSet<u64> = BTreeSet::new();
    // those to write before the others in the next opening
    let mut front: Vec<u64> = Vec::new();
    // the solids of other components measured once more ([`others_stand`]), and whose they are
    let mut again_as = Again::default();
    let mut measured_again: Vec<Value> = Vec::new();
    let order: Vec<u64> = all.iter().map(|d| d.component).collect();
    // a cut that tapers behind a sheet of another component is taken for one of that sheet
    all.sort_by_key(|d| d.history.as_ref().is_some_and(History::has_sheet));
    loop {
        for (these, code, what, why) in std::mem::take(&mut again) {
            for k in these {
                all[k].refuse(true, code, what, why.clone(), false);
            }
        }
        refuse_unproved(&mut all, &lenders, keep);
        if !front.is_empty() {
            all.sort_by_key(|d| front.iter().rev().position(|c| *c == d.component).unwrap_or(front.len()));
            front.clear();
        }
        let asked = all.iter().any(|d| d.history.is_some()) && all.iter().all(|d| d.history.is_none() || d.built.is_some());
        let (true, Some(host)) = (asked, host.as_mut()) else { break };
        // many solids of other components are not opened each time a history gives way:
        // which histories give way is found among the histories alone, in all the components
        // and places (the solids come behind them and take no pick), and the design as it
        // is handed over is opened once they stand, unless they can meet nothing
        let last = alone_in_place(solids, &kept(&all), most);
        let others = !(last || (!among && many_others(solids, &kept(&all), most)));
        let finds = |d: &Decided| d.history.as_ref().is_some_and(|h| h.features.iter().any(names_geometry));
        match write(&all, others) {
            None => whole = Some((false, "history-not-written", "", "the design's history could not be written".into())),
            Some(document) => match host.look(&mut |out| serde_json::to_writer(out, &document).map_err(std::io::Error::other)) {
                Err(why) => {
                    // it opened each history alone: the feature the refusal names ("Thread1
                    // (size): no face at ...") costs the last component with one of that name
                    // its history, not all of them theirs
                    let names = |d: &Decided| d.history.as_ref().is_some_and(|h| names_a_feature(h, &why));
                    let kept = all.iter().filter(|d| d.history.is_some()).count();
                    match all.iter().rposition(names) {
                        // what it finds by a point can lie on a body built before it: it is
                        // written first and asked again, once, as one that is not as built
                        Some(k) if !keep && kept > 1 && finds(&all[k]) && moved.insert(all[k].component) => {
                            front = vec![all[k].component];
                            continue;
                        }
                        Some(k) if !keep && kept > 1 => again = vec![(vec![k], "history-rebuild", "", format!("SolidCraft does not open the history in the design ({why})"))],
                        _ => whole = Some((false, "history-not-checked", "", format!("SolidCraft did not open the design with its histories ({why})"))),
                    }
                }
                Ok(reply) => {
                    // SolidCraft can say here of a base feature that it needs repair and not of
                    // the history alone (docs/WORKING-NOTES.md "Reading our STEP")
                    let unsound = repairs_in_design(&mut all, &reply, solids, *host);
                    if let Some((_, why)) = unsound.first() {
                        if keep || unsound.len() == all.iter().filter(|d| d.history.is_some()).count() {
                            whole = Some((true, "history-rebuild", "", why.clone()));
                            break;
                        }
                        again = unsound.into_iter().map(|(k, why)| (vec![k], "history-rebuild", "", why)).collect();
                        continue;
                    }
                    let values: Vec<(String, f64)> = all.iter().filter_map(|d| d.history.as_ref()).flat_map(|h| h.values.iter().cloned()).collect();
                    let built: Vec<Placed> = all.iter().filter(|d| d.history.is_some()).filter_map(|d| Some((d.built.as_deref()?, d.placements.as_slice()))).collect();
                    let rest = || all.iter().filter(|d| others && d.history.is_none());
                    let stored: Vec<Placed> = rest().filter_map(|d| Some((d.stored.as_deref()?, d.placements.as_slice()))).collect();
                    let holding: Vec<u64> = rest().filter(|d| d.stored.is_some()).map(|d| d.component).collect();
                    let more = rest().any(|d| d.stored.is_none());
                    let (bodies, surfaces) = solids_apart(&reply);
                    let held = all.iter().filter_map(|d| Some(d.history.as_ref()?.surfaces().map(|n| n * d.placements.len()))).fold([0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
                    let features = all.iter().filter_map(|d| d.history.as_ref()).map(History::count).sum();
                    // the components whose built bodies are not all there: a feature that
                    // finds its edge or face by a point found it on a body of another
                    // component, which is then not as built either
                    let Unplaced { astray, left, .. } = unplaced(&built, &[], &bodies);
                    let holders: Vec<usize> = all.iter().enumerate().filter(|(_, d)| d.history.is_some() && d.built.is_some()).map(|(k, _)| k).collect();
                    let astray: Vec<usize> = astray.into_iter().filter_map(|k| holders.get(k).copied()).collect();
                    let finds = |k: usize| finds(&all[k]);
                    if let Some((code, why)) = not_built(&reply, &values, features) {
                        // the first feature costs its component the history. A base feature's
                        // import takes nothing from the features before it, so what SolidCraft
                        // says of it, it would say again: each of those gives way at once and
                        // not one for each opening
                        let failed = failed_at(&reply, features);
                        let mut owners: Vec<(usize, String)> = Vec::new();
                        // whose feature fails first, when that is no import
                        let mut failing: Option<usize> = None;
                        let mut from = 0;
                        for (k, d) in all.iter().enumerate() {
                            let end = from + d.history.as_ref().map_or(0, History::count);
                            let own = failed.iter().find(|&&(at, import)| (from..end).contains(&at) && (import || at == failed[0].0));
                            if let Some(&(at, import)) = own {
                                if !import {
                                    failing = Some(k);
                                }
                                owners.push((k, feature_not_built(&reply["timeline"][at]).unwrap_or_default()));
                            }
                            from = end;
                        }
                        let kept = all.iter().filter(|d| d.history.is_some()).count();
                        // the plugin's design opens with the failure on the feature, where the
                        // command line's does not open: the component is written first once, too
                        if let Some(k) = failing.filter(|&k| !keep && kept > 1 && finds(k) && moved.insert(all[k].component)) {
                            front = vec![all[k].component];
                            continue;
                        }
                        // an import SolidCraft only warns of leaves its body there: whoever
                        // else is not as built would be moved in front in the next opening
                        let noted = failed.iter().all(|&(at, import)| import && reply["timeline"][at]["error"].as_str().is_none_or(str::is_empty));
                        let astray: Vec<usize> = astray.into_iter().filter(|k| noted && !owners.iter().any(|(o, _)| o == k)).collect();
                        match owners.is_empty() || keep || kept <= owners.len() {
                            false => {
                                if astray.iter().any(|&k| finds(k)) {
                                    front = astray.iter().map(|&k| all[k].component).filter(|c| moved.insert(*c)).collect();
                                }
                                again = owners.into_iter().map(|(k, why)| (vec![k], code, "", why)).collect();
                            }
                            true => whole = Some((true, code, "", why)),
                        }
                    } else {
                        // of the components not as built, those with a feature that finds its
                        // edge or face by a point give up their history first, then the others
                        // of them; the rest keep theirs, and the design is asked again
                        let finders: Vec<usize> = astray.iter().copied().filter(|&k| finds(k)).collect();
                        let differs = if !astray.is_empty() || (!others && !left.is_empty()) {
                            Some(("placed bodies", "the histories, placed in the design, do not give the bodies where the file has them"))
                        } else if !others_stand(&bodies, &built, &stored, &holding, more, &mut |of| {
                            let document = solids_document(solids, of);
                            measured_again.extend(all.iter().filter(|d| of.contains(&d.component)).map(|d| d.about["name"].clone()));
                            let reply = host.look(&mut |out| serde_json::to_writer(out, &document).map_err(std::io::Error::other)).ok()?;
                            Some(solids_apart(&reply).0)
                        }, &mut again_as) {
                            Some(("bodies of other components", "with the histories in the design, the solids of the other components are not the stored ones"))
                        } else if !same_surfaces(held, surfaces) {
                            Some(("surface bodies", "with the histories in the design, its surface bodies are not those the histories hold"))
                        } else {
                            None
                        };
                        // a thread's face is named by a point, and SolidCraft finds it among the
                        // bodies of every component, each in its own space: the last component
                        // with a thread gives up its history first, not all of them theirs
                        let picks = |d: &Decided| d.history.as_ref().is_some_and(|h| h.features.iter().any(|f| matches!(f, Feature::Offset { .. } | Feature::MoveFace { .. } | Feature::Shell { .. } | Feature::Delete { .. } | Feature::Draft { .. } | Feature::Thread { .. })));
                        let kept = all.iter().filter(|d| d.history.is_some()).count();
                        const BESIDE: &str = "the history, in the design beside the others, does not give the bodies it gives alone, where the file has them";
                        // what a feature finds or repeats can depend on the bodies built before
                        // it: such components are written first, the last of them foremost, and
                        // the design is asked again; each once, then its history gives way
                        let first: Vec<u64> = astray.iter().map(|&k| all[k].component).collect();
                        if !keep && kept > 1 && !finders.is_empty() && first.iter().any(|c| !moved.contains(c)) {
                            front = first.into_iter().filter(|c| moved.insert(*c)).collect();
                            continue;
                        }
                        match (differs, all.iter().rposition(picks)) {
                            (Some((what, _)), _) if !keep && !finders.is_empty() && finders.len() < kept => {
                                again = vec![(finders, "history-differs", what, BESIDE.into())];
                                // SolidCraft built every feature, and who is not as built is
                                // gone: the rest most likely stand, and the next opening is
                                // the whole design, not one more without the solids
                                among = true;
                            }
                            (Some((what, why)), Some(k)) if !keep && kept > 1 => again = vec![(vec![k], "history-differs", what, why.into())],
                            (Some((what, _)), None) if !keep && !astray.is_empty() && astray.len() < kept => again = vec![(astray, "history-differs", what, BESIDE.into())],
                            (Some((what, why)), _) => whole = Some((true, "history-differs", what, why.into())),
                            (None, _) => {}
                        }
                    }
                }
            },
        }
        if again.is_empty() {
            if whole.is_none() && !others && !last {
                among = true;
                continue;
            }
            break;
        }
    }
    if let Some((checked, code, what, message)) = whole {
        // a history kept by the option alone has its own reason already
        for d in all.iter_mut().filter(|d| d.history.is_some() && d.about["reason"].is_null()) {
            d.refuse(checked, code, what, message.clone(), keep);
        }
        if !keep {
            for d in all.iter_mut().filter(|d| !apart(&d.about["outcome"])) {
                d.history = None;
                d.about["outcome"] = json!("solids");
            }
        }
    }
    let document = write(&all, true);
    if document.is_none() {
        for d in all.iter_mut().filter(|d| d.history.is_some()) {
            d.refuse(false, "history-not-written", "", "the design's history could not be written".into(), false);
        }
    }
    all.sort_by_key(|d| order.iter().position(|c| *c == d.component));
    let kept: Vec<&Decided> = all.iter().filter(|d| d.history.is_some()).collect();
    let sum = |key: &str| kept.iter().map(|d| d.about[key].as_u64().unwrap_or(0)).sum::<u64>();
    let mut loss: Vec<Value> = Vec::new();
    for l in kept.iter().flat_map(|d| d.about["loss"].as_array().into_iter().flatten()) {
        match loss.iter_mut().find(|x| x["code"] == l["code"]) {
            Some(x) => x["count"] = json!(x["count"].as_u64().unwrap_or(0) + l["count"].as_u64().unwrap_or(0)),
            None => loss.push(l.clone()),
        }
    }
    let gone: Vec<&str> = users.iter().map(String::as_str).filter(|u| !kept.iter().filter_map(|d| d.history.as_ref()).any(|h| h.users.iter().any(|x| x == u))).collect();
    if !kept.is_empty() && !gone.is_empty() {
        let message = format!("user parameters used by components that stay as their exact solids are not imported ({})", gone.join(", "));
        loss.push(json!({ "code": "parameters-with-history", "count": gone.len(), "message": message }));
    }
    // components of base features only have no history to hold: counted apart
    let base = all.iter().filter(|d| d.about["outcome"] == "base").count();
    let none = all.iter().filter(|d| d.about["outcome"] == NONE).count();
    let mut about = json!({
        "outcome": match kept.len() {
            0 => "solids",
            n if n + base + none == all.len() => "history",
            _ => "partly",
        },
        "checked": match kept.is_empty() {
            true => all.iter().any(|d| d.about["checked"] == true),
            false => kept.iter().all(|d| d.about["checked"] == true),
        },
        "components_history": kept.len(),
        "components_base": base,
        "components_no_history": none,
        "components_solids": all.len() - kept.len() - base - none,
        "features": sum("features"), "sketches": sum("sketches"), "extrudes": sum("extrudes"), "revolves": sum("revolves"), "sweeps": sum("sweeps"), "pipes": sum("pipes"), "lofts": sum("lofts"), "primitives": sum("primitives"), "fillets": sum("fillets"), "chamfers": sum("chamfers"), "holes": sum("holes"), "combines": sum("combines"), "params": sum("params"),
        "thickens": sum("thickens"), "patches": sum("patches"), "stitches": sum("stitches"), "surfaces": sum("surfaces"), "surfaces_placed": sum("surfaces_placed"), "built": sum("built"), "stored": sum("stored"), "used_up": sum("used_up"), "within_tolerance": sum("within_tolerance"),
        "components_within_tolerance": kept.iter().filter(|d| near(&d.about)).count(),
        "tolerance_mm": kept.iter().filter_map(|d| d.about["tolerance_mm"].as_f64()).fold(0.0, f64::max),
        "loss": loss,
        "timelines_without_solid": idle,
    });
    // why it is not all history, checked: a history kept by the option first, then the
    // first component that keeps its solids
    let why = kept.iter().find(|d| !d.about["reason"].is_null()).copied().or(all.iter().find(|d| d.history.is_none() && !apart(&d.about["outcome"]))).or(all.first().filter(|_| kept.is_empty()));
    if let Some(d) = why {
        for key in ["reason", "what", "message"] {
            about[key] = d.about[key].clone();
        }
    }
    if !measured_again.is_empty() {
        about["solids_measured_again"] = json!(measured_again);
    }
    about["components"] = all.iter().map(|d| d.about.clone()).collect();
    let left_out = kept.iter().flat_map(|d| d.without.iter().copied()).collect();
    Historied { report: about, document, left_out }
}

// The host's limits for a loss report: a summary of 240 characters, a message of 1024, a
// subject of 256, a title of 120, 1 MiB in all.
const MAX_SUMMARY: usize = 240;
/// The report item of the components of designs that store no history.
const NO_HISTORY_ITEM: &str = "no-history";
const MAX_MESSAGE: usize = 1024;
/// The most bodies named one by one in `details.bodies_left_out`.
const MOST_BODIES_NAMED: usize = 200;

/// What the report says of the components `of`, whose histories give a stored solid only
/// within its tolerance ([`near`]).
fn within_words(of: &[&Value]) -> String {
    let sum = |key: &str| of.iter().map(|c| c[key].as_u64().unwrap_or(0)).sum::<u64>();
    let t = of.iter().filter_map(|c| c["tolerance_mm"].as_f64()).fold(0.0, f64::max);
    format!(
        "SolidCraft built it and compared body count, volume, area, bounding box and centre of mass: {} of {} equal the history within the stored solid's own tolerance (at most {t:.4} mm), not exactly. The Fusion file stores some of their faces only as approximations, and the history builds the true ones",
        sum("within_tolerance"), counted(sum("stored"), "stored solid"),
    )
}

/// Text the host accepts in a report: printable, at most `max` bytes.
fn plain(text: &str, max: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if clean.len() <= max {
        return clean;
    }
    let mut cut = String::new();
    for c in clean.chars() {
        if cut.len() + c.len_utf8() + '…'.len_utf8() > max {
            break;
        }
        cut.push(c);
    }
    cut.push('…');
    cut
}

/// One line that says what a kind of loss is, and what its count counts.
fn title(code: &str) -> (&'static str, &'static str) {
    match code {
        "structure-unread" | "bodies-not-chosen" | "root-occurrence" => {
            ("Components and occurrences not read", "design")
        }
        "blob-object-unread" | "blob-without-component" => {
            ("Solid blob not assigned to a component", "blob")
        }
        "blob-missing" => ("Solid blob missing from the file", "body"),
        "blob-unnamed" => ("Solid blob that no component names", "blob"),
        "component-unnamed" => ("Component name not read", "component"),
        "occurrence-unread" => ("Occurrence not read", "occurrence"),
        "occurrence-parent-unknown" | "occurrence-no-component" => {
            ("Occurrence without its component", "occurrence")
        }
        "occurrence-unlisted" => ("Occurrence its component does not list", "occurrence"),
        "occurrence-several-components" => {
            ("Occurrence that refers to several components", "occurrence")
        }
        "other-design-unknown" | "other-design-unresolved" => {
            ("Linked design not in the file", "occurrence")
        }
        "other-design-unread" => ("Linked design not read", "occurrence"),
        "occurrence-not-placed" => ("Occurrences not placed", "occurrence"),
        "component-not-placed" => ("Component not placed", "component"),
        "body-not-placed" => ("Bodies of components that are not placed", "body"),
        "occurrence-not-reached" => (
            "Occurrences inside components that are not placed",
            "occurrence",
        ),
        "component-without-body-not-placed" => ("Empty component not placed", "component"),
        "root-occurrence-moved" => ("Transform of the root occurrence not applied", "design"),
        "body-not-read" | "blob-unread" => ("Solid body not carried over", "body"),
        "body-not-in-blob" => ("Listed body missing from its blob", "body"),
        crate::structure::USED_UP => ("Body used up by a Combine or a join", "body"),
        crate::structure::REMOVED_BODY => ("Body removed in the timeline", "body"),
        import::JOINED => ("Body joined into another, may be surplus", "body"),
        "body-no-solid" => ("Surfaces and wires left out", "body"),
        import::INSIDE => ("Faces inside a solid left out", "face"),
        "body-mesh" => ("Mesh bodies left out", "body"),
        import::NOT_CONFIRMED => ("Solid body SolidCraft does not read as written", "body"),
        "design-not-placed" => ("Design of the file that nothing places", "design"),
        "occurrence-not-rigid" => ("Mirrored or scaled occurrence", "occurrence"),
        "joints" => ("Joints not imported", "joint"),
        "sheet-metal-rules" => ("Sheet metal rules not imported, the bodies stay", "body"),
        "occurrence-inside-itself" => ("Occurrence inside itself", "occurrence"),
        design::OVER_PLACEMENTS => ("More placements than SolidCraft walks", "occurrence"),
        _ => ("Not carried over", "case"),
    }
}

/// The title of a loss of the history, what its count counts and its severity.
fn history_title(code: &str) -> (&'static str, &'static str, &'static str) {
    match code {
        "sketch-fixed" => ("Sketches without constraints and dimensions", "sketch", "degraded"),
        "suppressed" => ("Suppressed or rolled-back features left out", "feature", "degraded"),
        "features-of-parent" => ("Features of the component a body was moved out of", "feature", "degraded"),
        "pasted-bodies" => ("Pasted bodies written as solids", "feature", "degraded"),
        "sketches-of-base-features" => ("Sketches of a base feature copied", "sketch", "degraded"),
        "sketches-of-other-components" => ("Sketches of another component copied", "sketch", "degraded"),
        "extrude-of-several-sketches" => ("Extrude of several sketches split", "extrude", "degraded"),
        "thin-outlines-drawn" => ("Outline of a thin extrude drawn", "sketch", "degraded"),
        "extrude-of-faces-and-sketch" => ("Extrude of faces and a sketch split", "extrude", "degraded"),
        "extrude-from-face" => ("Extrude from a face starts at a fixed place", "extrude", "degraded"),
        "extrude-to-body" => ("Extrude to a body given as a length", "extrude", "degraded"),
        "extrude-to-face" => ("Extrude or hole to a face given as a length", "extrude", "degraded"),
        "edges-of-faces" => ("Fillet or chamfer of a face given by its edges", "feature", "degraded"),
        "full-round-fixed" => ("Full round with a fixed radius", "feature", "degraded"),
        "rule-fillet-edges" => ("Rule fillet on fixed edges", "feature", "degraded"),
        "picked-edges-left-sharp" => ("Picked edges Fusion left sharp not named", "edge", "degraded"),
        "chamfer-either-face" => ("Chamfer the same on either face", "feature", "degraded"),
        "chamfer-corner-mitred" => ("Flat corner of a chamfer as SolidCraft's mitre", "feature", "degraded"),
        "chamfer-corner-assumed" => ("Corner of a chamfer not told by the file", "feature", "degraded"),
        "chamfer-face-assumed" => ("Chamfer whose first face is not shown", "feature", "degraded"),
        "faces-cut-again" => ("Pattern or mirror of faces repeats a cut of the same hole", "pattern", "degraded"),
        "faces-repeated" => ("Pattern or mirror of faces repeats the features that made them", "pattern", "degraded"),
        "delete-face-more" => ("Face taken away with a picked one, picked too", "face", "degraded"),
        "hollow-edges-first" => ("Fillet as two features, hollow edges first", "feature", "degraded"),
        "blend-by-edge" => ("Fillet or chamfer as one feature for each edge", "feature", "degraded"),
        "tangent-chain-off" => ("Tangent chain off, its edges named one by one", "feature", "degraded"),
        "tangent-chain-default" => ("Tangent chain by default", "feature", "degraded"),
        "revolve-axis-fixed" => ("Revolve about a line at a fixed place", "revolve", "degraded"),
        "sweep-along-edge" => ("Sweep along an edge of a body as an arc at a fixed place", "sweep", "degraded"),
        "pipe-fixed" => ("Pipe along its whole path, without the parameters of its distances", "pipe", "degraded"),
        "pipe-path-drawn" => ("Path of a pipe in space in a 3D sketch of its own", "pipe", "degraded"),
        "pipe-past-end" => ("Straight piece of a pipe past the end of its path", "pipe", "degraded"),
        "pipe-bore" => ("Tube in a tight bend as a bar and the cut of its bore", "pipe", "degraded"),
        "sweep-as-screw" => ("Sweep with a guide as a coil of its profile", "sweep", "degraded"),
        "sweep-outline-drawn" => ("Sweep on a drawn outline of its profile", "sweep", "degraded"),
        "sweep-fixed" => ("Sweep along its whole path, without its parameters", "sweep", "degraded"),
        "sheet-as-extrude" => ("flat sheet on both sides of its sketch as an extrude", "sheet metal", "degraded"),
        "sheet-k-factor" => ("sheet metal rule without a K factor", "sheet metal", "degraded"),
        "split-sides-assumed" => ("Split whose pieces' order is not shown", "split", "degraded"),
        "split-fixed" => ("Split at a fixed place", "split", "degraded"),
        "primitive-fixed" => ("Box, cylinder or sphere at a fixed place", "box, cylinder or sphere", "degraded"),
        "thread-groove" => ("Modelled thread written as the groove it cuts", "thread", "degraded"),
        "hole-through" => ("Hole through all where its depth is not what ends it", "hole", "degraded"),
        "hole-tapped-fixed" => ("Tapped hole drilled to its thread's size as a number", "hole", "degraded"),
        "chain-left-sharp" => ("Edges a fillet or chamfer without its tangent chain leaves sharp", "feature", "degraded"),
        "smooth-edges-skipped" => ("Smooth edges a fillet or chamfer names are skipped", "feature", "degraded"),
        "join-new-body" => ("Join that found no body, as a new body", "extrude", "degraded"),
        "joined-later" => ("Joins of a piece that a later feature connects to its body", "feature", "degraded"),
        "closed-cavities" => ("Cuts that leave a closed cavity", "feature", "degraded"),
        "cut-other-side" => ("Cut through all to the side that has material", "extrude", "degraded"),
        "pattern-faces-more" => ("Patterns of faces with the faces that close them", "pattern", "degraded"),
        "bodies-cut-away" => ("Cuts that take a whole body away", "feature", "degraded"),
        "taper-closes-early" => ("Tapered extrudes that close before their distance", "extrude", "degraded"),
        "cuts-without-effect" => ("Cuts and cut copies that remove nothing", "feature", "degraded"),
        "patch-unused" => ("Patch whose surface nothing takes left out", "patch", "dropped"),
        "pattern-of-one" => ("Pattern of one instance left out", "pattern", "dropped"),
        "pcb-holes-empty" => ("Holes of a PCB layout that removed nothing", "hole", "dropped"),
        "pcb-plating" => ("Plating of a PCB layout's holes as plain circles", "plated hole", "degraded"),
        "pcb-drills" => ("Drill holes of a PCB layout as plain circles", "drill hole", "degraded"),
        "parameters-of-sketches" => ("Parameters of sketch dimensions not imported", "parameter", "dropped"),
        "parameters-with-history" => ("User parameters of components without history not imported", "parameter", "dropped"),
        "parameter-value" => ("Parameter expression replaced by its value", "parameter", "degraded"),
        "parameter-renamed" => ("Parameter renamed", "parameter", "degraded"),
        "parameter-text" => ("Text parameter not imported", "parameter", "dropped"),
        "parameter-name" => ("Parameter with a name that is not carried over", "parameter", "dropped"),
        "parameter-unit" => ("Parameter of a unit that is not carried over", "parameter", "dropped"),
        "parameters-unread" => ("Parameter not read", "parameter", "dropped"),
        "sketch-curves-without-length" => ("Sketch curve without a length", "curve", "dropped"),
        "sketch-helper-lines" => ("Lines that shape splines, ellipses and texts left out", "line", "dropped"),
        "sketch-texts" => ("Texts of sketches not imported", "text", "dropped"),
        "text-outlines" => ("Extruded texts as plain curves", "text", "degraded"),
        "doubled-outlines" => ("Extrudes of a sketch with a curve twice, drawn", "feature", "degraded"),
        "profile-outlines" => ("Extrudes with their profile drawn from their own faces", "feature", "degraded"),
        "emboss-wrapped" => ("Emboss round a cylinder from a copy of its sketch", "feature", "degraded"),
        "emboss-extruded" => ("Emboss on a flat face as an extrude from it", "feature", "degraded"),
        "sketch-curves-off-plane" => ("Sketch curves off the sketch's plane left out", "curve", "dropped"),
        "loft-rails-drawn" => ("Rails of lofts drawn in sketches of their own", "rail", "degraded"),
        "sketch-heights" => ("Sketch curves above or below the plane in a sketch of their own", "curve", "degraded"),
        "sketch-conics" => ("Conic drawn as a spline", "curve", "degraded"),
        "sketch-ellipse-pieces" => ("Piece of an ellipse drawn as a spline", "curve", "degraded"),
        "component-copies" => ("Pattern or mirror of components not imported", "feature", "degraded"),
        "arrangements" => ("Arrange not imported", "feature", "degraded"),
        "decals" => ("Decal not imported", "decal", "dropped"),
        "meshes" => ("Mesh features not imported", "feature", "dropped"),
        "forms" => ("Form as the solid it made", "form", "degraded"),
        "loft-pairing" => ("Lofts paired by the way around their sections", "feature", "degraded"),
        "face-outlines" => ("Extrudes of a face as it was picked, drawn", "feature", "degraded"),
        "meshes-converted" => ("Convert Mesh as the solid it made", "feature", "degraded"),
        "combine-tools" => ("Body of a Combine as its exact solid", "body", "degraded"),
        "features-failed" => ("Feature with an error in Fusion left out", "feature", "dropped"),
        "align-fixed" => ("Align as a fixed move", "align", "degraded"),
        "move-fixed" => ("Move without its parameters", "move", "degraded"),
        "cut-of-nothing" => ("Cut before the first body left out", "extrude", "dropped"),
        "split-face-nothing" => ("SplitFace that divides nothing left out", "split_face", "dropped"),
        "faces-not-moved" => ("MoveFace that changes no face left out", "move_face", "dropped"),
        "snap-fit-as-features" => ("SnapFit as its sketches and extrudes", "snap_fit", "degraded"),
        "offset-by-body" => ("OffsetFaces as one feature for each body", "offset_face", "degraded"),
        "faces-one-by-one" => ("MoveFace or OffsetFaces as one feature for each face", "move_face", "degraded"),
        "chamfers-made-again" => ("MoveFace with its chamfer made again", "move_face", "degraded"),
        "mirror-fixed" => ("Mirror about a fixed plane", "mirror", "degraded"),
        "pattern-fixed" => ("Pattern along fixed directions", "pattern", "degraded"),
        "circular-pattern-fixed" => ("Circular pattern about a fixed axis", "pattern", "degraded"),
        "thread-fixed" => ("Cosmetic thread without its hand and link", "thread", "degraded"),
        "threads-left-out" => ("Cosmetic thread left out", "thread", "dropped"),
        "derived-base-features" => ("Derived base feature as its stored body", "feature", "degraded"),
        "base-needs-repair" => ("Solid of a base feature needs repair before it can be modelled", "feature", "degraded"),
        "base-feature-empty" => ("Base feature without a body left out", "feature", "dropped"),
        "form-empty" => ("Form without a body left out", "form", "dropped"),
        "form-no-solid" => ("Surface of a Form left out", "body", "dropped"),
        _ => ("Not carried over", "case", "dropped"),
    }
}

fn counted(count: u64, noun: &str) -> String {
    let plural = match noun {
        "body" => "bodies",
        "surface body" => "surface bodies",
        "Patch" => "Patches",
        "Stitch" => "Stitches",
        "sketch" => "sketches",
        "box or cylinder" => "boxes or cylinders",
        _ if count == 1 => return format!("1 {noun}"),
        _ => return format!("{count} {noun}s"),
    };
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {plural}"),
    }
}

/// The reasons of a count by reason (`totals.bodies_refused`, `bodies_not_confirmed`), the
/// most frequent first: "12: reason; 3: reason".
fn reasons(by: &Value) -> String {
    let mut all: Vec<(u64, &str)> = by
        .as_object()
        .into_iter()
        .flatten()
        .map(|(why, n)| (n.as_u64().unwrap_or(0), why.as_str()))
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    let words: Vec<String> = all.iter().map(|(n, why)| format!("{n}: {why}")).collect();
    words.join("; ")
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The loss report of the import `report` as the user sees it: the first item says what
/// the design holds and whether SolidCraft confirmed it, then every loss by name with its
/// count, then what the timeline removed (no loss), apart.
pub fn told(report: &Value, checked: &Checked) -> Value {
    let totals = &report["totals"];
    let n = |key: &str| totals[key].as_u64().unwrap_or(0);
    // a body of several separate pieces is a body for each piece in SolidCraft: the number
    // the user counts in the design is said whenever it is another
    let pieces = match totals["solids_placed"].as_u64() {
        Some(solids) if solids != n("bodies_placed") => format!(" ({solids} solids)"),
        _ => String::new(),
    };
    let holds = format!(
        "{} in {}{pieces}, {}, {} of {} placed",
        counted(n("bodies"), "body"),
        match n("bodies_placed") {
            1 => "1 place".to_string(),
            places => format!("{places} places"),
        },
        counted(n("components"), "component"),
        n("placed"),
        counted(n("occurrences"), "occurrence"),
    );
    let losses: Vec<&Value> = report["loss"].as_array().into_iter().flatten().collect();
    let removed = totals["removed"].as_object();
    let is_removed = |code: &str| removed.is_some_and(|r| r.contains_key(code));
    let dropped: u64 = losses
        .iter()
        .filter(|l| l["severity"] == "dropped")
        .map(|l| l["count"].as_u64().unwrap_or(0))
        .sum();
    let mut items = Vec::new();
    let item = |severity: &str, title: &str, subject: &str, message: &str, code: &str| {
        json!({ "severity": severity, "title": title, "subject": plain(subject, 256),
                "message": plain(message, MAX_MESSAGE), "code": code })
    };
    const HISTORY: &str = "The timeline's features are not imported yet: the bodies are imported solids, not editable features";
    let said = match &checked.outcome {
        Outcome::Unchecked(why) => {
            items.push(item("degraded", "Solids not checked", "exact solids", &format!("SolidCraft could not be asked whether it reads the bodies as they were written ({why}). The design holds the {} read from the file unchecked: SolidCraft may read one of them otherwise than Fusion stored it", counted(n("bodies"), "body")), "solids-unchecked"));
            "NOT checked by SolidCraft"
        }
        Outcome::NothingToCheck => "no solid body to check",
        Outcome::Checked => "each body read by SolidCraft as written",
    };
    let shown = match pieces.is_empty() {
        true => String::new(),
        false => format!(". Bodies of several separate pieces are among them: SolidCraft shows each piece as a body, {} bodies in all", n("solids_placed")),
    };
    let about = &report["history"];
    let why = about["message"].as_str().unwrap_or_default();
    let parts: Vec<&Value> = about["components"].as_array().into_iter().flatten().collect();
    let with = |history: bool, reason: bool, checked: Option<bool>| -> Vec<&Value> {
        let is = |c: &&&Value| {
            !apart(&c["outcome"])
                && (c["outcome"] == "history") == history
                && (!history || c["reason"].is_null() != reason)
                && checked.is_none_or(|k| (c["checked"] == true) == k)
        };
        parts.iter().filter(is).copied().collect()
    };
    // those that give a stored solid only within its tolerance are said apart
    let (close, clean): (Vec<&Value>, Vec<&Value>) = with(true, false, None).into_iter().partition(|c| near(c));
    let (differing, unchecked, solid) = ( with(true, true, Some(true)), with(true, true, Some(false)), with(false, false, None));
    // components of base features only: their solids are all Fusion has of them; of Forms
    // only (base features beside them): their solids are all SolidCraft can hold of them
    let (forms, base): (Vec<&Value>, Vec<&Value>) = parts.iter().filter(|c| c["outcome"] == "base").copied().partition(|c| c["reason"] == crate::history::FORMS_ONLY);
    // of a copper or soldermask layer: the file holds its solids and no outline
    let (layers, base): (Vec<&Value>, Vec<&Value>) = base.into_iter().partition(|c| c["reason"] == crate::history::LAYERS_ONLY);
    let aside = base.len() + forms.len() + layers.len();
    let without = |of: &[&Value], names: &str| item("info", "Bodies without history", &counted(of.len() as u64, "component"), &format!("{} hold bodies that have no feature history in Fusion (base features: direct modelling or an imported model). They are the exact solids stored in the Fusion file: {names}", counted(of.len() as u64, "component")), "base-features");
    let of_forms = |of: &[&Value], names: &str| item("degraded", "Forms as the solids they made", &counted(of.len() as u64, "component"), &format!("{} hold bodies that Forms made and no other feature changed. SolidCraft has no feature for a Form (a T-spline): they are the exact solids stored in the Fusion file, and their shape cannot be edited: {names}", counted(of.len() as u64, "component")), crate::history::FORMS_ONLY);
    let of_layers = |of: &[&Value], names: &str| item("degraded", "PCB layers as stored solids", &counted(of.len() as u64, "component"), &format!("{} hold copper or soldermask layers of a PCB layout. The Fusion file stores their solids and no outline of them: they are the exact solids, and the layers cannot be edited: {names}", counted(of.len() as u64, "component")), crate::history::LAYERS_ONLY);
    // components of designs that store no history: once for the file
    let none: Vec<&Value> = parts.iter().filter(|c| c["outcome"] == NONE).copied().collect();
    let no_history = |whole: &str| {
        let designs: BTreeSet<u64> = none.iter().filter_map(|c| c["design"].as_u64()).collect();
        let of = match (none.len() == parts.len(), designs.len()) {
            (true, 0 | 1) => "The Fusion design stores no feature history (no timeline, no feature)".to_string(),
            (true, n) => format!("The {n} Fusion designs of the archive store no feature history (no timeline, no feature)"),
            (false, 0 | 1) => format!("The Fusion design of {} stores no feature history (no timeline, no feature)", counted(none.len() as u64, "component")),
            (false, n) => format!("{n} Fusion designs of the archive, with {}, store no feature history (no timeline, no feature)", counted(none.len() as u64, "component")),
        };
        item("info", "Design without history", &counted(none.len() as u64, "component"), &format!("{of}: {whole}the bodies are the exact solids stored in the file, and nothing of a history is left out"), NO_HISTORY_ITEM)
    };
    let kept = clean.len() + close.len() + differing.len() + unchecked.len();
    let is_history = kept > 0;
    let names = |of: &[&Value]| of.iter().map(|c| c["name"].as_str().unwrap_or_default()).collect::<Vec<&str>>().join(", ");
    let of_all = match parts.len() {
        1 => String::new(),
        all => format!("{kept} of the {all} components with solid bodies: "),
    };
    if is_history {
        let count = |key: &str| about[key].as_u64().unwrap_or(0);
        let mut kinds = vec![counted(count("sketches"), "sketch"), counted(count("extrudes"), "extrude")];
        for (key, noun) in [("revolves", "revolve"), ("sweeps", "sweep"), ("pipes", "pipe"), ("lofts", "loft"), ("primitives", "box or cylinder"), ("fillets", "fillet"), ("chamfers", "chamfer"), ("holes", "hole"), ("combines", "Combine"), ("thickens", "Thicken"), ("patches", "Patch"), ("stitches", "Stitch"), ("surfaces", "surface body")] {
            if count(key) > 0 {
                kinds.push(counted(count(key), noun));
            }
        }
        let last = kinds.pop().unwrap_or_default();
        let holds = format!("{} and {last} with {}", kinds.join(", "), counted(count("params"), "parameter"));
        let first = |of: &[&Value]| of.first().and_then(|c| c["message"].as_str()).unwrap_or_default().to_string();
        match parts.len() - aside - none.len() {
            1 if parts.len() == 1 && !clean.is_empty() => items.push(item("info", "Feature history, checked", "feature history", &format!("The design holds its feature history ({holds}), editable. SolidCraft built it and it gives exactly the solids the Fusion file stores: body count, volume, area, bounding box and centre of mass of {}", counted(about["stored"].as_u64().unwrap_or(0), "solid")), "history-checked")),
            1 if parts.len() == 1 && !close.is_empty() => items.push(item("info", "Feature history, checked within tolerance", "feature history", &format!("The design holds its feature history ({holds}), editable. {}", within_words(&close)), "history-within-tolerance")),
            1 if parts.len() == 1 && !differing.is_empty() => items.push(item("degraded", "Feature history kept although it differs", "feature history", &format!("The design holds its feature history ({holds}) because the option Content asks for it: {why}. The default gives the exact solids instead"), "history-kept")),
            1 if parts.len() == 1 => items.push(item("degraded", "Feature history not checked", "feature history", &format!("The design holds its feature history ({holds}) because the option Content asks for it, unchecked: {why}"), "history-unchecked")),
            _ => {
                if !clean.is_empty() {
                    items.push(item("info", "Feature history, checked", &counted(clean.len() as u64, "component"), &format!("{} hold their feature history, editable ({of_all}{holds} in all): {}. SolidCraft built the history of each and it gives exactly the solids the Fusion file stores for it (body count, volume, area, bounding box and centre of mass), and each built body stands where the file places its component", counted(clean.len() as u64, "component"), names(&clean)), "history-checked"));
                }
                if !close.is_empty() {
                    items.push(item("info", "Feature history, checked within tolerance", &counted(close.len() as u64, "component"), &format!("{} hold their feature history, editable{}: {}. {}", counted(close.len() as u64, "component"), if clean.is_empty() { format!(" ({of_all}{holds} in all)") } else { String::new() }, names(&close), within_words(&close)), "history-within-tolerance"));
                }
                if !differing.is_empty() {
                    items.push(item("degraded", "Feature history kept although it differs", &counted(differing.len() as u64, "component"), &format!("{} hold their feature history because the option Content asks for it: {}. The first: {}. The default gives the exact solids instead", counted(differing.len() as u64, "component"), names(&differing), first(&differing)), "history-kept"));
                }
                if !unchecked.is_empty() {
                    items.push(item("degraded", "Feature history not checked", &counted(unchecked.len() as u64, "component"), &format!("{} hold their feature history because the option Content asks for it, unchecked: {}. The first: {}", counted(unchecked.len() as u64, "component"), names(&unchecked), first(&unchecked)), "history-unchecked"));
                }
            }
        }
        for l in about["loss"].as_array().into_iter().flatten() {
            let code = l["code"].as_str().unwrap_or_default();
            let (title, noun, severity) = history_title(code);
            items.push(item(severity, title, &counted(l["count"].as_u64().unwrap_or(0), noun), &sentence(l["message"].as_str().unwrap_or_default()), code));
        }
        if !solid.is_empty() {
            // by reason, the most components first
            let mut by: Vec<(&str, Vec<&str>)> = Vec::new();
            for c in &solid {
                let (message, name) = (c["message"].as_str().unwrap_or_default(), c["name"].as_str().unwrap_or_default());
                match by.iter_mut().find(|x| x.0 == message) {
                    Some(x) => x.1.push(name),
                    None => by.push((message, vec![name])),
                }
            }
            by.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
            let said: Vec<String> = by.iter().map(|(message, of)| format!("{} ({message})", of.join(", "))).collect();
            items.push(item("dropped", "Exact solids, no feature history", &counted(solid.len() as u64, "component"), &format!("{} hold the exact solids stored in the Fusion file, not their feature history: {}", counted(solid.len() as u64, "component"), said.join("; ")), "exact-solids"));
        }
        if !base.is_empty() {
            items.push(without(&base, &names(&base)));
        }
        if !forms.is_empty() {
            items.push(of_forms(&forms, &names(&forms)));
        }
        if !layers.is_empty() {
            items.push(of_layers(&layers, &names(&layers)));
        }
        if !none.is_empty() {
            items.push(no_history(""));
        }
        let idle: Vec<&str> = about["timelines_without_solid"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !idle.is_empty() {
            items.push(item("dropped", "Timeline of a component without a solid body", &counted(idle.len() as u64, "component"), &format!("The timelines of the components that hold no solid body are not imported: {}", idle.join(", ")), "timeline-without-solid"));
        }
    } else {
        let history = match why {
            "" => HISTORY.to_string(),
            why => format!("The feature history is not imported: {why}"),
        };
        match (!parts.is_empty() && aside + none.len() == parts.len(), none.is_empty()) {
            // Forms made them all: nothing of the file is left out, but a Form is not editable
            (true, true) if base.is_empty() && layers.is_empty() => items.push(item("degraded", "Forms as the solids they made", "exact solids", &format!("The design holds the exact solids stored in the Fusion file: {holds}{shown}. Forms made them and no other feature changed them; SolidCraft has no feature for a Form (a T-spline), so their shape cannot be edited"), crate::history::FORMS_ONLY)),
            // Forms or PCB layers among them: by component
            (true, true) if !forms.is_empty() || !layers.is_empty() => {
                if !base.is_empty() {
                    items.push(without(&base, &names(&base)));
                }
                if !forms.is_empty() {
                    items.push(of_forms(&forms, &names(&forms)));
                }
                if !layers.is_empty() {
                    items.push(of_layers(&layers, &names(&layers)));
                }
            }
            // nothing is lost: the file has no history of these bodies
            (true, true) => items.push(item("info", "Bodies without history", "exact solids", &format!("The design holds the exact solids stored in the Fusion file: {holds}{shown}. They have no feature history in Fusion (base features: direct modelling or an imported model)"), "base-features")),
            (true, false) => {
                items.push(no_history(&format!("the design holds {holds}{shown}; ")));
                if !base.is_empty() {
                    items.push(without(&base, &names(&base)));
                }
                if !forms.is_empty() {
                    items.push(of_forms(&forms, &names(&forms)));
                }
                if !layers.is_empty() {
                    items.push(of_layers(&layers, &names(&layers)));
                }
            }
            (false, _) => {
                items.push(item("dropped", "Exact solids, no feature history", "feature history", &format!("The design holds the exact solids stored in the Fusion file: {holds}{shown}. {history}"), "exact-solids"));
                if !none.is_empty() {
                    items.push(no_history(""));
                }
            }
        }
    }
    // of them, the components whose bodies are derived: from what, by source
    let mut derived: Vec<(&str, Vec<&str>)> = Vec::new();
    for c in base.iter().chain(&forms) {
        let Some(from) = c["what"].as_str().and_then(|w| w.strip_prefix("derived: ")) else { continue };
        let name = c["name"].as_str().unwrap_or_default();
        match derived.iter_mut().find(|x| x.0 == from) {
            Some(x) => x.1.push(name),
            None => derived.push((from, vec![name])),
        }
    }
    if !derived.is_empty() {
        let count: usize = derived.iter().map(|x| x.1.len()).sum();
        // the first names of each source, the rest counted
        let said: Vec<String> = derived
            .iter()
            .map(|(from, of)| {
                let more = if of.len() > 8 { format!(" and {} more", of.len() - 8) } else { String::new() };
                format!("{from}: {}{more}", of[..of.len().min(8)].join(", "))
            })
            .collect();
        let hold = if count == 1 { "holds" } else { "hold" };
        items.push(item("info", "Derived bodies", &counted(count as u64, "component"), &format!("{} {hold} bodies that Fusion derived from elsewhere and keeps as copies without history ({}). They are the exact solids stored in the Fusion file; the link to what they were derived from is not imported", counted(count as u64, "component"), said.join("; ")), "derived-bodies"));
    }
    for l in &losses {
        let code = l["code"].as_str().unwrap_or_default();
        if is_removed(code) {
            continue;
        }
        let (title, noun) = title(code);
        let count = l["count"].as_u64().unwrap_or(0);
        let mut message = sentence(l["message"].as_str().unwrap_or_default());
        let more = match code {
            import::NOT_CONFIRMED => reasons(&totals["bodies_not_confirmed"]),
            "body-not-read" => reasons(&totals["bodies_refused"]),
            _ => String::new(),
        };
        if !more.is_empty() {
            message = format!("{message}. {more}");
        }
        items.push(item(
            l["severity"].as_str().unwrap_or("dropped"),
            title,
            &counted(count, noun),
            &message,
            code,
        ));
    }
    // what the timeline removed is not in the design and no loss: said once, apart
    let gone = |code: &str| removed.and_then(|r| r.get(code)).and_then(Value::as_u64).unwrap_or(0);
    if removed.is_some_and(|r| !r.is_empty()) {
        let occurrences = gone("occurrence-removed") + gone("occurrence-removed-with-component");
        let message = format!(
            "Not in the design because the design's timeline removed them, as in Fusion (no loss): {}, {} with {}",
            counted(occurrences, "occurrence"),
            counted(gone("component-removed"), "component"),
            counted(gone("body-removed"), "body"),
        );
        items.push(item("info", "Removed by the timeline", "timeline", &message, "removed-by-timeline"));
    }
    let kinds = losses
        .iter()
        .filter(|l| l["severity"] == "dropped")
        .count();
    let left = match dropped {
        0 => "nothing of the design left out".to_string(),
        _ => format!(
            "{dropped} bodies, occurrences or components left out ({kinds} kind{}, listed below)",
            if kinds == 1 { "" } else { "s" }
        ),
    };
    let as_stored = differing.is_empty() && unchecked.is_empty();
    // what the components counted apart hold
    let others = match (forms.is_empty(), layers.is_empty(), base.is_empty() && none.is_empty()) {
        (true, true, _) => "bodies without history in Fusion",
        (false, true, true) => "bodies of Forms, not editable",
        (false, true, false) => "bodies without history in Fusion or of Forms",
        (true, false, true) => "layers of a PCB layout, not editable",
        (true, false, false) => "bodies without history in Fusion or layers of a PCB layout",
        (false, false, true) => "bodies of Forms and layers of a PCB layout, not editable",
        (false, false, false) => "bodies without history in Fusion, of Forms or layers of a PCB layout",
    };
    let summary = match (is_history, as_stored, solid.is_empty()) {
        (true, true, true) if aside > 0 || !none.is_empty() => format!("Fusion design with the feature history of {kept} of {} components, checked against the stored solids, the others {others}: {holds}; {left}", parts.len()),
        (true, true, true) => format!("Fusion design with its feature history, checked against the stored solids: {holds}; {left}"),
        (true, true, false) => format!("Fusion design with the feature history of {kept} of {} components, checked against the stored solids, the others as exact solids: {holds}; {left}", parts.len()),
        (true, false, _) => format!("Fusion design with its feature history, NOT the stored solids (option Content): {holds}; {left}"),
        (false, ..) if !parts.is_empty() && none.len() == parts.len() => format!("Fusion design as exact solids, the Fusion design stores no feature history: {holds}; {said}; {left}"),
        (false, ..) if !parts.is_empty() && aside + none.len() == parts.len() => format!("Fusion design as exact solids, {others}: {holds}; {said}; {left}"),
        (false, ..) => format!("Fusion design as exact solids, no feature history: {holds}; {said}; {left}"),
    };
    let mut left_out: Vec<Value> = report["bodies_left_out"].as_array().cloned().unwrap_or_default();
    let more = left_out.len().saturating_sub(MOST_BODIES_NAMED);
    left_out.truncate(MOST_BODIES_NAMED);
    let joined: Vec<&Value> = report["bodies_joined"].as_array().into_iter().flatten().take(MOST_BODIES_NAMED).collect();
    let loss: BTreeMap<&str, &Value> = losses
        .iter()
        .filter_map(|l| Some((l["code"].as_str()?, &l["count"])))
        .collect();
    json!({
        "summary": plain(&summary, MAX_SUMMARY),
        "items": items,
        "details": {
            "system": report["system"],
            "design": match (&checked.outcome, is_history, as_stored, solid.is_empty()) {
                (_, true, true, true) => "history",
                (_, true, true, false) => "history of some components, exact solids of the others",
                (_, true, false, _) => "history, not the stored solids",
                (Outcome::Unchecked(_), ..) => "exact solids, not checked",
                _ => "exact solids",
            },
            "history": about,
            "root": report["root"],
            "totals": totals,
            "loss": loss,
            "check": report["check"],
            "bodies_left_out": left_out,
            "bodies_joined": joined,
            "bodies_left_out_not_listed": more,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Refusal;
    use crate::import::{Body, Plan};
    use autodesk_core::measure::Tolerance;

    /// A STEP text as the writer's head has it, of `bytes` bytes.
    fn text(name: &str, bytes: usize) -> String {
        let name = name.replace('\\', "\\\\");
        let head = format!("ISO-10303-21;\nHEADER;\nFILE_NAME('{name}.step','');\nDATA;\n#4=PRODUCT('{name}','{name}','',(#3));\n#5=X();\n");
        let more = bytes.saturating_sub(head.len());
        format!("{head}{}", "/".repeat(more))
    }

    fn body(name: &str, bytes: usize) -> Body {
        Body {
            component: 0,
            blob: format!("{name}.smb"),
            key: Some(0),
            record: 4,
            name: name.to_string(),
            solids: 1,
            faces: 6,
            tolerance: Tolerance::default(),
            step: text(name, bytes),
            alone: None,
            left_out: None,
            joined: false,
        }
    }

    fn read(bodies: Vec<Body>) -> Read {
        Read {
            plan: Plan {
                components: vec![import::Component {
                    design: 0,
                    id: Some(1),
                    name: "top".into(),
                }],
                designs: 1,
                ..Plan::default()
            },
            bodies,
            ..Read::default()
        }
    }

    /// SolidCraft as a stand-in: it reads what is staged, answers one closed body of six
    /// faces for each feature, and does otherwise for the names given.
    #[derive(Default)]
    struct StandIn {
        /// Bodies it turns faces of, reads open, gives an error for, or in two pieces.
        turned: Vec<&'static str>,
        failing: Vec<&'static str>,
        /// A design that holds this body is not opened at all.
        refused: Vec<&'static str>,
        /// It answers nothing.
        dead: bool,
        ms: f64,
        /// The names staged, design by design.
        staged: Vec<Vec<String>>,
    }

    impl Host for StandIn {
        fn look(
            &mut self,
            design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
        ) -> Result<Value, String> {
            let mut bytes = Vec::new();
            design(&mut bytes).map_err(|e| e.to_string())?;
            let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            assert_eq!(design["format"], design::FORMAT);
            let features = design["features"].as_array().unwrap();
            let names: Vec<String> = features
                .iter()
                .map(|f| f["name"].as_str().unwrap().to_string())
                .collect();
            self.staged.push(names);
            if self.dead {
                return Err("limit-exceeded".into());
            }
            let (mut timeline, mut bodies) = (Vec::new(), Vec::new());
            for f in features {
                let name = f["name"].as_str().unwrap();
                let step = f["step"].as_str().unwrap();
                // the text is the body's, under the staged name
                assert!(step.contains(&format!("#4=PRODUCT('{name}','{name}'")), "{name}");
                assert!(step.starts_with("ISO-10303-21;\nHEADER;") && step.ends_with('/'));
                let k: usize = name.strip_prefix("body-").unwrap().parse().unwrap();
                assert_eq!(f["id"], k + 1);
                let is = |list: &[&str]| list.contains(&name);
                if is(&self.refused) {
                    return Err(format!("the design with {name} does not open"));
                }
                let error = is(&self.failing).then_some("not imported: no closed shell");
                let warning = is(&self.turned).then_some("solid #3: 2 faces turned over");
                timeline.push(json!({ "id": k + 1, "name": name, "error": error, "warning": warning, "ms": self.ms }));
                if error.is_none() {
                    bodies.push(json!({ "name": name, "closed": true, "faces": 6, "volume_mm3": 8.0, "area_mm2": 24.0,
                        "center_of_mass": [1.0, 1.0, 1.0], "bbox": { "min": [0.0, 0.0, 0.0], "max": [2.0, 2.0, 2.0] } }));
                }
            }
            Ok(json!({ "timeline": timeline, "bodies": bodies }))
        }
    }

    #[test]
    fn every_loss_of_a_history_has_a_title() {
        let codes: Vec<&str> = include_str!("history.rs")
            .split("    lose(")
            .skip(1)
            .filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
            .collect();
        assert!(codes.len() > 40, "{}", codes.len());
        let without: Vec<&&str> = codes.iter().filter(|code| history_title(code).0 == "Not carried over").collect();
        assert!(without.is_empty(), "{without:?}");
    }

    #[test]
    fn every_body_is_looked_at_once_and_one_not_read_as_written_is_left_out() {
        let mut r = read(vec![body("a", 3000), body("a", 1000), body("b", 2000), body("c", 500)]);
        let mut host = StandIn {
            turned: vec!["body-1"],
            failing: vec!["body-3"],
            ms: 10.0,
            ..StandIn::default()
        };
        let c = check(&mut r, Some(&mut host), "", &Batch::DESIGN);
        assert_eq!(c.outcome, Outcome::Checked);
        // one design, the smallest body first
        assert_eq!(host.staged, [["body-3", "body-1", "body-2", "body-0"]]);
        assert_eq!((c.staged, c.confirmed, c.not_confirmed), (1, 2, 2));
        assert_eq!(c.bytes_staged, 6500);
        let left: Vec<Option<&str>> = r.bodies.iter().map(|b| b.left_out.as_deref()).collect();
        assert_eq!(
            left,
            [
                None,
                Some("SolidCraft turns faces of the stored solid over"),
                None,
                Some("SolidCraft cannot measure the stored solid: not imported: no closed shell")
            ]
        );
        // the measure alone is the body's, under the name it has in the design
        let alone = r.bodies[0].alone.as_ref().unwrap();
        assert_eq!(alone["bodies"][0]["name"], "a");
        assert_eq!(alone["bodies"][0]["volume"], 8.0);
        let w = r.write();
        assert_eq!(w.report["totals"]["bodies"], 2);
        assert_eq!(w.report["totals"]["left_out"], json!({ "body-not-confirmed": 2 }));
        assert_eq!(w.json["features"].as_array().unwrap().len(), 2);
    }

    /// SolidCraft names the body of a STEP file opened alone after the file when the product's
    /// name is one a translator made up; the design's import feature keeps the product's name.
    #[test]
    fn a_body_measured_alone_takes_the_name_the_design_gives_it() {
        let mut alone = json!({ "bodies": [
            { "name": "body.alone" }, { "name": "body.alone (2)" }, { "name": "body.alone.x" }, { "name": "Cube" },
        ] });
        named_as_design(&mut alone, "body.alone", "Open CASCADE STEP translator 6.8 1.1.1");
        let names: Vec<&str> = alone["bodies"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            ["Open CASCADE STEP translator 6.8 1.1.1", "Open CASCADE STEP translator 6.8 1.1.1 (2)", "body.alone.x", "Cube"]
        );
    }

    #[test]
    fn a_design_solidcraft_does_not_open_is_staged_in_halves_until_the_body_is_found() {
        let bodies = (0..8).map(|k| body("p", 1000 + k)).collect();
        let mut r = read(bodies);
        let mut host = StandIn {
            refused: vec!["body-5"],
            ..StandIn::default()
        };
        let c = check(&mut r, Some(&mut host), "", &Batch::DESIGN);
        assert_eq!(c.outcome, Outcome::Checked);
        assert_eq!((c.confirmed, c.not_confirmed), (7, 1));
        // all 8; the smallest alone, which is answered; the other 7; then in halves
        assert_eq!(host.staged.len(), 9);
        assert_eq!(host.staged[1], ["body-0"]);
        assert_eq!(
            r.bodies[5].left_out.as_deref(),
            Some("SolidCraft cannot measure the stored solid: the design with body-5 does not open")
        );
        assert!(r.bodies.iter().filter(|b| b.left_out.is_some()).count() == 1);
    }

    #[test]
    fn without_an_answer_the_bodies_are_handed_over_and_the_first_item_says_so() {
        let mut r = read(vec![body("a", 1000), body("b", 1000), body("c", 1000), body("d", 1000)]);
        let mut host = StandIn {
            dead: true,
            ..StandIn::default()
        };
        let c = check(&mut r, Some(&mut host), "", &Batch::DESIGN);
        assert_eq!(c.outcome, Outcome::Unchecked("limit-exceeded".into()));
        // all, the smallest alone, the rest, its smallest alone: then no more
        assert_eq!(host.staged.len(), 4);
        assert!(r.bodies.iter().all(|b| b.left_out.is_none()));
        let w = r.write();
        let told = told(&w.report, &c);
        assert_eq!(told["items"][0]["code"], "solids-unchecked");
        assert_eq!(told["items"][0]["severity"], "degraded");
        assert!(told["summary"].as_str().unwrap().contains("NOT checked by SolidCraft"));
        assert_eq!(told["details"]["design"], "exact solids, not checked");
        // no host at all
        let mut r = read(vec![body("a", 1000)]);
        let c = check(&mut r, None, "the check is switched off", &Batch::DESIGN);
        assert_eq!(c.outcome, Outcome::Unchecked("the check is switched off".into()));
        // nothing read: nothing to say
        let mut r = read(Vec::new());
        let c = check(&mut r, Some(&mut StandIn::default()), "", &Batch::DESIGN);
        assert_eq!(c.outcome, Outcome::NothingToCheck);
    }

    #[test]
    fn designs_are_staged_up_to_the_batch_and_the_text_is_written_through() {
        let mut r = read(vec![body("a", 600), body("b \"q\"\\", 600), body("c", 600)]);
        let mut host = StandIn::default();
        let batch = Batch {
            bytes: 1300,
            bodies: usize::MAX,
        };
        let c = check(&mut r, Some(&mut host), "", &batch);
        assert_eq!(host.staged.len(), 2);
        assert_eq!((c.confirmed, c.staged), (3, 2));
        // the texts handed over are as they were read
        assert!(r.bodies[1].step.contains("PRODUCT('b \"q\"\\\\','b \"q\"\\\\'"), "{}", &r.bodies[1].step[..120]);
        let mut out = Vec::new();
        escaped(&mut out, "a\"b\\c\nd\u{1}é").unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a\\\"b\\\\c\\nd\\u0001é");
    }

    #[test]
    fn the_report_names_what_the_design_holds_every_loss_and_what_the_timeline_removed() {
        let report = json!({
            "system": "Fusion", "root": "",
            "totals": { "designs": 1, "components": 3, "occurrences": 5, "placed": 4, "bodies": 7, "bodies_placed": 9, "not_solids": 2,
                "left_out": { "body-not-read": 2, "occurrence-unread": 1 },
                "removed": { "occurrence-removed": 2, "component-removed": 1, "body-removed": 3 },
                "bodies_refused": { "spline-surface (VBL_SURF)": 2 }, "bodies_not_confirmed": {}, "step_bytes": 1000 },
            "bodies_left_out": [],
            "loss": [
                { "code": "occurrence-removed", "severity": "info", "count": 2, "message": "x" },
                { "code": "occurrence-unread", "severity": "dropped", "count": 1, "message": "an occurrence that is not read is left out" },
                { "code": "component-removed", "severity": "info", "count": 1, "message": "x" },
                { "code": "body-removed", "severity": "info", "count": 3, "message": "x" },
                { "code": "body-no-solid", "severity": "info", "count": 2, "message": "bodies that are no solid bodies are left out" },
                { "code": "body-not-read", "severity": "dropped", "count": 2, "message": "solid bodies the reader does not carry over are left out" },
            ],
        });
        let checked = Checked {
            outcome: Outcome::Checked,
            staged: 1,
            bytes_staged: 1000,
            confirmed: 7,
            not_confirmed: 0,
        };
        let told = told(&report, &checked);
        assert_eq!(
            told["summary"],
            "Fusion design as exact solids, no feature history: 7 bodies in 9 places, 3 components, 4 of 5 occurrences placed; each body read by SolidCraft as written; 3 bodies, occurrences or components left out (2 kinds, listed below)"
        );
        let items = told["items"].as_array().unwrap();
        let codes: Vec<&str> = items.iter().map(|i| i["code"].as_str().unwrap()).collect();
        assert_eq!(
            codes,
            ["exact-solids", "occurrence-unread", "body-no-solid", "body-not-read", "removed-by-timeline"]
        );
        assert_eq!(items[0]["severity"], "dropped");
        assert!(items[0]["message"].as_str().unwrap().ends_with("not editable features"));
        assert_eq!(items[3]["subject"], "2 bodies");
        assert_eq!(
            items[3]["message"],
            "Solid bodies the reader does not carry over are left out. 2: spline-surface (VBL_SURF)"
        );
        assert_eq!(
            (&items[4]["severity"], &items[4]["message"]),
            (
                &json!("info"),
                &json!("Not in the design because the design's timeline removed them, as in Fusion (no loss): 2 occurrences, 1 component with 3 bodies")
            )
        );
        assert!(items.iter().all(|i| i["title"].as_str().is_some_and(|t| !t.is_empty() && t.len() <= 120)));
        assert_eq!(told["details"]["loss"]["body-not-read"], 2);
        // a body of several pieces: the number of bodies SolidCraft shows is said
        let mut pieces = report.clone();
        pieces["totals"]["solids"] = json!(10);
        pieces["totals"]["solids_placed"] = json!(14);
        let said = super::told(&pieces, &checked);
        assert!(said["summary"].as_str().unwrap().contains(": 7 bodies in 9 places (14 solids), 3 components"), "{}", said["summary"]);
        assert!(said["items"][0]["message"].as_str().unwrap().contains("SolidCraft shows each piece as a body, 14 bodies in all. The timeline"), "{}", said["items"][0]["message"]);
        assert_eq!(said["details"]["totals"]["solids_placed"], 14);
        // (as many solids as places: nothing more to say)
        pieces["totals"]["solids_placed"] = json!(9);
        assert_eq!(super::told(&pieces, &checked)["summary"], told["summary"]);
        // a design with nothing left out says so
        let mut whole = report.clone();
        whole["loss"] = json!([]);
        whole["totals"]["removed"] = json!({});
        let told = super::told(&whole, &checked);
        assert!(told["summary"].as_str().unwrap().ends_with("; nothing of the design left out"));
        assert_eq!(told["items"].as_array().unwrap().len(), 1);
    }

    /// SolidCraft for a history: the bodies and parameter values it is told to give.
    struct Builds {
        bodies: Value,
        parameters: Value,
        error: Option<&'static str>,
        /// What the design with the histories gives, when not the bodies as they are.
        whole: Option<Value>,
        asked: usize,
        /// The last design opened.
        last: Value,
        /// The feature of the design with two histories that SolidCraft does not build there;
        /// 99: it does not open that design at all and names its `Extrude1`, 98: names nothing.
        fails: Option<usize>,
    }

    impl Host for Builds {
        fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
            let mut bytes = Vec::new();
            design(&mut bytes).map_err(|e| e.to_string())?;
            let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            self.asked += 1;
            // a component alone is a design of its own, named as the component, without a
            // solid; the design is the one handed over, the histories in front of the solids
            let alone = design["name"] != "the design";
            // (a Form's import feature is one of the history's own)
            let kinds: Vec<bool> = design["features"].as_array().unwrap().iter().map(|f| f["type"] == "import" && f["name"] != "Form1").collect();
            assert!(kinds.windows(2).all(|w| w[0] <= w[1]) && !(alone && kinds.contains(&true)));
            self.last = design;
            let mut timeline = vec![json!({ "name": "Sketch1", "error": null }), json!({ "name": "Extrude1", "error": self.error })];
            if !alone {
                // every history, then the solids: what SolidCraft says of a solid is not the history's
                let histories = kinds.iter().filter(|import| !**import).count() / 2;
                timeline = timeline.iter().cycle().take(2 * histories).cloned().collect();
                match (histories, self.fails) {
                    (2, Some(99)) => return Err("Extrude1: invalid input: no face at [1, 1, 1]".into()),
                    (2, Some(98)) => return Err("limit-exceeded".into()),
                    _ => {}
                }
                if let (2, Some(at)) = (histories, self.fails) {
                    timeline[at]["warning"] = json!("needs repair");
                }
                timeline.extend(kinds.iter().filter(|import| **import).map(|_| json!({ "name": "a", "error": null, "warning": "seam edges added" })));
            }
            let bodies = match (alone, &self.whole) {
                (false, Some(whole)) => whole.clone(),
                _ => self.bodies.clone(),
            };
            Ok(json!({ "timeline": timeline, "parameters": self.parameters, "bodies": bodies }))
        }
    }

    fn a_history() -> History {
        History {
            params: vec![json!({ "name": "d2", "expr": "2 mm", "unit": "mm" })],
            values: vec![("d2".into(), 2.0)],
            features: vec![
                Feature::Sketch { name: "Sketch1".into(), plane: None, sketch: json!({ "points": [], "curves": [], "constraints": [] }) },
                Feature::Extrude { name: "Extrude1".into(), sketch: 0, points: vec![[1.0, 1.0]], distance: "d2".into(), positive: true, operation: "new_body", symmetric: None, all: false, offset: None, from: None, bodies: vec![], face: false, more: crate::history::Sides::default() },
            ],
            losses: vec![crate::structure::Loss { code: "sketch-fixed", count: 1, message: "fixed".into() }],
            ..History::default()
        }
    }

    const UNIT: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn stored() -> Value {
        json!({ "volume": 8.0, "area": 24.0, "center": [1.0, 1.0, 1.0], "bbox": [[0.0, 0.0, 0.0], [2.0, 2.0, 2.0]] })
    }

    fn built(volume: f64, at: [f64; 3]) -> Value {
        json!({ "volume_mm3": volume, "area_mm2": 24.0, "center_of_mass": at, "bbox": { "min": [0.0, 0.0, 0.0], "max": [2.0, 2.0, 2.0] } })
    }

    fn candidate(component: u64, name: &str, history: Result<History, Refusal>) -> import::Candidate {
        import::Candidate {
            component,
            design: 0,
            name: name.into(),
            history,
            bodies: 1,
            left_out: false,
            stored: Some(vec![stored()]),
            joined: vec![],
            lenders: vec![],
            placements: vec![(UNIT, [0.0; 3])],
        }
    }

    /// `DecorativePieces.f3d` and `spring` of `single chanel assmebled (spring).f3z`
    /// (SolidCraft 0.62.0): the plugin's `evaluate` measured the body before its heal, the
    /// command line after it, one sliver face fewer. Both are the body as written.
    #[test]
    fn a_body_is_confirmed_healed_or_not() {
        let reply = |faces: usize, warning: Option<&str>| {
            json!({ "timeline": [{ "name": "body-0", "error": null, "warning": warning }],
                    "bodies": [{ "name": "body-0", "closed": true, "faces": faces, "kernel": { "faces": faces, "shells": 1 },
                                 "volume_mm3": 96.0757, "area_mm2": 200.0, "center_of_mass": [0.0, 0.0, 0.0] }] })
        };
        let healed = "solid #5892: 25 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 2.455e-2 mm); solid #5892: healed SMLib's check failures: tolerances tightened on 2 edges and 2 vertices, 1 sliver faces between coincident edges removed (nothing moved more than 4.38e-4 mm; no tolerance raised); SMLib's check fails 0 tests, was 2";
        assert!(confirmed(&reply(15, None), 1, 15).is_ok());
        assert!(confirmed(&reply(14, Some(healed)), 1, 15).is_ok());
        // more faces short than the heal names, a heal that names none, other words
        let left_out = Err("SolidCraft leaves faces of the stored solid out".to_string());
        assert_eq!(confirmed(&reply(13, Some(healed)), 1, 15), left_out);
        assert_eq!(confirmed(&reply(14, None), 1, 15), left_out);
        assert_eq!(confirmed(&reply(14, Some("solid #1: healed SMLib's check failures: 2 curve pieces of no length cut out (nothing moved more than 1.00e-4 mm; no tolerance raised); SMLib's check fails 0 tests, was 1")), 1, 15), left_out);
        assert_eq!(confirmed(&reply(14, Some("solid #1: 1 faces between two edges that lie within 0.017 mm of each other left out")), 1, 15), left_out);
        assert_eq!(confirmed(&reply(14, Some("solid #1: 1 sliver faces between coincident edges removed")), 1, 15), left_out);
        // several solids of one body
        let two = "solid #1: healed SMLib's check failures: 12 sliver faces between coincident edges removed (x); solid #2: healed SMLib's check failures: 1 sliver faces between coincident edges removed (y)";
        assert_eq!(slivers_healed(&[two.to_string(), healed.to_string()]), 14);
    }

    #[test]
    fn a_base_features_warning_is_its_solids_when_it_leaves_a_stored_solid_the_reference() {
        let seam = "solid #10470: 9 seam edges added to faces that wind around their surface";
        let gap = "solid #139: 4 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 1.417e-3 mm)";
        let reply = |kind: &str, error: Option<&str>, warning: &str| {
            json!({ "parameters": [], "timeline": [
                { "name": "Base1", "type": kind, "error": error, "warning": warning },
                { "name": "Move1", "type": "MoveFeature", "error": null, "warning": null },
            ] })
        };
        let refused = |r: &Value| (not_built(r, &[], usize::MAX).map(|n| n.0), failed_at(r, usize::MAX).first().map(|f| f.0));
        // what SolidCraft says of every closed net, and of edges off their faces: built
        assert_eq!(refused(&reply("BaseFeature", None, seam)), (None, None));
        assert_eq!(refused(&reply("BaseFeature", None, &format!("{seam}; {gap}"))), (None, None));
        // faces turned over or left out, words not known, an error: not built
        for warning in ["solid #3: 2 faces turned over", "imported as surfaces: pcurves failed on 2 of 22 faces", "needs repair"] {
            assert_eq!(refused(&reply("BaseFeature", None, &format!("{seam}; {warning}"))), (Some("history-rebuild"), Some(0)));
        }
        assert_eq!(refused(&reply("BaseFeature", Some("no body"), seam)), (Some("history-rebuild"), Some(0)));
        // the same words on a feature that is no import feature: not built
        assert_eq!(refused(&reply("ExtrudeFeature", None, seam)), (Some("history-rebuild"), Some(0)));
    }

    #[test]
    fn a_base_feature_solidcraft_healed_whole_stands_and_one_with_a_test_failing_does_not() {
        let stands = |words: &str| said(&json!({ "name": "Base1", "type": "BaseFeature", "warning": words })).is_none();
        let gap = "solid #1681: 10 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 1.177e-2 mm)";
        let heal = |steps: &str| format!("{gap}; solid #1681: healed SMLib's check failures: {steps}");
        let tightened = "tolerances tightened on 2 edges and 4 vertices (nothing moved more than 0.00e0 mm; no tolerance raised)";
        let far = "solid #1818: 10 edges lie off their faces' surfaces (up to 3.925e-3 mm, the edge from (43.377, -5.249, 27.500) to (44.857, -0.000, 32.750)): their tolerances cover the gaps; 2 of them by 3.33e-3 mm or more, too far for a part accurate to 0.00001 mm: in the program that made the file, rebuild the faces there so that they meet, then export it again";
        for words in [
            heal(&format!("{tightened}; SMLib's check fails 0 tests, was 6")),
            heal("1 curve pieces of no length cut out (nothing moved more than 1.88e-9 mm; no tolerance raised); SMLib's check fails 0 tests, was 1"),
            heal("tolerances tightened on 22 edges and 44 vertices, 2 curve pieces of no length cut out (nothing moved more than 1.88e-8 mm; no tolerance raised); SMLib's check fails 0 tests, was 9"),
            heal("1 faces split at seam (check fails 0 tests now, was 1)"),
            // the screw `90065A113` of `Case_Revision 1 v19.f3d`
            heal("1 seams moved, 1 faces split at seam (check fails 0 tests now, was 2)"),
            format!("{}; solid #7: 2 seam edges added to faces that wind around their surface", heal(&format!("{tightened}; SMLib's check fails 0 tests, was 6"))),
            // the words of 0.72.1 on edges off their faces, and on patches carried on
            "solid #4916: 16 edges lie off their faces' surfaces (up to 2.234e-3 mm, the edge from (8.339, -10.396, 1.405) to (9.706, -8.387, 1.905)): their tolerances cover the gaps".into(),
            format!("{far}; solid #1818: 12 seam edges added to faces that wind around their surface"),
            format!("{far}; {}", heal(&format!("{tightened}; SMLib's check fails 0 tests, was 2"))),
            "solid #1928: 1 spline patches continued past their knot range to their faces' trims; solid #1928: 4 seam edges added to faces that wind around their surface".into(),
            "solid #132: 4 edges split where they pass through a face's pole".into(),
            "solid #10409: the file states a tolerance of 0.00001 mm, but the part has edges as short as 1.607e-5 mm: read at 4.018e-6 mm".into(),
        ] {
            assert!(stands(&words), "{words}");
            // no other feature is a solid that was read
            assert!(said(&json!({ "name": "Extrude1", "type": "ExtrudeFeature", "warning": words })).is_some());
            // nor is anything known of what a warning leaves out, or let pass beside it
            for more in [" (+1 more)", "; solid 'B': needs repair", "; solid #3: 2 faces turned over", "; something else"] {
                assert!(!stands(&format!("{words}{more}")), "{words}{more}");
            }
        }
        for steps in [
            // a test fails still, or nothing is said of it
            format!("{tightened}; SMLib's check fails 9 tests, was 27"),
            tightened.into(),
            "1 faces split at seam (check fails 1 tests now, was 2)".into(),
            // moved by more than bodies are compared to, a tolerance raised
            "1 curve pieces of no length cut out (nothing moved more than 1.44e-3 mm; no tolerance raised); SMLib's check fails 0 tests, was 1".into(),
            "1 curve pieces of no length cut out (nothing moved more than 1.88e-9 mm; 2 tolerances raised); SMLib's check fails 0 tests, was 1".into(),
            // faces taken away, trims made anew: not looked at on a base feature
            "1 sliver faces between coincident edges removed (nothing moved more than 4.38e-4 mm; no tolerance raised); SMLib's check fails 0 tests, was 2".into(),
            "1 UV trims rebuilt (max trim gap 2.66e-5 mm; no tolerance raised); SMLib's check fails 0 tests, was 1".into(),
            "SMLib's check fails 0 tests, was 1".into(),
        ] {
            assert!(!stands(&heal(&steps)), "{steps}");
        }
        // the words on the edges furthest off stand behind the edges' remark alone, once and whole
        let (_, tail) = far.split_once("gaps; ").unwrap();
        for words in [
            tail.to_string(),
            format!("solid #1: 2 seam edges added to faces that wind around their surface; {tail}"),
            format!("{far}; {tail}"),
            format!("{far}, 2 faces left out"),
            far.replace("2 of them by", "2 of them left out, by"),
            far.replace("rebuild the faces there so that they meet, then export it again", "something else"),
        ] {
            assert!(!stands(&words), "{words}");
        }
        // a name with a bracket of its own hides no remark
        assert!(!stands("solid 'a (b': 4 edges lie off their faces' surfaces; solid 'a (b': needs repair"));
    }

    #[test]
    fn a_warning_cut_short_is_read_whole_from_the_designs_defects() {
        let gap = "solid #9: 10 edges lie off their faces' surfaces by more than 0.000004 mm: their tolerances are the gaps they have (up to 7.539e-4 mm)";
        let seam = "solid #9: 14 seam edges added to faces that wind around their surface";
        let finer = "solid #9: the file states a tolerance of 0.00001 mm, but the part has edges as short as 1.607e-5 mm: read at 4.018e-6 mm";
        let pole = "solid #9: 4 edges split where they pass through a face's pole";
        let repair = "solid 'A': needs repair before it can be modelled: SMLib's check fails it: 6 failed tests: SmBrep::Test #2 Bad Gap";
        let asked = |defects: &[(&str, &str)], more: usize| {
            let mut r = json!({ "parameters": [], "timeline": [{ "name": "Base1", "type": "BaseFeature", "error": null, "warning": format!("{gap}; {seam}; {finer} (+{more} more)") }],
                                "defects": defects.iter().map(|(body, detail)| json!({ "body": body, "detail": detail, "kind": "repaired" })).collect::<Vec<_>>() });
            all_words(&mut r);
            not_built(&r, &[], usize::MAX).map(|n| n.1)
        };
        let a = [("A", gap), ("A", seam), ("A", finer)];
        let with = |last: (&'static str, &'static str)| [&[("0", seam)][..], &a, &[last]].concat();
        // what is left out stands too, needs repair, or is the reason
        assert_eq!(asked(&with(("A", pole)), 1), None);
        assert_eq!(asked(&with(("A", repair)), 1), None);
        assert!(asked(&with(("A", "solid #9: 1 faces left out")), 1).is_some_and(|why| why.contains("left out")));
        // not known: another number of remarks, another body's, no list, two bodies that differ
        for (defects, more) in [(with(("A", pole)), 2), (with(("B", pole)), 1), (Vec::new(), 1), ([with(("A", pole)), a.map(|(_, d)| ("C", d)).to_vec(), vec![("C", repair)]].concat(), 1)] {
            assert!(asked(&defects, more).is_some_and(|why| why.contains("more)")));
        }
    }

    const REPAIR: &str = "solid 'A (1)': needs repair before it can be modelled: SMLib's check fails it: 2 failed tests: SmBrep::Test #2 Bad Gap: Edge/Vertex gap across EdgeUse start larger than tol (×2) on edges 1, 2; SmFace::Test #34 Face Near missing Seam";

    #[test]
    fn a_solid_that_needs_repair_is_told_from_one_with_more_against_it() {
        let gap = "solid #9: 10 edges lie off their faces' surfaces by more than 0.000004 mm: their tolerances are the gaps they have (up to 7.539e-4 mm)";
        let heal = |steps: &str| format!("solid #9: healed SMLib's check failures: {steps}");
        for before in [
            String::new(),
            gap.into(),
            NARROW.into(),
            format!("{NARROW}; {gap}; solid #9: face #7 not imported: its coincident boundary edges were collapsed within tolerance"),
            heal("tolerances tightened on 2 edges and 4 vertices (nothing moved more than 0.00e0 mm; no tolerance raised); SMLib's check fails 9 tests, was 27"),
            heal("4 edge curves trimmed (max trim gap 0.00e0 mm; no tolerance raised); SMLib's check fails 4 tests, was 12"),
        ] {
            let words = if before.is_empty() { REPAIR.to_string() } else { format!("{before}; {REPAIR}") };
            assert_eq!(needs_repair(&words), Some(REPAIR), "{words}");
            // of another feature it is a failure, as every word is
            assert!(said(&json!({ "type": "BaseFeature", "warning": words })).is_none());
            assert!(said(&json!({ "type": "ExtrudeFeature", "warning": words })).is_some());
            // more behind it, or not shown
            for more in [" (+1 more)", "; solid #9: 2 faces turned over", "; something else"] {
                assert_eq!(needs_repair(&format!("{words}{more}")), None, "{more}");
            }
        }
        for before in [
            "solid #9: 1 faces between two edges that lie within 0.00001 mm of each other left out",
            "solid #9: 1 faces between two edges that lie within 0.017 mm of each other left out, the two edges made one",
            // a face no remark on its width speaks of
            "solid #9: face #7 not imported: its coincident boundary edges were collapsed within tolerance",
            &format!("{NARROW}; solid #9: 2 faces not imported: its coincident boundary edges were collapsed within tolerance (faces #7, #8)"),
            &format!("{NARROW}; solid #8: face #7 not imported: its coincident boundary edges were collapsed within tolerance"),
            "solid #9: 2 faces turned over",
            "imported as surfaces: pcurves failed on 2 of 22 faces",
            "solid 'B': not imported",
            &heal("4 edge curves trimmed (max trim gap 2.00e-3 mm; no tolerance raised); SMLib's check fails 4 tests, was 12"),
            &heal("1 sliver faces between coincident edges removed (nothing moved more than 4.38e-4 mm; no tolerance raised); SMLib's check fails 4 tests, was 12"),
        ] {
            assert_eq!(needs_repair(&format!("{before}; {REPAIR}")), None, "{before}");
        }
        assert_eq!(needs_repair("solid 'A': needs repair before it can be modelled"), None);
    }

    /// What SolidCraft says of a face of no width.
    const NARROW: &str = "solid #9: 1 faces between two edges that lie within 0.00001 mm of each other left out, the two edges made one (SMLib's check fails such a face)";

    #[test]
    fn a_remark_on_a_solid_said_of_each_of_its_pieces_stands_for_all_of_them() {
        let stored = |volume: f64| json!({ "volume": volume, "area": 6.0, "center": [0.0, 0.0, 0.0], "bbox": [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] });
        let body = |volume: f64, words: Value| json!({ "volume_mm3": volume, "area_mm2": 6.0, "center_of_mass": [0.0, 0.0, 0.0], "bbox": { "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0] }, "repair": words });
        let (big, small) = (body(10.0, Value::Null), body(1.0, Value::Null));
        let want = [stored(10.0), stored(1.0)];
        let of = |words: &str, volume: f64| body(volume, json!(words));
        let base = json!({ "name": "Base Feature1", "type": "BaseFeature", "warning": format!("{NARROW}; {NARROW}") });
        assert_eq!(thin_faces(&json!({ "timeline": [base, { "name": "Split1", "type": "Split" }] })), [format!("Base Feature1: {NARROW}")]);
        // a split's two pieces, the exact solid of one of them needs repair
        assert!(no_sounder(&[of("a", 10.0), of("a", 1.0)], &want, &[of("c", 10.0)]));
        // words of another solid, no words, and no piece whose exact solid needs it
        assert!(!no_sounder(&[of("a", 10.0), of("b", 1.0)], &want, &[of("c", 10.0)]));
        assert!(!no_sounder(&[big, small], &want, &[of("c", 10.0)]));
        assert!(!no_sounder(&[of("a", 10.0), of("a", 1.0)], &want, &[]));
    }

    /// Says of the base feature of a history that its solid needs repair, alone or only in
    /// the design, and of the exact solid when `stored`.
    struct Needy {
        /// How often it says nothing of the exact solid before its check is through.
        late: usize,
        alone: bool,
        /// Whether the body of the history needs it, or a later feature used that solid up.
        body: bool,
        stored: bool,
        volume: f64,
    }
    impl Host for Needy {
        fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
            let mut bytes = Vec::new();
            design(&mut bytes).map_err(|e| e.to_string())?;
            let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let features = design["features"].as_array().unwrap();
            let whole = !design["occurrences"].as_array().is_none_or(Vec::is_empty);
            let exact = features.iter().all(|f| f["name"] == "solid");
            let says = if exact { self.stored } else { self.alone || whole };
            let timeline: Vec<Value> = features.iter().map(|f| match f["type"] == "import" {
                true => json!({ "type": "BaseFeature", "name": f["name"], "warning": says.then_some(REPAIR) }),
                false => json!({ "type": "Other", "name": f["name"] }),
            }).collect();
            let mut body = built(if exact { 8.0 } else { self.volume }, [1.0; 3]);
            body["name"] = json!("A (1)");
            let mut reply = json!({ "timeline": timeline, "defects": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [body] });
            if says && (exact || self.body) && !(exact && self.late > 0) {
                reply["defects"] = json!([{ "body": "A (1)", "detail": REPAIR, "kind": "needs_repair" }]);
            }
            all_words(&mut reply);
            Ok(reply)
        }

        fn repair_now(&mut self) -> Option<Value> {
            self.late = self.late.saturating_sub(1);
            let mut reply = json!({ "timeline": [], "defects": [] });
            if self.stored && self.late == 0 {
                reply["defects"] = json!([{ "body": "A (1)", "detail": REPAIR, "kind": "needs_repair" }]);
            }
            all_words(&mut reply);
            Some(reply["repair"].take())
        }
    }

    #[test]
    fn a_base_feature_that_needs_repair_stands_where_the_exact_solid_is_no_sounder() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [],
            "features": [{ "type": "import", "id": 1, "name": "solid", "component": 4, "step": "ISO" }],
            "components": [{ "id": 4, "name": "a", "parent": 0 }], "occurrences": [{ "id": 8, "component": 4 }], "assembly": { "id": 12 } });
        let mut h = a_history();
        h.features.insert(0, Feature::Base { name: "Base Feature1".into(), body: 1, kept: None, step: "ISO".into(), surfaces: [0; 2], named: None });
        if let Some(Feature::Extrude { sketch, .. }) = h.features.last_mut() {
            *sketch = 1;
        }
        let late = std::cell::Cell::new(0);
        let asked = |alone: bool, body: bool, stored: bool, volume: f64| {
            let got = history(vec![candidate(4, "a", Ok(h.clone()))], &solids, Some(&mut Needy { late: late.get(), alone, body, stored, volume }), false);
            let named = got.report["loss"].as_array().unwrap().iter().any(|l| l["code"] == "base-needs-repair" && l["count"] == 1 && l["message"].as_str().unwrap().contains("Base Feature1: solid 'A (1)': needs repair"));
            (got.report["components"][0]["reason"].as_str().unwrap_or("history").to_string(), named)
        };
        // said of the exact solid only when SolidCraft has checked it: waited for
        late.set(1000);
        assert_eq!([true, false].map(|alone| asked(alone, true, true, 8.0)), [("history".to_string(), true), ("history".to_string(), true)]);
        late.set(0);
        // said of the history alone, as on the command line, or in the design only, as the
        // plugin's `evaluate` can: the same answer
        for alone in [true, false] {
            // the exact solid needs it too; the needy solid is used up
            assert_eq!(asked(alone, true, true, 8.0), ("history".into(), true));
            assert_eq!(asked(alone, false, false, 8.0), ("history".into(), true));
            // the exact solid is sound
            assert_eq!(asked(alone, true, false, 8.0), ("history-rebuild".into(), false));
            // the bodies are not the stored ones
            assert_eq!(asked(alone, true, true, 9.0), ("history-differs".into(), false));
        }
    }

    #[test]
    fn a_cut_that_removes_nothing_stands_and_is_named() {
        let cut = "the cut removes no material; check where its profile lies, the direction and the distance";
        let reply = |error: Option<&str>, warning: &str| json!({ "parameters": [], "timeline": [{ "name": "F1", "type": "Any", "error": error, "warning": warning }] });
        let refused = |r: &Value| not_built(r, &[], usize::MAX).map(|n| n.0);
        for (warning, words) in [(cut, "the cut removes no material"), ("1 of 2 cut copies remove no material", "1 of 2 cut copies remove no material"), ("2 of 2 holes remove no material", "2 of 2 holes remove no material")] {
            let r = reply(None, warning);
            assert_eq!(refused(&r), None);
            assert_eq!(noted(&r, removes_nothing), [format!("F1: {words}")]);
        }
        // beside other words, or with an error, it is not built
        for r in [reply(None, &format!("{cut}; the sketch is open")), reply(None, "needs repair"), reply(Some("no body"), cut)] {
            assert_eq!(refused(&r), Some("history-rebuild"));
        }
        assert!(noted(&reply(None, ""), removes_nothing).is_empty());
    }

    #[test]
    fn a_fillet_that_leaves_smooth_edges_stands() {
        let skipped = "8 edges skipped: their faces meet tangentially, so there is nothing to blend (the edges at (-19.685, 15.24, 6.985), (-22.86, 12.065, 6.985))";
        let feature = |warning: &str| json!({ "name": "Fillet5", "type": "Fillet", "warning": warning });
        assert_eq!(said(&feature(skipped)), None);
        // and is named with SolidCraft's words
        assert_eq!(noted(&json!({ "timeline": [feature(skipped), feature("")] }), smooth_already), [format!("Fillet5: {skipped}")]);
        let other = format!("{skipped}; something else");
        assert_eq!(said(&feature(&other)), Some(other.as_str()));
        let why = "2 edges skipped: no such edge";
        assert_eq!(said(&feature(why)), Some(why));
        // nor one that leaves sharp what its picked edges run on into, with its chain off
        let sharp = [
            "3 edges that the picked edge runs on into smoothly are still sharp because tangent_chain: false rounds only the picked edges (to blend them too, pick them in another fillet, which may fail where the edges meet)",
            "1 edge that the picked edges run on into smoothly is still sharp because tangent_chain: false rounds only the picked edges (to blend it too, pick it in another fillet, which may fail where the edges meet)",
            "2 edges that the picked edges run on into smoothly are still sharp because tangent_chain: false chamfers only the picked edges (to blend them too, pick them in another chamfer, which may fail where the edges meet)",
            "4 edges that the picked edges run on into smoothly are still sharp because tangent_chain: false chamfers only the picked edges (to blend them too, pick them in another chamfer, which may fail where the edges meet); a point on each: (-94.734, -4.769, -5.351); (-94.734, 4.769, -5.351); (-51.647, -8.224, -8.224); (-51.647, 8.224, -8.224)",
        ];
        for sharp in sharp {
            assert_eq!((said(&feature(sharp)), noted(&json!({ "timeline": [feature(sharp)] }), chain_left_sharp)), (None, vec![format!("Fillet5: {sharp}")]));
        }
    }

    #[test]
    fn a_piece_joined_later_a_closed_cavity_and_a_body_cut_away_stand_and_are_named() {
        let feature = |warning: &str| json!({ "name": "Extrude1", "type": "ExtrudeFeature", "error": null, "warning": warning });
        let apart = "the joined piece doesn't touch `Body 5`, so `Body 5` is now in 2 separate pieces (New Body makes it a body of its own)";
        let cavity = "the cut leaves a closed cavity inside `Body 5` that opens on no face, taking 90.79 mm³ (extend the tool through the face to open it)";
        let more = "also copied 1 more face of the same pocket or boss, which the picked faces need to close";
        let gone = "the cut removes all of `Body1 (1)`, `Body1 (2)`";
        let early = "the taper closes the profile 2.875 mm from the start, short of the 3.5 mm asked for";
        for (words, such) in [(apart, pieces_apart as fn(&str) -> bool), (cavity, hollows), (gone, takes_whole), (more, closes_the_rest), (early, closes_early)] {
            assert_eq!(said(&feature(words)), None);
            assert_eq!(noted(&json!({ "timeline": [feature(words), feature("")] }), such), [format!("Extrude1: {words}")]);
            let other = format!("{words}; something else");
            assert_eq!(said(&feature(&other)), Some(other.as_str()));
        }
        assert!(said(&feature("the joined piece doesn't touch `Body 5`")).is_some());
    }

    #[test]
    fn a_pattern_of_copies_alone_stands_without_a_word() {
        let copies = "copies only the copies `P1` made, not `Cut1` itself: add `Cut1` to repeat it too";
        let reply = |error: Option<&str>, warning: &str| json!({ "parameters": [], "timeline": [{ "name": "P2", "type": "RectangularPatternFeature", "error": error, "warning": warning }] });
        let refused = |r: &Value| not_built(r, &[], usize::MAX).map(|n| n.0);
        let both = format!("{copies}; 1 of 2 cut copies remove no material");
        assert_eq!((refused(&reply(None, copies)), refused(&reply(None, &both))), (None, None));
        assert!(noted(&reply(None, copies), removes_nothing).is_empty());
        assert_eq!(noted(&reply(None, &both), removes_nothing), ["P2: 1 of 2 cut copies remove no material"]);
        for r in [reply(None, &format!("{copies}; needs repair")), reply(Some("no body"), copies)] {
            assert_eq!(refused(&r), Some("history-rebuild"));
            assert!(noted(&r, removes_nothing).is_empty());
        }
    }

    #[test]
    fn a_design_is_its_history_only_when_solidcraft_builds_the_stored_solids_from_it() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 7, "name": "body-0", "component": 1, "step": "ISO" },
        ], "components": [{ "id": 1, "name": "d", "parent": 0 }], "occurrences": [{ "id": 2, "component": 1 }] });
        let value = |v: f64| json!([{ "name": "d2", "value": v }]);
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: value(2.0), error: None, whole: None, asked: 0, last: Value::Null, fails: None };
        let ask = |host: &mut Builds, one: import::Candidate, keep: bool| history(vec![one], &solids, Some(host), keep);
        let one = || candidate(1, "d", Ok(a_history()));
        // the same solids: the history, checked alone and in the design
        let got = ask(&mut host, one(), false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("history"), &json!(true), &Value::Null));
        assert_eq!((&got.report["sketches"], &got.report["extrudes"], &got.report["params"]), (&json!(1), &json!(1), &json!(1)));
        assert_eq!((&got.report["components_history"], &got.report["components"][0]["outcome"]), (&json!(1), &json!("history")));
        assert_eq!(got.report["loss"][0]["code"], "sketch-fixed");
        assert_eq!(host.asked, 2);
        // the history stands in place of the import feature, in its component
        let document = got.document.unwrap();
        let features = document["features"].as_array().unwrap();
        assert_eq!((&features[0]["type"], &features[0]["id"], &features[0]["component"]), (&json!("sketch"), &json!(8), &json!(1)));
        assert_eq!((&features[1]["type"], &features[1]["sketch"], &features[1]["extent"]["distance"]), (&json!("extrude"), &json!(8), &json!("d2")));
        assert_eq!((features.len(), &document["params"][0]["expr"]), (2, &json!("2 mm")));
        // a surface body beside them that the history does not hold; one it holds is no solid
        let open = |faces: u64| json!({ "closed": false, "volume_mm3": null, "faces": faces });
        let form = |surfaces| {
            let mut h = a_history();
            h.features.push(Feature::Base { name: "Form1".into(), body: 7, kept: Some(("a.smb".into(), 1)), step: "ISO".into(), named: None, surfaces });
            candidate(1, "d", Ok(h))
        };
        host.bodies = json!([open(2), built(8.0, [1.0; 3])]);
        assert_eq!(ask(&mut host, one(), false).report["what"], "surface bodies");
        let got = ask(&mut host, form([1, 2]), false);
        assert_eq!((&got.report["outcome"], &got.report["built"], &got.report["surfaces"], &got.report["surfaces_placed"]), (&json!("history"), &json!(1), &json!(1), &json!(1)));
        assert_eq!(ask(&mut host, form([1, 3]), false).report["what"], "surface bodies");
        host.bodies = json!([built(8.0, [1.0; 3])]);
        assert_eq!(ask(&mut host, form([1, 2]), false).report["what"], "surface bodies");
        // another volume: the exact solids, with what differs; the option keeps the history, named
        host.bodies = json!([built(8.01, [1.0; 3])]);
        let got = ask(&mut host, one(), false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["what"]), (&json!("solids"), &json!("history-differs"), &json!("volume")));
        assert_eq!(got.report["components"][0]["sketches"], 1);
        assert!(got.document.is_none());
        let got = ask(&mut host, one(), true);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["checked"]), (&json!("history"), &json!("history-differs"), &json!(true)));
        // another body count
        host.bodies = json!([]);
        assert_eq!(ask(&mut host, one(), false).report["what"], "body count");
        // a feature SolidCraft does not build
        host.bodies = json!([built(8.0, [1.0; 3])]);
        host.error = Some("no profile");
        assert_eq!(ask(&mut host, one(), false).report["reason"], "history-rebuild");
        // a parameter with another value in SolidCraft, or none
        host.error = None;
        host.parameters = value(20.0);
        assert_eq!(ask(&mut host, one(), false).report["reason"], "history-parameter");
        host.parameters = json!([]);
        assert_eq!(ask(&mut host, one(), false).report["reason"], "history-parameter");
        host.parameters = value(2.0);
        // the body is not where the design places it: the exact solids
        host.whole = Some(json!([built(8.0, [1.0, 1.0, 6.0])]));
        let got = ask(&mut host, one(), false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["what"]), (&json!("solids"), &json!("history-differs"), &json!("placed bodies")));
        host.whole = None;
        // SolidCraft is not asked when there is nothing to check against, or no history
        let asked = host.asked;
        let left = import::Candidate { left_out: true, ..one() };
        assert_eq!(ask(&mut host, left, true).report["reason"], "solids-left-out");
        let unmeasured = import::Candidate { stored: None, ..one() };
        assert_eq!(ask(&mut host, unmeasured, true).report["reason"], "solids-not-checked");
        let refused = Refusal { code: "feature-kind", what: "Fillet, Hole".into(), message: "m".into() };
        let got = ask(&mut host, candidate(1, "d", Err(refused.clone())), false);
        assert_eq!((&got.report["reason"], &got.report["what"]), (&json!("feature-kind"), &json!("Fillet, Hole")));
        // a design without a solid body: its own refusal, or that it has none
        let empty = import::Candidate { bodies: 0, stored: Some(vec![]), ..candidate(1, "d", Err(refused)) };
        assert_eq!(ask(&mut host, empty, false).report["reason"], "feature-kind");
        let empty = import::Candidate { bodies: 0, stored: Some(vec![]), ..one() };
        assert_eq!(ask(&mut host, empty, false).report["reason"], "no-solid");
        assert_eq!(history(vec![], &solids, Some(&mut host), false).report["reason"], "history-not-read");
        assert_eq!(host.asked, asked);
        // no SolidCraft: not checked, so the exact solids
        let got = history(vec![one()], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("solids"), &json!(false), &json!("history-not-checked")));
        // a design it does not open: refused for a feature it names, else not checked
        struct Refusing(String);
        impl Host for Refusing {
            fn look(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                Err(self.0.clone())
            }
        }
        let feature = one().history.unwrap().written(1, 1).last().unwrap()["name"].as_str().unwrap().to_string();
        let said = |why: String| {
            let got = history(vec![one()], &solids, Some(&mut Refusing(why)), false).report;
            (got["checked"].clone(), got["reason"].clone())
        };
        assert_eq!(said(format!("{feature}: invalid input: not supported yet")), (json!(true), json!("history-rebuild")));
        assert_eq!(said("limit-exceeded".into()), (json!(false), json!("history-not-checked")));
    }

    #[test]
    fn the_pieces_of_a_cut_get_the_names_the_file_gives_them() {
        use crate::history::{Parted, PartedBody};
        /// Parts the body at `cut` in two: the target's name goes to the piece of the volume
        /// `kept`, the made one's to that of `made`; the file keeps 2 mm³ as `Body 1`, 6 as `Body 2`.
        struct Cuts {
            kept: f64,
            made: f64,
            fails: bool,
            asked: Vec<usize>,
        }
        impl Host for Cuts {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                self.asked.push(features.len());
                let body = |name: &Value, volume: f64| {
                    let mut b = built(volume, [1.0; 3]);
                    b["name"] = name.clone();
                    b
                };
                let bodies: Vec<Value> = if features[0]["type"] == "import" {
                    features.iter().zip([2.0, 6.0]).map(|(f, v)| body(&f["body_names"][0], v)).collect()
                } else if self.fails {
                    return Err("Combine1: invalid input: no".into());
                } else {
                    let cut = features.last().unwrap();
                    assert_eq!(cut["name"], "Combine1");
                    vec![body(&cut["target"], self.kept), body(&cut["body_names"][0], self.made)]
                };
                Ok(json!({ "timeline": [], "parameters": [], "bodies": bodies }))
            }
        }
        let mut h = a_history();
        h.features.push(Feature::Combine { name: "Combine1".into(), operation: "cut", target: "Body 1".into(), tools: vec!["Body 9".into()], keep: false });
        h.features.push(Feature::Remove { name: "Remove1".into(), body: "Body 1".into() });
        let piece = |name: &str, body, made| PartedBody { name: name.into(), body, made, step: "ISO".into() };
        h.parted = vec![Parted::of("Combine1", vec![piece("Body 1", 1, false), piece("Body 2", 2, true)])];
        let tell = |kept, made, fails| {
            let mut host = Cuts { kept, made, fails, asked: vec![] };
            let got = pieces_told("d", h.clone(), &mut Some(&mut host as &mut dyn Host));
            (got.map(|h| h.features[2..].iter().map(|f| match f {
                Feature::Combine { target, .. } => target.clone(),
                Feature::Remove { body, .. } => body.clone(),
                _ => String::new(),
            }).collect::<Vec<_>>()).map_err(|r| (r.code, r.what)), host.asked)
        };
        let names = |a: &str, b: &str| Ok(vec![a.to_string(), b.to_string()]);
        // as the file has them; the other way round: the names change places up to the cut only
        assert_eq!(tell(2.0, 6.0, false), (names("Body 1", "Body 1"), vec![2, 3]));
        assert_eq!(tell(6.0, 2.0, false), (names("Body 2", "Body 1"), vec![2, 3]));
        // other pieces, one piece twice, a cut that is refused, nobody to ask
        let no = |what: &str| Err::<Vec<String>, _>(("cut-pieces", what.to_string()));
        assert_eq!(tell(2.0, 5.9, false).0, no("not told apart"));
        assert_eq!(tell(2.0, 2.0, false).0, no("not told apart"));
        assert_eq!(tell(2.0, 6.0, true).0, no("cut not built"));
        assert_eq!(pieces_told("d", h.clone(), &mut None).map(|_| vec![]).map_err(|r| (r.code, r.what)), no("not asked"));
        // a history no cut of which parts a named body asks nothing
        assert!(pieces_told("d", a_history(), &mut None).is_ok());
    }

    #[test]
    fn a_moved_face_not_on_its_body_is_looked_for_on_the_piece_a_cut_parted_from_it() {
        /// Builds the history only when the moved face is on the body `on`; `plugin`: says so in
        /// the timeline.
        struct Parted {
            on: &'static str,
            plugin: bool,
            asked: usize,
        }
        impl Host for Parted {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let moved = design["features"].as_array().unwrap().iter().find(|f| f["type"] == "transform_face").unwrap();
                let why = (moved["body"] != self.on).then_some("invalid input: no face at [1, 1, 2]");
                match why {
                    Some(why) if !self.plugin => Err(format!("MoveFace1 (1): {why}")),
                    _ => Ok(json!({ "timeline": [{ "name": "MoveFace1 (1)", "error": why }], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] })),
                }
            }
        }
        let mut h = a_history();
        let moved = autodesk_core::moved::FaceMotion { face: [1.0, 1.0, 2.0], axis: [0.0, 0.0, 1.0], angle: 0.0, translate: [0.0, 0.0, 1.0] };
        h.features.push(Feature::MoveFace { name: "MoveFace1 (1)".into(), body: "Body 7".into(), moved });
        let body = |h: &History| match h.features.last() {
            Some(Feature::MoveFace { body, .. }) => body.clone(),
            _ => String::new(),
        };
        for plugin in [false, true] {
            let decided = |on| {
                let mut host = Parted { on, plugin, asked: 0 };
                let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
                (got.about["outcome"].clone(), got.about["reason"].clone(), got.history.map(|h| body(&h)), host.asked)
            };
            assert_eq!(decided("Body 7"), (json!("history"), Value::Null, Some("Body 7".into()), 1));
            assert_eq!(decided("Body 7 (1)"), (json!("history"), Value::Null, Some("Body 7 (1)".into()), 2));
            // on neither: the first answer stands, with the name the file gives
            let neither = decided("Body 8");
            assert_eq!((&neither.1, &neither.2, neither.3), (&json!("history-rebuild"), &Some("Body 7".into()), 2));
        }
        assert!(on_the_other_piece(&h, "MoveFace1 (1): invalid input: the offset is refused").is_none());
        assert!(on_the_other_piece(&h, "MoveFace1 (10): invalid input: no face at [1, 1, 2]").is_none());
        // refused before the moved face: it would be refused again
        let missed = "MoveFace1 (1): invalid input: no face at [1, 1, 2]";
        assert!(on_the_other_piece(&h, &format!("{missed}; Fillet1: invalid input: no edge")).is_some());
        assert!(on_the_other_piece(&h, &format!("Fillet1: invalid input: no edge; {missed}")).is_none());
    }

    #[test]
    fn a_fillet_solidcraft_refuses_is_asked_for_another_way() {
        /// Builds a fillet only as `way` says it: (one edge at a time, without its tangent chain);
        /// `plugin`: refuses in the timeline.
        struct Blends {
            way: Option<(bool, bool)>,
            plugin: bool,
            volume: f64,
        }
        impl Host for Blends {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let fillets = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "fillet");
                let as_asked = |f: &Value| Some((f["edges"].as_array().unwrap().len() == 1, f["tangent_chain"] == false)) == self.way;
                let refused: Vec<&str> = fillets.filter(|f| !as_asked(f)).map(|f| f["name"].as_str().unwrap()).collect();
                let why = "not supported yet: the fillet is larger than the faces beside its edges allow";
                if !self.plugin && !refused.is_empty() {
                    return Err(refused.iter().map(|n| format!("{n}: {why}")).collect::<Vec<_>>().join("; "));
                }
                let timeline: Vec<Value> = refused.iter().map(|n| json!({ "name": n, "error": why })).collect();
                Ok(json!({ "timeline": timeline, "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(self.volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        for name in ["Fillet1", "Fillet10"] {
            h.features.push(Feature::Fillet { name: name.into(), edges: vec![[0.0; 3], [2.0, 0.0, 0.0]], radius: "1 mm".into(), body: None });
        }
        h.unchained = ["Fillet10".to_string()].into();
        for plugin in [false, true] {
            let decided = |way, volume| {
                let mut host = Blends { way, plugin, volume };
                let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
                {
                    let told = got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "blend-by-edge");
                    let turns = got.history.map(|h| h.turns.into_values().collect::<Vec<_>>());
                    assert_eq!(told, turns.iter().flatten().any(|t| *t == crate::history::AnotherWay::Each));
                    (got.about["reason"].clone(), turns)
                }
            };
            use crate::history::AnotherWay::{Each, Picked};
            assert_eq!(decided(Some((false, false)), 8.0), (Value::Null, Some(vec![])));
            assert_eq!(decided(Some((true, false)), 8.0), (Value::Null, Some(vec![Each, Each])));
            assert_eq!(decided(Some((false, true)), 8.0), (Value::Null, Some(vec![Picked, Picked])));
            // in no way: it stays as it is usually asked for
            assert_eq!(decided(None, 8.0), (json!("history-rebuild"), Some(vec![])));
            // built, but not the stored solid
            assert_eq!(decided(Some((true, false)), 7.0).0, json!("history-differs"));
        }
        // refused by something else first
        assert_eq!(blend_refused(&h, "Fillet10: too large; Fillet1: too large"), Some("Fillet10"));
        assert_eq!(blend_refused(&h, "Fillet1 edge 2: too large"), Some("Fillet1"));
        assert_eq!(blend_refused(&h, "Extrude1: too large; Fillet1: too large"), None);
    }

    #[test]
    fn the_steps_end_at_the_first_refusal_and_at_a_word_of_a_feature_that_must_stand() {
        // `bad`: what SolidCraft says, under `key`, of the feature number `at`; the places asked for
        let walk = |at: usize, key: &str, silent: usize| {
            let mut asked = Vec::new();
            let roll = |asked: &mut Vec<Option<usize>>, to: Option<usize>| {
                asked.push(to);
                let built = to.unwrap_or(4);
                let timeline: Vec<Value> = (1..=built).map(|k| json!({ "name": format!("F{k}"), "type": "Fillet", key: (k == at).then_some("too large") })).collect();
                Ok(json!({ "timeline": timeline }))
            };
            let stepped = steps(&mut asked, 4, silent, roll, |_, _| Ok(json!("end")), |r| Err(first_refusal(&r).unwrap())).unwrap();
            let (stands, reply) = match stepped {
                Stepped::Silent(reply) => (true, reply),
                Stepped::NotSilent(reply) => (false, reply),
            };
            (stands, reply.map(|r| r == "end"), asked.len())
        };
        assert_eq!(walk(9, "error", 2), (true, Ok(true), 4));
        assert_eq!(walk(3, "error", 0), (true, Err("F3: too large".into()), 3));
        assert_eq!(walk(3, "error", 2), (true, Err("F3: too large".into()), 3));
        assert_eq!(walk(2, "error", 2), (false, Err("F2: too large".into()), 2));
        assert_eq!(walk(1, "warning", 2), (false, Ok(false), 2));
        // a word of a later feature is the answer's, as in one of the design opened whole
        assert_eq!(walk(3, "warning", 2), (true, Ok(true), 4));
    }

    #[test]
    fn a_design_with_a_body_no_feature_names_is_not_asked_in_steps() {
        let named = |names: Value| leaves_a_body_unnamed(&json!({ "features": [{ "operation": "new_body", "body_names": names }, { "operation": "cut" }] }));
        assert_eq!([named(json!(["Body 1"])), named(json!([])), named(Value::Null)], [false, true, true]);
    }

    #[test]
    fn a_refused_history_is_asked_to_its_first_refusal_and_whole_only_to_be_reported() {
        /// Refuses each fillet with more than one edge, unless it `never` builds one; keeps what
        /// it was asked whole and how often in steps.
        struct Steps {
            never: bool,
            whole: usize,
            stepped: usize,
        }
        fn refused(never: bool, design: &Value) -> Vec<String> {
            let fillets = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "fillet" && (never || f["edges"].as_array().unwrap().len() > 1));
            fillets.map(|f| format!("{}: too large", f["name"].as_str().unwrap())).collect()
        }
        fn read(design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Value {
            let mut bytes = Vec::new();
            design(&mut bytes).unwrap();
            serde_json::from_slice(&bytes).unwrap()
        }
        fn opened() -> Value {
            json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] })
        }
        impl Host for Steps {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let design = read(design);
                assert!(design["marker"].is_null());
                let refused = refused(self.never, &design);
                self.whole += usize::from(refused.len() > 1);
                if refused.is_empty() { Ok(opened()) } else { Err(refused.join("; ")) }
            }
            fn stepped(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, features: usize, silent: usize) -> Option<Stepped> {
                let design = read(design);
                assert_eq!((&design["marker"], design["features"].as_array().unwrap().len()), (&json!(1), features));
                self.stepped += 1;
                let first = refused(self.never, &design).into_iter().next();
                let at = first.as_ref().and_then(|why| design["features"].as_array().unwrap().iter().position(|f| why.starts_with(f["name"].as_str().unwrap())));
                let reply = first.map_or(Ok(opened()), Err);
                Some(if at.is_some_and(|at| at < silent) { Stepped::NotSilent(reply) } else { Stepped::Silent(reply) })
            }
        }
        let mut h = a_history();
        if let Feature::Extrude { bodies, .. } = &mut h.features[1] {
            bodies.push("Body 1".into());
        }
        for name in ["Fillet1", "Fillet2"] {
            h.features.push(Feature::Fillet { name: name.into(), edges: vec![[0.0; 3], [2.0, 0.0, 0.0]], radius: "1 mm".into(), body: None });
        }
        let decided = |never, all| {
            let mut host = Steps { never, whole: 0, stepped: 0 };
            let got = decide_as_told(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), false, all);
            (got.about["message"].as_str().unwrap_or_default().to_string(), host.whole, host.stepped)
        };
        // the history, and once more for each fillet asked for another way, to the end
        assert_eq!(decided(false, true), (String::new(), 0, 3));
        assert_eq!(decided(true, true), ("SolidCraft does not build the history (Fillet1: too large; Fillet2: too large)".into(), 1, 3));
        assert_eq!(decided(true, false), ("SolidCraft does not build the history (Fillet1: too large)".into(), 0, 3));
    }

    #[test]
    fn the_ways_that_differ_in_the_refused_fillet_alone_are_tried_in_one_opening() {
        /// Builds a fillet only of these edges (by their x) and with this tangent chain; `tries`:
        /// it can try features in turn.
        struct InTurn {
            wants: Option<(Vec<f64>, bool)>,
            tries: bool,
            refused: Refused,
            opened: usize,
            tried: Vec<usize>,
        }
        impl InTurn {
            fn refuses(&self, f: &Value) -> bool {
                let at = f["edges"].as_array().into_iter().flatten().map(|e| e[0].as_f64().unwrap()).collect();
                f["type"] == "fillet" && self.wants != Some((at, f["tangent_chain"] != false))
            }
        }
        fn read(design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Value {
            let mut bytes = Vec::new();
            design(&mut bytes).unwrap();
            serde_json::from_slice(&bytes).unwrap()
        }
        impl Host for InTurn {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                self.opened += 1;
                let design = read(design);
                match design["features"].as_array().unwrap().iter().find(|f| self.refuses(f)) {
                    Some(f) => Err(format!("{}: too large", f["name"].as_str().unwrap())),
                    None => Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] })),
                }
            }
            fn tried(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, places: &[usize]) -> Option<Vec<Value>> {
                if !self.tries {
                    return None;
                }
                self.opened += 1;
                self.tried.push(places.len());
                let design = read(design);
                let features = design["features"].as_array().unwrap();
                let ids: std::collections::BTreeSet<u64> = features.iter().map(|f| f["id"].as_u64().unwrap()).collect();
                assert_eq!((&design["marker"], ids.len()), (&json!(places[0] + 1), features.len()));
                let line = |f: &Value| json!({ "name": f["name"], "type": "Fillet", "error": self.refuses(f).then_some("too large") });
                tries(places, |to| Ok(json!({ "timeline": features[..to].iter().map(line).collect::<Vec<_>>() }))).ok()
            }
            fn refused(&mut self) -> Option<&mut Refused> {
                Some(&mut self.refused)
            }
        }
        let mut h = a_history();
        if let Feature::Extrude { bodies, .. } = &mut h.features[1] {
            bodies.push("Body 1".into());
        }
        let edges = [0.0, 2.0, 4.0].map(|x| [x, 0.0, 0.0]).to_vec();
        h.features.push(Feature::Fillet { name: "Fillet1".into(), edges, radius: "1 mm".into(), body: None });
        let decided = |wants: Option<(Vec<f64>, bool)>, tries| {
            let mut host = InTurn { wants, tries, refused: Refused::new(), opened: 0, tried: Vec::new() };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            ((got.about, got.history.map(|h| format!("{h:?}"))), host.opened, host.tried)
        };
        let all = vec![0.0, 2.0, 4.0];
        for wants in [None, Some((all.clone(), true)), Some((all, false)), Some((vec![0.0], false)), Some((vec![2.0], false)), Some((vec![4.0], false))] {
            let (alone, in_turn) = (decided(wants.clone(), false), decided(wants.clone(), true));
            assert_eq!(alone.0, in_turn.0, "{wants:?}");
            assert!(in_turn.1 <= alone.1 + 1, "{wants:?}: {} openings, {} without", in_turn.1, alone.1);
        }
        // the history, the first way alone, then all others at once
        let (alone, in_turn) = (decided(None, false), decided(None, true));
        assert!(in_turn.1 < alone.1 && in_turn.2.len() == 1);
    }

    #[test]
    fn a_fillet_refused_for_one_edge_is_asked_for_without_it_and_without_the_chains_before_it() {
        /// Refuses Fillet3 with the edge at x = 2; `chained`: also while Fillet1 has its chain.
        struct Sharp {
            chained: bool,
            volume: f64,
        }
        impl Host for Sharp {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let of = |name: &str| design["features"].as_array().unwrap().iter().filter(|f| f["name"].as_str().unwrap().starts_with(name)).cloned().collect::<Vec<_>>();
                let first_chained = of("Fillet1").iter().any(|f| f["tangent_chain"] != false);
                let refused = |f: &Value| self.chained && first_chained || f["edges"].as_array().unwrap().iter().any(|e| e[0] == 2.0);
                if let Some(f) = of("Fillet3").iter().find(|f| refused(f)) {
                    return Err(format!("{}: the fillet is larger than the faces beside its edges allow", f["name"].as_str().unwrap()));
                }
                let sharp = "3 edges that the picked edge runs on into smoothly are still sharp because tangent_chain: false rounds only the picked edges (to blend them too, pick them in another fillet, which may fail where the edges meet)";
                let timeline: Vec<Value> = if first_chained { vec![] } else { vec![json!({ "name": "Fillet1", "warning": sharp })] };
                Ok(json!({ "timeline": timeline, "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(self.volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        for (name, edges) in [("Fillet1", 1), ("Fillet3", 3)] {
            h.features.push(Feature::Fillet { name: name.into(), edges: (0..edges).map(|k| [k as f64, 0.0, 0.0]).collect(), radius: "1 mm".into(), body: None });
        }
        let decided = |chained, volume| {
            let mut host = Sharp { chained, volume };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            let left = got.about["loss"].as_array().unwrap().iter().find(|l| l["code"] == "picked-edges-left-sharp").map(|l| l["count"].clone());
            (got.about["reason"].clone(), left, got.history.is_some_and(|h| h.turns.contains_key("Fillet1")))
        };
        assert_eq!(decided(false, 8.0), (Value::Null, Some(json!(1)), false));
        assert_eq!(decided(true, 8.0), (Value::Null, Some(json!(1)), true));
        // the solids decide
        assert_eq!(decided(false, 7.0).0, json!("history-differs"));
    }

    #[test]
    fn a_split_of_faces_that_divides_nothing_is_left_out() {
        /// Refuses every SplitFace, and says `first` of another feature before it.
        struct Beside(&'static str);
        impl Host for Beside {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let splits = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "split_face");
                let said: Vec<String> = splits.map(|f| format!("{}{}: invalid input: the tool does not cross the selected faces", self.0, f["name"].as_str().unwrap())).collect();
                match said.is_empty() {
                    true => Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] })),
                    false => Err(said.join("; ")),
                }
            }
        }
        let mut h = a_history();
        for name in ["SplitFace1", "SplitFace1 (2)"] {
            let by = crate::history::FaceCut::Plane([[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
            h.features.push(Feature::SplitFace { name: name.into(), body: None, faces: vec![[1.0; 3]], by });
        }
        let decided = |first| {
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut Beside(first) as &mut dyn Host), true);
            let left = got.about["loss"].as_array().unwrap().iter().find(|l| l["code"] == "split-face-nothing").map(|l| l["count"].clone());
            (got.about["reason"].clone(), left)
        };
        assert_eq!(decided(""), (Value::Null, Some(json!(2))));
        // behind a feature that fails nothing says what the split would meet
        assert_eq!(decided("Extrude1: too large; "), (json!("history-rebuild"), None));
    }

    #[test]
    fn a_refused_face_deletion_is_asked_for_with_the_flat_faces_beside_it() {
        /// Deletes only when the faces at these `z` are picked; `far`: the flat face beside the
        /// picked one.
        struct Notch {
            takes: Vec<f64>,
            far: &'static str,
            volume: f64,
            asked: usize,
        }
        const WHY: &str = "invalid input: Delete Face: face 3 (a plane), borders face 7, a cylinder: healing this selection requires planar neighbours to close the gap";
        impl Host for Notch {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let deletion = design["features"].as_array().unwrap().iter().find(|f| f["type"] == "delete_face").unwrap();
                let picked: Vec<f64> = deletion["faces"].as_array().unwrap().iter().map(|p| p[2].as_f64().unwrap()).collect();
                if picked != self.takes {
                    return Err(format!("DeleteFace1: {WHY}"));
                }
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(self.volume, [1.0; 3])] }))
            }
            fn edges(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
                let names = ["bore|picked", "picked|far", "top|picked", "top|bore"];
                Ok(vec![("Body1".into(), names.map(|n| json!({ "name": n })).to_vec())])
            }
            fn faces(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                assert!(design["features"].as_array().unwrap().iter().all(|f| f["type"] != "delete_face"));
                let flat = |index: u64, name: &str, z: f64| json!({ "index": index, "name": name, "plane_normal": [0.0, 0.0, 1.0], "point": [0.0, 0.0, z] });
                let faces = vec![json!({ "index": 7, "name": "bore", "point": [0.0, 0.0, 9.0] }), flat(3, "picked", 1.0), flat(4, self.far, 2.0), flat(5, "top", 3.0)];
                Ok(vec![("Body1".into(), faces)])
            }
        }
        let mut h = a_history();
        h.features.push(Feature::Delete { name: "DeleteFace1".into(), body: None, faces: vec![[0.5, 0.5, 1.0]] });
        let decided = |takes: &[f64], far, volume| {
            let mut host = Notch { takes: takes.to_vec(), far, volume, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            let told = got.about["loss"].as_array().unwrap().iter().find(|l| l["code"] == "delete-face-more").map(|l| l["count"].clone());
            (got.about["reason"].clone(), told, host.asked)
        };
        // as the file picks it: nothing more is asked
        assert_eq!(decided(&[1.0], "far", 8.0), (Value::Null, None, 1));
        // with one flat face beside it, or both
        assert_eq!(decided(&[1.0, 2.0], "far", 8.0), (Value::Null, Some(json!(1)), 3));
        assert_eq!(decided(&[1.0, 2.0, 3.0], "far", 8.0), (Value::Null, Some(json!(2)), 5));
        // the other solid is no history
        assert_eq!(decided(&[1.0, 2.0], "far", 7.0).0, json!("history-differs"));
        // no way builds, and a face with no edge to it is not tried
        assert_eq!(decided(&[4.0], "far", 8.0).0, json!("history-rebuild"));
        assert_eq!(decided(&[1.0, 2.0], "apart", 8.0).0, json!("history-rebuild"));
        // refused by something else first, or for another reason
        assert_eq!(deletion_refused(&h, &format!("DeleteFace1: {WHY}; Fillet1: too large")), Some(("DeleteFace1", 3)));
        assert_eq!(deletion_refused(&h, &format!("Extrude1: too large; DeleteFace1: {WHY}")), None);
        assert_eq!(deletion_refused(&h, "DeleteFace1: invalid input: no face at [0, 0, 1]"), None);
    }

    #[test]
    fn the_sets_of_a_refused_fillet_are_asked_for_as_one_feature() {
        /// Builds a fillet only as one feature with these radii; lists `edges` for its body.
        struct AsOne {
            radii: Value,
            edges: Option<Vec<Value>>,
            asked: usize,
        }
        impl Host for AsOne {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let fillets = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "fillet");
                match fillets.clone().find(|f| f["edge_radii"] != self.radii) {
                    Some(f) => Err(format!("{}: the fillet is larger than the faces beside its edges allow", f["name"].as_str().unwrap())),
                    None => Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] })),
                }
            }
            fn edges(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                // of the body before the fillet
                assert!(!String::from_utf8(bytes).unwrap().contains("Fillet1"));
                self.edges.clone().map(|e| vec![("Body 1".to_string(), e)]).ok_or("no reply".into())
            }
        }
        let mut h = a_history();
        for (name, x, radius) in [("Fillet1", 5.0, "1 mm"), ("Fillet1 (2)", 45.0, "2 mm")] {
            h.features.push(Feature::Fillet { name: name.into(), edges: vec![[x, 0.0, 0.0]], radius: radius.into(), body: None });
        }
        let line = |k: f64| json!({ "start": [k, 0.0, 0.0], "mid": [k + 5.0, 0.0, 0.0], "end": [k + 10.0, 0.0, 0.0], "length": 10.0 });
        let decided = |radii: Value, edges| {
            let mut host = AsOne { radii, edges, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            let told = got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "tangent-chain-spelt-out");
            (got.about["reason"].clone(), told, got.history.is_some_and(|h| h.as_one.len() == 1), host.asked)
        };
        // with the edge the first pick runs on into: refused, built, then whole
        let edges = Some(vec![line(0.0), line(10.0), line(40.0)]);
        assert_eq!(decided(json!(["1 mm", "2 mm", "1 mm"]), edges.clone()), (Value::Null, true, true, 3));
        // built with the picks alone only
        assert_eq!(decided(json!(["1 mm", "2 mm"]), edges.clone()), (Value::Null, false, true, 4));
        // no edges listed: the picks alone
        assert_eq!(decided(json!(["1 mm", "2 mm"]), None), (Value::Null, false, true, 3));
        // not as one either: it stays as the file has it
        let not = decided(json!("none"), edges);
        assert_eq!((not.0, not.1, not.2), (json!("history-rebuild"), false, false));
    }

    #[test]
    fn a_hollow_edge_is_told_from_an_outer_one_by_the_faces_beside_it() {
        let flat = |name: &str, normal: [f64; 3], at: [f64; 3]| json!({ "name": name, "plane_normal": normal, "point": at });
        let edge = |name: &str, mid: [f64; 3]| json!({ "name": name, "mid": mid });
        // a step: its floor meets the riser in a hollow edge, the riser the top in an outer one
        let faces = [flat("floor", [0.0, 0.0, 1.0], [5.0, 0.0, 0.0]), flat("riser", [1.0, 0.0, 0.0], [0.0, 0.0, 2.0]), flat("top", [0.0, 0.0, 1.0], [-5.0, 0.0, 4.0]), json!({ "name": "bore" })];
        let edges = [edge("floor|riser", [0.0; 3]), edge("riser|top", [0.0, 0.0, 4.0]), edge("top|bore", [-5.0, 1.0, 4.0])];
        let picks = [[0.0; 3], [0.0, 0.0, 4.0], [-5.0, 1.0, 4.0], [9.0; 3]];
        assert_eq!(hollow_edges(&faces, &edges, &picks), [[0.0; 3]]);
    }

    /// What a stand-in lists: the faces and the edges of its one body.
    type Listed = (Vec<Value>, Vec<Value>);

    /// Gives a body of 8 mm³ when its fillets and chamfers are the ones `wants`, by the x of
    /// their edges, else one of 7.
    struct Rounds {
        wants: Vec<Vec<f64>>,
        listed: Listed,
    }

    impl Host for Rounds {
        fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
            let mut bytes = Vec::new();
            design(&mut bytes).map_err(|e| e.to_string())?;
            let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let blends = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "fillet" || f["type"] == "chamfer");
            let got: Vec<Vec<f64>> = blends.map(|f| f["edges"].as_array().unwrap().iter().map(|e| e[0].as_f64().unwrap()).collect()).collect();
            let volume = if got == self.wants { 8.0 } else { 7.0 };
            Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(volume, [1.0; 3])] }))
        }
        fn edges(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
            Ok(vec![("Body 1".into(), self.listed.1.clone())])
        }
        fn faces(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
            Ok(vec![("Body 1".into(), self.listed.0.clone())])
        }
    }

    #[test]
    fn a_fillet_that_gives_another_solid_is_asked_for_with_its_hollow_edges_first() {
        let flat = |name: &str, normal: [f64; 3], at: [f64; 3]| json!({ "name": name, "plane_normal": normal, "point": at });
        let edge = |name: &str, x: f64| json!({ "name": name, "start": [x, -1.0, 0.0], "mid": [x, 0.0, 0.0], "end": [x, 1.0, 0.0], "length": 2.0 });
        let faces = vec![flat("a", [0.0, 0.0, 1.0], [5.0, 0.0, 0.0]), flat("b", [1.0, 0.0, 0.0], [1.0, 0.0, 2.0]), flat("c", [1.0, 0.0, 0.0], [8.0, 0.0, -2.0])];
        let edges = vec![edge("a|b", 1.0), edge("a|c", 8.0), edge("c|a", 9.0)];
        let mut h = a_history();
        for (name, at) in [("Fillet1", vec![8.0]), ("Fillet1 (2)", vec![1.0, 9.0])] {
            h.features.push(Feature::Fillet { name: name.into(), edges: at.into_iter().map(|x| [x, 0.0, 0.0]).collect(), radius: "1 mm".into(), body: None });
        }
        h.one_radius = vec![vec!["Fillet1".into(), "Fillet1 (2)".into()]];
        let decided = |wants: Vec<Vec<f64>>| {
            let mut host = Rounds { wants, listed: (faces.clone(), edges.clone()) };
            decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true).about["reason"].clone()
        };
        assert_eq!(decided(vec![vec![8.0], vec![1.0, 9.0]]), Value::Null);
        assert_eq!(decided(vec![vec![1.0], vec![8.0, 9.0]]), Value::Null);
        assert_eq!(decided(vec![vec![8.0, 9.0], vec![1.0]]), json!("history-differs"));
        // and in one set
        let mut h = a_history();
        h.features.push(Feature::Fillet { name: "Fillet1".into(), edges: [8.0, 1.0, 9.0].map(|x| [x, 0.0, 0.0]).to_vec(), radius: "1 mm".into(), body: None });
        h.one_radius = vec![vec!["Fillet1".into()]];
        let mut host = Rounds { wants: vec![vec![1.0], vec![8.0, 9.0]], listed: (faces.clone(), edges.clone()) };
        let got = decide(candidate(1, "Part", Ok(h)), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
        assert_eq!(got.about["reason"], Value::Null);
        assert!(got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "hollow-edges-first"));
    }

    #[test]
    fn the_bodies_before_several_fillets_are_asked_for_in_one_design() {
        /// Knows a step of edges at x 1 (hollow) and 8 (outer) after each feature, only rolled.
        struct Rolls(Vec<Vec<u64>>, usize);
        impl Host for Rolls {
            fn look(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                Err("not asked".into())
            }
            fn rolled(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, after: &[u64]) -> Option<Vec<(super::Listed, super::Listed)>> {
                let mut bytes = Vec::new();
                design(&mut bytes).ok()?;
                let design: Value = serde_json::from_slice(&bytes).ok()?;
                let ids: Vec<u64> = design["features"].as_array()?.iter().filter_map(|f| f["id"].as_u64()).collect();
                self.0.push(after.iter().map(|a| ids.iter().position(|i| i == a).unwrap() as u64).collect());
                let flat = |name: &str, normal: [f64; 3], at: [f64; 3]| json!({ "name": name, "plane_normal": normal, "point": at });
                let faces = vec![flat("a", [0.0, 0.0, 1.0], [5.0, 0.0, 0.0]), flat("b", [1.0, 0.0, 0.0], [1.0, 0.0, 2.0]), flat("c", [1.0, 0.0, 0.0], [8.0, 0.0, -2.0])];
                let edges = [("a|b", 1.0), ("a|c", 8.0)].map(|(name, x)| json!({ "name": name, "start": [x, -1.0, 0.0], "mid": [x, 0.0, 0.0], "end": [x, 1.0, 0.0], "length": 2.0 })).to_vec();
                Some(vec![(vec![("Body 1".into(), faces)], vec![("Body 1".into(), edges)]); self.1])
            }
        }
        let mut h = a_history();
        for name in ["Fillet1", "Fillet2"] {
            h.features.push(Feature::Fillet { name: name.into(), edges: vec![[8.0, 0.0, 0.0], [1.0, 0.0, 0.0]], radius: "1 mm".into(), body: None });
            h.one_radius.push(vec![name.into()]);
        }
        let first = alone_document("Part", &h)["features"].as_array().unwrap().iter().position(|f| f["name"] == "Fillet1").unwrap() as u64;
        let mut host = Rolls(Vec::new(), 2);
        let ways = hollow_first("Part", &h, &mut host);
        assert_eq!(host.0, [[first - 1, first]]);
        let names: Vec<String> = ways[0].written(1, 1).iter().map(|f| f["name"].as_str().unwrap().to_string()).filter(|n| n.starts_with("Fillet")).collect();
        assert_eq!(names, ["Fillet1 hollow edges", "Fillet1", "Fillet2 hollow edges", "Fillet2"]);
        // an answer that does not hold each of them is not taken, and this host lists nothing itself
        assert!(hollow_first("Part", &h, &mut Rolls(Vec::new(), 1)).is_empty());
    }

    #[test]
    fn a_blend_of_a_picked_face_takes_the_edges_the_face_has_as_built() {
        let flat = |name: &str, normal: [f64; 3]| json!({ "name": name, "plane_normal": normal, "point": [0.0, 0.0, 0.0] });
        let edge = |name: &str, x: f64| json!({ "name": name, "mid": [x, 0.0, 0.0] });
        let faces = vec![flat("top", [0.0, 0.0, 1.0]), flat("side", [1.0, 0.0, 0.0])];
        // the edge at 5 was one, and is two by now
        let edges = vec![edge("top|side", 1.0), edge("x|top", 4.0), edge("x|top", 6.0), edge("side|x", 9.0)];
        let mut h = a_history();
        h.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[1.0, 0.0, 0.0], [5.0, 0.0, 0.0]], distance: "1 mm".into(), second: None, flip: false, body: None });
        let mut decided = |bordered: bool, wants: &[f64]| {
            h.bordered = bordered.then(|| "Chamfer1".to_string()).into_iter().collect();
            let mut host = Rounds { wants: vec![wants.to_vec()], listed: (faces.clone(), edges.clone()) };
            decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true).about["reason"].clone()
        };
        assert_eq!(decided(true, &[1.0, 5.0]), Value::Null);
        assert_eq!(decided(true, &[1.0, 4.0, 6.0]), Value::Null);
        assert_eq!(decided(true, &[1.0, 4.0]), json!("history-differs"));
        // edges picked one by one stay as they are
        assert_eq!(decided(false, &[1.0, 4.0, 6.0]), json!("history-differs"));
    }

    #[test]
    fn a_chamfer_between_faces_of_equal_height_goes_by_the_way_its_edge_runs() {
        /// Holds an edge that runs up and one that runs down; gives the stored body when the
        /// chamfer has the sizes `wants` by the x of its edges.
        struct Runs {
            wants: Vec<(f64, &'static str)>,
            listed: usize,
        }
        impl Host for Runs {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let chamfers = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "chamfer");
                let got: Vec<(f64, String)> = chamfers.flat_map(|f| f["edges"].as_array().unwrap().iter().map(|e| (e[0].as_f64().unwrap(), f["distance"].as_str().unwrap().to_string()))).collect();
                let same = got.len() == self.wants.len() && got.iter().zip(&self.wants).all(|(a, b)| a.0 == b.0 && a.1 == b.1);
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(if same { 8.0 } else { 7.0 }, [1.0; 3])] }))
            }
            fn edges(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Vec<(String, Vec<Value>)>, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                assert!(!String::from_utf8_lossy(&bytes).contains("chamfer"), "the body before it");
                self.listed += 1;
                let edge = |x: f64, up: f64| json!({ "start": [x, 0.0, -up], "mid": [x, 0.0, 0.0], "end": [x, 0.0, up], "length": 2.0 });
                Ok(vec![("Body 1".into(), vec![edge(1.0, 1.0), edge(2.0, -1.0)])])
            }
        }
        let decided = |at: &[f64], level: bool, wants: &[(f64, &'static str)]| {
            let mut h = a_history();
            let edges: Vec<[f64; 3]> = at.iter().map(|x| [*x, 0.0, 0.0]).collect();
            if level {
                h.level_faces.insert("Chamfer1".into(), edges.clone());
            }
            h.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges, distance: "1 mm".into(), second: Some(("distance2", "3 mm".into())), flip: false, body: None });
            let mut host = Runs { wants: wants.to_vec(), listed: 0 };
            let got = decide(candidate(1, "Part", Ok(h)), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            (got.about["reason"].clone(), host.listed)
        };
        // as read, and nothing more is asked
        assert_eq!(decided(&[1.0, 2.0], true, &[(1.0, "1 mm"), (2.0, "1 mm")]), (Value::Null, 0));
        // the edge that runs down takes the sizes in each other's place, alone or beside another
        assert_eq!(decided(&[2.0], true, &[(2.0, "3 mm")]), (Value::Null, 1));
        assert_eq!(decided(&[1.0, 2.0], true, &[(1.0, "1 mm"), (2.0, "3 mm")]), (Value::Null, 1));
        // the one that runs up stays; faces of other heights are not looked at
        assert_eq!(decided(&[1.0], true, &[(1.0, "3 mm")]), (json!("history-differs"), 1));
        assert_eq!(decided(&[2.0], false, &[(2.0, "3 mm")]), (json!("history-differs"), 0));
    }

    #[test]
    fn a_chamfers_corner_is_asked_for_as_the_file_says_and_then_the_other_way() {
        /// Gives the stored body for the corner `wants`, another for the other one; `refuses` the
        /// key with SolidCraft's words.
        struct Cornered {
            wants: Option<&'static str>,
            refuses: bool,
            asked: usize,
        }
        impl Host for Cornered {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let corner = design["features"].as_array().unwrap().iter().find(|f| f["name"] == "Chamfer1").and_then(|f| f["corner"].as_str().map(String::from));
                if self.refuses && corner.is_some() {
                    return Err("Chamfer1: the corner is refused".into());
                }
                let volume = if corner.as_deref() == self.wants { 8.0 } else { 7.0 };
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        h.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[1.0; 3], [2.0; 3], [3.0; 3]], distance: "1 mm".into(), second: None, flip: false, body: None });
        let named = || std::collections::BTreeSet::from(["Chamfer1".to_string()]);
        let flat = History { flat_corners: named(), ..h.clone() };
        let untold = History { untold_corners: named(), ..h.clone() };
        let decided = |h: &History, wants, refuses| {
            let mut host = Cornered { wants, refuses, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            let codes: Vec<String> = got.about["loss"].as_array().unwrap().iter().map(|l| l["code"].as_str().unwrap().to_string()).filter(|c| c.starts_with("chamfer-corner")).collect();
            (got.about["reason"].clone(), codes.join(" "), host.asked)
        };
        assert_eq!(decided(&flat, Some("chamfer"), false), (Value::Null, String::new(), 1));
        // the mitre where the flat face gives another solid, or is refused
        let mitred = "chamfer-corner-mitred".to_string();
        assert_eq!((decided(&flat, None, false).0, decided(&flat, None, false).1), (Value::Null, mitred.clone()));
        assert_eq!((decided(&flat, None, true).0, decided(&flat, None, true).1), (Value::Null, mitred));
        // the file does not say it: the mitre first
        assert_eq!(decided(&untold, None, false), (Value::Null, String::new(), 1));
        let (reason, code, _) = decided(&untold, Some("chamfer"), false);
        assert_eq!((reason, code.as_str()), (Value::Null, "chamfer-corner-assumed"));
        // neither gives the stored solid
        assert_eq!(decided(&flat, Some("blend"), false).0, json!("history-differs"));
    }

    #[test]
    fn a_solid_that_is_not_cut_for_its_gaps_is_asked_for_with_them_said() {
        /// Refuses the cut for `why` while the solid does not say its gaps.
        struct Strict {
            why: &'static str,
            built_mm3: f64,
            asked: usize,
        }
        impl Host for Strict {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let error = (!String::from_utf8_lossy(&bytes).contains("its gaps said")).then_some(self.why);
                Ok(json!({ "timeline": [{ "name": "Extrude1", "type": "ExtrudeFeature", "error": error }], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(self.built_mm3, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        h.features.insert(0, Feature::Base { name: "Base Feature1".into(), body: 1, kept: None, step: "ISO".into(), surfaces: [0; 2], named: None });
        if let Some(Feature::Extrude { sketch, .. }) = h.features.last_mut() {
            *sketch = 1;
        }
        let decided = |h: &History, why, built_mm3| {
            let mut host = Strict { why, built_mm3, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            (got.about["reason"].clone(), host.asked)
        };
        let gaps = "SMLib's check refuses the result (the first operand already fails it): 1 failed tests";
        assert_eq!(decided(&h, gaps, 8.0), (json!("history-rebuild"), 1));
        h.raised_bases = vec![(1, "ISO, its gaps said".into())];
        assert_eq!(decided(&h, gaps, 8.0), (Value::Null, 2));
        // other solids so: the first answer stands; another refusal is not asked again
        assert_eq!(decided(&h, gaps, 7.0), (json!("history-rebuild"), 2));
        assert_eq!(decided(&h, "no body", 8.0), (json!("history-rebuild"), 1));
    }

    #[test]
    fn a_cut_that_meets_nothing_is_asked_for_to_the_other_side() {
        /// Holds material on one side of the sketch only; `built_mm3` after a cut there.
        struct OneSided {
            built_mm3: f64,
            asked: usize,
        }
        impl Host for OneSided {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let cut = design["features"].as_array().unwrap().iter().find(|f| f["name"] == "Extrude2").unwrap();
                let meets = cut["extent"]["direction"] == "negative";
                let warning = (!meets).then_some("the cut removes no material");
                let volume = if meets { self.built_mm3 } else { 9.0 };
                Ok(json!({ "timeline": [{ "name": "Extrude2", "type": "ExtrudeFeature", "warning": warning }], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        let mut cut = h.features[1].clone();
        let Feature::Extrude { name, operation, all, .. } = &mut cut else { unreachable!() };
        (*name, *operation, *all) = ("Extrude2".into(), "cut", true);
        h.features.push(cut);
        let decided = |h: &History, built_mm3| {
            let mut host = OneSided { built_mm3, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            let told = got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "cut-other-side");
            (got.about["reason"].clone(), told, host.asked)
        };
        assert_eq!(decided(&h, 8.0), (Value::Null, true, 2));
        // the other side gives other solids too: the first answer stands
        assert_eq!(decided(&h, 7.0), (json!("history-differs"), false, 2));
        // a cut with a length stays as it is
        let Some(Feature::Extrude { all, .. }) = h.features.last_mut() else { unreachable!() };
        *all = false;
        assert_eq!(decided(&h, 8.0), (json!("history-differs"), false, 1));
    }

    #[test]
    fn a_split_is_asked_for_with_its_pieces_named_the_other_way() {
        /// Builds the stored solid when the first new piece of the Split has the name `first`.
        struct Named {
            first: &'static str,
            asked: usize,
        }
        impl Host for Named {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let split = design["features"].as_array().unwrap().iter().find(|f| f["type"] == "split").unwrap();
                let volume = if split["body_names"][0] == self.first { 8.0 } else { 9.0 };
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        let plane = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        h.features.push(Feature::Split { name: "Split1".into(), body: "Body 1".into(), pieces: vec!["Body 2".into(), "Body 3".into()], cut: crate::history::Cut::Planes(vec![plane]) });
        for (first, answer, asked) in [("Body 2", Value::Null, 1), ("Body 3", Value::Null, 2), ("Body 4", json!("history-differs"), 2)] {
            let mut host = Named { first, asked: 0 };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), true);
            assert_eq!((got.about["reason"].clone(), host.asked), (answer, asked), "{first}");
        }
    }

    #[test]
    fn an_extrude_of_a_face_that_changed_since_takes_the_face_as_it_was_picked() {
        /// Builds `linked` mm³ from the body's face and `drawn` mm³ from the outline drawn.
        struct Faces {
            linked: f64,
            drawn: f64,
            asked: usize,
            /// What the timeline says when SolidCraft finds no outline of the face.
            none: (&'static str, &'static str),
        }
        impl Host for Faces {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.asked += 1;
                let extrude = design["features"].as_array().unwrap().iter().find(|f| f["type"] == "extrude").unwrap();
                let volume = if extrude["profiles"]["type"] == "points" { self.drawn } else { self.linked };
                // no volume: SolidCraft finds no outline of the face
                let error = volume.is_nan().then_some(self.none.1);
                Ok(json!({ "timeline": [{ "name": if volume.is_nan() { self.none.0 } else { "Extrude1" }, "type": "ExtrudeFeature", "error": error }], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(volume, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        let Feature::Extrude { face, points, .. } = &mut h.features[1] else { unreachable!() };
        (*face, *points) = (true, vec![]);
        let by = |h: &History, linked, drawn, none| {
            let mut host = Faces { linked, drawn, asked: 0, none };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            let said = got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "face-outlines");
            (got.about["outcome"].clone(), got.about["reason"].clone(), said, host.asked)
        };
        let decided = |h: &History, linked, drawn| by(h, linked, drawn, ("Extrude1", "Extrude1 (face) has no closed profiles"));
        // the file keeps no outline of the face
        assert_eq!(decided(&h, 9.0, 8.0), (json!("solids"), json!("history-differs"), false, 1));
        h.outlined = vec![crate::history::Outlined::of("Sketch1", json!({ "points": [], "curves": [], "constraints": [] }), vec![[1.0, 1.0]])];
        assert_eq!(decided(&h, 8.0, 9.0), (json!("history"), Value::Null, false, 1));
        assert_eq!(decided(&h, 9.0, 8.0), (json!("history"), Value::Null, true, 2));
        assert_eq!(decided(&h, f64::NAN, 8.0), (json!("history"), Value::Null, true, 2));
        assert_eq!(decided(&h, f64::NAN, 7.0), (json!("solids"), json!("history-rebuild"), false, 2));
        // as the plugin is told it; another failure of the same extrude is not asked again
        let crossing = ("Extrude1 (face)", "projected face: invalid value: projected face boundaries cross, touch or have ambiguous topology");
        assert_eq!(by(&h, f64::NAN, 8.0, crossing), (json!("history"), Value::Null, true, 2));
        assert_eq!(by(&h, f64::NAN, 8.0, ("Extrude1", "no body to cut")), (json!("solids"), json!("history-rebuild"), false, 1));
        // neither: the first answer stands
        assert_eq!(decided(&h, 9.0, 7.0), (json!("solids"), json!("history-differs"), false, 2));
    }

    #[test]
    fn a_loft_that_gives_other_solids_is_paired_as_the_file_pairs_it() {
        /// Builds `plain` mm³, and 8 mm³ from a loft with connectors.
        struct Pairs(f64, usize);
        impl Host for Pairs {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.1 += 1;
                let paired = design["features"].as_array().unwrap().iter().any(|f| f["type"] == "loft" && f["connectors"].is_array());
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(if paired { 8.0 } else { self.0 }, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        h.features.push(Feature::Loft { name: "Loft1".into(), sketches: vec![0, 0], points: vec![vec![[1.0, 1.0]]; 2], connectors: vec![], operation: "cut", bodies: vec![] });
        h.paired = vec![crate::history::pairing::Paired::of("Loft1", vec![vec![("l1".into(), 0.5), ("c1".into(), 0.25)]], vec![])];
        for (plain, told, asked) in [(8.0, false, 1), (9.0, true, 2)] {
            let mut host = Pairs(plain, 0);
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            let said = got.about["loss"].as_array().unwrap().iter().any(|l| l["code"] == "loft-pairing");
            assert_eq!((got.about["outcome"].clone(), said, host.1), (json!("history"), told, asked), "{plain}");
        }
    }

    #[test]
    fn extrudes_of_a_sketch_with_a_curve_twice_are_drawn_when_that_alone_gives_the_solids() {
        /// Builds the stored solid when the extrudes `needs` stand on a drawn outline.
        struct Regions {
            needs: Vec<&'static str>,
            designs: Vec<Value>,
        }
        impl Host for Regions {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                let named = |name: &str| features.iter().position(|f| f["name"] == name);
                let right = self.needs.iter().all(|e| {
                    let (Some(at), Some(profile)) = (named(e), named(&format!("{e} (profile)"))) else { return false };
                    profile + 1 == at && features[at]["sketch"] == features[profile]["id"] && features[at]["profiles"]["points"] == json!([[3.0, 3.0]])
                });
                self.designs.push(design);
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(if right { 8.0 } else { 9.0 }, [1.0; 3])] }))
            }
        }
        let mut h = a_history();
        let mut second = h.features[1].clone();
        let Feature::Extrude { name, .. } = &mut second else { unreachable!() };
        *name = "Extrude2".into();
        h.features.push(second);
        let drawn = |e| crate::history::Profiled::of(e, json!({ "points": [], "curves": [], "constraints": [] }), vec![[3.0, 3.0]]);
        let ask = |h: &History, needs: &[&'static str]| {
            let mut host = Regions { needs: needs.to_vec(), designs: vec![] };
            let got = decide(candidate(1, "Part", Ok(h.clone())), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            let said = got.about["loss"].as_array().unwrap().iter().find(|l| l["code"] == "doubled-outlines").map(|l| l["count"].clone());
            let names = got.history.map(|h| h.features.iter().filter_map(|f| match f { Feature::Sketch { name, .. } => Some(name.clone()), _ => None }).collect::<Vec<_>>());
            (got.about["outcome"].clone(), said, names.unwrap_or_default(), host.designs.len())
        };
        // no curve twice: one question
        assert_eq!(ask(&h, &["Extrude1"]).3, 1);
        h.profiled = vec![drawn("Extrude1"), drawn("Extrude2")];
        // built as read: nothing drawn
        assert_eq!(ask(&h, &[]), (json!("history"), None, vec!["Sketch1".to_string()], 1));
        // the one that needs it, or both; the file's sketch stays. With none drawn it is not asked again
        let names = |x: &[&str]| x.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(ask(&h, &["Extrude1"]), (json!("history"), Some(json!(1)), names(&["Sketch1", "Extrude1 (profile)"]), 4));
        assert_eq!(ask(&h, &["Extrude2"]), (json!("history"), Some(json!(1)), names(&["Sketch1", "Extrude2 (profile)"]), 3));
        assert_eq!(ask(&h, &["Extrude1", "Extrude2"]), (json!("history"), Some(json!(2)), names(&["Sketch1", "Extrude1 (profile)", "Extrude2 (profile)"]), 4));
        // it does not help: the first answer stands
        let got = ask(&h, &["Extrude3"]);
        assert_eq!((got.0, got.1, got.3), (json!("solids"), None, 2));
    }

    #[test]
    fn a_history_equals_an_approximated_solid_within_its_tolerance_and_is_said_apart() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 7, "name": "body", "component": 1, "step": "ISO" },
        ], "components": [{ "id": 1, "name": "d", "parent": 0 }], "occurrences": [{ "id": 2, "component": 1 }] });
        // the box of 8 mm³ as a solid with approximated faces, up to 0.05 mm³ off the true one
        let t = Tolerance { mm: 0.01, approximated_mm3: 0.05, gap_mm: 0.0, edge_off_mm: 0.0 };
        let one = |t: &Tolerance| import::Candidate { stored: Some(import::with_tolerance(&[stored()], t)), ..candidate(1, "d", Ok(a_history())) };
        let ask = |volume: f64, one: import::Candidate| {
            let mut host = Builds { bodies: json!([built(volume, [1.0; 3])]), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: None, asked: 0, last: Value::Null, fails: None };
            history(vec![one], &solids, Some(&mut host), false).report
        };
        let got = ask(8.04, one(&t));
        assert_eq!((&got["outcome"], &got["checked"], &got["reason"]), (&json!("history"), &json!(true), &Value::Null));
        assert_eq!((&got["within_tolerance"], &got["components_within_tolerance"], &got["tolerance_mm"]), (&json!(1), &json!(1), &json!(0.01)));
        assert_eq!((&got["components"][0]["within_tolerance"], &got["components"][0]["tolerance_mm"]), (&json!(1), &json!(0.01)));
        let said = told(&json!({ "history": got, "totals": {}, "loss": [] }), &Checked { outcome: Outcome::Checked, staged: 1, bytes_staged: 1, confirmed: 1, not_confirmed: 0 });
        let items = said["items"].as_array().unwrap();
        assert!(items.iter().any(|i| i["code"] == "history-within-tolerance" && i["message"].as_str().unwrap().contains("1 of 1 stored solid equal")), "{said}");
        assert!(items.iter().all(|i| i["code"] != "history-checked"));
        // equal by the fixed limits: exact, whatever the tolerance
        let got = ask(8.0, one(&t));
        assert_eq!((&got["outcome"], &got["within_tolerance"], &got["components"][0]["within_tolerance"]), (&json!("history"), &json!(0), &Value::Null));
        // more than the tolerance allows, or a solid without approximated faces: as before
        for (volume, t) in [(8.06, t.clone()), (8.04, Tolerance::default()), (8.04, Tolerance { approximated_mm3: 0.05, edge_off_mm: 1.0, ..Tolerance::default() })] {
            let got = ask(volume, one(&t));
            assert_eq!((&got["outcome"], &got["reason"], &got["what"]), (&json!("solids"), &json!("history-differs"), &json!("volume")));
        }
        // the pieces of one solid: its tolerance says nothing of one of them
        assert!(import::with_tolerance(&[stored(), stored()], &t).iter().all(|b| b["tolerance"].is_null()));
        // a built body that is a stored one exactly is not taken for another within its tolerance
        let near = import::with_tolerance(&[stored()], &t).remove(0);
        let mut exact = stored();
        exact["volume"] = json!(8.04);
        assert_eq!(compared(&[&near, &exact], &[built(8.04, [1.0; 3]), built(8.0, [1.0; 3])]).map(|n| n.len()), Ok(0));
        assert_eq!(compared(&[&near, &exact], &[built(8.04, [1.0; 3]), built(8.04, [1.0; 3])]).map(|n| n.len()), Ok(1));
        assert_eq!(compared(&[&near, &exact], &[built(8.0, [1.0; 3]), built(8.0, [1.0; 3])]).map(|n| n.len()), Err(vec!["volume"]));
    }

    #[test]
    fn a_history_that_builds_all_but_the_bodies_a_join_took_in_is_held_without_them() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 7, "name": "body", "component": 1, "step": "ISO" },
            { "type": "import", "id": 8, "name": "taken in", "component": 1, "step": "ISO" },
        ], "components": [{ "id": 1, "name": "d", "parent": 0 }], "occurrences": [{ "id": 2, "component": 1 }] });
        let small = json!({ "volume": 1.0, "area": 6.0, "center": [0.5, 0.5, 0.5], "bbox": [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] });
        let one = |joined: Vec<(u64, std::ops::Range<usize>)>| import::Candidate { bodies: 2, stored: Some(vec![stored(), small.clone()]), joined, ..candidate(1, "d", Ok(a_history())) };
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: None, asked: 0, last: Value::Null, fails: None };
        let ask = |host: &mut Builds, one: import::Candidate, keep: bool| history(vec![one], &solids, Some(host), keep);
        let got = ask(&mut host, one(vec![(8, 1..2)]), false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("history"), &json!(true), &Value::Null));
        assert_eq!((&got.report["built"], &got.report["stored"], &got.report["used_up"]), (&json!(1), &json!(1), &json!(1)));
        assert_eq!(got.left_out, [8].into());
        assert!(got.document.unwrap()["features"].as_array().unwrap().iter().all(|f| f["type"] != "import"));
        // no body the timeline joined, the other one, or every one: the solids stay
        for joined in [vec![], vec![(7, 0..1)], vec![(7, 0..1), (8, 1..2)]] {
            let got = ask(&mut host, one(joined), false);
            assert_eq!((&got.report["outcome"], &got.report["what"]), (&json!("solids"), &json!("body count")));
            assert!(got.left_out.is_empty() && got.document.is_none());
        }
        // the design with the history is not as it should be: the body stays, whatever the option
        host.whole = Some(json!([built(8.0, [1.0, 1.0, 6.0])]));
        for keep in [false, true] {
            let got = ask(&mut host, one(vec![(8, 1..2)]), keep);
            assert_eq!((&got.report["reason"], &got.report["components"][0]["stored"], &got.report["components"][0]["used_up"]), (&json!("history-differs"), &json!(2), &json!(0)));
            assert!(got.left_out.is_empty());
        }
    }

    /// `3D Label_CAM.f3d`: the root's plate and letters were joined and moved into a component of
    /// their own, whose history holds the same features; the file still stores them in the root.
    #[test]
    fn a_history_that_ends_without_a_solid_is_held_when_the_component_its_body_went_into_proves_it() {
        /// Builds nothing for `root`, and for `label` a body of this volume.
        struct Moved(f64);
        impl Host for Moved {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                let timeline: Vec<Value> = features.iter().map(|f| json!({ "name": f["name"], "error": null })).collect();
                let solids = features.iter().filter(|f| f["type"] == "import").map(|_| built(8.0, [1.0; 3]));
                let bodies: Vec<Value> = (design["name"] != "root").then(|| built(self.0, [1.0; 3])).into_iter().chain(solids).collect();
                let value = |p: &Value| json!({ "name": p["name"], "value": 2.0 });
                Ok(json!({ "timeline": timeline, "parameters": design["params"].as_array().unwrap().iter().map(value).collect::<Vec<_>>(), "bodies": bodies }))
            }
        }
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 7, "name": "plate", "component": 1, "step": "ISO" },
            { "type": "import", "id": 8, "name": "label", "component": 2, "step": "ISO" },
        ], "components": [{ "id": 1, "name": "root", "parent": 0 }, { "id": 2, "name": "label", "parent": 1 }],
           "occurrences": [{ "id": 3, "component": 1 }, { "id": 4, "component": 2 }], "assembly": { "id": 5 } });
        let ask = |lenders: Vec<u64>, volume: f64| {
            let root = import::Candidate { joined: vec![(7, 0..1)], ..candidate(1, "root", Ok(a_history())) };
            let got = history(vec![root, import::Candidate { lenders, ..candidate(2, "label", Ok(a_history())) }], &solids, Some(&mut Moved(volume)), false);
            let outcomes: Vec<Value> = got.report["components"].as_array().unwrap().iter().map(|c| c["outcome"].clone()).collect();
            (outcomes, got.left_out)
        };
        assert_eq!(ask(vec![1], 8.0), (vec![json!("history"), json!("history")], [7].into()));
        // the label's features are not the root's; its history does not give what the file stores
        assert_eq!(ask(vec![], 8.0), (vec![json!("solids"), json!("history")], [].into()));
        assert_eq!(ask(vec![1], 7.0), (vec![json!("solids"), json!("solids")], [].into()));
    }

    #[test]
    fn each_component_holds_its_history_or_its_solids_and_the_built_bodies_stand_where_they_are_placed() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
            { "type": "import", "id": 3, "name": "c", "component": 6, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "top", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }, { "id": 6, "name": "c", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }, { "id": 9, "component": 6 }, { "id": 10, "component": 6 }],
           "assembly": { "id": 11 } });
        let refused = Refusal { code: "feature-kind", what: "Fillet".into(), message: "the timeline holds features that are not read yet: Fillet".into() };
        let quarter = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let all = || {
            vec![
                // the design's own component: bodies, and a timeline that is not read
                candidate(4, "top", Err(refused.clone())),
                candidate(5, "b", Ok(a_history())),
                import::Candidate { placements: vec![(UNIT, [10.0, 0.0, 0.0]), (quarter, [0.0, 0.0, 5.0])], ..candidate(6, "c", Ok(a_history())) },
                // no solid body: a timeline with features is named, one without is not
                import::Candidate { bodies: 0, stored: Some(vec![]), ..candidate(12, "sketches", Err(Refusal { code: "no-extrude", what: String::new(), message: "m".into() })) },
                import::Candidate { bodies: 0, stored: Some(vec![]), ..candidate(13, "empty", Err(Refusal { code: "no-features", what: String::new(), message: "m".into() })) },
            ]
        };
        // (the solid of `top` and the body of `b` are both at the origin)
        let whole = json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [-1.0, 1.0, 6.0])]);
        let value = json!([{ "name": "d2", "value": 2.0 }, { "name": "d2_2", "value": 2.0 }]);
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: value, error: None, whole: Some(whole), asked: 0, last: Value::Null, fails: None };
        let got = history(all(), &solids, Some(&mut host), false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("partly"), &json!(true), &json!("feature-kind")));
        assert_eq!((&got.report["components_history"], &got.report["components_solids"]), (&json!(2), &json!(1)));
        assert_eq!((&got.report["sketches"], &got.report["extrudes"], &got.report["params"], &got.report["built"], &got.report["stored"]), (&json!(2), &json!(2), &json!(2), &json!(2), &json!(2)));
        assert_eq!(got.report["timelines_without_solid"], json!(["sketches"]));
        let outcomes: Vec<&Value> = got.report["components"].as_array().unwrap().iter().map(|c| &c["outcome"]).collect();
        assert_eq!(outcomes, ["solids", "history", "history"]);
        // each history alone, then the design as it is handed over
        assert_eq!(host.asked, 3);
        assert_eq!(host.last, *got.document.as_ref().unwrap());
        // the second component's parameter has a name of its own, in its extrude too
        let codes: Vec<&Value> = got.report["loss"].as_array().unwrap().iter().map(|l| &l["code"]).collect();
        assert_eq!(codes, ["sketch-fixed", "parameter-renamed"]);
        assert_eq!(got.report["loss"][0]["count"], 2);
        let document = got.document.unwrap();
        assert_eq!(document["params"], json!([{ "name": "d2", "expr": "2 mm", "unit": "mm" }, { "name": "d2_2", "expr": "2 mm", "unit": "mm" }]));
        let features = document["features"].as_array().unwrap();
        let said: Vec<(&str, u64, u64)> = features.iter().map(|f| (f["type"].as_str().unwrap(), f["id"].as_u64().unwrap(), f["component"].as_u64().unwrap())).collect();
        assert_eq!(said, [("sketch", 12, 5), ("extrude", 13, 5), ("sketch", 14, 6), ("extrude", 15, 6), ("import", 1, 4)]);
        assert_eq!((&features[1]["extent"]["distance"], &features[3]["extent"]["distance"], &features[3]["sketch"]), (&json!("d2"), &json!("d2_2"), &json!(14)));
        // the user is told which components hold what
        let checked = Checked { outcome: Outcome::Checked, staged: 0, bytes_staged: 0, confirmed: 3, not_confirmed: 0 };
        let told = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        let codes: Vec<&str> = told["items"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
        assert_eq!(codes, ["history-checked", "sketch-fixed", "parameter-renamed", "exact-solids", "timeline-without-solid"]);
        assert!(told["items"][0]["message"].as_str().unwrap().contains("2 of the 3 components with solid bodies"), "{}", told["items"][0]["message"]);
        assert!(told["items"][3]["message"].as_str().unwrap().contains("top (the timeline holds features that are not read yet: Fillet)"));
        assert!(told["summary"].as_str().unwrap().starts_with("Fusion design with the feature history of 2 of 3 components"));
        assert_eq!(told["details"]["design"], "history of some components, exact solids of the others");
        // a feature SolidCraft builds alone and not in the design: its component keeps its
        // solids, the other its history, and the design is asked once more
        host.whole = Some(json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [-1.0, 1.0, 6.0])]));
        (host.fails, host.asked) = (Some(1), 0);
        let got = history(all(), &solids, Some(&mut host), false);
        let outcomes: Vec<&Value> = got.report["components"].as_array().unwrap().iter().map(|c| &c["outcome"]).collect();
        assert_eq!((outcomes, &got.report["components"][1]["reason"], host.asked), (vec![&json!("solids"), &json!("solids"), &json!("history")], &json!("history-rebuild"), 4));
        assert_eq!(host.last, *got.document.as_ref().unwrap());
        // a design that does not open for a feature it names: the last component with one of
        // that name keeps its solids, the other its history
        (host.fails, host.asked) = (Some(99), 0);
        host.whole = Some(json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [-1.0, 1.0, 6.0])]));
        let got = history(all(), &solids, Some(&mut host), false);
        let outcomes: Vec<&Value> = got.report["components"].as_array().unwrap().iter().map(|c| &c["outcome"]).collect();
        assert_eq!((outcomes, &got.report["components"][2]["reason"], host.asked), (vec![&json!("solids"), &json!("history"), &json!("solids")], &json!("history-rebuild"), 4));
        // one that names nothing costs them all
        host.fails = Some(98);
        let got = history(all(), &solids, Some(&mut host), false);
        assert_eq!((&got.report["components_history"], &got.report["components"][1]["reason"]), (&json!(0), &json!("history-not-checked")));
        host.fails = None;
        // a body that is not where its component is placed: its component keeps its solids first, and
        // every component when the body is not there as the solid either
        host.whole = Some(json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [1.0, 1.0, 6.0])]));
        let got = history(all(), &solids, Some(&mut host), false);
        assert_eq!((&got.report["outcome"], &got.report["components_history"]), (&json!("solids"), &json!(0)));
        assert_eq!((&got.report["components"][2]["what"], &got.report["components"][1]["what"]), (&json!("placed bodies"), &json!("bodies of other components")));
        assert!(got.document.is_none());
        // a feature of a history changed the solid of another component (a fillet's point
        // found its edge there), or made a body more: every component keeps its solids
        for whole in [
            json!([built(7.5, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [-1.0, 1.0, 6.0])]),
            json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(8.0, [11.0, 1.0, 1.0]), built(8.0, [-1.0, 1.0, 6.0]), built(0.5, [1.0; 3])]),
        ] {
            host.whole = Some(whole);
            let got = history(all(), &solids, Some(&mut host), false);
            assert_eq!((&got.report["outcome"], &got.report["components_history"]), (&json!("solids"), &json!(0)));
            assert_eq!((&got.report["components"][1]["reason"], &got.report["components"][1]["what"]), (&json!("history-differs"), &json!("bodies of other components")));
            assert_eq!(got.report["components"][0]["reason"], "feature-kind");
            assert!(got.document.is_none());
            // the option keeps the histories, named
            let got = history(all(), &solids, Some(&mut host), true);
            assert_eq!((&got.report["outcome"], &got.report["components"][2]["what"]), (&json!("partly"), &json!("bodies of other components")));
        }
        // a solid that was not measured alone cannot be told from a body more
        let unmeasured = || {
            let mut all = all();
            all[0].stored = None;
            all
        };
        assert_eq!(history(unmeasured(), &solids, Some(&mut host), false).report["outcome"], "partly");
    }

    /// SolidCraft for a design of the components `top` (4, a solid), `b` (5) and `c` (6):
    /// each history alone gives the stored body; the design gives `beside` while `b` and `c`
    /// both hold their histories, else every body as stored: of `b`, of `c`, of `top`, each
    /// when the design holds its history or its solid.
    struct Meets {
        beside: Value,
        asked: usize,
        /// How many solids each opening of the design held.
        solids: Vec<usize>,
    }

    impl Host for Meets {
        fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
            let mut bytes = Vec::new();
            design(&mut bytes).map_err(|e| e.to_string())?;
            let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            self.asked += 1;
            let features = design["features"].as_array().unwrap();
            let timeline: Vec<Value> = features.iter().map(|f| json!({ "name": f["name"], "error": null })).collect();
            let holds = |component: u64| features.iter().any(|f| f["type"] == "sketch" && f["component"] == component);
            let solid = |component: u64| features.iter().any(|f| f["type"] == "import" && f["component"] == component);
            let bodies = match (design["name"] == "the design", holds(5) && holds(6)) {
                (false, _) => json!([built(8.0, [1.0; 3])]),
                (true, both) => {
                    self.solids.push(features.iter().filter(|f| f["type"] == "import").count());
                    let all = if both { self.beside.clone() } else { json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(27.0, [5.0; 3])]) };
                    let there = [holds(5) || solid(5), holds(6) || solid(6), solid(4)];
                    all.as_array().unwrap().iter().zip(there).filter(|(_, there)| *there).map(|(b, _)| b.clone()).collect()
                }
            };
            Ok(json!({ "timeline": timeline, "parameters": [{ "name": "d2", "value": 2.0 }, { "name": "d2_2", "value": 2.0 }], "bodies": bodies }))
        }
    }

    #[test]
    fn a_history_that_meets_another_in_the_design_costs_the_others_nothing() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
            { "type": "import", "id": 3, "name": "c", "component": 6, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "top", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }, { "id": 6, "name": "c", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }, { "id": 9, "component": 6 }], "assembly": { "id": 11 } });
        let refused = Refusal { code: "feature-kind", what: "Sweep".into(), message: "m".into() };
        let large = json!({ "volume": 27.0, "area": 24.0, "center": [5.0, 5.0, 5.0], "bbox": [[0.0, 0.0, 0.0], [2.0, 2.0, 2.0]] });
        let mut chamfered = a_history();
        chamfered.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[0.0; 3]], distance: "1 mm".into(), second: None, flip: false, body: None });
        let all = |c: &History| vec![import::Candidate { stored: Some(vec![large.clone()]), ..candidate(4, "top", Err(refused.clone())) }, candidate(5, "b", Ok(a_history())), candidate(6, "c", Ok(c.clone()))];
        let ask = |c: &History, beside: Value, keep: bool| {
            let mut host = Meets { beside, asked: 0, solids: Vec::new() };
            let got = history(all(c), &solids, Some(&mut host), keep);
            let about = |k: usize| (got.report["components"][k]["outcome"].as_str().unwrap().to_string(), got.report["components"][k]["what"].as_str().unwrap_or_default().to_string());
            let kinds: Vec<(String, u64)> = got.document.iter().flat_map(|d| d["features"].as_array().unwrap()).map(|f| (f["type"].as_str().unwrap().to_string(), f["component"].as_u64().unwrap())).collect();
            (about(1), about(2), host.asked, kinds)
        };
        let (history_, placed_) = (("history".to_string(), String::new()), ("solids".to_string(), "placed bodies".to_string()));
        // the chamfer of `c` found its edge on the body of `b`, which stands at the same
        // numbers: neither body is as built. `c` keeps its solids, `b` its history, and the
        // design was opened again with `c` before `b`, then without the history of `c`
        // (each alone, then three times)
        let met = json!([built(7.5, [1.0; 3]), built(8.2, [1.0; 3]), built(27.0, [5.0; 3])]);
        let got = ask(&chamfered, met.clone(), false);
        assert_eq!((&got.0, &got.1, got.2), (&history_, &placed_, 5));
        let kinds: Vec<(&str, u64)> = got.3.iter().map(|(t, c)| (t.as_str(), *c)).collect();
        assert_eq!(kinds, [("sketch", 5), ("extrude", 5), ("import", 4), ("import", 6)]);
        // one body elsewhere and no feature that finds anything: its component alone
        let got = ask(&a_history(), json!([built(8.0, [1.0; 3]), built(8.0, [9.0; 3]), built(27.0, [5.0; 3])]), false);
        assert_eq!((&got.0, &got.1, got.2), (&history_, &placed_, 4));
        // every history astray: every component keeps its solids
        let got = ask(&a_history(), met.clone(), false);
        assert_eq!((&got.0, &got.1, got.2), (&placed_, &placed_, 3));
        assert!(got.3.is_empty());
        // the option keeps them all, named
        let got = ask(&chamfered, met.clone(), true);
        assert_eq!((got.0, got.1, got.2), (("history".to_string(), "placed bodies".to_string()), ("history".to_string(), "placed bodies".to_string()), 3));

        // a component with sheet metal is written behind the others, and reported in its place
        let mut sheet = a_history();
        let rule = crate::history::SheetRule { name: "Steel".into(), thickness: 2.0, radius: 2.0, relief: [2.0, 1.0], corner: 8.0, k: None, gap: 0.5 };
        sheet.features.push(Feature::Sheet { name: "Face1".into(), sketch: 0, from: crate::history::SheetFrom::Points(vec![]), flip: false, rule, bodies: vec![] });
        let mut parts = all(&a_history());
        parts[1] = candidate(5, "b", Ok(sheet));
        let got = history(parts, &solids, Some(&mut Meets { beside: met.clone(), asked: 0, solids: Vec::new() }), true);
        let written: Vec<u64> = got.document.unwrap()["features"].as_array().unwrap().iter().filter(|f| f["type"] == "extrude").map(|f| f["component"].as_u64().unwrap()).collect();
        assert_eq!((written, &got.report["components"][1]["name"]), (vec![6, 5], &json!("b")));

        // more solids of other components than one design of the check holds: which history
        // gives way is found without them, and the history left names nothing, so that
        // opening is the last; with few solids the design is whole each time
        let small = Batch { bytes: 2, bodies: 500 };
        for (most, solids_opened) in [(small, vec![0, 0, 0]), (Batch::DESIGN, vec![1, 1, 2])] {
            let mut host = Meets { beside: met.clone(), asked: 0, solids: Vec::new() };
            let got = history_within(all(&chamfered), &solids, Some(&mut host), false, &most);
            assert_eq!((&got.report["components"][1]["outcome"], &got.report["components"][2]["what"]), (&json!("history"), &json!("placed bodies")));
            assert_eq!(host.solids, solids_opened);
        }
        // a history that is as built alone only when it is written before the other: both
        // are kept, in that order, and the report has the components in the file's order
        struct First(Meets);
        impl Host for First {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut written = Vec::new();
                design(&mut written).map_err(|e| e.to_string())?;
                let d: Value = serde_json::from_slice(&written).map_err(|e| e.to_string())?;
                let mut reply = self.0.look(&mut |out| out.write_all(&written))?;
                let at = |c: u64| d["features"].as_array().unwrap().iter().position(|f| f["component"] == c && f["type"] == "extrude");
                if at(6) < at(5) && at(6).is_some() {
                    reply["bodies"] = json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(27.0, [5.0; 3])]);
                }
                Ok(reply)
            }
        }
        let mut host = First(Meets { beside: met.clone(), asked: 0, solids: Vec::new() });
        let got = history(all(&chamfered), &solids, Some(&mut host), false);
        assert_eq!((&got.report["components_history"], host.0.asked), (&json!(2), 4));
        let order: Vec<&Value> = got.report["components"].as_array().unwrap().iter().map(|c| &c["component"]).collect();
        assert_eq!(order, [4, 5, 6]);
        let written: Vec<u64> = got.document.unwrap()["features"].as_array().unwrap().iter().map(|f| f["component"].as_u64().unwrap()).collect();
        assert_eq!(written, [6, 6, 6, 5, 5, 4]);
        // histories that stand among themselves, one with a chamfer: once without the
        // solids, then once whole, as the design is handed over
        let mut host = Meets { beside: json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(27.0, [5.0; 3])]), asked: 0, solids: Vec::new() };
        let got = history_within(all(&chamfered), &solids, Some(&mut host), false, &small);
        assert_eq!((&got.report["components_history"], &host.solids), (&json!(2), &vec![0, 1]));
        // what only the whole design shows still costs the histories: nothing is handed
        // over on the word of the opening without the solids
        struct Whole(Meets);
        impl Host for Whole {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut reply = self.0.look(design)?;
                // (the solids measured again, alone, are the stored ones)
                if reply["bodies"].as_array().is_some_and(|b| b.len() == 3) {
                    reply["bodies"][2] = built(26.0, [5.0; 3]);
                }
                Ok(reply)
            }
        }
        let mut host = Whole(Meets { beside: json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3]), built(27.0, [5.0; 3])]), asked: 0, solids: Vec::new() });
        let got = history_within(all(&chamfered), &solids, Some(&mut host), false, &small);
        assert_eq!((&got.report["components_history"], &got.report["components"][1]["what"]), (&json!(0), &json!("bodies of other components")));
        assert!(got.document.is_none());
    }

    /// `ba_drive_units.f3d`, `M5 Heat Set`: measured as written by the check, healed in the
    /// design, the area another by 4.5e-5.
    #[test]
    fn a_solid_healed_since_it_was_measured_costs_no_history_and_a_changed_one_does() {
        /// One history of a body of 8 mm³ beside the solids of components 4 (27 mm³) and 6
        /// (64 mm³), as SolidCraft gives them: in the design with the history, and without it.
        struct Heals {
            beside: [Value; 2],
            alone: [Value; 2],
            /// The components of the solids in each opening without the history.
            again: Vec<Vec<u64>>,
        }
        impl Host for Heals {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                let history = features.iter().any(|f| f["type"] == "sketch");
                let of: Vec<u64> = features.iter().filter(|f| f["type"] == "import").map(|f| f["component"].as_u64().unwrap()).collect();
                let from = if history { &self.beside } else { &self.alone };
                let mut bodies: Vec<Value> = of.iter().map(|c| from[usize::from(*c == 6)].clone()).collect();
                if history {
                    bodies.push(built(8.0, [1.0; 3]));
                } else {
                    self.again.push(of);
                }
                Ok(json!({ "timeline": [], "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": bodies }))
            }
        }
        let import = |id: u64, c: u64| json!({ "type": "import", "id": id, "name": "solid", "component": c, "step": "ISO" });
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [import(1, 4), import(2, 5), import(3, 6)],
            "components": [{ "id": 4, "name": "a", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }, { "id": 6, "name": "c", "parent": 4 }],
            "occurrences": [{ "id": 7, "component": 5 }] });
        let refused = Refusal { code: "feature-kind", what: "Sweep".into(), message: "m".into() };
        let solid = |volume: f64, at: f64| json!({ "volume": volume, "area": 24.0, "center": [at, at, at], "bbox": [[0.0, 0.0, 0.0], [2.0, 2.0, 2.0]] });
        let body = |volume: f64, area: f64, at: f64| {
            let mut b = built(volume, [at; 3]);
            b["area_mm2"] = json!(area);
            b
        };
        let ask = |beside: [Value; 2], alone: [Value; 2]| {
            let mut host = Heals { beside, alone, again: Vec::new() };
            let all = vec![
                import::Candidate { stored: Some(vec![solid(27.0, 5.0)]), ..candidate(4, "a", Err(refused.clone())) },
                candidate(5, "b", Ok(a_history())),
                import::Candidate { stored: Some(vec![solid(64.0, 9.0)]), ..candidate(6, "c", Err(refused.clone())) },
            ];
            let got = history(all, &solids, Some(&mut host), false);
            (got.report["components"][1]["outcome"].as_str().unwrap().to_string(), got.report["solids_measured_again"].clone(), host.again, got.document.is_some())
        };
        let (written, healed, other) = (body(27.0, 24.0, 5.0), body(27.0, 24.001, 5.0), body(64.0, 24.0, 9.0));
        // as measured: nothing is asked again
        assert_eq!(ask([written.clone(), other.clone()], [written.clone(), other.clone()]), ("history".into(), Value::Null, vec![], true));
        // healed since: only that component is measured again, without the history
        assert_eq!(ask([healed.clone(), other.clone()], [healed.clone(), other.clone()]), ("history".into(), json!(["a"]), vec![vec![4]], true));
        // changed by the history: not the solid measured again either, healed or not, and so
        // for a solid moved and for one solid of two
        let lost = |again: &[&str], of: &[u64]| ("solids".to_string(), json!(again), vec![of.to_vec()], false);
        for alone in [&written, &healed] {
            assert_eq!(ask([body(26.0, 24.001, 5.0), other.clone()], [alone.clone(), other.clone()]), lost(&["a"], &[4]));
            assert_eq!(ask([body(27.0, 24.001, 5.1), other.clone()], [alone.clone(), other.clone()]), lost(&["a"], &[4]));
            assert_eq!(ask([healed.clone(), body(63.0, 24.0, 9.0)], [alone.clone(), other.clone()]), lost(&["a", "c"], &[4, 6]));
        }
    }

    #[test]
    fn every_import_solidcraft_warns_of_in_the_design_gives_way_in_one_opening() {
        /// Warns of each base feature in a design of several histories, and refuses its
        /// chamfer for `also`; builds a body of 8 mm³ for each extrude, that of `d` elsewhere
        /// until it is written first.
        struct Warns {
            also: Option<&'static str>,
            /// `d` stands nowhere, first or not.
            astray: bool,
            opened: Vec<Vec<u64>>,
            /// How many exact solids each of these openings held.
            solids: Vec<usize>,
        }
        impl Host for Warns {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                let made: Vec<u64> = features.iter().filter(|f| f["type"] == "extrude").map(|f| f["component"].as_u64().unwrap()).collect();
                let whole = design["components"].as_array().unwrap().len() > 1;
                let timeline: Vec<Value> = features.iter().map(|f| match (f["type"] == "import", whole) {
                    (true, true) if f["name"] == "Base Feature1" => json!({ "type": "BaseFeature", "name": f["name"], "warning": "healed SMLib's check failures" }),
                    (true, _) => json!({ "type": "BaseFeature", "name": f["name"] }),
                    (_, true) if f["type"] == "chamfer" => json!({ "type": "ChamferFeature", "name": f["name"], "error": self.also }),
                    _ => json!({ "type": "Other", "name": f["name"] }),
                }).collect();
                let stands = |c: &u64| !whole || *c != 7 || made[0] == 7 && !self.astray;
                let bodies: Vec<Value> = made.iter().map(|c| built(8.0, if stands(c) { [1.0; 3] } else { [9.0; 3] })).chain(
                    features.iter().filter(|f| f["type"] == "import" && f["name"] != "Base Feature1").map(|_| built(8.0, [1.0; 3]))).collect();
                let parameters: Vec<Value> = design["params"].as_array().unwrap().iter().map(|p| json!({ "name": p["name"], "value": 2.0 })).collect();
                if whole {
                    self.solids.push(features.iter().filter(|f| f["type"] == "import" && f["name"] != "Base Feature1").count());
                    self.opened.push(made);
                }
                Ok(json!({ "timeline": timeline, "parameters": parameters, "bodies": bodies }))
            }
        }
        let imports: Vec<Value> = [4, 5, 6, 7].map(|c| json!({ "type": "import", "id": c - 3, "name": "solid", "component": c, "step": "ISO" })).into();
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [],
            "features": imports,
            "components": [{ "id": 4, "name": "a", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }, { "id": 6, "name": "c", "parent": 4 }, { "id": 7, "name": "d", "parent": 4 }],
            "occurrences": [{ "id": 8, "component": 4 }, { "id": 9, "component": 5 }, { "id": 10, "component": 6 }, { "id": 11, "component": 7 }], "assembly": { "id": 12 } });
        let mut based = a_history();
        based.features.insert(0, Feature::Base { name: "Base Feature1".into(), body: 1, kept: None, step: "ISO".into(), surfaces: [0; 2], named: None });
        if let Some(Feature::Extrude { sketch, .. }) = based.features.last_mut() {
            *sketch = 1;
        }
        let mut chamfered = a_history();
        chamfered.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[0.0; 3]], distance: "1 mm".into(), second: None, flip: false, body: None });
        let all = || vec![candidate(4, "a", Ok(a_history())), candidate(5, "b", Ok(based.clone())), candidate(6, "c", Ok(based.clone())), candidate(7, "d", Ok(chamfered.clone()))];
        // both imports give way at once, and the history not as built is moved in front in
        // the same step
        let mut host = Warns { also: None, astray: false, opened: Vec::new(), solids: Vec::new() };
        let got = history(all(), &solids, Some(&mut host), false);
        let reasons = |got: &Historied| got.report["components"].as_array().unwrap().iter().map(|c| c["reason"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        assert_eq!(host.opened, [vec![4, 5, 6, 7], vec![7, 4]]);
        assert_eq!(reasons(&got), ["", "history-rebuild", "history-rebuild", ""]);
        // a feature refused behind them may be so for a feature before it: it is asked again
        // without the imports, then once with its component in front, and then costs that one
        let mut host = Warns { also: Some("no edge at"), astray: false, opened: Vec::new(), solids: Vec::new() };
        let mut named = all();
        for (k, users) in [(0, &["both"][..]), (3, &["both", "thread", "width"][..])] {
            if let Ok(h) = &mut named[k].history {
                h.users = users.iter().map(|u| u.to_string()).collect();
            }
        }
        let got = history(named, &solids, Some(&mut host), false);
        assert_eq!(host.opened, [vec![4, 5, 6, 7], vec![4, 7], vec![7, 4], vec![4]]);
        assert_eq!(reasons(&got), ["", "history-rebuild", "history-rebuild", "history-rebuild"]);
        // the user parameters that only the one that gave way was given are named
        let gone = got.report["loss"].as_array().unwrap().iter().find(|l| l["code"] == "parameters-with-history").unwrap();
        assert_eq!(gone["count"], 2);
        assert!(gone["message"].as_str().unwrap().ends_with("(thread, width)"));
        // many solids beside them: one that stands nowhere gives way, and the next opening is
        // the whole design although the histories left name an edge (the two bodies are
        // alike, so the first of them has the one that is there: each is written in front)
        let mut host = Warns { also: None, astray: true, opened: Vec::new(), solids: Vec::new() };
        let mut all = all();
        all[0] = candidate(4, "a", Ok(chamfered.clone()));
        let got = history_within(all, &solids, Some(&mut host), false, &Batch { bytes: 2, bodies: 500 });
        assert_eq!(host.opened, [vec![4, 5, 6, 7], vec![7, 4], vec![4, 7], vec![4]]);
        assert_eq!(host.solids, [0, 0, 0, 3]);
        assert_eq!(reasons(&got), ["", "history-rebuild", "history-rebuild", "history-differs"]);
    }

    #[test]
    fn a_history_the_design_does_not_open_with_is_written_first_once() {
        /// Does not open a design of several histories unless `d`, or for `never` no order
        /// at all, is written first; `opens`: opens it with the failure on the feature, as
        /// the plugin is told it.
        struct Refuses {
            never: bool,
            opens: bool,
            opened: Vec<Vec<u64>>,
        }
        impl Host for Refuses {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                let made: Vec<u64> = features.iter().filter(|f| f["type"] == "extrude").map(|f| f["component"].as_u64().unwrap()).collect();
                let mut error = Value::Null;
                if design["components"].as_array().unwrap().len() > 1 {
                    self.opened.push(made.clone());
                    if made.contains(&7) && (self.never || made[0] != 7) {
                        if !self.opens {
                            return Err("Chamfer1: invalid input: no edge at [0, 0, 0]".into());
                        }
                        error = json!("invalid input: no edge at [0, 0, 0]");
                    }
                }
                let timeline: Vec<Value> = features.iter().map(|f| json!({ "type": "Other", "name": f["name"], "error": if f["name"] == "Chamfer1" { error.clone() } else { Value::Null } })).collect();
                let bodies: Vec<Value> = features.iter().filter(|f| f["type"] == "extrude" || f["type"] == "import").map(|_| built(8.0, [1.0; 3])).collect();
                let parameters: Vec<Value> = design["params"].as_array().unwrap().iter().map(|p| json!({ "name": p["name"], "value": 2.0 })).collect();
                Ok(json!({ "timeline": timeline, "parameters": parameters, "bodies": bodies }))
            }
        }
        let imports: Vec<Value> = [4, 7].map(|c| json!({ "type": "import", "id": c - 3, "name": "solid", "component": c, "step": "ISO" })).into();
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [],
            "features": imports,
            "components": [{ "id": 4, "name": "a", "parent": 0 }, { "id": 7, "name": "d", "parent": 4 }],
            "occurrences": [{ "id": 8, "component": 4 }, { "id": 11, "component": 7 }], "assembly": { "id": 12 } });
        let mut chamfered = a_history();
        chamfered.features.push(Feature::Chamfer { name: "Chamfer1".into(), edges: vec![[0.0; 3]], distance: "1 mm".into(), second: None, flip: false, body: None });
        for (never, opened, reasons) in [(false, vec![vec![4, 7], vec![7, 4]], ["", ""]), (true, vec![vec![4, 7], vec![7, 4], vec![4]], ["", "history-rebuild"])] {
            for opens in [false, true] {
                let mut host = Refuses { never, opens, opened: Vec::new() };
                let got = history(vec![candidate(4, "a", Ok(a_history())), candidate(7, "d", Ok(chamfered.clone()))], &solids, Some(&mut host), false);
                assert_eq!(host.opened, opened);
                let said: Vec<&str> = got.report["components"].as_array().unwrap().iter().map(|c| c["reason"].as_str().unwrap_or("")).collect();
                assert_eq!(said, reasons);
            }
        }
    }

    #[test]
    fn a_history_of_two_coils_is_asked_up_to_the_second_before_the_whole() {
        /// Refuses the first feature for `why`.
        struct Coils {
            why: Option<&'static str>,
            asked: Vec<usize>,
        }
        impl Host for Coils {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let features = design["features"].as_array().unwrap();
                self.asked.push(features.iter().filter(|f| f["type"] == "coil").count());
                let timeline: Vec<Value> = features.iter().enumerate().map(|(k, f)| json!({ "name": f["name"], "error": self.why.filter(|_| k == 0) })).collect();
                Ok(json!({ "timeline": timeline, "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] }))
            }
        }
        let decided = |coils: usize, why| {
            let mut h = a_history();
            let coil = |n| Feature::Coil { name: format!("Thread{n} groove"), body: format!("Thread{n} groove"), sketch: 0, base: [0.0; 3], axis: [0.0, 0.0, 1.0], pitch: 1.0, turns: 9.0 };
            h.features.extend((1..=coils).map(coil));
            let mut host = Coils { why, asked: Vec::new() };
            let got = decide(candidate(1, "Part", Ok(h)), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            (got.about["message"].as_str().unwrap_or_default().to_string(), host.asked)
        };
        let refused = Some("invalid input: no face at [1, 1, 2]");
        let one = decided(1, refused);
        assert_eq!(one.1, [1]);
        // the same words, and no second coil built
        assert_eq!(decided(3, refused), (one.0, vec![1]));
        assert_eq!(decided(3, None), (String::new(), vec![1, 3]));
    }

    #[test]
    fn a_history_of_many_moved_faces_is_asked_up_to_the_first_before_the_whole() {
        /// Refuses each moved face for `why`.
        struct Moves {
            why: Option<&'static str>,
            asked: Vec<usize>,
        }
        impl Host for Moves {
            fn look(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
                let mut bytes = Vec::new();
                design(&mut bytes).map_err(|e| e.to_string())?;
                let design: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                let moves: Vec<&Value> = design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "transform_face").collect();
                self.asked.push(moves.len());
                let timeline: Vec<Value> = moves.iter().map(|f| json!({ "name": f["name"], "error": self.why })).collect();
                Ok(json!({ "timeline": timeline, "parameters": [{ "name": "d2", "value": 2.0 }], "bodies": [built(8.0, [1.0; 3])] }))
            }
        }
        let moved = autodesk_core::moved::FaceMotion { face: [1.0, 1.0, 2.0], axis: [0.0, 0.0, 1.0], angle: 0.0, translate: [0.0, 0.0, 1.0] };
        let decided = |faces: usize, why| {
            let mut h = a_history();
            h.features.extend((1..=faces).map(|n| Feature::MoveFace { name: format!("MoveFace1 ({n})"), body: "Body 7".into(), moved: moved.clone() }));
            let mut host = Moves { why, asked: Vec::new() };
            let got = decide(candidate(1, "Part", Ok(h)), &Value::Null, &mut Some(&mut host as &mut dyn Host), false);
            (got.about["message"].as_str().unwrap_or_default().to_string(), host.asked)
        };
        let refused = Some("the offset is refused");
        let few = decided(MANY_MOVED_FACES, refused);
        assert_eq!(few.1, [MANY_MOVED_FACES]);
        // the same words from the first of them alone
        assert_eq!(decided(MANY_MOVED_FACES + 1, refused), (few.0, vec![1]));
        assert_eq!(decided(17, None), (String::new(), vec![1, 17]));
        // a face not found is looked for on the other piece, all of them at once
        assert_eq!(decided(17, Some("invalid input: no face at [1, 1, 2]")).1, [1, 17, 17]);
    }

    #[test]
    fn many_solids_of_other_components_are_not_opened_again_for_histories_that_cannot_meet_them() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "top", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }], "assembly": { "id": 11 } });
        let refused = Refusal { code: "feature-kind", what: "Fillet".into(), message: "m".into() };
        let all = |h: History| vec![candidate(4, "top", Err(refused.clone())), candidate(5, "b", Ok(h))];
        let (one, two) = (json!([built(8.0, [1.0; 3])]), json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3])]));
        let mut host = Builds { bodies: one.clone(), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: Some(one.clone()), asked: 0, last: Value::Null, fails: None };
        let (small, enough) = (Batch { bytes: 2, bodies: 500 }, Batch { bytes: 3, bodies: 500 });
        let imports = |design: &Value| design["features"].as_array().unwrap().iter().filter(|f| f["type"] == "import").count();

        // the histories alone, in all the components and places; handed over with the solid
        let got = history_within(all(a_history()), &solids, Some(&mut host), false, &small);
        assert_eq!((&got.report["components_history"], &got.report["checked"], host.asked), (&json!(1), &json!(true), 2));
        assert_eq!(imports(&host.last), 0);
        assert_eq!((&host.last["components"], &host.last["occurrences"]), (&solids["components"], &solids["occurrences"]));
        assert_eq!(imports(&got.document.unwrap()), 1);
        // a body more there is the histories', and one elsewhere is not theirs
        for wrong in [two.clone(), json!([built(8.0, [2.0, 1.0, 1.0])])] {
            host.whole = Some(wrong);
            let got = history_within(all(a_history()), &solids, Some(&mut host), false, &small);
            assert_eq!((&got.report["components_history"], &got.report["components"][1]["what"]), (&json!(0), &json!("placed bodies")));
        }
        // few solids: the design as handed over (a feature that finds a face by a point:
        // `a_history_that_meets_another_in_the_design_costs_the_others_nothing`)
        host.whole = Some(two);
        let got = history_within(all(a_history()), &solids, Some(&mut host), false, &enough);
        assert_eq!(got.report["components_history"], 1);
        assert_eq!(host.last, got.document.unwrap());
    }

    #[test]
    fn a_component_of_base_features_only_is_counted_apart_and_blocks_nothing() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "top", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }], "assembly": { "id": 11 } });
        let base = Refusal { code: crate::history::BASE_ONLY, what: String::new(), message: "the timeline holds base features only".into() };
        let checked = Checked { outcome: Outcome::Checked, staged: 0, bytes_staged: 0, confirmed: 2, not_confirmed: 0 };
        let codes = |told: &Value| -> Vec<String> { told["items"].as_array().unwrap().iter().map(|i| format!("{} {}", i["severity"].as_str().unwrap(), i["code"].as_str().unwrap())).collect() };
        // beside a history: the design is its history, the base component is named apart
        let whole = json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3])]);
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: Some(whole), asked: 0, last: Value::Null, fails: None };
        let got = history(vec![candidate(4, "top", Err(base.clone())), candidate(5, "b", Ok(a_history()))], &solids, Some(&mut host), false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("history"), &json!(true), &Value::Null));
        assert_eq!((&got.report["components_history"], &got.report["components_base"], &got.report["components_solids"]), (&json!(1), &json!(1), &json!(0)));
        assert_eq!((&got.report["components"][0]["outcome"], &got.report["components"][0]["reason"]), (&json!("base"), &json!("base-features-only")));
        let features = got.document.unwrap()["features"].as_array().unwrap().clone();
        let said: Vec<(&str, u64)> = features.iter().map(|f| (f["type"].as_str().unwrap(), f["component"].as_u64().unwrap())).collect();
        assert_eq!(said, [("sketch", 5), ("extrude", 5), ("import", 4)]);
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info history-checked", "degraded sketch-fixed", "info base-features"]);
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design with the feature history of 1 of 2 components"), "{}", said["summary"]);
        // nothing else: the exact solids, and nothing is called lost
        let got = history(vec![candidate(4, "top", Err(base.clone())), candidate(5, "b", Err(base))], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["components_base"], &got.report["components_solids"]), (&json!("solids"), &json!("base-features-only"), &json!(2), &json!(0)));
        assert!(got.document.is_none());
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info base-features"]);
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design as exact solids, bodies without history in Fusion"));
        // a design that stores no history is no refusal either: said once for the file, with
        // its components and designs counted, beside a history and alone
        let none = || Refusal { code: crate::history::NO_HISTORY, what: String::new(), message: "the Fusion design stores no feature history".into() };
        let of = |component: u64, name: &str, design: usize| import::Candidate { design, ..candidate(component, name, Err(none())) };
        let whole = json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3])]);
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: Some(whole), asked: 0, last: Value::Null, fails: None };
        let got = history(vec![of(4, "top", 2), candidate(5, "b", Ok(a_history()))], &solids, Some(&mut host), false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["components_history"], &got.report["components_no_history"], &got.report["components_solids"]), (&json!("history"), &Value::Null, &json!(1), &json!(1), &json!(0)));
        assert_eq!((&got.report["components"][0]["outcome"], &got.report["components"][0]["reason"], &got.report["components"][0]["design"]), (&json!("no-history"), &json!("no-history"), &json!(2)));
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info history-checked", "degraded sketch-fixed", "info no-history"]);
        assert!(said["items"][2]["message"].as_str().unwrap().starts_with("The Fusion design of 1 component stores no feature history"), "{}", said["items"][2]["message"]);
        let got = history(vec![of(4, "top", 0), of(5, "b", 1)], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["components_no_history"], &got.report["components_base"], &got.report["components_solids"]), (&json!("solids"), &json!("no-history"), &json!(2), &json!(0), &json!(0)));
        assert!(got.document.is_none());
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info no-history"]);
        assert_eq!(said["items"][0]["subject"], "2 components");
        assert!(said["items"][0]["message"].as_str().unwrap().starts_with("The 2 Fusion designs of the archive store no feature history"), "{}", said["items"][0]["message"]);
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design as exact solids, the Fusion design stores no feature history"));
        // beside a component that is refused: the refusal is the file's reason, the item is there
        let refused = Refusal { code: "feature-kind", what: "Sweep".into(), message: "m".into() };
        let got = history(vec![of(4, "top", 1), candidate(5, "b", Err(refused))], &solids, None, false);
        assert_eq!((&got.report["reason"], &got.report["components_no_history"], &got.report["components_solids"]), (&json!("feature-kind"), &json!(1), &json!(1)));
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["dropped exact-solids", "info no-history"]);
        // a component of such a design without a solid body is no timeline left out
        let empty = import::Candidate { bodies: 0, stored: Some(vec![]), ..of(4, "top", 0) };
        let got = history(vec![empty, of(5, "b", 0)], &solids, None, false);
        assert_eq!((&got.report["timelines_without_solid"], &got.report["components_no_history"]), (&json!([]), &json!(1)));
        // derived bodies are base features too, and named with what they are copies of
        let derived = Refusal { code: crate::history::BASE_ONLY, what: "derived: copies of bodies of another design".into(), message: String::new() };
        let got = history(vec![candidate(4, "top", Err(derived.clone())), candidate(5, "b", Err(derived))], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["components_base"]), (&json!("solids"), &json!(2)));
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info base-features", "info derived-bodies"]);
        let item = said["items"][1].to_string();
        assert!(item.contains("2 components hold") && item.contains("copies of bodies of another design: top, b"), "{item}");
    }

    #[test]
    fn a_component_of_forms_only_is_counted_apart_and_the_report_says_its_shape_cannot_be_edited() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "top", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }], "assembly": { "id": 11 } });
        let forms = Refusal { code: crate::history::FORMS_ONLY, what: String::new(), message: "the timeline holds Forms only".into() };
        let base = Refusal { code: crate::history::BASE_ONLY, what: String::new(), message: "the timeline holds base features only".into() };
        let checked = Checked { outcome: Outcome::Checked, staged: 0, bytes_staged: 0, confirmed: 2, not_confirmed: 0 };
        let codes = |told: &Value| -> Vec<String> { told["items"].as_array().unwrap().iter().map(|i| format!("{} {}", i["severity"].as_str().unwrap(), i["code"].as_str().unwrap())).collect() };
        let cannot = |told: &Value, at: usize| told["items"][at]["message"].as_str().unwrap().contains("shape cannot be edited");
        // beside a history: no history kept and none lost, its solids stay, and it is said
        let whole = json!([built(8.0, [1.0; 3]), built(8.0, [1.0; 3])]);
        let mut host = Builds { bodies: json!([built(8.0, [1.0; 3])]), parameters: json!([{ "name": "d2", "value": 2.0 }]), error: None, whole: Some(whole), asked: 0, last: Value::Null, fails: None };
        let got = history(vec![candidate(4, "top", Err(forms.clone())), candidate(5, "b", Ok(a_history()))], &solids, Some(&mut host), false);
        assert_eq!((&got.report["outcome"], &got.report["checked"], &got.report["reason"]), (&json!("history"), &json!(true), &Value::Null));
        assert_eq!((&got.report["components_history"], &got.report["components_base"], &got.report["components_solids"]), (&json!(1), &json!(1), &json!(0)));
        assert_eq!((&got.report["components"][0]["outcome"], &got.report["components"][0]["reason"]), (&json!("base"), &json!("forms-only")));
        let features = got.document.unwrap()["features"].as_array().unwrap().clone();
        let said: Vec<(&str, u64)> = features.iter().map(|f| (f["type"].as_str().unwrap(), f["component"].as_u64().unwrap())).collect();
        assert_eq!(said, [("sketch", 5), ("extrude", 5), ("import", 4)]);
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info history-checked", "degraded sketch-fixed", "degraded forms-only"]);
        assert!(cannot(&said, 2) && said["items"][2]["message"].as_str().unwrap().ends_with(": top"), "{}", said["items"][2]["message"]);
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design with the feature history of 1 of 2 components, checked against the stored solids, the others bodies of Forms, not editable"), "{}", said["summary"]);
        // nothing else: the exact solids, no history counted, and the report says why
        let got = history(vec![candidate(4, "top", Err(forms.clone())), candidate(5, "b", Err(forms.clone()))], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["reason"], &got.report["components_history"], &got.report["components_base"], &got.report["components_solids"]), (&json!("solids"), &json!("forms-only"), &json!(0), &json!(2), &json!(0)));
        assert!(got.document.is_none());
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["degraded forms-only"]);
        assert!(cannot(&said, 0), "{}", said["items"][0]["message"]);
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design as exact solids, bodies of Forms, not editable"), "{}", said["summary"]);
        // beside a component of base features only: each said by its own words
        let got = history(vec![candidate(4, "top", Err(base)), candidate(5, "b", Err(forms))], &solids, None, false);
        assert_eq!((&got.report["outcome"], &got.report["components_base"], &got.report["components_solids"]), (&json!("solids"), &json!(2), &json!(0)));
        let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
        assert_eq!(codes(&said), ["info base-features", "degraded forms-only"]);
        assert!(!cannot(&said, 0) && cannot(&said, 1));
        assert!(said["summary"].as_str().unwrap().starts_with("Fusion design as exact solids, bodies without history in Fusion or of Forms"), "{}", said["summary"]);
    }

    #[test]
    fn a_layer_of_a_pcb_layout_is_counted_apart_and_the_report_says_it_cannot_be_edited() {
        let solids = json!({ "format": design::FORMAT, "name": "the design", "params": [], "features": [
            { "type": "import", "id": 1, "name": "a", "component": 4, "step": "ISO" },
            { "type": "import", "id": 2, "name": "b", "component": 5, "step": "ISO" },
        ], "components": [{ "id": 4, "name": "1-copper", "parent": 0 }, { "id": 5, "name": "b", "parent": 4 }],
           "occurrences": [{ "id": 7, "component": 4 }, { "id": 8, "component": 5 }], "assembly": { "id": 11 } });
        let layer = Refusal { code: crate::history::LAYERS_ONLY, what: String::new(), message: "a layer only".into() };
        let other = |code: &'static str| Refusal { code, what: String::new(), message: "nothing to rebuild".into() };
        let checked = Checked { outcome: Outcome::Checked, staged: 0, bytes_staged: 0, confirmed: 2, not_confirmed: 0 };
        for (beside, codes, summary) in [
            (crate::history::LAYERS_ONLY, &["pcb-layers-only"][..], "layers of a PCB layout, not editable"),
            (crate::history::BASE_ONLY, &["base-features", "pcb-layers-only"], "bodies without history in Fusion or layers of a PCB layout"),
            (crate::history::FORMS_ONLY, &["forms-only", "pcb-layers-only"], "bodies of Forms and layers of a PCB layout, not editable"),
        ] {
            let got = history(vec![candidate(4, "1-copper", Err(layer.clone())), candidate(5, "b", Err(other(beside)))], &solids, None, false);
            assert_eq!((&got.report["outcome"], &got.report["components_base"], &got.report["components_solids"]), (&json!("solids"), &json!(2), &json!(0)));
            let said = told(&json!({ "history": got.report, "totals": {}, "loss": [] }), &checked);
            let items = said["items"].as_array().unwrap();
            assert_eq!(items.iter().map(|i| i["code"].as_str().unwrap()).collect::<Vec<_>>(), codes);
            let last = items.last().unwrap();
            assert!(last["severity"] == "degraded" && last["message"].as_str().unwrap().contains("cannot be edited: 1-copper"), "{last}");
            assert!(said["summary"].as_str().unwrap().starts_with(&format!("Fusion design as exact solids, {summary}")), "{}", said["summary"]);
        }
    }
}
