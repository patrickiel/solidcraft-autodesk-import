# Fusion histories SolidCraft refuses

What SolidCraft 0.72.1 says of a feature of a Fusion history that is read, where the file's
stored solid shows the feature built. For a report to SolidCraft's maintainers: each case has
a small design of our own in `docs/fusion/refusals/` (written by `make.py` there; no byte,
name or number of a third-party file) and one command that shows it. Third-party files are
not attached.

Every design below was run on 0.72.1 on 2026-12-25 (the two `join-that` designs on 2026-12-29, cases 7 and 8 on 2026-12-31): SolidCraft refuses and builds the older ones as
0.68.0 did and in its words (a refusal no longer begins "not supported yet: ";
`round-at-a-foot-onto-a-rounded-edge.both-pieces` adds that one pick lies on no edge of the
body now and was carried to the nearest one), and the two `face-with-a-hole` designs give the
volumes they gave. The fifth case was reported with its four designs as
tangency-labs/solidcraft#35976 (2026-12-21).

## "Larger than the faces beside its edges allow", by the words after it

The components of the corpus whose first refused blend says so (0.72.1, command line, the
importer before a fillet's sets were asked for as one feature): 104 components of 79 files a
fillet, 22 of 17 a chamfer. "Alone": files where that component is the only one without its
history. "Checked": components where the body before the feature equals the solid the file
keeps of that step, with edges and size the file's, and of these the ones that no way of
asking builds (as read, without the chain, each edge alone, the sets in the other order,
`overflow` either way, `turn` mitre, swept and auto, on the file's own step as the body).

| Words | Components / files / alone | Checked: refused in every way | Smallest |
|---|---|---|---|
| fillet: a contact line leaves the face it rolls on | 34 / 33 / 25 | 23: 19; the other 4 build on the file's own step (case 6) | `z_drive_main_a_x2.f3d` Fillet1, `handle_a_x2.f3d` Fillet2 (case 4) |
| none, or only a size that builds | 20 / 19 / 10 | 8: 6; `Clamp` and one of `Robot Assembly.f3z` (below) | `finger shim v4.f3d` Fillet3 (case 2) |
| the ball is as wide as a face it rolls on | 16 / 10 / 3 | 2: 2 | `chain_anchor_igus.f3d` Fillet4; `ElbowBracket.f3d` is ours (below) |
| the blend runs off a face into the material | 10 / 9 / 3 | 5: 4; `z_mount_rear.f3d` Fillet5 builds the file's solid with its hollow edges first (below) | `prop plate.f3d` Fillet3 |
| one blend runs inside the band another takes off | 7 / 6 / 4 | 3: 2 | `6-12 END File.f3d` Fillet1 |
| the rolling ball does not fit | 6 / 6 / 5 | 4: 2; 2 build without the chain | `pin.f3d` Fillet1 (case 1) |
| the blend would break through a wall | 4 / 4 / 1 | 1: 1 | `TinyEngineer.f3d` `LaptopCase` Fillet3 |
| its corners take the whole edge, no corner at this size | 3 / 3 / 2 | 1: 1 | `Digital Level Holder v7.f3d` Fillet3 |
| other words | 4 / 4 / 0 | 2: 2 | `Air_Quality_Sensor_Assembly.f3z` `PKCell 1200mAh Battery v1` Fillet1 |
| chamfer: its contact line leaves the face it runs along | 7 / 7 / 3 | 4: 4 | `single chanel end bit (spring).f3d` Chamfer1 (case 3) |
| chamfer: none, or only a size | 12 / 9 / 3 | 3: 1; 2 build without the chain | `umbilical_mount_front.f3d` Chamfer1 |
| chamfer: other words | 3 / 3 / 0 | 1: 1 | `ptfe_plate.f3d` Chamfer2 |

The components not checked have an earlier feature SolidCraft refuses or builds otherwise,
keep no step to compare with, or were not looked at. `pololu-wheel-32x7mm` of `Robot
Assembly.f3z`, Fillet1: rounds that touch each other exactly; it builds the file's solid with
the radius times 0.999999 and in no other way (the only one of 60 that does; not done, the
radius would not be the file's).

**The hollow edges first, and the chains off, of a refused blend** (FORMAT.md "Fillet"; the two ways
that make some histories equal that build another solid). Asked of the first refused blend of 101
components in 71 of the 79 files, on our body before it and, where the file keeps that step (70), on
the file's own; the chains off for the blend and for the ones before it too, the hollow edges first
where a fillet has both kinds (24 components). No component gets its history:
- the hollow edges first build the file's next step in three: `[a]_Z_Cover_Rear` of `z_mount_rear.f3d`
  Fillet5, `B_Stepper_Lower` and `B_Stepper_Upper` of `ba_drive_units.f3d` Fillet3. Later features of all
  three stay refused (OffsetFaces2 and Chamfer5; Fillet8; Fillet10). In `[a]_Z_Cover_Right` of
  `z_mounts_front.f3d` Fillet1 they build 11998.69 mm³ against the file's 11997.43;
- the blend's own chain off builds the next step in two, as the importer asks already: `Cable_Chains_24mm_holes.f3d`
  Chamfer1 (0.5 mm, 12 edges; as read "narrows to a point"; 28471.8807 against 28471.8743 mm³; then MoveFace2
  is refused: "SMLib's check refuses the result", an edge 0.0083 mm off its faces, 0.005 allowed),
  `side_skirt_a_300_x2.f3d` Fillet1 (then Fillet2);
- the chains of the earlier blends off build `chain_anchor_igus.f3d` Fillet4 as 3797.84 mm³ against 3794.32,
  and `A_Stepper_Lower` of `ba_drive_units.f3d` up to Chamfer7; with every chain off only its Chamfer6 is
  refused.

"Break through a wall": none of the ways builds any of the four (Fillet11 of `OpenEarable ExG
Earplugs.f3d` and of `Head` in `TinyEngineerHalloween.f3d`, Fillet3 of `LaptopCase`, Fillet1 of `wristbase` in
`MOD_JOINT.f3z`); only `LaptopCase` has a step to compare. "Other words": the same for `PKCell` and
`ForearmLeft` of `TinyEngineer.f3d` Fillet2; two are held before that fillet, `XY_Left_Lower` of
`xy_joints.f3d` by Fillet11 ("the blend failed", in every way) and `PulleyLarge2Sup` of `MOD_JOINT.f3z` by
Extrude6.

The picks are the edges the file's next step rounds in 62 of the 70 with a step. In the other 8 some
or all picked edges are still there in it: 8 of the 18 of `Digital Level Holder v7.f3d` Fillet3 (without
them it is refused in the same words); the rest not looked at (`Splad v25.f3z`, `Gripper v2` of
`Robot Assemble.f3z`, `SUN GEAR 2.6.f3d`, `mira_propellers_guard.f3d`, `IC Bike SE v8.f3d`, `ForearmLeft`, `Spacer`
of `Air_Quality_Sensor_Assembly.f3z`; the step may not be that fillet's alone).
Two picks of `CableTunnel` in `TinyEngineerBellButton.f3d` Fillet1 and one of `Chair` in `TinyEngineer.f3d`
Fillet3 lie on no edge of our body (not explained; neither file keeps the step).

**Asked for by its faces** (0.72.1, `tools/fusion_blend_forms.py`): the same blend of the same radius in
SolidCraft's other forms, on our body before it. 49 fillets of 48 files, each refused as read. **None
builds the file's solid in a form the importer does not ask for already.**

| Form | Builds, of 49 | |
|---|---|---|
| `between_faces`, the two faces beside each pick, one after the other | 1 | `side_skirt_a_300_x2.f3d` Fillet1, which its chain off builds too; 1 not asked (a face without a name) |
| `faces`, where the picks are the whole border of faces | 0 of 7 | the other 42 have no such face |
| `type: full_round` | none to ask | it needs a flat face 2 r wide between two parallel picks: 26 have no parallel picks on a flat face, in 23 the face is of another width (nearest: 12 mm against 11.98, `OpenEarable ExG Earplugs.f3d` Fillet11) |
| `variable` with the radius at both ends, chain on and off; `spline` | 0 | |

- Why: `between_faces` and `faces` only choose edges. `between_faces` is saved as `edges` with
  `tangent_chain: false`, the same feature. Each of the 287 pairs of faces alone, on the body before the fillet:
  164 build by their edges and 165 by their faces, the same volumes; the one more is a pick 0.53 mm off its edge
  (`LeMond Promaster.f3d` Fillet2, whose whole fillet is refused all the same). In 43 of the 49 at least one pair is refused alone already, before any other changes the body.
- The one form that rolls a ball between two faces that need not meet is `surface.fillet`. It takes a
  surface and a solid's face, leaves the solid as it was and the round as a body of its own: features
  and bodies the designer never made, so not a way for the importer. Tried on the pairs of four of the fillets
  with a copy of one face: on `pin.f3d` and `finger shim v4.f3d` every pair is refused too; on
  `[a]_belt_clamp_x2.f3d` and `handle_a_x2.f3d` some give a round, others are refused.
- Not asked, 20 of the 68 files with such a message (one file for each set of copies): 15 have an earlier
  feature SolidCraft refuses; `door_hinge_x4.f3d` and `TinyEngineerHalloween.f3d` no longer get the message; in
  `Four Button Module.f3d` a pattern repeats the fillet; `Splad v25.f3z` Fillet1 is of two bodies (its refused pair by hand:
  the same by the faces); in `TinyEngineer.f3d` a pick lies 4 mm off. In a file with several refused components one was asked.
- On a new SolidCraft: `python3 tools/fusion_blend_forms.py FILE` on `pin.f3d`, `finger shim v4.f3d`,
  `chain_anchor_igus.f3d`, `prop plate.f3d` and `handle_a_x2.f3d`; "THE FILE'S SOLID" on a line other than the edges'
  is a new way.

## To see a case again

    solidcraft-cli eval docs/fusion/refusals/NAME.json --quiet

prints the feature and SolidCraft's words and exits 1; a design that builds prints nothing and
exits 0. Run it with a data folder of the test's own (`XDG_DATA_HOME=out/sc-data`).

## Reproduced in a design of our own

| | Design (`NAME.json`) | SolidCraft 0.72.1 | In the corpus: components / files | Smallest file |
|---|---|---|---|---|
| 1 | `round-wider-than-cylinder` | "the fillet is larger than the faces beside its edges allow, at the edge at (-5.000, -0.000, 10.000): the rolling ball does not fit a face it rolls on; it builds at a radius of 5 mm" | 6 / 6, the same words | `github/Magum23__DTS-diy-wheel-truing-stand/pin.f3d` |
| 2 | `round-wider-than-the-face-above` | "the fillet is larger than the faces beside its edges allow" | 20 / 19, no words after it | `github/sahko123__Analog-Watch/analclock v1/finger shim v4.f3d` |
| 3 | `chamfer-on-an-edge-a-hole-cuts-short` | "the chamfer is larger than the faces beside its edges allow, at the edge at (7.998, 20.208, 10.000): the round runs past the edge where it should end, into an opening beside its end; the largest distance that fits is 0.097 mm" (0.62.0: the same without the words between the colon and the semicolon) | 7 / 7 with "the chamfer's contact line leaves the face it runs along", the sample's words | `github/liangy10__APP2/single chanel end bit (spring).f3d` |
| 4 | `round-at-a-foot-onto-a-rounded-edge` | "the fillet is larger than the faces beside its edges allow" (at 0.2 mm too) | 34 / 33 with "a contact line leaves the face it rolls on", the sample's words | `github/matthewlloyd__Voron-Parametric/Voron-2/VORON2.4/Panel_Mounting/Handles/handle_a_x2.f3d` |
| 4b | `round-at-a-foot-onto-a-rounded-edge.both-pieces` | "the fillet meets a corner of this kind, which SMLib's blends do not handle yet (where its edges run on tangentially into each other, or meet in a way no blend corner builds)" | 3 / 3 with these words (0.62.0; not looked at) | |
| 5 | `chamfers-at-a-step-on-a-cylinder` | "SMLib chamfer: operation: the blend failed (status 1001): not_found: the fillet edge matches none of the 8 edges of the fillet B-rep" | 1 / 1 (0.68.0), these words for two of its edges, "no distance tried builds" for the feature | `issue-18-plant-platform/Plant Platform.f3d` |
| 5b | `chamfers-at-a-step-on-a-cylinder.foot` | "SMLib chamfer: operation: the blend failed (status 1001): failed: a step of the fillet executive failed (the error info says which): Fillet Corner Error: Vertex Computation Failure" | the same file | |
| 7 | `hole-beside-a-wall` | "the hole's depth, measured from its position, ends at or above the face it enters" | 1 / 1, these words | `Prusawire.2026.R1_Modeled_Belts.f3z` `mcu_base_einsy v2` Hole7 |
| 8 | `tool-with-a-sliver` | "Tool is a surface body, and a join needs solids: Thicken it first, or Stitch closed surfaces with Surface › Stitch" | 1 / 1, these words | `CENTERSTAGE_Off_Season_Fusion360.f3z` `Claw_Undermount v8` Combine1 |
| 9 | `conic-that-ends-just-inside-a-circle` | SolidCraft 0.80.0: "unknown profile at [9.5, 4.5] in Sketch4" | 1 / 1 on 0.80.0, these words | `github/cannam__minolta-2006-3309-2/Minolta 2006-3309-2 v9.f3d` Extrude11 |
| 10 | `pattern-of-a-tooth-on-a-cylinder` (`.mirror`: a mirror) | SolidCraft 0.80.0: no error, no warning; the copies start level: 2295.187 mm³ of 2400 for 6 teeth (`.mirror` 779.037 of 800) | 1 / 1 on 0.72.1 (level copies); not asked again on 0.80.0 | `Tire.f3d` C-Pattern1 |
| 10b | `pattern-of-a-tooth-on-a-cylinder.wider` | SolidCraft 0.80.0: the copies start 5 mm above the cylinder; "the joined piece doesn't touch `Body1`, so `Body1` is now in 6 separate pieces (New Body makes it a body of its own)" | | |

1. **A round larger than the cylinder it rolls in.** A pin of radius 5 mm with a conical tip
   (revolve), the edge between cylinder and cone rounded with 20 mm. The round is a piece of a
   torus that crosses its own axis (centre circle of radius 15 mm). That it is possible:
   `round-wider-than-cylinder.possible` is the same solid revolved from the outline with the
   arc in it, and builds (4 faces, 1068.86 mm³ against 1099.56 unrounded). The sample: radius
   6 mm, round 28.5 mm; its stored solid holds the face (`DEGENERATE_TOROIDAL_SURFACE`, radii
   22.5 and 28.5 = 28.5 − 6). Ruled out on our side: the radius and the edge are the file's,
   and the stored solid has exactly that torus.
2. **A round wider than the face above its edge.** A boss that stands 0.5 mm out of a block's
   side, its top edge rounded with 2 mm: the round takes the whole top face of the boss and
   ends on the block's side. `round-narrower-than-the-face-above` (0.3 mm) builds. The
   sample: a ring that stands 0.35 mm out of both sides of a plate, rounded with 2 mm; its
   stored solid has the two faces (splines between the ring's cylinder of 3.1 mm and the
   plate's sides). No design of our own shows it possible: SolidCraft has no other way to
   that face.
3. **A chamfer on an edge that a hole cuts short.** A notch with a round wall in a block's
   side and a hole that takes 0.1 mm off one tip of the notch's floor; the edge between floor
   and wall chamfered with 2.5 mm. SolidCraft gives the width the hole takes off as the
   largest distance (0.03, 0.1, 0.5 and 1 mm tried). That it is possible:
   `chamfer-on-an-edge-a-hole-cuts-short.possible` chamfers before the hole is cut, the same
   solid, and builds. Without the hole the chamfer builds too. The sample: chamfer 2 mm,
   "the largest distance that fits is 1.113 mm", the hole taking 0.025 mm; its stored solid
   has the chamfer's cone (half angle 45°). Without the sample's hole SolidCraft builds its
   chamfer.
4. **A round at the foot of a wall that runs from a plate onto the plate's rounded edge.**
   The plate's top face narrows beside the wall to 0.3 mm and its outer edge is rounded with
   1 mm, so the last 3 mm of the foot stand on that round. Refused at every radius tried
   (0.2, 1.5, 3 mm); with the plate's edge sharp, or rounded with 0.2 mm (the wall then stays
   on the plane), it builds. Picked by both pieces of the foot (4b) the words are those of a
   corner. The sample: the foot's four pieces are picked, three of them on the round (0.01 to
   0.73 mm below the plate's top), radius 2 mm; its stored solid has three spline faces
   there. No design of our own shows it possible.
5. **Chamfers that meet at a step on a cylinder wall.** A ring (radii 20 and 30 mm) of two
   sectors of 30°, one 5 mm and one 10 mm high; 1 mm on the low sector's inner arc and on
   the riser's inner edge, which meet at the step's foot on the inner cylinder. Built as a
   body and a join, each cylinder keeps the two sectors' walls as two faces (`faces` 8,
   `kernel.faces` 10; a join merges faces on one plane, not on one cylinder), and the
   chamfers are refused; each of the two edges alone builds. That it is possible:
   `chamfers-at-a-step-on-a-cylinder.possible` is the same solid as one extrude and a cut,
   with the same chamfer, and builds. Also refused on the joined body: the riser's edge
   with the inner arc at the bottom, which it does not touch ("the chamfer is larger than
   the faces beside its edges allow; none of the 18 sizes tried builds"; in the sample "the
   largest distance that fits is 0.0008 mm": the riser's edge runs on tangentially down
   the seam the join left).
   With the step's foot as a third edge (5b; a concave edge between two convex ones) it is
   refused both ways, on the joined body with "a convex and a concave round meeting at a
   vertex of four edges are not supported unless one continues the other across a tangent
   seam"; between planes the same three edges build (`chamfers-at-a-step-on-planes`), and
   so do the three convex edges at the step's top corner on the cylinder. The sample: a
   ring segment with a step at either end, a body and a join as here, 20 edges chamfered
   with 0.4 mm, among them both feet; each edge alone builds, the 16 pairs that fail all
   meet at a foot's two corners, and its stored solid has a plane face at each of the 8
   corners where three of the edges meet (SolidCraft's corner between planes has none).
   Ruled out on our side: each of the 20 points finds its edge, and without the chamfer
   the history builds one body of 10946.49 mm³ against the stored 10843.23.

6. **A fillet beside faces a join left apart.** No design of our own; the cause is that of
   case 5. On the body of the rebuilt history SolidCraft refuses the fillet, on the file's own
   solid of the step before, imported, it builds exactly the file's next step. The two solids
   have the same volume, area and box; ours has a face split where the file has one (`8-2
   Sample File.f3d` 75 against 69 edges, the arc of a join on the wall of the extrude before
   it) and its cylinders' seams elsewhere. SolidCraft has no option of an extrude, a join or a
   feature that makes them one face. The digits our numbers are written with are not the
  cause here (`8-2`, `8-3` and `Pinion` are refused at twelve decimals too). `8-2` and `8-3 Sample File.f3d` Fillet1, `Splad v25.f3z`
   Fillet1, `Pinda2_adapter` of `Pinion.f3d` Fillet19.

7. **A hole whose axis stands in the air beside the wall it cuts.** A floor of 2 mm with a wall on it, 10 mm
   high; a hole of 4.6 mm from the height of the wall's top, 5 mm deep, its axis 2 mm in front of the wall. Its
   rim cuts a notch into the wall, but SolidCraft holds the depth against the first face the *axis* meets, the
   floor far below. With the axis on the wall's edge or behind it, it builds. That it is possible:
   `hole-beside-a-wall.possible`, the same circle and depth as a cut (2397.697 mm³ of 2400), and the hole from
   (8, 10, 5) upwards, the same solid.
8. **A closed solid with a sliver whose surface lies beside its edges.** An imported block (STEP) with a strip of
   0.001 mm along its top, whose spline surface lies 0.0347 mm beside it, joined to another block. The import
   leaves the strip out ("off the surface's range") and gives seven open faces, so the join has no solid. At
   0.0005 mm beside it too; a strip of 1 mm with 0.0347 mm is read as a solid. That it is possible:
   `tool-with-a-sliver.possible`, the surface on the strip's edges, is a solid of 1000 mm³ and joins. The
   sample's import says it of its sliver in other words (below, "Behind a named piece of a cut").
9. **A conic that runs just inside a circle before it ends on it** (0.80.0; reported, #46551). Two circles that cross (radii 10 and
   5 mm) and a conic from one to the other, its apex 0.01 mm beside the point that makes it tangent to both: over
   its last 0.019 mm it runs up to 5.8e-6 mm inside the larger circle. The region between the three is not found.
   An extrude of all profiles loses the larger circle too, with no warning (392.699 mm³, the small circle alone).
   Refused with the apex 0.001 to 0.02 mm beside the point (5.8e-8 to 2.3e-5 mm inside); at 0.0001 and at
   0.05 mm it builds. One circle with the conic and two lines fails too ("has no closed profiles"); an arc that
   runs 1.4e-5 mm inside builds. That it is possible: `conic-that-ends-just-inside-a-circle.possible`, the tangent conic
   (17.5259 mm³). The sample's conic runs 5.4e-6 mm inside its circle of 6.5 mm; with its third point moved
   0.002 mm outwards the region is found.
10. **A pattern or mirror of an extrude that starts on a cylinder, the face given by a point alone** (0.80.0; reported, #46552). A disc of
   radius 50 mm and a tooth of 8 x 10 x 5 mm joined to it, `from` the point (14, 48, 10) under the tooth. The
   tooth itself follows the cylinder (400 mm³); its copies start on the plane at the height of the point
   (they end at 53.0 instead of 53.990). With a tooth 10 mm wide (10b) they follow a cylinder, but 5 mm
   too far out, as if they started on the first tooth's end. It depends on the point: on the same
   cylinder beside the tooth, (14, 48, 2), every copy is right, and so are the copies of a new body. That it is possible:
   `pattern-of-a-tooth-on-a-cylinder.possible` has the face's name beside the point (`face_names`, as SolidCraft saves an
   extrude it made itself) and gives 2400 mm³, the wider tooth and the mirror too. On 0.72.1 the name did not help the sample.

## Fillets and chamfers of the samples, reading checked

In each of these the body before the feature equals the solid the file keeps of that step, the
picks lie on the edges, and SolidCraft 0.72.1 refuses the feature in every way named above. No
design of our own yet.

- `Minimalist Wallet` (the metric files) Fillet4: 1 mm on the edge of a round of 1 mm ("the ball
  is as wide as a face it rolls on").
- A contact line leaves the face: `SUN GEAR 2.6` Fillet2 (4.6 mm), `spool_holder_base` Fillet2,
  `corner_ptfe_plate` Fillet4, `[a]_z_tensioner_x4_6mm` Fillet3, `z_drive_main_a_x2` and
  `corner_a_x2` Fillet1, `side_skirt_a_300_x2` Fillet2, `exhaust_filter_grill` Fillet5, `Connecting Rods` Fillet3, `Life Fitness
  IC7` Fillet1, `Prong` of `Yesoul S3` Fillet3, `Strap` of `Shifter_Cover_single` Fillet2 (also 5 and 6),
  `ESP32_TouchDown_Case` Fillet3, `mira_main_body` and `mira_propellers_guard`, `screw on part` of the
  four APP2 files Fillet1.
- Runs off into the material: `prop plate` Fillet3 (3 mm), `[a]_filter_access_cover` Fillet2,
  `Link 3` of `Robot
  Assemble` Fillet3, `HIPLEG_real` Fillet7.
- The rest: `chain_anchor_igus` and `_generic` Fillet4, `Digital Level Holder v7` Fillet3, `[a]_belt_clamp_x2`
  Fillet2, `6-12 END File` Fillet1, `hydrogel_seeding_mould_5mm` Fillet1, `ESP32_TouchDown_Case_with_Grid`
  Fillet3, `[a]_tensioner_left` Fillet2, `ptfe_plate` Fillet10; chamfers `umbilical_mount_front` Chamfer1,
  `end bit` of the four APP2 files Chamfer1.
- On 0.68.0, not asked again: `Precision Machining Caliper INCH` Fillet2, `z_carriage_front`.
- A corner or a blend that fails: `LcdCabinet` (`DisplayCase`) Fillet1 (3.5 mm), also at half the size; `Design 20 v1` Fillet2 (3 mm, "Corner
  Geometry Computation Failure"; builds at 0.8 of it), `Gripper v2` of `Robot Assemble` Fillet2 (2.5 mm;
  builds at 1.58), `Jaw 1` of `Six Axial Cobot.f3d` Fillet1 (4 mm, one of its 14 edges, also at half the
  size), Fillet3 of `3D model Exercise.f3d` (42 edges: a convex and a concave round meet
  where the face between them narrows to nothing, at (-56.294, 128.289, 19); 10 of the edges refused
  alone); chamfers: `Connector_piece` Chamfer6, `ba_pulley_align_Tool` Chamfer5,
  `btt-hdmi-5-prusawire-mount` Chamfer1 (0.5 mm, 68 edges, also at half the size).
- **Asked in divisions too**: hollow and outer edges as features of their own in both orders, each
  edge alone, the chains off, on our body and on the file's own step. None gives the file's next step
  but where it is said:
  - `Device Clip` Fillet4 (0.05 in, 6 edges; 2 build alone), Fillet5 (14 edges, 8 hollow, "their contact
    lines cross before the corner"; at most 6 build one after the other) and Fillet6 (16 edges, "its faces
    turn only 5.84°"; 2 build). Stored: 12824.055 mm³ before them, then 12750.990, 12745.276, 12745.124.
  - `Tweezers.f3d` Fillet1 (1.5 mm, one hollow edge, "not a closed solid"): the round is wider than the slanted
    face of 1 mm beside its edge, which is gone in the file (1744.942, then 1745.943 mm³). Refused from
    0.5 to 1.05 of the size, builds at 0.2; `fit: "reduce"` builds another solid.
  - `Bottom_Half` of both `Shifter_Cover` files Fillet1 (0.75 mm on the rim of a bore of radius 1.5, "narrows to
    a point, where the edge touches another edge of that face tangentially"): 819.051, then 818.018 mm³.
  - `[a]_belt_tensioner_a_x2.f3d` Fillet1 ("matches none of the 48 edges"): three features (the outer edges that
    meet the hollow ones, the hollow ones, the rest) build the file's step, 1787.572 mm³ and 1361.105 mm².
    Fillet2 (0.6 mm, 12 edges) is then refused on the file's own step too: edges 7 to 11 in every division.
  - `z_drive_retainer_a_x2.f3d` Fillet3 ("matches none of the 172 edges"): 19950.070 without the chain, 19951.523
    and 19953.216 with the hollow edges first, against 19942.918 mm³.
  - `Plant Platform` Chamfer1 (case 5 above): the divisions that build give 985.35 to 987.77 against 985.748 mm³.
  - The same divisions of the fillet that alone holds its file, in some 40 further files: only `z_mount_rear`
    Fillet5 builds the file's step (above). Not reached: `Jaw 1` of `Six Axial Cobot` (time), `Head` of
    `TinyEngineerHalloween`, `ptfe_plate` Fillet10, `Wallet_Challenge` Fillet4, `z_mounts_front`.
- **DeleteFace beside a cylinder**, every face of the feature picked: `Flip Chip Tabs.f3d` and
  `Engraved Flip Chip.f3d` (counterbores; the bore of radius 2.54 mm would have to run on;
  1077.98733 before, 1102.13779 mm³ after), `ARM` of `VehicleSuspension.f3d` DeleteFace1 and 2 (four
  faces of a slot; 121910.891, then 125035.125), `поперечина передняя` and `задняя` of `TechCNC_AP4060`
  DeleteFace2, 5, 8 and 11 (825863.618, then 824619.548; the floor alone and with the bore refused).
- **OffsetFaces**: `ptfe_holder.f3d` OffsetFaces1 and 2 (the top by -0.4 mm: Fusion moves the chamfers
  at its edge along; refused at any amount, the chamfers' faces alone move), `Ball` of the Device Stand
  files OffsetFaces1 (-0.254 mm: the three cylinders move, no torus does), `LHS input` of
  `tangletron-3000.f3z` OffsetFaces2 (-0.05 mm: 19 of its 27 faces move alone, 8 do not); also there
  `RHS input` OffsetFaces1 and `input link` OffsetFaces2.
- `z_joint_upper_x4` and `z_joint_upper_hall_effect`, Fillet4, 3 mm on an upright edge that ends at a
  ledge 1.65 mm wide below a wall: SolidCraft builds it and stops at the ledge, Fusion's round
  runs on up the wall (7797.977 against 7795.899 mm³); Fillet6, 2 mm at the wall's foot, is then
  refused.
- `rear_vertext_upper_brace` Fillet9: "not a closed solid" with the chain; without it one edge
  stays sharp (6983.829 against 6983.268 mm³).

### Refused on the file's own body too

The refused feature in our words, put on the body the file keeps of the step before in place of
ours (WORKING-NOTES.md "A refused feature on the file's own body"): SolidCraft refuses it there
the same, so neither our body nor its faces are the cause. Volumes in mm³, before and after
the feature in the file.

| Component, feature | Before | After |
|---|---|---|
| `btt-hdmi-5-prusawire-mount` Chamfer1 | 7781.729 | 7670.237 |
| `screw on part` of the APP2 files Fillet1 (a round that ends in the thread) | 1539.697 | 1533.330 |
| `end bit v4` of the same files Chamfer1 (2 mm) | 11171.822 | 11214.040 |
| `Design 20 v1` Fillet2 | 80567.281 | 79910.619 |
| `[a]_filter_access_cover` Fillet2 | 24863.890 | 24861.385 |
| `Echelon Mount` of `bike mount v4` Fillet2 | 18668.783 | 18709.123 |
| `spool_holder_base` Fillet2 (6 mm) | 23950.018 | 23882.891 |
| `round_hydrogel_mould_smaller v5` Fillet1 ("a blend past its faces would take off ...") | 168.865 | 162.705 |
| `[a]_Z_Cover_Rear` Fillet5 | 13592.725 | 13591.105 |
| `side_skirt_a_250_x2` Fillet1 | 51760.885 | 55219.376 |
| `Handle` DeleteFace27 (a tangent chain of rounds beside a cylinder) | 46300.575 | 47434.441 |
| `robotic arm shoulder_BASE v2` OffsetFaces5 (a cylinder of radius 67 moved by 8 mm onto one of 75) | 309301.705 | 334338.199 |
| `M3 hex nut T-Nut 3030 v3` of `Prusawire.2026.R1_Modeled_Belts.f3z` Fase2 (0.4 mm, 8 edges, four of them beside the faces a Thicken of a trimmed surface made; those four are refused one by one too, 16 s for the eight) | 718.922 | 717.339 |
| `Bottle Sample.f3d` and `Bottle Sample - Small.f3d` Shell1 (2 mm inside, 8 faces open) | 2814043.146 | 236579.520 |
| the same files BoundaryFill1 (the cavity below a plane at z 70, a new body) | 236579.520 | 2384804.989 (the new body) |

- The Shell of the Bottles: "the face comes to a sharp crease or point at (16.51933, -27.324938,
  151.887882) ... so the face's offset would fold there at any wall", with walls of 2, 1 and 0.2 mm, with the
  8 faces, the bottom or none open, and on the file's step before the SplitFace. The corners are the
  file's own surfaces' (FORMAT.md "Shell"). Outside: "the face can't be moved by this amount". With all
  16 faces of the rim open: "SMLib's check refuses the result (the body already fails it): 10 failed tests:
  SmSurface::Test #1 Bad Surf FlatCorner".
- Their BoundaryFill (`solid.boundary_fill`): "SMLib's check refuses the result: 10 failed tests:
  SmBrep::Test #59 Tolerance: Edge tolerance relative to brep tolerance (offset=0.11833069,
  tolerance= 0.01)"; the file's body has edges up to 0.0789 mm off its faces. So these two files stay their
  exact solids; their Shell and BoundaryFill are not read further.

Two shells build there and still give no history:

- `Top Cover` of `Security+Camera+IND (1).f3d`, Shell1 (2.5 mm, two faces open): Revolve1 takes two
  adjoining regions, and SolidCraft's body keeps a face for each line of the profile where the
  file has one (6 faces against 4, volume and area the same), which the shell refuses, also with
  all four flat faces open. With the outline of the two regions drawn as whole lines the shell
  builds, but 66107.207 mm³ against 66129.004: SolidCraft moves the revolved torus (radii 11.636
  and 63.364) onto a spline that is not its offset. On the file's body it gives 66129.004.
- `Ejercicio11_Jarron v3`, Shell1 (4 mm): 153647.688 on the file's body against 153677.309.

Refused on a body equal to the file's, not asked on the file's own:

- `Base Plate` of `Powersports Water Pump Assembly.f3d` DeleteFace1, "the neighbouring faces do not close
  the gap": 8526.399, then 8695.809.
- `midspan_panel_clip` Fillet8 and `corner_panel_clip` Fillet6 (0.4 mm at (14.114, -0.794, -3)): 1576.348, then
  1576.576.
- `Case` of `Four Button Module.f3d`, C-Pattern1: it repeats a fillet of 0.5 mm, whose copy at (-11.27, -8.07,
  10.26) is refused as a fillet of its own too.
- `z_joint_lower_x4` Draft1, "the offset is refused at face 2: how far its neighbours extend to meet it has no
  certified bound".
- OffsetFaces1 of `Short case`, on a base feature's solid, "a blend on a moved face cut by other faces could not
  be taken off": 47512.179, then 48352.179.

## Not reproduced, reading not checked beyond the words

By components / files, the words without names and places. No design of our own exists for
them, and whether our reading is right was not looked at; they are not ready for a report.

- Corners: "a fillet corner where a convex and a concave round leave the vertex along one
  tangent, so that their contact lines cross before the corner" and "SmBlendSetback: a round must
  be one Bezier span across its rails", in other files than `Device Clip` (`z_motor_mount_a_x2` Fillet4,
  52 edges); a chamfer's corner 1.
- Each after steps that are all the file's: Chamfer1 of `end bit v4` in `dual chanel end bit (spring.f3z`
  (a hollow edge; "the largest distance that fits is 1.113 mm"), Fillet2 of `torch extender.f3d` ("larger than
  the faces beside its edges allow") and Fillet3 of `[a]_z_tensioner_x4_6mm.f3d` ("builds at a radius of
  0.546 mm").
- `BH SB3 spinbike Insert v2.f3d` and `BH SB3 spinbike +Insert v3.f3d`, Extrude2: a join of 3 mm by a ring about
  Extrude1's body, whose walls meet it 2.5e-13 mm apart: "relating the operands' entities failed", for its
  regions together and one by one; the file's step has one body of 13450.370 mm³.
- "narrows to a point": Chamfer6 of `Z_Stepper_Right` in `z_mounts_front.f3d`; our body leaves the file's
  steps before it, at the refused Fillet2.
- SMLib's own failures, 1 file each: "Unable to Make Topology", "trim_leaks", "SMLib's check refuses the
  result" (of a blend).
- OffsetFaces of `Completed Filter Design.f3d`: `Nozzle (1)` OffsetFaces1 moves the four helical faces of a
  modelled thread (root r 26.5112, crest r 27.6311 and both flanks, 4.5 turns of pitch 2; the file's step takes
  288.32 mm³): "the face can't be moved by this amount". `Clamping Insert` OffsetFaces1: "a blend on a moved
  face whose section is no circle"; its Fillet1 is not the file's either ("Builds, and is not the stored solid").
- OffsetFaces: "the offset is refused at face N: how far its neighbours extend to meet it has
  no certified bound" 4 / 4 (and since, on 0.68.0, `Ball` of `Device Stand.f3d` and three
  components of `tangletron-3000.f3z`; OffsetFaces2 of `Plug` in both `Shifter_Cover` files), "a blend on a moved face could not be taken off" 1 (since also
  OffsetFaces1 of `leadscrew-knob-big-wheel`, `the-circuit-graver-ii v42.f3z`, `Mirror v6` of `OpenHornet Canopy Bow.f3z`: "... cut by other faces could not be taken off"),
  "the surface of a face moved by 2 collapses onto its spine" 1 (`WheelRight` of `Robotito
  v3.f3z`, where Fusion lets the face vanish; since also OffsetFaces1, moved by 20, of `Cube Holder` and
  `Collimator Holder` of `Optical Path.f3z`, not looked at further); a thread:
  "its surface opens across its seam" 1 (since also `XGantry` of the B1 files; `XRoller Bottom` there and the two input links of `tangletron-3000.f3z` "no certified bound"), "an offset edge use's UV trim curve does not span
  its edge's interval" 1.
- DeleteFace of `VZ330-AluZ-BedWago.f3d`: DeleteFace1 "borders face 14, a cylinder: to remove a tangent
  chain of rounds, select all the round faces", DeleteFace3 to 5 "healing this selection requires planar
  neighbours to close the gap". Its joined Mirror1 behind them makes the three bodies of the file's step.
- Base-feature solids (the solid is the file's, not a history; 26 files looked at again on
  0.72.1): "needs repair before it can be modelled" alone holds one component
  (MAPPING.md "History", condition 3), on the plugin only: `90065A113` of `Case_Revision 1 v39.f3d`,
  where `evaluate` says it in the history and not of the exact solid; the command line keeps
  that history. What else holds one: a later feature refused because "SMLib's check fails it as it was before this feature"
  (Revolve1 of both `Filter_Challenge` components, Split1 of `Main body` of both `Assembly_2` files). Seam edges, edges off their faces and
  patches continued past their knot range leave the solid as written: volume, box and centre
  are those 0.68.0 measured (MAPPING.md "History", condition 3).

## A join that leaves a gap open

SolidCraft closes a gap between a join and the wall it runs up to when it is at most 0.00001 mm wide.
`join-that-closes-a-gap`: a block with a slot filled again up to 0.000009 mm before the slot's wall, one solid
without a slit (4952 mm²). `join-that-leaves-a-gap`: the same with 0.0000103 mm; it builds without a word and
keeps the slit (5072 mm²). The words below have no design of our own.

The sample: the root of `Orbiter Toolhead Sensor Mount v3.f3d`, Extrude2, 9.2 mm from a face picked, which alone
keeps the file from its whole history. Fusion closes the gap. The body before it is the file's (16122.4443 mm³), the wall across
the slot lies 0.0000103 mm beyond the join's end and leans by 10⁻⁶ rad. SolidCraft says "the union deleted
face 2865 and the solid it bounded merged into the outside", on the file's own step too. The file's
next step: 17079.676 mm³, 6689.269 mm². 9.20001 mm builds that volume with a slit (6822.635 mm²), 9.19 to
9.1999 mm leave one at the end; neither is the file's number.

## Builds, and is not the stored solid

Features SolidCraft 0.72.1 builds without a word whose solid is another than the file's: the
component keeps its exact solid (`history-differs`), but for the case below the table, which
the importer writes another way. Every feature before it equals the solid
the file keeps of that step, and size and edges are the file's. Other options and orders of
the edges gave no feature here the file's solid.

| File, feature | SolidCraft / stored | What differs |
|---|---|---|
| `Mount` of design `a49ab831-...` in `EnderWire-Open-Initial.f3z`, Chamfer1, 0.4 mm (measured on 0.68.0; the file ends at the time limit, so not measured with `corner: "chamfer"`, which should cut them) | 11991.5608 / 11991.5967 mm³, 5175.917 / 5175.696 mm² | the corner faces where three chamfers meet: each chamfer's face is √2 · d² / 4 larger at such an end; the volumes agree within the file's approximated faces (0.039 mm³) |
| `HM10 Toolhead PCB Mount` of `Z_Axis_Stepper_Mounts.f3d` (`github/PrintNC-V4__Design/V4-Behind_the_Curtain/CAD`), Chamfer1, sets of 0.5 and 1 mm | 2622.192 / 2622.123 mm³ | the 4 corner faces (0.24 mm²) where chamfers of both sets meet, faces at 85° and 135°; each set is a feature of its own, so `corner: "chamfer"` does not reach them |
| `spool_holder.f3d`, Chamfer1, 0.4 mm | 18058.055 / 18046.157 mm³, 10384.177 / 10370.249 mm² | 8 of its 125 edges, between a flat face and a cylinder at 108.4°: SolidCraft cuts 0.4 / tan(54.2°) = 0.288 mm off either face, the file 0.4 mm; with two distances, or a distance and 45°, too. These edges run on smoothly into square ones: chamfers of their own with a larger distance give other solids. The import stops before it, at Extrude9 (`history-rebuild`): its join to a face ends 0.000002 mm short of the wall, 74.999997867987 mm, and SolidCraft refuses the union as Extrude2 of `Orbiter Toolhead Sensor Mount v3` above. At 75 mm it builds and Chamfer1 gives these numbers, so the length is left as the file has it |
| `square_triple_2mm_ v2.f3d` (`github/SerioLab__SOL3D`), Shell2, 1 mm | 757 / 941.8 mm³ | a ring wall exactly 1 mm thick is gone, 84 mm² by 2.2 mm; the file keeps it. The same with the faces in any order |
| `IntroCube.f3d` (`github/tertiarycourses__TGS-2021005540-...`), Fillet2 | 416971.843 / 416982.024 mm³ | the same faces; the corner between the rounds of 21 and 24 mm has another surface, 800.768 against 801.665 mm² |
| `Design 21 v1.f3d` (`github/Ahmedshaikh77__Fusion-360/Basic Designs`), Fillet11, 2.5 mm on both edges of a web 5 mm thick | 181907.421 / 181905.118 mm³ | at the web's end the file has a torus piece of 10.556 mm² at (95.49, -2.42, -35.10) and SolidCraft none; its end plane is 527.002 against 517.474 mm² |
| `Filter_Challenge Exercise_CAD.f3d` (`autodesk-learn-dts-design-a-water-filter-...`), `Clamping Insert`, Fillet1, 1 mm on the 12 edges of a window through a ring | 17064.911 / 17064.555 mm³, 7129.498 / 7129.653 mm² | the four corners on the ring's hollow side: the file has a torus piece of 3.458 mm², SolidCraft a spline face of 3.639 |
| `End Outer` of `Parametric Cable Drag Chain.f3d`, Fillet1, 0.8 mm on three edges in one line (x 36, z -3.25), the sides between faces at 120°, the middle at 90° | 0.345 / 1.571 mm³ taken off | the file runs the sides' cylinder on through the middle, cut off by z -3.25 (one face of 7.7325 mm²); SolidCraft gives the middle a tangent round of its own (13.3204). Other than the file's too: the sides alone, the middle alone, each with and without the chain. The body of 321.07 mm³ the file keeps from Extrude6 on is the half that join took in |
| `RobotDyn Expansion Board w/ encoder v5` of `SINGLE Encoder.f3d`, Fillet1, 3.5 mm on 16 edges, and Fillet3, 3.5 mm on both edges of a step 3.5 mm high | Fillet1 adds 239.591 / 145.107 mm³, Fillet3 +8.206 / -8.206 | a hollow and a full round that need more than the face between them: the file leaves the hollow one and moves the other to meet it (Fillet3: by 0.94 mm), SolidCraft the other way round. Hollow edges first as a fillet of their own: 258.693. All between is the file's. It also stores four bodies of features that are gone, which no history gives |
| `Handle` of `Chip Hook.f3d` (two courses, `autodesk-learn-cam-turning-projects-...`), Fillet2, 2.54 mm on a circular edge | 34989.046 / 34991.383 mm³, 11362.086 / 11362.443 mm² | the ring beside the edge is 2.242 mm high and ends in a hollow edge: the file ends the round on that edge, its torus moved by 0.0175 mm so that it passes through it; SolidCraft rolls past it also with `overflow: "keep_edges"` |
| `MotorPulleySup` of `MOD_JOINT`, Chamfer11, 2.5 mm | 2181.549 / 2179.299 mm³, 2349.755 / 2343.983 mm² | at (-7, ±17) the file's chamfer runs on up the step beside it, to z 10; SolidCraft's stops at the edge's end, z 1 |
| `Design 16 v1.f3d`, Loft1, 4 line sections and 2 rails | 16736.022 / 16737.203 mm² | SolidCraft's surface runs over its sections and rails, y 0.0165 to -70.0165 and z ±35.0165, the file's ends on them (0 to -70, ±35); the same with every `rail_fit` and with each rail as one curve of degree 5; without rails 17544.137. Thickened: 167230.003 / 167170.636 mm³. Fillet1 after it, a full round of 35 mm, is refused ("Fillet Surface Computation Failure") |
| `LM2596` of `FlangeCutter.f3z`, Fillet1, 0.4826 mm | 405.1992 / 405.2024 mm³, 360.1619 / 360.1866 mm² | the round at the pin's end: the file's body still reaches x -9.0678, SolidCraft's -9.0570 |
| `wristBearingSupport` of `MOD_JOINT`, Hole1, countersunk, its place 3 mm below the body | each hole cuts 12.617 / 6.283 mm³ | the file's cone ends before it reaches the body, SolidCraft's begins where the axis enters the body. Plain holes would be the file's |
| `LeMond Promaster.f3d` (`github/doudar__SmartSpin2k`), Fillet1, 2 mm on 4 lines along a bulb; `Peloton.f3d` beside it the same | 15299.751 / 15304.387 mm³, 6633.665 / 6638.547 mm² | at the bottom, where the face goes on past the bulb in one plane, SolidCraft runs the round to the vertex and closes it with a flat piece (0.86 mm²; the round 63.26 mm²), the file's stops on the bulb's wall continued (51.2 mm²), as both do at the top. The same without the chain, for each pair alone and with `keep_edges` |
| `Rejilla` of `Box.f3d`, Web1, 7 walls of 4 mm in a frame | without a depth 3623.389, with one of 2 mm 5673.798 / 5682.243 mm³; 8081.797, 9059.814 / 9045.441 mm² | without a depth the walls stop at the frame's step, at half its height; with one they end square at the line's end in the frame's round corners, where the file's run on to it. `extend`, `whole_curves: false`, `symmetric` and `flip` change nothing |

**An extrude of a face with a hole that touches its outer edge at a corner fills every hole
of the face** (0.72.1, 2026-12-25). `face-with-a-hole-at-its-edge`: a plate of 100 × 100 × 5
mm with a square hole that stands on its corner at the middle of one side, and its top face
extruded by 5 mm as a document's link to the face (`linked_faces`): the new body is 50000 mm³
with 6 faces, the plate below it 49000 with 10. With the hole 1 mm away from the side
(`face-with-a-hole-near-its-edge`) both have 49000; two holes that touch each other are right
too. The command `solid.extrude {face}` gives the right body on the sample's plate: it saves the outline
as curves (`auto_face`), and what is lost is lost when a document's link is projected. The sample:
Extrude3 of `case bottom v6` in `case bottom - F3Z.f3z`, 55649.6 against 20950.684 mm³. The
importer draws the outline of such a face (`docs/fusion/MAPPING.md` "An extrude of a face").

## Forms of a Loft SolidCraft builds as another body

Measured on 0.72.1 with the file's own sections, headless. "Plain" is the loft without the rails or
the condition. The importer refuses these forms by name (`docs/fusion/MAPPING.md`, the Loft rule).

| Loft | Stored | SolidCraft |
|---|---|---|
| `2-14 Sample File v1.f3d`, three sections | 618966.334 mm³, 51522.441 mm² | 626366.276, 51530.018; with `measured_spacing` 609169.615, 51343.659; with `continuity` farther off |
| `Device Stand.f3d` Loft1, three sections | 567581.350 mm³, 38490.282 mm² | 567775.020, 38497.680; with `measured_spacing` 567625.233, 38491.734 |
| `2-15 Sample File.f3d`, three sections and a rail | 635381.744 mm³, 53157.740 mm² | `scale` 437638.985, `stretch` 517779.214, plain 626366.276; refused as a centre line |
| `Six Axial Cobot` Loft1, two sections and two rails, with the body it joins | 648410.684 mm³ | `scale` 734305.784, `stretch` 656805.743, plain 590332.630 |
| `FanBlades.f3d`, `direction` at the last end, angle 0, weight 1 | 28340.919 mm³, 8130.843 mm² | plain 27693.978, 7863.800; `g1` there 29023.275, 8345.643; `g1` at both ends 28363.685, 8176.190 |
| `LampCap` of `TinyEngineerHalloween.f3d`, four sections, `direction` at the first end | 1368.312 mm³, 1015.632 mm² | plain 1239.005, 999.958; `g1` there 1431.979, 1038.796; `g1` at both ends 1450.076 |
| `UAV_V1.f3d` Loft1, a section to a point with two rails (the sections taken from the sketches) | 12174896.72 mm³, 435606.21 mm², 4 faces | with the rails 10772516.9, 418804.5, 18 faces (0.8 s); plain 1333055.7, 130245.8 |
| Bevel gears of `MOD_JOINT.f3z`, a cut to a point | 24.29 mm³ per tooth gap | 22.30 |

`leave` with the angle 0 changes nothing at any strength, so it is not Fusion's `direction`.
`kbd67-case-minimalist-v7.f3d` 323694 has 19 rails, SolidCraft takes 16.

## The Lip of the Device Stand

`Device Stand.f3d` and `Completed Device Stand.f3d` are the only files of the corpus with a Lip (FORMAT.md "Lip"), one
pair in `Base`, repeated in the lists of `Bottom` and `Top`. The rims are splines, the cut of a loft of three
sections by a plane. Measured on 0.72.1, headless, on the bodies of `Device Stand.f3d`:

- **`plastic.lip`** on the file's lower half: "raising a band: not supported yet: a rim edge that is a spline; a lip
  follows only lines and arcs". It has no angle for its walls either.
- **On the file's own halves nothing joins or cuts**: the lip as a sketch swept round the rim's edge builds as a new
  body (652.852 mm³), but its join is refused, "SMLib's check refuses the result: 1 failed tests: SmFace::Test #36
  Face Near missing Seam", and the groove's cut, "SMLib's result is not a closed solid". With the STEP's uncertainty at
  0.01 to 0.00001 mm in place of 0.1 both are refused too ("relating the operands' entities failed").
- **The Split before the Lip is refused already** on the solid `Base` starts with (94355.52 mm³): "the first operand
  already fails it", Test #36, at 0.1, 0.01, 0.004, 0.001 and 0.0001 mm. So reading the Lip gives `Base` no history.
- **On SolidCraft's own body** (its Shell of the file's step before, 94057.096 against 94355.519 mm³, then its split) the
  swept join and cut build, in 1 to 2 s: 43619.669 to 44272.498 mm³. The offset of the projected rim is refused
  there: "free-form offset has a nonsmooth source junction". So the Lip is worth reading once SolidCraft builds
  the loft of three sections ("Forms of a Loft" above), whose body it needs.
- Behind it stands the Mirror of a SnapFit (8860), which the importer does not read; `Bottom` and `Top` have the
  loft itself and bodies of other components as well.

## Surfaces extended

The files with Fusion's surface features (FORMAT.md "SurfaceOffset, SurfaceExtend, SurfaceRuled and
SurfaceDeleteFace"), measured on 0.72.1, headless, on the bodies the file keeps of the step before:

- **`Linkage LH` of `Motorcycle Suspension Linkage.f3d`, SurfaceExtend1** (15 edges of a copy of five
  faces by 8.89 mm; the file's step 4109.7216 mm² in 5 faces): `surface.extend` in the modes
  `natural`, `tangent` and `curvature` says "the extended faces can't meet at their corner: a
  neighbouring edge carried along its tangent never meets the moved edge (not supported yet)", with
  the edges of the holes "not supported yet: extending an edge of a hole"; `law` builds
  another body, 4110.289 mm² in 8 faces. Behind it stand eleven SurfaceDeleteFace, two
  SurfaceRuled, two SurfaceTrim and the Stitch that stays open: none was tried, the chain ends
  here. `Flip Chip` of the same file has a fillet of variable radius.
- **`Base Plate` of `Powersports Water Pump.f3d`, SurfaceExtend1** (eight copies of the
  component; the file's step 862.2256 mm² in 1 face): `natural` and `curvature` are refused,
  `tangent` and `law` give 862.1130 mm² in 4 faces.
- **The cause in both**: Fusion ends the extension of an edge square to that edge, SolidCraft
  carries the neighbouring edge on along its tangent (`trim_extend.rs` of its `solidcore`).
- **The T-Nut of `Prusawire.2026.R1_Modeled_Belts.f3z`** (design 9) is the one component whose
  SurfaceTrim SolidCraft builds as the file has it, and the Thicken, the fillet and the two
  extrudes behind it (each step within 1e-5 of the file's); its last feature is the chamfer
  Fase2 of "Refused on the file's own body too".
- Not tried: `Casing.f3z` (four SurfaceOffsets, and an extrude that is not read), `Monitor_5-Zoll.f3d`,
  `vz200.f3d`, the butane torch, `SMBeeHive1.2.f3z`, the ESP32 enclosure.

## Looked at and not to be had from the history

- `Bottom Shell` of `Casing.f3z` and `all together.f3z` (0.72.1): the booleans on its bodies, from Extrude1 (a cut) on and
  also the joins Extrude13 and 21 on the bodies of the file's own steps 24 and 41: SMLib's check says "the first
  operand already fails it" (edges about 0.011 mm off their faces). Emboss2 (a sketch text whose faces are not
  kept) is not read either.
- `Component` (id 102) of `entire assembly v5.f3z`, Combine2: "SMLib's check refuses the result: 3 failed
  tests" (an edge of `Body 1693` is 0.0066 mm off its faces, 0.005 allowed).
- `Component` (id 174) of `rover_2020_wheel_flex.f3d`, two features, each on the file's own bodies
  (0.72.1):
  - Split1, the ring of Base Feature1 (199965.95 mm³) cut by a circle of radius 48.5 mm: "SMLib's check
    refuses the result: 4 failed tests", first "Gap between edge endPoints exceeds tolerance
    (offset=0.011201425 ...)", edge 1908. No reading of the cut helps: radii of 48, 48.49, 48.51 and 49 mm
    are refused too, and by a plane the words are "SMLib's check fails it as it was before this
    feature" (edge 281). It is the body: 56 edges lie up to 3.98e-4 mm off their faces, and ten
    end up to 1.6e-4 mm off their vertices.
  - Revolve1, two regions joined to Extrude1's body (82345.32 mm³; the file has 111112.34 after it): "no
    radial sector of the edge takes the new edge use". Refused as a new body with a Combine too. The
    first region alone joins; the second alone gives the file's volume with an area of 65813 mm² for 44378.
  - The rest builds. From the file's bodies behind these two, Combine2 to OffsetFaces2 give 111216.65 mm³ and
    51007.44 mm² (the file's) and 88803.76 mm³ and 50090.39 mm² (the file: 50095.96), in 31 s, 26 s of them the
    pattern of 30 and the join of its copies.
  - The importer tries it and keeps the exact solids: the import takes 14 to 17 s, 13 s of them for this.
- `Untitled` of `OneRing_v2.f3d`: every feature builds as the file's; the stored solid has besides
  a small engraved piece (three spline faces and one of the cylinder) of operations 1572 to
  1574. The file keeps no feature that made them: its table of operations (`5D89B935`) goes from 1571
  (Sketch12, 354156) to 1720 (the base mesh feature) and names 13 features, none for the numbers between, and
  no other object holds the three. The stored steps have the piece from step 101 on. No history can give it.
- `VacuumCleanerNozzle.f3d` (`Exercise5`), Shell1 (outside): "the face can't be moved by this amount", on the
  body with the file's own loft too (MAPPING.md "A loft between a circle and an outline of several pieces").
- `C01_2_base_snapshot.f3d`: with the outline of Extrude18's regions drawn (MAPPING.md "A sketch
  with a curve twice"; Sketch16 has 8 circles with arcs over each other) every step to Fillet3 is the
  file's but Extrude34's, and Extrude35 is again. Fillet3 (1.5 mm) is SolidCraft's: "larger than the faces beside its edges allow
  ... it builds at a radius of 1.499 mm"; C-Pattern1 and Mirror3 repeat it, and Fillet1 and Fillet4 are refused too.
- `Precision Machining Caliper - INCH.f3d` (two copies), component `Single Piston Caliper - Front`:
  SolidCraft refuses Extrude11 with "unknown profile", with the outline of its 4 regions drawn too (41 curves, two of
  them splines), and Fillet2 and Fillet3 either way.
- `nozzle_probe.f3d`, C-Pattern1: 9084.98345 mm³ and 3338.549 mm² against 9085.03513 and 3337.227.
  The pattern repeats ribs that a later chamfer meets; the file's copies run on to the chamfer's
  cone, SolidCraft repeats the ribs' own tools, and each copy keeps a flat end of 0.052 mm².
- `z_tensioner_bracket_a_x2.f3d`: up to Sweep1 as the file's steps. Fillet1 and `Fillet1 (2)` build
  16529.0913 mm³ and 6350.673 mm² against 16529.0006 and 6350.780; Fillet3 "the fillet meets a
  corner of this kind at (-7.888, -1.800, 17.800), which SMLib's blends do not handle yet";
  Fillet4 "larger than the faces beside its edges allow" at (-13.556, -1.800, 6.800), builds at 0.89999 mm.
- `[a]_y_endstop_pod` of `ba_drive_units.f3d`: Fillet4 "larger than the faces beside its edges allow"
  at (44.048, 57.499, 7.694), builds at 0.252 mm; Fillet5 the same; Fillet8 status 1001, "a blend past
  its faces lies on the body's boundary away from its creases". Its two sweeps are the file's steps.
- `Y Idler` of `EnderWire-Open-Initial.f3z` (two designs), up to Loft4 as the file's steps: `Chamfer1
  (3)` at (-20.000, -17.344, 4.967) fits up to 0.515156 mm, Chamfer5 at (-14.302, -40.000, 1.461) up to
  0.0648 mm, Chamfer3 at (20.375, 0.000, 17.263) up to 0.305442 mm.
- `locker-test` of `the-circuit-graver-ii v42.f3z`, up to Sweep2 as the file's steps; Fillet1 is not built.
- `Adjust_screw.f3d`: OffsetFaces1 and 2, a face of the threaded end moved in by 0.6 mm
  each. On the file's own body of the step before (14 of its history): "the face may move in too far: no room
  could be shown inside the body behind it" and "an edge of its offset closes to nothing" (status 203); on the
  rebuilt one "the face can't be moved by this amount" and "a blend on a moved face whose section is no circle".
  In the file they take 377.7 and 248.3 mm³.
  SolidCraft 0.72.1 needs 404 s to refuse OffsetFaces1 (one `smlib_offset_faces` call, `--profile`); the
  features before it take 49 s, so the file's import takes ten minutes and ends as the exact solids.
  Open whether the history would equal the stored solid with them: the rebuilt body is 0.109 mm³ over the
  file's after Sweep1, 3.350 after C-Pattern1 and 4.869 after Thread1 (7384.137 against 7379.268).
- `body.f3z`: Chamfer4 (1.2 by 13.277 mm at the edge (-9.046, 24.855, -10.400)) "larger than the faces
  beside its edges allow; the largest that fits is 0.954 times the distances given". The bodies before it are
  those of the file's step 30 (Extrude11). At 0.95 of its size it builds and takes 25.679 mm³, as the
  file's 28.520 of step 31 asks for (0.95² of it is 25.739). Its Coil with the outward triangle and its
  sweep with a guide surface build, 591.432 and 6183.066 mm³ against the file's 591.432 and 6183.071.
  Behind Chamfer4 only Extrude45 and Combine10 are refused, for a body that is not made without it.
- `Housing` of `Powersports Water Pump Assembly.f3d` (8 copies): Fillet5 "Fillet Surface
  Computation Failure" (status 1001), and Fillet8.
- `Z_Chain_Lower_2hole` of `z_chain_lower.f3d`: Fillet20, a corner at (-20.229, -21.000, 3.000) that is
  "not supported yet"; DeleteFace5 behind it is refused too.
- `Spur Gear (14 teeth)` of `end effector.f3d` and `ROBOTIC ARM.f3z`: Extrude4 takes ten regions of Sketch42 (the
  gear's outline in some hundred short splines); SolidCraft finds none at (397.376, 324.173).
  Without it Extrude6 and Extrude8 take away what the file's steps do. Its copy `(1)`: Extrude5 "a
  merged vertex needs tolerance 0.000109 to cover its certified gaps".
- `GT2 Idle pulley` of `T1-toolchanger New assembly.f3z`, Extrude6 (a join): the same volume and area; the
  file has one body of two pieces, SolidCraft two bodies.
- `SeatLeft` of `TinyEngineer`, Extrude2: the stored body is cut by a sliver region (0.455 mm³) that
  the profile's loops leave out.

- `100um_straight_triangle_grooves v1.f3d`, Shell1: a wall of 1 mm in a body 2 mm thick, "no room for a
  cavity could be shown"; the file's step has 705 mm³.
- `Echelon Mount` of `bike mount v4.f3d`, Fillet2: its edge turns 13.72° only, SolidCraft takes the round
  for nothing.
- `Top` of `Minimalist Wallet_CAM.f3d` and of the imperial wallet, Extrude5: a thin cut whose "wall is
  thicker than the radius of a curve it follows". The wall (0.127 mm, inside three closed chains) is
  read right: without it our history has 18.743 mm³ more than the stored body; inside it takes 18.71
  (inner corners round, a little more when sharp), centred at least 18.90, outside at least 18.87.
  Four of the outline's splines end with a radius of 0.013 to 0.077 mm, below the wall: SolidCraft
  refuses any such free-form curve, Fusion trims the offset there.
- `Hook` of `Chip Hook.f3d`, Thread1 (size): the bent pipe from radius 3.175 to 3.1242 mm, "SMLib cannot
  recover its radius law".
- `BKHM12_BF12_Risers.f3d`: `BF12` DeleteFace1 ("the gap left by face 11 cannot close"; the file's step has
  34946.851 mm³), MoveFace1 of `HM12-57` and MoveFace3 of `BKHM12 Riser` ("the face can't be moved by this
  amount"; the second changes nothing in the file's step).
- `DecorativeVase.f3d` (`PracticeSession1`), Thicken1 (+1.2 mm): SolidCraft's patch of the Form's rim and its
  stitch (23 ms) give the file's open body (21457.180354 mm²), and the Thicken fails on that body and on
  the stored one, to either side, in 0.03 s: "the wall is thicker than the face curves at (21.083311,
  -11.162213, 99.117398), so the face's offset would fold there; on that side the wall must be thinner
  than 0.6 mm" (-1.2 mm: 0.28 mm). The Form's face alone is refused in the same words, the patch alone with
  "SMLib's result is not a closed solid". Thinner walls build in 4 to 9 s, the limit confirmed (0.59 mm
  builds, 0.6 does not), and end otherwise than Fusion's at the open rim: the top is at z = 100.31 with
  0.5 mm, the file's solid (25065.823 mm³, 5 faces) ends at z = 100.00 with 1.2 mm.
- `2-17 Surface Modeling Example File.f3d` SurfacePatch and `BiomecanichalLegProsthesisPrototype.f3d` 398: a patch
  through curves inside its outline. `surface.patch` takes `points` and no curves. Not tried:
  `surface.boundary`; the point inside of 398.
- **A pattern of an extrude that starts on a curved face**: `Tire.f3d` C-Pattern1, 14 × (Extrude2, Fillet1)
  about the tyre's axis. The extrude itself builds (0.72.1): `from` a point of the cylinder of radius 50, by
  -3.5 mm, on the file's body of the step before gives the file's step (85491.2176 mm³, 22960.9997 mm², the end
  a cylinder of radius 50 moved along the extrude), and Fillet1 the next one. Its copies start level instead, at
  the height of the face in the middle of the profile, with no warning: of 2 copies at 90° the second is a flat
  box between the planes at 49.326 and 52.826 (86137.136 mm³ instead of 86159.433), a `mirror` the same. The 14
  copies also climb on each other: 93616.269 mm³, 29870.359 mm², out to 56.44 mm; the file has 93926.983 mm³,
  26847.434 mm², 53.48 mm. The same with the start face by its name (`face_names`). A pattern of the tooth's 13
  faces is refused ("healing this selection requires planar neighbours to close the gap"). Trying the history
  took the import from 2.7 s to 25.8 s, for nothing.
- **An extrude that starts on a curved face**, alone: SolidCraft follows the face for one side by a distance. It
  starts level where the profile is wider than the cylinder or taller than the face,
  with a taper, two sides or symmetric. Not written, because no component of the corpus gains by it: `Tire.f3d`
  has the pattern; seven of the eight of `WonderWomanTiara.f3d` run along the face at the point taken, and its sweep,
  Split and Combines are refused too; `BiomechanicalLegProsthesisWithSocket.f3d` 20040 and
  `Annelise.f3z` Extrude5 stand beside other refusals.
- An extrude that ends at a body where the profile meets several of its faces (`Top_Assembly_112926.f3z`
  Extrude12, 74577; the ends of `Monitor_5-Zoll`): `to` takes one face. The 3D labels' Extrude8 ends on one
  flat floor and builds (`docs/fusion/FORMAT.md` "To a body").
- `Tapered Impeller - Challenge.f3d`, Draft1: "the offset is refused at face 1: how far its neighbours
  extend to meet it has no certified bound"; its Extrude1 is the file's step (16148.745 mm³).
- `Mount` of `EnderWire-Open-Initial.f3z`: every extrude is the file's; Fillet5 (3) fails at a corner (SMLib,
  1001) and Chamfer1 at walls that touch along a line ("at most 1.326 mm").
- `deck_panel_rear_right_silverpsu-meanwellpsu v9` of `Prusawire.2026.R1_Modeled_Belts.f3z`, MoveFace1
  ("the face can't be moved by this amount"): the file's steps up to it (30532.4925 mm³), after it 30260.9325.
- `CW2 Chain Anchor 3 Hole SW Short v0` of the same file: its three DeleteFace and its OffsetFaces on the
  body of the base feature ("no neighbouring plane extends across it").

## Behind a feature that is not read

Asked on 0.72.1 of the bodies the file keeps of the step before, so that nothing is decoded for a
history SolidCraft refuses anyway:

- **ReplaceFace** (`8BD31492`), in all three files that have it: "the face can't be moved by this amount".
  `SocketForLegProsthesis.f3d`, steps 8 to 11: each takes away one corner shelf (plane z = -20, 134.717 or
  94.424 mm²) and runs the cylinder of radius 30 down to the spline face, 55678.87 to 53229.78 mm³ and 26 to
  22 faces; `face.delete` is refused there too ("borders face 11, a free-form (spline) face"). Combine1
  behind them gives two pieces for the file's one. `Robotito v3.f3z` `Body1`, step 25: two faces beside y = -3 go
  into that plane; the one tilted by 0.04° (353.2 mm²) is refused, the parallel one goes and changes nothing.
  `BiomechanicalLegProsthesisWithSocket.f3d` 1816, step 6: a plane becomes a spline surface, "the target
  face must be planar".
- `Raspberry Pi 5 Case.f3z`: Chamfer1 (19678, 1 mm on the slot's loop at y = -31) is the file's step 9
  (26181.01 mm³, 27668.77 mm²), and the features behind it are the file's up to Fillet4 (step 24). Fillet5
  (1.5 mm, both sides and the end of a slot in a floor of 2 mm) is not: "one blend runs inside the band another takes off a face
  they share; it builds at a radius of 1 mm". Three of its four edges build (28524.25 mm³, the file 28522.13); the
  fourth after them, before them or with the chain off is refused. Fusion rolls the second round on the
  edge where the first begins.
- `Extruder Swiveling Drag Chain v15.f3z`: Combine3 (intersect, step 32) on the file's own bodies (the
  history's own bodies it takes): "SMLib's check refuses the result:
  ... Edge tolerance relative to brep tolerance (offset=0.0053, tolerance=0.005)". Fillet2 (8 mm) on the
  body of step 37: "the fillet is larger than the faces beside its edges allow ... a contact line leaves the
  face it rolls on", each edge alone too.
- `UAV_V1.f3d` Fillet1 (12 mm) on the file's own Loft: "the blend failed (status 1001)" (2.0 s).
- `3-8 Sample File.f3d`, main component: Draft 213 is step 3, Fillet1 to Fillet3 are the file's. Drafts 606 and
  2358 with the plane the file names: "a drafted plane is not parallel to the pull"; about a plane laid along the
  face through the same hinge line they build the stored steps. Fillet4 (25 mm, a slanted elliptical rim) is off by 8e-6
  in volume and 1.05e-5 in area. OffsetFaces 13243 and 13257 (-10 mm, a swept wall): "its surface opens across its
  seam". The base solid of `Neck` "needs repair", so its Combines, Extrude1 and Chamfer1 are refused.
- `Direct Mount Mod v12.f3z`: Chamfer1 (67284) and Fillet5 are the file's; Fillet13 (67402, 1.5 mm, 19 edges):
  "larger than the faces beside its edges allow" on one body, "could not be certified within its tolerance
  in the work allowed" on the other (13 s), with the chain off and the edge not read added too.
- `New assembly.f3z` `new toolhead` DeleteFace2 and `PrintNC_Logo.f3d` DeleteFace1: "the gap left by face 17
  (15) cannot close: no neighbouring plane extends across it".
- `Arms_Body v1`: a later feature names a base mesh body that is "not closed".

## Behind a named piece of a cut

Asked on 0.72.1 with the pieces under their own names (MAPPING.md "The pieces of a cut"):

- `Spoon.f3d` (one solid, whole but for this) Fillet2: "larger than the faces beside its edges allow".
- `Gripper v0` of `Robot Assemble.f3z`: a fillet by the same words, and Fillet3 "the blend failed".
- `Case_Revision 1` v14 and v15, Extrude11: "unknown profile at [-112.971, -57.219] in Sketch1", an engraved
  icon of 0.3 mm whose cubic splines cross the lines of a square by 0.003 mm; the sliver region is not found.
- `Jig` of `Air_Quality_Sensor_Assembly.f3z`, DeleteFace1: a spline face beside a torus.
- `mcu_base_einsy v2` of `Prusawire.2026.R1_Modeled_Belts.f3z`, Hole7, before the cut: **case 7**, not ours. Our body before
  it is the file's of that step (51998.2098 mm³, 149 faces), and the file's next one has the hole: a notch of its
  cylinder in the wall beside it, 5 mm deep (51995.907 mm³, 151 faces). Extrude45 has taken the material on the
  hole's axis away before. A cut of the same circle and depth builds exactly the file's next step, and so does
  the hole drilled from its other end; the rest up to the cut then builds, with its two pieces the file's
  (31927.787 and 7227.999 mm³). Not written so: behind the cut SolidCraft refuses DeleteFace9 and DeleteFace10 ("a corner
  of face 437 touches a face that cannot move") and Fillet3 ("the blend failed"), and the component stays its solid.
- `Claw_Undermount v8` of `CENTERSTAGE_Off_Season_Fusion360.f3z`, Combine1 and Combine2: **case 8**, not ours. Target and
  tool are the file's bodies under their names. Each tool has a sliver face (0.0009 mm wide, 19.6 and 4.8 mm long) on a
  `sweep_sur` spline that the file stores within 0.0347 mm (FORMAT.md, `sweep_sur`),
  wholly beside the face's edges. SolidCraft leaves the face out ("loop encloses no (u, v) area") and reads
  the solid as surfaces. With the slivers' surfaces laid on their edges it reads both as solids (12573.565
  and 17399.033 mm³) and refuses the joins all the same: "SMLib's check refuses the result (the second operand already
  fails it)", an edge 0.0151 mm off its faces, 0.01 allowed.
- `Practica2_Jarron v2` of `DecorativeVase.f3d`, Shell1 (2.5 mm), before the cut: "an edge of the wall closes to nothing".

## Would need a feature the design does not have

- The four `TimingPulley...` of `MOD_JOINT.f3z`, C-Pattern2: a pattern of the faces of the gap that the first
  extrude (a new body) and Fillet1 made. SolidCraft refuses the faces ("the picked faces do not close
  into a pocket or a boss"): the five of the gap and its rounds after Fillet1, the three of the gap
  after Fillet1 or after Extrude1. Repeating the extrude copies bodies (28). A cut of the gap's shape, added
  and patterned with Fillet1, gives 1510.431 mm³ and 975.705 mm² for `TimingPulleyMotor v9`, the
  file's step 4 1507.886 and 965.527: not the file's body either.

## Looked at and ours

- "the ball is as wide as a face it rolls on, so its centre stays put and the round cannot
  end at the edge's end" (4 / 4; `github/JonathanCastilla__P4HBionics-Introduction-To-Parametric-Design-In-Fusion360/Exercises/Exercise2_ElbowBracket/ElbowBracket.f3d`):
  in that file three fillets of 7.5 mm are read and the stored solid has two such cylinders.
  The points of `Fillet2`'s edges lie on no edge of the body (the sketch was changed under
  it); SolidCraft rounds the bar's end with it all the same, and `Fillet4`, whose end it is,
  finds it round. A full round on a slanted or a square end of a bar builds in a design of
  our own.
- An earlier feature gives another body than the file's step, so the refused fillet proves
  nothing: `ButtonPocket` of `TinyEngineerBellButton` Fillet3 (its circle is parted into 16 pieces and listed
  once). With Fillet2 and Fillet5 each as one feature every step up to Fillet5 is the file's; from
  Extrude6 (a cut) on 0.051 mm² are missing, then Fillet3 is built otherwise.
- Departs before the refused feature, cause not found (command line, 0.72.1):
  - `BF12 Riser` of `BKHM12_BF12_Risers.f3d`: OffsetFaces2 (48842.262 against 48835.819 mm³).
- `RobotBody` of `Motor design v3.f3d`, EdgeFlange3 (117342.565 against 117492.865 mm³), SolidCraft's: where
  the new flange meets the two that stand, Fusion leaves those whole and makes the new one 197.2 mm wide,
  SolidCraft trims all three at the corner (198.08 mm; MAPPING.md, `sheet_flange`).
- `base` of `sheet metal v1.f3d`, EdgeFlange3, the same: 28847.085 against 29180.908 mm³. The new
  flange stands across the end of a bend. The file ends the standing sheet at y −47.0 and the new one
  at z 3.0; SolidCraft mitres them to y −47.439 and z 2.561. Its Unfold, the cuts in the flat sheet and its
  Refold build.
- `IC4 Mount` of `bike mount v4.f3d`: equal up to Combine2. Fillet4 is ours: the file did not compute it
  (FORMAT.md "A feature's message"). Without it Fillet5 is the file's, and Fillet6 is SolidCraft's: 9 mm on
  three edges "is larger than the faces beside its edges allow" (it builds to 2.274 mm); the file's step has
  it. `Echelon Mount` of the same file is refused at Fillet2 ("round too small").
- `Minolta 2006-3309-2 v9.f3d`: Thread1's groove is ours, too narrow by 0.0061 mm (FORMAT.md "Thread"). With the
  right one every step to Extrude7 is the file's; Extrude11 is SolidCraft's, "unknown profile" for the corner
  between two circles and a conic of four points. It fails alone too: circles of 6.5 mm at (0, 0) and
  2.5 mm at (6.3582, 5.3351), degree 2, points (7.965138, 3.420026), (6.736687, 2.393753),
  (6.210394, 1.917650), (6.244769, 1.803570); without weights, split at its knot or with an end moved up
  to 0.1 µm inwards the same. The conics of three points beside it are found.
- `Parametric Cable Chain v10` of `Parametric Cable Drag Chain.f3d`: its Combines are the file's; `RemoveBody` names
  `Body 15857`, the target of Combine2, which Extrude13 (a join that names no bodies, three become
  one) took in under another name. The component keeps no body of its own; its file waits for `End Outer` too.
