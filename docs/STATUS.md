# Status

Replaced after every full corpus run, except its first section. The numbers of every run are in
`docs/results.json` and, for Fusion, `docs/results-fusion.json` (tables:
[RESULTS.md](RESULTS.md)), the plan in `docs/roadmap.json` ([ROADMAP.md](ROADMAP.md)), lessons in
[WORKING-NOTES.md](WORKING-NOTES.md); a new task starts from [TASK-BRIEF.md](TASK-BRIEF.md).

Last update: 2026-12-22: Inventor's run 76 and Fusion's run 14 on SolidCraft 0.68.0 (design
document `solidcraft/96`), each with one retry of its timeouts, as no answer of the version
before could be reused.
**Known wrong**: 396 solids a join used up still come in beside the body that holds them, in
71 files, and the check expects them too (`docs/fusion/MAPPING.md` "Bodies of a join or
cut"); the import report names each one, and the check counts them apart. A body cut from one
component and pasted into another comes in at both places: 158 bodies in 28 files up to 20 MB
(cured on the branch `fusion-missing-steps`, not merged).

## Waiting for the owner

Kept current at all times: what is open to the owner, and the choices taken that the owner may
undo. An item leaves when it is answered.

- **SolidCraft 0.69.1 is held until the branches that wait for a merge are merged and
  measured** (owner, 2026-12-22). Example: on 0.68.0 SolidCraft's answers are kept, so a
  branch's sample is short; after the move every sample starts cold, and the first full run
  would measure all of them at once. Say so if the move should come first. Meanwhile the
  branches are merged one at a time, each with its sample; with the last of them the item
  leaves and the move is due.

## Where it stands

| | Files | Result |
|---|---|---|
| Inventor parts (`.ipt`) | 17716 | 7354 exact, 86 within tolerance, 5152 import only, 3826 differ, 449 no reference, 768 no solid, 24 rebuild failed, 19 timeout, 38 error |
| The plugin would give | | 7426 history, 5149 import only, 3876 exact body, 1204 history unchecked, 61 not known |
| Inventor assemblies (`.iam`) | 8304 | 5918 exact, 1246 incomplete, 7 differ, 1033 no reference, 57 timeout, 43 error |

| Fusion designs (`.f3d`, `.f3z`) | 2433 in 694 files | 2207 solids, 24 incomplete, 88 no reference, 98 no solid, 15 timeout, 1 error |
| Fusion files opened as designs | 694 | 554 exact, 103 incomplete, 0 differ, 8 no reference, 7 no solid, 21 timeout, 1 error |
| Fusion files through the plugin | 694 | 554 exact, 106 incomplete, 0 differ, 12 no reference, 7 no solid, 1 refused, 14 timeout |
| Fusion files with feature history | 676 | 105 as checked history, 118 with that of some components (1228 of 3863 components with a history to import hold it); through the plugin 107 and 117 of 679 (1191 of 3839) |

Fusion's run measures the solids the importer reads from each design as SolidCraft reads
them, then each file written as one design on the command line (`autodesk2sc FILE.f3d -o DIR`)
and opened, then what the installed plugin gives for it (`docs/fusion/MAPPING.md` "Writing a
design", "Checking a design", "Checking the plugin"). No file differs on either route. The
plugin refuses one file, a broken archive; no file is refused for its size and no body left
out for its work. The cost: a very large design runs many minutes and SolidCraft takes
several GB (only Cancel ends it). The 14 files that give no result through the plugin in
300 s are such designs; the check's limit is not the plugin's, which has none. Three files
(copies of one design) are compared as the saved design holds them: SolidCraft had not healed
two bodies yet when the importing process measured them (`docs/fusion/MAPPING.md` "Checking
the plugin").

Carried over for parts: parameters whose formula is a name or a number; sketches with lines,
circles, arcs, ellipses, splines, points, constraints and dimensions; curves projected from the
body; extrude, revolve, hole, fillet, chamfer, shell, sweep, plain loft, the Split that trims at
a plane, mirror, rectangular and circular pattern; imported and derived bodies as they were at
their feature; the iProperties. The stored solid of every release from 2008 on is the reference
and the plugin's fallback body.

Carried over for assemblies: every part once, placed where the file places it, nested through
sub-assemblies; constraints and joints that hold there (constraints on the command line only);
the solids that assembly features changed, the weld beads, the assembly's own work geometry.

## Now

The milestone "Fusion designs (.f3d, .f3z)" of `docs/roadmap.json`: a design opens as its
exact solids, and a component as its feature history when SolidCraft builds exactly its stored
solids from it (sketches with lines, arcs, circles, splines and ellipses; extrudes, also of two
sides, with a taper, from and to a planar face; boxes, cylinders, fillets, chamfers, revolves,
holes, Combines, OffsetFaces of planes and simple cylinders, circular patterns, cosmetic
threads: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design checked
as it is handed over.

**`EnderWire-Open-Initial.f3z`** held 32 components with their history in
run 12. A design of many solids is opened whole only once the histories
stand among themselves: run alone it gives 39 components as history in about 420 s (650 s
before; 0.4.1 took 613 s under the same load), the bodies measured alone being the largest
cost (240 s, cached in a run). Through the plugin it has no history: `inspect.measure` of the
whole design is 1.62 MB and a reply of `evaluate.run` holds 1 MiB (`docs/WORKING-NOTES.md`).

**Order of the history work, by whole files** (owner: a file should open with its whole
history). Of 693 files 569 hold a history, in 4106 components that can have one (a component
of base features only, or of a design that stores none, has nothing to import and is not
counted); 2 files were not read (`DECODE_Differential_Turret_Fusion360.f3z`: 300 s;
`OpenEarable ExG Earpiece.f3z`: no ZIP end record). **93 files are whole today**, 1183
components hold their history. What keeps the other 475 from it, each file under every class
that holds one of its components: the reading alone 278, the check alone 46, bodies with no
chain alone 7 (moved, combined, mirrored or patterned bodies that no read feature made, bodies
taken from another component), reading and check 40, reading and no chain 41, check and no
chain 8, all three 55.

**At most 372 files are whole once the reading is complete** (259 by the steps the plan
names, the others by record classes no step names yet), 458 were SolidCraft to keep every
history read; 111 never, as bodies with no chain stand. 46 files are held by the check alone:
22 by blends and offsets SolidCraft refuses (`docs/fusion/REFUSALS.md`: four cases have a
design of our own; the 22 is an upper bound, one sample looked at was ours), 8 by base-feature
solids it does not take as they are stored, 12 by a solid that differs, 4 by other words of
it or several of these.

Each row adds to the ones above it. All are **upper bounds**: a step counts as reading every
form of its reasons, and a history read since the check counts as passing it (of the
components read, 1183 of 1603 pass today). The order is the whole files gained for the size
of the work (small 1, medium 2, large 4), looking up to three steps ahead; a row marked ~ is
named by no step of the plan and its size is a guess. The last column is what the step holds
today: components / files / files it alone holds back.

| Step | Size | Whole files gained | Whole so far | With SolidCraft's refusals lifted | Holds |
|---|---|---|---|---|---|
| 1. Read since run 13 (designs saved in Manufacture, Animation or Simulation: of the 35 files 29 now open DESIGN EXACT, 11 with history, 7 whole; the rest hold base features and bodies with no chain): designs whose structure was not read (`streams`) | large | 35 | 129 | 175 | 35 / 35 / 35 |
| 2. PCBExtrude, PCBHole | small | 5 | 134 | 180 | 35 / 12 / 5 |
| 3. Box and Cylinder with no placement (`primitive-place`) | small | 5 | 139 | 185 | 24 / 6 / 0 |
| 4. Read since run 13 (on the 19 files it changed: 14 components gained, 5 designs whole; left: bodies of another component 12, mirrors of faces 10, a Mirror or pattern inside a Mirror 19): mirrors of features, mirrors about a face + | medium | 9 | 148 | 195 | 138 / 82 / 9 |
| 5. Profiles of a sketch text, of single curves, of several sketches | medium | 9 | 157 | 205 | 293 / 91 / 8 |
| 6. Profile regions | medium | 8 | 165 | 213 | 213 / 115 / 4 |
| 7. Profiles of faces | medium | 6 | 171 | 221 | 313 / 112 / 3 |
| 8. Sketch line subclasses, curves off the plane | medium | 5 | 176 | 226 | 279 / 83 / 3 |
| 9. Split | medium | 10 | 186 | 238 | 202 / 99 / 2 |
| 10. RemoveBody | small | 7 | 193 | 245 | 145 / 71 / 2 |
| 11. Shell | medium | 7 | 200 | 252 | 103 / 60 / 2 |
| 12. Other hole forms | medium | 7 | 207 | 260 | 61 / 38 / 1 |
| 13. Chamfers of two distances or an angle, other fillet kinds | small | 3 | 210 | 263 | 97 / 56 / 2 |
| 14. Record class `6C90740C` ~ | medium | 6 | 216 | 269 | 32 / 28 / 4 |
| 15. Extents and starts at an object | medium | 5 | 221 | 276 | 319 / 100 / 1 |
| 16. Fillets and chamfers with several selections or another layout | medium | 7 | 228 | 283 | 113 / 38 / 1 |
| 17. Other pattern forms | medium | 5 | 233 | 289 | 242 / 33 / 1 |
| 18. Patterns of features | medium | 5 | 238 | 295 | 65 / 31 / 0 |
| 19. Other revolve forms | small | 2 | 240 | 297 | 34 / 17 / 1 |
| 20. Draft | medium | 6 | 246 | 304 | 39 / 21 / 1 |
| 21. Extrudes not along the sketch's normal | small | 2 | 248 | 307 | 75 / 40 / 0 |
| 22. Modelled threads | medium | 3 | 251 | 312 | 70 / 29 / 1 |
| 23. Moves and Combines with bodies of another component | large | 9 | 260 | 324 | 413 / 101 / 1 |
| 24. OffsetFaces of other faces | medium | 4 | 264 | 329 | 99 / 60 / 0 |
| 25. Tapped holes | small | 2 | 266 | 332 | 47 / 11 / 0 |
| 26. DeleteFace | large | 7 | 273 | 341 | 200 / 81 / 2 |

After the table: Loft, MoveFace, PasteBodies and Sweep (large, 7 files each), Scale 2, and 39
rows of at most 4 files, nearly all one record class the reader does not know (`Align`,
`BaseFeature`, `ComponentFromBodies`, a base mesh feature, `BCE0AD0E`, `73615646`,
`DB2E4EDC`, `D2BCAE08` and smaller ones): 99 files, to 372. The tool lists each class with
its components, its files and the smallest file.

What the first rounds left, by components that name the reason (alone or beside others):
- `profile-curve` 175, the only kind of reason of 37: loop not closed by whole curves 136, no
  curve of a loop left 50, loop closed the other way round 13. The pieces name curves the
  sketch no longer holds, and no table from old to new ids is in the stream
  (`docs/fusion/FORMAT.md`).
- OffsetFaces 105 in 61 files: several copies of the face 35, face neither plane nor cylinder
  26, cylinder of another outline 20, face not stored 20, face with a spline edge 15, no point
  inside the face 8, three others 1 each. Where it is read SolidCraft may still refuse the
  offset ("no certified bound", "a blend on a moved face could not be taken off").
- `extrude-direction` 77 in 41 files, the only reason of 11: oblique directions, directions
  with no matrix; an offset start against the normal 7.
- A Box that is turned is built by a sketch and an extrude; no stored solid confirms it yet.
- ContourFlange is the first reason of 35 components of issue 16's file
  (`issue-16-flangecutter/FlangeCutter.f3z`), the only one of 24.

How it was counted: `python3 tools/fusion_blockers.py --whole --report
out/fusion/check-fusion.json [--checked FILE]` (`autodesk2sc --history-blockers` with the
binary of 2026-12-18: every reason of every component; the check's word of run 13, and for
the 111 files with a history SolidCraft did not build, one not checked or one read since, the
check run again with that binary). Its three lists name every blocker with the smallest file.

The check holds 420 components that are read (one of several refused features is under each
of them here): 165 differ from their stored solids (74 files;
causes not sorted), 83 have a blend or an offset SolidCraft refuses (51 files), 32 a
base-feature solid it does not take (24 files: seam edges added, edges off their faces,
"needs repair"), 89 sit in 7 designs not opened in time, 11 in one whose `bodies.check.json`
is over SolidCraft's largest file (`Prusawire.2026.R1_Modeled_Belts.f3z`). Probably ours,
not looked into: "there is no body to cut or intersect" 15 components, "the joined piece
doesn't touch" 14 (10 a Box), "none of the selected edges exist any more" 12, "unknown
profile" 8, "no closed profiles" 7, "no face at" 6, "the cut removes no material" 6, one
point on edges of two bodies 5; and a fillet whose edge the body no longer has, which
SolidCraft builds on another edge (`ElbowBracket.f3d`, `docs/fusion/REFUSALS.md` "Looked at
and ours").

The timeouts of the opened stage (11: run 12's ten and EnderWire) and of the plugin (16, five
of them ended by a signal) are not looked into beyond EnderWire. Also open:
- no profile bounded by a spline or an ellipse of a real file is confirmed by a built history
  (`docs/TEST-FILES-WANTED.md`);
- `Insert3` of `Case_Revision 1` builds 1 body where the file stores 2 (which lump of an
  extrude becomes which body);
- bodies a RemoveBody removed are still imported; a suppressed Combine is not decoded
  (`body-used-up` rests on one byte of the body record);
- position snapshots and timeline groups are skipped without a proof on a stored solid (the
  self-check decides each component);
- a thread's hand is not read (written right-handed); a modelled thread is refused (`thread-modelled`).

After it the milestone "Inventor parts: history that matches": the histories that differ.
Of the parts that differ where a hole is the first feature to depart from the stored history
(47 in run 71), a centre inside the material or in the air above the body is settled for
plain, counterbored and drill-pointed holes, also where the axis first meets an edge, a
round face it touches, a wall it runs in or a sphere, torus or spline face
(`docs/inventor/MAPPING.md` "Where a hole starts"), and so are a hole whose sketch projects
a rim the hole itself changes ("Projected curves", rule 5) and a hole of several centres in
the hollow of an earlier one. What is left of the holes that start on a face and depart all
the same (14 looked at, 7 equal now): the sketch solver puts the centre elsewhere, a
dimension solved to the other side or a point left free (3: `holder 2020`, `472-5738-`,
`Rib Guide Lower, RH`); the centres are right and `solid.hole` removes less than a cut from
the plane (3: `lasermount`, `472-2121`, `Schneidführung`; cause not found); one behind an
earlier loss. Then a countersink or an end at a plane with the centre off a face, and holes
behind an earlier loss.
Of the other first departures (`tools/depart.py` on the 210 parts of run 71 that named one,
`docs/inventor/MAPPING.md` "Where a rebuild departs"), the largest cause of each kind that is
ours is settled: a profile hole that is also an outline, every piece of a chamfer's edge, a
fillet whose round the file ends before a smooth run. Open, by parts: extrudes with the
stand-in for "to next face" or `feature-bodies` 26, VE-150/151 Cladding compared at the wrong
step 10, Processor Heat Sink Mounting 5; chamfers on an edge between two curved faces 9 and
corner faces 5 (SolidCraft's), 11 not examined; fillets as wide as the face beside the edge
13 (SolidCraft's), the second set's tangent chain 5 (`M178-4001-XX` against `Engine Piston`),
a round with its centre on the edge 2, 5 not sorted. Next: the step "projected edges and
sketches on faces".

## What blocks the most

Read the current lists at the top of `out/check-report.md`; Inventor's counts are run 76's:

- **Parts that are not exact** (loss codes by parts): `sketch-face` 3030, `projection` 3017,
  `constraint-kind` 2911, `feature-kind` 2632 (sheet metal, surface features, loft kinds,
  emboss, coil, rib, face draft: stage 6), `feature-error` 2596, `feature-refused` 1023
  (SolidCraft's limits on fillets and chamfers), `constraint-mismatch` 937, `sketch-entity`
  889, `extrude-extent` 870, `feature-aside` 765.
- **No reference** (why the stored solid is not carried over): transform not identity 104;
  solid body not in the stream 97; SolidCraft leaves faces out 66, reads it as an open body 38
  or turns faces over 33 (looked at so far: "pcurves failed", sphere faces whose loops are all
  holes, bands with no free ruling on a sphere or torus); spline surface kinds (`cyl_spl_sur`
  31, `VBL_SURF` 21, edge off the surface 18); malformed tvertex 25; lump with several shells
  16.
- **Assemblies** (occurrences left out, by assemblies): `part-no-solid` 1018, `part-not-found`
  527, part not measured by SolidCraft 120 (not compared), `occurrence-no-document` 89,
  `part-solid-refused` 32.
- **Fusion files that do not open exact** (run 14, by files; the list is in
  `out/fusion/check-fusion.md`): a body SolidCraft reads with faces left out 35 or as open 28
  (not confirmed, left out); occurrences not read 25; the reader's refusals: lump with several
  shells 21, `VBL_SURF` 15, edge 15 or vertex 12 off a spline surface, vertex off an intcurve
  13, body not closed 11, edge shared by more than two faces 10, a left-handed
  `helix_spl_circ` 8. The body reasons are Inventor's too: one fix in the shared reader moves
  both.
- **Fusion histories** (run 14, files where it is a component's first reason): Split 92,
  history not checked 81, DeleteFace 79, PasteBodies 69, RemoveBody 66, Shell 60,
  ComponentFromBodies 53, MoveFace 41, a solid that differs in every number 41, a feature
  SolidCraft does not build 41, Sweep 35, Loft 34.
- **Time and memory**: no result in 300 s for 57 assemblies and 19 parts (run 76), 15 Fusion
  designs, 21 files opened as designs and 14 through the plugin (run 14; 7, 11 and 16 in run
  13), after the retry. No verdict but time was lost: `Kitbot 2026 with Bumpers.f3d` and
  `Orbiter Toolhead Sensor Mount v3.f3d` (3 MB) were SOLIDS and are TIMEOUT. Whether 0.68.0 is
  slower on them than 0.62.0 was not measured. Assemblies and plugin stages run with `--jobs
  4`, Fusion's plugin stage with 2. Of the 7 assemblies that differ, 5 are designs larger than
  SolidCraft's 256 MB limit for a design file; 2 (`Bot 2.iam`, `flip down main_MIR.iam`) have
  one body whose box is 0.002 to 0.004 mm off on the weak check while volume, area and centre
  agree: not looked into.

## Waiting for SolidCraft

- Feature request 22: an importer cannot ask whether it has the `input_folder` approval.
- Feature request 24: the tangent of two round faces as a constraint.
- Feature request 25 (#21712): `evaluate` runs five commands only, so the plugin writes no
  constraints.
- A joint limit with one end in use is never written (SolidCraft's limit is a pair).
- An importer reads below the opened file's folder only; a folder picker or access above it
  would lift the limit for assemblies whose parts lie elsewhere.

## Open from stage 2 (assemblies)

- Assemblies that run out of time in 300 s: the limit is not raised; the remedy is SolidCraft's
  speed or a longer `--timeout`.
- The assembly's features as editable features: stage 6.
- The grounded flag (presumed), suppression, flexible sub-assemblies and whether a parent
  shows what a sub-assembly's own view hides (FORMAT.md "Which occurrences a view hides":
  the pair of files it takes) need files saved for the purpose (`docs/TEST-FILES-WANTED.md`) or the owner's
  look in Inventor. Until then such occurrences are shown and named.
- Patterns of occurrences as patterns (placing does not need them).
- Constraints: mate of a line and a plane, sides on work geometry, the directed angle (no bit
  found for its sense).
- Named, not fixed: item flag 0x400 unproved, kind code 11 by its look, 5 changed solids
  SolidCraft does not measure, 9 bodies no participant names, cosmetic welds kind 4.

## Open points and unverified assumptions

Parts:

- A part's work planes, axes and points are fixed construction geometry, hidden as the file
  hides them, when the part is opened alone; inside an assembly they are counted and left
  out, and a part that comes in there as its stored solid does not say how many it has. A
  UCS is named and not carried over. A part's active design view (89 parts have one) is
  presumed to hide what it names, as an assembly's does: a pair of files would settle it.
- The annotations folder of a part is skipped with no loss item.
- `dish-shaped.ipt` `max_losses` was raised 10 → 11 (honest order shows a hidden loss); owner
  may revert.
- Fixture files embed the save paths of the owner's machine; decide before publishing.
- Profile picks are fixed points in the plugin's document; they do not follow parameter edits.
- One-sided revolve below 360°: direction rests on 8 vertex cases, no exact part confirms it.
- A blind hole whose centre is not on a face may come out with another depth (check catches it).
- `Clutch Nut.ipt`: everything carried over, area +0.0027 %, unexplained.
- `bar.ipt` (owner's part) still differs: Fillet1 is refused as too large and Mirror3 mirrors it.
- Fillet picks after a through-all stand-in (extent kinds 4, 12) are trusted; a wrong body
  there is caught by the check only, not by a loss item of its own.
- Fillet and chamfer edges: carrying over a feature that used to be lost can make a part worse
  (later sketches go back to face picks and projections).
- Suppressed pattern instances not found in the bytes; pattern enum `8b2be62e` not understood.
- Imported bodies: which history step belongs to which feature is not decoded (the rule is "the
  step that made the body record"); bodies split or combined later were not studied; the 51
  second features on a body already brought in are set aside on the evidence that no step
  belongs to them. `Steel Pipe 1-2 in (4347K311).ipt` and `13-M3-Screw.ipt` differ with nothing
  dropped after an imported body; the imported body was not measured on its own.
- Shell: properties 6, 7, 8 (and 10 in release 2027) are not understood and not used; no 2027
  part with a shell comes out exact; on a part with several bodies the shell names no body.
- Sweep: orientation value 1 is taken as "parallel" on straight paths only; the taper property
  and the guide rail's bound are not decoded; no sweep was checked at its own history step.
- A join from a sketch on a face reaches only that face's body (`20-128 Mitre Connector`, 5).
- Two-sided extrudes: the cap kinds of the second side rest on statistics; taper with two
  sides is refused and untested (no corpus part has it).
- Extrude extents: 6 of 34 extrudes of kinds 4 and 12 looked at depart at their own step (cause
  not established, e.g. `VE-150 Cladding.ipt` Extrusion7 ends short on a cone); their loss is
  "degraded", which can hide the feature to blame. Property 30 of extent 12 is unknown. The
  face rule is not used on splines.

Stored solid:

- Which bodies of the stored solid count (kind byte 0) is inferred from statistics.
- Cone faces, self-cutting tori, the sphere pole rule: closed imports only, no hand-checked
  volume. New face types were never cross-checked against a lossless history (none exists).
- A reference without a matching history rests on "closed, every kernel face present, no
  remark". The thin-ring rule is empirical (inner radius above 0.9 of the outer).
- Edges where the solid touches itself: the radial order and the material rule rest on corpus
  statistics (694 of 694 rings), not on a geometric check; only rings of four are accepted.

Both systems:

- The status colours: blue inside an Inventor assembly and yellow in either system are
  covered by unit tests only.
