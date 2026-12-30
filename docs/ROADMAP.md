# Roadmap

<!-- Written by tools/progress.py from docs/roadmap.json; edit that file, not this one. -->

Each milestone is usable when it is done, and they come in this order.

✅ done · 🔄 in progress · ⬜ not started

Last changed 30 December 2026.

## 1. Inventor: parts import

**Done**, 11 of 11 steps done.

Every .ipt part opens with exact geometry and as much editable history as possible. Closed 22 November; what was deferred comes back in the later parts milestones.

- ✅ Rust core and the SolidCraft plugin, one zip to install
- ✅ Reader for the solid stored in each file, written as STEP: the reference for every check
- ✅ Self-check in the plugin: the history when it equals the stored solid, else the exact body
- ✅ Batch import scripts for Windows, Linux and macOS
- ✅ Features: extrude, revolve, hole, fillet, chamfer, shell, sweep, mirror, patterns, split at a plane, plain loft, sketch splines and ellipses
- ✅ Import option 'exact solid only, without the check'; edge gap in the tolerance
- ✅ Small fixes: parameter named pi, midpoint on an origin axis
- ✅ iProperties as SolidCraft design properties
- ✅ Clean close: plugin zip, status and README numbers
- ✅ The part as one component; iProperties as its properties (material, free properties)
- ✅ Check: the cache ignores properties, retry of timed-out parts only

## 2. Inventor: assemblies import

**Done**, 6 of 6 steps done.

Assemblies with their parts in place, then the constraints between them. Closed 27 November with run 56; the rest comes back in a later assemblies milestone.

- ✅ A check for assemblies
- ✅ Occurrences (part file, name, placement): each part imported once, rigid copies placed
- ✅ Constraints and joints as SolidCraft joints
- ✅ Assembly-level features
- ✅ Constraints and joints in the plugin
- ✅ Parts inside an assembly with their feature history (plugin, by the Feature history option)

## 3. Release pipeline: CI build, full-run verification, public repository

**Done**, 11 of 11 steps done.

The repository is public and releases come out of it: the plugin zip, the batch scripts, the mapping page and the command-line importer, built by CI and verified for the current SolidCraft. From here on every milestone ends with a release.

- ✅ CI builds the plugin zip and tests the batch scripts on all three systems
- ✅ Release round: one release per SolidCraft version, each verified on a full run
- ✅ Stored solid of releases 2008 to 2013 read and checked
- ✅ Command-line tool and crates renamed from ipt to inventor (autodesk2sc)
- ✅ Moved to SolidCraft 0.50.0, with its remembered import options
- ✅ Final full run on SolidCraft 0.50.0, then the release check
- ✅ README and release notes current
- ✅ Tried in the app: a part and an assembly opened with the installed zip
- ✅ History squashed to one commit
- ✅ Repository public, its workflow on
- ✅ Release 0.1.0 published

## 4. Fusion designs (.f3d, .f3z)

**Done**, 9 of 9 steps done.

Autodesk Fusion as the second system beside Inventor: a design opens as its exact solids first, then with its timeline as editable history.

- ✅ One project for the Autodesk systems: shared core, one crate per system, one plugin and command line
- ✅ Fusion corpus: the seed projects fetched and listed like the Inventor sets
- ✅ What a .f3d and a .f3z hold (docs/fusion/FORMAT.md)
- ✅ The stored solid as STEP, the reference; the shared readers and the check moved to autodesk-core
- ✅ Where the design has each body: the body's place for bodies stored with a history
- ✅ A design written by autodesk2sc as its exact solids, each body where its occurrences place it, checked as opened
- ✅ Fusion designs open as exact solids through the plugin and autodesk2sc
- ✅ The timeline as feature history, checked against the stored solid
- ✅ A component of base features only is named as bodies without history and no longer counts against a design's history

## 5. Fusion designs: more history

**In progress**, 20 of 24 steps done.

