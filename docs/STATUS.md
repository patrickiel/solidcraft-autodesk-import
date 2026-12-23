# Status

Replaced after every full corpus run, except its first section. The numbers of every run are in
`docs/results.json` and, for Fusion, `docs/results-fusion.json` (tables:
[RESULTS.md](RESULTS.md)), the plan in `docs/roadmap.json` ([ROADMAP.md](ROADMAP.md)), lessons in
[WORKING-NOTES.md](WORKING-NOTES.md); a new task starts from [TASK-BRIEF.md](TASK-BRIEF.md).

Last update: 2026-12-23: Inventor's run 77 and Fusion's run 15 on SolidCraft 0.68.0 (design
document `solidcraft/96`), one run each, no timeout pass.
**Known wrong**: 396 solids a join used up still come in beside the body that holds them, in
71 files, and the check expects them too (`docs/fusion/MAPPING.md` "Bodies of a join or
cut"); the import report names each one, and the check counts them apart. A body cut from one
component and pasted into another comes in at both places: 158 bodies in 28 files up to 20 MB
(cured since, not in 0.5.0).

## Waiting for the owner

Kept current at all times: what is open to the owner, and the choices taken that the owner may
undo. An item leaves when it is answered.

Nothing is open.

## Where it stands

| | Files | Result |
|---|---|---|
| Inventor parts (`.ipt`) | 17716 | 7363 exact, 86 within tolerance, 5152 import only, 3817 differ, 449 no reference, 768 no solid, 24 rebuild failed, 19 timeout, 38 error |
| The plugin would give | | 7435 history, 5149 import only, 3867 exact body, 1204 history unchecked, 61 not known |
| Inventor assemblies (`.iam`) | 8304 | 5918 exact, 1246 incomplete, 7 differ, 1033 no reference, 57 timeout, 43 error |

| Fusion designs (`.f3d`, `.f3z`) | 2433 in 694 files | 2208 solids, 24 incomplete, 87 no reference, 98 no solid, 15 timeout, 1 error |
| Fusion files opened as designs | 694 | 555 exact, 102 incomplete, 0 differ, 8 no reference, 7 no solid, 21 timeout, 1 error |
| Fusion files through the plugin | 694 | 554 exact, 98 incomplete, 0 differ, 7 no reference, 7 no solid, 1 refused, 27 timeout |
| Fusion files with feature history | 672 | 149 as checked history, 139 with that of some components (1699 of 3837 components with a history to import hold it); through the plugin 151 and 130 of 666 (1511 of 3290) |

Fusion's run measures the solids the importer reads from each design as SolidCraft reads
them, then each file written as one design on the command line (`autodesk2sc FILE.f3d -o DIR`)
and opened, then what the installed plugin gives for it (`docs/fusion/MAPPING.md` "Writing a
design", "Checking a design", "Checking the plugin"). No file differs on either route. The
plugin refuses one file, a broken archive; no file is refused for its size and no body left
out for its work. The cost: a very large design runs many minutes and SolidCraft takes
several GB (only Cancel ends it). Of the 27 files that give no result through the plugin in
300 s all but `wheel_mesh.f3d` are such designs; the check's limit is not the plugin's, which has none. Three files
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
threads, a Form as the solid it made: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design checked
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
| 2. Read since run 13 (6 files whole, each confirmed: `Basic_Arduino`, `tutorial2` to `tutorial5`, `Schematic practice`; the 24 copper and soldermask components are counted with base features only; left: plated holes, slots): PCBExtrude, PCBHole | small | 5 | 134 | 180 | 35 / 12 / 5 |
| 3. Read since run 13 (24 components in 6 files gained, each confirmed; the files are whole by row 2): Box and Cylinder with no placement (`primitive-place`) | small | 5 | 139 | 185 | 24 / 6 / 0 |
| 4. Read since run 13 (on the 19 files it changed: 14 components gained, 5 designs whole; left: bodies of another component 12, mirrors of faces 10, a Mirror or pattern inside a Mirror 19): mirrors of features, mirrors about a face + | medium | 9 | 148 | 195 | 138 / 82 / 9 |
| 5. Read since run 13 (sketches drawn inside a base feature, several sketches in one plane: of the 8 files held back by them alone 6 are now whole; left: sketch texts, whose outlines the file does not hold, and single curves, which free no file): profiles of a sketch text, of single curves, of several sketches | medium | 9 | 157 | 205 | 293 / 91 / 8 |
| 6. Read since run 13 (of the 48 components with bodies that this step alone holds back 11 now have their history, 1 file whole: `Optical Path Casing.f3d`; most others are read and stopped by SolidCraft's fillets and offsets or differ; left: outlines with no curve left, loops the sketch closes in several ways): profile regions | medium | 8 | 165 | 213 | 213 / 115 / 4 |
| 7. Read since run 13 (the face by the number its pick's copy keeps, any outline; on 28 files, 13 of them newly read: none lost, 2 whole: `cover-arrow-vertical v4.f3d`, `7.000 HS Shaft`, and 5 components of `ROBOTIC ARM.f3z`; files over 12 MB not checked): profiles of faces | medium | 6 | 171 | 221 | 313 / 112 / 3 |
| 8. Read since run 13 (on 12 of the 13 files with a component it lets through: 8 components gained, 2 files whole: `[a]_latch.f3d`, `Geneva Wheel Mechanism v1.f3d`; `2602e-worlds-robot.f3z` needs more than 5 GB and is not checked; left: 6 components, three of them with a profile whose curves lie about 3e-9 cm apart in height, the other three each for a reason of its own): sketch line subclasses, conics, curves off the plane | medium | 5 | 176 | 226 | 279 / 83 / 3 |
| 9. Read since run 13 (of 12 files it newly lets through 7 checked: 6 whole): Split | medium | 10 | 186 | 238 | 202 / 99 / 2 |
| 10. Read since run 13 (a removed body is no longer imported with the exact solids; of the 146 components it held back 108 still have a RemoveBody that is not carried over, 78 of them only behind a feature that is not read, most often Split; of the 71 files the 49 up to 16 MB and two larger ones are checked: 1 component and 1 file gained: `Design 7 v2.f3d`; left: bodies of another component 22, one of the several bodies of a pattern or an extrude 6): RemoveBody | small | 7 | 193 | 245 | 145 / 71 / 2 |
| 11. Read since run 13 (all 69 files with a Shell read, the 13 with a component it lets through checked: 15 components gained, 1 lost, 1 file whole: `[a]_60mm_fan_blank_insert_x2.f3d`; lost: `Bracket` of `Roof+Mounted+Solar+Panel+Array+IND.f3d`, a mirror SolidCraft refuses behind `Front Rail`'s history; left: 31 components, most often a face with a spline edge 6; several copies of the face, 9 then, is answered since): Shell | medium | 7 | 200 | 252 | 103 / 60 / 2 |
| 12. Read since run 13 (58 of the 61 components are past their hole; on 26 of the 38 files, up to 20.5 MB, checked: 3 components gained, 3 files whole; 9 more now read in four larger files are not checked; left: a point of kind 12 2, a second point off the axis 1; one hole on a curved face differs): other hole forms | medium | 7 | 207 | 260 | 61 / 38 / 1 |
| 13. Read since run 13 (chamfers of two sizes, the first on the face to the left of the edge; on the 63 files up to 20 MB with a chamfer or fillet not read: the components stopped by a chamfer's first face 58 before, 13 now, 3 components gained, 2 files whole: `24wp_16.4-14.4_diameter_test_cone_open v2.f3d`, `Design 6 v1.f3d`; most others wait for another feature; left there: 13 chamfers whose faces are not told, a header of 2 or 3 2, and the fillets SolidCraft has no form for or nothing would check: no radius 11, tangency weight 11, variable radius 3, no edge set 3, chord length 1): chamfers of two distances or an angle, other fillet kinds | small | 3 | 210 | 263 | 97 / 56 / 2 |
| 14. Read since run 13 (the Form, an import feature of the body its model blob keeps of it: all 38 Forms of the 28 files up to 20 MB are read; of the 4 files it alone held back 2 are whole by a rebuilt history, checked, and 2 hold nothing but the Form: counted with base features only, no history; left: a Form of several bodies 2 components, a Combine of a Form's body 3): record class `6C90740C` ~ | medium | 6 | 216 | 269 | 32 / 28 / 4 |
| 15. Read since run 13 (files up to 20 MB: 93 components in 54 files left, 146 in 80 before; on the 58 files with such an extrude in a written history: 119 components with history, before 111, whole files 8 as before; left: an end at a face that is no plane 52, at a slanted face 17, at a body 11, at a vertex 8): extents and starts at an object | medium | 5 | 221 | 276 | 319 / 100 / 1 |
| 16. Read since run 13 (the picked face among several kept ones, in every component that had it; 20 components now have nothing left unread: 7 checked, of them 1 gained and its file whole (`[a]_Railstops_x6.f3d`), 6 differ or do not build, 13 in files over 100 MB not checked; left: rule fillets and fillets without a size 20 components, a chamfer header with 2 or 3 in 3, lost picks 1): fillets and chamfers with several selections or another layout | medium | 7 | 228 | 283 | 113 / 38 / 1 |
| 17. Read since run 15 (instances left out, one instance, cuts that remove nothing; with row 18 on `FlangeCutter.f3z` 59 components before, 71 now, and on `New assembly` 10 before, 13 now, none lost): other pattern forms | medium | 5 | 233 | 289 | 242 / 33 / 1 |
| 18. Read since run 15 (a pattern or Mirror of faces repeats the features that made them; some components with one still differ, `docs/fusion/FORMAT.md`): patterns of features | medium | 5 | 238 | 295 | 65 / 31 / 0 |
| 19. Read since run 13 (two angles and symmetric: no part confirmed exact yet): other revolve forms | small | 2 | 240 | 297 | 34 / 17 / 1 |
| 20. Draft | medium | 6 | 246 | 304 | 39 / 21 / 1 |
| 21. Read since run 13 (files up to 20 MB: every extrude of a sketch runs along its normal, no component left): extrudes not along the sketch's normal | small | 2 | 248 | 307 | 75 / 40 / 0 |
| 22. Modelled threads | medium | 3 | 251 | 312 | 70 / 29 / 1 |
| 23. Moves and Combines with bodies of another component | large | 9 | 260 | 324 | 413 / 101 / 1 |
| 24. OffsetFaces of other faces | medium | 4 | 264 | 329 | 99 / 60 / 0 |
| 25. Read since run 15 (drilled to the thread's minor diameter: about 18 components confirmed in 6 files): tapped holes | small | 2 | 266 | 332 | 47 / 11 / 0 |
| 26. Read since run 15 (on 31 files with one: components with history 173 before, 180 now, 1 file whole: `Pen Tip Add Features.f3d`, none lost; SolidCraft refuses 13 of the 26 components checked, most by neighbours it does not extend; left: faces on spline surfaces 40; 14 components in large files not checked): DeleteFace | large | 7 | 273 | 341 | 200 / 81 / 2 |

After the table: Loft, MoveFace and PasteBodies (large, 7 files each), what is left of Sweep (read since
run 15: a region along sketch curves or an arc edge, 2 files whole: `safety pin v2.f3d`,
`6-12 Example File.f3d`; left: cuts 26 components, profiles of faces 7, guide rails, both ways,
several, closed or non-circular edges), Scale 2, and 39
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
  inside the face 8, three others 1 each. The first is answered since, for a Shell too (the
  number of the pick's copy; files up to 20 MB: none of 15 components left, 3 of them now
  their history, `face not stored` 5 where it was 16); the 12 others wait for Split, a face
  that is a profile kept several times, unread kinds (`BF77AE1A`, PasteBodies, Align). Where it
  is read SolidCraft may still refuse the offset ("no certified bound", "a blend on a moved
  face could not be taken off").
- ContourFlange is the first reason of 35 components of issue 16's file
  (`issue-16-flangecutter/FlangeCutter.f3z`), the only one of 24.

How it was counted: `python3 tools/fusion_blockers.py --whole --report
out/fusion/check-fusion.json [--checked FILE]` (`autodesk2sc --history-blockers` with the
binary of 2026-12-18: every reason of every component; the check's word of run 13, and for
the 111 files with a history SolidCraft did not build, one not checked or one read since, the
check run again with that binary). Its three lists name every blocker with the smallest file.

The check holds 420 components that are read (one of several refused features is under each
of them here): 165 differ from their stored solids (74 files), 83 have a blend or an offset
SolidCraft refuses (51 files), 32 a
base-feature solid it does not take (24 files: seam edges added, edges off their faces,
"needs repair"), 89 sit in 7 designs not opened in time, 11 in one whose `bodies.check.json`
is over SolidCraft's largest file (`Prusawire.2026.R1_Modeled_Belts.f3z`).

Where those that differ, or stop in a feature, depart: 78 files up to 20 MB, 20 of them held by
the check alone, feature by feature against the steps the file keeps (`tools/fusion_depart.py`,
2026-12-22, on 0.68.0; components / files, by the first feature that departs):

- **A base-feature solid SolidCraft does not take** (SolidCraft's): 25 / 21, 8 files held by it alone
  (five Adafruit boards, `Voron2_Frame.f3d`, a McMaster screw, `6055 HSTX to DVI Adapter.f3d`).
- **A chamfer 0.4 mm² off** where cylinders run into the chamfered edge: `Soft Jaw.f3d`, 3 files held by it alone;
  the edges and the size are the file's, whose fault is not settled.
- Blends SolidCraft builds otherwise or refuses: 9 / 7 (`IntroCube.f3d` held by it alone). An
  import that builds fewer bodies: 4 / 2. An extrude of another form: `DeskPad`, `bearing-cap`, `Battery`. Single ones: `Hole1` of
  `Advance Design 2 v1.f3d` (2 components), joins that build another number of bodies
  (`GT2 Idle pulley`, `spline`), Move1 of the water pump (2 files: the file did not move the body).
- Read since: a thread over a part of its length (5 / 5, the pen's files, each whole now), and a
  fillet's or chamfer's edge where an edge of another body lies (4 / 4, `CleanArm-01.f3d` whole).
  With the start of an extrude from a face set where no body is, `EnderWire-Open-Initial.f3z`
  has 54 of its 164 components, before 46.
- Read since: where a sketch stands (its frame, always) and which way an extrude runs (the
  frame's normal, always). On the 53 files up to 20 MB whose written history that changes: 152
  components with history, before 148 (`Solar Panel`, `UpperArm`, `Suporte_D435I`, `PropellerKeepout`), whole files 2 as
  before. The bodies that stood wrong or ran to the wrong side are right now up to a later step:
  `base_link` of `quadruped-v2-may-2026.f3z` is 1.6 mm² off from its first extrude; `Head` of `TinyEngineer.f3d`
  departs at Fillet3, `shoulder v2` of `Iteration 1.f3z` at Extrude11;
  `SkeletonCenter` of `MOD_JOINT.f3z` is right up to a pattern whose copies cut nothing in SolidCraft.
- Read since: the features the feature list leaves out beside listed ones (a cut through the bodies of
  several components has an object in each, the list holds one; `docs/fusion/FORMAT.md` "One command,
  one feature in each component"). They are read at their place or refuse the component by name: 658 components
  of 164 files up to 20 MB have such features. On the 86 files this changes: 191 components with
  history, before 161 (`Nema23 Plate`, `led cover`, `[a]_Z_Carriage_Right`, `[a]_XY_Right`), whole files 0 as
  before. A body cut and pasted elsewhere is no longer imported a second time where it was: 158
  bodies in 38 components of 28 files; 3 components with history held that one body only
  (`PrintNC_Logo.f3d`, two `Shifter_Cover`) and are empty now. **Next** of these: MoveBody `74479086` (32 components of
  `Reciprocating Motion.f3d`), a RemoveBody of one of an extrude's several bodies.
- Read since: extrudes from or to a face with an offset from it, to a face from a start offset, two
  sides with an end at a face, a construction plane as the object, and the face by its copy's
  number, not its tags (`docs/fusion/FORMAT.md` "Extrude"). 8 components gained (`BKHM15 Riser`, `Button`,
  `Printer`, `Neck` twice, `limit-switch v0`, `[a]_XY_Left`, `push button swich`), none lost. Read and stopped by
  SolidCraft: `BF15 Riser` and `[a]_D2F_Cover` (a chamfer), `End Outer` (a fillet's corner); `BF12 Riser` and
  `End Outer` also miss part of their first extrude's profile (in `BF12 Riser`'s sketch two lines
  lie on each other). Of the kinds left only 6 components wait for nothing else: an end at a curved or slanted
  face or a body needs SolidCraft's `to` at a point of the rebuilt body (`docs/WORKING-NOTES.md`). Most others wait
  for a **profile of faces** that is not extruded from its plane to one side (15 components; **next**
  of these), DeleteFace 8, MoveFace 5.
- Read since: a body moved from another component brings every feature that acts on it
  (`docs/fusion/MAPPING.md` "A body moved into a new component"). On the 83 files up to
  20 MB with such a body: 116 components with history, before 102, and 2 more files whole (`Slider Joint
  Trial.f3d`, `4-2 Sample File.f3d`). One does not open (`Link` of `Parametric Cable Drag Chain.f3d`: SolidCraft joins bodies the
  file keeps apart); most others are now refused by what they wait for: Split 14 (the Wallets
  and a caliper; **next**), a Combine that keeps its tool 8 (`Stepper Crossbar` of `Case_Revision 1`), a
  body changed in another component 9 (its `Knob_Cup`), Scale 8, Draft 2 (`z_joint_lower_x4.f3d`).
  Files over 20 MB are not checked, but for EnderWire: 54 components as before.
- Read since: where a Box or Cylinder stands, whose placement carries the plane from the component it was
  drawn on (`docs/fusion/FORMAT.md` "Box and Cylinder"). Of the files up to 20 MB 20 have one in a
  component that is read; on these 57 components with history, before 43 (`Spur Gear (13 teeth)` of
  ten `Case_Revision 1`, four of `uniDelta.f3z`, one by a turned Box), whole files 4 as before.
  `uniDelta.f3z` now waits for one component only (`endstop`: Split); the rest of `Case_Revision 1` for
  MoveFace, PasteBodies, ComponentFromBodies, Scale and Split. `SmartBike2k Assembly v5.f3z` (over 20 MB) is not checked.
- Read since: the Form (record class `6C90740C`; `docs/fusion/FORMAT.md` "Form"), as an import feature
  of the body the component's model blob keeps as the Form left it: SolidCraft has no feature for a
  T-spline (loss `forms`). Of the files up to 20 MB 28 have one, in 30 components, and 4 of them wait
  for nothing more. 2 have their history, rebuilt and exactly the stored solids, their files whole
  (`5-3 Exercise File.f3d`: boxes, the Form, a Move; `7-4 Example File.f3d`: a sketch and an extrude,
  the Form a surface). 2 hold nothing but the Form (`2-16 End Result Sample File.f3d`, `4-6 Sample
  File.f3d`): nothing would be rebuilt, so they are their exact solids, counted with the components
  of base features only (`forms-only`, outcome `base`) and never as history; the report says that
  the shape cannot be edited.
  Left by the Form: 2 components with a Form of two or three bodies (which copy keeps which body is
  not in the bytes found: `Form Car Body Concept - Sample.f3d`,
  `BiomechanicalLegProsthesisWithSocket.f3d`), 3 with a Combine of a Form's body. The other 21 wait
  for other features: PasteBodies 7, `BF77AE1A` 5, `BCE0AD0E` 5, `16722593` 4, a base mesh feature 3,
  Split 2, Draft 2, ComponentFromBodies 2 (the one thing their file waits for: `BF77AE1A` in `2-17
  Surface Modeling Example File.f3d`, `BCE0AD0E` in 7-5 and 7-6, Split in 4-4, Draft in 5-2, a base
  mesh feature in `RightLeg.f3d`). No file over 20 MB is looked at.

Also ours: a fillet whose edge the body no longer has, which
SolidCraft builds on another edge (`ElbowBracket.f3d`, `docs/fusion/REFUSALS.md` "Looked at
and ours").

The timeouts of the opened stage (11: run 12's ten and EnderWire) and of the plugin (16, five
of them ended by a signal) are not looked into beyond EnderWire. Also open:
- no profile bounded by a spline or an ellipse of a real file is confirmed by a built history
  (`docs/TEST-FILES-WANTED.md`);
- `Insert3` of `Case_Revision 1` builds 1 body where the file stores 2 (which lump of an
  extrude becomes which body);
- a suppressed Combine is not decoded (`body-used-up` rests on one byte of the body record);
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

Read the current lists at the top of `out/check-report.md`; Inventor's counts are run 77's:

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
- **Fusion files that do not open exact** (run 15, by files; the list is in
  `out/fusion/check-fusion.md`): a body SolidCraft reads with faces left out 34 or as open 27
  (not confirmed, left out); occurrences not read 25; the reader's refusals: lump with several
  shells 21, `VBL_SURF` 15, edge 13 or vertex 12 off a spline surface, vertex off an intcurve
  13, body not closed 10, edge shared by more than two faces 9, a left-handed
  `helix_spl_circ` 8. The body reasons are Inventor's too: one fix in the shared reader moves
  both.
- **Fusion histories** (run 15, files where it is a component's first reason): history not
  checked 104, DeleteFace 74, PasteBodies 69, a feature SolidCraft does not build 54,
  ComponentFromBodies 46, MoveFace 40, Sweep 34, Loft 33, a Combine with bodies of another
  component 27, a solid that differs in volume, area and centre 25, Draft 21, a sketch text 21.
  To look into: `1st stage planet carrier` of `Iteration 1.f3z` and `90065A113` of
  `Case_Revision 1 v19.f3d` (plugin) had their history in run 14 and SolidCraft's rebuild
  refuses it now.
- **Time and memory**: no result in 300 s for 57 assemblies and 19 parts (run 77), 15 Fusion
  designs, 21 files opened as designs and 27 through the plugin (run 15). The 13 new ones are
  all the plugin's: files whose histories are read now and take longer to check (the three
  Voron assemblies, `V0.2R1_Master_Assembly.f3d`, two PrintNC Metalcutters and their cabinet,
  `Full Field.f3d`, `Kitbot 2026 with Bumpers.f3d`, `Ender SW Release_2.f3d`,
  `RCM_f360_archive.f3z`, `EnderWire-Open-Initial.f3z`), and one small file,
  `wheel_mesh.f3d`: exact in 3 s before, 225 s on the command line now. Assemblies and plugin stages run with `--jobs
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
