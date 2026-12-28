# Fusion histories SolidCraft refuses

What SolidCraft 0.72.1 says of a feature of a Fusion history that is read, where the file's
stored solid shows the feature built. For a report to SolidCraft's maintainers: each case has
a small design of our own in `docs/fusion/refusals/` (written by `make.py` there; no byte,
name or number of a third-party file) and one command that shows it. Third-party files are
not attached.

Every design below was run on 0.72.1 on 2026-12-25: SolidCraft refuses and builds each as
0.68.0 did and in its words (a refusal no longer begins "not supported yet: ";
`round-at-a-foot-onto-a-rounded-edge.both-pieces` adds that one pick lies on no edge of the
body now and was carried to the nearest one), and the two `face-with-a-hole` designs give the
volumes they gave. The fifth case was reported with its four designs as
tangency-labs/solidcraft#35976 (2026-12-21). The counts and the words of the
corpus are run 13's, on 0.62.0, with the check run again on 2026-12-18 for the files concerned
(`python3 tools/fusion_blockers.py --whole`, list 2): 83 components of 51 files have a blend
or an offset SolidCraft refuses; 22 files are held back by nothing else. Both are upper
bounds: our reading was checked on the smallest file of a row only, and one such file was
ours (below).

## To see a case again

    solidcraft-cli eval docs/fusion/refusals/NAME.json --quiet

prints the feature and SolidCraft's words and exits 1; a design that builds prints nothing and
exits 0. Run it with a data folder of the test's own (`XDG_DATA_HOME=out/sc-data`).

## Reproduced in a design of our own

| | Design (`NAME.json`) | SolidCraft 0.72.1 | In the corpus (0.62.0): components / files | Smallest file |
|---|---|---|---|---|
| 1 | `round-wider-than-cylinder` | "the fillet is larger than the faces beside its edges allow, at the edge at (-5.000, -0.000, 10.000): the rolling ball does not fit a face it rolls on; it builds at a radius of 5 mm" | 3 / 3, the same words | `github/Magum23__DTS-diy-wheel-truing-stand/pin.f3d` |
| 2 | `round-wider-than-the-face-above` | "the fillet is larger than the faces beside its edges allow" | 12 / 12, the same words | `github/sahko123__Analog-Watch/analclock v1/finger shim v4.f3d` |
| 3 | `chamfer-on-an-edge-a-hole-cuts-short` | "the chamfer is larger than the faces beside its edges allow, at the edge at (7.998, 20.208, 10.000): the round runs past the edge where it should end, into an opening beside its end; the largest distance that fits is 0.097 mm" (0.62.0: the same without the words between the colon and the semicolon) | 4 / 4 with these words; 9 / 8 with "the chamfer's contact line leaves the face it runs along", the sample's words | `github/liangy10__APP2/single chanel end bit (spring).f3d` |
| 4 | `round-at-a-foot-onto-a-rounded-edge` | "the fillet is larger than the faces beside its edges allow" (at 0.2 mm too) | 8 / 7 with "a contact line leaves the face it rolls on", the sample's words | `github/matthewlloyd__Voron-Parametric/Voron-2/VORON2.4/Panel_Mounting/Handles/handle_a_x2.f3d` |
| 4b | `round-at-a-foot-onto-a-rounded-edge.both-pieces` | "the fillet meets a corner of this kind, which SMLib's blends do not handle yet (where its edges run on tangentially into each other, or meet in a way no blend corner builds)" | 3 / 3 with these words (not looked at) | |
| 5 | `chamfers-at-a-step-on-a-cylinder` | "SMLib chamfer: operation: the blend failed (status 1001): not_found: the fillet edge matches none of the 8 edges of the fillet B-rep" | 1 / 1 (0.68.0), these words for two of its edges, "no distance tried builds" for the feature | `issue-18-plant-platform/Plant Platform.f3d` |
| 5b | `chamfers-at-a-step-on-a-cylinder.foot` | "SMLib chamfer: operation: the blend failed (status 1001): failed: a step of the fillet executive failed (the error info says which): Fillet Corner Error: Vertex Computation Failure" | the same file | |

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

