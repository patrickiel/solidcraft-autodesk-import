# Status

Replaced after every full corpus run, except its first section. The numbers of every run are in
`docs/results.json` and, for Fusion, `docs/results-fusion.json` (tables:
[RESULTS.md](RESULTS.md)), the plan in `docs/roadmap.json` ([ROADMAP.md](ROADMAP.md)), lessons in
[WORKING-NOTES.md](WORKING-NOTES.md); a new task starts from [TASK-BRIEF.md](TASK-BRIEF.md).

Last update: 2027-01-02: Inventor's run 81 on SolidCraft 0.80.0 (design document
`solidcraft/110`). Fusion's numbers are still those of its run 17 on SolidCraft 0.72.1 (the code
of 0.6.1); its run on 0.80.0 is under way.
**Known wrong**: 252 solids a join used up still come in beside the body that holds them, in
62 files, and the check expects them too (`docs/fusion/MAPPING.md` "Bodies of a join or
cut"); the import report names each one, and the check counts them apart.

## Waiting for the owner

Kept current at all times: what is open to the owner, and the choices taken that the owner may
undo. An item leaves when it is answered.

Nothing is open.

### Answered, in force

- An Inventor sheet's flat pattern is not passed over when that is only likely (owner, 2027-01-02): only what the stored
  solid's own history proves counts. Example: `Bottom Bracket.ipt` (5 copies) stays its exact solid.
- Issue #22's reporter gets one answer once the release that holds the fixes is out (owner, 2027-01-02): two of the leads
  are fixed in it (a 45 degree chamfer between faces that are not square, a profile of several outlines); for the others
  no file of ours shows the case, so the answer asks for one through the upload page. The leads are in
  `docs/fusion/FORMAT.md` "Open questions" item 4.12.
- The two reports the owner allowed on 2026-12-30 are posted (2027-01-02, seen on SolidCraft 0.80.0, each with a small
  design of our own): #46551, "unknown profile" where a conic runs a few nanometres inside a circle before it ends on it
  (Extrude11 of `Minolta 2006-3309-2 v9.f3d`), and #46552, copies of an extrude that starts on a cylinder start level when
  the design gives the face by a point under the feature (C-Pattern1 of `Tire.f3d`). Lead for the importer from the second:
  a start point on the same face beside the feature's footprint gives right copies (`docs/fusion/REFUSALS.md` case 10).
  Any other report needs the owner's word.
- No features the designer never made (owner, 2026-12-29): the six Alu C channels (VEX) and the Fusion fillets with a
  tangency weight or a chord length stay exact solids (the attempt is the local branch `parked-fillet-conic`).
- The choices of wording stay as they are (owner, 2026-12-30), each named in the import's report: `sketch-onto-wall`,
  `cut-across-bends` (`docs/inventor/MAPPING.md`), `hollow-edges-first` and the other rewordings of a Fusion step
  (`docs/fusion/MAPPING.md`).
- Fusion's full run gives each file 900 s (owner, 2026-12-30).
- #43650 (`472-1111.ipt`, THOR) and #43651 (`2.75 Omni.ipt`, VEX) are reported: until they are fixed five assemblies
  count as no longer exact.

## Where it stands

| | Files | Result |
|---|---|---|
| Inventor parts (`.ipt`) | 17716 | 9424 exact, 275 within tolerance, 5324 import only, 1758 differ, 84 no reference, 768 no solid, 4 rebuild failed, 41 timeout, 38 error |
| The plugin would give | | 9673 history, 5315 import only, 1761 exact body, 854 history unchecked, 113 not known |
| Inventor assemblies (`.iam`) | 8304 | 6204 exact, 1021 incomplete, 5 differ, 1008 no reference, 23 timeout, 43 error |
| Of them with a solid to place | 7454 | 4925 fully imported, 1269 shape only, 1260 not yet |

| Fusion designs (`.f3d`, `.f3z`) | 2433 in 694 files | 2278 solids, 14 incomplete, 49 no reference, 91 no solid, 1 error |
| Fusion files opened as designs | 694 | 590 exact, 78 incomplete, 0 differ, 7 no reference, 7 no solid, 11 timeout, 1 error |
| Fusion files through the plugin | 694 | 590 exact, 71 incomplete, 0 differ, 7 no reference, 7 no solid, 1 refused, 18 timeout |
| Fusion files fully imported (plugin: exact, and every history the file holds) | 687 with a solid | 345 (50 %), before 325 (47 %) |
| Fusion files with feature history | 694 | 250 as checked history, 145 with that of some components (2651 of 3567 components with a history to import hold it) |

Fusion's run measures the solids the importer reads from each design as SolidCraft reads
them, then each file written as one design on the command line (`autodesk2sc FILE.f3d -o DIR`)
and opened, then what the installed plugin gives for it (`docs/fusion/MAPPING.md` "Writing a
design", "Checking a design", "Checking the plugin"). No file differs on either route. The
plugin refuses one file, a broken archive; no file is refused for its size and no body left
out for its work. The cost: a very large design runs many minutes and SolidCraft takes
several GB (only Cancel ends it). The 18 files that give no result through the plugin in
900 s are such designs; the check's limit is not the plugin's, which has none. Three files
(copies of one design) are compared as the saved design holds them: SolidCraft had not healed
two bodies yet when the importing process measured them (`docs/fusion/MAPPING.md` "Checking
the plugin").

Carried over for parts: parameters whose formula is a name or a number; sketches with lines,
circles, arcs, ellipses, splines, points, constraints and dimensions; curves projected from the
body; extrude, revolve, hole, fillet, chamfer, shell, sweep, plain loft, the Split that trims at
a plane, mirror, rectangular and circular pattern, coil, emboss on flat faces, spur gear, shaft and
hub keyways, direct edits of bodies and faces, Delete Face, Combine, Face Draft; imported and derived bodies as they were at
their feature; the iProperties. The stored solid of every release from 2008 on is the reference
and the plugin's fallback body.

Carried over for assemblies: every part once, placed where the file places it, nested through
sub-assemblies; constraints and joints that hold there (constraints on the command line only);
the solids that assembly features changed, the weld beads, the assembly's own work geometry.

## Now

Falls of the full run on SolidCraft 0.80.0 (Inventor parts, 2027-01-02), to be fixed after the release of this round:

- `474-5521-2.ipt` (nhtsa-thor-05f) lost its reference: our STEP gives it an uncertainty of 0.0031 mm, at which SolidCraft
  (0.72.1 and 0.80.0) reads 181 of its 182 faces; at 1.E-4 and below it reads all. The rule for an edge far off its face
  has to stay below the solid's slivers.
- `KM200.ipt` (4Pi-Oxford) lost its reference: of the same STEP 0.72.1 reads all 417 faces, 0.80.0 leaves face #15600 out
  and brings the solid in as surfaces ("the imported face's seam edit left a trim crossing the base period").
- The command script's splits at a plane of the `IB-VTP-Body-Final` parts (blood-transport-uav) have no `keep_name_at`,
  or one of the mirrored side, so their largest piece stays; the plugin's document gives them within tolerance.
- Refused by 0.80.0, built by 0.72.1: Empalme10 of `rosca.ipt`, Chamfer1 of `472-3571.ipt`, a fillet of the two
  `Rod End ... Clavicle Assy.ipt`; they open as their exact solids.

The milestone "Fusion designs (.f3d, .f3z)" of `docs/roadmap.json`: a design opens as its
exact solids, and a component as its feature history when SolidCraft builds exactly its stored
solids from it (sketches with lines, arcs, circles, splines and ellipses; extrudes, also of two
sides, with a taper, from and to a planar face; boxes, cylinders, fillets, chamfers, revolves,
holes, Combines, OffsetFaces, circular patterns, cosmetic
threads, a Form as the solid it made: `docs/fusion/MAPPING.md` "History"), each component decided alone, the design checked
as it is handed over.

**`EnderWire-Open-Initial.f3z`** keeps 77 histories run alone, in 991 s with nothing cached (261 s the
bodies alone, about 685 s the histories, of them 207 s `LED Carrier`, whose Chamfer2 SolidCraft refuses
only after minutes). It is a TIMEOUT in a full run.

**Slower since run 17**, over or near the check's 300 s on the command line: `Adjust_screw.f3d` (544 s
alone, most of them SolidCraft refusing OffsetFaces1; exact solids), and, measured two at a time beside
other work: `the-circuit-graver-ii v42.f3z` (about 600 s), `ba_drive_units.f3d` (440 s), `Case_Revision 1`
`v51` and `v39` (340 s and 320 s), `Annelise.f3z` (290 s; 4 of 6 components have their history),
`z_carriage_front.f3d` (250 s). A new TIMEOUT of one of them in the next full run is that. Ask
`Adjust_screw` again on the next SolidCraft. Alone on the machine, since a history is asked for step by
step (`docs/fusion/MAPPING.md`): `sr42-keyboard.f3d` 116 s, `z_carriage_rear.f3d` 132 s, `xy_joints.f3d`
213 s (before: 177, 169 and 327 s). Known and left: `z_carriage_rear` asks for one refused chamfer
(about 30 s) twice, for another feature has to stand without a word each time.

**Order of the history work, by whole files** (owner: a file should open with its whole
history). Measured on run 17 with the reading of today
(`tools/fusion_blockers.py --whole`): 548 files hold a history, in 4030 components that can have one;
**250 files are whole** in run 17, 2646 components hold their history (22 files more are read since, and not
checked). The others are held by the check alone 161, the reading alone 28, both 34, bodies with no chain, alone
or beside others, 53. **At most 300 files are whole once the reading is complete, 495 were SolidCraft to
keep every history read**: the check comes first, the reading second, and a newer SolidCraft
is the next chance for the check.

What the check holds, by the first message of a file (counted on run 16: 224 files `history-rebuild`, 38
`history-differs`):

1. "The fillet is larger than the faces beside its edges allow" (58 files; the chamfer's like it 8):
   sampled on 0.72.1, nearly all SolidCraft's (`docs/fusion/REFUSALS.md`); the sets of a refused fillet
   are asked for as one feature now, one more whole file. The hollow edges first and the chains off, asked
   of the refused blends of 71 files, free no component; the words "wall" and "other" are SolidCraft's too.
   Nor does the same blend given by its faces, as a full round or as a variable fillet of one radius (49 fillets of
   48 files, `tools/fusion_blend_forms.py`): nothing left to try here before a newer SolidCraft.
2. A base solid that "needs repair": read since run 16 (10 of the 25 files looked at are whole
   histories now, 9 fully imported). Up to 81 more files may hold such a refusal behind another
   component's message; the next full run shows them. Left: a later feature SolidCraft refuses because
   the base solid fails its check (Revolve1 of `Filter_Challenge`, Split1 of `Main body`).
3. "The blend failed ... a step of", DeleteFace beside a cylinder, OffsetFaces that cannot move a face,
   a fillet at a corner, a mirrored hole that ends above its face (23 files): looked at on 0.72.1. Ours in
   four, read now: `[a]_Thumb_Nut_x3` and `dual channel pipette holder (spring)` whole, one component of
   `dual chanel puller` and two of `Sesame-Micro` (held by its main component's DeleteFaces, not looked
   at step by step). The rest is SolidCraft's (`docs/fusion/REFUSALS.md`; the mirrored hole:
   `docs/WORKING-NOTES.md`).
4. A history that builds and gives another solid (`history-differs`): volume, area and centre 24
   files, area alone 10. The 12 files of run 18 (2026-12-29) held by it alone, asked again on 2026-12-31: **7 are
   whole** (three `Soft Jaw`, `Design 19 v1`, `sr42-keyboard`, `z_chain_guide`, `hitbox_shell`). The other
   5 are not ours to mend (`docs/fusion/REFUSALS.md`): SolidCraft builds another solid in `Design 21 v1` (Fillet11), `square_triple_2mm_ v2`
   (Shell2), `IntroCube` (Fillet2) and `spool_holder` (Chamfer1; now it stops before, at a union it refuses);
   `OneRing_v2` keeps an engraving whose feature the file no longer has. The leads in
   files other things hold too: `Gusset (1)`, `Hat`, both `Arm Steering`, `AC_Power EMI Filter v1` and the
   `Component` of `Closed_Exhaust_Plate_MM` and (id 100) of `entire assembly v5` were ours and are read;
   `Design 16 v1` and `Component` (id 102) of `entire assembly v5` are SolidCraft's; four `TimingPulley`
   would need a cut the design does not have (`docs/fusion/REFUSALS.md`).
5. **Next**: the leads of item 1, and every refusal again on the next SolidCraft version.

What reading alone holds is spread thin: no kind holds more than 3 files by itself (Loft 3). Asked on
0.72.1 what SolidCraft makes of the unread features on the file's own stored bodies, and of what follows them
(the evidence of each refusal: `docs/fusion/REFUSALS.md` "Behind a feature that is not read"):

| File | Not read | SolidCraft with it and behind it | Verdict | Effort |
|---|---|---|---|---|
| `5906 Proto Doubler PiCowBell.f3d` | nothing | builds exactly the stored solids | **read**, whole file | done |
| `3D Label_CAM.f3d`, `3D Label.f3d`, `3D Label _ Challenge Exercise_CAM.f3d` | nothing | builds exactly the stored solids | **read**, all three whole; Extrude8 has a fixed length, Arrange is not imported | done |
| `3-8 Sample File.f3d`, `Switch` | nothing | r 5 on the end face's edge is the stored solid | **read**, one component; `Neck` and `Base` stay | done |
| `Extruder Swiveling Drag Chain v15.f3z` | nothing | refuses Fillet2 (8 mm) and Chamfer6 | refused | |
| `Raspberry Pi 5 Case.f3z` | header of Chamfer1, then only names | the chamfer builds and all up to Fillet4; refuses Fillet5 | refused | |
| `SocketForLegProsthesis.f3d` | four ReplaceFace | refuses all four | refused | |
| `BiomechanicalLegProsthesisWithSocket.f3d` | ReplaceFace1, Form1, Extrude10, Scale1 | its target must be a plane, the file's is a spline surface | refused | |
| `Robotito v3.f3z`, `Body1` | ReplaceFace | refuses it | refused | |
| `UAV_V1.f3d` | Loft1, Loft2 (to a point, two rails), Revolve2, PathPattern1 | another solid; refuses Fillet1 behind it | refused | |
| `3-8 Sample File.f3d`, the main component | Drafts, OffsetFaces | two Drafts only about another plane; refuses the OffsetFaces | refused | |
| `Direct Mount Mod v12.f3z` | header of Chamfer1, copies of Fillet13 | builds the chamfer and Fillet5, refuses Fillet13 | refused | |
| `New assembly.f3z` | two sketches nothing uses, in `new toolhead` | refuses DeleteFace2 | refused | |
| `PrintNC_Logo.f3d` | PasteBodies, MoveFace, Scale, Move | refuses DeleteFace1 | refused | |
| `WonderWomanTiara.f3d`, `kbd67-case-minimalist-v7.f3d`, `FanBlades.f3d`, `wheel_mesh`, `Claw2D2 v41`, Powersports Water Pump | sweep, lofts, tangency weight, DeleteFace, SurfaceExtend | known refusals | refused | |
| `DUAL Encoder.f3d`, `Arms_Body v1` | profiles; a Split by a curved face | the stored bodies hold the first, a mesh base body that is not closed the second | nothing to gain | |
| `SMBeeHive1.2`, `Form Car Body Concept`, `prop_v1.f3d` (four lofts on rails), `ESP32 Time Server enclosure.f3z`, `Monitor_5-Zoll.f3d`, `Left Finger BioMech Prosthesis V2 beta.f3d`, `Annelise.f3z`, `vz200.f3d` | three to thirty features of many kinds each | not told: the unread features come before the ones to try | open | high |

A file the check holds as well cannot be whole by reading and is not in the table. What is
left of each step (upper bounds are in the tool's output):

- Profiles of faces, the rest: face not read (3 / 2 / 2: `HapCompass`, `FlangeCutter`; two forms of the recipe are in `docs/fusion/FORMAT.md`, not decoded), several faces with one not read (2 / 1 / 1), several copies of a face (1 / 1 / 1: `PrintNC-V3.0`), a revolve's (2 / 2 / 0), face not stored (1 / 1 / 0), a face of a component that stood elsewhere whose outline is not read (4 / 3: a weighted spline of degree 5, which a sketch of SolidCraft does not take).
- Fillets, the rest: nothing more to gain on SolidCraft 0.72.1. A tangency weight (14 / 9 / 10) and a chamfer corner that is a blend (header 3 where three picked edges meet; without one it is a plain chamfer and could be read) SolidCraft does not have; a chamfer's first face not told (6 / 6 / 0) and a level edge between faces of equal height (2 / 1 / 0) free no component, a full round of other faces (1 / 1 / 1) cannot be asked for; the variable radius (4 / 4 / 3, one component in three copies) lacks its law between the middle points; the two chord lengths also have a tangency weight (`docs/fusion/FORMAT.md`; the other forms are read)
- Pattern of a DerivedBaseFeature (6 PrintNC files); the rest of the mirrors is held by something else as well (a Mirror or pattern of a Mirror or pattern is read, and one of a Thread with the size it sets: 5 components read)
- Extents at an object, the rest: a start on a curved face, which SolidCraft builds but does not repeat in a pattern (`Tire.f3d`; no component gains by it alone), and an end at a body with several faces there, which SolidCraft does not have; a face not stored, an object not read (ends on curved and slanted faces, of a face's extrude, of either side and at a face that runs along the extrude are read)
- DeleteFace: a point on a face with a spline surface is read; the 5 components read by it stay exact solids, each by another DeleteFace SolidCraft refuses (planar neighbours, corner of a round, tangent chain)
- PCB boards: read (plating, slots, an outline from a derived sketch); all 11 boards of the corpus give exactly their stored solids, two still leave out one other body each
- Profile regions, the rest (a sketch changed under an extrude has the regions the extrude's start faces show, where the file keeps them: about 34 components read): a loop not closed by whole curves, pieces of a profile, no curve of a loop left, open profiles (thin extrudes along single sketch curves, of regions, of two sides and of a sketch whose component stood elsewhere are read: 1 whole file of 35 measured; the other components read by it stop at a later fillet or chamfer SolidCraft does not build). 16 files are left with such a component, each held by something else too; the lead for start faces of which some are gone is in `docs/fusion/FORMAT.md`
- Loft, the rest: the 4 files it alone holds cannot be had from SolidCraft's loft (rails, three sections, a direction at an end: measured, another surface; `Biomecanichal...` a section that is no plane); left are a point, mapped points, a Loft's body moved, combined or brought into another component. A region with a hole and a mirror or pattern of a Loft are read: no file gained, the two components stop at fillets SolidCraft refuses (a Loft between two sections of sketch regions is read: 1 component, 1 whole file of 34 measured; a planar face as a section too: 4 components read, all still exact solids, three because SolidCraft refuses a shell, fillets or chamfers, `z_chain_guide.f3d` 4 mm³ off)
- Sketch texts, the rest: a text beside sketch curves in one profile (their faces cannot be told apart), a text whose faces are not all kept, a taper on two sides, a text round a cylinder (its outline is there only as splines in space; `LM8LUU v17` and `LM8UU v14` of `Prusawire.2026.R1_Modeled_Belts.f3z`) (an extrude of a sketch text is read, its outline from the faces the extrude made, as plain curves with the loss `text-outlines`; text components that stay solids are held by profiles of faces, fillets and chamfers) Text read, held by another step: `front_grill v2` (Prusawire; R-Pattern1 behind a second new body gives 21 bodies for 2), `mcu_base_einsy v2` (Prusawire): Combine8 names a piece Combine6 cut off, read now, SolidCraft not asked; `key caps` (`macro keyboard v2.f3z`): read, but its stored solids are not carried over, so nothing checks the history
- Thicken (`BCE0AD0E`), the rest: one of a Form's surface body, and of a surface a Loft, an extrude or a revolve of sketch curves makes, is written (`7-5`, `7-6 Example File.f3d` and `Turbine.f3d` have their history; `Design 16 v1.f3d` is read whole, but SolidCraft does not build its fillets). Left: a SurfaceOffset 11, two extrudes held by other features too; and a ComponentFromBodies of a body a Thicken made (4 components of `Micro Class Drone.f3d`)
- Patch and Stitch: a Patch of one run of edges and a Stitch that closes to a solid are written, a Patch nothing takes is left out by name (3 files have their history: `2-17`, `7-7 Example`, `7-7 End File.f3d`). Left: a patch of sketch regions (`Monitor_5-Zoll.f3d`), one through curves inside, a surface another feature takes, an open Stitch; each file is held by other features too (SurfaceDeleteFace `2C122D9F` 4 files, SurfaceExtend `D2BCAE08` 3) or by a Thicken SolidCraft refuses (`DecorativeVase.f3d`)
- Surfaces offset, extended, trimmed, ruled, with faces deleted: the records are in `docs/fusion/FORMAT.md`; SolidCraft refuses each chain tried (Motorcycle Suspension Linkage in three copies, `Base Plate`, the T-Nut of Prusawire). The reading of SurfaceTrim is written and waits on the local branch `parked-surface-trim`: the T-Nut would import in 42 s for 1.3 and stay an exact solid. Try its chamfer Fase2 and SurfaceExtend1 again on the next SolidCraft
- Bodies of another component, the rest: the two Moves, the ComponentFromBodies reasons (a Combine's tools of another component, those Fusion only kept a copy of, and a Combine whose result goes into a new component are read as their exact solids: 51 and 11 components read, 3 whole files measured)
- OffsetFaces: faces on planes, cylinders, cones, tori, spheres and spline surfaces are read; left are a face not stored (8 components), no point inside, a face not read and another form (1 each), none held by it alone. The 21 components read by it stay exact solids: SolidCraft refuses the offset or stops at another feature (`docs/fusion/MAPPING.md` "OffsetFaces")
- Other pattern forms: of faces that are no round hole's (a pattern or Mirror of an imported body's holes repeats a cut of the hole: 37 components read), symmetric with an extent and an even count (rectangular patterns on both sides of their start, with instances left out, and each copy by its body are read: 33 components read; a circular one of two instances over any angle too); the other Pipes (a Convert Mesh is read as the solid it made: 2 components read, no whole file; a round Pipe along a whole path of sketch curves is read: 7 components read, 1 whole file measured; an `Align` is read as the move it stores: 16 components read, 1 whole file measured; mesh features are passed over, the mesh bodies named as left out)
- MoveFace, the rest: a record or a list of faces not read, a body not found (a MoveFace is read as one feature for each face it changes, a chamfer taken along made again: 39 components read, 5 whole by the importer's check; the rule for a turn is not confirmed on a file)

Left of Draft: `face not read` 3, `two angles` 2, inside a Mirror
or pattern 3. A Split by a sketch of
another component is read (2 components of `Annelise.f3z`); `rover_2020_wheel_flex.f3d` stays its exact
solids, SolidCraft refuses Split1 and Revolve1. Left of Split: a curved face (`4-4 Sample File.f3d`), the order of more than two
lumps (`endstop` of `uniDelta.f3z`), a body as tool that is solid or a bent sheet (one flat
sheet is read: `Assem1.f3z` is whole). Left of SplitFace: a body as tool, several
tools (it is read by a plane, a planar face and sketch curves: 5 components read, 2 of them with
their history).

What earlier steps left and where to go on is in `docs/fusion/FORMAT.md` "Open questions" and
below. `Wheel-Assembly-W01` of `Top_Assembly_081426a.f3z`: one plugin build gave its history, every other the exact solid (SolidCraft's healing warning on the base solid); not explained. What is left of Sweep: guide rails that are no screw beside their path (`MGB_3.f3z`, `prop_v1.f3d`), paths of splines or in space, twists; no component is known to wait for it alone.

What the first rounds left, by components that name the reason (alone or beside others):
- `profile-curve`, loop not closed by whole curves: 3 in 3 files, one alone (`DUAL Encoder.f3d`,
  whose bodies hold it then); nothing to gain (`docs/fusion/FORMAT.md`, "A start face kept
  beside others"). No table from old to new curve ids is in the stream.
- OffsetFaces 11 in 10 files, none alone: a face not stored 8 (its copy stands under other ids,
  `docs/fusion/FORMAT.md` "OffsetFaces"), three others 1 each. Where it is read SolidCraft may
  still refuse the offset ("no certified bound", "a blend on a moved face could not be taken
  off", "collapses onto its spine").
- ContourFlange is read, as SolidCraft sheet metal. Left: an angle of 0 and a flange with a width
  of its own; SolidCraft builds two flanges that meet at a corner otherwise and refuses a cut
  across a bend (`docs/fusion/MAPPING.md`).

Where those that differ, or stop in a feature, depart: 78 files up to 20 MB, 20 of them held by
the check alone, feature by feature against the steps the file keeps (`tools/fusion_depart.py`,
2026-12-22, on 0.68.0; components / files, by the first feature that departs):

- **A base-feature solid SolidCraft does not take** (SolidCraft's): 25 / 21, 8 files held by it alone
  (five Adafruit boards, `Voron2_Frame.f3d`, a McMaster screw, `6055 HSTX to DVI Adapter.f3d`).
- Histories on an imported body that "needs repair before it can be modelled": about 15 files, refused. Mostly the
  file's own vertex tolerances, which STEP cannot carry; not explained: the VEX angles and channels and others
  (`docs/fusion/FORMAT.md` "Open questions" 5). In about 6 Adafruit files no feature uses the faulty body.
  The plugin keeps a few such histories the command line refuses (`evaluate` does not say the words).
- Files read whole whose history gives other solids: `nozzle_probe` C-Pattern1 is
  SolidCraft's (`docs/fusion/REFUSALS.md`). The others are SolidCraft's or have no feature that departs (`OneRing_v2`).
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
  a loose piece needs no form of its own while a later join connects it; only `Crankcase body` and `Piston` of
  the Radial Engine would need its regions split, a feature the designer never made. Left of "one of an extrude's several bodies": the
  letters of a text (Prusawire Badge; SolidCraft refuses its Extrude5 in any order) and components
  with other blockers besides.
- Read since: the pieces of a cut, each under its own name, told by the solids the blob keeps of that
  step (`docs/fusion/MAPPING.md` "The pieces of a cut"). Two components gained, no whole file: one of
  `Carrot_Patch_V1.1 2.5kg version.f3d` and the main one of `macro keyboard v2.f3z`; `Spoon.f3d`, `Jig`
  (`Air_Quality_Sensor_Assembly.f3z`), `Gripper v0`, `Desk` of `TinyEngineer.f3d` and `Case_Revision 1` v14, v15
  are read and stop at a refusal (`docs/fusion/REFUSALS.md` "Behind a named piece of a cut"), as do `mcu_base_einsy`
  (`Prusawire`) and `Claw_Undermount` (`CENTERSTAGE`): SolidCraft's, cases 7 and 8 there. `TinyEngineer.f3d` takes 479 s
  (plugin 436 s, alone on the machine). Left of a
  later feature that names a body not followed back: the lumps of a joining Combine (16 components of
  `Dropbear`), which SolidCraft keeps in one body; a Combine into a new component (three shells of
  `HapCompass`, held by a Split too); a selection of two body records (`Case_Revision 1` v19 to v52, "body not
  found", held at Extrude11 as well); in `CENTERSTAGE` a body a pattern or Mirror made; letters of a text (`Prusawire`).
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
  T-spline (loss `forms`). Of the files up to 20 MB 28 have one, in 30 components, and 9 of them wait
  for nothing more. 3 have their history, rebuilt and exactly the stored solids, their files whole
  (`5-3 Exercise File.f3d`: boxes, the Form, a Move; `7-4 Example File.f3d`: a sketch and an extrude,
  the Form a surface; `2-17 Surface Modeling Example File.f3d`: Forms and a box), 4 more within the tolerance
  (`7-5`, `7-6`, `7-7 Example File.f3d`, `7-7 End File.f3d`: the surface, thickened). 2 hold nothing but the Form (`2-16 End Result Sample File.f3d`, `4-6 Sample
  File.f3d`): nothing would be rebuilt, so they are their exact solids, counted with the components
  of base features only (`forms-only`, outcome `base`) and never as history; the report says that
  the shape cannot be edited.
  Left by the Form: 2 components with a Form of two or three bodies (which copy keeps which body is
  not in the bytes found: `Form Car Body Concept - Sample.f3d`,
  `BiomechanicalLegProsthesisWithSocket.f3d`), 3 with a Combine of a Form's body. The other 16 wait
  for other features: PasteBodies 7, a base mesh feature 3,
  Split 2, Draft 2, ComponentFromBodies 2 (the one thing their file waits for: Split in 4-4, Draft in 5-2, a base
  mesh feature in `RightLeg.f3d`). No file over 20 MB is looked at.

Also ours: a fillet whose edge the body no longer has, which
SolidCraft builds on another edge (`ElbowBracket.f3d`, `docs/fusion/REFUSALS.md` "Looked at
and ours").

Also open:
- no profile bounded by a spline or an ellipse of a real file is confirmed by a built history
  (`docs/TEST-FILES-WANTED.md`);
- `Insert3` of `Case_Revision 1` builds 1 body where the file stores 2 (which lump of an
  extrude becomes which body);
- position snapshots and timeline groups are skipped without a proof on a stored solid (the
  self-check decides each component);
- a thread's hand is not read (written right-handed).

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

The current lists are at the top of `out/check-report.md` and `out/fusion/check-fusion.md`:

- **Parts that are not exact** (loss codes by parts neither exact nor import only):
  `projection` 1638, `sketch-face` 1498, `feature-refused` 1022 (SolidCraft's limits on fillets
  and chamfers), `constraint-kind` 894, `feature-error` 845, `feature-kind` 839 (stage 6),
  `extrude-extent` 598, `sketch-entity` 565, `feature-aside` 492, `constraint-mismatch` 420,
  `constraint-ref` 404, `body-import` 352, `sketch3d` 317.
- **No reference** (why the stored solid is not carried over): `VBL_SURF` 22; SolidCraft leaves
  faces out 12, turns faces over 10 (not looked at), reads it as loose surfaces 9 or as an
  open body 8 (mostly the files' own: `docs/WORKING-NOTES.md` "Stored solids that no way of
  writing makes whole"); solid body not in the stream 12; `comp_int_cur` 6.
- **Assemblies** (occurrences left out, by assemblies): `part-no-solid` 737, `part-not-found`
  526, `occurrence-no-document` 88, part not measured by SolidCraft 30 (not compared),
  `occurrence-no-placement` 15, `weld-beads-not-placed` 15, `document-inside` 13.
- **Fusion designs whose solids do not all come over** (by designs): SolidCraft leaves faces
  out 42, reads an open body 20 (both as for Inventor); edge shared by more than two faces 2, body not closed 1,
  vertex off an intcurve 5, "pcurves failed" 3, malformed coedge 2, `VBL_SURF` 2. Of the files
  opened as designs, 25 hold occurrences that are not read. The body reasons are Inventor's
  too: one fix in the shared reader moves both.
- **Time and memory**: no result in 300 s for 23 assemblies and 41 parts, none in 900 s for 11
  Fusion files opened as designs and 18 through the plugin. Assemblies and plugin stages run
  with `--jobs 4`, Fusion's plugin stage with 2. The 5 assemblies that differ are designs larger
  than SolidCraft's 256 MB limit for a design file.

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
- An insert on a rim between a cone and a flat face (a countersink's outer rim): SolidCraft
  0.80.0 makes it, the importer still leaves it out before asking (`constraints.rs`, "the
  circle is no rim of a cylindrical face"; WORKING-NOTES "SolidCraft 0.80.0 against 0.72.1").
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
