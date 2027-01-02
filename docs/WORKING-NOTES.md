# Working notes

Lessons that are neither format facts ([FORMAT.md](inventor/FORMAT.md)) nor conversion rules
([MAPPING.md](inventor/MAPPING.md)) nor project rules ([../CLAUDE.md](../CLAUDE.md)). One line each, with
the reason. Add a line whenever an agent reports a new trap; delete one when it stops being true.
SolidCraft behaviour is that of the supported release (CLAUDE.md) unless a line says otherwise.

## SolidCraft behaviour found by testing

### Picks, sketches and profiles

- **A sketch on the front of a sheet has other axes** (0.72.1): `sketch.create` with a `face` of a
  sheet metal body takes the frame of its flat pattern on the front side. Measured after
  `sheet.recognize`: +Y (X, −Z), +X (−Y, −Z), −Y (−X, −Z), −X (Y, −Z), each half a turn from the axes
  of a plain body's face; ±Z the same.
- **A cut in a sheet has to end exactly at the panel's face, or 1e-6 mm from it** ("sheet machining
  depth is below ..."). A plane written with nine decimals beside a folded panel at an odd angle
  misses it by 1e-10: `V5 Shooter Frame Channel Part 2.ipt` `Cut1`, `M - Main Hook.ipt`. Open.
- An edge or face pick snaps to the nearest one with no tolerance: a wrong point silently takes a
  wrong edge, so every pick is checked against stored geometry before it is emitted.
