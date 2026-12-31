//! Autodesk Fusion designs (`.f3d`, `.f3z`), written from docs/fusion/FORMAT.md and
//! docs/fusion/MAPPING.md. Read so far: the archive ([`zip`]), the designs in it
//! ([`designs`]), a design's components and occurrences ([`structure`]), its solid blobs
//! ([`solid_blobs`]), which of them hold its bodies ([`design_blobs`]) and their closed
//! bodies ([`solid_of`], [`bodies_of`]) with the reader Inventor's stored solid shares
//! (`autodesk_core::brep`). [`import`] writes a file as a SolidCraft design of its exact
//! solids; [`selfcheck`] is the plugin's route: the same, each
//! body confirmed by SolidCraft before it is handed over.

mod chain;
pub mod check;
mod closed;
pub mod history;
pub mod import;
pub mod selfcheck;
pub mod status_colors;
pub mod structure;
pub mod zip;

use autodesk_core::brep::{self, Blocked, Solid};
use autodesk_core::System;

pub const SYSTEM: System = System::Fusion;

/// Why a file was not imported.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The importer does not read this yet.
    Unsupported(String),
    /// The file is not what its name says, or is damaged.
    Unreadable(String),
    /// The user ended the import.
    Cancelled,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unsupported(message) | Error::Unreadable(message) => f.write_str(message),
            Error::Cancelled => f.write_str("the import was cancelled"),
        }
    }
}

impl std::error::Error for Error {}

/// A solid blob of a design: the member's name without its folders, its first folder,
/// whether it is one with a history behind its model (`.smbh`), and its bytes.
pub struct Blob {
    pub name: String,
    pub folder: String,
    pub history: bool,
    pub data: Vec<u8>,
}

/// How deep designs are looked for inside designs.
const NESTED: usize = 4;

/// The designs in the file `data`, each with its name and bytes: the file itself when it
/// holds none (a `.f3d`), else its `.f3d` members and theirs (a `.f3z`), named by their path
/// of members.
pub fn designs(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut out = Vec::new();
    nested(data, "", NESTED, &mut out)?;
    if out.is_empty() {
        out.push((String::new(), data.to_vec()));
    }
    Ok(out)
}

/// The design a `.f3z` opens, as its `Manifest.json` names it; none in a `.f3d`.
pub fn root_name(data: &[u8]) -> Option<String> {
    let members = zip::members(data).ok()?;
    let manifest = members.iter().find(|m| m.name == "Manifest.json")?;
    let json: serde_json::Value = serde_json::from_slice(&zip::read(data, manifest).ok()?).ok()?;
    Some(json.get("root")?.as_str()?.to_string())
}

/// As [`designs`] with [`root_name`] for a caller that gives the file up (the plugin): a
/// `.f3d` is not copied and a `.f3z` is freed once its member designs are unpacked.
pub fn designs_of(data: Vec<u8>) -> Result<(Option<String>, Vec<(String, Vec<u8>)>), Error> {
    let members = zip::members(&data).map_err(Error::Unreadable)?;
    if !members.iter().any(|m| m.name.to_ascii_lowercase().ends_with(".f3d")) {
        return Ok((None, vec![(String::new(), data)]));
    }
    let mut out = Vec::new();
    nested(&data, "", NESTED, &mut out)?;
    Ok((root_name(&data), out))
}

fn nested(
    data: &[u8],
    path: &str,
    depth: usize,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), Error> {
    for member in zip::members(data).map_err(Error::Unreadable)? {
        if !member.name.to_ascii_lowercase().ends_with(".f3d") {
            continue;
        }
        let name = format!("{path}{}", member.name);
        if depth == 0 {
            return Err(Error::Unreadable(format!(
                "{name}: designs nested too deep"
            )));
        }
        let inner = zip::read(data, &member).map_err(Error::Unreadable)?;
        let before = out.len();
        nested(&inner, &format!("{name}/"), depth - 1, out)?;
        if out.len() == before {
            out.push((name, inner));
        }
    }
    Ok(())
}

/// A blob that holds bodies of the design.
pub struct Chosen<'a> {
    pub blob: &'a Blob,
    /// The keys of the design's bodies in it ([`solid_of`]); `None`: every body, when the
    /// design's structure does not say which.
    pub bodies: Option<Vec<u64>>,
    /// How many more bodies the design lists in it, that are left out
    /// ([`structure::BlobList::left_out`]).
    pub left_out: usize,
}

