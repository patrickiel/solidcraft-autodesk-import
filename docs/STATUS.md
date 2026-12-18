# Status

Replaced after every full corpus run. The numbers of every run are in `docs/results.json` and,
for Fusion, `docs/results-fusion.json` (tables: [RESULTS.md](RESULTS.md)), the plan in `docs/roadmap.json` ([ROADMAP.md](ROADMAP.md)), lessons in
[WORKING-NOTES.md](WORKING-NOTES.md); a new task starts from [TASK-BRIEF.md](TASK-BRIEF.md).

Last update: 2026-12-18: Inventor's run 75 and Fusion's run 13 on SolidCraft 0.62.0 (design
document `solidcraft/89`), each after its timeout retries. Inventor's verdicts are those of run
74. New in a Fusion component's history since run 12: extrudes of two sides and with a taper,
Box and Cylinder, more fillet and chamfer forms, profiles of a sketch of another component,
extrudes whose direction is in the design's coordinates, OffsetFaces of planes and simple
cylinders; a history that changes another component's body costs only its own component.
**Known wrong**: 396 solids a join used up still come in beside the body that holds them, in
71 files, and the check expects them too (`docs/fusion/MAPPING.md` "Bodies of a join or
cut"); the import report names each one, and the check counts them apart.

## Where it stands

| | Files | Result |
|---|---|---|
| Inventor parts (`.ipt`) | 17716 | 7338 exact, 85 within tolerance, 5154 import only, 3834 differ, 446 no reference, 768 no solid, 25 rebuild failed, 28 timeout, 38 error |
| The plugin would give | | 7411 history, 5150 import only, 3884 exact body, 1208 history unchecked, 63 not known |
| Inventor assemblies (`.iam`) | 8304 | 5922 exact, 1249 incomplete, 7 differ, 1032 no reference, 51 timeout, 43 error |

| Fusion designs (`.f3d`, `.f3z`) | 2432 in 693 files | 2207 solids, 25 incomplete, 94 no reference, 98 no solid, 7 timeout, 1 error |
| Fusion files opened as designs | 693 | 524 exact, 141 incomplete, 0 differ, 9 no reference, 7 no solid, 11 timeout, 1 error |
| Fusion files through the plugin | 693 | 524 exact, 137 incomplete, 0 differ, 8 no reference, 7 no solid, 1 refused, 16 timeout |
| Fusion files with feature history | 684 | 92 as checked history, 117 with that of some components (1180 of 3920 components with a history to import hold it); through the plugin 94 and 113 of 676 (1157 of 3809) |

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

The milestone "Fusion designs (.f3d, .f3z)" of `docs/roadmap.json`: a design opens as its
exact solids, and a component as its feature history when SolidCraft builds exactly its stored
solids from it (sketches with lines, arcs, circles, splines and ellipses; extrudes, also of two
sides, with a taper, from and to a planar face; boxes, cylinders, fillets, chamfers, revolves,
holes, Combines, OffsetFaces of planes and simple cylinders, circular patterns, cosmetic
threads: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design checked
as it is handed over.

**`EnderWire-Open-Initial.f3z`** is TIMEOUT in run 13 (run 12: incomplete, 32 components with
their history). Since then a design of many solids is opened whole only once the histories
stand among themselves: run alone it gives 39 components as history in about 420 s (650 s
before; 0.4.1 took 613 s under the same load), the bodies measured alone being the largest
cost (240 s, cached in a run). Through the plugin it has no history: `inspect.measure` of the
whole design is 1.62 MB and a reply of `evaluate.run` holds 1 MiB (`docs/WORKING-NOTES.md`).

**Order of the history work** (counted on run 13). Of 693 files 113 can never have a history
(base features only, or none stored) and 10 have no solids or were not read; 570 can, with
4182 components. Today 1180 components of 209 files have one, 92 files whole. Each row adds to
the ones above it; the last column is what the step frees alone. All are **upper bounds**:
every history read counts as passing SolidCraft's check; today 1180 of 1488 (79 %) do. The
order is the files gained for the size of the work (small 1, medium 2, large 4, estimates),
looking up to three steps ahead. A step marked * rests on forms whose bytes were not looked
at, so its size is the least certain; one marked + is what a first round on the step left
refused. The table's first row not marked + follows the next task.

| Step | Size | Components | Files | Whole files | Alone: components / files |
|---|---|---|---|---|---|
| 1. Read since run 13, no gain: fillets and chamfers on spline and ellipse edges (of 24 components where it was the only reason SolidCraft refuses the blend in all: 15 "larger than the faces beside its edges", `docs/WORKING-NOTES.md`) + | medium | 1209 | 229 | 103 | 29 / 24 |
| 2. Not buildable from its record: PCBExtrude (drill centres only, no radii, no vias: `docs/fusion/FORMAT.md` "PCBExtrude and PCBHole"; lead: PCBHole) | small | 1232 | 236 | 105 | 23 / 7 |
| 3. Second round since run 13 (stale profiles mended: 13 components gained on 55 files, 1 file whole): profile regions (`profile-curve`, `profile-pieces`, `profile-open`; left: curves cut by unnamed curves, two concentric circles in one loop) + | medium | 1302 | 249 | 114 | 64 / 37 |
| 4. Mirrors of features, mirrors about a face | medium | 1334 | 262 | 123 | 25 / 21 |
| 5. Profiles of faces + | medium | 1399 | 269 | 127 | 53 / 21 |
| 6. Split | medium | 1433 | 278 | 131 | 31 / 11 |
| 7. RemoveBody * | small | 1468 | 288 | 138 | 20 / 14 |
| 8. Sketch line subclasses, curves off the plane * | medium | 1498 | 299 | 147 | 9 / 8 |
| 9. Shell * | medium | 1527 | 307 | 153 | 17 / 10 |
| 10. Chamfers of two distances or an angle, other fillet kinds | small | 1541 | 311 | 156 | 4 / 3 |
| 11. Other hole forms | medium | 1557 | 317 | 161 | 9 / 5 |
| 12. Patterns of features | medium | 1585 | 324 | 166 | 11 / 9 |
| 13. Fillets and chamfers with several selections or another layout, `fillet-set` * | medium | 1604 | 327 | 168 | 11 / 8 |
| 14. Extents and starts at an object | medium | 1692 | 337 | 175 | 23 / 14 |
| 15. Components with no extrude, revolve, Box or Cylinder among their features (`no-extrude`) * | small | 1729 | 340 | 175 | 37 / 25 |
| 16. Other pattern forms (faces, second direction, instances left out) * | medium | 1880 | 345 | 181 | 133 / 9 |
| 17. Other revolve forms | small | 1897 | 348 | 183 | 4 / 4 |
| 18. Profiles of a sketch text, of single curves, of several sketches * | medium | 2049 | 353 | 187 | 4 / 4 |
| 19. OffsetFaces of other faces + | medium | 2064 | 358 | 189 | 4 / 4 |
| 20. Sweep * | large | 2101 | 367 | 196 | 13 / 6 |
| 21. Tapped holes | small | 2135 | 369 | 198 | 25 / 4 |
| 22. Box and Cylinder with no placement (`primitive-place`) + | small | 2159 | 371 | 200 | 24 / 6 |
| 23. Modelled threads | medium | 2198 | 375 | 202 | 35 / 5 |
| 24. Extrudes not along the sketch's normal + | small | 2229 | 375 | 204 | 11 / 10 |
| 25. ContourFlange (`7AFA0A65`, sheet metal) * | large | 2267 | 375 | 204 | 24 / 1 |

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

How it was counted: the refusals of `tools/fusion_blockers.py` (`autodesk2sc
--history-blockers`: every reason of a component, not the first alone) and run 13's outcomes;
a component is free when each of its reasons is read. Moved bodies with all the features that
act on them (`docs/fusion/MAPPING.md` "a moved body brings all the features that act on it")
are a step of their own that was not counted on run 13: it needs each moved body's chain from
the records, and the chains wait for the other rows. Imported, pasted and unexplained moved
bodies, several at once, one of an extrude's several bodies and the copy or piece of a
mirror, pattern or Split stay refused in every row.

After the table come Moves and Combines with bodies of another component, DeleteFace,
MoveFace, Loft, PasteBodies and Emboss (large), Draft, Scale and patterns along an origin axis
(small to medium). With them all: 2905 components of 416 files, 244 whole.

The 308 components whose history is read and not kept: 163 differ from their stored solids (73
files), 57 SolidCraft does not build (38 files; its fillets and chamfers where looked at:
`Tweezers.f3d`, `finger shim v4.f3d`), 88 not checked (56 files: not asked or no answer).
Their causes were not sorted on run 13.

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
- **Fusion files that do not open exact** (run 13, by files; the list is in
  `out/fusion/check-fusion.md`): a body SolidCraft reads with faces left out 40 or as open 32
  (not confirmed, left out); structure not read 35 (older stream versions); occurrences not
  read 22; the reader's refusals: lump with several shells 20, edge 20 or vertex 16 off a
  spline surface, `VBL_SURF` 15, vertex off an intcurve 14, edge shared by more than two faces
  12, body not closed 12, a left-handed `helix_spl_circ` 8. The body reasons are Inventor's
  too: one fix in the shared reader moves both.
- **Fusion histories** (run 13, files where it is a component's first reason): Split 95,
  DeleteFace 78, PasteBodies 70, RemoveBody 68, Shell 59, ComponentFromBodies 53, MoveFace 43,
  a loop not closed by whole curves 37, Sweep 35, Loft 34; `streams` 35.
- **Time and memory** (run 75): 51 assemblies and 28 parts get no result in 300 s, twice (run
  72 on 0.54.1: 38 and 21): 0.62.0 reads some STEP solids much more slowly (`3386-T.ipt`). 11
  Fusion files opened as designs and 16 through the plugin. Assemblies and plugin stages run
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

Both systems:

- The status colours: blue inside an Inventor assembly and yellow in either system are
  covered by unit tests only.
