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

- May the importer write small sketches and cuts the designer never made, where SolidCraft builds a chamfer's corner
  otherwise than Fusion? Example: eight cuts in place of the corners of Chamfer1 would free the three `Soft Jaw.f3d`,
  and may help `110mm_Y_alignment_spacer_x2.f3d` and the PrintNC rails. Recommendation: no, the history would no longer
  be the designer's. Until then these files open as their exact solids.
- May a stored solid that SolidCraft 0.72.1 no longer measures be reported to SolidCraft? Example: `2.75 Omni.ipt` (VEX),
  its body of 1909 faces: 22435.03 mm³ on 0.68.0, no volume on 0.72.1 from the same STEP text, in 163 s instead of 73 s.
  Recommendation: yes, with the STEP file attached. Until then three of its wheel assemblies count as no longer exact.

Taken, and can be undone:

- Fusion's full run gives each file 900 s instead of 300, so that the largest designs (the
  `PrintNC V4` files) are measured and not kept as timeouts: the plugin sets a user no limit
  either. It can make that run up to about four hours longer.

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
holes, Combines, OffsetFaces, circular patterns, cosmetic
threads, a Form as the solid it made: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design checked
as it is handed over.

**`EnderWire-Open-Initial.f3z`** held 32 components with their history in
run 12. A design of many solids is opened whole only once the histories
stand among themselves: run alone it gives 39 components as history in about 420 s (650 s
before; 0.4.1 took 613 s under the same load), the bodies measured alone being the largest
cost (240 s, cached in a run). The plugin gives the same histories as the command line, in 315 s.
Since then 77 histories are kept (61 in run 15) and it takes 991 s with nothing cached: 261 s the
bodies alone, about 685 s the histories, of them 207 s `LED Carrier`, whose Chamfer2 SolidCraft
refuses only after minutes (read since the Loft is). No rule from the geometry cures it; it
stays a TIMEOUT in a full run, as in run 15.

**Order of the history work, by whole files** (owner: a file should open with its whole
history). Measured on ba05deb of 2026-12-24 (`tools/fusion_blockers.py --whole`) against the check
of run 15: 550 files hold a history, in 4049 components that can have one (a component of base
features only, or of a design that stores none, has nothing to import and is not counted); 2 files
were not read (`DECODE_Differential_Turret_Fusion360.f3z`: 300 s; `OpenEarable ExG Earpiece.f3z`:
no ZIP end record). **149 files are whole**, 1687 components hold their history; **116 more files**
and 1086 components are read since and wait for the check. The other 285 are held by the check
alone 92, the reading alone 103, both 32, bodies with no chain, alone or beside others, 58.

**At most 368 files are whole once the reading is complete**, 492 were SolidCraft to keep every
history read. The order today, by whole files gained: profile regions 0 (the two files it alone held, `IC Bike SE v8.f3d` and `DUAL Encoder.f3d`, are held by more: SolidCraft refuses the first's fillets, DeleteFaces and OffsetFaces; the second's Extrude7, long before that profile, cuts a body the history does not make), extents at an object 0 (what is left SolidCraft does not have),
profiles of faces 5, DeleteFace of other surfaces 2, single curves and several sketches 0 (read as far as it gains; `Splad v25.f3z` now stops at a fillet SolidCraft refuses), Emboss 8
(large; on a flat face it is read, the curved ones stay), Loft 0 (what is left SolidCraft builds as another body). Of the 13 files held
only by a history that is read whole and differs from the stored solid, 6 are cured, 6 are
SolidCraft's (`docs/fusion/REFUSALS.md`) and one now stops at a fillet.

The table below was measured on f5a51a1; its counts of whole files are of then, its words of today.
Each row adds to the ones above it. All are **upper bounds**, far above what a step has given so
far (Split: 9 estimated, 1 gained): a step counts as reading every form of its reasons, and a
history read since the check counts as passing it. The order is the whole files gained for the
size of the work (small 1, medium 2, large 4), looking up to three steps ahead; the size of a
row marked ~ is a guess. "Holds" is components / files / files it alone holds back.

