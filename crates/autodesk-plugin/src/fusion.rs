//! The plugin opens a Fusion file (`.f3d`, `.f3z`; docs/fusion/MAPPING.md "The plugin's
//! loop"): its exact solids, each confirmed by SolidCraft in the host (`evaluate`) before
//! the design is handed over. The work is
//! `fusion_core::selfcheck`, shared with `autodesk2sc FILE.f3d --as-plugin`; this file gives
//! it the host. A `.f3z` holds its member designs itself, so nothing is read beside the file.

use std::io::Write;

use fusion_core::selfcheck::{self, Listed, Route, Stepped};
use serde_json::{json, Value};

use crate::assembly::{memory_now, Pieces};
use crate::craft::plugin::types::PluginError;
use crate::craft::plugin::{control, design, evaluate, log};
use crate::exports::craft::plugin::importer::FileInfo;
use crate::{beyond_memory, measure_bodies, read_file, refuse, run};

/// The host's `evaluate` interface as the check's host: the bodies' design is staged in
/// pieces and opened once, its features and its bodies are asked.
#[derive(Default)]
struct Evaluate {
    refused: selfcheck::Refused,
    /// The design stepped through last, by the hash of its text, while it is staged.
    staged: Option<u64>,
}

impl Evaluate {
    /// [`stage`], and no design stepped through is staged any more.
    fn stage(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<(), String> {
        self.staged = None;
        stage(design)
    }
}

/// The hash of the text `design` writes.
fn text_of(design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Option<u64> {
    use std::hash::Hasher;
    let mut bytes = Vec::new();
    design(&mut bytes).ok()?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    hash.write(&bytes);
    Some(hash.finish())
}

/// Stages the design that `design` writes in place of the one before.
fn stage(design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<(), String> {
    evaluate::reset();
    let mut pieces = Pieces::new(|piece| evaluate::stage(piece).map_err(|e| format!("{e:?}")));
    design(&mut pieces).map_err(|e| e.to_string())?;
    pieces.end().map(|_| ())
}

/// What `command` lists under `key` for each body of the staged design, by the body's name.
fn of_each_body(command: &str, key: &str) -> Result<Vec<(String, Vec<Value>)>, String> {
    let mut out = Vec::new();
    for body in measure_bodies()? {
        let name = body["name"].as_str().unwrap_or_default();
        let mut reply = run(command, &json!({ "body": name }).to_string())?;
        if let Value::Array(all) = reply[key].take() {
            out.push((name.to_string(), all));
        }
    }
    Ok(out)
}

/// What `document.inspect` says of the staged design's timeline.
fn inspected() -> Result<Value, String> {
    run("document.inspect", r#"{"bodies":false,"sketches":false}"#)
}

/// What [`selfcheck::Host::look`] gives of the staged design, of which `document.inspect` says
/// `features`.
fn looked(mut features: Value) -> Result<Value, String> {
    selfcheck::all_words(&mut features);
    let bodies = measure_bodies()?;
    Ok(json!({ "timeline": features["timeline"].take(), "parameters": features["parameters"].take(), "bodies": bodies, "repair": features["repair"].take() }))
}

impl selfcheck::Host for Evaluate {
    fn look(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Value, String> {
        self.stage(design)?;
        looked(inspected()?)
    }

    fn stepped(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, features: usize, silent: usize) -> Option<Stepped> {
        let roll = |_: &mut Self, to: Option<usize>| {
            // the design is opened at its first feature
            if to != Some(1) {
                run("timeline.roll_to", &to.map_or(json!({}), |k| json!({ "position": k })).to_string())?;
            }
            inspected()
        };
        let stepped = self.stage(design).and_then(|()| selfcheck::steps(self, features, silent, roll, |_, reply| looked(reply), Ok));
        self.staged = text_of(design);
        Some(stepped.unwrap_or_else(|e| Stepped::NotSilent(Err(e))))
    }

    fn tried(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, places: &[usize]) -> Option<Vec<Value>> {
        self.stage(design).ok()?;
        // the design is opened at the first of them
        let mut open = true;
        let roll = |to: usize| {
            if !std::mem::take(&mut open) {
                run("timeline.roll_to", &json!({ "position": to }).to_string())?;
            }
            inspected()
        };
        selfcheck::tries(places, roll).ok()
    }

    fn edges_after(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, after: u64) -> Option<Listed> {
        if self.staged.is_none() || self.staged != text_of(design) {
            return None;
        }
        run("timeline.roll_to", &json!({ "feature": after }).to_string()).ok()?;
        of_each_body("model.edges", "edges").ok()
    }

    fn refused(&mut self) -> Option<&mut selfcheck::Refused> {
        Some(&mut self.refused)
    }

    fn repair_now(&mut self) -> Option<Value> {
        let mut features = run("document.inspect", r#"{"bodies":false,"sketches":false}"#).ok()?;
        selfcheck::all_words(&mut features);
        Some(features["repair"].take())
    }

    fn edges(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Vec<(String, Vec<Value>)>, String> {
        self.stage(design)?;
        of_each_body("model.edges", "edges")
    }

    fn faces(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Vec<(String, Vec<Value>)>, String> {
        self.stage(design)?;
        of_each_body("model.faces", "faces")
    }

    fn rolled(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, after: &[u64]) -> Option<Vec<(Listed, Listed)>> {
        self.stage(design).ok()?;
        let each = after.iter().map(|id| {
            run("timeline.roll_to", &json!({ "feature": id }).to_string()).ok()?;
            Some((of_each_body("model.faces", "faces").ok()?, of_each_body("model.edges", "edges").ok()?))
        });
        each.collect()
    }

    fn cancelled(&mut self) -> bool {
        control::cancelled()
    }
}

/// Imports the Fusion file `file` (the file SolidCraft opened): the design goes to the
/// host, the loss report is returned. `colors`: the option `status_colors`; `keep_history`:
/// the option `content` = `history`.
pub fn import(file: &FileInfo, colors: bool, keep_history: bool) -> Result<String, PluginError> {
    if let Some(why) = beyond_memory(&file.name, file.size) {
        return Err(PluginError::Unsupported(why));
    }
    let data = read_file(file.size, "Reading the file")?;
    let name = match file.name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file.name.as_str(),
    };
    let mut progress = |done: f32, what: &str| {
        control::progress(done, what);
        !control::cancelled()
    };
    let mut host = Evaluate::default();
    let given = selfcheck::import(
        data,
        name,
        Route {
            host: Some(&mut host),
            off: "",
            progress: &mut progress,
            colors,
            keep_history,
        },
    )
    .map_err(|e| match e {
        fusion_core::Error::Unsupported(why) => PluginError::Unsupported(why),
        fusion_core::Error::Unreadable(why) => refuse(
            "file",
            format!("{} cannot be read as a Fusion design ({why})", file.name),
        ),
        fusion_core::Error::Cancelled => PluginError::Cancelled,
    })?;
    evaluate::reset();
    if control::cancelled() {
        return Err(PluginError::Cancelled);
    }
    let bytes = Pieces::new(|piece| design::write(piece).map_err(|e| format!("{e:?}")))
        .document(&given.json)
        .map_err(PluginError::Trap)?;
    drop(given.json);
    // the plugin's memory never shrinks: its size now is its highest
    let mut told = given.told;
    told["details"]["memory_mib"] = json!((memory_now() / 1048576.0 * 10.0).round() / 10.0);
    told["details"]["design_bytes"] = json!(bytes);
    log::log(
        log::Level::Info,
        &format!(
            "Fusion design: {bytes} bytes of design, {} designs staged to check; {}",
            given.checked.staged,
            told["summary"].as_str().unwrap_or("")
        ),
    );
    control::progress(1.0, "Done");
    Ok(told.to_string())
}