## Fillets and chamfers of the samples, reading checked

In each of these the body before the feature equals the solid the file keeps of that step, the
picks lie on the edges, and SolidCraft 0.68.0 refuses the feature with the tangent chain and
without, edge by edge, and with `overflow` either way. No design of our own yet.

- `Minimalist Wallet` (the metric files) Fillet4: 1 mm on the edge of a round of 1 mm ("the ball
  is as wide as a face it rolls on").
- "larger than the faces beside its edges allow": `SUN GEAR 2.6` Fillet2 (4.6 mm), `prop plate`
  Fillet3 (3 mm), `Precision Machining Caliper INCH` Fillet2, `Connecting Rods` Fillet3,
  `Design 20 v1` Fillet2, `Design 16 v1` Fillet1, `ESP32_TouchDown_Case` and `_with_Grid` Fillet3,
  `Digital Level Holder v7` Fillet3, `spool_holder_base` Fillet2, `Shifter_Cover` Fillet1,
  `8-2` and `8-3 Sample File` Fillet1, `6-12 END File` Fillet1 (2), `corner_ptfe_plate` Fillet4,
  `chain_anchor_igus` and `_generic` Fillet4, `z_mount_rear`, `z_carriage_front`.
- A corner or a blend that fails: `Device Clip` Fillet4, `Tweezers` Fillet1, `LcdCabinet`
  (`DisplayCase`) Fillet1; chamfers: `Connector_piece` Chamfer6, `ba_pulley_align_Tool` Chamfer5.
- `z_joint_upper_x4` and `z_joint_upper_hall_effect`, Fillet4, 3 mm on an upright edge that ends at a
  ledge 1.65 mm wide below a wall: SolidCraft builds it and stops at the ledge, Fusion's round
  runs on up the wall (7797.977 against 7795.899 mm³); Fillet6, 2 mm at the wall's foot, is then
  refused.
- `rear_vertext_upper_brace` Fillet9: "not a closed solid" with the chain; without it one edge
  stays sharp (6983.829 against 6983.268 mm³).

## Not reproduced, reading not checked beyond the words

By components / files, the words without names and places. No design of our own exists for
them, and whether our reading is right was not looked at; they are not ready for a report.

- Fillet, "larger than the faces beside its edges allow": "the blend runs off a face into the
  material" 4 / 4, "no corner where
  its rounds meet could be built at this size" 2 / 2, "one blend runs inside the band another
  takes off a face they share" 2 / 2. "A contact line leaves the face it rolls on", each on
  the very body the file keeps of the step before: Fillet2, 5 and 6 of `Strap` in
  `Shifter_Cover_single.f3d` and `Shifter_Cover v10 v2.f3d` (4.499, 2.399 and 1.625 mm build)
  and Fillet3 of `Prong` in `Yesoul S3.f3d`: they hold those three files (`Strap` also by Extrude10,
  FORMAT.md "To a face and the faces beside it"; the first two also by the next line).
- Chamfer, the same family: "the chamfer's offset does not fit a face it runs along" 5 / 4,
  "the blend runs off a face into the material" 1.
- Corners: "a fillet corner where a convex and a concave round leave the vertex along one
  tangent, so that their contact lines cross before the corner" 4 / 4, "SmBlendSetback: a
  round must be one Bezier span across its rails" 3 / 3, a chamfer's corner 1
  (`autodesk-learn-dts-design-a-device-stand-course-resources/Design a device stand course
  resources/Datasets/Device Clip.f3d` has the three fillet kinds).
- "a face beside its edge narrows to a point, where the edge touches another edge of that
  face tangentially": fillet 1, chamfer 1.
- SMLib's own failures, 1 file each: "SMLib's result is not a closed solid"
  (`Exercises/Exercise1_Tweezers/Tweezers.f3d` of the repository named below), "Fillet Corner Error: Corner Geometry Computation
  Failure", "Unable to Make Topology", "Fillet Surface Computation Failure" (fillet 1,
  chamfer "no distance tried builds" 2 / 2), "the fillet edge matches none of the N edges of
  the fillet B-rep", "trim_leaks", "SMLib's check refuses the result".