| Step (what is left of it) | Size | Whole files gained | Whole so far | With SolidCraft's refusals lifted | Holds |
|---|---|---|---|---|---|
| 1. Profiles of faces, the rest: face not read (3 / 2 / 2: `HapCompass`, `FlangeCutter`; two forms of the recipe are in `docs/fusion/FORMAT.md`, not decoded), several faces with one not read (2 / 1 / 1), several copies of a face (1 / 1 / 1: `PrintNC-V3.0`), a revolve's (2 / 2 / 0), face not stored (1 / 1 / 0), a face of a component that stood elsewhere whose outline is not read (4 / 3: a weighted spline of degree 5, which a sketch of SolidCraft does not take). | medium | 3 | 189 | 264 | 20 / 12 / 2 |
| 2. Fillets, the rest: nothing more to gain on SolidCraft 0.68.0. A tangency weight (14 / 9 / 9) and a choice of chamfer corner (4 / 3 / 1) SolidCraft does not have; the variable radius (4 / 4 / 3, one component in three copies) lacks its law between the middle points; the two chord lengths also have a tangency weight (`docs/fusion/FORMAT.md`; the other forms are read) | small | 0 | 199 | 276 | |
| 3. Pattern of a DerivedBaseFeature (6 PrintNC files); the rest of the mirrors is held by something else as well (a Mirror or pattern of a Mirror or pattern is read, and one of a Thread with the size it sets: 5 components read) | medium | 1 | 205 | 282 | |
| 4. Extents at an object, the rest: a start on a curved or slanted face and an end at a body with several faces there, which SolidCraft does not have; a face not stored, an object not read (ends on curved and slanted faces, of a face's extrude, of either side and at a face that runs along the extrude are read) | small | 0 | 210 | 289 | |
| 5. DeleteFace: a point on a face with a spline surface is read; the 5 components read by it stay exact solids, each by another DeleteFace SolidCraft refuses (planar neighbours, corner of a round, tangent chain) | small | 0 | 210 | 291 | |
| 6. PCB boards: read (plating, slots, an outline from a derived sketch); all 11 boards of the corpus give exactly their stored solids, two still leave out one other body each | small | 0 | 216 | 295 | |
| 7. Profile regions, the rest (a sketch changed under an extrude has the regions the extrude's start faces show, where the file keeps them: about 34 components read): a loop not closed by whole curves, pieces of a profile, no curve of a loop left, open profiles (thin extrudes along single sketch curves, of regions, of two sides and of a sketch whose component stood elsewhere are read: 1 whole file of 35 measured; the other components read by it stop at a later fillet or chamfer SolidCraft does not build). 16 files are left with such a component, each held by something else too; the lead for start faces of which some are gone is in `docs/fusion/FORMAT.md` | medium | 0 | 220 | 303 | 104 / 73 / 1 |
| 8. Loft, the rest: the 4 files it alone holds cannot be had from SolidCraft's loft (rails, three sections, a direction at an end: measured, another surface; `Biomecanichal...` a section that is no plane); left are a point, mapped points, a Loft's body moved, combined or brought into another component. A region with a hole and a mirror or pattern of a Loft are read: no file gained, the two components stop at fillets SolidCraft refuses (a Loft between two sections of sketch regions is read: 1 component, 1 whole file of 34 measured; a planar face as a section too: 4 components read, all still exact solids, three because SolidCraft refuses a shell, fillets or chamfers, `z_chain_guide.f3d` 4 mm³ off) | large | 7 | 227 | 311 | 46 / 34 / 5 |
| 8b. Sketch texts, the rest: a text beside sketch curves in one profile (their faces cannot be told apart), a text whose faces are not all kept, a taper on two sides (an extrude of a sketch text is read, its outline from the faces the extrude made, as plain curves with the loss `text-outlines`; text components that stay solids are held by profiles of faces, fillets and chamfers) | medium | | | | 206 / 39 / 7 |
| 9. Thicken (`BCE0AD0E`), the rest: one of a Form's surface body, and of a surface a Loft or an extrude of sketch curves makes, is written (`7-5`, `7-6 Example File.f3d` and `Turbine.f3d` have their history; `Design 16 v1.f3d` is read whole, but SolidCraft does not build its fillets). Left: a SurfaceOffset 11, two extrudes and a Revolve held by other features too, a SurfaceStitch; and a ComponentFromBodies of a body a Thicken made (4 components of `Micro Class Drone.f3d`) | large | 4 | 233 | 317 | 15 / 15 / 2 |
| 10. Bodies of another component, the rest: the two Moves, the ComponentFromBodies reasons (a Combine's tools of another component, those Fusion only kept a copy of, and a Combine whose result goes into a new component are read as their exact solids: 51 and 11 components read, 3 whole files measured) | large | 5 | 240 | 330 | |
| 11. OffsetFaces: faces on planes, cylinders, cones, tori, spheres and spline surfaces are read; left are a face not stored (8 components), no point inside, a face not read and another form (1 each), none held by it alone. The 21 components read by it stay exact solids: SolidCraft refuses the offset or stops at another feature (`docs/fusion/MAPPING.md` "OffsetFaces") | medium | 3 | 243 | 335 | 57 / 37 / 0 |
| 12. Other pattern forms: of faces that are no round hole's (a pattern or Mirror of an imported body's holes repeats a cut of the hole: 37 components read), symmetric with an extent and an even count (rectangular patterns on both sides of their start, with instances left out, and each copy by its body are read: 33 components read; a circular one of two instances over any angle too); the other Pipes (a Convert Mesh is read as the solid it made: 2 components read, no whole file; a round Pipe along a whole path of sketch curves is read: 7 components read, 1 whole file measured; an `Align` is read as the move it stores: 16 components read, 1 whole file measured; mesh features are passed over, the mesh bodies named as left out) | medium each | 3 each | 252 | 344 | 96 / 20 / 1 |
| 13. MoveFace, the rest: a record or a list of faces not read, a body not found (a MoveFace is read as one feature for each face it changes, a chamfer taken along made again: 39 components read, 5 whole by the importer's check; the rule for a turn is not confirmed on a file) | medium | | | | 139 / 45 / 1 |

The tool's own second row, profiles of a sketch text, of single curves and of several sketches
(270 / 77 / 7, 7 files, counted in "so far" from row 2 on), was mostly sketch texts, row 8b,
which are read now (FORMAT.md "Extrude", "A sketch text"). "So far" is approximate
where rows were put together. Left of Draft: `face not read` 3, `two angles` 2, inside a Mirror
or pattern 3. Left of Split: a curved face (`4-4 Sample File.f3d`), the order of more than two
lumps (`endstop` of `uniDelta.f3z`), a body as tool that is solid or a bent sheet (one flat
sheet is read: `Assem1.f3z` is whole). Left of SplitFace: a body as tool, several
tools (it is read by a plane, a planar face and sketch curves: 5 components read, 2 of them with
their history).

What earlier steps left and where to go on is in `docs/fusion/FORMAT.md` "Open questions" and
below. `Wheel-Assembly-W01` of `Top_Assembly_081426a.f3z`: one plugin build gave its history, every other the exact solid (SolidCraft's healing warning on the base solid); not explained. What is left of Sweep holds 40 / 24 / 1.

What the first rounds left, by components that name the reason (alone or beside others):
- `profile-curve` 175, the only kind of reason of 37: loop not closed by whole curves 136, no
  curve of a loop left 50, loop closed the other way round 13. The pieces name curves the
  sketch no longer holds, and no table from old to new ids is in the stream
  (`docs/fusion/FORMAT.md`).
- OffsetFaces 11 in 10 files, none alone: a face not stored 8 (its copy stands under other ids,
  `docs/fusion/FORMAT.md` "OffsetFaces"), three others 1 each. Where it is read SolidCraft may
  still refuse the offset ("no certified bound", "a blend on a moved face could not be taken
  off", "collapses onto its spine").
- ContourFlange is read, as SolidCraft sheet metal. Left: an angle of 0 and a flange with a width
  of its own; SolidCraft builds two flanges that meet at a corner otherwise and refuses a cut
  across a bend (`docs/fusion/MAPPING.md`).

How it was counted: `python3 tools/fusion_blockers.py --whole --report
out/fusion/check-fusion.json` (`autodesk2sc --history-blockers`: every reason of every
component). Its three lists name every blocker with the smallest file. The check holds 164
components in 104 files listed there as "not checked": 132 of them are features SolidCraft
refuses (run 15's command line gave the wrong name; the next run says `history-rebuild`).

Where those that differ, or stop in a feature, depart: 78 files up to 20 MB, 20 of them held by
the check alone, feature by feature against the steps the file keeps (`tools/fusion_depart.py`,
2026-12-22, on 0.68.0; components / files, by the first feature that departs):

- **A base-feature solid SolidCraft does not take** (SolidCraft's): 25 / 21, 8 files held by it alone
  (five Adafruit boards, `Voron2_Frame.f3d`, a McMaster screw, `6055 HSTX to DVI Adapter.f3d`).
- **A chamfer 0.4 mm² off** where cylinders run into the chamfered edge: `Soft Jaw.f3d`, 3 files held by it alone;
  the edges and the size are the file's, whose fault is not settled.
- Histories on an imported body that "needs repair before it can be modelled": about 15 files, refused. Mostly the
  file's own vertex tolerances, which STEP cannot carry; not explained: the VEX angles and channels and others
  (`docs/fusion/FORMAT.md` "Open questions" 5). In about 6 Adafruit files no feature uses the faulty body.
  The plugin keeps a few such histories the command line refuses (`evaluate` does not say the words).
- Files read whole whose history gives other solids, cause open: `Closed_Exhaust_Plate_MM` (`Component`):
  its thread Filetage1 ends where a later chamfer's cone begins, which only the file's step bodies show, and
  Chanfrein6 takes its edges from an older copy of the picked face (15.877 mm³ off, the file 24.555); it
  waits for a face outline SolidCraft cannot be given besides. `z_chain_guide` Loft1 and `nozzle_probe` C-Pattern1 are
  SolidCraft's (`docs/fusion/REFUSALS.md`). Read since its last hole form is: `sr42-keyboard.f3d` departs at
  Fillet13 (0.65 mm³ of 74 804, then Fillet15, 36 and 38; every hole is the file's). The others are SolidCraft's or have no feature that departs (`OneRing_v2`).
- Files read whole and held only by a blend SolidCraft refuses: about 30 (238 files of that kind checked on 2026-12-25).
  Checked against their bodies: nearly all are SolidCraft's limits (`docs/fusion/REFUSALS.md`). A refused blend is asked
  again without its chain and edge by edge (`Non_movable_piece.f3d` whole).
- Blends SolidCraft builds otherwise or refuses: 9 / 7 (`IntroCube.f3d` held by it alone). An
  import that builds fewer bodies: 4 / 2. Single ones: joins that build another number of bodies
  (`GT2 Idle pulley`, `spline`), Move1 of the water pump (2 files: the file did not move the body).
- Read since: a thread over a part of its length (5 / 5, the pen's files, each whole now), and a
  fillet's or chamfer's edge where an edge of another body lies (4 / 4, `CleanArm-01.f3d` whole).
  With the start of an extrude from a face set where no body is, `EnderWire-Open-Initial.f3z`
  has 54 of its 164 components, before 46.
- Read since: where a sketch stands (its frame, always) and which way an extrude runs (the
  frame's normal, always). On the 53 files up to 20 MB whose written history that changes: 152
  components with history, before 148 (`Solar Panel`, `UpperArm`, `Suporte_D435I`, `PropellerKeepout`), whole files 2 as
  before. The bodies that stood wrong or ran to the wrong side are right now up to a later step:
  `Head` of `TinyEngineer.f3d`
  departs at Fillet3, `shoulder v2` of `Iteration 1.f3z` at Extrude11;
  `SkeletonCenter` of `MOD_JOINT.f3z` is right up to a pattern whose copies cut nothing in SolidCraft.
- Read since: the features the feature list leaves out beside listed ones (a cut through the bodies of
  several components has an object in each, the list holds one; `docs/fusion/FORMAT.md` "One command,
  one feature in each component"). They are read at their place or refuse the component by name: 658 components
  of 164 files up to 20 MB have such features. On the 86 files this changes: 191 components with
  history, before 161 (`Nema23 Plate`, `led cover`, `[a]_Z_Carriage_Right`, `[a]_XY_Right`), whole files 0 as
  before. A body cut and pasted elsewhere is no longer imported a second time where it was: 158
  bodies in 38 components of 28 files; 3 components with history held that one body only
  (`PrintNC_Logo.f3d`, two `Shifter_Cover`) and are empty now. MoveBody `74479086` is read
  (`Reciprocating Motion.f3d`: 20 components with history, 3 stay solids).
- A join whose selections name no body is a new body, and a Combine takes all bodies of one extrude
  as tools (`planet 4 v2` of `MGB_3.f3z`, `Rotating Platform` of `tangletron-3000.f3z`). A join with
  a loose piece needs no form of its own while a later join connects it; only `Crankcase body` of
  the Radial Engine would need its regions split. Left of "one of an extrude's several bodies": the
  letters of a text (Prusawire Badge; SolidCraft refuses its Extrude5 in any order) and components
  with other blockers besides.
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
  body changed in another component 9 (its `Knob_Cup`), a Scale about another component's point (`MGB_3`; the others are read), Draft 2 (`z_joint_lower_x4.f3d`).
  Files over 20 MB are not checked, but for EnderWire: 54 components as before.
- Read since: where a Box or Cylinder stands, whose placement carries the plane from the component it was
  drawn on (`docs/fusion/FORMAT.md` "Box and Cylinder"). Of the files up to 20 MB 20 have one in a
  component that is read; on these 57 components with history, before 43 (`Spur Gear (13 teeth)` of
  ten `Case_Revision 1`, four of `uniDelta.f3z`, one by a turned Box), whole files 4 as before.
  `uniDelta.f3z` now waits for one component only (`endstop`: Split); the rest of `Case_Revision 1` for
  MoveFace, PasteBodies, ComponentFromBodies, Scale and Split. `SmartBike2k Assembly v5.f3z` (over 20 MB) is not checked.
- Read since: the Form (record class `6C90740C`; `docs/fusion/FORMAT.md` "Form"), as an import feature
  of the body the component's model blob keeps as the Form left it: SolidCraft has no feature for a
  T-spline (loss `forms`). Of the files up to 20 MB 28 have one, in 30 components, and 6 of them wait
  for nothing more. 2 have their history, rebuilt and exactly the stored solids, their files whole
  (`5-3 Exercise File.f3d`: boxes, the Form, a Move; `7-4 Example File.f3d`: a sketch and an extrude,
  the Form a surface), 2 more within the tolerance (`7-5`, `7-6 Example File.f3d`: the surface, thickened). 2 hold nothing but the Form (`2-16 End Result Sample File.f3d`, `4-6 Sample
  File.f3d`): nothing would be rebuilt, so they are their exact solids, counted with the components
  of base features only (`forms-only`, outcome `base`) and never as history; the report says that
  the shape cannot be edited.
  Left by the Form: 2 components with a Form of two or three bodies (which copy keeps which body is
  not in the bytes found: `Form Car Body Concept - Sample.f3d`,
  `BiomechanicalLegProsthesisWithSocket.f3d`), 3 with a Combine of a Form's body. The other 19 wait
  for other features: PasteBodies 7, `BF77AE1A` 5, Thicken 3, `16722593` 4, a base mesh feature 3,
  Split 2, Draft 2, ComponentFromBodies 2 (the one thing their file waits for: `BF77AE1A` in `2-17
  Surface Modeling Example File.f3d`, Split in 4-4, Draft in 5-2, a base
  mesh feature in `RightLeg.f3d`). No file over 20 MB is looked at.

Also ours: a fillet whose edge the body no longer has, which
SolidCraft builds on another edge (`ElbowBracket.f3d`, `docs/fusion/REFUSALS.md` "Looked at
and ours").

The timeouts of the opened stage (11: run 12's ten and EnderWire) and of the plugin (16, five
of them ended by a signal) are not looked into beyond EnderWire. `TechCNC_AP4060_25052026.f3d`
is near the limit since its `Vacuum table` comes with its history (262 s alone, 23 s in run 15):
a timeout there in the next full run is speed, not a wrong result. Also open:
- no profile bounded by a spline or an ellipse of a real file is confirmed by a built history
  (`docs/TEST-FILES-WANTED.md`);
- `Insert3` of `Case_Revision 1` builds 1 body where the file stores 2 (which lump of an
  extrude becomes which body);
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