/// The blobs of `blobs` that hold the design's bodies, with what is lost in choosing them
/// (docs/fusion/MAPPING.md "A design's structure"). By the design's `structure`: for each
/// component its blobs with a history when it has any, else its others, and of each only the
/// bodies it lists. When the structure is not read (`Err`: why) or does not give every blob's
/// bodies: the blobs with a history when the design has any, else all of them, every body of
/// each, which is a loss.
pub fn design_blobs<'a>(
    blobs: &'a [Blob],
    structure: Result<&structure::Structure, &str>,
) -> (Vec<Chosen<'a>>, Vec<structure::Loss>) {
    let mut losses = Vec::new();
    let why = match structure {
        Ok(s) if s.blobs_read => None,
        Ok(_) => Some("a blob object or its component is not read"),
        Err(why) => Some(why),
    };
    let (Ok(structure), None) = (structure, why) else {
        let history = blobs.iter().any(|b| b.history);
        let all = blobs.iter().filter(|b| b.history == history);
        let message = format!(
            "which bodies are the design's is not read ({}): every body of the blobs with a history, or without one of all blobs",
            why.unwrap_or_default()
        );
        structure::lose(&mut losses, "bodies-not-chosen", &message);
        let all = all.map(|blob| Chosen { blob, bodies: None, left_out: 0 });
        return (all.collect(), losses);
    };
    let own = |b: &&Blob| structure.folder.is_empty() || b.folder == structure.folder;
    let mut chosen: Vec<Chosen<'a>> = Vec::new();
    let mut named = Vec::new();
    for component in &structure.components {
        named.extend(component.blobs.iter().map(|b| b.name.as_str()));
        for list in component.body_blobs().filter(|l| !l.bodies.is_empty()) {
            let Some(blob) = blobs.iter().filter(own).find(|b| b.name == list.name) else {
                structure::lose(
                    &mut losses,
                    "blob-missing",
                    "a blob that lists bodies of a component is not in the file",
                );
                continue;
            };
            let keys = list.bodies.iter().map(|&(key, _)| key);
            match chosen.iter_mut().find(|c| std::ptr::eq(c.blob, blob)) {
                Some(Chosen { bodies: Some(bodies), left_out, .. }) => {
                    bodies.extend(keys);
                    *left_out += list.left_out.len();
                }
                _ => chosen.push(Chosen {
                    blob,
                    bodies: Some(keys.collect()),
                    left_out: list.left_out.len(),
                }),
            }
        }
    }
    for _ in blobs.iter().filter(own).filter(|b| !named.contains(&b.name.as_str())) {
        structure::lose(
            &mut losses,
            "blob-unnamed",
            "a blob of the design's folder that no component names is left out",
        );
    }
    (chosen, losses)
}

/// A solid blob of a design as the archive lists it, not unpacked ([`BlobMember::read`]).
pub struct BlobMember {
    pub name: String,
    pub folder: String,
    pub history: bool,
    /// The bytes it unpacks to.
    pub unpacked: usize,
    member: zip::Member,
}

impl BlobMember {
    /// The blob, unpacked from the design `data` it was listed in.
    pub fn read(&self, data: &[u8]) -> Result<Blob, Error> {
        Ok(Blob {
            name: self.name.clone(),
            folder: self.folder.clone(),
            history: self.history,
            data: zip::read(data, &self.member).map_err(Error::Unreadable)?,
        })
    }
}

/// The solid blobs of the design in `data` (`.smb`, `.smbh`) as the archive lists them, in
/// its order.
pub fn blob_members(data: &[u8]) -> Result<Vec<BlobMember>, Error> {
    let mut out = Vec::new();
    for member in zip::members(data).map_err(Error::Unreadable)? {
        let history = member.name.ends_with(".smbh");
        if !history && !member.name.ends_with(".smb") {
            continue;
        }
        let name = member.name.rsplit('/').next().unwrap_or(&member.name);
        out.push(BlobMember {
            name: name.to_string(),
            folder: member
                .name
                .split('/')
                .next()
                .unwrap_or_default()
                .to_string(),
            history,
            unpacked: member.unpacked(),
            member,
        });
    }
    Ok(out)
}