- OffsetFaces: "the offset is refused at face N: how far its neighbours extend to meet it has
  no certified bound" 4 / 4 (and since, on 0.68.0, `Ball` of `Device Stand.f3d` and three
  components of `tangletron-3000.f3z`; OffsetFaces2 of `Plug` in both `Shifter_Cover` files), "a blend on a moved face could not be taken off" 1,
  "the surface of a face moved by 2 collapses onto its spine" 1 (`WheelRight` of `Robotito
  v3.f3z`, where Fusion lets the face vanish); a thread:
  "its surface opens across its seam" 1 (since also `XGantry` of the B1 files; `XRoller Bottom` there and the two input links of `tangletron-3000.f3z` "no certified bound"), "an offset edge use's UV trim curve does not span
  its edge's interval" 1.
- Base-feature solids (the solid is the file's, not a history; 26 files looked at again on
  0.72.1): "needs repair before it can be modelled" alone holds one component
  (MAPPING.md "History", condition 3), on the plugin only: `90065A113` of `Case_Revision 1 v39.f3d`,
  where `evaluate` says it in the history and not of the exact solid; the command line keeps
  that history. What else holds one: "N faces between two edges that lie within
  0.00001 mm of each other left out" with "not imported" (4 VEX files, `1x1 Angle` and `3x C-Chan`),
  and a later feature refused because "SMLib's check fails it as it was before this feature"
  (Revolve1 of both `Filter_Challenge` components, Split1 of `Main body` of both `Assembly_2` files). Seam edges, edges off their faces and
  patches continued past their knot range leave the solid as written: volume, box and centre
  are those 0.68.0 measured (MAPPING.md "History", condition 3).

## Builds, and is not the stored solid