Components that open as their exact solids today get their history, each checked against the stored solids: first the histories that are read but do not pass the check, and the feature kinds, in the order that gives the most files their history.

- ✅ Cosmetic threads
- ✅ A revolve by one angle about a line in its sketch's plane
- ✅ Timeline items that make no geometry (joints, new components)
- ✅ Circular pattern
- ✅ Bodies a join used up: named in the report, left out where that is safe
- ✅ What unlocks the most files: every obstacle of each component, ranked
- ✅ Box and cylinder bodies
- ✅ Extrudes to two sides, taper
- ✅ Sketches placed by their own frame where the placement gives another solid
- ✅ Profiles of a sketch of another component
- ✅ The remaining fillet and chamfer forms
- ✅ Sketch regions and faces as profiles
- ✅ Offset faces, split; extrudes in other directions
- ✅ Remaining sketch lines, removed bodies, shell
- ✅ Mirrors of features, bodies moved from another component
- 🔄 Extrudes to an object, profiles of sketch text
- ✅ Tapped holes and other hole forms, circuit board bodies
- 🔄 Remaining pattern and revolve forms, sweep, modelled threads
- ✅ Count by whole files: what keeps each file from its full history after the listed steps, ranked
- ✅ Histories that are read but SolidCraft does not build: each refusal with its smallest file, ready to report
- ✅ Designs whose structure is not read: the design segment outside an active folder
- ✅ Deleted faces and drafted faces
- ⬜ Refused histories asked again on the newest SolidCraft
- ⬜ Forms still unread of offset faces, split and mirrors: they hold no file back alone

## 6. Inventor parts: history that matches

**In progress**, 3 of 8 steps done.

Parts that open as the exact solid today because their history differs from it get their history: the stored-solid gaps and the history that differs.

- ✅ Stored solid: elliptical cone, face without edge loop, smaller gaps
- ✅ Stored solid that SolidCraft reads as an open body (194 parts): ours or SolidCraft's
- 🔄 History that differs: projected edges and sketches on faces
- ⬜ History that differs: constraint kinds and parameter formulas
- ⬜ History that differs: extrude extents
- ⬜ Small leftovers: the solid the thin-face guard holds back, the closed-spline trade, the part near the time limit
- ⬜ Stored solid: a transform on the body, a body outside the stream, the remaining spline surface kinds
- ✅ Holes whose axis first meets an edge, a round face it touches or a sphere, torus or spline face

## 7. Inventor parts: more feature kinds

**In progress**, 1 of 4 steps done.

Features deferred from the parts import; until then such parts open as the exact solid.

- ⬜ Sheet metal
- ⬜ Surface features
- ⬜ Sweep kinds, rib, the rest of emboss, loft and split
- ✅ Coils, emboss on flat faces, spur gears, keyways, direct edits, Delete Face, Combine, Face Draft

## 8. Inventor assemblies: linked parts and assembly features

**Not started**, 0 of 2 steps done.

Assemblies as in Inventor: each part its own file that the assembly links to, and the features made in an assembly editable.

- ⬜ Parts as linked files, as in Inventor: each part its own file, the assembly links to it (STEP links keep the bodies exact; in the plugin it waits for SolidCraft to resolve links beside the opened file)
- ⬜ Features made in an assembly as editable SolidCraft features (moved from stage 2 by the owner, 2026-11-24; their result is already placed as exact solids)

> Linked parts in the plugin wait for SolidCraft: an imported design reads a relative link path against the program's folder, not the opened file's.

## 9. Inventor drawings (.idw, .dwg)

**Not started**, 0 of 5 steps done.

Sheets, views, dimensions and annotations in SolidCraft's drawing workspace.

- ⬜ Group the core into part, assembly, drawing
- ⬜ What a drawing file holds: sheets, views, dimensions, annotations
- ⬜ Sheets and views of the imported model
- ⬜ Dimensions and annotations tied to the model's edges
- ⬜ A check for drawings (the stored solid checks the model only)