/// The solid blobs of the design in `data` (`.smb`, `.smbh`), in the archive's order.
pub fn solid_blobs(data: &[u8]) -> Result<Vec<Blob>, Error> {
    blob_members(data)?.iter().map(|m| m.read(data)).collect()
}

/// What [`solid_of`] says when a body the design lists is not in the blob.
pub const NOT_IN_BLOB: &str = "listed body is not in the blob";

/// The bodies of a blob that are solids, and what was left out.
pub struct Solids {
    /// The solids as one model, lengths in mm.
    pub solid: Solid,
    /// Each body that is no solid, by its record number, and why (a body that is not closed:
    /// a sketch, a surface; a face the reader does not carry over).
    pub others: Vec<(usize, Blocked)>,
    /// The keys asked for that the blob has no body for.
    pub missing: Vec<u64>,
}

/// The bodies with the keys `keys` in a blob whose bodies are `bodies` (record number and
/// identifier), each key once with its record number, and the keys it has no body for
/// (docs/fusion/FORMAT.md "Bodies"): in a blob with a history (`history`) the key is the
/// body's identifier; in one without, the keys count the blob's last bodies (the bodies it
/// holds beyond the listed ones come first), the `left_out` listed ones that `keys` leaves
/// out counted too.
fn listed_keys(
    bodies: &[(usize, Option<i32>)],
    keys: &[u64],
    left_out: usize,
    history: bool,
) -> (Vec<(u64, usize)>, Vec<u64>) {
    let first = bodies.len().saturating_sub(keys.len() + left_out);
    let (mut records, mut missing): (Vec<(u64, usize)>, Vec<u64>) = (Vec::new(), Vec::new());
    for &key in keys {
        let found = match history {
            false => usize::try_from(key)
                .ok()
                .and_then(|k| bodies.get(k.checked_add(first)?)),
            true => bodies
                .iter()
                .find(|&&(_, id)| id.is_some_and(|id| i64::from(id) == key as i64)),
        };
        match found {
            Some(&(record, _)) if !records.iter().any(|&(_, r)| r == record) => {
                records.push((key, record))
            }
            Some(_) => {}
            None => missing.push(key),
        }
    }
    (records, missing)
}

/// The record numbers of [`listed_keys`] alone.
fn listed(bodies: &[(usize, Option<i32>)], keys: &[u64], left_out: usize, history: bool) -> (Vec<usize>, Vec<u64>) {
    let (records, missing) = listed_keys(bodies, keys, left_out, history);
    (records.into_iter().map(|(_, record)| record).collect(), missing)
}

/// The identifiers of the bodies of the current model of `blob`, in the blob's order.
pub fn body_identifiers(blob: &Blob) -> Result<Vec<Option<i32>>, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let bodies = brep::body_identifiers(&parsed, &stream);
    Ok(bodies.into_iter().map(|(_, id)| id).collect())
}

/// The blob's stream as the shared reader takes it, split into its records.
fn parsed(blob: &Blob) -> Result<(brep::Parsed, std::borrow::Cow<'_, [u8]>), Blocked> {
    // the integers of a blob are 8 bytes wide or, as in Inventor, 4: its first text says
    let stream = match brep::is_wide(&blob.data) {
        true => std::borrow::Cow::Owned(brep::narrowed(&blob.data)?),
        false => std::borrow::Cow::Borrowed(&blob.data[..]),
    };
    let parsed = match blob.history {
        true => brep::Parsed::of_history_blob(&stream)?,
        false => brep::Parsed::of_model(&stream)?,
    };
    Ok((parsed, stream))
}