- A face pick within 0.1 % of the body diagonal of another face is refused as ambiguous.
- A face pick where an earlier fillet or a shell removed the face is refused ("the selected
  planar face no longer exists"); the importer gives such a sketch a free plane.
- A sketch on a face pick that finds no flat face: `sketch.create` refuses it, a document
  (`{"type": "face", "plane", "at"}`) opens without an error, but the sketch is **not** on the
  plane written beside the pick: SolidCraft moves it to the nearest flat face that looks the same
  way, with a `warning` in the timeline ("no face is at the point the sketch was placed on, ..."),
  and sometimes builds another solid with no warning at all. Only a plane of type `custom` stays.
  Both routes write that and report `sketch-face` (MAPPING "What SolidCraft refuses", "The
  plugin's loop"): count those losses to see how often the pick rule misses.
- `sketch.project {axis}` gives a stub from −100 to 100 mm; it does not close a profile region.
- A second projection of the same edge in one sketch is refused; make it once and reuse the id.
- `sketch.project` with an edge point takes the nearest edge the body has at that moment; a point
  on an edge that a later feature makes gives another edge and no error. A point on edges of two
  bodies is refused unless `body` names one (MAPPING "Projected curves", rule 7); the link then
  follows the body named.
- `sketch.project` of a round edge gives the edge as SolidCraft has it, divided where its own
  faces have their seams (angle 0 of an extruded circle), not where the file does: the arc can be
  shorter or longer than the file's, a rim can come out as an arc where the file has a circle,
  with no error, and the profile along it loses its region (`E-Clip.ipt` `Sketch4`). Straight
  edges come out as the file has them. `sketch.inspect` after the projection shows what was drawn.
- A projection whose point lies where another edge passes takes that edge in both routes. The
  document warns on the sketch ("projected edge changed shape and was rebuilt; ..." or "... was
  re-found on the nearest geometry") and keeps the curves as drawn; in a script an edge that
  projects to a point makes no line, and every later line id is one lower than the writer
  counted. `timeline[].warning` of the document's `eval` is the cheapest sign of a wrong pick.
- A profile whose corner is where a line touches an arc (tangent, neither ends there) moves along
  the line by √(2·r·d) when the solver moves either by d: 1e-7 mm on an arc of 28 mm gave 0.003 mm,
  and an exact part became one that differs as soon as its constraints were read (`W50-55003.ipt`).
- **A line tangent to a circle that ends a hair inside it costs the circle its region**: the
  extrude says "unknown profile at ..." for every point in it (0.68.0; circle of radius 3.5 mm,
  line from the tangent point on: refused with the end 1e-6 and 3e-6 mm inside, built at 1e-7
  and less, at 1e-5 and more, outside, and with a line across the circle at any depth). The same
  message for a region beside a line that starts exactly at its tangent point on the circle
  (`ROBOTIC ARM.f3z` "Spur Gear (14 teeth)" Sketch42; found with the line's start 0.01 mm on;
  not worked around), beside a spline that is drawn twice, and beside a line drawn within
  another whose ends lie 80 nm further out (`Splad v25.f3z` "Case Bottom" Sketch9).
- "unknown profile at ..." also comes from a projected edge: SolidCraft projects its own edge,
  which can be an arc of the circle the file means, and the region stays open (`3690-02.ipt`).
- A thin region is not always there for a `profiles` point (0.68.0, a strip along a side, both
  regions picked): between lines 0.1 µm wide it is mostly welded ("2 profile points are given,
  but S has 1 profiles"), from 0.4 µm on found; between circles found from 2 µm on, and below that
  refused or taken for its neighbour: 0.8 µm at radius 20 built the disc twice, with no
  message. In a real sketch strips of 14.5 µm were taken for the neighbour (`Part1.ipt`).
- `profiles: [{point}]` needs `exact_regions: true`, else the pick takes the whole outer curve
  (`solid.loft` takes exactly the region without it).
- A profile pick given as a point stays a point in a document; a script pick is stored as curves
  when they name the region uniquely. Points do not follow later parameter edits.
- Two lines that are not exactly parallel are dimensioned as an angle; give a point and a line.
- A document whose sketch constraints conflict is opened as drawn (warning "the sketch
  constraints conflict (k1, ...)", nothing solved). The same constraints as commands are solved
  one by one: a wrong one that can be met moves the geometry, later ones are refused. So the
  document route hides wrong constraints that the script route shows (MAPPING "Checking a
  rebuild").
- **Ellipses and splines in a sketch**:
  - `sketch.ellipse {center, major, minor_radius, axes: false}`: `center` must be coordinates
    (a point reference is refused). It makes `p<n>` (centre), `p<n+1>` (end of the major axis)
    and the id `e<n>`. Extrudes exactly (π·a·b·h). No ellipse with ends: `sketch.trim` of an
    ellipse leaves `conic` curves.
  - `sketch.spline.control_knots {points, degree, knots, weights?}`: degree 1 to 9, knots with
    degree + 1 equal ones at both ends, weights with degree 2 only. Points are coordinates or
    point references (`"l1.end"`); each point by coordinates takes the next `p<n>` (one counter
    with the ellipse's and the projections' points). A point by coordinates on an existing point
    gets a coincident constraint by itself. Exact for degrees 2 to 5, inner repeated knots and
    conics.
  - In a design document the same curves are `{"type":"ellipse","c","m","r"}` (points `c`
    centre and `m` end of the major axis, `r` the minor radius) and `{"type":"spline",
    "control":true,"degree","nurbs":{"knots","weights"?},"pts"}`; with all points `fixed`
    both extrude exactly (ellipse 6 × 3.5 × 5 mm: π·a·b·h; half of it as a rational
    degree 2 spline closed by a line: half that; six splines as Fusion stores them, degrees
    2, 3 and 5, closed or closed by a line: the integrated area × height to 9 digits).
  - A closed spline (first control point = last) bounds a region; `profiles: [{point}]` picks
    regions bounded by splines and ellipses as it does others.
  - **Fillets beside a face cut by a spline are slow** (`Bottom - Anvil.ipt`: one parabola in a
    cut, then four fillets; the script alone 218 s, most in the last two fillets; `sketch.conic`
    is not faster). Parts with such curves are TIMEOUT candidates at 300 s; with `--timeout 2400
    --retry-timeouts` most finish.

### Parameters, text parameters and 3D sketches

- **A text parameter** is `parameters.add {name, expression: TEXT, unit: "text"}`; in a
  document it is not in `params` but in a list of its own:
  `{"format": "solidcraft/110", "name": "d", "units": "mm", "params": [], "features": [],
  "text_params": [{"name": "JOBNUM", "text": "F-6802"}]}`. An empty text is taken. Names are
  one set with the number parameters' (a second `A` is refused; so are unit and function
  names).
- `parameters.add` with `unit: "text"` trims the text and takes one pair of quotes off when
  the text starts and ends with the same kind and holds no other of that kind (`"quoted"` →
  `quoted`, ` a ` → `a`, `""` → empty). Between quotes of a kind the text does not hold it
  is kept as it is, spaces at the ends too (`"say 'x' "`, `'5" pipe'`). A document's `text`
  is taken as written.
- **`document.inspect` and `eval` do not list text parameters** (their `params` are the
  numbers only); `parameters.list` does: `{"name", "text", "unit": "text", "value": null}`.
- **Expressions keep units** as a product of powers: with `a`, `b`, `c` lengths, `al` an angle
  and `n` a plain number, `a / 2`, `a * b / c`, `n * 5 mm`, `a * (al / 90 deg)` are lengths,
  `a / b` and `a / 1 mm` plain numbers, `al / 2 + 10 deg` an angle, the same in a script (with
  and without `unit`) and in a document (30 expressions tried, all as worked out by hand).
  Inventor's `ul` has no word: a number without a unit is written bare (`tag_width / 2`).
- **A bare number without `unit` is a length in a script**: `parameters.add {name: "k",
  expression: "3 / 2"}` gives 1.5 mm; with `unit: ""` it is the plain 1.5.
- **A document's parameter may have any name** (`mm`, `sin`, `a b` open without an error,
  0.54.1): the document is not checked as `parameters.add` is, so an importer keeps such
  names out itself. Units read in a document's expression: `mm`, `cm`, `m`, `in`, `ft`,
  `deg` (`2 cm` = 20, `1 ft` = 304.8, `2mm`, `1.5e1 mm`, `(2 mm)*3/2`).
- **`document.inspect` lists the parameters** (`parameters`: `name`, `expression`, `unit`,
  `value`, `error`), inside an importer too; the `value` of a `deg` parameter is in radians.
- **A 3D sketch** is `sketch.create3d {name}`, then `sketch.line3d {points: [[x,y,z], ...]}`
  (2 to 500 points, one line a segment), `sketch.arc3d {start, through, end}`,
  `sketch.spline3d {points}` (through fit points), `sketch.spline3d.control_point`,
  `sketch.point3d {point}`, `sketch.finish`; world points in mm. There is no full circle. In a
  document it is a sketch on the XY origin plane whose `sketch` has `"view": {"three_d":
  true}` and `wires`:
  `{"id": "w1", "fit": [[0,0,1.5],[10,20,30]], "pts": [[0,0,1.5],[10,20,30]], "space":
  "component"}` a line; a point is the same with one point and the id `q1`; an arc adds
  `"arc": {"center", "start", "end", "normal", "radius"}` with `fit` = start, a point on it,
  end. `id`, `fit` and `pts` are needed ("damaged design: 3D curve arrays, ids or coordinate
  spaces are invalid" without `pts`); `space` and `view` are not. The arc runs
  counter-clockwise about `normal` from `start` to `end`.
- **`pts` is what is drawn, and SolidCraft keeps it as written**: an arc given with its three
  `fit` points as `pts` stays a corner of two segments through save and edit. `sketch.arc3d`
  writes points a step of 2·acos(1 − 0.001 mm / radius) apart (50 segments for half a turn of
  radius 2 mm, 497 of radius 200 mm); the importer writes the same.
- **A spline by control points in space** is a wire with `fit` = its control points and
  `"control": {"degree": 5}`: the B-spline through its first and last point whose inner knots are
  even, without weights. A `knots` list in `control` is ignored without a message, so a spline
  with other knots or weights cannot be written. `solid.pipe` along it follows the control
  points, not `pts`: bars along two such splines (degree 5, ten points) have the volume of the
  section times the length to 1e-6 mm³. A line's wire may follow it in the same `path`.
- **Ends that meet are tied in a script, not in a document**: `sketch.line3d` commands of
  two points each leave the issue-2 sketch (214 lines, 3 arcs) with 627 degrees of freedom,
  the same curves as `wires` of a document with 1311 and no `wire_constraints`.
- **A script takes longer for each 3D curve the more there are**: 500 `sketch.line3d` 0.6 s,
  4000 37 s (16000 as `wires` of a document open in 0.2 s).

### Features

- A script stops at the first refused command; a document opens and marks what cannot build.
- **A script and a document do not mean the same where a default differs.** A command fills in
  what a document feature leaves open (`targets`, `participants`, an anchor on the face a sketch
  is on, profiles as curves instead of points). `solidcraft-cli script DESIGN|DOCUMENT --out
  FILE` writes any design as `timeline.add {feature}` commands: run it on the design a script
  saved and on the document, and compare the two features field by field.
- `solidcraft-cli run SCRIPT --results` gives for every `solid.*` command `bodies`,
  `created_bodies`, `changed_bodies`, `removed_bodies` and `warning`: the body names at any step
  without cutting the script.
- **A document's `intersect` takes every body of its component**: a revolve with
  `"operation": "intersect"` and no `participants` removes a body it does not touch, without
  a warning (0.68.0; two rings 50 mm apart, one left).
- **A revolve's angles in a document** (0.68.0, `convention` `sketch_normal`): with
  `symmetric` the `angle` is the whole turn, half to each side (360° too); `angle2` turns to
  the side against the sketch's normal, whichever way the axis points.
- **An extrude of a face.** `solid.extrude {face: [x, y, z]}` (`faces` for several coplanar
  faces of one body) extrudes a planar face of a body, holes and all; curved faces are refused.
  `positive` is along the face's outward normal, `negative` into the body (a cut of 2 mm takes
  2 mm off; `through_all` negative takes the whole body). It saves two features: a sketch on
  the face holding its outline as curves of a link, and an extrude with `"profiles": {"type":
  "linked_faces", "links": ["j1"]}` (several faces: the one sketch with links `j1`, `j2`, ...,
  all of them in `links`). A document needs less: a sketch on a `custom` plane
  through the point with no curves and `"links": [{"id": "j1", "kind": "project", "source":
  {"type": "face", "at": [x, y, z], "body": ""}}]`; opening projects the face found at the
  point and the extrude takes it. `body` must be there ("missing field `body`") but any text
  does, also the name of no body. With `"auto_face": true` in the link (as saved) nothing is
  projected again: the curves written are taken as they are, none gives "has no closed
  profiles". The projection can refuse a face it finds ("projected face boundaries cross, touch
  or have ambiguous topology", then "has no closed profiles"): of the four faces that are turned
  copies of one another at z = 5 of `Final gear box for robotic arm shoulder v2` (`Iteration 1.f3z`,
  Extrude12) it takes two and refuses two. A face with a hole that touches its outer edge at a
  corner is taken without its holes, all of them, and nothing is said (`docs/fusion/REFUSALS.md` "Builds,
  and is not the stored solid"). The direction counts along the normal of the plane written (x × y), not the
  face's.
- `solid.extrude` `to` takes one point and decides by itself what it is: on a face (also 0.1 mm
  off it) the extrude ends on that face and is trimmed by it, curved or slanted; away from every
  face it ends in the plane through the point parallel to the sketch.
- `to` on a face the extrude can meet twice ends at the meeting **the point lies on** (0.68.0,
  a cylinder: from inside a ring either side, from outside a rod the near or the far one);
  `direction` does not count. Inventor's rule still takes a point only where the first place
  along the sketch's normal is the file's (`docs/inventor/MAPPING.md` "Where the walls end in
  the file"), as SolidCraft did before: it can be loosened.
- `solid.extrude` `to` and `from` also take a plane (0.72.1): `{plane: {origin, normal}}`, or
  `{plane: NAME}`, which it follows. At a slant the end is cut along it, for a boss and a cut, `from`
  with `to`, a distance (it moves the slanted start along the extrusion) or `through_all`; `direction`
  does not count for `to`. A plane along the extrusion is refused, and with a taper "a taper to a plane
  at a slant to the sketch". Saved in `extent` as `to` (a point) and `to_ref` `{type: plane, plane:
  {type: custom, plane: {origin, x_dir, y_dir}}}`, `from` and `from_ref` alike.
- `to_offset` beside `to` (0.68.0; saved in `extent`, an expression) moves the face itself, a
  cylinder of 15 mm to 14 or 16; positive is further along the way the extrude runs, from
  inside and outside alike.
- `from` and `to` in a slanted plane without a feature for it (0.72.1): beside the point, `from_ref`
  or `to_ref` `{"type": "plane", "plane": {"type": "custom", "plane": {"origin", "x_dir", "y_dir"}}}`
  in `extent`; the point is then a hint only and may lie off every face. With `from` and a `distance`
  (either way, with `distance2` or `start_offset` too) the end is the start's plane moved along the
  extrude. A plane within 5° of the extrude's direction, a taper or through all starts level (by its
  source), without a word; so does `from` a point on a cylinder.
- `extend_to_face: true` beside `to` (0.68.0; saved in `extent`) takes the face's surface past
  its edges, so a profile wider than the face ends on it; without it "the To face does not lie
  over the whole profile". The volume is the same where the face covers the profile. Refused
  with a taper ("extending the To face with a taper"); a taper with `to` alone is built. With no
  body at the `to` point it ends flat at the point's height, without a word (0.72.1): an extrude
  tried alone needs the body whose face it ends on.
- `to2`, the second side's, takes no curved face and none that is not parallel to the sketch
  ("the second side's To Object on a curved face or a face not parallel to the sketch").
- `to` a curved face with `extend_to_face` beside `distance2` (0.68.0): a positive `distance2` is
  built; **a negative one makes no body and no error**. The same solid as one side that starts there
  (`from`, or `start_offset`) is built exactly, of a sketch's region and of a linked face alike.
- `extend_to_face` takes a plane, cylinder, cone, sphere or torus; a spline face is "not supported
  yet: extending a To face that is not a plane, cylinder, cone, sphere or torus". `to` alone on
  one is built where the face lies over the whole profile (`Yesoul S3.f3d` `Prong`).
- `extend_to_face` to a cylinder exactly as wide as the profile, or a plane along the extrude, is
  refused ("the To face, extended, does not meet the whole profile"); with a `to_offset` the
  same is "the profile reaches past the offset surface of the To face".
- `extend_to_face` to the body's own outer cylinder where flutes cut into it takes out more than there
  is, with no error (`the-circuit-graver-ii v42.f3z` `leadscrew-knob` Extrude5: 106.46 of at most
  102.60 mm³). A `to` point in the air beside the face gives the right cut there by chance.
- `to` a cone whose rim lies inside the profile, with the region over the cone's axis, cuts nothing
  and gives no error; `extend_to_face` gives the right cut (`JIS 1176 M12x40.ipt`).
- `to_next: true` (0.72.1; saved in `extent`) gives the exact solid for a boss over a blind hole
  (each part runs to its own floor). It refuses a profile that "starts partly inside a body and
  partly outside" and curved ends "not proved to face the profile all over": of 9 corpus parts
  whose extrude to the next face ends on several faces it built 1 (`Generator.ipt`, exact) and
  was refused in 8, 5 of them exact today as through all.
- A `to` extrude that resolves to nothing can pass with no error and no change
  (`MotorFlexHub.ipt` `Extrusion3`). Its refusals when it does object: "the profile reaches past
  the To face" (without `extend_to_face`), "nothing lies between the profile and
  the To object", "the To object is where the extrude starts".
- `from` with `distance`: starts in the plane through the point and runs `distance` along
  `direction`, `distance2` the other way; saved as `"from"` beside `"distance"` in `extent`.
  Where a face lies at the point, of any component's body and at any angle to the sketch, it
  starts in that face's plane instead and says nothing (0.68.0): the extrude comes out wrong
  or empty; on a face of its own body a mirror of the extrude comes out otherwise. Take a point
  far from every body.
- **Where `solid.hole` starts** (0.52.0, the last three items 0.54.1; on blocks and bars
  of our own; `single`, `direction`, a list of points and `old_surface_start` change none
  of it). Inventor drills
  from the sketch plane; "equal" below is: equal to a cut extrude of the hole's circle from
  the plane, which removes the cylinder from the plane on in every case tried.
  - It starts where its axis enters the body, and a depth counts from there: a centre 4 mm
    above a step 3 mm thick, depth 5, drills through the step where 1 mm is asked.
  - What other faces bound beside the axis above that place stays: the centre over a slot
    narrower than the hole drills the slot's floor alone (a block 20 x 20 x 7, a slot 1.5
    wide and 5.5 deep, a hole of 2.7 from the top plane: 2626.4117 mm³ where the whole
    cylinder gives 2615.9903); a centre 1 mm beside a wall 4 mm taller leaves the wall.
  - The face it enters by is drilled whole when it is flat, however tilted (a wedge of 1°
    to 45°: equal to the cut). A round one not always: across a bar of radius 12.7, a hole
    of 6.477 beside the top line by 0, 1 and 2 mm is equal, by 5 mm it leaves 0.46 mm³ of
    760, by 8 mm 6.1 of 634.
  - A centre on a face whose hole reaches over a lower step beside it: equal.
  - An axis that never enters material (along a smaller hole that is already there, the
    plane on the face or 4 mm above it, through one wall or two): it starts in the sketch
    plane, depths from there: equal. Which way it drills there, no `direction` given: a
    hole at several points against the sketch's normal, also into the air (a sketch on XY,
    the body above it: nothing removed; `flip: true` drills the body, a `direction`
    without `single` changes nothing); a `single` hole into the body.
  - A sketch point inside the material (a block 10 thick, the plane at 6): a through hole
    drills the whole block, both ways (125.66 mm³, not 75.40 or 50.27), with `flip` too. A
    depth, a counterbore, a countersink and a drill point start at the face behind the
    plane (depth 3: z 7 to 10), not in the plane as the command's help says. A cut extrude
    of the circle is the one-way hole (through all 75.40, depth 3: z 3 to 6).
  - `measure_from: "position"` (saved as `"measure_from"` in the feature) counts the depths
    from the centre in its plane when that lies in the air: depth, counterbore, drill point
    and `to` come out as cuts from the plane do (plane 4 above the block, counterbore 7 x 6,
    depth 8: 102.1018 mm³; two points: twice that), a countersink does not (it is made at
    the face: 330.91 where 57.6 is asked). With the centre inside the material it drills
    from the face behind the plane to position + depth (87.96): no use there.
  - The cone of a drill point as a cut: the hole's circle, `from` the point where the bore
    ends, `distance: "dia / 2 / tan(tip / 2)"`, `taper: "-tip / 2"` (37.6991 + 5.0338 as the
    formulas give; the same with the sketch normal either way and the cut in either
    direction). Expressions with `tan()` and parameters are taken in both fields. A `from`
    point on the bore's flat end is saved with that face's name.
    Cut where the body has exactly that cone already, it takes the cone's volume away once
    more (5397.373 to 5394.856 mm³, one cone of 2.517; 0.72.1) and says nothing.
- `solid.hole` refuses Inventor's rounded minor diameter as a tap drill (M4x0.7, M6x1); a
  `position` on no face is refused.
- `solid.hole` at several points of a sketch on a face drills that face's body alone (warning "2
  of 4 holes remove no material", `participants: [body]`); a document's hole without `targets`
  and `participants` drills every body under the points, as `targets: ["*"]` does. A `single`
  hole and a cut reach every body either way.
- A join whose sketch lies on a face joins that face's body only (the default `targets`): a
  second body the piece touches or ends on flush stays separate (`Lift Pillar.ipt`).
  `targets: ["*"]` names every body (documented for `solid.hole` only; `solid.extrude`,
  `solid.revolve`, `solid.sweep` take it and save it): the same bodies as a document feature
  without `targets`; `[]` and `touching: one_body` change nothing, `"all"` is an unknown body.
  The script writes it (MAPPING *Extrude*).
- A join that touches nothing gives one body with two pieces; the check takes that as equal to
  the stored solid's two bodies (MAPPING "One body in several pieces").
- A document extrude's `extent`: `direction` `positive`, `negative` or `symmetric`;
  `convention` `total_distance` (symmetric: the whole length) or `legacy_per_side` (each
  side's); `through_all: true` with `distance: "0"`; for a join also `through_all_to_corner: true`
  (without it the join ends elsewhere, and nothing says so: 14 of 15 on a box, at any slant; a cut, a new body
  and an intersect are the same with and without it, 48 cuts on such boxes); `start_offset` moves the start along the
  sketch's normal whatever the direction, and a symmetric extent is centred on the moved plane.
  A second side: `distance2`, or `through_all2: true` with `distance2: "0"`; without that
  length the document's second side through all is left out and nothing says so.
- A join that starts at a `start_offset` and only meets its body face to face there leaves two
  bodies where Fusion has one (design 37 of the Fusion corpus's `be3fb4177f31d1bea2e2`: a
  flange 7.5 mm above its sketch, on the hub's top); the self-check refuses it by the body count.
- **Fillets.**
  - The Inventor script writes a fillet with several radius sets as one command per set, built
    one after the other, where Inventor solves them together.
  - **A radius for each edge** (0.72.1): `edge_radii`, a list of expressions in the order of
    `edges` and as long, one feature. `radius` is needed all the same, `tangent_chain` has to be false,
    `type` constant, `fit` exact, `corner` rolling, `turn` mitre or auto, no `setbacks`. A chamfer
    has no such key.
  - The points a warning lists ("N edges that the picked edges run on into smoothly are still
    sharp because tangent_chain: false: (x, y, z); (x, y, z)") are parted by "; ", as the warnings
    of an answer are when joined.
  - A fillet larger than the neighbouring faces allow can be refused ("the fillet is larger
    than the faces beside its edges allow ...: the ball is as wide as a face it rolls on, so
    its centre stays put and the round cannot end at the edge's end", an edge of
    `00_Aluminiumrail_nutslider_block.ipt` `Fillet1` asked for alone). `bar.ipt` `Fillet2`
    (twelve edges, 15 mm), refused in part by a command script up to 0.61, builds on 0.62.0
    as the file has it.
  - A new `solid.fillet` without `turn` is `turn: "auto"` (the command list still says mitre); a
    document's fillet without `turn` is built mitred. The script writes `turn: "mitre"` (MAPPING
    "Fillet").
  - A fillet of both edges of a flat face with the radius that
    touches the sides too is a full round: accepted as one fillet and as two, one cylinder, the face gone
    (own bars, volumes as calculated: sides at right angles, 135° both, one of each). The flat
    end of a wall between two cylinders of one axis takes it as well (two half rings).
  - **The other kinds of a fillet** stand in a document's `style`, beside `radius`: `{"type":
    "chord"}`, `{"type": "two_distance", "distance2": ...}`, `{"type": "curvature"}`, `{"type":
    "variable", "radius2", "start", "mid", "smooth"}`, `{"type": "spline", "radii", "knots",
    "start"}`; `type` beside the feature's own is refused. **A key it does not know is ignored
    without a word** (`rho`, `weight`, `tangency_weight`, `tension`, `conic`: the same volume).
    There is no tangency weight: on an edge of 90°, 10 mm, `constant`, `curvature` and `two_distance`
    10/10 all take off 0.2146018 · R², the circle's (the same on 0.72.1).
  - `type: full_round` (0.72.1) takes three flat faces in order, the outer two parallel; no
    cylinder and no slanted side. It has no radius of its own and is saved with its three `faces`.
  - `between_faces` and `faces` of `solid.fillet` (0.72.1) only choose edges: the ones two adjacent
    faces share, saved as `edges` with `tangent_chain: false`, or the border of each face, saved as
    `faces`. They build and refuse what the edges do (docs/fusion/REFUSALS.md "Asked for by its faces").
  - A `variable` fillet of all edges of a closed tangent loop fails. The straight edges of a slot's outline
    first (constant, `tangent_chain: false`) and then one `variable` fillet for each arc
    builds; the arcs first and then the lines fails (`trim_leaks`).
  - "no edge at …" on a fillet was in every case looked at a body that already differed (a
    degraded extent, a lost or refused feature), not a wrong pick.
  - A fillet can leave an empty body and report no error (`VE-151 LegPatchPlate.ipt` `Fillet1`,
    volume 0). Only the check against the stored solid shows it.
  - **`overflow`** (0.62.0) says what a round wider than a face beside its edge does:
    `keep_edges` ends it on that face's far edge (the same radius, the round moved to pass
    through the edge), `roll_past` takes the face away and rolls on, as every fillet did
    before. A new `solid.fillet` without the word is `keep_edges`; a design document's fillet
    without it is `roll_past`, whatever format the document names, and is saved so. Own plate
    of 20 x 2 x 20 mm, one long edge rounded with 5 mm: 751.8238 mm³ kept, 711.8238 rolled
    past. It "applies to a lone constant round": a fillet of several edges builds the same
    body with either word (measured: sets of 2, 4, 6, 8 and 12 edges).
  - A fillet whose radius is larger than the face it rolls onto: Inventor ends the round at the
    far edge of the face. SolidCraft does so with `overflow: "keep_edges"` for a fillet of one
    edge (`tampa 2.ipt`, `platform.ipt`: the stored solid exactly) and carries the face on
    for one of several (`Hinge-Kikplate.ipt` `Fillet3`, two edges). No error. One
    fillet for each edge gives the file's body there and is kept (MAPPING.md "A fillet that
    builds another body"); it leaves `Bed Slider.ipt` as it was and is refused on
    `00_Aluminiumrail_nutslider_block.ipt` and `LS Pillow Bearing Block.ipt` (the edges of a
    set meet).
  - A fillet can fail on the body the file really had where it worked on a body with rounds
    missing (`Engine Sleve Rear.ipt` `Fillet3`, "failure to calculate intersection of fillet
    surface with side face").
  - SolidCraft's body check refuses some fillets that build right with `--validation off`
    (`Controlador-sonido.ipt` `Empalme2`, "SmBSplineCurve::Test #11 Bad SpeedPt"; own repro: a
    0.4 mm wall between two quadratic splines, r 0.5 where a boss meets it; report draft not
    sent).
- A mirror of holes loses copies, without a remark, when another component has a body where the
  copies land: each copy looks for its entry face among the bodies of all components, so of two
  components that face each other the one built second loses them (`Storage Bin.f3d`, three files:
  `Mirror1` of `Front` and `Back`; each component alone is exact, 32139.9088 and 74221.8891 mm³).
  `measure_from`, `participants`, `targets` or the order change only which ones are lost. Not
  reported to SolidCraft. The copies written as holes of their own would be exact, but
  the design has a mirror there.
- **A pattern of many joined copies can be refused after minutes** ("SMLib export: shell arrays",
  `resolution_test_plate_increasing_feature_size v6.f3d`: three patterns of ten extrudes, 19, 37
  and 74 instances). The refusal is not to be known from the file: the last pattern alone builds
  all 74 in 41 s, and all three build with 3 instances each. The design is the exact solid then.
- A fillet or chamfer edge point where edges of two bodies lie: the command refuses ("... lies
  on edges of 2 bodies, Body1 and Body2: name the one to chamfer with `body`"), a document
  feature takes the first body without a remark (`6807-outer.ipt` `Chamfer2`).
- A fillet's edge point is looked up among the bodies of every component, each in its own
  space, not in the feature's component: in a design of several components a solid imported
  before takes the pick of another component's fillet when its edge is nearer
  (`RCM_f360_archive.f3z`: `Fillet1` of `Motor Mounts v1` rounded `2 pole terminal block v7
  (1)`, 169.87 → 160.18 mm³, and left its own body at 17619.60 for 17608.01 mm³; no error).
  The same between two histories, for a chamfer (`EnderWire-Open-Initial.f3z`: `5x30 Pin v0`
  on `Thermal Pad`, both at the origin). In other components of that design SolidCraft
  refuses instead ("[x, y, z] lies on edges of 2 bodies, Body36 and Body44: `Body36` is
  blended; name the one to blend with `body`"). A `body` key on the document's fillet
  with the body's name does it: `Advance Design 1 v1.f3d` with the histories of `Base` and
  `Roller`, `"body": "Body2"` on `Roller`'s `Fillet1`: no remark, both bodies as stored.
  The importer writes it (MAPPING.md "Fillet"). An `offset_face` takes `body` too and a
  `thread` `target_bodies` (two cylinders in one place: without it the offset meets the
  first built, with it the named one). A name must be the only one of its kind: of
  two bodies made as `Body 3` the second is called `Body1`, and a feature that names it says
  "none of the selected edges exist any more"; a name no body has: "unknown body".
  The histories are written in front of the import features, and the design as handed
  over is the one checked (MAPPING.md "History").
- A fillet SolidCraft rebuilds can have the stored volume to 1e-9 and another area: 3.0e-6
  relative on `wheel_aligment_arm_left_20mm_offset.f3d` (48 faces stored, 50 built), 2.5e-6
  on `Shorty SuperPinda Mount v1` of `RCM_f360_archive.f3z`. A check of a design that holds
  histories compares such a body by `check_assembly.history_limits`, not as the stored solid.
- **Chamfers at a corner.** Where three chamfered edges meet SolidCraft lets the three planes
  meet in a point; Inventor adds a corner face and removes d³ / 12 more at a right corner
  (`kloc.ipt`: -40.25 against -40.333 mm³), and Fusion does the same. Repro:
  `differs-nothing-lost/chamfer-three-edges-at-a-corner.json`. **`corner: "chamfer"` cuts that
  face** (0.72.1; `mitre` is the default; for equal distances only; it stands in the command's
  schema, not in its parameter text, and in a design document as the feature's key `corner`):
  own box of 20 mm, three edges at 2 mm, 7886.0 mm³ without and 7885.3333 with it, d³ / 12
  less. The history of `Soft Jaw.f3d` with it on its Chamfer1 gives the stored solid: 182647.39936 mm³ and
  27722.47129 mm² both, where the default gives 182647.48676 and 27722.87311. With fewer than three edges
  it changes nothing. With `distance2` (an equal one too) or `angle` it builds the mitre and only warns. In a
  design document any other value (`Chamfer`, `blend`) keeps the whole document from opening. The
  Fusion importer writes it (`docs/fusion/MAPPING.md` "The corner of three chamfers"), Inventor's not yet.
- **Patterns can leave copies out** since 0.62.0: `solid.pattern.circular {skip: [k]}`, k from 1,
  the original. Saved, a circular pattern holds `"skip": [[[0, k - 1, 0]], ...]` and, for
  bodies, an empty `body_names` entry for each copy left out. It turns in the positive sense about
  `axis`; `features` took extrudes, holes, fillets and chamfers when tried, not sketches; the command
  refuses mirrors and patterns, a document may hold them (below). `solid.pattern.rectangular {skip}` numbers the second direction first and saves
  `[[[0, i, j]], ...]`. Both systems' patterns use both.
  A pattern in a document repeats `offset_face` and `thread` too, with their cut or alone
  behind the cut's own pattern; a copy with no hole there ends it ("no face at [x, y, z]").
- **`mirror` with `features`** (as `solid.mirror {features}` is saved: `bodies` empty, no
  `combine`, no `body_names`) replays each step about the plane: a cut cuts, a join joins, a
  new body is one more body. It took extrudes, revolves, holes, fillets, chamfers, a cylinder
  and another mirror (Fusion's `Cardan Joint v1.f3d` `Yoke`, `Advance Design 1 v1.f3d` `Base`,
  both equal to their stored solids), and, as `features` of a rectangular pattern too, on designs
  of our own with the volumes worked out by hand: a sweep, a pipe, a rib, a draft, an
  offset face and a Combine (alone, or with the feature that made its tool: a joined tool is
  joined again, a cutting tool made again cuts nothing and stays as one spare body for each
  copy). **A mirror or pattern inside another** stands for its
  copies alone, not their source: six designs of a plate with holes, mirrors and patterns in
  each other, gave the volume and centre of mass worked out by hand. A document may hold it;
  the commands `solid.mirror` and `solid.pattern.*` refuse one in `features`. When the source
  is not listed beside it the feature carries the warning "copies only the copies `P` made,
  not `F` itself: add `F` to repeat it too", and stands.
  A mirror of holes can fail for a body of another component built before it: "Mirror1 ...
  SMLib's check refuses the result ... Face Near missing Seam" (`Bracket` of Fusion's
  `Roof+Mounted+Solar+Panel+Array+IND.f3d` behind `Front Rail`'s extrude; with `Bracket`
  first, or `Front Rail` imported behind it, it builds).
- **`mirror` with `bodies` and `combine: true`** joins a copy to the body it touches; a copy that
  touches none becomes a body of its own (`B (2)`), no refusal. `body_names` beside it names
  those alone, in their order.
- `solid.chamfer` with one distance does not always build Inventor's cut: where the file's cut
  measures 0.12695 and 0.127 mm along its faces for a 0.127 mm chamfer (`screw.ipt`), the body
  differs (volume -0.02 %); the importer keeps the loss "the cut in the file's body ... is not
  what its parameters give". At an edge between a flat face and a cylinder that are not square
  (108.4°, Fusion's `spool_holder.f3d`) one distance d cuts d / tan(θ / 2) off either face, θ the angle
  inside the body, also with `distance2` equal to it; Fusion cuts d. Between two flat
  faces at 85° both cut d.
- **SolidCraft's chamfer** with two distances or a distance and an angle (`solid.chamfer` takes
  `edges`, `distance`, `distance2` | `angle`, `flip`, `tangent_chain`, `body`; the saved design
  keeps nothing more): no parameter names the first face. Measured on boxes, cylinders and holes:
  - The first face is the one whose outward normal has the larger z at **the middle of
    SolidCraft's own edge** (a tilted cylinder's end face is first up to 28°, the wall from 30°;
    the crossing computes to 29.9°). Where the edge is picked makes no difference.
  - No tolerance: a box turned by 1e-8° (z differs by 2e-10) is decided by that difference.
  - Equal z (two upright faces): the same face is first with and without `flip`; the other is
    asked for with the two sizes swapped. It is the face whose boundary (seen from outside, the
    face on its left) runs against SolidCraft's own edge, from `start` to `end` as `model.edges`
    lists it: all upright edges of extrudes on XY, XZ and YZ both ways, of bent sweeps and of a
    joined box (0.72.1). Mostly the edge runs up and the face's boundary down; the upright edges at
    the end cap of a level extrude or sweep run round the cap, so one of the two runs down. `distance` takes an expression such as `2 mm * tan(60 deg)`.
  - Equal z at a level edge (a box turned by 45° about a level axis; 0.72.1): `flip` does change the
    face, but which one is first follows no direction: turned further about z by 0, 30, 90 to 270
    and 330° it is one face of the ridge up to 270° and the other at 330°, at the upper and at the
    lower edge alike. Likely the last digits of the two z decide; both ways have to be tried.
  - The round edges of a profile revolved about a level axis: the edge starts where the profile
    was drawn, so on XZ and YZ the point across the axis decides (profile above the axis: the end
    face is first; below: the wall). Drawn on XY both normals are level there and rounding
    decides: always the wall on plain shafts, now and then the end face on stepped ones.
  - Between flat faces `distance` and `distance2` are laid along the two faces at any angle
    between them (prisms of 60, 85, 120 and 140°, 0.72.1); `angle` is the true angle between the
    chamfer and the first face.
  - `model.faces` gives the cut exactly: `plane_normal` and `point`, or `cone` with `apex`,
    `axis` and `half_angle_deg`.
  - A closed round edge starts at the seam of its cylinder, so its middle lies across the axis
    from the seam. An extruded sketch circle starts on the sketch's x direction from its centre
    (XY and XZ have x = X, YZ has x = Y; free planes their `x_dir`). `solid.cylinder` and the
    wall of `solid.hole` with a level axis: the seam's direction from the axis has z = +0.575
    whatever the axis, +0.941 for the bore below a counterbore. A hole with a drill point or a
    countersink has z = +1 or -1 by direction. For axes that are not level the seam was not
    worked out (it is not one rule).
  - `tangent_chain` is true by default: a picked edge takes its smooth neighbours with it. The
    importer gives every edge of the feature and does not set it.
- `solid.shell`: `faces` must be given, `[]` makes a closed hollow; a point off every face is
  refused ("no face at"). `outside` grows the body by the thickness and leaves the planes of the
  removed faces where they are. With several bodies a shell without faces needs the body named.
  `both` puts half the thickness on each side (a box and 1 mm: 0.5 mm out). `tangent_chain`
  is false by default here: true opens the smooth neighbours of a picked face too. A second
  shell as thick as the wall an earlier one left takes that wall away. The points of `faces`
  are looked for on the bodies of every component, unless `body` names the one.
- A shell can answer "rebuild ok" and leave a wrong body; only the comparison with the stored
  solid shows it. Other shells Inventor built are refused: "the offset is refused: ...
  step_gaps", "relating the operands' entities failed", "the walls would meet along a line",
  "an edge of its offset closes to nothing".
- `solid.sweep` sweeps the whole path wherever the profile stands on it, but the first curve in
  `path` has to be the one at the profile's end: with the profile at the last end it builds a wrong cut
  without a word (`z_tensioner_bracket_a_x2.f3d` Sweep1); a profile beside the path keeps its offset. Where the path leaves the
  profile's plane at a slant it builds another body than Inventor (`Chip block.ipt`), so the
  importer carries such a sweep over on a straight path only. It refuses ("SMLib sweep: SMLib
  failed (status 1001)") a profile at a corner of its path with one leg in the profile's plane
  (`Frame TP-150.ipt`). It has no parameter for a part of a path, and `path_body` with
  `path_edges` takes whole edges: a part of an edge is swept along a curve drawn for it in a
  sketch, which gives exactly the body Fusion stores (`6-12 Example File.f3d`, an arc with
  the profile in its middle).
- `solid.loft` (0.72.1): 2 to 50 sections: sketch profiles (`{sketch, profiles}`), a face (`{face:
  [x, y, z], body}`) or, at an end, a point (`{sketch, point, tip}`). No closed loop. Beside them:
  - `rails`, 1 to 16, each `{sketch, curves}` from the first section to the last; not with
    holes. `rail_fit` `scale` or `stretch` acts with one or two; with three or more every
    section is warped through them all.
  - `centerline`: lines and tangent arcs only, not with rails, a tip or holes.
  - `connectors`, up to 64: mapped points; not with holes, a tip, a centre line or a section that is
    a face. A command takes a list of lists; a document `[{"points": [{"curve": "l1", "at": 0.5},
    ...]}, ...]`, one point per section. `at` is the share of the curve: a line from its first
    point, a circle from its x axis and an arc counter-clockwise, also an arc that is `reversed`.
  - `continuity: [first, last]`, `g0` to `g3`, `g1` square to the section's plane; only `g0` beside
    rails, a tip, a centre line or connectors.
  - `leave: [null | {angle, strength}, ...]`, angle to ±85, strength 0 to 3, measured from the loft
    without it: angle 0 is the straight line to the other section and changes nothing at any strength. Between
    two circles (0.72.1) the wall is the cubic whose derivative at such an end is that line,
    turned by the angle (positive outwards) and times the strength, and at the other end the
    line itself (volumes equal to seven digits); a document needs both fields; not with rails, a tip, a centre line or a
    `continuity` other than `g0`.
  - `measured_spacing: true` is on every loft the command makes and absent in ours: no effect
    with two sections, another surface through three or more, not Fusion's either.
  - In a document a point section needs `profiles` too: `{"sketch": id, "profiles": {"type":
    "all"}, "point": "p1"}`.
  - `profiles: [{point}]` takes exactly the region the point is in; two points in regions that
    share an edge give one outline, a ring and its disc the filled outline; `"all"` and indices
    work. `[{curves: [ids]}]` is refused when another curve cuts the region. A wrong count is
    refused ("2 profile points are given, but Sketch12 has 1 profiles").
  - Two sections give a ruled surface (circle to circle the cone, n lines to n lines planes).
    Paired pieces are joined by the curves' own parameters: a line to a quarter circle rules by
    the arc's rational parameter, not by the angle (Inventor's way). Sections of different piece
    counts are paired somehow; not worked out. Three sections and more: one smooth face along the
    loft, which is not the surface Fusion builds through the same sections (1.2 % and 1.7 % more
    volume on `2-14 Sample File v1.f3d` and `butane torch v2.f3z`).
  - A region with a hole is lofted with its hole, and sections of different numbers of holes
    are refused ("every loft section must have the same number of holes"). Fusion lofts the
    outline and fills the hole (`Casing.f3z`): a point in the ring and one in the disc give that.
  - `operation` `new` (with `body_name`), `join`, `cut`, `intersect` as for an extrude.
  - Document feature: `{"type": "loft", "sections": [{"sketch": id, "profiles": {"type":
    "points", "points": [[x, y]]}}], "operation": "new_body", "body_names"}`; a script's picks
    are saved as `{"type": "curves", "loops": [[ids]]}`.
  - It refuses ("SMLib loft: SMLib failed (status 1001)") two rectangles whose planes stand at a
    right angle (`holder1.ipt`).
- Closed surface results (a full Surface Revolve, closed Surface Sweep, Loft, ...) stay surface
  bodies ("Stitch it into a solid first"); the importer writes none of these commands.
- A fillet or chamfer along an edge whose face narrows to a point at the edge's end (another
  edge of that face meets it there tangentially, or the face ends there) is refused as "larger
  than the faces beside its edges allow" at the radius Fusion built it with; no way of naming
  the edges changes it. `handle_a_x2.f3d` (Voron-Parametric) Fillet2, `2 mm`, the radius of
  the stored solid's fillet face: its four points resolve to the four edges (`model.edges`
  before it: 0, 0.001, 0.0001 and 0.2 mm from their middles); the same refusal with
  SolidCraft's own middles, `tangent_chain` off, each edge alone and `1 mm`; at `0.5 mm` "a
  face beside its edge narrows to a point at (-5.836, -3.000, 0.000) ... no fillet of any
  size fits there" (the plane ends there in an arc of radius 1 tangent to the edge).
  `single chanel end bit (spring).f3d` (liangy10__APP2) Chamfer1, `2.00 mm`, on a circular
  edge our point names at its middle: built up to 1.113 mm only.
- **A refused fillet or chamfer can take minutes**: SolidCraft tries smaller sizes (up to 22)
  before it says "larger than the faces beside its edges allow", and no option turns that off.
  `EnderWire-Open-Initial.f3z` on 0.68.0 with an empty data folder, 991 s: `LED Carrier`
  Chamfer2 188 of its history's 207 s (eight edges; one alone 83 s, `tangent_chain` off the
  same), the histories of `Pivot Arm` (Chamfer1, 71 edges) 52 s and of `Mount` (Chamfer2, 66
  edges) 38 s, all refused. The three have three reasons (a face that narrows to a point; none of 22 sizes
  builds; at most 0.2 mm fits), so no one rule from the geometry foresees them. The rest of the
  time is 803 bodies measured alone (261 s) and the design opened with its 77 histories,
  among themselves 95 s and whole 66 s.
- **A join leaves faces on one cylinder apart** (it merges faces on one plane): two ring
  sectors joined keep two faces on each wall (`faces` 8, `kernel.faces` 10), with a
  tangent edge between them. A chamfer of two edges that meet at such a step is refused
  where the same solid from one extrude and a cut builds it, and a chamfer's tangent chain
  runs down the seam; a concave edge between two convex ones at a step on a cylinder is
  refused either way, between planes it builds (`docs/fusion/REFUSALS.md` case 5).
- **`delete_face`** (command `face.delete`: `faces`, `body`, `heal` and `grow`, both true
  when left out; the document's feature `{"type": "delete_face", "faces": [points], "grow":
  true, "body", "component"}`). Measured on a box 40 × 30 × 10 mm, 12 000 mm³ again each
  time: a fillet's face, a chamfer's face, the wall of a through hole; the wall of a blind
  hole or of a boss alone, where `grow` takes the floor or the top with it (`grow: false`:
  "face 6 would lose its boundary"). One side of the box: "the gap left by face 4 cannot
  close: no neighbouring plane extends across it". It refuses, it never gives another
  solid.
  - **A point up to 2 mm beside a face takes the nearest face without an error**; 3.9 mm
    beside: "no face of Body1 at [45, 35, 5]". A point must lie on its face; only the
    comparison with the stored solid catches one that does not.
  - **It can take minutes before it refuses**: a plane among spline faces on an imported body
    of 482 faces, 384 of them splines, 430 s ("ends in face 162, the corner of a round made
    after it"). The importer does not write that one (`docs/fusion/MAPPING.md` "DeleteFace", "A
    plane among curved faces").
  - **A second open takes 1 s**: SolidCraft keeps opened designs in its data folder
    (`solidcraft/imports/opened-designs`), so a time is measured with an empty `XDG_DATA_HOME`.
  - Without `body` it takes the body its first point lies on, and wants every face on that
    body: points on two bodies in one feature are "no face of A at [...]". One feature for
    each body.
  - It needs planes beside a gap to close it (it extends a spline face to them, 2 to 4 s on a
    plate), and takes a round only with its whole tangent chain: a plane among cylinders or
    spline faces, a countersink's cone over its hole and a
    cylinder beside a cone are refused, each with a message that names the two faces
    (`docs/fusion/MAPPING.md` "DeleteFace": 13 of 26 Fusion components checked).
- **`draft`** (command `solid.draft`: `faces`, `angle`, `neutral`, `pull`, `body`; the
  document's feature `{"type": "draft", "faces": [points], "angle": "expr", "neutral":
  {"type": "custom", "plane": {"origin", "x_dir", "y_dir"}}, "pull": [x, y, z], "body",
  "component"}`). Measured on a box's walls and on a boss and a hole of radius 5 in it,
  each volume as calculated:
  - A positive angle turns a face's outward normal toward `+pull` about the line the face
    meets the neutral plane in, also where that line lies beside the face (a plane above
    it). The pull left out is the neutral plane's normal. A cylinder along the pull becomes
    a cone that keeps its radius in the plane: a boss narrows along the pull, a hole widens.
  - **The pull has to lie along every drafted plane**: "a drafted plane is not parallel to
    the pull" for a face that leans, also for one a draft before made lean. With the pull
    laid into the face (the neutral normal less its part along the face's normal) it turns
    by the angle as it should, 10° and 10° more.
  - Refused: a cylinder or cone across the pull ("a drafted cone or cylinder's axis is not
    along the pull"), a cone that would reach its tip ("a drafted cone would close within
    the face"), and a fillet's face picked alone ("SMLib draft: operation: the offset is
    refused at face 1: a gap in its offset's loops cannot be bridged within tolerance");
    a wall beside the fillet alone, and wall, fillet and wall together, build. There is no
    tangent chain: each face is picked.
- **A thin extrude** (`thin: {curves, thickness, side, whole_curves}`): `side` `inside` and
  `outside` follow the chain's shape (inside a closed loop, the inner side of a bend), not
  only the direction it is drawn in; without `side` half the wall lies on each side; corners
  are mitred.
- **`surface.thicken`** (`bodies`: whole surface bodies; `thickness`: negative is against
  the face's normal; `symmetric`; `operation`): measured against nine Thickens of Fusion
  (`docs/fusion/FORMAT.md` "Thicken").
  - `symmetric: true` fails on a spline face that each side alone builds ("SMLib export:
    ApproximateSurface ... above the tolerance 2.5e-6", for the thickness and for twice
    it): one thicken to each side, the second with `operation: join`, gives the body, with
    the faces of the seam. It builds on SolidCraft's own loft of `Design 16 v1.f3d`.
  - Refused: a wall thicker than the face curves ("the wall is thicker than the face curves
    at ..., so the face's offset would fold there; on that side the wall must be thinner
    than 0.6 mm"), and "SMLib thicken: operation: SMLib's result is not a closed solid"
    (one large face of `FlangeCutter.f3z`).
  - A spline face's offset is an approximation: the volume is within 0.13 % of Fusion's,
    whose own is one too; planes and cylinders agree to 2e-7.
- **The front of a `surface_extrude`** is the curve's direction × the sketch's normal, the same
  for `positive`, `negative` and `symmetric`; of a `surface_revolve` the same where it crosses the
  sketch's plane, whatever the angle's sign, the axis's direction, `symmetric` or `angle2`; an arc counts counter-clockwise even when it is
  `reversed`; of a run the first curve in `curves` says it for all. A taper on an open curve fails.
- **`surface_loft`'s `rails`** must run from the first section to the last. Rails of a line, a
  spline and a line each give a face whose fillets fail ("Fillet Surface Computation Failure"),
  where one spline for each rail gives one they build on.
- **A full round by two fillets** (R 35 mm on both corners of an end 70 mm wide, `Design 16
  v1.f3d`) is refused: "one blend runs inside the band another takes off a face they share". At
  34.999 mm it builds; an edge alone builds at 35.
- An `emboss` in a document wants `face_names` with SolidCraft's exact name of the face
  (`F11:side`, `F51:bottom#[...]`, as `model.faces` gives it after the features before it). A
  point alone fails: "selected emboss face has no persistent identity"; another name: "no
  longer exists as it was picked; reselect it". An extrude from a face takes the point.
- **An `emboss` without `face` is a flat one, without a word**: always in a document, and by
  the command when it finds no round wall the sketch touches (`472-7320`). With `face` it
  wraps, on the side of the cylinder that `face.at` is on: a point a quarter turn away put the
  letters on the opposite side (`472-7320`, same volume, centre of mass mirrored). Give the
  point where the sketch's plane touches the wall.
- **`sheet.recognize` drops a fillet along a plate's edge without a word** (0.72.1).
  `472-3413.ipt`, a 3.2 mm plate: 16708.75 mm³ and 11677.77 mm² before it, 17402.90 and 12125.69
  after it (+4.2 %), no error. The fold after it gives the same solid with and without the fillet's
  step. The self-check finds it and the part keeps its exact solid.
- **An `emboss` round a cylinder is right only from a sketch plane that touches the wall**: then
  sketch x is the arc length at the wall and the sides stand square to it. From a plane 18 or
  48 mm off a wall of 50 mm the sides are not square and a profile of 10 mm covers 10.017 mm at
  the wall and 9.10 at 55 mm (measured as arc at 50 mm).
- **The seam of an extruded circle lies at the +x of its sketch**, and `solid.emboss` refuses a
  profile across it ("profile crosses an edge of the cylindrical face (a cut's, a seam's or an
  endcap's)"). An `emboss` cannot be patterned or mirrored either.

### Bodies

- **Bodies by name.** `body_name` on `solid.extrude`, `solid.revolve`, `solid.sweep`,
  `solid.box` names the body a `new` operation makes (saved as `"body_names": [name]`); a new
  body in two pieces becomes `NAME` and `NAME (2)` (also a `new` extrude whose regions meet at
  points only; the file keeps one). A `combine` cut that parts its target keeps `NAME` for one
  piece (the one of larger volume) and calls the other `NAME (1)`; `solid.remove` finds both
  by name, and a number is free again after it (a next cut makes `NAME (1)` anew). `body_names` on a cut
  by `combine`, `extrude` or `revolve` names the other pieces, of two parted targets in the targets'
  order. A saved design
  says which piece kept the name: `name_kept_by: [[id of the feature that made the body,
  "F9:side:a2"]]` on the cut, a face of that piece. A document without that field can have the
  names the other way round (`Foam next to elevator.ipt` `Extrusion7`): they follow the kernel's order, not
  the size, and `name_kept_by` moves the name only by a face of the cut itself. `targets: [names]` on a join, cut or hole (saved as
  `"participants"`) limits it to those bodies; a name that does not exist is refused. A join of
  two named bodies keeps the first one's name, in a document's `participants` too; a document's
  join without `participants` keeps the name of the first body the earlier feature made (its
  first `body_names`). The `body_names` of a `new` extrude of several regions go to the
  bodies in the order of its profile's points, not by where the regions lie; a body of
  several touching regions has the place of the first point in it (points in the bodies B A B
  A: the first name is B's). A join with `targets: [NAME]` whose piece does
  not touch `NAME` makes a body of its own, `NAME (1)` (warning "the joined piece doesn't touch
  ..."); in a document's `participants` (0.68.0) that piece becomes a second lump of the first
  body, whether it touches an unnamed body or not; `run` says nothing, the feature carries the
  warning, and a later join that fills the gap makes it whole (the importer's check compares the
  bodies all the same). A document's join of several
  `participants` with a region at each keeps them apart, in any order of the names; a cut that
  parts `NAME` and a join that fills the gap, named or not, leave one body `NAME`.
  `solid.mirror` of a `new` step with a join limited by `targets` gives the copy as a body
  of its own; with `targets: ["*"]` the copies join.
- **A join while no body exists makes the body** (an extrude; `body_name` names it as on a
  `new`), saved as `"operation": "join"`. `solid.mirror {features}` and the patterns replay a
  `new` step as a new body for each copy, also where the copy shares a face with the original
  (two bodies, volume equal, area more by the shared faces); the copies of such a first `join`
  join the body. `touching` and `participants` on the mirror change nothing for a `new` step.
- **The name of a body that is brought in.** `file.insert_step` names the body after the STEP
  product (the importer writes the feature's name there); a document's `import` feature names it
  `Body1` unless it holds `"body_names": [name]`. The first unnamed body is `Body1` in both
  routes. `body.rename` is no timeline feature: it rewrites the name in the features that made
  the body.
- **Moving a body in a history** (`solid.move`). Document: `{"type": "move", "name",
  "bodies": [names], "origin": ["0 mm", ...], "rotate_axis": [x, y, z], "angle": "1.57 rad",
  "translate": ["5 mm", "0 mm", "7 mm"]}`: the rotation about the axis through `origin`
  (may be left out), then the translation. The lengths and the angle must be texts with a
  unit (a number: "expected a string"); a `matrix` key is refused ("missing field
  `translate`"); angle 0 with a zero translation builds.
- A `.sc` zip whose import feature holds the STEP text is refused ("ambiguous embedded STEP
  and blob"); a plain document JSON beside its STEP files opens.
- **Splitting and removing bodies.**
  - `solid.split_body {body, plane: {origin, normal} | "XY" | work plane name, name,
    body_name?}`: `body` is required. **The largest piece keeps the name**, whichever way the
    normal points (0.80.0; pieces of equal size: the one on the normal's side), unless
    `keep_name_at` picks one. A split in a written document, which has no `name_kept_by`,
    leaves the name on the side the normal points to, as the command did up to 0.72.1
    (`bar`, cut at x = 100 and x = 400 with both normals; `Aluminum 3x1x10 C.ipt`). The other
    piece is `body_name`, by default `NAME (1)` (a second split: `NAME (1)'`). Each
    lump is a body of its own (0.62.0: the U of a box cut across both legs gives three), named by
    `body_names`; when the side that keeps the name has two lumps, one keeps it. `keep_name_at` (a point in one
    piece) chooses the piece that keeps the name. The answer has `created_bodies`, `changed_bodies`,
    `removed_bodies`. A plane that misses or only touches: "the tool does not split the body". A
    body SolidCraft's own check fails cannot be split.
  - Its `sketch` takes the feature's number and refuses the name ("must be a sketch feature id").
    The numbers of a script can be counted (289 saved designs, 2,574 sketches, none off):
    `component.create` takes 2, `file.insert_step` 3, `sketch.create` and each `solid.*`,
    `construct.*`, `face.*`, `edge.*` and `sheet.*` (not `sheet.manage_rules`) 1, all else 0.
  - A whole surface body as the tool (0.72.1): `tool_body_features: [the step that made it]`
    with `tool_sheet: "body"` and `keep_name_at`; `tool_bodies` (names) alone is refused ("needs
    a face `tool` or `tool_body_features`"). An open surface from `file.insert_step` cuts. A
    design document has the same words, the step by its id, and `plane` the origin plane XY.
  - Other tools of a split (0.68.0): `trim_planes` (several planes at once); `sketch` (the sketch
    feature's id) with `line` and `curves`, swept along the sketch's normal through the body;
    `tool: {body, point}` (a face; not tried). One body per split always.
  - Several planes: the name stays with the cell on the normals' side of all of them, the other
    cells follow in the order of the signs, that side first, the first plane the most
    significant (++, +−, −+, −−).
  - Curves must join end to end into one run ("the sketch curves must join end to end into one
    chain"); open ends go on along their tangents (`extend`: false refuses a short one). **The
    name stays to the right of the curve given as `line`**, in its own direction, whatever the
    order and the directions of the others; a circle or an arc counts counterclockwise
    however it is stored, so the outside keeps the name. The lumps on the name's side come
    before those of the other in `body_names`.
  - `keep_name_at` outside every piece is refused ("choose a point on the piece that should keep
    the name"). Without a point the names are exchanged by calling the body by the other name
    from its maker on.
  - `solid.remove {bodies: [names], name}` takes bodies out from there on. The importer's trim
    is a split and a remove. Split Body has a trim of its own since 0.80.0 (`trim_planes`, the
    planes in order, and `trim_piece {sides: [true for the positive side], at?}`, the one
    piece to keep): not tried.
  - Document: `{"type": "split", "name", "body", "body_names": ["piece"], "plane": {"type":
    "custom", "plane": {origin, x_dir, y_dir}}}` (normal x_dir × y_dir) and `{"type": "remove",
    "name", "bodies"}`. Several planes: `"plane": {"type": "origin", "name": "XY"}` (not looked
    at) with `"plane_trim": {"planes": [custom planes]}`. Curves: the same `plane` with
    `"sketch": id, "line": "l1", "curves": ["l2"], "whole_curves": true`. A split that misses fails the remove after it ("unknown body `X`").
  - A refused feature counts as lost, so a split that the file shows to have cut nothing off must
    not be written (MAPPING.md "Split").
- `file.insert_step` takes a path, not the STEP text, and puts the body into a new component
  named after `name`. A later join does not reach a body in a component (it makes a second
  body), a cut does. `component.move_features {features: [name], component: "root"}` then
  `component.delete {component: name}` give what a document's `import` feature gives.
- A document's `import` feature carries the text in `step`; `file` is only a label.
- Some bodies of imported files are refused as STEP ("no bodies", "knot multiplicity") although
  the final solid of the same part is read; the import is then left out (`feature-refused`).
- A cut or join on an imported body can run past the time limit (`Battery_Grid_Black.ipt`, 94
  projected edges on the imported body).
- The measure reply has no count of a body's pieces. `kernel.shells` counts pieces and voids
  alike (closed hollow box: 1 body, 2 shells).
- A stored lump whose pieces touch only along an edge is one body in the STEP; the rebuilt
  history gives one body per piece ("bodies 2, stored solid has 1" with equal volume and area:
  `Water Jug Lid V2.ipt`, `Tapadera.ipt`, `innerHousingBody.ipt`). The file writes that edge once
  for each piece (stored kernel edges = the two bodies' edges together, two vertices shared), so
  the reader can count the pieces; the check takes that as equal (MAPPING "One body in several
  pieces").

### Reading our STEP

- **A spline face is read in about 2 s, not in a millisecond, when its surface's border lies
  0.00006 to 0.0007 mm beside an edge that is not one of the surface's own lines** (0.52.0; all
  of it in `import step.read_solid`, `solidcraft-cli run FILE.step --profile`). Closer, further,
  or with the edge on a row of the surface it is quick, and the time adds up face by face.
  Inventor stores such faces: the surface a hair larger than the face, the edge's curve a fit of
  its own. `Aluminum 2x1x1 C.ipt` (corpus, `62019S__2020-2021_CAD`) has 48 at its bends, in the
  body it starts from (`Fold1`, 1618 faces): 89 s to read, 2.3 s without them; SolidCraft's own
  export of that body reads as slowly. Reported as #25553 (own repro: 0.68.0 reads its one
  face in 0.2 s and its 20 in 3.2 s, where 0.52.0 took 2 s and 33.8 s; the controls take
  milliseconds as before). Our STEP
  writer moves such a border 0.005 mm away (`docs/inventor/MAPPING.md` "Border of a spline
  surface beside its faces"): 2.8 s.
- A sphere face comes in inside out unless a loop runs around the pole axis, and a face that
  holds its frame's pole is refused at many places ("the frame's axes are not unit and square",
  "a loop round a pole that misses its seam's angle"; in a shell the face is left out and the
  solid comes in "as surfaces"); a pole outside every face read in every case. The frame can
  also turn a hollow over (counted as material, no remark), and `LP-2A update.ipt` is right only
  with the pole at its face's middle. The rule is MAPPING.md "Frame of a sphere"; report draft
  27 still holds.
- A face without bounds (`ADVANCED_FACE` with no `FACE_BOUND`) is read on a sphere and on a
  torus whose tube does not cross its axis, alone or as a void, in any frame, volume and area
  exact (torus R 10 r 3: 1776.5288 mm³, 1184.3525 mm²; ball r 5: 523.5988, 314.1593). On a
  `DEGENERATE_TOROIDAL_SURFACE` (apple, lemon) it is refused ("not supported yet: a face
  without an edge loop"), and so is a sphere face whose only loops are `VERTEX_LOOP`s off its
  frame's poles (at the poles they read). A whole torus with a seam circle and a cross-section
  circle (one vertex, loop e1 e2 −e1 −e2) or cut in two along circles, and a ball cut in two or
  three along circles, read right as well.
- **The box of a body with a face without bounds is not exact**: a whole ball of 1.3462 mm
  is measured 1.3133 mm wide on one axis, the side depending on where the body stands (a
  bearing's balls differ among themselves); volume, area and centre are right. The assembly
  check compares no box for such a part. Alone it shows on a ball whose sphere axis is tilted
  18° to 25° from a main axis: the box ends at the pole's height (#24861).
- **The box of a body with spline faces can stop short of the body, differently where it
  stands** (0.52.0): `Canopy` of `VTOL_Fusion.f3d` (`davinciucberkeley-collab__DBF-VTOL`; 17
  faces, its top at z = 55 inside a spline face, its highest vertex at 54.994) measures z up
  to 54.99635 mm alone, and 62.30000, 70.00000 and 39.99850 with every `CARTESIAN_POINT` of
  the same STEP but the root placement's origin moved by 7.3, 15 and −15.0015 mm in z
  (`autodesk2sc FILE --check-only -o DIR`, then `solidcraft-cli eval Canopy.step` on each
  text); volume, area and centre of mass are equal in all. That is 3.65e-3 mm, 1.5e-5 of the
  box diagonal; the 145 other bodies with spline faces measured in three designs have the box
  of their solid alone to 1e-10 mm. The checks of placed bodies give such a body
  (`B_SPLINE_SURFACE` in its STEP) a box slack of 1e-4 of its diagonal
  (`check_assembly.BOX_SPLINE`) and count the bodies that needed it (`bodies.box_slack`).
- Some correct files are misread (body left open, faces turned over or left out, "knot
  multiplicity", "edge lies N mm off the face"). "Turned over" changes the area with no error
  (counted negative; thin flat rings, MAPPING "Thin flat rings"), so the check treats all of
  these as no reference. `same_sense` itself is ignored: the loops decide.
- **The check sees three remarks only**: a "faces turned over" that comes fourth or later
  ("(+N more)") is not seen, and such a stored solid is taken as the reference when it is
  closed with every face.
- **A closed edge on a B-spline** (one vertex) is read along its curve: `EDGE_CURVE`'s
  `same_sense` `.F.` is not used (0.52.0; rational or not, wherever the vertex lies on the
  curve; a `CIRCLE`, an `ELLIPSE` and a rational spline that is exactly a circle are read
  right). The face then has "several loops around its axis", is "turned over", or its "inner
  loops written the way their outer loop runs" are "turned round" by the reader (which can
  put a wrong file right and a right one wrong). The writer turns the curve round instead
  (MAPPING "Closed spline edges"). Repro 1 in `out/scratch/open-body/repro/`. Reported: #25088.
- **A band with no free ruling** between its rims (holes at every angle) is refused ("a band
  whose other loops leave its seam no angle"); a ruling free in 0.001° is found. Written as two
  halves between two rulings it reads right, also with windows that reach across a cut line
  (MAPPING "Winding faces in half turns"). Repro 2, reported: #25089. The same holds where a rim turns
  back, and on a sphere, a torus or a `DEGENERATE_TOROIDAL_SURFACE` with arcs as seams.
- **A torus face that is the torus but for some holes** reads as those holes ("faces turned
  over", the ring without mass) unless its two seam circles bound it; the writer adds them
  (MAPPING "Torus faces that keep the handle"). Repro 3, reported: #25090. With them the remark "N faces on a
  sphere or torus that are the outside of their loops given the surface's seams" goes too.
  On a sphere the pole decides: one inside a hole reads (MAPPING "Frame of a sphere").
- **A lemon torus but for a hole** (`DEGENERATE_TOROIDAL_SURFACE`, both tips as `VERTEX_LOOP`s)
  reads as the hole, also with `same_sense` turned, then without any remark: compare a volume
  calculated by hand before taking a silent import for right. The writer adds a seam from tip to
  tip (MAPPING "Torus faces that hold both tips").
- What is still "turned over" in the corpus (0.68.0) are slivers and folded faces the files store: a
  loop that runs along a line and back (`upper_plate.ipt`), an arc and a spline on one circle
  (`ME-2.ipt`), two splines 0.002 mm apart (`472-1321.ipt`). Nothing to write otherwise.
- Its own `faces` count is lower than the kernel's (`kernel.faces`) whenever neighbouring faces
  lie on one surface (two half cylinders of a hole count as one). Compare the kernel's count;
  more faces than written is normal (a face split at its seam).
- What the import says ("faces turned over", "imported as surfaces", "left out: face #N: ...")
  is in `timeline[0].warning` of the `eval` reply, not in the bodies' `notes`. It holds three
  remarks; the rest is "(+N more)". `#N` is the entity number in the file. `document.inspect`
  gives every remark whole in `defects` (absent when there is none): `{body, detail, kind}`,
  `kind` `repaired` or `needs_repair`, body after body, in the warning's order.
- **"needs repair before it can be modelled" on a body with tolerant vertices.** STEP has one
  tolerance for the file, none for a vertex or an edge. SolidCraft gives an edge the gap it has to
  its faces, but not a vertex the gap it has to its curves, and then its own check fails
  ("Vertex tolerance ...", "Edge/Vertex gap ... larger than tol"). Numbers:
  `docs/fusion/FORMAT.md` "Open questions" 5. `evaluate` in a plugin does not say it of every body
  the command line says it of (`4UCONN_18510`, `HDMI_MOLEX_47151-0001`, `HDMI` of `Halo
  Controller v137`), so no rule may rest on one route having said it.
  It is a word on the check, not on the measures: of 18 such histories the end bodies equal the
  stored solids to 1e-9. `defects` names the bodies the design has at the end: a solid used
  up as a tool is not among them, and a body changed later can keep the remark of its import (the
  edge numbers are the import's). The remark can hide in "(+N more)": read `defects`.
- To find the face behind a remark, write the file again with only some faces in its
  `CLOSED_SHELL` (imported as surfaces, the remark repeated, their area given), or one face as an
  open shell (`SHELL_BASED_SURFACE_MODEL`). A face that fails in its shell can be read right
  alone.
- Where a full circle has its vertex, and where a cylinder has its reference direction, changes
  what SolidCraft makes of a correct file (thin rings; bands with holes). Try both before
  calling a face wrong.
- An edge used by four faces (a body touching itself) is read when written once with the faces
  alternating round it, or as two edges on one curve. A loop there and back along one edge is
  taken ("slits of no area left out"); a loop of two edges on the same curve is refused ("loop
  encloses no (u, v) area").
- **Winding faces** (MAPPING.md "Winding faces in half turns"): a thread-root cylinder face that
  winds several turns between two helices can hang the reader (`Screw_M3x5mm_4`, repro 21; it
  depends on the last bits of axis and direction, nothing reliable to snap), so such faces are
  written in half turns, as SolidCraft's own export does (each piece its own
  `CYLINDRICAL_SURFACE`, `LINE` seams, helices as `SURFACE_CURVE` pieces with `PCURVE`s; reading
  merges the pieces again). Traps there: edge parts that refer to one long stored helix read
  slowly, so each part gets its own piece of the curve (knot insertion); the spline flanks stay
  whole and long screws still read about twice as slow as the one-face form; a cut that falls on
  a knot of the helix but for the last bit makes a 1e-16 knot span ("knot multiplicity", face
  left out), so cuts are snapped to the knot.
- **Measuring a placed body got slower with its distance from the origin, and fails far out**:
  the spring of `Handrails.iam` (one B-spline surface of degree 7 × 7) in an occurrence moved
  along x measures in 3.6 s at 0, 53 s at 3000 and fails at 10000 ("SMLib mass properties ...
  status 1022"); 0.48.1 measured it in 3 to 6 s everywhere. Own simple shapes measure fast at
  any distance, so an own repro still needs a large high-degree spline surface (draft not sent).
  In the check this is "N placed bodies not compared: SolidCraft could not measure them where
  they stand"; nothing of ours to change.
- **An elliptical cone** has no STEP surface; the rational net of MAPPING.md (degree 2 × 1,
  9 × 2 points) is read exactly. Hand-written frustum, half-axes 20 and 10 at z 0, scale 0.5
  at z 10: volume 3665.191429188091 (π a b H (1 + s + s²) / 3 = 3665.191429188093), area
  1656.4101684743614 (64 × 64 Gauss points per quarter: 1656.410168474361); with the
  vertices off the seam, the seam on the minor axis, halves cut through either axis (faces
  across the seam) and a half cone up to its apex (a row of 9 equal points) all exact to 14
  digits. "N seam edges added to faces that wind around their surface" comes with every
  closed net and is harmless. `SURFACE_REPLICA` of a `CONICAL_SURFACE` with a
  `CARTESIAN_TRANSFORMATION_OPERATOR_3D` whose axes are not unit is read with the axes made
  unit (a round cone, the edges 3.5 mm off it): no other exact way. A net whose arcs meet on
  the ellipse's axes can lose a face ("pcurves failed ... knot multiplicity",
  `beak_lower.ipt`, depending on the last bit of a knot), hence the start off the axes.
- Measurement noise is below 2.5e-11 relative on every exact part, torus faces included; nothing
  lies between that and 3e-4. The 1e-5 limit is not too tight.
- Some rebuilds run for many minutes (`Engine Head.ipt` 21): `tools/check.py --timeout`
  (default 300 s) marks them TIMEOUT and kills the part's whole process group.
- **An open shell is read as a surface body** when the STEP says so: `OPEN_SHELL` for
  `CLOSED_SHELL`, `SHELL_BASED_SURFACE_MODEL('',(#n))` for `MANIFOLD_SOLID_BREP('',#n)` and
  `MANIFOLD_SURFACE_SHAPE_REPRESENTATION` for `ADVANCED_BREP_SHAPE_REPRESENTATION`, the
  faces as the writer gives them. `document.inspect` names the body with `closed` false and
  no volume (a tool that prints `volume_mm3` must take `None`); `surface.thicken` takes it
  and leaves it in the design beside the solid. `step::write_open` writes one; a check that
  counts bodies must take those with `closed` false apart.

### Components and properties

- **Design properties**: `document.metadata` gives `metadata` (the object as saved, other
  tools' keys too) and `properties`, SolidCraft's seven: project, part_number, revision, author,
  organization, description, license (text or null); title, material and free names are refused
  by `document.metadata.set` ("not a design property"; `material` and free `properties` belong
  to a component, `component.metadata.set`, which refuses the root). The seven take text of at
  most 4096 bytes without control characters (tab, LF, CR pass; U+0001, U+0085 do not), "" or
  null removes; any other key must be reverse-DNS and hold an object of at most 65536 bytes as
  compact JSON. A saved design has it as top-level `metadata`, keys sorted. A document opened as
  given is not checked against these rules, so the importer keeps to them itself. An importer's
  returned `metadata` survives `file.import` and `file.save`. In the app the "Design
  Properties" dialog shows the seven as editable text; a tool key appears only under "Other
  tools' data" as one truncated line of raw JSON, so `com.autodesk.inventor` is not readable
  there. How the app shows component properties was not seen.
- **A component's free properties** (`component.metadata.set {component, properties}`): a name
  is 1 to 128 bytes UTF-8, not white space only, no control character; `.`, `/`, `=`, braces,
  `part_number` are plain names. A value is at most 4096 bytes, no control character but tab,
  LF, CR; `""` or null removes it, `" "` is kept; a number or boolean becomes text. At most 256
  names. The fields part_number, description, revision, material, finish: 4096 bytes, the same
  characters. All or nothing; `file.save` keeps what the reply shows. A document opened as
  given is not checked (oversized names and counts survive), but a value that is not text is
  refused on open ("invalid type: integer `5`, expected a string").
- STEP export carries the design's description as `FILE_DESCRIPTION`, author and organization
  as `FILE_NAME`; no part number, revision, project, material or free property; the products
  are named after the design (`Untitled`) and the components.
- **A part as one component**: a document with `components: [{id, name, parent: 0, metadata,
  properties}]`, `occurrences: [{id, component, parent: 0, name: "NAME:1", transform: identity,
  grounded: true}]` and `component: id` on every feature (ids after the features';
  `identification_color_index`, `next_id` may be left out) gives the same bodies and numbers as
  the design at the root, with edge picks as points resolving; `file.import` and `file.save`
  keep components, occurrences, `metadata` and `properties`. SolidCraft numbers features,
  components and occurrences from one counter; the writers keep them apart (a clash was not
  tried). The component commands refuse a name two components hold ("ambiguous component ...;
  use a numeric component ID"): a script's `file.insert_step` of the part's own name is named
  otherwise and renamed back.
- **Names and references**: `component.create` and `file.insert_step` drop white space at the
  ends of a name (Rust's `trim`, not U+200B or U+FEFF) and keep the rest (inner spaces, control
  characters, `/ : . \ | " #`, 300 characters, `root`); white space only gives `ComponentN`; a
  name two components hold is accepted. `file.insert_step` trims the feature's name too, and
  with an empty `name` names the component after the file and the feature after the STEP
  product. A reference is not trimmed. A component reference that is a number in canonical form
  (`"3"`, not `"03"`) is the id of a component when one has that id, else a name; a feature
  reference prefers the name (`timeline.rename {feature: "3"}` renames the feature named `3`).
- **Appearances in a design document**: `appearances: {bodies: {"BODY NAME": look}, components:
  {"COMPONENT ID": look}}` at the top, a look `{color: [r, g, b] 0–255, name, opacity}`. An
  importer's `appearances.components` survives `file.import` and `file.save`; `appearance.chain`
  of every body then resolves to the component's look. Asked headless: `appearance.chain
  {target: {body: NAME}}` or `{component: NAME}` gives `active` (`face`, `body`, `component`,
  `material`) and per step its `look` (`color` as `#rrggbb`, `name`, `opacity`); an `opacity`
  under 1 is kept as written (tests/test_appearance.py).

## What an importer plugin can do

### Interface, install and the options form

- `wit/plugin.wit` is what `plugin check` accepts: it compares the component with the host and
  names the first difference ("expected variant case named unsupported"), so a wrong WIT is
  found without running the plugin. Only the functions a component really imports are
  compared: to check a function, call it. SolidCraft ships no WIT text; an interface is found
  with `plugin check` on dummy components (a name the host links gives "type mismatch with
  ...", any other "function implementation is missing").
- Plugin work on the command line: `--plugins-dir DIR` (an importer installed there by one run
  is used by the next), `--keep-plugin-approvals`, `solidcraft-cli plugin check FOLDER|ZIP`,
  `solidcraft-cli plugin test ZIP` (runs the package's `tests/*.json`; not used), `plugin.grants`,
  `plugin.revoke`, `named` on `file.import`. In a script `file.import` takes `path`, `format`,
  `options`, `named` only (no `importer`).
- **Reinstalling into the app's plugin folder from the command line needs
  `--keep-plugin-approvals`**: without it `plugin.install {replace: true, approve}` keeps the
  approval for that run only; the grant store the app reads (`DIR/.grants`) keeps the old hash
  and the app refuses every import ("stored plugin grants need re-approval ..."). A script that
  imports after an install that approved `input_folder` needs the flag too, or the mapping read
  ends the import. `plugin.grants` (with the flag) shows `status: "current"`.
- An importer gets no settings, storage or dialog of its own: `storage@0.1` is refused for an
  importer ("an importer or a plugin without a runtime has none"); `forms@0.1` is linked for
  command plugins only (`plugin check` refuses it on an importer) and headless fails the whole
  `plugin.run` with "interactive_required"; `design@0.1` (`get-token`, `runtime.listeners`) is
  command world only. `dialog@0.1` (export `update-fields(entry, params)` with `"dialog_hook":
  true`) **works on an importer**: `file.import` calls it with the options (schema defaults
  filled in) before `import-file`; headless its reply is ignored, an error from it ends the
  import, and it may not read the file. What its reply does in the app's form is not known (no
  app check made). None of the three adds an approval step.
- Every call is a fresh instance: nothing persists between imports (a static counter is 1 in
  each `import-file`, also for two imports in one script).
- A package holds importers only or commands only ("ship an importer as a plugin of its own").
- The only input is the options form drawn from `input_schema`. Since 0.50.0 the app remembers
  its values when the user ticks "Remember these options" (per entry, user preference
  `plugin_importer_options`; fields that no longer fit the schema start from the defaults;
  removing the plugin forgets them); with it off File › Open imports at once with the
  defaults. A plugin does nothing for it. Scripts, the command line and MCP never read the
  memory, so the batch scripts and the checks are not touched by what a user ticked (one
  headless try with a settings folder of its own agreed; not proven that it was read).
- **The form**: fields sorted by key, not in the order of `input_schema.properties`; no schema
  keyword sets the order, so a field meant to come first needs the key that sorts first
  (`content`, "Feature history"). Fixed width; a dropdown shows about 26 characters of a
  choice's title (keep titles at most 24). A field's `description` is its tooltip (the owner
  does not want the choices explained there). The manifest's `description` stands above the
  fields (at most 240 characters, no line break); a list in that one line read as a blob. A
  `description` in a `oneOf` entry is accepted but not drawn. Schema keywords it reads:
  `x-solidcraft-icon`, `x-solidcraft-selection`, `x-unit`; since 0.50.0 also section headings
  and help links (`x-solidcraft-section`, `x-solidcraft-help`) and an entry's `"file_first":
  true` (older releases refuse it), none used.
- An option of `"type": "string"` with `oneOf` (`const` + `title`) and a `default` is taken by
  `plugin check` and install; the host checks `file.import` options against the `oneOf` before
  the plugin runs ("could not open bar.ipt: must be one of ..."); the plugin's own check stays
  for `autodesk2sc` and other callers. The approvals do not change with an option (only the
  hashes).
- **An option object is checked against `input_schema` one level down**: an option declared
  `{"type": "object"}` without `properties` refuses any key in it ("is not an input of this
  entry"). An option the schema does not declare is refused too. Our options are flat strings.
- **Button names**: an entry's `label` (`Inventor`, `Fusion`) is its ribbon button's text and its
  group in the Open dialog; without it the button shows the entry's `name` (`open`). The label
  is part of the `approval` hash.
- **Plugin icon**: `"x-solidcraft-icon": "icons/autodesk_import.svg"` at the top of the
  importer entry's `input_schema`, the file shipped in the zip (`tools/package-plugin.sh`
  copies `autodesk-import/icons/`); used for the ribbon button, menu rows and dialog header. A
  top-level `icon` or an entry's `icon` is refused. The SVG must pass SolidCraft's icon rules
  (`viewBox="0 0 64 64"`, absolute `M L C Q A Z` paths, circles, groups, masks, clip paths;
  colours only the `source` values of its icon palette or `currentColor`; round joins and caps;
  at most 64 KiB). `plugin check`, install and `plugin.list` do not look at the file (a refused
  icon is only logged by the app), so `tests/test_plugin_icon.py` checks the rules. Images are
  not part of the `approval` hash. The import report shows SolidCraft's own import icon; the
  interface has no icon field for it.

### Limits and `evaluate`

- **A refused blend costs up to 30 s, and every later one again.** SolidCraft names "the largest
  distance that fits" by building the blend at size after size, for up to 30 s of the clock
  (`largest_that_fits`, its `crates/kernel/src/blend.rs`), and a design opened whole goes on past a
  refused feature to the next: `[a]_Z_Carriage_Rear` of `z_carriage_rear.f3d` 0.6 s to its first refusal,
  27 s with Chamfer2 after it. To stop there takes one command at a time:
  - `solidcraft-cli run` does not: a feature that fails is no failed step, the script goes on.
  - `solidcraft-cli mcp --headless --in FILE` does (JSON-RPC lines on stdin and stdout, `tools/call`
    of `call_command` with `id` and `params`), and so do `evaluate`'s calls. A design written with
    `"marker": 1` opens in 0.1 s, `timeline.roll_to {"position": n}` builds what is between, and all
    steps together take as long as the whole. `mcp` refuses a parameter it does not know, which
    `run` lets pass (`document.inspect` with `sketches`).
  - Not when a feature makes a body and has no `body_names`: the design is then built whole as it
    opens, whatever its marker (`Session::pin_rolled_back_body_names`), and the steps come on top
    (`Adjust_screw.f3d`: opened after 800 s, then the same again).
  - The words of a refusal can differ between two runs of one design ("(failing edge: pick #9/16 at
    ...)" there or not, `front_idler.f3d`, also with one build of the importer): compare reports of two builds without them.
  - **Nothing is kept from one staged design to the next**, nor from one opened document to the
    next: built features live in the session (`EvalCache`), `evaluate` makes a new session of each
    staged design, and only a whole design opened from the same file is found again. Leading
    features are shared only within one design, by rolling. A feature that ends in an error leaves
    the model as it was, so several forms of one refused feature can stand one behind the other in
    a design, each built on the same model (its `crates/doc/src/eval.rs`). In `Desk` of
    `TinyEngineer.f3d` three quarters of each 10 s opening were features built before.
- **The manifest's limits** (`/usr/share/doc/solidcraft/README.md` "User resource ceilings").
  SolidCraft 0.54 does not enforce them for an importer ("SolidCraft 0.54.1 against 0.52.0"),
  and the plugin sets itself none; `plugin check` and Install still judge the manifest by them:
  - Without `runtime.limits` a call has 10 000 000 fuel, 64 MiB and 5000 ms. The host's default
    ceilings are 100 000 000 000 fuel and 128 MiB (Preferences > Plugins).
  - fuel up to 100 000 000 000: `plugin check` clean, Install asks nothing. One more: `plugin
    check` fails, it installs, and `file.import` is refused until the user raises "Max plugin
    fuel".
  - memory up to 128: nothing. 129: `plugin check` warns, Install asks the user to allow the
    memory, the import is refused until allowed.
  - `deadline_ms` 1 to 600 000 for an importer (30 000 for a command), no approval; 3 600 000 is
    refused.
  - A change of the limits changes the approval hash but adds no kind of approval.
  - The manifest asks for the most of each that needs nothing from the user: 100 000 000 000,
    128, 600 000, and stays so. To try other ceilings headless: `--plugin-limits FILE` with `{"max_fuel": N,
    "max_memory_mib": M}` and, at Install, `"approve": {"memory_mib": M}`.
- **What `evaluate` tells an importer about a staged design.** Commands it allows:
  `inspect.measure`, `document.inspect`, `model.edges`, `model.faces`, `timeline.roll_to`
  (`timeline.inspect` and everything else refused, PermissionDenied; feature request 25,
  #21712).
  - `inspect.measure` gives `bodies`, `body_count` and `total` only: no `timeline`, no warnings,
    so a plugin that asks it alone sees neither a failed feature nor what the import of a STEP
    says.
  - `document.inspect {"bodies": false}` gives `timeline[]` with `id`, `name`, `type`, `error`,
    `warning`, `ms` (SolidCraft's time for the feature), `rolled_back`, `suppressed`, and
    `params` and `sketches`. `"timeline": "summary"` leaves `ms` out; `"measure": true` adds the
    bodies (no `total`). SolidCraft's warning on a STEP body whose edges lie off their faces
    ("K edges lie off their faces' surfaces by more than 0.00001 mm ... (up to G mm)") stands
    there on the import feature; the check widens the area by it (MAPPING "The gap SolidCraft
    finds"; widening volume and centre of mass too let a real difference through).
  - `timeline.roll_to {"feature": id or name}` (`{"position": n}`, `{}` for the end) works on
    the staged design; a measure after it gives the body at that step. Cheap: 20 looks took
    1.4 s on a design that takes 4.6 s to build. Headless: `solidcraft-cli eval ROLL.json --in
    DESIGN` with the one command in `ROLL.json`.
  - A failed feature left out of a document changes no body.
  - `clock::now()` is 0 in an importer.
  - A running `evaluate` cannot be interrupted, and what it will take cannot be foreseen: a
    failing feature can take long (one fillet of `eyebolt_small.ipt` takes 42 s to fail), and
    SolidCraft's build of the returned design comes on top (`Combustion Shell.ipt`: 496 s
    for the history the plugin wrote).
  - **SolidCraft keeps memory of every staged design until the plugin ends**, in
    `solidcraft-cli`'s own process beside the plugin's memory (which never shrinks either);
    `evaluate`'s reset gives nearly nothing back. `Dropbear (with materials).f3z`, measured
    as RSS: 1.1 GB before the first design, 5.6 GB after six of 147 MB of STEP together; 40
    designs of a few KB add nothing to see. The design the plugin returns is then opened on
    top of that (10.3 GB, where a cap of 10 GB ends it or not). So solids are not staged a
    second time unless it can tell something.
  - **A design of many solids is dear to open, and SolidCraft takes every core for it.**
    `EnderWire-Open-Initial.f3z` whole (745 import features, 113 MB of document, 62
    histories in front): 32 to 95 s on eight cores for one opening with its measure (300 to
    400 CPU seconds) and 4.6 to 5.7 GB. The same design without the solids (150 to 168
    features of histories, all 1067 components and 2041 occurrences): 6 s, 0.4 GB. Its 61
    histories each alone: 12 s together. Its 811 bodies measured alone on the command
    line: 204 to 240 s, a process each. So the check of the histories opens the design
    whole as seldom as it can (MAPPING.md "When the history is the component"), and a
    check that runs beside another run is slower by the cores it does not get.
  - **A reply of `evaluate.run` holds at most 1 MiB** (`PluginError::LimitExceeded("evaluate.run
    result exceeds 1 MiB")`). `inspect.measure` of the whole `EnderWire-Open-Initial.f3z`
    (2474 bodies) is 1.62 MB, of the design without the solids (123 bodies) 69 kB;
    `document.inspect` without bodies and sketches is 322 kB and 59 kB. So the plugin asks
    for the bodies 1000 at a time (`limit`, `offset`, until `truncated` is false:
    `measure_bodies`), about 650 bytes each. EnderWire keeps its 68 histories so, in 315 s on a loaded
    machine (286 s without them).
  - `RUST_LOG=info` makes `solidcraft-cli` print what a plugin logs.
- **Where the time and the memory go**: the wasm part is small in time; the time is
  SolidCraft's: 1.1 to 1.9 times Σ `timeline[].ms` for a design, 0.3 to 2.8 s per MB for a
  STEP body. What is left on the heavy parts is the stored-solid reader testing vertices and
  edges against spline nets (`SplineSurface::nearest` looks at the whole grid for every
  point). The plugin's memory peak: `White King Body.ipt` 171 MiB (37 MB solid node),
  `Intake Fan.ipt` 122.
- The plugin's helps depend on SolidCraft's times, so on the machine's load: a part can get the
  exact body in one run and the history in the next (`AM-0129 Small Final Gear 20T.ipt`).
- Parts with no stored solid that can be carried over and a slow history (`Sprager.ipt`: no
  design after 900 s) cannot be helped by the plugin or by the option for the exact body.

### Batch import (`batch/`, `tests/test_batch.py`)

- `solidcraft-cli run --in part.ipt` and `run part.ipt` do not use the importer (the file is read
  as a script). A script does: `[{"command":"file.import","params":{"path","options"}},
  {"command":"file.save","params":{"path"}}]`. Paths are relative to the caller's folder.
  `file.save` overwrites without asking.
- `--results --json-out FILE` writes the replies as JSON with sorted keys, two spaces, one key
  per line: `[0].loss_report.details.design` says what the plugin gave,
  `details.check.status` how it was checked, `[0].errors` the failed features. The `.sh` reads
  these lines with `sed`; `details.check` comes before `details.features`, so the first
  `"status"` line is the check's.
- A failed step of `run --results --json-out FILE` writes `{results, error: {step, command,
  error}}` to FILE, not a list: a reader must check that it is one. A failed import: exit code
  1, one line `error: step 1 (file.import): ...` on stderr, nothing saved. Without the plugin
  the line ends "no installed, enabled importer plugin reads this file". When a feature of
  the design given with `--in` fails, FILE is not written at all: one left by an earlier
  run is still there and reads as this run's. Delete it first.
- No PowerShell on this machine: `batch-import.cmd` is first run by the `windows-latest` job of
  `.github/workflows/plugin.yml`.

## SolidCraft 0.80.0 against 0.72.1

Found by testing on 2027-01-01; SolidCraft's release notes (0.73.0 to 0.80.0) are on its
GitHub releases.

- Design document `solidcraft/110`. No field the importer writes is gone or renamed
  (`verbinder`, `seitenteil`, `bar` and the plan of `tests/test_assembly_constraints.py`
  written, opened and saved: every key written is in the saved document); a document that
  says `solidcraft/101` still opens. `plugin check` says of the zip what it said. Nothing in
  the notes on the plugin interface an importer uses, the manifest or `evaluate`; `eval` has
  `--fail-on-warnings`.
- **An insert on a rim between a cone and a flat face is made** (`assembly.constraint.create`
  with a `circle` pick on a countersink's outer rim: the joint's origin is the circle's centre,
  the offset is the one asked, nothing moves; `bar.ipt`). 0.72.1 refused it ("no cylindrical
  face there"). A circle where no edge is (half way up the cone) is refused as before, and so
  is the axis of a cone. The importer still leaves such a rim out before asking
  (`constraints.rs`, "the circle is no rim of a cylindrical face"): open, see `docs/STATUS.md`.
- **`solid.split_body` gives the body's name to the largest piece**, no more to the side the
  normal points to; a split in a document the importer writes still goes by the normal (see
  "Splitting and removing bodies"). The command script's split at a plane therefore names its
  piece by `keep_name_at`; without it the trim of `Aluminum 3x1x10 C.ipt` and of the four
  `Fan Cover Mold_BB-100-1-8` parts removed the piece that stays.
- Split Body's own plane trim (`solid.split_body {body, trim_planes: [{origin, normal}],
  trim_piece: {sides: [true]}}`, true = the normal's side) cuts a one-lump body to that side
  in one step and leaves its name (a bar from STEP, cut across). On the body of
  `docs/fusion/refusals/pattern-of-a-tooth-on-a-cylinder.wider.json` cut at half its height
  it is refused ("the selected trim piece can no longer be identified"; why is not looked
  into), where the plain split gives both halves. The importer keeps the split and the remove.
- Of the designs of `docs/fusion/refusals/`, `round-wider-than-the-face-above` is built; the
  others are refused and built as on 0.72.1, in the same words.
- The notes name, among much else: a cut that would lose a whole piece stops with an error;
  an extrude keeps the piece between holes that touch or cross all the way round, and a
  circle that grows into the picked area leaves a notch; cuts and joins of a body whose
  solids touch at whole faces (stacked boxes from a STEP file) build; several fillets and
  chamfers are refused that 0.72 to 0.77 built (at a funnel's inside corner, at a drafted
  wall's fold, over two chamfers at a foot where a slot cuts in).
- Extrude warns when a taper closes the profile before the distance asked for ("the taper
  closes the profile 2.875 mm from the start, short of the 3.5 mm asked for"); the solid is
  the one 0.72.1 built without a word. Fusion's check read the new warning as a refusal
  (`latch_x2.f3d`, Extrude6); it is one of the warnings a history stands with now
  (`fusion_core::selfcheck::closes_early`). A new SolidCraft can add warnings of this kind:
  a history that fell to `history-rebuild` with a warning, not an error, is looked at first.

## SolidCraft 0.72.1 against 0.68.0

Found by testing on 2026-12-25; SolidCraft's release notes (0.69.1 to 0.72.1) are on its
GitHub releases (`gh release view vX --repo` the one `tools/release.py` names).

- Design document `solidcraft/101`. No field the importer writes is gone or renamed
  (`verbinder`, `seitenteil` and `bar` written, opened and saved: every key written is in the
  saved document); a document that says `solidcraft/96` still opens. `plugin check` says of the
  zip what it said (no problems, the two importer entries with their fields).
- **A fillet's tangent chain is built past a vertex of four edges.** 0.68.0 refused it ("two
  rounds side by side round a vertex of four edges would meet in a step there"), and the
  refusal led to `tangent_chain: false`; 0.72.1 builds the chain, so a set that names only
  the first of two edges in line rounds both. `BA27.ipt` `Fillet1`: 100601.48 mm³ with the
  chain, 100634.39 without (both versions, and the file); the sketch after it then lost its
  profiles. The importer now writes the switch itself (`docs/inventor/MAPPING.md`
  "Fillet"). The chain still stops where a convex edge runs on into a concave one.
- Nothing in the release notes on the plugin interface, the manifest, `evaluate` or
  `solidcraft-cli`'s flags; File > Open takes several files at once since 0.70.0 (the notes do
  not say what an importer sees of it). New refusals the notes name: a fillet that would
  swallow a hole or a boss (0.69 removed it without a word), opposite rounds that meet, a
  join that would lose part of a body, a cut that would leave the body whole. A flat-face Mate
  closes the gap without sliding sideways (0.70.0).
- The designs of `docs/fusion/refusals/` and the two of
  `docs/solidcraft-reports/revolve-cut-axis-origin/` are refused and built as on 0.68.0. A
  refusal's words no longer begin "not supported yet: " ("Fillet6: the fillet is larger than
  ..."); "invalid input: not supported yet: ..." stays where it was. No code matches on the
  prefix (`tools/fusion_blockers.py` strips it when it is there).
- A pick of a fillet or chamfer that lies on no edge of the body is carried to the nearest
  edge, and the feature's words say so when it fails ("1 pick(s) lie on no edge of the body
  now ... and were carried to the nearest one": `round-at-a-foot-onto-a-rounded-edge.both-pieces`).
- **A `face` pick of `assembly.constraint.create` takes the face nearest to the point as the
  face is trimmed**; 0.68.0 took the face whose plane the point lies on, even where that face is
  cut away. Shown on `bar.ipt` with a pocket (radius 6 mm, 5 mm deep) at [200, 97] in its top
  face at z = 15: the pick [200, 97, 15] now gives the pocket's floor, and the mate conflicts.
  A point off the solid (z = 16 and up) gives the top face, but the saved joint then has no
  `face` name. A pick nearest to a face that is neither planar nor round is refused ("joint
  origin: face ... is not planar or round"), which ends the run and costs the constraint: no
  pick is tried blindly. Joints saved with a face name still hold.
- **Which picks 0.72.1 refused that 0.68.0 took** (`FullAssembly (1)`, `474-2000`), and what
  the importer gives now (`docs/inventor/MAPPING.md` "Assemblies: writing constraints", 5):
  - the plane's origin, off the trimmed face, where no point inside was found: a ring's sector
    and half a disc lie whole within the circle of their own arc (`P02.01.ipt`), and faces
    bounded by ellipses or splines were not followed (`474-2339`, `474-2338`);
  - **a point inside the planar face but 0.45 to 0.56 mm beside a spline wall** (`P06.01.ipt`):
    0.72.1 takes the wall ("face ... is not planar or round"). Of 13 points tried there, the
    ones 1 mm and more off the edge gave the planar face, one 0.5 mm off as well, two did not;
  - a point between a wall's rims where an oblique cut took the wall away (`474-2340`).
- **An import SolidCraft has read before opens fast**: it keeps the result of each STEP text
  under `$XDG_DATA_HOME/solidcraft/imports`. A design with 14.8 MB of STEP took 31 s, then
  6 s; the timeline's `ms` of a kept import are near 0, so they do not tell the opening's time.
- **A solid 0.68.0 measured can have no volume.** SolidCraft leaves a face out ("face #N not
  imported: excluded while recovering the remaining faces") and `volume_mm3` is null, from the
  same STEP text (`--emit step`): `2.75 Omni.ipt` (43 solids, the body of 1909 faces, 22435.03 mm³
  on 0.68.0) and `472-1111.ipt` (397 faces, 384499.97 mm³). Their assemblies are NO REFERENCE or
  INCOMPLETE for that. The same on 0.72.1 and 0.76.0; reported as #43651 and #43650.
- **A refusal costs an opening because `solidcraft-cli run` stops at it.** In one session of
  `solidcraft-cli mcp --headless --in FILE` a refused command leaves the design open and the
  next ones are answered (391 constraints asked, 11 refused, one opening). Not used for
  Inventor, whose host runs one script for each opening (Fusion's does: "Limits and `evaluate`"). It is the way to the constraints still "not asked"
  after a refusal: `472-IRTRACC Fixture Assy-Setup 1` (165, one refused "no cylindrical face
  there"), `474-6500-1 FOR DERIVE` (17), `THOR M NTF Complete Assembly` (209),
  `Combined_imaging` (444).
- **Counting an opening again as cheap does not do** (a quarter of the estimate, as its solids
  are kept): it wrote the 165 and 16 more of the 17, but took `THOR M NTF Complete Assembly`
  from 4 openings and 46 s to 7 and 219 s with nothing gained. There making the constraints
  takes the time, not the solids.
- Still lost of what 0.68.0 wrote: `PC Chassis` Mate:37. The stored solid of `Motherboard
  Support.ipt` has no planar face of the side's name on its plane, so the plane's origin is
  given, and the mate conflicts.

## SolidCraft 0.68.0 against 0.62.0

Found by testing on 2026-12-19: the installed package carries no release notes for 0.63 to
0.68 (its metainfo names the version and the date only), and no doc here names another source.

- Design document `solidcraft/96`. No field the importer writes is gone or renamed
  (`verbinder`, `seitenteil` and `bar` written, opened and saved: what the saved documents
  have more is derived); a document that says `solidcraft/89` still opens. The plugin
  interface, the capabilities and what `plugin check` says of the zip are unchanged, and the
  1 MiB limits of `evaluate.run`'s arguments and reply, of an `evaluate.stage` chunk and of
  a `design.write` chunk are still in the binary. The commands `evaluate` allows were not
  listed again (the plugin's tests and the Fusion sample use the five the importer needs);
  the `overflow` numbers of the fillet notes and the host's limits were not measured again.
- **The refusals of `docs/fusion/REFUSALS.md` all stand**, the chamfer's with more words
  ("... the round runs past the edge where it should end, into an opening beside its end").
- **The own repro files** (`~/.local/share/solidcraft-inventor-import-repro/`, 183 run with
  `solidcraft-cli eval`, against their rows of 0.46.1 and 0.46.2): 41 that failed read or
  build, 22 still fail, none hangs.
  - Blends: reports 18 (#21748, a contact line touching a hole's edge) and 20 (the tangent
    chain of a tab) build with the volumes expected; the five of #20531 build measurable
    bodies; of the 23 scripts of `fillet-refused/` taken from corpus parts 14 build, 10 of
    them the file's body to 1e-6 of its volume (`casting2` `Fillet3`, `Prop Mount`, and those
    named cannot-build-exactly, check-refuses-the-result, corner-corner-edge-computation,
    corner-corner-geometry-computation, rails-the-trim-leaks, rounds-would-leave-openings,
    too-large-contact-line-leaves-its-face, too-large-cuts-the-part) and 4 another body
    (no-fillet-b-rep-edge-matches 2.0 % short, too-large-runs-off-a-face 0.52 %,
    trim-at-the-creases-refused 1e-4, built-without-error 8e-6). Still refused:
    calcfilletintsideface, corner-of-a-kind-not-handled, corner-unable-to-compute-geometry,
    corner-unable-to-make-topology, corner-vertex-computation, result-not-a-closed-solid,
    too-large-no-detail, too-large-other, too-large-takes-a-whole-face. Report 10 (a chamfer
    of three edges at a corner) gives 946.0 mm³ as before.
  - Booleans (#20533): the base repro and two of its four variants build, two still fail.
  - STEP: the wrong volumes of #20527, #20528 and #20551 are right; the files that hung
    (reports 17 and 21) return within 5 s, 21's as surfaces; the sphere's pole (27) still
    leaves the body open; of #20529's nine faces-left-out files five read closed.
- **Real parts, the stored solid as STEP: nothing changed.** `Tuned Pipe.ipt` no bodies,
  `REV-11-2158.ipt` surfaces, `Chip block.ipt` surfaces in its 2017 to 2019 copies,
  `472-2123.ipt` no bodies, each with the message it had; `3386-T.ipt` not read in 300 s.
  The causes, each shown in a file of our own (`docs/solidcraft-reports/`), none a fault of our STEP:
  - "seam edit": where the closed edges of a torus face start decides it (at the outside of the bend it
    fails, a quarter turn on it reads).
  - "flat arrays": the last digits of a rational surface's weights and points decide it. The 2016 and
    2018 `Chip block.ipt` differ in nothing else. Control points rounded to 12 decimals read in every
    file tried: a way out for our STEP writer, not done.
  - `3386-T.ipt`: probably the import's repair (`import step.heal` in `eval --profile`). A slightly
    loose edge anywhere starts it, and its time grows with the whole solid. Not read in 900 s; the
    outer shell alone takes 18 s, the hollow 0.8 s.
- **A STEP file read once is kept** in the data folder, so a second `eval` of it takes no time: to time a
  read, change a byte (an empty line at the end) or give a fresh `XDG_DATA_HOME`.
- **Fillets 0.68.0 builds as one that 0.62.0 refused can be another body** (`xl320_box.ipt`
  `Fillet2`, `LE-2.2.ipt` `Fillet4`, `1_1-PlateGocator3.ipt` `Fillet3`; all EXACT before): two rounds in a
  step lower than twice their radius, where the first one made keeps its place. As one fillet the
  outer edge always wins. The way `EdgeByEdge` still gives the file's body for all three: it
  is tried when such a fillet departs (`docs/inventor/MAPPING.md` "A fillet that builds another body").
- **A revolved cut can fail by its axis origin** (`LOCK NUT - M12 x 1.75.ipt` `Chamfer3`, built on
  0.62.0): the same cut builds with the axis given as origin 0 and direction, and fails with the
  sketch line that starts at -100. A second try with the origin at the profile is a way out, not done.
- **The samples** (5 %, against the same files of the recorded runs of 0.62.0). Inventor,
  869 parts: one verdict changed, `V5 GPS Sensor.ipt` IMPORT ONLY to EXACT (a refused
  feature builds); what the plugin gives is the same for every part; some DIFFERS parts lose
  one to four losses. 419 assemblies: 412 the same, 7 TIMEOUT that had a verdict. Fusion,
  47 designs in 36 files: 44 the same, two better by the importer's own changes since the
  recorded run, `Afterburner_Assembly.f3d` TIMEOUT.
- **Every new TIMEOUT there is the empty cache.** `out/cache/` is kept by SolidCraft's
  version, so the first run on a new one measures every part's STEP again, and an assembly
  of many parts, or one whose part takes minutes to read (`276-3526-004 Rev 1`, `4 Traction
  Antistatic`: not read in 290 s), runs out of its 300 s. The eight files, started again
  alone with the cache as the sample left it and `--timeout 1500`, gave the recorded
  verdicts (one took 750 s; two named `part-not-found`, as a file checked outside its set
  does). A run keeps a TIMEOUT and does not start it again: after a full run on a new
  version, `--retry-timeouts` (Inventor) and `--only-timeouts` (Fusion) are due once.
  Whether 0.68.0 reads those parts more slowly than 0.62.0 was not measured.

## SolidCraft 0.62.0 against 0.61.0

- Design document `solidcraft/89`. The plugin interface, the capabilities and what `plugin
  check` says of the zip are unchanged; a document without the derived fields still opens,
  and the dry run of `plugin.install` gives `approval` and `archive` as before. Whether an
  importer still runs without the host's limits was not measured again.
- **Fillets have `overflow`** ("SolidCraft behaviour found by testing", fillets): a new
  `solid.fillet` without it keeps the far edge of a face narrower than the round, a
  document's fillet without it rolls past as before. Inventor's writers say `keep_edges`
  (MAPPING "Fillet").
- **`bar.ipt` builds the same on both routes**: the command script is no longer refused part
  of `Fillet2`, so script and document give one body, 0.30 % short of the stored solid at
  `Mirror3`.
- **SolidCraft's data folder** (`${XDG_DATA_HOME:-~/.local/share}/solidcraft/imports/`, the
  user's, shared with the app and between versions; `--no-cache` does not reach it) keeps
  the converted STEP imports by the file's SHA-256 (`*.step-import`), and since 0.62.0 a
  copy of every design document it opened (`opened-designs/*.sc`, the newest 500: 240 MB
  after one sample). A conversion that is killed leaves `.HASH.sc.new.PID.N.tmp` there for
  good. The tools that start SolidCraft import `tools/scdata.py`, which sets `XDG_DATA_HOME`
  to `out/sc-data` unless the caller set it; a plain `solidcraft-cli` call does not, and
  writes into the user's folder. A timing of a STEP read is only fresh with a folder of the
  test's own.
  `out/cache/` is keyed by the CLI's version, size and time, so every answer is asked again
  after an update.
- **Stored solids as 0.61.0 read them**, still so on both 10 percent samples:
  - The refusal "topology::face::p1: stage_failed: the imported face's seam edit left a trim
    crossing the base period, though the seam classification split its boundary": the solid
    comes as surfaces, or as no body. `REV-11-2158.ipt` (6 faces; 0.54.1 read it closed,
    359.5537 mm³; two SPARK MAX assemblies are INCOMPLETE through it), `Tuned Pipe.ipt`
    (Engine MKII; 0.54.1: 9616.7878 mm³).
  - `Chip block.ipt` (2018 samples, Personal Computer) is read as an open body with faces
    left out (0.61.0 refused one face: "SMLib pcurves: invalid B-rep record: flat arrays",
    which `472-2123.ipt` still gets); the 2016 file of that name reads.
  - **A face between two edges within the STEP's uncertainty of each other is left out and the
    two edges made one** (import warning "... faces between two edges that lie within 0.017 mm
    of each other left out"). The body stays closed with the same volume, but has fewer faces
    than were written, so `measure::unusable` does not take it as confirmed. The writer keeps
    the uncertainty below such a face (MAPPING.md "Thin faces").
- **An imported solid is checked and healed beside what is asked next**, so what
  `inspect.measure` and `document.inspect` say of one STEP text depends on when they are
  asked. `solidcraft-cli eval` and `run --in` gave the healed solid every time (import
  warning "healed SMLib's check failures: ..., 1 sliver faces between coincident edges
  removed (nothing moved more than 4.38e-4 mm; no tolerance raised); SMLib's check fails 0
  tests, was 2", one face fewer, the volume equal to 1e-12). In a plugin, `evaluate` after
  `stage` and the design after `file.import` mostly gave the solid as written, with no such
  warning, and sometimes the healed one (a second import of `DecorativePieces.f3d` with the
  same data folder; of `single chanel assmebled (spring).f3z` the opened design but not the
  staged one). A rule that reads the face count or the warning must hold for both: Fusion's
  does (`fusion_core::selfcheck::unusable`); Inventor's `measure::unusable` does not count
  the healed faces (the check of the plugin measures a body that matches none of the
  command line's again in the saved design, opened: MAPPING "Checking the plugin"), not
  measured for it. The same sliver in a STEP of
  several solids is "1 faces narrower than 0.015 mm left out, their two sides made one
  edge" on every route, and no heal.
  **Which of the two a plugin's import gives is decided by the data folder, not by chance**
  (`Motorcycle Suspension Linkage.f3d`, body `Flip Chip (2)`; three imports each way): with a
  data folder that has no conversion of the STEP text (`imports/*.step-import`), the
  importing process holds the body as written to its end (two `inspect.measure` with a
  `document.inspect` between them: area 468.17157 mm², no heal in the feature's warning;
  8.7 s); the same import again with that folder gives the healed body at once (468.17090,
  the warning "healed SMLib's check failures: 2 curve pieces of no length cut out ...; 2 UV
  trims rebuilt (max trim gap 1.93e-3 mm ...)"; 0.3 s). The design saved by the first
  import (`file.save`) and opened with `run --in` is healed too, also with an empty data
  folder (8.6 s), and so is the STEP alone. A heal can move the area by more than 1e-6 with
  the volume equal to 2e-9 and the face count unchanged. A run that takes the command
  line's answers from `out/cache/` and starts with an empty `out/sc-data` gets the
  unhealed bodies in the plugin stage: that, not a change of the importer, made the three
  copies of the file PLUGIN DIFFERS in the first full run with the run's own data folder.
  **"needs repair" comes late in the same way**: SMLib's check of an imported solid runs on a
  thread from the moment it is read, no reply says that it is still running, and `defects`
  names the solid (`needs_repair`) only once it has ended. With an empty data folder, a user's first
  import, the reply right after `stage` is silent; the same `document.inspect` asked again on the
  staged design names it as soon as the check is through (`cover-preheat v2.f3d`: about 38000
  replies, 4 s; `Voron2_Frame.f3d`: at once or nearly). Staged again, the solid stays silent.
  To test it: an import with an empty `XDG_DATA_HOME`, then the same again.
  **A solid SolidCraft cannot read is refused in a STEP file opened alone ("no bodies ... not
  imported") but "imported as surfaces" as an import feature of a design**: its loose faces are
  stitched, the body is closed and measures right, and the feature can still fail afterwards
  ("SMLib stitch: SMLib's check refuses the result"). The staged design showed that failure in
  some imports and not in others (`Neck` of `3-8 Sample File.f3d`, 0.72.1; the saved design
  opened with an empty data folder fails, with a used one it only warns); that the stitch's
  check ends too late, like the one above, is inferred. So `measure::unusable` refuses a solid
  with that remark, on both routes. With an empty data folder the exact body of
  `Tuned Pipe.ipt` fails so at the first open and is there from the second on (a torus face:
  "the seam edit left a trim crossing the base period").
- **A STEP file opened alone names a body after the file when its product has a translator's
  name** (`Open CASCADE STEP translator 6.8 1.1.1`, what Open CASCADE writes for a shape
  without a name, and what a component made from such a STEP is called in Fusion): the body
  of `body.alone.step` is `body.alone`, of `b.step` `b`. The same text as the import feature
  of a design document keeps the product's name. Other names that say nothing (`Body1`,
  `Solid 2`, `(Unsaved)`, `import`, a bare number, `STEP processor x`) are kept on both
  routes; for the first four only the feature of the file opened alone is named after the
  file. The same on three opens. A check that finds a design's body by the name its STEP got
  alone must not take that name from the file: Fusion's command line gives a body measured
  alone the name the design gives it (`fusion_core::selfcheck::named_as_design`). Inventor's
  check of an assembly reads the names of a part's STEP alone as they come
  (`check_assembly.expect`); no part named so was seen.
- **Some STEP reads and opened designs take far longer**, to the check's 300 s:
  - the stored solid of `3386-T.ipt` (RoboFEI 2023; 1.6 MB, 1619 faces) is not read in 250 s
    alone, where 0.54.1 gave the whole part in 0.5 s; four assemblies that hold it
    (`Top_a537.iam`, `Step_Models_a537.iam`, ...) and `RoboRIo.iam` went from INCOMPLETE to
    TIMEOUT, also when measured again alone;
  - `OOM-B03_Main_Assembly.f3d` written as a design: opened in 62 s on 0.61.0, not in 134 s
    in two runs of three (DESIGN INCOMPLETE or TIMEOUT, at the limit; the plugin's result is
    unchanged).
  The assemblies sample with three jobs reached a cap of 10 G (the run was killed); two fit.
- On the samples nothing else moved against 0.61.0: Inventor 1746 parts, every count the
  same (727 EXACT, 6 WITHIN TOLERANCE, 511 IMPORT ONLY, 388 DIFFERS, 35 NO REFERENCE); Fusion
  67 files, 55 DESIGN EXACT and 55 PLUGIN EXACT, 9 components with history, every row as it was; 836 assemblies, 585 ASSEMBLY EXACT (586), 133 INCOMPLETE (137),
  8 TIMEOUT (3).

## SolidCraft 0.54.1 against 0.52.0

- Design document `solidcraft/77` (0.53 and 0.54 moved it from 75). The plugin interface, the
  capabilities and what `plugin check` says of the zip are unchanged.
- **An importer's call runs without fuel, time or memory limits of the host** (0.54.0; measured
  on the command line): whatever `runtime.limits` asks, `file.import` runs with fuel and
  deadline u64::MAX and 4096 MiB (a trap's own line: `fuel_limit=18446744073709551615,
  memory_limit_mib=4096, deadline_ms=18446744073709551615`; `OOM-B03_Main_Assembly.f3d` used
  96 billion fuel with 10 million declared). No approval at Install; `plugin check` and the dry
  run still check the manifest against the old ceilings (above 100 000 000 000 fuel or 128 MiB:
  Install asks; `deadline_ms` above 600 000: error). So the plugin sets itself no limit
  either (owner, 2026-12-04), and what bounds an import is SolidCraft's own work on the
  staged solids: `2602e-worlds-robot.f3z` (135 MB) and `CNC-Router v34.f3z` were still
  running after 1200 s on 2 cores (SolidCraft's memory 2 to 3.9 GB; 6.4 GB after 7.7 min on
  6 cores), `PrintNC-V3.0.f3d` (30 MB, 632 bodies) took 171 s and 12.5 GB. Only Cancel ends
  such an import. Imports that finish, each alone on 2 cores (SolidCraft's peak memory):
  `TheHelmet.f3z` (82 MB, 1703 bodies) 499 s and 5.8 GB; `Linear_Motion_Hardware.f3d` (4 MB,
  67 bodies with threads) 432 s and 3.9 GB, so the file's size does not tell; `Inkjet
  Printer Prototype.iam` (87 parts placed, 21 with their history) 331 s and 4.8 GB.
- `document.certify_geometry {on}` is a new design setting, off by default: blends, corner
  patches and offset sheets are sampled, not proved. On or off made no difference to the two
  parts below.
- **A fillet that built in 0.52.0 is refused**: `Low speed shaft.ipt` (windmill set), Fillet2:
  "SMLib fillet: ... Fillet Corner Error: Unable to Compute Geometry". The part opens as its
  exact solid; it left `tests/starter.json`.
- `VE-151 LiftingLug.ipt` (2019 samples) measures an area 0.0010 % off its stored solid and is
  WITHIN TOLERANCE where it was exact.
- On the 5 percent sample the parts' verdicts are otherwise as on 0.52.0 (3 became EXACT, 1
  DIFFERS); every cached answer is asked again, so the first run is slow.

## SolidCraft 0.52.0 against 0.50.0

- Design document `solidcraft/75` (0.51.0 had 72 to 74). The plugin interface, the capabilities
  and what `plugin check` says of the zip are unchanged. A saved design is a zip container by
  default; `--save NAME.json` writes plain JSON.
- A document marked 69 still opens, and every feature of it is then saved with
  `least_face_piece_order: true`; one marked 75 has no such field.
- **A new sketch point on an existing free point is not made.** A point of `sketch.point`,
  `sketch.line`, `sketch.circle.center` or `sketch.arc.center_point` within about 1e-7 mm of
  an existing one takes that point: the id it would have had (`q12`, `c3.center`) does not
  exist, and a later constraint, dimension or hole naming it is refused ("unknown entity",
  "no point `c3.center` in the sketch"). `connect: false` makes the point; the script writer
  gives it on all four. Points are joined where the file joins them: by a named corner
  (`l1.end`) or a constraint. Reported: #24863.
- **A coincident constraint between two points of curves makes them one point.** Between
  points of lines, circles and arcs (`l1.end`, `c1.center`), at one place or apart, the call
  makes no constraint and answers `point`: the id that stays, the point of the curve made
  first, whichever side it is given on. Sketch commands still take the other id; `solid.hole`
  does not ("no point `c1.center` in the sketch"), so the script writer names a hole's points
  by the id that stays (`script::merged_points`). A point of `sketch.point` is not merged: it
  gets a constraint. Reported: #24862.
- **Parts exact on 0.50.0 that differ on 0.52.0** (13 after the fixes above): features
  SolidCraft no longer builds (a sweep with a corner in `KickPlate-B`, 5 files; a fillet, a
  revolve, three extrudes: "radial sector search", "not a closed solid", "relating the
  operands' entities failed"), a hole whose body departs by 0.001 % (`Cross Bar`), and a round
  edge that now projects into a sketch as an arc, not a circle, which shifts the ids of the
  circles after it (`AC02`, `pi-holder`).

## The corpus run: time and traps

### Where the time goes

- **The parts are short once their answers are kept**: the importer's two calls on a part take
  about 0.07 CPU s (median 0.009 s wall). What is left is the parts at the limit: on 2026-12-02
  16 of 17,716 took about 65 % of the phase's slot time, 6 of them on the plugin's route alone
  after the script route was TIMEOUT at once. A run does not start a route that ran out once
  (below): a timeout is paid once.
- **The assemblies are SolidCraft's time, not the importer's**: the importer writes a 10 MB
  design in 0.3 s; SolidCraft opens it in 6 to 8 s (reading and checking each part's STEP is
  nearly all of it, `--validation off` saves nothing) and the check's time follows the megabytes
  of design. A design whose answer is kept costs about 1 s, so a run is long only for the designs
  that are new or that the importer now writes differently. An assembly with constraints is
  opened once for the importer's proof and the check together (`--check-also`).
- **Measuring a large assembly design takes far longer than opening it**: the time is
  SolidCraft's mass integration, once per placed body (`--profile`: `solidcore mass_properties`).
  The check measures each part's STEP once and only as many placed bodies as fit (MAPPING.md
  "Checking an assembly").
- **Making constraints in an opening makes it 1.5 to 2.6 times as long** as a plain opening (not
  growing with the square of their count), and a refused constraint opens the design once more
  without it; after one refusal of such a design the constraints are not asked again
  (`MOST_REFUSED_MS`). An opening's time can be far above the 4 s per MB the check reckons.
- **One part can make an opening far longer than its size tells** (`element.iam`: 44.5 s of an
  81 s opening is one 0.69 MB spring with one helical spline face). The importer takes the
  opening's own time from the reply to a refused one and keeps a checkpoint before the
  sub-assemblies' constraints (MAPPING "Constraints and joints in the files of sub-assemblies").
- **Where run 52's 14 assembly TIMEOUTs go**: none is the importer's own work (`--no-run` takes
  0.1 to 19 s); every one is SolidCraft's time. One plain opening of a 30 to 160 MB design takes
  84 to 227 s wall and 300 to 1250 CPU s; an assembly with constraints costs two such openings
  plus the measure. One part alone can do it (a 0.8 MB cam shaft brought in as surfaces, 152 s on
  one thread, twice). A part SolidCraft refuses inside the design costs a whole opening more,
  because the importer learns it only by opening the design. A 9.6 MB wire with approximated
  faces takes longer than 300 s to measure alone, so assemblies placing it never reach their
  design.
- **Whether an assembly with constraints finishes depends on what earlier passes kept**, not on
  the time of its first opening: each pass keeps what it got (the first opening in one pass, the
  proof in the next).
- **More jobs do not cost more CPU**: the run is CPU-bound and an opening's helper threads take
  the free cores. Pinned to one CPU (`taskset -c 3`) an opening took 35 s CPU against 11 s: its
  helper threads (`step-checks`) want cores of their own; `RAYON_NUM_THREADS` changes nothing.
  The owner's limit is 6 jobs. So `--jobs 2` does not hold a run to 2 cores (one import
  through the plugin took 5.5 cores); `-p CPUQuota=200%` on the run's scope does, and
  `systemctl --user set-property --runtime SCOPE CPUQuota=...` on a running one. Times
  taken under a quota are not those of a free machine.
- What is left when nothing is asked: a part 0.074 CPU s, an assembly 0.3 CPU s, the check's own
  Python about 1 % of that.
- Each parts' run says where its time went: `seconds` in every row of `check-report.json` (the
  script route; `plugin.seconds` the plugin's), the phase's `started` and `seconds` in
  `check-report.run.json` (those of `--only-timeouts` in its `retries` entry), and one line in the report and the
  log: median, the share of the slowest 1 %, what the parts at the limit took.
- Each assemblies' run says where its time went (`work` in `check-assemblies.run.json`, last line
  of `check-assemblies.log`): the importer's calls apart (`write` = `--no-run`, `prove` =
  `--check-only`, `plugin` = `--as-plugin`) with each kind's CPU seconds (`os.wait4`: not those
  killed with it, so a killed importer's SolidCraft is missing). Compare CPU seconds: the wall
  time of a sample is its tail.

### Traps of the run

- **One run, no timeout pass** (owner, 2026-12-18): a part, an assembly or a Fusion stage of
  a file that has no result within the limit once is kept (`file-HASH.timeout` and
  `assembly-HASH.timeout` per route, `fusion-files/fusion-HASH.timeout` per stage, in
  `out/cache/BUILD/`: key over the path, the route and the file's size and time, not the
  importer) and the runs and samples after it do not start it: TIMEOUT "not started: ...",
  counted in the log's header (`N kept`) and in the summary. A timeout of a report written
  before this rule is kept the same way at the next run, without another attempt. What it
  costs: a file that only ran out because the machine was busy, or that a change made fast,
  stays TIMEOUT until `--only-timeouts` (the TIMEOUT rows of the last report, few jobs) or
  Inventor's `--retry-timeouts` (a whole run that starts every file) is run by hand, for a
  task about speed; a file that finishes there is off the list. A longer `--timeout` starts
  what a shorter one kept, and a new SolidCraft build starts a new cache.
- **A run's new timeouts are what to look into**: the files that had a result in the run
  before and are TIMEOUT now, by name with that result, in the summary, the report and the
  run's record (`new_timeouts`; `not_started` beside it). A TIMEOUT count is otherwise the
  kept files' and says nothing new. A change that rewrites every design asks SolidCraft
  everything again: its first run is the one whose new timeouts count.
- The marks of inputs are cleared once in a run, before its parts. (Cleared again before the
  assemblies, the marks the parts had just set were gone.)
- **A process the kernel ends at the run's memory cap is no answer.** Its silence (signal 9, no
  output) would read as SolidCraft's reply, a refusal or a difference kept in the cache. A
  child ended by a signal is TIMEOUT "no result: ... ended by signal 9 (out of memory at
  the run's cap?)", no answer kept, the file kept as after a timeout (`autodesk2sc` exits with 5
  when its `solidcraft-cli` was; docs/inventor/MAPPING.md "Checking an assembly"). Many such
  rows in a summary mean the cap or `--jobs` is too tight, not that the files got worse. To
  see one headless: `systemd-run --user --scope -p MemoryMax=150M -p MemorySwapMax=0 -p
  OOMPolicy=continue python3 tools/check.py FILE --jobs 1 --out DIR`.
  A run's own scope needs `-p OOMPolicy=continue` too: without it systemd ends the whole run,
  not the one file, and the results since its last write are lost.
- `tools/check.py` on an overloaded machine keeps files that are not slow: run on a machine
  that does nothing else, and take a new timeout of a busy run through `--only-timeouts`.
- **A timeout is paid in full in every run unless it is marked.** An input `solidcraft-cli` ran
  on alone for 80 % of the limit is marked (`out/cache/*/HASH.timeout`) and is TIMEOUT at once
  in later runs until the importer writes something else for it; `--only-timeouts` and
  `--retry-timeouts` try again.
  A part killed while many short rebuild rounds added up is not marked: the next run has those
  rounds kept and gets further, so a part can go from TIMEOUT to a real verdict with no change.
  The importer's own call on an assembly is marked at 80 % (`importer-HASH.timeout`, key over its
  arguments and the file's size and time, not the binary; the importer then exits 4, read as
  TIMEOUT). A part's plugin route is kept also when the script route left it no time.
- A TIMEOUT depends on the machine's load: a new timeout is first measured again alone
  (`--only-timeouts --jobs 2`) before it is called a regression. A part that builds more takes
  longer, and the plugin column's measurement shares the part's 300 s ("not known: timeout").
- **Fresh runs differ in the bodies measured** of large assemblies: which bodies `choose` takes
  follows the parts' measure seconds kept with their answers, which depend on the load of the
  run that measured them. To compare two versions of the check, give both a cache holding only
  the same parts' measures (`part-*.json`). TIMEOUT stays on the wall clock: compare TIMEOUT rows
  apart.
- **A second run in the same tree is not a time measurement** (the answers are kept per tree):
  compare times with `--no-cache` on both and read CPU seconds; beside a full run the same
  assembly ran 205 s once and past 300 s twice.
- **Replaying kept answers needs the importer that wrote them**: a change to the STEP text
  changes every key of the importer's cache. Build the importer of the run (`git worktree add
  --detach DIR COMMIT`, own target) and put a stand-in `solidcraft-cli` that exits 1 first in
  `PATH`, so that nothing missing is asked.
- **`tools/check.py FILE.iam` looks for the parts below the file's own folder** (`set_root`), so
  an assembly whose parts lie two folders up comes out with `part-not-found`. To check named
  assemblies as the corpus run does, call `check.assemblies_only` with the corpus as the top
  folder.
- **A design over the open limit keeps its refused parts**: `--refused FILE` (parts SolidCraft
  refused alone left out before the importer's first opening) saves an opening only for a design
  SolidCraft opens. A design over the 256 MB (MiB) open limit that drops below it without its
  refused parts ran SolidCraft on the whole design (2.6 GB, past 300 s) where the opening would
  have refused it at once; so the check gives no `--refused` when the `--no-run` report names
  `design-over-open-limit` (`check_assembly.write_refused`, tests/test_check_open_limit.py). A
  shortcut that changes what is opened must be checked for every way the opening it replaces
  could have ended.
- **At most 100000 placements**: SolidCraft walks a design's occurrence tree up to 100000
  placements (the root, the top occurrence and every occurrence where it stands, each placement
  of a sub-assembly counted with everything below it; also at most 64 levels) and stops there
  without a warning: the bodies further on are not in the design. The importer leaves the top's
  occurrences that do not fit out whole and names them (`occurrence-over-placements`).
  `inspect.measure {bodies}` takes at most 10000 names.
- **`inspect.measure {bodies: [...]}` refuses the whole call for one unknown name**;
  `{names_only: true}` costs nothing. **Body names in an assembly design are made unique per
  body from the import's own name**: each body of an import feature takes the first free name of
  `BASE`, `BASE (2)`, `BASE (3)`, ... over the design (BASE the product name), so the second file
  of a part of several bodies continues the numbers (`X (3)`, `X (4)`), never `X (2) (2)`; a part
  not measured alone still takes its names. The first placement of a component is plain, the
  others `NAME (top:1/sub:2/pin:1)` or, in some designs, `"NAME"@occ[10/15]`, NAME there with
  a backslash before each `"` (`"1/2\" Hex"@occ[285/727]`; before a backslash too, assumed:
  `check_assembly.placement_named`).
- **`solidcraft-cli eval SCRIPT --in DESIGN` measures every body after the script**, so a cheap
  question to a large design is no cheaper: `run SCRIPT --in DESIGN --results --json-out F`
  gives the commands' replies alone.
- **A design with a failed feature**: `eval` opens it and measures what was built
  (`timeline[].error` names them); `run --in` and `run` of a script with `file.import` fail ("N
  timeline feature(s) failed, so nothing was written"; `--allow-errors` writes the bodies). One
  part STEP SolidCraft cannot import fails that part's import feature; the design opens. A
  `file.import` whose importer returns such a design succeeds with `errors: 1`.
- **A solid that will measure without a volume says so when it is imported**: the import
  feature's `warning` holds "imported as surfaces: pcurves failed on 2 of 22 faces…" (also
  `defects` of kind `imported_as_surfaces`; `part-as-surfaces`). A part's stored solid may also
  measure without a volume (not closed or not consistently oriented): its placements cannot be
  compared.
- **A part whose STEP SolidCraft reads in other bodies than the stored solid has** is not
  compared in an assembly, but it counts as the bodies SolidCraft lists of it alone.
- **SolidCraft measures an approximated solid differently where it stands**: a stored solid
  with `tolerance_mm` 0.2 measured 1e-5 relative off its volume alone at its placement (area
  equal to 1e-14): its faces do not close exactly, so the boundary integral depends on the
  origin. The rule of the parts' check for such solids applies (MAPPING "Checking an assembly"
  3); an exact stored solid stays at 1e-6.
- **"What blocks" lists break ties by set order**, which changes with Python's hash seed:
  compare counts, not the order of equal ones.
- **Assembly lines must not go into `check-run.log`**: `tools/progress.py` counts a line that
  starts with a part verdict word as a part (they go to `check-assemblies.log`).
- The reasons "SolidCraft leaves faces of the stored solid out" and "... as an open body" stand
  on the same parts: their counts must not be added.
- The document route costs one more SolidCraft call per part with a reference (median 0.5 s
  when none is kept). A document that needs more than the time the script route left is "not
  known" and is tried again in every run.
- The `ms` in a cached `eval` answer are from the moment it was first asked, often a full run
  with every core busy.
- What SolidCraft itself does to the plugin shows only when the plugin itself runs (`--plugins-dir`,
  a script with `file.import`, and `run --allow-errors`: without it an import whose design has a
  failed feature looks like a failed import and is none).

## SolidCraft's own defects

### SolidCraft 0.45.0 and later: the defect reports

Repros and issue numbers in `~/.local/share/solidcraft-inventor-import-repro/reports/`
(`INDEX.md`; `RERUN-0.46.1.md` the last full rerun). What was fixed by 0.46.1 is left out here.
The repro files were run again on 0.68.0 (`solidcraft-cli eval FILE`, once each; "SolidCraft
0.68.0 against 0.62.0" has the list), and a line below says so where its own repro now reads
or builds. The rules were not looked for again on other shapes, and the STEP writer keeps
every way round them.

- **STEP import can return a closed body with a wrong volume and no error** (loop order of a
  cylinder face, #20527; a rod with a cross hole and a joined tube, "volume sign", #20530; a face
  crossing a closed spline surface's seam, #20528): never take a closed import as right without
  comparing its volume. 0.68.0 reads the repros of #20527, #20528 and #20551 with the right
  volume (57487.7945, 6284.9447 and 61818.8210 mm³).
- STEP import depends on order: the order of a face's bounds, of the faces in the shell, or
  where a cylinder's seam lies can decide between refused, right and wrong volume.
- A seam vertex a few times the stated precision off, towards the side the face's edge leaves
  into, makes the face refused ("loop across ... seam without a seam edge"); the other side is
  accepted.
- At most 4096 control points per B-spline. Rational nets are not extended past their knot range
  even within the file's tolerance; non-rational nets are. "UV trim on [0, 1]" comes from the
  edge's own parameter range. A loop running the wrong way gives "a face with several loops
  around its axis". The band and winding limits are not plain turn counts (spans per turn
  matter); a band that winds more than 64 turns is not taken.
- A closed edge whose vertex is not at its closed curve's start is refused for any end gap on a
  polynomial cubic ("spline seam endpoints do not coincide"), on a rational curve from about
  1e-7 mm; with the vertex at the start gaps up to 1e-3 mm pass.
- An edge on a closed B-spline across the curve's start whose first vertex lies 1e-13 to 1e-11
  (in parameter) from an inner knot but not on it: the whole solid is refused ("portable B-rep:
  knot multiplicity"). **Our writer snaps such vertex parameters onto the knot.**
- A torus face bounded by one loop without seam edges, the torus minus a disc, is read "turned
  over" with no mass; the disc side reads right. Torus faces that keep the handle want seam
  edges, as SolidCraft's own export writes.
- **Faces of a STEP solid left out, 0.72.1**: the solid comes in open, or closed and a face
  short, with the volume of what is left; only the remark or the face count says so. The ways
  round, one form each, are in `docs/inventor/MAPPING.md` (the uncertainty, slivers, smallest
  lines, seams). What SolidCraft refuses, each valid STEP: a line under 5e-5 mm on a spline
  surface whose parameter is its length; a vertex loop beside seams on a torus; an edge whose
  spline runs far out of the solid; a window across the seam of a closed net, across the ruling
  of a bend's rim vertex, or across the ruling a lens is cut on. Open: a lens torus with a major
  radius of 2.2e-5 mm ("UV trim on [0, 1], its edge on [5.9999, 6]"). `motor3+fan.ipt`: SMLib
  moves an edge's interval; not reproduced on a file of our own.
- **Stored solids that no way of writing makes whole** (looked at one by one, so do not start
  with the writer): vertices or edges far off their own surface (`SM1A9` 0.51 mm, `UB11123` 0.16,
  `Side Cover` 2.5, `2.ipt` 0.043, `Druckring 5°` 0.28); `sweep_sur` faces whose stored net of
  4 x 4 points is up to 0.034 mm off their edges, on strips 0.0009 mm wide (a member of
  `CENTERSTAGE_Off_Season_Fusion360.f3z`: "loop encloses no (u, v) area"; the sweep's recipe,
  not the net, would give the surface); a net folded over itself; edges stored twice with a
  face of no width between them (`robot.f3z`: closed, volume right, one face short).
- The thin flat ring turned over (#20514); a loop of two edges on one line where the faces of
  each edge are tangent is refused ("contradictory edge orientations" or "loop encloses no (u,
  v) area"); paired there-and-back it imports.
- One closed B-spline curve split into edges whose last piece is under about 5 to 10 % of its
  span gives "one bound"; `SURFACE_OF_REVOLUTION` and `DEGENERATE_TOROIDAL_SURFACE` bands try
  only their quarter lines for a seam (the same band as a `SPHERICAL_SURFACE` reads).
- A closed B-spline surface over several close turns of a wire, cut at a grazing angle, loses
  its face ("an edge lies N mm off") or stalls; #20575's `-hang-b` returns as surfaces on later
  builds, not closed.
- Fillet and chamfer size limits (#20515), status-1001 fillets (#20516): many refusals depend on
  order or on how the same body was made (`solid.cylinder` against an extrude), on a 0.01 mm
  move, or on one side and not its mirror image ("Unable to Make Topology", "the trim leaks",
  "the trim at the creases", "Unable to Process Rollover", "Corner Geometry Computation
  Failure"). A fillet on the cone-to-plane edge of a revolved ring segment fails or builds by
  the revolve angle with no pattern, and the failure shows only at the next feature.
- `solid.chamfer` checks its size per feature (refused together, built as two); a chamfer whose
  contact line runs into a boss cuts the full wedge under the boss (by design, SolidCraft
  #4055); built after the chamfer, the boss gives Inventor's stopped chamfer.
- A fillet can leave its own body unmeasurable with no timeline error (#20531): `eval` then has
  `bodies[].error` and no `volume_mm3`, every later feature is refused with an error about the
  body (so the first refusal is not always the feature at fault), and `total` leaves the body out
  silently. `autodesk2sc` finds the fillet and leaves it out with a loss.
  `solid.mirror {"features": [...]}` replays a fillet on the reflected body and can leave such a
  copy; `solid.mirror {"bodies": [...]}` gives a measurable one. The five own repros of #20531
  build a measurable body on 0.68.0.
- `sketch.create {"plane":{"face":pt}}` stores the face's plane as held at that moment, rounding
  noise included (up to 4e-11 rad after a flush join); a document's face sketch keeps its stored
  plane. The script's solver moves points by up to 1e-9 mm from 9-decimal inputs. A cut meeting a
  floor tilted 2e-11 to 1e-7 rad fails "would remove all of Body1"; a revolve and a cut from one
  sketch fail "resolve_proto_edge" when one arc end is 1e-9 mm off its circle (#20533). Read a
  face's plane: `sketch.create {"face": pt}` then `document.inspect {"sketch_counts": true}`.
- Sketch constraints are applied when a document is opened, so a document is not fully taken as
  drawn; one shared end point at a kink and two end points at the same place give different
  fillet results.
- An extruded cut followed by an overlapping revolved cut can fail in the boolean ("no single
  nearest point"); revolve first builds.
- **The two writers can disagree on one part**: features refused or left unmeasurable in the
  script and built in the document, with the bodies before them equal to 1e-8 mm³ (`bar.ipt`
  `Fillet1` once; `WA01.ipt` `Extrusion30`; `Cycloidal gear 02.ipt` `Fillet2`, where the
  script's own command on the document's body builds: the body, not the command). What differs
  in the bodies was not found. To make such a pair: `autodesk2sc PART -o DIR` leaves the script
  as the retry loop ran it; put the feature's command back and cut after it; cut the document of
  `--emit document` after the same feature; `solidcraft-cli eval` both, and both once more
  without the feature.
- **Refused fillets on a body equal to the file's**: of those, a few build by one command per
  edge in the file's order or with `tangent_chain: false`; most build nothing tried (`turn:
  swept`, reversed order). Causes: the round is wider than a face beside it and Inventor lets it
  run on over the next face; corners where rounds meet; the blend surface or its trim; the
  result fails SMLib's check. One command per edge is **not** the same body in general (where
  the rounds of two edges meet, the order decides), so the importer uses it only after measuring
  against the file's body (MAPPING.md "A fillet SolidCraft refuses, asked for another way").
  Repro scripts per reason in `~/.local/share/solidcraft-inventor-import-repro/fillet-refused/`:
  0.68.0 builds 14 of the 23 ("SolidCraft 0.68.0 against 0.62.0").
  Refusals "is where N edges meet", "edge is smooth", "there is no body" and "no edge at" stood
  on a body already not the file's and say nothing about the fillet. `Exhaust.ipt` `Fillet1`
  ("no edge at" on an equal body) is ours: after an earlier loss rule 2 puts the point where the
  body has no circle. Not fixed.
- **`solidcraft-cli eval` silently ignores unknown parameter keys** (`solid.cylinder
  {"center": ...}` built at the origin); only `run --param-check strict` reports them.
- `solidcraft-cli run --results --allow-errors` still stops at the first failing step (exit 1,
  nothing on stdout). `solidcraft-cli eval` of a design with a failed feature exits 1 with the
  report on stdout (`--allow-errors` exits 0): a tool must not take status 1 for "no answer".
- A stall in the STEP reader against one in `mass_properties`: tell them apart with `run --in
  F.step --save x.sc --quiet` (import only) or `eval --profile`. `gdb` and `perf` cannot attach
  on this machine (ptrace_scope 1, perf_event_paranoid 4).
- Headless edge picks: `model.edges {"body": NAME}` in a script run with `run --results
  --json-out` lists each edge's midpoint and its two faces.
- A nightly's tag can predate a merge it is announced with: check `gh api
  repos/.../compare/MERGE...TAG` before taking a fix as released.

## Assemblies

### Assemblies: what SolidCraft and the plugin interface allow

**The limit first: an importer reads only below the folder of the file the user opens.**

- `source.read`, `source.size` and `source.resolve` take a path relative to the folder of the
  imported file, with `/` between names, sub-folders included (names with spaces and umlauts
  work). Refused: `..` anywhere, `.`, an absolute path, a symbolic link ("links are not
  followed"), a name that starts with a dot (below). `\` is not a separator (tested on Linux
  only).
- **A refused call ends the import even when the plugin catches the error** ("permission
  denied: input_folder: ../up.txt is not a plain path inside the folder"); the host keeps the
  first refusal of a run and fails the import with it when the plugin returns (`evaluate` errors
  are "for that call only"). The same for `source.read` of a file that is not there. So: never
  ask for a path with `..`, and ask `source.size` or `source.resolve` (they answer none for a
  missing file) before every `source.read`.
- **A file name that starts with a dot ends the whole import**: `source.read` of `.5 inch
  bearing.ipt` is refused as "not a plain path" (FRC robots name parts by inch sizes). Such a
  name is never asked (`finder::plain_path`, also in the command line's `DiskSource`): the part
  is `part-not-found` with the advice to rename it or use the command line.
- No way to list a folder or to search by name. `source.resolve` gives the path as the folder
  spells it: the path itself when it exists, else the one file in **that** folder whose name
  matches ignoring case; folder names must be spelled exactly (matters on Linux and macOS), two
  files that differ in case only → none, a name in another folder → none. `source.size` and
  `source.read` do not ignore case.
- An importer cannot have folder grants: `runtime.permissions.files` (and `command_groups`) in
  an importer is refused by `plugin check`, also with `commands@0.2`.
- A file SolidCraft opens through a plugin must be a regular file ("not a regular file" for a
  symbolic link); hard links in a scratch folder work for a measurement that needs a folder
  without one file.
- About 28 % of the corpus assemblies are complete on disk but keep some files outside their
  folder (a `Parts` folder beside `Assemblies`, a library): out of the plugin's reach.

**The permission.**

- Manifest: `"runtime": {"permissions": {"input_folder": true}}`. `plugin check` has no
  complaint; `plugin.install` (dry run too) shows `permissions.input_folder: true`; the approval
  hash changes. One approval for the plugin, not per folder or per import, bound to the package
  hash, so a new build needs `approve` again.
- Headless the approval is `plugin.install {path, approve: {input_folder: true}}` (with
  `--keep-plugin-approvals` it stays in `DIR/.grants`). Installing over an installed plugin
  needs `"replace": true`; the parameters are `path`, `approval`, `archive`, `replace`,
  `dry_run`, `approve`.
- **`solidcraft-cli run` uses the app's approvals only with `--keep-plugin-approvals`**:
  without it a plugin installed and approved earlier runs with nothing approved, so the importer
  fails on every part. The batch scripts pass it; a test installs with
  `--keep-plugin-approvals exec plugin.install {path, approve: {input_folder: true}}` and runs
  with the same flag.
- Without the approval every `source` call with a path other than `""` ends the import ("reading
  a.txt beside the imported file needs the input_folder permission"), even for the opened file's
  own name and even when the plugin handles the error. **The mapping file therefore makes every
  part import need the approval**: `source.size("inventor-import.json")` counts as reading beside
  the file. With `file_properties` = `none` (no mapping file is asked) a part imports without
  it; an assembly ends at its first part file.
- **An importer cannot know whether it has `input_folder` without losing the import**: options,
  `file-info`, `source.*("")` and the `evaluate` session are the same with and without it
  (`plugin.grants` in `evaluate` is refused softly); an importer has no `commands`, no
  environment, no manifest echo. No soft probe exists (feature request 22).
- Who lacks the approval (from SolidCraft's docs and Install dialog code, not tried in the app):
  the app's Install approves everything the plugin asks for, with no box to leave one out, and
  Preferences > Plugins has no approval controls; so only a plugin copied in by hand, one
  revoked, a headless install without `approve`, or `run` without `--keep-plugin-approvals` runs
  without it. The way back is Install plugin… with the zip again.

**Limits when reading.** A chunk is 1 byte to 1 MiB ("source.read chunk (1 byte to 1 MiB)").
All files of one import together: 1 GiB ("source: more than 1 GiB read in one import"; a
700 MiB file reads in 0.5 s, `source.size` of a 3 GiB file answers). No limit on the number of
files or calls seen (500 files read in 0.3 s, 20000 `resolve` calls pass). The loss report is at
most 1 MiB ("the importer's loss report is larger than 1 MiB") and has the fields `summary`,
`items`, `details` only. An assembly converts each part once, writes it out and frees
it. Of the assemblies a plugin can read whole, half
have at most 4 files, 90 % at most 18, a few more than 500 (largest 1485); none near 1 GiB.

**Components and occurrences in a design document** (beyond "A part as one component" above):

- `components: [{id, name, parent}]`: `parent` is the id of the component it belongs to (0: the
  design). A feature carries `component: id`.
- `occurrences: [{id, component, parent, name, transform, grounded}]`: `parent` is the
  **component** the occurrence is placed in (0: the design), not an occurrence. A part placed
  several times is one component with several occurrences; a sub-assembly is a component without
  features whose child occurrences have it as `parent`. A component's `parent` need not be the
  component an occurrence of it stands in.
- **`transform` is four rows that are the images of x, y, z and the translation**
  (`[[xx, xy, xz, 0], [yx, yy, yz, 0], [zx, zy, zz, 0], [tx, ty, tz, 1]]`, mm): the transpose of
  the row-major matrix that `occurrence.move {to_matrix}` takes and that the Inventor file stores
  (FORMAT "Occurrences"; cm there). Written the other way round every turned part is turned the
  wrong way and nothing is refused (the transpose of a rotation is a rotation). Transforms
  compose down the tree like `Placement::then`.
- A transform that is not a rigid motion is refused when the design is opened ("damaged design:
  an occurrence is not placed by a rigid motion within 1e9 mm"): a mirror and a scale both; 1e-7
  off orthonormal passes.
- `grounded: true` on several occurrences, also on one of a part placed elsewhere ungrounded, is
  kept.
- `inspect.measure` lists one body per placement in world coordinates and names the **first**
  placement of a component by the plain body name and every other one `BODY (top:1/sub:2/pin:2)`
  (the path of occurrence names from the top): match bodies by place, not by name alone.
- Commands: `component.create {name, parent?, grounded?}` (the first part of a design is
  grounded by default), `occurrence.copy`, `occurrence.move {occurrence, to_matrix | matrix |
  translate, axis, angle}`, `occurrence.ground`, `occurrence.reparent`, `component.list`,
  `assembly.mass_properties`, `occurrence.properties`, `assembly.bom`, `component.insert_design`
  (a linked `.sc` file; not usable from an importer, which returns one design).
- **How SolidCraft's own STEP import structures an assembly**: one component named after the
  file, grounded, holding **one** import feature for the whole file (`type: "import"`,
  `components`, `inserted`); below it the root product and one component per product (a
  repeated part one component with an occurrence per placement), none grounded; all placements
  held by one rigid group (`assembly.rigid_groups: [{id, name, component, members}]`); the
  document also gets `body_components`. A hand-written document of that shape with one import
  feature per part component opens and measures; it needs no `body_components`.
- **Linked designs** (measured on 0.49.1, design format 68): `links: {COMPONENT: {feature, path,
  file_sha256, inherited | step_names}}` and an `import` feature with `file`, `step_blob`; the
  path is stored relative to the design's folder. A `.sc` link saved with bodies holds a STEP
  that SolidCraft re-exports from the linked design, and that round trip changes bodies (area up
  to 1.2e-4, a part without volume, joints losing their face); saved without bodies each linked
  design is evaluated, exported and imported again on open (slower). A STEP link
  (`file.insert_step {link: true}`) keeps the file's own bytes and the bodies exact. A linked
  design is one component with all its bodies; a linked sub-assembly keeps none of its
  components, occurrences or joints. `component.extract` and `component.replace_with_link`
  refuse an import component. In an importer's document a relative link path is taken against
  the process's working folder, not the imported file's, and an importer knows no absolute path.
  On the 12 assemblies timed no link saved time or memory over the single design.
- **Where an opening's time goes for an import feature**: opening runs `step.import`; the first
  `inspect.measure` holds the imported parts' check (`import step.check`), the mass properties
  (once per placed body) and the bounds. A headless `file.save` of a design with an import never
  keeps the model cache (`cache_not_saved`: "an imported file's parts were still being
  checked"). Nothing is reused between two designs with the same STEP text, between runs, or in
  one session.
- **A STEP file's uncertainty** (`UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(u), ...)`) is
  SolidCraft's modelling tolerance for that import. An edge whose gap to its face is above u gets
  a tolerance of its own (the warning "N edges lie off their faces' surfaces by more than u mm
  ... (up to G mm)"), and such a body is slow at every later step and a bad partner for a
  boolean (a cut on such an imported body doubled the volume on 17 corpus parts). The gap is
  three times the distance of the edge from the face at a few even points of the edges as
  SolidCraft has split them (16 pieces gave its number to 10 digits on 6 of 7 parts), and the
  threshold is sharp. Since 0.72.1 the warning gives the distance itself, a third of that
  gap (5 imported solids on 0.68.0 and 0.72.1: 1.177e-2 against 3.925e-3 mm, the same solids),
  and counts beside it the edges from 3.33e-3 mm on. Its own export writes its largest gap as u. A u above the shortest edge is
  not taken ("read at ...": a quarter of that edge), and a u near the smallest edge can give
  another body. An exact body measures the same with any u; the area of a body with gaps moves in
  its 6th to 7th digit with u. MAPPING.md "The uncertainty written".
- **SolidCraft refuses every cut and join on a body with an edge tolerance above 500 times u** ("SMLib's
  check refuses the result (the first operand already fails it)", `SmBrep::Test #59 Tolerance ... offset=0.0127,
  tolerance=0.005`): with u = 1.E-5 a body with gaps above 0.005 mm. Before calling such a refusal
  SolidCraft's, write a larger u: Case Top of `Dial Caliper Case.f3d` builds with every u from 1.E-4 to 0.028.
  Not for every body: some that SolidCraft reads as they are it then heals, and names so (`90065A113` of
  SmartSpin2k's `Case_Revision 1 v19.f3d` with 3 · d / 100). So a Fusion history is asked with its base features'
  solids at 3 · d / 100 only after that refusal (`step::write_operand`, `History::with_raised_bases`).
- A u at or above the size of one thin face reads the body open or with another volume (a band
  0.001 mm wide, a nearly flat cone, a degenerate torus); faces on a closed spline surface broke
  at u from 1.5E-4 to 0.01 ("seam edit left a trim crossing the base period"), yet a loft body
  with such faces needed its raised u for a later loft to build; no number found tells them
  apart (MAPPING.md "Thin faces"). Method: rewrite the one header line of our STEP with u stepped
  up and `eval` each; `model.faces {"body": NAME}` gives per-face areas to find the face that
  moved. Measure edge gaps after the bodies, only up to the u in sight, and from points, not
  spline distances (`distance_from_curve` of a spline samples the whole curve per call: 30x the
  reader's time). SolidCraft's mass properties can be off on their own: `14-20x0500_bhcs.ipt`'s
  25 faces sum to neither measure.
- No effect on an opening's time: `FILE_NAME` and `FILE_DESCRIPTION`, the AP242 schema name,
  `FACE_OUTER_BOUND`, numbers as `0.0`, pcurves with `SURFACE_CURVE` and `SEAM_CURVE`, seam edges
  written or left to SolidCraft. Its export writes a `DEGENERATE_TOROIDAL_SURFACE` as a spline
  surface (not the same area).
- SolidCraft keeps what it read of a STEP file, by the file's hash, in
  `$XDG_DATA_HOME/solidcraft/imports/*.sc`: a second `eval` of the same text shows no import
  spans. Time an import with data folders of its own (fresh `XDG_DATA_HOME`, `XDG_CACHE_HOME`,
  `XDG_CONFIG_HOME`, `XDG_STATE_HOME` per call), one process at a time: the mass properties run
  in parallel, so times taken beside other work do not compare.

**Joints and constraints.**

- In the document under `assembly.joints`: `{id, name, kind, a: {occurrence, snap}, b:
  {occurrence, snap}, values, limits, offset, offset_xy, angle, constraint?}`; a snap is a face by
  name and pick point (`{type: "face_center", pick, face: "F3:+z", x}`) or a datum (`{type:
  "plane", plane: {type: "datum", datum: "o:10/origin/XY"}}`).
- `joint.create` kinds: rigid, revolute, slider, cylindrical, pin_slot, planar, ball, and the
  relations parallel, perpendicular, angle, point_on_plane, point_on_line, line_on_plane.
  `joint.as_built {type, a, b}` ties two occurrences where they are. Motion links: `joint.gear`,
  `joint.rack_pinion`, `joint.screw`, `joint.cam`, `joint.motion_link`. `joint.rigid_group
  {occurrences}`.
- `assembly.constraint.create {type, a, b, offset?, angle?, flip?}`: mate, flush, distance,
  concentric, insert, parallel, perpendicular, angle, tangent, point_on_axis; each is kept as a
  joint of the kind the rule needs (a mate: `kind: "planar"`, `constraint: "mate"`). Insert needs
  two round edges and tangent a planar and a round face. **Creating a constraint moves `b`** to
  fulfil it, so the check of an assembly must run after the constraints.
- Inventor's kinds against SolidCraft's: mate (planes; axes; points) → `mate`; `concentric`;
  `point_on_axis` or relation `point_on_plane`; flush → `flush`; insert → `insert`; angle →
  `angle`; tangent → `tangent` (plane and round face only); symmetry → none (loss item); motion
  → `joint.gear`, `joint.rack_pinion` (between joints that turn; Inventor relates faces);
  transitional → `joint.cam` perhaps (loss item); the five joints → `revolute`, `slider`,
  `cylindrical`, `planar`, `ball`; grounded → `grounded: true`.
- **Tangent of two round faces: refused** (0.68.0, two cylinder walls as `face` or as `circle`:
  "tangent needs a planar face and a round face"). `distance` between two walls as `face` was, on
  0.49.1, a `planar` joint between face-centre frames. Never write either for a round pair (feature
  request 24 stands).

**Construction geometry in a component**:

- A construction plane, axis or point is a feature with `component`: `construction_plane`
  `{plane: PlaneRef}` (fixed: `{type: custom, plane: {origin, x_dir, y_dir}}`),
  `construction_axis` `{def: {type: two_points, a: {type: point, p}, b: ...}}` (also
  `through_face`, `normal_to_face`, `two_planes`, `edge`), `construction_point` `{def: {type: at,
  point: {type: point, p}}}`. Each placement of the component shows it moved by the placement.
- **`construct.plane {refs: [{plane: ...}]}` picks `construct.plane.offset` and wants an
  `offset`; with `offset: 0` the plane is saved as an offset of a custom plane with a new
  parameter `d1`.** Writing `custom` in the document makes no parameter.
- **Names**: a command refuses a construction plane whose name any feature of the design has;
  axes and points have no such rule. A hand-written document with two features of one name opens
  without a word, and then hiding by name is ambiguous: write unique names (`copy_name`'s rule:
  `X (2)`, `X (3)`, `X)` → `X)(2)`).
- **Hidden** construction items are the document's `visibility.hidden_origin` (by name,
  design-wide; the object may hold that key alone).
- **Hidden occurrences** (0.54.1) are `visibility.hidden_occurrences`: a list of paths, each
  the occurrence ids from the design down (the top occurrence first); a path hides that
  placement with all below it. `browser.visibility {visible: false, paths: [[ids]]}` makes
  it. `solidcraft-cli eval` and `inspect.measure` still give the hidden bodies.
- **Sketches** (0.54.1): a sketch that a feature of the design uses is hidden, any other is
  shown. `visibility.hidden_sketches` and `visibility.shown_sketches` (feature ids) overrule
  that per sketch; an id that names no feature is ignored. `document.inspect` gives each
  sketch's `visible`: the headless way to check. `browser.visibility {visible, items}` is the
  command that makes the lists.
- **As commands, fixed and without a parameter** (0.54.1): `construct.plane.three_points {a,
  b, c, name}`, `construct.axis.two_points {a, b, name}`, `construct.point {refs: [point],
  with: {name}}`, each point `{type: point, p}`; saved as `plane: {type: three_points}`, `def:
  {type: two_points}`, `def: {type: at}`. In a part's script they land in its component.
  `browser.visibility {visible: false, items: [names]}` writes `hidden_origin`.
- **Names the commands do not take**: `construct.plane*` refuses `Top`, `Front` and `Right` in
  any case, as it does `XY`, `XZ`, `YZ` ("reserved for an origin plane"), and
  `browser.visibility` reads an item of digits only (`"4"`) as the feature with that id: it
  hides another item without a word, or refuses when that feature cannot be hidden.
  `work_name` counts both as taken (`TOP (2)`, `4 (2)`).
- To see where an item stands headless: `browser.find {kinds: ["construction"]}` (one match per
  placement, with its path), then `select.set {items: [{type: plane | axis | construction_point,
  name}]}` and `selection.get` (world geometry). `select.set` takes no `path`: it gives one
  placement, not always the first.

### Assemblies in the plugin

Measured with the real plugin headless (memory by a probe build's `memory_size(0)`).

- **Time** is SolidCraft's: the import of the parts' STEP texts (the timeline's `ms` add up
  to the whole opening; placing 550 occurrences costs nothing that shows), 0.2 to 4.6 s for
  each megabyte of STEP text, once in the check (twice when a part is refused) and once
  when the returned design is opened.
- **One part's STEP that SolidCraft does not finish importing costs the whole assembly, in every
  route**: neither its size nor the work counted for it tells it beforehand, the plugin cannot
  end an `evaluate`, and without the check the returned design does not open either
  (`Screw_M3x5mm_4.ipt`; since written in half turns, "Winding faces" above).
- **wasm and native write the same STEP text in most parts, not in all**: some import features
  differ in the last digits of some numbers (up to 2.8e-14 mm). Compare designs of the two by
  components, occurrences, transforms and the bodies SolidCraft counts, not by their bytes.
- **The plugin's memory is not what it uses**: `memory_size(0)` (the linear memory, never
  shrinking) was up to 1.5 times the most the allocator held at once: memory freed by a large
  part is not always used again by the next. A part grew it by up to 0.6 of what it took over the
  memory it already had. The inkjet printer's assembly needs 167 MiB.

### Assemblies: constraints in a design

- **How they are held**: `assembly.joints: [{id, name, kind, a, b, values, limits, offset,
  offset_xy, angle, flip?, constraint}]`, one joint per constraint: `kind` planar for mate and
  flush, revolute for insert, cylindrical for concentric; `constraint` the rule's word. A side is
  `{occurrence, inside?, snap}`; `snap` `{type: "face_center", pick, face?, x}` or `{type:
  "circle_center", pick, face, end, x}`, **`pick` in the component's own coordinates**;
  `face`/`end` are SolidCraft's face names, left out where an imported body's face has none (a
  pick alone resolves at open). `values` are the joint's free values (planar: x, y in a's frame
  and the turn; revolute: the turn; cylindrical: turn, slide).
- **Commands**: `a`, `b` as `{occurrence, path?, face | circle: [x, y, z] world}`. A part in a
  sub-assembly placed twice needs `path` (occurrence ids from the design's root, the last the
  occurrence itself): without it the first placement is taken. Saved as `occurrence` = the
  sub-assembly's occurrence and `inside: [the part's occurrence]` for a later placement, the
  part's occurrence alone for the first. `circle` takes a point on the wall or rim of a
  **cylindrical** face: a rim between a cone and a plane is refused ("joint origin: no
  cylindrical face there"), and `insert` on two planar faces is refused.
- **Signs**: mate and flush `offset` = the distance from a's plane to b's along a's outward
  normal (`dot(o_b − o_a, n_a)`), the same number Inventor stores; their orientation is strict
  (a mate on faces that look the same way conflicts by 180°). Insert `offset` is along a's end
  face's outward normal; `flip: false` takes the orientation the parts have, `flip: true` the
  other. Concentric (`flip` left out) also takes the orientation the parts have.
- **Opening a design re-solves its joints**: `values` decide where b stands; a transform that
  disagrees with a joint is moved to the joint's place. **A rigid group holding the occurrences
  wins**: nothing moves at open, a joint that disagrees is listed in `joint.list` `conflicts`
  ("off by 5.0000 mm and 0.000° from the placement the other joints give"), and the document
  opens without error. A grounded b behaves like the group; with both parts grounded the
  conflict reads "both its parts are grounded (a, b), so it can move neither" (0.52.0).
- **Creating a constraint where the parts already are moves nothing when they are held**: the
  joint gets SolidCraft's own `values` for that placement, and one that does not hold is still
  made, with a conflict naming it. So the importer makes each constraint on the design as
  written (group in place), keeps the joints without a conflict as SolidCraft saved them, and
  nothing moves at open.
- **Trap: the rigid group does not hold a part inside a sub-assembly while constraints are
  made**: a mate on a part of a sub-assembly's second placement moved that part, with the group
  in place; the conflict was reported against the group. Grounding the part holds it. So every
  occurrence is grounded while the constraints are made, and the design keeps its own flags.
- **Trap: a `face` pick snaps to the nearest face**, so a point on an edge or off the face takes
  the face beside it: pick inside the face.
- **Trap: a joint made without a conflict can conflict when the saved design is opened** (a pick
  half way between two rims). A concentric whose side b is on a body whose faces have no names
  is saved as `{type: circle_center, pick, x}` without `face`/`end`, and at open SolidCraft takes
  the rim nearest to the pick. A pick half way along the wall is a tie that SolidCraft broke
  otherwise at open than when it made the joint (the other rim: the wall's length and 180° off).
  `doc.open` of the document just saved in the same run did **not** show the conflict; `run --in`
  of the design as written did. So the importer picks a quarter of the way between the rims and
  proves the joints by opening the design as written once more (MAPPING "the proof at open").
- **A refusal repeats on every placement of the same part** (a round face SolidCraft does not
  take as a cylinder: no `cylinder` in `model.faces`); the importer does not ask again a
  constraint with a round side on the same spot of a part it was refused on.
- **A refused command ends the whole run** (`error: step N (assembly.constraint.create): …`,
  nothing written; `--json-out` holds the replies before it). A refusal costs one more opening
  without that constraint.
- **Ids**: SolidCraft gave a new joint the id of the existing rigid group; the importer
  renumbers the joints it copies above every id of its document.
- **Time**: making N constraints grows with N² (each re-solves the rest): 100 mates in a chain
  0.36 s, 1000 in 53 s. Opening a document with 1000 joints held by the rigid group: 0.2 s. So
  the cost is in making them, not in opening.

### Assemblies: angle and tangent constraints

- **Angle**: saved as a joint of kind `angle` with `angle` in radians: the angle between the two
  sides' frame z, b's reversed unless `flip: true` (a planar face's z is its outward normal, a
  `circle`'s the way out of the round end nearer the pick, an `edge` pick's the `z` given;
  `joint.inspect` shows `frame`). Faces 30° apart: 150 and 210 hold with `flip` false, 30, −30
  and 330 with `flip` true. So the angle has **no sense**: v, −v and 360° − v are the same
  constraint. The same on two axes, a face and an axis, two straight edges. Several angle joints
  between the same two parts add up without trouble.
- **Tangent**: saved as `line_on_plane` (`constraint` tangent); only a planar face and a round
  face given as `circle`, in either order. Refused: two round faces as `circle`, a sphere's wall;
  `distance` between two axes ("distance needs two planar faces, or a planar face and a point").
  Two round faces given as `face` are made but are no tangent ("Tangent of two round faces"
  above). `offset` is the gap; the joint keeps `offset` = gap + radius and `exprs.offset` the
  gap. It holds when the axis lies gap + radius from the face along its outward normal; `flip`
  changes nothing. An inside tangent holds with the gap −(2r + Inventor's gap).
- The importer asks both senses of each (flip false and true; the two gaps) and keeps the first
  without a conflict, as for an insert's offset.

### Assemblies: joints

- **`joint.create`**: `type` rigid, revolute, slider, cylindrical, pin_slot, planar, ball (and
  the relations), `a` and `b` origins, `flip?`, `offset?`, `offset_x?`, `offset_y?`, `angle?`,
  `values?`, `limits?`, `name?`, `quiet?`. Beside it `joint.as_built`, `joint.limits`,
  `joint.edit`, `joint.inspect` (each side's `frame`: origin, z, x in design coordinates),
  `joint.list` (conflicts).
- **An origin can be a bare frame**: `{occurrence, path?, point: [x, y, z], z: [..], x: [..]}` in
  design coordinates takes the frame exactly as given; nothing has to lie on a face or an edge.
  Saved as `snap: {type: "point", point, z, x}` in the component's coordinates. A part inside a
  sub-assembly is given with its `path` from the design's root.
- **Frames**: without `flip` b's z is set **against** a's and b's x on a's at angle 0; with
  `flip: true` the two frames are equal. `offset` is b's origin from a's along a's z, `offset_x`
  and `offset_y` across it in a's frame (saved as `offset_xy`); a rigid joint has `angle` (b's x
  from a's about a's z) and no values.
- **Values** (saved in radians and mm): revolute `[angle]` from a's x to b's x about a's z;
  slider `[distance]` along a's z; cylindrical `[angle, distance]`; planar `[x, y, angle]` of b's
  origin in a's frame; ball three angles. With both occurrences held the values asked for are
  ignored and **solved where the parts stand**; a joint whose fixed freedoms do not fit is made
  all the same and listed in `conflicts`.
- **Limits**: `limits: [[min, max] | null, ...]`, one per value, in degrees and mm (saved in
  radians and mm). **A joint limit has two ends, on every route**: an end left out or `null`
  inside a pair is refused ("a joint value must be a number or an expression"); `limits:
  [{"min": -10}]` is taken without a word and saved as `[null]` (an unknown form is dropped
  silently: never pass one); `joint.limits {joint, min}` alone: "give both `min` and `max`, or
  neither to clear"; a document with `[[-0.17, null]]` does not open. Min above max and a number
  beyond ±1e9 are refused. A pair is obeyed (`joint.drive` past it is `held`). A value outside
  its limits is moved to the nearer limit (warning) and the joint conflicts when the part is
  held: the importer passes limits only when the joint stands inside them. **Feature request
  28 (not sent):** a limit with only a minimum or only a maximum, as Inventor's joints have it;
  today such a limit is left out and named.
- **Refused**: both origins on one occurrence ("a joint needs two different occurrences ...").
  The step is named as for a constraint.
- **Replies**: `joint` (its id), `name`, `conflicts` (of every joint made so far: match by id),
  `warnings`.
- Joints beside the importer's rigid group, made where the parts stand and opened again: no
  conflict, no occurrence moves; several joints between the same two occurrences are fine.

### Assemblies: what `evaluate` allows for joints

- **`evaluate` runs five commands** (above); `assembly.constraint.create`, `joint.create`,
  `joint.list`, `joint.inspect` and `file.save` are PermissionDenied. **Unlike a refused
  `source` call this is soft**: the next call answers and the import ends normally, but there is
  nothing to ask for. `document.inspect` says nothing of joints, rigid groups or conflicts.
- **A staged design's joints are not solved when it is opened**: the bodies stand at the
  document's transforms; after `timeline.roll_to {}` they are solved. With the rigid group
  nothing moves either way. `roll_to {}` cost 3 s on the 7 s opening of `Engine.iam` (nothing
  imported again).
- **Unknown fields are ignored** by these commands; `inspect.measure` takes `bodies` (names),
  `names_only` or `items` (one or two faces or edges by `body` and `index`: lengths, centres,
  distances; 6 ms on a 508-face body, where measuring that body takes 1.7 s and `model.edges`
  4 ms but 346 KB of answer).
- **Body names**: a feature's `body_names` given in the document are kept, so a stand-in design
  of boxes measures by names of its own.
- **The tie case** (the pick half way between two rims): with the rigid group or with both sides
  grounded `joint.list` lists the conflict and nothing moves; only with no rigid group **and**
  nothing grounded does a part move. In `evaluate` the same: staged with nothing held,
  `roll_to {}`, measured, the part moves. So a staging of the design as handed over (group in,
  file's flags) would **not** catch the tie; a staging with nothing held does.
- **Joints made from frames are saved as the frames**, so a plugin can write them itself
  (MAPPING "Assemblies: joints in the plugin"). A side in a sub-assembly: two levels placed twice
  (`top > S:1, S:2 > T:1, T:2 > bar:1`), `joint.create` with each `path`: `[S:1, T:1, bar]` →
  `{occurrence: bar}`, `[S:1, T:2, bar]` → `{occurrence: T:2, inside: [bar]}`, `[S:2, T:1, bar]`
  → `{occurrence: S:2, inside: [T:1, bar]}`, `[S:2, T:2, bar]` → `{occurrence: S:2, inside:
  [T:2, bar]}`.
- **A ball joint's values** are z-y-z turns of b's frame in a's; with the two z axes on one line
  SolidCraft saves half the turn as the first value and half as the third (25°, 0, 25° for 50°).
- **A joint's free values are no part of whether it holds**: with the rigid group a changed
  first value is no conflict and is saved back as the true value; a changed rigid offset moves
  the part. So a stand-in design proves the fixed freedoms only, as `joint.list` does.

### Assemblies: several parts' histories in one design

- **Parameters are the design's, not a component's.** `params` is one list. A document that
  holds a name twice is accepted without a word and one definition holds for every feature that
  names it (seitenteil's `d1`, an angle, against verbinder's `d1`, a length: every feature of one
  part fails). SolidCraft's own feature parameters (`d1`, `d2`, ...) are in the same list. With
  every parameter of a part named with a prefix of its own, both parts build exactly.
- **Ids are one space** (features, components, occurrences, the rigid group): each part's
  features take a block of their own, and whatever names a feature by id moves with it (a
  feature's `sketch`, `path_sketch`, a loft's `sections[].sketch`, a hole's `points.sketch`, the
  `features` of a mirror or pattern, a projected curve's `source.sketch`). Feature and sketch
  names may repeat from part to part.
- **A component's features are built in the component's own coordinates**: a placed part
  measures as the part alone moved by its placement; origin planes, mirrors about them, sketches
  on faces and edges picked by a point all resolve in the component.
- **Body names are the design's**: `Body1`, `Body2`, ... in the timeline's order over all
  components; an imported body has its STEP product's name. With `names_only` each world body
  comes with its `definition`. Neither `document.inspect` nor `inspect.measure` says which
  component or feature a body belongs to.
- **A feature is not confined to its component** (the trap):
  - a sketch's projected edge (`{"type": "edge", "body": "", "at": P}`) is looked for on every
    body built earlier in the timeline: where two parts' first placements stand at the same place,
    the other part's edge is taken and the cut fails. Naming the body (`body` in the link,
    `participants` on the cut, `body_names`) avoids it;
  - a mirror that repeats features with edge picks (bar's `Mirror3`) changes the body of another
    component built before it where the two overlap in their own coordinates, although they stand
    5000 mm apart; `participants` on the mirror does not help;
  - a body brought in whole (an import feature) is touched by neither.
  So histories that each give their part alone need not give it side by side. What holds: the
  histories' features first, the import features after them, parts with a mirror or pattern
  before the others, and the proof on the assembled design.
- **Rolling back is cheap, and measures the histories alone.** `timeline.roll_to {"feature":
  ID}` to the last feature of the histories, `inspect.measure {}`, `timeline.roll_to {}`: the
  import features after the marker are not built while measuring, and rolling to the end again
  builds nothing anew. All three are among the five commands `evaluate` runs.
- **A design cannot be opened unbuilt.** A design saved rolled back holds `"marker": N`, and a
  document with `"marker": 0` opens showing no body, every feature `rolled_back: true` and 0 ms
  in `document.inspect`; but SolidCraft builds the whole timeline when it opens the document and
  rolls it back afterwards (a stapler part takes 258 s to open with `"marker": 0`, as long as
  whole), and rolling forward builds the features a second time. The time shown per feature
  hides it. So a plugin cannot build a design in steps inside one staged design, nor stop
  SolidCraft inside a command: it can only stage a shorter document (the features after some
  place left out) before the whole one. What follows a slow feature is rarely faster (on 507
  corpus parts, cutting off after the slow kinds and giving up at 15 s saved little).
- **Joints** are untouched by it: a joint names occurrences and frames in the component's
  coordinates, the same whether the component holds an import feature or a history.
- Measured on 60 corpus assemblies through `autodesk2sc --as-plugin`: SolidCraft's time as the
  import counts it is a median of 3.7 s as solids and 30 s with the histories (13 times, most
  349 s of the 400 s); the real plugin's wall time is about two thirds of the counted time. The
  plugin keeps the same parts as the command line's stand-in except where memory decides (its
  own measure against the stand-in's estimate).

### Assemblies: features across components

- **No command of its own** for an assembly cut, a hole across parts or a weld bead
  (`assembly.*` is constraints, the bill of materials and mass; `frame.*` makes frame members,
  no welds). A feature of the root that names bodies of other components is the only way.
- **A cut or a hole of the root with `targets`** naming bodies of components changes those
  bodies (`solid.box {operation: "cut", targets: ["Plate", "Other"]}`); the design stores it as
  a root feature with `"participants"` (body names). Without `targets` a cut at the root is
  refused ("there is no body to cut or intersect in component ..."); a hole drills only the body
  it starts on.
- **The body is the component's, not the placement's**: with `A` placed twice, the cut shows in
  both placements; a target named by its placement (`"Plate (A:2)"`) is refused. Inventor's
  feature changes only the occurrences it names, so such an occurrence needs a component of its
  own (`component.paste_new` makes an independent copy) or its changed solid as its own import.
- Whether a root feature with `participants` cuts an imported body in a document was not tried.
- `solid.combine {target, tools, operation: "intersect"}` of a part's stored solid and the solid
  an assembly stores for it is refused by the kernel in some cases (13 of 53 pairs; one more not
  finished in 300 s): not a tool to rely on for a proof.

### Assemblies: changed solids and weld beads placed

- **A copy of a sub-assembly's component** (same name, its occurrences with ids of their own)
  opens and measures like any component; two components of one name are no trouble for the
  check, which finds a body by its definition's name and the path of occurrence names.
- **A body is named after its import's product name**: a changed solid written with its
  occurrence's name as the product's comes in as `bar:3`, beside `bar` of the part's component.
- **A constraint picked where its face is cut away**: SolidCraft takes the nearest face (see
  "SolidCraft 0.72.1 against 0.68.0"), so the importer picks a planar side on the changed solid
  itself; where the face is gone whole the constraint does not hold there, and the importer
  leaves it out (`assembly-constraint-refused`).
- **Making test solids from the fixtures**: `solidcraft-cli run SCRIPT --in PART.step --out
  CUT.step` with one `solid.cylinder {operation: "cut", targets: [body]}`; `bar.ipt` has little
  material at most spots of its top face: check the volume taken against πr²h
  (`tests/test_assembly_changed.py`).
- **`inspect.clearance {bodies, against, nearest: 2}` proves where a body stands** cheaply: the
  distance of each body to its two nearest in `against` on the exact faces (0 for contact), and
  `overlaps` above `min_volume` (0.01 mm³). A pair can list the asked body as `a` or as `b`: read
  both.
- **The lumps of one import are bodies of their own**: STEP solids without a name in a product
  `Welds` come in as `Welds`, `Welds (2)`, ... SolidCraft's own STEP export names its solids
  (`Body1`, `Body2`), and a design importing such a file names the bodies so: a test that makes a
  solid with `solidcraft-cli run SCRIPT --out X.step` and feeds it as a stored solid blanks the
  `MANIFOLD_SOLID_BREP` names and sets the product (`tests/test_assembly_beads.py`).
- **A weldment's occurrence without a document** carries the presumed grounded flag in most
  files: placed as the beads, it counts in `occurrence-grounded-presumed`.

### Assemblies: joints and constraints inside a placed sub-assembly

- **A joint between two occurrences of one component is held once, in that component**: saved in
  the one list `assembly.joints` with each side's `occurrence` the occurrence's id inside the
  component and no `inside`; no placement is named, and the joint has no `component` field (a
  rigid group has one). The joint holds or fails in all the component's placements alike;
  `joint.list` names **one** conflict for it.
- **It can only be made through the component's first placement**: `path` must run from the
  root through occurrences that are each the first of their component in the document's order of
  `occurrences` (not the tree's order). Through any later placement both sides resolve to the
  placement's occurrence and the command is refused ("a joint needs two different occurrences:
  both origins are on one component ..."). A path that does not start at the root is refused
  ("occurrence path has a missing or mismatched parent").
- **A joint of the middle assembly to a part one level further down** is saved as `{occurrence:
  block:w}` and `{occurrence: S:1 of W, inside: [block:a]}` through `W`'s first placement, and
  refused through its second: the saved side's rule stays the one of "Assemblies: joints".
- **`component.activate` does not help**: picks stay design coordinates with a component active.
  Picks and frames are design coordinates of the first placement, saved in the part's own.
- So a sub-assembly file's constraints are asked once per component of the design (the shared
  component and each copy holding a changed occurrence), never once per placement, and one proof
  covers every placement. Making them costs 1.5 to 2.6 times a plain opening plus one more to
  prove them, so they are made only in a design whose opening is estimated within 50 s
  (`budget::NESTED_CONSTRAINTS_OPEN_MS`). **A refusal in a sub-assembly must not end the asking
  for the opened assembly**: the opened assembly's constraints are asked by their own refusals
  alone.

## Fusion in the plugin

Measured with the real plugin installed headless (`tools/check_fusion.py --plugin`, and single
imports with `file.import` in a script); the rules are `docs/fusion/MAPPING.md` "The plugin's
loop".

- **A manifest may hold several importer entries**, each with its extensions and its own
  `input_schema`: `plugin check` and Install accept it, File > Open chooses the entry by the
  extension, and an entry with empty `properties` shows no options. The one exported `import`
  gets every file, so the code chooses by the name again.
- **`file.import` in a `solidcraft-cli run` script** answers `{bodies, errors, features, format,
  loss_report: {summary, items, details}}`: the plugin's report can be read without the app.
- **Nothing ties a measured body to its import feature.** `inspect.measure` gives bodies with
  `name` and `definition` only, and a body is named after the STEP's product name (equal
  names get ` (2)`, ` (3)`). So the check writes each body's text under a product name of its
  own (`step::renamed`) and finds its bodies by that name; the warning of the import is
  found by the feature's name in `document.inspect`.
- **An import feature inside a history builds as it does alone.** Its timeline entry is
  `type` `BaseFeature`, `error` null, and the `warning` SolidCraft gives the same STEP as
  an exact solid ("solid #10470: 9 seam edges added to faces that wind around their
  surface"); the body is closed and measures as the stored one (`Spur Gear -
  Challenge.f3d`: 18473.907032171 mm³ both). A warning is not a failure to build; which
  ones the history check lets pass is MAPPING.md "History", point 3 of the check.
- **One import can hold a solid as written and healed** ("An imported solid is checked and
  healed beside what is asked next", above). `M5 Heat Set` of `ba_drive_units.f3d`,
  `xy_joints.f3d` and `z_carriage_front.f3d` (one solid): 348.93489 mm² as written,
  348.95062 healed (warning "tolerances tightened on 40 edges and 80 vertices", nothing
  moved), the volume equal to 2e-8, the area to 4.5e-5 only. The check then measures the
  one and the opened design holds the other, which looks like a solid a history changed.
  With an empty data folder (a first import) and no CPU limit every import of
  `ba_drive_units.f3d` measured it as written and opened it healed; with a `CPUQuota` of 25%
  or 100% the design held it healed too and the check agreed. With a kept folder the two
  differ now and then (`z_carriage_front.f3d`) or mostly (`xy_joints.f3d`, where the design
  holds it as written): not a change of the importer. The history check therefore measures
  such a solid once more (MAPPING.md "When only solids of other components").
- **One staged design for many bodies**: SolidCraft's time to open it and answer is 0.25 to
  1.8 ms for a kilobyte of STEP text (`solidcraft-cli` on eight designs of 12 to 54 MB staged
  whole). 32 MiB and 500 bodies a design keep the answer small (about 700 bytes a body).
- **`brep::read_bodies` copies the stream's list of records for each call.** For a blob with
  thousands of bodies that was most of the reading (3163 bodies in one blob of 36 MB: 7.6 s
  native, 3.6 s without the copies). A blob's bodies are read through `Parsed::into_bodies`.
- **A plugin that traps is told its fuel and its limits**: the step's error then holds
  `fuel_consumed=N, fuel_remaining=..., fuel_limit=..., memory_limit_mib=...` (a `panic!` is
  a trap; its message is lost).
- **A thread's spline surface has thousands of knots.** Work that looks at each of them
  for every point (a linear search for the knot span in `brep::basis`, a sample's distance
  taken twice in `winding::spline_parameter`, a search grid built only to evaluate points
  in `measure::net_area`) is not seen by the count (`budget::spend`) and was most of the
  work of such a body: with it the reading of `z_carriage_front.f3d` took 130 to 170
  billion fuel, without it 57. `tools`: none; sample the reader under `gdb` (a build with
  `CARGO_PROFILE_RELEASE_DEBUG=1`, `SIGINT` every few ms, `bt`): `perf` is not allowed here.
- **The plugin's numbers are not the command line's to the last bit** (WebAssembly's
  rounding of the same code): a decision that hangs on rounding noise can fall the other way
  there. `Life Fitness IC7.f3d`: the angle of a point on a torus's axis
  (docs/inventor/MAPPING.md "Torus faces that keep the handle"); SolidCraft read both
  bodies as closed, and only `check_fusion.py --plugin` (the plugin's bodies against the
  command line's) showed it.
- **A design's `BulkStream.dat` can unpack to 150 times its size in the file**
  (`Panther.f3d`: 0.5 MB to 75 MB, in a file of 95 MB): the structure's reader holds it
  whole.
- **Memory** follows the largest blob: a blob is unpacked whole, a wide one copied narrow,
  and its records listed (about 4 bytes for each byte of blob).
- **Time**: an import takes SolidCraft's opening twice (the check, then the design handed
  over) and the reading.

## Process traps

### Tools, cache and reports

- **A change to what every script says asks SolidCraft again for those parts, the slow ones
  too.** Parameter formulas written as formulas changed the script of about one part in three
  (284 of the 869 of a 5 percent sample: 20 minutes at 3 jobs). A part whose kept answer came from a long
  `--only-timeouts` pass is TIMEOUT again at 300 s (`MountPlates.MASTER.ipt`: 1086 s, the same
  numbers): compare such a part only after that pass.

- **`tools/check_fusion.py` and `tools/fusion_blockers.py` given files one by one name each by its file name alone**: two
  of the same name in different folders (the course files' `Challenge/` and `Practice/`
  copies) share one row of the opened stage and one output folder (35 files, 29 opened).
  Give it a folder, of links if need be (`set/01/NAME.f3d`, ...): rows are then by path. A
  run takes whatever build is there when each file starts: do not rebuild the one it uses.

- `tools/check.py` takes the importer from `AUTODESK2SC`: copy `target/release/autodesk2sc` to
  scratch and point `AUTODESK2SC` at the copy for a background run, then the next `cargo build`
  cannot change the program under a run. Do not rebuild `target/release` while a corpus run or
  another agent's measurement uses it.
- The Python tests and `tools/check.py` use `target/release/autodesk2sc` as it is, unless
  `AUTODESK2SC` names another build (`target/fast/autodesk2sc` while developing). After a merge
  or a rebase run `cargo build --release` first: `cargo test` does not rebuild it, and with a
  stale binary the starter tests fail (or a corpus run measures the old code). A worktree has its
  own `target/`.
- `tests/test_damaged.py` reads damaged copies of the fixtures (and of one Fusion file when
  the corpus is there) and fails on a crash, a hang or a reader that takes 2 GiB. A wider
  search: `DAMAGED_COPIES=300 python3 -m unittest tests.test_damaged` (four minutes, 12,800
  reads; none failed on 2026-12-21); a failing copy is kept in `out/damaged/`. Damage has to
  go inside a segment's unpacked stream, packed again in its place: the packed bytes carry a
  checksum, so damage of the file as it lies never reaches a node reader.
- `python3 tools/run_tests.py` runs the Python tests six at a time (under two minutes); one
  after another (`python3 -m unittest discover tests`) they take longer. The time is
  SolidCraft's, so a starter part must be quick to rebuild: one whose first body took
  SolidCraft 89 s to read ("Reading our STEP") was half of a 16-minute run.
- The starter tests read and fill `out/cache/` as the check does. A test that calls a stand-in
  for `solidcraft-cli` must never be given that folder: its made-up answers would be kept as
  SolidCraft's.
- Scratch check runs use `tools/check.py --out DIR`; without it they overwrite the full run's
  report and per-part folders. `check.py` holds `out/check.lock`, so a second run on the same
  output folder stops.
- SolidCraft is the project's own copy (`python3 tools/release.py fetch`: `out/solidcraft/VERSION/`
  of the main checkout, `out/solidcraft/current` the one in use, for every worktree too). An
  unpacked package runs as it is: `solidcraft-cli` starts the `solidcraft` beside it, whatever
  `PATH` says (0.68.0, as 0.61.0: the tests pass on a copy with the installed program hidden,
  and nothing is written into the user's SolidCraft folders).
  `tools/scdata.py` puts its `usr/bin` first in `PATH` for a tool that imports it, as every
  tool that starts SolidCraft does (a new one too; `CALLS` of `tools/release.py` names it, so
  that `fetch` waits for it); a session's
  start writes the same line for the session's own commands (`$CLAUDE_ENV_FILE`), and
  `python3 tools/release.py status` says which program is in use and when the shell's `PATH`
  lacks the copy. Only `PATH` changes for a command typed by hand: it still writes into the
  user's data folder ("SolidCraft's data folder"), now from a version that need not be the
  app's.
- The cache folder and the timeout marks in it are named by the version, size and time of the
  `solidcraft-cli` in use, and the folders of other builds are deleted at a check's start:
  the move to another copy starts every file again, the kept timeouts too. A fetched copy of
  the installed version is the same build (0.68.0: the bytes and the files' times of the
  Debian package), so the answers kept for it stay.
- `tools/check.py` keeps what `solidcraft-cli` answers in `out/cache/` (by SolidCraft build; a
  new build starts a new folder and the folders of other builds are deleted at the start). A run
  asks SolidCraft only for scripts and STEP files the importer now writes differently; the
  importer still runs on every part. `--no-cache` asks everything again; `rm -rf out/cache` is
  always safe. The cache is 1.9 GB for the corpus (2026-12-02; the assemblies' answers are
  1.3 GB of it). There is no option for the cache folder: `--out` moves the reports only; to
  measure without touching it, run check.py from a small script that sets `check.cache_folder`
  to a copy. A worktree keeps its own answers (`out/cache` below the checkout it runs from), and
  the timeout marks with them: in a fresh worktree nothing is cached, so a large design that
  takes seconds in the main report can run past `--timeout` there. Compare its TIMEOUTs with a
  run of the code before the change in the same worktree, not with the main report.
- The cache key leaves out the file properties (`KEY_IGNORES_PARAMS_OF`,
  `KEY_IGNORES_DOCUMENT_KEYS`, `KEY_IGNORES_COMPONENT_KEYS` in `autodesk2sc-cli`; the commands,
  the component's name and the structure stay in the key; `tests/test_check.py` `CacheKey`). An
  answer that names `(document.metadata.set)` (a refused value) is not kept. A change to what
  every script and document holds otherwise makes the cache miss on every part, and a part near
  `--timeout` that came from the cache before can now be TIMEOUT.
- A before/after pair of `tools/check.py` runs (`AUTODESK2SC=` the old build, then the new one)
  in one tree shares its cache: an input both builds write the same that timed out in the first
  run is "not tried again" in the second, and a file that timed out there is not started
  (its mark is the file's, not the importer's). Run the second with `--retry-timeouts` or
  `--no-cache` for the parts that time out.
- Copies of corpus parts under other file names are other inputs: the STEP header and the
  document carry the part's name. A test set of symlinks keeps each original file name (one
  folder per part) and the corpus' folders, or the cache misses.
- `--only-timeouts` needs `check-report.run.json` (importer sha256, SolidCraft build, plugin
  column on or off) and refuses a rebuilt importer binary: it works only right after a full run
  with the same binary.
- Keep a copy of `out/check-report.json` before a full run: the before/after comparison needs it.
- With the cache a part's design `NAME.sc` in `out/check/parts/` is missing when its answer was
  kept. To look at one part run `autodesk2sc part.ipt -o DIR` (no `--cache`).
- `tools/check.py` turns pictures on and the cache off for a small set; `--no-pictures` keeps the
  cache in use. The report's `file` is relative when the set was given as a relative path.
- `tools/starter.py` has no `--help`: any call runs the starter parts and writes `out/starter`.
- `tools/starter.py --record` rewrites `max_losses` of about twenty older entries too: append only
  the new entries and restore the rest.
- `tools/progress.py` writes `out/progress.html` and `out/issues.json` into the checkout it is run
  from: an agent in a worktree does not run it.
  `--record` lowers `max_losses` for every part that improved, not only the agent's own; that is
  intended.
- A script with `file.insert_step` runs only where its `imported/N.step` files lie: `autodesk2sc
  -o` writes them, and the check's cache key holds their text. The Python helper
  `autodesk2sc.rebuild(commands)` does not write them.
- `autodesk2sc --depart-all` fails on a feature whose name ends in a space and takes more than 20
  minutes on a part of 1500 commands; `solidcraft-cli run SCRIPT --results` (bodies per step) on
  the script cut before the feature in question is the quicker way there.
- A watcher that reads `solidcraft-cli eval` output from a pipe only at the end stalls it once
  the pipe is full (more than 64 KB): send the output to files (`--json-out FILE`).
- `file.import` through the plugin refuses a symlink ("not a regular file"); give the script the
  absolute path of the corpus file instead of copying the part.
- Several corpus parts share a file name (`Spur Gear21.ipt`: 715 KB and 4.8 MB): a tool that
  takes the first match measures the wrong one. Take the path from the report's `file`.
- A survey that runs `solidcraft-cli` many times per part must write each part's result as it
  finishes and take one part per file name.
- `solidcraft-cli` itself can take many GB on a part (7.4 GB staging `3DMM Demo.ipt`). A
  measurement over the corpus needs a watch that kills a process above a few GB, or the
  machine's memory guard ends the session.
- **What a plugin's memory was at its peak** can be read by the plugin itself:
  `core::arch::wasm32::memory_size(0)` pages of 64 KiB; the linear memory never shrinks, so the
  size at the end is the peak, and the size before each part shows which part made it grow. A
  probe build (cargo feature `probe` of `autodesk-plugin`) puts it into the report's `details`.
  A probe build declares its probe options in a copy of the manifest (never the released one).
- **Neither work nor memory follows the size of a part file**: springs of 0.3 to 1.6 MB spend
  hundreds of millions of counted units (`budget::spend`) testing their faces against their
  spline nets, and their search grids (`SplineSurface::grid`) can hold over 100 MiB.
- The helps of the plugin's check stage a design several times. After a body was staged to be
  measured, the history is no longer the staged design: stage what is rolled or looked at next,
  and keep the order "stored solid first, history second" in `selfcheck::check`.
- Where the time goes natively: `perf` is not allowed and `gdb`/`perf` cannot attach
  (`perf_event_paranoid` 4, ptrace_scope 1); `gdb -batch` on a native build with debug info
  started by gdb, interrupted from outside (`kill -INT`) every 30 to 400 ms, `bt` each time, the
  frames counted.

- **The Fusion check's second stage logs its lines as `opened: VERDICT file`**: a line of
  `check-fusion.log` that starts with a verdict word is counted by `tools/progress.py` as a
  design of the first stage (NO REFERENCE, NO SOLID, TIMEOUT and ERROR are words of both).
- **A step body Fusion kept that SMLib's check does not pass cannot be cut**: a feature set
  behind its import changes nothing, and the error stands only in `document.inspect`.
- `autodesk2sc FILE --history-steps` without `-o` writes `steps-N-ID.json` into `out/`.
- A design's first history reason hides what its other components gained or lost: compare two
  runs by the report's list of components.
- **A Fusion design that runs out of time is kept as a whole**, as every file (above). The
  importer measures the bodies one after the other and each answer is kept, so
  `--only-timeouts` by hand gets further.

### Shell, git and the machine

- `tools/fusion_depart.py` and five Python tests want `target/release/autodesk2sc`: with only a
  fast build they skip; link the fast binary there.
- `test_release` fails when the shell's PATH already holds the project's SolidCraft folder.
- `pgrep -f PATTERN` and `pkill -f PATTERN` match every shell whose command line holds the
  pattern, the calling one included (also inside a heredoc): a waiter never ends, and a kill
  takes the calling shell with it (exit 144, the rest never runs). Wait on a pid, kill by pid or
  by the exact program name (`pgrep -x autodesk2sc-a`, children with `pgrep -P`), or put the wait
  into a script file. Never stop `solidcraft-cli` by name alone: the owner's other session runs
  it too.
- `tail -3` is refused on this machine: write `tail -n 3`.
- An agent in an isolated worktree may get compound shell commands (loops, heredocs, `&&` chains
  with redirections) refused: put the steps into a script in the scratch and run that.
- Never `cargo fmt` or `rustfmt` `convert.rs`: it is not formatted, and the diff buries the
  change.
- Commit with explicit paths or hunks; no `git add -A`, no `commit -a`, no `git stash`: another
  agent's uncommitted work is usually in the tree.
- Two agents on `convert.rs` at once: one works in a git worktree and rebases onto main at the
  end. Rebases so far conflicted only in `tests/starter.json`.
- A worktree has no git-ignored data: it needs an untracked symlink `corpus/inventor/files` to the main
  corpus, removed again before the worktree is removed. A before/after measurement of
  uncommitted work: `git worktree add` at HEAD in the scratch, build it there, run
  `AUTODESK2SC=<that>/target/release/autodesk2sc python3 tools/check.py SET --out DIR`, then
  `git worktree remove` it. For a "before" of another commit: `git archive COMMIT crates
  Cargo.toml Cargo.lock`, built in scratch.
- A session can end while its agent's branch is finished but not merged: look at `git worktree
  list` before starting a task or a full run.
- Another session can add parts to `corpus/inventor/files` while a task runs: a `--sample` then holds
  parts the last full run has no row for.
- The session scratch is a 15 GB tmpfs, so every file in it is memory: check runs with per-part
  folders and copies of `out/cache` fill it ("Disk quota exceeded" shows up as REBUILD FAILED),
  and too much of it once pushed the machine into memory pressure until systemd-oomd stopped the
  whole session. Large scratch goes on disk in `out/scratch/<task>/`; an agent deletes its cache
  copy and per-part folders before it reports and keeps only reports and scripts.
- Do not leave synthetic or deliberately mismatched test output where the owner opens reports.
- An agent stopped by a usage limit is resumed with SendMessage; a new agent would repeat its
  work. Agents drift into long corpus runs; the brief must forbid full runs and name the sets to
  measure. An agent asked "how far are you" cannot answer; look at `git log`, `git status` and
  its scratch.

### The corpus

- GitHub code search does not index binary files: `extension:ipt` finds text files of other
  tools. Inventor parts are found by searching repositories (`gh search repos`) and listing their
  trees. Skip `OldVersions/` (backups), blobs under 1 KB (Git LFS pointers) and repos of
  programs that read the format. GitHub FRC repos repeat vendor parts: dedupe by stored bbox and
  feature mix, not only by hash.
- GitHub repositories copy each other whole (VEX and FRC libraries): before downloading, drop a
  repository whose files are more than half blobs of another one. A whole project is fetched for
  its assemblies and drawings (`project` in `corpus/inventor/github.json`); the check measures only
  `files`, which is `check.parts()` of the manifest with the `project` lists in it.
- autodesk.com and forums.autodesk.com refuse scripted reads of their pages too (403), not only
  downloads: the sample-file list and the datasets are read in a browser. Do not fetch them with
  a browser user agent.

### Reading the results

- **A step of the blockers' plan counts its reasons, not what reading them gives.** Before a step is
  taken, list its reasons by name in the `--json` answers of `tools/fusion_blockers.py` and look
  each component up in `docs/fusion/REFUSALS.md`: "Chamfers of two distances or an angle, other fillet
  kinds" stood first with 27 components, 16 of them tangency weights and chord lengths, which are
  refused for good (`FOR_GOOD` there), and none of the rest waited for it alone.
- More reported losses can be progress: a feature that was one dropped loss may come back as
  several degraded ones, and an honest order can reveal a loss that was hidden (dish-shaped).
- **A loss can hide a later one.** A feature that is carried over shows what was behind it
  (fillets on its edges that are not located, sketch curves that are not carried over). Rank the
  reasons of the set again after the change, not before.
- Carrying over a feature that was lost before can make a part worse: while a feature is lost
  the later sketches are drawn on free planes with their projected curves in place, and once it
  is built they use face picks and edge projections again, with those rules' weak spots
  (`GA06.ipt`: exact while `Chamfer2` was lost). Measure the parts that were exact *with* the
  loss too.
- WITHIN TOLERANCE does not mean no loss: `Engine Sleve Rear.ipt` had five fillet edges dropped
  and was within tolerance.
- More projections that follow the model can turn a lossy part from DIFFERS into REBUILD FAILED:
  `autodesk2sc` gives up after 50 steps SolidCraft refuses (`MAX_REFUSED`), and a sketch that now
  follows a wrongly built body gets more refusals than one drawn in place.
- A feature that used to be dropped and is now carried over by a rule SolidCraft answers
  differently than the file turns a "dropped" loss into a "degraded" one on a body that is still
  wrong; the loss list alone no longer shows which feature is to blame. `tools/depart.py`
  compares the body after each feature with the stored history to find it.
- "This extent kind differs in N parts" was not a reason to suspect its rule: measure the
  feature's own step against the stored history before reworking a rule.
- A `dropped` loss on a feature is not always a lost feature: a mirror or pattern whose missing
  source is an entry the converter itself sets aside as leaving the body alone (a suppressed
  feature, a work plane, a thread) is `degraded` and built from the other sources (MAPPING
  *Mirror*).
- A sample of 300 holds only a few parts that a change to one refusal touches. Take narrow sets
  from `out/check-report.json` as link folders: every good part the change can reach and every
  part with the refusal in its losses. A set for a change to the sketch reader has three parts:
  the parts that name the loss in a feature, a sample of 300, and **every other part that has
  the curve at all** (where a curve now drawn can change a part that was good).
- The check's verdicts are the command script's; what the plugin would give stands beside them
  (MAPPING.md "Checking a rebuild"). Read "Routes disagree" before calling a gain in EXACT a gain
  for users: a part exact through a retry of the script route is an exact body in the plugin.
- To learn what SolidCraft does with a choice the importer cannot make yet, write it both ways
  (an environment switch in a scratch build) and check the narrow set twice: the parts exact with
  one way and not the other give the rule's truth table.

### Reading the file

- **The blocks after an assembly's list of references are not all occurrences** (`UFRxDoc`,
  2026-11-22): between the list and the blocks stands a second list (other linked files:
  images, spreadsheets); a block of kind 1 is the document's own link (to its factory) and
  the block of a factory behind a member has no placement; a block may name reference 0 (no
  document). Counting blocks as occurrences, or finding them by a pattern, goes wrong on
  exactly these.
- **A node's field is not at a fixed place from its end when later releases append to it**
  (2026-11-22): the box of `cb072b3b` was documented at −113 and is there only in 2015 to
  2021 (the tail is 0, 64, 65, 97 or 113 bytes by release). Read such a node from the
  front. The same for the class in a browser entry (7 or 11 bytes before the id).
- **SolidCraft's box of a stored spline surface can be too wide**: `Passive Roller Spring.ipt`
  (a coil of 200 turns, wire 0.1 mm) rebuilds with the volume, area and centre of mass of its
  stored solid (3e-8), and `inspect.measure` puts the stored one's box 0.093 mm out on four
  sides, where nothing of the wire is. The part reads DIFFERS for it.
- **`solid.coil`** (0.68.0): takes one closed profile without holes (one region: several side by
  side are refused, "the sketch has 4"), in a plane at any angle to the axis; the profile is carried along the screw as drawn. A projected sketch line given as the
  axis runs whichever way SolidCraft made it. Turns that touch along a line without overlapping are
  refused ("the result would not be a solid"). No taper and no flat ends. (An end that
  runs out flat: a sweep along a drawn path, `docs/inventor/MAPPING.md` "Coil".)
- **A coil joined to a body or cut from it is SolidCraft's dearest feature** (0.72.1): one ball
  screw's threads (`SFU1204` of `CNC-Router v34.f3z`) take minutes and over 7 GB, the 41 features
  before the second coil 4 s and 0.4 GB. SolidCraft builds everything behind a feature it refused, so
  a history that is lost early is to be asked for without them first.
- **A stored bounding box is not the box of the stored solid's edge points** (2026-11-22):
  an assembly's box of a part equals the points on the part's edges in 4 of 5 parts only; a
  sphere, a torus or a spline face reaches beyond its edges, and some boxes include bodies
  that are not solids or are older than the part's file. A check on such a box needs a bound
  from both sides and a third verdict ("within bounds"); a wrong link shows as a box that is
  smaller than the solid or crosses it (0.3 %), not as one that is larger.
- **An occurrence's name is in four places that can disagree** (2026-11-22): browser entry,
  label, the block in `UFRxDoc`, and the default rule. The label is empty in 3 of 4
  occurrences; the default rule misses the display name the placed file itself carries
  (Content Center parts). Take the browser's.
- **An assembly's `.ipj` is no bound for finding its files** (2026-11-22, `finder`): taking
  the nearest folder with a project file as the search root loses 102 corpus references that
  lie in a library or Content Center folder beside it; `--root` (the folder the user names)
  wins. The project file's own workspace and library paths are not decoded.
- **A guid can read as a version stamp** (`UFRxDoc`, 2026-11-22): checking only the u16
  `0x40NN` takes the first bytes of the own record's guid for one more stamp in a few files;
  check N against the file's release and the time's top byte (FORMAT.md "Reading it").
- **A zero count is no empty list**: `u32 0, text16 "", u32 0` stands in many places of a
  `UFRxDoc`; an empty list is accepted only at its anchor. The investigation's "27 lists not
  parsed" were empty lists.
- In the stored solid a face that a later cut or join carries on smoothly keeps its old name
  (`Rear Turbine Hub.ipt`: the bore cut on through a later boss is still named by the first
  bore). "No face of a later feature beside it" therefore does not prove an edge is old.
- A feature's step in the stored solid's history is found by the faces it names: a feature that
  makes no face (or whose faces all have two makers) has no step, and its sketch's projections
  get no answer from the history (675 of 20484 links).
- A reason of the stored-solid reader can hide another: faces whose edge curve is not read
  never reach the check that edges lie on their spline surface. Of the 68 helix parts 6 came
  out with `VBL_SURF` or "edge off the surface" once helices were read, so the count of a
  reason in the report is not the number of parts a task on it brings in.
- The nearest-point search on a spline surface starts from grid points; where a net's turns
  lie closer together than its knot spans are long (a thread flank: pitch 1 mm, span 2.6 mm)
  it lands on the next turn and reports the pitch as the distance. Nets made for helix
  surfaces carry a finer grid (`SplineSurface::search`); stored nets of long helical sweeps
  do not (`sharpener-concept-oneill.ipt`).
- A loss with the subject of one entry can hide what the entry is: "Driven Length is of a kind
  that is not carried over" was a folder of an add-in around two sketches that were carried
  over all along. Before working on a "kind" loss, list the node type, its class and what its
  label holds over the whole corpus (a few seconds with a node dump): 655 client features,
  one kind without a feature inside.
- No longer losing an entry changes more than its own loss item: features after a lost entry
  are told the body is not the file's (chamfers and fillets are then lost too, sketches drawn
  in place). Setting `Driven Length` aside brought `Faza1` and others back and turned 5 parts
  from DIFFERS to EXACT; it could as well have gone the other way (see `GA06.ipt` above), so
  measure every part that has the entry, not only those where it was the only loss.
- A header flag seen on the one parameter you look at is not its meaning: bit 0x1000000 sits
  on the measured length of every frame member, and on 16435 parameters of 1590 files with
  formulas of every kind. Count a bit over the corpus before naming it.
- "Changed" in the stored history is not "changed shape": a step can touch a face only to
  hang a name or a link on it (`NMx_Matched_Entity`; the split of a frame member, a derived
  surface). Compare the body before and after the step (faces, volume, area, box), not the
  list of changed records.
- Whether a lost feature changed the solid is asked of the stored history once per part
  (`brep::effects_on_solids`). The first version read every solid before and after every
  step in question: right, and the check (native) showed nothing, but `Spur Gear21.ipt`
  (4.8 MB, 18 lost features) went from 0.11 s to 0.61 s of importer time. Ask the step's own records first (which records it made,
  changed, removed, and whether a solid of the part reaches them) and read bodies only when
  they do not answer. Importer time of `autodesk2sc part.ipt --json --no-run`, before against
  after, shows such a cost.
- A feature the browser does not list (a flat pattern's `Definition1`) has no place in the
  history: the rule lets it answer for every step that is no feature's own, so one later
  step of another feature (a pattern that only copies names) makes it count
  (`SD.00.00.00.01.ipt`). Narrowing that needs to know whose such a step is.
- A hand-built `Solid` for a test keeps its curves when points are moved afterwards: the
  outline of a surface is told by curves and run ends, so such a "moved" body compares as
  equal. Build the changed body from its points anew.
- **Where a Fusion component departs.** `python3 tools/fusion_depart.py FILE [--component
  NAME]` compares the body after each feature with the bodies the file keeps of each step
  (`docs/fusion/FORMAT.md` "The history behind the model") and names the first that departs.
  Components pair with the file's steps by name, so one whose name stands twice, or differs in
  the structure, has none; the bodies of one import, written one by one, depart falsely between
  them, and so does a join whose joined body the file keeps among that step's bodies
  beside the one it grew. It takes `target/release` or `target/debug` only, not
  `AUTODESK2SC`. `autodesk2sc FILE --keep-history -o DIR` writes no `NAME.history.json`
  for a component whose stored solids are left out. It needs the component read in full: one
  feature of a component refused for others (a new kind, to be measured before it is
  mapped) is measured by a switch of the moment that keeps the component's sketches and that
  feature alone, as a new body, against the bodies of its step (`--history-steps`).
- **A refused feature on the file's own body.** `autodesk2sc FILE --history-steps` gives the body the
  file keeps of each step; that solid as an import feature, and the refused feature behind it in the
  words of `NAME.history.json` (its `body` the import's), tells whose fault a refusal is. Refused
  there too: SolidCraft's. Built there: our body has other faces, though volume and area agree, or the
  feature names a body wrongly. Count the faces of both.
- **SolidCraft's revolve keeps a face for each piece of the profile**: two lines in one line, or a line
  another region's corner parts, give two faces on one plane; its extrude joins such lines to one
  face. A later boolean on the body joins them too. A shell refuses the parted body.
- **Fusion: a feature on a surface body** (a Thicken; the same for a stitch, a patch, an
  offset) is measured on the bodies the file keeps of each step: the shared reader refuses
  an open body ("solid body is not closed") unless asked by `Bodies::read_open`, so a switch
  of the moment lets it through to `--history-steps`, written by `step::write_open` (a
  Form's surface needs none: its history imports it). The step in front of the feature has the
  surface body, the feature's step the solid: the command alone on the one, measured
  against the other. `--history-steps` of a large `.f3z` writes every component's steps
  (`Prusawire`: 3.8 GB, 4 minutes): keep the one file needed.
- **`surface.patch` and `surface.stitch`** (0.72.1). `continuity` (`g0` to `g4`) is asked for at every
  edge and can be refused by the shape: "not supported yet: a patch on these edges within the
  tolerances: normals within 0.0894°" (`g1` on the wider rim of `7-7 Example File.f3d`; the other
  rim builds with `g1` and `g2`). A stitch that does not close gives an
  open body without a word, with `allow_open` false too: look at the volume. The solid of a
  stitch does not tell the continuity: `g0` and `g1` gave the same volume to 10⁻⁶ mm³.
- **`surface.trim` and `surface.extend`** (0.72.1). A trim along a body is the document feature
  `surface_trim` with `body`, `tool_body`, `plane` (an origin plane, not used then) and `keep`,
  one point; further points go into `keep_more`, a list in `keep` is refused ("invalid type:
  sequence, expected f64"). Each point keeps the connected piece nearest it; the tool body
  stays. `surface.extend` carries the neighbouring edge along its tangent where Fusion ends
  square to the edge: a Fusion extension of several edges is refused or another body
  (`docs/fusion/REFUSALS.md` "Surfaces extended"). A chamfer or fillet SolidCraft refuses for its size costs
  the search for the largest that fits: 16 s for one of eight edges on the command line; an import whose history ends so took 42 s for 1.3 s.
- **Where a part departs (2026-11-21).** `python3 tools/depart.py PART...` compares the
  rebuilt body after each feature with the body the file kept after that feature's step
  (MAPPING.md "Where a rebuild departs"). Traps met while building it:
  - A command that fails in `solidcraft-cli run --results` (a `timeline.roll_to` to a name
    that is not a feature) gives exit 1 and no JSON at all, not a list with an error in it.
  - Two timeline entries with one name (a sketch and a feature, a feature and an import)
    cannot be rolled to by name: the walk says "not known" for such a part.
  - A feature owns the steps `NAME`, `NAME_2`, ... and `NAME edge N`; rolling to `NAME`
    alone stops before the feature is whole.
  - The bodies "after a step" of the stored solid's history include surface and
    construction bodies that are still there at the end; only bodies that are solids of
    the part at the end, or that a later step took away, belong to the part then.
  - The file's body at a feature can be unsound for SolidCraft where the final body is
    not, and the other way round: each moment is its own STEP.
- **`Solid::reach()` is not on the body**: it holds the corners of the rectangles around
  ellipses too. To ask on which side of a plane a stored body lies, take `points` and
  `inner`; with `reach()` a trimmed body seemed to cross its trim plane by 0.4 mm and to
  grow by 2.54 mm (2026-11-21, the side of a Split).
- **An entity reference holds entity-attribute numbers**, not node numbers (`entity`,
  `start`, `end`): read as node numbers they give nodes of any type. Go through the
  converter's `attributes` map (`profile_loop`).
- **Assembly constraints (tasks b1, b2; 2026-11-23).**
  - A constraint node has header A and then always four bytes `FFFFFFFF`, whatever the
    release: reading it as header B (with "H") fails from 2019 on with a list count in the
    hundreds of millions.
  - The node type does not say the kind and the first survey's list of types was wrong:
    `723ba8b3` is a proxy, five more types are constraints. Find the types of a family from
    the list that owns them (here the group `572dbc7c`), not from counts that happen to fit.
  - The geometry a constraint keeps is in the coordinates of the document that owns it (the
    part, also three sub-assemblies down), not of the assembly. Placing it needs the whole
    path of occurrence ids, which stands as text in the copy's context node.
  - A geometry copy and a proxy both get four more bytes from release 2018 (not 2019 or
    2021 as "C" and "H" do): a third table in `layouts.rs`.
  - A face name is not (entity, 0, kind): the number in the middle is 1 to 18 on faces cut
    in several, and a name looked up with 0 misses them (a third of the names not found at
    first). `brep.rs` still drops such names for the part route (`Face::made` asks for 0).
  - A swept face names its start and end edge only through the cap of the same feature. A
    hole drilled into another feature's face has no such cap: the name gives the face, the
    copy must tell which of its edges. Count such picks apart (`picked_by_copy`).
  - A derived part's name entries start with the maker (−256, −1); the names in its stored
    solid do not have it.
  - Constraints made from iMates are not in the browser as ordinary entries and their sides
    name no face: the proxy holds the iMate's id and name, the entity is in the part's file.
  - About 1.5 % of the constraints do not hold in the file itself (not on the assembly's own
    copies either): unsolved, conflicting or suppressed. They are not reading errors, and a
    writer must not assert them.
  - `time` in front of a pipeline printed fractions of a second for runs of minutes here; do
    not read durations from it.
- **What made large parts and assemblies costly in the plugin, and is not their size**: the
  solid segment unpacked or split more than once, a face pick's point looking at every ring
  pair (`Teensyboard.ipt` 14.8 s → 0.2 s natively), every two curves of a sketch set against
  each other (`enclosure.ipt`), every stream of a file copied when it was opened (102 MiB
  before the first part of an assembly whose top file is 33 MB; `PartFile::open_segments`),
  and `json!` copying the list of features with every STEP text when the document was put
  together (45 MiB).

## Method

- A reason "malformed stream" for a whole release need not mean another format: the solid of
  2008 to 2013 was the known stream under another text with one field less in one record.
  Before decoding anything, print the tag sequence of every record name per stream version
  beside that of a known version (2026-11-27, task "old solid"; 731 parts, three small
  differences).
- The stored solid is the ground truth, for the history and for single features: its faces tell
  diameters, depths, blend radii, and which feature made them.
- Start from the smallest part where the blocker is the only feature-level loss; cover releases
  ≤2018, 2019, 2022 and newer.
- Measure a narrow set (only this blocker) and a wide set (any part with it), before and after,
  plus `--sample 300` for regressions. Count distinct file names too: the corpus holds most parts
  in five releases.
- A task converts only 10–50 % of the parts it touches, because losses stack: the rest fail on the
  next blocker. Rank what is left after every task instead of planning far ahead.
- Knock-on losses dominate: one lost feature takes the cuts, chamfers, fillets, mirrors and
  patterns after it. Early features (base extrude, revolve, profile) pay most.
- Prefer rules that cannot be wrong over rules that are usually right: emit a pick only when it
  provably holds, else a named loss. The check finds a wrong body only afterwards.
- Statistics over the corpus (N of N without exception) settled most byte questions; state the
  count with the rule, and say when evidence is thin.
- When a new verdict or bound is added, test that it does not let a part with a lost feature pass
  (the first tolerance bound did).
- Things that looked like one blocker were often two: a "hole" loss count included suppressed
  features; "profile" losses included sketches that land in the wrong place.
- Name table keys are per table, and most parts have several tables with the same keys: a
  tool that merges them reads wrong names without any error (FORMAT.md section 5).
- A degraded `extrude-extent` does not mark the body as differing, so picks taken from the
  final body are still emitted after it and then miss ("no edge at …").
- Of the fillets SolidCraft refuses ("larger than …", "blend failed") nearly all sit behind an
  earlier loss that changed the body; judge the refusal itself only on parts without one
  (`Front Lower Arm Brace.ipt`, `PT RemoteHead.ipt`, `Pressure transmitter 1.5in.ipt`).
- A feature kind can be surveyed in seconds over the whole corpus: a small program that
  prints every node of a segment as hex (the crate's own `container` reader), read by
  Python scripts run with `-I`. Property lists by position and their value counts over all
  files settle most of a new feature kind before any part is opened by hand.
- A geometric condition that may decide whether SolidCraft builds the same body (where the
  path meets the profile's plane, at what angle) is best printed by the importer for every
  feature and tabulated against the check's verdicts: classes with exact parts are safe,
  a class with none is looked at by hand.
- **The edges a fillet or chamfer was given** are in the stored history: the model before the
  feature's step has them with the edge id as an attribute (FORMAT.md "Edges that a feature
  refers to"). Any rule that needs an edge or face "as it was then" should look there first,
  not at the final body.
- **What a feature did** is in its own step of the stored history: `brep::read_around`
  gives the bodies before and after it. The faces named by the feature, the faces they end
  on and how far they reach settled two unknown extent kinds in one survey over all 17492
  extrudes (FORMAT.md "What an extrude's step shows"); the same works for any feature that
  makes faces.
- **Where a part first departs.** The stored solid keeps its history, so the body after each
  feature can be read back and measured; the rebuilt script is cut after each feature and
  measured the same way. The first feature where volume, area or body count change by
  different amounts is the one to look at. This located all 98 names of the "differs with no
  feature lost" set of run 11; reading the stored states needs a reader of the history
  (`brep.rs` `split(node, true)` has the states, nothing exports the body of each yet).

## Model choice

- Worked well on the larger model only: decoding a new record family from bytes (stored solid,
  spline surfaces, name tags on faces), and rules that span sketch, feature and stored solid
  (profile regions, edge location, history tree).
- Suitable for a smaller model: one feature kind that follows a decoded pattern (a new extent
  kind, one more pattern flag), tools and reports, tests, docs, plugin plumbing, a single named
  refusal from SolidCraft on one part.
- For a smaller model, cut tasks to one question with the evidence file named, one narrow set to
  measure, and no choice of approach left open.
