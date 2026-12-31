//! A Fusion file written as a SolidCraft design of its exact solids
//! (`fusion_core::import`, docs/fusion/MAPPING.md "Writing a design"): `autodesk2sc FILE.f3d
//! -o DIR [--no-run | --check-only]`; and as the plugin does it (`--as-plugin`,
//! `fusion_core::selfcheck`, "The plugin's loop").

use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use fusion_core::import;
use fusion_core::selfcheck::{self, Listed, Route, Stepped};
use inventor_core::oracle::Measure;
use serde_json::{json, Value};

use crate::{asked, eval_once, pretty, rebuild_once, Args, Emit};

/// The file a body's STEP is measured from.
const ALONE: &str = "body.alone.step";

/// What SolidCraft measures of the STEP text `step` alone: its reply as text and the seconds
/// it took, or its error, kept with `--cache`.
fn alone(args: &Args, step: &str) -> Result<(Value, f64), String> {
    let folder = &args.outdir;
    let answer = asked(args.cache.as_deref(), folder, "eval timed", step.as_bytes(), || {
        if let Err(e) = std::fs::write(folder.join(ALONE), step) {
            return (json!({ "error": format!("{ALONE}: {e}") }), false);
        }
        let started = Instant::now();
        let (reply, ran) = eval_once(folder, ALONE);
        let seconds = started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(ALONE));
        match reply {
            Ok(reply) => (json!({ "reply": reply, "seconds": seconds }), ran),
            Err(e) => (json!({ "error": e.replace(ALONE, "the body's STEP") }), ran),
        }
    });
    match answer["error"].as_str() {
        Some(e) => Err(e.to_string()),
        None => {
            let reply = serde_json::from_str(answer["reply"].as_str().unwrap_or(""))
                .map_err(|e| e.to_string())?;
            Ok((reply, answer["seconds"].as_f64().unwrap_or(0.0)))
        }
    }
}

/// Whether SolidCraft reads the body as it was written (`selfcheck::confirmed`), with the
/// seconds its measure took.
fn confirmed(reply: &Value, name: &str, solids: usize, faces: usize, seconds: f64) -> Result<Value, String> {
    let mut alone = selfcheck::confirmed(reply, solids, faces)?;
    selfcheck::named_as_design(&mut alone, ALONE.trim_end_matches(".step"), name);
    alone["seconds"] = json!((seconds * 100.0).round() / 100.0);
    Ok(alone)
}

/// `solidcraft-cli` as the check's host on the command line, in place of the plugin's
/// `evaluate`: the design of the bodies is written into `folder` and opened once.
struct CliHost<'a> {
    folder: &'a Path,
    cache: Option<&'a Path>,
    seconds: f64,
    refused: selfcheck::Refused,
    /// The history a feature was refused in last, by its design's text, still open there: asked
    /// whole, when no way to ask again builds, it is not built again up to that feature. A
    /// larger design ends it, for the memory both would take.
    open: Option<(Vec<u8>, Session)>,
}