/// The bodies of the current model of the solid blob `blob` that are solids: of those with
/// the keys `bodies` ([`Chosen::bodies`], beside `left_out` more), or of all. `Err` when the blob cannot be read at
/// all or none of the bodies asked for is a solid.
pub fn solid_of(blob: &Blob, bodies: Option<&[u64]>, left_out: usize) -> Result<Solids, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let (asked, missing) = match bodies {
        None => (brep::body_records(&parsed), Vec::new()),
        Some(keys) => listed(&brep::body_identifiers(&parsed, &stream), keys, left_out, blob.history),
    };
    let mut solids = Vec::new();
    let mut others = Vec::new();
    for body in asked {
        match brep::read_bodies(&parsed, &stream, &[body]) {
            Ok(_) => solids.push(body),
            Err(why) => others.push((body, why)),
        }
    }
    if solids.is_empty() {
        return Err(Blocked::one(match missing.is_empty() {
            true => brep::NO_SOLID,
            false => NOT_IN_BLOB,
        }));
    }
    Ok(Solids {
        solid: brep::read_bodies(&parsed, &stream, &solids)?,
        others,
        missing,
    })
}

/// The solid bodies a blob with a history (`.smbh`) held after each step of it, the oldest
/// first ([`brep::read_steps`]): for finding the first feature of a history that departs.
pub fn steps_of(blob: &Blob, each: impl FnMut(usize, Vec<Result<Solid, Blocked>>)) -> Result<(), Blocked> {
    let (parsed, stream) = parsed(blob)?;
    brep::read_steps(&parsed, &stream, each)
}

/// The body with the key `key` of a blob with a history (`.smbh`) as the feature that made it
/// left it ([`brep::read_as_made_in`]).
pub fn as_made(blob: &Blob, key: u64) -> Result<Solid, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let key = i32::try_from(key).map_err(|_| Blocked::one(NOT_IN_BLOB))?;
    brep::read_as_made_in(&parsed, &stream, key)
}

/// The bodies with the keys `held` and `made` of a blob with a history (`.smbh`) at the end of
/// the step that made those of `made` ([`brep::read_as_parted_in`]).
pub fn as_parted(blob: &Blob, held: &[u64], made: &[u64]) -> Result<Vec<Solid>, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let ids = |keys: &[u64]| keys.iter().map(|k| i32::try_from(*k)).collect::<Result<Vec<i32>, _>>().map_err(|_| Blocked::one(NOT_IN_BLOB));
    brep::read_as_parted_in(&parsed, &stream, &ids(held)?, &ids(made)?)
}

/// One body of a blob, read on its own.
pub struct BodyRead {
    /// The key the design lists it by; `None` when every body of the blob was asked for.
    pub key: Option<u64>,
    /// Its record number in the blob.
    pub record: usize,
    /// The body as a model of its own (lengths in mm), or why it is no solid that is
    /// carried over.
    pub solid: Result<Solid, Blocked>,
}

/// A blob opened to read its bodies one after the other ([`open_blob`]): no more than one
/// body's model is held at a time.
pub struct OpenBlob<'a> {
    bodies: std::cell::RefCell<brep::Bodies>,
    stream: std::borrow::Cow<'a, [u8]>,
    /// The bodies asked for that the blob holds: the key the design lists each by (`None`
    /// when every body was asked for) and its record number.
    pub asked: Vec<(Option<u64>, usize)>,
    /// The keys asked for that the blob has no body for.
    pub missing: Vec<u64>,
}

impl OpenBlob<'_> {
    /// The body of the record `record` as a model of its own (lengths in mm), or why it
    /// is no solid that is carried over.
    pub fn body(&self, record: usize) -> Result<Solid, Blocked> {
        self.bodies.borrow_mut().read(&self.stream, record)
    }

    /// The body of the record `record` that [`OpenBlob::body`] refuses for not being closed:
    /// a surface body, for [`autodesk_core::step::write_open`].
    pub fn surface(&self, record: usize) -> Result<Solid, Blocked> {
        self.bodies.borrow_mut().read_open(&self.stream, record)
    }
}

/// The current model of `blob` opened for the bodies with the keys `keys`
/// ([`Chosen::bodies`], beside `left_out` more), or for all of them. `Err` when the blob cannot be read at all.
pub fn open_blob<'a>(blob: &'a Blob, keys: Option<&[u64]>, left_out: usize) -> Result<OpenBlob<'a>, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let (asked, missing): (Vec<(Option<u64>, usize)>, Vec<u64>) = match keys {
        None => {
            let all = brep::body_records(&parsed);
            (all.into_iter().map(|r| (None, r)).collect(), Vec::new())
        }
        Some(keys) => {
            let (found, missing) =
                listed_keys(&brep::body_identifiers(&parsed, &stream), keys, left_out, blob.history);
            let found = found.into_iter().map(|(key, r)| (Some(key), r));
            (found.collect(), missing)
        }
    };
    Ok(OpenBlob {
        bodies: std::cell::RefCell::new(parsed.into_bodies()),
        stream,
        asked,
        missing,
    })
}

