# Test files wanted

Some questions about the file formats cannot be settled from files found in the wild: they need
files saved for the purpose, usually a pair that differs in one thing only. Each entry says
what to make, step by step, and what it settles. Terms and how to send files are in
[CONTRIBUTING.md](../CONTRIBUTING.md) "Giving test files"; a file that must stay private is
never attached to an issue but sent through the upload page <https://autodesk-import-upload.oapp.workers.dev>.

For every entry:

- Make the files from scratch, small (a few boxes are enough), and change **only** what the
  entry names between the saves. Use Save As for the second file, do not rebuild it.
- Give all files of an assembly (its folder), zipped, and say which Inventor or Fusion
  release saved them.
- A screenshot of each state helps: it is the proof of what the program shows.

An entry is deleted when its question is answered.

## Inventor

### 1. A part hidden in a sub-assembly's own view

Settles whether a parent assembly shows a part that only the sub-assembly's view hides
(`docs/inventor/FORMAT.md` "Which occurrences a view hides"; issue 7). Until then such a part
comes in shown and the report names it.

1. Make three parts `a.ipt`, `b.ipt`, `c.ipt` (boxes of different size).
2. Make `sub.iam` with `a` and `b`. In its design view `View1` turn the visibility of `b`
   off. Make a second view `AllShown` with both shown, then activate `View1` again. Save.
3. Make `parent-as-placed.iam`: place `sub.iam` and `c.ipt`, touch nothing else, save.
4. Save As `parent-other-view.iam`; there set the occurrence of `sub` to its view
   representation `AllShown` (right-click the occurrence > Representation), save.
5. Say for each parent whether `b` is visible on screen.

### 2. A work plane shown and hidden in a part

Settles what a part's active design view and the switch Object Visibility do to work
geometry (`docs/inventor/FORMAT.md` "Shown or hidden in a part").

1. Make `plane-on.ipt`: one box, one user work plane, one work axis, one work point, all
   visible. Save.
2. Save As `plane-off.ipt`: turn the visibility of the work plane off (right-click >
   Visibility), nothing else. Save.