Features SolidCraft 0.68.0 builds without a word whose solid is another than the file's: the
component keeps its exact solid (`history-differs`), but for the case below the table, which
the importer writes another way. Every feature before it equals the solid
the file keeps of that step, and size and edges are the file's. No design of our own yet but
for the first (Inventor's repro in `docs/WORKING-NOTES.md`, "Chamfers at a corner").

| File, feature | SolidCraft / stored | What differs |
|---|---|---|
| `Soft Jaw.f3d` of the Rod, the Crank and the Cylinder Flange course (`autodesk-learn-project-2`, `-4`, `-9`), Chamfer1, 0.508 mm | 182647.487 / 182647.399 mm³ | the 8 corner faces where three chamfers meet: 8 · d³ / 12 = 0.0874 mm³ |
| `XRail` and `YRail Centering Guide` of the six `PrintNC V4 ...f3d`, Chamfer3, 1 mm (measured on `XRail` of B1) | 43159.3756 / 43159.2923 mm³ | one such corner: 1/12 mm³ |
| `Mount` of design `a49ab831-...` in `EnderWire-Open-Initial.f3z`, Chamfer1, 0.4 mm | 11991.5608 / 11991.5967 mm³, 5175.917 / 5175.696 mm² | the corner faces where three chamfers meet: each chamfer's face is √2 · d² / 4 larger at such an end; the volumes agree within the file's approximated faces (0.039 mm³) |
| `square_triple_2mm_ v2.f3d` (`github/SerioLab__SOL3D`), Shell2, 1 mm | 757 / 941.8 mm³ | a ring wall exactly 1 mm thick is gone, 84 mm² by 2.2 mm; the file keeps it |
| `IntroCube.f3d` (`github/tertiarycourses__TGS-2021005540-...`), Fillet2 | 416971.843 / 416982.024 mm³ | the same faces; the corner between the rounds of 21 and 24 mm has another surface, 800.768 against 801.665 mm² |
| `Design 21 v1.f3d` (`github/Ahmedshaikh77__Fusion-360/Basic Designs`), Fillet11, 2.5 mm on both edges of a web 5 mm thick | 181907.421 / 181905.118 mm³ | at the web's end the file has a torus piece of 10.556 mm² at (95.49, -2.42, -35.10) and SolidCraft none; its end plane is 527.002 against 517.474 mm² |
| `Filter_Challenge Exercise_CAD.f3d` (`autodesk-learn-dts-design-a-water-filter-...`), `Clamping Insert`, Fillet1 | 17064.911 / 17064.555 mm³, 7129.498 / 7129.653 mm² | the round itself; what of it was not looked at |
| `Handle` of `Chip Hook.f3d` (two courses, `autodesk-learn-cam-turning-projects-...`), Fillet2, 2.5 mm on a circular edge | 34989.046 / 34991.383 mm³, 11362.086 / 11362.443 mm² | the round is wider than the ring beside it. SolidCraft rolls past the ring also with `overflow: "keep_edges"` (own shaft, r 12 and r 10: 15235.070 mm³ with either word), which most likely is what the file does |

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

## Looked at and not to be had from the history

- `Untitled` of `OneRing_v2.f3d`: every feature builds as the file's; the stored solid has besides
  a small engraved piece (three spline faces and one of the cylinder) whose operations 1572 to
  1574 belong to no feature of the file: most likely its feature was deleted.
- `z_chain_guide.f3d`, Loft1 (a cut): 6642.057 against 6637.786 mm³. The file has one spline face over
  the whole rounded square, SolidCraft eight: another surface between the same sections.
- `Drone_5pol` of `mira_assembly.f3z`, Extrusão1: 107127.212 against 104977.311 mm³. The sketch has
  curves twice, almost on each other, and SolidCraft fills the hole between them.
- `C01_2_base_snapshot.f3d`, Extrude18 (a cut): 43319.96 mm³ in 8 bodies against 552745.04. Sketch16
  too has curves twice, almost on each other, and SolidCraft's regions run into one another.
- `nozzle_probe.f3d`, C-Pattern1: 9084.98345 mm³ and 3338.549 mm² against 9085.03513 and 3337.227.
  The pattern repeats ribs that a later chamfer meets; the file's copies run on to the chamfer's
  cone, SolidCraft repeats the ribs' own tools, and each copy keeps a flat end of 0.052 mm².
- `Closed_Exhaust_Plate_MM.f3d`, Extrude2 of `NewExhaustMod_M10 v8`: it takes six faces of another
  component's body, whose outline has splines of degree 5 with weights, which SolidCraft's
  sketch is not given; linked, they find other faces (1910.29 mm³ against 1283.46).

## Looked at and ours

- "the ball is as wide as a face it rolls on, so its centre stays put and the round cannot
  end at the edge's end" (4 / 4; `github/JonathanCastilla__P4HBionics-Introduction-To-Parametric-Design-In-Fusion360/Exercises/Exercise2_ElbowBracket/ElbowBracket.f3d`):
  in that file three fillets of 7.5 mm are read and the stored solid has two such cylinders.
  The points of `Fillet2`'s edges lie on no edge of the body (the sketch was changed under
  it); SolidCraft rounds the bar's end with it all the same, and `Fillet4`, whose end it is,
  finds it round. A full round on a slanted or a square end of a bar builds in a design of
  our own.
- An earlier feature gives another body than the file's step, so the refused fillet proves
  nothing: `ButtonPocket` of `TinyEngineerBellButton` Fillet3 (its circle is parted into 16 pieces and listed once).