/// The model blob (`.smb`) `blob` of a component that has a blob with a history, opened for
/// the bodies its list has the keys `keys` for, all of the list: the own bodies of the
/// component's base features. They are the last records at the top of the model, in the
/// order of their keys; the header's third number counts the records at the top
/// (docs/fusion/FORMAT.md "Base features").
pub fn open_base_blob<'a>(blob: &'a Blob, keys: &[u64]) -> Result<OpenBlob<'a>, Blocked> {
    let (parsed, stream) = parsed(blob)?;
    let top = stream
        .windows(15)
        .take(64)
        .position(|w| w == b"ASM BinaryFile4")
        .and_then(|at| stream.get(at + 23..at + 27))
        .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| Blocked::one("malformed stream (short header)"))?;
    let bodies = brep::body_records(&parsed);
    let first = top.checked_sub(keys.len());
    let (mut asked, mut missing) = (Vec::new(), Vec::new());
    for &key in keys {
        let record = usize::try_from(key).ok().and_then(|k| first?.checked_add(k));
        match record.filter(|r| *r < top && bodies.contains(r)) {
            Some(record) => asked.push((Some(key), record)),
            None => missing.push(key),
        }
    }
    Ok(OpenBlob {
        bodies: std::cell::RefCell::new(parsed.into_bodies()),
        stream,
        asked,
        missing,
    })
}

