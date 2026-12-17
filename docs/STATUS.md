# Status

Replaced after every full corpus run. The numbers of every run are in `docs/results.json` and,
for Fusion, `docs/results-fusion.json` (tables: [RESULTS.md](RESULTS.md)), the plan in `docs/roadmap.json` ([ROADMAP.md](ROADMAP.md)), lessons in
[WORKING-NOTES.md](WORKING-NOTES.md); a new task starts from [TASK-BRIEF.md](TASK-BRIEF.md).

Last update: 2026-12-17: Inventor's run 74 and Fusion's run 12 on SolidCraft 0.62.0 (design
document `solidcraft/89`), each after its timeout retries. New since Fusion's run 10: revolves,
timeline items without geometry (joints, inserted and patterned components, decals) and circular
patterns in a component's history; a history SolidCraft refuses costs its own component only;
a body a join used up is left out where it lies wholly in the survivor (32 solids in 19 files).
**Known wrong**: about 410 more solids a join used up still come in beside the body that holds
them, in 73 files, and the check expects them too (`docs/fusion/MAPPING.md` "Bodies of a join or
cut"); the import report names each one, and the check counts them apart.

## Where it stands

| | Files | Result |
|---|---|---|
| Inventor parts (`.ipt`) | 17716 | 7338 exact, 85 within tolerance, 5154 import only, 3834 differ, 446 no reference, 768 no solid, 25 rebuild failed, 28 timeout, 38 error |
| The plugin would give | | 7411 history, 5147 import only, 3884 exact body, 1204 history unchecked, 70 not known |
| Inventor assemblies (`.iam`) | 8304 | 5922 exact, 1249 incomplete, 7 differ, 1032 no reference, 51 timeout, 43 error |

| Fusion designs (`.f3d`, `.f3z`) | 2383 in 691 files | 2161 solids, 24 incomplete, 93 no reference, 97 no solid, 7 timeout, 1 error |
| Fusion files opened as designs | 691 | 524 exact, 140 incomplete, 0 differ, 9 no reference, 7 no solid, 10 timeout, 1 error |
| Fusion files through the plugin | 691 | 524 exact, 132 incomplete, 0 differ, 7 no reference, 7 no solid, 1 refused, 20 timeout |
| Fusion files with feature history | 682 | 80 as checked history, 93 with that of some components (1041 of 3939 components with a history to import hold it) |

Fusion's run measures the solids the importer reads from each design as SolidCraft reads
them, then each file written as one design on the command line (`autodesk2sc FILE.f3d -o DIR`)
and opened, then what the installed plugin gives for it (`docs/fusion/MAPPING.md` "Writing a
design", "Checking a design", "Checking the plugin"). No file differs on either route. The
plugin refuses one file, a broken archive; no file is refused for its size and no body left
out for its work. The cost: a very large design runs many minutes and SolidCraft takes
several GB (only Cancel ends it). The 16 files that give no result through the plugin in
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

The milestone "Fusion designs (.f3d, .f3z)" of `docs/roadmap.json` is delivered with the
release that follows run 8: a design opens as its exact solids, and a component as its feature
history when SolidCraft builds exactly its stored solids from it (sketches with lines, arcs,
circles, splines and ellipses; extrudes, also from and to a planar face; fillets, chamfers,
revolves, holes, Combines, circular patterns, cosmetic threads: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design
checked as it is handed over.

**Order of the history work** (counted on run 12). Of 691 files 113 can never have a history
(base features only, or none stored) and 11 have no solids or were not read; 567 can, with
3961 components. Today 1037 components (554 distinct parts) of 172 files have one, 80 files
whole. Each row adds to the ones above it and is an **upper bound**: it counts every history
read as passing SolidCraft's check; today 1037 of 1304 (80 %) do. Sizes are
estimates; the bytes of steps 3, 4 and 6 to 8 were not looked at for this count.

| Step | Size | Components | Parts | Files | Whole files |
|---|---|---|---|---|---|
| 1. Sketch frame as a second candidate (`FORMAT.md` "A sketch whose frame is not its placement") | small | 1070 | 580 | 179 | 81 |
| 2. Bodies moved from another component: its later features on them, makers other than one extrude | large | 1240 | 697 | 216 | 92 |
| 3. Profile regions (`profile-curve`, `profile-pieces`), two sides, taper | medium | 1322 | 760 | 231 | 100 |
| 4. Fillets and chamfers with several selections, chains, other forms | medium | 1451 | 852 | 263 | 121 |
| 5. Profiles of faces, sketches of another component, the other extrude directions | medium | 1607 | 972 | 295 | 143 |
| 6. Patterns and mirrors, extents and starts at an object, sketch line subclasses and text | large | 2135 | 1143 | 321 | 167 |
| 7. Box, Cylinder, PCBExtrude; OffsetFaces | medium | 2307 | 1255 | 355 | 187 |
| 8. Tapped holes, modelled threads; Shell | medium | 2428 | 1336 | 381 | 218 |

Row 2 is far too high, and the rows below it with it: it counts every refused component as
freed. The features of the old component (`docs/fusion/MAPPING.md` "a moved body brings all
the features that act on it") can free at most 33 components (31 parts, 16 files, 11 of them
without a history today); 129 more wait for a kind that is not read in their chain (Box,
Cylinder, Scale, Split, OffsetFaces, DeleteFace, Shell), 64 hold an imported body. 7 of the
33 need step 1 first.

The three parts of step 6 pay together (26 files, alone 13, 4 and 8). Split, DeleteFace,
PasteBodies, RemoveBody and MoveFace come after: alone they free mostly imported solids with
one change.

The 267 components whose history is read and fails: 74 only an imported solid; 62 of step 2;
53 that SolidCraft does not build (its fillets and chamfers where looked at: `Tweezers.f3d`,
`finger shim v4.f3d`); 15 with bodies a join used up; 14 of step 1; 49 others, no common
cause found.

The timeouts of the opened stage (10)
are not looked into; those of the plugin (20) include five that took 110 to 290 s in run 10: three timed
alone against 0.4.0 took 160, 393 and 349 s (0.4.0: 237, 367, 255), so the limit, not a steady slowdown. Also open:
- no profile bounded by a spline or an ellipse of a real file is confirmed by a built history
  (`docs/TEST-FILES-WANTED.md`);
- a profile of several faces or of a face not kept alone (`profile-faces`), an extrude not along its sketch's normal
  (`extrude-direction`), the line subclasses of a sketch (`sketch-curve`);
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

Read the current lists at the top of `out/check-report.md`; the loss codes are run 58's, the rest run 65's:

- **Parts that are not exact** (loss codes by parts): `sketch-face` 3186, `projection` 3175,
  `constraint-kind` 3055, `param-formula` 2850, `feature-error` 2750, `feature-kind` 2634
  (sheet metal, surface features, loft kinds, emboss, coil, rib, face draft: stage 6),
  `feature-refused` 1227 (SolidCraft's limits on fillets and chamfers), `feature-aside` 1094,
  `constraint-mismatch` 970, `extrude-extent` 941.
- **No reference** (why the stored solid is not carried over): transform not identity 104;
  SolidCraft reads it as an open body 100, leaves faces out 91 or turns them over 33 (largest
  group left: "pcurves failed", about 42 parts, not examined; sphere faces whose loops are all
  holes; bands with no free ruling on a sphere or torus); solid body not in the stream 95;
  spline surface kinds (`cyl_spl_sur` 31, `VBL_SURF` 21, edge or vertex off the surface 28);
  malformed tvertex 25; lump with several shells 16.
- **Assemblies** (occurrences left out, by assemblies): `part-no-solid` 1022, `part-not-found`
  529, part not measured by SolidCraft 261 (not compared), `occurrence-no-document` 90,
  `part-solid-refused` 67.
- **Fusion files that do not open exact** (run 3, by files; run 5's counts are in `out/fusion/check-fusion.md`):
  a body SolidCraft reads as open 55 or with faces left out 43 (not confirmed, left out);
  structure not read 35 (older stream versions); the reader's refusals: lump with several
  shells 25, edge or vertex off a spline surface 35, `VBL_SURF` 16, vertex off an intcurve
  13, edge shared by more than two faces 12, body not closed 12, `cyl_spl_sur` 10;
  occurrences not read 22. The body reasons are Inventor's too: one fix in the shared reader
  moves both.
- **Time and memory** (run 74): 51 assemblies and 28 parts get no result in 300 s, twice (run
  72 on 0.54.1: 38 and 21): 0.62.0 reads some STEP solids much more slowly (`3386-T.ipt`). 10
  Fusion files opened as designs and 20 through the plugin. Assemblies and plugin stages run
  with `--jobs 4`, Fusion's plugin stage with 2 (3 reached the 14 GB cap on 0.62.0). Of the 7
  assemblies that differ, 5 are designs larger than SolidCraft's 256 MB limit for a design
  file; 2 (`Bot 2.iam`, `flip down main_MIR.iam`) have one body whose box is 0.002 to 0.004 mm
  off on the weak check while volume, area and centre agree: not looked into. Which parts and
  assemblies of run 72 are no longer exact was not kept (the timeout pass replaced the rows).
- **SolidCraft 0.62.0** (`docs/WORKING-NOTES.md` "SolidCraft 0.62.0 against 0.61.0"): slower
  STEP reads, an imported solid healed after the design opens (its measure depends on when
  it is asked), `Tuned Pipe.ipt` still refused, `Chip block.ipt` read as an open body. Not
  reported upstream yet (the owner's word).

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