/// The design in `marked` without the marker behind its first feature, its last key.
fn unmarked(marked: &[u8]) -> Option<Vec<u8>> {
    Some([marked.strip_suffix(br#","marker":1}"#)?, b"}"].concat())
}

/// The answer to a look ([`look_once`]) at the design `session` stopped in, built to its end.
fn looked_on(mut session: Session) -> Option<(Value, bool)> {
    let commands = [("timeline.roll_to", json!({})), ("document.inspect", json!({ "bodies": false })), ("inspect.measure", json!({}))];
    let replies: Option<Vec<Value>> = commands.into_iter().map(|(id, params)| session.command(id, params)).collect();
    let ended = session.close();
    let answer = replies.filter(|r| r[2]["bodies"].is_array()).map(|mut r| looked(r.split_off(1)))?;
    // opened by a script, a design with refused features is an error that lists them
    let refused = |f: &Value| Some(format!("{}: {}", f["name"].as_str()?, f["error"].as_str().filter(|e| !e.is_empty())?));
    let refused: Vec<String> = answer["reply"]["timeline"].as_array()?.iter().filter_map(refused).collect();
    let text = refused.join("\n");
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    Some((if lines.is_empty() { answer } else { json!({ "error": lines.join("; ") }) }, ended))
}

/// The file the bodies' design is staged in.
const STAGED: &str = "bodies.check.json";

/// The answers to `commands`, one for each, on the design `input` in `folder`, or the failure as
/// `{"error": ...}`; and whether SolidCraft ran to its end.
fn answers(folder: &Path, input: &str, commands: &Value) -> (Result<Vec<Value>, Value>, bool) {
    let (script, out) = (format!("{input}.look.json"), format!("{input}.look.out.json"));
    if let Err(e) = std::fs::write(folder.join(&script), commands.to_string()) {
        return (Err(json!({ "error": format!("{script}: {e}") })), false);
    }
    let _ = std::fs::remove_file(folder.join(&out));
    let run = crate::output(Command::new(crate::CLI).current_dir(folder).args([
        "run",
        &script,
        "--in",
        input,
        "--results",
        "--json-out",
        &out,
        "--quiet",
    ]));
    let replies = std::fs::read(folder.join(&out))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let _ = std::fs::remove_file(folder.join(&script));
    let _ = std::fs::remove_file(folder.join(&out));
    let run = match run {
        Ok(run) => run,
        Err(e) => return (Err(json!({ "error": format!("{}: {e}", crate::CLI) })), false),
    };
    let ran = run.status.code().is_some();
    match replies {
        Some(Value::Array(r)) if Some(r.len()) == commands.as_array().map(Vec::len) => (Ok(r), ran),
        _ => (Err(json!({ "error": crate::failure(&run.stderr, &run.stdout) })), ran),
    }
}

/// The features and the bodies of the design `input` in `folder`, as the plugin asks them.
fn look_once(folder: &Path, input: &str) -> (Value, bool) {
    let commands = json!([
        { "command": "document.inspect", "params": { "bodies": false, "sketches": false } },
        { "command": "inspect.measure", "params": {} },
    ]);
    match answers(folder, input, &commands) {
        (Ok(r), ran) => (looked(r), ran),
        (Err(e), ran) => (e, ran),
    }
}

/// The answer to a look from the replies of `document.inspect` and `inspect.measure`.
fn looked(mut r: Vec<Value>) -> Value {
    if r[0].get("timeline").is_none() {
        return json!({ "error": "SolidCraft gives no timeline" });
    }
    selfcheck::all_words(&mut r[0]);
    json!({ "reply": { "timeline": r[0]["timeline"].take(), "parameters": r[0]["parameters"].take(), "bodies": r[1]["bodies"].take(), "repair": r[0]["repair"].take() } })
}

/// `solidcraft-cli mcp` with a design open: one command after another, each answered before the
/// next is chosen. A script (`run`) goes on past a feature that fails, to its last step.
struct Session {
    child: std::process::Child,
    replies: std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
    asked: u64,
}

impl Session {
    fn open(folder: &Path, input: &str) -> Option<Session> {
        use std::process::Stdio;
        let mut child = Command::new(crate::CLI)
            .current_dir(folder)
            .args(["mcp", "--headless", "--in", input])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let replies = std::io::BufRead::lines(std::io::BufReader::new(child.stdout.take()?));
        let mut session = Session { child, replies, asked: 0 };
        let hello = json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "autodesk2sc", "version": env!("CARGO_PKG_VERSION") } });
        session.request("initialize", hello)?;
        session.say(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized", "params": {} }))?;
        Some(session)
    }

    fn say(&mut self, message: &Value) -> Option<()> {
        let to = self.child.stdin.as_mut()?;
        writeln!(to, "{message}").and_then(|()| to.flush()).ok()
    }

    /// The result of `method`; `None` when it is refused or the session ended.
    fn request(&mut self, method: &str, params: Value) -> Option<Value> {
        self.asked += 1;
        self.say(&json!({ "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params }))?;
        loop {
            let mut reply: Value = serde_json::from_str(&self.replies.next()?.ok()?).ok()?;
            if reply["id"] == self.asked {
                return Some(reply["result"].take()).filter(|r| !r.is_null());
            }
        }
    }

    /// The reply of the engine's command `id`.
    fn command(&mut self, id: &str, params: Value) -> Option<Value> {
        let result = self.request("tools/call", json!({ "name": "call_command", "arguments": { "id": id, "params": params } }))?;
        if result["isError"] == true {
            return None;
        }
        serde_json::from_str(result["content"][0]["text"].as_str()?).ok()
    }

    /// Whether the program ended of itself.
    fn close(mut self) -> bool {
        self.end()
    }

    fn end(&mut self) -> bool {
        drop(self.child.stdin.take());
        self.child.wait().is_ok_and(|status| {
            crate::not_ended_by_a_signal(status);
            true
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end();
    }
}

/// [`look_once`] at a design of `features` features whose marker is behind its first, built step
/// by step: `{"silent": ..., "reply" or "error": ...}`. `None`: the session broke off. One that
/// stopped at a refusal is left in `open`.
fn stepped_once(folder: &Path, input: &str, features: usize, silent: usize, open: &mut Option<Session>) -> Option<(Value, bool)> {
    let mut session = Session::open(folder, input)?;
    let broke = || String::from("the session broke off");
    let stepped = selfcheck::steps(
        &mut session,
        features,
        silent,
        |session, to| {
            // the design is opened at its first feature
            if to != Some(1) {
                session.command("timeline.roll_to", to.map_or(json!({}), |k| json!({ "position": k }))).ok_or_else(broke)?;
            }
            // an unknown key, as `sketches` is to it, is refused here
            session.command("document.inspect", json!({ "bodies": false })).ok_or_else(broke)
        },
        |session, reply| Ok(looked(vec![reply, session.command("inspect.measure", json!({})).unwrap_or_default()])),
        |reply| Err(selfcheck::first_refusal(&reply).unwrap_or_default()),
    );
    let refused = matches!(&stepped, Ok(Stepped::Silent(Err(_)) | Stepped::NotSilent(Err(_))));
    let ended = if refused {
        *open = Some(session);
        true
    } else {
        session.close()
    };
    let (silent, reply) = match stepped.ok()? {
        Stepped::Silent(reply) => (true, reply),
        Stepped::NotSilent(reply) => (false, reply.map(|reply| json!({ "reply": { "timeline": reply["timeline"] } }))),
    };
    let mut answer = reply.unwrap_or_else(|why| json!({ "error": why }));
    answer["silent"] = json!(silent);
    // a design that is not measured is asked whole
    (answer["error"].is_string() || !silent || answer["reply"]["bodies"].is_array()).then_some((answer, ended))
}

/// The answers after each of the features at `places` of the design `input` in `folder`, whose
/// marker is behind the first of them ([`selfcheck::tries`]). `None`: the session broke off.
fn tried_once(folder: &Path, input: &str, places: &[usize]) -> Option<(Vec<Value>, bool)> {
    let mut session = Session::open(folder, input)?;
    let broke = || String::from("the session broke off");
    // the design is opened at the first of them
    let mut open = true;
    let replies = selfcheck::tries(places, |to| {
        if !std::mem::take(&mut open) {
            session.command("timeline.roll_to", json!({ "position": to })).ok_or_else(broke)?;
        }
        session.command("document.inspect", json!({ "bodies": false })).ok_or_else(broke)
    });
    let ended = session.close();
    Some((replies.ok()?, ended))
}

/// The edges of each body after the feature `after` of the design open in `session`.
fn edges_after(session: &mut Session, after: u64) -> Option<Listed> {
    session.command("timeline.roll_to", json!({ "feature": after }))?;
    let mut bodies = session.command("inspect.measure", json!({ "names_only": true }))?;
    let mut out = Vec::new();
    for body in bodies["bodies"].as_array_mut()? {
        let mut reply = session.command("model.edges", json!({ "body": body["name"] }))?;
        out.push((body["name"].as_str()?.to_string(), serde_json::from_value(reply["edges"].take()).ok()?));
    }
    Some(out)
}

/// What `command` lists under `key` for each body of the design `input` in `folder`:
/// `[[name, list], ...]`.
fn of_each_body(folder: &Path, input: &str, command: &str, key: &str) -> (Value, bool) {
    let names = json!([{ "command": "inspect.measure", "params": { "names_only": true } }]);
    let (named, ran) = answers(folder, input, &names);
    let bodies = match named {
        Ok(mut r) => r[0]["bodies"].take(),
        Err(e) => return (e, ran),
    };
    let names: Vec<Value> = bodies.as_array().into_iter().flatten().map(|b| b["name"].clone()).collect();
    if names.is_empty() {
        return (json!({ "reply": [] }), ran);
    }
    let commands = names.iter().map(|n| json!({ "command": command, "params": { "body": n } })).collect();
    match answers(folder, input, &commands) {
        (Ok(mut r), ran) => (json!({ "reply": names.iter().zip(&mut r).map(|(n, r)| json!([n, r[key].take()])).collect::<Vec<_>>() }), ran),
        (Err(e), ran) => (e, ran),
    }
}

/// The faces and the edges of each body of the design `input` in `folder` after each of the
/// features `after`: `[[[[name, faces], ...], [[name, edges], ...]], ...]`.
fn rolled_once(folder: &Path, input: &str, after: &[u64]) -> (Value, bool) {
    let roll = |id: &u64| json!({ "command": "timeline.roll_to", "params": { "feature": id } });
    let names = after.iter().flat_map(|id| [roll(id), json!({ "command": "inspect.measure", "params": { "names_only": true } })]).collect();
    let bodies: Vec<Vec<Value>> = match answers(folder, input, &names) {
        (Ok(r), _) => r.iter().skip(1).step_by(2).map(|r| r["bodies"].as_array().into_iter().flatten().map(|b| b["name"].clone()).collect()).collect(),
        (Err(e), ran) => return (e, ran),
    };
    let mut commands = Vec::new();
    for (id, names) in after.iter().zip(&bodies) {
        commands.push(roll(id));
        commands.extend(["model.faces", "model.edges"].iter().flat_map(|c| names.iter().map(move |n| json!({ "command": c, "params": { "body": n } }))));
    }
    let (replies, ran) = answers(folder, input, &Value::Array(commands));
    let mut replies = match replies {
        Ok(r) => r.into_iter(),
        Err(e) => return (e, ran),
    };
    let mut each = Vec::new();
    for names in &bodies {
        replies.next();
        let mut listed = |key: &str| names.iter().zip(replies.by_ref().take(names.len())).map(|(n, mut r)| json!([n, r[key].take()])).collect::<Vec<_>>();
        let faces = listed("faces");
        each.push(json!([faces, listed("edges")]));
    }
    (json!({ "reply": each }), ran)
}

/// Whether an answer lacks what `defects` says of its imports, the remarks a warning leaves out
/// ("(+N more)") and the bodies that need repair: one kept before that was asked for does, and
/// one that names these bodies without the remark.
fn words_missing(answer: &Value) -> bool {
    let warns = |w: &str| w.ends_with(" more)") || w.contains("needs repair");
    let mut timeline = answer["reply"]["timeline"].as_array().into_iter().flatten();
    let repair = &answer["reply"]["repair"];
    if repair.as_array().is_some_and(|r| r.iter().any(Value::is_string)) {
        return true;
    }
    repair.is_null() && timeline.any(|f| f["type"] == "BaseFeature" && f["warning"].as_str().is_some_and(warns))
}

impl CliHost<'_> {
    /// What `command` lists under `key` for each body of `design`, kept as `kind`.
    fn listed(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
        kind: &str,
        command: &str,
        key: &str,
    ) -> Result<Vec<(String, Vec<Value>)>, String> {
        let mut bytes = Vec::new();
        design(&mut bytes).map_err(|e| e.to_string())?;
        let folder = self.folder;
        std::fs::write(folder.join(STAGED), &bytes).map_err(|e| format!("{STAGED}: {e}"))?;
        let started = Instant::now();
        let mut answer = asked(self.cache, folder, kind, &bytes, || of_each_body(folder, STAGED, command, key));
        self.seconds += started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(STAGED));
        match answer["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => serde_json::from_value(answer["reply"].take()).map_err(|e| e.to_string()),
        }
    }
}

impl selfcheck::Host for CliHost<'_> {
    fn look(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Value, String> {
        let mut bytes = Vec::new();
        design(&mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(self.folder.join(STAGED), &bytes).map_err(|e| format!("{STAGED}: {e}"))?;
        let folder = self.folder;
        let started = Instant::now();
        let mut open = None;
        if self.open.as_ref().is_some_and(|(design, _)| *design == bytes || bytes.len() > 2 * design.len()) {
            open = self.open.take().filter(|(design, _)| *design == bytes);
        }
        let mut answer = asked(self.cache, folder, "fusion bodies look", &bytes, || {
            open.and_then(|(_, session)| looked_on(session)).unwrap_or_else(|| look_once(folder, STAGED))
        });
        if words_missing(&answer) {
            answer = asked(self.cache, folder, "fusion bodies look, all defects", &bytes, || {
                look_once(folder, STAGED)
            });
        }
        self.seconds += started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(STAGED));
        match answer["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => Ok(answer["reply"].take()),
        }
    }

    fn stepped(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, features: usize, silent: usize) -> Option<Stepped> {
        let mut bytes = Vec::new();
        design(&mut bytes).ok()?;
        let folder = self.folder;
        std::fs::write(folder.join(STAGED), &bytes).ok()?;
        let started = Instant::now();
        let mut stepped = true;
        let mut open = None;
        let mut answer = asked(self.cache, folder, &format!("fusion bodies look, stepped, {silent} silent"), &bytes, || {
            stepped_once(folder, STAGED, features, silent, &mut open).unwrap_or_else(|| {
                stepped = false;
                (Value::Null, false)
            })
        });
        // one refused before the features that must stand is a way given up
        if let (true, Some(session)) = (answer["silent"] == true, open) {
            self.open = unmarked(&bytes).map(|design| (design, session));
        }
        self.seconds += started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(STAGED));
        // a session that broke off says nothing: the design is opened whole
        stepped.then(|| {
            let reply = match answer["error"].as_str() {
                Some(e) => Err(e.to_string()),
                None => Ok(answer["reply"].take()),
            };
            if answer["silent"] == true { Stepped::Silent(reply) } else { Stepped::NotSilent(reply) }
        })
    }

    fn tried(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, places: &[usize]) -> Option<Vec<Value>> {
        let mut bytes = Vec::new();
        design(&mut bytes).ok()?;
        let folder = self.folder;
        std::fs::write(folder.join(STAGED), &bytes).ok()?;
        let started = Instant::now();
        let mut answer = asked(self.cache, folder, &format!("fusion ways at {places:?}"), &bytes, || match tried_once(folder, STAGED, places) {
            Some((replies, ended)) => (json!({ "reply": replies }), ended),
            None => (Value::Null, false),
        });
        self.seconds += started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(STAGED));
        serde_json::from_value(answer["reply"].take()).ok()
    }

    fn edges_after(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, after: u64) -> Option<Listed> {
        let mut bytes = Vec::new();
        design(&mut bytes).ok()?;
        let (open, session) = self.open.as_mut()?;
        if unmarked(&bytes).as_ref() != Some(open) {
            return None;
        }
        let started = Instant::now();
        let edges = edges_after(session, after);
        self.seconds += started.elapsed().as_secs_f64();
        if edges.is_none() {
            self.open = None;
        }
        edges
    }

    fn refused(&mut self) -> Option<&mut selfcheck::Refused> {
        Some(&mut self.refused)
    }

    fn edges(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Vec<(String, Vec<Value>)>, String> {
        self.listed(design, "fusion body edges", "model.edges", "edges")
    }

    fn faces(
        &mut self,
        design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>,
    ) -> Result<Vec<(String, Vec<Value>)>, String> {
        self.listed(design, "fusion body faces", "model.faces", "faces")
    }

    fn rolled(&mut self, design: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, after: &[u64]) -> Option<Vec<(Listed, Listed)>> {
        let mut bytes = Vec::new();
        design(&mut bytes).ok()?;
        let folder = self.folder;
        std::fs::write(folder.join(STAGED), &bytes).ok()?;
        let started = Instant::now();
        let mut answer = asked(self.cache, folder, &format!("fusion faces and edges after {after:?}"), &bytes, || rolled_once(folder, STAGED, after));
        self.seconds += started.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(folder.join(STAGED));
        serde_json::from_value(answer["reply"].take()).ok()
    }
}

/// `--as-plugin`: the file imported as the plugin does it (`fusion_core::selfcheck::import`
/// with `solidcraft-cli` in place of `evaluate`). Written: `NAME.document.json`, each body's STEP, `NAME.report.json` and the
/// loss report the user would see as `NAME.plugin.json`.
pub fn as_plugin(args: &Args) -> Result<u8, String> {
    let shown = args.part.display();
    let name = args
        .part
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let data = std::fs::read(&args.part).map_err(|e| format!("{shown}: cannot be read ({e})"))?;
    std::fs::create_dir_all(&args.outdir).map_err(|e| format!("{}: {e}", args.outdir.display()))?;
    let mut host = CliHost {
        folder: &args.outdir,
        cache: args.cache.as_deref(),
        seconds: 0.0,
        refused: Default::default(),
        open: None,
    };
    let started = Instant::now();
    let given = selfcheck::import(
        data,
        &name,
        Route {
            host: Some(&mut host),
            off: "",
            progress: &mut |_, _| true,
            colors: false,
            keep_history: args.keep_history,
        },
    )
    .map_err(|e| format!("{shown}: {e}"))?;
    let seconds = started.elapsed().as_secs_f64();
    let selfcheck::Given { json, mut report, told, .. } = given;
    let input = format!("{name}.document.json");
    for feature in json["features"].as_array().into_iter().flatten() {
        if let (Some(file), Some(step)) = (feature["file"].as_str(), feature["step"].as_str()) {
            std::fs::write(args.outdir.join(file), step).map_err(|e| format!("{file}: {e}"))?;
        }
    }
    let bytes = pretty(&json);
    drop(json);
    std::fs::write(args.outdir.join(&input), &bytes).map_err(|e| format!("{input}: {e}"))?;
    report["route"] = json!("plugin");
    report["document"] = json!({ "file": input, "bytes": bytes.len() });
    report["check"]["seconds"] = json!(host.seconds);
    report["read_s"] = json!(seconds - host.seconds);
    for (file, value) in [("report", &report), ("plugin", &told)] {
        let file = args.outdir.join(format!("{name}.{file}.json"));
        std::fs::write(&file, pretty(value)).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    println!("{name}: {}", told["summary"].as_str().unwrap_or_default());
    for item in told["items"].as_array().into_iter().flatten() {
        println!(
            "{} {}: {} ({})",
            item["severity"].as_str().unwrap_or_default(),
            item["code"].as_str().unwrap_or_default(),
            item["subject"].as_str().unwrap_or_default(),
            item["message"].as_str().unwrap_or_default()
        );
    }
    Ok(0)
}

/// `--history-steps`: the solid bodies each component's blob keeps of the moments after each
/// step of its history (`fusion_core::steps_of`), one design for each component,
/// `steps-DESIGN-ID.json` (the design's number and the component's identifier): an import
/// feature `STEP.BODY` for each body, `steps` how many steps the blob holds and `unread` the
/// steps with a body that is not carried over. For `tools/fusion_depart.py`.
pub fn history_steps(args: &Args) -> Result<u8, String> {
    let shown = args.part.display();
    let data = std::fs::read(&args.part).map_err(|e| format!("{shown}: cannot be read ({e})"))?;
    std::fs::create_dir_all(&args.outdir).map_err(|e| format!("{}: {e}", args.outdir.display()))?;
    for (number, (_, design)) in fusion_core::designs(&data).map_err(|e| format!("{shown}: {e}"))?.iter().enumerate() {
        let Ok(structure) = fusion_core::structure::of_design(design) else { continue };
        let blobs = fusion_core::solid_blobs(design).map_err(|e| format!("{shown}: {e}"))?;
        for component in &structure.components {
            let lists = |b: &&fusion_core::Blob| b.history && component.blobs.iter().any(|l| l.name == b.name);
            for blob in blobs.iter().filter(lists) {
                let (mut features, mut steps, mut unread) = (Vec::new(), 0, Vec::new());
                let read = fusion_core::steps_of(blob, |step, bodies| {
                    steps = step;
                    for (body, solid) in bodies.into_iter().enumerate() {
                        match solid {
                            Ok(solid) => {
                                let name = format!("{step}.{body}");
                                let text = autodesk_core::step::write(&solid, &name);
                                features.push(autodesk_core::design::import_feature(features.len() + 1, &name, &format!("{name}.step"), text, 0));
                            }
                            Err(why) => unread.push(json!([step, why.to_string()])),
                        }
                    }
                });
                if let Err(why) = read {
                    unread.push(json!([0, why.to_string()]));
                }
                let mut document = autodesk_core::design::body_only("", component.name.as_deref().unwrap_or_default());
                document["features"] = Value::Array(features);
                let of = json!({ "component": component.name, "steps": steps, "unread": unread, "document": document });
                let file = args.outdir.join(format!("steps-{}-{}.json", number + 1, component.id));
                std::fs::write(&file, of.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
    }
    Ok(0)
}

/// `--history-blockers`: one line of JSON for the Fusion file. Each placed component with
/// its solid bodies (`bodies` carried over, `left_out` not), what the reading says of its
/// history (`history`: `read`, `base` for base features only, `refused`), the refusal the
/// import gives (`refusal`) and everything that stands in the way (`reasons`, each with
/// the features it is said of, whether it may only follow from another and what its first says:
/// `fusion_core::history::blockers`). Nothing is written and SolidCraft is not asked.
pub fn history_blockers(args: &Args) -> Result<u8, String> {
    use fusion_core::history;
    let shown = args.part.display();
    let name = args.part.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let data = std::fs::read(&args.part).map_err(|e| format!("{shown}: cannot be read ({e})"))?;
    let read = import::read(&data, &name).map_err(|e| format!("{shown}: {e}"))?;
    let designs = fusion_core::designs(&data).map_err(|e| format!("{shown}: {e}"))?;
    let key = |code: &str, what: &str| if what.is_empty() { code.to_string() } else { format!("{code}: {what}") };
    let mut all: std::collections::BTreeMap<usize, Result<Vec<(u64, Vec<history::Blocker>)>, history::Refusal>> = Default::default();
    let mut components = Vec::new();
    for (c, component) in read.plan.components.iter().enumerate() {
        let bodies = read.bodies.iter().filter(|b| b.component == c).count();
        let left_out = read.short.get(&c).copied().unwrap_or(0);
        let (outcome, refusal) = match read.history.get(&c) {
            Some(Ok(_)) => ("read", None),
            Some(Err(r)) if history::nothing_to_rebuild(r.code) => ("base", None),
            Some(Err(r)) if r.code == history::NO_HISTORY => ("no-history", None),
            Some(Err(r)) => ("refused", Some(key(r.code, &r.what))),
            None => ("refused", Some("no-features: of the design".to_string())),
        };
        let mut reasons: Vec<Value> = Vec::new();
        if let Some(refusal) = &refusal {
            let theirs = all.entry(component.design).or_insert_with(|| history::blockers(&designs[component.design].1));
            let found = theirs.as_ref().ok().and_then(|t| match component.id {
                Some(id) => t.iter().find(|x| x.0 == id),
                None => t.first().filter(|_| t.len() == 1),
            });
            // base features, Forms or a PCB layer only, and the import found other bodies stored: its refusal stands
            for b in found.map(|x| x.1.as_slice()).unwrap_or_default().iter().filter(|b| !history::nothing_to_rebuild(b.code)) {
                reasons.push(json!({ "reason": key(b.code, &b.what), "features": b.features, "follows": b.follows, "message": b.message }));
            }
            // a refusal of the import beside the reading's (a base feature's body, a
            // design whose components are not read), or the whole design's
            let named = refusal.strip_prefix("feature-kind: ").map_or(vec![refusal.clone()], |kinds| kinds.split(", ").map(|k| format!("feature-kind: {k}")).collect());
            for reason in named {
                if !reasons.iter().any(|r| r["reason"] == reason.as_str()) {
                    reasons.push(json!({ "reason": reason, "features": 0, "follows": false }));
                }
            }
        }
        components.push(json!({
            "name": component.name,
            "design": component.design,
            "id": component.id,
            "bodies": bodies,
            "left_out": left_out,
            "history": outcome,
            "refusal": refusal,
            "reasons": reasons,
        }));
    }
    println!("{}", json!({ "file": args.part.file_name().map(|n| n.to_string_lossy()), "designs": designs.len(), "components": components }));
    Ok(0)
}

/// Writes the design of the Fusion file: `NAME.document.json`, each body's STEP beside it
/// and `NAME.report.json`. Unless `--no-run`, SolidCraft measures each body's STEP alone
/// first and a body it does not read as written is left out and named; unless `--no-run` or
/// `--check-only` the design is then opened and saved as `NAME.sc`.
pub fn design(args: &Args) -> Result<u8, String> {
    let shown = args.part.display();
    let name = args
        .part
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let data = std::fs::read(&args.part).map_err(|e| format!("{shown}: cannot be read ({e})"))?;
    let started = Instant::now();
    let mut read = import::read(&data, &name).map_err(|e| format!("{shown}: {e}"))?;
    drop(data);
    let read_s = started.elapsed().as_secs_f64();
    std::fs::create_dir_all(&args.outdir).map_err(|e| format!("{}: {e}", args.outdir.display()))?;
    let started = Instant::now();
    if !args.no_run {
        for k in 0..read.bodies.len() {
            let body = &read.bodies[k];
            let answer = alone(args, &body.step)
                .map_err(|e| format!("SolidCraft cannot measure the stored solid: {e}"))
                .and_then(|(reply, seconds)| confirmed(&reply, &body.name, body.solids, body.faces, seconds));
            match answer {
                Ok(alone) => read.bodies[k].alone = Some(alone),
                Err(why) => read.leave_out(k, &why),
            }
        }
    }
    let confirm_s = started.elapsed().as_secs_f64();
    let import::Imported { mut json, mut report, histories, .. } = read.write();
    let input = format!("{name}.document.json");
    // the design as its history, when SolidCraft builds exactly the stored solids from it
    let mut host = CliHost {
        folder: &args.outdir,
        cache: args.cache.as_deref(),
        seconds: 0.0,
        refused: Default::default(),
        open: None,
    };
    let host: Option<&mut dyn selfcheck::Host> = if args.no_run { None } else { Some(&mut host) };
    let keep = args.keep_history;
    let selfcheck::Historied { report: about, document, left_out } = selfcheck::history(histories, &json, host, keep);
    report["history"] = about;
    import::settle(&mut report, &mut json, &left_out);
    for feature in json["features"].as_array().into_iter().flatten() {
        if let (Some(file), Some(step)) = (feature["file"].as_str(), feature["step"].as_str()) {
            std::fs::write(args.outdir.join(file), step).map_err(|e| format!("{file}: {e}"))?;
        }
    }
    let mut opened = input.clone();
    if let Some(document) = document {
        opened = format!("{name}.history.json");
        std::fs::write(args.outdir.join(&opened), pretty(&document)).map_err(|e| format!("{opened}: {e}"))?;
        report["history"]["document"] = json!(opened);
    }
    let bytes = pretty(&json);
    drop(json);
    std::fs::write(args.outdir.join(&input), &bytes).map_err(|e| format!("{input}: {e}"))?;
    report["route"] = json!("command line");
    report["document"] = json!({ "file": input, "bytes": bytes.len() });
    if let (Some(over), Some(losses)) = (import::over_open_limit(bytes.len()), report["loss"].as_array_mut()) {
        losses.push(over.json());
    }
    report["read_s"] = json!(read_s);
    report["check"] = match args.no_run {
        true => json!({ "outcome": "not asked", "why": "--no-run: SolidCraft was not asked whether it reads each body as written" }),
        false => json!({ "outcome": "bodies measured alone", "seconds": confirm_s }),
    };
    drop(bytes);
    let totals = report["totals"].clone();
    if !(args.no_run || args.check_only) && totals["bodies"].as_u64().unwrap_or(0) > 0 {
        let design = format!("{name}.sc");
        let (answer, _) = rebuild_once(&args.outdir, &opened, &design, Emit::Document);
        let bodies = answer["reply"]
            .as_str()
            .and_then(|r| serde_json::from_str::<Value>(r).ok())
            .and_then(|r| Measure::from_reply(&r))
            .map(|m| m.bodies);
        report["rebuild"] = json!({ "ok": answer["ok"], "message": answer["message"], "design": design, "bodies": bodies });
    }
    let file = args.outdir.join(format!("{name}.report.json"));
    std::fs::write(&file, pretty(&report)).map_err(|e| format!("{}: {e}", file.display()))?;
    println!(
        "{name}: {} components, {} of {} occurrences placed, {} bodies in {} places ({} solids), {} bodies that are no solids left out",
        totals["components"], totals["placed"], totals["occurrences"], totals["bodies"],
        totals["bodies_placed"], totals["solids_placed"], totals["not_solids"],
    );
    for loss in report["loss"].as_array().into_iter().flatten() {
        println!(
            "{} {}: {} ({})",
            loss["severity"].as_str().unwrap_or_default(),
            loss["code"].as_str().unwrap_or_default(),
            loss["count"],
            loss["message"].as_str().unwrap_or_default()
        );
    }
    let about = &report["history"];
    match about["outcome"].as_str() {
        Some("history") => println!(
            "feature history ({} sketches, {} extrudes, {} revolves, {} boxes and cylinders, {} fillets, {} chamfers, {} holes, {} Combines, {} parameters): {}",
            about["sketches"], about["extrudes"], about["revolves"], about["primitives"], about["fillets"], about["chamfers"], about["holes"], about["combines"], about["params"],
            about["message"].as_str().unwrap_or(match about["within_tolerance"].as_u64() {
                None | Some(0) => "it gives exactly the stored solids",
                Some(_) => "it gives the stored solids, some only within their own tolerance",
            })
        ),
        Some("partly") => println!(
            "feature history of {} components ({} sketches, {} extrudes, {} revolves, {} boxes and cylinders, {} fillets, {} chamfers, {} holes, {} Combines, {} parameters), exact solids of {} (the first, {}: {})",
            about["components_history"], about["sketches"], about["extrudes"], about["revolves"], about["primitives"], about["fillets"], about["chamfers"], about["holes"], about["combines"], about["params"], about["components_solids"],
            about["reason"].as_str().unwrap_or_default(), about["message"].as_str().unwrap_or_default()
        ),
        _ if about["reason"] == fusion_core::history::BASE_ONLY => println!("exact solids of base features only: Fusion keeps no history of these bodies"),
        _ if about["reason"] == fusion_core::history::FORMS_ONLY => println!("exact solids of Forms only: SolidCraft has no feature for a Form, its shape cannot be edited"),
        _ if about["reason"] == fusion_core::history::LAYERS_ONLY => println!("exact solids of PCB layers only: the Fusion file stores no outline of them, they cannot be edited"),
        _ if about["reason"] == fusion_core::history::NO_HISTORY => println!("exact solids: the Fusion design stores no feature history"),
        _ => println!("exact solids, no feature history ({}): {}", about["reason"].as_str().unwrap_or_default(), about["message"].as_str().unwrap_or_default()),
    }
    if about["within_tolerance"].as_u64().unwrap_or(0) > 0 {
        println!(
            "within tolerance, not exact: {} stored solids of {} components (approximated faces, at most {} mm off)",
            about["within_tolerance"], about["components_within_tolerance"], about["tolerance_mm"]
        );
    }
    if about["components_no_history"].as_u64().unwrap_or(0) > 0 && about["reason"] != fusion_core::history::NO_HISTORY {
        println!("{} components of designs that store no feature history: exact solids", about["components_no_history"]);
    }
    if about["components_base"].as_u64().unwrap_or(0) > 0 && about["outcome"] != "solids" {
        println!("{} components of base features only: exact solids, Fusion keeps no history of them", about["components_base"]);
    }
    for (why, count) in ["bodies_refused", "bodies_not_confirmed"]
        .iter()
        .flat_map(|k| totals[k].as_object().into_iter().flatten())
    {
        println!("{count} bodies left out: {why}");
    }
    if let Some(rebuild) = report.get("rebuild") {
        match rebuild["ok"] == true {
            true => println!("{name}.sc: {} bodies", rebuild["bodies"]),
            false => return Err(format!("{name}: SolidCraft did not open the design ({})", rebuild["message"].as_str().unwrap_or_default())),
        }
    }
    Ok(0)
}