/// The bodies of the current model of `blob` with the keys `keys` ([`Chosen::bodies`], beside
/// `left_out` more), or
/// all of them, each read on its own, and the keys the blob has no body for. `Err` when the
/// blob cannot be read at all.
pub fn bodies_of(blob: &Blob, keys: Option<&[u64]>, left_out: usize) -> Result<(Vec<BodyRead>, Vec<u64>), Blocked> {
    let open = open_blob(blob, keys, left_out)?;
    let bodies = open.asked.iter().map(|&(key, record)| BodyRead {
        key,
        record,
        solid: open.body(record),
    });
    Ok((bodies.collect(), open.missing.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blob(name: &str) -> Blob {
        Blob {
            name: name.to_string(),
            folder: String::new(),
            history: name.ends_with(".smbh"),
            data: Vec::new(),
        }
    }

    fn names(chosen: &[Chosen]) -> Vec<(String, Option<Vec<u64>>)> {
        let all = chosen.iter();
        all.map(|c| (c.blob.name.clone(), c.bodies.clone())).collect()
    }

    #[test]
    fn without_the_structure_the_blobs_with_a_history_are_the_design() {
        let all = |blobs: &[Blob]| -> Vec<String> {
            let (chosen, losses) = design_blobs(blobs, Err("no design segment"));
            assert_eq!(losses.len(), 1);
            assert_eq!((losses[0].code, losses[0].count), ("bodies-not-chosen", 1));
            assert!(losses[0].message.contains("no design segment"));
            assert!(chosen.iter().all(|c| c.bodies.is_none()));
            chosen.iter().map(|c| c.blob.name.clone()).collect()
        };
        assert_eq!(
            all(&[blob("a.smb"), blob("b.smbh"), blob("c.smbh")]),
            ["b.smbh", "c.smbh"]
        );
        assert_eq!(all(&[blob("a.smb"), blob("b.smb")]), ["a.smb", "b.smb"]);
        assert!(all(&[]).is_empty());
    }

    #[test]
    fn each_component_gives_the_listed_bodies_of_its_history_blob_or_else_of_its_other() {
        use structure::{BlobList, Component, Structure};
        let list = |name: &str, keys: &[u64]| BlobList {
            name: name.to_string(),
            history: name.ends_with(".smbh"),
            bodies: keys.iter().map(|&k| (k, 100 + k)).collect(),
            // the timeline took one more body of the second out
            left_out: Vec::from_iter((name == "b.smb").then_some((9, 109))),
        };
        let component = |id, blobs: Vec<BlobList>| Component {
            id,
            name: None,
            blobs,
        };
        let mut s = Structure {
            blobs_read: true,
            components: vec![
                // a history: its listed bodies, not those of its .smb
                component(1, vec![list("a.smbh", &[7, 6]), list("a.smb", &[0])]),
                // no history: the .smb
                component(2, vec![list("b.smb", &[0, 1])]),
                // a history that lists no body, a blob that is not in the file
                component(3, vec![list("c.smbh", &[]), list("c.smb", &[0])]),
                component(4, vec![list("gone.smbh", &[3])]),
            ],
            ..Structure::default()
        };
        let blobs: Vec<Blob> = ["a.smb", "a.smbh", "b.smb", "c.smbh", "c.smb", "stray.smb"]
            .map(blob)
            .into();
        let (chosen, losses) = design_blobs(&blobs, Ok(&s));
        assert_eq!(
            names(&chosen),
            [
                ("a.smbh".to_string(), Some(vec![7, 6])),
                ("b.smb".to_string(), Some(vec![0, 1]))
            ]
        );
        assert_eq!(chosen.iter().map(|c| c.left_out).collect::<Vec<_>>(), [0, 1]);
        let codes: Vec<_> = losses.iter().map(|l| (l.code, l.count)).collect();
        assert_eq!(codes, [("blob-missing", 1), ("blob-unnamed", 1)]);
        // a blob object that was not read: the choice by design, named
        s.blobs_read = false;
        let (chosen, losses) = design_blobs(&blobs, Ok(&s));
        assert_eq!(names(&chosen), [("a.smbh".to_string(), None), ("c.smbh".to_string(), None)]);
        assert_eq!(losses[0].code, "bodies-not-chosen");
    }

    #[test]
    fn a_key_is_the_bodys_identifier_or_counts_the_bodies() {
        // a blob with a history: the identifiers
        let bodies = [(4, Some(7)), (9, Some(8)), (12, Some(6)), (20, Some(-1))];
        assert_eq!(listed(&bodies, &[6, 7, 8], 0, true), (vec![12, 4, 9], vec![]));
        assert_eq!(listed(&bodies, &[8, 5, 8], 0, true), (vec![9], vec![5]));
        // one without: the keys count its last bodies, whatever the identifiers are
        assert_eq!(listed(&bodies, &[1, 0, 3, 2], 0, false), (vec![9, 4, 20, 12], vec![]));
        assert_eq!(listed(&bodies, &[0, 1], 0, false), (vec![12, 20], vec![]));
        // the second and the last of four are left out: the others keep their places
        assert_eq!(listed(&bodies, &[0, 2], 2, false), (vec![4, 12], vec![]));
        let bodies = [(4, Some(-1)), (9, Some(-1))];
        assert_eq!(listed(&bodies, &[1, 0, 2], 0, false), (vec![9, 4], vec![2]));
        assert_eq!(listed(&[], &[0], 0, true), (vec![], vec![0]));
    }

    /// `tests/fixtures/fusion/Plant Platform.f3d`: the blob with a history starts empty, holds
    /// four bodies in a step before the one that has two, and ends with the bodies it stores.
    #[test]
    fn a_blob_with_a_history_gives_the_bodies_after_each_step() {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/Plant Platform.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let members = blob_members(&data).unwrap();
        let member = members.iter().find(|m| m.history).unwrap();
        let mut steps = Vec::new();
        let blob = member.read(&data).unwrap();
        steps_of(&blob, |step, bodies| {
            assert!(bodies.iter().all(Result::is_ok), "step {step}");
            steps.push((step, bodies.len()));
        })
        .unwrap();
        assert_eq!(steps.iter().map(|s| s.0).collect::<Vec<_>>(), (1..=steps.len()).collect::<Vec<_>>());
        let counts: Vec<usize> = steps.iter().map(|s| s.1).collect();
        assert_eq!(counts, [0, 2, 4, 2, 2, 2, 12, 12, 12]);
        assert_eq!(bodies_of(&blob, None, 0).unwrap().0.len(), 12);
    }

    #[test]
    fn the_plugin_offers_fusion_files() {
        assert!(SYSTEM.imports());
        assert!(autodesk_core::imported_extensions().contains(&"f3z"));
    }
}