3. Save As `all-off.ipt` from `plane-on.ipt`: View > Object Visibility > User Work Planes
   off (the plane's own Visibility stays on). Save.

### 3. Grounded, suppressed and flexible occurrences

Settles three flags of an occurrence that are presumed or not read (`docs/STATUS.md`,
assemblies). One base file and three copies:

1. `base.iam`: two parts `a` and `b`, none grounded, and one sub-assembly `sub.iam` (two
   parts joined by one constraint that leaves a motion free). Save.
2. Save As `grounded.iam`: ground `a` only.
3. Save As `suppressed.iam` from `base.iam`: suppress `b` only.
4. Save As `flexible.iam` from `base.iam`: set the occurrence of `sub` to Flexible only.

## Fusion

### 4. A design with a known volume

The reference to check the solid reader against a number calculated by hand
(`docs/fusion/FORMAT.md` "Open questions", 2).

1. One sketch, one extrude: a box 40 × 30 × 20 mm with one through hole of 10 mm diameter
   along the 20 mm side. Export as `known-volume.f3d`.
2. Give the volume Fusion shows in the body's Properties.

### 5. A moved body with known coordinates

Settles where a moved body stands ("Open questions", 1).

1. A box 10 × 10 × 10 mm with one corner at the origin. Export as `body-at-origin.f3d`.
2. Move the body (Modify > Move/Copy, a body, not a component) by 100 mm in X and turn it
   30° about Z. Export as `body-moved.f3d`.
3. The same once more with the box in a component that is moved by an occurrence instead:
   `component-moved.f3d`.

### 6. A hidden body and a rolled-back timeline

Settles which bodies are in the design as the user sees it ("Open questions", 1 and 3).

1. Two boxes as two bodies, one fillet as the last feature. Export as `shown.f3d`.
2. Hide the second body (the eye in the browser). Export as `body-hidden.f3d`.
3. From `shown.f3d`: drag the timeline's marker before the fillet. Export as
   `rolled-back.f3d`.
4. From `shown.f3d`: suppress the fillet. Export as `suppressed.f3d`.

### 7. The four operations of an extrude

Settles what an extrude's `a` = 3 is and confirms join and cut on a design made for it
(`docs/fusion/FORMAT.md` "Extrude").

1. A box 40 × 40 × 10 mm from a sketch on XY (new body). Export as `op-new.f3d`.
2. A second sketch on XY: a circle of 20 mm diameter at the box's centre. Extrude it 25 mm
   upwards with the operation Join. Export as `op-join.f3d`.
3. From `op-new.f3d`: the same circle, extruded 25 mm with Cut: `op-cut.f3d`; with
   Intersect: `op-intersect.f3d`; with New Body: `op-new-body.f3d`.
4. Give the volume Fusion shows for each.

### 8. Profiles of one sketch

Settles how a profile names its regions where lines overlap and where the sketch changes
after the extrude ("Extrude", "Profile" and "Checked by volume").

1. One sketch on XY: a rectangle 40 × 20 mm from the origin and a second rectangle 30 × 20
   mm that starts at x = 20 mm, so their long sides overlap in part. Extrude only the
   region where both overlap by 5 mm. Export as `profile-overlap.f3d`.
2. From the same sketch: extrude the two outer regions (not the overlap) in one extrude,
   5 mm. Export as `profile-two-regions.f3d`.
3. From `profile-overlap.f3d`: edit the sketch, delete one line of the first rectangle and
   draw it again; let the extrude recompute. Export as `profile-redrawn.f3d`.
4. Give the volume Fusion shows for each.

### 9. A fillet with and without the tangent chain

Settles what the byte F of a fillet's edge set says, and the tangency weight
(`docs/fusion/FORMAT.md` "Fillet").

1. A sketch on XY: a rectangle 40 × 20 mm with two corners rounded by sketch fillets of
   5 mm. Extrude it 10 mm.
2. Fillet 2 mm on one straight top edge that runs into a rounded corner, "Tangent Chain"
   ticked. Export as `fillet-chain-on.f3d`.
3. The same fillet with "Tangent Chain" not ticked. Export as `fillet-chain-off.f3d`.
4. From `fillet-chain-on.f3d`: set the fillet's tangency weight to 2. Export as
   `fillet-weight-2.f3d`.

### 10. Chamfers: the tangent chain, two distances, distance and angle

Settles what the bytes B and L of a chamfer say and which face of an edge takes which
distance (`docs/fusion/FORMAT.md` "Chamfer").

1. The body of sample 9 (rectangle 40 × 20 mm with two corners rounded 5 mm, extruded
   10 mm). Chamfer 1 mm, "Equal distance", on one straight top edge that runs into a
   rounded corner, "Tangent Chain" ticked. Export as `chamfer-chain-on.f3d`.
2. The same chamfer with "Tangent Chain" not ticked. Export as `chamfer-chain-off.f3d`.
3. A box 40 × 20 × 10 mm. Chamfer "Two distances", 1 mm and 3 mm, on one long top edge.
   Export as `chamfer-two.f3d` and say on which face (top or side) the 3 mm lie.
4. From `chamfer-two.f3d`: flip the chamfer (the arrow in its dialog). Export as
   `chamfer-two-flipped.f3d`.
5. The box again: chamfer "Distance and angle", 2 mm and 30°, on one long top edge. Export
   as `chamfer-angle.f3d` and say on which face the 2 mm lie; then flipped as
   `chamfer-angle-flipped.f3d`.
6. Give the volume Fusion shows for each.

### 11. An extrude's start and extents

Settles a start offset on an extrude that runs against its sketch's normal, the byte P of
an extent to an object, and which face such an extent names (`docs/fusion/FORMAT.md`
"Extrude": "Start offset", "Through all", "To an object").

1. A box 40 × 40 × 10 mm from a sketch on XY, extruded upwards. Export as `ext-base.f3d`.
2. A second sketch on XY: a circle of 10 mm diameter at the box's centre. Extrude it with
   Start "Offset" 15 mm, Distance 5 mm, New Body: `ext-offset-up.f3d`. The same with the
   direction flipped by the arrow (not by a negative distance): `ext-offset-flipped.f3d`.
   Say between which heights each cylinder stands.
3. From `ext-base.f3d`: the circle sketched on the box's top face, cut with Extent "To
   Object", the box's bottom face: `ext-to-bottom.f3d`. The same sketch, cut "To Object"
   to one of the box's side faces with the direction it needs: `ext-to-side.f3d`.
   From `ext-base.f3d`: the circle on XY, extruded 5 mm with Start "Object", the box's top
   face, and Offset 3 mm: `ext-from-top-offset.f3d`; the same with the direction flipped:
   `ext-from-top-offset-flipped.f3d`. The circle on XY, cut "To Object" to the top face
   with Offset 2 mm and with −2 mm: `ext-to-top-plus.f3d`, `ext-to-top-minus.f3d`. Say
   between which heights each stands or cuts (the sign of an offset from a face).
4. From `ext-base.f3d`: the circle on XY, cut with Extent "All" upwards: `ext-all-up.f3d`;
   a box made 10 mm downwards instead and the same cut "All" downwards: `ext-all-down.f3d`.
5. Give the volume Fusion shows for each.

### 12. A base feature with features after it

Confirms by known volumes which body of a component's `.smb` is a base feature's own
body when later features follow (`docs/fusion/FORMAT.md` "Base features": the rule read
from the corpus), and shows where a sketch made inside a base feature is stored.

1. A new design with the timeline on. Create > Base Feature, in it a box 40 × 30 × 10 mm
   (Create > Box), Finish Base Feature. Export as `base-only.f3d`.
2. From it: a sketch on the box's top face, a circle of 10 mm diameter at its centre,
   extruded 5 mm upwards, Join. Export as `base-extrude.f3d`.
3. From `base-extrude.f3d`: a fillet of 2 mm on the four vertical edges of the box. Export
   as `base-extrude-fillet.f3d`.
4. A new design: one base feature with two boxes apart (40 × 30 × 10 mm and 20 × 20 × 20
   mm), then a cut extrude of a 10 mm circle through the first box only. Export as
   `base-two-bodies.f3d`.
5. Give the volume Fusion shows for each body of each file.

### 13. A timeline with a feature dragged, and a sketch on an offset plane

Settles which of the file's two orders is the timeline's (`docs/fusion/FORMAT.md` "Which
component a feature belongs to", the open point), what a timeline group and a position
snapshot store, and where a sketch on a work plane has its origin.

1. A new design with the timeline on: Sketch1 on XY with a rectangle 40 × 30 mm, extruded
   10 mm (Extrude1); Sketch2 on XY with a circle of 10 mm at (10, 10), cut through
   (Extrude2); Sketch3 on XY with a circle of 6 mm at (30, 20), cut through (Extrude3).
   Export as `order-made.f3d`.
2. From it: drag Extrude3 with its sketch in the timeline in front of Sketch2, nothing
   else. Export as `order-dragged.f3d`. Say the order the timeline shows, left to right.
3. From `order-made.f3d`: select Sketch2 and Extrude2 in the timeline, Create Group.
   Export as `order-grouped.f3d`.
4. From `order-made.f3d`: New Component (empty, `Other`), activate the root again, drag
   the occurrence 20 mm along X, Capture Position. Export as `order-position.f3d`.
5. A new design: a box 40 × 30 × 10 mm by a sketch on XY and an extrude; Construct >
   Offset Plane, 25 mm from XY; a sketch on that plane with a circle of 10 mm at (10, 10),
   extruded 5 mm upwards as a new body. Export as `plane-offset.f3d`. Say between which
   heights the cylinder stands.


### 14. Holes

Settles what tells a hole's extent (a depth, through all, to an object), the bytes b0 to
b2, how a drill point and a counterbore count into the depth, and the diameter a tapped
hole is stored with (`docs/fusion/FORMAT.md` "Hole").

1. A box 40 × 30 × 20 mm from a sketch on XY, extruded upwards. Export as `hole-base.f3d`.
2. From it, each as its own file, one hole of 6 mm diameter on the top face, 10 mm from
   the two edges at the origin's corner (placement "From edges"): Extent "Distance" 8 mm
   with a flat bottom: `hole-flat.f3d`; the same with a drill point of 118°:
   `hole-tip.f3d`; Extent "All": `hole-all.f3d`; Extent "To", the box's bottom face:
   `hole-to.f3d`.
3. From `hole-base.f3d`: a counterbored hole, 6 mm, counterbore 10 mm wide and 4 mm deep,
   Distance 12 mm, drill point 118°: `hole-counterbore.f3d`. A countersunk one, 6 mm,
   countersink 12 mm at 90°, Distance 12 mm, flat: `hole-countersink.f3d`.
4. From `hole-base.f3d`: a tapped hole M6 × 1, Distance 12 mm, thread to full depth, not
   modelled: `hole-tapped.f3d`; the same with the thread modelled:
   `hole-tapped-modelled.f3d`. A clearance hole for M6, fit "Normal", through all:
   `hole-clearance.f3d`.
5. From `hole-base.f3d`: a sketch on the top face with three points, one hole of 4 mm
   through all at the three points at once: `hole-points.f3d`.
6. Give the volume Fusion shows for each.


### 15. Combine

Settles the operation 2, which lump of an extrude has which body record, the second byte
of a body record and how bodies of another component are named (`docs/fusion/FORMAT.md`
"Combine").

1. Two boxes as two bodies, each from its own sketch on XY and its own extrude as a new
   body: 40 × 30 × 10 mm at the origin's corner, 20 × 20 × 20 mm from (30, 10). Export as
   `combine-base.f3d`.
2. From it, each as its own file, Modify > Combine with the first box as target and the
   second as tool: Join `combine-join.f3d`, Cut `combine-cut.f3d`, Intersect
   `combine-intersect.f3d`; each of the three again with "Keep Tools" (`-keep`), and Join
   with "New Component" (`combine-join-component.f3d`).
3. From `combine-base.f3d`: hide the second box (the light bulb), nothing else:
   `combine-hidden.f3d`.
4. A new design: one sketch on XY with two rectangles apart (10 × 10 mm at the origin's
   corner, 20 × 10 mm from (30, 0)), both extruded 5 mm in one extrude (two bodies); a
   third box 60 × 4 × 4 mm from (0, 3) as a new body; Combine, Cut, target the larger of
   the two, tool the third box: `combine-lumps.f3d`.
5. A design with a component holding a box and the root holding a second box that
   overlaps it; Combine, Cut, target the component's box, tool the root's:
   `combine-across.f3d`.
6. Give the bodies Fusion lists in each and their volumes.


### 16. Sketch splines and ellipses in a profile

Settles a profile bounded by a spline, an ellipse or an elliptic arc (no corpus file
builds one), the numbering of the pieces of a cut ellipse, and the line subclasses
`16DEFC4D`, `F279874A`, `EA3B930A` (`docs/fusion/FORMAT.md` "Entities").

1. A sketch on XY with one ellipse, centre (0, 0), major radius 12 mm along a line 30° to
   X, minor radius 7 mm; extruded 5 mm as a new body: `ellipse.f3d`.
2. The same ellipse and a line through its centre along the major axis, cutting it in two;
   one half extruded 5 mm: `ellipse-half.f3d`. Again with a second line along the minor
   axis and one quarter extruded: `ellipse-quarter.f3d`.
3. A sketch with a fit point spline through (0, 0), (10, 8), (20, 3), (30, 10) and lines
   from (30, 10) to (30, -5), to (0, -5) and to (0, 0); extruded 5 mm: `spline-fit.f3d`.
   The same with a control point spline over the four points: `spline-control.f3d`.
4. A closed fit point spline through (0, 0), (20, 5), (25, 20), (5, 22), extruded 5 mm:
   `spline-closed.f3d`.
5. A sketch with a centre line, a line made construction, a projected edge of a box and a
   line of a rectangle, the rectangle extruded 5 mm: `line-kinds.f3d`; say which line is
   which.
6. Give the volume Fusion shows for each.
